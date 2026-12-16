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

/// Schritt 10 · V: Tom, Lena und ein Kind – drei Personen für den Vergleich mit
/// Durchschnittshaushalten. Als Personen mit eigenen Konten sind nur Tom und Lena eingetragen.
pub(super) fn vergleich(h: &Haushalt) -> Ergebnis<()> {
    einstellungen::setzen(h, crate::vergleich::EINSTELLUNG_GROESSE, "3")
}
