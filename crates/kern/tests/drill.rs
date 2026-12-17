//! Schritt 10 · B2a: Drill-down der Auswertungen. Nur erfundene Daten.
//!
//! Randfälle gezielt: Die Zeilen jeder Ebene ergeben ihre Summe (auch mit „Übrige“), eine
//! verbundene Gutschrift senkt die Ausgaben (netto), der gewählte Abschnitt schließt den ersten
//! und letzten Tag der Monate ein (Monatswechsel), gleiche Zahl = gleicher Name wie in den
//! Auswertungen, Vorjahr nur mit Daten.

use kern::auswertung::drill::{DrillAnfrage, DrillErgebnis, GEGENPARTEIEN_HOECHSTENS, drill};
use kern::auswertung::{self, Abfrage, Gruppe, Kennzahl};
use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::datum::Tag;
use kern::kategorien::erstattungen;
use kern::{Cent, Haushalt};
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

fn buchen(
    h: &Haushalt,
    konto: i64,
    tag: Tag,
    cent: i64,
    wer: &str,
    kategorie: Option<&str>,
) -> i64 {
    let id = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: tag,
            betrag: Cent::new(cent),
            gegenpartei: wer,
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

struct Probe {
    _ordner: tempfile::TempDir,
    h: Haushalt,
    konto: i64,
}

/// Ein Konto seit 31.12.2024; Ausgaben 2025 und 2026 in drei Bereichen.
fn haushalt() -> Probe {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    let konto = buchungen::konto_anlegen(
        &h,
        &NeuesKonto {
            name: "Girokonto",
            bank: "Testbank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::VonHand,
            haushaltskonto: true,
            anfangsdatum: date!(2024 - 12 - 31),
            anfangssaldo: Cent::new(5_000_000),
        },
    )
    .unwrap();
    let sm = Some("Lebensmittel › Supermarkt");
    let tk = Some("Mobilität › Tanken");
    // 2026: Monatswechsel Februar/März und März/April gezielt.
    buchen(&h, konto, date!(2026 - 01 - 15), -10_000, "Markt Eins", sm);
    buchen(&h, konto, date!(2026 - 02 - 28), -2_000, "Markt Eins", sm);
    buchen(&h, konto, date!(2026 - 03 - 01), -3_000, "Markt Zwei", sm);
    buchen(&h, konto, date!(2026 - 03 - 31), -4_000, "Markt Eins", sm);
    buchen(&h, konto, date!(2026 - 04 - 01), -5_000, "Markt Eins", sm);
    buchen(
        &h,
        konto,
        date!(2026 - 03 - 10),
        -1_111,
        "Bäcker Beispiel",
        Some("Lebensmittel"),
    );
    buchen(
        &h,
        konto,
        date!(2026 - 03 - 12),
        -6_000,
        "Tankstelle Nord",
        tk,
    );
    buchen(
        &h,
        konto,
        date!(2026 - 03 - 20),
        -70_600,
        "Autohaus Beispiel",
        Some("Mobilität › Werkstatt"),
    );
    buchen(
        &h,
        konto,
        date!(2026 - 11 - 30),
        -7_000,
        "Tankstelle Nord",
        tk,
    );
    buchen(&h, konto, date!(2026 - 05 - 05), -999, "Unbekannt", None);
    // 2025 (Vorjahr): nur Supermarkt und Tanken im März.
    buchen(&h, konto, date!(2025 - 03 - 15), -5_000, "Markt Eins", sm);
    buchen(
        &h,
        konto,
        date!(2025 - 03 - 16),
        -4_000,
        "Tankstelle Nord",
        tk,
    );
    Probe {
        _ordner: ordner,
        h,
        konto,
    }
}

fn anfrage(zeitraum: &str, pfad: &[&str]) -> DrillAnfrage {
    DrillAnfrage {
        zeitraum: zeitraum.into(),
        pfad: pfad.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

fn zeile<'a>(e: &'a DrillErgebnis, text: &str) -> &'a kern::auswertung::drill::DrillZeile {
    e.zeilen.iter().find(|z| z.text == text).unwrap_or_else(|| {
        panic!(
            "Zeile {text} fehlt: {:?}",
            e.zeilen.iter().map(|z| &z.text).collect::<Vec<_>>()
        )
    })
}

fn summe_der_zeilen(e: &DrillErgebnis) -> i64 {
    e.zeilen.iter().map(|z| z.wert.betrag.cent).sum()
}

/// Geht jeden Weg bis zu den Buchungen und prüft: Zeilen = Summe, Summe = Zeile darüber.
fn alles_geht_auf(h: &Haushalt, a: &DrillAnfrage, erwartet: Option<i64>) -> usize {
    let e = drill(h, HEUTE, a).unwrap();
    if let Some(cent) = erwartet {
        assert_eq!(e.summe.betrag.cent, cent, "Summe von {:?}", a.pfad);
    }
    if e.ebene == "buchungen" {
        let liste: i64 = e.buchungen.iter().map(|b| b.betrag.cent).sum();
        assert_eq!(liste, e.summe.betrag.cent, "Buchungen von {:?}", a.pfad);
        return 1;
    }
    assert_eq!(
        summe_der_zeilen(&e),
        e.summe.betrag.cent,
        "Zeilen von {:?}",
        a.pfad
    );
    let mut knoten = 1;
    for z in e.zeilen.iter().filter(|z| !z.rest) {
        let mut tiefer = a.clone();
        tiefer.pfad.push(z.schluessel.clone());
        knoten += alles_geht_auf(h, &tiefer, Some(z.wert.betrag.cent));
    }
    knoten
}

#[test]
fn jede_ebene_geht_in_der_summe_auf() {
    let p = haushalt();
    let oben = drill(&p.h, HEUTE, &anfrage("2026", &[])).unwrap();
    assert_eq!(oben.ebene, "bereich");
    assert_eq!(oben.summe.betrag.cent, -109_710);
    assert_eq!(oben.krumen.len(), 1);
    assert_eq!(oben.krumen[0].text, "Alle Ausgaben");
    // Größte zuerst, „ohne Kategorie“ am Ende.
    let namen: Vec<&str> = oben.zeilen.iter().map(|z| z.text.as_str()).collect();
    assert_eq!(namen, ["Mobilität", "Lebensmittel", "ohne Kategorie"]);
    assert_eq!(oben.zeilen[0].breite, 1000);
    assert_eq!(oben.zeilen[0].anteil.as_deref(), Some("76 %"));
    let knoten = alles_geht_auf(&p.h, &anfrage("2026", &[]), None);
    assert!(knoten > 10, "nur {knoten} Knoten besucht");

    // Unterbereiche: „ohne Unterkategorie“ ist eine eigene Zeile und führt zu ihren Gegenparteien.
    let lm = &zeile(&oben, "Lebensmittel").schluessel;
    let unter = drill(&p.h, HEUTE, &anfrage("2026", &[lm])).unwrap();
    assert_eq!(unter.ebene, "unterbereich");
    assert_eq!(
        zeile(&unter, "ohne Unterkategorie").wert.betrag.cent,
        -1_111
    );
    assert_eq!(zeile(&unter, "Supermarkt").wert.betrag.cent, -24_000);
    let ohne = &zeile(&unter, "ohne Unterkategorie").schluessel;
    let gp = drill(&p.h, HEUTE, &anfrage("2026", &[lm, ohne])).unwrap();
    assert_eq!(gp.ebene, "gegenpartei");
    assert_eq!(gp.zeilen.len(), 1);
    assert_eq!(gp.zeilen[0].text, "Bäcker Beispiel");
    assert_eq!(
        gp.krumen
            .iter()
            .map(|k| k.text.as_str())
            .collect::<Vec<_>>(),
        ["Alle Ausgaben", "Lebensmittel", "ohne Unterkategorie"]
    );

    // Aktionen: Budget nur bei Bereich und Unterbereich, Regel nur bei Gegenparteien.
    assert!(oben.zeilen[0].aktionen.contains(&"budget".to_string()));
    assert!(!oben.zeilen[0].aktionen.contains(&"regel".to_string()));
    assert!(gp.zeilen[0].aktionen.contains(&"regel".to_string()));
    assert!(!gp.zeilen[0].aktionen.contains(&"budget".to_string()));
    assert_eq!(gp.zeilen[0].gegenpartei.as_deref(), Some("Bäcker Beispiel"));
    // „ohne Kategorie“ hat kein Budget.
    assert!(
        !zeile(&oben, "ohne Kategorie")
            .aktionen
            .contains(&"budget".to_string())
    );

    // „Buchungen zeigen“ auf einem Bereich: die Liste ohne weitere Ebenen.
    let liste = drill(&p.h, HEUTE, &anfrage("2026", &[lm, "buchungen"])).unwrap();
    assert_eq!(liste.ebene, "buchungen");
    assert_eq!(liste.buchungen.len(), 6);
    assert_eq!(liste.summe.betrag.cent, -25_111);
    // Unbekannte Wege sind ein Fehler, kein leeres Bild.
    assert!(drill(&p.h, HEUTE, &anfrage("2026", &["konto:1"])).is_err());
    assert!(drill(&p.h, HEUTE, &anfrage("2026", &["buchungen", lm])).is_err());
}

#[test]
fn abschnitt_der_monate_schliesst_ersten_und_letzten_tag_ein() {
    let p = haushalt();
    let mut a = anfrage("2026", &[]);
    a.von = "2026-03".into();
    a.bis = "2026-03".into();
    let e = drill(&p.h, HEUTE, &a).unwrap();
    assert!(e.abschnitt);
    assert_eq!(e.abschnitt_text, "März 2026");
    // 01.03. und 31.03. zählen, 28.02. und 01.04. nicht.
    let lm = zeile(&e, "Lebensmittel");
    assert_eq!(lm.wert.betrag.cent, -(3_000 + 4_000 + 1_111));
    assert_eq!(e.summe.betrag.cent, -(8_111 + 6_000 + 70_600));
    assert_eq!(summe_der_zeilen(&e), e.summe.betrag.cent);
    // Die Monate bleiben alle da; nur der März ist gewählt.
    assert_eq!(e.monate.len(), 11);
    assert_eq!(
        e.monate
            .iter()
            .filter(|m| m.gewaehlt)
            .map(|m| m.monat.as_str())
            .collect::<Vec<_>>(),
        ["2026-03"]
    );
    // Summe des Abschnitts = Säule des Monats (gleicher Name, gleicher Wert).
    let maerz = e.monate.iter().find(|m| m.monat == "2026-03").unwrap();
    assert_eq!(maerz.wert.betrag, e.summe.betrag);
    assert_eq!(maerz.wert.schluessel, e.summe.schluessel);
    assert_eq!(maerz.hoehe, 1000);

    // Mehrere Monate, verkehrt herum angegeben; über den Rand hinaus wird begrenzt.
    a.von = "2026-04".into();
    a.bis = "2026-02".into();
    let e = drill(&p.h, HEUTE, &a).unwrap();
    assert_eq!(e.abschnitt_text, "Februar bis April 2026");
    assert_eq!(e.anfrage.von, "2026-02");
    assert_eq!(e.summe.betrag.cent, -(2_000 + 84_711 + 5_000));
    a.von = "2025-06".into();
    a.bis = "2026-12".into();
    let e = drill(&p.h, HEUTE, &a).unwrap();
    assert!(!e.abschnitt, "der ganze Zeitraum ist kein Abschnitt");
    assert_eq!(e.anfrage.von, "");
    a.von = "2025-01".into();
    a.bis = "2025-02".into();
    assert!(drill(&p.h, HEUTE, &a).is_err());

    // Stichtag heute (30.11.) gehört dazu; der November läuft nicht mehr „noch“ (letzter Tag).
    let mut a = anfrage("2026", &[]);
    a.von = "2026-11".into();
    let e = drill(&p.h, HEUTE, &a).unwrap();
    assert_eq!(e.summe.betrag.cent, -7_000);
    assert!(e.monate.iter().all(|m| !m.laeuft));
    // Mitten im Monat läuft er noch.
    let e = drill(&p.h, date!(2026 - 11 - 16), &anfrage("2026", &[])).unwrap();
    assert!(e.monate.last().unwrap().laeuft);
}

#[test]
fn gleiche_zahl_gleicher_name_wie_in_den_auswertungen() {
    let p = haushalt();
    let mut ab = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Kategorie);
    ab.zeitraum = "2026".into();
    let erg = auswertung::rechnen(&p.h, HEUTE, &ab).unwrap();
    let oben = drill(&p.h, HEUTE, &anfrage("2026", &[])).unwrap();
    let summe = erg.summe.as_ref().unwrap();
    assert_eq!(oben.summe.schluessel, summe.schluessel);
    assert_eq!(oben.summe.betrag, summe.betrag);
    for (i, s) in erg.spalten.iter().enumerate() {
        let w = erg.reihen[0].werte[i].as_ref().unwrap();
        let z = oben
            .zeilen
            .iter()
            .find(|z| z.schluessel == s.schluessel)
            .unwrap();
        assert_eq!(z.wert.schluessel, w.kennzahl.schluessel, "{}", s.text);
        assert_eq!(z.wert.betrag, w.kennzahl.betrag, "{}", s.text);
        // Unterkategorien: gleicher Name auf der nächsten Ebene.
        if s.unter.is_empty() {
            continue;
        }
        let tiefer = drill(&p.h, HEUTE, &anfrage("2026", &[&s.schluessel])).unwrap();
        assert_eq!(tiefer.summe.schluessel, w.kennzahl.schluessel);
        for u in &s.unter {
            let z = tiefer
                .zeilen
                .iter()
                .find(|z| z.schluessel == u.schluessel)
                .unwrap();
            assert_eq!(z.wert.schluessel, u.wert.kennzahl.schluessel, "{}", u.text);
            assert_eq!(z.wert.betrag, u.wert.kennzahl.betrag, "{}", u.text);
        }
    }
    // Je Monat: wie „Ausgaben je Monat“.
    let mut je_monat = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Monat);
    je_monat.zeitraum = "2026".into();
    let erg = auswertung::rechnen(&p.h, HEUTE, &je_monat).unwrap();
    assert_eq!(erg.spalten.len(), oben.monate.len());
    for (i, m) in oben.monate.iter().enumerate() {
        let w = erg.reihen[0].werte[i].as_ref().unwrap();
        assert_eq!(m.wert.schluessel, w.kennzahl.schluessel);
        assert_eq!(m.wert.betrag, w.kennzahl.betrag);
    }
}

#[test]
fn erstattung_senkt_die_ausgaben_auf_jeder_ebene() {
    let p = haushalt();
    let kauf = buchen(
        &p.h,
        p.konto,
        date!(2026 - 06 - 10),
        -12_000,
        "Versand Beispiel",
        Some("Lebensmittel › Supermarkt"),
    );
    let gutschrift = buchen(
        &p.h,
        p.konto,
        date!(2026 - 06 - 20),
        2_000,
        "Versand Beispiel",
        None,
    );
    erstattungen::verbinden(
        &p.h,
        gutschrift,
        kauf,
        None,
        erstattungen::ErstattungHerkunft::VonHand,
    )
    .unwrap();
    let mut a = anfrage("2026", &[]);
    a.von = "2026-06".into();
    let e = drill(&p.h, HEUTE, &a).unwrap();
    assert_eq!(
        e.summe.betrag.cent, -10_000,
        "netto: 120,00 € Kauf, 20,00 € zurück"
    );
    assert_eq!(summe_der_zeilen(&e), -10_000);
    alles_geht_auf(&p.h, &a, Some(-10_000));
    // Bis zur Gegenpartei: Kauf und Gutschrift stehen beide in der Liste, zusammen netto.
    let lm = &zeile(&e, "Lebensmittel").schluessel;
    a.pfad = vec![lm.clone()];
    let unter = drill(&p.h, HEUTE, &a).unwrap();
    a.pfad.push(zeile(&unter, "Supermarkt").schluessel.clone());
    let gp = drill(&p.h, HEUTE, &a).unwrap();
    assert_eq!(zeile(&gp, "Versand Beispiel").wert.betrag.cent, -10_000);
    a.pfad
        .push(zeile(&gp, "Versand Beispiel").schluessel.clone());
    let liste = drill(&p.h, HEUTE, &a).unwrap();
    assert_eq!(liste.buchungen.len(), 2);
    assert!(
        liste
            .summe
            .rechenweg
            .iter()
            .any(|z| z.text.contains("erstattet"))
    );
    // Als Einnahme zählt die Gutschrift nicht.
    let mut ein = anfrage("2026", &[]);
    ein.kennzahl = "einnahmen".into();
    assert_eq!(drill(&p.h, HEUTE, &ein).unwrap().summe.betrag.cent, 0);
}

#[test]
fn viele_gegenparteien_uebrige_und_alle() {
    let p = haushalt();
    for i in 0..20 {
        buchen(
            &p.h,
            p.konto,
            date!(2026 - 07 - 10),
            -(1_000 + i * 10),
            &format!("Laden {i:02}"),
            Some("Freizeit"),
        );
    }
    let oben = drill(&p.h, HEUTE, &anfrage("2026", &[])).unwrap();
    let fz = zeile(&oben, "Freizeit");
    // Freizeit hat (hier) nur eigene Buchungen: Je nach Kategorienbaum folgen Unterbereiche oder gleich Gegenparteien.
    let mut pfad = vec![fz.schluessel.clone()];
    let mut e = drill(
        &p.h,
        HEUTE,
        &DrillAnfrage {
            zeitraum: "2026".into(),
            pfad: pfad.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    if e.ebene == "unterbereich" {
        assert_eq!(e.zeilen.len(), 1);
        pfad.push(e.zeilen[0].schluessel.clone());
        e = drill(
            &p.h,
            HEUTE,
            &DrillAnfrage {
                zeitraum: "2026".into(),
                pfad: pfad.clone(),
                ..Default::default()
            },
        )
        .unwrap();
    }
    assert_eq!(e.ebene, "gegenpartei");
    assert_eq!(e.zeilen.len(), GEGENPARTEIEN_HOECHSTENS + 1);
    let rest = e.zeilen.last().unwrap();
    assert!(rest.rest);
    assert_eq!(rest.text, "Übrige (8)");
    assert!(rest.aktionen.is_empty());
    assert_eq!(summe_der_zeilen(&e), fz.wert.betrag.cent);
    assert_eq!(e.zeilen[0].text, "Laden 19");
    // Aufgeklappt: alle einzeln, dieselbe Summe.
    let alle = drill(
        &p.h,
        HEUTE,
        &DrillAnfrage {
            zeitraum: "2026".into(),
            pfad,
            alle: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(alle.zeilen.len(), 20);
    assert_eq!(summe_der_zeilen(&alle), fz.wert.betrag.cent);
}

#[test]
fn vorjahr_mit_marke_und_ehrlich_ohne_daten() {
    let p = haushalt();
    let mut a = anfrage("2026", &[]);
    a.vergleich = "vorjahr".into();
    a.von = "2026-03".into();
    let e = drill(&p.h, HEUTE, &a).unwrap();
    let lm = zeile(&e, "Lebensmittel").vergleich.as_ref().unwrap();
    // März 2026: 81,11 € gegen 50,00 € im März 2025 → +62 %.
    assert_eq!(lm.text, "+62 %");
    assert_eq!(lm.wert.as_ref().unwrap().betrag.cent, -5_000);
    assert_eq!(lm.differenz.as_ref().unwrap().betrag.cent, -3_111);
    assert!(lm.marke.is_some());
    assert!(
        lm.differenz
            .as_ref()
            .unwrap()
            .schluessel
            .ends_with("|vorjahr=differenz")
    );
    let mob = zeile(&e, "Mobilität").vergleich.as_ref().unwrap();
    assert_eq!(mob.wert.as_ref().unwrap().betrag.cent, -4_000);
    // Der Monat im Diagramm trägt die Marke des Vorjahresmonats.
    let maerz = e.monate.iter().find(|m| m.monat == "2026-03").unwrap();
    assert_eq!(
        maerz
            .vergleich
            .as_ref()
            .unwrap()
            .wert
            .as_ref()
            .unwrap()
            .betrag
            .cent,
        -9_000
    );
    // Tiefer: Werkstatt gab es im Vorjahr nicht → „neu“, keine Marke.
    a.pfad = vec![zeile(&e, "Mobilität").schluessel.clone()];
    let unter = drill(&p.h, HEUTE, &a).unwrap();
    let w = zeile(&unter, "Werkstatt").vergleich.as_ref().unwrap();
    assert_eq!(w.text, "neu");
    assert_eq!(w.marke, None);
    assert_eq!(
        zeile(&unter, "Tanken").vergleich.as_ref().unwrap().text,
        "+50 %"
    );

    // 2025 hat kein Vorjahr (Konto beginnt am 31.12.2024): Satz statt erfundener Nullen.
    let mut alt = anfrage("2025", &[]);
    alt.vergleich = "vorjahr".into();
    let e = drill(&p.h, HEUTE, &alt).unwrap();
    assert!(e.zeilen.iter().all(|z| z.vergleich.is_none()));
    assert!(e.monate.iter().all(|m| m.vergleich.is_none()));
    assert!(e.vergleich_text.as_ref().unwrap().contains("keine Daten"));
    // Ein Vorjahr, das nur zum Teil Daten hat, wird nicht verglichen (halbes Jahr gegen ganzes):
    // Juni 2025 bis Mai 2026 gegen Juni 2024 bis Mai 2025 – die Daten beginnen erst 2025.
    let mut halb = anfrage("2025-06-01..2026-05-31", &[]);
    halb.vergleich = "vorjahr".into();
    let e = drill(&p.h, HEUTE, &halb).unwrap();
    assert!(e.zeilen.iter().all(|z| z.vergleich.is_none()));
    assert!(e.summe_vergleich.is_none());
    assert!(
        e.vergleich_text.as_ref().unwrap().contains("unvollständig"),
        "{:?}",
        e.vergleich_text
    );
    // Einzelne Monate mit vollständigem Vorjahr tragen ihre Marke (März 2026 gegen März 2025) …
    let mit: Vec<&str> = e
        .monate
        .iter()
        .filter(|m| m.vergleich.is_some())
        .map(|m| m.monat.as_str())
        .collect();
    assert_eq!(mit, ["2026-01", "2026-02", "2026-03", "2026-04", "2026-05"]);
    // … und ein Abschnitt aus solchen Monaten lässt sich vergleichen.
    halb.von = "2026-03".into();
    halb.bis = "2026-03".into();
    let e = drill(&p.h, HEUTE, &halb).unwrap();
    assert_eq!(
        zeile(&e, "Lebensmittel").vergleich.as_ref().unwrap().text,
        "+62 %"
    );

    // Durchschnitt nur auf der obersten Ebene.
    assert!(e.vergleiche.iter().any(|v| v.wert == "durchschnitt"));
    assert!(unter.vergleiche.iter().all(|v| v.wert != "durchschnitt"));
    let mut d = anfrage(
        "2026",
        &[&zeile(
            &drill(&p.h, HEUTE, &anfrage("2026", &[])).unwrap(),
            "Mobilität",
        )
        .schluessel],
    );
    d.vergleich = "durchschnitt".into();
    assert_eq!(drill(&p.h, HEUTE, &d).unwrap().anfrage.vergleich, "");
}

// ── „Erklären lassen“: Belege und Text ──────────────────────────────────────

mod erklaeren {
    use super::*;
    use kern::auswertung::erklaeren::{belege, erklaeren};
    use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
    use std::cell::RefCell;
    use std::rc::Rc;

    const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";

    struct Attrappe {
        antworten: RefCell<Vec<String>>,
        gefragt: RefCell<Vec<String>>,
    }

    impl Attrappe {
        fn mit(antworten: &[&str]) -> Rc<Attrappe> {
            Rc::new(Attrappe {
                antworten: RefCell::new(antworten.iter().rev().map(|a| a.to_string()).collect()),
                gefragt: RefCell::default(),
            })
        }
    }

    impl Anbieter for Attrappe {
        fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
            self.gefragt.borrow_mut().push(a.text.clone());
            let inhalt = self
                .antworten
                .borrow_mut()
                .pop()
                .expect("Die Attrappe wurde öfter gefragt als vorgesehen.");
            Ok(Rohantwort {
                inhalt,
                token_ein: Some(600),
                token_aus: Some(80),
            })
        }
    }

    fn ki_einschalten(h: &Haushalt) {
        for (schluessel, wert) in [
            ("ki.aktiv", "ja"),
            ("ki.modell", "testmodell"),
            ("ki.schluessel", AUSGEDACHT),
        ] {
            ki::einstellung_setzen(h, schluessel, wert).unwrap();
        }
    }

    fn mobilitaet_im_maerz(p: &Probe) -> DrillAnfrage {
        let oben = drill(&p.h, HEUTE, &anfrage("2026", &[])).unwrap();
        let mut a = anfrage("2026", &[&zeile(&oben, "Mobilität").schluessel]);
        a.von = "2026-03".into();
        a.bis = "2026-03".into();
        a
    }

    #[test]
    fn belege_mit_zahlen_rechenweg_und_spruengen() {
        let p = haushalt();
        // Im Februar nur Tanken – die Werkstatt ist im März neu.
        buchen(
            &p.h,
            p.konto,
            date!(2026 - 02 - 10),
            -5_500,
            "Tankstelle Nord",
            Some("Mobilität › Tanken"),
        );
        let a = mobilitaet_im_maerz(&p);
        let b = belege(&p.h, HEUTE, &a).unwrap();
        assert_eq!(b.titel, "Mobilität");
        assert_eq!(b.wert.betrag.cent, -76_600);
        assert_eq!(b.untertitel, "Ausgaben · März 2026 · 2 Buchungen");
        assert!(!b.ki_bereit);
        let gruppe = |titel: &str| {
            b.gruppen
                .iter()
                .find(|g| g.titel.starts_with(titel))
                .unwrap_or_else(|| {
                    panic!(
                        "Gruppe {titel} fehlt: {:?}",
                        b.gruppen.iter().map(|g| &g.titel).collect::<Vec<_>>()
                    )
                })
        };
        // Woraus der Wert besteht – mit Sprung in die Ebene.
        let teile = gruppe("Größte Unterbereiche");
        assert_eq!(teile.belege[0].text, "Werkstatt (92 %)");
        assert_eq!(teile.belege[0].betrag, "−706,00 €");
        assert!(teile.belege[0].wert.is_some());
        assert_eq!(
            teile.belege[0]
                .sprung
                .as_ref()
                .unwrap()
                .pfad
                .as_ref()
                .unwrap()
                .len(),
            2
        );
        // Größte Buchungen – mit Sprung zur Buchung.
        let buchungen = gruppe("Größte Buchungen");
        assert_eq!(buchungen.belege[0].text, "Autohaus Beispiel am 20.03.2026");
        assert!(
            buchungen.belege[0]
                .sprung
                .as_ref()
                .unwrap()
                .buchung_id
                .is_some()
        );
        // Veränderung: Vorjahr (März 2025: 40,00 €) und der Monat davor (Februar: 55,00 €).
        let v = gruppe("Veränderung");
        let texte: Vec<(&str, &str)> = v
            .belege
            .iter()
            .map(|x| (x.text.as_str(), x.betrag.as_str()))
            .collect();
        assert!(
            texte.contains(&("Gegenüber dem Vorjahr mehr", "726,00 €")),
            "{texte:?}"
        );
        assert!(
            texte.contains(&("Im Zeitraum davor (Februar 2026)", "−55,00 €")),
            "{texte:?}"
        );
        assert!(
            texte.contains(&("Gegenüber dem Zeitraum davor mehr", "711,00 €")),
            "{texte:?}"
        );
        // Jede Veränderung hat einen Rechenweg, der aufgeht.
        for x in &v.belege {
            let w = x.wert.as_ref().unwrap();
            assert!(!w.rechenweg.is_empty(), "{}", x.text);
        }
        // Neu: das Autohaus (in den zwölf Monaten davor nicht dabei); die Tankstelle nicht.
        let neu = gruppe("Neue Gegenparteien");
        assert_eq!(neu.belege.len(), 1);
        assert_eq!(neu.belege[0].text, "Neu: Autohaus Beispiel");
        // Der feste Satz nennt nur Zahlen aus den Belegen.
        assert!(
            b.satz
                .starts_with("Mobilität: −766,00 € in März 2026 (2 Buchungen)."),
            "{}",
            b.satz
        );
        assert!(
            b.satz.contains("726,00 € mehr als im Vorjahr"),
            "{}",
            b.satz
        );

        // Ohne KI: der feste Satz, kein Auftrag.
        let e = erklaeren(&p.h, HEUTE, &a).unwrap();
        assert!(!e.von_ki);
        assert_eq!(e.text, b.satz);
        assert_eq!(e.grund.as_deref(), Some("Die KI ist aus."));
    }

    #[test]
    fn ohne_vorjahr_und_ohne_daten_davor_keine_erfundenen_vergleiche() {
        let p = haushalt();
        // Januar 2025: Der Monat davor (Dezember 2024) liegt vor dem Beginn der Daten.
        let mut a = anfrage("2025", &[]);
        a.von = "2025-01".into();
        let b = belege(&p.h, HEUTE, &a).unwrap();
        assert!(
            b.gruppen.iter().all(|g| g.titel != "Veränderung"),
            "{:?}",
            b.gruppen
        );
        assert!(b.gruppen.iter().all(|g| !g.titel.starts_with("Neue")));
        assert!(!b.satz.contains("Vorjahr"));
    }

    #[test]
    fn die_ki_formuliert_nur_mit_zahlen_aus_den_belegen() {
        let p = haushalt();
        ki_einschalten(&p.h);
        let a = mobilitaet_im_maerz(&p);
        let b = belege(&p.h, HEUTE, &a).unwrap();
        assert!(b.ki_bereit);

        // Unordentliche Antwort eines lokalen Modells: Denk-Text und Sätze um das JSON.
        let gut = Attrappe::mit(&[
            "<think>Größter Posten ist die Werkstatt.</think>\nHier die Erklärung:\n{\"erklaerung\": \"Im März 2026 lagen die Ausgaben für Mobilität bei 766,00 €. Der größte Teil war die Werkstatt mit 706,00 € beim Autohaus Beispiel am 20.03.2026.\"}",
        ]);
        let e = ki::mit_anbieter(gut.clone(), || erklaeren(&p.h, HEUTE, &a).unwrap());
        assert!(e.von_ki, "{:?}", e);
        assert!(e.text.contains("706,00 €"));
        assert!(
            e.hinweis
                .starts_with("Zahlen vom Programm, Text von der KI"),
            "{}",
            e.hinweis
        );
        // An die KI gingen die Belege – Zeile für Zeile mit Betrag.
        let gesendet = gut.gefragt.borrow()[0].clone();
        assert!(
            gesendet.contains("Größte Buchungen: Autohaus Beispiel am 20.03.2026 | −706,00 €"),
            "{gesendet}"
        );
        assert!(gesendet.contains("ERGEBNIS: Ausgaben im Zeitraum (2 Buchungen) | −766,00 €"));

        // Selbst gerechnet (eine Zahl, die nirgends steht): verworfen, der feste Satz gilt.
        let mut anderer = a.clone();
        anderer.von = "2026-11".into();
        anderer.bis = "2026-11".into();
        let falsch = Attrappe::mit(&[r#"{"erklaerung": "Das sind im Schnitt 35,00 € je Woche."}"#]);
        let e = ki::mit_anbieter(falsch, || erklaeren(&p.h, HEUTE, &anderer).unwrap());
        assert!(!e.von_ki);
        assert_eq!(e.text, belege(&p.h, HEUTE, &anderer).unwrap().satz);
        assert_eq!(e.ton, "achtung");
        assert!(
            e.grund
                .as_ref()
                .unwrap()
                .contains("nicht in den Belegen stehen"),
            "{:?}",
            e.grund
        );
    }
}
