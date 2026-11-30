//! P2 · Monatsabschluss: je Konto Anfangssaldo + Bewegungen = Endsaldo, belegt durch Auszug;
//! geführter Abschluss, Nachträge als nachvollziehbare Differenz. Siehe docs/PLAN-SCHRITT-2.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}
