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

// Schritt 2 (docs/PLAN-SCHRITT-2.md). Jedes Paket ändert nur seine Module.
pub mod abschluss; // P2
pub mod besitz; // P4
pub mod dokumente; // AP0: Dokumente an Bereiche verteilen
pub mod energie; // P4
pub mod ki; // P5
pub mod schreiben; // AP0: Schreiben entwerfen (gemeinsam)
pub mod suche; // P4
pub mod vertraege; // P3
pub mod waechter; // P3

// Schritt 3 (docs/PLAN-SCHRITT-3.md). Jedes Paket ändert nur seine Module.
pub mod betrieb; // S2
pub mod nebenkosten; // S5
pub mod paperless; // S4
pub mod steuermappe; // S1
pub mod steuern; // AP0: steuerliche Zuordnung (gemeinsam)
pub mod uebergabe; // S2

// Schritt 4 (docs/PLAN-SCHRITT-4.md)
pub mod kurse; // T4
pub mod notfall; // T5

// Schritt 5 (docs/PLAN-SCHRITT-5.md)
pub mod ordner; // U3

// Schritt 6 (docs/PLAN-SCHRITT-6.md)
pub mod speicherort; // R2

pub mod analyse; // Schritt 10 · I: Analyse im Hintergrund („Aufgefallen“)
pub mod auswertung; // Schritt 7 · A: Auswertungen und Dashboard
pub mod befehlsleiste; // Schritt 10 · B2b: Befehlsleiste – feste Befehle mit Vorschau und Rückweg
pub mod berichte; // Schritt 10 · R: Jahresrückblick, Monatsbericht
pub mod hintergrund;
pub mod jahresabschluss; // Schritt 8 · J: Steuer-Jahresabschluss
pub mod konten; // Schritt 10 · C: Stand mit der Banking-App abgleichen
pub mod schlagwoerter; // Schritt 8 · S: Schlagwörter an Buchungen und Teilen
pub mod vorschlaege; // R3 // Schritt 7: lange Arbeiten in Schritten, mit Fortschritt

// Schritt 10 · V (docs/PLAN-SCHRITT-10.md)
pub mod kalender_export; // Fristen und Termine als Kalender-Datei (ICS)
pub mod vergleich; // Vergleich mit Durchschnittshaushalten (Destatis)

// Schritt 10 · A (Aufräumen)
pub mod hinweise; // Hinweise: Stufen, „Verstanden“ je Haushalt
pub mod module; // Module ein- und ausblenden

pub use datei::Haushalt;
pub use fehler::{Ergebnis, Fehler};
pub use geld::Cent;
