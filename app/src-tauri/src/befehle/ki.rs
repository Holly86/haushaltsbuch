//! Befehle von P5 (siehe docs/PLAN-SCHRITT-2.md). Vertrag: app/src/vertrag/ki.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an `kern::ki` weiter.

use kern::Fehler;
use kern::datum;
use kern::ki::{self, KategorisierErgebnis, KiAnsicht, Probe, Testergebnis};
use serde::Serialize;
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

#[tauri::command]
pub async fn ki_ansicht(programm: State<'_, Programm>) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

/// Setzt eine Einstellung der KI (`ki.…`). Der Schlüssel kommt nie zurück – nur „eingetragen“.
#[tauri::command]
pub async fn ki_einstellung_setzen(
    programm: State<'_, Programm>,
    schluessel: String,
    wert: String,
) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    ki::einstellung_setzen(&offen.haushalt, &schluessel, &wert)?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn ki_voreinstellung_waehlen(
    programm: State<'_, Programm>,
    kennung: String,
) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    ki::schwellen::voreinstellung_waehlen(&offen.haushalt, &kennung)?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn ki_schwelle_setzen(
    programm: State<'_, Programm>,
    aktion: String,
    modus: String,
    prozent: i64,
) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    ki::schwellen::schwelle_setzen(&offen.haushalt, &aktion, &modus, prozent)?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

#[derive(Serialize)]
pub struct KiTest {
    ergebnis: Testergebnis,
    ansicht: KiAnsicht,
}

/// Schickt eine winzige Frage ohne Haushaltsdaten an den Anbieter.
#[tauri::command]
pub async fn ki_verbindung_testen(programm: State<'_, Programm>) -> Antwort<KiTest> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let ergebnis = ki::verbindung_testen(&offen.haushalt, offen.heute())?;
    Ok(KiTest {
        ergebnis,
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}

#[derive(Serialize)]
pub struct KiKategorisiert {
    ergebnis: KategorisierErgebnis,
    ansicht: KiAnsicht,
}

/// „Jetzt Buchungen ohne Kategorie vorschlagen lassen“. `von`/`bis` als JJJJ-MM-TT oder leer.
#[tauri::command]
pub async fn ki_kategorien_vorschlagen(
    programm: State<'_, Programm>,
    von: Option<String>,
    bis: Option<String>,
) -> Antwort<KiKategorisiert> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let tag = |text: Option<String>| match text.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) => datum::lesen(t)
            .map(Some)
            .ok_or_else(|| Fehler::Ungueltig("Bitte ein gültiges Datum angeben.".into())),
    };
    let ergebnis =
        ki::kategorien_vorschlagen(&offen.haushalt, offen.heute(), tag(von)?, tag(bis)?)?;
    Ok(KiKategorisiert {
        ergebnis,
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}

/// „So würde gesendet“: schwärzt einen Text zur Probe. Es wird nichts gesendet.
#[tauri::command]
pub async fn ki_schwaerzen_probe(programm: State<'_, Programm>, text: String) -> Antwort<Probe> {
    let stand = programm.stand();
    Ok(ki::schwaerzen_probe(&stand.offen()?.haushalt, &text)?)
}

#[derive(Serialize)]
pub struct KiVorbereitet {
    ergebnis: ki::Vorbereitet,
    ansicht: KiAnsicht,
}

/// S5: „Offenes mit der KI vorbereiten“ – Rückfragen zu Belegen, wartende Zahlungen, unbekannte
/// Nebenkosten-Posten einmal an die KI geben. Ohne KI bleibt alles als Rückfrage.
#[tauri::command]
pub async fn ki_offenes_vorbereiten(programm: State<'_, Programm>) -> Antwort<KiVorbereitet> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let ergebnis = ki::offenes_vorbereiten(&offen.haushalt, offen.heute())?;
    Ok(KiVorbereitet {
        ergebnis,
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}
