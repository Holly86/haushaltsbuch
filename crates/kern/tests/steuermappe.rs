//! S1 · Steuermappe: Fälle je Person und Jahr, Zahlung über die gemeinsame steuerliche Zuordnung,
//! Steuerbelege aus dem Eingang, Prüfliste, Vorschläge, Erfassungsliste. Alle Daten erfunden.

mod gemeinsam;

use gemeinsam::{buchen, giro};
use kern::buchungen;
use kern::datei::Quelle;
use kern::kategorien::{self, aufteilen::TeilEingabe};
use kern::steuermappe::{self, FallEingabe, ansicht, pruefen};
use kern::steuern::{self, NeueZuordnung, Ziel};
use kern::{Cent, Haushalt, aufgaben, beispiel, eingang, einstellungen, vorschau_daten};
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

struct Mappe {
    t: gemeinsam::Test,
    tom: i64,
    lena: i64,
    konto: i64,
}

fn mappe() -> Mappe {
    let t = gemeinsam::haushalt();
    let tom = buchungen::person_anlegen(&t.h, "Tom").unwrap();
    let lena = buchungen::person_anlegen(&t.h, "Lena").unwrap();
    let konto = giro(&t.h, "Gemeinschaftskonto", 500_000);
    Mappe {
        t,
        tom,
        lena,
        konto,
    }
}

fn eingabe(
    person: i64,
    art: &str,
    datum: &str,
    aussteller: &str,
    betrag: &str,
    rechnung: &str,
) -> FallEingabe {
    FallEingabe {
        id: None,
        person_id: person,
        jahr: String::new(),
        art: art.into(),
        datum: datum.into(),
        aussteller: aussteller.into(),
        beschreibung: String::new(),
        betrag: betrag.into(),
        rechnung: rechnung.into(),
        zahlung: "offen".into(),
    }
}

fn summe(h: &Haushalt, person: i64, art: &str) -> Option<(i64, bool)> {
    steuermappe::summen::summen(h, person, 2026)
        .unwrap()
        .into_iter()
        .find(|s| s.art.kennung == art)
        .map(|s| (s.kennzahl.betrag.cent, s.vorlaeufig()))
}

fn pruefarten(h: &Haushalt, person: i64) -> Vec<&'static str> {
    pruefen::pruefliste(h, person, 2026, HEUTE)
        .unwrap()
        .into_iter()
        .map(|p| p.art)
        .collect()
}

/// Legt ein erfundenes PDF in den Eingang und beantwortet „Was ist das?“ mit „Steuerbeleg“.
fn steuerbeleg(h: &Haushalt, zeilen: &[&str], name: &str) -> i64 {
    let pdf =
        eingang::pdf::einfaches_pdf(&zeilen.iter().map(|z| z.to_string()).collect::<Vec<_>>());
    let v = eingang::aufnehmen(h, &pdf, name).unwrap();
    let frage = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| {
            a.art == "eingang.dokumentart"
                && a.bezug.as_ref().is_some_and(|b| b.id == v.dokument_id)
        })
        .expect("Rückfrage zur Dokumentart");
    aufgaben::beantworten(h, frage.id, Some("steuer"), Quelle::Hand).unwrap();
    v.dokument_id
}

fn alle_faelle(h: &Haushalt, person: i64) -> Vec<steuermappe::Fall> {
    steuermappe::faelle(h, person, 2026).unwrap()
}

// ───────────────────────── Abnahmefälle ─────────────────────────

/// Abnahmefall 14 im Beispielhaushalt: Elektro Beispiel 480 € bleibt Ausgabe, die Mappe zählt 180 €.
#[test]
fn abnahme_14_handwerkerrechnung_480_zaehlt_180_arbeit() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let tom = steuermappe::personen(&h).unwrap()[0].id;
    let fall = alle_faelle(&h, tom)
        .into_iter()
        .find(|f| f.aussteller == "Elektro Beispiel GmbH")
        .unwrap();
    assert_eq!(fall.betrag, Some(Cent::new(18_000)));
    assert_eq!(fall.rechnung, Some(Cent::new(48_000)));
    // Die Buchung bleibt eine Ausgabe über 480 €; steuerlich zählen 180 €.
    let z = steuermappe::zahlung_von(&h, &fall).unwrap().unwrap();
    assert_eq!(z.betrag, Cent::new(-48_000));
    assert_eq!(z.zaehlt, Cent::new(18_000));
    let zuordnungen = steuern::vorhandene(&h, z.umsatz_id).unwrap();
    assert_eq!(zuordnungen.len(), 1);
    assert_eq!(zuordnungen[0].betrag, Cent::new(18_000));
    assert_eq!(summe(&h, tom, "handwerker"), Some((18_000, false)));
    // Erfassungsliste für WISO: dieselbe Zahl.
    let liste = steuermappe::erfassungsliste(&h, tom, 2026).unwrap();
    let pos = liste
        .positionen
        .iter()
        .find(|p| p.art == "handwerker")
        .unwrap();
    assert_eq!(pos.summe_cent, 18_000);
    assert_eq!(pos.summe.text, "180,00 €");
    assert_eq!(pos.formular, "Anlage Haushaltsnahe Aufwendungen");
    assert_eq!(pos.einzelposten[0].rechnung_cent, Some(48_000));
    assert_eq!(pos.einzelposten[0].umsatz_id, Some(z.umsatz_id));
    // Die Kennzahl in der Ansicht hat denselben Wert.
    let a = ansicht::steuermappe(&h, Some(tom), Some(2026), None, beispiel::HEUTE).unwrap();
    let k = a.summen.iter().find(|s| s.art == "handwerker").unwrap();
    assert_eq!(k.kennzahl.betrag.text, "180,00 €");
    assert_eq!(
        k.kennzahl.schluessel,
        format!("steuermappe:{tom}:2026:handwerker")
    );
    let rechenweg: i64 = k.kennzahl.rechenweg.iter().map(|r| r.betrag.cent).sum();
    assert_eq!(rechenweg, 18_000);
    assert!(
        k.kennzahl.rechenweg[0]
            .text
            .contains("Arbeitskosten von 480,00 €")
    );
}

/// Abnahmefall 14, ohne Angabe des Arbeitsanteils: Prüfpunkt, keine geschätzte Zahl.
#[test]
fn abnahme_14_ohne_arbeitsanteil_prueft_und_schaetzt_nicht() {
    let m = mappe();
    let h = &m.t.h;
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 11 - 24),
        -48_000,
        "Elektro Beispiel GmbH",
        None,
    );
    let id = steuermappe::fall_speichern(
        h,
        &eingabe(
            m.tom,
            "handwerker",
            "24.11.2026",
            "Elektro Beispiel GmbH",
            "",
            "",
        ),
    )
    .unwrap();
    steuermappe::zahlung_setzen(h, id, &format!("umsatz:{u}")).unwrap();
    let f = steuermappe::fall_laden(h, id).unwrap();
    assert_eq!(f.betrag, None, "kein geschätzter Betrag");
    assert_eq!(f.rechnung, Some(Cent::new(48_000)));
    // Die Buchung ist für die Mappe reserviert, zählt aber 0,00 €.
    assert_eq!(steuern::vorhandene(h, u).unwrap()[0].betrag, Cent::NULL);
    assert_eq!(summe(h, m.tom, "handwerker"), Some((0, true)));
    let punkte = pruefen::pruefliste(h, m.tom, 2026, HEUTE).unwrap();
    let p = punkte.iter().find(|p| p.art == "arbeitskosten").unwrap();
    assert_eq!(p.kurz, "Arbeitskosten fehlen");
    assert_eq!(p.ton, "achtung");
    let liste = steuermappe::erfassungsliste(h, m.tom, 2026).unwrap();
    assert!(liste.positionen[0].vorlaeufig);
    assert_eq!(liste.positionen[0].einzelposten[0].betrag_cent, None);
    assert!(!liste.vollstaendig);
    assert!(
        liste
            .offene_fragen
            .iter()
            .any(|t| t.contains("Arbeitskosten fehlen"))
    );

    // Arbeitskosten nachtragen: Zuordnung zählt jetzt 180 €.
    let mut e = ansicht::fall(h, id).unwrap().eingabe;
    e.betrag = "180,00".into();
    steuermappe::fall_speichern(h, &e).unwrap();
    assert_eq!(
        steuern::vorhandene(h, u).unwrap()[0].betrag,
        Cent::new(18_000)
    );
    assert_eq!(summe(h, m.tom, "handwerker"), Some((18_000, false)));
    assert!(!pruefarten(h, m.tom).contains(&"arbeitskosten"));
    // Mehr als die Rechnung geht nicht.
    e.betrag = "500,00".into();
    let fehler = steuermappe::fall_speichern(h, &e).unwrap_err();
    assert!(
        fehler.to_string().contains("höchstens 480,00 €"),
        "{fehler}"
    );
}

/// Abnahmefall 7 (privat): Der private Anteil 60 € einer aufgeteilten 100-€-Buchung kommt in die
/// Mappe; derselbe Teil ein zweites Mal wird mit einem verständlichen Satz abgelehnt.
#[test]
fn abnahme_07_privater_anteil_zaehlt_einmal() {
    let m = mappe();
    let h = &m.t.h;
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 06 - 10),
        -10_000,
        "Bürobedarf Beispiel",
        None,
    );
    let teil = |cent| TeilEingabe {
        betrag: Cent::new(cent),
        kategorie_id: None,
        person_id: None,
        notiz: String::new(),
    };
    kategorien::aufteilen::aufteilen(h, u, &[teil(6_000), teil(2_500), teil(1_500)]).unwrap();
    let teile = kategorien::aufteilen::teile(h, u).unwrap();
    let (privat, betrieb_a) = (teile[0].id, teile[1].id);

    let id = steuermappe::fall_speichern(
        h,
        &eingabe(
            m.tom,
            "arbeitsmittel",
            "10.06.2026",
            "Bürobedarf Beispiel",
            "",
            "",
        ),
    )
    .unwrap();
    steuermappe::zahlung_setzen(h, id, &format!("teil:{u}:{privat}")).unwrap();
    assert_eq!(
        steuermappe::fall_laden(h, id).unwrap().betrag,
        Some(Cent::new(6_000))
    );
    assert_eq!(summe(h, m.tom, "arbeitsmittel"), Some((6_000, false)));

    // Derselbe Teil noch einmal (andere Mappe): abgelehnt, Satz aus der gemeinsamen Zuordnung.
    let zweit = steuermappe::fall_speichern(
        h,
        &eingabe(m.lena, "arbeitsmittel", "10.06.2026", "", "", ""),
    )
    .unwrap();
    let fehler = steuermappe::zahlung_setzen(h, zweit, &format!("teil:{u}:{privat}")).unwrap_err();
    assert_eq!(
        fehler.to_string(),
        "Dieser Betrag zählt steuerlich schon (Steuermappe Tom 2026). Derselbe Anteil darf nur einmal zählen."
    );
    // Die ganze Buchung geht auch nicht mehr.
    assert!(steuermappe::zahlung_setzen(h, zweit, &format!("umsatz:{u}")).is_err());
    assert_eq!(steuermappe::fall_laden(h, zweit).unwrap().zahlung, "offen");
    // Der Betriebsanteil 25 € geht über dieselbe Zuordnung in einen Betrieb.
    steuern::zuordnen(
        h,
        &NeueZuordnung {
            umsatz_id: u,
            teil_id: Some(betrieb_a),
            ziel: Ziel::Betrieb,
            ziel_id: 1,
            betrag: None,
            jahr: 2026,
            art: String::new(),
            notiz: String::new(),
        },
    )
    .unwrap();
    // In der Auswahl für Lena ist nur noch der freie 15-€-Teil.
    let auswahl = ansicht::fall(h, zweit).unwrap().zahlung.auswahl;
    let von_u: Vec<_> = auswahl
        .iter()
        .filter(|w| w.wert.starts_with(&format!("teil:{u}:")))
        .collect();
    assert_eq!(von_u.len(), 1);
    assert!(von_u[0].text.contains("−15,00 €"), "{}", von_u[0].text);
}

// ───────────────────────── Fälle und Zahlung ─────────────────────────

#[test]
fn fall_ohne_bankbewegung_und_pruefliste() {
    let m = mappe();
    let h = &m.t.h;
    let mut e = eingabe(
        m.lena,
        "versicherung",
        "15.01.2027",
        "Vorsorge Beispiel a. G.",
        "624,00",
        "",
    );
    e.jahr = "2026".into();
    e.zahlung = "ohne".into();
    let id = steuermappe::fall_speichern(h, &e).unwrap();
    let f = steuermappe::fall_laden(h, id).unwrap();
    assert_eq!((f.jahr, f.zahlung.as_str()), (2026, "ohne"));
    assert_eq!(pruefarten(h, m.lena), vec!["beleg"]);
    let p = &pruefen::pruefliste(h, m.lena, 2026, HEUTE).unwrap()[0];
    assert_eq!(p.kurz, "Bescheinigung fehlt");
    steuermappe::beleg_setzen(h, id, "papier").unwrap();
    assert!(pruefarten(h, m.lena).is_empty());
    assert_eq!(ansicht::fall(h, id).unwrap().status.text, "vollständig");
    // Ungültige Eingaben mit verständlichem Satz.
    e.datum = "31.02.2026".into();
    assert!(
        steuermappe::fall_speichern(h, &e)
            .unwrap_err()
            .to_string()
            .contains("kein gültiges Datum")
    );
    e.datum = String::new();
    e.jahr = String::new();
    assert!(
        steuermappe::fall_speichern(h, &e)
            .unwrap_err()
            .to_string()
            .contains("Jahr oder das Datum")
    );
}

#[test]
fn barzahlung_beim_handwerker_ist_ein_hinweis() {
    let m = mappe();
    let h = &m.t.h;
    let mut e = eingabe(
        m.lena,
        "handwerker",
        "12.03.2026",
        "Schornsteinfeger Beispiel",
        "40,00",
        "98,50",
    );
    e.zahlung = "bar".into();
    let id = steuermappe::fall_speichern(h, &e).unwrap();
    steuermappe::beleg_setzen(h, id, "papier").unwrap();
    let punkte = pruefen::pruefliste(h, m.lena, 2026, HEUTE).unwrap();
    assert_eq!(punkte.len(), 1);
    assert_eq!(punkte[0].art, "bar");
    assert_eq!(punkte[0].ton, "info");
    assert!(punkte[0].text.contains("entscheidet das nicht"));
    // Ein Hinweis macht den Fall nicht unvollständig.
    assert_eq!(ansicht::fall(h, id).unwrap().status.ton, "gut");
}

#[test]
fn spende_bis_zur_grenze_braucht_keine_bescheinigung() {
    let m = mappe();
    let h = &m.t.h;
    let klein = buchen(
        h,
        m.konto,
        date!(2026 - 05 - 02),
        -5_000,
        "Tierheim Beispiel e. V.",
        None,
    );
    let gross = buchen(
        h,
        m.konto,
        date!(2026 - 05 - 03),
        -30_001,
        "Hilfswerk Beispiel",
        None,
    );
    let a = steuermappe::fall_speichern(h, &eingabe(m.tom, "spende", "", "", "", "")).unwrap_err();
    assert!(a.to_string().contains("Jahr oder das Datum"));
    let mut e = eingabe(m.tom, "spende", "", "", "", "");
    e.jahr = "2026".into();
    let a = steuermappe::fall_speichern(h, &e).unwrap();
    let b = steuermappe::fall_speichern(h, &e).unwrap();
    steuermappe::zahlung_setzen(h, a, &format!("umsatz:{klein}")).unwrap();
    steuermappe::zahlung_setzen(h, b, &format!("umsatz:{gross}")).unwrap();
    // Betrag, Datum und Aussteller kamen aus der Buchung.
    let fa = steuermappe::fall_laden(h, a).unwrap();
    assert_eq!(fa.betrag, Some(Cent::new(5_000)));
    assert_eq!(fa.datum, Some(date!(2026 - 05 - 02)));
    assert_eq!(fa.aussteller, "Tierheim Beispiel e. V.");
    let fehlt: Vec<_> = pruefen::pruefliste(h, m.tom, 2026, HEUTE)
        .unwrap()
        .into_iter()
        .filter(|p| p.art == "beleg")
        .map(|p| p.fall_id)
        .collect();
    assert_eq!(
        fehlt,
        vec![Some(b)],
        "nur die große Spende braucht die Bestätigung"
    );
    assert_eq!(summe(h, m.tom, "spende"), Some((35_001, false)));
    // Grenze ist eine Einstellung.
    einstellungen::setzen(h, "steuermappe.spende_kontoauszug_bis_cent", "0").unwrap();
    assert_eq!(
        pruefarten(h, m.tom)
            .iter()
            .filter(|a| **a == "beleg")
            .count(),
        2
    );
}

#[test]
fn fall_entfernen_gibt_die_buchung_frei_und_zuordnung_loesen() {
    let m = mappe();
    let h = &m.t.h;
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 04 - 01),
        -12_000,
        "Kita Beispiel",
        None,
    );
    let id = steuermappe::fall_speichern(
        h,
        &eingabe(m.tom, "kinderbetreuung", "01.04.2026", "", "", ""),
    )
    .unwrap();
    steuermappe::zahlung_setzen(h, id, &format!("umsatz:{u}")).unwrap();
    assert_eq!(steuern::vorhandene(h, u).unwrap().len(), 1);
    steuermappe::zahlung_setzen(h, id, "offen").unwrap();
    assert!(steuern::vorhandene(h, u).unwrap().is_empty());
    assert!(pruefarten(h, m.tom).contains(&"zahlung"));
    steuermappe::zahlung_setzen(h, id, &format!("umsatz:{u}")).unwrap();
    steuermappe::fall_entfernen(h, id).unwrap();
    assert!(steuern::vorhandene(h, u).unwrap().is_empty());
    assert!(alle_faelle(h, m.tom).is_empty());
    // Gelöschte Buchung: Der Fall zeigt die Lücke ehrlich.
    let id = steuermappe::fall_speichern(
        h,
        &eingabe(m.tom, "kinderbetreuung", "01.04.2026", "", "", ""),
    )
    .unwrap();
    steuermappe::zahlung_setzen(h, id, &format!("umsatz:{u}")).unwrap();
    buchungen::umsatz_entfernen(h, u).unwrap();
    let p = pruefen::pruefliste(h, m.tom, 2026, HEUTE).unwrap();
    assert!(p.iter().any(|p| p.text.contains("gibt es nicht mehr")));
}

#[test]
fn zahlung_im_anderen_jahr_ist_ein_hinweis() {
    let m = mappe();
    let h = &m.t.h;
    let u = buchen(
        h,
        m.konto,
        date!(2027 - 01 - 04),
        -9_000,
        "Elektro Beispiel",
        None,
    );
    let mut e = eingabe(
        m.tom,
        "handwerker",
        "20.12.2026",
        "Elektro Beispiel",
        "50,00",
        "90,00",
    );
    e.jahr = "2026".into();
    let id = steuermappe::fall_speichern(h, &e).unwrap();
    // Die Buchung von 2027 ist auswählbar (Zeitfenster um das Rechnungsdatum).
    let d = ansicht::fall(h, id).unwrap();
    assert_eq!(d.zahlung.vorschlaege[0].wert, format!("umsatz:{u}"));
    steuermappe::zahlung_setzen(h, id, &format!("umsatz:{u}")).unwrap();
    let p = pruefen::pruefliste(h, m.tom, 2026, HEUTE).unwrap();
    assert!(p.iter().any(|p| p.art == "jahr" && p.ton == "info"));
}

// ───────────────────────── Nach dem Buchen ─────────────────────────

#[test]
fn nach_dem_buchen_ordnet_nur_genau_diese_zahlung_still_zu() {
    let m = mappe();
    let h = &m.t.h;
    let id = steuermappe::fall_speichern(
        h,
        &eingabe(
            m.tom,
            "handwerker",
            "20.11.2026",
            "Malerbetrieb Farbenfroh",
            "150,00",
            "320,00",
        ),
    )
    .unwrap();
    // Gleicher Betrag, anderer Name: nur Rückfrage.
    let fremd = buchen(
        h,
        m.konto,
        date!(2026 - 11 - 25),
        -32_000,
        "Online-Versand Beispiel",
        None,
    );
    assert_eq!(steuermappe::fall_laden(h, id).unwrap().zahlung, "offen");
    let frage = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == "steuermappe.zahlung")
        .expect("Rückfrage zur Zahlung");
    assert!(
        frage.text.contains("Online-Versand Beispiel"),
        "{}",
        frage.text
    );
    aufgaben::beantworten(h, frage.id, Some("nein"), Quelle::Hand).unwrap();
    // Abgelehnt: kommt nicht wieder, auch nicht beim erneuten Aufruf.
    steuermappe::nach_dem_buchen(h, &[fremd]).unwrap();
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .all(|a| a.art != "steuermappe.zahlung")
    );
    assert!(ansicht::fall(h, id).unwrap().zahlung.vorschlaege.is_empty());

    // Genau diese Zahlung (Betrag, Name, Zeitfenster): still zugeordnet.
    let richtig = buchen(
        h,
        m.konto,
        date!(2026 - 11 - 28),
        -32_000,
        "Malerbetrieb Farbenfroh",
        None,
    );
    let f = steuermappe::fall_laden(h, id).unwrap();
    assert_eq!(f.zahlung, "bank");
    assert_eq!(
        steuermappe::zahlung_von(h, &f).unwrap().unwrap().umsatz_id,
        richtig
    );
    assert_eq!(f.betrag, Some(Cent::new(15_000)));
    // Mehrfach aufrufbar: nichts doppelt.
    steuermappe::nach_dem_buchen(h, &[richtig, fremd]).unwrap();
    assert_eq!(steuern::vorhandene(h, richtig).unwrap().len(), 1);
}

#[test]
fn rueckfrage_zuordnen_ordnet_zu() {
    let m = mappe();
    let h = &m.t.h;
    let id = steuermappe::fall_speichern(
        h,
        &eingabe(
            m.lena,
            "haushaltsnah",
            "01.10.2026",
            "Gartenpflege Grün",
            "50,00",
            "120,00",
        ),
    )
    .unwrap();
    // Name passt, Betrag nicht (Teilzahlung): Rückfrage, kein stilles Zuordnen.
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 10 - 15),
        -6_000,
        "Gartenpflege Grün",
        None,
    );
    assert_eq!(steuermappe::fall_laden(h, id).unwrap().zahlung, "offen");
    let frage = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == "steuermappe.zahlung")
        .unwrap();
    aufgaben::beantworten(h, frage.id, Some("zuordnen"), Quelle::Hand).unwrap();
    let f = steuermappe::fall_laden(h, id).unwrap();
    assert_eq!(f.zahlung, "bank");
    assert_eq!(
        steuermappe::zahlung_von(h, &f).unwrap().unwrap().umsatz_id,
        u
    );
    assert_eq!(f.betrag, Some(Cent::new(5_000)));
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .all(|a| a.art != "steuermappe.zahlung")
    );
}

// ───────────────────────── Eingang ─────────────────────────

#[test]
fn steuerbeleg_aus_dem_eingang_mit_eindeutiger_person() {
    let m = mappe();
    let h = &m.t.h;
    let dok = steuerbeleg(
        h,
        &[
            "Tierheim Beispielstadt e. V. · Musterweg 3 · 30000 Beispielstadt",
            "",
            "Bestätigung über Geldzuwendungen (Zuwendungsbestätigung)",
            "Name des Zuwendenden: Lena Beispiel",
            "Betrag der Zuwendung                       75,00 €",
            "Tag der Zuwendung 12.05.2026",
        ],
        "Spende Tierheim.pdf",
    );
    let faelle = alle_faelle(h, m.lena);
    assert_eq!(faelle.len(), 1);
    let f = &faelle[0];
    assert_eq!(f.art, "spende");
    assert_eq!(f.betrag, Some(Cent::new(7_500)));
    assert_eq!(f.datum, Some(date!(2026 - 05 - 12)));
    assert_eq!(f.aussteller, "Tierheim Beispielstadt e. V.");
    assert_eq!(f.dokument_id, Some(dok));
    assert_eq!(steuermappe::belege(h, f.id).unwrap()[0].dokument_id, dok);
    // Der Beleg ist da: keine Prüfpunkte.
    assert!(pruefarten(h, m.lena).is_empty());
    // Der Satz im Eingang.
    let satz = steuermappe::dokument_abgelegt(h, dok, "steuer")
        .unwrap()
        .unwrap();
    assert_eq!(
        satz,
        "In die Steuermappe Lena 2026 übernommen: Spenden und Mitgliedsbeiträge, 75,00 €."
    );
    // Mehrfach aufrufbar ohne Doppeltes; andere Arten gehen die Mappe nichts an.
    steuermappe::dokument_abgelegt(h, dok, "steuer").unwrap();
    assert_eq!(alle_faelle(h, m.lena).len(), 1);
    assert_eq!(
        steuermappe::dokument_abgelegt(h, dok, "rechnung").unwrap(),
        None
    );
}

#[test]
fn steuerbeleg_ohne_eindeutige_person_fragt_nach() {
    let m = mappe();
    let h = &m.t.h;
    let dok = steuerbeleg(
        h,
        &[
            "Malerbetrieb Farbenfroh · Musterweg 7 · 30000 Beispielstadt",
            "Rechnung vom 03.09.2026 an Tom und Lena Beispiel",
            "Arbeitskosten                           210,00 €",
            "Material                                 90,00 €",
            "Rechnungsbetrag                         300,00 €",
        ],
        "Rechnung Maler.pdf",
    );
    assert!(alle_faelle(h, m.tom).is_empty() && alle_faelle(h, m.lena).is_empty());
    let frage = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == "steuermappe.person")
        .expect("Rückfrage: für wen?");
    assert!(
        frage.text.contains("Handwerkerleistungen"),
        "{}",
        frage.text
    );
    let kennungen: Vec<_> = frage.antworten.iter().map(|a| a.kennung.as_str()).collect();
    assert_eq!(
        kennungen,
        vec![
            format!("person:{}", m.tom).as_str(),
            &format!("person:{}", m.lena),
            "kein"
        ]
    );
    // Erneut abgelegt: dieselbe Rückfrage, kein Fall.
    steuermappe::dokument_abgelegt(h, dok, "steuer").unwrap();
    assert_eq!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .filter(|a| a.art == "steuermappe.person")
            .count(),
        1
    );
    aufgaben::beantworten(
        h,
        frage.id,
        Some(&format!("person:{}", m.tom)),
        Quelle::Hand,
    )
    .unwrap();
    let f = &alle_faelle(h, m.tom)[0];
    assert_eq!(f.art, "handwerker");
    assert_eq!(f.betrag, Some(Cent::new(21_000)));
    assert_eq!(f.rechnung, Some(Cent::new(30_000)));
    steuermappe::dokument_abgelegt(h, dok, "steuer").unwrap();
    assert_eq!(alle_faelle(h, m.tom).len(), 1);
}

#[test]
fn steuerbeleg_mit_unsicheren_angaben_wird_fall_mit_luecken() {
    let m = mappe();
    let h = &m.t.h;
    steuerbeleg(
        h,
        &[
            "Schornsteinfeger Beispiel",
            "Handwerkerleistung für Tom Beispiel",
            "Gesamtbetrag 98,50 €",
        ],
        "Schornsteinfeger.pdf",
    );
    let f = &alle_faelle(h, m.tom)[0];
    assert_eq!(f.betrag, None);
    assert_eq!(f.rechnung, Some(Cent::new(9_850)));
    assert_eq!(f.datum, None);
    let arten = pruefarten(h, m.tom);
    assert!(
        arten.contains(&"datum") && arten.contains(&"arbeitskosten"),
        "{arten:?}"
    );
}

#[test]
fn steuerbeleg_findet_seine_vorhandene_zahlung() {
    let m = mappe();
    let h = &m.t.h;
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 09 - 10),
        -30_000,
        "Malerbetrieb Farbenfroh",
        None,
    );
    steuerbeleg(
        h,
        &[
            "Malerbetrieb Farbenfroh · Musterweg 7 · 30000 Beispielstadt",
            "Rechnung vom 03.09.2026 an Lena Beispiel",
            "Arbeitskosten                           210,00 €",
            "Rechnungsbetrag                         300,00 €",
        ],
        "Rechnung Maler 2.pdf",
    );
    let f = &alle_faelle(h, m.lena)[0];
    assert_eq!(f.zahlung, "bank");
    assert_eq!(
        steuermappe::zahlung_von(h, f).unwrap().unwrap().umsatz_id,
        u
    );
    assert_eq!(
        steuern::vorhandene(h, u).unwrap()[0].betrag,
        Cent::new(21_000)
    );
}

// ───────────────────────── Vorschläge und Bescheinigungen ─────────────────────────

#[test]
fn vielleicht_steuerlich_uebernehmen_oder_nicht() {
    let m = mappe();
    let h = &m.t.h;
    let spende = buchen(
        h,
        m.konto,
        date!(2026 - 03 - 01),
        -2_500,
        "Hilfswerk Beispiel",
        None,
    );
    let reparatur = buchen(
        h,
        m.konto,
        date!(2026 - 04 - 01),
        -19_000,
        "Sanitär Beispiel",
        None,
    );
    let markt = buchen(
        h,
        m.konto,
        date!(2026 - 04 - 02),
        -4_000,
        "Supermarkt",
        None,
    );
    kategorien::kategorie_setzen(
        h,
        spende,
        Some(kategorien::id_von(h, "sonstiges.spenden").unwrap()),
        false,
    )
    .unwrap();
    kategorien::kategorie_setzen(
        h,
        reparatur,
        Some(kategorien::id_von(h, "wohnen.reparatur").unwrap()),
        false,
    )
    .unwrap();
    kategorien::kategorie_setzen(
        h,
        markt,
        Some(kategorien::id_von(h, "lebensmittel.supermarkt").unwrap()),
        false,
    )
    .unwrap();
    let v = pruefen::vorschlaege(h, m.tom, 2026).unwrap();
    let ids: Vec<i64> = v.iter().map(|v| v.buchung.umsatz_id).collect();
    assert_eq!(ids, vec![spende, reparatur]);
    // Gemeinsames Konto: auch in Lenas Mappe.
    assert_eq!(pruefen::vorschlaege(h, m.lena, 2026).unwrap().len(), 2);

    // Nicht steuerlich: gemerkt, kommt nicht wieder.
    steuermappe::nicht_steuerlich(h, &format!("umsatz:{spende}")).unwrap();
    assert_eq!(pruefen::vorschlaege(h, m.tom, 2026).unwrap().len(), 1);
    // Übernehmen: Handwerker → Fall mit Arbeitskosten offen, Zahlung zugeordnet.
    let id = steuermappe::vorschlag_uebernehmen(h, reparatur, None, m.tom).unwrap();
    let f = steuermappe::fall_laden(h, id).unwrap();
    assert_eq!((f.art.as_str(), f.zahlung.as_str()), ("handwerker", "bank"));
    assert_eq!(f.betrag, None);
    assert_eq!(f.rechnung, Some(Cent::new(19_000)));
    assert!(pruefen::vorschlaege(h, m.tom, 2026).unwrap().is_empty());
    assert!(pruefen::vorschlaege(h, m.lena, 2026).unwrap().is_empty());
}

#[test]
fn erwartete_bescheinigung_fehlt() {
    let m = mappe();
    let h = &m.t.h;
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 10 - 01),
        -18_640,
        "Versicherung Muster AG",
        None,
    );
    kategorien::kategorie_setzen(
        h,
        u,
        Some(kategorien::id_von(h, "versicherungen").unwrap()),
        false,
    )
    .unwrap();
    // Im laufenden Jahr: Hinweis, die Bescheinigung kommt meist im Januar.
    let p = pruefen::pruefliste(h, m.tom, 2026, HEUTE).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!((p[0].art, p[0].ton), ("bescheinigung", "info"));
    assert!(
        p[0].text.contains("kommt meist Anfang 2027"),
        "{}",
        p[0].text
    );
    // Ein Jahr später fehlt sie wirklich.
    let p = pruefen::pruefliste(h, m.tom, 2026, date!(2027 - 03 - 01)).unwrap();
    assert_eq!(p[0].ton, "achtung");
    // Mit Fall laut Vorlage ist sie da.
    let vorlage = p[0].vorlage.clone().unwrap();
    assert_eq!(vorlage.art, "versicherung");
    let mut e = vorlage;
    e.betrag = "372,80".into();
    steuermappe::fall_speichern(h, &e).unwrap();
    assert!(
        pruefen::pruefliste(h, m.tom, 2026, date!(2027 - 03 - 01))
            .unwrap()
            .iter()
            .all(|p| p.art != "bescheinigung")
    );
    // Gemeinsames Konto: Der Fall in Toms Mappe genügt auch für Lena.
    let lena = pruefen::pruefliste(h, m.lena, 2026, HEUTE).unwrap();
    assert!(lena.iter().all(|p| p.art != "bescheinigung"));
    // „Nicht steuerlich“ für einen anderen Versicherer: kommt nicht wieder.
    let kfz = buchen(
        h,
        m.konto,
        date!(2026 - 10 - 02),
        -9_000,
        "Kfz Beispiel Versicherung",
        None,
    );
    kategorien::kategorie_setzen(
        h,
        kfz,
        Some(kategorien::id_von(h, "versicherungen.kfz").unwrap()),
        false,
    )
    .unwrap();
    let p = pruefen::pruefliste(h, m.lena, 2026, HEUTE).unwrap();
    let schluessel = p[0].nicht_steuerlich.clone().unwrap();
    steuermappe::nicht_steuerlich(h, &schluessel).unwrap();
    assert!(
        pruefen::pruefliste(h, m.lena, 2026, HEUTE)
            .unwrap()
            .is_empty()
    );
}

// ───────────────────────── Zu erledigen ─────────────────────────

#[test]
fn erinnerung_ab_januar_an_die_mappe_des_vorjahres() {
    let m = mappe();
    let h = &m.t.h;
    steuermappe::fall_speichern(
        h,
        &eingabe(
            m.tom,
            "handwerker",
            "12.03.2026",
            "Dachdecker Beispiel",
            "",
            "250,00",
        ),
    )
    .unwrap();
    // Im laufenden Jahr: keine Erinnerung.
    steuermappe::aufgaben_aktualisieren(h, HEUTE).unwrap();
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .all(|a| a.art != "steuermappe.jahr")
    );
    // Ab Januar 2027: „Steuermappe 2026 Tom: 3 Angaben fehlen“ (Arbeitskosten, Rechnung, Zahlung).
    steuermappe::aufgaben_aktualisieren(h, date!(2027 - 01 - 02)).unwrap();
    steuermappe::aufgaben_aktualisieren(h, date!(2027 - 01 - 03)).unwrap();
    let liste: Vec<_> = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == "steuermappe.jahr")
        .collect();
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].titel, "Steuermappe 2026 Tom: 3 Angaben fehlen");
    assert_eq!(liste[0].bezug.as_ref().unwrap().art, "steuermappe");
    // Alles ergänzt: erledigt sich von selbst.
    let id = alle_faelle(h, m.tom)[0].id;
    let mut e = ansicht::fall(h, id).unwrap().eingabe;
    e.betrag = "120,00".into();
    steuermappe::fall_speichern(h, &e).unwrap();
    steuermappe::beleg_setzen(h, id, "papier").unwrap();
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 03 - 20),
        -25_000,
        "Dachdecker Beispiel",
        None,
    );
    let f = steuermappe::fall_laden(h, id).unwrap();
    assert_eq!(
        steuermappe::zahlung_von(h, &f).unwrap().unwrap().umsatz_id,
        u,
        "genau diese Zahlung"
    );
    steuermappe::aufgaben_aktualisieren(h, date!(2027 - 01 - 04)).unwrap();
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .all(|a| a.art != "steuermappe.jahr")
    );
}

// ───────────────────────── Beispielhaushalt und Vorschau ─────────────────────────

#[test]
fn beispielhaushalt_hat_eine_gefuellte_mappe_mit_offenem_pruefpunkt() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let personen = steuermappe::personen(&h).unwrap();
    let (tom, lena) = (personen[0].id, personen[1].id);
    let a = ansicht::steuermappe(&h, None, None, None, beispiel::HEUTE).unwrap();
    assert_eq!((a.person_id, a.jahr), (tom, 2026));
    assert_eq!(a.titel, "Steuermappe Tom 2026");
    assert_eq!(a.faelle.len(), 2);
    assert_eq!(a.vorschlaege.len(), 2, "die Kita-Beiträge");
    assert!(
        a.vorschlaege
            .iter()
            .all(|v| v.art.contains("Kinderbetreuung"))
    );
    assert!(a.pruefliste.iter().any(|p| p.ton == "achtung"));
    let l = ansicht::steuermappe(&h, Some(lena), Some(2026), None, beispiel::HEUTE).unwrap();
    assert_eq!(l.faelle.len(), 3);
    assert!(
        l.pruefliste
            .iter()
            .any(|p| p.text.contains("Arbeitskosten fehlen"))
    );
    let summen: Vec<(&str, &str)> = l
        .summen
        .iter()
        .map(|s| (s.art.as_str(), s.kennzahl.betrag.text.as_str()))
        .collect();
    assert_eq!(
        summen,
        vec![
            // T4: kein zählender Betrag in der Position → „fehlt“, nicht „0,00 €“.
            ("handwerker", "fehlt"),
            ("spende", "50,00 €"),
            ("versicherung", "624,00 €")
        ]
    );
    assert_eq!(l.summen[0].vorlaeufig.as_deref(), Some("vorläufig"));
    // Mit Fall-Id: Person und Jahr dieses Falls.
    let fall = l.faelle[0].id;
    let ueber_fall =
        ansicht::steuermappe(&h, Some(tom), Some(2025), Some(fall), beispiel::HEUTE).unwrap();
    assert_eq!(ueber_fall.person_id, lena);
    // Keine neuen Aufgaben im Beispiel (Start bleibt, wie er ist).
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| !a.art.starts_with("steuermappe."))
    );
    // Vorschau-Daten für jede Person und jedes Jahr der Auswahl.
    let v = vorschau_daten::alle(&h, beispiel::HEUTE).unwrap();
    let mappen = v["steuermappe"].as_object().unwrap();
    assert!(
        mappen.contains_key(&format!("{tom}:2026")) && mappen.contains_key(&format!("{lena}:2025"))
    );
    assert_eq!(v["steuermappe_faelle"].as_object().unwrap().len(), 5);
}

#[test]
fn gleicher_betrag_allein_fragt_nicht_nach() {
    let m = mappe();
    let h = &m.t.h;
    steuermappe::fall_speichern(
        h,
        &eingabe(
            m.lena,
            "spende",
            "12.05.2026",
            "Tierheim Beispiel",
            "50,00",
            "",
        ),
    )
    .unwrap();
    // 50 € an jemand ganz anderen, Monate später: keine Rückfrage, nur in der Auswahl.
    let u = buchen(
        h,
        m.konto,
        date!(2026 - 10 - 20),
        -5_000,
        "Tankstelle Beispiel",
        None,
    );
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .all(|a| a.art != "steuermappe.zahlung")
    );
    let id = alle_faelle(h, m.lena)[0].id;
    let d = ansicht::fall(h, id).unwrap();
    assert!(
        d.zahlung
            .auswahl
            .iter()
            .any(|w| w.wert == format!("umsatz:{u}"))
    );
}

/// T4: Ein fehlender zählender Betrag steht als „fehlt“ da – in der Summe, im Rechenweg und in
/// der Übergabe an WISO –, nie als „0,00 €“. Die Summe bleibt „vorläufig“.
#[test]
fn t4_fehlender_betrag_heisst_fehlt_statt_null_euro() {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let lena: i64 = ansicht::steuermappe(&h, None, Some(2026), None, beispiel::HEUTE)
        .unwrap()
        .personen
        .iter()
        .find(|p| p.name == "Lena")
        .unwrap()
        .id;
    // Lenas Schornsteinfeger-Rechnung: Arbeitskosten unbekannt.
    let summen = steuermappe::summen::summen(&h, lena, 2026).unwrap();
    let s = summen
        .iter()
        .find(|s| s.art.kennung == "handwerker")
        .unwrap();
    assert!(s.vorlaeufig());
    assert_eq!(s.kennzahl.betrag.text, "fehlt");
    assert_eq!(s.kennzahl.betrag.cent, 0, "gerechnet wird mit nichts");
    assert_eq!(s.kennzahl.rechenweg.len(), 1);
    assert_eq!(s.kennzahl.rechenweg[0].betrag.text, "fehlt");
    assert!(s.kennzahl.rechenweg[0].text.ends_with("– nicht mitgezählt"));
    assert!(
        s.kennzahl
            .untertitel
            .as_deref()
            .unwrap()
            .contains("vorläufig")
    );

    // Übergabe an WISO: dieselbe Kennzahl, derselbe Text.
    let u = kern::uebergabe::ansicht(&h, Some(2026), beispiel::HEUTE).unwrap();
    let json = serde_json::to_value(&u).unwrap().to_string();
    let schluessel = steuermappe::summen::schluessel(lena, 2026, "handwerker");
    let posten = u
        .abschnitte
        .iter()
        .flat_map(|a| a.posten.iter())
        .find(|p| p.kennzahl.as_deref() == Some(schluessel.as_str()))
        .unwrap();
    assert_eq!(posten.betrag.text, "fehlt");
    assert!(posten.text.contains("vorläufig"));
    assert_eq!(posten.einzel[0].betrag.text, "fehlt");
    assert!(json.contains("\"fehlt\""));
    // … und in der Tabelle für WISO.
    let tabellen = kern::uebergabe::tabellen(&h, 2026, beispiel::HEUTE).unwrap();
    let zeilen: Vec<&Vec<String>> = tabellen
        .iter()
        .flat_map(|(_, z)| z.iter())
        .filter(|z| z.iter().any(|c| c.contains("Schornsteinfeger")))
        .collect();
    assert!(!zeilen.is_empty());
    for z in zeilen {
        assert!(z.contains(&"fehlt".to_string()), "{z:?}");
        assert!(!z.contains(&"0,00".to_string()), "{z:?}");
    }

    // Kommt ein Betrag dazu, zählt die Position: Summe aus dem, was da ist, weiter „vorläufig“
    // solange ein anderer fehlt.
    let m = steuermappe::fall_speichern(
        &h,
        &steuermappe::FallEingabe {
            id: None,
            person_id: lena,
            jahr: "2026".into(),
            art: "handwerker".into(),
            datum: "10.11.2026".into(),
            aussteller: "Malerbetrieb Beispiel".into(),
            beschreibung: "Flur gestrichen".into(),
            betrag: "120,00".into(),
            rechnung: "200,00".into(),
            zahlung: "bar".into(),
        },
    );
    m.unwrap();
    let summen = steuermappe::summen::summen(&h, lena, 2026).unwrap();
    let s = summen
        .iter()
        .find(|s| s.art.kennung == "handwerker")
        .unwrap();
    assert_eq!(s.kennzahl.betrag.text, "120,00 €");
    assert!(s.vorlaeufig());
    let texte: Vec<&str> = s
        .kennzahl
        .rechenweg
        .iter()
        .map(|z| z.betrag.text.as_str())
        .collect();
    assert!(texte.contains(&"fehlt") && texte.contains(&"120,00 €"));
}
