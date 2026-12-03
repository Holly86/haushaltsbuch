//! Schritt 7 · B: Bankzeichen und eigenes Bild je Konto.
//!
//! Keine echten Logos (Marken- und Urheberrecht; das Programm wird unter GPL weitergegeben).
//! Stattdessen ein **Bankzeichen**: das Kürzel der Bank im farbigen Kreis. Das Kürzel kommt aus
//! dem Banknamen (Tabelle gängiger Banken), sonst aus der Bankleitzahl in einer deutschen IBAN
//! (bekannte Direktbanken, sonst die Bankengruppe an der vierten Stelle), sonst aus den
//! Anfangsbuchstaben. Die Farbe ist eine Nummer in der eigenen Palette der Oberfläche
//! (nicht die Markenfarbe). Wer möchte, setzt je Konto ein eigenes Bild; es liegt wie alles
//! andere verschlüsselt in der Haushaltsdatei.

use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

/// So viele Farben hat die Palette (`--bankzeichen-0` … in `app/src/teile/bankzeichen.css`).
pub const FARBEN: u8 = 8;

/// Größtes erlaubtes Bild (nach dem Verkleinern auf 96 px reicht das reichlich).
pub const BILD_HOECHSTENS_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Bankzeichen {
    pub konto_id: i64,
    /// Name des Kontos (eindeutig im Haushalt).
    pub konto: String,
    /// „S“, „VR“, „DKB“ … höchstens drei Zeichen.
    pub kuerzel: String,
    /// Nummer in der eigenen Palette (0 bis `FARBEN - 1`).
    pub farbe: u8,
    /// Für den Tooltip, z. B. „Sparkasse“.
    pub titel: String,
    /// Eigenes Bild als `data:`-Adresse, sonst nichts.
    pub bild: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BankzeichenAnsicht {
    /// Alle Konten, auch aufgelöste (alte Buchungen zeigen sie noch).
    pub konten: Vec<Bankzeichen>,
}

/// Gängige Banken: Wörter im Namen → Kürzel, Name, Farbe.
const BANKEN: &[(&str, &str, &str, u8)] = &[
    ("sparkasse", "S", "Sparkasse", 0),
    ("volksbank", "VR", "Volksbank", 1),
    ("raiffeisen", "VR", "Raiffeisenbank", 1),
    ("vr bank", "VR", "VR-Bank", 1),
    ("deutsche bank", "DB", "Deutsche Bank", 2),
    ("postbank", "PB", "Postbank", 3),
    ("commerzbank", "CB", "Commerzbank", 4),
    ("comdirect", "CD", "comdirect", 5),
    ("deutsche kreditbank", "DKB", "DKB", 6),
    ("dkb", "DKB", "DKB", 6),
    ("ing", "ING", "ING", 7),
    ("ing diba", "ING", "ING", 7),
    ("n26", "N26", "N26", 3),
    ("consorsbank", "CS", "Consorsbank", 2),
    ("consors finanz", "CF", "Consors Finanz", 5),
    ("hypovereinsbank", "HVB", "HypoVereinsbank", 6),
    ("unicredit", "HVB", "HypoVereinsbank", 6),
    ("targobank", "TB", "Targobank", 7),
    ("santander", "SAN", "Santander", 0),
    ("sparda", "SD", "Sparda-Bank", 4),
    ("psd bank", "PSD", "PSD Bank", 1),
    ("gls", "GLS", "GLS Bank", 3),
    ("triodos", "TRI", "Triodos", 5),
    ("openbank", "OB", "Openbank", 1),
    ("trade republic", "TR", "Trade Republic", 2),
    ("scalable", "SC", "Scalable Capital", 6),
    ("barclays", "BC", "Barclays", 7),
    ("american express", "AX", "American Express", 1),
    ("amex", "AX", "American Express", 1),
    ("advanzia", "AV", "Advanzia", 0),
    ("hanseatic", "HB", "Hanseatic Bank", 3),
    ("bw bank", "BW", "BW-Bank", 5),
    ("landesbank", "LB", "Landesbank", 6),
    ("paypal", "PP", "PayPal", 7),
    ("revolut", "R", "Revolut", 2),
];

/// Bekannte Bankleitzahlen bundesweiter Direktbanken (öffentliche Angaben der Bundesbank).
const BLZ: &[(&str, &str, &str, u8)] = &[
    ("12030000", "DKB", "DKB", 6),
    ("50010517", "ING", "ING", 7),
    ("10011001", "N26", "N26", 3),
    ("200411", "CD", "comdirect", 5),
    ("76030080", "CS", "Consorsbank", 2),
];

/// Bankengruppe an der vierten Stelle der Bankleitzahl.
fn bankengruppe(blz: &str) -> Option<(&'static str, &'static str, u8)> {
    Some(match blz.chars().nth(3)? {
        '5' => ("S", "Sparkasse", 0),
        '6' | '9' => ("VR", "Volksbank oder Raiffeisenbank", 1),
        '4' | '8' => ("CB", "Commerzbank", 4),
        '7' => ("DB", "Deutsche Bank", 2),
        _ => return None,
    })
}

/// Klein, nur Buchstaben und Ziffern, Wörter mit einem Leerzeichen getrennt, außen gepolstert.
fn woerter(text: &str) -> String {
    let einfach: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    format!(
        " {} ",
        einfach.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

fn streuen(text: &str) -> u8 {
    let summe: u32 = text
        .to_lowercase()
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(u32::from(b)));
    (summe % u32::from(FARBEN)) as u8
}

fn anfangsbuchstaben(text: &str) -> String {
    const FUELL: &[&str] = &[
        "zu", "und", "der", "die", "das", "von", "am", "im", "bank", "konto",
    ];
    let teile: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !FUELL.contains(&w.to_lowercase().as_str()))
        .collect();
    let mut k: String = match teile.as_slice() {
        [] => String::new(),
        [eins] => eins.chars().take(2).collect(),
        [a, b, ..] => a.chars().take(1).chain(b.chars().take(1)).collect(),
    };
    k = k.to_uppercase();
    if k.is_empty() { "?".into() } else { k }
}

/// Kürzel, Name und Farbe für ein Konto.
pub fn zeichen_fuer(bank: &str, iban: &str, art: &str, kontoname: &str) -> (String, String, u8) {
    if art == "bargeld" {
        let titel = if bank.trim().is_empty() {
            "Bargeld"
        } else {
            bank.trim()
        };
        return ("€".into(), titel.into(), 3);
    }
    let w = woerter(bank);
    // Längste passende Angabe zuerst („deutsche kreditbank“ vor „deutsche bank“ ist egal, aber
    // „ing diba“ vor „ing“).
    let mut treffer: Option<&(&str, &str, &str, u8)> = None;
    for eintrag in BANKEN {
        // Kurze Angaben („ing“, „dkb“) nur als ganzes Wort, lange auch in Wörtern
        // („Stadtsparkasse“, „Raiffeisenbank“).
        let passt = if eintrag.0.len() >= 5 && !eintrag.0.contains(' ') {
            w.split_whitespace().any(|x| x.contains(eintrag.0))
        } else {
            w.contains(&format!(" {} ", eintrag.0))
        };
        if passt && treffer.is_none_or(|t| eintrag.0.len() > t.0.len()) {
            treffer = Some(eintrag);
        }
    }
    if let Some((_, k, t, f)) = treffer {
        return ((*k).into(), (*t).into(), *f);
    }
    let normal = crate::auszug::iban_normal(iban);
    if normal.starts_with("DE") && normal.len() == 22 {
        let blz = &normal[4..12];
        if let Some((_, k, t, f)) = BLZ.iter().find(|(b, ..)| blz.starts_with(b)) {
            let titel = if bank.trim().is_empty() {
                *t
            } else {
                bank.trim()
            };
            return ((*k).into(), titel.into(), *f);
        }
        if let Some((k, t, f)) = bankengruppe(blz) {
            let titel = if bank.trim().is_empty() {
                t
            } else {
                bank.trim()
            };
            return (k.into(), titel.into(), f);
        }
    }
    let grundlage = if bank.trim().is_empty() {
        kontoname
    } else {
        bank
    };
    let titel = if bank.trim().is_empty() {
        kontoname.trim()
    } else {
        bank.trim()
    };
    (
        anfangsbuchstaben(grundlage),
        titel.into(),
        streuen(grundlage),
    )
}

/// Bankzeichen aller Konten.
pub fn bankzeichen_ansicht(h: &Haushalt) -> Ergebnis<BankzeichenAnsicht> {
    let mut stmt = h.conn.prepare(
        "SELECT k.id, k.name, k.bank, COALESCE(k.iban, ''), k.art, b.art, b.inhalt
         FROM konto k LEFT JOIN konto_bild b ON b.konto_id = k.id
         ORDER BY k.aktiv DESC, k.sortierung, k.id",
    )?;
    type Roh = (
        i64,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<Vec<u8>>,
    );
    let roh: Vec<Roh> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let konten = roh
        .into_iter()
        .map(|(id, name, bank, iban, art, bild_art, inhalt)| {
            let (kuerzel, titel, farbe) = zeichen_fuer(&bank, &iban, &art, &name);
            Bankzeichen {
                konto_id: id,
                konto: name,
                kuerzel,
                farbe,
                titel,
                bild: bild_art.zip(inhalt).map(|(a, i)| data_adresse(&a, &i)),
            }
        })
        .collect();
    Ok(BankzeichenAnsicht { konten })
}

/// Ein geprüftes Bild: Art und Inhalt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bild {
    pub art: &'static str,
    pub inhalt: Vec<u8>,
}

/// Prüft ein Bild aus dem Formular (`data:image/png;base64,…`). Leer = kein Bild.
pub fn bild_pruefen(eingabe: &str) -> Ergebnis<Option<Bild>> {
    let t = eingabe.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let falsch = |s: &str| Err(Fehler::Ungueltig(s.into()));
    let Some((kopf, daten)) = t.strip_prefix("data:").and_then(|r| r.split_once(',')) else {
        return falsch(
            "Das Bild ließ sich nicht lesen. Bitte ein PNG-, JPEG- oder WebP-Bild wählen.",
        );
    };
    let art = match kopf {
        "image/png;base64" => "image/png",
        "image/jpeg;base64" => "image/jpeg",
        "image/webp;base64" => "image/webp",
        _ => return falsch("Bitte ein Bild als PNG, JPEG oder WebP wählen."),
    };
    let Some(inhalt) = base64_lesen(daten) else {
        return falsch(
            "Das Bild ließ sich nicht lesen. Bitte ein PNG-, JPEG- oder WebP-Bild wählen.",
        );
    };
    if inhalt.len() > BILD_HOECHSTENS_BYTES {
        return falsch("Das Bild ist zu groß (höchstens 256 KB). Bitte ein kleineres wählen.");
    }
    let passt = match art {
        "image/png" => inhalt.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => inhalt.starts_with(&[0xFF, 0xD8, 0xFF]),
        _ => inhalt.len() > 12 && &inhalt[..4] == b"RIFF" && &inhalt[8..12] == b"WEBP",
    };
    if !passt {
        return falsch("Die Datei ist kein Bild der angegebenen Art.");
    }
    Ok(Some(Bild { art, inhalt }))
}

/// Das Bild eines Kontos als `data:`-Adresse (leer ohne Bild).
pub fn bild_lesen(h: &Haushalt, konto_id: i64) -> Ergebnis<String> {
    let roh: Option<(String, Vec<u8>)> = h
        .conn
        .query_row(
            "SELECT art, inhalt FROM konto_bild WHERE konto_id = ?1",
            params![konto_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(roh.map(|(a, i)| data_adresse(&a, &i)).unwrap_or_default())
}

/// Setzt oder entfernt das Bild eines Kontos.
pub fn bild_setzen(h: &Haushalt, konto_id: i64, bild: Option<&Bild>) -> Ergebnis<()> {
    match bild {
        Some(b) => {
            h.conn.execute(
                "INSERT INTO konto_bild (konto_id, art, inhalt) VALUES (?1, ?2, ?3)
                 ON CONFLICT(konto_id) DO UPDATE SET art = excluded.art, inhalt = excluded.inhalt",
                params![konto_id, b.art, b.inhalt],
            )?;
        }
        None => {
            h.conn.execute(
                "DELETE FROM konto_bild WHERE konto_id = ?1",
                params![konto_id],
            )?;
        }
    }
    Ok(())
}

fn data_adresse(art: &str, inhalt: &[u8]) -> String {
    format!("data:{art};base64,{}", base64_schreiben(inhalt))
}

const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_schreiben(daten: &[u8]) -> String {
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let b = [
            block[0],
            *block.get(1).unwrap_or(&0),
            *block.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= block.len() {
                aus.push(ZEICHEN[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

fn base64_lesen(text: &str) -> Option<Vec<u8>> {
    let wert = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let rein: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let ohne: &[u8] = {
        let mut ende = rein.len();
        while ende > 0 && rein[ende - 1] == b'=' {
            ende -= 1;
        }
        &rein[..ende]
    };
    if rein.len() - ohne.len() > 2 || ohne.len() % 4 == 1 {
        return None;
    }
    let mut aus = Vec::with_capacity(ohne.len() * 3 / 4);
    for block in ohne.chunks(4) {
        let mut n = 0u32;
        for (i, c) in block.iter().enumerate() {
            n |= wert(*c)? << (18 - 6 * i);
        }
        aus.push((n >> 16) as u8);
        if block.len() > 2 {
            aus.push((n >> 8) as u8);
        }
        if block.len() > 3 {
            aus.push(n as u8);
        }
    }
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kuerzel_aus_dem_banknamen() {
        assert_eq!(zeichen_fuer("Sparkasse", "", "giro", "x").0, "S");
        assert_eq!(
            zeichen_fuer("Stadtsparkasse Musterstadt", "", "giro", "x").0,
            "S"
        );
        assert_eq!(zeichen_fuer("DKB", "", "giro", "x").0, "DKB");
        assert_eq!(zeichen_fuer("ING-DiBa", "", "giro", "x").0, "ING");
        assert_eq!(
            zeichen_fuer("Volksbank Mittelhessen", "", "giro", "x").0,
            "VR"
        );
        assert_eq!(
            zeichen_fuer("Consors Finanz", "", "kreditkarte", "x").0,
            "CF"
        );
        // „ing“ nur als eigenes Wort, nicht in „Göttingen“.
        assert_eq!(zeichen_fuer("Sparkasse Göttingen", "", "giro", "x").0, "S");
    }

    #[test]
    fn kuerzel_aus_der_bankleitzahl() {
        // Erfundene IBANs (Prüfziffer 00), nur die Bankleitzahl zählt.
        let (k, t, _) = zeichen_fuer("", "DE00 1203 0000 0000 2222 02", "giro", "Girokonto");
        assert_eq!((k.as_str(), t.as_str()), ("DKB", "DKB"));
        // Vierte Stelle 5 = Sparkassen, 6/9 = Genossenschaftsbanken.
        assert_eq!(
            zeichen_fuer("", "DE00 2505 0180 0000 1111 01", "giro", "G").0,
            "S"
        );
        assert_eq!(
            zeichen_fuer("", "DE00 5009 0000 0000 1111 01", "giro", "G").0,
            "VR"
        );
        // Ausland: keine Bankleitzahl – Anfangsbuchstaben des Kontos.
        assert_eq!(
            zeichen_fuer(
                "",
                "ES00 0073 0100 5000 4444 0404",
                "tagesgeld",
                "Tagesgeld Spanien"
            )
            .0,
            "TS"
        );
    }

    #[test]
    fn anfangsbuchstaben_und_bargeld() {
        assert_eq!(zeichen_fuer("Muster Privatbank", "", "giro", "x").0, "MP");
        assert_eq!(
            zeichen_fuer("Kasse zu Hause", "", "bargeld", "Bargeld").0,
            "€"
        );
        assert_eq!(zeichen_fuer("", "", "giro", "Haushaltskasse").0, "HA");
        // Gleiche Bank, gleiche Farbe; Farbe immer in der Palette.
        let a = zeichen_fuer("Muster Privatbank", "", "giro", "a").2;
        let b = zeichen_fuer("Muster Privatbank", "", "tagesgeld", "b").2;
        assert_eq!(a, b);
        assert!(a < FARBEN);
    }

    #[test]
    fn base64_hin_und_zurueck() {
        for laenge in 0..20 {
            let daten: Vec<u8> = (0..laenge).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(base64_lesen(&base64_schreiben(&daten)).unwrap(), daten);
        }
        assert_eq!(base64_schreiben(b"Tom"), "VG9t");
        assert_eq!(base64_lesen("TGVuYQ==").unwrap(), b"Lena");
        assert_eq!(base64_lesen("TG!u"), None);
    }

    #[test]
    fn bild_pruefen_nur_echte_bilder() {
        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0u8; 20]].concat();
        let adresse = data_adresse("image/png", &png);
        let b = bild_pruefen(&adresse).unwrap().unwrap();
        assert_eq!(b.art, "image/png");
        assert_eq!(b.inhalt, png);
        assert_eq!(bild_pruefen("").unwrap(), None);
        // Falsche Art, kein Bild, zu groß.
        assert!(bild_pruefen(&data_adresse("image/gif", &png)).is_err());
        assert!(bild_pruefen(&data_adresse("image/jpeg", &png)).is_err());
        assert!(bild_pruefen("data:image/png;base64,???").is_err());
        let gross = [
            b"\x89PNG\r\n\x1a\n".as_slice(),
            &vec![0u8; BILD_HOECHSTENS_BYTES],
        ]
        .concat();
        assert!(bild_pruefen(&data_adresse("image/png", &gross)).is_err());
    }
}
