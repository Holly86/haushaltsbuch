//! Beispielhaushalt: Ergänzungen von S4 · Paperless-ngx und PSD2 (siehe docs/PLAN-SCHRITT-3.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.
//!
//! Bewusst leer: Paperless und PSD2 sind im Beispielhaushalt **aus** (Standard) – so spricht das
//! Programm mit dem Beispiel nie mit einer Gegenstelle im Netz. Wie es eingeschaltet aussieht,
//! zeigt die Vorschau im Browser (`vorschau_daten/paperless.rs`).

use crate::{Ergebnis, Haushalt};

pub(super) fn ergaenzen(_h: &Haushalt) -> Ergebnis<()> {
    Ok(())
}
