//! Vertrag ↔ Abbuchung: Zahlungen dem Vertrag zuordnen, Jahressicht Soll gegen Ist,
//! bestätigte Schlussrate und frei werdende Raten.
//!
//! Zuordnen (Annahmen in docs/ENTSCHEIDUNGEN.md): gleiches Konto und ein sicheres Merkmal –
//! Mandat, Gläubiger-ID, IBAN der Gegenseite, Erkennungstext, Vertragsnummer oder Anbietername.
//! Hat ein Vertrag gar kein Merkmal, genügt der genaue Betrag nahe an einer Fälligkeit.
//! Von Hand lässt sich alles zuordnen und lösen; von Hand Gelöstes ordnet die Automatik nicht wieder zu.

use super::{Buchung, Status, Termin, Vertrag, schluessel};
use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::plan::{self, NeuerPlanposten, Rhythmus, Richtung};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use std::collections::HashMap;
use time::Duration;

/// So viele Tage nach der Fälligkeit gilt eine fehlende Abbuchung noch als „kommt noch“.
pub const NACHSICHT_TAGE: i64 = 10;

/// Wie sicher gehört die Buchung zum Vertrag? 0 = gar nicht.
fn treffer(v: &Vertrag, b: &Buchung, termine: &[Termin]) -> i64 {
    if v.konto_id != b.konto_id || b.umbuchung || b.betrag == Cent::NULL {
        return 0;
    }
    // Lange vor Beginn oder lange nach dem Ende gehört nichts zum Vertrag.
    let abstand_tage = v.rhythmus.monate().unwrap_or(1) as i64 * 31;
    if b.datum < v.erste_faelligkeit - Duration::days(abstand_tage.min(45))
        || v.ende()
            .is_some_and(|e| b.datum > e + Duration::days(abstand_tage.max(62)))
    {
        return 0;
    }
    let text = b.text();
    let enthaelt = |muster: &str, mindestens: usize| {
        let m = muster.trim().to_lowercase();
        m.chars().count() >= mindestens && text.contains(&m)
    };
    let mut punkte = 0;
    let hat_mandat = !v.mandatsreferenz.is_empty() && !b.mandat.is_empty();
    if hat_mandat && v.mandatsreferenz.eq_ignore_ascii_case(&b.mandat) {
        punkte += 100;
    }
    if !v.glaeubiger_id.is_empty() && v.glaeubiger_id.eq_ignore_ascii_case(&b.glaeubiger) {
        // Ein Gläubiger kann mehrere Verträge haben – ein anderes Mandat gehört nicht hierher.
        if hat_mandat && !v.mandatsreferenz.eq_ignore_ascii_case(&b.mandat) {
            return 0;
        }
        punkte += 60;
    }
    if !v.gegen_iban.is_empty() && v.gegen_iban == b.iban {
        punkte += 60;
    }
    if enthaelt(&v.suchtext, 3) || enthaelt(&v.referenz, 4) || enthaelt(&v.anbieter, 4) {
        punkte += 50;
    }
    let naechster = termine
        .iter()
        .min_by_key(|t| (t.datum - b.datum).whole_days().abs());
    let nah = naechster.is_some_and(|t| (t.datum - b.datum).whole_days().abs() <= 5);
    let genau = naechster.is_some_and(|t| t.soll == -b.betrag);
    if punkte == 0 {
        let ohne_merkmal = v.suchtext.is_empty()
            && v.referenz.is_empty()
            && v.anbieter.is_empty()
            && v.glaeubiger_id.is_empty()
            && v.mandatsreferenz.is_empty()
            && v.gegen_iban.is_empty();
        return if ohne_merkmal && nah && genau { 30 } else { 0 };
    }
    punkte + if genau { 10 } else { 0 } + if nah { 5 } else { 0 }
}

/// Zu welcher Fälligkeit gehört die Buchung? Abbuchungen zur nächstgelegenen (höchstens einen
/// halben Abstand, höchstens 45 Tage entfernt), Erstattungen zur letzten davor.
fn faelligkeit(v: &Vertrag, b: &Buchung, termine: &[Termin]) -> Option<Tag> {
    if b.betrag.ist_negativ() {
        let fenster = (v.rhythmus.monate().unwrap_or(1) as i64 * 15).min(45);
        termine
            .iter()
            .map(|t| (t.datum, (t.datum - b.datum).whole_days().abs()))
            .filter(|(_, abstand)| *abstand <= fenster)
            .min_by_key(|(tag, abstand)| (*abstand, *tag))
            .map(|(tag, _)| tag)
    } else {
        let fenster = v.rhythmus.monate().unwrap_or(12) as i64 * 31;
        termine
            .iter()
            .map(|t| t.datum)
            .rfind(|t| *t <= b.datum + Duration::days(7) && (b.datum - *t).whole_days() <= fenster)
    }
}

fn termine_um(v: &Vertrag, tag: Tag) -> Vec<Termin> {
    v.termine(tag + Duration::days(400))
}

fn eintragen(h: &Haushalt, v: &Vertrag, b: &Buchung, von_hand: bool) -> Ergebnis<()> {
    let termine = termine_um(v, b.datum);
    h.conn.execute(
        "INSERT INTO vertrag_zahlung(umsatz_id, vertrag_id, faelligkeit, von_hand) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(umsatz_id) DO UPDATE SET vertrag_id = excluded.vertrag_id,
            faelligkeit = excluded.faelligkeit, von_hand = excluded.von_hand",
        params![
            b.id,
            v.id,
            faelligkeit(v, b, &termine).map(datum::iso),
            von_hand
        ],
    )?;
    // Der Vertrag merkt sich, woran seine Lastschrift zu erkennen ist (nur leere Felder).
    if b.betrag.ist_negativ() {
        h.conn.execute(
            "UPDATE vertrag SET
                glaeubiger_id = CASE WHEN glaeubiger_id = '' THEN ?2 ELSE glaeubiger_id END,
                mandatsreferenz = CASE WHEN mandatsreferenz = '' THEN ?3 ELSE mandatsreferenz END,
                gegen_iban = CASE WHEN gegen_iban = '' THEN ?4 ELSE gegen_iban END
             WHERE id = ?1",
            params![v.id, b.glaeubiger, b.mandat, b.iban],
        )?;
    }
    Ok(())
}

/// Ordnet Buchungen selbst zu (alle oder nur die genannten). Schon Zugeordnetes und von Hand
/// Gelöstes bleibt. Gibt zurück, wie viele Buchungen neu zugeordnet wurden.
pub fn zuordnen_automatisch(h: &Haushalt, nur: Option<&[i64]>) -> Ergebnis<usize> {
    let mut vertraege = super::alle(h)?;
    if vertraege.is_empty() {
        return Ok(0);
    }
    let mut stmt = h.conn.prepare("SELECT umsatz_id FROM vertrag_zahlung")?;
    let vergeben: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    // Eingänge, die schon eine Forderung ohne Vertrag bedienen, sind keine Vertragszahlung.
    let mut stmt = h.conn.prepare(
        "SELECT fe.umsatz_id, f.vertrag_id FROM forderung_eingang fe
         JOIN forderung f ON f.id = fe.forderung_id",
    )?;
    let eingaenge: HashMap<i64, Option<i64>> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut neu = 0;
    for b in super::buchungen(h, nur)? {
        if vergeben.contains(&b.id) || b.umbuchung {
            continue;
        }
        let ziel = match eingaenge.get(&b.id) {
            Some(Some(vertrag)) => vertraege.iter().position(|v| v.id == *vertrag),
            Some(None) => None,
            None => {
                let mut beste: Vec<(i64, usize)> = vertraege
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (treffer(v, &b, &termine_um(v, b.datum)), i))
                    .filter(|(p, _)| *p >= if b.betrag.ist_negativ() { 30 } else { 50 })
                    .collect();
                beste.sort_by_key(|b| std::cmp::Reverse(b.0));
                match beste.as_slice() {
                    [einer] => Some(einer.1),
                    // Zwei gleich gute Verträge: lieber nicht raten.
                    [erster, zweiter, ..] if erster.0 > zweiter.0 => Some(erster.1),
                    _ => None,
                }
            }
        };
        if let Some(i) = ziel {
            eintragen(h, &vertraege[i], &b, false)?;
            // Gelernte Merkmale gelten sofort für die nächsten Buchungen.
            vertraege[i] = super::laden(h, vertraege[i].id)?;
            neu += 1;
        }
    }
    Ok(neu)
}

/// Nach einer Änderung am Vertrag: Die Fälligkeit jeder zugeordneten Buchung neu bestimmen.
pub(crate) fn faelligkeiten_neu(h: &Haushalt, vertrag_id: i64) -> Ergebnis<()> {
    let v = super::laden(h, vertrag_id)?;
    let ids: Vec<i64> = zahlungen(h, vertrag_id)?
        .iter()
        .map(|z| z.umsatz_id)
        .collect();
    for b in super::buchungen(h, Some(&ids))? {
        let termine = termine_um(&v, b.datum);
        h.conn.execute(
            "UPDATE vertrag_zahlung SET faelligkeit = ?2 WHERE umsatz_id = ?1",
            params![b.id, faelligkeit(&v, &b, &termine).map(datum::iso)],
        )?;
    }
    Ok(())
}

/// Ordnet eine Buchung von Hand einem Vertrag zu (auch eine, die schon woanders hing).
pub fn zuordnen(h: &Haushalt, vertrag_id: i64, umsatz_id: i64, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = super::laden(h, vertrag_id)?;
    let b = super::buchungen(h, Some(&[umsatz_id]))?
        .into_iter()
        .next()
        .ok_or_else(|| Fehler::Ungueltig("Diese Buchung gibt es nicht mehr.".into()))?;
    let schritt = h.schritt()?;
    eintragen(h, &v, &b, true)?;
    h.protokollieren(
        Quelle::Hand,
        "vertrag",
        &format!(
            "Buchung vom {} ({}) dem Vertrag „{}“ zugeordnet",
            datum::anzeigen(b.datum),
            b.betrag.anzeigen(),
            v.name
        ),
    )?;
    crate::waechter::pruefen(h, &[umsatz_id], heute)?;
    abschluss_pruefen(h, heute)?;
    schritt.commit()
}

/// Löst eine Buchung von ihrem Vertrag. Die Automatik ordnet sie nicht wieder zu.
pub fn loesen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT INTO vertrag_zahlung(umsatz_id, vertrag_id, faelligkeit, von_hand) VALUES (?1, NULL, NULL, 1)
         ON CONFLICT(umsatz_id) DO UPDATE SET vertrag_id = NULL, faelligkeit = NULL, von_hand = 1",
        params![umsatz_id],
    )?;
    h.protokollieren(Quelle::Hand, "vertrag", "Buchung vom Vertrag gelöst")
}

/// Zu welchem Vertrag gehört diese Buchung (falls zugeordnet)?
pub fn vertrag_von(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT vertrag_id FROM vertrag_zahlung WHERE umsatz_id = ?1",
            params![umsatz_id],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten())
}

/// Eine zugeordnete Buchung.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zahlung {
    pub umsatz_id: i64,
    pub datum: Tag,
    /// Wie auf dem Konto: Abbuchung negativ, Erstattung positiv.
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    pub vorgemerkt: bool,
    pub faelligkeit: Option<Tag>,
    pub von_hand: bool,
}

/// Alle Buchungen eines Vertrags, aufsteigend nach Datum.
pub fn zahlungen(h: &Haushalt, vertrag_id: i64) -> Ergebnis<Vec<Zahlung>> {
    let mut stmt = h.conn.prepare(
        "SELECT u.id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck, u.stufe = 'vorgemerkt',
                z.faelligkeit, z.von_hand
         FROM vertrag_zahlung z JOIN umsatz u ON u.id = z.umsatz_id
         WHERE z.vertrag_id = ?1 ORDER BY u.datum, u.id",
    )?;
    let liste = stmt
        .query_map(params![vertrag_id], |r| {
            Ok(Zahlung {
                umsatz_id: r.get(0)?,
                datum: datum::lesen(&r.get::<_, String>(1)?).unwrap_or(Tag::MIN),
                betrag: Cent::new(r.get(2)?),
                gegenpartei: r.get(3)?,
                zweck: r.get(4)?,
                vorgemerkt: r.get(5)?,
                faelligkeit: r
                    .get::<_, Option<String>>(6)?
                    .as_deref()
                    .and_then(datum::lesen),
                von_hand: r.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zustand {
    /// Liegt vor dem Tag, ab dem das Programm das Konto kennt – nicht prüfbar.
    VorBeginn,
    /// Fällig in der Zukunft.
    Kommt,
    /// Fällig, noch keine Abbuchung, aber erst wenige Tage her.
    Offen,
    /// Fällig und seit mehr als [`NACHSICHT_TAGE`] Tagen keine Abbuchung.
    Fehlt,
    /// Belastet wie vereinbart.
    Stimmt,
    /// Mehr belastet als vereinbart.
    ZuViel,
    /// Weniger belastet als vereinbart (z. B. Teilabbuchung).
    ZuWenig,
}

/// Ein Termin mit dem, was dafür wirklich belastet wurde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminIst {
    pub datum: Tag,
    pub soll: Cent,
    /// Belastet minus erstattet, als positive Zahl.
    pub ist: Cent,
    pub zustand: Zustand,
    pub schluss: bool,
    pub zahlungen: Vec<Zahlung>,
}

/// Soll gegen Ist für ein Kalenderjahr.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Jahressicht {
    pub jahr: i32,
    pub termine: Vec<TerminIst>,
    /// Zugeordnete Buchungen dieses Jahres ohne passende Fälligkeit.
    pub ohne_termin: Vec<Zahlung>,
    /// Alle Termine des Jahres laut Vertrag.
    pub soll_jahr: Cent,
    /// Termine, die schon belastet wurden oder fehlen – nur sie werden verglichen.
    pub soll_vergleich: Cent,
    pub abbuchungen: Cent,
    pub erstattungen: Cent,
    /// Abbuchungen minus Erstattungen.
    pub ist: Cent,
    /// Ist minus verglichenes Soll: positiv = zu viel belastet.
    pub unterschied: Cent,
    /// Ab diesem Tag kennt das Programm das Konto.
    pub beobachtet_ab: Tag,
}

fn beobachtet_ab(h: &Haushalt, konto_id: i64) -> Ergebnis<Tag> {
    let (anfang, erste): (String, Option<String>) = h.conn.query_row(
        "SELECT anfangsdatum, (SELECT MIN(datum) FROM umsatz WHERE konto_id = konto.id)
         FROM konto WHERE id = ?1",
        params![konto_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // Der Anfangsstand gilt am Ende des Anfangstags: Prüfbar ist erst der Tag danach –
    // es sei denn, es gibt schon frühere Buchungen.
    let anfang = datum::lesen(&anfang).map_or(Tag::MIN, |a| a + Duration::days(1));
    Ok(erste
        .as_deref()
        .and_then(datum::lesen)
        .map_or(anfang, |e| e.min(anfang)))
}

/// **Soll gegen Ist** eines Vertrags im Jahr. Die eine Rechenstelle für den Unterschied
/// (Abnahmefall 10: 468 € laut Vertrag, 504 € belastet → 36 €).
pub fn jahressicht(h: &Haushalt, v: &Vertrag, jahr: i32, heute: Tag) -> Ergebnis<Jahressicht> {
    let beobachtet = beobachtet_ab(h, v.konto_id)?;
    let alle = zahlungen(h, v.id)?;
    let ende = Monat { jahr, monat: 12 }.letzter();
    let mut termine = Vec::new();
    for t in v
        .termine(ende)
        .into_iter()
        .filter(|t| t.datum.year() == jahr)
    {
        let dazu: Vec<Zahlung> = alle
            .iter()
            .filter(|z| z.faelligkeit == Some(t.datum))
            .cloned()
            .collect();
        let ist: Cent = dazu.iter().map(|z| -z.betrag).sum();
        let zustand = if dazu.is_empty() {
            if t.datum < beobachtet {
                Zustand::VorBeginn
            } else if t.datum > heute {
                Zustand::Kommt
            } else if (heute - t.datum).whole_days() <= NACHSICHT_TAGE {
                Zustand::Offen
            } else {
                Zustand::Fehlt
            }
        } else if ist == t.soll {
            Zustand::Stimmt
        } else if ist > t.soll {
            Zustand::ZuViel
        } else {
            Zustand::ZuWenig
        };
        termine.push(TerminIst {
            datum: t.datum,
            soll: t.soll,
            ist,
            zustand,
            schluss: t.schluss,
            zahlungen: dazu,
        });
    }
    let ohne_termin: Vec<Zahlung> = alle
        .iter()
        .filter(|z| z.datum.year() == jahr && z.faelligkeit.is_none())
        .cloned()
        .collect();
    let gezaehlt: Vec<&Zahlung> = termine
        .iter()
        .flat_map(|t| &t.zahlungen)
        .chain(&ohne_termin)
        .collect();
    let abbuchungen: Cent = gezaehlt
        .iter()
        .filter(|z| z.betrag.ist_negativ())
        .map(|z| -z.betrag)
        .sum();
    let erstattungen: Cent = gezaehlt
        .iter()
        .filter(|z| !z.betrag.ist_negativ())
        .map(|z| z.betrag)
        .sum();
    let soll_vergleich: Cent = termine
        .iter()
        .filter(|t| {
            matches!(
                t.zustand,
                Zustand::Stimmt | Zustand::ZuViel | Zustand::ZuWenig | Zustand::Fehlt
            )
        })
        .map(|t| t.soll)
        .sum();
    let ist = abbuchungen - erstattungen;
    Ok(Jahressicht {
        jahr,
        soll_jahr: termine.iter().map(|t| t.soll).sum(),
        soll_vergleich,
        abbuchungen,
        erstattungen,
        ist,
        unterschied: ist - soll_vergleich,
        termine,
        ohne_termin,
        beobachtet_ab: beobachtet,
    })
}

/// Der Unterschied als Kennzahl mit Rechenweg.
pub fn unterschied_kennzahl(v: &Vertrag, j: &Jahressicht) -> Kennzahl {
    let verglichen = j
        .termine
        .iter()
        .filter(|t| {
            matches!(
                t.zustand,
                Zustand::Stimmt | Zustand::ZuViel | Zustand::ZuWenig | Zustand::Fehlt
            )
        })
        .count();
    let mut rechenweg = vec![RechenZeile {
        text: format!(
            "Belastet {} ({})",
            j.jahr,
            mehrzahl(
                j.termine
                    .iter()
                    .flat_map(|t| &t.zahlungen)
                    .chain(&j.ohne_termin)
                    .filter(|z| z.betrag.ist_negativ())
                    .count(),
                "Abbuchung",
                "Abbuchungen"
            )
        ),
        betrag: j.abbuchungen.into(),
    }];
    if j.erstattungen != Cent::NULL {
        rechenweg.push(RechenZeile {
            text: "Erstattet".into(),
            betrag: (-j.erstattungen).into(),
        });
    }
    rechenweg.push(RechenZeile {
        text: format!(
            "Laut Vertrag ({})",
            mehrzahl(verglichen, "fälliger Termin", "fällige Termine")
        ),
        betrag: (-j.soll_vergleich).into(),
    });
    Kennzahl {
        schluessel: schluessel::unterschied(v.id, j.jahr),
        titel: format!("Unterschied {}", j.jahr),
        betrag: j.unterschied.into(),
        rechenweg,
        untertitel: Some(unterschied_text(j.unterschied)),
    }
}

/// „36,00 € zu viel abgebucht“, „12,00 € zu wenig abgebucht“ oder „wie im Vertrag“.
pub fn unterschied_text(unterschied: Cent) -> String {
    if unterschied == Cent::NULL {
        "wie im Vertrag".into()
    } else if unterschied > Cent::NULL {
        format!("{} zu viel abgebucht", unterschied.anzeigen())
    } else {
        format!("{} zu wenig abgebucht", unterschied.betrag().anzeigen())
    }
}

pub(crate) fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

fn rate_frei_schluessel(vertrag_id: i64) -> String {
    format!("{}:{vertrag_id}", super::AUFGABE_RATE_FREI)
}

/// Monatlicher Betrag, der nach dem Ende frei wird (Rate auf den Monat umgerechnet, abgerundet).
pub fn frei_im_monat(v: &Vertrag) -> Cent {
    let rate = v.konditionen.last().map(|k| k.rate).unwrap_or_default();
    match v.rhythmus.monate() {
        Some(m) if m > 0 => Cent::new(rate.als_cent() / m as i64),
        _ => Cent::NULL,
    }
}

/// Was sich mit einer frei werdenden Rate tun lässt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreiVorschlag {
    pub vertrag_id: i64,
    pub betrag: Cent,
    /// Erster Monat ohne die Rate.
    pub ab: Monat,
    /// Tagesgeldkonto für „Reserve“: (Konto, Name).
    pub reserve: Option<(i64, String)>,
    /// Der nächste laufende Kredit mit Zinsen: (Vertrag, Name).
    pub kredit: Option<(i64, String)>,
}

/// Vorschlag für die frei werdende Rate eines Vertrags mit Ende. `None`, wenn der Vertrag kein
/// Ende hat oder nichts frei wird.
pub fn frei_vorschlag(h: &Haushalt, v: &Vertrag) -> Ergebnis<Option<FreiVorschlag>> {
    let Some(ende) = v.ende() else {
        return Ok(None);
    };
    let betrag = frei_im_monat(v);
    if betrag == Cent::NULL || v.status == Status::Gekuendigt && !v.art.mit_tilgung() {
        return Ok(None);
    }
    let reserve: Option<(i64, String)> = h
        .conn
        .query_row(
            "SELECT id, name FROM konto WHERE art = 'tagesgeld' AND aktiv = 1 AND id <> ?1
             ORDER BY sortierung, id LIMIT 1",
            params![v.konto_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let kredit = super::alle(h)?
        .into_iter()
        .filter(|k| {
            k.id != v.id
                && k.art.mit_tilgung()
                && k.status == Status::Laeuft
                && k.kondition_am(ende).zins > 0
                && k.ende().is_none_or(|e| e > ende)
        })
        .max_by_key(|k| k.kondition_am(ende).zins)
        .map(|k| (k.id, k.name));
    Ok(Some(FreiVorschlag {
        vertrag_id: v.id,
        betrag,
        ab: Monat::von(ende).plus(1),
        reserve,
        kredit,
    }))
}

/// Prüft bei allen laufenden Verträgen mit Ende, ob die Schlussrate gebucht ist. Dann ist der
/// Vertrag abgezahlt (mit Historie) und „Zu erledigen“ fragt, was mit der frei werdenden Rate
/// geschehen soll. Eine Vormerkung genügt nicht.
pub fn abschluss_pruefen(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    for v in super::alle(h)? {
        if v.status != Status::Laeuft {
            continue;
        }
        let Some(ende) = v.ende() else { continue };
        let bezahlt = zahlungen(h, v.id)?
            .iter()
            .any(|z| z.faelligkeit == Some(ende) && z.betrag.ist_negativ() && !z.vorgemerkt);
        if !bezahlt {
            continue;
        }
        super::status_schreiben(
            h,
            &v,
            Status::Abgezahlt,
            Some(ende),
            heute,
            Quelle::Automatik,
        )?;
        let Some(vorschlag) = frei_vorschlag(h, &v)? else {
            continue;
        };
        let mut antworten = Vec::new();
        let mut moeglich = Vec::new();
        if let Some((_, name)) = &vorschlag.reserve {
            antworten.push(Antwort {
                kennung: "reserve".into(),
                text: format!("Auf {name} (Reserve)"),
            });
            moeglich.push(format!("als Reserve auf {name}"));
        }
        if let Some((_, name)) = &vorschlag.kredit {
            antworten.push(Antwort {
                kennung: "kredit".into(),
                text: format!("In {name} tilgen"),
            });
            moeglich.push(format!("als zusätzliche Tilgung in {name}"));
        }
        antworten.push(Antwort {
            kennung: "frei".into(),
            text: "Frei lassen".into(),
        });
        let vorschlag_text = match moeglich.first() {
            Some(erster) => format!(
                " Vorschlag: {erster}. Vorgemerkt wird nur im Monatsplan – überweisen müssen Sie selbst."
            ),
            None => String::new(),
        };
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &rate_frei_schluessel(v.id),
                art: super::AUFGABE_RATE_FREI,
                titel: &format!(
                    "Ab {} werden {} im Monat frei",
                    vorschlag.ab.titel(),
                    vorschlag.betrag.anzeigen()
                ),
                text: &format!(
                    "Die letzte Rate von „{}“ wurde am {} bezahlt.{vorschlag_text}",
                    v.name,
                    datum::anzeigen(ende)
                ),
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "vertrag".into(),
                    id: v.id,
                }),
                antworten,
            },
            false,
        )?;
    }
    Ok(())
}

/// Ein-Klick-Antwort auf „frei werdende Rate“: legt **nur einen Planposten** an (Vormerkung im
/// Monatsplan) – nie eine Überweisung.
pub fn frei_entscheiden(
    h: &Haushalt,
    vertrag_id: i64,
    entscheidung: &str,
    heute: Tag,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = super::laden(h, vertrag_id)?;
    let schon: Option<String> = h
        .conn
        .query_row(
            "SELECT entscheidung FROM vertrag_frei WHERE vertrag_id = ?1",
            params![vertrag_id],
            |r| r.get(0),
        )
        .optional()?;
    if schon.is_some() {
        // Schon entschieden: nichts doppelt anlegen.
        return Ok(());
    }
    let vorschlag = frei_vorschlag(h, &v)?
        .ok_or_else(|| Fehler::Ungueltig("Bei diesem Vertrag wird keine Rate frei.".into()))?;
    // Liegt das Ende schon länger zurück, beginnt die Vormerkung im laufenden Monat.
    let ab_monat = vorschlag.ab.max(Monat::von(heute));
    let ab = ab_monat.erster();
    let tag = v.erste_faelligkeit.day();
    let posten = match entscheidung {
        "reserve" => {
            let (konto, name) = vorschlag.reserve.clone().ok_or_else(|| {
                Fehler::Ungueltig("Es gibt kein Tagesgeldkonto für die Reserve.".into())
            })?;
            Some(NeuerPlanposten {
                gegenkonto_id: Some(konto),
                kategorie_id: plan::kategorie_per_kennung(h, "umbuchung")?,
                suchtext: name.clone(),
                ..NeuerPlanposten::monatlich(
                    &format!("Reserve statt {}", v.name),
                    v.konto_id,
                    Richtung::Umbuchung,
                    vorschlag.betrag,
                    tag,
                    ab,
                )
            })
        }
        "kredit" => {
            let (kredit, name) = vorschlag.kredit.clone().ok_or_else(|| {
                Fehler::Ungueltig("Es gibt keinen weiteren laufenden Kredit.".into())
            })?;
            let k = super::laden(h, kredit)?;
            Some(NeuerPlanposten {
                kategorie_id: plan::kategorie_per_kennung(h, "kredite")?,
                bis: k.ende(),
                suchtext: "Sondertilgung".into(),
                ..NeuerPlanposten::monatlich(
                    &format!("Zusätzliche Tilgung {name}"),
                    k.konto_id,
                    Richtung::Ausgabe,
                    vorschlag.betrag,
                    tag,
                    ab,
                )
            })
        }
        "frei" => None,
        _ => {
            return Err(Fehler::Ungueltig(
                "Diese Antwort passt nicht zur Frage.".into(),
            ));
        }
    };
    let posten_id = match &posten {
        Some(p) => Some(plan::posten_anlegen(h, p)?),
        None => None,
    };
    h.conn.execute(
        "INSERT INTO vertrag_frei(vertrag_id, entscheidung, planposten_id, datum) VALUES (?1, ?2, ?3, ?4)",
        params![vertrag_id, entscheidung, posten_id, datum::iso(heute)],
    )?;
    let text = match (&posten, entscheidung) {
        (Some(p), _) => format!(
            "Frei werdende Rate von „{}“: „{}“ mit {} ab {} im Monatsplan vorgemerkt (nicht überwiesen)",
            v.name,
            p.name,
            p.betrag.anzeigen(),
            ab_monat.titel()
        ),
        _ => format!("Frei werdende Rate von „{}“ bleibt frei", v.name),
    };
    h.protokollieren(Quelle::Hand, "vertrag", &text)
}

/// Dieselbe Entscheidung aus dem Bereich Verträge: beantwortet die Aufgabe in „Zu erledigen“,
/// falls sie noch offen ist – ein Vorgang, ein Status.
pub fn frei_beantworten(
    h: &Haushalt,
    vertrag_id: i64,
    entscheidung: &str,
    heute: Tag,
) -> Ergebnis<()> {
    let schluessel = rate_frei_schluessel(vertrag_id);
    match aufgaben::offene(h)?
        .into_iter()
        .find(|a| a.schluessel == schluessel)
    {
        Some(a) => aufgaben::beantworten(h, a.id, Some(entscheidung), Quelle::Hand),
        None => frei_entscheiden(h, vertrag_id, entscheidung, heute),
    }
}

/// Wie über die frei werdende Rate entschieden wurde (fertiger Satz), falls schon.
pub fn frei_entscheidung(h: &Haushalt, vertrag_id: i64) -> Ergebnis<Option<String>> {
    let zeile: Option<(String, Option<i64>)> = h
        .conn
        .query_row(
            "SELECT entscheidung, planposten_id FROM vertrag_frei WHERE vertrag_id = ?1",
            params![vertrag_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(zeile.map(|(entscheidung, _)| match entscheidung.as_str() {
        "reserve" => "Die frei gewordene Rate ist im Monatsplan als Reserve vorgemerkt.".into(),
        "kredit" => {
            "Die frei gewordene Rate ist im Monatsplan als zusätzliche Tilgung vorgemerkt.".into()
        }
        _ => "Die frei gewordene Rate bleibt frei.".into(),
    }))
}

/// Buchungen, die sich von Hand zuordnen lassen: gleiches Konto, noch keinem Vertrag zugeordnet,
/// aus den letzten 400 Tagen, keine Umbuchungen. Passende zuerst.
pub(crate) fn moegliche(h: &Haushalt, v: &Vertrag, heute: Tag) -> Ergebnis<Vec<Buchung>> {
    let mut stmt = h
        .conn
        .prepare("SELECT umsatz_id FROM vertrag_zahlung WHERE vertrag_id IS NOT NULL")?;
    let vergeben: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let rate = v.rate_am(heute);
    let mut liste: Vec<Buchung> = super::buchungen(h, None)?
        .into_iter()
        .filter(|b| {
            b.konto_id == v.konto_id
                && !b.umbuchung
                && !vergeben.contains(&b.id)
                && (heute - b.datum).whole_days() <= 400
                && b.betrag != Cent::NULL
        })
        .collect();
    liste.sort_by_key(|b| {
        (
            (b.betrag.betrag().als_cent() - rate.als_cent()).abs(),
            std::cmp::Reverse(b.datum),
        )
    });
    liste.truncate(12);
    Ok(liste)
}

/// Nur für Vertragsende „einmalig“ nötig: Rhythmus als Wort für Sätze („je Monat“).
pub fn je_text(rhythmus: Rhythmus) -> &'static str {
    match rhythmus {
        Rhythmus::Monatlich => "je Monat",
        Rhythmus::Vierteljaehrlich => "je Vierteljahr",
        Rhythmus::Halbjaehrlich => "je Halbjahr",
        Rhythmus::Jaehrlich => "im Jahr",
        Rhythmus::Einmalig => "einmalig",
    }
}
