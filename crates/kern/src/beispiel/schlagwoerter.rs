//! Beispielhaushalt: Schlagwörter von Schritt 8 · S. Nur erfundene Anlässe; Beträge, Kategorien
//! und Kontostände ändern sich dadurch nicht – Schlagwörter sind nur Merkzeichen.
//!
//! Dazu eine aufgeteilte Buchung mit einem Schlagwort an nur einem Teil: Der Wocheneinkauf vom
//! 11.11.2026 (213,10 €) enthält 40,00 € für Lenas Geburtstagsfeier. Beide Teile bleiben in der
//! Kategorie der Buchung (Lebensmittel › Supermarkt), damit Kategorie-Summen, Plan und Budgets
//! gleich bleiben; nur „Geburtstag Lena“ zählt die 40,00 € mit (statt „ohne Schlagwort“).

use crate::geld::Cent;
use crate::kategorien::aufteilen;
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

/// Ein Teil: Cent ohne Vorzeichen, Notiz, Schlagwort.
type Teil = (i64, &'static str, Option<&'static str>);

/// Die aufgeteilte Buchung: Tag, Gegenpartei, Teile.
const AUFGETEILT: (&str, &str, [Teil; 2]) = (
    "2026-11-11",
    "REWE Markt",
    [
        (17310, "Wocheneinkauf", None),
        (
            4000,
            "Kuchen und Getränke für die Feier",
            Some("Geburtstag Lena"),
        ),
    ],
);

fn schlagwort_id(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    h.conn.execute(
        "INSERT OR IGNORE INTO schlagwort(name, angelegt) VALUES (?1, '2026-11-01T08:00:00Z')",
        params![name],
    )?;
    Ok(h.conn.query_row(
        "SELECT id FROM schlagwort WHERE name = ?1",
        params![name],
        |r| r.get(0),
    )?)
}

/// Direkt in die Tabellen (ohne Protokolleintrag): Der Beispielhaushalt bringt sie schon mit.
pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    for (name, tag, gegenpartei) in MARKEN {
        let id = schlagwort_id(h, name)?;
        h.conn.execute(
            "INSERT OR IGNORE INTO umsatz_schlagwort(umsatz_id, teil, schlagwort_id, herkunft)
             SELECT u.id, 0, ?3, 'hand' FROM umsatz u
             WHERE u.datum = ?1 AND u.gegenpartei = ?2",
            params![tag, gegenpartei, id],
        )?;
    }
    aufgeteilt(h)
}

/// Teilt den Einkauf auf (wie „Aufteilen“ im Buchungsdialog) und hängt das Schlagwort an Teil 2.
fn aufgeteilt(h: &Haushalt) -> Ergebnis<()> {
    let (tag, gegenpartei, teile) = AUFGETEILT;
    let (umsatz_id, kategorie_id): (i64, Option<i64>) = h.conn.query_row(
        "SELECT id, kategorie_id FROM umsatz WHERE datum = ?1 AND gegenpartei = ?2",
        params![tag, gegenpartei],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let eingaben: Vec<aufteilen::TeilEingabe> = teile
        .iter()
        .map(|(cent, notiz, _)| aufteilen::TeilEingabe {
            betrag: Cent::new(*cent),
            kategorie_id,
            person_id: None,
            notiz: (*notiz).into(),
        })
        .collect();
    aufteilen::aufteilen(h, umsatz_id, &eingaben)?;
    for (i, (_, _, schlagwort)) in teile.iter().enumerate() {
        if let Some(name) = schlagwort {
            let id = schlagwort_id(h, name)?;
            h.conn.execute(
                "INSERT OR IGNORE INTO umsatz_schlagwort(umsatz_id, teil, schlagwort_id, herkunft)
                 VALUES (?1, ?2, ?3, 'hand')",
                params![umsatz_id, i as i64 + 1, id],
            )?;
        }
    }
    Ok(())
}
