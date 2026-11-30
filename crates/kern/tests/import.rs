//! AP1 · Import von Exporten und dieselbe Buchung aus mehreren Quellen.
//! Alle Dateien in `tests/daten/import/` sind erfunden (IBANs mit Prüfziffer 00).

use kern::auszug::Saldenprobe;
use kern::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use kern::datei::Quelle;
use kern::{Cent, Haushalt, aufgaben, import, rechnen};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};
use time::Date;
use time::macros::date;

const PASSPHRASE: &str = "erfunden-123";
const GEM: &str = "DE00 2505 0180 0000 1111 01";
const TOM: &str = "DE00 1203 0000 0000 2222 02";
const LENA: &str = "DE00 2504 0066 0000 3333 03";

fn datei(name: &str) -> Vec<u8> {
    let pfad = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/daten/import")
        .join(name);
    std::fs::read(&pfad).unwrap_or_else(|_| panic!("Testdatei {name} fehlt"))
}

struct Test {
    _tmp: tempfile::TempDir,
    pfad: PathBuf,
    h: Haushalt,
    gem: i64,
    tom: i64,
    lena: i64,
}

/// Zweite Verbindung zur selben Datei, um in Tests nachzusehen und IBANs zu setzen.
fn db(pfad: &Path) -> Connection {
    let c = Connection::open(pfad).unwrap();
    c.pragma_update(None, "key", PASSPHRASE).unwrap();
    c
}

fn konto(h: &Haushalt, name: &str, bank: &str, anfang: i64) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name,
            bank,
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::Import,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 10 - 31),
            anfangssaldo: Cent::new(anfang),
        },
    )
    .unwrap()
}

fn haushalt() -> Test {
    let tmp = tempfile::tempdir().unwrap();
    let pfad = tmp.path().join("t.hhb");
    let h = Haushalt::anlegen(&pfad, PASSPHRASE, "Test").unwrap();
    let gem = konto(&h, "Gemeinschaftskonto", "Sparkasse", 100_000);
    let tom = konto(&h, "Girokonto Tom", "DKB", 0);
    let lena = konto(&h, "Girokonto Lena", "Commerzbank", 0);
    let c = db(&pfad);
    for (id, iban) in [(gem, GEM), (tom, TOM), (lena, LENA)] {
        c.execute(
            "UPDATE konto SET iban = ?1 WHERE id = ?2",
            params![iban, id],
        )
        .unwrap();
    }
    Test {
        _tmp: tmp,
        pfad,
        h,
        gem,
        tom,
        lena,
    }
}

#[derive(Debug, PartialEq, Eq)]
struct U {
    datum: String,
    cent: i64,
    gegenpartei: String,
    stufe: String,
    mandat: Option<String>,
}

fn umsaetze(t: &Test, konto: i64) -> Vec<U> {
    let c = db(&t.pfad);
    let mut stmt = c
        .prepare(
            "SELECT datum, betrag_cent, gegenpartei, stufe, mandatsreferenz FROM umsatz
             WHERE konto_id = ?1 ORDER BY datum, betrag_cent, id",
        )
        .unwrap();
    stmt.query_map(params![konto], |r| {
        Ok(U {
            datum: r.get(0)?,
            cent: r.get(1)?,
            gegenpartei: r.get(2)?,
            stufe: r.get(3)?,
            mandat: r.get(4)?,
        })
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn stand(t: &Test, konto: i64, tag: Date) -> i64 {
    rechnen::kontostand(&t.h, konto, tag).unwrap().betrag.cent
}

fn einlesen(t: &Test, name: &str) -> import::ImportErgebnis {
    import::einlesen(&t.h, &datei(name), name, None).unwrap()
}

/// Erwartete Umsätze im Gemeinschaftskonto im November (aus allen drei Quellen zusammen).
const NOVEMBER_GEM: i64 =
    180_000 - 124_000 - 4_812 - 480 - 480 - 2_990 + 51_800 - 30_000 - 5_412 - 1_234;

#[test]
fn abnahmefall_1_dieselbe_buchung_aus_drei_quellen() {
    let t = haushalt();

    // 1. Bank-CSV der Sparkasse (Windows-1252), Stand 29.11.: eine Vormerkung am 28.11.
    let e = einlesen(&t, "sparkasse-csv-camt.csv");
    assert_eq!(e.kennung, "csv-sparkasse");
    assert_eq!(e.berichte.len(), 1);
    assert_eq!((e.berichte[0].neu, e.berichte[0].schon_vorhanden), (9, 0));
    let liste = umsaetze(&t, t.gem);
    assert!(
        liste.iter().any(|u| u.gegenpartei == "Bäckerei Krume"),
        "Umlaute aus Windows-1252 richtig gelesen"
    );
    assert_eq!(liste.iter().filter(|u| u.stufe == "vorgemerkt").count(), 1);

    // 2. Finanzguru (UTF-8 mit BOM, mehrere Konten), Stand 30.11.: Vormerkung jetzt gebucht,
    //    Texte anders geschrieben, Fitnessstudio mit anderem Tag und Mandatsreferenz.
    let e = einlesen(&t, "finanzguru.csv");
    assert_eq!(e.kennung, "csv-finanzguru");
    let gem = e.berichte.iter().find(|b| b.konto_id == t.gem).unwrap();
    assert_eq!(
        (gem.neu, gem.schon_vorhanden, gem.vormerkungen_gebucht),
        (1, 7, 1),
        "nur die Apotheke am 30.11. ist neu: {}",
        gem.text
    );
    assert!(gem.ergaenzt >= 1, "Mandatsreferenz ergänzt: {}", gem.text);
    assert!(e.berichte.iter().any(|b| b.konto_id == t.tom && b.neu == 2));
    assert_eq!(e.wartend.len(), 1, "Tagesgeld Extra ist unbekannt");

    // 3. camt.053 (Kontoauszug): alles schon da, Saldenprobe stimmt, alles nachgewiesen.
    let e = einlesen(&t, "camt053-gemeinschaftskonto.xml");
    assert_eq!(e.kennung, "camt053");
    let b = &e.berichte[0];
    assert_eq!((b.neu, b.schon_vorhanden), (0, 10), "{}", b.text);
    assert_eq!(b.saldenprobe, Saldenprobe::Stimmt);
    assert_eq!(b.nachweis_bis, Some(date!(2026 - 11 - 30)));

    let liste = umsaetze(&t, t.gem);
    assert_eq!(liste.len(), 10, "jede Buchung genau einmal: {liste:#?}");
    assert!(liste.iter().all(|u| u.stufe == "nachgewiesen"));
    assert_eq!(
        liste.iter().filter(|u| u.cent == -480).count(),
        2,
        "zwei echte gleiche Käufe bleiben zwei"
    );
    let fitness = liste.iter().find(|u| u.cent == -2_990).unwrap();
    assert_eq!(
        fitness.mandat.as_deref(),
        Some("FIT-0815"),
        "nichts geht verloren"
    );
    assert_eq!(fitness.datum, "2026-11-16", "Tag laut Kontoauszug");
    let rewe = liste.iter().find(|u| u.cent == -5_412).unwrap();
    assert_eq!(
        rewe.datum, "2026-11-30",
        "Vormerkung vom 28.11. am 30.11. gebucht"
    );

    // Stichtag inklusive: Umsätze vom 30.11. zählen am 30.11., nicht am 29.11.
    assert_eq!(
        stand(&t, t.gem, date!(2026 - 11 - 30)),
        100_000 + NOVEMBER_GEM
    );
    assert_eq!(stand(&t, t.gem, date!(2026 - 11 - 30)), 162_392);
    assert_eq!(
        stand(&t, t.gem, date!(2026 - 11 - 29)),
        162_392 + 5_412 + 1_234
    );

    // Alle drei noch einmal: nichts Neues.
    for name in [
        "sparkasse-csv-camt.csv",
        "finanzguru.csv",
        "camt053-gemeinschaftskonto.xml",
    ] {
        let e = einlesen(&t, name);
        assert!(e.berichte.iter().all(|b| b.neu == 0), "{name}: {}", e.text);
    }
    assert_eq!(umsaetze(&t, t.gem).len(), 10);
    assert_eq!(stand(&t, t.gem, date!(2026 - 11 - 30)), 162_392);
}

#[test]
fn abnahmefall_1_andere_reihenfolge_gleiches_ergebnis() {
    let t = haushalt();
    for name in [
        "camt053-gemeinschaftskonto.xml",
        "finanzguru.csv",
        "sparkasse-csv-camt.csv",
    ] {
        einlesen(&t, name);
    }
    let liste = umsaetze(&t, t.gem);
    assert_eq!(liste.len(), 10, "{liste:#?}");
    assert!(liste.iter().all(|u| u.stufe == "nachgewiesen"));
    assert_eq!(stand(&t, t.gem, date!(2026 - 11 - 30)), 162_392);
}

#[test]
fn zwei_gleiche_kaeufe_bleiben_zwei_auch_wenn_eine_quelle_nur_einen_kennt() {
    let t = haushalt();
    // Sparkasse kennt beide Bäckerei-Käufe, ein Export aus einer zweiten Quelle nur einen.
    einlesen(&t, "sparkasse-csv-camt.csv");
    let csv = "Buchungstag;Referenzkonto;Name Referenzkonto;Betrag;Waehrung;Beguenstigter/Auftraggeber;Verwendungszweck\n\
               03.11.2026;DE00250501800000111101;Gemeinschaftskonto;-4,80;EUR;Bäckerei Krume;Kartenzahlung\n\
               04.11.2026;DE00250501800000111101;Gemeinschaftskonto;-4,80;EUR;Bäckerei Krume;Kartenzahlung\n";
    let e = import::einlesen(&t.h, csv.as_bytes(), "fg.csv", None).unwrap();
    // Zwei vorhandene Käufe am 03.11.: der vom 04.11. (anderer Buchungstag derselben Quelle)
    // bekommt den zweiten.
    assert_eq!((e.berichte[0].neu, e.berichte[0].schon_vorhanden), (0, 2));
    // Ein dritter gleicher Kauf ist wirklich neu.
    let csv3 = format!(
        "{csv}05.11.2026;DE00250501800000111101;Gemeinschaftskonto;-4,80;EUR;Bäckerei Krume;Kartenzahlung\n"
    );
    let e = import::einlesen(&t.h, csv3.as_bytes(), "fg.csv", None).unwrap();
    assert_eq!((e.berichte[0].neu, e.berichte[0].schon_vorhanden), (1, 2));
    assert_eq!(
        umsaetze(&t, t.gem)
            .iter()
            .filter(|u| u.cent == -480)
            .count(),
        3
    );
}

#[test]
fn verschiedene_haendler_mit_gleichem_betrag_bleiben_getrennt() {
    let t = haushalt();
    let a = "Buchungstag;Referenzkonto;Betrag;Beguenstigter/Auftraggeber;Verwendungszweck\n\
             10.11.2026;DE00250501800000111101;-20,00;Kino Beispiel;Karten\n";
    let b = "Buchungstag;Referenzkonto;Betrag;Beguenstigter/Auftraggeber;Verwendungszweck\n\
             11.11.2026;DE00250501800000111101;-20,00;Blumenladen Rose;Strauß\n";
    import::einlesen(&t.h, a.as_bytes(), "a.csv", None).unwrap();
    let e = import::einlesen(&t.h, b.as_bytes(), "b.csv", None).unwrap();
    assert_eq!(e.berichte[0].neu, 1);
    // Mehr als drei Tage Abstand: auch bei gleichem Text eine neue Buchung (Einstellung).
    let c = "Buchungstag;Referenzkonto;Betrag;Beguenstigter/Auftraggeber;Verwendungszweck\n\
             15.11.2026;DE00250501800000111101;-20,00;Kino Beispiel;Karten\n";
    assert_eq!(
        import::einlesen(&t.h, c.as_bytes(), "c.csv", None)
            .unwrap()
            .berichte[0]
            .neu,
        1
    );
    kern::einstellungen::setzen(&t.h, "import.abgleich_tage", "5").unwrap();
    let d = "Buchungstag;Referenzkonto;Betrag;Beguenstigter/Auftraggeber;Verwendungszweck\n\
             15.11.2026;DE00250501800000111101;-20,00;KINO BEISPIEL;Karten\n\
             10.11.2026;DE00250501800000111101;-20,00;KINO BEISPIEL;Karten\n";
    let e = import::einlesen(&t.h, d.as_bytes(), "d.csv", None).unwrap();
    assert_eq!((e.berichte[0].neu, e.berichte[0].schon_vorhanden), (0, 2));
}

#[test]
fn dkb_mit_vormerkung_kontostand_und_entfallener_vormerkung() {
    let t = haushalt();
    let e = einlesen(&t, "dkb.csv");
    assert_eq!(e.kennung, "csv-dkb");
    let b = &e.berichte[0];
    assert_eq!(b.konto_id, t.tom, "Konto über die IBAN im Vorspann");
    assert_eq!(b.neu, 5);
    let liste = umsaetze(&t, t.tom);
    let gehalt = liste.iter().find(|u| u.cent == 315_000).unwrap();
    assert_eq!(
        gehalt.gegenpartei, "Muster GmbH",
        "Eingang: Zahlungspflichtige*r"
    );
    let tanken = liste.iter().find(|u| u.cent == -6_240).unwrap();
    assert_eq!(
        (tanken.stufe.as_str(), tanken.datum.as_str()),
        ("vorgemerkt", "2026-11-29")
    );
    assert_eq!(
        liste
            .iter()
            .find(|u| u.cent == -4_499)
            .unwrap()
            .mandat
            .as_deref(),
        Some("MOB-4711")
    );

    // Späterer Export derselben Bank ohne die Vormerkung (Zahlung abgebrochen): sie entfällt.
    let ohne = String::from_utf8(datei("dkb.csv"))
        .unwrap()
        .lines()
        .filter(|z| !z.contains("Vorgemerkt"))
        .collect::<Vec<_>>()
        .join("\n");
    let e = import::einlesen(&t.h, ohne.as_bytes(), "dkb2.csv", None).unwrap();
    assert_eq!(e.berichte[0].vormerkungen_entfallen, 1, "{}", e.text);
    assert_eq!(e.berichte[0].neu, 0);
    assert!(umsaetze(&t, t.tom).iter().all(|u| u.cent != -6_240));
}

#[test]
fn commerzbank_gegenpartei_und_sepa_angaben_aus_dem_text() {
    let t = haushalt();
    let e = einlesen(&t, "commerzbank.csv");
    assert_eq!(e.kennung, "csv-commerzbank");
    assert_eq!(e.berichte[0].konto_id, t.lena);
    assert_eq!(e.berichte[0].neu, 4);
    let liste = umsaetze(&t, t.lena);
    let verein = liste.iter().find(|u| u.cent == -2_400).unwrap();
    assert_eq!(verein.gegenpartei, "Büchereiverein Süd");
    assert_eq!(verein.mandat.as_deref(), Some("BUE-12"));
    assert_eq!(
        liste
            .iter()
            .find(|u| u.cent == 189_000)
            .unwrap()
            .gegenpartei,
        "Beispiel AG Gehalt 11/2026"
    );
    // Stichtag 30.11. inklusive
    assert_eq!(
        stand(&t, t.lena, date!(2026 - 11 - 30)),
        189_000 - 8_055 - 12_000 - 2_400
    );
    assert_eq!(
        stand(&t, t.lena, date!(2026 - 11 - 29)),
        189_000 - 8_055 - 12_000
    );
}

#[test]
fn konto_unbekannt_rueckfrage_neues_konto_und_gemerkt() {
    let t = haushalt();
    let e = einlesen(&t, "finanzguru.csv");
    assert_eq!(e.wartend.len(), 1);
    let offen = aufgaben::offene(&t.h).unwrap();
    let frage = offen
        .iter()
        .find(|a| a.art == "import.konto_zuordnen")
        .expect("Rückfrage gemeldet");
    assert_eq!(frage.id, e.wartend[0].aufgabe_id);
    assert!(
        frage.text.contains("DE00 5001 0517 0000 7777 07"),
        "{}",
        frage.text
    );
    assert!(
        frage
            .antworten
            .iter()
            .any(|a| a.kennung == format!("konto:{}", t.gem))
    );
    let neu = frage.antworten.iter().find(|a| a.kennung == "neu").unwrap();
    assert_eq!(neu.text, "Neues Konto „Tagesgeld Extra“ anlegen");

    aufgaben::beantworten(&t.h, frage.id, Some("neu"), Quelle::Hand).unwrap();
    assert!(
        aufgaben::offene(&t.h)
            .unwrap()
            .iter()
            .all(|a| a.art != "import.konto_zuordnen")
    );
    let c = db(&t.pfad);
    let (id, art, iban): (i64, String, String) = c
        .query_row(
            "SELECT id, art, iban FROM konto WHERE name = 'Tagesgeld Extra'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(art, "tagesgeld");
    assert_eq!(iban, "DE00500105170000777707");
    assert_eq!(umsaetze(&t, id).len(), 2);
    // Ohne Kontostand im Export: Rückfrage, den Anfangsstand einzutragen.
    assert!(
        aufgaben::offene(&t.h)
            .unwrap()
            .iter()
            .any(|a| a.art == "import.anfangsstand")
    );

    // Nächster Export: Konto wird jetzt gefunden, keine neue Rückfrage, nichts doppelt.
    let e = einlesen(&t, "finanzguru.csv");
    assert!(e.wartend.is_empty());
    assert_eq!(umsaetze(&t, id).len(), 2);
}

#[test]
fn konto_ohne_iban_wird_nach_antwort_gemerkt() {
    let t = haushalt();
    let e = einlesen(&t, "n26.csv");
    assert_eq!(e.kennung, "csv-n26");
    assert_eq!(e.wartend.len(), 2, "Hauptkonto und Space: {}", e.text);
    let offen = aufgaben::offene(&t.h).unwrap();
    let haupt = offen
        .iter()
        .find(|a| a.text.contains("N26 Main Account"))
        .unwrap();
    aufgaben::beantworten(
        &t.h,
        haupt.id,
        Some(&format!("konto:{}", t.tom)),
        Quelle::Hand,
    )
    .unwrap();
    let liste = umsaetze(&t, t.tom);
    assert_eq!(liste.len(), 4);
    assert!(
        liste.iter().any(|u| u.cent == -123_456),
        "Punkt als Dezimalzeichen"
    );
    assert!(liste.iter().any(|u| u.gegenpartei == "Café Hafen"));
    // Erneut: Hauptkonto direkt gebucht (gemerkt), der Space fragt weiter.
    let e = einlesen(&t, "n26.csv");
    assert_eq!(e.berichte.len(), 1);
    assert_eq!(e.berichte[0].neu, 0);
    assert_eq!(e.wartend.len(), 1);
    assert_eq!(
        aufgaben::offene(&t.h)
            .unwrap()
            .iter()
            .filter(|a| a.art == "import.konto_zuordnen")
            .count(),
        1,
        "dieselbe Rückfrage, nicht zweimal"
    );
}

#[test]
fn revolut_je_waehrung_ein_auszug() {
    let g = import::lesen(&datei("revolut.csv"), "revolut.csv").unwrap();
    assert_eq!(g.kennung, "csv-revolut");
    assert_eq!(g.auszuege.len(), 2);
    let eur = g.auszuege.iter().find(|a| a.waehrung == "EUR").unwrap();
    let usd = g.auszuege.iter().find(|a| a.waehrung == "USD").unwrap();
    assert_eq!(eur.konto.sonstiges.as_deref(), Some("Revolut Current EUR"));
    assert_eq!(usd.konto.sonstiges.as_deref(), Some("Revolut Current USD"));
    assert_eq!(eur.umsaetze.len(), 4, "zurückgenommene Zahlung fehlt");
    assert!(
        eur.umsaetze.iter().any(|u| u.betrag == Cent::new(-10_050)),
        "Gebühr abgezogen"
    );
    let offen = eur.umsaetze.iter().find(|u| u.vorgemerkt).unwrap();
    assert_eq!(offen.datum, date!(2026 - 11 - 29));
    assert_eq!(eur.endsaldo, Some(Cent::new(8_150)));
    assert_eq!(usd.endsaldo, Some(Cent::new(7_480)));
    assert_eq!(g.kontonamen[0], "Revolut Current EUR");
}

#[test]
fn finanzblick_und_camt_im_zip() {
    let g = import::lesen(&datei("finanzblick.csv"), "fb.csv").unwrap();
    assert_eq!(g.kennung, "csv-finanzblick");
    assert_eq!(g.auszuege[0].umsaetze.len(), 2);
    assert_eq!(g.auszuege[0].konto, kern::auszug::KontoHinweis::default());

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("2026-11.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    std::io::Write::write_all(&mut zip, &datei("camt053-gemeinschaftskonto.xml")).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(import::erkennen(&bytes, "auszuege.zip"));
    let g = import::lesen(&bytes, "auszuege.zip").unwrap();
    assert_eq!(g.kennung, "camt053");
    let a = &g.auszuege[0];
    assert_eq!(a.umsaetze.len(), 10);
    assert_eq!(
        (a.anfangssaldo, a.endsaldo),
        (Some(Cent::new(100_000)), Some(Cent::new(162_392)))
    );
    assert_eq!(
        a.umsaetze[3].gegenpartei, "Bäckerei Krume",
        "Zeichenverweis &#228;"
    );
    let fit = a
        .umsaetze
        .iter()
        .find(|u| u.betrag == Cent::new(-2_990))
        .unwrap();
    assert_eq!(fit.glaeubiger_id.as_deref(), Some("DE00ZZZ00000012345"));
}

#[test]
fn erkennen_unterscheidet_exporte_von_anderem() {
    for name in [
        "sparkasse-csv-camt.csv",
        "finanzguru.csv",
        "camt053-gemeinschaftskonto.xml",
        "dkb.csv",
        "commerzbank.csv",
        "n26.csv",
        "revolut.csv",
        "finanzblick.csv",
        "unbekannt.csv",
    ] {
        assert!(import::erkennen(&datei(name), name), "{name}");
    }
    assert!(!import::erkennen(b"%PDF-1.7 ...", "auszug.pdf"));
    assert!(!import::erkennen(
        b"<html><body>Hallo</body></html>",
        "seite.xml"
    ));
    assert!(!import::erkennen(
        b"Liebe Lena,\nbis morgen.\n",
        "brief.txt"
    ));
}

#[test]
fn unbekanntes_csv_vorschlag_bestaetigen_und_merken() {
    let t = haushalt();
    let inhalt = datei("unbekannt.csv");
    let e = import::einlesen(&t.h, &inhalt, "kasse.csv", None).unwrap();
    assert!(e.berichte.is_empty() && e.wartend.is_empty());
    let v = e.spalten_vorschlag.expect("Vorschlag");
    assert_eq!(
        v.spalten,
        ["Tag", "Vorgang", "Partner", "Soll", "Haben", "Bemerkung"]
    );
    let z = &v.zuordnung;
    assert_eq!(
        (z.datum, z.soll, z.haben, z.gegenpartei, z.verwendungszweck),
        (Some(0), Some(3), Some(4), Some(2), Some(5))
    );
    assert!(v.probe.bereit, "{}", v.probe.text);
    assert_eq!(v.probe.zeilen[1].betrag.as_ref().unwrap().text, "−12,60 €");
    assert_eq!(v.probe.text, "Alle 3 Zeilen lesbar.");

    // Ohne Datum geht es nicht.
    let mut kaputt = v.zuordnung.clone();
    kaputt.datum = None;
    assert!(import::zuordnung_bestaetigen(&t.h, &inhalt, None, &kaputt).is_err());

    // Bestätigen: gemerkt und gelesen. Kein Konto in der Datei → Rückfrage.
    let e = import::zuordnung_bestaetigen(&t.h, &inhalt, None, &v.zuordnung).unwrap();
    assert_eq!(e.wartend.len(), 1);
    let frage = aufgaben::offene(&t.h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == "import.konto_zuordnen")
        .unwrap();
    aufgaben::beantworten(
        &t.h,
        frage.id,
        Some(&format!("konto:{}", t.gem)),
        Quelle::Hand,
    )
    .unwrap();
    assert_eq!(umsaetze(&t, t.gem).len(), 3);

    // Dieselbe Kopfzeile wieder: ohne Rückfrage zu den Spalten.
    let e = import::einlesen(&t.h, &inhalt, "kasse.csv", None).unwrap();
    assert!(e.spalten_vorschlag.is_none());
    assert_eq!(
        e.wartend.len(),
        1,
        "ohne Kontoangabe wird jedes Mal gefragt"
    );
}

#[test]
fn spaltenzuordnung_fuer_ein_dokument_im_eingang() {
    let t = haushalt();
    let c = db(&t.pfad);
    let inhalt = datei("unbekannt.csv");
    c.execute(
        "INSERT INTO dokument(dateiname, medientyp, groesse, hash, inhalt, eingegangen)
         VALUES ('kasse.csv', 'text/csv', ?1, 'abc', ?2, '2026-11-30T10:00:00Z')",
        params![inhalt.len() as i64, inhalt],
    )
    .unwrap();
    let dok = c.last_insert_rowid();
    let v = import::spalten_vorschlag(&t.h, dok).unwrap();
    assert_eq!(v.dateiname, "kasse.csv");
    let mut z = v.zuordnung.clone();
    z.buchungstext = None;
    z.verwendungszweck = Some(1);
    let p = import::spalten_probe(&t.h, dok, &z).unwrap();
    assert_eq!(p.zeilen[0].verwendungszweck, "Einzahlung");
    // Ein Original im Eingang wird nach dem Bestätigen vom Eingang weiterverarbeitet:
    // Das Konto ist unbekannt, also fragt der Eingang nach (eine Rückfrage, am Dokument).
    let e = import::spalten_bestaetigen(&t.h, dok, &z).unwrap();
    assert!(e.wartend.is_empty());
    // Die bestätigte Zuordnung wird beim nächsten Mal vorgeschlagen.
    assert_eq!(import::spalten_vorschlag(&t.h, dok).unwrap().zuordnung, z);
    let fragen: Vec<_> = aufgaben::offene(&t.h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art.ends_with("konto_zuordnen"))
        .collect();
    assert_eq!(fragen.len(), 1, "genau eine Rückfrage zum Konto");
    assert_eq!(fragen[0].art, "eingang.konto_zuordnen");
    assert_eq!(fragen[0].bezug.as_ref().map(|b| b.id), Some(dok));
}

#[test]
fn umsatz_am_monatsende_und_auszug_bis_zum_stichtag() {
    let t = haushalt();
    // Kontoauszug bis 30.11.: Der Umsatz vom 30.11. ist drin, der Nachweis gilt bis einschließlich 30.11.
    let e = einlesen(&t, "camt053-gemeinschaftskonto.xml");
    assert_eq!(e.berichte[0].nachweis_bis, Some(date!(2026 - 11 - 30)));
    assert_eq!(stand(&t, t.gem, date!(2026 - 11 - 30)), 162_392);
    assert_eq!(stand(&t, t.gem, date!(2026 - 10 - 31)), 100_000);
    // Export mit Buchung am 01.12. (nach dem Auszug): neu, Stand am 30.11. unverändert.
    let dez = "Buchungstag;Referenzkonto;Betrag;Beguenstigter/Auftraggeber;Verwendungszweck\n\
               01.12.2026;DE00250501800000111101;-1.240,00;Hausverwaltung Beispiel;Miete 12/2026\n";
    let e = import::einlesen(&t.h, dez.as_bytes(), "dez.csv", None).unwrap();
    assert_eq!(
        e.berichte[0].neu, 1,
        "Miete Dezember ist nicht die vom November"
    );
    assert_eq!(stand(&t, t.gem, date!(2026 - 11 - 30)), 162_392);
    assert_eq!(stand(&t, t.gem, date!(2026 - 12 - 01)), 162_392 - 124_000);
}

/// P3: Die IBAN der Gegenseite wird gelesen – je nach Richtung das Konto des Empfängers oder des
/// Zahlers, nie das eigene Konto.
#[test]
fn iban_der_gegenseite_aus_camt_je_nach_richtung() {
    let g = import::lesen(&datei("camt053-gemeinschaftskonto.xml"), "a.xml").unwrap();
    let a = &g.auszuege[0];
    let fit = a
        .umsaetze
        .iter()
        .find(|u| u.betrag == Cent::new(-2_990))
        .unwrap();
    assert_eq!(
        fit.gegen_iban.as_deref(),
        Some("DE00200505500000666606"),
        "Ausgang: Konto des Empfängers, ohne Leerzeichen"
    );
    let kindergeld = a
        .umsaetze
        .iter()
        .find(|u| u.betrag == Cent::new(51_800))
        .unwrap();
    assert_eq!(
        kindergeld.gegen_iban.as_deref(),
        Some("DE00760000000000777707"),
        "Eingang: Konto des Zahlers"
    );
    let miete = a
        .umsaetze
        .iter()
        .find(|u| u.betrag == Cent::new(-124_000))
        .unwrap();
    assert_eq!(miete.gegen_iban, None, "ohne Angabe bleibt das Feld leer");
}

#[test]
fn iban_der_gegenseite_aus_csv_profilen_und_gespeichert() {
    let g = import::lesen(&datei("dkb.csv"), "dkb.csv").unwrap();
    let mobilfunk = g.auszuege[0]
        .umsaetze
        .iter()
        .find(|u| u.betrag == Cent::new(-4_499))
        .unwrap();
    assert_eq!(
        mobilfunk.gegen_iban.as_deref(),
        Some("DE00300000000000131313")
    );
    let g = import::lesen(&datei("n26.csv"), "n26.csv").unwrap();
    assert!(
        g.auszuege
            .iter()
            .flat_map(|a| &a.umsaetze)
            .any(|u| u.gegen_iban.as_deref() == Some("DE00250400660000333303"))
    );
    let g = import::lesen(&datei("finanzblick.csv"), "fb.csv").unwrap();
    assert_eq!(
        g.auszuege[0].umsaetze[1].gegen_iban.as_deref(),
        Some("DE00250500000000101010")
    );

    // Beim Buchen landet sie am Umsatz.
    let t = haushalt();
    einlesen(&t, "sparkasse-csv-camt.csv");
    let iban: Option<String> = db(&t.pfad)
        .query_row(
            "SELECT gegen_iban FROM umsatz WHERE konto_id = ?1 AND betrag_cent = -30000",
            [t.gem],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(iban.as_deref(), Some("ES0000730100500044440404"));
}

#[test]
fn spaltenvorschlag_kennt_die_iban_der_gegenseite() {
    let t = haushalt();
    let csv = "Datum;Betrag;Name;IBAN Gegenkonto;Eigenes Konto\n\
               30.11.2026;-12,00;Verein Beispiel;DE00 1001 0010 0000 8888 08;Hauskasse\n";
    let v = import::spalten_vorschlag_aus(&t.h, csv.as_bytes(), "kasse.csv").unwrap();
    assert_eq!(v.zuordnung.gegen_iban, Some(3));
    assert_eq!(v.zuordnung.konto, Some(4));
    assert!(v.rollen.iter().any(|r| r.kennung == "gegen_iban"));
    let g = import::lesen_mit_zuordnung(csv.as_bytes(), &v.zuordnung).unwrap();
    assert_eq!(
        g.auszuege[0].umsaetze[0].gegen_iban.as_deref(),
        Some("DE00100100100000888808")
    );
}
