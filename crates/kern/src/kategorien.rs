//! AP3 · Kategorien, Regeln, Aufteilen, Umbuchungen und die Buchungsliste.
//! Siehe docs/PLAN-SCHRITT-1.md.
//!
//! Wer eine Kategorie setzt, wird mitgeschrieben (`umsatz.kategorie_herkunft`):
//! von Hand gesetzte Kategorien überschreibt die Automatik nie. Rangfolge:
//! Hand > Umbuchung/Bargeld erkannt > Regel > aus Export übernommen > Händlerwissen > Vorschlag.

pub mod aufteilen;
pub mod erstattungen; // Schritt 9 · G: Gutschriften dem Kauf zuordnen
pub mod haendler; // Schritt 7 · K: eingebautes Händlerwissen
pub mod liste;
pub mod regeln;
pub mod summen;
pub mod umbuchungen;
pub mod verwaltung;

use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Feste Kennung der Kategorie für Umbuchungen zwischen eigenen Konten.
pub const UMBUCHUNG: &str = "umbuchung";
/// Feste Kennung für Bargeldabhebungen ohne eigenes Bargeld-Konto (zählt als Ausgabe).
pub const BARGELD: &str = "bargeld";

const SCHLUESSEL_OHNE_KATEGORIE: &str = "kategorien.ohne_kategorie";
const ART_REGELVORSCHLAG: &str = "kategorien.regelvorschlag";

/// Woher die Kategorie eines Umsatzes stammt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Herkunft {
    /// Von Hand gesetzt. Die Automatik ändert das nie.
    Hand,
    /// Durch eine Regel.
    Regel,
    /// Umbuchung oder Bargeldabhebung erkannt.
    Automatik,
    /// Kategorie-Text aus einem Export oder einer älteren Datei.
    Uebernommen,
    /// Aus früheren Buchungen derselben Gegenpartei abgeleitet, noch nicht bestätigt.
    /// Auch ein unbestätigter Vorschlag der KI (Nachweis in `ki_entscheidung`).
    Vorschlag,
    /// Von der KI automatisch zugeordnet (Schwelle erreicht, S5 · Schema 18).
    Ki,
    /// Eingebautes Händlerwissen (Schritt 7 · Schema 29), ohne KI. Eine Regel darf es ersetzen.
    Haendler,
}

impl Herkunft {
    pub fn als_text(self) -> &'static str {
        match self {
            Herkunft::Hand => "hand",
            Herkunft::Regel => "regel",
            Herkunft::Automatik => "automatik",
            Herkunft::Uebernommen => "uebernommen",
            Herkunft::Vorschlag => "vorschlag",
            Herkunft::Ki => "ki",
            Herkunft::Haendler => "haendler",
        }
    }

    pub fn aus_text(text: &str) -> Option<Herkunft> {
        Some(match text {
            "hand" => Herkunft::Hand,
            "regel" => Herkunft::Regel,
            "automatik" => Herkunft::Automatik,
            "uebernommen" => Herkunft::Uebernommen,
            "vorschlag" => Herkunft::Vorschlag,
            "ki" => Herkunft::Ki,
            "haendler" => Herkunft::Haendler,
            _ => return None,
        })
    }

    /// Darf eine Regel diese Zuordnung ersetzen?
    pub fn regel_darf_ersetzen(herkunft: Option<Herkunft>) -> bool {
        matches!(
            herkunft,
            None | Some(
                Herkunft::Regel
                    | Herkunft::Uebernommen
                    | Herkunft::Vorschlag
                    | Herkunft::Ki
                    | Herkunft::Haendler
            )
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Kategorie {
    pub id: i64,
    pub name: String,
    pub eltern_id: Option<i64>,
    /// „einnahme“, „ausgabe“ oder „neutral“.
    pub richtung: String,
    pub kennung: Option<String>,
    pub aktiv: bool,
    /// Mit Hauptkategorie, z. B. „Wohnen › Reparatur“.
    pub pfad: String,
}

/// Alle Kategorien: jede Hauptkategorie, direkt gefolgt von ihren Unterkategorien.
pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Kategorie>> {
    let mut stmt = h.conn.prepare(
        "SELECT k.id, k.name, k.eltern_id, k.richtung, k.kennung, k.aktiv, e.name
         FROM kategorie k LEFT JOIN kategorie e ON e.id = k.eltern_id
         ORDER BY COALESCE(e.sortierung, k.sortierung), COALESCE(e.id, k.id),
                  k.eltern_id IS NOT NULL, k.sortierung, k.name",
    )?;
    let liste = stmt
        .query_map([], |r| {
            let name: String = r.get(1)?;
            let eltern_name: Option<String> = r.get(6)?;
            Ok(Kategorie {
                id: r.get(0)?,
                pfad: match &eltern_name {
                    Some(e) => format!("{e} › {name}"),
                    None => name.clone(),
                },
                name,
                eltern_id: r.get(2)?,
                richtung: r.get(3)?,
                kennung: r.get(4)?,
                aktiv: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

pub fn finden(h: &Haushalt, id: i64) -> Ergebnis<Kategorie> {
    alle(h)?
        .into_iter()
        .find(|k| k.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diese Kategorie gibt es nicht.".into()))
}

/// Id einer Kategorie mit fester Kennung (z. B. „umbuchung“).
pub fn id_von(h: &Haushalt, kennung: &str) -> Ergebnis<i64> {
    h.conn
        .query_row(
            "SELECT id FROM kategorie WHERE kennung = ?1",
            params![kennung],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig(format!("Die Kategorie „{kennung}“ fehlt.")))
}

/// Ids einer Kategorie und all ihrer Unterkategorien.
pub(crate) fn mit_unterkategorien(h: &Haushalt, id: i64) -> Ergebnis<Vec<i64>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id FROM kategorie WHERE id = ?1 OR eltern_id = ?1")?;
    let ids = stmt
        .query_map(params![id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Neue Kategorie. Mit `eltern_id` wird es eine Unterkategorie und übernimmt deren Richtung.
pub fn anlegen(
    h: &Haushalt,
    eltern_id: Option<i64>,
    name: &str,
    richtung: Option<&str>,
) -> Ergebnis<i64> {
    anlegen_durch(h, eltern_id, name, richtung, Quelle::Hand)
}

/// Schritt 7 · K: Unterkategorie, die die KI angelegt hat, weil keine passte. Gekennzeichnet
/// („von der KI angelegt“) und zurücknehmbar (`ki::kategorisieren::neue_kategorie_zuruecknehmen`).
pub(crate) fn anlegen_von_ki(h: &Haushalt, eltern_id: i64, name: &str) -> Ergebnis<i64> {
    let id = anlegen_durch(h, Some(eltern_id), name, None, Quelle::Ki)?;
    h.conn
        .execute("UPDATE kategorie SET von_ki = 1 WHERE id = ?1", params![id])?;
    Ok(id)
}

/// Schritt 7 · K: Hat die KI diese Kategorie angelegt?
pub fn von_ki(h: &Haushalt, id: i64) -> Ergebnis<bool> {
    Ok(h.conn
        .query_row(
            "SELECT von_ki FROM kategorie WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

/// Schritt 7 · K: Eine von der KI angelegte Kategorie entfernen, an der nichts mehr hängt.
pub(crate) fn von_ki_entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.conn.execute(
        "DELETE FROM kategorie_text WHERE kategorie_id = ?1",
        params![id],
    )?;
    h.conn.execute(
        "DELETE FROM kategorie WHERE id = ?1 AND von_ki = 1",
        params![id],
    )?;
    Ok(())
}

fn anlegen_durch(
    h: &Haushalt,
    eltern_id: Option<i64>,
    name: &str,
    richtung: Option<&str>,
    quelle: Quelle,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    let name = name.trim();
    if name.is_empty() {
        return Err(Fehler::Ungueltig(
            "Die Kategorie braucht einen Namen.".into(),
        ));
    }
    let richtung = match eltern_id {
        Some(e) => {
            let eltern = finden(h, e)?;
            if eltern.eltern_id.is_some() {
                return Err(Fehler::Ungueltig(
                    "Unterkategorien haben keine weiteren Unterkategorien.".into(),
                ));
            }
            eltern.richtung
        }
        None => richtung.unwrap_or("ausgabe").to_string(),
    };
    if !["einnahme", "ausgabe", "neutral"].contains(&richtung.as_str()) {
        return Err(Fehler::Ungueltig("Unbekannte Richtung.".into()));
    }
    let doppelt: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM kategorie WHERE eltern_id IS ?1 AND lower(name) = lower(?2))",
        params![eltern_id, name],
        |r| r.get(0),
    )?;
    if doppelt {
        return Err(Fehler::Ungueltig(format!(
            "Die Kategorie „{name}“ gibt es hier schon."
        )));
    }
    let sortierung: i64 = h.conn.query_row(
        "SELECT COALESCE(MAX(sortierung), 0) + 1 FROM kategorie WHERE eltern_id IS ?1",
        params![eltern_id],
        |r| r.get(0),
    )?;
    h.conn.execute(
        "INSERT INTO kategorie(name, eltern_id, richtung, sortierung) VALUES (?1, ?2, ?3, ?4)",
        params![name, eltern_id, richtung, sortierung],
    )?;
    let id = h.conn.last_insert_rowid();
    h.protokollieren(
        quelle,
        "kategorie",
        &format!(
            "Kategorie „{name}“ angelegt{}",
            if quelle == Quelle::Ki {
                " (von der KI)"
            } else {
                ""
            }
        ),
    )?;
    Ok(id)
}

pub fn umbenennen(h: &Haushalt, id: i64, name: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let name = name.trim();
    if name.is_empty() {
        return Err(Fehler::Ungueltig(
            "Die Kategorie braucht einen Namen.".into(),
        ));
    }
    let alt = finden(h, id)?;
    let doppelt: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM kategorie WHERE eltern_id IS ?1 AND lower(name) = lower(?2) AND id <> ?3)",
        params![alt.eltern_id, name, id],
        |r| r.get(0),
    )?;
    if doppelt {
        return Err(Fehler::Ungueltig(format!(
            "Die Kategorie „{name}“ gibt es hier schon."
        )));
    }
    h.conn.execute(
        "UPDATE kategorie SET name = ?2 WHERE id = ?1",
        params![id, name],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "kategorie",
        &format!("Kategorie „{}“ heißt jetzt „{name}“", alt.name),
    )
}

/// Ausgeblendete Kategorien bleiben an alten Buchungen, werden aber nicht mehr angeboten.
pub fn ausblenden(h: &Haushalt, id: i64, ausgeblendet: bool) -> Ergebnis<()> {
    h.schreibbar()?;
    let k = finden(h, id)?;
    if ausgeblendet && k.kennung.as_deref() == Some(UMBUCHUNG) {
        return Err(Fehler::Ungueltig(
            "Die Kategorie „Umbuchung“ braucht das Programm, um Umbuchungen aus den Summen herauszuhalten."
                .into(),
        ));
    }
    h.conn.execute(
        "UPDATE kategorie SET aktiv = ?2 WHERE id = ?1 OR eltern_id = ?1",
        params![id, !ausgeblendet],
    )?;
    if !ausgeblendet && let Some(e) = k.eltern_id {
        h.conn
            .execute("UPDATE kategorie SET aktiv = 1 WHERE id = ?1", params![e])?;
    }
    h.protokollieren(
        Quelle::Hand,
        "kategorie",
        &format!(
            "Kategorie „{}“ {}",
            k.pfad,
            if ausgeblendet {
                "ausgeblendet"
            } else {
                "wieder eingeblendet"
            }
        ),
    )
}

/// Sucht die Kategorie zu einem Text aus einem Export: Name einer Hauptkategorie,
/// „Haupt › Unter“, andere Schreibweise (`kategorie_text`) oder eindeutiger Name einer Unterkategorie.
pub fn aus_text(h: &Haushalt, text: &str) -> Ergebnis<Option<i64>> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return Ok(None);
    }
    let alle = alle(h)?;
    if let Some(k) = alle
        .iter()
        .find(|k| k.eltern_id.is_none() && k.name.to_lowercase() == t)
    {
        return Ok(Some(k.id));
    }
    if let Some(k) = alle.iter().find(|k| k.pfad.to_lowercase() == t) {
        return Ok(Some(k.id));
    }
    let andere: Option<i64> = h
        .conn
        .query_row(
            "SELECT kategorie_id FROM kategorie_text WHERE text = ?1",
            params![t],
            |r| r.get(0),
        )
        .optional()?;
    if andere.is_some() {
        return Ok(andere);
    }
    let unter: Vec<&Kategorie> = alle
        .iter()
        .filter(|k| k.eltern_id.is_some() && k.name.to_lowercase() == t)
        .collect();
    Ok(match unter.as_slice() {
        [eine] => Some(eine.id),
        _ => None,
    })
}

/// Merkt sich eine andere Schreibweise für eine Kategorie (z. B. aus einem Export).
pub fn schreibweise_merken(h: &Haushalt, text: &str, kategorie_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT INTO kategorie_text(text, kategorie_id) VALUES (?1, ?2)
         ON CONFLICT(text) DO UPDATE SET kategorie_id = excluded.kategorie_id",
        params![text.trim().to_lowercase(), kategorie_id],
    )?;
    Ok(())
}

/// Text zum Vergleichen: klein, nur Buchstaben und Ziffern, einfache Leerzeichen.
pub(crate) fn normal(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    let mut leer = true;
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            aus.push(c);
            leer = false;
        } else if !leer {
            aus.push(' ');
            leer = true;
        }
    }
    aus.trim_end().to_string()
}

/// Enthält `text` das `muster` als ganze Wörter? Beide schon `normal`.
pub(crate) fn enthaelt_woerter(text: &str, muster: &str) -> bool {
    !muster.is_empty() && format!(" {text} ").contains(&format!(" {muster} "))
}

/// Führt `f` ganz oder gar nicht aus. Nutzt einen Sicherungspunkt, damit es auch innerhalb
/// einer laufenden Transaktion (z. B. aus `aufgaben::beantworten`) funktioniert.
pub(crate) fn sicher<T>(h: &Haushalt, f: impl FnOnce() -> Ergebnis<T>) -> Ergebnis<T> {
    let schritt = h.schritt()?;
    let wert = f()?;
    schritt.commit()?;
    Ok(wert)
}

// ── Umsätze lesen ───────────────────────────────────────────────────────────

/// Ein Umsatz mit allem, was dieses Modul braucht.
#[derive(Clone, Debug)]
pub(crate) struct Umsatz {
    pub id: i64,
    pub konto_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    pub stufe: String,
    pub kategorie_text: Option<String>,
    pub kategorie_id: Option<i64>,
    pub herkunft: Option<Herkunft>,
    pub regel_id: Option<i64>,
    pub gegen_iban: Option<String>,
    pub gegenbuchung_id: Option<i64>,
    pub umbuchung_herkunft: Option<String>,
    pub notiz: String,
    pub wertstellung: Option<Tag>,
    pub herkunft_id: Option<i64>,
    pub quelle: String,
    pub aufgeteilt: bool,
}

const UMSATZ_SPALTEN: &str =
    "u.id, u.konto_id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck,
     u.stufe, u.kategorie, u.kategorie_id, u.kategorie_herkunft, u.regel_id, u.gegen_iban,
     u.gegenbuchung_id, u.umbuchung_herkunft, u.notiz, u.wertstellung, u.herkunft_id, u.quelle,
     EXISTS(SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)";

fn umsatz_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Umsatz> {
    let datum: String = r.get(2)?;
    let wertstellung: Option<String> = r.get(15)?;
    let herkunft: Option<String> = r.get(9)?;
    Ok(Umsatz {
        id: r.get(0)?,
        konto_id: r.get(1)?,
        datum: datum::lesen(&datum).ok_or_else(|| {
            rusqlite::Error::FromSqlConversionFailure(
                2,
                rusqlite::types::Type::Text,
                format!("ungültiges Datum {datum}").into(),
            )
        })?,
        betrag: Cent::new(r.get(3)?),
        gegenpartei: r.get(4)?,
        zweck: r.get(5)?,
        stufe: r.get(6)?,
        kategorie_text: r.get(7)?,
        kategorie_id: r.get(8)?,
        herkunft: herkunft.as_deref().and_then(Herkunft::aus_text),
        regel_id: r.get(10)?,
        gegen_iban: r.get(11)?,
        gegenbuchung_id: r.get(12)?,
        umbuchung_herkunft: r.get(13)?,
        notiz: r.get(14)?,
        wertstellung: wertstellung.as_deref().and_then(datum::lesen),
        herkunft_id: r.get(16)?,
        quelle: r.get(17)?,
        aufgeteilt: r.get(18)?,
    })
}

/// Umsätze nach Bedingung (`bedingung` bezieht sich auf `u`).
pub(crate) fn umsaetze(
    h: &Haushalt,
    bedingung: &str,
    werte: &[rusqlite::types::Value],
) -> Ergebnis<Vec<Umsatz>> {
    let sql =
        format!("SELECT {UMSATZ_SPALTEN} FROM umsatz u WHERE {bedingung} ORDER BY u.datum, u.id");
    let mut stmt = h.conn.prepare(&sql)?;
    let liste = stmt
        .query_map(params_from_iter(werte.iter()), umsatz_aus_zeile)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

pub(crate) fn umsatz(h: &Haushalt, id: i64) -> Ergebnis<Umsatz> {
    umsaetze(h, "u.id = ?1", &[id.into()])?
        .pop()
        .ok_or_else(|| Fehler::Ungueltig("Diese Buchung gibt es nicht.".into()))
}

pub(crate) fn umsaetze_mit_ids(h: &Haushalt, ids: &[i64]) -> Ergebnis<Vec<Umsatz>> {
    let mut alle = Vec::new();
    for teil in ids.chunks(500) {
        let platz = vec!["?"; teil.len()].join(",");
        let werte: Vec<rusqlite::types::Value> = teil.iter().map(|i| (*i).into()).collect();
        alle.extend(umsaetze(h, &format!("u.id IN ({platz})"), &werte)?);
    }
    Ok(alle)
}

pub(crate) fn kategorie_schreiben(
    h: &Haushalt,
    umsatz_id: i64,
    kategorie_id: Option<i64>,
    herkunft: Option<Herkunft>,
    regel_id: Option<i64>,
) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE umsatz SET kategorie_id = ?2, kategorie_herkunft = ?3, regel_id = ?4 WHERE id = ?1",
        params![
            umsatz_id,
            kategorie_id,
            herkunft.map(Herkunft::als_text),
            regel_id
        ],
    )?;
    Ok(())
}

// ── Nach dem Buchen ─────────────────────────────────────────────────────────

/// Wird nach jedem Buchen neuer Umsätze aufgerufen: Kategorie-Texte übernehmen,
/// Umbuchungspaare erkennen, Regeln anwenden, Vorschläge aus eigenen früheren Buchungen machen,
/// eingebautes Händlerwissen (Schritt 7; das eigene Verhalten geht dem allgemeinen Wissen vor),
/// „ohne Kategorie“ melden.
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    h.schreibbar()?;
    if neue_umsaetze.is_empty() {
        return Ok(());
    }
    texte_uebernehmen(h, neue_umsaetze)?;
    umbuchungen::erkennen(h, neue_umsaetze)?;
    regeln::anwenden(h, neue_umsaetze)?;
    vorschlaege_machen(h, neue_umsaetze)?;
    haendler::anwenden(h, neue_umsaetze)?;
    erstattungen::erkennen(h, neue_umsaetze)?; // Schritt 9 · G
    ohne_kategorie_melden(h)?;
    Ok(())
}

/// Kategorie-Texte aus Exporten in echte Kategorien überführen.
fn texte_uebernehmen(h: &Haushalt, ids: &[i64]) -> Ergebnis<()> {
    for u in umsaetze_mit_ids(h, ids)? {
        if u.kategorie_id.is_some() || u.herkunft.is_some() {
            continue;
        }
        let Some(text) = u.kategorie_text.as_deref() else {
            continue;
        };
        if let Some(k) = aus_text(h, text)? {
            kategorie_schreiben(h, u.id, Some(k), Some(Herkunft::Uebernommen), None)?;
        }
    }
    Ok(())
}

/// Für Umsätze ohne Kategorie: Haben die letzten Buchungen derselben Gegenpartei (mindestens zwei)
/// alle dieselbe Kategorie, wird sie als Vorschlag gesetzt. Ein Vorschlag zählt in den Summen
/// unter seiner Kategorie, wird aber als „Vorschlag“ gezeigt, bis jemand ihn bestätigt.
fn vorschlaege_machen(h: &Haushalt, ids: &[i64]) -> Ergebnis<()> {
    let offen: Vec<Umsatz> = umsaetze_mit_ids(h, ids)?
        .into_iter()
        .filter(|u| {
            u.kategorie_id.is_none()
                && u.herkunft.is_none()
                && !u.aufgeteilt
                && !normal(&u.gegenpartei).is_empty()
        })
        .collect();
    if offen.is_empty() {
        return Ok(());
    }
    let bekannte = umsaetze(
        h,
        "u.kategorie_id IS NOT NULL AND COALESCE(u.kategorie_herkunft, '') <> 'vorschlag'",
        &[],
    )?;
    let mut je_gegenpartei: HashMap<String, Vec<&Umsatz>> = HashMap::new();
    for b in &bekannte {
        je_gegenpartei
            .entry(normal(&b.gegenpartei))
            .or_default()
            .push(b);
    }
    for u in offen {
        let Some(frueher) = je_gegenpartei.get(&normal(&u.gegenpartei)) else {
            continue;
        };
        let mut frueher: Vec<&&Umsatz> = frueher.iter().filter(|b| b.id != u.id).collect();
        frueher.sort_by(|a, b| b.datum.cmp(&a.datum).then(b.id.cmp(&a.id)));
        let letzte: Vec<i64> = frueher
            .iter()
            .take(3)
            .filter_map(|b| b.kategorie_id)
            .collect();
        if letzte.len() >= 2 && letzte.iter().all(|k| *k == letzte[0]) {
            kategorie_schreiben(h, u.id, Some(letzte[0]), Some(Herkunft::Vorschlag), None)?;
        }
    }
    Ok(())
}

/// Anzahl der Buchungen ohne Kategorie (aufgeteilte, Umbuchungspaare und mit einem Kauf
/// verbundene Gutschriften – sie zählen in der Kategorie des Kaufs – zählen nicht).
pub fn anzahl_ohne_kategorie(h: &Haushalt) -> Ergebnis<i64> {
    Ok(h.conn.query_row(
        "SELECT COUNT(*) FROM umsatz u
         WHERE u.kategorie_id IS NULL AND u.gegenbuchung_id IS NULL
           AND NOT EXISTS(SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)
           AND NOT EXISTS(SELECT 1 FROM erstattung_wirkung w WHERE w.umsatz_id = u.id)",
        [],
        |r| r.get(0),
    )?)
}

/// Sammelaufgabe „n Buchungen ohne Kategorie“. Erledigt sich selbst, sobald alle zugeordnet sind.
pub fn ohne_kategorie_melden(h: &Haushalt) -> Ergebnis<()> {
    let n = anzahl_ohne_kategorie(h)?;
    if n == 0 {
        aufgaben::erledigen_per_schluessel(h, SCHLUESSEL_OHNE_KATEGORIE, Quelle::Automatik)?;
        return Ok(());
    }
    let titel = if n == 1 {
        "1 Buchung ohne Kategorie".to_string()
    } else {
        format!("{n} Buchungen ohne Kategorie")
    };
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: SCHLUESSEL_OHNE_KATEGORIE,
            art: SCHLUESSEL_OHNE_KATEGORIE,
            titel: &titel,
            text: "Unter Geld › Buchungen mit dem Filter „ohne Kategorie“ zuordnen.",
            wichtig: false,
            faellig: None,
            bezug: None,
            antworten: Vec::new(),
        },
        true,
    )?;
    Ok(())
}

// ── Von Hand ändern ─────────────────────────────────────────────────────────

/// Setzt die Kategorie von Hand. Mit `kuenftig_immer_so` entsteht eine Regel für die Gegenpartei
/// (Rückgabe: deren Id). Nach mehreren gleichen Handzuordnungen wird eine Regel vorgeschlagen.
pub fn kategorie_setzen(
    h: &Haushalt,
    umsatz_id: i64,
    kategorie_id: Option<i64>,
    kuenftig_immer_so: bool,
) -> Ergebnis<Option<i64>> {
    h.schreibbar()?;
    let u = umsatz(h, umsatz_id)?;
    if u.aufgeteilt {
        return Err(Fehler::Ungueltig(
            "Diese Buchung ist aufgeteilt. Die Kategorien stehen an den Teilen.".into(),
        ));
    }
    let kategorie = kategorie_id.map(|k| finden(h, k)).transpose()?;
    if kuenftig_immer_so && kategorie.is_none() {
        return Err(Fehler::Ungueltig(
            "Für „künftig immer so“ bitte eine Kategorie wählen.".into(),
        ));
    }
    sicher(h, || {
        kategorie_schreiben(h, umsatz_id, kategorie_id, Some(Herkunft::Hand), None)?;
        h.protokollieren(
            Quelle::Hand,
            "kategorie",
            &format!(
                "Buchung {umsatz_id} ({}) → {}",
                u.gegenpartei,
                kategorie
                    .as_ref()
                    .map(|k| k.pfad.as_str())
                    .unwrap_or("ohne Kategorie")
            ),
        )?;
        let mut regel = None;
        if let Some(k) = &kategorie {
            if kuenftig_immer_so {
                regel = Some(regeln::aus_korrektur(h, &u, k.id)?);
            } else {
                regelvorschlag_pruefen(h, &u, k)?;
            }
        }
        ohne_kategorie_melden(h)?;
        Ok(regel)
    })
}

/// Rückweg nach einer Zuordnung von Hand: so stand die Buchung vorher. Die Oberfläche hält ihn
/// nur für den Knopf „Rückgängig“ in der Meldung fest und gibt ihn unverändert zurück.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KategorieRueckweg {
    pub kategorie_id: Option<i64>,
    pub herkunft: Option<Herkunft>,
    pub regel_id: Option<i64>,
}

/// Wie [`kategorie_setzen`], liefert aber den Rückweg für „Rückgängig“. Mit „künftig immer so“
/// gibt es keinen: Die Regel hat dann schon andere Buchungen zugeordnet; zurück geht es dort
/// über System › Kategorien und Regeln.
pub fn kategorie_setzen_mit_rueckweg(
    h: &Haushalt,
    umsatz_id: i64,
    kategorie_id: Option<i64>,
    kuenftig_immer_so: bool,
) -> Ergebnis<Option<KategorieRueckweg>> {
    let vorher = umsatz(h, umsatz_id)?;
    kategorie_setzen(h, umsatz_id, kategorie_id, kuenftig_immer_so)?;
    Ok((!kuenftig_immer_so).then_some(KategorieRueckweg {
        kategorie_id: vorher.kategorie_id,
        herkunft: vorher.herkunft,
        regel_id: vorher.regel_id,
    }))
}

/// „Rückgängig“: stellt Kategorie, Herkunft und Regel wieder her, wie sie vor der Zuordnung waren.
pub fn kategorie_zuruecknehmen(
    h: &Haushalt,
    umsatz_id: i64,
    rueckweg: &KategorieRueckweg,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let u = umsatz(h, umsatz_id)?;
    if u.aufgeteilt {
        return Err(Fehler::Ungueltig(
            "Diese Buchung wurde inzwischen aufgeteilt. Zurücknehmen geht nicht mehr.".into(),
        ));
    }
    let kategorie = rueckweg.kategorie_id.map(|k| finden(h, k)).transpose()?;
    // Eine inzwischen gelöschte Regel nicht wieder eintragen; die Kategorie bleibt dann als übernommen.
    let regel_id = match rueckweg.regel_id {
        Some(id) if regeln::alle(h)?.iter().any(|r| r.id == id) => Some(id),
        _ => None,
    };
    let herkunft = match (rueckweg.herkunft, regel_id) {
        (Some(Herkunft::Regel), None) => Some(Herkunft::Uebernommen),
        (herkunft, _) => herkunft,
    };
    sicher(h, || {
        kategorie_schreiben(h, umsatz_id, rueckweg.kategorie_id, herkunft, regel_id)?;
        h.protokollieren(
            Quelle::Hand,
            "kategorie",
            &format!(
                "Buchung {umsatz_id} ({}) zurückgenommen → {}",
                u.gegenpartei,
                kategorie
                    .as_ref()
                    .map(|k| k.pfad.as_str())
                    .unwrap_or("ohne Kategorie")
            ),
        )?;
        ohne_kategorie_melden(h)?;
        Ok(())
    })
}

/// Bestätigt einen Vorschlag oder eine automatische Zuordnung der KI bzw. des Händlerwissens
/// („Stimmt so“). Die Kategorie bleibt, gilt aber als von Hand gesetzt.
pub fn vorschlag_bestaetigen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    let u = umsatz(h, umsatz_id)?;
    let bestaetigbar = matches!(
        u.herkunft,
        Some(Herkunft::Vorschlag | Herkunft::Ki | Herkunft::Haendler)
    ) && u.kategorie_id.is_some()
        && !u.aufgeteilt;
    if !bestaetigbar {
        return Err(Fehler::Ungueltig(
            "Für diese Buchung gibt es nichts zu bestätigen.".into(),
        ));
    }
    kategorie_setzen(h, umsatz_id, u.kategorie_id, false).map(|_| ())
}

pub fn notiz_setzen(h: &Haushalt, umsatz_id: i64, notiz: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    umsatz(h, umsatz_id)?;
    h.conn.execute(
        "UPDATE umsatz SET notiz = ?2 WHERE id = ?1",
        params![umsatz_id, notiz.trim()],
    )?;
    Ok(())
}

/// IBAN der Gegenseite festhalten (für Importe, die sie kennen). Danach greifen IBAN-Regeln
/// und die Umbuchungserkennung über die IBAN.
pub fn gegen_iban_setzen(h: &Haushalt, umsatz_id: i64, iban: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let iban = crate::auszug::iban_normal(iban);
    h.conn.execute(
        "UPDATE umsatz SET gegen_iban = ?2 WHERE id = ?1",
        params![umsatz_id, if iban.is_empty() { None } else { Some(iban) }],
    )?;
    Ok(())
}

fn regelvorschlag_schluessel(gegenpartei: &str, kategorie_id: i64) -> String {
    format!(
        "{ART_REGELVORSCHLAG}:{}:{kategorie_id}",
        normal(gegenpartei)
    )
}

/// Nach der n-ten gleichen Handzuordnung für dieselbe Gegenpartei: Regelvorschlag als Aufgabe.
fn regelvorschlag_pruefen(h: &Haushalt, u: &Umsatz, k: &Kategorie) -> Ergebnis<()> {
    let gp = normal(&u.gegenpartei);
    if gp.is_empty() {
        return Ok(());
    }
    let ab: usize = einstellungen::lesen(h, "kategorien.regelvorschlag_ab")?
        .trim()
        .parse()
        .unwrap_or(3)
        .max(1);
    let gleiche = umsaetze(
        h,
        "u.kategorie_herkunft = 'hand' AND u.kategorie_id = ?1",
        &[k.id.into()],
    )?
    .into_iter()
    .filter(|x| normal(&x.gegenpartei) == gp)
    .count();
    if gleiche < ab {
        return Ok(());
    }
    // Gibt es schon eine Regel, die diese Gegenpartei so zuordnet, braucht es keinen Vorschlag.
    if let Some(r) = regeln::passende(h, u)?
        && r.kategorie_id == k.id
    {
        return Ok(());
    }
    let schluessel = regelvorschlag_schluessel(&u.gegenpartei, k.id);
    let titel = format!("Regel für „{}“ anlegen?", u.gegenpartei.trim());
    let text = format!(
        "{gleiche}-mal von Hand „{}“ zugeordnet. Künftig automatisch so?",
        k.pfad
    );
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel,
            art: ART_REGELVORSCHLAG,
            titel: &titel,
            text: &text,
            wichtig: false,
            faellig: None,
            bezug: Some(Bezug {
                art: "umsatz".into(),
                id: u.id,
            }),
            antworten: vec![
                Antwort {
                    kennung: "regel_anlegen".into(),
                    text: "Regel anlegen".into(),
                },
                Antwort {
                    kennung: "nein".into(),
                    text: "Nein danke".into(),
                },
            ],
        },
        false,
    )?;
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "kategorien.…").
/// Danach erledigt `aufgaben::beantworten` die Aufgabe.
pub fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &crate::aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    if aufgabe.art == erstattungen::ART_VORSCHLAG {
        return erstattungen::aufgabe_beantwortet(h, aufgabe, antwort); // Schritt 9 · G
    }
    if aufgabe.art != ART_REGELVORSCHLAG || antwort != Some("regel_anlegen") {
        return Ok(());
    }
    let kategorie_id: i64 = aufgabe
        .schluessel
        .rsplit(':')
        .next()
        .and_then(|t| t.parse().ok())
        .ok_or_else(|| Fehler::Ungueltig("Der Regelvorschlag ist unvollständig.".into()))?;
    let umsatz_id = aufgabe
        .bezug
        .as_ref()
        .map(|b| b.id)
        .ok_or_else(|| Fehler::Ungueltig("Der Regelvorschlag ist unvollständig.".into()))?;
    let u = umsatz(h, umsatz_id)?;
    regeln::anlegen(
        h,
        &regeln::NeueRegel {
            art: regeln::RegelArt::Gegenpartei,
            muster: u.gegenpartei.trim(),
            kategorie_id,
            vorrang: 0,
        },
        regeln::RegelHerkunft::Vorschlag,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::normal;
    use rusqlite::Connection;

    /// Eine Datei auf Stand 4 (mit Textkategorien und einer selbst angelegten „Wohnen“)
    /// wird auf Stand 5 gehoben: nichts doppelt, Texte überführt.
    #[test]
    fn migration_v5_ueberfuehrt_textkategorien_ohne_doppelte() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in [
            include_str!("schema/v1.sql"),
            include_str!("schema/v2.sql"),
            include_str!("schema/v3.sql"),
            include_str!("schema/v4.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "INSERT INTO kategorie(name, richtung) VALUES ('wohnen', 'ausgabe');
             INSERT INTO konto(name, art, anfangsdatum, anfangssaldo_cent) VALUES ('Giro', 'giro', '2026-01-01', 0);
             INSERT INTO umsatz(konto_id, datum, betrag_cent, stufe, quelle, kategorie) VALUES
               (1, '2026-11-01', -100, 'gebucht', 'x', 'Wohnen'),
               (1, '2026-11-02', -100, 'gebucht', 'x', 'Kredit'),
               (1, '2026-11-03', -100, 'gebucht', 'x', 'Umbuchung'),
               (1, '2026-11-04', -100, 'gebucht', 'x', 'Miete'),
               (1, '2026-11-05', -100, 'gebucht', 'x', 'Gibt es nicht'),
               (1, '2026-11-06', -100, 'gebucht', 'x', NULL);",
        )
        .unwrap();
        conn.execute_batch(include_str!("schema/v5.sql")).unwrap();
        let anzahl = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(
            anzahl("SELECT COUNT(*) FROM kategorie WHERE lower(name) = 'wohnen'"),
            1
        );
        assert_eq!(
            anzahl("SELECT id FROM kategorie WHERE kennung = 'wohnen'"),
            1,
            "die vorhandene Kategorie hat die Kennung bekommen"
        );
        let kennung = |id: i64| -> Option<String> {
            conn.query_row(
                "SELECT k.kennung FROM umsatz u LEFT JOIN kategorie k ON k.id = u.kategorie_id WHERE u.id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(kennung(1).as_deref(), Some("wohnen"));
        assert_eq!(kennung(2).as_deref(), Some("kredite"));
        assert_eq!(kennung(3).as_deref(), Some("umbuchung"));
        assert_eq!(kennung(4).as_deref(), Some("wohnen.miete"));
        assert_eq!(kennung(5), None);
        assert_eq!(kennung(6), None);
        assert_eq!(
            anzahl("SELECT COUNT(*) FROM umsatz WHERE kategorie_herkunft = 'uebernommen'"),
            4
        );
        // Danach laufen die übrigen Stände.
        conn.execute_batch(include_str!("schema/v6.sql")).unwrap();
        conn.execute_batch(include_str!("schema/v7.sql")).unwrap();
    }

    #[test]
    fn normal_vergleicht_ohne_satzzeichen_und_gross_klein() {
        assert_eq!(normal("  REWE-Markt, 123 "), "rewe markt 123");
        assert_eq!(normal("Bäckerei  Krume"), "bäckerei krume");
        assert_eq!(normal("--"), "");
    }
}
