//! Beispielhaushalt: Ergänzungen von AP3 (siehe docs/PLAN-SCHRITT-1.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern:
//! hier werden nur Kategorien zugeordnet, Regeln angelegt und Umbuchungen verbunden.

use crate::kategorien::{
    self,
    regeln::{self, NeueRegel, RegelArt, RegelHerkunft},
};
use crate::{Ergebnis, Haushalt};

/// Erfundene Regeln, passend zu den Beispielumsätzen.
const REGELN: &[(RegelArt, &str, &str)] = &[
    (RegelArt::Stichwort, "REWE", "lebensmittel.supermarkt"),
    (RegelArt::Stichwort, "Miete", "wohnen.miete"),
    (RegelArt::Stichwort, "Strom", "energie.strom"),
    (RegelArt::Gegenpartei, "Elektro Brandt", "wohnen.reparatur"),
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
