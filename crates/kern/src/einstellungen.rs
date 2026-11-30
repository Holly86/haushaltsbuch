//! Einstellungen des Haushalts. Jede Einstellung hat einen Standardwert.
//! Geheimnisse (FinTS-Nummer, Schlüssel) liegen nur in der verschlüsselten Datei
//! und werden nirgends im Klartext angezeigt oder exportiert.

use crate::datei::{Haushalt, Quelle};
use crate::fehler::{Ergebnis, Fehler};
use rusqlite::params;
use serde::Serialize;

pub struct Definition {
    pub schluessel: &'static str,
    pub titel: &'static str,
    pub hinweis: &'static str,
    pub standard: &'static str,
    pub geheim: bool,
}

pub const DEFINITIONEN: &[Definition] = &[
    Definition {
        schluessel: "sicherheit.sperren_nach_minuten",
        titel: "Automatisch sperren nach",
        hinweis: "Minuten ohne Eingabe, bis das Programm sperrt.",
        standard: "15",
        geheim: false,
    },
    Definition {
        schluessel: "sicherung.ziel",
        titel: "Sicherungsziel",
        hinweis: "Ordner auf USB-Stick oder NAS. Leer heißt: noch kein Ziel.",
        standard: "",
        geheim: false,
    },
    Definition {
        schluessel: "sicherung.automatisch",
        titel: "Automatisch sichern",
        hinweis: "Täglich, beim ersten Öffnen nach 03:00.",
        standard: "taeglich",
        geheim: false,
    },
    Definition {
        schluessel: "fints.produktnummer",
        titel: "FinTS-Produktregistrierungsnummer",
        hinweis: "Jeder Haushalt beantragt seine eigene Nummer bei der Deutschen Kreditwirtschaft.",
        standard: "",
        geheim: true,
    },
    Definition {
        schluessel: "ki.schluessel",
        titel: "KI-Schlüssel",
        hinweis: "Eigener Schlüssel beim KI-Anbieter. Ohne Schlüssel bleibt die KI aus.",
        standard: "",
        geheim: true,
    },
    Definition {
        schluessel: "rechnen.gehaelter_prozent",
        titel: "Erwartete Gehälter zählen mit",
        hinweis: "Prozent für die Prognose „mit Sicherheit“.",
        standard: "90",
        geheim: false,
    },
    Definition {
        schluessel: "rechnen.mindestreserve_cent",
        titel: "Mindestreserve",
        hinweis: "Wird vom freien Betrag immer abgezogen.",
        standard: "100000",
        geheim: false,
    },
    Definition {
        schluessel: "kalender.bundesland",
        titel: "Feiertage für Bankarbeitstage",
        hinweis: "Bundesland, dessen Feiertage gelten.",
        standard: "NI",
        geheim: false,
    },
    // ── AP1 Import ──
    Definition {
        schluessel: "import.abgleich_tage",
        titel: "Gleiche Buchung aus mehreren Quellen",
        hinweis: "So viele Tage dürfen Buchungstag oder Wertstellung abweichen, damit derselbe Betrag mit ähnlichem Text als dieselbe Buchung gilt.",
        standard: "3",
        geheim: false,
    },
    // ── AP2 Eingang ──

    // ── AP3 Kategorien und Regeln ──
    Definition {
        schluessel: "kategorien.regelvorschlag_ab",
        titel: "Regel vorschlagen ab",
        hinweis: "So oft gleich von Hand zugeordnet, dann schlägt das Programm eine Regel vor.",
        standard: "3",
        geheim: false,
    },
    Definition {
        schluessel: "kategorien.umbuchung_tage",
        titel: "Umbuchung: Gegenstück bis",
        hinweis: "Tage Abstand, in denen das Gegenstück einer Umbuchung gesucht wird.",
        standard: "3",
        geheim: false,
    },
    // ── AP4 Aufgaben und Erfassen ──
    Definition {
        schluessel: "aufgaben.auszug_fehlt_nach_tagen",
        titel: "Kontoauszug fehlt nach",
        hinweis: "Tage ohne neuen Kontoauszug, bis „Zu erledigen“ an den Auszug erinnert.",
        standard: "35",
        geheim: false,
    },
    // ── AP5 Plan und Liquidität ──
    Definition {
        schluessel: "plan.untergrenze_je_konto_cent",
        titel: "Untergrenze je Konto",
        hinweis: "Fällt ein Konto in der Vorschau unter diesen Betrag (in Cent), meldet das Programm einen Engpass. 0 heißt: erst im Minus.",
        standard: "0",
        geheim: false,
    },
    // ── P1 Planen ──

    // ── P2 Monatsabschluss ──

    // ── P3 Verträge und Wächter ──

    // ── P4 Besitz und Energie ──
    Definition {
        schluessel: "besitz.frist_vorlauf_tage",
        titel: "Fristen von Gegenständen melden",
        hinweis: "So viele Tage vor dem Ende von Gewährleistung, Beweislastumkehr oder Herstellergarantie erscheint die Frist in „Zu erledigen“.",
        standard: "30",
        geheim: false,
    },
    Definition {
        schluessel: "besitz.widerruf_vorlauf_tage",
        titel: "Rückgabefrist melden",
        hinweis: "So viele Tage vor dem Ende der Rückgabefrist (online gekauft, 14 Tage) fragt „Zu erledigen“: behalten oder zurückgeben?",
        standard: "7",
        geheim: false,
    },
    Definition {
        schluessel: "besitz.gegenstand_ab_cent",
        titel: "Gegenstand anlegen ab",
        hinweis: "Kassenbons und Rechnungen unter diesem Betrag (in Cent) werden nur abgelegt, ohne Gegenstand mit Fristen.",
        standard: "2500",
        geheim: false,
    },
    Definition {
        schluessel: "besitz.zahlung_tage",
        titel: "Zahlung zum Kauf suchen",
        hinweis: "So viele Tage vor und nach dem Kauf (bzw. der Lieferung) wird eine Zahlung mit gleichem Betrag und ähnlichem Händlernamen gesucht.",
        standard: "10",
        geheim: false,
    },
    Definition {
        schluessel: "energie.abweichung_prozent",
        titel: "Energie: deutliche Abweichung ab",
        hinweis: "Prozent der Abschläge. Erst wenn die voraussichtliche Nachzahlung oder Erstattung mindestens so groß ist (und den Betrag unten erreicht), erscheint ein Hinweis.",
        standard: "15",
        geheim: false,
    },
    Definition {
        schluessel: "energie.abweichung_cent",
        titel: "Energie: Abweichung mindestens",
        hinweis: "Betrag in Cent, den die voraussichtliche Nachzahlung oder Erstattung mindestens erreichen muss, damit ein Hinweis erscheint.",
        standard: "5000",
        geheim: false,
    },
    // ── P5 KI und Automatik ──
];

pub fn definition(schluessel: &str) -> Ergebnis<&'static Definition> {
    DEFINITIONEN
        .iter()
        .find(|d| d.schluessel == schluessel)
        .ok_or_else(|| Fehler::Ungueltig(format!("Unbekannte Einstellung: {schluessel}")))
}

/// Wert lesen; ist nichts gesetzt, gilt der Standard.
pub fn lesen(h: &Haushalt, schluessel: &str) -> Ergebnis<String> {
    let d = definition(schluessel)?;
    let mut stmt = h
        .conn
        .prepare_cached("SELECT wert FROM einstellung WHERE schluessel = ?1")?;
    let mut rows = stmt.query(params![schluessel])?;
    Ok(match rows.next()? {
        Some(r) => r.get(0)?,
        None => d.standard.to_string(),
    })
}

pub fn setzen(h: &Haushalt, schluessel: &str, wert: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let d = definition(schluessel)?;
    h.conn.execute(
        "INSERT INTO einstellung(schluessel, wert, geheim) VALUES (?1, ?2, ?3)
         ON CONFLICT(schluessel) DO UPDATE SET wert = excluded.wert, geheim = excluded.geheim",
        params![schluessel, wert, d.geheim],
    )?;
    let angezeigt = if d.geheim {
        "••••".to_string()
    } else {
        format!("„{wert}“")
    };
    h.protokollieren(
        Quelle::Hand,
        "einstellung",
        &format!("{} auf {angezeigt} gesetzt", d.titel),
    )
}

pub fn zuruecksetzen(h: &Haushalt, schluessel: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let d = definition(schluessel)?;
    h.conn.execute(
        "DELETE FROM einstellung WHERE schluessel = ?1",
        params![schluessel],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "einstellung",
        &format!("{} auf Standard zurückgesetzt", d.titel),
    )
}

#[derive(Clone, Debug, Serialize)]
pub struct EinstellungAnzeige {
    pub schluessel: String,
    pub titel: String,
    pub hinweis: String,
    /// Bei Geheimnissen nur „eingetragen“ oder leer, nie der Wert.
    pub wert: String,
    pub standard: String,
    pub geaendert: bool,
    pub geheim: bool,
}

pub fn uebersicht(h: &Haushalt) -> Ergebnis<Vec<EinstellungAnzeige>> {
    let mut liste = Vec::new();
    for d in DEFINITIONEN {
        let gesetzt: Option<String> = h
            .conn
            .query_row(
                "SELECT wert FROM einstellung WHERE schluessel = ?1",
                params![d.schluessel],
                |r| r.get(0),
            )
            .ok();
        let wert = gesetzt.clone().unwrap_or_else(|| d.standard.to_string());
        liste.push(EinstellungAnzeige {
            schluessel: d.schluessel.into(),
            titel: d.titel.into(),
            hinweis: d.hinweis.into(),
            wert: if d.geheim {
                if wert.is_empty() {
                    String::new()
                } else {
                    "eingetragen".into()
                }
            } else {
                wert
            },
            standard: d.standard.into(),
            geaendert: gesetzt.is_some(),
            geheim: d.geheim,
        });
    }
    Ok(liste)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_setzen_zuruecksetzen_und_geheimnisse() {
        let dir = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&dir.path().join("h.hhb"), "geheim-1234", "T").unwrap();
        assert_eq!(lesen(&h, "rechnen.gehaelter_prozent").unwrap(), "90");
        setzen(&h, "rechnen.gehaelter_prozent", "85").unwrap();
        assert_eq!(lesen(&h, "rechnen.gehaelter_prozent").unwrap(), "85");
        zuruecksetzen(&h, "rechnen.gehaelter_prozent").unwrap();
        assert_eq!(lesen(&h, "rechnen.gehaelter_prozent").unwrap(), "90");

        setzen(&h, "fints.produktnummer", "ERFUNDEN-1234").unwrap();
        assert_eq!(lesen(&h, "fints.produktnummer").unwrap(), "ERFUNDEN-1234");
        let liste = uebersicht(&h).unwrap();
        let fints = liste
            .iter()
            .find(|e| e.schluessel == "fints.produktnummer")
            .unwrap();
        assert_eq!(fints.wert, "eingetragen");
        let protokoll: String = h
            .conn
            .query_row("SELECT group_concat(inhalt, '|') FROM protokoll", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(!protokoll.contains("ERFUNDEN-1234"));
        assert!(lesen(&h, "gibt.es.nicht").is_err());
    }
}
