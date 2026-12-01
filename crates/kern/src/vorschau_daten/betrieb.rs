//! Vorschau-Daten von S2 · Betriebe, EÜR und Übergabe an WISO.
//!
//! - `betriebe`: je „<Betrieb>:<Jahr>“ die Ansicht des Reiters Betriebe; `betriebe_start` nennt den
//!   Schlüssel, der ohne Wahl gilt.
//! - `betrieb_suche`: je „<Betrieb>:<Jahr>“ die Buchungen, die sich zuordnen lassen (ohne Suchtext).
//! - `uebergabe`: je Jahr die Ansicht des Reiters „Übergabe an WISO“.

use crate::betrieb::{self, ansicht};
use crate::datum::Tag;
use crate::{Ergebnis, Haushalt, uebergabe};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut e = Map::new();
    let mut sichten = Map::new();
    let mut suche = Map::new();
    let mut start = Value::Null;
    for b in betrieb::alle(h)?.into_iter().filter(|b| b.aktiv) {
        for jahr in ansicht::jahre(h, &b, heute)? {
            let schluessel = format!("{}:{jahr}", b.id);
            if start.is_null() {
                start = Value::String(schluessel.clone());
            }
            sichten.insert(
                schluessel.clone(),
                serde_json::to_value(ansicht::betriebe(h, heute, Some(b.id), Some(jahr))?)?,
            );
            suche.insert(
                schluessel,
                serde_json::to_value(ansicht::buchungen_suchen(h, b.id, jahr, "")?)?,
            );
        }
    }
    e.insert("betriebe".into(), Value::Object(sichten));
    e.insert("betriebe_start".into(), start);
    e.insert("betrieb_suche".into(), Value::Object(suche));
    let mut jahre = Map::new();
    let erste = uebergabe::ansicht(h, None, heute)?;
    for j in &erste.jahre {
        jahre.insert(
            j.jahr.to_string(),
            serde_json::to_value(uebergabe::ansicht(h, Some(j.jahr), heute)?)?,
        );
    }
    e.insert("uebergabe".into(), Value::Object(jahre));
    Ok(e)
}
