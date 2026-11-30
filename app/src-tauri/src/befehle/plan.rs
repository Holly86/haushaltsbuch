//! Befehle von AP5 (siehe docs/PLAN-SCHRITT-1.md). Vertrag: app/src/vertrag/plan.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//!
//! Hier wird nichts berechnet: Monatsblatt und Vorschau kommen fertig aus `kern::plan` und `kern::prognose`.

use kern::datei::Quelle;
use kern::plan::blatt::{BetragFrage, Monatsblatt, PlanBuchungen, PostenAngaben, PostenEingabe};
use kern::plan::kalender::Monat;
use kern::plan::{self, Ausnahme, abgleich, blatt};
use kern::prognose::{self, ansicht::LiquiditaetAnsicht};
use kern::{Fehler, aufgaben};
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

fn monat_lesen(text: &str) -> Result<Monat, Fehler> {
    Monat::lesen(text).ok_or_else(|| Fehler::Ungueltig("Diesen Monat gibt es nicht.".into()))
}

/// Monatsblatt; ohne Angabe der laufende Monat.
#[tauri::command]
pub async fn plan_monatsblatt(
    programm: State<'_, Programm>,
    monat: Option<String>,
) -> Antwort<Monatsblatt> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let heute = offen.heute();
    let monat = match monat {
        Some(text) => monat_lesen(&text)?,
        None => Monat::von(heute),
    };
    Ok(blatt::monatsblatt(&offen.haushalt, monat, heute)?)
}

#[tauri::command]
pub async fn plan_posten(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
) -> Antwort<PostenAngaben> {
    let stand = programm.stand();
    Ok(blatt::posten_angaben(
        &stand.offen()?.haushalt,
        id,
        monat_lesen(&monat)?,
    )?)
}

#[tauri::command]
pub async fn plan_posten_speichern(
    programm: State<'_, Programm>,
    posten: PostenEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(blatt::posten_speichern(&stand.offen()?.haushalt, &posten)?)
}

#[tauri::command]
pub async fn plan_posten_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(plan::posten_loeschen(&stand.offen()?.haushalt, id)?)
}

/// Liest den eingegebenen Planbetrag und formuliert die Rückfrage „nur dieser Monat oder dauerhaft?“.
#[tauri::command]
pub async fn plan_betrag_frage(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
    betrag: String,
) -> Antwort<BetragFrage> {
    let stand = programm.stand();
    Ok(blatt::betrag_frage(
        &stand.offen()?.haushalt,
        id,
        monat_lesen(&monat)?,
        &betrag,
    )?)
}

#[tauri::command]
pub async fn plan_betrag_aendern(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
    betrag: String,
    dauerhaft: bool,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(blatt::betrag_aendern(
        &stand.offen()?.haushalt,
        id,
        monat_lesen(&monat)?,
        &betrag,
        dauerhaft,
    )?)
}

/// Ausnahme für einen Monat: `art` ist „entfaellt“ oder „verschoben“ (dann mit `datum`).
#[tauri::command]
pub async fn plan_ausnahme_setzen(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
    art: String,
    datum: Option<String>,
) -> Antwort<()> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let monat = monat_lesen(&monat)?;
    let bisher = plan::posten_laden(haushalt, id)?
        .ausnahmen
        .into_iter()
        .find(|a| a.monat == monat);
    let ausnahme = match art.as_str() {
        "entfaellt" => Ausnahme {
            monat,
            entfaellt: true,
            betrag: None,
            datum: None,
        },
        "verschoben" => Ausnahme {
            monat,
            entfaellt: false,
            // Ein schon abweichender Betrag dieses Monats bleibt beim Verschieben erhalten.
            betrag: bisher.filter(|a| !a.entfaellt).and_then(|a| a.betrag),
            datum: Some(blatt::tag_lesen(
                &datum.unwrap_or_default(),
                "verschieben auf",
            )?),
        },
        _ => return Err(Fehler::Ungueltig("Diese Ausnahme gibt es nicht.".into()).into()),
    };
    Ok(plan::ausnahme_setzen(haushalt, id, &ausnahme)?)
}

#[tauri::command]
pub async fn plan_ausnahme_entfernen(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(plan::ausnahme_entfernen(
        &stand.offen()?.haushalt,
        id,
        monat_lesen(&monat)?,
    )?)
}

/// Ausdrückliche Übernahme: Der Betrag dieses Monats gilt ab jetzt immer.
#[tauri::command]
pub async fn plan_ausnahme_uebernehmen(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(plan::ausnahme_uebernehmen(
        &stand.offen()?.haushalt,
        id,
        monat_lesen(&monat)?,
    )?)
}

/// Buchungen hinter einer Zeile des Monatsblatts.
#[tauri::command]
pub async fn plan_buchungen(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
) -> Antwort<PlanBuchungen> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(blatt::buchungen(
        &offen.haushalt,
        id,
        monat_lesen(&monat)?,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn plan_zuordnen(
    programm: State<'_, Programm>,
    id: i64,
    monat: String,
    umsatz_id: i64,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(abgleich::zuordnen(
        &stand.offen()?.haushalt,
        id,
        monat_lesen(&monat)?,
        umsatz_id,
    )?)
}

#[tauri::command]
pub async fn plan_loesen(programm: State<'_, Programm>, umsatz_id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(abgleich::loesen(&stand.offen()?.haushalt, umsatz_id)?)
}

/// Geld › Vorschau. Prüft dabei, ob ein Konto knapp wird, und meldet das in „Zu erledigen“.
#[tauri::command]
pub async fn vorschau_ansicht(programm: State<'_, Programm>) -> Antwort<LiquiditaetAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    prognose::engpaesse_melden(&offen.haushalt, offen.heute())?;
    Ok(prognose::ansicht::liquiditaet(
        &offen.haushalt,
        offen.heute(),
    )?)
}

/// Antwort auf einen Engpass: „umbuchung_vormerken“ legt einen einmaligen Planposten an
/// (es wird nichts überwiesen), „anders_loesen“ erledigt nur die Aufgabe.
#[tauri::command]
pub async fn plan_engpass_beantworten(
    programm: State<'_, Programm>,
    aufgabe_id: i64,
    antwort: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    aufgaben::beantworten(&offen.haushalt, aufgabe_id, Some(&antwort), Quelle::Hand)?;
    Ok(prognose::engpaesse_melden(&offen.haushalt, offen.heute())?)
}
