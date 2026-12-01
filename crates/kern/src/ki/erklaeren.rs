//! T3 · „Erklären“ am Rechenweg: Die KI formuliert aus Titel, Zeilen und Ergebnis eines
//! Rechenwegs zwei bis vier Sätze Klartext. Sie rechnet nichts: **Jede Zahl** in ihrer Antwort muss
//! im Rechenweg stehen, sonst wird die Antwort verworfen („Keine verlässliche Erklärung“).
//!
//! Wie jeder Auftrag: schwärzen, Budget, Protokoll, Kosten. Derselbe Rechenweg wird nur einmal
//! bezahlt (das Protokoll merkt sich das geprüfte Ergebnis je Inhalt).

use super::protokoll::{self, Auftrag, Grund};
use super::schwaerzen::{self, Fallback};
use super::schwellen::ERKLAEREN;
use super::{INHALT_REGEL, als_dokument};
use crate::datum::Tag;
use crate::{Ergebnis, Haushalt};
use serde::{Deserialize, Serialize};

/// So lang darf eine Erklärung höchstens sein (Zeichen).
const HOECHSTENS_ZEICHEN: usize = 900;
/// So viele Zeilen eines Rechenwegs gehen höchstens an die KI.
const HOECHSTENS_ZEILEN: usize = 60;

pub const KEINE_VERLAESSLICHE: &str = "Keine verlässliche Erklärung: Die KI hat Zahlen genannt, die nicht im Rechenweg stehen. Der Rechenweg oben gilt.";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErklaerZeile {
    pub text: String,
    /// Fertiger Betragstext, wie er im Rechenweg steht („−146,80 €“).
    pub betrag: String,
}

/// Was die Oberfläche vom Rechenweg schickt – nur fertige Texte aus dem Kern.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErklaerEingabe {
    /// Name der Kennzahl, z. B. „Girokonto Tom“.
    pub titel: String,
    pub zeilen: Vec<ErklaerZeile>,
    /// Beschriftung und Text des Ergebnisses („Stand“, „1.234,56 €“).
    pub ergebnis_titel: String,
    pub ergebnis: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Erklaerung {
    /// Die Erklärung (Platzhalter wieder eingesetzt) oder ein Satz, warum es keine gibt.
    pub text: String,
    /// Die Gegenprüfung hat bestanden; nur dann ist `text` eine Erklärung der KI.
    pub verlaesslich: bool,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
    /// Kleiner Hinweis darunter, z. B. „Von der KI formuliert, jede Zahl gegengeprüft · 0,12 ct“.
    pub hinweis: String,
}

fn anweisung() -> String {
    format!(
        "Du erklärst einem Menschen ohne Fachwissen, wie eine Zahl in seinem Haushaltsbuch zustande kommt. \
         {INHALT_REGEL} Der Inhalt ist ein Rechenweg: TITEL, ZEILEN (Text | Betrag) und ERGEBNIS. \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: {{\"erklaerung\": \"…\"}}. \
         Die Erklärung hat zwei bis vier kurze Sätze auf Deutsch, ohne Fachjargon. \
         Verwende nur Zahlen, Beträge und Daten, die genau so im Inhalt stehen. \
         Rechne nichts aus, runde nichts, bilde keine Summen oder Differenzen und erfinde nichts. \
         Platzhalter wie [Person 1] übernimmst du unverändert."
    )
}

/// Der Text, der (geschwärzt) an die KI geht.
pub(crate) fn inhalt(e: &ErklaerEingabe) -> String {
    let einzeilig = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace('|', "/")
    };
    let mut zeilen = vec![format!("TITEL: {}", einzeilig(&e.titel)), "ZEILEN:".into()];
    for z in e.zeilen.iter().take(HOECHSTENS_ZEILEN) {
        zeilen.push(format!("{} | {}", einzeilig(&z.text), einzeilig(&z.betrag)));
    }
    if e.zeilen.len() > HOECHSTENS_ZEILEN {
        zeilen.push(format!(
            "(und {} weitere Zeilen)",
            e.zeilen.len() - HOECHSTENS_ZEILEN
        ));
    }
    zeilen.push(format!(
        "ERGEBNIS: {} | {}",
        einzeilig(&e.ergebnis_titel),
        einzeilig(&e.ergebnis)
    ));
    zeilen.join("\n")
}

/// Alle Zahlen eines Textes, so wie sie dastehen („1.234,56“, „30.11.2026“, „90“).
/// Vorzeichen zählen nicht; ein Satzzeichen am Ende gehört nicht dazu.
pub(crate) fn zahlen(text: &str) -> Vec<String> {
    let mut gefunden = Vec::new();
    let mut stueck = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || ((c == ',' || c == '.') && !stueck.is_empty()) {
            stueck.push(c);
        } else if !stueck.is_empty() {
            let sauber = stueck.trim_end_matches([',', '.']).to_string();
            if !sauber.is_empty() {
                gefunden.push(sauber);
            }
            stueck.clear();
        }
    }
    gefunden
}

/// Gegenprüfung: Steht jede Zahl der Antwort im Rechenweg? Gleich gilt dieselbe Schreibweise oder
/// derselbe Wert („1.234,56“ = „1234,56“). Gibt die erste fremde Zahl zurück.
pub(crate) fn fremde_zahl(antwort: &str, rechenweg: &str) -> Option<String> {
    let bekannt = zahlen(rechenweg);
    let werte: Vec<i64> = bekannt
        .iter()
        .filter_map(|z| super::dokumentart::betrag_lesen(z))
        .collect();
    zahlen(antwort).into_iter().find(|z| {
        !bekannt.contains(z)
            && !super::dokumentart::betrag_lesen(z).is_some_and(|w| werte.contains(&w))
    })
}

/// Ist „Erklären“ möglich? (KI an, Schlüssel und Modell da, Datei nicht nur zum Ansehen.)
pub fn bereit(h: &Haushalt) -> Ergebnis<bool> {
    Ok(!h.ist_nur_lesend() && protokoll::anbindung(h)?.bereit())
}

fn ohne(text: &str, ton: &'static str) -> Erklaerung {
    Erklaerung {
        text: text.into(),
        verlaesslich: false,
        ton,
        hinweis: String::new(),
    }
}

/// Lässt einen Rechenweg erklären. Ohne KI, bei Ausfall oder erreichtem Budget kommt ein Satz,
/// warum nicht – der Rechenweg selbst bleibt immer da.
pub fn erklaeren(h: &Haushalt, heute: Tag, e: &ErklaerEingabe) -> Ergebnis<Erklaerung> {
    if !bereit(h)? {
        return Ok(ohne(
            "Die KI ist aus. Der Rechenweg oben zeigt, wie gerechnet wurde.",
            "info",
        ));
    }
    if e.zeilen.is_empty() && e.ergebnis.trim().is_empty() {
        return Ok(ohne("Hier gibt es nichts zu erklären.", "info"));
    }
    let liste = schwaerzen::liste(h)?;
    let g = schwaerzen::schwaerzen(&liste, &inhalt(e));
    if !g.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            ERKLAEREN,
            &g.text,
            None,
            "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        return Ok(ohne(
            "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen. Der Rechenweg oben gilt.",
            "achtung",
        ));
    }
    let gesendet = als_dokument(&g.text);
    let ergebnis = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: ERKLAEREN,
            system: &anweisung(),
            text: &gesendet,
            ungeschwaerzt: !g.sicher,
            bezug: None,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(ergebnis) => ergebnis,
        Err(Grund::Fehler(t)) if t.contains("unbrauchbare Antwort") => {
            return Ok(ohne(KEINE_VERLAESSLICHE, "achtung"));
        }
        Err(grund) => {
            return Ok(ohne(
                &format!("{} Der Rechenweg oben gilt.", grund.text()),
                "achtung",
            ));
        }
    };
    let antwort: String = ergebnis
        .json
        .get("erklaerung")
        .and_then(|w| w.as_str())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>()
        .trim()
        .to_string();
    let verwerfen = |hinweis: &str| -> Ergebnis<Erklaerung> {
        if !ergebnis.wiederverwendet {
            protokoll::unbrauchbar(h, ergebnis.auftrag_id, hinweis)?;
        }
        Ok(ohne(KEINE_VERLAESSLICHE, "achtung"))
    };
    if antwort.is_empty() || antwort.chars().count() > HOECHSTENS_ZEICHEN {
        return verwerfen("Die Erklärung fehlte oder war zu lang – verworfen.");
    }
    // Gegenprüfung auf dem gesendeten (geschwärzten) Text: Platzhalter tragen eigene Ziffern.
    if fremde_zahl(&antwort, &g.text).is_some() {
        return verwerfen(
            "Die Erklärung nannte Zahlen, die nicht im Rechenweg stehen – verworfen.",
        );
    }
    if !ergebnis.wiederverwendet {
        protokoll::hinweis_setzen(h, ergebnis.auftrag_id, "Erklärung gegengeprüft.")?;
    }
    let kosten: i64 = h.conn.query_row(
        "SELECT kosten_millicent FROM ki_auftrag WHERE id = ?1",
        rusqlite::params![ergebnis.auftrag_id],
        |r| r.get(0),
    )?;
    Ok(Erklaerung {
        text: liste.zurueck(&antwort),
        verlaesslich: true,
        ton: "info",
        hinweis: if ergebnis.wiederverwendet {
            "Von der KI formuliert, jede Zahl gegengeprüft · schon einmal erklärt, ohne neue Kosten"
                .into()
        } else {
            format!(
                "Von der KI formuliert, jede Zahl gegengeprüft · Kosten {}",
                protokoll::kosten_text(kosten)
            )
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_werden_wie_geschrieben_gefunden() {
        assert_eq!(
            zahlen("Am 30.11.2026 stehen −1.234,56 € da, also 90 %."),
            vec!["30.11.2026", "1.234,56", "90"]
        );
        assert_eq!(zahlen("Kein Betrag."), Vec::<String>::new());
    }

    #[test]
    fn gegenpruefung_nur_zahlen_aus_dem_rechenweg() {
        let weg = "TITEL: Girokonto\nZEILEN:\nAnfangssaldo | 1.200,00 €\nMiete | −850,00 €\nERGEBNIS: Stand | 350,00 €";
        assert_eq!(
            fremde_zahl(
                "Vom Anfangssaldo 1.200,00 € geht die Miete mit 850,00 € ab; es bleiben 350,00 €.",
                weg
            ),
            None
        );
        // Andere Schreibweise desselben Werts gilt.
        assert_eq!(fremde_zahl("Es bleiben 350 €.", weg), None);
        // Selbst gerechnet: verworfen.
        assert_eq!(
            fremde_zahl("Zusammen sind das 2.050,00 €.", weg),
            Some("2.050,00".into())
        );
        assert_eq!(fremde_zahl("Rund 3 Posten.", weg), Some("3".into()));
    }
}
