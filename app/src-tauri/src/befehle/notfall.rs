//! Befehle von T5 · Notfallfassung (siehe docs/PLAN-SCHRITT-4.md). Vertrag: app/src/vertrag/notfall.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.

use kern::Fehler;
use kern::notfall::{self, NotfallAnsicht};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::Antwort;
use crate::sitzung::Programm;

/// Einstellungen › Daten und Sicherung: Ansichtsfassung, Programmversion und Neuigkeiten.
#[tauri::command]
pub async fn notfall_ansicht(programm: State<'_, Programm>) -> Antwort<NotfallAnsicht> {
    let stand = programm.stand();
    Ok(notfall::ansicht(&stand.offen()?.haushalt)?)
}

/// Schaltet „Ansichtsfassung mit jeder Sicherung“ ein oder aus.
#[tauri::command]
pub async fn notfall_mit_sicherung_setzen(
    programm: State<'_, Programm>,
    an: bool,
) -> Antwort<NotfallAnsicht> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    notfall::mit_sicherung_setzen(haushalt, an)?;
    Ok(notfall::ansicht(haushalt)?)
}

/// „Ansichtsfassung speichern“: prüft die eben eingegebene Passphrase, erzeugt die Datei und
/// lässt den Menschen den Ort wählen. `None` = abgebrochen. Die Passphrase wird nicht gespeichert.
#[tauri::command]
pub async fn notfall_speichern(
    app: AppHandle,
    programm: State<'_, Programm>,
    passphrase: String,
) -> Antwort<Option<String>> {
    // Erst Passphrase prüfen und den Inhalt erzeugen, dann den Dialog ohne gehaltene Sperre öffnen.
    let (dateiname, html) = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        notfall::erzeugen(&offen.haushalt, &passphrase, offen.heute())?
    };
    drop(passphrase);
    let Some(ziel) = app
        .dialog()
        .file()
        .set_title("Ansichtsfassung speichern")
        .set_file_name(&dateiname)
        .add_filter("Webseite", &["html"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let pfad = ziel
        .into_path()
        .map_err(|_| Fehler::Ungueltig("Dieser Ort kann nicht verwendet werden.".into()))?;
    let stand = programm.stand();
    notfall::schreiben(&stand.offen()?.haushalt, &pfad, &html)?;
    let name = pfad
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Some(format!(
        "Ansichtsfassung gespeichert als {name}. Zum Lesen die Datei im Browser öffnen und die Passphrase eingeben."
    )))
}
