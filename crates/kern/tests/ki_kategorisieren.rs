//! Schritt 7 · K: Händlerwissen, neuer KI-Lauf (gruppiert, robust, Nachfrage, Rückfragen, neue
//! Kategorien), lokale Modelle, Arbeit in Schritten mit Fortschritt und Abbruch.
//! Kein Test spricht mit einem echten Anbieter: Antworten kommen von einer Attrappe – auch
//! unordentliche, wie lokale Modelle sie liefern. Alle Daten sind erfunden.

use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::hintergrund::{Direkt, Fortschritt, Stand, Zugriff};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
use kern::{Cent, Ergebnis, Haushalt, aufgaben, beispiel, einstellungen, kategorien};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);
const PASSPHRASE: &str = "erfunden-123";

/// Antwortet der Reihe nach; merkt sich die gesendeten Texte. Optional prüft sie, dass beim
/// Fragen der Haushalt **nicht** gehalten wird.
#[derive(Default)]
struct Attrappe {
    antworten: RefCell<Vec<String>>,
    gefragt: RefCell<Vec<String>>,
    im_schritt: Option<Rc<Cell<bool>>>,
}

impl Attrappe {
    fn mit(antworten: &[&str]) -> Rc<Attrappe> {
        Rc::new(Attrappe {
            antworten: RefCell::new(antworten.iter().rev().map(|a| a.to_string()).collect()),
            ..Default::default()
        })
    }

    fn aufrufe(&self) -> usize {
        self.gefragt.borrow().len()
    }

    fn text(&self, nr: usize) -> String {
        self.gefragt.borrow()[nr].clone()
    }
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        if let Some(drin) = &self.im_schritt {
            assert!(
                !drin.get(),
                "Beim Warten auf die KI darf der Haushalt nicht gesperrt sein."
            );
        }
        self.gefragt.borrow_mut().push(a.text.clone());
        let inhalt = self
            .antworten
            .borrow_mut()
            .pop()
            .expect("Die Attrappe wurde öfter gefragt als vorgesehen.");
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(400),
            token_aus: Some(40),
        })
    }
}

fn mit<T>(attrappe: &Rc<Attrappe>, f: impl FnOnce() -> T) -> T {
    ki::mit_anbieter(attrappe.clone(), f)
}

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), PASSPHRASE, "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    (ordner, h)
}

fn ki_einschalten(h: &Haushalt) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", "ausgedachtes-wort-fuer-tests"),
    ] {
        ki::einstellung_setzen(h, s, w).unwrap();
    }
}

fn konto(h: &Haushalt) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name: "Girokonto",
            bank: "Bank Beispiel",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::Import,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 01 - 01),
            anfangssaldo: Cent::new(500_000),
        },
    )
    .unwrap()
}

fn umsatz(h: &Haushalt, konto: i64, cent: i64, gegenpartei: &str, zweck: &str) -> i64 {
    buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: date!(2026 - 11 - 20),
            betrag: Cent::new(cent),
            gegenpartei,
            verwendungszweck: zweck,
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap()
}

fn kategorie(h: &Haushalt, id: i64) -> String {
    kategorien::liste::detail(h, id).unwrap().kategorie.wert
}

fn id(h: &Haushalt, kennung: &str) -> i64 {
    kategorien::id_von(h, kennung).unwrap()
}

fn sql(pfad: &std::path::Path, passphrase: &str) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(pfad).unwrap();
    conn.pragma_update(None, "key", passphrase).unwrap();
    conn
}

// ── Händlerwissen ───────────────────────────────────────────────────────────

/// Erfundene, aber realistische Buchungstexte, wie ein Export aus einer Banking-App sie liefert
/// (Gegenpartei, Verwendungszweck, Betrag in Cent). Händler sind echte Marken; Orte, Nummern und
/// Personen sind erfunden.
const EXPORT: &[(&str, &str, i64)] = &[
    (
        "WESTFALEN.TANKSTELLE/MUSTERSTADT",
        "VISA Debitkartenumsatz vom 12.11.2026",
        -6512,
    ),
    (
        "",
        "WESTFALEN.TANKSTELLE/MUSTERSTADT VISA Debitkartenumsatz vom 03.11.2026",
        -5890,
    ),
    (
        "ARAL STATION 4711",
        "Kartenzahlung girocard 2026-11-04T08:12",
        -7020,
    ),
    (
        "Shell 1234 Beispielstadt",
        "VISA Debitkartenumsatz vom 19.11.2026",
        -4810,
    ),
    ("JET TANKSTELLE BEISPIELSTADT", "girocard", -5511),
    ("IONITY GMBH", "Ladevorgang 2026-11-08", -2860),
    (
        "REWE1234//BEISPIELSTADT/DE",
        "2026-11-14T18:12 Debitk.0 2027-12",
        -2345,
    ),
    ("EDEKA CENTER MUSTERMANN", "Kartenzahlung", -1899),
    ("ALDI SUED SAGT DANKE 0815", "VISA Debitkartenumsatz", -3412),
    ("LIDL DIENSTLEISTUNG GMBH", "Kartenzahlung", -2780),
    ("Kaufland Beispielstadt", "girocard", -6420),
    (
        "NETTO MARKEN-DISCOUNT",
        "VISA Debitkartenumsatz vom 22.11.2026",
        -1250,
    ),
    ("DM-DROGERIE MARKT SAGT DANKE", "", -1234),
    ("ROSSMANN 2211", "Kartenzahlung", -899),
    ("Stadt-Apotheke am Markt", "Kartenzahlung", -1590),
    ("BAECKEREI SONNENSCHEIN", "VISA Debitkartenumsatz", -420),
    ("Backwerk Hauptbahnhof", "girocard", -385),
    (
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "PP.1234.PP . NETFLIX INTERNATIONAL, Ihr Einkauf bei NETFLIX",
        -1399,
    ),
    ("Spotify AB", "Spotify Premium P1234", -1099),
    ("Amazon Payments Europe", "AMZN Mktp DE 302-1234567", -2999),
    ("AMAZON PRIME", "Prime Mitgliedschaft", -899),
    (
        "Telekom Deutschland GmbH",
        "Rechnung 11/2026 Kundennr 123",
        -3995,
    ),
    ("Vodafone GmbH", "Mobilfunk Rechnung", -2499),
    ("DB Vertrieb GmbH", "Fahrkarte 1234", -2990),
    ("Deutschlandticket Abo", "Monat 11/2026", -5800),
    ("OBI Markt Beispielstadt", "Kartenzahlung", -4599),
    ("IKEA Deutschland", "Einkauf", -12999),
    ("Lieferando.de", "Bestellung 4711", -2450),
    ("McDonalds 123", "girocard", -1190),
    (
        "Rundfunk ARD, ZDF, DRadio",
        "Beitragsnummer 123456789",
        -5508,
    ),
    ("HUK-COBURG Versicherung", "Beitrag 11/2026", -4511),
    ("Techniker Krankenkasse", "Erstattung Zahnreinigung", 4000),
    ("Familienkasse", "Kindergeld 11/2026", 25500),
    ("Stadtwerke Beispielstadt", "Abschlag Strom 11/2026", -8500),
    (
        "Fitnessstudio Hafenkante",
        "Lastschrift Mitgliedsbeitrag",
        -2990,
    ),
    ("Friseur Schnittig", "Kartenzahlung", -3500),
    ("Kita Sonnenschein", "Elternbeitrag 11/2026", -18000),
    ("H&M 0815 BEISPIELSTADT", "VISA Debitkartenumsatz", -3999),
    ("Zalando SE", "Bestellung 10567", -5995),
    ("CINEMAXX BEISPIELSTADT", "Kartenzahlung", -2600),
    // Am Wort im Verwendungszweck erkennbar, obwohl die Gegenpartei unbekannt ist.
    ("Erika Musterfrau", "Miete Garage 11/2026", -6000),
    ("Kartenzahlung", "SUMUP *HOFLADEN WIESE", -1200),
    ("Muster GmbH", "Lohn 11/2026", 315000),
    // Was das Händlerwissen nicht wissen kann – bleibt für Regeln, KI oder den Menschen.
    ("Max Beispielmann", "Danke fuers Auslegen", -2000),
    ("Unbekannt GmbH", "Rechnung 17", -1500),
    (
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "PP.1234.PP Einkauf",
        -1999,
    ),
    ("Hans Beispiel", "Geschenk", 5000),
    ("Verein der Freunde e.V.", "Beitrag 2026", -2400),
];

#[test]
fn haendlerwissen_ordnet_realistische_kartenzahlungen_ohne_ki_zu() {
    let (_o, h) = haushalt();
    let k = konto(&h);
    let ids: Vec<i64> = EXPORT
        .iter()
        .map(|(gp, zw, c)| umsatz(&h, k, *c, gp, zw))
        .collect();
    // Vorher (Händlerwissen aus): nichts zugeordnet.
    einstellungen::setzen(&h, kategorien::haendler::EINSTELLUNG, "nein").unwrap();
    buchungen::nach_dem_buchen(&h, &ids).unwrap();
    let vorher = kategorien::anzahl_ohne_kategorie(&h).unwrap();
    assert_eq!(vorher as usize, EXPORT.len());
    // Mit Händlerwissen, ohne KI: „Jetzt kategorisieren“ geht trotzdem.
    einstellungen::setzen(&h, kategorien::haendler::EINSTELLUNG, "ja").unwrap();
    let s = ki::zeitraum_schaetzen(&h, HEUTE, None, None, true).unwrap();
    assert!(s.moeglich, "{}", s.text);
    assert!(s.text.contains("Davon erkennt das Programm"), "{}", s.text);
    assert!(s.text.contains("Die KI ist aus"), "{}", s.text);
    let e = ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap();
    let nachher = kategorien::anzahl_ohne_kategorie(&h).unwrap();
    eprintln!(
        "Händlerwissen (erfundener Export, {} Buchungen): ohne Kategorie vorher {vorher} ({} %), nachher {nachher} ({} %)",
        EXPORT.len(),
        vorher * 100 / EXPORT.len() as i64,
        nachher * 100 / EXPORT.len() as i64
    );
    assert_eq!(e.haendler as i64, vorher - nachher);
    assert!(
        e.text.contains("am Händler erkannt (ohne KI)"),
        "{}",
        e.text
    );
    assert!(e.text.contains("Die KI ist aus"), "{}", e.text);
    // Alle 43 erkennbaren erkannt, die 5 Unklaren (Personen, „Unbekannt“, PayPal ohne Händler) bleiben offen.
    assert_eq!(nachher, 5, "{}", e.text);
    assert_eq!(kategorie(&h, ids[0]), "Mobilität › Tanken");
    assert_eq!(kategorie(&h, ids[1]), "Mobilität › Tanken");
    assert_eq!(kategorie(&h, ids[17]), "Abos › Streaming");
    assert_eq!(kategorie(&h, ids[31]), "Erstattungen › Krankenkasse");
    let d = kategorien::liste::detail(&h, ids[0]).unwrap();
    assert_eq!(
        d.kategorie.notiz,
        "automatisch erkannt: Tankstelle (eingebautes Händlerwissen)"
    );
    // Eine Regel des Menschen geht vor: sie ersetzt das Händlerwissen.
    kategorien::regeln::anlegen(
        &h,
        &kategorien::regeln::NeueRegel {
            art: kategorien::regeln::RegelArt::Gegenpartei,
            muster: "ARAL STATION",
            kategorie_id: id(&h, "mobilitaet.werkstatt"),
            vorrang: 0,
        },
        kategorien::regeln::RegelHerkunft::Hand,
    )
    .unwrap();
    assert_eq!(kategorie(&h, ids[2]), "Mobilität › Werkstatt");
    // Von Hand Geändertes bleibt beim nächsten Lauf.
    kategorien::kategorie_setzen(&h, ids[3], Some(id(&h, "freizeit")), false).unwrap();
    ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap();
    assert_eq!(kategorie(&h, ids[3]), "Freizeit");
}

#[test]
fn haendlerwissen_im_beispielhaushalt() {
    let ordner = tempfile::tempdir().unwrap();
    let pfad = ordner.path().join("b.hhb");
    let h = beispiel::anlegen(&pfad).unwrap();
    // Das Fitnessstudio erkennt das Händlerwissen; im Beispiel ist genau diese Zuordnung
    // zurückgenommen (Protokoll „zurückgenommen“) – darum bleibt es die eine Buchung ohne Kategorie,
    // und ein neuer Lauf fasst sie nicht wieder an.
    assert_eq!(
        kategorien::haendler::erkennen("Fitnessstudio Hafenkante", "Lastschrift", Cent::new(-2990))
            .map(|t| t.kennung),
        Some("freizeit.sport_verein")
    );
    assert_eq!(kategorien::anzahl_ohne_kategorie(&h).unwrap(), 1);
    let e = ki::kategorien_vorschlagen(&h, beispiel::HEUTE, None, None).unwrap();
    assert_eq!((e.gefunden, e.haendler), (0, 0), "{}", e.text);
    let _ = sql(&pfad, beispiel::PASSPHRASE);
}

// ── KI-Lauf: robust lesen ───────────────────────────────────────────────────

#[test]
fn denktext_und_saetze_um_das_json_werden_ueberlesen() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    let k = konto(&h);
    let u = umsatz(&h, k, -1250, "Hofkasse Wiese", "Kartenzahlung");
    let lebensmittel = id(&h, "lebensmittel.baecker_markt");
    let antwort = format!(
        "<think>\nDer Nutzer möchte eine Kategorie. Hofkasse klingt nach Hofladen {{nicht json}}.\n</think>\n\nGerne! Hier ist das Ergebnis:\n```json\n{{\"ergebnisse\": [{{\"nr\": \"1\", \"kategorie\": \"k{lebensmittel}\", \"sicherheit\": \"85 %\"}}]}}\n```\nIch hoffe, das hilft."
    );
    let a = Attrappe::mit(&[&antwort]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!((e.automatisch, e.offen, a.aufrufe()), (1, 0, 1));
    assert_eq!(kategorie(&h, u), "Lebensmittel › Bäcker und Markt");
    let d = kategorien::liste::detail(&h, u).unwrap();
    assert_eq!(d.kategorie.notiz, "von der KI zugeordnet");
    assert!(d.von_der_ki, "Kennzeichen „von der KI“ in der Buchung");
}

#[test]
fn kategorie_als_name_statt_kennung() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    let k = konto(&h);
    let u1 = umsatz(&h, k, -4000, "Station Nord", "Kartenzahlung");
    let u2 = umsatz(&h, k, -900, "Laden Süd", "Kartenzahlung");
    let a = Attrappe::mit(&[
        r#"Antwort: {"ergebnisse":[{"nr":1,"kategorie":"Mobilität > Tanken","sicherheit":0.8},{"nr":2,"kategorie":"Supermarkt","sicherheit":70}]}"#,
    ]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!(e.automatisch, 2);
    assert_eq!(kategorie(&h, u1), "Mobilität › Tanken");
    assert_eq!(kategorie(&h, u2), "Lebensmittel › Supermarkt");
}

#[test]
fn fehlende_eintraege_einmal_nachfragen_luecken_nie_wiederverwenden() {
    let ordner = tempfile::tempdir().unwrap();
    let pfad = ordner.path().join("t.hhb");
    let h = Haushalt::anlegen(&pfad, PASSPHRASE, "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    ki_einschalten(&h);
    let k = konto(&h);
    let u1 = umsatz(&h, k, -4000, "Station Nord", "Kartenzahlung");
    let u2 = umsatz(&h, k, -900, "Laden Süd", "Kartenzahlung");
    let tanken = id(&h, "mobilitaet.tanken");
    // Erst fehlt Nummer 2; die Nachfrage bringt auch nichts Brauchbares.
    let a = Attrappe::mit(&[
        &format!(r#"{{"ergebnisse":[{{"nr":1,"kategorie":"k{tanken}","sicherheit":90}}]}}"#),
        "Tut mir leid, dazu weiß ich nichts.",
    ]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!(a.aufrufe(), 2);
    assert!(a.text(1).contains("Laden Süd") && !a.text(1).contains("Station Nord"));
    assert_eq!((e.automatisch, e.ohne_antwort, e.offen), (1, 1, 1));
    assert!(e.text.contains("1 ohne Antwort der KI"), "{}", e.text);
    assert_eq!(kategorie(&h, u1), "Mobilität › Tanken");
    assert_eq!(kategorie(&h, u2), "ohne Kategorie");
    // Die lückenhafte Antwort steht im Protokoll, wird aber nicht wiederverwendet.
    let c = sql(&pfad, PASSPHRASE);
    let (hinweis, ergebnis): (String, Option<String>) = c
        .query_row(
            "SELECT hinweis, ergebnis FROM ki_auftrag WHERE aktion = 'kategorie' ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(hinweis.contains("Lückenhaft"), "{hinweis}");
    assert_eq!(ergebnis, None);
    // Gleicher Inhalt noch einmal (Zuordnung zurückgesetzt): es wird neu gefragt, nicht die Lücke übernommen.
    c.execute(
        "UPDATE umsatz SET kategorie_id = NULL, kategorie_herkunft = NULL",
        [],
    )
    .unwrap();
    c.execute("DELETE FROM ki_entscheidung", []).unwrap();
    let b = Attrappe::mit(&[&format!(
        r#"{{"ergebnisse":[{{"nr":1,"kategorie":"k{tanken}","sicherheit":90}},{{"nr":2,"kategorie":"k{tanken}","sicherheit":20}}]}}"#
    )]);
    let e = mit(&b, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!((b.aufrufe(), e.automatisch, e.vorgeschlagen), (1, 1, 1));
}

#[test]
fn gruppiert_je_gegenpartei_und_in_kleinen_stapeln() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    ki::einstellung_setzen(&h, "ki.stapel_gruppen", "2").unwrap();
    assert!(ki::einstellung_setzen(&h, "ki.stapel_gruppen", "0").is_err());
    let k = konto(&h);
    // Drei Buchungen derselben Gegenpartei (Filialnummern verschieden) = eine Frage.
    let a1 = umsatz(&h, k, -1200, "HOFKASSE WIESE 0815", "Kartenzahlung");
    let a2 = umsatz(
        &h,
        k,
        -1500,
        "Hofkasse Wiese 4711",
        "VISA Debitkartenumsatz vom 02.11.2026",
    );
    let a3 = umsatz(&h, k, -900, "Hofkasse Wiese", "");
    // Eine Gutschrift derselben Gegenpartei ist eine eigene Frage (andere Richtung).
    let gut = umsatz(&h, k, 300, "Hofkasse Wiese", "Rueckgabe Pfand");
    let b = umsatz(&h, k, -700, "Station Nord", "");
    let c = umsatz(&h, k, -800, "Laden Süd", "");
    let baecker = id(&h, "lebensmittel.baecker_markt");
    let sonst = id(&h, "sonstige_einnahme");
    let a = Attrappe::mit(&[
        &format!(
            r#"{{"ergebnisse":[{{"nr":1,"kategorie":"k{baecker}","sicherheit":80}},{{"nr":2,"kategorie":"k{sonst}","sicherheit":60}}]}}"#
        ),
        &format!(
            r#"{{"ergebnisse":[{{"nr":1,"kategorie":"k{baecker}","sicherheit":80}},{{"nr":2,"kategorie":"k{baecker}","sicherheit":80}}]}}"#
        ),
    ]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!(
        (a.aufrufe(), e.auftraege),
        (2, 2),
        "4 Gegenparteien in Stapeln zu 2"
    );
    let erster = a.text(0);
    assert!(erster.contains("1 | Ausgabe | 3 Buchungen |"), "{erster}");
    assert!(erster.contains("2 | Einnahme | 1 Buchung |"), "{erster}");
    for u in [a1, a2, a3, b, c] {
        assert_eq!(kategorie(&h, u), "Lebensmittel › Bäcker und Markt");
    }
    assert_eq!(kategorie(&h, gut), "Sonstige Einnahmen");
    assert_eq!(e.automatisch, 6);
}

// ── Neue Kategorien und Rückfragen ──────────────────────────────────────────

#[test]
fn ki_legt_neue_kategorie_an_gekennzeichnet_und_zuruecknehmbar() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    let k = konto(&h);
    let u = umsatz(&h, k, -3999, "Tierbedarf Pfote", "Kartenzahlung");
    let haushalt_id = id(&h, "haushalt");
    let a = Attrappe::mit(&[&format!(
        r#"{{"ergebnisse":[{{"nr":1,"neu":{{"name":"Haustiere","haupt":"k{haushalt_id}"}},"sicherheit":85}}]}}"#
    )]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!(e.neue_kategorien, vec!["Haushalt › Haustiere".to_string()]);
    assert!(
        e.text
            .contains("Neu angelegt von der KI: „Haushalt › Haustiere“"),
        "{}",
        e.text
    );
    assert_eq!(kategorie(&h, u), "Haushalt › Haustiere");
    let ansicht = ki::ansicht(&h, HEUTE).unwrap();
    assert_eq!(ansicht.neue_kategorien.len(), 1);
    let neu = &ansicht.neue_kategorien[0];
    assert_eq!(
        (neu.pfad.as_str(), neu.umfang.as_str()),
        ("Haushalt › Haustiere", "1 Buchung")
    );
    assert!(kategorien::von_ki(&h, neu.id).unwrap());
    // Zurücknehmen: Buchung wieder offen, Kategorie weg.
    let satz = ki::neue_kategorie_zuruecknehmen(&h, neu.id).unwrap();
    assert!(satz.contains("entfernt"), "{satz}");
    assert_eq!(kategorie(&h, u), "ohne Kategorie");
    assert!(ki::ansicht(&h, HEUTE).unwrap().neue_kategorien.is_empty());
    // Eine Kategorie, die nicht die KI angelegt hat, lässt sich so nicht entfernen.
    assert!(ki::neue_kategorie_zuruecknehmen(&h, haushalt_id).is_err());
}

#[test]
fn neue_kategorien_ausgeschaltet_wird_rueckfrage() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    ki::einstellung_setzen(&h, "ki.neue_kategorien", "nein").unwrap();
    let k = konto(&h);
    let u = umsatz(&h, k, -3999, "Tierbedarf Pfote", "Kartenzahlung");
    let haushalt_id = id(&h, "haushalt");
    let a = Attrappe::mit(&[&format!(
        r#"{{"ergebnisse":[{{"nr":1,"neu":{{"name":"Haustiere","haupt":"k{haushalt_id}"}},"sicherheit":85}}]}}"#
    )]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert!(e.neue_kategorien.is_empty());
    assert_eq!(e.rueckfragen, 1);
    assert!(a.text(0).contains("KATEGORIEN"));
    assert_eq!(kategorie(&h, u), "ohne Kategorie");
}

#[test]
fn rueckfrage_mit_aufgabe_dialog_regel_und_allen_buchungen() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    let k = konto(&h);
    let u1 = umsatz(&h, k, -50000, "Max Beispielmann", "Danke");
    let u2 = umsatz(&h, k, -50000, "Max Beispielmann", "November");
    let miete = id(&h, "wohnen.miete");
    let geschenke = id(&h, "sonstiges.geschenke");
    let gehalt = id(&h, "gehalt");
    let a = Attrappe::mit(&[&format!(
        r#"{{"ergebnisse":[{{"nr":1,"frage":"Wofür zahlen Sie an „Max Beispielmann“?","antworten":["k{miete}","Geschenke","k{gehalt}","k99999"]}}]}}"#
    )]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!((e.rueckfragen, e.rueckfragen_buchungen, e.offen), (1, 2, 2));
    assert!(
        e.text.contains("warten auf Ihre Antwort (1 Rückfrage)"),
        "{}",
        e.text
    );
    // Eine Aufgabe in „Zu erledigen“.
    let aufgabe = aufgaben::offene(&h)
        .unwrap()
        .into_iter()
        .find(|x| x.art == "ki.rueckfragen")
        .expect("Aufgabe „Die KI hat 1 Rückfrage“");
    assert_eq!(aufgabe.titel, "Die KI hat 1 Rückfrage");
    // Dialog: Frage, Antworten nur passende (keine Einnahme-Kategorie, keine erfundene), Umfang.
    let ansicht = ki::rueckfragen::ansicht(&h).unwrap();
    let f = &ansicht.fragen[0];
    assert_eq!(f.gegenpartei, "Max Beispielmann");
    assert_eq!(
        f.antworten
            .iter()
            .map(|x| x.titel.as_str())
            .collect::<Vec<_>>(),
        ["Wohnen › Miete", "Sonstiges › Geschenke"]
    );
    assert!(
        f.umfang.starts_with("2 Buchungen · Ausgabe"),
        "{}",
        f.umfang
    );
    assert!(f.andere.iter().all(|x| x.titel != "Gehalt"));
    // Einnahme-Kategorie für Ausgaben: abgelehnt.
    assert!(ki::rueckfragen::beantworten(&h, f.id, gehalt, true).is_err());
    let satz = ki::rueckfragen::beantworten(&h, f.id, geschenke, true).unwrap();
    assert_eq!(
        satz,
        "„Max Beispielmann“: 2 Buchungen → Sonstiges › Geschenke. Regel angelegt: Gegenpartei ist „Max Beispielmann“."
    );
    assert_eq!(kategorie(&h, u1), "Sonstiges › Geschenke");
    assert_eq!(kategorie(&h, u2), "Sonstiges › Geschenke");
    // Aufgabe erledigt, künftige Buchungen ordnet die Regel zu – ohne KI.
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|x| x.art != "ki.rueckfragen")
    );
    let u3 = umsatz(&h, k, -50000, "Max Beispielmann", "Dezember");
    buchungen::nach_dem_buchen(&h, &[u3]).unwrap();
    assert_eq!(kategorie(&h, u3), "Sonstiges › Geschenke");
}

#[test]
fn keine_antwort_wird_rueckfrage_statt_schweigen_und_verwerfen_geht() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    let k = konto(&h);
    let u = umsatz(&h, k, -1500, "XY-Dienst", "Rechnung");
    let a = Attrappe::mit(&[r#"{"ergebnisse":[{"nr":1,"kategorie":null}]}"#]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!(e.rueckfragen, 1);
    let f = &ki::rueckfragen::ansicht(&h).unwrap().fragen[0];
    assert!(f.frage.contains("kennt „XY-Dienst“ nicht"), "{}", f.frage);
    assert!(f.antworten.is_empty() && !f.andere.is_empty());
    let satz = ki::rueckfragen::verwerfen(&h, f.id).unwrap();
    assert!(satz.contains("bleibt ohne Kategorie"));
    assert_eq!(kategorie(&h, u), "ohne Kategorie");
    assert_eq!(ki::rueckfragen::anzahl(&h).unwrap(), 0);
}

/// Review 3, Befund 8: Der Ergebnissatz geht auf – jede angesehene Buchung steht in genau einem Teil
/// (automatisch, Vorschlag, Rückfrage, ohne Antwort, unverändert).
#[test]
fn ergebnissatz_geht_auf_teile_ergeben_angesehen() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    let k = konto(&h);
    let tanken = id(&h, "mobilitaet.tanken");
    let miete = id(&h, "wohnen.miete");
    // Vier Buchungen bei „Station Nord“ haben einen Vorschlag (z. B. aus einer Regel).
    let station: Vec<i64> = (0..4)
        .map(|_| umsatz(&h, k, -700, "Station Nord", ""))
        .collect();
    let pfad = h.speicherort().to_path_buf();
    {
        let c = sql(&pfad, PASSPHRASE);
        for u in &station {
            c.execute(
                "UPDATE umsatz SET kategorie_id = ?1, kategorie_herkunft = 'vorschlag' WHERE id = ?2",
                rusqlite::params![tanken, u],
            )
            .unwrap();
        }
    }
    // Neue Buchungen: 3 × Tankstelle, 2 × unklar, 1 × ohne Antwort.
    for _ in 0..3 {
        umsatz(&h, k, -800, "Laden Süd", "");
    }
    for _ in 0..2 {
        umsatz(&h, k, -900, "Hofkasse Wiese", "");
    }
    umsatz(&h, k, -1000, "XY-Dienst", "");
    // Zweiter Lauf mit Vorschlägen: Die KI weiß zu „Station Nord“ nichts (Vorschlag bleibt),
    // ordnet „Laden Süd“ zu, fragt zu „Hofkasse Wiese“ zurück und lässt „XY-Dienst“ aus.
    let a = Attrappe::mit(&[
        &format!(
            r#"{{"ergebnisse":[{{"nr":1,"kategorie":null}},{{"nr":2,"kategorie":"k{tanken}","sicherheit":90}},
               {{"nr":3,"frage":"Was ist die Hofkasse?","antworten":["k{tanken}","k{miete}"]}}]}}"#
        ),
        r#"{"ergebnisse":[]}"#,
    ]);
    let e = mit(&a, || {
        ki::zeitraum_kategorisieren(&Direkt(&h), &Mitschrift::default(), HEUTE, None, None, true)
            .unwrap()
    });
    assert_eq!(e.gesendet, 10, "{}", e.text);
    assert_eq!(
        (
            e.automatisch,
            e.vorgeschlagen,
            e.mit_rueckfrage,
            e.ohne_antwort,
            e.vorschlag_bleibt,
            e.unveraendert
        ),
        (3, 0, 2, 1, 4, 0)
    );
    assert_eq!(
        e.automatisch
            + e.vorgeschlagen
            + e.mit_rueckfrage
            + e.ohne_antwort
            + e.inzwischen_geaendert
            + e.vorschlag_bleibt
            + e.unveraendert,
        e.gesendet
    );
    assert!(
        e.text.contains(
            "Die KI hat 10 Buchungen angesehen: 3 automatisch zugeordnet, 2 mit Rückfrage, 1 ohne Antwort, 4 unverändert (Vorschlag bleibt)."
        ),
        "{}",
        e.text
    );
}

// ── Arbeit in Schritten: Fortschritt, Abbruch, Sperre nur je Schritt ─────────

/// Zählt die Schritte und merkt sich, ob gerade einer läuft.
struct Schritte<'a> {
    h: &'a Haushalt,
    drin: Rc<Cell<bool>>,
    anzahl: Cell<usize>,
}

impl Zugriff for Schritte<'_> {
    fn mit<T>(&self, schritt: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
        assert!(
            !self.drin.get(),
            "Schritte laufen nacheinander, nie ineinander"
        );
        self.drin.set(true);
        self.anzahl.set(self.anzahl.get() + 1);
        let r = schritt(self.h);
        self.drin.set(false);
        r
    }
}

#[derive(Default)]
struct Mitschrift {
    staende: RefCell<Vec<Stand>>,
    /// Nach so vielen „erledigt“-Meldungen abbrechen.
    abbrechen_nach: Option<u32>,
}

impl Fortschritt for Mitschrift {
    fn melden(&self, stand: &Stand) {
        self.staende.borrow_mut().push(stand.clone());
    }
    fn abgebrochen(&self) -> bool {
        self.abbrechen_nach.is_some_and(|n| {
            self.staende
                .borrow()
                .iter()
                .any(|s| s.erledigt >= n && s.schritt.ends_with("erledigt"))
        })
    }
}

fn drei_gegenparteien(h: &Haushalt) -> Vec<i64> {
    let k = konto(h);
    vec![
        umsatz(h, k, -700, "Station Nord", ""),
        umsatz(h, k, -800, "Laden Süd", ""),
        umsatz(h, k, -900, "Hofkasse Wiese", ""),
    ]
}

#[test]
fn zugriff_nur_in_schritten_mit_fortschritt() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    ki::einstellung_setzen(&h, "ki.stapel_gruppen", "1").unwrap();
    let ids = drei_gegenparteien(&h);
    let tanken = id(&h, "mobilitaet.tanken");
    let antwort =
        format!(r#"{{"ergebnisse":[{{"nr":1,"kategorie":"k{tanken}","sicherheit":90}}]}}"#);
    let drin = Rc::new(Cell::new(false));
    let a = Rc::new(Attrappe {
        antworten: RefCell::new(vec![antwort.clone(), antwort.clone(), antwort]),
        im_schritt: Some(drin.clone()),
        ..Default::default()
    });
    let z = Schritte {
        h: &h,
        drin,
        anzahl: Cell::new(0),
    };
    let f = Mitschrift::default();
    let e = mit(&a, || {
        ki::zeitraum_kategorisieren(&z, &f, HEUTE, None, None, false).unwrap()
    });
    assert_eq!((a.aufrufe(), e.automatisch), (3, 3));
    for u in ids {
        assert_eq!(kategorie(&h, u), "Mobilität › Tanken");
    }
    // Vorbereiten, je Auftrag: vorbereiten, eintragen der Antwort, Protokoll, Zuordnen; Abschluss.
    assert!(z.anzahl.get() > 1 + 3 * 3, "{} Schritte", z.anzahl.get());
    let staende = f.staende.borrow();
    assert!(staende.iter().any(|s| s.wartet_auf_ki
        && s.schritt == "Auftrag 2 von 3 · 1 Gegenpartei"
        && (s.erledigt, s.gesamt) == (1, 3)));
    assert!(staende.iter().all(|s| s.titel == "Kategorien vergeben"));
    assert_eq!(staende.last().unwrap().erledigt, 3);
}

#[test]
fn abbrechen_nach_dem_laufenden_auftrag() {
    let (_o, h) = haushalt();
    ki_einschalten(&h);
    ki::einstellung_setzen(&h, "ki.stapel_gruppen", "1").unwrap();
    let ids = drei_gegenparteien(&h);
    let tanken = id(&h, "mobilitaet.tanken");
    let a = Attrappe::mit(&[&format!(
        r#"{{"ergebnisse":[{{"nr":1,"kategorie":"k{tanken}","sicherheit":90}}]}}"#
    )]);
    let f = Mitschrift {
        abbrechen_nach: Some(1),
        ..Default::default()
    };
    let e = mit(&a, || {
        ki::zeitraum_kategorisieren(&Direkt(&h), &f, HEUTE, None, None, false).unwrap()
    });
    assert!(e.abgebrochen);
    assert_eq!((a.aufrufe(), e.automatisch, e.offen), (1, 1, 2));
    assert_eq!(e.ton, "achtung");
    assert!(
        e.text
            .starts_with("Abgebrochen – was bis dahin zugeordnet war, bleibt."),
        "{}",
        e.text
    );
    assert!(e.text.contains("2 nicht an die KI gegangen"), "{}", e.text);
    // Was schon zugeordnet ist, bleibt.
    assert_eq!(kategorie(&h, ids[0]), "Mobilität › Tanken");
}

// ── Lokale Modelle ──────────────────────────────────────────────────────────

#[test]
fn lokales_modell_im_heimnetz_ohne_schluessel_und_ohne_kosten() {
    let (_o, h) = haushalt();
    ki::einstellung_setzen(&h, "ki.aktiv", "ja").unwrap();
    ki::einstellung_setzen(&h, "ki.modell", "deepseek-r1:14b").unwrap();
    ki::einstellung_setzen(&h, "ki.vorlage", "lokal").unwrap();
    let a = ki::ansicht(&h, HEUTE).unwrap().anbindung;
    assert_eq!(a.adresse, "http://localhost:11434/v1");
    assert_eq!(
        (a.zeitlimit_sekunden.as_str(), a.preis_eingabe.as_str()),
        ("300", "0")
    );
    assert!(a.bereit && a.lokal && a.kostenlos);
    assert_eq!(a.zustand, "bereit");
    ki::einstellung_setzen(&h, "ki.adresse", "http://192.168.178.20:11434/v1").unwrap();
    assert!(ki::einstellung_setzen(&h, "ki.adresse", "http://fremd.example/v1").is_err());
    ki::einstellung_setzen(&h, "ki.zeitlimit_sekunden", "1200").unwrap();
    // Budget 0 €: Ein lokales Modell kostet nichts – es geht trotzdem.
    ki::einstellung_setzen(&h, "ki.monatsbudget_cent", "0").unwrap();
    let k = konto(&h);
    let u = umsatz(&h, k, -700, "Station Nord", "");
    let s = ki::zeitraum_schaetzen(&h, HEUTE, None, None, true).unwrap();
    assert!(s.moeglich, "{}", s.text);
    assert!(
        s.text.contains("Ein lokales Modell kostet nichts."),
        "{}",
        s.text
    );
    assert!(!s.text.contains("Geschätzte Kosten"));
    let tanken = id(&h, "mobilitaet.tanken");
    let a = Attrappe::mit(&[&format!(
        "<think>Station Nord … vermutlich eine Tankstelle.</think>{{\"ergebnisse\":[{{\"nr\":1,\"kategorie\":\"k{tanken}\",\"sicherheit\":70}}]}}"
    )]);
    let e = mit(&a, || {
        ki::kategorien_vorschlagen(&h, HEUTE, None, None).unwrap()
    });
    assert_eq!(e.automatisch, 1);
    assert_eq!(kategorie(&h, u), "Mobilität › Tanken");
    let ansicht = ki::ansicht(&h, HEUTE).unwrap();
    assert!(!ansicht.budget_erreicht);
    assert_eq!(ansicht.kosten.betrag.cent, 0);
    // Zurück zum Anbieter im Internet.
    ki::einstellung_setzen(&h, "ki.vorlage", "internet").unwrap();
    let a = ki::ansicht(&h, HEUTE).unwrap().anbindung;
    assert!(!a.lokal && !a.kostenlos);
}

#[test]
fn migration_auf_stand_29_behaelt_alles() {
    // Eine neue Datei hat den aktuellen Stand; die neuen Spalten und Tabellen sind da.
    let ordner = tempfile::tempdir().unwrap();
    let pfad = ordner.path().join("t.hhb");
    let h = Haushalt::anlegen(&pfad, PASSPHRASE, "Test").unwrap();
    assert_eq!(h.schema_stand().unwrap(), kern::datei::SCHEMA_STAND);
    let c = sql(&pfad, PASSPHRASE);
    let von_ki: i64 = c
        .query_row("SELECT COUNT(*) FROM kategorie WHERE von_ki = 0", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(von_ki > 0);
    let k = konto(&h);
    let u = umsatz(&h, k, -700, "ARAL", "");
    buchungen::nach_dem_buchen(&h, &[u]).unwrap();
    let herkunft: String = c
        .query_row(
            "SELECT kategorie_herkunft FROM umsatz WHERE id = ?1",
            [u],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(herkunft, "haendler");
    assert!(
        c.execute("UPDATE umsatz SET kategorie_herkunft = 'gibt_es_nicht'", [])
            .is_err()
    );
}
