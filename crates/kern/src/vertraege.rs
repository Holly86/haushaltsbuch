//! P3 · Verträge, Kredite, Versicherungen, Abos, Erstattungen; Tilgungsplan; frei werdende Raten.
//! Siehe docs/PLAN-SCHRITT-2.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

/// Wird nach jedem Buchen neuer Umsätze aufgerufen (siehe `buchungen::nach_dem_buchen`).
pub fn nach_dem_buchen(_h: &Haushalt, _neue_umsaetze: &[i64]) -> Ergebnis<()> {
    Ok(())
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt (z. B. „kassenbon“, „vertrag“).
/// Rückgabe: ein Satz für die Oberfläche, wenn daraus etwas entstanden ist. Muss mehrfach
/// aufrufbar sein, ohne etwas doppelt anzulegen.
pub fn dokument_abgelegt(_h: &Haushalt, _dokument_id: i64, _art: &str) -> Ergebnis<Option<String>> {
    Ok(None)
}
