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
    // T3: Kostenschätzung für „Zeitraum kategorisieren“, wie sie mit eingeschalteter KI aussieht.
    m.insert(
        "ki_zeitraum_bereit".into(),
        serde_json::to_value(mit_ki_bereit(h, || {
            ki::zeitraum_schaetzen(h, heute, None, None, true)
        })?)?,
    );
    Ok(m)
}

/// Rechnet etwas so, als wäre die KI eingeschaltet (ein Dienst auf diesem PC braucht keinen
/// Schlüssel) – nur für die Vorschau. Danach ist alles wie vorher; gesendet wird nichts.
fn mit_ki_bereit<T>(h: &Haushalt, f: impl FnOnce() -> Ergebnis<T>) -> Ergebnis<T> {
    const WERTE: [(&str, &str); 3] = [
        ("ki.aktiv", "ja"),
        ("ki.modell", "beispielmodell"),
        ("ki.adresse", "http://localhost:11434/v1"),
    ];
    let mut vorher = Vec::new();
    for (schluessel, wert) in WERTE {
        let alt: Option<String> = h
            .conn
            .query_row(
                "SELECT wert FROM einstellung WHERE schluessel = ?1",
                [schluessel],
                |r| r.get(0),
            )
            .ok();
        vorher.push((schluessel, alt));
        h.conn.execute(
            "INSERT INTO einstellung(schluessel, wert, geheim) VALUES (?1, ?2, 0)
             ON CONFLICT(schluessel) DO UPDATE SET wert = excluded.wert",
            [schluessel, wert],
        )?;
    }
    let ergebnis = f();
    for (schluessel, alt) in vorher {
        match alt {
            Some(w) => h.conn.execute(
                "UPDATE einstellung SET wert = ?2 WHERE schluessel = ?1",
                [schluessel, w.as_str()],
            )?,
            None => h.conn.execute(
                "DELETE FROM einstellung WHERE schluessel = ?1",
                [schluessel],
            )?,
        };
    }
    ergebnis
}
