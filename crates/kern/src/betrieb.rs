//! S2 · Betriebe mit EÜR: Wirtschaftsjahr, Umsatzsteuerstatus, Einnahmen/Ausgaben nach Zufluss/Abfluss,
//! Forderungen, Verbindlichkeiten, Anlagen mit Abschreibung, Einlagen/Entnahmen, Steuerrücklage.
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

/// Wird nach jedem Buchen neuer Umsätze aufgerufen (siehe `buchungen::nach_dem_buchen`).
/// Muss mehrfach aufrufbar sein.
pub fn nach_dem_buchen(_h: &Haushalt, _neue_umsaetze: &[i64]) -> Ergebnis<()> {
    Ok(())
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt. Rückgabe: ein Satz für die Oberfläche,
/// wenn daraus etwas entstanden ist. Mehrfach aufrufbar ohne Doppeltes.
pub fn dokument_abgelegt(_h: &Haushalt, _dokument_id: i64, _art: &str) -> Ergebnis<Option<String>> {
    Ok(None)
}

/// Erwartete Geldbewegungen der Betriebe für die Vorschau (heute bis `ende`): offene Forderungen
/// am erwarteten Zahlungstag, geplante Entnahmen als Umbuchung Betrieb → Haushalt.
/// Wird von `prognose::Grundlage::laden` aufgerufen (Abnahmefall 15).
pub fn prognose_ereignisse(
    _h: &Haushalt,
    _heute: crate::datum::Tag,
    _ende: crate::datum::Tag,
) -> Ergebnis<Vec<crate::prognose::Ereignis>> {
    Ok(Vec::new())
}
