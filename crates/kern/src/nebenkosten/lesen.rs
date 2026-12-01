//! Liest aus dem Text einer Nebenkostenabrechnung (Text-PDF), was sicher geht: Vermieter,
//! Zeitraum, Flächen, Posten mit Betrag, Kosten, Vorauszahlungen, Ergebnis. Nichts wird geschätzt:
//! Was nicht eindeutig dasteht, bleibt leer und wird im Seitenpanel ergänzt.

use super::arten;
use crate::besitz::lesen::betrag_am_ende;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::suche::normalisieren;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GelesenerPosten {
    pub bezeichnung: String,
    pub art: Option<&'static str>,
    pub gesamt: Option<Cent>,
    pub schluessel: String,
    pub anteil: Cent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gelesen {
    pub vermieter: Option<String>,
    pub anschrift: Option<String>,
    pub von: Option<Tag>,
    pub bis: Option<Tag>,
    /// Hundertstel m².
    pub flaeche: Option<i64>,
    pub gesamtflaeche: Option<i64>,
    pub posten: Vec<GelesenerPosten>,
    pub kosten: Option<Cent>,
    pub vorauszahlungen: Option<Cent>,
    /// Positiv = Nachzahlung, negativ = Erstattung.
    pub ergebnis: Option<Cent>,
}

/// Wörter, an denen eine Zeile als Summe oder Ergebnis gilt – nicht als Posten.
const KEIN_POSTEN: &[&str] = &[
    "summe",
    "gesamtbetrag",
    "ihre kosten",
    "ihr kostenanteil",
    "kosten gesamt",
    "gesamtkosten ihrer",
    "vorauszahlung",
    "abschlag",
    "nachzahlung",
    "guthaben",
    "erstattung",
    "ergebnis",
    "saldo",
    "zu zahlen",
    "zeitraum",
];

/// Flächenangabe „72,50 m²“ → 7250 (Hundertstel m²).
pub fn flaeche_lesen(text: &str) -> Option<i64> {
    let t = text
        .trim()
        .trim_end_matches("m²")
        .trim_end_matches("m2")
        .trim_end_matches("qm");
    let t = t.trim();
    let (ganz, nach) = t.split_once(',').unwrap_or((t, ""));
    let ganz: String = ganz.chars().filter(|c| *c != '.').collect();
    if ganz.is_empty() || !ganz.chars().all(|c| c.is_ascii_digit()) || ganz.len() > 7 {
        return None;
    }
    if nach.len() > 2 || !nach.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ganz: i64 = ganz.parse().ok()?;
    let nach: i64 = match nach.len() {
        0 => 0,
        1 => nach.parse::<i64>().ok()? * 10,
        _ => nach.parse().ok()?,
    };
    let wert = ganz * 100 + nach;
    (wert > 0).then_some(wert)
}

/// Alle Flächen in einer Zeile: Zahlen direkt vor „m²“, „m2“ oder „qm“.
fn flaechen_in(zeile: &str) -> Vec<(usize, i64)> {
    let woerter: Vec<&str> = zeile.split_whitespace().collect();
    let mut gefunden = Vec::new();
    for (i, w) in woerter.iter().enumerate() {
        let klein = w.to_lowercase();
        let einheit_dran = ["m²", "m2", "qm"]
            .iter()
            .any(|e| klein.ends_with(e) && klein.len() > e.len());
        let einheit_danach = woerter.get(i + 1).is_some_and(|n| {
            matches!(
                n.to_lowercase().trim_end_matches([',', ';', '.']),
                "m²" | "m2" | "qm"
            )
        });
        if (einheit_dran || einheit_danach)
            && let Some(f) = flaeche_lesen(w)
        {
            let stelle = zeile.find(w).unwrap_or(0);
            gefunden.push((stelle, f));
        }
    }
    gefunden
}

/// Alle Daten in einer Zeile (TT.MM.JJJJ oder JJJJ-MM-TT).
fn daten_in(zeile: &str) -> Vec<Tag> {
    zeile
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '–' | '-'))
        .filter_map(|w| datum::lesen(w.trim_matches(|c: char| !c.is_ascii_digit())))
        .filter(|t| (2000..=2100).contains(&t.year()))
        .collect()
}

fn enthaelt(normal: &str, woerter: &[&str]) -> bool {
    woerter.iter().any(|w| normal.contains(w))
}

/// Ein Betrag (mit Komma und zwei Nachkommastellen) als einzelnes Wort.
fn betrag_wort(w: &str) -> Option<Cent> {
    let w = w.trim_matches(|c: char| c == '€' || c == '*');
    let (_, nach) = w.split_once(',')?;
    if nach.len() != 2 {
        return None;
    }
    w.parse().ok()
}

/// Ein Posten „Grundsteuer 2.088,00 € Wohnfläche 174,00 €“: Bezeichnung, Gesamtkosten (optional),
/// Umlageschlüssel (Text zwischen den Beträgen) und Anteil (letzter Betrag).
fn posten_aus(zeile: &str) -> Option<GelesenerPosten> {
    let (davor, anteil) = betrag_am_ende(zeile)?;
    let woerter: Vec<&str> = davor.split_whitespace().collect();
    let erster_betrag = woerter.iter().position(|w| betrag_wort(w).is_some());
    let (bezeichnung, gesamt, schluessel) = match erster_betrag {
        Some(i) => {
            let rest: Vec<&str> = woerter[i + 1..]
                .iter()
                .copied()
                .filter(|w| !matches!(*w, "€" | "EUR"))
                .collect();
            (
                woerter[..i].join(" "),
                betrag_wort(woerter[i]),
                rest.join(" "),
            )
        }
        None => (davor.clone(), None, String::new()),
    };
    let bezeichnung = bezeichnung
        .trim()
        .trim_end_matches([':', '.', '-'])
        .trim()
        .to_string();
    if bezeichnung.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return None;
    }
    Some(GelesenerPosten {
        art: arten::erkennen(&bezeichnung).map(|a| a.kennung),
        bezeichnung,
        gesamt,
        schluessel: schluessel.trim().to_string(),
        anteil,
    })
}

pub fn lesen(text: &str) -> Gelesen {
    let mut g = Gelesen::default();
    let zeilen: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|z| !z.is_empty())
        .collect();

    // Absender: erste Zeile, Teile mit „·“ oder „,“ getrennt (Name, dann Anschrift).
    if let Some(erste) = zeilen.first() {
        let teile: Vec<&str> = erste
            .split(['·', '|'])
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect();
        if let Some(name) = teile.first()
            && name.chars().any(char::is_alphabetic)
            && !normalisieren(name).contains("abrechnung")
        {
            g.vermieter = Some(name.to_string());
            if teile.len() > 1 {
                g.anschrift = Some(teile[1..].join("\n"));
            }
        }
    }

    for zeile in &zeilen {
        let normal = normalisieren(zeile);
        // Zeitraum: zwei Daten in einer Zeile mit „zeitraum“ oder „bis“.
        if g.von.is_none() && (normal.contains("zeitraum") || normal.contains(" bis ")) {
            let daten = daten_in(zeile);
            if daten.len() >= 2 && daten[0] < daten[1] {
                g.von = Some(daten[0]);
                g.bis = Some(daten[1]);
                continue;
            }
        }
        let flaechen = if normal.contains("flaeche") {
            flaechen_in(zeile)
        } else {
            Vec::new()
        };
        if !flaechen.is_empty() {
            for (stelle, f) in flaechen {
                // Steht „gesamt“ (oder „Haus“) im Stück direkt vor dieser Zahl, ist es die Fläche des Hauses.
                let vorher = normalisieren(&zeile[..stelle]);
                let stueck = vorher.rsplit(['·', ';', ',']).next().unwrap_or(&vorher);
                if stueck.contains("gesamt") || stueck.contains("haus") {
                    g.gesamtflaeche.get_or_insert(f);
                } else {
                    g.flaeche.get_or_insert(f);
                }
            }
            continue;
        }
        let Some((_, betrag)) = betrag_am_ende(zeile) else {
            continue;
        };
        if enthaelt(&normal, &["vorauszahlung", "abschlag", "abschlaege"]) {
            g.vorauszahlungen.get_or_insert(betrag.betrag());
        } else if normal.contains("nachzahlung") || normal.contains("zu zahlen") {
            g.ergebnis.get_or_insert(betrag.betrag());
        } else if enthaelt(&normal, &["guthaben", "erstattung"]) {
            g.ergebnis.get_or_insert(-betrag.betrag());
        } else if enthaelt(
            &normal,
            &[
                "summe",
                "gesamtbetrag",
                "ihre kosten",
                "ihr kostenanteil",
                "kosten gesamt",
            ],
        ) {
            g.kosten.get_or_insert(betrag);
        } else if !enthaelt(&normal, KEIN_POSTEN)
            && let Some(p) = posten_aus(zeile)
        {
            g.posten.push(p);
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    const TEXT: &str = "Musterwohnen GmbH · Beispielweg 1 · 12345 Musterstadt
Betriebskostenabrechnung 2025
Abrechnungszeitraum: 01.01.2025 bis 31.12.2025
Wohnfläche: 72,50 m² · Gesamtwohnfläche: 870,00 m²
Kostenart Gesamtkosten Umlageschlüssel Ihr Anteil
Grundsteuer 2.088,00 € Wohnfläche 174,00 €
Kabelanschluss (TV) 1.440,00 € Wohneinheiten 120,00 €
Summe Ihrer Kosten 294,00 €
Ihre Vorauszahlungen 240,00 €
Nachzahlung 54,00 €";

    #[test]
    fn abrechnung_wird_gelesen() {
        let g = lesen(TEXT);
        assert_eq!(g.vermieter.as_deref(), Some("Musterwohnen GmbH"));
        assert_eq!(
            g.anschrift.as_deref(),
            Some("Beispielweg 1\n12345 Musterstadt")
        );
        assert_eq!(g.von, Some(date!(2025 - 01 - 01)));
        assert_eq!(g.bis, Some(date!(2025 - 12 - 31)));
        assert_eq!(g.flaeche, Some(7250));
        assert_eq!(g.gesamtflaeche, Some(87000));
        assert_eq!(g.posten.len(), 2);
        assert_eq!(g.posten[0].bezeichnung, "Grundsteuer");
        assert_eq!(g.posten[0].gesamt, Some(Cent::new(208_800)));
        assert_eq!(g.posten[0].schluessel, "Wohnfläche");
        assert_eq!(g.posten[0].anteil, Cent::new(17_400));
        assert_eq!(g.posten[0].art, Some("grundsteuer"));
        assert_eq!(g.posten[1].art, Some("kabel_tv"));
        assert_eq!(g.kosten, Some(Cent::new(29_400)));
        assert_eq!(g.vorauszahlungen, Some(Cent::new(24_000)));
        assert_eq!(g.ergebnis, Some(Cent::new(5_400)));
    }

    #[test]
    fn guthaben_ist_negativ_und_flaechen_ohne_komma() {
        let g = lesen("Hausverwaltung X\nWohnfläche 60 m2\nGuthaben 12,00 €");
        assert_eq!(g.flaeche, Some(6000));
        assert_eq!(g.ergebnis, Some(Cent::new(-1200)));
        assert!(g.posten.is_empty());
    }
}
