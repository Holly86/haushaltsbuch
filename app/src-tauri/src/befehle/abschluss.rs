//! Befehle von P2 (siehe docs/PLAN-SCHRITT-2.md). Vertrag: app/src/vertrag/abschluss.ts.
//! Geld › Monatsabschluss. Hier wird nichts berechnet: Jeder Befehl reicht an `kern::abschluss`
//! weiter und antwortet mit der neuen Ansicht des Monats (samt Rückmeldung).

use kern::abschluss::{self, AbschlussAnsicht, NachtragEingabe};
use kern::{Ergebnis, Haushalt};
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Führt eine Änderung aus und liefert danach die Ansicht des Monats mit dem Satz der Änderung.
fn danach(
    programm: &State<'_, Programm>,
    monat: &str,
    aendern: impl FnOnce(&Haushalt, kern::plan::kalender::Monat, kern::datum::Tag) -> Ergebnis<String>,
) -> Antwort<AbschlussAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let m = abschluss::monat_lesen(monat)?;
    let meldung = aendern(&offen.haushalt, m, offen.heute())?;
    let mut ansicht = abschluss::ansicht(&offen.haushalt, Some(m), offen.heute())?;
    ansicht.meldung = Some(meldung);
    Ok(ansicht)
}

#[tauri::command]
pub async fn abschluss_ansicht(
    programm: State<'_, Programm>,
    monat: Option<String>,
) -> Antwort<AbschlussAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let m = match monat.as_deref() {
        Some(t) => Some(abschluss::monat_lesen(t)?),
        None => None,
    };
    if !offen.haushalt.ist_nur_lesend() {
        abschluss::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    }
    Ok(abschluss::ansicht(&offen.haushalt, m, offen.heute())?)
}

#[tauri::command]
pub async fn abschluss_abschliessen(
    programm: State<'_, Programm>,
    monat: String,
    ohne_nachweis: bool,
) -> Antwort<AbschlussAnsicht> {
    danach(&programm, &monat, |h, m, heute| {
        abschluss::abschliessen(h, m, heute, ohne_nachweis)
    })
}

#[tauri::command]
pub async fn abschluss_wieder_oeffnen(
    programm: State<'_, Programm>,
    monat: String,
    grund: String,
) -> Antwort<AbschlussAnsicht> {
    danach(&programm, &monat, |h, m, _| {
        abschluss::wieder_oeffnen(h, m, &grund)
    })
}

#[tauri::command]
pub async fn abschluss_kontrollbuchung(
    programm: State<'_, Programm>,
    monat: String,
    konto_id: i64,
) -> Antwort<AbschlussAnsicht> {
    danach(&programm, &monat, |h, m, heute| {
        Ok(abschluss::kontrollbuchung(h, konto_id, m, heute)?.text)
    })
}

#[tauri::command]
pub async fn abschluss_bestand_zaehlen(
    programm: State<'_, Programm>,
    monat: String,
    konto_id: i64,
    betrag: String,
) -> Antwort<AbschlussAnsicht> {
    danach(&programm, &monat, |h, m, heute| {
        abschluss::bestand_zaehlen(h, konto_id, m, &betrag, heute)
    })
}

#[tauri::command]
pub async fn abschluss_nachtrag(
    programm: State<'_, Programm>,
    monat: String,
    nachtrag: NachtragEingabe,
) -> Antwort<AbschlussAnsicht> {
    danach(&programm, &monat, |h, _, heute| {
        abschluss::nachtrag_erfassen(h, &nachtrag, heute)?;
        Ok("Nachtrag gebucht. Der abgeschlossene Monat zeigt ihn als begründete Differenz.".into())
    })
}

#[tauri::command]
pub async fn abschluss_begruenden(
    programm: State<'_, Programm>,
    monat: String,
    konto_id: i64,
    grund: String,
) -> Antwort<AbschlussAnsicht> {
    danach(&programm, &monat, |h, m, heute| {
        abschluss::begruenden(h, m, konto_id, &grund, heute)
    })
}

#[tauri::command]
pub async fn abschluss_beleg_nicht_noetig(
    programm: State<'_, Programm>,
    monat: String,
    umsatz_id: i64,
) -> Antwort<AbschlussAnsicht> {
    danach(&programm, &monat, |h, _, _| {
        abschluss::beleg_nicht_noetig(h, umsatz_id)?;
        Ok("Vermerkt: Für diese Buchung ist kein Beleg nötig.".into())
    })
}
