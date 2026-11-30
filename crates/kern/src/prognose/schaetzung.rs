//! Variable Ausgaben ohne Budget aus der Historie schätzen (Herkunft „geschätzt“).
//!
//! Für jede Ausgaben-Kategorie auf einem Konto, für die es dort kein Budget gibt: Durchschnitt der
//! letzten vollen Monate (Einstellung `plan.schaetzung_monate`, 0 = aus). Gezählt wird mit derselben
//! Rechnung wie beim Budget (`abgleich::budget_ist`): Ausgaben der Kategorie samt Unterkategorien auf
//! diesem Konto, ohne Buchungen, die schon einen festen Planposten erfüllen.
//! Ein einzelner Monat ist kein Muster: Es braucht mindestens [`SCHAETZUNG_MINDESTENS_MONATE`] volle Monate.

use super::SCHAETZUNG_MINDESTENS_MONATE;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::Cent;
use crate::plan::abgleich;
use crate::plan::kalender::Monat;
use crate::plan::{Art, NeuerPlanposten, Planposten, Richtung};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;

/// Geschätzte Posten (Nummern −1, −2, …). Sie laufen in der Vorschau wie ein Budget:
/// im laufenden Monat nur der Rest, verteilt auf die übrigen Tage.
pub fn aus_historie(h: &Haushalt, heute: Tag, posten: &[Planposten]) -> Ergebnis<Vec<Planposten>> {
    let monate = einstellungen::lesen(h, "plan.schaetzung_monate")?
        .trim()
        .parse::<i32>()
        .unwrap_or(3)
        .clamp(0, 24);
    if monate == 0 {
        return Ok(Vec::new());
    }
    let laufend = Monat::von(heute);
    let von = laufend.plus(-monate);
    // Konto und Hauptkategorie mit Ausgaben im Zeitraum; Umbuchungen zählen nicht.
    let mut stmt = h.conn.prepare(
        "SELECT DISTINCT u.konto_id, COALESCE(k.eltern_id, k.id), c.anfangsdatum
         FROM umsatz u
         JOIN kategorie k ON k.id = u.kategorie_id
         JOIN konto c ON c.id = u.konto_id
         WHERE c.aktiv = 1 AND u.betrag_cent < 0 AND u.gegenbuchung_id IS NULL
           AND k.richtung = 'ausgabe' AND u.datum BETWEEN ?1 AND ?2
         ORDER BY 1, 2",
    )?;
    let paare: Vec<(i64, i64, String)> = stmt
        .query_map(
            params![
                datum::iso(von.erster()),
                datum::iso(laufend.plus(-1).letzter())
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?
        .collect::<Result<_, _>>()?;
    let mut liste = Vec::new();
    for (konto_id, kategorie_id, anfang) in paare {
        let (name, eltern): (String, Vec<i64>) = {
            let name: String = h.conn.query_row(
                "SELECT name FROM kategorie WHERE id = ?1",
                params![kategorie_id],
                |r| r.get(0),
            )?;
            let mut stmt = h
                .conn
                .prepare("SELECT id FROM kategorie WHERE id = ?1 OR eltern_id = ?1")?;
            let familie = stmt
                .query_map(params![kategorie_id], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            (name, familie)
        };
        // Gibt es auf dem Konto schon ein Budget für die Kategorie (oder eine ihrer Unterkategorien)? Dann gilt das Budget.
        let budget_da = posten.iter().any(|p| {
            p.art == Art::Budget
                && p.konto_id == konto_id
                && p.kategorie_id.is_some_and(|k| eltern.contains(&k))
        });
        if budget_da {
            continue;
        }
        let nummer = -(liste.len() as i64 + 1);
        let mut geschaetzt = Planposten {
            id: nummer,
            angaben: NeuerPlanposten {
                art: Art::Budget,
                kategorie_id: Some(kategorie_id),
                ..NeuerPlanposten::monatlich(
                    &name,
                    konto_id,
                    Richtung::Ausgabe,
                    Cent::NULL,
                    31,
                    laufend.erster(),
                )
            },
            herkunft: "geschaetzt".into(),
            aenderungen: Vec::new(),
            ausnahmen: Vec::new(),
        };
        // Nur volle Monate: Das Konto muss am Monatsersten schon geführt worden sein.
        let anfang = datum::lesen(&anfang).unwrap_or(Tag::MIN);
        let mut summe = Cent::NULL;
        let mut anzahl = 0usize;
        for n in 1..=monate {
            let monat = laufend.plus(-n);
            if monat.erster() < anfang {
                break;
            }
            summe += abgleich::budget_ist(h, &geschaetzt, monat)?.ist;
            anzahl += 1;
        }
        if anzahl < SCHAETZUNG_MINDESTENS_MONATE {
            continue;
        }
        let schnitt = Cent::new(summe.als_cent() / anzahl as i64);
        if schnitt <= Cent::NULL {
            continue;
        }
        geschaetzt.angaben.betrag = schnitt;
        geschaetzt.angaben.name = format!("{name} (Schnitt aus {anzahl} Monaten)");
        liste.push(geschaetzt);
    }
    Ok(liste)
}
