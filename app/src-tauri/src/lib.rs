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
            befehle::import::import_spalten_vorschlag,
            befehle::import::import_spalten_probe,
            befehle::import::import_spalten_bestaetigen,
            // ── AP2 Eingang ──
            befehle::eingang::eingang_ansicht,
            befehle::eingang::eingang_pfade_aufnehmen,
            befehle::eingang::eingang_dateien_waehlen,
            befehle::eingang::eingang_antworten,
            befehle::eingang::eingang_erneut_versuchen,
            befehle::eingang::eingang_original_oeffnen,
            // ── AP3 Buchungen ──

            // ── AP4 Aufgaben und Erfassen ──
            befehle::aufgaben::zu_erledigen_ansicht,
            befehle::aufgaben::aufgabe_beantworten,
            befehle::aufgaben::neu_ansicht,
            befehle::aufgaben::buchung_erfassen,
            befehle::aufgaben::umbuchung_erfassen,
            befehle::aufgaben::konten_verwaltung,
            befehle::aufgaben::konto_speichern,
            befehle::aufgaben::konto_aufloesen,
            befehle::aufgaben::konto_wieder_oeffnen,
            befehle::aufgaben::konto_loeschen,
            befehle::aufgaben::konto_verschieben,
            // ── AP5 Plan und Liquidität ──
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
