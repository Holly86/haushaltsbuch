//! Befehle von R3 · Vorschläge aus Buchungen (docs/PLAN-SCHRITT-6.md).
//! Vertrag: app/src/vertrag/vorschlaege.ts.
//!
//! Hier wird nichts erkannt oder gerechnet: Funde, Vorlagen und Sätze kommen fertig aus
//! `kern::vorschlaege`. Angelegt wird nur, was der Mensch im Formular speichert.

use kern::hintergrund::{Anzeige, Ende};
use kern::ki;
use kern::vorschlaege::liste::{Angelegt, Sammelergebnis};
use kern::vorschlaege::{
    self, Folgefrage, UmbuchungEingabe, UmbuchungGeplant, Vorlage, VorschlaegeAnsicht,
};
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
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
pub async fn vorschlag_vorlage(app: AppHandle, aufgabe_id: i64, art: String) -> Antwort<Vorlage> {
    // Schritt 7 · Review 3: Planposten/Besitz ergänzt die KI beim Öffnen – ohne Sperre.
    Ok(arbeit::mit_ki(&app, "Vorschlag ergänzen", move |h, heute| {
        vorschlaege::vorlage(h, aufgabe_id, &art, heute)
    })
    .await?)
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

/// Schritt 7 · V: „Ausgewählte anlegen“ – jeder Vorschlag einzeln vorausgefüllt, ohne Dialog,
/// nur auf Klick des Menschen. Antwort: Satz und das Angelegte (für „Rückgängig“).
#[tauri::command]
pub async fn vorschlaege_anlegen(
    programm: State<'_, Programm>,
    aufgaben: Vec<i64>,
) -> Antwort<Sammelergebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vorschlaege::liste::ausgewaehlte_anlegen(
        &offen.haushalt,
        &aufgaben,
        offen.heute(),
    )?)
}

/// „Rückgängig“ nach „Ausgewählte anlegen“: Angelegtes entfernen, Vorschläge wieder öffnen.
#[tauri::command]
pub async fn vorschlaege_anlegen_rueckgaengig(
    programm: State<'_, Programm>,
    angelegt: Vec<Angelegt>,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(vorschlaege::liste::anlegen_zuruecknehmen(
        &stand.offen()?.haushalt,
        &angelegt,
    )?)
}

/// „Doch anzeigen“: ein als „kein Vertrag“ ausgeblendeter Vorschlag kommt wieder in die Liste.
#[tauri::command]
pub async fn vorschlag_zeigen(programm: State<'_, Programm>, herkunft: String) -> Antwort<String> {
    let stand = programm.stand();
    Ok(vorschlaege::liste::zeigen(
        &stand.offen()?.haushalt,
        &herkunft,
    )?)
}

/// „Mit KI einordnen“ (alle offenen Vertragsvorschläge oder nur `aufgaben`) – als Arbeit im
/// Hintergrund mit Fortschritt (Ereignis `ki-arbeit`); der Haushalt bleibt benutzbar.
#[tauri::command]
pub async fn vorschlaege_ki_einordnen(
    app: AppHandle,
    programm: State<'_, Programm>,
    aufgaben: Option<Vec<i64>>,
) -> Antwort<Anzeige> {
    let heute = programm.stand().offen()?.heute();
    Ok(arbeit::starten(
        &app,
        ki::vorschlag::EINORDNEN_TITEL,
        move |zugriff, melder| {
            let e = ki::vorschlag::einordnen(zugriff, melder, heute, aufgaben.as_deref(), false)?;
            Ok(Ende {
                titel: ki::vorschlag::EINORDNEN_TITEL.into(),
                text: e.text,
                ton: e.ton.into(),
                rueckfragen: 0,
            })
        },
    )?)
}
