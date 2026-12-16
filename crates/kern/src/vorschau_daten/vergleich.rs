//! Vorschau-Daten von Schritt 10 · V: Vergleich mit Durchschnittshaushalten, Kalender-Datei und
//! „Bons vom Handy“. Alle Texte und Zahlen kommen aus dem Kern; die Vorschau wählt nur aus.
//!
//! Der Beispielhaushalt beginnt erst im Oktober 2026 – für einen Vergleich sind das zu wenige
//! abgeschlossene Monate (das zeigt `vergleich.kurz`, in der Vorschau mit `&vergleich=kurz`).
//! Damit die Vorschau den Vergleich selbst zeigen kann, stammt `vergleich.ansichten` aus der Kopie
//! mit dem erfundenen Jahr davor (`beispiel::vorjahr`, wie `&szenario=vorjahr` der Auswertungen).

use crate::datum::{self, Tag};
use crate::kalender_export::{self, Art, Wunsch};
use crate::ordner::cloud;
use crate::{Ergebnis, Haushalt, vergleich};
use serde_json::{Map, Value, json};
use time::{OffsetDateTime, Time};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    m.insert(
        "vergleich".into(),
        json!({
            "ansichten": mit_vorjahr(heute)?,
            "kurz": vergleich::ansicht(h, heute)?,
        }),
    );
    m.insert("kalender".into(), kalender(h, heute)?);
    m.insert("handy_bons".into(), handy_bons(h, heute)?);
    Ok(m)
}

/// Die Ansicht je Haushaltsgröße („0“ = noch nicht angegeben) aus der Kopie mit Vorjahr.
fn mit_vorjahr(heute: Tag) -> Ergebnis<Value> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-vergleich-{}-{}",
        std::process::id(),
        OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("vorjahr.hhb"))?;
        crate::beispiel::vorjahr::ergaenzen(&h)?;
        let mut je_groesse = Map::new();
        for (wert, _) in vergleich::GROESSEN {
            let schritt = h.schritt()?;
            vergleich::haushaltsgroesse_setzen(&h, wert)?;
            je_groesse.insert(
                (*wert).into(),
                serde_json::to_value(vergleich::ansicht(&h, heute)?)?,
            );
            schritt.rollback()?;
        }
        Ok(Value::Object(je_groesse))
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

/// Dialog „Als Kalender-Datei …“: Vorbelegung, die Termine der nächsten fünf Jahre (die Vorschau
/// wählt daraus nach Zeitraum und Art aus) und die fertige Datei mit und ohne Beträge.
fn kalender(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    let ansicht = kalender_export::ansicht(h, heute)?;
    let jetzt = OffsetDateTime::new_utc(heute, Time::from_hms(8, 50, 0).expect("Uhrzeit"));
    let weit = crate::plan::kalender::Monat::von(heute).plus(60).letzter();
    let termine: Vec<Value> = kalender_export::termine(h, heute, weit, &Art::ALLE)?
        .iter()
        .map(|t| {
            json!({
                "art": t.art.kennung(),
                "iso": datum::iso(t.tag),
                "tag": datum::anzeigen(t.tag),
                "titel": t.zeile(false),
                "titel_ohne": t.zeile(true),
            })
        })
        .collect();
    let ohne = Wunsch {
        ohne_betraege: true,
        ..ansicht.wunsch.clone()
    };
    Ok(json!({
        "datei": kalender_export::exportieren(h, heute, &ansicht.wunsch, jetzt)?,
        "datei_ohne": kalender_export::exportieren(h, heute, &ohne, jetzt)?,
        "ansicht": ansicht,
        "termine": termine,
    }))
}

/// „Bons vom Handy“: die erfundenen Cloud-Ordner des Beispiels und je Ordner der Zustand nach
/// dem Einrichten (in einem Schritt, der verworfen wird).
fn handy_bons(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    let u = cloud::Beispiel;
    let jetzt = OffsetDateTime::new_utc(heute, Time::from_hms(8, 50, 0).expect("Uhrzeit"));
    let gefunden = cloud::erkennen(&u);
    let mut danach = Map::new();
    for c in &gefunden {
        let schritt = h.schritt()?;
        let ziel = cloud::ziel_vorbereiten(&u, &c.kennung)?;
        let meldung = cloud::uebernehmen(h, &ziel, jetzt)?;
        // Nach dem Einrichten gibt es den Ordner.
        let mut nachher = gefunden.clone();
        for n in nachher.iter_mut().filter(|n| n.kennung == c.kennung) {
            n.vorhanden = true;
        }
        danach.insert(
            c.kennung.clone(),
            json!({ "meldung": meldung, "ansicht": cloud::ansicht(h, nachher)?, "pfad": ziel.pfad }),
        );
        schritt.rollback()?;
    }
    Ok(json!({
        "ansicht": cloud::ansicht(h, gefunden)?,
        "ohne": cloud::ansicht(h, Vec::new())?,
        "danach": danach,
    }))
}
