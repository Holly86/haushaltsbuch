//! Vorschau-Daten von Schritt 8 · J · Steuer-Jahresabschluss.
//!
//! - `jahresabschluss`: je Jahr die Ansicht der Unterseite Steuern › Jahresabschluss;
//!   `jahresabschluss_start` nennt das Jahr, das ohne Wahl gilt.
//! - `jahresabschluss_ki`: Ergebnis von „Fehlende Bescheinigungen vorschlagen“ – nachgespielt an
//!   einer Kopie des Beispielhaushalts mit eingeschalteter (lokaler) KI und einer Attrappe, die
//!   unordentlich antwortet wie ein lokales Modell (Denk-Text, Satz davor, ein doppelter Vorschlag).

use crate::datum::Tag;
use crate::hintergrund::{Direkt, Still};
use crate::ki::{self, Anbieter, Anfrage, Rohantwort};
use crate::{Ergebnis, Haushalt, jahresabschluss};
use serde_json::{Map, Value};
use std::rc::Rc;

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut e = Map::new();
    let mut jahre = Map::new();
    for jahr in jahresabschluss::jahre(h, heute)? {
        jahre.insert(
            jahr.to_string(),
            serde_json::to_value(jahresabschluss::ansicht(h, Some(jahr), heute)?)?,
        );
    }
    e.insert("jahresabschluss".into(), Value::Object(jahre));
    e.insert(
        "jahresabschluss_start".into(),
        Value::from(jahresabschluss::standardjahr(h, heute)?),
    );
    e.insert(
        "jahresabschluss_ki".into(),
        serde_json::to_value(ki_nachspielen(heute)?)?,
    );
    Ok(e)
}

/// Antwortet auf die Liste der Quellen mit zwei passenden und einem doppelten Vorschlag.
struct Nachgespielt;

fn nummer(text: &str, teil: &str) -> usize {
    text.lines()
        .find(|z| z.contains(teil))
        .and_then(|z| z.split('.').next())
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0)
}

impl Anbieter for Nachgespielt {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let t = &a.text;
        let inhalt = format!(
            "<think>Die Liste enthält Gehälter, ein Tagesgeld und zwei Betriebe …</think>\n\
             Folgende Bescheinigungen könnten noch fehlen:\n\
             {{\"vorschlaege\": [\
             {{\"nr\": {tom}, \"bescheinigung\": \"Bescheinigung über vermögenswirksame Leistungen\", \"grund\": \"Für die Arbeitnehmer-Sparzulage in der Anlage VL.\"}}, \
             {{\"nr\": \"{tagesgeld}\", \"bescheinigung\": \"Jahressteuerbescheinigung\", \"grund\": \"Zinsen\"}}, \
             {{\"nr\": {grafik}, \"bescheinigung\": \"Beitragsbescheinigung der Künstlersozialkasse\", \"grund\": \"Falls die Arbeit als Grafikerin über die Künstlersozialkasse versichert ist.\"}}\
             ]}}",
            tom = nummer(t, "Gehalt [Person 1]"),
            tagesgeld = nummer(t, "Tagesgeld"),
            grafik = nummer(t, "Betrieb: Grafikdesign"),
        );
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(600),
            token_aus: Some(120),
        })
    }
}

fn ki_nachspielen(heute: Tag) -> Ergebnis<jahresabschluss::ki::KiErgebnis> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-jahresabschluss-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("ki.hhb"))?;
        for (s, w) in [
            ("ki.aktiv", "ja"),
            ("ki.modell", "deepseek-r1:14b"),
            ("ki.vorlage", "lokal"),
            ("ki.adresse", "http://192.168.178.20:11434/v1"),
        ] {
            ki::einstellung_setzen(&h, s, w)?;
        }
        let jahr = jahresabschluss::standardjahr(&h, heute)?;
        ki::mit_anbieter(Rc::new(Nachgespielt), || {
            ki::vorabruf::ausfuehren(
                &Direkt(&h),
                &Still,
                heute,
                "Fehlende Bescheinigungen",
                |h| jahresabschluss::ki::vorschlagen(h, heute, jahr),
            )
        })
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}
