//! Befehle von Schritt 10 · I: Analyse im Hintergrund („Aufgefallen“ auf dem Start).
//! Vertrag: app/src/vertrag/analyse.ts.
//!
//! Hier wird nichts gerechnet: Funde, Zahlen, Texte und Rechenwege kommen fertig aus `kern::analyse`.

use kern::analyse::{self, AufgefallenAnsicht};
use serde::Serialize;
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// Die Kachel „Aufgefallen“: Funde des letzten Laufs und ob ein neuer fällig ist.
#[tauri::command]
pub async fn analyse_ansicht(programm: State<'_, Programm>) -> Antwort<AufgefallenAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(analyse::ansicht(&offen.haushalt, offen.heute())?)
}

/// Ein Lauf der Analyse im Hintergrund: Der Haushalt wird nur für kurze Schritte gebraucht, auf
/// die KI wird ohne Sperre gewartet (Statusanzeige mit Wartezeit und „Abbrechen“).
#[tauri::command]
pub async fn analyse_laufen(app: AppHandle, erzwingen: bool) -> Antwort<AufgefallenAnsicht> {
    Ok(arbeit::in_schritten(&app, move |zugriff, melder, heute| {
        analyse::lauf(zugriff, melder, heute, erzwingen)
    })
    .await?)
}

#[derive(Serialize)]
pub struct Rueckmeldung {
    pub meldung: String,
    pub ansicht: AufgefallenAnsicht,
}

/// „Später“, „Nicht interessant“, „gesehen“ oder „zurueck“ (Rückgängig) zu einem Fund.
#[tauri::command]
pub async fn analyse_rueckmelden(
    programm: State<'_, Programm>,
    schluessel: String,
    was: String,
) -> Antwort<Rueckmeldung> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let heute = offen.heute();
    let meldung = analyse::rueckmelden(&offen.haushalt, heute, &schluessel, &was)?;
    Ok(Rueckmeldung {
        meldung,
        ansicht: analyse::ansicht(&offen.haushalt, heute)?,
    })
}
