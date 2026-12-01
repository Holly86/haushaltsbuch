//! Vorschau-Daten von P4: Besitz (Gegenstände, Seitenpanels, Mängel-Entwürfe, Belege),
//! Energie und ein Suchverzeichnis für die Suche im Browser.
//! U2: „Foto ablesen“ wird mit dem erfundenen Beispielfoto durchgespielt und danach
//! zurückgenommen – der Beispielhaushalt bleibt, wie er ist.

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
    e.insert("energie_foto".into(), zaehlerfoto(h, heute)?);
    e.insert(
        "suche_index".into(),
        serde_json::to_value(suche::vorschau_index(h)?)?,
    );
    Ok(e)
}

/// Erfundenes Beispielfoto eines Stromzählers (Aufnahmedatum 30.11.2026 08:15).
const BEISPIELFOTO: &[u8] = include_bytes!("../energie/beispiel-zaehlerfoto.jpg");

/// So liest die Texterkennung ein Zählwerk mit einzelnen Ziffern: Wo das Komma sitzt, ist offen;
/// die Plausibilität entscheidet (43.935,5 kWh statt 439.355 kWh).
const TEXT_EINDEUTIG: &str = "Beispielzähler · Stromzähler\nZähler-Nr. 1ESY 0012 3456\n0 4 3 9 3 5 5 kWh\n10000 Imp/kWh 230 V 50 Hz\nErfundenes Beispielfoto";
/// Zwei mögliche Stände ohne Einheit: Rückfrage.
const TEXT_UNKLAR: &str = "Zähler-Nr. 1ESY 0012 3456\n043935 5\n043941 0";

/// „Foto ablesen“ beim Stromzähler, einmal eindeutig, einmal mit Rückfrage. Beides läuft in einem
/// Schritt, der danach zurückgenommen wird.
fn zaehlerfoto(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    use time::macros::datetime;
    let Some(strom) = energie::zaehler_liste(h)?.first().map(|z| z.id) else {
        return Ok(Value::Null);
    };
    let zeit = datetime!(2026-11-30 17:40 UTC);
    let mut daten = Map::new();
    {
        let schritt = h.schritt()?;
        let mut foto = BEISPIELFOTO.to_vec();
        foto.push(0); // andere Datei als unten
        let ergebnis = energie::foto_ablesen(
            h,
            strom,
            &foto,
            "Zählerfoto Strom.jpg",
            zeit,
            Some(TEXT_UNKLAR),
        )?;
        let rueckfrage = ergebnis.rueckfrage.clone();
        daten.insert("rueckfrage".into(), serde_json::to_value(&ergebnis)?);
        // Je Antwort, was danach im Panel steht (jede für sich durchgespielt und zurückgenommen).
        let mut nachher = Map::new();
        for a in rueckfrage.iter().flat_map(|r| r.antworten.iter()) {
            let versuch = h.schritt()?;
            let aufgabe = rueckfrage
                .as_ref()
                .map(|r| r.aufgabe_id)
                .unwrap_or_default();
            let e = energie::foto_antworten(h, aufgabe, &a.kennung)?;
            nachher.insert(a.kennung.clone(), serde_json::to_value(e)?);
            versuch.rollback()?;
        }
        daten.insert("nach_antwort".into(), Value::Object(nachher));
        // Die erste Antwort (43.935,5 kWh) trägt denselben Stand ein wie das eindeutige Foto unten.
        if let Some(a) = rueckfrage.iter().flat_map(|r| r.antworten.first()).next() {
            daten.insert(
                "antwort_wie_eindeutig".into(),
                Value::String(a.kennung.clone()),
            );
        }
        schritt.rollback()?;
    }
    {
        let schritt = h.schritt()?;
        let ergebnis = energie::foto_ablesen(
            h,
            strom,
            BEISPIELFOTO,
            "Zählerfoto Strom.jpg",
            zeit,
            Some(TEXT_EINDEUTIG),
        )?;
        let mut fotos = Map::new();
        fotos.insert(
            ergebnis.dokument_id.to_string(),
            serde_json::to_value(energie::foto_ansicht(h, ergebnis.dokument_id)?)?,
        );
        daten.insert("eindeutig".into(), serde_json::to_value(&ergebnis)?);
        daten.insert(
            "ansicht".into(),
            serde_json::to_value(energie::ansicht(h, heute)?)?,
        );
        daten.insert("fotos".into(), Value::Object(fotos));
        schritt.rollback()?;
    }
    Ok(Value::Object(daten))
}
