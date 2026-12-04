//! Befehle von AP2 (siehe docs/PLAN-SCHRITT-1.md). Vertrag: app/src/vertrag/eingang.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//!
//! Dateien liest immer der Kern: Die Oberfläche übergibt nur Pfade (Ziehen ins Fenster)
//! oder lässt den Dateidialog von Windows öffnen.

use std::path::PathBuf;

use kern::datei::Quelle;
use kern::eingang::{self, EingangAnsicht, Meldung};
use kern::{Fehler, aufgaben};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// Unterordner im Temp-Ordner von Windows für „Original öffnen“.
const ORIGINALE_ORDNER: &str = "haushaltsbuch-originale";

#[tauri::command]
pub async fn eingang_ansicht(programm: State<'_, Programm>) -> Antwort<EingangAnsicht> {
    let stand = programm.stand();
    Ok(eingang::ansicht(&stand.offen()?.haushalt)?)
}

/// Dateien, die ins Fenster gezogen wurden.
///
/// Schritt 7 · Review 3: Fragt das Ablegen die KI (Dokumentart, Beleg, Zählerfoto …), wird ohne
/// Sperre gewartet (`arbeit::mit_ki`).
#[tauri::command]
pub async fn eingang_pfade_aufnehmen(app: AppHandle, pfade: Vec<String>) -> Antwort<Vec<Meldung>> {
    let pfade: Vec<PathBuf> = pfade.into_iter().map(PathBuf::from).collect();
    Ok(aufnehmen(&app, pfade).await?)
}

async fn aufnehmen(app: &AppHandle, pfade: Vec<PathBuf>) -> Result<Vec<Meldung>, Fehler> {
    let meldungen = arbeit::mit_ki(app, "Dokumente einlesen", move |h, _| {
        eingang::aufnehmen_von_pfaden(h, &pfade)
    })
    .await?;
    // Schritt 8 · E: Neue Buchungen? Dann ordnet die KI sie jetzt im Hintergrund ein (oder fragt).
    arbeit::nach_dem_einlesen(app);
    Ok(meldungen)
}

/// Öffnet den Dateidialog von Windows (mehrere Dateien möglich). `None` = abgebrochen.
#[tauri::command]
pub async fn eingang_dateien_waehlen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<Option<Vec<Meldung>>> {
    {
        let stand = programm.stand();
        stand.offen()?.haushalt.schreibbar()?;
    }
    // Dialog ohne gehaltene Sperre öffnen; er kann lange offen sein.
    let gewaehlt = app
        .dialog()
        .file()
        .set_title("Dokumente für den Eingang wählen")
        .blocking_pick_files();
    let Some(dateien) = gewaehlt else {
        return Ok(None);
    };
    let pfade: Vec<PathBuf> = dateien
        .into_iter()
        .filter_map(|d| d.into_path().ok())
        .collect();
    Ok(Some(aufnehmen(&app, pfade).await?))
}

/// Beantwortet eine Rückfrage mit einer Ein-Klick-Antwort; die übrigen Schritte laufen im Kern.
#[tauri::command]
pub async fn eingang_antworten(app: AppHandle, aufgabe_id: i64, antwort: String) -> Antwort<()> {
    arbeit::mit_ki(&app, "Antwort übernehmen", move |h, _| {
        aufgaben::beantworten(h, aufgabe_id, Some(&antwort), Quelle::Hand)
    })
    .await?;
    // Schritt 8 · E: Eine Antwort kann einen Auszug buchen (z. B. das Konto gewählt).
    arbeit::nach_dem_einlesen(&app);
    Ok(())
}

#[tauri::command]
pub async fn eingang_erneut_versuchen(app: AppHandle, dokument_id: i64) -> Antwort<Meldung> {
    let meldung = arbeit::mit_ki(&app, "Dokument erneut lesen", move |h, _| {
        Ok(eingang::erneut_versuchen(h, dokument_id)?.into())
    })
    .await?;
    arbeit::nach_dem_einlesen(&app); // Schritt 8 · E
    Ok(meldung)
}

/// Schreibt das Original in eine temporäre Datei und öffnet es mit dem Standardprogramm.
/// Die Datei liegt dort unverschlüsselt; vor jedem Öffnen werden ältere Kopien entfernt.
#[tauri::command]
pub async fn eingang_original_oeffnen(
    app: AppHandle,
    programm: State<'_, Programm>,
    dokument_id: i64,
) -> Antwort<()> {
    let (name, inhalt) = {
        let stand = programm.stand();
        eingang::original(&stand.offen()?.haushalt, dokument_id)?
    };
    let ordner = std::env::temp_dir().join(ORIGINALE_ORDNER);
    // Ältere Kopien entfernen (was gerade in einem anderen Programm offen ist, bleibt liegen).
    if let Ok(eintraege) = std::fs::read_dir(&ordner) {
        for eintrag in eintraege.flatten() {
            let _ = std::fs::remove_file(eintrag.path());
        }
    }
    std::fs::create_dir_all(&ordner).map_err(Fehler::from)?;
    let ziel = ordner.join(format!("{dokument_id}-{}", sicherer_name(&name)));
    std::fs::write(&ziel, inhalt).map_err(Fehler::from)?;
    app.opener()
        .open_path(ziel.display().to_string(), None::<&str>)
        .map_err(|e| Fehler::Ungueltig(format!("Das Original ließ sich nicht öffnen: {e}")))?;
    Ok(())
}

/// Dateiname ohne Zeichen, die Windows nicht erlaubt oder die aus dem Ordner herausführen.
fn sicherer_name(name: &str) -> String {
    let sauber: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"\/:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let sauber = sauber.trim_matches([' ', '.']).to_string();
    if sauber.is_empty() {
        "dokument".into()
    } else {
        sauber
    }
}

#[cfg(test)]
mod tests {
    use super::sicherer_name;

    #[test]
    fn dateinamen_bleiben_im_ordner() {
        assert_eq!(sicherer_name("Auszug 11/2026.pdf"), "Auszug 11_2026.pdf");
        assert_eq!(sicherer_name(r"..\..\boese.exe"), r"_.._boese.exe");
        assert_eq!(sicherer_name("..."), "dokument");
        assert_eq!(sicherer_name("Rechnung: März?.pdf"), "Rechnung_ März_.pdf");
    }
}
