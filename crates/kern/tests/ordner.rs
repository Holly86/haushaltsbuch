//! U3 · Beobachteter Ordner: Tests mit einem echten Ordner auf diesem Rechner (tempfile).
//! Alle Dateien, Namen und Inhalte sind erfunden.

mod gemeinsam;

use kern::ordner::{self, Bericht};
use kern::{Haushalt, aufgaben, eingang};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};

/// Zeitpunkt des Einschaltens in allen Tests.
const EIN: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);

struct Aufbau {
    t: gemeinsam::Test,
    ordner: tempfile::TempDir,
}

impl Aufbau {
    fn pfad(&self, name: &str) -> PathBuf {
        self.ordner.path().join(name)
    }

    /// Legt eine Datei mit fester Änderungszeit in den Ordner (das tut im echten Leben das Handy,
    /// der Scanner oder OneDrive – nie das Programm).
    fn ablegen(&self, name: &str, inhalt: &[u8], geaendert: OffsetDateTime) {
        let pfad = self.pfad(name);
        fs::create_dir_all(pfad.parent().unwrap()).unwrap();
        fs::write(&pfad, inhalt).unwrap();
        zeit_setzen(&pfad, geaendert);
    }
}

fn zeit_setzen(pfad: &Path, geaendert: OffsetDateTime) {
    fs::File::options()
        .write(true)
        .open(pfad)
        .unwrap()
        .set_modified(SystemTime::from(geaendert))
        .unwrap();
}

/// Haushalt mit eingeschaltetem Beobachten eines leeren Ordners.
fn aufbau() -> Aufbau {
    let t = gemeinsam::haushalt();
    let ordner = tempfile::tempdir().unwrap();
    ordner::einstellung_setzen(
        &t.h,
        "ordner.pfad",
        ordner.path().to_str().unwrap(),
        EIN - Duration::minutes(1),
    )
    .unwrap();
    ordner::einstellung_setzen(&t.h, "ordner.aktiv", "ja", EIN).unwrap();
    Aufbau { t, ordner }
}

fn sehen(a: &Aufbau, jetzt: OffsetDateTime) -> Bericht {
    ordner::jetzt_nachsehen(&a.t.h, jetzt, true)
        .unwrap()
        .expect("eingeschaltet")
}

fn db(h: &Haushalt) -> Connection {
    let verbindung = Connection::open(h.speicherort()).unwrap();
    verbindung
        .pragma_update(None, "key", "erfunden-123")
        .unwrap();
    verbindung
}

/// (Dateiname, Quelle, Art) aller Dokumente im Eingang, in der Reihenfolge der Aufnahme.
fn dokumente(h: &Haushalt) -> Vec<(String, String, String)> {
    let d = db(h);
    let mut stmt = d
        .prepare("SELECT dateiname, quelle, art FROM dokument ORDER BY id")
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn namen(h: &Haushalt) -> Vec<String> {
    dokumente(h).into_iter().map(|d| d.0).collect()
}

/// (Pfad im Ordner, Ergebnis) aller vermerkten Fassungen.
fn vermerkt(h: &Haushalt) -> Vec<(String, String)> {
    let d = db(h);
    let mut stmt = d
        .prepare("SELECT pfad, ergebnis FROM ordner_datei ORDER BY id")
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Alles, was im Ordner liegt: (Pfad, ist Ordner, Größe, Änderungszeit, Inhalt).
fn abbild(ordner: &Path) -> Vec<(PathBuf, bool, u64, SystemTime, Vec<u8>)> {
    let mut alles = Vec::new();
    let mut offen = vec![ordner.to_path_buf()];
    while let Some(o) = offen.pop() {
        for e in fs::read_dir(&o).unwrap() {
            let e = e.unwrap();
            let m = e.metadata().unwrap();
            if m.is_dir() {
                offen.push(e.path());
                // Die Änderungszeit eines Ordners setzt Windows (NTFS) teils verzögert nach, wenn darin
                // kurz zuvor eine Datei angelegt wurde – auch ohne Zutun des Programms. Ob das Programm
                // etwas angelegt, gelöscht oder geändert hat, zeigen Liste, Größen, Zeiten und Inhalte
                // der Dateien; die Ordnerzeit selbst bleibt deshalb außen vor.
                alles.push((e.path(), true, 0, SystemTime::UNIX_EPOCH, Vec::new()));
            } else {
                let inhalt = fs::read(e.path()).unwrap();
                alles.push((e.path(), false, m.len(), m.modified().unwrap(), inhalt));
            }
        }
    }
    alles.sort();
    alles
}

/// Uhrzeit in der Ortszeit dieses Rechners – so zeigt das Programm Zeiten an.
fn uhr(t: OffsetDateTime) -> String {
    let lokal = time::UtcOffset::current_local_offset()
        .map(|o| t.to_offset(o))
        .unwrap_or(t);
    format!("{:02}:{:02}", lokal.hour(), lokal.minute())
}

fn offene_aufgaben(h: &Haushalt) -> Vec<aufgaben::Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|x| x.art.starts_with("ordner."))
        .collect()
}

// ── Was übernommen wird ──────────────────────────────────────────────────────

#[test]
fn neue_datei_kommt_mit_quelle_ordner_in_den_eingang() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen(
        "kassenbon.txt",
        b"Bon vom Baumarkt Beispiel",
        EIN + Duration::minutes(3),
    );
    let bericht = sehen(&a, EIN + Duration::minutes(5));
    assert_eq!(bericht.neu, 1);
    assert_eq!(bericht.ton, "gut");
    assert_eq!(
        bericht.text,
        "1 Datei aus dem Ordner in den Eingang übernommen."
    );
    let doks = dokumente(h);
    assert_eq!(doks.len(), 1);
    assert_eq!(doks[0].0, "kassenbon.txt");
    assert_eq!(doks[0].1, "ordner");
    assert_eq!(
        vermerkt(h),
        [("kassenbon.txt".to_string(), "neu".to_string())]
    );

    let ansicht = ordner::ansicht(h, EIN + Duration::minutes(6)).unwrap();
    assert_eq!(ansicht.zustand, "beobachtet");
    assert_eq!(ansicht.ton, "gut");
    assert_eq!(
        ansicht.stand,
        format!(
            "Zuletzt nachgesehen am 30.11.2026 um {}. Nächster Blick gegen {}.",
            uhr(EIN + Duration::minutes(5)),
            uhr(EIN + Duration::minutes(10))
        )
    );
    assert_eq!(ansicht.zusammenfassung, "1 Datei übernommen.");
    assert_eq!(ansicht.letzte.len(), 1);
    assert_eq!(ansicht.letzte[0].name, "kassenbon.txt");
    assert_eq!(ansicht.letzte[0].ergebnis, "in den Eingang aufgenommen");
    assert!(ansicht.letzte[0].dokument_id.is_some());
}

#[test]
fn was_vor_dem_einschalten_da_lag_bleibt_liegen_ausser_auf_wunsch_einmalig() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen("alt.txt", b"lag schon da", EIN - Duration::days(40));
    a.ablegen(
        "knapp-davor.txt",
        b"eine Stunde zu frueh",
        EIN - Duration::hours(1),
    );
    a.ablegen("neu.txt", b"kam danach", EIN + Duration::minutes(1));
    // Genau im Augenblick des Einschaltens zählt schon dazu.
    a.ablegen("genau.txt", b"auf die Sekunde", EIN);
    assert_eq!(sehen(&a, EIN + Duration::minutes(5)).neu, 2);
    assert_eq!(namen(h), ["genau.txt", "neu.txt"]);
    // Auch später nicht.
    assert_eq!(sehen(&a, EIN + Duration::minutes(10)).neu, 0);
    assert_eq!(namen(h).len(), 2);

    // Auf Wunsch einmalig auch das Vorhandene.
    ordner::vorhandene_vormerken(h).unwrap();
    let ansicht = ordner::ansicht(h, EIN + Duration::minutes(11)).unwrap();
    assert!(ansicht.vorhandene_vorgemerkt);
    assert!(ansicht.seit.unwrap().starts_with("Vorgemerkt:"));
    let bericht = sehen(&a, EIN + Duration::minutes(12));
    assert_eq!(bericht.neu, 2);
    assert_eq!(
        namen(h),
        ["genau.txt", "neu.txt", "alt.txt", "knapp-davor.txt"]
    );
    // Einmalig: Danach gilt wieder nur Neues.
    let ansicht = ordner::ansicht(h, EIN + Duration::minutes(13)).unwrap();
    assert!(!ansicht.vorhandene_vorgemerkt);
    a.ablegen(
        "noch-aelter.txt",
        b"mit altem Datum hineinkopiert",
        EIN - Duration::days(400),
    );
    assert_eq!(sehen(&a, EIN + Duration::minutes(20)).neu, 0);
    assert_eq!(namen(h).len(), 4);
}

#[test]
fn datei_die_noch_geschrieben_wird_kommt_erst_wenn_sie_fertig_ist() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen("scan.txt", b"erste Haelfte", EIN + Duration::minutes(1));
    a.ablegen("fertig.txt", b"schon ganz da", EIN + Duration::minutes(1));
    // Leere Datei: eben erst angelegt.
    a.ablegen("leer.txt", b"", EIN + Duration::minutes(1));

    // Zwischen den zwei Blicken wächst die Datei weiter (der Scanner schreibt noch).
    let auftrag = ordner::auftrag(h, EIN + Duration::minutes(5), true)
        .unwrap()
        .unwrap();
    let fund = ordner::nachsehen_mit(&auftrag, || {
        fs::write(a.pfad("scan.txt"), b"erste Haelfte und noch mehr").unwrap();
        zeit_setzen(&a.pfad("scan.txt"), EIN + Duration::minutes(5));
    });
    assert_eq!(fund.spaeter, 2);
    let bericht = ordner::eintragen(h, fund, EIN + Duration::minutes(5)).unwrap();
    assert_eq!(bericht.neu, 1);
    assert_eq!(
        bericht.text,
        "1 Datei aus dem Ordner in den Eingang übernommen. 2 Dateien werden gerade noch geschrieben und folgen beim nächsten Blick."
    );
    assert_eq!(namen(h), ["fertig.txt"]);

    // Beim nächsten Blick ist sie fertig und kommt ganz.
    assert_eq!(sehen(&a, EIN + Duration::minutes(10)).neu, 1);
    assert_eq!(namen(h), ["fertig.txt", "scan.txt"]);
    let (_, inhalt) = eingang::original(h, 2).unwrap();
    assert_eq!(inhalt, b"erste Haelfte und noch mehr");
    assert_eq!(vermerkt(h).len(), 2);
}

#[test]
fn dieselbe_datei_nur_einmal_auch_bei_vielen_blicken() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen("brief.txt", b"ein Brief", EIN + Duration::minutes(1));
    assert_eq!(sehen(&a, EIN + Duration::minutes(5)).neu, 1);
    for n in 2..6 {
        let bericht = sehen(&a, EIN + Duration::minutes(5 * n));
        assert_eq!(bericht.neu, 0);
        assert_eq!(bericht.text, "Nichts Neues im Ordner.");
        assert_eq!(bericht.ton, "info");
    }
    assert_eq!(namen(h), ["brief.txt"]);
    assert_eq!(vermerkt(h).len(), 1);

    // Derselbe Inhalt unter anderem Namen: Der Eingang erkennt ihn, nichts kommt doppelt.
    a.ablegen(
        "brief (Kopie).txt",
        b"ein Brief",
        EIN + Duration::minutes(40),
    );
    let bericht = sehen(&a, EIN + Duration::minutes(45));
    assert_eq!(bericht.neu, 0);
    assert_eq!(
        bericht.text,
        "Nichts Neues: 1 Datei aus dem Ordner war schon im Eingang."
    );
    assert_eq!(namen(h), ["brief.txt"]);
    assert_eq!(vermerkt(h)[1].1, "schon_da");
}

#[test]
fn was_schon_von_hand_im_eingang_liegt_kommt_nicht_doppelt() {
    let a = aufbau();
    let h = &a.t.h;
    eingang::aufnehmen(h, b"von Hand abgelegt", "hand.txt").unwrap();
    a.ablegen(
        "vom-handy.txt",
        b"von Hand abgelegt",
        EIN + Duration::minutes(1),
    );
    assert_eq!(sehen(&a, EIN + Duration::minutes(5)).neu, 0);
    assert_eq!(namen(h), ["hand.txt"]);
}

#[test]
fn geaenderter_inhalt_ist_eine_neue_fassung_nur_neue_zeit_nicht() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen("liste.txt", b"Fassung eins", EIN + Duration::minutes(1));
    assert_eq!(sehen(&a, EIN + Duration::minutes(5)).neu, 1);

    // Nur die Änderungszeit ist neu (z. B. neu synchronisiert): nichts kommt doppelt.
    zeit_setzen(&a.pfad("liste.txt"), EIN + Duration::minutes(7));
    assert_eq!(sehen(&a, EIN + Duration::minutes(10)).neu, 0);
    assert_eq!(namen(h).len(), 1);

    // Inhalt geändert (gleiche Länge, neue Zeit): neue Fassung, erneut in den Eingang.
    a.ablegen("liste.txt", b"Fassung zwei", EIN + Duration::minutes(12));
    let bericht = sehen(&a, EIN + Duration::minutes(15));
    assert_eq!(bericht.neu, 1);
    assert_eq!(namen(h), ["liste.txt", "liste.txt"]);
    assert_eq!(
        vermerkt(h).into_iter().map(|v| v.1).collect::<Vec<_>>(),
        ["neu", "unveraendert", "neue_fassung"]
    );
    let ansicht = ordner::ansicht(h, EIN + Duration::minutes(16)).unwrap();
    assert_eq!(
        ansicht.letzte[0].ergebnis,
        "geändert – neue Fassung in den Eingang aufgenommen"
    );
    assert_eq!(
        ansicht.letzte[1].ergebnis,
        "nur die Änderungszeit ist neu, Inhalt unverändert"
    );
    assert_eq!(ansicht.zusammenfassung, "2 Dateien übernommen.");
}

#[test]
fn unterordner_nur_wenn_gewuenscht() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen("oben.txt", b"liegt oben", EIN + Duration::minutes(1));
    a.ablegen(
        "2026-11/unten.txt",
        b"liegt im Unterordner",
        EIN + Duration::minutes(1),
    );
    a.ablegen(
        "2026-11/tief/ganz-unten.txt",
        b"noch tiefer",
        EIN + Duration::minutes(1),
    );
    a.ablegen(
        ".verborgen/nicht.txt",
        b"versteckter Ordner",
        EIN + Duration::minutes(1),
    );

    // Standard: nur der Ordner selbst.
    assert!(!ordner::ansicht(h, EIN).unwrap().unterordner);
    assert_eq!(sehen(&a, EIN + Duration::minutes(5)).neu, 1);
    assert_eq!(namen(h), ["oben.txt"]);

    // Eingeschaltet: auch die Unterordner – aber weiter nur, was seit dem Einschalten dazukam.
    ordner::einstellung_setzen(h, "ordner.unterordner", "ja", EIN + Duration::minutes(6)).unwrap();
    assert_eq!(sehen(&a, EIN + Duration::minutes(10)).neu, 2);
    let mut alle = namen(h);
    alle.sort();
    assert_eq!(alle, ["ganz-unten.txt", "oben.txt", "unten.txt"]);
    let ansicht = ordner::ansicht(h, EIN + Duration::minutes(11)).unwrap();
    let pfade: Vec<&str> = ansicht.letzte.iter().map(|z| z.name.as_str()).collect();
    assert!(pfade.contains(&"2026-11/tief/ganz-unten.txt"), "{pfade:?}");
}

#[test]
fn falscher_dateityp_bleibt_unbeachtet() {
    let a = aufbau();
    let h = &a.t.h;
    let bald = EIN + Duration::minutes(1);
    for name in [
        "urlaub.mp4",
        "programm.exe",
        "ohne-endung",
        "bon.pdf.part",
        ".versteckt.txt",
        "~$tabelle.xlsx",
        "desktop.ini",
    ] {
        a.ablegen(name, b"gehoert nicht in den Eingang", bald);
    }
    // Erlaubte Endungen, groß oder klein geschrieben.
    a.ablegen("FOTO.JPG", &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3], bald);
    a.ablegen("umsaetze.csv", b"Datum;Betrag\n", bald);
    let bericht = sehen(&a, EIN + Duration::minutes(5));
    assert_eq!(bericht.neu, 2);
    let mut alle = namen(h);
    alle.sort();
    assert_eq!(alle, ["FOTO.JPG", "umsaetze.csv"]);
    // Über das Unbeachtete wird nichts vermerkt.
    assert_eq!(vermerkt(h).len(), 2);
    assert_eq!(
        ordner::ansicht(h, EIN).unwrap().dateitypen,
        "PDF, JPG, JPEG, PNG, CSV, XLSX, XML und TXT"
    );
}

#[test]
fn zu_grosse_datei_wird_vermerkt_und_nicht_immer_wieder_versucht() {
    let a = aufbau();
    let h = &a.t.h;
    // Über 50 MB, ohne sie wirklich zu füllen.
    let pfad = a.pfad("film.pdf");
    fs::File::create(&pfad)
        .unwrap()
        .set_len(eingang::HOECHSTGROESSE + 1)
        .unwrap();
    zeit_setzen(&pfad, EIN + Duration::minutes(1));
    let bericht = sehen(&a, EIN + Duration::minutes(5));
    assert_eq!(bericht.neu, 0);
    assert_eq!(
        bericht.text,
        "Nichts Neues im Ordner. 1 Datei ist zu groß (über 50 MB) und bleibt im Ordner."
    );
    assert!(namen(h).is_empty());
    assert_eq!(
        vermerkt(h),
        [("film.pdf".to_string(), "fehler".to_string())]
    );
    let ansicht = ordner::ansicht(h, EIN + Duration::minutes(6)).unwrap();
    assert_eq!(ansicht.letzte[0].ton, "achtung");
    assert_eq!(
        ansicht.letzte[0].ergebnis,
        "nicht aufgenommen: „film.pdf“ ist größer als 50 MB und wurde nicht aufgenommen."
    );
    // Beim nächsten Blick kein zweiter Vermerk.
    assert_eq!(
        sehen(&a, EIN + Duration::minutes(10)).text,
        "Nichts Neues im Ordner."
    );
    assert_eq!(vermerkt(h).len(), 1);
}

#[test]
fn viele_dateien_kommen_in_mehreren_durchgaengen() {
    let a = aufbau();
    let h = &a.t.h;
    for n in 0..45 {
        a.ablegen(
            &format!("bon-{n:02}.txt"),
            format!("Bon Nummer {n}").as_bytes(),
            EIN + Duration::seconds(60 + n),
        );
    }
    let erster = sehen(&a, EIN + Duration::minutes(5));
    assert_eq!((erster.neu, erster.mehr), (20, true));
    // Solange noch etwas liegt, wartet der nächste Blick den Abstand nicht ab.
    let zweiter = ordner::jetzt_nachsehen(h, EIN + Duration::minutes(5), false)
        .unwrap()
        .expect("es liegt noch mehr da");
    assert_eq!((zweiter.neu, zweiter.mehr), (20, true));
    let dritter = ordner::jetzt_nachsehen(h, EIN + Duration::minutes(5), false)
        .unwrap()
        .unwrap();
    assert_eq!((dritter.neu, dritter.mehr), (5, false));
    assert!(
        ordner::jetzt_nachsehen(h, EIN + Duration::minutes(6), false)
            .unwrap()
            .is_none()
    );
    // Älteste zuerst, nichts doppelt, nichts verloren.
    let alle = namen(h);
    assert_eq!(alle.len(), 45);
    assert_eq!(alle[0], "bon-00.txt");
    assert_eq!(alle[44], "bon-44.txt");
}

#[test]
fn art_fuer_alle_dateien_nur_wenn_eingestellt() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen("ohne.txt", b"irgendein Zettel", EIN + Duration::minutes(1));
    sehen(&a, EIN + Duration::minutes(5));
    assert!(ordner::einstellung_setzen(h, "ordner.art", "gibt-es-nicht", EIN).is_err());
    ordner::einstellung_setzen(
        h,
        "ordner.art",
        "garantieschein",
        EIN + Duration::minutes(6),
    )
    .unwrap();
    a.ablegen("mit.txt", b"ein anderer Zettel", EIN + Duration::minutes(7));
    sehen(&a, EIN + Duration::minutes(10));
    let doks = dokumente(h);
    assert_ne!(doks[0].2, "garantieschein");
    assert_eq!(doks[1].2, "garantieschein");
    assert_eq!(ordner::ansicht(h, EIN).unwrap().art, "garantieschein");
}

// ── Nur lesen ────────────────────────────────────────────────────────────────

#[test]
fn im_ordner_wird_nichts_veraendert() {
    let a = aufbau();
    let h = &a.t.h;
    ordner::einstellung_setzen(h, "ordner.unterordner", "ja", EIN).unwrap();
    let bald = EIN + Duration::minutes(1);
    a.ablegen("bon.txt", b"ein Bon", bald);
    a.ablegen("foto.png", b"\x89PNG und ein wenig mehr", bald);
    a.ablegen("alt.txt", b"von frueher", EIN - Duration::days(3));
    a.ablegen("video.mp4", b"kein Dokument", bald);
    a.ablegen("2026-11/scan.pdf", b"%PDF-1.4 kaputt, aber da", bald);
    a.ablegen("leer.txt", b"", bald);
    let vorher = abbild(a.ordner.path());
    assert_eq!(vorher.len(), 7);

    assert_eq!(sehen(&a, EIN + Duration::minutes(5)).neu, 3);
    sehen(&a, EIN + Duration::minutes(10));
    ordner::vorhandene_vormerken(h).unwrap();
    assert_eq!(sehen(&a, EIN + Duration::minutes(15)).neu, 1);
    // Auch der echte Ablauf mit Pause zwischen den Blicken ändert nichts.
    a.ablegen("spaet.txt", b"kam spaeter", EIN + Duration::minutes(16));
    let vorher = {
        let mut v = vorher;
        v.extend(
            abbild(a.ordner.path())
                .into_iter()
                .filter(|e| e.0.ends_with("spaet.txt")),
        );
        v.sort();
        v
    };
    let auftrag = ordner::auftrag(h, EIN + Duration::minutes(20), true)
        .unwrap()
        .unwrap();
    let fund = ordner::nachsehen(&auftrag);
    assert_eq!(
        ordner::eintragen(h, fund, EIN + Duration::minutes(20))
            .unwrap()
            .neu,
        1
    );

    // Dateiliste, Größen, Änderungszeiten und Inhalte: vorher = nachher.
    assert_eq!(abbild(a.ordner.path()), vorher);
}

// ── Stand, Abstand, Erreichbarkeit ───────────────────────────────────────────

#[test]
fn standard_ist_aus_und_ohne_ordner_geschieht_nichts() {
    let t = gemeinsam::haushalt();
    let h = &t.h;
    let ansicht = ordner::ansicht(h, EIN).unwrap();
    assert!(!ansicht.aktiv);
    assert_eq!(ansicht.zustand, "aus");
    assert_eq!(ansicht.pfad, "");
    assert_eq!(ansicht.abstand_minuten, "5");
    assert_eq!(ansicht.melden_nach_tagen, "3");
    assert!(!ansicht.unterordner);
    assert_eq!(ansicht.art, "");
    assert!(ansicht.seit.is_none());
    assert!(ordner::auftrag(h, EIN, true).unwrap().is_none());
    assert!(ordner::vorhandene_vormerken(h).is_err());

    // Eingeschaltet, aber kein Ordner gewählt.
    ordner::einstellung_setzen(h, "ordner.aktiv", "ja", EIN).unwrap();
    let ansicht = ordner::ansicht(h, EIN).unwrap();
    assert_eq!(ansicht.zustand, "Ordner fehlt");
    assert!(!ansicht.bereit);
    assert!(ordner::auftrag(h, EIN, true).unwrap().is_none());

    // Nur volle Pfade.
    let fehler = ordner::einstellung_setzen(h, "ordner.pfad", "Bilder", EIN).unwrap_err();
    assert!(fehler.to_string().contains("vollen Pfad"), "{fehler}");
    assert!(ordner::einstellung_setzen(h, "ordner.abstand_minuten", "0", EIN).is_err());
    assert!(ordner::einstellung_setzen(h, "ordner.melden_nach_tagen", "x", EIN).is_err());
    assert!(ordner::einstellung_setzen(h, "paperless.aktiv", "ja", EIN).is_err());
}

#[test]
fn abstand_wird_eingehalten_und_ist_einstellbar() {
    let a = aufbau();
    let h = &a.t.h;
    let regelmaessig = |jetzt| ordner::jetzt_nachsehen(h, jetzt, false).unwrap();
    // Der erste Blick folgt gleich nach dem Einschalten.
    assert_eq!(
        ordner::ansicht(h, EIN).unwrap().stand,
        "Der erste Blick folgt gleich."
    );
    assert!(regelmaessig(EIN + Duration::seconds(30)).is_some());
    // Standard: 5 Minuten.
    assert!(regelmaessig(EIN + Duration::minutes(4)).is_none());
    assert!(regelmaessig(EIN + Duration::seconds(30) + Duration::minutes(5)).is_some());
    ordner::einstellung_setzen(h, "ordner.abstand_minuten", "60", EIN).unwrap();
    assert!(regelmaessig(EIN + Duration::minutes(40)).is_none());
    assert!(regelmaessig(EIN + Duration::minutes(66)).is_some());
    // „Jetzt nachsehen“ wartet nicht.
    assert!(
        ordner::jetzt_nachsehen(h, EIN + Duration::minutes(67), true)
            .unwrap()
            .is_some()
    );
}

#[test]
fn ordner_fehlt_kein_fehler_stand_ehrlich_aufgabe_erst_nach_drei_tagen() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen(
        "erste.txt",
        b"solange alles da ist",
        EIN + Duration::minutes(1),
    );
    assert_eq!(sehen(&a, datetime!(2026-11-30 12:00 UTC)).neu, 1);
    assert_eq!(
        ordner::ansicht(h, datetime!(2026-11-30 12:01 UTC))
            .unwrap()
            .zustand,
        "beobachtet"
    );

    // Das Netzlaufwerk ist weg: Der Ordner ist nicht mehr zu sehen.
    let pfad = a.ordner.path().to_path_buf();
    let beiseite = pfad.with_extension("beiseite");
    fs::rename(&pfad, &beiseite).unwrap();
    let weg = datetime!(2026-12-01 09:00 UTC);
    let bericht = sehen(&a, weg);
    assert_eq!(bericht.neu, 0);
    assert_eq!(bericht.ton, "info");
    assert_eq!(
        bericht.text,
        format!(
            "Der Ordner „{}“ ist gerade nicht erreichbar. Was inzwischen dazukommt, wird später nachgeholt.",
            pfad.display()
        )
    );
    let ansicht = ordner::ansicht(h, weg + Duration::minutes(1)).unwrap();
    assert_eq!(ansicht.zustand, "nicht erreichbar");
    assert_eq!(ansicht.ton, "neutral");
    assert!(
        ansicht.stand.contains(&format!(
            "Zuletzt erreicht am 30.11.2026 um {}.",
            uhr(datetime!(2026-11-30 12:00 UTC))
        )),
        "{}",
        ansicht.stand
    );
    assert!(
        ansicht.stand.contains(&format!(
            "Nächster Blick gegen {}.",
            uhr(weg + Duration::minutes(5))
        )),
        "{}",
        ansicht.stand
    );
    assert!(offene_aufgaben(h).is_empty());

    // Zwei Tage nach dem letzten gelungenen Blick: noch keine Aufgabe (Standard 3 Tage).
    sehen(&a, datetime!(2026-12-02 12:00 UTC));
    ordner::aufgaben_aktualisieren(h, date!(2026 - 12 - 02)).unwrap();
    assert!(offene_aufgaben(h).is_empty());
    // Am dritten Tag (Stichtag eingeschlossen) erscheint sie – genau einmal.
    ordner::aufgaben_aktualisieren(h, date!(2026 - 12 - 03)).unwrap();
    ordner::aufgaben_aktualisieren(h, date!(2026 - 12 - 04)).unwrap();
    let aufgabe = offene_aufgaben(h);
    assert_eq!(aufgabe.len(), 1);
    assert_eq!(
        aufgabe[0].titel,
        "Der beobachtete Ordner ist seit dem 30.11.2026 nicht erreichbar"
    );
    assert!(aufgabe[0].text.contains("ist gerade nicht erreichbar."));
    assert!(!aufgabe[0].wichtig);
    assert_eq!(
        ordner::ansicht(h, datetime!(2026-12-04 10:00 UTC))
            .unwrap()
            .ton,
        "achtung"
    );

    // Der Ordner ist wieder da: Die Aufgabe verschwindet, das Verpasste wird nachgeholt.
    fs::rename(&beiseite, &pfad).unwrap();
    a.ablegen(
        "pause.txt",
        b"kam waehrend der Pause",
        datetime!(2026-12-02 10:00 UTC),
    );
    let bericht = sehen(&a, datetime!(2026-12-04 11:00 UTC));
    assert_eq!(bericht.neu, 1);
    assert!(offene_aufgaben(h).is_empty());
    assert_eq!(namen(h), ["erste.txt", "pause.txt"]);
}

#[test]
fn frist_ist_einstellbar_und_aufgabe_laesst_sich_durch_ausschalten_beantworten() {
    let a = aufbau();
    let h = &a.t.h;
    fs::remove_dir(a.ordner.path()).unwrap();
    ordner::einstellung_setzen(h, "ordner.melden_nach_tagen", "1", EIN).unwrap();
    sehen(&a, datetime!(2026-11-30 12:00 UTC));
    ordner::aufgaben_aktualisieren(h, date!(2026 - 11 - 30)).unwrap();
    assert!(offene_aufgaben(h).is_empty());
    ordner::aufgaben_aktualisieren(h, date!(2026 - 12 - 01)).unwrap();
    let aufgabe = offene_aufgaben(h);
    assert_eq!(aufgabe.len(), 1);
    assert_eq!(
        aufgabe[0].titel,
        "Der beobachtete Ordner wurde noch nie erreicht"
    );
    assert_eq!(aufgabe[0].antworten[0].text, "Beobachten ausschalten");
    aufgaben::beantworten(
        h,
        aufgabe[0].id,
        Some("ausschalten"),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    assert!(!ordner::ansicht(h, EIN).unwrap().aktiv);
    assert!(
        ordner::auftrag(h, datetime!(2026-12-05 12:00 UTC), true)
            .unwrap()
            .is_none()
    );
    ordner::aufgaben_aktualisieren(h, date!(2026 - 12 - 06)).unwrap();
    assert!(offene_aufgaben(h).is_empty());
}

#[test]
fn fund_fuer_einen_anderen_stand_wird_verworfen() {
    let a = aufbau();
    let h = &a.t.h;
    a.ablegen("zettel.txt", b"ein Zettel", EIN + Duration::minutes(1));
    let auftrag = |jetzt| ordner::auftrag(h, jetzt, true).unwrap().unwrap();

    // Inzwischen ausgeschaltet.
    let fund = ordner::nachsehen_mit(&auftrag(EIN + Duration::minutes(5)), || ());
    ordner::einstellung_setzen(h, "ordner.aktiv", "nein", EIN + Duration::minutes(5)).unwrap();
    let bericht = ordner::eintragen(h, fund, EIN + Duration::minutes(6)).unwrap();
    assert_eq!(
        bericht.text,
        "Nichts eingetragen: Die Einstellungen haben sich inzwischen geändert."
    );
    assert!(namen(h).is_empty());

    // Inzwischen ein anderer Ordner gewählt: Dort zählt erst, was ab dann dazukommt.
    ordner::einstellung_setzen(h, "ordner.aktiv", "ja", EIN + Duration::minutes(7)).unwrap();
    a.ablegen(
        "zweiter.txt",
        b"noch ein Zettel",
        EIN + Duration::minutes(8),
    );
    let fund = ordner::nachsehen_mit(&auftrag(EIN + Duration::minutes(9)), || ());
    assert_eq!(fund.dateien.len(), 1);
    let anderer = tempfile::tempdir().unwrap();
    ordner::einstellung_setzen(
        h,
        "ordner.pfad",
        anderer.path().to_str().unwrap(),
        EIN + Duration::minutes(10),
    )
    .unwrap();
    assert_eq!(
        ordner::eintragen(h, fund, EIN + Duration::minutes(11))
            .unwrap()
            .neu,
        0
    );
    assert!(namen(h).is_empty());
    fs::write(anderer.path().join("alt-im-neuen.txt"), b"lag dort schon").unwrap();
    zeit_setzen(&anderer.path().join("alt-im-neuen.txt"), EIN);
    assert_eq!(
        ordner::jetzt_nachsehen(h, EIN + Duration::minutes(12), true)
            .unwrap()
            .unwrap()
            .neu,
        0
    );
}

#[test]
fn nur_zum_ansehen_geoeffnet_wird_nichts_uebernommen() {
    let a = aufbau();
    a.ablegen("zettel.txt", b"ein Zettel", EIN + Duration::minutes(1));
    let pfad = a.t.h.speicherort().to_path_buf();
    let Aufbau { t, ordner: _ordner } = a;
    drop(t.h);
    let h = Haushalt::oeffnen(&pfad, "erfunden-123", true).unwrap();
    assert!(
        ordner::auftrag(&h, EIN + Duration::minutes(5), true)
            .unwrap()
            .is_none()
    );
    assert!(ordner::ansicht(&h, EIN).unwrap().nur_lesen);
    ordner::aufgaben_aktualisieren(&h, date!(2026 - 12 - 10)).unwrap();
}
