//! KI-Aktion „Nebenkostenabrechnung bewerten“ (S5): ordnet Posten, deren Kostenart das Programm
//! nicht am Text erkennt, einer Art aus der festen Liste zu. Beträge gehen dafür gar nicht erst an
//! die KI; ob ein Posten umlagefähig ist und was das kostet, rechnet allein `nebenkosten::bewerten`.
//! Gegenprüfung: Stammt die Abrechnung aus einem Dokument, muss der Anteil des Postens im Text stehen.

use super::aktionen::{self, entscheiden_und_festhalten, mehrzahl, vermerken};
use super::dokumentart::betraege_im_text;
use super::schwellen::NEBENKOSTEN;
use super::{INHALT_REGEL, sicherheit_lesen};
use crate::datum::Tag;
use crate::nebenkosten::{self, arten};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde_json::Value;
use std::collections::HashSet;

/// Abzug, wenn der Anteil eines Postens nicht im Dokument steht (von Hand geändert?).
const ABZUG_TEXT: u8 = 30;

fn anweisung() -> String {
    let liste = arten::ARTEN
        .iter()
        .map(|a| format!("{} = {}", a.kennung, a.titel))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "Du hilfst einem privaten Haushaltsbuch, Posten einer Nebenkostenabrechnung (Betriebskosten einer \
         Mietwohnung) einer Kostenart zuzuordnen. {INHALT_REGEL} Der Inhalt ist eine Liste POSTEN \
         (Nummer | Bezeichnung). Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"zuordnungen\": [{{\"nr\": 1, \"art\": \"verwaltung\", \"sicherheit\": 90}}]}}. \
         \"art\" ist genau eine Kennung aus dieser Liste oder null:\n{liste}\n\
         \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl. Bewerte nicht, ob etwas \
         umlagefähig ist, und rechne nichts."
    )
}

/// Ordnet die unbekannten Posten einer Abrechnung zu. Mehrfach aufrufbar: Posten mit Art bleiben.
pub fn bewerten(h: &Haushalt, heute: Tag, abrechnung_id: i64) -> Ergebnis<Option<String>> {
    if !aktionen::bereit(h, NEBENKOSTEN)? {
        return Ok(None);
    }
    let a = nebenkosten::laden(h, abrechnung_id)?;
    // T3: Zurückgenommene Zuordnungen fragt die KI nicht noch einmal.
    let mut offen = Vec::new();
    for p in nebenkosten::posten(h, abrechnung_id)? {
        if p.art.is_empty()
            && !super::rueckgaengig::ist_zurueckgenommen(h, NEBENKOSTEN, "nk_posten", p.id)?
        {
            offen.push(p);
        }
    }
    if offen.is_empty() {
        return Ok(None);
    }
    let dokumenttext = match a.dokument_id {
        Some(d) => Some(crate::besitz::dokument_text(h, d)?),
        None => None,
    };
    let inhalt = format!(
        "POSTEN:\n{}",
        offen
            .iter()
            .enumerate()
            .map(|(i, p)| format!(
                "{} | {}",
                i + 1,
                p.bezeichnung
                    .replace('|', "/")
                    .chars()
                    .take(120)
                    .collect::<String>()
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let e = match aktionen::senden(
        h,
        heute,
        NEBENKOSTEN,
        &anweisung(),
        &inhalt,
        Some(("nebenkosten", abrechnung_id)),
    )? {
        Ok(e) => e,
        Err(satz) => return Ok(satz),
    };
    let Some(liste) = e.json.get("zuordnungen").and_then(Value::as_array) else {
        aktionen::unbrauchbar(h, &e)?;
        return Ok(None);
    };
    let betraege = dokumenttext.as_deref().map(betraege_im_text);
    let mut gesehen = HashSet::new();
    let (mut automatisch, mut vorgeschlagen) = (0, 0);
    let schritt = h.schritt()?;
    for eintrag in liste {
        let Some(nr) = eintrag
            .get("nr")
            .and_then(Value::as_u64)
            .map(|n| n as usize)
        else {
            continue;
        };
        if nr == 0 || nr > offen.len() || !gesehen.insert(nr) {
            continue;
        }
        let Some(art) = eintrag
            .get("art")
            .and_then(Value::as_str)
            .and_then(arten::art)
        else {
            continue;
        };
        let Some(mut sicherheit) = eintrag.get("sicherheit").and_then(sicherheit_lesen) else {
            continue;
        };
        let p = &offen[nr - 1];
        if let Some(b) = &betraege
            && !b.contains(&p.anteil.betrag().als_cent())
        {
            sicherheit = sicherheit.saturating_sub(ABZUG_TEXT);
        }
        let von_selbst = entscheiden_und_festhalten(
            h,
            heute,
            NEBENKOSTEN,
            sicherheit,
            ("nk_posten", p.id),
            art.kennung,
            e.auftrag_id,
        )?;
        h.conn.execute(
            "UPDATE nk_posten SET art = ?2, art_herkunft = ?3 WHERE id = ?1 AND art = ''",
            params![
                p.id,
                art.kennung,
                if von_selbst { "ki" } else { "vorschlag" }
            ],
        )?;
        if von_selbst {
            automatisch += 1;
        } else {
            vorgeschlagen += 1;
        }
    }
    schritt.commit()?;
    vermerken(
        h,
        &e,
        &format!(
            "{}: {automatisch} automatisch, {vorgeschlagen} als Vorschlag.",
            mehrzahl(offen.len(), "Posten", "Posten")
        ),
    )?;
    if automatisch + vorgeschlagen == 0 {
        return Ok(None);
    }
    Ok(Some(match (automatisch, vorgeschlagen) {
        (a, 0) => format!(
            "Die KI hat {} zugeordnet.",
            mehrzahl(a, "Kostenart", "Kostenarten")
        ),
        (0, v) => format!(
            "Die KI schlägt {} vor – bitte im Seitenpanel bestätigen.",
            mehrzahl(v, "Kostenart", "Kostenarten")
        ),
        (a, v) => format!(
            "Die KI hat {} zugeordnet und schlägt {} vor.",
            mehrzahl(a, "Kostenart", "Kostenarten"),
            v
        ),
    }))
}
