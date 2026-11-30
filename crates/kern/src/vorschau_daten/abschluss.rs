//! Vorschau-Daten von P2: die Seite Geld › Monatsabschluss für jeden Monat des Beispielhaushalts.

use crate::abschluss::{self, ansicht};
use crate::datum::Tag;
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let standard = ansicht::standard_monat(h, heute)?;
    let mut monate = Map::new();
    if let Some(erster) = abschluss::stand::erster_monat(h)? {
        let mut m = erster;
        while m <= Monat::von(heute) {
            monate.insert(
                m.text(),
                serde_json::to_value(abschluss::ansicht(h, Some(m), heute)?)?,
            );
            m = m.plus(1);
        }
    }
    let mut alle = Map::new();
    alle.insert(
        "abschluss".into(),
        json!({ "standard": standard.text(), "monate": monate }),
    );
    Ok(alle)
}
