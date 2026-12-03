//! „+ Neu“: Buchung und Umbuchung von Hand erfassen (auch Bargeld).

use crate::auszug::{self, AuszugUmsatz};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Eingabe aus dem Dialog „+ Neu › Buchung“. Alles als Text, so wie getippt;
/// der Kern liest Betrag und Datum selbst.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct BuchungEingabe {
    pub konto_id: i64,
    /// „30.11.2026“ (auch „2026-11-30“)
    pub datum: String,
    /// Ohne Vorzeichen, z. B. „12,50“. Ob Ein- oder Ausgabe, sagt `richtung`.
    pub betrag: String,
    /// „ausgabe“ oder „einnahme“
    pub richtung: String,
    #[serde(default)]
    pub gegenpartei: String,
    #[serde(default)]
    pub zweck: String,
    #[serde(default)]
    pub kategorie_id: Option<i64>,
    #[serde(default)]
    pub notiz: String,
}

/// Eingabe aus „+ Neu › Umbuchung / Bargeld abheben“.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct UmbuchungEingabe {
    pub von_konto_id: i64,
    pub nach_konto_id: i64,
    pub datum: String,
    pub betrag: String,
    #[serde(default)]
    pub zweck: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Erfasst {
    pub umsatz_ids: Vec<i64>,
    /// Fertiger Satz, z. B. „Ausgabe über 12,50 € auf Bargeld am 30.11.2026 gespeichert.“
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KontoWahl {
    pub id: i64,
    /// z. B. „Gemeinschaftskonto · Sparkasse“
    pub text: String,
    pub bargeld: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KategorieWahl {
    pub id: i64,
    /// Unterkategorien mit Oberkategorie: „Lebensmittel › Bäckerei“
    pub text: String,
    /// `einnahme`, `ausgabe` oder `neutral`
    pub richtung: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NeuEintrag {
    pub kennung: String,
    pub text: String,
    pub erklaerung: String,
    /// false = sichtbar, aber „folgt“.
    pub verfuegbar: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NeuAnsicht {
    /// Heute für das Datumsfeld, z. B. „30.11.2026“.
    pub heute: String,
    pub eintraege: Vec<NeuEintrag>,
    /// Nur aktive Konten.
    pub konten: Vec<KontoWahl>,
    /// Aktive Kategorien, Unterkategorien direkt hinter ihrer Oberkategorie. Kann leer sein.
    pub kategorien: Vec<KategorieWahl>,
}

/// Liest einen getippten Betrag ohne Vorzeichen: „12,50“, „1.234,56“, „12“, auch „12.50“.
/// Ein Punkt gilt als Komma, wenn danach nur ein oder zwei Ziffern folgen und kein Komma da ist.
pub fn betrag_lesen(eingabe: &str) -> Ergebnis<Cent> {
    let t = eingabe.trim().trim_end_matches('€').trim();
    if t.is_empty() {
        return Err(Fehler::Ungueltig("Bitte einen Betrag eingeben.".into()));
    }
    if t.starts_with(['-', '−', '+']) {
        return Err(Fehler::Ungueltig(
            "Bitte den Betrag ohne Vorzeichen eingeben und Ausgabe oder Einnahme wählen.".into(),
        ));
    }
    let mut text = t.to_string();
    if !text.contains(',')
        && let Some((vorne, hinten)) = text.rsplit_once('.')
        && (1..=2).contains(&hinten.len())
    {
        text = format!("{vorne},{hinten}");
    }
    let betrag: Cent = text
        .parse()
        .map_err(|e: crate::geld::KeinBetrag| Fehler::Ungueltig(e.to_string()))?;
    if betrag == Cent::NULL {
        return Err(Fehler::Ungueltig("Der Betrag darf nicht 0 sein.".into()));
    }
    Ok(betrag)
}

fn datum_lesen(eingabe: &str, heute: Tag) -> Ergebnis<Tag> {
    let tag = datum::lesen(eingabe).ok_or_else(|| {
        Fehler::Ungueltig("Bitte ein gültiges Datum eingeben, z. B. 30.11.2026.".into())
    })?;
    if tag > heute {
        return Err(Fehler::Ungueltig(
            "Das Datum liegt in der Zukunft. Geplante Zahlungen gehören in den Plan.".into(),
        ));
    }
    Ok(tag)
}

struct Konto {
    name: String,
    waehrung: String,
}

/// Konto zum Buchen: muss existieren, aktiv sein und darf nicht vor dem Anfangsdatum bebucht werden.
fn konto_zum_buchen(h: &Haushalt, id: i64, tag: Tag) -> Ergebnis<Konto> {
    let gefunden: Option<(String, String, bool, String)> = h
        .conn
        .query_row(
            "SELECT name, anfangsdatum, aktiv, waehrung FROM konto WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((name, anfang, aktiv, waehrung)) = gefunden else {
        return Err(Fehler::Ungueltig("Bitte ein Konto wählen.".into()));
    };
    if !aktiv {
        return Err(Fehler::Ungueltig(format!(
            "Das Konto „{name}“ ist aufgelöst. Darauf wird nicht mehr gebucht."
        )));
    }
    if let Some(a) = datum::lesen(&anfang)
        && tag < a
    {
        return Err(Fehler::Ungueltig(format!(
            "Das Datum liegt vor dem Anfangsdatum von „{name}“ ({}).",
            datum::anzeigen(a)
        )));
    }
    // Abgeschlossene Monate nehmen nur Nachträge über den Monatsabschluss an (P2).
    crate::abschluss::buchen_pruefen(h, id, tag)?;
    Ok(Konto { name, waehrung })
}

fn kategorie_pruefen(h: &Haushalt, id: Option<i64>) -> Ergebnis<Option<i64>> {
    let Some(id) = id else { return Ok(None) };
    let aktiv: Option<bool> = h
        .conn
        .query_row(
            "SELECT aktiv FROM kategorie WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    match aktiv {
        Some(true) => Ok(Some(id)),
        _ => Err(Fehler::Ungueltig(
            "Diese Kategorie gibt es nicht mehr. Bitte eine andere wählen.".into(),
        )),
    }
}

fn herkunft_anlegen(h: &Haushalt, bezeichnung: &str) -> Ergebnis<i64> {
    h.conn.execute(
        "INSERT INTO herkunft(art, bezeichnung, format, eingelesen) VALUES ('hand', ?1, 'hand', ?2)",
        params![bezeichnung, zeit_schreiben(OffsetDateTime::now_utc())],
    )?;
    Ok(h.conn.last_insert_rowid())
}

struct Zeile<'a> {
    konto_id: i64,
    tag: Tag,
    betrag: Cent,
    waehrung: &'a str,
    gegenpartei: &'a str,
    zweck: &'a str,
    kategorie_id: Option<i64>,
    notiz: &'a str,
    herkunft_id: i64,
}

fn umsatz_schreiben(h: &Haushalt, z: &Zeile) -> Ergebnis<i64> {
    // Gleicher Fingerabdruck wie beim Einlesen: Kommt derselbe Umsatz später mit gleichem Text
    // aus einem Auszug, wird er nicht doppelt gebucht.
    let fa = auszug::fingerabdruck(&AuszugUmsatz {
        datum: z.tag,
        wertstellung: None,
        betrag: z.betrag,
        gegenpartei: z.gegenpartei.into(),
        verwendungszweck: z.zweck.into(),
        mandatsreferenz: None,
        glaeubiger_id: None,
        gegen_iban: None,
        vorgemerkt: false,
    });
    h.conn.execute(
        "INSERT INTO umsatz(konto_id, datum, betrag_cent, waehrung, gegenpartei, verwendungszweck,
                            stufe, quelle, herkunft_id, fingerabdruck, kategorie_id, notiz)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'gebucht', 'hand', ?7, ?8, ?9, ?10)",
        params![
            z.konto_id,
            datum::iso(z.tag),
            z.betrag.als_cent(),
            z.waehrung,
            z.gegenpartei,
            z.zweck,
            z.herkunft_id,
            fa,
            z.kategorie_id,
            z.notiz
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Bucht eine Ein- oder Ausgabe von Hand, z. B. einen Barkauf auf dem Bargeldkonto.
/// Prüft: Konto aktiv, Datum nicht vor dem Anfangsdatum und nicht in der Zukunft, Betrag ≠ 0.
pub fn buchung_erfassen(h: &Haushalt, e: &BuchungEingabe, heute: Tag) -> Ergebnis<Erfasst> {
    h.schreibbar()?;
    let tag = datum_lesen(&e.datum, heute)?;
    let konto = konto_zum_buchen(h, e.konto_id, tag)?;
    let betrag = betrag_lesen(&e.betrag)?;
    let (betrag, art) = match e.richtung.as_str() {
        "ausgabe" => (-betrag, "Ausgabe"),
        "einnahme" => (betrag, "Einnahme"),
        _ => {
            return Err(Fehler::Ungueltig(
                "Bitte Ausgabe oder Einnahme wählen.".into(),
            ));
        }
    };
    let gegenpartei = e.gegenpartei.trim();
    let zweck = e.zweck.trim();
    if gegenpartei.is_empty() && zweck.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte Gegenpartei oder Zweck angeben, damit die Buchung wiederzufinden ist.".into(),
        ));
    }
    let kategorie_id = kategorie_pruefen(h, e.kategorie_id)?;

    let tx = h.schritt()?;
    let herkunft_id = herkunft_anlegen(h, "Von Hand erfasst")?;
    let id = umsatz_schreiben(
        h,
        &Zeile {
            konto_id: e.konto_id,
            tag,
            betrag,
            waehrung: &konto.waehrung,
            gegenpartei,
            zweck,
            kategorie_id,
            notiz: e.notiz.trim(),
            herkunft_id,
        },
    )?;
    crate::buchungen::nach_dem_buchen(h, &[id])?;
    let wer = if gegenpartei.is_empty() {
        zweck
    } else {
        gegenpartei
    };
    h.protokollieren(
        Quelle::Hand,
        "buchung",
        &format!(
            "{art} von Hand: {} auf {} am {} ({wer})",
            betrag.anzeigen(),
            konto.name,
            datum::anzeigen(tag)
        ),
    )?;
    tx.commit()?;
    Ok(Erfasst {
        umsatz_ids: vec![id],
        text: format!(
            "{art} über {} auf {} am {} gespeichert.",
            BetragAnzeige::from(betrag.betrag()).text,
            konto.name,
            datum::anzeigen(tag)
        ),
    })
}

/// Bucht Geld zwischen zwei eigenen Konten um, z. B. Bargeld abheben (Girokonto → Bargeld).
/// Ergibt zwei Umsätze, die über `gegenbuchung_id` aufeinander zeigen; zusammen null.
/// Kategorie „Umbuchung“ (Kennung `umbuchung`), falls vorhanden – sie zählt nicht als Ausgabe.
pub fn umbuchung_erfassen(h: &Haushalt, e: &UmbuchungEingabe, heute: Tag) -> Ergebnis<Erfasst> {
    h.schreibbar()?;
    if e.von_konto_id == e.nach_konto_id {
        return Err(Fehler::Ungueltig(
            "Quelle und Ziel sind dasselbe Konto. Bitte zwei verschiedene Konten wählen.".into(),
        ));
    }
    let tag = datum_lesen(&e.datum, heute)?;
    let von = konto_zum_buchen(h, e.von_konto_id, tag)?;
    let nach = konto_zum_buchen(h, e.nach_konto_id, tag)?;
    let betrag = betrag_lesen(&e.betrag)?;
    let nach_bargeld: bool = h.conn.query_row(
        "SELECT art = 'bargeld' FROM konto WHERE id = ?1",
        params![e.nach_konto_id],
        |r| r.get(0),
    )?;
    let zweck = match e.zweck.trim() {
        "" if nach_bargeld => "Bargeld abgehoben",
        "" => "Umbuchung",
        z => z,
    };
    let kategorie_id: Option<i64> = h
        .conn
        .query_row(
            "SELECT id FROM kategorie WHERE kennung = 'umbuchung' AND aktiv = 1",
            [],
            |r| r.get(0),
        )
        .optional()?;

    let tx = h.schritt()?;
    let herkunft_id = herkunft_anlegen(h, "Umbuchung von Hand erfasst")?;
    let ab = umsatz_schreiben(
        h,
        &Zeile {
            konto_id: e.von_konto_id,
            tag,
            betrag: -betrag,
            waehrung: &von.waehrung,
            gegenpartei: &nach.name,
            zweck,
            kategorie_id,
            notiz: "",
            herkunft_id,
        },
    )?;
    let zu = umsatz_schreiben(
        h,
        &Zeile {
            konto_id: e.nach_konto_id,
            tag,
            betrag,
            waehrung: &nach.waehrung,
            gegenpartei: &von.name,
            zweck,
            kategorie_id,
            notiz: "",
            herkunft_id,
        },
    )?;
    h.conn.execute(
        "UPDATE umsatz SET gegenbuchung_id = ?2 WHERE id = ?1",
        params![ab, zu],
    )?;
    h.conn.execute(
        "UPDATE umsatz SET gegenbuchung_id = ?2 WHERE id = ?1",
        params![zu, ab],
    )?;
    crate::buchungen::nach_dem_buchen(h, &[ab, zu])?;
    let text = format!(
        "Umbuchung über {} von {} auf {} am {} gespeichert.",
        betrag.anzeigen(),
        von.name,
        nach.name,
        datum::anzeigen(tag)
    );
    h.protokollieren(Quelle::Hand, "buchung", &text)?;
    tx.commit()?;
    Ok(Erfasst {
        umsatz_ids: vec![ab, zu],
        text,
    })
}

const ART_TEXT: &[(&str, &str)] = &[
    ("giro", "Girokonto"),
    ("tagesgeld", "Tagesgeld"),
    ("kreditkarte", "Kreditkarte"),
    ("bargeld", "Bargeld"),
    ("kredit", "Kredit"),
    ("betrieb", "Betriebskonto"),
];

pub(super) fn art_text(art: &str) -> &'static str {
    ART_TEXT
        .iter()
        .find(|(a, _)| *a == art)
        .map(|(_, t)| *t)
        .unwrap_or("Konto")
}

pub(super) fn arten() -> &'static [(&'static str, &'static str)] {
    ART_TEXT
}

/// Alles, was der Dialog „+ Neu“ zum Anzeigen braucht.
pub fn neu_ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<NeuAnsicht> {
    let eintrag = |kennung: &str, text: &str, erklaerung: &str, verfuegbar: bool| NeuEintrag {
        kennung: kennung.into(),
        text: text.into(),
        erklaerung: erklaerung.into(),
        verfuegbar,
    };
    let eintraege = vec![
        eintrag(
            "buchung",
            "Buchung",
            "Einnahme oder Ausgabe, auch bar bezahlt",
            true,
        ),
        eintrag(
            "umbuchung",
            "Umbuchung / Bargeld abheben",
            "Geld zwischen eigenen Konten, zählt nicht als Ausgabe",
            true,
        ),
        eintrag(
            "konto",
            "Konto",
            "Girokonto, Karte, Tagesgeld oder Bargeldkasse",
            true,
        ),
        // Review 3 · Befund 26: Diese öffnen die Formulare ihrer Bereiche (kein „folgt“ mehr).
        eintrag(
            "planposten",
            "Planposten",
            "Feste Zahlung, Einnahme oder Budget im Monatsplan",
            true,
        ),
        eintrag(
            "kauf",
            "Kauf",
            "Gegenstand mit Kaufpreis, Beleg und Garantie",
            true,
        ),
        eintrag(
            "vertrag",
            "Vertrag",
            "Kredit, Versicherung, Abo oder Miete",
            true,
        ),
        eintrag(
            "zaehlerstand",
            "Zählerstand",
            "Ablesung eintragen – unter Besitz › Energie beim Zähler",
            true,
        ),
    ];

    let mut stmt = h
        .conn
        .prepare("SELECT id, name, bank, art FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    let konten = stmt
        .query_map([], |r| {
            let name: String = r.get(1)?;
            let bank: String = r.get(2)?;
            let art: String = r.get(3)?;
            Ok(KontoWahl {
                id: r.get(0)?,
                text: if bank.trim().is_empty() {
                    name
                } else {
                    format!("{name} · {bank}")
                },
                bargeld: art == "bargeld",
            })
        })?
        .collect::<Result<_, _>>()?;

    let mut stmt = h.conn.prepare(
        "SELECT id, name, eltern_id, richtung FROM kategorie WHERE aktiv = 1
         ORDER BY sortierung, name, id",
    )?;
    let alle: Vec<(i64, String, Option<i64>, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut kategorien = Vec::new();
    for (id, name, _, richtung) in alle.iter().filter(|k| k.2.is_none()) {
        kategorien.push(KategorieWahl {
            id: *id,
            text: name.clone(),
            richtung: richtung.clone(),
        });
        for (uid, uname, _, urichtung) in alle.iter().filter(|k| k.2 == Some(*id)) {
            kategorien.push(KategorieWahl {
                id: *uid,
                text: format!("{name} › {uname}"),
                richtung: urichtung.clone(),
            });
        }
    }

    Ok(NeuAnsicht {
        heute: datum::anzeigen(heute),
        eintraege,
        konten,
        kategorien,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::erfassen::{KontoEingabe, konto_speichern};
    use time::macros::date;

    const HEUTE: Tag = date!(2026 - 11 - 30);

    fn konto(h: &Haushalt, name: &str, art: &str) -> i64 {
        konto_speichern(
            h,
            None,
            &KontoEingabe {
                name: name.into(),
                bank: String::new(),
                iban: String::new(),
                kartennummer: String::new(),
                bild: String::new(),
                art: art.into(),
                besitzer: "gemeinsam".into(),
                waehrung: "EUR".into(),
                zugang: "von_hand".into(),
                anfangsdatum: "2026-10-31".into(),
                anfangssaldo: "0".into(),
                haushaltskonto: true,
            },
            false,
            HEUTE,
        )
        .unwrap()
        .id
        .unwrap()
    }

    #[test]
    fn umbuchung_zeigt_gegenseitig_aufeinander_mit_kategorie_umbuchung() {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "T").unwrap();
        let giro = konto(&h, "Giro", "giro");
        let bar = konto(&h, "Kasse", "bargeld");
        // Die Standardkategorie „Umbuchung“ legt das Schema an (AP3); sonst hier nachholen.
        h.conn
            .execute(
                "INSERT OR IGNORE INTO kategorie(name, richtung, kennung) VALUES ('Umbuchung', 'neutral', 'umbuchung')",
                [],
            )
            .unwrap();
        let kat: i64 = h
            .conn
            .query_row(
                "SELECT id FROM kategorie WHERE kennung = 'umbuchung'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let e = umbuchung_erfassen(
            &h,
            &UmbuchungEingabe {
                von_konto_id: giro,
                nach_konto_id: bar,
                datum: "2026-11-30".into(),
                betrag: "50".into(),
                zweck: String::new(),
            },
            HEUTE,
        )
        .unwrap();
        let [ab, zu] = e.umsatz_ids[..] else {
            panic!("zwei Seiten erwartet")
        };
        let lesen = |id: i64| -> (i64, i64, String, Option<i64>, String, String) {
            h.conn
                .query_row(
                    "SELECT u.betrag_cent, u.gegenbuchung_id, u.verwendungszweck, u.kategorie_id, u.quelle, hk.art
                     FROM umsatz u JOIN herkunft hk ON hk.id = u.herkunft_id WHERE u.id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                )
                .unwrap()
        };
        let a = lesen(ab);
        let z = lesen(zu);
        assert_eq!((a.0, a.1), (-5_000, zu));
        assert_eq!((z.0, z.1), (5_000, ab));
        assert_eq!(a.2, "Bargeld abgehoben");
        assert_eq!((a.3, z.3), (Some(kat), Some(kat)));
        assert_eq!((a.4.as_str(), a.5.as_str()), ("hand", "hand"));
        let protokoll: String = h
            .conn
            .query_row(
                "SELECT inhalt FROM protokoll WHERE art = 'buchung' AND quelle = 'hand'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(protokoll.contains("50,00 €"));
    }

    #[test]
    fn von_hand_erfasst_und_spaeter_im_auszug_wird_nicht_doppelt() {
        use crate::auszug::{Auszug, HerkunftArt, Herkunftsangabe, KontoHinweis};
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "T").unwrap();
        let giro = konto(&h, "Giro", "giro");
        buchung_erfassen(
            &h,
            &BuchungEingabe {
                konto_id: giro,
                datum: "2026-11-20".into(),
                betrag: "9,99".into(),
                richtung: "ausgabe".into(),
                gegenpartei: "Bäckerei Korn".into(),
                zweck: "Einkauf".into(),
                ..Default::default()
            },
            HEUTE,
        )
        .unwrap();
        let bericht = crate::auszug::buchen(
            &h,
            giro,
            &Auszug {
                konto: KontoHinweis::default(),
                von: None,
                bis: HEUTE,
                anfangssaldo: None,
                endsaldo: None,
                waehrung: "EUR".into(),
                umsaetze: vec![AuszugUmsatz {
                    datum: date!(2026 - 11 - 20),
                    wertstellung: None,
                    betrag: Cent::new(-999),
                    gegenpartei: "Bäckerei Korn".into(),
                    verwendungszweck: "Einkauf".into(),
                    mandatsreferenz: None,
                    glaeubiger_id: None,
                    gegen_iban: None,
                    vorgemerkt: false,
                }],
            },
            &Herkunftsangabe {
                art: HerkunftArt::Export,
                bezeichnung: "Test",
                format: "test",
                dokument_id: None,
                datei_hash: None,
            },
        )
        .unwrap();
        assert_eq!((bericht.neu, bericht.schon_vorhanden), (0, 1));
    }

    #[test]
    fn betraege_lesen() {
        assert_eq!(betrag_lesen("12,50").unwrap(), Cent::new(1250));
        assert_eq!(betrag_lesen("12.50").unwrap(), Cent::new(1250));
        assert_eq!(betrag_lesen("3.5").unwrap(), Cent::new(350));
        assert_eq!(betrag_lesen("1.250").unwrap(), Cent::new(125_000));
        assert_eq!(betrag_lesen("1.234,56 €").unwrap(), Cent::new(123_456));
        assert_eq!(betrag_lesen(" 7 ").unwrap(), Cent::new(700));
        assert!(betrag_lesen("0,00").is_err());
        assert!(betrag_lesen("").is_err());
        assert!(betrag_lesen("-5").is_err());
        assert!(betrag_lesen("zwölf").is_err());
        assert!(betrag_lesen("1,234").is_err());
    }
}
