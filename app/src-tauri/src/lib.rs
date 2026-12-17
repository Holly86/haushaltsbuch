//! Programmfenster: verbindet die Oberfläche mit dem Rechenkern.
//!
//! Hier wird nichts berechnet. Jeder Befehl holt fertige Ansichten aus `kern`
//! und reicht sie an die Oberfläche weiter (Vertrag: app/src/vertrag.ts).

mod arbeit; // Schritt 7 · K: lange Arbeiten der KI im Hintergrund
mod befehle;
mod sitzung;
mod update; // Schritt 8 · R: Updates aus den GitHub-Releases

use std::time::Duration;

use tauri::{Emitter, Manager, RunEvent};

use sitzung::Programm;

/// S4: Wie oft geprüft wird, ob der eingestellte Abstand für Paperless um ist.
const PAPERLESS_PRUEFEN_ALLE: Duration = Duration::from_secs(30);

/// U3: Wie oft geprüft wird, ob der eingestellte Abstand für den beobachteten Ordner um ist.
const ORDNER_PRUEFEN_ALLE: Duration = Duration::from_secs(30);

/// Wie oft die Sperrdatei ein Lebenszeichen bekommt.
const LEBENSZEICHEN_ALLE: Duration = Duration::from_secs(60);

pub fn starten() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Schritt 7: Kein Befehl wartet mit dem Haushalt in der Hand auf die KI;
            // gefragt wird nur über `arbeit::mit_ki` (Vorabruf, ohne Sperre).
            kern::ki::protokoll::nur_ohne_sperre_fragen();
            let programm = Programm::neu(app.handle())?;
            app.manage(programm);
            app.manage(arbeit::Arbeiten::default());
            app.manage(update::UpdateStand::default());
            app.manage(befehle::auswertung::ErklaerFragen::default()); // Schritt 10 · B2a: laufende Erklärung
            app.manage(befehle::assistent::AssistentFragen::default()); // Assistent: laufende Frage je Kennung
            lebenszeichen_starten(app.handle().clone());
            // ── S4 Paperless-ngx: regelmäßig nachsehen ──
            paperless_starten(app.handle().clone());
            // ── U3 Beobachteter Ordner: regelmäßig nachsehen ──
            ordner_starten(app.handle().clone());
            // ── Schritt 9 · K: Marktzinsen der Bundesbank höchstens einmal im Monat ──
            bundesbank_starten(app.handle().clone());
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
            befehle::buchungen::buchungen_ansicht,
            befehle::buchungen::buchung_detail,
            befehle::buchungen::buchung_kategorie_setzen,
            befehle::buchungen::buchung_kategorie_zuruecknehmen,
            befehle::buchungen::buchung_vorschlag_bestaetigen,
            befehle::buchungen::buchung_notiz_setzen,
            // Schritt 8 · S: Schlagwörter und Export
            befehle::buchungen::buchung_schlagwoerter_setzen,
            befehle::buchungen::buchungen_schlagwort,
            befehle::buchungen::buchung_schlagwort_vorschlag,
            befehle::buchungen::buchungen_csv_speichern,
            befehle::buchungen::buchung_aufteilen,
            befehle::buchungen::buchung_aufteilung_aufheben,
            befehle::buchungen::umbuchung_verbinden,
            befehle::buchungen::umbuchung_loesen,
            befehle::buchungen::erstattung_verbinden, // Schritt 9 · G
            befehle::buchungen::erstattung_loesen,
            befehle::buchungen::erstattung_zuruecknehmen,
            befehle::buchungen::kategorien_ansicht,
            befehle::buchungen::kategorie_anlegen,
            befehle::buchungen::kategorie_umbenennen,
            befehle::buchungen::kategorie_ausblenden,
            befehle::buchungen::regel_speichern,
            befehle::buchungen::regel_loeschen,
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
            befehle::aufgaben::bankzeichen_ansicht, // Schritt 7 · B
            // ── AP5 Plan und Liquidität ──
            befehle::plan::plan_monatsblatt,
            befehle::plan::plan_posten,
            befehle::plan::plan_posten_speichern,
            befehle::plan::plan_posten_loeschen,
            befehle::plan::plan_betrag_frage,
            befehle::plan::plan_betrag_aendern,
            befehle::plan::plan_budget_vorschau,
            befehle::plan::plan_budget_setzen,
            befehle::plan::plan_budget_zuruecknehmen,
            befehle::plan::plan_ausnahme_setzen,
            befehle::plan::plan_ausnahme_entfernen,
            befehle::plan::plan_ausnahme_uebernehmen,
            befehle::plan::plan_buchungen,
            befehle::plan::plan_zuordnen,
            befehle::plan::plan_loesen,
            befehle::plan::vorschau_ansicht,
            befehle::plan::plan_engpass_beantworten,
            // ── Schritt 2 · AP0 ──
            befehle::schreiben::schreiben_speichern,
            // ── P1 Planen ──
            befehle::plan::plan_ruecklagen,
            befehle::plan::plan_topf,
            befehle::plan::plan_topf_speichern,
            befehle::plan::plan_topf_loeschen,
            befehle::plan::plan_topf_von_hand,
            befehle::plan::plan_topf_zahlung_zuordnen,
            befehle::plan::plan_topf_zahlung_loesen,
            befehle::plan::plan_szenarien,
            befehle::plan::plan_szenario_rechnen,
            befehle::plan::plan_szenario_speichern,
            befehle::plan::plan_szenario_loeschen,
            befehle::plan::plan_szenario_uebernehmen,
            befehle::plan::plan_szenario_fragen, // Schritt 8 · P
            befehle::plan::plan_leisten,
            befehle::plan::plan_leisten_uebernehmen,
            befehle::plan::plan_ziele,
            // ── P2 Monatsabschluss ──
            befehle::abschluss::abschluss_ansicht,
            befehle::abschluss::abschluss_abschliessen,
            befehle::abschluss::abschluss_wieder_oeffnen,
            befehle::abschluss::abschluss_kontrollbuchung,
            befehle::abschluss::abschluss_bestand_zaehlen,
            befehle::abschluss::abschluss_nachtrag,
            befehle::abschluss::abschluss_begruenden,
            befehle::abschluss::abschluss_beleg_nicht_noetig,
            // ── P3 Verträge und Wächter ──
            befehle::vertraege::vertraege_ansicht,
            befehle::vertraege::vertrag_detail,
            befehle::vertraege::vertrag_speichern,
            befehle::vertraege::vertrag_loeschen,
            befehle::vertraege::vertrag_status_setzen,
            befehle::vertraege::vertrag_kondition_loeschen,
            befehle::vertraege::vertrag_varianten,
            befehle::vertraege::vertrag_zahlung_zuordnen,
            befehle::vertraege::vertrag_zahlung_loesen,
            befehle::vertraege::vertrag_frist_speichern,
            befehle::vertraege::vertrag_frist_loeschen,
            befehle::vertraege::vertrag_kuendigung_entwerfen,
            befehle::vertraege::vertrag_frei_entscheiden,
            befehle::vertraege::waechter_in_ordnung,
            befehle::vertraege::waechter_schreiben,
            befehle::vertraege::forderung_speichern,
            befehle::vertraege::forderung_loeschen,
            befehle::vertraege::forderung_aufgeben,
            befehle::vertraege::forderung_eingang_zuordnen,
            befehle::vertraege::forderung_eingang_loesen,
            // ── P4 Besitz und Energie ──
            befehle::besitz::besitz_ansicht,
            befehle::besitz::besitz_gegenstand,
            befehle::besitz::besitz_gegenstand_speichern,
            befehle::besitz::besitz_gegenstand_entfernen,
            befehle::besitz::besitz_zahlung,
            befehle::besitz::besitz_rueckgabe,
            befehle::besitz::besitz_maengel_schreiben,
            befehle::besitz::besitz_belege,
            befehle::besitz::besitz_beleg,
            befehle::besitz::besitz_beleg_zuordnen,
            befehle::besitz::energie_ansicht,
            befehle::besitz::energie_zaehler_speichern,
            befehle::besitz::energie_tarif_speichern,
            befehle::besitz::energie_ablesung_erfassen,
            befehle::besitz::energie_ablesung_entfernen,
            befehle::besitz::suchen,
            // ── P5 KI und Automatik ──
            befehle::ki::ki_ansicht,
            befehle::ki::ki_einstellung_setzen,
            befehle::ki::ki_voreinstellung_waehlen,
            befehle::ki::ki_schwelle_setzen,
            befehle::ki::ki_verbindung_testen,
            befehle::ki::ki_kategorien_vorschlagen,
            befehle::ki::ki_schwaerzen_probe,
            // ── S1 Steuermappe ──
            befehle::steuermappe::steuermappe_ansicht,
            befehle::steuermappe::steuermappe_fall,
            befehle::steuermappe::steuermappe_fall_speichern,
            befehle::steuermappe::steuermappe_fall_entfernen,
            befehle::steuermappe::steuermappe_zahlung,
            befehle::steuermappe::steuermappe_beleg,
            befehle::steuermappe::steuermappe_uebernehmen,
            befehle::steuermappe::steuermappe_nicht_steuerlich,
            // ── S2 Betriebe, EÜR und Übergabe an WISO ──
            befehle::betrieb::betriebe_ansicht,
            befehle::betrieb::betrieb_speichern,
            befehle::betrieb::betrieb_ust_setzen,
            befehle::betrieb::betrieb_ust_entfernen,
            befehle::betrieb::betrieb_buchungen_suchen,
            befehle::betrieb::betrieb_posten_speichern,
            befehle::betrieb::betrieb_posten_entfernen,
            befehle::betrieb::betrieb_jahreswechsel,
            befehle::betrieb::betrieb_rechnung_speichern,
            befehle::betrieb::betrieb_rechnung_loeschen,
            befehle::betrieb::betrieb_rechnung_aufgeben,
            befehle::betrieb::betrieb_rechnung_erwartet,
            befehle::betrieb::betrieb_rechnung_zahlung,
            befehle::betrieb::betrieb_rechnung_bar,
            befehle::betrieb::betrieb_anlage_speichern,
            befehle::betrieb::betrieb_anlage_entfernen,
            befehle::betrieb::betrieb_steuer_speichern,
            befehle::betrieb::betrieb_steuer_loeschen,
            befehle::betrieb::betrieb_steuer_zahlung,
            befehle::betrieb::betrieb_ruecklage_einrichten,
            befehle::betrieb::uebergabe_ansicht,
            befehle::betrieb::uebergabe_status_setzen,
            befehle::betrieb::uebergabe_bestaetigen,
            befehle::betrieb::uebergabe_exportieren,
            // ── S4 Paperless-ngx ──
            befehle::paperless::paperless_ansicht,
            befehle::paperless::paperless_einstellung_setzen,
            befehle::paperless::paperless_typ_zuordnen,
            befehle::paperless::paperless_verbindung_pruefen,
            befehle::paperless::paperless_jetzt_abholen,
            // ── S5 Nebenkosten und KI-Aktionen ──
            befehle::nebenkosten::nebenkosten_ansicht,
            befehle::nebenkosten::nebenkosten_details,
            befehle::nebenkosten::nebenkosten_speichern,
            befehle::nebenkosten::nebenkosten_entfernen,
            befehle::nebenkosten::nebenkosten_posten_art,
            befehle::nebenkosten::nebenkosten_einwand,
            befehle::nebenkosten::nebenkosten_widerspruch,
            befehle::nebenkosten::nebenkosten_einstellung_setzen,
            befehle::ki::ki_offenes_vorbereiten,
            // ── T1 Einstellungen ──
            befehle::einstellungsseite::einstellungen_berechnung,
            befehle::einstellungsseite::einstellung_eingeben,
            befehle::einstellungsseite::einstellung_standard,
            befehle::einstellungsseite::haushalt_ansicht,
            befehle::einstellungsseite::haushalt_name_setzen,
            befehle::einstellungsseite::haushalt_person_anlegen,
            befehle::einstellungsseite::haushalt_person_umbenennen,
            befehle::einstellungsseite::haushalt_person_entfernen,
            // ── T2 Verträge, Versicherungen, Markt ──
            befehle::vertraege::vergleich_ansicht,
            befehle::vertraege::versicherung_angaben_speichern,
            befehle::vertraege::markt_speichern,
            befehle::vertraege::markt_loeschen,
            befehle::vertraege::markt_vergleichbar_setzen,
            befehle::vertraege::markt_aus_text,
            befehle::vertraege::markt_bundesbank_abrufen,
            befehle::vertraege::vertrag_kreditart_setzen,
            befehle::vertraege::massnahmen_ansicht,
            befehle::vertraege::massnahmen_rechnen,
            befehle::vertraege::massnahme_umgesetzt_speichern,
            befehle::vertraege::massnahme_umgesetzt_loeschen,
            // ── T3 KI erklärt, Rückgängig ──
            befehle::ki::ki_erklaeren_bereit,
            befehle::ki::ki_erklaeren,
            befehle::ki::ki_szenario_vorschlagen,
            befehle::ki::ki_szenario_uebernehmen,
            befehle::ki::ki_zuruecknehmen,
            befehle::ki::ki_korrigieren,
            befehle::ki::ki_zeitraum_schaetzen,
            befehle::ki::ki_zeitraum_kategorisieren,
            // ── Schritt 7 · K KI-Kategorisierung und Fortschritt ──
            befehle::ki::ki_arbeit_stand,
            befehle::ki::ki_arbeit_abbrechen,
            befehle::ki::ki_rueckfragen,
            befehle::ki::ki_rueckfrage_beantworten,
            befehle::ki::ki_rueckfrage_verwerfen,
            befehle::ki::ki_neue_kategorie_zuruecknehmen,
            // ── T4 Fremdwährung, Suche ──
            // Schritt 10 · C: Stand mit der Banking-App abgleichen
            befehle::konten::konten_abgleich_ansicht,
            befehle::konten::konto_abgleichen,
            befehle::konten::konto_abgleich_anpassen,
            befehle::konten::konto_abgleich_loeschen,
            befehle::konten::konto_anlegen_mit_stand,
            befehle::kurse::kurse_ansicht,
            befehle::kurse::kurs_eintragen,
            befehle::kurse::kurs_loeschen,
            // ── T5 Notfallfassung ──
            befehle::notfall::notfall_ansicht,
            befehle::notfall::notfall_mit_sicherung_setzen,
            befehle::notfall::notfall_speichern,
            // ── U1 Excel-Exporte ──
            // ── U2 Zählerstand per Foto ──
            befehle::besitz::energie_foto_waehlen,
            befehle::besitz::energie_foto_antworten,
            befehle::besitz::energie_foto_eintragen,
            befehle::besitz::energie_foto,
            // ── U3 Beobachteter Ordner ──
            befehle::ordner::ordner_ansicht,
            befehle::ordner::ordner_einstellung_setzen,
            befehle::ordner::ordner_waehlen,
            befehle::ordner::ordner_jetzt_nachsehen,
            befehle::ordner::ordner_vorhandene_uebernehmen,
            // ── U4 Kleinigkeiten ──
            befehle::einstellungsseite::einstellung_am_ort,
            befehle::einstellungsseite::einstellung_am_ort_eingeben,
            befehle::einstellungsseite::einstellung_am_ort_standard,
            // Schritt 10 · A: Hinweise und Module
            befehle::einstellungsseite::oberflaeche_ansicht,
            befehle::einstellungsseite::hinweis_verstanden,
            befehle::einstellungsseite::hinweis_wieder_zeigen,
            befehle::einstellungsseite::hinweise_zuruecksetzen,
            befehle::einstellungsseite::modul_setzen,
            // ── R2 Speicherort ──
            befehle::speicherort::speicherort_ordner_waehlen,
            befehle::speicherort::speicherort_aendern,
            befehle::speicherort::speicherort_alte_datei,
            befehle::speicherort::haushaltsdatei_waehlen,
            // ── R3 Vorschläge aus Buchungen ──
            befehle::vorschlaege::vorschlaege_ansicht,
            befehle::vorschlaege::vorschlag_vorlage,
            befehle::vorschlaege::vorschlag_angenommen,
            befehle::vorschlaege::vorschlag_zur_buchung,
            befehle::vorschlaege::vorschlag_umbuchung_planen,
            // Schritt 10 · V Vergleich, Kalender-Datei, Bons vom Handy
            befehle::vergleich::durchschnitt_ansicht,
            befehle::vergleich::durchschnitt_groesse_setzen,
            befehle::vergleich::kategorie_vergleich_setzen,
            befehle::kalender::kalender_ansicht,
            befehle::kalender::kalender_vorschau,
            befehle::kalender::kalender_speichern,
            befehle::handy_bons::handy_bons_ansicht,
            befehle::handy_bons::handy_bons_einrichten,
            // Schritt 7 · A Auswertungen und Dashboard
            befehle::auswertung::auswertung_seite,
            befehle::auswertung::auswertung_rechnen,
            befehle::auswertung::auswertung_csv_speichern,
            befehle::auswertung::bild_speichern,
            befehle::auswertung::auswertung_buchungen,
            befehle::auswertung::auswertung_drill,
            befehle::auswertung::auswertung_erklaer_belege,
            befehle::auswertung::auswertung_erklaeren,
            befehle::auswertung::auswertung_erklaeren_abbrechen,
            befehle::auswertung::auswertung_fragen,
            befehle::auswertung::auswertung_speichern,
            befehle::auswertung::auswertung_loeschen,
            befehle::auswertung::start_anordnung_speichern,
            befehle::auswertung::start_anordnung_zuruecksetzen,
            befehle::berichte::bericht_jahr,
            befehle::berichte::bericht_monat,
            befehle::berichte::bericht_monat_gelesen,
            befehle::berichte::bericht_text_schreiben,
            befehle::berichte::bericht_csv_speichern,
            // Schritt 10 · I: Analyse im Hintergrund
            befehle::analyse::analyse_ansicht,
            befehle::analyse::analyse_laufen,
            befehle::analyse::analyse_rueckmelden,
            // Schritt 8 · A
            befehle::assistent::assistent_stand,
            befehle::assistent::assistent_fragen,
            befehle::assistent::assistent_abbrechen,
            // Schritt 10 · B2b: Befehlsleiste
            befehle::befehlsleiste::befehl_liste,
            befehle::befehlsleiste::befehl_vorschlagen,
            befehle::befehlsleiste::befehl_pruefen,
            befehle::befehlsleiste::befehl_fragen,
            befehle::befehlsleiste::befehl_vorschau,
            befehle::befehlsleiste::befehl_ausfuehren,
            befehle::befehlsleiste::befehl_zuruecknehmen,
            befehle::vorschlaege::vorschlaege_anlegen,
            befehle::vorschlaege::vorschlaege_anlegen_rueckgaengig,
            befehle::vorschlaege::vorschlag_zeigen,
            befehle::vorschlaege::vorschlaege_ki_einordnen,
            // Schritt 8 · J Steuer-Jahresabschluss
            befehle::jahresabschluss::jahresabschluss_ansicht,
            befehle::jahresabschluss::jahresabschluss_haken,
            befehle::jahresabschluss::jahresabschluss_bescheinigung_aufnehmen,
            befehle::jahresabschluss::jahresabschluss_bescheinigung_entfernen,
            befehle::jahresabschluss::jahresabschluss_ki_vorschlagen,
            // Schritt 8 · R Versionen und Updates
            update::update_ansicht,
            update::update_pruefen,
            update::update_installieren,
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

/// S4 · Paperless-ngx: sieht bei geöffnetem Haushalt regelmäßig nach neuen Dokumenten
/// (Abstand: Einstellung, Standard 15 Minuten). Das Gespräch mit Paperless läuft ohne die Sperre
/// des Haushalts; siehe befehle/paperless.rs. Kommt etwas Neues, erfährt es die Oberfläche.
fn paperless_starten(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(PAPERLESS_PRUEFEN_ALLE);
            let Some(programm) = app.try_state::<Programm>() else {
                continue;
            };
            if befehle::paperless::regelmaessig_abholen(&programm) {
                let _ = app.emit("paperless-abgeholt", ());
                arbeit::nach_dem_einlesen(&app); // Schritt 8 · E
            }
        }
    });
}

/// U3 · Beobachteter Ordner: sieht bei geöffnetem Haushalt regelmäßig nach neuen Dateien
/// (Abstand: Einstellung, Standard 5 Minuten). Der Ordner wird ohne die Sperre des Haushalts
/// gelesen; siehe befehle/ordner.rs. Kommt etwas Neues, erfährt es die Oberfläche.
fn ordner_starten(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(ORDNER_PRUEFEN_ALLE);
            let Some(programm) = app.try_state::<Programm>() else {
                continue;
            };
            if befehle::ordner::regelmaessig_nachsehen(&programm) {
                let _ = app.emit("ordner-abgeholt", ());
                arbeit::nach_dem_einlesen(&app); // Schritt 8 · E
            }
        }
    });
}

/// Schritt 9 · K: Kurz nach dem Start (und danach stündlich, falls der Haushalt später geöffnet wird
/// oder ein neuer Monat beginnt) holt der Kern die Marktzinsen der Bundesbank – höchstens einmal im
/// Monat und nur, wenn eingeschaltet. Das Netz wird ohne Sperre des Haushalts gefragt.
fn bundesbank_starten(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        loop {
            if let Some(programm) = app.try_state::<Programm>()
                && befehle::vertraege::bundesbank_regelmaessig(&programm)
            {
                let _ = app.emit("marktzinsen-abgerufen", ());
            }
            std::thread::sleep(Duration::from_secs(60 * 60));
        }
    });
}
