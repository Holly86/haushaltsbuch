//! Befehle von P4 (siehe docs/PLAN-SCHRITT-2.md). Vertrag: app/src/vertrag/besitz.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//!
//! Hier wird nichts berechnet: Gegenstände, Fristen, Belege, Energie und Suche kommen fertig aus
//! `kern::besitz`, `kern::energie` und `kern::suche`. Originale öffnet `eingang_original_oeffnen`.

use kern::besitz::ansicht::{
    BelegAnfrage, BelegDetails, BelegeAnsicht, BesitzAnsicht, GegenstandDetails,
};
use kern::besitz::{self, KaufEingabe};
use kern::energie::{
    self, EnergieAnsicht, FotoAnsicht, FotoErgebnis, TarifEingabe, ZaehlerEingabe,
};
use kern::schreiben::Schreiben;
use kern::suche::{self, SuchErgebnis};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

/// Gegenstände mit nächster Frist. Meldet vorher fällige Fristen in „Zu erledigen“.
#[tauri::command]
pub async fn besitz_ansicht(programm: State<'_, Programm>) -> Antwort<BesitzAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    besitz::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(besitz::ansicht::besitz(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn besitz_gegenstand(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<GegenstandDetails> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(besitz::ansicht::gegenstand(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

/// Legt einen Gegenstand an (ohne `id`) oder ändert ihn. Antwort: seine Kennung.
#[tauri::command]
pub async fn besitz_gegenstand_speichern(
    programm: State<'_, Programm>,
    eingabe: KaufEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let id = besitz::kauf_speichern(&offen.haushalt, &eingabe)?;
    besitz::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(id)
}

#[tauri::command]
pub async fn besitz_gegenstand_entfernen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(besitz::kauf_entfernen(&stand.offen()?.haushalt, id)?)
}

/// `umsatz:<id>`, `bar`, `keine` oder `wartet`.
#[tauri::command]
pub async fn besitz_zahlung(
    programm: State<'_, Programm>,
    kauf_id: i64,
    wahl: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(besitz::zahlung_setzen(
        &stand.offen()?.haushalt,
        kauf_id,
        &wahl,
    )?)
}

/// `vorgemerkt`, `behalten`, `zurueckgegeben` oder `offen`.
#[tauri::command]
pub async fn besitz_rueckgabe(
    programm: State<'_, Programm>,
    kauf_id: i64,
    wahl: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let wert = (wahl != "offen").then_some(wahl.as_str());
    besitz::rueckgabe_setzen(&offen.haushalt, kauf_id, wert)?;
    besitz::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(())
}

/// Entwurf an den Händler. Wird nicht verschickt.
#[tauri::command]
pub async fn besitz_maengel_schreiben(
    programm: State<'_, Programm>,
    kauf_id: i64,
    beschreibung: String,
) -> Antwort<Schreiben> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(besitz::maengel_schreiben(
        &offen.haushalt,
        kauf_id,
        &beschreibung,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn besitz_belege(
    programm: State<'_, Programm>,
    anfrage: BelegAnfrage,
) -> Antwort<BelegeAnsicht> {
    let stand = programm.stand();
    Ok(besitz::ansicht::belege(&stand.offen()?.haushalt, &anfrage)?)
}

#[tauri::command]
pub async fn besitz_beleg(programm: State<'_, Programm>, id: i64) -> Antwort<BelegDetails> {
    let stand = programm.stand();
    Ok(besitz::ansicht::beleg(&stand.offen()?.haushalt, id)?)
}

#[tauri::command]
pub async fn besitz_beleg_zuordnen(
    programm: State<'_, Programm>,
    dokument_id: i64,
    kauf_id: i64,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(besitz::beleg_verknuepfen(
        &stand.offen()?.haushalt,
        kauf_id,
        dokument_id,
    )?)
}

/// Zähler mit Hochrechnung. Meldet vorher deutliche Abweichungen in „Zu erledigen“.
#[tauri::command]
pub async fn energie_ansicht(programm: State<'_, Programm>) -> Antwort<EnergieAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    energie::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(energie::ansicht(&offen.haushalt, offen.heute())?)
}

#[tauri::command]
pub async fn energie_zaehler_speichern(
    programm: State<'_, Programm>,
    eingabe: ZaehlerEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(energie::zaehler_speichern(
        &stand.offen()?.haushalt,
        &eingabe,
    )?)
}

#[tauri::command]
pub async fn energie_tarif_speichern(
    programm: State<'_, Programm>,
    eingabe: TarifEingabe,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(energie::tarif_speichern(
        &stand.offen()?.haushalt,
        &eingabe,
    )?)
}

#[tauri::command]
pub async fn energie_ablesung_erfassen(
    programm: State<'_, Programm>,
    zaehler_id: i64,
    datum: String,
    stand: String,
) -> Antwort<()> {
    let programm_stand = programm.stand();
    energie::ablesung_erfassen(
        &programm_stand.offen()?.haushalt,
        zaehler_id,
        &datum,
        &stand,
    )?;
    Ok(())
}

#[tauri::command]
pub async fn energie_ablesung_entfernen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(energie::ablesung_entfernen(&stand.offen()?.haushalt, id)?)
}

// ── U2 Zählerstand per Foto ──

/// „Foto ablesen“ beim Zähler: Dateidialog von Windows (Fotos), dann über den Eingang mit
/// vorgewähltem Zähler. `None` = abgebrochen.
#[tauri::command]
pub async fn energie_foto_waehlen(
    app: AppHandle,
    programm: State<'_, Programm>,
    zaehler_id: i64,
) -> Antwort<Option<FotoErgebnis>> {
    {
        let stand = programm.stand();
        stand.offen()?.haushalt.schreibbar()?;
    }
    // Dialog ohne gehaltene Sperre öffnen; er kann lange offen sein.
    let gewaehlt = app
        .dialog()
        .file()
        .set_title("Foto des Zählers wählen")
        .add_filter("Fotos und Scans", &["jpg", "jpeg", "png", "pdf"])
        .blocking_pick_file();
    let Some(pfad) = gewaehlt.and_then(|d| d.into_path().ok()) else {
        return Ok(None);
    };
    // Schritt 7 · Review 3: Fragt das Ablesen die KI, wird ohne Sperre gewartet.
    Ok(Some(
        arbeit::mit_ki(&app, "Zählerfoto lesen", move |h, _| {
            energie::foto_ablesen_von_pfad(h, zaehler_id, &pfad)
        })
        .await?,
    ))
}

/// Antwort auf die Rückfrage zu einem Zählerfoto (im Panel beim Zähler).
#[tauri::command]
pub async fn energie_foto_antworten(
    programm: State<'_, Programm>,
    aufgabe_id: i64,
    antwort: String,
) -> Antwort<FotoErgebnis> {
    let stand = programm.stand();
    Ok(energie::foto_antworten(
        &stand.offen()?.haushalt,
        aufgabe_id,
        &antwort,
    )?)
}

/// Stand von Hand eintragen, das Foto wird Beleg der Ablesung.
#[tauri::command]
pub async fn energie_foto_eintragen(
    programm: State<'_, Programm>,
    dokument_id: i64,
    zaehler_id: i64,
    datum: String,
    stand: String,
) -> Antwort<FotoErgebnis> {
    let programm_stand = programm.stand();
    Ok(energie::foto_eintragen(
        &programm_stand.offen()?.haushalt,
        dokument_id,
        zaehler_id,
        &datum,
        &stand,
    )?)
}

/// Das Foto einer Ablesung mit Angaben (Bild als data-URL).
#[tauri::command]
pub async fn energie_foto(programm: State<'_, Programm>, dokument_id: i64) -> Antwort<FotoAnsicht> {
    let stand = programm.stand();
    Ok(energie::foto_ansicht(
        &stand.offen()?.haushalt,
        dokument_id,
    )?)
}

/// Suche über alles (Strg K).
#[tauri::command]
pub async fn suchen(programm: State<'_, Programm>, text: String) -> Antwort<SuchErgebnis> {
    let stand = programm.stand();
    Ok(suche::suchen(&stand.offen()?.haushalt, &text)?)
}
