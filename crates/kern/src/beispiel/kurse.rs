//! Beispielhaushalt: Ergänzungen von T4 · Fremdwährung und Kurse (siehe docs/PLAN-SCHRITT-4.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.

use crate::{Ergebnis, Haushalt};

pub(super) fn ergaenzen(_h: &Haushalt) -> Ergebnis<()> {
    Ok(())
}
