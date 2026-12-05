//! Schritt 8 · S: Schlagwörter, „Nicht im Plan“ als Liste, Vorjahresvergleich und Export.
//! Nur erfundene Daten (kleiner Testhaushalt und Beispielhaushalt „Tom und Lena“).
//!
//! Randfälle gezielt: Schlagwort an der ganzen Buchung und an einem Teil, Umbuchungen zählen nie,
//! Monatswechsel (31.10./01.11.) und Schaltjahr im Vorjahr, Stichtag heute (30.11.) eingeschlossen.

use kern::auswertung::{self, Abfrage, Gruppe, Kennzahl, export, rechnen::AuswertungErgebnis};
use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::datum::Tag;
use kern::kategorien::{aufteilen, liste, umbuchungen};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
use kern::{Cent, Haushalt, beispiel, schlagwoerter};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

struct Probe {
    _ordner: tempfile::TempDir,
    h: Haushalt,
    gem: i64,
    tg: i64,
}

fn buchen(h: &Haushalt, konto: i64, tag: Tag, cent: i64, gegenpartei: &str, kat: &str) -> i64 {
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
            kategorie: (!kat.is_empty()).then_some(kat),
        },
    )
    .unwrap();
    buchungen::nach_dem_buchen(h, &[id]).unwrap();
    id
}

/// Zwei Konten, die schon am 31.12.2023 beginnen – so gibt es ein Vorjahr (auch ein Schaltjahr).
fn haushalt() -> Probe {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    let konto = |name: &str, art: KontoArt| {
        buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name,
                bank: "Testbank",
                art,
                besitzer: "gemeinsam",
                zugang: Zugang::VonHand,
                haushaltskonto: true,
                anfangsdatum: date!(2023 - 12 - 31),
                anfangssaldo: Cent::new(500_000),
            },
        )
        .unwrap()
    };
    let gem = konto("Gemeinschaftskonto", KontoArt::Giro);
    let tg = konto("Tagesgeld", KontoArt::Tagesgeld);
    Probe {
        _ordner: ordner,
        h,
        gem,
        tg,
    }
}

fn namen(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn ausgaben(h: &Haushalt, gruppe: Gruppe, zeitraum: &str, sw: &[&str]) -> AuswertungErgebnis {
    let mut a = Abfrage::neu(Kennzahl::Ausgaben, gruppe);
    a.zeitraum = zeitraum.into();
    a.schlagwoerter = namen(sw);
    auswertung::rechnen(h, HEUTE, &a).unwrap()
}

fn wert<'a>(e: &'a AuswertungErgebnis, spalte_text: &str) -> &'a auswertung::rechnen::Wert {
    let i = e
        .spalten
        .iter()
        .position(|s| s.text == spalte_text)
        .unwrap_or_else(|| panic!("Spalte {spalte_text} fehlt"));
    e.reihen[0].werte[i].as_ref().unwrap()
}

#[test]
fn schlagwort_an_buchung_und_an_einem_teil() {
    let p = haushalt();
    let h = &p.h;
    let hotel = buchen(h, p.gem, date!(2026 - 10 - 05), -40_000, "Hotel am See", "");
    let markt = buchen(h, p.gem, date!(2026 - 10 - 06), -10_000, "Supermarkt", "");
    // Der Einkauf wird aufgeteilt: 30 € Urlaubsproviant, 70 € Haushalt.
    let lebensmittel = kern::kategorien::id_von(h, "lebensmittel").unwrap();
    aufteilen::aufteilen(
        h,
        markt,
        &[
            aufteilen::TeilEingabe {
                betrag: Cent::new(3_000),
                kategorie_id: Some(lebensmittel),
                person_id: None,
                notiz: String::new(),
            },
            aufteilen::TeilEingabe {
                betrag: Cent::new(7_000),
                kategorie_id: Some(lebensmittel),
                person_id: None,
                notiz: String::new(),
            },
        ],
    )
    .unwrap();
    schlagwoerter::setzen(h, hotel, &namen(&["Urlaub 2026"]), &[]).unwrap();
    let meldung =
        schlagwoerter::setzen(h, markt, &[], &[namen(&["urlaub 2026"]), Vec::new()]).unwrap();
    assert!(meldung.contains("Urlaub 2026"), "{meldung}");
    // Groß/klein egal: dasselbe Schlagwort, zwei Buchungen.
    let alle = schlagwoerter::alle(h).unwrap();
    assert_eq!(alle.len(), 1);
    assert_eq!((alle[0].name.as_str(), alle[0].anzahl), ("Urlaub 2026", 2));
    let an = schlagwoerter::an_buchung(h, markt).unwrap();
    assert_eq!(an.teile, vec![namen(&["Urlaub 2026"]), Vec::new()]);

    // Auswertung: Nur der Teil zählt (30 €), nicht der ganze Einkauf.
    let e = ausgaben(h, Gruppe::Schlagwort, "2026-10", &[]);
    assert_eq!(wert(&e, "Urlaub 2026").kennzahl.betrag.cent, -43_000);
    assert_eq!(wert(&e, "ohne Schlagwort").kennzahl.betrag.cent, -7_000);
    // Gleiche Zahl in Geld › Buchungen mit Filter „Schlagwort“: gleicher Name, gleicher Wert.
    let id = alle[0].id.to_string();
    let b = liste::ansicht(
        h,
        HEUTE,
        &liste::Anfrage {
            monat: Some("2026-10".into()),
            schlagwort: id.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(b.zeilen.len(), 2);
    assert_eq!(b.ausgaben.betrag.cent, -43_000);
    let gefiltert = ausgaben(h, Gruppe::Gesamt, "2026-10", &["Urlaub 2026"]);
    let s = gefiltert.summe.unwrap();
    assert_eq!(s.schluessel, b.ausgaben.schluessel);
    assert_eq!(s.betrag, b.ausgaben.betrag);
    assert_eq!(b.schlagwort_marken[&markt.to_string()], ["Urlaub 2026"]);

    // Neu aufteilen in einen Teil weniger behält Teil 1; Aufheben nimmt die Teil-Schlagwörter weg.
    aufteilen::aufheben(h, markt).unwrap();
    assert_eq!(
        schlagwoerter::an_buchung(h, markt).unwrap(),
        schlagwoerter::AnBuchung::default()
    );
    assert_eq!(schlagwoerter::alle(h).unwrap()[0].anzahl, 1);
}

#[test]
fn summen_je_schlagwort_ohne_umbuchungen() {
    let p = haushalt();
    let h = &p.h;
    let a = buchen(h, p.gem, date!(2026 - 11 - 02), -20_000, "Tagesgeld", "");
    let b = buchen(
        h,
        p.tg,
        date!(2026 - 11 - 02),
        20_000,
        "Gemeinschaftskonto",
        "",
    );
    let _ = umbuchungen::verbinden(h, a, b);
    let fest = buchen(h, p.gem, date!(2026 - 11 - 10), -12_345, "Festsaal", "");
    let deko = buchen(h, p.gem, date!(2026 - 11 - 30), -1_005, "Dekoladen", "");
    let msg = schlagwoerter::mehrfach(h, &[a, b, fest, deko], "Hochzeit", false).unwrap();
    assert_eq!(msg, "„Hochzeit“ an 4 Buchungen vergeben.");
    schlagwoerter::setzen(h, deko, &namen(&["Hochzeit", "Basteln"]), &[]).unwrap();

    let e = ausgaben(h, Gruppe::Schlagwort, "dieser_monat", &[]);
    // Die Umbuchung trägt das Schlagwort, zählt aber nie als Ausgabe; der 30.11. (heute) zählt.
    assert_eq!(wert(&e, "Hochzeit").kennzahl.betrag.cent, -13_350);
    assert_eq!(wert(&e, "Basteln").kennzahl.betrag.cent, -1_005);
    // Die Summe zählt jede Buchung einmal, auch mit zwei Schlagwörtern.
    assert_eq!(e.summe.as_ref().unwrap().betrag.cent, -13_350);
    assert!(
        e.hinweise
            .iter()
            .any(|x| x.text.contains("zählt bei jedem"))
    );
    // Der Rechenweg ergibt den Wert.
    let w = wert(&e, "Hochzeit");
    let summe: i64 = w
        .kennzahl
        .rechenweg
        .iter()
        .filter(|z| !z.text.starts_with("davon"))
        .map(|z| z.betrag.cent)
        .sum();
    assert_eq!(summe, w.kennzahl.betrag.cent);

    // Entfernen von mehreren Buchungen.
    let msg = schlagwoerter::mehrfach(h, &[fest, deko], "Basteln", true).unwrap();
    assert_eq!(msg, "„Basteln“ von 1 Buchung entfernt.");
    assert!(schlagwoerter::finden(h, "basteln").unwrap().is_none());
    assert!(schlagwoerter::mehrfach(h, &[], "X", false).is_err());

    // „Schlagwörter im Vergleich“: je Monat, eine Reihe je Schlagwort, ohne Ring/Stapel.
    let mut v = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Monat);
    v.aufteilung = Some(Gruppe::Schlagwort);
    v.zeitraum = "2026-10-01..2026-11-30".into();
    let e = auswertung::rechnen(h, HEUTE, &v).unwrap();
    assert_eq!(e.reihen.len(), 1);
    assert_eq!(e.reihen[0].name, "Hochzeit");
    assert_eq!(
        e.reihen[0].werte[1].as_ref().unwrap().kennzahl.betrag.cent,
        -13_350
    );
    assert_ne!(e.darstellung, auswertung::Darstellung::Gestapelt);
}

#[test]
fn vorjahr_mit_monatswechsel_und_schaltjahr() {
    let p = haushalt();
    let h = &p.h;
    // Monatswechsel: 31.10.2025 gehört zum Oktober, 01.11.2025 zum November.
    buchen(h, p.gem, date!(2025 - 10 - 31), -5_000, "Bäckerei", "");
    buchen(h, p.gem, date!(2025 - 11 - 01), -7_000, "Bäckerei", "");
    buchen(h, p.gem, date!(2025 - 11 - 30), -1_000, "Bäckerei", "");
    buchen(h, p.gem, date!(2026 - 11 - 15), -9_000, "Bäckerei", "");
    // Schaltjahr: 29.02.2024 gehört zum Februar 2024.
    buchen(h, p.gem, date!(2024 - 02 - 29), -2_900, "Bäckerei", "");
    buchen(h, p.gem, date!(2025 - 02 - 28), -2_800, "Bäckerei", "");

    let mut a = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Monat);
    a.zeitraum = "2026-10-01..2026-11-30".into();
    a.vorjahr = true;
    let e = auswertung::rechnen(h, HEUTE, &a).unwrap();
    let vj = e.reihen.iter().find(|r| r.art == "vorjahr").unwrap();
    assert_eq!(vj.schluessel, "vorjahr:wert");
    assert_eq!(e.reihen.len(), 2);
    let okt = vj.werte[0].as_ref().unwrap();
    let nov = vj.werte[1].as_ref().unwrap();
    assert_eq!(okt.kennzahl.betrag.cent, -5_000);
    assert_eq!(nov.kennzahl.betrag.cent, -8_000);
    assert_eq!(nov.kennzahl.schluessel, "ausgaben:2025-11-01:2025-11-30");
    let v = e.vorjahr.as_ref().unwrap();
    assert_eq!(v.titel, "Vorjahr: Oktober 2025 – November 2025");
    let d = v.differenzen[0].werte[1].as_ref().unwrap();
    assert_eq!(d.betrag.cent, -1_000);
    assert_eq!(
        d.schluessel,
        "ausgaben:2026-11-01:2026-11-30|vorjahr=differenz"
    );
    // Der Rechenweg der Differenz ergibt sie.
    assert_eq!(
        d.rechenweg.iter().map(|z| z.betrag.cent).sum::<i64>(),
        -1_000
    );
    // Summen: Vorjahr und Differenz.
    assert_eq!(v.summen[0].betrag.cent, -13_000);
    assert_eq!(v.summen[1].betrag.cent, -9_000 + 13_000);
    assert!(e.skala.max >= 9_000);

    // Schaltjahr: Februar 2025 im Vergleich mit Februar 2024 (29 Tage).
    let mut f = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Gesamt);
    f.zeitraum = "2025-02".into();
    f.vorjahr = true;
    let e = auswertung::rechnen(h, HEUTE, &f).unwrap();
    let v = e.vorjahr.unwrap();
    assert_eq!(v.titel, "Vorjahr: Februar 2024");
    assert_eq!(v.summen[0].betrag.cent, -2_900);
    assert_eq!(v.summen[1].betrag.cent, 100);

    // Nach Kategorie: das Vorjahr landet in denselben Spalten; ohne Daten bleibt es leer.
    let mut k = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Kategorie);
    k.zeitraum = "2024-01".into();
    k.vorjahr = true;
    let e = auswertung::rechnen(h, HEUTE, &k).unwrap();
    assert!(e.leer.is_some() || e.vorjahr.as_ref().unwrap().summen.is_empty());

    // Mit zweiter Aufteilung kein Vorjahr – das sagt ein Hinweis.
    let mut z = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Monat);
    z.aufteilung = Some(Gruppe::Kategorie);
    z.vorjahr = true;
    let e = auswertung::rechnen(h, HEUTE, &z).unwrap();
    assert!(!e.abfrage.vorjahr && e.vorjahr.is_none());
    assert!(
        e.hinweise
            .iter()
            .any(|x| x.text.contains("Vorjahresvergleich"))
    );
}

#[test]
fn vorjahr_ohne_daten_ist_leer_statt_null() {
    let o = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&o.path().join("b.hhb")).unwrap();
    let mut a = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Monat);
    a.zeitraum = "dieses_jahr".into();
    a.vorjahr = true;
    let e = auswertung::rechnen(&h, HEUTE, &a).unwrap();
    let vj = e.reihen.iter().find(|r| r.art == "vorjahr").unwrap();
    // Die Beispielkonten beginnen am 30.09.2026: kein erfundenes 0,00 € im Vorjahr.
    assert!(vj.werte.iter().all(Option::is_none));
    assert!(e.vorjahr.unwrap().summen.is_empty());
    assert!(
        e.hinweise
            .iter()
            .any(|x| x.text.contains("Für das Vorjahr (2025)"))
    );
}

#[test]
fn ohne_planposten_deckt_sich_mit_nicht_im_plan() {
    let o = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&o.path().join("b.hhb")).unwrap();
    for monat in ["2026-10", "2026-11"] {
        let m = kern::plan::kalender::Monat::lesen(monat).unwrap();
        let blatt = kern::plan::blatt::monatsblatt(&h, m, HEUTE).unwrap();
        let b = liste::ansicht(
            &h,
            HEUTE,
            &liste::Anfrage {
                monat: Some(monat.into()),
                plan: "ohne".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let n = b.nicht_im_plan.as_ref().unwrap();
        // Gleiche Zahl: Name, Betrag und Rechenweg wie im Monatsblatt.
        assert_eq!(n.kennzahl, blatt.ungeplant, "{monat}");
        // Die Liste ergibt genau diese Zahl (Einnahmen + Ausgaben der Buchungen ohne Planposten).
        assert_eq!(
            b.einnahmen.betrag.cent + b.ausgaben.betrag.cent,
            blatt.ungeplant.betrag.cent,
            "{monat}"
        );
        assert!(n.hinweis.is_none(), "{monat}: {:?}", n.hinweis);
        assert!(b.einnahmen.schluessel.ends_with("|plan=ohne"));
        // Weniger Buchungen als ohne Filter, und keine Umbuchung darunter.
        let alle = liste::ansicht(
            &h,
            HEUTE,
            &liste::Anfrage {
                monat: Some(monat.into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!b.zeilen.is_empty() && b.zeilen.len() < alle.zeilen.len());
        assert!(b.zeilen.iter().all(|z| z.kategorie.art != "umbuchung"));
    }
}

#[test]
fn csv_deutsch_und_centgenau_aus_dem_kern() {
    let p = haushalt();
    let h = &p.h;
    let id = buchen(
        h,
        p.gem,
        date!(2026 - 11 - 03),
        -123_456,
        "Möbelhaus; Filiale",
        "",
    );
    buchen(h, p.gem, date!(2026 - 11 - 04), 5, "Zinsen", "");
    schlagwoerter::setzen(h, id, &namen(&["Umzug"]), &[]).unwrap();
    buchungen::nach_dem_buchen(h, &[id]).unwrap();

    let mut a = Abfrage::neu(Kennzahl::EinnahmenAusgaben, Gruppe::Monat);
    a.zeitraum = "dieser_monat".into();
    let e = auswertung::rechnen(h, HEUTE, &a).unwrap();
    let d = export::auswertung_csv(h, HEUTE, &a).unwrap();
    assert!(d.inhalt.starts_with('\u{feff}'));
    assert!(d.inhalt.contains("\r\n"));
    // Leerzeilen sind wirklich leer – kein `""`, das Excel als Zelle mit leerem Text zeigt.
    assert!(d.inhalt.contains("\r\n\r\n"), "{:?}", d.inhalt);
    assert!(!d.inhalt.contains("\"\""), "{:?}", d.inhalt);
    assert!(d.dateiname.ends_with(".csv") && d.dateiname.contains("November 2026"));
    let zeilen: Vec<&str> = d.inhalt.trim_start_matches('\u{feff}').lines().collect();
    assert!(zeilen.contains(&"Monat;Einnahmen (Euro);Ausgaben (Euro);vorläufig"));
    let nov = zeilen
        .iter()
        .find(|z| z.starts_with("November 2026;"))
        .unwrap();
    assert_eq!(*nov, "November 2026;0,05;-1234,56;");
    // Dieselben Cent wie im Ergebnis – keine Rundung, kein Tausenderpunkt.
    assert_eq!(
        e.reihen[1].werte[0].as_ref().unwrap().kennzahl.betrag.cent,
        -123_456
    );
    assert!(
        zeilen
            .iter()
            .any(|z| z.starts_with("Überschuss vom 01.11.2026 bis 30.11.2026;-1234,51"))
    );

    let b = export::buchungen_csv(
        h,
        HEUTE,
        &liste::Anfrage {
            monat: Some("2026-11".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let zeilen: Vec<&str> = b.inhalt.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(
        zeilen[0],
        "Datum;Gegenpartei;Verwendungszweck;Kategorie;Schlagwörter;Konto;Stand;Betrag (Euro);Notiz"
    );
    // Ein Semikolon im Text wird in Anführungszeichen gesetzt, nicht zur neuen Spalte.
    let moebel = zeilen
        .iter()
        .find(|z| z.starts_with("03.11.2026;\"Möbelhaus; Filiale\";;"))
        .unwrap();
    assert!(
        moebel.ends_with(";Umzug;Gemeinschaftskonto;gebucht;-1234,56;"),
        "{moebel}"
    );
    assert!(b.dateiname.starts_with("Buchungen November 2026"));
    assert!(!b.inhalt.contains("\"\""), "{:?}", b.inhalt);
    assert!(zeilen.contains(&""), "Leerzeile vor den Summen");
}

// ── KI schlägt nur vor ──────────────────────────────────────────────────────

struct Attrappe(RefCell<Vec<String>>);

impl Anbieter for Attrappe {
    fn fragen(&self, _a: &Anfrage) -> Result<Rohantwort, String> {
        Ok(Rohantwort {
            inhalt: self
                .0
                .borrow_mut()
                .pop()
                .expect("öfter gefragt als vorgesehen"),
            token_ein: Some(300),
            token_aus: Some(20),
        })
    }
}

#[test]
fn ki_schlaegt_schlagwoerter_nur_vor() {
    let p = haushalt();
    let h = &p.h;
    let alt = buchen(
        h,
        p.gem,
        date!(2026 - 10 - 01),
        -9_000,
        "Ferienhaus Nord",
        "",
    );
    let neu = buchen(
        h,
        p.gem,
        date!(2026 - 11 - 01),
        -9_000,
        "Ferienhaus Nord",
        "",
    );
    schlagwoerter::setzen(h, alt, &namen(&["Urlaub 2026"]), &[]).unwrap();
    // Ohne KI: Vorschlag aus früheren Buchungen derselben Gegenpartei, ehrlicher Satz.
    assert_eq!(schlagwoerter::vorschlaege(h, neu).unwrap(), ["Urlaub 2026"]);
    let ohne = schlagwoerter::ki_vorschlagen(h, HEUTE, neu).unwrap();
    assert!(ohne.schlagwoerter.is_empty() && ohne.text.starts_with("Die KI ist aus."));

    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", "ausgedachtes-kennwort-fuer-tests"),
    ] {
        ki::einstellung_setzen(h, s, w).unwrap();
    }
    // Unordentlich wie ein lokales Modell: Denk-Text, Satz, Codeblock, falsche Schreibweise.
    let antwort = "<think>Ferienhaus klingt nach Urlaub.</think>Gern:\n```json\n{\"schlagwoerter\": [\"urlaub 2026\", \"Ferien, Nordsee\", \"\", \"Herbst\"]}\n```";
    let attrappe = Rc::new(Attrappe(RefCell::new(vec![antwort.to_string()])));
    let v = ki::anbindung::mit_anbieter(attrappe, || {
        schlagwoerter::ki_vorschlagen(h, HEUTE, neu).unwrap()
    });
    // Vorhandene Schreibweise, Unbrauchbares (Komma, leer) verworfen.
    assert_eq!(v.schlagwoerter, ["Urlaub 2026", "Herbst"]);
    // Gesetzt ist nichts.
    assert_eq!(
        schlagwoerter::an_buchung(h, neu).unwrap(),
        schlagwoerter::AnBuchung::default()
    );
    assert!(schlagwoerter::finden(h, "Herbst").unwrap().is_none());
}
