//! Beispielhaushalt: Ergänzungen von AP4 (siehe docs/PLAN-SCHRITT-1.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.

use super::HEUTE;
use crate::{Ergebnis, Haushalt, einstellungen, erfassen};

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    // Tom und Lena wollen ihre Kontoauszüge spätestens nach vier Wochen im Programm haben
    // (Standard: 35 Tage). Damit meldet „Zu erledigen“ den fehlenden Novemberauszug
    // für Girokonto Lena (letzter Nachweis 31.10.) – wie im Mockup „Start“.
    einstellungen::setzen(h, "aufgaben.auszug_fehlt_nach_tagen", "28")?;
    erfassen::aufgaben_aktualisieren(h, HEUTE)?;
    Ok(())
}
