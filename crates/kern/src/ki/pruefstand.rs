//! Schritt 10 · I: der Prüfstand für die Prompts.
//!
//! Zu jedem Prompt der Bibliothek liegen erfundene Fälle unter `crates/kern/prompts/faelle/`
//! (eine Datei je Prompt): eine Eingabe, die erwarteten Felder und eine Beispielantwort. Der
//! Prüfstand schickt die Fälle an ein Modell und zählt je Antwort:
//!
//! - **lesbar** – es steckt ein JSON-Objekt darin (auch hinter Denk-Text, Sätzen oder im Codeblock,
//!   gelesen mit [`super::antwort::json_finden`] wie im Programm);
//! - **Schema** – die Pflichtfelder sind da und jedes bekannte Feld hat die Art des Beispielobjekts
//!   aus dem Kopf des Prompts (oder das Modell hat `"unsicher": true` gesagt);
//! - **Zahlen** – jede Zahl in den Texten der Antwort steht in der Eingabe (oder in den Listen,
//!   die der Fall in die Anweisung einsetzt)
//!   ([`super::erklaeren::fremde_zahl`]; ISO-Daten gelten wie deutsche);
//! - **Felder** – wie viele der erwarteten Felder getroffen sind;
//! - **Dauer**.
//!
//! `hhb ki-pruefen` lässt das gegen das eingerichtete Modell laufen ([`laufen`]); die Tests dieses
//! Moduls prüfen jeden Fall mit festen Antworten (gültig, unordentlich, ungültig, erfundene Zahl).
//! Hier gibt es keinen Haushalt und keine echten Daten.

use super::anbindung::{Anbieter, Anfrage};
use super::prompts::{self, Fertig, Prompt};
use super::{als_dokument, antwort, dokumentart, erklaeren};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::time::Instant;

/// Ein erfundener Fall für einen Prompt.
#[derive(Clone, Debug, Deserialize)]
pub struct Fall {
    pub name: String,
    /// Werte für die Platzhalter des Prompts (z. B. `kategorien`, `betriebe`).
    #[serde(default)]
    pub werte: Map<String, Value>,
    /// Der Inhalt, wie das Programm ihn schickt (ohne den Rahmen `<<<INHALT … INHALT>>>`).
    pub eingabe: String,
    /// Felder, die eine gute Antwort hat. Ein Text mit „~“ davor heißt „enthält“.
    #[serde(default)]
    pub erwartet: Value,
    /// Zahlen-Prüfung für diesen Fall (Standard: an).
    #[serde(default = "ja")]
    pub zahlen: bool,
    /// Eine gute Antwort (für den eingebauten Test-Server und die Tests).
    pub beispielantwort: Value,
}

fn ja() -> bool {
    true
}

/// Die Fälle eines Prompts.
#[derive(Clone, Debug, Deserialize)]
pub struct Faelle {
    pub prompt: String,
    /// Felder, die in jeder Antwort stehen müssen (außer bei `"unsicher": true`).
    #[serde(default)]
    pub pflicht: Vec<String>,
    pub faelle: Vec<Fall>,
}

macro_rules! dateien {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../prompts/faelle/", $name, ".json")))),*]
    };
}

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

/// Alle Fälle, nach Prompt sortiert. Eine unlesbare Datei ist ein Programmierfehler (Test).
pub fn alle_faelle() -> Vec<Faelle> {
    DATEIEN
        .iter()
        .map(|(name, text)| {
            let f: Faelle = serde_json::from_str(text)
                .unwrap_or_else(|e| panic!("Fälle {name}.json sind nicht lesbar: {e}"));
            assert_eq!(
                &f.prompt, name,
                "Fälle {name}.json nennen einen anderen Prompt"
            );
            f
        })
        .collect()
}

/// Die Anweisung für einen Fall – gefüllt wie im Programm. Listen, die das Programm selbst
/// einsetzt (Dokumentarten, Kostenarten), kommen von dort; der Rest aus `werte` des Falls.
pub fn anweisung(prompt: &str, fall: &Fall) -> Result<Fertig, String> {
    Ok(match prompt {
        "dokumentart" => dokumentart::anweisung(),
        "nebenkosten" => super::nebenkosten::anweisung(),
        "jahresabschluss" => crate::jahresabschluss::ki::anweisung(2026),
        "kategorisieren" => super::kategorisieren::anweisung(
            fall.werte.get("neue_erlaubt").and_then(Value::as_str) != Some(""),
        ),
        name => {
            let werte: Vec<(String, String)> = fall
                .werte
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                .collect();
            let paare: Vec<(&str, &str)> = werte
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            prompts::laden(name).fuellen(&paare)?
        }
    })
}

/// Der Inhalt, wie er gesendet wird: im Rahmen, wenn der Prompt Inhalt und Anweisung trennt.
pub fn gesendet(prompt: &Prompt, fall: &Fall) -> String {
    if prompt.text.contains("{{inhalt_regel}}") {
        als_dokument(&fall.eingabe)
    } else {
        fall.eingabe.clone()
    }
}

/// Die Beispielantwort so, wie ein lokales Modell sie oft schickt: Denk-Text, ein Satz, Codeblock.
pub fn unordentlich(antwort: &Value) -> String {
    format!(
        "<think>\nIch lese die Eingabe {{genau}} und halte mich an das Schema.\n</think>\nGern, hier ist die Antwort:\n```json\n{}\n```\nIch hoffe, das hilft.",
        serde_json::to_string_pretty(antwort).unwrap_or_default()
    )
}

/// Was die Prüfung einer Antwort ergibt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Befund {
    pub lesbar: bool,
    pub schema: bool,
    pub zahlen: bool,
    /// Das Modell hat ausdrücklich „unsicher“ gesagt.
    pub unsicher: bool,
    pub felder_getroffen: usize,
    pub felder_erwartet: usize,
    /// Je Beanstandung ein Satz.
    pub hinweise: Vec<String>,
}

impl Befund {
    pub fn alles_gut(&self) -> bool {
        self.lesbar && self.schema && self.zahlen && self.felder_getroffen == self.felder_erwartet
    }
}

fn art(w: &Value) -> &'static str {
    match w {
        Value::Null => "leer",
        Value::Bool(_) => "ja/nein",
        Value::Number(_) => "Zahl",
        Value::String(_) => "Text",
        Value::Array(_) => "Liste",
        Value::Object(_) => "Objekt",
    }
}

/// Passt die Art? `null` ist überall erlaubt; eine Zahl darf als Text mit Ziffern kommen und
/// umgekehrt (das Programm liest beides).
fn art_passt(muster: &Value, wert: &Value) -> bool {
    match (muster, wert) {
        (_, Value::Null) | (Value::Null, _) => true,
        (Value::Number(_), Value::String(s)) => s.chars().any(|c| c.is_ascii_digit()),
        (Value::String(_), Value::Number(_)) => true,
        (a, b) => art(a) == art(b),
    }
}

fn schema_pruefen(muster: &Value, wert: &Value, pfad: &str, hinweise: &mut Vec<String>) {
    match (muster, wert) {
        (Value::Object(m), Value::Object(w)) => {
            for (k, v) in w {
                if let Some(mk) = m.get(k) {
                    schema_pruefen(mk, v, &format!("{pfad}/{k}"), hinweise);
                }
            }
        }
        (Value::Array(m), Value::Array(w)) => {
            for (i, v) in w.iter().enumerate() {
                // Die Beispiele können mehrere Formen zeigen: Ein Feld zählt nach dem ersten
                // Beispiel, das es hat.
                match v {
                    Value::Object(felder) => {
                        for (k, fv) in felder {
                            if let Some(mk) =
                                m.iter().find_map(|b| b.as_object().and_then(|o| o.get(k)))
                            {
                                schema_pruefen(mk, fv, &format!("{pfad}/{i}/{k}"), hinweise);
                            }
                        }
                    }
                    anders => {
                        if let Some(erstes) = m.first()
                            && !art_passt(erstes, anders)
                        {
                            hinweise.push(format!(
                                "{pfad}/{i}: {} statt {}",
                                art(anders),
                                art(erstes)
                            ));
                        }
                    }
                }
            }
        }
        (m, w) => {
            if !art_passt(m, w) {
                hinweise.push(format!("{pfad}: {} statt {}", art(w), art(m)));
            }
        }
    }
}

/// Alle Texte einer Antwort (für die Zahlen-Prüfung), ISO-Daten als deutsche Daten geschrieben.
fn texte(wert: &Value, aus: &mut Vec<String>) {
    match wert {
        Value::String(s) => aus.push(iso_als_deutsch(s)),
        Value::Array(l) => l.iter().for_each(|w| texte(w, aus)),
        Value::Object(o) => o.values().for_each(|w| texte(w, aus)),
        _ => {}
    }
}

/// „2026-11-12“ → „12.11.2026“ (andere Texte bleiben, wie sie sind).
fn iso_als_deutsch(text: &str) -> String {
    let z: Vec<char> = text.chars().collect();
    let mut aus = String::new();
    let mut i = 0;
    let ziffern = |von: usize, n: usize| {
        z.len() >= von + n && z[von..von + n].iter().all(char::is_ascii_digit)
    };
    while i < z.len() {
        let frei_davor = i == 0 || !z[i - 1].is_ascii_digit();
        if frei_davor
            && ziffern(i, 4)
            && z.get(i + 4) == Some(&'-')
            && ziffern(i + 5, 2)
            && z.get(i + 7) == Some(&'-')
            && ziffern(i + 8, 2)
            && !z.get(i + 10).is_some_and(char::is_ascii_digit)
        {
            let teil = |von: usize, n: usize| z[von..von + n].iter().collect::<String>();
            aus.push_str(&format!(
                "{}.{}.{}",
                teil(i + 8, 2),
                teil(i + 5, 2),
                teil(i, 4)
            ));
            i += 10;
        } else {
            aus.push(z[i]);
            i += 1;
        }
    }
    aus
}

fn gleich(erwartet: &Value, wert: Option<&Value>) -> bool {
    let normal = |s: &str| s.trim().to_lowercase();
    match (erwartet, wert) {
        (Value::Null, None | Some(Value::Null)) => true,
        (Value::String(e), Some(Value::String(w))) => {
            if let Some(teil) = e.strip_prefix('~') {
                return normal(w).contains(&normal(teil));
            }
            normal(e) == normal(w)
                || (e.chars().any(|c| c.is_ascii_digit())
                    && !e.contains('-')
                    && dokumentart::betrag_lesen(e).is_some()
                    && dokumentart::betrag_lesen(e) == dokumentart::betrag_lesen(w)
                    && e.chars().filter(char::is_ascii_alphabetic).count() == 0)
        }
        (Value::String(e), Some(Value::Number(n))) => normal(e) == n.to_string(),
        (Value::Number(e), Some(Value::String(w))) => e.to_string() == normal(w),
        (Value::Array(e), Some(Value::Array(w))) if e.iter().all(|x| !x.is_object()) => {
            e.len() == w.len() && e.iter().zip(w).all(|(a, b)| gleich(a, Some(b)))
        }
        (e, Some(w)) => e == w,
        _ => false,
    }
}

/// Zählt die erwarteten Felder (Blätter) und wie viele davon die Antwort trifft.
fn felder(erwartet: &Value, wert: Option<&Value>, pfad: &str, b: &mut Befund) {
    match erwartet {
        Value::Object(o) => {
            for (k, v) in o {
                felder(v, wert.and_then(|w| w.get(k)), &format!("{pfad}/{k}"), b);
            }
        }
        Value::Array(l) if l.iter().any(Value::is_object) => {
            for (i, v) in l.iter().enumerate() {
                felder(v, wert.and_then(|w| w.get(i)), &format!("{pfad}/{i}"), b);
            }
        }
        blatt => {
            b.felder_erwartet += 1;
            if gleich(blatt, wert) {
                b.felder_getroffen += 1;
            } else {
                b.hinweise.push(format!(
                    "{pfad}: erwartet {blatt}, bekommen {}",
                    wert.map(Value::to_string)
                        .unwrap_or_else(|| "nichts".into())
                ));
            }
        }
    }
}

/// Bewertet eine rohe Antwort des Modells für einen Fall.
pub fn bewerten(prompt: &Prompt, faelle: &Faelle, fall: &Fall, roh: &str) -> Befund {
    let mut b = Befund::default();
    let Some(json) = antwort::json_finden(roh).map(antwort::unsicher_anwenden) else {
        b.hinweise.push("Kein JSON-Objekt in der Antwort.".into());
        let mut zaehler = Befund::default();
        felder(&fall.erwartet, None, "", &mut zaehler);
        b.felder_erwartet = zaehler.felder_erwartet;
        return b;
    };
    b.lesbar = true;
    b.unsicher = antwort::unsicher(&json);

    // Schema: Pflichtfelder (außer bei „unsicher“) und die Art jedes bekannten Feldes.
    let muster: Value = serde_json::from_str(&prompt.schema).unwrap_or(Value::Null);
    let mut schema_hinweise = Vec::new();
    if !b.unsicher {
        for p in &faelle.pflicht {
            if json.get(p).is_none() {
                schema_hinweise.push(format!("Pflichtfeld „{p}“ fehlt"));
            }
        }
    }
    schema_pruefen(&muster, &json, "", &mut schema_hinweise);
    b.schema = schema_hinweise.is_empty();
    b.hinweise.extend(schema_hinweise);

    // Zahlen: Jede Zahl in den Texten der Antwort steht in der Eingabe.
    b.zahlen = true;
    if fall.zahlen {
        let mut alle = Vec::new();
        texte(&json, &mut alle);
        // Bekannt ist die Eingabe – und was der Fall in die Anweisung einsetzt (z. B. die Liste
        // der Kategorien mit ihren Kennungen).
        let mut bekannt = iso_als_deutsch(&fall.eingabe);
        for w in fall.werte.values().filter_map(Value::as_str) {
            bekannt.push_str(" ; ");
            bekannt.push_str(w);
        }
        if let Some(z) = erklaeren::fremde_zahl(&alle.join(" ; "), &bekannt) {
            b.zahlen = false;
            b.hinweise
                .push(format!("Die Zahl „{z}“ steht nicht in der Eingabe."));
        }
    }
    felder(&fall.erwartet, Some(&json), "", &mut b);
    b
}

// ── Der Lauf gegen ein Modell ───────────────────────────────────────────────

/// Wohin die Fälle gehen. Bewusst ohne `Debug`: Der Schlüssel darf in keiner Ausgabe landen.
#[derive(Clone)]
pub struct Ziel {
    pub adresse: String,
    pub modell: String,
    pub schluessel: String,
    pub zeitlimit_sekunden: u64,
}

/// Ergebnis eines einzelnen Auftrags.
#[derive(Clone, Debug, Serialize)]
pub struct Einzel {
    pub prompt: String,
    pub fall: String,
    pub durchgang: usize,
    pub dauer_ms: u64,
    /// Fehler der Verbindung (dann gibt es keinen Befund).
    pub fehler: Option<String>,
    pub befund: Befund,
}

/// Summen je Prompt.
#[derive(Clone, Debug, Serialize)]
pub struct Zeile {
    pub prompt: String,
    /// „erklaeren v2“
    pub fassung: String,
    pub auftraege: usize,
    pub lesbar: usize,
    pub schema: usize,
    pub zahlen: usize,
    pub unsicher: usize,
    pub felder_getroffen: usize,
    pub felder_erwartet: usize,
    pub dauer_ms_mittel: u64,
}

/// Das Ergebnis eines Laufs – ohne Inhalte der Antworten und ohne Schlüssel.
#[derive(Clone, Debug, Serialize)]
pub struct Bericht {
    pub modell: String,
    pub lokal: bool,
    pub wiederholen: usize,
    pub zeilen: Vec<Zeile>,
    pub einzeln: Vec<Einzel>,
}

/// Schickt die Fälle (alle oder die eines Prompts) `wiederholen`-mal an das Modell und zählt.
/// `melden` bekommt nach jedem Auftrag eine kurze Zeile (für die Kommandozeile).
pub fn laufen(
    ziel: &Ziel,
    nur: Option<&str>,
    wiederholen: usize,
    anbieter: &dyn Anbieter,
    melden: &mut dyn FnMut(&str),
) -> Result<Bericht, String> {
    let alle: Vec<Faelle> = alle_faelle()
        .into_iter()
        .filter(|f| nur.is_none_or(|n| n == f.prompt))
        .collect();
    if alle.is_empty() {
        return Err(format!(
            "Den Prompt „{}“ gibt es nicht. Es gibt: {}.",
            nur.unwrap_or_default(),
            prompts::alle()
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let wiederholen = wiederholen.clamp(1, 50);
    let lokal = super::anbindung::ist_lokal(&ziel.adresse);
    let mut einzeln = Vec::new();
    let mut zeilen = Vec::new();
    for f in &alle {
        let prompt = prompts::laden(&f.prompt);
        let anfang = einzeln.len();
        for fall in &f.faelle {
            let fertig = anweisung(&f.prompt, fall)?;
            for durchgang in 1..=wiederholen {
                let anfrage = Anfrage {
                    adresse: ziel.adresse.clone(),
                    modell: ziel.modell.clone(),
                    schluessel: ziel.schluessel.clone(),
                    system: fertig.system.clone(),
                    text: gesendet(prompt, fall),
                    zeitlimit_sekunden: ziel.zeitlimit_sekunden,
                    temperatur: fertig.temperatur,
                    // Wie im Programm: bei einem lokalen Modell keine Grenze mitschicken.
                    antwort_token: fertig.antwort_token.filter(|_| !lokal),
                };
                let start = Instant::now();
                let ergebnis = anbieter.fragen(&anfrage);
                let dauer_ms = start.elapsed().as_millis() as u64;
                let (fehler, befund) = match ergebnis {
                    Ok(roh) => (None, bewerten(prompt, f, fall, &roh.inhalt)),
                    Err(text) => {
                        let text = if ziel.schluessel.is_empty() {
                            text
                        } else {
                            text.replace(&ziel.schluessel, "••••")
                        };
                        (Some(text), Befund::default())
                    }
                };
                melden(&format!(
                    "{} · {} · {} ms · {}",
                    prompt.kennung(),
                    fall.name,
                    dauer_ms,
                    match &fehler {
                        Some(t) => format!("Fehler: {t}"),
                        None if befund.alles_gut() => "in Ordnung".to_string(),
                        None => befund.hinweise.join("; "),
                    }
                ));
                einzeln.push(Einzel {
                    prompt: f.prompt.clone(),
                    fall: fall.name.clone(),
                    durchgang,
                    dauer_ms,
                    fehler,
                    befund,
                });
            }
        }
        let teil = &einzeln[anfang..];
        let n = teil.len().max(1) as u64;
        zeilen.push(Zeile {
            prompt: f.prompt.clone(),
            fassung: prompt.kennung(),
            auftraege: teil.len(),
            lesbar: teil.iter().filter(|e| e.befund.lesbar).count(),
            schema: teil.iter().filter(|e| e.befund.schema).count(),
            zahlen: teil
                .iter()
                .filter(|e| e.befund.lesbar && e.befund.zahlen)
                .count(),
            unsicher: teil.iter().filter(|e| e.befund.unsicher).count(),
            felder_getroffen: teil.iter().map(|e| e.befund.felder_getroffen).sum(),
            felder_erwartet: teil.iter().map(|e| e.befund.felder_erwartet).sum(),
            dauer_ms_mittel: teil.iter().map(|e| e.dauer_ms).sum::<u64>() / n,
        });
    }
    Ok(Bericht {
        modell: ziel.modell.clone(),
        lokal,
        wiederholen,
        zeilen,
        einzeln,
    })
}

/// Der Bericht als Tabelle für die Kommandozeile.
pub fn tabelle(b: &Bericht) -> String {
    let mut zeilen = vec![format!(
        "{:<22} {:>8} {:>7} {:>7} {:>7} {:>9} {:>9}",
        "Prompt", "Aufträge", "lesbar", "Schema", "Zahlen", "Felder", "Dauer Ø"
    )];
    let von = |teil: usize, ganz: usize| format!("{teil}/{ganz}");
    for z in &b.zeilen {
        zeilen.push(format!(
            "{:<22} {:>8} {:>7} {:>7} {:>7} {:>9} {:>6} ms",
            z.fassung,
            z.auftraege,
            von(z.lesbar, z.auftraege),
            von(z.schema, z.auftraege),
            von(z.zahlen, z.auftraege),
            von(z.felder_getroffen, z.felder_erwartet),
            z.dauer_ms_mittel
        ));
    }
    let summe = |f: fn(&Zeile) -> usize| b.zeilen.iter().map(f).sum::<usize>();
    let alle = summe(|z| z.auftraege);
    zeilen.push(format!(
        "{:<22} {:>8} {:>7} {:>7} {:>7} {:>9}",
        "Summe",
        alle,
        von(summe(|z| z.lesbar), alle),
        von(summe(|z| z.schema), alle),
        von(summe(|z| z.zahlen), alle),
        von(summe(|z| z.felder_getroffen), summe(|z| z.felder_erwartet)),
    ));
    zeilen.join("\n")
}

// ── Eingebauter Test-Server ─────────────────────────────────────────────────

/// Die Beispielantwort zu einer Anfrage (anhand des gesendeten Inhalts); jede zweite unordentlich.
/// `None`: Diese Anfrage gehört zu keinem Fall.
pub fn beispielantwort(system: &str, text: &str, nr: usize) -> Option<String> {
    for f in alle_faelle() {
        let prompt = prompts::laden(&f.prompt);
        for fall in &f.faelle {
            if gesendet(prompt, fall) == text
                && anweisung(&f.prompt, fall).is_ok_and(|a| a.system == system)
            {
                return Some(if nr % 2 == 1 {
                    unordentlich(&fall.beispielantwort)
                } else {
                    fall.beispielantwort.to_string()
                });
            }
        }
    }
    None
}

/// Startet auf diesem Rechner einen kleinen Server, der die Chat-Schnittstelle nachspielt und auf
/// jeden Fall mit seiner Beispielantwort antwortet (abwechselnd sauber und unordentlich). Für
/// `hhb ki-pruefen --attrappe` und die Tests – ohne Modell und ohne Netz. Gibt die Adresse zurück;
/// der Server läuft, bis das Programm endet.
pub fn testserver() -> std::io::Result<String> {
    use std::io::{Read, Write};
    let lauscher = std::net::TcpListener::bind("127.0.0.1:0")?;
    let adresse = format!("http://127.0.0.1:{}/v1", lauscher.local_addr()?.port());
    std::thread::spawn(move || {
        let mut nr = 0usize;
        for strom in lauscher.incoming() {
            let Ok(mut strom) = strom else { continue };
            let mut gelesen = Vec::new();
            let mut puffer = [0u8; 8192];
            let koerper = loop {
                let Ok(n) = strom.read(&mut puffer) else {
                    break None;
                };
                gelesen.extend_from_slice(&puffer[..n]);
                let ende = gelesen.windows(4).position(|w| w == b"\r\n\r\n");
                if let Some(ende) = ende {
                    let kopf = String::from_utf8_lossy(&gelesen[..ende]).to_lowercase();
                    let laenge: usize = kopf
                        .lines()
                        .find_map(|z| z.strip_prefix("content-length:"))
                        .and_then(|l| l.trim().parse().ok())
                        .unwrap_or(0);
                    if gelesen.len() >= ende + 4 + laenge {
                        break Some(gelesen[ende + 4..ende + 4 + laenge].to_vec());
                    }
                }
                if n == 0 {
                    break None;
                }
            };
            let anfrage: Value = koerper
                .and_then(|k| serde_json::from_slice(&k).ok())
                .unwrap_or(Value::Null);
            let teil = |i: usize| {
                anfrage
                    .pointer(&format!("/messages/{i}/content"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            nr += 1;
            let (status, inhalt) = match beispielantwort(&teil(0), &teil(1), nr) {
                Some(a) => (
                    "200 OK",
                    serde_json::json!({
                        "choices": [{"message": {"role": "assistant", "content": a}}],
                        "usage": {"prompt_tokens": 100, "completion_tokens": 50}
                    })
                    .to_string(),
                ),
                None => (
                    "404 Not Found",
                    "{\"error\": \"Zu dieser Anfrage gibt es keinen Fall.\"}".to_string(),
                ),
            };
            let _ = strom.write_all(
                format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{inhalt}",
                    inhalt.len()
                )
                .as_bytes(),
            );
        }
    });
    Ok(adresse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ki::anbindung::{HttpAnbieter, Rohantwort};

    #[test]
    fn jeder_prompt_hat_faelle_und_jede_beispielantwort_besteht() {
        let alle = alle_faelle();
        assert_eq!(
            alle.len(),
            prompts::alle().len(),
            "je Prompt eine Datei mit Fällen"
        );
        for f in &alle {
            let prompt = prompts::laden(&f.prompt);
            assert!(!f.faelle.is_empty(), "{}: keine Fälle", f.prompt);
            for fall in &f.faelle {
                let wo = format!("{} · {}", f.prompt, fall.name);
                // Die Anweisung lässt sich wie im Programm füllen.
                let a = anweisung(&f.prompt, fall).unwrap_or_else(|e| panic!("{wo}: {e}"));
                assert!(
                    !a.system.contains("{{") && !a.system.contains("[[wenn"),
                    "{wo}"
                );
                // Gültig: die saubere Beispielantwort.
                let b = bewerten(prompt, f, fall, &fall.beispielantwort.to_string());
                assert!(b.alles_gut(), "{wo}: {:?}", b.hinweise);
                assert!(b.felder_erwartet >= 1, "{wo}: nichts erwartet");
                // Unordentlich: Denk-Text mit Klammern, Satz davor und danach, Codeblock.
                let b = bewerten(prompt, f, fall, &unordentlich(&fall.beispielantwort));
                assert!(b.alles_gut(), "{wo} (unordentlich): {:?}", b.hinweise);
                // Ungültig: kein JSON.
                let b = bewerten(prompt, f, fall, "Dazu kann ich leider nichts sagen.");
                assert!(!b.lesbar && !b.schema && !b.alles_gut(), "{wo}");
                assert_eq!(b.felder_getroffen, 0);
                // Abgeschnitten (Antwort zu lang): nicht lesbar.
                let roh = fall.beispielantwort.to_string();
                let halb: String = roh.chars().take(roh.chars().count() / 2).collect();
                assert!(
                    !bewerten(prompt, f, fall, &format!("<think>…</think>{halb}")).alles_gut(),
                    "{wo}"
                );
            }
        }
    }

    /// Hängt an den ersten Text der Antwort eine Zahl, die nirgends in der Eingabe steht.
    fn mit_erfundener_zahl(wert: &Value) -> Option<Value> {
        fn setzen(w: &mut Value) -> bool {
            match w {
                Value::String(s) if !s.is_empty() => {
                    s.push_str(" 987.654,32");
                    true
                }
                Value::Array(l) => l.iter_mut().any(setzen),
                Value::Object(o) => o.values_mut().any(setzen),
                _ => false,
            }
        }
        let mut neu = wert.clone();
        setzen(&mut neu).then_some(neu)
    }

    #[test]
    fn erfundene_zahlen_fallen_bei_jedem_prompt_auf() {
        let mut geprueft = 0;
        for f in &alle_faelle() {
            let prompt = prompts::laden(&f.prompt);
            for fall in f.faelle.iter().filter(|x| x.zahlen) {
                let Some(falsch) = mit_erfundener_zahl(&fall.beispielantwort) else {
                    continue; // Antwort ohne Text (z. B. nur ja/nein)
                };
                let b = bewerten(prompt, f, fall, &falsch.to_string());
                assert!(b.lesbar, "{} · {}", f.prompt, fall.name);
                assert!(
                    !b.zahlen,
                    "{} · {}: erfundene Zahl nicht bemerkt",
                    f.prompt, fall.name
                );
                assert!(
                    b.hinweise.iter().any(|h| h.contains("987.654,32")),
                    "{:?}",
                    b.hinweise
                );
                geprueft += 1;
            }
        }
        assert!(
            geprueft >= prompts::alle().len() - 2,
            "nur {geprueft} Fälle geprüft"
        );
    }

    #[test]
    fn schema_pflichtfelder_arten_und_unsicher() {
        let f = alle_faelle()
            .into_iter()
            .find(|f| f.prompt == "dokumentart")
            .unwrap();
        let prompt = prompts::laden("dokumentart");
        let fall = &f.faelle[0];
        // Pflichtfeld fehlt.
        let b = bewerten(prompt, &f, fall, r#"{"sicherheit": 80}"#);
        assert!(b.lesbar && !b.schema);
        assert!(
            b.hinweise.iter().any(|h| h.contains("„art“")),
            "{:?}",
            b.hinweise
        );
        // Falsche Art: Liste statt Text.
        let b = bewerten(
            prompt,
            &f,
            fall,
            r#"{"art": ["rechnung"], "sicherheit": 80}"#,
        );
        assert!(!b.schema);
        // Zahl als Text und zusätzliche Felder sind in Ordnung.
        let b = bewerten(
            prompt,
            &f,
            fall,
            r#"{"art": "rechnung", "sicherheit": "80", "notiz": "x"}"#,
        );
        assert!(b.schema, "{:?}", b.hinweise);
        // „unsicher“: Pflichtfelder dürfen fehlen; das Schema gilt als erfüllt.
        let b = bewerten(prompt, &f, fall, r#"{"unsicher": true}"#);
        assert!(b.lesbar && b.schema && b.unsicher && b.zahlen);
        assert!(b.felder_getroffen < b.felder_erwartet);
    }

    #[test]
    fn iso_daten_gelten_wie_deutsche() {
        assert_eq!(
            iso_als_deutsch("am 2026-11-12 und 2027-01"),
            "am 12.11.2026 und 2027-01"
        );
        assert_eq!(iso_als_deutsch("12026-11-123"), "12026-11-123");
        assert!(gleich(
            &serde_json::json!("129,90"),
            Some(&serde_json::json!("129,90 €"))
        ));
        assert!(gleich(
            &serde_json::json!("~Hausrat"),
            Some(&serde_json::json!("Hausratversicherung"))
        ));
        assert!(!gleich(
            &serde_json::json!("2026-11-12"),
            Some(&serde_json::json!("2026-11-13"))
        ));
        assert!(gleich(&serde_json::json!(null), None));
        assert!(gleich(
            &serde_json::json!(90),
            Some(&serde_json::json!("90"))
        ));
    }

    /// Antwortet auf jeden Fall mit seiner Beispielantwort – ohne Netz.
    struct Musterschueler(std::cell::Cell<usize>);

    impl Anbieter for Musterschueler {
        fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
            self.0.set(self.0.get() + 1);
            // Lokales Ziel: keine Antwortlänge, aber die Temperatur des Prompts.
            assert!(a.antwort_token.is_none() && a.temperatur.is_some());
            beispielantwort(&a.system, &a.text, self.0.get())
                .map(|inhalt| Rohantwort {
                    inhalt,
                    token_ein: None,
                    token_aus: None,
                })
                .ok_or_else(|| "kein Fall".to_string())
        }
    }

    fn ziel(adresse: &str) -> Ziel {
        Ziel {
            adresse: adresse.into(),
            modell: "testmodell".into(),
            schluessel: String::new(),
            zeitlimit_sekunden: 20,
        }
    }

    #[test]
    fn lauf_zaehlt_je_prompt_und_schreibt_eine_tabelle() {
        let anbieter = Musterschueler(std::cell::Cell::new(0));
        let mut meldungen = Vec::new();
        let b = laufen(
            &ziel("http://127.0.0.1:1/v1"),
            None,
            2,
            &anbieter,
            &mut |z| meldungen.push(z.to_string()),
        )
        .unwrap();
        assert!(b.lokal);
        assert_eq!(b.zeilen.len(), prompts::alle().len());
        let faelle: usize = alle_faelle().iter().map(|f| f.faelle.len()).sum();
        assert_eq!(b.einzeln.len(), faelle * 2);
        assert_eq!(meldungen.len(), faelle * 2);
        for z in &b.zeilen {
            assert_eq!(
                (z.lesbar, z.schema, z.zahlen),
                (z.auftraege, z.auftraege, z.auftraege),
                "{}",
                z.prompt
            );
            assert_eq!(z.felder_getroffen, z.felder_erwartet, "{}", z.prompt);
        }
        let t = tabelle(&b);
        assert!(t.lines().next().unwrap().starts_with("Prompt"));
        assert!(t.contains("erklaeren v") && t.lines().last().unwrap().starts_with("Summe"));
        // Nur ein Prompt; ein unbekannter Name nennt die vorhandenen.
        let b = laufen(
            &ziel("http://127.0.0.1:1/v1"),
            Some("erklaeren"),
            1,
            &anbieter,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(b.zeilen.len(), 1);
        let f = laufen(
            &ziel("http://127.0.0.1:1/v1"),
            Some("gibtsnicht"),
            1,
            &anbieter,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(f.contains("erklaeren") && f.contains("gibtsnicht"));
        // Der Bericht als JSON enthält weder Antworten noch einen Schlüssel.
        let json = serde_json::to_string(&b).unwrap();
        assert!(json.contains("\"dauer_ms\"") && !json.contains("schluessel"));
    }

    #[test]
    fn eingebauter_testserver_spricht_die_chat_schnittstelle() {
        let adresse = testserver().unwrap();
        let b = laufen(
            &ziel(&adresse),
            Some("dokumentart"),
            2,
            &HttpAnbieter,
            &mut |_| {},
        )
        .unwrap();
        let z = &b.zeilen[0];
        assert!(z.auftraege >= 2);
        assert_eq!(
            (z.lesbar, z.schema, z.zahlen),
            (z.auftraege, z.auftraege, z.auftraege)
        );
        assert!(b.einzeln.iter().all(|e| e.fehler.is_none()));
        // Eine Anfrage, die zu keinem Fall gehört, ist ein Fehler der Verbindung – kein Befund.
        let fremd = HttpAnbieter.fragen(&Anfrage {
            adresse,
            modell: "testmodell".into(),
            schluessel: String::new(),
            system: "x".into(),
            text: "y".into(),
            zeitlimit_sekunden: 20,
            temperatur: None,
            antwort_token: None,
        });
        assert!(fremd.is_err());
    }
}
