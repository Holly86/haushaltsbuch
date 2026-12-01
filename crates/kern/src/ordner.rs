//! U3 · Beobachteter Ordner: neue Dateien (z. B. Fotos vom Handy über OneDrive, Dropbox oder einen
//! Netzwerkordner) regelmäßig nur lesend in den Eingang übernehmen. Siehe docs/PLAN-SCHRITT-5.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "ordner.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}
