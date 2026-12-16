//! Schritt 10 · C: Konten – Stand mit der Banking-App abgleichen.
//!
//! Die Kontenverwaltung selbst (anlegen, ändern, auflösen) liegt in `erfassen::konten`, die
//! Kontenliste in `ansicht`. Hier liegt, was den **Nachweis** eines Kontostands betrifft, wenn es
//! keine Kontoauszüge gibt: der Abgleich mit dem Stand laut Banking-App ([`abgleich`]).

pub mod abgleich;
