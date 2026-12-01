//! S2 · Übergabe an WISO und Jahresstand: Paket je Jahr, Status je Posten, Fassungen mit Differenzen.
//! Siehe docs/PLAN-SCHRITT-3.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

pub fn aufgaben_aktualisieren(_h: &Haushalt, _heute: crate::datum::Tag) -> Ergebnis<()> {
    Ok(())
}
