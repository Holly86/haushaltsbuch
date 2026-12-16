//! Schritt 10 · V: Vergleich mit Durchschnittshaushalten – nur erfundene, runde Werte.

mod gemeinsam;

use gemeinsam::{buchen, giro, haushalt};
use kern::kategorien;
use kern::vergleich::{self, VergleichAnsicht, VergleichZeile};
use kern::{Cent, Haushalt};
use time::macros::date;

fn mit_kategorie(
    h: &Haushalt,
    konto: i64,
    tag: time::Date,
    cent: i64,
    wer: &str,
    kennung: &str,
) -> i64 {
    let id = buchen(h, konto, tag, cent, wer, None);
    let kategorie = kategorien::id_von(h, kennung).unwrap();
    kategorien::kategorie_setzen(h, id, Some(kategorie), false).unwrap();
    id
}

fn zeile<'a>(a: &'a VergleichAnsicht, kennung: &str) -> &'a VergleichZeile {
    a.zeilen
        .iter()
        .find(|z| z.kennung == kennung)
        .unwrap_or_else(|| panic!("Zeile {kennung} fehlt"))
}

fn eigen(z: &VergleichZeile) -> &str {
    &z.eigen.as_ref().expect("eigener Wert").betrag.text
}

/// Drei abgeschlossene Monate (August bis Oktober 2026), heute ist der 30.11.2026.
fn drei_monate(h: &Haushalt) -> i64 {
    let k = giro(h, "Girokonto", 500_000);
    for (tag, cent) in [
        (date!(2026 - 08 - 01), -30_000), // erster Tag des Zeitraums zählt
        (date!(2026 - 09 - 15), -30_000),
        (date!(2026 - 10 - 31), -30_000), // letzter Tag des Zeitraums zählt
        (date!(2026 - 11 - 01), -99_900), // laufender Monat zählt nicht
    ] {
        mit_kategorie(
            h,
            k,
            tag,
            cent,
            "Supermarkt Beispiel",
            "lebensmittel.supermarkt",
        );
    }
    for monat in [8u8, 9, 10] {
        let tag =
            time::Date::from_calendar_date(2026, time::Month::try_from(monat).unwrap(), 5).unwrap();
        mit_kategorie(
            h,
            k,
            tag,
            -10_000,
            "Versicherung Beispiel",
            "versicherungen.kfz",
        );
        mit_kategorie(h, k, tag, -6_000, "Geldautomat", "bargeld");
        mit_kategorie(
            h,
            k,
            tag,
            -4_000,
            "Tankstelle Beispiel",
            "mobilitaet.tanken",
        );
        buchen(h, k, tag, 250_000, "Arbeitgeber Beispiel", Some("Gehalt"));
    }
    k
}

#[test]
fn ohne_haushaltsgroesse_fragt_die_ansicht_nach() {
    let t = haushalt();
    drei_monate(&t.h);
    let a = vergleich::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
    assert_eq!(a.groesse, "0");
    assert_eq!(
        a.frage.as_deref(),
        Some("Wie viele Personen leben im Haushalt?")
    );
    assert!(a.zeilen.is_empty());
    assert!(a.gesamt.is_none());
    assert!(a.personen_hinweis.contains("auch Kinder"));
    // Nur 1 bis 5 gelten.
    assert!(vergleich::haushaltsgroesse_setzen(&t.h, "6").is_err());
    assert!(vergleich::haushaltsgroesse_setzen(&t.h, "zwei").is_err());
    let m = vergleich::haushaltsgroesse_setzen(&t.h, "2").unwrap();
    assert_eq!(m, "Verglichen wird jetzt mit Haushalten mit 2 Personen.");
    assert_eq!(vergleich::haushaltsgroesse(&t.h).unwrap(), Some(2));
}

#[test]
fn durchschnitt_aus_drei_monaten_netto_ohne_nicht_konsum() {
    let t = haushalt();
    let k = drei_monate(&t.h);
    vergleich::haushaltsgroesse_setzen(&t.h, "2").unwrap();
    // Eine Gutschrift im Supermarkt senkt die Lebensmittel (netto).
    mit_kategorie(
        &t.h,
        k,
        date!(2026 - 09 - 20),
        3_000,
        "Supermarkt Beispiel",
        "lebensmittel.supermarkt",
    );
    let a = vergleich::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
    assert_eq!(a.frage, None);
    assert_eq!(a.leer, None);
    assert_eq!(
        a.zeitraum,
        "Durchschnitt aus 3 Monaten (August 2026 bis Oktober 2026)"
    );
    assert_eq!(
        a.vergleichsgruppe,
        "Haushalte mit 2 Personen · Statistik 2025"
    );
    assert_eq!(a.zeilen.len(), 12);

    // Lebensmittel: (300 + 300 + 300 − 30) / 3 = 290,00 € gegen 522 €.
    let n = zeile(&a, "nahrung");
    assert_eq!(eigen(n), "290,00 €");
    assert_eq!(n.durchschnitt.betrag.text, "522,00 €");
    assert_eq!(n.unterschied.as_ref().unwrap().betrag.text, "−232,00 €");
    assert_eq!(n.prozent.as_deref(), Some("−44 %"));
    assert_eq!(n.richtung, "weniger");
    assert_eq!(n.eigen_hoehe, 29_000);
    assert_eq!(n.durchschnitt_hoehe, 52_200);
    // Rechenweg: Summe der Kategorie, dann geteilt durch die Monate.
    let weg = &n.eigen.as_ref().unwrap().rechenweg;
    assert_eq!(weg[0].betrag.text, "870,00 €");
    assert!(
        weg[0]
            .text
            .starts_with("Lebensmittel › Supermarkt: Ausgaben in 3 Monaten")
    );
    assert!(
        weg.last()
            .unwrap()
            .text
            .starts_with("Geteilt durch 3 Monate")
    );
    assert_eq!(
        n.eigen.as_ref().unwrap().schluessel,
        "vergleich:eigen:nahrung"
    );
    assert_eq!(
        n.durchschnitt.schluessel,
        "vergleich:durchschnitt:nahrung:2"
    );
    assert!(
        n.durchschnitt.rechenweg[0]
            .text
            .contains("Haushalte mit 2 Personen")
    );

    // Verkehr: 40 € je Monat gegen 508 €.
    assert_eq!(eigen(zeile(&a, "verkehr")), "40,00 €");
    // Ein Bereich mit Standard-Kategorien, aber ohne Ausgaben: 0,00 €, nicht leer.
    let g = zeile(&a, "gesundheit");
    assert_eq!(eigen(g), "0,00 €");
    assert_eq!(g.leer, None);

    // Gesamt: Lebensmittel 290 + Verkehr 40 + Bargeld 60 = 390 €. Versicherung zählt nicht,
    // das Gehalt nicht, der laufende November nicht.
    let gesamt = a.gesamt.as_ref().unwrap();
    assert_eq!(eigen(gesamt), "390,00 €");
    assert_eq!(gesamt.durchschnitt.betrag.text, "3.771,00 €");
    assert!(
        gesamt
            .eigen
            .as_ref()
            .unwrap()
            .rechenweg
            .iter()
            .any(|z| z.text.starts_with("Bargeld (nur in der Gesamtsumme)")
                && z.betrag.text == "180,00 €")
    );
    assert!(a.nicht_verglichen.contains("Versicherungen"));
    assert!(a.nicht_verglichen.contains("Kredite und Raten"));
    // Weniger als zwölf Monate: sichtbar „vorläufig“.
    assert!(
        a.hinweise
            .iter()
            .any(|h| h.ton == "achtung" && h.text.starts_with("Vorläufig"))
    );
    assert_eq!(a.skala_max, 132_100); // Wohnen, 2 Personen
    // Kein Ratschlag, Hinweis auf unterstellte Miete und das Jahr der Statistik.
    assert!(a.erklaerung.iter().any(|e| e.contains("keine Empfehlung")));
    assert!(
        a.erklaerung
            .iter()
            .any(|e| e.contains("unterstellte Miete"))
    );
    assert!(a.erklaerung.iter().any(|e| e.contains("2025")));
    assert!(
        a.lizenz
            .contains("Datenlizenz Deutschland – Namensnennung – Version 2.0")
    );
}

#[test]
fn groesse_bestimmt_die_spalte_fuenf_und_mehr() {
    let t = haushalt();
    drei_monate(&t.h);
    for (wert, nahrung, gruppe) in [
        ("1", "274,00 €", "einer Person"),
        ("4", "748,00 €", "4 Personen"),
        ("5", "884,00 €", "5 und mehr Personen"),
    ] {
        vergleich::haushaltsgroesse_setzen(&t.h, wert).unwrap();
        let a = vergleich::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
        assert_eq!(zeile(&a, "nahrung").durchschnitt.betrag.text, nahrung);
        assert!(a.vergleichsgruppe.contains(gruppe));
    }
}

#[test]
fn unter_drei_monaten_kein_vergleich_und_monatswechsel() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 100_000);
    vergleich::haushaltsgroesse_setzen(&t.h, "3").unwrap();
    // Noch gar keine Buchung.
    let a = vergleich::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
    assert!(
        a.leer
            .as_deref()
            .unwrap()
            .starts_with("Noch kein Vergleich")
    );
    mit_kategorie(
        &t.h,
        k,
        date!(2026 - 09 - 10),
        -20_000,
        "Supermarkt Beispiel",
        "lebensmittel",
    );
    mit_kategorie(
        &t.h,
        k,
        date!(2026 - 11 - 10),
        -20_000,
        "Supermarkt Beispiel",
        "lebensmittel",
    );
    // Am 30.11. sind erst September und Oktober abgeschlossen – der November noch nicht.
    let a = vergleich::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
    assert!(
        a.leer
            .as_deref()
            .unwrap()
            .contains("nur für 2 abgeschlossene Monate")
    );
    assert!(a.zeilen.is_empty());
    assert_eq!(
        vergleich::monate(&t.h, date!(2026 - 11 - 30))
            .unwrap()
            .len(),
        2
    );
    // Am 01.12. zählt der November mit: drei Monate, 400 € / 3 = 133,33 €.
    let a = vergleich::ansicht(&t.h, date!(2026 - 12 - 01)).unwrap();
    assert_eq!(a.leer, None);
    assert_eq!(
        a.zeitraum,
        "Durchschnitt aus 3 Monaten (September 2026 bis November 2026)"
    );
    assert_eq!(eigen(zeile(&a, "nahrung")), "133,33 €");
    // Nie mehr als zwölf Monate, auch über den Jahreswechsel: Januar bis Dezember 2027.
    let m = vergleich::monate(&t.h, date!(2028 - 01 - 15)).unwrap();
    assert_eq!(m.len(), 12);
    assert_eq!(m.first().unwrap().titel(), "Januar 2027");
    assert_eq!(m.last().unwrap().titel(), "Dezember 2027");
    // 400 € in zwölf Monaten: nur die beiden Buchungen von 2026 liegen außerhalb → 0,00 €.
    let a = vergleich::ansicht(&t.h, date!(2028 - 01 - 15)).unwrap();
    assert_eq!(eigen(zeile(&a, "nahrung")), "0,00 €");
    assert!(!a.hinweise.iter().any(|h| h.text.starts_with("Vorläufig")));
}

#[test]
fn zuordnung_aendern_eigene_kategorien_und_leere_bereiche() {
    let t = haushalt();
    let k = drei_monate(&t.h);
    vergleich::haushaltsgroesse_setzen(&t.h, "2").unwrap();
    let heute = date!(2026 - 11 - 30);
    // Eigene Hauptkategorie ohne Zuordnung: fehlt im Vergleich, mit sichtbarem Hinweis.
    let eigene = kategorien::anlegen(&t.h, None, "Hobbykeller", Some("ausgabe")).unwrap();
    let u = buchen(
        &t.h,
        k,
        date!(2026 - 10 - 10),
        -9_000,
        "Baumarkt Beispiel",
        None,
    );
    kategorien::kategorie_setzen(&t.h, u, Some(eigene), false).unwrap();
    // Und eine Ausgabe ganz ohne Kategorie.
    buchen(
        &t.h,
        k,
        date!(2026 - 10 - 11),
        -3_000,
        "Unbekannt Beispiel",
        None,
    );
    let a = vergleich::ansicht(&t.h, heute).unwrap();
    assert_eq!(eigen(a.gesamt.as_ref().unwrap()), "400,00 €");
    assert!(a.hinweise.iter().any(|h| h.ton == "achtung"
        && h.text.contains("„Hobbykeller“")
        && h.text.contains("30,00 € je Monat")));
    assert!(
        a.hinweise
            .iter()
            .any(|h| h.text.starts_with("Ausgaben ohne Kategorie")
                && h.text.contains("10,00 € je Monat"))
    );

    // Zuordnen: jetzt zählt sie bei Freizeit und in der Gesamtsumme.
    let m = vergleich::zuordnung_setzen(&t.h, eigene, "freizeit").unwrap();
    assert_eq!(
        m,
        "„Hobbykeller“ zählt im Vergleich jetzt als: Freizeit, Sport und Kultur."
    );
    let a = vergleich::ansicht(&t.h, heute).unwrap();
    assert_eq!(eigen(zeile(&a, "freizeit")), "30,00 €");
    assert_eq!(eigen(a.gesamt.as_ref().unwrap()), "430,00 €");
    assert!(!a.hinweise.iter().any(|h| h.text.contains("Hobbykeller")));
    assert!(zeile(&a, "freizeit").kategorien.contains("Hobbykeller"));

    // Eine eigene Unterkategorie gilt wie ihre Hauptkategorie – auch nach deren Änderung.
    let unter = kategorien::anlegen(&t.h, Some(eigene), "Werkzeug", None).unwrap();
    let z = vergleich::Zuordnungen::lesen(&t.h).unwrap();
    assert_eq!(z.gilt(unter).map(|z| z.kennung()), Some("freizeit"));
    assert_eq!(
        z.standard_text(unter),
        "Standard: Freizeit, Sport und Kultur"
    );
    vergleich::zuordnung_setzen(&t.h, eigene, "nicht").unwrap();
    let z = vergleich::Zuordnungen::lesen(&t.h).unwrap();
    assert_eq!(z.gilt(unter).map(|z| z.kennung()), Some("nicht"));
    // Eigene Wahl der Unterkategorie geht vor.
    vergleich::zuordnung_setzen(&t.h, unter, "innenausstattung").unwrap();
    let z = vergleich::Zuordnungen::lesen(&t.h).unwrap();
    assert_eq!(z.gilt(unter).map(|z| z.kennung()), Some("innenausstattung"));
    // Zurück zum Standard.
    vergleich::zuordnung_setzen(&t.h, eigene, "").unwrap();
    let z = vergleich::Zuordnungen::lesen(&t.h).unwrap();
    assert_eq!(z.gilt(eigene), None);
    assert!(vergleich::zuordnung_setzen(&t.h, eigene, "quatsch").is_err());

    // Versicherung doch vergleichen: zählt dann bei den Gebühren (100 € je Monat).
    let kfz = kategorien::id_von(&t.h, "versicherungen.kfz").unwrap();
    vergleich::zuordnung_setzen(&t.h, kfz, "finanz").unwrap();
    let a = vergleich::ansicht(&t.h, heute).unwrap();
    assert_eq!(eigen(zeile(&a, "finanz")), "100,00 €");

    // Bereich, dem keine Kategorie mehr zugeordnet ist: leer statt 0.
    let kita = kategorien::id_von(&t.h, "kinder.kita_schule").unwrap();
    vergleich::zuordnung_setzen(&t.h, kita, "nicht").unwrap();
    let a = vergleich::ansicht(&t.h, heute).unwrap();
    let b = zeile(&a, "bildung");
    assert!(b.eigen.is_none());
    assert_eq!(b.leer.as_deref(), Some("keine Kategorie zugeordnet"));
    assert_eq!(b.richtung, "leer");
    assert_eq!(b.durchschnitt.betrag.text, "13,00 €");
    assert!(b.unterschied.is_none());
}

#[test]
fn umbuchungen_und_einnahmen_zaehlen_nie() {
    let t = haushalt();
    let k = drei_monate(&t.h);
    vergleich::haushaltsgroesse_setzen(&t.h, "2").unwrap();
    let vorher = vergleich::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
    let u = buchen(&t.h, k, date!(2026 - 10 - 12), -50_000, "Tagesgeld", None);
    kategorien::kategorie_setzen(
        &t.h,
        u,
        Some(kategorien::id_von(&t.h, "umbuchung").unwrap()),
        false,
    )
    .unwrap();
    mit_kategorie(
        &t.h,
        k,
        date!(2026 - 10 - 13),
        20_000,
        "Finanzamt Beispiel",
        "erstattung.steuer",
    );
    let nachher = vergleich::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
    assert_eq!(vorher.gesamt, nachher.gesamt);
    assert_eq!(vorher.zeilen, nachher.zeilen);
    assert_eq!(nachher.hinweise, vorher.hinweise);
    let _ = Cent::NULL;
}

/// Jede mitgelieferte Ausgaben-Kategorie hat eine Standard-Zuordnung – im neuen Haushalt bleibt
/// nichts „noch nicht zugeordnet“.
#[test]
fn alle_mitgelieferten_kategorien_sind_zugeordnet() {
    let t = haushalt();
    let z = vergleich::Zuordnungen::lesen(&t.h).unwrap();
    for k in kategorien::alle(&t.h).unwrap() {
        assert!(z.gilt(k.id).is_some(), "{} hat keine Zuordnung", k.pfad);
        if k.richtung != "ausgabe" {
            assert_eq!(
                z.gilt(k.id).map(|z| z.kennung()),
                Some("nicht"),
                "{}",
                k.pfad
            );
        }
    }
}
