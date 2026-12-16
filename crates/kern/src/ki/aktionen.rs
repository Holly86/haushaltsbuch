//! Gemeinsames der KI-Aktionen (S5): senden mit Schwärzen, Budget und Protokoll; Gegenprüfung
//! gegen den Text; Vorschläge merken (je Aktion und Bezug höchstens einer, Tabelle `ki_vorschlag`).
//!
//! Ablauf jeder Aktion: Vorbedingung (gibt es überhaupt etwas zu tun?) → schwärzen → Auftrag →
//! Antwort streng prüfen → Gegenprüfung (Beträge und Daten stehen wirklich im Text) → nach der
//! Schwelle automatisch ausführen oder als Rückfrage mit fertigem Vorschlag zeigen.
//! Die KI rechnet keine Beträge: Jeder Betrag kommt aus dem Text und wird dort wiedergefunden.

use super::dokumentart::{betraege_im_text, betrag_aus_antwort, datum_im_text};
use super::prompts::Fertig;
use super::protokoll::{self, Auftrag, Ergebnisdaten};
use super::schwaerzen::{self, Fallback};
use super::schwellen::{self, Entscheidung, Festhalten, Modus};
use crate::aufgaben::{self, Antwort};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::suche::normalisieren;
use crate::{Ergebnis, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

/// So viele Zeichen gehen höchstens an die KI (nur der nötige Ausschnitt).
pub(crate) const HOECHSTENS_ZEICHEN: usize = 6000;
/// Abzug, wenn ein genannter Betrag nicht im Text steht.
pub(crate) const ABZUG_BETRAG: u8 = 30;
/// Abzug, wenn ein Datum oder Name nicht im Text steht.
pub(crate) const ABZUG_ANGABE: u8 = 20;

/// Ist die KI für diese Aktion überhaupt bereit (an, Schlüssel, Modell, Aktion nicht aus)?
pub(crate) fn bereit(h: &Haushalt, aktion: &str) -> Ergebnis<bool> {
    Ok(!h.ist_nur_lesend()
        && protokoll::anbindung(h)?.bereit()
        && schwellen::schwelle(h, aktion)? != Modus::Aus)
}

/// Ergebnis des Sendens: die geprüfte Antwort oder ein Satz, warum nicht (None = still nichts).
pub(crate) type Gesendet = Result<Ergebnisdaten, Option<String>>;

/// Schwärzt `text`, sendet ihn mit `anweisung` und gibt die Antwort zurück.
pub(crate) fn senden(
    h: &Haushalt,
    heute: Tag,
    aktion: &str,
    anweisung: &Fertig,
    text: &str,
    bezug: Option<(&str, i64)>,
) -> Ergebnis<Gesendet> {
    senden_mit_grenze(h, heute, aktion, anweisung, text, bezug, HOECHSTENS_ZEICHEN)
}

/// Wie [`senden`], mit eigener Höchstlänge (T3: ein Kontoauszug ist länger als ein Beleg).
pub(crate) fn senden_mit_grenze(
    h: &Haushalt,
    heute: Tag,
    aktion: &str,
    anweisung: &Fertig,
    text: &str,
    bezug: Option<(&str, i64)>,
    hoechstens: usize,
) -> Ergebnis<Gesendet> {
    if !bereit(h, aktion)? {
        return Ok(Err(None));
    }
    let ausschnitt: String = text.chars().take(hoechstens).collect();
    let g = schwaerzen::schwaerzen(&schwaerzen::liste(h)?, &ausschnitt);
    if !g.sicher {
        match schwaerzen::fallback(h)? {
            Fallback::Abbrechen | Fallback::NichtVerarbeiten => {
                let satz = "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen. Bitte selbst bearbeiten.";
                protokoll::nicht_gesendet(h, heute, aktion, &g.text, bezug, satz)?;
                return Ok(Err(Some(satz.into())));
            }
            Fallback::Ungeschwaerzt => {}
        }
    }
    Ok(
        match protokoll::ausfuehren(
            h,
            heute,
            &Auftrag {
                aktion,
                prompt: anweisung,
                text: &super::als_dokument(&g.text),
                ungeschwaerzt: !g.sicher,
                bezug,
                nie_wiederverwenden: false,
            },
        )? {
            Ok(e) => Ok(e),
            Err(grund) => Err(Some(grund.text())),
        },
    )
}

/// Die Antwort passte nicht zur Frage: im Protokoll vermerken (bezahlt bleibt bezahlt).
pub(crate) fn unbrauchbar(h: &Haushalt, e: &Ergebnisdaten) -> Ergebnis<()> {
    if !e.wiederverwendet {
        protokoll::unbrauchbar(
            h,
            e.auftrag_id,
            "Die Antwort der KI passte nicht zur Frage.",
        )?;
    }
    Ok(())
}

/// Ergebnissatz ins Protokoll (ohne Inhalte).
pub(crate) fn vermerken(h: &Haushalt, e: &Ergebnisdaten, satz: &str) -> Ergebnis<()> {
    if !e.wiederverwendet {
        protokoll::hinweis_setzen(h, e.auftrag_id, satz)?;
    }
    Ok(())
}

/// Nach der Schwelle entscheiden und für die Statistik festhalten. `true` = automatisch.
pub(crate) fn entscheiden_und_festhalten(
    h: &Haushalt,
    heute: Tag,
    aktion: &str,
    sicherheit: u8,
    bezug: (&str, i64),
    wert: &str,
    auftrag_id: i64,
) -> Ergebnis<bool> {
    let automatisch = schwellen::entscheiden(h, aktion, sicherheit)? == Entscheidung::Automatisch;
    schwellen::festhalten(
        h,
        heute,
        &Festhalten {
            aktion,
            automatisch,
            sicherheit,
            bezug: Some(bezug),
            wert,
            auftrag_id: Some(auftrag_id),
        },
    )?;
    Ok(automatisch)
}

// ── Gegenprüfung ────────────────────────────────────────────────────────────

/// Ein Betrag aus der Antwort, aber nur, wenn er wörtlich im Text steht.
pub(crate) fn betrag_im_text(antwort: &Value, feld: &str, text: &str) -> Option<Cent> {
    let wert = antwort.get(feld)?;
    let cent = betrag_aus_antwort(wert)?;
    (cent > 0 && betraege_im_text(text).contains(&cent)).then_some(Cent::new(cent))
}

/// Wurde ein Betrag genannt (nicht null)?
pub(crate) fn genannt(antwort: &Value, feld: &str) -> bool {
    antwort.get(feld).is_some_and(|w| !w.is_null())
}

/// Ein Datum aus der Antwort, nur wenn es im Text steht und glaubwürdig ist.
pub(crate) fn datum_aus_text(antwort: &Value, feld: &str, text: &str, heute: Tag) -> Option<Tag> {
    let tag = antwort.get(feld)?.as_str().and_then(datum::lesen)?;
    (datum_im_text(text, tag) && tag.year() >= 2000 && tag <= heute + time::Duration::days(366))
        .then_some(tag)
}

/// Ein kurzer Text aus der Antwort (ohne Steuerzeichen, gekürzt).
pub(crate) fn kurztext(antwort: &Value, feld: &str, hoechstens: usize) -> Option<String> {
    let t = antwort.get(feld)?.as_str()?;
    let t: String = t
        .chars()
        .filter(|c| !c.is_control())
        .take(hoechstens)
        .collect::<String>()
        .trim()
        .to_string();
    (!t.is_empty()).then_some(t)
}

/// Steht ein Name (oder ein deutliches Wort daraus) im Text?
pub(crate) fn name_im_text(name: &str, text: &str) -> bool {
    let n = normalisieren(name);
    !n.trim().is_empty()
        && (normalisieren(text).contains(n.trim()) || crate::besitz::name_passt(name, text, ""))
}

/// Ein Wahrheitswert aus der Antwort.
pub(crate) fn ja_nein(antwort: &Value, feld: &str) -> Option<bool> {
    antwort.get(feld)?.as_bool()
}

/// Kennung wie „k12“ → 12, nur wenn sie in der erlaubten Liste steht.
pub(crate) fn kennung(antwort: &Value, feld: &str, praefix: char, erlaubt: &[i64]) -> Option<i64> {
    let t = antwort.get(feld)?.as_str()?;
    let id: i64 = t.strip_prefix(praefix)?.parse().ok()?;
    erlaubt.contains(&id).then_some(id)
}

// ── Vorschläge ──────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Vorschlag {
    pub id: i64,
    pub aktion: String,
    pub bezug_art: String,
    pub bezug_id: i64,
    pub daten: Value,
    pub sicherheit: u8,
    /// offen, angenommen, abgelehnt, automatisch, uebergeben.
    pub status: String,
    pub tag: Option<Tag>,
}

pub fn vorschlag(
    h: &Haushalt,
    aktion: &str,
    bezug_art: &str,
    bezug_id: i64,
) -> Ergebnis<Option<Vorschlag>> {
    Ok(h
        .conn
        .query_row(
            "SELECT id, aktion, bezug_art, bezug_id, daten, sicherheit, status, tag FROM ki_vorschlag
             WHERE aktion = ?1 AND bezug_art = ?2 AND bezug_id = ?3",
            params![aktion, bezug_art, bezug_id],
            |r| {
                Ok(Vorschlag {
                    id: r.get(0)?,
                    aktion: r.get(1)?,
                    bezug_art: r.get(2)?,
                    bezug_id: r.get(3)?,
                    daten: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null),
                    sicherheit: r.get::<_, i64>(5)?.clamp(0, 100) as u8,
                    status: r.get(6)?,
                    tag: datum::lesen(&r.get::<_, String>(7)?),
                })
            },
        )
        .optional()?)
}

/// Alle Vorschläge einer Aktion mit diesen Status, älteste zuerst.
pub fn vorschlaege(h: &Haushalt, aktion: &str, status: &[&str]) -> Ergebnis<Vec<Vorschlag>> {
    let mut stmt = h
        .conn
        .prepare("SELECT bezug_art, bezug_id FROM ki_vorschlag WHERE aktion = ?1 ORDER BY id")?;
    let bezuege: Vec<(String, i64)> = stmt
        .query_map(params![aktion], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut liste = Vec::new();
    for (art, id) in bezuege {
        if let Some(v) = vorschlag(h, aktion, &art, id)?
            && status.contains(&v.status.as_str())
        {
            liste.push(v);
        }
    }
    Ok(liste)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn vorschlag_speichern(
    h: &Haushalt,
    heute: Tag,
    aktion: &str,
    bezug: (&str, i64),
    daten: &Value,
    sicherheit: u8,
    status: &str,
    auftrag_id: Option<i64>,
) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO ki_vorschlag(aktion, bezug_art, bezug_id, daten, sicherheit, status, auftrag_id, tag)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(aktion, bezug_art, bezug_id) DO UPDATE SET daten = excluded.daten,
            sicherheit = excluded.sicherheit, status = excluded.status,
            auftrag_id = COALESCE(excluded.auftrag_id, ki_vorschlag.auftrag_id),
            tag = excluded.tag",
        params![
            aktion,
            bezug.0,
            bezug.1,
            daten.to_string(),
            sicherheit,
            status,
            auftrag_id,
            datum::iso(heute)
        ],
    )?;
    Ok(())
}

pub(crate) fn vorschlag_status(
    h: &Haushalt,
    aktion: &str,
    bezug: (&str, i64),
    status: &str,
) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE ki_vorschlag SET status = ?4 WHERE aktion = ?1 AND bezug_art = ?2 AND bezug_id = ?3",
        params![aktion, bezug.0, bezug.1, status],
    )?;
    Ok(())
}

pub(crate) fn antwort(kennung: &str, text: &str) -> Antwort {
    Antwort {
        kennung: kennung.into(),
        text: text.into(),
    }
}

/// Ist die Aufgabe mit diesem Schlüssel offen?
pub(crate) fn aufgabe_offen(h: &Haushalt, schluessel: &str) -> Ergebnis<Option<aufgaben::Aufgabe>> {
    Ok(aufgaben::offene(h)?
        .into_iter()
        .find(|a| a.schluessel == schluessel))
}

pub(crate) fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}
