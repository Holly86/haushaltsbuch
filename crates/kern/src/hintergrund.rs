//! Lange Arbeiten (vor allem KI-Aufträge) ohne die Datei die ganze Zeit zu sperren.
//!
//! Das Programmfenster hält den offenen Haushalt hinter einer Sperre. Eine lange Arbeit darf sie
//! nicht für Minuten festhalten, sonst bleiben alle anderen Seiten leer. Darum arbeitet sie in
//! Schritten: kurz mit dem Haushalt (vorbereiten, Ergebnis schreiben), dazwischen ohne ihn (auf
//! die Antwort der KI warten). [`Zugriff`] gibt den Haushalt jeweils nur für einen Schritt her;
//! [`Fortschritt`] meldet, wie weit die Arbeit ist, und sagt, ob der Mensch abgebrochen hat.
//!
//! In Tests und im Werkzeug `hhb` reicht ein einfacher [`Direkt`]-Zugriff und [`Still`].

use crate::{Ergebnis, Haushalt};
use serde::Serialize;

/// Gibt den Haushalt für **einen** kurzen Schritt her (im Programm: Sperre nehmen, Schritt, Sperre
/// lösen). Zwischen zwei Schritten können andere Befehle die Datei lesen und ändern; ein Schritt
/// prüft deshalb selbst, ob seine Annahmen noch stimmen (z. B. „Buchung inzwischen von Hand
/// zugeordnet?“).
pub trait Zugriff {
    fn mit<T>(&self, schritt: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T>;
}

/// Zugriff auf einen Haushalt, der schon offen in der Hand liegt (Tests, Kommandozeile).
pub struct Direkt<'a>(pub &'a Haushalt);

impl Zugriff for Direkt<'_> {
    fn mit<T>(&self, schritt: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
        schritt(self.0)
    }
}

/// Wie weit eine lange Arbeit ist. Alle Texte sind fertige deutsche Sätze für die Oberfläche.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Stand {
    /// Kurzer Titel, z. B. „Kategorien vergeben“.
    pub titel: String,
    /// Was gerade passiert, z. B. „Auftrag 2 von 5: Das Modell antwortet …“.
    pub schritt: String,
    /// Erledigte und alle Teilschritte (für den Balken); `gesamt` 0 = unbekannt.
    pub erledigt: u32,
    pub gesamt: u32,
    /// Wartet die Arbeit gerade auf die KI? (Die Oberfläche zeigt dann die Wartezeit an.)
    pub wartet_auf_ki: bool,
}

/// Meldet den Stand und fragt nach Abbruch. Abbrechen heißt: nach dem laufenden Schritt aufhören;
/// was schon geschrieben ist, bleibt (und lässt sich wie sonst zurücknehmen).
pub trait Fortschritt {
    fn melden(&self, stand: &Stand);
    fn abgebrochen(&self) -> bool {
        false
    }
}

/// Fortschritt, der nichts meldet und nie abbricht.
pub struct Still;

impl Fortschritt for Still {
    fn melden(&self, _stand: &Stand) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Mitschrift(RefCell<Vec<Stand>>);

    impl Fortschritt for Mitschrift {
        fn melden(&self, stand: &Stand) {
            self.0.borrow_mut().push(stand.clone());
        }
    }

    #[test]
    fn direkter_zugriff_gibt_den_haushalt_fuer_einen_schritt() {
        let ordner = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(
            &ordner.path().join("probe.hhb"),
            "eine lange Probe-Passphrase",
            "Probe",
        )
        .unwrap();
        let name = Direkt(&h).mit(|h| h.name()).unwrap();
        assert_eq!(name, "Probe");
        let m = Mitschrift(RefCell::new(Vec::new()));
        m.melden(&Stand {
            titel: "Kategorien vergeben".into(),
            schritt: "Auftrag 1 von 2".into(),
            erledigt: 0,
            gesamt: 2,
            wartet_auf_ki: true,
        });
        assert_eq!(m.0.borrow().len(), 1);
        assert!(!m.abgebrochen());
    }
}
