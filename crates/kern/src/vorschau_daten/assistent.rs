//! Vorschau-Daten von Schritt 8 · A: Assistent „Suchen oder fragen …“. Gelesen in
//! app/src/vorschau/assistent.ts.
//!
//! Die Vorschau hat keinen Kern. Darum liegen hier fertige Antworten auf Beispielfragen – einmal
//! mit KI (vorbereitete Antworten im Stil eines lokalen Modells: Denk-Text, Sätze, Codeblock,
//! Komma am Ende, ein erfundener Anbieter), vom Kern gelesen und geprüft, und einmal ohne KI
//! (Stichworte). Dazu die Stände der Statusanzeige, während „das Modell antwortet“.

use crate::datum::Tag;
use crate::hintergrund::{Anzeige, Stand};
use crate::ki::assistent::{self, AssistentStand};
use crate::{Ergebnis, Haushalt, vertraege};
use serde_json::{Map, Value, json};

/// Schlüssel einer Frage in der Vorschau – dieselbe Form baut `app/src/vorschau/assistent.ts`.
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

fn id(h: &Haushalt, sql: &str) -> Ergebnis<i64> {
    Ok(h.conn.query_row(sql, [], |r| r.get(0))?)
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let kfz = vertraege::alle(h)?
        .into_iter()
        .find(|v| v.name == "Kfz-Versicherung")
        .map(|v| v.id)
        .unwrap_or_default();
    let tagesgeld = id(h, "SELECT id FROM konto WHERE name = 'Tagesgeld'")?;
    let tom = id(h, "SELECT id FROM konto WHERE name = 'Girokonto Tom'")?;
    // (Frage, rohe Antwort eines lokalen Modells)
    let mit_ki: Vec<(&str, String)> = vec![
        (
            "Wann ist die Kfz-Versicherung fällig?",
            format!(
                "<think>\nGefragt ist eine Fälligkeit. In VERTRAEGE steht v{kfz} = Kfz-Versicherung.\n</think>\nKlar, das ist eine Fälligkeit: {{\"aktion\": \"faelligkeit\", \"vertrag\": \"v{kfz}\"}}"
            ),
        ),
        (
            "Zeig mir die Tankkosten",
            "Gern, hier ist die Aktion:\n```json\n{\"aktion\": \"auswertung\", \"kennzahl\": \"ausgaben\", \"gruppe\": \"monat\", \"zeitraum\": \"dieses_jahr\", \"kategorien\": [\"Tanken\"], \"titel\": \"Tankkosten je Monat\",}\n```".into(),
        ),
        (
            "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat",
            format!(
                "<think>Ein neuer Vertrag. Betrag b1, monatlich. Der Anbieter ist wohl Funkhaus AG.</think>\n{{\"aktion\": \"Vertrag vorbereiten\", \"name\": \"Handyrechnung\", \"art\": \"Abo\", \"betrag\": \"b1\", \"rhythmus\": \"monatlich\", \"anbieter\": \"Funkhaus AG\", \"konto\": \"k{tom}\"}}"
            ),
        ),
        (
            "Ordne alle Lidl-Buchungen Lebensmittel zu",
            "{\"aktion\": {\"art\": \"regel\", \"muster\": \"Lidl\", \"kategorie\": \"lebensmittel\"}}".into(),
        ),
        (
            "Ordne alle Wochenmarkt-Buchungen Lebensmittel zu",
            "Hier ist die Regel: {\"aktion\": \"regel\", \"muster\": \"Wochenmarkt\", \"art\": \"gegenpartei\", \"kategorie\": \"Lebensmittel\"}".into(),
        ),
        (
            "Wie viel ist auf dem Tagesgeld?",
            format!("{{\"aktion\": \"kontostand\", \"konto\": \"k{tagesgeld}\"}}"),
        ),
        (
            "Zeig alle Buchungen bei REWE im November",
            "```\n{\"aktion\": \"buchungen\", \"text\": \"REWE\", \"zeitraum\": \"2026-11\"}\n```".into(),
        ),
        (
            "Plane ab Januar 50 € Taschengeld im Monat ein",
            "<think>Planposten, Ausgabe, b1, ab d1.</think>{\"aktion\": \"planposten\", \"name\": \"Taschengeld\", \"richtung\": \"ausgabe\", \"art\": \"fest\", \"betrag\": \"b1\", \"rhythmus\": \"monatlich\", \"ab\": \"d1\"}".into(),
        ),
        (
            "Ich möchte bis 30.06.2027 für den Urlaub 1.500 € sparen",
            "{\"aktion\": \"ziel\", \"name\": \"Urlaub\", \"art\": \"urlaub\", \"betrag\": \"b1\", \"bis\": \"d1\"}".into(),
        ),
        (
            "Erfasse den Kauf eines Fernsehers für 899 € mit 2 Jahre Garantie",
            "{\"aktion\": \"kauf\", \"name\": \"Fernseher\", \"preis\": \"b1\"}".into(),
        ),
        (
            "Wo stelle ich die Sicherung ein?",
            "Das finden Sie hier: {\"aktion\": \"seite\", \"ziel\": \"system.sicherung\"}".into(),
        ),
        ("Kündige die Kfz-Versicherung", String::new()),
    ];
    let mut ki = Map::new();
    let mut ohne = Map::new();
    for (frage, roh) in &mit_ki {
        ki.insert(
            frage_schluessel(frage),
            serde_json::to_value(assistent::antwort_verarbeiten(h, heute, frage, roh)?)?,
        );
    }
    let weitere = ["Tanken", "Kfz-Versicherung", "Kontostand"];
    for frage in mit_ki.iter().map(|(f, _)| *f).chain(weitere) {
        ohne.insert(
            frage_schluessel(frage),
            serde_json::to_value(assistent::fragen(h, heute, frage)?)?,
        );
    }
    let aus = assistent::stand(h)?;
    let an = AssistentStand {
        ki_bereit: true,
        hinweis: assistent::hinweis(true, "lokales Modell"),
        ..aus.clone()
    };
    let stand = Stand {
        titel: "Frage an den Assistenten".into(),
        schritt: "Eine Frage an die KI".into(),
        wartet_auf_ki: true,
        ..Default::default()
    };
    let warten: Vec<Anzeige> = [1, 2, 3, 4]
        .into_iter()
        .map(|s| Anzeige::aus(&stand, Some(s), false))
        .collect();
    let mut alle = Map::new();
    alle.insert(
        "assistent".into(),
        json!({
            "stand_aus": aus,
            "stand_an": an,
            "beispiele_vorschau": mit_ki.iter().map(|(f, _)| *f).collect::<Vec<_>>(),
            "warten": warten,
            "ki": ki,
            "ohne": ohne,
        }),
    );
    Ok(alle)
}
