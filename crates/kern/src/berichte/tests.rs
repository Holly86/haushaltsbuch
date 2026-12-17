//! Tests der Berichte mit dem Beispielhaushalt (nur erfundene Daten) und einer KI-Attrappe.

use super::*;
use crate::aufgaben;
use crate::beispiel::{self, berichte::HEUTE_DEZEMBER};
use crate::hintergrund::{Direkt, Still};
use crate::ki::anbindung::{Anbieter, Anfrage, Rohantwort};
use crate::ki::{self, mit_anbieter};
use crate::plan::blatt::monatsblatt;
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    (ordner, h)
}

fn dezember() -> (tempfile::TempDir, Haushalt) {
    let (ordner, h) = haushalt();
    assert_eq!(beispiel::berichte::dezember(&h).unwrap(), HEUTE_DEZEMBER);
    (ordner, h)
}

fn m(jahr: i32, monat: u8) -> Monat {
    Monat { jahr, monat }
}

fn offene_berichte(h: &Haushalt) -> Vec<String> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == monat::ART_AUFGABE)
        .map(|a| a.titel)
        .collect()
}

#[test]
fn jahresueberschuss_ist_die_summe_der_monatsblaetter() {
    let (_o, h) = dezember();
    let r = rueckblick(&h, HEUTE_DEZEMBER, None).unwrap();
    assert_eq!(r.jahr, 2026);
    assert_eq!(r.titel, "Jahresrückblick 2026");
    let ueberschuss = &r.kennzahlen[2];
    assert_eq!(ueberschuss.schluessel, "ueberschuss:2026-01-01:2026-12-31");
    let verlauf = r.verlauf.as_ref().unwrap();
    let mut summe = 0;
    for monat in 1..=12u8 {
        let blatt = monatsblatt(&h, m(2026, monat), HEUTE_DEZEMBER).unwrap();
        summe += blatt.ueberschuss.betrag.cent;
        // Derselbe Name und derselbe Text wie im Monatsblatt.
        let wert = verlauf.reihen[0].werte[monat as usize - 1]
            .as_ref()
            .unwrap_or_else(|| panic!("Monat {monat} fehlt"));
        assert_eq!(wert.kennzahl.schluessel, blatt.ueberschuss.schluessel);
        assert_eq!(wert.kennzahl.betrag, blatt.ueberschuss.betrag);
    }
    assert_eq!(ueberschuss.betrag.cent, summe);
    // Einnahmen + Ausgaben (mit Minus) = Überschuss; dieselben Namen wie in Geld › Buchungen.
    assert_eq!(
        r.kennzahlen[0].schluessel,
        "einnahmen:2026-01-01:2026-12-31"
    );
    assert_eq!(r.kennzahlen[1].schluessel, "ausgaben:2026-01-01:2026-12-31");
    assert_eq!(
        r.kennzahlen[0].betrag.cent + r.kennzahlen[1].betrag.cent,
        summe
    );
    // Die Bereiche ergeben zusammen die Ausgaben.
    let bereiche: i64 = r.bereiche.iter().map(|b| b.kennzahl.betrag.cent).sum();
    assert_eq!(bereiche, r.kennzahlen[1].betrag.cent);
    // Das Jahr läuft noch, und das steht da.
    assert!(r.laeuft.as_deref().unwrap().contains("16.12.2026"));
}

#[test]
fn vorjahr_nur_wenn_es_vollstaendig_ist() {
    // Szenario „Dezember“: 2025 ist vollständig → Vergleich je Bereich mit Rechenweg.
    let (_o, h) = dezember();
    let r = rueckblick(&h, HEUTE_DEZEMBER, None).unwrap();
    assert_eq!(r.vorjahr_titel.as_deref(), Some("Vorjahr: 2025"));
    assert_eq!(r.vorjahr_hinweis, None);
    assert_eq!(r.vorjahr_summen.len(), 6);
    let wohnen = r.bereiche.iter().find(|b| b.name == "Wohnen").unwrap();
    let (vj, diff) = (
        wohnen.vorjahr.as_ref().unwrap(),
        wohnen.differenz.as_ref().unwrap(),
    );
    assert_eq!(
        diff.betrag.cent,
        wohnen.kennzahl.betrag.cent - vj.betrag.cent
    );
    assert!(!diff.rechenweg.is_empty());
    // Die Richtung folgt dem Vorzeichen: Ausgaben stehen mit Minus, weniger als null = mehr ausgegeben.
    for b in &r.bereiche {
        let d = b.differenz.as_ref().unwrap().betrag.cent;
        let erwartet = match d {
            d if d < 0 => ("mehr als im Vorjahr", "achtung"),
            d if d > 0 => ("weniger als im Vorjahr", "gut"),
            _ => ("wie im Vorjahr", "neutral"),
        };
        assert_eq!(
            (b.richtung.as_deref().unwrap(), b.ton.as_str()),
            erwartet,
            "{}",
            b.name
        );
    }
    assert!(r.bereiche.iter().any(|b| b.ton == "achtung"));
    // Der Rückblick 2025 selbst hat kein Vorjahr.
    let r25 = rueckblick(&h, HEUTE_DEZEMBER, Some(2025)).unwrap();
    assert_eq!(r25.vorjahr_titel, None);
    assert_eq!(
        r25.vorjahr_hinweis.as_deref(),
        Some("Kein Vergleich mit 2024: Aus dem Vorjahr gibt es keine Daten.")
    );
    assert!(r25.laeuft.is_none());
    assert!(r25.bereiche.iter().all(|b| b.differenz.is_none()));
    assert_eq!(
        r25.jahre
            .iter()
            .map(|j| j.wert.as_str())
            .collect::<Vec<_>>(),
        ["2026", "2025"]
    );

    // Nur das Szenario „Vorjahr“ (Daten ab 30.09.2025): 2025 wäre unvollständig → kein Vergleich.
    let (_o, h) = haushalt();
    beispiel::vorjahr::ergaenzen(&h).unwrap();
    let r = rueckblick(&h, date!(2026 - 12 - 16), Some(2026)).unwrap();
    assert_eq!(r.vorjahr_titel, None);
    assert_eq!(
        r.vorjahr_hinweis.as_deref(),
        Some(
            "Kein Vergleich mit 2025: Die Daten beginnen erst am 30.09.2025 – das Vorjahr wäre unvollständig."
        )
    );
    assert!(r.bereiche.iter().all(|b| b.vorjahr.is_none()));
}

#[test]
fn welches_jahr_zuerst() {
    let (_o, h) = haushalt();
    // Beispielhaushalt (Daten ab 30.09.2026): kein Vorjahr → das laufende Jahr, auch im November.
    assert_eq!(
        jahr::standard_jahr(&h, date!(2026 - 11 - 30)).unwrap(),
        2026
    );
    let r = rueckblick(&h, beispiel::HEUTE, None).unwrap();
    assert_eq!(r.untertitel, "01.01.2026 – 30.11.2026 · Stand 30.11.2026");
    assert_eq!(
        r.vorjahr_hinweis.as_deref(),
        Some("Kein Vergleich mit 2025: Aus dem Vorjahr gibt es keine Daten.")
    );
    assert_eq!(
        r.kennzahlen[2].schluessel,
        "ueberschuss:2026-01-01:2026-11-30"
    );
    // Ein Jahr ohne Buchungen: ehrlich leer, keine Zahlen.
    let leer = rueckblick(&h, beispiel::HEUTE, Some(2020)).unwrap();
    assert_eq!(
        leer.leer.as_deref(),
        Some("Für 2020 gibt es keine Buchungen.")
    );
    assert!(leer.kennzahlen.is_empty() && leer.verlauf.is_none());
    assert_eq!(leer.text.text, "Für 2020 gibt es keine Buchungen.");
    // Ein künftiges Jahr gibt es nicht.
    assert!(rueckblick(&h, beispiel::HEUTE, Some(2027)).is_err());

    beispiel::vorjahr::ergaenzen(&h).unwrap();
    // Mit Vorjahr: bis 30. November das Vorjahr, ab 1. Dezember das laufende Jahr.
    assert_eq!(
        jahr::standard_jahr(&h, date!(2026 - 11 - 30)).unwrap(),
        2025
    );
    assert_eq!(
        jahr::standard_jahr(&h, date!(2026 - 12 - 01)).unwrap(),
        2026
    );
    assert_eq!(
        jahr::standard_jahr(&h, date!(2027 - 01 - 01)).unwrap(),
        2026
    );
    // Laufendes Jahr vor Dezember: ganze Monate bis zum laufenden.
    assert_eq!(
        jahr::zeitraum(2026, date!(2026 - 02 - 10)),
        (
            date!(2026 - 01 - 01),
            date!(2026 - 02 - 28),
            "2026-01-01..2026-02-28".to_string()
        )
    );
    assert_eq!(jahr::zeitraum(2026, date!(2026 - 12 - 01)).2, "2026");
    assert_eq!(jahr::zeitraum(2025, date!(2026 - 12 - 01)).2, "2025");
}

#[test]
fn inhalt_des_rueckblicks() {
    let (_o, h) = dezember();
    let r = rueckblick(&h, HEUTE_DEZEMBER, None).unwrap();
    // Sparquote: Überschuss ÷ Einnahmen in ganzen Prozent, mit Rechenweg.
    let (e, u, s) = (&r.kennzahlen[0], &r.kennzahlen[2], &r.kennzahlen[3]);
    assert_eq!(s.schluessel, "bericht:jahr:2026:sparquote");
    let erwartet = if u.betrag.cent <= 0 {
        0
    } else {
        (u.betrag.cent * 100 + e.betrag.cent / 2) / e.betrag.cent
    };
    assert_eq!(s.betrag.text, format!("{erwartet} %"));
    assert_eq!(s.rechenweg.len(), 2);
    // Teurer geworden: der Mobilfunkvertrag aus dem Wächter.
    assert_eq!(r.teurer.len(), 1);
    assert_eq!(r.teurer[0].titel, "Mobilfunk");
    assert_eq!(
        r.teurer[0].text,
        "39,99 € → 44,99 € seit 25.11.2026 · +5,00 € je Monat, +60,00 € im Jahr"
    );
    assert_eq!(r.vertraege_neu[0].titel, "Zeitung digital");
    assert_eq!(r.vertraege_beendet[0].titel, "Ratenkauf Waschtrockner 0 %");
    // Erstattungen: die verbundenen Gutschriften des Beispielhaushalts (60 + 30 + 50 €).
    let erstattet = r.erstattungen.as_ref().unwrap();
    assert_eq!(erstattet.betrag.text, "140,00 €");
    let weg: i64 = erstattet.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(weg, 14000);
    // Größte Einzelausgaben: einmalige Zahlungen, größte zuerst – keine Miete, kein Beitrag.
    assert_eq!(r.einzelausgaben.len(), jahr::EINZELAUSGABEN);
    assert!(
        r.einzelausgaben
            .iter()
            .any(|z| z.titel == "Reisebüro Beispiel" && z.betrag.as_deref() == Some("−1.400,00 €"))
    );
    assert!(r.einzelausgaben.iter().all(|z| !z.text.contains("Miete")));
    // Bester und schwächster Monat stammen aus dem Verlauf.
    let (b, s) = (
        r.bester_monat.as_ref().unwrap(),
        r.schwaechster_monat.as_ref().unwrap(),
    );
    assert!(b.kennzahl.betrag.cent > s.kennzahl.betrag.cent);
    assert!(b.kennzahl.schluessel.starts_with("ueberschuss:2026-"));
    // Fester Textbaustein ohne KI.
    assert_eq!(r.text.quelle, "baustein");
    assert_eq!(r.text.hinweis, "Fester Text – die KI ist aus.");
    assert!(!r.text.schreiben_faellig);
    assert!(r.text.text.starts_with("2026 standen Einnahmen von "));
    assert!(r.text.text.contains("Teurer geworden: Mobilfunk."));
    // CSV: Titel, Zahlen und Begleittext; mit Kennung für Excel am Anfang.
    let datei = csv(&h, HEUTE_DEZEMBER, "jahr", "2026").unwrap();
    assert_eq!(datei.dateiname, "Jahresrückblick 2026.csv");
    assert!(datei.inhalt.starts_with('\u{feff}'));
    assert!(datei.inhalt.contains("Sparquote 2026;"));
    assert!(datei.inhalt.contains("Mobilfunk;"));
    assert!(csv(&h, HEUTE_DEZEMBER, "woche", "2026").is_err());
}

#[test]
fn sparquote_randfaelle() {
    let k = |cent: i64| Kennzahl {
        schluessel: String::new(),
        titel: String::new(),
        betrag: crate::geld::Cent::new(cent).into(),
        rechenweg: Vec::new(),
        untertitel: None,
    };
    let quote = |e: i64, u: i64| jahr_sparquote(&k(e), &k(u));
    assert_eq!(quote(100_000, 18_000).as_deref(), Some("18 %"));
    // Kaufmännisch gerundet: 12,5 % → 13 %, 12,4 % → 12 %.
    assert_eq!(quote(100_000, 12_500).as_deref(), Some("13 %"));
    assert_eq!(quote(100_000, 12_400).as_deref(), Some("12 %"));
    // Mehr ausgegeben als eingenommen: 0 %, nie unter null.
    assert_eq!(quote(100_000, -5_000).as_deref(), Some("0 %"));
    // Ohne Einnahmen gibt es keine Sparquote.
    assert_eq!(quote(0, -5_000), None);
}

fn jahr_sparquote(e: &Kennzahl, u: &Kennzahl) -> Option<String> {
    jahr::sparquote(2026, e, u).map(|k| k.betrag.text)
}

#[test]
fn monatsbericht_entsteht_am_monatsanfang_und_verschwindet_nach_dem_oeffnen() {
    let (_o, h) = haushalt();
    // 30.11.: Der Bericht über den Oktober ist im Beispielhaushalt schon gelesen.
    assert!(offene_berichte(&h).is_empty());
    aufgaben_aktualisieren(&h, date!(2026 - 11 - 30)).unwrap();
    assert!(offene_berichte(&h).is_empty());
    assert!(
        !monatsbericht(&h, date!(2026 - 11 - 30), None)
            .unwrap()
            .ungelesen
    );
    // 01.12.: erster Tag des neuen Monats → ein Punkt, auch bei mehrmaligem Öffnen nur einer.
    let erster = date!(2026 - 12 - 01);
    aufgaben_aktualisieren(&h, erster).unwrap();
    aufgaben_aktualisieren(&h, erster).unwrap();
    assert_eq!(offene_berichte(&h), ["Monatsbericht November lesen"]);
    let b = monatsbericht(&h, erster, None).unwrap();
    assert_eq!(b.titel, "Monatsbericht November 2026");
    assert!(b.ungelesen);
    // Der Sprung aus „Zu erledigen“ führt zum Bericht dieses Monats.
    let ansicht = crate::erfassen::zu_erledigen(&h, erster).unwrap();
    let punkt = ansicht
        .aufgaben
        .iter()
        .find(|a| a.art == monat::ART_AUFGABE)
        .unwrap();
    assert_eq!(punkt.etikett, "Bericht");
    let sprung = punkt.sprung.as_ref().unwrap();
    assert_eq!(
        (sprung.seite.as_str(), sprung.reiter.as_deref(), sprung.id),
        ("auswertungen", Some("monatsbericht"), Some(202611))
    );
    assert_eq!(monat::aus_zahl(202611), Some(m(2026, 11)));
    // Öffnen: Der Punkt verschwindet und kommt nicht wieder.
    monat::gelesen(&h, erster, m(2026, 11)).unwrap();
    assert!(offene_berichte(&h).is_empty());
    aufgaben_aktualisieren(&h, date!(2026 - 12 - 02)).unwrap();
    assert!(offene_berichte(&h).is_empty());
    assert!(!monatsbericht(&h, erster, None).unwrap().ungelesen);
    // Januar: Im Dezember gibt es im Beispielhaushalt keine Buchungen → kein Bericht, kein Punkt.
    aufgaben_aktualisieren(&h, date!(2027 - 01 - 01)).unwrap();
    assert!(offene_berichte(&h).is_empty());
    assert_eq!(
        monatsbericht(&h, date!(2027 - 01 - 01), None)
            .unwrap()
            .leer
            .as_deref(),
        Some("Im Dezember 2026 gibt es keine Buchungen.")
    );
    // Den laufenden oder einen künftigen Monat gibt es nicht als Bericht.
    assert!(monatsbericht(&h, erster, Some(m(2026, 12))).is_err());
    assert!(monatsbericht(&h, erster, Some(m(2027, 3))).is_err());
}

#[test]
fn nur_ein_punkt_ein_neuer_bericht_ersetzt_den_ungelesenen() {
    let (_o, h) = dezember();
    aufgaben_aktualisieren(&h, HEUTE_DEZEMBER).unwrap();
    assert_eq!(offene_berichte(&h), ["Monatsbericht November lesen"]);
    // Jahreswechsel: Am 01.01.2027 gibt es den Bericht über den Dezember; der alte Punkt geht.
    aufgaben_aktualisieren(&h, date!(2027 - 01 - 01)).unwrap();
    assert_eq!(offene_berichte(&h), ["Monatsbericht Dezember lesen"]);
    let b = monatsbericht(&h, date!(2027 - 01 - 01), None).unwrap();
    assert_eq!(b.monat, "2026-12");
    assert_eq!(b.monate[0].text, "Dezember 2026");
    assert_eq!(b.monate[1].text, "November 2026");
}

#[test]
fn monatsbericht_zeigt_die_zahlen_des_monatsblatts() {
    let (_o, h) = dezember();
    let b = monatsbericht(&h, HEUTE_DEZEMBER, None).unwrap();
    let blatt = monatsblatt(&h, m(2026, 11), HEUTE_DEZEMBER).unwrap();
    assert_eq!(b.kennzahlen[0], blatt.ueberschuss);
    assert_eq!(b.kennzahlen[1], blatt.plan_kennzahl);
    assert_eq!(b.kennzahlen[2], blatt.ungeplant);
    for g in &b.plan_ist {
        let gruppe = blatt
            .gruppen
            .iter()
            .find(|x| x.schluessel == g.schluessel)
            .unwrap();
        assert_eq!((&g.plan, &g.ist), (&gruppe.plan, &gruppe.ist));
    }
    assert!(
        b.plan_ist
            .iter()
            .all(|g| !g.titel.starts_with("Umbuchungen"))
    );
    // Abweichungen: größte zuerst, höchstens fünf, mit dem Kurztext des Monatsblatts.
    assert!(!b.abweichungen.is_empty() && b.abweichungen.len() <= monat::ABWEICHUNGEN);
    assert!(
        b.abweichungen
            .windows(2)
            .all(|p| p[0].abweichung.cent.abs() >= p[1].abweichung.cent.abs())
    );
    // Auffälliges im November: neue Lastschrift und Preiserhöhung aus dem Wächter.
    assert_eq!(b.neue_zahlungen.len(), 1);
    assert_eq!(b.neue_zahlungen[0].titel, "Fitnessstudio Hafenkante");
    assert_eq!(b.neue_zahlungen[0].text, "neue Lastschrift am 26.11.2026");
    assert_eq!(b.teurer[0].titel, "Mobilfunk");
    // Vorläufig: Für Girokonto Lena fehlt der Novemberauszug – das steht sichtbar da.
    let vorlaeufig = b.vorlaeufig.as_deref().unwrap();
    assert!(vorlaeufig.starts_with("Vorläufig: Für Girokonto Lena"));
    assert!(
        b.text
            .text
            .ends_with("Die Zahlen sind vorläufig, weil Kontoauszüge fehlen.")
    );
    // Der Oktober ist durch Kontoauszüge belegt (Kreditkarte bis 20.10. reicht: unter 20 Tage).
    let oktober = monatsbericht(&h, HEUTE_DEZEMBER, Some(m(2026, 10))).unwrap();
    assert_eq!(oktober.vorlaeufig, None);
    // Im Oktober 2025 gab es noch keinen Plan: ehrlich ohne Plan-Zahlen.
    let alt = monatsbericht(&h, HEUTE_DEZEMBER, Some(m(2025, 12))).unwrap();
    assert!(alt.ohne_plan.is_some());
    assert_eq!(alt.kennzahlen.len(), 1);
    assert!(alt.plan_ist.is_empty() && alt.abweichungen.is_empty());
    let datei = csv(&h, HEUTE_DEZEMBER, "monat", "2026-11").unwrap();
    assert_eq!(datei.dateiname, "Monatsbericht November 2026.csv");
    assert!(datei.inhalt.contains("Fitnessstudio Hafenkante;"));
}

#[test]
fn beispielhaushalt_keine_scheinbar_neuen_zahlungen_im_ersten_monat() {
    // Die Daten beginnen am 30.09.2026: Im Oktober wäre jede Zahlungsreihe „neu“.
    let (_o, h) = haushalt();
    let b = monatsbericht(&h, beispiel::HEUTE, None).unwrap();
    assert_eq!(b.monat, "2026-10");
    assert!(b.neue_zahlungen.is_empty());
}

#[test]
fn start_kacheln_und_budget_im_dezember() {
    let (_o, h) = dezember();
    let ansicht = crate::ansicht::start(&h, HEUTE_DEZEMBER).unwrap();
    let kachel = |kennung: &str| ansicht.kacheln.iter().find(|k| k.kennung == kennung);
    assert_eq!(kachel(KACHEL_MONATSBERICHT).unwrap().bereich, "seite");
    assert!(kachel(KACHEL_BUDGETS).unwrap().sichtbar);
    // Monatsbericht: der November, mit dem Überschuss des Monatsblatts.
    let mb = ansicht.berichte.monatsbericht.as_ref().unwrap();
    assert_eq!(mb.titel, "Monatsbericht November 2026");
    assert_eq!(mb.sprung_id, 202611);
    assert!(mb.vorlaeufig);
    let schluessel = mb.ueberschuss.as_deref().unwrap();
    assert_eq!(schluessel, "ueberschuss:2026-11-01:2026-11-30");
    assert!(
        ansicht
            .kennzahlen
            .iter()
            .any(|k| k.schluessel == schluessel)
    );
    assert!(mb.punkte.len() <= 3 && !mb.punkte.is_empty());
    // Budgets im Blick: „Lebensmittel“ wird bei diesem Tempo deutlich überschritten.
    let budgets = ansicht.berichte.budgets.as_ref().unwrap();
    assert_eq!(
        budgets.untertitel,
        "Dezember 2026 · Hochrechnung bis Monatsende"
    );
    assert!(budgets.ueber >= 1);
    let lm = budgets
        .zeilen
        .iter()
        .find(|z| z.name == "Lebensmittel")
        .unwrap();
    let hr = lm.hochrechnung.as_ref().unwrap();
    assert!(hr.ueber_schwelle);
    assert_eq!(hr.verfahren, hochrechnung::Verfahren::Verlauf);
    assert!(hr.text.starts_with("Bei diesem Tempo: etwa "));
    assert!(hr.text.ends_with(" von 850 €"));
    // Schätzung: ganze Euro mit „etwa“, der genaue Wert bleibt in der Kennzahl.
    assert!(hr.kennzahl.betrag.text.starts_with("etwa ") && !hr.kennzahl.betrag.text.contains(','));
    assert!(
        hr.hinweis
            .as_deref()
            .unwrap()
            .starts_with("voraussichtlich etwa ")
    );
    // Dieselbe Kennzahl steht im Monatsblatt und in den Kennzahlen des Starts.
    let blatt = monatsblatt(&h, m(2026, 12), HEUTE_DEZEMBER).unwrap();
    let zeile = blatt
        .gruppen
        .iter()
        .flat_map(|g| &g.zeilen)
        .find(|z| z.posten_id == lm.posten_id)
        .unwrap();
    assert_eq!(zeile.hochrechnung.as_ref(), Some(hr));
    assert!(ansicht.kennzahlen.iter().any(|k| k == &hr.kennzahl));
    let summe: i64 = hr.kennzahl.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(summe, hr.kennzahl.betrag.cent);
    // Ausblenden und Verschieben wie bei den anderen Kacheln.
    use crate::auswertung::start::{KachelEingabe, anordnung_speichern};
    let mut eingabe: Vec<KachelEingabe> = ansicht
        .kacheln
        .iter()
        .map(|k| KachelEingabe {
            kennung: k.kennung.clone(),
            sichtbar: k.kennung != KACHEL_MONATSBERICHT,
            bereich: if k.kennung == KACHEL_BUDGETS {
                "haupt".into()
            } else {
                k.bereich.clone()
            },
        })
        .collect();
    anordnung_speichern(&h, &eingabe).unwrap();
    let danach = crate::ansicht::start(&h, HEUTE_DEZEMBER).unwrap();
    let k = |kennung: &str| {
        danach
            .kacheln
            .iter()
            .find(|k| k.kennung == kennung)
            .unwrap()
    };
    assert!(!k(KACHEL_MONATSBERICHT).sichtbar);
    assert_eq!(k(KACHEL_BUDGETS).bereich, "haupt");
    // Nach oben gehören sie nicht.
    eingabe[0].kennung = KACHEL_BUDGETS.into();
    eingabe[0].bereich = "oben".into();
    assert!(anordnung_speichern(&h, &eingabe).is_err());
}

#[test]
fn beispielhaushalt_am_monatsende_und_monatsanfang() {
    let (_o, h) = haushalt();
    // 30.11.: letzter Tag – nichts mehr hochzurechnen, die Kachel zeigt den Stand je Budget.
    let ansicht = crate::ansicht::start(&h, beispiel::HEUTE).unwrap();
    let budgets = ansicht.berichte.budgets.as_ref().unwrap();
    assert_eq!(budgets.untertitel, "November 2026 · Stand am Monatsende");
    assert_eq!(budgets.zeilen.len(), 3);
    assert!(budgets.zeilen.iter().all(|z| z.hochrechnung.is_none()));
    assert!(budgets.zeilen.iter().all(|z| !z.stand.is_empty()));
    // Am Tag davor wird noch hochgerechnet.
    let vortag = crate::ansicht::start(&h, date!(2026 - 11 - 29)).unwrap();
    assert!(
        vortag
            .berichte
            .budgets
            .as_ref()
            .unwrap()
            .zeilen
            .iter()
            .any(|z| z.hochrechnung.is_some())
    );
    assert_eq!(
        ansicht.berichte.monatsbericht.as_ref().unwrap().titel,
        "Monatsbericht Oktober 2026"
    );
    // 01.12.: noch keine Hochrechnung, und das steht da.
    let anfang = crate::ansicht::start(&h, date!(2026 - 12 - 01)).unwrap();
    let budgets = anfang.berichte.budgets.as_ref().unwrap();
    assert_eq!(budgets.untertitel, "Dezember 2026 · Hochrechnung ab dem 5.");
    assert!(budgets.zeilen.iter().all(|z| z.hochrechnung.is_none()));
    assert_eq!(budgets.ueber, 0);
    // Die Liste der fertigen Ansichten endet mit den beiden Berichten.
    let seite = crate::auswertung::seite(&h, beispiel::HEUTE).unwrap();
    let berichte: Vec<(&str, &str, Option<&str>)> = seite
        .ansichten
        .iter()
        .filter(|a| a.bericht.is_some())
        .map(|a| (a.kennung.as_str(), a.titel.as_str(), a.bericht.as_deref()))
        .collect();
    assert_eq!(
        berichte,
        [
            ("jahresrueckblick", "Jahresrückblick 2026", Some("jahr")),
            ("monatsbericht", "Monatsbericht Oktober 2026", Some("monat")),
        ]
    );
}

// ── Begleittext mit KI-Attrappe ─────────────────────────────────────────────

/// Antwortet mit festen Texten der Reihe nach und merkt sich, was gefragt wurde.
struct Attrappe {
    antworten: RefCell<Vec<Result<String, String>>>,
    gefragt: RefCell<Vec<String>>,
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
        })
    }

    fn anzahl(&self) -> usize {
        self.gefragt.borrow().len()
    }
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        self.gefragt.borrow_mut().push(a.text.clone());
        let inhalt = self
            .antworten
            .borrow_mut()
            .pop()
            .unwrap_or_else(|| Err("Keine weitere Antwort vorbereitet.".into()))?;
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(300),
            token_aus: Some(80),
        })
    }
}

fn ki_an(h: &Haushalt) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.vorlage", "lokal"),
        ("ki.adresse", "http://192.168.178.20:11434/v1"),
    ] {
        ki::einstellung_setzen(h, s, w).unwrap();
    }
}

/// Wie im Programm: im Hintergrund ohne Sperre (`ki::vorabruf`).
fn schreiben(h: &Haushalt, a: &Rc<Attrappe>, art: &str, zeitraum: &str, neu: bool) -> Begleittext {
    mit_anbieter(a.clone(), || {
        ki::vorabruf::ausfuehren(&Direkt(h), &Still, HEUTE_DEZEMBER, "Bericht", |h| {
            text_schreiben(h, HEUTE_DEZEMBER, art, zeitraum, neu)
        })
    })
    .unwrap()
}

fn letzter_vermerk(h: &Haushalt) -> (String, String) {
    h.conn
        .query_row(
            "SELECT status, hinweis FROM ki_auftrag WHERE aktion = ?1 ORDER BY id DESC LIMIT 1",
            [text::KI_AKTION],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

#[test]
fn begleittext_von_der_ki_wird_geprueft_und_gespeichert() {
    let (_o, h) = dezember();
    ki_an(&h);
    let r = rueckblick(&h, HEUTE_DEZEMBER, None).unwrap();
    // Die KI ist bereit, geschrieben hat sie noch nichts: fester Text, Schreiben ist fällig.
    assert_eq!(r.text.quelle, "baustein");
    assert!(r.text.ki_bereit && r.text.schreiben_faellig);
    let ueberschuss = r.kennzahlen[2].betrag.text.clone();
    let sparquote = r.kennzahlen[3].betrag.text.clone();
    // Unordentlich wie ein lokales Modell: Denk-Text, ein Satz davor, Codeblock.
    let antwort = format!(
        "<think>\nIch soll nur Zahlen aus der Liste nehmen. 12345 nenne ich nicht.\n</think>\nGern:\n```json\n{{\"text\": \"2026 blieb ein Überschuss von {ueberschuss}; die Sparquote lag bei {sparquote}. Am meisten kostete das Wohnen. Der Mobilfunkvertrag ist teurer geworden.\"}}\n```"
    );
    let a = Attrappe::neu(&[Ok(&antwort)]);
    let t = schreiben(&h, &a, "jahr", "2026", false);
    assert_eq!(a.anzahl(), 1);
    assert_eq!(t.quelle, "ki");
    assert_eq!(t.hinweis, "Von der KI formuliert, jede Zahl gegengeprüft.");
    assert!(t.text.starts_with("2026 blieb ein Überschuss von "));
    assert!(!t.schreiben_faellig);
    assert_eq!(letzter_vermerk(&h).1, "Begleittext gegengeprüft.");
    // An die KI ging nur die Zahlenliste – kurze Zeilen „Name: Wert“.
    let gesendet = a.gefragt.borrow()[0].clone();
    assert!(gesendet.contains("Bericht: Jahresrückblick 2026"));
    assert!(gesendet.contains(&format!("Überschuss: {ueberschuss}")));
    assert!(gesendet.contains(&format!("Sparquote 2026: {sparquote}")));
    assert!(gesendet.contains("Stand: Das Jahr läuft noch."));
    assert!(gesendet.lines().count() < 30);
    // Gespeichert: Beim nächsten Öffnen steht derselbe Text da, ohne neue Frage.
    let wieder = rueckblick(&h, HEUTE_DEZEMBER, None).unwrap();
    assert_eq!(wieder.text, t);
    let still = Attrappe::neu(&[]);
    assert_eq!(schreiben(&h, &still, "jahr", "2026", false), t);
    assert_eq!(still.anzahl(), 0);
    // „Neu schreiben“ fragt wieder, auch bei gleicher Liste.
    let neu = Attrappe::neu(&[Ok(
        r#"{"text": "Ein ruhiges Jahr 2026 mit einem Plus am Ende."}"#,
    )]);
    let t2 = schreiben(&h, &neu, "jahr", "2026", true);
    assert_eq!(neu.anzahl(), 1);
    assert_eq!(t2.text, "Ein ruhiges Jahr 2026 mit einem Plus am Ende.");
    // Ändern sich die Zahlen (neue Buchung), passt der gespeicherte Text nicht mehr: fester Text.
    let konto: i64 = h
        .conn
        .query_row("SELECT MIN(id) FROM konto", [], |r| r.get(0))
        .unwrap();
    crate::buchungen::umsatz_erfassen(
        &h,
        &crate::buchungen::NeuerUmsatz {
            konto_id: konto,
            datum: date!(2026 - 12 - 10),
            betrag: crate::geld::Cent::new(-12_300),
            gegenpartei: "Baumarkt Beispiel",
            verwendungszweck: "Farbe",
            stufe: crate::buchungen::Stufe::Gebucht,
            quelle: "test",
            kategorie: Some("Wohnen"),
        },
    )
    .unwrap();
    let danach = rueckblick(&h, HEUTE_DEZEMBER, None).unwrap();
    assert_eq!(danach.text.quelle, "baustein");
    assert!(danach.text.hinweis.contains("passt nicht mehr"));
    assert!(
        !danach.text.schreiben_faellig,
        "nicht von selbst neu fragen"
    );
    assert!(danach.text.text.starts_with("2026 standen Einnahmen von "));
}

#[test]
fn begleittext_mit_fremder_zahl_wird_verworfen() {
    let (_o, h) = dezember();
    ki_an(&h);
    let b = monatsbericht(&h, HEUTE_DEZEMBER, None).unwrap();
    assert!(b.text.schreiben_faellig);
    // Die KI rechnet selbst („zusammen 9.999,99 €“): nicht in der Liste → fester Textbaustein.
    let a = Attrappe::neu(&[Ok(
        r#"{"text": "Im November 2026 kamen zusammen 9.999,99 € zusammen, das ist ordentlich."}"#,
    )]);
    let t = schreiben(&h, &a, "monat", "2026-11", false);
    assert_eq!(t.quelle, "baustein");
    assert_eq!(t.hinweis, text::HINWEIS_FREMDE_ZAHL);
    assert_eq!(t.text, b.text.text);
    assert!(!t.schreiben_faellig, "nicht bei jedem Öffnen erneut fragen");
    let (status, vermerk) = letzter_vermerk(&h);
    assert_eq!(status, "fehler");
    assert!(vermerk.contains("„9.999,99“"), "{vermerk}");
    assert!(vermerk.contains("fester Textbaustein"));
    // Beim nächsten Öffnen dasselbe, ohne neue Frage.
    assert_eq!(monatsbericht(&h, HEUTE_DEZEMBER, None).unwrap().text, t);
    // Selbst gerundet („rund 5 Prozent“) gilt genauso als fremde Zahl.
    let a = Attrappe::neu(&[Ok(
        r#"{"text": "Etwa 77 Prozent des Plans sind erreicht."}"#,
    )]);
    assert_eq!(
        schreiben(&h, &a, "monat", "2026-11", true).quelle,
        "baustein"
    );
    // Zu lang oder leer: ebenfalls fester Text.
    let lang = format!(r#"{{"text": "{}"}}"#, "Sehr viel Text. ".repeat(80));
    let a = Attrappe::neu(&[Ok(&lang)]);
    let t = schreiben(&h, &a, "monat", "2026-11", true);
    assert_eq!(
        t.hinweis,
        "Fester Text – die Antwort der KI fehlte oder war zu lang."
    );
    // Fällt die KI aus, steht der feste Text mit dem Grund da – und der Bericht bleibt.
    let a = Attrappe::neu(&[Err("Die KI ist nicht erreichbar.")]);
    let t = schreiben(&h, &a, "monat", "2026-11", true);
    assert_eq!(t.quelle, "baustein");
    assert!(t.hinweis.starts_with("Fester Text – "), "{}", t.hinweis);
    assert_eq!(t.text, b.text.text);
    // Ein guter Text danach ersetzt den Baustein.
    let a = Attrappe::neu(&[Ok(
        r#"{"text": "Der November 2026 lief ruhig; neu ist das Fitnessstudio Hafenkante."}"#,
    )]);
    let t = schreiben(&h, &a, "monat", "2026-11", true);
    assert_eq!(t.quelle, "ki");
}

#[test]
fn ohne_ki_bleibt_alles_beim_festen_text() {
    let (_o, h) = dezember();
    let zaehlen = |h: &Haushalt| -> i64 {
        h.conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM bericht WHERE text IS NOT NULL) + (SELECT COUNT(*) FROM ki_auftrag)",
                [],
                |r| r.get(0),
            )
            .unwrap()
    };
    let vorher = zaehlen(&h);
    let a = Attrappe::neu(&[Ok(r#"{"text": "Sollte nie gefragt werden."}"#)]);
    let t = schreiben(&h, &a, "jahr", "2026", true);
    assert_eq!(a.anzahl(), 0);
    assert_eq!(t.quelle, "baustein");
    assert_eq!(t.hinweis, "Fester Text – die KI ist aus.");
    assert!(!t.ki_bereit);
    // Nichts gespeichert, kein Protokolleintrag.
    assert_eq!(zaehlen(&h), vorher);
    assert!(text_schreiben(&h, HEUTE_DEZEMBER, "quartal", "2026", false).is_err());
}
