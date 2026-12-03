//! Beispielhaushalt: Ergänzungen von P5 (siehe docs/PLAN-SCHRITT-2.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.
//!
//! Die KI ist im Beispiel **aus** (es gibt keinen Schlüssel). Damit die Seite „KI und Automatik“
//! trotzdem etwas zeigt, liegen hier erfundene Protokolleinträge und Entscheidungen aus Oktober
//! und November 2026: 2,14 € Kosten im November bei 8,00 € Monatsbudget.

use crate::{Ergebnis, Haushalt};
use rusqlite::params;

/// Kosten im November in Tausendstel Cent: ergibt aufgerundet 2,14 €.
const NOVEMBER_MILLICENT: i64 = 213_400;

struct Zeile<'a> {
    tag: &'a str,
    aktion: &'a str,
    zeichen_ein: i64,
    zeichen_aus: i64,
    kosten: i64,
    status: &'a str,
    hinweis: &'a str,
}

fn auftrag(h: &Haushalt, nr: i64, z: &Zeile) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO ki_auftrag(zeit, tag, aktion, inhalt_hash, modell, zeichen_ein, zeichen_aus,
            token_ein, token_aus, kosten_millicent, status, hinweis)
         VALUES (?1, ?2, ?3, ?4, 'beispielmodell', ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            format!("{}T{:02}:{:02}:00Z", z.tag, 8 + nr % 11, (nr * 7) % 60),
            z.tag,
            z.aktion,
            format!("beispiel-{nr:04}"),
            z.zeichen_ein,
            z.zeichen_aus,
            z.zeichen_ein / 3,
            z.zeichen_aus / 3,
            z.kosten,
            z.status,
            z.hinweis,
        ],
    )?;
    Ok(())
}

fn entscheidungen(
    h: &Haushalt,
    aktion: &str,
    automatisch: i64,
    gefragt: i64,
    korrigiert: i64,
) -> Ergebnis<()> {
    let mut stmt = h.conn.prepare(
        "INSERT INTO ki_entscheidung(zeit, tag, aktion, ausgang, sicherheit, wert, korrigiert)
         VALUES (?1, ?2, ?3, ?4, ?5, '', ?6)",
    )?;
    for i in 0..automatisch + gefragt {
        // Verteilt auf den 2.10. bis 29.11.2026 – alles innerhalb der letzten 90 Tage.
        let (monat, tag) = if i % 2 == 0 {
            (10, 2 + i % 29)
        } else {
            (11, 1 + i % 29)
        };
        let tag = format!("2026-{monat:02}-{tag:02}");
        let von_selbst = i < automatisch;
        stmt.execute(params![
            format!("{tag}T09:30:00Z"),
            tag,
            aktion,
            if von_selbst { "automatisch" } else { "gefragt" },
            if von_selbst { 90 + i % 10 } else { 60 + i % 29 },
            i < korrigiert,
        ])?;
    }
    Ok(())
}

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    // Direkt in die Tabelle, damit das Änderungsprotokoll des Beispiels unverändert bleibt.
    h.conn.execute(
        "INSERT INTO einstellung(schluessel, wert, geheim) VALUES ('ki.monatsbudget_cent', '800', 0)
         ON CONFLICT(schluessel) DO UPDATE SET wert = excluded.wert",
        [],
    )?;

    let mut nr = 0;
    let mut naechste = |z: Zeile| -> Ergebnis<()> {
        nr += 1;
        auftrag(h, nr, &z)
    };
    // Oktober: zählt nicht mehr für das laufende Monatsbudget.
    for tag in ["2026-10-06", "2026-10-13", "2026-10-20", "2026-10-27"] {
        naechste(Zeile {
            tag,
            aktion: "kategorie",
            zeichen_ein: 9_420,
            zeichen_aus: 1_310,
            kosten: 14_800,
            status: "ok",
            hinweis: "38 Buchungen: 34 automatisch, 4 als Vorschlag.",
        })?;
    }
    // November: wöchentlich ein Stapel Buchungen, dazu einzelne Dokumente.
    let mut summe = 0;
    for (tag, buchungen, automatisch) in [
        ("2026-11-03", 52, 47),
        ("2026-11-10", 41, 38),
        ("2026-11-17", 46, 43),
        ("2026-11-24", 39, 35),
    ] {
        let kosten = 15_000 + buchungen * 310;
        summe += kosten;
        naechste(Zeile {
            tag,
            aktion: "kategorie",
            zeichen_ein: 6_200 + buchungen * 95,
            zeichen_aus: buchungen * 42,
            kosten,
            status: "ok",
            hinweis: &format!(
                "{buchungen} Buchungen: {automatisch} automatisch, {} als Vorschlag.",
                buchungen - automatisch
            ),
        })?;
    }
    for (tag, zeichen, hinweis) in [
        (
            "2026-11-04",
            1_840,
            "Sicherheit 96 % – automatisch eingeordnet.",
        ),
        (
            "2026-11-09",
            2_310,
            "Sicherheit 93 % – automatisch eingeordnet.",
        ),
        (
            "2026-11-12",
            3_120,
            "Sicherheit 95 % – automatisch eingeordnet.",
        ),
        (
            "2026-11-18",
            1_270,
            "Sicherheit 62 % – als Rückfrage. Der genannte Betrag steht nicht im Text.",
        ),
        (
            "2026-11-21",
            2_680,
            "Sicherheit 91 % – automatisch eingeordnet.",
        ),
        ("2026-11-26", 4_050, "Sicherheit 78 % – als Rückfrage."),
    ] {
        let kosten = 9_000 + zeichen * 2;
        summe += kosten;
        naechste(Zeile {
            tag,
            aktion: "dokumentart",
            zeichen_ein: zeichen,
            zeichen_aus: 96,
            kosten,
            status: "ok",
            hinweis,
        })?;
    }
    naechste(Zeile {
        tag: "2026-11-27",
        aktion: "dokumentart",
        zeichen_ein: 2_240,
        zeichen_aus: 0,
        kosten: 0,
        status: "fehler",
        hinweis: "Der KI-Anbieter hat nicht innerhalb von 60 Sekunden geantwortet.",
    })?;
    naechste(Zeile {
        tag: "2026-11-28",
        aktion: "dokumentart",
        zeichen_ein: 0,
        zeichen_aus: 0,
        kosten: 0,
        status: "nicht_gesendet",
        hinweis: "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen. Das Dokument kommt als Rückfrage.",
    })?;
    // Der letzte Stapel füllt auf die runde Monatssumme auf.
    let rest = NOVEMBER_MILLICENT - summe;
    debug_assert!(rest > 0, "Beispielkosten zu hoch: {summe}");
    naechste(Zeile {
        tag: "2026-11-29",
        aktion: "kategorie",
        zeichen_ein: 7_150,
        zeichen_aus: 610,
        kosten: rest,
        status: "ok",
        hinweis: "17 Buchungen: 14 automatisch, 3 als Vorschlag.",
    })?;

    // Statistik der letzten 90 Tage. Nur für Aktionen, die es schon gibt.
    entscheidungen(h, "kategorie", 412, 37, 9)?;
    entscheidungen(h, "dokumentart", 31, 6, 2)?;
    schritte(h)?;
    Ok(())
}

/// T3: Spuren automatischer Schritte für KI und Automatik › Protokoll. Sie ändern weder Beträge
/// noch Kategorien: Die KI „erkannte“ den Garantieschein des Wasserkochers (der im Beispiel von Hand
/// zugeordnet ist), und eine Kategorie der KI wurde zurückgenommen (die Buchung ist ohne Kategorie).
fn schritte(h: &Haushalt) -> Ergebnis<()> {
    let schein: Option<i64> = h
        .conn
        .query_row(
            "SELECT id FROM dokument WHERE art = 'garantieschein' ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok();
    if let Some(schein) = schein {
        let kauf: Option<i64> = h
            .conn
            .query_row(
                "SELECT kauf_id FROM kauf_beleg WHERE dokument_id = ?1",
                params![schein],
                |r| r.get(0),
            )
            .ok();
        h.conn.execute(
            "INSERT INTO ki_entscheidung(zeit, tag, aktion, ausgang, sicherheit, bezug_art, bezug_id, wert)
             VALUES ('2026-11-29T10:12:00Z', '2026-11-29', 'dokumentart', 'automatisch', 94, 'dokument', ?1, 'garantieschein')",
            params![schein],
        )?;
        if let Some(kauf) = kauf {
            h.conn.execute(
                "INSERT INTO ki_entscheidung(zeit, tag, aktion, ausgang, sicherheit, bezug_art, bezug_id, wert)
                 VALUES ('2026-11-29T10:12:30Z', '2026-11-29', 'garantieschein', 'automatisch', 92, 'dokument', ?1, ?2)",
                params![schein, format!("kauf:{kauf}")],
            )?;
            h.conn.execute(
                "INSERT INTO ki_vorschlag(aktion, bezug_art, bezug_id, daten, sicherheit, status, tag)
                 VALUES ('garantieschein', 'dokument', ?1, ?2, 92, 'automatisch', '2026-11-29')",
                params![schein, format!("{{\"kauf_id\":{kauf}}}")],
            )?;
        }
    }
    // Eine Buchung ohne Kategorie: Die Automatik hatte sie zugeordnet, ein Mensch hat es
    // zurückgenommen. (Seit Schritt 7 erkennt das Händlerwissen auch das Fitnessstudio; hier ist
    // genau diese Zuordnung zurückgenommen – so bleibt eine Buchung ohne Kategorie im Beispiel.)
    let ohne: Option<(i64, String)> = h
        .conn
        .query_row(
            "SELECT id, datum FROM umsatz
             WHERE (kategorie_id IS NULL OR kategorie_herkunft = 'haendler') AND gegenbuchung_id IS NULL
             ORDER BY datum DESC, id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    if let Some((id, tag)) = ohne {
        h.conn.execute(
            "UPDATE umsatz SET kategorie_id = NULL, kategorie_herkunft = NULL, regel_id = NULL
             WHERE id = ?1 AND kategorie_herkunft = 'haendler'",
            params![id],
        )?;
        crate::kategorien::ohne_kategorie_melden(h)?;
        let tag = crate::datum::lesen(&tag)
            .map(crate::datum::anzeigen)
            .unwrap_or(tag);
        h.conn.execute(
            "INSERT INTO ki_zurueck(zeit, tag, quelle, aktion, bezug_art, bezug_id, wert, text)
             VALUES ('2026-11-27T18:40:00Z', '2026-11-27', 'ki', 'kategorie', 'umsatz', ?1, '', ?2)",
            params![
                id,
                format!(
                    "Kategorie „Freizeit › Restaurant“ der Buchung vom {tag} zurückgenommen – jetzt ohne Kategorie."
                )
            ],
        )?;
    }
    Ok(())
}
