//! Befehle von S2 · Betriebe, EÜR und Übergabe an WISO (siehe docs/PLAN-SCHRITT-3.md). Vertrag: app/src/vertrag/betrieb.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet: Jeder Befehl reicht nur an den Kern weiter.
//! Kein Befehl zahlt, überweist oder übermittelt etwas an WISO oder das Finanzamt.

use kern::betrieb::anlagen::{self, AnlageEingabe};
use kern::betrieb::ansicht::{self, BetriebeAnsicht, BuchungZeile};
use kern::betrieb::journal::{self, PostenEingabe};
use kern::betrieb::rechnungen::{self, RechnungEingabe};
use kern::betrieb::ruecklage::{self, SteuerEingabe};
use kern::betrieb::{self, BetriebEingabe, UstStatus};
use kern::uebergabe::{self, UebergabeAnsicht};
use kern::{Cent, Fehler, datum};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::Antwort;
use crate::sitzung::Programm;

fn tag(text: &str) -> Result<datum::Tag, Fehler> {
    datum::lesen(text).ok_or_else(|| {
        Fehler::Ungueltig("Bitte ein Datum angeben, zum Beispiel 30.11.2026.".into())
    })
}

fn betrag(text: &str) -> Result<Cent, Fehler> {
    if text.trim().is_empty() {
        return Ok(Cent::NULL);
    }
    text.parse::<Cent>()
        .map_err(|e| Fehler::Ungueltig(e.to_string()))
}

/// Reiter Betriebe: Liste und der gewählte Betrieb im gewählten Jahr. Meldet vorher, was in
/// „Zu erledigen“ gehört (überfällige Rechnung, fällige Steuer, Prüffall am Jahreswechsel).
#[tauri::command]
pub async fn betriebe_ansicht(
    programm: State<'_, Programm>,
    betrieb_id: Option<i64>,
    jahr: Option<i32>,
) -> Antwort<BetriebeAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    betrieb::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(ansicht::betriebe(
        &offen.haushalt,
        offen.heute(),
        betrieb_id,
        jahr,
    )?)
}

/// Legt einen Betrieb an (ohne `id`) oder ändert ihn. Antwort: seine Kennung.
#[tauri::command]
pub async fn betrieb_speichern(
    programm: State<'_, Programm>,
    eingabe: BetriebEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(betrieb::speichern(&stand.offen()?.haushalt, &eingabe)?)
}

/// `status`: „kleinunternehmer“ oder „regel“, gültig ab `ab`.
#[tauri::command]
pub async fn betrieb_ust_setzen(
    programm: State<'_, Programm>,
    betrieb_id: i64,
    ab: String,
    status: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(betrieb::ust_setzen(
        &stand.offen()?.haushalt,
        betrieb_id,
        tag(&ab)?,
        UstStatus::lesen(&status),
    )?)
}

#[tauri::command]
pub async fn betrieb_ust_entfernen(
    programm: State<'_, Programm>,
    betrieb_id: i64,
    ab: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(betrieb::ust_entfernen(
        &stand.offen()?.haushalt,
        betrieb_id,
        tag(&ab)?,
    )?)
}

/// Buchungen aller Konten, die noch nirgends steuerlich zählen und zum Suchtext passen.
#[tauri::command]
pub async fn betrieb_buchungen_suchen(
    programm: State<'_, Programm>,
    betrieb_id: i64,
    jahr: i32,
    text: String,
) -> Antwort<Vec<BuchungZeile>> {
    let stand = programm.stand();
    Ok(ansicht::buchungen_suchen(
        &stand.offen()?.haushalt,
        betrieb_id,
        jahr,
        &text,
    )?)
}

/// Journalzeile anlegen (mit Buchung oder bar) oder ändern. Antwort: ihre Kennung.
#[tauri::command]
pub async fn betrieb_posten_speichern(
    programm: State<'_, Programm>,
    eingabe: PostenEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(journal::posten_speichern(
        &stand.offen()?.haushalt,
        &eingabe,
    )?)
}

#[tauri::command]
pub async fn betrieb_posten_entfernen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(journal::posten_entfernen(&stand.offen()?.haushalt, id)?)
}

/// Prüffall am Jahreswechsel entscheiden: Die Zeile zählt im gewählten Jahr.
#[tauri::command]
pub async fn betrieb_jahreswechsel(
    programm: State<'_, Programm>,
    posten_id: i64,
    jahr: i32,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(journal::jahreswechsel_entscheiden(
        &stand.offen()?.haushalt,
        posten_id,
        jahr,
    )?)
}

#[tauri::command]
pub async fn betrieb_rechnung_speichern(
    programm: State<'_, Programm>,
    eingabe: RechnungEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(rechnungen::speichern(&stand.offen()?.haushalt, &eingabe)?)
}

#[tauri::command]
pub async fn betrieb_rechnung_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(rechnungen::loeschen(&stand.offen()?.haushalt, id)?)
}

/// „Damit rechne ich nicht mehr“ (`aufgegeben` = true) oder wieder offen.
#[tauri::command]
pub async fn betrieb_rechnung_aufgeben(
    programm: State<'_, Programm>,
    id: i64,
    aufgegeben: bool,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(rechnungen::aufgeben(
        &stand.offen()?.haushalt,
        id,
        aufgegeben,
    )?)
}

/// Abweichend erwarteter Zahlungstag; leerer Text = wieder zur Fälligkeit.
#[tauri::command]
pub async fn betrieb_rechnung_erwartet(
    programm: State<'_, Programm>,
    id: i64,
    tag_text: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let erwartet = if tag_text.trim().is_empty() {
        None
    } else {
        Some(tag(&tag_text)?)
    };
    Ok(rechnungen::erwartet_setzen(
        &stand.offen()?.haushalt,
        id,
        erwartet,
    )?)
}

/// Ordnet eine Buchung der Rechnung als Zahlung zu.
#[tauri::command]
pub async fn betrieb_rechnung_zahlung(
    programm: State<'_, Programm>,
    rechnung_id: i64,
    umsatz_id: i64,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(rechnungen::zahlung_zuordnen(
        &stand.offen()?.haushalt,
        rechnung_id,
        umsatz_id,
        "hand",
    )?)
}

/// Zahlung ohne Bankbewegung (bar).
#[tauri::command]
pub async fn betrieb_rechnung_bar(
    programm: State<'_, Programm>,
    rechnung_id: i64,
    tag_text: String,
    betrag_text: String,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(rechnungen::zahlung_bar(
        &stand.offen()?.haushalt,
        rechnung_id,
        tag(&tag_text)?,
        betrag(&betrag_text)?,
    )?)
}

#[tauri::command]
pub async fn betrieb_anlage_speichern(
    programm: State<'_, Programm>,
    eingabe: AnlageEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(anlagen::speichern(&stand.offen()?.haushalt, &eingabe)?)
}

#[tauri::command]
pub async fn betrieb_anlage_entfernen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(anlagen::entfernen(&stand.offen()?.haushalt, id)?)
}

/// Geplante oder festgesetzte Steuer eintragen oder ändern.
#[tauri::command]
pub async fn betrieb_steuer_speichern(
    programm: State<'_, Programm>,
    eingabe: SteuerEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ruecklage::steuer_speichern(
        &offen.haushalt,
        &eingabe,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn betrieb_steuer_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ruecklage::steuer_loeschen(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

/// Die Steuer wurde mit dieser Buchung gezahlt: löst die Rücklage genau einmal.
#[tauri::command]
pub async fn betrieb_steuer_zahlung(
    programm: State<'_, Programm>,
    steuer_id: i64,
    umsatz_id: i64,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ruecklage::steuerzahlung_zuordnen(
        &offen.haushalt,
        steuer_id,
        umsatz_id,
        offen.heute(),
    )?)
}

/// Richtet die Steuerrücklage als Rücklagentopf ein. Es wird nichts umgebucht.
#[tauri::command]
pub async fn betrieb_ruecklage_einrichten(
    programm: State<'_, Programm>,
    betrieb_id: i64,
    konto_id: i64,
    reserviert: String,
    zufuehrung: String,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ruecklage::topf_einrichten(
        &offen.haushalt,
        betrieb_id,
        konto_id,
        betrag(&reserviert)?,
        betrag(&zufuehrung)?,
        offen.heute(),
    )?)
}

/// Reiter „Übergabe an WISO“: Paket eines Jahres mit Status und Fassungen.
#[tauri::command]
pub async fn uebergabe_ansicht(
    programm: State<'_, Programm>,
    jahr: Option<i32>,
) -> Antwort<UebergabeAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    uebergabe::aufgaben_aktualisieren(&offen.haushalt, offen.heute())?;
    Ok(uebergabe::ansicht(&offen.haushalt, jahr, offen.heute())?)
}

/// `status`: „offen“, „in_wiso“ oder „abgeglichen“.
#[tauri::command]
pub async fn uebergabe_status_setzen(
    programm: State<'_, Programm>,
    jahr: i32,
    schluessel: String,
    status: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let status = uebergabe::Status::lesen(&status)
        .ok_or_else(|| Fehler::Ungueltig("Diesen Status gibt es nicht.".into()))?;
    Ok(uebergabe::status_setzen(
        &offen.haushalt,
        jahr,
        &schluessel,
        status,
        offen.heute(),
    )?)
}

/// Bestätigt den heutigen Stand als Fassung. Antwort: ihre Nummer.
#[tauri::command]
pub async fn uebergabe_bestaetigen(programm: State<'_, Programm>, jahr: i32) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(uebergabe::bestaetigen(
        &offen.haushalt,
        jahr,
        offen.heute(),
    )?)
}

/// Speichert das Paket als ZIP mit CSV-Dateien; der Mensch wählt den Ort. `None` = abgebrochen.
#[tauri::command]
pub async fn uebergabe_exportieren(
    app: AppHandle,
    programm: State<'_, Programm>,
    jahr: i32,
) -> Antwort<Option<String>> {
    // Erst den Inhalt erzeugen, dann den Dialog ohne gehaltene Sperre öffnen.
    let (dateiname, inhalt) = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        uebergabe::zip_erstellen(&offen.haushalt, jahr, offen.heute())?
    };
    let Some(ziel) = app
        .dialog()
        .file()
        .set_title("Übergabe an WISO speichern")
        .set_file_name(&dateiname)
        .add_filter("ZIP-Archiv", &["zip"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let pfad = ziel
        .into_path()
        .map_err(|_| Fehler::Ungueltig("Dieser Ort kann nicht verwendet werden.".into()))?;
    std::fs::write(&pfad, inhalt).map_err(Fehler::from)?;
    Ok(Some(format!("Gespeichert: {}", pfad.display())))
}
