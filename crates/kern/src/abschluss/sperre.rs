//! Abschließen, wieder öffnen, Nachträge – und die Prüffunktionen für andere Programmteile.
//!
//! Für das Zusammenführen (andere Pakete):
//! - `erfassen::buchung_erfassen` und `erfassen::umbuchung_erfassen` rufen [`buchen_pruefen`]
//!   für jedes Konto und Datum auf, bevor sie buchen. In einem abgeschlossenen Monat lehnt es mit
//!   einem verständlichen Satz ab – außer ein Nachtrag wird gerade erfasst ([`nachtrag_erfassen`]).
//! - `buchungen::nach_dem_buchen` ruft [`nach_dem_buchen`] auf: Umsätze, die ein Auszug oder Export
//!   in einen abgeschlossenen Monat bringt, werden als Nachtrag festgehalten (nicht abgelehnt –
//!   die Bank hat sie gebucht) und als Aufgabe gemeldet.

use super::stand::{self, Festgehalten, KontoMonat, Status};
use super::{ART_NACHTRAG, KONTROLLBUCHUNG_TEXT, QUELLE_GEZAEHLT};
use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::erfassen::{self, BuchungEingabe, Erfasst};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use time::OffsetDateTime;

/// Ein gültiger (nicht wieder geöffneter) Abschluss.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abschluss {
    pub id: i64,
    pub monat: Monat,
    /// Zeitpunkt wie gespeichert (UTC)
    pub abgeschlossen: String,
    pub bemerkung: String,
    /// Höchste Nachtrag-Nummer zum Zeitpunkt des Abschlusses: spätere Nachträge sind „seit Abschluss“.
    pub nachtrag_stand: i64,
}

fn jetzt() -> String {
    zeit_schreiben(OffsetDateTime::now_utc())
}

/// Bezug einer Aufgabe auf einen Monat: Id = Jahr × 100 + Monat (202611).
pub fn monat_bezug(monat: Monat) -> Bezug {
    Bezug {
        art: "monat".into(),
        id: monat.jahr as i64 * 100 + monat.monat as i64,
    }
}

/// Der gültige Abschluss eines Monats, falls es einen gibt.
pub fn abschluss_von(h: &Haushalt, monat: Monat) -> Ergebnis<Option<Abschluss>> {
    Ok(h.conn
        .query_row(
            "SELECT id, abgeschlossen, bemerkung, nachtrag_stand FROM abschluss
             WHERE monat = ?1 AND wieder_geoeffnet IS NULL ORDER BY id DESC LIMIT 1",
            params![monat.text()],
            |r| {
                Ok(Abschluss {
                    id: r.get(0)?,
                    monat,
                    abgeschlossen: r.get(1)?,
                    bemerkung: r.get(2)?,
                    nachtrag_stand: r.get(3)?,
                })
            },
        )
        .optional()?)
}

/// Der späteste abgeschlossene Monat.
pub fn abgeschlossen_bis(h: &Haushalt) -> Ergebnis<Option<Monat>> {
    let text: Option<String> = h.conn.query_row(
        "SELECT MAX(monat) FROM abschluss WHERE wieder_geoeffnet IS NULL",
        [],
        |r| r.get(0),
    )?;
    Ok(text.as_deref().and_then(Monat::lesen))
}

/// Ist das Konto an diesem Tag gesperrt, weil der Monat (oder ein späterer) abgeschlossen ist?
/// Konten, die beim Abschluss noch nicht dabei waren, sind nicht gesperrt.
pub fn ist_abgeschlossen(h: &Haushalt, konto_id: i64, tag: Tag) -> Ergebnis<bool> {
    Ok(sperrender_abschluss(h, konto_id, tag)?.is_some())
}

/// Der früheste gültige Abschluss ab dem Monat des Tages, in dem das Konto festgehalten ist.
fn sperrender_abschluss(h: &Haushalt, konto_id: i64, tag: Tag) -> Ergebnis<Option<Abschluss>> {
    let monat: Option<String> = h
        .conn
        .query_row(
            "SELECT a.monat FROM abschluss a JOIN abschluss_konto k ON k.abschluss_id = a.id
             WHERE a.wieder_geoeffnet IS NULL AND k.konto_id = ?1 AND a.monat >= ?2
             ORDER BY a.monat LIMIT 1",
            params![konto_id, Monat::von(tag).text()],
            |r| r.get(0),
        )
        .optional()?;
    match monat.as_deref().and_then(Monat::lesen) {
        Some(m) => abschluss_von(h, m),
        None => Ok(None),
    }
}

/// Für Erfassen von Hand: darf an diesem Tag auf das Konto gebucht werden?
/// Nein in einem abgeschlossenen Monat – außer gerade wird dort ein Nachtrag erfasst.
pub fn buchen_pruefen(h: &Haushalt, konto_id: i64, tag: Tag) -> Ergebnis<()> {
    let Some(a) = sperrender_abschluss(h, konto_id, tag)? else {
        return Ok(());
    };
    let freigegeben: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM abschluss_nachtrag WHERE konto_id = ?1 AND in_arbeit = 1)",
        params![konto_id],
        |r| r.get(0),
    )?;
    if freigegeben {
        return Ok(());
    }
    let bis = abgeschlossen_bis(h)?.unwrap_or(a.monat);
    Err(Fehler::Ungueltig(format!(
        "{} ist abgeschlossen. Buchungen bis {} gehen nur noch als Nachtrag mit Begründung (Geld › Monatsabschluss).",
        a.monat.titel(),
        datum::anzeigen(bis.letzter())
    )))
}

/// Gespeicherter Stand eines Kontos beim Abschluss.
pub fn festgehalten(
    h: &Haushalt,
    abschluss_id: i64,
    konto_id: i64,
) -> Ergebnis<Option<Festgehalten>> {
    Ok(h.conn
        .query_row(
            "SELECT anfang_cent, eingaenge_cent, ausgaenge_cent, ende_cent, nachweis_bis, nachweis_cent, status
             FROM abschluss_konto WHERE abschluss_id = ?1 AND konto_id = ?2",
            params![abschluss_id, konto_id],
            |r| {
                let bis: Option<String> = r.get(4)?;
                let cent: Option<i64> = r.get(5)?;
                Ok(Festgehalten {
                    anfang: Cent::new(r.get(0)?),
                    eingaenge: Cent::new(r.get(1)?),
                    ausgaenge: Cent::new(r.get(2)?),
                    ende: Cent::new(r.get(3)?),
                    nachweis: match (bis.as_deref().and_then(datum::lesen), cent) {
                        (Some(t), Some(c)) => Some((t, Cent::new(c))),
                        _ => None,
                    },
                    status: r.get(6)?,
                })
            },
        )
        .optional()?)
}

/// Ein Nachtrag, wie er angezeigt wird.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nachtrag {
    pub id: i64,
    pub konto_id: i64,
    pub umsatz_id: Option<i64>,
    pub datum: Tag,
    pub betrag: Cent,
    pub text: String,
    pub grund: String,
    pub quelle: String,
    pub geprueft: bool,
}

/// Nachträge eines Kontos bis zum Ende eines abgeschlossenen Monats, die nach dessen Abschluss kamen.
pub fn nachtraege_seit(
    h: &Haushalt,
    a: &Abschluss,
    konto_id: Option<i64>,
) -> Ergebnis<Vec<Nachtrag>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, konto_id, umsatz_id, datum, betrag_cent, text, grund, quelle, geprueft
         FROM abschluss_nachtrag
         WHERE id > ?1 AND datum <= ?2 AND in_arbeit = 0 AND (?3 IS NULL OR konto_id = ?3)
         ORDER BY datum, id",
    )?;
    let liste: Vec<Option<Nachtrag>> = stmt
        .query_map(
            params![a.nachtrag_stand, datum::iso(a.monat.letzter()), konto_id],
            |r| {
                let tag: String = r.get(3)?;
                let n = Nachtrag {
                    id: r.get(0)?,
                    konto_id: r.get(1)?,
                    umsatz_id: r.get(2)?,
                    datum: Tag::MIN,
                    betrag: Cent::new(r.get(4)?),
                    text: r.get(5)?,
                    grund: r.get(6)?,
                    quelle: r.get(7)?,
                    geprueft: r.get(8)?,
                };
                Ok(datum::lesen(&tag).map(|datum| Nachtrag { datum, ..n }))
            },
        )?
        .collect::<Result<_, _>>()?;
    Ok(liste.into_iter().flatten().collect())
}

/// Vergleich „beim Abschluss“ ↔ „jetzt“ für ein Konto eines abgeschlossenen Monats.
pub fn seit_abschluss(
    h: &Haushalt,
    a: &Abschluss,
    km: &KontoMonat,
) -> Ergebnis<Option<stand::SeitAbschluss>> {
    let Some(f) = festgehalten(h, a.id, km.konto.id)? else {
        return Ok(None);
    };
    let begruendet: Cent = nachtraege_seit(h, a, Some(km.konto.id))?
        .iter()
        .map(|n| n.betrag)
        .sum();
    Ok(Some(stand::seit_abschluss(f, km.ende_cent(), begruendet)))
}

/// Was einem Abschluss im Weg steht.
#[derive(Clone, Debug, PartialEq)]
pub struct Hindernisse {
    /// Fehlt etwas Grundsätzliches (Monat läuft noch, Vormonat offen, schon abgeschlossen) – Satz dazu.
    pub grundsaetzlich: Option<String>,
    /// Konten mit Differenz.
    pub differenzen: Vec<KontoMonat>,
    /// Konten ohne (vollständigen) Nachweis – nur mit Bestätigung.
    pub ohne_nachweis: Vec<KontoMonat>,
}

pub fn hindernisse(
    h: &Haushalt,
    monat: Monat,
    heute: Tag,
    zeilen: &[KontoMonat],
) -> Ergebnis<Hindernisse> {
    let grundsaetzlich = if abschluss_von(h, monat)?.is_some() {
        Some(format!("{} ist schon abgeschlossen.", monat.titel()))
    } else if heute <= monat.letzter() {
        Some(format!(
            "{} läuft noch bis {}. Abschließen geht ab {}.",
            monat.titel(),
            datum::anzeigen(monat.letzter()),
            datum::anzeigen(monat.letzter() + time::Duration::days(1))
        ))
    } else if zeilen.is_empty() {
        Some(format!("Für {} gibt es keine Konten.", monat.titel()))
    } else {
        let vormonat = monat.plus(-1);
        match stand::erster_monat(h)? {
            Some(erster) if vormonat >= erster && abschluss_von(h, vormonat)?.is_none() => {
                Some(format!("Bitte zuerst {} abschließen.", vormonat.titel()))
            }
            _ => None,
        }
    };
    Ok(Hindernisse {
        grundsaetzlich,
        differenzen: zeilen
            .iter()
            .filter(|z| z.status == Status::Differenz)
            .cloned()
            .collect(),
        ohne_nachweis: zeilen
            .iter()
            .filter(|z| matches!(z.status, Status::KeinNachweis | Status::Offen))
            .cloned()
            .collect(),
    })
}

fn namen(zeilen: &[KontoMonat]) -> String {
    zeilen
        .iter()
        .map(|z| z.konto.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Schließt einen Monat ab (Abnahmefall 17: mit Differenz bleibt er offen).
///
/// Konten ohne Nachweis verhindern den Abschluss, bis `ohne_nachweis_bestaetigt` gesetzt ist;
/// sie werden dann als „ohne Nachweis“ festgehalten. Gibt den fertigen Satz für die Oberfläche zurück.
pub fn abschliessen(
    h: &Haushalt,
    monat: Monat,
    heute: Tag,
    ohne_nachweis_bestaetigt: bool,
) -> Ergebnis<String> {
    h.schreibbar()?;
    let zeilen = stand::monat_rechnen(h, monat, heute)?;
    let hin = hindernisse(h, monat, heute, &zeilen)?;
    if let Some(satz) = hin.grundsaetzlich {
        return Err(Fehler::Ungueltig(satz));
    }
    if !hin.differenzen.is_empty() {
        let liste = hin
            .differenzen
            .iter()
            .map(|z| {
                format!(
                    "{} {}",
                    z.konto.name,
                    stand::betrag(
                        z.abweichung
                            .as_ref()
                            .map(|v| v.differenz)
                            .unwrap_or_default(),
                        &z.konto.waehrung
                    )
                    .text
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Fehler::Ungueltig(format!(
            "{} bleibt offen: Differenz zum Nachweis bei {liste}. Bitte erst klären (fehlende Buchung erfassen oder Kontrollbuchung anlegen).",
            monat.titel()
        )));
    }
    if !hin.ohne_nachweis.is_empty() && !ohne_nachweis_bestaetigt {
        return Err(Fehler::Ungueltig(format!(
            "Ohne Nachweis: {}. Zum Abschließen bitte ausdrücklich bestätigen.",
            namen(&hin.ohne_nachweis)
        )));
    }

    let schritt = h.schritt()?;
    let stand_nachtrag: i64 = h.conn.query_row(
        "SELECT COALESCE(MAX(id), 0) FROM abschluss_nachtrag",
        [],
        |r| r.get(0),
    )?;
    let bemerkung = if hin.ohne_nachweis.is_empty() {
        String::new()
    } else {
        format!("Ohne Nachweis abgeschlossen: {}", namen(&hin.ohne_nachweis))
    };
    h.conn.execute(
        "INSERT INTO abschluss(monat, abgeschlossen, quelle, bemerkung, nachtrag_stand)
         VALUES (?1, ?2, 'hand', ?3, ?4)",
        params![monat.text(), jetzt(), bemerkung, stand_nachtrag],
    )?;
    let id = h.conn.last_insert_rowid();
    for z in &zeilen {
        let n = z.massgeblich();
        h.conn.execute(
            "INSERT INTO abschluss_konto(abschluss_id, konto_id, anfang_cent, eingaenge_cent,
                 ausgaenge_cent, ende_cent, nachweis_bis, nachweis_cent, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                z.konto.id,
                z.anfang_cent().als_cent(),
                z.eingaenge.als_cent(),
                z.ausgaenge.als_cent(),
                z.ende_cent().als_cent(),
                n.map(|v| datum::iso(v.nachweis.bis)),
                n.map(|v| v.nachweis.endsaldo.als_cent()),
                if z.status == Status::Stimmt {
                    "stimmt"
                } else {
                    "ohne_nachweis"
                }
            ],
        )?;
    }
    aufgaben::erledigen_per_schluessel(h, &super::aufgaben::schluessel_monat(monat), Quelle::Hand)?;
    let mut satz = format!(
        "{} abgeschlossen. Buchungen bis {} gehen ab jetzt nur noch als Nachtrag mit Begründung.",
        monat.titel(),
        datum::anzeigen(monat.letzter())
    );
    if !bemerkung.is_empty() {
        satz.push_str(&format!(" {bemerkung}."));
    }
    h.protokollieren(Quelle::Hand, "abschluss", &satz)?;
    schritt.commit()?;
    Ok(satz)
}

/// Öffnet den zuletzt abgeschlossenen Monat wieder – nur mit Grund; steht im Protokoll.
pub fn wieder_oeffnen(h: &Haushalt, monat: Monat, grund: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let grund = grund.trim();
    if grund.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte einen Grund angeben, warum der Monat wieder geöffnet wird.".into(),
        ));
    }
    let Some(a) = abschluss_von(h, monat)? else {
        return Err(Fehler::Ungueltig(format!(
            "{} ist nicht abgeschlossen.",
            monat.titel()
        )));
    };
    if let Some(spaeter) = abgeschlossen_bis(h)?
        && spaeter > monat
    {
        return Err(Fehler::Ungueltig(format!(
            "Bitte zuerst {} wieder öffnen – Monate werden der Reihe nach geöffnet.",
            spaeter.titel()
        )));
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "UPDATE abschluss SET wieder_geoeffnet = ?2, grund_oeffnen = ?3 WHERE id = ?1",
        params![a.id, jetzt(), grund],
    )?;
    let satz = format!("{} wieder geöffnet. Grund: {grund}", monat.titel());
    h.protokollieren(Quelle::Hand, "abschluss", &satz)?;
    schritt.commit()?;
    Ok(satz)
}

/// Eingabe „Nachtrag erfassen“ (Seitenpanel im abgeschlossenen Monat). Alles als Text wie getippt.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct NachtragEingabe {
    pub konto_id: i64,
    /// „31.10.2026“
    pub datum: String,
    /// Ohne Vorzeichen
    pub betrag: String,
    /// „ausgabe“ oder „einnahme“
    pub richtung: String,
    /// Gegenpartei oder Zweck, z. B. „Parkhaus Zentrum“
    pub text: String,
    /// Warum kommt die Buchung erst jetzt? Pflicht.
    pub grund: String,
}

/// Bucht eine Buchung in einem abgeschlossenen Monat als Nachtrag mit Begründung.
/// Gebucht wird über die normale Erfassen-Funktion (Quelle „hand“); der Nachtrag macht die
/// Änderung am abgeschlossenen Monat sichtbar. Gibt die Nummer des Nachtrags zurück.
pub fn nachtrag_erfassen(h: &Haushalt, e: &NachtragEingabe, heute: Tag) -> Ergebnis<i64> {
    h.schreibbar()?;
    let grund = e.grund.trim();
    if grund.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte begründen, warum die Buchung erst nach dem Abschluss kommt.".into(),
        ));
    }
    let tag = datum::lesen(&e.datum).ok_or_else(|| {
        Fehler::Ungueltig("Bitte ein gültiges Datum eingeben, z. B. 31.10.2026.".into())
    })?;
    let Some(a) = sperrender_abschluss(h, e.konto_id, tag)? else {
        return Err(Fehler::Ungueltig(format!(
            "Der {} liegt in keinem abgeschlossenen Monat. Bitte normal über „+ Neu“ buchen.",
            datum::anzeigen(tag)
        )));
    };
    let text = e.text.trim();
    let schritt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO abschluss_nachtrag(abschluss_id, konto_id, datum, betrag_cent, text, grund,
             quelle, erfasst, in_arbeit, geprueft)
         VALUES (?1, ?2, ?3, 0, ?4, ?5, 'hand', ?6, 1, 1)",
        params![a.id, e.konto_id, datum::iso(tag), text, grund, jetzt()],
    )?;
    let nachtrag_id = h.conn.last_insert_rowid();
    let erfasst = erfassen::buchung_erfassen(
        h,
        &BuchungEingabe {
            konto_id: e.konto_id,
            datum: e.datum.clone(),
            betrag: e.betrag.clone(),
            richtung: e.richtung.clone(),
            gegenpartei: String::new(),
            zweck: text.to_string(),
            kategorie_id: None,
            notiz: format!("Nachtrag nach Abschluss {}: {grund}", a.monat.titel()),
        },
        heute,
    )?;
    let umsatz_id = erfasst.umsatz_ids[0];
    let betrag: i64 = h.conn.query_row(
        "SELECT betrag_cent FROM umsatz WHERE id = ?1",
        params![umsatz_id],
        |r| r.get(0),
    )?;
    h.conn.execute(
        "UPDATE abschluss_nachtrag SET umsatz_id = ?2, betrag_cent = ?3, in_arbeit = 0 WHERE id = ?1",
        params![nachtrag_id, umsatz_id, betrag],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "abschluss",
        &format!(
            "Nachtrag im abgeschlossenen {}: {} am {} ({text}). Grund: {grund}",
            a.monat.titel(),
            Cent::new(betrag).anzeigen(),
            datum::anzeigen(tag)
        ),
    )?;
    schritt.commit()?;
    Ok(nachtrag_id)
}

/// Begründet eine Änderung im abgeschlossenen Monat, die ohne Nachtrag entstanden ist
/// (z. B. eine entfallene Vormerkung). Hält den unbegründeten Betrag als Nachtrag fest.
pub fn begruenden(
    h: &Haushalt,
    monat: Monat,
    konto_id: i64,
    grund: &str,
    heute: Tag,
) -> Ergebnis<String> {
    h.schreibbar()?;
    let grund = grund.trim();
    if grund.is_empty() {
        return Err(Fehler::Ungueltig("Bitte einen Grund angeben.".into()));
    }
    let Some(a) = abschluss_von(h, monat)? else {
        return Err(Fehler::Ungueltig(format!(
            "{} ist nicht abgeschlossen.",
            monat.titel()
        )));
    };
    let konto = stand::konten_im_monat(h, monat)?
        .into_iter()
        .find(|k| k.id == konto_id)
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gehört nicht zu diesem Monat.".into()))?;
    let km = stand::konto_monat(h, &konto, monat, heute)?;
    let Some(s) = seit_abschluss(h, &a, &km)? else {
        return Err(Fehler::Ungueltig(
            "Dieses Konto war beim Abschluss nicht dabei.".into(),
        ));
    };
    if s.unbegruendet == Cent::NULL {
        return Err(Fehler::Ungueltig(
            "Hier gibt es keine unbegründete Differenz.".into(),
        ));
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO abschluss_nachtrag(abschluss_id, konto_id, datum, betrag_cent, text, grund, quelle, erfasst)
         VALUES (?1, ?2, ?3, ?4, 'Änderung nach dem Abschluss', ?5, 'hand', ?6)",
        params![
            a.id,
            konto_id,
            datum::iso(monat.letzter()),
            s.unbegruendet.als_cent(),
            grund,
            jetzt()
        ],
    )?;
    let satz = format!(
        "Differenz {} bei {} im {} begründet: {grund}",
        stand::betrag(s.unbegruendet, &konto.waehrung).text,
        konto.name,
        monat.titel()
    );
    h.protokollieren(Quelle::Hand, "abschluss", &satz)?;
    schritt.commit()?;
    Ok(satz)
}

/// Gleicht eine Differenz zum Nachweis durch eine Buchung von Hand aus – nur nach Bestätigung
/// in der Oberfläche. Betrag = Differenz, Tag = Tag des Nachweises, Text „Kontrollbuchung Monatsabschluss“.
pub fn kontrollbuchung(h: &Haushalt, konto_id: i64, monat: Monat, heute: Tag) -> Ergebnis<Erfasst> {
    h.schreibbar()?;
    if abschluss_von(h, monat)?.is_some() {
        return Err(Fehler::Ungueltig(format!(
            "{} ist abgeschlossen. Änderungen gehen nur als Nachtrag.",
            monat.titel()
        )));
    }
    let konto = stand::konten_im_monat(h, monat)?
        .into_iter()
        .find(|k| k.id == konto_id)
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gehört nicht zu diesem Monat.".into()))?;
    let km = stand::konto_monat(h, &konto, monat, heute)?;
    let Some(v) = km.abweichung else {
        return Err(Fehler::Ungueltig(format!(
            "Bei {} gibt es im {} keine Differenz.",
            konto.name,
            monat.titel()
        )));
    };
    let kategorie_id = crate::kategorien::id_von(h, "sonstiges").ok();
    let woher = if v.nachweis.laut_app() {
        format!(
            "Stand laut Banking-App am {}",
            datum::anzeigen(v.nachweis.bis)
        )
    } else if v.nachweis.gezaehlt() {
        format!("gezählter Bestand am {}", datum::anzeigen(v.nachweis.bis))
    } else {
        format!("Kontoauszug bis {}", datum::anzeigen(v.nachweis.bis))
    };
    erfassen::buchung_erfassen(
        h,
        &BuchungEingabe {
            konto_id,
            datum: datum::iso(v.nachweis.bis),
            betrag: v.differenz.betrag().zahl(),
            richtung: if v.differenz.ist_negativ() {
                "ausgabe".into()
            } else {
                "einnahme".into()
            },
            gegenpartei: String::new(),
            zweck: KONTROLLBUCHUNG_TEXT.into(),
            kategorie_id,
            notiz: format!(
                "Gleicht die Differenz zum Nachweis aus: {woher} {}, Programm {}.",
                stand::betrag(v.nachweis.endsaldo, &konto.waehrung).text,
                stand::betrag(v.programm, &konto.waehrung).text
            ),
        },
        heute,
    )
}

/// Hält einen gezählten Bestand (Bargeld) als Nachweis fest – am Monatsende oder heute.
/// Ein zweites Zählen am selben Tag ersetzt das erste.
pub fn bestand_zaehlen(
    h: &Haushalt,
    konto_id: i64,
    monat: Monat,
    betrag: &str,
    heute: Tag,
) -> Ergebnis<String> {
    h.schreibbar()?;
    if abschluss_von(h, monat)?.is_some() {
        return Err(Fehler::Ungueltig(format!(
            "{} ist abgeschlossen.",
            monat.titel()
        )));
    }
    let konto = stand::konten_im_monat(h, monat)?
        .into_iter()
        .find(|k| k.id == konto_id)
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gehört nicht zu diesem Monat.".into()))?;
    if !konto.von_hand() {
        return Err(Fehler::Ungueltig(format!(
            "{} hat Kontoauszüge. Gezählt wird nur, was von Hand geführt wird (Bargeld).",
            konto.name
        )));
    }
    let wert: Cent = betrag
        .trim()
        .parse()
        .map_err(|e: crate::geld::KeinBetrag| Fehler::Ungueltig(e.to_string()))?;
    let tag = monat.letzter().min(heute);
    let schritt = h.schritt()?;
    h.conn.execute(
        "DELETE FROM nachweis WHERE konto_id = ?1 AND bis = ?2 AND quelle = ?3",
        params![konto_id, datum::iso(tag), QUELLE_GEZAEHLT],
    )?;
    crate::buchungen::nachweis_erfassen(h, konto_id, tag, wert, QUELLE_GEZAEHLT)?;
    let satz = format!(
        "{} am {} gezählt: {}.",
        konto.name,
        datum::anzeigen(tag),
        stand::betrag(wert, &konto.waehrung).text
    );
    h.protokollieren(Quelle::Hand, "abschluss", &satz)?;
    schritt.commit()?;
    Ok(satz)
}

/// Verknüpft eine Buchung mit ihrem Beleg (Dokument aus dem Eingang). Mehrfach aufrufbar.
pub fn beleg_verknuepfen(
    h: &Haushalt,
    umsatz_id: i64,
    dokument_id: i64,
    quelle: Quelle,
) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT OR IGNORE INTO umsatz_beleg(umsatz_id, dokument_id, vermerkt, quelle) VALUES (?1, ?2, ?3, ?4)",
        params![umsatz_id, dokument_id, jetzt(), quelle.als_text()],
    )?;
    Ok(())
}

/// Vermerkt, dass für diese Buchung kein Beleg nötig ist (z. B. Wocheneinkauf).
pub fn beleg_nicht_noetig(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    let vorhanden: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM umsatz WHERE id = ?1)",
        params![umsatz_id],
        |r| r.get(0),
    )?;
    if !vorhanden {
        return Err(Fehler::Ungueltig("Diese Buchung gibt es nicht.".into()));
    }
    h.conn.execute(
        "INSERT OR IGNORE INTO umsatz_beleg(umsatz_id, dokument_id, vermerkt, quelle) VALUES (?1, NULL, ?2, 'hand')",
        params![umsatz_id, jetzt()],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "abschluss",
        &format!("Kein Beleg nötig für Buchung {umsatz_id}"),
    )?;
    schritt.commit()
}

/// Nach jedem Buchen (Haken für `buchungen::nach_dem_buchen`): Umsätze in einem abgeschlossenen
/// Monat werden als Nachtrag festgehalten. Ein gerade von Hand erfasster Nachtrag bekommt seinen
/// Umsatz; alles andere (Auszug, Export) wird als „nach dem Abschluss eingelesen“ festgehalten und
/// in „Zu erledigen“ gemeldet. Mehrfach aufrufbar: jeder Umsatz höchstens ein Nachtrag.
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    for &id in neue_umsaetze {
        let roh: Option<(i64, String, i64, String, String)> = h
            .conn
            .query_row(
                "SELECT konto_id, datum, betrag_cent, gegenpartei, verwendungszweck FROM umsatz WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((konto_id, tag, cent, gegenpartei, zweck)) = roh else {
            continue;
        };
        let Some(tag) = datum::lesen(&tag) else {
            continue;
        };
        let Some(a) = sperrender_abschluss(h, konto_id, tag)? else {
            continue;
        };
        let schon: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM abschluss_nachtrag WHERE umsatz_id = ?1)",
            params![id],
            |r| r.get(0),
        )?;
        if schon {
            continue;
        }
        let in_arbeit: Option<i64> = h
            .conn
            .query_row(
                "SELECT id FROM abschluss_nachtrag WHERE konto_id = ?1 AND in_arbeit = 1 AND umsatz_id IS NULL
                 ORDER BY id DESC LIMIT 1",
                params![konto_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(n) = in_arbeit {
            h.conn.execute(
                "UPDATE abschluss_nachtrag SET umsatz_id = ?2, betrag_cent = ?3 WHERE id = ?1",
                params![n, id, cent],
            )?;
            continue;
        }
        let text = if gegenpartei.trim().is_empty() {
            zweck
        } else {
            gegenpartei
        };
        h.conn.execute(
            "INSERT INTO abschluss_nachtrag(abschluss_id, konto_id, umsatz_id, datum, betrag_cent, text,
                 grund, quelle, erfasst, geprueft)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'Nach dem Abschluss eingelesen', 'automatik', ?7, 0)",
            params![a.id, konto_id, id, datum::iso(tag), cent, text, jetzt()],
        )?;
        let nachtrag_id = h.conn.last_insert_rowid();
        let konto: String = h.conn.query_row(
            "SELECT name FROM konto WHERE id = ?1",
            params![konto_id],
            |r| r.get(0),
        )?;
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &format!("{ART_NACHTRAG}:{nachtrag_id}"),
                art: ART_NACHTRAG,
                titel: &format!(
                    "Nachtrag im abgeschlossenen {}: {konto} {}",
                    Monat::von(tag).titel(),
                    Cent::new(cent).anzeigen()
                ),
                text: &format!(
                    "„{text}“ am {} kam erst nach dem Abschluss dazu. Der Monat zeigt ihn als Nachtrag.",
                    datum::anzeigen(tag)
                ),
                wichtig: false,
                faellig: None,
                bezug: Some(monat_bezug(a.monat)),
                antworten: vec![Antwort {
                    kennung: "ok".into(),
                    text: "Ist in Ordnung".into(),
                }],
            },
            false,
        )?;
    }
    Ok(())
}

/// Einträge des Änderungsprotokolls zum Monatsabschluss, ältester zuerst
/// (abgeschlossen, wieder geöffnet, Nachträge, gezählte Bestände).
pub fn verlauf(h: &Haushalt) -> Ergebnis<Vec<String>> {
    let mut stmt = h
        .conn
        .prepare("SELECT inhalt FROM protokoll WHERE art = 'abschluss' ORDER BY id")?;
    let liste = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}
