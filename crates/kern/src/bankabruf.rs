//! S3 · Direkter Bankabruf per FinTS (PIN/TAN). Umsätze und Salden laufen über `auszug::buchen`
//! (Herkunft „abruf“). Zugangsdaten nur verschlüsselt in der Haushaltsdatei. Siehe docs/PLAN-SCHRITT-3.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}
