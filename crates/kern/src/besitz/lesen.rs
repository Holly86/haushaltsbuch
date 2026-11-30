//! Kassenbon, Rechnung oder Garantieschein lesen: Händler, Datum, Summe, Positionen,
//! Seriennummer, Garantiedauer. Ohne KI, nur mit Regeln über den Text (PDF mit Textebene;
//! Fotos liefert später die Texterkennung aus P5 als Text).
//!
//! Gelesen wird vorsichtig: Was nicht eindeutig ist, bleibt leer. Ob das Ergebnis sicher genug
//! ist, um ohne Rückfrage einen Gegenstand anzulegen, sagt [`Gelesen::sicher`].

use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::suche::normalisieren;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub text: String,
    pub menge: u32,
    pub betrag: Cent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gelesen {
    pub haendler: Option<String>,
    pub datum: Option<Tag>,
    pub lieferdatum: Option<Tag>,
    pub summe: Option<Cent>,
    pub positionen: Vec<Position>,
    pub seriennummer: Option<String>,
    pub online: bool,
    pub bar: bool,
    pub garantie_monate: Option<u32>,
    /// Beim Garantieschein: die Zeile mit dem Gerät, z. B. „Wasserkocher Modell Quelle 1,7 l“.
    pub artikel: Option<String>,
}

impl Gelesen {
    /// Die teuerste Position – sie gibt dem Gegenstand seinen Namen.
    pub fn hauptposition(&self) -> Option<&Position> {
        self.positionen
            .iter()
            .filter(|p| !p.betrag.ist_negativ())
            .max_by_key(|p| p.betrag)
    }

    /// Vorschlag für den Namen des Gegenstands.
    pub fn name(&self) -> Option<String> {
        self.hauptposition()
            .map(|p| p.text.clone())
            .or_else(|| self.artikel.clone())
    }

    /// Händler, Datum, Summe und eine Hauptposition, die mindestens die Hälfte der Summe ausmacht.
    pub fn sicher(&self) -> bool {
        self.fehlt().is_empty()
    }

    /// Was für einen sicheren Kauf noch fehlt, in Worten.
    pub fn fehlt(&self) -> Vec<&'static str> {
        let mut fehlt = Vec::new();
        if self.haendler.is_none() {
            fehlt.push("Händler");
        }
        if self.datum.is_none() {
            fehlt.push("Datum");
        }
        if self.summe.is_none() {
            fehlt.push("Summe");
        }
        match (self.hauptposition(), self.summe) {
            (None, _) => fehlt.push("Artikel"),
            (Some(p), Some(s)) if p.betrag.als_cent() * 2 < s.als_cent() => {
                fehlt.push("ein Hauptartikel (mehrere ähnlich teure Posten)")
            }
            _ => {}
        }
        fehlt
    }
}

/// Wörter, die eine Zeile als Summe kennzeichnen – vorn die stärksten.
const SUMME_WOERTER: &[&str] = &[
    "gesamtbetrag",
    "rechnungsbetrag",
    "endbetrag",
    "zu zahlen",
    "zahlbetrag",
    "gesamtsumme",
    "summe",
    "gesamt",
    "total",
];

/// Zeilen mit diesen Wörtern sind keine Positionen.
const KEINE_POSITION: &[&str] = &[
    "summe",
    "gesamt",
    "total",
    "zu zahlen",
    "zahlbetrag",
    "rechnungsbetrag",
    "endbetrag",
    "netto",
    "mwst",
    "ust",
    "umsatzsteuer",
    "steuer",
    "gegeben",
    "rueckgeld",
    "wechselgeld",
    "girocard",
    "kartenzahlung",
    "ec-karte",
    "kreditkarte",
    "bar",
    "barzahlung",
    "zahlbar",
    "betrag eur",
];

const KOPF_WOERTER: &[&str] = &[
    "kassenbon",
    "rechnung",
    "quittung",
    "beleg",
    "garantieschein",
    "garantiekarte",
    "lieferschein",
];

/// Liest einen Betrag am Ende einer Zeile: „899,00“, „1.149,00 €“, „39,95 EUR A“, „-5,00“.
/// Gibt den Betrag und den Text davor zurück.
pub fn betrag_am_ende(zeile: &str) -> Option<(String, Cent)> {
    let woerter: Vec<&str> = zeile.split_whitespace().collect();
    let mut ende = woerter.len();
    while ende > 0 {
        let w = woerter[ende - 1];
        if matches!(w, "€" | "EUR" | "Eur" | "A" | "B" | "C" | "*") {
            ende -= 1;
        } else {
            break;
        }
    }
    if ende == 0 {
        return None;
    }
    let roh = woerter[ende - 1]
        .trim_start_matches("EUR")
        .trim_end_matches("EUR")
        .trim_matches('€');
    let (negativ, roh) = if let Some(r) = roh.strip_suffix('-') {
        (true, r)
    } else {
        (false, roh)
    };
    let (_, nachkomma) = roh.split_once(',')?;
    if nachkomma.len() != 2 {
        return None;
    }
    let mut betrag: Cent = roh.parse().ok()?;
    if negativ {
        betrag = -betrag;
    }
    let davor = woerter[..ende - 1].join(" ");
    Some((davor, betrag))
}

/// Alle Daten in einer Zeile (dd.mm.yyyy, dd.mm.yy, yyyy-mm-dd).
fn daten_in(zeile: &str) -> Vec<Tag> {
    zeile
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '(' || c == ')')
        .filter_map(|w| {
            let w = w.trim_matches(|c: char| !c.is_ascii_digit());
            let teile: Vec<&str> = w.split('.').collect();
            if teile.len() == 3 && teile[2].len() == 2 {
                let jahr: i32 = teile[2].parse().ok()?;
                return datum::lesen(&format!("{}.{}.{}", teile[0], teile[1], 2000 + jahr));
            }
            datum::lesen(w)
        })
        .filter(|t| (2000..=2100).contains(&t.year()))
        .collect()
}

fn enthaelt(klein: &str, woerter: &[&str]) -> bool {
    woerter.iter().any(|w| klein.contains(w))
}

/// Zeile mit Summe, Steuer, Zahlart …? Kurze Wörter zählen nur als ganzes Wort („ust“, „bar“).
fn keine_position(klein: &str) -> bool {
    KEINE_POSITION.iter().any(|w| {
        let w = w.trim();
        if w.len() <= 4 && !w.contains(' ') {
            ist_wort(klein, w)
        } else {
            klein.contains(w)
        }
    })
}

fn ist_wort(klein: &str, wort: &str) -> bool {
    klein
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w == wort)
}

/// Händler: erste Zeile mit Buchstaben, die keine Überschrift, kein Datum und kein Betrag ist.
fn haendler_aus(zeilen: &[&str]) -> Option<String> {
    for zeile in zeilen.iter().take(6) {
        let klein = normalisieren(zeile);
        let erstes_wort = klein.split_whitespace().next().unwrap_or("");
        if KOPF_WOERTER.contains(&erstes_wort)
            || klein.starts_with("www")
            || betrag_am_ende(zeile).is_some()
            || !daten_in(zeile).is_empty()
            || !zeile.chars().any(char::is_alphabetic)
        {
            continue;
        }
        let name = zeile
            .split(" · ")
            .next()
            .unwrap_or(zeile)
            .split(" | ")
            .next()
            .unwrap_or(zeile)
            .split("  ")
            .next()
            .unwrap_or(zeile)
            .split(", ")
            .next()
            .unwrap_or(zeile)
            .trim()
            .trim_end_matches("(erfunden)")
            .trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    None
}

fn seriennummer_aus(zeile: &str) -> Option<String> {
    let schluessel = ["seriennummer", "serien-nr", "seriennr", "s/n", "sn"];
    let woerter: Vec<&str> = zeile.split_whitespace().collect();
    for (i, w) in woerter.iter().enumerate() {
        let klein = w.to_lowercase();
        let Some(s) = schluessel.iter().find(|s| {
            klein.starts_with(*s) && klein[s.len()..].chars().all(|c| matches!(c, '.' | ':'))
                || klein.starts_with(&format!("{s}:"))
        }) else {
            continue;
        };
        // „SN:12345“ – der Wert hängt am Schlüsselwort
        let angehaengt = w[s.len()..].trim_start_matches(['.', ':']);
        let wert = if angehaengt.is_empty() {
            woerter.get(i + 1).copied().unwrap_or("")
        } else {
            angehaengt
        };
        let wert = wert
            .trim_start_matches(['.', ':'])
            .trim_end_matches([',', ';']);
        if wert.len() >= 3 && wert.chars().any(|c| c.is_ascii_digit()) {
            return Some(wert.to_string());
        }
    }
    None
}

fn garantie_aus(klein: &str) -> Option<u32> {
    if !klein.contains("garantie") {
        return None;
    }
    let woerter: Vec<&str> = klein.split_whitespace().collect();
    for (i, w) in woerter.iter().enumerate() {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        if let Ok(n) = w.parse::<u32>() {
            let nach = woerter
                .get(i + 1)
                .map(|n| n.trim_matches(|c: char| !c.is_alphanumeric()))
                .unwrap_or("");
            if nach.starts_with("jahr") && n > 0 && n <= 30 {
                return Some(n * 12);
            }
            if nach.starts_with("monat") && n > 0 && n <= 360 {
                return Some(n);
            }
        }
    }
    None
}

fn position_aus(davor: &str, betrag: Cent) -> Option<Position> {
    let text = davor.trim();
    if !text.chars().any(char::is_alphabetic) {
        return None;
    }
    let mut menge = 1;
    let mut rest = text;
    let woerter: Vec<&str> = text.split_whitespace().collect();
    if woerter.len() >= 2 {
        let w0 = woerter[0].to_lowercase();
        let zahl = w0.trim_end_matches('x');
        if let Ok(n) = zahl.parse::<u32>()
            && n > 0
            && n < 1000
            && (w0.ends_with('x') || woerter[1].eq_ignore_ascii_case("x"))
        {
            menge = n;
            let ueberspringen = if w0.ends_with('x') { 1 } else { 2 };
            rest = text
                .splitn(ueberspringen + 1, char::is_whitespace)
                .last()
                .unwrap_or(text)
                .trim();
        }
    }
    // Einzelpreis „à 12,50“ am Ende weglassen.
    let rest = match rest.rfind(" à ").or_else(|| rest.rfind(" a ")) {
        Some(p) if betrag_am_ende(&rest[p + 3..]).is_some() => rest[..p].trim(),
        _ => rest,
    };
    Some(Position {
        text: rest.chars().take(80).collect(),
        menge,
        betrag,
    })
}

/// Liest den Text eines Belegs.
pub fn lesen(text: &str) -> Gelesen {
    let zeilen: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|z| !z.is_empty())
        .collect();
    let mut g = Gelesen {
        haendler: haendler_aus(&zeilen),
        ..Gelesen::default()
    };

    // Summe: stärkstes Schlüsselwort gewinnt; bei Gleichstand die letzte Zeile.
    let mut summe: Option<(usize, usize, Cent)> = None; // (Rang, Zeile, Betrag)
    for (i, zeile) in zeilen.iter().enumerate() {
        let klein = normalisieren(zeile);
        if klein.contains("zwischensumme") || klein.contains("netto") {
            continue;
        }
        let Some(rang) = SUMME_WOERTER.iter().position(|w| klein.contains(w)) else {
            continue;
        };
        if let Some((_, betrag)) = betrag_am_ende(zeile)
            && !betrag.ist_negativ()
            && summe.is_none_or(|(r, _, _)| rang <= r)
        {
            summe = Some((rang, i, betrag));
        }
    }
    g.summe = summe.map(|(_, _, b)| b);
    let summe_zeile = summe.map(|(_, i, _)| i).unwrap_or(zeilen.len());

    let mut datum_stark = None;
    let mut datum_schwach = None;
    let mut im_kopf = true;
    for (i, zeile) in zeilen.iter().enumerate() {
        let klein = normalisieren(zeile);
        let daten = daten_in(zeile);
        if klein.contains("liefer") || klein.contains("geliefert") {
            if g.lieferdatum.is_none() {
                g.lieferdatum = daten.first().copied();
            }
        } else if !daten.is_empty()
            && !enthaelt(
                &klein,
                &["zahlbar", "faellig", "bis ", "gueltig", "garantie "],
            )
        {
            if enthaelt(
                &klein,
                &[
                    "datum",
                    " vom ",
                    "kaufdatum",
                    "rechnungsdatum",
                    "belegdatum",
                ],
            ) {
                datum_stark = datum_stark.or(daten.first().copied());
            } else {
                datum_schwach = datum_schwach.or(daten.first().copied());
            }
        }
        if enthaelt(
            &klein,
            &[
                "bestellnummer",
                "bestell-nr",
                "bestellung",
                "versand",
                "widerruf",
                "online",
            ],
        ) || klein.contains("liefer")
        {
            g.online = true;
        }
        if ist_wort(&klein, "bar") || klein.contains("barzahlung") || klein.contains("rueckgeld") {
            g.bar = true;
        }
        if g.seriennummer.is_none() {
            g.seriennummer = seriennummer_aus(zeile);
        }
        if g.garantie_monate.is_none() && !klein.contains("gewaehrleistung") {
            g.garantie_monate = garantie_aus(&klein);
        }
        let ist_kopf = KOPF_WOERTER
            .iter()
            .any(|w| klein.split_whitespace().next() == Some(w));
        if im_kopf && ist_kopf {
            im_kopf = false;
            continue;
        }
        if i < summe_zeile
            && let Some((davor, betrag)) = betrag_am_ende(zeile)
            && betrag != Cent::NULL
            && !keine_position(&klein)
            && let Some(p) = position_aus(&davor, betrag)
        {
            g.positionen.push(p);
        }
        // Artikel auf dem Garantieschein: erste schlichte Zeile nach der Überschrift.
        if g.artikel.is_none()
            && i > 0
            && !im_kopf
            && betrag_am_ende(zeile).is_none()
            && daten.is_empty()
            && zeile.chars().any(char::is_alphabetic)
            && !enthaelt(
                &klein,
                &[
                    "serien", "garantie", "datum", "bitte", "haendler", "kunde", "nr.", "www",
                    "ab ",
                ],
            )
        {
            g.artikel = Some(zeile.chars().take(80).collect());
        }
    }
    g.datum = datum_stark.or(datum_schwach);
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn betraege_am_zeilenende() {
        assert_eq!(
            betrag_am_ende("Sofa Lindholm 899,00 €"),
            Some(("Sofa Lindholm".into(), Cent::new(89900)))
        );
        assert_eq!(
            betrag_am_ende("Laptop   1.149,00 EUR A"),
            Some(("Laptop".into(), Cent::new(114900)))
        );
        assert_eq!(
            betrag_am_ende("Rabatt 5,00-"),
            Some(("Rabatt".into(), Cent::new(-500)))
        );
        assert_eq!(betrag_am_ende("Wasserkocher 1,7 l"), None);
        assert_eq!(betrag_am_ende("Kaufdatum 23.11.2026"), None);
    }

    #[test]
    fn kassenbon_laden() {
        let g = lesen(
            "Möbelhaus Nordwerk · Am Hafen 3 · 30000 Beispielstadt\n\
             Kassenbon\n\
             Datum: 23.11.2026  14:32\n\
             Sofa Lindholm 3-Sitzer, Stoff grau     899,00 €\n\
             Serien-Nr.: LH-2026-0815\n\
             Summe                                  899,00 €\n\
             girocard                               899,00 €\n\
             MwSt 19 % enthalten                    143,54 €\n",
        );
        assert_eq!(g.haendler.as_deref(), Some("Möbelhaus Nordwerk"));
        assert_eq!(g.datum, Some(date!(2026 - 11 - 23)));
        assert_eq!(g.summe, Some(Cent::new(89900)));
        assert_eq!(g.positionen.len(), 1);
        assert_eq!(
            g.name().as_deref(),
            Some("Sofa Lindholm 3-Sitzer, Stoff grau")
        );
        assert_eq!(g.seriennummer.as_deref(), Some("LH-2026-0815"));
        assert!(!g.online && !g.bar);
        assert!(g.sicher());
    }

    #[test]
    fn rechnung_online_mit_lieferdatum_und_mengen() {
        let g = lesen(
            "Klangwerk Versand GmbH | Postfach 12 | 20000 Hafenstadt\n\
             Rechnung Nr. KW-77812\n\
             Rechnungsdatum 08.11.2026\n\
             Bestellnummer 4471-22\n\
             Lieferdatum 24.11.2026\n\
             1 x Kopfhörer Funk Modell Ruhe        169,00\n\
             2x Ersatzpolster à 4,64               9,27\n\
             Zwischensumme                       178,27\n\
             Gesamtbetrag EUR                    178,27\n\
             Zahlbar bis 22.11.2026\n\
             Widerrufsbelehrung: siehe Seite 2\n",
        );
        assert_eq!(g.haendler.as_deref(), Some("Klangwerk Versand GmbH"));
        assert_eq!(g.datum, Some(date!(2026 - 11 - 08)));
        assert_eq!(g.lieferdatum, Some(date!(2026 - 11 - 24)));
        assert_eq!(g.summe, Some(Cent::new(17827)));
        assert!(g.online);
        assert_eq!(g.positionen.len(), 2);
        assert_eq!(g.positionen[1].menge, 2);
        assert_eq!(g.positionen[1].text, "Ersatzpolster");
        assert_eq!(g.name().as_deref(), Some("Kopfhörer Funk Modell Ruhe"));
        assert!(g.sicher());
    }

    #[test]
    fn supermarkt_ohne_hauptartikel_ist_unsicher() {
        let g = lesen(
            "Frischmarkt Beispiel\n\
             12.11.26 18:03\n\
             Milch 1,19\nBrot 2,49\nKäse 3,79\nÄpfel 2,99\n\
             SUMME 10,46\nBar 20,00\nRückgeld 9,54\n",
        );
        assert_eq!(g.datum, Some(date!(2026 - 11 - 12)));
        assert_eq!(g.summe, Some(Cent::new(1046)));
        assert_eq!(g.positionen.len(), 4);
        assert!(g.bar);
        assert!(!g.sicher());
        assert!(g.fehlt()[0].starts_with("ein Hauptartikel"));
    }

    #[test]
    fn garantieschein_des_beispielhaushalts() {
        let g = lesen(
            "Elektrohaus Beispiel · Musterweg 5 · 30000 Beispielstadt\n\n\
             Garantieschein\n\n\
             Wasserkocher Modell Quelle 1,7 l\n\
             Seriennummer WK-2026-004711\n\
             Kaufdatum 27.11.2026\n\
             Herstellergarantie 3 Jahre ab Kaufdatum\n\n\
             Bitte zusammen mit dem Kassenbon aufbewahren.\n",
        );
        assert_eq!(g.haendler.as_deref(), Some("Elektrohaus Beispiel"));
        assert_eq!(
            g.artikel.as_deref(),
            Some("Wasserkocher Modell Quelle 1,7 l")
        );
        assert_eq!(g.seriennummer.as_deref(), Some("WK-2026-004711"));
        assert_eq!(g.datum, Some(date!(2026 - 11 - 27)));
        assert_eq!(g.garantie_monate, Some(36));
        assert_eq!(g.summe, None);
        assert_eq!(
            g.name().as_deref(),
            Some("Wasserkocher Modell Quelle 1,7 l")
        );
    }
}
