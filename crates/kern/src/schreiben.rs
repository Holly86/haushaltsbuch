//! Schreiben entwerfen (gemeinsamer Baustein, Schritt 2 AP0).
//!
//! Widerspruch, Kündigung, Mängelanzeige, Einwand: Das Programm formuliert einen Entwurf,
//! der Mensch prüft und verschickt ihn selbst. **Nichts wird versendet** (AGENTS.md, Regel 3).
//! Die Bereiche (Verträge, Wächter, Besitz, Energie) bauen ihr [`Schreiben`] mit den Fakten aus
//! ihren Daten; die KI darf es später sprachlich glätten, aber keine Fakten ändern.

use crate::datum::{self, Tag};
use serde::Serialize;

/// Ein fertiger Entwurf. Platzhalter in eckigen Klammern füllt der Mensch selbst aus.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Schreiben {
    /// Für die Oberfläche, z. B. „Widerspruch gegen Lastschrift“.
    pub titel: String,
    /// Anschrift des Empfängers, Zeilen mit `\n`. Unbekannt → Platzhalter.
    pub empfaenger: String,
    pub betreff: String,
    /// Der eigentliche Text ohne Anrede und Gruß.
    pub text: String,
    /// Hinweis für den Menschen, z. B. Frist oder was beizulegen ist.
    pub hinweis: String,
    /// Fertiger Brief zum Kopieren oder Speichern.
    pub brief: String,
    /// Vorschlag für den Dateinamen beim Speichern (ohne Pfad).
    pub dateiname: String,
}

pub const PLATZHALTER_NAME: &str = "[Ihr Name]";
pub const PLATZHALTER_ANSCHRIFT: &str = "[Ihre Anschrift]";
pub const PLATZHALTER_EMPFAENGER: &str = "[Anschrift des Empfängers]";

/// Baut den Entwurf. `heute` steht als Datum im Brief.
pub fn entwerfen(
    titel: &str,
    empfaenger: Option<&str>,
    betreff: &str,
    text: &str,
    hinweis: &str,
    heute: Tag,
) -> Schreiben {
    let empfaenger = empfaenger
        .filter(|e| !e.trim().is_empty())
        .unwrap_or(PLATZHALTER_EMPFAENGER)
        .to_string();
    let brief = format!(
        "{PLATZHALTER_NAME}\n{PLATZHALTER_ANSCHRIFT}\n\n{empfaenger}\n\n{datum}\n\n{betreff}\n\n\
         Sehr geehrte Damen und Herren,\n\n{text}\n\nMit freundlichen Grüßen\n\n{PLATZHALTER_NAME}\n",
        datum = datum::anzeigen(heute),
        text = text.trim(),
    );
    let dateiname = format!(
        "{} {}.txt",
        titel
            .chars()
            .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
            .collect::<String>()
            .trim(),
        datum::iso(heute)
    );
    Schreiben {
        titel: titel.into(),
        empfaenger,
        betreff: betreff.into(),
        text: text.trim().into(),
        hinweis: if hinweis.is_empty() {
            "Bitte prüfen, Platzhalter in [eckigen Klammern] ausfüllen und selbst versenden. Das Programm verschickt nichts.".into()
        } else {
            format!("{hinweis} Das Programm verschickt nichts.")
        },
        brief,
        dateiname,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn entwurf_hat_platzhalter_und_datum() {
        let s = entwerfen(
            "Widerspruch Lastschrift",
            None,
            "Widerspruch gegen die Lastschrift vom 03.11.2026",
            "hiermit widerspreche ich …",
            "",
            date!(2026 - 11 - 30),
        );
        assert!(s.brief.contains("30.11.2026"));
        assert!(s.brief.contains(PLATZHALTER_EMPFAENGER));
        assert!(s.brief.contains("Mit freundlichen Grüßen"));
        assert!(s.hinweis.contains("verschickt nichts"));
        assert_eq!(s.dateiname, "Widerspruch Lastschrift 2026-11-30.txt");
    }
}
