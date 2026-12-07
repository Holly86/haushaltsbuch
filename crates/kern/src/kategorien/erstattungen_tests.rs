//! Schritt 9 · G: Tests zu Erstattungen und Rücksendungen (Teil von `erstattungen.rs`).
//! Nur erfundene Daten (kleiner Testhaushalt). Randfälle: Monatswechsel, Jahreswechsel,
//! Frist inklusive, mehrere Gutschriften, Überschreitung, Ausschlüsse, Automatik nur eindeutig.

use crate::aufgaben;
use crate::auswertung::{self, Abfrage, Gruppe, Kennzahl};
use crate::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use crate::geld::Cent;
use crate::kategorien::erstattungen::{self, ErstattungHerkunft};
use crate::kategorien::liste::{self, Anfrage};
use crate::kategorien::summen::{self, Filter};
use crate::kategorien::{self, aufteilen, umbuchungen};
use crate::{Haushalt, datum};
use rusqlite::params;
use time::Date;
use time::macros::date;

struct Probe {
    _dir: tempfile::TempDir,
    h: Haushalt,
    giro: i64,
    tagesgeld: i64,
}

fn probe() -> Probe {
    let dir = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&dir.path().join("t.hhb"), "erfunden-123", "Probe").unwrap();
    crate::einstellungen::setzen(&h, kategorien::haendler::EINSTELLUNG, "nein").unwrap();
    crate::plan::festen_tag_setzen(&h, date!(2026 - 11 - 30)).unwrap();
    buchungen::person_anlegen(&h, "Tom").unwrap();
    buchungen::person_anlegen(&h, "Lena").unwrap();
    let konto = |name: &str, art: KontoArt, besitzer: &str| {
        buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name,
                bank: "Testbank",
                art,
                besitzer,
                zugang: Zugang::VonHand,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 09 - 30),
                anfangssaldo: Cent::new(100_000),
            },
        )
        .unwrap()
    };
    let giro = konto("Girokonto", KontoArt::Giro, "Lena");
    let tagesgeld = konto("Tagesgeld", KontoArt::Tagesgeld, "gemeinsam");
    Probe {
        _dir: dir,
        h,
        giro,
        tagesgeld,
    }
}

fn tag(text: &str) -> Date {
    datum::lesen(text).unwrap()
}

/// Bucht wie ein Import (erfassen, dann die ganze Kette nach dem Buchen).
fn buchen(
    h: &Haushalt,
    konto: i64,
    am: &str,
    cent: i64,
    gegenpartei: &str,
    kategorie: Option<&str>,
) -> i64 {
    let id = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: tag(am),
            betrag: Cent::new(cent),
            gegenpartei,
            verwendungszweck: if cent > 0 {
                "Gutschrift Rücksendung"
            } else {
                "Bestellung"
            },
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie,
        },
    )
    .unwrap();
    buchungen::nach_dem_buchen(h, &[id]).unwrap();
    id
}

fn kat(h: &Haushalt, kennung: &str) -> i64 {
    kategorien::id_von(h, kennung).unwrap()
}

fn monat(von: Date, bis: Date) -> Filter {
    Filter::zeitraum(von, bis)
}

fn november() -> Filter {
    monat(date!(2026 - 11 - 01), date!(2026 - 11 - 30))
}

fn dezember() -> Filter {
    monat(date!(2026 - 12 - 01), date!(2026 - 12 - 31))
}

/// (Einnahmen, Ausgaben) in Cent.
fn ein_aus(h: &Haushalt, f: &Filter) -> (i64, i64) {
    let (e, a) = summen::einnahmen_ausgaben(h, f).unwrap();
    (e.betrag.cent, a.betrag.cent)
}

/// Summe einer Hauptkategorie in Cent (0, wenn sie nicht vorkommt).
fn kategorie_summe(h: &Haushalt, f: &Filter, kennung: &str) -> i64 {
    let id = kat(h, kennung);
    summen::je_kategorie(h, f)
        .unwrap()
        .into_iter()
        .find(|s| s.kategorie_id == Some(id))
        .map(|s| s.kennzahl.betrag.cent)
        .unwrap_or(0)
}

fn verbunden_mit(h: &Haushalt, gutschrift: i64) -> Option<i64> {
    h.conn
        .query_row(
            "SELECT ausgabe_umsatz_id FROM erstattung WHERE gutschrift_umsatz_id = ?1",
            params![gutschrift],
            |r| r.get(0),
        )
        .ok()
}

fn antworten(h: &Haushalt, aufgabe: i64, antwort: &str) {
    aufgaben::beantworten(h, aufgabe, Some(antwort), crate::datei::Quelle::Hand).unwrap();
}

fn vorschlaege(h: &Haushalt) -> Vec<aufgaben::Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == erstattungen::ART_VORSCHLAG)
        .collect()
}

#[test]
fn vollerstattung_wird_automatisch_verbunden_und_zaehlt_netto() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -6000,
        "Modeversand Beispiel GmbH",
        Some("Persönliches › Kleidung"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "MODEVERSAND BEISPIEL",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, gut), Some(kauf));
    // Netto: Kleidung 0, Ausgaben 0, keine Einnahme.
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), 0);
    assert_eq!(ein_aus(&p.h, &november()), (0, 0));
    // Rechenweg nennt die Gutschrift.
    let (_, a) = summen::einnahmen_ausgaben(&p.h, &november()).unwrap();
    assert!(
        a.rechenweg
            .iter()
            .any(|z| z.text == "davon erstattet: Gutschrift vom 12.11.2026 zum Kauf vom 03.11.2026 (schon enthalten)"
                && z.betrag.cent == 6000),
        "{:?}",
        a.rechenweg
    );
    // Herkunft sichtbar, kein Vorschlag, keine „ohne Kategorie“.
    let d = liste::detail(&p.h, gut).unwrap();
    let e = d.erstattung.unwrap();
    assert!(e.verbunden);
    assert!(e.notiz.starts_with("automatisch verbunden"), "{}", e.notiz);
    assert_eq!(d.kategorie.wert, "Persönliches › Kleidung");
    assert!(d.kategorie_vom_kauf);
    assert!(vorschlaege(&p.h).is_empty());
    assert_eq!(kategorien::anzahl_ohne_kategorie(&p.h).unwrap(), 0);
    // Die Ausgabe zeigt „Ganz erstattet“ und netto 0,00 € mit Rechenweg.
    let k = liste::detail(&p.h, kauf).unwrap().erstattung.unwrap();
    assert_eq!(k.wert, "Ganz erstattet: 60,00 €");
    assert_eq!(k.netto.unwrap().betrag.cent, 0);
}

#[test]
fn teilerstattung_kommt_als_vorschlag_und_zaehlt_nach_bestaetigung_netto() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -8000,
        "Sportversand Beispiel",
        Some("Freizeit › Sport und Verein"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-17",
        3000,
        "Sportversand Beispiel",
        None,
    );
    assert_eq!(
        verbunden_mit(&p.h, gut),
        None,
        "Teilbetrag: nicht automatisch"
    );
    let v = vorschlaege(&p.h);
    assert_eq!(v.len(), 1);
    assert_eq!(
        v[0].titel,
        "Gutschrift 30,00 € von Sportversand Beispiel – gehört sie zum Kauf vom 05.11.?"
    );
    let kennungen: Vec<&str> = v[0].antworten.iter().map(|a| a.kennung.as_str()).collect();
    assert_eq!(kennungen, [format!("kauf:{kauf}").as_str(), "keine"]);
    // Vorher: Einnahme 30 €, Ausgaben −80 €.
    assert_eq!(ein_aus(&p.h, &november()), (3000, -8000));
    antworten(&p.h, v[0].id, &format!("kauf:{kauf}"));
    assert_eq!(verbunden_mit(&p.h, gut), Some(kauf));
    assert_eq!(ein_aus(&p.h, &november()), (0, -5000));
    assert_eq!(kategorie_summe(&p.h, &november(), "freizeit"), -5000);
    let k = liste::detail(&p.h, kauf).unwrap().erstattung.unwrap();
    assert_eq!(k.wert, "Teilweise erstattet: 30,00 € von 80,00 €");
    assert_eq!(k.zeilen[0].herkunft, "Vorschlag bestätigt");
}

#[test]
fn zwei_gutschriften_zu_einer_ausgabe_und_ueberschreitung_wird_verweigert() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -8000,
        "Sportversand Beispiel",
        Some("Freizeit"),
    );
    let g1 = buchen(
        &p.h,
        p.giro,
        "2026-11-10",
        3000,
        "Sportversand Beispiel",
        None,
    );
    let g2 = buchen(
        &p.h,
        p.giro,
        "2026-11-20",
        5000,
        "Sportversand Beispiel",
        None,
    );
    let g3 = buchen(
        &p.h,
        p.giro,
        "2026-11-25",
        1000,
        "Sportversand Beispiel",
        None,
    );
    erstattungen::verbinden(&p.h, g1, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    erstattungen::verbinden(&p.h, g2, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(kategorie_summe(&p.h, &november(), "freizeit"), 0);
    let fehler =
        erstattungen::verbinden(&p.h, g3, kauf, None, ErstattungHerkunft::VonHand).unwrap_err();
    assert_eq!(
        fehler.to_string(),
        "Zusammen 90,00 € Gutschriften wären mehr als der Kauf vom 05.11.2026 (80,00 €). Gehört die Gutschrift vielleicht zu einem anderen Kauf?"
    );
    assert_eq!(verbunden_mit(&p.h, g3), None);
    // Die dritte bleibt eine Einnahme; ein Vorschlag für sie gibt es nicht (kein Rest mehr).
    assert_eq!(ein_aus(&p.h, &november()), (1000, 0));
    let k = liste::detail(&p.h, kauf).unwrap().erstattung.unwrap();
    assert_eq!(k.zeilen.len(), 2);
    assert_eq!(k.wert, "Ganz erstattet: 80,00 €");
}

#[test]
fn gutschrift_im_folgemonat_zaehlt_im_monat_der_gutschrift() {
    let p = probe();
    // Kauf am letzten Tag des Monats, Gutschrift am ersten des nächsten.
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-30",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches › Kleidung"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-12-01",
        6000,
        "Modeversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, gut), Some(kauf));
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), -6000);
    assert_eq!(ein_aus(&p.h, &november()), (0, -6000));
    assert_eq!(kategorie_summe(&p.h, &dezember(), "persoenliches"), 6000);
    assert_eq!(ein_aus(&p.h, &dezember()), (0, 6000));
}

#[test]
fn gutschrift_im_folgejahr_auswertung_und_vorjahr() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-12-20",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches › Kleidung"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2027-01-08",
        6000,
        "Modeversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, gut), Some(kauf));
    let heute = date!(2027 - 01 - 31);
    let mut a = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Kategorie);
    a.zeitraum = "2027".into();
    a.vorjahr = true;
    let e = auswertung::rechnen(&p.h, heute, &a).unwrap();
    // 2027: nur die Gutschrift, sie senkt die Ausgaben (netto +60,00 €), keine Einnahme.
    assert_eq!(e.summe.as_ref().unwrap().betrag.cent, 6000);
    let vorjahr = e.vorjahr.as_ref().unwrap();
    assert!(
        vorjahr.summen.iter().any(|k| k.betrag.cent == -6000),
        "{:?}",
        vorjahr.summen
    );
    let mut ein = Abfrage::neu(Kennzahl::Einnahmen, Gruppe::Gesamt);
    ein.zeitraum = "2027".into();
    let e = auswertung::rechnen(&p.h, heute, &ein).unwrap();
    assert!(e.summe.as_ref().is_none_or(|s| s.betrag.cent == 0));
    // Gleiche Zahl wie in den Summen der Buchungen.
    let jahr = monat(date!(2027 - 01 - 01), date!(2027 - 12 - 31));
    assert_eq!(ein_aus(&p.h, &jahr), (0, 6000));
}

#[test]
fn ausschluesse_umbuchung_gehalt_forderung_betrieb() {
    let p = probe();
    // Umbuchung zwischen eigenen Konten: nie Gutschrift.
    let ab = buchen(&p.h, p.giro, "2026-11-02", -5000, "Tagesgeld", None);
    let an = buchen(&p.h, p.tagesgeld, "2026-11-02", 5000, "Girokonto", None);
    if liste::detail(&p.h, an).unwrap().umbuchung.is_none() {
        umbuchungen::verbinden(&p.h, ab, an).unwrap();
    }
    let f = erstattungen::verbinden(&p.h, an, ab, None, ErstattungHerkunft::VonHand).unwrap_err();
    assert_eq!(
        f.to_string(),
        "Umbuchungen zwischen eigenen Konten sind keine Erstattung."
    );

    // Gehalt derselben Firma, bei der auch gekauft wurde: kein Vorschlag, kein Verbinden.
    let kantine = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -4000,
        "Muster GmbH",
        Some("Lebensmittel"),
    );
    let gehalt = buchen(
        &p.h,
        p.giro,
        "2026-11-27",
        4000,
        "Muster GmbH",
        Some("Gehalt"),
    );
    assert_eq!(verbunden_mit(&p.h, gehalt), None);
    assert!(vorschlaege(&p.h).is_empty());
    assert!(
        erstattungen::verbinden(&p.h, gehalt, kantine, None, ErstattungHerkunft::VonHand).is_err()
    );

    // Eingang einer offenen Erstattung unter Verträge: die Forderung geht vor.
    crate::vertraege::forderungen::anlegen(
        &p.h,
        &crate::vertraege::forderungen::NeueForderung {
            name: "Rücksendung Jacke".into(),
            gegenpartei: "Jackenhaus Beispiel".into(),
            betrag: Cent::new(7000),
            konto_id: None,
            vertrag_id: None,
            entstanden: tag("2026-11-01"),
            faellig: None,
            suchtext: String::new(),
            notiz: String::new(),
        },
    )
    .unwrap();
    let jacke = buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -7000,
        "Jackenhaus Beispiel",
        Some("Persönliches"),
    );
    let rueck = buchen(
        &p.h,
        p.giro,
        "2026-11-15",
        7000,
        "Jackenhaus Beispiel",
        None,
    );
    assert_eq!(
        verbunden_mit(&p.h, rueck),
        None,
        "die Forderung hat den Eingang"
    );
    let f =
        erstattungen::verbinden(&p.h, rueck, jacke, None, ErstattungHerkunft::VonHand).unwrap_err();
    assert!(f.to_string().contains("Rücksendung Jacke"), "{f}");

    // Buchungen eines Betriebs werden nicht verbunden (die EÜR bleibt unverändert).
    let werkzeug = buchen(
        &p.h,
        p.giro,
        "2026-11-06",
        -2000,
        "Werkzeug Beispiel",
        Some("Sonstiges"),
    );
    p.h.conn
        .execute(
            "INSERT INTO steuer_zuordnung(umsatz_id, ziel, ziel_id, betrag_cent, jahr, erstellt)
             VALUES (?1, 'betrieb', 1, 2000, 2026, '2026-11-06')",
            params![werkzeug],
        )
        .unwrap();
    let w_gut = buchen(&p.h, p.giro, "2026-11-16", 2000, "Werkzeug Beispiel", None);
    assert_eq!(verbunden_mit(&p.h, w_gut), None);
    assert!(
        erstattungen::verbinden(&p.h, w_gut, werkzeug, None, ErstattungHerkunft::VonHand).is_err()
    );
    assert!(vorschlaege(&p.h).is_empty());
}

#[test]
fn automatik_nur_bei_eindeutigkeit_und_abschaltbar() {
    let p = probe();
    // Zwei Käufe gleichen Betrags beim selben Händler: Vorschlag mit beiden, nichts automatisch.
    let k1 = buchen(
        &p.h,
        p.giro,
        "2026-11-09",
        -2500,
        "Buchversand Beispiel",
        Some("Freizeit"),
    );
    let k2 = buchen(
        &p.h,
        p.giro,
        "2026-11-13",
        -2500,
        "Buchversand Beispiel",
        Some("Freizeit"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-23",
        2500,
        "Buchversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, gut), None);
    let v = vorschlaege(&p.h);
    assert_eq!(v.len(), 1);
    assert_eq!(
        v[0].titel,
        "Gutschrift 25,00 € von Buchversand Beispiel – zu welchem Kauf gehört sie?"
    );
    let antworten: Vec<(&str, &str)> = v[0]
        .antworten
        .iter()
        .map(|a| (a.kennung.as_str(), a.text.as_str()))
        .collect();
    let (a1, a2) = (format!("kauf:{k2}"), format!("kauf:{k1}"));
    assert_eq!(
        antworten,
        [
            (a1.as_str(), "Kauf vom 13.11."),
            (a2.as_str(), "Kauf vom 09.11."),
            ("keine", "Keine Erstattung")
        ]
    );
    // Abgeschaltet: auch ein eindeutiges Paar wird nur vorgeschlagen.
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches"),
    );
    let g2 = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "Modeversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, g2), None);
    assert_eq!(vorschlaege(&p.h).len(), 2);
}

#[test]
fn frist_gilt_bis_einschliesslich_und_andere_gegenpartei_passt_nicht() {
    let p = probe();
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_FRIST, "10").unwrap();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-02",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches"),
    );
    // Genau 10 Tage später: zählt noch.
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "Modeversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, gut), Some(kauf));
    let kauf2 = buchen(
        &p.h,
        p.giro,
        "2026-11-02",
        -4000,
        "Schuhversand Beispiel",
        Some("Persönliches"),
    );
    // 11 Tage später: zu spät.
    let spaet = buchen(
        &p.h,
        p.giro,
        "2026-11-13",
        4000,
        "Schuhversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, spaet), None);
    // Andere Gegenpartei: nicht automatisch, kein Vorschlag (von Hand geht es).
    let fremd = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        4000,
        "Buchversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, fremd), None);
    assert!(vorschlaege(&p.h).is_empty());
    erstattungen::verbinden(&p.h, fremd, kauf2, None, ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(verbunden_mit(&p.h, fremd), Some(kauf2));
}

#[test]
fn abgelehnter_vorschlag_kommt_nicht_wieder_und_erneuter_import_verbindet_nicht_doppelt() {
    let p = probe();
    buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -8000,
        "Sportversand Beispiel",
        Some("Freizeit"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-17",
        3000,
        "Sportversand Beispiel",
        None,
    );
    let v = vorschlaege(&p.h);
    antworten(&p.h, v[0].id, "keine");
    assert!(vorschlaege(&p.h).is_empty());
    // Dieselbe Buchung läuft noch einmal durch (erneutes Einlesen): kein neuer Vorschlag.
    buchungen::nach_dem_buchen(&p.h, &[gut]).unwrap();
    crate::erfassen::zu_erledigen(&p.h, date!(2026 - 11 - 30)).unwrap();
    assert!(vorschlaege(&p.h).is_empty());
    assert_eq!(verbunden_mit(&p.h, gut), None);

    // Eindeutiges Paar zweimal eingelesen: eine Verbindung.
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches"),
    );
    let g2 = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "Modeversand Beispiel",
        None,
    );
    buchungen::nach_dem_buchen(&p.h, &[kauf, g2]).unwrap();
    let anzahl: i64 =
        p.h.conn
            .query_row("SELECT COUNT(*) FROM erstattung", [], |r| r.get(0))
            .unwrap();
    assert_eq!(anzahl, 1);
    // Eine doppelt eingelesene Gutschrift (zweite Zeile) findet keinen offenen Rest mehr.
    let doppelt = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "Modeversand Beispiel",
        None,
    );
    assert_eq!(verbunden_mit(&p.h, doppelt), None);
}

#[test]
fn loesen_stellt_die_vorige_rechnung_wieder_her_und_rueckgaengig_verbindet_wieder() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches › Kleidung"),
    );
    // Ohne Verbindung (Automatik aus) gerechnet:
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "Modeversand Beispiel",
        None,
    );
    let vorher = (
        ein_aus(&p.h, &november()),
        kategorie_summe(&p.h, &november(), "persoenliches"),
    );
    assert_eq!(vorher, ((6000, -6000), -6000));
    erstattungen::verbinden(&p.h, gut, kauf, None, ErstattungHerkunft::Automatisch).unwrap();
    assert!(
        vorschlaege(&p.h).is_empty(),
        "der Vorschlag hat sich erledigt"
    );
    assert_eq!(ein_aus(&p.h, &november()), (0, 0));
    let rueckweg = erstattungen::loesen(&p.h, gut).unwrap();
    assert_eq!(rueckweg.herkunft, ErstattungHerkunft::Automatisch);
    let nachher = (
        ein_aus(&p.h, &november()),
        kategorie_summe(&p.h, &november(), "persoenliches"),
    );
    assert_eq!(nachher, vorher);
    // Gelöst: kommt beim nächsten Lauf nicht wieder.
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "ja").unwrap();
    buchungen::nach_dem_buchen(&p.h, &[gut]).unwrap();
    assert_eq!(verbunden_mit(&p.h, gut), None);
    // „Rückgängig“ verbindet wie vorher.
    erstattungen::zuruecknehmen(&p.h, gut, &rueckweg).unwrap();
    assert_eq!(verbunden_mit(&p.h, gut), Some(kauf));
    assert_eq!(ein_aus(&p.h, &november()), (0, 0));
}

#[test]
fn aufgeteilte_ausgabe_groesster_teil_waehlbar_und_teil_nicht_ueberschreiten() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-11",
        -10000,
        "Kaufhaus Beispiel",
        None,
    );
    aufteilen::aufteilen(
        &p.h,
        kauf,
        &[
            aufteilen::TeilEingabe {
                betrag: Cent::new(7000),
                kategorie_id: Some(kat(&p.h, "persoenliches.kleidung")),
                person_id: None,
                notiz: "Jacke".into(),
            },
            aufteilen::TeilEingabe {
                betrag: Cent::new(3000),
                kategorie_id: Some(kat(&p.h, "haushalt")),
                person_id: None,
                notiz: "Töpfe".into(),
            },
        ],
    )
    .unwrap();
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let gut = buchen(&p.h, p.giro, "2026-11-20", 3000, "Kaufhaus Beispiel", None);
    // Standard: der größte Teil (Kleidung).
    erstattungen::verbinden(&p.h, gut, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), -4000);
    assert_eq!(kategorie_summe(&p.h, &november(), "haushalt"), -3000);
    // Im Dialog: den anderen Teil wählen.
    let d = liste::detail(&p.h, gut).unwrap().erstattung.unwrap();
    assert_eq!(d.kandidaten.len(), 1);
    let toepfe = d.kandidaten[0].teil_id;
    assert!(
        d.kandidaten[0].text.contains("Teil: Töpfe"),
        "{}",
        d.kandidaten[0].text
    );
    erstattungen::verbinden(&p.h, gut, kauf, toepfe, ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), -7000);
    assert_eq!(kategorie_summe(&p.h, &november(), "haushalt"), 0);
    // Mehr als der Teil: verweigert.
    let noch = buchen(&p.h, p.giro, "2026-11-21", 1000, "Kaufhaus Beispiel", None);
    let f =
        erstattungen::verbinden(&p.h, noch, kauf, toepfe, ErstattungHerkunft::VonHand).unwrap_err();
    assert!(f.to_string().contains("mehr als dieser Teil"), "{f}");
}

#[test]
fn budget_rechnet_netto() {
    use crate::plan::{Art, NeuerPlanposten, Richtung, posten_anlegen, posten_laden};
    let p = probe();
    let budget = posten_anlegen(
        &p.h,
        &NeuerPlanposten {
            art: Art::Budget,
            kategorie_id: Some(kat(&p.h, "persoenliches")),
            ..NeuerPlanposten::monatlich(
                "Kleidung",
                p.giro,
                Richtung::Ausgabe,
                Cent::new(20000),
                31,
                date!(2026 - 10 - 01),
            )
        },
    )
    .unwrap();
    buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches › Kleidung"),
    );
    buchen(
        &p.h,
        p.giro,
        "2026-11-04",
        -2000,
        "Schuhversand Beispiel",
        Some("Persönliches › Kleidung"),
    );
    buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "Modeversand Beispiel",
        None,
    );
    let pp = posten_laden(&p.h, budget).unwrap();
    let ist = crate::plan::abgleich::budget_ist(
        &p.h,
        &pp,
        crate::plan::kalender::Monat::lesen("2026-11").unwrap(),
    )
    .unwrap();
    assert_eq!(ist.ist, Cent::new(2000));
}

#[test]
fn gegenstand_unter_besitz_gilt_als_zurueckgegeben() {
    let p = probe();
    let kauf_id = crate::besitz::kauf_anlegen(
        &p.h,
        &crate::besitz::NeuerKauf {
            name: "Stabmixer".into(),
            haendler: "Haushaltsversand Beispiel".into(),
            kaufdatum: Some(tag("2026-11-06")),
            lieferdatum: Some(tag("2026-11-07")),
            preis: Some(Cent::new(5000)),
            online: true,
            betrieb: false,
            seriennummer: String::new(),
            garantie_monate: None,
            notiz: String::new(),
            positionen: vec![],
            zahlung: None,
        },
        crate::datei::Quelle::Hand,
    )
    .unwrap();
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let zahlung = buchen(
        &p.h,
        p.giro,
        "2026-11-06",
        -5000,
        "Haushaltsversand Beispiel",
        Some("Haushalt"),
    );
    let kauf = crate::besitz::kauf_laden(&p.h, kauf_id).unwrap();
    assert_eq!(kauf.umsatz_id, Some(zahlung), "Zahlung selbst gefunden");
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-18",
        5000,
        "Haushaltsversand Beispiel",
        None,
    );
    erstattungen::verbinden(&p.h, gut, zahlung, None, ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(
        crate::besitz::kauf_laden(&p.h, kauf_id)
            .unwrap()
            .rueckgabe
            .as_deref(),
        Some("zurueckgegeben")
    );
    assert_eq!(
        erstattungen::vermerk_fuer_zahlung(&p.h, zahlung)
            .unwrap()
            .as_deref(),
        Some("ganz erstattet: 50,00 € (Gutschrift vom 18.11.2026)")
    );
    erstattungen::loesen(&p.h, gut).unwrap();
    assert_eq!(
        crate::besitz::kauf_laden(&p.h, kauf_id).unwrap().rueckgabe,
        None
    );
}

#[test]
fn buchungsliste_filter_und_zeichen() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -8000,
        "Sportversand Beispiel",
        Some("Freizeit"),
    );
    let teil = buchen(
        &p.h,
        p.giro,
        "2026-11-17",
        3000,
        "Sportversand Beispiel",
        None,
    );
    erstattungen::verbinden(&p.h, teil, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    let offen = buchen(&p.h, p.giro, "2026-11-20", 1500, "Versand Beispiel", None);
    p.h.conn
        .execute(
            "UPDATE umsatz SET verwendungszweck = 'Retoure 4711' WHERE id = ?1",
            params![offen],
        )
        .unwrap();
    buchen(
        &p.h,
        p.giro,
        "2026-11-21",
        -1000,
        "Bäckerei Beispiel",
        Some("Lebensmittel"),
    );
    let a = |erstattung: &str| {
        liste::ansicht(
            &p.h,
            date!(2026 - 11 - 30),
            &Anfrage {
                monat: Some("2026-11".into()),
                erstattung: erstattung.into(),
                ..Default::default()
            },
        )
        .unwrap()
    };
    let alle = a("");
    assert_eq!(
        alle.erstattung_marken[&kauf.to_string()].kurz,
        "teils erstattet"
    );
    assert_eq!(alle.erstattung_marken[&teil.to_string()].kurz, "Erstattung");
    let zeile = alle.zeilen.iter().find(|z| z.id == teil).unwrap();
    assert_eq!(zeile.kategorie.text, "Freizeit");
    let ids = |v: &liste::BuchungenAnsicht| {
        let mut x: Vec<i64> = v.zeilen.iter().map(|z| z.id).collect();
        x.sort();
        x
    };
    assert_eq!(ids(&a("erstattet")), [kauf, teil]);
    let ohne = a("ohne_kauf");
    assert_eq!(ids(&ohne), [offen]);
    assert!(ohne.einnahmen.schluessel.ends_with("|erstattung=ohne_kauf"));
    assert!(ohne.erstattung_hinweis.is_some());
}

#[test]
fn aufgeteilte_gutschrift_zaehlt_nicht_mehr_als_erstattung() {
    let p = probe();
    buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        6000,
        "Modeversand Beispiel",
        None,
    );
    assert!(verbunden_mit(&p.h, gut).is_some());
    aufteilen::aufteilen(
        &p.h,
        gut,
        &[
            aufteilen::TeilEingabe {
                betrag: Cent::new(3000),
                kategorie_id: None,
                person_id: None,
                notiz: String::new(),
            },
            aufteilen::TeilEingabe {
                betrag: Cent::new(3000),
                kategorie_id: None,
                person_id: None,
                notiz: String::new(),
            },
        ],
    )
    .unwrap();
    // Keine doppelte Wirkung: die Gutschrift zählt nur noch über ihre Teile (als Einnahme).
    assert_eq!(ein_aus(&p.h, &november()), (6000, -6000));
    let e = liste::detail(&p.h, gut).unwrap().erstattung.unwrap();
    assert!(e.hinweis.is_some());
    assert!(e.wert.ends_with("zählt nicht"), "{}", e.wert);
    erstattungen::loesen(&p.h, gut).unwrap();
}

// ── Schritt 9 · Review 5 ────────────────────────────────────────────────────

fn zwei_teile(h: &Haushalt, kauf: i64, a: i64, b: i64) {
    aufteilen::aufteilen(
        h,
        kauf,
        &[
            aufteilen::TeilEingabe {
                betrag: Cent::new(a),
                kategorie_id: Some(kat(h, "persoenliches.kleidung")),
                person_id: None,
                notiz: "Jacke".into(),
            },
            aufteilen::TeilEingabe {
                betrag: Cent::new(b),
                kategorie_id: Some(kat(h, "haushalt")),
                person_id: None,
                notiz: "Töpfe".into(),
            },
        ],
    )
    .unwrap();
}

#[test]
fn volle_erstattung_eines_aufgeteilten_kaufs_verteilt_sich_auf_die_teile() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-11",
        -10000,
        "Kaufhaus Beispiel",
        None,
    );
    zwei_teile(&p.h, kauf, 7000, 3000);
    // Alles zurück: größer als jeder einzelne Teil. Das Einlesen darf daran nicht scheitern –
    // die Gutschrift wird automatisch verbunden und verteilt sich 70,00 € / 30,00 €.
    let gut = buchen(&p.h, p.giro, "2026-11-20", 10000, "Kaufhaus Beispiel", None);
    assert_eq!(verbunden_mit(&p.h, gut), Some(kauf));
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), 0);
    assert_eq!(kategorie_summe(&p.h, &november(), "haushalt"), 0);
    assert_eq!(ein_aus(&p.h, &november()), (0, 0));
    let d = liste::detail(&p.h, gut).unwrap().erstattung.unwrap();
    assert!(d.notiz.contains("anteilig"), "{}", d.notiz);
    // Kauf: ganz erstattet, netto 0.
    let k = liste::detail(&p.h, kauf).unwrap().erstattung.unwrap();
    assert_eq!(k.wert, "Ganz erstattet: 100,00 €");
    assert_eq!(k.netto.unwrap().betrag.cent, 0);
    assert_eq!(k.zeilen.len(), 1);
}

#[test]
fn anteilige_verteilung_ist_centgenau() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-11",
        -10000,
        "Kaufhaus Beispiel",
        None,
    );
    // Drei ungleiche Teile: 33,33 € / 33,33 € / 33,34 € – Gutschrift 50,01 € ist größer als jeder.
    aufteilen::aufteilen(
        &p.h,
        kauf,
        &[
            aufteilen::TeilEingabe {
                betrag: Cent::new(3333),
                kategorie_id: Some(kat(&p.h, "persoenliches.kleidung")),
                person_id: None,
                notiz: String::new(),
            },
            aufteilen::TeilEingabe {
                betrag: Cent::new(3333),
                kategorie_id: Some(kat(&p.h, "haushalt")),
                person_id: None,
                notiz: String::new(),
            },
            aufteilen::TeilEingabe {
                betrag: Cent::new(3334),
                kategorie_id: Some(kat(&p.h, "freizeit")),
                person_id: None,
                notiz: String::new(),
            },
        ],
    )
    .unwrap();
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let gut = buchen(&p.h, p.giro, "2026-11-20", 5001, "Kaufhaus Beispiel", None);
    erstattungen::verbinden(&p.h, gut, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    let k = kategorie_summe(&p.h, &november(), "persoenliches") + 3333;
    let h = kategorie_summe(&p.h, &november(), "haushalt") + 3333;
    let f = kategorie_summe(&p.h, &november(), "freizeit") + 3334;
    // Die Anteile ergeben genau die Gutschrift, keiner übersteigt seinen Teil.
    assert_eq!(k + h + f, 5001, "{k} {h} {f}");
    assert!(
        (1666..=1668).contains(&k) && (1666..=1668).contains(&h),
        "{k} {h} {f}"
    );
    assert!(f <= 3334 && k <= 3333 && h <= 3333);
    assert_eq!(ein_aus(&p.h, &november()), (0, -4999));
}

#[test]
fn zweite_teilgutschrift_nimmt_den_teil_in_den_sie_noch_passt() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-11",
        -10000,
        "Kaufhaus Beispiel",
        None,
    );
    zwei_teile(&p.h, kauf, 7000, 3000);
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let eins = buchen(&p.h, p.giro, "2026-11-20", 5000, "Kaufhaus Beispiel", None);
    let zwei = buchen(&p.h, p.giro, "2026-11-21", 2500, "Kaufhaus Beispiel", None);
    erstattungen::verbinden(&p.h, eins, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    // Im größten Teil (70,00 €) sind nur noch 20,00 € frei: Die zweite zählt im anderen Teil.
    erstattungen::verbinden(&p.h, zwei, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), -2000);
    assert_eq!(kategorie_summe(&p.h, &november(), "haushalt"), -500);
}

#[test]
fn budget_zaehlt_teile_aufgeteilter_kaeufe_und_ihre_gutschriften() {
    use crate::plan::kalender::Monat;
    use crate::plan::{Art, NeuerPlanposten, Richtung, abgleich, posten_anlegen, posten_laden};
    let p = probe();
    let budget = posten_anlegen(
        &p.h,
        &NeuerPlanposten {
            art: Art::Budget,
            kategorie_id: Some(kat(&p.h, "persoenliches")),
            ..NeuerPlanposten::monatlich(
                "Kleidung",
                p.giro,
                Richtung::Ausgabe,
                Cent::new(20000),
                31,
                date!(2026 - 10 - 01),
            )
        },
    )
    .unwrap();
    let nov = Monat::lesen("2026-11").unwrap();
    let ist = |h: &Haushalt| {
        let pp = posten_laden(h, budget).unwrap();
        abgleich::budget_ist(h, &pp, nov).unwrap().ist.als_cent()
    };
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-11",
        -10000,
        "Kaufhaus Beispiel",
        None,
    );
    zwei_teile(&p.h, kauf, 7000, 3000);
    // Nur der Teil „Kleidung“ (70,00 €) belastet das Budget – wie in der Summe der Kategorie.
    assert_eq!(ist(&p.h), 7000);
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), -7000);
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    // Gutschrift in den Teil „Töpfe“ (Haushalt): Das Kleidungs-Budget ändert sich nicht.
    let toepfe = aufteilen::teile(&p.h, kauf).unwrap()[1].id;
    let g1 = buchen(&p.h, p.giro, "2026-11-20", 1000, "Kaufhaus Beispiel", None);
    erstattungen::verbinden(&p.h, g1, kauf, Some(toepfe), ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(ist(&p.h), 7000);
    // Gutschrift in den Teil „Jacke“: senkt das Budget.
    let g2 = buchen(&p.h, p.giro, "2026-11-21", 2000, "Kaufhaus Beispiel", None);
    erstattungen::verbinden(&p.h, g2, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    assert_eq!(ist(&p.h), 5000);
    assert_eq!(kategorie_summe(&p.h, &november(), "persoenliches"), -5000);
    // „Nicht im Plan“ als Liste: nur der Teil Haushalt (−30,00 € + 10,00 €) steht dort.
    let a = liste::ansicht(
        &p.h,
        date!(2026 - 11 - 30),
        &Anfrage {
            monat: Some("2026-11".into()),
            plan: "ohne".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(a.einnahmen.betrag.cent + a.ausgaben.betrag.cent, -2000);
    let blatt = crate::plan::blatt::monatsblatt(&p.h, nov, date!(2026 - 11 - 30)).unwrap();
    assert_eq!(blatt.ungeplant.betrag.cent, -2000);
}

#[test]
fn gutschrift_zu_einem_kauf_der_einen_festen_posten_erfuellt_senkt_kein_budget() {
    use crate::plan::kalender::Monat;
    use crate::plan::{Art, NeuerPlanposten, Richtung, abgleich, posten_anlegen, posten_laden};
    let p = probe();
    let kleidung = Some(kat(&p.h, "persoenliches"));
    let budget = posten_anlegen(
        &p.h,
        &NeuerPlanposten {
            art: Art::Budget,
            kategorie_id: kleidung,
            ..NeuerPlanposten::monatlich(
                "Kleidung",
                p.giro,
                Richtung::Ausgabe,
                Cent::new(20000),
                31,
                date!(2026 - 10 - 01),
            )
        },
    )
    .unwrap();
    let fest = posten_anlegen(
        &p.h,
        &NeuerPlanposten::monatlich(
            "Winterjacke",
            p.giro,
            Richtung::Ausgabe,
            Cent::new(6000),
            3,
            date!(2026 - 10 - 01),
        ),
    )
    .unwrap();
    let nov = Monat::lesen("2026-11").unwrap();
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-03",
        -6000,
        "Modeversand Beispiel",
        Some("Persönliches › Kleidung"),
    );
    abgleich::zuordnen(&p.h, fest, nov, kauf).unwrap();
    let pp = posten_laden(&p.h, budget).unwrap();
    assert_eq!(abgleich::budget_ist(&p.h, &pp, nov).unwrap().anzahl, 0);
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        2000,
        "Modeversand Beispiel",
        None,
    );
    erstattungen::verbinden(&p.h, gut, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    // Der Kauf hat das Budget nie belastet – seine Gutschrift entlastet es auch nicht.
    let ist = abgleich::budget_ist(&p.h, &pp, nov).unwrap();
    assert_eq!((ist.ist.als_cent(), ist.anzahl), (0, 0));
}

/// Bucht mit eigenem Verwendungszweck (der Zweck steht vor der Kette nach dem Buchen fest).
fn buchen_mit_zweck(h: &Haushalt, konto: i64, am: &str, cent: i64, gp: &str, zweck: &str) -> i64 {
    let id = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: tag(am),
            betrag: Cent::new(cent),
            gegenpartei: gp,
            verwendungszweck: zweck,
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap();
    buchungen::nach_dem_buchen(h, &[id]).unwrap();
    id
}

#[test]
fn zahlungsdienst_ist_keine_gleiche_gegenpartei_und_verbindet_nie_automatisch() {
    let p = probe();
    let dienst = "PayPal Europe S.a.r.l. et Cie S.C.A";
    // Ein Einkauf über den Zahlungsdienst und ein gleich hoher Eingang von jemand anderem über
    // denselben Dienst: weder verbunden noch vorgeschlagen.
    let kauf = buchen_mit_zweck(
        &p.h,
        p.giro,
        "2026-11-03",
        -5000,
        dienst,
        "PP.1234.PP . Sportversand Beispiel, Ihr Einkauf bei Sportversand Beispiel",
    );
    let fremd = buchen_mit_zweck(
        &p.h,
        p.giro,
        "2026-11-10",
        5000,
        dienst,
        "PP.5678.PP . Anna Muster hat Ihnen Geld gesendet",
    );
    assert_eq!(verbunden_mit(&p.h, fremd), None);
    assert!(vorschlaege(&p.h).is_empty());
    // Nennt die Gutschrift denselben Händler, kommt ein Vorschlag – aber auch bei gleichem
    // Betrag keine Automatik.
    let gut = buchen_mit_zweck(
        &p.h,
        p.giro,
        "2026-11-12",
        5000,
        dienst,
        "PP.1234.PP . Sportversand Beispiel, Ihre Rückzahlung von Sportversand Beispiel",
    );
    assert_eq!(verbunden_mit(&p.h, gut), None);
    let v = vorschlaege(&p.h);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].bezug.as_ref().unwrap().id, gut);
    // Im Dialog bleibt der Kauf für den fremden Eingang unter „Weitere Ausgaben“ wählbar.
    let d = liste::detail(&p.h, fremd).unwrap().erstattung.unwrap();
    assert!(
        d.kandidaten
            .iter()
            .any(|k| k.ausgabe_id == kauf && !k.passend)
    );
}

#[test]
fn schlagwort_des_kaufs_gilt_fuer_die_gutschrift() {
    let p = probe();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -8000,
        "Sportversand Beispiel",
        Some("Freizeit"),
    );
    crate::schlagwoerter::setzen(&p.h, kauf, &["Urlaub 2026".to_string()], &[]).unwrap();
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-17",
        3000,
        "Sportversand Beispiel",
        None,
    );
    erstattungen::verbinden(&p.h, gut, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    let sw = crate::schlagwoerter::alle(&p.h).unwrap()[0].id;
    let a = |schlagwort: &str| {
        liste::ansicht(
            &p.h,
            date!(2026 - 11 - 30),
            &Anfrage {
                monat: Some("2026-11".into()),
                schlagwort: schlagwort.into(),
                ..Default::default()
            },
        )
        .unwrap()
    };
    // Mit dem Schlagwort: Kauf und Gutschrift, netto −50,00 €.
    let mit = a(&sw.to_string());
    assert_eq!(mit.zeilen.len(), 2);
    assert_eq!(mit.ausgaben.betrag.cent, -5000);
    // „ohne Schlagwort“: nichts – die Gutschrift steht nicht als Minus-Ausgabe für sich.
    let ohne = a("ohne");
    assert_eq!(ohne.zeilen.len(), 0);
    assert_eq!(ohne.ausgaben.betrag.cent, 0);
    // Auswertung „Ausgaben nach Schlagwort“: dieselbe Zahl.
    let mut abfrage = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Schlagwort);
    abfrage.zeitraum = "2026-11".into();
    let aus = auswertung::rechnen(&p.h, date!(2026 - 11 - 30), &abfrage).unwrap();
    let text = serde_json::to_string(&aus).unwrap();
    assert!(text.contains("−50,00 €"), "{text}");
    assert!(!text.contains("−80,00 €"), "{text}");
}

#[test]
fn entfernte_buchung_nimmt_ihre_verbindung_mit() {
    let p = probe();
    crate::einstellungen::setzen(&p.h, erstattungen::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    let kauf = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -8000,
        "Sportversand Beispiel",
        Some("Freizeit"),
    );
    let gut = buchen(
        &p.h,
        p.giro,
        "2026-11-17",
        3000,
        "Sportversand Beispiel",
        None,
    );
    erstattungen::verbinden(&p.h, gut, kauf, None, ErstattungHerkunft::VonHand).unwrap();
    // Die Gutschrift war nur vorgemerkt und entfällt: Die Verbindung verschwindet mit ihr, und
    // eine neue Buchung (die dieselbe Kennung bekommen kann) erbt sie nicht.
    buchungen::umsatz_entfernen(&p.h, gut).unwrap();
    let n: i64 =
        p.h.conn
            .query_row("SELECT COUNT(*) FROM erstattung", [], |r| r.get(0))
            .unwrap();
    assert_eq!(n, 0);
    let neu = buchungen::umsatz_erfassen(
        &p.h,
        &NeuerUmsatz {
            konto_id: p.giro,
            datum: tag("2026-11-25"),
            betrag: Cent::new(99_900),
            gegenpartei: "Beispiel AG",
            verwendungszweck: "Gehalt",
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap();
    assert_eq!(verbunden_mit(&p.h, neu), None);
    assert_eq!(ein_aus(&p.h, &november()), (99_900, -8000));
}
