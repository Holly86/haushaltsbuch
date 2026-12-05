//! Beispielhaushalt: Ergänzungen von AP3 (siehe docs/PLAN-SCHRITT-1.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern:
//! hier werden nur Kategorien zugeordnet, Regeln angelegt und Umbuchungen verbunden.

use crate::kategorien::{
    self,
    regeln::{self, NeueRegel, RegelArt, RegelHerkunft},
};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;

/// Erfundene Regeln, passend zu den Beispielumsätzen.
const REGELN: &[(RegelArt, &str, &str)] = &[
    (RegelArt::Stichwort, "REWE", "lebensmittel.supermarkt"),
    (RegelArt::Stichwort, "Miete", "wohnen.miete"),
    (RegelArt::Stichwort, "Strom", "energie.strom"),
    (
        RegelArt::Gegenpartei,
        "Elektro Beispiel",
        "wohnen.reparatur",
    ),
    (RegelArt::Gegenpartei, "Mobilfunk Anbieter", "abos.telefon"),
    (
        RegelArt::Gegenpartei,
        "Tankstelle Nord",
        "mobilitaet.tanken",
    ),
    (
        RegelArt::Gegenpartei,
        "Kita Sonnenschein",
        "kinder.kita_schule",
    ),
    (
        RegelArt::Gegenpartei,
        "Drogerie Beispiel",
        "haushalt.drogerie",
    ),
];

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    // Die Textkategorie „Betrieb Lena“ der Beispielumsätze ist ein Nebenverdienst.
    kategorien::schreibweise_merken(
        h,
        "Betrieb Lena",
        kategorien::id_von(h, "sonstige_einnahme.nebenverdienst")?,
    )?;
    for (art, muster, kennung) in REGELN {
        regeln::anlegen(
            h,
            &NeueRegel {
                art: *art,
                muster,
                kategorie_id: kategorien::id_von(h, kennung)?,
                vorrang: 0,
            },
            RegelHerkunft::Beispiel,
        )?;
    }
    // Alle Beispielumsätze laufen durch dieselbe Automatik wie importierte.
    let ids: Vec<i64> = {
        let mut stmt = h.conn.prepare("SELECT id FROM umsatz ORDER BY id")?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    kategorien::nach_dem_buchen(h, &ids)
}

/// Einige Buchungen im November tragen als Herkunft „von der KI“ bzw.
/// „Händlerwissen“, damit Liste, Filter „Herkunft“ und „Stimmt so“/„Ändern“ in Vorschau und Bildern
/// zu sehen sind. Nur die Herkunft ändert sich – Kategorie, Betrag und Datum bleiben, also auch alle
/// Summen. Das Händlerwissen bekommt nur Buchungen, die es selbst genau so zuordnen würde.
/// Läuft nach `ki::ergaenzen` (das dort eine Zuordnung des Händlerwissens zurücknimmt).
pub(super) fn automatik_zeigen(h: &Haushalt) -> Ergebnis<()> {
    const KI: &[(&str, &str)] = &[
        ("2026-11-08", "Onlineshop"),
        ("2026-11-19", "Kinderkleidung Beispiel"),
        ("2026-11-20", "Onlineshop"),
    ];
    const HAENDLER: &[(&str, &str)] = &[
        ("2026-11-01", "Versicherung Muster AG"),
        ("2026-11-22", "Familienkasse"),
        ("2026-11-27", "Muster GmbH"),
    ];
    for (tag, gegenpartei) in KI {
        h.conn.execute(
            "UPDATE umsatz SET kategorie_herkunft = 'ki', regel_id = NULL
             WHERE datum = ?1 AND gegenpartei = ?2 AND kategorie_id IS NOT NULL
               AND kategorie_herkunft = 'uebernommen'",
            params![tag, gegenpartei],
        )?;
    }
    for (tag, gegenpartei) in HAENDLER {
        let gefunden: Vec<(i64, i64, String, i64)> = {
            let mut stmt = h.conn.prepare(
                "SELECT id, kategorie_id, verwendungszweck, betrag_cent FROM umsatz
                 WHERE datum = ?1 AND gegenpartei = ?2 AND kategorie_id IS NOT NULL
                   AND kategorie_herkunft = 'uebernommen'",
            )?;
            stmt.query_map(params![tag, gegenpartei], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<_, _>>()?
        };
        for (id, kategorie, zweck, cent) in gefunden {
            let passt = kategorien::haendler::erkennen(gegenpartei, &zweck, crate::Cent::new(cent))
                .and_then(|t| kategorien::id_von(h, t.kennung).ok())
                == Some(kategorie);
            if passt {
                h.conn.execute(
                    "UPDATE umsatz SET kategorie_herkunft = 'haendler', regel_id = NULL WHERE id = ?1",
                    params![id],
                )?;
            }
        }
    }
    Ok(())
}
