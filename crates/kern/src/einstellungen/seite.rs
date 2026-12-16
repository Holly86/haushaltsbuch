//! Einstellungen › Berechnung: alle Einstellungen ohne eigenen Bereich, gruppiert, mit Klartext,
//! Eingabe nach Art, Prüfung im Kern und „Standard wiederherstellen“.
//!
//! Schritt 5 · U4: Dieselbe Anzeige und Eingabe gibt es für Einstellungen an ihrem eigenen Ort
//! ([`am_ort`], [`am_ort_eingeben`], [`am_ort_standard`]): Die aufrufende Seite nennt ihren Ort, und
//! nur Einstellungen dieses Orts werden angenommen. Geprüft wird erst nach der Art, dann mit den
//! eigenen Prüfungen und Folgen des Orts (z. B. KI: 5 bis 600 Sekunden; Nebenkosten: Vergleichswerte).
//! Geheimnisse gehen hier nie durch – sie haben an ihrem Ort ein eigenes Feld.

use super::orte::{self, Gruppe, Ort};
use super::{Art, DEFINITIONEN, Definition, definition, kategorien_wahl, wert};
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
    /// „text“, „mehrzeilig“, „zahl“, „betrag“, „prozent“, „janein“, „wahl“ oder „kategorien“
    /// (Kästchen, mehrere wählbar; `wert` ist dann die Liste der Kennungen mit Komma).
    pub art: &'static str,
    /// Einheit hinter dem Feld, z. B. „Tage“, „€“, „%“. Leer bei Text und Wahl.
    pub einheit: String,
    /// Bei „wahl“, „janein“ und „kategorien“: die Möglichkeiten.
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
    /// Schritt 10 · A: steht zuerst (üblich oder geändert); sonst hinter „Weitere Einstellungen“.
    pub ueblich: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EinstellungsGruppe {
    pub kennung: String,
    pub titel: String,
    /// „3 von 5 geändert“ oder leer.
    pub geaendert_text: String,
    /// Schritt 10 · A: „Weitere Einstellungen (6)“ – Beschriftung des aufklappbaren Rests; leer,
    /// wenn alle Einstellungen der Gruppe üblich sind.
    pub weitere_text: String,
    /// Übliche zuerst, dann die weiteren (jeweils in der Reihenfolge der Definitionen).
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
        // Die Kästchen hängen vom Haushalt ab: siehe `zeile`.
        Art::Kategorien => ("kategorien", String::new(), Vec::new()),
    }
}

/// Gleicher Wert? Bei Kategorien zählt die Auswahl, nicht die Reihenfolge.
fn gleich(d: &Definition, a: &str, b: &str) -> bool {
    match d.art {
        Art::Kategorien => kategorien_wahl::gleich(a, b),
        _ => a == b,
    }
}

/// Eine Zeile mit allem, was Liste und Seitenpanel brauchen.
pub fn zeile(h: &Haushalt, d: &Definition) -> Ergebnis<EinstellungZeile> {
    let gesetzt = gesetzt(h, d.schluessel)?;
    let wert_jetzt = gesetzt.clone().unwrap_or_else(|| d.standard.to_string());
    let (art, einheit, mut wahl) = eingabe_art(d);
    let (wert_text, standard_text) = if d.art == Art::Kategorien {
        wahl = kategorien_wahl::auswahl(h, &wert_jetzt)?;
        (
            kategorien_wahl::anzeigen(h, &wert_jetzt)?,
            kategorien_wahl::anzeigen(h, d.standard)?,
        )
    } else {
        (
            wert::anzeigen(d, &wert_jetzt),
            wert::anzeigen(d, d.standard),
        )
    };
    let geaendert = gesetzt.is_some_and(|w| !gleich(d, &w, d.standard));
    Ok(EinstellungZeile {
        schluessel: d.schluessel.into(),
        titel: d.titel.into(),
        hinweis: wert::hinweis(d),
        wert_text,
        standard_text,
        geaendert,
        ueblich: geaendert || orte::ueblich(d.schluessel),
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
        // Übliche zuerst; die Reihenfolge innerhalb bleibt (stabile Sortierung).
        eintraege.sort_by_key(|e: &EinstellungZeile| !e.ueblich);
        let weitere = eintraege.iter().filter(|e| !e.ueblich).count();
        let geaendert = eintraege.iter().filter(|e| e.geaendert).count();
        gruppen.push(EinstellungsGruppe {
            kennung: g.kennung().into(),
            titel: g.titel().into(),
            geaendert_text: if geaendert == 0 {
                String::new()
            } else {
                format!("{geaendert} von {} geändert", eintraege.len())
            },
            weitere_text: if weitere == 0 {
                String::new()
            } else {
                format!("Weitere Einstellungen ({weitere})")
            },
            eintraege,
        });
    }

    // Was anderswo steht, in fester Reihenfolge der Orte.
    let andere = [
        Ort::Haushalt,
        Ort::KategorienUndRegeln,
        Ort::DatenUndSicherung,
        Ort::Ki,
        Ort::KiAnbindung,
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

/// Die Einstellung, wenn sie an diesem Ort eingegeben wird. Geheimnisse nie.
fn eingebbar(
    schluessel: &str,
    passt: impl Fn(Ort) -> bool,
) -> Ergebnis<(&'static Definition, Ort)> {
    let d = definition(schluessel)?;
    let ort = orte::ort(schluessel);
    if !passt(ort) {
        return Err(Fehler::Ungueltig(format!(
            "„{}“ wird unter {} eingestellt.",
            d.titel,
            ort.text()
        )));
    }
    if d.geheim {
        return Err(Fehler::Ungueltig(format!(
            "„{}“ wird nur über sein eigenes Feld unter {} eingetragen.",
            d.titel,
            ort.text()
        )));
    }
    Ok((d, ort))
}

/// Nur Einstellungen dieser Seite (Berechnung, Haushalt) werden hier eingegeben. Alle anderen
/// haben an ihrem Ort eigene Prüfungen und Folgen (z. B. Paperless beginnt neu).
fn hier_eingebbar(schluessel: &str) -> Ergebnis<(&'static Definition, Ort)> {
    eingebbar(schluessel, Ort::auf_einstellungsseite)
}

/// Einstellung eines eigenen Orts (Kennung wie [`Ort::kennung`]).
fn am_ort_eingebbar(ort: &str, schluessel: &str) -> Ergebnis<(&'static Definition, Ort)> {
    eingebbar(schluessel, |o| o.hat_kennung(ort))
}

/// Schreibt einen schon nach der Art gelesenen Wert mit den Prüfungen und Folgen des Orts.
fn am_ort_schreiben(h: &Haushalt, d: &Definition, ort: Ort, neu: &str) -> Ergebnis<()> {
    match ort {
        Ort::Ki | Ort::KiAnbindung => crate::ki::einstellung_setzen(h, d.schluessel, neu),
        Ort::Nebenkosten => crate::nebenkosten::einstellung_setzen(h, d.schluessel, neu),
        // Paperless beginnt bei manchen Änderungen neu und braucht dafür die Uhrzeit: nur dort.
        Ort::Paperless => Err(Fehler::Ungueltig(format!(
            "„{}“ wird unter {} eingestellt.",
            d.titel,
            ort.text()
        ))),
        _ => super::setzen(h, d.schluessel, neu),
    }
}

/// Lesen, prüfen, speichern. Entspricht die Eingabe dem Standard, gilt wieder der Standard.
fn speichern(h: &Haushalt, d: &Definition, ort: Ort, eingabe: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let bisher = gesetzt(h, d.schluessel)?;
    let neu = match d.art {
        Art::Kategorien => kategorien_wahl::eingabe_lesen(
            h,
            d.titel,
            eingabe,
            bisher.as_deref().unwrap_or(d.standard),
        )?,
        _ => wert::eingabe_lesen(d, eingabe)?,
    };
    let standard = wert::gespeichert_pruefen(d, d.standard)?;
    let ist_standard = gleich(d, &neu, &standard);
    if ort.auf_einstellungsseite() {
        if ist_standard {
            if bisher.is_some() {
                super::zuruecksetzen(h, d.schluessel)?;
            }
        } else {
            super::setzen(h, d.schluessel, &neu)?;
        }
    } else {
        // Erst die Prüfungen und Folgen des Orts, dann ggf. zurück auf den Standard.
        am_ort_schreiben(h, d, ort, &neu)?;
        if ist_standard {
            super::zuruecksetzen(h, d.schluessel)?;
        }
    }
    let text = match d.art {
        Art::Kategorien => kategorien_wahl::anzeigen(h, &neu)?,
        _ => wert::anzeigen(d, &neu),
    };
    Ok(format!("Gespeichert: {} – {text}.", d.titel))
}

fn standard_setzen(h: &Haushalt, d: &Definition, ort: Ort) -> Ergebnis<String> {
    h.schreibbar()?;
    if !ort.auf_einstellungsseite() {
        // Folgen des Orts (z. B. Erinnerungen neu) mit dem Standard auslösen.
        am_ort_schreiben(h, d, ort, &wert::gespeichert_pruefen(d, d.standard)?)?;
    }
    super::zuruecksetzen(h, d.schluessel)?;
    let text = match d.art {
        Art::Kategorien => kategorien_wahl::anzeigen(h, d.standard)?,
        _ => wert::anzeigen(d, d.standard),
    };
    Ok(format!("{}: wieder der Standard – {text}.", d.titel))
}

/// Eingabe in deutscher Schreibweise prüfen und speichern. Antwort: fertiger Meldungstext.
/// Entspricht die Eingabe dem Standard, gilt wieder der Standard (nicht mehr „geändert“).
pub fn eingeben(h: &Haushalt, schluessel: &str, eingabe: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let (d, ort) = hier_eingebbar(schluessel)?;
    speichern(h, d, ort, eingabe)
}

/// Standard wiederherstellen. Antwort: fertiger Meldungstext mit dem Standard im Klartext.
pub fn standard_wiederherstellen(h: &Haushalt, schluessel: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let (d, ort) = hier_eingebbar(schluessel)?;
    standard_setzen(h, d, ort)
}

// ── Schritt 5 · U4: an ihrem eigenen Ort ändern ──────────────────────────────────────────────

/// Eine Einstellung an ihrem eigenen Ort: Zeile wie unter Berechnung, dazu „nur ansehen“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EinstellungAmOrt {
    pub zeile: EinstellungZeile,
    /// „KI und Automatik“ – wo sie steht.
    pub ort: String,
    pub nur_lesen: bool,
}

/// Anzeige einer Einstellung an ihrem Ort. `ort` ist die Kennung der aufrufenden Seite
/// (z. B. „ki“, „daten-und-sicherung“, „nebenkosten“); andere Einstellungen gibt es hier nicht.
pub fn am_ort(h: &Haushalt, ort: &str, schluessel: &str) -> Ergebnis<EinstellungAmOrt> {
    let (d, o) = am_ort_eingebbar(ort, schluessel)?;
    Ok(EinstellungAmOrt {
        zeile: zeile(h, d)?,
        ort: o.text(),
        nur_lesen: h.ist_nur_lesend(),
    })
}

/// Eingabe an ihrem Ort, geprüft nach der Art und mit den Prüfungen des Orts. Antwort: Meldungstext.
pub fn am_ort_eingeben(
    h: &Haushalt,
    ort: &str,
    schluessel: &str,
    eingabe: &str,
) -> Ergebnis<String> {
    h.schreibbar()?;
    let (d, o) = am_ort_eingebbar(ort, schluessel)?;
    speichern(h, d, o, eingabe)
}

/// Standard wiederherstellen an ihrem Ort. Antwort: Meldungstext.
pub fn am_ort_standard(h: &Haushalt, ort: &str, schluessel: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let (d, o) = am_ort_eingebbar(ort, schluessel)?;
    standard_setzen(h, d, o)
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
            "„KI-Modell“ wird unter System › Anbindungen › KI eingestellt."
        );
    }
}
