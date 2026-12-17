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
// Schritt 3
mod betrieb;
mod jahresabschluss; // Schritt 8 · J
mod nebenkosten;
mod paperless;
mod steuermappe;
// Schritt 4
mod einstellungen;
mod kurse;
mod notfall;
// Schritt 5
mod ordner;
// Schritt 6
mod speicherort;

mod vorschlaege;
// Schritt 7
mod auswertung; // A
// Schritt 8
mod assistent;
mod befehlsleiste; // Schritt 10 · B2b
mod nach_einlesen; // E // A
// Schritt 10
mod vergleich; // V: Vergleich, Kalender-Datei, Bons vom Handy

mod konten; // C: Stand abgleichen, lokale KI

mod analyse; // I: Aufgefallen
mod berichte; // R
mod drill; // B2a: Drill-down, Erklären, Budget ändern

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
        steuermappe::eintraege(h, heute)?,     // S1
        betrieb::eintraege(h, heute)?,         // S2
        paperless::eintraege(h, heute)?,       // S4
        nebenkosten::eintraege(h, heute)?,     // S5
        einstellungen::eintraege(h, heute)?,   // T1
        kurse::eintraege(h, heute)?,           // T4
        notfall::eintraege(h, heute)?,         // T5
        ordner::eintraege(h, heute)?,          // U3
        speicherort::eintraege(h, heute)?,     // R2
        vorschlaege::eintraege(h, heute)?,     // R3
        auswertung::eintraege(h, heute)?,      // Schritt 7 · A
        nach_einlesen::eintraege(h, heute)?,   // Schritt 8 · E
        jahresabschluss::eintraege(h, heute)?, // Schritt 8 · J
        assistent::eintraege(h, heute)?,       // Schritt 8 · A
        vergleich::eintraege(h, heute)?,       // Schritt 10 · V
        konten::eintraege(h, heute)?,          // Schritt 10 · C
        berichte::eintraege(h, heute)?,        // Schritt 10 · R
        analyse::eintraege(h, heute)?,         // Schritt 10 · I
        drill::eintraege(h, heute)?,           // Schritt 10 · B2a

        befehlsleiste::eintraege(h, heute)?,   // Schritt 10 · B2b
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
