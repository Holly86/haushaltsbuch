//! Befehle von Schritt 8 · A: Assistent hinter „Suchen oder fragen …“ (docs/PLAN-SCHRITT-8.md).
//! Vertrag: app/src/vertrag/assistent.ts.
//!
//! Hier wird nichts entschieden und nichts geändert: Die Aktion, alle Texte und Zahlen kommen aus
//! `kern::ki::assistent`. Auf die KI wird ohne Sperre gewartet (`arbeit::mit_ki_marke`); andere
//! Seiten bleiben benutzbar. Review 4: Jede Frage hat eine Kennung (von der Oberfläche). Eine neue
//! Frage bricht die laufende im Kern ab (`kern::hintergrund::Ersetzbar`); „Abbrechen“ im Dialog
//! (`assistent_abbrechen`) trifft genau die gezeigte Frage.

use kern::hintergrund::Ersetzbar;
use kern::ki::assistent::{self, AssistentAntwort, AssistentStand};
use tauri::{AppHandle, Manager, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// KI an oder aus, Satz unter der Eingabezeile, Beispiele und Signalwörter.
#[tauri::command]
pub async fn assistent_stand(programm: State<'_, Programm>) -> Antwort<AssistentStand> {
    let stand = programm.stand();
    Ok(assistent::stand(&stand.offen()?.haushalt)?)
}

/// Die laufende Frage an den Assistenten (höchstens eine).
#[derive(Default)]
pub struct AssistentFragen(pub Ersetzbar);

/// Eine Frage oder Bitte: genau eine geprüfte Aktion (mit KI oder nach Stichworten). `kennung`
/// vergibt die Oberfläche; eine neue Frage bricht die noch laufende ab.
#[tauri::command]
pub async fn assistent_fragen(
    app: AppHandle,
    frage: String,
    kennung: u64,
) -> Antwort<AssistentAntwort> {
    let marke = app.state::<AssistentFragen>().0.beginnen(kennung);
    let ergebnis = arbeit::mit_ki_marke(
        &app,
        "Frage an den Assistenten",
        marke.clone(),
        move |h, heute| assistent::fragen(h, heute, &frage),
    )
    .await;
    app.state::<AssistentFragen>().0.beenden(&marke);
    Ok(ergebnis?)
}

/// „Abbrechen“ im Dialog: bricht die Frage mit dieser Kennung ab (nach dem laufenden Schritt).
/// `false`, wenn sie nicht mehr läuft.
#[tauri::command]
pub async fn assistent_abbrechen(
    fragen: State<'_, AssistentFragen>,
    kennung: u64,
) -> Antwort<bool> {
    Ok(fragen.0.abbrechen(kennung))
}
