//! Befehle von Schritt 7 · A Auswertungen und Dashboard (docs/PLAN-SCHRITT-7.md).
//! Vertrag: app/src/vertrag/auswertung.ts.
//!
//! Hier wird nichts gerechnet: Ergebnisse, Texte und Rechenwege kommen fertig aus
//! `kern::auswertung`; die KI-Frage aus `kern::ki::auswerten`.

use kern::auswertung::{
    self, Abfrage, AuswertungBuchungen, AuswertungErgebnis, AuswertungSeite, start,
};
use kern::ki::auswerten::{self, FrageAntwort};
use serde::Serialize;
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// Fertige Ansichten, gespeicherte Auswertungen und der Vorrat für Kopfleiste und Filter.
#[tauri::command]
pub async fn auswertung_seite(programm: State<'_, Programm>) -> Antwort<AuswertungSeite> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::seite(&offen.haushalt, offen.heute())?)
}

/// Rechnet eine Abfrage (streng geprüft).
#[tauri::command]
pub async fn auswertung_rechnen(
    programm: State<'_, Programm>,
    abfrage: Abfrage,
) -> Antwort<AuswertungErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::rechnen(
        &offen.haushalt,
        offen.heute(),
        &abfrage,
    )?)
}

/// Die Buchungen hinter einem Wert (Spalte/Unterzeile und Reihe).
#[tauri::command]
pub async fn auswertung_buchungen(
    programm: State<'_, Programm>,
    abfrage: Abfrage,
    spalte: String,
    reihe: String,
) -> Antwort<AuswertungBuchungen> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::buchungen(
        &offen.haushalt,
        offen.heute(),
        &abfrage,
        &spalte,
        &reihe,
    )?)
}

/// „Was möchten Sie wissen?“ – mit KI (nur Abfrage) oder nach Stichworten.

/// Schritt 7 · Review 3: Auf die KI wird ohne Sperre gewartet (`arbeit::mit_ki`); die anderen
/// Seiten bleiben benutzbar, unten rechts steht die Statusanzeige.
#[tauri::command]
pub async fn auswertung_fragen(app: AppHandle, frage: String) -> Antwort<FrageAntwort> {
    Ok(
        arbeit::mit_ki(&app, "Frage an die Auswertungen", move |h, heute| {
            auswerten::fragen(h, heute, &frage)
        })
        .await?,
    )
}

#[derive(Serialize)]
pub struct Gespeichert {
    id: i64,
    meldung: String,
}

/// Speichert eine Auswertung und legt sie als Kachel auf den Start.
#[tauri::command]
pub async fn auswertung_speichern(
    programm: State<'_, Programm>,
    titel: String,
    abfrage: Abfrage,
) -> Antwort<Gespeichert> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let id = start::speichern(&offen.haushalt, offen.heute(), &titel, &abfrage)?;
    Ok(Gespeichert {
        id,
        meldung: format!("„{}“ liegt jetzt auf dem Start.", titel.trim()),
    })
}

#[tauri::command]
pub async fn auswertung_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(start::loeschen(&offen.haushalt, id)?)
}

/// Anordnung der Startseite (sichtbar, Bereich, Reihenfolge = Reihenfolge der Liste).
#[tauri::command]
pub async fn start_anordnung_speichern(
    programm: State<'_, Programm>,
    kacheln: Vec<start::KachelEingabe>,
) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(start::anordnung_speichern(&offen.haushalt, &kacheln)?)
}

#[tauri::command]
pub async fn start_anordnung_zuruecksetzen(programm: State<'_, Programm>) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(start::anordnung_zuruecksetzen(&offen.haushalt)?)
}
