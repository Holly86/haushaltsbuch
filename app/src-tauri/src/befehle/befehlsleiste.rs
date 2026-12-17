//! Befehle von Schritt 10 · B2b: Befehlsleiste (Strg K, „/“). Vertrag: app/src/vertrag/befehlsleiste.ts.
//!
//! Hier wird nichts entschieden: Liste, Prüfung, Vorschau, Ausführen und Rückweg liegen in
//! `kern::befehlsleiste`. Auf die KI wird ohne Sperre gewartet (`arbeit::mit_ki_marke`); die
//! Eingabe teilt sich die Kennung mit dem Assistenten – eine neue Eingabe bricht die laufende ab,
//! und „Abbrechen“ (`assistent_abbrechen`) trifft beide Stufen.

use kern::befehlsleiste::{
    self, Antwort as BefehlAntwort, Ausgefuehrt, Leiste, Vorschau, Vorschlag, Werte,
};
use tauri::{AppHandle, Manager, State};

use super::Antwort;
use super::assistent::AssistentFragen;
use crate::arbeit;
use crate::sitzung::Programm;

/// Die feste Liste der Befehle mit allem, was zur Wahl steht, und die fertigen Einträge.
#[tauri::command]
pub async fn befehl_liste(programm: State<'_, Programm>) -> Antwort<Leiste> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(befehlsleiste::liste(&offen.haushalt, offen.heute())?)
}

/// Befehle, die zur Eingabe passen (ohne KI, während des Tippens).
#[tauri::command]
pub async fn befehl_vorschlagen(
    programm: State<'_, Programm>,
    text: String,
) -> Antwort<Vec<Vorschlag>> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(befehlsleiste::vorschlagen(
        &offen.haushalt,
        offen.heute(),
        &text,
    )?)
}

/// Prüft die Angaben aus dem Formular eines Befehls: fertiger Titel, was fehlt, was verworfen
/// wurde – und bei Befehlen, die nichts ändern, das Ziel zum Öffnen.
#[tauri::command]
pub async fn befehl_pruefen(
    programm: State<'_, Programm>,
    befehl: String,
    parameter: Werte,
) -> Antwort<Vorschlag> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(befehlsleiste::pruefen(
        &offen.haushalt,
        offen.heute(),
        &befehl,
        &parameter,
        "liste",
    )?)
}

/// Eine Eingabe in natürlicher Sprache: höchstens ein Befehl aus der Liste, geprüft – mit
/// Vorschau, wenn er Daten ändert. Geändert wird hier nichts.
#[tauri::command]
pub async fn befehl_fragen(app: AppHandle, text: String, kennung: u64) -> Antwort<BefehlAntwort> {
    let marke = app.state::<AssistentFragen>().0.beginnen(kennung);
    let ergebnis = arbeit::mit_ki_marke(
        &app,
        "Frage an den Assistenten",
        marke.clone(),
        move |h, heute| befehlsleiste::fragen(h, heute, &text),
    )
    .await;
    app.state::<AssistentFragen>().0.beenden(&marke);
    Ok(ergebnis?)
}

/// Was der Befehl bewirken würde (alt → neu, Wirkung) – ohne etwas zu ändern.
#[tauri::command]
pub async fn befehl_vorschau(
    programm: State<'_, Programm>,
    befehl: String,
    parameter: Werte,
) -> Antwort<Vorschau> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(befehlsleiste::vorschau(
        &offen.haushalt,
        offen.heute(),
        &befehl,
        &parameter,
    )?)
}

/// „Übernehmen“: führt den Befehl aus und hält den Rückweg fest.
#[tauri::command]
pub async fn befehl_ausfuehren(
    programm: State<'_, Programm>,
    befehl: String,
    parameter: Werte,
) -> Antwort<Ausgefuehrt> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(befehlsleiste::ausfuehren(
        &offen.haushalt,
        offen.heute(),
        &befehl,
        &parameter,
    )?)
}

/// „Rückgängig“ für einen Lauf.
#[tauri::command]
pub async fn befehl_zuruecknehmen(programm: State<'_, Programm>, lauf: i64) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(befehlsleiste::zuruecknehmen(
        &offen.haushalt,
        offen.heute(),
        lauf,
    )?)
}
