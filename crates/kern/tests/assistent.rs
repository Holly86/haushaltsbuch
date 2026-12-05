//! Schritt 8 · A: Assistent „Suchen oder fragen …“ mit der KI-Attrappe. Kein Test spricht mit einem
//! echten Anbieter. Die KI wählt nur eine Aktion aus festem Vorrat; Beträge und Tage stammen aus der
//! Frage, gerechnet und gezählt wird im Programm, und **nichts wird geändert**.
//! Erfundene Daten (Beispielhaushalt), der „Schlüssel“ ist erkennbar ausgedacht.

use kern::hintergrund::{Direkt, Still};
use kern::ki::assistent::{self, Aktion, AssistentAntwort};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort, vorabruf};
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
            token_ein: Some(900),
            token_aus: Some(80),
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

/// Fragt mit der Attrappe über den Vorabruf (wie im Programm: ohne Sperre während der KI).
fn mit_ki(h: &Haushalt, frage: &str, antworten: &[&str]) -> (AssistentAntwort, Rc<Attrappe>) {
    let a = Attrappe::mit(antworten);
    let antwort = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(&Direkt(h), &Still, HEUTE, "Frage an den Assistenten", |h| {
            assistent::fragen(h, HEUTE, frage)
        })
        .unwrap()
    });
    (antwort, a)
}

/// Fingerabdruck der Daten, die der Assistent nie ändern darf.
fn sql(h: &Haushalt) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(h.speicherort()).unwrap();
    conn.pragma_update(None, "key", beispiel::PASSPHRASE)
        .unwrap();
    conn
}

fn stand(h: &Haushalt) -> (i64, i64, i64, i64, i64, String) {
    let c = sql(h);
    let zahl = |q: &str| -> i64 { c.query_row(q, [], |r| r.get(0)).unwrap() };
    let kategorien: String = c
        .query_row(
            "SELECT group_concat(COALESCE(kategorie_id, '-') || COALESCE(kategorie_herkunft, ''), ',') FROM umsatz",
            [],
            |r| r.get(0),
        )
        .unwrap();
    (
        zahl("SELECT count(*) FROM vertrag"),
        zahl("SELECT count(*) FROM planposten"),
        zahl("SELECT count(*) FROM regel"),
        zahl("SELECT count(*) FROM kauf"),
        zahl("SELECT count(*) FROM umsatz"),
        kategorien,
    )
}

// ── Ohne KI: Stichworte ─────────────────────────────────────────────────────

#[test]
fn ohne_ki_tanken_wird_eine_auswertung() {
    let (_o, h) = beispielhaushalt();
    for frage in ["Tanken", "Zeig mir die Tankkosten"] {
        let a = assistent::fragen(&h, HEUTE, frage).unwrap();
        assert_eq!(a.quelle, "stichworte", "{frage}");
        let Aktion::Auswertung { ergebnis } = &a.aktion else {
            panic!("{frage}: {:?}", a.aktion)
        };
        assert_eq!(ergebnis.abfrage.kategorien, ["mobilitaet.tanken"]);
        assert!(ergebnis.summe.as_ref().unwrap().betrag.cent < 0);
        assert!(a.knopf.is_none());
    }
}

#[test]
fn ohne_ki_faelligkeit_der_kfz_versicherung_mit_kuendigung_heute() {
    let (_o, h) = beispielhaushalt();
    for frage in ["Wann ist die Kfz-Versicherung fällig?", "Kfz-Versicherung"] {
        let a = assistent::fragen(&h, HEUTE, frage).unwrap();
        assert_eq!(a.titel, "Kfz-Versicherung", "{frage}");
        let Aktion::Antwort { saetze, sprung, .. } = &a.aktion else {
            panic!("{frage}: {:?}", a.aktion)
        };
        let alles = saetze.join(" ");
        assert!(
            alles.contains("15.12.2026 · 412,80 € (einmal im Jahr)"),
            "{alles}"
        );
        // Stichtag inklusive: Kündigen geht heute noch.
        assert!(
            alles.contains("Kündigen bis 30.11.2026 (heute) zum 31.12.2026"),
            "{alles}"
        );
        let sprung = sprung.as_ref().unwrap();
        assert_eq!(sprung.seite, "vertraege");
        assert!(sprung.id.is_some());
    }
}

#[test]
fn ohne_ki_vertrag_vorbereiten_nur_mit_eigenen_zahlen() {
    let (_o, h) = beispielhaushalt();
    let vorher = stand(&h);
    let a = assistent::fragen(
        &h,
        HEUTE,
        "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat ab 1.1.2027",
    )
    .unwrap();
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.name, "Handyrechnung");
    assert_eq!(eingabe.rate, "19,99");
    assert_eq!(eingabe.erste_faelligkeit, "01.01.2027");
    assert_eq!(eingabe.id, None);
    assert_eq!(a.knopf.as_deref(), Some("Vertrag anlegen …"));
    assert!(
        a.verstanden
            .iter()
            .any(|v| v == "Betrag: 19,99 € – aus Ihrer Frage")
    );
    assert_eq!(stand(&h), vorher, "Vorbereiten ändert nichts");
}

#[test]
fn ohne_ki_regel_zaehlt_treffer_und_aendert_nichts() {
    let (_o, h) = beispielhaushalt();
    let vorher = stand(&h);
    let a = assistent::fragen(
        &h,
        HEUTE,
        "Ordne alle Wochenmarkt-Buchungen Lebensmittel zu",
    )
    .unwrap();
    let Aktion::Regel { regel } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(regel.muster, "Wochenmarkt");
    assert_eq!(regel.art, "gegenpartei");
    assert_eq!(regel.kategorie, "Lebensmittel");
    assert!(
        regel.treffer_text.contains("passenden Buchungen"),
        "{}",
        regel.treffer_text
    );
    assert_eq!(stand(&h), vorher);
}

#[test]
fn ohne_ki_kontostand_gleiche_kennzahl_wie_konten() {
    let (_o, h) = beispielhaushalt();
    let konten = kern::ansicht::konten(&h, HEUTE).unwrap();
    let tagesgeld = konten
        .konten
        .iter()
        .find(|k| k.name == "Tagesgeld")
        .unwrap();
    let a = assistent::fragen(&h, HEUTE, "Wie viel ist auf dem Tagesgeld?").unwrap();
    let Aktion::Antwort { kennzahlen, .. } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(kennzahlen[0].schluessel, tagesgeld.stand_schluessel);
    assert_eq!(kennzahlen[0].betrag, tagesgeld.stand);
    // Ohne Konto: die Summe aller Konten, gleicher Name wie auf dem Start.
    let a = assistent::fragen(&h, HEUTE, "Kontostand").unwrap();
    let Aktion::Antwort {
        kennzahlen, saetze, ..
    } = &a.aktion
    else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(kennzahlen[0].schluessel, konten.summe.schluessel);
    assert!(
        saetze
            .iter()
            .any(|s| s.contains("Vorläufig: Girokonto Lena")),
        "{saetze:?}"
    );
}

#[test]
fn ohne_ki_buchungen_bei_rewe_im_november() {
    let (_o, h) = beispielhaushalt();
    let a = assistent::fragen(&h, HEUTE, "Zeig alle Buchungen bei REWE im November").unwrap();
    let Aktion::Buchungen { liste } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert!(!liste.zeilen.is_empty());
    assert!(liste.zeilen.iter().all(|z| z.name.contains("REWE")));
    assert!(liste.zeilen.iter().all(|z| z.datum.ends_with(".11.2026")));
}

#[test]
fn zahlungen_und_kuendigungen_fuehrt_das_programm_nie_aus() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let vorher = stand(&h);
    for frage in [
        "Kündige die Kfz-Versicherung",
        "Überweise 50 € an Lena",
        "Lösche alle Buchungen vom Oktober",
    ] {
        // Die Attrappe hat keine Antwort: Wer hier die KI fragt, lässt den Test scheitern.
        let (a, attrappe) = mit_ki(&h, frage, &[]);
        assert!(attrappe.gefragt.borrow().is_empty(), "{frage}");
        assert!(matches!(a.aktion, Aktion::Ablehnen { .. }), "{frage}");
        assert_eq!(a.ton, "achtung");
        assert!(a.knopf.is_none());
    }
    let (a, _) = mit_ki(&h, "Kündige die Kfz-Versicherung", &[]);
    let Aktion::Ablehnen { sprung: Some(s) } = &a.aktion else {
        panic!()
    };
    assert_eq!(s.text, "Vertrag „Kfz-Versicherung“ ansehen →");
    assert_eq!(stand(&h), vorher);
}

// ── Mit KI (Attrappe), auch mit unordentlichen Antworten ────────────────────

#[test]
fn ki_unordentliche_antwort_vertrag_mit_gewaehltem_betrag() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let roh = "<think>Der Nutzer will einen Handyvertrag {mit Rate}. b1 ist die Rate.</think>\n\
               Gern, hier ist die Aktion:\n```json\n{\"aktion\": \"Vertrag vorbereiten\", \"name\": \"Handy\", \
               \"art\": \"Abo\", \"betrag\": \"b1\", \"rhythmus\": \"jeden Monat\", \"erste_zahlung\": \"d1\", \
               \"anbieter\": \"Funkhaus AG\", \"konto\": \"k2\",}\n```\nViel Erfolg!";
    let (a, attrappe) = mit_ki(
        &h,
        "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat ab 1.1.2027",
        &[roh],
    );
    assert_eq!(a.quelle, "ki");
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.name, "Handy");
    assert_eq!(eingabe.rate, "19,99");
    assert_eq!(eingabe.erste_faelligkeit, "01.01.2027");
    // Das Konto „k2“ nennt die Frage nicht: vorbelegt ist das Standardkonto, zum Prüfen gekennzeichnet.
    assert_ne!(eingabe.konto_id, 2);
    assert!(
        a.verstanden
            .iter()
            .any(|v| v.ends_with("vorbelegt, bitte prüfen"))
    );
    // Den Anbieter hat die KI erfunden – er steht nicht in der Frage.
    assert_eq!(eingabe.anbieter, "");
    assert!(a.verworfen.iter().any(|v| v.contains("Funkhaus AG")));
    assert_eq!(a.ton, "info");
    // Gesendet: Frage, Vorrat und die Beträge der Frage – keine Beträge des Haushalts, Namen geschwärzt.
    let (anweisung, text) = attrappe.gefragt.borrow()[0].clone();
    assert!(anweisung.contains("nennst nie eigene Beträge"));
    assert!(text.contains("BETRAEGE: b1 = 19,99 €"));
    assert!(text.contains("TAGE: d1 = 01.01.2027"));
    assert!(text.contains("plan.ruecklagen = Plan › Rücklagen"));
    assert!(text.contains("VERTRAEGE:"));
    assert!(!text.contains("8.111,20"), "kein Kontostand");
    assert!(!text.contains("412,80"), "keine Vertragsbeträge");
}

#[test]
fn ki_betrag_der_nicht_in_der_frage_steht_wird_verworfen() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let (a, _) = mit_ki(
        &h,
        "Neuer Vertrag Fitnessstudio für 29,90 € monatlich",
        &[r#"{"aktion": "vertrag", "name": "Fitnessstudio", "betrag": "35,00", "art": "abo"}"#],
    );
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    // Die KI nannte 35 €; übernommen wird nur der eine Betrag der Frage.
    assert_eq!(eingabe.rate, "29,90");
    assert!(a.verworfen.iter().any(|v| v.contains("35,00 €")));
}

#[test]
fn ki_unbekannte_aktion_faellt_auf_stichworte_zurueck() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let (a, _) = mit_ki(
        &h,
        "Wann ist die Kfz-Versicherung fällig?",
        &[r#"Ich würde {"aktion": "zahlung_ausfuehren", "betrag": 412.8} vorschlagen."#],
    );
    assert_eq!(a.quelle, "stichworte");
    assert!(a.text.contains("nicht verwertbar"));
    assert!(a.verworfen.iter().any(|v| v.contains("zahlung_ausfuehren")));
    assert!(matches!(a.aktion, Aktion::Antwort { .. }));
}

#[test]
fn ki_nur_text_ohne_json_faellt_auf_stichworte_zurueck() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let (a, _) = mit_ki(
        &h,
        "Zeig mir die Tankkosten",
        &["<think>hmm</think>Das kann ich leider nicht sagen."],
    );
    assert_eq!(a.quelle, "stichworte");
    assert!(matches!(a.aktion, Aktion::Auswertung { .. }));
}

#[test]
fn ki_regel_mit_name_statt_kennung_und_ausgedachtem_muster() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let vorher = stand(&h);
    let (a, _) = mit_ki(
        &h,
        "Ordne alle Buchungen vom Wochenmarkt Lebensmittel zu",
        &[r#"{"aktion": {"art": "regel", "muster": "Wochenmarkt", "kategorie": "Lebensmittel"}}"#],
    );
    let Aktion::Regel { regel } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(regel.muster, "Wochenmarkt");
    assert!(regel.kategorie_id.is_some());
    assert_eq!(stand(&h), vorher);

    // Ein Muster, das nicht in der Bitte steht, wird verworfen.
    let (a, _) = mit_ki(
        &h,
        "Ordne alle Bäcker-Buchungen Lebensmittel zu",
        &[r#"{"aktion": "regel", "muster": "Backhaus Müller", "kategorie": "lebensmittel"}"#],
    );
    let Aktion::Regel { regel } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(regel.muster, "");
    assert!(a.verworfen.iter().any(|v| v.contains("Backhaus Müller")));
}

#[test]
fn ki_seite_planposten_ziel_und_kauf() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let (a, _) = mit_ki(
        &h,
        "Wo stelle ich die Sicherung ein?",
        &[r#"{"aktion": "seite", "ziel": "system.sicherung"}"#],
    );
    let Aktion::Seite { sprung } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(
        (sprung.seite.as_str(), sprung.reiter.as_deref()),
        ("einstellungen", Some("daten-und-sicherung"))
    );

    // Unbekannter Ort: Stichworte (hier: Ort „Daten und Sicherung“ über das Wort „Sicherung“).
    let (a, _) = mit_ki(
        &h,
        "Wo ist die Sicherung?",
        &[r#"{"aktion": "seite", "ziel": "mondbasis"}"#],
    );
    assert!(a.verworfen.iter().any(|v| v.contains("mondbasis")));

    let (a, _) = mit_ki(
        &h,
        "Plane jeden Monat am 15. 50 € Taschengeld ein",
        &[
            r#"{"aktion": "planposten", "name": "Taschengeld", "richtung": "ausgabe", "betrag": "b1", "tag": 15}"#,
        ],
    );
    let Aktion::Planposten { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(
        (eingabe.betrag.as_str(), eingabe.faelligkeitstag),
        ("50,00", 15)
    );
    assert_eq!(
        eingabe.ab, "01.12.2026",
        "ohne Tag ab dem nächsten Monatsersten"
    );

    let (a, _) = mit_ki(
        &h,
        "Ich möchte bis 30.06.2027 für den Urlaub 1.500 € sparen",
        &[r#"{"aktion": "ziel", "name": "Urlaub", "betrag": "b1", "bis": "d1"}"#],
    );
    let Aktion::Ziel { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(
        (
            eingabe.ziel.as_str(),
            eingabe.faellig.as_str(),
            eingabe.art.as_str()
        ),
        ("1.500,00", "30.06.2027", "urlaub")
    );

    let (a, _) = mit_ki(
        &h,
        "Erfasse den Kauf eines Fernsehers bei Elektro Beispiel für 899 € mit 2 Jahre Garantie",
        &[
            r#"{"aktion": "kauf", "name": "Fernseher", "haendler": "Elektro Beispiel", "preis": "b1"}"#,
        ],
    );
    let Aktion::Kauf { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(
        (
            eingabe.name.as_str(),
            eingabe.haendler.as_str(),
            eingabe.preis.as_str(),
            eingabe.garantie_monate.as_str(),
            eingabe.kaufdatum.as_str()
        ),
        ("Fernseher", "Elektro Beispiel", "899,00", "24", "")
    );
}

#[test]
fn ki_auswertung_rechnet_das_programm() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let (a, _) = mit_ki(
        &h,
        "Was haben wir dieses Jahr für Tanken ausgegeben, je Monat?",
        &[
            r#"{"aktion": "auswertung", "kennzahl": "ausgaben", "gruppe": "monat", "kategorien": ["Tanken"], "summe": 12345}"#,
        ],
    );
    let Aktion::Auswertung { ergebnis } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(ergebnis.abfrage.kategorien, ["mobilitaet.tanken"]);
    assert_ne!(ergebnis.summe.as_ref().unwrap().betrag.cent, 12345);
}

#[test]
fn gleiche_frage_wird_nicht_noch_einmal_gesendet_und_ohne_ki_nur_ein_durchgang() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let antwort = r#"{"aktion": "faelligkeit", "vertrag": "Kfz-Versicherung"}"#;
    let (_, erste) = mit_ki(&h, "Wann ist die Kfz-Versicherung fällig?", &[antwort]);
    let (a, zweite) = mit_ki(&h, "Wann ist die Kfz-Versicherung fällig?", &[]);
    assert_eq!(erste.gefragt.borrow().len(), 1);
    assert!(zweite.gefragt.borrow().is_empty());
    assert_eq!(a.quelle, "ki");
    let auftraege: i64 = sql(&h)
        .query_row(
            "SELECT count(*) FROM ki_auftrag WHERE aktion = 'assistent'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(auftraege, 1);
}

#[test]
fn leere_und_zu_lange_fragen() {
    let (_o, h) = beispielhaushalt();
    assert!(assistent::fragen(&h, HEUTE, "   ").is_err());
    assert!(assistent::fragen(&h, HEUTE, &"x".repeat(301)).is_err());
    let s = assistent::stand(&h).unwrap();
    assert!(!s.ki_bereit);
    assert!(s.hinweis.contains("Nichts wird ohne Ihren Klick geändert"));
    assert!(s.signalwoerter.iter().any(|w| w == "wann"));
}

// ── Review 4: Nebenläufigkeit, Prüfung, Vorbelegung, Sprache ────────────────

/// Fragt mit der Attrappe über den Vorabruf, mit einer Marke wie im Programm (`assistent_fragen`).
fn mit_marke(
    h: &Haushalt,
    frage: &str,
    antworten: &[&str],
    marke: &kern::hintergrund::Marke,
) -> (AssistentAntwort, Rc<Attrappe>) {
    let a = Attrappe::mit(antworten);
    let f = kern::hintergrund::MitMarke {
        innen: &Still,
        marke,
    };
    let antwort = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(&Direkt(h), &f, HEUTE, "Frage an den Assistenten", |h| {
            assistent::fragen(h, HEUTE, frage)
        })
        .unwrap()
    });
    (antwort, a)
}

#[test]
fn neue_frage_bricht_die_alte_im_kern_ab_und_abbrechen_trifft_die_laufende() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let fragen = kern::hintergrund::Ersetzbar::default();
    let erste = fragen.beginnen(1);
    // Noch bevor die erste Frage an die KI geht, stellt der Mensch eine neue.
    let zweite = fragen.beginnen(2);
    let (a, attrappe) = mit_marke(&h, "Zeig mir die Tankkosten", &[], &erste);
    assert!(
        attrappe.gefragt.borrow().is_empty(),
        "die ersetzte Frage kostet nichts mehr"
    );
    assert!(a.text.starts_with("Abgebrochen"), "{}", a.text);
    fragen.beenden(&erste);
    // „Abbrechen“ mit der Kennung der ersten trifft die zweite nicht; sie fragt die KI.
    assert!(!fragen.abbrechen(1));
    let (b, attrappe) = mit_marke(
        &h,
        "Wann ist die Kfz-Versicherung fällig?",
        &[r#"{"aktion": "faelligkeit", "vertrag": "Kfz-Versicherung"}"#],
        &zweite,
    );
    assert_eq!(attrappe.gefragt.borrow().len(), 1);
    assert_eq!(b.quelle, "ki");
    // „Abbrechen“ für die laufende (dritte) Frage wirkt, bevor sie gesendet wird.
    fragen.beenden(&zweite);
    let dritte = fragen.beginnen(3);
    assert!(fragen.abbrechen(3));
    let (c, attrappe) = mit_marke(&h, "Zeig alle Buchungen bei REWE im November", &[], &dritte);
    assert!(attrappe.gefragt.borrow().is_empty());
    assert!(c.text.starts_with("Abgebrochen"), "{}", c.text);
    assert_eq!(c.quelle, "stichworte");
}

#[test]
fn kurze_anbieter_nur_als_ganzes_wort_und_kein_teilwort() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    let antwort = r#"{"aktion": "vertrag", "name": "Handy", "anbieter": "O2", "betrag": "b1"}"#;
    // „O2“ steht nicht in der Frage – früher ging ein Name aus lauter kurzen Wörtern immer durch.
    let (a, _) = mit_ki(
        &h,
        "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat",
        &[antwort],
    );
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.anbieter, "");
    assert!(a.verworfen.iter().any(|v| v.contains("„O2“")));
    // Den Namen „Handy“ nennt die Frage so nicht: Er bleibt, ist aber als Vorschlag gekennzeichnet.
    assert_eq!(eingabe.name, "Handy");
    assert!(
        a.verstanden
            .iter()
            .any(|v| v == "Name: Handy – vorgeschlagen, bitte prüfen"),
        "{:?}",
        a.verstanden
    );
    // Steht er in der Frage, gilt er.
    let (a, _) = mit_ki(
        &h,
        "Lege einen Vertrag bei O2 an, 19,99 € im Monat",
        &[antwort],
    );
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.anbieter, "O2");
    // „Hand“ ist kein Wort der Frage, nur ein Teil von „Handyrechnung“.
    let (a, _) = mit_ki(
        &h,
        "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat",
        &[r#"{"aktion": "vertrag", "anbieter": "Hand", "betrag": "b1"}"#],
    );
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.anbieter, "");
}

#[test]
fn konto_das_die_frage_nicht_nennt_ist_das_standardkonto_wie_ohne_ki() {
    let (_o, h) = beispielhaushalt();
    let frage = "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat";
    let ohne = assistent::fragen(&h, HEUTE, frage).unwrap();
    let Aktion::Vertrag { eingabe: ohne_ki } = &ohne.aktion else {
        panic!("{:?}", ohne.aktion)
    };
    ki_einschalten(&h);
    let (a, _) = mit_ki(
        &h,
        frage,
        &[r#"{"aktion": "vertrag", "name": "Handyrechnung", "betrag": "b1", "konto": "k2"}"#],
    );
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.konto_id, ohne_ki.konto_id, "gleiche Vorbelegung");
    assert!(
        a.verstanden
            .iter()
            .any(|v| v.starts_with("Konto:") && v.contains("bitte prüfen")),
        "{:?}",
        a.verstanden
    );
    // Nennt die Frage das Konto, gilt die Wahl der KI.
    let (a, _) = mit_ki(
        &h,
        "Lege einen Vertrag für die Handyrechnung vom Girokonto Tom an, 19,99 € im Monat",
        &[
            r#"{"aktion": "vertrag", "name": "Handyrechnung", "betrag": "b1", "konto": "Girokonto Tom"}"#,
        ],
    );
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_ne!(eingabe.konto_id, ohne_ki.konto_id);
    assert!(a.verstanden.iter().any(|v| v == "Konto: Girokonto Tom"));
}

#[test]
fn ohne_genannten_tag_bleibt_die_erste_zahlung_leer() {
    let (_o, h) = beispielhaushalt();
    let a = assistent::fragen(
        &h,
        HEUTE,
        "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat",
    )
    .unwrap();
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.erste_faelligkeit, "", "nicht heute");
    assert!(
        a.verstanden
            .iter()
            .any(|v| v == "Erste Zahlung: bitte eintragen – Ihre Frage nennt keinen Tag")
    );
    // „am 15.“: der nächste 15. (heute ist der 30.11. → 15.12.).
    let a = assistent::fragen(
        &h,
        HEUTE,
        "Lege einen Vertrag für das Fitnessstudio an, 29,90 € im Monat, am 15. abbuchen",
    )
    .unwrap();
    let Aktion::Vertrag { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.erste_faelligkeit, "15.12.2026");
    // Kauf ohne Tag: Kaufdatum leer; „heute gekauft“ nimmt heute.
    let a = assistent::fragen(&h, HEUTE, "Erfasse den Kauf eines Fernsehers für 899 €").unwrap();
    let Aktion::Kauf { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.kaufdatum, "");
    assert!(
        a.verstanden
            .iter()
            .any(|v| v == "Gekauft am: bitte eintragen")
    );
    let a = assistent::fragen(
        &h,
        HEUTE,
        "Erfasse den Kauf eines Fernsehers, heute gekauft für 899 €",
    )
    .unwrap();
    let Aktion::Kauf { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.kaufdatum, "30.11.2026");
}

#[test]
fn ohne_ki_genitiv_wird_zum_grundwort() {
    let (_o, h) = beispielhaushalt();
    let a = assistent::fragen(
        &h,
        HEUTE,
        "Erfasse den Kauf eines Fernsehers für 899 € mit 2 Jahre Garantie",
    )
    .unwrap();
    let Aktion::Kauf { eingabe } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(eingabe.name, "Fernseher");
    assert!(a.verstanden.iter().any(|v| v == "Gegenstand: Fernseher"));
}

#[test]
fn regel_ohne_wirkung_hat_keinen_hauptknopf() {
    let (_o, h) = beispielhaushalt();
    let a = assistent::fragen(
        &h,
        HEUTE,
        "Ordne alle Wochenmarkt-Buchungen Lebensmittel zu",
    )
    .unwrap();
    let Aktion::Regel { regel } = &a.aktion else {
        panic!("{:?}", a.aktion)
    };
    assert_eq!(
        regel.treffer_text,
        "Alle 5 passenden Buchungen haben die Kategorie schon; die Regel wirkt nur für künftige."
    );
    // Der Knopf bleibt (Regel für künftige Buchungen), aber nicht als roter Hauptknopf.
    assert_eq!(a.knopf.as_deref(), Some("Regel prüfen und anlegen …"));
    assert!(!a.knopf_haupt);
    // Eine Regel mit Wirkung behält den Hauptknopf.
    let a = assistent::fragen(&h, HEUTE, "Ordne alle Wochenmarkt-Buchungen Freizeit zu").unwrap();
    assert!(a.knopf_haupt, "{:?}", a.aktion);
}
