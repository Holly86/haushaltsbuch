//! Befehle für die Oberfläche. Vertrag: app/src/vertrag.ts.
//!
//! Alle Befehle sind `async`, damit sie nicht im Fenster-Thread laufen
//! (sonst würde z. B. der Ordnerdialog das Fenster einfrieren).

use kern::ansicht::{self, KontenAnsicht, SicherungsAnsicht, StartAnsicht};
use kern::sicherung::Pruefbericht;
use kern::{Fehler, einstellungen};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::sitzung::{Programm, SperrAnzeige, Zustand};

// Arbeitspakete Schritt 1: je eine Datei, eigene Befehle dort.
pub mod aufgaben; // AP4
pub mod buchungen; // AP3
pub mod eingang; // AP2
pub mod import; // AP1
pub mod plan; // AP5 (Schritt 2: P1 Planen)

// Schritt 2 (docs/PLAN-SCHRITT-2.md)
pub mod abschluss; // P2
pub mod besitz; // P4
pub mod ki; // P5
pub mod schreiben; // AP0
pub mod vertraege; // P3

// Schritt 3 (docs/PLAN-SCHRITT-3.md)
pub mod betrieb; // S2
pub mod nebenkosten; // S5
pub mod paperless; // S4
pub mod steuermappe; // S1

// Schritt 4 (docs/PLAN-SCHRITT-4.md)
pub mod einstellungsseite; // T1 (Seite Einstellungen; `kern::einstellungen` ist schon importiert)
pub mod kurse; // T4
pub mod notfall; // T5

// Schritt 5 (docs/PLAN-SCHRITT-5.md)
pub mod ordner; // U3

// Schritt 6 (docs/PLAN-SCHRITT-6.md)
pub mod speicherort; // R2

pub mod vorschlaege; // R3

// Schritt 7 (docs/PLAN-SCHRITT-7.md)
pub mod auswertung; // A

// Schritt 8 (docs/PLAN-SCHRITT-8.md)
pub mod assistent;
pub mod befehlsleiste; // Schritt 10 · B2b
pub mod jahresabschluss; // J // A

// Schritt 10 (docs/PLAN-SCHRITT-10.md) · V
pub mod handy_bons; // Bons vom Handy
pub mod kalender; // Kalender-Datei (ICS)
pub mod vergleich; // Vergleich mit Durchschnittshaushalten

// Schritt 10 (docs/PLAN-SCHRITT-10.md)
pub mod konten; // C

// Schritt 10 (docs/PLAN-SCHRITT-10.md)
pub mod analyse; // I
pub mod berichte; // R

/// So sieht ein Fehler für die Oberfläche aus. `text` ist immer verständlich formuliert.
#[derive(Serialize)]
pub struct Fehlermeldung {
    art: &'static str,
    text: String,
    sperre: Option<SperrAnzeige>,
}

impl From<Fehler> for Fehlermeldung {
    fn from(f: Fehler) -> Self {
        let art = match &f {
            Fehler::FalschePassphrase => "falsche_passphrase",
            Fehler::Gesperrt { .. } => "gesperrt",
            Fehler::NurLesen => "nur_lesen",
            Fehler::Ungueltig(_) | Fehler::PassphraseZuKurz(_) | Fehler::DateiExistiertSchon(_) => {
                "ungueltig"
            }
            _ => "sonstiges",
        };
        let sperre = match &f {
            Fehler::Gesperrt {
                info,
                vermutlich_veraltet,
            } => Some(SperrAnzeige {
                pc: info.pc.clone(),
                benutzer: info.benutzer.clone(),
                seit: info.seit_anzeige(),
                vermutlich_veraltet: *vermutlich_veraltet,
            }),
            _ => None,
        };
        Fehlermeldung {
            art,
            text: f.to_string(),
            sperre,
        }
    }
}

pub type Antwort<T> = Result<T, Fehlermeldung>;

#[tauri::command]
pub async fn zustand(programm: State<'_, Programm>) -> Antwort<Zustand> {
    Ok(programm.stand().zustand())
}

#[tauri::command]
pub async fn entsperren(
    programm: State<'_, Programm>,
    passphrase: String,
    nur_lesen: bool,
) -> Antwort<Zustand> {
    let mut stand = programm.stand();
    stand.entsperren(&passphrase, nur_lesen)?;
    Ok(stand.zustand())
}

#[tauri::command]
pub async fn sperre_uebernehmen(
    programm: State<'_, Programm>,
    passphrase: String,
) -> Antwort<Zustand> {
    let mut stand = programm.stand();
    stand.sperre_uebernehmen(&passphrase)?;
    Ok(stand.zustand())
}

#[tauri::command]
pub async fn haushalt_anlegen(
    programm: State<'_, Programm>,
    name: String,
    passphrase: String,
) -> Antwort<Zustand> {
    let mut stand = programm.stand();
    stand.anlegen(&name, &passphrase)?;
    Ok(stand.zustand())
}

#[tauri::command]
pub async fn beispiel_oeffnen(programm: State<'_, Programm>) -> Antwort<Zustand> {
    let mut stand = programm.stand();
    stand.beispiel_oeffnen()?;
    Ok(stand.zustand())
}

#[tauri::command]
pub async fn sperren(programm: State<'_, Programm>) -> Antwort<Zustand> {
    let mut stand = programm.stand();
    stand.schliessen();
    Ok(stand.zustand())
}

#[tauri::command]
pub async fn start_ansicht(programm: State<'_, Programm>) -> Antwort<StartAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ansicht::start(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn konten_ansicht(programm: State<'_, Programm>) -> Antwort<KontenAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ansicht::konten(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn sicherung_ansicht(programm: State<'_, Programm>) -> Antwort<SicherungsAnsicht> {
    let stand = programm.stand();
    Ok(ansicht::sicherung(&stand.offen()?.haushalt)?)
}

#[tauri::command]
pub async fn sicherungsziel_waehlen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<Option<SicherungsAnsicht>> {
    {
        let stand = programm.stand();
        stand.offen()?.haushalt.schreibbar()?;
    }
    // Dialog ohne gehaltene Sperre öffnen; er kann lange offen sein.
    let gewaehlt = app
        .dialog()
        .file()
        .set_title("Ordner für die Sicherung wählen")
        .blocking_pick_folder();
    let Some(ordner) = gewaehlt else {
        return Ok(None);
    };
    let pfad = ordner
        .into_path()
        .map_err(|_| Fehler::Ungueltig("Dieser Ordner kann nicht verwendet werden.".into()))?;
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    einstellungen::setzen(haushalt, "sicherung.ziel", &pfad.display().to_string())?;
    Ok(Some(ansicht::sicherung(haushalt)?))
}

#[tauri::command]
pub async fn sicherung_erstellen(programm: State<'_, Programm>) -> Antwort<String> {
    let stand = programm.stand();
    let datei = stand.sichern()?;
    let name = datei
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(format!("Gesichert als {name}."))
}

#[tauri::command]
pub async fn sicherung_pruefen(programm: State<'_, Programm>) -> Antwort<Pruefbericht> {
    Ok(programm.stand().pruefen()?)
}

#[tauri::command]
pub async fn einstellung_setzen(
    programm: State<'_, Programm>,
    schluessel: String,
    wert: String,
) -> Antwort<SicherungsAnsicht> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    einstellungen::setzen(haushalt, &schluessel, &wert)?;
    Ok(ansicht::sicherung(haushalt)?)
}

#[tauri::command]
pub async fn ordner_oeffnen(app: AppHandle, programm: State<'_, Programm>) -> Antwort<()> {
    let ordner = {
        let stand = programm.stand();
        match stand.offen.as_ref() {
            Some(o) if !o.beispiel => o.haushalt.speicherort().parent().map(|p| p.to_path_buf()),
            _ => stand.speicherort.parent().map(|p| p.to_path_buf()),
        }
    };
    let ordner = ordner.ok_or_else(|| Fehler::Ungueltig("Kein Ordner gefunden.".into()))?;
    app.opener()
        .open_path(ordner.display().to_string(), None::<&str>)
        .map_err(|e| Fehler::Ungueltig(format!("Der Ordner ließ sich nicht öffnen: {e}")))?;
    Ok(())
}
