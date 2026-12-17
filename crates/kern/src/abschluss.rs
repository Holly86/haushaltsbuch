//! P2 · Monatsabschluss: je Konto Anfangssaldo + Bewegungen = Endsaldo, belegt durch Auszug;
//! geführter Abschluss, Nachträge als nachvollziehbare Differenz. Siehe docs/PLAN-SCHRITT-2.md.
//!
//! Aufbau:
//! - [`stand`]: die Rechenstelle – Anfang, Eingänge, Ausgänge, Ende je Konto und Monat,
//!   Vergleich mit dem Nachweis (Kontoauszug oder gezählter Bestand), Status.
//! - [`punkte`]: offene Punkte eines Monats, getrennt nach Art.
//! - [`sperre`]: abschließen, wieder öffnen, Nachträge, Kontrollbuchung, Bestand zählen,
//!   Prüffunktionen für andere Programmteile ([`ist_abgeschlossen`], [`buchen_pruefen`]).
//! - [`aufgaben`]: „November abschließen“ und Hinweise auf späte Nachträge in „Zu erledigen“.
//! - [`ansicht`]: die fertige Seite Geld › Monatsabschluss.
//!
//! Nachweise in ihrer Rangfolge: Kontoauszug (oder gezählter Bestand bei Bargeld) vor dem Abgleich
//! mit der Banking-App ([`QUELLE_BANKING_APP`], Schritt 10 · B2b). Beide belegen einen Monat; der
//! Abgleich ist als „laut Banking-App“ gekennzeichnet, und ein widersprechender Kontoauszug gewinnt.
//!
//! Grundregeln (Annahmen stehen in docs/ENTSCHEIDUNGEN.md):
//! - Abgeschlossen wird der ganze Haushalt Monat für Monat der Reihe nach. Ein abgeschlossener
//!   Monat sperrt alle Buchungen seiner Konten bis zum Monatsende.
//! - Eine Differenz zum Nachweis verhindert den Abschluss (Abnahmefall 17). Fehlt ein Nachweis,
//!   geht der Abschluss nur mit ausdrücklicher Bestätigung; das Konto gilt dann als „ohne Nachweis“.
//! - Was nach dem Abschluss im Monat dazukommt, ist ein Nachtrag: Der Stand beim Abschluss bleibt
//!   gespeichert, die Änderung erscheint als begründete (oder noch unbegründete) Differenz.

pub mod ansicht;
pub mod aufgaben;
pub mod punkte;
pub mod sperre;
pub mod stand;

pub use ansicht::{AbschlussAnsicht, ansicht};
pub use aufgaben::{aufgabe_beantwortet, aufgaben_aktualisieren};
pub use sperre::{
    NachtragEingabe, abschliessen, begruenden, beleg_nicht_noetig, beleg_verknuepfen,
    bestand_zaehlen, buchen_pruefen, ist_abgeschlossen, kontrollbuchung, nach_dem_buchen,
    nachtrag_erfassen, verlauf, wieder_oeffnen,
};
pub use stand::{KontoMonat, Status, konten_im_monat};

/// Text der Kontrollbuchung, die eine Differenz zum Nachweis ausgleicht.
pub const KONTROLLBUCHUNG_TEXT: &str = "Kontrollbuchung Monatsabschluss";
/// Quelle eines Nachweises, der aus einem gezählten Bestand stammt (Bargeld).
pub const QUELLE_GEZAEHLT: &str = "gezählt";
/// Quelle eines Nachweises aus einem Abgleich mit der Banking-App (Schritt 10 · C). Schwächer als
/// ein Kontoauszug: Bei gleichem Tag zählt der Kontoauszug, und reicht ein Kontoauszug bis zu
/// einem abweichenden Abgleich, gilt der Auszug.
pub const QUELLE_BANKING_APP: &str = "laut Banking-App";
/// Art der Aufgabe „November abschließen“.
pub const ART_MONAT: &str = "abschluss.monat";
/// Art der Aufgabe „Nachtrag im abgeschlossenen Monat prüfen“.
pub const ART_NACHTRAG: &str = "abschluss.nachtrag";

pub(crate) const EINSTELLUNG_BELEG_AB: &str = "abschluss.beleg_ab_cent";
pub(crate) const EINSTELLUNG_ERINNERN: &str = "abschluss.erinnern_nach_tagen";

/// Zahl aus einer Einstellung; ungültige Werte gelten als Standard.
pub(crate) fn zahl_einstellung(h: &crate::Haushalt, schluessel: &str) -> crate::Ergebnis<i64> {
    let standard = crate::einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(0);
    Ok(crate::einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|z| *z >= 0)
        .unwrap_or(standard))
}

/// Liest „2026-11“ aus der Oberfläche.
pub fn monat_lesen(text: &str) -> crate::Ergebnis<crate::plan::kalender::Monat> {
    crate::plan::kalender::Monat::lesen(text)
        .ok_or_else(|| crate::Fehler::Ungueltig(format!("„{text}“ ist kein Monat.")))
}
