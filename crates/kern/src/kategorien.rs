//! AP3 · Kategorien, Regeln, Aufteilen, Umbuchungen und die Buchungsliste.
//! Siehe docs/PLAN-SCHRITT-1.md.

use crate::{Ergebnis, Haushalt};

/// Wird nach jedem Buchen neuer Umsätze aufgerufen (AP3: Regeln anwenden, Umbuchungspaare erkennen).
pub fn nach_dem_buchen(_h: &Haushalt, _neue_umsaetze: &[i64]) -> Ergebnis<()> {
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
/// Führt die übrigen Schritte aus. Danach erledigt `aufgaben::beantworten` die Aufgabe.
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}
