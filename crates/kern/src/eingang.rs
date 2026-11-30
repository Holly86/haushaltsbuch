//! AP2 · Eingang: Dokumente aufnehmen (Original speichern), Art erkennen, Kontoauszüge aus PDF
//! lesen und über `crate::auszug::buchen` buchen. Siehe docs/PLAN-SCHRITT-1.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
/// Führt die übrigen Schritte aus. Danach erledigt `aufgaben::beantworten` die Aufgabe.
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}
