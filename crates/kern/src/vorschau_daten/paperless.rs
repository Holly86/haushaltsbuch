//! Vorschau-Daten von S4 · Paperless-ngx und PSD2.
//!
//! Im Beispielhaushalt sind beide **aus** (Standard). Damit die Vorschau im Browser zeigen kann,
//! wie es eingeschaltet aussieht, entstehen die weiteren Zustände hier in einem Schritt, der
//! danach verworfen wird – die Texte kommen so trotzdem aus dem Kern. Alles ist erfunden; ins
//! Netz geht dabei nichts.

use crate::datum::Tag;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Haushalt, einstellungen, paperless, psd2};
use rusqlite::params;
use serde_json::{Map, Value, json};
use time::{Duration, OffsetDateTime, Time};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let jetzt = OffsetDateTime::new_utc(heute, Time::from_hms(9, 50, 0).expect("Uhrzeit"));
    m.insert(
        "paperless_ansicht".into(),
        serde_json::to_value(paperless::ansicht(h, jetzt)?)?,
    );
    m.insert("paperless_ansicht_ein".into(), paperless_ein(h, jetzt)?);
    let (zustaende, abruf) = psd2_zustaende(h, heute, jetzt)?;
    m.insert("psd2_vorschau".into(), zustaende);
    // T4: dieselben Zustände als Zeile der Karte „Umsätze abrufen“ (fehlt bei „aus“).
    m.insert("psd2_abruf_vorschau".into(), abruf);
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

/// Je Konto alle Zustände des PSD2-Abschnitts: aus → Angaben fehlen → Bank fehlt → Zustimmung
/// fehlt → wartet auf den Code → verbunden.
fn psd2_zustaende(h: &Haushalt, heute: Tag, jetzt: OffsetDateTime) -> Ergebnis<(Value, Value)> {
    let konten: Vec<(i64, String)> = h
        .conn
        .prepare("SELECT id, bank FROM konto ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut alle = Map::new();
    let mut alle_abruf = Map::new();
    for (konto_id, bank) in konten {
        let mut zustaende = Map::new();
        let mut abruf = Map::new();
        let mut merken = |name: &str, h: &Haushalt| -> Ergebnis<()> {
            zustaende.insert(
                name.into(),
                serde_json::to_value(psd2::ansicht(h, konto_id, heute)?)?,
            );
            if let Some(zeile) = psd2::abruf_konten(h, heute)?
                .into_iter()
                .find(|k| k.konto_id == konto_id)
            {
                abruf.insert(name.into(), serde_json::to_value(zeile)?);
            }
            Ok(())
        };
        let schritt = h.schritt()?;
        merken("aus", h)?;
        psd2::einschalten(h, konto_id)?;
        merken("dienst_fehlt", h)?;
        // Platzhalter statt echter Angaben: Die Ansicht zeigt ohnehin nur „eingetragen“.
        einstellungen::setzen(h, "psd2.anwendung", "vorschau")?;
        einstellungen::setzen(h, "psd2.schluessel", "vorschau")?;
        einstellungen::setzen(
            h,
            "psd2.rueckkehr_adresse",
            "https://localhost/haushaltsbuch",
        )?;
        merken("bank_fehlt", h)?;
        psd2::bank_setzen(
            h,
            konto_id,
            if bank.is_empty() {
                "Beispielbank"
            } else {
                &bank
            },
            "DE",
        )?;
        merken("zustimmung_fehlt", h)?;
        h.conn.execute(
            "UPDATE psd2_zugang SET vorgang = 'vorschau',
             zustimmung_adresse = 'https://bank.beispiel.example/zustimmung?vorgang=vorschau'
             WHERE konto_id = ?1",
            params![konto_id],
        )?;
        merken("wartet_auf_code", h)?;
        // Verbunden: Die „Bank“ meldet genau den Stand, den das Programm rechnet.
        let stand = crate::rechnen::kontostand(h, konto_id, heute)?.betrag.cent;
        h.conn.execute(
            "UPDATE psd2_zugang SET vorgang = NULL, zustimmung_adresse = NULL, sitzung = 'vorschau',
             konto_kennung = 'vorschau', gueltig_bis = ?2, zuletzt_abgerufen = ?3, abgerufen_bis = ?4,
             saldo_cent = ?5, saldo_tag = ?4,
             letzter_text = 'Nichts Neues: 4 Umsätze waren schon vorhanden.'
             WHERE konto_id = ?1",
            params![
                konto_id,
                crate::datum::iso(heute + Duration::days(90)),
                zeit_schreiben(jetzt),
                crate::datum::iso(heute),
                stand
            ],
        )?;
        merken("verbunden", h)?;
        schritt.rollback()?;
        alle.insert(konto_id.to_string(), json!(zustaende));
        alle_abruf.insert(konto_id.to_string(), json!(abruf));
    }
    Ok((Value::Object(alle), Value::Object(alle_abruf)))
}
