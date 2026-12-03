//! Vorschau-Daten von S4 · Paperless-ngx.
//!
//! Im Beispielhaushalt ist Paperless **aus** (Standard). Damit die Vorschau im Browser zeigen kann,
//! wie es eingeschaltet aussieht, entstehen die weiteren Zustände hier in einem Schritt, der
//! danach verworfen wird – die Texte kommen so trotzdem aus dem Kern. Alles ist erfunden; ins
//! Netz geht dabei nichts.

use crate::datum::Tag;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Haushalt, paperless};
use rusqlite::params;
use serde_json::{Map, Value};
use time::{Duration, OffsetDateTime, Time};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let jetzt = OffsetDateTime::new_utc(heute, Time::from_hms(9, 50, 0).expect("Uhrzeit"));
    m.insert(
        "paperless_ansicht".into(),
        serde_json::to_value(paperless::ansicht(h, jetzt)?)?,
    );
    m.insert("paperless_ansicht_ein".into(), paperless_ein(h, jetzt)?);
    Ok(m)
}

/// Paperless eingeschaltet, mit einigen abgeholten Dokumenten (erfunden).
fn paperless_ein(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<Value> {
    let schritt = h.schritt()?;
    let seit = jetzt - Duration::days(9) - Duration::minutes(35);
    paperless::einstellung_setzen(
        h,
        "paperless.adresse",
        "https://paperless.beispiel.example",
        seit,
    )?;
    paperless::einstellung_setzen(h, "paperless.token", "vorschau", seit)?;
    paperless::einstellung_setzen(h, "paperless.aktiv", "ja", seit)?;
    let erreicht = jetzt - Duration::minutes(5);
    h.conn.execute(
        "UPDATE paperless_stand SET zuletzt_erreicht = ?1, zuletzt_versucht = ?1 WHERE id = 1",
        params![zeit_schreiben(erreicht)],
    )?;
    for (id, name, art) in [
        (1, "Kontoauszug", "kontoauszug"),
        (2, "Rechnung", "rechnung"),
        (3, "Spendenquittung", "steuer"),
        (4, "Brief", ""),
    ] {
        h.conn.execute(
            "INSERT INTO paperless_typ(paperless_id, name, art) VALUES (?1, ?2, ?3)",
            params![id, name, art],
        )?;
    }
    for (id, titel, ergebnis, hinweis, vor_minuten) in [
        (
            41,
            "Stadtwerke Beispielstadt – Abschlag Dezember",
            "neu",
            "",
            3 * 24 * 60 + 140,
        ),
        (
            42,
            "Spendenquittung Tierheim Beispielstadt",
            "neu",
            "",
            2 * 24 * 60 + 35,
        ),
        (
            42,
            "Spendenquittung Tierheim Beispielstadt 2026",
            "unveraendert",
            "",
            2 * 24 * 60 + 20,
        ),
        (
            43,
            "Malerbetrieb Beispiel – Rechnung Flur",
            "neu",
            "",
            24 * 60 + 5,
        ),
        (
            44,
            "Urlaubsvideo",
            "fehler",
            "„urlaub.mp4“ ist größer als 50 MB und wurde nicht aufgenommen.",
            20 * 60,
        ),
        (
            43,
            "Malerbetrieb Beispiel – Rechnung Flur (korrigiert)",
            "neue_fassung",
            "",
            5,
        ),
    ] {
        let zeit = zeit_schreiben(jetzt - Duration::minutes(vor_minuten));
        h.conn.execute(
            "INSERT INTO paperless_dokument(paperless_id, geaendert, pruefsumme, titel, ergebnis, hinweis, abgeholt)
             VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?2)",
            params![id, zeit, titel, ergebnis, hinweis],
        )?;
    }
    let ansicht = serde_json::to_value(paperless::ansicht(h, jetzt)?)?;
    schritt.rollback()?;
    Ok(ansicht)
}
