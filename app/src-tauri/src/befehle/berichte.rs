//! Befehle von Schritt 10 · R Berichte (docs/PLAN-SCHRITT-10.md).
//! Vertrag: app/src/vertrag/berichte.ts.
//!
//! Hier wird nichts gerechnet: Zahlen, Texte und Rechenwege kommen fertig aus `kern::berichte`.

use kern::berichte::{self, Begleittext, Jahresrueckblick, Monatsbericht, monat};
use kern::plan::kalender::Monat;
use tauri::{AppHandle, State};

use super::Antwort;
use super::auswertung::speichern_mit_dialog;
use crate::arbeit;
use crate::sitzung::Programm;

fn monat_lesen(text: &str) -> Result<Monat, kern::Fehler> {
    Monat::lesen(text.trim())
        .ok_or_else(|| kern::Fehler::Ungueltig("Diesen Monat gibt es nicht.".into()))
}

/// Der Jahresrückblick. Ohne Jahr: ab dem 1. Dezember das laufende Jahr, sonst das Vorjahr.
#[tauri::command]
pub async fn bericht_jahr(
    programm: State<'_, Programm>,
    jahr: Option<i32>,
) -> Antwort<Jahresrueckblick> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(berichte::rueckblick(&offen.haushalt, offen.heute(), jahr)?)
}

/// Der Monatsbericht. Ohne Monat: der Vormonat.
#[tauri::command]
pub async fn bericht_monat(
    programm: State<'_, Programm>,
    monat: Option<String>,
) -> Antwort<Monatsbericht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let monat = monat.as_deref().map(monat_lesen).transpose()?;
    Ok(berichte::monatsbericht(
        &offen.haushalt,
        offen.heute(),
        monat,
    )?)
}

/// Der Monatsbericht wurde geöffnet: Der Punkt in „Zu erledigen“ verschwindet.
#[tauri::command]
pub async fn bericht_monat_gelesen(programm: State<'_, Programm>, monat: String) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let monat = monat_lesen(&monat)?;
    Ok(monat::gelesen(&offen.haushalt, offen.heute(), monat)?)
}

/// Begleittext schreiben lassen (KI, sonst fester Textbaustein) und speichern. Auf die KI wird ohne
/// Sperre gewartet (`arbeit::mit_ki`); die anderen Seiten bleiben benutzbar.
#[tauri::command]
pub async fn bericht_text_schreiben(
    app: AppHandle,
    art: String,
    zeitraum: String,
    neu: bool,
) -> Antwort<Begleittext> {
    Ok(
        arbeit::mit_ki(&app, "Begleittext zum Bericht", move |h, heute| {
            berichte::text_schreiben(h, heute, &art, &zeitraum, neu)
        })
        .await?,
    )
}

/// Der Bericht als CSV (Werte aus dem Kern); der Mensch wählt den Ort. `None` = abgebrochen.
#[tauri::command]
pub async fn bericht_csv_speichern(
    app: AppHandle,
    programm: State<'_, Programm>,
    art: String,
    zeitraum: String,
) -> Antwort<Option<String>> {
    let datei = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        berichte::csv(&offen.haushalt, offen.heute(), &art, &zeitraum)?
    };
    speichern_mit_dialog(
        &app,
        "Bericht als Tabelle speichern",
        &datei.dateiname,
        ("Tabelle (CSV)", "csv"),
        datei.inhalt.as_bytes(),
    )
}
