//! Schritt 7 · Review 3, Befund 1: Im Programmfenster (`protokoll::nur_ohne_sperre_fragen`) fragt
//! ein Befehl ohne Vorabruf die KI gar nicht – er wartet nie mit dem Haushalt in der Hand. Eigene
//! Testdatei, weil der Schalter für den ganzen Prozess gilt. Erfundene Daten (Beispielhaushalt).

use kern::beispiel;
use kern::hintergrund::{Direkt, Still};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort, auswerten, protokoll, vorabruf};
use std::cell::Cell;
use std::rc::Rc;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

#[derive(Default)]
struct Attrappe(Cell<usize>);

impl Anbieter for Attrappe {
    fn fragen(&self, _a: &Anfrage) -> Result<Rohantwort, String> {
        self.0.set(self.0.get() + 1);
        Ok(Rohantwort {
            inhalt:
                r#"{"kennzahl": "Ausgaben", "gruppe": "Kategorie", "zeitraum": "dieser_monat"}"#
                    .into(),
            token_ein: Some(800),
            token_aus: Some(60),
        })
    }
}

#[test]
fn im_programmfenster_fragt_nur_der_vorabruf() {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", "ausgedachtes-kennwort-fuer-tests"),
    ] {
        ki::einstellung_setzen(&h, s, w).unwrap();
    }
    protokoll::nur_ohne_sperre_fragen();
    let a = Rc::new(Attrappe::default());
    // Direkt unter der Sperre: nicht gefragt, die Stichworte helfen weiter.
    let direkt = ki::mit_anbieter(a.clone(), || {
        auswerten::fragen(&h, HEUTE, "Ausgaben nach Kategorie").unwrap()
    });
    assert_eq!((a.0.get(), direkt.quelle.as_str()), (0, "stichworte"));
    // Über den Vorabruf: gefragt (ohne Sperre), die Antwort zählt.
    let ueber = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(&Direkt(&h), &Still, HEUTE, "Frage", |h| {
            auswerten::fragen(h, HEUTE, "Ausgaben nach Kategorie")
        })
        .unwrap()
    });
    assert_eq!((a.0.get(), ueber.quelle.as_str()), (1, "ki"));
}
