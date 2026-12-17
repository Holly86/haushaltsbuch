//! Vorschau-Daten von Schritt 10 · B2b: Befehlsleiste. Gelesen in app/src/vorschau/befehlsleiste.ts.
//!
//! Die Vorschau hat keinen Kern. Darum liegen hier fertige Ergebnisse des Kerns für erfundene
//! Eingaben: die feste Liste, was die Stichworte während des Tippens erkennen, Antworten „mit KI“
//! (unordentliche Antworten im Stil eines lokalen Modells, vom Kern gelesen und geprüft – auch
//! eine mit erfundenem Betrag), Vorschauen und die Meldungen nach „Übernehmen“. Ausgeführt wird
//! dafür in einem Schritt, der wieder zurückgerollt wird – der Beispielhaushalt bleibt unverändert.

use crate::befehlsleiste::{self as bl, Werte};
use crate::datum::Tag;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

/// Schlüssel einer Eingabe – dieselbe Form baut `app/src/vorschau/befehlsleiste.ts`.
fn schluessel(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .trim_end_matches(['?', '!', '.'])
        .trim()
        .to_string()
}

/// Schlüssel eines Befehls mit seinen Angaben: „befehl|name=wert|name=wert“ (Namen sortiert).
fn befehl_schluessel(befehl: &str, werte: &Werte) -> String {
    let mut s = befehl.to_string();
    for (k, v) in werte {
        s.push_str(&format!("|{k}={v}"));
    }
    s
}

fn id(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    Ok(h.conn
        .query_row("SELECT id FROM konto WHERE name = ?1", [name], |r| r.get(0))?)
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let tom = id(h, "Girokonto Tom")?;
    let lena = id(h, "Girokonto Lena")?;
    let tagesgeld = id(h, "Tagesgeld")?;

    // Eingaben, die ohne KI an Stichworten erkannt werden (während des Tippens und bei Enter).
    let getippt = [
        "Stand von Tagesgeld abgleichen: 4.500,00 €",
        "Stand von Girokonto Lena abgleichen: 1.000,00 €",
        "Stand Girokonto 500 €",
        "Regel anlegen für Wochenmarkt → Lebensmittel",
        "Umbuchung vormerken: 200 € von Girokonto Tom nach Tagesgeld am 15.12.2026",
        "Auswertung: Lebensmittel dieses Jahr je Monat",
        "Erklärungen: nie",
        "Erklärungen nie",
        "Budget Lebensmittel auf 500 € setzen",
        "gehe zu monatsabschluss",
        "neue buchung",
        "neu",
    ];
    // (Eingabe in natürlicher Sprache, rohe Antwort eines lokalen Modells)
    let mit_ki: Vec<(&str, String)> = vec![
        (
            "Das Tagesgeld steht laut App bei 4.500 €",
            format!(
                "<think>\nEin Stand laut App: stand_abgleichen. KONTEN: k{tagesgeld} = Tagesgeld. Betrag b1.\n</think>\nGern, das ist der Befehl:\n```json\n{{\"befehl\": \"stand_abgleichen\", \"parameter\": {{\"konto\": \"k{tagesgeld}\", \"stand\": \"b1\"}},}}\n```"
            ),
        ),
        (
            "Wochenmarkt immer als Lebensmittel buchen",
            "{\"befehl\": \"Regel anlegen\", \"parameter\": {\"gegenpartei\": \"Wochenmarkt\", \"kategorie\": \"lebensmittel\"}}".into(),
        ),
        (
            "Merk vor: am 15.12.2026 200 € vom Girokonto Tom aufs Tagesgeld",
            format!(
                "Hier ist der Befehl: {{\"befehl\": \"umbuchung_vormerken\", \"parameter\": {{\"betrag\": \"b1\", \"von\": \"k{tom}\", \"nach\": \"k{tagesgeld}\", \"tag\": \"d1\"}}}}"
            ),
        ),
        (
            "Zeig keine Hinweise mehr",
            "<think>Hinweise aus: erklaerungen, modus nie.</think>{\"befehl\": \"erklaerungen\", \"parameter\": {\"modus\": \"nie\"}}".into(),
        ),
        // Das Modell erfindet einen Betrag (die Eingabe nennt 4.400 €): Die Prüfung verwirft ihn.
        (
            "Tagesgeld abgleichen, es sind etwa 4.400 €",
            format!(
                "{{\"befehl\": \"stand_abgleichen\", \"parameter\": {{\"konto\": \"k{tagesgeld}\", \"stand\": \"4.500,00\"}}}}"
            ),
        ),
        // Der Stand passt nicht: keine Ausführung aus der Leiste, Sprung ins Konto.
        (
            "Lenas Girokonto steht bei 1.000 €",
            format!(
                "{{\"befehl\": \"stand_abgleichen\", \"parameter\": {{\"konto\": \"k{lena}\", \"stand\": \"b1\"}}}}"
            ),
        ),
        (
            "Setz das Budget für Lebensmittel auf 500 €",
            "{\"befehl\": \"budget_setzen\", \"parameter\": {\"bereich\": \"lebensmittel\", \"betrag\": \"b1\"}}".into(),
        ),
        (
            "Wie haben sich die Lebensmittel dieses Jahr entwickelt",
            "{\"befehl\": \"auswertung\", \"parameter\": {\"bereich\": \"lebensmittel\", \"zeitraum\": \"dieses_jahr\"}}".into(),
        ),
    ];

    let mut vorschlaege = Map::new();
    let mut ohne = Map::new();
    let mut ki = Map::new();
    let mut vorschauen = Map::new();
    let mut ausgefuehrt = Map::new();
    let mut merken = |v: &bl::Vorschlag| -> Ergebnis<()> {
        if v.ziel != bl::Ziel::Aendern || !v.fehlt.is_empty() {
            return Ok(());
        }
        let k = befehl_schluessel(&v.befehl, &v.parameter);
        let vs = bl::vorschau(h, heute, &v.befehl, &v.parameter)?;
        if vs.uebernehmbar {
            // Probelauf für den Satz der Meldung – wird vollständig zurückgerollt.
            let schritt = h.schritt()?;
            let a = bl::ausfuehren(h, heute, &v.befehl, &v.parameter);
            schritt.rollback()?;
            ausgefuehrt.insert(k.clone(), serde_json::to_value(a?)?);
        }
        vorschauen.insert(k, serde_json::to_value(vs)?);
        Ok(())
    };
    for text in getippt {
        let liste = bl::vorschlagen(h, heute, text)?;
        for v in &liste {
            merken(v)?;
        }
        vorschlaege.insert(schluessel(text), serde_json::to_value(&liste)?);
        ohne.insert(
            schluessel(text),
            serde_json::to_value(bl::fragen(h, heute, text)?)?,
        );
    }
    for (text, roh) in &mit_ki {
        let a = bl::antwort_verarbeiten(h, heute, text, roh)?;
        if let Some(v) = &a.vorschlag {
            merken(v)?;
        }
        ki.insert(schluessel(text), serde_json::to_value(a)?);
        ohne.insert(
            schluessel(text),
            serde_json::to_value(bl::fragen(h, heute, text)?)?,
        );
        vorschlaege.insert(
            schluessel(text),
            serde_json::to_value(bl::vorschlagen(h, heute, text)?)?,
        );
    }
    // Die Beispiele müssen zeigen, was sie zeigen sollen (sonst fällt es hier auf, nicht im Bild).
    let muss = |text: &str, ok: bool| {
        if ok {
            Ok(())
        } else {
            Err(crate::Fehler::Ungueltig(format!(
                "Vorschau-Daten der Befehlsleiste: „{text}“ ergibt nicht mehr das Gedachte."
            )))
        }
    };
    let uebernehmbar = |text: &str| {
        ki.get(&schluessel(text))
            .and_then(|a| a.pointer("/vorschau/uebernehmbar"))
            .and_then(Value::as_bool)
    };
    muss(mit_ki[0].0, uebernehmbar(mit_ki[0].0) == Some(true))?;
    muss(mit_ki[5].0, uebernehmbar(mit_ki[5].0) == Some(false))?;
    muss(
        mit_ki[4].0,
        ki.get(&schluessel(mit_ki[4].0))
            .and_then(|a| a.pointer("/vorschlag/verworfen/0"))
            .is_some(),
    )?;

    let mut alle = Map::new();
    alle.insert(
        "befehlsleiste".into(),
        json!({
            "liste": bl::liste(h, heute)?,
            "vorschlaege": vorschlaege,
            "ohne": ohne,
            "ki": ki,
            "vorschauen": vorschauen,
            "ausgefuehrt": ausgefuehrt,
            "beispiele_ki": mit_ki.iter().map(|(t, _)| *t).collect::<Vec<_>>(),
        }),
    );
    Ok(alle)
}
