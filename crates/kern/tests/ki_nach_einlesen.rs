//! Schritt 8 · E: Die KI arbeitet nach dem Einlesen selbstständig.
//!
//! Ein Einlesen merkt die neuen Buchungen vor; danach entscheidet der Kern, ob ein Lauf startet
//! („automatisch“), ob er fragt („nur fragen“) oder nichts tut („aus“, KI nicht bereit). Kein Test
//! spricht mit einem echten Anbieter: Die Attrappe antwortet wie ein lokales Modell (Denk-Text,
//! Satz davor). Alle Daten sind erfunden.

use kern::auszug::{self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis};
use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::hintergrund::{Direkt, Fortschritt, Stand, Still};
use kern::ki::nach_einlesen::{self, Pruefung};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
use kern::{Cent, Haushalt, aufgaben, beispiel, eingang, einstellungen, kategorien};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);
const PASSPHRASE: &str = "erfunden-123";

/// Antwortet je Auftrag passend: Kategorien („GEGENPARTEIEN:“) mit der Kategorie `kategorie` für
/// jede Nummer, Vorschläge einordnen mit einer leeren Liste, sonst „keins“. Merkt sich die Texte.
struct Attrappe {
    kategorie: i64,
    gefragt: RefCell<Vec<String>>,
    /// Wird nach der ersten Antwort gesetzt (für den Abbruch-Test).
    nach_erster: Option<Rc<Cell<bool>>>,
}

impl Attrappe {
    fn neu(kategorie: i64) -> Rc<Attrappe> {
        Rc::new(Attrappe {
            kategorie,
            gefragt: RefCell::default(),
            nach_erster: None,
        })
    }

    fn kategorie_auftraege(&self) -> Vec<String> {
        self.gefragt
            .borrow()
            .iter()
            .filter(|t| t.contains("GEGENPARTEIEN:"))
            .cloned()
            .collect()
    }
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        self.gefragt.borrow_mut().push(a.text.clone());
        if let Some(flag) = &self.nach_erster {
            flag.set(true);
        }
        let json = if let Some(teil) = a.text.split("GEGENPARTEIEN:").nth(1) {
            let liste: Vec<_> = teil
                .lines()
                .filter_map(|z| z.split(" | ").next()?.trim().parse::<u64>().ok())
                .map(|nr| json!({"nr": nr, "kategorie": format!("k{}", self.kategorie), "sicherheit": 90}))
                .collect();
            json!({ "ergebnisse": liste })
        } else if a.text.contains("VORSCHLÄGE:") {
            json!({ "ergebnisse": [] })
        } else {
            json!({"art": "keins", "sicherheit": 90})
        };
        Ok(Rohantwort {
            inhalt: format!("<think>Ich sehe mir das an …</think>\nHier ist das Ergebnis:\n{json}"),
            token_ein: Some(300),
            token_aus: Some(30),
        })
    }
}

/// Fortschritt, der „Abbrechen“ meldet, sobald die Zelle gesetzt ist.
struct Abbruch(Rc<Cell<bool>>);

impl Fortschritt for Abbruch {
    fn melden(&self, _stand: &Stand) {}
    fn abgebrochen(&self) -> bool {
        self.0.get()
    }
}

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), PASSPHRASE, "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    (ordner, h)
}

/// Ein lokales Modell (kostenlos): „Passend zum Anbieter“ heißt automatisch.
fn lokal(h: &Haushalt) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.vorlage", "lokal"),
    ] {
        ki::einstellung_setzen(h, s, w).unwrap();
    }
}

/// Ein Anbieter im Internet mit Kosten: „Passend zum Anbieter“ heißt erst fragen.
fn mit_kosten(h: &Haushalt) {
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

/// Liest einen erfundenen Export ein (der gemeinsame Weg aller Einlese-Arten).
fn einlesen(h: &Haushalt, konto: i64, zeilen: &[(&str, &str, i64)]) -> usize {
    let auszug = Auszug {
        konto: KontoHinweis::default(),
        von: None,
        bis: HEUTE,
        anfangssaldo: None,
        endsaldo: None,
        waehrung: "EUR".into(),
        umsaetze: zeilen
            .iter()
            .enumerate()
            .map(|(i, (gp, zweck, cent))| AuszugUmsatz {
                datum: date!(2026 - 11 - 10) + time::Duration::days(i as i64),
                wertstellung: None,
                betrag: Cent::new(*cent),
                gegenpartei: gp.to_string(),
                verwendungszweck: zweck.to_string(),
                mandatsreferenz: None,
                glaeubiger_id: None,
                gegen_iban: None,
                vorgemerkt: false,
            })
            .collect(),
    };
    auszug::buchen(
        h,
        konto,
        &auszug,
        &Herkunftsangabe {
            art: HerkunftArt::Export,
            bezeichnung: "Export Bank Beispiel",
            format: "csv-test",
            dokument_id: None,
            datei_hash: None,
        },
    )
    .unwrap()
    .neu
}

fn sql(h: &Haushalt, passphrase: &str) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(h.speicherort()).unwrap();
    conn.pragma_update(None, "key", passphrase).unwrap();
    conn
}

fn zahl(h: &Haushalt, passphrase: &str, abfrage: &str) -> i64 {
    sql(h, passphrase)
        .query_row(abfrage, [], |r| r.get(0))
        .unwrap()
}

fn sonstiges(h: &Haushalt) -> i64 {
    kategorien::id_von(h, "freizeit").unwrap()
}

fn offene_aufgabe(h: &Haushalt) -> Option<aufgaben::Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == nach_einlesen::ART)
}

const NEU: &[(&str, &str, i64)] = &[
    ("Musikschule Klangvoll", "Unterricht", -6500),
    ("Copyshop Druckpunkt", "Kartenzahlung", -790),
    // Erkennt das eingebaute Händlerwissen schon beim Buchen – geht nicht an die KI.
    ("ARAL STATION 4711", "Kartenzahlung girocard", -5480),
];

#[test]
fn import_loest_genau_einen_lauf_aus_nur_fuer_die_neuen_buchungen() {
    let (_d, h) = haushalt();
    lokal(&h);
    let k = konto(&h);
    // Eine alte Buchung ohne Kategorie (von Hand erfasst, nicht eingelesen) bleibt außen vor.
    buchungen::umsatz_erfassen(
        &h,
        &NeuerUmsatz {
            konto_id: k,
            datum: date!(2026 - 10 - 02),
            betrag: Cent::new(-1200),
            gegenpartei: "Alter Laden Ohnename",
            verwendungszweck: "Einkauf",
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap();
    assert_eq!(
        nach_einlesen::modus(&h).unwrap(),
        nach_einlesen::Modus::Automatisch
    );
    // Vor dem Einlesen: nichts zu tun.
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);

    assert_eq!(einlesen(&h, k, NEU), 3);
    assert_eq!(
        zahl(&h, PASSPHRASE, "SELECT COUNT(*) FROM ki_nach_einlesen"),
        3
    );
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Starten
    );

    let attrappe = Attrappe::neu(sonstiges(&h));
    let lauf = ki::mit_anbieter(attrappe.clone(), || {
        nach_einlesen::ausfuehren(&Direkt(&h), &Still, HEUTE)
    })
    .unwrap();

    // Genau ein Auftrag für die Kategorien – mit genau den zwei neuen, unbekannten Gegenparteien.
    let auftraege = attrappe.kategorie_auftraege();
    assert_eq!(auftraege.len(), 1, "{auftraege:?}");
    assert!(auftraege[0].contains("Musikschule") && auftraege[0].contains("Copyshop"));
    assert!(
        !auftraege[0].contains("Alter Laden"),
        "alte Buchung gesendet"
    );
    assert!(
        !auftraege[0].contains("ARAL"),
        "Händlerwissen hätte gereicht"
    );

    assert_eq!(lauf.buchungen, 3);
    assert_eq!(lauf.ki_zuordnungen, 2);
    assert!(!lauf.abgebrochen);
    assert!(
        lauf.bericht
            .starts_with("Nach dem Einlesen (3 neue Buchungen):"),
        "{}",
        lauf.bericht
    );
    assert_eq!(
        lauf.ende.text,
        "3 neue Buchungen eingelesen: 2 von der KI zugeordnet."
    );
    assert_eq!(lauf.ende.titel, nach_einlesen::TITEL);
    let sprung = lauf.sprung.expect("Sprung zu den Zuordnungen der KI");
    assert_eq!(sprung.text, "2 Zuordnungen der KI ansehen");
    assert_eq!(
        (
            sprung.seite.as_str(),
            sprung.reiter.as_str(),
            sprung.monat.as_str(),
            sprung.herkunft.as_str()
        ),
        ("geld", "buchungen", "2026-11", "ki")
    );
    // Die alte Buchung ist weiter ohne Kategorie.
    assert_eq!(
        zahl(
            &h,
            PASSPHRASE,
            "SELECT COUNT(*) FROM umsatz WHERE gegenpartei = 'Alter Laden Ohnename' AND kategorie_id IS NULL"
        ),
        1
    );
    // Ein Protokolleintrag je Lauf – und kein zweiter von „Kategorien vergeben“.
    assert_eq!(
        zahl(
            &h,
            PASSPHRASE,
            "SELECT COUNT(*) FROM protokoll WHERE art = 'ki_nach_einlesen'"
        ),
        1
    );
    assert_eq!(
        zahl(
            &h,
            PASSPHRASE,
            "SELECT COUNT(*) FROM protokoll WHERE art = 'kategorie' AND quelle = 'ki'"
        ),
        0
    );
    // Danach ist nichts mehr vorgemerkt: kein zweiter Lauf.
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    // Derselbe Export noch einmal bringt nichts Neues und startet nichts.
    assert_eq!(einlesen(&h, k, NEU), 0);
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);

    // Der letzte Lauf steht unter System › KI und Automatik, mit Sprung.
    let ansicht = ki::ansicht(&h, HEUTE).unwrap().nach_einlesen;
    let letzter = ansicht.letzter.unwrap();
    assert_eq!(letzter.tag, "30.11.2026");
    assert_eq!(letzter.sprung.unwrap().text, "2 Zuordnungen der KI ansehen");
    assert_eq!(ansicht.status, "automatisch (kostenloses Modell)");
}

#[test]
fn einlesen_ueber_den_eingang_merkt_vor_und_derselbe_auszug_nicht_noch_einmal() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    lokal(&h);
    // Der Beispielhaushalt selbst hat nichts vorgemerkt.
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    let pdf = include_bytes!("daten/eingang/stadtkasse-2026-12.pdf");
    eingang::aufnehmen(&h, pdf, "stadtkasse-2026-12.pdf").unwrap();
    let vorgemerkt = zahl(
        &h,
        beispiel::PASSPHRASE,
        "SELECT COUNT(*) FROM ki_nach_einlesen",
    );
    assert!(vorgemerkt > 0);
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Starten
    );
    let attrappe = Attrappe::neu(sonstiges(&h));
    let lauf = ki::mit_anbieter(attrappe.clone(), || {
        nach_einlesen::ausfuehren(&Direkt(&h), &Still, HEUTE)
    })
    .unwrap();
    assert_eq!(lauf.buchungen as i64, vorgemerkt);
    assert!(attrappe.kategorie_auftraege().len() <= 1);
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    eingang::aufnehmen(&h, pdf, "Kopie von stadtkasse.pdf").unwrap();
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
}

#[test]
fn nur_fragen_bei_einem_anbieter_mit_kosten_erst_die_antwort_startet() {
    let (_d, h) = haushalt();
    mit_kosten(&h);
    let k = konto(&h);
    assert_eq!(
        nach_einlesen::modus(&h).unwrap(),
        nach_einlesen::Modus::Fragen
    );
    einlesen(&h, k, NEU);
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Gefragt
    );
    let a = offene_aufgabe(&h).expect("Aufgabe in „Zu erledigen“");
    assert_eq!(a.titel, "Die KI kann 2 neue Buchungen einordnen – starten?");
    assert!(
        a.text
            .contains("Geschätzte Kosten für die Kategorien: höchstens"),
        "{}",
        a.text
    );
    assert_eq!(
        a.antworten
            .iter()
            .map(|x| x.text.as_str())
            .collect::<Vec<_>>(),
        ["Jetzt einordnen", "Nicht einordnen"]
    );
    // Noch einmal prüfen fragt nicht doppelt.
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Gefragt
    );
    assert_eq!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .filter(|x| x.art == nach_einlesen::ART)
            .count(),
        1
    );

    aufgaben::beantworten(
        &h,
        a.id,
        Some(nach_einlesen::STARTEN),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Starten
    );
    let attrappe = Attrappe::neu(sonstiges(&h));
    let lauf = ki::mit_anbieter(attrappe.clone(), || {
        nach_einlesen::ausfuehren(&Direkt(&h), &Still, HEUTE)
    })
    .unwrap();
    assert_eq!(attrappe.kategorie_auftraege().len(), 1);
    assert_eq!(lauf.ki_zuordnungen, 2);
    assert!(offene_aufgabe(&h).is_none());
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);

    // „Nicht einordnen“: nichts geht an die KI, die Buchungen bleiben ohne Kategorie.
    einlesen(
        &h,
        k,
        &[("Gartenfreunde Am Bach e.V.", "Beitrag 2026", -3600)],
    );
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Gefragt
    );
    let a = offene_aufgabe(&h).unwrap();
    assert_eq!(a.titel, "Die KI kann 1 neue Buchung einordnen – starten?");
    aufgaben::beantworten(
        &h,
        a.id,
        Some(nach_einlesen::VERWERFEN),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    assert_eq!(
        zahl(&h, PASSPHRASE, "SELECT COUNT(*) FROM ki_nach_einlesen"),
        0
    );
}

#[test]
fn das_budget_gilt_auch_nach_dem_einlesen() {
    let (_d, h) = haushalt();
    mit_kosten(&h);
    ki::einstellung_setzen(&h, nach_einlesen::EINSTELLUNG, "automatisch").unwrap();
    ki::einstellung_setzen(&h, "ki.monatsbudget_cent", "0").unwrap();
    let k = konto(&h);
    einlesen(&h, k, NEU);
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Starten
    );
    let attrappe = Attrappe::neu(sonstiges(&h));
    let lauf = ki::mit_anbieter(attrappe.clone(), || {
        nach_einlesen::ausfuehren(&Direkt(&h), &Still, HEUTE)
    })
    .unwrap();
    assert!(
        attrappe.gefragt.borrow().is_empty(),
        "über dem Budget gesendet"
    );
    assert_eq!(lauf.ende.ton, "achtung");
    assert!(
        lauf.ende.text.contains("Monatsbudget"),
        "{}",
        lauf.ende.text
    );
    assert!(lauf.sprung.is_none());
    assert_eq!(
        zahl(
            &h,
            PASSPHRASE,
            "SELECT COUNT(*) FROM umsatz WHERE kategorie_id IS NULL"
        ),
        2
    );
}

#[test]
fn abbrechen_haelt_den_lauf_an_und_der_rest_bleibt_ohne_ki() {
    let (_d, h) = haushalt();
    lokal(&h);
    ki::einstellung_setzen(&h, "ki.stapel_gruppen", "1").unwrap();
    let k = konto(&h);
    einlesen(
        &h,
        k,
        &[
            ("Musikschule Klangvoll", "Unterricht", -6500),
            ("Copyshop Druckpunkt", "Kartenzahlung", -790),
            ("Handwerkerhof Schulz", "Rechnung 2026-118", -18900),
        ],
    );
    assert_eq!(
        nach_einlesen::pruefen(&h, HEUTE).unwrap(),
        Pruefung::Starten
    );
    let abbrechen = Rc::new(Cell::new(false));
    let attrappe = Rc::new(Attrappe {
        kategorie: sonstiges(&h),
        gefragt: RefCell::default(),
        nach_erster: Some(abbrechen.clone()),
    });
    let lauf = ki::mit_anbieter(attrappe.clone(), || {
        nach_einlesen::ausfuehren(&Direkt(&h), &Abbruch(abbrechen.clone()), HEUTE)
    })
    .unwrap();
    assert_eq!(attrappe.gefragt.borrow().len(), 1);
    assert!(lauf.abgebrochen);
    assert_eq!(lauf.ende.ton, "achtung");
    assert!(lauf.ende.text.contains("Abgebrochen"), "{}", lauf.ende.text);
    assert_eq!(lauf.ki_zuordnungen, 1);
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    assert_eq!(
        zahl(
            &h,
            PASSPHRASE,
            "SELECT COUNT(*) FROM protokoll WHERE art = 'ki_nach_einlesen'"
        ),
        1
    );
}

#[test]
fn ohne_ki_ordnen_haendlerwissen_und_regeln_trotzdem_zu() {
    let (_d, h) = haushalt();
    let k = konto(&h);
    einlesen(&h, k, NEU);
    // Händlerwissen hat beim Buchen zugeordnet; nichts ist für die KI vorgemerkt.
    assert_eq!(
        zahl(
            &h,
            PASSPHRASE,
            "SELECT COUNT(*) FROM umsatz WHERE gegenpartei LIKE 'ARAL%' AND kategorie_herkunft = 'haendler'"
        ),
        1
    );
    assert_eq!(
        zahl(&h, PASSPHRASE, "SELECT COUNT(*) FROM ki_nach_einlesen"),
        0
    );
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    assert_eq!(
        ki::ansicht(&h, HEUTE).unwrap().nach_einlesen.status,
        "KI aus"
    );

    // „Aus“: auch mit bereiter KI wird nichts vorgemerkt.
    lokal(&h);
    ki::einstellung_setzen(&h, nach_einlesen::EINSTELLUNG, "aus").unwrap();
    assert_eq!(
        einstellungen::lesen(&h, nach_einlesen::EINSTELLUNG).unwrap(),
        "aus"
    );
    einlesen(
        &h,
        k,
        &[("Gartenfreunde Am Bach e.V.", "Beitrag 2026", -3600)],
    );
    assert_eq!(
        zahl(&h, PASSPHRASE, "SELECT COUNT(*) FROM ki_nach_einlesen"),
        0
    );
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    assert!(ki::einstellung_setzen(&h, nach_einlesen::EINSTELLUNG, "manchmal").is_err());
}

#[test]
fn ki_ausgeschaltet_nach_dem_vormerken_vergisst_die_vormerkung() {
    let (_d, h) = haushalt();
    lokal(&h);
    let k = konto(&h);
    einlesen(&h, k, NEU);
    ki::einstellung_setzen(&h, "ki.aktiv", "nein").unwrap();
    assert_eq!(nach_einlesen::pruefen(&h, HEUTE).unwrap(), Pruefung::Nichts);
    assert_eq!(
        zahl(&h, PASSPHRASE, "SELECT COUNT(*) FROM ki_nach_einlesen"),
        0
    );
}
