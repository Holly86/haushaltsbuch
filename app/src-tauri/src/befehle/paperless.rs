//! Befehle von S4 · Paperless-ngx und PSD2 (siehe docs/PLAN-SCHRITT-3.md). Vertrag: app/src/vertrag/paperless.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.
//!
//! **Netzwerk nie unter der Sperre des Haushalts:** Befehle, die mit Paperless oder dem
//! PSD2-Dienst sprechen, lesen erst kurz den Auftrag (`programm.stand()`), geben die Sperre frei,
//! sprechen dann mit der Gegenstelle und tragen das Ergebnis mit einer neuen, kurzen Sperre ein.
//! Der Kern prüft beim Eintragen, dass noch derselbe Haushalt geöffnet ist.

use kern::Fehler;
use kern::paperless::{self, PaperlessAnsicht};
use kern::psd2::{self, Psd2Ansicht};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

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
    let stand = programm.stand();
    let Some(offen) = stand.offen.as_ref() else {
        return Ok(None);
    };
    paperless::eintragen(&offen.haushalt, abholung, jetzt()).map(Some)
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

// ── PSD2 ─────────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn psd2_ansicht(programm: State<'_, Programm>, konto_id: i64) -> Antwort<Psd2Ansicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(psd2::ansicht(&offen.haushalt, konto_id, offen.heute())?)
}

/// Schaltet PSD2 für ein Konto ein oder aus. Dabei geht nichts ins Netz.
/// T4: Konten mit eingeschaltetem PSD2-Dienst für die Karte „Umsätze abrufen“ im Eingang.
#[tauri::command]
pub async fn psd2_abruf_konten(programm: State<'_, Programm>) -> Antwort<Vec<psd2::AbrufKonto>> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(psd2::abruf_konten(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn psd2_schalten(
    programm: State<'_, Programm>,
    konto_id: i64,
    ein: bool,
) -> Antwort<Psd2Ansicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    if ein {
        psd2::einschalten(&offen.haushalt, konto_id)?;
    } else {
        psd2::ausschalten(&offen.haushalt, konto_id)?;
    }
    Ok(psd2::ansicht(&offen.haushalt, konto_id, offen.heute())?)
}

/// Setzt eine Einstellung `psd2.…`. Kennung und Schlüssel kommen nie zurück.
#[tauri::command]
pub async fn psd2_einstellung_setzen(
    programm: State<'_, Programm>,
    konto_id: i64,
    schluessel: String,
    wert: String,
) -> Antwort<Psd2Ansicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    psd2::einstellung_setzen(&offen.haushalt, &schluessel, &wert)?;
    Ok(psd2::ansicht(&offen.haushalt, konto_id, offen.heute())?)
}

#[tauri::command]
pub async fn psd2_bank_setzen(
    programm: State<'_, Programm>,
    konto_id: i64,
    bank: String,
    land: String,
) -> Antwort<Psd2Ansicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    psd2::bank_setzen(&offen.haushalt, konto_id, &bank, &land)?;
    Ok(psd2::ansicht(&offen.haushalt, konto_id, offen.heute())?)
}

/// Ergebnis einer Aktion als fertiger Satz, dazu die neue Ansicht.
#[derive(Serialize)]
pub struct Psd2Meldung {
    text: String,
    /// `gut`, `info` oder `achtung`.
    ton: &'static str,
    ansicht: Psd2Ansicht,
}

fn psd2_meldung(
    programm: &Programm,
    konto_id: i64,
    text: String,
    ton: &'static str,
) -> Antwort<Psd2Meldung> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(Psd2Meldung {
        text,
        ton,
        ansicht: psd2::ansicht(&offen.haushalt, konto_id, offen.heute())?,
    })
}

/// Fragt den Dienst nach der Adresse der Bank für die Zustimmung und öffnet sie im Browser.
#[tauri::command]
pub async fn psd2_zustimmung_beginnen(
    app: AppHandle,
    programm: State<'_, Programm>,
    konto_id: i64,
) -> Antwort<Psd2Meldung> {
    let auftrag = {
        let stand = programm.stand();
        psd2::zustimmung_auftrag(&stand.offen()?.haushalt, konto_id, jetzt())?
    };
    // Ohne Sperre: das Gespräch mit dem Dienst.
    let begonnen = match psd2::zustimmung_beginnen(&auftrag) {
        Ok(b) => b,
        Err(text) => return psd2_meldung(&programm, konto_id, text, "achtung"),
    };
    {
        let stand = programm.stand();
        psd2::zustimmung_eintragen(&stand.offen()?.haushalt, &begonnen)?;
    }
    let geoeffnet = app
        .opener()
        .open_url(&begonnen.adresse, None::<&str>)
        .is_ok();
    psd2_meldung(
        &programm,
        konto_id,
        if geoeffnet {
            "Die Seite Ihrer Bank ist im Browser geöffnet. Bitte dort zustimmen und danach die Adresse einfügen, auf der Sie landen.".into()
        } else {
            "Der Browser ließ sich nicht öffnen. Bitte die Adresse unten kopieren und selbst im Browser öffnen.".into()
        },
        "info",
    )
}

/// Öffnet die Adresse der laufenden Zustimmung noch einmal im Browser.
#[tauri::command]
pub async fn psd2_zustimmung_oeffnen(
    app: AppHandle,
    programm: State<'_, Programm>,
    konto_id: i64,
) -> Antwort<()> {
    let adresse = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        psd2::ansicht(&offen.haushalt, konto_id, offen.heute())?.zustimmung_adresse
    };
    let adresse = adresse.ok_or_else(|| {
        Fehler::Ungueltig("Für dieses Konto läuft gerade keine Zustimmung.".into())
    })?;
    app.opener()
        .open_url(&adresse, None::<&str>)
        .map_err(|_| Fehler::Ungueltig("Der Browser ließ sich nicht öffnen.".into()))?;
    Ok(())
}

/// Nimmt die eingefügte Rückkehr-Adresse (oder den Code) und holt damit die Sitzung beim Dienst.
#[tauri::command]
pub async fn psd2_code_eintragen(
    programm: State<'_, Programm>,
    konto_id: i64,
    eingabe: String,
) -> Antwort<Psd2Meldung> {
    let auftrag = {
        let stand = programm.stand();
        psd2::code_auftrag(&stand.offen()?.haushalt, konto_id, &eingabe, jetzt())?
    };
    let geholt = match psd2::sitzung_holen(&auftrag) {
        Ok(g) => g,
        Err(text) => return psd2_meldung(&programm, konto_id, text, "achtung"),
    };
    let text = {
        let stand = programm.stand();
        psd2::sitzung_eintragen(&stand.offen()?.haushalt, &geholt)?
    };
    psd2_meldung(&programm, konto_id, text, "gut")
}

/// Ruft Umsätze und Kontostand ab und bucht sie (Herkunft „abruf“).
#[tauri::command]
pub async fn psd2_abrufen(programm: State<'_, Programm>, konto_id: i64) -> Antwort<Psd2Meldung> {
    let auftrag = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        psd2::abruf_auftrag(&offen.haushalt, konto_id, offen.heute(), jetzt())?
    };
    let abgerufen = match psd2::abrufen(&auftrag) {
        Ok(a) => a,
        Err(text) => return psd2_meldung(&programm, konto_id, text, "achtung"),
    };
    let text = {
        let stand = programm.stand();
        psd2::abruf_eintragen(&stand.offen()?.haushalt, abgerufen)?
    };
    psd2_meldung(&programm, konto_id, text, "gut")
}
