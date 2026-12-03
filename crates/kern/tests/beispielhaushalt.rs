//! Der Beispielhaushalt muss genau die Zahlen der Mockups ergeben,
//! und dieselbe Zahl muss überall denselben Wert haben (Abnahmefall 20).

use kern::{Cent, ansicht, beispiel, rechnen};
use time::macros::date;

fn stand(liste: &[ansicht::KontoZeile], name: &str) -> String {
    liste
        .iter()
        .find(|k| k.name == name)
        .unwrap()
        .stand
        .text
        .clone()
}

#[test]
fn staende_am_30_november_wie_in_den_mockups() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let k = ansicht::konten(&h, beispiel::HEUTE).unwrap();
    assert_eq!(stand(&k.konten, "Gemeinschaftskonto"), "2.184,37 €");
    assert_eq!(stand(&k.konten, "Girokonto Tom"), "612,40 €");
    assert_eq!(stand(&k.konten, "Girokonto Lena"), "1.046,15 €");
    assert_eq!(stand(&k.konten, "Tagesgeld"), "4.500,00 €");
    assert_eq!(stand(&k.konten, "Kreditkarte"), "−318,22 €");
    assert_eq!(stand(&k.konten, "Bargeld"), "86,50 €");
    assert_eq!(k.summe.betrag.text, "8.111,20 €");
}

#[test]
fn staende_am_31_oktober_wie_im_monatsabschluss() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let k = ansicht::konten(&h, date!(2026 - 10 - 31)).unwrap();
    assert_eq!(stand(&k.konten, "Gemeinschaftskonto"), "1.902,11 €");
    assert_eq!(stand(&k.konten, "Girokonto Tom"), "598,80 €");
    // Lenas Sparrate (Schritt 7 · U): 50 € mehr bei Lena, 50 € weniger auf dem Tagesgeld als
    // vorher – die Stände am 30.11. bleiben, weil die November-Rate sie ausgleicht.
    assert_eq!(stand(&k.konten, "Girokonto Lena"), "1.171,10 €");
    assert_eq!(stand(&k.konten, "Tagesgeld"), "4.150,00 €");
    assert_eq!(stand(&k.konten, "Kreditkarte"), "−296,47 €");
    assert_eq!(stand(&k.konten, "Bargeld"), "108,70 €");
}

#[test]
fn nachweis_und_vorlaeufig_wie_in_den_mockups() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let k = ansicht::konten(&h, beispiel::HEUTE).unwrap();
    let zeile = |n: &str| k.konten.iter().find(|z| z.name == n).unwrap().clone();
    assert_eq!(
        zeile("Gemeinschaftskonto").aktualitaet,
        "Nachweis bis 27.11."
    );
    assert_eq!(
        zeile("Girokonto Lena").aktualitaet,
        "vorläufig · Nachweis bis 31.10."
    );
    assert_eq!(zeile("Girokonto Lena").zustand, "achtung");
    assert_eq!(zeile("Kreditkarte").aktualitaet, "Nachweis bis 20.11.");
    assert_eq!(zeile("Bargeld").aktualitaet, "von Hand geführt");
    assert_eq!(
        ansicht::start(&h, beispiel::HEUTE).unwrap().datenstand,
        "1 Konto vorläufig"
    );
}

/// Abnahmefall 20: „Auf allen Konten“ auf Start, in der Kontenliste und als Summe der Zeilen ist identisch;
/// jeder Kontostand in der Liste stimmt mit seiner Rechenstelle überein.
#[test]
fn gleiche_zahl_gleicher_wert() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let start = ansicht::start(&h, heute).unwrap();
    let konten = ansicht::konten(&h, heute).unwrap();
    let start_summe = start
        .kennzahlen
        .iter()
        .find(|k| k.schluessel == "auf_allen_konten")
        .unwrap();
    assert_eq!(start_summe.betrag, konten.summe.betrag);
    let zeilen: Cent = konten.konten.iter().map(|z| Cent::new(z.stand.cent)).sum();
    assert_eq!(zeilen.als_cent(), konten.summe.betrag.cent);
    for z in &konten.konten {
        let direkt = rechnen::kontostand(&h, z.id, heute).unwrap();
        assert_eq!(direkt.betrag, z.stand);
        assert_eq!(direkt.schluessel, z.stand_schluessel);
        let rechenweg: i64 = z
            .rechenweg
            .iter()
            .filter(|r| !r.text.starts_with("davon"))
            .map(|r| r.betrag.cent)
            .sum();
        assert_eq!(
            rechenweg, z.stand.cent,
            "Rechenweg von {} geht nicht auf",
            z.name
        );
    }
}

/// Randfall: Ein Umsatz am Stichtag zählt mit, einer am Folgetag nicht.
#[test]
fn stichtag_ist_einschliesslich() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let tom = |t| {
        ansicht::konten(&h, t)
            .unwrap()
            .konten
            .iter()
            .find(|z| z.name == "Girokonto Tom")
            .unwrap()
            .stand
            .cent
    };
    // Gehalt am 27.11.
    assert_eq!(
        tom(date!(2026 - 11 - 27)) - tom(date!(2026 - 11 - 26)),
        315000
    );
}
