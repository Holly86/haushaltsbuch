//! Vorschau-Daten von T1 · Einstellungen: Reiter Berechnung und Haushalt.

use crate::datum::Tag;
use crate::einstellungen::orte::{self, Ort};
use crate::einstellungen::{DEFINITIONEN, haushalt, seite};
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
    // U4: Einstellungen an ihrem eigenen Ort, Schlüssel „ort|schluessel“ (ohne Geheimnisse).
    let mut am_ort = Map::new();
    for d in DEFINITIONEN.iter().filter(|d| !d.geheim) {
        let ort = orte::ort(d.schluessel);
        if matches!(ort, Ort::Berechnung(_) | Ort::Paperless) {
            continue;
        }
        am_ort.insert(
            format!("{}|{}", ort.kennung(), d.schluessel),
            serde_json::to_value(seite::am_ort(h, ort.kennung(), d.schluessel)?)?,
        );
    }
    m.insert("einstellungen_am_ort".into(), Value::Object(am_ort));
    // Schritt 10 · A: Verzeichnis der Hinweise (Schlüssel → Klartext) und je Modul, was es
    // ausblendet – samt den Aufgaben des Beispielhaushalts, die dazu gehören. Die Vorschau
    // spielt Ein- und Ausblenden damit nach, ohne eigene Regeln.
    let verzeichnis: Map<String, Value> = crate::hinweise::VERZEICHNIS
        .iter()
        .map(|x| {
            (
                x.schluessel.to_string(),
                Value::String(format!("{}: {}", x.ort, x.thema)),
            )
        })
        .collect();
    m.insert("hinweise_verzeichnis".into(), Value::Object(verzeichnis));
    let offene = crate::aufgaben::offene(h)?;
    let mut module = Map::new();
    for modul in crate::module::MODULE {
        let ids: Vec<i64> = offene
            .iter()
            .filter(|a| crate::module::von_aufgabe(&a.art) == Some(modul.kennung))
            .map(|a| a.id)
            .collect();
        module.insert(
            modul.kennung.into(),
            serde_json::json!({
                "unterseiten": modul.unterseiten,
                "neu": modul.neu,
                "abschnitte": modul.abschnitte,
                "aufgaben": ids,
            }),
        );
    }
    m.insert("module_vorschau".into(), Value::Object(module));
    Ok(m)
}
