//! Rechenkern des Haushaltsbuchs.
//!
//! Regeln (siehe CLAUDE.md im Repository):
//! - Beträge nur als [`geld::Cent`], nie als Kommazahl.
//! - Jede angezeigte Zahl kommt aus genau einer Funktion in [`rechnen`].
//! - Die Oberfläche bekommt fertige Ansichten aus [`ansicht`] und rechnet nichts selbst.

pub mod ansicht;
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

pub use datei::Haushalt;
pub use fehler::{Ergebnis, Fehler};
pub use geld::Cent;
