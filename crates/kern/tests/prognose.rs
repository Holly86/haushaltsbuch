//! AP5 · Liquidität: Vorschau, frei bis zum nächsten Eingang, niedrigster Stand, Engpass.
//! Abnahmefälle 8, 9, 12 und 20 aus der Anforderungsdatei (Teil F5). Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{buchen, giro, haushalt, konto};
use kern::buchungen::KontoArt;
use kern::plan::kalender::Monat;
use kern::plan::{self, Art, NeuerPlanposten, Rhythmus, Richtung};
use kern::prognose::{self, Herkunft, Linie};
use kern::{Cent, Haushalt, aufgaben, beispiel, einstellungen, rechnen};
use time::Duration;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn posten(name: &str, konto: i64, richtung: Richtung, cent: i64, tag: u8) -> NeuerPlanposten {
    NeuerPlanposten::monatlich(
        name,
        konto,
        richtung,
        Cent::new(cent),
        tag,
        date!(2026 - 01 - 01),
    )
}

fn gehalt(h: &Haushalt, konto: i64, cent: i64, tag: u8) -> i64 {
    plan::posten_anlegen(
        h,
        &NeuerPlanposten {
            gehalt: true,
            suchtext: "Arbeitgeber".into(),
            ..posten("Gehalt", konto, Richtung::Einnahme, cent, tag)
        },
    )
    .unwrap()
}

fn einmalig(
    h: &Haushalt,
    name: &str,
    konto: i64,
    richtung: Richtung,
    cent: i64,
    tag: time::Date,
) -> i64 {
    plan::posten_anlegen(
        h,
        &NeuerPlanposten {
            rhythmus: Rhythmus::Einmalig,
            ab: tag,
            ..posten(name, konto, richtung, cent, tag.day())
        },
    )
    .unwrap()
}

fn beispielhaushalt() -> (tempfile::TempDir, Haushalt) {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    (dir, h)
}

fn summe(k: &rechnen::Kennzahl) -> i64 {
    k.rechenweg.iter().map(|z| z.betrag.cent).sum()
}

/// Abnahmefall 20: Der Startwert der Vorschau ist der Kontostand von Start und Konten – dieselbe Kennzahl.
#[test]
fn fall_20_startwert_der_vorschau_ist_der_kontostand() {
    let (_d, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let p = prognose::erstellen(&h, heute).unwrap();
    let konten = kern::ansicht::konten(&h, heute).unwrap();
    let start = kern::ansicht::start(&h, heute).unwrap();
    let ansicht = prognose::ansicht::liquiditaet(&h, heute).unwrap();
    assert_eq!(p.konten.len(), konten.konten.len());
    for zeile in &konten.konten {
        let direkt = rechnen::kontostand(&h, zeile.id, heute).unwrap();
        let verlauf = p.konto(zeile.id).unwrap();
        assert_eq!(verlauf.start, direkt, "{}", zeile.name);
        assert_eq!(verlauf.start.betrag, zeile.stand);
        assert_eq!(verlauf.start.schluessel, zeile.stand_schluessel);
        // In der Ansicht: Überblick je Konto und der Bereich des Kontos zeigen dieselbe Zahl unter demselben Namen.
        let ueberblick = ansicht
            .konten
            .iter()
            .find(|k| k.konto_id == zeile.id)
            .unwrap();
        assert_eq!(ueberblick.heute, zeile.stand);
        assert_eq!(ueberblick.heute_schluessel, zeile.stand_schluessel);
        let bereich = ansicht
            .bereiche
            .iter()
            .find(|b| b.kennung == format!("konto:{}", zeile.id))
            .unwrap();
        assert_eq!(bereich.heute.betrag, zeile.stand);
        assert_eq!(bereich.heute.schluessel, zeile.stand_schluessel);
        assert_eq!(bereich.niedrigster.betrag, ueberblick.niedrigster);
        assert_eq!(
            bereich.niedrigster.schluessel,
            ueberblick.niedrigster_schluessel
        );
    }
    // Summe der Haushaltskonten heute = Summe ihrer Kontostände (im Beispiel alle Konten).
    assert_eq!(p.start(None).als_cent(), konten.summe.betrag.cent);
    assert_eq!(
        summe(&ansicht.bereiche[0].heute),
        ansicht.bereiche[0].heute.betrag.cent
    );
    // „Frei bis zum nächsten Eingang“ auf dem Start = in der Vorschau = Rechenstelle.
    let auf_start = start
        .kennzahlen
        .iter()
        .find(|k| k.schluessel == "frei_bis_eingang")
        .expect("Kennzahl auf dem Start");
    let direkt = prognose::frei_bis_eingang(&p, None).kennzahl;
    assert_eq!(*auf_start, direkt);
    assert_eq!(ansicht.bereiche[0].frei, direkt);
    // Schritt 2 (P1): 4.359,21 € abzüglich 3.702,80 € in Rücklagen (Stand 14.12.) = 656,41 €.
    assert_eq!(auf_start.betrag.text, "656,41 €");
    assert_eq!(
        auf_start.untertitel.as_deref(),
        Some("bis Gehalt Lena am 15.12. · am wenigsten frei am 14.12.")
    );
    // Der Rechenweg geht auf.
    for b in &ansicht.bereiche {
        assert_eq!(summe(&b.frei), b.frei.betrag.cent, "frei {}", b.titel);
        assert_eq!(
            summe(&b.niedrigster),
            b.niedrigster.betrag.cent,
            "niedrigster {}",
            b.titel
        );
    }
}

/// Abnahmefall 8: Der gebuchte Gehaltseingang ersetzt die Erwartung in beiden Linien (100 % und 90 %).
#[test]
fn fall_8_gehaltseingang_ersetzt_beide_erwartungen() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100000);
    let id = gehalt(&t.h, k, 300000, 27);
    let heute = date!(2026 - 11 - 20);
    let ende_monat = date!(2026 - 11 - 30);

    let p = prognose::erstellen(&t.h, heute).unwrap();
    assert_eq!(p.prozent, 90);
    assert_eq!(
        p.stand_am(Some(k), date!(2026 - 11 - 26), Linie::Real)
            .unwrap()
            .als_cent(),
        100000
    );
    assert_eq!(
        p.stand_am(Some(k), ende_monat, Linie::Real)
            .unwrap()
            .als_cent(),
        400000
    );
    assert_eq!(
        p.stand_am(Some(k), ende_monat, Linie::Sicher)
            .unwrap()
            .als_cent(),
        370000
    );
    let erwartet: Vec<_> = p
        .ereignisse
        .iter()
        .filter(|e| e.faellig == date!(2026 - 11 - 27))
        .collect();
    assert_eq!(erwartet.len(), 1);
    assert_eq!(erwartet[0].herkunft, Herkunft::Erwartet);
    assert_eq!(
        (erwartet[0].real.als_cent(), erwartet[0].sicher.als_cent()),
        (300000, 270000)
    );

    // Das Gehalt kommt zwei Tage früher und etwas höher: 3.050,00 €.
    let heute = date!(2026 - 11 - 25);
    buchen(&t.h, k, heute, 305000, "Arbeitgeber Beispiel", None);
    let p = prognose::erstellen(&t.h, heute).unwrap();
    assert_eq!(p.start(Some(k)).als_cent(), 405000);
    // Beide Linien zeigen jetzt den gebuchten Betrag – keine Erwartung für November mehr, nichts doppelt.
    assert_eq!(
        p.stand_am(Some(k), ende_monat, Linie::Real)
            .unwrap()
            .als_cent(),
        405000
    );
    assert_eq!(
        p.stand_am(Some(k), ende_monat, Linie::Sicher)
            .unwrap()
            .als_cent(),
        405000
    );
    assert!(
        p.ereignisse
            .iter()
            .all(|e| e.faellig != date!(2026 - 11 - 27))
    );
    // Das Dezembergehalt wird weiter erwartet: real voll, mit Sicherheit zu 90 %.
    let silvester = date!(2026 - 12 - 31);
    assert_eq!(
        p.stand_am(Some(k), silvester, Linie::Real)
            .unwrap()
            .als_cent(),
        705000
    );
    assert_eq!(
        p.stand_am(Some(k), silvester, Linie::Sicher)
            .unwrap()
            .als_cent(),
        675000
    );
    let _ = id;

    // Die Einstellung bestimmt den Anteil.
    einstellungen::setzen(&t.h, "rechnen.gehaelter_prozent", "80").unwrap();
    let p = prognose::erstellen(&t.h, heute).unwrap();
    assert_eq!(
        p.stand_am(Some(k), silvester, Linie::Sicher)
            .unwrap()
            .als_cent(),
        645000
    );
}

/// Feste Beträge sind in beiden Linien gleich; nur Gehälter unterscheiden sich.
#[test]
fn feste_betraege_sind_in_beiden_linien_gleich() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    plan::posten_anlegen(&t.h, &posten("Kindergeld", k, Richtung::Einnahme, 25000, 5)).unwrap();
    plan::posten_anlegen(&t.h, &posten("Miete", k, Richtung::Ausgabe, 100000, 1)).unwrap();
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    assert_eq!(
        p.verlauf(Some(k), Linie::Real),
        p.verlauf(Some(k), Linie::Sicher)
    );
    assert!(
        p.ereignisse
            .iter()
            .all(|e| e.herkunft == Herkunft::Geplant && e.real == e.sicher)
    );
}

/// Abnahmefall 9: Fällt das Gehalt auf heute und ist noch nicht gebucht, zählt es nicht als „vorher frei“.
#[test]
fn fall_9_gehalt_von_heute_zaehlt_nicht_als_vorher_frei() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 150000);
    einstellungen::setzen(&t.h, "rechnen.mindestreserve_cent", "50000").unwrap();
    gehalt(&t.h, k, 300000, 30);
    // Heute, am 30.11., geht auch noch die Versicherung ab.
    plan::posten_anlegen(
        &t.h,
        &posten("Versicherung", k, Richtung::Ausgabe, 20000, 30),
    )
    .unwrap();
    plan::posten_anlegen(&t.h, &posten("Miete", k, Richtung::Ausgabe, 100000, 1)).unwrap();

    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let frei = prognose::frei_bis_eingang(&p, None);
    assert_eq!(frei.eingang, Some((HEUTE, "Gehalt".to_string())));
    // 1.500,00 − 200,00 (Versicherung heute) − 500,00 Reserve = 800,00; das Gehalt von heute zählt nicht.
    assert_eq!(frei.tiefster.als_cent(), 130000);
    assert_eq!(frei.tiefster_am, HEUTE);
    assert_eq!(frei.kennzahl.betrag.text, "800,00 €");
    assert_eq!(summe(&frei.kennzahl), 80000, "Rechenweg geht auf");
    assert!(
        frei.kennzahl
            .untertitel
            .as_deref()
            .unwrap()
            .contains("wird heute erwartet")
    );
    assert!(
        frei.kennzahl
            .rechenweg
            .iter()
            .any(|z| z.text.contains("noch nicht da"))
    );

    // Am Vortag gerechnet: Der Eingang ist morgen, frei ist der Stand von heute (29.11.).
    let gestern = date!(2026 - 11 - 29);
    let p = prognose::erstellen(&t.h, gestern).unwrap();
    let frei = prognose::frei_bis_eingang(&p, None);
    assert_eq!(frei.eingang.as_ref().unwrap().0, HEUTE);
    assert_eq!(frei.tiefster_am, gestern);
    assert_eq!(frei.kennzahl.betrag.text, "1.000,00 €");

    // Ist das Gehalt gebucht, steckt es im Kontostand; gerechnet wird bis zum nächsten Gehalt am 30.12.
    buchen(&t.h, k, HEUTE, 300000, "Arbeitgeber Beispiel", None);
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let frei = prognose::frei_bis_eingang(&p, None);
    assert_eq!(frei.eingang.as_ref().unwrap().0, date!(2026 - 12 - 30));
    // 4.500,00 − 200,00 (heute) − 1.000,00 Miete 01.12. = 3.300,00 als tiefster Stand; − 500,00 Reserve.
    assert_eq!(frei.tiefster.als_cent(), 330000);
    assert_eq!(frei.tiefster_am, date!(2026 - 12 - 01));
    assert_eq!(frei.kennzahl.betrag.text, "2.800,00 €");
    assert_eq!(summe(&frei.kennzahl), 280000);
}

/// Der Tag des Eingangs selbst gehört nicht mehr zum Zeitraum „bis zum Eingang“.
#[test]
fn frei_bis_eingang_endet_am_tag_vor_dem_eingang() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 200000);
    einstellungen::setzen(&t.h, "rechnen.mindestreserve_cent", "0").unwrap();
    gehalt(&t.h, k, 300000, 15);
    // Am Tag des Gehalts geht die große Rate ab – sie trifft auf das Gehalt, nicht auf das Geld davor.
    plan::posten_anlegen(&t.h, &posten("Rate", k, Richtung::Ausgabe, 250000, 15)).unwrap();
    plan::posten_anlegen(&t.h, &posten("Strom", k, Richtung::Ausgabe, 10000, 14)).unwrap();
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let frei = prognose::frei_bis_eingang(&p, Some(k));
    assert_eq!(frei.eingang.as_ref().unwrap().0, date!(2026 - 12 - 15));
    assert_eq!(frei.tiefster_am, date!(2026 - 12 - 14));
    assert_eq!(frei.kennzahl.betrag.text, "1.900,00 €");
    assert_eq!(frei.kennzahl.schluessel, format!("frei_bis_eingang:{k}"));
    // Ohne jeden geplanten Eingang: kleinster Stand der nächsten 90 Tage.
    let leer = giro(&t.h, "Nebenkonto", 5000);
    let frei = prognose::frei_bis_eingang(&p, Some(leer));
    assert!(frei.eingang.is_none());
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let frei = prognose::frei_bis_eingang(&p, Some(leer));
    assert_eq!(frei.kennzahl.betrag.text, "50,00 €");
    assert!(frei.kennzahl.untertitel.unwrap().contains("kein Eingang"));
}

/// Abnahmefall 12: Jahreszahlung und Sondertilgung fallen zusammen → niedrigster Saldo mit Datum.
#[test]
fn fall_12_jahreszahlung_und_sondertilgung_niedrigster_saldo_mit_datum() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 400000);
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            gehalt: true,
            ab: date!(2026 - 12 - 01),
            ..posten("Gehalt", k, Richtung::Einnahme, 250000, 28)
        },
    )
    .unwrap();
    plan::posten_anlegen(&t.h, &posten("Miete", k, Richtung::Ausgabe, 100000, 1)).unwrap();
    // Jahresversicherung am 15.12. und Sondertilgung am 16.12.
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ab: date!(2026 - 12 - 15),
            ..posten("Jahresversicherung", k, Richtung::Ausgabe, 90000, 15)
        },
    )
    .unwrap();
    einmalig(
        &t.h,
        "Sondertilgung",
        k,
        Richtung::Ausgabe,
        200000,
        date!(2026 - 12 - 16),
    );

    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let tief = prognose::niedrigster_stand(&p, Some(k));
    // 4.000 − 1.000 (01.12.) − 900 (15.12.) − 2.000 (16.12.) = 100,00 € am 16.12.
    assert_eq!(tief.betrag.als_cent(), 10000);
    assert_eq!(tief.am, date!(2026 - 12 - 16));
    assert_eq!(tief.kennzahl.betrag.text, "100,00 €");
    assert_eq!(tief.kennzahl.untertitel.as_deref(), Some("am 16.12.2026"));
    assert_eq!(summe(&tief.kennzahl), 10000);
    assert_eq!(tief.kennzahl.schluessel, format!("niedrigster_stand:{k}"));
    // Einzeln wäre es nicht aufgefallen: Am 15.12. stehen noch 2.100,00 €.
    assert_eq!(
        p.stand_am(Some(k), date!(2026 - 12 - 15), Linie::Sicher)
            .unwrap()
            .als_cent(),
        210000
    );
    assert!(prognose::engpaesse(&p).is_empty());

    // Fällt die Sondertilgung 200 € höher aus, rutscht das Konto am 16.12. ins Minus → Engpass an diesem Tag.
    einmalig(
        &t.h,
        "Sondertilgung Zusatz",
        k,
        Richtung::Ausgabe,
        20000,
        date!(2026 - 12 - 16),
    );
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let tief = prognose::niedrigster_stand(&p, Some(k));
    assert_eq!(
        (tief.betrag.als_cent(), tief.am),
        (-10000, date!(2026 - 12 - 16))
    );
    let eng = prognose::engpaesse(&p);
    assert_eq!(eng.len(), 1);
    assert_eq!(eng[0].am, date!(2026 - 12 - 16));
    assert!(
        eng[0].vorschlag.is_none(),
        "kein anderes Konto → kein Vorschlag"
    );
}

#[test]
fn teilzahlung_nur_der_rest_bleibt_in_der_vorschau() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100000);
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            suchtext: "Handwerker".into(),
            ..posten("Handwerker", k, Richtung::Ausgabe, 30000, 3)
        },
    )
    .unwrap();
    buchen(&t.h, k, HEUTE, -10000, "Handwerker Beispiel", None);
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    // 1.000 − 100 gebucht = 900 heute; am 03.12. geht nur noch der Rest von 200 ab.
    assert_eq!(p.start(Some(k)).als_cent(), 90000);
    assert_eq!(
        p.stand_am(Some(k), date!(2026 - 12 - 03), Linie::Real)
            .unwrap()
            .als_cent(),
        70000
    );
    let dez: Vec<_> = p
        .ereignisse
        .iter()
        .filter(|e| e.faellig == date!(2026 - 12 - 03))
        .collect();
    assert_eq!(dez[0].real.als_cent(), -20000);
}

#[test]
fn budget_wird_gleichmaessig_verteilt_und_gebuchtes_verringert_den_rest() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500000);
    let lm =
        plan::kategorie_finden_oder_anlegen(&t.h, "test_lebensmittel", "Lebensmittel", "ausgabe")
            .unwrap();
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            art: Art::Budget,
            kategorie_id: Some(lm),
            ..posten("Lebensmittel", k, Richtung::Ausgabe, 60000, 31)
        },
    )
    .unwrap();
    // 20.11.: 200,00 € schon ausgegeben → Rest 400,00 € auf 10 Tage (21.–30.11.) = 40,00 € je Tag.
    let heute = date!(2026 - 11 - 20);
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 10),
        -20000,
        "Markt",
        Some("Lebensmittel"),
    );
    let p = prognose::erstellen(&t.h, heute).unwrap();
    let stand = |tag| p.stand_am(Some(k), tag, Linie::Sicher).unwrap().als_cent();
    assert_eq!(
        stand(heute),
        480000,
        "heute kommt nichts Geschätztes mehr dazu"
    );
    assert_eq!(stand(date!(2026 - 11 - 21)), 476000);
    assert_eq!(
        stand(date!(2026 - 11 - 30)),
        440000,
        "am Monatsende ist das Budget genau verbraucht"
    );
    // Dezember: 600,00 € auf 31 Tage, centgenau; Januar ebenso (Jahreswechsel).
    assert_eq!(stand(date!(2026 - 12 - 31)), 380000);
    assert_eq!(stand(date!(2027 - 01 - 31)), 320000);
    let dezember: i64 = p
        .ereignisse
        .iter()
        .filter(|e| Monat::von(e.datum) == Monat::lesen("2026-12").unwrap())
        .map(|e| e.real.als_cent())
        .sum();
    assert_eq!(dezember, -60000);
    let tagesbetraege: Vec<i64> = p
        .ereignisse
        .iter()
        .filter(|e| Monat::von(e.datum) == Monat::lesen("2026-12").unwrap())
        .map(|e| -e.real.als_cent())
        .collect();
    assert_eq!(tagesbetraege.len(), 31);
    assert!(
        tagesbetraege.iter().all(|b| *b == 1935 || *b == 1936),
        "gleichmäßig: {tagesbetraege:?}"
    );
    assert!(
        p.ereignisse
            .iter()
            .all(|e| e.herkunft == Herkunft::Geschaetzt)
    );

    // Budget überzogen: kein Rest, aber auch kein „Guthaben“.
    buchen(
        &t.h,
        k,
        date!(2026 - 11 - 19),
        -50000,
        "Großeinkauf",
        Some("Lebensmittel"),
    );
    let p = prognose::erstellen(&t.h, heute).unwrap();
    assert_eq!(
        p.stand_am(Some(k), date!(2026 - 11 - 30), Linie::Sicher)
            .unwrap()
            .als_cent(),
        430000
    );
    // Am letzten Tag des Monats bleibt für den laufenden Monat nichts zu verteilen.
    let p = prognose::erstellen(&t.h, date!(2026 - 10 - 31)).unwrap();
    assert_eq!(
        p.stand_am(Some(k), date!(2026 - 10 - 31), Linie::Sicher)
            .unwrap(),
        p.start(Some(k))
    );
}

#[test]
fn umbuchung_zwischen_haushaltskonten_aendert_die_summe_nicht() {
    let t = haushalt();
    let a = giro(&t.h, "Giro", 300000);
    let b = konto(&t.h, "Tagesgeld", KontoArt::Tagesgeld, 100000);
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            gegenkonto_id: Some(b),
            ..posten("Sparen", a, Richtung::Umbuchung, 50000, 5)
        },
    )
    .unwrap();
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let am = date!(2026 - 12 - 05);
    assert_eq!(
        p.stand_am(Some(a), am, Linie::Real).unwrap().als_cent(),
        250000
    );
    assert_eq!(
        p.stand_am(Some(b), am, Linie::Real).unwrap().als_cent(),
        150000
    );
    assert!(
        p.verlauf(None, Linie::Real)
            .iter()
            .all(|s| s.als_cent() == 400000)
    );
    // Ist der Abgang schon gebucht, der Zugang aber noch nicht, fehlt das Geld bis dahin in der Summe –
    // und wird nicht noch einmal abgezogen.
    let heute = date!(2026 - 12 - 04);
    buchen(&t.h, a, heute, -50000, "Tagesgeld", None);
    let p = prognose::erstellen(&t.h, heute).unwrap();
    assert_eq!(p.start(None).als_cent(), 350000);
    assert_eq!(
        p.stand_am(Some(a), am, Linie::Real).unwrap().als_cent(),
        250000
    );
    assert_eq!(
        p.stand_am(None, am, Linie::Real).unwrap().als_cent(),
        400000
    );
}

#[test]
fn ueberfaellige_offene_termine_zaehlen_zwei_wochen_lang_fuer_heute() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100000);
    plan::posten_anlegen(&t.h, &posten("Rate", k, Richtung::Ausgabe, 10000, 20)).unwrap();
    let rate_november = |heute| {
        let p = prognose::erstellen(&t.h, heute).unwrap();
        p.ereignisse
            .iter()
            .find(|e| e.faellig == date!(2026 - 11 - 20))
            .map(|e| e.datum)
    };
    assert_eq!(
        rate_november(date!(2026 - 11 - 19)),
        Some(date!(2026 - 11 - 20))
    );
    assert_eq!(
        rate_november(date!(2026 - 11 - 20)),
        Some(date!(2026 - 11 - 20)),
        "heute fällig"
    );
    assert_eq!(
        rate_november(date!(2026 - 11 - 25)),
        Some(date!(2026 - 11 - 25)),
        "überfällig → heute"
    );
    assert_eq!(
        rate_november(date!(2026 - 12 - 04)),
        Some(date!(2026 - 12 - 04)),
        "14 Tage: zählt noch"
    );
    assert_eq!(
        rate_november(date!(2026 - 12 - 05)),
        None,
        "nach 14 Tagen nicht mehr"
    );
    // Vorgemerkte Buchung mit späterem Datum steht noch nicht im Kontostand, aber in der Vorschau.
    buchen(&t.h, k, date!(2026 - 12 - 02), -3300, "Laden", None);
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    assert_eq!(p.start(Some(k)).als_cent(), 100000);
    let vorgemerkt = p
        .ereignisse
        .iter()
        .find(|e| e.herkunft == Herkunft::Vorgemerkt)
        .unwrap();
    assert_eq!(
        (vorgemerkt.datum, vorgemerkt.real.als_cent()),
        (date!(2026 - 12 - 02), -3300)
    );
}

#[test]
fn zwoelf_monatsendstaende_ueber_den_jahreswechsel() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100000);
    let heute = date!(2026 - 11 - 10);
    // Beide Posten beginnen morgen, damit nichts Überfälliges mitzählt.
    let ab = date!(2026 - 11 - 11);
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            gehalt: true,
            ab,
            ..posten("Gehalt", k, Richtung::Einnahme, 200000, 28)
        },
    )
    .unwrap();
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            ab,
            ..posten("Miete", k, Richtung::Ausgabe, 150000, 1)
        },
    )
    .unwrap();
    let p = prognose::erstellen(&t.h, heute).unwrap();
    let enden = p.monatsenden(Some(k));
    assert_eq!(enden.len(), 12);
    assert_eq!(enden[0].0.titel(), "November 2026");
    assert_eq!(enden[2].0.titel(), "Januar 2027");
    assert_eq!(enden[11].0.titel(), "Oktober 2027");
    assert_eq!(p.ende, date!(2027 - 10 - 31));
    // November: + Gehalt; danach je Monat +2.000 − 1.500 (real) bzw. +1.800 − 1.500 (mit Sicherheit).
    assert_eq!(
        (enden[0].1.als_cent(), enden[0].2.als_cent()),
        (300000, 280000)
    );
    assert_eq!(
        (enden[1].1.als_cent(), enden[1].2.als_cent()),
        (350000, 310000)
    );
    assert_eq!(
        (enden[11].1.als_cent(), enden[11].2.als_cent()),
        (850000, 610000)
    );
    // Februar hat 28 Tage: Der Stand am 28.02. enthält das Gehalt vom 28.
    assert_eq!(
        p.stand_am(Some(k), date!(2027 - 02 - 28), Linie::Real)
            .unwrap(),
        enden[3].1
    );
    // Die Ansicht zeigt heute + 90 Tage und 12 Monate.
    let a = prognose::ansicht::liquiditaet(&t.h, heute).unwrap();
    assert_eq!(a.bereiche[0].tage.len(), 91);
    assert_eq!(a.bereiche[0].tage[0].datum, "10.11.2026");
    assert_eq!(a.bereiche[0].tage[90].datum, "08.02.2027");
    assert_eq!(a.bereiche[0].monate.len(), 12);
    assert_eq!(a.bereiche[0].monate[1].stichtag, "31.12.2026");
    assert_eq!(a.bereiche[0].monate[1].sicher.text, "3.100,00 €");
}

#[test]
fn engpass_im_beispielhaushalt_mit_umbuchungsvorschlag_und_aufgabe() {
    let (_d, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let p = prognose::erstellen(&h, heute).unwrap();
    let eng = prognose::engpaesse(&p);
    assert_eq!(eng.len(), 1, "genau ein Engpass: {eng:?}");
    let e = &eng[0];
    assert_eq!(e.konto, "Girokonto Tom");
    assert_eq!(e.am, date!(2026 - 12 - 02));
    assert_eq!(e.stand.anzeigen(), "−146,80 €");
    assert_eq!(e.tiefster.anzeigen(), "−186,79 €");
    assert_eq!(e.tiefster_am, date!(2026 - 12 - 25));
    assert_eq!(e.titel(), "Girokonto Tom fällt am 02.12. auf −146,80 €");
    let v = e.vorschlag.as_ref().unwrap();
    // Gemeinschaftskonto und Girokonto Lena haben in der Vorschau nicht genug frei → Tagesgeld.
    assert_eq!(v.quelle, "Tagesgeld");
    assert_eq!(
        v.betrag.anzeigen(),
        "200,00 €",
        "auf volle 50 € aufgerundet"
    );
    // Engpass am Mittwoch → spätestens Dienstag, 01.12. beauftragen.
    assert_eq!(v.spaetestens, date!(2026 - 12 - 01));

    // Die Aufgabe steht in „Zu erledigen“, wichtig, mit Ein-Klick-Antworten.
    let offene = aufgaben::offene(&h).unwrap();
    let aufgabe = offene
        .iter()
        .find(|a| a.art == "plan.engpass")
        .expect("Engpass-Aufgabe");
    assert!(aufgabe.wichtig);
    assert_eq!(aufgabe.titel, e.titel());
    assert_eq!(aufgabe.faellig, Some(date!(2026 - 12 - 01)));
    assert!(
        aufgabe
            .text
            .contains("Kreditrate Auto 289,00 € (01.12.) und Kita 470,20 € (02.12.)")
    );
    assert!(
        aufgabe
            .text
            .contains("200,00 € von „Tagesgeld“ auf „Girokonto Tom“ umbuchen")
    );
    assert!(aufgabe.text.contains("spätestens Dienstag, 01.12.2026"));
    let kennungen: Vec<&str> = aufgabe
        .antworten
        .iter()
        .map(|a| a.kennung.as_str())
        .collect();
    assert_eq!(kennungen, ["umbuchung_vormerken", "anders_loesen"]);
    // Mehrfaches Prüfen legt keine zweite Aufgabe an.
    prognose::engpaesse_melden(&h, heute).unwrap();
    prognose::engpaesse_melden(&h, heute).unwrap();
    let anzahl = aufgaben::offene(&h)
        .unwrap()
        .iter()
        .filter(|a| a.art == "plan.engpass")
        .count();
    assert_eq!(anzahl, 1);

    // Ein Klick „Umbuchung vormerken“: einmaliger Planposten für beide Konten – keine echte Überweisung.
    let staende_vorher = kern::ansicht::konten(&h, heute).unwrap();
    let posten_vorher = plan::alle_posten(&h).unwrap().len();
    aufgaben::beantworten(
        &h,
        aufgabe.id,
        Some("umbuchung_vormerken"),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    prognose::engpaesse_melden(&h, heute).unwrap();
    let staende_nachher = kern::ansicht::konten(&h, heute).unwrap();
    assert_eq!(
        staende_vorher.summe.betrag, staende_nachher.summe.betrag,
        "kein Geld bewegt"
    );
    for (a, b) in staende_vorher.konten.iter().zip(&staende_nachher.konten) {
        assert_eq!(a.stand, b.stand, "{}", a.name);
    }
    let alle = plan::alle_posten(&h).unwrap();
    assert_eq!(alle.len(), posten_vorher + 1);
    let neu = alle.last().unwrap();
    assert_eq!(neu.name, "Umbuchung für Girokonto Tom");
    assert_eq!(neu.rhythmus, Rhythmus::Einmalig);
    assert_eq!(neu.richtung, Richtung::Umbuchung);
    assert_eq!(neu.betrag.als_cent(), 20000);
    assert_eq!(neu.ab, date!(2026 - 12 - 01));
    assert_eq!(neu.herkunft, "engpass");
    // Danach: kein Engpass mehr, Aufgabe erledigt, beide Konten in der Vorschau berücksichtigt.
    let p = prognose::erstellen(&h, heute).unwrap();
    assert!(prognose::engpaesse(&p).is_empty());
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.art != "plan.engpass")
    );
    let tom = p
        .konten
        .iter()
        .find(|k| k.name == "Girokonto Tom")
        .unwrap()
        .konto_id;
    let tagesgeld = p
        .konten
        .iter()
        .find(|k| k.name == "Tagesgeld")
        .unwrap()
        .konto_id;
    let am = date!(2026 - 12 - 02);
    assert_eq!(
        p.stand_am(Some(tom), am, Linie::Sicher).unwrap().anzeigen(),
        "53,20 €"
    );
    assert_eq!(
        p.stand_am(Some(tagesgeld), am, Linie::Sicher)
            .unwrap()
            .anzeigen(),
        "4.300,00 €"
    );
    // Die Summe „frei“ ändert sich durch die Umbuchung nicht.
    assert_eq!(
        prognose::frei_bis_eingang(&p, None).kennzahl.betrag.text,
        "656,41 €"
    );
}

#[test]
fn engpass_termin_beachtet_wochenende_und_feiertage_des_bundeslands() {
    let t = haushalt();
    let knapp = giro(&t.h, "Knapp", 10000);
    let _voll = giro(&t.h, "Voll", 900000);
    // Abbuchung am Donnerstag, 07.01.2027.
    einmalig(
        &t.h,
        "Rechnung",
        knapp,
        Richtung::Ausgabe,
        33000,
        date!(2027 - 01 - 07),
    );
    let heute = date!(2026 - 12 - 28);
    let vorschlag = |land: &str| {
        einstellungen::setzen(&t.h, "kalender.bundesland", land).unwrap();
        let p = prognose::erstellen(&t.h, heute).unwrap();
        let e = prognose::engpaesse(&p).remove(0);
        assert_eq!(e.am, date!(2027 - 01 - 07));
        e.vorschlag.unwrap()
    };
    let ni = vorschlag("NI");
    assert_eq!(ni.quelle, "Voll");
    assert_eq!(ni.betrag.als_cent(), 25000, "230,00 € fehlen → 250,00 €");
    assert_eq!(ni.spaetestens, date!(2027 - 01 - 06));
    // In Bayern ist der 06.01. Feiertag → einen Bankarbeitstag früher.
    assert_eq!(vorschlag("BY").spaetestens, date!(2027 - 01 - 05));

    // Liegt der späteste Termin schon hinter uns, heißt es „heute“.
    let p = prognose::erstellen(&t.h, date!(2027 - 01 - 07)).unwrap();
    let e = prognose::engpaesse(&p).remove(0);
    assert_eq!(
        e.vorschlag.as_ref().unwrap().spaetestens,
        date!(2027 - 01 - 07)
    );
    assert!(
        e.termin_text(date!(2027 - 01 - 07))
            .unwrap()
            .starts_with("spätestens heute")
    );

    // Untergrenze je Konto: schon unter 500,00 € ist es ein Engpass – ab heute, weil das Konto darunter steht.
    einstellungen::setzen(&t.h, "plan.untergrenze_je_konto_cent", "50000").unwrap();
    let p = prognose::erstellen(&t.h, heute).unwrap();
    let e = prognose::engpaesse(&p).remove(0);
    assert_eq!(e.am, heute);
    assert!(e.schon_heute);
    assert_eq!(
        e.aufgaben_schluessel(),
        format!("plan.engpass:{knapp}:laufend")
    );
    assert_eq!(
        e.vorschlag.unwrap().betrag.als_cent(),
        75000,
        "bis 500,00 € über dem tiefsten Stand −230,00 €"
    );
}

#[test]
fn engpass_aufgabe_verschwindet_wenn_der_engpass_weg_ist_und_anders_loesen_bleibt_erledigt() {
    let t = haushalt();
    let knapp = giro(&t.h, "Knapp", 10000);
    let _voll = giro(&t.h, "Voll", 900000);
    let heute = plan::heute(&t.h);
    let rechnung = einmalig(
        &t.h,
        "Rechnung",
        knapp,
        Richtung::Ausgabe,
        33000,
        heute + Duration::days(10),
    );
    let engpass_aufgaben = || -> Vec<aufgaben::Aufgabe> {
        aufgaben::offene(&t.h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art == "plan.engpass")
            .collect()
    };
    assert_eq!(
        engpass_aufgaben().len(),
        1,
        "Anlegen des Postens meldet den Engpass"
    );
    // Der Posten wird kleiner → kein Engpass → Aufgabe von selbst erledigt.
    kern::plan::blatt::betrag_aendern(
        &t.h,
        rechnung,
        Monat::von(heute + Duration::days(10)),
        "50",
        true,
    )
    .unwrap();
    assert!(engpass_aufgaben().is_empty());
    // Wieder größer → Aufgabe ist wieder da ...
    kern::plan::blatt::betrag_aendern(
        &t.h,
        rechnung,
        Monat::von(heute + Duration::days(10)),
        "330",
        true,
    )
    .unwrap();
    let offen = engpass_aufgaben();
    assert_eq!(
        offen.len(),
        0,
        "einmal erledigt bleibt erledigt, solange es derselbe Engpass ist"
    );
    // Ein Engpass an einem anderen Tag ist ein neuer Sachverhalt.
    einmalig(
        &t.h,
        "Zweite Rechnung",
        knapp,
        Richtung::Ausgabe,
        20000,
        heute + Duration::days(5),
    );
    let offen = engpass_aufgaben();
    assert_eq!(offen.len(), 1);
    // „Anders lösen“ erledigt die Aufgabe, legt nichts an und meldet denselben Engpass nicht erneut.
    let anzahl = plan::alle_posten(&t.h).unwrap().len();
    aufgaben::beantworten(
        &t.h,
        offen[0].id,
        Some("anders_loesen"),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    prognose::engpaesse_melden(&t.h, heute).unwrap();
    assert!(engpass_aufgaben().is_empty());
    assert_eq!(plan::alle_posten(&t.h).unwrap().len(), anzahl);
    // Nach dem Buchen wird neu geprüft: Geld kommt, Engpass bleibt weg; nichts stürzt ab.
    buchen(&t.h, knapp, heute, 100000, "Einzahlung", None);
    assert!(prognose::engpaesse(&prognose::erstellen(&t.h, heute).unwrap()).is_empty());
}

#[test]
fn ohne_plan_keine_erfundene_zahl() {
    let t = haushalt();
    giro(&t.h, "Giro", 100000);
    assert!(prognose::start_kennzahl(&t.h, HEUTE).unwrap().is_none());
    let start = kern::ansicht::start(&t.h, HEUTE).unwrap();
    assert_eq!(start.kennzahlen.len(), 1, "nur „Auf allen Konten“");
    let a = prognose::ansicht::liquiditaet(&t.h, HEUTE).unwrap();
    assert!(a.leer);
    assert!(a.bereiche.is_empty());
    assert!(a.hinweis.contains("Plan"));
}

#[test]
fn herkunft_jedes_werts_ist_in_der_ansicht_sichtbar() {
    let (_d, h) = beispielhaushalt();
    let a = prognose::ansicht::liquiditaet(&h, beispiel::HEUTE).unwrap();
    assert_eq!(a.sicher_titel, "Mit Sicherheit (Gehälter zu 90 %)");
    let gesamt = &a.bereiche[0];
    assert_eq!(gesamt.kennung, "gesamt");
    let zeile = |text: &str| gesamt.termine.iter().find(|t| t.text == text).unwrap();
    assert_eq!(zeile("Miete").herkunft, "geplant");
    assert_eq!(zeile("Miete").betrag.text, "−1.240,00 €");
    assert_eq!(
        zeile("Gehalt Lena").herkunft,
        "erwartet · mit Sicherheit 90 %"
    );
    assert_eq!(zeile("Gehalt Lena").betrag.text, "1.890,00 €");
    assert_eq!(
        zeile("Gehalt Lena").sicher.as_ref().unwrap().text,
        "1.701,00 €"
    );
    assert_eq!(zeile("Lebensmittel").herkunft, "geschätzt (Budget)");
    assert_eq!(zeile("Lebensmittel").datum, "01.12.–31.12.");
    assert_eq!(zeile("Lebensmittel").betrag.text, "etwa −850 €");
    // Umbuchung zwischen Haushaltskonten steht in der Summe einmal, ohne Vorzeichen.
    let sparen: Vec<_> = gesamt
        .termine
        .iter()
        .filter(|t| t.text == "Sparen")
        .collect();
    assert_eq!(sparen.len(), 1);
    assert_eq!(sparen[0].konto, "Gemeinschaftskonto → Tagesgeld");
    assert_eq!(sparen[0].betrag.text, "300,00 €");
    assert_eq!(sparen[0].herkunft, "geplant · Umbuchung");
    // Im Bereich eines Kontos steht seine Seite mit Vorzeichen.
    let tagesgeld = a.bereiche.iter().find(|b| b.titel == "Tagesgeld").unwrap();
    assert_eq!(
        tagesgeld
            .termine
            .iter()
            .find(|t| t.text == "Sparen")
            .unwrap()
            .betrag
            .text,
        "300,00 €"
    );
    let gem = a
        .bereiche
        .iter()
        .find(|b| b.titel == "Gemeinschaftskonto")
        .unwrap();
    assert_eq!(
        gem.termine
            .iter()
            .find(|t| t.text == "Sparen")
            .unwrap()
            .betrag
            .text,
        "−300,00 €"
    );
    // Diagramm: Achse umfasst alle Werte, Engpass ist am Konto markiert.
    for b in &a.bereiche {
        let d = &b.diagramm;
        for t in &b.tage {
            assert!(
                t.real.cent >= d.unten && t.real.cent <= d.oben,
                "{}",
                b.titel
            );
            assert!(
                t.sicher.cent >= d.unten && t.sicher.cent <= d.oben,
                "{}",
                b.titel
            );
        }
        assert!(
            d.achse.len() >= 2 && d.achse.len() <= 8,
            "{}: {:?}",
            b.titel,
            d.achse
        );
    }
    let tom = a
        .bereiche
        .iter()
        .find(|b| b.titel == "Girokonto Tom")
        .unwrap();
    assert_eq!(
        tom.diagramm.engpass.as_ref().unwrap().text,
        "Engpass 02.12."
    );
    assert_eq!(tom.diagramm.engpass.as_ref().unwrap().stelle, 2);
    assert_eq!(gesamt.diagramm.grenze.as_ref().unwrap().text, "1.000,00 €");
    assert_eq!(a.engpaesse.len(), 1);
    assert!(a.engpaesse[0].aufgabe_id.is_some());
    assert_eq!(
        a.konten
            .iter()
            .find(|k| k.name == "Girokonto Tom")
            .unwrap()
            .zustand,
        "engpass"
    );
}
