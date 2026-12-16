//! Vorschau-Daten von Schritt 10 · I: die Kachel „Aufgefallen“ auf dem Start.
//! Gelesen in app/src/vorschau/analyse.ts.
//!
//! Die Vorschau hat keinen Kern und keine KI. Darum liegen hier fertige Ansichten: vor dem Lauf,
//! nach dem Lauf ohne KI und – nachgespielt mit einer Attrappe, die wie ein lokales Modell
//! antwortet (Denk-Text, Satz davor, Codeblock) – nach dem Lauf mit KI. Dazu die gerechneten
//! Auswertungen hinter „Ansehen →“ und den Themen.
//!
//! - Der gewöhnliche Beispielhaushalt zeigt, was dort wirklich auffällt (eine Frist).
//! - `&szenario=aufgefallen` (`beispiel::analyse::szenario`) zeigt Trend, Ausreißer, ungewöhnliche
//!   Buchung, Nachzahlung und Frist: zuerst läuft die Analyse kurz, dann stehen die Texte der KI
//!   da. `&aufgefallen=laeuft` bleibt im Lauf stehen, `&aufgefallen=ohne` zeigt die festen Texte.

use crate::analyse::{self, AufgefallenAnsicht, Fund, suchen};
use crate::auswertung::abfrage::Abfrage;
use crate::datum::Tag;
use crate::hintergrund::{Direkt, Still};
use crate::ki::{self, Anbieter, Anfrage, Rohantwort};
use crate::{Ergebnis, Haushalt, auswertung, erfassen};
use serde_json::{Map, Value, json};
use std::rc::Rc;

fn mit_kopie<T>(name: &str, tun: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-analyse-{name}-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("kopie.hhb"))?;
        tun(&h)
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

fn zahl<'a>(f: &'a Fund, name: &str) -> &'a str {
    f.zahlen
        .iter()
        .find(|z| z.name == name)
        .map(|z| z.wert.as_str())
        .unwrap_or_default()
}

/// Antwortet wie ein lokales Modell auf die Funde des Szenarios: ordnet, formuliert mit den
/// Zahlen der Zeilen, fasst die beiden Funde zum Haushalt zusammen und schlägt Themen vor.
struct Nachgespielt {
    funde: Vec<Fund>,
}

impl Anbieter for Nachgespielt {
    fn fragen(&self, _a: &Anfrage) -> Result<Rohantwort, String> {
        let nr = |anfang: &str| {
            self.funde
                .iter()
                .position(|f| f.schluessel.starts_with(anfang))
                .map(|i| (format!("f{}", i + 1), &self.funde[i]))
        };
        let mut reihenfolge = Vec::new();
        let mut texte = Vec::new();
        let mut zusammen = Vec::new();
        if let Some((k, f)) = nr("prognose.energie:") {
            reihenfolge.push(k.clone());
            texte.push(json!({"fund": k, "titel": "Strom: Nachzahlung zeichnet sich ab",
                "text": format!("Bei gleichem Verbrauch ist zur Abrechnung am {} mit einer Nachzahlung von etwa {} zu rechnen – voraussichtlich zwischen {} und {}.",
                    zahl(f, "Abrechnung am"), zahl(f, "voraussichtliche Nachzahlung"), zahl(f, "mindestens"), zahl(f, "höchstens"))}));
        }
        if let Some((k, f)) = nr("frist:") {
            reihenfolge.push(k.clone());
            texte.push(json!({"fund": k, "titel": "Kopfhörer: Rückgabe endet bald",
                "text": format!("Die Kopfhörer lassen sich noch bis zum {} zurückgeben.", zahl(f, "Frist"))}));
        }
        if let Some((k, f)) = nr("trend:mobilitaet") {
            reihenfolge.push(k.clone());
            texte.push(json!({"fund": k, "titel": "Mobilität wird von Monat zu Monat teurer",
                "text": format!("Die Ausgaben für Mobilität sind {} Monate in Folge gestiegen, zuletzt auf {} im Oktober 2026.",
                    zahl(f, "Monate in Folge"), zahl(f, "Oktober 2026"))}));
        }
        if let (Some((km, fm)), Some((kb, fb))) =
            (nr("ausreisser.monat:haushalt"), nr("ausreisser.buchung:"))
        {
            reihenfolge.push(km.clone());
            reihenfolge.push(kb.clone());
            zusammen.push(json!({"funde": [km, kb], "titel": "Haushalt: zwei größere Anschaffungen",
                "text": format!("Im Oktober 2026 lag der Bereich Haushalt bei {} statt der üblichen {}. Am {} kam eine Buchung über {} dazu.",
                    zahl(fm, "Oktober 2026"), zahl(fm, "üblich"), zahl(fb, "am"), zahl(fb, "Buchung"))}));
        }
        let antwort = json!({
            "reihenfolge": reihenfolge,
            "texte": texte,
            "zusammen": zusammen,
            "themen": [
                {"frage": "Wie haben sich die Tankkosten entwickelt?", "kennzahl": "ausgaben", "gruppe": "monat", "zeitraum": "letzte_12_monate", "kategorien": ["mobilitaet.tanken"]},
                {"frage": "Wofür gibt der Haushalt am meisten aus?", "kennzahl": "ausgaben", "gruppe": "kategorie", "zeitraum": "dieses_jahr", "kategorien": []},
                {"frage": "Was kostet die Energie je Monat?", "kennzahl": "ausgaben", "gruppe": "monat", "zeitraum": "letzte_12_monate", "kategorien": ["energie"]}
            ]
        });
        Ok(Rohantwort {
            inhalt: format!(
                "<think>\nDie Nachzahlung und die Frist zuerst. Ich nehme nur Zahlen aus den Zeilen.\n</think>\nGern, hier ist die Übersicht:\n```json\n{}\n```",
                serde_json::to_string_pretty(&antwort).unwrap_or_default()
            ),
            token_ein: Some(900),
            token_aus: Some(350),
        })
    }
}

fn ki_einschalten(h: &Haushalt) -> Ergebnis<()> {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "deepseek-r1:14b"),
        ("ki.vorlage", "lokal"),
        ("ki.adresse", "http://192.168.178.20:11434/v1"),
    ] {
        ki::einstellung_setzen(h, s, w)?;
    }
    Ok(())
}

/// Die Auswertungen hinter „Ansehen →“ und den Themen, je unter dem Namen ihrer Abfrage.
fn ergebnisse(h: &Haushalt, heute: Tag, ansichten: &[&AufgefallenAnsicht]) -> Ergebnis<Value> {
    let mut alle = Map::new();
    let mut rein = |a: &Abfrage| -> Ergebnis<()> {
        let e = auswertung::rechnen::rechnen(h, heute, a)?;
        let wert = serde_json::to_value(&e)?;
        alle.entry(a.schluessel()).or_insert_with(|| wert.clone());
        alle.entry(e.schluessel.clone()).or_insert(wert);
        Ok(())
    };
    for ansicht in ansichten {
        for f in &ansicht.funde {
            if let Some(a) = &f.sprung.abfrage {
                rein(a)?;
            }
            for n in &f.zusammen {
                if let Some(a) = &n.sprung.abfrage {
                    rein(a)?;
                }
            }
        }
        for t in &ansicht.themen {
            rein(&t.abfrage)?;
        }
    }
    Ok(Value::Object(alle))
}

/// Vor dem Lauf, nach dem Lauf ohne KI und (wenn `mit_ki`) nach dem Lauf mit nachgespielter KI.
fn daten(h: &Haushalt, heute: Tag, mit_ki: bool) -> Ergebnis<Value> {
    let vorher = analyse::ansicht(h, heute)?;
    let ohne_ki = analyse::lauf(&Direkt(h), &Still, heute, false)?;
    let ki_ansicht = if mit_ki {
        ki_einschalten(h)?;
        let attrappe = Rc::new(Nachgespielt {
            funde: suchen::alle(h, heute)?,
        });
        Some(ki::mit_anbieter(attrappe, || {
            analyse::lauf(&Direkt(h), &Still, heute, true)
        })?)
    } else {
        None
    };
    let mut ansichten = vec![&ohne_ki];
    if let Some(a) = &ki_ansicht {
        ansichten.push(a);
    }
    Ok(json!({
        "vorher": vorher,
        "ohne_ki": ohne_ki,
        "mit_ki": ki_ansicht,
        "ergebnisse": ergebnisse(h, heute, &ansichten)?,
    }))
}

/// `&szenario=aufgefallen`: Start, „Zu erledigen“ und die Kachel mit mehreren Arten von Funden.
fn szenario() -> Ergebnis<Value> {
    mit_kopie("szenario", |h| {
        let heute = crate::beispiel::analyse::szenario(h)?;
        let zu_erledigen = erfassen::zu_erledigen(h, heute)?;
        let start = crate::ansicht::start(h, heute)?;
        Ok(json!({
            "start": start,
            "zu_erledigen": zu_erledigen,
            "aufgefallen": daten(h, heute, true)?,
        }))
    })
}

pub(super) fn eintraege(_h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut alle = Map::new();
    // Auf einer Kopie: Der Lauf schreibt Funde in den Haushalt.
    alle.insert(
        "aufgefallen".into(),
        mit_kopie("beispiel", |h| daten(h, heute, false))?,
    );
    alle.insert("szenario_aufgefallen".into(), szenario()?);
    Ok(alle)
}
