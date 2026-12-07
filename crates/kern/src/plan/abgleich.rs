//! Plan ↔ Ist: Gebuchte Zahlungen erfüllen Termine von Planposten – ganz oder teilweise.
//!
//! Regeln der Automatik (feste Posten):
//! - gleiches Konto und gleiche Richtung (bei Umbuchungen je Seite: Abgang und Zugang),
//! - Datum höchstens [`TAGE_TOLERANZ`] Tage vom Termin entfernt,
//! - Betrag höchstens [`BETRAG_TOLERANZ_PROZENT`] % vom Planbetrag (oder vom offenen Rest) entfernt;
//!   passt der Erkennungstext des Postens, zählt auch eine Teilzahlung oder ein geänderter Preis,
//! - Erkennungstext bzw. Kategorie dürfen nicht widersprechen,
//! - eine Buchung erfüllt höchstens einen Termin.
//!
//! Budgets brauchen keine Zuordnung: Sie zählen die Ausgaben ihrer Kategorie auf ihrem Konto,
//! soweit diese nicht schon einen festen Posten erfüllen.

use super::kalender::Monat;
use super::termine::{self, Termin};
use super::{Art, Planposten, Richtung, alle_posten, posten_laden};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use std::collections::HashMap;
use time::Duration;

/// So viele Tage darf eine Zahlung vor oder nach dem Termin liegen.
pub const TAGE_TOLERANZ: i64 = 7;
/// So viel Prozent darf der Betrag vom Plan abweichen, damit der Termin als erledigt gilt.
pub const BETRAG_TOLERANZ_PROZENT: i64 = 10;
/// Passt der Erkennungstext, darf der Betrag bis zu so viel Prozent des Plans betragen.
pub const BETRAG_HOECHSTENS_PROZENT: i64 = 150;

/// Seite einer Umbuchung. Alle anderen Posten haben nur die Seite `Quelle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seite {
    Quelle,
    Ziel,
}

impl Seite {
    pub fn als_text(self) -> &'static str {
        match self {
            Seite::Quelle => "quelle",
            Seite::Ziel => "ziel",
        }
    }
}

/// Was zu einem Termin schon gebucht ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IstStand {
    /// Summe der zugeordneten Zahlungen, positiv in Richtung des Postens.
    pub ist: Cent,
    /// Eine Zahlung hat den Termin abgeschlossen (auch bei kleiner Abweichung).
    pub abschliessend: bool,
    pub anzahl: usize,
}

impl IstStand {
    pub fn erledigt(self, plan: Cent) -> bool {
        self.abschliessend || (self.anzahl > 0 && self.ist >= plan)
    }

    /// Was vom Plan noch offen ist. Nach einer Teilzahlung nur der Rest.
    pub fn offen(self, plan: Cent) -> Cent {
        if self.erledigt(plan) || self.ist >= plan {
            Cent::NULL
        } else {
            plan - self.ist
        }
    }
}

/// Alle Zuordnungen auf einmal geladen: (Posten, Monat, Seite) → Ist.
#[derive(Default)]
pub struct Erfuellungen(HashMap<(i64, Monat, Seite), IstStand>);

impl Erfuellungen {
    pub fn laden(h: &Haushalt) -> Ergebnis<Erfuellungen> {
        let mut stmt = h.conn.prepare(
            "SELECT e.planposten_id, e.monat, e.seite, e.abschliessend,
                    CASE WHEN e.seite = 'ziel' OR p.richtung = 'einnahme' THEN u.betrag_cent ELSE -u.betrag_cent END
             FROM plan_erfuellung e
             JOIN umsatz u ON u.id = e.umsatz_id
             JOIN planposten p ON p.id = e.planposten_id",
        )?;
        let zeilen = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;
        let mut alle = Erfuellungen::default();
        for z in zeilen {
            let (posten, monat, seite, abschliessend, betrag) = z?;
            let Some(monat) = Monat::lesen(&monat) else {
                continue;
            };
            let seite = if seite == "ziel" {
                Seite::Ziel
            } else {
                Seite::Quelle
            };
            alle.merken(posten, monat, seite, Cent::new(betrag), abschliessend);
        }
        Ok(alle)
    }

    fn merken(
        &mut self,
        posten: i64,
        monat: Monat,
        seite: Seite,
        betrag: Cent,
        abschliessend: bool,
    ) {
        let stand = self.0.entry((posten, monat, seite)).or_default();
        stand.ist += betrag;
        stand.abschliessend |= abschliessend;
        stand.anzahl += 1;
    }

    pub fn stand(&self, posten: i64, monat: Monat, seite: Seite) -> IstStand {
        self.0
            .get(&(posten, monat, seite))
            .copied()
            .unwrap_or_default()
    }

    /// Für das Monatsblatt: die Seite einer Umbuchung, auf der schon mehr gebucht ist.
    pub fn stand_fuer_blatt(&self, p: &Planposten, monat: Monat) -> IstStand {
        let quelle = self.stand(p.id, monat, Seite::Quelle);
        if p.richtung != Richtung::Umbuchung {
            return quelle;
        }
        let ziel = self.stand(p.id, monat, Seite::Ziel);
        if ziel.ist > quelle.ist { ziel } else { quelle }
    }
}

/// Eine Buchung, soweit der Abgleich sie braucht.
#[derive(Clone, Debug)]
pub struct Buchung {
    pub id: i64,
    pub konto_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    pub kategorie_id: Option<i64>,
    /// Kategorie als Text, solange die Buchung noch keine `kategorie_id` hat.
    pub kategorie_text: Option<String>,
    /// Umbuchung zwischen eigenen Konten (Paar oder Kategorie „Umbuchung“).
    pub umbuchung: bool,
}

const BUCHUNG_SPALTEN: &str =
    "u.id, u.konto_id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck,
     u.kategorie_id, u.kategorie,
     u.gegenbuchung_id IS NOT NULL OR EXISTS(SELECT 1 FROM kategorie uk
        WHERE uk.id = u.kategorie_id AND uk.kennung = 'umbuchung')";

fn buchung_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Buchung> {
    let tag: String = r.get(2)?;
    Ok(Buchung {
        id: r.get(0)?,
        konto_id: r.get(1)?,
        datum: datum::lesen(&tag).unwrap_or(Tag::MIN),
        betrag: Cent::new(r.get(3)?),
        gegenpartei: r.get(4)?,
        zweck: r.get(5)?,
        kategorie_id: r.get(6)?,
        kategorie_text: r
            .get::<_, Option<String>>(7)?
            .filter(|t| !t.trim().is_empty()),
        umbuchung: r.get(8)?,
    })
}

/// Kategorien mit Name und Oberkategorie, um Unterkategorien und alte Textkategorien zu erkennen.
struct Kategorien(HashMap<i64, (String, Option<i64>)>);

impl Kategorien {
    fn laden(h: &Haushalt) -> Ergebnis<Kategorien> {
        let mut stmt = h
            .conn
            .prepare("SELECT id, name, eltern_id FROM kategorie")?;
        let zeilen = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?))))?;
        Ok(Kategorien(zeilen.collect::<Result<_, _>>()?))
    }

    /// Gehört die Buchung zur Kategorie (oder einer ihrer Unterkategorien)?
    fn passt(&self, b: &Buchung, kategorie: i64) -> bool {
        match b.kategorie_id {
            Some(id) => id == kategorie || self.0.get(&id).and_then(|k| k.1) == Some(kategorie),
            None => match (&b.kategorie_text, self.0.get(&kategorie)) {
                (Some(text), Some((name, _))) => text.trim().to_lowercase() == name.to_lowercase(),
                _ => false,
            },
        }
    }
}

fn hat_kategorie(b: &Buchung) -> bool {
    b.kategorie_id.is_some() || b.kategorie_text.is_some()
}

fn konto_namen(h: &Haushalt) -> Ergebnis<HashMap<i64, String>> {
    let mut stmt = h.conn.prepare("SELECT id, name FROM konto")?;
    let zeilen = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(zeilen.collect::<Result<_, _>>()?)
}

struct Treffer {
    posten_id: i64,
    monat: Monat,
    seite: Seite,
    abschliessend: bool,
    /// Kleiner ist besser: (Abstand in Tagen, Abstand zum Planbetrag in Cent).
    guete: (i64, i64),
}

/// Liegt `betrag` höchstens `prozent` % von `soll` entfernt?
fn nahe(betrag: Cent, soll: Cent, prozent: i64) -> bool {
    let abstand = (betrag.als_cent() - soll.als_cent()).abs();
    abstand * 100 <= soll.als_cent() * prozent
}

/// Prüft eine Buchung gegen einen Termin. `stand` ist, was dem Termin schon zugeordnet ist.
fn pruefe(
    p: &Planposten,
    t: &Termin,
    seite: Seite,
    stand: IstStand,
    b: &Buchung,
    kategorien: &Kategorien,
    namen: &HashMap<i64, String>,
) -> Option<Treffer> {
    if t.entfaellt || t.betrag == Cent::NULL || stand.erledigt(t.betrag) {
        return None;
    }
    let tage = (b.datum - t.datum).whole_days().abs();
    if tage > TAGE_TOLERANZ {
        return None;
    }
    // Erkennungstext und Kategorie dürfen nicht widersprechen.
    let text = format!("{} {}", b.gegenpartei, b.zweck).to_lowercase();
    let suchtext = p.suchtext.trim().to_lowercase();
    let text_passt = !suchtext.is_empty() && text.contains(&suchtext);
    let anderes_konto = match seite {
        Seite::Quelle => p.gegenkonto_id,
        Seite::Ziel => Some(p.konto_id),
    };
    let konto_passt = p.richtung == Richtung::Umbuchung
        && anderes_konto
            .and_then(|id| namen.get(&id))
            .is_some_and(|name| b.gegenpartei.to_lowercase().contains(&name.to_lowercase()));
    let erkannt = text_passt || konto_passt;
    if !suchtext.is_empty() && !erkannt {
        return None;
    }
    // Eine geplante Umbuchung erfüllt nur eine Umbuchung (oder eine Buchung, die am Text bzw. am
    // Namen des anderen Kontos erkennbar dazugehört) – nie eine fremde Zahlung mit gleichem Betrag.
    if p.richtung == Richtung::Umbuchung && !b.umbuchung && !erkannt {
        return None;
    }
    // Umgekehrt erfüllt eine Umbuchung keinen Einnahmen- oder Ausgabenposten, es sei denn, sein
    // Erkennungstext oder seine Kategorie (z. B. „Umbuchung“ für ein Depot) nennt sie ausdrücklich.
    if p.richtung != Richtung::Umbuchung
        && b.umbuchung
        && !text_passt
        && !p.kategorie_id.is_some_and(|k| kategorien.passt(b, k))
    {
        return None;
    }
    if suchtext.is_empty()
        && p.richtung != Richtung::Umbuchung
        && let Some(kategorie) = p.kategorie_id
        && hat_kategorie(b)
        && !kategorien.passt(b, kategorie)
    {
        return None;
    }
    // Betrag: nahe am Plan oder am offenen Rest → Termin erledigt. Sonst nur mit Erkennungstext.
    let betrag = b.betrag.betrag();
    let rest = stand.offen(t.betrag);
    let abschliessend = if nahe(betrag, t.betrag, BETRAG_TOLERANZ_PROZENT)
        || nahe(betrag, rest, BETRAG_TOLERANZ_PROZENT)
    {
        true
    } else if erkannt && betrag.als_cent() * 100 <= t.betrag.als_cent() * BETRAG_HOECHSTENS_PROZENT
    {
        let summe = stand.ist + betrag;
        summe.als_cent() * 100 >= t.betrag.als_cent() * (100 - BETRAG_TOLERANZ_PROZENT)
    } else {
        return None;
    };
    Some(Treffer {
        posten_id: p.id,
        monat: t.monat,
        seite,
        abschliessend,
        guete: (tage, (betrag.als_cent() - t.betrag.als_cent()).abs()),
    })
}

/// Auf welcher Seite des Postens könnte die Buchung stehen (Konto und Vorzeichen)?
fn moegliche_seite(p: &Planposten, b: &Buchung) -> Option<Seite> {
    let eingang = !b.betrag.ist_negativ();
    if b.konto_id == p.konto_id && eingang == (p.richtung == Richtung::Einnahme) {
        return Some(Seite::Quelle);
    }
    if p.richtung == Richtung::Umbuchung && p.gegenkonto_id == Some(b.konto_id) && eingang {
        return Some(Seite::Ziel);
    }
    None
}

fn eintragen(h: &Haushalt, umsatz: i64, t: &Treffer, von_hand: bool) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO plan_erfuellung(umsatz_id, planposten_id, monat, seite, abschliessend, von_hand)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(umsatz_id) DO UPDATE SET planposten_id = excluded.planposten_id, monat = excluded.monat,
            seite = excluded.seite, abschliessend = excluded.abschliessend, von_hand = excluded.von_hand",
        params![
            umsatz,
            t.posten_id,
            t.monat.text(),
            t.seite.als_text(),
            t.abschliessend,
            von_hand
        ],
    )?;
    Ok(())
}

/// Ordnet Buchungen ohne Zuordnung passenden Terminen zu. `nur` beschränkt auf diese Umsätze.
/// Gibt zurück, wie viele Buchungen einen Termin gefunden haben.
pub fn abgleichen(h: &Haushalt, nur: Option<&[i64]>) -> Ergebnis<usize> {
    h.schreibbar()?;
    let posten: Vec<Planposten> = alle_posten(h)?
        .into_iter()
        .filter(|p| p.art == Art::Fest)
        .collect();
    if posten.is_empty() {
        return Ok(0);
    }
    let auswahl = match nur {
        Some([]) => return Ok(0),
        Some(ids) => format!(
            "AND u.id IN ({})",
            ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
        ),
        None => String::new(),
    };
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {BUCHUNG_SPALTEN} FROM umsatz u
         WHERE NOT EXISTS (SELECT 1 FROM plan_erfuellung e WHERE e.umsatz_id = u.id) {auswahl}
         ORDER BY u.datum, u.id"
    ))?;
    let buchungen: Vec<Buchung> = stmt
        .query_map([], buchung_aus_zeile)?
        .collect::<Result<_, _>>()?;
    let kategorien = Kategorien::laden(h)?;
    let namen = konto_namen(h)?;
    let mut erfuellt = Erfuellungen::laden(h)?;
    let mut anzahl = 0;
    for b in &buchungen {
        let mut bester: Option<Treffer> = None;
        let monat = Monat::von(b.datum);
        for p in &posten {
            let Some(seite) = moegliche_seite(p, b) else {
                continue;
            };
            for t in termine::termine(p, monat.plus(-2), monat.plus(2)) {
                let stand = erfuellt.stand(p.id, t.monat, seite);
                if let Some(treffer) = pruefe(p, &t, seite, stand, b, &kategorien, &namen)
                    && bester.as_ref().is_none_or(|b| treffer.guete < b.guete)
                {
                    bester = Some(treffer);
                }
            }
        }
        if let Some(t) = bester {
            eintragen(h, b.id, &t, false)?;
            if !b.umbuchung
                && posten
                    .iter()
                    .any(|p| p.id == t.posten_id && p.richtung == Richtung::Umbuchung)
            {
                als_umbuchung_markieren(h, b.id)?;
            }
            erfuellt.merken(
                t.posten_id,
                t.monat,
                t.seite,
                b.betrag.betrag(),
                t.abschliessend,
            );
            anzahl += 1;
        }
    }
    Ok(anzahl)
}

/// Eine Buchung erfüllt eine geplante Umbuchung, ist aber (einseitig eingelesen, ohne IBAN) noch
/// nicht als Umbuchung erkannt: Sie bekommt die Kategorie „Umbuchung“ und zählt damit nicht als
/// Ausgabe oder Einnahme. Von Hand Zugeordnetes und Aufgeteiltes bleibt.
fn als_umbuchung_markieren(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    let geaendert = h.conn.execute(
        "UPDATE umsatz SET kategorie_id = (SELECT id FROM kategorie WHERE kennung = 'umbuchung'),
                kategorie_herkunft = 'automatik', regel_id = NULL
         WHERE id = ?1 AND COALESCE(kategorie_herkunft, '') <> 'hand'
           AND EXISTS(SELECT 1 FROM kategorie WHERE kennung = 'umbuchung')
           AND NOT EXISTS(SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = ?1)",
        params![umsatz_id],
    )?;
    if geaendert > 0 {
        crate::kategorien::ohne_kategorie_melden(h)?;
    }
    Ok(())
}

/// Nach einer Änderung am Plan: automatische Zuordnungen verwerfen und neu bilden.
/// Von Hand Zugeordnetes und von Hand Gelöstes bleibt.
pub fn neu_abgleichen(h: &Haushalt) -> Ergebnis<usize> {
    h.schreibbar()?;
    h.conn
        .execute("DELETE FROM plan_erfuellung WHERE von_hand = 0", [])?;
    // Zuordnungen zu gelöschten Posten oder Buchungen aufräumen.
    h.conn.execute(
        "DELETE FROM plan_erfuellung
         WHERE umsatz_id NOT IN (SELECT id FROM umsatz)
            OR (planposten_id IS NOT NULL AND planposten_id NOT IN (SELECT id FROM planposten))",
        [],
    )?;
    abgleichen(h, None)
}

fn buchung_laden(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Buchung> {
    h.conn
        .query_row(
            &format!("SELECT {BUCHUNG_SPALTEN} FROM umsatz u WHERE u.id = ?1"),
            params![umsatz_id],
            buchung_aus_zeile,
        )
        .map_err(|_| Fehler::Ungueltig("Diese Buchung gibt es nicht mehr.".into()))
}

/// Ordnet eine Buchung von Hand einem Termin zu (und löst sie von einem anderen, falls nötig).
/// Der Termin gilt als erledigt, sobald mindestens der Planbetrag abzüglich Toleranz gebucht ist.
pub fn zuordnen(h: &Haushalt, posten_id: i64, monat: Monat, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let p = posten_laden(h, posten_id)?;
    let b = buchung_laden(h, umsatz_id)?;
    let seite = moegliche_seite(&p, &b).ok_or_else(|| {
        Fehler::Ungueltig(format!(
            "Diese Buchung passt nicht zu „{}“: anderes Konto oder andere Richtung.",
            p.name
        ))
    })?;
    let Some(t) = termine::termin(&p, monat) else {
        return Err(Fehler::Ungueltig(format!(
            "„{}“ hat im {} keinen Termin.",
            p.name,
            monat.titel()
        )));
    };
    // Erst lösen, damit die Buchung beim Stand des Termins nicht doppelt zählt.
    h.conn.execute(
        "DELETE FROM plan_erfuellung WHERE umsatz_id = ?1",
        params![umsatz_id],
    )?;
    let stand = Erfuellungen::laden(h)?.stand(posten_id, monat, seite);
    let summe = stand.ist + b.betrag.betrag();
    let abschliessend = p.art == Art::Fest
        && summe.als_cent() * 100 >= t.betrag.als_cent() * (100 - BETRAG_TOLERANZ_PROZENT);
    eintragen(
        h,
        umsatz_id,
        &Treffer {
            posten_id,
            monat,
            seite,
            abschliessend,
            guete: (0, 0),
        },
        true,
    )?;
    crate::prognose::engpaesse_melden(h, super::heute(h))
}

/// Löst eine Buchung von ihrem Planposten. Die Automatik ordnet sie nicht wieder zu;
/// der Termin ist dann wieder (teilweise) offen.
pub fn loesen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    buchung_laden(h, umsatz_id)?;
    h.conn.execute(
        "INSERT INTO plan_erfuellung(umsatz_id, planposten_id, monat, von_hand) VALUES (?1, NULL, NULL, 1)
         ON CONFLICT(umsatz_id) DO UPDATE SET planposten_id = NULL, monat = NULL, seite = 'quelle',
            abschliessend = 0, von_hand = 1",
        params![umsatz_id],
    )?;
    crate::prognose::engpaesse_melden(h, super::heute(h))
}

/// Was ein Budget in einem Monat zählt, als (Buchung, Betrag). Platzhalter: ?1 Posten, ?2 Monat
/// (Text), ?3 Konto, ?4 erster Tag, ?5 letzter Tag, ?6 Kategorie.
///
/// 1. Von Hand diesem Budget zugeordnete Buchungen (ganzer Betrag).
/// 2. Verbundene Gutschriften (Schritt 9 · G, Sicht `erstattung_wirkung`): Sie zählen mit Konto und
///    Kategorie ihres Kaufs (bzw. seines Teils, anteilig) im Monat der Gutschrift und senken den
///    Verbrauch – außer der Kauf selbst erfüllt einen anderen Planposten (dann hat er dieses
///    Budget nie belastet).
/// 3. Nicht aufgeteilte Buchungen der Kategorie auf dem Konto.
/// 4. Teile aufgeteilter Buchungen: nur die Teile dieser Kategorie, mit ihrem Betrag (wie in den
///    Summen je Kategorie).
///
/// 2 bis 4 nur für Buchungen ohne eigene Zuordnung zu einem Planposten. Dritte Spalte `nr`: Teil
/// der Buchung (1, 2, …), 0 = die ganze Buchung; bei einer Gutschrift der Teil ihres Kaufs.
const BUDGET_QUELLE: &str = "
    SELECT e.umsatz_id AS id, u.betrag_cent AS cent, 0 AS nr
      FROM plan_erfuellung e JOIN umsatz u ON u.id = e.umsatz_id
     WHERE e.planposten_id = ?1 AND e.monat = ?2
    UNION ALL
    SELECT w.umsatz_id, w.betrag_cent, w.teil_nr
      FROM erstattung_wirkung w JOIN umsatz u ON u.id = w.umsatz_id
     WHERE u.datum BETWEEN ?4 AND ?5 AND w.ausgabe_konto_id = ?3
       AND w.kategorie_id IN (SELECT id FROM kategorie WHERE id = ?6 OR eltern_id = ?6)
       AND NOT EXISTS (SELECT 1 FROM plan_erfuellung e WHERE e.umsatz_id = w.umsatz_id)
       AND NOT EXISTS (SELECT 1 FROM plan_erfuellung ea WHERE ea.umsatz_id = w.ausgabe_umsatz_id
                        AND ea.planposten_id IS NOT NULL AND ea.planposten_id <> ?1)
    UNION ALL
    SELECT u.id, u.betrag_cent, 0
      FROM umsatz u
     WHERE u.konto_id = ?3 AND u.datum BETWEEN ?4 AND ?5
       AND NOT EXISTS (SELECT 1 FROM plan_erfuellung e WHERE e.umsatz_id = u.id)
       AND NOT EXISTS (SELECT 1 FROM erstattung_wirkung w WHERE w.umsatz_id = u.id)
       AND NOT EXISTS (SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)
       AND (u.kategorie_id IN (SELECT id FROM kategorie WHERE id = ?6 OR eltern_id = ?6)
            OR (u.kategorie_id IS NULL AND u.kategorie IS NOT NULL
                AND u.kategorie = (SELECT name FROM kategorie WHERE id = ?6) COLLATE NOCASE))
    UNION ALL
    SELECT u.id, t.betrag_cent,
           (SELECT COUNT(*) FROM umsatz_teil y WHERE y.umsatz_id = t.umsatz_id
              AND (y.sortierung < t.sortierung OR (y.sortierung = t.sortierung AND y.id <= t.id)))
      FROM umsatz_teil t JOIN umsatz u ON u.id = t.umsatz_id
     WHERE u.konto_id = ?3 AND u.datum BETWEEN ?4 AND ?5
       AND NOT EXISTS (SELECT 1 FROM plan_erfuellung e WHERE e.umsatz_id = u.id)
       AND NOT EXISTS (SELECT 1 FROM erstattung_wirkung w WHERE w.umsatz_id = u.id)
       AND t.kategorie_id IN (SELECT id FROM kategorie WHERE id = ?6 OR eltern_id = ?6)";

/// Buchungen, die ein Budget in diesem Monat verbrauchen: Ausgaben seiner Kategorie auf seinem Konto
/// (ohne Buchungen, die schon einen festen Posten erfüllen), dazu von Hand zugeordnete. Der Betrag
/// ist der Teil der Buchung, der für das Budget zählt (bei aufgeteilten Buchungen nur die Teile
/// der Kategorie).
pub fn budget_buchungen(h: &Haushalt, p: &Planposten, monat: Monat) -> Ergebnis<Vec<Buchung>> {
    let mut stmt = h.conn.prepare_cached(&format!(
        "SELECT u.id, u.konto_id, u.datum, x.cent, u.gegenpartei, u.verwendungszweck,
                u.kategorie_id, u.kategorie,
                u.gegenbuchung_id IS NOT NULL OR EXISTS(SELECT 1 FROM kategorie uk
                    WHERE uk.id = u.kategorie_id AND uk.kennung = 'umbuchung')
         FROM (SELECT id, SUM(cent) AS cent FROM ({BUDGET_QUELLE}) GROUP BY id) x
         JOIN umsatz u ON u.id = x.id
         ORDER BY u.datum, u.id"
    ))?;
    let liste = stmt
        .query_map(
            params![
                p.id,
                monat.text(),
                p.konto_id,
                datum::iso(monat.erster()),
                datum::iso(monat.letzter()),
                p.kategorie_id
            ],
            buchung_aus_zeile,
        )?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Welche Posten ein Budget in diesem Monat zählt: (Buchung, Teil). Teil 0 = die ganze Buchung;
/// sonst der Teil einer aufgeteilten Buchung bzw. – bei einer verbundenen Gutschrift – der Teil
/// ihres Kaufs. Für „Nicht im Plan“ als Liste (`auswertung::nicht_im_plan`).
pub fn budget_posten(h: &Haushalt, p: &Planposten, monat: Monat) -> Ergebnis<Vec<(i64, usize)>> {
    let mut stmt = h
        .conn
        .prepare_cached(&format!("SELECT DISTINCT id, nr FROM ({BUDGET_QUELLE})"))?;
    let liste = stmt
        .query_map(
            params![
                p.id,
                monat.text(),
                p.konto_id,
                datum::iso(monat.erster()),
                datum::iso(monat.letzter()),
                p.kategorie_id
            ],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)?.max(0) as usize)),
        )?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Verbrauch eines Budgets im Monat: Ausgaben minus Erstattungen, nie unter 0.
pub fn budget_ist(h: &Haushalt, p: &Planposten, monat: Monat) -> Ergebnis<IstStand> {
    let buchungen = budget_buchungen(h, p, monat)?;
    let summe: Cent = buchungen.iter().map(|b| -b.betrag).sum();
    Ok(IstStand {
        ist: summe.max(Cent::NULL),
        abschliessend: false,
        anzahl: buchungen.len(),
    })
}

/// Buchungen, die einem festen Termin zugeordnet sind (beide Seiten einer Umbuchung), mit „von Hand“.
pub fn termin_buchungen(
    h: &Haushalt,
    posten_id: i64,
    monat: Monat,
) -> Ergebnis<Vec<(Buchung, bool)>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {BUCHUNG_SPALTEN}, e.von_hand FROM plan_erfuellung e JOIN umsatz u ON u.id = e.umsatz_id
         WHERE e.planposten_id = ?1 AND e.monat = ?2 ORDER BY u.datum, u.id"
    ))?;
    let liste = stmt
        .query_map(params![posten_id, monat.text()], |r| {
            Ok((buchung_aus_zeile(r)?, r.get::<_, bool>(9)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Buchungen ohne Zuordnung, die von Konto, Richtung und Zeitraum her zu diesem Termin passen könnten.
pub fn moegliche_buchungen(h: &Haushalt, p: &Planposten, monat: Monat) -> Ergebnis<Vec<Buchung>> {
    let von = monat.erster() - Duration::days(TAGE_TOLERANZ);
    let bis = monat.letzter() + Duration::days(TAGE_TOLERANZ);
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {BUCHUNG_SPALTEN} FROM umsatz u LEFT JOIN plan_erfuellung e ON e.umsatz_id = u.id
         WHERE (e.umsatz_id IS NULL OR e.planposten_id IS NULL)
           AND u.konto_id IN (?1, ?2) AND u.datum BETWEEN ?3 AND ?4
         ORDER BY u.datum, u.id"
    ))?;
    let alle: Vec<Buchung> = stmt
        .query_map(
            params![
                p.konto_id,
                p.gegenkonto_id.unwrap_or(p.konto_id),
                datum::iso(von),
                datum::iso(bis)
            ],
            buchung_aus_zeile,
        )?
        .collect::<Result<_, _>>()?;
    let schon: Vec<i64> = if p.art == Art::Budget {
        budget_buchungen(h, p, monat)?
            .iter()
            .map(|b| b.id)
            .collect()
    } else {
        Vec::new()
    };
    Ok(alle
        .into_iter()
        .filter(|b| moegliche_seite(p, b).is_some() && !schon.contains(&b.id))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
    use crate::plan::{NeuerPlanposten, posten_anlegen};
    use time::macros::date;

    /// Budgets erkennen ihre Kategorie über `kategorie_id` – auch Unterkategorien –
    /// und nur ersatzweise über den alten Kategorietext.
    #[test]
    fn budget_zaehlt_kategorie_id_und_unterkategorien() {
        let ordner = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let konto = buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name: "Giro",
                bank: "",
                art: KontoArt::Giro,
                besitzer: "gemeinsam",
                zugang: Zugang::VonHand,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 01 - 01),
                anfangssaldo: Cent::NULL,
            },
        )
        .unwrap();
        h.conn
            .execute_batch(
                "INSERT INTO kategorie(id, name, kennung) VALUES (9010, 'Essen und Trinken', 'test_essen');
                 INSERT INTO kategorie(id, name, eltern_id) VALUES (9011, 'Bäcker', 9010);
                 INSERT INTO kategorie(id, name) VALUES (9020, 'Test-Freizeit');",
            )
            .unwrap();
        let budget = posten_anlegen(
            &h,
            &NeuerPlanposten {
                art: Art::Budget,
                kategorie_id: Some(9010),
                ..NeuerPlanposten::monatlich(
                    "Lebensmittel",
                    konto,
                    Richtung::Ausgabe,
                    Cent::new(50000),
                    31,
                    date!(2026 - 01 - 01),
                )
            },
        )
        .unwrap();
        let buchen = |cent: i64, kategorie_id: Option<i64>, text: Option<&str>| {
            let id = buchungen::umsatz_erfassen(
                &h,
                &NeuerUmsatz {
                    konto_id: konto,
                    datum: date!(2026 - 11 - 15),
                    betrag: Cent::new(cent),
                    gegenpartei: "Laden",
                    verwendungszweck: "",
                    stufe: Stufe::Gebucht,
                    quelle: "test",
                    kategorie: text,
                },
            )
            .unwrap();
            h.conn
                .execute(
                    "UPDATE umsatz SET kategorie_id = ?1 WHERE id = ?2",
                    params![kategorie_id, id],
                )
                .unwrap();
        };
        buchen(-1000, Some(9010), None); // Kategorie selbst
        buchen(-200, Some(9011), None); // Unterkategorie
        buchen(-4000, Some(9020), None); // andere Kategorie
        buchen(-30, None, Some("essen und trinken")); // alter Text, noch ohne Nummer
        buchen(-5000, Some(9020), Some("Essen und Trinken")); // Nummer geht vor Text
        let p = posten_laden(&h, budget).unwrap();
        let monat = Monat::lesen("2026-11").unwrap();
        assert_eq!(budget_ist(&h, &p, monat).unwrap().ist.als_cent(), 1230);
        assert_eq!(budget_buchungen(&h, &p, monat).unwrap().len(), 3);
    }
}
