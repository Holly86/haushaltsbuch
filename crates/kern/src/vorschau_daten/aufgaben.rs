//! Vorschau-Daten von AP4: „Zu erledigen“, Dialog „+ Neu“, Einstellungen › Konten und Banken.
//! Gelesen in app/src/vorschau/aufgaben.ts.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt, erfassen};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    m.insert(
        "zu_erledigen".into(),
        serde_json::to_value(erfassen::zu_erledigen(h, heute)?)?,
    );
    m.insert(
        "neu".into(),
        serde_json::to_value(erfassen::neu_ansicht(h, heute)?)?,
    );
    m.insert(
        "konten_verwaltung".into(),
        serde_json::to_value(erfassen::konten_verwaltung(h, heute)?)?,
    );
    // Schritt 7 · B
    m.insert(
        "bankzeichen".into(),
        serde_json::to_value(erfassen::bankzeichen_ansicht(h)?)?,
    );
    Ok(m)
}
