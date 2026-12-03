//! R2 · Speicherort: Ordner wählen beim ersten Start, umziehen, andere Haushaltsdatei öffnen.
//!
//! Die Dialoge von Windows laufen ohne gehaltene Sperre des Programmstands (sie können lange
//! offen sein). Was danach passiert, steht in `sitzung.rs` und `kern::speicherort`.

use kern::Fehler;
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::Antwort;
use crate::sitzung::{Programm, Zustand};

/// Ergebnis einer Handlung am Speicherort: neuer Zustand und ein fertiger Satz.
#[derive(Serialize)]
pub struct OrtMeldung {
    pub zustand: Zustand,
    pub text: String,
}

fn ordner_dialog(
    app: &AppHandle,
    titel: &str,
    start: Option<std::path::PathBuf>,
) -> Antwort<Option<std::path::PathBuf>> {
    let mut dialog = app.dialog().file().set_title(titel);
    if let Some(s) = start.filter(|s| s.is_dir()) {
        dialog = dialog.set_directory(s);
    }
    let Some(ordner) = dialog.blocking_pick_folder() else {
        return Ok(None);
    };
    let pfad = ordner
        .into_path()
        .map_err(|_| Fehler::Ungueltig("Dieser Ordner kann nicht verwendet werden.".into()))?;
    Ok(Some(pfad))
}

/// Vor dem Anlegen: Ordner für die neue Haushaltsdatei wählen. `null` = abgebrochen.
#[tauri::command]
pub async fn speicherort_ordner_waehlen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<Option<Zustand>> {
    let start = programm
        .stand()
        .speicherort
        .parent()
        .map(|p| p.to_path_buf());
    let Some(ordner) = ordner_dialog(&app, "Ordner für die Haushaltsdatei wählen", start)? else {
        return Ok(None);
    };
    let mut stand = programm.stand();
    stand.ordner_waehlen(&ordner)?;
    Ok(Some(stand.zustand()))
}

/// „Speicherort ändern …“: Zielordner wählen und die Datei sicher umziehen.
/// Bei gesperrtem Haushalt braucht es die Passphrase (zum Prüfen der Kopie). `null` = abgebrochen.
#[tauri::command]
pub async fn speicherort_aendern(
    app: AppHandle,
    programm: State<'_, Programm>,
    passphrase: Option<String>,
) -> Antwort<Option<OrtMeldung>> {
    let start = {
        let stand = programm.stand();
        if stand.offen.is_none() && passphrase.as_deref().is_none_or(str::is_empty) {
            return Err(Fehler::Ungueltig(
                "Bitte erst die Passphrase eingeben – damit wird die Kopie am neuen Ort geprüft."
                    .into(),
            )
            .into());
        }
        stand
            .speicherort
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
    };
    let Some(ordner) = ordner_dialog(&app, "Neuen Ordner für die Haushaltsdatei wählen", start)?
    else {
        return Ok(None);
    };
    let mut stand = programm.stand();
    let text = stand.umziehen(&ordner, passphrase.as_deref())?;
    Ok(Some(OrtMeldung {
        zustand: stand.zustand(),
        text,
    }))
}

/// Nach einem Umzug: alte Datei entfernen (`entfernen: true`, nur nach Rückfrage) oder behalten.
#[tauri::command]
pub async fn speicherort_alte_datei(
    programm: State<'_, Programm>,
    entfernen: bool,
) -> Antwort<OrtMeldung> {
    let mut stand = programm.stand();
    let text = stand.alte_datei(entfernen)?;
    Ok(OrtMeldung {
        zustand: stand.zustand(),
        text,
    })
}

/// „Andere Haushaltsdatei öffnen …“: Datei wählen; der offene Haushalt wird geschlossen und die
/// gewählte Datei beim Entsperren geöffnet. `null` = abgebrochen.
#[tauri::command]
pub async fn haushaltsdatei_waehlen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<Option<Zustand>> {
    let start = programm
        .stand()
        .speicherort
        .parent()
        .map(|p| p.to_path_buf());
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Haushaltsdatei öffnen")
        .add_filter("Haushaltsdatei", &["hhb"]);
    if let Some(s) = start.filter(|s| s.is_dir()) {
        dialog = dialog.set_directory(s);
    }
    let Some(datei) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let pfad = datei
        .into_path()
        .map_err(|_| Fehler::Ungueltig("Diese Datei kann nicht verwendet werden.".into()))?;
    let mut stand = programm.stand();
    stand.andere_datei(&pfad)?;
    Ok(Some(stand.zustand()))
}
