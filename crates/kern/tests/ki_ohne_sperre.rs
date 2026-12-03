//! Schritt 7 · Review 3, Befund 1: Kein Befehl wartet mehr mit dem Haushalt in der Hand auf die KI.
//! Der Vorabruf (`ki::vorabruf`) hält den Haushalt nur zum Vorbereiten und Übernehmen; während das
//! Modell antwortet, können andere Befehle lesen und schreiben. Antworten kommen von einer
//! Attrappe, alle Daten sind erfunden (Beispielhaushalt), der „Schlüssel“ ist erkennbar ausgedacht.

use kern::hintergrund::{Direkt, Fortschritt, Stand, Zugriff};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort, auswerten, vorabruf};
use kern::{Ergebnis, Fehler, Haushalt, beispiel, einstellungen};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Mutex;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);
const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";
const ANTWORT: &str = r#"<think>Kurz überlegen …</think> Gern: {"kennzahl": "Ausgaben", "gruppe": "Kategorie", "zeitraum": "dieser_monat", "titel": "Ausgaben im November"}"#;

/// Der Haushalt hinter einer Sperre – wie im Programmfenster.
struct Gesperrt(Rc<Mutex<Haushalt>>);

impl Zugriff for Gesperrt {
    fn mit<T>(&self, schritt: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
        let h = self.0.lock().unwrap();
        schritt(&h)
    }
}

/// Antwortet der Reihe nach. Ist `haushalt` gesetzt, greift sie **während des Wartens** selbst auf
/// den Haushalt zu – wie ein anderer Befehl, der eine Seite lädt und etwas speichert.
#[derive(Default)]
struct Attrappe {
    antworten: RefCell<Vec<String>>,
    aufrufe: Cell<usize>,
    haushalt: Option<Rc<Mutex<Haushalt>>>,
    zugriff_beim_warten: Cell<bool>,
}

impl Attrappe {
    fn mit(antworten: &[&str], haushalt: Option<Rc<Mutex<Haushalt>>>) -> Rc<Attrappe> {
        Rc::new(Attrappe {
            antworten: RefCell::new(antworten.iter().rev().map(|a| a.to_string()).collect()),
            haushalt,
            ..Default::default()
        })
    }
}

impl Anbieter for Attrappe {
    fn fragen(&self, _a: &Anfrage) -> Result<Rohantwort, String> {
        self.aufrufe.set(self.aufrufe.get() + 1);
        if let Some(haushalt) = &self.haushalt {
            let h = haushalt
                .try_lock()
                .expect("Beim Warten auf die KI darf der Haushalt nicht gesperrt sein.");
            // Ein anderer Befehl liest und schreibt in der Zwischenzeit.
            assert_eq!(h.name().unwrap(), "Beispielhaushalt");
            ki::einstellung_setzen(&h, "ki.zeitlimit_sekunden", "900").unwrap();
            self.zugriff_beim_warten.set(true);
        }
        let inhalt = self
            .antworten
            .borrow_mut()
            .pop()
            .expect("Die Attrappe wurde öfter gefragt als vorgesehen.");
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(800),
            token_aus: Some(60),
        })
    }
}

#[derive(Default)]
struct Mitschrift {
    staende: RefCell<Vec<Stand>>,
    abbrechen: bool,
}

impl Fortschritt for Mitschrift {
    fn melden(&self, stand: &Stand) {
        self.staende.borrow_mut().push(stand.clone());
    }
    fn abgebrochen(&self) -> bool {
        self.abbrechen
    }
}

fn beispielhaushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    (ordner, h)
}

fn ki_einschalten(h: &Haushalt) {
    for (schluessel, wert) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", AUSGEDACHT),
    ] {
        ki::einstellung_setzen(h, schluessel, wert).unwrap();
    }
}

fn auftraege(h: &Haushalt) -> Vec<(String, String)> {
    ki::ansicht(h, HEUTE)
        .unwrap()
        .protokoll
        .into_iter()
        .map(|z| (z.aktion, z.status))
        .collect()
}

#[test]
fn waehrend_die_ki_antwortet_ist_der_haushalt_frei() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let vorher = auftraege(&h);
    let geteilt = Rc::new(Mutex::new(h));
    let a = Attrappe::mit(&[ANTWORT], Some(geteilt.clone()));
    let f = Mitschrift::default();
    let durchgaenge = Cell::new(0);
    let antwort = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(
            &Gesperrt(geteilt.clone()),
            &f,
            HEUTE,
            "Frage an die Auswertungen",
            |h| {
                durchgaenge.set(durchgaenge.get() + 1);
                auswerten::fragen(h, HEUTE, "Wofür ging im November das Geld weg?")
            },
        )
        .unwrap()
    });
    assert!(a.zugriff_beim_warten.get());
    assert_eq!(a.aufrufe.get(), 1);
    // Zwei Durchgänge: vormerken (zurückgenommen), dann mit der Antwort.
    assert_eq!(durchgaenge.get(), 2);
    assert_eq!(antwort.quelle, "ki", "{}", antwort.text);
    assert_eq!(antwort.titel, "Ausgaben im November");
    let h = geteilt.lock().unwrap();
    // Was der andere Befehl beim Warten gespeichert hat, bleibt.
    assert_eq!(
        einstellungen::lesen(&h, "ki.zeitlimit_sekunden").unwrap(),
        "900"
    );
    // Genau ein Auftrag im Protokoll (der vorgemerkte Durchgang hinterlässt nichts).
    let nachher = auftraege(&h);
    assert_eq!(nachher.len(), vorher.len() + 1);
    assert_eq!(
        nachher[0],
        ("auswertung".into(), "Erledigt".into()),
        "{nachher:?}"
    );
    // Die Statusanzeige wusste, dass auf die KI gewartet wird.
    let staende = f.staende.borrow();
    assert!(staende.iter().any(|s| s.wartet_auf_ki
        && s.titel == "Frage an die Auswertungen"
        && s.schritt == "Eine Frage an die KI"));
}

#[test]
fn ohne_ki_ein_durchgang_und_nichts_gesendet() {
    let (_o, h) = beispielhaushalt();
    let a = Attrappe::mit(&[], None);
    let durchgaenge = Cell::new(0);
    let antwort = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(&Direkt(&h), &Mitschrift::default(), HEUTE, "Frage", |h| {
            durchgaenge.set(durchgaenge.get() + 1);
            auswerten::fragen(h, HEUTE, "Tanken 2026 je Monat")
        })
        .unwrap()
    });
    assert_eq!((durchgaenge.get(), a.aufrufe.get()), (1, 0));
    assert_eq!(antwort.quelle, "stichworte");
}

#[test]
fn abbrechen_vor_dem_senden_macht_ohne_ki_weiter() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let vorher = auftraege(&h);
    let a = Attrappe::mit(&[ANTWORT], None);
    let f = Mitschrift {
        abbrechen: true,
        ..Default::default()
    };
    let antwort = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(&Direkt(&h), &f, HEUTE, "Frage", |h| {
            auswerten::fragen(h, HEUTE, "Lebensmittel je Monat")
        })
        .unwrap()
    });
    assert_eq!(a.aufrufe.get(), 0);
    assert_eq!(antwort.quelle, "stichworte");
    assert_eq!(auftraege(&h), vorher);
}

#[test]
fn ein_fehler_nimmt_den_durchgang_zurueck() {
    let (_o, h) = beispielhaushalt();
    let r: Ergebnis<()> =
        vorabruf::ausfuehren(&Direkt(&h), &Mitschrift::default(), HEUTE, "Probe", |h| {
            ki::einstellung_setzen(h, "ki.zeitlimit_sekunden", "777")?;
            Err(Fehler::Ungueltig("Probe-Fehler".into()))
        });
    assert!(r.is_err());
    assert_ne!(
        einstellungen::lesen(&h, "ki.zeitlimit_sekunden").unwrap(),
        "777"
    );
}

#[test]
fn verbindungstest_wartet_ohne_sperre() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let geteilt = Rc::new(Mutex::new(h));
    let a = Attrappe::mit(&[r#"{"bereit": true}"#], Some(geteilt.clone()));
    let t = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(
            &Gesperrt(geteilt.clone()),
            &Mitschrift::default(),
            HEUTE,
            "Verbindung testen",
            |h| ki::verbindung_testen(h, HEUTE),
        )
        .unwrap()
    });
    assert!(t.in_ordnung, "{}", t.text);
    assert_eq!(a.aufrufe.get(), 1);
    assert!(a.zugriff_beim_warten.get());
}
