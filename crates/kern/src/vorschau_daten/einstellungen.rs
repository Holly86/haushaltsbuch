//! Vorschau-Daten von T1 · Einstellungen: Reiter Berechnung und Haushalt.

use crate::datum::Tag;
use crate::einstellungen::{haushalt, seite};
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, _heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    m.insert(
        "einstellungen_berechnung".into(),
        serde_json::to_value(seite::berechnung(h)?)?,
    );
    m.insert(
        "einstellungen_haushalt".into(),
        serde_json::to_value(haushalt::ansicht(h)?)?,
    );
    Ok(m)
}
