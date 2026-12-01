//! T5 · Notfallfassung und Betrieb: verschlüsselte Ansichtsfassung, Haken an der Sicherung,
//! Updates ohne Datenverlust (Datei von Stand 1 öffnet sich und wird hochgehoben).

mod gemeinsam;

use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::notfall::{self, schnappschuss::Block, verschluesseln};
use kern::{Cent, Fehler, Haushalt, ansicht, beispiel, einstellungen, sicherung};
use time::macros::date;

fn beispiel_haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("beispiel.hhb")).unwrap();
    (ordner, h)
}

fn tabellen<'a>(s: &'a notfall::Schnappschuss, kennung: &str) -> Vec<&'a Block> {
    s.abschnitte
        .iter()
        .find(|a| a.kennung == kennung)
        .unwrap_or_else(|| panic!("Abschnitt {kennung} fehlt"))
        .bloecke
        .iter()
        .collect()
}

#[test]
fn ansichtsfassung_ist_verschluesselt_und_mit_derselben_passphrase_lesbar() {
    let (_o, h) = beispiel_haushalt();
    let (name, html) = notfall::erzeugen(&h, beispiel::PASSPHRASE, beispiel::HEUTE).unwrap();
    assert_eq!(name, "Haushaltsbuch-Ansicht-2026-11-30.html");

    // Nichts aus dem Haushalt steht lesbar in der Datei – nur das Datum des Stands. Geprüft wird
    // alles außer dem Geheimtext selbst: Zufälliges Base64 kann „Tom“ zufällig enthalten.
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("Stand: 30.11.2026, nur Ansicht"));
    let mut ohne_geheimtext = html.replace(&notfall::umschlag_lesen(&html).unwrap().daten, "");
    // Eingebettete Schrift (Base64) ebenso herausnehmen.
    while let Some(start) = ohne_geheimtext.find("base64,") {
        let rest = &ohne_geheimtext[start + 7..];
        let ende = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '='))
            .unwrap_or(rest.len());
        ohne_geheimtext.replace_range(start..start + 7 + ende, "");
    }
    for geheim in ["Gemeinschaftskonto", "Tom", "Lena", "2.184,37"] {
        assert!(
            !ohne_geheimtext.contains(geheim),
            "„{geheim}“ steht im Klartext"
        );
    }

    // Verfahren und Parameter wie vereinbart.
    let u = notfall::umschlag_lesen(&html).unwrap();
    assert_eq!(u.verfahren, "PBKDF2-SHA256/AES-256-GCM");
    assert!(u.durchlaeufe >= 600_000);
    assert_eq!(verschluesseln::base64_lesen(&u.salz).unwrap().len(), 16);
    assert_eq!(verschluesseln::base64_lesen(&u.nonce).unwrap().len(), 12);

    // Mit denselben Parametern in Rust entschlüsselbar; Inhalt = Schnappschuss des Kerns.
    let s = notfall::oeffnen(&html, beispiel::PASSPHRASE).unwrap();
    assert_eq!(
        s,
        notfall::schnappschuss::erstellen(&h, beispiel::HEUTE).unwrap()
    );
    assert_eq!(s.haushalt, h.name().unwrap());
    let kennungen: Vec<&str> = s.abschnitte.iter().map(|a| a.kennung.as_str()).collect();
    assert_eq!(
        kennungen,
        [
            "start",
            "konten",
            "buchungen",
            "vertraege",
            "ruecklagen",
            "steuern"
        ]
    );

    // Falsche Passphrase: kein Inhalt.
    assert!(matches!(
        notfall::oeffnen(&html, "falsche-passphrase"),
        Err(Fehler::FalschePassphrase)
    ));

    // Jede Datei hat eigenes Salz und eigene Nonce.
    let (_, zweite) = notfall::erzeugen(&h, beispiel::PASSPHRASE, beispiel::HEUTE).unwrap();
    let u2 = notfall::umschlag_lesen(&zweite).unwrap();
    assert_ne!(u.salz, u2.salz);
    assert_ne!(u.nonce, u2.nonce);
}

#[test]
fn ansichtsfassung_nur_mit_der_passphrase_des_haushalts() {
    let (_o, h) = beispiel_haushalt();
    assert!(matches!(
        notfall::erzeugen(&h, "nicht-die-richtige", beispiel::HEUTE),
        Err(Fehler::FalschePassphrase)
    ));
    assert!(matches!(
        notfall::erzeugen(&h, "", beispiel::HEUTE),
        Err(Fehler::Ungueltig(_))
    ));
}

#[test]
fn zahlen_sind_die_texte_des_kerns() {
    let (_o, h) = beispiel_haushalt();
    let s = notfall::schnappschuss::erstellen(&h, beispiel::HEUTE).unwrap();
    let start = ansicht::start(&h, beispiel::HEUTE).unwrap();

    let Block::Werte { werte } = tabellen(&s, "start")[0] else {
        panic!("Start beginnt mit den Kennzahlen")
    };
    assert_eq!(werte.len(), start.kennzahlen.len());
    for (w, k) in werte.iter().zip(&start.kennzahlen) {
        assert_eq!(w.titel, k.titel);
        assert_eq!(w.wert, k.betrag.text);
    }
    assert_eq!(werte[0].wert, "8.111,20 €");

    // Konten: Stand je Konto und die Summe wie in Geld › Konten.
    let Block::Tabelle { zeilen, .. } = tabellen(&s, "konten")[0] else {
        panic!("Konten ist eine Tabelle")
    };
    let gemeinschaft = zeilen
        .iter()
        .find(|z| z[0] == "Gemeinschaftskonto")
        .unwrap();
    assert_eq!(gemeinschaft[4], "2.184,37 €");
    assert_eq!(zeilen.last().unwrap()[4], "8.111,20 €");

    // Zu erledigen ist dieselbe Liste wie auf dem Start.
    let zu = kern::erfassen::zu_erledigen(&h, beispiel::HEUTE).unwrap();
    let liste = tabellen(&s, "start")
        .into_iter()
        .find_map(|b| match b {
            Block::Tabelle { titel, zeilen, .. } if titel == "Zu erledigen" => Some(zeilen),
            _ => None,
        })
        .unwrap();
    assert_eq!(liste.len(), zu.aufgaben.len());

    // Verträge haben Karten mit Angaben.
    let karten = tabellen(&s, "vertraege")
        .into_iter()
        .find_map(|b| match b {
            Block::Karten { karten, .. } => Some(karten),
            _ => None,
        })
        .unwrap();
    assert!(!karten.is_empty());
    assert!(karten.iter().all(|k| !k.angaben.is_empty()));
}

#[test]
fn buchungen_der_letzten_zwoelf_monate() {
    let t = gemeinsam::haushalt();
    let h = &t.h;
    let konto = buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name: "Giro",
            bank: "Testbank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::VonHand,
            haushaltskonto: true,
            anfangsdatum: date!(2025 - 01 - 01),
            anfangssaldo: Cent::new(100_000),
        },
    )
    .unwrap();
    for (tag, text) in [
        (date!(2025 - 11 - 30), "Zu alt"),
        (date!(2025 - 12 - 01), "Erster Monat"),
        (date!(2026 - 11 - 30), "Heute"),
    ] {
        let id = buchungen::umsatz_erfassen(
            h,
            &NeuerUmsatz {
                konto_id: konto,
                datum: tag,
                betrag: Cent::new(-1_000),
                gegenpartei: text,
                verwendungszweck: "",
                stufe: Stufe::Gebucht,
                quelle: "test",
                kategorie: None,
            },
        )
        .unwrap();
        buchungen::nach_dem_buchen(h, &[id]).unwrap();
    }
    let s = notfall::schnappschuss::erstellen(h, date!(2026 - 11 - 30)).unwrap();
    let bloecke = tabellen(&s, "buchungen");
    let titel: Vec<&str> = bloecke
        .iter()
        .filter_map(|b| match b {
            Block::Tabelle { titel, .. } => Some(titel.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(titel, ["November 2026", "Dezember 2025"]);
    let alles = serde_json::to_string(&s).unwrap();
    assert!(alles.contains("Erster Monat"));
    assert!(alles.contains("Heute"));
    assert!(!alles.contains("Zu alt"));
}

#[test]
fn mit_jeder_sicherung_auf_wunsch_eine_ansichtsfassung_daneben() {
    let (_o, h) = beispiel_haushalt();
    let nas = tempfile::tempdir().unwrap();
    let html_pfad = nas.path().join(notfall::NEBEN_SICHERUNG);

    // Standard: nein.
    assert!(!notfall::mit_sicherung(&h).unwrap());
    assert!(!notfall::ansicht(&h).unwrap().mit_sicherung);
    sicherung::erstellen(&h, beispiel::PASSPHRASE, nas.path()).unwrap();
    assert!(!html_pfad.exists());
    assert!(notfall::ansicht(&h).unwrap().letzte.is_none());

    notfall::mit_sicherung_setzen(&h, true).unwrap();
    assert_eq!(
        einstellungen::lesen(&h, notfall::EINSTELLUNG_MIT_SICHERUNG).unwrap(),
        "ja"
    );
    let zip = sicherung::erstellen(&h, beispiel::PASSPHRASE, nas.path()).unwrap();
    assert!(zip.exists());
    let html = std::fs::read_to_string(&html_pfad).unwrap();
    let s = notfall::oeffnen(&html, beispiel::PASSPHRASE).unwrap();
    // Der Beispielhaushalt hat einen festen Tag; der gilt auch hier.
    assert_eq!(s.stand, "Stand: 30.11.2026, nur Ansicht");
    let letzte = notfall::ansicht(&h).unwrap().letzte.unwrap();
    assert!(letzte.ends_with("· Haushaltsbuch-Ansicht.html"), "{letzte}");

    // Die nächste Sicherung ersetzt sie; Zwischendateien bleiben nicht liegen.
    sicherung::erstellen(&h, beispiel::PASSPHRASE, nas.path()).unwrap();
    let html_dateien: Vec<_> = std::fs::read_dir(nas.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".html"))
        .collect();
    assert_eq!(html_dateien, [notfall::NEBEN_SICHERUNG]);

    // Ausschalten: keine neue Datei mehr (die alte bleibt, sie gehört dem Haushalt).
    notfall::mit_sicherung_setzen(&h, false).unwrap();
    std::fs::remove_file(&html_pfad).unwrap();
    sicherung::erstellen(&h, beispiel::PASSPHRASE, nas.path()).unwrap();
    assert!(!html_pfad.exists());
}

/// Baut eine Haushaltsdatei, wie sie die allererste Programmfassung (Stand 1) geschrieben hat.
fn datei_stand_1(pfad: &std::path::Path, passphrase: &str) {
    let conn = rusqlite::Connection::open(pfad).unwrap();
    conn.pragma_update(None, "key", passphrase).unwrap();
    conn.execute_batch(include_str!("../src/schema/v1.sql"))
        .unwrap();
    conn.pragma_update(None, "user_version", 1).unwrap();
    conn.execute_batch(
        "INSERT INTO meta(schluessel, wert) VALUES ('name', 'Haushalt von Stand 1'), ('angelegt', '2026-01-02T08:00:00Z');
         INSERT INTO person(id, name) VALUES (1, 'Tom'), (2, 'Lena');
         INSERT INTO konto(id, name, bank, art, besitzer, zugang, iban, anfangsdatum, anfangssaldo_cent)
           VALUES (1, 'Alt-Giro', 'Testbank', 'giro', 'gemeinsam', 'auszug', 'DE00 1234 5678 9012 3456 78', '2026-01-01', 150000),
                  (2, 'Alt-Bargeld', '', 'bargeld', 'Tom', 'von_hand', NULL, '2026-01-01', 5000);
         INSERT INTO umsatz(id, konto_id, datum, betrag_cent, gegenpartei, verwendungszweck, stufe, quelle, kategorie)
           VALUES (1, 1, '2026-01-15', 250000, 'Arbeitgeber Beispiel', 'Gehalt Januar', 'nachgewiesen', 'auszug', 'Gehalt'),
                  (2, 1, '2026-01-20', -4999, 'Stromwerk Beispiel', 'Abschlag', 'gebucht', 'auszug', 'Strom'),
                  (3, 2, '2026-01-21', -1250, 'Bäckerei', '', 'gebucht', 'hand', NULL);
         INSERT INTO nachweis(konto_id, bis, endsaldo_cent, quelle) VALUES (1, '2026-01-31', 395001, 'auszug');
         INSERT INTO einstellung(schluessel, wert, geheim) VALUES ('sicherheit.sperren_nach_minuten', '30', 0);
         INSERT INTO protokoll(zeit, quelle, art, inhalt) VALUES ('2026-01-02T08:00:00Z', 'system', 'angelegt', 'Haushalt angelegt');",
    )
    .unwrap();
}

#[test]
fn update_haushaltsdatei_von_stand_1_oeffnet_ohne_datenverlust() {
    let ordner = tempfile::tempdir().unwrap();
    let pfad = ordner.path().join("haushalt.hhb");
    let pass = "erfunden-stand-1";
    datei_stand_1(&pfad, pass);

    // Nur ansehen hebt nichts an – die Datei bleibt, wie sie ist.
    let lesend = Haushalt::oeffnen(&pfad, pass, true).unwrap();
    assert_eq!(lesend.schema_stand().unwrap(), 1);
    drop(lesend);

    let h = Haushalt::oeffnen(&pfad, pass, false).unwrap();
    assert_eq!(h.schema_stand().unwrap(), kern::datei::SCHEMA_STAND);
    assert_eq!(h.name().unwrap(), "Haushalt von Stand 1");
    assert_eq!(
        einstellungen::lesen(&h, "sicherheit.sperren_nach_minuten").unwrap(),
        "30"
    );

    let heute = date!(2026 - 02 - 01);
    let k = ansicht::konten(&h, heute).unwrap();
    let namen: Vec<&str> = k.konten.iter().map(|z| z.name.as_str()).collect();
    assert_eq!(namen, ["Alt-Giro", "Alt-Bargeld"]);
    assert_eq!(k.konten[0].stand.text, "3.950,01 €");
    assert_eq!(k.konten[1].stand.text, "37,50 €");
    assert_eq!(k.summe.betrag.text, "3.987,51 €");
    assert_eq!(k.konten[0].aktualitaet, "Nachweis bis 31.01.");

    // Alle drei Umsätze sind da; alte Text-Kategorien wurden übernommen.
    let b = kern::kategorien::liste::ansicht(
        &h,
        heute,
        &kern::kategorien::liste::Anfrage {
            monat: Some("2026-01".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(b.zeilen.len(), 3);
    let gehalt = b
        .zeilen
        .iter()
        .find(|z| z.name == "Arbeitgeber Beispiel")
        .unwrap();
    assert_eq!(gehalt.betrag.text, "+2.500,00 €");
    assert_ne!(gehalt.kategorie.art, "ohne");

    // Das Protokoll von damals bleibt, und die neue Fassung lässt sich weiter benutzen.
    assert!(sicherung::letzte(&h).unwrap().is_none());
    let (_, html) = notfall::erzeugen(&h, pass, heute).unwrap();
    assert_eq!(
        notfall::oeffnen(&html, pass).unwrap().haushalt,
        "Haushalt von Stand 1"
    );
    drop(h);

    // Zweites Öffnen: nichts wird doppelt angehoben.
    let h = Haushalt::oeffnen(&pfad, pass, false).unwrap();
    assert_eq!(h.schema_stand().unwrap(), kern::datei::SCHEMA_STAND);
    assert_eq!(
        ansicht::konten(&h, heute).unwrap().summe.betrag.text,
        "3.987,51 €"
    );
}
