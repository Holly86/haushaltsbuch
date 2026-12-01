//! CSV-Dateien als Tabelle: Trennzeichen erkennen, Zeilen lesen, Kopfzeile finden.

use super::text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabelle {
    /// Alle nicht leeren Zeilen, Zellen ohne Rand-Leerzeichen.
    pub zeilen: Vec<Vec<String>>,
    pub trennzeichen: u8,
    /// Häufigste Spaltenzahl (die der eigentlichen Umsatzzeilen).
    pub spalten: usize,
}

const TRENNZEICHEN: [u8; 4] = *b";,\t|";

fn zeilen_lesen(text: &str, trennzeichen: u8) -> Vec<Vec<String>> {
    let mut leser = csv::ReaderBuilder::new()
        .delimiter(trennzeichen)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut zeilen = Vec::new();
    for satz in leser.records() {
        let Ok(satz) = satz else { continue };
        if let Some(zellen) = zeile_putzen(satz.iter().map(|z| z.trim().to_string()).collect()) {
            zeilen.push(zellen);
        }
    }
    zeilen
}

/// Leere letzte Zellen weg; `None`, wenn die Zeile ganz leer ist.
fn zeile_putzen(mut zellen: Vec<String>) -> Option<Vec<String>> {
    // Viele Banken setzen ein Trennzeichen ans Zeilenende: leere letzte Zelle weg.
    while zellen.len() > 1 && zellen.last().is_some_and(|z| z.is_empty()) {
        zellen.pop();
    }
    if zellen.iter().all(|z| z.is_empty()) {
        return None;
    }
    Some(zellen)
}

/// Tabelle aus fertigen Zeilen (U1: Blatt einer Excel-Datei) – dieselbe Form wie aus CSV:
/// Zellen ohne Rand-Leerzeichen, leere Zeilen und leere letzte Zellen weg.
/// `None`, wenn es keine Tabelle mit mindestens drei Spalten und zwei solchen Zeilen ist.
pub fn aus_zeilen(roh: Vec<Vec<String>>) -> Option<Tabelle> {
    let zeilen: Vec<Vec<String>> = roh
        .into_iter()
        .filter_map(|z| zeile_putzen(z.iter().map(|c| c.trim().to_string()).collect()))
        .collect();
    let (spalten, anzahl) = haeufigste(&zeilen);
    (spalten >= 3 && anzahl >= 2).then_some(Tabelle {
        zeilen,
        trennzeichen: b';',
        spalten,
    })
}

/// Häufigste Spaltenzahl (ab 3) und wie viele Zeilen sie haben.
fn haeufigste(zeilen: &[Vec<String>]) -> (usize, usize) {
    let mut zaehler = std::collections::HashMap::<usize, usize>::new();
    for z in zeilen {
        if z.len() >= 3 {
            *zaehler.entry(z.len()).or_default() += 1;
        }
    }
    zaehler
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)))
        .unwrap_or((0, 0))
}

/// Liest Text als Tabelle. `None`, wenn er nicht wie eine Tabelle mit mindestens drei Spalten aussieht.
pub fn lesen(text: &str) -> Option<Tabelle> {
    let mut beste: Option<(usize, Tabelle)> = None;
    for t in TRENNZEICHEN {
        let zeilen = zeilen_lesen(text, t);
        let (spalten, anzahl) = haeufigste(&zeilen);
        if spalten < 3 || anzahl < 2 {
            continue;
        }
        if beste.as_ref().is_none_or(|(b, _)| anzahl > *b) {
            beste = Some((
                anzahl,
                Tabelle {
                    zeilen,
                    trennzeichen: t,
                    spalten,
                },
            ));
        }
    }
    beste.map(|(_, t)| t)
}

impl Tabelle {
    /// Sucht die Kopfzeile: die erste Zeile mit der üblichen Spaltenzahl, deren Zellen
    /// überwiegend gefüllt und weder Datum noch Betrag sind.
    pub fn kopfzeile(&self) -> Option<usize> {
        self.zeilen.iter().take(40).position(|z| {
            z.len() + 1 >= self.spalten
                && z.len() >= 3
                && z.iter().filter(|c| !c.is_empty()).count() * 2 >= z.len()
                && z.iter().all(|c| {
                    text::datum_lesen(c).is_none() && text::betrag_lesen(c, None).is_none()
                })
        })
    }

    /// Kopfzeile, deren vereinfachte Namen alle `pflicht`-Namen enthalten (für Profile).
    pub fn kopfzeile_mit(&self, pflicht: &[&str]) -> Option<usize> {
        self.zeilen.iter().take(40).position(|z| {
            let namen: Vec<String> = z.iter().map(|c| text::einfach(c)).collect();
            pflicht.iter().all(|p| namen.iter().any(|n| n == p))
        })
    }

    /// Zeilen vor der Kopfzeile (bei manchen Banken Konto und Kontostand).
    pub fn vorspann(&self, kopf: usize) -> &[Vec<String>] {
        &self.zeilen[..kopf]
    }

    pub fn daten(&self, kopf: usize) -> &[Vec<String>] {
        &self.zeilen[kopf + 1..]
    }
}

/// Erkennungszeichen einer Kopfzeile, unter dem eine bestätigte Zuordnung gemerkt wird.
pub fn signatur(kopf: &[String]) -> String {
    kopf.iter()
        .map(|c| text::einfach(c))
        .collect::<Vec<_>>()
        .join("|")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trennzeichen_und_kopfzeile_erkennen() {
        let csv = "\"Konto\";\"DE00 1234\";\n\"Stand\";\"1,00\";\n\n\"Datum\";\"Text\";\"Betrag\";\n\"01.11.2026\";\"A, B\";\"-1,00\";\n\"02.11.2026\";\"C\";\"2,00\";\n";
        let t = lesen(csv).unwrap();
        assert_eq!(t.trennzeichen, b';');
        assert_eq!(t.spalten, 3);
        assert_eq!(t.kopfzeile(), Some(2));
        assert_eq!(t.daten(2).len(), 2);
        assert_eq!(t.daten(2)[0][1], "A, B");
        let komma =
            "Date,Description,Amount\n2026-11-01,\"Shop; Berlin\",-1.00\n2026-11-02,Cafe,2.50\n";
        let t = lesen(komma).unwrap();
        assert_eq!(t.trennzeichen, b',');
        assert_eq!(t.kopfzeile(), Some(0));
        assert!(lesen("Nur ein Satz ohne Tabelle.\nNoch einer.").is_none());
    }
}
