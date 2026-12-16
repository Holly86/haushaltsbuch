//! Schritt 10 · A: Hinweise der Oberfläche – eine Regel für alle Seiten.
//!
//! Drei Stufen:
//! - **Achtung**: bleibt immer sichtbar (Warnung, „vorläufig“, Abweichung). Nie ausblendbar, hat
//!   deshalb keinen Schlüssel hier.
//! - **Hinweis**: eine Zeile, „Mehr“ zeigt Einzelheiten, „Verstanden“ blendet ihn dauerhaft aus –
//!   gemerkt je Haushalt (Tabelle `hinweis_verstanden`).
//! - **Erklärung**: steht nur hinter „?“ und braucht keinen Speicher.
//!
//! Jeder ausblendbare Hinweis hat einen Schlüssel im [`VERZEICHNIS`]. Die Oberfläche fragt den
//! Stand einmal ab ([`stand`]) und meldet „Verstanden“ ([`verstanden`]). Die Einstellung
//! `hinweise.erklaerungen` legt fest, ob Hinweise immer, nur bis „Verstanden“ oder nie erscheinen.

use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::Serialize;

/// Einstellung „Erklärungen“: `immer`, `neue` (Standard) oder `nie`.
pub const EINSTELLUNG: &str = "hinweise.erklaerungen";

/// Ein ausblendbarer Hinweis: Schlüssel, Ort im Programm (Weg in der Seitenleiste) und worum es geht.
pub struct Eintrag {
    pub schluessel: &'static str,
    pub ort: &'static str,
    pub thema: &'static str,
}

const fn e(schluessel: &'static str, ort: &'static str, thema: &'static str) -> Eintrag {
    Eintrag {
        schluessel,
        ort,
        thema,
    }
}

/// Alle ausblendbaren Hinweise des Programms. Ein Schlüssel, den es hier nicht gibt, lässt sich
/// nicht ausblenden (Schutz vor Tippfehlern; der Test `oberflaeche_nutzt_nur_bekannte_schluessel`
/// vergleicht mit den Schlüsseln, die die Oberfläche verwendet).
pub const VERZEICHNIS: &[Eintrag] = &[
    e(
        "auswertung.zeitraum_laeuft",
        "Überblick › Auswertungen",
        "Der gewählte Zeitraum läuft noch",
    ),
    e(
        "auswertung.noch_nicht_belegt",
        "Überblick › Auswertungen",
        "Die letzten Tage sind noch nicht durch Kontoauszüge belegt",
    ),
    e(
        "auswertung.beginn",
        "Überblick › Auswertungen",
        "Abschnitte vor dem Anfangssaldo sind ausgelassen",
    ),
    e(
        "auswertung.hinweis",
        "Überblick › Auswertungen",
        "Weitere Hinweise zu einer Auswertung",
    ),
    e(
        "auswertung.ki_frage",
        "Überblick › Auswertungen",
        "Was die KI bei einer Frage bekommt",
    ),
    e(
        "auswertung.ohne_ki",
        "Überblick › Auswertungen",
        "Fragen ohne KI",
    ),
    e(
        "bericht.laeuft",
        "Überblick › Auswertungen › Jahresrückblick",
        "Das Jahr läuft noch",
    ),
    e(
        "vergleich.statistik",
        "Überblick › Auswertungen › Vergleich mit Durchschnitt",
        "Woher die Vergleichswerte stammen",
    ),
    e(
        "kalender.geteilt",
        "Start › Offene Fristen › Als Kalender-Datei",
        "Kalender sind oft geteilt",
    ),
    e(
        "eingang.heic",
        "Eingang › Bons vom Handy",
        "Fotoformat des iPhones",
    ),
    e(
        "plan.szenario_ohne_ki",
        "Plan › Was wäre wenn",
        "Fragen ohne KI",
    ),
    e(
        "betrieb.jahr_laeuft",
        "Steuern › Betriebe",
        "Das Jahr läuft noch – Zwischenstand",
    ),
    e(
        "jahresabschluss.jahr_laeuft",
        "Steuern › Jahresabschluss",
        "Das Jahr läuft noch",
    ),
    e(
        "jahresabschluss.keine_steuer",
        "Steuern › Jahresabschluss",
        "Hier wird keine Steuer berechnet",
    ),
    e(
        "ki.nach_einlesen_wartet",
        "System › KI und Automatik",
        "Die KI wartet auf eine Antwort zum Einlesen",
    ),
    e(
        "ki.aus",
        "System › KI und Automatik",
        "Die KI ist aus – was das heißt",
    ),
    e(
        "sicherung.alte_datei",
        "System › Daten und Sicherung",
        "Die alte Datei am früheren Speicherort",
    ),
    e("hilfe.leer", "Hilfe", "Noch keine Einträge"),
    e(
        "konten.umrechnung",
        "Geld › Konten",
        "Konten in fremder Währung",
    ),
];

/// Gibt es diesen Schlüssel im Verzeichnis?
pub fn bekannt(schluessel: &str) -> bool {
    VERZEICHNIS.iter().any(|x| x.schluessel == schluessel)
}

/// Ein ausgeblendeter Hinweis, wie System › Haushalt ihn nennt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ausgeblendet {
    pub schluessel: String,
    /// „Überblick › Auswertungen: Der gewählte Zeitraum läuft noch“
    pub text: String,
    /// „ausgeblendet am 30.11.2026“
    pub seit: String,
}

/// Stand der Hinweise für die Oberfläche.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HinweiseStand {
    /// `immer`, `neue` oder `nie`.
    pub modus: String,
    /// Schlüssel, die mit „Verstanden“ ausgeblendet wurden.
    pub verstanden: Vec<String>,
    /// Dieselben mit Klartext, für die Liste unter System › Haushalt.
    pub ausgeblendet: Vec<Ausgeblendet>,
    /// „3 Hinweise ausgeblendet“, „1 Hinweis ausgeblendet“ oder „Kein Hinweis ausgeblendet“.
    pub ausgeblendet_text: String,
}

/// Gewählter Modus; Unlesbares gilt als Standard (`neue`).
pub fn modus(h: &Haushalt) -> Ergebnis<String> {
    let wert = einstellungen::lesen(h, EINSTELLUNG)?;
    Ok(match wert.as_str() {
        "immer" | "nie" => wert,
        _ => "neue".into(),
    })
}

/// Stand für die Oberfläche: Modus und was ausgeblendet ist (in der Reihenfolge des Verzeichnisses).
pub fn stand(h: &Haushalt) -> Ergebnis<HinweiseStand> {
    let mut stmt = h
        .conn
        .prepare("SELECT schluessel, am FROM hinweis_verstanden")?;
    let gemerkt: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let ausgeblendet: Vec<Ausgeblendet> = VERZEICHNIS
        .iter()
        .filter_map(|x| {
            let (_, am) = gemerkt.iter().find(|(s, _)| s == x.schluessel)?;
            Some(Ausgeblendet {
                schluessel: x.schluessel.into(),
                text: format!("{}: {}", x.ort, x.thema),
                seit: match datum::lesen(am) {
                    Some(tag) => format!("ausgeblendet am {}", datum::anzeigen(tag)),
                    None => "ausgeblendet".into(),
                },
            })
        })
        .collect();
    Ok(HinweiseStand {
        modus: modus(h)?,
        verstanden: ausgeblendet.iter().map(|a| a.schluessel.clone()).collect(),
        ausgeblendet_text: match ausgeblendet.len() {
            0 => "Kein Hinweis ausgeblendet".into(),
            1 => "1 Hinweis ausgeblendet".into(),
            n => format!("{n} Hinweise ausgeblendet"),
        },
        ausgeblendet,
    })
}

/// Soll die Oberfläche diesen Hinweis zeigen? `immer`: ja; `nie`: nein; sonst bis „Verstanden“.
pub fn sichtbar(stand: &HinweiseStand, schluessel: &str) -> bool {
    match stand.modus.as_str() {
        "immer" => true,
        "nie" => false,
        _ => !stand.verstanden.iter().any(|s| s == schluessel),
    }
}

/// „Verstanden“: blendet den Hinweis in diesem Haushalt dauerhaft aus. Zweimal ist dasselbe wie einmal.
pub fn verstanden(h: &Haushalt, schluessel: &str, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let Some(eintrag) = VERZEICHNIS.iter().find(|x| x.schluessel == schluessel) else {
        return Err(Fehler::Ungueltig(
            "Diesen Hinweis gibt es nicht (mehr). Er lässt sich nicht ausblenden.".into(),
        ));
    };
    let neu = h.conn.execute(
        "INSERT OR IGNORE INTO hinweis_verstanden(schluessel, am) VALUES (?1, ?2)",
        params![schluessel, datum::iso(heute)],
    )?;
    if neu > 0 {
        h.protokollieren(
            Quelle::Hand,
            "hinweis",
            &format!("Hinweis ausgeblendet: {} ({})", eintrag.thema, eintrag.ort),
        )?;
    }
    Ok(())
}

/// Einen ausgeblendeten Hinweis wieder zeigen.
pub fn wieder_zeigen(h: &Haushalt, schluessel: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let weg = h.conn.execute(
        "DELETE FROM hinweis_verstanden WHERE schluessel = ?1",
        params![schluessel],
    )?;
    if weg == 0 {
        return Ok("Dieser Hinweis war nicht ausgeblendet.".into());
    }
    h.protokollieren(Quelle::Hand, "hinweis", "Ein Hinweis wird wieder gezeigt")?;
    Ok("Der Hinweis wird wieder gezeigt.".into())
}

/// „Ausgeblendete Hinweise wieder zeigen“: alle auf einmal. Liefert den Meldungstext.
pub fn zuruecksetzen(h: &Haushalt) -> Ergebnis<String> {
    h.schreibbar()?;
    let weg = h.conn.execute("DELETE FROM hinweis_verstanden", [])?;
    if weg == 0 {
        return Ok("Es war kein Hinweis ausgeblendet.".into());
    }
    h.protokollieren(
        Quelle::Hand,
        "hinweis",
        "Ausgeblendete Hinweise werden wieder gezeigt",
    )?;
    Ok(match weg {
        1 => "1 Hinweis wird wieder gezeigt.".into(),
        n => format!("{n} Hinweise werden wieder gezeigt."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use time::macros::date;

    fn haushalt() -> (tempfile::TempDir, Haushalt) {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        (tmp, h)
    }

    #[test]
    fn verstanden_blendet_aus_und_zuruecksetzen_zeigt_wieder() {
        let (_tmp, h) = haushalt();
        let heute = date!(2026 - 11 - 30);
        let s = stand(&h).unwrap();
        assert_eq!(s.modus, "neue");
        assert!(s.verstanden.is_empty());
        assert_eq!(s.ausgeblendet_text, "Kein Hinweis ausgeblendet");
        assert!(sichtbar(&s, "auswertung.zeitraum_laeuft"));

        verstanden(&h, "auswertung.zeitraum_laeuft", heute).unwrap();
        // Zweimal „Verstanden“ ist kein Fehler und kein zweiter Eintrag.
        verstanden(&h, "auswertung.zeitraum_laeuft", heute).unwrap();
        let s = stand(&h).unwrap();
        assert_eq!(s.verstanden, vec!["auswertung.zeitraum_laeuft".to_string()]);
        assert_eq!(s.ausgeblendet_text, "1 Hinweis ausgeblendet");
        assert_eq!(
            s.ausgeblendet[0].text,
            "Überblick › Auswertungen: Der gewählte Zeitraum läuft noch"
        );
        assert_eq!(s.ausgeblendet[0].seit, "ausgeblendet am 30.11.2026");
        assert!(!sichtbar(&s, "auswertung.zeitraum_laeuft"));
        assert!(sichtbar(&s, "auswertung.beginn"));

        verstanden(&h, "ki.aus", heute).unwrap();
        assert_eq!(
            stand(&h).unwrap().ausgeblendet_text,
            "2 Hinweise ausgeblendet"
        );
        assert_eq!(
            wieder_zeigen(&h, "ki.aus").unwrap(),
            "Der Hinweis wird wieder gezeigt."
        );
        assert_eq!(zuruecksetzen(&h).unwrap(), "1 Hinweis wird wieder gezeigt.");
        assert!(stand(&h).unwrap().verstanden.is_empty());
        assert_eq!(
            zuruecksetzen(&h).unwrap(),
            "Es war kein Hinweis ausgeblendet."
        );
    }

    #[test]
    fn unbekannter_schluessel_wird_abgelehnt() {
        let (_tmp, h) = haushalt();
        let f = verstanden(&h, "gibt.es.nicht", date!(2026 - 11 - 30)).unwrap_err();
        assert!(matches!(f, Fehler::Ungueltig(_)));
        assert!(stand(&h).unwrap().verstanden.is_empty());
    }

    #[test]
    fn modus_immer_und_nie() {
        let (_tmp, h) = haushalt();
        verstanden(&h, "ki.aus", date!(2026 - 11 - 30)).unwrap();
        einstellungen::setzen(&h, EINSTELLUNG, "immer").unwrap();
        let s = stand(&h).unwrap();
        // „immer“ zeigt auch, was schon verstanden war; gemerkt bleibt es trotzdem.
        assert!(sichtbar(&s, "ki.aus"));
        assert_eq!(s.verstanden.len(), 1);
        einstellungen::setzen(&h, EINSTELLUNG, "nie").unwrap();
        let s = stand(&h).unwrap();
        assert!(!sichtbar(&s, "ki.aus"));
        assert!(!sichtbar(&s, "auswertung.beginn"));
        einstellungen::zuruecksetzen(&h, EINSTELLUNG).unwrap();
        assert_eq!(modus(&h).unwrap(), "neue");
    }

    #[test]
    fn nur_lesend_merkt_nichts() {
        let tmp = tempfile::tempdir().unwrap();
        let pfad = tmp.path().join("t.hhb");
        drop(Haushalt::anlegen(&pfad, "erfunden-123", "Test").unwrap());
        let h = Haushalt::oeffnen(&pfad, "erfunden-123", true).unwrap();
        assert!(matches!(
            verstanden(&h, "ki.aus", date!(2026 - 11 - 30)),
            Err(Fehler::NurLesen)
        ));
        assert_eq!(stand(&h).unwrap().modus, "neue");
    }

    #[test]
    fn schluessel_sind_eindeutig() {
        let mut gesehen = HashSet::new();
        for x in VERZEICHNIS {
            assert!(gesehen.insert(x.schluessel), "{} doppelt", x.schluessel);
            assert!(
                x.schluessel
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_'),
                "{}: nur Kleinbuchstaben, Punkt und Unterstrich",
                x.schluessel
            );
        }
    }

    /// Jeder Schlüssel, den die Oberfläche an `<Hinweis kennung="…">` schreibt, steht im Verzeichnis –
    /// und jeder Eintrag des Verzeichnisses wird verwendet (von der Oberfläche oder vom Kern).
    #[test]
    fn oberflaeche_nutzt_nur_bekannte_schluessel() {
        let wurzel = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src");
        let mut verwendet = HashSet::new();
        let mut stapel = vec![wurzel];
        while let Some(ordner) = stapel.pop() {
            for eintrag in std::fs::read_dir(&ordner).unwrap() {
                let pfad = eintrag.unwrap().path();
                if pfad.is_dir() {
                    stapel.push(pfad);
                } else if pfad.extension().is_some_and(|x| x == "tsx") {
                    let text = std::fs::read_to_string(&pfad).unwrap();
                    for stueck in text.split("kennung=\"").skip(1) {
                        let schluessel = stueck.split('"').next().unwrap_or("");
                        if schluessel.contains('.') {
                            assert!(
                                bekannt(schluessel),
                                "{}: Hinweis „{schluessel}“ fehlt in hinweise::VERZEICHNIS",
                                pfad.display()
                            );
                            verwendet.insert(schluessel.to_string());
                        }
                    }
                }
            }
        }
        // Schlüssel, die der Kern selbst an seine Hinweise schreibt.
        let kern: HashSet<&str> = crate::auswertung::HINWEIS_SCHLUESSEL
            .iter()
            .copied()
            .collect();
        for x in VERZEICHNIS {
            assert!(
                verwendet.contains(x.schluessel) || kern.contains(x.schluessel),
                "Hinweis „{}“ steht im Verzeichnis, wird aber nirgends verwendet",
                x.schluessel
            );
        }
    }
}
