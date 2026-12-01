//! S5 · Nebenkostenabrechnung prüfen: Fristen, nicht umlagefähige Posten, Plausibilität je m²,
//! Einwandbetrag, Widerspruch als Entwurf. Siehe docs/PLAN-SCHRITT-3.md.
//!
//! Für Mieter. Eine Abrechnung kommt aus dem Eingang (Dokumentart `nebenkosten`, Text-PDF wird
//! gelesen, siehe [`lesen`]) oder wird von Hand erfasst. Was nicht sicher im Text steht, bleibt leer
//! und wird im Seitenpanel ergänzt. Die Bewertung ([`bewerten`]) ist die eine Rechenstelle für
//! alle Zahlen dieser Seite; jede hat einen Rechenweg. Das Programm verschickt nichts: Der Einwand
//! ist ein Entwurf ([`widerspruch`]).

pub mod ansicht;
pub mod arten;
pub mod bewerten;
pub mod lesen;

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::schreiben::{self, Schreiben};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

pub const ART_EINWAND: &str = "nebenkosten.einwand";
pub const DOKUMENTART: &str = "nebenkosten";

/// Eine gespeicherte Abrechnung.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abrechnung {
    pub id: i64,
    pub vermieter: String,
    pub vermieter_anschrift: String,
    pub objekt: String,
    pub von: Option<Tag>,
    pub bis: Option<Tag>,
    pub zugang: Option<Tag>,
    /// Hundertstel m².
    pub flaeche: Option<i64>,
    pub gesamtflaeche: Option<i64>,
    pub kosten: Option<Cent>,
    pub vorauszahlungen: Option<Cent>,
    /// Positiv = Nachzahlung, negativ = Erstattung.
    pub ergebnis: Option<Cent>,
    pub dokument_id: Option<i64>,
    /// `erhoben` oder `verzichtet`.
    pub einwand: Option<String>,
    pub einwand_am: Option<Tag>,
    pub notiz: String,
    pub quelle: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posten {
    pub id: i64,
    pub bezeichnung: String,
    /// Kennung aus [`arten::ARTEN`]; leer = unbekannt.
    pub art: String,
    /// programm, hand, ki, vorschlag.
    pub art_herkunft: String,
    pub gesamt: Option<Cent>,
    pub schluessel: String,
    pub anteil: Cent,
}

impl Abrechnung {
    /// „Nebenkosten 2025“ – nach dem Jahr des Zeitraumendes.
    pub fn titel(&self) -> String {
        match self.bis {
            Some(b) => format!("Nebenkosten {}", b.year()),
            None => "Nebenkostenabrechnung".into(),
        }
    }
}

fn tag_spalte(wert: Option<String>) -> Option<Tag> {
    wert.as_deref().and_then(datum::lesen)
}

pub fn laden(h: &Haushalt, id: i64) -> Ergebnis<Abrechnung> {
    h.conn
        .query_row(
            "SELECT id, vermieter, vermieter_anschrift, objekt, zeitraum_von, zeitraum_bis, zugang,
                    flaeche_hundertstel, gesamtflaeche_hundertstel, kosten_cent, vorauszahlungen_cent,
                    ergebnis_cent, dokument_id, einwand, einwand_am, notiz, quelle
             FROM nk_abrechnung WHERE id = ?1",
            params![id],
            |r| {
                Ok(Abrechnung {
                    id: r.get(0)?,
                    vermieter: r.get(1)?,
                    vermieter_anschrift: r.get(2)?,
                    objekt: r.get(3)?,
                    von: tag_spalte(r.get(4)?),
                    bis: tag_spalte(r.get(5)?),
                    zugang: tag_spalte(r.get(6)?),
                    flaeche: r.get(7)?,
                    gesamtflaeche: r.get(8)?,
                    kosten: r.get::<_, Option<i64>>(9)?.map(Cent::new),
                    vorauszahlungen: r.get::<_, Option<i64>>(10)?.map(Cent::new),
                    ergebnis: r.get::<_, Option<i64>>(11)?.map(Cent::new),
                    dokument_id: r.get(12)?,
                    einwand: r.get(13)?,
                    einwand_am: tag_spalte(r.get(14)?),
                    notiz: r.get(15)?,
                    quelle: r.get(16)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diese Abrechnung gibt es nicht mehr.".into()))
}

/// Alle Abrechnungen, neueste zuerst.
pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Abrechnung>> {
    let mut stmt = h.conn.prepare(
        "SELECT id FROM nk_abrechnung ORDER BY COALESCE(zeitraum_bis, zugang, erstellt) DESC, id DESC",
    )?;
    let ids: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.into_iter().map(|id| laden(h, id)).collect()
}

pub fn posten(h: &Haushalt, abrechnung_id: i64) -> Ergebnis<Vec<Posten>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, bezeichnung, art, art_herkunft, gesamt_cent, schluessel, anteil_cent
         FROM nk_posten WHERE abrechnung_id = ?1 ORDER BY sortierung, id",
    )?;
    let liste = stmt
        .query_map(params![abrechnung_id], |r| {
            Ok(Posten {
                id: r.get(0)?,
                bezeichnung: r.get(1)?,
                art: r.get(2)?,
                art_herkunft: r.get(3)?,
                gesamt: r.get::<_, Option<i64>>(4)?.map(Cent::new),
                schluessel: r.get(5)?,
                anteil: Cent::new(r.get(6)?),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

// ───────────────────────── Einstellungen ─────────────────────────

pub(crate) fn zahl(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    let standard = einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(0);
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|w| *w >= 0)
        .unwrap_or(standard))
}

/// Vergleichswerte „kennung=Cent; …“ → (Kennung, Cent je m² und Monat). Ungültiges wird übergangen.
pub fn vergleichswerte_lesen(text: &str) -> Vec<(String, i64)> {
    text.split([';', '\n'])
        .filter_map(|teil| {
            let (k, w) = teil.split_once('=')?;
            let k = k.trim().to_lowercase();
            let w: i64 = w.trim().parse().ok()?;
            (arten::ARTEN.iter().any(|a| a.vergleich == Some(k.as_str()))
                && (0..=10_000).contains(&w))
            .then_some((k, w))
        })
        .collect()
}

/// Was die Bewertung aus den Einstellungen braucht.
#[derive(Clone, Debug, Default)]
pub struct Vergleich {
    pub werte: Vec<(String, i64)>,
    pub quelle: String,
    pub stand: String,
    pub abweichung_prozent: i64,
}

pub fn vergleich(h: &Haushalt) -> Ergebnis<Vergleich> {
    Ok(Vergleich {
        werte: vergleichswerte_lesen(&einstellungen::lesen(h, "nebenkosten.vergleichswerte")?),
        quelle: einstellungen::lesen(h, "nebenkosten.vergleich_quelle")?,
        stand: einstellungen::lesen(h, "nebenkosten.vergleich_stand")?,
        abweichung_prozent: zahl(h, "nebenkosten.abweichung_prozent")?,
    })
}

/// Setzt eine Einstellung `nebenkosten.…` und prüft den Wert.
pub fn einstellung_setzen(h: &Haushalt, schluessel: &str, wert: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let wert = wert.trim();
    match schluessel {
        "nebenkosten.vergleichswerte" => {
            let gelesen = vergleichswerte_lesen(wert);
            let teile = wert
                .split([';', '\n'])
                .filter(|t| !t.trim().is_empty())
                .count();
            if gelesen.len() != teile {
                return Err(Fehler::Ungueltig(
                    "Bitte je Kostenart „kennung=Cent“ schreiben, getrennt mit Semikolon, z. B. „grundsteuer=18; wasser=29“.".into(),
                ));
            }
        }
        "nebenkosten.abweichung_prozent" | "nebenkosten.vorlauf_tage" => {
            if !wert.parse::<i64>().is_ok_and(|z| (0..=1000).contains(&z)) {
                return Err(Fehler::Ungueltig(
                    "Bitte eine ganze Zahl von 0 bis 1000 eingeben.".into(),
                ));
            }
        }
        "nebenkosten.vergleich_quelle" | "nebenkosten.vergleich_stand" => {
            if wert.is_empty() || wert.chars().count() > 300 {
                return Err(Fehler::Ungueltig(
                    "Bitte Quelle und Stand angeben (höchstens 300 Zeichen).".into(),
                ));
            }
        }
        _ => {
            return Err(Fehler::Ungueltig(
                "Diese Einstellung gibt es hier nicht.".into(),
            ));
        }
    }
    einstellungen::setzen(h, schluessel, wert)
}

// ───────────────────────── Speichern ─────────────────────────

/// Ein Posten aus dem Seitenpanel. Beträge als Text, wie getippt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostenEingabe {
    pub id: Option<i64>,
    pub bezeichnung: String,
    /// Kennung der Kostenart oder leer.
    pub art: String,
    /// Kosten des Hauses; leer = nicht angegeben.
    pub gesamt: String,
    pub schluessel: String,
    /// Anteil der Wohnung, z. B. „174,00“.
    pub anteil: String,
}

/// Eingabe aus dem Seitenpanel. Alle Werte als Text, wie getippt; der Kern prüft und liest sie.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbrechnungEingabe {
    pub id: Option<i64>,
    pub vermieter: String,
    pub vermieter_anschrift: String,
    pub objekt: String,
    pub von: String,
    pub bis: String,
    pub zugang: String,
    /// „72,50“ (m²).
    pub flaeche: String,
    pub gesamtflaeche: String,
    pub kosten: String,
    pub vorauszahlungen: String,
    /// Betrag ohne Vorzeichen; ob Nachzahlung oder Erstattung, sagt `ergebnis_art`.
    pub ergebnis: String,
    /// `nachzahlung` oder `erstattung`.
    pub ergebnis_art: String,
    pub notiz: String,
    pub posten: Vec<PostenEingabe>,
}

fn tag_eingabe(text: &str, was: &str) -> Ergebnis<Option<Tag>> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    datum::lesen(t).map(Some).ok_or_else(|| {
        Fehler::Ungueltig(format!("{was}: bitte als Datum angeben, z. B. 31.12.2025."))
    })
}

fn betrag_eingabe(text: &str, was: &str) -> Ergebnis<Option<Cent>> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<Cent>()
        .map(Some)
        .map_err(|e| Fehler::Ungueltig(format!("{was}: {e}")))
}

fn flaeche_eingabe(text: &str, was: &str) -> Ergebnis<Option<i64>> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    lesen::flaeche_lesen(t)
        .map(Some)
        .ok_or_else(|| Fehler::Ungueltig(format!("{was}: bitte in m² angeben, z. B. 72,50.")))
}

/// Speichert eine Abrechnung (neu oder geändert) mit allen Posten. Gibt die Kennung zurück.
pub fn speichern(h: &Haushalt, e: &AbrechnungEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let von = tag_eingabe(&e.von, "Beginn des Zeitraums")?;
    let bis = tag_eingabe(&e.bis, "Ende des Zeitraums")?;
    if let (Some(v), Some(b)) = (von, bis)
        && b < v
    {
        return Err(Fehler::Ungueltig(
            "Das Ende des Zeitraums liegt vor dem Beginn.".into(),
        ));
    }
    let zugang = tag_eingabe(&e.zugang, "Zugang")?;
    let flaeche = flaeche_eingabe(&e.flaeche, "Wohnfläche")?;
    let gesamtflaeche = flaeche_eingabe(&e.gesamtflaeche, "Gesamtfläche")?;
    let kosten = betrag_eingabe(&e.kosten, "Ihre Kosten")?;
    let vorauszahlungen = betrag_eingabe(&e.vorauszahlungen, "Vorauszahlungen")?.map(Cent::betrag);
    let ergebnis = betrag_eingabe(&e.ergebnis, "Ergebnis")?.map(|b| {
        if e.ergebnis_art == "erstattung" {
            -b.betrag()
        } else {
            b.betrag()
        }
    });
    let vermieter = e.vermieter.trim();
    if vermieter.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte angeben, wer abrechnet (Vermieter oder Hausverwaltung).".into(),
        ));
    }
    let mut posten = Vec::new();
    for p in &e.posten {
        let bezeichnung = p.bezeichnung.trim();
        if bezeichnung.is_empty() && p.anteil.trim().is_empty() {
            continue;
        }
        if bezeichnung.is_empty() {
            return Err(Fehler::Ungueltig(
                "Jeder Posten braucht eine Bezeichnung.".into(),
            ));
        }
        let anteil = betrag_eingabe(&p.anteil, &format!("Anteil bei „{bezeichnung}“"))?
            .ok_or_else(|| {
                Fehler::Ungueltig(format!("Bitte den Anteil bei „{bezeichnung}“ angeben."))
            })?;
        let gesamt = betrag_eingabe(&p.gesamt, &format!("Gesamtkosten bei „{bezeichnung}“"))?;
        let art = p.art.trim();
        if !art.is_empty() && arten::art(art).is_none() {
            return Err(Fehler::Ungueltig("Diese Kostenart gibt es nicht.".into()));
        }
        // Ohne Wahl erkennt das Programm die Art an der Bezeichnung (wie beim Lesen aus dem Text).
        let art = if art.is_empty() {
            arten::erkennen(bezeichnung)
                .map(|a| a.kennung)
                .unwrap_or_default()
        } else {
            art
        };
        posten.push((
            p.id,
            bezeichnung.to_string(),
            art.to_string(),
            gesamt,
            p.schluessel.trim().to_string(),
            anteil,
        ));
    }

    let schritt = h.schritt()?;
    let id = match e.id {
        Some(id) => {
            laden(h, id)?;
            h.conn.execute(
                "UPDATE nk_abrechnung SET vermieter = ?2, vermieter_anschrift = ?3, objekt = ?4,
                    zeitraum_von = ?5, zeitraum_bis = ?6, zugang = ?7, flaeche_hundertstel = ?8,
                    gesamtflaeche_hundertstel = ?9, kosten_cent = ?10, vorauszahlungen_cent = ?11,
                    ergebnis_cent = ?12, notiz = ?13 WHERE id = ?1",
                params![
                    id,
                    vermieter,
                    e.vermieter_anschrift.trim(),
                    e.objekt.trim(),
                    von.map(datum::iso),
                    bis.map(datum::iso),
                    zugang.map(datum::iso),
                    flaeche,
                    gesamtflaeche,
                    kosten.map(Cent::als_cent),
                    vorauszahlungen.map(Cent::als_cent),
                    ergebnis.map(Cent::als_cent),
                    e.notiz.trim(),
                ],
            )?;
            id
        }
        None => {
            h.conn.execute(
                "INSERT INTO nk_abrechnung(vermieter, vermieter_anschrift, objekt, zeitraum_von, zeitraum_bis,
                    zugang, flaeche_hundertstel, gesamtflaeche_hundertstel, kosten_cent, vorauszahlungen_cent,
                    ergebnis_cent, notiz, quelle, erstellt)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'hand', ?13)",
                params![
                    vermieter,
                    e.vermieter_anschrift.trim(),
                    e.objekt.trim(),
                    von.map(datum::iso),
                    bis.map(datum::iso),
                    zugang.map(datum::iso),
                    flaeche,
                    gesamtflaeche,
                    kosten.map(Cent::als_cent),
                    vorauszahlungen.map(Cent::als_cent),
                    ergebnis.map(Cent::als_cent),
                    e.notiz.trim(),
                    zeit_schreiben(OffsetDateTime::now_utc()),
                ],
            )?;
            h.conn.last_insert_rowid()
        }
    };
    // Posten ersetzen; die Herkunft der Art bleibt, solange niemand die Art ändert.
    let vorher = posten_alle(h, id)?;
    h.conn.execute(
        "DELETE FROM nk_posten WHERE abrechnung_id = ?1",
        params![id],
    )?;
    for (i, (pid, bezeichnung, art, gesamt, schluessel, anteil)) in posten.iter().enumerate() {
        let alt = pid.and_then(|p| vorher.iter().find(|v| v.id == p));
        let gewaehlt = e
            .posten
            .iter()
            .find(|x| x.id == *pid && x.id.is_some())
            .map(|x| x.art.trim().to_string());
        let herkunft = match alt {
            Some(v) if v.art == *art => v.art_herkunft.clone(),
            _ if art.is_empty() => "programm".to_string(),
            _ if gewaehlt.as_deref().is_none_or(str::is_empty)
                && arten::erkennen(bezeichnung).is_some_and(|a| a.kennung == art) =>
            {
                "programm".to_string()
            }
            _ => "hand".to_string(),
        };
        h.conn.execute(
            "INSERT INTO nk_posten(abrechnung_id, bezeichnung, art, art_herkunft, gesamt_cent, schluessel, anteil_cent, sortierung)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                bezeichnung,
                art,
                herkunft,
                gesamt.map(Cent::als_cent),
                schluessel,
                anteil.als_cent(),
                i as i64
            ],
        )?;
    }
    h.protokollieren(
        Quelle::Hand,
        "nebenkosten",
        &format!("Nebenkostenabrechnung von „{vermieter}“ gespeichert"),
    )?;
    aufgaben_fuer(h, id, crate::plan::heute(h))?;
    schritt.commit()?;
    Ok(id)
}

fn posten_alle(h: &Haushalt, id: i64) -> Ergebnis<Vec<Posten>> {
    posten(h, id)
}

/// Kostenart eines Postens festlegen (z. B. einen Vorschlag der KI bestätigen).
pub fn posten_art_setzen(h: &Haushalt, posten_id: i64, art: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    if !art.is_empty() && arten::art(art).is_none() {
        return Err(Fehler::Ungueltig("Diese Kostenart gibt es nicht.".into()));
    }
    let (abrechnung, vorher, herkunft): (i64, String, String) = h
        .conn
        .query_row(
            "SELECT abrechnung_id, art, art_herkunft FROM nk_posten WHERE id = ?1",
            params![posten_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diesen Posten gibt es nicht mehr.".into()))?;
    let schritt = h.schritt()?;
    h.conn.execute(
        "UPDATE nk_posten SET art = ?2, art_herkunft = 'hand' WHERE id = ?1",
        params![posten_id, art],
    )?;
    // Ein geänderter Vorschlag der KI zählt in ihrer Statistik als Korrektur.
    if (herkunft == "vorschlag" || herkunft == "ki") && vorher != art {
        crate::ki::schwellen::korrektur_melden(
            h,
            crate::ki::schwellen::NEBENKOSTEN,
            "nk_posten",
            posten_id,
        )?;
    }
    aufgaben_fuer(h, abrechnung, crate::plan::heute(h))?;
    schritt.commit()
}

/// Entfernt eine Abrechnung samt Posten. Das Dokument bleibt im Archiv.
pub fn entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let a = laden(h, id)?;
    let schritt = h.schritt()?;
    h.conn.execute(
        "DELETE FROM nk_posten WHERE abrechnung_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM nk_abrechnung WHERE id = ?1", params![id])?;
    aufgaben::erledigen_per_schluessel(h, &schluessel_einwand(id), Quelle::Hand)?;
    h.protokollieren(
        Quelle::Hand,
        "nebenkosten",
        &format!("{} von „{}“ entfernt", a.titel(), a.vermieter),
    )?;
    schritt.commit()
}

/// Einwand selbst verschickt (`erhoben`), bewusst keiner (`verzichtet`) oder wieder offen (leer).
pub fn einwand_setzen(h: &Haushalt, id: i64, wert: &str, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    laden(h, id)?;
    let (einwand, am) = match wert {
        "erhoben" | "verzichtet" => (Some(wert), Some(datum::iso(heute))),
        "" | "offen" => (None, None),
        _ => return Err(Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into())),
    };
    let schritt = h.schritt()?;
    h.conn.execute(
        "UPDATE nk_abrechnung SET einwand = ?2, einwand_am = ?3 WHERE id = ?1",
        params![id, einwand, am],
    )?;
    aufgaben_fuer(h, id, heute)?;
    schritt.commit()
}

// ───────────────────────── Aus dem Eingang ─────────────────────────

fn eingegangen_am(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<Tag>> {
    let zeit: Option<String> = h
        .conn
        .query_row(
            "SELECT eingegangen FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(zeit.and_then(|z| datum::lesen(z.get(..10).unwrap_or_default())))
}

/// Legt aus einem gelesenen Text eine Abrechnung an (Quelle „dokument“). Zugang = Eingangstag.
pub(crate) fn aus_gelesen(
    h: &Haushalt,
    g: &lesen::Gelesen,
    dokument_id: Option<i64>,
    zugang: Option<Tag>,
    quelle: &str,
) -> Ergebnis<i64> {
    h.conn.execute(
        "INSERT INTO nk_abrechnung(vermieter, vermieter_anschrift, zeitraum_von, zeitraum_bis, zugang,
            flaeche_hundertstel, gesamtflaeche_hundertstel, kosten_cent, vorauszahlungen_cent, ergebnis_cent,
            dokument_id, quelle, erstellt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            g.vermieter.clone().unwrap_or_default(),
            g.anschrift.clone().unwrap_or_default(),
            g.von.map(datum::iso),
            g.bis.map(datum::iso),
            zugang.map(datum::iso),
            g.flaeche,
            g.gesamtflaeche,
            g.kosten.map(Cent::als_cent),
            g.vorauszahlungen.map(Cent::als_cent),
            g.ergebnis.map(Cent::als_cent),
            dokument_id,
            quelle,
            zeit_schreiben(OffsetDateTime::now_utc()),
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    for (i, p) in g.posten.iter().enumerate() {
        h.conn.execute(
            "INSERT INTO nk_posten(abrechnung_id, bezeichnung, art, art_herkunft, gesamt_cent, schluessel, anteil_cent, sortierung)
             VALUES (?1, ?2, ?3, 'programm', ?4, ?5, ?6, ?7)",
            params![
                id,
                p.bezeichnung,
                p.art.unwrap_or_default(),
                p.gesamt.map(Cent::als_cent),
                p.schluessel,
                p.anteil.als_cent(),
                i as i64
            ],
        )?;
    }
    Ok(id)
}

/// Die Abrechnung zu einem Dokument, falls es schon eine gibt.
pub fn zum_dokument(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT id FROM nk_abrechnung WHERE dokument_id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?)
}

fn satz_zur_abrechnung(h: &Haushalt, id: i64, neu: bool, heute: Tag) -> Ergebnis<String> {
    let a = laden(h, id)?;
    let b = bewerten::bewerten(h, &a, heute)?;
    let mut s = if neu {
        format!(
            "{} unter Besitz › Nebenkosten angelegt: {} gelesen",
            a.titel(),
            match b.posten.len() {
                1 => "1 Posten".to_string(),
                n => format!("{n} Posten"),
            }
        )
    } else {
        format!("{} liegt schon unter Besitz › Nebenkosten", a.titel())
    };
    if b.einwand.als_cent() > 0 {
        s.push_str(&format!(", möglicher Einwand {}", b.einwand.anzeigen()));
    }
    if let Some(f) = b.einwandfrist {
        s.push_str(&format!(", Einwand bis {}", datum::anzeigen(f)));
    }
    s.push('.');
    if b.fehlt.iter().any(|f| !f.is_empty()) {
        s.push_str(" Bitte prüfen und ergänzen: ");
        s.push_str(&b.fehlt.join(", "));
        s.push('.');
    }
    Ok(s)
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt. Rückgabe: ein Satz für die Oberfläche,
/// wenn daraus etwas entstanden ist. Mehrfach aufrufbar ohne Doppeltes.
pub fn dokument_abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Option<String>> {
    if art != DOKUMENTART || h.ist_nur_lesend() {
        return Ok(None);
    }
    let heute = crate::plan::heute(h);
    if let Some(id) = zum_dokument(h, dokument_id)? {
        return Ok(Some(satz_zur_abrechnung(h, id, false, heute)?));
    }
    let text = crate::besitz::dokument_text(h, dokument_id)?;
    if text.trim().is_empty() {
        return Ok(Some(
            "Kein lesbarer Text darin (Foto oder Scan): Die Abrechnung bitte unter Besitz › Nebenkosten von Hand erfassen."
                .into(),
        ));
    }
    let g = lesen::lesen(&text);
    let zugang = eingegangen_am(h, dokument_id)?;
    let schritt = h.schritt()?;
    let id = aus_gelesen(h, &g, Some(dokument_id), zugang, "dokument")?;
    h.protokollieren(
        Quelle::Automatik,
        "nebenkosten",
        "Nebenkostenabrechnung aus dem Eingang gelesen",
    )?;
    schritt.commit()?;
    // Optional: Posten ohne erkannte Art lässt die KI zuordnen (nur, wenn sie an ist).
    crate::ki::nebenkosten_bewerten(h, heute, id)?;
    aufgaben_fuer(h, id, heute)?;
    Ok(Some(satz_zur_abrechnung(h, id, true, heute)?))
}

// ───────────────────────── Aufgaben ─────────────────────────

pub fn schluessel_einwand(id: i64) -> String {
    format!("nebenkosten:einwand:{id}")
}

fn vorlauf(h: &Haushalt) -> Ergebnis<i64> {
    zahl(h, "nebenkosten.vorlauf_tage")
}

/// Aufgabe „Einwand prüfen“ für eine Abrechnung melden oder erledigen.
fn aufgaben_fuer(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let a = laden(h, id)?;
    let b = bewerten::bewerten(h, &a, heute)?;
    let schluessel = schluessel_einwand(id);
    let offen = a.einwand.is_none()
        && b.einwand.als_cent() > 0
        && b.einwandfrist.is_some_and(|f| f >= heute);
    if !offen {
        aufgaben::erledigen_per_schluessel(h, &schluessel, Quelle::Automatik)?;
        return Ok(());
    }
    let frist = b.einwandfrist.expect("geprüft");
    let wichtig = (frist - heute).whole_days() <= vorlauf(h)?;
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel,
            art: ART_EINWAND,
            titel: &format!(
                "{}: möglicher Einwand {} bis {}",
                a.titel(),
                b.einwand.anzeigen(),
                datum::anzeigen(frist)
            ),
            text: &format!(
                "Die Abrechnung von {} enthält wohl Posten, die nicht umgelegt werden dürfen, oder Rechenfehler. \
                 Einwände sind bis {} möglich (12 Monate nach Zugang). Unter Besitz › Nebenkosten steht der Rechenweg und ein Entwurf für den Widerspruch – verschickt wird nichts.",
                a.vermieter,
                datum::anzeigen(frist)
            ),
            wichtig,
            faellig: Some(frist),
            bezug: Some(Bezug {
                art: "nebenkosten".into(),
                id,
            }),
            antworten: vec![
                Antwort {
                    kennung: "erhoben".into(),
                    text: "Einwand verschickt".into(),
                },
                Antwort {
                    kennung: "verzichtet".into(),
                    text: "Kein Einwand".into(),
                },
            ],
        },
        false,
    )?;
    Ok(())
}

/// Für „Zu erledigen“: Aufgaben vor Ablauf der Einwandfrist melden, erledigte schließen.
/// AP6 hängt das in `erfassen::zu_erledigen::aufgaben_aktualisieren` ein.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    for a in alle(h)? {
        aufgaben_fuer(h, a.id, heute)?;
    }
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "nebenkosten.…").
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    if aufgabe.art != ART_EINWAND {
        return Ok(());
    }
    let (Some(b), Some(wert)) = (&aufgabe.bezug, antwort) else {
        return Ok(());
    };
    if b.art != "nebenkosten" || zum_vorhandenen(h, b.id)?.is_none() {
        return Ok(());
    }
    h.conn.execute(
        "UPDATE nk_abrechnung SET einwand = ?2, einwand_am = ?3 WHERE id = ?1",
        params![b.id, wert, datum::iso(crate::plan::heute(h))],
    )?;
    Ok(())
}

fn zum_vorhandenen(h: &Haushalt, id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT id FROM nk_abrechnung WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?)
}

// ───────────────────────── Widerspruch ─────────────────────────

/// Entwurf für den Einwand gegen die Abrechnung. Fakten aus der Bewertung; Fehlendes als Platzhalter.
pub fn widerspruch(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<Schreiben> {
    let a = laden(h, id)?;
    let b = bewerten::bewerten(h, &a, heute)?;
    let zeitraum = match (a.von, a.bis) {
        (Some(v), Some(b)) => format!("{} bis {}", datum::anzeigen(v), datum::anzeigen(b)),
        _ => "[Abrechnungszeitraum]".into(),
    };
    let objekt = if a.objekt.trim().is_empty() {
        "[Wohnung, Anschrift]".to_string()
    } else {
        a.objekt.trim().to_string()
    };
    let zugang = a
        .zugang
        .map(datum::anzeigen)
        .unwrap_or_else(|| "[Tag des Zugangs]".into());
    let mut absaetze = vec![format!(
        "gegen Ihre Betriebskostenabrechnung für den Zeitraum {zeitraum} (Mietobjekt: {objekt}), \
         bei mir eingegangen am {zugang}, erhebe ich fristgerecht folgende Einwendungen:"
    )];
    let mut nr = 0;
    for p in &b.einwaende {
        nr += 1;
        absaetze.push(format!("{nr}. {}", p.brieftext));
    }
    if nr == 0 {
        absaetze.push("1. [Ihre Einwendung]".into());
    }
    if b.einwand.als_cent() > 0 {
        absaetze.push(format!(
            "Nach meiner Prüfung ist die Abrechnung um {} zu meinen Lasten zu hoch. \
             Bitte senden Sie mir eine berichtigte Abrechnung.",
            b.einwand.anzeigen()
        ));
    }
    absaetze.push(
        "Außerdem bitte ich um Einsicht in die Originalbelege zu den oben genannten Posten. \
         Bis zur Klärung leiste ich eine Nachzahlung nur unter Vorbehalt."
            .into(),
    );
    let empfaenger = if a.vermieter.trim().is_empty() {
        None
    } else if a.vermieter_anschrift.trim().is_empty() {
        Some(format!("{}\n[Anschrift]", a.vermieter.trim()))
    } else {
        Some(format!(
            "{}\n{}",
            a.vermieter.trim(),
            a.vermieter_anschrift.trim()
        ))
    };
    let hinweis = match b.einwandfrist {
        Some(f) => format!(
            "Einwände müssen bis {} beim Vermieter sein – am besten mit Nachweis des Zugangs (Einschreiben, Bote).",
            datum::anzeigen(f)
        ),
        None => {
            "Den Tag des Zugangs bitte ergänzen: Einwände sind nur 12 Monate danach möglich.".into()
        }
    };
    Ok(schreiben::entwerfen(
        &format!("Einwand {}", a.titel()),
        empfaenger.as_deref(),
        &format!("Einwendungen gegen die Betriebskostenabrechnung {zeitraum}"),
        &absaetze.join("\n\n"),
        &hinweis,
        heute,
    ))
}
