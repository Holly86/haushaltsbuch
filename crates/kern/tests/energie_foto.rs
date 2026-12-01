//! U2 · Zählerstand per Foto (docs/PLAN-SCHRITT-5.md). Die Texterkennung gibt es unter Linux nicht:
//! Der „erkannte“ Text kommt hier über `eingang::Mitgegeben` herein. Alle Daten sind erfunden.

use kern::aufgaben::{self, Aufgabe};
use kern::eingang::{self, Mitgegeben};
use kern::energie::{self, ZaehlerEingabe};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
use kern::{Haushalt, einstellungen};
use std::cell::RefCell;
use std::rc::Rc;
use time::OffsetDateTime;
use time::macros::{date, datetime};

const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";
/// Das erfundene Beispielfoto (Stromzähler „1ESY 0012 3456“, aufgenommen am 30.11.2026 08:15).
const BEISPIELFOTO: &[u8] = include_bytes!("../src/energie/beispiel-zaehlerfoto.jpg");

struct T {
    _ordner: tempfile::TempDir,
    h: Haushalt,
    strom: i64,
}

fn haushalt() -> T {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, date!(2026 - 11 - 30)).unwrap();
    let strom = zaehler(&h, "strom", "Strom Wohnung", "1ESY 0012 3456");
    for (tag, stand) in [("01.10.2026", "43.290"), ("28.11.2026", "43.920")] {
        energie::ablesung_erfassen(&h, strom, tag, stand).unwrap();
    }
    T {
        _ordner: ordner,
        h,
        strom,
    }
}

fn zaehler(h: &Haushalt, art: &str, name: &str, nummer: &str) -> i64 {
    energie::zaehler_speichern(
        h,
        &ZaehlerEingabe {
            id: None,
            art: art.into(),
            name: name.into(),
            nummer: nummer.into(),
            einheit: String::new(),
            anbieter: "Stadtwerke Beispiel".into(),
            abrechnung_von: "01.01.2026".into(),
            abrechnung_bis: "31.12.2026".into(),
        },
    )
    .unwrap()
}

/// Ein kleines JPEG mit Aufnahmedatum (EXIF), `nr` macht die Datei einzigartig.
fn jpeg(aufnahme: Option<&str>, nr: u8) -> Vec<u8> {
    let mut j = vec![0xFF, 0xD8];
    if let Some(datum) = aufnahme {
        let mut text = datum.as_bytes().to_vec();
        text.push(0);
        let mut tiff: Vec<u8> = b"II".to_vec();
        tiff.extend(42u16.to_le_bytes());
        tiff.extend(8u32.to_le_bytes());
        tiff.extend(1u16.to_le_bytes());
        tiff.extend(0x8769u16.to_le_bytes());
        tiff.extend(4u16.to_le_bytes());
        tiff.extend(1u32.to_le_bytes());
        tiff.extend(26u32.to_le_bytes());
        tiff.extend(0u32.to_le_bytes());
        tiff.extend(1u16.to_le_bytes());
        tiff.extend(0x9003u16.to_le_bytes());
        tiff.extend(2u16.to_le_bytes());
        tiff.extend((text.len() as u32).to_le_bytes());
        tiff.extend(44u32.to_le_bytes());
        tiff.extend(0u32.to_le_bytes());
        tiff.extend(text);
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend(tiff);
        j.extend([0xFF, 0xE1]);
        j.extend(((app1.len() + 2) as u16).to_be_bytes());
        j.extend(app1);
    }
    j.extend([0xFF, 0xFE, 0x00, 0x03, nr]); // Kommentar-Abschnitt: macht die Datei einzigartig
    j.extend([0xFF, 0xD9]);
    j
}

fn ablegen(h: &Haushalt, inhalt: &[u8], text: &str, zeit: OffsetDateTime) -> eingang::Verarbeitung {
    eingang::aufnehmen_mit(
        h,
        inhalt,
        "zaehler.jpg",
        zeit,
        &Mitgegeben {
            quelle: String::new(),
            text: Some(text.into()),
            art: Some("zaehler".into()),
        },
    )
    .unwrap()
}

fn rueckfrage(h: &Haushalt, dokument_id: i64) -> Option<Aufgabe> {
    aufgaben::offene(h).unwrap().into_iter().find(|a| {
        a.art == energie::ART_FOTO && a.bezug.as_ref().is_some_and(|b| b.id == dokument_id)
    })
}

fn antworten(a: &Aufgabe) -> Vec<(String, String)> {
    a.antworten
        .iter()
        .map(|x| (x.kennung.clone(), x.text.clone()))
        .collect()
}

/// (Datum, Stand, Foto?) aller Ablesungen des Zählers, neueste zuerst.
fn ablesungen(h: &Haushalt, zaehler_id: i64) -> Vec<(String, String, Option<i64>)> {
    energie::ansicht(h, date!(2026 - 11 - 30))
        .unwrap()
        .zaehler
        .into_iter()
        .find(|z| z.id == zaehler_id)
        .unwrap()
        .ablesungen
        .into_iter()
        .map(|a| (a.datum, a.stand, a.foto))
        .collect()
}

const EINDEUTIG: &str =
    "Stadtwerke Beispiel\nZähler-Nr. 1ESY 0012 3456\n043935 5 kWh\n10000 Imp/kWh  230 V  50 Hz";

#[test]
fn eindeutig_gelesen_ablesung_mit_foto_als_beleg() {
    let t = haushalt();
    let v = ablegen(
        &t.h,
        &jpeg(Some("2026:11:30 08:15:00"), 1),
        EINDEUTIG,
        datetime!(2026-11-30 18:00 UTC),
    );
    assert_eq!(v.status, "erledigt");
    assert!(
        v.text.contains(
            "Zählerstand 43.935,5 kWh vom 30.11.2026 (Aufnahmedatum des Fotos) bei „Strom Wohnung“ eingetragen; das Foto ist der Beleg."
        ),
        "{}",
        v.text
    );
    assert_eq!(rueckfrage(&t.h, v.dokument_id), None);
    let a = ablesungen(&t.h, t.strom);
    assert_eq!(
        a[0],
        (
            "30.11.2026".into(),
            "43.935,5 kWh".into(),
            Some(v.dokument_id)
        )
    );
    assert_eq!(a[1].2, None);
    // Das Ergebnis für das Panel beim Zähler und die Ansicht des Fotos
    let e = energie::zaehlerfoto::ergebnis(&t.h, v.dokument_id).unwrap();
    assert_eq!(
        (e.ton, e.zaehler_id, e.rueckfrage.is_none()),
        ("gut", Some(t.strom), true)
    );
    let f = energie::foto_ansicht(&t.h, v.dokument_id).unwrap();
    assert!(
        f.bild
            .as_deref()
            .unwrap()
            .starts_with("data:image/jpeg;base64,/9j/")
    );
    let angaben: Vec<(String, String)> = f.angaben.into_iter().map(|a| (a.name, a.wert)).collect();
    assert_eq!(
        angaben[0],
        ("Aufgenommen".into(), "30.11.2026 (laut Foto)".into())
    );
    assert_eq!(
        angaben[2],
        ("Ablesung".into(), "43.935,5 kWh am 30.11.2026".into())
    );
}

#[test]
fn zwei_moegliche_staende_rueckfrage_mit_beiden_vorschlaegen() {
    let t = haushalt();
    let v = ablegen(
        &t.h,
        &jpeg(None, 2),
        "Zähler 1ESY 0012 3456\n43935,5\n43941,0",
        datetime!(2026-11-30 18:00 UTC),
    );
    let a = rueckfrage(&t.h, v.dokument_id).expect("Rückfrage");
    assert_eq!(a.titel, "Zählerfoto: Stand für „Strom Wohnung“ prüfen");
    assert_eq!(
        a.text,
        "Foto vom 30.11.2026 für „Strom Wohnung“: Mehrere Zahlen kommen als Stand in Frage: 43.935,5 kWh, 43.941 kWh. Welcher Stand stimmt?"
    );
    assert_eq!(
        antworten(&a),
        vec![
            ("stand:43935500".into(), "43.935,5 kWh".into()),
            ("stand:43941000".into(), "43.941 kWh".into()),
            ("selbst".into(), "Selbst eintragen".into()),
        ]
    );
    assert_eq!(ablesungen(&t.h, t.strom).len(), 2);
    // Ein Klick: eingetragen, Eingang zeigt den neuen Satz, keine Rückfrage mehr.
    let e = energie::foto_antworten(&t.h, a.id, "stand:43935500").unwrap();
    assert_eq!(e.ton, "gut");
    assert!(e.satz.contains("nach Rückfrage eingetragen"), "{}", e.satz);
    assert!(
        e.satz
            .contains("(Eingangstag; im Foto stand kein Aufnahmedatum)")
    );
    assert_eq!(rueckfrage(&t.h, v.dokument_id), None);
    assert_eq!(
        ablesungen(&t.h, t.strom)[0],
        (
            "30.11.2026".into(),
            "43.935,5 kWh".into(),
            Some(v.dokument_id)
        )
    );
    let zeile = eingang::ansicht(&t.h)
        .unwrap()
        .dokumente
        .into_iter()
        .find(|d| d.id == v.dokument_id)
        .unwrap();
    assert!(
        zeile.ergebnis.contains("nach Rückfrage eingetragen"),
        "{}",
        zeile.ergebnis
    );
}

#[test]
fn zaehlernummer_passt_zu_keinem_zaehler_rueckfrage_zaehler_waehlen() {
    let t = haushalt();
    let gas = zaehler(&t.h, "gas", "Gas Keller", "GZ 4711 0815");
    let v = ablegen(
        &t.h,
        &jpeg(None, 3),
        "Zähler-Nr. 1ESY 0099 8877\n043935 5 kWh",
        datetime!(2026-11-30 18:00 UTC),
    );
    let a = rueckfrage(&t.h, v.dokument_id).expect("Rückfrage");
    assert_eq!(a.titel, "Zählerfoto: welcher Zähler?");
    assert!(
        a.text.contains(
            "Die Zählernummer „1ESY 0099 8877“ im Foto passt zu keinem eingetragenen Zähler."
        ),
        "{}",
        a.text
    );
    assert_eq!(
        antworten(&a),
        vec![
            (
                format!("zaehler:{}", t.strom),
                "Strom Wohnung · Zähler 1ESY 0012 3456".into()
            ),
            (
                format!("zaehler:{gas}"),
                "Gas Keller · Zähler GZ 4711 0815".into()
            ),
            ("selbst".into(), "Selbst eintragen".into()),
        ]
    );
    // Zähler gewählt → der Stand ist eindeutig → eingetragen.
    let e = energie::foto_antworten(&t.h, a.id, &format!("zaehler:{}", t.strom)).unwrap();
    assert_eq!(e.ton, "gut", "{}", e.satz);
    assert_eq!(rueckfrage(&t.h, v.dokument_id), None);
    assert_eq!(ablesungen(&t.h, t.strom)[0].1, "43.935,5 kWh");
}

#[test]
fn kleiner_als_der_letzte_stand_wird_nicht_vorgeschlagen() {
    let t = haushalt();
    let v = ablegen(
        &t.h,
        &jpeg(None, 4),
        "1ESY 0012 3456\n43.000,0 kWh",
        datetime!(2026-11-30 18:00 UTC),
    );
    let a = rueckfrage(&t.h, v.dokument_id).expect("Rückfrage");
    assert!(
        a.text
            .contains("Gelesen: 43.000 kWh (kleiner als am 28.11.2026 (43.920 kWh)). Bitte den Stand selbst eintragen."),
        "{}",
        a.text
    );
    assert_eq!(
        antworten(&a),
        vec![("selbst".into(), "Selbst eintragen".into())]
    );
    // „Selbst eintragen“: der Stand kommt von Hand, das Foto wird trotzdem Beleg.
    let e = energie::foto_antworten(&t.h, a.id, "selbst").unwrap();
    assert!(e.selbst_eintragen && e.rueckfrage.is_none());
    assert_eq!(e.tag, "30.11.2026");
    let e = energie::foto_eintragen(&t.h, v.dokument_id, t.strom, "30.11.2026", "43.930").unwrap();
    assert_eq!(e.ton, "gut");
    assert_eq!(
        ablesungen(&t.h, t.strom)[0],
        (
            "30.11.2026".into(),
            "43.930 kWh".into(),
            Some(v.dokument_id)
        )
    );
    // Ein zu kleiner Stand von Hand wird wie immer abgelehnt.
    assert!(energie::foto_eintragen(&t.h, v.dokument_id, t.strom, "30.11.2026", "1").is_err());
}

#[test]
fn sprung_zu_gross_rueckfrage_mit_vorschlag() {
    let t = haushalt();
    // bisher 630 kWh in 58 Tagen; 2 Tage später 1.080 kWh mehr = 540 kWh am Tag
    let v = ablegen(
        &t.h,
        &jpeg(None, 5),
        "1ESY 0012 3456\n045000 0 kWh",
        datetime!(2026-11-30 18:00 UTC),
    );
    let a = rueckfrage(&t.h, v.dokument_id).expect("Rückfrage");
    assert!(
        a.text.contains(
            "45.000 kWh (1.080 kWh in 2 Tagen seit dem 28.11.2026 – etwa 540 kWh am Tag statt bisher etwa 10,9 kWh)"
        ),
        "{}",
        a.text
    );
    assert_eq!(
        antworten(&a)[0],
        ("stand:45000000".into(), "45.000 kWh".into())
    );
    // Mit einem weiteren Rahmen (Einstellung) wäre derselbe Stand plausibel.
    einstellungen::setzen(&t.h, "energie.foto_hoechstens_fach", "60").unwrap();
    let v2 = ablegen(
        &t.h,
        &jpeg(None, 6),
        "1ESY 0012 3456\n045000 0 kWh",
        datetime!(2026-11-30 19:00 UTC),
    );
    assert_eq!(rueckfrage(&t.h, v2.dokument_id), None, "{}", v2.text);
}

#[test]
fn monatswechsel_aufnahmedatum_zaehlt_nicht_der_eingangstag() {
    let t = haushalt();
    // Aufgenommen am 30.11. kurz vor Mitternacht, abgelegt am 01.12.
    let v = ablegen(
        &t.h,
        &jpeg(Some("2026:11:30 23:58:00"), 7),
        EINDEUTIG,
        datetime!(2026-12-01 09:00 UTC),
    );
    assert!(
        v.text.contains("vom 30.11.2026 (Aufnahmedatum des Fotos)"),
        "{}",
        v.text
    );
    assert_eq!(ablesungen(&t.h, t.strom)[0].0, "30.11.2026");
}

#[test]
fn ohne_aufnahmedatum_gilt_der_eingangstag() {
    let t = haushalt();
    let v = ablegen(
        &t.h,
        &jpeg(None, 8),
        EINDEUTIG,
        datetime!(2026-12-01 09:00 UTC),
    );
    assert!(v.text.contains("vom 01.12.2026 (Eingangstag"), "{}", v.text);
    assert_eq!(ablesungen(&t.h, t.strom)[0].0, "01.12.2026");
}

#[test]
fn stichtag_gleicher_tag_wie_eine_ablesung_wird_nur_beleg() {
    let t = haushalt();
    // Foto vom 28.11. mit genau dem schon eingetragenen Stand: nichts doppelt, Foto wird Beleg.
    let v = ablegen(
        &t.h,
        &jpeg(Some("2026:11:28 07:00:00"), 9),
        "1ESY 0012 3456\n043920 0 kWh",
        datetime!(2026-11-30 18:00 UTC),
    );
    assert!(
        v.text
            .contains("stimmt mit der eingetragenen Ablesung überein"),
        "{}",
        v.text
    );
    let a = ablesungen(&t.h, t.strom);
    assert_eq!(a.len(), 2);
    assert_eq!(
        a[0],
        (
            "28.11.2026".into(),
            "43.920 kWh".into(),
            Some(v.dokument_id)
        )
    );
    // Anderer Stand am selben Tag: nur nach Rückfrage ersetzen.
    let v2 = ablegen(
        &t.h,
        &jpeg(Some("2026:11:28 07:05:00"), 10),
        "1ESY 0012 3456\n043921 0 kWh",
        datetime!(2026-11-30 18:00 UTC),
    );
    let r = rueckfrage(&t.h, v2.dokument_id).expect("Rückfrage");
    assert_eq!(
        antworten(&r)[0],
        (
            "stand:43921000".into(),
            "43.921 kWh (ersetzt den eingetragenen)".into()
        )
    );
}

#[test]
fn zweimal_dasselbe_foto_nichts_doppelt() {
    let t = haushalt();
    let foto = jpeg(Some("2026:11:30 08:15:00"), 11);
    let v = ablegen(&t.h, &foto, EINDEUTIG, datetime!(2026-11-30 18:00 UTC));
    let w = ablegen(&t.h, &foto, EINDEUTIG, datetime!(2026-11-30 18:05 UTC));
    assert!(w.schon_da);
    assert_eq!(w.dokument_id, v.dokument_id);
    // Noch einmal verarbeiten und den Haken direkt rufen: derselbe Satz, keine zweite Ablesung.
    eingang::erneut_versuchen(&t.h, v.dokument_id).unwrap();
    let satz = energie::dokument_abgelegt(&t.h, v.dokument_id, "zaehler")
        .unwrap()
        .unwrap();
    assert!(satz.contains("43.935,5 kWh"), "{satz}");
    assert_eq!(ablesungen(&t.h, t.strom).len(), 3);
    // Auch „Foto ablesen“ beim Zähler mit derselben Datei legt nichts neu an.
    let e = energie::foto_ablesen(
        &t.h,
        t.strom,
        &foto,
        "zaehler.jpg",
        datetime!(2026-11-30 18:10 UTC),
        None,
    )
    .unwrap();
    assert!(e.schon_da && e.satz.starts_with("Dieses Foto ist schon im Eingang."));
    assert_eq!(ablesungen(&t.h, t.strom).len(), 3);
    assert!(
        aufgaben::offene(&t.h)
            .unwrap()
            .iter()
            .all(|a| a.art != energie::ART_FOTO)
    );
}

#[test]
fn foto_ablesen_beim_zaehler_waehlt_den_zaehler_vor() {
    let t = haushalt();
    let gas = zaehler(&t.h, "gas", "Gas Keller", "GZ 4711 0815");
    energie::ablesung_erfassen(&t.h, gas, "01.11.2026", "1.200,5").unwrap();
    // Ohne Nummer und ohne Einheit wäre der Zähler offen; beim Gaszähler gewählt ist er klar.
    let e = energie::foto_ablesen(
        &t.h,
        gas,
        &jpeg(Some("2026:11:29 10:00:00"), 12),
        "gas.jpg",
        datetime!(2026-11-30 18:00 UTC),
        Some("01234 567"),
    )
    .unwrap();
    assert_eq!(e.ton, "gut", "{}", e.satz);
    assert_eq!(e.zaehler_id, Some(gas));
    assert!(
        e.satz.contains("1.234,567 m³") && e.satz.contains("„Gas Keller“"),
        "{}",
        e.satz
    );
    // Im Eingang liegt das Foto mit Art „Foto eines Zählerstands“ und demselben Satz.
    let zeile = eingang::ansicht(&t.h)
        .unwrap()
        .dokumente
        .into_iter()
        .find(|d| d.id == e.dokument_id)
        .unwrap();
    assert!(zeile.unter.starts_with("Foto eines Zählerstands"));
    assert!(zeile.ergebnis.contains("1.234,567 m³"));
    // Ohne Vorwahl: zwei Zähler, keine Nummer, keine Einheit → Rückfrage nach dem Zähler.
    let v = ablegen(
        &t.h,
        &jpeg(None, 13),
        "01250 000",
        datetime!(2026-11-30 18:00 UTC),
    );
    let a = rueckfrage(&t.h, v.dokument_id).unwrap();
    assert!(
        a.text
            .contains("Im Foto ist keine Zählernummer zu erkennen."),
        "{}",
        a.text
    );
}

#[test]
fn einheit_im_foto_entscheidet_zwischen_strom_und_gas() {
    let t = haushalt();
    zaehler(&t.h, "gas", "Gas Keller", "GZ 4711 0815");
    let v = ablegen(
        &t.h,
        &jpeg(None, 14),
        "043935 5 kWh",
        datetime!(2026-11-30 18:00 UTC),
    );
    assert_eq!(rueckfrage(&t.h, v.dokument_id), None, "{}", v.text);
    assert_eq!(ablesungen(&t.h, t.strom)[0].1, "43.935,5 kWh");
}

#[test]
fn einheit_passt_zu_keinem_zaehler_rueckfrage() {
    let t = haushalt();
    let v = ablegen(
        &t.h,
        &jpeg(None, 17),
        "00812,345 m³",
        datetime!(2026-11-30 18:00 UTC),
    );
    let a = rueckfrage(&t.h, v.dokument_id).expect("Rückfrage");
    assert!(
        a.text
            .contains("Die Einheit im Foto (m³) passt zu keinem eingetragenen Zähler."),
        "{}",
        a.text
    );
    assert_eq!(ablesungen(&t.h, t.strom).len(), 2);
}

#[test]
fn ohne_zaehler_ein_ehrlicher_satz() {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    let v = ablegen(
        &h,
        &jpeg(None, 15),
        EINDEUTIG,
        datetime!(2026-11-30 18:00 UTC),
    );
    assert!(v.text.contains("Es gibt noch keinen Zähler."), "{}", v.text);
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.art != energie::ART_FOTO)
    );
}

#[test]
fn ablesung_entfernen_loest_den_beleg() {
    let t = haushalt();
    let v = ablegen(
        &t.h,
        &jpeg(None, 16),
        EINDEUTIG,
        datetime!(2026-11-30 18:00 UTC),
    );
    let ansicht = energie::ansicht(&t.h, date!(2026 - 11 - 30)).unwrap();
    let id = ansicht.zaehler[0].ablesungen[0].id;
    energie::ablesung_entfernen(&t.h, id).unwrap();
    let e = energie::zaehlerfoto::ergebnis(&t.h, v.dokument_id).unwrap();
    assert!(e.selbst_eintragen);
    assert!(e.satz.contains("wurde entfernt"));
}

#[test]
fn beispielfoto_hat_ein_aufnahmedatum() {
    assert_eq!(
        energie::exif::aufnahme(BEISPIELFOTO),
        Some(datetime!(2026-11-30 08:15:00))
    );
    assert_eq!(
        energie::zaehlerfoto::ablesetag(BEISPIELFOTO, date!(2026 - 12 - 01)),
        (date!(2026 - 11 - 30), true)
    );
}

// ── KI (optional) ───────────────────────────────────────────────────────────

struct Attrappe {
    antworten: RefCell<Vec<String>>,
    aufrufe: RefCell<usize>,
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        assert_eq!(a.schluessel, AUSGEDACHT);
        *self.aufrufe.borrow_mut() += 1;
        let inhalt = self
            .antworten
            .borrow_mut()
            .pop()
            .expect("öfter gefragt als vorgesehen");
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(300),
            token_aus: Some(10),
        })
    }
}

fn attrappe(antworten: &[&str]) -> Rc<Attrappe> {
    Rc::new(Attrappe {
        antworten: RefCell::new(antworten.iter().rev().map(|a| a.to_string()).collect()),
        aufrufe: RefCell::new(0),
    })
}

fn ki_einschalten(h: &Haushalt) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", AUSGEDACHT),
    ] {
        ki::einstellung_setzen(h, s, w).unwrap();
    }
}

const ZWEI: &str = "Zähler 1ESY 0012 3456\n43935,5\n43941,0";

#[test]
fn ki_aus_wird_nicht_gefragt() {
    let t = haushalt();
    let a = attrappe(&[]);
    let v = ki::mit_anbieter(a.clone(), || {
        ablegen(&t.h, &jpeg(None, 20), ZWEI, datetime!(2026-11-30 18:00 UTC))
    });
    assert_eq!(*a.aufrufe.borrow(), 0);
    assert!(rueckfrage(&t.h, v.dokument_id).is_some());
}

#[test]
fn ki_schlaegt_einen_gelesenen_stand_vor_aber_traegt_nie_selbst_ein() {
    let t = haushalt();
    ki_einschalten(&t.h);
    let a = attrappe(&[r#"{"stand": "43941,0", "sicherheit": 95}"#]);
    let v = ki::mit_anbieter(a.clone(), || {
        ablegen(&t.h, &jpeg(None, 21), ZWEI, datetime!(2026-11-30 18:00 UTC))
    });
    assert_eq!(*a.aufrufe.borrow(), 1);
    let r = rueckfrage(&t.h, v.dokument_id).expect("trotz KI eine Rückfrage");
    assert_eq!(
        antworten(&r),
        vec![
            (
                "stand:43941000".into(),
                "43.941 kWh (Vorschlag der KI)".into()
            ),
            ("stand:43935500".into(), "43.935,5 kWh".into()),
            ("selbst".into(), "Selbst eintragen".into()),
        ]
    );
    assert_eq!(ablesungen(&t.h, t.strom).len(), 2);
}

#[test]
fn ki_wert_der_nicht_im_text_steht_zaehlt_nicht() {
    let t = haushalt();
    ki_einschalten(&t.h);
    let a = attrappe(&[r#"{"stand": "43938,0", "sicherheit": 99}"#]);
    let v = ki::mit_anbieter(a.clone(), || {
        ablegen(&t.h, &jpeg(None, 22), ZWEI, datetime!(2026-11-30 18:00 UTC))
    });
    assert_eq!(*a.aufrufe.borrow(), 1);
    let r = rueckfrage(&t.h, v.dokument_id).unwrap();
    assert!(r.antworten.iter().all(|x| !x.text.contains("KI")));
    assert_eq!(r.antworten.len(), 3);
}
