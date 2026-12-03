//! S2 · Betriebe mit EÜR: Abnahmefälle 5, 7, 15 und 16 aus der Anforderungsdatei (Teil F5),
//! dazu Abschreibung, Umsatzsteuer, Jahreswechsel, Kreditrate. Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{buchen, giro, haushalt};
use kern::betrieb::anlagen::{self, AnlageEingabe};
use kern::betrieb::journal::{self, PostenEingabe};
use kern::betrieb::rechnungen::{self, RechnungEingabe, Status};
use kern::betrieb::ruecklage::{self, SteuerEingabe};
use kern::betrieb::{self, BetriebEingabe, UstStatus};
use kern::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use kern::kategorien::aufteilen::{self, TeilEingabe};
use kern::plan::ruecklagen;
use kern::plan::{self, NeuerPlanposten, Rhythmus, Richtung};
use kern::{Cent, Haushalt, aufgaben, einstellungen, prognose, steuern, uebergabe};
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn betriebskonto(h: &Haushalt, name: &str, saldo: i64) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name,
            bank: "Testbank",
            art: KontoArt::Betrieb,
            besitzer: "Lena",
            zugang: Zugang::VonHand,
            haushaltskonto: false,
            anfangsdatum: date!(2026 - 01 - 01),
            anfangssaldo: Cent::new(saldo),
        },
    )
    .unwrap()
}

/// Betrieb „Grafikdesign“ von Lena mit eigenem Betriebskonto.
fn betrieb(h: &Haushalt, name: &str, konten: Vec<i64>) -> i64 {
    let person = buchungen::person_anlegen(h, "Lena").unwrap();
    betrieb::speichern(
        h,
        &BetriebEingabe {
            name: name.into(),
            person_id: person,
            taetigkeit: "Gestaltung".into(),
            steuernummer: "00/000/00017".into(),
            wj_beginn: 1,
            konten,
            ..BetriebEingabe::default()
        },
    )
    .unwrap()
}

fn forderung(h: &Haushalt, betrieb_id: i64, kunde: &str, nummer: &str, cent: i64) -> i64 {
    rechnungen::speichern(
        h,
        &RechnungEingabe {
            betrieb_id,
            richtung: "forderung".into(),
            partner: kunde.into(),
            nummer: nummer.into(),
            beschreibung: "Logo und Geschäftspapier".into(),
            rechnungsdatum: "02.11.2026".into(),
            leistungsdatum: "30.10.2026".into(),
            faellig: "16.11.2026".into(),
            betrag: Cent::new(cent).zahl(),
            ..RechnungEingabe::default()
        },
    )
    .unwrap()
}

fn euer(h: &Haushalt, betrieb_id: i64, jahr: i32) -> journal::Euer {
    journal::euer(h, &betrieb::laden(h, betrieb_id).unwrap(), jahr).unwrap()
}

fn ausgabe(betrieb_id: i64, umsatz_id: i64, zeile: &str) -> PostenEingabe {
    PostenEingabe {
        betrieb_id,
        umsatz_id: Some(umsatz_id),
        art: "ausgabe".into(),
        zeile: zeile.into(),
        ..PostenEingabe::default()
    }
}

// ── Abnahmefall 5 ────────────────────────────────────────────────────────────

#[test]
fn abnahme_05_forderung_wird_erst_mit_dem_zahlungseingang_einnahme() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let b = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let f = forderung(&t.h, b, "Agentur Nordlicht", "RE-2026-014", 100_000);

    // Die Rechnung allein ändert die EÜR nicht.
    assert_eq!(euer(&t.h, b, 2026).einnahmen, Cent::NULL);
    let offen = rechnungen::laden(&t.h, f).unwrap();
    assert_eq!(offen.status, Status::Offen);
    assert_eq!(offen.offen(), Cent::new(100_000));
    assert_eq!(offen.faellig, date!(2026 - 11 - 16));

    // Zahlungseingang einen Tag nach der Fälligkeit.
    let eingang = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 17),
        100_000,
        "Agentur Nordlicht GmbH",
        None,
    );
    let bezahlt = rechnungen::laden(&t.h, f).unwrap();
    assert_eq!(bezahlt.status, Status::Erledigt);
    assert_eq!(bezahlt.offen(), Cent::NULL);
    assert_eq!(bezahlt.zahlungen.len(), 1);
    assert_eq!(bezahlt.zahlungen[0].umsatz_id, Some(eingang));
    let e = euer(&t.h, b, 2026);
    assert_eq!(e.einnahmen, Cent::new(100_000));
    assert_eq!(e.gewinn, Cent::new(100_000));
    // Rechnungs-, Leistungs- und Zahlungsdatum stehen getrennt im Journal.
    let zeile = &journal::posten(&t.h, b, 2026).unwrap()[0];
    assert_eq!(zeile.zahlungsdatum, date!(2026 - 11 - 17));
    assert_eq!(zeile.rechnungsdatum, Some(date!(2026 - 11 - 02)));
    assert_eq!(zeile.leistungsdatum, Some(date!(2026 - 10 - 30)));
    assert_eq!(zeile.zeile, journal::EINNAHMEN_KU);
}

#[test]
fn abnahme_05_teilzahlung_laesst_den_rest_offen() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let b = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let f = forderung(&t.h, b, "Agentur Nordlicht", "RE-2026-014", 100_000);

    buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 10),
        40_000,
        "Agentur Nordlicht",
        None,
    );
    let r = rechnungen::laden(&t.h, f).unwrap();
    assert_eq!(r.status, Status::Offen);
    assert_eq!(r.offen(), Cent::new(60_000));
    assert_eq!(r.offen_kennzahl().betrag.text, "600,00 €");
    assert_eq!(euer(&t.h, b, 2026).einnahmen, Cent::new(40_000));

    buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 20),
        60_000,
        "Agentur Nordlicht",
        None,
    );
    let r = rechnungen::laden(&t.h, f).unwrap();
    assert_eq!(r.status, Status::Erledigt);
    assert_eq!(r.zahlungen.len(), 2);
    assert_eq!(euer(&t.h, b, 2026).einnahmen, Cent::new(100_000));
}

#[test]
fn abnahme_05_ein_eingang_zaehlt_nie_zweimal() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let b = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let erste = forderung(&t.h, b, "Agentur Nordlicht", "RE-2026-014", 50_000);
    let zweite = forderung(&t.h, b, "Agentur Nordlicht", "RE-2026-015", 50_000);

    let eingang = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 16),
        50_000,
        "Agentur Nordlicht",
        None,
    );
    // Derselbe Auszug wird noch einmal eingelesen: Die Buchung wird erneut gemeldet.
    buchungen::nach_dem_buchen(&t.h, &[eingang]).unwrap();
    buchungen::nach_dem_buchen(&t.h, &[eingang]).unwrap();
    // Von Hand noch einmal dieselbe Buchung zuordnen: ändert nichts.
    rechnungen::zahlung_zuordnen(&t.h, erste, eingang, "hand").unwrap();
    // Derselbe Eingang auf die zweite Rechnung: abgelehnt.
    let fehler = rechnungen::zahlung_zuordnen(&t.h, zweite, eingang, "hand").unwrap_err();
    assert!(fehler.to_string().contains("nur einmal"), "{fehler}");

    assert_eq!(journal::posten(&t.h, b, 2026).unwrap().len(), 1);
    assert_eq!(euer(&t.h, b, 2026).einnahmen, Cent::new(50_000));
    assert_eq!(
        rechnungen::laden(&t.h, erste).unwrap().status,
        Status::Erledigt
    );
    assert_eq!(
        rechnungen::laden(&t.h, zweite).unwrap().status,
        Status::Offen
    );
    assert_eq!(steuern::vorhandene(&t.h, eingang).unwrap().len(), 1);
}

#[test]
fn abnahme_05_zahlung_wird_nur_erkannt_wenn_sie_passt() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let privat = giro(&t.h, "Girokonto", 0);
    let b = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let f = forderung(&t.h, b, "Agentur Nordlicht", "RE-2026-014", 100_000);

    // Anderer Zahler ohne Rechnungsnummer: bleibt unberührt.
    buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 16),
        100_000,
        "Tischlerei Erfunden",
        None,
    );
    // Vor dem Rechnungsdatum: bleibt unberührt.
    buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 01),
        100_000,
        "Agentur Nordlicht",
        None,
    );
    // Richtiger Name, aber auf einem privaten Konto und ohne Rechnungsnummer: bleibt unberührt.
    buchen(
        &t.h,
        privat,
        date!(2026 - 11 - 16),
        100_000,
        "Agentur Nordlicht",
        None,
    );
    // Zu spät (Standard: 30 Tage nach Fälligkeit, der 16.12. zählt noch, der 17.12. nicht).
    buchen(
        &t.h,
        konto,
        date!(2026 - 12 - 17),
        100_000,
        "Agentur Nordlicht",
        None,
    );
    assert_eq!(rechnungen::laden(&t.h, f).unwrap().status, Status::Offen);

    // Mit Rechnungsnummer im Verwendungszweck auch auf dem privaten Konto.
    let id = buchungen::umsatz_erfassen(
        &t.h,
        &buchungen::NeuerUmsatz {
            konto_id: privat,
            datum: date!(2026 - 12 - 16),
            betrag: Cent::new(100_000),
            gegenpartei: "N. Zahlerin",
            verwendungszweck: "Rechnung RE 2026 014 vielen Dank",
            stufe: buchungen::Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap();
    buchungen::nach_dem_buchen(&t.h, &[id]).unwrap();
    let r = rechnungen::laden(&t.h, f).unwrap();
    assert_eq!(r.status, Status::Erledigt);
    assert_eq!(r.zahlungen[0].zahlweise, "privat");
}

#[test]
fn abnahme_05_ausgangsrechnung_aus_dem_eingang_wird_forderung() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let b = betrieb(&t.h, "Grafikdesign Lena Beispiel", vec![konto]);
    let text = "Grafikdesign Lena Beispiel\nMusterweg 1, 00000 Beispielstadt\nSteuernummer 00/000/00017\n\n\
                Rechnung an: Agentur Nordlicht GmbH\nRechnungsnummer: RE-2026-021\nDatum: 20.11.2026\n\n\
                Gestaltung Jahresbericht 1.200,00\nGesamtbetrag 1.200,00 EUR\nZahlbar bis 04.12.2026\n";
    let mit = kern::eingang::Mitgegeben {
        quelle: "test".into(),
        text: Some(text.into()),
        art: Some("rechnung".into()),
    };
    let v = kern::eingang::aufnehmen_mit(
        &t.h,
        b"erfundene Rechnung 21",
        "rechnung-21.txt",
        time::OffsetDateTime::now_utc(),
        &mit,
    )
    .unwrap();
    let liste = rechnungen::alle(&t.h, b).unwrap();
    assert_eq!(liste.len(), 1, "{}", v.text);
    let r = &liste[0];
    assert_eq!(r.betrag, Cent::new(120_000));
    assert_eq!(r.nummer, "RE-2026-021");
    assert_eq!(r.partner, "Agentur Nordlicht GmbH");
    assert_eq!(r.rechnungsdatum, date!(2026 - 11 - 20));
    assert_eq!(r.faellig, date!(2026 - 12 - 04));
    assert_eq!(r.dokument_id, Some(v.dokument_id));
    // Dasselbe Dokument noch einmal: keine zweite Forderung.
    let satz = betrieb::dokument_abgelegt(&t.h, v.dokument_id, "rechnung")
        .unwrap()
        .unwrap();
    assert!(satz.contains("schon angelegt"), "{satz}");
    assert_eq!(rechnungen::alle(&t.h, b).unwrap().len(), 1);

    // Eine fremde Rechnung (Einkauf) bleibt unberührt.
    let fremd = kern::eingang::Mitgegeben {
        text: Some("Möbelhaus Erfunden\nRechnung\nDatum: 20.11.2026\nSumme 300,00 EUR".into()),
        ..mit
    };
    kern::eingang::aufnehmen_mit(
        &t.h,
        b"erfundene Rechnung fremd",
        "einkauf.txt",
        time::OffsetDateTime::now_utc(),
        &fremd,
    )
    .unwrap();
    assert_eq!(rechnungen::alle(&t.h, b).unwrap().len(), 1);
}

// ── Abnahmefall 7 ────────────────────────────────────────────────────────────

#[test]
fn abnahme_07_gemischter_beleg_60_privat_25_betrieb_a_15_betrieb_b() {
    let t = haushalt();
    let privat = giro(&t.h, "Girokonto", 100_000);
    let a = betrieb(&t.h, "Grafikdesign", vec![]);
    let b = betrieb(&t.h, "Fotografie", vec![]);
    let kauf = buchen(
        &t.h,
        privat,
        date!(2026 - 11 - 12),
        -10_000,
        "Schreibwaren Erfunden",
        None,
    );
    let teil = |cent: i64, notiz: &str| TeilEingabe {
        betrag: Cent::new(cent),
        kategorie_id: None,
        person_id: None,
        notiz: notiz.into(),
    };
    aufteilen::aufteilen(
        &t.h,
        kauf,
        &[
            teil(6000, "privat"),
            teil(2500, "Betrieb A"),
            teil(1500, "Betrieb B"),
        ],
    )
    .unwrap();
    let teile = aufteilen::teile(&t.h, kauf).unwrap();
    assert_eq!(
        teile
            .iter()
            .map(|t| t.betrag.als_cent())
            .collect::<Vec<_>>(),
        vec![-6000, -2500, -1500]
    );

    let fuer = |betrieb_id: i64, teil_id: i64| PostenEingabe {
        teil_id: Some(teil_id),
        ..ausgabe(betrieb_id, kauf, "arbeitsmittel")
    };
    let pa = journal::posten_speichern(&t.h, &fuer(a, teile[1].id)).unwrap();
    journal::posten_speichern(&t.h, &fuer(b, teile[2].id)).unwrap();

    // Jeder Anteil zählt genau einmal, centgenau, als privat bezahlte Betriebsausgabe.
    assert_eq!(euer(&t.h, a, 2026).ausgaben, Cent::new(2500));
    assert_eq!(euer(&t.h, b, 2026).ausgaben, Cent::new(1500));
    assert_eq!(journal::posten_laden(&t.h, pa).unwrap().zahlweise, "privat");
    // Derselbe Anteil ein zweites Mal – beim selben oder beim anderen Betrieb: abgelehnt.
    for betrieb_id in [a, b] {
        let fehler = journal::posten_speichern(&t.h, &fuer(betrieb_id, teile[1].id)).unwrap_err();
        assert!(fehler.to_string().contains("nur einmal"), "{fehler}");
    }
    // Die ganze Buchung zusätzlich: abgelehnt.
    assert!(journal::posten_speichern(&t.h, &ausgabe(a, kauf, "arbeitsmittel")).is_err());
    // Der private Anteil bleibt frei (für die Steuermappe oder gar nicht).
    let zuordnungen = steuern::vorhandene(&t.h, kauf).unwrap();
    assert_eq!(zuordnungen.len(), 2);
    assert_eq!(
        zuordnungen.iter().map(|z| z.betrag.als_cent()).sum::<i64>(),
        4000
    );
    // Die Buchung selbst bleibt 100 € auf dem privaten Konto.
    assert_eq!(
        kern::rechnen::kontostand(&t.h, privat, HEUTE)
            .unwrap()
            .betrag
            .cent,
        90_000
    );
    // Entfernen gibt den Anteil wieder frei.
    journal::posten_entfernen(&t.h, pa).unwrap();
    assert_eq!(euer(&t.h, a, 2026).ausgaben, Cent::NULL);
    journal::posten_speichern(&t.h, &fuer(a, teile[1].id)).unwrap();
}

// ── Abnahmefall 15 ───────────────────────────────────────────────────────────

#[test]
fn abnahme_15_spaetere_kundenzahlung_aendert_engsten_tag_und_entnahme() {
    let t = haushalt();
    let haus = giro(&t.h, "Girokonto", 120_000);
    let konto = betriebskonto(&t.h, "Geschäftskonto", 60_000);
    let b = betrieb(&t.h, "Grafikdesign", vec![konto]);
    betrieb::speichern(
        &t.h,
        &BetriebEingabe {
            id: Some(b),
            name: "Grafikdesign".into(),
            person_id: betrieb::laden(&t.h, b).unwrap().person_id,
            konten: vec![konto],
            entnahme_konto_id: Some(haus),
            entnahme_tag: Some(5),
            ..BetriebEingabe::default()
        },
    )
    .unwrap();
    // Reserve des Betriebs: 500 € (Standard).
    assert_eq!(
        einstellungen::lesen(&t.h, "betrieb.reserve_cent").unwrap(),
        "50000"
    );
    // Der Haushalt zahlt am 10.12. die Miete von 1.500 €.
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            rhythmus: Rhythmus::Einmalig,
            ..NeuerPlanposten::monatlich(
                "Miete",
                haus,
                Richtung::Ausgabe,
                Cent::new(150_000),
                10,
                date!(2026 - 12 - 10),
            )
        },
    )
    .unwrap();
    // Offene Forderung über 2.000 €, fällig am 03.12.
    let f = rechnungen::speichern(
        &t.h,
        &RechnungEingabe {
            betrieb_id: b,
            richtung: "forderung".into(),
            partner: "Agentur Nordlicht".into(),
            rechnungsdatum: "19.11.2026".into(),
            faellig: "03.12.2026".into(),
            betrag: "2.000,00".into(),
            ..RechnungEingabe::default()
        },
    )
    .unwrap();

    let vorher = prognose::erstellen(&t.h, HEUTE).unwrap();
    // Die Forderung steht am erwarteten Zahlungstag auf dem Betriebskonto.
    let zahlung = vorher
        .ereignisse
        .iter()
        .find(|e| e.text == "Kundenzahlung Agentur Nordlicht")
        .unwrap();
    assert_eq!(
        (zahlung.datum, zahlung.konto_id),
        (date!(2026 - 12 - 03), konto)
    );
    assert_eq!(zahlung.real, Cent::new(200_000));
    // Entnahme am 05.12.: 600 + 2.000 − 500 Reserve = 2.100 €, als Umbuchung auf das Girokonto.
    let entnahme = |p: &prognose::Prognose| -> Vec<(time::Date, i64)> {
        p.ereignisse
            .iter()
            .filter(|e| e.konto_id == haus && e.umbuchung && e.text == "Entnahme Grafikdesign")
            .map(|e| (e.datum, e.real.als_cent()))
            .collect()
    };
    assert_eq!(entnahme(&vorher), vec![(date!(2026 - 12 - 05), 210_000)]);
    let kennzahl = ruecklage::naechste_entnahme(&t.h, &betrieb::laden(&t.h, b).unwrap(), HEUTE)
        .unwrap()
        .unwrap();
    assert_eq!(kennzahl.betrag.text, "2.100,00 €");
    let weg: i64 = kennzahl.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(weg, 210_000, "Rechenweg geht auf");
    let eng_vorher = prognose::niedrigster_stand(&vorher, Some(haus));
    // Mit der Entnahme reicht es für die Miete: engster Tag ist heute.
    assert_eq!(eng_vorher.am, HEUTE);
    assert_eq!(eng_vorher.betrag, Cent::new(120_000));

    // Der Kunde zahlt 30 Tage später.
    rechnungen::erwartet_setzen(&t.h, f, Some(date!(2027 - 01 - 02))).unwrap();
    let nachher = prognose::erstellen(&t.h, HEUTE).unwrap();
    // Am 05.12. geht nur noch 100 € (600 − 500), der Rest am 05.01.
    assert_eq!(
        entnahme(&nachher),
        vec![
            (date!(2026 - 12 - 05), 10_000),
            (date!(2027 - 01 - 05), 200_000)
        ]
    );
    let eng_nachher = prognose::niedrigster_stand(&nachher, Some(haus));
    // Jetzt wird es am Tag der Miete eng: 1.200 + 100 − 1.500 = −200 €.
    assert_eq!(eng_nachher.am, date!(2026 - 12 - 10));
    assert_eq!(eng_nachher.betrag, Cent::new(-20_000));
    assert_ne!(eng_vorher.am, eng_nachher.am);
    // Das Betriebskonto fällt nie unter seine Reserve.
    let betrieb_tief = prognose::niedrigster_stand(&nachher, Some(konto));
    assert!(
        betrieb_tief.betrag >= Cent::new(50_000),
        "{:?}",
        betrieb_tief.betrag
    );
}

#[test]
fn abnahme_15_ueberfaellige_forderung_wird_ab_heute_erwartet() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let b = betrieb(&t.h, "Grafikdesign", vec![konto]);
    forderung(&t.h, b, "Agentur Nordlicht", "RE-2026-014", 100_000); // fällig 16.11.
    let p = prognose::erstellen(&t.h, HEUTE).unwrap();
    let e = p
        .ereignisse
        .iter()
        .find(|e| e.text.starts_with("Kundenzahlung"))
        .unwrap();
    assert_eq!(e.datum, HEUTE);
    assert_eq!(e.faellig, date!(2026 - 11 - 16));
}

// ── Abnahmefall 16 ───────────────────────────────────────────────────────────

#[test]
fn abnahme_16_steuerzahlung_loest_die_ruecklage_genau_einmal() {
    let t = haushalt();
    let haus = giro(&t.h, "Girokonto", 0);
    let konto = betriebskonto(&t.h, "Geschäftskonto", 500_000);
    let b = betrieb(&t.h, "Grafikdesign", vec![konto]);
    betrieb::speichern(
        &t.h,
        &BetriebEingabe {
            id: Some(b),
            name: "Grafikdesign".into(),
            person_id: betrieb::laden(&t.h, b).unwrap().person_id,
            konten: vec![konto],
            entnahme_konto_id: Some(haus),
            entnahme_tag: Some(5),
            ..BetriebEingabe::default()
        },
    )
    .unwrap();
    // Festgesetzte Vorauszahlung 1.800 €, fällig 10.12.; dazu eine geschätzte Nachzahlung.
    let steuer = ruecklage::steuer_speichern(
        &t.h,
        &SteuerEingabe {
            betrieb_id: b,
            bezeichnung: "Einkommensteuer-Vorauszahlung 4. Quartal".into(),
            betrag: "1.800,00".into(),
            faellig: "10.12.2026".into(),
            festgesetzt: true,
            ..SteuerEingabe::default()
        },
        HEUTE,
    )
    .unwrap();
    ruecklage::steuer_speichern(
        &t.h,
        &SteuerEingabe {
            betrieb_id: b,
            bezeichnung: "Nachzahlung 2025 (geschätzt)".into(),
            betrag: "700,00".into(),
            faellig: "15.03.2027".into(),
            ..SteuerEingabe::default()
        },
        HEUTE,
    )
    .unwrap();
    // 2.000 € sind schon reserviert.
    let topf =
        ruecklage::topf_einrichten(&t.h, b, konto, Cent::new(200_000), Cent::NULL, HEUTE).unwrap();
    let stand = |h: &Haushalt| ruecklage::stand(h, &betrieb::laden(h, b).unwrap(), HEUTE).unwrap();
    let s = stand(&t.h);
    assert_eq!(s.offen.betrag.text, "2.500,00 €");
    assert_eq!(s.reserviert.as_ref().unwrap().betrag.text, "2.000,00 €");
    assert_eq!(s.fehlt.betrag.text, "500,00 €");
    let t0 = ruecklagen::topf_laden(&t.h, topf).unwrap();
    assert_eq!(t0.topf.art, ruecklagen::TopfArt::Steuern);
    assert_eq!(t0.topf.ziel, Cent::new(250_000));
    assert_eq!(t0.topf.faellig, Some(date!(2026 - 12 - 10)));

    // Nur der ungebundene Teil ist frei: 5.000 − 500 Reserve − 2.000 Rücklage = 2.500 €.
    let entnahme = |h: &Haushalt| {
        ruecklage::naechste_entnahme(h, &betrieb::laden(h, b).unwrap(), HEUTE)
            .unwrap()
            .unwrap()
            .betrag
            .cent
    };
    assert_eq!(entnahme(&t.h), 250_000);

    // Die Steuer wird vom Betriebskonto gezahlt und von selbst erkannt.
    let zahlung = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 30),
        -180_000,
        "Finanzamt Beispielstadt",
        None,
    );
    let s = stand(&t.h);
    assert_eq!(
        s.steuern.iter().find(|x| x.id == steuer).unwrap().umsatz_id,
        Some(zahlung)
    );
    assert_eq!(s.offen.betrag.text, "700,00 €");
    assert_eq!(s.reserviert.as_ref().unwrap().betrag.text, "200,00 €");
    // Gewinn unberührt: Die Steuer des Inhabers ist keine Betriebsausgabe.
    assert_eq!(euer(&t.h, b, 2026).ausgaben, Cent::NULL);

    // Erneut einlesen, erneut zuordnen: Die Bindung löst sich kein zweites Mal.
    buchungen::nach_dem_buchen(&t.h, &[zahlung]).unwrap();
    ruecklage::steuerzahlung_zuordnen(&t.h, steuer, zahlung, HEUTE).unwrap();
    ruecklagen::zahlung_zuordnen(&t.h, topf, zahlung).unwrap();
    let s = stand(&t.h);
    assert_eq!(s.reserviert.as_ref().unwrap().betrag.text, "200,00 €");
    assert_eq!(journal::posten(&t.h, b, 2026).unwrap().len(), 1);
    assert_eq!(
        ruecklagen::topf_laden(&t.h, topf).unwrap().topf.ziel,
        Cent::new(70_000)
    );
    // Frei: 3.200 Kontostand − 500 Reserve − 200 Rücklage = 2.500 €.
    assert_eq!(entnahme(&t.h), 250_000);
    // Eine zweite Buchung kann dieselbe Steuer nicht noch einmal zahlen.
    let doppelt = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 30),
        -180_000,
        "Finanzamt Beispielstadt",
        None,
    );
    assert!(ruecklage::steuerzahlung_zuordnen(&t.h, steuer, doppelt, HEUTE).is_err());
    assert_eq!(stand(&t.h).reserviert.unwrap().betrag.text, "200,00 €");
}

// ── Abschreibung ─────────────────────────────────────────────────────────────

fn anlage(h: &Haushalt, b: i64, kosten: &str, jahre: u8, gekauft: &str) -> anlagen::Anlage {
    let id = anlagen::speichern(
        h,
        &AnlageEingabe {
            betrieb_id: b,
            name: "Rechner".into(),
            angeschafft: gekauft.into(),
            kosten: kosten.into(),
            nutzungsjahre: jahre,
            ..AnlageEingabe::default()
        },
    )
    .unwrap();
    anlagen::laden(h, id).unwrap()
}

#[test]
fn abschreibung_linear_und_monatsgenau() {
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    let b = betrieb::laden(&t.h, bid).unwrap();
    // 1.800 € über 3 Jahre = 50 € je Monat, gekauft am 31.05.2026: Mai zählt voll.
    let a = anlage(&t.h, bid, "1.800,00", 3, "31.05.2026");
    assert!(!a.sofort);
    assert_eq!(a.abzug_im_jahr(&b, 2025).afa, Cent::NULL);
    assert_eq!(a.abzug_im_jahr(&b, 2026).afa, Cent::new(40_000)); // Mai bis Dezember
    assert_eq!(a.abzug_im_jahr(&b, 2027).afa, Cent::new(60_000));
    assert_eq!(a.abzug_im_jahr(&b, 2028).afa, Cent::new(60_000));
    assert_eq!(a.abzug_im_jahr(&b, 2029).afa, Cent::new(20_000)); // Januar bis April
    assert_eq!(a.abzug_im_jahr(&b, 2030).afa, Cent::NULL);
    assert_eq!(a.buchwert_ende(&b, 2026), Cent::new(140_000));
    assert_eq!(a.buchwert_ende(&b, 2029), Cent::NULL);
    // Die EÜR zieht die Abschreibung ab, nicht den Kaufpreis.
    let e = euer(&t.h, bid, 2026);
    assert_eq!(e.summe(journal::AFA), Cent::new(40_000));
    assert_eq!(e.ausgaben, Cent::new(40_000));
    // Rechenweg der Kennzahl geht auf.
    let k = a.afa_kennzahl(&b, 2026);
    assert_eq!(k.betrag.text, "400,00 €");

    // Krumme Beträge: Die Summe aller Jahre ergibt genau die Kosten.
    let krumm = anlage(&t.h, bid, "1.000,00", 3, "15.02.2026");
    let summe: Cent = (2026..=2029).map(|j| krumm.abzug_im_jahr(&b, j).afa).sum();
    assert_eq!(summe, Cent::new(100_000));
}

#[test]
fn geringwertige_wirtschaftsgueter_bis_zur_grenze_sofort() {
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    let b = betrieb::laden(&t.h, bid).unwrap();
    // Die Grenze selbst (800,00 €) zählt noch als geringwertig.
    let gwg = anlage(&t.h, bid, "800,00", 3, "10.11.2026");
    assert!(gwg.sofort);
    assert_eq!(gwg.abzug_im_jahr(&b, 2026).afa, Cent::new(80_000));
    assert_eq!(gwg.abzug_im_jahr(&b, 2027).afa, Cent::NULL);
    assert_eq!(gwg.buchwert_ende(&b, 2026), Cent::NULL);
    let knapp = anlage(&t.h, bid, "800,01", 3, "10.11.2026");
    assert!(!knapp.sofort);
    let e = euer(&t.h, bid, 2026);
    assert_eq!(e.summe(journal::GWG), Cent::new(80_000));
    // Über der Grenze lässt sich „sofort“ nicht erzwingen.
    let fehler = anlagen::speichern(
        &t.h,
        &AnlageEingabe {
            betrieb_id: bid,
            name: "Kamera".into(),
            angeschafft: "10.11.2026".into(),
            kosten: "1.200,00".into(),
            nutzungsjahre: 7,
            sofort: Some(true),
            ..AnlageEingabe::default()
        },
    )
    .unwrap_err();
    assert!(fehler.to_string().contains("800,00 €"), "{fehler}");
    // Die Grenze ist eine Einstellung.
    einstellungen::setzen(&t.h, "betrieb.gwg_grenze_cent", "100000").unwrap();
    assert!(anlage(&t.h, bid, "950,00", 3, "10.11.2026").sofort);
}

#[test]
fn abgang_beendet_die_abschreibung_und_bucht_den_rest_aus() {
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    let b = betrieb::laden(&t.h, bid).unwrap();
    let a = anlage(&t.h, bid, "1.800,00", 3, "01.01.2026");
    let id = anlagen::speichern(
        &t.h,
        &AnlageEingabe {
            id: Some(a.id),
            betrieb_id: bid,
            name: "Rechner".into(),
            angeschafft: "01.01.2026".into(),
            kosten: "1.800,00".into(),
            nutzungsjahre: 3,
            abgang: "15.07.2027".into(),
            ..AnlageEingabe::default()
        },
    )
    .unwrap();
    let a = anlagen::laden(&t.h, id).unwrap();
    // 2027: Januar bis Juni abgeschrieben (300 €), Rest 1.800 − 600 − 300 = 900 € ausgebucht.
    let abzug = a.abzug_im_jahr(&b, 2027);
    assert_eq!(abzug.afa, Cent::new(30_000));
    assert_eq!(abzug.restbuchwert, Cent::new(90_000));
    assert_eq!(a.buchwert_ende(&b, 2027), Cent::NULL);
    assert_eq!(a.abzug_im_jahr(&b, 2028), anlagen::Abzug::default());
    let e = euer(&t.h, bid, 2027);
    assert_eq!(e.summe(journal::RESTBUCHWERT), Cent::new(90_000));
    assert!(a.gehoert_ins_jahr(&b, 2027));
    assert!(!a.gehoert_ins_jahr(&b, 2028));
}

// ── Umsatzsteuer ─────────────────────────────────────────────────────────────

#[test]
fn umsatzsteuer_status_gilt_ab_dem_wirksamkeitsdatum() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let bid = betrieb(&t.h, "Grafikdesign", vec![konto]);
    betrieb::ust_setzen(&t.h, bid, date!(2026 - 07 - 01), UstStatus::Regel).unwrap();
    let b = betrieb::laden(&t.h, bid).unwrap();
    assert_eq!(b.ust_am(date!(2026 - 06 - 30)), UstStatus::Kleinunternehmer);
    assert_eq!(b.ust_am(date!(2026 - 07 - 01)), UstStatus::Regel);
    assert_eq!(
        b.ust_wechsel_im(2026),
        Some((date!(2026 - 07 - 01), UstStatus::Regel))
    );

    let einnahme = |tag: time::Date, leistung: &str, cent: i64| {
        let u = buchen(&t.h, konto, tag, cent, "Agentur Nordlicht", None);
        journal::posten_speichern(
            &t.h,
            &PostenEingabe {
                betrieb_id: bid,
                umsatz_id: Some(u),
                art: "einnahme".into(),
                leistungsdatum: leistung.into(),
                ust_satz: 19,
                ..PostenEingabe::default()
            },
        )
        .unwrap()
    };
    // Leistung am 30.06. (noch Kleinunternehmer), gezahlt im Juli: ohne Umsatzsteuer.
    let alt =
        journal::posten_laden(&t.h, einnahme(date!(2026 - 07 - 10), "30.06.2026", 50_000)).unwrap();
    assert_eq!(
        (alt.ust, alt.zeile.as_str()),
        (Cent::NULL, journal::EINNAHMEN_KU)
    );
    // Leistung am 01.07.: 1.190 € brutto = 1.000 € netto + 190 € Umsatzsteuer.
    let neu = journal::posten_laden(&t.h, einnahme(date!(2026 - 07 - 20), "01.07.2026", 119_000))
        .unwrap();
    assert_eq!(
        (neu.ust, neu.netto()),
        (Cent::new(19_000), Cent::new(100_000))
    );
    assert_eq!(neu.zeile, journal::EINNAHMEN);

    // Ausgabe mit 19 %: 59,50 € brutto = 50,00 € netto + 9,50 € Vorsteuer.
    let kauf = buchen(
        &t.h,
        konto,
        date!(2026 - 08 - 03),
        -5_950,
        "Papierladen Erfunden",
        None,
    );
    journal::posten_speichern(
        &t.h,
        &PostenEingabe {
            ust_satz: 19,
            ..ausgabe(bid, kauf, "arbeitsmittel")
        },
    )
    .unwrap();
    let e = euer(&t.h, bid, 2026);
    assert_eq!(e.summe(journal::EINNAHMEN_KU), Cent::new(50_000));
    assert_eq!(e.summe(journal::EINNAHMEN), Cent::new(100_000));
    assert_eq!(e.summe(journal::UST_VEREINNAHMT), Cent::new(19_000));
    assert_eq!(e.summe(journal::VORSTEUER), Cent::new(950));
    assert_eq!(e.summe("arbeitsmittel"), Cent::new(5_000));
    assert_eq!(e.einnahmen, Cent::new(169_000));
    assert_eq!(e.ausgaben, Cent::new(5_950));
    let last = e.ust_zahllast();
    assert_eq!(last.betrag.text, "180,50 €");
    assert_eq!(
        last.rechenweg.iter().map(|z| z.betrag.cent).sum::<i64>(),
        18_050
    );
    // Rundung: 7 % aus 10,00 € brutto = 0,65 € (0,654…), 19 % aus 0,03 € = 0,00 €.
    assert_eq!(journal::ust_aus_brutto(Cent::new(1000), 7), Cent::new(65));
    assert_eq!(journal::ust_aus_brutto(Cent::new(3), 19), Cent::NULL);
    assert_eq!(journal::ust_aus_brutto(Cent::new(119), 19), Cent::new(19));
}

// ── Jahreswechsel ────────────────────────────────────────────────────────────

#[test]
fn jahreswechsel_regelmaessige_zahlung_wird_prueffall_und_nicht_still_verschoben() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 100_000);
    let bid = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let b = betrieb::laden(&t.h, bid).unwrap();
    // 10 Tage: 22.12. bis 31.12. und 01.01. bis 10.01. – die Ränder zählen mit.
    for (tag, nah) in [
        (date!(2026 - 12 - 21), false),
        (date!(2026 - 12 - 22), true),
        (date!(2026 - 12 - 31), true),
        (date!(2027 - 01 - 01), true),
        (date!(2027 - 01 - 10), true),
        (date!(2027 - 01 - 11), false),
    ] {
        assert_eq!(journal::nah_am_jahreswechsel(&b, tag, 10), nah, "{tag}");
    }
    let miete = |tag: time::Date, regelmaessig: bool| {
        let u = buchen(&t.h, konto, tag, -30_000, "Bürogemeinschaft Erfunden", None);
        journal::posten_speichern(
            &t.h,
            &PostenEingabe {
                regelmaessig,
                text: "Büromiete Dezember".into(),
                ..ausgabe(bid, u, "raumkosten")
            },
        )
        .unwrap()
    };
    let januar = miete(date!(2027 - 01 - 04), true);
    let einmalig = miete(date!(2027 - 01 - 05), false);
    // Nicht still verschoben: Die Zahlung zählt vorerst im Jahr der Zahlung und ist Prüffall.
    let p = journal::posten_laden(&t.h, januar).unwrap();
    assert_eq!((p.jahr, p.jahreswechsel.as_str()), (2027, "pruefen"));
    assert_eq!(
        journal::posten_laden(&t.h, einmalig).unwrap().jahreswechsel,
        ""
    );
    assert_eq!(euer(&t.h, bid, 2027).pruefaelle, 1);
    assert_eq!(euer(&t.h, bid, 2026).ausgaben, Cent::NULL);

    betrieb::aufgaben_aktualisieren(&t.h, date!(2027 - 01 - 06)).unwrap();
    let offen = aufgaben::offene(&t.h).unwrap();
    assert!(
        offen
            .iter()
            .any(|a| a.art == betrieb::AUFGABE_JAHRESWECHSEL)
    );

    // Der Mensch entscheidet: gehört zu 2026.
    journal::jahreswechsel_entscheiden(&t.h, januar, 2026).unwrap();
    assert_eq!(euer(&t.h, bid, 2026).ausgaben, Cent::new(30_000));
    assert_eq!(euer(&t.h, bid, 2027).ausgaben, Cent::new(30_000)); // nur noch die einmalige
    assert_eq!(euer(&t.h, bid, 2027).pruefaelle, 0);
    assert_eq!(
        steuern::im_jahr(&t.h, steuern::Ziel::Betrieb, bid, 2026)
            .unwrap()
            .len(),
        1
    );
    betrieb::aufgaben_aktualisieren(&t.h, date!(2027 - 01 - 06)).unwrap();
    assert!(
        !aufgaben::offene(&t.h)
            .unwrap()
            .iter()
            .any(|a| a.art == betrieb::AUFGABE_JAHRESWECHSEL)
    );
    // Zwei Jahre entfernt geht nicht.
    assert!(journal::jahreswechsel_entscheiden(&t.h, januar, 2025).is_err());
}

// ── Kredit, Einlagen, Entnahmen, Kasse ───────────────────────────────────────

#[test]
fn kreditrate_nur_der_zins_ist_ausgabe() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 500_000);
    let bid = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let rate = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 02),
        -25_000,
        "Bank Erfunden",
        None,
    );
    // Ohne Zinsanteil und ohne verknüpften Kredit: Rückfrage statt Schätzung.
    let ohne = PostenEingabe {
        betrieb_id: bid,
        umsatz_id: Some(rate),
        art: "kreditrate".into(),
        ..PostenEingabe::default()
    };
    let fehler = journal::posten_speichern(&t.h, &ohne).unwrap_err();
    assert!(fehler.to_string().contains("Zinsanteil"), "{fehler}");
    journal::posten_speichern(
        &t.h,
        &PostenEingabe {
            zins: "41,30".into(),
            ..ohne
        },
    )
    .unwrap();
    let e = euer(&t.h, bid, 2026);
    assert_eq!(e.summe(journal::SCHULDZINSEN), Cent::new(4_130));
    assert_eq!(e.ausgaben, Cent::new(4_130));
}

#[test]
fn einlage_entnahme_und_kasse() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let bid = betrieb(&t.h, "Fotografie", vec![konto]);
    let rein = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 02),
        50_000,
        "Tom privat",
        None,
    );
    let raus = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 20),
        -20_000,
        "Tom privat",
        None,
    );
    for (umsatz, art) in [(rein, "einlage"), (raus, "entnahme")] {
        journal::posten_speichern(
            &t.h,
            &PostenEingabe {
                betrieb_id: bid,
                umsatz_id: Some(umsatz),
                art: art.into(),
                ..PostenEingabe::default()
            },
        )
        .unwrap();
    }
    // Falsche Richtung wird abgelehnt.
    let falsch = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 21),
        -1_000,
        "Tom privat",
        None,
    );
    assert!(
        journal::posten_speichern(
            &t.h,
            &PostenEingabe {
                betrieb_id: bid,
                umsatz_id: Some(falsch),
                art: "einlage".into(),
                ..PostenEingabe::default()
            },
        )
        .is_err()
    );
    // Bar eingenommen, ohne Bankbewegung.
    let bar = journal::posten_speichern(
        &t.h,
        &PostenEingabe {
            betrieb_id: bid,
            art: "einnahme".into(),
            text: "Passbilder".into(),
            zahlungsdatum: "14.11.2026".into(),
            betrag: "45,00".into(),
            ..PostenEingabe::default()
        },
    )
    .unwrap();
    assert_eq!(journal::posten_laden(&t.h, bar).unwrap().zahlweise, "bar");
    let e = euer(&t.h, bid, 2026);
    // Einlage und Entnahme ändern den Gewinn nicht.
    assert_eq!((e.einnahmen, e.ausgaben), (Cent::new(4_500), Cent::NULL));
    assert_eq!(journal::posten(&t.h, bid, 2026).unwrap().len(), 3);
    // Die Buchung von −10 € zählt noch nirgends: Die Summen sind vorläufig.
    let b = betrieb::laden(&t.h, bid).unwrap();
    assert_eq!(journal::offene_buchungen(&t.h, &b, 2026).unwrap().len(), 1);
}

#[test]
fn abweichendes_wirtschaftsjahr() {
    let t = haushalt();
    let person = buchungen::person_anlegen(&t.h, "Tom").unwrap();
    let bid = betrieb::speichern(
        &t.h,
        &BetriebEingabe {
            name: "Hofladen".into(),
            person_id: person,
            wj_beginn: 7,
            ..BetriebEingabe::default()
        },
    )
    .unwrap();
    let b = betrieb::laden(&t.h, bid).unwrap();
    assert_eq!(b.wirtschaftsjahr(date!(2026 - 06 - 30)), 2026);
    assert_eq!(b.wirtschaftsjahr(date!(2026 - 07 - 01)), 2027);
    assert_eq!(
        b.wj_grenzen(2027),
        (date!(2026 - 07 - 01), date!(2027 - 06 - 30))
    );
    assert_eq!(b.wj_text(2027), "Juli 2026 bis Juni 2027");
}

// ── Aufgaben ─────────────────────────────────────────────────────────────────

#[test]
fn ueberfaellige_forderung_und_faellige_steuer_in_zu_erledigen() {
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 0);
    let bid = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let f = forderung(&t.h, bid, "Agentur Nordlicht", "RE-2026-014", 100_000); // fällig 16.11.
    ruecklage::steuer_speichern(
        &t.h,
        &SteuerEingabe {
            betrieb_id: bid,
            bezeichnung: "Vorauszahlung 4. Quartal".into(),
            betrag: "300,00".into(),
            faellig: "10.12.2026".into(),
            festgesetzt: true,
            ..SteuerEingabe::default()
        },
        HEUTE,
    )
    .unwrap();
    // 6 Tage nach Fälligkeit: noch still (Standard 7). Steuer: 14 Tage vorher.
    betrieb::aufgaben_aktualisieren(&t.h, date!(2026 - 11 - 22)).unwrap();
    assert!(aufgaben::offene(&t.h).unwrap().is_empty());
    betrieb::aufgaben_aktualisieren(&t.h, date!(2026 - 11 - 23)).unwrap();
    betrieb::aufgaben_aktualisieren(&t.h, date!(2026 - 11 - 26)).unwrap();
    let arten: Vec<String> = aufgaben::offene(&t.h)
        .unwrap()
        .into_iter()
        .map(|a| a.art)
        .collect();
    assert_eq!(arten.len(), 2, "{arten:?}");
    assert!(arten.contains(&betrieb::AUFGABE_FORDERUNG.to_string()));
    assert!(arten.contains(&betrieb::AUFGABE_STEUER.to_string()));
    // Zahlung kommt: Die Aufgabe erledigt sich von selbst.
    buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 27),
        100_000,
        "Agentur Nordlicht",
        None,
    );
    assert_eq!(rechnungen::laden(&t.h, f).unwrap().status, Status::Erledigt);
    betrieb::aufgaben_aktualisieren(&t.h, HEUTE).unwrap();
    let arten: Vec<String> = aufgaben::offene(&t.h)
        .unwrap()
        .into_iter()
        .map(|a| a.art)
        .filter(|a| a.starts_with("betrieb."))
        .collect();
    assert_eq!(arten, vec![betrieb::AUFGABE_STEUER.to_string()]);
}

// ── Übergabe an WISO ─────────────────────────────────────────────────────────

fn bar_ausgabe(h: &Haushalt, betrieb_id: i64, was: &str, am: &str, betrag: &str) -> i64 {
    journal::posten_speichern(
        h,
        &PostenEingabe {
            betrieb_id,
            art: "ausgabe".into(),
            zeile: "arbeitsmittel".into(),
            text: was.into(),
            zahlungsdatum: am.into(),
            betrag: betrag.into(),
            ..PostenEingabe::default()
        },
    )
    .unwrap()
}

#[test]
fn uebergabe_jahresstand_pruefsumme_und_nachtrag_mit_differenzliste() {
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    bar_ausgabe(&t.h, bid, "Papier", "03.11.2026", "20,00");
    // Derselbe Inhalt ergibt dieselbe Prüfsumme.
    let a = uebergabe::paket(&t.h, 2026, HEUTE).unwrap();
    let b = uebergabe::paket(&t.h, 2026, HEUTE).unwrap();
    assert_eq!(
        uebergabe::pruefsumme(2026, &a.inhalt),
        uebergabe::pruefsumme(2026, &b.inhalt)
    );
    assert_eq!(uebergabe::pruefsumme(2026, &a.inhalt).len(), 64);
    let vorher = uebergabe::ansicht(&t.h, Some(2026), HEUTE).unwrap();
    assert_eq!(vorher.fassung_text, "Noch nicht bestätigt");
    assert!(vorher.bestaetigen_moeglich);

    assert_eq!(uebergabe::bestaetigen(&t.h, 2026, HEUTE).unwrap(), 1);
    // Ohne Änderung entsteht keine zweite Fassung.
    assert_eq!(uebergabe::bestaetigen(&t.h, 2026, HEUTE).unwrap(), 1);
    let bestaetigt = uebergabe::ansicht(&t.h, Some(2026), HEUTE).unwrap();
    assert_eq!(
        bestaetigt.fassung_text,
        "Fassung 1 vom 30.11.2026 · seitdem unverändert"
    );
    assert!(!bestaetigt.bestaetigen_moeglich);
    assert_eq!(bestaetigt.pruefsumme, vorher.pruefsumme);
    uebergabe::aufgaben_aktualisieren(&t.h, HEUTE).unwrap();
    assert!(aufgaben::offene(&t.h).unwrap().is_empty());

    // Nachtrag: eine weitere Ausgabe.
    bar_ausgabe(&t.h, bid, "Toner", "20.11.2026", "35,50");
    let nachtrag = uebergabe::ansicht(&t.h, Some(2026), HEUTE).unwrap();
    assert_eq!(
        nachtrag.fassung_text,
        "Fassung 1 vom 30.11.2026 · seitdem 2 Änderungen"
    );
    assert_ne!(nachtrag.pruefsumme, vorher.pruefsumme);
    let d = &nachtrag.differenzen;
    assert_eq!(d.len(), 2);
    let neu = d.iter().find(|x| x.art == "neu").unwrap();
    assert!(neu.text.contains("Toner"), "{}", neu.text);
    assert_eq!(neu.jetzt.as_ref().unwrap().text, "−35,50 €");
    let geaendert = d.iter().find(|x| x.art == "geaendert").unwrap();
    assert_eq!(geaendert.vorher.as_ref().unwrap().text, "20,00 €");
    assert_eq!(geaendert.jetzt.as_ref().unwrap().text, "55,50 €");
    uebergabe::aufgaben_aktualisieren(&t.h, HEUTE).unwrap();
    let offen = aufgaben::offene(&t.h).unwrap();
    assert_eq!(offen.len(), 1);
    assert_eq!(offen[0].art, uebergabe::AUFGABE_NACHTRAG);

    assert_eq!(uebergabe::bestaetigen(&t.h, 2026, HEUTE).unwrap(), 2);
    assert!(aufgaben::offene(&t.h).unwrap().is_empty());
    let fassungen = uebergabe::fassungen(&t.h, 2026).unwrap();
    assert_eq!(fassungen.len(), 2);
    // Die Differenz zwischen den Fassungen lässt sich jederzeit wieder herleiten.
    assert_eq!(
        uebergabe::differenzen(&fassungen[0].inhalt, &fassungen[1].inhalt).len(),
        2
    );
    // Ein leeres Jahr lässt sich nicht bestätigen.
    assert!(uebergabe::bestaetigen(&t.h, 2024, HEUTE).is_err());
}

#[test]
fn uebergabe_status_gilt_nur_fuer_den_betrag_bei_dem_er_gesetzt_wurde() {
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    bar_ausgabe(&t.h, bid, "Papier", "03.11.2026", "20,00");
    let key = format!("betrieb:{bid}:zeile:arbeitsmittel");
    let status = |h: &Haushalt| {
        let a = uebergabe::ansicht(h, Some(2026), HEUTE).unwrap();
        let p = a
            .abschnitte
            .iter()
            .flat_map(|x| x.posten.iter())
            .find(|p| p.schluessel == key)
            .unwrap()
            .clone();
        (p.status, p.status_text, a.zusammenfassung)
    };
    assert_eq!(status(&t.h).0, uebergabe::Status::Offen);
    uebergabe::status_setzen(&t.h, 2026, &key, uebergabe::Status::InWiso, HEUTE).unwrap();
    let (s, text, summe) = status(&t.h);
    assert_eq!(
        (s, text.as_str()),
        (uebergabe::Status::InWiso, "in WISO vorhanden")
    );
    assert_eq!(
        summe,
        "1 Posten · 0 offen · 1 in WISO vorhanden · 0 abgeglichen"
    );
    uebergabe::status_setzen(&t.h, 2026, &key, uebergabe::Status::Abgeglichen, HEUTE).unwrap();
    assert_eq!(status(&t.h).0, uebergabe::Status::Abgeglichen);
    // Der Posten ändert sich: wieder offen, mit Hinweis.
    bar_ausgabe(&t.h, bid, "Toner", "20.11.2026", "35,50");
    let (s, text, _) = status(&t.h);
    assert_eq!(s, uebergabe::Status::Offen);
    assert_eq!(text, "offen – geändert, war „abgeglichen“ mit 20,00 €");
    assert!(
        uebergabe::status_setzen(
            &t.h,
            2026,
            "gibt:es:nicht",
            uebergabe::Status::InWiso,
            HEUTE
        )
        .is_err()
    );
}

#[test]
fn uebergabe_export_als_zip_mit_csv() {
    use std::io::Read;
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    bar_ausgabe(&t.h, bid, "Rechner; gebraucht", "03.11.2026", "1.234,56");
    let (name, inhalt) = uebergabe::zip_erstellen(&t.h, 2026, HEUTE).unwrap();
    assert_eq!(name, "Uebergabe-WISO-2026.zip");
    // Derselbe Stand ergibt dieselbe Datei.
    assert_eq!(
        uebergabe::zip_erstellen(&t.h, 2026, HEUTE).unwrap().1,
        inhalt
    );
    let mut archiv = zip::ZipArchive::new(std::io::Cursor::new(inhalt)).unwrap();
    let namen: Vec<String> = archiv
        .file_names()
        .map(|n| n.unwrap().to_string())
        .collect();
    for erwartet in [
        "00-uebersicht.csv",
        "01-jahresstand.csv",
        "privat-lena-erfassungsliste.csv",
        "betrieb-grafikdesign-euer.csv",
        "betrieb-grafikdesign-einzelposten.csv",
        "betrieb-grafikdesign-journal.csv",
        "betrieb-grafikdesign-anlagen.csv",
        "betrieb-grafikdesign-belege.csv",
        "LIESMICH.txt",
    ] {
        assert!(
            namen.iter().any(|n| n == erwartet),
            "{erwartet} fehlt in {namen:?}"
        );
    }
    let mut roh = Vec::new();
    archiv
        .by_name("betrieb-grafikdesign-journal.csv")
        .unwrap()
        .read_to_end(&mut roh)
        .unwrap();
    assert_eq!(&roh[..3], &[0xEF, 0xBB, 0xBF], "UTF-8 mit BOM");
    let text = String::from_utf8(roh[3..].to_vec()).unwrap();
    let zeilen: Vec<&str> = text.split("\r\n").collect();
    assert_eq!(
        zeilen[0],
        "Datum;Text;Art;Zeile der Anlage EÜR;Zahlweg;Beleg;Betrag"
    );
    // Semikolon im Text wird in Anführungszeichen gesetzt; Betrag ohne Tausenderpunkt.
    assert_eq!(
        zeilen[1],
        "03.11.2026;\"Rechner; gebraucht\";Ausgabe;Arbeitsmittel, Bürobedarf, Software;bar;kein Beleg;-1234,56"
    );
    assert_eq!(uebergabe::csv_betrag(5), "0,05");
    assert_eq!(uebergabe::csv_betrag(-123_456), "-1234,56");
}

/// R4: Je Posten liegen die Belege, die der Haushalt hat, als Datei im Ordner für die
/// WISO-Steuer-Box; fehlt einer, steht das in der Liste. Dazu eine Anleitung als HTML.
#[test]
fn uebergabe_zip_mit_belegen_fuer_die_steuer_box_und_anleitung() {
    use kern::steuermappe::{self, FallEingabe};
    use std::io::Read;
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    let zeit = time::macros::datetime!(2026-11-20 10:00 UTC);
    let toner = kern::eingang::aufnehmen_zum(
        &t.h,
        b"\x89PNG\r\n\x1a\nToner-Rechnung erfunden",
        "Scan_0042 (2).PNG",
        zeit,
    )
    .unwrap()
    .dokument_id;
    // Mit Beleg (als Datei im Haushalt) und ohne Beleg.
    journal::posten_speichern(
        &t.h,
        &PostenEingabe {
            betrieb_id: bid,
            art: "ausgabe".into(),
            zeile: "arbeitsmittel".into(),
            text: "Toner für Drucker".into(),
            zahlungsdatum: "20.11.2026".into(),
            betrag: "35,50".into(),
            dokument_id: Some(toner),
            ..PostenEingabe::default()
        },
    )
    .unwrap();
    bar_ausgabe(&t.h, bid, "Papier", "03.11.2026", "20,00");
    // Privat: ein Fall mit Datei, einer mit Beleg nur auf Papier.
    let tom = buchungen::person_anlegen(&t.h, "Tom").unwrap();
    let fall = |art: &str, datum: &str, aussteller: &str, betrag: &str| {
        steuermappe::fall_speichern(
            &t.h,
            &FallEingabe {
                id: None,
                person_id: tom,
                jahr: "2026".into(),
                art: art.into(),
                datum: datum.into(),
                aussteller: aussteller.into(),
                beschreibung: String::new(),
                betrag: betrag.into(),
                rechnung: String::new(),
                zahlung: "ohne".into(),
            },
        )
        .unwrap()
    };
    let spende = fall(
        "spende",
        "12.05.2026",
        "Tierheim Beispielstadt e. V.",
        "50,00",
    );
    let bescheinigung = kern::eingang::aufnehmen_zum(
        &t.h,
        b"\x89PNG\r\n\x1a\nSpendenbescheinigung erfunden",
        "spende.png",
        zeit,
    )
    .unwrap()
    .dokument_id;
    steuermappe::beleg_setzen(&t.h, spende, &format!("dokument:{bescheinigung}")).unwrap();
    let versicherung = fall(
        "versicherung",
        "02.11.2026",
        "Vorsorge Beispiel Versicherung a. G.",
        "624,00",
    );
    steuermappe::beleg_setzen(&t.h, versicherung, "papier").unwrap();

    // Ansicht: je Posten die Belege mit ehrlichem Stand, oben die Zusammenfassung.
    let a = uebergabe::ansicht(&t.h, Some(2026), HEUTE).unwrap();
    let posten = |text: &str| {
        a.abschnitte
            .iter()
            .flat_map(|x| x.posten.iter())
            .find(|p| p.text.starts_with(text))
            .unwrap_or_else(|| panic!("{text} fehlt"))
            .clone()
    };
    let arbeitsmittel = posten("Arbeitsmittel");
    assert_eq!(arbeitsmittel.belege.len(), 2);
    assert_eq!(arbeitsmittel.belege_text, "1 Beleg · 1 fehlt");
    let mit = arbeitsmittel
        .belege
        .iter()
        .find(|b| b.art == "datei")
        .unwrap();
    let toner_name = mit.datei.clone().unwrap();
    assert!(toner_name.ends_with(".png"), "{toner_name}");
    assert!(toner_name.contains("2026-11-20"), "{toner_name}");
    assert!(toner_name.contains("toner"), "{toner_name}");
    assert!(
        toner_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'),
        "ohne Sonderzeichen: {toner_name}"
    );
    let ohne = arbeitsmittel
        .belege
        .iter()
        .find(|b| b.art == "fehlt")
        .unwrap();
    assert!(ohne.wozu.contains("Papier"), "{}", ohne.wozu);
    assert_eq!(ohne.datei, None);
    assert_eq!(ohne.text, "Fehlt – im Haushaltsbuch liegt kein Beleg dazu.");
    let spenden = posten("Zuwendungen");
    assert_eq!(spenden.belege_text, "1 Beleg");
    let vorsorge = posten("Versicherungsbeiträge");
    assert_eq!(vorsorge.belege_text, "auf Papier");
    assert!(vorsorge.belege[0].text.starts_with("Liegt auf Papier vor"));
    assert_eq!(
        a.steuerbox_text,
        "2 Belege als Datei · 1 auf Papier · 1 fehlt"
    );
    assert_eq!(a.schritte.len(), 3);
    assert!(a.schritte[1].contains("Fuer-die-WISO-Steuer-Box"));
    // Die Prüfsumme hängt nur an den Beträgen, nicht an den Belegen.
    let p = uebergabe::paket(&t.h, 2026, HEUTE).unwrap();
    assert_eq!(a.pruefsumme, uebergabe::pruefsumme(2026, &p.inhalt));

    // ZIP: genau die vorhandenen Dateien im Ordner, mit unverändertem Inhalt; Liste und Anleitung.
    let (_, inhalt) = uebergabe::zip_erstellen(&t.h, 2026, HEUTE).unwrap();
    assert_eq!(
        uebergabe::zip_erstellen(&t.h, 2026, HEUTE).unwrap().1,
        inhalt,
        "derselbe Stand ergibt dieselbe Datei"
    );
    let mut archiv = zip::ZipArchive::new(std::io::Cursor::new(inhalt)).unwrap();
    let namen: Vec<String> = archiv
        .file_names()
        .map(|n| n.unwrap().to_string())
        .collect();
    let im_ordner: Vec<&String> = namen
        .iter()
        .filter(|n| n.starts_with("Fuer-die-WISO-Steuer-Box/"))
        .collect();
    assert_eq!(im_ordner.len(), 2, "{namen:?}");
    let mut roh = Vec::new();
    archiv
        .by_name(&format!("Fuer-die-WISO-Steuer-Box/{toner_name}"))
        .unwrap()
        .read_to_end(&mut roh)
        .unwrap();
    assert_eq!(roh, b"\x89PNG\r\n\x1a\nToner-Rechnung erfunden");
    let mut text = String::new();
    archiv
        .by_name("02-belege-fuer-die-steuer-box.csv")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert!(text.contains(&toner_name), "{text}");
    assert!(
        text.contains("Fehlt – im Haushaltsbuch liegt kein Beleg dazu."),
        "{text}"
    );
    assert!(text.contains("Liegt auf Papier vor"), "{text}");
    let mut html = String::new();
    archiv
        .by_name("Anleitung-WISO.html")
        .unwrap()
        .read_to_string(&mut html)
        .unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"), "{}", &html[..40]);
    assert!(html.contains("Steuer-Box"));
    assert!(html.contains("je nach Version"), "vorsichtig formuliert");
    assert!(html.contains("Anlage EÜR"));
    assert!(html.contains("Tierheim Beispielstadt e. V."));
    assert!(html.contains("Fehlt"));
    // Sonderzeichen aus Texten werden im HTML maskiert.
    assert!(!html.contains("<script"));
    // Das Programm lädt nichts hoch und schickt keine E-Mail – das steht auch in der Anleitung.
    assert!(html.contains("lädt nichts hoch"));
}

// ── Beispielhaushalt ─────────────────────────────────────────────────────────

#[test]
fn beispielhaushalt_zwei_betriebe_mit_stimmigen_zahlen() {
    let ordner = tempfile::tempdir().unwrap();
    let h = kern::beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let heute = kern::beispiel::HEUTE;
    let alle = betrieb::alle(&h).unwrap();
    assert_eq!(
        alle.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(),
        vec!["Grafikdesign", "Fotografie"]
    );
    let zahl = |a: &kern::betrieb::ansicht::BetriebeAnsicht, ende: &str| {
        a.gewaehlt
            .as_ref()
            .unwrap()
            .kennzahlen
            .iter()
            .find(|k| k.schluessel.ends_with(ende))
            .unwrap_or_else(|| panic!("{ende} fehlt"))
            .betrag
            .text
            .clone()
    };
    // Grafikdesign (Regelbesteuerung ab 01.07.2026).
    let grafik = kern::betrieb::ansicht::betriebe(&h, heute, Some(alle[0].id), None).unwrap();
    let g = grafik.gewaehlt.as_ref().unwrap();
    assert_eq!(g.jahr, 2026);
    assert_eq!(
        g.ust_text,
        "Regelbesteuerung (mit Umsatzsteuer) ab 01.07.2026, davor Kleinunternehmer"
    );
    assert_eq!(zahl(&grafik, ":einnahmen"), "200,00 €");
    assert_eq!(zahl(&grafik, ":ausgaben"), "320,90 €");
    assert_eq!(zahl(&grafik, ":gewinn"), "−120,90 €");
    assert_eq!(zahl(&grafik, ":ust_zahllast"), "22,97 €");
    assert_eq!(g.forderungen.len(), 2);
    assert_eq!(g.forderungen_offen.betrag.text, "1.190,00 €");
    assert_eq!(g.anlagen.len(), 1);
    assert_eq!(g.anlagen[0].afa.betrag.text, "240,00 €");
    assert_eq!(g.anlagen[0].buchwert.betrag.text, "1.200,00 €");
    // Fotografie (Kleinunternehmer).
    let foto = kern::betrieb::ansicht::betriebe(&h, heute, Some(alle[1].id), None).unwrap();
    let f = foto.gewaehlt.as_ref().unwrap();
    assert_eq!(f.ust_text, "Kleinunternehmer (ohne Umsatzsteuer)");
    assert_eq!(zahl(&foto, ":einnahmen"), "350,00 €");
    assert_eq!(zahl(&foto, ":ausgaben"), "614,26 €");
    assert_eq!(zahl(&foto, ":gewinn"), "−264,26 €");
    assert!(
        f.kennzahlen
            .iter()
            .all(|k| !k.schluessel.ends_with(":ust_zahllast"))
    );
    // Jede Kennzahl: Rechenweg der EÜR-Summen geht auf; dieselbe Zahl hat überall denselben Wert.
    for sicht in [g, f] {
        for k in sicht.kennzahlen.iter().take(2) {
            let weg: i64 = k.rechenweg.iter().map(|z| z.betrag.cent).sum();
            assert_eq!(weg, k.betrag.cent, "{}", k.titel);
        }
        for z in &sicht.euer {
            let einzel: i64 = z.posten.iter().map(|p| p.betrag.cent).sum();
            assert_eq!(einzel, z.betrag.cent, "{}", z.text);
        }
    }
    let paket = uebergabe::ansicht(&h, Some(2026), heute).unwrap();
    for abschnitt in paket.abschnitte.iter().filter(|a| a.betrieb) {
        let sicht = if abschnitt.titel.contains("Grafik") {
            g
        } else {
            f
        };
        for p in &abschnitt.posten {
            let zeile = sicht
                .euer
                .iter()
                .find(|z| Some(&z.schluessel) == p.kennzahl.as_ref())
                .unwrap();
            assert_eq!(zeile.betrag, p.betrag);
        }
    }
    // Privat: die Erfassungsliste der Steuermappe je Person, mit denselben Summen.
    let privat: Vec<_> = paket.abschnitte.iter().filter(|a| !a.betrieb).collect();
    assert_eq!(privat.len(), 2);
    for a in &privat {
        assert!(!a.posten.is_empty(), "{}", a.titel);
        for p in &a.posten {
            assert!(p.schluessel.starts_with("privat:"));
            assert!(p.kennzahl.as_deref().unwrap().starts_with("steuermappe:"));
        }
    }
    assert_eq!(
        paket.zusammenfassung,
        "16 Posten · 14 offen · 1 in WISO vorhanden · 1 abgeglichen"
    );
    // Die Betriebe ändern die Vorschau des Haushalts nicht (kein eigenes Konto).
    assert!(
        betrieb::prognose_ereignisse(&h, heute, date!(2027 - 11 - 30))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn kreditrate_zins_kommt_aus_dem_tilgungsplan_des_verknuepften_kredits() {
    use kern::vertraege::{self, NeuerVertrag, PlanWahl};
    let t = haushalt();
    let konto = betriebskonto(&t.h, "Geschäftskonto", 500_000);
    let bid = betrieb(&t.h, "Grafikdesign", vec![konto]);
    let kredit = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            darlehen: Some(Cent::new(1_000_000)),
            zins: 6000,
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                vertraege::Art::Kredit,
                "Betriebskredit",
                konto,
                Cent::new(50_000),
                kern::plan::Rhythmus::Monatlich,
                date!(2026 - 11 - 01),
            )
        },
        HEUTE,
    )
    .unwrap();
    let b = betrieb::laden(&t.h, bid).unwrap();
    betrieb::speichern(
        &t.h,
        &BetriebEingabe {
            id: Some(bid),
            name: b.name.clone(),
            person_id: b.person_id,
            konten: vec![konto],
            kredit_vertrag_id: Some(kredit),
            ..BetriebEingabe::default()
        },
    )
    .unwrap();
    let plan = vertraege::laden(&t.h, kredit)
        .unwrap()
        .tilgungsplan()
        .unwrap()
        .unwrap();
    assert!(plan[0].zins > Cent::NULL);
    let rate = buchen(
        &t.h,
        konto,
        date!(2026 - 11 - 02),
        -50_000,
        "Bank Erfunden",
        None,
    );
    let id = journal::posten_speichern(
        &t.h,
        &PostenEingabe {
            betrieb_id: bid,
            umsatz_id: Some(rate),
            art: "kreditrate".into(),
            ..PostenEingabe::default()
        },
    )
    .unwrap();
    let p = journal::posten_laden(&t.h, id).unwrap();
    assert_eq!(p.zins, plan[0].zins);
    assert_eq!(
        euer(&t.h, bid, 2026).summe(journal::SCHULDZINSEN),
        plan[0].zins
    );
    // Die Tilgung (Rate − Zins) ändert den Gewinn nicht.
    assert_eq!(euer(&t.h, bid, 2026).ausgaben, plan[0].zins);
}

#[test]
fn uebergabe_zugeklappt_nur_kurzform_statt_saetzen() {
    let t = haushalt();
    let bid = betrieb(&t.h, "Grafikdesign", vec![]);
    bar_ausgabe(&t.h, bid, "Papier", "03.11.2026", "20,00");
    let p = uebergabe::paket(&t.h, 2026, HEUTE).unwrap();
    for a in &p.abschnitte {
        // Kurzform nur, wo es einen Hinweis gibt – und immer kürzer als der Hinweis selbst.
        assert_eq!(a.hinweis.is_some(), a.hinweis_kurz.is_some(), "{}", a.titel);
        if let (Some(lang), Some(kurz)) = (&a.hinweis, &a.hinweis_kurz) {
            assert!(
                kurz.chars().count() <= 30 && kurz.len() < lang.len(),
                "{kurz}"
            );
        }
    }
    let privat = p.abschnitte.iter().find(|a| !a.betrieb).unwrap();
    assert_eq!(
        privat.hinweis_kurz.as_deref(),
        Some("nichts in der Steuermappe")
    );
    let betrieb = p.abschnitte.iter().find(|a| a.betrieb).unwrap();
    assert_eq!(betrieb.hinweis_kurz.as_deref(), Some("vorläufig"));
}
