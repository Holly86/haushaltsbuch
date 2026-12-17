//! Programmversion und „Was ist neu“. Die Liste steht in `docs/WAS-IST-NEU.md` und wird beim
//! Bauen eingebettet: Überschriften `## …` sind die Schritte, Zeilen `- …` ihre Punkte.

use crate::datei::SCHEMA_STAND;
use serde::Serialize;

/// Version des Programms (aus `Cargo.toml` des Arbeitsbereichs; der Installer nutzt dieselbe).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const WAS_IST_NEU: &str = include_str!("../../../../docs/WAS-IST-NEU.md");

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Neuigkeit {
    pub titel: String,
    pub punkte: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VersionAnzeige {
    /// „Version 0.1.0“
    pub programm: String,
    /// „Aufbau der Haushaltsdatei: Stand 23“
    pub datenstand: String,
    /// Was beim Update mit den Daten passiert.
    pub update: String,
    /// Neuester Schritt zuerst.
    pub neuigkeiten: Vec<Neuigkeit>,
}

/// Liest die Liste aus Markdown: `## Titel`, darunter `- Punkt`. Alles andere wird übergangen.
pub fn lesen(text: &str) -> Vec<Neuigkeit> {
    let mut liste: Vec<Neuigkeit> = Vec::new();
    for zeile in text.lines() {
        let zeile = zeile.trim_end();
        if let Some(titel) = zeile.strip_prefix("## ") {
            liste.push(Neuigkeit {
                titel: titel.trim().into(),
                punkte: Vec::new(),
            });
        } else if let Some(punkt) = zeile.strip_prefix("- ")
            && let Some(letzte) = liste.last_mut()
        {
            letzte.punkte.push(punkt.trim().replace("**", ""));
        } else if let Some(fortsetzung) = zeile.strip_prefix("  ")
            && let Some(letzte) = liste.last_mut()
            && let Some(punkt) = letzte.punkte.last_mut()
        {
            // Umbrochene Zeile gehört zum vorigen Punkt.
            punkt.push(' ');
            punkt.push_str(fortsetzung.trim());
        }
    }
    liste.retain(|n| !n.punkte.is_empty());
    liste
}

pub fn anzeige() -> VersionAnzeige {
    VersionAnzeige {
        programm: format!("Version {VERSION}"),
        datenstand: format!("Aufbau der Haushaltsdatei: Stand {SCHEMA_STAND}"),
        update: "Ein Update ersetzt nur das Programm. Die Haushaltsdatei bleibt, wo sie ist, und wird beim ersten Öffnen auf den neuen Stand gebracht – auch aus älteren Fassungen.".into(),
        neuigkeiten: lesen(WAS_IST_NEU),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liest_schritte_und_punkte() {
        let n = lesen(
            "# Was ist neu\n\nEinleitung\n\n## Schritt 2\n- **Neu**: zwei\n  mit Umbruch\n- drei\n\n## Leer\n\n## Schritt 1\n- eins\n",
        );
        assert_eq!(
            n,
            vec![
                Neuigkeit {
                    titel: "Schritt 2".into(),
                    punkte: vec!["Neu: zwei mit Umbruch".into(), "drei".into()],
                },
                Neuigkeit {
                    titel: "Schritt 1".into(),
                    punkte: vec!["eins".into()],
                },
            ]
        );
    }

    #[test]
    fn eingebettete_liste_hat_alle_schritte() {
        let a = anzeige();
        assert!(a.neuigkeiten.len() >= 6, "{:?}", a.neuigkeiten);
        // Neuester Eintrag zuerst; die Schritte davor bleiben in der Liste.
        assert!(a.neuigkeiten[0].titel.contains("Schritt 10"));
        assert!(a.neuigkeiten[1].titel.contains("Schritt 9"));
        assert!(a.neuigkeiten[2].titel.contains("Schritt 8"));
        assert!(a.neuigkeiten[3].titel.contains("Schritt 7"));
        assert!(a.neuigkeiten[4].titel.contains("Schritt 6"));
        assert!(a.neuigkeiten[5].titel.contains("Übersichtlicher"));
        assert!(a.neuigkeiten.iter().any(|n| n.titel.contains("Schritt 5")));
        assert!(a.neuigkeiten.iter().any(|n| n.titel.contains("Schritt 4")));
        assert_eq!(a.programm, format!("Version {VERSION}"));
    }

    /// Der Installer (tauri.conf.json) trägt dieselbe Version wie das Programm.
    #[test]
    fn installer_hat_dieselbe_version() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../../../../app/src-tauri/tauri.conf.json"))
                .unwrap();
        assert_eq!(conf["version"].as_str(), Some(VERSION));
    }
}
