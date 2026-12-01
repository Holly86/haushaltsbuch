//! Vorschau-Daten von S5 · Nebenkosten und KI-Aktionen: Übersicht, Einzelheiten und Entwurf des
//! Einwands je Abrechnung des Beispielhaushalts.

use crate::datum::Tag;
use crate::nebenkosten::{self, ansicht};
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut details = Map::new();
    let mut widerspruch = Map::new();
    for a in nebenkosten::alle(h)? {
        details.insert(
            a.id.to_string(),
            serde_json::to_value(ansicht::details(h, a.id, heute)?)?,
        );
        widerspruch.insert(
            a.id.to_string(),
            serde_json::to_value(nebenkosten::widerspruch(h, a.id, heute)?)?,
        );
    }
    let mut m = Map::new();
    m.insert(
        "nebenkosten".into(),
        json!({
            "uebersicht": ansicht::uebersicht(h, heute)?,
            "details": details,
            "widerspruch": widerspruch,
        }),
    );
    Ok(m)
}
