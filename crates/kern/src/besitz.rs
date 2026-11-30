//! P4 · Besitz: Käufe, Garantien, Fristen, Belege; Kassenbon ↔ Zahlung. Siehe docs/PLAN-SCHRITT-2.md.
//!
//! Ein **Kauf** ist ein Gegenstand mit Händler, Datum, Preis, Positionen und Belegen. Seine Fristen
//! (Rückgabe, Beweislastumkehr, Gewährleistung, Herstellergarantie) rechnet [`fristen`].
//!
//! Wege hinein:
//! - Von Hand ([`kauf_speichern`]).
//! - **Kassenbon** im Eingang: [`dokument_abgelegt`] liest Händler, Datum, Summe und Positionen
//!   ([`lesen`]). Ist das sicher, entsteht der Gegenstand sofort, sonst eine Rückfrage `besitz.kauf`
//!   mit dem Vorschlag. **Rechnungen** werden immer erst nachgefragt (sie sind oft Dienstleistungen).
//! - **Garantieschein**: wird an den passenden Kauf gehängt; ist das nicht eindeutig, Rückfrage
//!   `besitz.garantie` mit Vorschlägen.
//!
//! Die **Zahlung** sucht das Programm selbst: gleicher Betrag, Datum höchstens
//! `besitz.zahlung_tage` (Standard 10) Tage vor oder nach Kauf bzw. Lieferung, ähnlicher
//! Händlername. Bis dahin „wartet“ der Kauf; [`nach_dem_buchen`] verknüpft ihn, sobald die Zahlung
//! gebucht wird (Abnahmefall 3). Jede Zahlung gehört zu höchstens einem Kauf.

pub mod ansicht;
pub mod fristen;
pub mod lesen;

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::schreiben::{self, Schreiben};
use crate::sperre::zeit_schreiben;
use crate::suche::normalisieren;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use fristen::{FristArt, KaufFakten};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use time::{Duration, OffsetDateTime};

pub const ART_FRIST: &str = "besitz.frist";
pub const ART_RUECKGABE: &str = "besitz.rueckgabe";
pub const ART_KAUF: &str = "besitz.kauf";
pub const ART_GARANTIE: &str = "besitz.garantie";

/// Dokumentarten, aus denen ein Kauf werden kann.
pub const BELEGARTEN: &[&str] = &["kassenbon", "rechnung", "garantieschein"];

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

pub fn frist_vorlauf(h: &Haushalt) -> Ergebnis<i64> {
    zahl_einstellung(h, "besitz.frist_vorlauf_tage")
}

pub fn widerruf_vorlauf(h: &Haushalt) -> Ergebnis<i64> {
    zahl_einstellung(h, "besitz.widerruf_vorlauf_tage")
}

fn bundesland(h: &Haushalt) -> Ergebnis<String> {
    einstellungen::lesen(h, "kalender.bundesland")
}

// ───────────────────────── Käufe ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kauf {
    pub id: i64,
    pub name: String,
    pub haendler: String,
    pub kaufdatum: Tag,
    pub lieferdatum: Option<Tag>,
    pub preis: Option<Cent>,
    pub online: bool,
    pub nutzung: String,
    pub seriennummer: String,
    pub garantie_monate: Option<u32>,
    pub notiz: String,
    /// `wartet`, `verknuepft`, `bar`, `keine`.
    pub zahlung: String,
    pub umsatz_id: Option<i64>,
    pub zahlung_quelle: Option<String>,
    /// `vorgemerkt`, `behalten`, `zurueckgegeben`.
    pub rueckgabe: Option<String>,
}

impl Kauf {
    pub fn fakten(&self) -> KaufFakten {
        KaufFakten {
            kaufdatum: self.kaufdatum,
            lieferdatum: self.lieferdatum,
            online: self.online,
            garantie_monate: self.garantie_monate,
        }
    }

    pub fn fristen(&self, bundesland: &str) -> Vec<fristen::Frist> {
        fristen::berechnen(&self.fakten(), bundesland)
    }
}

const KAUF_SPALTEN: &str = "id, name, haendler, kaufdatum, lieferdatum, preis_cent, online, nutzung, \
     seriennummer, garantie_monate, notiz, zahlung, umsatz_id, zahlung_quelle, rueckgabe";

fn kauf_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Kauf> {
    let tag = |s: String| datum::lesen(&s);
    Ok(Kauf {
        id: r.get(0)?,
        name: r.get(1)?,
        haendler: r.get(2)?,
        kaufdatum: tag(r.get(3)?).unwrap_or(time::macros::date!(2000 - 01 - 01)),
        lieferdatum: r.get::<_, Option<String>>(4)?.and_then(tag),
        preis: r.get::<_, Option<i64>>(5)?.map(Cent::new),
        online: r.get(6)?,
        nutzung: r.get(7)?,
        seriennummer: r.get(8)?,
        garantie_monate: r.get::<_, Option<i64>>(9)?.map(|m| m.max(0) as u32),
        notiz: r.get(10)?,
        zahlung: r.get(11)?,
        umsatz_id: r.get(12)?,
        zahlung_quelle: r.get(13)?,
        rueckgabe: r.get(14)?,
    })
}

pub fn kauf_laden(h: &Haushalt, id: i64) -> Ergebnis<Kauf> {
    h.conn
        .query_row(
            &format!("SELECT {KAUF_SPALTEN} FROM kauf WHERE id = ?1"),
            params![id],
            kauf_aus_zeile,
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diesen Gegenstand gibt es nicht mehr.".into()))
}

/// Alle Käufe, neueste zuerst.
pub fn kaeufe(h: &Haushalt) -> Ergebnis<Vec<Kauf>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {KAUF_SPALTEN} FROM kauf ORDER BY kaufdatum DESC, id DESC"
    ))?;
    let liste = stmt
        .query_map([], kauf_aus_zeile)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

/// Ein neuer Kauf, wie ihn das Programm selbst anlegt (aus einem Beleg) oder die Oberfläche schickt.
#[derive(Clone, Debug, Default)]
pub struct NeuerKauf {
    pub name: String,
    pub haendler: String,
    pub kaufdatum: Option<Tag>,
    pub lieferdatum: Option<Tag>,
    pub preis: Option<Cent>,
    pub online: bool,
    pub betrieb: bool,
    pub seriennummer: String,
    pub garantie_monate: Option<u32>,
    pub notiz: String,
    pub positionen: Vec<lesen::Position>,
    /// `wartet` (Standard), `bar` oder `keine`.
    pub zahlung: Option<String>,
}

/// Legt einen Kauf an und sucht gleich seine Zahlung. Gibt die Kennung zurück.
pub fn kauf_anlegen(h: &Haushalt, k: &NeuerKauf, quelle: Quelle) -> Ergebnis<i64> {
    h.schreibbar()?;
    let name = k.name.trim();
    if name.is_empty() {
        return Err(Fehler::Ungueltig(
            "Der Gegenstand braucht einen Namen.".into(),
        ));
    }
    let kaufdatum = k
        .kaufdatum
        .ok_or_else(|| Fehler::Ungueltig("Bitte das Kaufdatum angeben.".into()))?;
    if k.lieferdatum.is_some_and(|l| l < kaufdatum) {
        return Err(Fehler::Ungueltig(
            "Die Lieferung kann nicht vor dem Kauf liegen.".into(),
        ));
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO kauf(name, haendler, kaufdatum, lieferdatum, preis_cent, online, nutzung,
             seriennummer, garantie_monate, notiz, zahlung, quelle, erstellt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            name,
            k.haendler.trim(),
            datum::iso(kaufdatum),
            k.lieferdatum.map(datum::iso),
            k.preis.map(Cent::als_cent),
            k.online,
            if k.betrieb { "betrieb" } else { "privat" },
            k.seriennummer.trim(),
            k.garantie_monate.map(i64::from),
            k.notiz.trim(),
            k.zahlung.as_deref().unwrap_or("wartet"),
            quelle.als_text(),
            zeit_schreiben(OffsetDateTime::now_utc()),
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    for (i, p) in k.positionen.iter().enumerate() {
        h.conn.execute(
            "INSERT INTO kauf_position(kauf_id, text, menge, betrag_cent, sortierung)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, p.text, p.menge, p.betrag.als_cent(), i as i64],
        )?;
    }
    h.protokollieren(quelle, "besitz", &format!("Gegenstand „{name}“ angelegt"))?;
    zahlung_suchen(h, id, None)?;
    schritt.commit()?;
    Ok(id)
}

/// Eingabe aus dem Seitenpanel. Alle Werte als Text, wie getippt; der Kern prüft und liest sie.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KaufEingabe {
    pub id: Option<i64>,
    pub name: String,
    pub haendler: String,
    /// „23.11.2026“ oder „2026-11-23“.
    pub kaufdatum: String,
    /// Leer = wie Kaufdatum.
    pub lieferdatum: String,
    /// „899,00“; leer = unbekannt.
    pub preis: String,
    pub online: bool,
    pub betrieb: bool,
    pub seriennummer: String,
    /// Herstellergarantie in Monaten; leer = keine.
    pub garantie_monate: String,
    pub notiz: String,
}

fn tag_eingabe(text: &str, was: &str) -> Ergebnis<Option<Tag>> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    datum::lesen(t).map(Some).ok_or_else(|| {
        Fehler::Ungueltig(format!(
            "„{t}“ ist kein gültiges {was}. Beispiel: 23.11.2026"
        ))
    })
}

/// Legt einen Kauf an (ohne `id`) oder ändert ihn.
pub fn kauf_speichern(h: &Haushalt, e: &KaufEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let kaufdatum = tag_eingabe(&e.kaufdatum, "Kaufdatum")?;
    let lieferdatum = tag_eingabe(&e.lieferdatum, "Lieferdatum")?;
    let preis = match e.preis.trim() {
        "" => None,
        t => Some(
            t.parse::<Cent>()
                .map_err(|f| Fehler::Ungueltig(f.to_string()))?
                .betrag(),
        ),
    };
    let garantie = match e.garantie_monate.trim() {
        "" | "0" => None,
        t => Some(t.parse::<u32>().ok().filter(|m| *m <= 600).ok_or_else(|| {
            Fehler::Ungueltig("Die Garantie bitte in ganzen Monaten angeben, z. B. 24.".into())
        })?),
    };
    let neu = NeuerKauf {
        name: e.name.clone(),
        haendler: e.haendler.clone(),
        kaufdatum,
        lieferdatum,
        preis,
        online: e.online,
        betrieb: e.betrieb,
        seriennummer: e.seriennummer.clone(),
        garantie_monate: garantie,
        notiz: e.notiz.clone(),
        ..NeuerKauf::default()
    };
    let Some(id) = e.id else {
        return kauf_anlegen(h, &neu, Quelle::Hand);
    };
    let alt = kauf_laden(h, id)?;
    if neu.name.trim().is_empty() {
        return Err(Fehler::Ungueltig(
            "Der Gegenstand braucht einen Namen.".into(),
        ));
    }
    let kaufdatum =
        kaufdatum.ok_or_else(|| Fehler::Ungueltig("Bitte das Kaufdatum angeben.".into()))?;
    if lieferdatum.is_some_and(|l| l < kaufdatum) {
        return Err(Fehler::Ungueltig(
            "Die Lieferung kann nicht vor dem Kauf liegen.".into(),
        ));
    }
    let schritt = h.schritt()?;
    // Ändert sich der Preis, passt eine verknüpfte Zahlung nicht mehr: dann neu suchen.
    let zahlung_neu = alt.preis != preis && alt.zahlung == "verknuepft";
    h.conn.execute(
        "UPDATE kauf SET name = ?2, haendler = ?3, kaufdatum = ?4, lieferdatum = ?5, preis_cent = ?6,
             online = ?7, nutzung = ?8, seriennummer = ?9, garantie_monate = ?10, notiz = ?11
         WHERE id = ?1",
        params![
            id,
            neu.name.trim(),
            neu.haendler.trim(),
            datum::iso(kaufdatum),
            lieferdatum.map(datum::iso),
            preis.map(Cent::als_cent),
            neu.online,
            if neu.betrieb { "betrieb" } else { "privat" },
            neu.seriennummer.trim(),
            garantie.map(i64::from),
            neu.notiz.trim(),
        ],
    )?;
    if zahlung_neu {
        h.conn.execute(
            "UPDATE kauf SET zahlung = 'wartet', umsatz_id = NULL, zahlung_quelle = NULL WHERE id = ?1",
            params![id],
        )?;
    }
    h.protokollieren(
        Quelle::Hand,
        "besitz",
        &format!("Gegenstand „{}“ geändert", neu.name.trim()),
    )?;
    zahlung_suchen(h, id, None)?;
    schritt.commit()?;
    Ok(id)
}

/// Entfernt einen Gegenstand mit Positionen und Beleg-Zuordnungen (die Dokumente bleiben).
pub fn kauf_entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let k = kauf_laden(h, id)?;
    let schritt = h.schritt()?;
    h.conn
        .execute("DELETE FROM kauf_position WHERE kauf_id = ?1", params![id])?;
    h.conn
        .execute("DELETE FROM kauf_beleg WHERE kauf_id = ?1", params![id])?;
    h.conn
        .execute("DELETE FROM kauf WHERE id = ?1", params![id])?;
    for a in aufgaben::offene(h)? {
        if a.art.starts_with("besitz.")
            && a.bezug
                .as_ref()
                .is_some_and(|b| b.art == "kauf" && b.id == id)
        {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Hand)?;
        }
    }
    h.protokollieren(
        Quelle::Hand,
        "besitz",
        &format!("Gegenstand „{}“ entfernt", k.name),
    )?;
    schritt.commit()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub text: String,
    pub menge: u32,
    pub betrag: Cent,
}

pub fn positionen(h: &Haushalt, kauf_id: i64) -> Ergebnis<Vec<Position>> {
    let mut stmt = h.conn.prepare(
        "SELECT text, menge, betrag_cent FROM kauf_position WHERE kauf_id = ?1 ORDER BY sortierung, id",
    )?;
    let liste = stmt
        .query_map(params![kauf_id], |r| {
            Ok(Position {
                text: r.get(0)?,
                menge: r.get::<_, i64>(1)?.max(1) as u32,
                betrag: Cent::new(r.get(2)?),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

// ───────────────────────── Belege ─────────────────────────

/// Hängt ein Dokument als Beleg an einen Kauf. Gehört es schon zu einem anderen, wird es umgehängt.
pub fn beleg_verknuepfen(h: &Haushalt, kauf_id: i64, dokument_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    kauf_laden(h, kauf_id)?;
    let art: String = h
        .conn
        .query_row(
            "SELECT art FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Dokument gibt es nicht mehr.".into()))?;
    h.conn.execute(
        "INSERT INTO kauf_beleg(kauf_id, dokument_id, art) VALUES (?1, ?2, ?3)
         ON CONFLICT(dokument_id) DO UPDATE SET kauf_id = excluded.kauf_id, art = excluded.art",
        params![kauf_id, dokument_id, art],
    )?;
    Ok(())
}

/// Zu welchem Kauf gehört dieses Dokument?
pub fn kauf_zum_beleg(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT kauf_id FROM kauf_beleg WHERE dokument_id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beleg {
    pub dokument_id: i64,
    pub dateiname: String,
    pub art: String,
    pub medientyp: String,
}

pub fn belege(h: &Haushalt, kauf_id: i64) -> Ergebnis<Vec<Beleg>> {
    let mut stmt = h.conn.prepare(
        "SELECT d.id, d.dateiname, d.art, d.medientyp FROM kauf_beleg b JOIN dokument d ON d.id = b.dokument_id
         WHERE b.kauf_id = ?1 ORDER BY d.eingegangen, d.id",
    )?;
    let liste = stmt
        .query_map(params![kauf_id], |r| {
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

/// Text eines Dokuments: der vom Eingang gelesene Text, sonst (PDF) jetzt gelesen.
/// Fotos ohne Text bleiben leer, bis die Texterkennung (P5) da ist.
pub fn dokument_text(h: &Haushalt, dokument_id: i64) -> Ergebnis<String> {
    let (text, inhalt): (Option<String>, Vec<u8>) = h.conn.query_row(
        "SELECT text, inhalt FROM dokument WHERE id = ?1",
        params![dokument_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
        return Ok(t);
    }
    if crate::eingang::pdf::ist_pdf(&inhalt)
        && let Ok(seiten) = crate::eingang::pdf::lesen(&inhalt)
    {
        let t = crate::eingang::pdf::als_text(&seiten);
        if !t.trim().is_empty() && !h.ist_nur_lesend() {
            h.conn.execute(
                "UPDATE dokument SET text = ?2 WHERE id = ?1",
                params![dokument_id, t],
            )?;
        }
        return Ok(t);
    }
    if let Ok(t) = std::str::from_utf8(&inhalt)
        && !inhalt.contains(&0)
    {
        return Ok(t.to_string());
    }
    // Foto oder Scan: lokale Texterkennung (nur unter Windows), Ergebnis am Dokument merken.
    if let Ok(Some(t)) = crate::ki::text_erkennen(&inhalt)
        && !t.trim().is_empty()
    {
        if !h.ist_nur_lesend() {
            h.conn.execute(
                "UPDATE dokument SET text = ?2 WHERE id = ?1",
                params![dokument_id, t],
            )?;
        }
        return Ok(t);
    }
    Ok(String::new())
}

fn eingegangen_am(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<Tag>> {
    let zeit: String = h.conn.query_row(
        "SELECT eingegangen FROM dokument WHERE id = ?1",
        params![dokument_id],
        |r| r.get(0),
    )?;
    Ok(datum::lesen(zeit.get(..10).unwrap_or_default()))
}

fn dateiname(h: &Haushalt, dokument_id: i64) -> Ergebnis<String> {
    Ok(h.conn.query_row(
        "SELECT dateiname FROM dokument WHERE id = ?1",
        params![dokument_id],
        |r| r.get(0),
    )?)
}

// ───────────────────────── Zahlung ─────────────────────────

/// Wörter, die in fast jedem Händlernamen stehen und darum nichts beweisen.
const ALLGEMEINE_WOERTER: &[&str] = &[
    "gmbh",
    "mbh",
    "kg",
    "ohg",
    "markt",
    "shop",
    "haus",
    "handel",
    "store",
    "filiale",
    "online",
    "versand",
    "und",
    "der",
    "die",
    "das",
    "beispiel",
    "erfunden",
    "service",
    "deutschland",
];

/// Ist der Händlername in Gegenpartei oder Verwendungszweck wiederzuerkennen?
pub fn name_passt(haendler: &str, gegenpartei: &str, zweck: &str) -> bool {
    let gegen = normalisieren(&format!("{gegenpartei} {zweck}"));
    let gegen_zusammen: String = gegen.chars().filter(|c| c.is_alphanumeric()).collect();
    let haendler = normalisieren(haendler);
    let zusammen: String = haendler.chars().filter(|c| c.is_alphanumeric()).collect();
    if zusammen.len() >= 4 && gegen_zusammen.contains(&zusammen) {
        return true;
    }
    haendler
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 4 && !ALLGEMEINE_WOERTER.contains(w))
        .any(|w| gegen.contains(w))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Zahlungskandidat {
    pub umsatz_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    pub konto: String,
    pub name_passt: bool,
    /// Abstand in Tagen zum Kauf- bzw. Liefertag.
    pub abstand: i64,
}

/// Umsätze, die als Zahlung dieses Kaufs in Frage kommen: gleicher Betrag als Ausgabe, im
/// Zeitfenster, keine Umbuchung, noch keinem anderen Kauf zugeordnet. Beste zuerst.
pub fn zahlung_kandidaten(
    h: &Haushalt,
    kauf: &Kauf,
    nur: Option<&[i64]>,
) -> Ergebnis<Vec<Zahlungskandidat>> {
    let Some(preis) = kauf.preis.filter(|p| p.als_cent() > 0) else {
        return Ok(vec![]);
    };
    let tage = zahl_einstellung(h, "besitz.zahlung_tage")?;
    let von = kauf.kaufdatum - Duration::days(tage);
    let ende = kauf
        .lieferdatum
        .unwrap_or(kauf.kaufdatum)
        .max(kauf.kaufdatum);
    let bis = ende + Duration::days(tage);
    let mut stmt = h.conn.prepare_cached(
        "SELECT u.id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck, k.name
         FROM umsatz u JOIN konto k ON k.id = u.konto_id
         WHERE u.betrag_cent = ?1 AND u.datum >= ?2 AND u.datum <= ?3
           AND u.gegenbuchung_id IS NULL
           AND NOT EXISTS (SELECT 1 FROM kauf x WHERE x.umsatz_id = u.id AND x.id <> ?4)",
    )?;
    let zeilen = stmt.query_map(
        params![-preis.als_cent(), datum::iso(von), datum::iso(bis), kauf.id],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        },
    )?;
    let mut liste = Vec::new();
    for z in zeilen {
        let (id, tag, cent, gegenpartei, zweck, konto) = z?;
        if nur.is_some_and(|n| !n.contains(&id)) {
            continue;
        }
        let Some(tag) = datum::lesen(&tag) else {
            continue;
        };
        let abstand = if tag < kauf.kaufdatum {
            (kauf.kaufdatum - tag).whole_days()
        } else if tag > ende {
            (tag - ende).whole_days()
        } else {
            0
        };
        liste.push(Zahlungskandidat {
            umsatz_id: id,
            datum: tag,
            betrag: Cent::new(cent),
            name_passt: name_passt(&kauf.haendler, &gegenpartei, &zweck),
            gegenpartei,
            zweck,
            konto,
            abstand,
        });
    }
    liste.sort_by_key(|k| (!k.name_passt, k.abstand, k.umsatz_id));
    Ok(liste)
}

/// Sucht die Zahlung eines wartenden Kaufs und verknüpft sie, wenn Betrag, Zeitfenster und
/// Händlername passen. `nur`: nur unter diesen Umsätzen suchen (nach dem Buchen).
/// Mehrfach aufrufbar: Ein verknüpfter Kauf bleibt, wie er ist.
pub fn zahlung_suchen(h: &Haushalt, kauf_id: i64, nur: Option<&[i64]>) -> Ergebnis<bool> {
    let kauf = kauf_laden(h, kauf_id)?;
    if kauf.zahlung != "wartet" {
        return Ok(false);
    }
    let Some(beste) = zahlung_kandidaten(h, &kauf, nur)?
        .into_iter()
        .find(|k| k.name_passt)
    else {
        return Ok(false);
    };
    h.conn.execute(
        "UPDATE kauf SET zahlung = 'verknuepft', umsatz_id = ?2, zahlung_quelle = 'automatik'
         WHERE id = ?1 AND zahlung = 'wartet'",
        params![kauf_id, beste.umsatz_id],
    )?;
    h.protokollieren(
        Quelle::Automatik,
        "besitz",
        &format!(
            "Zahlung vom {} mit „{}“ verknüpft",
            datum::anzeigen(beste.datum),
            kauf.name
        ),
    )?;
    Ok(true)
}

/// Zahlung von Hand festlegen: `umsatz:<id>`, `bar`, `keine` oder `wartet` (Verknüpfung lösen).
pub fn zahlung_setzen(h: &Haushalt, kauf_id: i64, wahl: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let kauf = kauf_laden(h, kauf_id)?;
    let schritt = h.schritt()?;
    match wahl {
        "bar" | "keine" | "wartet" => {
            h.conn.execute(
                "UPDATE kauf SET zahlung = ?2, umsatz_id = NULL, zahlung_quelle = 'hand' WHERE id = ?1",
                params![kauf_id, wahl],
            )?;
        }
        _ => {
            let umsatz_id: i64 = wahl
                .strip_prefix("umsatz:")
                .and_then(|n| n.parse().ok())
                .ok_or_else(|| Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into()))?;
            let vergeben: Option<String> = h
                .conn
                .query_row(
                    "SELECT name FROM kauf WHERE umsatz_id = ?1 AND id <> ?2",
                    params![umsatz_id, kauf_id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(name) = vergeben {
                return Err(Fehler::Ungueltig(format!(
                    "Diese Zahlung gehört schon zu „{name}“."
                )));
            }
            let da: bool = h.conn.query_row(
                "SELECT count(*) > 0 FROM umsatz WHERE id = ?1",
                params![umsatz_id],
                |r| r.get(0),
            )?;
            if !da {
                return Err(Fehler::Ungueltig(
                    "Diese Buchung gibt es nicht mehr.".into(),
                ));
            }
            h.conn.execute(
                "UPDATE kauf SET zahlung = 'verknuepft', umsatz_id = ?2, zahlung_quelle = 'hand' WHERE id = ?1",
                params![kauf_id, umsatz_id],
            )?;
        }
    }
    h.protokollieren(
        Quelle::Hand,
        "besitz",
        &format!("Zahlung zu „{}“ festgelegt", kauf.name),
    )?;
    schritt.commit()
}

/// Wird nach jedem Buchen neuer Umsätze aufgerufen (siehe `buchungen::nach_dem_buchen`).
/// Wartende Käufe bekommen ihre Zahlung, wenn sie jetzt da ist (Abnahmefall 3).
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    if neue_umsaetze.is_empty() || h.ist_nur_lesend() {
        return Ok(());
    }
    let mut stmt = h.conn.prepare(
        "SELECT id FROM kauf WHERE zahlung = 'wartet' AND preis_cent IS NOT NULL ORDER BY kaufdatum, id",
    )?;
    let wartend: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for id in wartend {
        zahlung_suchen(h, id, Some(neue_umsaetze))?;
    }
    Ok(())
}

// ───────────────────────── Dokumente aus dem Eingang ─────────────────────────

fn bezug_dokument(id: i64) -> Option<Bezug> {
    Some(Bezug {
        art: "dokument".into(),
        id,
    })
}

fn bezug_kauf(id: i64) -> Option<Bezug> {
    Some(Bezug {
        art: "kauf".into(),
        id,
    })
}

fn antwort(kennung: &str, text: &str) -> Antwort {
    Antwort {
        kennung: kennung.into(),
        text: text.into(),
    }
}

/// Kurzbeschreibung des Gelesenen, z. B. „Möbelhaus Nordwerk, 23.11.2026, 899,00 €, „Sofa““.
fn gelesen_text(g: &lesen::Gelesen) -> String {
    let mut teile = Vec::new();
    if let Some(h) = &g.haendler {
        teile.push(h.clone());
    }
    if let Some(d) = g.datum {
        teile.push(datum::anzeigen(d));
    }
    if let Some(s) = g.summe {
        teile.push(s.anzeigen());
    }
    if let Some(n) = g.name() {
        teile.push(format!("„{n}“"));
    }
    teile.join(", ")
}

fn kauf_aus_gelesen(h: &Haushalt, dokument_id: i64, g: &lesen::Gelesen) -> Ergebnis<NeuerKauf> {
    let datum = match g.datum {
        Some(d) => Some(d),
        None => eingegangen_am(h, dokument_id)?,
    };
    let name = match g.name() {
        Some(n) => n,
        None => dateiname(h, dokument_id)?
            .rsplit_once('.')
            .map(|(n, _)| n.to_string())
            .unwrap_or_default(),
    };
    Ok(NeuerKauf {
        name,
        haendler: g.haendler.clone().unwrap_or_default(),
        kaufdatum: datum,
        lieferdatum: g.lieferdatum.filter(|l| datum.is_none_or(|d| *l >= d)),
        preis: g.summe,
        online: g.online,
        betrieb: false,
        seriennummer: g.seriennummer.clone().unwrap_or_default(),
        garantie_monate: g.garantie_monate,
        notiz: String::new(),
        positionen: g.positionen.clone(),
        zahlung: Some(if g.bar { "bar" } else { "wartet" }.into()),
    })
}

/// Satz über einen frisch angelegten oder gefundenen Kauf für den Eingang.
fn kauf_satz(h: &Haushalt, kauf_id: i64, neu: bool) -> Ergebnis<String> {
    let k = kauf_laden(h, kauf_id)?;
    let anfang = if neu {
        format!("Gegenstand „{}“ unter Besitz angelegt", k.name)
    } else {
        format!("Als Beleg zu „{}“ unter Besitz abgelegt", k.name)
    };
    let zahlung = match k.zahlung.as_str() {
        "verknuepft" => {
            let tag: Option<String> = match k.umsatz_id {
                Some(u) => h
                    .conn
                    .query_row("SELECT datum FROM umsatz WHERE id = ?1", params![u], |r| {
                        r.get(0)
                    })
                    .optional()?,
                None => None,
            };
            format!(
                "Zahlung vom {} verknüpft",
                tag.as_deref()
                    .and_then(datum::lesen)
                    .map(datum::anzeigen)
                    .unwrap_or_default()
            )
        }
        "bar" => "bar bezahlt".into(),
        "keine" => "ohne Zahlung".into(),
        _ if k.preis.is_none() => "Preis fehlt noch".into(),
        _ => "wartet auf die Zahlung".into(),
    };
    Ok(format!("{anfang}, {zahlung}."))
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt (z. B. „kassenbon“, „vertrag“).
/// Rückgabe: ein Satz für die Oberfläche, wenn daraus etwas entstanden ist. Muss mehrfach
/// aufrufbar sein, ohne etwas doppelt anzulegen.
pub fn dokument_abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Option<String>> {
    if !BELEGARTEN.contains(&art) || h.ist_nur_lesend() {
        return Ok(None);
    }
    if let Some(kauf) = kauf_zum_beleg(h, dokument_id)? {
        return Ok(Some(kauf_satz(h, kauf, false)?));
    }
    let text = dokument_text(h, dokument_id)?;
    if text.trim().is_empty() {
        return Ok(Some(
            "Kein lesbarer Text darin (Foto oder Scan): Den Gegenstand bitte unter Besitz von Hand erfassen."
                .into(),
        ));
    }
    let g = lesen::lesen(&text);
    if art == "garantieschein" {
        return garantieschein(h, dokument_id, &g);
    }

    // Gibt es den Kauf schon (von Hand erfasst oder anderer Beleg)? Dann nur anhängen.
    if let (Some(summe), Some(tag)) = (g.summe, g.datum) {
        for k in kaeufe(h)? {
            if k.preis == Some(summe)
                && (k.kaufdatum - tag).whole_days().abs() <= 3
                && g.haendler.as_deref().is_some_and(|hd| {
                    name_passt(&k.haendler, hd, "") || name_passt(hd, &k.haendler, "")
                })
            {
                beleg_verknuepfen(h, k.id, dokument_id)?;
                return Ok(Some(kauf_satz(h, k.id, false)?));
            }
        }
    }

    let grenze = Cent::new(zahl_einstellung(h, "besitz.gegenstand_ab_cent")?);
    if let Some(summe) = g.summe
        && summe < grenze
    {
        return Ok(Some(format!(
            "Betrag {} liegt unter {}: kein Gegenstand angelegt.",
            summe.anzeigen(),
            grenze.anzeigen()
        )));
    }

    if art == "kassenbon" && g.sicher() {
        let neu = kauf_aus_gelesen(h, dokument_id, &g)?;
        let id = kauf_anlegen(h, &neu, Quelle::Automatik)?;
        beleg_verknuepfen(h, id, dokument_id)?;
        return Ok(Some(kauf_satz(h, id, true)?));
    }

    // Unsicher oder Rechnung: Vorschlag als Rückfrage.
    let gelesen = gelesen_text(&g);
    let fehlt = g.fehlt();
    let frage = match (art, fehlt.is_empty()) {
        ("rechnung", true) => format!(
            "Gelesen: {gelesen}. Ist das ein Kauf, der unter Besitz mit Fristen geführt werden soll?"
        ),
        _ => format!(
            "Gelesen: {}. Nicht sicher erkannt: {}. Trotzdem als Gegenstand anlegen? Fehlendes lässt sich danach unter Besitz ergänzen.",
            if gelesen.is_empty() {
                "wenig".into()
            } else {
                gelesen
            },
            fehlt.join(", ")
        ),
    };
    let titel = format!(
        "Gegenstand anlegen? {}",
        g.name()
            .unwrap_or_else(|| dateiname(h, dokument_id).unwrap_or_default())
    );
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &format!("besitz:kauf:{dokument_id}"),
            art: ART_KAUF,
            titel: &titel,
            text: &frage,
            wichtig: false,
            faellig: None,
            bezug: bezug_dokument(dokument_id),
            antworten: vec![
                antwort("anlegen", "Als Gegenstand anlegen"),
                antwort("kein", "Kein Gegenstand"),
            ],
        },
        false,
    )?;
    Ok(Some(
        "Ob daraus ein Gegenstand wird, steht als Rückfrage in „Zu erledigen“.".into(),
    ))
}

/// Wie gut passt ein Garantieschein zu einem Kauf? 0 = gar nicht.
fn garantie_punkte(k: &Kauf, g: &lesen::Gelesen) -> u32 {
    let mut punkte = 0;
    if let Some(sn) = &g.seriennummer
        && !k.seriennummer.is_empty()
        && normalisieren(sn) == normalisieren(&k.seriennummer)
    {
        punkte += 100;
    }
    if let Some(artikel) = g.name()
        && (name_passt(&artikel, &k.name, "") || name_passt(&k.name, &artikel, ""))
    {
        punkte += 20;
    }
    if let Some(hd) = &g.haendler
        && !k.haendler.is_empty()
        && (name_passt(hd, &k.haendler, "") || name_passt(&k.haendler, hd, ""))
    {
        punkte += 10;
    }
    if let Some(tag) = g.datum {
        let abstand = (k.kaufdatum - tag).whole_days().abs();
        if abstand <= 3 {
            punkte += 15;
        } else if abstand <= 60 {
            punkte += 5;
        }
    }
    punkte
}

fn garantie_uebernehmen(h: &Haushalt, kauf_id: i64, g: &lesen::Gelesen) -> Ergebnis<()> {
    let k = kauf_laden(h, kauf_id)?;
    if k.garantie_monate.is_none()
        && let Some(m) = g.garantie_monate
    {
        h.conn.execute(
            "UPDATE kauf SET garantie_monate = ?2 WHERE id = ?1",
            params![kauf_id, i64::from(m)],
        )?;
    }
    if k.seriennummer.is_empty()
        && let Some(sn) = &g.seriennummer
    {
        h.conn.execute(
            "UPDATE kauf SET seriennummer = ?2 WHERE id = ?1",
            params![kauf_id, sn],
        )?;
    }
    Ok(())
}

fn garantie_satz(h: &Haushalt, kauf_id: i64) -> Ergebnis<String> {
    let k = kauf_laden(h, kauf_id)?;
    let garantie = k
        .fristen(&bundesland(h)?)
        .into_iter()
        .find(|f| f.art == FristArt::Garantie)
        .and_then(|f| f.ende);
    Ok(match garantie {
        Some(ende) => format!(
            "An „{}“ gehängt; Herstellergarantie bis {}.",
            k.name,
            datum::anzeigen(ende)
        ),
        None => format!("An „{}“ gehängt.", k.name),
    })
}

fn garantieschein(h: &Haushalt, dokument_id: i64, g: &lesen::Gelesen) -> Ergebnis<Option<String>> {
    let mut kandidaten: Vec<(u32, Kauf)> = kaeufe(h)?
        .into_iter()
        .map(|k| (garantie_punkte(&k, g), k))
        .filter(|(p, _)| *p >= 20)
        .collect();
    kandidaten.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.kaufdatum.cmp(&a.1.kaufdatum)));
    // Eindeutig: Seriennummer gleich, oder Artikel und Datum passen und kein zweiter ist so gut.
    let eindeutig = match kandidaten.as_slice() {
        [(p, k), rest @ ..] if *p >= 35 && rest.first().is_none_or(|(q, _)| *q < *p) => Some(k.id),
        _ => None,
    };
    if let Some(id) = eindeutig {
        let schritt = h.schritt()?;
        beleg_verknuepfen(h, id, dokument_id)?;
        garantie_uebernehmen(h, id, g)?;
        schritt.commit()?;
        return Ok(Some(garantie_satz(h, id)?));
    }
    let mut antworten: Vec<Antwort> = kandidaten
        .iter()
        .take(3)
        .map(|(_, k)| {
            antwort(
                &format!("kauf:{}", k.id),
                &format!("Zu „{}“ ({})", k.name, datum::anzeigen(k.kaufdatum)),
            )
        })
        .collect();
    antworten.push(antwort("neu", "Neuen Gegenstand anlegen"));
    antworten.push(antwort("kein", "Nur ablegen"));
    let gelesen = gelesen_text(g);
    let text = if kandidaten.is_empty() {
        format!(
            "Gelesen: {}. Unter Besitz gibt es dazu noch keinen passenden Kauf.",
            if gelesen.is_empty() {
                "wenig".into()
            } else {
                gelesen
            }
        )
    } else {
        format!("Gelesen: {gelesen}. Zu welchem Kauf gehört der Garantieschein?")
    };
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &format!("besitz:garantie:{dokument_id}"),
            art: ART_GARANTIE,
            titel: &format!(
                "Garantieschein zuordnen: {}",
                g.name()
                    .unwrap_or_else(|| dateiname(h, dokument_id).unwrap_or_default())
            ),
            text: &text,
            wichtig: false,
            faellig: None,
            bezug: bezug_dokument(dokument_id),
            antworten,
        },
        false,
    )?;
    Ok(Some(
        "Zu welchem Gegenstand er gehört, steht als Rückfrage in „Zu erledigen“.".into(),
    ))
}

// ───────────────────────── Rückgabe ─────────────────────────

/// Rückgabe festhalten: `vorgemerkt`, `behalten`, `zurueckgegeben` oder `None` (offen).
pub fn rueckgabe_setzen(h: &Haushalt, kauf_id: i64, wert: Option<&str>) -> Ergebnis<()> {
    let schritt = h.schritt()?;
    rueckgabe_intern(h, kauf_id, wert, None)?;
    schritt.commit()
}

/// `beantwortet`: Schlüssel der Aufgabe, die gerade beantwortet wird (erledigt `aufgaben` selbst).
fn rueckgabe_intern(
    h: &Haushalt,
    kauf_id: i64,
    wert: Option<&str>,
    beantwortet: Option<&str>,
) -> Ergebnis<()> {
    h.schreibbar()?;
    if let Some(w) = wert
        && !["vorgemerkt", "behalten", "zurueckgegeben"].contains(&w)
    {
        return Err(Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into()));
    }
    let k = kauf_laden(h, kauf_id)?;
    h.conn.execute(
        "UPDATE kauf SET rueckgabe = ?2 WHERE id = ?1",
        params![kauf_id, wert],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "besitz",
        &match wert {
            Some("vorgemerkt") => format!("Rückgabe von „{}“ vorgemerkt", k.name),
            Some("behalten") => format!("„{}“ wird behalten", k.name),
            Some(_) => format!("„{}“ zurückgegeben", k.name),
            None => format!("Rückgabe von „{}“ wieder offen", k.name),
        },
    )?;
    // Die Frage „behalten?“ ist beantwortet; die Erinnerung zum Zurückschicken gilt nur, solange
    // die Rückgabe vorgemerkt ist.
    let frage = format!("besitz:frist:{kauf_id}:{}:", FristArt::Widerruf.kennung());
    let erinnerung = schluessel_rueckgabe(kauf_id);
    for a in aufgaben::offene(h)? {
        let ist_frage = wert.is_some() && a.schluessel.starts_with(&frage);
        let ist_erinnerung = a.schluessel == erinnerung && wert != Some("vorgemerkt");
        if (ist_frage || ist_erinnerung) && beantwortet != Some(a.schluessel.as_str()) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Hand)?;
        }
    }
    if wert == Some("vorgemerkt")
        && let Some(ende) = k
            .fristen(&bundesland(h)?)
            .into_iter()
            .find(|f| f.art == FristArt::Widerruf)
            .and_then(|f| f.ende)
    {
        aufgaben_fuer_kauf(h, &kauf_laden(h, kauf_id)?, ende, None)?;
    }
    Ok(())
}

// ───────────────────────── Fristen in „Zu erledigen“ ─────────────────────────

fn schluessel_frist(kauf: i64, art: FristArt, ende: Tag) -> String {
    format!("besitz:frist:{kauf}:{}:{}", art.kennung(), datum::iso(ende))
}

fn schluessel_rueckgabe(kauf: i64) -> String {
    format!("besitz:rueckgabe:{kauf}")
}

/// Meldet die Aufgaben eines Kaufs und gibt ihre Schlüssel zurück.
/// `heute = None`: nur die Rückgabe-Erinnerung (nach „Rückgabe vormerken“), ohne Vorlauf zu prüfen.
fn aufgaben_fuer_kauf(
    h: &Haushalt,
    k: &Kauf,
    widerruf_ende: Tag,
    heute: Option<(Tag, i64, i64)>,
) -> Ergebnis<Vec<String>> {
    let mut schluessel = Vec::new();
    if k.rueckgabe.as_deref() == Some("zurueckgegeben") {
        return Ok(schluessel);
    }
    let noch_offen = heute.is_none_or(|(t, _, _)| widerruf_ende >= t);
    if k.online && k.rueckgabe.as_deref() == Some("vorgemerkt") && noch_offen {
        let s = schluessel_rueckgabe(k.id);
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &s,
                art: ART_RUECKGABE,
                titel: &format!(
                    "„{}“ zurückschicken bis {}",
                    k.name,
                    datum::anzeigen_kurz(widerruf_ende)
                ),
                text: &format!(
                    "Rückgabe ist vorgemerkt. Die Frist endet am {}. Den Versand bitte selbst erledigen; das Programm schickt nichts.",
                    datum::anzeigen(widerruf_ende)
                ),
                wichtig: true,
                faellig: Some(widerruf_ende),
                bezug: bezug_kauf(k.id),
                antworten: vec![
                    antwort("erledigt", "Ist zurückgeschickt"),
                    antwort("behalten", "Doch behalten"),
                ],
            },
            // Nach „Rückgabe vormerken“ wieder zeigen; beim täglichen Prüfen nicht.
            heute.is_none(),
        )?;
        schluessel.push(s);
    }
    let Some((heute, vorlauf, widerruf_vorlauf)) = heute else {
        return Ok(schluessel);
    };
    let uebergabe = k.fakten().uebergabe();
    for f in k.fristen(&bundesland(h)?) {
        let Some(ende) = f.ende else { continue };
        let tage = (ende - heute).whole_days();
        if tage < 0 {
            continue;
        }
        let s = schluessel_frist(k.id, f.art, ende);
        match f.art {
            FristArt::Widerruf => {
                if k.rueckgabe.is_some() || tage > widerruf_vorlauf {
                    continue;
                }
                aufgaben::melden(
                    h,
                    &NeueAufgabe {
                        schluessel: &s,
                        art: ART_FRIST,
                        titel: &format!(
                            "„{}“ behalten? Rückgabe bis {}",
                            k.name,
                            datum::anzeigen_kurz(ende)
                        ),
                        text: &format!(
                            "Online gekauft, übergeben am {}. Bis {} lässt es sich ohne Angabe von Gründen zurückgeben.",
                            datum::anzeigen(uebergabe),
                            datum::anzeigen(ende)
                        ),
                        wichtig: tage <= 3,
                        faellig: Some(ende),
                        bezug: bezug_kauf(k.id),
                        antworten: vec![
                            antwort("behalten", "Behalten"),
                            antwort("zurueck", "Rückgabe vormerken"),
                        ],
                    },
                    false,
                )?;
            }
            art => {
                if tage > vorlauf {
                    continue;
                }
                let text = match art {
                    FristArt::Beweislastumkehr => format!(
                        "Bis {} wird bei einem Mangel vermutet, dass er schon beim Kauf da war. Jetzt prüfen, ob alles in Ordnung ist.",
                        datum::anzeigen(ende)
                    ),
                    FristArt::Gewaehrleistung => format!(
                        "Bis {} muss der Händler Mängel beheben. Jetzt prüfen, ob alles in Ordnung ist; bei einem Mangel unter Besitz ein Schreiben entwerfen.",
                        datum::anzeigen(ende)
                    ),
                    _ => format!(
                        "Die Herstellergarantie endet am {}. Mängel vorher beim Hersteller melden (Garantieschein).",
                        datum::anzeigen(ende)
                    ),
                };
                aufgaben::melden(
                    h,
                    &NeueAufgabe {
                        schluessel: &s,
                        art: ART_FRIST,
                        titel: &format!(
                            "{} „{}“ endet am {}",
                            art.kurz(),
                            k.name,
                            datum::anzeigen(ende)
                        ),
                        text: &text,
                        wichtig: false,
                        faellig: Some(ende),
                        bezug: bezug_kauf(k.id),
                        antworten: vec![],
                    },
                    false,
                )?;
            }
        }
        schluessel.push(s);
    }
    Ok(schluessel)
}

/// Meldet Fristen, die bald enden, in „Zu erledigen“ und erledigt abgelaufene von selbst.
/// Mehrfach aufrufbar; ein Schlüssel je Frist und Enddatum verhindert Doppelte.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let schritt = h.schritt()?;
    let vorlauf = frist_vorlauf(h)?;
    let widerruf_vorlauf = widerruf_vorlauf(h)?;
    let land = bundesland(h)?;
    let mut aktuell = HashSet::new();
    for k in kaeufe(h)? {
        let widerruf_ende = k
            .fristen(&land)
            .into_iter()
            .find(|f| f.art == FristArt::Widerruf)
            .and_then(|f| f.ende)
            .unwrap_or(k.kaufdatum);
        aktuell.extend(aufgaben_fuer_kauf(
            h,
            &k,
            widerruf_ende,
            Some((heute, vorlauf, widerruf_vorlauf)),
        )?);
    }
    for a in aufgaben::offene(h)? {
        if (a.art == ART_FRIST || a.art == ART_RUECKGABE) && !aktuell.contains(&a.schluessel) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    schritt.commit()
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "besitz.…" oder "energie.…").
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    if aufgabe.art.starts_with("energie.") {
        return crate::energie::aufgabe_beantwortet(h, aufgabe, antwort);
    }
    let Some(bezug) = aufgabe.bezug.as_ref() else {
        return Ok(());
    };
    match (aufgabe.art.as_str(), bezug.art.as_str()) {
        (ART_FRIST, "kauf") => match antwort {
            Some("behalten") => {
                rueckgabe_intern(h, bezug.id, Some("behalten"), Some(&aufgabe.schluessel))?
            }
            Some("zurueck") => {
                rueckgabe_intern(h, bezug.id, Some("vorgemerkt"), Some(&aufgabe.schluessel))?
            }
            _ => {}
        },
        (ART_RUECKGABE, "kauf") => match antwort {
            Some("erledigt") => rueckgabe_intern(
                h,
                bezug.id,
                Some("zurueckgegeben"),
                Some(&aufgabe.schluessel),
            )?,
            Some("behalten") => {
                rueckgabe_intern(h, bezug.id, Some("behalten"), Some(&aufgabe.schluessel))?
            }
            _ => {}
        },
        (ART_KAUF, "dokument") => {
            if antwort == Some("anlegen") && kauf_zum_beleg(h, bezug.id)?.is_none() {
                let g = lesen::lesen(&dokument_text(h, bezug.id)?);
                let neu = kauf_aus_gelesen(h, bezug.id, &g)?;
                let id = kauf_anlegen(h, &neu, Quelle::Hand)?;
                beleg_verknuepfen(h, id, bezug.id)?;
            }
        }
        (ART_GARANTIE, "dokument") => {
            let g = lesen::lesen(&dokument_text(h, bezug.id)?);
            match antwort {
                Some("neu") => {
                    let mut neu = kauf_aus_gelesen(h, bezug.id, &g)?;
                    neu.preis = None;
                    let id = kauf_anlegen(h, &neu, Quelle::Hand)?;
                    beleg_verknuepfen(h, id, bezug.id)?;
                }
                Some(a) if a.starts_with("kauf:") => {
                    let id: i64 = a[5..]
                        .parse()
                        .map_err(|_| Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into()))?;
                    beleg_verknuepfen(h, id, bezug.id)?;
                    garantie_uebernehmen(h, id, &g)?;
                }
                _ => {}
            }
        }
        _ => {}
    }
    Ok(())
}

// ───────────────────────── Mängel melden ─────────────────────────

/// Entwurf eines Schreibens an den Händler (oder bei abgelaufener Gewährleistung an den Hersteller).
/// Nur Fakten aus den Daten, Rechte in einfachen Worten; keine Rechtsberatung. Nichts wird versendet.
pub fn maengel_schreiben(
    h: &Haushalt,
    kauf_id: i64,
    beschreibung: &str,
    heute: Tag,
) -> Ergebnis<Schreiben> {
    let k = kauf_laden(h, kauf_id)?;
    let fristen = k.fristen(&bundesland(h)?);
    let ende = |art: FristArt| fristen.iter().find(|f| f.art == art).and_then(|f| f.ende);
    let gewaehr = ende(FristArt::Gewaehrleistung);
    let beweis = ende(FristArt::Beweislastumkehr);
    let garantie = ende(FristArt::Garantie);
    let uebergabe = k.fakten().uebergabe();
    let gewaehr_laeuft = gewaehr.is_some_and(|e| e >= heute);
    let garantie_laeuft = garantie.is_some_and(|e| e >= heute);
    let mangel = match beschreibung.trim() {
        "" => "[Bitte den Mangel genau beschreiben: was, seit wann, wie oft]".to_string(),
        t => t.to_string(),
    };
    let belege = belege(h, kauf_id)?;
    let mut kauf_text = format!(
        "am {} habe ich bei Ihnen „{}“",
        datum::anzeigen(k.kaufdatum),
        k.name
    );
    if !k.seriennummer.is_empty() {
        kauf_text.push_str(&format!(" (Seriennummer {})", k.seriennummer));
    }
    if let Some(p) = k.preis {
        kauf_text.push_str(&format!(" zum Preis von {}", p.anzeigen()));
    }
    kauf_text.push_str(" gekauft.");
    if uebergabe != k.kaufdatum {
        kauf_text.push_str(&format!(
            " Die Ware wurde am {} geliefert.",
            datum::anzeigen(uebergabe)
        ));
    }
    let antwort_bis = heute + Duration::days(14);
    let (an_wen, recht) = if gewaehr_laeuft || !garantie_laeuft {
        ("Händler", "im Rahmen der gesetzlichen Gewährleistung")
    } else {
        ("Hersteller", "im Rahmen der Herstellergarantie")
    };
    let mut text = format!(
        "{kauf_text}\n\nDie Ware hat folgenden Mangel:\n{mangel}\n\n\
         Ich bitte Sie, den Mangel {recht} zu beheben – durch Reparatur oder Ersatz – und mir bis zum {} mitzuteilen, wie Sie vorgehen.",
        datum::anzeigen(antwort_bis)
    );
    if gewaehr_laeuft && beweis.is_some_and(|b| b >= heute) {
        text.push_str(
            "\n\nDer Mangel zeigt sich innerhalb von 12 Monaten nach der Übergabe. Es wird daher vermutet, dass er schon bei der Übergabe vorhanden war.",
        );
    }
    if !belege.is_empty() {
        text.push_str("\n\nEine Kopie des Kaufbelegs liegt bei.");
    }
    let mut hinweis = Vec::new();
    match (gewaehr, gewaehr_laeuft) {
        (Some(e), true) => hinweis.push(format!(
            "Gewährleistung bis {} (24 Monate ab Übergabe): Der Händler muss nachbessern oder ersetzen.",
            datum::anzeigen(e)
        )),
        (Some(e), false) => hinweis.push(format!(
            "Die Gewährleistung ist am {} abgelaufen.",
            datum::anzeigen(e)
        )),
        _ => {}
    }
    if let Some(e) = garantie
        && garantie_laeuft
    {
        hinweis.push(format!(
            "Herstellergarantie bis {}: Bedingungen und Anschrift stehen auf dem Garantieschein.",
            datum::anzeigen(e)
        ));
    }
    if !gewaehr_laeuft && !garantie_laeuft {
        hinweis.push("Gewährleistung und Garantie sind vorbei; ein Schreiben kann trotzdem um Kulanz bitten.".into());
    }
    hinweis.push(format!(
        "Kopie des Belegs beilegen, Original behalten. Dies ist keine Rechtsberatung; bei Streit hilft z. B. eine Verbraucherzentrale. Empfänger: {an_wen}."
    ));
    let empfaenger = if an_wen == "Händler" && !k.haendler.is_empty() {
        Some(format!("{}\n[Anschrift]", k.haendler))
    } else {
        None
    };
    Ok(schreiben::entwerfen(
        &format!("Mangel {}", k.name),
        empfaenger.as_deref(),
        &format!(
            "Mangel an „{}“, gekauft am {}",
            k.name,
            datum::anzeigen(k.kaufdatum)
        ),
        &text,
        &hinweis.join(" "),
        heute,
    ))
}
