//! Vorschau-Daten von U3 · Beobachteter Ordner.
//!
//! Im Beispielhaushalt ist das Beobachten **aus** (Standard). Damit die Vorschau im Browser zeigen
//! kann, wie es eingeschaltet aussieht, entsteht dieser Zustand hier in einem Schritt, der danach
//! verworfen wird – die Texte kommen so trotzdem aus dem Kern. Alles ist erfunden; auf einen
//! Ordner wird dabei nicht zugegriffen.

use crate::datum::Tag;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Haushalt, ordner};
use rusqlite::params;
use serde_json::{Map, Value};
use time::{Duration, OffsetDateTime, Time};

/// Erfundener Ordner des Beispielhaushalts (Kamera-Upload eines Cloud-Speichers).
const ORDNER: &str = "C:\\Users\\Lena\\OneDrive\\Bilder\\Eigene Aufnahmen";

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let jetzt = OffsetDateTime::new_utc(heute, Time::from_hms(9, 50, 0).expect("Uhrzeit"));
    m.insert(
        "ordner_ansicht".into(),
        serde_json::to_value(ordner::ansicht(h, jetzt)?)?,
    );
    m.insert("ordner_ansicht_ohne".into(), ohne_ordner(h, jetzt)?);
    m.insert("ordner_ansicht_ein".into(), eingeschaltet(h, jetzt)?);
    Ok(m)
}

/// Eingeschaltet, aber noch kein Ordner gewählt.
fn ohne_ordner(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<Value> {
    let schritt = h.schritt()?;
    ordner::einstellung_setzen(h, "ordner.aktiv", "ja", jetzt)?;
    let ansicht = serde_json::to_value(ordner::ansicht(h, jetzt)?)?;
    schritt.rollback()?;
    Ok(ansicht)
}

/// Beobachten eingeschaltet, mit einigen übernommenen Dateien (erfunden).
fn eingeschaltet(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<Value> {
    let schritt = h.schritt()?;
    let seit = jetzt - Duration::days(6) - Duration::minutes(20);
    ordner::einstellung_setzen(h, "ordner.pfad", ORDNER, seit)?;
    ordner::einstellung_setzen(h, "ordner.aktiv", "ja", seit)?;
    let erreicht = zeit_schreiben(jetzt - Duration::minutes(3));
    h.conn.execute(
        "UPDATE ordner_stand SET zuletzt_erreicht = ?1, zuletzt_versucht = ?1 WHERE id = 1",
        params![erreicht],
    )?;
    for (nr, (pfad, ergebnis, hinweis, vor_minuten)) in [
        ("IMG_2041.jpg", "neu", "", 4 * 24 * 60 + 95),
        ("IMG_2042.jpg", "neu", "", 4 * 24 * 60 + 90),
        ("Scan Handwerkerrechnung.pdf", "neu", "", 2 * 24 * 60 + 15),
        (
            "Urlaub Ostsee.pdf",
            "fehler",
            "„Urlaub Ostsee.pdf“ ist größer als 50 MB und wurde nicht aufgenommen.",
            26 * 60,
        ),
        ("IMG_2042.jpg", "unveraendert", "", 20 * 60),
        (
            "Scan Handwerkerrechnung.pdf",
            "neue_fassung",
            "",
            3 * 60 + 8,
        ),
        ("Zählerstand Strom.jpg", "neu", "", 3),
    ]
    .into_iter()
    .enumerate()
    {
        h.conn.execute(
            "INSERT INTO ordner_datei(ordner, pfad, groesse, geaendert_ns, pruefsumme, ergebnis,
                                      hinweis, aufgenommen)
             VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7)",
            params![
                ORDNER,
                pfad,
                nr as i64,
                format!("vorschau-{nr}"),
                ergebnis,
                hinweis,
                zeit_schreiben(jetzt - Duration::minutes(vor_minuten))
            ],
        )?;
    }
    let ansicht = serde_json::to_value(ordner::ansicht(h, jetzt)?)?;
    schritt.rollback()?;
    Ok(ansicht)
}
