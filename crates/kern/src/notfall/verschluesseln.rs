//! Verschlüsselung der Ansichtsfassung: AES-256-GCM, Schlüssel per PBKDF2-HMAC-SHA256.
//!
//! Dieselben Bausteine bietet jeder aktuelle Browser über WebCrypto an, darum lässt sich die
//! Datei dort ohne Programm entschlüsseln. Salz (16 Byte) und Nonce (12 Byte) sind je Datei
//! zufällig; das Prüfkennzeichen (16 Byte) hängt am Ende der verschlüsselten Daten – so erwartet
//! es auch WebCrypto.

use crate::fehler::{Ergebnis, Fehler};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// Durchläufe der Schlüsselableitung (Empfehlung für PBKDF2-HMAC-SHA256: mindestens 600.000).
pub const DURCHLAEUFE: u32 = 600_000;
pub const SALZ_LAENGE: usize = 16;
pub const NONCE_LAENGE: usize = 12;

/// Der unverschlüsselte Umschlag in der HTML-Datei: nur Verfahren, Zufallswerte und Geheimtext.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Umschlag {
    pub format: u32,
    /// „PBKDF2-SHA256/AES-256-GCM“
    pub verfahren: String,
    pub durchlaeufe: u32,
    /// Base64
    pub salz: String,
    /// Base64
    pub nonce: String,
    /// Base64: Geheimtext mit angehängtem Prüfkennzeichen.
    pub daten: String,
}

pub const VERFAHREN: &str = "PBKDF2-SHA256/AES-256-GCM";

fn schluessel(passphrase: &str, salz: &[u8], durchlaeufe: u32) -> Ergebnis<LessSafeKey> {
    let n = NonZeroU32::new(durchlaeufe)
        .ok_or_else(|| Fehler::Ungueltig("Ungültige Zahl an Durchläufen.".into()))?;
    let mut roh = [0u8; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        n,
        salz,
        passphrase.as_bytes(),
        &mut roh,
    );
    let ungebunden = UnboundKey::new(&AES_256_GCM, &roh)
        .map_err(|_| Fehler::Ungueltig("Schlüssel ließ sich nicht bilden.".into()))?;
    roh.fill(0);
    Ok(LessSafeKey::new(ungebunden))
}

/// Verschlüsselt mit zufälligem Salz und zufälliger Nonce.
pub fn verschluesseln(klartext: &[u8], passphrase: &str) -> Ergebnis<Umschlag> {
    let zufall = SystemRandom::new();
    let mut salz = [0u8; SALZ_LAENGE];
    let mut nonce = [0u8; NONCE_LAENGE];
    zufall
        .fill(&mut salz)
        .and_then(|_| zufall.fill(&mut nonce))
        .map_err(|_| Fehler::Ungueltig("Der Zufallsgenerator ist nicht verfügbar.".into()))?;
    verschluesseln_mit(klartext, passphrase, salz, nonce, DURCHLAEUFE)
}

/// Mit vorgegebenem Salz und Nonce. Nur für die Vorschaudaten des Beispielhaushalts, die bei jedem
/// Erzeugen gleich aussehen müssen – echte Dateien nutzen immer [`verschluesseln`].
pub(crate) fn verschluesseln_mit(
    klartext: &[u8],
    passphrase: &str,
    salz: [u8; SALZ_LAENGE],
    nonce: [u8; NONCE_LAENGE],
    durchlaeufe: u32,
) -> Ergebnis<Umschlag> {
    let key = schluessel(passphrase, &salz, durchlaeufe)?;
    let mut daten = klartext.to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::empty(),
        &mut daten,
    )
    .map_err(|_| Fehler::Ungueltig("Verschlüsseln ist fehlgeschlagen.".into()))?;
    Ok(Umschlag {
        format: 1,
        verfahren: VERFAHREN.into(),
        durchlaeufe,
        salz: base64(&salz),
        nonce: base64(&nonce),
        daten: base64(&daten),
    })
}

/// Entschlüsselt einen Umschlag. Falsche Passphrase oder veränderte Daten → `FalschePassphrase`.
pub fn entschluesseln(u: &Umschlag, passphrase: &str) -> Ergebnis<Vec<u8>> {
    if u.verfahren != VERFAHREN {
        return Err(Fehler::Ungueltig(format!(
            "Unbekanntes Verfahren: {}",
            u.verfahren
        )));
    }
    let defekt = || Fehler::Ungueltig("Die Datei ist beschädigt.".into());
    let salz = base64_lesen(&u.salz).ok_or_else(defekt)?;
    let nonce: [u8; NONCE_LAENGE] = base64_lesen(&u.nonce)
        .and_then(|n| n.try_into().ok())
        .ok_or_else(defekt)?;
    let mut daten = base64_lesen(&u.daten).ok_or_else(defekt)?;
    let key = schluessel(passphrase, &salz, u.durchlaeufe)?;
    let klar = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut daten,
        )
        .map_err(|_| Fehler::FalschePassphrase)?;
    Ok(klar.to_vec())
}

const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 (Standard-Alphabet, mit „=“), wie es `atob` im Browser liest.
pub fn base64(bytes: &[u8]) -> String {
    let mut aus = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for stueck in bytes.chunks(3) {
        let b = [
            stueck[0],
            *stueck.get(1).unwrap_or(&0),
            *stueck.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= stueck.len() {
                aus.push(ZEICHEN[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

/// Liest Base64; `None` bei ungültigen Zeichen oder falscher Länge.
pub fn base64_lesen(text: &str) -> Option<Vec<u8>> {
    let text = text.trim().as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let wert = |c: u8| ZEICHEN.iter().position(|&z| z == c).map(|p| p as u32);
    let mut aus = Vec::with_capacity(text.len() / 4 * 3);
    for gruppe in text.chunks(4) {
        let fuell = gruppe.iter().rev().take_while(|&&c| c == b'=').count();
        if fuell > 2 {
            return None;
        }
        let mut n = 0u32;
        for (i, &c) in gruppe.iter().enumerate() {
            let v = if i >= 4 - fuell { 0 } else { wert(c)? };
            n = (n << 6) | v;
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        aus.extend_from_slice(&bytes[..3 - fuell]);
    }
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_hin_und_zurueck() {
        for (roh, text) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(roh), text);
            assert_eq!(base64_lesen(text).as_deref(), Some(roh));
        }
        let alle: Vec<u8> = (0..=255).collect();
        assert_eq!(base64_lesen(&base64(&alle)), Some(alle));
        assert_eq!(base64_lesen("Zm9"), None);
        assert_eq!(base64_lesen("Zm9*"), None);
    }

    #[test]
    fn bekannter_pbkdf2_wert() {
        // RFC 7914, Abschnitt 11: PBKDF2-HMAC-SHA256, P="passwd", S="salt", c=1, dkLen=64 (erste 32 Byte).
        let mut aus = [0u8; 32];
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(1).unwrap(),
            b"salt",
            b"passwd",
            &mut aus,
        );
        assert_eq!(
            base64(&aus),
            base64(&[
                0x55, 0xac, 0x04, 0x6e, 0x56, 0xe3, 0x08, 0x9f, 0xec, 0x16, 0x91, 0xc2, 0x25, 0x44,
                0xb6, 0x05, 0xf9, 0x41, 0x85, 0x21, 0x6d, 0xde, 0x04, 0x65, 0xe6, 0x8b, 0x9d, 0x57,
                0xc2, 0x0d, 0xac, 0xbc,
            ])
        );
    }
}
