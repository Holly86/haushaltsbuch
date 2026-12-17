//! Schritt 7 · A: Auswertungen. Eine **Abfrage** (Kennzahl, Gruppe, Zeitraum, Filter, Darstellung)
//! wird hier zu einem **Ergebnis** mit fertigen Texten, Cent-Werten und Rechenweg je Wert.
//!
//! Grundsätze (eine Wahrheit je Zahl):
//! - Die Auswahl der Buchungen kommt aus [`crate::kategorien::summen`] – derselbe Weg wie Geld ›
//!   Buchungen. Umbuchungen zählen nie als Einnahme oder Ausgabe; ein aufgeteilter Umsatz zählt nur
//!   über seine Teile.
//! - Ausgaben = alle Posten unter null, Einnahmen = alle über null (wie die Summen in Buchungen).
//!   Ein Wert, den es auch in Buchungen gibt, hat dort denselben Kennzahl-Namen und denselben Text.
//! - Kontostände kommen aus [`crate::rechnen`] (`kontostand`, `auf_allen_konten`).
//! - Fehlt ein Kontoauszug für einen Zeitraum, heißt der Wert „vorläufig“.
//! - Die KI liefert höchstens eine Abfrage ([`crate::ki::auswerten`]); gerechnet wird nur hier.

pub mod abfrage;
pub mod ansichten;
pub mod buchungen;
pub mod drill; // Schritt 10 · B2a: Ebene für Ebene durchsehen
pub mod erklaeren; // Schritt 10 · B2a: Belege und Text zu „Erklären lassen“
pub mod export; // Schritt 8 · S: CSV aus dem Kern
pub mod nicht_im_plan; // Schritt 8 · S: Buchungsfilter „ohne Planposten“
pub mod rechnen;
pub mod start;
pub mod stichworte;

pub use abfrage::{Abfrage, Darstellung, Gruppe, Kennzahl};
pub use ansichten::{AuswertungSeite, FertigeAnsicht, seite};
pub use buchungen::{AuswertungBuchungen, buchungen};
pub use drill::{DrillAnfrage, DrillErgebnis, drill};
pub use rechnen::{AuswertungErgebnis, HINWEIS_SCHLUESSEL, rechnen};
pub use stichworte::{Erkannt, erkennen};
