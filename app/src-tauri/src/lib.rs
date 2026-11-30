//! Programmfenster: verbindet die Oberfläche mit dem Rechenkern.
//!
//! Hier wird nichts berechnet. Jeder Befehl holt fertige Ansichten aus `kern`
//! und reicht sie an die Oberfläche weiter (Vertrag: app/src/vertrag.ts).

mod befehle;
mod sitzung;

use std::time::Duration;

use tauri::{Emitter, Manager, RunEvent};

use sitzung::Programm;

/// Wie oft die Sperrdatei ein Lebenszeichen bekommt.
const LEBENSZEICHEN_ALLE: Duration = Duration::from_secs(60);

pub fn starten() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let programm = Programm::neu(app.handle())?;
            app.manage(programm);
            lebenszeichen_starten(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            befehle::zustand,
            befehle::entsperren,
            befehle::sperre_uebernehmen,
            befehle::haushalt_anlegen,
            befehle::beispiel_oeffnen,
            befehle::sperren,
            befehle::start_ansicht,
            befehle::konten_ansicht,
            befehle::sicherung_ansicht,
            befehle::sicherungsziel_waehlen,
            befehle::sicherung_erstellen,
            befehle::sicherung_pruefen,
            befehle::einstellung_setzen,
            befehle::ordner_oeffnen,
            // ── AP1 Import ──

            // ── AP2 Eingang ──

            // ── AP3 Buchungen ──

            // ── AP4 Aufgaben und Erfassen ──

            // ── AP5 Plan und Liquidität ──
            befehle::plan::plan_monatsblatt,
            befehle::plan::plan_posten,
            befehle::plan::plan_posten_speichern,
            befehle::plan::plan_posten_loeschen,
            befehle::plan::plan_betrag_frage,
            befehle::plan::plan_betrag_aendern,
            befehle::plan::plan_ausnahme_setzen,
            befehle::plan::plan_ausnahme_entfernen,
            befehle::plan::plan_ausnahme_uebernehmen,
            befehle::plan::plan_buchungen,
            befehle::plan::plan_zuordnen,
            befehle::plan::plan_loesen,
            befehle::plan::vorschau_ansicht,
            befehle::plan::plan_engpass_beantworten,
        ])
        .build(tauri::generate_context!())
        .expect("Das Programmfenster konnte nicht gestartet werden.");

    app.run(|app, ereignis| {
        if let RunEvent::Exit = ereignis {
            // Beim Beenden sauber schließen: Sperrdatei entfernen, Beispieldaten löschen.
            if let Some(programm) = app.try_state::<Programm>() {
                programm.schliessen();
            }
        }
    });
}

/// Hält die Sperrdatei frisch. Hat jemand anderes die Sperre übernommen,
/// wird der Haushalt hier geschlossen und die Oberfläche informiert.
fn lebenszeichen_starten(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(LEBENSZEICHEN_ALLE);
            let Some(programm) = app.try_state::<Programm>() else {
                continue;
            };
            if let Some(text) = programm.lebenszeichen() {
                let _ = app.emit("haushalt-geschlossen", text);
            }
        }
    });
}
