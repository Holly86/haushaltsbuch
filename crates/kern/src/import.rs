//! AP1 · Import aus Bank- und App-Exporten (CSV, camt) und Erkennen derselben Buchung über
//! mehrere Quellen. Liefert `crate::auszug::Auszug` an `crate::auszug::buchen`.
//! Siehe docs/PLAN-SCHRITT-1.md.

use crate::{Ergebnis, Haushalt};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
/// Führt die übrigen Schritte aus. Danach erledigt `aufgaben::beantworten` die Aufgabe.
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

/// Ergebnis des Lesens einer Exportdatei. Ein Export kann mehrere Konten enthalten.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gelesen {
    /// Für Menschen, z. B. „Finanzguru-Export“ oder „camt.053 (Sparkasse)“.
    pub format: String,
    /// Technisch, z. B. `csv-finanzguru`, `camt053`. Steht in `herkunft.format`.
    pub kennung: String,
    pub auszuege: Vec<crate::auszug::Auszug>,
    pub hinweise: Vec<String>,
}

/// Versteht der Import diese Datei (Bank- oder App-Export)? Schnell, ohne alles zu lesen.
/// Stand AP0: nur nach Dateiendung. AP1 ersetzt das.
pub fn erkennen(_inhalt: &[u8], dateiname: &str) -> bool {
    let klein = dateiname.to_lowercase();
    klein.ends_with(".csv") || klein.ends_with(".xml")
}

/// Liest einen Export in Auszüge (je Konto einer). Stand AP0: noch nicht vorhanden.
pub fn lesen(_inhalt: &[u8], _dateiname: &str) -> Ergebnis<Gelesen> {
    Err(crate::Fehler::Ungueltig(
        "Das Einlesen von Exporten kommt noch.".into(),
    ))
}
