//! Vorschau-Daten von R3 · Vorschläge aus Buchungen.
//!
//! Für jeden offenen Vorschlag des Beispielhaushalts die vorausgefüllten Formulare (je Antwort
//! „… anlegen …“) und für jede seiner Buchungen die Folgefrage nach dem Zuordnen. Die Vorschau
//! rechnet nichts; sie liest nur diese fertigen Antworten.

use crate::aufgaben;
use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::datum::Tag;
use crate::geld::Cent;
use crate::hintergrund::{Anzeige, Direkt, Fortschritt, Stand};
use crate::ki::{self, Anbieter, Anfrage, Rohantwort};
use crate::vorschlaege::{self, erkennen::FundArt};
use crate::{Ergebnis, Haushalt, kategorien};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    let mut ansichten = Map::new();
    for art in ["vertrag", "planposten", "besitz"] {
        ansichten.insert(
            art.into(),
            serde_json::to_value(vorschlaege::ansicht(h, art, heute)?)?,
        );
    }
    let mut vorlagen = Map::new();
    let mut folgefragen = Map::new();
    for a in aufgaben::offene(h)? {
        if !a.art.starts_with("vorschlaege.") {
            continue;
        }
        for antwort in &a.antworten {
            if let Some(art) = antwort.kennung.strip_prefix("formular:") {
                let vorlage = vorschlaege::vorlage(h, a.id, art, heute)?;
                for b in &vorlage.buchungen {
                    if let Some(f) = vorschlaege::zur_buchung(h, b.umsatz_id)? {
                        folgefragen.insert(b.umsatz_id.to_string(), serde_json::to_value(f)?);
                    }
                }
                vorlagen.insert(format!("{}:{art}", a.id), serde_json::to_value(vorlage)?);
            }
        }
    }
    let (beispiel_ids, beispiel_vorlagen) = beispiele(h, heute)?;
    for (k, v) in beispiel_vorlagen {
        vorlagen.insert(k, v);
    }
    m.insert("vorschlaege_beispiele".into(), beispiel_ids);
    m.insert("vorschlaege_ansichten".into(), Value::Object(ansichten));
    m.insert("vorschlaege_vorlagen".into(), Value::Object(vorlagen));
    m.insert("vorschlaege_folgefragen".into(), Value::Object(folgefragen));
    // Schritt 7 · V: Vorschau-Szenario `&szenario=vorschlaege` (siehe [`szenario`]).
    m.insert("szenario_vorschlaege".into(), szenario(heute)?);
    Ok(m)
}

// ───────────────────── Schritt 7 · V: Szenario „viele Vorschläge“ ─────────────────────

/// (Konto, Tag, Cent, Gegenpartei, Verwendungszweck, Mandat) – alles erfunden.
type Extra = (
    &'static str,
    &'static str,
    i64,
    &'static str,
    &'static str,
    &'static str,
);

/// Was nach dem Einlesen echter Daten gemischt in der Liste stand – nachgestellt mit erfundenen
/// Buchungen: Mieterhöhung, Versicherung, Kredit, Abos (eines über PayPal), ein Verein auf zwei
/// Konten, eine Spende; dazu offensichtlich keine Verträge (PayPal mit wechselnden Beträgen,
/// Kreditkarten-Abrechnung, Baumarkt).
const EXTRA: &[Extra] = &[
    // Miete vor der Erhöhung (danach die Buchungen des Beispielhaushalts mit 1.240,00 €).
    (
        "Gemeinschaftskonto",
        "2026-08-01",
        -112_000,
        "Hausverwaltung Beispiel",
        "Miete 08/2026",
        "",
    ),
    (
        "Gemeinschaftskonto",
        "2026-09-01",
        -112_000,
        "Hausverwaltung Beispiel",
        "Miete 09/2026",
        "",
    ),
    (
        "Girokonto Tom",
        "2025-09-01",
        -6_490,
        "Haftpflichtkasse Beispiel VVaG",
        "Beitrag Privathaftpflicht 2025/26",
        "HK-301",
    ),
    (
        "Girokonto Tom",
        "2026-09-01",
        -6_490,
        "Haftpflichtkasse Beispiel VVaG",
        "Beitrag Privathaftpflicht 2026/27",
        "HK-301",
    ),
    (
        "Girokonto Tom",
        "2026-09-15",
        -28_900,
        "Autobank Beispiel",
        "Darlehen 4711 Rate",
        "AB-4711",
    ),
    (
        "Girokonto Tom",
        "2026-10-15",
        -28_900,
        "Autobank Beispiel",
        "Darlehen 4711 Rate",
        "AB-4711",
    ),
    (
        "Girokonto Tom",
        "2026-11-16",
        -28_900,
        "Autobank Beispiel",
        "Darlehen 4711 Rate",
        "AB-4711",
    ),
    (
        "Girokonto Lena",
        "2026-09-08",
        -1_099,
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "Musikdienst Beispiel Abo",
        "PP-LENA",
    ),
    (
        "Girokonto Lena",
        "2026-10-08",
        -1_099,
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "Musikdienst Beispiel Abo",
        "PP-LENA",
    ),
    (
        "Girokonto Lena",
        "2026-11-09",
        -1_099,
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "Musikdienst Beispiel Abo",
        "PP-LENA",
    ),
    (
        "Girokonto Tom",
        "2026-09-20",
        -1_499,
        "Zeitungsverlag Beispiel",
        "Digitalabo",
        "ZV-77",
    ),
    (
        "Girokonto Tom",
        "2026-10-20",
        -1_499,
        "Zeitungsverlag Beispiel",
        "Digitalabo",
        "ZV-77",
    ),
    (
        "Girokonto Tom",
        "2026-11-20",
        -1_499,
        "Zeitungsverlag Beispiel",
        "Digitalabo",
        "ZV-77",
    ),
    (
        "Girokonto Tom",
        "2026-09-03",
        -1_200,
        "Kanuclub Beispiel e.V.",
        "Mitgliedsbeitrag",
        "",
    ),
    (
        "Girokonto Tom",
        "2026-10-03",
        -1_200,
        "Kanuclub Beispiel e.V.",
        "Mitgliedsbeitrag",
        "",
    ),
    (
        "Girokonto Tom",
        "2026-11-03",
        -1_200,
        "Kanuclub Beispiel e.V.",
        "Mitgliedsbeitrag",
        "",
    ),
    (
        "Girokonto Lena",
        "2026-10-28",
        -1_200,
        "Kanuclub Beispiel e.V.",
        "Mitgliedsbeitrag",
        "",
    ),
    (
        "Girokonto Lena",
        "2026-11-27",
        -1_200,
        "Kanuclub Beispiel e.V.",
        "Mitgliedsbeitrag",
        "",
    ),
    (
        "Girokonto Lena",
        "2026-09-25",
        -1_000,
        "Spendenwerk Beispiel e.V.",
        "Dauerspende",
        "SW-12",
    ),
    (
        "Girokonto Lena",
        "2026-10-25",
        -1_000,
        "Spendenwerk Beispiel e.V.",
        "Dauerspende",
        "SW-12",
    ),
    (
        "Girokonto Lena",
        "2026-11-25",
        -1_000,
        "Spendenwerk Beispiel e.V.",
        "Dauerspende",
        "SW-12",
    ),
    // Offensichtlich kein Vertrag.
    (
        "Girokonto Lena",
        "2026-09-05",
        -3_120,
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "Ihr Einkauf bei Haendler",
        "PP-LENA2",
    ),
    (
        "Girokonto Lena",
        "2026-10-05",
        -2_990,
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "Ihr Einkauf bei Haendler",
        "PP-LENA2",
    ),
    (
        "Girokonto Lena",
        "2026-11-05",
        -3_310,
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "Ihr Einkauf bei Haendler",
        "PP-LENA2",
    ),
    (
        "Girokonto Tom",
        "2026-07-06",
        -38_050,
        "Kartenbank Beispiel",
        "Kreditkartenabrechnung",
        "KB-9",
    ),
    (
        "Girokonto Tom",
        "2026-08-06",
        -39_510,
        "Kartenbank Beispiel",
        "Kreditkartenabrechnung",
        "KB-9",
    ),
    (
        "Girokonto Tom",
        "2026-09-07",
        -37_180,
        "Kartenbank Beispiel",
        "Kreditkartenabrechnung",
        "KB-9",
    ),
    (
        "Girokonto Tom",
        "2026-10-06",
        -36_900,
        "Kartenbank Beispiel",
        "Kreditkartenabrechnung",
        "KB-9",
    ),
    (
        "Girokonto Tom",
        "2026-11-06",
        -40_218,
        "Kartenbank Beispiel",
        "Kreditkartenabrechnung",
        "KB-9",
    ),
    (
        "Gemeinschaftskonto",
        "2026-09-12",
        -6_312,
        "HORNBACH Baumarkt AG",
        "Lastschrift Einkauf",
        "HB-1",
    ),
    (
        "Gemeinschaftskonto",
        "2026-10-12",
        -5_840,
        "HORNBACH Baumarkt AG",
        "Lastschrift Einkauf",
        "HB-1",
    ),
    (
        "Gemeinschaftskonto",
        "2026-11-12",
        -6_100,
        "HORNBACH Baumarkt AG",
        "Lastschrift Einkauf",
        "HB-1",
    ),
];

/// Antwortet wie ein lokales Modell: Denk-Text, ein Satz, dann JSON; beim ersten Auftrag fehlt ein
/// Eintrag (kommt auf die Nachfrage). Rechnet nichts, nennt keine Beträge.
struct Einordner {
    gefragt: RefCell<usize>,
}

fn einordnung_fuer(zeile: &str, erstes_mal: bool) -> Option<Value> {
    let hat = |t: &str| zeile.contains(t);
    Some(if hat("Hausverwaltung") {
        json!({"vertrag": true, "gruppe": "wohnen", "vertragsart": "sonstiges",
               "anbieter": "Hausverwaltung Beispiel", "name": "Mietvertrag",
               "hinweis": "Mietverträge sind meist unbefristet; Mieter kündigen mit drei Monaten Frist zum Monatsende.",
               "sicherheit": "95 %"})
    } else if hat("Stadtwerke") {
        json!({"vertrag": true, "gruppe": "wohnen", "vertragsart": "sonstiges",
               "anbieter": "Stadtwerke", "name": "Stromvertrag",
               "hinweis": "Stromverträge haben oft eine Erstlaufzeit von zwölf Monaten; danach meist mit einem Monat Frist kündbar.",
               "sicherheit": 90})
    } else if hat("Haftpflichtkasse") {
        json!({"vertrag": true, "gruppe": "versicherungen", "vertragsart": "versicherung",
               "anbieter": "Haftpflichtkasse Beispiel VVaG", "name": "Privathaftpflicht",
               "hinweis": "Haftpflichtversicherungen verlängern sich meist um ein Jahr; Kündigung bis drei Monate vor Ablauf.",
               "sicherheit": 0.92})
    } else if hat("Autobank") {
        json!({"vertrag": true, "gruppe": "kredite", "vertragsart": "kredit",
               "anbieter": "Autobank Beispiel", "name": "Autokredit", "hinweis": null, "sicherheit": 90})
    } else if hat("Musikdienst") {
        json!({"vertrag": true, "gruppe": "abos", "vertragsart": "abo",
               "anbieter": "Musikdienst Beispiel", "name": "Musik-Abo",
               "hinweis": "Musik-Abos sind meist monatlich kündbar.", "sicherheit": 85})
    } else if hat("Zeitungsverlag") {
        if erstes_mal {
            return None;
        }
        json!({"vertrag": true, "gruppe": "abos", "vertragsart": "abo",
               "anbieter": "Zeitungsverlag Beispiel", "name": "Digitalabo Zeitung",
               "hinweis": "Zeitungsabos haben oft eine Mindestlaufzeit; danach meist monatlich kündbar.", "sicherheit": 80})
    } else if hat("Kanuclub") {
        json!({"vertrag": true, "gruppe": "abos", "vertragsart": "abo",
               "anbieter": "Kanuclub Beispiel e.V.", "name": "Vereinsmitgliedschaft",
               "hinweis": "Austritt laut Satzung, oft zum Jahresende.", "sicherheit": 75})
    } else if hat("Spendenwerk") {
        json!({"vertrag": false, "grund": "eine regelmäßige Spende, kein Vertrag", "sicherheit": 70})
    } else {
        json!({"vertrag": true, "gruppe": "sonstiges", "sicherheit": 55})
    })
}

impl Anbieter for Einordner {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let erstes_mal = *self.gefragt.borrow() == 0;
        *self.gefragt.borrow_mut() += 1;
        let mut liste = Vec::new();
        for zeile in a.text.lines() {
            let Some((nr, _)) = zeile.split_once(" | ") else {
                continue;
            };
            let Ok(nr) = nr.trim().parse::<u64>() else {
                continue;
            };
            if let Some(mut e) = einordnung_fuer(zeile, erstes_mal) {
                e["nr"] = json!(nr);
                liste.push(e);
            }
        }
        Ok(Rohantwort {
            inhalt: format!(
                "<think>\nIch sehe mir jede Gegenseite an …\n</think>\n\nHier ist meine Einordnung:\n{}",
                json!({ "ergebnisse": liste })
            ),
            token_ein: Some(700),
            token_aus: Some(260),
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

fn vorlagen(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut vorlagen = Map::new();
    for a in aufgaben::offene(h)? {
        if !a.art.starts_with("vorschlaege.") {
            continue;
        }
        for antwort in &a.antworten {
            if let Some(art) = antwort.kennung.strip_prefix("formular:")
                && art != "planposten"
                && art != "besitz"
            {
                vorlagen.insert(
                    format!("{}:{art}", a.id),
                    serde_json::to_value(vorschlaege::vorlage(h, a.id, art, heute)?)?,
                );
            }
        }
    }
    Ok(vorlagen)
}

/// Szenario `&szenario=vorschlaege`: eine Kopie des Beispielhaushalts mit zusätzlichen erfundenen
/// Buchungen und einem (nachgespielten) lokalen Modell. Die Vorschau ersetzt damit „Zu erledigen“
/// und die Vorschläge; „Mit KI einordnen“ spielt den aufgezeichneten Lauf ab.
fn szenario(heute: Tag) -> Ergebnis<Value> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-vorschlaege-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("vorschlaege.hhb"))?;
        let konto = |name: &str| -> Ergebnis<i64> {
            Ok(h.conn
                .query_row("SELECT id FROM konto WHERE name = ?1", [name], |r| r.get(0))?)
        };
        let mut neue = Vec::new();
        for (k, tag, cent, gp, zweck, mandat) in EXTRA {
            let id = buchungen::umsatz_erfassen(
                &h,
                &NeuerUmsatz {
                    konto_id: konto(k)?,
                    datum: crate::datum::lesen(tag).unwrap_or(heute),
                    betrag: Cent::new(*cent),
                    gegenpartei: gp,
                    verwendungszweck: zweck,
                    stufe: Stufe::Gebucht,
                    quelle: "beispiel",
                    kategorie: None,
                },
            )?;
            if !mandat.is_empty() {
                h.conn.execute(
                    "UPDATE umsatz SET mandatsreferenz = ?2 WHERE id = ?1",
                    rusqlite::params![id, mandat],
                )?;
            }
            neue.push(id);
        }
        // Wie nach dem Einlesen: Händlerwissen und Vorschläge.
        kategorien::haendler::anwenden(&h, &neue)?;
        for (s, w) in [
            ("ki.aktiv", "ja"),
            ("ki.modell", "deepseek-r1:14b"),
            ("ki.vorlage", "lokal"),
            ("ki.adresse", "http://192.168.178.20:11434/v1"),
        ] {
            ki::einstellung_setzen(&h, s, w)?;
        }
        vorschlaege::aktualisieren(&h)?;
        let zu_erledigen = crate::erfassen::zu_erledigen(&h, heute)?;
        let vorher = vorschlaege::ansicht(&h, "vertrag", heute)?;
        let vorlagen_vorher = vorlagen(&h, heute)?;
        let mitschrift = Mitschrift::default();
        let anbieter = Rc::new(Einordner {
            gefragt: RefCell::new(0),
        });
        let e = ki::mit_anbieter(anbieter, || {
            ki::vorschlag::einordnen(&Direkt(&h), &mitschrift, heute, None, false)
        })?;
        let nachher = vorschlaege::ansicht(&h, "vertrag", heute)?;
        let vorlagen_nachher = vorlagen(&h, heute)?;
        // Review 3, Befund 18: In diesem Szenario ist die (nachgespielte) KI an – auch auf der Seite
        // „KI und Automatik“, sonst stünden „Mit KI einordnen“ und „Die KI ist aus“ nebeneinander.
        let mut ki_ansicht = ki::ansicht(&h, heute)?;
        ki_ansicht.texterkennung = ki::texterkennung::Verfuegbarkeit {
            verfuegbar: true,
            text: "Scans und Fotos werden auf diesem PC mit der Texterkennung von Windows gelesen (Deutsch).".into(),
        };
        Ok(json!({
            "ki_ansicht": ki_ansicht,
            "zu_erledigen": zu_erledigen,
            "vorschlaege_ansichten": { "vertrag": vorher },
            "vorschlaege_vorlagen": vorlagen_vorher,
            "vorschlaege_ki_lauf": {
                "staende": mitschrift.0.into_inner(),
                "ende": {
                    "titel": ki::vorschlag::EINORDNEN_TITEL,
                    "text": format!("{} (Vorschau: nachgespielt mit vorbereiteten Antworten eines lokalen Modells.)", e.text),
                    "ton": e.ton,
                    "rueckfragen": 0,
                },
                "ansicht": nachher,
                "vorlagen": vorlagen_nachher,
            },
        }))
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

/// Der Beispielhaushalt hat keinen Kauf für Besitz und keinen ungeplanten regelmäßigen Eingang.
/// Damit die Vorschau auch diese Formulare zeigen kann, entstehen zwei erfundene Fälle in einem
/// Schritt, der danach verworfen wird: ein Waschmaschinenkauf und ein Nebenjob.
fn beispiele(h: &Haushalt, heute: Tag) -> Ergebnis<(Value, Map<String, Value>)> {
    let schritt = h.schritt()?;
    let konto = 1;
    let kauf = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: date!(2026 - 11 - 24),
            betrag: Cent::new(-64_900),
            gegenpartei: "Elektro Brandt GmbH",
            verwendungszweck: "Waschmaschine WM 7 Kartenzahlung",
            stufe: Stufe::Gebucht,
            quelle: "beispiel",
            kategorie: None,
        },
    )?;
    let k = kategorien::id_von(h, "haushalt.haushaltswaren")?;
    kategorien::kategorie_setzen(h, kauf, Some(k), false)?;
    for tag in [date!(2026 - 10 - 15), date!(2026 - 11 - 16)] {
        buchungen::umsatz_erfassen(
            h,
            &NeuerUmsatz {
                konto_id: konto,
                datum: tag,
                betrag: Cent::new(45_000),
                gegenpartei: "Bücherei am Markt",
                verwendungszweck: "Honorar Aushilfe",
                stufe: Stufe::Gebucht,
                quelle: "beispiel",
                kategorie: None,
            },
        )?;
    }
    let mut ids = Map::new();
    let mut vorlagen = Map::new();
    for (f, id) in vorschlaege::aktualisieren(h)? {
        let art = match f.art {
            FundArt::Besitz => "besitz",
            FundArt::Planposten => "planposten",
            FundArt::Umbuchung => "umbuchung",
            FundArt::Vertrag => continue,
        };
        ids.insert(art.into(), json!(id));
        vorlagen.insert(
            format!("{id}:{art}"),
            serde_json::to_value(vorschlaege::vorlage(h, id, art, heute)?)?,
        );
    }
    schritt.rollback()?;
    Ok((Value::Object(ids), vorlagen))
}
