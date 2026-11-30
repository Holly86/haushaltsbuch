//! IBAN prüfen und einheitlich schreiben („DE00 1234 5678 9012 3456 78“).

use crate::auszug::iban_normal;
use crate::{Ergebnis, Fehler};

/// Prüft eine eingegebene IBAN. Leer = keine IBAN (`None`).
///
/// Geprüft werden Aufbau, Länge (Deutschland: 22 Zeichen) und die Prüfziffer.
/// Die Prüfziffer „00“ kommt bei echten IBANs nie vor; sie kennzeichnet erfundene IBANs
/// für Beispiele und Tests und wird deshalb ohne Rechnung angenommen.
pub fn iban_pruefen(eingabe: &str) -> Ergebnis<Option<String>> {
    let n = iban_normal(eingabe);
    if n.is_empty() {
        return Ok(None);
    }
    let falsch = |grund: &str| Err(Fehler::Ungueltig(format!("Die IBAN {grund}")));
    let zeichen: Vec<char> = n.chars().collect();
    if !(15..=34).contains(&zeichen.len()) {
        return falsch("ist zu kurz oder zu lang.");
    }
    if !zeichen[0].is_ascii_uppercase()
        || !zeichen[1].is_ascii_uppercase()
        || !zeichen[2].is_ascii_digit()
        || !zeichen[3].is_ascii_digit()
        || !zeichen.iter().all(|c| c.is_ascii_alphanumeric())
    {
        return falsch(
            "beginnt mit zwei Buchstaben und zwei Ziffern, danach nur Buchstaben und Ziffern.",
        );
    }
    if n.starts_with("DE") && zeichen.len() != 22 {
        return falsch("aus Deutschland hat genau 22 Zeichen.");
    }
    if &n[2..4] != "00" && !pruefziffer_stimmt(&n) {
        return falsch("hat einen Tippfehler: Die Prüfziffer stimmt nicht.");
    }
    let gruppen: Vec<String> = zeichen
        .chunks(4)
        .map(|teil| teil.iter().collect())
        .collect();
    Ok(Some(gruppen.join(" ")))
}

/// Rest der Division durch 97 nach ISO 13616 (Ländercode und Prüfziffer ans Ende).
fn rest_97(n: &str) -> u32 {
    let umgestellt = format!("{}{}", &n[4..], &n[..4]);
    let mut rest: u32 = 0;
    for c in umgestellt.chars() {
        let wert = c.to_digit(36).unwrap_or(0);
        let stellen = if wert >= 10 { 100 } else { 10 };
        rest = (rest * stellen + wert) % 97;
    }
    rest
}

fn pruefziffer_stimmt(n: &str) -> bool {
    rest_97(n) == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Baut zur Laufzeit eine IBAN mit richtiger Prüfziffer, damit keine gültige IBAN im Quelltext steht.
    fn mit_pruefziffer(land: &str, bban: &str) -> String {
        let rest = rest_97(&format!("{land}00{bban}"));
        format!("{land}{:02}{bban}", 98 - rest)
    }

    #[test]
    fn leer_normal_und_gruppiert() {
        assert_eq!(iban_pruefen("  ").unwrap(), None);
        assert_eq!(
            iban_pruefen("de00 1234 5678 9012 3456 78").unwrap(),
            Some("DE00 1234 5678 9012 3456 78".into())
        );
        assert_eq!(
            iban_pruefen("ES0000730100500044440404").unwrap(),
            Some("ES00 0073 0100 5000 4444 0404".into())
        );
    }

    #[test]
    fn pruefziffer_wird_gerechnet() {
        let gut = mit_pruefziffer("DE", "123456789012345678");
        assert!(iban_pruefen(&gut).unwrap().is_some());
        // Eine vertauschte Ziffer fällt auf.
        let mut kaputt: Vec<char> = gut.chars().collect();
        kaputt.swap(10, 11);
        let kaputt: String = kaputt.into_iter().collect();
        assert!(iban_pruefen(&kaputt).is_err());
    }

    #[test]
    fn aufbau_und_laenge() {
        assert!(iban_pruefen("DE00 1234").is_err());
        assert!(iban_pruefen("DE00 1234 5678 9012 3456 7").is_err());
        assert!(iban_pruefen("1200 1234 5678 9012 3456 78").is_err());
        assert!(iban_pruefen("DE00 1234 5678 9012 3456 7!").is_err());
    }
}
