//! Schritt 7 · B: Kartennummern von Kreditkarten – nur maskiert speichern, in Texten finden,
//! über die Endziffern einem Konto zuordnen.
//!
//! Gespeichert werden höchstens die ersten sechs und die letzten vier Ziffern, so wie sie auch auf
//! Abrechnungen stehen („5100 00•• •••• 4711“). Wer die ganze Nummer eingibt, bekommt sie gekürzt
//! gespeichert und einen Hinweis. Die ganze Nummer verlässt diese Funktion nie.

use crate::{Ergebnis, Fehler};

/// Zeichen für eine verdeckte Stelle in der Anzeige.
pub const VERDECKT: char = '•';

/// Eine geprüfte, maskierte Kartennummer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kartennummer {
    /// Gruppiert und maskiert, z. B. „5100 00•• •••• 4711“ oder „•••• 4711“.
    pub anzeige: String,
    /// Bekannte Anfangsziffern (0 bis 6).
    pub erste: String,
    /// Die letzten vier Ziffern.
    pub letzte: String,
    /// true, wenn mehr eingegeben als gespeichert wurde (die ganze Nummer).
    pub gekuerzt: bool,
}

/// Ziffern und verdeckte Stellen einer Kartennummer, ohne Trenner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KartenMuster {
    pub erste: String,
    pub letzte: String,
}

fn ist_maske(c: char) -> bool {
    matches!(c, 'X' | 'x' | '*' | '•' | '#' | '∙' | '·')
}

fn ist_trenner(c: char) -> bool {
    c.is_whitespace() || c == '-' || c == '.' || c == '\u{a0}'
}

/// Luhn-Prüfung (Prüfziffer jeder Kartennummer).
fn luhn_stimmt(ziffern: &str) -> bool {
    let mut summe = 0;
    for (i, c) in ziffern.chars().rev().enumerate() {
        let Some(mut d) = c.to_digit(10) else {
            return false;
        };
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        summe += d;
    }
    summe.is_multiple_of(10)
}

/// Baut die Anzeige: bekannte Anfangsziffern, verdeckte Mitte, letzte vier – in Vierergruppen.
fn anzeige(erste: &str, laenge: usize, letzte: &str) -> String {
    let mitte = laenge.saturating_sub(erste.len() + letzte.len());
    let zeichen: Vec<char> = erste
        .chars()
        .chain(std::iter::repeat_n(VERDECKT, mitte))
        .chain(letzte.chars())
        .collect();
    zeichen
        .chunks(4)
        .map(|t| t.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Prüft eine eingegebene Kartennummer. Leer = keine (`None`).
///
/// Erlaubt: die ganze Nummer (12–19 Ziffern, Prüfziffer stimmt), die maskierte Form wie auf der
/// Abrechnung („510000XXXXXX4711“, „5100 00** **** 4711“) oder nur die Endziffern („•••• 4711“,
/// „4711“). Gespeichert wird immer nur die maskierte Form.
pub fn kartennummer_pruefen(eingabe: &str) -> Ergebnis<Option<Kartennummer>> {
    let zeichen: Vec<char> = eingabe.chars().filter(|c| !ist_trenner(*c)).collect();
    if zeichen.is_empty() {
        return Ok(None);
    }
    let falsch = |t: &str| Err(Fehler::Ungueltig(format!("Die Kartennummer {t}")));
    if !zeichen.iter().all(|c| c.is_ascii_digit() || ist_maske(*c)) {
        return falsch(
            "besteht nur aus Ziffern; verdeckte Stellen als X, * oder •, z. B. 5100 00XX XXXX 4711.",
        );
    }
    if zeichen.len() < 4
        || !zeichen[zeichen.len() - 4..]
            .iter()
            .all(|c| c.is_ascii_digit())
    {
        return falsch("endet mit vier Ziffern, z. B. 5100 00XX XXXX 4711.");
    }
    let letzte: String = zeichen[zeichen.len() - 4..].iter().collect();
    let maskiert = zeichen.iter().any(|c| ist_maske(*c));
    let nur_endziffern =
        zeichen.len() <= 8 && zeichen[..zeichen.len() - 4].iter().all(|c| ist_maske(*c));
    if nur_endziffern {
        return Ok(Some(Kartennummer {
            anzeige: anzeige("", 8, &letzte),
            erste: String::new(),
            letzte,
            gekuerzt: false,
        }));
    }
    if !(12..=19).contains(&zeichen.len()) {
        return falsch(
            "hat 12 bis 19 Stellen. Es reichen auch die letzten vier Ziffern, z. B. •••• 4711.",
        );
    }
    if !maskiert {
        let ganz: String = zeichen.iter().collect();
        if !luhn_stimmt(&ganz) {
            return falsch(
                "hat einen Tippfehler: Die Prüfziffer stimmt nicht. Es reicht auch die Form von der Abrechnung, z. B. 5100 00XX XXXX 4711.",
            );
        }
    }
    let erste: String = zeichen
        .iter()
        .take(6)
        .take_while(|c| c.is_ascii_digit())
        .collect();
    // Gekürzt, sobald mehr Ziffern da waren, als gespeichert werden.
    let ziffern_eingabe = zeichen.iter().filter(|c| c.is_ascii_digit()).count();
    Ok(Some(Kartennummer {
        anzeige: anzeige(&erste, zeichen.len(), &letzte),
        gekuerzt: ziffern_eingabe > erste.len() + 4,
        erste,
        letzte,
    }))
}

/// Liest eine gespeicherte (maskierte) Kartennummer.
pub fn muster_aus_gespeichert(gespeichert: &str) -> Option<KartenMuster> {
    kartennummer_pruefen(gespeichert)
        .ok()
        .flatten()
        .map(|k| KartenMuster {
            erste: k.erste,
            letzte: k.letzte,
        })
}

/// Sucht eine Kartennummer irgendwo in einem Text, z. B. „Visa Kreditkarte 4930 **** 1234“,
/// „Karte 510000XXXXXX4711“ oder „Mastercard •••• 4711“.
///
/// Erkannt wird eine Folge aus Ziffern und verdeckten Stellen, die mit vier Ziffern endet und
/// mindestens eine verdeckte Stelle hat (oder als ganze Nummer die Prüfziffer erfüllt). IBANs,
/// Beträge und Daten passen nicht: Sie enthalten Buchstaben, Komma oder sind zu kurz.
pub fn karte_im_text(text: &str) -> Option<KartenMuster> {
    let woerter: Vec<&str> = text
        .split(char::is_whitespace)
        .filter(|w| !w.is_empty())
        .collect();
    let passt = |w: &str| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_digit() || ist_maske(c) || c == '-')
    };
    // Eine ganze, unmaskierte Nummer zählt nur, wenn der Text von einer Karte spricht.
    let klein = text.to_lowercase();
    let von_karte = ["karte", "visa", "master", "amex", "american express"]
        .iter()
        .any(|w| klein.contains(w));
    let iban_anfang = |w: &str| {
        let z: Vec<char> = w.chars().collect();
        z.len() >= 4
            && z[0].is_ascii_alphabetic()
            && z[1].is_ascii_alphabetic()
            && z[2].is_ascii_digit()
            && z[3].is_ascii_digit()
    };
    let mut i = 0;
    while i < woerter.len() {
        if !passt(woerter[i]) {
            i += 1;
            continue;
        }
        let mut j = i;
        let mut folge = String::new();
        while j < woerter.len() && passt(woerter[j]) {
            folge.extend(woerter[j].chars().filter(|c| *c != '-'));
            j += 1;
        }
        let nach_iban = i > 0 && iban_anfang(woerter[i - 1]);
        if !nach_iban && let Some(m) = folge_lesen(&folge, von_karte) {
            return Some(m);
        }
        i = j;
    }
    None
}

fn folge_lesen(folge: &str, ganz_erlaubt: bool) -> Option<KartenMuster> {
    let zeichen: Vec<char> = folge.chars().collect();
    if zeichen.len() < 8 || zeichen.len() > 19 {
        return None;
    }
    let ende = &zeichen[zeichen.len() - 4..];
    if !ende.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let maskiert = zeichen.iter().any(|c| ist_maske(*c));
    if !maskiert && !(ganz_erlaubt && zeichen.len() >= 15 && luhn_stimmt(folge)) {
        return None;
    }
    Some(KartenMuster {
        erste: zeichen
            .iter()
            .take(6)
            .take_while(|c| c.is_ascii_digit())
            .collect(),
        letzte: ende.iter().collect(),
    })
}

/// Passen zwei Kartennummern zusammen? Endziffern gleich und die bekannten Anfangsziffern
/// widersprechen sich nicht.
pub fn passt(a: &KartenMuster, b: &KartenMuster) -> bool {
    a.letzte == b.letzte && (a.erste.starts_with(&b.erste) || b.erste.starts_with(&a.erste))
}

/// Sieht eine Eingabe im Feld „IBAN“ eher nach einer Kartennummer aus (nur Ziffern und
/// verdeckte Stellen, keine Länderkennung)?
pub fn sieht_aus_wie_karte(eingabe: &str) -> bool {
    let zeichen: Vec<char> = eingabe.chars().filter(|c| !ist_trenner(*c)).collect();
    zeichen.len() >= 4
        && !zeichen[0].is_ascii_alphabetic()
        && zeichen.iter().all(|c| c.is_ascii_digit() || ist_maske(*c))
        && (zeichen.iter().any(|c| ist_maske(*c)) || (12..=19).contains(&zeichen.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Baut zur Laufzeit eine erfundene Nummer mit stimmender Prüfziffer.
    fn mit_pruefziffer(anfang: &str) -> String {
        (0..10)
            .map(|d| format!("{anfang}{d}"))
            .find(|n| luhn_stimmt(n))
            .unwrap()
    }

    #[test]
    fn maskierte_form_von_der_abrechnung() {
        // Genau die Form aus der Rückmeldung: 6 Ziffern, „XXXXXX“, 4 Ziffern.
        let k = kartennummer_pruefen("510000XXXXXX4711").unwrap().unwrap();
        assert_eq!(k.anzeige, "5100 00•• •••• 4711");
        assert_eq!((k.erste.as_str(), k.letzte.as_str()), ("510000", "4711"));
        assert!(!k.gekuerzt);
        let k = kartennummer_pruefen("5100 00** **** 4711")
            .unwrap()
            .unwrap();
        assert_eq!(k.anzeige, "5100 00•• •••• 4711");
        // Gespeicherte Anzeige liest sich wieder gleich.
        assert_eq!(kartennummer_pruefen(&k.anzeige).unwrap().unwrap(), k);
    }

    #[test]
    fn ganze_nummer_wird_gekuerzt() {
        let ganz = mit_pruefziffer("510000123456471");
        let k = kartennummer_pruefen(&ganz).unwrap().unwrap();
        assert!(k.gekuerzt);
        assert_eq!(k.erste, "510000");
        assert_eq!(k.letzte, &ganz[12..]);
        assert!(!k.anzeige.contains("123456"), "Mitte nie gespeichert");
        // Tippfehler in der ganzen Nummer fällt auf.
        let mut kaputt: Vec<char> = ganz.chars().collect();
        kaputt.swap(7, 8);
        let kaputt: String = kaputt.into_iter().collect();
        if kaputt != ganz {
            assert!(kartennummer_pruefen(&kaputt).is_err());
        }
    }

    #[test]
    fn nur_endziffern_und_fehler() {
        assert_eq!(kartennummer_pruefen("  ").unwrap(), None);
        let k = kartennummer_pruefen("**** 4711").unwrap().unwrap();
        assert_eq!(k.anzeige, "•••• 4711");
        assert_eq!(
            kartennummer_pruefen("4711").unwrap().unwrap().letzte,
            "4711"
        );
        assert!(kartennummer_pruefen("5100 00XX XXXX 47XX").is_err());
        assert!(kartennummer_pruefen("DE00 1234 5678").is_err());
        assert!(kartennummer_pruefen("12345").is_err());
    }

    #[test]
    fn karte_in_texten_finden() {
        let m = karte_im_text("DKB Visa Kreditkarte 4930 **** 1234").unwrap();
        assert_eq!((m.erste.as_str(), m.letzte.as_str()), ("4930", "1234"));
        let m = karte_im_text("Karte: 510000XXXXXX4711 (Mastercard)").unwrap();
        assert_eq!(m.erste, "510000");
        assert_eq!(
            karte_im_text("Mastercard •••• 4711").unwrap().letzte,
            "4711"
        );
        // Keine Karte: IBAN, Betrag, Datum, Kontonummer.
        assert_eq!(karte_im_text("IBAN DE00 1203 0000 0000 2222 02"), None);
        assert_eq!(karte_im_text("Saldo 1.234,56 am 30.11.2026"), None);
        assert_eq!(karte_im_text("Kontonummer 1234567890"), None);
    }

    #[test]
    fn endziffern_vergleichen() {
        let konto = muster_aus_gespeichert("5100 00•• •••• 4711").unwrap();
        let kurz = karte_im_text("Karte •••• 4711").unwrap();
        let anders = karte_im_text("4930 **** 4711").unwrap();
        let fremd = karte_im_text("5100 00XX XXXX 0815").unwrap();
        assert!(passt(&konto, &kurz));
        assert!(!passt(&konto, &anders), "andere Anfangsziffern");
        assert!(!passt(&konto, &fremd));
    }

    #[test]
    fn iban_feld_mit_kartennummer_erkennen() {
        assert!(sieht_aus_wie_karte("510000XXXXXX4711"));
        assert!(sieht_aus_wie_karte("**** 4711"));
        assert!(!sieht_aus_wie_karte("DE00 1234 5678 9012 3456 78"));
        assert!(!sieht_aus_wie_karte("4711"));
    }
}
