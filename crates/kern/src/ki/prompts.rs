//! Schritt 10 · I: die Prompt-Bibliothek. Jede Anweisung an die KI liegt als eigene Datei unter
//! `crates/kern/prompts/<name>.md` und wird fest ins Programm eingebaut (`include_str!`).
//!
//! Aufbau einer Datei:
//!
//! ```text
//! ---
//! name: erklaeren
//! version: 2
//! zweck: Einen Rechenweg in zwei bis vier Sätzen erklären
//! schema: {"erklaerung": "Text", "unsicher": false}
//! temperatur: 0.3
//! antwort_token: 400
//! ---
//! # Rolle
//! …
//! ```
//!
//! - Der Kopf nennt Name, Version, Zweck, das Ausgabeschema (ein Beispielobjekt) und – je Prompt –
//!   Temperatur und Antwortlänge. Der Rest ist die Anweisung, wie sie an das Modell geht
//!   (Abschnitte Rolle, Aufgabe, Eingabe, Ausgabe, Regeln, Beispiele).
//! - `{{name}}` ist ein Platzhalter, den [`Prompt::einsetzen`] füllt (z. B. die Liste der
//!   Dokumentarten). `{{inhalt_regel}}` setzt der Loader selbst ein ([`super::INHALT_REGEL`]).
//! - `[[wenn name]] … [[sonst]] … [[ende]]` wählt einen von zwei Textteilen (ohne Schachtelung);
//!   „wahr“ ist ein Wert, der nicht leer ist.
//! - Eine neue Fassung bekommt eine höhere Version. Name und Version stehen in jeder Zeile des
//!   KI-Protokolls („erklaeren v2“); gleicher Inhalt mit neuer Fassung wird neu gefragt, weil die
//!   Anweisung Teil der Kennung eines Auftrags ist.
//!
//! Fehler in einer Datei (fehlender Kopf, unbekannter Platzhalter) sind Programmierfehler; die
//! Tests dieses Moduls laden und füllen jeden Prompt.

use super::INHALT_REGEL;
use std::sync::OnceLock;

/// Eine Anweisung aus der Bibliothek, noch mit Platzhaltern.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub name: String,
    pub version: u32,
    pub zweck: String,
    /// Das Ausgabeschema als Beispielobjekt (eine Zeile JSON, zum Nachlesen und für den Prüfstand).
    pub schema: String,
    /// Temperatur in Hundertsteln (20 = 0,2); `None` = Vorgabe des Modells.
    pub temperatur: Option<u16>,
    /// Höchstlänge der Antwort in Token; `None` = Vorgabe des Modells.
    pub antwort_token: Option<u32>,
    /// Die Anweisung selbst.
    pub text: String,
}

/// Eine gefüllte Anweisung, fertig zum Senden.
#[derive(Clone, Debug, PartialEq)]
pub struct Fertig {
    pub name: String,
    pub version: u32,
    pub system: String,
    pub temperatur: Option<u16>,
    pub antwort_token: Option<u32>,
}

impl Fertig {
    /// „erklaeren v2“ – so steht der Prompt im Protokoll.
    pub fn kennung(&self) -> String {
        format!("{} v{}", self.name, self.version)
    }
}

macro_rules! dateien {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../prompts/", $name, ".md")))),*]
    };
}

/// Alle Dateien der Bibliothek. Eine neue Datei wird hier eingetragen.
const DATEIEN: &[(&str, &str)] = dateien![
    "analyse",
    "assistent",
    "auswerten",
    "befehl",
    "beleg_bargeld",
    "beleg_garantie",
    "beleg_kauf",
    "beleg_zahlung",
    "bericht_text",
    "betrieb_ausgabe",
    "betrieb_forderung",
    "dokumentart",
    "erklaeren",
    "jahresabschluss",
    "kategorisieren",
    "kontoauszug",
    "markt_kredit",
    "markt_tarif",
    "nebenkosten",
    "schlagwoerter",
    "szenario",
    "verbindungstest",
    "vorschlag_einordnen",
    "vorschlag_ergaenzen",
    "zaehlerfoto",
];

fn lesen(name: &str, datei: &str) -> Result<Prompt, String> {
    let datei = datei.replace("\r\n", "\n");
    let rest = datei
        .strip_prefix("---\n")
        .ok_or_else(|| format!("{name}: Der Kopf beginnt nicht mit ---"))?;
    let (kopf, text) = rest
        .split_once("\n---\n")
        .ok_or_else(|| format!("{name}: Der Kopf endet nicht mit ---"))?;
    let mut p = Prompt {
        name: String::new(),
        version: 0,
        zweck: String::new(),
        schema: String::new(),
        temperatur: None,
        antwort_token: None,
        text: text.trim().to_string(),
    };
    for zeile in kopf.lines().filter(|z| !z.trim().is_empty()) {
        let (feld, wert) = zeile
            .split_once(':')
            .ok_or_else(|| format!("{name}: Kopfzeile ohne Doppelpunkt: {zeile}"))?;
        let wert = wert.trim();
        match feld.trim() {
            "name" => p.name = wert.to_string(),
            "version" => {
                p.version = wert
                    .parse()
                    .map_err(|_| format!("{name}: version ist keine Zahl"))?
            }
            "zweck" => p.zweck = wert.to_string(),
            "schema" => p.schema = wert.to_string(),
            "temperatur" => {
                p.temperatur = Some(temperatur_lesen(wert).ok_or_else(|| {
                    format!("{name}: temperatur muss zwischen 0 und 2 liegen (z. B. 0.2)")
                })?)
            }
            "antwort_token" => {
                p.antwort_token = Some(
                    wert.parse()
                        .ok()
                        .filter(|t| (16..=32_000).contains(t))
                        .ok_or_else(|| {
                            format!("{name}: antwort_token ist keine brauchbare Zahl")
                        })?,
                )
            }
            anders => return Err(format!("{name}: unbekanntes Feld im Kopf: {anders}")),
        }
    }
    if p.name != name {
        return Err(format!(
            "{name}: Der Name im Kopf („{}“) passt nicht zum Dateinamen",
            p.name
        ));
    }
    if p.version == 0 || p.zweck.is_empty() || p.schema.is_empty() || p.text.is_empty() {
        return Err(format!(
            "{name}: version, zweck, schema und Text müssen da sein"
        ));
    }
    if serde_json::from_str::<serde_json::Value>(&p.schema).is_err() {
        return Err(format!("{name}: schema ist kein gültiges JSON"));
    }
    Ok(p)
}

/// „0.2“ → 20 (Hundertstel); nur 0 bis 2.
fn temperatur_lesen(wert: &str) -> Option<u16> {
    let (ganz, bruch) = wert.split_once('.').unwrap_or((wert, "0"));
    let ganz: u16 = ganz.parse().ok()?;
    let mut bruch = bruch.to_string();
    if bruch.is_empty() || bruch.len() > 2 || !bruch.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    while bruch.len() < 2 {
        bruch.push('0');
    }
    let hundertstel = ganz * 100 + bruch.parse::<u16>().ok()?;
    (hundertstel <= 200).then_some(hundertstel)
}

/// Alle Prompts der Bibliothek, nach Namen sortiert.
pub fn alle() -> &'static [Prompt] {
    static ALLE: OnceLock<Vec<Prompt>> = OnceLock::new();
    ALLE.get_or_init(|| {
        DATEIEN
            .iter()
            .map(|(name, datei)| lesen(name, datei).unwrap_or_else(|f| panic!("Prompt {f}")))
            .collect()
    })
}

/// Der Prompt mit diesem Namen. Einen unbekannten Namen gibt es nur durch einen Programmierfehler.
pub fn laden(name: &str) -> &'static Prompt {
    alle()
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("Prompt „{name}“ fehlt in der Bibliothek"))
}

/// Wählt bei `[[wenn name]] a [[sonst]] b [[ende]]` den passenden Teil.
fn bedingungen(text: &str, werte: &[(&str, &str)]) -> Result<String, String> {
    let mut aus = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(a) = rest.find("[[wenn ") {
        aus.push_str(&rest[..a]);
        let nach = &rest[a + "[[wenn ".len()..];
        let zu = nach.find("]]").ok_or("[[wenn …]] ist nicht geschlossen")?;
        let name = nach[..zu].trim();
        let koerper = &nach[zu + 2..];
        let ende = koerper
            .find("[[ende]]")
            .ok_or_else(|| format!("[[wenn {name}]] ohne [[ende]]"))?;
        let (ja, nein) = match koerper[..ende].split_once("[[sonst]]") {
            Some((ja, nein)) => (ja, nein),
            None => (&koerper[..ende], ""),
        };
        let wahr = werte
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| format!("Bedingung „{name}“ wurde nicht angegeben"))?
            .1
            .trim()
            != "";
        aus.push_str(if wahr { ja } else { nein }.trim_matches('\n'));
        rest = &koerper[ende + "[[ende]]".len()..];
    }
    aus.push_str(rest);
    Ok(aus)
}

/// Namen aller Platzhalter `{{name}}` und Bedingungen eines Textes, je einmal.
pub fn platzhalter(text: &str) -> Vec<String> {
    let mut namen: Vec<String> = Vec::new();
    for (auf, zu) in [("{{", "}}"), ("[[wenn ", "]]")] {
        let mut rest = text;
        while let Some(a) = rest.find(auf) {
            let nach = &rest[a + auf.len()..];
            let Some(z) = nach.find(zu) else { break };
            let name = nach[..z].trim().to_string();
            if !name.is_empty() && !namen.contains(&name) {
                namen.push(name);
            }
            rest = &nach[z + zu.len()..];
        }
    }
    namen
}

impl Prompt {
    /// „erklaeren v2“
    pub fn kennung(&self) -> String {
        format!("{} v{}", self.name, self.version)
    }

    /// Platzhalter, die der Aufrufer füllen muss (ohne die des Loaders).
    pub fn platzhalter(&self) -> Vec<String> {
        platzhalter(&self.text)
            .into_iter()
            .filter(|n| n != "inhalt_regel")
            .collect()
    }

    /// Füllt die Platzhalter. Ein fehlender oder überzähliger Wert ist ein Fehler mit Namen.
    pub fn fuellen(&self, werte: &[(&str, &str)]) -> Result<Fertig, String> {
        let erwartet = self.platzhalter();
        if let Some((zuviel, _)) = werte.iter().find(|(n, _)| !erwartet.iter().any(|e| e == n)) {
            return Err(format!(
                "{}: Der Prompt kennt keinen Platzhalter „{zuviel}“",
                self.name
            ));
        }
        let mut system =
            bedingungen(&self.text, werte).map_err(|f| format!("{}: {f}", self.name))?;
        system = system.replace("{{inhalt_regel}}", INHALT_REGEL);
        for (name, wert) in werte {
            system = system.replace(&format!("{{{{{name}}}}}"), wert);
        }
        // Was jetzt noch als Platzhalter dasteht, wurde nicht gefüllt. Eingesetzte Werte können
        // selbst geschweifte Klammern enthalten (JSON) – geprüft werden darum nur die Namen.
        if let Some(offen) = erwartet.iter().find(|n| !werte.iter().any(|(w, _)| w == n)) {
            return Err(format!(
                "{}: Der Platzhalter „{offen}“ wurde nicht gefüllt",
                self.name
            ));
        }
        Ok(Fertig {
            name: self.name.clone(),
            version: self.version,
            system,
            temperatur: self.temperatur,
            antwort_token: self.antwort_token,
        })
    }

    /// Wie [`Prompt::fuellen`]; ein Fehler ist hier ein Programmierfehler (die Tests füllen jeden
    /// Prompt so, wie das Programm es tut).
    pub fn einsetzen(&self, werte: &[(&str, &str)]) -> Fertig {
        self.fuellen(werte).unwrap_or_else(|f| panic!("Prompt {f}"))
    }
}

/// Kurzform: Prompt laden und füllen.
pub fn fertig(name: &str, werte: &[(&str, &str)]) -> Fertig {
    laden(name).einsetzen(werte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jede_datei_hat_einen_vollstaendigen_kopf_und_alle_abschnitte() {
        assert_eq!(alle().len(), DATEIEN.len());
        for p in alle() {
            assert!(p.version >= 1, "{}", p.name);
            assert!(p.zweck.chars().count() >= 10, "{}: Zweck fehlt", p.name);
            assert!(p.temperatur.is_some(), "{}: Temperatur fehlt", p.name);
            assert!(p.antwort_token.is_some(), "{}: Antwortlänge fehlt", p.name);
            for abschnitt in ["# Rolle", "# Aufgabe", "# Ausgabe", "# Regeln"] {
                assert!(
                    p.text.contains(abschnitt),
                    "{}: Abschnitt „{abschnitt}“ fehlt",
                    p.name
                );
            }
            // Für lokale Modelle: kurz bleiben (grob 4 Zeichen je Token).
            assert!(
                p.text.chars().count() <= 6_000,
                "{}: zu lang ({} Zeichen)",
                p.name,
                p.text.chars().count()
            );
            // Jede Anweisung verlangt Deutsch und verbietet Rechnen und Erfinden.
            if p.name != "verbindungstest" {
                let klein = p.text.to_lowercase();
                assert!(
                    klein.contains("json"),
                    "{}: JSON wird nicht verlangt",
                    p.name
                );
                assert!(
                    klein.contains("erfinde") || klein.contains("erfunden"),
                    "{}: „nichts erfinden“ fehlt",
                    p.name
                );
                assert!(
                    klein.contains("rechne"),
                    "{}: „nichts rechnen“ fehlt",
                    p.name
                );
                assert!(
                    klein.contains("unsicher") || klein.contains("sicherheit"),
                    "{}: kein Ausweg bei Unsicherheit",
                    p.name
                );
            }
        }
    }

    #[test]
    fn namen_sind_eindeutig_und_sortiert() {
        let namen: Vec<&str> = alle().iter().map(|p| p.name.as_str()).collect();
        let mut sortiert = namen.clone();
        sortiert.sort();
        sortiert.dedup();
        assert_eq!(namen, sortiert);
    }

    #[test]
    fn platzhalter_und_bedingungen_werden_gefuellt() {
        let p = Prompt {
            name: "probe".into(),
            version: 3,
            zweck: "Probe".into(),
            schema: "{}".into(),
            temperatur: Some(20),
            antwort_token: Some(100),
            text: "A {{liste}} B\n[[wenn neu]]\nmit Neu\n[[sonst]]\nohne Neu\n[[ende]]\nC {{inhalt_regel}}"
                .into(),
        };
        assert_eq!(
            p.platzhalter(),
            vec!["liste".to_string(), "neu".to_string()]
        );
        let f = p
            .fuellen(&[("liste", "{\"x\": 1}"), ("neu", "ja")])
            .unwrap();
        assert!(
            f.system
                .starts_with("A {\"x\": 1} B\nmit Neu\nC Du bekommst den Inhalt")
        );
        assert_eq!(f.kennung(), "probe v3");
        let f = p.fuellen(&[("liste", "x"), ("neu", "")]).unwrap();
        assert!(f.system.contains("ohne Neu") && !f.system.contains("mit Neu"));
        // Fehlend, überzählig.
        assert!(p.fuellen(&[("neu", "ja")]).unwrap_err().contains("liste"));
        assert!(
            p.fuellen(&[("liste", "x"), ("neu", ""), ("fremd", "y")])
                .unwrap_err()
                .contains("fremd")
        );
    }

    #[test]
    fn kopf_wird_streng_gelesen() {
        let gut = "---\nname: x\nversion: 2\nzweck: Ein Zweck zum Testen\nschema: {\"a\": 1}\ntemperatur: 0.25\nantwort_token: 300\n---\n# Rolle\nText";
        let p = lesen("x", gut).unwrap();
        assert_eq!(
            (p.version, p.temperatur, p.antwort_token),
            (2, Some(25), Some(300))
        );
        assert!(lesen("y", gut).unwrap_err().contains("Dateinamen"));
        assert!(lesen("x", &gut.replace("version: 2\n", "")).is_err());
        assert!(lesen("x", &gut.replace("{\"a\": 1}", "{a: 1")).is_err());
        assert!(lesen("x", &gut.replace("0.25", "3")).is_err());
        assert!(lesen("x", &gut.replace("zweck:", "wozu:")).is_err());
        assert_eq!(temperatur_lesen("0"), Some(0));
        assert_eq!(temperatur_lesen("0.7"), Some(70));
        assert_eq!(temperatur_lesen("1"), Some(100));
        assert_eq!(temperatur_lesen("0.123"), None);
    }
}
