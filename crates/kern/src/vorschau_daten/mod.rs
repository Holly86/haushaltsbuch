//! Daten für die Browser-Vorschau und die Bildvergleiche der Oberfläche (`hhb vorschau-json`).
//!
//! Jedes Arbeitspaket liefert seine Ansichten des Beispielhaushalts in seiner eigenen Datei.
//! Der Schlüssel ist frei wählbar und wird in `app/src/vorschau/<paket>.ts` gelesen.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value};

mod abschluss;
mod aufgaben;
mod besitz;
mod eingang;
mod import;
mod kategorien;
mod ki;
mod plan;
mod vertraege;

/// Alle Einträge zusammen. Ein Schlüssel darf nur einmal vorkommen.
pub fn alle(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut alle = Map::new();
    for teil in [
        import::eintraege(h, heute)?,
        eingang::eintraege(h, heute)?,
        kategorien::eintraege(h, heute)?,
        aufgaben::eintraege(h, heute)?,
        plan::eintraege(h, heute)?,
        abschluss::eintraege(h, heute)?,
        vertraege::eintraege(h, heute)?,
        besitz::eintraege(h, heute)?,
        ki::eintraege(h, heute)?,
    ] {
        for (schluessel, wert) in teil {
            assert!(
                alle.insert(schluessel.clone(), wert).is_none(),
                "Vorschau-Schlüssel {schluessel} doppelt"
            );
        }
    }
    Ok(alle)
}
