//! Vorschau-Daten von P3: Liste der Verträge, Einzelheiten je Vertrag und die Entwürfe der Schreiben.
//! Schritt 4 (T2): Vergleich, Maßnahmen und eine vorbereitete gemeinsame Rechnung (Sondertilgung des
//! Kredits und Jahreszahlung der Hausratversicherung mit ihren Vorbelegungen).

use crate::datum::Tag;
use crate::vertraege::{self, ansicht, briefe, massnahmen, vergleich, zinsstatistik};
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
    // U4: Die Vorschau kann auch „Wirkung messen“ einer Sondertilgung nicht rechnen: Eine Zeile für
    // 2.000,00 € Sondertilgung des ersten Kredits ist fertig gerechnet hinterlegt (nicht gespeichert).
    let kredit_vorschau = match massnahmen_ansicht.kredite.first() {
        Some(k) => serde_json::to_value(massnahmen::umgesetzt_vorschau(
            h,
            &massnahmen::UmgesetztEingabe {
                name: format!("Sondertilgung {}", k.name),
                vertrag_id: Some(k.id),
                umgesetzt_am: "01.11.2026".into(),
                art: "sondertilgung".into(),
                sondertilgung: "2.000,00".into(),
                ..massnahmen_ansicht.neu_umgesetzt.clone()
            },
            heute,
        )?)?,
        None => Value::Null,
    };
    // Schritt 9 · K: „Marktzinsen abrufen“ in der Vorschau – dieselben festen Beispielwerte, die der
    // Beispielhaushalt schon hat. Nur gerechnet, nicht gespeichert (der Schritt wird zurückgenommen).
    let bundesbank_bericht = {
        let schritt = h.schritt()?;
        let bericht = zinsstatistik::abrufen(
            &crate::hintergrund::Direkt(h),
            &crate::hintergrund::Still,
            &zinsstatistik::BeispielNetz,
            heute,
            true,
        )?;
        schritt.rollback()?;
        bericht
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
            "massnahme_kredit_vorschau": kredit_vorschau,
            "bundesbank_bericht": bundesbank_bericht,
        }),
    );
    Ok(alle)
}
