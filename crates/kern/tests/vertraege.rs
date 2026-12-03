//! P3 · Verträge und Wächter (docs/PLAN-SCHRITT-2.md). Nur erfundene Daten.
//! Abnahmefälle 10, 11 und 13 aus der Anforderungsdatei (Teil F5), dazu Tilgungsplan, Varianten,
//! Fristen, doppelte Abbuchung, neue Lastschrift, frei werdende Raten und Idempotenz.

mod gemeinsam;

use gemeinsam::{Test, buchen, giro, haushalt, konto};
use kern::aufgaben::{self, Aufgabe};
use kern::auszug::{self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis};
use kern::buchungen::KontoArt;
use kern::datei::Quelle;
use kern::datum::Tag;
use kern::plan::{self, Rhythmus, Richtung};
use kern::vertraege::forderungen::{self, NeueForderung};
use kern::vertraege::fristen::{self, FristArt, NeueFrist};
use kern::vertraege::tilgung::{self, VarianteArt, Wuensche};
use kern::vertraege::zahlungen::{self, Zustand};
use kern::vertraege::{self, Art, Einheit, NeuerVertrag, PlanWahl, Status};
use kern::waechter::{self, HinweisArt, HinweisStatus};
use kern::{Cent, Haushalt};
use time::Duration;
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

/// (Tag, Cent, Gegenpartei, Verwendungszweck, Gläubiger-ID, Mandat)
type Zeile<'a> = (Tag, i64, &'a str, &'a str, &'a str, &'a str);

/// Bucht Zeilen wie ein eingelesener Export. Derselbe Aufruf noch einmal bucht nichts doppelt.
fn einlesen(h: &Haushalt, konto_id: i64, zeilen: &[Zeile]) -> usize {
    let text = |s: &str| (!s.is_empty()).then(|| s.to_string());
    let umsaetze: Vec<AuszugUmsatz> = zeilen
        .iter()
        .map(|z| AuszugUmsatz {
            datum: z.0,
            wertstellung: None,
            betrag: Cent::new(z.1),
            gegenpartei: z.2.into(),
            verwendungszweck: z.3.into(),
            glaeubiger_id: text(z.4),
            mandatsreferenz: text(z.5),
            gegen_iban: None,
            vorgemerkt: false,
        })
        .collect();
    let bericht = auszug::buchen(
        h,
        konto_id,
        &Auszug {
            konto: KontoHinweis::default(),
            von: None,
            bis: zeilen.iter().map(|z| z.0).max().unwrap(),
            anfangssaldo: None,
            endsaldo: None,
            waehrung: "EUR".into(),
            umsaetze,
        },
        &Herkunftsangabe {
            art: HerkunftArt::Export,
            bezeichnung: "Test-Export",
            format: "test",
            dokument_id: None,
            datei_hash: None,
        },
    )
    .unwrap();
    // Der Haken hat mit dem Datum des PCs geprüft; hier noch einmal mit dem festen Testtag.
    vertraege::alles_abgleichen(h, HEUTE).unwrap();
    bericht.neu
}

fn offene(h: &Haushalt, art: &str) -> Vec<Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == art)
        .collect()
}

fn versicherung(t: &Test, k: i64) -> i64 {
    vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            anbieter: "Versicherung Beispiel AG".into(),
            referenz: "KFZ-2026-0815".into(),
            ..NeuerVertrag::einfach(
                Art::Versicherung,
                "Kfz-Versicherung",
                k,
                Cent::new(46_800),
                Rhythmus::Jaehrlich,
                date!(2026 - 11 - 15),
            )
        },
        HEUTE,
    )
    .unwrap()
}

fn sicht(t: &Test, vertrag: i64) -> zahlungen::Jahressicht {
    let v = vertraege::laden(&t.h, vertrag).unwrap();
    zahlungen::jahressicht(&t.h, &v, 2026, HEUTE).unwrap()
}

// ── Vertrag ↔ Abbuchung ─────────────────────────────────────────────────────────────────────

/// Abnahmefall 10: 468 € laut Vertrag, 504 € belastet → 36 € Unterschied.
#[test]
fn abnahmefall_10_vertrag_468_abbuchung_504_ergibt_36_unterschied() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = versicherung(&t, k);
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 16),
            -50_400,
            "Versicherung Beispiel AG",
            "Beitrag KFZ-2026-0815",
            "DE00ZZZ00000000042",
            "KFZ-M-1",
        )],
    );
    let j = sicht(&t, v);
    assert_eq!(j.soll_vergleich, Cent::new(46_800));
    assert_eq!(j.ist, Cent::new(50_400));
    assert_eq!(j.unterschied, Cent::new(3_600));
    assert_eq!(j.termine[0].zustand, Zustand::ZuViel);
    let kennzahl = zahlungen::unterschied_kennzahl(&vertraege::laden(&t.h, v).unwrap(), &j);
    assert_eq!(kennzahl.betrag.text, "36,00 €");
    assert_eq!(
        kennzahl.untertitel.as_deref(),
        Some("36,00 € zu viel abgebucht")
    );
    // Rechenweg: Belastet minus laut Vertrag ergibt den Unterschied.
    let summe: i64 = kennzahl.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(summe, 3_600);

    // Der Wächter meldet die Abweichung genau einmal – auch nach erneutem Einlesen.
    let hinweise = offene(&t.h, waechter::AUFGABE_PREIS);
    assert_eq!(hinweise.len(), 1);
    assert!(
        hinweise[0].text.contains("504,00 € statt 468,00 €")
            && hinweise[0].text.contains("+36,00 € im Jahr"),
        "{}",
        hinweise[0].text
    );
    // Der Vertrag hat sich Gläubiger-ID und Mandat gemerkt.
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    assert_eq!(vertrag.glaeubiger_id, "DE00ZZZ00000000042");
    assert_eq!(vertrag.mandatsreferenz, "KFZ-M-1");
}

/// Abnahmefall 10 mit Teilabbuchungen: 300 € + 204 € zählen zusammen.
#[test]
fn abnahmefall_10_mit_teilabbuchungen() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = versicherung(&t, k);
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 13),
            -30_000,
            "Versicherung Beispiel AG",
            "Teilbetrag 1",
            "",
            "",
        )],
    );
    let j = sicht(&t, v);
    assert_eq!(j.unterschied, Cent::new(-16_800));
    assert_eq!(j.termine[0].zustand, Zustand::ZuWenig);
    assert!(
        offene(&t.h, waechter::AUFGABE_PREIS).is_empty(),
        "weniger als vereinbart ist keine Preiserhöhung"
    );
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 27),
            -20_400,
            "Versicherung Beispiel AG",
            "Teilbetrag 2",
            "",
            "",
        )],
    );
    let j = sicht(&t, v);
    assert_eq!(j.termine[0].zahlungen.len(), 2);
    assert_eq!(j.ist, Cent::new(50_400));
    assert_eq!(j.unterschied, Cent::new(3_600));
    assert_eq!(offene(&t.h, waechter::AUFGABE_PREIS).len(), 1);
}

/// Abnahmefall 10 mit Erstattung: 504 € belastet, 36 € erstattet → kein Unterschied mehr.
#[test]
fn abnahmefall_10_mit_erstattung() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = versicherung(&t, k);
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 16),
            -50_400,
            "Versicherung Beispiel AG",
            "Beitrag",
            "",
            "",
        )],
    );
    assert_eq!(offene(&t.h, waechter::AUFGABE_PREIS).len(), 1);
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 25),
            3_600,
            "Versicherung Beispiel AG",
            "Erstattung zu viel gezahlter Beitrag",
            "",
            "",
        )],
    );
    let j = sicht(&t, v);
    assert_eq!(
        (j.abbuchungen, j.erstattungen, j.ist),
        (Cent::new(50_400), Cent::new(3_600), Cent::new(46_800))
    );
    assert_eq!(j.unterschied, Cent::NULL);
    assert_eq!(j.termine[0].zustand, Zustand::Stimmt);
    assert!(
        offene(&t.h, waechter::AUFGABE_PREIS).is_empty(),
        "mit der Erstattung erledigt sich der Hinweis von selbst"
    );
}

#[test]
fn termine_offen_fehlt_kommt_und_vor_beginn() {
    let t = haushalt();
    // Das Konto ist seit 01.01.2026 bekannt.
    let k = giro(&t.h, "Giro", 500_000);
    let v = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            suchtext: "Streamfix".into(),
            ..NeuerVertrag::einfach(
                Art::Abo,
                "Streaming",
                k,
                Cent::new(1_799),
                Rhythmus::Monatlich,
                date!(2025 - 12 - 25),
            )
        },
        HEUTE,
    )
    .unwrap();
    buchen(
        &t.h,
        k,
        date!(2026 - 09 - 25),
        -1_799,
        "Streamfix GmbH",
        None,
    );
    buchen(
        &t.h,
        k,
        date!(2026 - 10 - 26),
        -1_799,
        "Streamfix GmbH",
        None,
    );
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    let j = zahlungen::jahressicht(&t.h, &vertrag, 2026, HEUTE).unwrap();
    let zustand = |monat: u8| {
        j.termine
            .iter()
            .find(|x| x.datum.month() as u8 == monat)
            .unwrap()
            .zustand
    };
    assert_eq!(zustand(8), Zustand::Fehlt);
    assert_eq!(zustand(9), Zustand::Stimmt);
    assert_eq!(
        zustand(10),
        Zustand::Stimmt,
        "26. statt 25.: gleiche Fälligkeit"
    );
    assert_eq!(
        zustand(11),
        Zustand::Offen,
        "5 Tage nach Fälligkeit: kommt wohl noch"
    );
    assert_eq!(zustand(12), Zustand::Kommt);
    // Am 10. Tag danach noch offen (Grenze eingeschlossen), am 11. fehlt die Abbuchung.
    let am = |heute: Tag| {
        zahlungen::jahressicht(&t.h, &vertrag, 2026, heute)
            .unwrap()
            .termine[10]
            .zustand
    };
    assert_eq!(am(date!(2026 - 12 - 05)), Zustand::Offen);
    assert_eq!(am(date!(2026 - 12 - 06)), Zustand::Fehlt);
    assert_eq!(am(date!(2026 - 11 - 25)), Zustand::Offen, "heute fällig");
    // Dezember 2025 liegt vor dem Tag, ab dem das Programm das Konto kennt.
    let j25 = zahlungen::jahressicht(&t.h, &vertrag, 2025, HEUTE).unwrap();
    assert_eq!(j25.termine[0].zustand, Zustand::VorBeginn);
    assert_eq!(j25.unterschied, Cent::NULL);
}

#[test]
fn zwei_vertraege_beim_selben_glaeubiger_trennt_das_mandat() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let neu = |name: &str, mandat: &str| {
        vertraege::anlegen(
            &t.h,
            &NeuerVertrag {
                glaeubiger_id: "DE00ZZZ00000000077".into(),
                mandatsreferenz: mandat.into(),
                ..NeuerVertrag::einfach(
                    Art::Abo,
                    name,
                    k,
                    Cent::new(999),
                    Rhythmus::Monatlich,
                    date!(2026 - 10 - 05),
                )
            },
            HEUTE,
        )
        .unwrap()
    };
    let a = neu("Mobilfunk Tom", "MOB-1");
    let b = neu("Mobilfunk Lena", "MOB-2");
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 11 - 05),
                -999,
                "Funk Beispiel",
                "Rechnung",
                "DE00ZZZ00000000077",
                "MOB-1",
            ),
            (
                date!(2026 - 11 - 05),
                -999,
                "Funk Beispiel",
                "Rechnung",
                "DE00ZZZ00000000077",
                "MOB-2",
            ),
        ],
    );
    assert_eq!(zahlungen::zahlungen(&t.h, a).unwrap().len(), 1);
    assert_eq!(zahlungen::zahlungen(&t.h, b).unwrap().len(), 1);
    assert!(
        offene(&t.h, waechter::AUFGABE_DOPPELT).is_empty(),
        "zwei Mandate sind zwei Verträge, keine doppelte Abbuchung"
    );
}

#[test]
fn von_hand_zuordnen_und_loesen_bleibt() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = versicherung(&t, k);
    let u = buchen(
        &t.h,
        k,
        date!(2026 - 11 - 16),
        -46_800,
        "Makler Unbekannt",
        None,
    );
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    assert!(zahlungen::zahlungen(&t.h, v).unwrap().is_empty());
    zahlungen::zuordnen(&t.h, v, u, HEUTE).unwrap();
    assert_eq!(sicht(&t, v).unterschied, Cent::NULL);
    zahlungen::loesen(&t.h, u).unwrap();
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    assert!(zahlungen::zahlungen(&t.h, v).unwrap().is_empty());
}

// ── Erstattungen und Forderungen ────────────────────────────────────────────────────────────

fn forderung(k: i64) -> NeueForderung {
    NeueForderung {
        name: "Erstattung Zahnarzt".into(),
        gegenpartei: "Krankenkasse Beispiel".into(),
        betrag: Cent::new(15_000),
        konto_id: Some(k),
        vertrag_id: None,
        entstanden: date!(2026 - 11 - 02),
        faellig: None,
        suchtext: String::new(),
        notiz: String::new(),
    }
}

/// Abnahmefall 11: 150 € Anspruch, 90 € eingegangen → 60 € offen; erneuter Import reduziert nicht zweimal.
#[test]
fn abnahmefall_11_erstattung_150_eingang_90_offen_60_auch_nach_erneutem_import() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let f = forderungen::anlegen(&t.h, &forderung(k)).unwrap();
    let eingang: Zeile = (
        date!(2026 - 11 - 20),
        9_000,
        "Krankenkasse Beispiel",
        "Erstattung Teil 1",
        "",
        "",
    );
    assert_eq!(einlesen(&t.h, k, &[eingang]), 1);
    let stand = forderungen::laden(&t.h, f).unwrap();
    assert_eq!(stand.eingegangen(), Cent::new(9_000));
    assert_eq!(stand.offen(), Cent::new(6_000));
    assert_eq!(stand.offen_kennzahl().betrag.text, "60,00 €");

    // Derselbe Eingang noch einmal eingelesen: keine neue Buchung, kein zweiter Abzug.
    assert_eq!(einlesen(&t.h, k, &[eingang]), 0);
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    forderungen::eingaenge_zuordnen(&t.h, None).unwrap();
    let stand = forderungen::laden(&t.h, f).unwrap();
    assert_eq!(stand.eingaenge.len(), 1);
    assert_eq!(stand.offen(), Cent::new(6_000));
    assert_eq!(
        forderungen::summe_kennzahl(&t.h).unwrap().betrag.cent,
        6_000
    );

    // Der Rest kommt: erledigt. Ein weiterer Eingang derselben Kasse gehört nicht mehr dazu.
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 12 - 01),
            6_000,
            "Krankenkasse Beispiel",
            "Erstattung Rest",
            "",
            "",
        )],
    );
    let stand = forderungen::laden(&t.h, f).unwrap();
    assert_eq!(stand.offen(), Cent::NULL);
    assert_eq!(stand.status, forderungen::Status::Erledigt);
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 12 - 10),
            2_500,
            "Krankenkasse Beispiel",
            "Bonus",
            "",
            "",
        )],
    );
    assert_eq!(forderungen::laden(&t.h, f).unwrap().eingaenge.len(), 2);
}

#[test]
fn erstattung_von_hand_loesen_und_zu_hoher_eingang() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let f = forderungen::anlegen(&t.h, &forderung(k)).unwrap();
    // Vor dem Tag des Anspruchs und höher als der Rest: nicht von selbst.
    let frueh = buchen(
        &t.h,
        k,
        date!(2026 - 11 - 01),
        9_000,
        "Krankenkasse Beispiel",
        None,
    );
    let hoch = buchen(
        &t.h,
        k,
        date!(2026 - 11 - 10),
        20_000,
        "Krankenkasse Beispiel",
        None,
    );
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    assert!(forderungen::laden(&t.h, f).unwrap().eingaenge.is_empty());
    // Von Hand: angerechnet wird höchstens der offene Rest.
    forderungen::eingang_zuordnen(&t.h, f, hoch).unwrap();
    let stand = forderungen::laden(&t.h, f).unwrap();
    assert_eq!(stand.eingaenge[0].angerechnet, Cent::new(15_000));
    assert_eq!(stand.offen(), Cent::NULL);
    // Gelöst: wieder offen, und die Automatik nimmt ihn nicht zurück.
    forderungen::eingang_loesen(&t.h, hoch).unwrap();
    forderungen::eingaenge_zuordnen(&t.h, None).unwrap();
    let stand = forderungen::laden(&t.h, f).unwrap();
    assert_eq!(stand.offen(), Cent::new(15_000));
    assert_eq!(stand.status, forderungen::Status::Offen);
    let _ = frueh;
}

// ── Wächter ─────────────────────────────────────────────────────────────────────────────────

const MOBILFUNK: (&str, &str, &str) = ("Mobilfunk Beispiel", "DE00ZZZ00000099999", "MOB-4711");

fn mobilfunk(tag: Tag, cent: i64) -> Zeile<'static> {
    (tag, cent, MOBILFUNK.0, "Rechnung", MOBILFUNK.1, MOBILFUNK.2)
}

/// Abnahmefall 13: 39,99 € → 44,99 € → Hinweis „+5,00 € je Monat, +60,00 € im Jahr“.
#[test]
fn abnahmefall_13_preiserhoehung_39_99_auf_44_99_plus_60_im_jahr() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            mobilfunk(date!(2026 - 08 - 25), -3_999),
            mobilfunk(date!(2026 - 09 - 25), -3_999),
            mobilfunk(date!(2026 - 10 - 26), -3_999),
        ],
    );
    assert!(offene(&t.h, waechter::AUFGABE_PREIS).is_empty());
    let november = [mobilfunk(date!(2026 - 11 - 25), -4_499)];
    einlesen(&t.h, k, &november);
    let hinweise = offene(&t.h, waechter::AUFGABE_PREIS);
    assert_eq!(hinweise.len(), 1);
    let a = &hinweise[0];
    assert_eq!(a.titel, "Preiserhöhung: Mobilfunk Beispiel");
    assert!(
        a.text.contains("44,99 € statt 39,99 € seit 25.11.2026")
            && a.text.contains("+5,00 € je Monat, +60,00 € im Jahr")
            && a.text.contains("Sonderkündigungsrecht"),
        "{}",
        a.text
    );
    assert_eq!(
        a.antworten
            .iter()
            .map(|x| x.text.as_str())
            .collect::<Vec<_>>(),
        ["Ist in Ordnung", "Schreiben entwerfen"]
    );
    let w = &waechter::hinweise(&t.h).unwrap()[0];
    assert_eq!(
        (w.art, w.alt, w.neu, w.abstand_monate),
        (
            HinweisArt::Preis,
            Some(Cent::new(3_999)),
            Some(Cent::new(4_499)),
            Some(1)
        )
    );
    assert_eq!(
        waechter::mehrkosten_im_jahr(Cent::new(500), 1),
        Cent::new(6_000)
    );

    // Erneutes Einlesen: keine Doppelmeldung.
    assert_eq!(einlesen(&t.h, k, &november), 0);
    assert_eq!(offene(&t.h, waechter::AUFGABE_PREIS).len(), 1);

    // „Schreiben entwerfen“: Fakten aus den Daten, nichts wird verschickt.
    let brief = waechter::schreiben_entwerfen(&t.h, w.id, HEUTE).unwrap();
    for teil in [
        "44,99 €",
        "39,99 €",
        "25.11.2026",
        "MOB-4711",
        "DE00ZZZ00000099999",
        "30.11.2026",
    ] {
        assert!(brief.brief.contains(teil), "{teil} fehlt:\n{}", brief.brief);
    }
    assert!(brief.hinweis.contains("verschickt nichts"));
    assert!(offene(&t.h, waechter::AUFGABE_PREIS).is_empty());
    let w = &waechter::hinweise(&t.h).unwrap()[0];
    assert_eq!(
        w.status,
        HinweisStatus::Schreiben,
        "bleibt sichtbar, bis abgehakt"
    );
    waechter::in_ordnung(&t.h, w.id).unwrap();
    assert!(waechter::hinweise(&t.h).unwrap().is_empty());

    // Der Dezember kostet wieder 44,99 €: derselbe Preis wird nicht noch einmal gemeldet.
    einlesen(&t.h, k, &[mobilfunk(date!(2026 - 12 - 28), -4_499)]);
    vertraege::alles_abgleichen(&t.h, date!(2026 - 12 - 30)).unwrap();
    assert!(offene(&t.h, waechter::AUFGABE_PREIS).is_empty());
    assert_eq!(waechter::alle_hinweise(&t.h).unwrap().len(), 1);
}

/// Abnahmefall 13 mit Vertrag: „Ist in Ordnung“ übernimmt den neuen Preis in Vertrag und Plan.
#[test]
fn abnahmefall_13_mit_vertrag_ist_in_ordnung_uebernimmt_den_preis() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let v = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            anbieter: "Mobilfunk Beispiel".into(),
            ..NeuerVertrag::einfach(
                Art::Abo,
                "Mobilfunk",
                k,
                Cent::new(3_999),
                Rhythmus::Monatlich,
                date!(2026 - 10 - 25),
            )
        },
        HEUTE,
    )
    .unwrap();
    einlesen(&t.h, k, &[mobilfunk(date!(2026 - 10 - 26), -3_999)]);
    assert!(offene(&t.h, waechter::AUFGABE_PREIS).is_empty());
    einlesen(&t.h, k, &[mobilfunk(date!(2026 - 11 - 25), -4_499)]);
    let hinweise = offene(&t.h, waechter::AUFGABE_PREIS);
    assert_eq!(
        hinweise.len(),
        1,
        "schon die erste höhere Abbuchung fällt auf"
    );
    assert!(
        hinweise[0]
            .text
            .contains("+5,00 € je Monat, +60,00 € im Jahr")
    );
    assert!(
        offene(&t.h, waechter::AUFGABE_NEUE_LASTSCHRIFT).is_empty(),
        "die Lastschrift gehört zu einem bekannten Vertrag"
    );
    let j = sicht(&t, v);
    assert_eq!(j.unterschied, Cent::new(500));

    aufgaben::beantworten(&t.h, hinweise[0].id, Some("ok"), Quelle::Hand).unwrap();
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    assert_eq!(vertrag.konditionen.len(), 2);
    assert_eq!(vertrag.rate_am(date!(2026 - 10 - 25)), Cent::new(3_999));
    assert_eq!(vertrag.rate_am(date!(2026 - 11 - 25)), Cent::new(4_499));
    assert_eq!(sicht(&t, v).unterschied, Cent::NULL);
    // Der Planposten des Vertrags kennt den neuen Betrag ab November.
    let posten = plan::posten_laden(&t.h, vertrag.planposten_id.unwrap()).unwrap();
    assert_eq!(
        posten.aenderungen,
        vec![(date!(2026 - 11 - 25), Cent::new(4_499))]
    );
}

#[test]
fn doppelte_abbuchung_mit_frist_acht_wochen_und_ohne_doppelmeldung() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let zeilen = [
        // Älter als der Rückblick: Die Lastschrift ist damit bekannt, ohne gemeldet zu werden.
        mobilfunk(date!(2026 - 08 - 25), -4_499),
        mobilfunk(date!(2026 - 09 - 25), -4_499),
        mobilfunk(date!(2026 - 10 - 26), -4_499),
        mobilfunk(date!(2026 - 11 - 25), -4_499),
        mobilfunk(date!(2026 - 11 - 27), -4_499),
        // Zwei gleiche Kartenzahlungen sind zwei Einkäufe, keine doppelte Abbuchung.
        (
            date!(2026 - 11 - 27),
            -480,
            "Bäckerei Krume",
            "Kartenzahlung",
            "",
            "",
        ),
        (
            date!(2026 - 11 - 27),
            -480,
            "Bäckerei Krume",
            "Kartenzahlung",
            "",
            "",
        ),
    ];
    assert_eq!(einlesen(&t.h, k, &zeilen), 7);
    let doppelt = offene(&t.h, waechter::AUFGABE_DOPPELT);
    assert_eq!(doppelt.len(), 1, "{doppelt:#?}");
    let a = &doppelt[0];
    assert!(a.wichtig);
    assert_eq!(a.titel, "Doppelte Abbuchung? Mobilfunk Beispiel 44,99 €");
    // Acht Wochen ab dem späteren Belastungstag: 27.11. + 56 Tage = 22.01.2027.
    assert_eq!(a.faellig, Some(date!(2027 - 01 - 22)));
    assert_eq!(
        date!(2026 - 11 - 27) + Duration::days(waechter::RUECKGABE_TAGE),
        date!(2027 - 01 - 22)
    );
    assert!(
        a.text
            .contains("Am 25.11.2026 und am 27.11.2026 je 44,99 €")
            && a.text.contains("bis 22.01.2027"),
        "{}",
        a.text
    );
    assert_eq!(einlesen(&t.h, k, &zeilen), 0);
    assert_eq!(offene(&t.h, waechter::AUFGABE_DOPPELT).len(), 1);
    assert_eq!(waechter::alle_hinweise(&t.h).unwrap().len(), 1);

    let w = &waechter::hinweise(&t.h).unwrap()[0];
    let brief = waechter::schreiben_entwerfen(&t.h, w.id, HEUTE).unwrap();
    assert!(brief.betreff.contains("Doppelte Abbuchung über 44,99 €"));
    assert!(
        brief
            .brief
            .contains("am 25.11.2026 und am 27.11.2026 jeweils")
    );
    assert!(brief.hinweis.contains("22.01.2027"));

    // „Ist in Ordnung“ bleibt – auch nach erneutem Einlesen.
    waechter::in_ordnung(&t.h, w.id).unwrap();
    einlesen(&t.h, k, &zeilen);
    assert!(offene(&t.h, waechter::AUFGABE_DOPPELT).is_empty());
}

#[test]
fn doppelte_abbuchung_abstand_grenze_eingeschlossen() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    // Standard: 5 Tage. 20. und 25. → doppelt; 20. und 26. → nicht.
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 11 - 20),
                -2_000,
                "Verein A",
                "Beitrag",
                "DE00ZZZ00000000011",
                "A-1",
            ),
            (
                date!(2026 - 11 - 25),
                -2_000,
                "Verein A",
                "Beitrag",
                "DE00ZZZ00000000011",
                "A-1",
            ),
            (
                date!(2026 - 11 - 20),
                -3_000,
                "Verein B",
                "Beitrag",
                "DE00ZZZ00000000023",
                "B-1",
            ),
            (
                date!(2026 - 11 - 26),
                -3_000,
                "Verein B",
                "Beitrag",
                "DE00ZZZ00000000023",
                "B-1",
            ),
        ],
    );
    let doppelt = offene(&t.h, waechter::AUFGABE_DOPPELT);
    assert_eq!(doppelt.len(), 1);
    assert!(doppelt[0].titel.contains("Verein A"));
}

#[test]
fn neue_lastschrift_erstmals_dann_bekannt_und_alte_nicht() {
    let t = haushalt();
    // Konto bekannt seit 01.01.2026.
    let k = giro(&t.h, "Giro", 100_000);
    let fitness = |tag: Tag| -> Zeile<'static> {
        (
            tag,
            -2_990,
            "Fitnessstudio Hafenkante GmbH",
            "Mitgliedsbeitrag",
            "DE00ZZZ00000012345",
            "FIT-0815",
        )
    };
    einlesen(
        &t.h,
        k,
        &[
            // Älter als der Rückblick (60 Tage vor dem 30.11.): wird nicht mehr gemeldet.
            (
                date!(2026 - 06 - 03),
                -1_500,
                "Verein Alt",
                "Beitrag",
                "DE00ZZZ00000000033",
                "ALT-1",
            ),
            fitness(date!(2026 - 11 - 26)),
            // Kartenzahlung ohne Mandat: keine Lastschrift.
            (
                date!(2026 - 11 - 27),
                -1_200,
                "Buchhandlung",
                "Kartenzahlung",
                "",
                "",
            ),
        ],
    );
    let neu = offene(&t.h, waechter::AUFGABE_NEUE_LASTSCHRIFT);
    assert_eq!(neu.len(), 1, "{neu:#?}");
    assert_eq!(
        neu[0].titel,
        "Neue Lastschrift: Fitnessstudio Hafenkante GmbH 29,90 €"
    );
    assert!(
        neu[0]
            .text
            .contains("Am 26.11.2026 erstmals von Giro abgebucht")
            && neu[0].text.contains("Mandat FIT-0815")
            && neu[0].text.contains("bis 21.01.2027"),
        "{}",
        neu[0].text
    );
    assert_eq!(neu[0].faellig, Some(date!(2027 - 01 - 21)));
    let w = &waechter::hinweise(&t.h).unwrap()[0];
    let brief = waechter::schreiben_entwerfen(&t.h, w.id, HEUTE).unwrap();
    assert!(
        brief
            .betreff
            .contains("Widerspruch gegen die Lastschrift vom 26.11.2026 über 29,90 €")
    );
    assert!(brief.brief.contains("Mandatsreferenz: FIT-0815"));

    // Im Dezember dieselbe Lastschrift: bekannt, kein neuer Hinweis.
    einlesen(&t.h, k, &[fitness(date!(2026 - 12 - 28))]);
    vertraege::alles_abgleichen(&t.h, date!(2026 - 12 - 30)).unwrap();
    assert_eq!(waechter::alle_hinweise(&t.h).unwrap().len(), 1);
}

#[test]
fn neue_lastschrift_erst_wenn_das_konto_lange_genug_bekannt_ist() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    // Standard: 45 Tage ab Anfangsdatum 01.01.2026 → erst ab dem 15.02. heißt es „erstmals“.
    let zeile = |tag: Tag, cent: i64, mandat: &'static str| -> Zeile<'static> {
        (tag, cent, "Verein", "Beitrag", "DE00ZZZ00000000044", mandat)
    };
    einlesen(&t.h, k, &[zeile(date!(2026 - 02 - 14), -1_000, "V-1")]);
    vertraege::alles_abgleichen(&t.h, date!(2026 - 02 - 20)).unwrap();
    assert!(waechter::alle_hinweise(&t.h).unwrap().is_empty());
    einlesen(&t.h, k, &[zeile(date!(2026 - 02 - 15), -2_500, "V-2")]);
    vertraege::alles_abgleichen(&t.h, date!(2026 - 02 - 20)).unwrap();
    assert_eq!(waechter::alle_hinweise(&t.h).unwrap().len(), 1);
}

/// Alles zweimal: gleiche Zuordnungen, gleiche Hinweise, gleiche Aufgaben.
#[test]
fn idempotenz_erneuter_abgleich_aendert_nichts() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = versicherung(&t, k);
    let f = forderungen::anlegen(&t.h, &forderung(k)).unwrap();
    let zeilen = [
        mobilfunk(date!(2026 - 08 - 25), -3_999),
        mobilfunk(date!(2026 - 09 - 25), -3_999),
        mobilfunk(date!(2026 - 10 - 26), -3_999),
        mobilfunk(date!(2026 - 11 - 25), -4_499),
        (
            date!(2026 - 11 - 16),
            -50_400,
            "Versicherung Beispiel AG",
            "Beitrag",
            "DE00ZZZ00000000042",
            "KFZ-M-1",
        ),
        (
            date!(2026 - 11 - 20),
            9_000,
            "Krankenkasse Beispiel",
            "Erstattung",
            "",
            "",
        ),
        (
            date!(2026 - 11 - 26),
            -2_990,
            "Fitnessstudio",
            "Beitrag",
            "DE00ZZZ00000012345",
            "FIT-0815",
        ),
    ];
    einlesen(&t.h, k, &zeilen);
    let bild = |h: &Haushalt| {
        (
            zahlungen::zahlungen(h, v).unwrap(),
            forderungen::laden(h, f).unwrap(),
            waechter::alle_hinweise(h).unwrap(),
            aufgaben::offene(h).unwrap(),
        )
    };
    let vorher = bild(&t.h);
    assert_eq!(
        vorher.2.len(),
        3,
        "Preis Mobilfunk, Preis Versicherung, neue Lastschrift"
    );
    assert_eq!(einlesen(&t.h, k, &zeilen), 0);
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    assert_eq!(bild(&t.h), vorher);
}

// ── Tilgungsplan und Varianten ──────────────────────────────────────────────────────────────

fn kredit(k: i64) -> NeuerVertrag {
    NeuerVertrag {
        anbieter: "Autobank Beispiel".into(),
        darlehen: Some(Cent::new(1_000_000)),
        zins: 4_790,
        ..NeuerVertrag::einfach(
            Art::Kredit,
            "Autokredit",
            k,
            Cent::new(30_000),
            Rhythmus::Monatlich,
            date!(2026 - 01 - 01),
        )
    }
}

#[test]
fn tilgungsplan_centgenau_zins_tilgung_restschuld() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = vertraege::anlegen(&t.h, &kredit(k), HEUTE).unwrap();
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    let plan = vertrag.tilgungsplan().unwrap().unwrap();
    // Von Hand nachgerechnet: 10.000,00 € × 4,79 % ÷ 12 = 39,9166… → 39,92 €.
    let zeile = |n: usize| {
        let z = &plan[n];
        (z.zins.als_cent(), z.tilgung.als_cent(), z.rest.als_cent())
    };
    assert_eq!(zeile(0), (3_992, 26_008, 973_992));
    // 9.739,92 € × 4,79 % ÷ 12 = 38,8785… → 38,88 €.
    assert_eq!(zeile(1), (3_888, 26_112, 947_880));
    // 9.478,80 € × 4,79 % ÷ 12 = 37,8362… → 37,84 €.
    assert_eq!(zeile(2), (3_784, 26_216, 921_664));
    let letzte = plan.last().unwrap();
    assert_eq!(letzte.rest, Cent::NULL);
    assert_eq!(
        plan.iter().map(|z| z.tilgung).sum::<Cent>(),
        Cent::new(1_000_000)
    );
    // Jede Rate ist Zins + Tilgung + Gebühr; nur die letzte ist kleiner.
    for z in &plan {
        assert_eq!(z.rate, z.zins + z.tilgung + z.gebuehr);
    }
    assert!(
        plan[..plan.len() - 1]
            .iter()
            .all(|z| z.rate == Cent::new(30_000))
    );
    assert!(letzte.rate < Cent::new(30_000) && letzte.rate > Cent::NULL);
    assert_eq!(plan.len(), 36);
    assert_eq!(letzte.datum, date!(2028 - 12 - 01));
    // Die Termine des Vertrags sind die Raten des Plans; die letzte ist die Schlussrate.
    let termine = vertrag.termine(date!(2030 - 01 - 01));
    assert_eq!(termine.len(), 36);
    assert_eq!(termine[35].soll, letzte.rate);
    assert!(termine[35].schluss);
    assert_eq!(vertrag.ende(), Some(date!(2028 - 12 - 01)));
    // Der Planposten endet mit der letzten Rate und kennt die Schlussrate als Ausnahme.
    let posten = plan::posten_laden(&t.h, vertrag.planposten_id.unwrap()).unwrap();
    assert_eq!(posten.bis, Some(date!(2028 - 12 - 01)));
    assert_eq!(posten.ausnahmen.len(), 1);
    assert_eq!(posten.ausnahmen[0].betrag, Some(letzte.rate));
}

#[test]
fn tilgungsplan_ratenkauf_null_prozent_und_gebuehr() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            darlehen: Some(Cent::new(59_880)),
            letzte_faelligkeit: Some(date!(2027 - 01 - 01)),
            ..NeuerVertrag::einfach(
                Art::Ratenkauf,
                "Waschmaschine 0 %",
                k,
                Cent::new(4_990),
                Rhythmus::Monatlich,
                date!(2026 - 02 - 01),
            )
        },
        HEUTE,
    )
    .unwrap();
    let plan = vertraege::laden(&t.h, v)
        .unwrap()
        .tilgungsplan()
        .unwrap()
        .unwrap();
    assert_eq!(plan.len(), 12);
    assert!(
        plan.iter()
            .all(|z| z.zins == Cent::NULL && z.rate == Cent::new(4_990))
    );
    assert_eq!(plan[11].rest, Cent::NULL);

    // Mit Gebühr je Rate: Die Gebühr tilgt nicht.
    let d = tilgung::Darlehen {
        betrag: Cent::new(100_000),
        erste_rate: date!(2026 - 01 - 15),
        abstand_monate: 1,
        staende: vec![tilgung::Stand {
            ab: date!(2026 - 01 - 15),
            rate: Cent::new(10_000),
            zins: 6_000,
            gebuehr: Cent::new(200),
        }],
        letzte_rate: None,
    };
    let plan = tilgung::plan(&d).unwrap();
    assert_eq!(
        (plan[0].zins, plan[0].gebuehr, plan[0].tilgung, plan[0].rest),
        (
            Cent::new(500),
            Cent::new(200),
            Cent::new(9_300),
            Cent::new(90_700)
        )
    );
}

#[test]
fn tilgungsplan_zinsaenderung_ab_datum() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = vertraege::anlegen(&t.h, &kredit(k), HEUTE).unwrap();
    // Ab 01.03.2026 gelten 6,00 % – die ersten beiden Raten bleiben, wie sie waren.
    vertraege::aendern(
        &t.h,
        v,
        &NeuerVertrag {
            zins: 6_000,
            kondition_ab: Some(date!(2026 - 03 - 01)),
            ..kredit(k)
        },
        HEUTE,
    )
    .unwrap();
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    assert_eq!(vertrag.konditionen.len(), 2);
    let plan = vertrag.tilgungsplan().unwrap().unwrap();
    assert_eq!(plan[1].zins, Cent::new(3_888));
    // 9.478,80 € × 6 % ÷ 12 = 47,394 → 47,39 €.
    assert_eq!(plan[2].zins, Cent::new(4_739));
}

#[test]
fn sondertilgung_und_abloesen_zinsersparnis_laufzeit_und_grenze() {
    let d = tilgung::Darlehen {
        betrag: Cent::new(1_000_000),
        erste_rate: date!(2026 - 01 - 01),
        abstand_monate: 1,
        staende: vec![tilgung::Stand {
            ab: date!(2026 - 01 - 01),
            rate: Cent::new(30_000),
            zins: 4_790,
            gebuehr: Cent::NULL,
        }],
        letzte_rate: None,
    };
    let basis = tilgung::plan(&d).unwrap();
    // Stichtag 30.11.2026 → gerechnet wird zur Rate am 01.12.2026.
    let v = tilgung::varianten(
        &d,
        HEUTE,
        &Wuensche {
            sondertilgung: Some(Cent::new(200_000)),
            kosten: Some(Cent::new(2_000)),
            neuer_zins: Some(3_900),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(v.stichtag, date!(2026 - 12 - 01));
    let rest = basis.iter().find(|z| z.datum == v.stichtag).unwrap().rest;
    assert_eq!(v.restschuld, rest);
    let finde = |art: VarianteArt| v.liste.iter().find(|x| x.art == art).unwrap();
    let zinsen_danach: Cent = basis
        .iter()
        .filter(|z| z.datum > v.stichtag)
        .map(|z| z.zins)
        .sum();
    let weiter = finde(VarianteArt::Weiterzahlen);
    assert_eq!((weiter.raten, weiter.zinsen), (24, zinsen_danach));

    // Sondertilgung: unabhängig nachgerechnet mit einem zweiten Plan.
    let sonder = finde(VarianteArt::Sondertilgen);
    let mit = tilgung::plan_mit(&d, &[(v.stichtag, Cent::new(200_000))]).unwrap();
    let zinsen_mit: Cent = mit
        .iter()
        .filter(|z| z.datum > v.stichtag)
        .map(|z| z.zins)
        .sum();
    assert_eq!(sonder.zinsen, zinsen_mit);
    assert_eq!(sonder.zinsersparnis, zinsen_danach - zinsen_mit);
    assert!(sonder.zinsersparnis > Cent::NULL);
    assert_eq!(sonder.ersparnis, sonder.zinsersparnis - Cent::new(2_000));
    assert_eq!(
        sonder.grenze, sonder.zinsersparnis,
        "bis zu diesen Wechselkosten lohnt es sich"
    );
    assert!(sonder.raten < weiter.raten, "neue Laufzeit ist kürzer");
    assert_eq!(sonder.letzte_rate, mit.last().map(|z| z.datum));
    assert_eq!(
        mit.iter()
            .map(|z| z.tilgung + z.sondertilgung)
            .sum::<Cent>(),
        d.betrag
    );

    // Ablösen: Alle Zinsen nach dem Stichtag entfallen.
    let abloesen = finde(VarianteArt::Abloesen);
    assert_eq!(abloesen.einmalig, rest);
    assert_eq!((abloesen.raten, abloesen.zinsen), (0, Cent::NULL));
    assert_eq!(abloesen.grenze, zinsen_danach);
    assert_eq!(abloesen.ersparnis, zinsen_danach - Cent::new(2_000));

    // Umschulden zu 3,90 %: weniger Zinsen, aber die Wechselkosten zählen mit.
    let um = finde(VarianteArt::Umschulden);
    assert!(um.zinsen < weiter.zinsen);
    assert_eq!(um.ersparnis, um.zinsersparnis - Cent::new(2_000));

    // Ohne eingegebene Kosten gilt die gesetzliche Obergrenze (1 % bei mehr als einem Jahr Rest).
    let ohne = tilgung::varianten(
        &d,
        HEUTE,
        &Wuensche {
            sondertilgung: Some(Cent::new(200_000)),
            ..Wuensche::default()
        },
    )
    .unwrap()
    .unwrap();
    let sonder = ohne
        .liste
        .iter()
        .find(|x| x.art == VarianteArt::Sondertilgen)
        .unwrap();
    assert_eq!(sonder.kosten, Cent::new(2_000));
    assert!(sonder.kosten_geschaetzt);

    // Stichtag genau am Tag einer Rate: diese Rate zählt.
    let genau = tilgung::varianten(&d, date!(2026 - 12 - 01), &Wuensche::default())
        .unwrap()
        .unwrap();
    assert_eq!(genau.stichtag, date!(2026 - 12 - 01));
    // Nach der letzten Rate gibt es nichts mehr zu rechnen.
    assert!(
        tilgung::varianten(&d, date!(2029 - 01 - 01), &Wuensche::default())
            .unwrap()
            .is_none()
    );
}

// ── Planposten ──────────────────────────────────────────────────────────────────────────────

#[test]
fn vertrag_legt_planposten_an_oder_verknuepft_einen_vorhandenen() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    // Neu: genau ein Planposten, Ausgabe, mit Rate, Rhythmus und Erkennungstext.
    let v = versicherung(&t, k);
    let posten = plan::alle_posten(&t.h).unwrap();
    assert_eq!(posten.len(), 1);
    let p = &posten[0];
    assert_eq!(
        (p.name.as_str(), p.betrag, p.rhythmus, p.richtung, p.ab),
        (
            "Kfz-Versicherung",
            Cent::new(46_800),
            Rhythmus::Jaehrlich,
            Richtung::Ausgabe,
            date!(2026 - 11 - 15)
        )
    );
    assert_eq!(p.suchtext, "Versicherung Beispiel AG");
    assert_eq!(vertraege::laden(&t.h, v).unwrap().planposten_id, Some(p.id));

    // Vorhanden: Der Posten wird verknüpft, nicht verändert und nicht verdoppelt.
    let miete = plan::posten_anlegen(
        &t.h,
        &plan::NeuerPlanposten::monatlich(
            "Zeitung",
            k,
            Richtung::Ausgabe,
            Cent::new(4_699),
            30,
            date!(2026 - 10 - 01),
        ),
    )
    .unwrap();
    let abo = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            plan: PlanWahl::Vorhanden(miete),
            ..NeuerVertrag::einfach(
                Art::Abo,
                "Zeitung digital",
                k,
                Cent::new(4_699),
                Rhythmus::Monatlich,
                date!(2026 - 10 - 30),
            )
        },
        HEUTE,
    )
    .unwrap();
    assert_eq!(plan::alle_posten(&t.h).unwrap().len(), 2);
    assert_eq!(
        vertraege::laden(&t.h, abo).unwrap().planposten_id,
        Some(miete)
    );

    // Kündigung zum 31.12.2027: Der eigene Posten endet dort; ein fremder bleibt unberührt.
    vertraege::status_setzen(
        &t.h,
        v,
        Status::Gekuendigt,
        Some(date!(2027 - 12 - 31)),
        HEUTE,
    )
    .unwrap();
    assert_eq!(
        plan::posten_laden(&t.h, p.id).unwrap().bis,
        Some(date!(2027 - 12 - 31))
    );
    assert_eq!(
        vertraege::laden(&t.h, v)
            .unwrap()
            .termine(date!(2030 - 01 - 01))
            .len(),
        2
    );

    // Löschen: Der eigene Posten geht mit, der verknüpfte bleibt.
    vertraege::loeschen(&t.h, v).unwrap();
    vertraege::loeschen(&t.h, abo).unwrap();
    let posten = plan::alle_posten(&t.h).unwrap();
    assert_eq!(posten.iter().map(|p| p.id).collect::<Vec<_>>(), vec![miete]);
}

// ── Frei werdende Raten ─────────────────────────────────────────────────────────────────────

#[test]
fn frei_werdende_rate_nach_bestaetigter_schlussrate_legt_nur_planposten_an() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let tagesgeld = konto(&t.h, "Tagesgeld", KontoArt::Tagesgeld, 100_000);
    // Ratenkauf: drei Raten à 140 €, letzte am 15.11.2026.
    let v = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            anbieter: "Möbelhaus Beispiel".into(),
            darlehen: Some(Cent::new(42_000)),
            letzte_faelligkeit: Some(date!(2026 - 11 - 15)),
            ..NeuerVertrag::einfach(
                Art::Ratenkauf,
                "Sofa-Raten",
                k,
                Cent::new(14_000),
                Rhythmus::Monatlich,
                date!(2026 - 09 - 15),
            )
        },
        HEUTE,
    )
    .unwrap();
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 09 - 15),
                -14_000,
                "Möbelhaus Beispiel",
                "Rate 1",
                "",
                "",
            ),
            (
                date!(2026 - 10 - 15),
                -14_000,
                "Möbelhaus Beispiel",
                "Rate 2",
                "",
                "",
            ),
        ],
    );
    assert_eq!(vertraege::laden(&t.h, v).unwrap().status, Status::Laeuft);
    assert!(offene(&t.h, vertraege::AUFGABE_RATE_FREI).is_empty());

    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 16),
            -14_000,
            "Möbelhaus Beispiel",
            "Rate 3",
            "",
            "",
        )],
    );
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    assert_eq!(
        vertrag.status,
        Status::Abgezahlt,
        "bleibt mit Historie erhalten"
    );
    assert_eq!(vertrag.beendet_zum, Some(date!(2026 - 11 - 15)));
    let frage = offene(&t.h, vertraege::AUFGABE_RATE_FREI);
    assert_eq!(frage.len(), 1);
    assert_eq!(
        frage[0].titel,
        "Ab Dezember 2026 werden 140,00 € im Monat frei"
    );
    assert_eq!(
        frage[0]
            .antworten
            .iter()
            .map(|a| a.kennung.as_str())
            .collect::<Vec<_>>(),
        ["reserve", "frei"],
        "ohne weiteren Kredit gibt es diese Antwort nicht"
    );

    // Ein Klick: nur ein Planposten (Umbuchung auf das Tagesgeld ab Dezember), keine Buchung.
    let posten_vorher = plan::alle_posten(&t.h).unwrap().len();
    let stand = |konto_id: i64| {
        kern::rechnen::kontostand(&t.h, konto_id, date!(2027 - 12 - 31))
            .unwrap()
            .betrag
            .cent
    };
    let (giro_vorher, tg_vorher) = (stand(k), stand(tagesgeld));
    aufgaben::beantworten(&t.h, frage[0].id, Some("reserve"), Quelle::Hand).unwrap();
    let posten = plan::alle_posten(&t.h).unwrap();
    assert_eq!(posten.len(), posten_vorher + 1);
    let neu = posten.last().unwrap();
    assert_eq!(
        (neu.richtung, neu.gegenkonto_id, neu.betrag, neu.ab),
        (
            Richtung::Umbuchung,
            Some(tagesgeld),
            Cent::new(14_000),
            date!(2026 - 12 - 01)
        )
    );
    assert_eq!(
        (stand(k), stand(tagesgeld)),
        (giro_vorher, tg_vorher),
        "nichts überwiesen"
    );
    // Noch einmal abgleichen: keine zweite Frage, kein zweiter Posten.
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    assert!(offene(&t.h, vertraege::AUFGABE_RATE_FREI).is_empty());
    assert_eq!(plan::alle_posten(&t.h).unwrap().len(), posten_vorher + 1);
}

// ── Fristen ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn fristen_kuendigung_stichtag_vorlauf_und_verlaengerung() {
    assert_eq!(
        fristen::kuendigung_bis(date!(2026 - 12 - 31), 1, Einheit::Monate),
        date!(2026 - 11 - 30)
    );
    assert_eq!(
        fristen::kuendigung_bis(date!(2026 - 12 - 31), 3, Einheit::Monate),
        date!(2026 - 09 - 30)
    );
    assert_eq!(
        fristen::kuendigung_bis(date!(2027 - 05 - 31), 3, Einheit::Monate),
        date!(2027 - 02 - 28)
    );
    assert_eq!(
        fristen::kuendigung_bis(date!(2027 - 03 - 14), 6, Einheit::Wochen),
        date!(2027 - 01 - 31)
    );
    assert_eq!(
        fristen::kuendigung_bis(date!(2027 - 01 - 01), 1, Einheit::Tage),
        date!(2026 - 12 - 31)
    );

    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let angaben = NeuerVertrag {
        laufzeit_bis: Some(date!(2026 - 12 - 31)),
        verlaengerung_monate: Some(12),
        kuendigungsfrist: Some((1, Einheit::Monate)),
        kuendigung_fundstelle: "§ 8, Seite 3".into(),
        ..NeuerVertrag::einfach(
            Art::Versicherung,
            "Kfz-Versicherung",
            k,
            Cent::new(46_800),
            Rhythmus::Jaehrlich,
            date!(2026 - 01 - 15),
        )
    };
    // Standard-Vorlauf 30 Tage: Am 30.10. noch nicht, am 31.10. (genau 30 Tage vorher) schon.
    let v = vertraege::anlegen(&t.h, &angaben, date!(2026 - 10 - 30)).unwrap();
    assert!(offene(&t.h, vertraege::AUFGABE_FRIST).is_empty());
    fristen::aufgaben_aktualisieren(&t.h, date!(2026 - 10 - 31)).unwrap();
    let frist = offene(&t.h, vertraege::AUFGABE_FRIST);
    assert_eq!(frist.len(), 1);
    assert_eq!(frist[0].titel, "Kündigung: Kfz-Versicherung");
    assert_eq!(frist[0].faellig, Some(date!(2026 - 11 - 30)));
    assert!(
        frist[0]
            .text
            .contains("Kündigung zum 31.12.2026 bis 30.11.2026 möglich")
            && frist[0].text.contains("bis 31.12.2027 weiter")
            && frist[0].text.contains("Fundstelle: § 8, Seite 3"),
        "{}",
        frist[0].text
    );
    // Am letzten Tag steht sie noch da (Stichtag eingeschlossen).
    fristen::aufgaben_aktualisieren(&t.h, HEUTE).unwrap();
    assert_eq!(offene(&t.h, vertraege::AUFGABE_FRIST).len(), 1);
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    assert_eq!(
        fristen::fristen(&t.h, &vertrag, HEUTE).unwrap()[0].datum,
        HEUTE
    );
    // Am Tag danach ist sie vorbei; die nächste Kündigung ist erst zum 31.12.2027 möglich.
    fristen::aufgaben_aktualisieren(&t.h, date!(2026 - 12 - 01)).unwrap();
    assert!(offene(&t.h, vertraege::AUFGABE_FRIST).is_empty());
    let naechste = fristen::fristen(&t.h, &vertrag, date!(2026 - 12 - 01)).unwrap();
    assert_eq!(naechste[0].datum, date!(2027 - 11 - 30));

    // Einstellung: 60 Tage Vorlauf.
    kern::einstellungen::setzen(&t.h, "vertraege.frist_vorlauf_tage", "60").unwrap();
    fristen::aufgaben_aktualisieren(&t.h, date!(2027 - 10 - 01)).unwrap();
    assert_eq!(offene(&t.h, vertraege::AUFGABE_FRIST).len(), 1);

    // „Vertrag behalten“: Die Frist wird nicht noch einmal gemeldet.
    let frage = offene(&t.h, vertraege::AUFGABE_FRIST);
    aufgaben::beantworten(&t.h, frage[0].id, Some("ok"), Quelle::Hand).unwrap();
    fristen::aufgaben_aktualisieren(&t.h, date!(2027 - 10 - 02)).unwrap();
    assert!(offene(&t.h, vertraege::AUFGABE_FRIST).is_empty());

    // Die Kündigung als Entwurf: Datum des Vertragsendes und Frist aus den Daten.
    let brief = vertraege::briefe::kuendigung(&t.h, &vertrag, date!(2027 - 10 - 02)).unwrap();
    assert!(brief.brief.contains("zum 31.12.2027"), "{}", brief.brief);
    assert!(brief.hinweis.contains("bis 30.11.2027"));

    // Gekündigt: keine Kündigungsfrist mehr.
    vertraege::status_setzen(
        &t.h,
        v,
        Status::Gekuendigt,
        Some(date!(2027 - 12 - 31)),
        date!(2027 - 10 - 02),
    )
    .unwrap();
    let vertrag = vertraege::laden(&t.h, v).unwrap();
    assert!(
        fristen::fristen(&t.h, &vertrag, date!(2027 - 10 - 02))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn fristen_zinsbindung_null_prozent_und_angebot_mit_fundstelle() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let kredit_id = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            bindung_bis: Some(date!(2026 - 12 - 15)),
            bindung_fundstelle: "Darlehensvertrag Seite 1".into(),
            ..kredit(k)
        },
        HEUTE,
    )
    .unwrap();
    let raten = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            darlehen: Some(Cent::new(120_000)),
            bindung_bis: Some(date!(2026 - 12 - 30)),
            ..NeuerVertrag::einfach(
                Art::Ratenkauf,
                "Fernseher 0 %",
                k,
                Cent::new(5_000),
                Rhythmus::Monatlich,
                date!(2026 - 07 - 01),
            )
        },
        HEUTE,
    )
    .unwrap();
    fristen::speichern(
        &t.h,
        None,
        &NeueFrist {
            vertrag_id: kredit_id,
            art: FristArt::Angebot,
            datum: date!(2026 - 12 - 10),
            titel: "Umschuldungsangebot Beispielbank".into(),
            dokument_id: None,
            fundstelle: "Angebot Seite 2".into(),
        },
        HEUTE,
    )
    .unwrap();
    let aufgaben_liste = offene(&t.h, vertraege::AUFGABE_FRIST);
    let titel: Vec<&str> = aufgaben_liste.iter().map(|a| a.titel.as_str()).collect();
    assert_eq!(
        titel,
        [
            "Angebot gültig bis: Autokredit",
            "Zinsbindung endet: Autokredit",
            "0-%-Phase endet: Fernseher 0 %"
        ],
        "nach Fälligkeit sortiert"
    );
    assert!(
        aufgaben_liste[0]
            .text
            .contains("Umschuldungsangebot Beispielbank: bis 10.12.2026.")
    );
    assert!(
        aufgaben_liste[0]
            .text
            .contains("Fundstelle: Angebot Seite 2")
    );
    assert!(
        aufgaben_liste[1]
            .text
            .contains("Die Zinsbindung (4,79 %) endet am 15.12.2026")
    );
    assert!(
        aufgaben_liste[2]
            .text
            .contains("Die 0-%-Phase endet am 30.12.2026")
    );
    let vertrag = vertraege::laden(&t.h, raten).unwrap();
    assert_eq!(
        fristen::fristen(&t.h, &vertrag, HEUTE).unwrap()[0].art,
        FristArt::NullProzent
    );
}

// ── Beispielhaushalt ────────────────────────────────────────────────────────────────────────

#[test]
fn beispielhaushalt_zeigt_vertraege_waechter_und_fristen() {
    use kern::beispiel;
    use kern::vertraege::ansicht;
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let a = ansicht::uebersicht(&h, heute).unwrap();
    let titel: Vec<&str> = a.gruppen.iter().map(|g| g.titel.as_str()).collect();
    assert_eq!(
        titel,
        [
            "Versicherungen",
            "Kredite und Finanzierungen",
            "Abos, Telefon und Mitgliedschaften",
            "Beendet"
        ]
    );
    let zeile = |name: &str| {
        a.gruppen
            .iter()
            .flat_map(|g| &g.zeilen)
            .find(|z| z.name == name)
            .unwrap_or_else(|| panic!("{name} fehlt"))
    };
    // Abnahmefall 13 im Beispiel: Mobilfunk 39,99 → 44,99 €.
    assert_eq!(
        zeile("Mobilfunk").pille.as_ref().unwrap().text,
        "+60,00 € im Jahr"
    );
    assert_eq!(zeile("Autokredit").betrag.text, "289,00 €");
    assert_eq!(
        zeile("Kfz-Versicherung").unter,
        "jährlich · Kündigung bis 30.11.2026"
    );
    assert_eq!(
        zeile("Ratenkauf Waschtrockner 0 %").unter,
        "abgezahlt am 01.08.2026"
    );
    // Belastung im Jahr: Rate × Zahlungen im Jahr, nur laufende Verträge.
    let jahr = a
        .kennzahlen
        .iter()
        .find(|k| k.schluessel == vertraege::schluessel::JAHRESBELASTUNG)
        .unwrap();
    assert_eq!(
        jahr.betrag.cent,
        28_900 * 12 + 41_280 + 18_640 * 12 + 3_999 * 12 + 4_699 * 12
    );
    assert_eq!(
        jahr.rechenweg.iter().map(|z| z.betrag.cent).sum::<i64>(),
        jahr.betrag.cent
    );
    // Wächter: Preiserhöhung Mobilfunk und die neue Lastschrift des Fitnessstudios.
    let arten: Vec<&str> = a.hinweise.iter().map(|w| w.art.as_str()).collect();
    assert_eq!(arten, ["neue_lastschrift", "preis"]);
    assert!(
        a.hinweise[1]
            .text
            .contains("+5,00 € je Monat, +60,00 € im Jahr")
    );
    assert!(a.hinweise[0].vorlage.is_some());
    // Frist: Die Kfz-Versicherung lässt sich nur noch heute kündigen.
    let frist = offene(&h, vertraege::AUFGABE_FRIST);
    assert_eq!(frist.len(), 1);
    assert_eq!(frist[0].faellig, Some(heute));
    // Offene Erstattung.
    assert_eq!(a.forderungen[0].offen.betrag.text, "39,95 €");

    // Autokredit: Tilgungsplan stimmt mit den Vertragszahlen überein.
    let kredit = ansicht::detail(&h, zeile("Autokredit").id, None, None, heute).unwrap();
    let plan = kredit.tilgungsplan.as_ref().unwrap();
    assert_eq!(plan.zeilen.len(), 59);
    assert_eq!(plan.pruefung.ton, "gut", "{}", plan.pruefung.text);
    assert_eq!(kredit.kacheln[0].wert, "6.788,62 €");
    assert_eq!(kredit.kacheln[3].wert, "25");
    assert_eq!(kredit.kacheln[4].wert, "354,02 €");
    assert!(
        kredit
            .abgleich
            .text
            .contains("2 Abbuchungen genau wie im Vertrag")
    );
    let v = kredit.varianten.as_ref().unwrap();
    assert_eq!(v.stichtag, "01.12.2026");
    assert_eq!(
        v.zeilen
            .iter()
            .map(|z| z.kennung.as_str())
            .collect::<Vec<_>>(),
        ["weiterzahlen", "sondertilgen", "abloesen"]
    );
    // Dieselbe Zahl an zwei Stellen: Zinsen bis Ende ab morgen = Zinsen der Variante „Weiterzahlen“
    // plus die Zinsen der Rate am Stichtag.
    assert!(v.zeilen[1].ersparnis.as_ref().unwrap().betrag.cent > 0);

    // Mobilfunk: 5,00 € Unterschied im Jahr 2026.
    let mobil = ansicht::detail(&h, zeile("Mobilfunk").id, None, None, heute).unwrap();
    assert_eq!(mobil.zahlungen.unterschied.betrag.text, "5,00 €");
    assert!(mobil.plan.contains("„Mobilfunk“"));

    // Alles noch einmal: nichts Neues.
    let vorher = aufgaben::offene(&h).unwrap().len();
    vertraege::alles_abgleichen(&h, heute).unwrap();
    assert_eq!(aufgaben::offene(&h).unwrap().len(), vorher);
}

// ── Review 3 · Befund 10/23: eine Gruppenliste, Rhythmus-Texte aus einer Quelle ─────────────

#[test]
fn review3_gruppe_wird_mitgespeichert_und_folgt_sonst_der_art() {
    use kern::vertraege::ansicht;
    use kern::vertraege::gruppe::Gruppe;
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 500_000);
    let a = ansicht::uebersicht(&t.h, HEUTE).unwrap();
    // Auswahl: „Passend zur Art“ und dieselben Gruppen wie die Vorschläge.
    let wahl: Vec<&str> = a.gruppen_wahl.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(
        wahl,
        [
            "Passend zur Art",
            "Wohnen und Energie",
            "Versicherungen",
            "Kredite und Finanzierungen",
            "Abos, Telefon und Mitgliedschaften",
            "Sonstige Verträge"
        ]
    );
    let wie_oft: Vec<&str> = a.rhythmen.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        wie_oft,
        [
            "jeden Monat",
            "alle 3 Monate",
            "alle 6 Monate",
            "einmal im Jahr",
            "nur einmal"
        ]
    );

    let mut e = a.neu.clone();
    e.konto_id = k;
    e.art = Art::Sonstiges;
    e.name = "Miete".into();
    e.anbieter = "Hausverwaltung Beispiel".into();
    e.rate = "980,00".into();
    e.erste_faelligkeit = "01.12.2026".into();
    e.gruppe = "wohnen".into();
    let id = ansicht::speichern(&t.h, &e, HEUTE).unwrap();
    let v = vertraege::laden(&t.h, id).unwrap();
    assert_eq!(v.gruppe(), Gruppe::Wohnen);
    let liste = ansicht::uebersicht(&t.h, HEUTE).unwrap();
    assert_eq!(liste.gruppen[0].titel, "Wohnen und Energie");
    assert_eq!(liste.gruppen[0].zeilen[0].name, "Miete");

    // Gruppe gleich der Art → nichts gespeichert; ändert sich die Art, wandert der Vertrag mit.
    let mut e2 = e.clone();
    e2.id = Some(id);
    e2.art = Art::Abo;
    e2.gruppe = "abos".into();
    ansicht::speichern(&t.h, &e2, HEUTE).unwrap();
    let v = vertraege::laden(&t.h, id).unwrap();
    assert_eq!(v.gruppe_gespeichert, None);
    assert_eq!(v.gruppe(), Gruppe::Abos);

    // Unbekannte Gruppe: verständlicher Fehler.
    e2.gruppe = "umbuchungen".into();
    assert!(ansicht::speichern(&t.h, &e2, HEUTE).is_err());
}
