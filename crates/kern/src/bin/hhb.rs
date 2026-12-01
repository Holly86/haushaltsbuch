//! Hilfsprogramm für Entwicklung und Tests.
//!
//! `hhb vorschau-json <datei>` schreibt die Ansichten des Beispielhaushalts als JSON.
//! Die Browser-Vorschau und die Bildvergleichs-Tests der Oberfläche lesen diese Datei,
//! damit auch dort jede Zahl aus dem Rechenkern kommt.

use kern::{ansicht, beispiel};
use serde_json::json;
use std::process::ExitCode;

fn main() -> ExitCode {
    // Uhrzeiten in den Vorschaudaten (z. B. „zuletzt abgeholt um …“) in deutscher Ortszeit,
    // damit die Datei auf jedem Rechner (auch in GitHub Actions mit UTC) gleich entsteht.
    // SAFETY: ganz am Anfang von `main`, bevor irgendein weiterer Faden läuft.
    unsafe { std::env::set_var("TZ", "Europe/Berlin") };
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("vorschau-json") if args.len() == 3 => match vorschau_json(&args[2]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Fehler: {e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("Aufruf: hhb vorschau-json <ausgabedatei.json>");
            ExitCode::FAILURE
        }
    }
}

fn vorschau_json(ziel: &str) -> kern::Ergebnis<()> {
    let ordner = std::env::temp_dir().join(format!("hhb-vorschau-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    let h = beispiel::anlegen(&ordner.join("beispiel.hhb"))?;
    let heute = beispiel::HEUTE;
    let mut sicherung = ansicht::sicherung(&h)?;
    // Feste, erfundene Pfade, damit die Vorschau auf jedem Rechner gleich aussieht.
    sicherung.speicherort = r"C:\Users\Beispiel\Documents\Haushaltsbuch\haushalt.hhb".into();
    sicherung.ordner = r"C:\Users\Beispiel\Documents\Haushaltsbuch".into();
    sicherung.dateigroesse = "184 KB".into();
    sicherung.letzte = Some("30.11.2026 um 03:00 · 96 KB".into());
    sicherung.letzte_pruefung = Some("28.11.2026".into());
    sicherung.ziel = r"\\nas\backup\haushaltsbuch".into();
    let mut daten = json!({
        "start": ansicht::start(&h, heute)?,
        "konten": ansicht::konten(&h, heute)?,
        "sicherung": sicherung,
    });
    // Ansichten der Arbeitspakete (crates/kern/src/vorschau_daten/).
    let ergaenzung = kern::vorschau_daten::alle(&h, heute)?;
    let ziel_objekt = daten.as_object_mut().expect("JSON-Objekt");
    for (schluessel, wert) in ergaenzung {
        assert!(
            ziel_objekt.insert(schluessel.clone(), wert).is_none(),
            "Vorschau-Schlüssel {schluessel} doppelt"
        );
    }
    drop(h);
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::write(ziel, serde_json::to_string_pretty(&daten)?)?;
    Ok(())
}
