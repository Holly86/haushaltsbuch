//! Schritt 8 · E: Die KI arbeitet nach dem Einlesen selbstständig.
//!
//! Jedes Einlesen (Kontoauszug, Export, Bankabruf, beobachteter Ordner) bucht über
//! [`crate::auszug::buchen`]. Dort laufen wie bisher sofort Regeln, Umbuchungen, eigene frühere
//! Zuordnungen und das eingebaute Händlerwissen – ohne KI. Danach merkt sich der Kern die neuen
//! Buchungen ([`vormerken`]). Das Programmfenster fragt nach jedem Einlesen [`pruefen`]:
//!
//! - **automatisch** (Standard bei einem kostenlosen Modell – jedes lokale Modell gilt so, solange
//!   niemand selbst Preise eingetragen hat, siehe `protokoll::anbindung`): Es startet eine Arbeit im
//!   Hintergrund ([`ausfuehren`]) – Kategorien für die neuen Buchungen ohne Kategorie (nur diese),
//!   Vertragsvorschläge aus diesen Buchungen einordnen, Planposten- und Gegenstand-Vorschläge
//!   ergänzen (damit das Formular beim Öffnen nicht auf die KI wartet). Rückfragen der KI kommen in
//!   „Zu erledigen“, das Ergebnis als Meldung mit Sprung zu den Zuordnungen der KI.
//! - **nur fragen** (Standard bei einem Anbieter mit Kosten): eine Aufgabe „Die KI kann 37 neue
//!   Buchungen einordnen – starten?“ mit geschätzten Kosten. Erst die Antwort startet den Lauf.
//! - **aus**: nichts weiter; Regeln und Händlerwissen haben schon zugeordnet.
//!
//! Das Budget gilt wie bei jedem Auftrag. Ein Lauf schreibt genau einen Eintrag ins Protokoll –
//! auch, wenn er mit einem Fehler aufhört. Kommt während eines Laufs ein weiteres Einlesen dazu,
//! nimmt derselbe Lauf es am Ende mit. Die Vormerkung einer Buchung fällt erst weg, wenn ihr
//! Durchgang gelaufen ist; bricht er mit einem Fehler ab, bleibt sie für den nächsten Lauf stehen.

use super::kategorisieren::{self, Bereich, KategorisierErgebnis};
use super::protokoll;
use super::vorschlag;
use crate::aufgaben::{self, Antwort, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::hintergrund::{Ende, Fortschritt, Stand, Zugriff};
use crate::vorschlaege::erkennen::{Fund, FundArt};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::params;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Titel der Arbeit in der Statusanzeige.
pub const TITEL: &str = "Neue Buchungen einordnen";
/// Einstellung „KI nach dem Einlesen“.
pub const EINSTELLUNG: &str = "ki.nach_einlesen";
/// Art und Schlüssel der Aufgabe „Die KI kann … einordnen – starten?“.
pub const ART: &str = "ki.nach_einlesen";
pub const AUFGABE: &str = "ki:nach_einlesen";
/// Antworten der Aufgabe.
pub const STARTEN: &str = "starten";
pub const VERWERFEN: &str = "verwerfen";
/// Art des Protokolleintrags (ein Eintrag je Lauf).
pub const PROTOKOLL_ART: &str = "ki_nach_einlesen";
/// Kommt während eines Laufs Neues dazu, nimmt er es höchstens so oft mit.
const HOECHSTENS_DURCHGAENGE: usize = 3;

/// Werte der Einstellung mit Klartext (gespeichert, Titel, Erklärung).
pub const WAHL: [(&str, &str, &str); 4] = [
    (
        "standard",
        "Passend zum Anbieter",
        "Bei einem kostenlosen (lokalen) Modell automatisch, bei einem Anbieter mit Kosten erst fragen.",
    ),
    (
        "automatisch",
        "Automatisch",
        "Nach jedem Einlesen ordnet die KI die neuen Buchungen gleich ein. Sie korrigieren nur, was nicht passt.",
    ),
    (
        "fragen",
        "Nur fragen",
        "Nach dem Einlesen fragt eine Aufgabe in „Zu erledigen“, ob die KI starten soll – mit geschätzten Kosten.",
    ),
    (
        "aus",
        "Aus",
        "Nach dem Einlesen ordnen nur Regeln und Händlerwissen zu. „Kategorien vergeben“ geht weiter von Hand.",
    ),
];

/// Was nach dem Einlesen geschieht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Modus {
    Automatisch,
    Fragen,
    Aus,
}

impl Modus {
    pub fn text(self) -> &'static str {
        match self {
            Modus::Automatisch => "automatisch",
            Modus::Fragen => "nur fragen",
            Modus::Aus => "aus",
        }
    }
}

/// Gespeicherter Wert (`standard`, `automatisch`, `fragen`, `aus`).
pub fn wahl(h: &Haushalt) -> Ergebnis<String> {
    let w = einstellungen::lesen(h, EINSTELLUNG)?;
    Ok(if WAHL.iter().any(|(k, _, _)| *k == w) {
        w
    } else {
        "standard".into()
    })
}

/// Der Modus, der gerade gilt („Passend zum Anbieter“ aufgelöst).
pub fn modus(h: &Haushalt) -> Ergebnis<Modus> {
    Ok(match wahl(h)?.as_str() {
        "automatisch" => Modus::Automatisch,
        "fragen" => Modus::Fragen,
        "aus" => Modus::Aus,
        _ if protokoll::anbindung(h)?.kostenlos() => Modus::Automatisch,
        _ => Modus::Fragen,
    })
}

/// Prüft einen Wert für die Einstellung (von `ki::einstellung_setzen`).
pub fn wert_pruefen(wert: &str) -> Ergebnis<String> {
    WAHL.iter()
        .find(|(k, _, _)| *k == wert.trim())
        .map(|(k, _, _)| k.to_string())
        .ok_or_else(|| Fehler::Ungueltig("Bitte eine der Möglichkeiten wählen.".into()))
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

// ── Vormerken (beim Buchen) ─────────────────────────────────────────────────

/// Merkt neue Buchungen eines Einlesens für die KI vor (aus `auszug::buchen`, im selben Schritt).
/// Ist die KI nicht bereit oder „nach dem Einlesen“ aus, wird nichts vorgemerkt.
pub fn vormerken(h: &Haushalt, neue: &[i64]) -> Ergebnis<()> {
    if neue.is_empty() || h.ist_nur_lesend() || !protokoll::anbindung(h)?.bereit() {
        return Ok(());
    }
    if modus(h)? == Modus::Aus {
        return Ok(());
    }
    let mut stmt = h
        .conn
        .prepare_cached("INSERT OR IGNORE INTO ki_nach_einlesen(umsatz_id) VALUES (?1)")?;
    for id in neue {
        stmt.execute(params![id])?;
    }
    Ok(())
}

/// Vorgemerkte Buchungen, die es noch gibt (Entfernte fallen still heraus). `nur_freigegeben`:
/// nur solche, deren Lauf der Mensch schon bestätigt hat.
fn vorgemerkt(h: &Haushalt, nur_freigegeben: bool) -> Ergebnis<Vec<i64>> {
    h.conn.execute(
        "DELETE FROM ki_nach_einlesen WHERE umsatz_id NOT IN (SELECT id FROM umsatz)",
        [],
    )?;
    let mut stmt = h.conn.prepare_cached(
        "SELECT umsatz_id FROM ki_nach_einlesen WHERE freigegeben >= ?1 ORDER BY umsatz_id",
    )?;
    let ids = stmt
        .query_map(params![i64::from(nur_freigegeben)], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

fn vergessen(h: &Haushalt, ids: &[i64]) -> Ergebnis<()> {
    let mut stmt = h
        .conn
        .prepare_cached("DELETE FROM ki_nach_einlesen WHERE umsatz_id = ?1")?;
    for id in ids {
        stmt.execute(params![id])?;
    }
    Ok(())
}

fn alles_vergessen(h: &Haushalt) -> Ergebnis<()> {
    h.conn.execute("DELETE FROM ki_nach_einlesen", [])?;
    aufgaben::erledigen_per_schluessel(h, AUFGABE, Quelle::Automatik)?;
    Ok(())
}

// ── Was zu tun ist ──────────────────────────────────────────────────────────

/// Was die KI mit den vorgemerkten Buchungen tun könnte.
#[derive(Clone, Debug, Default)]
struct Vorhaben {
    ids: Vec<i64>,
    /// Schätzung für die Kategorien (nur Buchungen ohne Kategorie).
    schaetzung: kategorisieren::Schaetzung,
    /// Offene Vertragsvorschläge aus diesen Buchungen, die die KI noch nicht eingeordnet hat (Aufgaben-Ids).
    vertraege: Vec<i64>,
    /// Offene Planposten- und Gegenstand-Vorschläge ohne Ergänzung der KI (Aufgaben-Ids).
    ergaenzen: Vec<i64>,
}

impl Vorhaben {
    fn leer(&self) -> bool {
        self.schaetzung.an_ki == 0 && self.vertraege.is_empty() && self.ergaenzen.is_empty()
    }
}

/// Offene Vorschläge aus den Buchungen `ids`: (Aufgabe, Fund).
fn vorschlaege_zu(h: &Haushalt, ids: &[i64]) -> Ergebnis<Vec<(i64, Fund)>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let neu: HashSet<i64> = ids.iter().copied().collect();
    let offen: HashMap<String, i64> = aufgaben::offene(h)?
        .into_iter()
        .map(|a| (a.schluessel, a.id))
        .collect();
    let mut aus = Vec::new();
    for f in crate::vorschlaege::funde(h)? {
        let betroffen = f.umsaetze.iter().any(|u| neu.contains(u))
            || f.doppelt
                .iter()
                .any(|d| d.umsaetze.iter().any(|u| neu.contains(u)));
        if !betroffen {
            continue;
        }
        if let Some(aufgabe) = offen.get(&f.schluessel()) {
            aus.push((*aufgabe, f));
        }
    }
    Ok(aus)
}

/// Hat die KI diesen Vorschlag schon ergänzt (Ergebnis liegt zum Wiederverwenden bereit)?
fn schon_ergaenzt(h: &Haushalt, aufgabe: i64) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM ki_auftrag WHERE aktion = ?1 AND bezug_art = 'aufgabe'
           AND bezug_id = ?2 AND status IN ('ok', 'wiederverwendet'))",
        params![vorschlag::KI_AKTION, aufgabe],
        |r| r.get(0),
    )?)
}

fn vorhaben(h: &Haushalt, heute: Tag, ids: Vec<i64>) -> Ergebnis<Vorhaben> {
    let schaetzung = kategorisieren::schaetzen(h, heute, &Bereich::Nur(ids.clone()), false)?;
    let eingeordnet = crate::vorschlaege::liste::gespeichert(h)?;
    let mut vertraege = Vec::new();
    let mut ergaenzen = Vec::new();
    for (aufgabe, f) in vorschlaege_zu(h, &ids)? {
        match f.art {
            FundArt::Vertrag => {
                if !eingeordnet.get(&f.herkunft).is_some_and(|g| g.ki.is_some()) {
                    vertraege.push(aufgabe);
                }
            }
            FundArt::Planposten | FundArt::Besitz => {
                if !schon_ergaenzt(h, aufgabe)? {
                    ergaenzen.push(aufgabe);
                }
            }
            // Umbuchungen fragen die KI nie (Schritt 7 · U).
            FundArt::Umbuchung => {}
        }
    }
    Ok(Vorhaben {
        ids,
        schaetzung,
        vertraege,
        ergaenzen,
    })
}

/// „37 neue Buchungen und 2 Vertragsvorschläge“ – was die KI einordnen kann.
fn was_text(v: &Vorhaben) -> String {
    let mut teile = Vec::new();
    if v.schaetzung.an_ki > 0 {
        teile.push(mehrzahl(
            v.schaetzung.an_ki,
            "neue Buchung",
            "neue Buchungen",
        ));
    }
    if !v.vertraege.is_empty() {
        teile.push(mehrzahl(
            v.vertraege.len(),
            "Vertragsvorschlag",
            "Vertragsvorschläge",
        ));
    }
    if !v.ergaenzen.is_empty() {
        teile.push(mehrzahl(
            v.ergaenzen.len(),
            "weiteren Vorschlag",
            "weitere Vorschläge",
        ));
    }
    match teile.len() {
        0 => String::new(),
        1 => teile.remove(0),
        _ => {
            let letzter = teile.pop().unwrap_or_default();
            format!("{} und {letzter}", teile.join(", "))
        }
    }
}

// ── Prüfen (nach jedem Einlesen) ────────────────────────────────────────────

/// Was nach dem Einlesen geschehen soll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pruefung {
    /// Nichts zu tun (oder KI aus).
    Nichts,
    /// „Nur fragen“: Die Aufgabe in „Zu erledigen“ ist gemeldet bzw. aktualisiert.
    Gefragt,
    /// Jetzt die Arbeit im Hintergrund starten ([`ausfuehren`]).
    Starten,
}

/// Nach jedem Einlesen (und wenn eine Arbeit der KI endet): Gibt es vorgemerkte Buchungen, sagt
/// der Kern, ob ein Lauf starten soll, ob er gefragt hat oder ob nichts zu tun ist. Schreibt nur
/// die Aufgabe „… starten?“ und räumt Vorgemerktes auf, das nichts mehr braucht.
pub fn pruefen(h: &Haushalt, heute: Tag) -> Ergebnis<Pruefung> {
    if h.ist_nur_lesend() {
        return Ok(Pruefung::Nichts);
    }
    let alle = vorgemerkt(h, false)?;
    if alle.is_empty() {
        aufgaben::erledigen_per_schluessel(h, AUFGABE, Quelle::Automatik)?;
        return Ok(Pruefung::Nichts);
    }
    // Ohne KI liefen Regeln und Händlerwissen schon beim Buchen; mehr gibt es nicht zu tun.
    if !protokoll::anbindung(h)?.bereit() || modus(h)? == Modus::Aus {
        alles_vergessen(h)?;
        return Ok(Pruefung::Nichts);
    }
    let frei = vorgemerkt(h, true)?;
    if !frei.is_empty() || modus(h)? == Modus::Automatisch {
        return Ok(Pruefung::Starten);
    }
    let v = vorhaben(h, heute, alle)?;
    if v.leer() {
        alles_vergessen(h)?;
        return Ok(Pruefung::Nichts);
    }
    aufgabe_melden(h, &v)?;
    Ok(Pruefung::Gefragt)
}

fn aufgabe_melden(h: &Haushalt, v: &Vorhaben) -> Ergebnis<()> {
    let was = was_text(v);
    let s = &v.schaetzung;
    let mut text = format!(
        "Nach dem Einlesen: {} Regeln und Händlerwissen haben schon zugeordnet, was sie kennen.",
        mehrzahl(v.ids.len(), "neue Buchung.", "neue Buchungen.")
    );
    if s.an_ki > 0 {
        text.push_str(&format!(
            " Die KI bekäme {} in {}.",
            mehrzahl(s.gegenparteien, "Gegenpartei", "Gegenparteien"),
            mehrzahl(s.auftraege, "Auftrag", "Aufträgen")
        ));
    }
    if !v.vertraege.is_empty() || !v.ergaenzen.is_empty() {
        text.push_str(" Dazu ordnet sie Vorschläge aus diesen Buchungen ein; angelegt wird nur, was Sie bestätigen.");
    }
    if s.kosten.starts_with("höchstens") {
        text.push_str(&format!(
            " Geschätzte Kosten für die Kategorien: {}.",
            s.kosten
        ));
    }
    text.push_str(" Was sicher genug ist, wird zugeordnet; bei Unklarem fragt die KI nach.");
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: AUFGABE,
            art: ART,
            titel: &format!("Die KI kann {was} einordnen – starten?"),
            text: &text,
            wichtig: false,
            faellig: None,
            bezug: None,
            antworten: vec![
                Antwort {
                    kennung: STARTEN.into(),
                    text: "Jetzt einordnen".into(),
                },
                Antwort {
                    kennung: VERWERFEN.into(),
                    text: "Nicht einordnen".into(),
                },
            ],
        },
        true,
    )?;
    Ok(())
}

/// Antwort auf die Aufgabe „… starten?“: „Jetzt einordnen“ gibt die vorgemerkten Buchungen frei
/// (das Programmfenster startet den Lauf gleich danach), „Nicht einordnen“ vergisst sie – sie
/// bleiben, wie Regeln und Händlerwissen sie zugeordnet haben.
pub fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    if aufgabe.art != ART {
        return Ok(());
    }
    match antwort {
        Some(STARTEN) => {
            h.conn
                .execute("UPDATE ki_nach_einlesen SET freigegeben = 1", [])?;
        }
        _ => {
            h.conn.execute("DELETE FROM ki_nach_einlesen", [])?;
        }
    }
    Ok(())
}

// ── Der Lauf ────────────────────────────────────────────────────────────────

/// Sprung aus der Meldung am Ende: Geld › Buchungen, gefiltert auf „von der KI“, im neuesten Monat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sprung {
    /// „12 Zuordnungen der KI ansehen“ (ohne Pfeil).
    pub text: String,
    pub seite: String,
    pub reiter: String,
    /// Monat der Buchungsliste („2026-11“).
    pub monat: String,
    /// Herkunftsfilter der Buchungsliste.
    pub herkunft: String,
}

/// Ergebnis eines Laufs nach dem Einlesen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Lauf {
    /// Für die Meldung: kurzer Satz (`ende.text`) mit Ton.
    pub ende: Ende,
    pub sprung: Option<Sprung>,
    /// Der ganze Ergebnissatz (Protokoll, „Zuletzt“ unter KI und Automatik).
    pub bericht: String,
    /// Angesehene neue Buchungen (alle Durchgänge).
    pub buchungen: usize,
    /// Davon von der KI zugeordnet (automatisch oder als Vorschlag) – so viele zeigt die
    /// Buchungsliste „von der KI“.
    pub ki_zuordnungen: usize,
    /// Kategorien, die die KI in diesem Lauf automatisch vergeben bzw. nur vorgeschlagen
    /// hat – dieselbe Zählung wie im Ergebnissatz unter System › KI und Automatik.
    pub ki_automatisch: usize,
    pub ki_vorschlaege: usize,
    pub abgebrochen: bool,
    /// Der Lauf hörte mit einem Fehler auf (Satz); die übrigen Buchungen bleiben vorgemerkt.
    pub fehler: Option<String>,
}

/// Meldet Stände eines Teils unter dem gemeinsamen Titel des Laufs.
struct Teil<'a, F: Fortschritt> {
    f: &'a F,
    name: &'static str,
}

impl<F: Fortschritt> Fortschritt for Teil<'_, F> {
    fn melden(&self, s: &Stand) {
        self.f.melden(&Stand {
            titel: TITEL.into(),
            schritt: if s.schritt.is_empty() {
                self.name.into()
            } else {
                format!("{} · {}", self.name, s.schritt)
            },
            ..s.clone()
        });
    }

    fn abgebrochen(&self) -> bool {
        self.f.abgebrochen()
    }
}

/// Nimmt die Buchungen für einen Durchgang: alle (automatisch) bzw. die freigegebenen (nur fragen).
/// Sie bleiben vorgemerkt, bis ihr Durchgang gelaufen ist ([`durchgang_erledigt`]) – endet er mit
/// einem Fehler, nimmt sie der nächste Lauf.
fn nehmen(h: &Haushalt, schon: &[i64]) -> Ergebnis<Vec<i64>> {
    if !protokoll::anbindung(h)?.bereit() || modus(h)? == Modus::Aus {
        alles_vergessen(h)?;
        return Ok(Vec::new());
    }
    let mut ids = vorgemerkt(h, modus(h)? != Modus::Automatisch)?;
    ids.retain(|id| !schon.contains(id));
    Ok(ids)
}

/// Der Durchgang mit `ids` ist gelaufen: Vormerkung weg; wartet nichts mehr, ist die Aufgabe
/// „… starten?“ erledigt.
fn durchgang_erledigt(h: &Haushalt, ids: &[i64]) -> Ergebnis<()> {
    vergessen(h, ids)?;
    if vorgemerkt(h, false)?.is_empty() {
        aufgaben::erledigen_per_schluessel(h, AUFGABE, Quelle::Automatik)?;
    }
    Ok(())
}

/// Zuordnungen der KI unter `ids` (automatisch oder als unbestätigter Vorschlag) und der neueste
/// Monat, in dem sie liegen, mit der Zahl der Monate.
fn ki_zuordnungen(h: &Haushalt, ids: &[i64]) -> Ergebnis<(usize, Option<Tag>, usize)> {
    if ids.is_empty() {
        return Ok((0, None, 0));
    }
    let liste = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let mut stmt = h.conn.prepare(&format!(
        "SELECT u.datum FROM umsatz u
         WHERE u.id IN ({liste}) AND u.kategorie_id IS NOT NULL AND u.gegenbuchung_id IS NULL
           AND (u.kategorie_herkunft = 'ki'
                OR (u.kategorie_herkunft = 'vorschlag' AND EXISTS(SELECT 1 FROM ki_entscheidung e
                      WHERE e.aktion = 'kategorie' AND e.bezug_art = 'umsatz' AND e.bezug_id = u.id
                        AND e.wert = CAST(u.kategorie_id AS TEXT))))"
    ))?;
    let tage: Vec<Tag> = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .filter_map(|t| t.ok().and_then(|t| datum::lesen(&t)))
        .collect();
    let monate: HashSet<String> = tage
        .iter()
        .map(|t| datum::iso(*t)[..7].to_string())
        .collect();
    Ok((tage.len(), tage.iter().max().copied(), monate.len()))
}

/// Summiert die Ergebnisse mehrerer Durchgänge.
fn addieren(a: &mut KategorisierErgebnis, b: KategorisierErgebnis) {
    a.gefunden += b.gefunden;
    a.haendler += b.haendler;
    a.gesendet += b.gesendet;
    a.automatisch += b.automatisch;
    a.vorgeschlagen += b.vorgeschlagen;
    a.rueckfragen_buchungen += b.rueckfragen_buchungen;
    a.rueckfragen += b.rueckfragen;
    a.neue_kategorien.extend(b.neue_kategorien);
    a.ohne_antwort += b.ohne_antwort;
    a.offen += b.offen;
    a.auftraege += b.auftraege;
    a.abgebrochen |= b.abgebrochen;
    if a.text.is_empty() {
        a.text = b.text;
        a.ton = b.ton;
    } else {
        a.text = format!("{} {}", a.text, b.text);
        if b.ton == "achtung" || a.ton == "info" && b.ton != "gut" {
            a.ton = b.ton;
        }
    }
}

/// Der Lauf nach dem Einlesen: Kategorien der neuen Buchungen (Händlerwissen, dann KI), dann
/// Vertragsvorschläge aus diesen Buchungen einordnen, dann Planposten- und Gegenstand-Vorschläge
/// ergänzen. In Schritten (der Haushalt bleibt benutzbar), mit Fortschritt und Abbruch. Am Ende
/// genau ein Eintrag im Protokoll und ein Ergebnissatz mit Sprung zu den Zuordnungen der KI.
pub fn ausfuehren(z: &impl Zugriff, f: &impl Fortschritt, heute: Tag) -> Ergebnis<Lauf> {
    f.melden(&Stand {
        titel: TITEL.into(),
        schritt: "Neue Buchungen werden gesammelt …".into(),
        ..Default::default()
    });
    let mut alle_ids: Vec<i64> = Vec::new();
    let mut kat = KategorisierErgebnis {
        ton: "info",
        ..Default::default()
    };
    let mut vertrag_saetze: Vec<String> = Vec::new();
    let mut vertraege_eingeordnet = 0usize;
    let mut ergaenzt = 0usize;
    let mut abgebrochen = false;
    let mut budget = false;
    let mut fehler: Option<Fehler> = None;
    for _ in 0..HOECHSTENS_DURCHGAENGE {
        let ids = match z.mit(|h| nehmen(h, &alle_ids)) {
            Ok(ids) => ids,
            Err(e) => {
                fehler = Some(e);
                break;
            }
        };
        if ids.is_empty() {
            break;
        }
        alle_ids.extend(&ids);
        // Ein Durchgang; `Ok(false)` = danach nicht weiter (abgebrochen, Budget).
        let mut durchgang = || -> Ergebnis<bool> {
            let v = z.mit(|h| vorhaben(h, heute, ids.clone()))?;

            // 1. Kategorien – nur die neuen Buchungen ohne Kategorie.
            if v.schaetzung.an_ki > 0 || v.schaetzung.haendler > 0 {
                let teil = Teil {
                    f,
                    name: "Kategorien",
                };
                let e = kategorisieren::kategorisieren(
                    z,
                    &teil,
                    heute,
                    &Bereich::Nur(ids.clone()),
                    false,
                    false,
                )?;
                addieren(&mut kat, e);
            }
            abgebrochen |= kat.abgebrochen || f.abgebrochen();
            budget |= z.mit(|h| protokoll::budget_erreicht(h, heute))?;
            if abgebrochen || budget {
                return Ok(false);
            }

            // 2. Vertragsvorschläge aus diesen Buchungen einordnen (angelegt wird nichts).
            if !v.vertraege.is_empty() {
                let teil = Teil {
                    f,
                    name: "Vertragsvorschläge",
                };
                let e = vorschlag::einordnen(z, &teil, heute, Some(&v.vertraege), false)?;
                vertraege_eingeordnet += e.eingeordnet;
                if e.eingeordnet > 0 {
                    let kein = if e.kein_vertrag > 0 {
                        format!(
                            " ({} wohl kein Vertrag, jetzt unter „Ausgeblendet“)",
                            e.kein_vertrag
                        )
                    } else {
                        String::new()
                    };
                    vertrag_saetze.push(format!(
                        "Die KI hat {} eingeordnet{kein}; angelegt wird nur, was Sie bestätigen.",
                        mehrzahl(e.eingeordnet, "Vertragsvorschlag", "Vertragsvorschläge")
                    ));
                } else if e.ton == "achtung" {
                    vertrag_saetze.push(e.text);
                }
            }
            abgebrochen |= f.abgebrochen();
            budget |= z.mit(|h| protokoll::budget_erreicht(h, heute))?;
            if abgebrochen || budget {
                return Ok(false);
            }

            // 3. Planposten- und Gegenstand-Vorschläge ergänzen, damit ihr Formular nicht wartet.
            if !v.ergaenzen.is_empty() {
                let teil = Teil {
                    f,
                    name: "Weitere Vorschläge",
                };
                let aufgaben = v.ergaenzen.clone();
                ergaenzt += super::vorabruf::ausfuehren(z, &teil, heute, TITEL, |h| {
                    ergaenzen(h, heute, &aufgaben)
                })?;
            }
            abgebrochen |= f.abgebrochen();
            Ok(!abgebrochen)
        };
        let weiter = durchgang().and_then(|weiter| {
            z.mit(|h| durchgang_erledigt(h, &ids))?;
            Ok(weiter)
        });
        match weiter {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                fehler = Some(e);
                break;
            }
        }
    }
    if abgebrochen && let Err(e) = z.mit(alles_vergessen) {
        // Was noch vorgemerkt ist, bleibt ohne KI (wie nach „Nicht einordnen“).
        fehler.get_or_insert(e);
    }

    let (n_ki, neuester, monate) = match z.mit(|h| ki_zuordnungen(h, &alle_ids)) {
        Ok(z) => z,
        Err(e) => match fehler {
            None => return Err(e),
            Some(_) => (0, None, 0),
        },
    };
    let mut saetze = Vec::new();
    if alle_ids.is_empty() {
        saetze.push("Es gab keine neuen Buchungen einzuordnen.".to_string());
    } else {
        saetze.push(format!(
            "Nach dem Einlesen ({}):",
            mehrzahl(alle_ids.len(), "neue Buchung", "neue Buchungen")
        ));
        if kat.gefunden == 0 {
            saetze.push("Alle neuen Buchungen hatten schon eine Kategorie (Regeln, Händlerwissen oder frühere Zuordnungen).".into());
        } else {
            saetze.push(kat.text.clone());
        }
        saetze.extend(vertrag_saetze);
        if ergaenzt > 0 {
            saetze.push(format!(
                "{} von der KI ergänzt – das Formular ist beim Öffnen gleich ausgefüllt.",
                mehrzahl(ergaenzt, "weiterer Vorschlag", "weitere Vorschläge")
            ));
        }
        if abgebrochen && !kat.abgebrochen {
            saetze.push("Abgebrochen – was bis dahin eingeordnet war, bleibt.".into());
        }
        if budget && !kat.text.contains("Monatsbudget") {
            saetze.push(protokoll::Grund::BudgetErreicht.text());
        }
    }
    if let Some(e) = &fehler {
        saetze.push(fehler_satz(e));
    }
    let text = saetze.join(" ");
    // Kurz für die Meldung unten rechts; der ganze Satz steht im Protokoll und unter KI und Automatik.
    // Dieselbe Zählung wie im Satz der Kategorien („4 automatisch zugeordnet, 1 als Vorschlag“).
    let mut teile = Vec::new();
    if kat.automatisch > 0 {
        teile.push(format!("{} von der KI zugeordnet", kat.automatisch));
    }
    if kat.vorgeschlagen > 0 {
        teile.push(format!(
            "{} zum Bestätigen",
            mehrzahl(kat.vorgeschlagen, "Vorschlag", "Vorschläge")
        ));
    }
    if kat.rueckfragen > 0 {
        teile.push(format!(
            "{} in „Zu erledigen“",
            mehrzahl(kat.rueckfragen, "Rückfrage", "Rückfragen")
        ));
    }
    let ohne = kat.offen.saturating_sub(kat.rueckfragen_buchungen);
    if ohne > 0 {
        teile.push(format!("{ohne} ohne Kategorie"));
    }
    if vertraege_eingeordnet > 0 {
        teile.push(format!(
            "{} eingeordnet",
            mehrzahl(
                vertraege_eingeordnet,
                "Vertragsvorschlag",
                "Vertragsvorschläge"
            )
        ));
    }
    if ergaenzt > 0 {
        teile.push(format!(
            "{} ergänzt",
            mehrzahl(ergaenzt, "weiterer Vorschlag", "weitere Vorschläge")
        ));
    }
    let mut kurz = if alle_ids.is_empty() {
        "Es gab keine neuen Buchungen einzuordnen.".to_string()
    } else if teile.is_empty() {
        format!(
            "{} eingelesen; Regeln und Händlerwissen hatten schon alles zugeordnet.",
            mehrzahl(alle_ids.len(), "neue Buchung", "neue Buchungen")
        )
    } else {
        format!(
            "{} eingelesen: {}.",
            mehrzahl(alle_ids.len(), "neue Buchung", "neue Buchungen"),
            teile.join(", ")
        )
    };
    if fehler.is_some() {
        // Ein Fehler: der ganze Satz, mit Grund und was mit den Buchungen geschieht.
        kurz = text.clone();
    } else if abgebrochen {
        kurz.push_str(" Abgebrochen – was bis dahin eingeordnet war, bleibt.");
    } else if budget {
        kurz.push_str(&format!(" {}", protokoll::Grund::BudgetErreicht.text()));
    } else if kat.ton == "achtung" {
        // Ein Fehler der KI (nicht erreichbar …): dann der ganze Satz mit dem Grund.
        kurz = text.clone();
    }
    let ton = if fehler.is_some() || abgebrochen || budget || kat.ton == "achtung" {
        "achtung"
    } else if kat.offen == 0 && kat.rueckfragen_buchungen == 0 {
        "gut"
    } else {
        "info"
    };
    let sprung = neuester.filter(|_| n_ki > 0).map(|tag| Sprung {
        text: if monate > 1 {
            format!(
                "Zuordnungen der KI ansehen ({} {})",
                protokoll::monatsname(tag),
                tag.year()
            )
        } else {
            format!(
                "{} der KI ansehen",
                mehrzahl(n_ki, "Zuordnung", "Zuordnungen")
            )
        },
        seite: "geld".into(),
        reiter: "buchungen".into(),
        monat: datum::iso(tag)[..7].to_string(),
        herkunft: "ki".into(),
    });
    let geschrieben = z.mit(|h| {
        if !alle_ids.is_empty() {
            // Genau ein Eintrag je Lauf (auch nach einem Fehler).
            h.protokollieren(Quelle::Ki, PROTOKOLL_ART, &text)?;
            h.conn.execute(
                "INSERT INTO ki_nach_einlesen_lauf(tag, buchungen, ki_zuordnungen, text, ton, monat)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    datum::iso(heute),
                    alle_ids.len() as i64,
                    n_ki as i64,
                    text,
                    ton,
                    sprung.as_ref().map(|s| s.monat.clone())
                ],
            )?;
        }
        Ok(())
    });
    if let Err(e) = geschrieben {
        // Nicht einmal das Protokoll ließ sich schreiben (Haushalt inzwischen gesperrt?): Der erste
        // Fehler zählt. Die Vormerkung steht noch in der Datei.
        return Err(fehler.unwrap_or(e));
    }
    f.melden(&Stand {
        titel: TITEL.into(),
        schritt: "Fertig".into(),
        ..Default::default()
    });
    Ok(Lauf {
        ende: Ende {
            titel: TITEL.into(),
            text: kurz,
            ton: ton.into(),
            // Kein Dialog von selbst: Der Lauf startet ungefragt; seine Rückfragen stehen in
            // „Zu erledigen“ (und im Satz oben).
            rueckfragen: 0,
        },
        sprung,
        bericht: text,
        buchungen: alle_ids.len(),
        ki_zuordnungen: n_ki,
        ki_automatisch: kat.automatisch,
        ki_vorschlaege: kat.vorgeschlagen,
        abgebrochen,
        fehler: fehler.as_ref().map(fehler_satz),
    })
}

/// Satz, wenn ein Lauf mit einem Fehler aufhört.
fn fehler_satz(e: &Fehler) -> String {
    let grund = e.to_string();
    let grund = grund.trim_end();
    let punkt = if grund.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    format!(
        "Der Lauf hörte vorzeitig auf: {grund}{punkt} Was bis dahin eingeordnet war, bleibt; die übrigen neuen Buchungen bleiben vorgemerkt und kommen beim nächsten Lauf dran."
    )
}

/// Ergänzt die Vorschläge zu den Aufgaben `aufgaben` (ein Durchgang im Vorabruf). Gibt zurück, wie
/// viele eine Ergänzung der KI bekommen haben.
fn ergaenzen(h: &Haushalt, heute: Tag, aufgaben: &[i64]) -> Ergebnis<usize> {
    let gesucht: HashSet<i64> = aufgaben.iter().copied().collect();
    let offen: HashMap<String, i64> = aufgaben::offene(h)?
        .into_iter()
        .filter(|a| gesucht.contains(&a.id))
        .map(|a| (a.schluessel, a.id))
        .collect();
    let mut n = 0;
    for f in crate::vorschlaege::funde(h)? {
        let Some(aufgabe) = offen.get(&f.schluessel()) else {
            continue;
        };
        if !matches!(f.art, FundArt::Planposten | FundArt::Besitz) {
            continue;
        }
        if vorschlag::ergaenzen(h, heute, *aufgabe, &f, f.art)?.is_some()
            && schon_ergaenzt(h, *aufgabe)?
        {
            n += 1;
        }
    }
    Ok(n)
}

// ── Ansicht (System › KI und Automatik) ─────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
pub struct WahlPunkt {
    pub kennung: String,
    pub titel: String,
    pub text: String,
    pub gewaehlt: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct LetzterLauf {
    /// „04.12.2026“
    pub tag: String,
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: String,
    pub sprung: Option<Sprung>,
}

#[derive(Clone, Debug, Serialize)]
pub struct NachEinlesenAnsicht {
    pub wahl: Vec<WahlPunkt>,
    /// Was gerade gilt: `automatisch`, `fragen` oder `aus` (bei „Passend zum Anbieter“ aufgelöst).
    pub modus: Modus,
    /// Kurz für die Kopfzeile des Abschnitts, z. B. „automatisch (kostenloses Modell)“.
    pub status: String,
    /// Satz, was nach dem nächsten Einlesen geschieht.
    pub text: String,
    /// Dasselbe kurz für die zugeklappte Zeile des Abschnitts.
    pub kurz: String,
    /// Vorgemerkte Buchungen, die auf die Antwort zur Aufgabe warten.
    pub wartend: usize,
    pub letzter: Option<LetzterLauf>,
}

pub fn ansicht(h: &Haushalt) -> Ergebnis<NachEinlesenAnsicht> {
    let gewaehlt = wahl(h)?;
    let m = modus(h)?;
    let a = protokoll::anbindung(h)?;
    let bereit = a.bereit();
    let status = if !bereit {
        "KI aus".to_string()
    } else if gewaehlt == "standard" {
        format!(
            "{} ({})",
            m.text(),
            if a.kostenlos() {
                "kostenloses Modell"
            } else {
                "Anbieter mit Kosten"
            }
        )
    } else {
        m.text().to_string()
    };
    let text = if !bereit {
        "Die KI ist aus oder nicht bereit: Nach dem Einlesen ordnen Regeln und Händlerwissen zu, was sie kennen. Der Rest bleibt ohne Kategorie."
    } else {
        match m {
            Modus::Automatisch => {
                "Nach jedem Einlesen ordnet die KI die neuen Buchungen ohne Kategorie im Hintergrund ein, ordnet Vertragsvorschläge ein und ergänzt weitere Vorschläge. Unten rechts sehen Sie, woran sie arbeitet; am Ende kommt eine Meldung mit den Zuordnungen der KI."
            }
            Modus::Fragen => {
                "Nach dem Einlesen fragt eine Aufgabe in „Zu erledigen“, ob die KI die neuen Buchungen einordnen soll – mit geschätzten Kosten."
            }
            Modus::Aus => {
                "Nach dem Einlesen ordnen nur Regeln und Händlerwissen zu. Die KI arbeitet nur, wenn Sie „Kategorien vergeben“ starten."
            }
        }
    }
    .to_string();
    let kurz = if !bereit {
        "Ohne KI ordnen Regeln und Händlerwissen zu"
    } else {
        match m {
            Modus::Automatisch => "Neue Buchungen ordnet die KI gleich nach dem Einlesen ein",
            Modus::Fragen => "Nach dem Einlesen fragt eine Aufgabe, ob die KI starten soll",
            Modus::Aus => "Nach dem Einlesen ordnen nur Regeln und Händlerwissen zu",
        }
    }
    .to_string();
    let wartend = vorgemerkt(h, false)?.len();
    let letzter = h
        .conn
        .query_row(
            "SELECT tag, text, ton, ki_zuordnungen, monat FROM ki_nach_einlesen_lauf
             ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .ok()
        .map(|(tag, text, ton, n, monat)| LetzterLauf {
            tag: datum::lesen(&tag).map(datum::anzeigen).unwrap_or(tag),
            text,
            ton,
            sprung: monat.filter(|_| n > 0).map(|monat| Sprung {
                text: format!(
                    "{} der KI ansehen",
                    mehrzahl(n as usize, "Zuordnung", "Zuordnungen")
                ),
                seite: "geld".into(),
                reiter: "buchungen".into(),
                monat,
                herkunft: "ki".into(),
            }),
        });
    Ok(NachEinlesenAnsicht {
        wahl: WAHL
            .iter()
            .map(|(k, t, e)| WahlPunkt {
                kennung: k.to_string(),
                titel: t.to_string(),
                text: e.to_string(),
                gewaehlt: *k == gewaehlt,
            })
            .collect(),
        modus: m,
        status,
        text,
        kurz,
        wartend,
        letzter,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn werte_der_einstellung() {
        assert_eq!(wert_pruefen(" fragen ").unwrap(), "fragen");
        assert!(wert_pruefen("immer").is_err());
        assert_eq!(Modus::Fragen.text(), "nur fragen");
    }

    #[test]
    fn was_text_zaehlt_auf() {
        let mut v = Vorhaben::default();
        assert_eq!(was_text(&v), "");
        v.schaetzung.an_ki = 37;
        assert_eq!(was_text(&v), "37 neue Buchungen");
        v.vertraege = vec![1, 2];
        assert_eq!(was_text(&v), "37 neue Buchungen und 2 Vertragsvorschläge");
        v.ergaenzen = vec![3];
        assert_eq!(
            was_text(&v),
            "37 neue Buchungen, 2 Vertragsvorschläge und 1 weiteren Vorschlag"
        );
    }
}
