//! Vorschau-Daten von Schritt 7 · A: Auswertungen. Gelesen in app/src/vorschau/auswertung.ts.
//!
//! Die Vorschau hat keinen Rechenkern. Darum liegen hier fertige Ergebnisse für jede fertige
//! Ansicht in jedem Zeitraum der Kopfleiste (dazu je Person für „Dieses Jahr“, je Konto für zwei
//! Ansichten), die
//! Buchungen hinter jedem Wert für „Dieses Jahr“ und „Dieser Monat“, und vorbereitete Antworten
//! auf Beispielfragen – im Stil eines lokalen Modells (Denk-Text, Sätze, Codeblock), vom Kern
//! tolerant gelesen und geprüft.

use crate::auswertung::{self, Abfrage, AuswertungErgebnis};
use crate::datum::Tag;
use crate::ki::auswerten;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

/// Schlüssel einer Frage in der Vorschau – dieselbe Form baut `app/src/vorschau/auswertung.ts`.
fn frage_schluessel(frage: &str) -> String {
    frage
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .trim_end_matches(['?', '!', '.'])
        .trim()
        .to_string()
}

/// Vorbereitete Antworten, wie ein lokales Modell sie schickt (unordentlich, aber mit Abfrage).
const FRAGEN: &[(&str, &str)] = &[
    (
        "Was habe ich dieses Jahr für Tanken ausgegeben, je Monat?",
        "<think>\nGefragt sind Ausgaben für Tanken. Die Kennung steht in KATEGORIEN: mobilitaet.tanken. Zeitraum dieses Jahr, je Monat.\n</think>\n\
         Gern, hier ist die Abfrage:\n```json\n{\"kennzahl\": \"ausgaben\", \"gruppe\": \"monat\", \"zeitraum\": \"dieses_jahr\", \"kategorien\": [\"mobilitaet.tanken\"], \"darstellung\": \"balken\", \"titel\": \"Tanken je Monat\"}\n```",
    ),
    (
        "Wofür geben wir am meisten aus?",
        "{\"kennzahl\": \"Ausgaben\", \"gruppe\": \"nach Kategorie\", \"zeitraum\": \"dieses_jahr\", \"darstellung\": \"Ring\", \"titel\": \"Ausgaben nach Kategorie\",}",
    ),
    (
        "Wie hat sich unser Kontostand entwickelt?",
        "<think>Kontostand im Verlauf, wöchentlich.</think>{\"abfrage\": {\"kennzahl\": \"kontostand\", \"gruppe\": \"woche\", \"zeitraum\": \"dieses_jahr\", \"darstellung\": \"linie\"}, \"titel\": \"Kontostand im Verlauf\"}",
    ),
    (
        "Einnahmen und Ausgaben seit Oktober",
        "Die passende Abfrage lautet: {\"kennzahl\": \"einnahmen_ausgaben\", \"gruppe\": \"monat\", \"zeitraum\": {\"von\": \"01.10.2026\", \"bis\": \"30.11.2026\"}, \"titel\": \"Einnahmen und Ausgaben seit Oktober\"} Ich hoffe, das hilft.",
    ),
    (
        "Bei wem kaufen wir Lebensmittel?",
        "```\n{\"kennzahl\": \"ausgaben\", \"gruppe\": \"gegenpartei\", \"kategorien\": [\"Lebensmittel\"], \"zeitraum\": \"dieses_jahr\", \"darstellung\": \"balken\", \"titel\": \"Lebensmittel nach Gegenpartei\"}\n```",
    ),
];

/// Ein Ergebnis als JSON, dazu (Schritt 8 · S) seine CSV-Datei aus dem Kern im Feld
/// `vorschau_csv` – die Vorschau speichert sie als Download.
fn als_json(e: &AuswertungErgebnis) -> Ergebnis<Value> {
    let mut v = serde_json::to_value(e)?;
    if let Some(o) = v.as_object_mut() {
        o.insert(
            "vorschau_csv".into(),
            serde_json::to_value(auswertung::export::auswertung_datei(e)?)?,
        );
    }
    Ok(v)
}

fn rein(ergebnisse: &mut Map<String, Value>, e: &AuswertungErgebnis) -> Ergebnis<()> {
    if !ergebnisse.contains_key(&e.schluessel) {
        ergebnisse.insert(e.schluessel.clone(), als_json(e)?);
    }
    Ok(())
}

/// Schritt 8 · S: auch unter dem Schlüssel der gefragten Abfrage (z. B. mit „Vorjahr“, das der Kern
/// bei einer zweiten Aufteilung ausschaltet und dazu einen Hinweis gibt).
fn rein_als(
    ergebnisse: &mut Map<String, Value>,
    gefragt: &Abfrage,
    e: &AuswertungErgebnis,
) -> Ergebnis<()> {
    rein(ergebnisse, e)?;
    let k = gefragt.schluessel();
    if !ergebnisse.contains_key(&k) {
        ergebnisse.insert(k, als_json(e)?);
    }
    Ok(())
}

fn buchungen_rein(
    h: &Haushalt,
    heute: Tag,
    buchungen: &mut Map<String, Value>,
    e: &AuswertungErgebnis,
) -> Ergebnis<()> {
    if !e.buchungen_moeglich {
        return Ok(());
    }
    let reihen: Vec<&str> = if e.reihen.len() == 1 {
        vec![""]
    } else {
        e.reihen.iter().map(|r| r.schluessel.as_str()).collect()
    };
    for s in &e.spalten {
        let mut ziele: Vec<&str> = vec![&s.schluessel];
        ziele.extend(s.unter.iter().map(|u| u.schluessel.as_str()));
        for spalte in ziele {
            for reihe in &reihen {
                let schluessel = format!("{}#{spalte}#{reihe}", e.schluessel);
                if buchungen.contains_key(&schluessel) {
                    continue;
                }
                let b = auswertung::buchungen(h, heute, &e.abfrage, spalte, reihe)?;
                if b.zeilen.is_empty() {
                    continue;
                }
                buchungen.insert(schluessel, serde_json::to_value(b)?);
            }
        }
    }
    Ok(())
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut alle = Map::new();
    alle.insert("auswertung".into(), daten(h, heute, true)?);
    alle.insert("szenario_vorjahr".into(), vorjahr(heute)?);
    Ok(alle)
}

/// `&szenario=vorjahr`: dieselbe Seite mit einer Kopie des Beispielhaushalts, die ein erfundenes
/// Jahr davor hat (`beispiel::vorjahr`). Nur „Dieses Jahr“ und „Dieser Monat“, mit und ohne
/// Vorjahr – keine Buchungen hinter den Werten, damit die Datei klein bleibt.
fn vorjahr(heute: Tag) -> Ergebnis<Value> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-vorjahr-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("vorjahr.hhb"))?;
        crate::beispiel::vorjahr::ergaenzen(&h)?;
        // Schritt 10 · B2a: der Drill-down mit elf Monaten und echtem Vorjahr; mit `?ki=1` die
        // nachgespielte Erklärung.
        let auswertung = daten(&h, heute, false)?;
        let mut drill = super::drill::drill_daten(&h, heute, false)?;
        drill["erklaert_ki"] = super::drill::ki_texte(&h, heute)?;
        Ok(json!({ "auswertung": auswertung, "drill": drill }))
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

/// Die Daten der Seite Auswertungen. `voll`: auch je Person, Schlagwort und Konto und die
/// Buchungen hinter den Werten (der gewöhnliche Beispielhaushalt).
fn daten(h: &Haushalt, heute: Tag, voll: bool) -> Ergebnis<Value> {
    let seite = auswertung::seite(h, heute)?;
    let mut ergebnisse = Map::new();
    let mut buchungen = Map::new();
    let mit = |a: &Abfrage, f: &dyn Fn(&mut Abfrage)| {
        let mut b = a.clone();
        f(&mut b);
        b
    };
    for ansicht in &seite.ansichten {
        // Ohne `voll` nur die beiden Zeiträume, für die es auch „mit Vorjahr“ gibt.
        for z in seite
            .zeitraeume
            .iter()
            .filter(|z| voll || ["dieses_jahr", "dieser_monat"].contains(&z.wert.as_str()))
        {
            let a = mit(&ansicht.abfrage, &|b| b.zeitraum = z.wert.clone());
            let e = auswertung::rechnen(h, heute, &a)?;
            if voll && (z.wert == "dieses_jahr" || z.wert == "dieser_monat") {
                buchungen_rein(h, heute, &mut buchungen, &e)?;
            }
            rein(&mut ergebnisse, &e)?;
        }
        for p in seite.personen.iter().filter(|p| voll && !p.wert.is_empty()) {
            let a = mit(&ansicht.abfrage, &|b| {
                b.zeitraum = "dieses_jahr".into();
                b.person = p.wert.clone();
            });
            if let Ok(e) = auswertung::rechnen(h, heute, &a) {
                rein(&mut ergebnisse, &e)?;
            }
        }
        // Schritt 8 · S: „mit Vorjahr“ für „Dieses Jahr“ und „Dieser Monat“.
        for z in ["dieses_jahr", "dieser_monat"] {
            let a = mit(&ansicht.abfrage, &|b| {
                b.zeitraum = z.into();
                b.vorjahr = true;
            });
            let e = auswertung::rechnen(h, heute, &a)?;
            rein_als(&mut ergebnisse, &a, &e)?;
        }
        // Je Schlagwort für zwei Ansichten („Dieses Jahr“) – damit „+ Schlagwort“ etwas zeigt.
        if voll && ["ausgaben_kategorie", "einnahmen_ausgaben"].contains(&ansicht.kennung.as_str())
        {
            for sw in &seite.schlagwoerter {
                let a = mit(&ansicht.abfrage, &|b| {
                    b.zeitraum = "dieses_jahr".into();
                    b.schlagwoerter = vec![sw.wert.clone()];
                });
                let e = auswertung::rechnen(h, heute, &a)?;
                buchungen_rein(h, heute, &mut buchungen, &e)?;
                rein_als(&mut ergebnisse, &a, &e)?;
            }
        }
        // Je Konto nur zwei Ansichten, damit die Datei klein bleibt (sonst ein ehrlicher Hinweis).
        let je_konto =
            voll && ["ausgaben_kategorie", "kontostand"].contains(&ansicht.kennung.as_str());
        for k in seite
            .konten
            .iter()
            .filter(|k| je_konto && !k.wert.is_empty())
        {
            let a = mit(&ansicht.abfrage, &|b| {
                b.zeitraum = "dieses_jahr".into();
                b.konto = k.wert.parse().ok();
            });
            rein(&mut ergebnisse, &auswertung::rechnen(h, heute, &a)?)?;
        }
    }
    // Vorbereitete Fragen (wie von einer KI) und die Beispielfragen (nach Stichworten).
    let mut fragen = Map::new();
    let mut antworten: Vec<(String, auswerten::FrageAntwort)> = Vec::new();
    for (frage, roh) in FRAGEN {
        let mut a = auswerten::antwort_verarbeiten(h, heute, frage, roh)?;
        a.text = "Vorschau: vorbereitete Antwort im Stil eines lokalen Modells (mit Denk-Text und Sätzen) – \
                  das Programm hat daraus nur die Abfrage gelesen, geprüft und selbst gerechnet."
            .into();
        antworten.push((frage.to_string(), a));
    }
    for frage in &seite.beispiele {
        let e = auswertung::erkennen(h, heute, frage)?;
        let ergebnis = auswertung::rechnen(h, heute, &e.abfrage)?;
        antworten.push((
            frage.clone(),
            auswerten::FrageAntwort {
                titel: ergebnis.titel.clone(),
                ergebnis: Some(ergebnis),
                quelle: "stichworte".into(),
                text:
                    "Die KI ist aus. Nach Stichworten erkannt – die Filter oben lassen sich ändern."
                        .into(),
                ton: "info".into(),
                verstanden: e.verstanden,
                verworfen: Vec::new(),
            },
        ));
    }
    for (frage, a) in antworten {
        if let Some(e) = &a.ergebnis {
            if voll {
                buchungen_rein(h, heute, &mut buchungen, e)?;
            }
            rein(&mut ergebnisse, e)?;
        }
        fragen.insert(frage_schluessel(&frage), serde_json::to_value(a)?);
    }
    Ok(json!({
        "seite": seite,
        "vorbereitete_fragen": FRAGEN.iter().map(|(f, _)| *f).collect::<Vec<_>>(),
        "ki_hinweis_an": "Die KI übersetzt die Frage nur in Filter; gerechnet wird im Programm.",
        "ergebnisse": ergebnisse,
        "buchungen": buchungen,
        "fragen": fragen,
    }))
}
