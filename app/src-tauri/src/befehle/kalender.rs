//! Befehle von Schritt 10 · V: Fristen und Termine als Kalender-Datei (ICS).
//! Vertrag: app/src/vertrag/kalender.ts. Die Datei schreibt `kern::kalender_export`; gespeichert
//! wird über denselben Speichern-Dialog wie beim CSV-Export der Auswertungen.

use kern::kalender_export::{self, KalenderAnsicht, Vorschau, Wunsch};
use tauri::{AppHandle, State};

use super::Antwort;
use super::auswertung::speichern_mit_dialog;
use crate::sitzung::{Programm, jetzt};

/// Vorbelegung des Dialogs „Als Kalender-Datei …“.
#[tauri::command]
pub async fn kalender_ansicht(programm: State<'_, Programm>) -> Antwort<KalenderAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(kalender_export::ansicht(&offen.haushalt, offen.heute())?)
}

/// Was mit dieser Auswahl in die Datei käme.
#[tauri::command]
pub async fn kalender_vorschau(programm: State<'_, Programm>, wunsch: Wunsch) -> Antwort<Vorschau> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(kalender_export::vorschau(&offen.haushalt, &wunsch)?)
}

/// Schreibt die Kalender-Datei; der Mensch wählt den Ort. `None` = abgebrochen.
#[tauri::command]
pub async fn kalender_speichern(
    app: AppHandle,
    programm: State<'_, Programm>,
    wunsch: Wunsch,
) -> Antwort<Option<String>> {
    // Die Datei entsteht unter der Sperre; der Dialog öffnet erst danach (er kann lange offen sein).
    let datei = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        kalender_export::exportieren(&offen.haushalt, offen.heute(), &wunsch, jetzt())?
    };
    let gespeichert = speichern_mit_dialog(
        &app,
        "Fristen und Termine als Kalender-Datei speichern",
        &datei.dateiname,
        ("Kalender-Datei (ICS)", "ics"),
        datei.inhalt.as_bytes(),
    )?;
    Ok(gespeichert.map(|ort| format!("{} – {ort}", datei.anzahl)))
}
