//! Anbindung an den KI-Anbieter (OpenAI-kompatible Chat-Schnittstelle).
//!
//! Alles läuft über die Eigenschaft [`Anbieter`]. Im Programm ist das [`HttpAnbieter`];
//! Tests setzen mit [`mit_anbieter`] eine Attrappe ein – dort gibt es nie einen echten Aufruf.

use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Was an den Anbieter geht. Bewusst ohne `Debug`: der Schlüssel darf in keiner Ausgabe landen.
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

/// Prüft die Basis-Adresse: verschlüsselt (https) oder ein Dienst auf diesem PC.
pub fn adresse_pruefen(adresse: &str) -> Result<String, String> {
    let a = adresse.trim().trim_end_matches('/');
    let lokal = ["http://localhost", "http://127.0.0.1", "http://[::1]"]
        .iter()
        .any(|p| {
            a.strip_prefix(p)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
        });
    if a.starts_with("https://") && a.len() > "https://".len() || lokal {
        Ok(a.to_string())
    } else {
        Err("Die Adresse muss mit https:// beginnen (oder ein Dienst auf diesem PC sein, z. B. http://localhost:11434/v1).".into())
    }
}

/// Der echte Weg: HTTPS-Aufruf an `<adresse>/chat/completions`.
pub struct HttpAnbieter;

impl Anbieter for HttpAnbieter {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let adresse = adresse_pruefen(&a.adresse)?;
        let koerper = json!({
            "model": a.modell,
            "messages": [
                { "role": "system", "content": a.system },
                { "role": "user", "content": a.text },
            ],
            "response_format": { "type": "json_object" },
        })
        .to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(a.zeitlimit_sekunden.max(1))))
            .http_status_as_error(false)
            .build()
            .into();
        let mut anfrage = agent
            .post(format!("{adresse}/chat/completions"))
            .header("Content-Type", "application/json");
        if !a.schluessel.is_empty() {
            anfrage = anfrage.header("Authorization", format!("Bearer {}", a.schluessel));
        }
        let mut antwort = anfrage.send(koerper).map_err(|e| match e {
            ureq::Error::Timeout(_) => format!(
                "Der KI-Anbieter hat nicht innerhalb von {} Sekunden geantwortet.",
                a.zeitlimit_sekunden
            ),
            _ => "Keine Verbindung zum KI-Anbieter. Bitte Adresse und Internetverbindung prüfen."
                .to_string(),
        })?;
        let status = antwort.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(status_text(status));
        }
        let text = antwort
            .body_mut()
            .read_to_string()
            .map_err(|_| "Die Antwort des KI-Anbieters kam nicht vollständig an.".to_string())?;
        rohantwort_lesen(&text)
    }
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
pub(crate) fn rohantwort_lesen(text: &str) -> Result<Rohantwort, String> {
    let unlesbar = || "Die Antwort des KI-Anbieters hat nicht die erwartete Form.".to_string();
    let wert: Value = serde_json::from_str(text).map_err(|_| unlesbar())?;
    let inhalt = wert
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or_else(unlesbar)?
        .to_string();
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

    #[test]
    fn adresse_nur_verschluesselt_oder_lokal() {
        assert_eq!(
            adresse_pruefen(" https://api.beispiel.example/v1/ ").unwrap(),
            "https://api.beispiel.example/v1"
        );
        assert!(adresse_pruefen("http://localhost:11434/v1").is_ok());
        assert!(adresse_pruefen("http://127.0.0.1:8080").is_ok());
        assert!(adresse_pruefen("http://api.beispiel.example/v1").is_err());
        assert!(adresse_pruefen("http://localhost.boese.example/v1").is_err());
        assert!(adresse_pruefen("https://").is_err());
        assert!(adresse_pruefen("").is_err());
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
    }

    #[test]
    fn fehlertexte_ohne_fachwoerter() {
        assert!(status_text(401).contains("Schlüssel"));
        assert!(status_text(429).contains("Guthaben"));
        assert!(status_text(503).contains("Störung"));
    }
}
