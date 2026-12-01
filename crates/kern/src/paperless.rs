//! S4 · Paperless-ngx: neue Dokumente regelmäßig nur lesend abholen und in den Eingang geben.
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

/// Wird bei geöffnetem Haushalt regelmäßig aufgerufen (Programmfenster, alle paar Minuten).
/// Muss schnell zurückkehren, wenn nichts zu tun ist; Netzfehler sind kein Fehler (später nachholen).
pub fn regelmaessig(_h: &Haushalt) -> Ergebnis<()> {
    Ok(())
}
