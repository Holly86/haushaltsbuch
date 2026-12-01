//! Vorschau-Daten von P3: Liste der Verträge, Einzelheiten je Vertrag und die Entwürfe der Schreiben.
//! Schritt 4 (T2): Vergleich, Maßnahmen und eine vorbereitete gemeinsame Rechnung (Sondertilgung des
//! Kredits und Jahreszahlung der Hausratversicherung mit ihren Vorbelegungen).

use crate::datum::Tag;
use crate::vertraege::{self, ansicht, briefe, massnahmen, vergleich};
use crate::waechter;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let liste = ansicht::uebersicht(h, heute)?;
    let mut details = Map::new();
    let mut kuendigungen = Map::new();
    for v in vertraege::alle(h)? {
        details.insert(
            v.id.to_string(),
            serde_json::to_value(ansicht::detail(h, v.id, None, None, heute)?)?,
        );
        kuendigungen.insert(
            v.id.to_string(),
            serde_json::to_value(briefe::kuendigung(h, &v, heute)?)?,
        );
    }
    let mut schreiben = Map::new();
    for w in waechter::hinweise(h)? {
        schreiben.insert(
            w.id.to_string(),
            serde_json::to_value(briefe::zum_hinweis(h, &w, heute)?)?,
        );
    }
    let massnahmen_ansicht = massnahmen::ansicht(h, heute)?;
    // Die Vorschau kann nicht rechnen: Eine Auswahl ist fertig gerechnet hinterlegt.
    let wahl: Vec<massnahmen::MassnahmeEingabe> = massnahmen_ansicht
        .moeglich
        .iter()
        .filter(|m| {
            m.kennung.starts_with("sondertilgung:")
                || m.titel == "Jahreszahlung Hausrat und Haftpflicht"
        })
        .map(|m| m.eingabe.clone())
        .collect();
    let gerechnet = if wahl.is_empty() {
        Value::Null
    } else {
        json!({
            "eingaben": wahl,
            "ergebnis": massnahmen::rechnen(h, &wahl, heute)?,
        })
    };
    let mut alle = Map::new();
    alle.insert(
        "vertraege".into(),
        json!({
            "ansicht": liste,
            "details": details,
            "kuendigungen": kuendigungen,
            "schreiben": schreiben,
            "vergleich": vergleich::ansicht(h, heute)?,
            "massnahmen": massnahmen_ansicht,
            "massnahmen_gerechnet": gerechnet,
        }),
    );
    Ok(alle)
}
