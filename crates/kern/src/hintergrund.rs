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
    /// Was gerade passiert, z. B. „Auftrag 2 von 5 · 3 Gegenparteien“ (die Wartezeit steht in der Anzeige).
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

// ── Schritt 7 · K: Anzeige für die Oberfläche ──────────────────────────────

/// Was die Statusanzeige zeigt: der Stand mit fertigen Texten für Wartezeit und Balken.
/// Das Programmfenster schickt sie bei jedem neuen Stand und jede Sekunde, solange auf die KI
/// gewartet wird (dann läuft die Wartezeit sichtbar hoch).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Anzeige {
    pub titel: String,
    pub schritt: String,
    /// „Das Modell antwortet seit 34 s“ – leer, wenn gerade nicht gewartet wird.
    pub wartezeit: String,
    /// Breite des Balkens in Prozent (0–100); `None` = unbekannt (Balken läuft hin und her).
    pub prozent: Option<u8>,
    /// „2 von 9“ – leer, wenn unbekannt.
    pub zaehler: String,
    pub wartet_auf_ki: bool,
    /// Der Mensch hat „Abbrechen“ gedrückt; die Arbeit hört nach dem laufenden Schritt auf.
    pub abbrechen_angefragt: bool,
}

/// Wartezeit als Text: „seit 8 s“, „seit 1 min 05 s“.
pub fn wartezeit_text(sekunden: u64) -> String {
    if sekunden < 60 {
        format!("seit {sekunden} s")
    } else {
        format!("seit {} min {:02} s", sekunden / 60, sekunden % 60)
    }
}

impl Anzeige {
    /// Anzeige zu einem Stand. `wartet_seit`: Sekunden, seit auf die KI gewartet wird.
    pub fn aus(stand: &Stand, wartet_seit: Option<u64>, abbrechen_angefragt: bool) -> Anzeige {
        let bekannt = stand.gesamt > 0;
        Anzeige {
            titel: stand.titel.clone(),
            schritt: if abbrechen_angefragt {
                "Wird nach dem laufenden Schritt beendet …".into()
            } else {
                stand.schritt.clone()
            },
            wartezeit: match (stand.wartet_auf_ki, wartet_seit) {
                (true, Some(s)) => format!("Das Modell antwortet {}", wartezeit_text(s)),
                _ => String::new(),
            },
            prozent: bekannt.then(|| {
                (u64::from(stand.erledigt.min(stand.gesamt)) * 100 / u64::from(stand.gesamt)) as u8
            }),
            zaehler: if bekannt {
                format!("{} von {}", stand.erledigt.min(stand.gesamt), stand.gesamt)
            } else {
                String::new()
            },
            wartet_auf_ki: stand.wartet_auf_ki,
            abbrechen_angefragt,
        }
    }
}

/// Wie eine Arbeit endete – für die Meldung am Ende.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Ende {
    pub titel: String,
    /// Fertiger Satz mit dem Ergebnis (auch, warum etwas offen bleibt).
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: String,
    /// Offene Rückfragen der KI (dann öffnet die Oberfläche den Dialog).
    pub rueckfragen: usize,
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

    #[test]
    fn anzeige_mit_wartezeit_und_balken() {
        assert_eq!(wartezeit_text(8), "seit 8 s");
        assert_eq!(wartezeit_text(65), "seit 1 min 05 s");
        assert_eq!(wartezeit_text(600), "seit 10 min 00 s");
        let stand = Stand {
            titel: "Kategorien vergeben".into(),
            schritt: "Auftrag 2 von 9".into(),
            erledigt: 1,
            gesamt: 9,
            wartet_auf_ki: true,
        };
        let a = Anzeige::aus(&stand, Some(34), false);
        assert_eq!(a.wartezeit, "Das Modell antwortet seit 34 s");
        assert_eq!((a.prozent, a.zaehler.as_str()), (Some(11), "1 von 9"));
        let ohne = Anzeige::aus(
            &Stand {
                gesamt: 0,
                wartet_auf_ki: false,
                ..stand.clone()
            },
            Some(3),
            true,
        );
        assert_eq!((ohne.prozent, ohne.wartezeit.as_str()), (None, ""));
        assert!(ohne.schritt.contains("beendet"));
    }
}
