//! Bausteine zum Lesen fremder Dateien: Zeichensatz, Beträge, Daten, vereinfachte Spaltennamen.
//!
//! Alles hier arbeitet nur mit ganzen Cent und ganzen Kalendertagen – keine Kommazahlen.

use crate::datum::Tag;
use crate::geld::Cent;
use time::{Date, Month};

/// Macht aus den Bytes einer Datei Text. Erkennt UTF-8 (mit und ohne BOM), UTF-16 mit BOM
/// und sonst Windows-1252 (Zeichensatz vieler deutscher Bankexporte).
pub fn dekodieren(inhalt: &[u8]) -> String {
    if let Some(rest) = inhalt.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = inhalt.strip_prefix(&[0xFF, 0xFE]) {
        let einheiten: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_le_bytes(*p))
            .collect();
        return String::from_utf16_lossy(&einheiten);
    }
    if let Some(rest) = inhalt.strip_prefix(&[0xFE, 0xFF]) {
        let einheiten: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_be_bytes(*p))
            .collect();
        return String::from_utf16_lossy(&einheiten);
    }
    match std::str::from_utf8(inhalt) {
        Ok(t) => t.to_string(),
        Err(_) => inhalt.iter().map(|b| windows_1252(*b)).collect(),
    }
}

/// Ein Byte aus Windows-1252 als Zeichen. 0x80–0x9F weichen von Latin-1 ab.
fn windows_1252(b: u8) -> char {
    const OBEN: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => OBEN[(b - 0x80) as usize],
        _ => b as char,
    }
}

/// Wie Dezimalstellen geschrieben sind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dezimal {
    /// 1.234,56 (deutsch)
    Komma,
    /// 1,234.56 (englisch)
    Punkt,
}

/// Liest einen Betrag in ganzen Cent: „-1.234,56“, „1.234,56-“, „−12,50 €“, „-12.5“, „+3,00 EUR“,
/// „(12,50)“. Ohne Vorgabe wird die Schreibweise aus dem Text erkannt.
pub fn betrag_lesen(text: &str, stil: Option<Dezimal>) -> Option<Cent> {
    let mut t: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{a0}' && *c != '\'')
        .collect();
    for weg in ["EUR", "eur", "€", "USD", "$", "GBP", "£", "CHF"] {
        t = t.replace(weg, "");
    }
    if t.is_empty() {
        return None;
    }
    let mut negativ = false;
    if t.starts_with('(') && t.ends_with(')') {
        negativ = true;
        t = t[1..t.len() - 1].to_string();
    }
    if let Some(r) = t.strip_prefix(['-', '−', '–']) {
        negativ = !negativ;
        t = r.to_string();
    } else if let Some(r) = t.strip_prefix('+') {
        t = r.to_string();
    }
    if let Some(r) = t.strip_suffix(['-', '−', '–']) {
        negativ = !negativ;
        t = r.to_string();
    } else if let Some(r) = t.strip_suffix('+') {
        t = r.to_string();
    }
    if t.is_empty()
        || !t
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return None;
    }
    let stil = stil.unwrap_or_else(|| stil_erkennen(&t));
    let (tausender, dezimal) = match stil {
        Dezimal::Komma => ('.', ','),
        Dezimal::Punkt => (',', '.'),
    };
    let ohne: String = t.chars().filter(|c| *c != tausender).collect();
    let (ganz, nachkomma) = ohne.split_once(dezimal).unwrap_or((&ohne, ""));
    if ganz.is_empty() && nachkomma.is_empty() {
        return None;
    }
    if !ganz.chars().all(|c| c.is_ascii_digit()) || !nachkomma.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // Mehr als zwei Nachkommastellen nur, wenn sie null sind (z. B. „12.5000“).
    let (cent_teil, rest) = nachkomma.split_at(nachkomma.len().min(2));
    if rest.chars().any(|c| c != '0') {
        return None;
    }
    let euro: i64 = if ganz.is_empty() {
        0
    } else {
        ganz.parse().ok()?
    };
    let cent: i64 = match cent_teil.len() {
        0 => 0,
        1 => cent_teil.parse::<i64>().ok()? * 10,
        _ => cent_teil.parse().ok()?,
    };
    let wert = euro.checked_mul(100)?.checked_add(cent)?;
    Some(Cent::new(if negativ { -wert } else { wert }))
}

/// Erkennt die Schreibweise eines einzelnen Betrags. Bei Zweifel (z. B. „1.234“) deutsch.
fn stil_erkennen(t: &str) -> Dezimal {
    let komma = t.rfind(',');
    let punkt = t.rfind('.');
    match (komma, punkt) {
        (Some(k), Some(p)) => {
            if k > p {
                Dezimal::Komma
            } else {
                Dezimal::Punkt
            }
        }
        (Some(_), None) => Dezimal::Komma,
        (None, Some(p)) => {
            let danach = t.len() - p - 1;
            // „12.5“ oder „12.50“ ist englisch, „1.234“ und „1.234.567“ sind deutsche Tausender.
            if t.matches('.').count() == 1 && danach != 3 {
                Dezimal::Punkt
            } else {
                Dezimal::Komma
            }
        }
        (None, None) => Dezimal::Komma,
    }
}

/// Erkennt die Schreibweise einer ganzen Spalte: Die Mehrheit eindeutiger Werte entscheidet.
pub fn stil_der_spalte<'a>(werte: impl Iterator<Item = &'a str>) -> Option<Dezimal> {
    let (mut komma, mut punkt) = (0, 0);
    for w in werte {
        let t: String = w
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .collect();
        let k = t.rfind(',');
        let p = t.rfind('.');
        match (k, p) {
            (Some(k), Some(p)) if k > p => komma += 1,
            (Some(_), Some(_)) => punkt += 1,
            (Some(k), None) if t.len() - k - 1 <= 2 => komma += 1,
            (None, Some(p)) if t.len() - p - 1 <= 2 && t.matches('.').count() == 1 => punkt += 1,
            _ => {}
        }
    }
    match (komma, punkt) {
        (0, 0) => None,
        (k, p) if p > k => Some(Dezimal::Punkt),
        _ => Some(Dezimal::Komma),
    }
}

/// Liest ein Datum: „30.11.2026“, „30.11.26“, „2026-11-30“, „2026-11-30 10:12:44“,
/// „2026-11-30T10:12:44+01:00“, „30/11/2026“, „30-11-2026“, „20261130“.
pub fn datum_lesen(text: &str) -> Option<Tag> {
    let t = text.trim().trim_matches('"');
    let t = t.split(['T', ' ']).next().unwrap_or(t);
    if t.len() == 8 && t.chars().all(|c| c.is_ascii_digit()) {
        let jahr: i32 = t[0..4].parse().ok()?;
        return tag_bauen(jahr, t[4..6].parse().ok()?, t[6..8].parse().ok()?);
    }
    let teile: Vec<&str> = t.split(['.', '-', '/']).collect();
    if teile.len() != 3
        || teile
            .iter()
            .any(|x| x.is_empty() || !x.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    if teile[0].len() == 4 {
        return tag_bauen(
            teile[0].parse().ok()?,
            teile[1].parse().ok()?,
            teile[2].parse().ok()?,
        );
    }
    let jahr: i32 = match teile[2].len() {
        4 => teile[2].parse().ok()?,
        2 => 2000 + teile[2].parse::<i32>().ok()?,
        _ => return None,
    };
    tag_bauen(jahr, teile[1].parse().ok()?, teile[0].parse().ok()?)
}

fn tag_bauen(jahr: i32, monat: u8, tag: u8) -> Option<Tag> {
    if !(1990..=2100).contains(&jahr) {
        return None;
    }
    Date::from_calendar_date(jahr, Month::try_from(monat).ok()?, tag).ok()
}

/// Spaltenname vereinfacht: klein, Umlaute ausgeschrieben, nur Buchstaben und Ziffern.
/// „Beguenstigter/Zahlungspflichtiger“ und „Begünstigter / Zahlungspflichtiger“ werden gleich.
pub fn einfach(text: &str) -> String {
    let mut aus = String::new();
    for c in text.trim().trim_start_matches('\u{feff}').chars() {
        match c {
            'ä' | 'Ä' => aus.push_str("ae"),
            'ö' | 'Ö' => aus.push_str("oe"),
            'ü' | 'Ü' => aus.push_str("ue"),
            'ß' => aus.push_str("ss"),
            c if c.is_alphanumeric() => aus.extend(c.to_lowercase()),
            _ => {}
        }
    }
    aus
}

/// Sieht der Text wie eine IBAN aus? (Nur die Form, keine Prüfziffer – auch erfundene „DE00…“.)
pub fn ist_iban(text: &str) -> bool {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 15
        && t.len() <= 34
        && t.chars().take(2).all(|c| c.is_ascii_alphabetic())
        && t.chars().skip(2).take(2).all(|c| c.is_ascii_digit())
        && t.chars().skip(4).all(|c| c.is_ascii_alphanumeric())
}

/// Sucht eine IBAN irgendwo im Text (z. B. „Girokonto DE00 1203 …“ oder „DE00… / Girokonto“).
pub fn iban_finden(text: &str) -> Option<String> {
    let woerter: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c == '/' || c == ';')
        .collect();
    for start in 0..woerter.len() {
        let w = woerter[start];
        if w.len() >= 4
            && w.chars().take(2).all(|c| c.is_ascii_uppercase())
            && w.chars().skip(2).take(2).all(|c| c.is_ascii_digit())
        {
            // Entweder ein Wort („DE00120300…“) oder Vierergruppen („DE00 1203 0000 …“).
            let mut zusammen = String::new();
            if w.len() > 4 {
                zusammen.push_str(w);
            } else {
                for teil in &woerter[start..] {
                    if teil.is_empty()
                        || teil.len() > 4
                        || !teil.chars().all(|c| c.is_ascii_alphanumeric())
                    {
                        break;
                    }
                    zusammen.push_str(teil);
                }
            }
            if ist_iban(&zusammen) {
                return Some(crate::auszug::iban_normal(&zusammen));
            }
        }
    }
    None
}

/// Mandatsreferenz und Gläubiger-ID aus einem Verwendungszweck, falls die Bank sie nur dort
/// mitliefert (SEPA-Kürzel „MREF+“, „CRED+“ oder Wörter wie „Mandatsref:“, „Gläubiger-ID:“).
pub fn sepa_angaben(text: &str) -> (Option<String>, Option<String>) {
    let wert_nach = |marken: &[&str]| -> Option<String> {
        for m in marken {
            if let Some(pos) = text.find(m) {
                let rest = text[pos + m.len()..].trim_start_matches([' ', ':', '+']);
                let wert: String = rest
                    .chars()
                    .take_while(|c| !c.is_whitespace() && *c != '+' && *c != ',')
                    .collect();
                if wert.len() >= 3 {
                    return Some(wert);
                }
            }
        }
        None
    };
    (
        wert_nach(&[
            "MREF+",
            "Mandatsref.",
            "Mandatsref",
            "Mandatsreferenz",
            "Mandat",
        ]),
        wert_nach(&[
            "CRED+",
            "Gläubiger-ID",
            "Glaeubiger-ID",
            "Gläubiger ID",
            "Gläubiger-Id",
        ]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn betraege_in_vielen_schreibweisen() {
        let c = |t: &str| betrag_lesen(t, None).map(Cent::als_cent);
        assert_eq!(c("-1.234,56"), Some(-123_456));
        assert_eq!(c("1.234,56-"), Some(-123_456));
        assert_eq!(c("−12,50 €"), Some(-1_250));
        assert_eq!(c("-12.5"), Some(-1_250));
        assert_eq!(c("+3,00 EUR"), Some(300));
        assert_eq!(c("1,234.56"), Some(123_456));
        assert_eq!(c("1.234"), Some(123_400));
        assert_eq!(c("0,99"), Some(99));
        assert_eq!(c("(12,50)"), Some(-1_250));
        assert_eq!(c("12.5000"), Some(1_250));
        assert_eq!(
            c("12,345"),
            None,
            "drei Nachkommastellen sind kein Geldbetrag"
        );
        assert_eq!(c("abc"), None);
        assert_eq!(c(""), None);
        assert_eq!(
            betrag_lesen("1.234", Some(Dezimal::Komma)).map(Cent::als_cent),
            Some(123_400)
        );
        assert_eq!(
            betrag_lesen("-0.5", Some(Dezimal::Punkt)).map(Cent::als_cent),
            Some(-50)
        );
    }

    #[test]
    fn spaltenstil() {
        assert_eq!(
            stil_der_spalte(["-12.50", "3.00", "1234.56"].into_iter()),
            Some(Dezimal::Punkt)
        );
        assert_eq!(
            stil_der_spalte(["-12,50", "1.234,00"].into_iter()),
            Some(Dezimal::Komma)
        );
    }

    #[test]
    fn daten_in_vielen_schreibweisen() {
        let d = date!(2026 - 11 - 30);
        for t in [
            "30.11.2026",
            "30.11.26",
            "2026-11-30",
            "2026-11-30 10:12:44",
            "2026-11-30T10:12:44+01:00",
            "30/11/2026",
            "20261130",
            " \"30.11.2026\" ",
        ] {
            assert_eq!(datum_lesen(t), Some(d), "{t}");
        }
        assert_eq!(datum_lesen("31.02.2026"), None);
        assert_eq!(datum_lesen("Gebucht"), None);
        assert_eq!(datum_lesen("12,50"), None);
    }

    #[test]
    fn zeichensaetze() {
        assert_eq!(dekodieren("Bäckerei".as_bytes()), "Bäckerei");
        assert_eq!(dekodieren(b"\xEF\xBB\xBFB\xC3\xA4ckerei"), "Bäckerei");
        assert_eq!(dekodieren(b"B\xE4ckerei \x80"), "Bäckerei €");
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("Bä".encode_utf16().flat_map(|e| e.to_le_bytes()))
            .collect();
        assert_eq!(dekodieren(&utf16), "Bä");
    }

    #[test]
    fn namen_und_iban() {
        assert_eq!(
            einfach("Begünstigter / Zahlungspflichtiger"),
            "beguenstigterzahlungspflichtiger"
        );
        assert_eq!(einfach("\u{feff}\"Betrag (€)\""), "betrag");
        assert!(ist_iban("DE00 1234 5678 9012 3456 78"));
        assert!(!ist_iban("1234567890"));
        assert_eq!(
            iban_finden("Girokonto DE00 1203 0000 0000 2222 02").as_deref(),
            Some("DE00120300000000222202")
        );
        assert_eq!(
            iban_finden("DE00120300000000222202 / Girokonto").as_deref(),
            Some("DE00120300000000222202")
        );
        assert_eq!(iban_finden("Kreditkarte 4930"), None);
    }

    #[test]
    fn sepa_angaben_im_text() {
        let (m, g) = sepa_angaben("EREF+X MREF+M-0815 CRED+DE00ZZZ0000001 SVWZ+Beitrag");
        assert_eq!(m.as_deref(), Some("M-0815"));
        assert_eq!(g.as_deref(), Some("DE00ZZZ0000001"));
        let (m, g) = sepa_angaben("Beitrag 11/2026 Mandatsref: FIT-77 Gläubiger-ID: DE00ZZZ01");
        assert_eq!(m.as_deref(), Some("FIT-77"));
        assert_eq!(g.as_deref(), Some("DE00ZZZ01"));
    }
}
