//! Vorschau-Daten von S2 · Betriebe, EÜR und Übergabe an WISO.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value};

pub(super) fn eintraege(_h: &Haushalt, _heute: Tag) -> Ergebnis<Map<String, Value>> {
    Ok(Map::new())
}
