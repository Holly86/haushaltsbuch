//! Vorschau-Daten von AP3: Buchungsliste (vorbereitete Filter), Seitenpanels, Kategorien und Regeln.
//! Gelesen in app/src/vorschau/buchungen.ts.
//!
//! Die Vorschau hat keinen Rechenkern. Deshalb liegen hier fertige Ansichten für den aktuellen
//! Monat mit je einem Filter (Konto, Kategorie, Person) und für den Vormonat ohne Filter.

use crate::datum::Tag;
use crate::kategorien::{liste, verwaltung};
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

/// „Monat|Konto|Kategorie|Person“, mit Herkunftsfilter dahinter „|h=ki“ (Review 3).
fn schluessel(a: &liste::Anfrage) -> String {
    let mut s = format!(
        "{}|{}|{}|{}",
        a.monat.as_deref().unwrap_or_default(),
        a.konto.map(|k| k.to_string()).unwrap_or_default(),
        a.kategorie,
        a.person
    );
    if !a.herkunft.is_empty() {
        s.push_str(&format!("|h={}", a.herkunft));
    }
    s
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let basis = liste::ansicht(h, heute, &liste::Anfrage::default())?;
    let mut anfragen = Vec::new();
    for monat in basis.monate.iter().take(2) {
        anfragen.push(liste::Anfrage {
            monat: Some(monat.wert.clone()),
            ..Default::default()
        });
    }
    let aktuell = || liste::Anfrage {
        monat: Some(basis.monat.clone()),
        ..Default::default()
    };
    for k in basis.konten.iter().filter(|k| !k.wert.is_empty()) {
        anfragen.push(liste::Anfrage {
            konto: k.wert.parse().ok(),
            ..aktuell()
        });
    }
    for s in &basis.kategorie_summen {
        anfragen.push(liste::Anfrage {
            kategorie: s.wert.clone(),
            ..aktuell()
        });
    }
    for herkunft in basis.herkuenfte.iter().filter(|p| !p.wert.is_empty()) {
        anfragen.push(liste::Anfrage {
            herkunft: herkunft.wert.clone(),
            ..aktuell()
        });
    }
    for p in basis.personen.iter().filter(|p| !p.wert.is_empty()) {
        anfragen.push(liste::Anfrage {
            person: p.wert.clone(),
            ..aktuell()
        });
    }

    let mut ansichten = Map::new();
    let mut ids = Vec::new();
    for a in &anfragen {
        let mut v = serde_json::to_value(liste::ansicht(h, heute, a)?)?;
        if let Some(zeilen) = v.get("zeilen").and_then(Value::as_array) {
            ids.extend(
                zeilen
                    .iter()
                    .filter_map(|z| z.get("id").and_then(Value::as_i64)),
            );
        }
        // Die Auswahllisten sind überall gleich und stehen nur einmal in der Datei.
        if let Some(o) = v.as_object_mut() {
            o.remove("kategorien");
        }
        ansichten.insert(schluessel(a), v);
    }
    ids.sort_unstable();
    ids.dedup();
    let mut details = Map::new();
    for id in ids {
        let mut v = serde_json::to_value(liste::detail(h, id)?)?;
        if let Some(o) = v.as_object_mut() {
            o.remove("kategorien");
            o.remove("personen");
        }
        details.insert(id.to_string(), v);
    }
    let muster = liste::detail(h, 1)?;
    let mut alle = Map::new();
    alle.insert(
        "buchungen".into(),
        json!({
            "standard": basis.monat,
            "ansichten": ansichten,
            "details": details,
            "kategorie_filter": basis.kategorien,
            "kategorie_auswahl": muster.kategorien,
            "personen_auswahl": muster.personen,
            "verwaltung": verwaltung::ansicht(h)?,
        }),
    );
    Ok(alle)
}
