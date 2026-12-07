//! Schritt 7 · K: Rückfragen der KI zu Gegenparteien.
//!
//! Ist die KI beim Kategorisieren unsicher, stellt sie statt still zu schweigen eine kurze Frage mit
//! zwei bis vier Kategorien zur Wahl („Ist „Max Beispielmann“ Miete oder Taschengeld?“). Die Fragen
//! stehen gesammelt als **eine** Aufgabe „Die KI hat 3 Rückfragen“ in „Zu erledigen“ und werden
//! direkt nach dem Lauf im Dialog gezeigt. Eine Antwort ordnet alle offenen Buchungen dieser
//! Gegenpartei (gleiche Richtung) zu und legt eine Regel an – künftig geht das ohne KI.

use super::Auswahl;
use crate::aufgaben::{self, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::kategorien::haendler::falten;
use crate::kategorien::regeln::{self, NeueRegel, RegelArt, RegelHerkunft};
use crate::kategorien::{self, Herkunft, Kategorie, Umsatz};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

/// Schlüssel der Sammelaufgabe in „Zu erledigen“.
pub const AUFGABE: &str = "ki:rueckfragen";
/// Art der Sammelaufgabe (Etikett „KI fragt“, Sprung zum Dialog).
pub const ART: &str = "ki.rueckfragen";

/// Wörter, die in Kartenzahlungen und Lastschriften stehen, aber nichts über die Gegenpartei sagen.
const RAUSCHEN: &[&str] = &[
    "visa",
    "debitkartenumsatz",
    "debitk",
    "debitkarte",
    "kartenzahlung",
    "kartenumsatz",
    "girocard",
    "mastercard",
    "maestro",
    "lastschrift",
    "basislastschrift",
    "folgelastschrift",
    "erstlastschrift",
    "sepa",
    "vom",
    "am",
    "um",
    "uhr",
    "ec",
    "karte",
    "kartennr",
    "einzug",
    "zahlung",
    "sagt",
    "danke",
];

fn ohne_ziffern_und_rauschen(woerter: Vec<String>) -> Vec<String> {
    woerter
        .into_iter()
        .filter(|w| {
            !w.chars().all(|c| c.is_ascii_digit())
                && w.chars().count() > 1
                && !RAUSCHEN.contains(&w.as_str())
        })
        .collect()
}

/// Wörter, die eine Gegenpartei ausmachen: aus der Gegenpartei ohne Filialnummern, sonst (leere
/// Gegenpartei, z. B. Kartenzahlung im Export) die ersten Wörter des Verwendungszwecks.
pub(crate) fn kennwoerter(u: &Umsatz) -> Vec<String> {
    let aus_gp = ohne_ziffern_und_rauschen(falten(&u.gegenpartei));
    if !aus_gp.is_empty() {
        return aus_gp;
    }
    ohne_ziffern_und_rauschen(falten(&u.zweck))
        .into_iter()
        .take(3)
        .collect()
}

/// Schlüssel einer Gruppe: Richtung und Kennwörter, z. B. „ausgabe:aral station“. Leer, wenn die
/// Buchung keine Wörter hat (dann bildet sie eine Gruppe für sich).
pub(crate) fn schluessel(u: &Umsatz) -> String {
    let woerter = kennwoerter(u);
    if woerter.is_empty() {
        return String::new();
    }
    format!(
        "{}:{}",
        if u.betrag.ist_negativ() {
            "ausgabe"
        } else {
            "einnahme"
        },
        woerter.join(" ")
    )
}

/// So heißt die Gegenpartei für Menschen: Gegenpartei ohne Filialnummer, sonst der Anfang des
/// Verwendungszwecks.
pub(crate) fn anzeige(u: &Umsatz) -> String {
    let gp = u
        .gegenpartei
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !gp.is_empty() {
        return gp.chars().take(60).collect();
    }
    let zw = u.zweck.split_whitespace().collect::<Vec<_>>().join(" ");
    if zw.is_empty() {
        "(ohne Text)".into()
    } else {
        zw.chars().take(60).collect()
    }
}

/// Muster für die Regel nach einer Antwort: Gegenpartei ohne Nummern (dann gilt sie für jede
/// Filiale), sonst Stichwörter aus dem Verwendungszweck.
fn regel_fuer(u: &Umsatz) -> Option<(RegelArt, String)> {
    let gp: Vec<&str> = u
        .gegenpartei
        .split_whitespace()
        .filter(|w| !w.chars().any(|c| c.is_ascii_digit()))
        .collect();
    if !gp.is_empty() && !kategorien::normal(&gp.join(" ")).is_empty() {
        return Some((RegelArt::Gegenpartei, gp.join(" ")));
    }
    let woerter = kennwoerter(u);
    (!woerter.is_empty()).then(|| (RegelArt::Stichwort, woerter.join(" ")))
}

/// Eine neue Rückfrage (ersetzt eine offene zum selben Schlüssel).
pub(crate) struct NeueRueckfrage<'a> {
    pub schluessel: &'a str,
    pub gegenpartei: &'a str,
    pub beispiel: &'a str,
    pub frage: &'a str,
    pub antworten: &'a [i64],
    pub auftrag_id: Option<i64>,
}

pub(crate) fn speichern(h: &Haushalt, heute: Tag, r: &NeueRueckfrage) -> Ergebnis<i64> {
    h.conn.execute(
        "DELETE FROM ki_rueckfrage WHERE schluessel = ?1 AND status = 'offen'",
        params![r.schluessel],
    )?;
    h.conn.execute(
        "INSERT INTO ki_rueckfrage(schluessel, gegenpartei, beispiel, frage, antworten, status, auftrag_id, tag)
         VALUES (?1, ?2, ?3, ?4, ?5, 'offen', ?6, ?7)",
        params![
            r.schluessel,
            r.gegenpartei,
            r.beispiel,
            r.frage,
            serde_json::to_string(r.antworten)?,
            r.auftrag_id,
            datum::iso(heute),
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Gibt es zu diesem Schlüssel schon eine offene Rückfrage? (Dann fragt ein neuer Lauf nicht erneut.)
pub(crate) fn offen_fuer(h: &Haushalt, schluessel: &str) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM ki_rueckfrage WHERE schluessel = ?1 AND status = 'offen')",
        params![schluessel],
        |r| r.get(0),
    )?)
}

struct Gespeichert {
    id: i64,
    schluessel: String,
    gegenpartei: String,
    beispiel: String,
    frage: String,
    antworten: Vec<i64>,
}

fn offene(h: &Haushalt) -> Ergebnis<Vec<Gespeichert>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, schluessel, gegenpartei, beispiel, frage, antworten FROM ki_rueckfrage
         WHERE status = 'offen' ORDER BY id",
    )?;
    let liste = stmt
        .query_map([], |r| {
            let antworten: String = r.get(5)?;
            Ok(Gespeichert {
                id: r.get(0)?,
                schluessel: r.get(1)?,
                gegenpartei: r.get(2)?,
                beispiel: r.get(3)?,
                frage: r.get(4)?,
                antworten: serde_json::from_str(&antworten).unwrap_or_default(),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn gespeichert(h: &Haushalt, id: i64) -> Ergebnis<Gespeichert> {
    offene(h)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diese Rückfrage ist schon beantwortet.".into()))
}

/// Die offenen Buchungen einer Rückfrage: gleicher Schlüssel, ohne Kategorie oder nur mit einem
/// unbestätigten Vorschlag; nichts von Hand, nichts per Regel, keine Umbuchung, nicht aufgeteilt.
fn buchungen(h: &Haushalt, schluessel_: &str) -> Ergebnis<Vec<Umsatz>> {
    Ok(kategorien::umsaetze(
        h,
        "(u.kategorie_id IS NULL OR u.kategorie_herkunft = 'vorschlag') AND u.gegenbuchung_id IS NULL
         AND COALESCE(u.kategorie_herkunft, '') NOT IN ('hand', 'regel', 'automatik')
         AND NOT EXISTS(SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)
         AND NOT EXISTS(SELECT 1 FROM erstattung_wirkung w WHERE w.umsatz_id = u.id)",
        &[],
    )?
    .into_iter()
    .filter(|u| schluessel(u) == schluessel_)
    .collect())
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

fn passend(k: &Kategorie, ausgabe: bool) -> bool {
    k.aktiv
        && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG)
        && match k.richtung.as_str() {
            "einnahme" => !ausgabe,
            "ausgabe" => ausgabe,
            _ => true,
        }
}

#[derive(Clone, Debug, Serialize)]
pub struct RueckfrageZeile {
    pub id: i64,
    /// „ARAL STATION 4711“
    pub gegenpartei: String,
    /// Ein Buchungstext als Beispiel.
    pub beispiel: String,
    /// „4 Buchungen · Ausgabe · zuletzt am 28.11.2026“
    pub umfang: String,
    pub frage: String,
    /// Die Antworten der KI (Kennung = Kategorie-Id, Titel = Pfad).
    pub antworten: Vec<Auswahl>,
    /// Alle passenden Kategorien für „Andere Kategorie …“.
    pub andere: Vec<Auswahl>,
    /// „Künftig immer so für „ARAL STATION“ (Regel)“
    pub regel_text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RueckfragenAnsicht {
    /// „Die KI hat 3 Rückfragen“
    pub titel: String,
    pub text: String,
    pub fragen: Vec<RueckfrageZeile>,
}

/// Alle offenen Rückfragen für den Dialog. Rückfragen, deren Buchungen inzwischen anders
/// zugeordnet sind, erledigen sich hier von selbst.
pub fn ansicht(h: &Haushalt) -> Ergebnis<RueckfragenAnsicht> {
    let alle = kategorien::alle(h)?;
    let mut fragen = Vec::new();
    for r in offene(h)? {
        let liste = buchungen(h, &r.schluessel)?;
        let Some(erste) = liste.last() else {
            if !h.ist_nur_lesend() {
                h.conn.execute(
                    "UPDATE ki_rueckfrage SET status = 'verworfen' WHERE id = ?1",
                    params![r.id],
                )?;
            }
            continue;
        };
        let ausgabe = erste.betrag.ist_negativ();
        let auswahl = |k: &Kategorie| Auswahl {
            kennung: k.id.to_string(),
            titel: k.pfad.clone(),
            text: String::new(),
            gewaehlt: false,
        };
        let antworten = r
            .antworten
            .iter()
            .filter_map(|id| alle.iter().find(|k| k.id == *id))
            .filter(|k| passend(k, ausgabe))
            .map(auswahl)
            .collect();
        fragen.push(RueckfrageZeile {
            id: r.id,
            gegenpartei: r.gegenpartei.clone(),
            beispiel: r.beispiel.clone(),
            umfang: format!(
                "{} · {} · zuletzt am {}",
                mehrzahl(liste.len(), "Buchung", "Buchungen"),
                if ausgabe { "Ausgabe" } else { "Einnahme" },
                datum::anzeigen(liste.iter().map(|u| u.datum).max().unwrap_or(erste.datum))
            ),
            frage: r.frage.clone(),
            antworten,
            andere: alle
                .iter()
                .filter(|k| passend(k, ausgabe))
                .map(auswahl)
                .collect(),
            regel_text: match regel_fuer(erste) {
                Some((_, muster)) => format!("Künftig immer so für „{muster}“ (Regel)"),
                None => "Künftig immer so (Regel)".into(),
            },
        });
    }
    if !h.ist_nur_lesend() {
        aufgabe_melden(h)?;
    }
    let n = fragen.len();
    Ok(RueckfragenAnsicht {
        titel: titel(n),
        text: if n == 0 {
            "Die KI hat gerade keine Rückfragen.".into()
        } else {
            "Hier war sich die KI nicht sicher. Eine Antwort ordnet alle offenen Buchungen dieser Gegenpartei zu und legt eine Regel an – künftig geht das ohne KI.".into()
        },
        fragen,
    })
}

fn titel(n: usize) -> String {
    match n {
        0 => "Keine Rückfragen der KI".into(),
        1 => "Die KI hat 1 Rückfrage".into(),
        n => format!("Die KI hat {n} Rückfragen"),
    }
}

/// Anzahl offener Rückfragen.
pub fn anzahl(h: &Haushalt) -> Ergebnis<usize> {
    let n: i64 = h.conn.query_row(
        "SELECT COUNT(*) FROM ki_rueckfrage WHERE status = 'offen'",
        [],
        |r| r.get(0),
    )?;
    Ok(n as usize)
}

/// Sammelaufgabe „Die KI hat n Rückfragen“; erledigt sich, wenn keine mehr offen ist.
pub(crate) fn aufgabe_melden(h: &Haushalt) -> Ergebnis<()> {
    let n = anzahl(h)?;
    if n == 0 {
        aufgaben::erledigen_per_schluessel(h, AUFGABE, Quelle::Automatik)?;
        return Ok(());
    }
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: AUFGABE,
            art: ART,
            titel: &titel(n),
            text: "Beim Kategorisieren war sich die KI bei einigen Gegenparteien nicht sicher. Eine Antwort ordnet alle Buchungen der Gegenpartei zu und legt eine Regel an.",
            wichtig: false,
            faellig: None,
            bezug: None,
            antworten: Vec::new(),
        },
        true,
    )?;
    Ok(())
}

/// Beantwortet eine Rückfrage: alle offenen Buchungen der Gegenpartei bekommen diese Kategorie;
/// mit `regel` entsteht eine Regel (künftig ohne KI). Rückgabe: fertiger Satz für die Meldung.
pub fn beantworten(h: &Haushalt, id: i64, kategorie_id: i64, regel: bool) -> Ergebnis<String> {
    h.schreibbar()?;
    let r = gespeichert(h, id)?;
    let k = kategorien::finden(h, kategorie_id)?;
    let liste = buchungen(h, &r.schluessel)?;
    let Some(erste) = liste.first() else {
        h.conn.execute(
            "UPDATE ki_rueckfrage SET status = 'verworfen' WHERE id = ?1",
            params![id],
        )?;
        aufgabe_melden(h)?;
        return Ok("Diese Buchungen sind inzwischen schon zugeordnet.".into());
    };
    if !passend(&k, erste.betrag.ist_negativ()) {
        return Err(Fehler::Ungueltig(format!(
            "„{}“ passt nicht zur Richtung dieser Buchungen.",
            k.pfad
        )));
    }
    kategorien::sicher(h, || {
        let mut regel_satz = String::new();
        if regel && let Some((art, muster)) = regel_fuer(erste) {
            let schon = regeln::alle(h)?.into_iter().any(|x| {
                x.art == art && kategorien::normal(&x.muster) == kategorien::normal(&muster)
            });
            if !schon {
                regeln::anlegen(
                    h,
                    &NeueRegel {
                        art,
                        muster: &muster,
                        kategorie_id,
                        vorrang: 0,
                    },
                    RegelHerkunft::Korrektur,
                )?;
                regel_satz = format!(" Regel angelegt: {} „{muster}“.", art.anzeige());
            }
        }
        // Was die Regel nicht erfasst hat (oder ohne Regel): von Hand zugeordnet.
        for u in &liste {
            let jetzt = kategorien::umsatz(h, u.id)?;
            if jetzt.herkunft == Some(Herkunft::Regel) && jetzt.kategorie_id == Some(kategorie_id) {
                continue;
            }
            kategorien::kategorie_schreiben(
                h,
                u.id,
                Some(kategorie_id),
                Some(Herkunft::Hand),
                None,
            )?;
        }
        h.conn.execute(
            "UPDATE ki_rueckfrage SET status = 'beantwortet', kategorie_id = ?2 WHERE id = ?1",
            params![id, kategorie_id],
        )?;
        h.protokollieren(
            Quelle::Hand,
            "kategorie",
            &format!(
                "Rückfrage der KI beantwortet: {} → {}",
                r.gegenpartei, k.pfad
            ),
        )?;
        kategorien::ohne_kategorie_melden(h)?;
        aufgabe_melden(h)?;
        Ok(format!(
            "„{}“: {} → {}.{regel_satz}",
            r.gegenpartei,
            mehrzahl(liste.len(), "Buchung", "Buchungen"),
            k.pfad
        ))
    })
}

/// „Nicht zuordnen“: Die Rückfrage verschwindet, die Buchungen bleiben ohne Kategorie. Ein neuer
/// Lauf fragt bei dieser Gegenpartei wieder.
pub fn verwerfen(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let r = gespeichert(h, id)?;
    h.conn.execute(
        "UPDATE ki_rueckfrage SET status = 'verworfen' WHERE id = ?1",
        params![id],
    )?;
    aufgabe_melden(h)?;
    Ok(format!(
        "„{}“ bleibt ohne Kategorie. Sie können die Buchungen jederzeit unter Geld › Buchungen zuordnen.",
        r.gegenpartei
    ))
}

/// Für Tests und das Werkzeug: die Id der offenen Rückfrage zu einer Buchung.
pub fn zu_buchung(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Option<i64>> {
    let u = kategorien::umsatz(h, umsatz_id)?;
    Ok(h.conn
        .query_row(
            "SELECT id FROM ki_rueckfrage WHERE schluessel = ?1 AND status = 'offen'",
            params![schluessel(&u)],
            |r| r.get(0),
        )
        .optional()?)
}
