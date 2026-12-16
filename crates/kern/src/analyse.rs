//! Schritt 10 · I: Analyse im Hintergrund – „Aufgefallen“ auf dem Start.
//!
//! Das Programm sucht **selbst und nach festen Regeln** nach Auffälligem ([`suchen`]): Ausreißer,
//! Trends, Preiserhöhungen, nahende Fristen und Prognosen. Jeder Fund hat einen stabilen
//! Schlüssel, eine Kennzahl mit Rechenweg, seine Zahlen als Liste, ein Sprungziel und ein Gewicht.
//! Die KI rechnet nichts: Ist sie angebunden, ordnet sie die Funde, formuliert Titel und ein bis
//! zwei Sätze, fasst Ähnliches zusammen und schlägt Folgefragen vor ([`ki`]) – jede Zahl ihrer
//! Texte wird gegen die Zahlen des Fundes geprüft, sonst gilt der feste Text. Ohne KI stehen die
//! festen Texte in der Reihenfolge des Gewichts da.
//!
//! **Wann:** [`faellig`] – beim ersten Start des Tages und sobald Buchungen dazugekommen sind
//! (nach dem Einlesen). [`lauf`] arbeitet in kurzen Schritten ([`crate::hintergrund::Zugriff`]):
//! suchen und speichern, dann – ohne den Haushalt zu sperren – die KI fragen
//! ([`crate::ki::vorabruf`]). „Abbrechen“ wirkt nach dem laufenden Schritt; die Funde stehen dann
//! mit festen Texten da.
//!
//! **Status:** neu → gesehen („Ansehen“), später (bis zu einem Tag ausgeblendet) oder nicht
//! interessant. „Nicht interessant“ senkt das Gewicht aller Funde derselben Art
//! ([`ABZUG_JE_ABLEHNUNG`] je Rückmeldung der letzten [`ABLEHNUNG_ZAEHLT_TAGE`] Tage, höchstens
//! [`ABZUG_HOECHSTENS`]); unter [`MINDEST_GEWICHT`] wird ein Fund nicht mehr gezeigt.
//!
//! **Zahlen:** Gespeichert wird der Stand des letzten Laufs (die Kachel nennt den Tag). Die
//! Kennzahlen heißen `analyse:<Schlüssel des Fundes>`.

pub mod ki;
pub mod suchen;
#[cfg(test)]
mod tests;

use crate::auswertung::abfrage::Abfrage;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::hintergrund::{Fortschritt, Stand, Zugriff};
use crate::ki::protokoll;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

/// Titel der Arbeit in der Statusanzeige.
pub const TITEL: &str = "Analyse im Hintergrund";
/// Kennung der Start-Kachel.
pub const KACHEL: &str = "aufgefallen";
/// Name der Aktion im KI-Protokoll.
pub const KI_AKTION: &str = "analyse";

/// Hintergrund-Analyse an oder aus.
pub const EINSTELLUNG_AKTIV: &str = "ki.analyse";
/// Auch mit einem Anbieter, der Geld kostet, formulieren lassen (Standard: nein).
pub const EINSTELLUNG_BEI_KOSTEN: &str = "ki.analyse_bei_kosten";
/// Kleinere Unterschiede werden nicht gemeldet (Cent).
pub const EINSTELLUNG_MINDESTENS: &str = "ki.analyse_mindestens_cent";
/// Ausreißer im Monat: ab so viel Prozent des Üblichen.
pub const EINSTELLUNG_AUSREISSER: &str = "ki.analyse_ausreisser_prozent";
/// Trend: so viele Monate in Folge.
pub const EINSTELLUNG_TREND: &str = "ki.analyse_trend_monate";
/// Fristen: so viele Tage im Voraus.
pub const EINSTELLUNG_FRISTEN: &str = "ki.analyse_fristen_tage";
/// Tiefster Kontostand: Hinweis unter diesem Betrag (Cent).
pub const EINSTELLUNG_PUFFER: &str = "ki.analyse_puffer_cent";

/// So viele Funde zeigt die Kachel zunächst.
pub const SICHTBAR: usize = 4;
/// So viele Funde gehen höchstens an die KI.
pub const HOECHSTENS_AN_KI: usize = 10;
/// „Später“ blendet einen Fund so viele Tage aus.
pub const SPAETER_TAGE: i64 = 7;
/// Abzug vom Gewicht je „Nicht interessant“ derselben Art.
pub const ABZUG_JE_ABLEHNUNG: i64 = 15;
pub const ABZUG_HOECHSTENS: i64 = 45;
/// Eine Rückmeldung zählt so lange.
pub const ABLEHNUNG_ZAEHLT_TAGE: i64 = 180;
/// Funde unter diesem Gewicht werden nicht gezeigt.
pub const MINDEST_GEWICHT: i64 = 25;

/// Die Arten von Funden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    AusreisserBuchung,
    AusreisserMonat,
    Trend,
    Preis,
    Frist,
    PrognoseEnergie,
    PrognoseBereich,
    PrognoseStand,
}

impl Art {
    pub const ALLE: [Art; 8] = [
        Art::AusreisserBuchung,
        Art::AusreisserMonat,
        Art::Trend,
        Art::Preis,
        Art::Frist,
        Art::PrognoseEnergie,
        Art::PrognoseBereich,
        Art::PrognoseStand,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Art::AusreisserBuchung => "ausreisser.buchung",
            Art::AusreisserMonat => "ausreisser.monat",
            Art::Trend => "trend",
            Art::Preis => "preis",
            Art::Frist => "frist",
            Art::PrognoseEnergie => "prognose.energie",
            Art::PrognoseBereich => "prognose.bereich",
            Art::PrognoseStand => "prognose.stand",
        }
    }

    /// Kurzes Etikett für die Kachel und die Zeile an die KI.
    pub fn titel(self) -> &'static str {
        match self {
            Art::AusreisserBuchung => "Ungewöhnliche Buchung",
            Art::AusreisserMonat => "Ausreißer im Monat",
            Art::Trend => "Trend",
            Art::Preis => "Preiserhöhungen",
            Art::Frist => "Frist",
            Art::PrognoseEnergie => "Prognose Energie",
            Art::PrognoseBereich => "Prognose bis Jahresende",
            Art::PrognoseStand => "Prognose Kontostand",
        }
    }

    pub fn lesen(text: &str) -> Option<Art> {
        Art::ALLE.into_iter().find(|a| a.kennung() == text)
    }
}

/// Eine Zeile des Rechenwegs (wie [`crate::rechnen::RechenZeile`], hier auch lesbar gespeichert).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zeile {
    pub text: String,
    pub betrag: BetragAnzeige,
}

/// Die Kennzahl eines Fundes mit Rechenweg – dieselbe Form wie [`crate::rechnen::Kennzahl`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FundKennzahl {
    pub schluessel: String,
    pub titel: String,
    pub betrag: BetragAnzeige,
    pub rechenweg: Vec<Zeile>,
}

/// Eine fertige Zahl des Fundes: „November 2026“ = „412,00 €“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zahl {
    pub name: String,
    pub wert: String,
}

/// Wohin „Ansehen →“ führt: eine Seite (mit Unterseite und Eintrag) oder eine Auswertung.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sprung {
    pub seite: String,
    pub reiter: Option<String>,
    pub id: Option<i64>,
    /// Gesetzt: Überblick › Auswertungen öffnet genau diese Abfrage.
    pub abfrage: Option<Abfrage>,
}

impl Sprung {
    pub fn seite(seite: &str, reiter: Option<&str>, id: Option<i64>) -> Sprung {
        Sprung {
            seite: seite.into(),
            reiter: reiter.map(str::to_string),
            id,
            abfrage: None,
        }
    }

    pub fn auswertung(abfrage: Abfrage) -> Sprung {
        Sprung {
            seite: "auswertungen".into(),
            reiter: None,
            id: None,
            abfrage: Some(abfrage),
        }
    }
}

/// Ein Fund, wie die Suche ihn liefert.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fund {
    /// Stabil über Läufe hinweg, z. B. `trend:freizeit:auf:2026-11`.
    pub schluessel: String,
    /// Kennung der Art ([`Art::kennung`]).
    pub art: String,
    /// Fester Titel.
    pub titel: String,
    /// Fester Text: ein bis zwei Sätze mit den Zahlen.
    pub text: String,
    /// Worum es geht, ohne Zahlen („Freizeit im November 2026“) – für die KI.
    pub worum: String,
    pub kennzahl: FundKennzahl,
    pub zahlen: Vec<Zahl>,
    pub sprung: Sprung,
    /// 0 bis 100, höher = wichtiger (vor dem Abzug für Rückmeldungen).
    pub gewicht: i64,
    /// „achtung“, „info“ oder „gut“.
    pub ton: String,
    /// Fertige Folgefrage zu diesem Fund (ohne KI) mit ihrer Auswertung.
    pub thema: Option<Thema>,
}

impl Fund {
    /// Die Zahlen als eine Zeile – so gehen sie an die KI, und dagegen wird ihr Text geprüft.
    pub fn zahlenzeile(&self) -> String {
        self.zahlen
            .iter()
            .map(|z| format!("{}: {}", z.name, z.wert))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

pub(crate) fn betrag(c: Cent) -> BetragAnzeige {
    c.into()
}

/// Ein Wert, der kein Geld ist („12 Tage“, „30.11.2026“), in der Form eines Betrags.
pub(crate) fn wert(zahl: i64, text: impl Into<String>) -> BetragAnzeige {
    BetragAnzeige {
        cent: zahl,
        text: text.into(),
        negativ: false,
    }
}

// ── Einstellungen ───────────────────────────────────────────────────────────

pub(crate) fn zahl_einstellung(
    h: &Haushalt,
    schluessel: &str,
    von: i64,
    bis: i64,
) -> Ergebnis<i64> {
    let standard = einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(von);
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|w| (von..=bis).contains(w))
        .unwrap_or(standard))
}

/// Ist die Analyse eingeschaltet?
pub fn aktiv(h: &Haushalt) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, EINSTELLUNG_AKTIV)?.trim() != "aus")
}

/// Darf die KI die Funde ordnen und formulieren? Mit einem Modell ohne Kosten immer, mit einem
/// Anbieter mit Preis nur, wenn es eingeschaltet wurde.
pub fn ki_erlaubt(h: &Haushalt) -> Ergebnis<bool> {
    let a = protokoll::anbindung(h)?;
    Ok(!h.ist_nur_lesend()
        && a.bereit()
        && (a.kostenlos() || einstellungen::lesen(h, EINSTELLUNG_BEI_KOSTEN)?.trim() == "ja"))
}

// ── Speichern ───────────────────────────────────────────────────────────────

/// Kennung des Datenstands: Kommen Buchungen dazu (Einlesen) oder fallen welche weg, ändert sie sich.
fn daten_stand(h: &Haushalt) -> Ergebnis<String> {
    let (anzahl, hoechste): (i64, i64) = h.conn.query_row(
        "SELECT COUNT(*), COALESCE(MAX(id), 0) FROM umsatz",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(format!("{anzahl}:{hoechste}"))
}

struct Lauf {
    tag: Tag,
    daten_stand: String,
    quelle: String,
    hinweis: String,
    themen: Vec<Thema>,
}

fn letzter_lauf(h: &Haushalt) -> Ergebnis<Option<Lauf>> {
    Ok(h.conn
        .query_row(
            "SELECT tag, daten_stand, quelle, hinweis, themen FROM analyse_lauf WHERE id = 1",
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?
        .and_then(|(tag, daten_stand, quelle, hinweis, themen)| {
            Some(Lauf {
                tag: datum::lesen(&tag)?,
                daten_stand,
                quelle,
                hinweis,
                themen: serde_json::from_str(&themen).unwrap_or_default(),
            })
        }))
}

/// Soll die Analyse jetzt laufen? Eingeschaltet, Datei änderbar, und: noch nie gelaufen, heute noch
/// nicht gelaufen oder seit dem letzten Lauf sind Buchungen dazugekommen (Einlesen).
pub fn faellig(h: &Haushalt, heute: Tag) -> Ergebnis<bool> {
    if h.ist_nur_lesend() || !aktiv(h)? {
        return Ok(false);
    }
    Ok(match letzter_lauf(h)? {
        None => true,
        Some(l) => l.tag != heute || l.daten_stand != daten_stand(h)?,
    })
}

/// Abzug für die Art aus den Rückmeldungen „Nicht interessant“ der letzten Zeit.
pub fn abzug(h: &Haushalt, heute: Tag, art: &str) -> Ergebnis<i64> {
    let seit = datum::iso(heute - Duration::days(ABLEHNUNG_ZAEHLT_TAGE));
    let anzahl: i64 = h.conn.query_row(
        "SELECT COUNT(*) FROM analyse_fund
         WHERE art = ?1 AND status = 'nicht_interessant' AND abgelehnt_am >= ?2",
        params![art, seit],
        |r| r.get(0),
    )?;
    Ok((anzahl * ABZUG_JE_ABLEHNUNG).min(ABZUG_HOECHSTENS))
}

/// Trägt das Ergebnis der Suche ein: neue Funde kommen dazu, bekannte behalten ihren Status, was
/// nicht mehr auffällt, gilt als „nicht mehr aktuell“. Titel und Text der KI bleiben nur, solange
/// die Zahlen des Fundes dieselben sind.
pub fn speichern(h: &Haushalt, heute: Tag, funde: &[Fund]) -> Ergebnis<()> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    let tag = datum::iso(heute);
    h.conn.execute("UPDATE analyse_fund SET aktuell = 0", [])?;
    for f in funde {
        let gewicht = f.gewicht - abzug(h, heute, &f.art)?;
        h.conn.execute(
            "INSERT INTO analyse_fund(schluessel, art, gewicht, daten, aktuell, erstmals, zuletzt)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)
             ON CONFLICT(schluessel) DO UPDATE SET art = excluded.art, gewicht = excluded.gewicht,
                daten = excluded.daten, aktuell = 1, zuletzt = excluded.zuletzt",
            params![f.schluessel, f.art, gewicht, serde_json::to_string(f)?, tag],
        )?;
        // Andere Zahlen: Der Text der KI passte nicht mehr.
        h.conn.execute(
            "UPDATE analyse_fund SET ki_titel = NULL, ki_text = NULL, ki_zahlen = NULL
             WHERE schluessel = ?1 AND ki_zahlen IS NOT NULL AND ki_zahlen <> ?2",
            params![f.schluessel, f.zahlenzeile()],
        )?;
    }
    // Reihenfolge und Gruppen der KI gelten nur für den Lauf, in dem sie entstanden. Der Text
    // einer Zusammenfassung spricht von mehreren Funden – ohne die Gruppe gilt er nicht mehr.
    h.conn.execute(
        "UPDATE analyse_fund SET ki_titel = NULL, ki_text = NULL, ki_zahlen = NULL
         WHERE schluessel IN (SELECT ki_gruppe FROM analyse_fund WHERE ki_gruppe IS NOT NULL)",
        [],
    )?;
    h.conn.execute(
        "UPDATE analyse_fund SET ki_platz = NULL, ki_gruppe = NULL",
        [],
    )?;
    h.conn.execute(
        "INSERT INTO analyse_lauf(id, tag, zeit, daten_stand, quelle, hinweis, themen)
         VALUES (1, ?1, ?2, ?3, 'baustein', '', ?4)
         ON CONFLICT(id) DO UPDATE SET tag = excluded.tag, zeit = excluded.zeit,
            daten_stand = excluded.daten_stand, quelle = 'baustein', hinweis = '',
            themen = excluded.themen",
        params![
            tag,
            zeit_schreiben(OffsetDateTime::now_utc()),
            daten_stand(h)?,
            // Ohne KI: die Folgefragen der Funde selbst (in der Reihenfolge des Gewichts).
            serde_json::to_string(&ki::feste_themen(funde))?
        ],
    )?;
    schritt.commit()?;
    Ok(())
}

/// Ein gespeicherter Fund mit seinem Status.
#[derive(Clone, Debug)]
pub(crate) struct Gespeichert {
    pub fund: Fund,
    pub status: String,
    pub ki_titel: Option<String>,
    pub ki_text: Option<String>,
    pub ki_gruppe: Option<String>,
}

/// Die Funde, die jetzt zu zeigen sind: aktuell, nicht abgelehnt, nicht (mehr) auf später
/// gestellt, mit genug Gewicht – in der Reihenfolge der KI, sonst nach Gewicht.
pub(crate) fn sichtbare(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<Gespeichert>> {
    let mut stmt = h.conn.prepare(
        "SELECT daten, status, ki_titel, ki_text, ki_gruppe FROM analyse_fund
         WHERE aktuell = 1 AND gewicht >= ?1
           AND (status IN ('neu', 'gesehen') OR (status = 'spaeter' AND spaeter_bis <= ?2))
         ORDER BY ki_platz IS NULL, ki_platz, gewicht DESC, schluessel",
    )?;
    type Roh = (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let zeilen: Vec<Roh> = stmt
        .query_map(params![MINDEST_GEWICHT, datum::iso(heute)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(zeilen
        .into_iter()
        .filter_map(|(daten, status, ki_titel, ki_text, ki_gruppe)| {
            // Ein Fund, der sich (nach einem Programmwechsel) nicht mehr lesen lässt, bleibt weg.
            let fund: Fund = serde_json::from_str(&daten).ok()?;
            Some(Gespeichert {
                fund,
                status,
                ki_titel,
                ki_text,
                ki_gruppe,
            })
        })
        .collect())
}

// ── Anzeige ─────────────────────────────────────────────────────────────────

/// Eine Folgefrage als Chip: öffnet die Abfrage in Überblick › Auswertungen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thema {
    pub frage: String,
    pub abfrage: Abfrage,
}

/// Ein zusammengefasster Fund unter seinem Hauptfund.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Nebenfund {
    pub schluessel: String,
    pub titel: String,
    pub kennzahl: FundKennzahl,
    pub sprung: Sprung,
}

/// Ein Fund, wie die Kachel ihn zeigt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FundZeile {
    pub schluessel: String,
    pub art: String,
    /// „Trend“, „Frist“ …
    pub art_titel: String,
    pub titel: String,
    pub text: String,
    /// Titel und Text stammen von der KI (geprüft).
    pub von_ki: bool,
    pub kennzahl: FundKennzahl,
    pub sprung: Sprung,
    pub ton: String,
    /// „neu“ oder „gesehen“.
    pub status: String,
    /// Weitere Funde, die die KI hier zusammengefasst hat.
    pub zusammen: Vec<Nebenfund>,
}

/// Alles für die Kachel „Aufgefallen“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AufgefallenAnsicht {
    /// Ist die Analyse eingeschaltet?
    pub aktiv: bool,
    pub nur_lesen: bool,
    pub funde: Vec<FundZeile>,
    /// So viele davon zeigt die Kachel zunächst.
    pub sichtbar: usize,
    pub themen: Vec<Thema>,
    /// „Zuletzt analysiert am 30.11.2026 · lokales Modell · 5 Funde“
    pub zeile: String,
    /// Satz zur Herkunft der Texte (z. B. warum feste Texte stehen); leer = nichts zu sagen.
    pub hinweis: String,
    /// „ki“ oder „baustein“.
    pub quelle: String,
    /// Die Oberfläche soll den Lauf jetzt im Hintergrund anstoßen.
    pub lauf_faellig: bool,
    /// Satz, wenn nichts aufgefallen ist (oder die Analyse aus ist).
    pub leer: Option<String>,
}

fn funde_text(n: usize) -> String {
    match n {
        0 => "nichts aufgefallen".into(),
        1 => "1 Fund".into(),
        n => format!("{n} Funde"),
    }
}

fn zeile_aus(g: &Gespeichert, zusammen: Vec<Nebenfund>) -> FundZeile {
    let von_ki = g.ki_titel.is_some() && g.ki_text.is_some();
    FundZeile {
        schluessel: g.fund.schluessel.clone(),
        art: g.fund.art.clone(),
        art_titel: Art::lesen(&g.fund.art)
            .map(Art::titel)
            .unwrap_or("Fund")
            .to_string(),
        titel: g
            .ki_titel
            .clone()
            .filter(|_| von_ki)
            .unwrap_or_else(|| g.fund.titel.clone()),
        text: g
            .ki_text
            .clone()
            .filter(|_| von_ki)
            .unwrap_or_else(|| g.fund.text.clone()),
        von_ki,
        kennzahl: g.fund.kennzahl.clone(),
        sprung: g.fund.sprung.clone(),
        ton: g.fund.ton.clone(),
        status: if g.status == "gesehen" {
            "gesehen"
        } else {
            "neu"
        }
        .into(),
        zusammen,
    }
}

/// Die Kachel „Aufgefallen“. Schreibt nichts.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<AufgefallenAnsicht> {
    let aktiv = aktiv(h)?;
    let lauf = letzter_lauf(h)?;
    let alle = if aktiv {
        sichtbare(h, heute)?
    } else {
        Vec::new()
    };
    // Zusammengefasste Funde stehen unter ihrem Hauptfund – wenn der auch sichtbar ist.
    let ist_neben = |g: &Gespeichert| {
        g.ki_gruppe
            .as_ref()
            .is_some_and(|haupt| alle.iter().any(|x| &x.fund.schluessel == haupt))
    };
    let funde: Vec<FundZeile> = alle
        .iter()
        .filter(|g| !ist_neben(g))
        .map(|g| {
            let zusammen = alle
                .iter()
                .filter(|x| x.ki_gruppe.as_deref() == Some(g.fund.schluessel.as_str()))
                .map(|x| Nebenfund {
                    schluessel: x.fund.schluessel.clone(),
                    titel: x.fund.titel.clone(),
                    kennzahl: x.fund.kennzahl.clone(),
                    sprung: x.fund.sprung.clone(),
                })
                .collect();
            zeile_aus(g, zusammen)
        })
        .collect();
    let anbindung = protokoll::anbindung(h)?;
    let quelle = lauf.as_ref().map_or("baustein", |l| l.quelle.as_str());
    let wer = if quelle == "ki" {
        if anbindung.lokal() {
            "lokales Modell"
        } else {
            "KI-Anbieter"
        }
    } else {
        "ohne KI"
    };
    let zeile = match &lauf {
        _ if !aktiv => "Die Analyse im Hintergrund ist ausgeschaltet.".to_string(),
        None => "Noch nicht analysiert.".to_string(),
        Some(l) => format!(
            "Zuletzt analysiert {} · {wer} · {}",
            if l.tag == heute {
                "heute".to_string()
            } else {
                format!("am {}", datum::anzeigen(l.tag))
            },
            funde_text(alle.len())
        ),
    };
    let leer = if !aktiv {
        Some("Einschalten unter System › KI und Automatik › „Aufgefallen“.".to_string())
    } else if lauf.is_none() {
        Some("Das Programm sieht die Zahlen gleich durch.".to_string())
    } else if funde.is_empty() {
        Some("Zurzeit fällt nichts auf – keine Ausreißer, keine nahende Frist, keine ungewöhnliche Prognose.".to_string())
    } else {
        None
    };
    Ok(AufgefallenAnsicht {
        aktiv,
        nur_lesen: h.ist_nur_lesend(),
        sichtbar: SICHTBAR.min(funde.len()),
        funde,
        themen: lauf.as_ref().map(|l| l.themen.clone()).unwrap_or_default(),
        zeile,
        hinweis: lauf.as_ref().map(|l| l.hinweis.clone()).unwrap_or_default(),
        quelle: quelle.into(),
        lauf_faellig: faellig(h, heute)?,
        leer,
    })
}

// ── Rückmeldung ─────────────────────────────────────────────────────────────

/// Rückmeldung zu einem Fund: „gesehen“ (Ansehen), „spaeter“, „nicht_interessant“ oder „zurueck“
/// (Rückgängig: wieder wie neu). Gibt den Satz für die Meldung zurück.
pub fn rueckmelden(h: &Haushalt, heute: Tag, schluessel: &str, was: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let art: Option<String> = h
        .conn
        .query_row(
            "SELECT art FROM analyse_fund WHERE schluessel = ?1",
            params![schluessel],
            |r| r.get(0),
        )
        .optional()?;
    let Some(art) = art else {
        return Err(Fehler::Ungueltig("Diesen Fund gibt es nicht mehr.".into()));
    };
    let (status, spaeter_bis, abgelehnt_am, satz) = match was {
        "gesehen" => ("gesehen", None, None, String::new()),
        "spaeter" => {
            let bis = heute + Duration::days(SPAETER_TAGE);
            (
                "spaeter",
                Some(datum::iso(bis)),
                None,
                format!("Ausgeblendet bis {}.", datum::anzeigen(bis)),
            )
        }
        "nicht_interessant" => (
            "nicht_interessant",
            None,
            Some(datum::iso(heute)),
            format!(
                "Ausgeblendet. Funde der Art „{}“ stehen künftig weiter unten.",
                Art::lesen(&art).map(Art::titel).unwrap_or("Fund")
            ),
        ),
        "zurueck" => ("neu", None, None, "Der Fund steht wieder da.".to_string()),
        _ => return Err(Fehler::Ungueltig("Diese Rückmeldung gibt es nicht.".into())),
    };
    h.conn.execute(
        "UPDATE analyse_fund SET status = ?2, spaeter_bis = ?3, abgelehnt_am = ?4 WHERE schluessel = ?1",
        params![schluessel, status, spaeter_bis, abgelehnt_am],
    )?;
    Ok(satz)
}

// ── Der Lauf ────────────────────────────────────────────────────────────────

fn stand(schritt: &str, erledigt: u32) -> Stand {
    Stand {
        titel: TITEL.into(),
        schritt: schritt.into(),
        erledigt,
        gesamt: 2,
        wartet_auf_ki: false,
    }
}

/// Ein Lauf der Analyse in Schritten: suchen und speichern (kurz, mit dem Haushalt), dann die KI
/// ordnen und formulieren lassen (ohne Sperre, abbrechbar). Gibt die neue Ansicht zurück.
/// `erzwingen`: auch laufen, wenn gerade nichts fällig ist („Neu analysieren“).
pub fn lauf(
    z: &impl Zugriff,
    f: &impl Fortschritt,
    heute: Tag,
    erzwingen: bool,
) -> Ergebnis<AufgefallenAnsicht> {
    let noetig =
        z.mit(|h| Ok(aktiv(h)? && !h.ist_nur_lesend() && (erzwingen || faellig(h, heute)?)))?;
    if !noetig {
        return z.mit(|h| ansicht(h, heute));
    }
    f.melden(&stand("Zahlen werden durchgesehen …", 0));
    let mit_ki = z.mit(|h| {
        let funde = suchen::alle(h, heute)?;
        speichern(h, heute, &funde)?;
        Ok(ki_erlaubt(h)? && !sichtbare(h, heute)?.is_empty())
    })?;
    if mit_ki && !f.abgebrochen() {
        f.melden(&stand("Funde werden geordnet und formuliert …", 1));
        // Ein Fehler der KI lässt die Funde mit festen Texten stehen.
        crate::ki::vorabruf::ausfuehren(z, f, heute, TITEL, |h| ki::ordnen(h, heute))?;
    }
    z.mit(|h| ansicht(h, heute))
}
