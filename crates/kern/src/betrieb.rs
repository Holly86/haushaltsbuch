//! S2 · Betriebe mit EÜR: Wirtschaftsjahr, Umsatzsteuerstatus, Einnahmen/Ausgaben nach Zufluss/Abfluss,
//! Forderungen, Verbindlichkeiten, Anlagen mit Abschreibung, Einlagen/Entnahmen, Steuerrücklage.
//! Siehe docs/PLAN-SCHRITT-3.md.
//!
//! Aufbau:
//! - [`journal`]: jede Zeile, die für einen Betrieb zählt, die Zeilen der Anlage EÜR und ihre Summen.
//!   Mit Bankbewegung hängt eine Zeile an `steuern::zuordnen` (Ziel „Betrieb“) – so zählt ein
//!   Betrag genau einmal (Abnahmefall 7).
//! - [`rechnungen`]: Ausgangsrechnungen (Forderungen) und unbezahlte Eingangsrechnungen. Erst die
//!   Zahlung kommt in die EÜR (Abnahmefall 5).
//! - [`anlagen`]: Anlagenverzeichnis mit linearer, monatsgenauer Abschreibung.
//! - [`ruecklage`]: Steuerrücklage über einen Rücklagentopf (Abnahmefall 16), geplante Entnahme und
//!   die erwarteten Geldbewegungen für die Vorschau (Abnahmefall 15).
//! - [`ansicht`]: fertige Ansichten für die Oberfläche.
//!
//! Das Programm berechnet keine Einkommensteuer und übermittelt nichts an das Finanzamt.

pub mod anlagen;
pub mod ansicht;
pub mod journal;
pub mod rechnungen;
pub mod ruecklage;

use crate::aufgaben::{self, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub const AUFGABE_FORDERUNG: &str = "betrieb.forderung_ueberfaellig";
pub const AUFGABE_STEUER: &str = "betrieb.steuer_faellig";
pub const AUFGABE_JAHRESWECHSEL: &str = "betrieb.jahreswechsel";
pub const AUFGABE_RECHNUNG_LESEN: &str = "betrieb.rechnung_lesen";

/// Namen der Kennzahlen dieses Moduls.
pub mod schluessel {
    pub fn einnahmen(betrieb: i64, jahr: i32) -> String {
        format!("betrieb:{betrieb}:{jahr}:einnahmen")
    }
    pub fn ausgaben(betrieb: i64, jahr: i32) -> String {
        format!("betrieb:{betrieb}:{jahr}:ausgaben")
    }
    pub fn gewinn(betrieb: i64, jahr: i32) -> String {
        format!("betrieb:{betrieb}:{jahr}:gewinn")
    }
    pub fn ust_zahllast(betrieb: i64, jahr: i32) -> String {
        format!("betrieb:{betrieb}:{jahr}:ust_zahllast")
    }
    pub fn zeile(betrieb: i64, jahr: i32, zeile: &str) -> String {
        format!("betrieb:{betrieb}:{jahr}:zeile:{zeile}")
    }
    pub fn forderung_offen(rechnung: i64) -> String {
        format!("betrieb_rechnung:{rechnung}:offen")
    }
    pub fn forderungen_offen(betrieb: i64) -> String {
        format!("betrieb:{betrieb}:forderungen_offen")
    }
    pub fn steuer_offen(betrieb: i64) -> String {
        format!("betrieb:{betrieb}:steuer_offen")
    }
    pub fn ruecklage_fehlt(betrieb: i64) -> String {
        format!("betrieb:{betrieb}:ruecklage_fehlt")
    }
    pub fn ruecklage_vorschlag(betrieb: i64, jahr: i32) -> String {
        format!("betrieb:{betrieb}:{jahr}:ruecklage_vorschlag")
    }
    pub fn entnahme(betrieb: i64) -> String {
        format!("betrieb:{betrieb}:entnahme")
    }
    pub fn buchwert(anlage: i64, jahr: i32) -> String {
        format!("betrieb_anlage:{anlage}:{jahr}:buchwert")
    }
    pub fn afa(anlage: i64, jahr: i32) -> String {
        format!("betrieb_anlage:{anlage}:{jahr}:afa")
    }
}

/// Umsatzsteuer-Status eines Betriebs an einem Tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UstStatus {
    Kleinunternehmer,
    Regel,
}

impl UstStatus {
    pub fn als_text(self) -> &'static str {
        match self {
            UstStatus::Kleinunternehmer => "kleinunternehmer",
            UstStatus::Regel => "regel",
        }
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            UstStatus::Kleinunternehmer => "Kleinunternehmer (ohne Umsatzsteuer)",
            UstStatus::Regel => "Regelbesteuerung (mit Umsatzsteuer)",
        }
    }

    pub fn lesen(text: &str) -> UstStatus {
        if text == "regel" {
            UstStatus::Regel
        } else {
            UstStatus::Kleinunternehmer
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Betrieb {
    pub id: i64,
    pub name: String,
    pub person_id: i64,
    /// Name der Inhaberin oder des Inhabers.
    pub person: String,
    pub taetigkeit: String,
    pub steuernummer: String,
    /// Monat, in dem das Wirtschaftsjahr beginnt (1 = Kalenderjahr).
    pub wj_beginn: u8,
    pub entnahme_konto_id: Option<i64>,
    pub entnahme_tag: Option<u8>,
    pub ruecklage_id: Option<i64>,
    pub kredit_vertrag_id: Option<i64>,
    pub aktiv: bool,
    /// Konten des Betriebs; das erste ist das Hauptkonto.
    pub konten: Vec<i64>,
    /// Status-Wechsel, aufsteigend nach Datum.
    pub ust: Vec<(Tag, UstStatus)>,
}

impl Betrieb {
    /// Wirtschaftsjahr, zu dem ein Tag gehört. Ein abweichendes Wirtschaftsjahr heißt nach dem
    /// Kalenderjahr, in dem es endet.
    pub fn wirtschaftsjahr(&self, tag: Tag) -> i32 {
        if self.wj_beginn > 1 && tag.month() as u8 >= self.wj_beginn {
            tag.year() + 1
        } else {
            tag.year()
        }
    }

    /// Erster Monat des Wirtschaftsjahrs.
    pub fn wj_start(&self, jahr: i32) -> Monat {
        if self.wj_beginn > 1 {
            Monat {
                jahr: jahr - 1,
                monat: self.wj_beginn,
            }
        } else {
            Monat { jahr, monat: 1 }
        }
    }

    /// Erster und letzter Tag des Wirtschaftsjahrs.
    pub fn wj_grenzen(&self, jahr: i32) -> (Tag, Tag) {
        let start = self.wj_start(jahr);
        (start.erster(), start.plus(11).letzter())
    }

    /// „2026“ oder „Juli 2025 bis Juni 2026“.
    pub fn wj_text(&self, jahr: i32) -> String {
        if self.wj_beginn == 1 {
            jahr.to_string()
        } else {
            let start = self.wj_start(jahr);
            format!("{} bis {}", start.titel(), start.plus(11).titel())
        }
    }

    /// Status am Tag: der jüngste Eintrag bis dahin, davor Kleinunternehmer.
    pub fn ust_am(&self, tag: Tag) -> UstStatus {
        self.ust
            .iter()
            .rev()
            .find(|(ab, _)| *ab <= tag)
            .map(|(_, s)| *s)
            .unwrap_or(UstStatus::Kleinunternehmer)
    }

    /// Wechselt der Status in diesem Wirtschaftsjahr? Dann das Datum und der neue Status.
    pub fn ust_wechsel_im(&self, jahr: i32) -> Option<(Tag, UstStatus)> {
        let (von, bis) = self.wj_grenzen(jahr);
        self.ust
            .iter()
            .find(|(ab, _)| *ab > von && *ab <= bis)
            .copied()
    }

    pub fn hauptkonto(&self) -> Option<i64> {
        self.konten.first().copied()
    }
}

/// Eingabe aus der Oberfläche: Betrieb anlegen (ohne `id`) oder ändern.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BetriebEingabe {
    #[serde(default)]
    pub id: Option<i64>,
    pub name: String,
    pub person_id: i64,
    #[serde(default)]
    pub taetigkeit: String,
    #[serde(default)]
    pub steuernummer: String,
    #[serde(default = "eins")]
    pub wj_beginn: u8,
    #[serde(default)]
    pub konten: Vec<i64>,
    #[serde(default)]
    pub entnahme_konto_id: Option<i64>,
    #[serde(default)]
    pub entnahme_tag: Option<u8>,
    #[serde(default)]
    pub kredit_vertrag_id: Option<i64>,
}

fn eins() -> u8 {
    1
}

pub(crate) fn ungueltig<T>(text: impl Into<String>) -> Ergebnis<T> {
    Err(Fehler::Ungueltig(text.into()))
}

pub(crate) fn tag_lesen(text: &str, was: &str) -> Ergebnis<Tag> {
    datum::lesen(text).ok_or_else(|| {
        Fehler::Ungueltig(format!(
            "Bitte {was} als Datum angeben, zum Beispiel 30.11.2026."
        ))
    })
}

pub(crate) fn tag_optional(text: &str, was: &str) -> Ergebnis<Option<Tag>> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        tag_lesen(text, was).map(Some)
    }
}

pub(crate) fn zahl_einstellung(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    crate::besitz::zahl_einstellung(h, schluessel)
}

/// Alle Betriebe (auch stillgelegte), nach Namen der Reihenfolge ihrer Anlage.
pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Betrieb>> {
    let mut stmt = h.conn.prepare(
        "SELECT b.id, b.name, b.person_id, COALESCE(p.name, ''), b.taetigkeit, b.steuernummer, b.wj_beginn,
                b.entnahme_konto_id, b.entnahme_tag,
                (SELECT r.id FROM ruecklage r WHERE r.id = b.ruecklage_id),
                (SELECT v.id FROM vertrag v WHERE v.id = b.kredit_vertrag_id), b.aktiv
         FROM betrieb b LEFT JOIN person p ON p.id = b.person_id ORDER BY b.id",
    )?;
    let mut liste: Vec<Betrieb> = stmt
        .query_map([], |r| {
            Ok(Betrieb {
                id: r.get(0)?,
                name: r.get(1)?,
                person_id: r.get(2)?,
                person: r.get(3)?,
                taetigkeit: r.get(4)?,
                steuernummer: r.get(5)?,
                wj_beginn: r.get(6)?,
                entnahme_konto_id: r.get(7)?,
                entnahme_tag: r.get(8)?,
                ruecklage_id: r.get(9)?,
                kredit_vertrag_id: r.get(10)?,
                aktiv: r.get(11)?,
                konten: Vec::new(),
                ust: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut stmt = h.conn.prepare(
        "SELECT bk.betrieb_id, bk.konto_id FROM betrieb_konto bk JOIN konto k ON k.id = bk.konto_id
         ORDER BY (k.art = 'betrieb') DESC, k.sortierung, k.id",
    )?;
    let konten: Vec<(i64, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut stmt = h
        .conn
        .prepare("SELECT betrieb_id, ab, status FROM betrieb_ust ORDER BY ab")?;
    let ust: Vec<(i64, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for b in &mut liste {
        b.konten = konten
            .iter()
            .filter(|(id, _)| *id == b.id)
            .map(|(_, k)| *k)
            .collect();
        b.ust = ust
            .iter()
            .filter(|(id, _, _)| *id == b.id)
            .filter_map(|(_, ab, s)| Some((datum::lesen(ab)?, UstStatus::lesen(s))))
            .collect();
    }
    Ok(liste)
}

pub fn laden(h: &Haushalt, id: i64) -> Ergebnis<Betrieb> {
    alle(h)?
        .into_iter()
        .find(|b| b.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diesen Betrieb gibt es nicht mehr.".into()))
}

/// Legt einen Betrieb an oder ändert ihn. Antwort: seine Kennung.
pub fn speichern(h: &Haushalt, e: &BetriebEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let name = e.name.trim();
    if name.is_empty() {
        return ungueltig("Der Betrieb braucht einen Namen.");
    }
    let person: Option<String> = h
        .conn
        .query_row(
            "SELECT name FROM person WHERE id = ?1",
            params![e.person_id],
            |r| r.get(0),
        )
        .optional()?;
    if person.is_none() {
        return ungueltig("Bitte wählen, wem der Betrieb gehört.");
    }
    // 0 = nicht angegeben: Kalenderjahr.
    let wj_beginn = e.wj_beginn.max(1);
    if !(1..=12).contains(&wj_beginn) {
        return ungueltig("Das Wirtschaftsjahr beginnt in einem Monat von 1 bis 12.");
    }
    if let Some(tag) = e.entnahme_tag
        && !(1..=31).contains(&tag)
    {
        return ungueltig("Der Tag der Entnahme liegt zwischen 1 und 31.");
    }
    if e.entnahme_konto_id.is_some() != e.entnahme_tag.is_some() {
        return ungueltig("Für eine geplante Entnahme bitte Zielkonto und Tag im Monat angeben.");
    }
    if let Some(ziel) = e.entnahme_konto_id
        && e.konten.contains(&ziel)
    {
        return ungueltig(
            "Die Entnahme geht auf ein Konto des Haushalts, nicht auf ein Konto des Betriebs.",
        );
    }
    for konto in &e.konten {
        let fremd: Option<String> = h
            .conn
            .query_row(
                "SELECT b.name FROM betrieb_konto bk JOIN betrieb b ON b.id = bk.betrieb_id
                 WHERE bk.konto_id = ?1 AND bk.betrieb_id <> ?2",
                params![konto, e.id.unwrap_or(0)],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(fremd) = fremd {
            return ungueltig(format!("Dieses Konto gehört schon zum Betrieb „{fremd}“."));
        }
    }
    let schritt = h.schritt()?;
    let id = match e.id {
        Some(id) => {
            laden(h, id)?;
            h.conn.execute(
                "UPDATE betrieb SET name = ?2, person_id = ?3, taetigkeit = ?4, steuernummer = ?5, wj_beginn = ?6,
                        entnahme_konto_id = ?7, entnahme_tag = ?8, kredit_vertrag_id = ?9 WHERE id = ?1",
                params![
                    id,
                    name,
                    e.person_id,
                    e.taetigkeit.trim(),
                    e.steuernummer.trim(),
                    wj_beginn,
                    e.entnahme_konto_id,
                    e.entnahme_tag,
                    e.kredit_vertrag_id
                ],
            )?;
            id
        }
        None => {
            h.conn.execute(
                "INSERT INTO betrieb(name, person_id, taetigkeit, steuernummer, wj_beginn, entnahme_konto_id,
                                     entnahme_tag, kredit_vertrag_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    name,
                    e.person_id,
                    e.taetigkeit.trim(),
                    e.steuernummer.trim(),
                    wj_beginn,
                    e.entnahme_konto_id,
                    e.entnahme_tag,
                    e.kredit_vertrag_id
                ],
            )?;
            let id = h.conn.last_insert_rowid();
            h.protokollieren(
                Quelle::Hand,
                "betrieb",
                &format!("Betrieb „{name}“ angelegt"),
            )?;
            id
        }
    };
    h.conn.execute(
        "DELETE FROM betrieb_konto WHERE betrieb_id = ?1",
        params![id],
    )?;
    for konto in &e.konten {
        h.conn.execute(
            "INSERT INTO betrieb_konto(konto_id, betrieb_id) VALUES (?1, ?2)",
            params![konto, id],
        )?;
    }
    schritt.commit()?;
    Ok(id)
}

/// Legt fest, welcher Umsatzsteuer-Status ab einem Tag gilt.
pub fn ust_setzen(h: &Haushalt, betrieb_id: i64, ab: Tag, status: UstStatus) -> Ergebnis<()> {
    h.schreibbar()?;
    let b = laden(h, betrieb_id)?;
    h.conn.execute(
        "INSERT INTO betrieb_ust(betrieb_id, ab, status) VALUES (?1, ?2, ?3)
         ON CONFLICT(betrieb_id, ab) DO UPDATE SET status = excluded.status",
        params![betrieb_id, datum::iso(ab), status.als_text()],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!(
            "{}: ab {} {}",
            b.name,
            datum::anzeigen(ab),
            status.anzeige()
        ),
    )
}

/// Nimmt einen Status-Wechsel wieder heraus.
pub fn ust_entfernen(h: &Haushalt, betrieb_id: i64, ab: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "DELETE FROM betrieb_ust WHERE betrieb_id = ?1 AND ab = ?2",
        params![betrieb_id, datum::iso(ab)],
    )?;
    Ok(())
}

/// Räumt auf, was an verschwundenen Buchungen hing (entfallene Vormerkung): Journalzeilen ohne
/// ihre steuerliche Zuordnung und Steuerzahlungen ohne Buchung. Rechnungen sind danach wieder offen.
pub(crate) fn aufraeumen(h: &Haushalt) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    h.conn.execute(
        "DELETE FROM betrieb_posten WHERE zuordnung_id IS NOT NULL
         AND zuordnung_id NOT IN (SELECT id FROM steuer_zuordnung)",
        [],
    )?;
    h.conn.execute(
        "UPDATE betrieb_steuer SET umsatz_id = NULL WHERE umsatz_id IS NOT NULL
         AND umsatz_id NOT IN (SELECT id FROM umsatz)",
        [],
    )?;
    rechnungen::status_nachziehen(h)
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "betrieb.…").
/// Die Aufgaben dieses Moduls sind Hinweise mit Sprung; „Ist in Ordnung“ blendet sie aus.
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

/// Wird nach jedem Buchen neuer Umsätze aufgerufen (siehe `buchungen::nach_dem_buchen`).
/// Ordnet Zahlungseingänge offenen Forderungen zu (Abnahmefall 5), Abgänge offenen
/// Verbindlichkeiten und eingetragenen Steuerzahlungen (Abnahmefall 16). Mehrfach aufrufbar:
/// Eine Buchung, die schon zählt, wird nie ein zweites Mal gezählt.
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    if h.ist_nur_lesend() || neue_umsaetze.is_empty() {
        return Ok(());
    }
    let gibt_betriebe: bool =
        h.conn
            .query_row("SELECT EXISTS(SELECT 1 FROM betrieb)", [], |r| r.get(0))?;
    if !gibt_betriebe {
        return Ok(());
    }
    aufraeumen(h)?;
    rechnungen::abgleichen(h, neue_umsaetze)?;
    ruecklage::steuerzahlungen_erkennen(h, neue_umsaetze)
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt. Eine Rechnung, in deren Text der Name
/// oder die Steuernummer eines eigenen Betriebs steht, ist eine Ausgangsrechnung: Daraus wird eine
/// Forderung. Alles andere bleibt unberührt (Einkaufsrechnungen behandelt der Bereich Besitz).
/// Mehrfach aufrufbar ohne Doppeltes.
pub fn dokument_abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Option<String>> {
    if art != "rechnung" || h.ist_nur_lesend() {
        return Ok(None);
    }
    rechnungen::aus_dokument(h, dokument_id)
}

/// Erwartete Geldbewegungen der Betriebe für die Vorschau (heute bis `ende`): offene Forderungen
/// am erwarteten Zahlungstag, offene Verbindlichkeiten, geplante Entnahmen als Umbuchung
/// Betrieb → Haushalt. Wird von `prognose::Grundlage::laden` aufgerufen (Abnahmefall 15).
pub fn prognose_ereignisse(
    h: &Haushalt,
    heute: Tag,
    ende: Tag,
) -> Ergebnis<Vec<crate::prognose::Ereignis>> {
    ruecklage::prognose_ereignisse(h, heute, ende)
}

/// Meldet in „Zu erledigen“, was bei den Betrieben vom Datum abhängt, und erledigt, was sich
/// von selbst gelöst hat: überfällige Kundenrechnung, fällige Steuerzahlung, Prüffall am
/// Jahreswechsel. Mehrfach aufrufbar.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let schritt = h.schritt()?;
    let mut aktuell: Vec<String> = Vec::new();
    let erinnern = zahl_einstellung(h, "betrieb.forderung_erinnern_tage")?;
    let vorlauf = zahl_einstellung(h, "betrieb.steuer_vorlauf_tage")?;
    for b in alle(h)?.into_iter().filter(|b| b.aktiv) {
        for r in rechnungen::alle(h, b.id)? {
            if r.status != rechnungen::Status::Offen
                || r.richtung != rechnungen::Richtung::Forderung
                || (heute - r.faellig).whole_days() < erinnern.max(1)
            {
                continue;
            }
            let key = format!("{AUFGABE_FORDERUNG}:{}", r.id);
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &key,
                    art: AUFGABE_FORDERUNG,
                    titel: &format!("{} hat noch nicht gezahlt", r.partner),
                    text: &format!(
                        "{}: Rechnung{} über {}, offen {}. Fällig war sie am {}.",
                        b.name,
                        if r.nummer.is_empty() {
                            String::new()
                        } else {
                            format!(" {}", r.nummer)
                        },
                        r.betrag.anzeigen(),
                        r.offen().anzeigen(),
                        datum::anzeigen(r.faellig)
                    ),
                    wichtig: false,
                    faellig: Some(r.faellig),
                    bezug: Some(Bezug {
                        art: "betrieb_rechnung".into(),
                        id: r.id,
                    }),
                    antworten: Vec::new(),
                },
                false,
            )?;
            aktuell.push(key);
        }
        for s in ruecklage::steuern(h, b.id)? {
            if s.umsatz_id.is_some() || (s.faellig - heute).whole_days() > vorlauf {
                continue;
            }
            let key = format!("{AUFGABE_STEUER}:{}", s.id);
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &key,
                    art: AUFGABE_STEUER,
                    titel: &format!("{} zahlen: {}", s.bezeichnung, s.betrag.anzeigen()),
                    text: &format!(
                        "{}: fällig am {}. Das Programm überweist nichts – nach der Zahlung löst die Buchung die Rücklage.",
                        b.name,
                        datum::anzeigen(s.faellig)
                    ),
                    wichtig: s.faellig < heute,
                    faellig: Some(s.faellig),
                    bezug: Some(Bezug {
                        art: "betrieb".into(),
                        id: b.id,
                    }),
                    antworten: Vec::new(),
                },
                false,
            )?;
            aktuell.push(key);
        }
        for p in journal::pruefaelle(h, b.id)? {
            let key = format!("{AUFGABE_JAHRESWECHSEL}:{}", p.id);
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &key,
                    art: AUFGABE_JAHRESWECHSEL,
                    titel: &format!("Zu welchem Jahr gehört „{}“?", p.titel()),
                    text: &format!(
                        "{}: {} am {} gezahlt, nah am Jahreswechsel. Regelmäßige Zahlungen können zum anderen Jahr gehören.",
                        b.name,
                        p.betrag.anzeigen(),
                        datum::anzeigen(p.zahlungsdatum)
                    ),
                    wichtig: false,
                    faellig: None,
                    bezug: Some(Bezug {
                        art: "betrieb_posten".into(),
                        id: p.id,
                    }),
                    antworten: Vec::new(),
                },
                false,
            )?;
            aktuell.push(key);
        }
    }
    for a in aufgaben::offene(h)? {
        if [AUFGABE_FORDERUNG, AUFGABE_STEUER, AUFGABE_JAHRESWECHSEL].contains(&a.art.as_str())
            && !aktuell.contains(&a.schluessel)
        {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    schritt.commit()?;
    crate::uebergabe::aufgaben_aktualisieren(h, heute)?;
    // Schritt 8 · J: Erinnerung an den Jahresabschluss des Vorjahres.
    crate::jahresabschluss::aufgaben_aktualisieren(h, heute)
}

/// Übernimmt bestätigte oder automatisch eingeschätzte KI-Vorschläge (S5) als Rechnungen:
/// eigene Ausgangsrechnung → Forderung, Betriebsausgabe → Verbindlichkeit (wird mit der Zahlung
/// zur EÜR-Ausgabe; bar bezahlt lässt sie sich im Seitenpanel abschließen). Nur mit Betrieb,
/// Betrag und Datum aus dem Beleg; sonst bleibt der Vorschlag liegen. Mehrfach aufrufbar.
pub fn ki_uebernehmen(h: &Haushalt) -> Ergebnis<Vec<String>> {
    if h.ist_nur_lesend() {
        return Ok(Vec::new());
    }
    let mut saetze = Vec::new();
    for f in crate::ki::betrieb::forderungen_bereit(h)? {
        let (Some(betrieb_id), Some(betrag), Some(tag)) =
            (f.betrieb_id, f.brutto, f.rechnungsdatum)
        else {
            continue;
        };
        // Betrieb muss es (noch) geben; sonst bleibt der Vorschlag liegen.
        let gibt_betrieb: bool = h.conn.query_row(
            "SELECT count(*) > 0 FROM betrieb WHERE id = ?1",
            rusqlite::params![betrieb_id],
            |r| r.get(0),
        )?;
        if !gibt_betrieb {
            continue;
        }
        let schon: bool = h.conn.query_row(
            "SELECT count(*) > 0 FROM betrieb_rechnung WHERE dokument_id = ?1",
            rusqlite::params![f.dokument_id],
            |r| r.get(0),
        )?;
        if !schon {
            rechnungen::speichern(
                h,
                &rechnungen::RechnungEingabe {
                    id: None,
                    betrieb_id,
                    richtung: "forderung".into(),
                    partner: f
                        .kunde
                        .clone()
                        .unwrap_or_else(|| "Kunde (bitte ergänzen)".into()),
                    nummer: f.rechnungsnummer.clone().unwrap_or_default(),
                    beschreibung: String::new(),
                    rechnungsdatum: datum::iso(tag),
                    leistungsdatum: String::new(),
                    faellig: f.faellig.map(datum::iso).unwrap_or_default(),
                    betrag: betrag.zahl(),
                    ust_satz: ust_satz_aus(f.netto, f.umsatzsteuer),
                    zeile: String::new(),
                    dokument_id: Some(f.dokument_id),
                    notiz: "Von der KI vorbereitet".into(),
                },
            )?;
            saetze.push(format!(
                "Forderung für „{}“ über {} angelegt.",
                f.betrieb_hinweis,
                betrag.anzeigen()
            ));
        }
        crate::ki::betrieb::uebergeben(h, "forderung", f.dokument_id)?;
    }
    for a in crate::ki::betrieb::betriebsausgaben_bereit(h)? {
        let (Some(betrieb_id), Some(betrag), Some(tag)) = (a.betrieb_id, a.brutto, a.datum) else {
            continue;
        };
        // Betrieb muss es (noch) geben; sonst bleibt der Vorschlag liegen.
        let gibt_betrieb: bool = h.conn.query_row(
            "SELECT count(*) > 0 FROM betrieb WHERE id = ?1",
            rusqlite::params![betrieb_id],
            |r| r.get(0),
        )?;
        if !gibt_betrieb {
            continue;
        }
        let schon: bool = h.conn.query_row(
            "SELECT count(*) > 0 FROM betrieb_rechnung WHERE dokument_id = ?1",
            rusqlite::params![a.dokument_id],
            |r| r.get(0),
        )?;
        if !schon {
            rechnungen::speichern(
                h,
                &rechnungen::RechnungEingabe {
                    id: None,
                    betrieb_id,
                    richtung: "verbindlichkeit".into(),
                    partner: a
                        .aussteller
                        .clone()
                        .unwrap_or_else(|| "Lieferant (bitte ergänzen)".into()),
                    nummer: String::new(),
                    beschreibung: String::new(),
                    rechnungsdatum: datum::iso(tag),
                    leistungsdatum: String::new(),
                    faellig: String::new(),
                    betrag: betrag.zahl(),
                    ust_satz: ust_satz_aus(a.netto, a.umsatzsteuer),
                    zeile: String::new(),
                    dokument_id: Some(a.dokument_id),
                    notiz: "Von der KI vorbereitet".into(),
                },
            )?;
            saetze.push(format!(
                "Betriebsausgabe für „{}“ über {} vorgemerkt.",
                a.betrieb_hinweis,
                betrag.anzeigen()
            ));
        }
        crate::ki::betrieb::uebergeben(h, "betriebsausgabe", a.dokument_id)?;
    }
    Ok(saetze)
}

/// Steuersatz nur, wenn Netto und Steuer aus dem Beleg genau 19 % oder 7 % ergeben (ganzzahlig
/// geprüft, auf den Cent gerundet); sonst keiner – der Mensch ergänzt ihn.
fn ust_satz_aus(netto: Option<crate::Cent>, ust: Option<crate::Cent>) -> u8 {
    let (Some(n), Some(u)) = (netto, ust) else {
        return 0;
    };
    let (n, u) = (n.als_cent(), u.als_cent());
    for satz in [19_i64, 7] {
        if n > 0 && ((n * satz + 50) / 100 - u).abs() <= 1 {
            return satz as u8;
        }
    }
    0
}
