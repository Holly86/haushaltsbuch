//! Befehle von AP3 (siehe docs/PLAN-SCHRITT-1.md). Vertrag: app/src/vertrag/buchungen.ts.
//! Muster: siehe befehle/mod.rs (async, `Antwort<T>`, Fehler als `Fehlermeldung`).
//! Hier wird nichts berechnet; alles kommt fertig aus `kern::kategorien`.

use kern::kategorien::KategorieRueckweg;
use kern::kategorien::erstattungen::{self, ErstattungHerkunft, ErstattungRueckweg};
use kern::kategorien::liste::{self, Anfrage, BuchungDetail, BuchungenAnsicht, TeilWunsch};
use kern::kategorien::verwaltung::{self, KategorienAnsicht, RegelWunsch};
use kern::kategorien::{self, aufteilen, regeln, umbuchungen};
use serde::Serialize;
use tauri::State;

use super::Antwort;
use crate::sitzung::Programm;

/// Ergebnis einer Änderung: fertiger Meldungstext und die neuen Daten.
#[derive(Serialize)]
pub struct Aenderung<T> {
    meldung: String,
    daten: T,
}

fn mit_detail(
    programm: &State<'_, Programm>,
    id: i64,
    meldung: &str,
    aendern: impl FnOnce(&kern::Haushalt) -> kern::Ergebnis<()>,
) -> Antwort<Aenderung<BuchungDetail>> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    aendern(haushalt)?;
    Ok(Aenderung {
        meldung: meldung.into(),
        daten: liste::detail(haushalt, id)?,
    })
}

fn mit_verwaltung(
    programm: &State<'_, Programm>,
    aendern: impl FnOnce(&kern::Haushalt) -> kern::Ergebnis<String>,
) -> Antwort<Aenderung<KategorienAnsicht>> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let meldung = aendern(haushalt)?;
    Ok(Aenderung {
        meldung,
        daten: verwaltung::ansicht(haushalt)?,
    })
}

#[tauri::command]
pub async fn buchungen_ansicht(
    programm: State<'_, Programm>,
    anfrage: Anfrage,
) -> Antwort<BuchungenAnsicht> {
    let stand = programm.stand();
    let offen = stand.offen()?;
    Ok(liste::ansicht(&offen.haushalt, offen.heute(), &anfrage)?)
}

#[tauri::command]
pub async fn buchung_detail(programm: State<'_, Programm>, id: i64) -> Antwort<BuchungDetail> {
    let stand = programm.stand();
    Ok(liste::detail(&stand.offen()?.haushalt, id)?)
}

/// Nach dem Zuordnen: wie [`Aenderung`], dazu der Rückweg für „Rückgängig“ (fehlt bei „künftig immer so“).
#[derive(Serialize)]
pub struct KategorieGesetzt {
    meldung: String,
    daten: BuchungDetail,
    rueckweg: Option<KategorieRueckweg>,
}

#[tauri::command]
pub async fn buchung_kategorie_setzen(
    programm: State<'_, Programm>,
    id: i64,
    kategorie: Option<i64>,
    kuenftig: bool,
) -> Antwort<KategorieGesetzt> {
    let meldung = if kuenftig {
        "Kategorie gespeichert. Künftige Buchungen dieser Gegenpartei bekommen sie automatisch."
    } else {
        "Kategorie gespeichert."
    };
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let rueckweg = kategorien::kategorie_setzen_mit_rueckweg(haushalt, id, kategorie, kuenftig)?;
    Ok(KategorieGesetzt {
        meldung: meldung.into(),
        daten: liste::detail(haushalt, id)?,
        rueckweg,
    })
}

/// „Rückgängig“ in der Meldung nach dem Zuordnen.
#[tauri::command]
pub async fn buchung_kategorie_zuruecknehmen(
    programm: State<'_, Programm>,
    id: i64,
    rueckweg: KategorieRueckweg,
) -> Antwort<Aenderung<BuchungDetail>> {
    mit_detail(&programm, id, "Zuordnung zurückgenommen.", |h| {
        kategorien::kategorie_zuruecknehmen(h, id, &rueckweg)
    })
}

#[tauri::command]
pub async fn buchung_vorschlag_bestaetigen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<Aenderung<BuchungDetail>> {
    // „Übernehmen“ bei einem Vorschlag, „Stimmt so“ bei einer Zuordnung der KI oder des
    // Händlerwissens.
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let vorschlag = liste::detail(haushalt, id)?.vorschlag;
    kategorien::vorschlag_bestaetigen(haushalt, id)?;
    Ok(Aenderung {
        meldung: if vorschlag {
            "Vorschlag übernommen."
        } else {
            "Zuordnung bestätigt – sie gilt jetzt als von Hand gesetzt."
        }
        .into(),
        daten: liste::detail(haushalt, id)?,
    })
}

#[tauri::command]
pub async fn buchung_notiz_setzen(
    programm: State<'_, Programm>,
    id: i64,
    notiz: String,
) -> Antwort<Aenderung<BuchungDetail>> {
    mit_detail(&programm, id, "Notiz gespeichert.", |h| {
        kategorien::notiz_setzen(h, id, &notiz)
    })
}

#[tauri::command]
pub async fn buchung_aufteilen(
    programm: State<'_, Programm>,
    id: i64,
    art: String,
    teile: Vec<TeilWunsch>,
) -> Antwort<Aenderung<BuchungDetail>> {
    mit_detail(
        &programm,
        id,
        "Aufgeteilt. Die Teile ergeben die Buchung centgenau.",
        |h| liste::aufteilen_aus_eingabe(h, id, &art, &teile),
    )
}

#[tauri::command]
pub async fn buchung_aufteilung_aufheben(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<Aenderung<BuchungDetail>> {
    mit_detail(&programm, id, "Aufteilung aufgehoben.", |h| {
        aufteilen::aufheben(h, id)
    })
}

#[tauri::command]
pub async fn umbuchung_verbinden(
    programm: State<'_, Programm>,
    id: i64,
    gegen_id: i64,
) -> Antwort<Aenderung<BuchungDetail>> {
    mit_detail(
        &programm,
        id,
        "Als Umbuchung verbunden. Beide Seiten zählen nicht mehr als Einnahme oder Ausgabe.",
        |h| umbuchungen::verbinden(h, id, gegen_id),
    )
}

#[tauri::command]
pub async fn umbuchung_loesen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<Aenderung<BuchungDetail>> {
    mit_detail(
        &programm,
        id,
        "Umbuchung gelöst. Das Programm verbindet diese beiden nicht wieder von selbst.",
        |h| umbuchungen::loesen(h, id),
    )
}

#[tauri::command]
pub async fn kategorien_ansicht(programm: State<'_, Programm>) -> Antwort<KategorienAnsicht> {
    let stand = programm.stand();
    Ok(verwaltung::ansicht(&stand.offen()?.haushalt)?)
}

#[tauri::command]
pub async fn kategorie_anlegen(
    programm: State<'_, Programm>,
    eltern_id: Option<i64>,
    name: String,
    richtung: Option<String>,
) -> Antwort<Aenderung<KategorienAnsicht>> {
    mit_verwaltung(&programm, |h| {
        kategorien::anlegen(h, eltern_id, &name, richtung.as_deref())?;
        Ok(format!("Kategorie „{}“ angelegt.", name.trim()))
    })
}

#[tauri::command]
pub async fn kategorie_umbenennen(
    programm: State<'_, Programm>,
    id: i64,
    name: String,
) -> Antwort<Aenderung<KategorienAnsicht>> {
    mit_verwaltung(&programm, |h| {
        kategorien::umbenennen(h, id, &name)?;
        Ok("Name gespeichert.".into())
    })
}

#[tauri::command]
pub async fn kategorie_ausblenden(
    programm: State<'_, Programm>,
    id: i64,
    ausblenden: bool,
) -> Antwort<Aenderung<KategorienAnsicht>> {
    mit_verwaltung(&programm, |h| {
        kategorien::ausblenden(h, id, ausblenden)?;
        Ok(if ausblenden {
            "Ausgeblendet. Alte Buchungen behalten die Kategorie.".into()
        } else {
            "Wieder eingeblendet.".into()
        })
    })
}

#[tauri::command]
pub async fn regel_speichern(
    programm: State<'_, Programm>,
    regel: RegelWunsch,
) -> Antwort<Aenderung<KategorienAnsicht>> {
    mit_verwaltung(&programm, |h| verwaltung::regel_speichern(h, &regel))
}

#[tauri::command]
pub async fn regel_loeschen(
    programm: State<'_, Programm>,
    id: i64,
) -> Antwort<Aenderung<KategorienAnsicht>> {
    mit_verwaltung(&programm, |h| {
        regeln::loeschen(h, id)?;
        Ok("Regel gelöscht. Schon zugeordnete Buchungen behalten ihre Kategorie.".into())
    })
}

// ── Schritt 8 · S: Schlagwörter und Export ──────────────────────────────────

/// Setzt die Schlagwörter einer Buchung neu (ganze Buchung und je Teil einer Aufteilung).
#[tauri::command]
pub async fn buchung_schlagwoerter_setzen(
    programm: State<'_, Programm>,
    id: i64,
    ganz: Vec<String>,
    teile: Vec<Vec<String>>,
) -> Antwort<Aenderung<BuchungDetail>> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let meldung = kern::schlagwoerter::setzen(haushalt, id, &ganz, &teile)?;
    Ok(Aenderung {
        meldung,
        daten: liste::detail(haushalt, id)?,
    })
}

/// Ein Schlagwort an mehrere Buchungen hängen oder von ihnen nehmen (Mehrfachauswahl).
#[tauri::command]
pub async fn buchungen_schlagwort(
    programm: State<'_, Programm>,
    ids: Vec<i64>,
    name: String,
    entfernen: bool,
) -> Antwort<String> {
    let stand = programm.stand();
    Ok(kern::schlagwoerter::mehrfach(
        &stand.offen()?.haushalt,
        &ids,
        &name,
        entfernen,
    )?)
}

/// „Vorschlag der KI“: nur Namen, gesetzt wird nichts. Auf die KI wird ohne Sperre gewartet.
#[tauri::command]
pub async fn buchung_schlagwort_vorschlag(
    app: tauri::AppHandle,
    id: i64,
) -> Antwort<kern::schlagwoerter::KiVorschlag> {
    Ok(
        crate::arbeit::mit_ki(&app, "Schlagwörter vorschlagen", move |h, heute| {
            kern::schlagwoerter::ki_vorschlagen(h, heute, id)
        })
        .await?,
    )
}

/// Die Buchungsliste mit allen Filtern als CSV; der Mensch wählt den Ort. `None` = abgebrochen.
#[tauri::command]
pub async fn buchungen_csv_speichern(
    app: tauri::AppHandle,
    programm: State<'_, Programm>,
    anfrage: Anfrage,
) -> Antwort<Option<String>> {
    // Erst den Inhalt erzeugen, dann den Dialog ohne gehaltene Sperre öffnen.
    let datei = {
        let stand = programm.stand();
        let offen = stand.offen()?;
        kern::auswertung::export::buchungen_csv(&offen.haushalt, offen.heute(), &anfrage)?
    };
    super::auswertung::speichern_mit_dialog(
        &app,
        "Buchungen als Tabelle speichern",
        &datei.dateiname,
        ("Tabelle (CSV)", "csv"),
        datei.inhalt.as_bytes(),
    )
}

// ── Schritt 9 · G: Erstattungen dem Kauf zuordnen ──────────────────────────

/// Nach dem Lösen: wie [`Aenderung`], dazu der Rückweg für „Rückgängig“.
#[derive(Serialize)]
pub struct ErstattungGeloest {
    meldung: String,
    daten: BuchungDetail,
    rueckweg: ErstattungRueckweg,
}

/// Verbindet eine Gutschrift mit einem Kauf (bei aufgeteilten Käufen mit einem Teil).
/// `id` ist die Buchung, deren Dialog offen ist.
#[tauri::command]
pub async fn erstattung_verbinden(
    programm: State<'_, Programm>,
    id: i64,
    gutschrift_id: i64,
    ausgabe_id: i64,
    teil_id: Option<i64>,
) -> Antwort<Aenderung<BuchungDetail>> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let meldung = erstattungen::verbinden(
        haushalt,
        gutschrift_id,
        ausgabe_id,
        teil_id,
        ErstattungHerkunft::VonHand,
    )?;
    Ok(Aenderung {
        meldung,
        daten: liste::detail(haushalt, id)?,
    })
}

/// Löst eine Gutschrift von ihrem Kauf; der Rückweg dient „Rückgängig“ in der Meldung.
#[tauri::command]
pub async fn erstattung_loesen(
    programm: State<'_, Programm>,
    id: i64,
    gutschrift_id: i64,
) -> Antwort<ErstattungGeloest> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let rueckweg = erstattungen::loesen(haushalt, gutschrift_id)?;
    Ok(ErstattungGeloest {
        meldung: "Verbindung gelöst. Die Gutschrift zählt wieder für sich (als Einnahme).".into(),
        daten: liste::detail(haushalt, id)?,
        rueckweg,
    })
}

/// „Rückgängig“ nach dem Lösen: verbindet wieder wie vorher.
#[tauri::command]
pub async fn erstattung_zuruecknehmen(
    programm: State<'_, Programm>,
    id: i64,
    gutschrift_id: i64,
    rueckweg: ErstattungRueckweg,
) -> Antwort<Aenderung<BuchungDetail>> {
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    erstattungen::zuruecknehmen(haushalt, gutschrift_id, &rueckweg)?;
    Ok(Aenderung {
        meldung: "Verbindung wiederhergestellt.".into(),
        daten: liste::detail(haushalt, id)?,
    })
}
