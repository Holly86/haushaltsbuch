//! Beispielhaushalt: Ergänzungen von S2 · Betriebe, EÜR und Übergabe an WISO (siehe docs/PLAN-SCHRITT-3.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.

use crate::{Ergebnis, Haushalt};

pub(super) fn ergaenzen(_h: &Haushalt) -> Ergebnis<()> {
    Ok(())
}
