//! Vorschau-Daten von T4 · Fremdwährung und Kurse.
//!
//! Der Beispielhaushalt führt nur Euro-Konten – seine festgeschriebenen Summen (8.111,20 €)
//! sollen sich nicht ändern. Damit die Vorschau im Browser trotzdem ein Konto in US-Dollar mit
//! Kurs zeigen kann (Adresse `&fremdwaehrung=mit|ohne|alt`), entsteht es hier in einem Schritt,
//! der danach verworfen wird. Alle Zahlen und Texte kommen so weiter aus dem Kern; die Kurse
//! sind erfunden.

use crate::datum::Tag;
use crate::erfassen::{self, KontoEingabe};
use crate::kurse::{self, KursEingabe};
use crate::{Ergebnis, Haushalt, ansicht};
use serde_json::{Map, Value, json};
use time::Duration;

fn zustand(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    Ok(json!({
        "start": ansicht::start(h, heute)?,
        "konten": ansicht::konten(h, heute)?,
        "kurse": kurse::ansicht(h, heute)?,
    }))
}

fn kurs(h: &Haushalt, heute: Tag, tag: Tag, zahl: &str, richtung: &str) -> Ergebnis<String> {
    kurse::eintragen(
        h,
        heute,
        &KursEingabe {
            waehrung: "USD".into(),
            tag: crate::datum::iso(tag),
            kurs: zahl.into(),
            richtung: richtung.into(),
            quelle: "EZB-Referenzkurs".into(),
        },
    )
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    // Der Beispielhaushalt selbst: keine Konten in Fremdwährung.
    m.insert(
        "kurse_ansicht".into(),
        serde_json::to_value(kurse::ansicht(h, heute)?)?,
    );

    let schritt = h.schritt()?;
    erfassen::konto_speichern(
        h,
        None,
        &KontoEingabe {
            name: "Reisekonto US-Dollar".into(),
            bank: "Beispielbank".into(),
            iban: String::new(),
            kartennummer: String::new(),
            bild: String::new(),
            art: "giro".into(),
            besitzer: "gemeinsam".into(),
            waehrung: "USD".into(),
            zugang: "von_hand".into(),
            anfangsdatum: "01.11.2026".into(),
            anfangssaldo: "250,00".into(),
            haushaltskonto: false,
        },
        true,
        heute,
    )?;
    let mut fremd = Map::new();
    fremd.insert("ohne".into(), zustand(h, heute)?);
    kurs(
        h,
        heute,
        heute - Duration::days(20),
        "0,9150",
        "euro_je_einheit",
    )?;
    fremd.insert("alt".into(), zustand(h, heute)?);
    kurs(
        h,
        heute,
        heute - Duration::days(3),
        "1,0870",
        "einheiten_je_euro",
    )?;
    fremd.insert("mit".into(), zustand(h, heute)?);
    // „Kurs eintragen“ in der Vorschau: Es erscheint ein Kurs von heute.
    let text = kurs(h, heute, heute, "0,9250", "euro_je_einheit")?;
    fremd.insert("neu".into(), zustand(h, heute)?);
    fremd.insert("neu_text".into(), json!(text));
    schritt.rollback()?;
    m.insert("kurse_fremd".into(), Value::Object(fremd));
    Ok(m)
}
