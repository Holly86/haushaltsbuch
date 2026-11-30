//! Rechenkern des Haushaltsbuchs.
//!
//! Regeln (siehe CLAUDE.md im Repository):
//! - Beträge nur als [`geld::Cent`], nie als Kommazahl.
//! - Jede angezeigte Zahl kommt aus genau einer Funktion in [`rechnen`].
//! - Die Oberfläche bekommt fertige Ansichten aus [`ansicht`] und rechnet nichts selbst.

pub mod ansicht;
pub mod aufgaben;
pub mod auszug;
pub mod beispiel;
pub mod buchungen;
pub mod datei;
pub mod datum;
pub mod einstellungen;
pub mod fehler;
pub mod geld;
pub mod rechnen;
pub mod sicherung;
pub mod sperre;
pub mod vorschau_daten;

// Arbeitspakete Schritt 1 (docs/PLAN-SCHRITT-1.md). Jedes Paket ändert nur seine Module.
pub mod eingang; // AP2
pub mod erfassen; // AP4
pub mod import; // AP1
pub mod kategorien; // AP3
pub mod plan; // AP5
pub mod prognose; // AP5

pub use datei::Haushalt;
pub use fehler::{Ergebnis, Fehler};
pub use geld::Cent;
