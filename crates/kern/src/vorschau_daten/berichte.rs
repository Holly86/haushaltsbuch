//! Vorschau-Daten von Schritt 10 · R: Jahresrückblick, Monatsbericht, ihre CSV-Dateien und
//! nachgespielte Begleittexte der KI. Gelesen in app/src/vorschau/berichte.ts.
//!
//! `&szenario=dezember` zeigt den 16.12.2026 (`beispiel::berichte::dezember`): Start mit den
//! Kacheln „Monatsbericht“ (November, ungelesen) und „Budgets im Blick“ (Lebensmittel wird bei
//! diesem Tempo überschritten), der Punkt in „Zu erledigen“, das Monatsblatt mit Hochrechnung und
//! der Jahresrückblick 2026 mit vollständigem Vorjahr.
//!
//! Die Vorschau hat keine KI. `?ki=1` spielt sie nach: Die Texte unter `ki` sind mit einer
//! Attrappe entstanden, die wie ein lokales Modell antwortet (Denk-Text, Satz davor, Codeblock) –
//! beim Jahresrückblick mit Zahlen aus der Liste (Text der KI, gegengeprüft), beim Monatsbericht
//! mit einer selbst gerechneten Zahl (verworfen, fester Textbaustein mit Grund).

use crate::berichte::{self, text};
use crate::datum::Tag;
use crate::hintergrund::{Direkt, Still};
use crate::ki::{self, Anbieter, Anfrage, Rohantwort};
use crate::plan::blatt;
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Haushalt, erfassen};
use serde_json::{Map, Value, json};
use std::rc::Rc;

/// Antwortet wie ein lokales Modell – unordentlich, aber mit dem verlangten JSON.
struct Nachgespielt;

fn wert<'a>(liste: &'a str, name: &str) -> &'a str {
    liste
        .lines()
        .find_map(|z| z.strip_prefix(name))
        .map(str::trim)
        .unwrap_or_default()
}

impl Anbieter for Nachgespielt {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let t = &a.text;
        let inhalt = if t.contains("Bericht: Jahresrückblick") {
            let jahr = wert(t, "Bericht: Jahresrückblick");
            let bereich = wert(t, "Bereich eins der Ausgaben:");
            let name = bereich.split(" mit ").next().unwrap_or_default();
            format!(
                "<think>\nIch nehme nur Zahlen aus der Liste und rechne nichts.\n</think>\nGern, hier ist der Text:\n```json\n{{\"text\": \"{jahr} blieb unter dem Strich ein Überschuss von {}; die Sparquote lag bei {}. Der größte Bereich der Ausgaben war {name}. {} Insgesamt ein Jahr ohne große Überraschungen.\"}}\n```",
                wert(t, "Überschuss:"),
                wert(t, &format!("Sparquote {jahr}:")),
                if t.contains("Teurer geworden:") {
                    "Bei den Verträgen lohnt ein Blick: Mindestens einer ist teurer geworden."
                } else {
                    "Bei den Verträgen ist nichts teurer geworden."
                }
            )
        } else {
            // Selbst gerechnet: Diese Zahl steht nicht in der Liste und wird verworfen.
            "{\"text\": \"Der Monat lief gut, im Schnitt wurden 123,45 € am Tag ausgegeben.\"}"
                .to_string()
        };
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(400),
            token_aus: Some(90),
        })
    }
}

fn ki_einschalten(h: &Haushalt) -> Ergebnis<()> {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "deepseek-r1:14b"),
        ("ki.vorlage", "lokal"),
        ("ki.adresse", "http://192.168.178.20:11434/v1"),
    ] {
        ki::einstellung_setzen(h, s, w)?;
    }
    Ok(())
}

fn schluessel(art: &str, zeitraum: &str) -> String {
    format!("{art}:{zeitraum}")
}

/// Alle Berichte dieses Haushalts: je Jahr und je Monat der Auswahl, ihre CSV-Dateien und die
/// Titel für die Liste der fertigen Ansichten.
fn berichte_daten(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    let standard = berichte::rueckblick(h, heute, None)?;
    let mut jahre = Map::new();
    let mut csv = Map::new();
    for j in &standard.jahre {
        let jahr: i32 = j.wert.parse().unwrap_or(standard.jahr);
        jahre.insert(
            j.wert.clone(),
            serde_json::to_value(berichte::rueckblick(h, heute, Some(jahr))?)?,
        );
        csv.insert(
            schluessel("jahr", &j.wert),
            serde_json::to_value(berichte::csv(h, heute, "jahr", &j.wert)?)?,
        );
    }
    let mut monate = Map::new();
    let mut standard_monat = None;
    if berichte::monat::faelliger_monat(h, heute)?.is_some() {
        let erster = berichte::monatsbericht(h, heute, None)?;
        standard_monat = Some(erster.monat.clone());
        for m in &erster.monate {
            let monat = Monat::lesen(&m.wert);
            monate.insert(
                m.wert.clone(),
                serde_json::to_value(berichte::monatsbericht(h, heute, monat)?)?,
            );
            csv.insert(
                schluessel("monat", &m.wert),
                serde_json::to_value(berichte::csv(h, heute, "monat", &m.wert)?)?,
            );
        }
    }
    let ansichten: Vec<Value> = berichte::ansichten(h, heute)?
        .into_iter()
        .map(|(kennung, titel, ..)| json!({ "kennung": kennung, "titel": titel }))
        .collect();
    Ok(json!({
        "standard_jahr": standard.jahr.to_string(),
        "jahre": jahre,
        "standard_monat": standard_monat,
        "monate": monate,
        "csv": csv,
        "ansichten": ansichten,
        "ki": {},
    }))
}

/// Begleittexte, wie sie mit eingeschalteter KI entstehen (für `?ki=1`): Standardjahr und
/// Vormonat. Schaltet die KI in diesem Haushalt ein – darum nur auf einer Kopie aufrufen.
fn ki_texte(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    ki_einschalten(h)?;
    let mut texte = Map::new();
    let mut ziele = vec![(
        "jahr",
        berichte::rueckblick(h, heute, None)?.jahr.to_string(),
    )];
    if let Some(m) = berichte::monat::faelliger_monat(h, heute)? {
        ziele.push(("monat", m.text()));
    }
    for (art, zeitraum) in ziele {
        let t = ki::mit_anbieter(Rc::new(Nachgespielt), || {
            ki::vorabruf::ausfuehren(&Direkt(h), &Still, heute, "Begleittext zum Bericht", |h| {
                berichte::text_schreiben(h, heute, art, &zeitraum, true)
            })
        })?;
        debug_assert!(text::Art::lesen(art).is_some());
        texte.insert(schluessel(art, &zeitraum), serde_json::to_value(t)?);
    }
    Ok(Value::Object(texte))
}

fn mit_kopie<T>(name: &str, tun: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-berichte-{name}-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("kopie.hhb"))?;
        tun(&h)
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

/// `&szenario=dezember`: Start, „Zu erledigen“, Monatsblatt (Dezember und November) und Berichte
/// am 16.12.2026.
fn dezember() -> Ergebnis<Value> {
    mit_kopie("dezember", |h| {
        let heute = crate::beispiel::berichte::dezember(h)?;
        // Erst „Zu erledigen“ (legt den Monatsbericht an), dann der Start, der ihn zeigt.
        let zu_erledigen = erfassen::zu_erledigen(h, heute)?;
        let start = crate::ansicht::start(h, heute)?;
        let mut blaetter = Map::new();
        for n in [-1, 0] {
            let monat = Monat::von(heute).plus(n);
            blaetter.insert(
                monat.text(),
                serde_json::to_value(blatt::monatsblatt(h, monat, heute)?)?,
            );
        }
        let mut b = berichte_daten(h, heute)?;
        b["ki"] = ki_texte(h, heute)?;
        Ok(json!({
            "start": start,
            "zu_erledigen": zu_erledigen,
            "plan": {
                "aktuell": Monat::von(heute).text(),
                "blaetter": blaetter,
                "buchungen": {},
                "posten": {},
            },
            "berichte": b,
            // Schritt 10 · B2a: Budget ändern mitten im Monat (mit Hochrechnung).
            "budget": super::drill::budget_daten(h, heute)?,
        }))
    })
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut alle = Map::new();
    let mut b = berichte_daten(h, heute)?;
    b["ki"] = mit_kopie("ki", |kopie| ki_texte(kopie, heute))?;
    alle.insert("berichte".into(), b);
    alle.insert("szenario_dezember".into(), dezember()?);
    Ok(alle)
}
