//! Schritt 7 · A: Auswertungen. Nur erfundene Daten (kleiner Testhaushalt und Beispielhaushalt).
//!
//! Randfälle gezielt: Monatswechsel (31.10./01.11.), Stichtag heute eingeschlossen (30.11.),
//! Umbuchungen zählen nie, aufgeteilte Umsätze nur über ihre Teile, „vorläufig“ ohne Kontoauszug.

use kern::auswertung::{
    self, Abfrage, Darstellung, Gruppe, Kennzahl, abfrage, rechnen::AuswertungErgebnis, start,
};
use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::datum::Tag;
use kern::kategorien::{self, aufteilen, liste, summen, umbuchungen};
use kern::{Cent, Haushalt, ansicht, beispiel, rechnen};
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

struct Probe {
    _ordner: tempfile::TempDir,
    h: Haushalt,
    tom: i64,
    gem: i64,
    bar: i64,
    drogerie: i64,
}

fn konto(h: &Haushalt, name: &str, art: KontoArt, besitzer: &str, zugang: Zugang) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name,
            bank: "Testbank",
            art,
            besitzer,
            zugang,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 10 - 01),
            anfangssaldo: Cent::new(100_000),
        },
    )
    .unwrap()
}

fn buchen(
    h: &Haushalt,
    konto: i64,
    tag: Tag,
    cent: i64,
    gegenpartei: &str,
    kategorie: Option<&str>,
) -> i64 {
    let id = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: tag,
            betrag: Cent::new(cent),
            gegenpartei,
            verwendungszweck: "",
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie,
        },
    )
    .unwrap();
    buchungen::nach_dem_buchen(h, &[id]).unwrap();
    id
}

/// Tom (eigenes Konto), ein gemeinsames Girokonto, Bargeld.
fn haushalt() -> Probe {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    buchungen::person_anlegen(&h, "Tom").unwrap();
    buchungen::person_anlegen(&h, "Lena").unwrap();
    let tom = konto(&h, "Girokonto Tom", KontoArt::Giro, "Tom", Zugang::VonHand);
    let gem = konto(
        &h,
        "Gemeinschaftskonto",
        KontoArt::Giro,
        "gemeinsam",
        Zugang::VonHand,
    );
    let bar = konto(
        &h,
        "Bargeld",
        KontoArt::Bargeld,
        "gemeinsam",
        Zugang::VonHand,
    );
    // Monatswechsel: 31.10. gehört zum Oktober, 01.11. zum November.
    buchen(
        &h,
        gem,
        date!(2026 - 10 - 31),
        -5_000,
        "Supermarkt Beispiel",
        Some("Lebensmittel › Supermarkt"),
    );
    buchen(
        &h,
        gem,
        date!(2026 - 11 - 01),
        -3_000,
        "Supermarkt Beispiel",
        Some("Lebensmittel › Supermarkt"),
    );
    buchen(
        &h,
        tom,
        date!(2026 - 11 - 15),
        200_000,
        "Muster GmbH",
        Some("Gehalt"),
    );
    // Stichtag heute eingeschlossen.
    buchen(
        &h,
        tom,
        date!(2026 - 11 - 30),
        -6_000,
        "Tankstelle Nord",
        Some("Mobilität › Tanken"),
    );
    // Nach dem Zeitraum (vorgemerkt im Dezember) – zählt im November nicht.
    buchen(
        &h,
        tom,
        date!(2026 - 12 - 01),
        -1_000,
        "Tankstelle Nord",
        Some("Mobilität › Tanken"),
    );
    // Umbuchung Tom → gemeinsam: zählt nie.
    let a = buchen(
        &h,
        tom,
        date!(2026 - 11 - 20),
        -50_000,
        "Gemeinschaftskonto",
        None,
    );
    let b = buchen(
        &h,
        gem,
        date!(2026 - 11 - 20),
        50_000,
        "Girokonto Tom",
        None,
    );
    // Das Programm verbindet das Paar meist schon selbst.
    let _ = umbuchungen::verbinden(&h, a, b);
    // Bargeld geholt: Umbuchung auf das Bargeldkonto, zählt als Barabhebung, nicht als Ausgabe.
    let a = buchen(&h, gem, date!(2026 - 11 - 10), -10_000, "Geldautomat", None);
    let b = buchen(&h, bar, date!(2026 - 11 - 10), 10_000, "Abhebung", None);
    // Das Programm verbindet das Paar meist schon selbst.
    let _ = umbuchungen::verbinden(&h, a, b);
    // Aufgeteilt: 60 € Drogerie, 40 € Lebensmittel (Hauptkategorie, ohne Unterkategorie).
    let drogerie = buchen(
        &h,
        gem,
        date!(2026 - 11 - 12),
        -10_000,
        "Drogerie Beispiel",
        None,
    );
    aufteilen::aufteilen(
        &h,
        drogerie,
        &[
            aufteilen::TeilEingabe {
                betrag: Cent::new(6_000),
                kategorie_id: Some(kategorien::id_von(&h, "haushalt.drogerie").unwrap()),
                person_id: None,
                notiz: String::new(),
            },
            aufteilen::TeilEingabe {
                betrag: Cent::new(4_000),
                kategorie_id: Some(kategorien::id_von(&h, "lebensmittel").unwrap()),
                person_id: None,
                notiz: String::new(),
            },
        ],
    )
    .unwrap();
    Probe {
        _ordner: ordner,
        h,
        tom,
        gem,
        bar,
        drogerie,
    }
}

fn abfrage(kennzahl: Kennzahl, gruppe: Gruppe, zeitraum: &str) -> Abfrage {
    let mut a = Abfrage::neu(kennzahl, gruppe);
    a.zeitraum = zeitraum.into();
    a
}

fn wert<'a>(e: &'a AuswertungErgebnis, spalte: &str) -> &'a auswertung::rechnen::Wert {
    let i = e
        .spalten
        .iter()
        .position(|s| s.schluessel == spalte)
        .unwrap_or_else(|| {
            panic!(
                "Spalte {spalte} fehlt: {:?}",
                e.spalten.iter().map(|s| &s.schluessel).collect::<Vec<_>>()
            )
        });
    e.reihen[0].werte[i].as_ref().unwrap()
}

fn spalte_von(h: &Haushalt, kennung: &str) -> String {
    format!("kategorie:{}", kategorien::id_von(h, kennung).unwrap())
}

#[test]
fn ausgaben_nach_kategorie_mit_monatswechsel_stichtag_umbuchung_und_aufteilung() {
    let p = haushalt();
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieser_monat"),
    )
    .unwrap();
    assert_eq!(e.darstellung, Darstellung::Ring);
    // Lebensmittel: 30 € am 01.11. + 40 € Teil der Drogerie-Buchung; der 31.10. zählt nicht.
    assert_eq!(
        wert(&e, &spalte_von(&p.h, "lebensmittel"))
            .kennzahl
            .betrag
            .text,
        "−70,00 €"
    );
    assert_eq!(
        wert(&e, &spalte_von(&p.h, "haushalt")).kennzahl.betrag.text,
        "−60,00 €"
    );
    // Tanken am 30.11. (heute) zählt, am 01.12. nicht.
    assert_eq!(
        wert(&e, &spalte_von(&p.h, "mobilitaet"))
            .kennzahl
            .betrag
            .text,
        "−60,00 €"
    );
    // Umbuchungen (500 € an das Gemeinschaftskonto, 100 € Bargeld) zählen nicht.
    let summe = e.summe.as_ref().unwrap();
    assert_eq!(summe.betrag.cent, -19_000);
    assert_eq!(e.spalten.len(), 3);
    // Höhen über null, Anteile ganze Prozent.
    assert_eq!(wert(&e, &spalte_von(&p.h, "lebensmittel")).hoehe, 7_000);
    assert_eq!(
        wert(&e, &spalte_von(&p.h, "lebensmittel"))
            .anteil
            .as_deref(),
        Some("37 %")
    );
    // Größte zuerst.
    assert_eq!(e.spalten[0].text, "Lebensmittel");
    // Aufklappen: Lebensmittel › Supermarkt und „ohne Unterkategorie“.
    let lm = e.spalten.iter().find(|s| s.text == "Lebensmittel").unwrap();
    let unter: Vec<(&str, &str)> = lm
        .unter
        .iter()
        .map(|u| (u.text.as_str(), u.wert.kennzahl.betrag.text.as_str()))
        .collect();
    assert_eq!(
        unter,
        [
            ("ohne Unterkategorie", "−40,00 €"),
            ("Supermarkt", "−30,00 €")
        ]
    );
    // Rechenweg je Wert: nach Unterkategorien, zusammen der Wert.
    let w = wert(&e, &spalte_von(&p.h, "lebensmittel"));
    let summe_rechenweg: i64 = w.kennzahl.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(summe_rechenweg, w.kennzahl.betrag.cent);
}

#[test]
fn gleiche_zahl_wie_in_buchungen() {
    let p = haushalt();
    let buchungen = liste::ansicht(
        &p.h,
        HEUTE,
        &liste::Anfrage {
            monat: Some("2026-11".into()),
            ..Default::default()
        },
    )
    .unwrap();
    for (kennzahl, vergleich) in [
        (Kennzahl::Ausgaben, &buchungen.ausgaben),
        (Kennzahl::Einnahmen, &buchungen.einnahmen),
    ] {
        let e = auswertung::rechnen(
            &p.h,
            HEUTE,
            &abfrage(kennzahl, Gruppe::Kategorie, "dieser_monat"),
        )
        .unwrap();
        let s = e.summe.unwrap();
        assert_eq!(s.schluessel, vergleich.schluessel);
        assert_eq!(s.betrag, vergleich.betrag);
    }
    // Segment „Lebensmittel“ = Ausgaben in Buchungen mit Filter Lebensmittel (gleicher Name, gleicher Text).
    let lebensmittel = kategorien::id_von(&p.h, "lebensmittel").unwrap();
    let gefiltert = liste::ansicht(
        &p.h,
        HEUTE,
        &liste::Anfrage {
            monat: Some("2026-11".into()),
            kategorie: lebensmittel.to_string(),
            ..Default::default()
        },
    )
    .unwrap();
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieser_monat"),
    )
    .unwrap();
    let w = wert(&e, &format!("kategorie:{lebensmittel}"));
    assert_eq!(w.kennzahl.schluessel, gefiltert.ausgaben.schluessel);
    assert_eq!(w.kennzahl.betrag, gefiltert.ausgaben.betrag);
    // Ein Monat im Verlauf = derselbe Monat in Buchungen.
    let verlauf = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    let nov = wert(&verlauf, "monat:2026-11");
    assert_eq!(nov.kennzahl.schluessel, buchungen.ausgaben.schluessel);
    assert_eq!(nov.kennzahl.betrag, buchungen.ausgaben.betrag);
    // Mit Personenfilter ebenso.
    let mut a = abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "2026-11");
    a.person = "person:1".into();
    let tom = auswertung::rechnen(&p.h, HEUTE, &a).unwrap();
    let f = summen::Filter {
        person: summen::PersonFilter::Person(1),
        ..summen::Filter::zeitraum(date!(2026 - 11 - 01), date!(2026 - 11 - 30))
    };
    let (_, aus) = summen::einnahmen_ausgaben(&p.h, &f).unwrap();
    assert_eq!(tom.summe.unwrap(), aus);
    assert_eq!(aus.betrag.text, "−60,00 €");
}

#[test]
fn verlauf_je_monat_ohne_monate_vor_dem_ersten_konto_und_nach_heute() {
    let p = haushalt();
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    let spalten: Vec<&str> = e.spalten.iter().map(|s| s.schluessel.as_str()).collect();
    assert_eq!(spalten, ["monat:2026-10", "monat:2026-11"]);
    assert_eq!(e.spalten[1].kurz, "Nov.");
    assert_eq!(wert(&e, "monat:2026-10").kennzahl.betrag.text, "−50,00 €");
    assert_eq!(wert(&e, "monat:2026-11").kennzahl.betrag.text, "−190,00 €");
    assert!(
        e.hinweise
            .iter()
            .any(|h| h.text.contains("Anfangssaldo vom 01.10.2026"))
    );
    assert!(
        e.hinweise
            .iter()
            .any(|h| h.text.contains("läuft noch bis 31.12.2026"))
    );
    // Achse aus dem Kern, mit Texten.
    assert!(e.skala.max >= 19_000);
    assert_eq!(e.skala.striche[0].text, "0 €");

    // Wochen: KW 48 beginnt am Montag, dem 23.11., und reicht bis Sonntag 29.11.; der 30.11. ist KW 49.
    let w = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Woche, "dieser_monat"),
    )
    .unwrap();
    let kw49 = w.spalten.iter().position(|s| s.kurz == "KW 49").unwrap();
    assert_eq!(
        w.reihen[0].werte[kw49]
            .as_ref()
            .unwrap()
            .kennzahl
            .betrag
            .text,
        "−60,00 €"
    );
    assert_eq!(w.spalten.first().unwrap().schluessel, "woche:2026-10-26");
}

#[test]
fn einnahmen_und_ausgaben_ueberschuss_und_barabhebungen() {
    let p = haushalt();
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(
            Kennzahl::EinnahmenAusgaben,
            Gruppe::Monat,
            "letzte_3_monate",
        ),
    )
    .unwrap();
    assert_eq!(e.reihen.len(), 2);
    assert_eq!(e.reihen[0].name, "Einnahmen");
    let nov = e
        .spalten
        .iter()
        .position(|s| s.schluessel == "monat:2026-11")
        .unwrap();
    assert_eq!(
        e.reihen[0].werte[nov]
            .as_ref()
            .unwrap()
            .kennzahl
            .betrag
            .text,
        "2.000,00 €"
    );
    assert_eq!(e.reihen[1].werte[nov].as_ref().unwrap().hoehe, 19_000);
    assert_eq!(e.weitere.len(), 3);
    assert_eq!(e.weitere[2].betrag.text, "1.760,00 €");

    let u = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ueberschuss, Gruppe::Monat, "letzte_3_monate"),
    )
    .unwrap();
    assert_eq!(wert(&u, "monat:2026-10").hoehe, -5_000);
    assert_eq!(wert(&u, "monat:2026-11").kennzahl.betrag.text, "1.810,00 €");
    assert!(u.skala.min < 0);

    let b = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Barabhebungen, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert_eq!(wert(&b, "monat:2026-11").kennzahl.betrag.text, "−100,00 €");
    assert_eq!(wert(&b, "monat:2026-10").kennzahl.betrag.cent, 0);
}

#[test]
fn personen_konten_und_gegenparteien() {
    let p = haushalt();
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Person, "dieser_monat"),
    )
    .unwrap();
    assert_eq!(wert(&e, "person:1").kennzahl.betrag.text, "−60,00 €");
    assert_eq!(
        wert(&e, "person:gemeinsam").kennzahl.betrag.text,
        "−130,00 €"
    );
    let k = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Konto, "dieser_monat"),
    )
    .unwrap();
    assert_eq!(
        wert(&k, &format!("konto:{}", p.tom)).kennzahl.schluessel,
        format!("ausgaben:2026-11-01:2026-11-30|konto={}", p.tom)
    );
    assert_eq!(
        wert(&k, &format!("konto:{}", p.gem)).kennzahl.betrag.text,
        "−130,00 €"
    );
    let g = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Gegenpartei, "dieser_monat"),
    )
    .unwrap();
    assert_eq!(g.spalten[0].text, "Drogerie Beispiel");
    assert_eq!(g.spalten.len(), 3);
}

#[test]
fn kontostand_verlauf_mit_gleicher_zahl_am_stichtag() {
    let p = haushalt();
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Kontostand, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert_eq!(e.darstellung, Darstellung::Linie);
    assert!(!e.buchungen_moeglich);
    let heute = rechnen::auf_allen_konten(&p.h, HEUTE).unwrap();
    let nov = wert(&e, "monat:2026-11");
    assert_eq!(nov.kennzahl.schluessel, "auf_allen_konten");
    assert_eq!(nov.kennzahl.betrag, heute.betrag);
    let okt = wert(&e, "monat:2026-10");
    assert_eq!(okt.kennzahl.schluessel, "auf_allen_konten:2026-10-31");
    assert_eq!(
        okt.kennzahl.betrag,
        rechnen::auf_allen_konten(&p.h, date!(2026 - 10 - 31))
            .unwrap()
            .betrag
    );
    // Drei Konten zu je 1.000 € Anfangssaldo, im Oktober nur 50 € ausgegeben.
    assert_eq!(okt.kennzahl.betrag.text, "2.950,00 €");
    // Je Konto: der Stand des Kontos wie in Geld › Konten.
    let mut a = abfrage(Kennzahl::Kontostand, Gruppe::Monat, "dieses_jahr");
    a.aufteilung = Some(Gruppe::Konto);
    let je = auswertung::rechnen(&p.h, HEUTE, &a).unwrap();
    assert_eq!(je.reihen.len(), 3);
    let bar = je
        .reihen
        .iter()
        .find(|r| r.schluessel == format!("konto:{}", p.bar))
        .unwrap();
    let w = bar.werte.last().unwrap().as_ref().unwrap();
    assert_eq!(w.kennzahl.schluessel, format!("kontostand:{}", p.bar));
    assert_eq!(
        w.kennzahl.betrag,
        rechnen::kontostand(&p.h, p.bar, HEUTE).unwrap().betrag
    );
    // Kontostand nach Kategorie gibt es nicht: angepasst, mit Satz.
    let k = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Kontostand, Gruppe::Kategorie, "dieses_jahr"),
    )
    .unwrap();
    assert_eq!(k.abfrage.gruppe, Gruppe::Monat);
    assert!(
        k.hinweise
            .iter()
            .any(|h| h.text.contains("nicht nach Kategorie"))
    );
}

#[test]
fn vorlaeufig_ohne_kontoauszug() {
    let p = haushalt();
    let giro = konto(
        &p.h,
        "Girokonto Lena",
        KontoArt::Giro,
        "Lena",
        Zugang::Auszug,
    );
    buchungen::nachweis_erfassen(
        &p.h,
        giro,
        date!(2026 - 10 - 31),
        Cent::new(100_000),
        "test",
    )
    .unwrap();
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert!(e.vorlaeufig);
    assert!(wert(&e, "monat:2026-11").vorlaeufig);
    assert!(
        !wert(&e, "monat:2026-10").vorlaeufig,
        "Oktober ist durch den Auszug bis 31.10. belegt"
    );
    let h = &e.hinweise[0];
    assert_eq!(h.ton, "achtung");
    assert!(
        h.text.contains("Girokonto Lena (belegt bis 31.10.2026)"),
        "{}",
        h.text
    );
    // Das exportierte Bild trägt Datenstand und denselben Satz (Bild ohne die Seite drumherum).
    assert_eq!(e.bild.stand, "Datenstand 30.11.2026");
    assert_eq!(e.bild.vorlaeufig.as_deref(), Some(h.text.as_str()));
    // Das Konto eines anderen Filters macht nichts vorläufig.
    let mut a = abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr");
    a.konto = Some(p.tom);
    let ohne = auswertung::rechnen(&p.h, HEUTE, &a).unwrap();
    assert!(!ohne.vorlaeufig);
    assert_eq!(ohne.bild.vorlaeufig, None);
    assert_eq!(ohne.bild.stand, "Datenstand 30.11.2026");
}

#[test]
fn buchungen_hinter_einem_wert() {
    let p = haushalt();
    let a = abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieser_monat");
    let spalte = spalte_von(&p.h, "lebensmittel");
    let b = auswertung::buchungen(&p.h, HEUTE, &a, &spalte, "").unwrap();
    assert_eq!(b.wert.kennzahl.betrag.text, "−70,00 €");
    let betraege: Vec<&str> = b.zeilen.iter().map(|z| z.betrag.text.as_str()).collect();
    // Aufgeteilt: nur der Teil für Lebensmittel.
    assert_eq!(betraege, ["−40,00 €", "−30,00 €"]);
    assert_eq!(b.zeilen[0].id, p.drogerie);
    // Unterzeile.
    let sm = format!(
        "unterkategorie:{}",
        kategorien::id_von(&p.h, "lebensmittel.supermarkt").unwrap()
    );
    let b = auswertung::buchungen(&p.h, HEUTE, &a, &sm, "").unwrap();
    assert_eq!(b.zeilen.len(), 1);
    // Reihe im Verlauf.
    let ea = abfrage(Kennzahl::EinnahmenAusgaben, Gruppe::Monat, "dieser_monat");
    let b = auswertung::buchungen(&p.h, HEUTE, &ea, "monat:2026-11", "einnahmen").unwrap();
    assert_eq!(b.zeilen.len(), 1);
    assert_eq!(b.zeilen[0].betrag.text, "+2.000,00 €");
    // Kontostand hat keine Buchungen je Wert.
    assert!(
        auswertung::buchungen(
            &p.h,
            HEUTE,
            &abfrage(Kennzahl::Kontostand, Gruppe::Monat, "dieses_jahr"),
            "monat:2026-11",
            ""
        )
        .is_err()
    );
}

#[test]
fn mehrere_kategorien_und_text() {
    let p = haushalt();
    let mut a = abfrage(Kennzahl::Ausgaben, Gruppe::Unterkategorie, "dieser_monat");
    a.kategorien = vec!["mobilitaet.tanken".into(), "haushalt".into()];
    let e = auswertung::rechnen(&p.h, HEUTE, &a).unwrap();
    assert_eq!(e.summe.as_ref().unwrap().betrag.text, "−120,00 €");
    assert!(e.summe.unwrap().schluessel.contains("|kategorien="));
    assert_eq!(e.titel, "Ausgaben für Tanken, Haushalt nach Unterkategorie");
    let mut t = abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr");
    t.text = "supermarkt".into();
    let e = auswertung::rechnen(&p.h, HEUTE, &t).unwrap();
    assert_eq!(wert(&e, "monat:2026-10").kennzahl.betrag.text, "−50,00 €");
    assert_eq!(wert(&e, "monat:2026-11").kennzahl.betrag.text, "−30,00 €");
    // Gestapelt nach Kategorie: Reihen je Kategorie, Summe je Monat stimmt.
    let mut s = abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr");
    s.aufteilung = Some(Gruppe::Kategorie);
    let e = auswertung::rechnen(&p.h, HEUTE, &s).unwrap();
    assert_eq!(e.darstellung, Darstellung::Gestapelt);
    let nov = e
        .spalten
        .iter()
        .position(|x| x.schluessel == "monat:2026-11")
        .unwrap();
    let zusammen: i64 = e
        .reihen
        .iter()
        .filter_map(|r| r.werte[nov].as_ref())
        .map(|w| w.kennzahl.betrag.cent)
        .sum();
    assert_eq!(zusammen, -19_000);
}

#[test]
fn strenge_pruefung() {
    let p = haushalt();
    let mut a = abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieses_jahr");
    a.kategorien = vec!["gibtsnicht".into()];
    assert!(auswertung::rechnen(&p.h, HEUTE, &a).is_err());
    let mut a = abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "irgendwann");
    assert!(auswertung::rechnen(&p.h, HEUTE, &a).is_err());
    a.zeitraum = "2026".into();
    a.konto = Some(999);
    assert!(auswertung::rechnen(&p.h, HEUTE, &a).is_err());
    a.konto = None;
    a.person = "person:99".into();
    assert!(auswertung::rechnen(&p.h, HEUTE, &a).is_err());
    // Unpassende Darstellung: die erste passende.
    let mut a = abfrage(Kennzahl::Ueberschuss, Gruppe::Konto, "2026");
    a.darstellung = Some(Darstellung::Ring);
    assert_eq!(
        auswertung::rechnen(&p.h, HEUTE, &a).unwrap().darstellung,
        Darstellung::Balken
    );
    // Ein deutscher Zeitraum wird in feste Form gebracht.
    let a = abfrage(
        Kennzahl::Ausgaben,
        Gruppe::Kategorie,
        "01.11.2026..30.11.2026",
    );
    assert_eq!(
        auswertung::rechnen(&p.h, HEUTE, &a)
            .unwrap()
            .abfrage
            .zeitraum,
        "2026-11"
    );
}

#[test]
fn stichworte_ohne_ki() {
    let p = haushalt();
    let e = auswertung::erkennen(&p.h, HEUTE, "Tanken 2026 je Monat").unwrap();
    assert!(e.etwas);
    assert_eq!(e.abfrage.kennzahl, Kennzahl::Ausgaben);
    assert_eq!(e.abfrage.gruppe, Gruppe::Monat);
    assert_eq!(e.abfrage.zeitraum, "2026");
    assert_eq!(e.abfrage.kategorien, ["mobilitaet.tanken"]);
    assert!(
        e.verstanden
            .contains(&"Kategorie: Mobilität › Tanken".to_string())
    );

    let e = auswertung::erkennen(
        &p.h,
        HEUTE,
        "Was hat Tom letzten Monat für Lebensmittel ausgegeben?",
    )
    .unwrap();
    assert_eq!(e.abfrage.person, "person:1");
    assert_eq!(e.abfrage.zeitraum, "letzter_monat");
    assert_eq!(e.abfrage.kategorien, ["lebensmittel"]);

    let e =
        auswertung::erkennen(&p.h, HEUTE, "Einnahmen und Ausgaben der letzten 6 Monate").unwrap();
    assert_eq!(e.abfrage.kennzahl, Kennzahl::EinnahmenAusgaben);
    assert_eq!(e.abfrage.zeitraum, "letzte_6_monate");
    assert_eq!(e.abfrage.gruppe, Gruppe::Monat);

    let e = auswertung::erkennen(
        &p.h,
        HEUTE,
        "Ausgaben im Dezember nach Kategorie als Tabelle",
    )
    .unwrap();
    // Dezember liegt nach dem heutigen November: gemeint ist der Dezember des Vorjahres.
    assert_eq!(e.abfrage.zeitraum, "2025-12");
    assert_eq!(e.abfrage.darstellung, Some(Darstellung::Tabelle));

    let e = auswertung::erkennen(&p.h, HEUTE, "Ausgaben bei Supermarkt Beispiel je Woche").unwrap();
    assert_eq!(e.abfrage.text, "Supermarkt Beispiel");
    assert_eq!(e.abfrage.gruppe, Gruppe::Woche);

    let e = auswertung::erkennen(&p.h, HEUTE, "Wie viel Bargeld haben wir abgehoben?").unwrap();
    assert_eq!(e.abfrage.kennzahl, Kennzahl::Barabhebungen);
    assert!(e.abfrage.kategorien.is_empty());

    let e = auswertung::erkennen(&p.h, HEUTE, "Kontostand im Verlauf").unwrap();
    assert_eq!(e.abfrage.kennzahl, Kennzahl::Kontostand);
    assert_eq!(e.abfrage.gruppe, Gruppe::Monat);

    let e = auswertung::erkennen(&p.h, HEUTE, "Hallo").unwrap();
    assert!(!e.etwas);
    // Jede erkannte Abfrage lässt sich rechnen.
    assert!(auswertung::rechnen(&p.h, HEUTE, &e.abfrage).is_ok());
}

#[test]
fn start_kacheln_speichern_anordnen_loeschen() {
    let p = haushalt();
    let oben = vec![(
        "auf_allen_konten".to_string(),
        "Auf allen Konten".to_string(),
        Some("auf_allen_konten".to_string()),
    )];
    let standard = start::anordnung(&p.h, &oben).unwrap();
    let kennungen: Vec<&str> = standard.iter().map(|k| k.kennung.as_str()).collect();
    assert_eq!(kennungen, ["auf_allen_konten", "zu_erledigen", "konten"]);
    assert!(standard.iter().all(|k| k.sichtbar));

    let mut a = abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr");
    a.kategorien = vec!["mobilitaet.tanken".into()];
    assert!(start::speichern(&p.h, HEUTE, "  ", &a).is_err());
    let id = start::speichern(&p.h, HEUTE, "Tanken je Monat", &a).unwrap();
    let liste = start::anordnung(&p.h, &oben).unwrap();
    let kachel = liste.last().unwrap();
    assert_eq!(kachel.kennung, format!("auswertung:{id}"));
    assert_eq!(kachel.bereich, "haupt");
    assert_eq!(
        kachel.abfrage.as_ref().unwrap().kategorien,
        ["mobilitaet.tanken"]
    );
    assert!(start::gespeicherte(&p.h).unwrap()[0].auf_start);

    // Umsortieren und ausblenden.
    let neu = vec![
        start::KachelEingabe {
            kennung: "auf_allen_konten".into(),
            sichtbar: true,
            bereich: "oben".into(),
        },
        start::KachelEingabe {
            kennung: format!("auswertung:{id}"),
            sichtbar: true,
            bereich: "seite".into(),
        },
        start::KachelEingabe {
            kennung: "konten".into(),
            sichtbar: false,
            bereich: "seite".into(),
        },
        start::KachelEingabe {
            kennung: "zu_erledigen".into(),
            sichtbar: true,
            bereich: "haupt".into(),
        },
    ];
    start::anordnung_speichern(&p.h, &neu).unwrap();
    let liste = start::anordnung(&p.h, &oben).unwrap();
    let kennungen: Vec<&str> = liste.iter().map(|k| k.kennung.as_str()).collect();
    assert_eq!(
        kennungen,
        [
            "auf_allen_konten",
            &format!("auswertung:{id}"),
            "konten",
            "zu_erledigen"
        ]
    );
    assert!(!liste[2].sichtbar);
    assert_eq!(liste[1].bereich, "seite");
    // Kennzahlen bleiben oben; Unbekanntes wird abgelehnt.
    let falsch = vec![start::KachelEingabe {
        kennung: "auf_allen_konten".into(),
        sichtbar: true,
        bereich: "haupt".into(),
    }];
    assert!(start::anordnung_speichern(&p.h, &falsch).is_err());
    let falsch = vec![start::KachelEingabe {
        kennung: "auswertung:999".into(),
        sichtbar: true,
        bereich: "haupt".into(),
    }];
    assert!(start::anordnung_speichern(&p.h, &falsch).is_err());
    // Löschen nimmt die Kachel mit.
    start::loeschen(&p.h, id).unwrap();
    assert!(
        start::anordnung(&p.h, &oben)
            .unwrap()
            .iter()
            .all(|k| !k.kennung.starts_with("auswertung"))
    );
    start::anordnung_zuruecksetzen(&p.h).unwrap();
    assert!(
        start::anordnung(&p.h, &oben)
            .unwrap()
            .iter()
            .all(|k| k.sichtbar)
    );
}

#[test]
fn beispielhaushalt_gleiche_zahl_wie_start_und_buchungen() {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let start = ansicht::start(&h, heute).unwrap();
    let e = auswertung::rechnen(
        &h,
        heute,
        &abfrage(Kennzahl::Kontostand, Gruppe::Woche, "dieses_jahr"),
    )
    .unwrap();
    let auf_allen = start
        .kennzahlen
        .iter()
        .find(|k| k.schluessel == "auf_allen_konten")
        .unwrap();
    assert_eq!(e.summe.as_ref().unwrap().betrag, auf_allen.betrag);
    assert_eq!(e.summe.as_ref().unwrap().schluessel, "auf_allen_konten");
    // Die Kacheln oben kennen ihre Kennzahl.
    assert!(
        start.kacheln.iter().any(|k| k.kennung == "auf_allen_konten"
            && k.schluessel.as_deref() == Some("auf_allen_konten"))
    );
    assert!(start.kacheln.iter().any(|k| k.kennung == "zu_erledigen"));

    let buchungen = liste::ansicht(&h, heute, &liste::Anfrage::default()).unwrap();
    for f in auswertung::ansichten::fertige(&h).unwrap() {
        let mut a = f.abfrage.clone();
        a.zeitraum = "dieser_monat".into();
        let e = auswertung::rechnen(&h, heute, &a).unwrap_or_else(|x| panic!("{}: {x}", f.titel));
        assert!(e.leer.is_none(), "{} ist leer", f.titel);
        if a.kennzahl == Kennzahl::Ausgaben && a.kategorien.is_empty() {
            assert_eq!(
                e.summe.as_ref().unwrap().betrag,
                buchungen.ausgaben.betrag,
                "{}",
                f.titel
            );
            assert_eq!(
                e.summe.as_ref().unwrap().schluessel,
                buchungen.ausgaben.schluessel
            );
        }
        // Keine Farbe doppelt: höchstens sieben farbige Segmente, der Rest grau („Übrige“).
        let farben: Vec<u8> = e
            .spalten
            .iter()
            .map(|s| s.farbe)
            .filter(|f| *f < 8)
            .collect();
        let einzeln: std::collections::HashSet<u8> = farben.iter().copied().collect();
        assert!(
            e.zeitachse || farben.len() == einzeln.len(),
            "{}: {farben:?}",
            f.titel
        );
        // Jeder Wert hat einen Rechenweg, dessen Zeilen (ohne „davon vorgemerkt“) den Wert ergeben.
        for r in &e.reihen {
            for w in r.werte.iter().flatten().filter(|w| w.anzahl > 0) {
                let s: i64 = w
                    .kennzahl
                    .rechenweg
                    .iter()
                    .filter(|z| !z.text.starts_with("davon"))
                    .map(|z| z.betrag.cent)
                    .sum();
                assert_eq!(
                    s, w.kennzahl.betrag.cent,
                    "{} · {}",
                    f.titel, w.kennzahl.titel
                );
            }
        }
    }
    // Der Beispielhaushalt hat Barabhebungen und Tanken.
    let b = auswertung::rechnen(
        &h,
        heute,
        &abfrage(Kennzahl::Barabhebungen, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert!(b.summe.unwrap().betrag.cent < 0);
    let e = auswertung::erkennen(&h, heute, "Tanken 2026 je Monat").unwrap();
    let t = auswertung::rechnen(&h, heute, &e.abfrage).unwrap();
    assert!(t.summe.unwrap().betrag.cent < 0);
    // Ein Wert, der in mehreren Ansichten vorkommt, hat überall denselben Namen und Text.
    let nach_kategorie = auswertung::rechnen(
        &h,
        heute,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieser_monat"),
    )
    .unwrap();
    let mut verlauf_abfrage = abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieser_monat");
    verlauf_abfrage.aufteilung = Some(Gruppe::Kategorie);
    let verlauf = auswertung::rechnen(&h, heute, &verlauf_abfrage).unwrap();
    let mut namen = std::collections::HashMap::new();
    for e in [&nach_kategorie, &verlauf] {
        for w in e.reihen.iter().flat_map(|r| r.werte.iter().flatten()) {
            let alt = namen.insert(
                w.kennzahl.schluessel.clone(),
                w.kennzahl.betrag.text.clone(),
            );
            if let Some(alt) = alt {
                assert_eq!(alt, w.kennzahl.betrag.text, "{}", w.kennzahl.schluessel);
            }
        }
    }
    let lebensmittel = nach_kategorie
        .spalten
        .iter()
        .position(|s| s.text == "Lebensmittel")
        .unwrap();
    let schluessel = &nach_kategorie.reihen[0].werte[lebensmittel]
        .as_ref()
        .unwrap()
        .kennzahl
        .schluessel;
    assert!(
        verlauf
            .reihen
            .iter()
            .flat_map(|r| r.werte.iter().flatten())
            .any(|w| &w.kennzahl.schluessel == schluessel)
    );
    let _ = abfrage::ZEITRAEUME;
}

// ── Review 3 (Paket r3-3) ──────────────────────────────────────────────────

fn konto_ab(h: &Haushalt, name: &str, anfang: Tag) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name,
            bank: "Testbank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::VonHand,
            haushaltskonto: true,
            anfangsdatum: anfang,
            anfangssaldo: Cent::new(50_000),
        },
    )
    .unwrap()
}

fn leerer_haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    (ordner, h)
}

/// Befund 11: Anfangsdatum am Monatsletzten (30.09.) – der September hat keine Buchungen und darf
/// nicht als 0,00 € erscheinen. Der Kontostand am 30.09. ist dagegen eine echte Zahl.
#[test]
fn anfangsdatum_am_monatsletzten_ohne_erfundene_null() {
    let (_o, h) = leerer_haushalt();
    let k = konto_ab(&h, "Gemeinschaftskonto", date!(2026 - 09 - 30));
    buchen(
        &h,
        k,
        date!(2026 - 10 - 01),
        -2_000,
        "Bäckerei Krume",
        Some("Lebensmittel"),
    );
    buchen(
        &h,
        k,
        date!(2026 - 11 - 02),
        10_000,
        "Muster GmbH",
        Some("Gehalt"),
    );
    for kennzahl in [
        Kennzahl::EinnahmenAusgaben,
        Kennzahl::Ueberschuss,
        Kennzahl::Ausgaben,
        Kennzahl::Barabhebungen,
    ] {
        let e = auswertung::rechnen(&h, HEUTE, &abfrage(kennzahl, Gruppe::Monat, "dieses_jahr"))
            .unwrap();
        let spalten: Vec<&str> = e.spalten.iter().map(|s| s.schluessel.as_str()).collect();
        assert_eq!(spalten, ["monat:2026-10", "monat:2026-11"], "{kennzahl:?}");
        assert!(
            e.hinweise
                .iter()
                .any(|h| h.text.contains("Anfangssaldo vom 30.09.2026")),
            "{:?}",
            e.hinweise
        );
    }
    // Wochen: die KW 40 (28.09.–04.10.) hat den 01.10. und bleibt; KW 39 fällt weg.
    let w = auswertung::rechnen(
        &h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Woche, "2026-09-01..2026-10-31"),
    )
    .unwrap();
    assert_eq!(w.spalten[0].schluessel, "woche:2026-09-28");
    // Der Kontostand am 30.09. ist der Anfangssaldo – eine echte Zahl, der September bleibt.
    let st = auswertung::rechnen(
        &h,
        HEUTE,
        &abfrage(Kennzahl::Kontostand, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert_eq!(st.spalten[0].schluessel, "monat:2026-09");
    // Eine Buchung am Tag des Anfangssaldos ist echte Information: Der September erscheint.
    buchen(
        &h,
        k,
        date!(2026 - 09 - 30),
        -500,
        "Kiosk",
        Some("Lebensmittel"),
    );
    let e = auswertung::rechnen(
        &h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert_eq!(e.spalten[0].schluessel, "monat:2026-09");
    assert_eq!(wert(&e, "monat:2026-09").kennzahl.betrag.text, "−5,00 €");
}

/// Befund 17d: Kalenderwochen über den Jahreswechsel (2026 hat 53 Wochen).
#[test]
fn kalenderwochen_ueber_den_jahreswechsel() {
    let (_o, h) = leerer_haushalt();
    let k = konto_ab(&h, "Gemeinschaftskonto", date!(2026 - 10 - 01));
    buchen(
        &h,
        k,
        date!(2026 - 12 - 27),
        -1_000,
        "Bäckerei Krume",
        Some("Lebensmittel"),
    );
    buchen(
        &h,
        k,
        date!(2026 - 12 - 31),
        -2_000,
        "Bäckerei Krume",
        Some("Lebensmittel"),
    );
    buchen(
        &h,
        k,
        date!(2027 - 01 - 03),
        -3_000,
        "Bäckerei Krume",
        Some("Lebensmittel"),
    );
    buchen(
        &h,
        k,
        date!(2027 - 01 - 04),
        -4_000,
        "Bäckerei Krume",
        Some("Lebensmittel"),
    );
    let heute = date!(2027 - 01 - 20);
    let e = auswertung::rechnen(
        &h,
        heute,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Woche, "2026-12-21..2027-01-10"),
    )
    .unwrap();
    let kurz: Vec<&str> = e.spalten.iter().map(|s| s.kurz.as_str()).collect();
    assert_eq!(kurz, ["KW 52", "KW 53", "KW 1"]);
    assert_eq!(e.spalten[1].schluessel, "woche:2026-12-28");
    assert_eq!(e.spalten[1].text, "KW 53 (28.12. – 03.01.2027)");
    assert_eq!(e.spalten[2].text, "KW 1 (04.01. – 10.01.2027)");
    // Silvester und der 03.01. liegen in derselben Woche.
    assert_eq!(
        wert(&e, "woche:2026-12-28").kennzahl.betrag.text,
        "−50,00 €"
    );
    assert_eq!(
        wert(&e, "woche:2026-12-21").kennzahl.betrag.text,
        "−10,00 €"
    );
    assert_eq!(
        wert(&e, "woche:2027-01-04").kennzahl.betrag.text,
        "−40,00 €"
    );
    // Der Wert der Woche hat den Namen ihres Zeitraums – über das Jahresende hinweg.
    assert_eq!(
        wert(&e, "woche:2026-12-28").kennzahl.schluessel,
        "ausgaben:2026-12-28:2027-01-03"
    );
    let summe: i64 = e.reihen[0]
        .werte
        .iter()
        .flatten()
        .map(|w| w.kennzahl.betrag.cent)
        .sum();
    assert_eq!(summe, e.summe.unwrap().betrag.cent);
}

/// Befund 29: angeschnittene Wochen ehrlich beschriften.
#[test]
fn angeschnittene_wochen_ehrlich_beschriftet() {
    let p = haushalt();
    let w = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Woche, "dieser_monat"),
    )
    .unwrap();
    let texte: Vec<&str> = w.spalten.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texte.first().unwrap(), &"KW 44 (nur 01.11.)");
    assert_eq!(texte[1], "KW 45 (02.11. – 08.11.2026)");
    assert_eq!(texte.last().unwrap(), &"KW 49 (nur 30.11.)");
    // Laufende Woche: kein Datum in der Zukunft.
    let st = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Kontostand, Gruppe::Woche, "dieses_jahr"),
    )
    .unwrap();
    assert_eq!(st.spalten.last().unwrap().text, "KW 49 (nur 30.11., heute)");
    let donnerstag = date!(2026 - 11 - 26);
    let st = auswertung::rechnen(
        &p.h,
        donnerstag,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Woche, "dieser_monat"),
    )
    .unwrap();
    assert_eq!(st.spalten.last().unwrap().text, "KW 48 (23.11. bis heute)");
}

/// Befund 12: eine Regel für „vorläufig“ – Kopfleiste, Konten und Auswertungen.
#[test]
fn vorlaeufig_eine_regel_fuer_konten_und_auswertungen() {
    let p = haushalt();
    let giro = konto(
        &p.h,
        "Girokonto Lena",
        KontoArt::Giro,
        "Lena",
        Zugang::Auszug,
    );
    // Kontoauszug bis 20.11.: zehn Tage fehlen – nicht vorläufig, nur „noch nicht belegt“.
    buchungen::nachweis_erfassen(
        &p.h,
        giro,
        date!(2026 - 11 - 20),
        Cent::new(100_000),
        "test",
    )
    .unwrap();
    let konten = ansicht::konten(&p.h, HEUTE).unwrap();
    let zeile = konten.konten.iter().find(|k| k.id == giro).unwrap();
    assert_eq!(zeile.zustand, "gut");
    let start = ansicht::start(&p.h, HEUTE).unwrap();
    assert!(
        !start.datenstand.contains("vorläufig"),
        "{}",
        start.datenstand
    );
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert!(!e.vorlaeufig);
    assert!(!wert(&e, "monat:2026-11").vorlaeufig);
    assert!(e.hinweise.iter().all(|h| h.ton != "achtung"));
    let belegt = e
        .hinweise
        .iter()
        .find(|h| h.text.starts_with("Noch nicht durch Kontoauszüge belegt"))
        .unwrap();
    assert!(
        belegt.text.contains("Girokonto Lena ab 21.11."),
        "{}",
        belegt.text
    );
    assert_eq!(belegt.ton, "info");
    // Stichtag inklusive: 20 Tage sind noch nicht vorläufig, 21 Tage schon.
    assert!(!rechnen::vorlaeufig(Some(date!(2026 - 11 - 10)), HEUTE));
    assert!(rechnen::vorlaeufig(Some(date!(2026 - 11 - 09)), HEUTE));
    assert!(rechnen::vorlaeufig(None, HEUTE));
    // Über den Monatswechsel: Auszug bis 31.10. – Oktober belegt, November (30 Tage) vorläufig;
    // Konten und Kopfleiste sagen dasselbe.
    let p = haushalt();
    let giro = konto(
        &p.h,
        "Girokonto Lena",
        KontoArt::Giro,
        "Lena",
        Zugang::Auszug,
    );
    buchungen::nachweis_erfassen(
        &p.h,
        giro,
        date!(2026 - 10 - 31),
        Cent::new(100_000),
        "test",
    )
    .unwrap();
    let start = ansicht::start(&p.h, HEUTE).unwrap();
    assert_eq!(start.datenstand, "1 Konto vorläufig");
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr"),
    )
    .unwrap();
    assert!(wert(&e, "monat:2026-11").vorlaeufig);
    assert!(!wert(&e, "monat:2026-10").vorlaeufig);
}

/// Befund 14: „ohne Kategorie“ mit Sprung-Knopf in die Buchungen (Monat, Filter „ohne“).
#[test]
fn ohne_kategorie_mit_sprung_in_die_buchungen() {
    let p = haushalt();
    buchen(
        &p.h,
        p.gem,
        date!(2026 - 11 - 26),
        -2_990,
        "Verein Beispielhafen",
        None,
    );
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieser_monat"),
    )
    .unwrap();
    let h = e
        .hinweise
        .iter()
        .find(|h| h.text.contains("ohne Kategorie"))
        .unwrap();
    assert_eq!(h.text, "1 Buchung ohne Kategorie (−29,90 €).");
    let s = h.sprung.as_ref().unwrap();
    assert_eq!(
        (s.text.as_str(), s.monat.as_str(), s.kategorie.as_str()),
        ("Zuordnen →", "2026-11", "ohne")
    );
    // Über mehrere Monate: Sprung in den neuesten.
    buchen(
        &p.h,
        p.gem,
        date!(2026 - 10 - 26),
        -1_000,
        "Frau Beispielfrau",
        None,
    );
    let e = auswertung::rechnen(
        &p.h,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieses_jahr"),
    )
    .unwrap();
    let h = e
        .hinweise
        .iter()
        .find(|h| h.text.contains("ohne Kategorie"))
        .unwrap();
    assert!(h.text.ends_with("in 2 Monaten."), "{}", h.text);
    let s = h.sprung.as_ref().unwrap();
    assert_eq!(s.text, "Zuordnen (November 2026) →");
    assert_eq!(s.monat, "2026-11");
}

/// Befund 28: „+ Kategorie“ nach Richtung der Kennzahl.
#[test]
fn kategorie_auswahl_nach_richtung() {
    let p = haushalt();
    let gehalt = auswertung::abfrage::kategorie_wert(
        &kategorien::alle(&p.h)
            .unwrap()
            .into_iter()
            .find(|k| k.kennung.as_deref() == Some("gehalt"))
            .unwrap(),
    );
    let lebensmittel = auswertung::abfrage::kategorie_wert(
        &kategorien::alle(&p.h)
            .unwrap()
            .into_iter()
            .find(|k| k.kennung.as_deref() == Some("lebensmittel"))
            .unwrap(),
    );
    let werte = |k: Kennzahl| -> Vec<String> {
        auswertung::rechnen(&p.h, HEUTE, &abfrage(k, Gruppe::Kategorie, "dieser_monat"))
            .unwrap()
            .kategorie_auswahl
            .into_iter()
            .map(|p| p.wert)
            .collect()
    };
    let aus = werte(Kennzahl::Ausgaben);
    assert!(!aus.contains(&gehalt) && aus.contains(&lebensmittel));
    assert_eq!(aus.last().unwrap(), "ohne");
    let ein = werte(Kennzahl::Einnahmen);
    assert!(ein.contains(&gehalt) && !ein.contains(&lebensmittel));
    let alle = werte(Kennzahl::Ueberschuss);
    assert!(alle.contains(&gehalt) && alle.contains(&lebensmittel));
    let mut k = abfrage(Kennzahl::Kontostand, Gruppe::Monat, "dieses_jahr");
    k.darstellung = None;
    assert!(
        auswertung::rechnen(&p.h, HEUTE, &k)
            .unwrap()
            .kategorie_auswahl
            .is_empty()
    );
}

/// Befund 2: „Was bleibt im Monat“ – eine Wahrheit. Der Überschuss (Einnahmen − Ausgaben aller
/// Buchungen ohne Umbuchungen) hat in Monatsblatt, Auswertungen („Überschuss je Monat“) und Start
/// denselben Namen und Wert. „Übrig laut Plan“ heißt anders; der Unterschied zum Ist der Planposten
/// steht als „Nicht im Plan“ da.
#[test]
fn ueberschuss_eine_wahrheit_monatsblatt_auswertung_start() {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let nov = kern::plan::kalender::Monat::von(heute);
    let blatt = kern::plan::blatt::monatsblatt(&h, nov, heute).unwrap();
    assert_eq!(
        blatt.ueberschuss.schluessel,
        "ueberschuss:2026-11-01:2026-11-30"
    );
    assert_eq!(blatt.ueberschuss_titel, "Überschuss bisher");

    // Auswertungen, fertige Ansicht „Überschuss je Monat“ in jedem passenden Zeitraum.
    let fertig = auswertung::ansichten::fertige(&h)
        .unwrap()
        .into_iter()
        .find(|f| f.kennung == "ueberschuss")
        .unwrap();
    for zeitraum in ["dieses_jahr", "letzte_3_monate", "dieser_monat"] {
        let mut a = fertig.abfrage.clone();
        a.zeitraum = zeitraum.into();
        let e = auswertung::rechnen(&h, heute, &a).unwrap();
        let w = wert(&e, "monat:2026-11");
        assert_eq!(
            w.kennzahl.schluessel, blatt.ueberschuss.schluessel,
            "{zeitraum}"
        );
        assert_eq!(w.kennzahl.betrag, blatt.ueberschuss.betrag, "{zeitraum}");
    }
    // Auch die Summe „Überschuss“ von „Dieser Monat“ (gleicher Name, gleicher Rechenweg).
    let e = auswertung::rechnen(
        &h,
        heute,
        &abfrage(Kennzahl::Ueberschuss, Gruppe::Gesamt, "dieser_monat"),
    )
    .unwrap();
    let summe = e.summe.unwrap();
    assert_eq!(summe.schluessel, blatt.ueberschuss.schluessel);
    assert_eq!(summe.betrag, blatt.ueberschuss.betrag);
    assert_eq!(summe.rechenweg, blatt.ueberschuss.rechenweg);

    // Gleich Einnahmen + Ausgaben der Buchungsliste des Monats.
    let liste = liste::ansicht(&h, heute, &liste::Anfrage::default()).unwrap();
    assert_eq!(
        blatt.ueberschuss.betrag.cent,
        liste.einnahmen.betrag.cent + liste.ausgaben.betrag.cent
    );

    // Start: „Übrig laut Plan“ (gleicher Schlüssel wie im Monatsblatt) und darunter der Überschuss.
    let start = ansicht::start(&h, heute).unwrap();
    let kachel = start
        .kacheln
        .iter()
        .find(|k| k.kennung == "monat_uebrig")
        .unwrap();
    assert_eq!(kachel.titel, "Übrig laut Plan");
    assert_eq!(
        kachel.schluessel.as_deref(),
        Some(blatt.plan_kennzahl.schluessel.as_str())
    );
    assert_eq!(kachel.zweit_titel.as_deref(), Some("Überschuss bisher"));
    let zweit = kachel.zweit_schluessel.as_deref().unwrap();
    let k = start
        .kennzahlen
        .iter()
        .find(|k| k.schluessel == zweit)
        .unwrap();
    assert_eq!(k.betrag, blatt.ueberschuss.betrag);
    let plan = start
        .kennzahlen
        .iter()
        .find(|k| Some(&k.schluessel) == kachel.schluessel.as_ref())
        .unwrap();
    assert_eq!(plan, &blatt.plan_kennzahl);
    assert_eq!(plan.titel, "Übrig laut Plan");

    // „Nicht im Plan“ = Überschuss − Ist der Planposten; Rechenweg ergibt den Wert.
    assert_eq!(
        blatt.ungeplant.betrag.cent,
        blatt.ueberschuss.betrag.cent - blatt.uebrig_ist.cent
    );
    let s: i64 = blatt
        .ungeplant
        .rechenweg
        .iter()
        .map(|z| z.betrag.cent)
        .sum();
    assert_eq!(s, blatt.ungeplant.betrag.cent);
    let s: i64 = blatt
        .plan_kennzahl
        .rechenweg
        .iter()
        .map(|z| z.betrag.cent)
        .sum();
    assert_eq!(s, blatt.plan_kennzahl.betrag.cent);
    // Im Beispiel: gut 1.700 € ungeplant (Elektro Brandt, Spielwaren, Drogerie, Restaurant …).
    assert!(
        blatt.ungeplant.betrag.cent < -150_000,
        "{}",
        blatt.ungeplant.betrag.text
    );
    assert_ne!(blatt.ueberschuss.betrag, blatt.uebrig_plan);

    // Im Oktober (abgeschlossen) heißt es nur „Überschuss“, gleicher Name wie die Spalte Oktober.
    let okt = kern::plan::blatt::monatsblatt(&h, nov.plus(-1), heute).unwrap();
    assert_eq!(okt.ueberschuss_titel, "Überschuss");
    let mut a = fertig.abfrage.clone();
    a.zeitraum = "dieses_jahr".into();
    let e = auswertung::rechnen(&h, heute, &a).unwrap();
    assert_eq!(
        wert(&e, "monat:2026-10").kennzahl.schluessel,
        okt.ueberschuss.schluessel
    );
    assert_eq!(
        wert(&e, "monat:2026-10").kennzahl.betrag,
        okt.ueberschuss.betrag
    );
    // Kein September mit erfundenen 0,00 € (Anfangssaldo am 30.09.).
    assert!(e.spalten.iter().all(|s| s.schluessel != "monat:2026-09"));

    // Beispielhaushalt: nur Girokonto Lena ist vorläufig – in Kopfleiste und Auswertungen.
    assert_eq!(start.datenstand, "1 Konto vorläufig");
    let achtung: Vec<&str> = e
        .hinweise
        .iter()
        .filter(|h| h.ton == "achtung")
        .map(|h| h.text.as_str())
        .collect();
    assert_eq!(achtung.len(), 1);
    assert!(
        achtung[0].contains("Girokonto Lena") && !achtung[0].contains("Tagesgeld"),
        "{}",
        achtung[0]
    );
}
