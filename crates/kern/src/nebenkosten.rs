//! S5 · Nebenkostenabrechnung prüfen: Fristen, nicht umlagefähige Posten, Plausibilität je m²,
//! Einwandbetrag, Widerspruch als Entwurf. Siehe docs/PLAN-SCHRITT-3.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt. Rückgabe: ein Satz für die Oberfläche,
/// wenn daraus etwas entstanden ist. Mehrfach aufrufbar ohne Doppeltes.
pub fn dokument_abgelegt(_h: &Haushalt, _dokument_id: i64, _art: &str) -> Ergebnis<Option<String>> {
    Ok(None)
}
