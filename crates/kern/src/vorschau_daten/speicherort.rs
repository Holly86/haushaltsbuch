//! Vorschau-Daten von R2 · Speicherort.
//!
//! Erfundene Windows-Pfade, damit die Vorschau im Browser die Hinweise zeigen kann: Haushaltsdatei
//! im dienstlichen OneDrive (`?ort=onedrive`) und der Vorschlag beim ersten Start, wenn
//! „Dokumente“ in OneDrive liegt (`?zustand=neu&ort=onedrive`). Die Sätze kommen aus
//! `crate::speicherort`; auf Dateien wird nicht zugegriffen.

use crate::datum::Tag;
use crate::speicherort::{self, Herkunft};
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};
use std::path::Path;

const BENUTZER: &str = "C:\\Users\\Beispiel";
const ONEDRIVE_DOKUMENTE: &str = "C:\\Users\\Beispiel\\OneDrive - Beispiel GmbH\\Dokumente";

/// Ordner eines Windows-Pfads (auch, wenn die Vorschau-Daten nicht unter Windows entstehen).
fn ordner(pfad: &str) -> String {
    pfad.rsplit_once('\\')
        .map(|(o, _)| o.to_string())
        .unwrap_or_default()
}

pub(super) fn eintraege(_h: &Haushalt, _heute: Tag) -> Ergebnis<Map<String, Value>> {
    let im_onedrive = format!("{ONEDRIVE_DOKUMENTE}\\Haushaltsbuch\\haushalt.hhb");
    let vorschlag =
        speicherort::vorschlagen(Some(Path::new(ONEDRIVE_DOKUMENTE)), Path::new(BENUTZER));
    // Unter Linux trennt `join` mit „/“: für die Anzeige auf Windows-Schreibweise bringen.
    let vorschlag_datei = vorschlag.datei.display().to_string().replace('/', "\\");
    let mut m = Map::new();
    m.insert(
        "speicherort".into(),
        json!({
            "onedrive": {
                "speicherort": im_onedrive,
                "ordner": ordner(&im_onedrive),
                "ort_hinweis": speicherort::hinweis(Path::new(&im_onedrive), Herkunft::Bisher),
            },
            "vorschlag": {
                "speicherort": vorschlag_datei,
                "ordner": ordner(&vorschlag_datei),
                "ort_vorschlag": vorschlag.grund,
            },
        }),
    );
    Ok(m)
}
