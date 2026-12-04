//! Befehle von Schritt 8 · A: Assistent hinter „Suchen oder fragen …“ (docs/PLAN-SCHRITT-8.md).
//! Vertrag: app/src/vertrag/assistent.ts.
//!
//! Hier wird nichts entschieden und nichts geändert: Die Aktion, alle Texte und Zahlen kommen aus
//! `kern::ki::assistent`. Auf die KI wird ohne Sperre gewartet (`arbeit::mit_ki`); andere Seiten
//! bleiben benutzbar, „Abbrechen“ geht über `ki_arbeit_abbrechen`.

use kern::ki::assistent::{self, AssistentAntwort, AssistentStand};
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// KI an oder aus, Satz unter der Eingabezeile, Beispiele und Signalwörter.
#[tauri::command]
pub async fn assistent_stand(programm: State<'_, Programm>) -> Antwort<AssistentStand> {
    let stand = programm.stand();
    Ok(assistent::stand(&stand.offen()?.haushalt)?)
}

/// Eine Frage oder Bitte: genau eine geprüfte Aktion (mit KI oder nach Stichworten).
#[tauri::command]
pub async fn assistent_fragen(app: AppHandle, frage: String) -> Antwort<AssistentAntwort> {
    Ok(
        arbeit::mit_ki(&app, "Frage an den Assistenten", move |h, heute| {
            assistent::fragen(h, heute, &frage)
        })
        .await?,
    )
}
