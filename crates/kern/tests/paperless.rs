//! S4 · Paperless-ngx: Abholen gegen ein simuliertes Paperless auf diesem Rechner, E-Rechnungen.
//! Alle Dokumente, Namen, Beträge und IBANs sind erfunden.

mod gemeinsam;
mod s4_hilfen;

use kern::paperless::{self, erechnung_lesen};
use kern::{Cent, Haushalt, aufgaben, eingang, einstellungen};
use rusqlite::Connection;
use s4_hilfen::{Anfrage, Antwort, Gegenstelle, tote_adresse};
use serde_json::json;
use std::sync::{Arc, Mutex};
use time::format_description::well_known::Rfc3339;
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};

const AUSGEDACHT: &str = "ausgedachtes-kennzeichen-nur-fuer-den-test";
const EIN: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);

#[derive(Clone)]
struct SimDok {
    id: i64,
    titel: String,
    added: String,
    modified: String,
    inhalt: Vec<u8>,
    text: String,
    typ: Option<i64>,
    name: Option<String>,
}

fn dok(id: i64, titel: &str, added: &str, inhalt: &[u8]) -> SimDok {
    SimDok {
        id,
        titel: titel.into(),
        added: added.into(),
        modified: added.into(),
        inhalt: inhalt.to_vec(),
        text: format!("Text aus Paperless zu {titel}"),
        typ: None,
        name: Some(format!("{}.txt", titel.to_lowercase().replace(' ', "-"))),
    }
}

#[derive(Default)]
struct Sim {
    doks: Vec<SimDok>,
    typen: Vec<(i64, &'static str)>,
    /// Paperless meldet eine Störung.
    gestoert: bool,
}

/// Uhrzeit in der Ortszeit dieses Rechners – so zeigt das Programm Zeiten an.
fn uhr(t: OffsetDateTime) -> String {
    let lokal = time::UtcOffset::current_local_offset()
        .map(|o| t.to_offset(o))
        .unwrap_or(t);
    format!("{:02}:{:02}", lokal.hour(), lokal.minute())
}

fn zeit(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).unwrap()
}

/// Ein simuliertes Paperless-ngx: Liste mit Filtern und Seiten, Download, Dokumenttypen.
fn simuliertes_paperless(sim: Arc<Mutex<Sim>>) -> Gegenstelle {
    Gegenstelle::starten(move |a: &Anfrage| {
        let sim = sim.lock().unwrap();
        if a.art != "GET" {
            return Antwort::fehler(405);
        }
        if a.kopfzeile("authorization") != Some(&format!("Token {AUSGEDACHT}")) {
            return Antwort::fehler(401);
        }
        if sim.gestoert {
            return Antwort::fehler(503);
        }
        if a.pfad == "/api/document_types/" {
            return Antwort::json(json!({
                "count": sim.typen.len(), "next": null,
                "results": sim.typen.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>(),
            }));
        }
        if a.pfad == "/api/documents/" {
            let nach = a.angabe("added__gt").map(zeit);
            let ab = a.angabe("modified__gte").map(zeit);
            let mut treffer: Vec<&SimDok> = sim
                .doks
                .iter()
                .filter(|d| nach.is_none_or(|n| zeit(&d.added) > n))
                .filter(|d| ab.is_none_or(|n| zeit(&d.modified) >= n))
                .collect();
            treffer.sort_by_key(|d| (zeit(&d.modified), d.id));
            let je: usize = a
                .angabe("page_size")
                .and_then(|s| s.parse().ok())
                .unwrap_or(25);
            let seite: usize = a.angabe("page").and_then(|s| s.parse().ok()).unwrap_or(1);
            let von = (seite - 1) * je;
            let weiter = treffer.len() > von + je;
            return Antwort::json(json!({
                "count": treffer.len(),
                "next": if weiter { json!(format!("http://woanders.example/api/documents/?page={}", seite + 1)) } else { json!(null) },
                "results": treffer.iter().skip(von).take(je).map(|d| json!({
                    "id": d.id, "title": d.titel, "content": d.text, "document_type": d.typ,
                    "added": d.added, "modified": d.modified, "created": d.added,
                    "original_file_name": d.name, "archived_file_name": null, "tags": [],
                })).collect::<Vec<_>>(),
            }));
        }
        if let Some(rest) = a.pfad.strip_prefix("/api/documents/")
            && let Some(id) = rest.strip_suffix("/download/")
            && let Some(d) = sim.doks.iter().find(|d| d.id.to_string() == id)
        {
            return Antwort::datei(&d.inhalt);
        }
        Antwort::fehler(404)
    })
}

struct Aufbau {
    t: gemeinsam::Test,
    sim: Arc<Mutex<Sim>>,
    server: Gegenstelle,
}

/// Haushalt mit eingeschaltetem Paperless (seit 30.11.2026, 10:00 UTC) und simuliertem Server.
fn aufbau(doks: Vec<SimDok>) -> Aufbau {
    let t = gemeinsam::haushalt();
    let sim = Arc::new(Mutex::new(Sim {
        doks,
        typen: vec![(1, "Rechnung"), (2, "Spendenquittung")],
        gestoert: false,
    }));
    let server = simuliertes_paperless(sim.clone());
    paperless::einstellung_setzen(&t.h, "paperless.adresse", &server.adresse, EIN).unwrap();
    paperless::einstellung_setzen(&t.h, "paperless.token", AUSGEDACHT, EIN).unwrap();
    paperless::einstellung_setzen(&t.h, "paperless.aktiv", "ja", EIN).unwrap();
    Aufbau { t, sim, server }
}

fn db(h: &Haushalt) -> Connection {
    let verbindung = Connection::open(h.speicherort()).unwrap();
    verbindung
        .pragma_update(None, "key", "erfunden-123")
        .unwrap();
    verbindung
}

/// (Dateiname, Quelle, Art, Text) aller Dokumente im Eingang, in der Reihenfolge der Aufnahme.
fn dokumente(h: &Haushalt) -> Vec<(String, String, String, String)> {
    let d = db(h);
    let mut stmt = d
        .prepare("SELECT dateiname, quelle, art, COALESCE(text, '') FROM dokument ORDER BY id")
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn holen(a: &Aufbau, jetzt: OffsetDateTime) -> paperless::Abholbericht {
    paperless::jetzt_abholen(&a.t.h, jetzt, true)
        .unwrap()
        .expect("eingeschaltet")
}

// ── Abholen ──────────────────────────────────────────────────────────────────

#[test]
fn nur_was_nach_dem_einschalten_dazukam_wird_abgeholt() {
    let a = aufbau(vec![
        dok(1, "Alter Brief", "2026-11-29T18:00:00+01:00", b"alt"),
        // Genau der Zeitpunkt des Einschaltens zählt noch nicht (10:00 UTC = 11:00 +01:00).
        dok(2, "Grenzfall", "2026-11-30T11:00:00+01:00", b"grenze"),
        dok(3, "Neue Rechnung", "2026-11-30T11:00:01+01:00", b"neu eins"),
        dok(
            4,
            "Neuer Bescheid",
            "2026-11-30T12:30:00.250000+01:00",
            b"neu zwei",
        ),
    ]);
    let bericht = holen(&a, EIN + Duration::hours(5));
    assert_eq!(bericht.neu, 2);
    assert_eq!(bericht.text, "2 Dokumente aus Paperless abgeholt.");
    let da = dokumente(&a.t.h);
    assert_eq!(
        da.iter().map(|d| d.0.as_str()).collect::<Vec<_>>(),
        ["neue-rechnung.txt", "neuer-bescheid.txt"]
    );
    // Quelle und Text kommen aus Paperless; ohne Zuordnung keine Art.
    assert!(da.iter().all(|d| d.1 == "paperless"));
    assert_eq!(da[0].3, "Text aus Paperless zu Neue Rechnung");
    assert_eq!(da[0].2, "unbekannt");

    // Paperless wurde nur gelesen – und nur mit dem Token.
    let anfragen = a.server.anfragen();
    assert!(!anfragen.is_empty());
    assert!(anfragen.iter().all(|x| x.art == "GET"));
    assert!(
        anfragen
            .iter()
            .all(|x| x.kopfzeile("authorization") == Some(&format!("Token {AUSGEDACHT}")))
    );
    // Abgefragt wird ab dem Einschalten; geladen wird das Original.
    let liste = anfragen
        .iter()
        .find(|x| x.pfad == "/api/documents/")
        .unwrap();
    assert_eq!(liste.angabe("added__gt"), Some("2026-11-30T10:00:00Z"));
    let geladen: Vec<_> = anfragen
        .iter()
        .filter(|x| x.pfad.ends_with("/download/"))
        .collect();
    assert_eq!(geladen.len(), 2);
    assert!(geladen.iter().all(|x| x.angabe("original") == Some("true")));
}

#[test]
fn selbst_wenn_paperless_den_filter_nicht_beachtet_kommt_nichts_altes() {
    let t = gemeinsam::haushalt();
    // Dieses „Paperless“ liefert immer alles.
    let server = Gegenstelle::starten(|a: &Anfrage| {
        if a.pfad == "/api/documents/" {
            Antwort::json(json!({"count": 1, "next": null, "results": [{
                "id": 9, "title": "Uralt", "content": "", "document_type": null,
                "added": "2020-01-01T10:00:00Z", "modified": "2026-11-30T12:00:00Z",
                "original_file_name": "uralt.txt",
            }]}))
        } else if a.pfad.ends_with("/download/") {
            Antwort::datei(b"uralt")
        } else {
            Antwort::json(json!({"count": 0, "next": null, "results": []}))
        }
    });
    paperless::einstellung_setzen(&t.h, "paperless.adresse", &server.adresse, EIN).unwrap();
    paperless::einstellung_setzen(&t.h, "paperless.token", AUSGEDACHT, EIN).unwrap();
    paperless::einstellung_setzen(&t.h, "paperless.aktiv", "ja", EIN).unwrap();
    let bericht = paperless::jetzt_abholen(&t.h, EIN + Duration::hours(1), true)
        .unwrap()
        .unwrap();
    assert_eq!(bericht.neu, 0);
    assert!(dokumente(&t.h).is_empty());
    assert!(
        !server
            .anfragen()
            .iter()
            .any(|x| x.pfad.ends_with("/download/"))
    );
}

#[test]
fn viele_dokumente_kommen_seitenweise_und_in_mehreren_durchgaengen() {
    let doks: Vec<SimDok> = (1..=53)
        .map(|i| {
            dok(
                i,
                &format!("Beleg {i}"),
                &format!("2026-11-30T12:{:02}:00+01:00", i),
                format!("Inhalt {i}").as_bytes(),
            )
        })
        .collect();
    let a = aufbau(doks);
    let jetzt = EIN + Duration::hours(6);
    let erster = holen(&a, jetzt);
    assert_eq!((erster.neu, erster.mehr), (20, true));
    let zweiter = holen(&a, jetzt);
    assert_eq!((zweiter.neu, zweiter.mehr), (20, true));
    let dritter = holen(&a, jetzt);
    assert_eq!((dritter.neu, dritter.mehr), (13, false));
    let vierter = holen(&a, jetzt);
    assert_eq!(vierter.neu, 0);
    assert_eq!(vierter.text, "Nichts Neues in Paperless.");
    assert_eq!(dokumente(&a.t.h).len(), 53);
    // Jedes Dokument wurde genau einmal geladen.
    let geladen = a
        .server
        .anfragen()
        .iter()
        .filter(|x| x.pfad.ends_with("/download/"))
        .count();
    assert_eq!(geladen, 53);
    assert_eq!(
        paperless::ansicht(&a.t.h, jetzt).unwrap().zusammenfassung,
        "53 Dokumente abgeholt."
    );
}

#[test]
fn viele_dokumente_mit_derselben_aenderungszeit_gehen_nicht_verloren() {
    // Mehr als eine Seite mit exakt gleicher Änderungszeit (Sammeländerung in Paperless).
    let doks: Vec<SimDok> = (1..=30)
        .map(|i| {
            dok(
                i,
                &format!("Sammel {i}"),
                "2026-11-30T12:30:00+01:00",
                format!("Sammel {i}").as_bytes(),
            )
        })
        .collect();
    let a = aufbau(doks);
    let jetzt = EIN + Duration::hours(6);
    assert_eq!(holen(&a, jetzt).neu, 20);
    assert_eq!(holen(&a, jetzt).neu, 10);
    assert_eq!(holen(&a, jetzt).neu, 0);
    assert_eq!(dokumente(&a.t.h).len(), 30);
}

#[test]
fn dieselbe_fassung_nie_zweimal_neue_fassung_erneut() {
    let a = aufbau(vec![dok(
        7,
        "Stromrechnung",
        "2026-11-30T12:00:00+01:00",
        b"erste Fassung",
    )]);
    let jetzt = EIN + Duration::hours(3);
    assert_eq!(holen(&a, jetzt).neu, 1);
    // Noch einmal nachsehen: nichts wird erneut geladen.
    a.server.anfragen_vergessen();
    assert_eq!(holen(&a, jetzt + Duration::minutes(15)).neu, 0);
    assert!(
        !a.server
            .anfragen()
            .iter()
            .any(|x| x.pfad.ends_with("/download/"))
    );

    // In Paperless ändert jemand nur den Titel: neue Änderungszeit, dieselbe Datei.
    {
        let mut sim = a.sim.lock().unwrap();
        sim.doks[0].titel = "Stromrechnung November".into();
        sim.doks[0].modified = "2026-11-30T13:00:00+01:00".into();
    }
    assert_eq!(holen(&a, jetzt + Duration::minutes(30)).neu, 0);
    assert_eq!(dokumente(&a.t.h).len(), 1);

    // Die Datei selbst wird ersetzt: neue Fassung, kommt erneut in den Eingang.
    {
        let mut sim = a.sim.lock().unwrap();
        sim.doks[0].inhalt = b"zweite Fassung".to_vec();
        sim.doks[0].modified = "2026-11-30T14:00:00+01:00".into();
    }
    assert_eq!(holen(&a, jetzt + Duration::minutes(45)).neu, 1);
    assert_eq!(dokumente(&a.t.h).len(), 2);
    assert_eq!(holen(&a, jetzt + Duration::minutes(60)).neu, 0);

    let ansicht = paperless::ansicht(&a.t.h, jetzt + Duration::minutes(60)).unwrap();
    let ergebnisse: Vec<&str> = ansicht.letzte.iter().map(|z| z.ergebnis.as_str()).collect();
    assert_eq!(
        ergebnisse,
        [
            "neue Fassung in den Eingang aufgenommen",
            "nur Angaben geändert, Datei unverändert",
            "in den Eingang aufgenommen"
        ]
    );
    assert_eq!(ansicht.zusammenfassung, "2 Dokumente abgeholt.");
}

#[test]
fn was_schon_von_hand_im_eingang_liegt_kommt_nicht_doppelt() {
    let a = aufbau(vec![dok(
        3,
        "Quittung",
        "2026-11-30T12:00:00+01:00",
        b"dieselbe Datei",
    )]);
    eingang::aufnehmen(&a.t.h, b"dieselbe Datei", "quittung-von-hand.txt").unwrap();
    let bericht = holen(&a, EIN + Duration::hours(3));
    assert_eq!(bericht.neu, 0);
    assert_eq!(
        bericht.text,
        "Nichts Neues: 1 Dokument aus Paperless war schon im Eingang."
    );
    let da = dokumente(&a.t.h);
    assert_eq!(da.len(), 1);
    assert_eq!(da[0].1, "datei");
}

#[test]
fn art_nur_bei_zuordnung_des_dokumenttyps() {
    let mut spende = dok(1, "Spende Tierheim", "2026-11-30T12:00:00+01:00", b"spende");
    spende.typ = Some(2);
    let mut rechnung = dok(2, "Rechnung Maler", "2026-11-30T12:05:00+01:00", b"maler");
    rechnung.typ = Some(1);
    let a = aufbau(vec![spende, rechnung]);
    // Die Probe holt die Dokumenttypen; danach lässt sich zuordnen.
    let probe = paperless::pruefen(&paperless::pruef_auftrag(&a.t.h).unwrap());
    assert!(probe.in_ordnung, "{}", probe.text);
    assert_eq!(
        probe.text,
        "Verbindung steht. Dieser Benutzer sieht 2 Dokumente in Paperless. Paperless kennt 2 Dokumenttypen."
    );
    paperless::pruefung_eintragen(&a.t.h, &probe, EIN).unwrap();
    let ansicht = paperless::ansicht(&a.t.h, EIN).unwrap();
    assert_eq!(
        ansicht
            .typen
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        ["Rechnung", "Spendenquittung"]
    );
    assert!(ansicht.arten.iter().any(|x| x.kennung == "steuer"));
    paperless::typ_zuordnen(&a.t.h, 2, "steuer").unwrap();
    assert!(paperless::typ_zuordnen(&a.t.h, 2, "gibt-es-nicht").is_err());
    assert!(paperless::typ_zuordnen(&a.t.h, 99, "steuer").is_err());

    holen(&a, EIN + Duration::hours(3));
    let da = dokumente(&a.t.h);
    assert_eq!(da[0].0, "spende-tierheim.txt");
    assert_eq!(da[0].2, "steuer");
    // Typ „Rechnung“ ist nicht zugeordnet: keine Art mitgegeben.
    assert_eq!(da[1].2, "unbekannt");
    // Die Zuordnung bleibt, auch wenn Paperless die Typen erneut meldet.
    let ansicht = paperless::ansicht(&a.t.h, EIN).unwrap();
    assert_eq!(ansicht.typen[1].art, "steuer");
}

#[test]
fn abstand_wird_eingehalten_und_ist_einstellbar() {
    let a = aufbau(vec![]);
    let h = &a.t.h;
    assert!(paperless::auftrag(h, EIN, false).unwrap().is_some());
    paperless::jetzt_abholen(h, EIN, false).unwrap().unwrap();
    // Standard 15 Minuten: vorher nichts, zur vollen Viertelstunde wieder.
    assert!(
        paperless::auftrag(h, EIN + Duration::minutes(14), false)
            .unwrap()
            .is_none()
    );
    assert!(
        paperless::auftrag(h, EIN + Duration::minutes(15), false)
            .unwrap()
            .is_some()
    );
    // „Jetzt nachsehen“ geht immer.
    assert!(
        paperless::auftrag(h, EIN + Duration::minutes(1), true)
            .unwrap()
            .is_some()
    );
    paperless::einstellung_setzen(h, "paperless.abstand_minuten", "5", EIN).unwrap();
    assert!(
        paperless::auftrag(h, EIN + Duration::minutes(5), false)
            .unwrap()
            .is_some()
    );
    assert!(paperless::einstellung_setzen(h, "paperless.abstand_minuten", "0", EIN).is_err());
    assert!(paperless::einstellung_setzen(h, "paperless.abstand_minuten", "viel", EIN).is_err());
    // Ausgeschaltet: kein Auftrag.
    paperless::einstellung_setzen(h, "paperless.aktiv", "nein", EIN).unwrap();
    assert!(
        paperless::auftrag(h, EIN + Duration::hours(2), true)
            .unwrap()
            .is_none()
    );
}

#[test]
fn standard_ist_aus_und_ohne_angaben_geht_nichts_hinaus() {
    let t = gemeinsam::haushalt();
    let ansicht = paperless::ansicht(&t.h, EIN).unwrap();
    assert!(!ansicht.aktiv);
    assert_eq!(ansicht.zustand, "aus");
    assert_eq!(ansicht.abstand_minuten, "15");
    assert_eq!(ansicht.melden_nach_tagen, "3");
    assert!(paperless::auftrag(&t.h, EIN, true).unwrap().is_none());
    // Eingeschaltet, aber ohne Adresse und Token: kein Auftrag, klarer Hinweis.
    paperless::einstellung_setzen(&t.h, "paperless.aktiv", "ja", EIN).unwrap();
    assert!(paperless::auftrag(&t.h, EIN, true).unwrap().is_none());
    let ansicht = paperless::ansicht(&t.h, EIN).unwrap();
    assert_eq!(ansicht.zustand, "Angaben fehlen");
    assert_eq!(ansicht.stand, "Es fehlt noch die Adresse von Paperless.");
    assert!(paperless::pruef_auftrag(&t.h).is_err());
}

#[test]
fn adresse_nur_verschluesselt_oder_im_heimnetz_mit_hinweis() {
    let t = gemeinsam::haushalt();
    let setzen = |wert: &str| paperless::einstellung_setzen(&t.h, "paperless.adresse", wert, EIN);
    assert!(setzen("http://paperless.beispiel.example").is_err());
    setzen("https://paperless.beispiel.example/").unwrap();
    let ansicht = paperless::ansicht(&t.h, EIN).unwrap();
    assert_eq!(ansicht.adresse, "https://paperless.beispiel.example");
    assert_eq!(ansicht.hinweis_adresse, None);
    setzen("http://192.168.178.20:8000").unwrap();
    let hinweis = paperless::ansicht(&t.h, EIN)
        .unwrap()
        .hinweis_adresse
        .unwrap();
    assert!(hinweis.contains("nicht verschlüsselt"));
}

#[test]
fn token_steht_in_keiner_ansicht_und_keinem_protokoll() {
    let a = aufbau(vec![dok(1, "Brief", "2026-11-30T12:00:00+01:00", b"brief")]);
    holen(&a, EIN + Duration::hours(3));
    let ansicht = paperless::ansicht(&a.t.h, EIN + Duration::hours(3)).unwrap();
    assert!(ansicht.token_eingetragen);
    assert!(
        !serde_json::to_string(&ansicht)
            .unwrap()
            .contains(AUSGEDACHT)
    );
    let uebersicht = serde_json::to_string(&einstellungen::uebersicht(&a.t.h).unwrap()).unwrap();
    assert!(!uebersicht.contains(AUSGEDACHT));
    let protokoll: String = db(&a.t.h)
        .prepare("SELECT inhalt FROM protokoll")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(!protokoll.contains(AUSGEDACHT));
    assert!(protokoll.contains("1 Dokument aus Paperless abgeholt"));
}

#[test]
fn auf_anderem_weg_eingeschaltet_gilt_der_erste_versuch_als_beginn() {
    let a = aufbau(vec![dok(
        1,
        "Vorher",
        "2026-11-30T12:00:00+01:00",
        b"vorher",
    )]);
    let h = &a.t.h;
    paperless::einstellung_setzen(h, "paperless.aktiv", "nein", EIN).unwrap();
    // Über die allgemeinen Einstellungen eingeschaltet – ohne gemerkten Zeitpunkt.
    db(h).execute("DELETE FROM paperless_stand", []).unwrap();
    einstellungen::setzen(h, "paperless.aktiv", "ja").unwrap();
    let beginn = datetime!(2026-12-01 09:00 UTC);
    assert_eq!(
        paperless::jetzt_abholen(h, beginn, false)
            .unwrap()
            .unwrap()
            .neu,
        0
    );
    a.sim
        .lock()
        .unwrap()
        .doks
        .push(dok(2, "Nachher", "2026-12-01T11:00:00+01:00", b"nachher"));
    assert_eq!(holen(&a, beginn + Duration::hours(2)).neu, 1);
    assert_eq!(dokumente(h).len(), 1);
}

// ── Ohne Netz ────────────────────────────────────────────────────────────────

#[test]
fn ohne_netz_kein_fehler_stand_ehrlich_aufgabe_erst_nach_drei_tagen() {
    let a = aufbau(vec![dok(1, "Brief", "2026-11-30T12:00:00+01:00", b"brief")]);
    let h = &a.t.h;
    // Erst klappt es.
    assert_eq!(holen(&a, datetime!(2026-11-30 12:00 UTC)).neu, 1);
    let ansicht = paperless::ansicht(h, datetime!(2026-11-30 12:01 UTC)).unwrap();
    assert_eq!(ansicht.zustand, "verbunden");
    assert_eq!(
        ansicht.stand,
        format!(
            "Zuletzt erreicht am 30.11.2026 um {}. Nächster Versuch gegen {}.",
            uhr(datetime!(2026-11-30 12:00 UTC)),
            uhr(datetime!(2026-11-30 12:15 UTC))
        )
    );

    // Dann ist Paperless weg (der PC dort ist aus).
    paperless::einstellung_setzen(h, "paperless.adresse", &tote_adresse(), EIN).unwrap();
    // Die Adresse zu ändern beginnt neu; für diesen Test zählt nur der Stand danach.
    let weg = datetime!(2026-12-01 09:00 UTC);
    let bericht = paperless::jetzt_abholen(h, weg, true).unwrap().unwrap();
    assert_eq!(bericht.neu, 0);
    assert_eq!(
        bericht.text,
        "Paperless ist gerade nicht erreichbar. Was inzwischen dazukommt, wird später nachgeholt."
    );
    let ansicht = paperless::ansicht(h, weg + Duration::minutes(1)).unwrap();
    assert_eq!(ansicht.zustand, "nicht erreichbar");
    assert_eq!(ansicht.ton, "neutral");
    assert!(
        ansicht.stand.contains(&format!(
            "Nächster Versuch gegen {}.",
            uhr(weg + Duration::minutes(15))
        )),
        "{}",
        ansicht.stand
    );
    let offen = |h: &Haushalt| -> Vec<aufgaben::Aufgabe> {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .filter(|x| x.art.starts_with("paperless."))
            .collect()
    };
    assert!(offen(h).is_empty());

    // Zwei Tage später: immer noch keine Aufgabe (Einschalten am 30.11., Standard 3 Tage).
    paperless::jetzt_abholen(h, datetime!(2026-12-02 12:00 UTC), true).unwrap();
    paperless::aufgaben_aktualisieren(h, date!(2026 - 12 - 02)).unwrap();
    assert!(offen(h).is_empty());
    // Am dritten Tag (Stichtag eingeschlossen) erscheint sie – genau einmal.
    paperless::aufgaben_aktualisieren(h, date!(2026 - 12 - 03)).unwrap();
    paperless::aufgaben_aktualisieren(h, date!(2026 - 12 - 04)).unwrap();
    let aufgabe = offen(h);
    assert_eq!(aufgabe.len(), 1);
    assert_eq!(aufgabe[0].titel, "Paperless wurde noch nie erreicht");
    assert!(
        aufgabe[0]
            .text
            .starts_with("Paperless ist gerade nicht erreichbar.")
    );
    assert!(!aufgabe[0].wichtig);
    let ansicht = paperless::ansicht(h, datetime!(2026-12-04 10:00 UTC)).unwrap();
    assert_eq!(ansicht.ton, "achtung");

    // Paperless ist wieder da: Aufgabe verschwindet von selbst, das Verpasste wird nachgeholt.
    a.sim.lock().unwrap().doks.push(dok(
        2,
        "Während der Pause",
        "2026-12-02T10:00:00+01:00",
        b"pause",
    ));
    paperless::einstellung_setzen(
        h,
        "paperless.adresse",
        &a.server.adresse,
        datetime!(2026-12-04 11:00 UTC),
    )
    .unwrap();
    assert!(offen(h).is_empty());
}

#[test]
fn nachholen_nach_einer_pause_und_frist_ab_der_letzten_verbindung() {
    let a = aufbau(vec![]);
    let h = &a.t.h;
    holen(&a, datetime!(2026-11-30 12:00 UTC));
    // Paperless meldet tagelang eine Störung; in der Zeit kommt dort ein Dokument dazu.
    {
        let mut sim = a.sim.lock().unwrap();
        sim.gestoert = true;
        sim.doks
            .push(dok(5, "Brief vom Amt", "2026-12-01T10:00:00+01:00", b"amt"));
    }
    let bericht = holen(&a, datetime!(2026-12-01 12:00 UTC));
    assert!(
        bericht
            .text
            .starts_with("Paperless hat eine Störung gemeldet (Fehler 503).")
    );
    paperless::aufgaben_aktualisieren(h, date!(2026 - 12 - 02)).unwrap();
    let offen = || -> Vec<aufgaben::Aufgabe> {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .filter(|x| x.art == "paperless.nicht_erreichbar")
            .collect()
    };
    assert!(offen().is_empty());
    holen(&a, datetime!(2026-12-03 12:00 UTC));
    let aufgabe = offen();
    assert_eq!(aufgabe.len(), 1);
    assert_eq!(
        aufgabe[0].titel,
        "Paperless ist seit dem 30.11.2026 nicht erreichbar"
    );
    // Die Frist ist einstellbar: bei 5 Tagen ist es noch zu früh.
    let spaeter = datetime!(2026-12-03 12:05 UTC);
    paperless::einstellung_setzen(h, "paperless.melden_nach_tagen", "5", spaeter).unwrap();
    assert!(offen().is_empty());
    // Zurück auf 3 Tage: Die Aufgabe ist wieder da (sie war von selbst verschwunden, nicht erledigt).
    paperless::einstellung_setzen(h, "paperless.melden_nach_tagen", "3", spaeter).unwrap();
    assert_eq!(offen().len(), 1);

    // Wieder erreichbar: nachholen, Aufgabe weg.
    a.sim.lock().unwrap().gestoert = false;
    let bericht = holen(&a, datetime!(2026-12-04 08:00 UTC));
    assert_eq!(bericht.neu, 1);
    assert!(offen().is_empty());
    assert_eq!(dokumente(h)[0].0, "brief-vom-amt.txt");
}

#[test]
fn aufgabe_laesst_sich_mit_einem_klick_durch_ausschalten_beantworten() {
    let a = aufbau(vec![]);
    let h = &a.t.h;
    a.sim.lock().unwrap().gestoert = true;
    holen(&a, datetime!(2026-12-03 12:00 UTC));
    let aufgabe = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|x| x.art == "paperless.nicht_erreichbar")
        .unwrap();
    assert_eq!(aufgabe.antworten[0].text, "Abholen ausschalten");
    aufgaben::beantworten(
        h,
        aufgabe.id,
        Some("ausschalten"),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    assert!(!paperless::ansicht(h, EIN).unwrap().aktiv);
    assert!(
        paperless::auftrag(h, datetime!(2026-12-05 12:00 UTC), true)
            .unwrap()
            .is_none()
    );
}

#[test]
fn falsches_token_wird_verstaendlich_erklaert() {
    let a = aufbau(vec![]);
    paperless::einstellung_setzen(&a.t.h, "paperless.token", "anderes-kennzeichen", EIN).unwrap();
    let probe = paperless::pruefen(&paperless::pruef_auftrag(&a.t.h).unwrap());
    assert!(!probe.in_ordnung);
    assert_eq!(
        probe.text,
        "Paperless lehnt den Zugang ab. Bitte das Token prüfen."
    );
    let bericht = holen(&a, EIN + Duration::hours(1));
    assert!(bericht.text.starts_with("Paperless lehnt den Zugang ab."));
    // Niemand hört zu: kein Fehler, ein Satz.
    paperless::einstellung_setzen(&a.t.h, "paperless.adresse", &tote_adresse(), EIN).unwrap();
    let probe = paperless::pruefen(&paperless::pruef_auftrag(&a.t.h).unwrap());
    assert_eq!(probe.text, "Paperless ist gerade nicht erreichbar.");
}

#[test]
fn abholung_fuer_einen_anderen_stand_wird_verworfen() {
    let a = aufbau(vec![dok(1, "Brief", "2026-11-30T12:00:00+01:00", b"brief")]);
    let jetzt = EIN + Duration::hours(3);
    // Während des Abholens (ohne Sperre) schaltet jemand aus und wieder ein.
    let auftrag = paperless::auftrag(&a.t.h, jetzt, true).unwrap().unwrap();
    let abholung = paperless::abholen(&auftrag);
    assert_eq!(abholung.dokumente.len(), 1);
    paperless::einstellung_setzen(&a.t.h, "paperless.aktiv", "nein", jetzt).unwrap();
    paperless::einstellung_setzen(&a.t.h, "paperless.aktiv", "ja", jetzt).unwrap();
    let bericht = paperless::eintragen(&a.t.h, abholung, jetzt).unwrap();
    assert_eq!(bericht.neu, 0);
    assert!(dokumente(&a.t.h).is_empty());

    // Und ein anderer Haushalt bekommt nie die Dokumente dieses Haushalts.
    let auftrag = paperless::auftrag(&a.t.h, jetzt, true).unwrap();
    // (seit dem erneuten Einschalten um 11:00 ist der Brief von 10:00 +01:00 alt)
    let abholung = paperless::abholen(&auftrag.unwrap());
    let anderer = gemeinsam::haushalt();
    paperless::einstellung_setzen(&anderer.h, "paperless.aktiv", "ja", jetzt).unwrap();
    assert_eq!(
        paperless::eintragen(&anderer.h, abholung, jetzt)
            .unwrap()
            .neu,
        0
    );
}

// ── E-Rechnungen ─────────────────────────────────────────────────────────────

const XRECHNUNG_UBL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ubl:Invoice xmlns:ubl="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"
    xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"
    xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">
  <cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0</cbc:CustomizationID>
  <cbc:ID>RE-2026-1147</cbc:ID>
  <cbc:IssueDate>2026-11-12</cbc:IssueDate>
  <cbc:DueDate>2026-11-26</cbc:DueDate>
  <cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>
  <cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>
  <cac:AccountingSupplierParty><cac:Party>
    <cac:PartyName><cbc:Name>Malerbetrieb Beispiel</cbc:Name></cac:PartyName>
    <cac:PartyLegalEntity><cbc:RegistrationName>Malerbetrieb Beispiel &amp; Söhne GmbH</cbc:RegistrationName></cac:PartyLegalEntity>
  </cac:Party></cac:AccountingSupplierParty>
  <cac:AccountingCustomerParty><cac:Party>
    <cac:PartyLegalEntity><cbc:RegistrationName>Tom Beispiel</cbc:RegistrationName></cac:PartyLegalEntity>
  </cac:Party></cac:AccountingCustomerParty>
  <cac:PaymentMeans>
    <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>
    <cac:PayeeFinancialAccount><cbc:ID>DE00 1234 5678 9012 3456 78</cbc:ID></cac:PayeeFinancialAccount>
  </cac:PaymentMeans>
  <cac:TaxTotal>
    <cbc:TaxAmount currencyID="EUR">91.20</cbc:TaxAmount>
    <cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">480.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">91.20</cbc:TaxAmount></cac:TaxSubtotal>
  </cac:TaxTotal>
  <cac:LegalMonetaryTotal>
    <cbc:LineExtensionAmount currencyID="EUR">480.00</cbc:LineExtensionAmount>
    <cbc:TaxExclusiveAmount currencyID="EUR">480.00</cbc:TaxExclusiveAmount>
    <cbc:TaxInclusiveAmount currencyID="EUR">571.20</cbc:TaxInclusiveAmount>
    <cbc:PayableAmount currencyID="EUR">571.20</cbc:PayableAmount>
  </cac:LegalMonetaryTotal>
  <cac:InvoiceLine>
    <cbc:ID>1</cbc:ID>
    <cbc:LineExtensionAmount currencyID="EUR">480.00</cbc:LineExtensionAmount>
    <cac:Item><cbc:Name>Flur streichen</cbc:Name></cac:Item>
  </cac:InvoiceLine>
</ubl:Invoice>"#;

const RECHNUNG_CII: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100"
    xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100"
    xmlns:udt="urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100">
  <rsm:ExchangedDocument>
    <ram:ID>2026-0815</ram:ID>
    <ram:TypeCode>380</ram:TypeCode>
    <ram:IssueDateTime><udt:DateTimeString format="102">20261105</udt:DateTimeString></ram:IssueDateTime>
  </rsm:ExchangedDocument>
  <rsm:SupplyChainTradeTransaction>
    <ram:IncludedSupplyChainTradeLineItem>
      <ram:SpecifiedTradeProduct><ram:Name>Strom November</ram:Name></ram:SpecifiedTradeProduct>
      <ram:SpecifiedLineTradeSettlement>
        <ram:SpecifiedTradeSettlementLineMonetarySummation><ram:LineTotalAmount>100.00</ram:LineTotalAmount></ram:SpecifiedTradeSettlementLineMonetarySummation>
      </ram:SpecifiedLineTradeSettlement>
    </ram:IncludedSupplyChainTradeLineItem>
    <ram:ApplicableHeaderTradeAgreement>
      <ram:SellerTradeParty><ram:Name>Stadtwerke Beispielstadt</ram:Name></ram:SellerTradeParty>
      <ram:BuyerTradeParty><ram:Name>Lena Beispiel</ram:Name></ram:BuyerTradeParty>
    </ram:ApplicableHeaderTradeAgreement>
    <ram:ApplicableHeaderTradeSettlement>
      <ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>
      <ram:SpecifiedTradeSettlementPaymentMeans>
        <ram:TypeCode>58</ram:TypeCode>
        <ram:PayeePartyCreditorFinancialAccount><ram:IBANID>DE00123456789012345678</ram:IBANID></ram:PayeePartyCreditorFinancialAccount>
      </ram:SpecifiedTradeSettlementPaymentMeans>
      <ram:SpecifiedTradePaymentTerms>
        <ram:DueDateDateTime><udt:DateTimeString format="102">20261119</udt:DateTimeString></ram:DueDateDateTime>
      </ram:SpecifiedTradePaymentTerms>
      <ram:SpecifiedTradeSettlementHeaderMonetarySummation>
        <ram:LineTotalAmount>100.00</ram:LineTotalAmount>
        <ram:TaxBasisTotalAmount>100.00</ram:TaxBasisTotalAmount>
        <ram:TaxTotalAmount currencyID="EUR">19.00</ram:TaxTotalAmount>
        <ram:GrandTotalAmount>119.00</ram:GrandTotalAmount>
        <ram:TotalPrepaidAmount>19.00</ram:TotalPrepaidAmount>
        <ram:DuePayableAmount>100.00</ram:DuePayableAmount>
      </ram:SpecifiedTradeSettlementHeaderMonetarySummation>
    </ram:ApplicableHeaderTradeSettlement>
  </rsm:SupplyChainTradeTransaction>
</rsm:CrossIndustryInvoice>"#;

/// Ein kleines PDF mit eingebetteter Datei (wie ZUGFeRD/Factur-X): `gepackt` = Anhang komprimiert.
fn pdf_mit_anhang(name: &str, anhang: &[u8], gepackt: bool) -> Vec<u8> {
    use pdf_extract::{Dictionary, Document, Object, Stream};
    let mut doc = Document::with_version("1.7");
    let woerterbuch = |paare: Vec<(&str, Object)>| {
        let mut d = Dictionary::new();
        for (k, v) in paare {
            d.set(k, v);
        }
        d
    };
    let text = |t: &str| Object::string_literal(t);
    let name_obj = |n: &str| Object::Name(n.as_bytes().to_vec());
    let seiten_id = doc.new_object_id();
    let inhalt_id = doc.add_object(Stream::new(Dictionary::new(), b"BT ET".to_vec()));
    let seite_id = doc.add_object(woerterbuch(vec![
        ("Type", name_obj("Page")),
        ("Parent", Object::Reference(seiten_id)),
        (
            "MediaBox",
            Object::Array(vec![0.into(), 0.into(), 595.into(), 842.into()]),
        ),
        ("Contents", Object::Reference(inhalt_id)),
    ]));
    doc.objects.insert(
        seiten_id,
        Object::Dictionary(woerterbuch(vec![
            ("Type", name_obj("Pages")),
            ("Kids", Object::Array(vec![Object::Reference(seite_id)])),
            ("Count", 1.into()),
        ])),
    );
    let mut strom = Stream::new(
        woerterbuch(vec![
            ("Type", name_obj("EmbeddedFile")),
            ("Subtype", name_obj("text/xml")),
        ]),
        anhang.to_vec(),
    );
    if gepackt {
        strom.compress().unwrap();
    }
    let strom_id = doc.add_object(strom);
    let datei_id = doc.add_object(woerterbuch(vec![
        ("Type", name_obj("Filespec")),
        ("F", text(name)),
        ("UF", text(name)),
        ("AFRelationship", name_obj("Alternative")),
        (
            "EF",
            Object::Dictionary(woerterbuch(vec![("F", Object::Reference(strom_id))])),
        ),
    ]));
    let katalog_id = doc.add_object(woerterbuch(vec![
        ("Type", name_obj("Catalog")),
        ("Pages", Object::Reference(seiten_id)),
        (
            "Names",
            Object::Dictionary(woerterbuch(vec![(
                "EmbeddedFiles",
                Object::Dictionary(woerterbuch(vec![(
                    "Names",
                    Object::Array(vec![text(name), Object::Reference(datei_id)]),
                )])),
            )])),
        ),
    ]));
    doc.trailer.set("Root", Object::Reference(katalog_id));
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn xrechnung_ubl_wird_strukturiert_gelesen() {
    let r = erechnung_lesen(XRECHNUNG_UBL.as_bytes()).unwrap();
    assert_eq!(r.format, "XRechnung (UBL)");
    assert!(!r.gutschrift);
    assert_eq!(r.aussteller, "Malerbetrieb Beispiel & Söhne GmbH");
    assert_eq!(r.rechnungsnummer, "RE-2026-1147");
    assert_eq!(r.datum, Some(date!(2026 - 11 - 12)));
    assert_eq!(r.faellig, Some(date!(2026 - 11 - 26)));
    assert_eq!(r.netto, Some(Cent::new(48000)));
    assert_eq!(r.umsatzsteuer, Some(Cent::new(9120)));
    assert_eq!(r.brutto, Some(Cent::new(57120)));
    assert_eq!(r.zahlbetrag, Some(Cent::new(57120)));
    assert_eq!(r.iban.as_deref(), Some("DE00123456789012345678"));
    assert_eq!(r.waehrung, "EUR");
    assert_eq!(
        r.satz(),
        "E-Rechnung von Malerbetrieb Beispiel & Söhne GmbH, Nr. RE-2026-1147 vom 12.11.2026, fällig am 26.11.2026: 571,20 € (netto 480,00 € + 91,20 € Umsatzsteuer)."
    );
}

#[test]
fn xrechnung_cii_wird_strukturiert_gelesen() {
    let r = erechnung_lesen(RECHNUNG_CII.as_bytes()).unwrap();
    assert_eq!(r.format, "XRechnung (CII)");
    assert_eq!(r.aussteller, "Stadtwerke Beispielstadt");
    assert_eq!(r.rechnungsnummer, "2026-0815");
    assert_eq!(r.datum, Some(date!(2026 - 11 - 05)));
    assert_eq!(r.faellig, Some(date!(2026 - 11 - 19)));
    assert_eq!(r.netto, Some(Cent::new(10000)));
    assert_eq!(r.umsatzsteuer, Some(Cent::new(1900)));
    assert_eq!(r.brutto, Some(Cent::new(11900)));
    // Anzahlung: zu zahlen ist weniger als der Rechnungsbetrag.
    assert_eq!(r.zahlbetrag, Some(Cent::new(10000)));
    assert_eq!(r.iban.as_deref(), Some("DE00123456789012345678"));
    let text = r.als_text();
    assert!(text.contains("Rechnungsbetrag: 119,00 €"));
    assert!(text.contains("Zu zahlen: 100,00 €"));
    assert!(text.contains("Fällig am: 19.11.2026"));
}

#[test]
fn zugferd_xml_wird_aus_dem_pdf_gelesen() {
    for gepackt in [false, true] {
        let pdf = pdf_mit_anhang("factur-x.xml", RECHNUNG_CII.as_bytes(), gepackt);
        let r = erechnung_lesen(&pdf).unwrap();
        assert_eq!(r.format, "ZUGFeRD/Factur-X");
        assert_eq!(r.rechnungsnummer, "2026-0815");
        assert_eq!(r.brutto, Some(Cent::new(11900)));
    }
    // Ein PDF mit einem anderen Anhang ist keine E-Rechnung.
    assert_eq!(
        erechnung_lesen(&pdf_mit_anhang("notiz.xml", b"<notiz>Hallo</notiz>", false)),
        None
    );
    assert_eq!(
        erechnung_lesen(&pdf_mit_anhang("bild.bin", &[1, 2, 3], false)),
        None
    );
}

#[test]
fn gutschrift_fremdwaehrung_und_luecken_bleiben_ehrlich() {
    let gutschrift = XRECHNUNG_UBL
        .replace("ubl:Invoice", "ubl:CreditNote")
        .replace(
            "<cbc:DocumentCurrencyCode>EUR",
            "<cbc:DocumentCurrencyCode>CHF",
        );
    let r = erechnung_lesen(gutschrift.as_bytes()).unwrap();
    assert!(r.gutschrift);
    assert!(r.satz().starts_with("E-Gutschrift von"));
    assert!(r.satz().contains("571,20 CHF"));

    // Betrag mit drei Nachkommastellen: wird nicht gerundet, sondern bleibt offen.
    let krumm = XRECHNUNG_UBL.replace(
        ">571.20</cbc:TaxInclusiveAmount>",
        ">571.205</cbc:TaxInclusiveAmount>",
    );
    let r = erechnung_lesen(krumm.as_bytes()).unwrap();
    assert_eq!(r.brutto, None);
    assert!(r.satz().ends_with(": Betrag nicht lesbar."));

    // Ohne Fälligkeit und IBAN: Lücken statt Erfundenem.
    let karg = RECHNUNG_CII
        .replace("20261119", "")
        .replace("DE00123456789012345678", "");
    let r = erechnung_lesen(karg.as_bytes()).unwrap();
    assert_eq!((r.faellig, r.iban), (None, None));
}

#[test]
fn was_keine_e_rechnung_ist_wird_nicht_dafuer_gehalten() {
    assert_eq!(erechnung_lesen(b""), None);
    assert_eq!(erechnung_lesen(b"Nur ein Text"), None);
    assert_eq!(erechnung_lesen(b"<html><body>Rechnung</body></html>"), None);
    assert_eq!(erechnung_lesen(b"<Invoice></Invoice>"), None);
    assert_eq!(erechnung_lesen(b"%PDF-1.4 kaputt"), None);
    assert_eq!(
        erechnung_lesen(b"<?xml version=\"1.0\"?><Document><BkToCstmrStmt/></Document>"),
        None
    );
    assert_eq!(erechnung_lesen(&[0xFF, 0xD8, 0xFF, 0x00]), None);
}

#[test]
fn e_rechnung_aus_paperless_bringt_ihre_angaben_als_text_mit() {
    let mut zugferd = dok(
        4,
        "Stadtwerke November",
        "2026-11-30T12:00:00+01:00",
        &pdf_mit_anhang("factur-x.xml", RECHNUNG_CII.as_bytes(), true),
    );
    zugferd.name = Some("stadtwerke-november.pdf".into());
    zugferd.text = "Ihre Rechnung (Text aus Paperless)".into();
    let mut xrechnung = dok(
        5,
        "Maler",
        "2026-11-30T12:10:00+01:00",
        XRECHNUNG_UBL.as_bytes(),
    );
    xrechnung.name = Some("maler.xml".into());
    xrechnung.text = String::new();
    let a = aufbau(vec![zugferd, xrechnung]);
    assert_eq!(holen(&a, EIN + Duration::hours(3)).neu, 2);
    let da = dokumente(&a.t.h);
    // Erst die strukturierten Angaben, dann der Text aus Paperless.
    assert!(
        da[0]
            .3
            .starts_with("Rechnung (ZUGFeRD/Factur-X)\nAussteller: Stadtwerke Beispielstadt\n")
    );
    assert!(da[0].3.contains("Rechnungsbetrag: 119,00 €"));
    assert!(
        da[0]
            .3
            .trim_end()
            .ends_with("Ihre Rechnung (Text aus Paperless)")
    );
    assert!(da[1].3.contains("Rechnungsnummer: RE-2026-1147"));
    assert!(da[1].3.contains("IBAN: DE00123456789012345678"));
}

#[test]
fn xrechnung_im_eingang_wird_als_rechnung_abgelegt() {
    let ordner = tempfile::tempdir().unwrap();
    let h = kern::beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let v = eingang::aufnehmen(&h, XRECHNUNG_UBL.as_bytes(), "rechnung.xml").unwrap();
    assert_eq!(v.art, "rechnung");
    assert!(
        v.text.contains("E-Rechnung von Malerbetrieb Beispiel"),
        "{}",
        v.text
    );
}
