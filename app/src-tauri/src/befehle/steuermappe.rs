//! Befehle von S1 · Steuermappe (siehe docs/PLAN-SCHRITT-3.md). Vertrag: app/src/vertrag/steuermappe.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.

use kern::steuermappe::ansicht::{FallDetails, SteuermappeAnsicht};
use kern::steuermappe::{self, FallEingabe};
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Mappe einer Person für ein Jahr. Ohne Angaben: erste Person, laufendes Jahr.
/// Mit `fall_id`: Person und Jahr dieses Falls.
#[tauri::command]
pub async fn steuermappe_ansicht(
    programm: State<'_, Programm>,
    person_id: Option<i64>,
    jahr: Option<i32>,
    fall_id: Option<i64>,
) -> Antwort<SteuermappeAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(steuermappe::ansicht::steuermappe(
        &offen.haushalt,
        person_id,
        jahr,
        fall_id,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn steuermappe_fall(programm: State<'_, Programm>, id: i64) -> Antwort<FallDetails> {
    let stand = programm.stand();
    Ok(steuermappe::ansicht::fall(&stand.offen()?.haushalt, id)?)
}

/// Legt einen Fall an (ohne `id`) oder ändert ihn. Antwort: seine Kennung.
#[tauri::command]
pub async fn steuermappe_fall_speichern(
    programm: State<'_, Programm>,
    eingabe: FallEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(steuermappe::fall_speichern(
        &stand.offen()?.haushalt,
        &eingabe,
    )?)
}

#[tauri::command]
pub async fn steuermappe_fall_entfernen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(steuermappe::fall_entfernen(&stand.offen()?.haushalt, id)?)
}

/// `umsatz:<id>`, `teil:<umsatz>:<teil>`, `bar`, `ohne` oder `offen`.
#[tauri::command]
pub async fn steuermappe_zahlung(
    programm: State<'_, Programm>,
    fall_id: i64,
    wahl: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(steuermappe::zahlung_setzen(
        &stand.offen()?.haushalt,
        fall_id,
        &wahl,
    )?)
}

/// `dokument:<id>`, `weg:<id>`, `papier` oder `kein_papier`.
#[tauri::command]
pub async fn steuermappe_beleg(
    programm: State<'_, Programm>,
    fall_id: i64,
    wahl: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(steuermappe::beleg_setzen(
        &stand.offen()?.haushalt,
        fall_id,
        &wahl,
    )?)
}

/// Vorschlag „Vielleicht steuerlich?“ übernehmen. Antwort: Kennung des neuen Falls.
#[tauri::command]
pub async fn steuermappe_uebernehmen(
    programm: State<'_, Programm>,
    umsatz_id: i64,
    teil_id: Option<i64>,
    person_id: i64,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(steuermappe::vorschlag_uebernehmen(
        &stand.offen()?.haushalt,
        umsatz_id,
        teil_id,
        person_id,
    )?)
}

/// „Nicht steuerlich“ merken (Vorschlag oder erwartete Bescheinigung).
#[tauri::command]
pub async fn steuermappe_nicht_steuerlich(
    programm: State<'_, Programm>,
    schluessel: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(steuermappe::nicht_steuerlich(
        &stand.offen()?.haushalt,
        &schluessel,
    )?)
}
