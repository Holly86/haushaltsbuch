//! Abnahmefall 19: Rücksicherung auf einem anderen PC nur mit Passphrase → alles vollständig.

use kern::{Fehler, Haushalt, ansicht, beispiel, sicherung, sperre::Sperre};
use std::io::Read;

#[test]
fn sichern_pruefen_wiederherstellen() {
    let pc1 = tempfile::tempdir().unwrap();
    let nas = tempfile::tempdir().unwrap();
    let pc2 = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&pc1.path().join("haushalt.hhb")).unwrap();
    let vorher = ansicht::konten(&h, beispiel::HEUTE).unwrap();

    let zip = sicherung::erstellen(&h, beispiel::PASSPHRASE, nas.path()).unwrap();
    assert!(
        zip.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("Haushaltsbuch-Sicherung-")
    );
    assert!(sicherung::letzte(&h).unwrap().is_some());
    assert!(!sicherung::ist_faellig(&h, time::OffsetDateTime::now_utc()).unwrap());

    let bericht = sicherung::pruefen(&zip, beispiel::PASSPHRASE).unwrap();
    assert!(bericht.in_ordnung, "{}", bericht.text);
    assert_eq!(bericht.konten, 6);

    let neu = pc2.path().join("Haushaltsbuch/haushalt.hhb");
    let h2 = sicherung::wiederherstellen(&zip, beispiel::PASSPHRASE, &neu).unwrap();
    let nachher = ansicht::konten(&h2, beispiel::HEUTE).unwrap();
    assert_eq!(vorher.summe.betrag, nachher.summe.betrag);
    for (a, b) in vorher.konten.iter().zip(nachher.konten.iter()) {
        assert_eq!(a.name, b.name);
        assert_eq!(a.stand, b.stand);
        assert_eq!(a.aktualitaet, b.aktualitaet);
    }
    drop(h2);
    // Die wiederhergestellte Datei ist wieder verschlüsselt und öffnet nur mit der Passphrase.
    assert!(!std::fs::read(&neu).unwrap().starts_with(b"SQLite format 3"));
    assert!(matches!(
        Haushalt::oeffnen(&neu, "falsche-passphrase", true),
        Err(Fehler::FalschePassphrase)
    ));
}

#[test]
fn archiv_ist_verschluesselt_und_mit_passphrase_lesbar() {
    let pc = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&pc.path().join("haushalt.hhb")).unwrap();
    kern::einstellungen::setzen(&h, "paperless.token", "ERFUNDEN-GEHEIM").unwrap();
    let zip = sicherung::erstellen(&h, beispiel::PASSPHRASE, pc.path()).unwrap();

    let roh = std::fs::read(&zip).unwrap();
    assert!(!String::from_utf8_lossy(&roh).contains("Elektro Beispiel"));

    let mut archiv = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
    assert!(
        archiv
            .by_name_decrypt("tabellen/umsatz.csv", b"falsch")
            .is_err()
    );
    let mut csv = String::new();
    archiv
        .by_name_decrypt("tabellen/umsatz.csv", beispiel::PASSPHRASE.as_bytes())
        .unwrap()
        .read_to_string(&mut csv)
        .unwrap();
    assert!(csv.contains("Elektro Beispiel GmbH"));
    let mut einstellungen = String::new();
    archiv
        .by_name_decrypt("tabellen/einstellung.csv", beispiel::PASSPHRASE.as_bytes())
        .unwrap()
        .read_to_string(&mut einstellungen)
        .unwrap();
    assert!(
        !einstellungen.contains("ERFUNDEN-GEHEIM"),
        "Geheimnisse gehören nicht in die CSV"
    );
    assert!(matches!(
        sicherung::pruefen(&zip, "falsch-falsch"),
        Err(Fehler::FalschePassphrase)
    ));
}

#[test]
fn zweiter_start_mit_sperre() {
    let pc = tempfile::tempdir().unwrap();
    let pfad = pc.path().join("haushalt.hhb");
    drop(beispiel::anlegen(&pfad).unwrap());
    let _erste = Sperre::erwerben(&pfad).unwrap();
    match Sperre::erwerben(&pfad) {
        Err(Fehler::Gesperrt {
            info,
            vermutlich_veraltet,
        }) => {
            assert!(!vermutlich_veraltet);
            assert!(!info.pc.is_empty());
            // Ansehen geht trotzdem.
            let h = Haushalt::oeffnen(&pfad, beispiel::PASSPHRASE, true).unwrap();
            assert!(h.ist_nur_lesend());
        }
        other => panic!("erwartet Gesperrt, war {other:?}"),
    }
}

#[test]
fn leerer_haushalt_behauptet_keinen_nachweis() {
    let tmp = tempfile::tempdir().unwrap();
    let h = kern::Haushalt::anlegen(&tmp.path().join("leer.hhb"), "erfunden-123", "Leer").unwrap();
    let start = kern::ansicht::start(&h, kern::beispiel::HEUTE).unwrap();
    assert_eq!(start.datenstand, "Noch keine Konten");
    assert!(start.konten.is_empty());
    assert_eq!(start.kennzahlen[0].betrag.text, "0,00 €");
}
