//! Schritt 10 · V: Kalender-Datei (ICS) – mit dem Beispielhaushalt und einem kleinen erfundenen.

mod gemeinsam;

use gemeinsam::{giro, haushalt};
use kern::kalender_export::{self, Art, Wunsch};
use kern::plan::{self, NeuerPlanposten, Rhythmus, Richtung};
use kern::{Cent, beispiel};
use std::collections::HashSet;
use time::macros::{date, datetime};

fn beispielhaushalt() -> (tempfile::TempDir, kern::Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    (ordner, h)
}

fn kennungen(text: &str) -> Vec<String> {
    text.replace("\r\n ", "")
        .split("\r\n")
        .filter_map(|z| z.strip_prefix("UID:"))
        .map(String::from)
        .collect()
}

#[test]
fn beispielhaushalt_alle_arten_im_naechsten_jahr() {
    let (_o, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let a = kalender_export::ansicht(&h, heute).unwrap();
    assert_eq!(a.wunsch.von, "30.11.2026");
    assert_eq!(a.wunsch.bis, "30.11.2027");
    assert_eq!(a.wunsch.erinnerung, "7");
    assert!(!a.wunsch.ohne_betraege);
    assert_eq!(a.vorschau.arten.len(), 5);
    assert!(!a.vorschau.leer);
    assert!(a.hinweis_betraege.contains("geteilt"));
    let titel: Vec<&str> = a.vorschau.zeilen.iter().map(|z| z.titel.as_str()).collect();
    // Heute läuft eine Kündigungsfrist ab: Der Stichtag zählt mit.
    assert_eq!(a.vorschau.zeilen[0].tag, "30.11.2026");
    assert!(titel[0].starts_with("Kündigung spätestens heute: "));
    assert!(
        titel
            .iter()
            .any(|t| t.starts_with("Zahlung fällig: ") && t.ends_with('€'))
    );
    assert!(titel.contains(&"Steuererklärung 2026 abgeben"));
    assert!(titel.iter().any(|t| t.starts_with("Steuer fällig: ")));
    assert!(
        titel
            .iter()
            .any(|t| t.starts_with("Rückgabe möglich bis heute: "))
    );
    // Der zurückgegebene Stabmixer hat keine Fristen mehr.
    assert!(!titel.iter().any(|t| t.contains("Stabmixer")));
    // Nach Tag sortiert.
    let tage: Vec<time::Date> = a
        .vorschau
        .zeilen
        .iter()
        .map(|z| kern::datum::lesen(&z.tag).unwrap())
        .collect();
    assert!(tage.windows(2).all(|w| w[0] <= w[1]));

    let jetzt = datetime!(2026-11-30 08:50:00 UTC);
    let datei = kalender_export::exportieren(&h, heute, &a.wunsch, jetzt).unwrap();
    assert_eq!(datei.dateiname, "Haushaltsbuch-Termine-2026-11-30.ics");
    assert_eq!(datei.anzahl, format!("{} Termine", a.vorschau.zeilen.len()));
    let ids = kennungen(&datei.inhalt);
    assert_eq!(ids.len(), a.vorschau.zeilen.len());
    // Jede Kennung einmal, ohne Namen: nur Art, Nummer und (bei Zahlungen) der Monat.
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    for id in &ids {
        let kern = id.strip_suffix("@haushaltsbuch.invalid").expect("Endung");
        assert!(
            kern.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{id}"
        );
        for name in ["tom", "lena", "kfz", "mobilfunk", "wasserkocher"] {
            assert!(!kern.contains(name), "{id}");
        }
    }
    // Ein zweiter Export später hat dieselben Kennungen – der Kalender ersetzt.
    let spaeter =
        kalender_export::exportieren(&h, heute, &a.wunsch, datetime!(2026-12-05 18:00:00 UTC))
            .unwrap();
    assert_eq!(kennungen(&spaeter.inhalt), ids);
    assert!(spaeter.inhalt.contains("DTSTAMP:20261205T180000Z"));

    // Ohne Beträge: kein Eurozeichen, keine IBAN.
    let ohne = Wunsch {
        ohne_betraege: true,
        erinnerung: String::new(),
        ..a.wunsch.clone()
    };
    let text = kalender_export::exportieren(&h, heute, &ohne, jetzt)
        .unwrap()
        .inhalt;
    assert!(!text.contains('€'));
    assert!(!text.contains("VALARM"));
    assert!(text.contains("SUMMARY:Zahlung fällig: "));
    for inhalt in [&text, &datei.inhalt] {
        assert!(
            !inhalt.replace("\r\n ", "").contains("DE00"),
            "keine IBAN in der Datei"
        );
        for zeile in inhalt.split("\r\n") {
            assert!(zeile.len() <= 75);
        }
    }
    let vorschau = kalender_export::vorschau(&h, &ohne).unwrap();
    assert!(vorschau.zeilen.iter().all(|z| !z.titel.contains('€')));
}

#[test]
fn auswahl_der_arten_und_leerer_zeitraum() {
    let (_o, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let mut w = kalender_export::ansicht(&h, heute).unwrap().wunsch;
    w.arten = vec!["steuer".into()];
    let v = kalender_export::vorschau(&h, &w).unwrap();
    assert!(v.zeilen.iter().all(|z| z.art == "steuer"));
    assert!(!v.zeilen.is_empty());
    // Die Zahl je Art steht auch für nicht gewählte Arten da.
    assert!(
        v.arten
            .iter()
            .any(|a| a.kennung == "besitz" && a.anzahl != "keine Termine")
    );
    let text = kalender_export::exportieren(&h, heute, &w, datetime!(2026-11-30 08:50:00 UTC))
        .unwrap()
        .inhalt;
    assert!(
        kennungen(&text)
            .iter()
            .all(|k| k.starts_with("steuererklaerung-") || k.starts_with("betriebssteuer-"))
    );

    // Zeitraum ohne Termine: keine Datei, ein verständlicher Satz.
    w.von = "01.01.2036".into();
    w.bis = "02.01.2036".into();
    let v = kalender_export::vorschau(&h, &w).unwrap();
    assert!(v.leer);
    assert_eq!(
        v.zusammenfassung,
        "keine Termine vom 01.01.2036 bis 02.01.2036"
    );
    let f = kalender_export::exportieren(&h, heute, &w, datetime!(2026-11-30 08:50:00 UTC))
        .unwrap_err();
    assert!(f.to_string().contains("keine Termine"));
}

#[test]
fn grosse_zahlungen_stichtage_und_monatsende() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    let mut jahr = NeuerPlanposten::monatlich(
        "Gebäudeversicherung",
        k,
        Richtung::Ausgabe,
        Cent::new(36_000),
        31,
        date!(2026 - 08 - 01),
    );
    jahr.rhythmus = Rhythmus::Halbjaehrlich;
    let posten = plan::posten_anlegen(&t.h, &jahr).unwrap();
    // Monatliche Posten und Einnahmen sind keine „großen Zahlungen“.
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten::monatlich(
            "Miete",
            k,
            Richtung::Ausgabe,
            Cent::new(90_000),
            1,
            date!(2026 - 01 - 01),
        ),
    )
    .unwrap();
    let mut einnahme = NeuerPlanposten::monatlich(
        "Bonus",
        k,
        Richtung::Einnahme,
        Cent::new(50_000),
        15,
        date!(2026 - 01 - 01),
    );
    einnahme.rhythmus = Rhythmus::Jaehrlich;
    plan::posten_anlegen(&t.h, &einnahme).unwrap();

    let alle = kalender_export::termine(
        &t.h,
        date!(2026 - 11 - 30),
        date!(2028 - 02 - 29),
        &[Art::Zahlung],
    )
    .unwrap();
    let tage: Vec<time::Date> = alle.iter().map(|t| t.tag).collect();
    // Halbjährlich am Monatsletzten: 28.02.2027, 31.08.2027, 29.02.2028 (Schaltjahr, Stichtag zählt).
    assert_eq!(
        tage,
        vec![
            date!(2027 - 02 - 28),
            date!(2027 - 08 - 31),
            date!(2028 - 02 - 29)
        ]
    );
    assert_eq!(alle[0].kennung, format!("zahlung-p{posten}-2027-02"));
    assert_eq!(
        alle[0].zeile(false),
        "Zahlung fällig: Gebäudeversicherung – 360,00 €"
    );
    assert_eq!(alle[0].zeile(true), "Zahlung fällig: Gebäudeversicherung");
    assert!(alle[0].beschreibung.contains("alle 6 Monate"));
    // Ein Tag vor dem Termin endet der Zeitraum: nichts. Genau der Tag: einer.
    assert!(
        kalender_export::termine(
            &t.h,
            date!(2026 - 11 - 30),
            date!(2027 - 02 - 27),
            &[Art::Zahlung]
        )
        .unwrap()
        .is_empty()
    );
    assert_eq!(
        kalender_export::termine(
            &t.h,
            date!(2027 - 02 - 28),
            date!(2027 - 02 - 28),
            &[Art::Zahlung]
        )
        .unwrap()
        .len(),
        1
    );
    // Steuererklärung: Ende Juli 2027 ist ein Samstag → der Montag danach.
    let steuer = kalender_export::termine(
        &t.h,
        date!(2027 - 07 - 01),
        date!(2027 - 08 - 31),
        &[Art::Steuer],
    )
    .unwrap();
    assert_eq!(steuer.len(), 1);
    assert_eq!(steuer[0].tag, date!(2027 - 08 - 02));
    assert_eq!(steuer[0].kennung, "steuererklaerung-2026");
}
