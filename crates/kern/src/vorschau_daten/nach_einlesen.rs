//! Vorschau-Daten von Schritt 8 · E: ein **nachgespielter Lauf nach dem Einlesen**.
//!
//! An einer Kopie des Beispielhaushalts mit einem (nachgespielten) lokalen Modell wird ein erfundener
//! Kontoauszug eingelesen – mit dem echten Kern: Regeln und Händlerwissen beim Buchen, dann die
//! Aufgabe bei „nur fragen“ (Anbieter mit Kosten) und der Lauf bei „automatisch“ (kostenloses
//! Modell). Die Attrappe antwortet wie ein lokales Modell (Denk-Text, Satz davor). Die Vorschau im
//! Browser spielt nach „Auszug einlesen“ die Stände, das Ergebnis und den Sprung ab.
//!
//! Szenarien: `&szenario=einlesen` (lokales Modell, automatisch) und `&szenario=einlesen_fragen`
//! (Anbieter mit Kosten, nur fragen) ersetzen die Seite „KI und Automatik“.

use crate::auszug::{self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis};
use crate::datum::Tag;
use crate::hintergrund::{Anzeige, Direkt, Fortschritt, Stand};
use crate::ki::nach_einlesen::{self, Pruefung};
use crate::ki::{Anbieter, Anfrage, Rohantwort};
use crate::{Cent, Ergebnis, Haushalt, ki};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::rc::Rc;

/// Erfundene Zeilen des eingelesenen Auszugs (Tag, Gegenpartei, Zweck, Cent, Mandat).
const AUSZUG: &[(&str, &str, &str, i64, &str)] = &[
    (
        "2026-10-20",
        "Sportverein Grünweiß e.V.",
        "Mitgliedsbeitrag 10/2026",
        -2_400,
        "SV-0815",
    ),
    (
        "2026-11-03",
        "ARAL STATION 4711",
        "Kartenzahlung girocard",
        -5_480,
        "",
    ),
    (
        "2026-11-06",
        "Musikschule Klangvoll",
        "Unterricht 11/2026",
        -6_500,
        "",
    ),
    (
        "2026-11-09",
        "Tierbedarf Pfötchen",
        "Kartenzahlung",
        -3_999,
        "",
    ),
    ("2026-11-12", "Tierbedarf Pfötchen", "Futter", -2_450, ""),
    // 35,00 €: Kein anderer Betrag des Beispielhaushalts auf diesem Konto, damit der Auszug nicht
    // eine vorhandene Buchung „belegt“ (gleicher Betrag, Nachbartag), statt eine neue zu bringen.
    ("2026-11-14", "Max Beispielmann", "Danke", -3_500, ""),
    (
        "2026-11-16",
        "Copyshop Druckpunkt",
        "Kartenzahlung",
        -790,
        "",
    ),
    (
        "2026-11-18",
        "Handwerkerhof Schulz",
        "Rechnung 2026-118",
        -18_900,
        "",
    ),
    (
        "2026-11-20",
        "Sportverein Grünweiß e.V.",
        "Mitgliedsbeitrag 11/2026",
        -2_400,
        "SV-0815",
    ),
];

pub(super) fn eintraege(_h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-einlesen-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = nachspielen(&ordner, heute);
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

/// Was die Attrappe zu einer Zeile antwortet (Kategorien und Vertragsvorschläge).
fn antwort_fuer(text: &str, id: &dyn Fn(&str) -> i64) -> Value {
    let k = |kennung: &str| format!("k{}", id(kennung));
    if text.contains("Tierbedarf") {
        json!({"kategorie": k("haushalt"), "sicherheit": 85})
    } else if text.contains("Beispielmann") {
        json!({"frage": "Wofür zahlen Sie an „Max Beispielmann“?",
               "antworten": [k("sonstiges.geschenke"), k("freizeit"), k("wohnen.miete")]})
    } else if text.contains("Musikschule") {
        json!({"kategorie": "Kinder › Kita und Schule", "sicherheit": "80 %"})
    } else if text.contains("Copyshop") {
        json!({"kategorie": k("sonstiges"), "sicherheit": 40})
    } else if text.contains("Handwerkerhof") {
        json!({"kategorie": k("wohnen.reparatur"), "sicherheit": 90})
    } else if text.contains("Sportverein") {
        json!({"kategorie": k("abos.mitgliedschaften"), "sicherheit": 90})
    } else {
        json!({"kategorie": null})
    }
}

struct Nachgespielt {
    ids: Vec<(String, i64)>,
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
        let json = if let Some(teil) = a.text.split("GEGENPARTEIEN:").nth(1) {
            for zeile in teil.lines() {
                let Some(nr) = zeile
                    .split(" | ")
                    .next()
                    .and_then(|n| n.trim().parse::<u64>().ok())
                else {
                    continue;
                };
                let mut e = antwort_fuer(zeile, &id);
                e["nr"] = json!(nr);
                liste.push(e);
            }
            json!({ "ergebnisse": liste })
        } else if a.text.contains("VORSCHLÄGE:") {
            for zeile in a.text.lines() {
                let Some((nr, _)) = zeile.split_once(" | ") else {
                    continue;
                };
                let Ok(nr) = nr.trim().parse::<u64>() else {
                    continue;
                };
                liste.push(if zeile.contains("Sportverein") {
                    json!({"nr": nr, "vertrag": true, "gruppe": "abos", "vertragsart": "abo",
                           "anbieter": "Sportverein Grünweiß e.V.", "name": "Vereinsmitgliedschaft",
                           "hinweis": "Austritt laut Satzung, oft zum Jahresende.", "sicherheit": 85})
                } else {
                    json!({"nr": nr, "vertrag": false, "grund": "eher kein Vertrag", "sicherheit": 60})
                });
            }
            json!({ "ergebnisse": liste })
        } else {
            json!({"art": "planposten", "vertragsart": null, "anbieter": null, "name": null,
                   "gegenstand": null, "sicherheit": 60})
        };
        Ok(Rohantwort {
            inhalt: format!(
                "<think>\nIch gehe die Zeilen einzeln durch …\n</think>\n\nHier ist das Ergebnis:\n{json}"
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

fn ki_ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    let mut a = ki::ansicht(h, heute)?;
    a.texterkennung = ki::texterkennung::Verfuegbarkeit {
        verfuegbar: true,
        text: "Scans und Fotos werden auf diesem PC mit der Texterkennung von Windows gelesen (Deutsch).".into(),
    };
    Ok(serde_json::to_value(a)?)
}

fn nachspielen(ordner: &std::path::Path, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let h = crate::beispiel::anlegen(&ordner.join("einlesen.hhb"))?;
    let lena: i64 = h.conn.query_row(
        "SELECT id FROM konto WHERE name = 'Girokonto Lena'",
        [],
        |r| r.get(0),
    )?;
    // Ein Modell im eigenen Netz.
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "deepseek-r1:14b"),
        ("ki.vorlage", "lokal"),
        ("ki.adresse", "http://192.168.178.20:11434/v1"),
        ("ki.stapel_gruppen", "3"),
    ] {
        ki::einstellung_setzen(&h, s, w)?;
    }
    // So sieht „KI und Automatik“ vor dem Einlesen aus: kostenlos (automatisch) …
    let automatisch_ansicht = ki_ansicht(&h, heute)?;
    // … und mit Preisen wie bei einem Anbieter mit Kosten (nur fragen).
    for (s, w) in [
        ("ki.preis_eingabe_cent_je_million", "50"),
        ("ki.preis_ausgabe_cent_je_million", "200"),
    ] {
        ki::einstellung_setzen(&h, s, w)?;
    }
    let fragen_ansicht = ki_ansicht(&h, heute)?;
    let auszug = Auszug {
        konto: KontoHinweis::default(),
        von: None,
        bis: heute,
        anfangssaldo: None,
        endsaldo: None,
        waehrung: "EUR".into(),
        umsaetze: AUSZUG
            .iter()
            .map(|(tag, gp, zweck, cent, mandat)| AuszugUmsatz {
                datum: crate::datum::lesen(tag).unwrap_or(heute),
                wertstellung: None,
                betrag: Cent::new(*cent),
                gegenpartei: gp.to_string(),
                verwendungszweck: zweck.to_string(),
                mandatsreferenz: (!mandat.is_empty()).then(|| mandat.to_string()),
                glaeubiger_id: (!mandat.is_empty()).then(|| "DE00ZZZ00000000815".to_string()),
                gegen_iban: None,
                vorgemerkt: false,
            })
            .collect(),
    };
    auszug::buchen(
        &h,
        lena,
        &auszug,
        &Herkunftsangabe {
            art: HerkunftArt::Export,
            bezeichnung: "Kontoauszug Girokonto Lena 11/2026",
            format: "vorschau",
            dokument_id: None,
            datei_hash: None,
        },
    )?;
    // „Nur fragen“: die Aufgabe in „Zu erledigen“.
    let mut aufgabe = Value::Null;
    if nach_einlesen::pruefen(&h, heute)? == Pruefung::Gefragt {
        for a in crate::aufgaben::offene(&h)? {
            if a.art == nach_einlesen::ART {
                aufgabe = serde_json::to_value(crate::erfassen::aufgabe_anzeige(&a, heute))?;
            }
        }
    }
    let fragen_wartend = nach_einlesen::ansicht(&h)?;

    // Jetzt kostenlos (lokal): automatisch – der Lauf startet.
    for (s, w) in [
        ("ki.preis_eingabe_cent_je_million", "0"),
        ("ki.preis_ausgabe_cent_je_million", "0"),
    ] {
        ki::einstellung_setzen(&h, s, w)?;
    }
    let mut ids = Vec::new();
    for k in crate::kategorien::alle(&h)? {
        if let Some(kennung) = k.kennung {
            ids.push((kennung, k.id));
        }
    }
    let mitschrift = Mitschrift::default();
    let lauf = if nach_einlesen::pruefen(&h, heute)? == Pruefung::Starten {
        ki::mit_anbieter(Rc::new(Nachgespielt { ids }), || {
            nach_einlesen::ausfuehren(&Direkt(&h), &mitschrift, heute)
        })?
    } else {
        return Err(crate::Fehler::Ungueltig(
            "Vorschau: Der Lauf nach dem Einlesen startete nicht.".into(),
        ));
    };
    let rueckfragen = ki::rueckfragen::ansicht(&h)?;
    let nachher = nach_einlesen::ansicht(&h)?;

    let mut m = Map::new();
    m.insert(
        "ki_nach_einlesen_lauf".into(),
        json!({
            "staende": mitschrift.0.into_inner(),
            "ende": {
                "titel": lauf.ende.titel,
                "text": format!("{} (Vorschau: nachgespielt, gespeichert wurde nichts.)", lauf.ende.text),
                "ton": lauf.ende.ton,
                "rueckfragen": lauf.ende.rueckfragen,
            },
            "sprung": lauf.sprung,
            "nach_einlesen": nachher,
            "rueckfragen": rueckfragen,
            "aufgabe": aufgabe,
            "fragen_wartend": fragen_wartend,
        }),
    );
    m.insert(
        "szenario_einlesen".into(),
        json!({ "ki_ansicht": automatisch_ansicht }),
    );
    m.insert(
        "szenario_einlesen_fragen".into(),
        json!({ "ki_ansicht": fragen_ansicht }),
    );
    Ok(m)
}
