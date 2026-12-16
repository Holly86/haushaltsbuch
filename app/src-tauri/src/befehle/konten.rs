//! Befehle von Schritt 10 · C: Stand eines Kontos mit der Banking-App abgleichen
//! (siehe docs/PLAN-SCHRITT-10.md). Vertrag: app/src/vertrag/konten.ts.
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.

use kern::erfassen::{self, KontoEingabe, Speicherergebnis};
use kern::konten::abgleich::{self, AbgleichAnsicht, AbgleichEingabe, AbgleichErgebnis};
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Nachweise, Abgleiche und offene Abweichungen je Konto (Abschnitt im Kontodialog).
#[tauri::command]
pub async fn konten_abgleich_ansicht(programm: State<'_, Programm>) -> Antwort<AbgleichAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(abgleich::ansicht(&offen.haushalt, offen.heute())?)
}

/// Trägt den Stand laut Banking-App ein. `entscheidung`: leer (prüfen; bei einer Abweichung wird
/// noch nichts gespeichert), „anpassen“ (Anfangsstand anpassen) oder „spaeter“ (später prüfen).
#[tauri::command]
pub async fn konto_abgleichen(
    programm: State<'_, Programm>,
    konto: i64,
    eingabe: AbgleichEingabe,
    entscheidung: Option<String>,
) -> Antwort<AbgleichErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(abgleich::abgleichen(
        &offen.haushalt,
        konto,
        &eingabe,
        entscheidung.as_deref(),
        offen.heute(),
    )?)
}

/// „Anfangsstand anpassen“ für einen gespeicherten Abgleich mit Abweichung.
#[tauri::command]
pub async fn konto_abgleich_anpassen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<AbgleichErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(abgleich::anfangsstand_anpassen(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

/// Entfernt einen Abgleich (z. B. nach einem Tippfehler).
#[tauri::command]
pub async fn konto_abgleich_loeschen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<AbgleichErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(abgleich::loeschen(&offen.haushalt, id, offen.heute())?)
}

/// Legt ein Konto mit „Stand heute laut Bank“ an (statt Anfangsdatum und Anfangssaldo).
#[tauri::command]
pub async fn konto_anlegen_mit_stand(
    programm: State<'_, Programm>,
    konto: KontoEingabe,
    stand: String,
) -> Antwort<Speicherergebnis> {
    let sitzung = programm.stand();
    let offen = sitzung.offen()?;
    Ok(erfassen::konto_anlegen_mit_stand(
        &offen.haushalt,
        &konto,
        &stand,
        offen.heute(),
    )?)
}
