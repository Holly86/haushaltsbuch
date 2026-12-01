//! Befehle von T4 · Fremdwährung und Kurse (siehe docs/PLAN-SCHRITT-4.md). Vertrag: app/src/vertrag/kurse.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.

use kern::kurse::{self, KursEingabe, KurseAnsicht};
use serde::Serialize;
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Fertiger Satz und die Ansicht danach.
#[derive(Serialize)]
pub struct KursGespeichert {
    pub text: String,
    pub ansicht: KurseAnsicht,
}

/// Konten in Fremdwährung mit Euro-Gegenwert (Rechenweg) und ihren Kursen.
#[tauri::command]
pub async fn kurse_ansicht(programm: State<'_, Programm>) -> Antwort<KurseAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(kurse::ansicht(&offen.haushalt, offen.heute())?)
}

/// Trägt einen Kurs von Hand ein (mit Quellenangabe).
#[tauri::command]
pub async fn kurs_eintragen(
    programm: State<'_, Programm>,
    eingabe: KursEingabe,
) -> Antwort<KursGespeichert> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let text = kurse::eintragen(&offen.haushalt, offen.heute(), &eingabe)?;
    Ok(KursGespeichert {
        text,
        ansicht: kurse::ansicht(&offen.haushalt, offen.heute())?,
    })
}

/// Entfernt einen von Hand eingetragenen Kurs.
#[tauri::command]
pub async fn kurs_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<KursGespeichert> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let text = kurse::loeschen(&offen.haushalt, id)?;
    Ok(KursGespeichert {
        text,
        ansicht: kurse::ansicht(&offen.haushalt, offen.heute())?,
    })
}
