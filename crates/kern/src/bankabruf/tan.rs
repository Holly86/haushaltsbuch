//! TAN-Verfahren der Bank (aus den Bankparametern `HITANS`) und Geheimnisse im Arbeitsspeicher.
//!
//! Unterstützt wird das Zwei-Schritt-Verfahren mit Prozessvariante 2 (HKTAN Version 6 und 7):
//! Auftrag mit HKTAN Prozess 4, danach entweder die TAN mit Prozess 2 oder – bei Freigabe in der
//! App („entkoppelt“, nur Version 7) – Statusabfragen mit Prozess S, bis die Bank die Freigabe meldet.

use super::nachricht::{Segment, Wert};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// PIN oder TAN. Kein `Debug`, kein `Display`, kein `Serialize`: der Inhalt erscheint nirgends.
/// Beim Verwerfen wird der Speicher überschrieben.
pub struct Geheim(Zeroizing<String>);

impl Geheim {
    pub fn neu(wert: String) -> Geheim {
        Geheim(Zeroizing::new(wert))
    }

    pub(crate) fn zeigen(&self) -> &str {
        &self.0
    }

    pub fn ist_leer(&self) -> bool {
        self.0.trim().is_empty()
    }
}

impl From<String> for Geheim {
    fn from(wert: String) -> Self {
        Geheim::neu(wert)
    }
}

/// Ein TAN-Verfahren, wie die Bank es beschreibt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TanVerfahren {
    /// Sicherheitsfunktion, z. B. „942“. Wird im Zugang gespeichert.
    pub code: String,
    /// Name laut Bank, z. B. „App-Freigabe“.
    pub name: String,
    /// Freigabe in der App statt TAN-Eingabe.
    pub entkoppelt: bool,
    /// Die Bank will den Namen des TAN-Geräts wissen.
    pub medium_noetig: bool,
    /// Version des HKTAN-Segments (6 oder 7).
    pub version: u32,
    /// Bei Freigabe in der App: Sekunden bis zur ersten und zwischen den Abfragen, höchstens so oft.
    pub erste_abfrage_s: u32,
    pub abstand_s: u32,
    pub hoechstens: u32,
}

/// Felder je Verfahren in HITANS Version 6 bzw. 7.
fn feldzahl(version: u32) -> usize {
    if version >= 7 { 26 } else { 21 }
}

/// Liest die Verfahren aus den HITANS-Segmenten (höchste unterstützte Version, 6 oder 7).
pub fn verfahren_lesen(segmente: &[Segment]) -> Vec<TanVerfahren> {
    let Some(seg) = segmente
        .iter()
        .filter(|s| s.kennung == "HITANS" && (6..=7).contains(&s.version))
        .max_by_key(|s| s.version)
    else {
        return Vec::new();
    };
    let gruppe: Vec<&str> = seg.gruppe(3).iter().map(Wert::text).collect();
    let anzahl = feldzahl(seg.version);
    let mut liste = Vec::new();
    // Vorne: Einschritt erlaubt, mehrere Aufträge, Hash-Verfahren.
    for teil in gruppe.get(3..).unwrap_or(&[]).chunks(anzahl) {
        if teil.len() < 19 {
            break;
        }
        let zahl = |i: usize, standard: u32| {
            teil.get(i)
                .and_then(|t| t.trim().parse::<i64>().ok())
                .map_or(standard, |z| u32::try_from(z.max(0)).unwrap_or(standard))
        };
        let technisch = teil[2].to_lowercase();
        let entkoppelt = seg.version >= 7
            && (teil.get(21).is_some_and(|t| !t.trim().is_empty())
                || technisch.contains("decoupled"));
        liste.push(TanVerfahren {
            code: teil[0].to_string(),
            name: teil[5].trim().to_string(),
            entkoppelt,
            medium_noetig: teil[18] == "2",
            version: seg.version,
            erste_abfrage_s: zahl(22, 2).clamp(1, 60),
            abstand_s: zahl(23, 2).clamp(1, 60),
            hoechstens: match zahl(21, 0) {
                0 => 120,
                n => n.min(600),
            },
        });
    }
    liste
}

/// Welche Geschäftsvorfälle laut Bank eine TAN brauchen (HIPINS).
pub fn tan_pflicht(segmente: &[Segment], kennung: &str) -> bool {
    segmente.iter().filter(|s| s.kennung == "HIPINS").any(|s| {
        let g: Vec<&str> = s.gruppe(3).iter().map(Wert::text).collect();
        g.get(5..)
            .unwrap_or(&[])
            .chunks(2)
            .any(|p| p.len() == 2 && p[0] == kennung && p[1] == "J")
    })
}

/// Rückfrage der Bank: TAN eingeben oder in der App freigeben.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TanFrage {
    /// Name des Verfahrens, z. B. „App-Freigabe“.
    pub verfahren: String,
    /// Text der Bank (Aufforderung, ggf. mit Auftragsdaten), ohne Auszeichnungen.
    pub text: String,
    pub entkoppelt: bool,
    /// Wartezeit bis zur nächsten Abfrage (nur bei Freigabe in der App).
    pub abstand_ms: u64,
    /// T4: Grafik der Bank für die TAN-App (photoTAN, QR-Code), geprüft; sonst `None`.
    pub bild: Option<TanBild>,
    /// T4: Ehrlicher Satz, wenn die Bank etwas schickt, das das Programm nicht zeigen kann
    /// (Flickercode für chipTAN, unbekanntes Bildformat).
    pub hinweis: Option<String>,
}

// ── T4: TAN-Grafik ──────────────────────────────────────────────────────────

/// Bild für den TAN-Dialog. `medientyp` ist geprüft (nur PNG, JPEG, GIF), die Daten sind Base64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TanBild {
    pub medientyp: String,
    pub base64: String,
}

/// Was die Bank neben dem Text zur TAN mitschickt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grafik {
    Keine,
    Bild(TanBild),
    /// Flickercode (chipTAN optisch) oder ein Bild, das nicht gezeigt werden darf; fertiger Satz.
    NichtGezeigt(String),
}

/// Größer wird keine TAN-Grafik; alles darüber wird nicht angezeigt.
const BILD_HOECHSTENS: usize = 512 * 1024;

pub const FLICKER_SATZ: &str = "Dieses Verfahren zeigt das Programm noch nicht – bitte ein anderes TAN-Verfahren wählen (im Bankzugang des Kontos).";
const BILD_SATZ: &str = "Die Bank hat eine Grafik geschickt, die das Programm nicht anzeigen kann – bitte ein anderes TAN-Verfahren wählen (im Bankzugang des Kontos).";

/// Medientyp nach dem Anfang der Datei – nur PNG, JPEG und GIF.
fn bildart(daten: &[u8]) -> Option<&'static str> {
    if daten.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if daten.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if daten.starts_with(b"GIF87a") || daten.starts_with(b"GIF89a") {
        Some("image/gif")
    } else {
        None
    }
}

/// Liest die Grafik aus „Challenge HHD_UC“ (HITAN) bzw. erkennt einen Flickercode.
///
/// photoTAN und QR-Code kommen als Binärfeld: 2 Byte Länge des Medientyps, Medientyp,
/// 2 Byte Länge des Bilds, Bild. Gezeigt wird nur, wenn der genannte Medientyp PNG, JPEG oder GIF
/// ist **und** die Datei auch so beginnt. Alles andere im Feld (Ziffernfolge des Flickercodes)
/// und ein Text, der mit „CHLGUC“ beginnt, gilt als Flickercode.
pub fn grafik_lesen(hhd_uc: Option<&[u8]>, challenge: &str) -> Grafik {
    let daten = hhd_uc.unwrap_or(&[]);
    if daten.is_empty() {
        return if challenge.trim_start().starts_with("CHLGUC") {
            Grafik::NichtGezeigt(FLICKER_SATZ.into())
        } else {
            Grafik::Keine
        };
    }
    let laenge = |ab: usize| {
        daten
            .get(ab..ab + 2)
            .map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
    };
    let matrix = (|| {
        let n = laenge(0)?;
        let typ = std::str::from_utf8(daten.get(2..2 + n)?).ok()?;
        let m = laenge(2 + n)?;
        let bild = daten.get(4 + n..4 + n + m)?;
        Some((typ.trim().to_ascii_lowercase(), bild))
    })();
    let Some((typ, bild)) = matrix else {
        // Kein Bildaufbau: Flickercode (Ziffern) – oder etwas Unbekanntes.
        return Grafik::NichtGezeigt(
            if daten.iter().all(|b| b.is_ascii_alphanumeric()) {
                FLICKER_SATZ
            } else {
                BILD_SATZ
            }
            .into(),
        );
    };
    let genannt = match typ.as_str() {
        "image/png" => "image/png",
        "image/jpeg" | "image/jpg" => "image/jpeg",
        "image/gif" => "image/gif",
        _ => return Grafik::NichtGezeigt(BILD_SATZ.into()),
    };
    if bildart(bild) != Some(genannt) || bild.len() > BILD_HOECHSTENS {
        return Grafik::NichtGezeigt(BILD_SATZ.into());
    }
    Grafik::Bild(TanBild {
        medientyp: genannt.into(),
        base64: String::from_utf8(super::nachricht::base64_kodieren(bild)).unwrap_or_default(),
    })
}

/// Text der Bank ohne HTML-artige Auszeichnungen (`<br>`, `<b>` …).
pub fn text_saeubern(roh: &str) -> String {
    let mut aus = String::new();
    let mut in_marke = false;
    let mut marke = String::new();
    for c in roh.chars() {
        match c {
            '<' => {
                in_marke = true;
                marke.clear();
            }
            '>' if in_marke => {
                in_marke = false;
                let m = marke.trim().to_lowercase();
                if m.starts_with("br") || m == "p" || m == "/p" || m == "li" {
                    aus.push('\n');
                }
            }
            c if in_marke => marke.push(c),
            c => aus.push(c),
        }
    }
    aus.lines()
        .map(str::trim)
        .filter(|z| !z.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::super::nachricht::segmente_lesen;
    use super::*;

    #[test]
    fn verfahren_aus_bankparametern_version_7() {
        let v6 = "942:2:MS1.0.0:::SMS-TAN:6:1:TAN:2048:J:2:N:0:0:N:N:00:0:N:1";
        let v7a = "942:2:MS1.0.0:::SMS-TAN:6:1:TAN:2048:J:2:N:0:0:N:N:00:0:N:1:::::";
        let v7b = "946:2:Decoupled:::App-Freigabe:::::J:2:N:0:0:N:N:00:2:N:1:120:3:2:J:J";
        let roh = format!(
            "HITANS:10:6:4+1+1+0+J:N:0:{v6}'HITANS:11:7:4+1+1+0+J:N:0:{v7a}:{v7b}'HIPINS:12:1:4+1+1+0+5:20:6:Benutzerkennung::HKSAL:N:HKKAZ:J'"
        );
        let s = segmente_lesen(roh.as_bytes()).unwrap();
        let v = verfahren_lesen(&s);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].code.as_str(), v[0].name.as_str()), ("942", "SMS-TAN"));
        assert!(!v[0].entkoppelt);
        assert!(!v[0].medium_noetig);
        assert_eq!(v[1].code, "946");
        assert!(v[1].entkoppelt);
        assert!(v[1].medium_noetig);
        assert_eq!(
            (v[1].erste_abfrage_s, v[1].abstand_s, v[1].hoechstens),
            (3, 2, 120)
        );
        assert_eq!(v[1].version, 7);
        assert!(tan_pflicht(&s, "HKKAZ"));
        assert!(!tan_pflicht(&s, "HKSAL"));
        assert!(!tan_pflicht(&s, "HKCAZ"));
    }

    fn matrix(typ: &str, bild: &[u8]) -> Vec<u8> {
        let mut d = (typ.len() as u16).to_be_bytes().to_vec();
        d.extend_from_slice(typ.as_bytes());
        d.extend_from_slice(&(bild.len() as u16).to_be_bytes());
        d.extend_from_slice(bild);
        d
    }

    #[test]
    fn grafik_nur_gepruefte_bilder() {
        let png = b"\x89PNG\r\n\x1a\nbild";
        let Grafik::Bild(b) = grafik_lesen(Some(&matrix("image/png", png)), "Bitte scannen") else {
            panic!("PNG wird gezeigt");
        };
        assert_eq!(b.medientyp, "image/png");
        assert_eq!(
            super::super::nachricht::base64_lesen(b.base64.as_bytes()).unwrap(),
            png
        );
        assert!(matches!(
            grafik_lesen(Some(&matrix("IMAGE/JPG", &[0xff, 0xd8, 0xff, 0xe0])), ""),
            Grafik::Bild(TanBild { medientyp, .. }) if medientyp == "image/jpeg"
        ));
        assert!(matches!(
            grafik_lesen(Some(&matrix("image/gif", b"GIF89a...")), ""),
            Grafik::Bild(_)
        ));
        // Medientyp und Inhalt passen nicht zusammen, fremder Typ, abgeschnitten: kein Bild.
        for kaputt in [
            matrix("image/png", b"GIF89a..."),
            matrix("image/svg+xml", b"<svg onload='x'/>"),
            matrix("text/html", png),
            matrix("image/png", png)[..12].to_vec(),
        ] {
            assert!(
                matches!(grafik_lesen(Some(&kaputt), ""), Grafik::NichtGezeigt(s) if s.contains("nicht anzeigen")),
            );
        }
        // Flickercode: Ziffernfolge im Feld oder „CHLGUC“ im Text.
        for g in [
            grafik_lesen(Some(b"0388A01239230124622DE00123456780000001"), ""),
            grafik_lesen(None, "CHLGUC  00260388A0CHLGTEXT0050Bitte TAN erzeugen"),
        ] {
            assert_eq!(g, Grafik::NichtGezeigt(FLICKER_SATZ.into()));
        }
        assert_eq!(grafik_lesen(None, "Bitte TAN eingeben"), Grafik::Keine);
        assert_eq!(grafik_lesen(Some(&[]), ""), Grafik::Keine);
    }

    #[test]
    fn bankentext_ohne_auszeichnungen() {
        assert_eq!(
            text_saeubern("Bitte <b>Auftrag</b> freigeben.<br>Konto …0001"),
            "Bitte Auftrag freigeben.\nKonto …0001"
        );
    }
}
