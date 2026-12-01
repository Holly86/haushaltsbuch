//! Vorschau-Daten von P5: die Seite „KI und Automatik“ des Beispielhaushalts.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt, ki};
use serde_json::{Map, Value, json};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let mut ansicht = ki::ansicht(h, heute)?;
    // Die Bilder entstehen unter Linux; im Programm (Windows) steht hier der Satz der Texterkennung von Windows.
    ansicht.texterkennung = ki::texterkennung::Verfuegbarkeit {
        verfuegbar: true,
        text: "Scans und Fotos werden auf diesem PC mit der Texterkennung von Windows gelesen (Deutsch).".into(),
    };
    m.insert("ki_ansicht".into(), serde_json::to_value(&ansicht)?);
    // Probe mit einem Text, den das Ersetzen nicht fassen kann (IBAN mit Punkten).
    m.insert(
        "ki_probe_unsicher".into(),
        json!(ki::schwaerzen_probe(
            h,
            "Abbuchung von DE00.2505.0180.0000.1111.01"
        )?),
    );
    // S5: Ergebnis von „Offenes mit der KI vorbereiten“ im Beispiel (KI aus).
    m.insert(
        "ki_vorbereitet".into(),
        serde_json::to_value(ki::offenes_vorbereiten(h, heute)?)?,
    );
    Ok(m)
}
