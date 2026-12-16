//! Schritt 10 · V · „Bons vom Handy“: Ordner der üblichen Cloud-Speicher auf diesem Rechner finden
//! und darin einen Unterordner für Bons einrichten.
//!
//! Gesucht wird nur an bekannten Stellen (Umgebungsvariablen von OneDrive, die üblichen Ordner
//! von Google Drive, Dropbox und iCloud im Benutzerordner). Es wird nichts durchsucht und nichts
//! gelesen – nur gefragt, ob es den Ordner gibt.
//!
//! **Angelegt wird nur auf Klick** und nur genau ein leerer Unterordner [`UNTERORDNER`] in einem
//! der gefundenen Cloud-Ordner – nie an einer frei übergebenen Stelle. Danach gilt für ihn wie
//! für jeden beobachteten Ordner: nur lesen.
//!
//! Alle Zugriffe auf Rechner und Dateisystem laufen über [`Umgebung`], damit Tests und der
//! Beispielhaushalt ohne echten Rechner auskommen ([`Beispiel`]).

use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use serde::Serialize;
use std::path::Path;
use time::OffsetDateTime;

/// Name des Unterordners, der vorgeschlagen und auf Wunsch angelegt wird.
pub const UNTERORDNER: &str = "Haushaltsbuch-Bons";

/// Was die Erkennung vom Rechner wissen muss.
pub trait Umgebung {
    /// Wert einer Umgebungsvariable (`OneDrive`, `USERPROFILE` …).
    fn variable(&self, name: &str) -> Option<String>;
    fn ist_ordner(&self, pfad: &str) -> bool;
    /// Legt genau diesen einen Ordner an (der Ordner darüber muss schon da sein).
    fn ordner_anlegen(&self, pfad: &str) -> std::io::Result<()>;
}

/// Der echte Rechner.
pub struct Rechner;

impl Umgebung for Rechner {
    fn variable(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|w| !w.trim().is_empty())
    }
    fn ist_ordner(&self, pfad: &str) -> bool {
        Path::new(pfad).is_dir()
    }
    fn ordner_anlegen(&self, pfad: &str) -> std::io::Result<()> {
        std::fs::create_dir(pfad)
    }
}

/// Feste, erfundene Werte für den Beispielhaushalt, die Vorschau und Rechner ohne Windows.
/// Fasst nie etwas an: „Anlegen“ gelingt, ohne dass etwas geschieht.
pub struct Beispiel;

const BEISPIEL_ORDNER: &[&str] = &[
    "C:\\Users\\Lena\\OneDrive",
    "C:\\Users\\Lena\\Dropbox",
    "G:\\Meine Ablage",
];

impl Umgebung for Beispiel {
    fn variable(&self, name: &str) -> Option<String> {
        match name {
            "USERPROFILE" => Some("C:\\Users\\Lena".into()),
            "OneDrive" | "OneDriveConsumer" => Some("C:\\Users\\Lena\\OneDrive".into()),
            _ => None,
        }
    }
    fn ist_ordner(&self, pfad: &str) -> bool {
        BEISPIEL_ORDNER.contains(&pfad)
    }
    fn ordner_anlegen(&self, _pfad: &str) -> std::io::Result<()> {
        Ok(())
    }
}

/// Die passende Umgebung: unter Windows der echte Rechner, sonst (Tests, Vorschau) das Beispiel.
pub fn umgebung(beispielhaushalt: bool) -> Box<dyn Umgebung + Send + Sync> {
    if beispielhaushalt || !cfg!(windows) {
        Box::new(Beispiel)
    } else {
        Box::new(Rechner)
    }
}

/// Ein gefundener Cloud-Ordner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CloudOrdner {
    pub kennung: String,
    /// „OneDrive“, „Google Drive“ …
    pub dienst: String,
    pub pfad: String,
    /// Der vorgeschlagene Unterordner für Bons.
    pub ziel: String,
    /// Den Unterordner gibt es schon.
    pub vorhanden: bool,
    /// Sichtbarer Hinweis (z. B. dienstlicher Speicher).
    pub hinweis: Option<String>,
    /// Schritt für Schritt für das Handy.
    pub schritte: Vec<String>,
}

fn verbinden(ordner: &str, name: &str) -> String {
    let trenner = if ordner.contains('\\') || !ordner.starts_with('/') {
        '\\'
    } else {
        '/'
    };
    format!("{}{trenner}{name}", ordner.trim_end_matches(['\\', '/']))
}

fn schritte(dienst: &str, app: &str) -> Vec<String> {
    vec![
        format!("Auf dem Handy die App „{app}“ öffnen und mit demselben Konto anmelden wie auf diesem PC."),
        format!("Dort den Ordner „{UNTERORDNER}“ öffnen."),
        "Auf „+“ tippen und „Foto aufnehmen“ oder „Scannen“ wählen, den Bon fotografieren und speichern. Ein schon gemachtes Foto geht auch: in der Galerie „Teilen“ wählen, dann die App und diesen Ordner.".into(),
        format!("Sobald {dienst} das Foto auf den PC übertragen hat und das Haushaltsbuch offen ist, liegt der Bon im Eingang."),
    ]
}

/// Sucht die Cloud-Ordner an den bekannten Stellen. Derselbe Ordner erscheint nur einmal.
pub fn erkennen(u: &dyn Umgebung) -> Vec<CloudOrdner> {
    // (Kennung, Dienst, App auf dem Handy, Ordner, Hinweis)
    let mut kandidaten: Vec<(&str, &str, &str, String, Option<&str>)> = Vec::new();
    let dienstlich = "Dienstlicher Speicher: Ihn verwaltet der Arbeitgeber oder die Schule. Für private Bons besser einen privaten Speicher nehmen.";
    if let Some(p) = u.variable("OneDriveConsumer") {
        kandidaten.push(("onedrive-privat", "OneDrive (privat)", "OneDrive", p, None));
    }
    if let Some(p) = u.variable("OneDriveCommercial") {
        kandidaten.push((
            "onedrive-arbeit",
            "OneDrive (Arbeit oder Schule)",
            "OneDrive",
            p,
            Some(dienstlich),
        ));
    }
    if let Some(p) = u.variable("OneDrive") {
        kandidaten.push(("onedrive", "OneDrive", "OneDrive", p, None));
    }
    if let Some(profil) = u.variable("USERPROFILE") {
        kandidaten.push((
            "google-drive",
            "Google Drive",
            "Google Drive",
            verbinden(&profil, "Google Drive"),
            None,
        ));
        kandidaten.push((
            "dropbox",
            "Dropbox",
            "Dropbox",
            verbinden(&profil, "Dropbox"),
            None,
        ));
        kandidaten.push((
            "icloud",
            "iCloud Drive",
            "Dateien",
            verbinden(&profil, "iCloudDrive"),
            None,
        ));
    }
    // Google Drive für Desktop hängt sich als eigenes Laufwerk ein – meist G:, sonst der nächste
    // freie Buchstabe. Nur wenige Buchstaben und nur der bekannte Ordnername: Ein getrenntes
    // Netzlaufwerk soll hier nicht warten lassen.
    for buchstabe in ['G', 'H', 'I', 'J'] {
        for name in ["Meine Ablage", "My Drive"] {
            kandidaten.push((
                "google-drive-laufwerk",
                "Google Drive",
                "Google Drive",
                format!("{buchstabe}:\\{name}"),
                None,
            ));
        }
    }
    let mut liste: Vec<CloudOrdner> = Vec::new();
    for (kennung, dienst, app, pfad, hinweis) in kandidaten {
        let pfad = pfad.trim().trim_end_matches(['\\', '/']).to_string();
        if pfad.is_empty()
            || liste.iter().any(|c| c.pfad.eq_ignore_ascii_case(&pfad))
            || !u.ist_ordner(&pfad)
        {
            continue;
        }
        // Zwei Ordner desselben Dienstes (z. B. altes und neues Google Drive): Kennung eindeutig.
        let kennung = if liste.iter().any(|c| c.kennung == kennung) {
            format!("{kennung}-{}", liste.len() + 1)
        } else {
            kennung.to_string()
        };
        let ziel = verbinden(&pfad, UNTERORDNER);
        liste.push(CloudOrdner {
            kennung,
            dienst: dienst.into(),
            vorhanden: u.ist_ordner(&ziel),
            ziel,
            pfad,
            hinweis: hinweis.map(String::from),
            schritte: schritte(dienst, app),
        });
    }
    liste
}

/// Alles für den Dialog „Bons vom Handy“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HandyBonsAnsicht {
    pub nur_lesen: bool,
    pub ordner: Vec<CloudOrdner>,
    /// Kennung des Cloud-Ordners, dessen Bon-Ordner schon beobachtet wird.
    pub eingerichtet: Option<String>,
    /// Sichtbar, wenn schon ein anderer Ordner beobachtet wird.
    pub anderer_ordner: Option<String>,
    /// Wenn kein Cloud-Ordner gefunden wurde: was stattdessen geht.
    pub leer: Option<String>,
    /// Sichtbar: Fotos müssen als JPG oder PNG ankommen.
    pub format_hinweis: String,
    /// Hinter „?“.
    pub erklaerung: String,
    pub unterordner: String,
}

/// Baut die Ansicht aus dem, was [`erkennen`] gefunden hat (ohne Zugriff auf das Dateisystem).
pub fn ansicht(h: &Haushalt, gefunden: Vec<CloudOrdner>) -> Ergebnis<HandyBonsAnsicht> {
    let aktiv = einstellungen::lesen(h, "ordner.aktiv")? == "ja";
    let pfad = einstellungen::lesen(h, "ordner.pfad")?;
    let eingerichtet = gefunden
        .iter()
        .find(|c| aktiv && c.ziel.eq_ignore_ascii_case(&pfad))
        .map(|c| c.kennung.clone());
    let anderer_ordner = (aktiv && !pfad.is_empty() && eingerichtet.is_none()).then(|| {
        format!(
            "Zurzeit wird „{pfad}“ beobachtet. Das Programm beobachtet einen Ordner: Mit dem Einrichten gilt stattdessen der neue. Was schon im Eingang liegt, bleibt."
        )
    });
    Ok(HandyBonsAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        leer: gefunden.is_empty().then(|| {
            "Auf diesem PC wurde kein Ordner von OneDrive, Google Drive, Dropbox oder iCloud gefunden. Mit jedem anderen Ordner, den das Handy füllt (z. B. auf einem Netzlaufwerk), geht es genauso: unter System › Anbindungen › Ordner wählen und das Beobachten einschalten.".to_string()
        }),
        ordner: gefunden,
        eingerichtet,
        anderer_ordner,
        format_hinweis: "Übernommen werden Fotos als JPG oder PNG und PDF-Dateien. iPhone: unter Einstellungen › Kamera › Formate „Maximale Kompatibilität“ wählen, sonst kommen Fotos als HEIC an und bleiben liegen.".into(),
        erklaerung: "Das Programm legt nur den einen leeren Ordner an und liest danach nur noch darin – es ändert, verschiebt und löscht dort nichts. Die Fotos überträgt der Cloud-Speicher, nicht das Haushaltsbuch. Ein Bon im Eingang wird wie jeder andere erkannt und kann einer Buchung zugeordnet werden.".into(),
        unterordner: UNTERORDNER.into(),
    })
}

/// Der Ordner, der eingerichtet werden soll – geprüft und, wenn nötig, angelegt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ziel {
    pub pfad: String,
    pub neu_angelegt: bool,
}

/// Teil 1 (ohne Haushalt, fasst das Dateisystem an): sucht den Cloud-Ordner mit dieser Kennung
/// neu und legt den Unterordner an, wenn es ihn noch nicht gibt.
pub fn ziel_vorbereiten(u: &dyn Umgebung, kennung: &str) -> Ergebnis<Ziel> {
    let Some(c) = erkennen(u).into_iter().find(|c| c.kennung == kennung) else {
        return Err(Fehler::Ungueltig(
            "Diesen Cloud-Ordner gibt es auf dem PC nicht (mehr). Bitte den Dialog neu öffnen."
                .into(),
        ));
    };
    if c.vorhanden {
        return Ok(Ziel {
            pfad: c.ziel,
            neu_angelegt: false,
        });
    }
    u.ordner_anlegen(&c.ziel).map_err(|e| {
        Fehler::Ungueltig(format!(
            "Der Ordner „{}“ ließ sich nicht anlegen ({}). Bitte im Explorer von Hand anlegen und den Dialog neu öffnen.",
            c.ziel,
            e.kind()
        ))
    })?;
    Ok(Ziel {
        pfad: c.ziel,
        neu_angelegt: true,
    })
}

/// Teil 2 (kurz, mit Haushalt): den Ordner beobachten. Antwort: Meldungstext.
pub fn uebernehmen(h: &Haushalt, ziel: &Ziel, jetzt: OffsetDateTime) -> Ergebnis<String> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    super::einstellung_setzen(h, "ordner.pfad", &ziel.pfad, jetzt)?;
    super::einstellung_setzen(h, "ordner.aktiv", "ja", jetzt)?;
    schritt.commit()?;
    Ok(format!(
        "{} Er wird jetzt beobachtet: Fotos, die dort ankommen, landen von selbst im Eingang.",
        if ziel.neu_angelegt {
            format!("Ordner „{}“ angelegt.", ziel.pfad)
        } else {
            format!("Ordner „{}“ gab es schon.", ziel.pfad)
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// Erfundener Rechner: Variablen und Ordner aus Listen; merkt sich, was angelegt wurde.
    #[derive(Default)]
    struct Attrappe {
        variablen: HashMap<&'static str, &'static str>,
        ordner: RefCell<Vec<String>>,
        angelegt: RefCell<Vec<String>>,
        anlegen_scheitert: bool,
    }

    impl Umgebung for Attrappe {
        fn variable(&self, name: &str) -> Option<String> {
            self.variablen.get(name).map(|w| w.to_string())
        }
        fn ist_ordner(&self, pfad: &str) -> bool {
            self.ordner.borrow().iter().any(|o| o == pfad)
        }
        fn ordner_anlegen(&self, pfad: &str) -> std::io::Result<()> {
            if self.anlegen_scheitert {
                return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
            }
            self.angelegt.borrow_mut().push(pfad.into());
            self.ordner.borrow_mut().push(pfad.into());
            Ok(())
        }
    }

    fn rechner() -> Attrappe {
        Attrappe {
            variablen: HashMap::from([
                ("USERPROFILE", "C:\\Users\\Tom"),
                ("OneDrive", "C:\\Users\\Tom\\OneDrive"),
                ("OneDriveConsumer", "C:\\Users\\Tom\\OneDrive\\"),
                (
                    "OneDriveCommercial",
                    "C:\\Users\\Tom\\OneDrive - Beispiel GmbH",
                ),
            ]),
            ordner: RefCell::new(vec![
                "C:\\Users\\Tom\\OneDrive".into(),
                "C:\\Users\\Tom\\OneDrive - Beispiel GmbH".into(),
                "C:\\Users\\Tom\\Dropbox".into(),
                "C:\\Users\\Tom\\Dropbox\\Haushaltsbuch-Bons".into(),
                "H:\\My Drive".into(),
            ]),
            ..Attrappe::default()
        }
    }

    #[test]
    fn findet_bekannte_ordner_einmal_und_nur_vorhandene() {
        let liste = erkennen(&rechner());
        let kurz: Vec<(&str, &str, bool)> = liste
            .iter()
            .map(|c| (c.kennung.as_str(), c.pfad.as_str(), c.vorhanden))
            .collect();
        assert_eq!(
            kurz,
            vec![
                // „OneDrive“ und „OneDriveConsumer“ zeigen auf denselben Ordner: nur einmal.
                ("onedrive-privat", "C:\\Users\\Tom\\OneDrive", false),
                (
                    "onedrive-arbeit",
                    "C:\\Users\\Tom\\OneDrive - Beispiel GmbH",
                    false
                ),
                // Google Drive im Benutzerordner und iCloud gibt es nicht: fehlen.
                ("dropbox", "C:\\Users\\Tom\\Dropbox", true),
                ("google-drive-laufwerk", "H:\\My Drive", false),
            ]
        );
        assert_eq!(
            liste[0].ziel,
            "C:\\Users\\Tom\\OneDrive\\Haushaltsbuch-Bons"
        );
        assert!(liste[0].hinweis.is_none());
        assert!(
            liste[1]
                .hinweis
                .as_deref()
                .unwrap()
                .starts_with("Dienstlicher Speicher")
        );
        assert!(
            liste[2]
                .schritte
                .iter()
                .any(|s| s.contains("Haushaltsbuch-Bons"))
        );
    }

    #[test]
    fn ohne_variablen_und_ordner_nichts() {
        assert!(erkennen(&Attrappe::default()).is_empty());
        // Variable gesetzt, Ordner fehlt: nichts.
        let u = Attrappe {
            variablen: HashMap::from([("OneDrive", "C:\\weg")]),
            ..Attrappe::default()
        };
        assert!(erkennen(&u).is_empty());
    }

    #[test]
    fn angelegt_wird_nur_der_unterordner_eines_gefundenen_ordners() {
        let u = rechner();
        // Erkennen allein legt nichts an.
        erkennen(&u);
        assert!(u.angelegt.borrow().is_empty());
        // Unbekannte Kennung oder ein frei übergebener Pfad: nichts.
        assert!(ziel_vorbereiten(&u, "C:\\Windows").is_err());
        assert!(ziel_vorbereiten(&u, "icloud").is_err());
        assert!(u.angelegt.borrow().is_empty());
        let ziel = ziel_vorbereiten(&u, "onedrive-privat").unwrap();
        assert_eq!(ziel.pfad, "C:\\Users\\Tom\\OneDrive\\Haushaltsbuch-Bons");
        assert!(ziel.neu_angelegt);
        assert_eq!(*u.angelegt.borrow(), vec![ziel.pfad.clone()]);
        // Gibt es ihn schon, wird nichts angelegt.
        let ziel = ziel_vorbereiten(&u, "dropbox").unwrap();
        assert!(!ziel.neu_angelegt);
        assert_eq!(u.angelegt.borrow().len(), 1);
        let nochmal = ziel_vorbereiten(&u, "onedrive-privat").unwrap();
        assert!(!nochmal.neu_angelegt);
        assert_eq!(u.angelegt.borrow().len(), 1);
    }

    #[test]
    fn anlegen_gescheitert_ist_ein_verstaendlicher_fehler() {
        let u = Attrappe {
            anlegen_scheitert: true,
            ..rechner()
        };
        let f = ziel_vorbereiten(&u, "onedrive-privat")
            .unwrap_err()
            .to_string();
        assert!(f.contains("ließ sich nicht anlegen"), "{f}");
    }

    #[test]
    fn einrichten_schaltet_das_beobachten_ein() {
        let dir = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&dir.path().join("h.hhb"), "erfunden-1234", "T").unwrap();
        let jetzt = time::macros::datetime!(2026-11-30 09:50:00 UTC);
        let u = rechner();
        let a = ansicht(&h, erkennen(&u)).unwrap();
        assert_eq!(a.eingerichtet, None);
        assert_eq!(a.anderer_ordner, None);
        assert_eq!(a.leer, None);
        assert_eq!(a.ordner.len(), 4);

        // Ein anderer Ordner wird schon beobachtet: Das steht sichtbar da.
        crate::ordner::einstellung_setzen(&h, "ordner.pfad", "D:\\Scans", jetzt).unwrap();
        crate::ordner::einstellung_setzen(&h, "ordner.aktiv", "ja", jetzt).unwrap();
        let a = ansicht(&h, erkennen(&u)).unwrap();
        assert!(a.anderer_ordner.as_deref().unwrap().contains("D:\\Scans"));

        let ziel = ziel_vorbereiten(&u, "onedrive-privat").unwrap();
        let meldung = uebernehmen(&h, &ziel, jetzt).unwrap();
        assert!(
            meldung.starts_with("Ordner „C:\\Users\\Tom\\OneDrive\\Haushaltsbuch-Bons“ angelegt.")
        );
        assert_eq!(einstellungen::lesen(&h, "ordner.aktiv").unwrap(), "ja");
        assert_eq!(einstellungen::lesen(&h, "ordner.pfad").unwrap(), ziel.pfad);
        let a = ansicht(&h, erkennen(&u)).unwrap();
        assert_eq!(a.eingerichtet.as_deref(), Some("onedrive-privat"));
        assert_eq!(a.anderer_ordner, None);
        assert!(a.ordner[0].vorhanden);

        // Ohne Cloud-Ordner: ein Satz, was stattdessen geht.
        let leer = ansicht(&h, erkennen(&Attrappe::default())).unwrap();
        assert!(
            leer.leer
                .as_deref()
                .unwrap()
                .contains("System › Anbindungen › Ordner")
        );
    }

    #[test]
    fn beispiel_hat_feste_werte_und_fasst_nichts_an() {
        let liste = erkennen(&Beispiel);
        let namen: Vec<&str> = liste.iter().map(|c| c.dienst.as_str()).collect();
        assert_eq!(namen, vec!["OneDrive (privat)", "Dropbox", "Google Drive"]);
        assert!(liste.iter().all(|c| !c.vorhanden));
        let ziel = ziel_vorbereiten(&Beispiel, "dropbox").unwrap();
        assert_eq!(ziel.pfad, "C:\\Users\\Lena\\Dropbox\\Haushaltsbuch-Bons");
    }
}
