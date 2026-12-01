//! Einstellungen › Berechnung: alle Einstellungen ohne eigenen Bereich, gruppiert, mit Klartext,
//! Eingabe nach Art, Prüfung im Kern und „Standard wiederherstellen“.

use super::orte::{self, Gruppe, Ort};
use super::{DEFINITIONEN, Definition, definition, wert};
use crate::datei::Haushalt;
use crate::fehler::{Ergebnis, Fehler};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

/// Ein Punkt einer Auswahl: gespeicherter Wert und Klartext.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Auswahlpunkt {
    pub wert: String,
    pub text: String,
}

/// Welche Eingabe zur Einstellung passt. Die Oberfläche zeigt nur an, was hier steht.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Eingabe {
    /// „text“, „mehrzeilig“, „zahl“, „betrag“, „prozent“, „janein“ oder „wahl“.
    pub art: &'static str,
    /// Einheit hinter dem Feld, z. B. „Tage“, „€“, „%“. Leer bei Text und Wahl.
    pub einheit: String,
    /// Nur bei „wahl“ und „janein“: die Möglichkeiten.
    pub wahl: Vec<Auswahlpunkt>,
    /// Inhalt des Felds beim Öffnen (Betrag „1.000,00“, Wahl als Kennung). Bei Geheimnissen leer.
    pub wert: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EinstellungZeile {
    pub schluessel: String,
    pub titel: String,
    pub hinweis: String,
    /// Wert im Klartext („1.000,00 €“, „15 Tage“, „Niedersachsen“). Geheimnisse nur „eingetragen“.
    pub wert_text: String,
    /// Standard im Klartext.
    pub standard_text: String,
    /// Weicht der Wert vom Standard ab?
    pub geaendert: bool,
    pub geheim: bool,
    pub eingabe: Eingabe,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EinstellungsGruppe {
    pub kennung: String,
    pub titel: String,
    /// „3 von 5 geändert“ oder leer.
    pub geaendert_text: String,
    pub eintraege: Vec<EinstellungZeile>,
}

/// Einstellungen, die an anderer Stelle stehen (Sprung dorthin).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OrtVerweis {
    pub titel: String,
    /// „KI verwenden, KI-Modell, …“ – die Titel der Einstellungen dort.
    pub inhalt: String,
    pub anzahl_text: String,
    pub seite: String,
    pub reiter: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BerechnungAnsicht {
    pub gruppen: Vec<EinstellungsGruppe>,
    pub anderswo: Vec<OrtVerweis>,
    pub nur_lesen: bool,
}

/// Gespeicherter Wert (falls gesetzt).
fn gesetzt(h: &Haushalt, schluessel: &str) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row(
            "SELECT wert FROM einstellung WHERE schluessel = ?1",
            params![schluessel],
            |r| r.get(0),
        )
        .optional()?)
}

fn eingabe_art(d: &Definition) -> (&'static str, String, Vec<Auswahlpunkt>) {
    use super::Art;
    let punkte = |liste: &[(&str, &str)]| {
        liste
            .iter()
            .map(|(wert, text)| Auswahlpunkt {
                wert: (*wert).into(),
                text: (*text).into(),
            })
            .collect()
    };
    match d.art {
        Art::Text => ("text", String::new(), Vec::new()),
        Art::Mehrzeilig => ("mehrzeilig", String::new(), Vec::new()),
        Art::Zahl(einheit) => ("zahl", einheit.into(), Vec::new()),
        Art::Betrag => ("betrag", "€".into(), Vec::new()),
        Art::Prozent => ("prozent", "%".into(), Vec::new()),
        Art::JaNein => (
            "janein",
            String::new(),
            punkte(&[("ja", "ja"), ("nein", "nein")]),
        ),
        Art::Wahl(liste) => ("wahl", String::new(), punkte(liste)),
    }
}

/// Eine Zeile mit allem, was Liste und Seitenpanel brauchen.
pub fn zeile(h: &Haushalt, d: &Definition) -> Ergebnis<EinstellungZeile> {
    let gesetzt = gesetzt(h, d.schluessel)?;
    let wert_jetzt = gesetzt.clone().unwrap_or_else(|| d.standard.to_string());
    let (art, einheit, wahl) = eingabe_art(d);
    Ok(EinstellungZeile {
        schluessel: d.schluessel.into(),
        titel: d.titel.into(),
        hinweis: wert::hinweis(d),
        wert_text: wert::anzeigen(d, &wert_jetzt),
        standard_text: wert::anzeigen(d, d.standard),
        geaendert: gesetzt.is_some_and(|w| w != d.standard),
        geheim: d.geheim,
        eingabe: Eingabe {
            art,
            einheit,
            wahl,
            wert: wert::eingabe_wert(d, &wert_jetzt),
        },
    })
}

fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Alles für Einstellungen › Berechnung.
pub fn berechnung(h: &Haushalt) -> Ergebnis<BerechnungAnsicht> {
    let mut gruppen = Vec::new();
    for g in Gruppe::ALLE {
        let mut eintraege = Vec::new();
        for d in DEFINITIONEN
            .iter()
            .filter(|d| orte::ort(d.schluessel) == Ort::Berechnung(g))
        {
            eintraege.push(zeile(h, d)?);
        }
        if eintraege.is_empty() {
            continue;
        }
        let geaendert = eintraege.iter().filter(|e| e.geaendert).count();
        gruppen.push(EinstellungsGruppe {
            kennung: g.kennung().into(),
            titel: g.titel().into(),
            geaendert_text: if geaendert == 0 {
                String::new()
            } else {
                format!("{geaendert} von {} geändert", eintraege.len())
            },
            eintraege,
        });
    }

    // Was anderswo steht, in fester Reihenfolge der Orte.
    let andere = [
        Ort::Haushalt,
        Ort::KategorienUndRegeln,
        Ort::Bankzugang,
        Ort::DatenUndSicherung,
        Ort::Ki,
        Ort::Paperless,
        Ort::Ordner,
        Ort::Nebenkosten,
    ];
    let mut anderswo = Vec::new();
    for o in andere {
        let titel: Vec<&str> = DEFINITIONEN
            .iter()
            .filter(|d| orte::ort(d.schluessel) == o)
            .map(|d| d.titel)
            .collect();
        if titel.is_empty() {
            continue;
        }
        let (seite, reiter) = o.sprung();
        anderswo.push(OrtVerweis {
            titel: o.text(),
            inhalt: titel.join(", "),
            anzahl_text: anzahl(titel.len(), "Einstellung", "Einstellungen"),
            seite: seite.into(),
            reiter: reiter.map(Into::into),
        });
    }

    Ok(BerechnungAnsicht {
        gruppen,
        anderswo,
        nur_lesen: h.ist_nur_lesend(),
    })
}

/// Nur Einstellungen dieser Seite (Berechnung, Haushalt) werden hier eingegeben. Alle anderen
/// haben an ihrem Ort eigene Prüfungen und Folgen (z. B. Paperless beginnt neu).
fn hier_eingebbar(schluessel: &str) -> Ergebnis<&'static Definition> {
    let d = definition(schluessel)?;
    let ort = orte::ort(schluessel);
    if !ort.auf_einstellungsseite() {
        return Err(Fehler::Ungueltig(format!(
            "„{}“ wird unter {} eingestellt.",
            d.titel,
            ort.text()
        )));
    }
    Ok(d)
}

/// Eingabe in deutscher Schreibweise prüfen und speichern. Antwort: fertiger Meldungstext.
/// Entspricht die Eingabe dem Standard, gilt wieder der Standard (nicht mehr „geändert“).
pub fn eingeben(h: &Haushalt, schluessel: &str, eingabe: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let d = hier_eingebbar(schluessel)?;
    let neu = wert::eingabe_lesen(d, eingabe)?;
    let standard = wert::gespeichert_pruefen(d, d.standard)?;
    if neu == standard {
        if gesetzt(h, schluessel)?.is_some() {
            super::zuruecksetzen(h, schluessel)?;
        }
    } else {
        super::setzen(h, schluessel, &neu)?;
    }
    Ok(format!(
        "Gespeichert: {} – {}.",
        d.titel,
        wert::anzeigen(d, &neu)
    ))
}

/// Standard wiederherstellen. Antwort: fertiger Meldungstext mit dem Standard im Klartext.
pub fn standard_wiederherstellen(h: &Haushalt, schluessel: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let d = hier_eingebbar(schluessel)?;
    super::zuruecksetzen(h, schluessel)?;
    Ok(format!(
        "{}: wieder der Standard – {}.",
        d.titel,
        wert::anzeigen(d, d.standard)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eingeben_und_standard() {
        let dir = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&dir.path().join("h.hhb"), "geheim-1234", "T").unwrap();
        let meldung = eingeben(&h, "rechnen.mindestreserve_cent", "500,00 €").unwrap();
        assert_eq!(meldung, "Gespeichert: Mindestreserve – 500,00 €.");
        assert_eq!(
            super::super::lesen(&h, "rechnen.mindestreserve_cent").unwrap(),
            "50000"
        );
        let z = zeile(&h, definition("rechnen.mindestreserve_cent").unwrap()).unwrap();
        assert!(z.geaendert);
        assert_eq!(z.wert_text, "500,00 €");
        assert_eq!(z.standard_text, "1.000,00 €");
        assert_eq!(z.eingabe.wert, "500,00");
        // Standard eingegeben → wieder Standard, nicht „geändert“.
        eingeben(&h, "rechnen.mindestreserve_cent", "1.000").unwrap();
        let z = zeile(&h, definition("rechnen.mindestreserve_cent").unwrap()).unwrap();
        assert!(!z.geaendert);
        // Anderswo eingestellt: hier nicht.
        let fehler = eingeben(&h, "ki.modell", "x").unwrap_err().to_string();
        assert_eq!(
            fehler,
            "„KI-Modell“ wird unter KI und Automatik eingestellt."
        );
    }
}
