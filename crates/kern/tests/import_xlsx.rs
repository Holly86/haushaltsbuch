//! U1 · Excel-Exporte (`.xlsx`) im Import. Alle Dateien werden im Test erzeugt: aus den erfundenen
//! CSV-Beispielen in `tests/daten/import/` (IBANs mit Prüfziffer 00) entsteht dieselbe Tabelle als
//! Excel-Datei – Daten als Seriennummer, Beträge als Zahl, Texte als gemeinsame Zeichenketten
//! oder als Text in der Zelle.

use kern::auszug::Saldenprobe;
use kern::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use kern::datei::Quelle;
use kern::{Cent, Haushalt, aufgaben, eingang, import, rechnen};
use rusqlite::{Connection, params};
use std::io::Write;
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

// ───────────────────────── Excel-Dateien erzeugen ─────────────────────────

const KOPF: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main""#;
/// Zellformate: 0 = Standard, 1 = Datum, 2 = Datum mit Uhrzeit (eigenes Format), 3 = Betrag.
const FORMATE: &str = r##"<numFmts count="2"><numFmt numFmtId="164" formatCode="dd/mm/yyyy\ hh:mm:ss"/><numFmt numFmtId="165" formatCode="#,##0.00\ [$€-407];[Red]\-#,##0.00\ [$€-407]"/></numFmts><cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/><xf numFmtId="165"/></cellXfs>"##;

fn xml_text(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Spalte 0 → „A“, 26 → „AA“.
fn spaltenname(mut nr: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (nr % 26) as u8) as char);
        if nr < 26 {
            return name;
        }
        nr = nr / 26 - 1;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum System {
    Ab1900,
    Ab1904,
}

/// Seriennummer eines Tages, wie Excel sie schreibt.
fn seriennummer(tag: Date, system: System) -> i64 {
    match system {
        System::Ab1900 => (tag - date!(1899 - 12 - 30)).whole_days(),
        System::Ab1904 => (tag - date!(1904 - 01 - 01)).whole_days(),
    }
}

fn nur_ziffern(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

/// „30.11.2026“, „30.11.26“ oder „2026-11-30“ → Tag.
fn als_tag(t: &str) -> Option<Date> {
    let (j, m, d) = if let [d, m, j] = t.split('.').collect::<Vec<_>>()[..] {
        (j, m, d)
    } else if let [j, m, d] = t.split('-').collect::<Vec<_>>()[..] {
        if j.len() != 4 {
            return None;
        }
        (j, m, d)
    } else {
        return None;
    };
    if ![j, m, d].iter().all(|x| nur_ziffern(x)) || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let jahr: i32 = match j.len() {
        4 => j.parse().ok()?,
        2 => 2000 + j.parse::<i32>().ok()?,
        _ => return None,
    };
    Date::from_calendar_date(
        jahr,
        time::Month::try_from(m.parse::<u8>().ok()?).ok()?,
        d.parse().ok()?,
    )
    .ok()
}

/// „-1.234,56“, „612,40 €“ (deutsch) oder „-7.5“ (englisch) → Zahl, wie sie in der Datei steht.
fn als_zahl(t: &str, englisch: bool) -> Option<String> {
    let t = t.strip_suffix(" €").unwrap_or(t);
    let (vorzeichen, rest) = match t.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", t),
    };
    let (ganz, bruch) = if englisch {
        rest.split_once('.')?
    } else {
        rest.split_once(',')?
    };
    let ganz = if englisch {
        ganz.to_string()
    } else {
        ganz.replace('.', "")
    };
    if !nur_ziffern(&ganz) || !nur_ziffern(bruch) || bruch.len() > 2 {
        return None;
    }
    // Wie Excel: ohne überflüssige Nullen („-300“ statt „-300.00“, „612.4“ statt „612.40“).
    let bruch = bruch.trim_end_matches('0');
    Some(if bruch.is_empty() {
        format!("{vorzeichen}{ganz}")
    } else {
        format!("{vorzeichen}{ganz}.{bruch}")
    })
}

struct Bauer {
    system: System,
    zeichenketten: Vec<String>,
    /// Jeder wievielte Text steht direkt in der Zelle statt in den gemeinsamen Zeichenketten.
    zaehler: usize,
}

impl Bauer {
    fn text_zelle(&mut self, bezug: &str, t: &str) -> String {
        self.zaehler += 1;
        if self.zaehler.is_multiple_of(3) {
            return format!(
                r#"<c r="{bezug}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                xml_text(t)
            );
        }
        let nr = match self.zeichenketten.iter().position(|z| z == t) {
            Some(nr) => nr,
            None => {
                self.zeichenketten.push(t.to_string());
                self.zeichenketten.len() - 1
            }
        };
        format!(r#"<c r="{bezug}" t="s"><v>{nr}</v></c>"#)
    }

    fn zelle(&mut self, bezug: &str, t: &str, englisch: bool) -> String {
        if t.is_empty() {
            // Leere Zellen stehen in Excel-Dateien gar nicht drin.
            return String::new();
        }
        if let Some(tag) = als_tag(t) {
            return format!(
                r#"<c r="{bezug}" s="1"><v>{}</v></c>"#,
                seriennummer(tag, self.system)
            );
        }
        // „2026-11-05 12:30:10“ → Seriennummer mit Uhrzeit als Bruchteil des Tages.
        if let Some((d, uhr)) = t.split_once(' ')
            && let Some(tag) = als_tag(d)
            && let [h, m, s] = uhr.split(':').collect::<Vec<_>>()[..]
            && let (Ok(h), Ok(m), Ok(s)) = (h.parse::<u64>(), m.parse::<u64>(), s.parse::<u64>())
        {
            let bruch = (h * 3600 + m * 60 + s) * 1_000_000_000_000 / 86_400;
            return format!(
                r#"<c r="{bezug}" s="2"><v>{}.{bruch:012}</v></c>"#,
                seriennummer(tag, self.system)
            );
        }
        if let Some(zahl) = als_zahl(t, englisch) {
            return format!(r#"<c r="{bezug}" s="3"><v>{zahl}</v></c>"#);
        }
        self.text_zelle(bezug, t)
    }

    fn blatt(&mut self, zeilen: &[Vec<String>], englisch: bool) -> String {
        let mut daten = String::new();
        for (z, zeile) in zeilen.iter().enumerate() {
            let zellen: String = zeile
                .iter()
                .enumerate()
                .map(|(s, t)| self.zelle(&format!("{}{}", spaltenname(s), z + 1), t, englisch))
                .collect();
            // Auch ganz leere Zeilen fehlen in der Datei.
            if !zellen.is_empty() {
                daten.push_str(&format!(r#"<row r="{}">{zellen}</row>"#, z + 1));
            }
        }
        format!("{KOPF}<worksheet {NS}><sheetData>{daten}</sheetData></worksheet>")
    }
}

fn packen(teile: &[(String, String)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt: zip::write::FileOptions<'_, '_, ()> =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, inhalt) in teile {
        zip.start_file(name.as_str(), opt).unwrap();
        zip.write_all(inhalt.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Ein Blatt für [`xlsx`]: Name, Zeilen, Beträge englisch geschrieben?
type Blatt<'a> = (&'a str, Vec<Vec<String>>, bool);

/// Baut eine `.xlsx`-Datei aus Blättern mit Textzeilen.
fn xlsx(blaetter: &[Blatt<'_>], system: System) -> Vec<u8> {
    let mut bauer = Bauer {
        system,
        zeichenketten: vec![],
        zaehler: 0,
    };
    let mut teile = Vec::new();
    let mut liste = String::new();
    let mut bezuege = String::new();
    for (i, (name, zeilen, englisch)) in blaetter.iter().enumerate() {
        let nr = i + 1;
        liste.push_str(&format!(
            r#"<sheet name="{}" sheetId="{nr}" r:id="rId{nr}"/>"#,
            xml_text(name)
        ));
        bezuege.push_str(&format!(
            r#"<Relationship Id="rId{nr}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{nr}.xml"/>"#
        ));
        teile.push((
            format!("xl/worksheets/sheet{nr}.xml"),
            bauer.blatt(zeilen, *englisch),
        ));
    }
    let zeichenketten: String = bauer
        .zeichenketten
        .iter()
        .map(|z| format!(r#"<si><t xml:space="preserve">{}</t></si>"#, xml_text(z)))
        .collect();
    let datumssystem = if system == System::Ab1904 {
        r#"<workbookPr date1904="1"/>"#
    } else {
        ""
    };
    teile.extend([
        (
            "[Content_Types].xml".to_string(),
            format!(r#"{KOPF}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#),
        ),
        (
            "xl/workbook.xml".to_string(),
            format!(
                r#"{KOPF}<workbook {NS} xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">{datumssystem}<sheets>{liste}</sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_string(),
            format!(
                r#"{KOPF}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{bezuege}</Relationships>"#
            ),
        ),
        (
            "xl/styles.xml".to_string(),
            format!("{KOPF}<styleSheet {NS}>{FORMATE}</styleSheet>"),
        ),
        (
            "xl/sharedStrings.xml".to_string(),
            format!("{KOPF}<sst {NS}>{zeichenketten}</sst>"),
        ),
    ]);
    packen(&teile)
}

/// Zeilen einer CSV-Beispieldatei (UTF-8 mit oder ohne BOM, sonst Windows-1252/Latin-1).
fn csv_zeilen(name: &str) -> (Vec<Vec<String>>, bool) {
    let bytes = datei(name);
    let roh = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    let text = match std::str::from_utf8(roh) {
        Ok(t) => t.to_string(),
        Err(_) => roh.iter().map(|b| *b as char).collect(),
    };
    let erste = text.lines().find(|z| !z.trim().is_empty()).unwrap();
    let trenner = (*b";\t,")
        .into_iter()
        .max_by_key(|t| erste.bytes().filter(|b| b == t).count())
        .unwrap();
    let mut leser = csv::ReaderBuilder::new()
        .delimiter(trenner)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let zeilen = leser
        .records()
        .map(|s| s.unwrap().iter().map(|z| z.to_string()).collect())
        .collect();
    (zeilen, trenner == b',')
}

/// Dieselbe Tabelle wie die CSV-Beispieldatei, als Excel-Datei mit einem Blatt.
fn als_xlsx(name: &str, system: System) -> Vec<u8> {
    let (zeilen, englisch) = csv_zeilen(name);
    xlsx(&[("Umsätze", zeilen, englisch)], system)
}

// ───────────────────────── Haushalt für die Tests ─────────────────────────

struct Test {
    _tmp: tempfile::TempDir,
    pfad: PathBuf,
    h: Haushalt,
    gem: i64,
    tom: i64,
}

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
    }
}

/// (Tag, Cent, Gegenpartei, Stufe) je Umsatz eines Kontos.
fn umsaetze(t: &Test, konto: i64) -> Vec<(String, i64, String, String)> {
    let c = db(&t.pfad);
    let mut stmt = c
        .prepare(
            "SELECT datum, betrag_cent, gegenpartei, stufe FROM umsatz
             WHERE konto_id = ?1 ORDER BY datum, betrag_cent, id",
        )
        .unwrap();
    stmt.query_map(params![konto], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn stand(t: &Test, konto: i64, tag: Date) -> i64 {
    rechnen::kontostand(&t.h, konto, tag).unwrap().betrag.cent
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

// ───────────────────────── Tests ─────────────────────────

#[test]
fn gleicher_export_als_csv_und_als_xlsx_gibt_dasselbe_ergebnis() {
    for name in [
        "sparkasse-csv-camt.csv",
        "finanzguru.csv",
        "dkb.csv",
        "commerzbank.csv",
        "finanzblick.csv",
        "n26.csv",
        "revolut.csv",
    ] {
        let aus_csv = import::lesen(&datei(name), name).unwrap();
        assert!(!aus_csv.auszuege.is_empty(), "{name}");
        for system in [System::Ab1900, System::Ab1904] {
            let excel = als_xlsx(name, system);
            assert!(import::erkennen(&excel, "export.xlsx"), "{name}");
            let aus_xlsx = import::lesen(&excel, "export.xlsx").unwrap();
            assert_eq!(aus_xlsx, aus_csv, "{name}");
        }
    }
}

#[test]
fn abnahme_1_import_zweimal_keine_dublette_mit_xlsx() {
    let t = haushalt();
    let sparkasse = als_xlsx("sparkasse-csv-camt.csv", System::Ab1900);
    let finanzguru = als_xlsx("finanzguru.csv", System::Ab1900);

    // 1. Bank-Export als Excel-Datei: eine Vormerkung am 28.11.
    let e = import::einlesen(&t.h, &sparkasse, "umsaetze.xlsx", None).unwrap();
    assert_eq!(e.kennung, "csv-sparkasse");
    assert_eq!((e.berichte[0].neu, e.berichte[0].schon_vorhanden), (9, 0));
    let liste = umsaetze(&t, t.gem);
    assert!(liste.iter().any(|u| u.2 == "Bäckerei Krume"));
    assert_eq!(liste.iter().filter(|u| u.3 == "vorgemerkt").count(), 1);

    // Dieselbe Excel-Datei noch einmal: keine Dublette.
    let e = import::einlesen(&t.h, &sparkasse, "umsaetze.xlsx", None).unwrap();
    assert_eq!(
        (e.berichte[0].neu, e.berichte[0].schon_vorhanden),
        (0, 9),
        "{}",
        e.text
    );
    assert_eq!(umsaetze(&t, t.gem), liste);

    // Derselbe Export als CSV: auch nichts Neues – Excel und CSV sind dieselbe Quelle.
    let e = import::einlesen(
        &t.h,
        &datei("sparkasse-csv-camt.csv"),
        "sparkasse-csv-camt.csv",
        None,
    )
    .unwrap();
    assert_eq!((e.berichte[0].neu, e.berichte[0].schon_vorhanden), (0, 9));
    assert_eq!(umsaetze(&t, t.gem), liste);

    // 2. Finanzguru als Excel-Datei (mehrere Konten): Vormerkung jetzt gebucht, nur die Apotheke neu.
    let e = import::einlesen(&t.h, &finanzguru, "finanzguru.xlsx", None).unwrap();
    assert_eq!(e.kennung, "csv-finanzguru");
    let gem = e.berichte.iter().find(|b| b.konto_id == t.gem).unwrap();
    assert_eq!(
        (gem.neu, gem.schon_vorhanden, gem.vormerkungen_gebucht),
        (1, 7, 1),
        "{}",
        gem.text
    );
    assert!(e.berichte.iter().any(|b| b.konto_id == t.tom && b.neu == 2));

    // 3. Kontoauszug (camt.053): alles schon da, Saldenprobe stimmt.
    let e = import::einlesen(
        &t.h,
        &datei("camt053-gemeinschaftskonto.xml"),
        "auszug.xml",
        None,
    )
    .unwrap();
    let b = &e.berichte[0];
    assert_eq!((b.neu, b.schon_vorhanden), (0, 10), "{}", b.text);
    assert_eq!(b.saldenprobe, Saldenprobe::Stimmt);

    let liste = umsaetze(&t, t.gem);
    assert_eq!(liste.len(), 10, "jede Buchung genau einmal: {liste:#?}");
    assert!(liste.iter().all(|u| u.3 == "nachgewiesen"));
    assert_eq!(stand(&t, t.gem, date!(2026 - 11 - 30)), 162_392);

    // Alles noch einmal, als Excel und als CSV: nichts Neues, Kontostand unverändert.
    for (inhalt, name) in [
        (&sparkasse, "umsaetze.xlsx"),
        (&finanzguru, "finanzguru.xlsx"),
        (&datei("finanzguru.csv"), "finanzguru.csv"),
    ] {
        let e = import::einlesen(&t.h, inhalt, name, None).unwrap();
        assert!(e.berichte.iter().all(|b| b.neu == 0), "{name}: {}", e.text);
    }
    assert_eq!(umsaetze(&t, t.gem).len(), 10);
    assert_eq!(stand(&t, t.gem, date!(2026 - 11 - 30)), 162_392);
}

#[test]
fn xlsx_mit_kontostand_im_vorspann_saldenprobe_wie_bei_csv() {
    // DKB: Konto und Kontostand stehen über der Kopfzeile, eine Zeile ist vorgemerkt.
    let t = haushalt();
    let mit_csv = haushalt();
    let e = import::einlesen(
        &t.h,
        &als_xlsx("dkb.csv", System::Ab1900),
        "umsaetze.xlsx",
        None,
    )
    .unwrap();
    let c = import::einlesen(&mit_csv.h, &datei("dkb.csv"), "dkb.csv", None).unwrap();
    assert_eq!(e.kennung, "csv-dkb");
    assert_eq!(e.berichte.len(), 1);
    assert_eq!(e.berichte[0].konto_id, t.tom);
    assert_eq!(e.berichte[0].saldenprobe, c.berichte[0].saldenprobe);
    assert_eq!(e.berichte[0].text, c.berichte[0].text);
    assert_eq!(umsaetze(&t, t.tom), umsaetze(&mit_csv, mit_csv.tom));
    assert_eq!(
        stand(&t, t.tom, date!(2026 - 11 - 30)),
        stand(&mit_csv, mit_csv.tom, date!(2026 - 11 - 30))
    );
}

/// Kassenbuch mit unbekannten Spalten: Monatswechsel, Schalttag 2028, krumme Beträge.
fn kassenbuch() -> Vec<Vec<String>> {
    vec![
        s(&["Kassenbuch Tom und Lena (erfunden)"]),
        s(&[]),
        s(&["Tag", "Vorgang", "Partner", "Soll", "Haben", "Bemerkung"]),
        s(&[
            "30.11.2026",
            "Einkauf",
            "Bäckerei Krume",
            "12,30",
            "",
            "Brötchen & Kuchen",
        ]),
        s(&["01.12.2026", "Einzahlung", "Lena", "", "0,30", ""]),
        s(&[
            "28.02.2028",
            "Einkauf",
            "Blumenladen Tulpe",
            "0,10",
            "",
            "Strauß <klein>",
        ]),
        s(&["29.02.2028", "Einkauf", "Blumenladen Tulpe", "0,20", "", ""]),
        s(&[
            "01.03.2028",
            "Einkauf",
            "Eiscafe Kugel",
            "1.234,56",
            "",
            "Sommerfest",
        ]),
    ]
}

#[test]
fn unbekannte_spalten_in_xlsx_vorschlag_bestaetigen_und_merken() {
    let t = haushalt();
    for system in [System::Ab1900, System::Ab1904] {
        let excel = xlsx(&[("Kasse", kassenbuch(), false)], system);
        let v = import::spalten_vorschlag_aus(&t.h, &excel, "kasse.xlsx").unwrap();
        assert_eq!(
            v.spalten,
            ["Tag", "Vorgang", "Partner", "Soll", "Haben", "Bemerkung"]
        );
        let z = &v.zuordnung;
        assert_eq!(
            (z.datum, z.soll, z.haben, z.gegenpartei),
            (Some(0), Some(3), Some(4), Some(2))
        );
        assert!(v.probe.bereit, "{}", v.probe.text);
        assert_eq!(v.probe.text, "Alle 5 Zeilen lesbar.");
        // Seriennummern sind Tage geworden (Monatswechsel, Schalttag), Zahlen genaue Cent.
        let zeile = |i: usize| {
            let p = &v.probe.zeilen[i];
            (p.datum.clone(), p.betrag.as_ref().unwrap().cent)
        };
        assert_eq!(zeile(0), ("30.11.2026".to_string(), -1230));
        assert_eq!(zeile(1), ("01.12.2026".to_string(), 30));
        assert_eq!(zeile(2), ("28.02.2028".to_string(), -10));
        assert_eq!(zeile(3), ("29.02.2028".to_string(), -20));
        assert_eq!(zeile(4), ("01.03.2028".to_string(), -123_456));
        assert_eq!(v.probe.zeilen[0].verwendungszweck, "Brötchen & Kuchen");
    }

    let excel = xlsx(&[("Kasse", kassenbuch(), false)], System::Ab1900);
    let e = import::einlesen(&t.h, &excel, "kasse.xlsx", None).unwrap();
    assert_eq!(
        (e.format.as_str(), e.kennung.as_str()),
        ("Excel-Export", "xlsx")
    );
    let v = e.spalten_vorschlag.expect("Vorschlag");
    assert!(umsaetze(&t, t.gem).is_empty(), "noch nichts gebucht");

    // Bestätigen: gemerkt und gelesen. Kein Konto in der Datei → Rückfrage.
    let e = import::zuordnung_bestaetigen(&t.h, &excel, None, &v.zuordnung).unwrap();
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
    let liste = umsaetze(&t, t.gem);
    assert_eq!(
        liste
            .iter()
            .map(|u| (u.0.as_str(), u.1))
            .collect::<Vec<_>>(),
        [
            ("2026-11-30", -1230),
            ("2026-12-01", 30),
            ("2028-02-28", -10),
            ("2028-02-29", -20),
            ("2028-03-01", -123_456),
        ]
    );
    // 0,10 + 0,20 + 12,30 + 1.234,56 − 0,30 – in ganzen Cent, ohne Rundungsrest.
    assert_eq!(
        stand(&t, t.gem, date!(2028 - 03 - 01)),
        100_000 - 1230 + 30 - 10 - 20 - 123_456
    );

    // Dieselbe Kopfzeile wieder – als Excel oder als CSV: ohne Rückfrage zu den Spalten.
    let e = import::einlesen(&t.h, &excel, "kasse.xlsx", None).unwrap();
    assert!(e.spalten_vorschlag.is_none());
    let csv = "Tag;Vorgang;Partner;Soll;Haben;Bemerkung\n02.03.2028;Einkauf;Eiscafe Kugel;3,20;;\n03.03.2028;Einkauf;Eiscafe Kugel;3,20;;\n";
    let e = import::einlesen(&t.h, csv.as_bytes(), "kasse.csv", None).unwrap();
    assert!(
        e.spalten_vorschlag.is_none(),
        "Zuordnung gilt für dieselben Spalten"
    );
}

#[test]
fn rechenreste_aus_excel_werden_genaue_cent() {
    // So stehen 0,1 + 0,2 und ähnliche Werte wirklich in Excel-Dateien.
    let zeile = |nr: usize, tag: i64, wert: &str| {
        format!(
            r#"<row r="{nr}"><c r="A{nr}" s="1"><v>{tag}</v></c><c r="B{nr}" t="inlineStr"><is><t>Posten {nr}</t></is></c><c r="C{nr}"><v>{wert}</v></c></row>"#
        )
    };
    let daten = [
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Tag</t></is></c><c r="B1" t="inlineStr"><is><t>Partner</t></is></c><c r="C1" t="inlineStr"><is><t>Betrag</t></is></c></row>"#.to_string(),
        zeile(2, 46356, "-12.3"),
        zeile(3, 46356, "0.30000000000000004"),
        zeile(4, 46357, "-12.300000000000001"),
        zeile(5, 46357, "-54.119999999999997"),
        zeile(6, 46357, "1.5E1"),
        zeile(7, 46357, "-0.07"),
    ]
    .concat();
    let excel = packen(&[
        (
            "xl/workbook.xml".to_string(),
            format!(
                r#"{KOPF}<workbook {NS} xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Tabelle1" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/styles.xml".to_string(),
            format!("{KOPF}<styleSheet {NS}>{FORMATE}</styleSheet>"),
        ),
        (
            "xl/worksheets/sheet1.xml".to_string(),
            format!("{KOPF}<worksheet {NS}><sheetData>{daten}</sheetData></worksheet>"),
        ),
    ]);
    let t = haushalt();
    let v = import::spalten_vorschlag_aus(&t.h, &excel, "reste.xlsx").unwrap();
    assert!(v.probe.bereit, "{}", v.probe.text);
    let e = import::zuordnung_bestaetigen(&t.h, &excel, None, &v.zuordnung).unwrap();
    let frage = e.wartend[0].aufgabe_id;
    aufgaben::beantworten(&t.h, frage, Some(&format!("konto:{}", t.gem)), Quelle::Hand).unwrap();
    let mut cent: Vec<i64> = umsaetze(&t, t.gem).iter().map(|u| u.1).collect();
    cent.sort_unstable();
    assert_eq!(cent, [-5412, -1230, -1230, -7, 30, 1500]);
}

#[test]
fn mehrere_blaetter_das_blatt_mit_umsaetzen_wird_gelesen_und_genannt() {
    let t = haushalt();
    let (zeilen, _) = csv_zeilen("sparkasse-csv-camt.csv");
    let deckblatt = vec![
        s(&["Export für Tom und Lena"]),
        s(&["erstellt am", "30.11.2026"]),
    ];
    let hilfe = vec![
        s(&["Spalte", "Bedeutung", "Beispiel"]),
        s(&["Betrag", "Minus heißt Ausgang", "-1,00"]),
        s(&["Info", "gebucht oder vorgemerkt", "Umsatz gebucht"]),
    ];
    let excel = xlsx(
        &[
            ("Deckblatt", deckblatt, false),
            ("Erklärung", hilfe, false),
            ("Umsätze November", zeilen, false),
        ],
        System::Ab1900,
    );
    let e = import::einlesen(&t.h, &excel, "export.xlsx", None).unwrap();
    assert_eq!(e.kennung, "csv-sparkasse");
    assert_eq!(e.berichte[0].neu, 9);
    assert_eq!(
        e.hinweise,
        ["Die Excel-Datei hat 3 Blätter. Gelesen wurde das Blatt „Umsätze November“."]
    );
    // Dasselbe als einzelnes Blatt: schon vorhanden, kein Hinweis.
    let e = import::einlesen(
        &t.h,
        &als_xlsx("sparkasse-csv-camt.csv", System::Ab1900),
        "export.xlsx",
        None,
    )
    .unwrap();
    assert_eq!((e.berichte[0].neu, e.berichte[0].schon_vorhanden), (0, 9));
    assert!(e.hinweise.is_empty());
}

#[test]
fn altes_xls_verschluesselt_und_defekt_geben_einen_verstaendlichen_satz() {
    let t = haushalt();
    let ole = [0xD0u8, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    let utf16 = |t: &str| -> Vec<u8> { t.encode_utf16().flat_map(u16::to_le_bytes).collect() };

    let mut alt = ole.to_vec();
    alt.extend([0u8; 512]);
    alt.extend(utf16("Workbook"));
    assert!(import::erkennen(&alt, "umsaetze.xls"));
    let satz = import::einlesen(&t.h, &alt, "umsaetze.xls", None)
        .unwrap_err()
        .to_string();
    assert!(
        satz.contains("altes") || satz.contains("alten Format (.xls)"),
        "{satz}"
    );
    assert!(
        satz.contains("Bitte als CSV oder .xlsx exportieren"),
        "{satz}"
    );

    let mut geschuetzt = ole.to_vec();
    geschuetzt.extend([0u8; 512]);
    geschuetzt.extend(utf16("EncryptedPackage"));
    assert!(import::erkennen(&geschuetzt, "umsaetze.xlsx"));
    let satz = import::einlesen(&t.h, &geschuetzt, "umsaetze.xlsx", None)
        .unwrap_err()
        .to_string();
    assert!(satz.contains("Kennwort"), "{satz}");

    let gut = als_xlsx("sparkasse-csv-camt.csv", System::Ab1900);
    let halb = &gut[..gut.len() / 2];
    assert!(import::erkennen(halb, "umsaetze.xlsx"));
    let satz = import::einlesen(&t.h, halb, "umsaetze.xlsx", None)
        .unwrap_err()
        .to_string();
    assert!(satz.contains("beschädigt oder unvollständig"), "{satz}");

    // Eine Excel-Datei ohne Tabelle ist kein Export (sie kann ein gewöhnliches Dokument sein).
    let ohne = xlsx(
        &[("Notiz", vec![s(&["Nur ein Satz für Tom und Lena."])], false)],
        System::Ab1900,
    );
    assert!(!import::erkennen(&ohne, "notiz.xlsx"));
    // Andere ZIP-Dateien und Word-Dateien bleiben, was sie waren.
    assert!(!import::erkennen(
        &packen(&[("liesmich.txt".to_string(), "Hallo".to_string())]),
        "archiv.zip"
    ));
    assert!(umsaetze(&t, t.gem).is_empty(), "nichts gebucht");
}

#[test]
fn xlsx_im_eingang_wird_gebucht_und_das_original_bleibt() {
    let t = haushalt();
    let excel = als_xlsx("sparkasse-csv-camt.csv", System::Ab1900);
    let v = eingang::aufnehmen(&t.h, &excel, "umsaetze.xlsx").unwrap();
    assert_eq!(umsaetze(&t, t.gem).len(), 9, "{}", v.text);
    assert_eq!(
        eingang::original(&t.h, v.dokument_id).unwrap().1,
        excel,
        "das Original bleibt abrufbar"
    );

    // Altes .xls im Eingang: nichts gebucht, der Satz sagt, was zu tun ist.
    let mut alt = vec![0xD0u8, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    alt.extend([0u8; 600]);
    let v = eingang::aufnehmen(&t.h, &alt, "alt.xls").unwrap();
    assert!(
        v.text.contains("Bitte als CSV oder .xlsx exportieren"),
        "{}",
        v.text
    );
    assert_eq!(umsaetze(&t, t.gem).len(), 9);
}
