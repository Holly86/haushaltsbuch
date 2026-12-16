//! Schritt 7 · A: „Was möchten Sie wissen?“ mit der KI-Attrappe. Kein Test spricht mit einem echten
//! Anbieter. Die KI liefert nur eine Abfrage; das Programm prüft sie und rechnet selbst.
//! Erfundene Daten (Beispielhaushalt), der „Schlüssel“ ist erkennbar ausgedacht.

use kern::auswertung::{Gruppe, Kennzahl};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort, auswerten};
use kern::{Haushalt, beispiel};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);
const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";

struct Attrappe {
    antworten: RefCell<Vec<String>>,
    gefragt: RefCell<Vec<(String, String)>>,
}

impl Attrappe {
    fn mit(antworten: &[&str]) -> Rc<Attrappe> {
        Rc::new(Attrappe {
            antworten: RefCell::new(antworten.iter().rev().map(|a| a.to_string()).collect()),
            gefragt: RefCell::default(),
        })
    }
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        self.gefragt
            .borrow_mut()
            .push((a.system.clone(), a.text.clone()));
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

#[test]
fn ohne_ki_bleibt_die_frage_und_stichworte_wirken() {
    let (_o, h) = beispielhaushalt();
    let a = auswerten::fragen(&h, HEUTE, "Tanken 2026 je Monat").unwrap();
    assert_eq!(a.quelle, "stichworte");
    assert!(a.text.starts_with("Die KI ist aus."));
    let e = a.ergebnis.unwrap();
    assert_eq!(e.abfrage.kategorien, ["mobilitaet.tanken"]);
    assert_eq!(e.abfrage.gruppe, Gruppe::Monat);
    assert!(e.summe.unwrap().betrag.cent < 0);
    assert!(auswerten::fragen(&h, HEUTE, "   ").is_err());
}

#[test]
fn ki_liefert_nur_die_abfrage_mit_namen_statt_kennungen() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let attrappe = Attrappe::mit(&[
        r#"{"kennzahl": "Ausgaben", "gruppe": "je Monat", "zeitraum": "2026", "kategorien": ["Tanken"],
            "person": "[Person 1]", "darstellung": "Linie", "titel": "Tanken je Monat", "summe": 12345}"#,
    ]);
    let a = ki::mit_anbieter(attrappe.clone(), || {
        auswerten::fragen(
            &h,
            HEUTE,
            "Was hat Tom dieses Jahr für Tanken ausgegeben, je Monat?",
        )
        .unwrap()
    });
    assert_eq!(a.quelle, "ki");
    assert_eq!(a.ton, "gut", "{:?}", a.verworfen);
    assert_eq!(a.titel, "Tanken je Monat");
    let e = a.ergebnis.unwrap();
    assert_eq!(e.abfrage.kennzahl, Kennzahl::Ausgaben);
    assert_eq!(e.abfrage.kategorien, ["mobilitaet.tanken"]);
    assert_eq!(e.abfrage.person, "person:1");
    assert_eq!(e.abfrage.zeitraum, "2026");
    // Die Zahl der KI („summe“) zählt nicht – gerechnet hat das Programm.
    assert_ne!(e.summe.unwrap().betrag.cent, 12345);
    // Was gesendet wurde: Vorrat und Frage, geschwärzt; keine Beträge.
    let (anweisung, text) = attrappe.gefragt.borrow()[0].clone();
    assert!(anweisung.contains("du nennst nie Beträge"));
    assert!(text.contains("HEUTE: 2026-11-30"));
    assert!(text.contains("mobilitaet.tanken = Mobilität › Tanken"));
    assert!(text.contains("KONTEN:"));
    assert!(!text.contains("Tom"), "Namen werden geschwärzt: {text}");
    assert!(!text.contains('€'));
}

#[test]
fn unbekanntes_wird_verworfen_und_genannt() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let attrappe = Attrappe::mit(&[
        r#"{"kennzahl": "ausgaben", "gruppe": "kategorie", "zeitraum": "irgendwann",
            "kategorien": ["Raumfahrt", "lebensmittel"], "konto": "k99", "darstellung": "Ring"}"#,
    ]);
    let a = ki::mit_anbieter(attrappe, || {
        auswerten::fragen(&h, HEUTE, "Lebensmittel und Raumfahrt").unwrap()
    });
    assert_eq!(a.quelle, "ki");
    assert_eq!(a.ton, "info");
    assert_eq!(a.verworfen.len(), 3, "{:?}", a.verworfen);
    assert!(a.verworfen.iter().any(|v| v.contains("Raumfahrt")));
    let e = a.ergebnis.unwrap();
    assert_eq!(e.abfrage.kategorien, ["lebensmittel"]);
    assert_eq!(e.abfrage.zeitraum, "dieses_jahr");
    assert_eq!(e.abfrage.konto, None);
}

#[test]
fn unbrauchbare_antwort_faellt_auf_stichworte_zurueck() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let attrappe = Attrappe::mit(&[r#"{"antwort": "Das weiß ich nicht."}"#]);
    let a = ki::mit_anbieter(attrappe, || {
        auswerten::fragen(&h, HEUTE, "Lebensmittel je Monat").unwrap()
    });
    assert_eq!(a.quelle, "stichworte");
    assert_eq!(a.ton, "achtung");
    assert!(a.text.contains("nicht verwertbar"));
    assert_eq!(a.ergebnis.unwrap().abfrage.kategorien, ["lebensmittel"]);
}

#[test]
fn gleiche_frage_wird_nicht_noch_einmal_gesendet() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let attrappe = Attrappe::mit(&[r#"{"kennzahl": "kontostand", "gruppe": "woche"}"#]);
    let erste = ki::mit_anbieter(attrappe.clone(), || {
        auswerten::fragen(&h, HEUTE, "Kontostand im Verlauf").unwrap()
    });
    let zweite = ki::mit_anbieter(attrappe.clone(), || {
        auswerten::fragen(&h, HEUTE, "Kontostand im Verlauf").unwrap()
    });
    assert_eq!(attrappe.gefragt.borrow().len(), 1);
    assert_eq!(erste.ergebnis, zweite.ergebnis);
    assert_eq!(
        zweite.ergebnis.unwrap().abfrage.kennzahl,
        Kennzahl::Kontostand
    );
}

#[test]
fn unordentliche_antwort_eines_lokalen_modells() {
    let (_o, h) = beispielhaushalt();
    let roh = "<think>\nDer Nutzer fragt nach Einnahmen {und} Ausgaben. Ich wähle einnahmen_ausgaben.\n</think>\n\
               Klar, hier die Abfrage:\n```json\n{\n  \"abfrage\": {\"kennzahl\": \"einnahmen_ausgaben\", \"gruppe\": \"monat\",\n  \
               \"zeitraum\": {\"von\": \"01.10.2026\", \"bis\": \"30.11.2026\"}, \"kategorien\": [],}\n}\n```\nIch hoffe, das hilft!";
    let a = auswerten::antwort_verarbeiten(&h, HEUTE, "Einnahmen und Ausgaben seit Oktober", roh)
        .unwrap();
    assert_eq!(a.quelle, "vorschau");
    let e = a.ergebnis.unwrap();
    assert_eq!(e.abfrage.kennzahl, Kennzahl::EinnahmenAusgaben);
    assert_eq!(e.abfrage.zeitraum, "2026-10-01..2026-11-30");
    assert_eq!(e.spalten.len(), 2);
    // Ganz ohne JSON: Stichworte.
    let a = auswerten::antwort_verarbeiten(&h, HEUTE, "Lebensmittel je Woche", "Tut mir leid.")
        .unwrap();
    assert_eq!(a.quelle, "stichworte");
    assert_eq!(a.ergebnis.unwrap().abfrage.gruppe, Gruppe::Woche);
}
