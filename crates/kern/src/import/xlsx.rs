//! U1 · Excel-Exporte (`.xlsx`) als Tabelle lesen – mit `zip` und `quick-xml`, ohne weitere
//! Bibliothek. Ergebnis ist dieselbe [`Tabelle`], die der CSV-Leser liefert; Profile,
//! Spaltenzuordnung, Dubletten und Saldenprobe greifen dadurch unverändert.
//!
//! Gelesen werden: `xl/workbook.xml` (Blätter, Datumssystem), `xl/_rels/workbook.xml.rels`,
//! `xl/sharedStrings.xml` (auch Rich-Text), `xl/styles.xml` (welche Zellen ein Datum zeigen) und
//! die Blätter unter `xl/worksheets/`.
//!
//! **Zahlen laufen nie über Fließkomma.** Der Text aus der Datei (`-12.3`, `1.5E-2`,
//! `0.30000000000000004`) wird dezimal gelesen, auf die 15 Stellen gekürzt, die Excel selbst
//! höchstens anzeigt (so verschwinden die Rechenreste, die Excel in die Datei schreibt), und so
//! als Text wiedergegeben, wie ihn die Betragsleser erwarten (`-12,3`).

use super::profile;
use super::tabelle::{self, Tabelle};
use super::text::{self, Dezimal};
use crate::{Ergebnis, Fehler};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::HashMap;
use std::io::Read;
use time::{Date, Duration, Month};

/// Was für eine Tabellendatei das ist (an den ersten Bytes und am Inhalt erkannt).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// `.xlsx`/`.xlsm`: ZIP mit `xl/workbook.xml`.
    Xlsx,
    /// Altes Binärformat `.xls`.
    Alt,
    /// Mit Kennwort geschützte Excel-Datei.
    Verschluesselt,
    /// Andere Tabellenformate, die nicht gelesen werden (`.xlsb`, `.ods`).
    Fremd,
}

const OLE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// Obergrenzen gegen übergroße oder böswillige Dateien.
const MAX_TEIL: u64 = 256 * 1024 * 1024;
const MAX_SPALTEN: usize = 16_384;
const MAX_ZELLEN: usize = 5_000_000;

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn enthaelt(inhalt: &[u8], muster: &[u8]) -> bool {
    inhalt.windows(muster.len()).any(|f| f == muster)
}

/// Namen aller Einträge eines ZIP-Archivs (klein geschrieben), ohne etwas auszupacken.
fn zip_namen(inhalt: &[u8]) -> Option<Vec<String>> {
    let mut archiv = zip::ZipArchive::new(std::io::Cursor::new(inhalt)).ok()?;
    let mut namen = Vec::new();
    for i in 0..archiv.len() {
        // Ein Eintrag, der sich nicht öffnen lässt (z. B. verschlüsselt), zählt nur nicht mit.
        if let Ok(datei) = archiv.by_index_raw(i) {
            namen.push(
                datei
                    .name()
                    .map(|n| n.into_owned())
                    .unwrap_or_default()
                    .to_lowercase(),
            );
        }
    }
    Some(namen)
}

/// Ist das eine Excel-Datei (oder eine verwandte Tabellendatei)? `None` = nein.
pub fn art(inhalt: &[u8], dateiname: &str) -> Option<Art> {
    let klein = dateiname.to_lowercase();
    if inhalt.starts_with(&OLE) {
        let excel_name = [".xls", ".xlsx", ".xlsm", ".xlt"]
            .iter()
            .any(|e| klein.ends_with(e));
        if enthaelt(inhalt, &utf16("EncryptedPackage")) {
            // Auch geschützte Word-Dateien sehen so aus: nur mit Excel-Endung ist es unsere.
            return excel_name.then_some(Art::Verschluesselt);
        }
        if excel_name || enthaelt(inhalt, &utf16("Workbook")) {
            return Some(Art::Alt);
        }
        return None;
    }
    if !inhalt.starts_with(b"PK\x03\x04") {
        return None;
    }
    let Some(namen) = zip_namen(inhalt) else {
        // ZIP-Anfang, aber kein lesbares Archiv: nur mit Excel-Endung ist es unsere Sache.
        return (klein.ends_with(".xlsx") || klein.ends_with(".xlsm")).then_some(Art::Xlsx);
    };
    if namen.iter().any(|n| n == "xl/workbook.xml") {
        Some(Art::Xlsx)
    } else if namen.iter().any(|n| n == "xl/workbook.bin")
        || (klein.ends_with(".ods") && namen.iter().any(|n| n == "content.xml"))
    {
        Some(Art::Fremd)
    } else if (klein.ends_with(".xlsx") || klein.ends_with(".xlsm"))
        && !namen
            .iter()
            .any(|n| n.ends_with(".xml") && !n.contains('/'))
    {
        // Heißt wie eine Excel-Datei, hat aber keine Arbeitsmappe: beschädigt.
        Some(Art::Xlsx)
    } else {
        None
    }
}

fn defekt() -> Fehler {
    Fehler::Ungueltig(
        "Diese Excel-Datei lässt sich nicht lesen – sie ist beschädigt oder unvollständig. \
         Bitte noch einmal exportieren (als .xlsx oder CSV)."
            .into(),
    )
}

/// Verständlicher Satz für Tabellendateien, die nicht gelesen werden.
pub fn nicht_lesbar(art: Art) -> Fehler {
    Fehler::Ungueltig(match art {
        Art::Xlsx => return defekt(),
        Art::Alt => "Das ist eine Excel-Datei im alten Format (.xls). Dieses Format liest das \
                     Programm nicht. Bitte als CSV oder .xlsx exportieren – oder die Datei in \
                     Excel öffnen und als .xlsx speichern."
            .into(),
        Art::Verschluesselt => "Diese Excel-Datei ist mit einem Kennwort geschützt und lässt sich \
                                deshalb nicht lesen. Bitte in Excel ohne Kennwort speichern oder \
                                als CSV exportieren."
            .into(),
        Art::Fremd => "Dieses Tabellenformat liest das Programm nicht. Bitte als CSV oder .xlsx \
                       exportieren."
            .into(),
    })
}

// ───────────────────────── Zahlen ohne Fließkomma ─────────────────────────

/// Dezimalzahl aus dem Text der Datei: Ziffernfolge mit Vorzeichen und Zahl der Nachkommastellen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dezimalzahl {
    negativ: bool,
    /// Alle Ziffern ohne führende Nullen (mindestens „0“).
    ziffern: String,
    nachkomma: usize,
}

/// So viele Stellen zeigt Excel höchstens; was dahinter steht, sind Rechenreste.
const STELLEN: usize = 15;

impl Dezimalzahl {
    /// Liest `-12.3`, `1234`, `.5`, `1.5E-2`, `0.30000000000000004`. `None`, wenn es keine Zahl ist.
    pub fn lesen(roh: &str) -> Option<Self> {
        let t = roh.trim();
        let (negativ, t) = match t.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, t.strip_prefix('+').unwrap_or(t)),
        };
        let (mantisse, exponent) = match t.split_once(['e', 'E']) {
            Some((m, e)) => (m, e.parse::<i32>().ok()?),
            None => (t, 0),
        };
        if exponent.abs() > 40 {
            return None;
        }
        let (ganz, bruch) = mantisse.split_once('.').unwrap_or((mantisse, ""));
        if (ganz.is_empty() && bruch.is_empty())
            || ganz.len() + bruch.len() > 60
            || !ganz.bytes().all(|b| b.is_ascii_digit())
            || !bruch.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let mut ziffern: Vec<u8> = ganz.bytes().chain(bruch.bytes()).collect();
        let mut nachkomma = bruch.len() as i32 - exponent;
        if nachkomma < 0 {
            ziffern.extend(std::iter::repeat_n(b'0', (-nachkomma) as usize));
            nachkomma = 0;
        }
        let mut nachkomma = nachkomma as usize;
        let fuehrend = ziffern.iter().take_while(|z| **z == b'0').count();
        ziffern.drain(..fuehrend);
        // Auf 15 Stellen kürzen – aber nur hinter dem Komma, ganze Stellen bleiben, wie sie sind.
        let zu_viel = ziffern.len().saturating_sub(STELLEN).min(nachkomma);
        if zu_viel > 0 {
            let behalten = ziffern.len() - zu_viel;
            let aufrunden = ziffern[behalten] >= b'5';
            ziffern.truncate(behalten);
            nachkomma -= zu_viel;
            if aufrunden {
                let mut i = ziffern.len();
                loop {
                    if i == 0 {
                        ziffern.insert(0, b'1');
                        break;
                    }
                    i -= 1;
                    if ziffern[i] == b'9' {
                        ziffern[i] = b'0';
                    } else {
                        ziffern[i] += 1;
                        break;
                    }
                }
            }
        }
        while nachkomma > 0 && ziffern.last() == Some(&b'0') {
            ziffern.pop();
            nachkomma -= 1;
        }
        // Nach dem Kürzen können wieder Nullen vorn stehen (0,0…0 gerundet).
        if ziffern.iter().all(|z| *z == b'0') {
            return Some(Self {
                negativ: false,
                ziffern: "0".into(),
                nachkomma: 0,
            });
        }
        Some(Self {
            negativ,
            ziffern: String::from_utf8(ziffern).ok()?,
            nachkomma,
        })
    }

    /// Ganze Stellen und Nachkommastellen als Ziffernfolgen (ohne Vorzeichen).
    fn teile(&self) -> (String, String) {
        let n = self.ziffern.len();
        if n > self.nachkomma {
            let (g, b) = self.ziffern.split_at(n - self.nachkomma);
            (g.to_string(), b.to_string())
        } else {
            (
                "0".into(),
                format!("{}{}", "0".repeat(self.nachkomma - n), self.ziffern),
            )
        }
    }

    /// Als Text ohne Tausenderzeichen: `-1234,5` (deutsch) oder `-1234.5` (englisch).
    pub fn als_text(&self, stil: Dezimal) -> String {
        let (ganz, bruch) = self.teile();
        let vorzeichen = if self.negativ { "-" } else { "" };
        if bruch.is_empty() {
            return format!("{vorzeichen}{ganz}");
        }
        let komma = match stil {
            Dezimal::Komma => ',',
            Dezimal::Punkt => '.',
        };
        format!("{vorzeichen}{ganz}{komma}{bruch}")
    }

    /// Seriennummer von Excel als Datum (und Uhrzeit, falls vorhanden): „30.11.2026“,
    /// „30.11.2026 10:12:44“ oder nur „10:12:44“. `None`, wenn die Zahl kein Datum sein kann.
    ///
    /// 1900-System: Tag 1 ist der 01.01.1900, und Excel zählt einen 29.02.1900 mit, den es nie
    /// gab (Tag 60). Ab Tag 61 liegt jede Nummer deshalb einen Tag „zu weit“. 1904-System
    /// (alte Mac-Dateien): Tag 0 ist der 01.01.1904, ohne diesen Fehler.
    pub fn als_datum(&self, system_1904: bool) -> Option<String> {
        if self.negativ {
            return None;
        }
        let (ganz, bruch) = self.teile();
        if ganz.len() > 7 {
            return None;
        }
        let mut tage: i64 = ganz.parse().ok()?;
        // Uhrzeit: Bruchteil des Tages → ganze Sekunden, mit ganzen Zahlen gerundet.
        let neun: String = bruch.chars().chain("000000000".chars()).take(9).collect();
        let teil: u64 = neun.parse().ok()?;
        let mut sekunden = (teil * 86_400 + 500_000_000) / 1_000_000_000;
        if sekunden == 86_400 {
            tage += 1;
            sekunden = 0;
        }
        let zeit = format!(
            "{:02}:{:02}:{:02}",
            sekunden / 3600,
            sekunden / 60 % 60,
            sekunden % 60
        );
        if tage == 0 && sekunden > 0 {
            return Some(zeit);
        }
        let tag = if system_1904 {
            Date::from_calendar_date(1904, Month::January, 1)
                .ok()?
                .checked_add(Duration::days(tage))?
        } else {
            match tage {
                0 => return None,
                // Den 29.02.1900 gab es nicht – ehrlich so wiedergeben, wie Excel ihn zeigt.
                60 => return Some("29.02.1900".into()),
                1..=59 => Date::from_calendar_date(1899, Month::December, 31)
                    .ok()?
                    .checked_add(Duration::days(tage))?,
                _ => Date::from_calendar_date(1899, Month::December, 30)
                    .ok()?
                    .checked_add(Duration::days(tage))?,
            }
        };
        let datum = format!(
            "{:02}.{:02}.{:04}",
            tag.day(),
            u8::from(tag.month()),
            tag.year()
        );
        Some(if sekunden > 0 {
            format!("{datum} {zeit}")
        } else {
            datum
        })
    }
}

// ───────────────────────── XML ─────────────────────────

enum Xml<'a> {
    Auf(&'a str, &'a [(String, String)]),
    Text(&'a str),
    Zu(&'a str),
}

/// `&amp;` usw. und Zeichennummern (`&#228;`, `&#xE4;`) in Attributwerten auflösen.
fn entschluesseln(roh: &str) -> String {
    if !roh.contains('&') {
        return roh.to_string();
    }
    let mut aus = String::with_capacity(roh.len());
    let mut rest = roh;
    while let Some(i) = rest.find('&') {
        aus.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(ende) = rest.find(';').filter(|e| *e <= 10) else {
            aus.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..ende];
        let zeichen = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match zeichen {
            Some(c) => {
                aus.push(c);
                rest = &rest[ende + 1..];
            }
            None => {
                aus.push('&');
                rest = &rest[1..];
            }
        }
    }
    aus.push_str(rest);
    aus
}

/// Attribute mit Namen ohne Vorsatz (`r:id` → `id`).
fn attribute(e: &BytesStart<'_>) -> Vec<(String, String)> {
    let mut aus = Vec::new();
    for a in e.attributes().with_checks(false).flatten() {
        aus.push((
            a.key.local_name().as_ref().to_string(),
            entschluesseln(&a.value),
        ));
    }
    aus
}

fn attr<'a>(attribute: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attribute
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

/// Geht ein XML-Dokument durch und meldet Anfang, Text und Ende jedes Elements.
fn xml_lesen(xml: &str, f: &mut dyn FnMut(Xml<'_>)) -> Ergebnis<()> {
    let mut leser = Reader::from_str(xml);
    loop {
        match leser.read_event().map_err(|_| defekt())? {
            Event::Start(e) => {
                let a = attribute(&e);
                f(Xml::Auf(e.local_name().as_ref(), &a));
            }
            Event::Empty(e) => {
                let a = attribute(&e);
                f(Xml::Auf(e.local_name().as_ref(), &a));
                f(Xml::Zu(e.local_name().as_ref()));
            }
            Event::End(e) => f(Xml::Zu(e.local_name().as_ref())),
            Event::Text(t) => f(Xml::Text(&t.xml10_content())),
            Event::CData(t) => f(Xml::Text(&t.into_inner())),
            Event::GeneralRef(r) => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    f(Xml::Text(c.encode_utf8(&mut [0; 4])));
                } else {
                    f(Xml::Text(match r.as_ref() {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "quot" => "\"",
                        "apos" => "'",
                        _ => "",
                    }));
                }
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

// ───────────────────────── Teile der Arbeitsmappe ─────────────────────────

struct Blattangabe {
    name: String,
    bezug: String,
    verborgen: bool,
}

/// `xl/workbook.xml`: Blätter in ihrer Reihenfolge und ob das 1904-Datumssystem gilt.
fn mappe_lesen(xml: &str) -> Ergebnis<(Vec<Blattangabe>, bool)> {
    let mut blaetter = Vec::new();
    let mut system_1904 = false;
    xml_lesen(xml, &mut |x| {
        if let Xml::Auf(name, a) = x {
            match name {
                "sheet" => blaetter.push(Blattangabe {
                    name: attr(a, "name").unwrap_or_default().to_string(),
                    bezug: attr(a, "id").unwrap_or_default().to_string(),
                    verborgen: attr(a, "state").is_some_and(|s| s != "visible"),
                }),
                "workbookPr" => {
                    system_1904 = attr(a, "date1904").is_some_and(|w| w == "1" || w == "true");
                }
                _ => {}
            }
        }
    })?;
    Ok((blaetter, system_1904))
}

/// `xl/_rels/workbook.xml.rels`: Bezug (`rId1`) → Pfad im Archiv (klein, z. B. `xl/worksheets/sheet1.xml`).
fn bezuege_lesen(xml: &str) -> Ergebnis<HashMap<String, String>> {
    let mut aus = HashMap::new();
    xml_lesen(xml, &mut |x| {
        if let Xml::Auf("Relationship", a) = x
            && let (Some(id), Some(ziel)) = (attr(a, "Id"), attr(a, "Target"))
            && attr(a, "TargetMode") != Some("External")
        {
            let ziel = ziel.replace('\\', "/");
            let pfad = match ziel.strip_prefix('/') {
                Some(absolut) => absolut.to_string(),
                None => format!("xl/{}", ziel.trim_start_matches("./")),
            };
            aus.insert(id.to_string(), pfad.to_lowercase());
        }
    })?;
    Ok(aus)
}

/// `xl/sharedStrings.xml`: gemeinsame Zeichenketten. Rich-Text (`<r><t>…`) wird aneinandergehängt,
/// Lautschrift (`<rPh>`) übergangen.
fn zeichenketten_lesen(xml: &str) -> Ergebnis<Vec<String>> {
    let mut aus = Vec::new();
    let mut aktuell = String::new();
    let mut in_t = false;
    let mut lautschrift = 0usize;
    xml_lesen(xml, &mut |x| match x {
        Xml::Auf("si", _) => aktuell.clear(),
        Xml::Auf("rPh", _) => lautschrift += 1,
        Xml::Zu("rPh") => lautschrift = lautschrift.saturating_sub(1),
        Xml::Auf("t", _) => in_t = lautschrift == 0,
        Xml::Zu("t") => in_t = false,
        Xml::Text(t) if in_t => aktuell.push_str(t),
        Xml::Zu("si") => aus.push(std::mem::take(&mut aktuell)),
        _ => {}
    })?;
    Ok(aus)
}

/// Zeigt dieses Zahlenformat ein Datum oder eine Uhrzeit? Text in Anführungszeichen, maskierte
/// Zeichen und Angaben in eckigen Klammern (Farbe, Sprache) zählen nicht.
fn format_ist_datum(code: &str) -> bool {
    let mut in_text = false;
    let mut in_klammer = false;
    let mut maskiert = false;
    for c in code.chars() {
        if maskiert {
            maskiert = false;
            continue;
        }
        match c {
            '"' => in_text = !in_text,
            _ if in_text => {}
            '\\' | '_' | '*' => maskiert = true,
            '[' => in_klammer = true,
            ']' => in_klammer = false,
            _ if in_klammer => {}
            'd' | 'D' | 'm' | 'M' | 'y' | 'Y' | 'h' | 'H' | 's' | 'S' => return true,
            _ => {}
        }
    }
    false
}

/// Eingebaute Zahlenformate von Excel, die ein Datum oder eine Uhrzeit zeigen.
fn eingebaut_ist_datum(id: u32) -> bool {
    matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58)
}

/// `xl/styles.xml`: je Zellformat (Index aus `s="…"`), ob es ein Datum zeigt.
fn formate_lesen(xml: &str) -> Ergebnis<Vec<bool>> {
    let mut eigene: HashMap<u32, bool> = HashMap::new();
    let mut zellformate: Vec<u32> = Vec::new();
    let mut in_zellformaten = false;
    xml_lesen(xml, &mut |x| match x {
        Xml::Auf("numFmt", a) => {
            if let Some(id) = attr(a, "numFmtId").and_then(|i| i.parse().ok()) {
                eigene.insert(
                    id,
                    format_ist_datum(attr(a, "formatCode").unwrap_or_default()),
                );
            }
        }
        Xml::Auf("cellXfs", _) => in_zellformaten = true,
        Xml::Zu("cellXfs") => in_zellformaten = false,
        Xml::Auf("xf", a) if in_zellformaten => {
            zellformate.push(
                attr(a, "numFmtId")
                    .and_then(|i| i.parse().ok())
                    .unwrap_or(0),
            );
        }
        _ => {}
    })?;
    Ok(zellformate
        .into_iter()
        .map(|id| {
            eigene
                .get(&id)
                .copied()
                .unwrap_or_else(|| eingebaut_ist_datum(id))
        })
        .collect())
}

/// Zellbezug `C7` → (Spalte 2, Zeile 6), beide ab 0. `$C$7` geht auch.
pub fn zellbezug(bezug: &str) -> Option<(usize, usize)> {
    let mut spalte = 0usize;
    let mut zeile = 0usize;
    let mut buchstaben = 0;
    let mut ziffern = 0;
    for c in bezug.chars().filter(|c| *c != '$') {
        if c.is_ascii_alphabetic() && ziffern == 0 {
            spalte = spalte
                .checked_mul(26)?
                .checked_add((c.to_ascii_uppercase() as usize) - ('A' as usize) + 1)?;
            buchstaben += 1;
        } else if c.is_ascii_digit() {
            zeile = zeile
                .checked_mul(10)?
                .checked_add(c.to_digit(10)? as usize)?;
            ziffern += 1;
        } else {
            return None;
        }
    }
    (buchstaben > 0 && buchstaben <= 3 && ziffern > 0 && zeile > 0).then(|| (spalte - 1, zeile - 1))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Zelle {
    Leer,
    Text(String),
    Zahl(Dezimalzahl),
}

/// Ein Blatt der Arbeitsmappe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blatt {
    pub name: String,
    pub verborgen: bool,
    zeilen: Vec<Vec<Zelle>>,
}

impl Blatt {
    /// Zeilen als Text; leere Zellen bleiben als leere Texte an ihrem Platz.
    pub fn zeilen(&self, stil: Dezimal) -> Vec<Vec<String>> {
        self.zeilen
            .iter()
            .map(|z| {
                z.iter()
                    .map(|c| match c {
                        Zelle::Leer => String::new(),
                        Zelle::Text(t) => t.clone(),
                        Zelle::Zahl(d) => d.als_text(stil),
                    })
                    .collect()
            })
            .collect()
    }

    /// Das Blatt in der Form, die der CSV-Leser liefert. `None`, wenn es keine Tabelle ist.
    pub fn tabelle(&self, stil: Dezimal) -> Option<Tabelle> {
        tabelle::aus_zeilen(self.zeilen(stil))
    }
}

struct Umgebung<'a> {
    zeichenketten: &'a [String],
    datumsformate: &'a [bool],
    system_1904: bool,
}

#[derive(Default)]
struct OffeneZelle {
    spalte: usize,
    typ: String,
    stil: Option<usize>,
    wert: Option<String>,
    text: String,
}

fn zelle_bauen(z: OffeneZelle, u: &Umgebung<'_>) -> Zelle {
    let wert = z.wert.unwrap_or_default();
    let text = |t: String| {
        if t.is_empty() {
            Zelle::Leer
        } else {
            Zelle::Text(t)
        }
    };
    match z.typ.as_str() {
        "s" => wert
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(|i| u.zeichenketten.get(i))
            .map_or(Zelle::Leer, |t| text(t.clone())),
        "inlineStr" => text(if z.text.is_empty() { wert } else { z.text }),
        "str" | "e" | "d" => text(wert),
        "b" => match wert.trim() {
            "1" => Zelle::Text("ja".into()),
            "0" => Zelle::Text("nein".into()),
            _ => text(wert),
        },
        _ => {
            if wert.trim().is_empty() {
                return Zelle::Leer;
            }
            let Some(zahl) = Dezimalzahl::lesen(&wert) else {
                return text(wert);
            };
            let ist_datum = z
                .stil
                .and_then(|s| u.datumsformate.get(s))
                .copied()
                .unwrap_or(false);
            match ist_datum.then(|| zahl.als_datum(u.system_1904)).flatten() {
                Some(d) => Zelle::Text(d),
                None => Zelle::Zahl(zahl),
            }
        }
    }
}

/// `xl/worksheets/sheetN.xml`: Zeilen und Zellen an ihren Platz (aus `r="C7"`), Lücken bleiben leer.
fn blatt_lesen(xml: &str, u: &Umgebung<'_>) -> Ergebnis<Vec<Vec<Zelle>>> {
    let mut zeilen: Vec<(usize, Vec<Zelle>)> = Vec::new();
    let mut zeile: Vec<Zelle> = Vec::new();
    let mut zeile_nr = 0usize;
    let mut naechste_zeile = 0usize;
    let mut naechste_spalte = 0usize;
    let mut offen: Option<OffeneZelle> = None;
    let mut puffer = String::new();
    // Was gerade gesammelt wird: 1 = Wert `<v>`, 2 = Text `<is><t>`.
    let mut sammeln = 0u8;
    let mut lautschrift = 0usize;
    let mut zellen = 0usize;
    let mut zu_gross = false;
    xml_lesen(xml, &mut |x| match x {
        Xml::Auf("row", a) => {
            zeile_nr = attr(a, "r")
                .and_then(|r| r.trim().parse::<usize>().ok())
                .and_then(|r| r.checked_sub(1))
                .unwrap_or(naechste_zeile);
            naechste_zeile = zeile_nr.saturating_add(1);
            naechste_spalte = 0;
            zeile = Vec::new();
        }
        Xml::Zu("row") => {
            if !zeile.is_empty() {
                zeilen.push((zeile_nr, std::mem::take(&mut zeile)));
            }
        }
        Xml::Auf("c", a) => {
            let spalte = attr(a, "r")
                .and_then(zellbezug)
                .map_or(naechste_spalte, |(s, _)| s);
            naechste_spalte = spalte.saturating_add(1);
            offen = Some(OffeneZelle {
                spalte,
                typ: attr(a, "t").unwrap_or_default().to_string(),
                stil: attr(a, "s").and_then(|s| s.trim().parse().ok()),
                ..OffeneZelle::default()
            });
        }
        Xml::Auf("v", _) if offen.is_some() => {
            puffer.clear();
            sammeln = 1;
        }
        Xml::Zu("v") if sammeln == 1 => {
            sammeln = 0;
            if let Some(z) = offen.as_mut() {
                z.wert = Some(std::mem::take(&mut puffer));
            }
        }
        Xml::Auf("rPh", _) => lautschrift += 1,
        Xml::Zu("rPh") => lautschrift = lautschrift.saturating_sub(1),
        Xml::Auf("t", _) if offen.is_some() && lautschrift == 0 => {
            puffer.clear();
            sammeln = 2;
        }
        Xml::Zu("t") if sammeln == 2 => {
            sammeln = 0;
            if let Some(z) = offen.as_mut() {
                z.text.push_str(&puffer);
            }
        }
        Xml::Text(t) if sammeln != 0 => puffer.push_str(t),
        Xml::Zu("c") => {
            if let Some(z) = offen.take() {
                let spalte = z.spalte;
                let fertig = zelle_bauen(z, u);
                if fertig != Zelle::Leer && spalte < MAX_SPALTEN {
                    zellen += spalte + 1 - zeile.len().min(spalte + 1);
                    if zellen > MAX_ZELLEN {
                        zu_gross = true;
                        return;
                    }
                    if zeile.len() <= spalte {
                        zeile.resize(spalte + 1, Zelle::Leer);
                    }
                    zeile[spalte] = fertig;
                }
            }
        }
        _ => {}
    })?;
    if zu_gross {
        return Err(Fehler::Ungueltig(
            "Diese Excel-Datei ist zu groß zum Einlesen. Bitte einen kürzeren Zeitraum exportieren."
                .into(),
        ));
    }
    zeilen.sort_by_key(|(nr, _)| *nr);
    Ok(zeilen.into_iter().map(|(_, z)| z).collect())
}

/// Alle Blätter einer `.xlsx`-Datei.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mappe {
    pub blaetter: Vec<Blatt>,
}

/// Packt die XML-Teile unter `xl/` aus (Name klein geschrieben → Text).
fn teile_auspacken(inhalt: &[u8]) -> Ergebnis<HashMap<String, String>> {
    let mut archiv = zip::ZipArchive::new(std::io::Cursor::new(inhalt)).map_err(|_| defekt())?;
    let mut teile = HashMap::new();
    for i in 0..archiv.len() {
        let name = match archiv.by_index_raw(i) {
            Ok(d) => d
                .name()
                .map(|n| n.into_owned())
                .unwrap_or_default()
                .to_lowercase(),
            Err(_) => continue,
        };
        let gebraucht = name.starts_with("xl/")
            && (name.ends_with(".xml") || name.ends_with(".rels"))
            && !name.starts_with("xl/media/");
        if !gebraucht {
            continue;
        }
        let datei = archiv.by_index(i).map_err(|_| defekt())?;
        let mut daten = Vec::new();
        datei
            .take(MAX_TEIL + 1)
            .read_to_end(&mut daten)
            .map_err(|_| defekt())?;
        if daten.len() as u64 > MAX_TEIL {
            return Err(Fehler::Ungueltig(
                "Diese Excel-Datei ist zu groß zum Einlesen. Bitte einen kürzeren Zeitraum exportieren."
                    .into(),
            ));
        }
        teile.insert(name, text::dekodieren(&daten));
    }
    Ok(teile)
}

/// Liest eine `.xlsx`-Datei mit allen Blättern.
pub fn lesen(inhalt: &[u8]) -> Ergebnis<Mappe> {
    let teile = teile_auspacken(inhalt)?;
    let (angaben, system_1904) = mappe_lesen(teile.get("xl/workbook.xml").ok_or_else(defekt)?)?;
    let bezuege = match teile.get("xl/_rels/workbook.xml.rels") {
        Some(x) => bezuege_lesen(x)?,
        None => HashMap::new(),
    };
    let zeichenketten = match teile.get("xl/sharedstrings.xml") {
        Some(x) => zeichenketten_lesen(x)?,
        None => Vec::new(),
    };
    let datumsformate = match teile.get("xl/styles.xml") {
        Some(x) => formate_lesen(x)?,
        None => Vec::new(),
    };
    let umgebung = Umgebung {
        zeichenketten: &zeichenketten,
        datumsformate: &datumsformate,
        system_1904,
    };
    let mut blaetter = Vec::new();
    for (nr, angabe) in angaben.into_iter().enumerate() {
        // Ohne Bezugsdatei: die übliche Benennung sheet1.xml, sheet2.xml …
        let pfad = bezuege
            .get(&angabe.bezug)
            .cloned()
            .unwrap_or_else(|| format!("xl/worksheets/sheet{}.xml", nr + 1));
        // Diagrammblätter und Ähnliches haben keine Zellen.
        if !pfad.starts_with("xl/worksheets/") {
            continue;
        }
        let xml = teile.get(&pfad).ok_or_else(defekt)?;
        blaetter.push(Blatt {
            name: angabe.name,
            verborgen: angabe.verborgen,
            zeilen: blatt_lesen(xml, &umgebung)?,
        });
    }
    if blaetter.is_empty() {
        return Err(defekt());
    }
    Ok(Mappe { blaetter })
}

/// Das Blatt mit den Umsätzen als Tabelle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Umsatzblatt {
    pub tabelle: Tabelle,
    /// Name des gewählten Blatts, z. B. „Umsätze“.
    pub blatt: String,
    /// Wie viele Blätter die Datei hat.
    pub blaetter: usize,
}

impl Umsatzblatt {
    /// Satz für das Ergebnis, wenn die Datei mehrere Blätter hat.
    pub fn hinweis(&self) -> Option<String> {
        (self.blaetter > 1).then(|| {
            format!(
                "Die Excel-Datei hat {} Blätter. Gelesen wurde das Blatt „{}“.",
                self.blaetter, self.blatt
            )
        })
    }
}

impl Mappe {
    /// Wählt das Blatt mit den Umsätzen: das erste, dessen Kopfzeile ein bekanntes Format zeigt;
    /// sonst das erste mit einer Kopfzeile und Daten; sonst das erste, das überhaupt eine Tabelle
    /// ist. Sichtbare Blätter gehen vor verborgenen.
    pub fn umsatzblatt(&self) -> Ergebnis<Umsatzblatt> {
        let mut reihenfolge: Vec<&Blatt> = self.blaetter.iter().filter(|b| !b.verborgen).collect();
        reihenfolge.extend(self.blaetter.iter().filter(|b| b.verborgen));
        let tabellen: Vec<(&Blatt, Tabelle)> = reihenfolge
            .into_iter()
            .filter_map(|b| Some((b, b.tabelle(Dezimal::Komma)?)))
            .collect();
        let fertig = |blatt: &Blatt, tabelle: Tabelle| Umsatzblatt {
            tabelle,
            blatt: blatt.name.clone(),
            blaetter: self.blaetter.len(),
        };
        for (blatt, tab) in &tabellen {
            if let Some((_, _, regeln)) = profile::erkennen(tab) {
                // Zahlen in der Schreibweise wiedergeben, die das Format erwartet.
                let tab = match regeln.dezimal {
                    Some(Dezimal::Punkt) => blatt.tabelle(Dezimal::Punkt).unwrap_or(tab.clone()),
                    _ => tab.clone(),
                };
                return Ok(fertig(blatt, tab));
            }
        }
        let mit_kopf = tabellen
            .iter()
            .position(|(_, t)| t.kopfzeile().is_some_and(|kopf| !t.daten(kopf).is_empty()));
        match tabellen.into_iter().nth(mit_kopf.unwrap_or(0)) {
            Some((blatt, tab)) => Ok(fertig(blatt, tab)),
            None => Err(Fehler::Ungueltig(
                "In dieser Excel-Datei steht keine Tabelle mit Umsätzen (mindestens drei Spalten \
                 und eine Zeile je Umsatz)."
                    .into(),
            )),
        }
    }
}

/// Liest eine `.xlsx`-Datei und gibt das Blatt mit den Umsätzen als Tabelle zurück.
pub fn umsatzblatt(inhalt: &[u8]) -> Ergebnis<Umsatzblatt> {
    lesen(inhalt)?.umsatzblatt()
}

/// Erfundene `.xlsx`-Dateien für Tests: nur die Teile, die gebraucht werden.
#[cfg(test)]
pub(crate) mod testhilfe {
    use std::io::Write;

    pub fn zip(teile: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opt: zip::write::FileOptions<'_, '_, ()> =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, inhalt) in teile {
            zip.start_file(*name, opt).unwrap();
            zip.write_all(inhalt.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    pub const KOPF: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

    pub fn mappe(blaetter: &[&str], zusatz: &str) -> String {
        let liste: String = blaetter
            .iter()
            .enumerate()
            .map(|(i, n)| format!(r#"<sheet name="{n}" sheetId="{0}" r:id="rId{0}"/>"#, i + 1))
            .collect();
        format!(
            r#"{KOPF}<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">{zusatz}<sheets>{liste}</sheets></workbook>"#
        )
    }

    pub fn bezuege(anzahl: usize) -> String {
        let liste: String = (1..=anzahl)
            .map(|i| {
                format!(
                    r#"<Relationship Id="rId{i}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{i}.xml"/>"#
                )
            })
            .collect();
        format!(
            r#"{KOPF}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{liste}</Relationships>"#
        )
    }

    pub fn blatt(sheet_data: &str) -> String {
        format!(
            r#"{KOPF}<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{sheet_data}</sheetData></worksheet>"#
        )
    }

    /// Zellformate: 0 = Standard, 1 = Datum (eingebaut 14), 2 = eigenes Datumsformat,
    /// 3 = Betrag mit Farbe (kein Datum).
    pub const FORMATE: &str = r##"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="2"><numFmt numFmtId="164" formatCode="dd/mm/yyyy;@"/><numFmt numFmtId="165" formatCode="#,##0.00\ [$€-407];[Red]\-#,##0.00\ [$€-407]"/></numFmts><cellStyleXfs count="1"><xf numFmtId="14"/></cellStyleXfs><cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/><xf numFmtId="165"/></cellXfs></styleSheet>"##;

    /// Arbeitsmappe aus fertigen `sheetData`-Inhalten je Blatt.
    pub fn datei(blaetter: &[(&str, &str)], zeichenketten: Option<&str>, zusatz: &str) -> Vec<u8> {
        let namen: Vec<&str> = blaetter.iter().map(|b| b.0).collect();
        let mappe = mappe(&namen, zusatz);
        let bezuege = bezuege(blaetter.len());
        let inhalte: Vec<(String, String)> = blaetter
            .iter()
            .enumerate()
            .map(|(i, b)| (format!("xl/worksheets/sheet{}.xml", i + 1), blatt(b.1)))
            .collect();
        let mut teile: Vec<(&str, &str)> = vec![
            ("xl/workbook.xml", &mappe),
            ("xl/_rels/workbook.xml.rels", &bezuege),
            ("xl/styles.xml", FORMATE),
        ];
        if let Some(z) = zeichenketten {
            teile.push(("xl/sharedStrings.xml", z));
        }
        for (name, inhalt) in &inhalte {
            teile.push((name, inhalt));
        }
        zip(&teile)
    }
}

#[cfg(test)]
mod tests {
    use super::testhilfe::*;
    use super::*;

    fn zahl(t: &str) -> String {
        Dezimalzahl::lesen(t).unwrap().als_text(Dezimal::Komma)
    }

    #[test]
    fn zahlen_werden_dezimal_gelesen_ohne_rundungsfehler() {
        assert_eq!(zahl("-12.3"), "-12,3");
        assert_eq!(zahl("1234"), "1234");
        assert_eq!(zahl("1234.50"), "1234,5");
        assert_eq!(zahl("0.1"), "0,1");
        assert_eq!(zahl(".5"), "0,5");
        assert_eq!(zahl("-0"), "0");
        assert_eq!(zahl("100"), "100");
        // So schreibt Excel 0,1 + 0,2 und ähnliche Rechenreste in die Datei.
        assert_eq!(zahl("0.30000000000000004"), "0,3");
        assert_eq!(zahl("-12.300000000000001"), "-12,3");
        assert_eq!(zahl("1234.5600000000001"), "1234,56");
        assert_eq!(zahl("54.119999999999997"), "54,12");
        assert_eq!(zahl("-0.99999999999999989"), "-1");
        assert_eq!(zahl("9.9999999999999995E-3"), "0,01");
        // Schreibweise mit Exponent.
        assert_eq!(zahl("1.5E-2"), "0,015");
        assert_eq!(zahl("1.2345E3"), "1234,5");
        assert_eq!(zahl("5e2"), "500");
        // Große ganze Zahlen (z. B. eine Kontonummer als Zahl) bleiben Ziffer für Ziffer.
        assert_eq!(zahl("12345678901234567890"), "12345678901234567890");
        assert_eq!(
            Dezimalzahl::lesen("-1234.5")
                .unwrap()
                .als_text(Dezimal::Punkt),
            "-1234.5"
        );
        for kein in ["", "abc", "1.2.3", "1e", "--1", "1,5", "NaN", "1e999"] {
            assert!(Dezimalzahl::lesen(kein).is_none(), "{kein}");
        }
    }

    #[test]
    fn zahlen_werden_ohne_umweg_zu_cent() {
        for (roh, cent) in [
            ("-12.3", -1230),
            ("0.30000000000000004", 30),
            ("0.1", 10),
            ("1234.5600000000001", 123_456),
            ("-54.119999999999997", -5412),
            ("3150", 315_000),
            ("0.07", 7),
            ("-0.29", -29),
        ] {
            let z = Dezimalzahl::lesen(roh).unwrap();
            for stil in [Dezimal::Komma, Dezimal::Punkt] {
                assert_eq!(
                    text::betrag_lesen(&z.als_text(stil), Some(stil)),
                    Some(crate::Cent::new(cent)),
                    "{roh}"
                );
            }
        }
        // Drei echte Nachkommastellen sind kein Betrag – lieber eine Lücke als eine gerundete Zahl.
        let z = Dezimalzahl::lesen("12.345").unwrap();
        assert_eq!(text::betrag_lesen(&z.als_text(Dezimal::Komma), None), None);
    }

    fn datum(t: &str, system_1904: bool) -> Option<String> {
        Dezimalzahl::lesen(t).unwrap().als_datum(system_1904)
    }

    #[test]
    fn seriennummer_wird_datum_im_1900_system() {
        assert_eq!(datum("1", false).as_deref(), Some("01.01.1900"));
        assert_eq!(datum("59", false).as_deref(), Some("28.02.1900"));
        // Der Schaltjahrfehler von Excel: Tag 60 ist ein 29.02.1900, den es nie gab.
        assert_eq!(datum("60", false).as_deref(), Some("29.02.1900"));
        assert_eq!(datum("61", false).as_deref(), Some("01.03.1900"));
        assert_eq!(datum("36526", false).as_deref(), Some("01.01.2000"));
        // Monatswechsel und Jahreswechsel.
        assert_eq!(datum("46356", false).as_deref(), Some("30.11.2026"));
        assert_eq!(datum("46357", false).as_deref(), Some("01.12.2026"));
        assert_eq!(datum("46387", false).as_deref(), Some("31.12.2026"));
        assert_eq!(datum("46388", false).as_deref(), Some("01.01.2027"));
        // Schaltjahr 2028 und kein Schalttag 2027.
        assert_eq!(datum("46811", false).as_deref(), Some("28.02.2028"));
        assert_eq!(datum("46812", false).as_deref(), Some("29.02.2028"));
        assert_eq!(datum("46813", false).as_deref(), Some("01.03.2028"));
        assert_eq!(datum("46446", false).as_deref(), Some("28.02.2027"));
        assert_eq!(datum("46447", false).as_deref(), Some("01.03.2027"));
        // Mit Uhrzeit, auch mit Rechenrest; kurz vor Mitternacht wird nicht abgeschnitten.
        assert_eq!(
            datum("46356.425509259258", false).as_deref(),
            Some("30.11.2026 10:12:44")
        );
        assert_eq!(
            datum("46356.5", false).as_deref(),
            Some("30.11.2026 12:00:00")
        );
        assert_eq!(
            datum("46356.999999999996", false).as_deref(),
            Some("01.12.2026")
        );
        assert_eq!(datum("0.75", false).as_deref(), Some("18:00:00"));
        assert_eq!(datum("0", false), None);
        assert_eq!(datum("-3", false), None);
        assert_eq!(datum("99999999", false), None);
        // Der Datumsleser versteht alle Formen (mit Uhrzeit zählt der Tag).
        assert_eq!(
            text::datum_lesen("30.11.2026 10:12:44"),
            Some(time::macros::date!(2026 - 11 - 30))
        );
    }

    #[test]
    fn seriennummer_wird_datum_im_1904_system() {
        assert_eq!(datum("0", true).as_deref(), Some("01.01.1904"));
        assert_eq!(datum("59", true).as_deref(), Some("29.02.1904"));
        // Dieselben Tage wie oben liegen im 1904-System 1462 Nummern früher.
        assert_eq!(datum("44894", true).as_deref(), Some("30.11.2026"));
        assert_eq!(datum("44895", true).as_deref(), Some("01.12.2026"));
        assert_eq!(datum("45350", true).as_deref(), Some("29.02.2028"));
    }

    #[test]
    fn zahlenformate_die_ein_datum_zeigen() {
        for ja in [
            "dd/mm/yyyy",
            "DD.MM.YYYY",
            "yyyy\\-mm\\-dd",
            "[$-407]d/\\ mmmm\\ yyyy;@",
            "h:mm:ss",
            "[h]:mm",
            "dd.mm.yy\" Uhr\"",
        ] {
            assert!(format_ist_datum(ja), "{ja}");
        }
        for nein in [
            "General",
            "0.00",
            "#,##0.00\\ \"€\"",
            "#,##0.00\\ [$€-407];[Red]\\-#,##0.00\\ [$€-407]",
            "0.00E+00",
            "@",
            "0%",
            "\"Stand: \"0",
            "#,##0.00_d",
        ] {
            assert!(!format_ist_datum(nein), "{nein}");
        }
        assert!(eingebaut_ist_datum(14) && eingebaut_ist_datum(22));
        assert!(!eingebaut_ist_datum(0) && !eingebaut_ist_datum(4) && !eingebaut_ist_datum(49));
        assert_eq!(
            formate_lesen(FORMATE).unwrap(),
            vec![false, true, true, false]
        );
    }

    #[test]
    fn zellbezuege() {
        assert_eq!(zellbezug("A1"), Some((0, 0)));
        assert_eq!(zellbezug("C7"), Some((2, 6)));
        assert_eq!(zellbezug("Z10"), Some((25, 9)));
        assert_eq!(zellbezug("AA1"), Some((26, 0)));
        assert_eq!(zellbezug("AZ3"), Some((51, 2)));
        assert_eq!(zellbezug("XFD1048576"), Some((16_383, 1_048_575)));
        assert_eq!(zellbezug("$B$2"), Some((1, 1)));
        for kein in ["", "7", "C", "C0", "7C", "C-1", "ABCD1", "Ä1"] {
            assert_eq!(zellbezug(kein), None, "{kein}");
        }
    }

    const ZEICHENKETTEN: &str = r#"<?xml version="1.0" encoding="UTF-8"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="6" uniqueCount="6"><si><t>Buchungstag</t></si><si><t>Empfänger</t></si><si><t>Betrag</t></si><si><r><rPr><b/></rPr><t>Bäckerei </t></r><r><t xml:space="preserve">Krume &amp; Söhne</t></r><rPh sb="0" eb="1"><t>NICHT</t></rPh></si><si><t xml:space="preserve">  Stadtwerke Beispielstadt </t></si><si><t/></si></sst>"#;

    #[test]
    fn zelltypen_gemeinsame_zeichenketten_und_leere_zellen() {
        let daten = r#"
            <row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="D1" t="s"><v>2</v></c></row>
            <row r="2"><c r="A2" s="1"><v>46356</v></c><c r="B2" t="s"><v>3</v></c><c r="D2"><v>-12.3</v></c></row>
            <row r="4"><c r="A4" s="2"><v>46357</v></c><c r="B4" t="s"><v>4</v></c><c r="C4" t="inlineStr"><is><t>Abschlag &lt;Dezember&gt;</t></is></c><c r="D4" s="3"><v>-0.30000000000000004</v></c><c r="F4" t="b"><v>1</v></c></row>
            <row r="5"><c r="A5" t="d"><v>2026-12-02</v></c><c r="B5" t="str"><f>A1&amp;"x"</f><v>Formel &amp; Text</v></c><c r="C5" t="inlineStr"><is><r><t>Teil 1, </t></r><r><t>Teil 2</t></r></is></c><c r="D5"><v>1.5E1</v></c><c r="E5" t="e"><v>#N/A</v></c><c r="F5" t="b"><v>0</v></c></row>
            <row r="6"><c r="A6" t="s"><v>5</v></c><c r="B6"/><c r="C6" s="1"/></row>
            <row r="7"><c s="1"><v>46812</v></c><c t="inlineStr"><is><t>ohne Zellbezug</t></is></c><c><v>7</v></c></row>"#;
        let mappe = lesen(&datei(&[("Umsätze", daten)], Some(ZEICHENKETTEN), "")).unwrap();
        assert_eq!(mappe.blaetter.len(), 1);
        assert_eq!(mappe.blaetter[0].name, "Umsätze");
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            mappe.blaetter[0].zeilen(Dezimal::Komma),
            vec![
                s(&["Buchungstag", "Empfänger", "", "Betrag"]),
                s(&["30.11.2026", "Bäckerei Krume & Söhne", "", "-12,3"]),
                s(&[
                    "01.12.2026",
                    "  Stadtwerke Beispielstadt ",
                    "Abschlag <Dezember>",
                    "-0,3",
                    "",
                    "ja"
                ]),
                s(&[
                    "2026-12-02",
                    "Formel & Text",
                    "Teil 1, Teil 2",
                    "15",
                    "#N/A",
                    "nein"
                ]),
                s(&["29.02.2028", "ohne Zellbezug", "7"]),
            ],
            "Zeile 3 fehlt in der Datei, Zeile 6 ist leer"
        );
        // Als Tabelle: wie beim CSV-Leser ohne Rand-Leerzeichen.
        let tab = mappe.blaetter[0].tabelle(Dezimal::Komma).unwrap();
        assert_eq!(tab.zeilen[2][1], "Stadtwerke Beispielstadt");
    }

    #[test]
    fn datumssystem_1904_aus_der_arbeitsmappe() {
        let daten =
            r#"<row r="1"><c r="A1" s="1"><v>44894</v></c><c r="B1" s="1"><v>45350</v></c></row>"#;
        for (zusatz, erwartet) in [
            (
                r#"<workbookPr date1904="1"/>"#,
                ["30.11.2026", "29.02.2028"],
            ),
            (
                r#"<workbookPr date1904="true"/>"#,
                ["30.11.2026", "29.02.2028"],
            ),
            (
                r#"<workbookPr date1904="0"/>"#,
                ["29.11.2022", "28.02.2024"],
            ),
            ("", ["29.11.2022", "28.02.2024"]),
        ] {
            let mappe = lesen(&datei(&[("Tabelle1", daten)], None, zusatz)).unwrap();
            assert_eq!(
                mappe.blaetter[0].zeilen(Dezimal::Komma)[0],
                erwartet,
                "{zusatz}"
            );
        }
    }

    const UMSATZZEILEN: &str = r#"
        <row r="1"><c r="A1" t="inlineStr"><is><t>Tag</t></is></c><c r="B1" t="inlineStr"><is><t>Wer</t></is></c><c r="C1" t="inlineStr"><is><t>Wie viel</t></is></c></row>
        <row r="2"><c r="A2" s="1"><v>46356</v></c><c r="B2" t="inlineStr"><is><t>Bäckerei Krume</t></is></c><c r="C2"><v>-4.8</v></c></row>
        <row r="3"><c r="A3" s="1"><v>46357</v></c><c r="B3" t="inlineStr"><is><t>Blumenladen Tulpe</t></is></c><c r="C3"><v>-19.9</v></c></row>"#;
    const DECKBLATT: &str = r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Export für Tom und Lena</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>erstellt am</t></is></c><c r="B2" s="1"><v>46356</v></c></row>"#;
    const N26_ZEILEN: &str = r#"
        <row r="1"><c r="A1" t="inlineStr"><is><t>Booking Date</t></is></c><c r="B1" t="inlineStr"><is><t>Partner Name</t></is></c><c r="C1" t="inlineStr"><is><t>Amount (EUR)</t></is></c></row>
        <row r="2"><c r="A2" s="1"><v>46356</v></c><c r="B2" t="inlineStr"><is><t>Buchhandlung Seite</t></is></c><c r="C2"><v>-1234.5</v></c></row>
        <row r="3"><c r="A3" s="1"><v>46357</v></c><c r="B3" t="inlineStr"><is><t>Eiscafe Kugel</t></is></c><c r="C3"><v>-3.2</v></c></row>"#;

    #[test]
    fn mehrere_blaetter_das_mit_umsaetzen_wird_gewaehlt() {
        // Deckblatt ohne Tabelle, dann die Umsätze.
        let u = umsatzblatt(&datei(
            &[("Deckblatt", DECKBLATT), ("Umsätze", UMSATZZEILEN)],
            None,
            "",
        ))
        .unwrap();
        assert_eq!((u.blatt.as_str(), u.blaetter), ("Umsätze", 2));
        assert_eq!(
            u.tabelle.zeilen[1],
            ["30.11.2026", "Bäckerei Krume", "-4,8"]
        );
        assert_eq!(
            u.hinweis().as_deref(),
            Some("Die Excel-Datei hat 2 Blätter. Gelesen wurde das Blatt „Umsätze“.")
        );
        // Ein Blatt mit bekannter Kopfzeile geht vor, auch wenn davor eine andere Tabelle steht.
        // Das Format schreibt Beträge englisch – die Zahlen werden passend wiedergegeben.
        let u = umsatzblatt(&datei(
            &[
                ("Deckblatt", DECKBLATT),
                ("Sonstiges", UMSATZZEILEN),
                ("Transactions", N26_ZEILEN),
            ],
            None,
            "",
        ))
        .unwrap();
        assert_eq!((u.blatt.as_str(), u.blaetter), ("Transactions", 3));
        assert_eq!(
            u.tabelle.zeilen[1],
            ["30.11.2026", "Buchhandlung Seite", "-1234.5"]
        );
        // Nur ein Blatt: kein Hinweis nötig.
        let u = umsatzblatt(&datei(&[("Tabelle1", UMSATZZEILEN)], None, "")).unwrap();
        assert_eq!(u.hinweis(), None);
        // Kein Blatt mit einer Tabelle: verständlicher Satz.
        let fehler = umsatzblatt(&datei(&[("Deckblatt", DECKBLATT)], None, "")).unwrap_err();
        assert!(fehler.to_string().contains("keine Tabelle mit Umsätzen"));
    }

    #[test]
    fn verborgenes_blatt_kommt_erst_nach_den_sichtbaren() {
        let mappe_xml = format!(
            r#"{KOPF}<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Alt" sheetId="1" state="hidden" r:id="rId1"/><sheet name="Aktuell" sheetId="2" r:id="rId2"/></sheets></workbook>"#
        );
        // Bezüge mit absolutem Pfad und vertauschter Reihenfolge.
        let bezuege_xml = format!(
            r#"{KOPF}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="x/worksheet" Target="/xl/worksheets/sheet7.xml"/><Relationship Id="rId1" Type="x/worksheet" Target="worksheets/sheet3.xml"/></Relationships>"#
        );
        let b = blatt(UMSATZZEILEN);
        let bytes = zip(&[
            ("xl/workbook.xml", &mappe_xml),
            ("xl/_rels/workbook.xml.rels", &bezuege_xml),
            ("xl/styles.xml", FORMATE),
            ("xl/worksheets/sheet3.xml", &b),
            ("xl/worksheets/sheet7.xml", &b),
        ]);
        let u = umsatzblatt(&bytes).unwrap();
        assert_eq!(u.blatt, "Aktuell");
    }

    #[test]
    fn dateiart_und_verstaendliche_saetze() {
        let gut = datei(&[("Tabelle1", UMSATZZEILEN)], None, "");
        assert_eq!(art(&gut, "umsaetze.xlsx"), Some(Art::Xlsx));
        assert_eq!(art(&gut, "ohne-endung"), Some(Art::Xlsx));
        // Altes Binärformat.
        let mut alt = OLE.to_vec();
        alt.extend(std::iter::repeat_n(0u8, 600));
        alt.extend(utf16("Workbook"));
        assert_eq!(art(&alt, "umsaetze.xls"), Some(Art::Alt));
        assert_eq!(art(&alt, "ohne-endung"), Some(Art::Alt));
        let satz = nicht_lesbar(Art::Alt).to_string();
        assert!(
            satz.contains("Bitte als CSV oder .xlsx exportieren"),
            "{satz}"
        );
        // Mit Kennwort geschützt.
        let mut geschuetzt = OLE.to_vec();
        geschuetzt.extend(utf16("EncryptedPackage"));
        assert_eq!(art(&geschuetzt, "umsaetze.xlsx"), Some(Art::Verschluesselt));
        assert_eq!(art(&geschuetzt, "brief.docx"), None);
        assert!(
            nicht_lesbar(Art::Verschluesselt)
                .to_string()
                .contains("Kennwort")
        );
        // Andere Dateien gehören nicht hierher.
        let mut word = OLE.to_vec();
        word.extend(utf16("WordDocument"));
        assert_eq!(art(&word, "brief.doc"), None);
        assert_eq!(art(b"Datum;Text;Betrag\n", "umsaetze.xlsx"), None);
        assert_eq!(
            art(&zip(&[("camt.xml", "<Document/>")]), "auszug.zip"),
            None
        );
        assert_eq!(
            art(&zip(&[("xl/workbook.bin", "x")]), "umsaetze.xlsb"),
            Some(Art::Fremd)
        );
        // Beschädigt: abgeschnitten, ohne Arbeitsmappe, kaputtes XML, fehlendes Blatt.
        let halb = &gut[..gut.len() / 2];
        assert_eq!(art(halb, "umsaetze.xlsx"), Some(Art::Xlsx));
        assert_eq!(art(halb, "irgendwas.zip"), None);
        for kaputt in [
            halb.to_vec(),
            zip(&[("xl/styles.xml", FORMATE)]),
            zip(&[("xl/workbook.xml", "<workbook><sheets><sheet")]),
            zip(&[
                ("xl/workbook.xml", &mappe(&["Tabelle1"], "")),
                ("xl/_rels/workbook.xml.rels", &bezuege(1)),
            ]),
            zip(&[
                ("xl/workbook.xml", &mappe(&["Tabelle1"], "")),
                (
                    "xl/worksheets/sheet1.xml",
                    "<worksheet><sheetData><row><c></row>",
                ),
            ]),
        ] {
            let satz = lesen(&kaputt).unwrap_err().to_string();
            assert!(satz.contains("beschädigt oder unvollständig"), "{satz}");
        }
    }

    #[test]
    fn ohne_bezugsdatei_und_ohne_formate_geht_es_auch() {
        let bytes = zip(&[
            ("xl/workbook.xml", &mappe(&["Eins"], "")),
            ("xl/worksheets/sheet1.xml", &blatt(UMSATZZEILEN)),
        ]);
        let u = umsatzblatt(&bytes).unwrap();
        // Ohne Formate ist die Seriennummer nicht als Datum erkennbar – sie bleibt eine Zahl.
        assert_eq!(u.tabelle.zeilen[1], ["46356", "Bäckerei Krume", "-4,8"]);
    }
}
