//! Steuerbeleg oder Bescheinigung lesen (Dokumentart `steuer`): Art, Aussteller, Datum, Jahr,
//! Betrag und – bei Handwerkerrechnungen – die Arbeitskosten. Nur Regeln über den Text, ohne KI.
//!
//! Gelesen wird vorsichtig: Was nicht eindeutig ist, bleibt leer. Dann entsteht ein Fall mit
//! „Angaben fehlen“, nie eine geschätzte Zahl.

use crate::besitz::lesen::{self as beleg, betrag_am_ende};
use crate::datum::Tag;
use crate::geld::Cent;
use crate::suche::normalisieren;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gelesen {
    /// Kennung aus [`super::arten`].
    pub art: &'static str,
    pub aussteller: Option<String>,
    pub datum: Option<Tag>,
    /// Ausdrücklich genanntes Jahr („Beitragsjahr 2026“), sonst das Jahr des Datums.
    pub jahr: Option<i32>,
    /// Ganzer Betrag (Rechnungsbetrag, Spendenbetrag, Beiträge).
    pub betrag: Option<Cent>,
    /// Arbeitskosten laut Rechnung (nur, wenn genau eine solche Zeile da ist).
    pub arbeitskosten: Option<Cent>,
    pub bar: bool,
}

impl Gelesen {
    /// Der zählende Betrag: bei Arbeitskosten-Arten nur die Arbeitskosten.
    pub fn zaehlt(&self) -> Option<Cent> {
        if super::arten::art(self.art).nur_arbeitskosten {
            self.arbeitskosten
        } else {
            self.betrag
        }
    }

    /// Was nicht sicher gelesen wurde, in Worten.
    pub fn fehlt(&self) -> Vec<&'static str> {
        let mut fehlt = Vec::new();
        if self.aussteller.is_none() {
            fehlt.push("Aussteller");
        }
        if self.datum.is_none() {
            fehlt.push("Datum");
        }
        if self.betrag.is_none() {
            fehlt.push("Betrag");
        }
        if super::arten::art(self.art).nur_arbeitskosten && self.arbeitskosten.is_none() {
            fehlt.push("Arbeitskosten");
        }
        fehlt
    }
}

/// Schlüsselwörter je Art, stärkste Art zuerst.
const ART_WOERTER: &[(&str, &[&str])] = &[
    (
        "spende",
        &[
            "zuwendungsbestaetigung",
            "spendenbescheinigung",
            "spendenquittung",
            "spende",
        ],
    ),
    (
        "kinderbetreuung",
        &[
            "kinderbetreuung",
            "kindertagesstaette",
            "kita",
            "tagesmutter",
        ],
    ),
    (
        "handwerker",
        &[
            "arbeitskosten",
            "lohnkosten",
            "arbeitslohn",
            "handwerker",
            "35a",
        ],
    ),
    (
        "erstattung",
        &["erstattungsbescheinigung", "erstattet", "erstattung"],
    ),
    (
        "versicherung",
        &[
            "beitragsbescheinigung",
            "versicherungsbeitraege",
            "versicherung",
        ],
    ),
];

/// Zeilen mit dem ganzen Betrag, stärkste zuerst.
const BETRAG_WOERTER: &[&str] = &[
    "betrag der zuwendung",
    "gezahlte beitraege",
    "beitraege",
    "gesamtbetrag",
    "rechnungsbetrag",
    "endbetrag",
    "zu zahlen",
    "erstattet",
    "summe",
    "betrag",
    "gesamt",
];

const ARBEIT_WOERTER: &[&str] = &["arbeitskosten", "lohnkosten", "arbeitslohn", "lohnanteil"];

const JAHR_WOERTER: &[&str] = &[
    "beitragsjahr",
    "kalenderjahr",
    "steuerjahr",
    "jahr",
    "fuer",
    "zeitraum",
];

/// Ein Jahr wie „2026“ hinter einem Schlüsselwort („Beitragsjahr 2026“, „für 2026“,
/// „Zeitraum 01.01.2026 – 31.12.2026“).
fn jahr_in(klein: &str) -> Option<i32> {
    let woerter: Vec<&str> = klein
        .split(|c: char| c.is_whitespace() || c == ':' || c == ',')
        .filter(|w| !w.is_empty())
        .collect();
    for (i, w) in woerter.iter().enumerate() {
        if !JAHR_WOERTER.contains(w) {
            continue;
        }
        let Some(naechstes) = woerter.get(i + 1) else {
            continue;
        };
        let ziffern: String = naechstes
            .rsplit('.')
            .next()
            .unwrap_or(naechstes)
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        if ziffern.len() == 4
            && let Ok(j) = ziffern.parse::<i32>()
            && (2000..=2100).contains(&j)
        {
            return Some(j);
        }
    }
    None
}

/// Liest den Text eines Steuerbelegs.
pub fn lesen(text: &str) -> Gelesen {
    let basis = beleg::lesen(text);
    let zeilen: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|z| !z.is_empty())
        .collect();
    let gesamt = normalisieren(text);
    let art = ART_WOERTER
        .iter()
        .find(|(_, woerter)| woerter.iter().any(|w| gesamt.contains(w)))
        .map(|(a, _)| *a)
        .unwrap_or("sonstiges");

    // Betrag: stärkstes Schlüsselwort; mehrere verschiedene Beträge gleicher Stärke = unsicher.
    let mut beste: Option<(usize, Option<Cent>)> = None;
    let mut arbeit: Vec<Cent> = Vec::new();
    let mut jahr = None;
    for zeile in &zeilen {
        let klein = normalisieren(zeile);
        jahr = jahr.or_else(|| jahr_in(&klein));
        let Some((_, betrag)) = betrag_am_ende(zeile) else {
            continue;
        };
        if betrag.ist_negativ() {
            continue;
        }
        if ARBEIT_WOERTER.iter().any(|w| klein.contains(w)) {
            arbeit.push(betrag);
            continue;
        }
        if klein.contains("netto") || klein.contains("umsatzsteuer") || klein.contains("mwst") {
            continue;
        }
        let Some(rang) = BETRAG_WOERTER.iter().position(|w| klein.contains(w)) else {
            continue;
        };
        beste = match beste {
            None => Some((rang, Some(betrag))),
            Some((r, _)) if rang < r => Some((rang, Some(betrag))),
            Some((r, alt)) if rang == r && alt != Some(betrag) => Some((r, None)),
            x => x,
        };
    }
    let betrag = beste.and_then(|(_, b)| b).or(basis.summe);
    arbeit.dedup();
    let arbeitskosten = match arbeit.as_slice() {
        [eins] if betrag.is_none_or(|b| *eins <= b) => Some(*eins),
        _ => None,
    };
    Gelesen {
        art,
        aussteller: basis.haendler,
        datum: basis.datum,
        jahr: jahr.or(basis.datum.map(|d| d.year())),
        betrag,
        arbeitskosten,
        bar: basis.bar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn handwerkerrechnung_mit_arbeitskosten() {
        let g = lesen(
            "Elektro Beispiel GmbH · Musterweg 1 · 30000 Beispielstadt\n\
             Rechnung Nr. 77 vom 24.11.2026\n\
             Arbeitskosten (Lohn, Anfahrt)          180,00 €\n\
             Material                               300,00 €\n\
             Rechnungsbetrag                        480,00 €\n",
        );
        assert_eq!(g.art, "handwerker");
        assert_eq!(g.aussteller.as_deref(), Some("Elektro Beispiel GmbH"));
        assert_eq!(g.datum, Some(date!(2026 - 11 - 24)));
        assert_eq!(g.betrag, Some(Cent::new(48_000)));
        assert_eq!(g.arbeitskosten, Some(Cent::new(18_000)));
        assert_eq!(g.zaehlt(), Some(Cent::new(18_000)));
        assert!(g.fehlt().is_empty());
    }

    #[test]
    fn zuwendungsbestaetigung() {
        let g = lesen(
            "Tierheim Beispielstadt e. V.\n\
             Bestätigung über Geldzuwendungen (Zuwendungsbestätigung)\n\
             Name des Zuwendenden: Lena Beispiel\n\
             Betrag der Zuwendung                   50,00 €\n\
             Tag der Zuwendung 12.05.2026\n",
        );
        assert_eq!(g.art, "spende");
        assert_eq!(g.betrag, Some(Cent::new(5_000)));
        assert_eq!(g.jahr, Some(2026));
    }

    #[test]
    fn beitragsjahr_geht_vor_dem_datum() {
        let g = lesen(
            "Versicherung Beispiel AG\n\
             Beitragsbescheinigung für das Beitragsjahr 2026\n\
             Datum 15.01.2027\n\
             Gezahlte Beiträge                     624,00 €\n",
        );
        assert_eq!(g.art, "versicherung");
        assert_eq!(g.jahr, Some(2026));
        assert_eq!(g.datum, Some(date!(2027 - 01 - 15)));
        assert_eq!(g.betrag, Some(Cent::new(62_400)));
    }

    #[test]
    fn zwei_verschiedene_betraege_gleicher_staerke_sind_unsicher() {
        let g = lesen("Verein Beispiel\nSpende Betrag 20,00 €\nBetrag 30,00 €\n");
        assert_eq!(g.betrag, None);
        assert!(g.fehlt().contains(&"Betrag"));
    }

    #[test]
    fn handwerker_ohne_arbeitskosten_bleibt_leer() {
        let g = lesen(
            "Schornsteinfeger Beispiel\nRechnung vom 12.03.2026\nHandwerkerleistung\nGesamtbetrag 98,50 €\n",
        );
        assert_eq!(g.art, "handwerker");
        assert_eq!(g.arbeitskosten, None);
        assert_eq!(g.zaehlt(), None);
        assert!(g.fehlt().contains(&"Arbeitskosten"));
    }
}
