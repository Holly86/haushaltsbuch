//! Anbindung an den KI-Anbieter (OpenAI-kompatible Chat-Schnittstelle).
//!
//! Alles läuft über die Eigenschaft [`Anbieter`]. Im Programm ist das [`HttpAnbieter`];
//! Tests setzen mit [`mit_anbieter`] eine Attrappe ein – dort gibt es nie einen echten Aufruf.

use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Was an den Anbieter geht. Bewusst ohne `Debug`: der Schlüssel darf in keiner Ausgabe landen.
#[derive(Clone)]
pub struct Anfrage {
    /// Basis-Adresse, z. B. `https://api.openai.com/v1`.
    pub adresse: String,
    pub modell: String,
    pub schluessel: String,
    /// Feste Anweisung des Programms.
    pub system: String,
    /// Der (geschwärzte) Inhalt.
    pub text: String,
    pub zeitlimit_sekunden: u64,
    /// Temperatur in Hundertsteln (20 = 0,2) laut Prompt; `None` = Vorgabe des Modells.
    pub temperatur: Option<u16>,
    /// Höchstlänge der Antwort in Token laut Prompt; `None` = keine Grenze mitschicken.
    pub antwort_token: Option<u32>,
}

/// Die Antwort des Anbieters, noch ungeprüft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rohantwort {
    pub inhalt: String,
    /// Vom Anbieter gemeldeter Verbrauch; fehlt er, wird aus der Zeichenzahl geschätzt.
    pub token_ein: Option<u64>,
    pub token_aus: Option<u64>,
}

/// Ein KI-Anbieter. Fehler sind fertige, verständliche Sätze ohne Inhalte und ohne Schlüssel.
pub trait Anbieter {
    fn fragen(&self, anfrage: &Anfrage) -> Result<Rohantwort, String>;
}

thread_local! {
    static ERSATZ: RefCell<Option<Rc<dyn Anbieter>>> = const { RefCell::new(None) };
}

/// Führt `f` mit einem anderen Anbieter aus (für Tests: Attrappe statt echter Aufrufe).
/// Gilt nur in diesem Thread und nur für die Dauer von `f`.
pub fn mit_anbieter<T>(anbieter: Rc<dyn Anbieter>, f: impl FnOnce() -> T) -> T {
    struct Zurueck(Option<Rc<dyn Anbieter>>);
    impl Drop for Zurueck {
        fn drop(&mut self) {
            ERSATZ.with(|e| *e.borrow_mut() = self.0.take());
        }
    }
    let _zurueck = Zurueck(ERSATZ.with(|e| e.borrow_mut().replace(anbieter)));
    f()
}

/// Schickt die Anfrage an den gerade gültigen Anbieter.
pub(crate) fn fragen(anfrage: &Anfrage) -> Result<Rohantwort, String> {
    match ERSATZ.with(|e| e.borrow().clone()) {
        Some(ersatz) => ersatz.fragen(anfrage),
        None => HttpAnbieter.fragen(anfrage),
    }
}

/// Wie [`fragen`], aber „Abbrechen“ wirkt schon während des Wartens: Die
/// Anfrage läuft in einem eigenen Faden; alle 200 ms wird `abgebrochen` gefragt. `None` = der
/// Mensch hat abgebrochen, bevor die Antwort kam (die Antwort wird dann verworfen).
/// Mit einer Attrappe (Tests) wird wie bisher im selben Faden gefragt.
pub(crate) fn fragen_abbrechbar(
    anfrage: &Anfrage,
    abgebrochen: impl Fn() -> bool,
) -> Option<Result<Rohantwort, String>> {
    if let Some(ersatz) = ERSATZ.with(|e| e.borrow().clone()) {
        if abgebrochen() {
            return None;
        }
        return Some(ersatz.fragen(anfrage));
    }
    if abgebrochen() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let a = anfrage.clone();
    std::thread::spawn(move || {
        let _ = tx.send(HttpAnbieter.fragen(&a));
    });
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(antwort) => return Some(antwort),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if abgebrochen() {
                    return None;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Some(Err(
                    "Die Anfrage an die KI ist unerwartet abgebrochen.".into()
                ));
            }
        }
    }
}

/// Rechnername eines Dienstes im eigenen Netz? Diesem PC (localhost, 127.x, ::1), private
/// Adressen (10/8, 172.16/12, 192.168/16, 169.254/16, fc00::/7, fe80::/10), Namen im Heimnetz
/// (`*.local`, `*.lan`, `*.home.arpa`, `*.fritz.box`, `*.internal`) und Rechnernamen ohne Punkt
/// („gaming-pc“) – die gibt es im Internet nicht.
pub fn im_eigenen_netz(rechner: &str) -> bool {
    let r = rechner.trim().to_ascii_lowercase();
    if let Some(v6) = r.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
        return v6 == "::1"
            || v6.starts_with("fc")
            || v6.starts_with("fd")
            || v6.starts_with("fe8")
            || v6.starts_with("fe9")
            || v6.starts_with("fea")
            || v6.starts_with("feb");
    }
    if r.is_empty() {
        return false;
    }
    let teile: Vec<&str> = r.split('.').collect();
    let zahlen: Option<Vec<u8>> = teile.iter().map(|t| t.parse::<u8>().ok()).collect();
    if let Some(z) = zahlen.filter(|z| z.len() == 4) {
        return match (z[0], z[1]) {
            (127, _) | (10, _) | (192, 168) | (169, 254) => true,
            (172, b) => (16..=31).contains(&b),
            _ => false,
        };
    }
    if teile.iter().all(|t| t.chars().all(|c| c.is_ascii_digit())) {
        return false;
    }
    let gueltig = r
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && teile.iter().all(|t| !t.is_empty());
    gueltig
        && (r == "localhost"
            || !r.contains('.')
            || [
                ".local",
                ".lan",
                ".home.arpa",
                ".fritz.box",
                ".internal",
                ".localhost",
            ]
            .iter()
            .any(|e| r.ends_with(e)))
}

/// Rechnername aus dem Teil der Adresse hinter `http://` bzw. `https://` – oder `None`, wenn
/// Zugangsdaten in der Adresse stehen (`name@rechner`), denn dann ist der Rechner nicht sicher
/// zu erkennen.
fn rechner(rest: &str) -> Option<&str> {
    let rechner_und_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    if rechner_und_port.contains('@') {
        return None;
    }
    Some(if rechner_und_port.starts_with('[') {
        rechner_und_port
            .split_inclusive(']')
            .next()
            .unwrap_or(rechner_und_port)
    } else {
        rechner_und_port.split(':').next().unwrap_or("")
    })
}

/// Schritt 10 · C: Zeigt die Adresse auf ein **lokales Modell** – einen Dienst auf diesem PC oder
/// im eigenen Netz ([`im_eigenen_netz`]: localhost, 127.0.0.0/8, ::1, private Netze, `*.local` …)?
/// Gleich, ob mit `http://` oder `https://`. Ein lokales Modell gilt als „ohne Kosten“.
pub fn ist_lokal(adresse: &str) -> bool {
    let a = adresse.trim();
    a.strip_prefix("http://")
        .or_else(|| a.strip_prefix("https://"))
        .and_then(rechner)
        .is_some_and(im_eigenen_netz)
}

/// Prüft die Basis-Adresse: verschlüsselt (https) oder ein Dienst auf diesem PC bzw. im eigenen
/// Netz (http, z. B. ein lokales Modell auf der eigenen Grafikkarte).
pub fn adresse_pruefen(adresse: &str) -> Result<String, String> {
    let a = adresse.trim().trim_end_matches('/');
    let lokal = a
        .strip_prefix("http://")
        .and_then(rechner)
        .is_some_and(im_eigenen_netz);
    if a.starts_with("https://") && a.len() > "https://".len() || lokal {
        Ok(a.to_string())
    } else {
        Err("Die Adresse muss mit https:// beginnen – oder ein Dienst auf diesem PC bzw. im eigenen Netz sein, z. B. http://localhost:11434/v1 oder http://192.168.178.20:11434/v1.".into())
    }
}

/// Der echte Weg: HTTPS-Aufruf an `<adresse>/chat/completions`.
pub struct HttpAnbieter;

impl Anbieter for HttpAnbieter {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let adresse = adresse_pruefen(&a.adresse)?;
        let lokal = adresse.starts_with("http://");
        // Schutz für Testläufe (nur in Entwicklungs-Builds, nie im ausgelieferten Programm): Mit
        // `HHB_NETZ_VERBOTEN=1 cargo test` bricht jeder Versuch ab, einen Anbieter im Internet zu
        // erreichen – so fällt ein Test auf, der die Attrappe ([`mit_anbieter`]) vergessen hat.
        #[cfg(debug_assertions)]
        if !lokal && std::env::var_os("HHB_NETZ_VERBOTEN").is_some() {
            panic!(
                "Ein Test wollte {adresse} erreichen. Tests fragen nie einen echten Anbieter – bitte ki::mit_anbieter verwenden."
            );
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(a.zeitlimit_sekunden.max(1))))
            .http_status_as_error(false)
            .build()
            .into();
        // Erst mit der Bitte um JSON; manche lokalen Server (z. B. LM Studio) kennen diese Angabe
        // nicht und lehnen ab – dann noch einmal ohne.
        // Schritt 10 · I: Manche Modelle lehnen auch Temperatur oder Antwortlänge ab – dann ein
        // letzter Versuch ganz ohne Zusätze.
        let mut ergebnis = senden(&agent, &adresse, a, true, true, lokal);
        if matches!(ergebnis, Err(Abgelehnt::Status(400 | 422))) {
            ergebnis = senden(&agent, &adresse, a, false, true, lokal);
        }
        if matches!(ergebnis, Err(Abgelehnt::Status(400 | 422)))
            && (a.temperatur.is_some() || a.antwort_token.is_some())
        {
            ergebnis = senden(&agent, &adresse, a, false, false, lokal);
        }
        match ergebnis {
            Ok(text) => rohantwort_lesen(&text),
            Err(Abgelehnt::Status(status)) => Err(status_text(status)),
            Err(Abgelehnt::Text(text)) => Err(text),
        }
    }
}

/// Der Körper der Anfrage. `mit_vorgaben`: Temperatur und Antwortlänge des Prompts mitschicken.
pub(crate) fn koerper(a: &Anfrage, mit_json_format: bool, mit_vorgaben: bool) -> Value {
    let mut koerper = json!({
        "model": a.modell,
        "messages": [
            { "role": "system", "content": a.system },
            { "role": "user", "content": a.text },
        ],
        "stream": false,
    });
    if mit_json_format {
        koerper["response_format"] = json!({ "type": "json_object" });
    }
    if mit_vorgaben {
        if let Some(t) = a.temperatur {
            // Hundertstel als Dezimalzahl mit zwei Stellen (keine Rechnung mit Geld).
            koerper["temperature"] =
                serde_json::from_str(&format!("{}.{:02}", t / 100, t % 100)).unwrap_or(Value::Null);
        }
        if let Some(n) = a.antwort_token {
            koerper["max_tokens"] = json!(n);
        }
    }
    koerper
}

enum Abgelehnt {
    Status(u16),
    Text(String),
}

fn senden(
    agent: &ureq::Agent,
    adresse: &str,
    a: &Anfrage,
    mit_json_format: bool,
    mit_vorgaben: bool,
    lokal: bool,
) -> Result<String, Abgelehnt> {
    let koerper = koerper(a, mit_json_format, mit_vorgaben);
    let mut anfrage = agent
        .post(format!("{adresse}/chat/completions"))
        .header("Content-Type", "application/json");
    if !a.schluessel.is_empty() {
        anfrage = anfrage.header("Authorization", format!("Bearer {}", a.schluessel));
    }
    let mut antwort = anfrage.send(koerper.to_string()).map_err(|e| {
        Abgelehnt::Text(match e {
            ureq::Error::Timeout(_) => format!(
                "Das Modell hat nicht innerhalb von {} Sekunden geantwortet. Bei einem lokalen Modell hilft eine längere Wartezeit (System › Anbindungen › KI).",
                a.zeitlimit_sekunden
            ),
            _ if lokal => "Keine Verbindung zum lokalen Modell. Läuft es (Ollama, LM Studio …) und stimmt die Adresse? Steht es auf einem anderen PC im Heimnetz, muss es Verbindungen von anderen Geräten annehmen (Ollama: OLLAMA_HOST=0.0.0.0; LM Studio: „Im Netzwerk bereitstellen“).".to_string(),
            _ => "Keine Verbindung zum KI-Anbieter. Bitte Adresse und Internetverbindung prüfen."
                .to_string(),
        })
    })?;
    let status = antwort.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(Abgelehnt::Status(status));
    }
    antwort.body_mut().read_to_string().map_err(|_| {
        Abgelehnt::Text("Die Antwort des KI-Anbieters kam nicht vollständig an.".to_string())
    })
}

fn status_text(status: u16) -> String {
    match status {
        401 | 403 => "Der KI-Anbieter lehnt den Schlüssel ab. Bitte den Schlüssel prüfen.".into(),
        404 => "Der KI-Anbieter kennt diese Adresse oder dieses Modell nicht.".into(),
        408 | 504 => "Der KI-Anbieter hat zu lange gebraucht.".into(),
        429 => "Der KI-Anbieter nimmt gerade nichts an: zu viele Anfragen oder das Guthaben dort ist aufgebraucht.".into(),
        500..=599 => format!("Der KI-Anbieter hat eine Störung gemeldet (Fehler {status})."),
        _ => format!("Der KI-Anbieter hat die Anfrage abgelehnt (Fehler {status})."),
    }
}

/// Liest die Antwort der Chat-Schnittstelle: Text der ersten Antwort und der gemeldete Verbrauch.
/// Denk-Modelle liefern ihr Nachdenken manchmal in einem eigenen Feld (`reasoning_content`); es
/// wird nicht gebraucht. Ist die eigentliche Antwort leer, kam nur Nachdenken an.
pub(crate) fn rohantwort_lesen(text: &str) -> Result<Rohantwort, String> {
    let unlesbar = || "Die Antwort des KI-Anbieters hat nicht die erwartete Form.".to_string();
    let wert: Value = serde_json::from_str(text).map_err(|_| unlesbar())?;
    let nachricht = wert.pointer("/choices/0/message").ok_or_else(unlesbar)?;
    let inhalt = nachricht
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if inhalt.trim().is_empty() {
        return Err(if nachricht.get("reasoning_content").is_some() {
            "Das Modell hat nur nachgedacht, aber keine Antwort gegeben (Antwort zu lang oder abgeschnitten?).".into()
        } else {
            unlesbar()
        });
    }
    let zahl = |pfad: &str| wert.pointer(pfad).and_then(Value::as_u64);
    Ok(Rohantwort {
        inhalt,
        token_ein: zahl("/usage/prompt_tokens"),
        token_aus: zahl("/usage/completion_tokens"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Schritt 10 · I: Temperatur und Antwortlänge des Prompts gehen nur mit, wenn sie gesetzt sind.
    #[test]
    fn koerper_mit_temperatur_und_antwortlaenge() {
        let mut a = Anfrage {
            adresse: "http://localhost:11434/v1".into(),
            modell: "testmodell".into(),
            schluessel: String::new(),
            system: "Anweisung".into(),
            text: "Inhalt".into(),
            zeitlimit_sekunden: 60,
            temperatur: Some(20),
            antwort_token: Some(400),
        };
        let k = koerper(&a, true, true);
        assert_eq!(k["model"], "testmodell");
        assert_eq!(k["messages"][0]["content"], "Anweisung");
        assert_eq!(k["messages"][1]["content"], "Inhalt");
        assert_eq!(k["response_format"]["type"], "json_object");
        assert_eq!(k["temperature"].to_string(), "0.2");
        assert_eq!(k["max_tokens"], 400);
        // Ohne Zusätze (letzter Versuch nach einer Ablehnung): nur Modell und Nachrichten.
        let k = koerper(&a, false, false);
        assert!(k.get("response_format").is_none());
        assert!(k.get("temperature").is_none() && k.get("max_tokens").is_none());
        // Nichts gesetzt (z. B. lokales Modell ohne Antwortlänge): nichts mitschicken.
        a.temperatur = Some(0);
        a.antwort_token = None;
        let k = koerper(&a, true, true);
        assert_eq!(k["temperature"].to_string(), "0.0");
        assert!(k.get("max_tokens").is_none());
        a.temperatur = Some(105);
        assert_eq!(koerper(&a, true, true)["temperature"].to_string(), "1.05");
    }

    #[test]
    fn adresse_nur_verschluesselt_oder_lokal() {
        assert_eq!(
            adresse_pruefen(" https://api.beispiel.example/v1/ ").unwrap(),
            "https://api.beispiel.example/v1"
        );
        assert!(adresse_pruefen("http://localhost:11434/v1").is_ok());
        assert!(adresse_pruefen("http://127.0.0.1:8080").is_ok());
        assert!(adresse_pruefen("http://[::1]:11434/v1").is_ok());
        assert!(adresse_pruefen("http://api.beispiel.example/v1").is_err());
        assert!(adresse_pruefen("http://localhost.boese.example/v1").is_err());
        assert!(adresse_pruefen("https://").is_err());
        assert!(adresse_pruefen("").is_err());
    }

    #[test]
    fn adresse_im_eigenen_netz_ueber_http() {
        // Schritt 7: lokales Modell auf einem anderen PC im Heimnetz.
        for gut in [
            "http://192.168.178.20:11434/v1",
            "http://10.0.0.5:1234/v1",
            "http://172.16.0.9/v1",
            "http://172.31.255.1:8000/v1",
            "http://169.254.10.10:11434/v1",
            "http://gaming-pc:1234/v1",
            "http://gpu-rechner.local:11434/v1",
            "http://modell.fritz.box:11434/v1",
            "http://ki.home.arpa/v1",
            "http://[fd12:3456::1]:11434/v1",
        ] {
            assert!(adresse_pruefen(gut).is_ok(), "{gut}");
        }
        for schlecht in [
            "http://172.32.0.1/v1",
            "http://8.8.8.8/v1",
            "http://192.169.1.1/v1",
            "http://beispiel.example:11434/v1",
            "http://local.beispiel.example/v1",
            "http://192.168.178.20@boese.example/v1",
            "http://[2001:db8::1]/v1",
            "http://1234/v1",
            "ftp://192.168.1.2/v1",
        ] {
            assert!(adresse_pruefen(schlecht).is_err(), "{schlecht}");
        }
    }

    #[test]
    fn antwort_der_schnittstelle_lesen() {
        let r = rohantwort_lesen(
            r#"{"choices":[{"message":{"role":"assistant","content":"{\"ok\":true}"}}],
                "usage":{"prompt_tokens":12,"completion_tokens":5}}"#,
        )
        .unwrap();
        assert_eq!(r.inhalt, "{\"ok\":true}");
        assert_eq!((r.token_ein, r.token_aus), (Some(12), Some(5)));
        assert!(rohantwort_lesen("kein json").is_err());
        assert!(rohantwort_lesen(r#"{"choices":[]}"#).is_err());
        // Denk-Modelle: Nachdenken im eigenen Feld wird nicht gebraucht; nur Nachdenken = Fehler.
        let r = rohantwort_lesen(
            r#"{"choices":[{"message":{"content":"{}","reasoning_content":"lang …"}}]}"#,
        )
        .unwrap();
        assert_eq!(r.inhalt, "{}");
        let f = rohantwort_lesen(
            r#"{"choices":[{"message":{"content":"","reasoning_content":"lang …"}}]}"#,
        )
        .unwrap_err();
        assert!(f.contains("nachgedacht"));
    }

    #[test]
    fn fehlertexte_ohne_fachwoerter() {
        assert!(status_text(401).contains("Schlüssel"));
        assert!(status_text(429).contains("Guthaben"));
        assert!(status_text(503).contains("Störung"));
    }
}
