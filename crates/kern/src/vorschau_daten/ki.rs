//! Vorschau-Daten von P5: die Seite „KI und Automatik“ des Beispielhaushalts.
//!
//! Schritt 7 · K: Dazu ein **nachgespielter Lauf** „Kategorien vergeben“ – mit dem echten Kern, einer
//! Attrappe statt des Modells (unordentliche Antworten wie von einem lokalen Modell: Denk-Text,
//! Sätze, fehlende Einträge) und einer Kopie des Beispielhaushalts mit zusätzlichen erfundenen
//! Buchungen. Die Vorschau im Browser spielt die Stände, das Ergebnis und die Rückfragen ab.

use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::datum::Tag;
use crate::hintergrund::{Anzeige, Direkt, Fortschritt, Stand};
use crate::ki::{Anbieter, Anfrage, Rohantwort};
use crate::{Cent, Ergebnis, Haushalt, ki};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let mut ansicht = ki::ansicht(h, heute)?;
    // Die Bilder entstehen unter Linux; im Programm (Windows) steht hier der Satz der Texterkennung von Windows.
    ansicht.texterkennung = ki::texterkennung::Verfuegbarkeit {
        verfuegbar: true,
        text: "Scans und Fotos werden auf diesem PC mit der Texterkennung von Windows gelesen (Deutsch).".into(),
    };
    m.insert("ki_ansicht".into(), serde_json::to_value(&ansicht)?);
    // Probe mit einem Text, den das Ersetzen nicht fassen kann (IBAN mit Punkten).
    m.insert(
        "ki_probe_unsicher".into(),
        json!(ki::schwaerzen_probe(
            h,
            "Abbuchung von DE00.2505.0180.0000.1111.01"
        )?),
    );
    // S5: Ergebnis von „Offenes mit der KI vorbereiten“ im Beispiel (KI aus).
    m.insert(
        "ki_vorbereitet".into(),
        serde_json::to_value(ki::offenes_vorbereiten(h, heute)?)?,
    );
    // Schritt 7: Schätzung und Lauf „Kategorien vergeben“ mit eingeschalteter (lokaler) KI –
    // nachgespielt an einer Kopie mit zusätzlichen erfundenen Buchungen.
    let ((schaetzung, schaetzung_lokal), lauf) = lauf_nachspielen(heute)?;
    m.insert(
        "ki_zeitraum_bereit".into(),
        serde_json::to_value(schaetzung)?,
    );
    m.insert(
        "ki_zeitraum_bereit_lokal".into(),
        serde_json::to_value(schaetzung_lokal)?,
    );
    m.insert("ki_lauf".into(), lauf);
    // Ohne Lauf: keine Rückfragen (so sieht der Dialog leer aus).
    m.insert(
        "ki_rueckfragen".into(),
        serde_json::to_value(ki::rueckfragen::ansicht(h)?)?,
    );
    Ok(m)
}

/// Erfundene Buchungen ohne Kategorie, wie sie nach einem Import aus einer Banking-App kommen.
const ZUSAETZLICH: &[(&str, &str, i64)] = &[
    (
        "",
        "WESTFALEN.TANKSTELLE/MUSTERSTADT VISA Debitkartenumsatz vom 03.11.2026",
        -6120,
    ),
    ("ARAL STATION 4711", "Kartenzahlung girocard", -5480),
    (
        "DM-DROGERIE MARKT SAGT DANKE",
        "VISA Debitkartenumsatz vom 14.11.2026",
        -1835,
    ),
    ("Hofkasse Wiese 0815", "Kartenzahlung", -1240),
    (
        "HOFKASSE WIESE 4711",
        "VISA Debitkartenumsatz vom 21.11.2026",
        -980,
    ),
    ("Tierbedarf Pfötchen", "Kartenzahlung", -3999),
    ("Tierbedarf Pfötchen", "Futter", -2450),
    ("Max Beispielmann", "Danke", -2500),
    ("Musikschule Klangvoll", "Unterricht 11/2026", -6500),
    ("Copyshop Druckpunkt", "Kartenzahlung", -790),
    ("Gartenfreunde Am Bach e.V.", "Beitrag 2026", -3600),
    ("Handwerkerhof Schulz", "Rechnung 2026-118", -18900),
];

/// Was die Attrappe je Gegenpartei antwortet (Kennung der Kategorie bzw. besondere Antwort).
fn antwort_fuer(text: &str, id: &dyn Fn(&str) -> i64, schon_gefragt: bool) -> Option<Value> {
    let k = |kennung: &str| format!("k{}", id(kennung));
    Some(if text.contains("Hofkasse") || text.contains("HOFKASSE") {
        json!({"kategorie": k("lebensmittel.baecker_markt"), "sicherheit": 85})
    } else if text.contains("Tierbedarf") {
        json!({"neu": {"name": "Haustiere", "haupt": k("haushalt")}, "sicherheit": 80})
    } else if text.contains("Beispielmann") {
        json!({"frage": "Wofür zahlen Sie an „Max Beispielmann“?",
               "antworten": [k("sonstiges.geschenke"), k("freizeit"), k("wohnen.miete")]})
    } else if text.contains("Musikschule") {
        json!({"kategorie": "Kinder › Kita und Schule", "sicherheit": "70 %"})
    } else if text.contains("Copyshop") {
        json!({"kategorie": k("sonstiges"), "sicherheit": 40})
    } else if text.contains("Gartenfreunde") {
        // Fehlt in der ersten Antwort – kommt erst auf die Nachfrage.
        if !schon_gefragt {
            return None;
        }
        json!({"kategorie": k("abos.mitgliedschaften"), "sicherheit": 80})
    } else if text.contains("Handwerkerhof") {
        json!({"kategorie": k("wohnen.reparatur"), "sicherheit": 90})
    } else {
        json!({"kategorie": null})
    })
}

/// Antwortet wie ein lokales Modell: erst Denk-Text, dann ein Satz, dann das JSON.
struct Nachgespielt {
    ids: Vec<(String, i64)>,
    gefragt: RefCell<HashSet<String>>,
}

impl Anbieter for Nachgespielt {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let id = |kennung: &str| {
            self.ids
                .iter()
                .find(|(k, _)| k == kennung)
                .map(|(_, i)| *i)
                .unwrap_or(0)
        };
        let mut liste = Vec::new();
        let teil = a.text.split("GEGENPARTEIEN:").nth(1).unwrap_or_default();
        for zeile in teil.lines() {
            let mut stuecke = zeile.split(" | ");
            let Some(nr) = stuecke.next().and_then(|n| n.trim().parse::<u64>().ok()) else {
                continue;
            };
            let text = zeile.rsplit(" | ").next().unwrap_or_default().to_string();
            let schon = !self.gefragt.borrow_mut().insert(text.clone());
            if let Some(mut eintrag) = antwort_fuer(&text, &id, schon) {
                eintrag["nr"] = json!(nr);
                liste.push(eintrag);
            }
        }
        Ok(Rohantwort {
            inhalt: format!(
                "<think>\nIch gehe die Gegenparteien einzeln durch …\n</think>\n\nHier ist das Ergebnis:\n{}",
                json!({ "ergebnisse": liste })
            ),
            token_ein: Some(900),
            token_aus: Some(120),
        })
    }
}

/// Merkt sich jeden Stand; wartende Stände bekommen vier Sekunden Wartezeit (für die Anzeige).
#[derive(Default)]
struct Mitschrift(RefCell<Vec<Anzeige>>);

impl Fortschritt for Mitschrift {
    fn melden(&self, stand: &Stand) {
        let mut liste = self.0.borrow_mut();
        if stand.wartet_auf_ki {
            for s in 0..=4 {
                liste.push(Anzeige::aus(stand, Some(s), false));
            }
        } else {
            liste.push(Anzeige::aus(stand, None, false));
        }
    }
}

fn lauf_nachspielen(heute: Tag) -> Ergebnis<((ki::Schaetzung, ki::Schaetzung), Value)> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-ki-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("lauf.hhb"))?;
        let tom: i64 = h.conn.query_row(
            "SELECT id FROM konto WHERE name = 'Girokonto Tom'",
            [],
            |r| r.get(0),
        )?;
        let mut neue = Vec::new();
        for (i, (gp, zweck, cent)) in ZUSAETZLICH.iter().enumerate() {
            neue.push(buchungen::umsatz_erfassen(
                &h,
                &NeuerUmsatz {
                    konto_id: tom,
                    datum: crate::datum::lesen(&format!("2026-11-{:02}", 3 + i * 2))
                        .unwrap_or(heute),
                    betrag: Cent::new(*cent),
                    gegenpartei: gp,
                    verwendungszweck: zweck,
                    stufe: Stufe::Gebucht,
                    quelle: "beispiel",
                    kategorie: None,
                },
            )?);
        }
        // Ein lokales Modell im eigenen Netz: kein Schlüssel, keine Kosten, kleine Aufträge.
        for (s, w) in [
            ("ki.aktiv", "ja"),
            ("ki.modell", "deepseek-r1:14b"),
            ("ki.vorlage", "lokal"),
            ("ki.adresse", "http://192.168.178.20:11434/v1"),
            ("ki.stapel_gruppen", "3"),
        ] {
            ki::einstellung_setzen(&h, s, w)?;
        }
        let schaetzung_lokal = ki::zeitraum_schaetzen(&h, heute, None, None, true)?;
        // Review 3, Befund 18: Zählzeile und angezeigte Einstellung aus derselben Kopie wie Schätzung
        // und Lauf – sonst stünden im selben Kasten „1 Buchung“ und „12 Buchungen“, „3“ und „25“.
        let ohne_kategorie_text = ki::ansicht(&h, heute)?.ohne_kategorie_text;
        // „Offenes mit der KI vorbereiten“ mit eingeschalteter KI (sonst sagt es „Die KI ist aus“).
        let vorbereiten = ki::vorbereiten_ansicht(&h)?;
        let stapel_am_ort = crate::einstellungen::seite::am_ort(&h, "ki", "ki.stapel_gruppen")?;
        // Dieselbe Schätzung mit Preisen eines Anbieters im Internet (für die Vorschau mit Schlüssel).
        ki::einstellung_setzen(&h, "ki.preis_eingabe_cent_je_million", "50")?;
        ki::einstellung_setzen(&h, "ki.preis_ausgabe_cent_je_million", "200")?;
        let schaetzung = ki::zeitraum_schaetzen(&h, heute, None, None, true)?;
        ki::einstellung_setzen(&h, "ki.preis_eingabe_cent_je_million", "0")?;
        ki::einstellung_setzen(&h, "ki.preis_ausgabe_cent_je_million", "0")?;
        let mut ids = Vec::new();
        for k in crate::kategorien::alle(&h)? {
            if let Some(kennung) = k.kennung {
                ids.push((kennung, k.id));
            }
        }
        let anbieter = Rc::new(Nachgespielt {
            ids,
            gefragt: RefCell::default(),
        });
        let mitschrift = Mitschrift::default();
        let e = ki::mit_anbieter(anbieter, || {
            ki::zeitraum_kategorisieren(&Direkt(&h), &mitschrift, heute, None, None, true)
        })?;
        let rueckfragen = ki::rueckfragen::ansicht(&h)?;
        let lauf = json!({
            "staende": mitschrift.0.into_inner(),
            "ende": {
                "titel": ki::kategorisieren::TITEL,
                "text": e.text,
                "ton": e.ton,
                "rueckfragen": rueckfragen.fragen.len(),
            },
            "rueckfragen": rueckfragen,
            "neue_kategorien": ki::kategorisieren::neue_kategorien(&h)?,
            "ohne_kategorie_text": ohne_kategorie_text,
            "vorbereiten": vorbereiten,
            "stapel_am_ort": stapel_am_ort,
            "hinweis": format!(
                "Vorschau: nachgespielter Lauf an einer Kopie des Beispielhaushalts mit {} zusätzlichen erfundenen Buchungen; ein lokales Modell wird durch vorbereitete Antworten ersetzt.",
                ZUSAETZLICH.len()
            ),
        });
        Ok(((schaetzung, schaetzung_lokal), lauf))
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}
