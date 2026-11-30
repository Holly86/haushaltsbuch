//! Vorschau-Daten von AP5: Monatsblatt, Planposten, Buchungen je Zeile und die Liquiditätsvorschau.

use crate::datum::Tag;
use crate::plan::blatt;
use crate::plan::kalender::Monat;
use crate::prognose;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut blaetter = Map::new();
    let mut buchungen = Map::new();
    let mut posten = Map::new();
    // Zwei Monate zurück bis zwei Monate voraus – genug zum Blättern in der Vorschau.
    for n in -2..=2 {
        let monat = Monat::von(heute).plus(n);
        let b = blatt::monatsblatt(h, monat, heute)?;
        for zeile in b.gruppen.iter().flat_map(|g| &g.zeilen) {
            buchungen.insert(
                format!("{}:{}", zeile.posten_id, monat.text()),
                serde_json::to_value(blatt::buchungen(h, zeile.posten_id, monat, heute)?)?,
            );
            posten.insert(
                format!("{}:{}", zeile.posten_id, monat.text()),
                serde_json::to_value(blatt::posten_angaben(h, zeile.posten_id, monat)?)?,
            );
        }
        blaetter.insert(monat.text(), serde_json::to_value(b)?);
    }
    let mut alle = Map::new();
    alle.insert(
        "plan".into(),
        json!({
            "aktuell": Monat::von(heute).text(),
            "blaetter": blaetter,
            "buchungen": buchungen,
            "posten": posten,
        }),
    );
    alle.insert(
        "vorschau_ansicht".into(),
        serde_json::to_value(prognose::ansicht::liquiditaet(h, heute)?)?,
    );
    Ok(alle)
}
