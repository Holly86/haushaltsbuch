//! Befehle von R3 · Vorschläge aus Buchungen (docs/PLAN-SCHRITT-6.md).
//! Vertrag: app/src/vertrag/vorschlaege.ts.
//!
//! Hier wird nichts erkannt oder gerechnet: Funde, Vorlagen und Sätze kommen fertig aus
//! `kern::vorschlaege`. Angelegt wird nur, was der Mensch im Formular speichert.

use kern::vorschlaege::{
    self, Folgefrage, UmbuchungEingabe, UmbuchungGeplant, Vorlage, VorschlaegeAnsicht,
};
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Offene Vorschläge einer Art (`vertrag`, `planposten`, `besitz`), wie in „Zu erledigen“.
#[tauri::command]
pub async fn vorschlaege_ansicht(
    programm: State<'_, Programm>,
    art: String,
) -> Antwort<VorschlaegeAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vorschlaege::ansicht(&offen.haushalt, &art, offen.heute())?)
}

/// Vorausgefülltes Formular (mit KI ergänzt, wenn sie an ist).
#[tauri::command]
pub async fn vorschlag_vorlage(
    programm: State<'_, Programm>,
    aufgabe_id: i64,
    art: String,
) -> Antwort<Vorlage> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vorschlaege::vorlage(
        &offen.haushalt,
        aufgabe_id,
        &art,
        offen.heute(),
    )?)
}

/// Das Formular wurde gespeichert: Buchungen zuordnen, Vorschlag annehmen. Antwort: ein Satz.
#[tauri::command]
pub async fn vorschlag_angenommen(
    programm: State<'_, Programm>,
    aufgabe_id: i64,
    art: String,
    angelegt_id: i64,
    umsaetze: Vec<i64>,
) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vorschlaege::angenommen(
        &offen.haushalt,
        aufgabe_id,
        &art,
        angelegt_id,
        &umsaetze,
        offen.heute(),
    )?)
}

/// Folgefrage nach dem Zuordnen einer Kategorie: Steckt ein Vertrag dahinter?
#[tauri::command]
pub async fn vorschlag_zur_buchung(
    programm: State<'_, Programm>,
    umsatz_id: i64,
) -> Antwort<Option<Folgefrage>> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vorschlaege::zur_buchung(&offen.haushalt, umsatz_id)?)
}

/// Schritt 7 · U: Formular „Regelmäßige Umbuchung“ gespeichert – Planposten anlegen, bisherige
/// Umbuchungen zuordnen, Vorschlag annehmen. Überwiesen wird nichts.
#[tauri::command]
pub async fn vorschlag_umbuchung_planen(
    programm: State<'_, Programm>,
    eingabe: UmbuchungEingabe,
) -> Antwort<UmbuchungGeplant> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vorschlaege::umbuchung_planen(
        &offen.haushalt,
        &eingabe,
        offen.heute(),
    )?)
}
