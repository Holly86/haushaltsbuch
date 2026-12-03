//! Beispielhaushalt: Ergänzungen von T1 · Einstellungen (siehe docs/PLAN-SCHRITT-4.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.

use crate::{Ergebnis, Haushalt, einstellungen};

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    // Tom und Lena denken erst ab Februar an die Steuermappe des Vorjahres (Standard: Januar).
    // Das ändert keine Zahl des Beispiels (der feste Tag liegt im November), zeigt aber unter
    // Einstellungen › Berechnung eine geänderte Einstellung.
    // (Geändert ist außerdem „Kontoauszug fehlt nach“, siehe beispiel/aufgaben.rs.)
    einstellungen::setzen(h, "steuermappe.erinnern_ab_monat", "2")?;
    Ok(())
}
