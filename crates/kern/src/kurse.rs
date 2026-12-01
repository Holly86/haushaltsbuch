//! T4 · Fremdwährung: Kurse mit Beleg (von Hand mit Quelle, aus Exporten erkannt), Umrechnung
//! für Summen über Konten. Siehe docs/PLAN-SCHRITT-4.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "kurse.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}
