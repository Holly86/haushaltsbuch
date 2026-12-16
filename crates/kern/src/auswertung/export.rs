//! Schritt 8 · S: Export als Tabelle (CSV) – Auswertung und Buchungsliste mit Filter.
//!
//! Die Werte kommen aus denselben Ergebnissen, die die Seite zeigt (`auswertung::rechnen`,
//! `kategorien::liste::ansicht`) – hier wird nichts neu gerechnet. Format für deutsche
//! Tabellenprogramme: Semikolon, Dezimalkomma, Beträge centgenau ohne Tausenderpunkt und
//! Eurozeichen („-1234,56“), Datum „30.11.2026“, UTF-8 mit BOM, Zeilenenden für Windows.

use super::abfrage::{Abfrage, Gruppe};
use super::rechnen::{self, AuswertungErgebnis};
use crate::datum::{self, Tag};
use crate::kategorien::{self, liste};
use crate::uebergabe::{csv_betrag, csv_datei};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use std::collections::HashMap;

/// Eine Datei zum Speichern: Vorschlag für den Namen und der Inhalt (mit BOM).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Datei {
    pub dateiname: String,
    pub inhalt: String,
}

/// Dateiname ohne Zeichen, die Windows nicht mag: „Ausgaben nach Kategorie 2026.csv“.
pub fn dateiname(titel: &str, endung: &str) -> String {
    let mut n: String = titel
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '„' | '“' => ' ',
            '›' => '-',
            c => c,
        })
        .collect();
    n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let n: String = n.chars().take(90).collect();
    format!(
        "{}.{endung}",
        if n.is_empty() { "Export" } else { n.trim() }
    )
}

/// CSV-Text mit BOM. Eine leere Zeile bleibt wirklich leer: Der CSV-Schreiber machte daraus `""`,
/// das Tabellenprogramme als Zelle mit leerem Text zeigen.
pub(crate) fn als_text(zeilen: &[Vec<String>]) -> Ergebnis<String> {
    let mut aus = String::from('\u{feff}');
    for z in zeilen {
        if z.iter().all(String::is_empty) {
            aus.push_str("\r\n");
            continue;
        }
        let datei = csv_datei(std::slice::from_ref(z))?;
        let text = String::from_utf8(datei).expect("CSV ist UTF-8");
        aus.push_str(text.trim_start_matches('\u{feff}'));
    }
    Ok(aus)
}

fn kopf(g: Gruppe) -> &'static str {
    match g {
        Gruppe::Gesamt => "Zeitraum",
        Gruppe::Kategorie => "Kategorie",
        Gruppe::Unterkategorie => "Unterkategorie",
        Gruppe::Monat => "Monat",
        Gruppe::Woche => "Woche",
        Gruppe::Gegenpartei => "Gegenpartei",
        Gruppe::Konto => "Konto",
        Gruppe::Person => "Person",
        Gruppe::Schlagwort => "Schlagwort",
    }
}

/// Die Tabelle eines Ergebnisses: je Spalte eine Zeile, je Reihe eine Spalte (mit Vorjahr auch die
/// Differenz), dahinter „vorläufig“; darunter die Summen und alle Hinweise.
pub fn auswertung_zeilen(e: &AuswertungErgebnis) -> Vec<Vec<String>> {
    let mut zeilen = vec![
        vec![e.titel.clone()],
        vec![e.untertitel.clone()],
        Vec::new(),
    ];
    let differenzen: HashMap<&str, &rechnen::DifferenzReihe> = e
        .vorjahr
        .iter()
        .flat_map(|v| v.differenzen.iter())
        .map(|d| (d.reihe.as_str(), d))
        .collect();
    let mut k = vec![kopf(e.abfrage.gruppe).to_string()];
    for r in &e.reihen {
        k.push(format!("{} (Euro)", r.name));
        if let Some(basis) = r.schluessel.strip_prefix("vorjahr:")
            && differenzen.contains_key(basis)
        {
            k.push(if e.reihen.len() > 2 {
                format!("Differenz {} (Euro)", basis_name(e, basis))
            } else {
                "Differenz zum Vorjahr (Euro)".into()
            });
        }
    }
    let mit_anteil = !e.zeitachse && e.reihen.len() == 1;
    if mit_anteil {
        k.push("Anteil".into());
    }
    // Die Zahl der Buchungen nur bei einer Reihe (sonst stünde eine Buchung in mehreren).
    let basis_reihen = e
        .reihen
        .iter()
        .filter(|r| !r.schluessel.starts_with("vorjahr:"))
        .count();
    let mit_anzahl = e.buchungen_moeglich && basis_reihen == 1;
    if mit_anzahl {
        k.push("Buchungen".into());
    }
    k.push("vorläufig".into());
    zeilen.push(k);
    for (i, s) in e.spalten.iter().enumerate() {
        let mut z = vec![s.text.clone()];
        let mut vorlaeufig = false;
        let mut anzahl = 0usize;
        for r in &e.reihen {
            let w = r.werte.get(i).cloned().flatten();
            z.push(
                w.as_ref()
                    .map(|w| csv_betrag(w.kennzahl.betrag.cent))
                    .unwrap_or_default(),
            );
            if let Some(w) = &w {
                vorlaeufig |= w.vorlaeufig;
                if !r.schluessel.starts_with("vorjahr:") {
                    anzahl = anzahl.max(w.anzahl);
                }
            }
            if let Some(basis) = r.schluessel.strip_prefix("vorjahr:")
                && let Some(d) = differenzen.get(basis)
            {
                z.push(
                    d.werte
                        .get(i)
                        .cloned()
                        .flatten()
                        .map(|k| csv_betrag(k.betrag.cent))
                        .unwrap_or_default(),
                );
            }
        }
        if mit_anteil {
            z.push(
                e.reihen
                    .first()
                    .and_then(|r| r.werte.get(i).cloned().flatten())
                    .and_then(|w| w.anteil)
                    .unwrap_or_default(),
            );
        }
        if mit_anzahl {
            z.push(anzahl.to_string());
        }
        z.push(if vorlaeufig {
            "ja".into()
        } else {
            String::new()
        });
        zeilen.push(z);
    }
    zeilen.push(Vec::new());
    let summen = e
        .summe
        .iter()
        .chain(e.weitere.iter())
        .chain(e.vorjahr.iter().flat_map(|v| v.summen.iter()));
    for s in summen {
        zeilen.push(vec![
            s.titel.clone(),
            csv_betrag(s.betrag.cent),
            if s.untertitel
                .as_deref()
                .is_some_and(|u| u.starts_with("vorläufig"))
            {
                "vorläufig".into()
            } else {
                String::new()
            },
        ]);
    }
    if let Some(v) = &e.vorjahr {
        zeilen.push(vec![v.erklaerung.clone()]);
    }
    if let Some(l) = &e.leer {
        zeilen.push(vec![l.clone()]);
    }
    for h in &e.hinweise {
        zeilen.push(vec![format!("Hinweis: {}", h.text)]);
    }
    zeilen
}

fn basis_name(e: &AuswertungErgebnis, schluessel: &str) -> String {
    e.reihen
        .iter()
        .find(|r| r.schluessel == schluessel)
        .map(|r| r.name.clone())
        .unwrap_or_default()
}

/// Die Auswertung als CSV-Datei.
pub fn auswertung_csv(h: &Haushalt, heute: Tag, abfrage: &Abfrage) -> Ergebnis<Datei> {
    auswertung_datei(&rechnen::rechnen(h, heute, abfrage)?)
}

/// Die CSV-Datei zu einem fertigen Ergebnis (auch für die Vorschau).
pub fn auswertung_datei(e: &AuswertungErgebnis) -> Ergebnis<Datei> {
    Ok(Datei {
        dateiname: dateiname(&format!("{} {}", e.titel, zeitraum_kurz(e)), "csv"),
        inhalt: als_text(&auswertung_zeilen(e))?,
    })
}

fn zeitraum_kurz(e: &AuswertungErgebnis) -> String {
    e.untertitel
        .split(" · ")
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Die Buchungsliste mit allen Filtern als CSV – alle passenden Buchungen, nicht nur eine Seite.
pub fn buchungen_csv(h: &Haushalt, heute: Tag, anfrage: &liste::Anfrage) -> Ergebnis<Datei> {
    let mut a = anfrage.clone();
    a.seite = None;
    let ansicht = liste::ansicht_mit_seitengroesse(h, heute, &a, usize::MAX)?;
    let ids: Vec<i64> = ansicht.zeilen.iter().map(|z| z.id).collect();
    let umsaetze: HashMap<i64, kategorien::Umsatz> = kategorien::umsaetze_mit_ids(h, &ids)?
        .into_iter()
        .map(|u| (u.id, u))
        .collect();
    let mut zeilen = vec![vec![
        "Datum".to_string(),
        "Gegenpartei".into(),
        "Verwendungszweck".into(),
        "Kategorie".into(),
        "Schlagwörter".into(),
        "Konto".into(),
        "Stand".into(),
        "Betrag (Euro)".into(),
        "Notiz".into(),
    ]];
    for z in &ansicht.zeilen {
        let Some(u) = umsaetze.get(&z.id) else {
            continue;
        };
        zeilen.push(vec![
            datum::anzeigen(u.datum),
            z.name.clone(),
            u.zweck.trim().to_string(),
            z.kategorie.text.clone(),
            ansicht
                .schlagwort_marken
                .get(&z.id.to_string())
                .map(|n| n.join(", "))
                .unwrap_or_default(),
            z.konto.clone(),
            z.stufe.clone(),
            csv_betrag(z.betrag.cent),
            u.notiz.trim().to_string(),
        ]);
    }
    zeilen.push(Vec::new());
    zeilen.push(vec![
        ansicht.einnahmen.titel.clone(),
        csv_betrag(ansicht.einnahmen.betrag.cent),
    ]);
    zeilen.push(vec![
        ansicht.ausgaben.titel.clone(),
        csv_betrag(ansicht.ausgaben.betrag.cent),
    ]);
    if let Some(n) = &ansicht.nicht_im_plan {
        zeilen.push(vec![
            n.kennzahl.titel.clone(),
            csv_betrag(n.kennzahl.betrag.cent),
        ]);
    }
    zeilen.push(vec![format!("Hinweis: {}", ansicht.hinweis_umbuchungen)]);
    let mut titel = format!("Buchungen {}", ansicht.monat_text);
    if a.plan == "ohne" {
        titel.push_str(" ohne Planposten");
    }
    if let Some(p) = ansicht
        .schlagwoerter
        .iter()
        .find(|p| p.wert == a.schlagwort && !p.wert.is_empty())
    {
        titel.push_str(&format!(" {}", p.text));
    }
    Ok(Datei {
        dateiname: dateiname(&titel, "csv"),
        inhalt: als_text(&zeilen)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dateinamen_ohne_verbotene_zeichen() {
        assert_eq!(
            dateiname("Ausgaben für „Tanken“ · 2026/11", "csv"),
            "Ausgaben für Tanken · 2026 11.csv"
        );
        assert_eq!(
            dateiname("Kategorie › Unter", "png"),
            "Kategorie - Unter.png"
        );
        assert_eq!(dateiname("  ", "csv"), "Export.csv");
    }

    #[test]
    fn leerzeilen_ohne_anfuehrungszeichen() {
        let zeilen = vec![
            vec!["Titel".to_string()],
            Vec::new(),
            vec![String::new()],
            vec!["a;b".to_string(), "-1,50".into()],
        ];
        assert_eq!(
            als_text(&zeilen).unwrap(),
            "\u{feff}Titel\r\n\r\n\r\n\"a;b\";-1,50\r\n"
        );
    }
}
