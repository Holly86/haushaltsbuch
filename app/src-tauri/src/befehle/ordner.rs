//! Befehle von U3 · Beobachteter Ordner (siehe docs/PLAN-SCHRITT-5.md). Vertrag: app/src/vertrag/ordner.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.
//!
//! **Der Ordner wird nie unter der Sperre des Haushalts gelesen** (ein Netzlaufwerk kann hängen):
//! Erst kurz den Auftrag lesen (`programm.stand()`), die Sperre freigeben, dann in den Ordner
//! sehen und das Ergebnis mit einer neuen, kurzen Sperre eintragen. Der Kern prüft beim
//! Eintragen, dass noch derselbe Haushalt und derselbe Ordner gelten.

use kern::Fehler;
use kern::ordner::{self, OrdnerAnsicht};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::Antwort;
use crate::sitzung::{Programm, jetzt};

#[tauri::command]
pub async fn ordner_ansicht(programm: State<'_, Programm>) -> Antwort<OrdnerAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ordner::ansicht(&offen.haushalt, jetzt())?)
}

/// Setzt eine Einstellung `ordner.…`.
#[tauri::command]
pub async fn ordner_einstellung_setzen(
    programm: State<'_, Programm>,
    schluessel: String,
    wert: String,
) -> Antwort<OrdnerAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    ordner::einstellung_setzen(&offen.haushalt, &schluessel, &wert, jetzt())?;
    Ok(ordner::ansicht(&offen.haushalt, jetzt())?)
}

/// Öffnet den Ordnerdialog von Windows und merkt den gewählten Ordner. `None` = abgebrochen.
#[tauri::command]
pub async fn ordner_waehlen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<Option<OrdnerAnsicht>> {
    {
        let stand = programm.stand();
        stand.offen()?.haushalt.schreibbar()?;
    }
    // Dialog ohne gehaltene Sperre öffnen; er kann lange offen sein.
    let gewaehlt = app
        .dialog()
        .file()
        .set_title("Ordner wählen, der beobachtet werden soll")
        .blocking_pick_folder();
    let Some(gewaehlt) = gewaehlt else {
        return Ok(None);
    };
    let pfad = gewaehlt
        .into_path()
        .map_err(|_| Fehler::Ungueltig("Dieser Ordner kann nicht verwendet werden.".into()))?;
    let stand = programm.stand();
    let offen = stand.offen()?;
    ordner::einstellung_setzen(
        &offen.haushalt,
        "ordner.pfad",
        &pfad.display().to_string(),
        jetzt(),
    )?;
    Ok(Some(ordner::ansicht(&offen.haushalt, jetzt())?))
}

/// Ergebnis einer Aktion als fertiger Satz, dazu die neue Ansicht.
#[derive(Serialize)]
pub struct OrdnerMeldung {
    text: String,
    /// `gut`, `info` oder `achtung`.
    ton: &'static str,
    ansicht: OrdnerAnsicht,
}

/// Ein Durchgang Nachsehen. `None`, wenn nichts zu tun war.
/// Der Beispielhaushalt übernimmt nie etwas aus einem Ordner dieses Rechners.
fn durchgang(programm: &Programm, sofort: bool) -> Result<Option<ordner::Bericht>, Fehler> {
    let auftrag = {
        let stand = programm.stand();
        let Some(offen) = stand.offen.as_ref() else {
            return Ok(None);
        };
        if offen.beispiel {
            return Ok(None);
        }
        ordner::auftrag(&offen.haushalt, jetzt(), sofort)?
    };
    let Some(auftrag) = auftrag else {
        return Ok(None);
    };
    // Ohne Sperre: der Blick in den Ordner (kann dauern, z. B. Netzlaufwerk).
    let fund = ordner::nachsehen(&auftrag);
    // Review 3: Fragt das Ablegen die KI (Dokumentart, Beleg …), wird ohne Sperre gewartet.
    crate::arbeit::im_hintergrund(programm, "Ordner", |h, _| {
        ordner::eintragen(h, fund.clone(), jetzt())
    })
}

/// Für den Faden in lib.rs: sieht nach, wenn der eingestellte Abstand um ist – und gleich weiter,
/// solange noch mehr im Ordner liegt. Rückgabe: Es kam etwas Neues in den Eingang.
pub fn regelmaessig_nachsehen(programm: &Programm) -> bool {
    let mut neues = false;
    // Höchstens einige Durchgänge am Stück; der Rest folgt beim nächsten Mal.
    for _ in 0..10 {
        match durchgang(programm, false) {
            Ok(Some(bericht)) => {
                neues |= bericht.neu > 0;
                if !bericht.mehr {
                    break;
                }
            }
            _ => break,
        }
    }
    neues
}

fn meldung(programm: &Programm, bericht: Option<ordner::Bericht>) -> Antwort<OrdnerMeldung> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let (text, ton) = match bericht {
        Some(b) if b.mehr => (
            format!(
                "{} Im Ordner liegt noch mehr; der Rest folgt gleich von selbst.",
                b.text
            ),
            b.ton,
        ),
        Some(b) => (b.text, b.ton),
        None if offen.beispiel => (
            "Im Beispielhaushalt wird nichts aus einem Ordner übernommen.".to_string(),
            "info",
        ),
        None => (
            "Es wurde nicht nachgesehen: Das Beobachten ist ausgeschaltet oder es ist kein Ordner gewählt."
                .to_string(),
            "info",
        ),
    };
    Ok(OrdnerMeldung {
        text,
        ton,
        ansicht: ordner::ansicht(&offen.haushalt, jetzt())?,
    })
}

/// „Jetzt nachsehen“: ein Durchgang sofort, ohne auf den Abstand zu warten.
#[tauri::command]
pub async fn ordner_jetzt_nachsehen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<OrdnerMeldung> {
    let bericht = durchgang(&programm, true)?;
    crate::arbeit::nach_dem_einlesen(&app); // Schritt 8 · E
    meldung(&programm, bericht)
}

/// „Auch vorhandene übernehmen“: einmalig auch, was schon vor dem Einschalten im Ordner lag –
/// und gleich ein erster Durchgang.
#[tauri::command]
pub async fn ordner_vorhandene_uebernehmen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<OrdnerMeldung> {
    let beispiel = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        if !offen.beispiel {
            ordner::vorhandene_vormerken(&offen.haushalt)?;
        }
        offen.beispiel
    };
    let bericht = if beispiel {
        None
    } else {
        durchgang(&programm, true)?
    };
    crate::arbeit::nach_dem_einlesen(&app); // Schritt 8 · E
    meldung(&programm, bericht)
}
