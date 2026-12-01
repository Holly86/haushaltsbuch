//! U2 · Aufnahmedatum aus einem JPEG-Foto lesen (EXIF `DateTimeOriginal`), ohne fremde Bibliothek.
//!
//! Ein JPEG besteht aus Abschnitten (`FF xx` + Länge). Der Abschnitt APP1 (`FF E1`) mit der Kennung
//! „Exif\0\0“ enthält einen kleinen TIFF-Block: Kopf (Byte-Reihenfolge `II`/`MM`, 42, Versatz der
//! ersten Liste), dann Listen von Einträgen (Kennung, Typ, Anzahl, Wert oder Versatz).
//! Gesucht wird in dieser Reihenfolge: `DateTimeOriginal` (0x9003) und `DateTimeDigitized` (0x9004)
//! in der Exif-Liste (Verweis 0x8769), sonst `DateTime` (0x0132) in der ersten Liste.
//! Die Zeit steht dort als Text „JJJJ:MM:TT hh:mm:ss“ in Ortszeit der Kamera (ohne Zeitzone).
//!
//! Alles ist streng begrenzt: Was nicht passt, ergibt `None` – nie einen Absturz.

use time::{Date, Month, PrimitiveDateTime, Time};

const DATUM_AUFNAHME: u16 = 0x9003;
const DATUM_DIGITAL: u16 = 0x9004;
const DATUM_DATEI: u16 = 0x0132;
const EXIF_LISTE: u16 = 0x8769;
/// Typ „ASCII“ im TIFF-Block.
const TYP_TEXT: u16 = 2;
/// Typ „LONG“ (4 Byte) für den Verweis auf die Exif-Liste.
const TYP_LONG: u16 = 4;

/// Aufnahmezeitpunkt (Ortszeit der Kamera) aus einem JPEG, wenn er lesbar ist.
pub fn aufnahme(jpeg: &[u8]) -> Option<PrimitiveDateTime> {
    let tiff = exif_block(jpeg)?;
    let t = Tiff::neu(tiff)?;
    let erste = t.u32(4)? as usize;
    let mut exif = None;
    let mut datei = None;
    for (kennung, typ, anzahl, wert_an) in t.eintraege(erste)? {
        match kennung {
            EXIF_LISTE if typ == TYP_LONG => exif = t.u32(wert_an).map(|v| v as usize),
            DATUM_DATEI if typ == TYP_TEXT => datei = t.text(anzahl, wert_an),
            _ => {}
        }
    }
    let mut aufnahme = None;
    let mut digital = None;
    if let Some(liste) = exif {
        for (kennung, typ, anzahl, wert_an) in t.eintraege(liste).unwrap_or_default() {
            match kennung {
                DATUM_AUFNAHME if typ == TYP_TEXT => aufnahme = t.text(anzahl, wert_an),
                DATUM_DIGITAL if typ == TYP_TEXT => digital = t.text(anzahl, wert_an),
                _ => {}
            }
        }
    }
    [aufnahme, digital, datei]
        .into_iter()
        .flatten()
        .find_map(|text| zeit_lesen(&text))
}

/// Der TIFF-Block aus dem APP1-Abschnitt „Exif“.
fn exif_block(jpeg: &[u8]) -> Option<&[u8]> {
    if !jpeg.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut pos = 2;
    while pos + 4 <= jpeg.len() {
        if jpeg[pos] != 0xFF {
            return None;
        }
        let marke = jpeg[pos + 1];
        match marke {
            // Füllbyte
            0xFF => {
                pos += 1;
                continue;
            }
            // Ende des Bildes oder Beginn der Bilddaten: danach kommt kein EXIF mehr.
            0xD9 | 0xDA => return None,
            // Abschnitte ohne Länge
            0x01 | 0xD0..=0xD7 => {
                pos += 2;
                continue;
            }
            _ => {}
        }
        let laenge = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        if laenge < 2 || pos + 2 + laenge > jpeg.len() {
            return None;
        }
        let daten = &jpeg[pos + 4..pos + 2 + laenge];
        if marke == 0xE1 && daten.starts_with(b"Exif\0\0") {
            return Some(&daten[6..]);
        }
        pos += 2 + laenge;
    }
    None
}

struct Tiff<'a> {
    daten: &'a [u8],
    klein: bool,
}

impl<'a> Tiff<'a> {
    fn neu(daten: &'a [u8]) -> Option<Self> {
        let klein = match daten.get(0..2)? {
            b"II" => true,
            b"MM" => false,
            _ => return None,
        };
        let t = Tiff { daten, klein };
        (t.u16(2)? == 42).then_some(t)
    }

    fn u16(&self, an: usize) -> Option<u16> {
        let b: [u8; 2] = self.daten.get(an..an.checked_add(2)?)?.try_into().ok()?;
        Some(if self.klein {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    }

    fn u32(&self, an: usize) -> Option<u32> {
        let b: [u8; 4] = self.daten.get(an..an.checked_add(4)?)?.try_into().ok()?;
        Some(if self.klein {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    }

    /// Einträge einer Liste: (Kennung, Typ, Anzahl, Stelle des Werts bzw. des Versatzes).
    fn eintraege(&self, an: usize) -> Option<Vec<(u16, u16, u32, usize)>> {
        let anzahl = self.u16(an)? as usize;
        // Eine echte Liste hat wenige Dutzend Einträge; mehr ist kaputt.
        if anzahl > 500 {
            return None;
        }
        let mut liste = Vec::with_capacity(anzahl);
        for i in 0..anzahl {
            let e = an + 2 + i * 12;
            liste.push((self.u16(e)?, self.u16(e + 2)?, self.u32(e + 4)?, e + 8));
        }
        Some(liste)
    }

    /// Text-Wert: bis 4 Zeichen stehen direkt im Eintrag, längere am Versatz.
    fn text(&self, anzahl: u32, wert_an: usize) -> Option<String> {
        let n = anzahl as usize;
        if n == 0 || n > 64 {
            return None;
        }
        let start = if n <= 4 {
            wert_an
        } else {
            self.u32(wert_an)? as usize
        };
        let roh = self.daten.get(start..start.checked_add(n)?)?;
        let ende = roh.iter().position(|b| *b == 0).unwrap_or(n);
        String::from_utf8(roh[..ende].to_vec()).ok()
    }
}

/// „2026:11:30 08:15:00“ → Zeitpunkt. Nullen („0000:00:00 …“) gelten als „nicht gesetzt“.
fn zeit_lesen(text: &str) -> Option<PrimitiveDateTime> {
    let t = text.trim();
    let zahl = |von: usize, bis: usize| -> Option<u32> {
        let s = t.get(von..bis)?;
        s.chars()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse().ok())?
    };
    let b = t.as_bytes();
    if b.len() < 19 || b[4] != b':' || b[7] != b':' || b[13] != b':' {
        return None;
    }
    let jahr = zahl(0, 4)? as i32;
    let monat = Month::try_from(zahl(5, 7)? as u8).ok()?;
    let tag = Date::from_calendar_date(jahr, monat, zahl(8, 10)? as u8).ok()?;
    let zeit = Time::from_hms(
        zahl(11, 13)? as u8,
        zahl(14, 16)? as u8,
        zahl(17, 19)? as u8,
    )
    .ok()?;
    (jahr >= 1990).then(|| PrimitiveDateTime::new(tag, zeit))
}

/// Ein kleines JPEG mit Aufnahmedatum – nur für Tests (Aufbau wie von einer Kamera).
#[cfg(test)]
pub(crate) fn test_jpeg(datum: &str, gross_endian: bool) -> Vec<u8> {
    let w16 = |v: u16| {
        if gross_endian {
            v.to_be_bytes().to_vec()
        } else {
            v.to_le_bytes().to_vec()
        }
    };
    let w32 = |v: u32| {
        if gross_endian {
            v.to_be_bytes().to_vec()
        } else {
            v.to_le_bytes().to_vec()
        }
    };
    let mut text = datum.as_bytes().to_vec();
    text.push(0);
    // TIFF: Kopf (8) · erste Liste bei 8 mit 1 Eintrag (2 + 12 + 4) · Exif-Liste bei 26 mit 1 Eintrag · Text bei 44
    let mut tiff = Vec::new();
    tiff.extend(if gross_endian { b"MM" } else { b"II" });
    tiff.extend(w16(42));
    tiff.extend(w32(8));
    tiff.extend(w16(1));
    tiff.extend(w16(EXIF_LISTE));
    tiff.extend(w16(TYP_LONG));
    tiff.extend(w32(1));
    tiff.extend(w32(26));
    tiff.extend(w32(0));
    tiff.extend(w16(1));
    tiff.extend(w16(DATUM_AUFNAHME));
    tiff.extend(w16(TYP_TEXT));
    tiff.extend(w32(text.len() as u32));
    tiff.extend(w32(44));
    tiff.extend(w32(0));
    assert_eq!(tiff.len(), 44);
    tiff.extend(&text);
    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend(tiff);
    let mut jpeg = vec![0xFF, 0xD8];
    // Ein APP0-Abschnitt davor (JFIF), wie bei vielen Kameras.
    jpeg.extend([0xFF, 0xE0, 0x00, 0x07]);
    jpeg.extend(b"JFIF\0");
    jpeg.extend([0xFF, 0xE1]);
    jpeg.extend(((app1.len() + 2) as u16).to_be_bytes());
    jpeg.extend(app1);
    jpeg.extend([0xFF, 0xD9]);
    jpeg
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn aufnahmedatum_in_beiden_byte_reihenfolgen() {
        for gross in [false, true] {
            let jpeg = test_jpeg("2026:11:30 23:58:07", gross);
            assert_eq!(aufnahme(&jpeg), Some(datetime!(2026-11-30 23:58:07)));
        }
    }

    #[test]
    fn kaputtes_oder_fehlendes_exif_ergibt_nichts() {
        assert_eq!(aufnahme(b""), None);
        assert_eq!(aufnahme(b"\x89PNG\r\n"), None);
        assert_eq!(aufnahme(&[0xFF, 0xD8, 0xFF, 0xD9]), None);
        assert_eq!(aufnahme(&test_jpeg("0000:00:00 00:00:00", false)), None);
        assert_eq!(aufnahme(&test_jpeg("2026:13:01 10:00:00", false)), None);
        // Abgeschnitten: an jeder Stelle darf nichts abstürzen.
        let jpeg = test_jpeg("2026:11:30 08:15:00", false);
        for n in 0..jpeg.len() - 2 {
            let _ = aufnahme(&jpeg[..n]);
        }
        // Zufällige Bytes im TIFF-Block
        let mut kaputt = jpeg.clone();
        for b in kaputt.iter_mut().skip(20).take(30) {
            *b = 0xEE;
        }
        let _ = aufnahme(&kaputt);
    }
}
