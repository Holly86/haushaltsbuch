//! Vorschau-Daten von P4: Besitz (Gegenstände, Seitenpanels, Mängel-Entwürfe, Belege),
//! Energie und ein Suchverzeichnis für die Suche im Browser.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt, besitz, energie, suche};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut e = Map::new();
    e.insert(
        "besitz".into(),
        serde_json::to_value(besitz::ansicht::besitz(h, heute)?)?,
    );
    let mut details = Map::new();
    let mut maengel = Map::new();
    for k in besitz::kaeufe(h)? {
        details.insert(
            k.id.to_string(),
            serde_json::to_value(besitz::ansicht::gegenstand(h, k.id, heute)?)?,
        );
        maengel.insert(
            k.id.to_string(),
            serde_json::to_value(besitz::maengel_schreiben(h, k.id, "", heute)?)?,
        );
    }
    e.insert("besitz_gegenstaende".into(), Value::Object(details));
    e.insert("besitz_maengel".into(), Value::Object(maengel));
    let belege = besitz::ansicht::belege(h, &Default::default())?;
    let mut beleg_details = Map::new();
    for b in &belege.belege {
        beleg_details.insert(
            b.id.to_string(),
            serde_json::to_value(besitz::ansicht::beleg(h, b.id)?)?,
        );
    }
    e.insert("besitz_belege".into(), serde_json::to_value(belege)?);
    e.insert("besitz_beleg".into(), Value::Object(beleg_details));
    e.insert(
        "energie".into(),
        serde_json::to_value(energie::ansicht(h, heute)?)?,
    );
    e.insert(
        "suche_index".into(),
        serde_json::to_value(suche::vorschau_index(h)?)?,
    );
    Ok(e)
}
