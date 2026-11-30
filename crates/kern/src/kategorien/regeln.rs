//! Regeln: „Wenn Text/Gegenpartei/IBAN …, dann Kategorie“.
//!
//! Angewendet werden Regeln nur auf Umsätze ohne Kategorie oder mit automatischer Kategorie
//! (Regel, aus Export übernommen, Vorschlag). Von Hand Gesetztes und erkannte Umbuchungen bleiben.

use super::{Herkunft, Umsatz, enthaelt_woerter, kategorie_schreiben, normal, sicher};
use crate::auszug::iban_normal;
use crate::datei::Quelle;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::HashMap;
use time::OffsetDateTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegelArt {
    /// Text (Gegenpartei und Verwendungszweck) enthält das Stichwort.
    Stichwort,
    /// Die Gegenpartei enthält diese Wörter (z. B. „Elektro Brandt“ passt auf „Elektro Brandt GmbH“).
    Gegenpartei,
    /// IBAN der Gegenseite ist genau diese.
    Iban,
}

impl RegelArt {
    pub fn als_text(self) -> &'static str {
        match self {
            RegelArt::Stichwort => "stichwort",
            RegelArt::Gegenpartei => "gegenpartei",
            RegelArt::Iban => "iban",
        }
    }

    pub fn aus_text(text: &str) -> Option<RegelArt> {
        Some(match text {
            "stichwort" => RegelArt::Stichwort,
            "gegenpartei" => RegelArt::Gegenpartei,
            "iban" => RegelArt::Iban,
            _ => return None,
        })
    }

    /// Für Menschen: „Text enthält“, „Gegenpartei ist“, „IBAN der Gegenseite“.
    pub fn anzeige(self) -> &'static str {
        match self {
            RegelArt::Stichwort => "Text enthält",
            RegelArt::Gegenpartei => "Gegenpartei ist",
            RegelArt::Iban => "IBAN der Gegenseite",
        }
    }

    /// Bei gleichem Vorrang gewinnt die genauere Art.
    fn genauigkeit(self) -> u8 {
        match self {
            RegelArt::Iban => 3,
            RegelArt::Gegenpartei => 2,
            RegelArt::Stichwort => 1,
        }
    }

    pub const ALLE: [RegelArt; 3] = [RegelArt::Gegenpartei, RegelArt::Stichwort, RegelArt::Iban];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegelHerkunft {
    Hand,
    /// Aus „künftig immer so“ beim Korrigieren.
    Korrektur,
    /// Aus einem angenommenen Regelvorschlag.
    Vorschlag,
    Beispiel,
}

impl RegelHerkunft {
    fn als_text(self) -> &'static str {
        match self {
            RegelHerkunft::Hand => "hand",
            RegelHerkunft::Korrektur => "korrektur",
            RegelHerkunft::Vorschlag => "vorschlag",
            RegelHerkunft::Beispiel => "beispiel",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regel {
    pub id: i64,
    pub art: RegelArt,
    pub muster: String,
    pub kategorie_id: i64,
    pub vorrang: i64,
    pub aktiv: bool,
    /// Wie die Regel entstand (für Menschen).
    pub herkunft_text: String,
}

pub struct NeueRegel<'a> {
    pub art: RegelArt,
    pub muster: &'a str,
    pub kategorie_id: i64,
    pub vorrang: i64,
}

pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Regel>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, art, muster, kategorie_id, vorrang, aktiv, herkunft FROM regel ORDER BY id",
    )?;
    let liste = stmt
        .query_map([], |r| {
            let art: String = r.get(1)?;
            let herkunft: String = r.get(6)?;
            Ok(Regel {
                id: r.get(0)?,
                art: RegelArt::aus_text(&art).unwrap_or(RegelArt::Stichwort),
                muster: r.get(2)?,
                kategorie_id: r.get(3)?,
                vorrang: r.get(4)?,
                aktiv: r.get(5)?,
                herkunft_text: match herkunft.as_str() {
                    "korrektur" => "aus einer Korrektur („künftig immer so“)",
                    "vorschlag" => "aus einem Regelvorschlag",
                    "beispiel" => "Beispiel",
                    _ => "von Hand angelegt",
                }
                .into(),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

pub fn finden(h: &Haushalt, id: i64) -> Ergebnis<Regel> {
    alle(h)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diese Regel gibt es nicht mehr.".into()))
}

/// Wie viele Umsätze jede Regel gerade zugeordnet hat.
pub fn treffer(h: &Haushalt) -> Ergebnis<HashMap<i64, i64>> {
    let mut stmt = h.conn.prepare(
        "SELECT regel_id, COUNT(*) FROM umsatz WHERE regel_id IS NOT NULL GROUP BY regel_id",
    )?;
    let karte = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(karte)
}

fn muster_pruefen(n: &NeueRegel) -> Ergebnis<String> {
    let muster = n.muster.trim();
    let geprueft = match n.art {
        RegelArt::Iban => iban_normal(muster),
        _ => normal(muster),
    };
    if geprueft.chars().count() < 2 {
        return Err(Fehler::Ungueltig(match n.art {
            RegelArt::Iban => "Bitte die IBAN der Gegenseite eintragen.".into(),
            _ => "Bitte ein Wort mit mindestens zwei Zeichen eintragen.".into(),
        }));
    }
    if n.art == RegelArt::Iban && !geprueft.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(Fehler::Ungueltig(
            "Eine IBAN besteht nur aus Buchstaben und Ziffern.".into(),
        ));
    }
    Ok(match n.art {
        RegelArt::Iban => geprueft,
        _ => muster.to_string(),
    })
}

fn kategorie_pruefen(h: &Haushalt, kategorie_id: i64) -> Ergebnis<super::Kategorie> {
    let k = super::finden(h, kategorie_id)?;
    if !k.aktiv {
        return Err(Fehler::Ungueltig(format!(
            "Die Kategorie „{}“ ist ausgeblendet.",
            k.pfad
        )));
    }
    Ok(k)
}

/// Legt eine Regel an und wendet sie gleich auf vorhandene Umsätze an (außer von Hand zugeordnete).
pub fn anlegen(h: &Haushalt, n: &NeueRegel, herkunft: RegelHerkunft) -> Ergebnis<i64> {
    h.schreibbar()?;
    let muster = muster_pruefen(n)?;
    let k = kategorie_pruefen(h, n.kategorie_id)?;
    sicher(h, || {
        h.conn.execute(
            "INSERT INTO regel(art, muster, kategorie_id, vorrang, herkunft, erstellt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                n.art.als_text(),
                muster,
                n.kategorie_id,
                n.vorrang,
                herkunft.als_text(),
                zeit_schreiben(OffsetDateTime::now_utc())
            ],
        )?;
        let id = h.conn.last_insert_rowid();
        h.protokollieren(
            Quelle::Hand,
            "regel",
            &format!("Regel „{} {muster}“ → {} angelegt", n.art.anzeige(), k.pfad),
        )?;
        auf_alle_anwenden(h)?;
        Ok(id)
    })
}

pub fn aendern(h: &Haushalt, id: i64, n: &NeueRegel) -> Ergebnis<()> {
    h.schreibbar()?;
    finden(h, id)?;
    let muster = muster_pruefen(n)?;
    let k = kategorie_pruefen(h, n.kategorie_id)?;
    sicher(h, || {
        h.conn.execute(
            "UPDATE regel SET art = ?2, muster = ?3, kategorie_id = ?4, vorrang = ?5 WHERE id = ?1",
            params![id, n.art.als_text(), muster, n.kategorie_id, n.vorrang],
        )?;
        h.protokollieren(
            Quelle::Hand,
            "regel",
            &format!("Regel „{} {muster}“ → {} geändert", n.art.anzeige(), k.pfad),
        )?;
        auf_alle_anwenden(h)?;
        Ok(())
    })
}

/// Löscht eine Regel. Schon zugeordnete Umsätze behalten ihre Kategorie.
pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let r = finden(h, id)?;
    sicher(h, || {
        h.conn.execute(
            "UPDATE umsatz SET regel_id = NULL WHERE regel_id = ?1",
            params![id],
        )?;
        h.conn
            .execute("DELETE FROM regel WHERE id = ?1", params![id])?;
        h.protokollieren(
            Quelle::Hand,
            "regel",
            &format!("Regel „{} {}“ gelöscht", r.art.anzeige(), r.muster),
        )?;
        Ok(())
    })
}

/// Passt die Regel auf den Umsatz?
pub(crate) fn passt(r: &Regel, u: &Umsatz) -> bool {
    match r.art {
        RegelArt::Stichwort => enthaelt_woerter_oder_teil(
            &normal(&format!("{} {}", u.gegenpartei, u.zweck)),
            &normal(&r.muster),
        ),
        RegelArt::Gegenpartei => enthaelt_woerter(&normal(&u.gegenpartei), &normal(&r.muster)),
        RegelArt::Iban => u
            .gegen_iban
            .as_deref()
            .is_some_and(|i| iban_normal(i) == iban_normal(&r.muster)),
    }
}

/// Stichwörter dürfen auch Teil eines Wortes sein („REWE“ passt auf „REWE-Markt“ und „REWEMARKT“).
fn enthaelt_woerter_oder_teil(text: &str, muster: &str) -> bool {
    !muster.is_empty() && text.contains(muster)
}

fn rangfolge(liste: &mut [Regel]) {
    liste.sort_by_key(|r| {
        (
            Reverse(r.vorrang),
            Reverse(r.art.genauigkeit()),
            Reverse(normal(&r.muster).len()),
            r.id,
        )
    });
}

fn aktive_in_rangfolge(h: &Haushalt) -> Ergebnis<Vec<Regel>> {
    let mut liste: Vec<Regel> = alle(h)?.into_iter().filter(|r| r.aktiv).collect();
    rangfolge(&mut liste);
    Ok(liste)
}

/// Die Regel, die für diesen Umsatz gewinnt.
pub(crate) fn passende(h: &Haushalt, u: &Umsatz) -> Ergebnis<Option<Regel>> {
    Ok(aktive_in_rangfolge(h)?.into_iter().find(|r| passt(r, u)))
}

fn anwenden_auf(h: &Haushalt, liste: Vec<Umsatz>) -> Ergebnis<usize> {
    let regeln = aktive_in_rangfolge(h)?;
    let mut geaendert = 0;
    for u in liste {
        if u.aufgeteilt || !Herkunft::regel_darf_ersetzen(u.herkunft) {
            continue;
        }
        match regeln.iter().find(|r| passt(r, &u)) {
            Some(r) => {
                if u.regel_id != Some(r.id) || u.kategorie_id != Some(r.kategorie_id) {
                    kategorie_schreiben(
                        h,
                        u.id,
                        Some(r.kategorie_id),
                        Some(Herkunft::Regel),
                        Some(r.id),
                    )?;
                    geaendert += 1;
                }
            }
            // Die Regel passt nicht mehr (geändert): Zuordnung zurücknehmen.
            None if u.herkunft == Some(Herkunft::Regel) && u.regel_id.is_some() => {
                kategorie_schreiben(h, u.id, None, None, None)?;
                geaendert += 1;
            }
            None => {}
        }
    }
    Ok(geaendert)
}

/// Regeln auf diese Umsätze anwenden. Rückgabe: Anzahl geänderter Umsätze.
pub(crate) fn anwenden(h: &Haushalt, ids: &[i64]) -> Ergebnis<usize> {
    let liste = super::umsaetze_mit_ids(h, ids)?;
    anwenden_auf(h, liste)
}

/// Regeln auf alle Umsätze anwenden (nach dem Anlegen oder Ändern einer Regel).
pub fn auf_alle_anwenden(h: &Haushalt) -> Ergebnis<usize> {
    h.schreibbar()?;
    let liste = super::umsaetze(
        h,
        "u.gegenbuchung_id IS NULL AND COALESCE(u.kategorie_herkunft, '') NOT IN ('hand', 'automatik')",
        &[],
    )?;
    let n = anwenden_auf(h, liste)?;
    super::ohne_kategorie_melden(h)?;
    Ok(n)
}

/// „Künftig immer so“: Regel für die Gegenpartei dieses Umsatzes anlegen oder umstellen.
pub(crate) fn aus_korrektur(h: &Haushalt, u: &Umsatz, kategorie_id: i64) -> Ergebnis<i64> {
    let gp = u.gegenpartei.trim();
    if normal(gp).is_empty() {
        return Err(Fehler::Ungueltig(
            "Diese Buchung hat keine Gegenpartei. Eine Regel mit Stichwort lässt sich unter Einstellungen › Kategorien und Regeln anlegen."
                .into(),
        ));
    }
    let vorhanden = alle(h)?
        .into_iter()
        .find(|r| r.art == RegelArt::Gegenpartei && normal(&r.muster) == normal(gp));
    let neu = NeueRegel {
        art: RegelArt::Gegenpartei,
        muster: gp,
        kategorie_id,
        vorrang: 0,
    };
    match vorhanden {
        Some(r) => {
            aendern(
                h,
                r.id,
                &NeueRegel {
                    vorrang: r.vorrang,
                    ..neu
                },
            )?;
            Ok(r.id)
        }
        None => anlegen(h, &neu, RegelHerkunft::Korrektur),
    }
}
