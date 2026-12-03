//! Befehle von S4 · Paperless-ngx (siehe docs/PLAN-SCHRITT-3.md). Vertrag: app/src/vertrag/paperless.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.
//!
//! **Netzwerk nie unter der Sperre des Haushalts:** Befehle, die mit Paperless sprechen, lesen
//! erst kurz den Auftrag (`programm.stand()`), geben die Sperre frei, sprechen dann mit der Gegenstelle und tragen das Ergebnis mit einer neuen, kurzen Sperre ein.
//! Der Kern prüft beim Eintragen, dass noch derselbe Haushalt geöffnet ist.

use kern::Fehler;
use kern::paperless::{self, PaperlessAnsicht};
use serde::Serialize;
use tauri::State;

use super::Antwort;
use crate::sitzung::{Programm, jetzt};

// ── Paperless ────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn paperless_ansicht(programm: State<'_, Programm>) -> Antwort<PaperlessAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(paperless::ansicht(&offen.haushalt, jetzt())?)
}

/// Setzt eine Einstellung `paperless.…`. Das Token kommt nie zurück – nur „eingetragen“.
#[tauri::command]
pub async fn paperless_einstellung_setzen(
    programm: State<'_, Programm>,
    schluessel: String,
    wert: String,
) -> Antwort<PaperlessAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    paperless::einstellung_setzen(&offen.haushalt, &schluessel, &wert, jetzt())?;
    Ok(paperless::ansicht(&offen.haushalt, jetzt())?)
}

#[tauri::command]
pub async fn paperless_typ_zuordnen(
    programm: State<'_, Programm>,
    typ_id: i64,
    art: String,
) -> Antwort<PaperlessAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    paperless::typ_zuordnen(&offen.haushalt, typ_id, &art)?;
    Ok(paperless::ansicht(&offen.haushalt, jetzt())?)
}

/// Ergebnis einer Aktion als fertiger Satz, dazu die neue Ansicht.
#[derive(Serialize)]
pub struct PaperlessMeldung {
    text: String,
    /// `gut`, `info` oder `achtung`.
    ton: &'static str,
    ansicht: PaperlessAnsicht,
}

/// Fragt Paperless nach der Zahl der Dokumente und den Dokumenttypen (nur lesend).
#[tauri::command]
pub async fn paperless_verbindung_pruefen(
    programm: State<'_, Programm>,
) -> Antwort<PaperlessMeldung> {
    let auftrag = {
        let stand = programm.stand();
        paperless::pruef_auftrag(&stand.offen()?.haushalt)?
    };
    // Ohne Sperre: das Gespräch mit Paperless.
    let pruefung = paperless::pruefen(&auftrag);
    let stand = programm.stand();
    let offen = stand.offen()?;
    if !offen.haushalt.ist_nur_lesend() {
        paperless::pruefung_eintragen(&offen.haushalt, &pruefung, jetzt())?;
    }
    Ok(PaperlessMeldung {
        text: pruefung.text.clone(),
        ton: if pruefung.in_ordnung {
            "gut"
        } else {
            "achtung"
        },
        ansicht: paperless::ansicht(&offen.haushalt, jetzt())?,
    })
}

/// Ein Durchgang Abholen. `None`, wenn nichts zu tun war.
fn durchgang(
    programm: &Programm,
    sofort: bool,
    auch_beispiel: bool,
) -> Result<Option<paperless::Abholbericht>, Fehler> {
    let auftrag = {
        let stand = programm.stand();
        let Some(offen) = stand.offen.as_ref() else {
            return Ok(None);
        };
        // Der Beispielhaushalt holt nie von selbst etwas aus dem Netz.
        if offen.beispiel && !auch_beispiel {
            return Ok(None);
        }
        paperless::auftrag(&offen.haushalt, jetzt(), sofort)?
    };
    let Some(auftrag) = auftrag else {
        return Ok(None);
    };
    // Ohne Sperre: das Gespräch mit Paperless (kann dauern).
    let abholung = paperless::abholen(&auftrag);
    // Review 3: Fragt das Ablegen die KI (Dokumentart, Beleg …), wird ohne Sperre gewartet.
    crate::arbeit::im_hintergrund(programm, "Paperless", |h, _| {
        paperless::eintragen(h, abholung.clone(), jetzt())
    })
}

/// Für den Faden in lib.rs: holt ab, wenn der eingestellte Abstand um ist – und gleich weiter,
/// solange Paperless noch mehr hat. Rückgabe: Es kam etwas Neues in den Eingang.
pub fn regelmaessig_abholen(programm: &Programm) -> bool {
    let mut neues = false;
    let mut sofort = false;
    // Höchstens einige Durchgänge am Stück; der Rest folgt beim nächsten Mal.
    for _ in 0..10 {
        match durchgang(programm, sofort, false) {
            Ok(Some(bericht)) => {
                neues |= bericht.neu > 0;
                if !bericht.mehr {
                    break;
                }
                sofort = true;
            }
            _ => break,
        }
    }
    neues
}

/// „Jetzt nachsehen“: ein Durchgang sofort, ohne auf den Abstand zu warten.
#[tauri::command]
pub async fn paperless_jetzt_abholen(programm: State<'_, Programm>) -> Antwort<PaperlessMeldung> {
    let bericht = durchgang(&programm, true, true)?;
    let stand = programm.stand();
    let offen = stand.offen()?;
    let (text, ton) = match bericht {
        Some(b) if b.mehr => (
            format!(
                "{} Paperless hat noch mehr; der Rest folgt gleich von selbst.",
                b.text
            ),
            b.ton,
        ),
        Some(b) => (b.text, b.ton),
        None => (
            "Es wurde nichts abgeholt: Das Abholen ist ausgeschaltet oder es fehlen Angaben."
                .to_string(),
            "info",
        ),
    };
    Ok(PaperlessMeldung {
        text,
        ton,
        ansicht: paperless::ansicht(&offen.haushalt, jetzt())?,
    })
}
