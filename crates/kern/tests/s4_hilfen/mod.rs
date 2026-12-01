//! Hilfen für die Tests von S4: eine simulierte Gegenstelle auf diesem Rechner (127.0.0.1).
//! Es gibt in den Tests nie eine Verbindung ins Netz.
#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Eine Anfrage, wie sie bei der Gegenstelle ankam.
#[derive(Clone, Debug)]
pub struct Anfrage {
    /// `GET`, `POST` …
    pub art: String,
    /// Pfad ohne Abfrage, z. B. `/api/documents/`.
    pub pfad: String,
    /// Die Angaben hinter dem Fragezeichen, entschlüsselt.
    pub angaben: Vec<(String, String)>,
    /// Kopfzeilen, Namen klein geschrieben.
    pub kopf: Vec<(String, String)>,
    pub koerper: String,
}

impl Anfrage {
    pub fn angabe(&self, name: &str) -> Option<&str> {
        self.angaben
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w.as_str())
    }

    pub fn kopfzeile(&self, name: &str) -> Option<&str> {
        self.kopf
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w.as_str())
    }
}

/// Antwort der Gegenstelle.
pub struct Antwort {
    pub status: u16,
    pub art: &'static str,
    pub koerper: Vec<u8>,
}

impl Antwort {
    pub fn json(wert: serde_json::Value) -> Antwort {
        Antwort {
            status: 200,
            art: "application/json",
            koerper: wert.to_string().into_bytes(),
        }
    }

    pub fn datei(inhalt: &[u8]) -> Antwort {
        Antwort {
            status: 200,
            art: "application/octet-stream",
            koerper: inhalt.to_vec(),
        }
    }

    pub fn fehler(status: u16) -> Antwort {
        Antwort {
            status,
            art: "application/json",
            koerper: br#"{"detail":"abgelehnt"}"#.to_vec(),
        }
    }
}

/// Die simulierte Gegenstelle. Läuft, bis sie verworfen wird.
pub struct Gegenstelle {
    /// `http://127.0.0.1:<port>`
    pub adresse: String,
    port: u16,
    anfragen: Arc<Mutex<Vec<Anfrage>>>,
    ende: Arc<AtomicBool>,
    faden: Option<std::thread::JoinHandle<()>>,
}

fn entschluesseln(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut aus = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("00");
                aus.push(u8::from_str_radix(hex, 16).unwrap_or(b'?'));
                i += 3;
            }
            b'+' => {
                aus.push(b' ');
                i += 1;
            }
            b => {
                aus.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&aus).into_owned()
}

fn anfrage_lesen(strom: &mut TcpStream) -> Option<Anfrage> {
    let mut gelesen = Vec::new();
    let mut puffer = [0u8; 8192];
    let (kopf_ende, laenge) = loop {
        let n = strom.read(&mut puffer).ok()?;
        if n == 0 {
            return None;
        }
        gelesen.extend_from_slice(&puffer[..n]);
        if let Some(pos) = gelesen.windows(4).position(|w| w == b"\r\n\r\n") {
            let kopf = String::from_utf8_lossy(&gelesen[..pos]).to_string();
            let laenge = kopf
                .lines()
                .find_map(|z| {
                    z.to_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|l| l.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            break (pos, laenge);
        }
    };
    while gelesen.len() < kopf_ende + 4 + laenge {
        let n = strom.read(&mut puffer).ok()?;
        if n == 0 {
            break;
        }
        gelesen.extend_from_slice(&puffer[..n]);
    }
    let kopf = String::from_utf8_lossy(&gelesen[..kopf_ende]).to_string();
    let mut zeilen = kopf.lines();
    let erste = zeilen.next()?;
    let mut teile = erste.split(' ');
    let art = teile.next()?.to_string();
    let ziel = teile.next()?.to_string();
    let (pfad, abfrage) = ziel.split_once('?').unwrap_or((&ziel, ""));
    Some(Anfrage {
        art,
        pfad: pfad.to_string(),
        angaben: abfrage
            .split('&')
            .filter(|t| !t.is_empty())
            .map(|t| {
                let (n, w) = t.split_once('=').unwrap_or((t, ""));
                (entschluesseln(n), entschluesseln(w))
            })
            .collect(),
        kopf: zeilen
            .filter_map(|z| {
                let (n, w) = z.split_once(':')?;
                Some((n.trim().to_lowercase(), w.trim().to_string()))
            })
            .collect(),
        koerper: String::from_utf8_lossy(&gelesen[(kopf_ende + 4).min(gelesen.len())..])
            .to_string(),
    })
}

impl Gegenstelle {
    /// Startet die Gegenstelle; `antworten` entscheidet je Anfrage.
    pub fn starten(antworten: impl Fn(&Anfrage) -> Antwort + Send + 'static) -> Gegenstelle {
        let lauscher = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = lauscher.local_addr().unwrap().port();
        let anfragen = Arc::new(Mutex::new(Vec::new()));
        let ende = Arc::new(AtomicBool::new(false));
        let (merken, schluss) = (anfragen.clone(), ende.clone());
        let faden = std::thread::spawn(move || {
            for strom in lauscher.incoming() {
                if schluss.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(mut strom) = strom else { continue };
                let Some(anfrage) = anfrage_lesen(&mut strom) else {
                    continue;
                };
                let antwort = antworten(&anfrage);
                merken.lock().unwrap().push(anfrage);
                let kopf = format!(
                    "HTTP/1.1 {} X\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    antwort.status,
                    antwort.art,
                    antwort.koerper.len()
                );
                let _ = strom.write_all(kopf.as_bytes());
                let _ = strom.write_all(&antwort.koerper);
            }
        });
        Gegenstelle {
            adresse: format!("http://127.0.0.1:{port}"),
            port,
            anfragen,
            ende,
            faden: Some(faden),
        }
    }

    /// Alle bisher angekommenen Anfragen.
    pub fn anfragen(&self) -> Vec<Anfrage> {
        self.anfragen.lock().unwrap().clone()
    }

    pub fn anfragen_vergessen(&self) {
        self.anfragen.lock().unwrap().clear();
    }
}

impl Drop for Gegenstelle {
    fn drop(&mut self) {
        self.ende.store(true, Ordering::SeqCst);
        // Den wartenden Lauscher wecken.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(f) = self.faden.take() {
            let _ = f.join();
        }
    }
}

/// Eine Adresse auf diesem Rechner, unter der niemand antwortet.
pub fn tote_adresse() -> String {
    let frei = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = frei.local_addr().unwrap().port();
    drop(frei);
    format!("http://127.0.0.1:{port}")
}
