//! Die Buchungen hinter einem Wert (Klick auf Segment, Balken oder Punkt).
//! Gerechnet wird mit derselben Zuordnung wie das Ergebnis – darum passen Liste und Wert zusammen.

use super::abfrage::Abfrage;
use super::rechnen::{self, Eintrag, Wert};
use crate::datum::{self, Tag};
use crate::kategorien::liste::{BuchungZeile, KategoriePille, betrag_mit_vorzeichen};
use crate::{Ergebnis, Fehler, Haushalt};
use serde::Serialize;
use std::collections::HashMap;

/// So viele Buchungen zeigt der Dialog höchstens (die Summe gilt immer für alle).
pub const HOECHSTENS: usize = 300;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AuswertungBuchungen {
    pub titel: String,
    pub untertitel: String,
    /// Der Wert, um den es geht (mit Rechenweg).
    pub wert: Wert,
    pub zeilen: Vec<BuchungZeile>,
    /// „Gezeigt werden die ersten 300 von 412 Buchungen.“
    pub hinweis: Option<String>,
}

fn passt(e: &Eintrag, spalte: &str, reihe: &str) -> bool {
    let spalte_passt =
        spalte.is_empty() || e.spalte == spalte || e.unter.as_deref() == Some(spalte);
    let reihe_passt = reihe.is_empty() || e.reihe == reihe;
    spalte_passt && reihe_passt
}

/// Buchungen zu einem Wert: `spalte` ist der Schlüssel der Spalte oder Unterzeile, `reihe` der
/// Schlüssel der Reihe („“ = alle Reihen).
pub fn buchungen(
    h: &Haushalt,
    heute: Tag,
    abfrage: &Abfrage,
    spalte: &str,
    reihe: &str,
) -> Ergebnis<AuswertungBuchungen> {
    let (ergebnis, eintraege) = rechnen::berechnen(h, heute, abfrage)?;
    if !ergebnis.buchungen_moeglich {
        return Err(Fehler::Ungueltig(
            "Ein Kontostand hat keine einzelnen Buchungen. Der Rechenweg zeigt, woraus er besteht."
                .into(),
        ));
    }
    // Den Wert aus dem Ergebnis holen – derselbe Text wie im Diagramm.
    let spalte_nr = ergebnis.spalten.iter().position(|s| s.schluessel == spalte);
    let unter = ergebnis
        .spalten
        .iter()
        .flat_map(|s| s.unter.iter())
        .find(|u| u.schluessel == spalte);
    let wert = match (spalte_nr, unter) {
        (_, Some(u)) => u.wert.clone(),
        (Some(i), None) => ergebnis
            .reihen
            .iter()
            .find(|r| r.schluessel == reihe || (reihe.is_empty() && ergebnis.reihen.len() == 1))
            .and_then(|r| r.werte[i].clone())
            .ok_or_else(|| {
                Fehler::Ungueltig("Diesen Wert gibt es in der Auswertung nicht.".into())
            })?,
        (None, None) => {
            return Err(Fehler::Ungueltig(
                "Diesen Wert gibt es in der Auswertung nicht (mehr).".into(),
            ));
        }
    };
    let reihe = if ergebnis.reihen.len() == 1 {
        ""
    } else {
        reihe
    };
    let mut treffer: Vec<&Eintrag> = eintraege
        .iter()
        .filter(|e| passt(e, spalte, reihe))
        .collect();
    treffer.sort_by(|a, b| b.datum.cmp(&a.datum).then(b.umsatz_id.cmp(&a.umsatz_id)));
    let gesamt = treffer.len();
    treffer.truncate(HOECHSTENS);

    let zeilen = zeilen_aus(h, &treffer)?;
    Ok(AuswertungBuchungen {
        titel: wert.kennzahl.titel.clone(),
        untertitel: format!("{} · {}", ergebnis.titel, wert.anzahl_text),
        wert,
        zeilen,
        hinweis: (gesamt > HOECHSTENS).then(|| {
            format!("Gezeigt werden die neuesten {HOECHSTENS} von {gesamt} Buchungen; der Wert gilt für alle.")
        }),
    })
}

/// Die Zeilen der Buchungsliste zu gezählten Posten (bei aufgeteilten Umsätzen nur der Teil).
pub(super) fn zeilen_aus(h: &Haushalt, treffer: &[&Eintrag]) -> Ergebnis<Vec<BuchungZeile>> {
    let ids: Vec<i64> = treffer.iter().map(|e| e.umsatz_id).collect();
    let umsaetze: HashMap<i64, crate::kategorien::Umsatz> =
        crate::kategorien::umsaetze_mit_ids(h, &ids)?
            .into_iter()
            .map(|u| (u.id, u))
            .collect();
    let ctx = rechnen::Kontext::laden(h)?;
    let mut zeilen = Vec::new();
    for e in treffer {
        let Some(u) = umsaetze.get(&e.umsatz_id) else {
            continue;
        };
        let kategorie = e
            .kategorie_id
            .and_then(|k| ctx.kategorien.iter().find(|x| x.id == k))
            .map(|k| k.pfad.clone());
        zeilen.push(BuchungZeile {
            id: u.id,
            datum: datum::anzeigen(e.datum),
            name: if u.gegenpartei.trim().is_empty() {
                "ohne Gegenpartei".into()
            } else {
                u.gegenpartei.trim().to_string()
            },
            zweck: u.zweck.clone(),
            kategorie: KategoriePille {
                art: if kategorie.is_some() {
                    "normal"
                } else {
                    "ohne"
                }
                .into(),
                text: kategorie.unwrap_or_else(|| "ohne Kategorie".into()),
            },
            konto: ctx
                .konto(u.konto_id)
                .map(|k| k.name.clone())
                .unwrap_or_default(),
            stufe: u.stufe.clone(),
            // Bei aufgeteilten Umsätzen zählt nur der passende Teil.
            betrag: betrag_mit_vorzeichen(e.betrag),
            eingang: e.betrag > crate::Cent::NULL,
        });
    }
    Ok(zeilen)
}
