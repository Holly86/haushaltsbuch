//! T5 · Notfall- und Ansichtsfassung: ein Schnappschuss des Haushalts als einzelne, verschlüsselte
//! HTML-Datei, die ohne Installation im Browser mit der Passphrase lesbar ist. Siehe docs/PLAN-SCHRITT-4.md.
//!
//! - [`schnappschuss`]: Inhalt aus den fertigen Ansichten des Kerns (nichts wird neu gerechnet).
//! - [`verschluesseln`]: AES-256-GCM mit PBKDF2-SHA256; der Browser entschlüsselt mit WebCrypto.
//! - [`erzeugen`] / [`schreiben`]: „Ansichtsfassung speichern“ unter Einstellungen › Daten und Sicherung.
//! - [`neben_sicherung`]: Haken für `sicherung::erstellen` (Einstellung `notfall.mit_sicherung`).
//! - [`neuigkeiten`]: Programmversion und „Was ist neu“.

pub mod neuigkeiten;
pub mod schnappschuss;
pub mod verschluesseln;

use crate::datei::Haushalt;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::fehler::{Ergebnis, Fehler};
use crate::sperre::{uhrzeit_ortszeit, zeit_lesen, zeit_schreiben};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

pub use schnappschuss::Schnappschuss;
pub use verschluesseln::Umschlag;

/// Einstellung: mit jeder Sicherung eine Ansichtsfassung daneben legen („ja“/„nein“).
pub const EINSTELLUNG_MIT_SICHERUNG: &str = "notfall.mit_sicherung";
/// Name der Ansichtsfassung neben der Sicherung. Sie wird jedes Mal durch die neueste ersetzt.
pub const NEBEN_SICHERUNG: &str = "Haushaltsbuch-Ansicht.html";

const META_LETZTE: &str = "notfall.letzte";
const VORLAGE: &str = include_str!("notfall/vorlage.html");
const PLATZ_STAND: &str = "{{STAND}}";
const PLATZ_UMSCHLAG: &str = "{{UMSCHLAG}}";
const PLATZ_SCHRIFT: &str = "{{SCHRIFT}}";
/// Schrift Inter (SIL Open Font License, siehe `notfall/schrift/LICENSE-Inter-OFL.txt`), eingebettet,
/// damit die Ansichtsfassung überall gleich aussieht und ohne Netz auskommt.
const INTER_400: &[u8] = include_bytes!("notfall/schrift/inter-latin-400-normal.woff2");
const INTER_600: &[u8] = include_bytes!("notfall/schrift/inter-latin-600-normal.woff2");

fn schrift_css() -> String {
    [(400, INTER_400), (600, INTER_600)]
        .iter()
        .map(|(gewicht, daten)| {
            format!(
                "@font-face {{ font-family: Inter; font-style: normal; font-weight: {gewicht}; \
                 src: url(data:font/woff2;base64,{}) format('woff2'); }}",
                verschluesseln::base64(daten)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Letzte {
    zeit: String,
    datei: String,
}

/// Einstellungen › Daten und Sicherung: Abschnitte „Ansichtsfassung“ und „Programmversion und Neuigkeiten“.
#[derive(Clone, Debug, Serialize)]
pub struct NotfallAnsicht {
    pub text: String,
    /// Was in der Datei steht, je Punkt ein kurzer Text.
    pub inhalt: Vec<String>,
    pub schutz: String,
    pub mit_sicherung: bool,
    pub mit_sicherung_titel: String,
    pub mit_sicherung_hinweis: String,
    /// „30.11.2026 um 10:12 · Haushaltsbuch-Ansicht-2026-11-30.html“
    pub letzte: Option<String>,
    pub nur_lesen: bool,
    pub version: neuigkeiten::VersionAnzeige,
}

/// Inhaltsliste der Ansichtsfassung (Klartext für die Oberfläche).
pub const INHALT: &[&str] = &[
    "Start mit Kennzahlen und „Zu erledigen“",
    "Konten mit Stand und Datenstand",
    "Buchungen der letzten 12 Monate",
    "Verträge mit Anbieter, Kontakt und Fristen",
    "Rücklagen",
    "Summen der Steuermappe",
];

pub fn ansicht(h: &Haushalt) -> Ergebnis<NotfallAnsicht> {
    let d = einstellungen::definition(EINSTELLUNG_MIT_SICHERUNG)?;
    Ok(NotfallAnsicht {
        text: "Eine einzelne Datei zum Ansehen im Notfall: Sie öffnet sich ohne Installation und ohne Internet in jedem aktuellen Browser. Sie zeigt den Stand von heute – was danach geschieht, fehlt darin.".into(),
        inhalt: INHALT.iter().map(|s| (*s).to_string()).collect(),
        schutz: "Mit der Passphrase des Haushalts verschlüsselt (AES-256). Ohne Passphrase ist nichts lesbar.".into(),
        mit_sicherung: mit_sicherung(h)?,
        mit_sicherung_titel: d.titel.into(),
        mit_sicherung_hinweis: d.hinweis.into(),
        letzte: letzte_anzeige(h)?,
        nur_lesen: h.ist_nur_lesend(),
        version: neuigkeiten::anzeige(),
    })
}

pub fn mit_sicherung(h: &Haushalt) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, EINSTELLUNG_MIT_SICHERUNG)? == "ja")
}

pub fn mit_sicherung_setzen(h: &Haushalt, an: bool) -> Ergebnis<()> {
    einstellungen::setzen(h, EINSTELLUNG_MIT_SICHERUNG, if an { "ja" } else { "nein" })
}

/// Vorgeschlagener Dateiname, z. B. `Haushaltsbuch-Ansicht-2026-11-30.html`.
pub fn dateiname(heute: Tag) -> String {
    format!("Haushaltsbuch-Ansicht-{}.html", datum::iso(heute))
}

/// Prüft die Passphrase gegen die Haushaltsdatei (sie wird dafür kurz nur lesend geöffnet).
/// Die Passphrase wird nirgends gespeichert.
pub fn passphrase_pruefen(h: &Haushalt, passphrase: &str) -> Ergebnis<()> {
    if passphrase.is_empty() {
        return Err(Fehler::Ungueltig("Bitte die Passphrase eingeben.".into()));
    }
    drop(Haushalt::oeffnen(h.speicherort(), passphrase, true)?);
    Ok(())
}

/// Setzt den Umschlag in die Vorlage ein. `stand` steht unverschlüsselt im Kopf (nur das Datum).
fn einsetzen(stand: &str, u: &Umschlag) -> Ergebnis<String> {
    let json = serde_json::to_string(u)?;
    // Base64 und Zahlen enthalten nie „<“; sicher ist sicher.
    let json = json.replace('<', "\\u003c");
    Ok(VORLAGE
        .replacen(PLATZ_SCHRIFT, &schrift_css(), 1)
        .replacen(PLATZ_STAND, &html_text(stand), 1)
        .replacen(PLATZ_UMSCHLAG, &json, 1))
}

fn html_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Die fertige HTML-Datei zu einem Schnappschuss (Salz und Nonce zufällig).
pub fn html(s: &Schnappschuss, passphrase: &str) -> Ergebnis<String> {
    let klar = serde_json::to_vec(s)?;
    einsetzen(
        &s.stand,
        &verschluesseln::verschluesseln(&klar, passphrase)?,
    )
}

/// Nur für die Vorschaudaten des Beispielhaushalts: feste Zufallswerte, damit die Datei bei
/// jedem Erzeugen gleich aussieht. Echte Dateien entstehen immer über [`html`].
pub(crate) fn html_fest(s: &Schnappschuss, passphrase: &str) -> Ergebnis<String> {
    let klar = serde_json::to_vec(s)?;
    let u = verschluesseln::verschluesseln_mit(
        &klar,
        passphrase,
        *b"beispiel-salz-16",
        *b"beispiel-n12",
        verschluesseln::DURCHLAEUFE,
    )?;
    einsetzen(&s.stand, &u)
}

/// Liest den Umschlag aus einer erzeugten HTML-Datei (für Prüfung und Tests).
pub fn umschlag_lesen(html: &str) -> Ergebnis<Umschlag> {
    let anfang = r#"<script type="application/json" id="umschlag">"#;
    let start = html
        .find(anfang)
        .map(|i| i + anfang.len())
        .ok_or_else(|| Fehler::Ungueltig("Das ist keine Ansichtsfassung.".into()))?;
    let ende = html[start..]
        .find("</script>")
        .ok_or_else(|| Fehler::Ungueltig("Die Ansichtsfassung ist beschädigt.".into()))?;
    Ok(serde_json::from_str(&html[start..start + ende])?)
}

/// Entschlüsselt eine Ansichtsfassung wieder (so wie der Browser es tut).
pub fn oeffnen(html: &str, passphrase: &str) -> Ergebnis<Schnappschuss> {
    let klar = verschluesseln::entschluesseln(&umschlag_lesen(html)?, passphrase)?;
    Ok(serde_json::from_slice(&klar)?)
}

/// „Ansichtsfassung speichern“: prüft die Passphrase und erzeugt Dateiname und Inhalt.
/// Geschrieben wird erst mit [`schreiben`], nachdem der Mensch den Ort gewählt hat.
pub fn erzeugen(h: &Haushalt, passphrase: &str, heute: Tag) -> Ergebnis<(String, String)> {
    passphrase_pruefen(h, passphrase)?;
    let s = schnappschuss::erstellen(h, heute)?;
    Ok((dateiname(heute), html(&s, passphrase)?))
}

/// Schreibt die Datei (erst unter einem Zwischennamen, dann umbenannt) und merkt sich den Zeitpunkt.
pub fn schreiben(h: &Haushalt, pfad: &Path, inhalt: &str) -> Ergebnis<()> {
    let tmp = pfad.with_extension("html.teil");
    std::fs::write(&tmp, inhalt)?;
    std::fs::rename(&tmp, pfad)?;
    if !h.ist_nur_lesend() {
        let eintrag = Letzte {
            zeit: zeit_schreiben(OffsetDateTime::now_utc()),
            datei: pfad.display().to_string(),
        };
        h.meta_setzen(META_LETZTE, &serde_json::to_string(&eintrag)?)?;
    }
    Ok(())
}

/// Haken für `sicherung::erstellen`: Ist `notfall.mit_sicherung` eingeschaltet, liegt danach
/// `Haushaltsbuch-Ansicht.html` (die neueste) im Sicherungsordner. Sonst passiert nichts.
pub fn neben_sicherung(h: &Haushalt, passphrase: &str, ordner: &Path) -> Ergebnis<Option<PathBuf>> {
    if !mit_sicherung(h)? {
        return Ok(None);
    }
    let heute = crate::plan::heute(h);
    let s = schnappschuss::erstellen(h, heute)?;
    let ziel = ordner.join(NEBEN_SICHERUNG);
    schreiben(h, &ziel, &html(&s, passphrase)?)?;
    Ok(Some(ziel))
}

fn letzte_anzeige(h: &Haushalt) -> Ergebnis<Option<String>> {
    let Some(text) = h.meta(META_LETZTE)? else {
        return Ok(None);
    };
    let Ok(l) = serde_json::from_str::<Letzte>(&text) else {
        return Ok(None);
    };
    let name = Path::new(&l.datei)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or(l.datei.clone());
    Ok(zeit_lesen(&l.zeit).map(|t| {
        format!(
            "{} um {} · {name}",
            datum::anzeigen(t.date()),
            uhrzeit_ortszeit(t)
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dateiname_mit_datum() {
        assert_eq!(
            dateiname(time::macros::date!(2026 - 11 - 30)),
            "Haushaltsbuch-Ansicht-2026-11-30.html"
        );
    }

    #[test]
    fn vorlage_hat_genau_einen_platz_je_wert_und_keine_fremden_quellen() {
        assert_eq!(VORLAGE.matches(PLATZ_STAND).count(), 1);
        assert_eq!(VORLAGE.matches(PLATZ_UMSCHLAG).count(), 1);
        let klein = VORLAGE.to_lowercase();
        for verboten in [
            "<a ", "href=", "src=", "http://", "https://", "@import", "url(",
        ] {
            assert!(!klein.contains(verboten), "Vorlage enthält {verboten}");
        }
    }
}
