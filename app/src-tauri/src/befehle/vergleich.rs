//! Befehle von Schritt 10 · V: Vergleich mit Durchschnittshaushalten.
//! Vertrag: app/src/vertrag/vergleich.ts. Hier wird nichts gerechnet – alles kommt aus
//! `kern::vergleich`.

use kern::kategorien::verwaltung::{self, KategorienAnsicht};
use kern::vergleich::{self, VergleichAnsicht};
use serde::Serialize;
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Ergebnis einer Änderung: fertiger Meldungstext und die neue Ansicht.
#[derive(Serialize)]
pub struct Geaendert<T> {
    meldung: String,
    daten: T,
}

#[tauri::command]
pub async fn durchschnitt_ansicht(programm: State<'_, Programm>) -> Antwort<VergleichAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vergleich::ansicht(&offen.haushalt, offen.heute())?)
}

/// Personen im Haushalt („1“ bis „5“, „0“ = nicht angegeben).
#[tauri::command]
pub async fn durchschnitt_groesse_setzen(
    programm: State<'_, Programm>,
    wert: String,
) -> Antwort<Geaendert<VergleichAnsicht>> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let meldung = vergleich::haushaltsgroesse_setzen(&offen.haushalt, &wert)?;
    Ok(Geaendert {
        meldung,
        daten: vergleich::ansicht(&offen.haushalt, offen.heute())?,
    })
}

/// „Bereich für den Vergleich“ einer Kategorie (leer = Standard). Antwort wie die übrigen
/// Änderungen unter System › Kategorien und Regeln.
#[tauri::command]
pub async fn kategorie_vergleich_setzen(
    programm: State<'_, Programm>,
    id: i64,
    bereich: String,
) -> Antwort<Geaendert<KategorienAnsicht>> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let meldung = vergleich::zuordnung_setzen(haushalt, id, &bereich)?;
    Ok(Geaendert {
        meldung,
        daten: verwaltung::ansicht(haushalt)?,
    })
}
