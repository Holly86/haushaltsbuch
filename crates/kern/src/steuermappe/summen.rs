//! Die einzige Rechenstelle der Steuermappe: Summen je Formularposition mit Rechenweg und die
//! Erfassungsliste für WISO (S2 baut daraus das Übergabepaket).
//!
//! Gezählt wird nur, was im Fall als zählender Betrag steht. Fehlt er (z. B. die Arbeitskosten
//! einer Handwerkerrechnung), zählt der Fall nicht mit, und die Summe heißt „vorläufig“.
//! **Keine berechnete Steuer und keine Erstattung**: Die Summen sind die Beträge, die in die
//! jeweilige Stelle in WISO gehören.

use super::{Fall, arten, belege, faelle, person_name, pruefen, zahlung_von};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;

/// Kennzahl-Name der Summe einer Position, z. B. `steuermappe:1:2026:handwerker`.
pub fn schluessel(person_id: i64, jahr: i32, art: &str) -> String {
    format!("steuermappe:{person_id}:{jahr}:{art}")
}

/// Summe einer Formularposition.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PositionSumme {
    pub art: &'static arten::Art,
    /// Titel = Position, Untertitel = Formular; Rechenweg = die gezählten Fälle.
    pub kennzahl: Kennzahl,
    pub faelle: Vec<i64>,
    /// Fälle ohne zählenden Betrag (nicht mitgezählt).
    pub ohne_betrag: usize,
}

impl PositionSumme {
    pub fn vorlaeufig(&self) -> bool {
        self.ohne_betrag > 0
    }
}

/// T4: Anzeige für einen fehlenden zählenden Betrag. Die Oberfläche zeigt den Text („fehlt“);
/// gerechnet wird damit nichts (0 Cent, der Fall zählt nicht mit, die Summe heißt „vorläufig“).
pub fn betrag_fehlt() -> BetragAnzeige {
    BetragAnzeige {
        cent: 0,
        text: "fehlt".into(),
        negativ: false,
    }
}

/// Text eines Falls im Rechenweg: „24.11.2026 · Elektro Beispiel GmbH · Arbeitskosten von 480,00 €“.
pub fn posten_text(f: &Fall) -> String {
    let mut teile = Vec::new();
    if let Some(d) = f.datum {
        teile.push(datum::anzeigen(d));
    }
    teile.push(f.titel());
    if f.art().nur_arbeitskosten
        && let Some(r) = f.rechnung
    {
        teile.push(format!("Arbeitskosten von {}", r.anzeigen()));
    } else if let Some(r) = f.rechnung
        && Some(r) != f.betrag
    {
        teile.push(format!("zählender Teil von {}", r.anzeigen()));
    }
    teile.join(" · ")
}

/// Summen je Formularposition, in der Reihenfolge der Arten. Nur Positionen mit Fällen.
pub fn summen(h: &Haushalt, person_id: i64, jahr: i32) -> Ergebnis<Vec<PositionSumme>> {
    let alle = faelle(h, person_id, jahr)?;
    let mut liste = Vec::new();
    for art in arten::ARTEN {
        let eigene: Vec<&Fall> = alle
            .iter()
            .filter(|f| f.art().kennung == art.kennung)
            .collect();
        if eigene.is_empty() {
            continue;
        }
        let mut summe = Cent::NULL;
        let mut rechenweg = Vec::new();
        let mut ohne_betrag = 0;
        for f in &eigene {
            match f.betrag {
                Some(b) => {
                    summe += b;
                    rechenweg.push(RechenZeile {
                        text: posten_text(f),
                        betrag: b.into(),
                    });
                }
                None => {
                    ohne_betrag += 1;
                    // T4: Die Lücke steht sichtbar im Rechenweg – als „fehlt“, nicht als 0,00 €.
                    rechenweg.push(RechenZeile {
                        text: format!("{} – nicht mitgezählt", posten_text(f)),
                        betrag: betrag_fehlt(),
                    });
                }
            }
        }
        // T4: Zählt kein einziger Fall, gibt es keine Summe: „fehlt“ statt „0,00 €“.
        let betrag = if ohne_betrag == eigene.len() {
            betrag_fehlt()
        } else {
            summe.into()
        };
        let mut untertitel = art.formular.to_string();
        if ohne_betrag > 0 {
            untertitel.push_str(&format!(
                " · vorläufig: {} ohne Betrag nicht mitgezählt",
                if ohne_betrag == 1 {
                    "1 Fall".to_string()
                } else {
                    format!("{ohne_betrag} Fälle")
                }
            ));
        }
        liste.push(PositionSumme {
            art,
            kennzahl: Kennzahl {
                schluessel: schluessel(person_id, jahr, art.kennung),
                titel: art.position.to_string(),
                betrag,
                rechenweg,
                untertitel: Some(untertitel),
            },
            faelle: eigene.iter().map(|f| f.id).collect(),
            ohne_betrag,
        });
    }
    Ok(liste)
}

// ───────────────────────── Erfassungsliste ─────────────────────────

/// Ein Fall in der Erfassungsliste.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Einzelposten {
    pub fall_id: i64,
    /// ISO-Datum („2026-11-24“) oder `None`, wenn es fehlt.
    pub datum: Option<String>,
    /// „24.11.2026“ oder „Datum fehlt“.
    pub datum_anzeige: String,
    /// „Elektro Beispiel GmbH · Austausch Sicherungskasten“
    pub text: String,
    /// Zählender Betrag in Cent; `None` = fehlt (nicht mitgezählt).
    pub betrag_cent: Option<i64>,
    pub betrag: Option<BetragAnzeige>,
    /// Ganzer Rechnungsbetrag, wenn nur ein Teil zählt.
    pub rechnung_cent: Option<i64>,
    /// Dokumente im Eingang (Kennungen aus `dokument`).
    pub beleg_ids: Vec<i64>,
    /// Beleg liegt auf Papier vor.
    pub beleg_papier: bool,
    /// Zugeordnete Buchung, falls bezahlt per Bank.
    pub umsatz_id: Option<i64>,
    /// Was an diesem Posten noch fehlt, in Sätzen.
    pub offen: Vec<String>,
}

/// Eine Formularposition mit Summe und Einzelposten.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ErfassungsPosition {
    /// Kennung der Art, z. B. `handwerker`.
    pub art: String,
    /// „Anlage Haushaltsnahe Aufwendungen“
    pub formular: String,
    /// „Handwerkerleistungen (nur Arbeitskosten)“
    pub position: String,
    /// Summe der zählenden Beträge in Cent.
    pub summe_cent: i64,
    pub summe: BetragAnzeige,
    /// Mindestens ein Posten ohne Betrag – die Summe ist noch nicht endgültig.
    pub vorlaeufig: bool,
    pub einzelposten: Vec<Einzelposten>,
}

/// Erfassungsliste einer Person für ein Jahr: je Formularposition Summe und Einzelposten, dazu
/// offene Fragen. Grundlage für das WISO-Paket (S2). Keine berechnete Steuer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Erfassungsliste {
    pub person_id: i64,
    pub person: String,
    pub jahr: i32,
    pub positionen: Vec<ErfassungsPosition>,
    /// Alles, was noch fehlt (Prüfliste, nur „Angabe fehlt“), als ganze Sätze.
    pub offene_fragen: Vec<String>,
    /// Hinweise ohne Entscheidung (bar bezahlt, anderes Zahlungsjahr, Bescheinigung kommt noch).
    pub hinweise: Vec<String>,
    /// Keine offenen Fragen.
    pub vollstaendig: bool,
}

/// Erfassungsliste für S2/Übergabe an WISO. Stichtag für die Prüfliste ist der 31.12. des Jahres
/// danach – so gelten erwartete Bescheinigungen des Jahres als fehlend, nicht als „kommt noch“.
pub fn erfassungsliste(h: &Haushalt, person_id: i64, jahr: i32) -> Ergebnis<Erfassungsliste> {
    let stichtag: Tag = datum::lesen(&format!("{}-12-31", jahr + 1)).expect("gültiges Jahr");
    erfassungsliste_am(h, person_id, jahr, stichtag)
}

/// Wie [`erfassungsliste`], aber mit Stand `heute` für die Prüfliste.
pub fn erfassungsliste_am(
    h: &Haushalt,
    person_id: i64,
    jahr: i32,
    heute: Tag,
) -> Ergebnis<Erfassungsliste> {
    let person = person_name(h, person_id)?;
    let alle = faelle(h, person_id, jahr)?;
    let pruefliste = pruefen::pruefliste(h, person_id, jahr, heute)?;
    let mut positionen = Vec::new();
    for s in summen(h, person_id, jahr)? {
        let mut einzelposten = Vec::new();
        for id in &s.faelle {
            let Some(f) = alle.iter().find(|f| f.id == *id) else {
                continue;
            };
            let mut text = f.titel();
            if !f.beschreibung.trim().is_empty() && f.beschreibung != text {
                text = format!("{text} · {}", f.beschreibung);
            }
            einzelposten.push(Einzelposten {
                fall_id: f.id,
                datum: f.datum.map(datum::iso),
                datum_anzeige: f
                    .datum
                    .map(datum::anzeigen)
                    .unwrap_or_else(|| "Datum fehlt".into()),
                text,
                betrag_cent: f.betrag.map(Cent::als_cent),
                betrag: f.betrag.map(Into::into),
                rechnung_cent: f.rechnung.map(Cent::als_cent),
                beleg_ids: belege(h, f.id)?.iter().map(|b| b.dokument_id).collect(),
                beleg_papier: f.beleg_papier,
                umsatz_id: zahlung_von(h, f)?.map(|z| z.umsatz_id),
                offen: pruefliste
                    .iter()
                    .filter(|p| p.fall_id == Some(f.id) && p.ton == "achtung")
                    .map(|p| p.text.clone())
                    .collect(),
            });
        }
        positionen.push(ErfassungsPosition {
            art: s.art.kennung.into(),
            formular: s.art.formular.into(),
            position: s.art.position.into(),
            summe_cent: s.kennzahl.betrag.cent,
            vorlaeufig: s.vorlaeufig(),
            summe: s.kennzahl.betrag,
            einzelposten,
        });
    }
    let offene_fragen: Vec<String> = pruefliste
        .iter()
        .filter(|p| p.ton == "achtung")
        .map(|p| p.text.clone())
        .collect();
    let hinweise = pruefliste
        .iter()
        .filter(|p| p.ton != "achtung")
        .map(|p| p.text.clone())
        .collect();
    Ok(Erfassungsliste {
        person_id,
        person,
        jahr,
        vollstaendig: offene_fragen.is_empty(),
        positionen,
        offene_fragen,
        hinweise,
    })
}
