//! Verteilt abgelegte Dokumente an die Bereiche, die etwas daraus machen (Schritt 2, AP0).

use crate::{Ergebnis, Haushalt};

/// Ruft der Eingang auf, wenn ein Dokument mit einer Art abgelegt ist. Sammelt die Sätze der
/// Bereiche (z. B. „Kauf „Sofa“ angelegt, wartet auf die Zahlung.“).
pub fn abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Vec<String>> {
    // Eine eigene Rechnung an einen Kunden (Betrieb) ist kein Einkauf: Besitz und KI bleiben außen vor.
    if let Some(satz) = crate::betrieb::dokument_abgelegt(h, dokument_id, art)? {
        return Ok(vec![satz]);
    }
    let mut saetze = Vec::new();
    for satz in [
        crate::besitz::dokument_abgelegt(h, dokument_id, art)?,
        crate::ki::dokument_abgelegt(h, dokument_id, art)?, // S5: KI-Aktionen zu Belegen
        crate::vertraege::dokument_abgelegt(h, dokument_id, art)?,
        crate::steuermappe::dokument_abgelegt(h, dokument_id, art)?,
        crate::nebenkosten::dokument_abgelegt(h, dokument_id, art)?,
        crate::energie::dokument_abgelegt(h, dokument_id, art)?, // U2: Zählerfoto
    ]
    .into_iter()
    .flatten()
    {
        saetze.push(satz);
    }
    // Hat die KI eine Forderung oder Betriebsausgabe sicher erkannt, gleich übernehmen (S5 → S2).
    saetze.extend(crate::betrieb::ki_uebernehmen(h)?);
    Ok(saetze)
}
