//! Einen Umsatz auf mehrere Kategorien und Personen aufteilen, centgenau (Abnahmefall 7).
//! Ein aufgeteilter Umsatz zählt in Summen nur über seine Teile.

use super::{Herkunft, kategorie_schreiben, sicher};
use crate::datei::Quelle;
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;

/// Ein Teil, wie er eingegeben wird. Der Betrag ist ohne Vorzeichen; das Vorzeichen kommt vom Umsatz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeilEingabe {
    pub betrag: Cent,
    pub kategorie_id: Option<i64>,
    pub person_id: Option<i64>,
    pub notiz: String,
}

/// Ein Teil in Prozent (ganze Zahlen, zusammen 100).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProzentEingabe {
    pub prozent: u64,
    pub kategorie_id: Option<i64>,
    pub person_id: Option<i64>,
    pub notiz: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teil {
    pub id: i64,
    /// Mit Vorzeichen wie der Umsatz.
    pub betrag: Cent,
    pub kategorie_id: Option<i64>,
    pub person_id: Option<i64>,
    pub notiz: String,
}

pub fn teile(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Vec<Teil>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, betrag_cent, kategorie_id, person_id, notiz FROM umsatz_teil
         WHERE umsatz_id = ?1 ORDER BY sortierung, id",
    )?;
    let liste = stmt
        .query_map(params![umsatz_id], |r| {
            Ok(Teil {
                id: r.get(0)?,
                betrag: Cent::new(r.get(1)?),
                kategorie_id: r.get(2)?,
                person_id: r.get(3)?,
                notiz: r.get(4)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn pruefen_und_schreiben(h: &Haushalt, umsatz_id: i64, teile: &[TeilEingabe]) -> Ergebnis<()> {
    h.schreibbar()?;
    let u = super::umsatz(h, umsatz_id)?;
    if u.gegenbuchung_id.is_some() {
        return Err(Fehler::Ungueltig(
            "Eine Umbuchung lässt sich nicht aufteilen. Bitte zuerst das Paar lösen.".into(),
        ));
    }
    if teile.len() < 2 {
        return Err(Fehler::Ungueltig(
            "Zum Aufteilen braucht es mindestens zwei Teile.".into(),
        ));
    }
    if teile
        .iter()
        .any(|t| t.betrag.ist_negativ() || t.betrag == Cent::NULL)
    {
        return Err(Fehler::Ungueltig(
            "Jeder Teil braucht einen Betrag über 0,00 €.".into(),
        ));
    }
    for t in teile {
        if let Some(k) = t.kategorie_id {
            super::finden(h, k)?;
        }
        if let Some(p) = t.person_id {
            let da: bool = h.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM person WHERE id = ?1)",
                params![p],
                |r| r.get(0),
            )?;
            if !da {
                return Err(Fehler::Ungueltig("Diese Person gibt es nicht.".into()));
            }
        }
    }
    let summe: Cent = teile.iter().map(|t| t.betrag).sum();
    let ziel = u.betrag.betrag();
    if summe != ziel {
        let differenz = ziel - summe;
        return Err(Fehler::Ungueltig(if differenz.ist_negativ() {
            format!(
                "Die Teile ergeben {summe}, die Buchung hat {ziel}. Das sind {} zu viel.",
                differenz.betrag()
            )
        } else {
            format!("Die Teile ergeben {summe}, die Buchung hat {ziel}. Es fehlen {differenz}.")
        }));
    }
    let vorzeichen = if u.betrag.ist_negativ() { -1 } else { 1 };
    sicher(h, || {
        h.conn.execute(
            "DELETE FROM umsatz_teil WHERE umsatz_id = ?1",
            params![umsatz_id],
        )?;
        for (i, t) in teile.iter().enumerate() {
            h.conn.execute(
                "INSERT INTO umsatz_teil(umsatz_id, betrag_cent, kategorie_id, person_id, notiz, sortierung)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    umsatz_id,
                    vorzeichen * t.betrag.als_cent(),
                    t.kategorie_id,
                    t.person_id,
                    t.notiz.trim(),
                    i as i64
                ],
            )?;
        }
        // Schritt 8 · S: Schlagwörter an Teilen, die es nicht mehr gibt, fallen weg.
        h.conn.execute(
            "DELETE FROM umsatz_schlagwort WHERE umsatz_id = ?1 AND teil > ?2",
            params![umsatz_id, teile.len() as i64],
        )?;
        // Die Kategorie steht jetzt an den Teilen; am Umsatz selbst bleibt keine.
        kategorie_schreiben(h, umsatz_id, None, Some(Herkunft::Hand), None)?;
        h.protokollieren(
            Quelle::Hand,
            "aufteilen",
            &format!("Buchung {umsatz_id} in {} Teile aufgeteilt", teile.len()),
        )?;
        super::ohne_kategorie_melden(h)
    })
}

/// Aufteilen nach Beträgen. Die Teile müssen den Umsatz centgenau ergeben.
pub fn aufteilen(h: &Haushalt, umsatz_id: i64, teile: &[TeilEingabe]) -> Ergebnis<()> {
    pruefen_und_schreiben(h, umsatz_id, teile)
}

/// Aufteilen nach Prozent (zusammen 100). Rest-Cent verteilt `Cent::aufteilen`.
pub fn aufteilen_prozent(h: &Haushalt, umsatz_id: i64, teile: &[ProzentEingabe]) -> Ergebnis<()> {
    let summe: u64 = teile.iter().map(|t| t.prozent).sum();
    if summe != 100 {
        return Err(Fehler::Ungueltig(format!(
            "Die Prozente ergeben {summe} %, nicht 100 %."
        )));
    }
    let u = super::umsatz(h, umsatz_id)?;
    let anteile: Vec<u64> = teile.iter().map(|t| t.prozent).collect();
    let betraege = u.betrag.betrag().aufteilen(&anteile);
    let eingaben: Vec<TeilEingabe> = teile
        .iter()
        .zip(betraege)
        .map(|(t, betrag)| TeilEingabe {
            betrag,
            kategorie_id: t.kategorie_id,
            person_id: t.person_id,
            notiz: t.notiz.clone(),
        })
        .collect();
    pruefen_und_schreiben(h, umsatz_id, &eingaben)
}

/// Aufteilung aufheben. Danach hat der Umsatz wieder eine eigene Kategorie (über Regeln oder von Hand).
pub fn aufheben(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    super::umsatz(h, umsatz_id)?;
    sicher(h, || {
        h.conn.execute(
            "DELETE FROM umsatz_teil WHERE umsatz_id = ?1",
            params![umsatz_id],
        )?;
        // Schritt 8 · S: Ohne Teile gibt es keine Schlagwörter an Teilen mehr.
        h.conn.execute(
            "DELETE FROM umsatz_schlagwort WHERE umsatz_id = ?1 AND teil > 0",
            params![umsatz_id],
        )?;
        kategorie_schreiben(h, umsatz_id, None, None, None)?;
        super::regeln::anwenden(h, &[umsatz_id])?;
        h.protokollieren(
            Quelle::Hand,
            "aufteilen",
            &format!("Aufteilung von Buchung {umsatz_id} aufgehoben"),
        )?;
        super::ohne_kategorie_melden(h)
    })
}
