//! P5 · KI und Automatik: Anbindung, Schwärzen, Budget, Protokoll, Schwellen je Aktion, Verstehen →
//! Schritte → Ausführen oder Fragen. Ohne KI läuft alles weiter (Abnahmefall 18). Siehe docs/PLAN-SCHRITT-2.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

/// Der Eingang erkennt ein Dokument nicht selbst. Kann die KI die Art sicher genug einschätzen,
/// gibt sie die Art zurück (Kennung aus `eingang::DOKUMENTARTEN`); sonst `None` → Rückfrage.
/// Ohne KI (aus, kein Schlüssel, Budget erreicht) immer `None`.
pub fn dokumentart_einschaetzen(_h: &Haushalt, _dokument_id: i64) -> Ergebnis<Option<String>> {
    Ok(None)
}
