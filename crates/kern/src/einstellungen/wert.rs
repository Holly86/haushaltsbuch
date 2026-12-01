//! Ein Einstellungswert nach seiner Art: Klartext für die Anzeige, Eingabe in deutscher
//! Schreibweise lesen und gespeicherte Werte prüfen. Die Oberfläche formatiert nichts selbst.
//!
//! Gespeichert wird immer Text: Beträge in ganzen Cent („100000“), Zahlen und Prozent als Ziffern,
//! „ja“/„nein“, bei einer Wahl die Kennung (z. B. „NI“).

use super::{Art, Definition};
use crate::fehler::{Ergebnis, Fehler};
use crate::geld::Cent;

/// Größte Zahl, die eine Einstellung haben darf (schützt vor Tippfehlern wie „150000000“).
const GROESSTE_ZAHL: i64 = 1_000_000;
/// Größter Betrag: 10 Millionen Euro.
const GROESSTER_BETRAG_CENT: i64 = 1_000_000_000;
/// Längster einzeiliger Text.
const LAENGSTER_TEXT: usize = 500;
/// Längster mehrzeiliger Text.
const LAENGSTER_MEHRZEILIGER_TEXT: usize = 4000;

/// Klartext des gespeicherten Werts: „1.000,00 €“, „15 Tage“, „90 %“, „ja“, Text der Wahl.
/// Geheimnisse nur als „eingetragen“ oder „nicht eingetragen“, nie der Wert.
pub fn anzeigen(d: &Definition, wert: &str) -> String {
    if d.geheim {
        return if wert.trim().is_empty() {
            "nicht eingetragen".into()
        } else {
            "eingetragen".into()
        };
    }
    let w = wert.trim();
    match d.art {
        Art::Text => {
            if w.is_empty() {
                "nicht festgelegt".into()
            } else {
                w.into()
            }
        }
        Art::Mehrzeilig => {
            let zeilen: Vec<&str> = wert
                .lines()
                .map(str::trim)
                .filter(|z| !z.is_empty())
                .collect();
            if zeilen.is_empty() {
                "nicht festgelegt".into()
            } else {
                zeilen.join(" · ")
            }
        }
        Art::Zahl(einheit) => match w.parse::<i64>() {
            Ok(n) => zahl_mit_einheit(n, einheit),
            Err(_) => unlesbar(w),
        },
        Art::Betrag => match w.parse::<i64>() {
            Ok(cent) => Cent::new(cent).anzeigen(),
            Err(_) => unlesbar(w),
        },
        Art::Prozent => match w.parse::<i64>() {
            Ok(n) => format!("{} %", ganze_zahl_text(n)),
            Err(_) => unlesbar(w),
        },
        Art::JaNein => match w {
            "ja" => "ja".into(),
            "nein" => "nein".into(),
            _ => unlesbar(w),
        },
        Art::Wahl(liste) => liste
            .iter()
            .find(|(kennung, _)| kennung.eq_ignore_ascii_case(w))
            .map(|(_, text)| (*text).to_string())
            .unwrap_or_else(|| unlesbar(w)),
        // Mit Namen nur mit dem Haushalt (`kategorien_wahl::anzeigen`); hier die Kennungen.
        Art::Kategorien => {
            let liste = super::kategorien_wahl::zerlegen(w);
            if liste.is_empty() {
                "keine – nur feste Ausgaben".into()
            } else {
                liste.join(", ")
            }
        }
    }
}

/// So steht der gespeicherte Wert im Eingabefeld: Betrag als „1.000,00“, sonst wie gespeichert.
/// Geheimnisse: immer leer.
pub fn eingabe_wert(d: &Definition, wert: &str) -> String {
    if d.geheim {
        return String::new();
    }
    match d.art {
        Art::Betrag => match wert.trim().parse::<i64>() {
            Ok(cent) => Cent::new(cent).zahl(),
            Err(_) => wert.trim().to_string(),
        },
        Art::Wahl(liste) => liste
            .iter()
            .find(|(kennung, _)| kennung.eq_ignore_ascii_case(wert.trim()))
            .map(|(kennung, _)| (*kennung).to_string())
            .unwrap_or_else(|| wert.trim().to_string()),
        Art::Zahl(_) | Art::Prozent | Art::JaNein | Art::Text => wert.trim().to_string(),
        Art::Kategorien => super::kategorien_wahl::zerlegen(wert).join(","),
        Art::Mehrzeilig => wert.to_string(),
    }
}

/// Liest eine Eingabe in deutscher Schreibweise und gibt die gespeicherte Form zurück.
/// Beispiele: Betrag „1.000,50 €“ → „100050“, Zahl „15 Tage“ → „15“, Prozent „90 %“ → „90“,
/// Wahl „Bayern“ oder „BY“ → „BY“. Fehler sind ganze Sätze mit dem Titel der Einstellung.
pub fn eingabe_lesen(d: &Definition, eingabe: &str) -> Ergebnis<String> {
    let falsch = |satz: String| Fehler::Ungueltig(format!("{}: {satz}", d.titel));
    let t = eingabe.trim();
    match d.art {
        Art::Text => {
            if t.chars().any(char::is_control) {
                return Err(falsch("Bitte nur eine Zeile eingeben.".into()));
            }
            if t.chars().count() > LAENGSTER_TEXT {
                return Err(falsch(format!(
                    "Bitte höchstens {LAENGSTER_TEXT} Zeichen eingeben."
                )));
            }
            Ok(t.to_string())
        }
        Art::Mehrzeilig => {
            let text = eingabe
                .lines()
                .map(str::trim)
                .filter(|z| !z.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            if text.chars().any(|c| c.is_control() && c != '\n') {
                return Err(falsch("Bitte keine Steuerzeichen eingeben.".into()));
            }
            if text.chars().count() > LAENGSTER_MEHRZEILIGER_TEXT {
                return Err(falsch(format!(
                    "Bitte höchstens {LAENGSTER_MEHRZEILIGER_TEXT} Zeichen eingeben."
                )));
            }
            Ok(text)
        }
        Art::Zahl(einheit) => {
            let ohne = ohne_einheit(t, &[einheit, einzahl(einheit)]);
            let n = ganze_zahl_lesen(&ohne).map_err(|grund| {
                falsch(match grund {
                    ZahlFehler::Negativ => "Bitte keine negative Zahl eingeben.".into(),
                    ZahlFehler::Unlesbar => {
                        format!(
                            "„{t}“ ist keine ganze Zahl. Bitte z. B. {} eingeben.",
                            d.standard
                        )
                    }
                })
            })?;
            if n > GROESSTE_ZAHL {
                return Err(falsch(format!(
                    "Bitte höchstens {} eingeben.",
                    ganze_zahl_text(GROESSTE_ZAHL)
                )));
            }
            Ok(n.to_string())
        }
        Art::Betrag => {
            let betrag: Cent = t.parse().map_err(|_| {
                falsch(format!(
                    "„{t}“ ist kein Betrag. Bitte z. B. {} eingeben.",
                    Cent::new(d.standard.parse().unwrap_or(0)).zahl()
                ))
            })?;
            if betrag.ist_negativ() {
                return Err(falsch("Der Betrag darf nicht negativ sein.".into()));
            }
            if betrag.als_cent() > GROESSTER_BETRAG_CENT {
                return Err(falsch(format!(
                    "Bitte höchstens {} eingeben.",
                    Cent::new(GROESSTER_BETRAG_CENT).anzeigen()
                )));
            }
            Ok(betrag.als_cent().to_string())
        }
        Art::Prozent => {
            let ohne = ohne_einheit(t, &["%", "Prozent"]);
            match ganze_zahl_lesen(&ohne) {
                Ok(n) if n <= 100 => Ok(n.to_string()),
                _ => Err(falsch(
                    "Bitte eine ganze Zahl von 0 bis 100 eingeben.".into(),
                )),
            }
        }
        Art::JaNein => match t.to_lowercase().as_str() {
            "ja" => Ok("ja".into()),
            "nein" => Ok("nein".into()),
            _ => Err(falsch("Bitte „ja“ oder „nein“ wählen.".into())),
        },
        Art::Wahl(liste) => liste
            .iter()
            .find(|(kennung, text)| {
                kennung.eq_ignore_ascii_case(t) || text.to_lowercase() == t.to_lowercase()
            })
            .map(|(kennung, _)| (*kennung).to_string())
            .ok_or_else(|| {
                falsch(format!(
                    "Bitte eine der Möglichkeiten wählen: {}.",
                    liste
                        .iter()
                        .map(|(_, text)| *text)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }),
        // Ob es die Kategorien gibt, prüft `kategorien_wahl::eingabe_lesen` mit dem Haushalt.
        Art::Kategorien => {
            super::kategorien_wahl::form_pruefen(t).map_err(|s| falsch(format!("{s}.")))
        }
    }
}

/// Prüft einen Wert in gespeicherter Form (für [`super::setzen`]) und gibt ihn geordnet zurück.
/// Texte bleiben unverändert (z. B. Schlüsseldateien über mehrere Zeilen).
pub fn gespeichert_pruefen(d: &Definition, wert: &str) -> Ergebnis<String> {
    let w = wert.trim();
    let falsch = |erwartet: String| {
        Fehler::Ungueltig(format!(
            "{}: „{w}“ ist hier nicht möglich – erwartet wird {erwartet}.",
            d.titel
        ))
    };
    let ganze = |von: i64, bis: i64| -> Option<i64> {
        w.parse::<i64>().ok().filter(|n| (von..=bis).contains(n))
    };
    match d.art {
        Art::Text | Art::Mehrzeilig => Ok(wert.to_string()),
        Art::Kategorien => super::kategorien_wahl::form_pruefen(w)
            .map_err(|_| falsch("eine Liste von Kennungen mit Komma".into())),
        Art::Zahl(_) => ganze(0, GROESSTE_ZAHL)
            .map(|n| n.to_string())
            .ok_or_else(|| falsch("eine ganze Zahl ab 0".into())),
        Art::Betrag => ganze(0, GROESSTER_BETRAG_CENT)
            .map(|n| n.to_string())
            .ok_or_else(|| falsch("ein Betrag in ganzen Cent ab 0".into())),
        Art::Prozent => ganze(0, 100)
            .map(|n| n.to_string())
            .ok_or_else(|| falsch("eine ganze Zahl von 0 bis 100".into())),
        Art::JaNein => match w {
            "ja" | "nein" => Ok(w.to_string()),
            _ => Err(falsch("„ja“ oder „nein“".into())),
        },
        Art::Wahl(liste) => liste
            .iter()
            .find(|(kennung, _)| kennung.eq_ignore_ascii_case(w))
            .map(|(kennung, _)| (*kennung).to_string())
            .ok_or_else(|| {
                falsch(format!(
                    "eine dieser Kennungen: {}",
                    liste
                        .iter()
                        .map(|(kennung, _)| *kennung)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }),
    }
}

/// Die Erklärung einer Einstellung für die Anzeige. Ältere Erklärungen nennen bei Beträgen noch
/// „in Cent“; das stimmt für die Eingabe in Euro nicht und entfällt hier.
pub fn hinweis(d: &Definition) -> String {
    let mut text = d.hinweis.to_string();
    if d.art == Art::Betrag {
        for weg in ["In Cent. ", " (in Cent)"] {
            text = text.replace(weg, "");
        }
    }
    text.trim().to_string()
}

fn unlesbar(w: &str) -> String {
    format!("„{w}“ (nicht lesbar)")
}

/// „15 Tage“, „1 Tag“, „150 %“.
pub fn zahl_mit_einheit(n: i64, einheit: &str) -> String {
    let einheit = if n == 1 { einzahl(einheit) } else { einheit };
    if einheit.is_empty() {
        ganze_zahl_text(n)
    } else {
        format!("{} {einheit}", ganze_zahl_text(n))
    }
}

/// Einzahl der üblichen Einheiten („Tage“ → „Tag“). Unbekannte bleiben, wie sie sind.
fn einzahl(einheit: &str) -> &str {
    match einheit {
        "Tage" => "Tag",
        "Minuten" => "Minute",
        "Sekunden" => "Sekunde",
        "Monate" => "Monat",
        "Korrekturen" => "Korrektur",
        andere => andere,
    }
}

/// Ganze Zahl mit Tausenderpunkt und echtem Minus: „1.000“, „−5“.
fn ganze_zahl_text(n: i64) -> String {
    let ziffern = n.unsigned_abs().to_string();
    let mut text = String::new();
    for (i, z) in ziffern.chars().enumerate() {
        if i > 0 && (ziffern.len() - i).is_multiple_of(3) {
            text.push('.');
        }
        text.push(z);
    }
    if n < 0 { format!("−{text}") } else { text }
}

fn ohne_einheit(text: &str, einheiten: &[&str]) -> String {
    let mut t = text.trim().to_string();
    for e in einheiten {
        if !e.is_empty()
            && let Some(rest) = t.strip_suffix(e)
        {
            t = rest.trim().to_string();
        }
    }
    t
}

enum ZahlFehler {
    Negativ,
    Unlesbar,
}

/// Liest „15“ oder „1.000“ (Tausenderpunkt). Keine Kommazahlen.
fn ganze_zahl_lesen(text: &str) -> Result<i64, ZahlFehler> {
    let t = text.trim();
    if t.starts_with(['-', '−']) {
        return Err(ZahlFehler::Negativ);
    }
    let t = t.strip_prefix('+').unwrap_or(t);
    let mit_punkten = t.contains('.');
    let ziffern: String = t.chars().filter(|c| *c != '.').collect();
    if ziffern.is_empty() || !ziffern.chars().all(|c| c.is_ascii_digit()) || ziffern.len() > 15 {
        return Err(ZahlFehler::Unlesbar);
    }
    // Tausenderpunkte nur an der richtigen Stelle („1.000“, nicht „1.5“).
    if mit_punkten {
        let gruppen: Vec<&str> = t.split('.').collect();
        let gut = !gruppen[0].is_empty()
            && gruppen[0].len() <= 3
            && gruppen[1..].iter().all(|g| g.len() == 3);
        if !gut {
            return Err(ZahlFehler::Unlesbar);
        }
    }
    ziffern.parse().map_err(|_| ZahlFehler::Unlesbar)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(art: Art) -> Definition {
        Definition {
            schluessel: "probe.wert",
            titel: "Probe",
            hinweis: "Betrag (in Cent) für die Probe.",
            standard: "100000",
            geheim: false,
            art,
        }
    }

    #[test]
    fn anzeige_je_art() {
        assert_eq!(anzeigen(&def(Art::Betrag), "100000"), "1.000,00 €");
        assert_eq!(anzeigen(&def(Art::Zahl("Tage")), "15"), "15 Tage");
        assert_eq!(anzeigen(&def(Art::Zahl("Tage")), "1"), "1 Tag");
        assert_eq!(anzeigen(&def(Art::Zahl("%")), "150"), "150 %");
        assert_eq!(anzeigen(&def(Art::Prozent), "90"), "90 %");
        assert_eq!(anzeigen(&def(Art::JaNein), "ja"), "ja");
        assert_eq!(
            anzeigen(&def(Art::Wahl(&[("a", "Erste"), ("b", "Zweite")])), "b"),
            "Zweite"
        );
        assert_eq!(anzeigen(&def(Art::Text), ""), "nicht festgelegt");
        assert_eq!(anzeigen(&def(Art::Mehrzeilig), "a\n\n b "), "a · b");
        assert_eq!(anzeigen(&def(Art::Betrag), "x"), "„x“ (nicht lesbar)");
        assert_eq!(hinweis(&def(Art::Betrag)), "Betrag für die Probe.");
        assert_eq!(
            hinweis(&def(Art::Zahl("Tage"))),
            "Betrag (in Cent) für die Probe."
        );
    }

    #[test]
    fn eingabe_lesen_und_pruefen() {
        let b = def(Art::Betrag);
        assert_eq!(eingabe_lesen(&b, "1.000,50 €").unwrap(), "100050");
        assert_eq!(eingabe_lesen(&b, "12").unwrap(), "1200");
        assert!(eingabe_lesen(&b, "-5").is_err());
        assert!(
            eingabe_lesen(&b, "zwölf")
                .unwrap_err()
                .to_string()
                .starts_with("Probe: „zwölf“ ist kein Betrag.")
        );
        let z = def(Art::Zahl("Tage"));
        assert_eq!(eingabe_lesen(&z, "15 Tage").unwrap(), "15");
        assert_eq!(eingabe_lesen(&z, "1 Tag").unwrap(), "1");
        assert_eq!(eingabe_lesen(&z, "1.000").unwrap(), "1000");
        assert!(eingabe_lesen(&z, "1,5").is_err());
        assert!(eingabe_lesen(&z, "1.5").is_err());
        assert_eq!(
            eingabe_lesen(&z, "-3").unwrap_err().to_string(),
            "Probe: Bitte keine negative Zahl eingeben."
        );
        let p = def(Art::Prozent);
        assert_eq!(eingabe_lesen(&p, "90 %").unwrap(), "90");
        assert_eq!(eingabe_lesen(&p, "0").unwrap(), "0");
        assert_eq!(eingabe_lesen(&p, "100%").unwrap(), "100");
        assert!(eingabe_lesen(&p, "101").is_err());
        let w = def(Art::Wahl(&[("NI", "Niedersachsen"), ("BY", "Bayern")]));
        assert_eq!(eingabe_lesen(&w, "bayern").unwrap(), "BY");
        assert_eq!(eingabe_lesen(&w, "ni").unwrap(), "NI");
        assert_eq!(
            eingabe_lesen(&w, "Mars").unwrap_err().to_string(),
            "Probe: Bitte eine der Möglichkeiten wählen: Niedersachsen, Bayern."
        );
        assert_eq!(eingabe_lesen(&def(Art::JaNein), "Ja").unwrap(), "ja");
        assert!(eingabe_lesen(&def(Art::Text), "a\nb").is_err());

        assert_eq!(gespeichert_pruefen(&b, " 500 ").unwrap(), "500");
        assert!(gespeichert_pruefen(&b, "5,00").is_err());
        assert!(gespeichert_pruefen(&p, "101").is_err());
        assert_eq!(gespeichert_pruefen(&w, "by").unwrap(), "BY");
        assert_eq!(
            gespeichert_pruefen(&def(Art::Text), " -----BEGIN\nx\n").unwrap(),
            " -----BEGIN\nx\n"
        );
    }

    #[test]
    fn eingabe_wert_fuer_das_feld() {
        assert_eq!(eingabe_wert(&def(Art::Betrag), "100050"), "1.000,50");
        assert_eq!(eingabe_wert(&def(Art::Zahl("Tage")), "15"), "15");
        let mut geheim = def(Art::Text);
        geheim.geheim = true;
        assert_eq!(eingabe_wert(&geheim, "GEHEIM"), "");
        assert_eq!(anzeigen(&geheim, "GEHEIM"), "eingetragen");
    }
}
