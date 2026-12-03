//! Schritt 7 · B: Kreditkarten mit Kartennummer statt IBAN, Zuordnung von Abrechnungen und
//! Exporten über die Endziffern, Bankzeichen und eigenes Bild je Konto.
//! Nur erfundene Daten (Kartennummern mit erfundenen Ziffern, IBANs mit Prüfziffer 00).

use kern::auszug::{self, KontoHinweis};
use kern::eingang::{kontoauszug, pdf};
use kern::erfassen::{
    self, KontoEingabe, bankzeichen_ansicht, konten_verwaltung, konto_loeschen, konto_speichern,
};
use kern::{Fehler, Haushalt, ansicht, aufgaben, beispiel, import};
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let tmp = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    (tmp, h)
}

fn eingabe(name: &str, art: &str, iban: &str, kartennummer: &str) -> KontoEingabe {
    KontoEingabe {
        name: name.into(),
        bank: "Erfundene Bank".into(),
        iban: iban.into(),
        kartennummer: kartennummer.into(),
        bild: String::new(),
        art: art.into(),
        besitzer: "gemeinsam".into(),
        waehrung: "EUR".into(),
        zugang: "import".into(),
        anfangsdatum: "31.10.2026".into(),
        anfangssaldo: "0,00".into(),
        haushaltskonto: true,
    }
}

fn anlegen(h: &Haushalt, e: &KontoEingabe) -> (i64, String) {
    let r = konto_speichern(h, None, e, false, HEUTE).unwrap();
    assert!(r.gespeichert, "{}", r.text);
    (r.id.unwrap(), r.text)
}

fn eintrag(h: &Haushalt, id: i64) -> erfassen::KontoEintrag {
    konten_verwaltung(h, HEUTE)
        .unwrap()
        .konten
        .into_iter()
        .find(|k| k.id == id)
        .unwrap()
}

/// Zweite Verbindung zur selben Datei, um in Tests nachzusehen.
fn db(t: &tempfile::TempDir) -> rusqlite::Connection {
    let c = rusqlite::Connection::open(t.path().join("t.hhb")).unwrap();
    c.pragma_update(None, "key", "erfunden-123").unwrap();
    c
}

fn ungueltig(e: kern::Ergebnis<erfassen::Speicherergebnis>) -> String {
    match e {
        Err(Fehler::Ungueltig(t)) => t,
        anders => panic!("Fehler erwartet, war {anders:?}"),
    }
}

/// Erfundene ganze Nummer mit stimmender Prüfziffer (zur Laufzeit gebaut).
fn ganze_nummer(anfang15: &str) -> String {
    (0..10)
        .map(|d| format!("{anfang15}{d}"))
        .find(|n| {
            let s: u32 = n
                .chars()
                .rev()
                .enumerate()
                .map(|(i, c)| {
                    let d = c.to_digit(10).unwrap();
                    if i % 2 == 1 {
                        if d * 2 > 9 { d * 2 - 9 } else { d * 2 }
                    } else {
                        d
                    }
                })
                .sum();
            s.is_multiple_of(10)
        })
        .unwrap()
}

#[test]
fn kreditkarte_mit_maskierter_nummer_wie_gemeldet() {
    // Rückmeldung: 6 Ziffern + „XXXXXX“ + 4 Ziffern ließ den IBAN-Prüfer anschlagen.
    let (_t, h) = haushalt();
    let (id, text) = anlegen(
        &h,
        &eingabe("Kreditkarte", "kreditkarte", "", "510000XXXXXX4711"),
    );
    assert_eq!(text, "Konto „Kreditkarte“ angelegt.");
    let k = eintrag(&h, id);
    assert_eq!(k.kartennummer, "5100 00•• •••• 4711");
    assert_eq!(k.nummer, "Karte 5100 00•• •••• 4711");
    assert_eq!(k.iban, "");
    // Auch die Kontenliste von Geld › Konten zeigt die Kartennummer.
    let konten = ansicht::konten(&h, HEUTE).unwrap();
    assert_eq!(konten.konten[0].nummer, "Karte 5100 00•• •••• 4711");
}

#[test]
fn kartennummer_im_feld_iban_wird_als_kartennummer_genommen() {
    let (_t, h) = haushalt();
    let (id, _) = anlegen(&h, &eingabe("Karte", "kreditkarte", "510000XXXXXX4711", ""));
    let k = eintrag(&h, id);
    assert_eq!(k.kartennummer, "5100 00•• •••• 4711");
    assert_eq!(k.iban, "");
}

#[test]
fn kartennummer_bei_girokonto_erklaert_den_weg() {
    let (_t, h) = haushalt();
    let t = ungueltig(konto_speichern(
        &h,
        None,
        &eingabe("Giro", "giro", "510000XXXXXX4711", ""),
        false,
        HEUTE,
    ));
    assert!(
        t.contains("Kartennummer") && t.contains("„Kreditkarte“"),
        "{t}"
    );
    // Eine echte IBAN geht bei einem Girokonto wie bisher; ein Kartenfeld wird ignoriert.
    let (id, _) = anlegen(
        &h,
        &eingabe(
            "Giro",
            "giro",
            "DE00 1111 2222 3333 4444 55",
            "510000XXXXXX4711",
        ),
    );
    assert_eq!(eintrag(&h, id).kartennummer, "");
}

#[test]
fn ganze_kartennummer_wird_gekuerzt_gespeichert_mit_hinweis() {
    let (t, h) = haushalt();
    let ganz = ganze_nummer("510000987654471");
    let (id, text) = anlegen(&h, &eingabe("Kreditkarte", "kreditkarte", "", &ganz));
    assert!(text.contains("nur gekürzt gespeichert"), "{text}");
    let k = eintrag(&h, id);
    assert_eq!(k.kartennummer, format!("5100 00•• •••• {}", &ganz[12..]));
    // Die Mitte steht nirgends in der Datei (zweite Verbindung, entschlüsselt gelesen).
    let alle: String = db(&t)
        .query_row(
            "SELECT group_concat(COALESCE(kartennummer, ''), '|') FROM konto",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!alle.contains("987654"));
    // Tippfehler in der ganzen Nummer fällt auf.
    let mut falsch: Vec<char> = ganz.chars().collect();
    let letzte = falsch.len() - 1;
    falsch[letzte] = if falsch[letzte] == '0' { '1' } else { '0' };
    let falsch: String = falsch.into_iter().collect();
    let t = ungueltig(konto_speichern(
        &h,
        None,
        &eingabe("K2", "kreditkarte", "", &falsch),
        false,
        HEUTE,
    ));
    assert!(t.contains("Prüfziffer"), "{t}");
}

#[test]
fn gleiche_kartennummer_nur_einmal() {
    let (_t, h) = haushalt();
    anlegen(
        &h,
        &eingabe("Karte A", "kreditkarte", "", "5100 00XX XXXX 4711"),
    );
    let t = ungueltig(konto_speichern(
        &h,
        None,
        &eingabe("Karte B", "kreditkarte", "", "510000******4711"),
        false,
        HEUTE,
    ));
    assert!(t.contains("„Karte A“"), "{t}");
}

#[test]
fn abrechnung_und_export_finden_die_karte_ueber_die_endziffern() {
    let (_t, h) = haushalt();
    let (karte, _) = anlegen(
        &h,
        &eingabe("Kreditkarte", "kreditkarte", "", "5100 00XX XXXX 4711"),
    );
    let (giro, _) = anlegen(
        &h,
        &eingabe("Giro", "giro", "DE00 1111 2222 3333 4444 55", ""),
    );
    let finden = |iban: Option<&str>, sonst: Option<&str>| {
        auszug::konto_finden(
            &h,
            &KontoHinweis {
                iban: iban.map(Into::into),
                sonstiges: sonst.map(Into::into),
            },
        )
        .unwrap()
    };
    assert_eq!(
        finden(None, Some("DKB Visa Kreditkarte 5100 **** 4711")),
        Some(karte)
    );
    assert_eq!(finden(None, Some("Mastercard •••• 4711")), Some(karte));
    assert_eq!(finden(Some("510000XXXXXX4711"), None), Some(karte));
    // Andere Endziffern oder andere Anfangsziffern: nicht diese Karte.
    assert_eq!(finden(None, Some("Visa 5100 **** 0815")), None);
    assert_eq!(finden(None, Some("Visa 4930 **** 4711")), None);
    // Die IBAN geht wie bisher.
    assert_eq!(finden(Some("DE00111122223333444455"), None), Some(giro));
    // Zwei Karten mit gleichen Endziffern: Nur mit den Anfangsziffern ist es eindeutig.
    let (zweite, _) = anlegen(
        &h,
        &eingabe("Firmenkarte", "kreditkarte", "", "4930 00XX XXXX 4711"),
    );
    assert_eq!(finden(None, Some("Karte •••• 4711")), None, "nicht raten");
    assert_eq!(finden(None, Some("Karte 4930 **** 4711")), Some(zweite));
    assert_eq!(finden(None, Some("Karte 5100 **** 4711")), Some(karte));
}

#[test]
fn kreditkartenabrechnung_als_pdf_nennt_nur_die_kartennummer() {
    let (_t, h) = haushalt();
    let (karte, _) = anlegen(
        &h,
        &eingabe("Kreditkarte", "kreditkarte", "", "5100 00XX XXXX 4711"),
    );
    let seiten = pdf::seiten_aus_text(&[
        "Erfundene Bank                              Kreditkartenabrechnung 11/2026
Tom Beispiel                                Kartennummer 5100 00XX XXXX 4711
Datum       Umsatz                                       Betrag EUR
Alter Saldo vom 20.10.2026                                   -100,00
02.11.2026  Tankstelle Nord                                   -45,10
14.11.2026  Buchhandlung am Markt                             -19,90
Neuer Saldo vom 20.11.2026                                   -165,00",
    ]);
    let gelesen = kontoauszug::lesen(&seiten).expect("Abrechnung erkannt");
    assert!(gelesen.ibans.is_empty());
    let hinweis = &gelesen.auszug.konto;
    assert!(
        hinweis.sonstiges.as_deref().unwrap().contains("4711"),
        "{hinweis:?}"
    );
    assert_eq!(auszug::konto_finden(&h, hinweis).unwrap(), Some(karte));
}

#[test]
fn dkb_kreditkarten_export_findet_die_karte() {
    let (_t, h) = haushalt();
    let (karte, _) = anlegen(
        &h,
        &eingabe("Visa", "kreditkarte", "", "4930 00XX XXXX 1234"),
    );
    let csv = "\"Karte\";\"Visa Kreditkarte 4930 **** 1234\";\n\
\"Kontostand vom 30.11.2026:\";\"-64,90 EUR\";\n\
\n\
\"Belegdatum\";\"Wertstellung\";\"Status\";\"Beschreibung\";\"Umsatztyp\";\"Betrag (€)\";\n\
\"28.11.2026\";\"29.11.2026\";\"Gebucht\";\"Tankstelle Nord\";\"Kartenzahlung\";\"-45,00\";\n\
\"20.11.2026\";\"21.11.2026\";\"Gebucht\";\"Buchhandlung am Markt\";\"Kartenzahlung\";\"-19,90\";\n";
    let e = import::einlesen(&h, csv.as_bytes(), "karte.csv", None).unwrap();
    assert!(
        e.wartend.is_empty(),
        "keine Rückfrage nach dem Konto: {}",
        e.text
    );
    assert_eq!(e.berichte.len(), 1);
    assert_eq!(e.berichte[0].konto_id, karte);
}

#[test]
fn ohne_kartennummer_fragt_zu_erledigen_nach_der_kartennummer() {
    let (_t, h) = haushalt();
    let (karte, _) = anlegen(&h, &eingabe("Kreditkarte", "kreditkarte", "", ""));
    erfassen::aufgaben_aktualisieren(&h, HEUTE).unwrap();
    let offen = aufgaben::offene(&h).unwrap();
    let a = offen
        .iter()
        .find(|a| a.art == erfassen::ART_IBAN_FEHLT)
        .expect("Rückfrage");
    assert_eq!(a.titel, "Kartennummer für Kreditkarte fehlt");
    // Mit Kartennummer erledigt sie sich.
    let mut e = eintrag(&h, karte).eingabe;
    e.kartennummer = "**** 4711".into();
    konto_speichern(&h, Some(karte), &e, false, HEUTE).unwrap();
    erfassen::aufgaben_aktualisieren(&h, HEUTE).unwrap();
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.art != erfassen::ART_IBAN_FEHLT)
    );
}

/// Kleinstes gültiges PNG-Gerüst für die Prüfung (Kopf + etwas Inhalt).
fn png_adresse() -> String {
    // „iVBORw0KGgo“ = Base64 des PNG-Kopfs.
    "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==".into()
}

#[test]
fn eigenes_bild_speichern_zeigen_entfernen() {
    let (t, h) = haushalt();
    let mut e = eingabe("Giro", "giro", "DE00 1111 2222 3333 4444 55", "");
    e.bild = png_adresse();
    let (id, _) = anlegen(&h, &e);
    assert_eq!(eintrag(&h, id).eingabe.bild, png_adresse());
    let z = bankzeichen_ansicht(&h).unwrap();
    assert_eq!(z.konten[0].bild.as_deref(), Some(png_adresse().as_str()));
    // Kein Bild: wieder das Bankzeichen.
    let mut e = eintrag(&h, id).eingabe;
    e.bild = String::new();
    let r = konto_speichern(&h, Some(id), &e, false, HEUTE).unwrap();
    assert!(r.text.contains("Bild"), "{}", r.text);
    assert_eq!(bankzeichen_ansicht(&h).unwrap().konten[0].bild, None);
    // Kein Bild-Ersatz wie GIF oder Text.
    let mut e = eintrag(&h, id).eingabe;
    e.bild = "data:text/plain;base64,VG9t".into();
    assert!(konto_speichern(&h, Some(id), &e, false, HEUTE).is_err());
    // Löschen eines Kontos nimmt das Bild mit.
    let mut e = eingabe("Neu", "giro", "", "");
    e.bild = png_adresse();
    let (neu, _) = anlegen(&h, &e);
    konto_loeschen(&h, neu).unwrap();
    let rest: i64 = db(&t)
        .query_row("SELECT count(*) FROM konto_bild", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rest, 0);
}

#[test]
fn beispielhaushalt_kreditkarte_mit_kartennummer_und_bankzeichen() {
    let tmp = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&tmp.path().join("b.hhb")).unwrap();
    let v = konten_verwaltung(&h, HEUTE).unwrap();
    let kk = v.konten.iter().find(|k| k.name == "Kreditkarte").unwrap();
    assert_eq!(kk.kartennummer, "5100 00•• •••• 4711");
    assert_eq!(kk.iban, "");
    let z = bankzeichen_ansicht(&h).unwrap();
    let kuerzel: Vec<(&str, &str)> = z
        .konten
        .iter()
        .map(|b| (b.konto.as_str(), b.kuerzel.as_str()))
        .collect();
    assert_eq!(
        kuerzel,
        vec![
            ("Gemeinschaftskonto", "S"),
            ("Girokonto Tom", "DKB"),
            ("Girokonto Lena", "CB"),
            ("Tagesgeld", "OB"),
            ("Kreditkarte", "CF"),
            ("Bargeld", "€"),
        ]
    );
    // Die Abrechnung der Karte im Eingang findet ihr Konto über die Kartennummer.
    let hinweis = KontoHinweis {
        iban: None,
        sonstiges: Some("Kartennummer 5100 00XX XXXX 4711".into()),
    };
    assert_eq!(auszug::konto_finden(&h, &hinweis).unwrap(), Some(kk.id));
    // Keine Rückfrage nach IBAN oder Kartennummer.
    erfassen::aufgaben_aktualisieren(&h, HEUTE).unwrap();
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.art != erfassen::ART_IBAN_FEHLT)
    );
}
