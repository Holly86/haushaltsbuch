//! „Zu erledigen“: eine Liste für alles, was ein Mensch entscheiden oder tun muss.
//!
//! Grundlage aus AP0. Jedes Programmteil meldet Offenes über [`melden`] und erledigt es über
//! [`erledigen`] oder [`erledigen_per_schluessel`]. Anzeige, Sortierung und Ein-Klick-Antworten
//! in der Oberfläche baut AP4 (siehe docs/PLAN-SCHRITT-1.md).

use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Eine Ein-Klick-Antwort auf eine Rückfrage, z. B. „Privat“ oder „Betrieb“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Antwort {
    pub kennung: String,
    pub text: String,
}

/// Worauf sich eine Aufgabe bezieht, z. B. ("umsatz", 17) oder ("dokument", 3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Bezug {
    pub art: String,
    pub id: i64,
}

pub struct NeueAufgabe<'a> {
    /// Eindeutig je Sachverhalt, z. B. `saldenprobe:herkunft:12`. Gleicher Schlüssel = gleiche Aufgabe.
    pub schluessel: &'a str,
    /// Kurzname der Art, z. B. `rueckfrage`, `kategorie`, `saldenprobe`, `auszug_fehlt`, `engpass`.
    pub art: &'a str,
    pub titel: &'a str,
    pub text: &'a str,
    /// Wichtig = wird rot als „Achtung“ gezeigt.
    pub wichtig: bool,
    pub faellig: Option<Tag>,
    pub bezug: Option<Bezug>,
    pub antworten: Vec<Antwort>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Aufgabe {
    pub id: i64,
    pub schluessel: String,
    pub art: String,
    pub titel: String,
    pub text: String,
    pub wichtig: bool,
    pub faellig: Option<Tag>,
    pub status: String,
    pub bezug: Option<Bezug>,
    pub antworten: Vec<Antwort>,
    pub antwort: Option<String>,
}

/// Meldet eine offene Aufgabe. Gibt es den Schlüssel schon und ist er noch offen,
/// werden Titel, Text und Antworten aktualisiert. War er erledigt, bleibt er erledigt –
/// außer `wieder_oeffnen` ist gesetzt (z. B. wenn ein Problem erneut auftritt).
pub fn melden(h: &Haushalt, a: &NeueAufgabe, wieder_oeffnen: bool) -> Ergebnis<i64> {
    h.schreibbar()?;
    let antworten = serde_json::to_string(&a.antworten)?;
    let jetzt = zeit_schreiben(OffsetDateTime::now_utc());
    let vorhanden: Option<(i64, String)> = h
        .conn
        .query_row(
            "SELECT id, status FROM aufgabe WHERE schluessel = ?1",
            params![a.schluessel],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let faellig = a.faellig.map(datum::iso);
    let (bezug_art, bezug_id) = match &a.bezug {
        Some(b) => (Some(b.art.as_str()), Some(b.id)),
        None => (None, None),
    };
    match vorhanden {
        Some((id, status)) if status == "offen" || wieder_oeffnen => {
            h.conn.execute(
                "UPDATE aufgabe SET art = ?2, titel = ?3, text = ?4, wichtig = ?5, faellig = ?6,
                 bezug_art = ?7, bezug_id = ?8, antworten = ?9, status = 'offen',
                 erledigt = NULL, erledigt_durch = NULL, antwort = NULL WHERE id = ?1",
                params![
                    id, a.art, a.titel, a.text, a.wichtig, faellig, bezug_art, bezug_id, antworten
                ],
            )?;
            Ok(id)
        }
        Some((id, _)) => Ok(id),
        None => {
            h.conn.execute(
                "INSERT INTO aufgabe(schluessel, art, titel, text, wichtig, faellig, bezug_art, bezug_id, antworten, erstellt)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    a.schluessel, a.art, a.titel, a.text, a.wichtig, faellig, bezug_art, bezug_id,
                    antworten, jetzt
                ],
            )?;
            Ok(h.conn.last_insert_rowid())
        }
    }
}

/// Erledigt eine Aufgabe, optional mit der gewählten Ein-Klick-Antwort.
pub fn erledigen(h: &Haushalt, id: i64, antwort: Option<&str>, quelle: Quelle) -> Ergebnis<()> {
    h.schreibbar()?;
    let geaendert = h.conn.execute(
        "UPDATE aufgabe SET status = 'erledigt', antwort = ?2, erledigt = ?3, erledigt_durch = ?4
         WHERE id = ?1 AND status = 'offen'",
        params![
            id,
            antwort,
            zeit_schreiben(OffsetDateTime::now_utc()),
            quelle.als_text()
        ],
    )?;
    if geaendert == 0 {
        return Err(Fehler::Ungueltig(
            "Diese Aufgabe ist schon erledigt oder existiert nicht mehr.".into(),
        ));
    }
    Ok(())
}

/// Erledigt die Aufgabe mit diesem Schlüssel, falls sie offen ist (z. B. weil sich das Problem
/// von selbst gelöst hat). Kein Fehler, wenn es sie nicht gibt.
pub fn erledigen_per_schluessel(h: &Haushalt, schluessel: &str, quelle: Quelle) -> Ergebnis<bool> {
    h.schreibbar()?;
    let geaendert = h.conn.execute(
        "UPDATE aufgabe SET status = 'erledigt', erledigt = ?2, erledigt_durch = ?3
         WHERE schluessel = ?1 AND status = 'offen'",
        params![
            schluessel,
            zeit_schreiben(OffsetDateTime::now_utc()),
            quelle.als_text()
        ],
    )?;
    Ok(geaendert > 0)
}

/// Beantwortet eine Rückfrage mit einer Ein-Klick-Antwort (oder erledigt eine Aufgabe ohne Antwort).
///
/// Die `art` einer Aufgabe beginnt mit dem Modul, das sie gemeldet hat (`eingang.dokumentart`,
/// `import.konto_zuordnen`, `kategorien.regelvorschlag`, `plan.engpass` …). Dieses Modul bekommt
/// die Antwort und führt die übrigen Schritte aus (Abnahmefall 4). Danach ist die Aufgabe erledigt.
pub fn beantworten(h: &Haushalt, id: i64, antwort: Option<&str>, quelle: Quelle) -> Ergebnis<()> {
    let aufgabe = offene(h)?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diese Aufgabe ist schon erledigt.".into()))?;
    if let Some(a) = antwort
        && !aufgabe.antworten.iter().any(|x| x.kennung == a)
    {
        return Err(Fehler::Ungueltig(
            "Diese Antwort passt nicht zur Frage.".into(),
        ));
    }
    let tx = h.schritt()?;
    let modul = aufgabe.art.split('.').next().unwrap_or_default();
    match modul {
        "eingang" => crate::eingang::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "import" => crate::import::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "kategorien" => crate::kategorien::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "erfassen" => crate::erfassen::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "plan" | "prognose" => crate::plan::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "abschluss" => crate::abschluss::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "vertraege" | "waechter" => crate::vertraege::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "besitz" | "energie" => crate::besitz::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "ki" => {
            crate::ki::aufgabe_beantwortet(h, &aufgabe, antwort)?;
            crate::betrieb::ki_uebernehmen(h)?;
        }
        "steuermappe" => crate::steuermappe::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "betrieb" => crate::betrieb::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "uebergabe" => crate::uebergabe::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "paperless" => crate::paperless::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "nebenkosten" => crate::nebenkosten::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "kurse" => crate::kurse::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "ordner" => crate::ordner::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        "auszug" => crate::auszug::aufgabe_beantwortet(h, &aufgabe, antwort)?, // R2 Anfangsstand

        "vorschlaege" => crate::vorschlaege::aufgabe_beantwortet(h, &aufgabe, antwort)?,
        _ => {}
    }
    erledigen(h, id, antwort, quelle)?;
    tx.commit()?;
    Ok(())
}

/// Alle offenen Aufgaben: wichtige zuerst, dann nach Fälligkeit, dann nach Alter.
pub fn offene(h: &Haushalt) -> Ergebnis<Vec<Aufgabe>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, schluessel, art, titel, text, wichtig, faellig, status, bezug_art, bezug_id, antworten, antwort
         FROM aufgabe WHERE status = 'offen'
         ORDER BY wichtig DESC, faellig IS NULL, faellig, id",
    )?;
    let zeilen = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, bool>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, Option<i64>>(9)?,
            r.get::<_, String>(10)?,
            r.get::<_, Option<String>>(11)?,
        ))
    })?;
    let mut liste = Vec::new();
    for z in zeilen {
        let (id, schluessel, art, titel, text, wichtig, faellig, status, ba, bi, antw, antwort) =
            z?;
        liste.push(Aufgabe {
            id,
            schluessel,
            art,
            titel,
            text,
            wichtig,
            faellig: faellig.as_deref().and_then(datum::lesen),
            status,
            bezug: match (ba, bi) {
                (Some(art), Some(id)) => Some(Bezug { art, id }),
                _ => None,
            },
            antworten: serde_json::from_str(&antw).unwrap_or_default(),
            antwort,
        });
    }
    Ok(liste)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn haushalt() -> (tempfile::TempDir, Haushalt) {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        (tmp, h)
    }

    fn aufgabe(schluessel: &str) -> NeueAufgabe<'_> {
        NeueAufgabe {
            schluessel,
            art: "rueckfrage",
            titel: "Privat oder Betrieb?",
            text: "",
            wichtig: false,
            faellig: None,
            bezug: Some(Bezug {
                art: "dokument".into(),
                id: 1,
            }),
            antworten: vec![
                Antwort {
                    kennung: "privat".into(),
                    text: "Privat".into(),
                },
                Antwort {
                    kennung: "betrieb".into(),
                    text: "Betrieb".into(),
                },
            ],
        }
    }

    #[test]
    fn gleicher_schluessel_ergibt_eine_aufgabe() {
        let (_t, h) = haushalt();
        let a = melden(&h, &aufgabe("x:1"), false).unwrap();
        let b = melden(&h, &aufgabe("x:1"), false).unwrap();
        assert_eq!(a, b);
        assert_eq!(offene(&h).unwrap().len(), 1);
        assert_eq!(offene(&h).unwrap()[0].antworten.len(), 2);
    }

    #[test]
    fn erledigt_bleibt_erledigt_ausser_wieder_oeffnen() {
        let (_t, h) = haushalt();
        let id = melden(&h, &aufgabe("x:1"), false).unwrap();
        erledigen(&h, id, Some("privat"), Quelle::Hand).unwrap();
        assert!(offene(&h).unwrap().is_empty());
        assert!(erledigen(&h, id, None, Quelle::Hand).is_err());
        melden(&h, &aufgabe("x:1"), false).unwrap();
        assert!(offene(&h).unwrap().is_empty());
        melden(&h, &aufgabe("x:1"), true).unwrap();
        assert_eq!(offene(&h).unwrap().len(), 1);
        assert!(erledigen_per_schluessel(&h, "x:1", Quelle::Automatik).unwrap());
        assert!(!erledigen_per_schluessel(&h, "x:1", Quelle::Automatik).unwrap());
    }
}

// ───────────────────────── Kachel „Offene Fristen“ (Start) ─────────────────────────

/// Eine offene Aufgabe mit Frist, für die Liste hinter der Kachel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FristenZeile {
    pub aufgabe_id: i64,
    pub titel: String,
    /// „bis 04.12.2026“, „heute“ oder „seit 28.11.2026 vorbei“.
    pub frist: String,
    /// Heute fällig oder schon vorbei.
    pub achtung: bool,
}

/// Kachel „Offene Fristen“: wie viele offene Punkte in „Zu erledigen“ eine Frist haben.
/// Gezählt wird genau die Liste „Zu erledigen“ – ein Vorgang, ein Status für alle Ansichten.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FristenKachel {
    pub schluessel: String,
    pub titel: String,
    /// Anzahl als Text („3“).
    pub wert: String,
    /// „nächste: Kündigung Handy (bis 04.12.2026)“ oder „nichts in Sicht“.
    pub untertitel: String,
    /// Erklärung hinter dem „?“.
    pub hinweis: String,
    /// Wenigstens eine Frist ist heute oder schon vorbei.
    pub achtung: bool,
    /// Nach Datum, früheste zuerst.
    pub zeilen: Vec<FristenZeile>,
}

pub fn fristen_kachel(h: &Haushalt, heute: Tag) -> Ergebnis<FristenKachel> {
    // Schritt 10 · A: Aufgaben ausgeblendeter Module zählen nicht (`module`).
    let aus = crate::module::aus(h)?;
    let mut mit_frist: Vec<(Tag, Aufgabe)> = offene(h)?
        .into_iter()
        .filter(|a| crate::module::aufgabe_sichtbar(&aus, &a.art))
        .filter_map(|a| a.faellig.map(|f| (f, a)))
        .collect();
    mit_frist.sort_by_key(|(tag, a)| (*tag, a.id));
    let frist_text = |tag: Tag| -> String {
        if tag == heute {
            "heute".into()
        } else if tag < heute {
            format!("seit {} vorbei", datum::anzeigen(tag))
        } else {
            format!("bis {}", datum::anzeigen(tag))
        }
    };
    let zeilen: Vec<FristenZeile> = mit_frist
        .iter()
        .map(|(tag, a)| FristenZeile {
            aufgabe_id: a.id,
            titel: a.titel.clone(),
            frist: frist_text(*tag),
            achtung: *tag <= heute,
        })
        .collect();
    let untertitel = match zeilen.first() {
        Some(z) => format!("nächste: {} ({})", z.titel, z.frist),
        None => "nichts in Sicht".into(),
    };
    Ok(FristenKachel {
        schluessel: "start:fristen".into(),
        titel: "Offene Fristen".into(),
        wert: zeilen.len().to_string(),
        untertitel,
        hinweis: "Offene Punkte aus „Zu erledigen“, die eine Frist haben – z. B. Kündigungen, \
                  Rückgaben oder Garantien. Sie erscheinen, sobald der eingestellte Vorlauf beginnt; \
                  beantwortete Punkte zählen nicht mehr."
            .into(),
        achtung: zeilen.iter().any(|z| z.achtung),
        zeilen,
    })
}
