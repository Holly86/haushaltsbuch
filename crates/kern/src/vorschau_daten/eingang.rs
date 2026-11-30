//! Vorschau-Daten von AP2: die Ansicht „Eingang“ des Beispielhaushalts.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, _heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut eintraege = Map::new();
    eintraege.insert(
        "eingang".into(),
        serde_json::to_value(crate::eingang::ansicht(h)?)?,
    );
    Ok(eintraege)
}
