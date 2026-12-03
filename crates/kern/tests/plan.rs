//! AP5 · Monatsplan: Rhythmen, Ausnahmen, Plan ↔ Ist, Feiertage und Bankarbeitstage.
//! Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{buchen, giro, haushalt};
use kern::plan::abgleich::{self, Erfuellungen, Seite};
use kern::plan::blatt;
use kern::plan::kalender::{self, Monat};
use kern::plan::termine::{termin, termine};
use kern::plan::{self, Art, Ausnahme, NeuerPlanposten, Rhythmus, Richtung};
use kern::{Cent, beispiel};
use time::macros::date;

fn monat(text: &str) -> Monat {
    Monat::lesen(text).unwrap()
}

fn ausgabe(name: &str, konto: i64, cent: i64, tag: u8) -> NeuerPlanposten {
    NeuerPlanposten::monatlich(
        name,
        konto,
        Richtung::Ausgabe,
        Cent::new(cent),
        tag,
        date!(2026 - 01 - 01),
    )
}

fn tage(h: &kern::Haushalt, id: i64, von: &str, bis: &str) -> Vec<String> {
    let p = plan::posten_laden(h, id).unwrap();
    termine(&p, monat(von), monat(bis))
        .iter()
        .map(|t| kern::datum::iso(t.datum))
        .collect()
}

#[test]
fn rhythmen_ergeben_die_richtigen_termine_auch_ueber_den_jahreswechsel() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let mit = |rhythmus, ab| {
        plan::posten_anlegen(
            &t.h,
            &NeuerPlanposten {
                rhythmus,
                ab,
                ..ausgabe("Posten", k, 1000, 15)
            },
        )
        .unwrap()
    };
    let monatlich = mit(Rhythmus::Monatlich, date!(2026 - 11 - 01));
    assert_eq!(
        tage(&t.h, monatlich, "2026-10", "2027-02"),
        ["2026-11-15", "2026-12-15", "2027-01-15", "2027-02-15"]
    );
    let viertel = mit(Rhythmus::Vierteljaehrlich, date!(2026 - 11 - 01));
    assert_eq!(
        tage(&t.h, viertel, "2026-01", "2027-12"),
        [
            "2026-11-15",
            "2027-02-15",
            "2027-05-15",
            "2027-08-15",
            "2027-11-15"
        ]
    );
    let halb = mit(Rhythmus::Halbjaehrlich, date!(2026 - 08 - 01));
    assert_eq!(
        tage(&t.h, halb, "2026-01", "2027-12"),
        ["2026-08-15", "2027-02-15", "2027-08-15"]
    );
    let jahr = mit(Rhythmus::Jaehrlich, date!(2026 - 12 - 01));
    assert_eq!(
        tage(&t.h, jahr, "2026-01", "2028-12"),
        ["2026-12-15", "2027-12-15", "2028-12-15"]
    );
    // Einmalig: allein das Datum „ab“ zählt, nicht der Fälligkeitstag.
    let einmal = mit(Rhythmus::Einmalig, date!(2027 - 01 - 04));
    assert_eq!(tage(&t.h, einmal, "2026-01", "2028-12"), ["2027-01-04"]);
    assert_eq!(
        tage(&t.h, einmal, "2027-02", "2028-12"),
        Vec::<String>::new()
    );
}

#[test]
fn der_31_wird_im_februar_zum_letzten_tag_des_monats() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Ultimo", k, 1000, 31)).unwrap();
    assert_eq!(
        tage(&t.h, id, "2027-01", "2027-04"),
        ["2027-01-31", "2027-02-28", "2027-03-31", "2027-04-30"]
    );
    // Schaltjahr
    assert_eq!(tage(&t.h, id, "2028-02", "2028-02"), ["2028-02-29"]);
    let am_30 = plan::posten_anlegen(&t.h, &ausgabe("Dreißigster", k, 1000, 30)).unwrap();
    assert_eq!(
        tage(&t.h, am_30, "2027-02", "2027-03"),
        ["2027-02-28", "2027-03-30"]
    );
}

#[test]
fn ab_und_bis_begrenzen_die_termine_tage_eingeschlossen() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let id = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            ab: date!(2026 - 10 - 15),
            bis: Some(date!(2027 - 01 - 15)),
            ..ausgabe("Befristet", k, 1000, 15)
        },
    )
    .unwrap();
    // Der 15.10. und der 15.01. zählen mit (Stichtag inklusive).
    assert_eq!(
        tage(&t.h, id, "2026-01", "2027-12"),
        ["2026-10-15", "2026-11-15", "2026-12-15", "2027-01-15"]
    );
    // Beginnt „ab“ nach dem Fälligkeitstag, ist der erste Termin im Folgemonat.
    let spaeter = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            ab: date!(2026 - 10 - 16),
            ..ausgabe("Später", k, 1000, 15)
        },
    )
    .unwrap();
    assert_eq!(
        tage(&t.h, spaeter, "2026-10", "2026-12"),
        ["2026-11-15", "2026-12-15"]
    );
}

#[test]
fn betragsaenderung_ab_datum_gilt_ab_diesem_tag() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Strom", k, 9600, 21)).unwrap();
    plan::betrag_aendern_ab(&t.h, id, date!(2027 - 01 - 01), Cent::new(10400)).unwrap();
    let p = plan::posten_laden(&t.h, id).unwrap();
    let betrag = |m: &str| termin(&p, monat(m)).unwrap().betrag.als_cent();
    assert_eq!(betrag("2026-12"), 9600);
    assert_eq!(betrag("2027-01"), 10400);
    assert_eq!(betrag("2027-08"), 10400);
    // Änderung genau am Fälligkeitstag gilt schon für diesen Termin, einen Tag später noch nicht.
    plan::betrag_aendern_ab(&t.h, id, date!(2027 - 03 - 21), Cent::new(11000)).unwrap();
    plan::betrag_aendern_ab(&t.h, id, date!(2027 - 05 - 22), Cent::new(12000)).unwrap();
    let p = plan::posten_laden(&t.h, id).unwrap();
    let betrag = |m: &str| termin(&p, monat(m)).unwrap().betrag.als_cent();
    assert_eq!(betrag("2027-02"), 10400);
    assert_eq!(betrag("2027-03"), 11000);
    assert_eq!(betrag("2027-05"), 11000);
    assert_eq!(betrag("2027-06"), 12000);
}

#[test]
fn ausnahme_aendert_nur_ihren_monat_folgemonate_erst_nach_uebernahme() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Miete", k, 124000, 1)).unwrap();
    plan::betrag_nur_im_monat(&t.h, id, monat("2026-12"), Cent::new(130000)).unwrap();
    let betrag = |m: &str| {
        let p = plan::posten_laden(&t.h, id).unwrap();
        termin(&p, monat(m)).unwrap().betrag.als_cent()
    };
    assert_eq!(betrag("2026-11"), 124000);
    assert_eq!(betrag("2026-12"), 130000);
    assert_eq!(betrag("2027-01"), 124000, "Folgemonat bleibt beim Standard");
    assert_eq!(betrag("2027-12"), 124000);

    // Ausdrückliche Übernahme: ab Dezember gilt der neue Betrag, davor nicht.
    plan::ausnahme_uebernehmen(&t.h, id, monat("2026-12")).unwrap();
    assert_eq!(betrag("2026-11"), 124000);
    assert_eq!(betrag("2026-12"), 130000);
    assert_eq!(betrag("2027-01"), 130000);
    assert!(plan::posten_laden(&t.h, id).unwrap().ausnahmen.is_empty());
    // Ohne abweichenden Betrag gibt es nichts zu übernehmen.
    assert!(plan::ausnahme_uebernehmen(&t.h, id, monat("2027-03")).is_err());
}

#[test]
fn ausnahme_verschoben_und_entfaellt() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Rate", k, 30000, 28)).unwrap();
    plan::ausnahme_setzen(
        &t.h,
        id,
        &Ausnahme {
            monat: monat("2026-12"),
            entfaellt: false,
            betrag: None,
            datum: Some(date!(2027 - 01 - 04)),
        },
    )
    .unwrap();
    plan::ausnahme_setzen(
        &t.h,
        id,
        &Ausnahme {
            monat: monat("2027-02"),
            entfaellt: true,
            betrag: None,
            datum: None,
        },
    )
    .unwrap();
    let p = plan::posten_laden(&t.h, id).unwrap();
    let dez = termin(&p, monat("2026-12")).unwrap();
    // Der verschobene Termin gehört weiter zum Dezember, wird aber am 04.01. erwartet.
    assert_eq!(dez.datum, date!(2027 - 01 - 04));
    assert_eq!(dez.regulaer, date!(2026 - 12 - 28));
    assert_eq!(dez.betrag.als_cent(), 30000);
    assert_eq!(
        termin(&p, monat("2027-01")).unwrap().datum,
        date!(2027 - 01 - 28)
    );
    let feb = termin(&p, monat("2027-02")).unwrap();
    assert!(feb.entfaellt);
    assert_eq!(feb.betrag, Cent::NULL);
    assert!(!termin(&p, monat("2027-03")).unwrap().entfaellt);

    plan::ausnahme_entfernen(&t.h, id, monat("2027-02")).unwrap();
    let p = plan::posten_laden(&t.h, id).unwrap();
    assert!(!termin(&p, monat("2027-02")).unwrap().entfaellt);
    // Ausnahme für einen Monat ohne Termin geht nicht.
    let einmal = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            rhythmus: Rhythmus::Einmalig,
            ab: date!(2027 - 05 - 03),
            ..ausgabe("Einmal", k, 100, 3)
        },
    )
    .unwrap();
    assert!(plan::betrag_nur_im_monat(&t.h, einmal, monat("2027-06"), Cent::new(1)).is_err());
}

fn stand(h: &kern::Haushalt, id: i64, m: &str) -> abgleich::IstStand {
    Erfuellungen::laden(h)
        .unwrap()
        .stand(id, monat(m), Seite::Quelle)
}

#[test]
fn zahlung_erfuellt_termin_bei_gleichem_konto_richtung_betrag_und_datum() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    let anderes = giro(&t.h, "Anderes", 500000);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Miete", k, 100000, 15)).unwrap();
    let plan_betrag = Cent::new(100000);

    // Falsches Konto, falsche Richtung, zu weit weg im Betrag, zu weit weg im Datum: kein Treffer.
    buchen(
        &t.h,
        anderes,
        date!(2026 - 11 - 15),
        -100000,
        "Vermieter",
        None,
    );
    buchen(&t.h, k, date!(2026 - 11 - 15), 100000, "Vermieter", None);
    buchen(&t.h, k, date!(2026 - 11 - 15), -111000, "Vermieter", None);
    buchen(&t.h, k, date!(2026 - 11 - 15), -89000, "Vermieter", None);
    buchen(&t.h, k, date!(2026 - 11 - 23), -100000, "Vermieter", None);
    buchen(&t.h, k, date!(2026 - 11 - 07), -100000, "Vermieter", None);
    assert_eq!(stand(&t.h, id, "2026-11").anzahl, 0);
    assert_eq!(stand(&t.h, id, "2026-11").offen(plan_betrag), plan_betrag);

    // Genau am Rand: 7 Tage später, 10 % mehr → Treffer, Termin erledigt.
    buchen(&t.h, k, date!(2026 - 11 - 22), -110000, "Vermieter", None);
    let s = stand(&t.h, id, "2026-11");
    assert_eq!((s.anzahl, s.ist.als_cent()), (1, 110000));
    assert!(s.erledigt(plan_betrag));
    assert_eq!(s.offen(plan_betrag), Cent::NULL);

    // 10 % weniger, 7 Tage früher (Monatswechsel: Zahlung am 08.12. gehört zum Termin 15.12.).
    buchen(&t.h, k, date!(2026 - 12 - 08), -90000, "Vermieter", None);
    let s = stand(&t.h, id, "2026-12");
    assert_eq!(s.ist.als_cent(), 90000);
    assert_eq!(
        s.offen(plan_betrag),
        Cent::NULL,
        "innerhalb der Toleranz gilt der Termin als erledigt"
    );
}

#[test]
fn zahlung_am_monatsende_erfuellt_den_termin_am_ersten_des_folgemonats() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Miete", k, 100000, 1)).unwrap();
    // Jahreswechsel: Zahlung am 30.12.2026 für den 01.01.2027.
    buchen(&t.h, k, date!(2026 - 12 - 30), -100000, "Vermieter", None);
    assert_eq!(stand(&t.h, id, "2027-01").anzahl, 1);
    assert_eq!(stand(&t.h, id, "2026-12").anzahl, 0);
}

#[test]
fn teilzahlung_laesst_nur_den_rest_offen() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    let id = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            suchtext: "Handwerker".into(),
            ..ausgabe("Handwerker", k, 30000, 10)
        },
    )
    .unwrap();
    let plan_betrag = Cent::new(30000);
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 09),
        -10000,
        "Handwerker Beispiel",
        None,
    );
    let s = stand(&t.h, id, "2026-11");
    assert!(!s.erledigt(plan_betrag));
    assert_eq!(
        s.offen(plan_betrag).als_cent(),
        20000,
        "nur der Rest zählt weiter"
    );
    // Die zweite Zahlung über den Rest schließt den Termin.
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 12),
        -20000,
        "Handwerker Beispiel",
        None,
    );
    let s = stand(&t.h, id, "2026-11");
    assert_eq!((s.anzahl, s.ist.als_cent()), (2, 30000));
    assert!(s.erledigt(plan_betrag));
    // Eine dritte gleiche Zahlung gehört nicht mehr dazu.
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 13),
        -20000,
        "Handwerker Beispiel",
        None,
    );
    assert_eq!(stand(&t.h, id, "2026-11").anzahl, 2);

    // Ohne Erkennungstext gibt es keine automatische Teilzahlung.
    let ohne = plan::posten_anlegen(&t.h, &ausgabe("Ohne Text", k, 50000, 20)).unwrap();
    buchen(&t.h, k, date!(2026 - 11 - 20), -15000, "Irgendwer", None);
    assert_eq!(stand(&t.h, ohne, "2026-11").anzahl, 0);
}

#[test]
fn eine_zahlung_erfuellt_nichts_doppelt() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    // Zwei Posten, zu denen dieselbe Zahlung passen würde.
    let a = plan::posten_anlegen(&t.h, &ausgabe("Abo A", k, 2000, 10)).unwrap();
    let b = plan::posten_anlegen(&t.h, &ausgabe("Abo B", k, 2000, 12)).unwrap();
    let u = buchen(&t.h, k, date!(2026 - 11 - 10), -2000, "Anbieter", None);
    // Noch einmal melden (z. B. erneuter Import derselben Buchung) ändert nichts.
    kern::buchungen::nach_dem_buchen(&t.h, &[u]).unwrap();
    abgleich::abgleichen(&t.h, None).unwrap();
    let (sa, sb) = (stand(&t.h, a, "2026-11"), stand(&t.h, b, "2026-11"));
    assert_eq!(sa.anzahl + sb.anzahl, 1, "genau ein Termin ist erfüllt");
    assert_eq!(sa.anzahl, 1, "der mit dem näheren Datum");
    // Die zweite echte Zahlung erfüllt den anderen Termin.
    buchen(&t.h, k, date!(2026 - 11 - 10), -2000, "Anbieter", None);
    assert_eq!(stand(&t.h, a, "2026-11").anzahl, 1);
    assert_eq!(stand(&t.h, b, "2026-11").anzahl, 1);
}

#[test]
fn erkennungstext_und_kategorie_duerfen_nicht_widersprechen() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    let strom =
        plan::kategorie_finden_oder_anlegen(&t.h, "test_energie", "Energie", "ausgabe").unwrap();
    let mit_text = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            suchtext: "stadtwerke".into(),
            ..ausgabe("Strom", k, 9600, 21)
        },
    )
    .unwrap();
    buchen(&t.h, k, date!(2026 - 11 - 21), -9600, "Fitnessstudio", None);
    assert_eq!(stand(&t.h, mit_text, "2026-11").anzahl, 0);
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 21),
        -9600,
        "STADTWERKE Beispielstadt",
        None,
    );
    assert_eq!(stand(&t.h, mit_text, "2026-11").anzahl, 1);

    let mit_kategorie = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            kategorie_id: Some(strom),
            ..ausgabe("Gas", k, 7000, 5)
        },
    )
    .unwrap();
    buchen(
        &t.h,
        k,
        date!(2026 - 12 - 05),
        -7000,
        "Laden",
        Some("Freizeit"),
    );
    assert_eq!(
        stand(&t.h, mit_kategorie, "2026-12").anzahl,
        0,
        "andere Kategorie"
    );
    buchen(
        &t.h,
        k,
        date!(2026 - 12 - 05),
        -7000,
        "Versorger",
        Some("energie"),
    );
    assert_eq!(stand(&t.h, mit_kategorie, "2026-12").anzahl, 1);
    // Eine Buchung ganz ohne Kategorie widerspricht nicht.
    buchen(&t.h, k, date!(2027 - 01 - 05), -7000, "Versorger", None);
    assert_eq!(stand(&t.h, mit_kategorie, "2027-01").anzahl, 1);
}

#[test]
fn umbuchung_hat_zwei_seiten_die_einzeln_erfuellt_werden() {
    let t = haushalt();
    let giro_konto = giro(&t.h, "Giro", 500000);
    let spar = gemeinsam::konto(&t.h, "Tagesgeld", kern::buchungen::KontoArt::Tagesgeld, 0);
    let id = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            gegenkonto_id: Some(spar),
            ..NeuerPlanposten::monatlich(
                "Sparen",
                giro_konto,
                Richtung::Umbuchung,
                Cent::new(30000),
                27,
                date!(2026 - 01 - 01),
            )
        },
    )
    .unwrap();
    let plan_betrag = Cent::new(30000);
    buchen(
        &t.h,
        giro_konto,
        date!(2026 - 11 - 27),
        -30000,
        "Tagesgeld",
        None,
    );
    let e = Erfuellungen::laden(&t.h).unwrap();
    assert!(
        e.stand(id, monat("2026-11"), Seite::Quelle)
            .erledigt(plan_betrag)
    );
    assert!(
        !e.stand(id, monat("2026-11"), Seite::Ziel)
            .erledigt(plan_betrag)
    );
    buchen(&t.h, spar, date!(2026 - 11 - 28), 30000, "Giro", None);
    let e = Erfuellungen::laden(&t.h).unwrap();
    assert!(
        e.stand(id, monat("2026-11"), Seite::Ziel)
            .erledigt(plan_betrag)
    );
    // Im Monatsblatt steht die Umbuchung einmal, nicht doppelt.
    let b = blatt::monatsblatt(&t.h, monat("2026-11"), date!(2026 - 11 - 30)).unwrap();
    let zeile = &b.gruppen[0].zeilen[0];
    assert_eq!(b.gruppen[0].kennung, "umbuchung");
    assert_eq!(zeile.konto, "Giro → Tagesgeld");
    assert_eq!(zeile.ist.as_ref().unwrap().text, "300,00 €");
    assert_eq!(zeile.stand, "erledigt");
    // Umbuchungen sind keine Ausgabe: Es bleibt nichts „übrig“ oder fehlt.
    assert_eq!(b.uebrig_ist.cent, 0);
}

#[test]
fn budget_zaehlt_ausgaben_der_kategorie_und_nichts_doppelt() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    let lm =
        plan::kategorie_finden_oder_anlegen(&t.h, "test_lebensmittel", "Lebensmittel", "ausgabe")
            .unwrap();
    let budget = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            art: Art::Budget,
            kategorie_id: Some(lm),
            ..ausgabe("Lebensmittel", k, 60000, 31)
        },
    )
    .unwrap();
    // Fester Posten in derselben Kategorie (z. B. Gemüsekiste): Seine Zahlung zählt nicht ins Budget.
    let kiste = plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            kategorie_id: Some(lm),
            suchtext: "Gemüsekiste".into(),
            ..ausgabe("Gemüsekiste", k, 8000, 5)
        },
    )
    .unwrap();
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 05),
        -8000,
        "Gemüsekiste Hof",
        Some("Lebensmittel"),
    );
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 01),
        -12000,
        "Markt",
        Some("Lebensmittel"),
    );
    let letzte = buchen(
        &t.h,
        k,
        date!(2026 - 11 - 30),
        -3000,
        "Markt",
        Some("lebensmittel"),
    );
    buchen(
        &t.h,
        k,
        date!(2026 - 12 - 01),
        -5000,
        "Markt",
        Some("Lebensmittel"),
    );
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 10),
        -9900,
        "Kino",
        Some("Freizeit"),
    );
    // Erstattung in der Kategorie verringert den Verbrauch.
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 12),
        1000,
        "Markt Pfand",
        Some("Lebensmittel"),
    );

    let p = plan::posten_laden(&t.h, budget).unwrap();
    let ist = abgleich::budget_ist(&t.h, &p, monat("2026-11")).unwrap();
    assert_eq!(
        ist.ist.als_cent(),
        12000 + 3000 - 1000,
        "erster und letzter Tag des Monats zählen mit"
    );
    assert_eq!(ist.offen(Cent::new(60000)).als_cent(), 46000);
    assert_eq!(stand(&t.h, kiste, "2026-11").ist.als_cent(), 8000);
    assert_eq!(
        abgleich::budget_ist(&t.h, &p, monat("2026-12"))
            .unwrap()
            .ist
            .als_cent(),
        5000
    );

    let b = blatt::monatsblatt(&t.h, monat("2026-11"), date!(2026 - 11 - 30)).unwrap();
    let zeile = b
        .gruppen
        .iter()
        .flat_map(|g| &g.zeilen)
        .find(|z| z.posten_id == budget)
        .unwrap();
    assert_eq!(zeile.ist.as_ref().unwrap().text, "140,00 €");
    assert_eq!(zeile.offen.as_ref().unwrap().text, "460,00 €");
    assert_eq!(zeile.stand, "23 % verbraucht");

    // Von Hand gelöst zählt nicht mehr; von Hand zugeordnet zählt, auch aus fremder Kategorie.
    abgleich::loesen(&t.h, letzte).unwrap();
    assert_eq!(
        abgleich::budget_ist(&t.h, &p, monat("2026-11"))
            .unwrap()
            .ist
            .als_cent(),
        11000
    );
    abgleich::zuordnen(&t.h, budget, monat("2026-11"), letzte).unwrap();
    assert_eq!(
        abgleich::budget_ist(&t.h, &p, monat("2026-11"))
            .unwrap()
            .ist
            .als_cent(),
        14000
    );
    // Über dem Budget
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 20),
        -50000,
        "Großeinkauf",
        Some("Lebensmittel"),
    );
    let b = blatt::monatsblatt(&t.h, monat("2026-11"), date!(2026 - 11 - 30)).unwrap();
    let zeile = b
        .gruppen
        .iter()
        .flat_map(|g| &g.zeilen)
        .find(|z| z.posten_id == budget)
        .unwrap();
    assert_eq!(zeile.stand, "40,00 € über dem Budget");
    assert_eq!(zeile.abweichung.as_ref().unwrap().text, "+40,00 €");
    assert!(zeile.offen.is_none());
}

#[test]
fn von_hand_zuordnen_und_loesen_uebersteht_den_neuen_abgleich() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Versicherung", k, 40000, 15)).unwrap();
    let passend = buchen(&t.h, k, date!(2026 - 11 - 15), -40000, "Versicherung", None);
    let abweichend = buchen(
        &t.h,
        k,
        date!(2026 - 11 - 28),
        -25000,
        "Versicherung Nachzahlung",
        None,
    );
    assert_eq!(stand(&t.h, id, "2026-11").anzahl, 1);

    // Lösen: Der Termin ist wieder offen und bleibt es, auch wenn neu abgeglichen wird.
    abgleich::loesen(&t.h, passend).unwrap();
    abgleich::neu_abgleichen(&t.h).unwrap();
    plan::posten_aendern(&t.h, id, &ausgabe("Versicherung neu", k, 40000, 15)).unwrap();
    assert_eq!(stand(&t.h, id, "2026-11").anzahl, 0);

    // Von Hand zuordnen geht auch außerhalb der Toleranzen – als Teilzahlung.
    abgleich::zuordnen(&t.h, id, monat("2026-11"), abweichend).unwrap();
    let s = stand(&t.h, id, "2026-11");
    assert_eq!(s.ist.als_cent(), 25000);
    assert_eq!(s.offen(Cent::new(40000)).als_cent(), 15000);
    abgleich::neu_abgleichen(&t.h).unwrap();
    assert_eq!(stand(&t.h, id, "2026-11").ist.als_cent(), 25000);

    // Wieder zuordnen: jetzt reicht es für „erledigt“ (65.000 ≥ 90 % von 40.000).
    abgleich::zuordnen(&t.h, id, monat("2026-11"), passend).unwrap();
    assert!(stand(&t.h, id, "2026-11").erledigt(Cent::new(40000)));
    // Dieselbe Buchung einem anderen Monat zuordnen verschiebt sie – sie zählt nie zweimal.
    abgleich::zuordnen(&t.h, id, monat("2026-12"), passend).unwrap();
    assert_eq!(stand(&t.h, id, "2026-11").ist.als_cent(), 25000);
    assert_eq!(stand(&t.h, id, "2026-12").ist.als_cent(), 40000);

    // Falsche Richtung oder fremdes Konto lässt sich nicht zuordnen.
    let eingang = buchen(&t.h, k, date!(2026 - 11 - 15), 40000, "Erstattung", None);
    assert!(abgleich::zuordnen(&t.h, id, monat("2026-11"), eingang).is_err());
}

#[test]
fn ungueltige_planposten_werden_mit_klarem_text_abgelehnt() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let fehler = |p: NeuerPlanposten| plan::posten_anlegen(&t.h, &p).unwrap_err().to_string();
    assert!(fehler(ausgabe(" ", k, 100, 1)).contains("Namen"));
    assert!(fehler(ausgabe("X", k, -100, 1)).contains("ohne Minus"));
    assert!(fehler(ausgabe("X", k, 100, 32)).contains("zwischen 1 und 31"));
    assert!(fehler(ausgabe("X", 999, 100, 1)).contains("Konto"));
    assert!(
        fehler(NeuerPlanposten {
            richtung: Richtung::Umbuchung,
            gegenkonto_id: Some(k),
            ..ausgabe("X", k, 100, 1)
        })
        .contains("anderes Konto")
    );
    assert!(
        fehler(NeuerPlanposten {
            art: Art::Budget,
            ..ausgabe("X", k, 100, 1)
        })
        .contains("Kategorie")
    );
    assert!(
        fehler(NeuerPlanposten {
            gehalt: true,
            ..ausgabe("X", k, 100, 1)
        })
        .contains("Gehalt")
    );
    assert!(
        fehler(NeuerPlanposten {
            bis: Some(date!(2025 - 12 - 31)),
            ..ausgabe("X", k, 100, 1)
        })
        .contains("bis")
    );
    assert!(!plan::hat_plan(&t.h).unwrap());
}

#[test]
fn planbetrag_in_der_tabelle_aendern_fragt_nur_dieser_monat_oder_dauerhaft() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let id = plan::posten_anlegen(&t.h, &ausgabe("Miete", k, 124000, 1)).unwrap();
    let dez = monat("2026-12");
    let frage = blatt::betrag_frage(&t.h, id, dez, "1.300").unwrap();
    assert_eq!(frage.text, "Miete von 1.240,00 € auf 1.300,00 € ändern:");
    assert_eq!(frage.nur_monat, "Nur im Dezember");
    assert_eq!(frage.dauerhaft, "Ab Dezember dauerhaft");
    assert!(!frage.unveraendert);
    assert!(
        blatt::betrag_frage(&t.h, id, dez, "1.240,00 €")
            .unwrap()
            .unveraendert
    );
    assert!(blatt::betrag_frage(&t.h, id, dez, "viel").is_err());
    assert!(blatt::betrag_frage(&t.h, id, dez, "-5").is_err());

    let plan_im = |m: &str| {
        let b = blatt::monatsblatt(&t.h, monat(m), date!(2026 - 11 - 30)).unwrap();
        b.gruppen[0].zeilen[0].plan.text.clone()
    };
    blatt::betrag_aendern(&t.h, id, dez, "1.300", false).unwrap();
    assert_eq!(plan_im("2026-12"), "1.300,00 €");
    assert_eq!(plan_im("2027-01"), "1.240,00 €");
    blatt::betrag_aendern(&t.h, id, monat("2027-02"), "1350,50", true).unwrap();
    assert_eq!(plan_im("2027-01"), "1.240,00 €");
    assert_eq!(plan_im("2027-02"), "1.350,50 €");
    assert_eq!(plan_im("2027-09"), "1.350,50 €");
    // „Dauerhaft“ im Monat mit Ausnahme ersetzt die Ausnahme.
    blatt::betrag_aendern(&t.h, id, dez, "1.280", true).unwrap();
    assert_eq!(plan_im("2026-12"), "1.280,00 €");
    assert_eq!(plan_im("2027-01"), "1.280,00 €");
    assert_eq!(
        plan_im("2027-02"),
        "1.350,50 €",
        "spätere Änderung bleibt bestehen"
    );
}

#[test]
fn formular_speichern_liest_deutsche_schreibweise() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 0);
    let mut eingabe = blatt::PostenEingabe {
        id: None,
        name: "Kita".into(),
        konto_id: k,
        gegenkonto_id: None,
        kategorie_id: None,
        richtung: Richtung::Ausgabe,
        art: Art::Fest,
        betrag: "470,20".into(),
        rhythmus: Rhythmus::Monatlich,
        faelligkeitstag: 2,
        ab: "01.10.2026".into(),
        bis: String::new(),
        gehalt: false,
        person_id: None,
        suchtext: "Kita".into(),
    };
    let id = blatt::posten_speichern(&t.h, &eingabe).unwrap();
    let angaben = blatt::posten_angaben(&t.h, id, monat("2026-11")).unwrap();
    assert_eq!(angaben.eingabe.betrag, "470,20");
    assert_eq!(angaben.eingabe.ab, "01.10.2026");
    assert!(angaben.termin_im_monat);
    eingabe.id = Some(id);
    eingabe.betrag = "480".into();
    eingabe.bis = "31.07.2027".into();
    assert_eq!(blatt::posten_speichern(&t.h, &eingabe).unwrap(), id);
    let p = plan::posten_laden(&t.h, id).unwrap();
    assert_eq!(p.betrag.als_cent(), 48000);
    assert_eq!(p.bis, Some(date!(2027 - 07 - 31)));
    eingabe.ab = "31.02.2027".into();
    assert!(
        blatt::posten_speichern(&t.h, &eingabe)
            .unwrap_err()
            .to_string()
            .contains("Datum")
    );
    plan::posten_loeschen(&t.h, id).unwrap();
    assert!(plan::posten_laden(&t.h, id).is_err());
}

#[test]
fn feiertage_niedersachsen_und_bayern_2026_und_2027() {
    let tage = |jahr, land| -> Vec<String> {
        kalender::feiertage(jahr, land)
            .iter()
            .map(|(t, _)| kern::datum::anzeigen_kurz(*t))
            .collect()
    };
    assert_eq!(
        tage(2026, "NI"),
        [
            "01.01.", "03.04.", "06.04.", "01.05.", "14.05.", "25.05.", "03.10.", "31.10.",
            "25.12.", "26.12."
        ]
    );
    assert_eq!(
        tage(2026, "BY"),
        [
            "01.01.", "06.01.", "03.04.", "06.04.", "01.05.", "14.05.", "25.05.", "04.06.",
            "15.08.", "03.10.", "01.11.", "25.12.", "26.12."
        ]
    );
    assert_eq!(
        tage(2027, "NI"),
        [
            "01.01.", "26.03.", "29.03.", "01.05.", "06.05.", "17.05.", "03.10.", "31.10.",
            "25.12.", "26.12."
        ]
    );
    assert_eq!(
        tage(2027, "BY"),
        [
            "01.01.", "06.01.", "26.03.", "29.03.", "01.05.", "06.05.", "17.05.", "27.05.",
            "15.08.", "03.10.", "01.11.", "25.12.", "26.12."
        ]
    );
    assert_eq!(
        kalender::feiertag(date!(2026 - 10 - 31), "ni"),
        Some("Reformationstag")
    );
    assert_eq!(kalender::feiertag(date!(2026 - 10 - 31), "BY"), None);
    // Buß- und Bettag nur in Sachsen: Mittwoch vor dem 23.11.
    assert_eq!(
        kalender::feiertag(date!(2026 - 11 - 18), "SN"),
        Some("Buß- und Bettag")
    );
    assert_eq!(
        kalender::feiertag(date!(2027 - 11 - 17), "SN"),
        Some("Buß- und Bettag")
    );
    assert_eq!(kalender::feiertag(date!(2026 - 11 - 18), "NI"), None);
}

#[test]
fn bankarbeitstage_wochenende_feiertag_jahreswechsel() {
    let ja = |t, land| kalender::ist_bankarbeitstag(t, land);
    assert!(ja(date!(2026 - 11 - 30), "NI")); // Montag
    assert!(!ja(date!(2026 - 11 - 28), "NI")); // Samstag
    assert!(!ja(date!(2026 - 11 - 29), "NI")); // Sonntag
    assert!(!ja(date!(2027 - 01 - 06), "BY")); // Heilige Drei Könige
    assert!(ja(date!(2027 - 01 - 06), "NI"));
    assert!(!ja(date!(2026 - 12 - 24), "NI")); // Heiligabend: Banken arbeiten nicht
    assert!(!ja(date!(2026 - 12 - 31), "NI"));
    assert!(!ja(date!(2027 - 03 - 26), "NI")); // Karfreitag

    // Über Weihnachten: nach Mittwoch 23.12.2026 ist Montag 28.12. der nächste Bankarbeitstag.
    assert_eq!(
        kalender::naechster_bankarbeitstag(date!(2026 - 12 - 23), "NI"),
        date!(2026 - 12 - 28)
    );
    // Jahreswechsel: nach Mittwoch 30.12.2026 folgt Montag 04.01.2027 (31.12., Neujahr, Wochenende).
    assert_eq!(
        kalender::naechster_bankarbeitstag(date!(2026 - 12 - 30), "NI"),
        date!(2027 - 01 - 04)
    );

    // Spätester Auftrag, damit das Geld am Tag X da ist:
    let spaetestens = |t, land| kalender::spaetester_auftrag(t, land);
    // Mittwoch → Dienstag
    assert_eq!(
        spaetestens(date!(2026 - 12 - 02), "NI"),
        date!(2026 - 12 - 01)
    );
    // Montag → Freitag davor
    assert_eq!(
        spaetestens(date!(2026 - 12 - 07), "NI"),
        date!(2026 - 12 - 04)
    );
    // Sonntag 01.11.2026 → Donnerstag 29.10. (am Freitag beauftragt käme es erst Montag an)
    assert_eq!(
        spaetestens(date!(2026 - 11 - 01), "NI"),
        date!(2026 - 10 - 29)
    );
    // Donnerstag 07.01.2027: in Bayern ist der 06.01. Feiertag → Dienstag 05.01.; in Niedersachsen Mittwoch.
    assert_eq!(
        spaetestens(date!(2027 - 01 - 07), "BY"),
        date!(2027 - 01 - 05)
    );
    assert_eq!(
        spaetestens(date!(2027 - 01 - 07), "NI"),
        date!(2027 - 01 - 06)
    );
    // Montag 04.01.2027 → Mittwoch 30.12.2026
    assert_eq!(
        spaetestens(date!(2027 - 01 - 04), "NI"),
        date!(2026 - 12 - 30)
    );
}

fn blatt_zeile(b: &blatt::Monatsblatt, name: &str) -> blatt::Blattzeile {
    b.gruppen
        .iter()
        .flat_map(|g| &g.zeilen)
        .find(|z| z.name == name)
        .unwrap_or_else(|| panic!("Zeile {name} fehlt"))
        .clone()
}

#[test]
fn beispielhaushalt_plan_und_ist_fuer_oktober_und_november_stimmig() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;

    let okt = blatt::monatsblatt(&h, monat("2026-10"), heute).unwrap();
    let gruppen: Vec<&str> = okt.gruppen.iter().map(|g| g.kennung.as_str()).collect();
    assert_eq!(gruppen, ["einnahmen", "fest", "budget", "umbuchung"]);
    // Im Oktober ist jeder feste Posten und jede Einnahme erledigt.
    for g in okt
        .gruppen
        .iter()
        .filter(|g| g.kennung == "einnahmen" || g.kennung == "fest")
    {
        assert_eq!(g.plan, g.ist, "{}: Plan = Ist", g.titel);
        for z in &g.zeilen {
            assert_eq!(z.stand, "erledigt", "{}", z.name);
            assert!(z.offen.is_none());
        }
    }
    assert_eq!(
        blatt_zeile(&okt, "Gehalt Tom").ist.unwrap().text,
        "3.150,00 €"
    );
    assert_eq!(
        blatt_zeile(&okt, "Sportverein (jährlich)")
            .ist
            .unwrap()
            .text,
        "160,00 €"
    );
    assert_eq!(
        blatt_zeile(&okt, "Lebensmittel").ist.unwrap().text,
        "1.075,22 €"
    );
    assert_eq!(
        blatt_zeile(&okt, "Lebensmittel").stand,
        "225,22 € über dem Budget"
    );
    assert_eq!(
        blatt_zeile(&okt, "Kreditkarte ausgleichen")
            .ist
            .unwrap()
            .text,
        "402,18 €"
    );

    let nov = blatt::monatsblatt(&h, monat("2026-11"), heute).unwrap();
    assert_eq!(nov.titel, "November 2026");
    assert_eq!(
        (nov.vorher.as_str(), nov.nachher.as_str()),
        ("2026-10", "2026-12")
    );
    // Preiserhöhung Mobilfunk: 44,99 statt 39,99 → +5,00 €.
    let mobil = blatt_zeile(&nov, "Mobilfunk");
    assert_eq!(mobil.ist.unwrap().text, "44,99 €");
    assert_eq!(mobil.abweichung.unwrap().text, "+5,00 €");
    assert_eq!(mobil.zustand, "achtung");
    // Die Zeitung ist am 30.11. fällig und noch nicht gebucht.
    let zeitung = blatt_zeile(&nov, "Zeitung digital");
    assert!(zeitung.ist.is_none());
    assert_eq!(zeitung.offen.unwrap().text, "46,99 €");
    assert_eq!(zeitung.stand, "offen · heute");
    // Der jährliche Sportverein hat im November keinen Termin.
    assert!(
        nov.gruppen
            .iter()
            .flat_map(|g| &g.zeilen)
            .all(|z| z.name != "Sportverein (jährlich)")
    );
    // 92 %: die vorgemerkte Bäckerei vom 30.11. ordnet eine Regel (AP3) den Lebensmitteln zu.
    assert_eq!(blatt_zeile(&nov, "Lebensmittel").stand, "92 % verbraucht");
    assert_eq!(blatt_zeile(&nov, "Haushaltsgeld Tom").stand, "erledigt");
    // Summen: Gruppe = Summe ihrer Zeilen; übrig = Einnahmen − fest − Budgets.
    for g in &nov.gruppen {
        let plan: i64 = g.zeilen.iter().map(|z| z.plan.cent).sum();
        let ist: i64 = g
            .zeilen
            .iter()
            .filter_map(|z| z.ist.as_ref())
            .map(|i| i.cent)
            .sum();
        assert_eq!((plan, ist), (g.plan.cent, g.ist.cent), "{}", g.titel);
    }
    let summe = |k: &str| nov.gruppen.iter().find(|g| g.kennung == k).unwrap();
    assert_eq!(
        nov.uebrig_plan.cent,
        summe("einnahmen").plan.cent - summe("fest").plan.cent - summe("budget").plan.cent
    );
    assert_eq!(
        nov.uebrig_ist.cent,
        summe("einnahmen").ist.cent - summe("fest").ist.cent - summe("budget").ist.cent
    );
    assert_eq!(nov.uebrig_ist.text, "2.188,24 €"); // inkl. Bäckerei 4,80 € (Regel, s. o.)

    // Dezember: Jahreszahlung, Betragsänderung bei Lena, neuer Termin bei Tom.
    let dez = blatt::monatsblatt(&h, monat("2026-12"), heute).unwrap();
    assert_eq!(
        blatt_zeile(&dez, "Kfz-Versicherung (jährlich)").plan.text,
        "412,80 €"
    );
    assert_eq!(
        blatt_zeile(&dez, "Haushaltsgeld Lena").plan.text,
        "1.000,00 €"
    );
    assert_eq!(
        blatt_zeile(&dez, "Haushaltsgeld Tom (nach Gehalt)").faellig,
        "28."
    );
    assert_eq!(blatt_zeile(&dez, "Miete").stand, "offen · fällig 01.12.");

    // Buchungen hinter einer Zeile: genau die zugeordneten, mit Originaltext.
    let miete = blatt_zeile(&nov, "Miete");
    let hinter = blatt::buchungen(&h, miete.posten_id, monat("2026-11"), heute).unwrap();
    assert_eq!(hinter.titel, "Miete · November 2026");
    assert_eq!(hinter.zugeordnet.len(), 1);
    assert_eq!(hinter.zugeordnet[0].gegenpartei, "Hausverwaltung Beispiel");
    assert_eq!(hinter.zugeordnet[0].betrag.text, "−1.240,00 €");
    let lm = blatt_zeile(&nov, "Lebensmittel");
    let hinter = blatt::buchungen(&h, lm.posten_id, monat("2026-11"), heute).unwrap();
    assert_eq!(hinter.zugeordnet.len(), 5); // 4× REWE + Bäckerei (Regel)
    assert_eq!(hinter.ist.text, lm.ist.unwrap().text);
}

#[test]
fn beispielhaushalt_plan_aendert_keine_kontostaende_und_bucht_nichts() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let k = kern::ansicht::konten(&h, beispiel::HEUTE).unwrap();
    assert_eq!(k.summe.betrag.text, "8.111,20 €");
    assert!(plan::hat_plan(&h).unwrap());
    assert_eq!(plan::heute(&h), beispiel::HEUTE);
}

#[test]
fn erledigt_merkmal_nur_bei_genau_geplanter_buchung_ohne_ausnahme() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let okt = blatt::monatsblatt(&h, monat("2026-10"), heute).unwrap();
    // Im Oktober ist alles wie geplant gebucht: Stand „erledigt“ und Merkmal gesetzt.
    for z in okt
        .gruppen
        .iter()
        .filter(|g| g.kennung == "fest")
        .flat_map(|g| &g.zeilen)
    {
        assert_eq!(
            z.erledigt,
            z.stand == "erledigt" && !z.ausnahme,
            "{}",
            z.name
        );
    }
    assert!(blatt_zeile(&okt, "Gehalt Tom").erledigt);
    // Im laufenden November ist nicht alles erledigt; offene Zeilen tragen das Merkmal nie.
    let nov = blatt::monatsblatt(&h, monat("2026-11"), heute).unwrap();
    let alle: Vec<_> = nov.gruppen.iter().flat_map(|g| &g.zeilen).collect();
    assert!(alle.iter().any(|z| !z.erledigt));
    for z in alle {
        if z.offen.is_some() || z.stand != "erledigt" {
            assert!(!z.erledigt, "{} ist nicht erledigt", z.name);
        }
    }
}

#[test]
fn start_kachel_diesen_monat_uebrig_ist_die_zahl_aus_dem_monatsblatt() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let nov = blatt::monatsblatt(&h, monat("2026-11"), heute).unwrap();
    let (k, ueberschuss) = blatt::start_kennzahl(&h, heute)
        .unwrap()
        .expect("Plan vorhanden");
    // Eine Wahrheit: gleicher Schlüssel und gleicher Wert wie „Übrig laut Plan“ im Monatsblatt.
    assert_eq!(k.schluessel, format!("{}:plan", nov.uebrig_schluessel));
    assert_eq!(k.betrag, nov.uebrig_plan);
    assert_eq!(k, nov.plan_kennzahl);
    assert_eq!(k.titel, "Übrig laut Plan");
    // Der zweite Wert ist der Überschuss des Monatsblatts (gleicher Schlüssel wie die Auswertungen).
    assert_eq!(ueberschuss, nov.ueberschuss);
    // Rechenweg: Einnahmen − feste Ausgaben − Budgets = übrig (Umbuchungen zählen nicht).
    let summe = |kennung: &str| {
        nov.gruppen
            .iter()
            .find(|g| g.kennung == kennung)
            .map(|g| g.plan.cent)
            .unwrap_or(0)
    };
    let teile: Vec<i64> = k.rechenweg.iter().map(|z| z.betrag.cent).collect();
    assert_eq!(teile[0], summe("einnahmen"));
    assert_eq!(teile[1], -summe("fest"));
    assert_eq!(teile[2], -summe("budget"));
    assert_eq!(teile.len(), 3);
    assert_eq!(teile[0] + teile[1] + teile[2], k.betrag.cent);
}

#[test]
fn start_kachel_diesen_monat_uebrig_fehlt_ohne_plan() {
    let t = haushalt();
    assert!(
        blatt::start_kennzahl(&t.h, date!(2026 - 11 - 30))
            .unwrap()
            .is_none()
    );
}
