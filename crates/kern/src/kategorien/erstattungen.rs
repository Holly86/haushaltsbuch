//! Schritt 9 · G: Erstattungen und Rücksendungen dem Kauf zuordnen.
//!
//! Eine Gutschrift (Rücksendung, Teilerstattung, Kulanz, Rückbuchung) lässt sich mit der Ausgabe
//! **verbinden**, zu der sie gehört. Danach zählt sie mit ihrem Betrag in der Kategorie der Ausgabe
//! (bei einer aufgeteilten Ausgabe: in einem Teil, Standard der größte) und im Monat der
//! Gutschrift – nicht als Einnahme. Gerechnet wird das an einer Stelle: der Sicht
//! `erstattung_wirkung` (schema/v38.sql), die [`wirkungen`] liest; `summen::auswaehlen` und die
//! Budgets (`plan::abgleich`) nutzen beide sie.
//!
//! Regeln:
//! - Eine Gutschrift gehört zu höchstens einer Ausgabe, eine Ausgabe kann mehrere haben. Zusammen
//!   dürfen die Gutschriften die Ausgabe (bzw. den Teil) nicht übersteigen – sonst kein Verbinden,
//!   sondern ein klarer Satz.
//! - Nie Gutschrift: Umbuchungen (auch Paare), Eingänge in Gehalt, Kindergeld, Unterhalt, Zinsen,
//!   Eingänge, die einer offenen Erstattung unter Verträge zugeordnet sind, aufgeteilte Eingänge.
//!   Buchungen eines Betriebs werden gar nicht verbunden (die EÜR bleibt, wie sie ist).
//! - Vorschläge ohne KI: gleiche Gegenpartei (gleiche IBAN oder gleiches erstes Namenswort), Kauf
//!   höchstens `erstattungen.frist_tage` Tage vor der Gutschrift, offener Rest des Kaufs mindestens
//!   so groß wie die Gutschrift. Genau ein Kauf mit genau diesem Betrag → automatisch verbunden
//!   (abschaltbar, sichtbar als „automatisch verbunden“, „Lösen“ nimmt es zurück). Sonst ein
//!   Vorschlag in „Zu erledigen“ mit Ein-Klick-Antworten. Abgelehntes kommt nicht wieder.

use super::{UMBUCHUNG, Umsatz, aufteilen, sicher, umsaetze, umsaetze_mit_ids, umsatz};
use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::besitz::fristen::Erstattet;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use time::{Duration, OffsetDateTime};

/// Einstellung: eindeutige Paare beim Einlesen automatisch verbinden (ja/nein).
pub const EINSTELLUNG_AUTOMATISCH: &str = "erstattungen.automatisch";
/// Einstellung: so viele Tage vor der Gutschrift wird der Kauf gesucht.
pub const EINSTELLUNG_FRIST: &str = "erstattungen.frist_tage";
/// Art der Vorschläge in „Zu erledigen“ (Antworten landen in `kategorien::aufgabe_beantwortet`).
pub const ART_VORSCHLAG: &str = "kategorien.erstattung";
/// So viele Käufe stehen höchstens als Antwort an einem Vorschlag.
const ANTWORTEN_HOECHSTENS: usize = 3;
/// So viele Ausgaben bietet der Dialog zum Verbinden von Hand höchstens an.
const KANDIDATEN_HOECHSTENS: usize = 150;

/// Kategorien (samt Unterkategorien), deren Eingänge nie eine Gutschrift sind.
const NIE_GUTSCHRIFT: [&str; 4] = [
    "gehalt",
    "kindergeld",
    "unterhalt",
    "sonstige_einnahme.zinsen",
];

/// Wörter, die nichts über die Gegenpartei sagen (Rechtsform, Buchungstext).
const FUELLWOERTER: [&str; 24] = [
    "gmbh",
    "ag",
    "co",
    "kg",
    "se",
    "ug",
    "mbh",
    "ohg",
    "ev",
    "e",
    "v",
    "de",
    "com",
    "www",
    "eu",
    "gutschrift",
    "erstattung",
    "rueckerstattung",
    "ruecksendung",
    "retoure",
    "storno",
    "sagt",
    "danke",
    "und",
];

/// Wörter im Text, die nach einer Gutschrift klingen (für den Filter „Gutschrift ohne Kauf“).
const GUTSCHRIFT_WOERTER: [&str; 11] = [
    "gutschrift",
    "erstattung",
    "rueckerstattung",
    "ruecksendung",
    "retoure",
    "storno",
    "rueckbuchung",
    "rueckzahlung",
    "rueckgabe",
    "refund",
    "kulanz",
];

/// Wer eine Erstattung verbunden hat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErstattungHerkunft {
    /// Eindeutiges Paar beim Einlesen.
    Automatisch,
    /// Vorschlag in „Zu erledigen“ angenommen.
    VorschlagBestaetigt,
    /// Im Buchungsdialog verbunden.
    VonHand,
}

impl ErstattungHerkunft {
    pub fn als_text(self) -> &'static str {
        match self {
            ErstattungHerkunft::Automatisch => "automatisch",
            ErstattungHerkunft::VorschlagBestaetigt => "vorschlag_bestaetigt",
            ErstattungHerkunft::VonHand => "von_hand",
        }
    }

    pub fn aus_text(t: &str) -> ErstattungHerkunft {
        match t {
            "automatisch" => ErstattungHerkunft::Automatisch,
            "vorschlag_bestaetigt" => ErstattungHerkunft::VorschlagBestaetigt,
            _ => ErstattungHerkunft::VonHand,
        }
    }

    /// „automatisch verbunden“, „Vorschlag bestätigt“, „von Hand verbunden“.
    pub fn klartext(self) -> &'static str {
        match self {
            ErstattungHerkunft::Automatisch => "automatisch verbunden",
            ErstattungHerkunft::VorschlagBestaetigt => "Vorschlag bestätigt",
            ErstattungHerkunft::VonHand => "von Hand verbunden",
        }
    }
}

/// Eine Gutschrift an einer Ausgabe: (Gutschrift, Betrag, Tag, Herkunft).
type GutschriftEintrag = (i64, Cent, Tag, ErstattungHerkunft);

// ── Die eine Rechenstelle: wie eine verbundene Gutschrift zählt ───────────────

/// Wie eine verbundene Gutschrift zählt (aus der Sicht `erstattung_wirkung`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wirkung {
    pub gutschrift_id: i64,
    pub ausgabe_id: i64,
    pub ausgabe_datum: Tag,
    pub ausgabe_konto_id: i64,
    /// Teil der Ausgabe, in dem die Gutschrift zählt (nur bei aufgeteilten Ausgaben). Verteilt
    /// sie sich auf mehrere Teile, steht hier der Teil mit dem größten Anteil.
    pub teil_id: Option<i64>,
    /// Kategorie, in der die Gutschrift zählt: die der Ausgabe bzw. des Teils (größter Anteil).
    pub kategorie_id: Option<i64>,
    /// Person des Teils (sonst gilt der Besitzer des Kontos der Ausgabe).
    pub teil_person_id: Option<i64>,
    pub herkunft: ErstattungHerkunft,
    /// Wie sich die Gutschrift verteilt: ein Anteil (ganze Gutschrift) oder – wenn sie größer ist
    /// als jeder einzelne Teil eines aufgeteilten Kaufs – je Teil einer. Die Summe ist die Gutschrift.
    pub anteile: Vec<Anteil>,
}

/// Ein Anteil einer verbundenen Gutschrift: so viel zählt in dieser Kategorie (und Person).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anteil {
    pub teil_id: Option<i64>,
    /// Nummer des Teils in der Aufteilung des Kaufs (1, 2, …); 0 = Kauf nicht aufgeteilt.
    pub teil_nr: usize,
    pub kategorie_id: Option<i64>,
    pub teil_person_id: Option<i64>,
    pub betrag: Cent,
}

impl Wirkung {
    /// Verteilt sich die Gutschrift auf mehrere Teile des Kaufs?
    pub fn verteilt(&self) -> bool {
        self.anteile.len() > 1
    }
}

/// Alle wirksamen Verbindungen, je Gutschrift. Eine Verbindung, deren eine Seite inzwischen eine
/// Umbuchung ist oder deren Eingang einer offenen Erstattung unter Verträge gehört, wirkt nicht.
pub(crate) fn wirkungen(h: &Haushalt) -> Ergebnis<HashMap<i64, Wirkung>> {
    let mut stmt = h.conn.prepare_cached(
        "SELECT umsatz_id, ausgabe_umsatz_id, ausgabe_datum, ausgabe_konto_id, teil_id,
                kategorie_id, teil_person_id, herkunft, betrag_cent, teil_nr
         FROM erstattung_wirkung ORDER BY umsatz_id, betrag_cent DESC, teil_nr",
    )?;
    let liste = stmt
        .query_map([], |r| {
            let tag: String = r.get(2)?;
            let herkunft: String = r.get(7)?;
            let anteil = Anteil {
                teil_id: r.get(4)?,
                teil_nr: r.get::<_, i64>(9)?.max(0) as usize,
                kategorie_id: r.get(5)?,
                teil_person_id: r.get(6)?,
                betrag: Cent::new(r.get(8)?),
            };
            Ok(Wirkung {
                gutschrift_id: r.get(0)?,
                ausgabe_id: r.get(1)?,
                ausgabe_datum: datum::lesen(&tag).unwrap_or(Tag::MIN),
                ausgabe_konto_id: r.get(3)?,
                teil_id: anteil.teil_id,
                kategorie_id: anteil.kategorie_id,
                teil_person_id: anteil.teil_person_id,
                herkunft: ErstattungHerkunft::aus_text(&herkunft),
                anteile: vec![anteil],
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    // Mehrere Zeilen je Gutschrift (verteilt): Die erste (größter Anteil) führt, die übrigen
    // hängen sich als Anteile an.
    let mut karte: HashMap<i64, Wirkung> = HashMap::new();
    for w in liste {
        match karte.get_mut(&w.gutschrift_id) {
            Some(da) => da.anteile.extend(w.anteile),
            None => {
                karte.insert(w.gutschrift_id, w);
            }
        }
    }
    Ok(karte)
}

/// Gutschriften je Ausgabe (wirksame), älteste zuerst: (Gutschrift, Betrag, Tag, Herkunft).
fn gutschriften_je_ausgabe(h: &Haushalt) -> Ergebnis<HashMap<i64, Vec<GutschriftEintrag>>> {
    let mut stmt = h.conn.prepare_cached(
        "SELECT w.ausgabe_umsatz_id, w.umsatz_id, SUM(w.betrag_cent), g.datum, w.herkunft
         FROM erstattung_wirkung w JOIN umsatz g ON g.id = w.umsatz_id
         GROUP BY w.umsatz_id ORDER BY g.datum, g.id",
    )?;
    let mut karte: HashMap<i64, Vec<GutschriftEintrag>> = HashMap::new();
    let zeilen = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    for z in zeilen {
        let (a, g, cent, tag, herkunft) = z?;
        karte.entry(a).or_default().push((
            g,
            Cent::new(cent),
            datum::lesen(&tag).unwrap_or(Tag::MIN),
            ErstattungHerkunft::aus_text(&herkunft),
        ));
    }
    Ok(karte)
}

/// Schon erstattet zu dieser Ausgabe (ohne Vorzeichen), ohne die Gutschrift `ausser`.
fn erstattet(h: &Haushalt, ausgabe_id: i64, ausser: Option<i64>) -> Ergebnis<Cent> {
    Ok(Cent::new(h.conn.query_row(
        "SELECT COALESCE(SUM(w.betrag_cent), 0) FROM erstattung_wirkung w
         WHERE w.ausgabe_umsatz_id = ?1 AND w.umsatz_id IS NOT ?2",
        params![ausgabe_id, ausser],
        |r| r.get(0),
    )?))
}

/// Schon erstattet zu einem Teil (ohne Vorzeichen), ohne die Gutschrift `ausser`.
fn erstattet_im_teil(h: &Haushalt, teil_id: i64, ausser: Option<i64>) -> Ergebnis<Cent> {
    Ok(Cent::new(h.conn.query_row(
        "SELECT COALESCE(SUM(w.betrag_cent), 0) FROM erstattung_wirkung w
         WHERE w.teil_id = ?1 AND w.umsatz_id IS NOT ?2",
        params![teil_id, ausser],
        |r| r.get(0),
    )?))
}

// ── Einstellungen ───────────────────────────────────────────────────────────

fn frist_tage(h: &Haushalt) -> Ergebnis<i64> {
    let standard = einstellungen::definition(EINSTELLUNG_FRIST)?
        .standard
        .parse::<i64>()
        .unwrap_or(90);
    Ok(einstellungen::lesen(h, EINSTELLUNG_FRIST)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|t| *t >= 1)
        .unwrap_or(standard))
}

fn automatisch_an(h: &Haushalt) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, EINSTELLUNG_AUTOMATISCH)?.trim() != "nein")
}

// ── Gegenpartei und Ausschlüsse ─────────────────────────────────────────────

/// Bedeutungstragende Wörter einer Gegenpartei („MODEVERSAND BEISPIEL GMBH 0815“ → [modeversand,
/// beispiel]): ohne Rechtsform, Buchungswörter und Zahlen.
fn namenswoerter(gegenpartei: &str) -> Vec<String> {
    super::haendler::falten(gegenpartei)
        .into_iter()
        .filter(|w| {
            w.chars().count() >= 2
                && !w.chars().all(|c| c.is_ascii_digit())
                && !FUELLWOERTER.contains(&w.as_str())
        })
        .collect()
}

/// Gleiche Gegenpartei: gleiche IBAN der Gegenseite oder gleiches erstes Namenswort (mindestens
/// drei Zeichen). So passt „Modeversand Beispiel GmbH“ zu „MODEVERSAND BEISPIEL Gutschrift“.
pub(crate) fn gleiche_gegenpartei(a: &Umsatz, b: &Umsatz) -> bool {
    // Zahlungsdienste (PayPal, Klarna …): Name und IBAN sind bei jedem Händler gleich. Gleiche
    // Gegenpartei ist es nur, wenn beide Texte denselben Händler nennen.
    match (zahlungsdienst(a), zahlungsdienst(b)) {
        (None, None) => {}
        (Some(x), Some(y)) if x == y => return gleicher_haendler_im_text(a, b),
        _ => return false,
    }
    if let (Some(x), Some(y)) = (&a.gegen_iban, &b.gegen_iban) {
        let (x, y) = (crate::auszug::iban_normal(x), crate::auszug::iban_normal(y));
        if !x.is_empty() && x == y {
            return true;
        }
    }
    let (x, y) = (namenswoerter(&a.gegenpartei), namenswoerter(&b.gegenpartei));
    match (x.first(), y.first()) {
        (Some(x), Some(y)) => x.chars().count() >= 3 && x == y,
        _ => false,
    }
}

/// Läuft die Buchung über einen Zahlungsdienst (PayPal, Klarna …)? Dann sagt die Gegenpartei
/// nichts über den Händler.
pub(crate) fn zahlungsdienst(u: &Umsatz) -> Option<&'static str> {
    crate::vorschlaege::einordnen::zahlungsdienst_von(&u.gegenpartei)
}

/// Wörter, die in den Texten eines Zahlungsdienstes bei jedem Händler stehen.
const DIENST_WOERTER: [&str; 30] = [
    "paypal",
    "klarna",
    "europe",
    "sarl",
    "cie",
    "sca",
    "bank",
    "ihr",
    "ihre",
    "ihrem",
    "einkauf",
    "kauf",
    "bei",
    "von",
    "vom",
    "fuer",
    "zahlung",
    "lastschrift",
    "rechnung",
    "bestellung",
    "artikel",
    "kartenzahlung",
    "online",
    "shop",
    "payments",
    "payment",
    "konto",
    "nummer",
    "referenz",
    "rueckzahlung",
];

/// Nennen beide Buchungen eines Zahlungsdienstes denselben Händler? Ein gemeinsames Wort mit
/// mindestens vier Buchstaben in Gegenpartei oder Verwendungszweck, das nicht bei jedem Händler
/// steht („PP.1234.PP . Sportversand Beispiel, Ihr Einkauf bei Sportversand Beispiel“).
fn gleicher_haendler_im_text(a: &Umsatz, b: &Umsatz) -> bool {
    let woerter = |u: &Umsatz| -> HashSet<String> {
        super::haendler::falten(&format!("{} {}", u.gegenpartei, u.zweck))
            .into_iter()
            .filter(|w| {
                w.chars().count() >= 4
                    && w.chars().all(|c| c.is_alphabetic())
                    && !FUELLWOERTER.contains(&w.as_str())
                    && !GUTSCHRIFT_WOERTER.contains(&w.as_str())
                    && !DIENST_WOERTER.contains(&w.as_str())
                    && crate::vorschlaege::einordnen::zahlungsdienst_von(w).is_none()
            })
            .collect()
    };
    let (x, y) = (woerter(a), woerter(b));
    x.intersection(&y).next().is_some()
}

/// Was der Haushalt für die Prüfung braucht (einmal geladen).
struct Umfeld {
    /// Kategorien der Umbuchung (samt Unterkategorien).
    umbuchung: HashSet<i64>,
    /// Kategorien, deren Eingänge nie eine Gutschrift sind.
    nie: HashSet<i64>,
    /// Konten eines Betriebs.
    betriebskonten: HashSet<i64>,
    /// Buchungen, die (ganz oder teilweise) in der EÜR eines Betriebs stehen.
    betriebsbuchungen: HashSet<i64>,
    /// Eingänge, die einer offenen Erstattung unter Verträge zugeordnet sind: Name der Erstattung.
    forderung: HashMap<i64, String>,
    frist: i64,
}

impl Umfeld {
    fn laden(h: &Haushalt) -> Ergebnis<Umfeld> {
        let kategorien = super::alle(h)?;
        let kennung_von = |id: i64| {
            kategorien
                .iter()
                .find(|k| k.id == id)
                .and_then(|k| k.kennung.clone())
        };
        let mit_eltern = |pruef: &dyn Fn(&str) -> bool| -> HashSet<i64> {
            kategorien
                .iter()
                .filter(|k| {
                    k.kennung.as_deref().is_some_and(pruef)
                        || k.eltern_id
                            .and_then(kennung_von)
                            .as_deref()
                            .is_some_and(pruef)
                })
                .map(|k| k.id)
                .collect()
        };
        let umbuchung = mit_eltern(&|k: &str| k == UMBUCHUNG);
        let nie = mit_eltern(&|k: &str| NIE_GUTSCHRIFT.contains(&k));
        let ids = |sql: &str| -> Ergebnis<HashSet<i64>> {
            let mut stmt = h.conn.prepare(sql)?;
            let menge = stmt
                .query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            Ok(menge)
        };
        let betriebskonten = ids("SELECT konto_id FROM betrieb_konto")?;
        let betriebsbuchungen =
            ids("SELECT umsatz_id FROM steuer_zuordnung WHERE ziel = 'betrieb'")?;
        let mut stmt = h.conn.prepare(
            "SELECT e.umsatz_id, f.name FROM forderung_eingang e JOIN forderung f ON f.id = e.forderung_id",
        )?;
        let forderung = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(Umfeld {
            umbuchung,
            nie,
            betriebskonten,
            betriebsbuchungen,
            forderung,
            frist: frist_tage(h)?,
        })
    }

    fn ist_umbuchung(&self, u: &Umsatz) -> bool {
        u.gegenbuchung_id.is_some() || u.kategorie_id.is_some_and(|k| self.umbuchung.contains(&k))
    }

    fn ist_betrieb(&self, u: &Umsatz) -> bool {
        self.betriebskonten.contains(&u.konto_id) || self.betriebsbuchungen.contains(&u.id)
    }

    /// Warum diese Buchung keine Gutschrift sein kann (`None` = sie kann).
    fn gegen_gutschrift(&self, u: &Umsatz) -> Option<String> {
        if u.betrag <= Cent::NULL {
            return Some("Nur ein Geldeingang kann eine Gutschrift sein.".into());
        }
        if self.ist_umbuchung(u) {
            return Some("Umbuchungen zwischen eigenen Konten sind keine Erstattung.".into());
        }
        if self.ist_betrieb(u) {
            return Some(
                "Buchungen eines Betriebs werden nicht mit einem Kauf verbunden; sie zählen in der EÜR."
                    .into(),
            );
        }
        if u.kategorie_id.is_some_and(|k| self.nie.contains(&k)) {
            return Some("Gehalt, Kindergeld, Unterhalt und Zinsen sind keine Erstattung.".into());
        }
        if let Some(name) = self.forderung.get(&u.id) {
            return Some(format!(
                "Dieser Eingang gehört schon zur Erstattung „{name}“ unter Verträge › Erstattungen. Ein Eingang zählt nur einmal."
            ));
        }
        if u.aufgeteilt {
            return Some(
                "Eine aufgeteilte Buchung lässt sich nicht als Gutschrift verbinden.".into(),
            );
        }
        None
    }

    /// Warum diese Buchung kein Kauf sein kann, zu dem eine Gutschrift gehört.
    fn gegen_ausgabe(&self, u: &Umsatz) -> Option<String> {
        if !u.betrag.ist_negativ() {
            return Some("Eine Gutschrift gehört zu einer Ausgabe.".into());
        }
        if self.ist_umbuchung(u) {
            return Some("Umbuchungen zwischen eigenen Konten sind kein Kauf.".into());
        }
        if self.ist_betrieb(u) {
            return Some(
                "Buchungen eines Betriebs werden nicht mit einer Gutschrift verbunden; sie zählen in der EÜR."
                    .into(),
            );
        }
        None
    }
}

fn abgelehnt(h: &Haushalt, gutschrift: i64, ausgabe: Option<i64>) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM erstattung_abgelehnt
           WHERE gutschrift_umsatz_id = ?1 AND (ausgabe_umsatz_id IS NULL OR ausgabe_umsatz_id = ?2))",
        params![gutschrift, ausgabe.unwrap_or(-1)],
        |r| r.get(0),
    )?)
}

/// Verbindung einer Gutschrift (auch eine nicht wirksame): (Ausgabe, Teil, Herkunft).
fn verbindung(
    h: &Haushalt,
    gutschrift: i64,
) -> Ergebnis<Option<(i64, Option<i64>, ErstattungHerkunft)>> {
    Ok(h.conn
        .query_row(
            "SELECT ausgabe_umsatz_id, ausgabe_teil_id, herkunft FROM erstattung WHERE gutschrift_umsatz_id = ?1",
            params![gutschrift],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    ErstattungHerkunft::aus_text(&r.get::<_, String>(2)?),
                ))
            },
        )
        .optional()?)
}

// ── Kandidaten ──────────────────────────────────────────────────────────────

/// Ein möglicher Kauf zu einer Gutschrift.
#[derive(Clone, Debug)]
struct Kauf {
    ausgabe: Umsatz,
    /// Offener Rest (ohne Vorzeichen): Ausgabe minus schon verbundene Gutschriften.
    rest: Cent,
    /// Gleiche Gegenpartei wie die Gutschrift.
    passend: bool,
}

/// Mögliche Käufe zu einer Gutschrift: Ausgaben bis zu `frist` Tage davor (gleicher Tag zählt), mit
/// genug offenem Rest, nicht abgelehnt. `nur_passende`: nur mit gleicher Gegenpartei.
fn kaeufe_zu(h: &Haushalt, um: &Umfeld, g: &Umsatz, nur_passende: bool) -> Ergebnis<Vec<Kauf>> {
    let von = g.datum - Duration::days(um.frist);
    let liste = umsaetze(
        h,
        "u.betrag_cent < 0 AND u.datum BETWEEN ?1 AND ?2 AND u.id <> ?3",
        &[
            datum::iso(von).into(),
            datum::iso(g.datum).into(),
            g.id.into(),
        ],
    )?;
    let mut kaeufe = Vec::new();
    for a in liste {
        if um.gegen_ausgabe(&a).is_some() {
            continue;
        }
        let passend = gleiche_gegenpartei(g, &a);
        if nur_passende && !passend {
            continue;
        }
        let rest = a.betrag.betrag() - erstattet(h, a.id, Some(g.id))?;
        if rest < g.betrag || abgelehnt(h, g.id, Some(a.id))? {
            continue;
        }
        kaeufe.push(Kauf {
            ausgabe: a,
            rest,
            passend,
        });
    }
    // Gleiche Gegenpartei vor anderen, dann der nächste Kauf zuerst.
    kaeufe.sort_by(|x, y| {
        y.passend
            .cmp(&x.passend)
            .then(y.ausgabe.datum.cmp(&x.ausgabe.datum))
            .then(y.ausgabe.id.cmp(&x.ausgabe.id))
    });
    Ok(kaeufe)
}

/// Mögliche Gutschriften zu einer Ausgabe: nicht verbundene Eingänge derselben Gegenpartei bis zu
/// `frist` Tage danach, höchstens so groß wie der offene Rest.
fn gutschriften_zu(h: &Haushalt, um: &Umfeld, a: &Umsatz) -> Ergebnis<Vec<Umsatz>> {
    let bis = a.datum + Duration::days(um.frist);
    let rest = a.betrag.betrag() - erstattet(h, a.id, None)?;
    let liste = umsaetze(
        h,
        "u.betrag_cent > 0 AND u.datum BETWEEN ?1 AND ?2
         AND NOT EXISTS(SELECT 1 FROM erstattung e WHERE e.gutschrift_umsatz_id = u.id)",
        &[datum::iso(a.datum).into(), datum::iso(bis).into()],
    )?;
    let mut aus = Vec::new();
    for g in liste {
        if um.gegen_gutschrift(&g).is_none()
            && gleiche_gegenpartei(&g, a)
            && g.betrag <= rest
            && !abgelehnt(h, g.id, Some(a.id))?
        {
            aus.push(g);
        }
    }
    Ok(aus)
}

// ── Verbinden, lösen, ablehnen ──────────────────────────────────────────────

fn jetzt() -> String {
    zeit_schreiben(OffsetDateTime::now_utc())
}

fn schluessel_vorschlag(gutschrift: i64) -> String {
    format!("{ART_VORSCHLAG}:{gutschrift}")
}

fn kategorie_pfad(h: &Haushalt, id: Option<i64>) -> Ergebnis<String> {
    Ok(match id {
        Some(k) => super::finden(h, k)?.pfad,
        None => "ohne Kategorie".into(),
    })
}

/// Verbindet eine Gutschrift mit einer Ausgabe (bei aufgeteilten Ausgaben mit einem Teil;
/// `None` = der größte). War die Gutschrift schon verbunden, gilt danach die neue Verbindung.
/// Rückgabe: fertige Meldung.
pub fn verbinden(
    h: &Haushalt,
    gutschrift_id: i64,
    ausgabe_id: i64,
    teil_id: Option<i64>,
    herkunft: ErstattungHerkunft,
) -> Ergebnis<String> {
    h.schreibbar()?;
    let g = umsatz(h, gutschrift_id)?;
    let a = umsatz(h, ausgabe_id)?;
    let um = Umfeld::laden(h)?;
    if let Some(grund) = um.gegen_gutschrift(&g) {
        return Err(Fehler::Ungueltig(grund));
    }
    if let Some(grund) = um.gegen_ausgabe(&a) {
        return Err(Fehler::Ungueltig(grund));
    }
    let teile = if a.aufgeteilt {
        aufteilen::teile(h, a.id)?
    } else {
        Vec::new()
    };
    // Größter Teil zuerst (bei Gleichstand der erste) – dieselbe Reihenfolge wie in der Sicht.
    let mut nach_groesse: Vec<&aufteilen::Teil> = teile.iter().collect();
    nach_groesse.sort_by_key(|t| std::cmp::Reverse(t.betrag.betrag()));
    let mut teil_id = teil_id;
    let mut verteilt = false;
    let teil =
        match teil_id {
            Some(t) => Some(*nach_groesse.iter().find(|x| x.id == t).ok_or_else(|| {
                Fehler::Ungueltig("Diesen Teil gibt es bei dem Kauf nicht.".into())
            })?),
            None => match nach_groesse.first().copied() {
                None => None,
                // Größer als jeder einzelne Teil (z. B. alles zurückgeschickt): Die Gutschrift
                // verteilt sich auf alle Teile im Verhältnis ihrer Beträge (Sicht, schema/v39.sql).
                Some(gross) if g.betrag > gross.betrag.betrag() => {
                    verteilt = true;
                    None
                }
                Some(gross) => {
                    // Standard: der größte Teil. Ist dort wegen früherer Gutschriften kein Platz
                    // mehr, der größte Teil, in den sie noch passt (fest vermerkt).
                    let mut wahl = gross;
                    for t in &nach_groesse {
                        if erstattet_im_teil(h, t.id, Some(g.id))? + g.betrag <= t.betrag.betrag() {
                            wahl = t;
                            break;
                        }
                    }
                    if wahl.id != gross.id {
                        teil_id = Some(wahl.id);
                    }
                    Some(wahl)
                }
            },
        };
    // Nie mehr erstattet als ausgegeben – weder für den ganzen Kauf noch für den Teil.
    let schon = erstattet(h, a.id, Some(g.id))?;
    let zusammen = schon + g.betrag;
    if zusammen > a.betrag.betrag() {
        return Err(Fehler::Ungueltig(format!(
            "Zusammen {} Gutschriften wären mehr als der Kauf vom {} ({}). Gehört die Gutschrift vielleicht zu einem anderen Kauf?",
            zusammen.anzeigen(),
            datum::anzeigen(a.datum),
            a.betrag.betrag().anzeigen()
        )));
    }
    if let Some(t) = teil {
        let im_teil = erstattet_im_teil(h, t.id, Some(g.id))? + g.betrag;
        if im_teil > t.betrag.betrag() {
            return Err(Fehler::Ungueltig(format!(
                "Zusammen {} Gutschriften wären mehr als dieser Teil des Kaufs ({}). Bitte einen anderen Teil wählen oder zuerst eine andere Gutschrift dieses Kaufs lösen.",
                im_teil.anzeigen(),
                t.betrag.betrag().anzeigen()
            )));
        }
    }
    let kategorie = teil.map(|t| t.kategorie_id).unwrap_or(a.kategorie_id);
    let zaehlt_in = if verteilt {
        "den Kategorien des Kaufs (anteilig auf seine Teile verteilt)".to_string()
    } else {
        format!("„{}“", kategorie_pfad(h, kategorie)?)
    };
    let vorher = verbindung(h, g.id)?;
    sicher(h, || {
        h.conn.execute(
            "INSERT INTO erstattung(gutschrift_umsatz_id, ausgabe_umsatz_id, ausgabe_teil_id, herkunft, angelegt)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(gutschrift_umsatz_id) DO UPDATE SET ausgabe_umsatz_id = excluded.ausgabe_umsatz_id,
                ausgabe_teil_id = excluded.ausgabe_teil_id, herkunft = excluded.herkunft,
                angelegt = excluded.angelegt, besitz_vermerkt = 0, rueckgabe_vorher = NULL",
            params![g.id, a.id, teil_id, herkunft.als_text(), jetzt()],
        )?;
        if herkunft != ErstattungHerkunft::Automatisch {
            // Wer selbst verbindet, nimmt ein früheres „Nein“ zurück.
            h.conn.execute(
                "DELETE FROM erstattung_abgelehnt WHERE gutschrift_umsatz_id = ?1",
                params![g.id],
            )?;
        }
        // Den angenommenen Vorschlag erledigt `aufgaben::beantworten` selbst.
        if herkunft != ErstattungHerkunft::VorschlagBestaetigt {
            aufgaben::erledigen_per_schluessel(
                h,
                &schluessel_vorschlag(g.id),
                if herkunft == ErstattungHerkunft::Automatisch {
                    Quelle::Automatik
                } else {
                    Quelle::Hand
                },
            )?;
        }
        h.protokollieren(
            if herkunft == ErstattungHerkunft::Automatisch {
                Quelle::Automatik
            } else {
                Quelle::Hand
            },
            "erstattung",
            &format!(
                "Gutschrift {} vom {} ({}) mit dem Kauf vom {} ({}) verbunden – {}",
                g.betrag.anzeigen(),
                datum::anzeigen(g.datum),
                g.gegenpartei.trim(),
                datum::anzeigen(a.datum),
                a.gegenpartei.trim(),
                herkunft.klartext()
            ),
        )?;
        if let Some((alt, _, _)) = vorher
            && alt != a.id
        {
            besitz_nachziehen(h, alt)?;
        }
        besitz_nachziehen(h, a.id)?;
        super::ohne_kategorie_melden(h)?;
        Ok(())
    })?;
    Ok(format!(
        "Gutschrift mit dem Kauf vom {} verbunden. Sie zählt jetzt in {zaehlt_in} und nicht als Einnahme.",
        datum::anzeigen(a.datum)
    ))
}

/// So war eine Gutschrift verbunden, bevor sie gelöst wurde – für „Rückgängig“ in der Meldung.
/// Die Oberfläche hält ihn nur fest und gibt ihn unverändert zurück.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErstattungRueckweg {
    pub ausgabe_id: i64,
    pub teil_id: Option<i64>,
    pub herkunft: ErstattungHerkunft,
}

/// Löst eine Gutschrift von ihrem Kauf. Danach zählt sie wieder für sich (als Einnahme); das Paar
/// wird nicht wieder vorgeschlagen oder automatisch verbunden.
pub fn loesen(h: &Haushalt, gutschrift_id: i64) -> Ergebnis<ErstattungRueckweg> {
    h.schreibbar()?;
    let g = umsatz(h, gutschrift_id)?;
    let (ausgabe_id, teil_id, herkunft) = verbindung(h, gutschrift_id)?.ok_or_else(|| {
        Fehler::Ungueltig("Diese Gutschrift ist mit keinem Kauf verbunden.".into())
    })?;
    sicher(h, || {
        // Hat diese Gutschrift den Gegenstand als zurückgegeben vermerkt, geht der Vermerk an eine
        // andere Gutschrift desselben Kaufs weiter (oder wird beim Nachziehen zurückgenommen).
        let vermerk: Option<(bool, Option<String>)> = h
            .conn
            .query_row(
                "SELECT besitz_vermerkt, rueckgabe_vorher FROM erstattung WHERE gutschrift_umsatz_id = ?1",
                params![gutschrift_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        h.conn.execute(
            "DELETE FROM erstattung WHERE gutschrift_umsatz_id = ?1",
            params![gutschrift_id],
        )?;
        if let Some((true, vorher)) = vermerk {
            h.conn.execute(
                "UPDATE erstattung SET besitz_vermerkt = 1, rueckgabe_vorher = ?2
                 WHERE id = (SELECT MAX(id) FROM erstattung WHERE ausgabe_umsatz_id = ?1)",
                params![ausgabe_id, vorher],
            )?;
            let weitergegeben: bool = h.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM erstattung WHERE ausgabe_umsatz_id = ?1)",
                params![ausgabe_id],
                |r| r.get(0),
            )?;
            if !weitergegeben {
                rueckgabe_zuruecknehmen(h, ausgabe_id, vorher.as_deref())?;
            }
        }
        h.conn.execute(
            "INSERT OR IGNORE INTO erstattung_abgelehnt(gutschrift_umsatz_id, ausgabe_umsatz_id, angelegt)
             VALUES (?1, ?2, ?3)",
            params![gutschrift_id, ausgabe_id, jetzt()],
        )?;
        h.protokollieren(
            Quelle::Hand,
            "erstattung",
            &format!(
                "Gutschrift {} vom {} ({}) vom Kauf gelöst",
                g.betrag.anzeigen(),
                datum::anzeigen(g.datum),
                g.gegenpartei.trim()
            ),
        )?;
        besitz_nachziehen(h, ausgabe_id)?;
        super::ohne_kategorie_melden(h)?;
        Ok(())
    })?;
    Ok(ErstattungRueckweg {
        ausgabe_id,
        teil_id,
        herkunft,
    })
}

/// „Rückgängig“ nach dem Lösen: verbindet wieder wie vorher (gleicher Kauf, Teil, Herkunft).
pub fn zuruecknehmen(
    h: &Haushalt,
    gutschrift_id: i64,
    rueckweg: &ErstattungRueckweg,
) -> Ergebnis<String> {
    h.schreibbar()?;
    h.conn.execute(
        "DELETE FROM erstattung_abgelehnt WHERE gutschrift_umsatz_id = ?1 AND ausgabe_umsatz_id = ?2",
        params![gutschrift_id, rueckweg.ausgabe_id],
    )?;
    let teil = match rueckweg.teil_id {
        Some(t)
            if aufteilen::teile(h, rueckweg.ausgabe_id)?
                .iter()
                .any(|x| x.id == t) =>
        {
            Some(t)
        }
        _ => None,
    };
    verbinden(
        h,
        gutschrift_id,
        rueckweg.ausgabe_id,
        teil,
        rueckweg.herkunft,
    )
}

/// „Keine Erstattung“ (`ausgabe = None`) oder „gehört nicht zu diesem Kauf“: Das kommt nicht wieder.
pub fn ablehnen(h: &Haushalt, gutschrift_id: i64, ausgabe_id: Option<i64>) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT OR IGNORE INTO erstattung_abgelehnt(gutschrift_umsatz_id, ausgabe_umsatz_id, angelegt)
         VALUES (?1, ?2, ?3)",
        params![gutschrift_id, ausgabe_id, jetzt()],
    )?;
    Ok(())
}

// ── Besitz: Rückgabe erledigt ───────────────────────────────────────────────

/// Kauf unter Besitz, dessen Zahlung diese Ausgabe ist: (Id, Rückgabe-Stand).
fn kauf_zur_zahlung(h: &Haushalt, ausgabe_id: i64) -> Ergebnis<Option<(i64, Option<String>)>> {
    Ok(h.conn
        .query_row(
            "SELECT id, rueckgabe FROM kauf WHERE umsatz_id = ?1 AND zahlung = 'verknuepft' ORDER BY id LIMIT 1",
            params![ausgabe_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn rueckgabe_zuruecknehmen(h: &Haushalt, ausgabe_id: i64, vorher: Option<&str>) -> Ergebnis<()> {
    if let Some((kauf, stand)) = kauf_zur_zahlung(h, ausgabe_id)?
        && stand.as_deref() == Some("zurueckgegeben")
    {
        crate::besitz::rueckgabe_setzen(h, kauf, vorher)?;
    }
    Ok(())
}

/// Ist die Zahlung eines Gegenstands unter Besitz ganz erstattet, gilt er als zurückgegeben (die
/// Rückgabefrist ist erledigt). Wird eine Gutschrift gelöst und ist er nicht mehr ganz erstattet,
/// kommt der vorige Stand zurück. Was ein Mensch danach selbst ändert, bleibt.
pub(crate) fn besitz_nachziehen(h: &Haushalt, ausgabe_id: i64) -> Ergebnis<()> {
    let Some((kauf, stand)) = kauf_zur_zahlung(h, ausgabe_id)? else {
        return Ok(());
    };
    let Ok(a) = umsatz(h, ausgabe_id) else {
        return Ok(());
    };
    let wie = Erstattet::aus(a.betrag.betrag(), erstattet(h, ausgabe_id, None)?);
    let vermerkt: Option<(i64, Option<String>)> = h
        .conn
        .query_row(
            "SELECT id, rueckgabe_vorher FROM erstattung WHERE ausgabe_umsatz_id = ?1 AND besitz_vermerkt = 1",
            params![ausgabe_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match (wie, vermerkt) {
        (Erstattet::Ganz, None) if stand.as_deref() != Some("zurueckgegeben") => {
            crate::besitz::rueckgabe_setzen(h, kauf, Some("zurueckgegeben"))?;
            h.conn.execute(
                "UPDATE erstattung SET besitz_vermerkt = 1, rueckgabe_vorher = ?2
                 WHERE id = (SELECT MAX(id) FROM erstattung WHERE ausgabe_umsatz_id = ?1)",
                params![ausgabe_id, stand],
            )?;
        }
        (Erstattet::Ganz, _) => {}
        (_, Some((id, vorher))) => {
            if stand.as_deref() == Some("zurueckgegeben") {
                crate::besitz::rueckgabe_setzen(h, kauf, vorher.as_deref())?;
            }
            h.conn.execute(
                "UPDATE erstattung SET besitz_vermerkt = 0, rueckgabe_vorher = NULL WHERE id = ?1",
                params![id],
            )?;
        }
        _ => {}
    }
    Ok(())
}

/// Vermerk für einen Gegenstand unter Besitz, dessen Zahlung diese Ausgabe ist:
/// „teilweise erstattet: 30,00 € (Gutschrift vom 17.11.2026)“ bzw. „ganz erstattet: …“.
pub fn vermerk_fuer_zahlung(h: &Haushalt, ausgabe_id: i64) -> Ergebnis<Option<String>> {
    let Some(liste) = gutschriften_je_ausgabe(h)?.remove(&ausgabe_id) else {
        return Ok(None);
    };
    let a = umsatz(h, ausgabe_id)?;
    let summe: Cent = liste.iter().map(|x| x.1).sum();
    let tage: Vec<String> = liste.iter().map(|x| datum::anzeigen(x.2)).collect();
    let wie = match Erstattet::aus(a.betrag.betrag(), summe) {
        Erstattet::Ganz => "ganz erstattet",
        Erstattet::Teilweise => "teilweise erstattet",
        Erstattet::Nichts => return Ok(None),
    };
    Ok(Some(format!(
        "{wie}: {} ({} vom {})",
        summe.anzeigen(),
        if liste.len() == 1 {
            "Gutschrift"
        } else {
            "Gutschriften"
        },
        tage.join(", ")
    )))
}

// ── Nach dem Einlesen ───────────────────────────────────────────────────────

/// Läuft am Ende der Kette nach dem Buchen: eindeutige Paare automatisch verbinden, uneindeutige
/// als Vorschlag in „Zu erledigen“. Geprüft werden neue Eingänge und – für neue Ausgaben – noch
/// nicht verbundene Eingänge derselben Gegenpartei danach (falls die Gutschrift zuerst kam).
/// Mehrfach aufrufbar: eine Gutschrift wird nie zweimal verbunden.
pub fn erkennen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<usize> {
    h.schreibbar()?;
    aufraeumen(h)?;
    // Eine offene Erstattung unter Verträge geht vor: Sie ist ausdrücklich erwartet.
    crate::vertraege::forderungen::eingaenge_zuordnen(h, Some(neue_umsaetze))?;
    let um = Umfeld::laden(h)?;
    let neue = umsaetze_mit_ids(h, neue_umsaetze)?;
    let mut pruefen: Vec<Umsatz> = Vec::new();
    let mut gesehen = HashSet::new();
    for u in &neue {
        if u.betrag > Cent::NULL {
            if gesehen.insert(u.id) {
                pruefen.push(u.clone());
            }
        } else if um.gegen_ausgabe(u).is_none() {
            for g in gutschriften_zu(h, &um, u)? {
                if gesehen.insert(g.id) {
                    pruefen.push(g);
                }
            }
        }
    }
    pruefen.sort_by(|a, b| a.datum.cmp(&b.datum).then(a.id.cmp(&b.id)));
    let automatisch = automatisch_an(h)?;
    let mut verbunden = 0;
    for g in pruefen {
        if um.gegen_gutschrift(&g).is_some()
            || g.stufe == "vorgemerkt"
            || verbindung(h, g.id)?.is_some()
            || abgelehnt(h, g.id, None)?
        {
            continue;
        }
        let kaeufe = kaeufe_zu(h, &um, &g, true)?;
        if kaeufe.is_empty() {
            continue;
        }
        // Über einen Zahlungsdienst wird nie automatisch verbunden: Derselbe Händlername im Text
        // ist ein Hinweis, kein Beleg – der Mensch entscheidet über den Vorschlag.
        let eindeutig = kaeufe.len() == 1
            && kaeufe[0].ausgabe.betrag.betrag() == g.betrag
            && kaeufe[0].rest == g.betrag
            && zahlungsdienst(&g).is_none();
        if automatisch && eindeutig {
            verbinden(
                h,
                g.id,
                kaeufe[0].ausgabe.id,
                None,
                ErstattungHerkunft::Automatisch,
            )?;
            verbunden += 1;
        } else {
            vorschlag_melden(h, &g, &kaeufe)?;
        }
    }
    Ok(verbunden)
}

/// Verbindungen zu Buchungen, die es nicht mehr gibt (entfallene Vormerkung), entfernen.
fn aufraeumen(h: &Haushalt) -> Ergebnis<()> {
    h.conn.execute(
        "DELETE FROM erstattung WHERE gutschrift_umsatz_id NOT IN (SELECT id FROM umsatz)
            OR ausgabe_umsatz_id NOT IN (SELECT id FROM umsatz)",
        [],
    )?;
    Ok(())
}

fn tag_kurz(t: Tag, bezug: Tag) -> String {
    if t.year() == bezug.year() {
        datum::anzeigen_kurz(t)
    } else {
        datum::anzeigen(t)
    }
}

fn gegenpartei_text(u: &Umsatz) -> String {
    if u.gegenpartei.trim().is_empty() {
        "ohne Gegenpartei".into()
    } else {
        u.gegenpartei.trim().to_string()
    }
}

/// Vorschlag in „Zu erledigen“: „Gutschrift 30,00 € von Sportversand Beispiel – gehört sie zum
/// Kauf vom 05.11.?“ mit „Verbinden“ (bzw. je Kauf ein Knopf), „Keine Erstattung“ und dem Sprung
/// „Andere Buchung wählen“ (Buchungsdialog).
fn vorschlag_melden(h: &Haushalt, g: &Umsatz, kaeufe: &[Kauf]) -> Ergebnis<()> {
    let k: Vec<&Kauf> = kaeufe.iter().take(ANTWORTEN_HOECHSTENS).collect();
    let titel = match k.as_slice() {
        [eins] => format!(
            "Gutschrift {} von {} – gehört sie zum Kauf vom {}?",
            g.betrag.anzeigen(),
            gegenpartei_text(g),
            tag_kurz(eins.ausgabe.datum, g.datum)
        ),
        _ => format!(
            "Gutschrift {} von {} – zu welchem Kauf gehört sie?",
            g.betrag.anzeigen(),
            gegenpartei_text(g)
        ),
    };
    let mut saetze = Vec::new();
    for x in &k {
        saetze.push(format!(
            "Kauf vom {} über {}{}",
            datum::anzeigen(x.ausgabe.datum),
            x.ausgabe.betrag.betrag().anzeigen(),
            if x.rest < x.ausgabe.betrag.betrag() {
                format!(" (noch {} nicht erstattet)", x.rest.anzeigen())
            } else {
                String::new()
            }
        ));
    }
    let text = format!(
        "{}. Verbunden zählt die Gutschrift in der Kategorie des Kaufs und nicht als Einnahme.",
        saetze.join("; ")
    );
    let mut antworten: Vec<Antwort> = k
        .iter()
        .map(|x| Antwort {
            kennung: format!("kauf:{}", x.ausgabe.id),
            text: if k.len() == 1 {
                "Verbinden".into()
            } else {
                format!("Kauf vom {}", tag_kurz(x.ausgabe.datum, g.datum))
            },
        })
        .collect();
    antworten.push(Antwort {
        kennung: "keine".into(),
        text: "Keine Erstattung".into(),
    });
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel_vorschlag(g.id),
            art: ART_VORSCHLAG,
            titel: &titel,
            text: &text,
            wichtig: false,
            faellig: None,
            bezug: Some(Bezug {
                art: "umsatz".into(),
                id: g.id,
            }),
            antworten,
        },
        false,
    )?;
    Ok(())
}

/// Antwort auf einen Vorschlag: „kauf:<Id>“ verbindet, „keine“ lehnt ab (kommt nicht wieder).
pub(crate) fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    let Some(gutschrift) = aufgabe.bezug.as_ref().map(|b| b.id) else {
        return Ok(());
    };
    match antwort {
        Some("keine") => ablehnen(h, gutschrift, None),
        Some(a) => {
            let ausgabe: i64 = a
                .strip_prefix("kauf:")
                .and_then(|x| x.parse().ok())
                .ok_or_else(|| Fehler::Ungueltig("Diese Antwort passt nicht zur Frage.".into()))?;
            verbinden(
                h,
                gutschrift,
                ausgabe,
                None,
                ErstattungHerkunft::VorschlagBestaetigt,
            )?;
            Ok(())
        }
        None => Ok(()),
    }
}

/// Für „Zu erledigen“: Vorschläge, die sich erledigt haben (Gutschrift inzwischen verbunden, kein
/// Kauf passt mehr, Buchung entfallen), schließen; Rückgabe-Vermerke unter Besitz nachziehen
/// (ein Kauf kann erst nach der Gutschrift mit seiner Zahlung verknüpft worden sein).
pub fn aufgaben_aktualisieren(h: &Haushalt) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let um = Umfeld::laden(h)?;
    for a in aufgaben::offene(h)?
        .into_iter()
        .filter(|a| a.art == ART_VORSCHLAG)
    {
        let Some(id) = a.bezug.as_ref().map(|b| b.id) else {
            continue;
        };
        let offen = match umsatz(h, id) {
            Ok(g) => {
                um.gegen_gutschrift(&g).is_none()
                    && verbindung(h, id)?.is_none()
                    && !kaeufe_zu(h, &um, &g, true)?.is_empty()
            }
            Err(_) => false,
        };
        if !offen {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    let mut stmt = h
        .conn
        .prepare("SELECT DISTINCT ausgabe_umsatz_id FROM erstattung")?;
    let ausgaben: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for a in ausgaben {
        besitz_nachziehen(h, a)?;
    }
    Ok(())
}

// ── Für die Buchungsliste und den Buchungsdialog ────────────────────────────

/// Zeichen in der Buchungsliste: „erstattet“, „teilweise erstattet“ oder „Erstattung“.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ErstattungMarke {
    /// „erstattet“, „teilweise“ (Ausgaben) oder „gutschrift“ (verbundene Gutschrift).
    pub art: String,
    /// Kurz im Zeichen.
    pub kurz: String,
    /// Ausgeschrieben für Hinweis und Vorleseprogramme.
    pub text: String,
}

/// Was Liste und Filter über Erstattungen wissen müssen (einmal geladen).
pub(crate) struct Stand {
    wirkungen: HashMap<i64, Wirkung>,
    je_ausgabe: HashMap<i64, Vec<GutschriftEintrag>>,
    um: Umfeld,
}

impl Stand {
    pub(crate) fn laden(h: &Haushalt) -> Ergebnis<Stand> {
        Ok(Stand {
            wirkungen: wirkungen(h)?,
            je_ausgabe: gutschriften_je_ausgabe(h)?,
            um: Umfeld::laden(h)?,
        })
    }

    pub(crate) fn wirkung(&self, gutschrift: i64) -> Option<&Wirkung> {
        self.wirkungen.get(&gutschrift)
    }

    /// Beteiligt an einer Erstattung (Ausgabe mit Gutschrift oder verbundene Gutschrift)?
    pub(crate) fn beteiligt(&self, id: i64) -> bool {
        self.wirkungen.contains_key(&id) || self.je_ausgabe.contains_key(&id)
    }

    /// Eingang, der nach einer Gutschrift aussieht, aber mit keinem Kauf verbunden ist: Wörter wie
    /// „Gutschrift“, „Retoure“, „Erstattung“ im Text, eine Ausgaben-Kategorie oder ein passender
    /// Kauf derselben Gegenpartei in der Frist.
    pub(crate) fn gutschrift_ohne_kauf(
        &self,
        h: &Haushalt,
        u: &Umsatz,
        kategorien: &[super::Kategorie],
    ) -> Ergebnis<bool> {
        if self.wirkungen.contains_key(&u.id) || self.um.gegen_gutschrift(u).is_some() {
            return Ok(false);
        }
        let woerter: Vec<String> =
            super::haendler::falten(&format!("{} {}", u.gegenpartei, u.zweck));
        if woerter
            .iter()
            .any(|w| GUTSCHRIFT_WOERTER.iter().any(|g| w.starts_with(g)))
        {
            return Ok(true);
        }
        let ausgaben_kategorie = u
            .kategorie_id
            .and_then(|k| kategorien.iter().find(|x| x.id == k))
            .is_some_and(|k| k.richtung == "ausgabe");
        if ausgaben_kategorie {
            return Ok(true);
        }
        Ok(!kaeufe_zu(h, &self.um, u, true)?.is_empty())
    }

    pub(crate) fn marke(&self, u: &Umsatz) -> Option<ErstattungMarke> {
        if let Some(w) = self.wirkungen.get(&u.id) {
            return Some(ErstattungMarke {
                art: "gutschrift".into(),
                kurz: "Erstattung".into(),
                text: format!(
                    "Erstattung zum Kauf vom {} – zählt in dessen Kategorie, nicht als Einnahme",
                    datum::anzeigen(w.ausgabe_datum)
                ),
            });
        }
        let liste = self.je_ausgabe.get(&u.id)?;
        let summe: Cent = liste.iter().map(|x| x.1).sum();
        match Erstattet::aus(u.betrag.betrag(), summe) {
            Erstattet::Ganz => Some(ErstattungMarke {
                art: "erstattet".into(),
                kurz: "erstattet".into(),
                text: format!("ganz erstattet: {}", summe.anzeigen()),
            }),
            Erstattet::Teilweise => Some(ErstattungMarke {
                art: "teilweise".into(),
                kurz: "teils erstattet".into(),
                text: format!(
                    "teilweise erstattet: {} von {}",
                    summe.anzeigen(),
                    u.betrag.betrag().anzeigen()
                ),
            }),
            Erstattet::Nichts => None,
        }
    }
}

/// Eine Gutschrift an einer Ausgabe (oder die eine Verbindung einer Gutschrift).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ErstattungZeile {
    pub gutschrift_id: i64,
    pub ausgabe_id: i64,
    /// „Gutschrift vom 12.11.2026 · Modeversand Beispiel“ bzw. „Kauf vom 03.11.2026 · …“
    pub text: String,
    pub betrag: BetragAnzeige,
    /// „automatisch verbunden“, „Vorschlag bestätigt“, „von Hand verbunden“.
    pub herkunft: String,
}

/// Ein möglicher Partner zum Verbinden (ein Klick verbindet).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ErstattungKandidat {
    pub gutschrift_id: i64,
    pub ausgabe_id: i64,
    /// Teil einer aufgeteilten Ausgabe; `None` = ganze Ausgabe.
    pub teil_id: Option<i64>,
    pub text: String,
    pub betrag: BetragAnzeige,
    /// Gleiche Gegenpartei (sonst „weitere Ausgaben“).
    pub passend: bool,
}

/// Abschnitt „Erstattung“ im Buchungsdialog.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ErstattungAngabe {
    /// „gutschrift“ oder „ausgabe“.
    pub rolle: String,
    /// Kurz: „Gehört zum Kauf vom 03.11.2026“, „Teilweise erstattet: 30,00 € von 80,00 €“ …
    pub wert: String,
    pub notiz: String,
    pub verbunden: bool,
    /// Verbundene Gutschriften (bei einer Gutschrift: ihre eine Verbindung), je mit „Lösen“.
    pub zeilen: Vec<ErstattungZeile>,
    /// Bei einer Ausgabe mit Gutschriften: Kauf nach Erstattungen (Kennzahl mit Rechenweg).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub netto: Option<Kennzahl>,
    /// Zum Verbinden (bei einer verbundenen Gutschrift: andere Teile derselben Ausgabe).
    pub kandidaten: Vec<ErstattungKandidat>,
    /// Warum hier nichts verbunden werden kann – sichtbar, nicht hinter „?“.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hinweis: Option<String>,
}

fn konto_name(h: &Haushalt, id: i64) -> Ergebnis<String> {
    Ok(h.conn
        .query_row("SELECT name FROM konto WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_default())
}

/// Kandidaten-Zeilen für eine Ausgabe (je Teil eine, größter Teil zuerst).
fn kandidat_zeilen(
    h: &Haushalt,
    g: &Umsatz,
    a: &Umsatz,
    passend: bool,
    nur_andere_teile_als: Option<Option<i64>>,
) -> Ergebnis<Vec<ErstattungKandidat>> {
    let grund = format!(
        "{} · {} · {}",
        datum::anzeigen(a.datum),
        gegenpartei_text(a),
        konto_name(h, a.konto_id)?
    );
    let betrag = BetragAnzeige::from(a.betrag);
    if !a.aufgeteilt {
        return Ok(vec![ErstattungKandidat {
            gutschrift_id: g.id,
            ausgabe_id: a.id,
            teil_id: None,
            text: grund,
            betrag,
            passend,
        }]);
    }
    let mut teile = aufteilen::teile(h, a.id)?;
    teile.sort_by(|x, y| {
        y.betrag
            .betrag()
            .cmp(&x.betrag.betrag())
            .then(x.id.cmp(&y.id))
    });
    let gross = teile.first().map(|t| t.id);
    let mut aus = Vec::new();
    // Größer als jeder einzelne Teil: nur der ganze Kauf kommt in Frage (anteilig auf alle Teile).
    if teile.first().is_some_and(|t| g.betrag > t.betrag.betrag()) {
        if nur_andere_teile_als.is_none() {
            aus.push(ErstattungKandidat {
                gutschrift_id: g.id,
                ausgabe_id: a.id,
                teil_id: None,
                text: format!("{grund} · ganzer Kauf (anteilig auf alle Teile)"),
                betrag,
                passend,
            });
        }
        return Ok(aus);
    }
    for t in &teile {
        if let Some(jetzt) = nur_andere_teile_als
            && jetzt.or(gross) == Some(t.id)
        {
            continue;
        }
        // In einen kleineren Teil passt die Gutschrift nicht.
        if t.betrag.betrag() < g.betrag {
            continue;
        }
        let name = if t.notiz.trim().is_empty() {
            kategorie_pfad(h, t.kategorie_id)?
        } else {
            format!(
                "{} ({})",
                t.notiz.trim(),
                kategorie_pfad(h, t.kategorie_id)?
            )
        };
        aus.push(ErstattungKandidat {
            gutschrift_id: g.id,
            ausgabe_id: a.id,
            teil_id: Some(t.id),
            text: format!("{grund} · Teil: {name}"),
            betrag: BetragAnzeige::from(t.betrag),
            passend,
        });
    }
    Ok(aus)
}

fn netto_kennzahl(a: &Umsatz, liste: &[GutschriftEintrag]) -> Kennzahl {
    let mut rechenweg = vec![RechenZeile {
        text: format!("Kauf vom {}", datum::anzeigen(a.datum)),
        betrag: a.betrag.into(),
    }];
    for (_, b, t, _) in liste {
        rechenweg.push(RechenZeile {
            text: format!("davon erstattet: Gutschrift vom {}", datum::anzeigen(*t)),
            betrag: (*b).into(),
        });
    }
    let summe = a.betrag + liste.iter().map(|x| x.1).sum::<Cent>();
    Kennzahl {
        schluessel: format!("erstattung:netto:{}", a.id),
        titel: "Kauf nach Erstattungen".into(),
        betrag: summe.into(),
        rechenweg,
        untertitel: None,
    }
}

/// Abschnitt „Erstattung“ für den Buchungsdialog; `None`, wenn er nichts zu sagen hat.
pub fn angabe(h: &Haushalt, id: i64) -> Ergebnis<Option<ErstattungAngabe>> {
    let u = umsatz(h, id)?;
    let um = Umfeld::laden(h)?;
    if u.betrag > Cent::NULL {
        return gutschrift_angabe(h, &um, &u).map(Some);
    }
    if u.betrag.ist_negativ() {
        return ausgabe_angabe(h, &um, &u);
    }
    Ok(None)
}

fn gutschrift_angabe(h: &Haushalt, um: &Umfeld, g: &Umsatz) -> Ergebnis<ErstattungAngabe> {
    let leer = |wert: String, hinweis: Option<String>| ErstattungAngabe {
        rolle: "gutschrift".into(),
        wert,
        notiz: String::new(),
        verbunden: false,
        zeilen: Vec::new(),
        netto: None,
        kandidaten: Vec::new(),
        hinweis,
    };
    if let Some(grund) = um.gegen_gutschrift(g) {
        // Eine noch gespeicherte, aber nicht mehr wirksame Verbindung zeigen, damit man sie löst.
        let mut a = leer("Kein Kauf verbunden.".into(), Some(grund));
        if let Some((ausgabe, _, herkunft)) = verbindung(h, g.id)?
            && let Ok(x) = umsatz(h, ausgabe)
        {
            a.wert = format!(
                "Mit dem Kauf vom {} verbunden – zählt nicht",
                datum::anzeigen(x.datum)
            );
            a.zeilen.push(ErstattungZeile {
                gutschrift_id: g.id,
                ausgabe_id: x.id,
                text: format!(
                    "Kauf vom {} · {}",
                    datum::anzeigen(x.datum),
                    gegenpartei_text(&x)
                ),
                betrag: x.betrag.into(),
                herkunft: herkunft.klartext().into(),
            });
            a.verbunden = true;
        }
        return Ok(a);
    }
    if let Some(w) = wirkungen(h)?.remove(&g.id) {
        let a = umsatz(h, w.ausgabe_id)?;
        let teil_text = match w.teil_id {
            Some(t) => aufteilen::teile(h, a.id)?
                .into_iter()
                .find(|x| x.id == t)
                .map(|x| {
                    if x.notiz.trim().is_empty() {
                        String::new()
                    } else {
                        format!(", Teil „{}“", x.notiz.trim())
                    }
                })
                .unwrap_or_default(),
            None => String::new(),
        };
        let kandidaten = if a.aufgeteilt {
            kandidat_zeilen(h, g, &a, true, Some(w.teil_id))?
        } else {
            Vec::new()
        };
        return Ok(ErstattungAngabe {
            rolle: "gutschrift".into(),
            wert: format!(
                "Gehört zum Kauf vom {} · {}",
                datum::anzeigen(a.datum),
                gegenpartei_text(&a)
            ),
            notiz: if w.verteilt() {
                format!(
                    "{} · zählt anteilig in den Kategorien des Kaufs (auf seine {} Teile verteilt), nicht als Einnahme",
                    w.herkunft.klartext(),
                    w.anteile.len()
                )
            } else {
                format!(
                    "{} · zählt in „{}“{teil_text}, nicht als Einnahme",
                    w.herkunft.klartext(),
                    kategorie_pfad(h, w.kategorie_id)?
                )
            },
            verbunden: true,
            zeilen: vec![ErstattungZeile {
                gutschrift_id: g.id,
                ausgabe_id: a.id,
                text: format!(
                    "Kauf vom {} · {}",
                    datum::anzeigen(a.datum),
                    gegenpartei_text(&a)
                ),
                betrag: a.betrag.into(),
                herkunft: w.herkunft.klartext().into(),
            }],
            netto: None,
            kandidaten,
            hinweis: None,
        });
    }
    let mut kandidaten = Vec::new();
    for k in kaeufe_zu(h, um, g, false)? {
        if kandidaten.len() >= KANDIDATEN_HOECHSTENS {
            break;
        }
        kandidaten.extend(kandidat_zeilen(h, g, &k.ausgabe, k.passend, None)?);
    }
    let passende = kandidaten.iter().filter(|k| k.passend).count();
    let wert = if kandidaten.is_empty() {
        format!(
            "Kein Kauf verbunden. In den {} Tagen davor passt keine Ausgabe.",
            um.frist
        )
    } else if passende > 0 {
        "Kein Kauf verbunden. Es gibt passende Käufe derselben Gegenpartei.".into()
    } else {
        "Kein Kauf verbunden.".into()
    };
    let mut a = leer(wert, None);
    a.notiz =
        "Verbunden zählt eine Gutschrift in der Kategorie des Kaufs und nicht als Einnahme.".into();
    a.kandidaten = kandidaten;
    Ok(a)
}

fn ausgabe_angabe(h: &Haushalt, um: &Umfeld, a: &Umsatz) -> Ergebnis<Option<ErstattungAngabe>> {
    if um.gegen_ausgabe(a).is_some() {
        return Ok(None);
    }
    let liste = gutschriften_je_ausgabe(h)?
        .remove(&a.id)
        .unwrap_or_default();
    let kandidaten: Vec<ErstattungKandidat> = gutschriften_zu(h, um, a)?
        .into_iter()
        .take(KANDIDATEN_HOECHSTENS)
        .map(|g| ErstattungKandidat {
            gutschrift_id: g.id,
            ausgabe_id: a.id,
            teil_id: None,
            text: format!(
                "Gutschrift vom {} · {}",
                datum::anzeigen(g.datum),
                gegenpartei_text(&g)
            ),
            betrag: g.betrag.into(),
            passend: true,
        })
        .collect();
    if liste.is_empty() && kandidaten.is_empty() {
        return Ok(None);
    }
    let summe: Cent = liste.iter().map(|x| x.1).sum();
    let wert = match Erstattet::aus(a.betrag.betrag(), summe) {
        Erstattet::Ganz => format!("Ganz erstattet: {}", summe.anzeigen()),
        Erstattet::Teilweise => format!(
            "Teilweise erstattet: {} von {}",
            summe.anzeigen(),
            a.betrag.betrag().anzeigen()
        ),
        Erstattet::Nichts => "Noch keine Gutschrift verbunden.".into(),
    };
    let mut zeilen = Vec::new();
    for (g, b, t, herkunft) in &liste {
        let gu = umsatz(h, *g)?;
        zeilen.push(ErstattungZeile {
            gutschrift_id: *g,
            ausgabe_id: a.id,
            text: format!(
                "Gutschrift vom {} · {}",
                datum::anzeigen(*t),
                gegenpartei_text(&gu)
            ),
            betrag: (*b).into(),
            herkunft: herkunft.klartext().into(),
        });
    }
    Ok(Some(ErstattungAngabe {
        rolle: "ausgabe".into(),
        wert,
        notiz: if liste.is_empty() {
            "Passende Gutschriften derselben Gegenpartei sind da.".into()
        } else {
            "Gutschriften zählen in der Kategorie dieses Kaufs, im Monat der Gutschrift.".into()
        },
        verbunden: !liste.is_empty(),
        netto: (!liste.is_empty()).then(|| netto_kennzahl(a, &liste)),
        zeilen,
        kandidaten,
        hinweis: None,
    }))
}

#[cfg(test)]
#[path = "erstattungen_tests.rs"]
mod pruefung;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namenswoerter_ohne_rechtsform_und_zahlen() {
        assert_eq!(
            namenswoerter("MODEVERSAND BEISPIEL GMBH 0815"),
            ["modeversand", "beispiel"]
        );
        assert_eq!(
            namenswoerter("Modeversand Beispiel Gutschrift"),
            ["modeversand", "beispiel"]
        );
        assert!(namenswoerter("12345").is_empty());
    }
}
