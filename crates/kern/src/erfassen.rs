//! AP4 · Von Hand erfassen und verwalten: Buchung, Umbuchung (auch Bargeld abheben), Konto;
//! dazu die Anzeige von „Zu erledigen“ und die Aufgaben, die dieses Modul selbst meldet.
//! Siehe docs/PLAN-SCHRITT-1.md.
//!
//! - [`zu_erledigen`]: fertige Ansicht der offenen Aufgaben, vorher [`aufgaben_aktualisieren`].
//! - [`buchung_erfassen`], [`umbuchung_erfassen`], [`neu_ansicht`]: der Dialog „+ Neu“.
//! - [`konten_verwaltung`], [`konto_speichern`] …: Einstellungen › Konten und Banken.

pub mod bankzeichen; // Schritt 7 · B
mod buchen;
mod iban;
pub mod karte; // Schritt 7 · B
mod konten;
mod zu_erledigen;

pub use bankzeichen::{Bankzeichen, BankzeichenAnsicht, bankzeichen_ansicht};
pub use buchen::{
    BuchungEingabe, Erfasst, KategorieWahl, KontoWahl, NeuAnsicht, NeuEintrag, UmbuchungEingabe,
    betrag_lesen, buchung_erfassen, neu_ansicht, umbuchung_erfassen,
};
pub use iban::iban_pruefen;
pub use konten::{
    KontenVerwaltung, KontoEingabe, KontoEintrag, Speicherergebnis, Wahl, ZugangWahl,
    konten_verwaltung, konto_anlegen_mit_stand, konto_aufloesen, konto_loeschen, konto_speichern,
    konto_verschieben, konto_wieder_oeffnen, nummer_anzeige,
};
pub use zu_erledigen::{
    ART_AUSZUG_FEHLT, ART_IBAN_FEHLT, AufgabeAnzeige, SOFORT_SICHTBAR, Sprung, ZuErledigenAnsicht,
    anzeige as aufgabe_anzeige, aufgaben_aktualisieren, faellig_text, zu_erledigen,
};

use crate::datei::Quelle;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "erfassen.…").
/// Führt die übrigen Schritte aus. Danach erledigt `aufgaben::beantworten` die Aufgabe.
/// Läuft schon in der Transaktion von `aufgaben::beantworten`: hier keine eigene öffnen.
pub fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &crate::aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    let konto_id = aufgabe
        .bezug
        .as_ref()
        .filter(|b| b.art == "konto")
        .map(|b| b.id);
    match (aufgabe.art.as_str(), antwort, konto_id) {
        (ART_IBAN_FEHLT, Some("von_hand"), Some(id)) => {
            h.conn.execute(
                "UPDATE konto SET zugang = 'von_hand' WHERE id = ?1",
                params![id],
            )?;
            let name = konten::konto_name(h, id)?;
            h.protokollieren(
                Quelle::Hand,
                "konto",
                &format!("Konto „{name}“ wird jetzt von Hand geführt"),
            )?;
        }
        (_, Some(a), _) => {
            let text = aufgabe
                .antworten
                .iter()
                .find(|x| x.kennung == a)
                .map(|x| x.text.as_str())
                .unwrap_or(a);
            h.protokollieren(
                Quelle::Hand,
                "aufgabe",
                &format!("„{}“: {text}", aufgabe.titel),
            )?;
        }
        _ => {}
    }
    Ok(())
}
