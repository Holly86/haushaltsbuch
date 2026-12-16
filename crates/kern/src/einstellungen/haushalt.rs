//! Einstellungen › Haushalt: Name des Haushalts, Personen und Bundesland.
//!
//! Personen werden angelegt und umbenannt; entfernt nur, solange nichts an ihnen hängt
//! (Konten, Betriebe, Steuerfälle, geplante Zahlungen …). Konten merken sich ihren Besitzer
//! mit Namen – beim Umbenennen ziehen sie mit.

use super::seite::{self, EinstellungZeile};
use crate::datei::{Haushalt, Quelle};
use crate::fehler::{Ergebnis, Fehler};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

const LAENGSTER_NAME: usize = 60;
const LAENGSTER_HAUSHALTSNAME: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PersonZeile {
    pub id: i64,
    pub name: String,
    /// „2 Konten · 1 Betrieb“ oder „noch nichts zugeordnet“.
    pub bezuege_text: String,
    pub entfernbar: bool,
    /// Warum (nicht) entfernbar – ein ganzer Satz.
    pub entfernen_hinweis: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HaushaltAnsicht {
    pub name: String,
    pub personen: Vec<PersonZeile>,
    pub bundesland: EinstellungZeile,
    /// Schritt 10 · A: Personen im Haushalt für den Vergleich mit Durchschnittshaushalten
    /// (`vergleich.haushaltsgroesse`) – steht bei den Personen.
    pub haushaltsgroesse: EinstellungZeile,
    /// Schritt 10 · A: „Erklärungen und Hinweise zeigen“ (`hinweise.erklaerungen`).
    pub erklaerungen: EinstellungZeile,
    /// Schritt 10 · A: was mit „Verstanden“ ausgeblendet ist.
    pub hinweise: crate::hinweise::HinweiseStand,
    /// Schritt 10 · A: Module ein- und ausblenden.
    pub module: crate::module::ModulStand,
    pub nur_lesen: bool,
}

/// Ein Bezug einer Person: Klartext in Einzahl und Mehrzahl, Anzahl.
struct Bezug {
    eins: &'static str,
    viele: &'static str,
    anzahl: i64,
}

impl Bezug {
    fn text(&self) -> String {
        if self.anzahl == 1 {
            format!("1 {}", self.eins)
        } else {
            format!("{} {}", self.anzahl, self.viele)
        }
    }
}

/// Klartext für Tabellen, die auf eine Person zeigen. Unbekannte: „weitere Einträge“.
fn tabelle_klartext(tabelle: &str) -> (&'static str, &'static str) {
    match tabelle {
        "konto" => ("Konto", "Konten"),
        "umsatz_teil" => (
            "Teil einer aufgeteilten Buchung",
            "Teile aufgeteilter Buchungen",
        ),
        "planposten" => ("geplante Zahlung", "geplante Zahlungen"),
        "steuer_fall" => ("Steuerfall", "Steuerfälle"),
        "steuer_zuordnung" => ("Buchung in der Steuermappe", "Buchungen in der Steuermappe"),
        "betrieb" => ("Betrieb", "Betriebe"),
        _ => ("weiterer Eintrag", "weitere Einträge"),
    }
}

fn sql_name(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Alles, was an einer Person hängt. Gesucht wird in jeder Tabelle mit Verweis auf `person`
/// (auch in später hinzukommenden), dazu Konten (Besitzer mit Namen) und die Steuermappe.
fn bezuege(h: &Haushalt, id: i64, name: &str) -> Ergebnis<Vec<Bezug>> {
    let mut gefunden: Vec<(&'static str, &'static str, i64)> = Vec::new();
    let mut dazu = |tabelle: &str, n: i64| {
        if n == 0 {
            return;
        }
        let (eins, viele) = tabelle_klartext(tabelle);
        match gefunden.iter_mut().find(|(e, _, _)| *e == eins) {
            Some(eintrag) => eintrag.2 += n,
            None => gefunden.push((eins, viele, n)),
        }
    };

    let konten: i64 = h.conn.query_row(
        "SELECT count(*) FROM konto WHERE besitzer = ?1",
        params![name],
        |r| r.get(0),
    )?;
    dazu("konto", konten);

    let tabellen: Vec<String> = {
        let mut stmt = h.conn.prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    for t in tabellen {
        let spalten: Vec<String> = {
            let mut stmt = h
                .conn
                .prepare(&format!("PRAGMA foreign_key_list({})", sql_name(&t)))?;
            stmt.query_map([], |r| Ok((r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?
                .filter_map(Result::ok)
                .filter(|(ziel, _)| ziel == "person")
                .map(|(_, spalte)| spalte)
                .collect()
        };
        for spalte in spalten {
            let n: i64 = h.conn.query_row(
                &format!(
                    "SELECT count(*) FROM {} WHERE {} = ?1",
                    sql_name(&t),
                    sql_name(&spalte)
                ),
                params![id],
                |r| r.get(0),
            )?;
            dazu(&t, n);
        }
    }

    let steuer: i64 = h.conn.query_row(
        "SELECT count(*) FROM steuer_zuordnung WHERE ziel = 'mappe' AND ziel_id = ?1",
        params![id],
        |r| r.get(0),
    )?;
    dazu("steuer_zuordnung", steuer);

    Ok(gefunden
        .into_iter()
        .map(|(eins, viele, anzahl)| Bezug {
            eins,
            viele,
            anzahl,
        })
        .collect())
}

fn personen(h: &Haushalt) -> Ergebnis<Vec<(i64, String)>> {
    let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
    let liste = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn person_name(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.conn
        .query_row("SELECT name FROM person WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diese Person gibt es nicht mehr.".into()))
}

/// Alles für Einstellungen › Haushalt.
pub fn ansicht(h: &Haushalt) -> Ergebnis<HaushaltAnsicht> {
    let mut zeilen = Vec::new();
    for (id, name) in personen(h)? {
        let bezuege = bezuege(h, id, &name)?;
        let entfernbar = bezuege.is_empty();
        zeilen.push(PersonZeile {
            id,
            bezuege_text: if entfernbar {
                "noch nichts zugeordnet".into()
            } else {
                bezuege
                    .iter()
                    .map(Bezug::text)
                    .collect::<Vec<_>>()
                    .join(" · ")
            },
            entfernen_hinweis: if entfernbar {
                format!("An {name} hängt nichts. Die Person lässt sich entfernen.")
            } else {
                grund_satz(&name, &bezuege)
            },
            entfernbar,
            name,
        });
    }
    Ok(HaushaltAnsicht {
        name: h.name()?,
        personen: zeilen,
        bundesland: seite::zeile(h, super::definition("kalender.bundesland")?)?,
        haushaltsgroesse: seite::zeile(h, super::definition("vergleich.haushaltsgroesse")?)?,
        erklaerungen: seite::zeile(h, super::definition(crate::hinweise::EINSTELLUNG)?)?,
        hinweise: crate::hinweise::stand(h)?,
        module: crate::module::stand(h)?,
        nur_lesen: h.ist_nur_lesend(),
    })
}

fn grund_satz(name: &str, bezuege: &[Bezug]) -> String {
    format!(
        "{name} lässt sich nicht entfernen, weil noch etwas zugeordnet ist: {}. \
         Bitte das zuerst einer anderen Person zuordnen oder entfernen.",
        bezuege
            .iter()
            .map(Bezug::text)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Name prüfen: nicht leer, eine Zeile, nicht zu lang.
fn name_pruefen(name: &str, was: &str, laengste: usize) -> Ergebnis<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err(Fehler::Ungueltig(format!("Bitte {was} eingeben.")));
    }
    if n.chars().any(char::is_control) || n.chars().count() > laengste {
        return Err(Fehler::Ungueltig(format!(
            "Bitte {was} mit höchstens {laengste} Zeichen eingeben."
        )));
    }
    Ok(n)
}

fn personenname_pruefen(h: &Haushalt, name: &str, ausser: Option<i64>) -> Ergebnis<String> {
    let n = name_pruefen(name, "einen Namen", LAENGSTER_NAME)?;
    if n.to_lowercase() == "gemeinsam" {
        return Err(Fehler::Ungueltig(
            "„gemeinsam“ steht schon für Konten aller Personen. Bitte einen anderen Namen wählen."
                .into(),
        ));
    }
    if personen(h)?
        .iter()
        .any(|(id, vorhanden)| Some(*id) != ausser && vorhanden.to_lowercase() == n.to_lowercase())
    {
        return Err(Fehler::Ungueltig(format!(
            "Eine Person „{n}“ gibt es schon."
        )));
    }
    Ok(n)
}

/// Name des Haushalts ändern. Antwort: Meldungstext.
pub fn name_setzen(h: &Haushalt, name: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let n = name_pruefen(
        name,
        "einen Namen für den Haushalt",
        LAENGSTER_HAUSHALTSNAME,
    )?;
    h.meta_setzen("name", &n)?;
    h.protokollieren(
        Quelle::Hand,
        "haushalt",
        &format!("Name des Haushalts auf „{n}“ geändert"),
    )?;
    Ok(format!("Der Haushalt heißt jetzt „{n}“."))
}

/// Person anlegen. Antwort: ihre Kennung.
pub fn person_anlegen(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    h.schreibbar()?;
    let n = personenname_pruefen(h, name, None)?;
    let schritt = h.schritt()?;
    h.conn
        .execute("INSERT INTO person(name) VALUES (?1)", params![n])?;
    let id = h.conn.last_insert_rowid();
    h.protokollieren(Quelle::Hand, "person", &format!("Person „{n}“ angelegt"))?;
    schritt.commit()?;
    Ok(id)
}

/// Person anlegen (für die Seite). Antwort: Meldungstext.
pub fn person_hinzufuegen(h: &Haushalt, name: &str) -> Ergebnis<String> {
    let id = person_anlegen(h, name)?;
    Ok(format!(
        "{} gehört jetzt zum Haushalt.",
        person_name(h, id)?
    ))
}

/// Person umbenennen. Konten mit ihr als Besitzer ziehen mit. Antwort: Meldungstext.
pub fn person_umbenennen(h: &Haushalt, id: i64, name: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let alt = person_name(h, id)?;
    let n = personenname_pruefen(h, name, Some(id))?;
    if n == alt {
        return Ok(format!("{n} heißt schon so."));
    }
    let schritt = h.schritt()?;
    h.conn
        .execute("UPDATE person SET name = ?1 WHERE id = ?2", params![n, id])?;
    h.conn.execute(
        "UPDATE konto SET besitzer = ?1 WHERE besitzer = ?2",
        params![n, alt],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "person",
        &format!("Person „{alt}“ in „{n}“ umbenannt"),
    )?;
    schritt.commit()?;
    Ok(format!("„{alt}“ heißt jetzt „{n}“."))
}

/// Person entfernen – nur, wenn nichts an ihr hängt. Sonst ein Satz, warum nicht.
pub fn person_entfernen(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let name = person_name(h, id)?;
    let bezuege = bezuege(h, id, &name)?;
    if !bezuege.is_empty() {
        return Err(Fehler::Ungueltig(grund_satz(&name, &bezuege)));
    }
    let schritt = h.schritt()?;
    h.conn
        .execute("DELETE FROM person WHERE id = ?1", params![id])?;
    h.protokollieren(Quelle::Hand, "person", &format!("Person „{name}“ entfernt"))?;
    schritt.commit()?;
    Ok(format!("{name} wurde entfernt."))
}
