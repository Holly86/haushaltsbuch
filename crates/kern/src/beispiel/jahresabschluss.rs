//! Beispielhaushalt: Ergänzungen von Schritt 8 · J · Steuer-Jahresabschluss.
//! Nur erfundene Daten, keine Buchungen und keine Beträge – die Kontostände bleiben gleich.
//!
//! Für 2026 (das Jahr läuft noch, heute ist der 30.11.2026) ergibt sich ein teils offener Stand:
//! - Die KI hat die Jahresbescheinigung der Kita vorgeschlagen; sie steht in der Liste.
//! - Für den Autokredit ist keine Zinsbescheinigung nötig (privates Auto).
//! - Das Anlagenverzeichnis des Betriebs Grafikdesign ist geprüft.
//!
//! Alles Übrige (Mappen, Belege, Rücklage, erwartete Bescheinigungen) liest der Jahresabschluss
//! aus den Ergänzungen von Steuermappe und Betrieben.

use crate::jahresabschluss::{self, BescheinigungEingabe};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let tom: i64 = h
        .conn
        .query_row("SELECT id FROM person WHERE name = 'Tom'", [], |r| r.get(0))?;
    jahresabschluss::bescheinigung_aufnehmen(
        h,
        &BescheinigungEingabe {
            jahr: 2026,
            person_id: Some(tom),
            titel: "Jahresbescheinigung über Betreuungskosten".into(),
            aussteller: "Kita Sonnenschein".into(),
            grund: "Für die Kinderbetreuungskosten in der Anlage Kind.".into(),
            quelle: "ki".into(),
        },
    )?;
    let kredit: i64 = h.conn.query_row(
        "SELECT id FROM vertrag WHERE name = 'Autokredit'",
        [],
        |r| r.get(0),
    )?;
    jahresabschluss::haken_setzen(h, 2026, &format!("vertrag:{kredit}"), "nicht_noetig")?;
    let grafik: i64 = h.conn.query_row(
        "SELECT id FROM betrieb WHERE name = ?1",
        params!["Grafikdesign"],
        |r| r.get(0),
    )?;
    jahresabschluss::haken_setzen(h, 2026, &format!("betrieb:{grafik}:anlagen"), "erledigt")?;
    Ok(())
}
