//! Schwärzen vor dem Senden: eigene IBANs, Namen, Anschrift und weitere Begriffe werden auf
//! diesem PC durch Platzhalter ersetzt (`[IBAN 1]`, `[Person 1]`, `[Anschrift]`, `[Begriff 1]`).
//!
//! Danach folgt eine strengere **Nachprüfung**: Steht einer der Begriffe noch im Text – auch
//! anders geschrieben (mit Punkten, über einen Zeilenumbruch getrennt, „ue“ statt „ü“) –, gilt das
//! Schwärzen als nicht sicher gelungen. Was dann geschieht, bestimmt die Einstellung
//! `ki.schwaerzen_fallback`.

use crate::{Ergebnis, Haushalt, einstellungen};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Iban,
    Person,
    Anschrift,
    Begriff,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Begriff {
    art: Art,
    wert: String,
    platzhalter: String,
}

/// Alles, was dieser Haushalt nie an die KI schicken will.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Liste {
    begriffe: Vec<Begriff>,
}

/// Was geschieht, wenn die Nachprüfung noch etwas findet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// Nichts senden; ein Mensch bearbeitet es (Rückfrage). Standard.
    Abbrechen,
    /// Trotzdem senden (so weit geschwärzt wie möglich); wird im Protokoll vermerkt.
    Ungeschwaerzt,
    /// Nichts senden und nicht nachfragen: nur ablegen.
    NichtVerarbeiten,
}

impl Fallback {
    pub fn als_text(self) -> &'static str {
        match self {
            Fallback::Abbrechen => "abbrechen",
            Fallback::Ungeschwaerzt => "ungeschwaerzt",
            Fallback::NichtVerarbeiten => "nicht_verarbeiten",
        }
    }

    pub fn aus_text(text: &str) -> Option<Fallback> {
        Some(match text {
            "abbrechen" => Fallback::Abbrechen,
            "ungeschwaerzt" => Fallback::Ungeschwaerzt,
            "nicht_verarbeiten" => Fallback::NichtVerarbeiten,
            _ => return None,
        })
    }
}

pub fn fallback(h: &Haushalt) -> Ergebnis<Fallback> {
    Ok(
        Fallback::aus_text(&einstellungen::lesen(h, "ki.schwaerzen_fallback")?)
            .unwrap_or(Fallback::Abbrechen),
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ersetzt {
    pub platzhalter: String,
    pub anzahl: usize,
}

/// Ergebnis des Schwärzens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Geschwaerzt {
    /// So würde der Text gesendet.
    pub text: String,
    pub ersetzt: Vec<Ersetzt>,
    /// Die Nachprüfung hat nichts mehr gefunden.
    pub sicher: bool,
    /// Wie viele Begriffe die Nachprüfung noch gefunden hat (ohne sie zu nennen).
    pub reste: usize,
}

impl Liste {
    /// Liste aus einzelnen Angaben bauen (auch für Tests und die Probe).
    pub fn aus(ibans: &[String], personen: &[String], anschrift: &str, begriffe: &str) -> Liste {
        let mut liste = Vec::new();
        let mut nr = 0;
        for iban in ibans {
            let normal = crate::auszug::iban_normal(iban);
            if normal.len() < 8 {
                continue;
            }
            nr += 1;
            // Deutsche IBAN: die letzten 10 Stellen sind die Kontonummer, die oft allein dasteht.
            if normal.starts_with("DE") && normal.len() == 22 {
                let konto = normal[12..].trim_start_matches('0');
                if konto.len() >= 6 {
                    liste.push(Begriff {
                        art: Art::Iban,
                        wert: konto.to_string(),
                        platzhalter: format!("[Kontonummer {nr}]"),
                    });
                }
            }
            liste.push(Begriff {
                art: Art::Iban,
                wert: normal,
                platzhalter: format!("[IBAN {nr}]"),
            });
        }
        for (i, name) in personen.iter().enumerate() {
            let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
            if name.chars().count() < 2 {
                continue;
            }
            let platzhalter = format!("[Person {}]", i + 1);
            let teile: Vec<&str> = name.split(' ').collect();
            if teile.len() > 1 {
                for teil in teile.iter().filter(|t| t.chars().count() >= 3) {
                    liste.push(Begriff {
                        art: Art::Person,
                        wert: (*teil).to_string(),
                        platzhalter: platzhalter.clone(),
                    });
                }
            }
            liste.push(Begriff {
                art: Art::Person,
                wert: name,
                platzhalter,
            });
        }
        for teil in anschrift.split(['\n', ',', ';']) {
            let teil = teil.split_whitespace().collect::<Vec<_>>().join(" ");
            if teil.chars().count() < 3 {
                continue;
            }
            // „Musterweg 12“: auch der Straßenname allein gehört zur Anschrift.
            if let Some(erstes) = teil.split(' ').next()
                && erstes != teil
                && erstes.chars().count() >= 5
                && erstes.chars().all(char::is_alphabetic)
            {
                liste.push(Begriff {
                    art: Art::Anschrift,
                    wert: erstes.to_string(),
                    platzhalter: "[Anschrift]".into(),
                });
            }
            liste.push(Begriff {
                art: Art::Anschrift,
                wert: teil,
                platzhalter: "[Anschrift]".into(),
            });
        }
        let mut nr = 0;
        for zeile in begriffe.split(['\n', ';']) {
            let zeile = zeile.split_whitespace().collect::<Vec<_>>().join(" ");
            if zeile.chars().count() < 3 {
                continue;
            }
            nr += 1;
            liste.push(Begriff {
                art: Art::Begriff,
                wert: zeile,
                platzhalter: format!("[Begriff {nr}]"),
            });
        }
        Liste { begriffe: liste }
    }

    /// Wie viele Angaben je Art geschwärzt werden (für die Oberfläche).
    pub fn anzahl(&self, art: Art) -> usize {
        let mut platzhalter: Vec<&str> = self
            .begriffe
            .iter()
            .filter(|b| b.art == art && !b.platzhalter.starts_with("[Kontonummer"))
            .map(|b| b.platzhalter.as_str())
            .collect();
        platzhalter.sort_unstable();
        platzhalter.dedup();
        platzhalter.len()
    }

    pub fn ist_leer(&self) -> bool {
        self.begriffe.is_empty()
    }

    /// T3: Setzt in einer Antwort der KI die Platzhalter wieder ein – nur auf diesem PC, nur zum
    /// Anzeigen. Je Platzhalter gilt die längste Angabe (ganzer Name statt Vorname).
    pub fn zurueck(&self, text: &str) -> String {
        let mut je_platzhalter: Vec<(&str, &str)> = Vec::new();
        for b in &self.begriffe {
            match je_platzhalter
                .iter_mut()
                .find(|(p, _)| *p == b.platzhalter.as_str())
            {
                Some(eintrag) if eintrag.1.chars().count() < b.wert.chars().count() => {
                    eintrag.1 = &b.wert;
                }
                Some(_) => {}
                None => je_platzhalter.push((&b.platzhalter, &b.wert)),
            }
        }
        // „[Person 12]“ vor „[Person 1]“ ersetzen.
        je_platzhalter.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        let mut aus = text.to_string();
        for (platzhalter, wert) in je_platzhalter {
            aus = aus.replace(platzhalter, wert);
        }
        aus
    }
}

/// Die Liste dieses Haushalts: IBANs der Konten, Personen, Anschrift und weitere Begriffe.
pub fn liste(h: &Haushalt) -> Ergebnis<Liste> {
    let spalte = |sql: &str| -> Ergebnis<Vec<String>> {
        let mut stmt = h.conn.prepare(sql)?;
        let werte = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        Ok(werte)
    };
    let ibans =
        spalte("SELECT iban FROM konto WHERE iban IS NOT NULL AND trim(iban) <> '' ORDER BY id")?;
    let personen = spalte("SELECT name FROM person ORDER BY id")?;
    Ok(Liste::aus(
        &ibans,
        &personen,
        &einstellungen::lesen(h, "ki.anschrift")?,
        &einstellungen::lesen(h, "ki.schwaerzen_begriffe")?,
    ))
}

fn ist_zwischenraum(c: char) -> bool {
    c.is_whitespace() || c == '\u{a0}'
}

fn gleich(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// Sucht `teile` ab Position `start`. Zwischen den Teilen dürfen (`pflicht` = false) oder müssen
/// (`pflicht` = true) Leerzeichen oder Zeilenumbrüche stehen. Rückgabe: Ende des Treffers.
fn passt_ab(text: &[char], start: usize, teile: &[Vec<char>], pflicht: bool) -> Option<usize> {
    let mut i = start;
    for (n, teil) in teile.iter().enumerate() {
        if n > 0 {
            let vor = i;
            while i < text.len() && ist_zwischenraum(text[i]) {
                i += 1;
            }
            if pflicht && i == vor {
                return None;
            }
        }
        for c in teil {
            if i >= text.len() || !gleich(text[i], *c) {
                return None;
            }
            i += 1;
        }
    }
    Some(i)
}

struct Treffer {
    von: usize,
    bis: usize,
    platzhalter: String,
}

fn treffer_suchen(text: &[char], b: &Begriff) -> Vec<Treffer> {
    let (teile, pflicht): (Vec<Vec<char>>, bool) = match b.art {
        // IBAN: Zeichen für Zeichen, beliebig mit Leerzeichen gruppiert.
        Art::Iban => (b.wert.chars().map(|c| vec![c]).collect(), false),
        _ => (
            b.wert
                .split_whitespace()
                .map(|w| w.chars().collect())
                .collect(),
            true,
        ),
    };
    let mut gefunden = Vec::new();
    if teile.is_empty() {
        return gefunden;
    }
    let mut i = 0;
    while i < text.len() {
        let frei_davor = i == 0 || !text[i - 1].is_alphanumeric();
        if frei_davor && let Some(mut ende) = passt_ab(text, i, &teile, pflicht) {
            // „Toms Rechnung“: das angehängte s gehört zum Namen.
            if b.art == Art::Person
                && ende < text.len()
                && text[ende] == 's'
                && text.get(ende + 1).is_none_or(|c| !c.is_alphanumeric())
            {
                ende += 1;
            }
            if text.get(ende).is_none_or(|c| !c.is_alphanumeric()) {
                gefunden.push(Treffer {
                    von: i,
                    bis: ende,
                    platzhalter: b.platzhalter.clone(),
                });
                i = ende;
                continue;
            }
        }
        i += 1;
    }
    gefunden
}

/// Kleinbuchstaben, Umlaute ausgeschrieben, nur Buchstaben und Ziffern.
fn eng(text: &str) -> String {
    let mut s = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => s.push_str("ae"),
            'ö' => s.push_str("oe"),
            'ü' => s.push_str("ue"),
            'ß' => s.push_str("ss"),
            c if c.is_alphanumeric() => s.push(c),
            _ => {}
        }
    }
    s
}

/// Nachprüfung: Wie viele Begriffe stehen (auch anders geschrieben) noch im Text?
fn reste_zaehlen(liste: &Liste, text: &str) -> usize {
    // Unsere eigenen Platzhalter zählen nicht als Text.
    let mut ohne = text.to_string();
    for b in &liste.begriffe {
        ohne = ohne.replace(&b.platzhalter, " ");
    }
    let alles = eng(&ohne);
    // Wörter; ein Wort, das am Zeilenende getrennt wurde („Muster-↵weg“), zählt als eines.
    let zeichen: Vec<char> = ohne.chars().collect();
    let mut verbunden = String::new();
    let mut i = 0;
    while i < zeichen.len() {
        if zeichen[i] == '-' {
            let mut j = i + 1;
            let mut umbruch = false;
            while j < zeichen.len() && ist_zwischenraum(zeichen[j]) {
                umbruch |= zeichen[j] == '\n';
                j += 1;
            }
            if umbruch {
                i = j;
                continue;
            }
        }
        verbunden.push(zeichen[i]);
        i += 1;
    }
    let woerter: Vec<String> = verbunden
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(eng)
        .collect();
    let mut gefunden: Vec<&str> = Vec::new();
    for b in &liste.begriffe {
        let e = eng(&b.wert);
        if e.is_empty() {
            continue;
        }
        let ein_wort = !b.wert.contains(' ') && b.wert.chars().all(char::is_alphabetic);
        let da = if ein_wort {
            woerter
                .iter()
                .any(|w| *w == e || (b.art == Art::Person && w.strip_suffix('s') == Some(&e)))
        } else {
            alles.contains(&e)
        };
        if da && !gefunden.contains(&b.platzhalter.as_str()) {
            gefunden.push(&b.platzhalter);
        }
    }
    gefunden.len()
}

/// Ersetzt alle Begriffe der Liste durch Platzhalter und prüft das Ergebnis nach.
pub fn schwaerzen(liste: &Liste, text: &str) -> Geschwaerzt {
    let zeichen: Vec<char> = text.chars().collect();
    let mut treffer: Vec<Treffer> = liste
        .begriffe
        .iter()
        .flat_map(|b| treffer_suchen(&zeichen, b))
        .collect();
    // Längere Treffer gewinnen (ganzer Name vor Vorname, IBAN vor Kontonummer).
    treffer.sort_by(|a, b| {
        (b.bis - b.von)
            .cmp(&(a.bis - a.von))
            .then(a.von.cmp(&b.von))
    });
    let mut gewaehlt: Vec<Treffer> = Vec::new();
    for t in treffer {
        if gewaehlt.iter().all(|g| t.bis <= g.von || t.von >= g.bis) {
            gewaehlt.push(t);
        }
    }
    gewaehlt.sort_by_key(|t| t.von);
    let mut aus = String::with_capacity(text.len());
    let mut ersetzt: Vec<Ersetzt> = Vec::new();
    let mut pos = 0;
    for t in &gewaehlt {
        aus.extend(&zeichen[pos..t.von]);
        aus.push_str(&t.platzhalter);
        pos = t.bis;
        match ersetzt.iter_mut().find(|e| e.platzhalter == t.platzhalter) {
            Some(e) => e.anzahl += 1,
            None => ersetzt.push(Ersetzt {
                platzhalter: t.platzhalter.clone(),
                anzahl: 1,
            }),
        }
    }
    aus.extend(&zeichen[pos..]);
    let reste = reste_zaehlen(liste, &aus);
    Geschwaerzt {
        text: aus,
        ersetzt,
        sicher: reste == 0,
        reste,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn liste() -> Liste {
        Liste::aus(
            &["DE00 2505 0180 0000 1111 01".to_string()],
            &["Tom Sommer".to_string(), "Lena".to_string()],
            "Musterweg 12\n12345 Beispielstadt",
            "Kundennummer 4711-B",
        )
    }

    #[test]
    fn ersetzt_alles_durch_platzhalter() {
        let g = schwaerzen(
            &liste(),
            "Rechnung an Tom Sommer, Musterweg 12, 12345 Beispielstadt.\n\
             Toms Konto: de00250501800000111101 oder DE00 2505 0180 0000 1111 01, Konto 111101.\n\
             Gruß an LENA. Kundennummer  4711-B. Sommerreifen 320,00 €",
        );
        assert!(g.sicher, "{g:?}");
        assert_eq!(
            g.text,
            "Rechnung an [Person 1], [Anschrift], [Anschrift].\n\
             [Person 1] Konto: [IBAN 1] oder [IBAN 1], Konto [Kontonummer 1].\n\
             Gruß an [Person 2]. [Begriff 1]. Sommerreifen 320,00 €"
        );
        let anzahl = |p: &str| {
            g.ersetzt
                .iter()
                .find(|e| e.platzhalter == p)
                .unwrap()
                .anzahl
        };
        assert_eq!(anzahl("[IBAN 1]"), 2);
        assert_eq!(anzahl("[Person 1]"), 2);
    }

    #[test]
    fn teile_von_woertern_bleiben() {
        let l = Liste::aus(&[], &["Tom".into(), "Lena".into()], "", "");
        let g = schwaerzen(&l, "Automat, Tomate und Ballenabgabe bei Tom.");
        assert_eq!(g.text, "Automat, Tomate und Ballenabgabe bei [Person 1].");
        assert!(g.sicher);
    }

    #[test]
    fn nachpruefung_findet_andere_schreibweisen() {
        // IBAN mit Punkten, Straße am Zeilenende getrennt, Umlaut ausgeschrieben.
        let l = Liste::aus(
            &["DE00 2505 0180 0000 1111 01".to_string()],
            &["Jörg Beispiel".to_string()],
            "Musterweg 12",
            "",
        );
        for text in [
            "Konto DE00.2505.0180.0000.1111.01",
            "wohnhaft Muster-\nweg 12",
            "Herr Joerg hat bezahlt",
        ] {
            let g = schwaerzen(&l, text);
            assert!(!g.sicher, "{text}");
            assert!(g.reste >= 1, "{text}");
        }
        assert!(schwaerzen(&l, "Herr Jörg Beispiel, Musterweg 12").sicher);
    }

    #[test]
    fn anzahl_je_art() {
        let l = liste();
        assert_eq!(l.anzahl(Art::Iban), 1);
        assert_eq!(l.anzahl(Art::Person), 2);
        assert_eq!(l.anzahl(Art::Anschrift), 1);
        assert_eq!(l.anzahl(Art::Begriff), 1);
        assert!(Liste::aus(&[], &[], "", "").ist_leer());
    }
}
