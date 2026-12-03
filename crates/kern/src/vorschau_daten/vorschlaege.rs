//! Vorschau-Daten von R3 · Vorschläge aus Buchungen.
//!
//! Für jeden offenen Vorschlag des Beispielhaushalts die vorausgefüllten Formulare (je Antwort
//! „… anlegen …“) und für jede seiner Buchungen die Folgefrage nach dem Zuordnen. Die Vorschau
//! rechnet nichts; sie liest nur diese fertigen Antworten.

use crate::aufgaben;
use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::datum::Tag;
use crate::geld::Cent;
use crate::vorschlaege::{self, erkennen::FundArt};
use crate::{Ergebnis, Haushalt, kategorien};
use serde_json::{Map, Value, json};
use time::macros::date;

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let mut ansichten = Map::new();
    for art in ["vertrag", "planposten", "besitz"] {
        ansichten.insert(
            art.into(),
            serde_json::to_value(vorschlaege::ansicht(h, art, heute)?)?,
        );
    }
    let mut vorlagen = Map::new();
    let mut folgefragen = Map::new();
    for a in aufgaben::offene(h)? {
        if !a.art.starts_with("vorschlaege.") {
            continue;
        }
        for antwort in &a.antworten {
            if let Some(art) = antwort.kennung.strip_prefix("formular:") {
                let vorlage = vorschlaege::vorlage(h, a.id, art, heute)?;
                for b in &vorlage.buchungen {
                    if let Some(f) = vorschlaege::zur_buchung(h, b.umsatz_id)? {
                        folgefragen.insert(b.umsatz_id.to_string(), serde_json::to_value(f)?);
                    }
                }
                vorlagen.insert(format!("{}:{art}", a.id), serde_json::to_value(vorlage)?);
            }
        }
    }
    let (beispiel_ids, beispiel_vorlagen) = beispiele(h, heute)?;
    for (k, v) in beispiel_vorlagen {
        vorlagen.insert(k, v);
    }
    m.insert("vorschlaege_beispiele".into(), beispiel_ids);
    m.insert("vorschlaege_ansichten".into(), Value::Object(ansichten));
    m.insert("vorschlaege_vorlagen".into(), Value::Object(vorlagen));
    m.insert("vorschlaege_folgefragen".into(), Value::Object(folgefragen));
    Ok(m)
}

/// Der Beispielhaushalt hat keinen Kauf für Besitz und keinen ungeplanten regelmäßigen Eingang.
/// Damit die Vorschau auch diese Formulare zeigen kann, entstehen zwei erfundene Fälle in einem
/// Schritt, der danach verworfen wird: ein Waschmaschinenkauf und ein Nebenjob.
fn beispiele(h: &Haushalt, heute: Tag) -> Ergebnis<(Value, Map<String, Value>)> {
    let schritt = h.schritt()?;
    let konto = 1;
    let kauf = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: date!(2026 - 11 - 24),
            betrag: Cent::new(-64_900),
            gegenpartei: "Elektro Brandt GmbH",
            verwendungszweck: "Waschmaschine WM 7 Kartenzahlung",
            stufe: Stufe::Gebucht,
            quelle: "beispiel",
            kategorie: None,
        },
    )?;
    let k = kategorien::id_von(h, "haushalt.haushaltswaren")?;
    kategorien::kategorie_setzen(h, kauf, Some(k), false)?;
    for tag in [date!(2026 - 10 - 15), date!(2026 - 11 - 16)] {
        buchungen::umsatz_erfassen(
            h,
            &NeuerUmsatz {
                konto_id: konto,
                datum: tag,
                betrag: Cent::new(45_000),
                gegenpartei: "Bücherei am Markt",
                verwendungszweck: "Honorar Aushilfe",
                stufe: Stufe::Gebucht,
                quelle: "beispiel",
                kategorie: None,
            },
        )?;
    }
    let mut ids = Map::new();
    let mut vorlagen = Map::new();
    for (f, id) in vorschlaege::aktualisieren(h)? {
        let art = match f.art {
            FundArt::Besitz => "besitz",
            FundArt::Planposten => "planposten",
            FundArt::Umbuchung => "umbuchung",
            FundArt::Vertrag => continue,
        };
        ids.insert(art.into(), json!(id));
        vorlagen.insert(
            format!("{id}:{art}"),
            serde_json::to_value(vorschlaege::vorlage(h, id, art, heute)?)?,
        );
    }
    schritt.rollback()?;
    Ok((Value::Object(ids), vorlagen))
}
