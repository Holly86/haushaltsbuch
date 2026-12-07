//! Befehle von P3 (siehe docs/PLAN-SCHRITT-2.md). Vertrag: app/src/vertrag/vertraege.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//!
//! Hier wird nichts berechnet: Listen, Tilgungsplan, Varianten und Entwürfe kommen fertig aus
//! `kern::vertraege` und `kern::waechter`. Kein Befehl zahlt, kündigt oder verschickt etwas.

use kern::schreiben::Schreiben;
use kern::vertraege::ansicht::{
    self, ForderungEingabe, FristEingabe, VariantenAnsicht, VariantenEingabe, VertraegeAnsicht,
    VertragDetail, VertragEingabe,
};
use kern::vertraege::markt::{self, Gelesen, MarktArt, MarktEingabe};
use kern::vertraege::massnahmen::{
    self, MassnahmeEingabe, MassnahmenAnsicht, MassnahmenErgebnis, UmgesetztEingabe,
};
use kern::vertraege::vergleich::{self, AngabenEingabe, VergleichAnsicht};
use kern::vertraege::{self, Status, briefe, forderungen, fristen, zahlungen, zinsstatistik};
use kern::{Fehler, waechter};
use tauri::{AppHandle, State};

use super::Antwort;
use crate::arbeit;
use crate::sitzung::Programm;

#[tauri::command]
pub async fn vertraege_ansicht(programm: State<'_, Programm>) -> Antwort<VertraegeAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ansicht::uebersicht(&offen.haushalt, offen.heute())?)
}

/// Einzelheiten eines Vertrags; `jahr` wählt die Jahressicht Soll/Ist.
#[tauri::command]
pub async fn vertrag_detail(
    programm: State<'_, Programm>,
    id: i64,
    jahr: Option<i32>,
) -> Antwort<VertragDetail> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ansicht::detail(
        &offen.haushalt,
        id,
        jahr,
        None,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn vertrag_speichern(
    programm: State<'_, Programm>,
    vertrag: VertragEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ansicht::speichern(
        &offen.haushalt,
        &vertrag,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn vertrag_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(vertraege::loeschen(&stand.offen()?.haushalt, id)?)
}

/// Status von Hand: `laeuft`, `gekuendigt` oder `abgezahlt`; `zum` als „31.12.2027“.
#[tauri::command]
pub async fn vertrag_status_setzen(
    programm: State<'_, Programm>,
    id: i64,
    status: Status,
    zum: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let zum = if zum.trim().is_empty() {
        None
    } else {
        Some(kern::plan::blatt::tag_lesen(&zum, "endet zum")?)
    };
    Ok(vertraege::status_setzen(
        &offen.haushalt,
        id,
        status,
        zum,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn vertrag_kondition_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vertraege::kondition_loeschen(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

/// Varianten zum Stichtag mit eigenen Angaben neu rechnen.
#[tauri::command]
pub async fn vertrag_varianten(
    programm: State<'_, Programm>,
    id: i64,
    eingabe: VariantenEingabe,
) -> Antwort<VariantenAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let vertrag = vertraege::laden(&offen.haushalt, id)?;
    ansicht::varianten(&offen.haushalt, &vertrag, Some(&eingabe), offen.heute())?.ok_or_else(|| {
        Fehler::Ungueltig("Für diesen Vertrag gibt es keine Varianten mehr.".into()).into()
    })
}

#[tauri::command]
pub async fn vertrag_zahlung_zuordnen(
    programm: State<'_, Programm>,
    id: i64,
    umsatz_id: i64,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(zahlungen::zuordnen(
        &offen.haushalt,
        id,
        umsatz_id,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn vertrag_zahlung_loesen(programm: State<'_, Programm>, umsatz_id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(zahlungen::loesen(&stand.offen()?.haushalt, umsatz_id)?)
}

#[tauri::command]
pub async fn vertrag_frist_speichern(
    programm: State<'_, Programm>,
    frist: FristEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(ansicht::frist_speichern(
        &offen.haushalt,
        &frist,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn vertrag_frist_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(fristen::loeschen(&offen.haushalt, id, offen.heute())?)
}

/// Entwurf einer Kündigung. Verschickt wird nichts.
#[tauri::command]
pub async fn vertrag_kuendigung_entwerfen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<Schreiben> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    let vertrag = vertraege::laden(&offen.haushalt, id)?;
    Ok(briefe::kuendigung(
        &offen.haushalt,
        &vertrag,
        offen.heute(),
    )?)
}

/// Frei werdende Rate: `reserve`, `kredit` oder `frei`. Legt nur einen Planposten an.
#[tauri::command]
pub async fn vertrag_frei_entscheiden(
    programm: State<'_, Programm>,
    id: i64,
    entscheidung: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(zahlungen::frei_beantworten(
        &offen.haushalt,
        id,
        &entscheidung,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn waechter_in_ordnung(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(waechter::in_ordnung(&stand.offen()?.haushalt, id)?)
}

/// Entwurf zum Hinweis (Widerspruch, Rückforderung). Verschickt wird nichts.
#[tauri::command]
pub async fn waechter_schreiben(programm: State<'_, Programm>, id: i64) -> Antwort<Schreiben> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(waechter::schreiben_entwerfen(
        &offen.haushalt,
        id,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn forderung_speichern(
    programm: State<'_, Programm>,
    forderung: ForderungEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    Ok(ansicht::forderung_speichern(
        &stand.offen()?.haushalt,
        &forderung,
    )?)
}

#[tauri::command]
pub async fn forderung_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(forderungen::loeschen(&stand.offen()?.haushalt, id)?)
}

/// „Kommt nicht mehr“ bzw. wieder öffnen.
#[tauri::command]
pub async fn forderung_aufgeben(
    programm: State<'_, Programm>,
    id: i64,
    aufgegeben: bool,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(forderungen::aufgeben(
        &stand.offen()?.haushalt,
        id,
        aufgegeben,
    )?)
}

#[tauri::command]
pub async fn forderung_eingang_zuordnen(
    programm: State<'_, Programm>,
    id: i64,
    umsatz_id: i64,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(forderungen::eingang_zuordnen(
        &stand.offen()?.haushalt,
        id,
        umsatz_id,
    )?)
}

#[tauri::command]
pub async fn forderung_eingang_loesen(
    programm: State<'_, Programm>,
    umsatz_id: i64,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(forderungen::eingang_loesen(
        &stand.offen()?.haushalt,
        umsatz_id,
    )?)
}

// ── Schritt 4 · T2: Vergleichen, Markt, Maßnahmen (docs/PLAN-SCHRITT-4.md) ──
// Auch hier wird nur gerechnet und festgehalten. Kein Befehl wechselt, kündigt oder zahlt etwas.

/// Reiter „Vergleichen“: Versicherungen neben ihren Angeboten, Kredite neben dem Markt.
#[tauri::command]
pub async fn vergleich_ansicht(programm: State<'_, Programm>) -> Antwort<VergleichAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(vergleich::ansicht(&offen.haushalt, offen.heute())?)
}

/// Leistung, Selbstbehalt und Ausschlüsse der eigenen Versicherung.
#[tauri::command]
pub async fn versicherung_angaben_speichern(
    programm: State<'_, Programm>,
    angaben: AngabenEingabe,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(vergleich::angaben_eingabe_speichern(
        &stand.offen()?.haushalt,
        &angaben,
    )?)
}

/// Angebot oder Marktkondition von Hand – nur mit Quelle, Abrufdatum und „gültig bis“.
#[tauri::command]
pub async fn markt_speichern(
    programm: State<'_, Programm>,
    kondition: MarktEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(markt::eingabe_speichern(
        &offen.haushalt,
        &kondition,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn markt_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(markt::loeschen(&stand.offen()?.haushalt, id)?)
}

/// Der Mensch bestätigt (oder widerruft), dass die Leistung eines Angebots vergleichbar ist.
#[tauri::command]
pub async fn markt_vergleichbar_setzen(
    programm: State<'_, Programm>,
    id: i64,
    vergleichbar: bool,
) -> Antwort<()> {
    let stand = programm.stand();
    Ok(markt::vergleichbar_setzen(
        &stand.offen()?.haushalt,
        id,
        vergleichbar,
    )?)
}

/// „Aus Text lesen“: Die KI schlägt Felder vor (nur wenn sie eingeschaltet ist). Gespeichert wird nichts.
#[tauri::command]
pub async fn markt_aus_text(
    app: AppHandle,
    art: MarktArt,
    vertrag_id: Option<i64>,
    text: String,
) -> Antwort<Gelesen> {
    // Schritt 7: Warten auf die KI ohne Sperre.
    Ok(arbeit::mit_ki(&app, "Aus Text lesen", move |h, heute| {
        markt::aus_text_lesen(h, heute, art, vertrag_id, &text)
    })
    .await?)
}

/// Reiter „Maßnahmen“: was sich rechnen lässt und was umgesetzte Maßnahmen gebracht haben.
#[tauri::command]
pub async fn massnahmen_ansicht(programm: State<'_, Programm>) -> Antwort<MassnahmenAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(massnahmen::ansicht(&offen.haushalt, offen.heute())?)
}

/// Rechnet die gewählten Maßnahmen gemeinsam über die Vorschau aller Konten. Ändert nichts.
#[tauri::command]
pub async fn massnahmen_rechnen(
    programm: State<'_, Programm>,
    massnahmen: Vec<MassnahmeEingabe>,
) -> Antwort<MassnahmenErgebnis> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(kern::vertraege::massnahmen::rechnen(
        &offen.haushalt,
        &massnahmen,
        offen.heute(),
    )?)
}

/// Hält eine umgesetzte Maßnahme fest, damit ihre Wirkung gemessen wird.
#[tauri::command]
pub async fn massnahme_umgesetzt_speichern(
    programm: State<'_, Programm>,
    massnahme: UmgesetztEingabe,
) -> Antwort<i64> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(massnahmen::umgesetzt_eingabe_speichern(
        &offen.haushalt,
        &massnahme,
        offen.heute(),
    )?)
}

#[tauri::command]
pub async fn massnahme_umgesetzt_loeschen(programm: State<'_, Programm>, id: i64) -> Antwort<()> {
    let stand = programm.stand();
    Ok(massnahmen::umgesetzt_loeschen(
        &stand.offen()?.haushalt,
        id,
    )?)
}

// ── Schritt 9 · K: Marktzinsen der Bundesbank ────────────────────────────────

/// „Marktzinsen abrufen“: fragt die Reihen der MFI-Zinsstatistik ab – ohne Sperre des Haushalts
/// (nur Auftrag und Eintragen sind kurze Schritte), mit Stand in der Statusanzeige. Im
/// Beispielhaushalt kommen feste Beispielwerte, es geht nichts ins Netz.
#[tauri::command]
pub async fn markt_bundesbank_abrufen(
    app: AppHandle,
    programm: State<'_, Programm>,
) -> Antwort<zinsstatistik::Bericht> {
    let beispiel = programm.stand().offen()?.beispiel;
    let bericht = arbeit::in_schritten(&app, move |zugriff, melder, heute| {
        if beispiel {
            zinsstatistik::abrufen(zugriff, melder, &zinsstatistik::BeispielNetz, heute, true)
        } else {
            zinsstatistik::abrufen(
                zugriff,
                melder,
                &zinsstatistik::Bundesbank::default(),
                heute,
                true,
            )
        }
    })
    .await?;
    Ok(bericht.ok_or_else(|| Fehler::Ungueltig("Es wurde nichts abgerufen.".into()))?)
}

/// Art eines eigenen Kredits für den Vergleich mit dem Durchschnitt: `konsum` oder `wohnbau`.
#[tauri::command]
pub async fn vertrag_kreditart_setzen(
    programm: State<'_, Programm>,
    vertrag_id: i64,
    art: String,
) -> Antwort<()> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(zinsstatistik::kreditart_setzen(
        &offen.haushalt,
        vertrag_id,
        &art,
    )?)
}

/// Zugriff für den Faden in lib.rs: Sperre nur je Schritt, und nur, solange derselbe Haushalt offen ist.
struct FadenZugriff<'a> {
    programm: &'a Programm,
    datei: std::path::PathBuf,
}

impl kern::hintergrund::Zugriff for FadenZugriff<'_> {
    fn mit<T>(
        &self,
        schritt: impl FnOnce(&kern::Haushalt) -> kern::Ergebnis<T>,
    ) -> kern::Ergebnis<T> {
        let stand = self.programm.stand();
        match stand
            .offen
            .as_ref()
            .filter(|o| o.haushalt.speicherort() == self.datei)
        {
            Some(o) => schritt(&o.haushalt),
            None => Err(Fehler::Ungueltig(
                "Der Haushalt wurde inzwischen gesperrt oder gewechselt.".into(),
            )),
        }
    }
}

/// Für den Faden in lib.rs: Ist der automatische Abruf eingeschaltet und in diesem Monat noch nicht
/// gelungen, holt er die Marktzinsen (der Kern entscheidet). Der Beispielhaushalt geht nie von
/// selbst ins Netz. Rückgabe: Es wurde etwas eingetragen.
pub fn bundesbank_regelmaessig(programm: &Programm) -> bool {
    let (datei, heute) = {
        let stand = programm.stand();
        let Some(offen) = stand.offen.as_ref() else {
            return false;
        };
        if offen.beispiel || offen.haushalt.ist_nur_lesend() {
            return false;
        }
        (offen.haushalt.speicherort().to_path_buf(), offen.heute())
    };
    let zugriff = FadenZugriff { programm, datei };
    matches!(
        zinsstatistik::abrufen(
            &zugriff,
            &kern::hintergrund::Still,
            &zinsstatistik::Bundesbank::default(),
            heute,
            false,
        ),
        Ok(Some(b)) if b.ton != "achtung" || !b.text.starts_with("Die Bundesbank ist gerade nicht erreichbar")
    )
}
