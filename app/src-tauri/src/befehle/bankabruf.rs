//! Befehle von S3 · Bankabruf (FinTS) (siehe docs/PLAN-SCHRITT-3.md). Vertrag: app/src/vertrag/bankabruf.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an `kern::bankabruf` weiter.
//!
//! Netzwerk nie unter der Sperre des Haushalts: Auftrag lesen (kurz gesperrt) → Dialog mit der Bank
//! (ohne Sperre) → Ergebnis eintragen (kurz gesperrt). Will die Bank eine TAN oder eine Freigabe in
//! der App, bleibt der Dialog hier in [`LAUFEND`] offen – höchstens `fints.tan_warten_minuten`,
//! danach wird er verworfen (die PIN wird dabei im Speicher überschrieben).

use std::sync::{Mutex, MutexGuard};

use kern::Fehler;
use kern::bankabruf::{
    self, AbrufAnsicht, AbrufSchritt, BankzugangAnsicht, BankzugangEingabe, Geheim, Laufend,
    Schritt,
};
use serde::Serialize;
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Der eine offene Dialog mit einer Bank (TAN-Rückfrage).
static LAUFEND: Mutex<Option<Laufend>> = Mutex::new(None);

fn laufend() -> MutexGuard<'static, Option<Laufend>> {
    LAUFEND.lock().unwrap_or_else(|e| e.into_inner())
}

/// Verwirft einen abgelaufenen Dialog. Die Bank bekommt (ohne Sperre) noch ein Dialogende.
fn aufraeumen() {
    let alt = {
        let mut l = laufend();
        if l.as_ref().is_some_and(Laufend::abgelaufen) {
            l.take()
        } else {
            None
        }
    };
    if let Some(alt) = alt {
        alt.abbrechen();
    }
}

#[derive(Serialize)]
pub struct Gespeichert {
    text: String,
    ansicht: BankzugangAnsicht,
}

#[tauri::command]
pub async fn bankabruf_ansicht(programm: State<'_, Programm>) -> Antwort<AbrufAnsicht> {
    aufraeumen();
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(bankabruf::abruf_ansicht(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn bankzugang_ansicht(
    programm: State<'_, Programm>,
    konto_id: i64,
) -> Antwort<BankzugangAnsicht> {
    let stand = programm.stand();
    Ok(bankabruf::bankzugang_ansicht(
        &stand.offen()?.haushalt,
        konto_id,
    )?)
}

#[tauri::command]
pub async fn bankzugang_speichern(
    programm: State<'_, Programm>,
    konto_id: i64,
    zugang: BankzugangEingabe,
) -> Antwort<Gespeichert> {
    let stand = programm.stand();
    let h = &stand.offen()?.haushalt;
    let text = bankabruf::zugang_speichern(h, konto_id, &zugang)?;
    Ok(Gespeichert {
        text,
        ansicht: bankabruf::bankzugang_ansicht(h, konto_id)?,
    })
}

#[tauri::command]
pub async fn bankzugang_entfernen(
    programm: State<'_, Programm>,
    konto_id: i64,
) -> Antwort<Gespeichert> {
    let stand = programm.stand();
    let h = &stand.offen()?.haushalt;
    let text = bankabruf::zugang_entfernen(h, konto_id)?;
    Ok(Gespeichert {
        text,
        ansicht: bankabruf::bankzugang_ansicht(h, konto_id)?,
    })
}

/// Produktregistrierungsnummer (geheim). Kommt nie zurück – nur „eingetragen“.
#[tauri::command]
pub async fn bankabruf_produktnummer_setzen(
    programm: State<'_, Programm>,
    konto_id: i64,
    wert: String,
) -> Antwort<Gespeichert> {
    let stand = programm.stand();
    let h = &stand.offen()?.haushalt;
    let text = bankabruf::produktnummer_setzen(h, &wert)?;
    Ok(Gespeichert {
        text,
        ansicht: bankabruf::bankzugang_ansicht(h, konto_id)?,
    })
}

/// Trägt das Ergebnis ein (kurz gesperrt) oder merkt den offenen Dialog für die Rückfrage.
fn weiterreichen(programm: &State<'_, Programm>, schritt: Schritt) -> Antwort<AbrufSchritt> {
    match schritt {
        Schritt::Frage(l, frage) => {
            let anzeige = AbrufSchritt::frage(&l.kopf, &frage);
            let warten = l.kopf.warten;
            *laufend() = Some(l);
            // Bleibt die Rückfrage liegen, wird sie nach dem Zeitlimit verworfen.
            std::thread::spawn(move || {
                std::thread::sleep(warten + std::time::Duration::from_secs(1));
                aufraeumen();
            });
            Ok(anzeige)
        }
        Schritt::Fertig(kopf, ergebnis) => {
            let stand = programm.stand();
            let offen = stand.offen()?;
            let bericht = bankabruf::eintragen(&offen.haushalt, offen.heute(), &kopf, &ergebnis)?;
            Ok(AbrufSchritt::Fertig { bericht })
        }
    }
}

/// Startet den Abruf (oder nur „Verbindung prüfen“) für alle Konten der Anmeldung dieses Kontos.
#[tauri::command]
pub async fn bankabruf_starten(
    programm: State<'_, Programm>,
    konto_id: i64,
    pin: String,
    nur_pruefen: bool,
) -> Antwort<AbrufSchritt> {
    let pin = Geheim::from(pin);
    let alt = laufend().take();
    if let Some(alt) = alt {
        alt.abbrechen();
    }
    let auftrag = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        bankabruf::auftrag_lesen(&offen.haushalt, offen.heute(), konto_id, nur_pruefen)?
    };
    let schritt = bankabruf::starten(auftrag, pin)?;
    weiterreichen(&programm, schritt)
}

fn offener_dialog() -> Result<Laufend, Fehler> {
    let l = laufend().take().ok_or_else(|| {
        Fehler::Ungueltig(
            "Es wartet keine Rückfrage der Bank (mehr). Bitte den Abruf neu starten.".into(),
        )
    })?;
    if l.abgelaufen() {
        l.abbrechen();
        return Err(Fehler::Ungueltig(
            "Die Rückfrage der Bank ist abgelaufen. Bitte den Abruf neu starten.".into(),
        ));
    }
    Ok(l)
}

#[tauri::command]
pub async fn bankabruf_tan(programm: State<'_, Programm>, tan: String) -> Antwort<AbrufSchritt> {
    let tan = Geheim::from(tan);
    let schritt = offener_dialog()?.tan(tan)?;
    weiterreichen(&programm, schritt)
}

/// Bei Freigabe in der App: nachfragen, ob die Freigabe erfolgt ist.
#[tauri::command]
pub async fn bankabruf_weiter(programm: State<'_, Programm>) -> Antwort<AbrufSchritt> {
    let schritt = offener_dialog()?.weiter()?;
    weiterreichen(&programm, schritt)
}

#[tauri::command]
pub async fn bankabruf_abbrechen() -> Antwort<()> {
    let alt = laufend().take();
    if let Some(alt) = alt {
        alt.abbrechen();
    }
    Ok(())
}
