//! Ohne KI: einfache Stichworte erkennen und daraus **dasselbe JSON** bauen, das die KI liefern
//! würde. So gilt für beide Wege dieselbe strenge Prüfung ([`super::pruefen`]).
//!
//! Reihenfolge: Regel („ordne … zu“) → Anlegen („lege … an“, „neuer …“) → Fälligkeit („wann …“,
//! Vertragsname) → Kontostand → Buchungen („zeig alle Buchungen bei …“) → Ort („öffne …“) →
//! Auswertung (Stichworte der Auswertungen: „Tanken“, „Lebensmittel je Monat“) → Ort (bloßer Name)
//! → Suche.

use super::{ORTE, vertrag_in};
use crate::auswertung;
use crate::datum::Tag;
use crate::kategorien::{self, normal};
use crate::vertraege;
use crate::{Ergebnis, Haushalt};
use serde_json::{Value, json};

fn woerter(frage: &str) -> Vec<String> {
    normal(frage).split(' ').map(str::to_string).collect()
}

fn erstes_wort(frage: &str) -> String {
    woerter(frage)
        .into_iter()
        .find(|w| {
            ![
                "bitte", "jetzt", "mal", "doch", "kannst", "du", "können", "sie",
            ]
            .contains(&w.as_str())
        })
        .unwrap_or_default()
}

/// „Tankkosten“ → „Tank kosten“, damit die Stichworte der Auswertungen „Tanken“ finden.
fn zusammengesetzte_trennen(frage: &str) -> String {
    frage
        .split_whitespace()
        .map(|w| {
            for endung in ["kosten", "ausgaben", "-kosten", "-ausgaben"] {
                let klein = w.to_lowercase();
                if klein.len() > endung.len() + 2 && klein.ends_with(endung) {
                    let teil = &w[..w.len() - endung.len()];
                    return format!(
                        "{} {}",
                        teil.trim_end_matches('-'),
                        endung.trim_start_matches('-')
                    );
                }
            }
            w.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Die Kategorie, deren Name (als ganze Wörter) in der Frage steht – der längste Name gewinnt.
fn kategorie_in(text: &str, alle: &[kategorien::Kategorie]) -> Option<String> {
    let f = format!(" {} ", normal(text));
    alle.iter()
        .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG))
        .filter(|k| {
            let n = normal(&k.name);
            n.chars().count() >= 3 && f.contains(&format!(" {n} "))
        })
        .max_by_key(|k| (k.name.len(), k.eltern_id.is_some()))
        .map(|k| k.pfad.clone())
}

/// Das Wort, an dem Buchungen zu erkennen sind: „Lidl-Buchungen“, „Buchungen vom Wochenmarkt“,
/// „alle Wochenmarkt Buchungen“.
fn muster_in(frage: &str) -> Option<String> {
    let roh: Vec<&str> = frage.split_whitespace().collect();
    for w in &roh {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
        if let Some((vorne, hinten)) = w.rsplit_once('-')
            && ["buchungen", "buchung", "umsätze", "zahlungen", "einkäufe"]
                .contains(&hinten.to_lowercase().as_str())
            && vorne.chars().count() >= 2
        {
            return Some(vorne.to_string());
        }
    }
    let n = woerter(frage);
    for (i, w) in n.iter().enumerate() {
        if ["von", "vom", "bei", "beim"].contains(&w.as_str())
            && let Some(x) = n
                .get(i + 1)
                .filter(|x| !["der", "die", "das", "dem", "den"].contains(&x.as_str()))
        {
            return Some(original(frage, x));
        }
    }
    for (i, w) in n.iter().enumerate() {
        if ["buchungen", "umsätze", "zahlungen"].contains(&w.as_str())
            && i >= 1
            && ![
                "alle", "die", "meine", "unsere", "ordne", "zeig", "zeige", "liste",
            ]
            .contains(&n[i - 1].as_str())
        {
            return Some(original(frage, &n[i - 1]));
        }
    }
    None
}

/// Das Wort so geschrieben, wie es in der Frage steht.
fn original(frage: &str, normal_wort: &str) -> String {
    frage
        .split(|c: char| !c.is_alphanumeric())
        .find(|w| w.to_lowercase() == normal_wort)
        .unwrap_or(normal_wort)
        .to_string()
}

fn ort_in(text: &str, auch_stichwoerter: bool) -> Option<&'static str> {
    let f = format!(" {} ", normal(text));
    ORTE.iter()
        .filter(|o| {
            let titel = normal(o.1);
            let letztes = titel.rsplit(' ').next().unwrap_or_default().to_string();
            f.contains(&format!(" {titel} "))
                || (letztes.chars().count() >= 5 && f.contains(&format!(" {letztes} ")))
                || (auch_stichwoerter
                    && normal(o.4)
                        .split(' ')
                        .any(|w| w.chars().count() >= 5 && f.contains(&format!(" {w} "))))
        })
        .max_by_key(|o| o.1.len())
        .map(|o| o.0)
}

const ANLEGEN: &[&str] = &[
    "lege", "leg", "erstelle", "erstell", "neuer", "neue", "neues", "neu", "anlegen", "plane",
    "trage", "notiere", "merke", "erfasse", "erfass", "spare", "füge",
];

/// Erkennt die Bitte an Stichworten und baut das JSON einer Aktion.
pub(super) fn erkennen(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<Value> {
    let w = woerter(frage);
    let hat = |liste: &[&str]| {
        w.iter().any(|x| {
            liste
                .iter()
                .any(|l| x == l || x.starts_with(&format!("{l}-")))
        })
    };
    let enthaelt = |teil: &str| normal(frage).contains(teil);
    let erstes = erstes_wort(frage);
    let alle_kategorien = kategorien::alle(h)?;

    // Regel: „Ordne alle Lidl-Buchungen Lebensmittel zu“, „… immer Lebensmittel“.
    if erstes.starts_with("ordne") || (enthaelt(" immer ") && hat(&["buchungen", "zuordnen"])) {
        let mut v = json!({ "aktion": "regel" });
        if let Some(m) = muster_in(frage) {
            v["muster"] = json!(m);
        }
        let ohne_muster = match v.get("muster").and_then(Value::as_str) {
            Some(m) => normal(frage).replace(&normal(m), " "),
            None => normal(frage),
        };
        if let Some(k) = kategorie_in(&ohne_muster, &alle_kategorien) {
            v["kategorie"] = json!(k);
        }
        return Ok(v);
    }

    // Sparen: „Ich möchte bis Juni für den Urlaub 1.500 € sparen“.
    if hat(&["sparen", "spare", "sparziel", "ansparen"]) && !hat(&["wie", "was", "wann", "wieviel"])
    {
        return Ok(json!({ "aktion": "ziel" }));
    }

    // Anlegen: Ziel, Planposten, Kauf oder (sonst) Vertrag.
    if ANLEGEN.contains(&erstes.as_str()) || enthaelt("anlegen") || enthaelt("vorbereiten") {
        let aktion = if hat(&["sparziel", "ziel", "spare", "sparen", "rücklage"]) {
            "ziel"
        } else if hat(&[
            "planposten",
            "budget",
            "einplanen",
            "plan",
            "plane",
            "gehalt",
            "einnahme",
        ]) {
            "planposten"
        } else if hat(&["kauf", "gekauft", "gegenstand", "garantie"]) {
            "kauf"
        } else {
            "vertrag"
        };
        return Ok(json!({ "aktion": aktion }));
    }

    // Fälligkeit: „Wann ist die Kfz-Versicherung fällig?“ – oder nur der Name eines Vertrags.
    let alle_vertraege = vertraege::alle(h)?;
    if let Some(v) = vertrag_in(frage, &alle_vertraege) {
        let nur_name = w.len() <= 3;
        if nur_name
            || hat(&[
                "wann",
                "fällig",
                "kündigen",
                "kündbar",
                "abgebucht",
                "zahlung",
                "nächste",
            ])
        {
            return Ok(json!({ "aktion": "faelligkeit", "vertrag": format!("v{}", v.id) }));
        }
    }

    // Kontostand.
    if hat(&["kontostand", "kontostände", "guthaben"])
        || (enthaelt("wie viel") && hat(&["auf", "geld"]))
    {
        return Ok(json!({ "aktion": "kontostand" }));
    }

    let getrennt = zusammengesetzte_trennen(frage);
    let erkannt = auswertung::erkennen(h, heute, &getrennt)?;

    // Buchungen auflisten: „Zeig alle Buchungen bei REWE im November“.
    if hat(&["buchungen", "umsätze", "buchung"])
        && !["öffne", "geh", "gehe"].contains(&erstes.as_str())
    {
        let mut v = json!({
            "aktion": "buchungen",
            "zeitraum": erkannt.abfrage.zeitraum,
            "kategorien": erkannt.abfrage.kategorien,
            "person": erkannt.abfrage.person,
        });
        if let Some(k) = erkannt.abfrage.konto {
            v["konto"] = json!(format!("k{k}"));
        }
        let text = if erkannt.abfrage.text.is_empty() {
            muster_in(frage).unwrap_or_default()
        } else {
            erkannt.abfrage.text.clone()
        };
        if !text.is_empty() {
            v["text"] = json!(text);
        }
        return Ok(v);
    }

    // Ort öffnen: „Öffne die Rücklagen“, „Wo stelle ich die Sicherung ein?“
    if ["öffne", "geh", "gehe", "wo", "zeig", "zeige"].contains(&erstes.as_str())
        && let Some(o) = ort_in(frage, erstes == "wo")
    {
        // „Zeig mir die Tankkosten“ ist eine Auswertung, kein Ort.
        if !(erstes.starts_with("zeig") && erkannt.etwas) {
            return Ok(json!({ "aktion": "seite", "ziel": o }));
        }
    }

    if erkannt.etwas {
        let mut v = serde_json::to_value(&erkannt.abfrage)?;
        v["aktion"] = json!("auswertung");
        if let Some(k) = erkannt.abfrage.konto {
            v["konto"] = json!(format!("k{k}"));
        }
        return Ok(v);
    }

    if w.len() <= 3
        && let Some(o) = ort_in(frage, false)
    {
        return Ok(json!({ "aktion": "seite", "ziel": o }));
    }
    Ok(json!({ "aktion": "suchen", "text": frage }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn woerter_trennen_und_muster() {
        assert_eq!(
            zusammengesetzte_trennen("Zeig mir die Tankkosten"),
            "Zeig mir die Tank kosten"
        );
        assert_eq!(zusammengesetzte_trennen("Kosten"), "Kosten");
        assert_eq!(
            muster_in("Ordne alle Lidl-Buchungen Lebensmittel zu").as_deref(),
            Some("Lidl")
        );
        assert_eq!(
            muster_in("Ordne Buchungen vom Wochenmarkt Lebensmittel zu").as_deref(),
            Some("Wochenmarkt")
        );
        assert_eq!(
            muster_in("Ordne alle Wochenmarkt Buchungen zu").as_deref(),
            Some("Wochenmarkt")
        );
    }
}
