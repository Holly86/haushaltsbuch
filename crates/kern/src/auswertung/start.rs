//! Start modular: welche Kacheln sichtbar sind, wo und in welcher Reihenfolge – und gespeicherte
//! Auswertungen als eigene Kacheln. Die Anordnung liegt im Haushalt (`start_kachel`), damit sie
//! auf jedem PC gleich ist.

use super::abfrage::{self, Abfrage};
use crate::datei::Quelle;
use crate::datum::Tag;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use time::OffsetDateTime;

/// Höchstens so viele gespeicherte Auswertungen.
pub const HOECHSTENS_GESPEICHERT: usize = 30;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Gespeichert {
    pub id: i64,
    pub titel: String,
    pub abfrage: Abfrage,
    /// Steht als Kachel auf dem Start.
    pub auf_start: bool,
}

/// Eine Kachel der Startseite.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct StartKachel {
    /// „auf_allen_konten“, „frei_bis_eingang“, „monat_uebrig“, „fristen“, „zu_erledigen“,
    /// „konten“ oder „auswertung:<id>“.
    pub kennung: String,
    pub titel: String,
    /// „oben“ (Kennzahlen), „haupt“ (breite Spalte) oder „seite“ (schmale Spalte).
    pub bereich: String,
    pub sichtbar: bool,
    /// Name der Kennzahl in `StartAnsicht.kennzahlen` (nur oben, außer „fristen“).
    pub schluessel: Option<String>,
    /// Bei gespeicherten Auswertungen: die Abfrage.
    pub abfrage: Option<Abfrage>,
    /// Zweiter, kleinerer Wert derselben Kachel (Name in `StartAnsicht.kennzahlen`), z. B. der
    /// „Überschuss bisher“ unter „Übrig laut Plan“.
    pub zweit_schluessel: Option<String>,
    /// Beschriftung des zweiten Werts („Überschuss bisher“).
    pub zweit_titel: Option<String>,
}

/// Eine Zeile beim Speichern der Anordnung (Reihenfolge = Reihenfolge der Liste).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct KachelEingabe {
    pub kennung: String,
    pub sichtbar: bool,
    pub bereich: String,
}

/// Kachel oben, wie `ansicht::start` sie anbietet: (Kennung, Titel, Kennzahl-Name).
pub type Oben = (String, String, Option<String>);

struct Gemerkt {
    sichtbar: bool,
    bereich: String,
    reihenfolge: i64,
}

fn gemerkt(h: &Haushalt) -> Ergebnis<HashMap<String, Gemerkt>> {
    let mut stmt = h
        .conn
        .prepare("SELECT kennung, sichtbar, bereich, reihenfolge FROM start_kachel")?;
    let karte = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Gemerkt {
                    sichtbar: r.get(1)?,
                    bereich: r.get(2)?,
                    reihenfolge: r.get(3)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok(karte)
}

fn lesen(h: &Haushalt) -> Ergebnis<Vec<(i64, String, Abfrage)>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, titel, abfrage FROM auswertung ORDER BY id")?;
    let roh: Vec<(i64, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    // Eine Abfrage, die sich (nach einem Programmwechsel) nicht mehr lesen lässt, bleibt still weg.
    Ok(roh
        .into_iter()
        .filter_map(|(id, t, a)| serde_json::from_str(&a).ok().map(|a| (id, t, a)))
        .collect())
}

pub fn gespeicherte(h: &Haushalt) -> Ergebnis<Vec<Gespeichert>> {
    let g = gemerkt(h)?;
    Ok(lesen(h)?
        .into_iter()
        .map(|(id, titel, abfrage)| Gespeichert {
            id,
            titel,
            abfrage,
            auf_start: g
                .get(&format!("auswertung:{id}"))
                .is_none_or(|m| m.sichtbar),
        })
        .collect())
}

/// Anordnung der Startseite: feste Kacheln oben (`oben`, nur die der Kern gerade liefert), dazu
/// „Zu erledigen“, „Konten“ und die gespeicherten Auswertungen – sichtbare wie ausgeblendete.
pub fn anordnung(h: &Haushalt, oben: &[Oben]) -> Ergebnis<Vec<StartKachel>> {
    anordnung_mit(h, oben, &[])
}

/// Schritt 10 · R: weitere feste Kacheln der Spalten, die es nur gibt, wenn der Kern sie gerade
/// liefert (Kennung, Titel, Bereich) – in dieser Reihenfolge hinter „Konten“.
pub const WEITERE_KACHELN: [&str; 3] = [
    crate::berichte::KACHEL_MONATSBERICHT,
    crate::berichte::KACHEL_BUDGETS,
    crate::analyse::KACHEL, // Schritt 10 · I
];

/// Wie [`anordnung`], dazu die Kacheln aus `weitere` (Kennung, Titel, Bereich).
pub fn anordnung_mit(
    h: &Haushalt,
    oben: &[Oben],
    weitere: &[(&str, &str, &str)],
) -> Ergebnis<Vec<StartKachel>> {
    let g = gemerkt(h)?;
    let mut alle: Vec<(i64, StartKachel)> = Vec::new();
    let mut nr = 0i64;
    let mut dazu = |kennung: String,
                    titel: String,
                    bereich: &str,
                    schluessel,
                    abfrage,
                    alle: &mut Vec<(i64, StartKachel)>| {
        nr += 10;
        let m = g.get(&kennung);
        let bereich = match (bereich, m) {
            ("oben", _) => "oben".to_string(),
            (_, Some(m)) if m.bereich != "oben" => m.bereich.clone(),
            (b, _) => b.to_string(),
        };
        alle.push((
            m.map_or(nr, |m| m.reihenfolge),
            StartKachel {
                sichtbar: m.is_none_or(|m| m.sichtbar),
                kennung,
                titel,
                bereich,
                schluessel,
                abfrage,
                zweit_schluessel: None,
                zweit_titel: None,
            },
        ));
    };
    for (kennung, titel, schluessel) in oben {
        dazu(
            kennung.clone(),
            titel.clone(),
            "oben",
            schluessel.clone(),
            None,
            &mut alle,
        );
    }
    dazu(
        "zu_erledigen".into(),
        "Was braucht Aufmerksamkeit?".into(),
        "haupt",
        None,
        None,
        &mut alle,
    );
    dazu(
        "konten".into(),
        "Konten".into(),
        "seite",
        None,
        None,
        &mut alle,
    );
    for (kennung, titel, bereich) in weitere {
        dazu(
            kennung.to_string(),
            titel.to_string(),
            bereich,
            None,
            None,
            &mut alle,
        );
    }
    for (id, titel, abfrage) in lesen(h)? {
        let kennung = format!("auswertung:{id}");
        // Neue Auswertungen stehen hinten (ihre Reihenfolge kommt beim Speichern dazu).
        dazu(kennung, titel, "haupt", None, Some(abfrage), &mut alle);
    }
    alle.sort_by_key(|(r, _)| *r);
    Ok(alle.into_iter().map(|(_, k)| k).collect())
}

/// Speichert die Anordnung. Unbekannte Kennungen werden abgelehnt; feste Kacheln oben bleiben oben.
pub fn anordnung_speichern(h: &Haushalt, kacheln: &[KachelEingabe]) -> Ergebnis<String> {
    h.schreibbar()?;
    let auswertungen: Vec<i64> = lesen(h)?.into_iter().map(|a| a.0).collect();
    let fest_oben = [
        "auf_allen_konten",
        "frei_bis_eingang",
        "monat_uebrig",
        "fristen",
    ];
    for k in kacheln {
        let bekannt = fest_oben.contains(&k.kennung.as_str())
            || k.kennung == "zu_erledigen"
            || k.kennung == "konten"
            || WEITERE_KACHELN.contains(&k.kennung.as_str())
            || k.kennung
                .strip_prefix("auswertung:")
                .and_then(|i| i.parse::<i64>().ok())
                .is_some_and(|i| auswertungen.contains(&i));
        if !bekannt {
            return Err(Fehler::Ungueltig("Diese Kachel gibt es nicht.".into()));
        }
        let oben = fest_oben.contains(&k.kennung.as_str());
        if oben != (k.bereich == "oben")
            || !matches!(k.bereich.as_str(), "oben" | "haupt" | "seite")
        {
            return Err(Fehler::Ungueltig(
                "Kennzahlen bleiben oben; andere Kacheln stehen in der breiten oder schmalen Spalte.".into(),
            ));
        }
    }
    let tx = h.conn.unchecked_transaction()?;
    for (i, k) in kacheln.iter().enumerate() {
        tx.execute(
            "INSERT INTO start_kachel(kennung, sichtbar, bereich, reihenfolge) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(kennung) DO UPDATE SET sichtbar = excluded.sichtbar,
                 bereich = excluded.bereich, reihenfolge = excluded.reihenfolge",
            params![k.kennung, k.sichtbar, k.bereich, (i as i64 + 1) * 10],
        )?;
    }
    tx.commit()?;
    h.protokollieren(Quelle::Hand, "start", "Anordnung der Startseite geändert")?;
    Ok("Der Start ist neu angeordnet.".into())
}

/// Standard wiederherstellen: alle Kacheln sichtbar an ihrem gewohnten Platz.
pub fn anordnung_zuruecksetzen(h: &Haushalt) -> Ergebnis<String> {
    h.schreibbar()?;
    h.conn.execute("DELETE FROM start_kachel", [])?;
    h.protokollieren(
        Quelle::Hand,
        "start",
        "Anordnung der Startseite zurückgesetzt",
    )?;
    Ok("Der Start zeigt wieder alle Kacheln an ihrem gewohnten Platz.".into())
}

/// Speichert eine Auswertung und legt sie als Kachel auf den Start (hinten in der breiten Spalte).
pub fn speichern(h: &Haushalt, heute: Tag, titel: &str, abfrage: &Abfrage) -> Ergebnis<i64> {
    h.schreibbar()?;
    let titel: String = titel.trim().chars().take(80).collect();
    if titel.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte einen Titel für die Kachel eingeben.".into(),
        ));
    }
    let anzahl: i64 = h
        .conn
        .query_row("SELECT COUNT(*) FROM auswertung", [], |r| r.get(0))?;
    if anzahl as usize >= HOECHSTENS_GESPEICHERT {
        return Err(Fehler::Ungueltig(format!(
            "Es sind schon {HOECHSTENS_GESPEICHERT} Auswertungen gespeichert. Bitte erst eine löschen."
        )));
    }
    let geprueft = abfrage::pruefen(h, heute, abfrage)?;
    let json = serde_json::to_string(&geprueft.abfrage)
        .map_err(|_| Fehler::Ungueltig("Die Abfrage ließ sich nicht speichern.".into()))?;
    h.conn.execute(
        "INSERT INTO auswertung(titel, abfrage, angelegt) VALUES (?1, ?2, ?3)",
        params![titel, json, zeit_schreiben(OffsetDateTime::now_utc())],
    )?;
    let id = h.conn.last_insert_rowid();
    let hinten: i64 = h.conn.query_row(
        "SELECT COALESCE(MAX(reihenfolge), 1000) FROM start_kachel",
        [],
        |r| r.get(0),
    )?;
    h.conn.execute(
        "INSERT INTO start_kachel(kennung, sichtbar, bereich, reihenfolge) VALUES (?1, 1, 'haupt', ?2)",
        params![format!("auswertung:{id}"), hinten.max(1000) + 10],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "auswertung",
        &format!("Auswertung „{titel}“ gespeichert"),
    )?;
    Ok(id)
}

pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let titel: Option<String> = h
        .conn
        .query_row(
            "SELECT titel FROM auswertung WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(titel) = titel else {
        return Err(Fehler::Ungueltig("Diese Auswertung gibt es nicht.".into()));
    };
    h.conn
        .execute("DELETE FROM auswertung WHERE id = ?1", params![id])?;
    h.conn.execute(
        "DELETE FROM start_kachel WHERE kennung = ?1",
        params![format!("auswertung:{id}")],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "auswertung",
        &format!("Auswertung „{titel}“ gelöscht"),
    )?;
    Ok(format!(
        "„{titel}“ ist gelöscht und nicht mehr auf dem Start."
    ))
}
