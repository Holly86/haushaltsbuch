//! Befehle von Schritt 7 · A Auswertungen und Dashboard (docs/PLAN-SCHRITT-7.md).
//! Vertrag: app/src/vertrag/auswertung.ts.
//!
//! Hier wird nichts gerechnet: Ergebnisse, Texte und Rechenwege kommen fertig aus
//! `kern::auswertung`; die KI-Frage aus `kern::ki::auswerten`.

use kern::auswertung::{
    self, Abfrage, AuswertungBuchungen, AuswertungErgebnis, AuswertungSeite, start,
};
use kern::ki::auswerten::{self, FrageAntwort};
use serde::Serialize;
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// Fertige Ansichten, gespeicherte Auswertungen und der Vorrat für Kopfleiste und Filter.
#[tauri::command]
pub async fn auswertung_seite(programm: State<'_, Programm>) -> Antwort<AuswertungSeite> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::seite(&offen.haushalt, offen.heute())?)
}

/// Rechnet eine Abfrage (streng geprüft).
#[tauri::command]
pub async fn auswertung_rechnen(
    programm: State<'_, Programm>,
    abfrage: Abfrage,
) -> Antwort<AuswertungErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::rechnen(
        &offen.haushalt,
        offen.heute(),
        &abfrage,
    )?)
}

/// Die Buchungen hinter einem Wert (Spalte/Unterzeile und Reihe).
#[tauri::command]
pub async fn auswertung_buchungen(
    programm: State<'_, Programm>,
    abfrage: Abfrage,
    spalte: String,
    reihe: String,
) -> Antwort<AuswertungBuchungen> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::buchungen(
        &offen.haushalt,
        offen.heute(),
        &abfrage,
        &spalte,
        &reihe,
    )?)
}

/// „Was möchten Sie wissen?“ – mit KI (nur Abfrage) oder nach Stichworten.
/// Schritt 7: Auf die KI wird ohne Sperre gewartet (`arbeit::mit_ki`); die anderen
/// Seiten bleiben benutzbar, unten rechts steht die Statusanzeige.
#[tauri::command]
pub async fn auswertung_fragen(app: AppHandle, frage: String) -> Antwort<FrageAntwort> {
    Ok(
        arbeit::mit_ki(&app, "Frage an die Auswertungen", move |h, heute| {
            auswerten::fragen(h, heute, &frage)
        })
        .await?,
    )
}

#[derive(Serialize)]
pub struct Gespeichert {
    id: i64,
    meldung: String,
}

/// Speichert eine Auswertung und legt sie als Kachel auf den Start.
#[tauri::command]
pub async fn auswertung_speichern(
    programm: State<'_, Programm>,
    titel: String,
    abfrage: Abfrage,
) -> Antwort<Gespeichert> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let id = start::speichern(&offen.haushalt, offen.heute(), &titel, &abfrage)?;
    Ok(Gespeichert {
        id,
        meldung: format!("„{}“ liegt jetzt auf dem Start.", titel.trim()),
    })
}

#[tauri::command]
pub async fn auswertung_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(start::loeschen(&offen.haushalt, id)?)
}

/// Anordnung der Startseite (sichtbar, Bereich, Reihenfolge = Reihenfolge der Liste).
#[tauri::command]
pub async fn start_anordnung_speichern(
    programm: State<'_, Programm>,
    kacheln: Vec<start::KachelEingabe>,
) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(start::anordnung_speichern(&offen.haushalt, &kacheln)?)
}

#[tauri::command]
pub async fn start_anordnung_zuruecksetzen(programm: State<'_, Programm>) -> Antwort<String> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(start::anordnung_zuruecksetzen(&offen.haushalt)?)
}

// ── Schritt 8 · S: Export ───────────────────────────────────────────────────

/// Öffnet den Speichern-Dialog von Windows und schreibt die Bytes. `None` = abgebrochen.
pub(crate) fn speichern_mit_dialog(
    app: &AppHandle,
    titel: &str,
    dateiname: &str,
    filter: (&str, &str),
    inhalt: &[u8],
) -> Antwort<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let Some(ziel) = app
        .dialog()
        .file()
        .set_title(titel)
        .set_file_name(dateiname)
        .add_filter(filter.0, &[filter.1])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let pfad = ziel
        .into_path()
        .map_err(|_| kern::Fehler::Ungueltig("Dieser Ort kann nicht verwendet werden.".into()))?;
    std::fs::write(&pfad, inhalt).map_err(kern::Fehler::from)?;
    Ok(Some(format!("Gespeichert: {}", pfad.display())))
}

/// Die Auswertung als CSV (Werte aus dem Kern); der Mensch wählt den Ort.
#[tauri::command]
pub async fn auswertung_csv_speichern(
    app: AppHandle,
    programm: State<'_, Programm>,
    abfrage: Abfrage,
) -> Antwort<Option<String>> {
    let datei = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        auswertung::export::auswertung_csv(&offen.haushalt, offen.heute(), &abfrage)?
    };
    speichern_mit_dialog(
        &app,
        "Auswertung als Tabelle speichern",
        &datei.dateiname,
        ("Tabelle (CSV)", "csv"),
        datei.inhalt.as_bytes(),
    )
}

/// Das Diagramm als Bild (SVG oder PNG). Die Oberfläche schickt das gezeichnete Bild; Zahlen
/// stehen darin nur, wie der Kern sie geliefert hat. Der Dateiname wird hier bereinigt.
#[tauri::command]
pub async fn bild_speichern(
    app: AppHandle,
    titel: String,
    art: String,
    inhalt: Vec<u8>,
) -> Antwort<Option<String>> {
    let (filter, endung) = match art.as_str() {
        "svg" => ("Bild (SVG)", "svg"),
        "png" => ("Bild (PNG)", "png"),
        _ => {
            return Err(kern::Fehler::Ungueltig("Unbekanntes Bildformat.".into()).into());
        }
    };
    speichern_mit_dialog(
        &app,
        "Diagramm als Bild speichern",
        &auswertung::export::dateiname(&titel, endung),
        (filter, endung),
        &inhalt,
    )
}

// ── Schritt 10 · B2a: Drill-down und „Erklären lassen“ ──────────────────────

/// Eine Ebene des Drill-downs (Bereich → Unterbereich → Gegenpartei → Buchungen).
#[tauri::command]
pub async fn auswertung_drill(
    programm: State<'_, Programm>,
    anfrage: auswertung::DrillAnfrage,
) -> Antwort<auswertung::DrillErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::drill(&offen.haushalt, offen.heute(), &anfrage)?)
}

/// Die Belege zu einem Wert des Drill-downs (ohne KI, sofort).
#[tauri::command]
pub async fn auswertung_erklaer_belege(
    programm: State<'_, Programm>,
    anfrage: auswertung::DrillAnfrage,
) -> Antwort<auswertung::erklaeren::ErklaerBelege> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(auswertung::erklaeren::belege(
        &offen.haushalt,
        offen.heute(),
        &anfrage,
    )?)
}

/// Die laufende Erklärung (höchstens eine): Eine neue ersetzt sie, „Abbrechen“ trifft genau sie.
#[derive(Default)]
pub struct ErklaerFragen(pub kern::hintergrund::Ersetzbar);

/// Lässt die KI aus den Belegen zwei bis vier Sätze formulieren – ohne Sperre gewartet
/// (`arbeit::mit_ki_marke`). Ohne KI oder bei verworfener Antwort kommt der feste Satz.
#[tauri::command]
pub async fn auswertung_erklaeren(
    app: AppHandle,
    anfrage: auswertung::DrillAnfrage,
    kennung: u64,
) -> Antwort<auswertung::erklaeren::Erklaert> {
    use tauri::Manager;
    let marke = app.state::<ErklaerFragen>().0.beginnen(kennung);
    let ergebnis = arbeit::mit_ki_marke(&app, "Wert erklären", marke.clone(), move |h, heute| {
        auswertung::erklaeren::erklaeren(h, heute, &anfrage)
    })
    .await;
    app.state::<ErklaerFragen>().0.beenden(&marke);
    Ok(ergebnis?)
}

/// „Abbrechen“ in der Erklär-Leiste. `false`, wenn die Erklärung nicht mehr läuft.
#[tauri::command]
pub async fn auswertung_erklaeren_abbrechen(
    fragen: State<'_, ErklaerFragen>,
    kennung: u64,
) -> Antwort<bool> {
    Ok(fragen.0.abbrechen(kennung))
}
