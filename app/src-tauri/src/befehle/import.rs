//! Befehle von AP1 (siehe docs/PLAN-SCHRITT-1.md). Vertrag: app/src/vertrag/import.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//!
//! Spalten eines unbekannten CSV-Exports zuordnen. Das Dokument liegt schon im Eingang (AP2).

use kern::import::{self, ImportErgebnis, Spaltenprobe, Spaltenvorschlag, Zuordnung};
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Vorschlag, welche Spalte was enthält, mit Probe der ersten Zeilen.
#[tauri::command]
pub async fn import_spalten_vorschlag(
    programm: State<'_, Programm>,
    dokument_id: i64,
) -> Antwort<Spaltenvorschlag> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(import::spalten_vorschlag(&offen.haushalt, dokument_id)?)
}

/// Liest die ersten Zeilen mit einer geänderten Zuordnung.
#[tauri::command]
pub async fn import_spalten_probe(
    programm: State<'_, Programm>,
    dokument_id: i64,
    zuordnung: Zuordnung,
) -> Antwort<Spaltenprobe> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(import::spalten_probe(
        &offen.haushalt,
        dokument_id,
        &zuordnung,
    )?)
}

/// Merkt die Zuordnung für diese Kopfzeile und liest das Dokument ein.
#[tauri::command]
pub async fn import_spalten_bestaetigen(
    programm: State<'_, Programm>,
    dokument_id: i64,
    zuordnung: Zuordnung,
) -> Antwort<ImportErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(import::spalten_bestaetigen(
        &offen.haushalt,
        dokument_id,
        &zuordnung,
    )?)
}
