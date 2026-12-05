//! Vorschau-Daten von AP5: Monatsblatt, Planposten, Buchungen je Zeile und die Liquiditätsvorschau.

use crate::datum::Tag;
use crate::ki::szenario_frage::{self, BEISPIELE};
use crate::ki::{Anbieter, Anfrage, Rohantwort};
use crate::plan::blatt;
use crate::plan::kalender::Monat;
use crate::plan::leisten::{self, LeistenEingabe};
use crate::plan::{ruecklagen, szenario, ziele};
use crate::prognose;
use crate::{Ergebnis, Haushalt, ki};
use serde_json::{Map, Value, json};
use std::rc::Rc;

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut blaetter = Map::new();
    let mut buchungen = Map::new();
    let mut posten = Map::new();
    // Zwei Monate zurück bis zwei Monate voraus – genug zum Blättern in der Vorschau.
    for n in -2..=2 {
        let monat = Monat::von(heute).plus(n);
        let b = blatt::monatsblatt(h, monat, heute)?;
        for zeile in b.gruppen.iter().flat_map(|g| &g.zeilen) {
            buchungen.insert(
                format!("{}:{}", zeile.posten_id, monat.text()),
                serde_json::to_value(blatt::buchungen(h, zeile.posten_id, monat, heute)?)?,
            );
            posten.insert(
                format!("{}:{}", zeile.posten_id, monat.text()),
                serde_json::to_value(blatt::posten_angaben(h, zeile.posten_id, monat)?)?,
            );
        }
        blaetter.insert(monat.text(), serde_json::to_value(b)?);
    }
    let mut alle = Map::new();
    alle.insert(
        "plan".into(),
        json!({
            "aktuell": Monat::von(heute).text(),
            "blaetter": blaetter,
            "buchungen": buchungen,
            "posten": posten,
        }),
    );
    alle.insert(
        "vorschau_ansicht".into(),
        serde_json::to_value(prognose::ansicht::liquiditaet(h, heute)?)?,
    );
    // P1 · Planen: Rücklagen (mit dem Formular jedes Topfs), Szenarien, „Leisten wir uns das?“, Ziele.
    let ruecklagen_ansicht = ruecklagen::ansicht::ansicht(h, heute)?;
    let mut toepfe = Map::new();
    for zeile in &ruecklagen_ansicht.toepfe {
        toepfe.insert(
            zeile.id.to_string(),
            serde_json::to_value(ruecklagen::ansicht::topf_angaben(h, zeile.id, heute)?)?,
        );
    }
    let szenarien = szenario::ansicht(h, heute)?;
    // Ein Entwurf ohne Änderung: zeigt die echten Zahlen.
    let entwurf = szenario::rechnen(h, &szenario::SzenarioEingabe::default(), heute)?;
    // Das Beispiel für „Leisten wir uns das?“ (wie im Entwurf der Oberfläche).
    let leisten_eingabe = LeistenEingabe {
        was: "Waschmaschine und Trockner".into(),
        betrag: "1.640,00".into(),
        termin: "05.12.2026".into(),
        konto_id: szenarien.leisten.konto_id,
        raten: 12,
    };
    let leisten_ergebnis = leisten::pruefen(h, &leisten_eingabe, heute)?;
    alle.insert(
        "planen".into(),
        json!({
            "ruecklagen": ruecklagen_ansicht,
            "toepfe": toepfe,
            "szenarien": szenarien,
            "szenario_entwurf": entwurf,
            "leisten_eingabe": leisten_eingabe,
            "leisten_ergebnis": leisten_ergebnis,
            "ziele": ziele::ansicht(h, heute)?,
        }),
    );
    // Schritt 8 · P: „Was wäre, wenn …?“ – die Beispielfragen ohne KI (Stichworte) und, unter
    // `&szenario=planki`, mit einer nachgespielten KI (unordentliche Antworten wie ein lokales Modell).
    let mut antworten = Map::new();
    for frage in BEISPIELE {
        antworten.insert(
            frage.into(),
            serde_json::to_value(szenario_frage::fragen(h, heute, frage)?)?,
        );
    }
    alle.insert(
        "szenario_fragen".into(),
        json!({ "hilfe": szenario_frage::hilfe(h)?, "antworten": antworten }),
    );
    alle.insert(
        "szenario_planki".into(),
        json!({ "szenario_fragen": fragen_mit_ki(heute)? }),
    );
    // Review 4: `&szenario=spaet` – ein Engpass nach den 90 Tagen, damit Prognose „Später“ und die
    // Engpass-Karte in Vorschau und Bildvergleich zu sehen sind.
    alle.insert("szenario_spaet".into(), spaeter_engpass(heute)?);
    Ok(alle)
}

/// Kopie des Beispielhaushalts mit einer erfundenen, großen Ausgabe im April 2027 auf dem Gemeinschaftskonto:
/// In den 90 Tagen bleibt alles wie im Beispiel, danach entsteht dort ein Engpass.
fn spaeter_engpass(heute: Tag) -> Ergebnis<Value> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-spaet-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("spaet.hhb"))?;
        let gem: i64 = h.conn.query_row(
            "SELECT id FROM konto WHERE name = 'Gemeinschaftskonto'",
            [],
            |r| r.get(0),
        )?;
        let tag = time::macros::date!(2027 - 04 - 17); // ein Samstag
        crate::plan::posten_anlegen(
            &h,
            &crate::plan::NeuerPlanposten {
                rhythmus: crate::plan::Rhythmus::Einmalig,
                ..crate::plan::NeuerPlanposten::monatlich(
                    "Autoreparatur",
                    gem,
                    crate::plan::Richtung::Ausgabe,
                    crate::Cent::new(100_000),
                    tag.day(),
                    tag,
                )
            },
        )?;
        let ansicht = prognose::ansicht::liquiditaet(&h, heute)?;
        if ansicht.spaeter.is_empty() {
            return Err(crate::Fehler::Ungueltig(
                "Vorschau „spaet“: Es entsteht kein späterer Engpass.".into(),
            ));
        }
        Ok(json!({ "vorschau_ansicht": ansicht }))
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

/// Antwortet wie ein lokales Modell auf die Beispielfragen: Denk-Text, ein Satz, dann JSON im Codeblock.
struct NachgespielteFrage {
    /// (Wort in der Frage, JSON der Antwort)
    antworten: Vec<(&'static str, Value)>,
}

impl Anbieter for NachgespielteFrage {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let frage = a
            .text
            .lines()
            .find(|z| z.contains("FRAGE:"))
            .unwrap_or_default();
        let json = self
            .antworten
            .iter()
            .find(|(wort, _)| frage.contains(wort))
            .map(|(_, j)| j.clone())
            .unwrap_or_else(|| json!({"name": "", "aenderungen": [], "sicherheit": 10}));
        Ok(Rohantwort {
            inhalt: format!(
                "<think>\nDie Frage betrifft den Plan. Ich suche den passenden Posten …\n</think>\n\nHier ist mein Vorschlag:\n```json\n{json}\n```"
            ),
            token_ein: Some(700),
            token_aus: Some(90),
        })
    }
}

/// Die Beispielfragen mit eingeschalteter, nachgespielter KI – in einer Kopie des Beispielhaushalts.
fn fragen_mit_ki(heute: Tag) -> Ergebnis<Value> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-planki-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("planki.hhb"))?;
        for (s, w) in [
            ("ki.aktiv", "ja"),
            ("ki.modell", "deepseek-r1:14b"),
            ("ki.vorlage", "lokal"),
            ("ki.adresse", "http://192.168.178.20:11434/v1"),
        ] {
            ki::einstellung_setzen(&h, s, w)?;
        }
        let posten = |name: &str| -> i64 {
            crate::plan::alle_posten(&h)
                .ok()
                .and_then(|l| l.into_iter().find(|p| p.name == name).map(|p| p.id))
                .unwrap_or(0)
        };
        let konto = |name: &str| -> i64 {
            h.conn
                .query_row("SELECT id FROM konto WHERE name = ?1", [name], |r| r.get(0))
                .unwrap_or(0)
        };
        let anbieter = Rc::new(NachgespielteFrage {
            antworten: vec![
                (
                    "Miete",
                    json!({"name": "Miete steigt im März", "sicherheit": 85, "aenderungen": [
                        {"art": "betrag", "posten": format!("p{}", posten("Miete")), "monat": "2027-03", "mehr": "80 €"}
                    ]}),
                ),
                (
                    "später",
                    json!({"name": "Gehalt kommt später", "sicherheit": 80, "aenderungen": [
                        {"art": "verschieben", "posten": format!("p{}", posten("Gehalt Lena")), "tage": 10}
                    ]}),
                ),
                (
                    "sparen",
                    json!({"name": "Mehr sparen ab Januar", "sicherheit": 75, "aenderungen": [
                        {"art": "sparrate", "konto": format!("k{}", konto("Gemeinschaftskonto")),
                         "ziel": format!("k{}", konto("Tagesgeld")), "monat": "2027-01", "betrag": "100 €"}
                    ]}),
                ),
                (
                    "Reparatur",
                    json!({"name": "Reparatur im Juli", "sicherheit": 70, "aenderungen": [
                        {"art": "einmalig", "konto": format!("k{}", konto("Gemeinschaftskonto")),
                         "datum": "2027-07-01", "betrag": "600 €", "name": "Reparatur"}
                    ]}),
                ),
            ],
        });
        let mut antworten = Map::new();
        for frage in BEISPIELE {
            let a = ki::mit_anbieter(anbieter.clone(), || {
                szenario_frage::fragen(&h, heute, frage)
            })?;
            antworten.insert(frage.into(), serde_json::to_value(a)?);
        }
        Ok(json!({ "hilfe": szenario_frage::hilfe(&h)?, "antworten": antworten }))
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}
