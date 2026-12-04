//! Beispielhaushalt: Schlagwörter von Schritt 8 · S. Nur erfundene Anlässe; Beträge, Kategorien
//! und Kontostände ändern sich dadurch nicht – Schlagwörter sind nur Merkzeichen.

use crate::{Ergebnis, Haushalt};
use rusqlite::params;

/// (Schlagwort, Tag, Gegenpartei) – je Zeile eine Buchung des Beispielhaushalts.
const MARKEN: &[(&str, &str, &str)] = &[
    ("Herbstferien 2026", "2026-10-18", "Eisdiele"),
    ("Herbstferien 2026", "2026-10-23", "Restaurant Am Markt"),
    ("Herbstferien 2026", "2026-10-26", "Tankstelle Nord"),
    ("Geburtstag Lena", "2026-11-15", "Restaurant Am Markt"),
    ("Geburtstag Lena", "2026-11-20", "Onlineshop"),
    ("Weihnachten 2026", "2026-11-08", "Onlineshop"),
    ("Weihnachten 2026", "2026-11-28", "Kinderflohmarkt"),
];

/// Direkt in die Tabellen (ohne Protokolleintrag): Der Beispielhaushalt bringt sie schon mit.
pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    for (name, tag, gegenpartei) in MARKEN {
        h.conn.execute(
            "INSERT OR IGNORE INTO schlagwort(name, angelegt) VALUES (?1, '2026-11-01T08:00:00Z')",
            params![name],
        )?;
        h.conn.execute(
            "INSERT OR IGNORE INTO umsatz_schlagwort(umsatz_id, teil, schlagwort_id, herkunft)
             SELECT u.id, 0, s.id, 'hand' FROM umsatz u, schlagwort s
             WHERE u.datum = ?1 AND u.gegenpartei = ?2 AND s.name = ?3",
            params![tag, gegenpartei, name],
        )?;
    }
    Ok(())
}
