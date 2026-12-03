//! Frage ohne KI: einfache Stichwort-Erkennung („Tanken 2026 je Monat“). Erkannt werden Kennzahl,
//! Gruppe, Zeitraum, Kategorien, Konto, Person, „bei …“ und die Darstellung – sonst gilt der
//! Standard. Das Ergebnis ist eine Abfrage wie jede andere; geprüft und gerechnet wird wie immer.

use super::abfrage::{self, Abfrage, Darstellung, Gruppe, Kennzahl, kategorie_wert};
use crate::datum::Tag;
use crate::kategorien::{self, Kategorie, normal};
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Haushalt};
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Erkannt {
    pub abfrage: Abfrage,
    /// Was erkannt wurde, in Klartext („Kategorie: Tanken“, „Zeitraum: 2026“, „je Monat“).
    pub verstanden: Vec<String>,
    /// Wurde überhaupt etwas Bestimmtes erkannt?
    pub etwas: bool,
}

fn hat(t: &str, worte: &[&str]) -> bool {
    worte.iter().any(|w| t.contains(&format!(" {w} ")))
}

const MONATE: [&str; 12] = [
    "januar",
    "februar",
    "märz",
    "april",
    "mai",
    "juni",
    "juli",
    "august",
    "september",
    "oktober",
    "november",
    "dezember",
];

fn stamm(w: &str) -> &str {
    for endung in ["en", "n", "e", "s"] {
        if let Some(s) = w.strip_suffix(endung)
            && s.chars().count() >= 3
        {
            return s;
        }
    }
    w
}

fn wort_passt(frage_wort: &str, name: &str) -> bool {
    if frage_wort == name {
        return true;
    }
    let (a, b) = (stamm(frage_wort), stamm(name));
    a.chars().count() >= 3 && a == b
        || (a.chars().count() >= 6
            && b.chars().count() >= 6
            && (a.starts_with(b) || b.starts_with(a)))
}

/// Worte, die eine Kennzahl oder Gruppe meinen und keine Kategorie sein sollen.
const KEINE_KATEGORIE: &[&str] = &[
    "ausgaben",
    "ausgabe",
    "einnahmen",
    "einnahme",
    "kategorie",
    "kategorien",
    "monat",
    "monate",
    "woche",
    "wochen",
    "konto",
    "konten",
    "person",
    "jahr",
    "überschuss",
    "kontostand",
    "bargeld",
];

fn kategorien_finden(
    t: &str,
    worte: &[&str],
    alle: &[Kategorie],
    bargeld_gemeint: bool,
) -> Vec<Kategorie> {
    let mut treffer: Vec<Kategorie> = Vec::new();
    for k in alle
        .iter()
        .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG))
    {
        if bargeld_gemeint && k.kennung.as_deref() == Some(kategorien::BARGELD) {
            continue;
        }
        let n = normal(&k.name);
        let passt = if n.contains(' ') {
            t.contains(&format!(" {n} "))
        } else {
            !KEINE_KATEGORIE.contains(&n.as_str())
                && worte
                    .iter()
                    .filter(|w| !KEINE_KATEGORIE.contains(w))
                    .any(|w| wort_passt(w, &n))
        };
        if passt {
            treffer.push(k.clone());
        }
    }
    // Ist die Hauptkategorie gemeint, deckt sie ihre Unterkategorien schon ab.
    let ids: Vec<i64> = treffer.iter().map(|k| k.id).collect();
    treffer.retain(|k| k.eltern_id.is_none_or(|e| !ids.contains(&e)));
    treffer
}

fn zahlwort(w: &str) -> Option<i32> {
    match w {
        "drei" => Some(3),
        "sechs" => Some(6),
        "zwölf" => Some(12),
        _ => w.parse().ok(),
    }
}

fn zeitraum(t: &str, worte: &[&str], heute: Tag) -> Option<(String, String)> {
    // „letzte 3 Monate“, „letzten sechs Monaten“
    for (i, w) in worte.iter().enumerate() {
        if w.starts_with("letzte")
            && let (Some(n), Some(m)) =
                (worte.get(i + 1).and_then(|z| zahlwort(z)), worte.get(i + 2))
            && m.starts_with("monat")
        {
            let k = match n {
                1 => "letzter_monat",
                2..=3 => "letzte_3_monate",
                4..=6 => "letzte_6_monate",
                _ => "letzte_12_monate",
            };
            return Some((k.into(), abfrage::zeitraum_text(k, heute)));
        }
    }
    let fest = [
        (&["halbes jahr", "halben jahr"][..], "letzte_6_monate"),
        (
            &[
                "letztes jahr",
                "letzten jahr",
                "vorjahr",
                "letzten jahres",
                "vergangenes jahr",
            ][..],
            "letztes_jahr",
        ),
        (
            &[
                "letzten monat",
                "letzter monat",
                "vormonat",
                "vorigen monat",
                "vergangenen monat",
            ][..],
            "letzter_monat",
        ),
        (
            &[
                "diesen monat",
                "diesem monat",
                "aktuellen monat",
                "dieser monat",
            ][..],
            "dieser_monat",
        ),
        (
            &[
                "dieses jahr",
                "diesem jahr",
                "heuer",
                "seit januar",
                "laufenden jahr",
            ][..],
            "dieses_jahr",
        ),
    ];
    for (worte_fest, k) in fest {
        if worte_fest.iter().any(|w| t.contains(&format!(" {w} "))) {
            return Some((k.into(), abfrage::zeitraum_text(k, heute)));
        }
    }
    let jahr = worte
        .iter()
        .filter_map(|w| w.parse::<i32>().ok())
        .find(|j| (2000..=2100).contains(j));
    for (i, name) in MONATE.iter().enumerate() {
        if worte.contains(name) {
            let nummer = i as u8 + 1;
            let j = jahr.unwrap_or_else(|| {
                if nummer <= heute.month() as u8 {
                    heute.year()
                } else {
                    heute.year() - 1
                }
            });
            let m = Monat {
                jahr: j,
                monat: nummer,
            };
            return Some((m.text(), m.titel()));
        }
    }
    jahr.map(|j| (j.to_string(), j.to_string()))
}

/// Liest „bei REWE“ aus der Frage (Originalschreibweise).
fn bei_text(frage: &str) -> Option<String> {
    let stop = [
        "je",
        "pro",
        "im",
        "in",
        "seit",
        "nach",
        "für",
        "fuer",
        "dieses",
        "diesen",
        "letzten",
        "letztes",
        "letzte",
        "und",
        "als",
        "von",
        "vom",
        "bis",
        "ausgegeben",
        "gezahlt",
        "bezahlt",
    ];
    let worte: Vec<&str> = frage.split_whitespace().collect();
    let i = worte.iter().position(|w| w.eq_ignore_ascii_case("bei"))?;
    let mut teile = Vec::new();
    for w in worte.iter().skip(i + 1).take(3) {
        let rein = w.trim_matches(|c: char| !c.is_alphanumeric());
        if rein.is_empty()
            || stop.contains(&rein.to_lowercase().as_str())
            || rein.chars().all(|c| c.is_ascii_digit())
            || ["wem", "wen", "welchen", "welchem"].contains(&rein.to_lowercase().as_str())
        {
            break;
        }
        teile.push(rein.to_string());
        if w.ends_with(['?', ',', '.']) {
            break;
        }
    }
    (!teile.is_empty()).then(|| teile.join(" "))
}

/// Erkennt eine Abfrage aus Stichworten. Ohne Treffer: Ausgaben nach Kategorie, dieses Jahr.
pub fn erkennen(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<Erkannt> {
    let t = format!(" {} ", normal(frage));
    let worte: Vec<&str> = t.split_whitespace().collect();
    let mut verstanden = Vec::new();
    let mut etwas = false;

    let kennzahl = if hat(&t, &["einnahmen und ausgaben", "ausgaben und einnahmen"])
        || (hat(&t, &["einnahmen"]) && hat(&t, &["ausgaben"]))
    {
        Some(Kennzahl::EinnahmenAusgaben)
    } else if hat(
        &t,
        &[
            "kontostand",
            "kontostände",
            "kontostaende",
            "guthaben",
            "vermögen",
            "stand der konten",
        ],
    ) {
        Some(Kennzahl::Kontostand)
    } else if hat(
        &t,
        &[
            "überschuss",
            "übrig",
            "gespart",
            "sparquote",
            "saldo",
            "plus und minus",
        ],
    ) {
        Some(Kennzahl::Ueberschuss)
    } else if hat(
        &t,
        &[
            "bargeld",
            "abgehoben",
            "abhebung",
            "abhebungen",
            "barabhebung",
            "barabhebungen",
            "geldautomat",
        ],
    ) {
        Some(Kennzahl::Barabhebungen)
    } else if hat(
        &t,
        &[
            "einnahmen",
            "eingenommen",
            "verdient",
            "einkommen",
            "eingänge",
        ],
    ) {
        Some(Kennzahl::Einnahmen)
    } else if hat(
        &t,
        &["ausgaben", "ausgegeben", "kosten", "bezahlt", "gezahlt"],
    ) {
        Some(Kennzahl::Ausgaben)
    } else {
        None
    };
    if kennzahl.is_some() {
        etwas = true;
    }
    let kennzahl = kennzahl.unwrap_or(Kennzahl::Ausgaben);
    verstanden.push(kennzahl.text().to_string());

    let alle = kategorien::alle(h)?;
    let treffer = kategorien_finden(&t, &worte, &alle, kennzahl == Kennzahl::Barabhebungen);

    let zeit = if hat(
        &t,
        &[
            "je woche",
            "pro woche",
            "wöchentlich",
            "woche für woche",
            "wochen",
        ],
    ) {
        Some(Gruppe::Woche)
    } else if hat(
        &t,
        &[
            "je monat",
            "pro monat",
            "monatlich",
            "nach monat",
            "nach monaten",
            "im verlauf",
            "verlauf",
            "monat für monat",
            "entwicklung",
        ],
    ) {
        Some(Gruppe::Monat)
    } else {
        None
    };
    let nach = if hat(&t, &["unterkategorie", "unterkategorien"]) {
        Some(Gruppe::Unterkategorie)
    } else if hat(
        &t,
        &[
            "nach kategorie",
            "nach kategorien",
            "je kategorie",
            "pro kategorie",
            "wofür",
            "kategorien",
        ],
    ) {
        Some(Gruppe::Kategorie)
    } else if hat(
        &t,
        &[
            "je konto",
            "nach konto",
            "pro konto",
            "nach konten",
            "je konten",
        ],
    ) {
        Some(Gruppe::Konto)
    } else if hat(
        &t,
        &[
            "je person",
            "nach person",
            "pro person",
            "nach personen",
            "wer von uns",
        ],
    ) {
        Some(Gruppe::Person)
    } else if hat(
        &t,
        &[
            "bei wem",
            "händler",
            "haendler",
            "gegenpartei",
            "gegenparteien",
            "geschäfte",
            "läden",
            "empfänger",
        ],
    ) {
        Some(Gruppe::Gegenpartei)
    } else if hat(&t, &["am meisten", "größten", "groessten", "wo"]) && treffer.is_empty() {
        Some(Gruppe::Kategorie)
    } else {
        None
    };
    let (gruppe, aufteilung) = match (zeit, nach) {
        (Some(z), Some(n @ (Gruppe::Kategorie | Gruppe::Konto | Gruppe::Person))) => (z, Some(n)),
        (Some(z), _) => (z, None),
        (None, Some(n)) => (n, None),
        (None, None) => match kennzahl {
            Kennzahl::Ausgaben | Kennzahl::Einnahmen if treffer.is_empty() => {
                (Gruppe::Kategorie, None)
            }
            Kennzahl::Kontostand => (Gruppe::Woche, None),
            _ => (Gruppe::Monat, None),
        },
    };
    if zeit.is_some() || nach.is_some() {
        etwas = true;
    }
    let mut abfrage = Abfrage::neu(kennzahl, gruppe);
    abfrage.aufteilung = aufteilung;
    verstanden.push(gruppe.text().to_string());
    if let Some(a) = aufteilung {
        verstanden.push(format!("dazu {}", a.text()));
    }

    if let Some((wert, text)) = zeitraum(&t, &worte, heute) {
        abfrage.zeitraum = wert;
        verstanden.push(format!("Zeitraum: {text}"));
        etwas = true;
    }
    for k in &treffer {
        abfrage.kategorien.push(kategorie_wert(k));
        verstanden.push(format!("Kategorie: {}", k.pfad));
        etwas = true;
    }
    // Konto und Person über ihre Namen.
    let mut stmt = h
        .conn
        .prepare("SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY length(name) DESC")?;
    let konten: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    if let Some((id, name)) = konten
        .iter()
        .find(|(_, n)| t.contains(&format!(" {} ", normal(n))))
    {
        abfrage.konto = Some(*id);
        verstanden.push(format!("Konto: {name}"));
        etwas = true;
    }
    let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
    let personen: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    if abfrage.konto.is_none() {
        if let Some((id, name)) = personen
            .iter()
            .find(|(_, n)| worte.contains(&normal(n).as_str()))
        {
            abfrage.person = format!("person:{id}");
            verstanden.push(format!("Person: {name}"));
            etwas = true;
        } else if hat(&t, &["gemeinsam", "gemeinsame", "gemeinsamen"]) {
            abfrage.person = "gemeinsam".into();
            verstanden.push("Person: gemeinsam".into());
            etwas = true;
        }
    }
    if let Some(bei) = bei_text(frage)
        && abfrage.kennzahl != Kennzahl::Kontostand
        && !treffer.iter().any(|k| normal(&k.name) == normal(&bei))
    {
        verstanden.push(format!("enthält „{bei}“"));
        abfrage.text = bei;
        etwas = true;
    }
    abfrage.darstellung = if hat(
        &t,
        &[
            "ring",
            "kreis",
            "torte",
            "tortendiagramm",
            "kuchen",
            "donut",
        ],
    ) {
        Some(Darstellung::Ring)
    } else if hat(&t, &["linie", "kurve", "liniendiagramm"]) {
        Some(Darstellung::Linie)
    } else if hat(&t, &["tabelle", "liste"]) {
        Some(Darstellung::Tabelle)
    } else if hat(&t, &["gestapelt"]) {
        Some(Darstellung::Gestapelt)
    } else if hat(&t, &["balken", "säulen", "balkendiagramm"]) {
        Some(Darstellung::Balken)
    } else {
        None
    };
    Ok(Erkannt {
        abfrage,
        verstanden,
        etwas,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worte_mit_endungen() {
        assert!(wort_passt("versicherung", "versicherungen"));
        assert!(wort_passt("abo", "abos"));
        assert!(wort_passt("tanken", "tanken"));
        assert!(!wort_passt("kino", "kinder"));
    }

    #[test]
    fn bei_wird_gelesen() {
        assert_eq!(bei_text("Ausgaben bei REWE 2026").as_deref(), Some("REWE"));
        assert_eq!(
            bei_text("Was haben wir bei Tankstelle Nord je Monat gezahlt?").as_deref(),
            Some("Tankstelle Nord")
        );
        assert_eq!(bei_text("Bei wem geben wir am meisten aus?"), None);
        assert_eq!(bei_text("Tanken 2026"), None);
    }
}
