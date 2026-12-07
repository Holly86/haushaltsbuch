//! Vorschau-Daten von AP3: Buchungsliste (vorbereitete Filter), Seitenpanels, Kategorien und Regeln.
//! Gelesen in app/src/vorschau/buchungen.ts.
//!
//! Die Vorschau hat keinen Rechenkern. Deshalb liegen hier fertige Ansichten für den aktuellen
//! Monat mit je einem Filter (Konto, Kategorie, Person) und für den Vormonat ohne Filter.

use crate::datum::Tag;
use crate::kategorien::{liste, verwaltung};
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

/// „Monat|Konto|Kategorie|Person“, mit Herkunftsfilter dahinter „|h=ki“.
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
    // Schritt 8 · S: Schlagwort und „ohne Planposten“.
    if !a.schlagwort.is_empty() {
        s.push_str(&format!("|s={}", a.schlagwort));
    }
    if !a.plan.is_empty() {
        s.push_str(&format!("|p={}", a.plan));
    }
    // Schritt 9 · G: Erstattung und weitere Seiten (ab Seite 2).
    if !a.erstattung.is_empty() {
        s.push_str(&format!("|e={}", a.erstattung));
    }
    if let Some(n) = a.seite.filter(|n| *n > 1) {
        s.push_str(&format!("|seite={n}"));
    }
    s
}

/// Vorbereitete Antworten „wie ein lokales Modell“ für „Vorschlag der KI“ (Schritt 8 · S), je
/// (Tag, Gegenpartei). Der Kern liest sie wie eine echte Antwort.
const KI_SCHLAGWORT: &[(&str, &str, &str)] = &[
    (
        "2026-10-24",
        "Wochenmarkt",
        "Wochenmarkt ist Alltag, nichts Besonderes. {\"schlagwoerter\": []}",
    ),
    (
        "2026-11-14",
        "Kino und Essen",
        "<think>Kino und Essen Mitte November … vorhandenes Schlagwort passt.</think>\n```json\n{\"schlagwoerter\": [\"geburtstag lena\"]}\n```",
    ),
    (
        "2026-11-20",
        "Spielwaren Beispiel",
        "Vorschlag: {\"schlagwoerter\": [\"Weihnachten 2026\", \"Geschenke, Familie\"]} – ich hoffe, das hilft.",
    ),
];

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let basis = liste::ansicht(h, heute, &liste::Anfrage::default())?;
    let mut anfragen = Vec::new();
    for monat in basis.monate.iter().take(2) {
        anfragen.push(liste::Anfrage {
            monat: Some(monat.wert.clone()),
            ..Default::default()
        });
        // Schritt 9 · G: weitere Seiten des ungefilterten Monats (der November hat mehr als 50).
        let seiten = liste::ansicht(
            h,
            heute,
            &liste::Anfrage {
                monat: Some(monat.wert.clone()),
                ..Default::default()
            },
        )?
        .seiten;
        for seite in 2..=seiten {
            anfragen.push(liste::Anfrage {
                monat: Some(monat.wert.clone()),
                seite: Some(seite),
                ..Default::default()
            });
        }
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
    // Schritt 8 · S: je Schlagwort (beide Monate) und „ohne Planposten“ (beide Monate).
    for monat in basis.monate.iter().take(2) {
        for sw in basis.schlagwoerter.iter().filter(|p| !p.wert.is_empty()) {
            anfragen.push(liste::Anfrage {
                monat: Some(monat.wert.clone()),
                schlagwort: sw.wert.clone(),
                ..Default::default()
            });
        }
        anfragen.push(liste::Anfrage {
            monat: Some(monat.wert.clone()),
            plan: "ohne".into(),
            ..Default::default()
        });
    }
    // Schritt 9 · G: „erstattet“ und „Gutschrift ohne Kauf“ (aktueller Monat).
    for e in basis.erstattungen.iter().filter(|p| !p.wert.is_empty()) {
        anfragen.push(liste::Anfrage {
            erstattung: e.wert.clone(),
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
    let mut csv = Map::new();
    let mut ids = Vec::new();
    for a in &anfragen {
        csv.insert(
            schluessel(a),
            serde_json::to_value(crate::auswertung::export::buchungen_csv(h, heute, a)?)?,
        );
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
    // Schritt 8 · S: „Vorschlag der KI“ – ohne KI der Satz des Kerns, mit `?ki=1` vorbereitete
    // Antworten (gelesen vom Kern), sonst „nichts gefunden“.
    let mut ki_schlagwort = Map::new();
    for (tag, gegenpartei, roh) in KI_SCHLAGWORT {
        let id: Option<i64> = h
            .conn
            .query_row(
                "SELECT id FROM umsatz WHERE datum = ?1 AND gegenpartei = ?2 ORDER BY id LIMIT 1",
                rusqlite::params![tag, gegenpartei],
                |r| r.get(0),
            )
            .ok();
        if let Some(id) = id {
            ki_schlagwort.insert(
                id.to_string(),
                serde_json::to_value(crate::schlagwoerter::vorschlag_aus_text(h, id, roh)?)?,
            );
        }
    }
    let ki_aus = crate::schlagwoerter::ki_vorschlagen(h, heute, 1)?;
    let ki_nichts = crate::schlagwoerter::vorschlag_aus_text(h, 1, "{\"schlagwoerter\": []}")?;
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
            "csv": csv,
            "ki_schlagwort": ki_schlagwort,
            "ki_schlagwort_aus": ki_aus,
            "ki_schlagwort_nichts": ki_nichts,
        }),
    );
    Ok(alle)
}
