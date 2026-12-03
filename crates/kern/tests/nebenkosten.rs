//! S5 · Nebenkostenabrechnung prüfen. Alle Daten erfunden (Beispielhaushalt „Tom und Lena“,
//! Vermieter „Musterwohnen GmbH“). Kein Netz: die KI ist hier aus oder eine Attrappe.

use kern::aufgaben;
use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::datei::Quelle;
use kern::eingang::{self, pdf};
use kern::nebenkosten::{self, AbrechnungEingabe, PostenEingabe, ansicht, bewerten};
use kern::{Cent, Haushalt, beispiel, einstellungen};
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn leerer_haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    (ordner, h)
}

const ABRECHNUNG: &[&str] = &[
    "Musterwohnen GmbH · Beispielweg 1 · 12345 Musterstadt",
    "Betriebskostenabrechnung 2025",
    "Abrechnungszeitraum: 01.01.2025 bis 31.12.2025",
    "Wohnfläche: 72,50 m² · Gesamtwohnfläche: 870,00 m²",
    "Kostenart Gesamtkosten Umlageschlüssel Ihr Anteil",
    "Grundsteuer 2.088,00 € Wohnfläche 174,00 €",
    "Verwaltungskosten 3.000,00 € Wohnfläche 250,00 €",
    "Kabelanschluss (TV) 1.440,00 € Wohneinheiten 120,00 €",
    "Dachrinnenpflege 348,00 € Wohnfläche 29,00 €",
    "Summe Ihrer Kosten 573,00 €",
    "Ihre Vorauszahlungen 480,00 €",
    "Nachzahlung 93,00 €",
];

fn dokument(zeilen: &[&str]) -> Vec<u8> {
    pdf::einfaches_pdf(&zeilen.iter().map(|z| z.to_string()).collect::<Vec<_>>())
}

/// Legt die Abrechnung über den Eingang ab (Rückfrage zur Art mit „Nebenkostenabrechnung“ beantwortet).
fn aus_dem_eingang(h: &Haushalt) -> (i64, i64) {
    let v = eingang::aufnehmen(h, &dokument(ABRECHNUNG), "abrechnung-2025.pdf").unwrap();
    let frage = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| {
            a.art == "eingang.dokumentart"
                && a.bezug.as_ref().is_some_and(|b| b.id == v.dokument_id)
        })
        .expect("Rückfrage zur Art");
    aufgaben::beantworten(h, frage.id, Some("nebenkosten"), Quelle::Hand).unwrap();
    let id = nebenkosten::zum_dokument(h, v.dokument_id)
        .unwrap()
        .expect("Abrechnung angelegt");
    (v.dokument_id, id)
}

#[test]
fn abrechnung_aus_dem_eingang_wird_gelesen_und_nicht_doppelt_angelegt() {
    let (_o, h) = leerer_haushalt();
    let (dok, id) = aus_dem_eingang(&h);
    let a = nebenkosten::laden(&h, id).unwrap();
    assert_eq!(a.vermieter, "Musterwohnen GmbH");
    assert_eq!(a.vermieter_anschrift, "Beispielweg 1\n12345 Musterstadt");
    assert_eq!(
        (a.von, a.bis),
        (Some(date!(2025 - 01 - 01)), Some(date!(2025 - 12 - 31)))
    );
    assert_eq!(a.flaeche, Some(7250));
    assert_eq!(a.kosten, Some(Cent::new(57_300)));
    assert_eq!(a.vorauszahlungen, Some(Cent::new(48_000)));
    assert_eq!(a.ergebnis, Some(Cent::new(9_300)));
    // Zugang = Eingangstag (heute ist im Test der Tag des Rechners; die Datei geht nach Eingang).
    assert!(a.zugang.is_some());
    let posten = nebenkosten::posten(&h, id).unwrap();
    assert_eq!(posten.len(), 4);
    assert_eq!(posten[1].art, "verwaltung");
    assert_eq!(
        posten[3].art, "",
        "unbekannte Art bleibt leer – keine Schätzung"
    );

    // Mehrfach aufrufbar: kein zweite Abrechnung.
    let satz = nebenkosten::dokument_abgelegt(&h, dok, "nebenkosten")
        .unwrap()
        .unwrap();
    assert!(satz.contains("liegt schon"), "{satz}");
    assert_eq!(nebenkosten::alle(&h).unwrap().len(), 1);
    // Andere Arten gehen Nebenkosten nichts an.
    assert_eq!(
        nebenkosten::dokument_abgelegt(&h, dok, "rechnung").unwrap(),
        None
    );
}

fn eingabe(zugang: &str) -> AbrechnungEingabe {
    let posten = |b: &str, art: &str, anteil: &str| PostenEingabe {
        id: None,
        bezeichnung: b.into(),
        art: art.into(),
        gesamt: String::new(),
        schluessel: "Wohnfläche".into(),
        anteil: anteil.into(),
    };
    AbrechnungEingabe {
        id: None,
        vermieter: "Musterwohnen GmbH".into(),
        vermieter_anschrift: "Beispielweg 1\n12345 Musterstadt".into(),
        objekt: "Lindenallee 5".into(),
        von: "01.01.2025".into(),
        bis: "31.12.2025".into(),
        zugang: zugang.into(),
        flaeche: "72,50".into(),
        gesamtflaeche: String::new(),
        kosten: "600,00".into(),
        vorauszahlungen: "480,00".into(),
        ergebnis: "130,00".into(),
        ergebnis_art: "nachzahlung".into(),
        notiz: String::new(),
        posten: vec![
            posten("Grundsteuer", "grundsteuer", "174,00"),
            posten("Verwaltungskosten", "", "250,00"),
            posten("Kabel-TV", "", "120,00"),
            posten("Reparatur Tür", "", "29,00"),
        ],
    }
}

#[test]
fn bewertung_nicht_umlagefaehig_rechenfehler_und_einwand_mit_rechenweg() {
    let (_o, h) = leerer_haushalt();
    let id = nebenkosten::speichern(&h, &eingabe("20.10.2026")).unwrap();
    let a = nebenkosten::laden(&h, id).unwrap();
    let b = bewerten::bewerten(&h, &a, HEUTE).unwrap();
    // Ohne Wahl erkennt das Programm die Art an der Bezeichnung.
    let nicht: Vec<_> = b
        .posten
        .iter()
        .filter(|p| p.umlage == "nein")
        .map(|p| p.bezeichnung.as_str())
        .collect();
    assert_eq!(
        nicht,
        vec!["Verwaltungskosten", "Kabel-TV", "Reparatur Tür"]
    );
    assert!(b.posten.iter().all(|p| p.art_herkunft == "programm"));
    // Von Hand geändert: die Herkunft wechselt, die Bewertung folgt.
    let posten = nebenkosten::posten(&h, id).unwrap();
    nebenkosten::posten_art_setzen(&h, posten[3].id, "sonstige").unwrap();
    let b = bewerten::bewerten(&h, &a, HEUTE).unwrap();
    assert_eq!(
        (b.posten[3].umlage, b.posten[3].art_herkunft.as_str()),
        ("ja", "hand")
    );
    nebenkosten::posten_art_setzen(&h, posten[3].id, "instandhaltung").unwrap();
    let b = bewerten::bewerten(&h, &a, HEUTE).unwrap();

    // Summe der Posten 573,00 € < Kosten 600,00 € → 27,00 € nicht nachvollziehbar.
    // Kosten 600 − Vorauszahlungen 480 = 120, abgerechnet 130 → 10,00 € zu viel.
    // Einwand = 250 + 120 + 29 + 27 + 10 = 436,00 €.
    assert_eq!(b.einwand, Cent::new(43_600));
    let k = &b.einwand_kennzahl;
    assert_eq!(k.schluessel, format!("nebenkosten_einwand:{id}"));
    assert_eq!(k.rechenweg.len(), 5);
    let summe: i64 = k.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(summe, k.betrag.cent, "Rechenweg ergibt die Kennzahl");
    assert!(k.rechenweg[3].text.contains("Summe der Posten"));
    assert!(k.rechenweg[4].text.contains("Ergebnis passt nicht"));
    assert_eq!(
        k.untertitel.as_deref(),
        Some("Orientierung, keine Rechtsberatung")
    );

    // Ergebnis laut Abrechnung als Kennzahl mit Rechenweg.
    let e = b.ergebnis.as_ref().unwrap();
    assert_eq!(
        (e.titel.as_str(), e.betrag.text.as_str()),
        ("Nachzahlung laut Abrechnung", "130,00 €")
    );

    // Plausibilität: 174 € auf 72,50 m² = 2,40 € je m² und Jahr, Orientierung 0,18 € × 12 = 2,16 €.
    let g = &b.posten[0];
    assert_eq!(g.je_qm_jahr, Some(Cent::new(240)));
    assert_eq!(g.vergleich_je_qm_jahr, Some(Cent::new(216)));
    assert!(!g.auffaellig);
    // Mit strengerer Einstellung (10 %) ist die Grundsteuer auffällig – aber kein Einwand.
    einstellungen::setzen(&h, "nebenkosten.abweichung_prozent", "10").unwrap();
    let b2 = bewerten::bewerten(&h, &a, HEUTE).unwrap();
    assert!(b2.posten[0].auffaellig);
    assert_eq!(b2.einwand, b.einwand);
}

#[test]
fn kabel_tv_nur_ab_juli_2024_anteilig_nach_tagen() {
    let (_o, h) = leerer_haushalt();
    let mut e = eingabe("20.10.2025");
    e.von = "01.01.2024".into();
    e.bis = "31.12.2024".into();
    e.posten = vec![PostenEingabe {
        id: None,
        bezeichnung: "Kabelanschluss".into(),
        art: "kabel_tv".into(),
        gesamt: String::new(),
        schluessel: String::new(),
        anteil: "366,00".into(),
    }];
    e.kosten = "366,00".into();
    e.vorauszahlungen = "366,00".into();
    e.ergebnis = "0".into();
    let id = nebenkosten::speichern(&h, &e).unwrap();
    let b = bewerten::bewerten(&h, &nebenkosten::laden(&h, id).unwrap(), HEUTE).unwrap();
    // 2024 hat 366 Tage; ab 01.07. sind es 184 → 184,00 € nicht umlagefähig.
    assert_eq!(b.posten[0].umlage, "teilweise");
    assert_eq!(b.posten[0].nicht_umlagefaehig, Cent::new(18_400));
    assert_eq!(b.einwand, Cent::new(18_400));
}

#[test]
fn fristen_abrechnung_verspaetet_keine_nachzahlung_und_einwandfrist_mit_stichtag() {
    let (_o, h) = leerer_haushalt();
    // Zugang 05.01.2027: Abrechnungsfrist (31.12.2026) versäumt → ganze Nachzahlung entfällt.
    let id = nebenkosten::speichern(&h, &eingabe("05.01.2027")).unwrap();
    let a = nebenkosten::laden(&h, id).unwrap();
    let b = bewerten::bewerten(&h, &a, date!(2027 - 01 - 10)).unwrap();
    assert!(b.verspaetet);
    assert_eq!(b.abrechnungsfrist.ton, "achtung");
    assert_eq!(b.einwand, Cent::new(13_000));
    assert_eq!(b.einwaende.len(), 1);
    assert!(b.einwaende[0].brieftext.contains("§ 556 Abs. 3 Satz 3 BGB"));

    // Zugang am letzten Tag (31.12.2026) ist noch rechtzeitig (Stichtag inklusive).
    let id2 = nebenkosten::speichern(&h, &eingabe("31.12.2026")).unwrap();
    let b2 = bewerten::bewerten(&h, &nebenkosten::laden(&h, id2).unwrap(), HEUTE).unwrap();
    assert!(!b2.verspaetet);
    assert_eq!(b2.einwandfrist, Some(date!(2027 - 12 - 31)));
    // Am letzten Tag der Einwandfrist: „endet heute“; einen Tag später abgelaufen.
    let a2 = nebenkosten::laden(&h, id2).unwrap();
    let am_tag = bewerten::bewerten(&h, &a2, date!(2027 - 12 - 31)).unwrap();
    assert!(am_tag.einwandfrist_zeile.text.starts_with("endet heute"));
    let danach = bewerten::bewerten(&h, &a2, date!(2028 - 01 - 01)).unwrap();
    assert!(danach.einwandfrist_zeile.text.starts_with("abgelaufen"));
}

#[test]
fn aufgabe_vor_ablauf_der_einwandfrist_und_beantworten_beendet_sie() {
    let (_o, h) = leerer_haushalt();
    let mut e = eingabe("20.10.2026");
    e.posten[1].art = "verwaltung".into();
    let id = nebenkosten::speichern(&h, &e).unwrap();
    nebenkosten::aufgaben_aktualisieren(&h, HEUTE).unwrap();
    let schluessel = nebenkosten::schluessel_einwand(id);
    let a = aufgaben::offene(&h)
        .unwrap()
        .into_iter()
        .find(|a| a.schluessel == schluessel)
        .expect("Aufgabe");
    assert_eq!(a.art, "nebenkosten.einwand");
    assert_eq!(a.faellig, Some(date!(2027 - 10 - 20)));
    assert!(!a.wichtig, "noch lange hin");
    assert!(a.titel.contains("bis 20.10.2027"));
    // 30 Tage vorher (Einstellung) wird sie wichtig.
    nebenkosten::aufgaben_aktualisieren(&h, date!(2027 - 09 - 20)).unwrap();
    let a = aufgaben::offene(&h)
        .unwrap()
        .into_iter()
        .find(|a| a.schluessel == schluessel)
        .unwrap();
    assert!(a.wichtig);
    // Beantworten: Einwand verschickt → keine Erinnerung mehr, auch nicht nach erneutem Aktualisieren.
    aufgaben::beantworten(&h, a.id, Some("erhoben"), Quelle::Hand).unwrap();
    nebenkosten::aufgaben_aktualisieren(&h, HEUTE).unwrap();
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.schluessel != schluessel)
    );
    assert_eq!(
        nebenkosten::laden(&h, id).unwrap().einwand.as_deref(),
        Some("erhoben")
    );
    // Nach Ablauf der Frist gibt es keine Aufgabe.
    nebenkosten::einwand_setzen(&h, id, "offen", HEUTE).unwrap();
    nebenkosten::aufgaben_aktualisieren(&h, date!(2027 - 10 - 21)).unwrap();
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.schluessel != schluessel)
    );
}

#[test]
fn widerspruch_ist_entwurf_mit_fakten_und_platzhaltern() {
    let (_o, h) = leerer_haushalt();
    let mut e = eingabe("20.10.2026");
    e.posten[1].art = "verwaltung".into();
    e.objekt = String::new();
    let id = nebenkosten::speichern(&h, &e).unwrap();
    let s = nebenkosten::widerspruch(&h, id, HEUTE).unwrap();
    assert!(s.empfaenger.starts_with("Musterwohnen GmbH\nBeispielweg 1"));
    assert!(s.brief.contains("Verwaltungskosten"));
    assert!(s.brief.contains("§ 1 Abs. 2 Nr. 1 BetrKV"));
    assert!(
        s.brief.contains("[Wohnung, Anschrift]"),
        "fehlende Angabe als Platzhalter"
    );
    assert!(s.brief.contains("01.01.2025 bis 31.12.2025"));
    assert!(s.hinweis.contains("20.10.2027"));
    assert!(s.hinweis.contains("verschickt nichts"));
}

#[test]
fn vorauszahlungen_aus_buchungen_werden_verglichen() {
    let (_o, h) = leerer_haushalt();
    let konto = buchungen::konto_anlegen(
        &h,
        &NeuesKonto {
            name: "Girokonto",
            bank: "Bank Beispiel",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::VonHand,
            haushaltskonto: true,
            anfangsdatum: date!(2025 - 01 - 01),
            anfangssaldo: Cent::new(500_000),
        },
    )
    .unwrap();
    for monat in 1..=12u8 {
        buchungen::umsatz_erfassen(
            &h,
            &NeuerUmsatz {
                konto_id: konto,
                datum: time::Date::from_calendar_date(
                    2025,
                    time::Month::try_from(monat).unwrap(),
                    3,
                )
                .unwrap(),
                betrag: Cent::new(-4_500),
                gegenpartei: "Musterwohnen GmbH",
                verwendungszweck: "Nebenkostenvorauszahlung",
                stufe: Stufe::Gebucht,
                quelle: "test",
                kategorie: None,
            },
        )
        .unwrap();
    }
    // Ein anderer Zweck derselben Gegenseite zählt nicht (z. B. Kaltmiete).
    buchungen::umsatz_erfassen(
        &h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: date!(2025 - 05 - 03),
            betrag: Cent::new(-90_000),
            gegenpartei: "Musterwohnen GmbH",
            verwendungszweck: "Kaltmiete Mai",
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap();
    let id = nebenkosten::speichern(&h, &eingabe("20.10.2026")).unwrap();
    let b = bewerten::bewerten(&h, &nebenkosten::laden(&h, id).unwrap(), HEUTE).unwrap();
    let k = b.vorauszahlungen_buchungen.as_ref().expect("Kennzahl");
    assert_eq!(k.betrag.cent, 54_000);
    assert_eq!(k.rechenweg.len(), 12);
    // 540,00 € gezahlt, nur 480,00 € angerechnet → 60,00 € Teil des Einwands.
    assert!(b.einwaende.iter().any(|e| e.betrag == Cent::new(6_000)));
}

#[test]
fn eingaben_werden_geprueft() {
    let (_o, h) = leerer_haushalt();
    let mut e = eingabe("20.10.2026");
    e.vermieter = " ".into();
    assert!(nebenkosten::speichern(&h, &e).is_err());
    let mut e = eingabe("20.10.2026");
    e.bis = "01.01.2024".into();
    assert!(nebenkosten::speichern(&h, &e).is_err());
    let mut e = eingabe("20.10.2026");
    e.posten[0].art = "erfunden".into();
    assert!(nebenkosten::speichern(&h, &e).is_err());
    let mut e = eingabe("20.10.2026");
    e.flaeche = "viel".into();
    assert!(nebenkosten::speichern(&h, &e).is_err());
    assert!(
        nebenkosten::einstellung_setzen(&h, "nebenkosten.vergleichswerte", "grundsteuer=zwei")
            .is_err()
    );
    nebenkosten::einstellung_setzen(
        &h,
        "nebenkosten.vergleichswerte",
        "grundsteuer=20; wasser=30",
    )
    .unwrap();
    assert!(nebenkosten::einstellung_setzen(&h, "ki.aktiv", "ja").is_err());
}

#[test]
fn beispielhaushalt_abrechnung_2025_mit_einwand_und_offener_frist() {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let alle = nebenkosten::alle(&h).unwrap();
    assert_eq!(alle.len(), 1);
    let a = &alle[0];
    assert_eq!(a.vermieter, "Musterwohnen GmbH");
    let d = ansicht::details(&h, a.id, beispiel::HEUTE).unwrap();
    let einwand = d
        .kennzahlen
        .iter()
        .find(|k| k.titel == "Möglicher Einwand")
        .unwrap();
    assert_eq!(einwand.betrag.text, "370,00 €");
    let texte: Vec<_> = einwand.rechenweg.iter().map(|z| z.text.as_str()).collect();
    assert_eq!(
        texte,
        vec![
            "Verwaltungskosten: nicht umlagefähig",
            "Kabelanschluss (TV): nicht umlagefähig"
        ]
    );
    assert_eq!(d.fristen[1].text, "bis 20.10.2027 · noch 324 Tage");
    // Seit „Zu erledigen“ die Nebenkosten kennt: genau eine Aufgabe zur Einwandfrist.
    assert_eq!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .filter(|x| x.art.starts_with("nebenkosten"))
            .count(),
        1
    );
}

// ── Offene Punkte aus Schritt 2: Suche „Verträge“, Fremdwährung ─────────────

#[test]
fn suche_findet_vertraege_nach_anbieter_und_referenz() {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    for wort in ["AK-2024-218", "autobank", "ak2024218"] {
        let e = kern::suche::suchen(&h, wort).unwrap();
        let g = e
            .gruppen
            .iter()
            .find(|g| g.titel == "Verträge")
            .unwrap_or_else(|| panic!("{wort}: Gruppe Verträge"));
        let t = &g.treffer[0];
        assert_eq!((t.seite.as_str(), t.reiter.as_deref()), ("vertraege", None));
        assert!(t.id.is_some());
        assert!(t.unter.contains("Autobank Muster"), "{}", t.unter);
    }
    // Auch die Vorschau-Suche kennt die Gruppe.
    assert!(
        kern::suche::vorschau_index(&h)
            .unwrap()
            .iter()
            .any(|e| e.gruppe == "Verträge")
    );
}

#[test]
fn fremdwaehrung_zeigt_waehrung_und_wird_nicht_in_euro_addiert() {
    let (_o, h) = leerer_haushalt();
    let konto = |name: &str, saldo: &str, waehrung: &str| {
        kern::erfassen::konto_speichern(
            &h,
            None,
            &kern::erfassen::KontoEingabe {
                name: name.into(),
                bank: "Bank Beispiel".into(),
                iban: String::new(),
                kartennummer: String::new(),
                bild: String::new(),
                art: "tagesgeld".into(),
                besitzer: "gemeinsam".into(),
                waehrung: waehrung.into(),
                zugang: "von_hand".into(),
                anfangsdatum: "01.01.2026".into(),
                anfangssaldo: saldo.into(),
                haushaltskonto: true,
            },
            true,
            HEUTE,
        )
        .unwrap()
    };
    konto("Tagesgeld", "1.000,00", "EUR");
    let ohne = kern::ansicht::konten(&h, HEUTE).unwrap();
    assert_eq!(ohne.summe.betrag.cent, 100_000);
    assert_eq!(ohne.summe.untertitel, None);
    konto("Reisekasse USD", "250,00", "USD");
    let k = kern::ansicht::konten(&h, HEUTE).unwrap();
    let zeile = k
        .konten
        .iter()
        .find(|z| z.name == "Reisekasse USD")
        .unwrap();
    assert_eq!(zeile.stand.text, "250,00 USD");
    assert!(
        zeile
            .rechenweg
            .iter()
            .all(|r| r.betrag.text.ends_with("USD"))
    );
    // Summe nur in Euro, ehrlich mit Hinweis.
    assert_eq!(k.summe.betrag.text, "1.000,00 €");
    assert_eq!(
        k.summe.untertitel.as_deref(),
        Some("ohne 1 Konto in USD (nicht umgerechnet)")
    );
    assert!(
        k.summe
            .rechenweg
            .iter()
            .any(|r| r.text.contains("nicht enthalten") && r.betrag.text == "250,00 USD")
    );
    let start = kern::ansicht::start(&h, HEUTE).unwrap();
    assert_eq!(start.kennzahlen[0].betrag.text, "1.000,00 €");
}
