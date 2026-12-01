//! Befehle von S5 · Nebenkosten und KI-Aktionen (siehe docs/PLAN-SCHRITT-3.md). Vertrag: app/src/vertrag/nebenkosten.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.

use kern::nebenkosten::ansicht::{Details, Uebersicht};
use kern::nebenkosten::{self, AbrechnungEingabe};
use kern::schreiben::Schreiben;
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Liste der Abrechnungen. Meldet vorher die Aufgaben vor Ablauf der Einwandfrist.
#[tauri::command]
pub async fn nebenkosten_ansicht(programm: State<'_, Programm>) -> Antwort<Uebersicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    nebenkosten::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(nebenkosten::ansicht::uebersicht(
        &offen.haushalt,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn nebenkosten_details(programm: State<'_, Programm>, id: i64) -> Antwort<Details> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(nebenkosten::ansicht::details(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

/// Legt eine Abrechnung an (ohne `id`) oder ändert sie. Antwort: ihre Kennung.
#[tauri::command]
pub async fn nebenkosten_speichern(
    programm: State<'_, Programm>,
    eingabe: AbrechnungEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(nebenkosten::speichern(&stand.offen()?.haushalt, &eingabe)?)
}

#[tauri::command]
pub async fn nebenkosten_entfernen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(nebenkosten::entfernen(&stand.offen()?.haushalt, id)?)
}

/// Kostenart eines Postens festlegen (auch: Vorschlag der KI bestätigen).
#[tauri::command]
pub async fn nebenkosten_posten_art(
    programm: State<'_, Programm>,
    posten_id: i64,
    art: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(nebenkosten::posten_art_setzen(
        &stand.offen()?.haushalt,
        posten_id,
        &art,
    )?)
}

/// Einwand verschickt (`erhoben`), keiner (`verzichtet`) oder wieder offen (`offen`).
#[tauri::command]
pub async fn nebenkosten_einwand(
    programm: State<'_, Programm>,
    id: i64,
    wert: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(nebenkosten::einwand_setzen(
        &offen.haushalt,
        id,
        &wert,
        offen.heute(),
    )?)
}

/// Entwurf für den Widerspruch. Verschickt wird nichts.
#[tauri::command]
pub async fn nebenkosten_widerspruch(programm: State<'_, Programm>, id: i64) -> Antwort<Schreiben> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(nebenkosten::widerspruch(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

/// Setzt eine Einstellung `nebenkosten.…` (Vergleichswerte, Quelle, Stand …).
#[tauri::command]
pub async fn nebenkosten_einstellung_setzen(
    programm: State<'_, Programm>,
    schluessel: String,
    wert: String,
) -> Antwort<Uebersicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    nebenkosten::einstellung_setzen(&offen.haushalt, &schluessel, &wert)?;
    Ok(nebenkosten::ansicht::uebersicht(
        &offen.haushalt,
        offen.heute(),
    )?)
}
