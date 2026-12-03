//! Befehle von P5 (siehe docs/PLAN-SCHRITT-2.md). Vertrag: app/src/vertrag/ki.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an `kern::ki` weiter.

use kern::Fehler;
use kern::datum;
use kern::hintergrund::{Anzeige, Ende, Zugriff};
use kern::ki::{self, KategorisierErgebnis, KiAnsicht, Probe, Testergebnis};
use serde::Serialize;
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

#[tauri::command]
pub async fn ki_ansicht(programm: State<'_, Programm>) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

/// Setzt eine Einstellung der KI (`ki.…`). Der Schlüssel kommt nie zurück – nur „eingetragen“.
#[tauri::command]
pub async fn ki_einstellung_setzen(
    programm: State<'_, Programm>,
    schluessel: String,
    wert: String,
) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    ki::einstellung_setzen(&offen.haushalt, &schluessel, &wert)?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn ki_voreinstellung_waehlen(
    programm: State<'_, Programm>,
    kennung: String,
) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    ki::schwellen::voreinstellung_waehlen(&offen.haushalt, &kennung)?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn ki_schwelle_setzen(
    programm: State<'_, Programm>,
    aktion: String,
    modus: String,
    prozent: i64,
) -> Antwort<KiAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    ki::schwellen::schwelle_setzen(&offen.haushalt, &aktion, &modus, prozent)?;
    Ok(ki::ansicht(&offen.haushalt, offen.heute())?)
}

#[derive(Serialize)]
pub struct KiTest {
    ergebnis: Testergebnis,
    ansicht: KiAnsicht,
}

/// Schickt eine winzige Frage ohne Haushaltsdaten an den Anbieter.
#[tauri::command]
pub async fn ki_verbindung_testen(programm: State<'_, Programm>) -> Antwort<KiTest> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let ergebnis = ki::verbindung_testen(&offen.haushalt, offen.heute())?;
    Ok(KiTest {
        ergebnis,
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}

#[derive(Serialize)]
pub struct KiKategorisiert {
    ergebnis: KategorisierErgebnis,
    ansicht: KiAnsicht,
}

/// „Jetzt Buchungen ohne Kategorie vorschlagen lassen“. `von`/`bis` als JJJJ-MM-TT oder leer.
#[tauri::command]
pub async fn ki_kategorien_vorschlagen(
    programm: State<'_, Programm>,
    von: Option<String>,
    bis: Option<String>,
) -> Antwort<KiKategorisiert> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let tag = |text: Option<String>| match text.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) => datum::lesen(t)
            .map(Some)
            .ok_or_else(|| Fehler::Ungueltig("Bitte ein gültiges Datum angeben.".into())),
    };
    let ergebnis =
        ki::kategorien_vorschlagen(&offen.haushalt, offen.heute(), tag(von)?, tag(bis)?)?;
    Ok(KiKategorisiert {
        ergebnis,
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}

/// „So würde gesendet“: schwärzt einen Text zur Probe. Es wird nichts gesendet.
#[tauri::command]
pub async fn ki_schwaerzen_probe(programm: State<'_, Programm>, text: String) -> Antwort<Probe> {
    let stand = programm.stand();
    Ok(ki::schwaerzen_probe(&stand.offen()?.haushalt, &text)?)
}

#[derive(Serialize)]
pub struct KiVorbereitet {
    ergebnis: ki::Vorbereitet,
    ansicht: KiAnsicht,
}

/// S5: „Offenes mit der KI vorbereiten“ – Rückfragen zu Belegen, wartende Zahlungen, unbekannte
/// Nebenkosten-Posten einmal an die KI geben. Ohne KI bleibt alles als Rückfrage.
#[tauri::command]
pub async fn ki_offenes_vorbereiten(programm: State<'_, Programm>) -> Antwort<KiVorbereitet> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let ergebnis = ki::offenes_vorbereiten(&offen.haushalt, offen.heute())?;
    Ok(KiVorbereitet {
        ergebnis,
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}

// ── T3 · KI erklärt, Rückgängig ─────────────────────────────────────────────

/// Ist „Erklären“ am Rechenweg möglich? Ein Aufruf für alle Rechenwege der Oberfläche.
#[tauri::command]
pub async fn ki_erklaeren_bereit(programm: State<'_, Programm>) -> Antwort<bool> {
    let stand = programm.stand();
    Ok(ki::erklaeren::bereit(&stand.offen()?.haushalt)?)
}

/// „Erklären“: die KI formuliert aus dem Rechenweg; jede Zahl wird gegengeprüft.
#[tauri::command]
pub async fn ki_erklaeren(
    programm: State<'_, Programm>,
    eingabe: ki::ErklaerEingabe,
) -> Antwort<ki::Erklaerung> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ki::erklaeren(&offen.haushalt, offen.heute(), &eingabe)?)
}

/// Szenario aus einer Frage vorschlagen lassen; gerechnet wird vom Programm.
#[tauri::command]
pub async fn ki_szenario_vorschlagen(
    programm: State<'_, Programm>,
    frage: String,
) -> Antwort<ki::SzenarioVorschlag> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ki::szenario_vorschlagen(
        &offen.haushalt,
        offen.heute(),
        &frage,
    )?)
}

/// Einen geprüften Vorschlag als Szenario speichern (der Plan bleibt unverändert).
#[tauri::command]
pub async fn ki_szenario_uebernehmen(
    programm: State<'_, Programm>,
    eingabe: kern::plan::szenario::SzenarioEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ki::szenario_uebernehmen(
        &offen.haushalt,
        offen.heute(),
        &eingabe,
    )?)
}

#[derive(Serialize)]
pub struct KiMeldung {
    text: String,
    ton: &'static str,
}

#[derive(Serialize)]
pub struct KiSchrittErgebnis {
    ergebnis: KiMeldung,
    ansicht: KiAnsicht,
}

/// Einen automatischen Schritt zurücknehmen (oder einen offenen Vorschlag ablehnen).
#[tauri::command]
pub async fn ki_zuruecknehmen(
    programm: State<'_, Programm>,
    schluessel: String,
) -> Antwort<KiSchrittErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let text = ki::zuruecknehmen(&offen.haushalt, offen.heute(), &schluessel)?;
    Ok(KiSchrittErgebnis {
        ergebnis: KiMeldung { text, ton: "gut" },
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}

/// Eine erkannte Angabe korrigieren; abhängige Schritte laufen neu.
#[tauri::command]
pub async fn ki_korrigieren(
    programm: State<'_, Programm>,
    eingabe: ki::KorrekturEingabe,
) -> Antwort<KiSchrittErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let text = ki::korrigieren(&offen.haushalt, offen.heute(), &eingabe)?;
    Ok(KiSchrittErgebnis {
        ergebnis: KiMeldung { text, ton: "gut" },
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}

fn tag_lesen(text: Option<String>) -> Result<Option<datum::Tag>, Fehler> {
    match text.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) => datum::lesen(t)
            .map(Some)
            .ok_or_else(|| Fehler::Ungueltig("Bitte ein gültiges Datum angeben.".into())),
    }
}

/// Was „Zeitraum kategorisieren“ kosten würde – ohne etwas zu senden.
#[tauri::command]
pub async fn ki_zeitraum_schaetzen(
    programm: State<'_, Programm>,
    von: Option<String>,
    bis: Option<String>,
    mit_vorschlaegen: bool,
) -> Antwort<ki::Schaetzung> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ki::zeitraum_schaetzen(
        &offen.haushalt,
        offen.heute(),
        tag_lesen(von)?,
        tag_lesen(bis)?,
        mit_vorschlaegen,
    )?)
}

/// Schritt 7 · K: „Kategorien vergeben“ startet als Arbeit im Hintergrund (Händlerwissen, dann die
/// KI je Gegenpartei in kleinen Aufträgen). Antwortet sofort; Fortschritt und Ergebnis kommen als
/// Ereignis `ki-arbeit` (siehe `arbeit.rs`). Der Haushalt bleibt währenddessen benutzbar.
#[tauri::command]
pub async fn ki_zeitraum_kategorisieren(
    app: AppHandle,
    programm: State<'_, Programm>,
    von: Option<String>,
    bis: Option<String>,
    mit_vorschlaegen: bool,
) -> Antwort<Anzeige> {
    let (von, bis, heute) = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        (tag_lesen(von)?, tag_lesen(bis)?, offen.heute())
    };
    Ok(arbeit::starten(
        &app,
        ki::kategorisieren::TITEL,
        move |zugriff, melder| {
            let e =
                ki::zeitraum_kategorisieren(zugriff, melder, heute, von, bis, mit_vorschlaegen)?;
            let rueckfragen = zugriff.mit(ki::rueckfragen::anzahl)?;
            Ok(Ende {
                titel: ki::kategorisieren::TITEL.into(),
                text: e.text,
                ton: e.ton.into(),
                rueckfragen,
            })
        },
    )?)
}

/// Stand der laufenden Arbeit der KI (oder keiner).
#[tauri::command]
pub async fn ki_arbeit_stand(app: AppHandle) -> Antwort<Option<Anzeige>> {
    Ok(arbeit::stand(&app))
}

/// „Abbrechen“: nach dem laufenden Schritt aufhören. `false`, wenn nichts läuft.
#[tauri::command]
pub async fn ki_arbeit_abbrechen(app: AppHandle) -> Antwort<bool> {
    Ok(arbeit::abbrechen(&app))
}

/// Offene Rückfragen der KI (Dialog nach dem Lauf und aus „Zu erledigen“).
#[tauri::command]
pub async fn ki_rueckfragen(programm: State<'_, Programm>) -> Antwort<ki::RueckfragenAnsicht> {
    let stand = programm.stand();
    Ok(ki::rueckfragen::ansicht(&stand.offen()?.haushalt)?)
}

#[derive(Serialize)]
pub struct KiRueckfrageErgebnis {
    text: String,
    ansicht: ki::RueckfragenAnsicht,
}

/// Eine Rückfrage beantworten: alle Buchungen der Gegenpartei bekommen die Kategorie (mit Regel).
#[tauri::command]
pub async fn ki_rueckfrage_beantworten(
    programm: State<'_, Programm>,
    id: i64,
    kategorie_id: i64,
    regel: bool,
) -> Antwort<KiRueckfrageErgebnis> {
    let stand = programm.stand();
    let h = &stand.offen()?.haushalt;
    let text = ki::rueckfragen::beantworten(h, id, kategorie_id, regel)?;
    Ok(KiRueckfrageErgebnis {
        text,
        ansicht: ki::rueckfragen::ansicht(h)?,
    })
}

/// „Nicht zuordnen“: Die Rückfrage verschwindet, die Buchungen bleiben ohne Kategorie.
#[tauri::command]
pub async fn ki_rueckfrage_verwerfen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<KiRueckfrageErgebnis> {
    let stand = programm.stand();
    let h = &stand.offen()?.haushalt;
    let text = ki::rueckfragen::verwerfen(h, id)?;
    Ok(KiRueckfrageErgebnis {
        text,
        ansicht: ki::rueckfragen::ansicht(h)?,
    })
}

/// Eine von der KI angelegte Kategorie zurücknehmen.
#[tauri::command]
pub async fn ki_neue_kategorie_zuruecknehmen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<KiSchrittErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let text = ki::neue_kategorie_zuruecknehmen(&offen.haushalt, id)?;
    Ok(KiSchrittErgebnis {
        ergebnis: KiMeldung { text, ton: "gut" },
        ansicht: ki::ansicht(&offen.haushalt, offen.heute())?,
    })
}
