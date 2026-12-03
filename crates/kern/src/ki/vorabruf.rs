//! Schritt 7 · Review 3: Befehle, die die KI fragen, ohne den Haushalt dabei zu sperren.
//!
//! Viele Stellen fragen die KI mitten in einem Ablauf (Auswertungs-Frage, Erklären, Szenario,
//! Dokumentart im Eingang, Belege, Zählerfoto, Marktkondition, Vorschlag ergänzen, Verbindungstest,
//! „Offenes vorbereiten“). Früher wartete [`super::protokoll::ausfuehren`] dabei mit dem Haushalt in
//! der Hand – mit einem lokalen Modell minutenlang, und alle anderen Seiten blieben leer.
//!
//! Der Vorabruf führt denselben Ablauf in **Durchgängen** aus, jeder kurz mit dem Haushalt:
//! 1. Durchgang in einem Schritt (Sicherungspunkt): Jede Frage an die KI wird nur vorgemerkt
//!    (der Ablauf macht weiter, als wäre die KI gerade nicht erreichbar).
//! 2. Wurde etwas vorgemerkt, wird der Durchgang zurückgenommen; die Fragen gehen **ohne Sperre**
//!    hinaus (Fortschritt mit Wartezeit, „Abbrechen“ wirkt sofort), jede Antwort wird kurz mit dem
//!    Haushalt ins Protokoll geschrieben.
//! 3. Nächster Durchgang: Die Antworten liegen bereit, der Ablauf nimmt sie wie gewohnt. Braucht er
//!    darauf noch eine Frage (z. B. eine Nachfrage), wiederholt sich das – höchstens
//!    [`HOECHSTENS_RUNDEN`] Mal. Ein Durchgang ohne neue Frage gilt (Schritt wird übernommen).
//!
//! Zwischen den Durchgängen können andere Befehle lesen und ändern; der letzte Durchgang rechnet
//! deshalb auf dem dann gültigen Stand. Ohne KI ist es genau ein Durchgang.

use super::protokoll::{self, ABGEBROCHEN, Ausgang, Sammlung};
use crate::datum::Tag;
use crate::hintergrund::{Fortschritt, Stand, Zugriff};
use crate::{Ergebnis, Haushalt};
use std::collections::HashMap;

/// Höchstens so viele Runden „fragen → neu durchgehen“; danach wird nicht weiter gefragt.
pub const HOECHSTENS_RUNDEN: usize = 4;

const ZU_VIELE: &str =
    "Die KI wurde für diesen Schritt schon mehrmals gefragt; der Rest bleibt als Rückfrage.";

fn stand(titel: &str, nr: usize, gesamt: usize) -> Stand {
    Stand {
        titel: titel.to_string(),
        schritt: if gesamt > 1 {
            format!("Frage {nr} von {gesamt}")
        } else {
            "Eine Frage an die KI".to_string()
        },
        erledigt: (nr - 1) as u32,
        gesamt: if gesamt > 1 { gesamt as u32 } else { 0 },
        wartet_auf_ki: true,
    }
}

/// Führt `lauf` so aus, dass auf die KI nur ohne den Haushalt gewartet wird (siehe Modul).
/// `lauf` kann mehrmals laufen; nur der letzte Durchgang bleibt. Ein Fehler von `lauf` (ohne
/// offene Frage) nimmt den Durchgang zurück und kommt unverändert zurück.
pub fn ausfuehren<T>(
    z: &impl Zugriff,
    f: &impl Fortschritt,
    heute: Tag,
    titel: &str,
    lauf: impl Fn(&Haushalt) -> Ergebnis<T>,
) -> Ergebnis<T> {
    let mut beantwortet: HashMap<String, Ausgang> = HashMap::new();
    let mut nicht_senden: Option<String> = None;
    let mut runde = 0;
    loop {
        if runde >= HOECHSTENS_RUNDEN && nicht_senden.is_none() {
            nicht_senden = Some(ZU_VIELE.into());
        }
        runde += 1;
        let sammlung = Sammlung {
            beantwortet: beantwortet.clone(),
            offen: Vec::new(),
            nicht_senden: nicht_senden.clone(),
        };
        let (fertig, offen) = z.mit(|h| {
            let schritt = h.schritt()?;
            let (ergebnis, s) = protokoll::mit_sammlung(sammlung, || lauf(h));
            if s.offen.is_empty() {
                return Ok(match ergebnis {
                    Ok(wert) => {
                        schritt.commit()?;
                        (Some(Ok(wert)), Vec::new())
                    }
                    // Der Schritt wird beim Verlassen zurückgenommen.
                    Err(fehler) => (Some(Err(fehler)), Vec::new()),
                });
            }
            schritt.rollback()?;
            Ok((None, s.offen))
        })?;
        if let Some(ergebnis) = fertig {
            return ergebnis;
        }
        // Ohne Sperre fragen – eine Frage nach der anderen.
        let gesamt = offen.len();
        for (i, s) in offen.into_iter().enumerate() {
            if f.abgebrochen() {
                nicht_senden = Some(ABGEBROCHEN.into());
                break;
            }
            f.melden(&stand(titel, i + 1, gesamt));
            match s.fragen_abbrechbar(|| f.abgebrochen()) {
                Some(antwort) => {
                    let ausgang = z.mit(|h| protokoll::abschliessen(h, heute, &s, antwort))?;
                    beantwortet.insert(s.kennung().to_string(), ausgang);
                }
                None => {
                    z.mit(|h| protokoll::abgebrochen_vermerken(h, heute, &s))?;
                    nicht_senden = Some(ABGEBROCHEN.into());
                    break;
                }
            }
        }
        f.melden(&Stand {
            titel: titel.to_string(),
            schritt: "Antwort wird übernommen …".into(),
            ..Default::default()
        });
    }
}
