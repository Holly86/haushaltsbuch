//! Vorschau-Daten von AP1: Spaltenzuordnung einer erfundenen, unbekannten CSV-Datei.
//!
//! Schlüssel:
//! - `import_spaltenvorschlag`: `import::Spaltenvorschlag`
//! - `import_ergebnis`: `import::ImportErgebnis`, wie es nach dem Bestätigen in der Vorschau erscheint
//! - `import_probe_ohne_datum`, `import_probe_ohne_betrag`, `import_probe_ohne_beides`:
//!   `import::Spaltenprobe`, wenn im Vorschlag Pflichtspalten abgewählt werden

use crate::datum::Tag;
use crate::import::{self, ImportErgebnis, Zuordnung};
use crate::{Ergebnis, Fehler, Haushalt};
use serde_json::{Map, Value};

/// Erfundener Export einer Haushaltskasse mit getrennten Spalten für Ausgang und Eingang.
const BEISPIEL: &str = "Kassenbuch Haushalt (erfunden)\n\
Erstellt am 30.11.2026\n\
\n\
Tag;Vorgang;Partner;Ausgang;Eingang;Bemerkung\n\
02.11.2026;Einzahlung;Lena;;50,00;Kasse aufgefüllt\n\
07.11.2026;Einkauf;Wochenmarkt;12,60;;Obst und Gemüse\n\
14.11.2026;Einkauf;Bäckerei Krume;3,90;;Brötchen\n\
21.11.2026;Einkauf;Wochenmarkt;9,75;;Käse\n\
30.11.2026;Einkauf;Eisdiele;6,40;;Ausflug\n";

pub(super) fn eintraege(_h: &Haushalt, _heute: Tag) -> Ergebnis<Map<String, Value>> {
    let gelesen = import::lesen(BEISPIEL.as_bytes(), "kassenbuch.csv")?;
    let vorschlag = gelesen
        .spalten_vorschlag
        .ok_or_else(|| Fehler::Ungueltig("Beispiel für die Spaltenzuordnung fehlt.".into()))?;
    let ergebnis = ImportErgebnis {
        format: gelesen.format,
        kennung: gelesen.kennung,
        berichte: vec![],
        wartend: vec![],
        spalten_vorschlag: None,
        hinweise: vec![],
        text: format!(
            "Vorschau: Hier würden jetzt {} Umsätze eingelesen. Es wurde nichts geschrieben.",
            vorschlag.probe.lesbar
        ),
    };
    let mut m = Map::new();
    m.insert(
        "import_spaltenvorschlag".into(),
        serde_json::to_value(&vorschlag)?,
    );
    m.insert("import_ergebnis".into(), serde_json::to_value(&ergebnis)?);
    let ohne_datum = Zuordnung {
        datum: None,
        ..vorschlag.zuordnung.clone()
    };
    let ohne_betrag = Zuordnung {
        betrag: None,
        soll: None,
        haben: None,
        ..vorschlag.zuordnung.clone()
    };
    let ohne_beides = Zuordnung {
        datum: None,
        ..ohne_betrag.clone()
    };
    for (schluessel, z) in [
        ("import_probe_ohne_datum", ohne_datum),
        ("import_probe_ohne_betrag", ohne_betrag),
        ("import_probe_ohne_beides", ohne_beides),
    ] {
        let probe = import::spalten_probe_aus(BEISPIEL.as_bytes(), &z)?;
        m.insert(schluessel.into(), serde_json::to_value(&probe)?);
    }
    Ok(m)
}
