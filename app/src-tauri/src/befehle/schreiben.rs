//! Befehle von AP0 (siehe docs/PLAN-SCHRITT-2.md). Vertrag: app/src/vertrag/schreiben.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).

use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use super::Antwort;
use kern::Fehler;

/// Speichert einen Entwurf als Textdatei; der Mensch wählt den Ort. `None` = abgebrochen.
/// Verschickt wird nichts.
#[tauri::command]
pub async fn schreiben_speichern(
    app: AppHandle,
    dateiname: String,
    text: String,
) -> Antwort<Option<String>> {
    let Some(ziel) = app
        .dialog()
        .file()
        .set_title("Entwurf speichern")
        .set_file_name(&dateiname)
        .add_filter("Text", &["txt"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let pfad = ziel
        .into_path()
        .map_err(|_| Fehler::Ungueltig("Dieser Ort kann nicht verwendet werden.".into()))?;
    // Windows-Editor erkennt UTF-8 mit BOM sicher; Zeilenenden für Windows.
    let mut inhalt = vec![0xEF, 0xBB, 0xBF];
    inhalt.extend(text.replace('\n', "\r\n").into_bytes());
    std::fs::write(&pfad, inhalt).map_err(Fehler::from)?;
    Ok(Some(format!("Gespeichert: {}", pfad.display())))
}
