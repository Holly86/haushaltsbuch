//! Besitz und Energie (P4): Kassenbon → Gegenstand mit Fristen → Zahlung verknüpft sich selbst,
//! Garantieschein zuordnen, Mängel-Schreiben, Suche über alles, Energie-Hochrechnung.
//! Alle PDFs sind erfunden (werkzeuge/testdaten/besitz_pdfs.py).

use kern::besitz::{self, KaufEingabe, ansicht, lesen};
use kern::buchungen::{self, NeuerUmsatz, Stufe};
use kern::datei::Quelle;
use kern::energie::{self, TarifEingabe, ZaehlerEingabe};
use kern::{Cent, Haushalt, aufgaben, beispiel, datum, eingang, einstellungen, rechnen, suche};
use time::macros::date;

const KASSENBON_SOFA: &[u8] = include_bytes!("daten/besitz/kassenbon-sofa.pdf");
const RECHNUNG_KOPFHOERER: &[u8] = include_bytes!("daten/besitz/rechnung-kopfhoerer.pdf");
const KASSENBON_MARKT: &[u8] = include_bytes!("daten/besitz/kassenbon-markt.pdf");
const GARANTIESCHEIN_SOFA: &[u8] = include_bytes!("daten/besitz/garantieschein-sofa.pdf");

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    (dir, h)
}

fn text_von(pdf: &[u8]) -> String {
    eingang::pdf::als_text(&eingang::pdf::lesen(pdf).unwrap())
}

/// Legt eine Datei in den Eingang und beantwortet „Was ist das?“ mit `art`.
fn ablegen(h: &Haushalt, pdf: &[u8], name: &str, art: &str) -> i64 {
    let v = eingang::aufnehmen(h, pdf, name).unwrap();
    let frage = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| {
            a.art == "eingang.dokumentart"
                && a.bezug.as_ref().is_some_and(|b| b.id == v.dokument_id)
        })
        .expect("Rückfrage zur Dokumentart");
    aufgaben::beantworten(h, frage.id, Some(art), Quelle::Hand).unwrap();
    v.dokument_id
}

fn ergebnis(h: &Haushalt, dokument_id: i64) -> String {
    eingang::ansicht(h)
        .unwrap()
        .dokumente
        .into_iter()
        .find(|d| d.id == dokument_id)
        .unwrap()
        .ergebnis
}

fn kauf_namens(h: &Haushalt, anfang: &str) -> besitz::Kauf {
    besitz::kaeufe(h)
        .unwrap()
        .into_iter()
        .find(|k| k.name.starts_with(anfang))
        .unwrap_or_else(|| panic!("Kein Gegenstand „{anfang}…“"))
}

fn rueckfrage(h: &Haushalt, art: &str, dokument_id: i64) -> Option<aufgaben::Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == art && a.bezug.as_ref().is_some_and(|b| b.id == dokument_id))
}

fn konto(h: &Haushalt, name: &str) -> i64 {
    kern::ansicht::konten(h, beispiel::HEUTE)
        .unwrap()
        .konten
        .into_iter()
        .find(|k| k.name == name)
        .unwrap()
        .id
}

/// Kontoauszug des Gemeinschaftskontos vom 01.12. bis 04.12.2026 als PDF, mit den Umsätzen
/// (Tag, Cent, Gegenpartei, Zweck). Salden aus dem Kontostand am 30.11., damit die Saldenprobe stimmt.
fn dezember_auszug(h: &Haushalt, umsaetze: &[(&str, i64, &str, &str)]) -> Vec<u8> {
    let gem = konto(h, "Gemeinschaftskonto");
    let anfang = rechnen::kontostand(h, gem, date!(2026 - 11 - 30))
        .unwrap()
        .betrag
        .cent;
    let ende = anfang + umsaetze.iter().map(|u| u.1).sum::<i64>();
    let mut zeilen = vec![
        "Sparkasse (erfunden)                         Kontoauszug 12/2026".to_string(),
        "Tom und Lena Beispiel                        IBAN DE00 2505 0180 0000 1111 01".to_string(),
        String::new(),
        "Datum       Umsatz                                             Betrag EUR".to_string(),
        format!(
            "Alter Saldo vom 30.11.2026  {:>49}",
            Cent::new(anfang).zahl()
        ),
    ];
    for (tag, cent, wer, zweck) in umsaetze {
        zeilen.push(format!("{tag}  {wer:<45} {:>12}", Cent::new(*cent).zahl()));
        zeilen.push(format!("            {zweck}"));
    }
    zeilen.push(format!(
        "Neuer Saldo vom 04.12.2026  {:>49}",
        Cent::new(ende).zahl()
    ));
    eingang::pdf::einfaches_pdf(&zeilen)
}

// ───────────────────────── Abnahmefall 3 ─────────────────────────

/// Abnahmefall 3: Kassenbon „Sofa 899 €“, privat, Zahlung im nächsten Auszug → Gegenstand mit
/// Fristen, wartet, verknüpft sich beim Auszug selbst – und nur einmal.
#[test]
fn abnahmefall_3_kassenbon_sofa_wartet_und_verknuepft_sich_beim_auszug() {
    let (_d, h) = haushalt();
    let vorher = besitz::kaeufe(&h).unwrap().len();
    let bon = ablegen(&h, KASSENBON_SOFA, "kassenbon-sofa.pdf", "kassenbon");

    // Gegenstand mit Fristen, privat, wartet auf die Zahlung.
    let sofa = kauf_namens(&h, "Sofa Fjord");
    assert_eq!(besitz::kaeufe(&h).unwrap().len(), vorher + 1);
    assert_eq!(sofa.haendler, "Wohnwelt Beispiel");
    assert_eq!(sofa.kaufdatum, date!(2026 - 11 - 26));
    assert_eq!(sofa.preis, Some(Cent::new(89900)));
    assert_eq!(sofa.nutzung, "privat");
    assert!(!sofa.online);
    assert_eq!(sofa.seriennummer, "FJ-26-55120");
    assert_eq!(sofa.zahlung, "wartet");
    let fristen = sofa.fristen("NI");
    assert_eq!(fristen[0].ende, None); // im Laden: keine Rückgabe
    assert_eq!(fristen[1].ende, Some(date!(2027 - 11 - 26)));
    assert_eq!(fristen[2].ende, Some(date!(2028 - 11 - 26)));
    assert_eq!(besitz::belege(&h, sofa.id).unwrap().len(), 1);
    let satz = ergebnis(&h, bon);
    assert!(
        satz.contains(
            "Gegenstand „Sofa Fjord Ecke, Cord grün“ unter Besitz angelegt, wartet auf die Zahlung."
        ),
        "{satz}"
    );
    let zeile = ansicht::besitz(&h, beispiel::HEUTE)
        .unwrap()
        .gegenstaende
        .into_iter()
        .find(|g| g.id == sofa.id)
        .unwrap();
    assert_eq!(
        zeile.unter,
        "Wohnwelt Beispiel · privat · Serien-Nr. · wartet auf Zahlung"
    );
    assert_eq!(zeile.frist.text, "Beweislastumkehr bis 26.11.2027");

    // Derselbe Bon noch einmal zugeordnet: nichts doppelt.
    assert!(
        besitz::dokument_abgelegt(&h, bon, "kassenbon")
            .unwrap()
            .unwrap()
            .contains("Als Beleg zu „Sofa Fjord")
    );
    assert_eq!(besitz::kaeufe(&h).unwrap().len(), vorher + 1);

    // Nächster Auszug: Die Zahlung kommt (mit anderem Händlernamen in Großbuchstaben) und wird
    // selbst verknüpft. Eine gleich hohe Zahlung an jemand anderen bleibt unberührt.
    let auszug = dezember_auszug(
        &h,
        &[
            ("01.12.2026", -89900, "Polsterei Irgendwo", "Rechnung 77"),
            (
                "03.12.2026",
                -89900,
                "WOHNWELT BEISPIEL GMBH",
                "Kartenzahlung girocard 26.11.",
            ),
        ],
    );
    let v = eingang::aufnehmen(&h, &auszug, "Kontoauszug 12-2026.pdf").unwrap();
    assert_eq!(v.status, "erledigt", "{}", v.text);
    let sofa = kauf_namens(&h, "Sofa Fjord");
    assert_eq!(sofa.zahlung, "verknuepft");
    assert_eq!(sofa.zahlung_quelle.as_deref(), Some("automatik"));
    let details = ansicht::gegenstand(&h, sofa.id, date!(2026 - 12 - 04)).unwrap();
    assert!(
        details
            .zahlung
            .text
            .starts_with("899,00 € mit Gemeinschaftskonto am 03.12.2026, verknüpft")
    );
    assert_eq!(
        details.zahlung.sprung_text.as_deref(),
        Some("Zahlung 03.12.")
    );
    // Der beispielhafte Sofa-Kauf bei Möbelhaus Nordwerk (auch 899 €) wartet weiter.
    assert_eq!(kauf_namens(&h, "Sofa Lindholm").zahlung, "wartet");

    // Mehrfach aufrufbar: erneut nach dem Buchen, derselbe Auszug noch einmal → nichts Neues.
    let alle: Vec<i64> = (1..=10_000).collect();
    buchungen::nach_dem_buchen(&h, &alle).unwrap();
    buchungen::nach_dem_buchen(&h, &alle).unwrap();
    let nochmal = eingang::aufnehmen(&h, &auszug, "Kontoauszug 12-2026 Kopie.pdf").unwrap();
    assert!(nochmal.schon_da);
    let sofa_danach = kauf_namens(&h, "Sofa Fjord");
    assert_eq!(sofa_danach.umsatz_id, sofa.umsatz_id);
    assert_eq!(kauf_namens(&h, "Sofa Lindholm").zahlung, "wartet");
}

/// Kommt die Zahlung vor dem Bon, wird sie beim Anlegen gleich gefunden.
#[test]
fn zahlung_schon_da_wird_beim_anlegen_gefunden_und_nur_einmal_vergeben() {
    let (_d, h) = haushalt();
    let gem = konto(&h, "Gemeinschaftskonto");
    for _ in 0..2 {
        let id = buchungen::umsatz_erfassen(
            &h,
            &NeuerUmsatz {
                konto_id: gem,
                datum: date!(2026 - 11 - 27),
                betrag: Cent::new(-4500),
                gegenpartei: "Leuchten Lux",
                verwendungszweck: "",
                stufe: Stufe::Gebucht,
                quelle: "test",
                kategorie: None,
            },
        )
        .unwrap();
        buchungen::nach_dem_buchen(&h, &[id]).unwrap();
    }
    // Zwei gleiche Lampen am selben Tag: zwei Käufe, zwei Zahlungen.
    let eingabe = KaufEingabe {
        name: "Stehlampe".into(),
        haendler: "Leuchten Lux".into(),
        kaufdatum: "26.11.2026".into(),
        preis: "45,00".into(),
        ..KaufEingabe::default()
    };
    let a = besitz::kauf_speichern(&h, &eingabe).unwrap();
    let b = besitz::kauf_speichern(&h, &eingabe).unwrap();
    let (ka, kb) = (
        besitz::kauf_laden(&h, a).unwrap(),
        besitz::kauf_laden(&h, b).unwrap(),
    );
    assert_eq!(
        (ka.zahlung.as_str(), kb.zahlung.as_str()),
        ("verknuepft", "verknuepft")
    );
    assert_ne!(ka.umsatz_id, kb.umsatz_id);
    // Ein dritter gleicher Kauf findet keine freie Zahlung mehr.
    let c = besitz::kauf_speichern(&h, &eingabe).unwrap();
    assert_eq!(besitz::kauf_laden(&h, c).unwrap().zahlung, "wartet");
    // Von Hand: eine schon vergebene Zahlung lässt sich nicht noch einmal verknüpfen.
    let fehler = besitz::zahlung_setzen(&h, c, &format!("umsatz:{}", ka.umsatz_id.unwrap()))
        .unwrap_err()
        .to_string();
    assert!(fehler.contains("gehört schon zu „Stehlampe“"), "{fehler}");
    besitz::zahlung_setzen(&h, c, "bar").unwrap();
    assert_eq!(besitz::kauf_laden(&h, c).unwrap().zahlung, "bar");
    // Außerhalb von ±10 Tagen wird nichts verknüpft.
    let spaet = besitz::kauf_speichern(
        &h,
        &KaufEingabe {
            kaufdatum: "01.11.2026".into(),
            ..eingabe.clone()
        },
    )
    .unwrap();
    assert_eq!(besitz::kauf_laden(&h, spaet).unwrap().zahlung, "wartet");
}

// ───────────────────────── Belege lesen ─────────────────────────

#[test]
fn bons_und_rechnungen_in_drei_layouts_lesen() {
    let sofa = lesen::lesen(&text_von(KASSENBON_SOFA));
    assert_eq!(sofa.haendler.as_deref(), Some("Wohnwelt Beispiel"));
    assert_eq!(sofa.datum, Some(date!(2026 - 11 - 26)));
    assert_eq!(sofa.summe, Some(Cent::new(89900)));
    assert_eq!(sofa.positionen.len(), 1);
    assert!(!sofa.online && !sofa.bar);
    assert!(sofa.sicher(), "{:?}", sofa.fehlt());

    let rechnung = lesen::lesen(&text_von(RECHNUNG_KOPFHOERER));
    assert_eq!(rechnung.haendler.as_deref(), Some("Klangwerk Versand GmbH"));
    assert_eq!(rechnung.datum, Some(date!(2026 - 11 - 08)));
    assert_eq!(rechnung.lieferdatum, Some(date!(2026 - 11 - 24)));
    assert_eq!(rechnung.summe, Some(Cent::new(17828)));
    assert!(rechnung.online);
    assert_eq!(
        rechnung.name().as_deref(),
        Some("Kopfhörer Funk Modell Ruhe, schwarz")
    );
    assert!(rechnung.positionen.iter().any(|p| p.menge == 2));

    let markt = lesen::lesen(&text_von(KASSENBON_MARKT));
    assert_eq!(markt.haendler.as_deref(), Some("Frischmarkt Nordstadt"));
    assert_eq!(markt.datum, Some(date!(2026 - 11 - 12)));
    assert_eq!(markt.summe, Some(Cent::new(4876)));
    assert_eq!(markt.positionen.len(), 4);
    assert!(markt.bar);
    assert!(!markt.sicher());

    let schein = lesen::lesen(&text_von(GARANTIESCHEIN_SOFA));
    assert_eq!(schein.seriennummer.as_deref(), Some("FJ-26-55120"));
    assert_eq!(schein.garantie_monate, Some(60));
    assert_eq!(schein.artikel.as_deref(), Some("Sofa Fjord Ecke"));
}

#[test]
fn rechnung_wird_erst_nachgefragt_und_kleiner_einkauf_nur_abgelegt() {
    let (_d, h) = haushalt();
    let vorher = besitz::kaeufe(&h).unwrap().len();
    let rechnung = ablegen(
        &h,
        RECHNUNG_KOPFHOERER,
        "rechnung-kopfhoerer.pdf",
        "rechnung",
    );
    assert_eq!(besitz::kaeufe(&h).unwrap().len(), vorher);
    let frage = rueckfrage(&h, besitz::ART_KAUF, rechnung).expect("Rückfrage besitz.kauf");
    assert!(
        frage
            .text
            .contains("Klangwerk Versand GmbH, 08.11.2026, 178,28 €"),
        "{}",
        frage.text
    );
    assert!(ergebnis(&h, rechnung).contains("Rückfrage in „Zu erledigen“"));
    // Zweimal abgelegt: dieselbe Rückfrage, keine zweite.
    besitz::dokument_abgelegt(&h, rechnung, "rechnung").unwrap();
    assert_eq!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .filter(|a| a.art == besitz::ART_KAUF)
            .count(),
        1
    );
    aufgaben::beantworten(&h, frage.id, Some("anlegen"), Quelle::Hand).unwrap();
    let k = kauf_namens(&h, "Kopfhörer Funk Modell Ruhe");
    assert!(k.online);
    assert_eq!(k.lieferdatum, Some(date!(2026 - 11 - 24)));
    assert_eq!(k.fristen("NI")[0].ende, Some(date!(2026 - 12 - 08)));
    assert_eq!(besitz::positionen(&h, k.id).unwrap().len(), 2);

    // Supermarkt über 25 €, aber ohne Hauptartikel: Rückfrage mit Vorschlag; „Kein Gegenstand“.
    let markt = ablegen(&h, KASSENBON_MARKT, "kassenbon-markt.pdf", "kassenbon");
    let frage = rueckfrage(&h, besitz::ART_KAUF, markt).expect("Rückfrage zum Markt-Bon");
    assert!(
        frage
            .text
            .contains("Nicht sicher erkannt: ein Hauptartikel"),
        "{}",
        frage.text
    );
    aufgaben::beantworten(&h, frage.id, Some("kein"), Quelle::Hand).unwrap();
    assert!(rueckfrage(&h, besitz::ART_KAUF, markt).is_none());
    besitz::dokument_abgelegt(&h, markt, "kassenbon").unwrap();
    assert!(
        rueckfrage(&h, besitz::ART_KAUF, markt).is_none(),
        "beantwortet bleibt beantwortet"
    );

    // Unter der Grenze (Einstellung): nur abgelegt.
    einstellungen::setzen(&h, "besitz.gegenstand_ab_cent", "5000").unwrap();
    let klein = eingang::pdf::einfaches_pdf(&[
        "Frischmarkt Nordstadt".into(),
        "Kassenbon".into(),
        "Datum 28.11.2026".into(),
        "Brotkasten   29,99".into(),
        "SUMME        29,99".into(),
    ]);
    let id = ablegen(&h, &klein, "bon-klein.pdf", "kassenbon");
    assert!(
        ergebnis(&h, id).contains("liegt unter 50,00 €"),
        "{}",
        ergebnis(&h, id)
    );
    assert!(rueckfrage(&h, besitz::ART_KAUF, id).is_none());
}

// ───────────────────────── Garantieschein ─────────────────────────

#[test]
fn garantieschein_haengt_sich_an_den_passenden_kauf_oder_fragt_mit_vorschlaegen() {
    let (_d, h) = haushalt();
    ablegen(&h, KASSENBON_SOFA, "kassenbon-sofa.pdf", "kassenbon");
    // Eindeutig über die Seriennummer: gleich angehängt, Garantie übernommen.
    let schein = ablegen(
        &h,
        GARANTIESCHEIN_SOFA,
        "garantieschein-sofa.pdf",
        "garantieschein",
    );
    let sofa = kauf_namens(&h, "Sofa Fjord");
    assert_eq!(sofa.garantie_monate, Some(60));
    assert_eq!(besitz::kauf_zum_beleg(&h, schein).unwrap(), Some(sofa.id));
    assert!(
        ergebnis(&h, schein).contains(
            "An „Sofa Fjord Ecke, Cord grün“ gehängt; Herstellergarantie bis 26.11.2031."
        ),
        "{}",
        ergebnis(&h, schein)
    );
    assert!(rueckfrage(&h, besitz::ART_GARANTIE, schein).is_none());

    // Nicht eindeutig: Rückfrage mit den passenden Käufen als Vorschlag.
    let unklar = eingang::pdf::einfaches_pdf(&[
        "Elektronik Fachhandel Süd".into(),
        "Garantiekarte".into(),
        "Kopfhörer Funk".into(),
        "Kaufdatum 25.11.2026".into(),
        "Garantie 24 Monate".into(),
    ]);
    let id = ablegen(&h, &unklar, "garantiekarte.pdf", "garantieschein");
    let frage = rueckfrage(&h, besitz::ART_GARANTIE, id).expect("Rückfrage besitz.garantie");
    let texte: Vec<&str> = frage.antworten.iter().map(|a| a.text.as_str()).collect();
    assert_eq!(
        texte,
        vec![
            "Zu „Kopfhörer Funk“ (08.11.2026)",
            "Neuen Gegenstand anlegen",
            "Nur ablegen"
        ]
    );
    let kopfhoerer = kauf_namens(&h, "Kopfhörer Funk");
    aufgaben::beantworten(
        &h,
        frage.id,
        Some(&frage.antworten[0].kennung),
        Quelle::Hand,
    )
    .unwrap();
    assert_eq!(besitz::kauf_zum_beleg(&h, id).unwrap(), Some(kopfhoerer.id));
    assert_eq!(kauf_namens(&h, "Kopfhörer Funk").garantie_monate, Some(24));

    // „Neuen Gegenstand anlegen“: aus dem Schein, ohne Preis.
    let fremd = eingang::pdf::einfaches_pdf(&[
        "Werkzeugbau Muster".into(),
        "Garantieschein".into(),
        "Akkuschrauber Kraft 18".into(),
        "Kaufdatum 02.09.2026".into(),
        "Garantie 3 Jahre".into(),
    ]);
    let id = ablegen(&h, &fremd, "schein-akku.pdf", "garantieschein");
    let frage = rueckfrage(&h, besitz::ART_GARANTIE, id).unwrap();
    assert_eq!(frage.antworten.len(), 2);
    aufgaben::beantworten(&h, frage.id, Some("neu"), Quelle::Hand).unwrap();
    let akku = kauf_namens(&h, "Akkuschrauber");
    assert_eq!(akku.preis, None);
    assert_eq!(akku.garantie_monate, Some(36));
    assert_eq!(akku.haendler, "Werkzeugbau Muster");
}

// ───────────────────────── Fristen in „Zu erledigen“, Rückgabe ─────────────────────────

#[test]
fn fristen_erscheinen_mit_vorlauf_und_rueckgabe_laeuft_ueber_zu_erledigen() {
    let (_d, h) = haushalt();
    let heute = beispiel::HEUTE;
    let titel = |h: &Haushalt| -> Vec<String> {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art.starts_with("besitz."))
            .map(|a| a.titel)
            .collect()
    };
    assert_eq!(
        titel(&h),
        vec!["„Wasserkocher“ behalten? Rückgabe bis 04.12."]
    );
    // Mehrfach aufrufbar ohne Doppelte.
    besitz::aufgaben_aktualisieren(&h, heute).unwrap();
    assert_eq!(titel(&h).len(), 1);
    // Am 01.12. ist auch der Kopfhörer im Vorlauf (Rückgabe bis 08.12.).
    besitz::aufgaben_aktualisieren(&h, date!(2026 - 12 - 01)).unwrap();
    assert_eq!(titel(&h).len(), 2);

    // Rückgabe vormerken über „Zu erledigen“ → wichtige Erinnerung; „zurückgeschickt“ beendet sie.
    let frage = aufgaben::offene(&h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == besitz::ART_FRIST && a.titel.starts_with("„Kopfhörer Funk“"))
        .unwrap();
    assert_eq!(
        frage.titel,
        "„Kopfhörer Funk“ behalten? Rückgabe bis 08.12."
    );
    aufgaben::beantworten(&h, frage.id, Some("zurueck"), Quelle::Hand).unwrap();
    let erinnerung = aufgaben::offene(&h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == besitz::ART_RUECKGABE)
        .expect("Erinnerung zum Zurückschicken");
    assert!(erinnerung.wichtig);
    assert_eq!(
        erinnerung.titel,
        "„Kopfhörer Funk“ zurückschicken bis 08.12."
    );
    assert_eq!(erinnerung.faellig, Some(date!(2026 - 12 - 08)));
    assert_eq!(titel(&h).len(), 2);
    aufgaben::beantworten(&h, erinnerung.id, Some("erledigt"), Quelle::Hand).unwrap();
    let k = kauf_namens(&h, "Kopfhörer Funk");
    assert_eq!(k.rueckgabe.as_deref(), Some("zurueckgegeben"));
    besitz::aufgaben_aktualisieren(&h, date!(2026 - 12 - 01)).unwrap();
    assert_eq!(
        titel(&h),
        vec!["„Wasserkocher“ behalten? Rückgabe bis 04.12."]
    );
    // Nach Ablauf erledigt sich die Frage von selbst.
    besitz::aufgaben_aktualisieren(&h, date!(2026 - 12 - 05)).unwrap();
    assert!(titel(&h).is_empty());
    let zeile = ansicht::besitz(&h, heute)
        .unwrap()
        .gegenstaende
        .into_iter()
        .find(|g| g.id == k.id)
        .unwrap();
    assert_eq!(zeile.frist.text, "zurückgegeben");

    // Längere Fristen: 30 Tage vorher (Einstellung), hier die Gewährleistung der Kaffeemaschine.
    besitz::aufgaben_aktualisieren(&h, date!(2027 - 01 - 03)).unwrap();
    assert!(titel(&h).contains(&"Gewährleistung „Kaffeemaschine“ endet am 02.02.2027".to_string()));
    einstellungen::setzen(&h, "besitz.frist_vorlauf_tage", "10").unwrap();
    besitz::aufgaben_aktualisieren(&h, date!(2027 - 01 - 03)).unwrap();
    assert!(titel(&h).is_empty());
}

#[test]
fn panel_zeigt_fristen_mit_rechenweg_belege_und_zahlung() {
    let (_d, h) = haushalt();
    let w = kauf_namens(&h, "Wasserkocher");
    let d = ansicht::gegenstand(&h, w.id, beispiel::HEUTE).unwrap();
    let zeilen: Vec<(&str, &str, &str)> = d
        .fristen
        .iter()
        .map(|f| (f.titel.as_str(), f.datum.as_str(), f.pille.text.as_str()))
        .collect();
    assert_eq!(
        zeilen,
        vec![
            ("Rückgabe (online, 14 Tage)", "04.12.2026", "noch 4 Tage"),
            ("Beweislastumkehr (12 Monate)", "20.11.2027", "läuft"),
            ("Gewährleistung (24 Monate)", "20.11.2028", "läuft"),
            ("Herstellergarantie (3 Jahre)", "20.11.2029", "läuft"),
        ]
    );
    assert_eq!(d.fristen[0].rechenweg[0], "Übergabe am 20.11.2026");
    assert_eq!(d.fristen[0].rechenweg[1], "+ 14 Tage → 04.12.2026");
    assert_eq!(d.belege[0].text, "Garantieschein (PDF)");
    assert!(
        d.zahlung
            .text
            .starts_with("39,95 € mit Kreditkarte am 20.11.2026, verknüpft")
    );
    assert_eq!(
        d.rueckgabe.as_ref().unwrap().knoepfe[0].text,
        "Rückgabe vormerken"
    );
    // Das Sofa wartet: keine passende Buchung als Vorschlag, aber „bar“ und „ohne Zahlung“.
    let s = kauf_namens(&h, "Sofa Lindholm");
    let d = ansicht::gegenstand(&h, s.id, beispiel::HEUTE).unwrap();
    assert!(
        d.zahlung
            .text
            .starts_with("wartet auf die Zahlung über 899,00 €")
    );
    assert!(d.zahlung.vorschlaege.is_empty());
    assert_eq!(d.zahlung.weitere.len(), 2);
    assert!(d.rueckgabe.is_none());

    // Ändern: Preis geändert → Verknüpfung gelöst und neu gesucht.
    let mut e = ansicht::gegenstand(&h, w.id, beispiel::HEUTE)
        .unwrap()
        .eingabe;
    e.preis = "41,00".into();
    besitz::kauf_speichern(&h, &e).unwrap();
    assert_eq!(besitz::kauf_laden(&h, w.id).unwrap().zahlung, "wartet");
    e.preis = "39,95".into();
    besitz::kauf_speichern(&h, &e).unwrap();
    assert_eq!(besitz::kauf_laden(&h, w.id).unwrap().zahlung, "verknuepft");
    // Fehler in der Eingabe werden verständlich gemeldet.
    e.kaufdatum = "31.02.2026".into();
    assert!(
        besitz::kauf_speichern(&h, &e)
            .unwrap_err()
            .to_string()
            .contains("kein gültiges Kaufdatum")
    );
}

#[test]
fn maengel_schreiben_nennt_fakten_und_rechte_ohne_etwas_zu_versenden() {
    let (_d, h) = haushalt();
    let s = kauf_namens(&h, "Sofa Lindholm");
    let brief = besitz::maengel_schreiben(
        &h,
        s.id,
        "Die Naht an der linken Armlehne ist gerissen.",
        beispiel::HEUTE,
    )
    .unwrap();
    assert_eq!(
        brief.betreff,
        "Mangel an „Sofa Lindholm 3-Sitzer“, gekauft am 23.11.2026"
    );
    assert!(brief.empfaenger.starts_with("Möbelhaus Nordwerk"));
    assert!(
        brief
            .text
            .contains("(Seriennummer LH-2026-0815) zum Preis von 899,00 € gekauft.")
    );
    assert!(
        brief
            .text
            .contains("Die Naht an der linken Armlehne ist gerissen.")
    );
    assert!(brief.text.contains("bis zum 14.12.2026"));
    assert!(brief.text.contains("innerhalb von 12 Monaten"));
    assert!(brief.hinweis.contains("Gewährleistung bis 23.11.2028"));
    assert!(brief.hinweis.contains("keine Rechtsberatung"));
    assert!(brief.hinweis.contains("verschickt nichts"));
    // Gewährleistung vorbei, Garantie läuft: an den Hersteller.
    let w = kauf_namens(&h, "Waschmaschine");
    let brief = besitz::maengel_schreiben(&h, w.id, "", date!(2028 - 06 - 01)).unwrap();
    assert!(brief.text.contains("im Rahmen der Herstellergarantie"));
    assert!(brief.text.contains("[Bitte den Mangel genau beschreiben"));
    assert!(brief.hinweis.contains("Empfänger: Hersteller"));
    assert!(!brief.text.contains("12 Monaten"));
}

// ───────────────────────── Belegarchiv ─────────────────────────

#[test]
fn belegarchiv_mit_filter_und_volltext() {
    let (_d, h) = haushalt();
    ablegen(&h, KASSENBON_SOFA, "kassenbon-sofa.pdf", "kassenbon");
    let alle = ansicht::belege(&h, &ansicht::BelegAnfrage::default()).unwrap();
    assert_eq!(alle.zusammenfassung, "4 Belege");
    let bons = ansicht::belege(
        &h,
        &ansicht::BelegAnfrage {
            art: "kassenbon".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(bons.zusammenfassung, "1 von 4 Belegen");
    assert_eq!(
        bons.belege[0].gegenstand.as_deref(),
        Some("Sofa Fjord Ecke, Cord grün")
    );
    // Volltext im gelesenen Text, Umlaute egal.
    let text = ansicht::belege(
        &h,
        &ansicht::BelegAnfrage {
            text: "lagerstrasse".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(text.belege.len(), 1);
    assert_eq!(
        text.belege[0].fundstelle.as_deref(),
        Some("Lagerstraße 7 · 30000 Beispielstadt")
    );
    let jahr = ansicht::belege(
        &h,
        &ansicht::BelegAnfrage {
            jahr: "2025".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(jahr.belege.is_empty());
    assert_eq!(jahr.leer, "Keine Belege zu dieser Auswahl.");
    let d = ansicht::beleg(&h, bons.belege[0].id).unwrap();
    assert!(d.text.contains("Sofa Fjord Ecke"));
    assert_eq!(d.gegenstand.as_deref(), Some("Sofa Fjord Ecke, Cord grün"));
}

// ───────────────────────── Suche ─────────────────────────

fn treffer(h: &Haushalt, text: &str) -> Vec<(String, String)> {
    suche::suchen(h, text)
        .unwrap()
        .gruppen
        .into_iter()
        .flat_map(|g| {
            let titel = g.titel.clone();
            g.treffer.into_iter().map(move |t| (titel.clone(), t.titel))
        })
        .collect()
}

#[test]
fn suche_ueber_alles_gruppiert_mit_spruengen() {
    let (_d, h) = haushalt();
    // Gegenstand über Händler mit Umlaut, auch ohne Umlaut getippt.
    for eingabe in ["Möbelhaus", "moebelhaus", "MÖBEL"] {
        assert!(
            treffer(&h, eingabe).contains(&("Gegenstände".into(), "Sofa Lindholm 3-Sitzer".into())),
            "{eingabe}"
        );
    }
    // Dokument über seinen Text (Seriennummer steht nur im PDF-Text) mit Fundstelle.
    let e = suche::suchen(&h, "WK-2026-004711").unwrap();
    let doc = e.gruppen.iter().find(|g| g.titel == "Dokumente").unwrap();
    assert_eq!(doc.treffer[0].titel, "Garantieschein Wasserkocher.pdf");
    assert_eq!(doc.treffer[0].reiter.as_deref(), Some("belege"));
    assert!(
        doc.treffer[0]
            .unter
            .contains("„Seriennummer WK-2026-004711“")
    );
    // Buchungen über Betrag und Text; Sprung mit Id.
    let e = suche::suchen(&h, "39,95").unwrap();
    let b = e.gruppen.iter().find(|g| g.titel == "Buchungen").unwrap();
    assert_eq!(b.treffer[0].titel, "Onlineshop");
    assert_eq!(
        (b.treffer[0].seite.as_str(), b.treffer[0].reiter.as_deref()),
        ("geld", Some("buchungen"))
    );
    assert!(b.treffer[0].id.is_some());
    assert!(
        e.gruppen
            .iter()
            .any(|g| g.titel == "Gegenstände" && g.treffer[0].titel == "Wasserkocher")
    );
    // Viele Treffer: höchstens 6 je Gruppe und ein Hinweis.
    let e = suche::suchen(&h, "rewe").unwrap();
    let b = e.gruppen.iter().find(|g| g.titel == "Buchungen").unwrap();
    assert_eq!(b.treffer.len(), suche::JE_GRUPPE);
    assert!(b.weitere.as_deref().unwrap().starts_with("und "));
    // Zwei Wörter müssen beide passen.
    assert!(treffer(&h, "rewe quokka").is_empty());
    // Seiten, Konten, Zähler.
    assert!(treffer(&h, "energie").contains(&("Seiten".into(), "Besitz › Energie".into())));
    assert!(treffer(&h, "tagesgeld").contains(&("Konten".into(), "Tagesgeld".into())));
    assert!(treffer(&h, "1ESY").contains(&("Zähler".into(), "Strom Wohnung".into())));
    // Nichts gefunden / zu kurz.
    assert_eq!(
        suche::suchen(&h, "Quokka").unwrap().leer.as_deref(),
        Some("Nichts gefunden zu „Quokka“.")
    );
    assert!(
        suche::suchen(&h, "a")
            .unwrap()
            .leer
            .unwrap()
            .starts_with("Wonach suchen?")
    );
}

#[test]
fn suche_bleibt_bei_vielen_tausend_buchungen_schnell() {
    let (_d, h) = haushalt();
    let gem = konto(&h, "Gemeinschaftskonto");
    let schritt = h.schritt().unwrap();
    for i in 0..20_000_i64 {
        buchungen::umsatz_erfassen(
            &h,
            &NeuerUmsatz {
                konto_id: gem,
                datum: datum::lesen("2025-01-01").unwrap() + time::Duration::days(i % 600),
                betrag: Cent::new(-(i % 9000) - 100),
                gegenpartei: if i % 1000 == 7 {
                    "Bäckerei Körnchen"
                } else {
                    "Händler Allerlei"
                },
                verwendungszweck: "Kartenzahlung Filiale",
                stufe: Stufe::Gebucht,
                quelle: "test",
                kategorie: None,
            },
        )
        .unwrap();
    }
    schritt.commit().unwrap();
    let start = std::time::Instant::now();
    let e = suche::suchen(&h, "körnchen").unwrap();
    let dauer = start.elapsed();
    eprintln!("Suche über 20.000 Buchungen: {dauer:?}");
    let b = e.gruppen.iter().find(|g| g.titel == "Buchungen").unwrap();
    assert_eq!(
        b.weitere.as_deref(),
        Some("und 14 weitere – Suche genauer fassen")
    );
    // Großzügige Grenze (Testlauf ohne Optimierung, geteilter Rechner).
    assert!(dauer.as_millis() < 2000, "Suche dauerte {dauer:?}");
}

// ───────────────────────── Energie ─────────────────────────

#[test]
fn energie_hochrechnung_und_hinweis_nur_bei_deutlicher_abweichung() {
    let (_d, h) = haushalt();
    let heute = beispiel::HEUTE;
    let e = energie::ansicht(&h, heute).unwrap();
    let z = &e.zaehler[0];
    assert_eq!(z.titel, "Strom Wohnung");
    assert_eq!(
        z.tarif,
        "32,00 ct/kWh · Grundpreis 13,50 € im Monat · Abschlag 96,00 € im Monat · gültig ab 01.01.2026"
    );
    let k = z.hochrechnung.as_ref().unwrap();
    assert_eq!(k.schluessel, energie::schluessel(z.id));
    assert_eq!(
        (k.titel.as_str(), k.betrag.text.as_str()),
        ("Voraussichtliche Erstattung", "etwa 48 €")
    );
    assert_eq!(z.bewertung.as_ref().unwrap().text, "im Rahmen (4 %)");
    assert!(z.annahmen.iter().any(|a| a.contains("Jahreszeiten")));
    assert_eq!(z.ablesungen[0].verbrauch, "+ 630 kWh in 58 Tagen");
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.art != energie::ART_ABWEICHUNG)
    );

    // Teurer Tarif ab 01.07.: deutliche Nachzahlung → Hinweis in „Zu erledigen“, genau einmal.
    energie::tarif_speichern(
        &h,
        &TarifEingabe {
            zaehler_id: z.id,
            gueltig_ab: "01.07.2026".into(),
            arbeitspreis: "55,00".into(),
            grundpreis: "13,50".into(),
            grundpreis_je: "monat".into(),
            abschlag: "96,00".into(),
        },
    )
    .unwrap();
    energie::aufgaben_aktualisieren(&h, heute).unwrap();
    energie::aufgaben_aktualisieren(&h, heute).unwrap();
    let hinweise: Vec<_> = aufgaben::offene(&h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == energie::ART_ABWEICHUNG)
        .collect();
    assert_eq!(hinweise.len(), 1);
    assert!(
        hinweise[0]
            .titel
            .starts_with("Strom Wohnung: voraussichtlich")
    );
    assert!(hinweise[0].titel.ends_with("Nachzahlung"));
    let k = energie::ansicht(&h, heute).unwrap().zaehler[0]
        .hochrechnung
        .clone()
        .unwrap();
    assert_eq!(k.titel, "Voraussichtliche Nachzahlung");
    assert!(k.betrag.negativ);
    let summe: i64 = k.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(summe, k.betrag.cent);

    // Grenze höher gesetzt (Einstellung) → Hinweis erledigt sich von selbst.
    einstellungen::setzen(&h, "energie.abweichung_prozent", "90").unwrap();
    energie::aufgaben_aktualisieren(&h, heute).unwrap();
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.art != energie::ART_ABWEICHUNG)
    );
}

#[test]
fn energie_eingaben_werden_geprueft() {
    let (_d, h) = haushalt();
    let id = energie::zaehler_speichern(
        &h,
        &ZaehlerEingabe {
            art: "wasser".into(),
            name: String::new(),
            abrechnung_von: "01.01.2026".into(),
            abrechnung_bis: "31.12.2026".into(),
            ..ZaehlerEingabe::default()
        },
    )
    .unwrap();
    energie::ablesung_erfassen(&h, id, "01.03.2026", "100,5").unwrap();
    let fehler = energie::ablesung_erfassen(&h, id, "01.04.2026", "99")
        .unwrap_err()
        .to_string();
    assert!(
        fehler.contains("kleiner als am 01.03.2026 (100,5 m³)"),
        "{fehler}"
    );
    let fehler = energie::ablesung_erfassen(&h, id, "01.02.2026", "101")
        .unwrap_err()
        .to_string();
    assert!(
        fehler.contains("größer als bei der späteren Ablesung"),
        "{fehler}"
    );
    assert!(energie::ablesung_erfassen(&h, id, "01.04.2026", "viel").is_err());
    let karte = energie::ansicht(&h, beispiel::HEUTE)
        .unwrap()
        .zaehler
        .into_iter()
        .find(|z| z.id == id)
        .unwrap();
    assert_eq!(karte.titel, "Wasser");
    assert_eq!(karte.einheit, "m³");
    assert_eq!(
        karte.hinweis.as_deref(),
        Some("Noch kein Tarif eingetragen.")
    );
    assert!(karte.hochrechnung.is_none());
    assert!(
        energie::zaehler_speichern(
            &h,
            &ZaehlerEingabe {
                art: "strom".into(),
                abrechnung_von: "31.12.2026".into(),
                abrechnung_bis: "01.01.2026".into(),
                ..ZaehlerEingabe::default()
            }
        )
        .is_err()
    );
}

/// T4: Betriebe, Rechnungen der Betriebe, Steuerfälle und Nebenkostenabrechnungen – mit dem
/// Sprung, den die Bereiche lesen (Seite, Reiter, Id).
#[test]
fn t4_suche_findet_betriebe_rechnungen_steuerfaelle_und_nebenkosten() {
    let (_d, h) = haushalt();
    let finde = |text: &str, gruppe: &str| {
        suche::suchen(&h, text)
            .unwrap()
            .gruppen
            .into_iter()
            .find(|g| g.titel == gruppe)
            .unwrap_or_else(|| panic!("Gruppe {gruppe} fehlt bei „{text}“"))
            .treffer
    };
    let ziel = |t: &suche::Treffer| (t.seite.clone(), t.reiter.clone().unwrap_or_default());

    // Betrieb über Name und über Tätigkeit (mit Umlaut).
    let b = finde("Grafikdesign", "Betriebe");
    assert_eq!(b[0].titel, "Grafikdesign");
    assert_eq!(b[0].unter, "Gestaltung und Kurse · Betrieb von Lena");
    assert_eq!(ziel(&b[0]), ("steuern".into(), "betriebe".into()));
    let b = finde("Porträts", "Betriebe");
    assert_eq!(b[0].titel, "Fotografie");
    let betrieb_foto = b[0].id;

    // Rechnung über Partner, über die Nummer (auch ohne Trennzeichen) und über den Betrag.
    let r = finde("Nordlicht", "Rechnungen");
    assert_eq!(r[0].titel, "Agentur Nordlicht · RE-2026-014");
    assert_eq!(
        r[0].unter,
        "Rechnung an Kunden · Grafikdesign · 16.11.2026 · offen"
    );
    assert_eq!(r[0].betrag.as_ref().unwrap().text, "1.190,00 €");
    assert_eq!(finde("re2026014", "Rechnungen").len(), 1);
    assert_eq!(
        finde("RE-2026-011", "Rechnungen")[0].titel,
        "Beispiel GmbH · RE-2026-011"
    );
    let r = finde("Sportverein 280", "Rechnungen");
    assert_eq!(ziel(&r[0]), ("steuern".into(), "betriebe".into()));
    assert_eq!(r[0].id, betrieb_foto, "Sprung zum Betrieb der Rechnung");

    // Steuerfall über Aussteller und über die Beschreibung.
    let f = finde("Elektro Beispiel", "Steuerfälle");
    assert_eq!(f[0].titel, "Elektro Beispiel GmbH");
    assert_eq!(
        f[0].unter,
        "Handwerkerleistungen · Steuermappe Tom 2026 · Austausch Sicherungskasten"
    );
    assert_eq!(ziel(&f[0]), ("steuern".into(), "steuermappe".into()));
    assert!(f[0].id.is_some());
    // Auch über den Rechnungsbetrag, wenn nur ein Teil zählt.
    assert_eq!(
        finde("480", "Steuerfälle")[0].titel,
        "Elektro Beispiel GmbH"
    );
    let f = finde("Sommerfest", "Steuerfälle");
    assert_eq!(f[0].titel, "Tierheim Beispielstadt e. V.");
    // Fehlt der zählende Betrag, zeigt der Treffer keinen – auch nicht 0,00 €.
    let f = finde("Schornsteinfeger", "Steuerfälle");
    assert_eq!(f[0].betrag, None);

    // Nebenkostenabrechnung über Vermieter und über den Zeitraum.
    let n = finde("Musterwohnen", "Nebenkostenabrechnungen");
    assert_eq!(n[0].titel, "Musterwohnen GmbH");
    assert!(
        n[0].unter
            .starts_with("Nebenkostenabrechnung · 01.01.2025 – 31.12.2025")
    );
    assert_eq!(ziel(&n[0]), ("besitz".into(), "nebenkosten".into()));
    assert_eq!(
        finde("Nebenkostenabrechnung 2025", "Nebenkostenabrechnungen").len(),
        1
    );
    assert_eq!(finde("31.12.2025", "Nebenkostenabrechnungen").len(), 1);

    // Die Vorschau im Browser kennt dieselben Gruppen.
    let index = suche::vorschau_index(&h).unwrap();
    for gruppe in [
        "Betriebe",
        "Rechnungen",
        "Steuerfälle",
        "Nebenkostenabrechnungen",
    ] {
        assert!(index.iter().any(|e| e.gruppe == gruppe), "{gruppe}");
    }
}
