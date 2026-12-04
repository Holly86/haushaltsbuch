//! Befehle von AP4 (siehe docs/PLAN-SCHRITT-1.md). Vertrag: app/src/vertrag/aufgaben.ts.
//! „Zu erledigen“, Dialog „+ Neu“ und Einstellungen › Konten und Banken.
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an `kern::erfassen` weiter.

use kern::aufgaben;
use kern::datei::Quelle;
use kern::erfassen::{
    self, BankzeichenAnsicht, BuchungEingabe, Erfasst, KontenVerwaltung, KontoEingabe, NeuAnsicht,
    Speicherergebnis, UmbuchungEingabe, ZuErledigenAnsicht,
};
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

#[tauri::command]
pub async fn zu_erledigen_ansicht(programm: State<'_, Programm>) -> Antwort<ZuErledigenAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::zu_erledigen(&offen.haushalt, offen.heute())?)
}

/// Ein-Klick-Antwort. `antwort` = None erledigt eine Aufgabe ohne Antwortknöpfe.
///
/// Schritt 7 · Review 3: Eine Antwort kann Folgeschritte mit der KI auslösen (z. B. ein Dokument im
/// Eingang neu einordnen); gewartet wird ohne Sperre.
#[tauri::command]
pub async fn aufgabe_beantworten(
    app: AppHandle,
    id: i64,
    antwort: Option<String>,
) -> Antwort<ZuErledigenAnsicht> {
    let ansicht = arbeit::mit_ki(&app, "Antwort übernehmen", move |h, heute| {
        aufgaben::beantworten(h, id, antwort.as_deref(), Quelle::Hand)?;
        erfassen::zu_erledigen(h, heute)
    })
    .await?;
    // Schritt 8 · E: „Jetzt einordnen“ (oder eine Antwort, die einen Auszug bucht) startet den Lauf.
    arbeit::nach_dem_einlesen(&app);
    Ok(ansicht)
}

#[tauri::command]
pub async fn neu_ansicht(programm: State<'_, Programm>) -> Antwort<NeuAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::neu_ansicht(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn buchung_erfassen(
    programm: State<'_, Programm>,
    buchung: BuchungEingabe,
) -> Antwort<Erfasst> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::buchung_erfassen(
        &offen.haushalt,
        &buchung,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn umbuchung_erfassen(
    programm: State<'_, Programm>,
    umbuchung: UmbuchungEingabe,
) -> Antwort<Erfasst> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::umbuchung_erfassen(
        &offen.haushalt,
        &umbuchung,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn konten_verwaltung(programm: State<'_, Programm>) -> Antwort<KontenVerwaltung> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::konten_verwaltung(&offen.haushalt, offen.heute())?)
}

/// Schritt 7 · B: Bankzeichen und eigene Bilder aller Konten.
#[tauri::command]
pub async fn bankzeichen_ansicht(programm: State<'_, Programm>) -> Antwort<BankzeichenAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::bankzeichen_ansicht(&offen.haushalt)?)
}

#[tauri::command]
pub async fn konto_speichern(
    programm: State<'_, Programm>,
    id: Option<i64>,
    konto: KontoEingabe,
    bestaetigt: bool,
) -> Antwort<Speicherergebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::konto_speichern(
        &offen.haushalt,
        id,
        &konto,
        bestaetigt,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn konto_aufloesen(programm: State<'_, Programm>, id: i64) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(erfassen::konto_aufloesen(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn konto_wieder_oeffnen(programm: State<'_, Programm>, id: i64) -> Antwort<String> {
    let stand = programm.stand();
    Ok(erfassen::konto_wieder_oeffnen(
        &stand.offen()?.haushalt,
        id,
    )?)
}

#[tauri::command]
pub async fn konto_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<String> {
    let stand = programm.stand();
    Ok(erfassen::konto_loeschen(&stand.offen()?.haushalt, id)?)
}

/// `richtung`: „oben“ oder „unten“.
#[tauri::command]
pub async fn konto_verschieben(
    programm: State<'_, Programm>,
    id: i64,
    richtung: String,
) -> Antwort<KontenVerwaltung> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    erfassen::konto_verschieben(&offen.haushalt, id, richtung == "oben")?;
    Ok(erfassen::konten_verwaltung(&offen.haushalt, offen.heute())?)
}
