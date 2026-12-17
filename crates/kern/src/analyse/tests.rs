//! Tests der Analyse im Hintergrund mit dem Beispielhaushalt (nur erfundene Daten) und einer
//! KI-Attrappe.

use super::ki::{self as ordnen, Geprueft};
use super::*;
use crate::beispiel::{self, HEUTE};
use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::hintergrund::{Direkt, Still};
use crate::kategorien::summen::{self, Filter};
use crate::ki::anbindung::{Anbieter, Anfrage, Rohantwort};
use crate::ki::{self as kimod, antwort, mit_anbieter};
use crate::plan::kalender::Monat;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use time::macros::date;

const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    (ordner, h)
}

/// Szenario „Aufgefallen“: Beispielhaushalt mit erfundenem Vorjahr und ein paar Auffälligkeiten.
fn szenario() -> (tempfile::TempDir, Haushalt) {
    let (ordner, h) = haushalt();
    assert_eq!(beispiel::analyse::szenario(&h).unwrap(), HEUTE);
    (ordner, h)
}

fn buchen(
    h: &Haushalt,
    konto: &str,
    tag: Tag,
    cent: i64,
    gegenpartei: &str,
    kategorie: &str,
) -> i64 {
    let konto_id: i64 = h
        .conn
        .query_row("SELECT id FROM konto WHERE name = ?1", [konto], |r| {
            r.get(0)
        })
        .unwrap();
    let id = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id,
            datum: tag,
            betrag: Cent::new(cent),
            gegenpartei,
            verwendungszweck: "Test",
            stufe: Stufe::Nachgewiesen,
            quelle: "test",
            kategorie: Some(kategorie),
        },
    )
    .unwrap();
    crate::kategorien::nach_dem_buchen(h, &[id]).unwrap();
    id
}

fn arten(funde: &[Fund]) -> Vec<&str> {
    funde.iter().map(|f| f.art.as_str()).collect()
}

fn fund<'a>(funde: &'a [Fund], anfang: &str) -> &'a Fund {
    funde
        .iter()
        .find(|f| f.schluessel.starts_with(anfang))
        .unwrap_or_else(|| {
            panic!(
                "kein Fund {anfang}: {:?}",
                funde.iter().map(|f| &f.schluessel).collect::<Vec<_>>()
            )
        })
}

fn zahl<'a>(f: &'a Fund, name: &str) -> &'a str {
    &f.zahlen
        .iter()
        .find(|z| z.name == name)
        .unwrap_or_else(|| panic!("Zahl {name} fehlt: {:?}", f.zahlen))
        .wert
}

// ── Rechnen ─────────────────────────────────────────────────────────────────

#[test]
fn durchschnitt_und_median_runden_kaufmaennisch() {
    assert_eq!(suchen::durchschnitt(&[]), 0);
    assert_eq!(suchen::durchschnitt(&[100, 101]), 101); // 100,5 → 101
    assert_eq!(suchen::durchschnitt(&[100, 100, 101]), 100); // 100,33 → 100
    assert_eq!(suchen::durchschnitt(&[1, 2, 2]), 2); // 1,67 → 2
    assert_eq!(suchen::median(&[]), 0);
    assert_eq!(suchen::median(&[500, 100, 300]), 300);
    assert_eq!(suchen::median(&[400, 100, 300, 201]), 251); // (201 + 300) / 2 = 250,5 → 251
}

#[test]
fn tiefster_stand_schaut_bis_zum_monatsende_oder_zum_naechsten() {
    // Noch genau sieben Tage bis zum Monatsende: der laufende Monat reicht.
    assert_eq!(
        suchen::stand_bis(date!(2026 - 11 - 23)),
        date!(2026 - 11 - 30)
    );
    // Weniger als sieben Tage: das Ende des Folgemonats.
    assert_eq!(
        suchen::stand_bis(date!(2026 - 11 - 24)),
        date!(2026 - 12 - 31)
    );
    // Am Monatsletzten und über den Jahreswechsel.
    assert_eq!(
        suchen::stand_bis(date!(2026 - 11 - 30)),
        date!(2026 - 12 - 31)
    );
    assert_eq!(
        suchen::stand_bis(date!(2026 - 12 - 31)),
        date!(2027 - 01 - 31)
    );
    assert_eq!(
        suchen::stand_bis(date!(2026 - 12 - 01)),
        date!(2026 - 12 - 31)
    );
    // Februar im Schaltjahr.
    assert_eq!(
        suchen::stand_bis(date!(2028 - 02 - 10)),
        date!(2028 - 02 - 29)
    );
}

// ── Suchen ──────────────────────────────────────────────────────────────────

#[test]
fn beispielhaushalt_meldet_nichts_was_schon_in_zu_erledigen_steht() {
    let (_o, h) = haushalt();
    let funde = suchen::alle(&h, HEUTE).unwrap();
    // Nur die Rückgabefrist der Kopfhörer: Für sie gibt es keinen offenen Punkt.
    assert_eq!(arten(&funde), vec!["frist"]);
    let f = &funde[0];
    assert_eq!(f.schluessel, "frist:besitz-widerruf-k4:2026-12-08");
    assert_eq!(f.titel, "Rückgabe möglich bis 08.12.2026: Kopfhörer Funk");
    assert_eq!(
        f.text,
        "Noch 8 Tage. Rückgabe (online, 14 Tage). Gekauft am 08.11.2026 bei Onlineshop."
    );
    assert_eq!(f.kennzahl.betrag.text, "8 Tage");
    assert_eq!(f.kennzahl.schluessel, format!("analyse:{}", f.schluessel));
    assert_eq!(zahl(f, "Frist"), "08.12.2026");
    assert_eq!(zahl(f, "Tage bis dahin"), "8");
    assert_eq!((f.gewicht, f.ton.as_str()), (75, "achtung"));
    assert_eq!(f.sprung.seite, "besitz");
    // Nicht doppelt: Diese Punkte stehen schon in „Zu erledigen“ …
    let offen = crate::aufgaben::offene(&h).unwrap();
    for art in [
        "vertraege.frist",
        "besitz.frist",
        "waechter.preis",
        "plan.engpass",
    ] {
        assert!(
            offen.iter().any(|a| a.art == art),
            "{art} fehlt im Beispiel"
        );
    }
    // … und der Strom läuft auf eine Erstattung hinaus (kein Fund).
    assert!(!funde.iter().any(|f| f.art.starts_with("prognose")));
    // Das Beispiel beginnt erst im Oktober: kein Monat zum Vergleichen, also weder Ausreißer noch Trend.
    assert!(
        !funde
            .iter()
            .any(|f| f.art == "trend" || f.art.starts_with("ausreisser"))
    );
}

#[test]
fn szenario_findet_trend_ausreisser_und_nachzahlung() {
    let (_o, h) = szenario();
    let funde = suchen::alle(&h, HEUTE).unwrap();

    // Trend: Mobilität ist von Juli bis Oktober drei Monate in Folge gestiegen (der laufende
    // November zählt nicht).
    let t = fund(&funde, "trend:mobilitaet:auf:");
    assert_eq!(t.schluessel, "trend:mobilitaet:auf:2026-10");
    assert_eq!(t.titel, "Mobilität: 3 Monate in Folge gestiegen");
    let monat = |m: u8| -> i64 {
        let m = Monat {
            jahr: 2026,
            monat: m,
        };
        -summen::je_kategorie(&h, &Filter::zeitraum(m.erster(), m.letzter()))
            .unwrap()
            .into_iter()
            .find(|s| s.kennzahl.titel == "Mobilität")
            .unwrap()
            .kennzahl
            .betrag
            .cent
    };
    let (juli, august, september, oktober) = (monat(7), monat(8), monat(9), monat(10));
    assert!(juli < august && august < september && september < oktober);
    // Die Zahlen sind dieselben wie in Auswertungen und Monatsblatt.
    assert_eq!(zahl(t, "Juli 2026"), Cent::new(juli).anzeigen());
    assert_eq!(zahl(t, "Oktober 2026"), Cent::new(oktober).anzeigen());
    assert_eq!(t.kennzahl.betrag.cent, oktober - juli);
    assert_eq!(zahl(t, "Anstieg"), Cent::new(oktober - juli).anzeigen());
    assert_eq!(zahl(t, "Monate in Folge"), "3");
    // „Ansehen“ öffnet die Auswertung dieses Bereichs je Monat.
    let a = t.sprung.abfrage.as_ref().unwrap();
    assert_eq!(a.kategorien, vec!["mobilitaet".to_string()]);
    assert_eq!(a.zeitraum, "letzte_6_monate");
    assert!(crate::auswertung::rechnen::rechnen(&h, HEUTE, a).is_ok());

    // Ausreißer im Monat: Haushalt im Oktober (ein Regal dazu).
    let m = fund(&funde, "ausreisser.monat:haushalt:");
    assert_eq!(m.schluessel, "ausreisser.monat:haushalt:2026-10");
    let ist = m.kennzahl.rechenweg[0].betrag.cent;
    let ueblich = -m.kennzahl.rechenweg[1].betrag.cent;
    assert_eq!(m.kennzahl.betrag.cent, ist - ueblich);
    assert!(ist * 100 >= ueblich * 150 && ist - ueblich >= 5000);
    assert!(
        m.kennzahl.rechenweg[1].text.contains("6 Monaten"),
        "{}",
        m.kennzahl.rechenweg[1].text
    );
    assert_eq!(zahl(m, "Oktober 2026"), Cent::new(ist).anzeigen());

    // Ungewöhnliche Buchung: der Staubsauger im November.
    let b = fund(&funde, "ausreisser.buchung:");
    assert!(
        b.text.contains("399,00 €") && b.text.contains("Elektronikmarkt Beispiel"),
        "{}",
        b.text
    );
    assert_eq!(zahl(b, "am"), "14.11.2026");
    assert_eq!(
        b.kennzahl.betrag.cent,
        b.kennzahl.rechenweg[0].betrag.cent + b.kennzahl.rechenweg[1].betrag.cent
    );
    assert_eq!(
        (b.sprung.seite.as_str(), b.sprung.reiter.as_deref()),
        ("geld", Some("buchungen"))
    );
    assert!(b.sprung.id.is_some());

    // Prognose Energie: Nachzahlung mit Spanne; nicht „deutlich“, also kein Punkt in „Zu erledigen“.
    let e = fund(&funde, "prognose.energie:");
    assert!(e.schluessel.ends_with(":2026-12-31"));
    let nach = e.kennzahl.betrag.cent;
    assert_eq!(
        nach,
        e.kennzahl.rechenweg[0].betrag.cent + e.kennzahl.rechenweg[1].betrag.cent
    );
    let spanne = e.kennzahl.rechenweg[2].betrag.cent;
    assert!(
        spanne > 0 && spanne < nach,
        "Spanne {spanne}, Nachzahlung {nach}"
    );
    // Schritt 10 · B2b: Schätzungen in ganzen Euro; der Rechenweg bleibt centgenau.
    assert_eq!(
        zahl(e, "mindestens"),
        Cent::new(nach - spanne).anzeigen_euro()
    );
    assert_eq!(
        zahl(e, "höchstens"),
        Cent::new(nach + spanne).anzeigen_euro()
    );
    assert_eq!(e.kennzahl.betrag.text, Cent::new(nach).anzeigen_etwa());
    assert_eq!(e.kennzahl.betrag.cent, nach);
    assert!(nach >= 5000, "{nach}");
    crate::energie::aufgaben_aktualisieren(&h, HEUTE).unwrap();
    assert!(
        !crate::aufgaben::offene(&h)
            .unwrap()
            .iter()
            .any(|a| a.art == crate::energie::ART_ABWEICHUNG)
    );

    // Wichtigstes zuerst; jeder Schlüssel einmal; jede Kennzahl heißt wie ihr Fund.
    assert!(funde.windows(2).all(|w| w[0].gewicht >= w[1].gewicht));
    for f in &funde {
        assert_eq!(
            funde
                .iter()
                .filter(|x| x.schluessel == f.schluessel)
                .count(),
            1
        );
        assert_eq!(f.kennzahl.schluessel, format!("analyse:{}", f.schluessel));
        assert!(Art::lesen(&f.art).is_some());
        assert!((0..=100).contains(&f.gewicht));
        // Jede Zahl des festen Textes steht auch in der Zahlenliste oder im Titel (für die KI).
        assert!(!f.zahlen.is_empty() && !f.text.is_empty() && !f.worum.is_empty());
    }
}

#[test]
fn monatswechsel_der_letzte_abgeschlossene_monat_zaehlt() {
    let (_o, h) = szenario();
    // Am 30.11. ist der Oktober der letzte abgeschlossene Monat …
    let funde = suchen::alle(&h, date!(2026 - 11 - 30)).unwrap();
    assert!(
        funde
            .iter()
            .any(|f| f.schluessel == "ausreisser.monat:haushalt:2026-10")
    );
    assert!(!funde.iter().any(|f| f.schluessel.ends_with(":2026-11")));
    // … am 01.12. der November (mit dem Staubsauger).
    let funde = suchen::alle(&h, date!(2026 - 12 - 01)).unwrap();
    let november = fund(&funde, "ausreisser.monat:haushalt:");
    assert_eq!(november.schluessel, "ausreisser.monat:haushalt:2026-11");
    assert!(
        !funde
            .iter()
            .any(|f| f.schluessel == "ausreisser.monat:haushalt:2026-10")
    );
}

#[test]
fn ohne_die_zusaetzlichen_buchungen_gibt_es_keinen_trend() {
    // Nur das erfundene Vorjahr: Mobilität schwankt, im Oktober liegt sie unter dem September.
    let (_o, h) = haushalt();
    beispiel::vorjahr::ergaenzen(&h).unwrap();
    let funde = suchen::alle(&h, HEUTE).unwrap();
    assert!(
        !funde
            .iter()
            .any(|f| f.schluessel.starts_with("trend:mobilitaet"))
    );
    assert!(!funde.iter().any(|f| f.art == "ausreisser.buchung"));
    // Mit einer längeren Folge als Regel fällt auch im Szenario der Trend weg, wenn sie nicht hält.
    let (_o, h) = szenario();
    crate::einstellungen::setzen(&h, EINSTELLUNG_TREND, "11").unwrap();
    let funde = suchen::alle(&h, HEUTE).unwrap();
    assert!(!funde.iter().any(|f| f.art == "trend"));
}

#[test]
fn wiederkehrende_und_kleine_buchungen_sind_keine_ausreisser() {
    let (_o, h) = haushalt();
    beispiel::vorjahr::ergaenzen(&h).unwrap();
    // Groß, aber dieselbe Gegenpartei bekam denselben Betrag schon einmal: keine Einzelausgabe.
    buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 11 - 10),
        -45_000,
        "Musikschule Beispiel",
        "Freizeit",
    );
    buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 05 - 10),
        -45_000,
        "Musikschule Beispiel",
        "Freizeit",
    );
    // Etwas größer als üblich, aber weit unter dem Dreifachen.
    buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 11 - 12),
        -9_000,
        "Baumarkt Beispiel",
        "Haushalt",
    );
    // Eine Umbuchung zählt nie.
    buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 11 - 13),
        -200_000,
        "Tagesgeld",
        "Umbuchung",
    );
    let funde = suchen::alle(&h, HEUTE).unwrap();
    assert!(
        !funde.iter().any(|f| f.art == "ausreisser.buchung"),
        "{:?}",
        arten(&funde)
    );
    // Einmalig und groß: ein Fund – und von zwei großen an dieselbe Gegenpartei nur der größere.
    let klein = buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 11 - 20),
        -60_000,
        "Möbelhaus Beispiel",
        "Haushalt",
    );
    let gross = buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 11 - 21),
        -70_000,
        "Möbelhaus Beispiel",
        "Haushalt",
    );
    let funde = suchen::alle(&h, HEUTE).unwrap();
    let b: Vec<&Fund> = funde
        .iter()
        .filter(|f| f.art == "ausreisser.buchung")
        .collect();
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].schluessel, format!("ausreisser.buchung:u{gross}"));
    assert_ne!(b[0].schluessel, format!("ausreisser.buchung:u{klein}"));
    // Stichtag: Der 30. Tag vor heute zählt noch (01.11.), der Tag davor nicht mehr.
    let (_o, h) = haushalt();
    beispiel::vorjahr::ergaenzen(&h).unwrap();
    let innen = buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 11 - 01),
        -80_000,
        "Zahnarzt Beispiel",
        "Haushalt",
    );
    buchen(
        &h,
        "Gemeinschaftskonto",
        date!(2026 - 10 - 31),
        -81_000,
        "Tischlerei Beispiel",
        "Haushalt",
    );
    let funde = suchen::alle(&h, HEUTE).unwrap();
    let b: Vec<&Fund> = funde
        .iter()
        .filter(|f| f.art == "ausreisser.buchung")
        .collect();
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].schluessel, format!("ausreisser.buchung:u{innen}"));
}

#[test]
fn bereich_bis_jahresende_nur_mit_vollstaendigem_vorjahr() {
    // Szenario: Die Daten beginnen am 30.09.2025 – das Vorjahr wäre unvollständig.
    let (_o, h) = szenario();
    assert!(
        !suchen::alle(&h, HEUTE)
            .unwrap()
            .iter()
            .any(|f| f.art == "prognose.bereich")
    );
    // Szenario „Dezember“ (Daten ab 31.12.2024): Vergleich mit 2025.
    let (_o, h) = haushalt();
    let heute = beispiel::berichte::dezember(&h).unwrap();
    let funde = suchen::alle(&h, heute).unwrap();
    let f = fund(&funde, "prognose.bereich:");
    assert!(f.schluessel.ends_with(":2026"));
    // Rechenweg: bisher + Rest = voraussichtlich; die Spanne liegt darum.
    let (bisher, rest) = (
        f.kennzahl.rechenweg[0].betrag.cent,
        f.kennzahl.rechenweg[1].betrag.cent,
    );
    assert_eq!(f.kennzahl.betrag.cent, bisher + rest);
    assert!(
        f.kennzahl.rechenweg[1].text.starts_with("Noch 1 Monate")
            || f.kennzahl.rechenweg[1].text.starts_with("Noch 1 Monat")
    );
    let vorjahr = f.kennzahl.rechenweg[3].betrag.cent;
    assert!(f.kennzahl.betrag.cent * 100 >= vorjahr * suchen::BEREICH_PROZENT);
    assert!(f.sprung.abfrage.as_ref().unwrap().vorjahr);
}

// ── Speichern, Status, Gewichtung ───────────────────────────────────────────

fn probe(schluessel: &str, art: Art, gewicht: i64) -> Fund {
    Fund {
        schluessel: schluessel.into(),
        art: art.kennung().into(),
        titel: format!("Titel {schluessel}"),
        text: "Fester Text mit 120,00 €.".into(),
        worum: format!("Worum {schluessel}"),
        kennzahl: FundKennzahl {
            schluessel: format!("analyse:{schluessel}"),
            titel: "Mehr als üblich".into(),
            betrag: betrag(Cent::new(12_000)),
            rechenweg: vec![],
        },
        zahlen: vec![Zahl {
            name: "mehr".into(),
            wert: "120,00 €".into(),
        }],
        sprung: Sprung::seite("geld", Some("buchungen"), None),
        gewicht,
        ton: "info".into(),
        thema: None,
    }
}

fn schluessel(h: &Haushalt, heute: Tag) -> Vec<String> {
    sichtbare(h, heute)
        .unwrap()
        .into_iter()
        .map(|g| g.fund.schluessel)
        .collect()
}

#[test]
fn faellig_einmal_am_tag_und_nach_dem_einlesen() {
    let (_o, h) = haushalt();
    assert!(faellig(&h, HEUTE).unwrap());
    let a = lauf(&Direkt(&h), &Still, HEUTE, false).unwrap();
    assert!(!a.lauf_faellig);
    assert_eq!(a.zeile, "Zuletzt analysiert heute · ohne KI · 1 Fund");
    assert!(!faellig(&h, HEUTE).unwrap());
    // Am nächsten Tag wieder – auch über den Monatswechsel.
    assert!(faellig(&h, date!(2026 - 12 - 01)).unwrap());
    let morgen = ansicht(&h, date!(2026 - 12 - 01)).unwrap();
    assert!(
        morgen.zeile.starts_with("Zuletzt analysiert am 30.11.2026"),
        "{}",
        morgen.zeile
    );
    // Nach dem Einlesen (neue Buchung) am selben Tag.
    buchen(
        &h,
        "Gemeinschaftskonto",
        HEUTE,
        -1_000,
        "Bäckerei Beispiel",
        "Lebensmittel",
    );
    assert!(faellig(&h, HEUTE).unwrap());
    lauf(&Direkt(&h), &Still, HEUTE, false).unwrap();
    assert!(!faellig(&h, HEUTE).unwrap());
    // Ausgeschaltet: nie fällig, die Kachel sagt es.
    crate::einstellungen::setzen(&h, EINSTELLUNG_AKTIV, "aus").unwrap();
    assert!(!faellig(&h, date!(2026 - 12 - 02)).unwrap());
    let aus = ansicht(&h, HEUTE).unwrap();
    assert!(!aus.aktiv && aus.funde.is_empty());
    assert!(aus.zeile.contains("ausgeschaltet"));
}

#[test]
fn status_spaeter_nicht_interessant_und_rueckgaengig() {
    let (_o, h) = haushalt();
    let funde = vec![
        probe("frist:a", Art::Frist, 90),
        probe("trend:a", Art::Trend, 50),
        probe("trend:b", Art::Trend, 45),
        probe("trend:c", Art::Trend, 30),
    ];
    speichern(&h, HEUTE, &funde).unwrap();
    assert_eq!(
        schluessel(&h, HEUTE),
        vec!["frist:a", "trend:a", "trend:b", "trend:c"]
    );

    // Später: bis heute + 7 Tage ausgeblendet; am Stichtag steht der Fund wieder da.
    let satz = rueckmelden(&h, HEUTE, "frist:a", "spaeter").unwrap();
    assert_eq!(satz, "Ausgeblendet bis 07.12.2026.");
    assert!(!schluessel(&h, HEUTE).contains(&"frist:a".to_string()));
    assert!(!schluessel(&h, date!(2026 - 12 - 06)).contains(&"frist:a".to_string()));
    assert!(schluessel(&h, date!(2026 - 12 - 07)).contains(&"frist:a".to_string()));
    // Rückgängig: wieder wie neu.
    rueckmelden(&h, HEUTE, "frist:a", "zurueck").unwrap();
    assert_eq!(schluessel(&h, HEUTE)[0], "frist:a");

    // Gesehen bleibt sichtbar, mit Status.
    rueckmelden(&h, HEUTE, "trend:a", "gesehen").unwrap();
    let a = ansicht(&h, HEUTE).unwrap();
    assert_eq!(
        a.funde
            .iter()
            .find(|f| f.schluessel == "trend:a")
            .unwrap()
            .status,
        "gesehen"
    );
    assert_eq!(a.funde[0].status, "neu");

    // Nicht interessant: weg – und beim nächsten Lauf sinkt das Gewicht der Art um 15.
    let satz = rueckmelden(&h, HEUTE, "trend:b", "nicht_interessant").unwrap();
    assert!(satz.contains("„Trend“"), "{satz}");
    assert_eq!(abzug(&h, HEUTE, "trend").unwrap(), 15);
    assert_eq!(abzug(&h, HEUTE, "frist").unwrap(), 0);
    speichern(&h, HEUTE, &funde).unwrap();
    // trend:a 50 − 15 = 35 bleibt (Status „gesehen“ auch), trend:c 30 − 15 = 15 liegt unter 25.
    assert_eq!(schluessel(&h, HEUTE), vec!["frist:a", "trend:a"]);
    assert_eq!(ansicht(&h, HEUTE).unwrap().funde[1].status, "gesehen");
    // Der abgelehnte Fund kommt nicht wieder, auch wenn er erneut gefunden wird.
    assert!(!schluessel(&h, HEUTE).contains(&"trend:b".to_string()));

    // Höchstens 45 Abzug, und nach 180 Tagen zählt eine Rückmeldung nicht mehr.
    for s in ["trend:a", "trend:c"] {
        rueckmelden(&h, HEUTE, s, "nicht_interessant").unwrap();
    }
    speichern(
        &h,
        HEUTE,
        &[
            probe("trend:d", Art::Trend, 80),
            probe("trend:e", Art::Trend, 80),
        ],
    )
    .unwrap();
    rueckmelden(&h, HEUTE, "trend:d", "nicht_interessant").unwrap();
    assert_eq!(abzug(&h, HEUTE, "trend").unwrap(), 45);
    assert_eq!(abzug(&h, HEUTE + Duration::days(180), "trend").unwrap(), 45);
    assert_eq!(abzug(&h, HEUTE + Duration::days(181), "trend").unwrap(), 0);
    // Rückgängig nimmt auch den Abzug zurück.
    rueckmelden(&h, HEUTE, "trend:d", "zurueck").unwrap();
    assert_eq!(abzug(&h, HEUTE, "trend").unwrap(), 45); // drei andere zählen weiter
    rueckmelden(&h, HEUTE, "trend:a", "zurueck").unwrap();
    assert_eq!(abzug(&h, HEUTE, "trend").unwrap(), 30);

    // Unbekanntes wird abgelehnt.
    assert!(rueckmelden(&h, HEUTE, "gibt:es:nicht", "spaeter").is_err());
    assert!(rueckmelden(&h, HEUTE, "frist:a", "loeschen").is_err());
}

#[test]
fn was_nicht_mehr_auffaellt_verschwindet_und_behaelt_seinen_status() {
    let (_o, h) = haushalt();
    speichern(
        &h,
        HEUTE,
        &[
            probe("trend:a", Art::Trend, 50),
            probe("frist:a", Art::Frist, 60),
        ],
    )
    .unwrap();
    rueckmelden(&h, HEUTE, "trend:a", "gesehen").unwrap();
    speichern(&h, HEUTE, &[probe("frist:a", Art::Frist, 60)]).unwrap();
    assert_eq!(schluessel(&h, HEUTE), vec!["frist:a"]);
    // Taucht er wieder auf, ist er noch „gesehen“.
    speichern(
        &h,
        HEUTE,
        &[
            probe("trend:a", Art::Trend, 50),
            probe("frist:a", Art::Frist, 60),
        ],
    )
    .unwrap();
    let a = ansicht(&h, HEUTE).unwrap();
    assert_eq!(
        a.funde
            .iter()
            .find(|f| f.schluessel == "trend:a")
            .unwrap()
            .status,
        "gesehen"
    );
}

// ── Die KI ordnet und formuliert ────────────────────────────────────────────

/// Antwortet mit festen Texten der Reihe nach und merkt sich, was gefragt wurde.
struct Attrappe {
    antworten: RefCell<Vec<Result<String, String>>>,
    gefragt: RefCell<Vec<(String, String)>>,
    /// Temperatur und Antwortlänge der Anfragen.
    vorgaben: RefCell<Vec<(Option<u16>, Option<u32>)>>,
}

impl Attrappe {
    fn neu(antworten: &[Result<&str, &str>]) -> Rc<Attrappe> {
        Rc::new(Attrappe {
            antworten: RefCell::new(
                antworten
                    .iter()
                    .rev()
                    .map(|a| a.map(String::from).map_err(String::from))
                    .collect(),
            ),
            gefragt: RefCell::new(Vec::new()),
            vorgaben: RefCell::new(Vec::new()),
        })
    }

    fn anzahl(&self) -> usize {
        self.gefragt.borrow().len()
    }
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        self.gefragt
            .borrow_mut()
            .push((a.system.clone(), a.text.clone()));
        self.vorgaben
            .borrow_mut()
            .push((a.temperatur, a.antwort_token));
        let inhalt = self
            .antworten
            .borrow_mut()
            .pop()
            .unwrap_or_else(|| Err("Keine weitere Antwort vorbereitet.".into()))?;
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(600),
            token_aus: Some(200),
        })
    }
}

fn ki_lokal(h: &Haushalt) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.vorlage", "lokal"),
        ("ki.adresse", "http://192.168.178.20:11434/v1"),
    ] {
        kimod::einstellung_setzen(h, s, w).unwrap();
    }
}

fn ki_anbieter(h: &Haushalt) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", AUSGEDACHT),
    ] {
        kimod::einstellung_setzen(h, s, w).unwrap();
    }
}

fn zeilen() -> Vec<String> {
    vec![
        "Ausreißer im Monat | Freizeit im Februar 2027 | Februar 2027: 410,00 €; üblich: 240,00 €; mehr als üblich: 170,00 €".to_string(),
        "Frist | Kündigungsfrist Mobilfunkvertrag | Frist: 19.03.2027; Tage bis dahin: 14".to_string(),
        "Frist | Rückgabe Kopfhörer | Frist: 12.03.2027; Tage bis dahin: 7".to_string(),
    ]
}

fn gelesen(roh: &str) -> Geprueft {
    ordnen::pruefen(
        &antwort::json_finden(roh).expect("JSON in der Antwort"),
        &zeilen(),
    )
}

const GUT: &str = r#"{"reihenfolge": ["f3", "f2", "f1"],
 "texte": [{"fund": "f1", "titel": "Freizeit teurer als üblich", "text": "Im Februar 2027 lagen die Ausgaben für Freizeit bei 410,00 €. Üblich sind 240,00 €."},
           {"fund": "f2", "titel": "Kündigungsfrist läuft bald ab", "text": "Der Mobilfunkvertrag lässt sich noch bis zum 19.03.2027 kündigen, das sind noch 14 Tage."}],
 "zusammen": [{"funde": ["f2", "f3"], "titel": "Zwei Fristen im März", "text": "Die Rückgabe der Kopfhörer endet am 12.03.2027, die Kündigungsfrist am 19.03.2027."}],
 "themen": [{"frage": "Wie haben sich die Ausgaben für Freizeit entwickelt?", "kennzahl": "ausgaben", "gruppe": "monat", "zeitraum": "letzte_12_monate", "kategorien": ["freizeit"]}]}"#;

#[test]
fn pruefen_gueltige_antwort() {
    let g = gelesen(GUT);
    assert!(g.brauchbar() && !g.unsicher && g.geordnet);
    assert_eq!(g.reihenfolge, vec![2, 1, 0]);
    assert_eq!(g.texte.len(), 2);
    assert_eq!(g.texte[0].fund, 0);
    assert_eq!(g.texte[0].titel, "Freizeit teurer als üblich");
    // Hauptfund der Zusammenfassung ist, wer in der Reihenfolge zuerst kommt (f3).
    assert_eq!(g.gruppen.len(), 1);
    assert_eq!(
        (g.gruppen[0].haupt, g.gruppen[0].weitere.clone()),
        (2, vec![1])
    );
    assert!(g.verworfen.is_empty(), "{:?}", g.verworfen);
    assert_eq!(g.themen_roh.len(), 1);
}

#[test]
fn pruefen_unordentliche_antwort_mit_denktext_und_zaun() {
    let roh = format!(
        "<think>\nDie Frist f3 ist am dringendsten {{weil nur 7 Tage}}. Ich rechne nichts.\n</think>\nGern, hier ist die Übersicht:\n```json\n{}\n```\nIch hoffe, das hilft!",
        GUT.replace(
            "\"f3\", \"f2\", \"f1\"",
            "\"F3\", 2, \"f1\", \"f9\", \"f3\""
        )
    );
    let g = gelesen(&roh);
    // Großbuchstabe, bloße Nummer, unbekannte und doppelte Kennung: gelesen bzw. überlesen.
    assert_eq!(g.reihenfolge, vec![2, 1, 0]);
    assert_eq!(g.texte.len(), 2);
    // Fehlt die Reihenfolge ganz, bleibt die bisherige – die Texte gelten trotzdem.
    let g =
        gelesen(r#"Hier: {"texte": [{"fund": "f2", "titel": "Frist", "text": "Noch 14 Tage."}],}"#);
    assert!(!g.geordnet && g.brauchbar());
    assert_eq!(g.reihenfolge, vec![0, 1, 2]);
    assert_eq!(g.texte.len(), 1);
}

#[test]
fn pruefen_erfundene_zahl_verwirft_nur_diesen_text() {
    // 170 + 240 = 410 stimmt – aber „70 %“ steht nirgends: selbst gerechnet.
    let roh = GUT.replace(
        "Üblich sind 240,00 €.",
        "Das sind rund 70 % mehr als üblich.",
    );
    let g = gelesen(&roh);
    assert_eq!(g.texte.len(), 1);
    assert_eq!(g.texte[0].fund, 1);
    assert_eq!(g.verworfen.len(), 1);
    assert!(
        g.verworfen[0].contains("f1") && g.verworfen[0].contains("„70“"),
        "{:?}",
        g.verworfen
    );
    assert!(g.brauchbar());
    // Eine Zahl aus einem anderen Fund gilt nicht: 19.03.2027 gehört zu f2, nicht zu f1.
    let roh = GUT.replace(
        "Üblich sind 240,00 €.",
        "Am 19.03.2027 endet außerdem eine Frist.",
    );
    assert_eq!(gelesen(&roh).texte.len(), 1);
    // Dieselbe Zahl in anderer Schreibweise ist dieselbe Zahl.
    let roh = GUT.replace("bei 410,00 €", "bei 410 €");
    assert_eq!(gelesen(&roh).texte.len(), 2);
    // Zusammenfassung mit fremder Zahl oder nur einem Fund: verworfen.
    let roh = GUT.replace(
        "die Kündigungsfrist am 19.03.2027",
        "die Kündigungsfrist am 20.03.2027",
    );
    let g = gelesen(&roh);
    assert!(g.gruppen.is_empty() && g.verworfen.len() == 1);
    let roh = GUT.replace("\"funde\": [\"f2\", \"f3\"]", "\"funde\": [\"f2\"]");
    assert!(gelesen(&roh).gruppen.is_empty());
    // Zu lang, leer.
    let lang = "x".repeat(ordnen::TEXT_HOECHSTENS + 1);
    let roh = GUT.replace(
        "Der Mobilfunkvertrag lässt sich noch bis zum 19.03.2027 kündigen, das sind noch 14 Tage.",
        &lang,
    );
    assert_eq!(gelesen(&roh).texte.len(), 1);
}

#[test]
fn pruefen_ungueltig_und_unsicher() {
    assert!(antwort::json_finden("Dazu kann ich leider nichts sagen.").is_none());
    let g = gelesen(r#"{"antwort": "Alles in Ordnung!"}"#);
    assert!(!g.brauchbar());
    assert_eq!(g.reihenfolge, vec![0, 1, 2]);
    // „unsicher“ verwirft alles, auch wenn Texte dabei sind.
    let g = gelesen(&GUT.replacen('{', "{\"unsicher\": true, ", 1));
    assert!(g.unsicher && !g.brauchbar());
    assert!(g.texte.is_empty() && g.reihenfolge == vec![0, 1, 2]);
}

#[test]
fn lauf_mit_lokalem_modell_ordnet_formuliert_und_prueft() {
    let (_o, h) = szenario();
    ki_lokal(&h);
    let funde = suchen::alle(&h, HEUTE).unwrap();
    // Kennungen wie in der gesendeten Liste (nach Gewicht).
    let nr = |anfang: &str| {
        format!(
            "f{}",
            funde
                .iter()
                .position(|f| f.schluessel.starts_with(anfang))
                .unwrap()
                + 1
        )
    };
    let (frist, energie, buchung, monat, trend) = (
        nr("frist:"),
        nr("prognose.energie:"),
        nr("ausreisser.buchung:"),
        nr("ausreisser.monat:haushalt"),
        nr("trend:mobilitaet"),
    );
    let t = fund(&funde, "trend:mobilitaet");
    let e = fund(&funde, "prognose.energie:");
    let antwort = format!(
        "<think>Ich nehme nur Zahlen aus den Zeilen.</think>\nHier die Übersicht:\n```json\n{}\n```",
        json!({
            "reihenfolge": [energie, frist, trend, monat, buchung],
            "texte": [
                {"fund": energie, "titel": "Strom: Nachzahlung zeichnet sich ab",
                 "text": format!("Zur Abrechnung am {} ist mit einer Nachzahlung von etwa {} zu rechnen.", zahl(e, "Abrechnung am"), zahl(e, "voraussichtliche Nachzahlung"))},
                {"fund": trend, "titel": "Tanken wird teurer",
                 "text": format!("Die Ausgaben für Mobilität steigen seit drei Monaten, zuletzt auf {} – das sind 40 % mehr.", zahl(t, "Oktober 2026"))},
                {"fund": "f99", "titel": "Gibt es nicht", "text": "Nichts."}
            ],
            "zusammen": [
                {"funde": [monat, buchung], "titel": "Haushalt: zwei größere Anschaffungen", "text": "Im Bereich Haushalt gab es zuletzt zwei größere Ausgaben."}
            ],
            "themen": [
                {"frage": "Wie haben sich die Tankkosten entwickelt?", "kennzahl": "ausgaben", "gruppe": "monat", "zeitraum": "letzte_12_monate", "kategorien": ["mobilitaet.tanken"]},
                {"frage": "Wofür geben wir am meisten aus?", "kennzahl": "ausgaben", "gruppe": "kategorie", "zeitraum": "dieses_jahr", "kategorien": []},
                {"frage": "Was ist mit dem Wetter?", "kennzahl": "wetter", "gruppe": "monat"},
                {"frage": "Warum 399,00 € für Haushalt?", "kennzahl": "ausgaben", "gruppe": "monat", "kategorien": ["haushalt"]}
            ]
        })
    );
    let attrappe = Attrappe::neu(&[Ok(&antwort)]);
    let a = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, false)).unwrap();
    assert_eq!(attrappe.anzahl(), 1);

    // Lokales Modell: Temperatur des Prompts, aber keine Antwortlänge (Denk-Modelle zählen ihr
    // Nachdenken mit).
    let p = crate::ki::prompts::laden("analyse");
    assert_eq!(attrappe.vorgaben.borrow()[0], (p.temperatur, None));
    // Gesendet: Prompt „analyse“, je Fund eine Zeile mit seinen Zahlen, der Vorrat – geschwärzt.
    let (system, text) = attrappe.gefragt.borrow()[0].clone();
    assert!(system.contains("# Rolle") && system.contains("\"reihenfolge\""));
    assert!(text.contains("HEUTE: 30.11.2026"));
    assert!(
        text.contains(&format!("{trend} | Trend | Mobilität seit Juli 2026 | ")),
        "{text}"
    );
    assert!(text.contains("KATEGORIEN:") && text.contains("mobilitaet = Mobilität"));
    // Keine IBAN des Haushalts im Text (geschwärzt wie jeder Auftrag).
    let ibans: Vec<String> = {
        let mut stmt = h
            .conn
            .prepare("SELECT iban FROM konto WHERE iban <> ''")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert!(!ibans.is_empty() && ibans.iter().all(|i| !text.contains(i.as_str())));

    // Reihenfolge der KI; die Zusammenfassung steht am Hauptfund (zuerst in der Reihenfolge).
    assert_eq!(a.quelle, "ki");
    let schluessel: Vec<&str> = a.funde.iter().map(|f| f.schluessel.as_str()).collect();
    assert!(schluessel[0].starts_with("prognose.energie:"));
    assert!(schluessel[1].starts_with("frist:"));
    assert!(schluessel[2].starts_with("trend:mobilitaet"));
    assert!(schluessel[3].starts_with("ausreisser.monat:haushalt"));
    assert!(
        !schluessel
            .iter()
            .any(|s| s.starts_with("ausreisser.buchung"))
    );
    let haupt = &a.funde[3];
    assert_eq!(haupt.titel, "Haushalt: zwei größere Anschaffungen");
    assert!(haupt.von_ki);
    assert_eq!(haupt.zusammen.len(), 1);
    assert!(
        haupt.zusammen[0]
            .schluessel
            .starts_with("ausreisser.buchung:")
    );
    assert_eq!(
        haupt.zusammen[0].kennzahl.schluessel,
        format!("analyse:{}", haupt.zusammen[0].schluessel)
    );

    // Geprüfter Text der KI; der mit „40 %“ (selbst gerechnet) ist verworfen – dort der feste Text.
    assert_eq!(a.funde[0].titel, "Strom: Nachzahlung zeichnet sich ab");
    assert!(a.funde[0].von_ki);
    assert!(!a.funde[2].von_ki);
    assert_eq!(a.funde[2].titel, "Mobilität: 3 Monate in Folge gestiegen");
    assert!(!a.funde[1].von_ki); // zur Frist hat die KI nichts geschrieben
    // Die Kennzahl ist immer die des Programms.
    assert_eq!(a.funde[0].kennzahl, e.kennzahl);

    // Themen: zwei gültige; „Wetter“ (keine Kennzahl) und die Frage mit Zahl fallen weg.
    let fragen: Vec<&str> = a.themen.iter().map(|t| t.frage.as_str()).collect();
    assert_eq!(
        fragen,
        vec![
            "Wie haben sich die Tankkosten entwickelt?",
            "Wofür geben wir am meisten aus?"
        ]
    );
    assert_eq!(
        a.themen[0].abfrage.kategorien,
        vec!["mobilitaet.tanken".to_string()]
    );
    for t in &a.themen {
        assert!(crate::auswertung::rechnen::rechnen(&h, HEUTE, &t.abfrage).is_ok());
    }
    assert!(a.hinweis.starts_with(ordnen::HINWEIS_KI), "{}", a.hinweis);
    assert!(a.hinweis.contains("verworfen"), "{}", a.hinweis);
    assert_eq!(
        a.zeile,
        format!(
            "Zuletzt analysiert heute · lokales Modell · {} Funde",
            funde.len()
        )
    );

    // Protokoll: Aktion, Prompt mit Version, keine Kosten beim lokalen Modell.
    let (aktion, prompt, status, kosten, hinweis): (String, String, String, i64, String) = h
        .conn
        .query_row(
            "SELECT aktion, prompt, status, kosten_millicent, hinweis FROM ki_auftrag ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(
        (aktion.as_str(), status.as_str(), kosten),
        (KI_AKTION, "ok", 0)
    );
    assert_eq!(prompt, crate::ki::prompts::laden("analyse").kennung());
    assert!(
        hinweis.contains("Funde geordnet: 1 formuliert, 1 zusammengefasst, 2 Themen"),
        "{hinweis}"
    );

    // Kein zweiter Auftrag am selben Tag ohne neue Daten …
    let b = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, false)).unwrap();
    assert_eq!(attrappe.anzahl(), 1);
    assert_eq!(b, a);
    // … und „Neu analysieren“ mit denselben Funden nimmt die frühere Antwort (gleicher Inhalt).
    let c = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, true)).unwrap();
    assert_eq!(attrappe.anzahl(), 1);
    assert_eq!(c.funde, a.funde);

    // Fällt die KI beim nächsten Lauf aus, gilt der Text der Zusammenfassung nicht mehr (er spricht
    // von zwei Funden); beide stehen wieder einzeln mit festem Text da. Andere Texte bleiben.
    kimod::einstellung_setzen(&h, "ki.aktiv", "nein").unwrap();
    let d = lauf(&Direkt(&h), &Still, HEUTE, true).unwrap();
    let haushalt = d
        .funde
        .iter()
        .find(|f| f.schluessel.starts_with("ausreisser.monat:haushalt"))
        .unwrap();
    assert!(!haushalt.von_ki && haushalt.zusammen.is_empty());
    assert_eq!(haushalt.titel, "Haushalt: im Oktober mehr als üblich");
    assert!(
        d.funde
            .iter()
            .any(|f| f.schluessel.starts_with("ausreisser.buchung"))
    );
    let strom = d
        .funde
        .iter()
        .find(|f| f.schluessel.starts_with("prognose.energie"))
        .unwrap();
    assert!(
        strom.von_ki,
        "ein geprüfter Text bleibt, solange die Zahlen dieselben sind"
    );
    assert_eq!(d.quelle, "baustein");
}

#[test]
fn text_der_ki_gilt_nur_solange_die_zahlen_stimmen() {
    let (_o, h) = haushalt();
    ki_lokal(&h);
    let antwort = r#"{"reihenfolge": ["f1"], "texte": [{"fund": "f1", "titel": "Kopfhörer: Rückgabe endet bald", "text": "Die Rückgabe ist noch bis zum 08.12.2026 möglich."}], "zusammen": [], "themen": []}"#;
    let attrappe = Attrappe::neu(&[Ok(antwort)]);
    let a = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, false)).unwrap();
    assert_eq!(a.funde[0].titel, "Kopfhörer: Rückgabe endet bald");
    // Zu wenige Themen von der KI: die festen füllen auf.
    assert_eq!(a.themen.len(), 2);
    // Am nächsten Tag sind es 7 Tage: andere Zahlen, der alte Text passt nicht mehr. Die KI fällt
    // aus – es steht der feste Text mit den heutigen Zahlen da.
    let morgen = date!(2026 - 12 - 01);
    let kaputt = Attrappe::neu(&[Err("Keine Verbindung zum lokalen Modell.")]);
    let b = mit_anbieter(kaputt.clone(), || lauf(&Direkt(&h), &Still, morgen, false)).unwrap();
    assert_eq!(kaputt.anzahl(), 1);
    assert!(!b.funde[0].von_ki);
    assert!(
        b.funde[0].text.starts_with("Noch 7 Tage."),
        "{}",
        b.funde[0].text
    );
    assert_eq!(b.quelle, "baustein");
    assert!(
        b.hinweis.starts_with("Feste Texte – Keine Verbindung"),
        "{}",
        b.hinweis
    );
    assert!(b.zeile.contains("ohne KI"));
}

#[test]
fn ohne_ki_feste_texte_nach_gewicht() {
    let (_o, h) = szenario();
    let attrappe = Attrappe::neu(&[]);
    let a = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, false)).unwrap();
    assert_eq!(attrappe.anzahl(), 0);
    assert_eq!(a.quelle, "baustein");
    assert_eq!(a.hinweis, "");
    assert!(a.funde.iter().all(|f| !f.von_ki && f.zusammen.is_empty()));
    let erwartet: Vec<String> = suchen::alle(&h, HEUTE)
        .unwrap()
        .into_iter()
        .map(|f| f.schluessel)
        .collect();
    assert_eq!(
        a.funde
            .iter()
            .map(|f| f.schluessel.clone())
            .collect::<Vec<_>>(),
        erwartet
    );
    assert_eq!(a.sichtbar, SICHTBAR.min(a.funde.len()));
    // Feste Folgefragen: die der Funde, dann allgemeine – jede ist eine gültige Auswertung.
    assert!((2..=3).contains(&a.themen.len()));
    assert!(a.themen[0].frage.contains("Haushalt") || a.themen[0].frage.contains("Mobilität"));
    for t in &a.themen {
        assert!(crate::auswertung::rechnen::rechnen(&h, HEUTE, &t.abfrage).is_ok());
    }
    assert!(a.zeile.contains("ohne KI"));
    assert_eq!(a.leer, None);
}

#[test]
fn anbieter_mit_kosten_nur_wenn_eingeschaltet() {
    let (_o, h) = haushalt();
    ki_anbieter(&h);
    assert!(!ki_erlaubt(&h).unwrap());
    let attrappe = Attrappe::neu(&[Ok(
        r#"{"reihenfolge": ["f1"], "texte": [{"fund": "f1", "titel": "Rückgabe endet bald", "text": "Noch 8 Tage."}]}"#,
    )]);
    let a = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, false)).unwrap();
    assert_eq!(
        attrappe.anzahl(),
        0,
        "ohne Erlaubnis kein kostenpflichtiger Auftrag"
    );
    assert_eq!(a.quelle, "baustein");
    // Eingeschaltet: Die KI wird gefragt, die Kosten stehen im Protokoll.
    kimod::einstellung_setzen(&h, EINSTELLUNG_BEI_KOSTEN, "ja").unwrap();
    assert!(ki_erlaubt(&h).unwrap());
    let a = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, true)).unwrap();
    assert_eq!(attrappe.anzahl(), 1);
    assert_eq!(a.quelle, "ki");
    assert_eq!(a.funde[0].titel, "Rückgabe endet bald");
    // Anbieter mit Preis: Die Antwortlänge des Prompts begrenzt die Kosten.
    let p = crate::ki::prompts::laden("analyse");
    assert_eq!(
        attrappe.vorgaben.borrow()[0],
        (p.temperatur, p.antwort_token)
    );
    assert!(p.antwort_token.is_some());
    assert!(a.zeile.contains("KI-Anbieter"), "{}", a.zeile);
    let kosten: i64 = h
        .conn
        .query_row(
            "SELECT kosten_millicent FROM ki_auftrag WHERE aktion = ?1 ORDER BY id DESC LIMIT 1",
            [KI_AKTION],
            |r| r.get(0),
        )
        .unwrap();
    assert!(kosten > 0);
    // Falsche Werte der Einstellung werden abgelehnt.
    assert!(kimod::einstellung_setzen(&h, EINSTELLUNG_BEI_KOSTEN, "vielleicht").is_err());
    assert!(kimod::einstellung_setzen(&h, EINSTELLUNG_AKTIV, "ja").is_err());
}

#[test]
fn unsichere_und_unbrauchbare_antworten_lassen_feste_texte() {
    for (antwort, hinweis) in [
        (r#"{"unsicher": true}"#, ordnen::HINWEIS_UNSICHER),
        (r#"{"hallo": "Welt"}"#, ordnen::HINWEIS_UNBRAUCHBAR),
        (
            "Leider kein JSON.",
            "Feste Texte – Die Antwort der KI war nicht verwertbar",
        ),
    ] {
        let (_o, h) = haushalt();
        ki_lokal(&h);
        let attrappe = Attrappe::neu(&[Ok(antwort)]);
        let a = mit_anbieter(attrappe.clone(), || lauf(&Direkt(&h), &Still, HEUTE, false)).unwrap();
        assert_eq!(attrappe.anzahl(), 1);
        assert_eq!(a.quelle, "baustein", "{antwort}");
        assert!(a.hinweis.starts_with(hinweis), "{antwort}: {}", a.hinweis);
        assert!(!a.funde[0].von_ki);
        assert_eq!(a.themen.len(), 2);
        let status: String = h
            .conn
            .query_row(
                "SELECT status FROM ki_auftrag ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "fehler", "{antwort}");
    }
}

struct Abbruch(Cell<bool>);

impl Fortschritt for Abbruch {
    fn melden(&self, stand: &Stand) {
        // „Abbrechen“, sobald die KI an der Reihe wäre.
        if stand.erledigt == 1 {
            self.0.set(true);
        }
    }
    fn abgebrochen(&self) -> bool {
        self.0.get()
    }
}

#[test]
fn abbrechen_laesst_die_funde_mit_festen_texten_stehen() {
    let (_o, h) = haushalt();
    ki_lokal(&h);
    let attrappe = Attrappe::neu(&[Ok(r#"{"reihenfolge": ["f1"]}"#)]);
    let a = mit_anbieter(attrappe.clone(), || {
        lauf(&Direkt(&h), &Abbruch(Cell::new(false)), HEUTE, false)
    })
    .unwrap();
    assert_eq!(attrappe.anzahl(), 0);
    assert_eq!(a.funde.len(), 1);
    assert_eq!(a.quelle, "baustein");
    assert!(a.hinweis.contains("Abgebrochen"), "{}", a.hinweis);
    // Der Lauf gilt als erledigt: Er startet heute nicht noch einmal von selbst.
    assert!(!a.lauf_faellig);
}

#[test]
fn feste_themen_ohne_passenden_fund_sind_die_beiden_allgemeinen() {
    let (_o, h) = haushalt();
    let funde = suchen::alle(&h, HEUTE).unwrap();
    let themen = ordnen::feste_themen(&funde);
    assert_eq!(
        themen.iter().map(|t| t.frage.as_str()).collect::<Vec<_>>(),
        vec![
            "Wofür geben wir am meisten aus?",
            "Wie haben sich Einnahmen und Ausgaben entwickelt?"
        ]
    );
}

#[test]
fn eingabe_an_die_ki_ist_eine_zeile_je_fund() {
    let funde = vec![
        probe("trend:a", Art::Trend, 50),
        probe("frist:a", Art::Frist, 60),
    ];
    let text = ordnen::eingabe(HEUTE, &funde, "KENNZAHLEN: ausgaben");
    assert!(text.starts_with("HEUTE: 30.11.2026\nFUNDE:\nf1 | Trend | Worum trend:a | mehr: 120,00 €\nf2 | Frist | Worum frist:a | mehr: 120,00 €\n\nVORRAT:\nKENNZAHLEN: ausgaben"), "{text}");
    assert_eq!(
        ordnen::gesendete_zeilen(&text, 2),
        vec![
            "Trend | Worum trend:a | mehr: 120,00 €",
            "Frist | Worum frist:a | mehr: 120,00 €"
        ]
    );
}
