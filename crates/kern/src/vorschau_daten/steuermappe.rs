//! Vorschau-Daten von S1 · Steuermappe: je Person und Jahr die fertige Ansicht
//! (`steuermappe` → „<person>:<jahr>“, Start ohne Wahl in `steuermappe_start`) und je Fall das
//! Seitenpanel (`steuermappe_faelle` → Id).

use crate::datum::Tag;
use crate::steuermappe::{self, ansicht};
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut mappen = Map::new();
    let mut faelle = Map::new();
    for p in steuermappe::personen(h)? {
        let erste = ansicht::steuermappe(h, Some(p.id), None, None, heute)?;
        for jahr in erste.jahre.clone() {
            let a = ansicht::steuermappe(h, Some(p.id), Some(jahr), None, heute)?;
            for f in &a.faelle {
                faelle.insert(
                    f.id.to_string(),
                    serde_json::to_value(ansicht::fall(h, f.id)?)?,
                );
            }
            mappen.insert(format!("{}:{jahr}", p.id), serde_json::to_value(a)?);
        }
    }
    let start = ansicht::steuermappe(h, None, None, None, heute)?;
    let mut e = Map::new();
    e.insert(
        "steuermappe_start".into(),
        Value::String(format!("{}:{}", start.person_id, start.jahr)),
    );
    e.insert("steuermappe".into(), Value::Object(mappen));
    e.insert("steuermappe_faelle".into(), Value::Object(faelle));
    Ok(e)
}
