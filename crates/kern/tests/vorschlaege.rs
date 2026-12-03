//! Schritt 6 · R3 · Vorschläge aus Buchungen (docs/PLAN-SCHRITT-6.md). Nur erfundene Daten.
//!
//! Monatsrhythmus, Jahresbeitrag, schwankender Strom, einmaliger Kauf, Gehalt, vorhandener Vertrag,
//! abgelehnter Vorschlag, alter Auszug, Wächter fragt schon, Folgefrage nach dem Zuordnen,
//! vorausgefülltes Formular und Annehmen – ohne KI und mit einer KI-Attrappe.

mod gemeinsam;

use gemeinsam::{Test, giro, haushalt};
use kern::aufgaben::{self, Aufgabe};
use kern::auszug::{self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis};
use kern::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use kern::datei::Quelle;
use kern::datum::Tag;
use kern::hintergrund::{Direkt, Still};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
use kern::plan::Rhythmus;
use kern::vertraege::{self, Art};
use kern::vorschlaege::{self, ANTWORT_NEIN, ART_BESITZ, ART_PLANPOSTEN, ART_VERTRAG};
use kern::{Cent, Haushalt, beispiel, kategorien};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

/// (Tag, Cent, Gegenpartei, Verwendungszweck, Gläubiger-ID, Mandat)
type Zeile<'a> = (Tag, i64, &'a str, &'a str, &'a str, &'a str);

/// Bucht Zeilen wie ein eingelesener Kontoauszug (mit allen Haken nach dem Buchen).
fn einlesen(h: &Haushalt, konto_id: i64, zeilen: &[Zeile]) -> Vec<i64> {
    let text = |s: &str| (!s.is_empty()).then(|| s.to_string());
    let vorher = anzahl_umsaetze(h);
    auszug::buchen(
        h,
        konto_id,
        &Auszug {
            konto: KontoHinweis::default(),
            von: None,
            bis: zeilen.iter().map(|z| z.0).max().unwrap(),
            anfangssaldo: None,
            endsaldo: None,
            waehrung: "EUR".into(),
            umsaetze: zeilen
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
                .collect(),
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
    // Neue Umsätze bekommen fortlaufende Kennungen in der Reihenfolge des Auszugs.
    (vorher + 1..=anzahl_umsaetze(h)).collect()
}

/// Höchste Kennung eines Umsatzes (Tests legen nie welche dazwischen an oder löschen).
fn anzahl_umsaetze(h: &Haushalt) -> i64 {
    let mut n = 0;
    while kategorien::liste::detail(h, n + 1).is_ok() {
        n += 1;
    }
    n
}

fn offen(h: &Haushalt, art: &str) -> Vec<Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == art)
        .collect()
}

fn alle_vorschlaege(h: &Haushalt) -> Vec<Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art.starts_with("vorschlaege."))
        .collect()
}

fn kategorie(h: &Haushalt, ids: &[i64], kennung: &str) {
    let k = kategorien::id_von(h, kennung).unwrap();
    for id in ids {
        kategorien::kategorie_setzen(h, *id, Some(k), false).unwrap();
    }
    // Wie in der Oberfläche: Danach lädt „Zu erledigen“ neu.
    vorschlaege::aktualisieren(h).unwrap();
}

fn einzige(h: &Haushalt, art: &str) -> Aufgabe {
    let liste = offen(h, art);
    assert_eq!(liste.len(), 1, "genau ein Vorschlag {art}: {liste:#?}");
    liste.into_iter().next().unwrap()
}

// ── Erkennen ───────────────────────────────────────────────────────────────────────────────

#[test]
fn monatsrhythmus_wird_vertrag_mit_naechster_faelligkeit() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 09 - 03),
                -2_990,
                "Fitnessstudio Beispiel",
                "Mitgliedsbeitrag",
                "",
                "",
            ),
            (
                date!(2026 - 10 - 03),
                -2_990,
                "Fitnessstudio Beispiel",
                "Mitgliedsbeitrag",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 03),
                -2_990,
                "Fitnessstudio Beispiel",
                "Mitgliedsbeitrag",
                "",
                "",
            ),
            // Einkäufe in unregelmäßigem Abstand: kein Vorschlag.
            (
                date!(2026 - 10 - 10),
                -4_312,
                "Markt am Eck",
                "Kartenzahlung",
                "",
                "",
            ),
            (
                date!(2026 - 10 - 17),
                -3_890,
                "Markt am Eck",
                "Kartenzahlung",
                "",
                "",
            ),
        ],
    );
    let a = einzige(&t.h, ART_VERTRAG);
    assert_eq!(a.titel, "Vertrag mit „Fitnessstudio Beispiel“?");
    assert!(
        a.text
            .contains("3 Zahlungen jeden Monat, zuletzt 29,90 € am 03.11.2026"),
        "{}",
        a.text
    );
    assert!(a.text.contains("nächste am 03.12.2026"), "{}", a.text);
    assert!(alle_vorschlaege(&t.h).len() == 1);
    let kennungen: Vec<&str> = a.antworten.iter().map(|x| x.kennung.as_str()).collect();
    assert_eq!(
        kennungen,
        ["formular:vertrag", "formular:planposten", "nein"]
    );
    assert_eq!(a.antworten[0].text, "Vertrag anlegen …");
    assert_eq!(a.antworten[2].text, "Nein, kein Vertrag");

    let v = vorschlaege::vorlage(&t.h, a.id, "vertrag", HEUTE).unwrap();
    let e = v.vertrag.unwrap();
    assert_eq!(e.art, Art::Abo);
    assert_eq!(e.anbieter, "Fitnessstudio Beispiel");
    assert_eq!(e.rate, "29,90");
    assert_eq!(e.rhythmus, Rhythmus::Monatlich);
    assert_eq!(e.erste_faelligkeit, "03.09.2026");
    assert_eq!(e.konto_id, k);
    assert_eq!(v.buchungen.len(), 3);
    assert_eq!(v.buchungen[0].datum, "03.11.2026");
    assert_eq!(v.ki, None, "ohne KI keine Ergänzung");
}

#[test]
fn jahresbeitrag_aus_zwei_lastschriften_im_jahresabstand() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2025 - 11 - 15),
                -8_450,
                "Haftpflicht Beispiel",
                "Jahresbeitrag 2026",
                "DE00ZZZ00000000001",
                "HP-77",
            ),
            (
                date!(2026 - 11 - 16),
                -8_450,
                "Haftpflicht Beispiel",
                "Jahresbeitrag 2027",
                "DE00ZZZ00000000001",
                "HP-77",
            ),
        ],
    );
    let a = einzige(&t.h, ART_VERTRAG);
    assert!(a.text.contains("2 Zahlungen einmal im Jahr"), "{}", a.text);
    assert!(
        a.text.contains("Lastschrift mit Mandat HP-77"),
        "{}",
        a.text
    );
    assert!(a.text.contains("nächste am 16.11.2027"), "{}", a.text);
    let e = vorschlaege::vorlage(&t.h, a.id, "vertrag", HEUTE)
        .unwrap()
        .vertrag
        .unwrap();
    assert_eq!(e.rhythmus, Rhythmus::Jaehrlich);
    assert_eq!(e.art, Art::Versicherung);
    assert_eq!(e.glaeubiger_id, "DE00ZZZ00000000001");
    assert_eq!(e.mandatsreferenz, "HP-77");
}

#[test]
fn schwankender_strom_nimmt_den_letzten_abschlag() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    let ids = einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 08 - 21),
                -9_600,
                "Stadtwerke Beispiel",
                "Abschlag Strom",
                "",
                "",
            ),
            (
                date!(2026 - 09 - 21),
                -9_600,
                "Stadtwerke Beispiel",
                "Abschlag Strom",
                "",
                "",
            ),
            (
                date!(2026 - 10 - 21),
                -11_200,
                "Stadtwerke Beispiel",
                "Abschlag Strom",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 20),
                -11_200,
                "Stadtwerke Beispiel",
                "Abschlag Strom",
                "",
                "",
            ),
        ],
    );
    kategorie(&t.h, &ids, "energie.strom");
    // Der Wächter meldet die Erhöhung als eigene Frage; der Vorschlag kommt trotzdem.
    assert_eq!(offen(&t.h, "waechter.preis").len(), 1);
    let a = einzige(&t.h, ART_VERTRAG);
    assert!(
        a.text.contains("4 Zahlungen jeden Monat, zuletzt 112,00 €"),
        "{}",
        a.text
    );
    // Schritt 7 · V: Eine einmalige Änderung wird als solche genannt (statt „zwischen … und …“).
    assert!(
        a.text
            .contains("Zuletzt 112,00 €, vorher 96,00 € – Erhöhung ab 10/2026?"),
        "{}",
        a.text
    );
    assert!(a.text.contains("Energie › Strom"), "{}", a.text);
    let e = vorschlaege::vorlage(&t.h, a.id, "vertrag", HEUTE)
        .unwrap()
        .vertrag
        .unwrap();
    assert_eq!(e.rate, "112,00");
    assert_eq!(e.art, Art::Sonstiges);
}

#[test]
fn einmaliger_kauf_wird_gegenstand_und_zahlung_verknuepft() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 300_000);
    let ids = einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 11 - 12),
                -89_900,
                "Elektro Beispiel",
                "Waschmaschine WM 7",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 13),
                -2_499,
                "Elektro Beispiel",
                "Kabel",
                "",
                "",
            ),
        ],
    );
    // Ohne passende Kategorie kein Vorschlag.
    assert!(offen(&t.h, ART_BESITZ).is_empty());
    kategorie(&t.h, &ids, "haushalt.haushaltswaren");
    // Unter dem Mindestbetrag (150 €) bleibt das Kabel draußen.
    let a = einzige(&t.h, ART_BESITZ);
    assert_eq!(
        a.titel,
        "„Elektro Beispiel“ 899,00 € – in Besitz aufnehmen?"
    );
    assert_eq!(a.antworten[0].text, "In Besitz aufnehmen …");
    let v = vorschlaege::vorlage(&t.h, a.id, "besitz", HEUTE).unwrap();
    let mut e = v.besitz.unwrap();
    assert_eq!(e.haendler, "Elektro Beispiel");
    assert_eq!(e.kaufdatum, "12.11.2026");
    assert_eq!(e.preis, "899,00");
    e.name = "Waschmaschine".into();
    e.garantie_monate = "24".into();
    let kauf = kern::besitz::kauf_speichern(&t.h, &e).unwrap();
    let satz = vorschlaege::angenommen(&t.h, a.id, "besitz", kauf, &[ids[0]], HEUTE).unwrap();
    assert_eq!(
        satz,
        "„Waschmaschine“ in Besitz aufgenommen; die Zahlung ist verknüpft."
    );
    let k = kern::besitz::kauf_laden(&t.h, kauf).unwrap();
    assert_eq!(k.umsatz_id, Some(ids[0]));
    assert!(offen(&t.h, ART_BESITZ).is_empty());
    vorschlaege::aktualisieren(&t.h).unwrap();
    assert!(offen(&t.h, ART_BESITZ).is_empty(), "kommt nicht wieder");
}

#[test]
fn gehalt_wird_planposten_mit_einnahme() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 10 - 30),
                285_000,
                "Arbeitgeber Beispiel GmbH",
                "Lohn/Gehalt 10/2026",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 27),
                285_000,
                "Arbeitgeber Beispiel GmbH",
                "Lohn/Gehalt 11/2026",
                "",
                "",
            ),
        ],
    );
    assert!(offen(&t.h, ART_VERTRAG).is_empty());
    let a = einzige(&t.h, ART_PLANPOSTEN);
    assert_eq!(
        a.titel,
        "Regelmäßiger Eingang von „Arbeitgeber Beispiel GmbH“ – planen?"
    );
    assert!(
        a.text.contains("2.850,00 € am 27.11.2026 auf Girokonto"),
        "{}",
        a.text
    );
    let v = vorschlaege::vorlage(&t.h, a.id, "planposten", HEUTE).unwrap();
    let p = v.planposten.unwrap();
    assert_eq!(p.richtung, kern::plan::Richtung::Einnahme);
    assert!(p.gehalt);
    assert_eq!(p.betrag, "2.850,00");
    assert_eq!(p.faelligkeitstag, 27);
    assert_eq!(p.ab, "30.10.2026");
    let id = kern::plan::blatt::posten_speichern(&t.h, &p).unwrap();
    let ids: Vec<i64> = v.buchungen.iter().map(|b| b.umsatz_id).collect();
    let satz = vorschlaege::angenommen(&t.h, a.id, "planposten", id, &ids, HEUTE).unwrap();
    assert_eq!(satz, "Planposten „Arbeitgeber Beispiel GmbH“ angelegt.");
    vorschlaege::aktualisieren(&t.h).unwrap();
    assert!(alle_vorschlaege(&t.h).is_empty());
}

// ── Nicht doppelt ──────────────────────────────────────────────────────────────────────────

#[test]
fn schon_vorhandener_vertrag_wird_nicht_vorgeschlagen() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    vertraege::anlegen(
        &t.h,
        &vertraege::NeuerVertrag {
            anbieter: "Fitnessstudio Beispiel".into(),
            ..vertraege::NeuerVertrag::einfach(
                Art::Abo,
                "Fitness",
                k,
                Cent::new(2_990),
                Rhythmus::Monatlich,
                date!(2026 - 09 - 03),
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
                date!(2026 - 09 - 03),
                -2_990,
                "Fitnessstudio Beispiel",
                "Beitrag",
                "",
                "",
            ),
            (
                date!(2026 - 10 - 03),
                -2_990,
                "Fitnessstudio Beispiel",
                "Beitrag",
                "",
                "",
            ),
        ],
    );
    assert!(alle_vorschlaege(&t.h).is_empty());
}

#[test]
fn abgelehnter_vorschlag_kommt_nicht_wieder_auch_nicht_auf_anderem_konto() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    let k2 = giro(&t.h, "Zweitkonto", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 09 - 05),
                -999,
                "Streamingdienst Beispiel",
                "Abo",
                "",
                "",
            ),
            (
                date!(2026 - 10 - 05),
                -999,
                "Streamingdienst Beispiel",
                "Abo",
                "",
                "",
            ),
        ],
    );
    let a = einzige(&t.h, ART_VERTRAG);
    aufgaben::beantworten(&t.h, a.id, Some(ANTWORT_NEIN), Quelle::Hand).unwrap();
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 05),
            -999,
            "Streamingdienst Beispiel",
            "Abo",
            "",
            "",
        )],
    );
    einlesen(
        &t.h,
        k2,
        &[
            (
                date!(2026 - 10 - 07),
                -999,
                "Streamingdienst Beispiel",
                "Abo",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 07),
                -999,
                "Streamingdienst Beispiel",
                "Abo",
                "",
                "",
            ),
        ],
    );
    kern::erfassen::zu_erledigen(&t.h, HEUTE).unwrap();
    assert!(alle_vorschlaege(&t.h).is_empty());
}

#[test]
fn alter_auszug_ausserhalb_des_waechter_rueckblicks_bringt_trotzdem_vorschlaege() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2025 - 01 - 02),
                -1_500,
                "Zeitung Beispiel",
                "Digitalabo",
                "",
                "",
            ),
            (
                date!(2025 - 02 - 02),
                -1_500,
                "Zeitung Beispiel",
                "Digitalabo",
                "",
                "",
            ),
            (
                date!(2025 - 03 - 02),
                -1_500,
                "Zeitung Beispiel",
                "Digitalabo",
                "",
                "",
            ),
        ],
    );
    einzige(&t.h, ART_VERTRAG);
    // Kommen danach auf dem Konto noch Monate ohne diese Zahlung, ist die Reihe vorbei.
    einlesen(
        &t.h,
        k,
        &[(
            date!(2025 - 09 - 01),
            -500,
            "Bäckerei",
            "Kartenzahlung",
            "",
            "",
        )],
    );
    assert!(
        alle_vorschlaege(&t.h).is_empty(),
        "vorbei: erledigt sich von selbst"
    );
}

#[test]
fn waechter_fragt_schon_dann_wartet_der_vorschlag() {
    let t = haushalt();
    let k = buchungen::konto_anlegen(
        &t.h,
        &NeuesKonto {
            name: "Girokonto",
            bank: "Testbank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::VonHand,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 01 - 01),
            anfangssaldo: Cent::new(100_000),
        },
    )
    .unwrap();
    einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 20),
            -4_210,
            "Versicherung Beispiel AG",
            "Beitrag Hausrat",
            "DE00ZZZ00000000002",
            "HR-1",
        )],
    );
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    let w = offen(&t.h, "waechter.neue_lastschrift");
    assert_eq!(w.len(), 1);
    vorschlaege::aktualisieren(&t.h).unwrap();
    assert!(
        offen(&t.h, ART_VERTRAG).is_empty(),
        "der Wächter fragt schon"
    );
    aufgaben::beantworten(&t.h, w[0].id, Some("ok"), Quelle::Hand).unwrap();
    vorschlaege::aktualisieren(&t.h).unwrap();
    let a = einzige(&t.h, ART_VERTRAG);
    assert!(
        a.text
            .contains("Wie oft gezahlt wird, zeigt eine einzelne Buchung noch nicht"),
        "{}",
        a.text
    );
}

// ── Folgefrage nach dem Zuordnen ───────────────────────────────────────────────────────────

#[test]
fn einzelne_lastschrift_mit_vertragskategorie_fragt_nach_dem_zuordnen() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    let ids = einlesen(
        &t.h,
        k,
        &[(
            date!(2026 - 11 - 02),
            -1_864,
            "Muster AG",
            "Beitrag 11/2026",
            "DE00ZZZ00000000003",
            "M-123",
        )],
    );
    // Ohne Kategorie verrät der Text keinen Vertrag.
    assert!(vorschlaege::zur_buchung(&t.h, ids[0]).unwrap().is_none());
    kategorie(&t.h, &ids, "versicherungen.haftpflicht_hausrat");
    // Erst fragt der Wächter („neue Lastschrift“); solange wartet die Folgefrage.
    assert!(vorschlaege::zur_buchung(&t.h, ids[0]).unwrap().is_none());
    let w = offen(&t.h, "waechter.neue_lastschrift");
    aufgaben::beantworten(&t.h, w[0].id, Some("ok"), Quelle::Hand).unwrap();
    let f = vorschlaege::zur_buchung(&t.h, ids[0]).unwrap().unwrap();
    assert_eq!(f.text, "Steckt ein Vertrag hinter „Muster AG“?");
    assert_eq!(f.aktion, "Vertrag anlegen …");
    assert_eq!(f.nein, "Nein, kein Vertrag");
    assert_eq!(f.nein_kennung, ANTWORT_NEIN);
    assert_eq!(f.art, "vertrag");
    let v = vorschlaege::vorlage(&t.h, f.aufgabe_id, "vertrag", HEUTE).unwrap();
    let e = v.vertrag.unwrap();
    assert_eq!(e.art, Art::Versicherung);
    // „11/2026“ im Zweck: monatlich.
    assert_eq!(e.rhythmus, Rhythmus::Monatlich);
    // Abgelehnt: keine Folgefrage mehr.
    aufgaben::beantworten(&t.h, f.aufgabe_id, Some(ANTWORT_NEIN), Quelle::Hand).unwrap();
    assert!(vorschlaege::zur_buchung(&t.h, ids[0]).unwrap().is_none());
}

#[test]
fn vertrag_anlegen_aus_dem_vorschlag_ordnet_die_buchungen_zu() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 09 - 15),
                -3_999,
                "Mobilfunk Beispiel",
                "Rechnung 09/2026",
                "",
                "",
            ),
            (
                date!(2026 - 10 - 15),
                -3_999,
                "Mobilfunk Beispiel",
                "Rechnung 10/2026",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 16),
                -3_999,
                "Mobilfunk Beispiel",
                "Rechnung 11/2026",
                "",
                "",
            ),
        ],
    );
    let a = einzige(&t.h, ART_VERTRAG);
    let v = vorschlaege::vorlage(&t.h, a.id, "vertrag", HEUTE).unwrap();
    let mut e = v.vertrag.unwrap();
    e.name = "Handyvertrag".into();
    e.kuendigungsfrist_zahl = "3".into();
    let id = vertraege::ansicht::speichern(&t.h, &e, HEUTE).unwrap();
    // Die Liste lädt nach dem Speichern neu – der Vorschlag erledigt sich dabei schon von selbst.
    kern::erfassen::zu_erledigen(&t.h, HEUTE).unwrap();
    let ids: Vec<i64> = v.buchungen.iter().map(|b| b.umsatz_id).collect();
    let satz = vorschlaege::angenommen(&t.h, a.id, "vertrag", id, &ids, HEUTE).unwrap();
    assert_eq!(
        satz,
        "Vertrag „Handyvertrag“ angelegt; 3 Buchungen zugeordnet."
    );
    assert_eq!(vertraege::zahlungen::zahlungen(&t.h, id).unwrap().len(), 3);
    // Angenommen: Auch wenn die Buchungen wieder frei würden, kommt der Vorschlag nicht wieder.
    vertraege::loeschen(&t.h, id).unwrap();
    vorschlaege::aktualisieren(&t.h).unwrap();
    assert!(alle_vorschlaege(&t.h).is_empty());
}

#[test]
fn einstellung_aus_schaltet_die_art_ab() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    kern::einstellungen::setzen(&t.h, "vorschlaege.vertrag", "nein").unwrap();
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 10 - 05),
                -999,
                "Streamingdienst Beispiel",
                "Abo",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 05),
                -999,
                "Streamingdienst Beispiel",
                "Abo",
                "",
                "",
            ),
        ],
    );
    assert!(offen(&t.h, ART_VERTRAG).is_empty());
    // Wieder an: der Vorschlag kommt (er war nie beantwortet).
    kern::einstellungen::setzen(&t.h, "vorschlaege.vertrag", "ja").unwrap();
    vorschlaege::aktualisieren(&t.h).unwrap();
    einzige(&t.h, ART_VERTRAG);
    // Mindestanzahl 3: zwei Zahlungen reichen nicht mehr, der Vorschlag erledigt sich.
    kern::einstellungen::setzen(&t.h, "vorschlaege.mindestens_zahlungen", "3").unwrap();
    vorschlaege::aktualisieren(&t.h).unwrap();
    assert!(offen(&t.h, ART_VERTRAG).is_empty());
}

// ── Beispielhaushalt ───────────────────────────────────────────────────────────────────────

#[test]
fn beispielhaushalt_fragt_nach_miete_und_strom() {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    kern::erfassen::zu_erledigen(&h, HEUTE).unwrap();
    let titel: Vec<String> = offen(&h, ART_VERTRAG)
        .into_iter()
        .map(|a| a.titel)
        .collect();
    assert_eq!(
        titel,
        [
            "Vertrag mit „Hausverwaltung Beispiel“?",
            "Vertrag mit „Stadtwerke“?"
        ]
    );
    // Die Miete hat schon einen Planposten: Der Vertrag würde ihn übernehmen.
    let miete = offen(&h, ART_VERTRAG).into_iter().next().unwrap();
    assert!(
        !miete
            .antworten
            .iter()
            .any(|a| a.kennung == "formular:planposten")
    );
    let e = vorschlaege::vorlage(&h, miete.id, "vertrag", HEUTE)
        .unwrap()
        .vertrag
        .unwrap();
    assert_eq!(e.plan, "vorhanden");
    assert!(e.planposten_id.is_some());
    // Verträge der Beispieldaten (Kredit, Versicherung, Abos) werden nicht noch einmal vorgeschlagen.
    assert!(offen(&h, ART_PLANPOSTEN).is_empty());
    let ansicht = vorschlaege::ansicht(&h, "vertrag", HEUTE).unwrap();
    // Dazu die regelmäßige Umbuchung (Lenas Sparrate, Schritt 7 · U) in derselben Liste.
    assert_eq!(ansicht.aufgaben.len(), 3);
    assert_eq!(ansicht.aufgaben[0].etikett, "Vertrag?");
    assert!(ansicht.aufgaben.iter().any(|a| a.etikett == "Umbuchung?"
        && a.titel == "Regelmäßige Umbuchung Girokonto Lena → Tagesgeld – planen?"));
}

// ── Mit KI ─────────────────────────────────────────────────────────────────────────────────

const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";

#[derive(Default)]
struct Attrappe {
    antworten: RefCell<Vec<String>>,
    gefragt: RefCell<Vec<String>>,
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        self.gefragt.borrow_mut().push(a.text.clone());
        let inhalt = self
            .antworten
            .borrow_mut()
            .pop()
            .expect("öfter gefragt als vorgesehen");
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(300),
            token_aus: Some(30),
        })
    }
}

fn ki_ein(t: &Test) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", AUSGEDACHT),
    ] {
        ki::einstellung_setzen(&t.h, s, w).unwrap();
    }
}

#[test]
fn ki_ergaenzt_art_und_namen_aber_keine_betraege_und_nur_einmal() {
    // Schritt 7 · V: Die KI ordnet im Hintergrund ein („Mit KI einordnen“); das Formular wartet
    // nie auf sie und nimmt ihr gespeichertes Ergebnis.
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    einlesen(
        &t.h,
        k,
        &[
            (
                date!(2026 - 10 - 01),
                -1_864,
                "Muster AG",
                "Beitrag Police 4711",
                "",
                "",
            ),
            (
                date!(2026 - 11 - 01),
                -1_864,
                "Muster AG",
                "Beitrag Police 4711",
                "",
                "",
            ),
        ],
    );
    let a = einzige(&t.h, ART_VERTRAG);
    ki_ein(&t);
    // Vor der Einordnung: Das Formular fragt die KI nicht, bietet aber „Mit KI ergänzen“ an.
    let v = vorschlaege::vorlage(&t.h, a.id, "vertrag", HEUTE).unwrap();
    assert!(v.ki_moeglich);
    assert_eq!(v.ki, None);
    let attrappe = Rc::new(Attrappe {
        antworten: RefCell::new(vec![
            r#"{"ergebnisse": [{"nr": 1, "vertrag": true, "gruppe": "versicherungen", "vertragsart": "versicherung", "anbieter": "Muster AG", "name": "Hausratversicherung", "hinweis": "Hausratversicherungen verlängern sich meist um ein Jahr; Kündigung drei Monate vor Ablauf.", "sicherheit": 88}]}"#.into(),
        ]),
        ..Attrappe::default()
    });
    let ergebnis = ki::mit_anbieter(attrappe.clone(), || {
        ki::vorschlag::einordnen(&Direkt(&t.h), &Still, HEUTE, None, false).unwrap()
    });
    assert_eq!(ergebnis.eingeordnet, 1);
    let v = vorschlaege::vorlage(&t.h, a.id, "vertrag", HEUTE).unwrap();
    assert!(!v.ki_moeglich);
    let e = v.vertrag.unwrap();
    assert_eq!(e.art, Art::Versicherung);
    assert_eq!(e.name, "Hausratversicherung");
    assert_eq!(e.anbieter, "Muster AG");
    // Betrag und Rhythmus kommen aus den Buchungen.
    assert_eq!(e.rate, "18,64");
    assert_eq!(e.rhythmus, Rhythmus::Monatlich);
    assert_eq!(
        v.ki.as_deref(),
        Some(
            "Von der KI ergänzt: Art „Versicherung“, Anbieter „Muster AG“, Name „Hausratversicherung“ – bitte prüfen."
        )
    );
    // Der Hinweis zu Laufzeit/Kündigung ist als Hinweis gekennzeichnet – kein Feld wird gefüllt.
    let u = v.uebersicht.unwrap();
    assert!(
        u.ki_hinweis
            .unwrap()
            .starts_with("Hinweis der KI (allgemein, bitte im Vertrag prüfen):")
    );
    assert_eq!(e.kuendigungsfrist_zahl, "");
    assert_eq!(e.laufzeit_bis, "");
    // Gesendet werden keine Beträge.
    let gesendet = attrappe.gefragt.borrow()[0].clone();
    assert!(gesendet.contains("GEGENSEITE: Muster AG"));
    assert!(!gesendet.contains("18,64"));
    // Ein zweiter Lauf fragt nicht noch einmal (die Attrappe hat keine Antwort mehr).
    let zweiter = ki::mit_anbieter(attrappe.clone(), || {
        ki::vorschlag::einordnen(&Direkt(&t.h), &Still, HEUTE, None, false).unwrap()
    });
    assert_eq!(zweiter.eingeordnet, 0);
    assert_eq!(attrappe.gefragt.borrow().len(), 1);
}
