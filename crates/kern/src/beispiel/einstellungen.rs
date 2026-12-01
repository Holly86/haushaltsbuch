//! Beispielhaushalt: Ergänzungen von T1 · Einstellungen (siehe docs/PLAN-SCHRITT-4.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.

use crate::{Ergebnis, Haushalt, einstellungen};

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    // Tom lässt sich mit der TAN gern Zeit (Standard: 5 Minuten). Das ändert keine Zahl des
    // Beispiels, zeigt aber unter Einstellungen › Berechnung eine geänderte Einstellung.
    // (Geändert ist außerdem „Kontoauszug fehlt nach“, siehe beispiel/aufgaben.rs.)
    einstellungen::setzen(h, "fints.tan_warten_minuten", "10")?;
    Ok(())
}
