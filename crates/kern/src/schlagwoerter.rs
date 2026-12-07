//! Schritt 8 · S: Schlagwörter – freie Merkzeichen quer zu den Kategorien („Urlaub 2026“,
//! „Hochzeit“). Ein Schlagwort hängt an einer ganzen Buchung oder an einem Teil einer aufgeteilten
//! Buchung; eines an der ganzen Buchung gilt für alle ihre Teile.
//!
//! Gezählt wird nie hier: Auswertungen und Buchungsliste nehmen die Posten aus
//! [`crate::kategorien::summen`] (Umbuchungen zählen nie) und fragen nur, welche Schlagwörter ein
//! Posten trägt ([`Karte::fuer`]).
//!
//! Die KI darf Schlagwörter nur **vorschlagen** ([`ki_vorschlagen`]); gesetzt werden sie immer vom
//! Menschen ([`setzen`], [`mehrfach`]).

use crate::datei::Quelle;
use crate::datum::Tag;
use crate::kategorien::{self, normal};
use crate::ki::protokoll::{self, Auftrag};
use crate::ki::{antwort, schwaerzen};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use time::OffsetDateTime;

/// So lang darf ein Schlagwort höchstens sein (Zeichen).
pub const HOECHSTENS_ZEICHEN: usize = 40;
/// So viele Schlagwörter darf eine Buchung (oder ein Teil) höchstens tragen.
pub const HOECHSTENS_JE_BUCHUNG: usize = 10;
/// So viele Vorschläge zeigt der Dialog höchstens.
pub const HOECHSTENS_VORSCHLAEGE: usize = 5;
/// Kennung der KI-Aktion im Protokoll.
pub const KI_AKTION: &str = "schlagwort";

/// Ein vorhandenes Schlagwort mit der Zahl der Buchungen, die es tragen.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Schlagwort {
    pub id: i64,
    pub name: String,
    pub anzahl: usize,
}

/// Prüft und vereinheitlicht einen eingegebenen Namen: Leerraum zusammengefasst, höchstens
/// [`HOECHSTENS_ZEICHEN`] Zeichen, ohne Komma und Semikolon (die trennen Listen und Tabellen).
pub fn name_pruefen(text: &str) -> Ergebnis<String> {
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || !name.chars().any(char::is_alphanumeric) {
        return Err(Fehler::Ungueltig(
            "Ein Schlagwort braucht mindestens einen Buchstaben oder eine Ziffer.".into(),
        ));
    }
    if name.contains([',', ';']) {
        return Err(Fehler::Ungueltig(format!(
            "„{name}“: Komma und Semikolon trennen Schlagwörter – bitte ohne sie schreiben."
        )));
    }
    if name.chars().count() > HOECHSTENS_ZEICHEN {
        return Err(Fehler::Ungueltig(format!(
            "Ein Schlagwort hat höchstens {HOECHSTENS_ZEICHEN} Zeichen."
        )));
    }
    Ok(name)
}

/// Mehrere Namen prüfen, doppelte (Groß/klein egal) nur einmal.
fn namen_pruefen(namen: &[String]) -> Ergebnis<Vec<String>> {
    let mut aus: Vec<String> = Vec::new();
    for n in namen {
        let n = name_pruefen(n)?;
        if !aus.iter().any(|a| a.to_lowercase() == n.to_lowercase()) {
            aus.push(n);
        }
    }
    if aus.len() > HOECHSTENS_JE_BUCHUNG {
        return Err(Fehler::Ungueltig(format!(
            "Höchstens {HOECHSTENS_JE_BUCHUNG} Schlagwörter je Buchung oder Teil."
        )));
    }
    Ok(aus)
}

/// Alle Schlagwörter, nach Namen sortiert (Groß/klein egal).
pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Schlagwort>> {
    let mut stmt = h.conn.prepare(
        "SELECT s.id, s.name, COUNT(DISTINCT us.umsatz_id) FROM schlagwort s
         LEFT JOIN umsatz_schlagwort us ON us.schlagwort_id = s.id
         GROUP BY s.id ORDER BY s.name COLLATE NOCASE, s.id",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Schlagwort {
                id: r.get(0)?,
                name: r.get(1)?,
                anzahl: r.get::<_, i64>(2)? as usize,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Findet ein Schlagwort über seinen Namen (Groß/klein egal).
pub fn finden(h: &Haushalt, name: &str) -> Ergebnis<Option<Schlagwort>> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(alle(h)?
        .into_iter()
        .find(|s| s.name.to_lowercase() == name.to_lowercase()))
}

fn id_fuer(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    if let Some(id) = h
        .conn
        .query_row(
            "SELECT id FROM schlagwort WHERE name = ?1 COLLATE NOCASE",
            params![name],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(id);
    }
    h.conn.execute(
        "INSERT INTO schlagwort(name, angelegt) VALUES (?1, ?2)",
        params![name, zeit_schreiben(OffsetDateTime::now_utc())],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Schlagwörter, die keine Buchung mehr trägt, verschwinden (die Liste bleibt kurz).
fn aufraeumen(h: &Haushalt) -> Ergebnis<()> {
    h.conn.execute(
        "DELETE FROM schlagwort WHERE id NOT IN (SELECT schlagwort_id FROM umsatz_schlagwort)",
        [],
    )?;
    Ok(())
}

fn teile_anzahl(h: &Haushalt, umsatz_id: i64) -> Ergebnis<usize> {
    let n: i64 = h.conn.query_row(
        "SELECT COUNT(*) FROM umsatz_teil WHERE umsatz_id = ?1",
        params![umsatz_id],
        |r| r.get(0),
    )?;
    Ok(n as usize)
}

fn namen_an(h: &Haushalt, umsatz_id: i64, teil: usize) -> Ergebnis<Vec<String>> {
    let mut stmt = h.conn.prepare(
        "SELECT s.name FROM umsatz_schlagwort us JOIN schlagwort s ON s.id = us.schlagwort_id
         WHERE us.umsatz_id = ?1 AND us.teil = ?2 ORDER BY s.name COLLATE NOCASE",
    )?;
    let namen = stmt
        .query_map(params![umsatz_id, teil as i64], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(namen)
}

/// Schlagwörter einer Buchung: an der ganzen Buchung und je Teil (in der Reihenfolge der Teile).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct AnBuchung {
    pub ganz: Vec<String>,
    pub teile: Vec<Vec<String>>,
}

pub fn an_buchung(h: &Haushalt, umsatz_id: i64) -> Ergebnis<AnBuchung> {
    let n = teile_anzahl(h, umsatz_id)?;
    Ok(AnBuchung {
        ganz: namen_an(h, umsatz_id, 0)?,
        teile: (1..=n)
            .map(|t| namen_an(h, umsatz_id, t))
            .collect::<Ergebnis<_>>()?,
    })
}

/// Setzt die Schlagwörter einer Buchung neu (ersetzt die bisherigen). `teile` ist leer oder hat je
/// Teil der Aufteilung einen Eintrag. Antwort: fertige Meldung.
pub fn setzen(
    h: &Haushalt,
    umsatz_id: i64,
    ganz: &[String],
    teile: &[Vec<String>],
) -> Ergebnis<String> {
    h.schreibbar()?;
    let u = kategorien::umsatz(h, umsatz_id)?;
    let n = teile_anzahl(h, umsatz_id)?;
    if !teile.is_empty() && teile.len() != n {
        return Err(Fehler::Ungueltig(
            "Die Aufteilung hat sich geändert. Bitte die Buchung neu öffnen.".into(),
        ));
    }
    // Vorhandene Schlagwörter behalten ihre Schreibweise („urlaub 2026“ → „Urlaub 2026“).
    let vorhanden = alle(h)?;
    let schreibweise = |namen: Vec<String>| -> Vec<String> {
        namen
            .into_iter()
            .map(|n| {
                vorhanden
                    .iter()
                    .find(|v| v.name.to_lowercase() == n.to_lowercase())
                    .map(|v| v.name.clone())
                    .unwrap_or(n)
            })
            .collect()
    };
    let ganz = schreibweise(namen_pruefen(ganz)?);
    let teile: Vec<Vec<String>> = teile
        .iter()
        .map(|t| namen_pruefen(t).map(&schreibweise))
        .collect::<Ergebnis<_>>()?;
    kategorien::sicher(h, || {
        h.conn.execute(
            "DELETE FROM umsatz_schlagwort WHERE umsatz_id = ?1",
            params![umsatz_id],
        )?;
        let eintragen = |teil: usize, name: &str| -> Ergebnis<()> {
            let id = id_fuer(h, name)?;
            h.conn.execute(
                "INSERT OR IGNORE INTO umsatz_schlagwort(umsatz_id, teil, schlagwort_id, herkunft)
                 VALUES (?1, ?2, ?3, 'hand')",
                params![umsatz_id, teil as i64, id],
            )?;
            Ok(())
        };
        for name in &ganz {
            eintragen(0, name)?;
        }
        for (i, t) in teile.iter().enumerate() {
            for name in t {
                // Steht es schon an der ganzen Buchung, gilt es ohnehin für jeden Teil.
                if !ganz.iter().any(|g| g.to_lowercase() == name.to_lowercase()) {
                    eintragen(i + 1, name)?;
                }
            }
        }
        aufraeumen(h)?;
        let alle: BTreeSet<String> = ganz.iter().chain(teile.iter().flatten()).cloned().collect();
        h.protokollieren(
            Quelle::Hand,
            "schlagwort",
            &format!(
                "Buchung {umsatz_id}: Schlagwörter {}",
                if alle.is_empty() {
                    "entfernt".to_string()
                } else {
                    alle.iter().cloned().collect::<Vec<_>>().join(", ")
                }
            ),
        )?;
        let name = if u.gegenpartei.trim().is_empty() {
            "die Buchung".to_string()
        } else {
            format!("„{}“", u.gegenpartei.trim())
        };
        Ok(if alle.is_empty() {
            format!("Schlagwörter für {name} entfernt.")
        } else {
            format!(
                "Schlagwörter für {name} gespeichert: {}.",
                alle.into_iter().collect::<Vec<_>>().join(", ")
            )
        })
    })
}

/// Ein Schlagwort an viele Buchungen hängen (an die ganze Buchung) oder es von ihnen nehmen (auch
/// von ihren Teilen). Antwort: fertige Meldung.
pub fn mehrfach(h: &Haushalt, ids: &[i64], name: &str, entfernen: bool) -> Ergebnis<String> {
    h.schreibbar()?;
    let name = name_pruefen(name)?;
    let name = finden(h, &name)?.map(|s| s.name).unwrap_or(name);
    let mut ids: Vec<i64> = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte zuerst Buchungen auswählen.".into(),
        ));
    }
    for id in &ids {
        kategorien::umsatz(h, *id)?;
    }
    kategorien::sicher(h, || {
        let mut geaendert = 0usize;
        if entfernen {
            let Some(s) = finden(h, &name)? else {
                return Ok(format!("Das Schlagwort „{name}“ gibt es nicht."));
            };
            for id in &ids {
                geaendert += h
                    .conn
                    .execute(
                        "DELETE FROM umsatz_schlagwort WHERE umsatz_id = ?1 AND schlagwort_id = ?2",
                        params![id, s.id],
                    )?
                    .min(1);
            }
            aufraeumen(h)?;
        } else {
            let sid = id_fuer(h, &name)?;
            for id in &ids {
                // Am Teil wird es überflüssig, sobald es an der ganzen Buchung hängt.
                h.conn.execute(
                    "DELETE FROM umsatz_schlagwort WHERE umsatz_id = ?1 AND schlagwort_id = ?2 AND teil > 0",
                    params![id, sid],
                )?;
                geaendert += h.conn.execute(
                    "INSERT OR IGNORE INTO umsatz_schlagwort(umsatz_id, teil, schlagwort_id, herkunft)
                     VALUES (?1, 0, ?2, 'hand')",
                    params![id, sid],
                )?;
            }
        }
        h.protokollieren(
            Quelle::Hand,
            "schlagwort",
            &format!(
                "Schlagwort „{name}“ {} {geaendert} Buchungen",
                if entfernen {
                    "entfernt von"
                } else {
                    "vergeben an"
                }
            ),
        )?;
        let wie_viele = |n: usize| {
            if n == 1 {
                "1 Buchung".to_string()
            } else {
                format!("{n} Buchungen")
            }
        };
        Ok(match (entfernen, geaendert) {
            (false, 0) => format!("Alle {} trugen „{name}“ schon.", wie_viele(ids.len())),
            (false, n) => format!("„{name}“ an {} vergeben.", wie_viele(n)),
            (true, 0) => format!("Keine der ausgewählten Buchungen trug „{name}“."),
            (true, n) => format!("„{name}“ von {} entfernt.", wie_viele(n)),
        })
    })
}

/// Alle Zuordnungen auf einmal: Buchung → Teil (0 = ganze Buchung) → Schlagwörter.
#[derive(Clone, Debug, Default)]
pub struct Karte {
    je_umsatz: HashMap<i64, Vec<(usize, i64)>>,
    namen: HashMap<i64, String>,
}

impl Karte {
    pub fn laden(h: &Haushalt) -> Ergebnis<Karte> {
        let mut je_umsatz: HashMap<i64, Vec<(usize, i64)>> = HashMap::new();
        let mut stmt = h
            .conn
            .prepare("SELECT umsatz_id, teil, schlagwort_id FROM umsatz_schlagwort")?;
        let zeilen = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for z in zeilen {
            let (u, t, s) = z?;
            je_umsatz.entry(u).or_default().push((t as usize, s));
        }
        let mut stmt = h.conn.prepare("SELECT id, name FROM schlagwort")?;
        let namen = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(Karte { je_umsatz, namen })
    }

    /// Schlagwörter eines Postens: die der ganzen Buchung und die seines Teils (`teil` 0 = ganze
    /// Buchung, sonst 1, 2, …), ohne doppelte, nach Namen sortiert.
    pub fn fuer(&self, umsatz_id: i64, teil: usize) -> Vec<i64> {
        let mut ids: Vec<i64> = self
            .je_umsatz
            .get(&umsatz_id)
            .into_iter()
            .flatten()
            .filter(|(t, _)| *t == 0 || (teil > 0 && *t == teil))
            .map(|(_, s)| *s)
            .collect();
        ids.sort_by_key(|i| self.name(*i).to_lowercase());
        ids.dedup();
        ids
    }

    /// Schritt 9 · Review 5: Schlagwörter eines Postens in den Summen. Eine mit einem Kauf
    /// verbundene Gutschrift (`kauf` = Kauf und Nummer seines Teils) trägt zusätzlich die
    /// Schlagwörter dieses Kaufs – so rechnet auch die Auswertung nach Schlagwort netto.
    pub fn fuer_posten(&self, umsatz_id: i64, teil: usize, kauf: Option<(i64, usize)>) -> Vec<i64> {
        let mut ids = self.fuer(umsatz_id, teil);
        if let Some((kauf_id, kauf_teil)) = kauf {
            ids.extend(self.fuer(kauf_id, kauf_teil));
            ids.sort_by_key(|i| self.name(*i).to_lowercase());
            ids.dedup();
        }
        ids
    }

    /// Alle Schlagwörter einer Buchung, auch die ihrer Teile (für die Liste).
    pub fn an_buchung(&self, umsatz_id: i64) -> Vec<String> {
        let mut namen: Vec<String> = self
            .je_umsatz
            .get(&umsatz_id)
            .into_iter()
            .flatten()
            .map(|(_, s)| self.name(*s))
            .collect();
        namen.sort_by_key(|n| n.to_lowercase());
        namen.dedup();
        namen
    }

    pub fn name(&self, id: i64) -> String {
        self.namen.get(&id).cloned().unwrap_or_default()
    }

    pub fn ist_leer(&self) -> bool {
        self.je_umsatz.is_empty()
    }
}

/// Auswahl eines Filters nach Schlagwort: nichts gewählt = alle; sonst passt ein Posten, wenn er
/// eines der Schlagwörter trägt – oder (mit `ohne`) gar keines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wahl {
    pub ohne: bool,
    pub ids: Vec<i64>,
}

impl Wahl {
    pub fn ist_alle(&self) -> bool {
        !self.ohne && self.ids.is_empty()
    }

    pub fn passt(&self, karte: &Karte, umsatz_id: i64, teil: usize) -> bool {
        self.passt_posten(karte, umsatz_id, teil, None)
    }

    /// Wie [`Wahl::passt`], für einen Posten der Summen (eine verbundene Gutschrift zählt mit den
    /// Schlagwörtern ihres Kaufs, siehe [`Karte::fuer_posten`]).
    pub fn passt_posten(
        &self,
        karte: &Karte,
        umsatz_id: i64,
        teil: usize,
        kauf: Option<(i64, usize)>,
    ) -> bool {
        if self.ist_alle() {
            return true;
        }
        let an = karte.fuer_posten(umsatz_id, teil, kauf);
        (self.ohne && an.is_empty()) || an.iter().any(|i| self.ids.contains(i))
    }

    /// Anhang an Kennzahl-Namen: „ohne“, „3“ oder „ohne,3,5“ (wie der Filter in Geld › Buchungen).
    pub fn name(&self) -> String {
        let mut teile: Vec<String> = Vec::new();
        if self.ohne {
            teile.push("ohne".into());
        }
        teile.extend(self.ids.iter().map(|i| i.to_string()));
        teile.join(",")
    }
}

// ── Vorschläge ──────────────────────────────────────────────────────────────

/// Vorschläge ohne KI: Schlagwörter, die andere Buchungen derselben Gegenpartei tragen (die
/// häufigsten zuerst), außer denen, die die Buchung schon hat.
pub fn vorschlaege(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Vec<String>> {
    let u = kategorien::umsatz(h, umsatz_id)?;
    let gegen = normal(&u.gegenpartei);
    if gegen.is_empty() {
        return Ok(Vec::new());
    }
    let schon: Vec<String> = Karte::laden(h)?
        .an_buchung(umsatz_id)
        .iter()
        .map(|n| n.to_lowercase())
        .collect();
    let mut stmt = h.conn.prepare(
        "SELECT u.gegenpartei, s.name FROM umsatz_schlagwort us
         JOIN umsatz u ON u.id = us.umsatz_id JOIN schlagwort s ON s.id = us.schlagwort_id
         WHERE us.umsatz_id <> ?1",
    )?;
    let mut zaehler: Vec<(String, usize)> = Vec::new();
    for z in stmt.query_map(params![umsatz_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (g, name) = z?;
        if normal(&g) != gegen || schon.contains(&name.to_lowercase()) {
            continue;
        }
        match zaehler.iter_mut().find(|(n, _)| *n == name) {
            Some((_, z)) => *z += 1,
            None => zaehler.push((name, 1)),
        }
    }
    zaehler.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    Ok(zaehler
        .into_iter()
        .take(HOECHSTENS_VORSCHLAEGE)
        .map(|(n, _)| n)
        .collect())
}

/// Antwort auf „Vorschlag der KI“: nur Vorschläge, gesetzt wird nichts.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct KiVorschlag {
    /// Vorhandene oder neue Schlagwörter, höchstens [`HOECHSTENS_VORSCHLAEGE`].
    pub schlagwoerter: Vec<String>,
    /// Satz dazu („Die KI schlägt vor … – übernehmen Sie, was passt.“).
    pub text: String,
    /// „info“ oder „achtung“ (KI aus, Fehler, nichts Brauchbares).
    pub ton: String,
}

fn anweisung() -> String {
    "Du hilfst einem privaten Haushaltsbuch. Zu einer Buchung schlägst du höchstens drei kurze \
     Schlagwörter vor, mit denen ein Mensch zusammengehörige Ausgaben markiert (z. B. ein Urlaub, \
     ein Fest, ein Umbau). Nimm bevorzugt eines der VORHANDENEN Schlagwörter, wenn es passt. Schlage \
     nichts vor, wenn nichts Besonderes erkennbar ist – Kategorien wie „Lebensmittel“ sind keine \
     Schlagwörter. Antworte nur mit JSON: {\"schlagwoerter\": [\"…\"]}"
        .into()
}

fn auftrag_text(h: &Haushalt, umsatz_id: i64) -> Ergebnis<String> {
    let u = kategorien::umsatz(h, umsatz_id)?;
    let vorhanden: Vec<String> = alle(h)?.into_iter().map(|s| s.name).collect();
    let kategorie = u
        .kategorie_id
        .and_then(|k| kategorien::finden(h, k).ok())
        .map(|k| k.pfad)
        .unwrap_or_else(|| "ohne Kategorie".into());
    Ok(format!(
        "BUCHUNG\nDatum: {}\nGegenpartei: {}\nVerwendungszweck: {}\nKategorie: {}\nRichtung: {}\n\nVORHANDENE SCHLAGWÖRTER\n{}",
        crate::datum::anzeigen(u.datum),
        u.gegenpartei.trim(),
        u.zweck.trim(),
        kategorie,
        if u.betrag.ist_negativ() {
            "Ausgabe"
        } else {
            "Einnahme"
        },
        if vorhanden.is_empty() {
            "(noch keine)".to_string()
        } else {
            vorhanden.join("\n")
        }
    ))
}

/// Liest die Schlagwörter aus einer Antwort – auch unordentlich (Denk-Text, Sätze, Codeblock,
/// bloße Liste, Text mit Kommas). Unbrauchbares wird still verworfen; vorhandene Schlagwörter
/// behalten ihre Schreibweise; was die Buchung schon trägt, entfällt.
pub fn aus_antwort(h: &Haushalt, umsatz_id: i64, roh: &Value) -> Ergebnis<Vec<String>> {
    let liste: Vec<String> = {
        let feld = roh
            .get("schlagwoerter")
            .or_else(|| roh.get("schlagwörter"))
            .or_else(|| roh.get("tags"))
            .or_else(|| roh.get("liste"))
            .unwrap_or(roh);
        match feld {
            Value::Array(a) => a
                .iter()
                .filter_map(|w| match w {
                    Value::String(s) => Some(s.clone()),
                    Value::Object(o) => {
                        o.get("name").and_then(Value::as_str).map(|s| s.to_string())
                    }
                    _ => None,
                })
                .collect(),
            Value::String(s) => s.split([',', ';', '\n']).map(|t| t.to_string()).collect(),
            _ => Vec::new(),
        }
    };
    let vorhanden = alle(h)?;
    let schon: Vec<String> = Karte::laden(h)?
        .an_buchung(umsatz_id)
        .iter()
        .map(|n| n.to_lowercase())
        .collect();
    let mut aus: Vec<String> = Vec::new();
    for roh in liste {
        let t = roh
            .trim()
            .trim_matches(|c: char| c == '"' || c == '„' || c == '“' || c == '#' || c == '-')
            .trim();
        let Ok(name) = name_pruefen(t) else {
            continue;
        };
        let name = vorhanden
            .iter()
            .find(|v| v.name.to_lowercase() == name.to_lowercase())
            .map(|v| v.name.clone())
            .unwrap_or(name);
        if schon.contains(&name.to_lowercase())
            || aus.iter().any(|a| a.to_lowercase() == name.to_lowercase())
        {
            continue;
        }
        aus.push(name);
        if aus.len() >= HOECHSTENS_VORSCHLAEGE {
            break;
        }
    }
    Ok(aus)
}

/// „Vorschlag der KI“ für eine Buchung. Die KI bekommt Gegenpartei, Zweck, Kategorie und die
/// vorhandenen Schlagwörter (geschwärzt wie jeder Auftrag, ohne Betrag) und antwortet nur mit
/// Namen. Gesetzt wird nichts – der Mensch übernimmt, was passt. Ohne KI: ein ehrlicher Satz.
pub fn ki_vorschlagen(h: &Haushalt, heute: Tag, umsatz_id: i64) -> Ergebnis<KiVorschlag> {
    let ohne = |text: &str, ton: &str| KiVorschlag {
        schlagwoerter: Vec::new(),
        text: text.into(),
        ton: ton.into(),
    };
    if !crate::ki::erklaeren::bereit(h)? {
        return Ok(ohne(
            "Die KI ist aus. Schlagwörter vergeben Sie selbst; Vorschläge aus früheren Buchungen derselben Gegenpartei stehen oben.",
            "info",
        ));
    }
    let liste = schwaerzen::liste(h)?;
    let gs = schwaerzen::schwaerzen(&liste, &auftrag_text(h, umsatz_id)?);
    if !gs.sicher && schwaerzen::fallback(h)? != schwaerzen::Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            KI_AKTION,
            &gs.text,
            Some(("umsatz", umsatz_id)),
            "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        return Ok(ohne(
            "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen.",
            "achtung",
        ));
    }
    let e = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            system: &anweisung(),
            text: &gs.text,
            ungeschwaerzt: !gs.sicher,
            bezug: Some(("umsatz", umsatz_id)),
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(grund) => return Ok(ohne(&grund.text(), "achtung")),
    };
    // Die Antwort kann außen herum unordentlich sein oder als Text im Feld „antwort“ stehen.
    let json = match e.json.get("antwort").and_then(Value::as_str) {
        Some(t) => antwort::json_finden(t).unwrap_or_else(|| Value::String(t.to_string())),
        None => e.json.clone(),
    };
    let v = vorschlag_aus_json(h, umsatz_id, &json, &|t| liste.zurueck(t))?;
    if !e.wiederverwendet {
        protokoll::hinweis_setzen(
            h,
            e.auftrag_id,
            &format!(
                "{} Schlagwörter vorgeschlagen, nichts gesetzt.",
                v.schlagwoerter.len()
            ),
        )?;
    }
    Ok(v)
}

/// Liest eine (unordentliche) Antwort eines Modells als Vorschlag – auch für die Vorschau.
pub fn vorschlag_aus_text(h: &Haushalt, umsatz_id: i64, text: &str) -> Ergebnis<KiVorschlag> {
    let json = antwort::json_finden(text).unwrap_or_else(|| Value::String(text.to_string()));
    vorschlag_aus_json(h, umsatz_id, &json, &|t| t.to_string())
}

fn vorschlag_aus_json(
    h: &Haushalt,
    umsatz_id: i64,
    json: &Value,
    zurueck: &dyn Fn(&str) -> String,
) -> Ergebnis<KiVorschlag> {
    let namen: Vec<String> = aus_antwort(h, umsatz_id, json)?
        .into_iter()
        .map(|n| zurueck(&n))
        .collect();
    Ok(if namen.is_empty() {
        KiVorschlag {
            schlagwoerter: Vec::new(),
            text: "Die KI hat kein passendes Schlagwort gefunden. Das ist in Ordnung – nicht jede Buchung braucht eines.".into(),
            ton: "info".into(),
        }
    } else {
        KiVorschlag {
            text:
                "Vorschlag der KI – übernehmen Sie, was passt. Gesetzt wird erst mit „Speichern“."
                    .into(),
            schlagwoerter: namen,
            ton: "info".into(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_werden_geprueft_und_vereinheitlicht() {
        assert_eq!(name_pruefen("  Urlaub   2026 ").unwrap(), "Urlaub 2026");
        assert!(name_pruefen("   ").is_err());
        assert!(name_pruefen("--").is_err());
        assert!(name_pruefen("Urlaub, Hotel").is_err());
        assert!(name_pruefen(&"x".repeat(41)).is_err());
        assert_eq!(
            namen_pruefen(&["Urlaub".into(), "urlaub".into(), "Fest".into()]).unwrap(),
            ["Urlaub", "Fest"]
        );
    }
}
