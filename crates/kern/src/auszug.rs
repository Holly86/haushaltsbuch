//! Ein Kontoauszug oder Export als gemeinsame Zwischenform – egal, woher er kommt.
//!
//! Wer Umsätze einliest (PDF-Auszug in AP2, CSV/camt-Export in AP1, später Bankabruf),
//! baut daraus einen [`Auszug`] und übergibt ihn an [`buchen`]. Nur hier werden Umsätze
//! aus fremden Quellen in den Haushalt geschrieben.
//!
//! Stand AP0: einfache, aber korrekte Fassung (Dubletten innerhalb derselben Quelle,
//! Saldenprobe, Nachweis). AP1 verfeinert das Erkennen derselben Buchung über
//! verschiedene Quellen hinweg (docs/PLAN-SCHRITT-1.md). Die Signaturen bleiben stabil.

use crate::aufgaben::{self, Bezug, NeueAufgabe};
use crate::buchungen::Stufe;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::collections::HashMap;
use time::OffsetDateTime;

/// Woran das Konto eines Auszugs erkannt wird.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KontoHinweis {
    /// IBAN in beliebiger Schreibweise (Leerzeichen egal). Wird nicht auf Prüfziffer geprüft.
    pub iban: Option<String>,
    /// Kontonummer, Kartennummer (Endziffern) oder Name, falls keine IBAN da ist.
    pub sonstiges: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuszugUmsatz {
    pub datum: Tag,
    pub wertstellung: Option<Tag>,
    pub betrag: Cent,
    pub gegenpartei: String,
    pub verwendungszweck: String,
    pub mandatsreferenz: Option<String>,
    pub glaeubiger_id: Option<String>,
    /// Noch nicht gebucht (Vormerkung der Bank).
    pub vorgemerkt: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Auszug {
    pub konto: KontoHinweis,
    /// Zeitraum des Auszugs. `von` fehlt bei manchen Exporten.
    pub von: Option<Tag>,
    pub bis: Tag,
    /// Salden laut Bank. Fehlen sie, ist keine Saldenprobe möglich.
    pub anfangssaldo: Option<Cent>,
    pub endsaldo: Option<Cent>,
    pub waehrung: String,
    pub umsaetze: Vec<AuszugUmsatz>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerkunftArt {
    /// Kontoauszug der Bank (PDF, Foto). Belegt Umsätze und Endsaldo.
    Auszug,
    /// Export aus Bank oder App (CSV, camt). Belegt Umsätze, aber keinen Monatsabschluss.
    Export,
    /// Direkter Abruf bei der Bank (FinTS/PSD2), später.
    Abruf,
}

impl HerkunftArt {
    fn als_text(self) -> &'static str {
        match self {
            HerkunftArt::Auszug => "auszug",
            HerkunftArt::Export => "export",
            HerkunftArt::Abruf => "abruf",
        }
    }
}

pub struct Herkunftsangabe<'a> {
    pub art: HerkunftArt,
    /// Für Menschen, z. B. „Kontoauszug Sparkasse 11/2026“.
    pub bezeichnung: &'a str,
    /// Technisches Format, z. B. `pdf`, `csv-finanzguru`, `camt053`.
    pub format: &'a str,
    pub dokument_id: Option<i64>,
    pub datei_hash: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "ergebnis", rename_all = "snake_case")]
pub enum Saldenprobe {
    /// Anfangssaldo + Umsätze = Endsaldo.
    Stimmt,
    Abweichung {
        erwartet: Cent,
        berechnet: Cent,
    },
    /// Der Auszug enthält keine Salden.
    NichtMoeglich,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Einlesebericht {
    pub konto_id: i64,
    pub herkunft_id: i64,
    pub neu: usize,
    pub schon_vorhanden: usize,
    pub saldenprobe: Saldenprobe,
    /// Gesetzt, wenn der Endsaldo als Nachweis festgehalten wurde.
    pub nachweis_bis: Option<Tag>,
    /// Fertiger Satz für die Oberfläche, z. B. „12 neue Umsätze, 3 schon vorhanden. Saldenprobe stimmt.“
    pub text: String,
}

/// IBAN ohne Leerzeichen, in Großbuchstaben.
pub fn iban_normal(iban: &str) -> String {
    iban.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect()
}

/// Sucht das Konto zum Auszug: zuerst über die IBAN, sonst über den Namen.
pub fn konto_finden(h: &Haushalt, hinweis: &KontoHinweis) -> Ergebnis<Option<i64>> {
    if let Some(iban) = &hinweis.iban {
        let gesucht = iban_normal(iban);
        let mut stmt = h
            .conn
            .prepare("SELECT id, iban FROM konto WHERE iban IS NOT NULL AND aktiv = 1")?;
        let treffer = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(Result::ok)
            .find(|(_, i)| iban_normal(i) == gesucht);
        if let Some((id, _)) = treffer {
            return Ok(Some(id));
        }
    }
    if let Some(text) = &hinweis.sonstiges {
        let id = h
            .conn
            .query_row(
                "SELECT id FROM konto WHERE aktiv = 1 AND lower(name) = lower(?1)",
                params![text.trim()],
                |r| r.get(0),
            )
            .optional()?;
        return Ok(id);
    }
    Ok(None)
}

/// Einfacher Fingerabdruck: Tag, Betrag und vereinfachter Text.
/// Zwei echte gleiche Käufe am selben Tag haben denselben Fingerabdruck; sie werden über
/// die Anzahl unterschieden (siehe [`buchen`]).
pub fn fingerabdruck(u: &AuszugUmsatz) -> String {
    let text: String = format!("{} {}", u.gegenpartei, u.verwendungszweck)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    format!("{}|{}|{}", datum::iso(u.datum), u.betrag.als_cent(), text)
}

/// Schreibt die Umsätze eines Auszugs in das Konto.
///
/// - Umsätze, die schon da sind, werden nicht doppelt gebucht: Kommt ein Fingerabdruck im
///   Auszug n-mal vor und ist im Konto schon m-mal vorhanden, werden nur n − m neu gebucht.
///   (Abnahmefall 1: derselbe Auszug zweimal → nichts Neues; zwei gleiche Käufe → zwei.)
/// - Stimmt die Saldenprobe eines Kontoauszugs, gelten alle seine Umsätze als nachgewiesen und
///   der Endsaldo wird als Nachweis festgehalten. Sonst werden sie gebucht und eine Aufgabe gemeldet.
pub fn buchen(
    h: &Haushalt,
    konto_id: i64,
    auszug: &Auszug,
    herkunft: &Herkunftsangabe,
) -> Ergebnis<Einlesebericht> {
    h.schreibbar()?;
    if auszug.umsaetze.iter().any(|u| u.datum > auszug.bis) {
        return Err(Fehler::Ungueltig(
            "Der Auszug enthält Umsätze nach seinem Enddatum.".into(),
        ));
    }
    let tx = h.conn.unchecked_transaction()?;

    let saldenprobe = match (auszug.anfangssaldo, auszug.endsaldo) {
        (Some(anfang), Some(ende)) => {
            let summe: Cent = auszug
                .umsaetze
                .iter()
                .filter(|u| !u.vorgemerkt)
                .map(|u| u.betrag)
                .sum();
            let berechnet = anfang + summe;
            if berechnet == ende {
                Saldenprobe::Stimmt
            } else {
                Saldenprobe::Abweichung {
                    erwartet: ende,
                    berechnet,
                }
            }
        }
        _ => Saldenprobe::NichtMoeglich,
    };
    let belegt = herkunft.art == HerkunftArt::Auszug && saldenprobe == Saldenprobe::Stimmt;

    h.conn.execute(
        "INSERT INTO herkunft(art, bezeichnung, format, dokument_id, datei_hash, eingelesen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            herkunft.art.als_text(),
            herkunft.bezeichnung,
            herkunft.format,
            herkunft.dokument_id,
            herkunft.datei_hash,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    let herkunft_id = h.conn.last_insert_rowid();

    let mut gesehen: HashMap<String, i64> = HashMap::new();
    let (mut neu, mut schon) = (0, 0);
    let mut neue_ids = Vec::new();
    for u in &auszug.umsaetze {
        let fa = fingerabdruck(u);
        let n = gesehen.entry(fa.clone()).or_insert(0);
        *n += 1;
        let vorhanden: i64 = h.conn.query_row(
            "SELECT count(*) FROM umsatz WHERE konto_id = ?1 AND fingerabdruck = ?2",
            params![konto_id, fa],
            |r| r.get(0),
        )?;
        let stufe = if u.vorgemerkt {
            Stufe::Vorgemerkt
        } else if belegt {
            Stufe::Nachgewiesen
        } else {
            Stufe::Gebucht
        };
        if vorhanden >= *n {
            schon += 1;
            if belegt && !u.vorgemerkt {
                // Schon da, jetzt durch den Auszug belegt.
                h.conn.execute(
                    "UPDATE umsatz SET stufe = 'nachgewiesen'
                     WHERE id = (SELECT id FROM umsatz WHERE konto_id = ?1 AND fingerabdruck = ?2
                                 AND stufe <> 'nachgewiesen' ORDER BY id LIMIT 1)",
                    params![konto_id, fa],
                )?;
            }
            continue;
        }
        h.conn.execute(
            "INSERT INTO umsatz(konto_id, datum, wertstellung, betrag_cent, waehrung, gegenpartei,
                                verwendungszweck, mandatsreferenz, glaeubiger_id, stufe, quelle,
                                herkunft_id, fingerabdruck)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                konto_id,
                datum::iso(u.datum),
                u.wertstellung.map(datum::iso),
                u.betrag.als_cent(),
                auszug.waehrung,
                u.gegenpartei,
                u.verwendungszweck,
                u.mandatsreferenz,
                u.glaeubiger_id,
                stufe.als_text(),
                herkunft.art.als_text(),
                herkunft_id,
                fa
            ],
        )?;
        neue_ids.push(h.conn.last_insert_rowid());
        neu += 1;
    }
    crate::buchungen::nach_dem_buchen(h, &neue_ids)?;

    let mut nachweis_bis = None;
    if belegt && let Some(ende) = auszug.endsaldo {
        h.conn.execute(
            "INSERT INTO nachweis(konto_id, bis, endsaldo_cent, quelle) VALUES (?1, ?2, ?3, ?4)",
            params![
                konto_id,
                datum::iso(auszug.bis),
                ende.als_cent(),
                format!("herkunft:{herkunft_id}")
            ],
        )?;
        nachweis_bis = Some(auszug.bis);
    }

    let mut text = format!(
        "{} neue{} Umsätze, {} schon vorhanden.",
        neu,
        if neu == 1 { "r" } else { "" },
        schon
    );
    if neu == 1 {
        text = format!("1 neuer Umsatz, {schon} schon vorhanden.");
    }
    match &saldenprobe {
        Saldenprobe::Stimmt => text.push_str(" Saldenprobe stimmt."),
        Saldenprobe::NichtMoeglich => {}
        Saldenprobe::Abweichung {
            erwartet,
            berechnet,
        } => {
            text.push_str(&format!(
                " Saldenprobe stimmt nicht: Bank meldet {}, gerechnet {}.",
                erwartet.anzeigen(),
                berechnet.anzeigen()
            ));
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &format!("saldenprobe:herkunft:{herkunft_id}"),
                    art: "auszug.saldenprobe",
                    titel: &format!("Saldenprobe prüfen: {}", herkunft.bezeichnung),
                    text: &format!(
                        "Laut Bank {}, aus den Umsätzen gerechnet {}. Differenz {}.",
                        erwartet.anzeigen(),
                        berechnet.anzeigen(),
                        (*erwartet - *berechnet).anzeigen()
                    ),
                    wichtig: true,
                    faellig: None,
                    bezug: Some(Bezug {
                        art: "herkunft".into(),
                        id: herkunft_id,
                    }),
                    antworten: vec![],
                },
                false,
            )?;
        }
    }
    h.protokollieren(Quelle::Automatik, "einlesen", &text)?;
    tx.commit()?;
    Ok(Einlesebericht {
        konto_id,
        herkunft_id,
        neu,
        schon_vorhanden: schon,
        saldenprobe,
        nachweis_bis,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buchungen::{self, KontoArt, NeuesKonto, Zugang};
    use time::macros::date;

    fn haushalt_mit_konto() -> (tempfile::TempDir, Haushalt, i64) {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let id = buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name: "Testkonto",
                bank: "Erfundene Bank",
                art: KontoArt::Giro,
                besitzer: "gemeinsam",
                zugang: Zugang::Auszug,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 10 - 31),
                anfangssaldo: Cent::new(100_000),
            },
        )
        .unwrap();
        // Erfundene IBAN mit falscher Prüfziffer (siehe werkzeuge/geheimnis-pruefung.mjs).
        h.conn
            .execute(
                "UPDATE konto SET iban = 'DE00 1234 5678 9012 3456 78' WHERE id = ?1",
                params![id],
            )
            .unwrap();
        (tmp, h, id)
    }

    fn umsatz(tag: Tag, cent: i64, wer: &str) -> AuszugUmsatz {
        AuszugUmsatz {
            datum: tag,
            wertstellung: None,
            betrag: Cent::new(cent),
            gegenpartei: wer.into(),
            verwendungszweck: "Einkauf".into(),
            mandatsreferenz: None,
            glaeubiger_id: None,
            vorgemerkt: false,
        }
    }

    fn auszug() -> Auszug {
        Auszug {
            konto: KontoHinweis {
                iban: Some("de00123456789012345678".into()),
                sonstiges: None,
            },
            von: Some(date!(2026 - 11 - 01)),
            bis: date!(2026 - 11 - 30),
            anfangssaldo: Some(Cent::new(100_000)),
            endsaldo: Some(Cent::new(100_000 - 2 * 1_250 - 4_599)),
            waehrung: "EUR".into(),
            umsaetze: vec![
                umsatz(date!(2026 - 11 - 03), -1_250, "Bäckerei Korn"),
                umsatz(date!(2026 - 11 - 03), -1_250, "Bäckerei Korn"),
                umsatz(date!(2026 - 11 - 10), -4_599, "Drogerie Hell"),
            ],
        }
    }

    fn herkunft() -> Herkunftsangabe<'static> {
        Herkunftsangabe {
            art: HerkunftArt::Auszug,
            bezeichnung: "Kontoauszug 11/2026",
            format: "test",
            dokument_id: None,
            datei_hash: None,
        }
    }

    #[test]
    fn abnahmefall_1_derselbe_auszug_zweimal() {
        let (_t, h, konto) = haushalt_mit_konto();
        assert_eq!(konto_finden(&h, &auszug().konto).unwrap(), Some(konto));
        let erst = buchen(&h, konto, &auszug(), &herkunft()).unwrap();
        assert_eq!(
            (erst.neu, erst.schon_vorhanden),
            (3, 0),
            "zwei gleiche Käufe bleiben zwei"
        );
        assert_eq!(erst.saldenprobe, Saldenprobe::Stimmt);
        assert_eq!(erst.nachweis_bis, Some(date!(2026 - 11 - 30)));
        let zweit = buchen(&h, konto, &auszug(), &herkunft()).unwrap();
        assert_eq!((zweit.neu, zweit.schon_vorhanden), (0, 3));
        let stand = crate::rechnen::kontostand(&h, konto, date!(2026 - 11 - 30)).unwrap();
        assert_eq!(stand.betrag.cent, 100_000 - 2 * 1_250 - 4_599);
    }

    #[test]
    fn falsche_saldenprobe_meldet_aufgabe_und_kein_nachweis() {
        let (_t, h, konto) = haushalt_mit_konto();
        let mut a = auszug();
        a.endsaldo = Some(Cent::new(1));
        let b = buchen(&h, konto, &a, &herkunft()).unwrap();
        assert!(matches!(b.saldenprobe, Saldenprobe::Abweichung { .. }));
        assert_eq!(b.nachweis_bis, None);
        // Die Sammelaufgabe „ohne Kategorie“ (AP3) zählt hier nicht mit.
        let offen: Vec<_> = aufgaben::offene(&h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art != "kategorien.ohne_kategorie")
            .collect();
        assert_eq!(offen.len(), 1);
        assert!(offen[0].wichtig);
    }
}
