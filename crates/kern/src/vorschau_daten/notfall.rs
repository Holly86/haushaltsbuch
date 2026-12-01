//! Vorschau-Daten von T5 · Notfallfassung.
//!
//! - `notfall`: Abschnitte „Ansichtsfassung“ und „Programmversion und Neuigkeiten“.
//! - `notfall_beispiel_html`: eine fertige Ansichtsfassung des Beispielhaushalts (Passphrase
//!   des Beispiels). Die Oberflächentests öffnen sie im Browser und entschlüsseln sie dort.
//!   Damit die Datei bei jedem Erzeugen gleich aussieht, sind Salz und Nonce hier fest.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt, beispiel, notfall};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let mut a = notfall::ansicht(h)?;
    a.letzte = Some("30.11.2026 um 03:00 · Haushaltsbuch-Ansicht.html".into());
    m.insert("notfall".into(), serde_json::to_value(a)?);
    let s = notfall::schnappschuss::erstellen(h, heute)?;
    m.insert(
        "notfall_beispiel_html".into(),
        Value::String(notfall::html_fest(&s, beispiel::PASSPHRASE)?),
    );
    Ok(m)
}
