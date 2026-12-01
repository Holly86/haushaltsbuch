//! S1 · Private Steuermappe je Person und Jahr: steuerlich relevante Fälle sammeln, Prüfliste,
//! Erfassungsliste für WISO. **Keine berechnete Steuererstattung.** Siehe docs/PLAN-SCHRITT-3.md.
//!
//! Ein **Fall** (Tabelle `steuer_fall`) hat eine Art mit Formularposition ([`arten`]), einen
//! zählenden Betrag, Datum, Aussteller, Beschreibung, Belege und optional eine Zahlung.
//!
//! - **Zahlung ↔ Mappe** immer über [`crate::steuern::zuordnen`] (Ziel `Mappe`, `ziel_id` = Person):
//!   Derselbe Anteil einer Buchung zählt steuerlich nur einmal (Abnahmefall 7). Die Zuordnung
//!   trägt denselben zählenden Betrag wie der Fall – bei fehlenden Arbeitskosten 0,00 €, damit die
//!   Buchung reserviert ist, aber nichts geschätzt wird (Abnahmefall 14). Die Buchung selbst bleibt,
//!   wie sie ist (480 € Ausgabe).
//! - **Ohne Bankbewegung** (Bescheinigung, bar, vor Beginn der Aufzeichnungen): nur der Fall.
//! - **Aus dem Eingang** (Dokumentart `steuer`): [`dokument_abgelegt`] liest Art, Betrag, Datum,
//!   Aussteller ([`lesen`]); ist die Person nicht eindeutig, Rückfrage `steuermappe.person`.
//! - **Nach dem Buchen** ([`nach_dem_buchen`]): passt eine neue Zahlung genau (Betrag, Aussteller,
//!   Zeitfenster) zu einem wartenden Fall, wird sie zugeordnet; passt sie nur halb, Rückfrage
//!   `steuermappe.zahlung` – nie still.
//! - Summen je Formularposition rechnet nur [`summen`]; Prüfliste und Vorschläge „Vielleicht
//!   steuerlich?“ stehen in [`pruefen`]; fertige Ansichten in [`ansicht`].

pub mod ansicht;
pub mod arten;
pub mod lesen;
pub mod pruefen;
pub mod summen;

pub use summen::{Einzelposten, ErfassungsPosition, Erfassungsliste, erfassungsliste};

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::sperre::zeit_schreiben;
use crate::steuern::{self, NeueZuordnung, Ziel};
use crate::suche::normalisieren;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

pub const ART_PERSON: &str = "steuermappe.person";
pub const ART_ZAHLUNG: &str = "steuermappe.zahlung";
pub const ART_JAHR: &str = "steuermappe.jahr";

/// Bezug von Aufgaben auf einen Fall (Sprung „Fall ansehen“).
pub const BEZUG_FALL: &str = "steuerfall";
/// Bezug von Aufgaben auf eine ganze Mappe (Id = Person).
pub const BEZUG_MAPPE: &str = "steuermappe";

// ───────────────────────── Einstellungen ─────────────────────────

pub(crate) fn zahl_einstellung(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    let standard = einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(0);
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|w| *w >= 0)
        .unwrap_or(standard))
}

/// Spenden bis zu diesem Betrag gelten mit dem Kontoauszug als belegt.
pub fn spende_ohne_bescheinigung_bis(h: &Haushalt) -> Ergebnis<Cent> {
    Ok(Cent::new(zahl_einstellung(
        h,
        "steuermappe.spende_kontoauszug_bis_cent",
    )?))
}

/// Tage vor und nach dem Datum eines Falls, in denen eine Zahlung als passend gilt.
pub fn zahlung_tage(h: &Haushalt) -> Ergebnis<i64> {
    zahl_einstellung(h, "steuermappe.zahlung_tage")
}

// ───────────────────────── Personen ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Person {
    pub id: i64,
    pub name: String,
}

pub fn personen(h: &Haushalt) -> Ergebnis<Vec<Person>> {
    let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Person {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

pub fn person_name(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.conn
        .query_row("SELECT name FROM person WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diese Person gibt es nicht.".into()))
}

/// Personen, deren Name als ganzes Wort im Text steht.
fn personen_im_text(h: &Haushalt, text: &str) -> Ergebnis<Vec<Person>> {
    let klein = normalisieren(text);
    let woerter: Vec<&str> = klein
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    Ok(personen(h)?
        .into_iter()
        .filter(|p| {
            let name = normalisieren(&p.name);
            !name.is_empty()
                && woerter
                    .iter()
                    .any(|w| *w == name || *w == format!("{name}s"))
        })
        .collect())
}

/// Konto gehört einer Person? (`konto.besitzer` = Name der Person.)
pub(crate) fn person_des_kontos(h: &Haushalt, besitzer: &str) -> Ergebnis<Option<i64>> {
    Ok(personen(h)?
        .into_iter()
        .find(|p| normalisieren(&p.name) == normalisieren(besitzer))
        .map(|p| p.id))
}

// ───────────────────────── Fälle ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fall {
    pub id: i64,
    pub person_id: i64,
    pub jahr: i32,
    pub art: String,
    pub datum: Option<Tag>,
    pub aussteller: String,
    pub beschreibung: String,
    /// Steuerlich zählender Betrag, positiv. `None` = fehlt.
    pub betrag: Option<Cent>,
    /// Ganzer Rechnungsbetrag, wenn nur ein Teil zählt.
    pub rechnung: Option<Cent>,
    /// `offen`, `bank`, `bar` oder `ohne`.
    pub zahlung: String,
    pub zuordnung_id: Option<i64>,
    pub beleg_papier: bool,
    pub dokument_id: Option<i64>,
    pub quelle: String,
}

impl Fall {
    pub fn art(&self) -> &'static arten::Art {
        arten::art(&self.art)
    }

    /// Kurzer Name für Listen: Aussteller, sonst Beschreibung, sonst Art.
    pub fn titel(&self) -> String {
        if !self.aussteller.trim().is_empty() {
            self.aussteller.clone()
        } else if !self.beschreibung.trim().is_empty() {
            self.beschreibung.clone()
        } else {
            self.art().name.to_string()
        }
    }
}

const FALL_SPALTEN: &str = "id, person_id, jahr, art, datum, aussteller, beschreibung, betrag_cent, \
     rechnung_cent, zahlung, zuordnung_id, beleg_papier, dokument_id, quelle";

fn fall_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Fall> {
    Ok(Fall {
        id: r.get(0)?,
        person_id: r.get(1)?,
        jahr: r.get(2)?,
        art: r.get(3)?,
        datum: r
            .get::<_, Option<String>>(4)?
            .and_then(|t| datum::lesen(&t)),
        aussteller: r.get(5)?,
        beschreibung: r.get(6)?,
        betrag: r.get::<_, Option<i64>>(7)?.map(Cent::new),
        rechnung: r.get::<_, Option<i64>>(8)?.map(Cent::new),
        zahlung: r.get(9)?,
        zuordnung_id: r.get(10)?,
        beleg_papier: r.get(11)?,
        dokument_id: r.get(12)?,
        quelle: r.get(13)?,
    })
}

pub fn fall_laden(h: &Haushalt, id: i64) -> Ergebnis<Fall> {
    h.conn
        .query_row(
            &format!("SELECT {FALL_SPALTEN} FROM steuer_fall WHERE id = ?1"),
            params![id],
            fall_aus_zeile,
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diesen Fall gibt es nicht mehr.".into()))
}

/// Alle Fälle einer Mappe, nach Datum (ohne Datum zuletzt).
pub fn faelle(h: &Haushalt, person_id: i64, jahr: i32) -> Ergebnis<Vec<Fall>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {FALL_SPALTEN} FROM steuer_fall WHERE person_id = ?1 AND jahr = ?2
         ORDER BY datum IS NULL, datum, id"
    ))?;
    let liste = stmt
        .query_map(params![person_id, jahr], fall_aus_zeile)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

/// Jahre, in denen eine Person Fälle hat.
pub fn jahre_mit_faellen(h: &Haushalt, person_id: i64) -> Ergebnis<Vec<i32>> {
    let mut stmt = h
        .conn
        .prepare("SELECT DISTINCT jahr FROM steuer_fall WHERE person_id = ?1 ORDER BY jahr DESC")?;
    let liste = stmt
        .query_map(params![person_id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

/// Die zugeordnete Zahlung eines Falls (aus `steuer_zuordnung`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Zahlung {
    pub zuordnung_id: i64,
    pub umsatz_id: i64,
    pub teil_id: Option<i64>,
    pub datum: Tag,
    /// Betrag der Buchung bzw. des Teils (mit Vorzeichen).
    pub betrag: Cent,
    /// Steuerlich zählender Betrag laut Zuordnung.
    pub zaehlt: Cent,
    pub gegenpartei: String,
    pub konto: String,
}

pub fn zahlung_von(h: &Haushalt, fall: &Fall) -> Ergebnis<Option<Zahlung>> {
    let Some(zid) = fall.zuordnung_id else {
        return Ok(None);
    };
    let zeile = h
        .conn
        .query_row(
            "SELECT z.id, z.umsatz_id, z.teil_id, u.datum, COALESCE(t.betrag_cent, u.betrag_cent),
                    z.betrag_cent, u.gegenpartei, k.name
             FROM steuer_zuordnung z
             JOIN umsatz u ON u.id = z.umsatz_id
             JOIN konto k ON k.id = u.konto_id
             LEFT JOIN umsatz_teil t ON t.id = z.teil_id
             WHERE z.id = ?1",
            params![zid],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()?;
    Ok(
        zeile.and_then(|(id, u, t, tag, betrag, zaehlt, gegen, konto)| {
            Some(Zahlung {
                zuordnung_id: id,
                umsatz_id: u,
                teil_id: t,
                datum: datum::lesen(&tag)?,
                betrag: Cent::new(betrag),
                zaehlt: Cent::new(zaehlt),
                gegenpartei: gegen,
                konto,
            })
        }),
    )
}

/// Eingabe aus dem Seitenpanel. Alle Werte als Text, wie getippt; der Kern prüft und liest sie.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallEingabe {
    pub id: Option<i64>,
    pub person_id: i64,
    /// „2026“; leer = Jahr des Datums.
    pub jahr: String,
    /// Kennung der Art, z. B. „handwerker“.
    pub art: String,
    /// „24.11.2026“; leer = noch unbekannt.
    pub datum: String,
    pub aussteller: String,
    pub beschreibung: String,
    /// Zählender Betrag, z. B. „180,00“ (bei Handwerkern die Arbeitskosten); leer = fehlt.
    pub betrag: String,
    /// Ganzer Rechnungsbetrag, z. B. „480,00“; leer = unbekannt.
    pub rechnung: String,
    /// Beim Anlegen: `offen` (wartet auf die Zahlung), `bar` oder `ohne` (ohne Bankbewegung).
    pub zahlung: String,
}

fn betrag_eingabe(text: &str, was: &str) -> Ergebnis<Option<Cent>> {
    match text.trim() {
        "" => Ok(None),
        t => {
            let c = t.parse::<Cent>().map_err(|_| {
                Fehler::Ungueltig(format!("„{t}“ ist kein gültiger {was}. Beispiel: 180,00"))
            })?;
            if c.ist_negativ() {
                return Err(Fehler::Ungueltig(format!(
                    "Den {was} bitte ohne Minus angeben."
                )));
            }
            Ok(Some(c))
        }
    }
}

struct Geprueft {
    person_id: i64,
    jahr: i32,
    art: &'static str,
    datum: Option<Tag>,
    aussteller: String,
    beschreibung: String,
    betrag: Option<Cent>,
    rechnung: Option<Cent>,
    zahlung: Option<&'static str>,
}

fn pruefen_eingabe(h: &Haushalt, e: &FallEingabe) -> Ergebnis<Geprueft> {
    person_name(h, e.person_id)?;
    if !arten::gibt_es(&e.art) {
        return Err(Fehler::Ungueltig("Bitte eine Art wählen.".into()));
    }
    let art = arten::art(&e.art);
    let datum = match e.datum.trim() {
        "" => None,
        t => Some(datum::lesen(t).ok_or_else(|| {
            Fehler::Ungueltig(format!(
                "„{t}“ ist kein gültiges Datum. Beispiel: 24.11.2026"
            ))
        })?),
    };
    let jahr = match e.jahr.trim() {
        "" => datum
            .map(|d| d.year())
            .ok_or_else(|| Fehler::Ungueltig("Bitte das Jahr oder das Datum angeben.".into()))?,
        t => t
            .parse::<i32>()
            .ok()
            .filter(|j| (2000..=2100).contains(j))
            .ok_or_else(|| Fehler::Ungueltig(format!("„{t}“ ist kein gültiges Jahr.")))?,
    };
    let was = if art.nur_arbeitskosten {
        "Betrag der Arbeitskosten"
    } else {
        "Betrag"
    };
    let betrag = betrag_eingabe(&e.betrag, was)?;
    let rechnung = betrag_eingabe(&e.rechnung, "Rechnungsbetrag")?;
    if let (Some(b), Some(r)) = (betrag, rechnung)
        && b > r
    {
        return Err(Fehler::Ungueltig(format!(
            "Es können höchstens {} zählen – so hoch ist die Rechnung.",
            r.anzeigen()
        )));
    }
    let zahlung = match e.zahlung.trim() {
        "" | "bank" => None,
        "offen" => Some("offen"),
        "bar" => Some("bar"),
        "ohne" => Some("ohne"),
        _ => return Err(Fehler::Ungueltig("Diese Zahlungsart gibt es nicht.".into())),
    };
    Ok(Geprueft {
        person_id: e.person_id,
        jahr,
        art: art.kennung,
        datum,
        aussteller: e.aussteller.trim().to_string(),
        beschreibung: e.beschreibung.trim().to_string(),
        betrag,
        rechnung,
        zahlung,
    })
}

fn fall_einfuegen(
    h: &Haushalt,
    g: &Geprueft,
    dokument_id: Option<i64>,
    quelle: Quelle,
) -> Ergebnis<i64> {
    h.conn.execute(
        "INSERT INTO steuer_fall(person_id, jahr, art, datum, aussteller, beschreibung, betrag_cent,
             rechnung_cent, zahlung, dokument_id, quelle, erstellt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            g.person_id,
            g.jahr,
            g.art,
            g.datum.map(datum::iso),
            g.aussteller,
            g.beschreibung,
            g.betrag.map(Cent::als_cent),
            g.rechnung.map(Cent::als_cent),
            g.zahlung.unwrap_or("offen"),
            dokument_id,
            quelle.als_text(),
            zeit_schreiben(OffsetDateTime::now_utc()),
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    if let Some(d) = dokument_id {
        h.conn.execute(
            "INSERT OR IGNORE INTO steuer_fall_beleg(fall_id, dokument_id) VALUES (?1, ?2)",
            params![id, d],
        )?;
    }
    Ok(id)
}

/// Legt einen Fall an (ohne `id`) oder ändert ihn. Gibt die Kennung zurück.
/// Hat der Fall eine Zahlung, wird die steuerliche Zuordnung mit dem neuen Betrag erneuert.
pub fn fall_speichern(h: &Haushalt, e: &FallEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let g = pruefen_eingabe(h, e)?;
    let schritt = h.schritt()?;
    let id = match e.id {
        None => {
            let id = fall_einfuegen(h, &g, None, Quelle::Hand)?;
            h.protokollieren(
                Quelle::Hand,
                "steuermappe",
                &format!("Steuerfall „{}“ angelegt", fall_laden(h, id)?.titel()),
            )?;
            id
        }
        Some(id) => {
            let alt = fall_laden(h, id)?;
            h.conn.execute(
                "UPDATE steuer_fall SET person_id = ?2, jahr = ?3, art = ?4, datum = ?5, aussteller = ?6,
                     beschreibung = ?7, betrag_cent = ?8, rechnung_cent = ?9 WHERE id = ?1",
                params![
                    id,
                    g.person_id,
                    g.jahr,
                    g.art,
                    g.datum.map(datum::iso),
                    g.aussteller,
                    g.beschreibung,
                    g.betrag.map(Cent::als_cent),
                    g.rechnung.map(Cent::als_cent),
                ],
            )?;
            if let Some(z) = g.zahlung
                && alt.zahlung != "bank"
            {
                h.conn.execute(
                    "UPDATE steuer_fall SET zahlung = ?2 WHERE id = ?1",
                    params![id, z],
                )?;
            }
            zuordnung_erneuern(h, id)?;
            h.protokollieren(
                Quelle::Hand,
                "steuermappe",
                &format!("Steuerfall „{}“ geändert", fall_laden(h, id)?.titel()),
            )?;
            id
        }
    };
    schritt.commit()?;
    Ok(id)
}

/// Hält die steuerliche Zuordnung eines Falls mit Person, Jahr, Art und Betrag in Einklang.
fn zuordnung_erneuern(h: &Haushalt, fall_id: i64) -> Ergebnis<()> {
    let f = fall_laden(h, fall_id)?;
    let Some(z) = zahlung_von(h, &f)? else {
        return Ok(());
    };
    let zaehlt = f.betrag.unwrap_or(Cent::NULL);
    let gleich: bool = h.conn.query_row(
        "SELECT ziel = 'mappe' AND ziel_id = ?2 AND jahr = ?3 AND betrag_cent = ?4 AND art = ?5
         FROM steuer_zuordnung WHERE id = ?1",
        params![
            z.zuordnung_id,
            f.person_id,
            f.jahr,
            zaehlt.als_cent(),
            f.art
        ],
        |r| r.get(0),
    )?;
    if gleich {
        return Ok(());
    }
    steuern::entfernen(h, z.zuordnung_id)?;
    let neu = steuern::zuordnen(
        h,
        &NeueZuordnung {
            umsatz_id: z.umsatz_id,
            teil_id: z.teil_id,
            ziel: Ziel::Mappe,
            ziel_id: f.person_id,
            betrag: Some(zaehlt),
            jahr: f.jahr,
            art: f.art.clone(),
            notiz: f.titel(),
        },
    )?;
    h.conn.execute(
        "UPDATE steuer_fall SET zuordnung_id = ?2 WHERE id = ?1",
        params![fall_id, neu],
    )?;
    Ok(())
}

/// Entfernt einen Fall. Die Buchung zählt danach steuerlich nicht mehr; Dokumente bleiben.
pub fn fall_entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let f = fall_laden(h, id)?;
    let schritt = h.schritt()?;
    if let Some(z) = f.zuordnung_id {
        steuern::entfernen(h, z)?;
    }
    h.conn.execute(
        "DELETE FROM steuer_fall_beleg WHERE fall_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM steuer_fall WHERE id = ?1", params![id])?;
    for a in aufgaben::offene(h)? {
        if a.art.starts_with("steuermappe.")
            && a.bezug
                .as_ref()
                .is_some_and(|b| b.art == BEZUG_FALL && b.id == id)
        {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Hand)?;
        }
    }
    h.protokollieren(
        Quelle::Hand,
        "steuermappe",
        &format!("Steuerfall „{}“ entfernt", f.titel()),
    )?;
    schritt.commit()
}

// ───────────────────────── Zahlung ─────────────────────────

/// Betrag einer Buchung oder eines Teils (mit Vorzeichen), Datum und Gegenpartei.
fn buchung_lesen(
    h: &Haushalt,
    umsatz_id: i64,
    teil_id: Option<i64>,
) -> Ergebnis<(Cent, Tag, String)> {
    let zeile: Option<(i64, String, String)> = match teil_id {
        None => h
            .conn
            .query_row(
                "SELECT betrag_cent, datum, gegenpartei FROM umsatz WHERE id = ?1",
                params![umsatz_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?,
        Some(t) => h
            .conn
            .query_row(
                "SELECT t.betrag_cent, u.datum, u.gegenpartei FROM umsatz_teil t
                 JOIN umsatz u ON u.id = t.umsatz_id WHERE t.id = ?1 AND t.umsatz_id = ?2",
                params![t, umsatz_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?,
    };
    let (cent, tag, gegen) =
        zeile.ok_or_else(|| Fehler::Ungueltig("Diese Buchung gibt es nicht mehr.".into()))?;
    Ok((
        Cent::new(cent),
        datum::lesen(&tag).ok_or_else(|| Fehler::Ungueltig("Buchung ohne Datum.".into()))?,
        gegen,
    ))
}

/// Ordnet einem Fall eine Buchung (oder einen Teil davon) zu – über `steuern::zuordnen`.
/// Fehlende Angaben des Falls (Datum, Aussteller, Rechnungsbetrag) kommen aus der Buchung;
/// der zählende Betrag nur, wenn die Art nicht bloß die Arbeitskosten zählt.
fn zahlung_verknuepfen(
    h: &Haushalt,
    fall_id: i64,
    umsatz_id: i64,
    teil_id: Option<i64>,
    quelle: Quelle,
    ausser: Option<&str>,
) -> Ergebnis<()> {
    let f = fall_laden(h, fall_id)?;
    let (betrag, tag, gegen) = buchung_lesen(h, umsatz_id, teil_id)?;
    let schritt = h.schritt()?;
    if let Some(alt) = f.zuordnung_id {
        steuern::entfernen(h, alt)?;
    }
    let art = f.art();
    let zaehlt = match f.betrag {
        Some(b) => Some(b),
        None if !art.nur_arbeitskosten => Some(betrag.betrag()),
        None => None,
    };
    let rechnung = f.rechnung.or(if art.nur_arbeitskosten {
        Some(betrag.betrag())
    } else {
        None
    });
    let zid = steuern::zuordnen(
        h,
        &NeueZuordnung {
            umsatz_id,
            teil_id,
            ziel: Ziel::Mappe,
            ziel_id: f.person_id,
            betrag: Some(zaehlt.unwrap_or(Cent::NULL)),
            jahr: f.jahr,
            art: f.art.clone(),
            notiz: f.titel(),
        },
    )?;
    h.conn.execute(
        "UPDATE steuer_fall SET zahlung = 'bank', zuordnung_id = ?2, betrag_cent = ?3,
             rechnung_cent = ?4, datum = COALESCE(datum, ?5),
             aussteller = CASE WHEN trim(aussteller) = '' THEN ?6 ELSE aussteller END
         WHERE id = ?1",
        params![
            fall_id,
            zid,
            zaehlt.map(Cent::als_cent),
            rechnung.map(Cent::als_cent),
            datum::iso(tag),
            gegen,
        ],
    )?;
    // Offene Rückfragen zu dieser Zahlung sind damit beantwortet.
    for a in aufgaben::offene(h)? {
        if a.art == ART_ZAHLUNG
            && (a.bezug.as_ref().is_some_and(|b| b.id == fall_id)
                || a.schluessel.ends_with(&format!(":{umsatz_id}")))
            && ausser != Some(a.schluessel.as_str())
        {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, quelle)?;
        }
    }
    h.protokollieren(
        quelle,
        "steuermappe",
        &format!(
            "Zahlung vom {} dem Steuerfall „{}“ zugeordnet",
            datum::anzeigen(tag),
            f.titel()
        ),
    )?;
    schritt.commit()
}

/// Zahlung von Hand festlegen: `umsatz:<id>`, `teil:<umsatz>:<teil>`, `bar`, `ohne` oder
/// `offen` (Zuordnung lösen, wartet wieder).
pub fn zahlung_setzen(h: &Haushalt, fall_id: i64, wahl: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let f = fall_laden(h, fall_id)?;
    match wahl {
        "bar" | "ohne" | "offen" => {
            let schritt = h.schritt()?;
            if let Some(z) = f.zuordnung_id {
                steuern::entfernen(h, z)?;
            }
            h.conn.execute(
                "UPDATE steuer_fall SET zahlung = ?2, zuordnung_id = NULL WHERE id = ?1",
                params![fall_id, wahl],
            )?;
            h.protokollieren(
                Quelle::Hand,
                "steuermappe",
                &format!("Zahlung des Steuerfalls „{}“ festgelegt", f.titel()),
            )?;
            schritt.commit()
        }
        _ => {
            let falsch = || Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into());
            let (umsatz, teil) = if let Some(rest) = wahl.strip_prefix("umsatz:") {
                (rest.parse::<i64>().map_err(|_| falsch())?, None)
            } else if let Some(rest) = wahl.strip_prefix("teil:") {
                let (u, t) = rest.split_once(':').ok_or_else(falsch)?;
                (
                    u.parse::<i64>().map_err(|_| falsch())?,
                    Some(t.parse::<i64>().map_err(|_| falsch())?),
                )
            } else {
                return Err(falsch());
            };
            zahlung_verknuepfen(h, fall_id, umsatz, teil, Quelle::Hand, None)
        }
    }
}

/// „Diese Zahlung gehört nicht zu diesem Fall“ – wird nicht wieder vorgeschlagen.
pub fn zahlung_ablehnen(h: &Haushalt, fall_id: i64, umsatz_id: i64) -> Ergebnis<()> {
    entscheidung_merken(h, &format!("zahlung:{fall_id}:{umsatz_id}"))?;
    aufgaben::erledigen_per_schluessel(h, &schluessel_zahlung(fall_id, umsatz_id), Quelle::Hand)?;
    Ok(())
}

// ───────────────────────── Belege ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Beleg {
    pub dokument_id: i64,
    pub dateiname: String,
    pub art: String,
    pub medientyp: String,
}

pub fn belege(h: &Haushalt, fall_id: i64) -> Ergebnis<Vec<Beleg>> {
    let mut stmt = h.conn.prepare(
        "SELECT d.id, d.dateiname, d.art, d.medientyp FROM steuer_fall_beleg b
         JOIN dokument d ON d.id = b.dokument_id WHERE b.fall_id = ?1 ORDER BY d.eingegangen, d.id",
    )?;
    let liste = stmt
        .query_map(params![fall_id], |r| {
            Ok(Beleg {
                dokument_id: r.get(0)?,
                dateiname: r.get(1)?,
                art: r.get(2)?,
                medientyp: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

/// Beleg festlegen: `dokument:<id>` (anhängen), `weg:<id>` (abhängen), `papier` (liegt auf
/// Papier vor) oder `kein_papier`.
pub fn beleg_setzen(h: &Haushalt, fall_id: i64, wahl: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let f = fall_laden(h, fall_id)?;
    let falsch = || Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into());
    match wahl {
        "papier" | "kein_papier" => {
            h.conn.execute(
                "UPDATE steuer_fall SET beleg_papier = ?2 WHERE id = ?1",
                params![fall_id, wahl == "papier"],
            )?;
        }
        _ if wahl.starts_with("dokument:") => {
            let dok: i64 = wahl[9..].parse().map_err(|_| falsch())?;
            let da: bool = h.conn.query_row(
                "SELECT count(*) > 0 FROM dokument WHERE id = ?1",
                params![dok],
                |r| r.get(0),
            )?;
            if !da {
                return Err(Fehler::Ungueltig(
                    "Dieses Dokument gibt es nicht mehr.".into(),
                ));
            }
            h.conn.execute(
                "INSERT OR IGNORE INTO steuer_fall_beleg(fall_id, dokument_id) VALUES (?1, ?2)",
                params![fall_id, dok],
            )?;
        }
        _ if wahl.starts_with("weg:") => {
            let dok: i64 = wahl[4..].parse().map_err(|_| falsch())?;
            h.conn.execute(
                "DELETE FROM steuer_fall_beleg WHERE fall_id = ?1 AND dokument_id = ?2",
                params![fall_id, dok],
            )?;
        }
        _ => return Err(falsch()),
    }
    h.protokollieren(
        Quelle::Hand,
        "steuermappe",
        &format!("Beleg des Steuerfalls „{}“ geändert", f.titel()),
    )
}

// ───────────────────────── Entscheidungen ─────────────────────────

fn entscheidung_merken(h: &Haushalt, schluessel: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT OR IGNORE INTO steuer_entscheidung(schluessel, erstellt) VALUES (?1, ?2)",
        params![schluessel, zeit_schreiben(OffsetDateTime::now_utc())],
    )?;
    Ok(())
}

pub(crate) fn entschieden(h: &Haushalt, schluessel: &str) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT count(*) > 0 FROM steuer_entscheidung WHERE schluessel = ?1",
        params![schluessel],
        |r| r.get(0),
    )?)
}

/// „Nicht steuerlich“ merken – für einen Vorschlag (`umsatz:<id>`, `teil:<umsatz>:<teil>`) oder
/// eine erwartete Bescheinigung (`bescheinigung:<jahr>:<name>`). Kommt danach nicht wieder.
pub fn nicht_steuerlich(h: &Haushalt, schluessel: &str) -> Ergebnis<()> {
    let gueltig = ["umsatz:", "teil:", "bescheinigung:"]
        .iter()
        .any(|p| schluessel.starts_with(p));
    if !gueltig {
        return Err(Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into()));
    }
    entscheidung_merken(h, schluessel)?;
    h.protokollieren(
        Quelle::Hand,
        "steuermappe",
        "Vorschlag als „nicht steuerlich“ vermerkt",
    )
}

/// Übernimmt einen Vorschlag „Vielleicht steuerlich?“ als Fall mit dieser Zahlung.
/// Die Art kommt aus der Kategorie der Buchung. Gibt die Kennung des neuen Falls zurück.
pub fn vorschlag_uebernehmen(
    h: &Haushalt,
    umsatz_id: i64,
    teil_id: Option<i64>,
    person_id: i64,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    person_name(h, person_id)?;
    let kennung: Option<String> = h
        .conn
        .query_row(
            "SELECT k.kennung FROM umsatz u
             LEFT JOIN umsatz_teil t ON t.id = ?2
             JOIN kategorie k ON k.id = COALESCE(t.kategorie_id, u.kategorie_id)
             WHERE u.id = ?1",
            params![umsatz_id, teil_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let art = kennung
        .as_deref()
        .and_then(arten::zur_kategorie)
        .unwrap_or(arten::art("sonstiges"));
    let (betrag, tag, gegen) = buchung_lesen(h, umsatz_id, teil_id)?;
    let zweck: String = h.conn.query_row(
        "SELECT verwendungszweck FROM umsatz WHERE id = ?1",
        params![umsatz_id],
        |r| r.get(0),
    )?;
    let schritt = h.schritt()?;
    let id = fall_einfuegen(
        h,
        &Geprueft {
            person_id,
            jahr: tag.year(),
            art: art.kennung,
            datum: Some(tag),
            aussteller: gegen,
            beschreibung: zweck,
            betrag: if art.nur_arbeitskosten {
                None
            } else {
                Some(betrag.betrag())
            },
            rechnung: if art.nur_arbeitskosten {
                Some(betrag.betrag())
            } else {
                None
            },
            zahlung: Some("offen"),
        },
        None,
        Quelle::Hand,
    )?;
    zahlung_verknuepfen(h, id, umsatz_id, teil_id, Quelle::Hand, None)?;
    schritt.commit()?;
    Ok(id)
}

// ───────────────────────── Nach dem Buchen ─────────────────────────

fn schluessel_zahlung(fall_id: i64, umsatz_id: i64) -> String {
    format!("steuermappe:zahlung:{fall_id}:{umsatz_id}")
}

fn bezug_fall(id: i64) -> Option<Bezug> {
    Some(Bezug {
        art: BEZUG_FALL.into(),
        id,
    })
}

fn antwort(kennung: &str, text: &str) -> Antwort {
    Antwort {
        kennung: kennung.into(),
        text: text.into(),
    }
}

/// Wartet der Fall ausdrücklich auf genau diese Zahlung? Dann darf sie ohne Rückfrage zugeordnet
/// werden: Fall wartet (`offen`), Betrag und Aussteller sind bekannt, die Buchung hat genau den
/// Rechnungsbetrag, der Aussteller ist in der Gegenpartei wiederzuerkennen, das Datum liegt im
/// Zeitfenster.
fn genau_diese(k: &pruefen::Kandidat) -> bool {
    k.betrag_passt && k.name_passt && k.im_zeitfenster
}

/// Wird nach jedem Buchen neuer Umsätze aufgerufen (siehe `buchungen::nach_dem_buchen`).
/// Mehrfach aufrufbar: Zugeordnetes bleibt, abgelehnte Vorschläge kommen nicht wieder.
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    if neue_umsaetze.is_empty() || h.ist_nur_lesend() {
        return Ok(());
    }
    let mut stmt = h
        .conn
        .prepare("SELECT id FROM steuer_fall WHERE zahlung = 'offen' ORDER BY id")?;
    let wartend: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for fall_id in wartend {
        let f = fall_laden(h, fall_id)?;
        if f.zahlung != "offen" {
            continue;
        }
        let kandidaten = pruefen::zahlung_kandidaten(h, &f, Some(neue_umsaetze))?;
        let genau: Vec<_> = kandidaten.iter().filter(|k| genau_diese(k)).collect();
        if let [eins] = genau.as_slice() {
            zahlung_verknuepfen(
                h,
                fall_id,
                eins.umsatz_id,
                eins.teil_id,
                Quelle::Automatik,
                None,
            )?;
            continue;
        }
        // Rückfrage nur bei zwei von drei Zeichen (Betrag, Name, Zeitfenster) – ein gleicher
        // Betrag allein ist zu häufig.
        let deutlich = kandidaten.iter().filter(|k| {
            [k.betrag_passt, k.name_passt, k.im_zeitfenster]
                .iter()
                .filter(|x| **x)
                .count()
                >= 2
        });
        for k in deutlich.take(3) {
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &schluessel_zahlung(fall_id, k.umsatz_id),
                    art: ART_ZAHLUNG,
                    titel: &format!("Zahlung zum Steuerfall „{}“?", f.titel()),
                    text: &format!(
                        "Neue Buchung {}. Gehört sie zu diesem Fall in der Steuermappe {} {}?",
                        k.text,
                        person_name(h, f.person_id)?,
                        f.jahr
                    ),
                    wichtig: false,
                    faellig: None,
                    bezug: bezug_fall(fall_id),
                    antworten: vec![
                        antwort("zuordnen", "Ja, zuordnen"),
                        antwort("nein", "Gehört nicht dazu"),
                    ],
                },
                false,
            )?;
        }
    }
    Ok(())
}

// ───────────────────────── Dokumente aus dem Eingang ─────────────────────────

fn schluessel_person(dokument_id: i64) -> String {
    format!("steuermappe:person:{dokument_id}")
}

fn fall_zum_dokument(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT id FROM steuer_fall WHERE dokument_id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?)
}

fn dokument_angaben(h: &Haushalt, dokument_id: i64) -> Ergebnis<(String, Option<Tag>)> {
    let (name, eingegangen): (String, String) = h.conn.query_row(
        "SELECT dateiname, eingegangen FROM dokument WHERE id = ?1",
        params![dokument_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((
        name.rsplit_once('.')
            .map(|(n, _)| n.to_string())
            .unwrap_or(name),
        datum::lesen(eingegangen.get(..10).unwrap_or_default()),
    ))
}

/// Kurzbeschreibung des Gelesenen, z. B. „Spenden und Mitgliedsbeiträge, Tierheim …, 50,00 €“.
fn gelesen_text(g: &lesen::Gelesen) -> String {
    let mut teile = vec![arten::art(g.art).name.to_string()];
    if let Some(a) = &g.aussteller {
        teile.push(a.clone());
    }
    if let Some(d) = g.datum {
        teile.push(datum::anzeigen(d));
    }
    if let Some(b) = g.betrag {
        teile.push(b.anzeigen());
    }
    teile.join(", ")
}

/// Legt den Fall zu einem Dokument an und sucht gleich seine Zahlung (nur „genau diese“).
fn fall_aus_dokument(
    h: &Haushalt,
    dokument_id: i64,
    person_id: i64,
    quelle: Quelle,
) -> Ergebnis<i64> {
    let text = crate::besitz::dokument_text(h, dokument_id)?;
    let g = lesen::lesen(&text);
    let (name, eingegangen) = dokument_angaben(h, dokument_id)?;
    let art = arten::art(g.art);
    let zahlung = if g.bar {
        "bar"
    } else if matches!(art.kennung, "versicherung" | "erstattung") {
        "ohne"
    } else {
        "offen"
    };
    let schritt = h.schritt()?;
    let id = fall_einfuegen(
        h,
        &Geprueft {
            person_id,
            jahr: g
                .jahr
                .or(eingegangen.map(|d| d.year()))
                .unwrap_or_else(|| OffsetDateTime::now_utc().year()),
            art: art.kennung,
            datum: g.datum,
            aussteller: g.aussteller.clone().unwrap_or_default(),
            beschreibung: name,
            betrag: g.zaehlt(),
            rechnung: if art.nur_arbeitskosten {
                g.betrag
            } else {
                None
            },
            zahlung: Some(zahlung),
        },
        Some(dokument_id),
        quelle,
    )?;
    let f = fall_laden(h, id)?;
    if f.zahlung == "offen" {
        let genau: Vec<_> = pruefen::zahlung_kandidaten(h, &f, None)?
            .into_iter()
            .filter(genau_diese)
            .collect();
        if let [eins] = genau.as_slice() {
            zahlung_verknuepfen(h, id, eins.umsatz_id, eins.teil_id, Quelle::Automatik, None)?;
        }
    }
    h.protokollieren(
        quelle,
        "steuermappe",
        &format!("Steuerfall „{}“ aus dem Eingang angelegt", f.titel()),
    )?;
    schritt.commit()?;
    Ok(id)
}

/// Satz für den Eingang über einen Fall.
fn fall_satz(h: &Haushalt, fall_id: i64) -> Ergebnis<String> {
    let f = fall_laden(h, fall_id)?;
    let ort = format!(
        "In die Steuermappe {} {} übernommen",
        person_name(h, f.person_id)?,
        f.jahr
    );
    let betrag = match f.betrag {
        Some(b) => format!("{}, {}", f.art().name, b.anzeigen()),
        None => f.art().name.to_string(),
    };
    let fehlt = pruefen::fall_pruefen(h, &f)?
        .into_iter()
        .filter(|p| p.ton == "achtung")
        .map(|p| p.kurz)
        .collect::<Vec<_>>();
    Ok(if fehlt.is_empty() {
        format!("{ort}: {betrag}.")
    } else {
        format!("{ort}: {betrag}. Angaben fehlen: {}.", fehlt.join(", "))
    })
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt. Aus einem Steuerbeleg (`steuer`) wird
/// ein Fall; ist die Person nicht eindeutig, Rückfrage. Rückgabe: ein Satz für die Oberfläche.
/// Mehrfach aufrufbar ohne Doppeltes.
pub fn dokument_abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Option<String>> {
    if art != "steuer" || h.ist_nur_lesend() {
        return Ok(None);
    }
    if let Some(fall) = fall_zum_dokument(h, dokument_id)? {
        return Ok(Some(fall_satz(h, fall)?));
    }
    let text = crate::besitz::dokument_text(h, dokument_id)?;
    let alle = personen(h)?;
    let gefunden = personen_im_text(h, &text)?;
    let person = match (alle.as_slice(), gefunden.as_slice()) {
        ([nur], _) => Some(nur.id),
        (_, [eine]) => Some(eine.id),
        _ => None,
    };
    if let Some(p) = person {
        let id = fall_aus_dokument(h, dokument_id, p, Quelle::Automatik)?;
        return Ok(Some(fall_satz(h, id)?));
    }
    if alle.is_empty() {
        return Ok(Some(
            "Für die Steuermappe fehlt noch eine Person (Einstellungen).".into(),
        ));
    }
    let g = lesen::lesen(&text);
    let (name, _) = dokument_angaben(h, dokument_id)?;
    let mut antworten: Vec<Antwort> = alle
        .iter()
        .map(|p| {
            antwort(
                &format!("person:{}", p.id),
                &format!("Steuermappe {}", p.name),
            )
        })
        .collect();
    antworten.push(antwort("kein", "Kein Steuerfall"));
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel_person(dokument_id),
            art: ART_PERSON,
            titel: &format!("Steuerbeleg: für wen? {name}"),
            text: &format!(
                "Gelesen: {}. Für wessen Steuererklärung gilt der Beleg?",
                gelesen_text(&g)
            ),
            wichtig: false,
            faellig: None,
            bezug: Some(Bezug {
                art: "dokument".into(),
                id: dokument_id,
            }),
            antworten,
        },
        false,
    )?;
    Ok(Some(
        "Für wen der Steuerbeleg gilt, steht als Rückfrage in „Zu erledigen“.".into(),
    ))
}

// ───────────────────────── Rückfragen ─────────────────────────

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "steuermappe.…").
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    let Some(bezug) = aufgabe.bezug.as_ref() else {
        return Ok(());
    };
    match aufgabe.art.as_str() {
        ART_PERSON if bezug.art == "dokument" => {
            if let Some(p) = antwort
                .and_then(|a| a.strip_prefix("person:"))
                .and_then(|n| n.parse::<i64>().ok())
                && fall_zum_dokument(h, bezug.id)?.is_none()
            {
                person_name(h, p)?;
                fall_aus_dokument(h, bezug.id, p, Quelle::Hand)?;
            }
        }
        ART_ZAHLUNG if bezug.art == BEZUG_FALL => {
            let umsatz: i64 = aufgabe
                .schluessel
                .rsplit(':')
                .next()
                .and_then(|n| n.parse().ok())
                .ok_or_else(|| Fehler::Ungueltig("Diese Rückfrage ist unvollständig.".into()))?;
            match antwort {
                Some("zuordnen") => {
                    let f = fall_laden(h, bezug.id)?;
                    // Aufgeteilte Buchung: nur, wenn genau ein freier Teil passt.
                    let teil = pruefen::zahlung_kandidaten(h, &f, Some(&[umsatz]))?
                        .into_iter()
                        .find(|k| k.umsatz_id == umsatz)
                        .and_then(|k| k.teil_id);
                    zahlung_verknuepfen(
                        h,
                        bezug.id,
                        umsatz,
                        teil,
                        Quelle::Hand,
                        Some(&aufgabe.schluessel),
                    )?;
                }
                Some("nein") => {
                    entscheidung_merken(h, &format!("zahlung:{}:{umsatz}", bezug.id))?;
                }
                _ => {}
            }
        }
        _ => {}
    }
    Ok(())
}

// ───────────────────────── „Zu erledigen“ ─────────────────────────

/// Ab dem eingestellten Monat (Standard Januar) erinnert „Zu erledigen“ an die Mappe des
/// Vorjahres, solange dort Angaben fehlen: „Steuermappe 2026 Tom: 3 Angaben fehlen“.
/// Mehrfach aufrufbar; ein Schlüssel je Person und Jahr. Behobenes erledigt sich von selbst.
///
/// Einhängen (AP6): in `erfassen::zu_erledigen::aufgaben_aktualisieren`.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let schritt = h.schritt()?;
    let ab_monat = zahl_einstellung(h, "steuermappe.erinnern_ab_monat")?.clamp(1, 12);
    let jahr = heute.year() - 1;
    let mut aktuell = Vec::new();
    if i64::from(heute.month() as u8) >= ab_monat {
        for p in personen(h)? {
            if faelle(h, p.id, jahr)?.is_empty() {
                continue;
            }
            let offen = pruefen::pruefliste(h, p.id, jahr, heute)?
                .iter()
                .filter(|x| x.ton == "achtung")
                .count();
            if offen == 0 {
                continue;
            }
            let s = format!("steuermappe:jahr:{}:{jahr}", p.id);
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &s,
                    art: ART_JAHR,
                    titel: &format!(
                        "Steuermappe {jahr} {}: {}",
                        p.name,
                        if offen == 1 {
                            "1 Angabe fehlt".to_string()
                        } else {
                            format!("{offen} Angaben fehlen")
                        }
                    ),
                    text: "Fehlende Belege, Beträge und Zahlungen ergänzen, bevor die Steuererklärung gemacht wird. Das Programm berechnet keine Steuer.",
                    wichtig: false,
                    faellig: None,
                    bezug: Some(Bezug {
                        art: BEZUG_MAPPE.into(),
                        id: p.id,
                    }),
                    antworten: vec![],
                },
                false,
            )?;
            aktuell.push(s);
        }
    }
    for a in aufgaben::offene(h)? {
        if a.art == ART_JAHR && !aktuell.contains(&a.schluessel) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    schritt.commit()
}

/// Zeitfenster um das Datum eines Falls (für die Zahlungssuche).
pub(crate) fn zeitfenster(h: &Haushalt, f: &Fall) -> Ergebnis<Option<(Tag, Tag)>> {
    let tage = zahlung_tage(h)?;
    Ok(f.datum
        .map(|d| (d - Duration::days(tage), d + Duration::days(tage))))
}
