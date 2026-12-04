//! Befehle von Schritt 8 · J · Steuer-Jahresabschluss. Vertrag: app/src/vertrag/jahresabschluss.ts.
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.

use kern::jahresabschluss::ki::KiErgebnis;
use kern::jahresabschluss::{self, BescheinigungEingabe, JahresabschlussAnsicht};
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// Prüfliste eines Steuerjahres. Ohne Jahr: das Vorjahr, solange seine Frist läuft und ab dem
/// eingestellten Monat erinnert wird, sonst das laufende Jahr.
#[tauri::command]
pub async fn jahresabschluss_ansicht(
    programm: State<'_, Programm>,
    jahr: Option<i32>,
) -> Antwort<JahresabschlussAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    jahresabschluss::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(jahresabschluss::ansicht(
        &offen.haushalt,
        jahr,
        offen.heute(),
    )?)
}

/// `wert`: „erledigt“, „nicht_noetig“ oder „zuruecknehmen“.
#[tauri::command]
pub async fn jahresabschluss_haken(
    programm: State<'_, Programm>,
    jahr: i32,
    schluessel: String,
    wert: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    jahresabschluss::haken_setzen(&offen.haushalt, jahr, &schluessel, &wert)?;
    Ok(jahresabschluss::aufgaben_aktualisieren(
        &offen.haushalt,
        offen.heute(),
    )?)
}

/// Nimmt eine erwartete Bescheinigung auf (selbst ergänzt oder Vorschlag der KI). Antwort: Kennung.
#[tauri::command]
pub async fn jahresabschluss_bescheinigung_aufnehmen(
    programm: State<'_, Programm>,
    eingabe: BescheinigungEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(jahresabschluss::bescheinigung_aufnehmen(
        &stand.offen()?.haushalt,
        &eingabe,
    )?)
}

#[tauri::command]
pub async fn jahresabschluss_bescheinigung_entfernen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(jahresabschluss::bescheinigung_entfernen(
        &stand.offen()?.haushalt,
        id,
    )?)
}

/// Die KI schlägt fehlende Bescheinigungen vor. Gespeichert wird nichts; gewartet wird ohne Sperre.
#[tauri::command]
pub async fn jahresabschluss_ki_vorschlagen(app: AppHandle, jahr: i32) -> Antwort<KiErgebnis> {
    Ok(
        arbeit::mit_ki(&app, "Fehlende Bescheinigungen", move |h, heute| {
            jahresabschluss::ki::vorschlagen(h, heute, jahr)
        })
        .await?,
    )
}
