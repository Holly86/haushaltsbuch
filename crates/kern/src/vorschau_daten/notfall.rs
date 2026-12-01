//! Vorschau-Daten von T5 · Notfallfassung.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value};

pub(super) fn eintraege(_h: &Haushalt, _heute: Tag) -> Ergebnis<Map<String, Value>> {
    Ok(Map::new())
}
