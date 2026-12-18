//! Hilfsprogramm für Entwicklung und Tests.
//!
//! `hhb vorschau-json <datei>` schreibt die Ansichten des Beispielhaushalts als JSON.
//! Die Browser-Vorschau und die Bildvergleichs-Tests der Oberfläche lesen diese Datei,
//! damit auch dort jede Zahl aus dem Rechenkern kommt.
//!
//! `hhb ki-pruefen [--prompt NAME] [--wiederholen N] [--ausgabe DATEI] [--attrappe]` schickt die
//! erfundenen Fälle der Prompt-Bibliothek an ein Modell und zählt, was brauchbar zurückkommt
//! (`kern::ki::pruefstand`, Anleitung in docs/ENTWICKLUNG.md). Die Anbindung steht in
//! Umgebungsvariablen – nie im Code: `HHB_KI_ADRESSE`, `HHB_KI_MODELL`, wahlweise
//! `HHB_KI_SCHLUESSEL` und `HHB_KI_ZEITLIMIT` (Sekunden).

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
        Some("ki-pruefen") => match ki_pruefen(&args[2..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Fehler: {e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("Aufruf: hhb vorschau-json <ausgabedatei.json>");
            eprintln!(
                "        hhb ki-pruefen [--prompt NAME] [--wiederholen N] [--ausgabe DATEI] [--attrappe]"
            );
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
    schreiben(ziel, daten)
}

/// Szenarien, die nur mit `&szenario=<name>` gebraucht werden und groß sind: Sie liegen als
/// eigene Dateien neben der Hauptdatei (`<datei ohne .json>/szenario-<name>.json`), damit die
/// Vorschau sie nicht bei jedem Start mitlädt. Die Hauptdatei nennt sie in `szenarien_ausgelagert`.
const AUSGELAGERT: [&str; 3] = ["vorjahr", "spaet", "dezember"];

/// Schreibt die Vorschaudaten: je Schlüssel der obersten Ebene eine Zeile (der Wert dicht, ohne
/// Einrückung – halb so groß wie eingerückt, und `git diff` zeigt weiter, welcher Teil sich
/// geändert hat).
fn schreiben(ziel: &str, mut daten: serde_json::Value) -> kern::Ergebnis<()> {
    let objekt = daten.as_object_mut().expect("JSON-Objekt");
    let pfad = std::path::Path::new(ziel);
    let ordner = pfad.with_extension("");
    // Den Ordner nicht löschen und neu anlegen (eine laufende Vorschau verliert ihn sonst aus dem
    // Blick): nur Dateien entfernen, die es nicht mehr geben soll.
    std::fs::create_dir_all(&ordner)?;
    for eintrag in std::fs::read_dir(&ordner)? {
        let datei = eintrag?.path();
        let bleibt = AUSGELAGERT.iter().any(|name| {
            datei.file_name().and_then(|n| n.to_str()) == Some(&format!("szenario-{name}.json"))
        });
        if !bleibt {
            std::fs::remove_file(&datei)?;
        }
    }
    let mut ausgelagert = Vec::new();
    for name in AUSGELAGERT {
        if let Some(wert) = objekt.remove(&format!("szenario_{name}")) {
            let teile = wert.as_object().expect("ein Szenario ist ein JSON-Objekt");
            std::fs::write(
                ordner.join(format!("szenario-{name}.json")),
                zeilenweise(teile)?,
            )?;
            ausgelagert.push(name);
        }
    }
    objekt.insert("szenarien_ausgelagert".into(), json!(ausgelagert));
    std::fs::write(pfad, zeilenweise(objekt)?)?;
    Ok(())
}

fn zeilenweise(objekt: &serde_json::Map<String, serde_json::Value>) -> kern::Ergebnis<String> {
    let mut text = String::from("{\n");
    let letzter = objekt.len().saturating_sub(1);
    for (i, (schluessel, wert)) in objekt.iter().enumerate() {
        text.push_str(&serde_json::to_string(schluessel)?);
        text.push(':');
        text.push_str(&serde_json::to_string(wert)?);
        text.push_str(if i == letzter { "\n" } else { ",\n" });
    }
    text.push_str("}\n");
    Ok(text)
}

/// Prompts mit erfundenen Fällen gegen ein Modell prüfen (siehe Kopf dieser Datei).
fn ki_pruefen(args: &[String]) -> Result<(), String> {
    use kern::ki::anbindung::{HttpAnbieter, adresse_pruefen};
    use kern::ki::pruefstand::{self, Ziel};

    let mut prompt: Option<String> = None;
    let mut wiederholen = 1usize;
    let mut ausgabe = "ki-pruefung.json".to_string();
    let mut attrappe = false;
    let mut i = 0;
    while i < args.len() {
        let wert = |i: usize| {
            args.get(i + 1)
                .cloned()
                .ok_or_else(|| format!("Nach {} fehlt der Wert.", args[i]))
        };
        match args[i].as_str() {
            "--prompt" => {
                prompt = Some(wert(i)?);
                i += 1;
            }
            "--wiederholen" => {
                wiederholen = wert(i)?
                    .parse()
                    .ok()
                    .filter(|n| (1..=50).contains(n))
                    .ok_or("--wiederholen braucht eine Zahl von 1 bis 50.")?;
                i += 1;
            }
            "--ausgabe" => {
                ausgabe = wert(i)?;
                i += 1;
            }
            "--attrappe" => attrappe = true,
            anders => return Err(format!("Unbekannte Angabe: {anders}")),
        }
        i += 1;
    }
    let umgebung = |name: &str| {
        std::env::var(name)
            .ok()
            .map(|w| w.trim().to_string())
            .filter(|w| !w.is_empty())
    };
    let ziel = if attrappe {
        // Eingebauter Test-Server: antwortet mit den Beispielantworten der Fälle (ohne Modell).
        Ziel {
            adresse: pruefstand::testserver().map_err(|e| e.to_string())?,
            modell: "eingebaute Attrappe".into(),
            schluessel: String::new(),
            zeitlimit_sekunden: 20,
        }
    } else {
        let adresse = umgebung("HHB_KI_ADRESSE").ok_or(
            "HHB_KI_ADRESSE fehlt (z. B. http://localhost:11434/v1). Ohne Modell: --attrappe.",
        )?;
        Ziel {
            adresse: adresse_pruefen(&adresse)?,
            modell: umgebung("HHB_KI_MODELL").ok_or("HHB_KI_MODELL fehlt (Name des Modells).")?,
            schluessel: umgebung("HHB_KI_SCHLUESSEL").unwrap_or_default(),
            zeitlimit_sekunden: umgebung("HHB_KI_ZEITLIMIT")
                .and_then(|w| w.parse().ok())
                .filter(|s| (5..=1800).contains(s))
                .unwrap_or(300),
        }
    };
    println!(
        "Prüfe {} mit dem Modell „{}“, je Fall {wiederholen}-mal …",
        prompt.as_deref().unwrap_or("alle Prompts"),
        ziel.modell
    );
    let bericht = pruefstand::laufen(
        &ziel,
        prompt.as_deref(),
        wiederholen,
        &HttpAnbieter,
        &mut |zeile| println!("  {zeile}"),
    )?;
    println!("\n{}", pruefstand::tabelle(&bericht));
    let json = serde_json::to_string_pretty(&bericht).map_err(|e| e.to_string())?;
    std::fs::write(&ausgabe, json).map_err(|e| format!("{ausgabe}: {e}"))?;
    println!("\nEinzelheiten: {ausgabe}");
    Ok(())
}
