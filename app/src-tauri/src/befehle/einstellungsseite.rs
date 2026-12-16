//! Befehle von T1 · Einstellungen (siehe docs/PLAN-SCHRITT-4.md). Vertrag: app/src/vertrag/einstellungen.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.

use kern::einstellungen::haushalt::{self, HaushaltAnsicht};
use kern::einstellungen::seite::{self, BerechnungAnsicht, EinstellungAmOrt};
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Einstellungen › Berechnung: alle Einstellungen ohne eigenen Bereich, gruppiert.
#[tauri::command]
pub async fn einstellungen_berechnung(programm: State<'_, Programm>) -> Antwort<BerechnungAnsicht> {
    let stand = programm.stand();
    Ok(seite::berechnung(&stand.offen()?.haushalt)?)
}

/// Eingabe in deutscher Schreibweise („1.000,00 €“, „15“, „Bayern“). Geprüft wird im Kern.
/// Antwort: fertiger Meldungstext.
#[tauri::command]
pub async fn einstellung_eingeben(
    programm: State<'_, Programm>,
    schluessel: String,
    eingabe: String,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(seite::eingeben(
        &stand.offen()?.haushalt,
        &schluessel,
        &eingabe,
    )?)
}

/// Standard wiederherstellen. Antwort: fertiger Meldungstext mit dem Standard im Klartext.
#[tauri::command]
pub async fn einstellung_standard(
    programm: State<'_, Programm>,
    schluessel: String,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(seite::standard_wiederherstellen(
        &stand.offen()?.haushalt,
        &schluessel,
    )?)
}

/// Einstellungen › Haushalt: Name, Personen, Bundesland.
#[tauri::command]
pub async fn haushalt_ansicht(programm: State<'_, Programm>) -> Antwort<HaushaltAnsicht> {
    let stand = programm.stand();
    Ok(haushalt::ansicht(&stand.offen()?.haushalt)?)
}

#[tauri::command]
pub async fn haushalt_name_setzen(programm: State<'_, Programm>, name: String) -> Antwort<String> {
    let stand = programm.stand();
    Ok(haushalt::name_setzen(&stand.offen()?.haushalt, &name)?)
}

/// Person anlegen. Antwort: Meldungstext.
#[tauri::command]
pub async fn haushalt_person_anlegen(
    programm: State<'_, Programm>,
    name: String,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(haushalt::person_hinzufuegen(
        &stand.offen()?.haushalt,
        &name,
    )?)
}

#[tauri::command]
pub async fn haushalt_person_umbenennen(
    programm: State<'_, Programm>,
    id: i64,
    name: String,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(haushalt::person_umbenennen(
        &stand.offen()?.haushalt,
        id,
        &name,
    )?)
}

/// Person entfernen – nur ohne Bezüge, sonst Fehler mit dem Satz, warum nicht.
#[tauri::command]
pub async fn haushalt_person_entfernen(programm: State<'_, Programm>, id: i64) -> Antwort<String> {
    let stand = programm.stand();
    Ok(haushalt::person_entfernen(&stand.offen()?.haushalt, id)?)
}

// ── U4 Kleinigkeiten: Einstellungen an ihrem eigenen Ort ändern ──

/// Eine Einstellung an ihrem Ort (`ort`: „daten-und-sicherung“, „ki“, „bankzugang“ …).
/// Andere Einstellungen und Geheimnisse lehnt der Kern ab.
#[tauri::command]
pub async fn einstellung_am_ort(
    programm: State<'_, Programm>,
    ort: String,
    schluessel: String,
) -> Antwort<EinstellungAmOrt> {
    let stand = programm.stand();
    Ok(seite::am_ort(&stand.offen()?.haushalt, &ort, &schluessel)?)
}

/// Eingabe an ihrem Ort, geprüft im Kern (Art und Prüfungen des Orts). Antwort: Meldungstext.
#[tauri::command]
pub async fn einstellung_am_ort_eingeben(
    programm: State<'_, Programm>,
    ort: String,
    schluessel: String,
    eingabe: String,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(seite::am_ort_eingeben(
        &stand.offen()?.haushalt,
        &ort,
        &schluessel,
        &eingabe,
    )?)
}

/// Standard wiederherstellen an ihrem Ort. Antwort: Meldungstext.
#[tauri::command]
pub async fn einstellung_am_ort_standard(
    programm: State<'_, Programm>,
    ort: String,
    schluessel: String,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(seite::am_ort_standard(
        &stand.offen()?.haushalt,
        &ort,
        &schluessel,
    )?)
}

// ── Schritt 10 · A: Hinweise ausblenden, Module ein- und ausblenden ──────────────────────────

/// Was jede Seite braucht: ausgeblendete Hinweise, Modus der Erklärungen, ausgeblendete Module.
#[tauri::command]
pub async fn oberflaeche_ansicht(
    programm: State<'_, Programm>,
) -> Antwort<kern::ansicht::OberflaecheAnsicht> {
    let stand = programm.stand();
    Ok(kern::ansicht::oberflaeche(&stand.offen()?.haushalt)?)
}

/// „Verstanden“ an einem Hinweis: blendet ihn in diesem Haushalt dauerhaft aus.
#[tauri::command]
pub async fn hinweis_verstanden(
    programm: State<'_, Programm>,
    kennung: String,
) -> Antwort<kern::ansicht::OberflaecheAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    kern::hinweise::verstanden(&offen.haushalt, &kennung, offen.heute())?;
    Ok(kern::ansicht::oberflaeche(&offen.haushalt)?)
}

/// Einen ausgeblendeten Hinweis wieder zeigen. Antwort: Meldungstext.
#[tauri::command]
pub async fn hinweis_wieder_zeigen(
    programm: State<'_, Programm>,
    kennung: String,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(kern::hinweise::wieder_zeigen(
        &stand.offen()?.haushalt,
        &kennung,
    )?)
}

/// „Ausgeblendete Hinweise wieder zeigen“ (alle). Antwort: Meldungstext.
#[tauri::command]
pub async fn hinweise_zuruecksetzen(programm: State<'_, Programm>) -> Antwort<String> {
    let stand = programm.stand();
    Ok(kern::hinweise::zuruecksetzen(&stand.offen()?.haushalt)?)
}

/// Modul ein- oder ausblenden; die Daten bleiben. Antwort: Meldungstext.
#[tauri::command]
pub async fn modul_setzen(
    programm: State<'_, Programm>,
    kennung: String,
    an: bool,
) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(kern::module::setzen(
        &offen.haushalt,
        &kennung,
        an,
        offen.heute(),
    )?)
}
