//! Eingang (AP2): Dokumente aufnehmen, Kontoauszüge aus PDF lesen und buchen, Rückfragen.
//! Alle PDFs sind erfunden (werkzeuge/testdaten/eingang_pdfs.py) und passen zum Beispielhaushalt.

use kern::datei::Quelle;
use kern::{Cent, Fehler, Haushalt, aufgaben, beispiel, eingang, rechnen, sicherung};
use rusqlite::Connection;
use std::io::Read;
use std::rc::Rc;
use time::macros::date;

const STADTKASSE: &[u8] = include_bytes!("daten/eingang/stadtkasse-2026-12.pdf");
const ZWEITSCHRIFT: &[u8] = include_bytes!("daten/eingang/stadtkasse-2026-12-zweitschrift.pdf");
const ABWEICHUNG: &[u8] = include_bytes!("daten/eingang/stadtkasse-2026-12-abweichung.pdf");
const UNBEKANNTES_KONTO: &[u8] = include_bytes!("daten/eingang/stadtkasse-unbekanntes-konto.pdf");
const DIREKTBANK: &[u8] = include_bytes!("daten/eingang/direktbank-2026-12.pdf");
const MUSTERBANK: &[u8] = include_bytes!("daten/eingang/musterbank-2026-12.pdf");
const RECHNUNG: &[u8] = include_bytes!("daten/eingang/rechnung-druckerei.pdf");
const SCAN: &[u8] = include_bytes!("daten/eingang/scan-ohne-text.pdf");

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    (dir, h)
}

thread_local! {
    static ZWEITE_VERBINDUNG: std::cell::RefCell<Option<(std::path::PathBuf, Rc<Connection>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Zweite Verbindung zur selben Haushaltsdatei, um in den Tests direkt in die Tabellen zu sehen.
fn db(h: &Haushalt) -> Rc<Connection> {
    ZWEITE_VERBINDUNG.with(|zelle| {
        let mut zelle = zelle.borrow_mut();
        if let Some((pfad, verbindung)) = zelle.as_ref()
            && pfad == h.speicherort()
        {
            return verbindung.clone();
        }
        let verbindung = Connection::open(h.speicherort()).unwrap();
        verbindung
            .pragma_update(None, "key", beispiel::PASSPHRASE)
            .unwrap();
        let verbindung = Rc::new(verbindung);
        *zelle = Some((h.speicherort().to_path_buf(), verbindung.clone()));
        verbindung
    })
}

fn zahl(h: &Haushalt, sql: &str) -> i64 {
    db(h).query_row(sql, [], |r| r.get(0)).unwrap()
}

fn konto(h: &Haushalt, name: &str) -> i64 {
    db(h)
        .query_row("SELECT id FROM konto WHERE name = ?1", [name], |r| r.get(0))
        .unwrap()
}

/// Umsätze eines Kontos im Dezember 2026: (Datum, Cent, Gegenpartei, Zweck, Stufe).
fn dezember(h: &Haushalt, konto_id: i64) -> Vec<(String, i64, String, String, String)> {
    let verbindung = db(h);
    let mut stmt = verbindung
        .prepare(
            "SELECT datum, betrag_cent, gegenpartei, verwendungszweck, stufe FROM umsatz
             WHERE konto_id = ?1 AND datum >= '2026-12-01' ORDER BY id",
        )
        .unwrap();
    stmt.query_map([konto_id], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn nachweis(h: &Haushalt, konto_id: i64) -> Option<(String, i64)> {
    db(h)
        .query_row(
            "SELECT bis, endsaldo_cent FROM nachweis WHERE konto_id = ?1 ORDER BY bis DESC LIMIT 1",
            [konto_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()
}

fn zeile(h: &Haushalt, dokument_id: i64) -> eingang::DokumentZeile {
    eingang::ansicht(h)
        .unwrap()
        .dokumente
        .into_iter()
        .find(|d| d.id == dokument_id)
        .unwrap()
}

/// Offene Rückfragen des Eingangs zu einem Dokument.
fn rueckfragen(h: &Haushalt, dokument_id: i64) -> Vec<aufgaben::Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| {
            a.art.starts_with("eingang.") && a.bezug.as_ref().is_some_and(|b| b.id == dokument_id)
        })
        .collect()
}

#[test]
fn abnahmefall_1_derselbe_auszug_zweimal_bucht_nichts_doppelt() {
    let (_d, h) = haushalt();
    let gem = konto(&h, "Gemeinschaftskonto");
    let dokumente_vorher = zahl(&h, "SELECT count(*) FROM dokument");

    let erst = eingang::aufnehmen(&h, STADTKASSE, "stadtkasse-2026-12.pdf").unwrap();
    assert_eq!(
        (erst.status.as_str(), erst.art.as_str()),
        ("erledigt", "kontoauszug")
    );
    assert!(!erst.schon_da);
    assert!(
        erst.text.contains("6 neue Umsätze, 0 schon vorhanden"),
        "{}",
        erst.text
    );
    let umsaetze = dezember(&h, gem);
    assert_eq!(umsaetze.len(), 6);
    // Zwei echte gleiche Käufe am selben Tag bleiben zwei Buchungen.
    let baecker: Vec<_> = umsaetze.iter().filter(|u| u.2 == "Bäckerei Korn").collect();
    assert_eq!(baecker.len(), 2);
    assert!(baecker.iter().all(|u| u.0 == "2026-12-03" && u.1 == -1_250));

    // Dieselbe Datei noch einmal: Hinweis „schon da“, kein zweites Dokument, keine Buchung.
    let zweit = eingang::aufnehmen(&h, STADTKASSE, "Kopie von stadtkasse.pdf").unwrap();
    assert!(zweit.schon_da);
    assert_eq!(zweit.dokument_id, erst.dokument_id);
    assert!(zweit.text.contains("schon im Eingang"));
    assert_eq!(
        zahl(&h, "SELECT count(*) FROM dokument"),
        dokumente_vorher + 1
    );
    assert_eq!(dezember(&h, gem).len(), 6);

    // Derselbe Auszug als andere Datei (neu von der Bank geholt): neues Dokument, keine neue Buchung.
    let dritt = eingang::aufnehmen(&h, ZWEITSCHRIFT, "stadtkasse-zweitschrift.pdf").unwrap();
    assert!(!dritt.schon_da);
    assert_ne!(dritt.dokument_id, erst.dokument_id);
    assert!(
        dritt.text.contains("0 neue Umsätze, 6 schon vorhanden"),
        "{}",
        dritt.text
    );
    assert_eq!(dezember(&h, gem).len(), 6);
    assert_eq!(
        zahl(&h, "SELECT count(*) FROM dokument"),
        dokumente_vorher + 2
    );
}

#[test]
fn abnahmefall_2_auszug_mit_vorzeichen_am_betrag() {
    let (_d, h) = haushalt();
    let gem = konto(&h, "Gemeinschaftskonto");
    let v = eingang::aufnehmen(&h, STADTKASSE, "stadtkasse-2026-12.pdf").unwrap();
    assert_eq!(v.ton, "gut");
    assert!(
        v.text.starts_with("Gemeinschaftskonto, 30.11.–31.12.2026:"),
        "{}",
        v.text
    );
    assert!(v.text.contains("Saldenprobe stimmt."));
    assert!(
        v.text
            .contains("Kontostand zum 31.12.2026 als Nachweis festgehalten.")
    );

    let u = dezember(&h, gem);
    let betraege: Vec<i64> = u.iter().map(|x| x.1).collect();
    assert_eq!(
        betraege,
        vec![-95_000, -1_250, -1_250, -8_900, 25_000, -4_599]
    );
    assert!(u.iter().all(|x| x.4 == "nachgewiesen"));
    assert_eq!(u[0].2, "Hausverwaltung Beispiel");
    assert_eq!(u[0].3, "Miete Dezember Wohnung 3");
    assert_eq!(u[3].2, "Stadtwerke Beispielstadt");
    let (mandat, glaeubiger): (Option<String>, Option<String>) = db(&h)
        .query_row(
            "SELECT mandatsreferenz, glaeubiger_id FROM umsatz WHERE gegenpartei = 'Stadtwerke Beispielstadt' AND datum = '2026-12-07'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(mandat.as_deref(), Some("SW-4711"));
    assert_eq!(glaeubiger.as_deref(), Some("DE00ZZZ00000000001"));

    // Endsaldo als Nachweis; der Kontostand des Programms ist genau der der Bank.
    let ende = 218_437 - 95_000 - 1_250 - 1_250 - 8_900 + 25_000 - 4_599;
    assert_eq!(nachweis(&h, gem), Some(("2026-12-31".into(), ende)));
    let stand = rechnen::kontostand(&h, gem, date!(2026 - 12 - 31)).unwrap();
    assert_eq!(stand.betrag.cent, ende);

    // Die Herkunft der Umsätze zeigt auf das Original.
    let dokument: i64 = db(&h)
        .query_row(
            "SELECT k.dokument_id FROM umsatz u JOIN herkunft k ON k.id = u.herkunft_id
             WHERE u.konto_id = ?1 AND u.datum = '2026-12-28'",
            [gem],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(dokument, v.dokument_id);

    let z = zeile(&h, v.dokument_id);
    assert_eq!(z.titel, "Kontoauszug Gemeinschaftskonto 12/2026");
    assert_eq!((z.pille.text.as_str(), z.pille.ton), ("gebucht", "gut"));
    assert!(z.rueckfragen.is_empty());
}

#[test]
fn abnahmefall_2_auszug_mit_soll_und_haben_nur_ueber_die_spalte() {
    let (_d, h) = haushalt();
    let tom = konto(&h, "Girokonto Tom");
    let v = eingang::aufnehmen(&h, DIREKTBANK, "direktbank-2026-12.pdf").unwrap();
    assert_eq!(v.status, "erledigt", "{}", v.text);
    assert!(
        v.text.starts_with("Girokonto Tom, 01.12.–31.12.2026:"),
        "{}",
        v.text
    );
    assert!(v.text.contains("8 neue Umsätze"));
    let u = dezember(&h, tom);
    let betraege: Vec<i64> = u.iter().map(|x| x.1).collect();
    assert_eq!(
        betraege,
        vec![
            -4_999, -6_240, -2_350, -30_000, 1_899, -1_799, -8_450, 285_000
        ],
        "Belastung und Gutschrift werden über die Spalte unterschieden, auch auf Seite 2"
    );
    // Kurze Daten ohne Jahr; Buchungstag und Wertstellung getrennt.
    assert_eq!(u[2].0, "2026-12-05");
    let wert: String = db(&h)
        .query_row(
            "SELECT wertstellung FROM umsatz WHERE konto_id = ?1 AND datum = '2026-12-05'",
            [tom],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(wert, "2026-12-04");
    // Der Übertrag am Seitenwechsel gehört weder zu den Umsätzen noch zum Verwendungszweck.
    assert_eq!(u[3].2, "Lena Beispiel");
    assert_eq!(u[3].3, "Anteil Haushalt Dezember");
    assert_eq!(u[7].2, "Werkstatt Beispiel GmbH");
    assert!(u.iter().all(|x| x.4 == "nachgewiesen"));
    let ende = 61_240 - 4_999 - 6_240 - 2_350 - 30_000 + 1_899 - 1_799 - 8_450 + 285_000;
    assert_eq!(nachweis(&h, tom), Some(("2026-12-31".into(), ende)));
    assert_eq!(
        rechnen::kontostand(&h, tom, date!(2026 - 12 - 31))
            .unwrap()
            .betrag
            .cent,
        ende
    );
}

#[test]
fn abnahmefall_2_auszug_mit_s_und_h_und_text_vor_dem_datum() {
    let (_d, h) = haushalt();
    let lena = konto(&h, "Girokonto Lena");
    let v = eingang::aufnehmen(&h, MUSTERBANK, "musterbank-2026-12.pdf").unwrap();
    assert_eq!(v.status, "erledigt", "{}", v.text);
    let u = dezember(&h, lena);
    let betraege: Vec<i64> = u.iter().map(|x| x.1).collect();
    assert_eq!(betraege, vec![-2_345, -1_590, -12_000, 12_000, 190_000]);
    // Buchungsdatum aus der Überschrift, Wertstellung aus der Zeile.
    assert_eq!(u[1].0, "2026-12-02");
    assert_eq!(u[1].2, "Parkhaus Am Wall");
    assert_eq!(u[2].3, "Rechnung 2026-331 Zahnreinigung");
    assert!(u.iter().all(|x| x.4 == "nachgewiesen"));
    let ende = 104_615 - 2_345 - 1_590 - 12_000 + 12_000 + 190_000;
    assert_eq!(nachweis(&h, lena), Some(("2026-12-31".into(), ende)));
    assert_eq!(
        rechnen::kontostand(&h, lena, date!(2026 - 12 - 31))
            .unwrap()
            .betrag
            .cent,
        ende
    );
}

#[test]
fn abnahmefall_2_gegenprobe_saldenprobe_stimmt_nicht_dann_wird_gefragt() {
    let (_d, h) = haushalt();
    let gem = konto(&h, "Gemeinschaftskonto");
    let nachweis_vorher = nachweis(&h, gem);
    let v = eingang::aufnehmen(&h, ABWEICHUNG, "stadtkasse-abweichung.pdf").unwrap();
    assert_eq!((v.status.as_str(), v.ton), ("rueckfrage", "achtung"));
    assert!(
        v.text
            .contains("laut Bank 1.000,00 €, gerechnet 1.324,38 €"),
        "{}",
        v.text
    );
    assert!(v.text.contains("noch nichts gebucht"));
    assert!(
        dezember(&h, gem).is_empty(),
        "ohne stimmende Saldenprobe wird nicht von selbst gebucht"
    );

    let fragen = rueckfragen(&h, v.dokument_id);
    assert_eq!(fragen.len(), 1);
    assert_eq!(fragen[0].art, "eingang.saldenprobe");
    assert!(fragen[0].wichtig);
    let z = zeile(&h, v.dokument_id);
    assert_eq!(z.pille.text, "Rückfrage");
    assert_eq!(z.rueckfragen[0].antworten.len(), 2);

    // „Trotzdem buchen“: gebucht, aber nicht nachgewiesen und ohne neuen Nachweis.
    aufgaben::beantworten(&h, fragen[0].id, Some("buchen"), Quelle::Hand).unwrap();
    let u = dezember(&h, gem);
    assert_eq!(u.len(), 6);
    assert!(u.iter().all(|x| x.4 == "gebucht"));
    assert_eq!(nachweis(&h, gem), nachweis_vorher);
    assert!(rueckfragen(&h, v.dokument_id).is_empty());
    // Die Abweichung bleibt als wichtige Aufgabe sichtbar, bis sie jemand klärt.
    let z = zeile(&h, v.dokument_id);
    assert_eq!(
        (z.pille.text.as_str(), z.pille.ton),
        ("Saldenprobe prüfen", "achtung")
    );
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .any(|a| a.art == "auszug.saldenprobe" && a.wichtig)
    );
}

#[test]
fn saldenprobe_stimmt_nicht_und_nicht_buchen_legt_nur_ab() {
    let (_d, h) = haushalt();
    let v = eingang::aufnehmen(&h, ABWEICHUNG, "stadtkasse-abweichung.pdf").unwrap();
    let frage = rueckfragen(&h, v.dokument_id).remove(0);
    aufgaben::beantworten(&h, frage.id, Some("nicht"), Quelle::Hand).unwrap();
    assert!(dezember(&h, konto(&h, "Gemeinschaftskonto")).is_empty());
    let z = zeile(&h, v.dokument_id);
    assert_eq!(z.pille.text, "abgelegt");
    assert!(z.ergebnis.contains("nicht gebucht"), "{}", z.ergebnis);
    assert!(rueckfragen(&h, v.dokument_id).is_empty());
}

#[test]
fn abnahmefall_4_rueckfrage_dokumentart_mit_ein_klick_antwort() {
    let (_d, h) = haushalt();
    let v = eingang::aufnehmen(&h, RECHNUNG, "rechnung-druckerei.pdf").unwrap();
    assert_eq!(
        (v.status.as_str(), v.art.as_str()),
        ("rueckfrage", "unbekannt")
    );
    let fragen = rueckfragen(&h, v.dokument_id);
    assert_eq!(fragen.len(), 1);
    assert_eq!(fragen[0].art, "eingang.dokumentart");
    let texte: Vec<&str> = fragen[0]
        .antworten
        .iter()
        .map(|a| a.text.as_str())
        .collect();
    assert_eq!(
        texte,
        vec![
            "Kontoauszug",
            "Kassenbon",
            "Rechnung",
            "Garantieschein",
            "Vertrag oder Versicherung",
            "Steuerbeleg oder Bescheinigung",
            "Nebenkostenabrechnung",
            "Foto eines Zählerstands",
            "Sonstiges"
        ]
    );
    // Der gelesene Text liegt am Dokument (für die spätere Suche).
    let text: String = db(&h)
        .query_row(
            "SELECT text FROM dokument WHERE id = ?1",
            [v.dokument_id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(text.contains("Rechnung Nr. 2026-118"));

    // Eine Antwort, die nicht zur Frage gehört, wird abgelehnt.
    assert!(aufgaben::beantworten(&h, fragen[0].id, Some("quatsch"), Quelle::Hand).is_err());

    aufgaben::beantworten(&h, fragen[0].id, Some("rechnung"), Quelle::Hand).unwrap();
    let z = zeile(&h, v.dokument_id);
    assert_eq!(z.art, "rechnung");
    assert_eq!(
        (z.pille.text.as_str(), z.pille.ton),
        ("abgelegt", "neutral")
    );
    assert!(z.ergebnis.starts_with("Als Rechnung abgelegt."));
    assert!(z.unter.starts_with("Rechnung · "));
    assert!(rueckfragen(&h, v.dokument_id).is_empty());
}

#[test]
fn abnahmefall_4_nach_der_antwort_laufen_die_uebrigen_schritte() {
    let (_d, h) = haushalt();
    let bar = konto(&h, "Bargeld");
    // Ein Auszug ohne das Wort „Kontoauszug“ und ohne IBAN: nicht sicher genug, also erst fragen.
    let zeilen: Vec<String> = [
        "Erfundene Kasse",
        "Anfangssaldo                         100,00",
        "02.12.2026  Wochenmarkt              -12,00",
        "09.12.2026  Wochenmarkt              -15,50",
        "Endsaldo                              72,50",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let pdf = eingang::pdf::einfaches_pdf(&zeilen);
    let v = eingang::aufnehmen(&h, &pdf, "kasse.pdf").unwrap();
    assert_eq!(v.status, "rueckfrage");
    let frage = rueckfragen(&h, v.dokument_id).remove(0);
    assert_eq!(frage.art, "eingang.dokumentart");

    // Antwort „Kontoauszug“ → wird gelesen; das Konto ist unbekannt → nächste Rückfrage.
    aufgaben::beantworten(&h, frage.id, Some("kontoauszug"), Quelle::Hand).unwrap();
    let fragen = rueckfragen(&h, v.dokument_id);
    assert_eq!(fragen.len(), 1);
    assert_eq!(fragen[0].art, "eingang.konto_zuordnen");
    assert!(fragen[0].text.contains("2 Umsätze"), "{}", fragen[0].text);
    assert_eq!(zeile(&h, v.dokument_id).art, "kontoauszug");
    assert!(dezember(&h, bar).is_empty());

    // Antwort „Bargeld“ → gebucht, Saldenprobe stimmt, nachgewiesen.
    let antwort = format!("konto:{bar}");
    assert!(
        fragen[0]
            .antworten
            .iter()
            .any(|a| a.kennung == antwort && a.text.starts_with("Bargeld"))
    );
    aufgaben::beantworten(&h, fragen[0].id, Some(&antwort), Quelle::Hand).unwrap();
    let u = dezember(&h, bar);
    assert_eq!(
        u.iter().map(|x| x.1).collect::<Vec<_>>(),
        vec![-1_200, -1_550]
    );
    assert!(u.iter().all(|x| x.4 == "nachgewiesen"));
    assert_eq!(nachweis(&h, bar), Some(("2026-12-09".into(), 7_250)));
    let z = zeile(&h, v.dokument_id);
    assert_eq!(z.pille.text, "gebucht");
    assert!(z.rueckfragen.is_empty());
    assert!(rueckfragen(&h, v.dokument_id).is_empty());
}

#[test]
fn scan_ohne_text_wird_abgelegt_und_ehrlich_gemeldet() {
    let (_d, h) = haushalt();
    let umsaetze_vorher = zahl(&h, "SELECT count(*) FROM umsatz");
    let v = eingang::aufnehmen(&h, SCAN, "scan.pdf").unwrap();
    assert_eq!(v.status, "rueckfrage");
    assert!(v.text.contains("keinen lesbaren Text"), "{}", v.text);
    let frage = rueckfragen(&h, v.dokument_id).remove(0);
    aufgaben::beantworten(&h, frage.id, Some("kontoauszug"), Quelle::Hand).unwrap();
    let z = zeile(&h, v.dokument_id);
    assert_eq!(
        (z.pille.text.as_str(), z.pille.ton),
        ("nicht gelesen", "achtung")
    );
    assert!(z.ergebnis.contains("Es wurde nichts gebucht."));
    assert!(z.erneut_moeglich);
    assert_eq!(zahl(&h, "SELECT count(*) FROM umsatz"), umsaetze_vorher);
}

#[test]
fn unbekanntes_konto_wird_erfragt_und_die_iban_gemerkt() {
    let (_d, h) = haushalt();
    let bar = konto(&h, "Bargeld");
    let umsaetze_vorher = zahl(&h, "SELECT count(*) FROM umsatz");
    let v = eingang::aufnehmen(&h, UNBEKANNTES_KONTO, "anderes-konto.pdf").unwrap();
    assert_eq!(v.status, "rueckfrage");
    assert!(
        v.text.contains("IBAN DE00 9999 0000 0000 7777 07"),
        "{}",
        v.text
    );
    assert_eq!(zahl(&h, "SELECT count(*) FROM umsatz"), umsaetze_vorher);
    let frage = rueckfragen(&h, v.dokument_id).remove(0);
    assert_eq!(frage.art, "eingang.konto_zuordnen");
    // Antworten: alle sechs Konten des Beispielhaushalts und „Nicht buchen“.
    assert_eq!(frage.antworten.len(), 7);
    assert_eq!(frage.antworten[0].text, "Gemeinschaftskonto · Sparkasse");
    assert!(zeile(&h, v.dokument_id).erneut_moeglich);

    // Noch einmal versuchen ändert nichts, solange das Konto fehlt – und fragt nicht doppelt.
    let nochmal = eingang::erneut_versuchen(&h, v.dokument_id).unwrap();
    assert_eq!(nochmal.status, "rueckfrage");
    assert_eq!(rueckfragen(&h, v.dokument_id).len(), 1);

    aufgaben::beantworten(&h, frage.id, Some(&format!("konto:{bar}")), Quelle::Hand).unwrap();
    assert_eq!(dezember(&h, bar).len(), 6);
    let iban: String = db(&h)
        .query_row("SELECT iban FROM konto WHERE id = ?1", [bar], |r| r.get(0))
        .unwrap();
    assert_eq!(iban, "DE00 9999 0000 0000 7777 07");
    assert_eq!(
        zeile(&h, v.dokument_id).titel,
        "Kontoauszug Bargeld 12/2026"
    );
}

#[test]
fn konto_spaeter_angelegt_dann_hilft_noch_einmal_versuchen() {
    let (_d, h) = haushalt();
    let v = eingang::aufnehmen(&h, UNBEKANNTES_KONTO, "anderes-konto.pdf").unwrap();
    assert_eq!(rueckfragen(&h, v.dokument_id).len(), 1);
    let bar = konto(&h, "Bargeld");
    db(&h)
        .execute(
            "UPDATE konto SET iban = 'DE00999900000000777707' WHERE id = ?1",
            [bar],
        )
        .unwrap();
    let nochmal = eingang::erneut_versuchen(&h, v.dokument_id).unwrap();
    assert_eq!(nochmal.status, "erledigt", "{}", nochmal.text);
    assert_eq!(dezember(&h, bar).len(), 6);
    assert!(
        rueckfragen(&h, v.dokument_id).is_empty(),
        "die Rückfrage hat sich erledigt"
    );
}

#[test]
fn rueckfrage_ohne_antwort_abgehakt_bucht_nichts() {
    let (_d, h) = haushalt();
    let umsaetze_vorher = zahl(&h, "SELECT count(*) FROM umsatz");
    let v = eingang::aufnehmen(&h, UNBEKANNTES_KONTO, "anderes-konto.pdf").unwrap();
    let frage = rueckfragen(&h, v.dokument_id).remove(0);
    aufgaben::beantworten(&h, frage.id, None, Quelle::Hand).unwrap();
    assert_eq!(zahl(&h, "SELECT count(*) FROM umsatz"), umsaetze_vorher);
    assert_eq!(zeile(&h, v.dokument_id).pille.text, "abgelegt");
}

#[test]
fn original_bleibt_abrufbar_und_liegt_in_der_sicherung() {
    let (dir, h) = haushalt();
    let v = eingang::aufnehmen(&h, STADTKASSE, "Stadtkasse 2026/12.pdf").unwrap();
    let (name, inhalt) = eingang::original(&h, v.dokument_id).unwrap();
    assert_eq!(name, "Stadtkasse 2026/12.pdf");
    assert_eq!(inhalt, STADTKASSE);

    let ziel = dir.path().join("sicherung");
    let zip = sicherung::erstellen(&h, beispiel::PASSPHRASE, &ziel).unwrap();
    let mut archiv = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
    let anfang = format!("originale/{}-", v.dokument_id);
    let name = (0..archiv.len())
        .filter_map(|i| archiv.name_for_index(i)?.ok().map(|n| n.to_string()))
        .find(|n| n.starts_with(&anfang))
        .expect("Original liegt unter originale/");
    assert!(name.ends_with(".pdf"), "{name}");
    let mut gesichert = Vec::new();
    archiv
        .by_name_decrypt(&name, beispiel::PASSPHRASE.as_bytes())
        .unwrap()
        .read_to_end(&mut gesichert)
        .unwrap();
    assert_eq!(gesichert, STADTKASSE);
    assert!(
        sicherung::pruefen(&zip, beispiel::PASSPHRASE)
            .unwrap()
            .in_ordnung
    );
}

#[test]
fn export_geht_an_den_import_und_das_original_bleibt() {
    let (_d, h) = haushalt();
    let csv = "Buchungstag;Betrag;Verwendungszweck\n01.12.2026;-1,00;Erfundener Test\n";
    let v = eingang::aufnehmen(&h, csv.as_bytes(), "umsaetze.csv").unwrap();
    // Was der Import daraus macht, prüft AP1. Hier zählt: aufgenommen, nicht hängen geblieben.
    assert_ne!(v.status, "neu");
    assert_eq!(
        eingang::original(&h, v.dokument_id).unwrap().1,
        csv.as_bytes()
    );
    assert!(!v.text.is_empty());
}

#[test]
fn leere_datei_ordner_und_nur_lesen_werden_verstaendlich_abgelehnt() {
    let (dir, h) = haushalt();
    let vorher = zahl(&h, "SELECT count(*) FROM dokument");
    let fehler = eingang::aufnehmen(&h, b"", "leer.pdf").unwrap_err();
    assert!(fehler.to_string().contains("ist leer"));
    let fehler = eingang::aufnehmen_von_pfad(&h, dir.path()).unwrap_err();
    assert!(fehler.to_string().contains("ist ein Ordner"));
    let fehler =
        eingang::aufnehmen_von_pfad(&h, &dir.path().join("gibt-es-nicht.pdf")).unwrap_err();
    assert!(fehler.to_string().contains("ließ sich nicht lesen"));
    assert_eq!(zahl(&h, "SELECT count(*) FROM dokument"), vorher);

    let pfad = h.speicherort().to_path_buf();
    drop(h);
    let nur_lesen = Haushalt::oeffnen(&pfad, beispiel::PASSPHRASE, true).unwrap();
    assert!(matches!(
        eingang::aufnehmen(&nur_lesen, RECHNUNG, "rechnung.pdf"),
        Err(Fehler::NurLesen)
    ));
    assert!(eingang::ansicht(&nur_lesen).unwrap().nur_lesen);
}

#[test]
fn datei_von_der_festplatte_und_liste_neueste_zuerst() {
    let (dir, h) = haushalt();
    let pfad = dir.path().join("musterbank-2026-12.pdf");
    std::fs::write(&pfad, MUSTERBANK).unwrap();
    let a = eingang::aufnehmen_zum(
        &h,
        RECHNUNG,
        "rechnung.pdf",
        time::macros::datetime!(2027-01-02 12:00 UTC),
    )
    .unwrap();
    let b = eingang::aufnehmen_von_pfad(&h, &pfad).unwrap();
    assert_eq!(b.dateiname, "musterbank-2026-12.pdf");
    let ansicht = eingang::ansicht(&h).unwrap();
    // „Jetzt“ liegt in dieser Umgebung nach dem 02.01.2027? Nicht sicher – deshalb nur die Reihenfolge prüfen.
    let stelle = |id| ansicht.dokumente.iter().position(|d| d.id == id).unwrap();
    let (sa, sb) = (stelle(a.dokument_id), stelle(b.dokument_id));
    let eingegangen = |id: i64| -> String {
        db(&h)
            .query_row(
                "SELECT eingegangen FROM dokument WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert_eq!(
        sa < sb,
        eingegangen(a.dokument_id) > eingegangen(b.dokument_id)
    );
    assert!(ansicht.dokumente[sa].unter.contains("02.01.2027"));
    assert!(
        ansicht.zusammenfassung.contains("wartet auf eine Antwort")
            || ansicht.zusammenfassung.contains("warten auf eine Antwort")
    );
    let _ = Cent::new(0);
}

#[test]
fn anbindung_gibt_quelle_text_und_art_mit() {
    let (_ordner, h) = haushalt();
    let mit = eingang::Mitgegeben {
        quelle: "paperless".into(),
        text: Some("Spendenbescheinigung über 50,00 € (erfunden)".into()),
        art: Some("steuer".into()),
    };
    let zeit = time::macros::datetime!(2026-11-20 10:00 UTC);
    let v = eingang::aufnehmen_mit(&h, b"erfundener Inhalt", "spende.txt", zeit, &mit).unwrap();
    assert!(!v.schon_da);
    let d = db(&h);
    let (quelle, art, text): (String, String, String) = d
        .query_row(
            "SELECT quelle, art, text FROM dokument WHERE id = ?1",
            [v.dokument_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(quelle, "paperless");
    assert_eq!(art, "steuer");
    assert!(text.contains("Spendenbescheinigung"));
    // Zweites Mal: nichts doppelt.
    let noch = eingang::aufnehmen_mit(&h, b"erfundener Inhalt", "spende.txt", zeit, &mit).unwrap();
    assert!(noch.schon_da);
    assert_eq!(noch.dokument_id, v.dokument_id);
}
