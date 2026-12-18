//! Schritt 10 · C: Stand mit der Banking-App abgleichen und lokale KI ohne Kosten.
//! Alle Konten, Beträge und Gegenparteien sind erfunden.

use kern::auszug::{
    self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis, Saldenprobe,
};
use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::datum::Tag;
use kern::konten::abgleich::{
    self, ANPASSEN, ART_ABGLEICHEN, ART_ABWEICHUNG, ART_ERINNERN, AbgleichEingabe, NachweisArt,
    SPAETER, Zustand,
};
use kern::{Cent, Haushalt, ansicht, aufgaben, einstellungen, erfassen, rechnen};
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

struct Test {
    _tmp: tempfile::TempDir,
    h: Haushalt,
    konto: i64,
}

/// Ein Girokonto mit Zugang „Import“, am 01.10.2026 mit 0,00 € angelegt – so, wie es entsteht,
/// wenn jemand nur Exporte einer Banking-App einliest.
fn haushalt() -> Test {
    haushalt_mit(0)
}

fn haushalt_mit(anfang: i64) -> Test {
    let tmp = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    let konto = buchungen::konto_anlegen(
        &h,
        &NeuesKonto {
            name: "Girokonto Tom",
            bank: "Erfundene Bank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::Import,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 10 - 01),
            anfangssaldo: Cent::new(anfang),
        },
    )
    .unwrap();
    Test {
        _tmp: tmp,
        h,
        konto,
    }
}

fn umsatz(h: &Haushalt, konto: i64, tag: Tag, cent: i64, wer: &str) -> i64 {
    umsatz_stufe(h, konto, tag, cent, wer, Stufe::Gebucht)
}

fn umsatz_stufe(h: &Haushalt, konto: i64, tag: Tag, cent: i64, wer: &str, stufe: Stufe) -> i64 {
    buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: tag,
            betrag: Cent::new(cent),
            gegenpartei: wer,
            verwendungszweck: "",
            stufe,
            quelle: "hand",
            kategorie: None,
        },
    )
    .unwrap()
}

fn eingabe(tag: &str, stand: &str) -> AbgleichEingabe {
    AbgleichEingabe {
        datum: tag.into(),
        stand: stand.into(),
    }
}

/// Zweite Verbindung zur selben Datei, um in Tests nachzusehen.
fn db(h: &Haushalt) -> rusqlite::Connection {
    let c = rusqlite::Connection::open(h.speicherort()).unwrap();
    c.pragma_update(None, "key", "erfunden-123").unwrap();
    c
}

fn anfang(h: &Haushalt, konto: i64) -> (String, i64) {
    db(h)
        .query_row(
            "SELECT anfangsdatum, anfangssaldo_cent FROM konto WHERE id = ?1",
            [konto],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

fn stand(h: &Haushalt, konto: i64, tag: Tag) -> i64 {
    rechnen::kontostand(h, konto, tag).unwrap().betrag.cent
}

fn export(tage: &[(Tag, i64, &str)], bis: Tag) -> Auszug {
    Auszug {
        konto: KontoHinweis {
            iban: None,
            sonstiges: Some("Girokonto Tom".into()),
        },
        von: None,
        bis,
        anfangssaldo: None,
        endsaldo: None,
        waehrung: "EUR".into(),
        umsaetze: tage
            .iter()
            .map(|(tag, cent, wer)| AuszugUmsatz {
                datum: *tag,
                wertstellung: None,
                betrag: Cent::new(*cent),
                gegenpartei: (*wer).into(),
                verwendungszweck: "Einkauf".into(),
                mandatsreferenz: None,
                glaeubiger_id: None,
                gegen_iban: None,
                vorgemerkt: false,
            })
            .collect(),
    }
}

fn export_einlesen(h: &Haushalt, konto: i64, a: &Auszug) -> auszug::Einlesebericht {
    auszug::buchen(
        h,
        konto,
        a,
        &Herkunftsangabe {
            art: HerkunftArt::Export,
            bezeichnung: "Export Banking-App",
            format: "test-export",
            dokument_id: None,
            datei_hash: None,
        },
    )
    .unwrap()
}

fn offene(h: &Haushalt, art: &str) -> Vec<aufgaben::Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == art)
        .collect()
}

// ── Zurückrechnen ───────────────────────────────────────────────────────────

/// Umsätze vor, am und nach dem Tag des Abgleichs: Der Tag selbst zählt mit (Stand am Ende des
/// Tages), spätere Umsätze nicht.
#[test]
fn erster_abgleich_rechnet_den_anfangsstand_zurueck_stichtag_inklusive() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    umsatz(h, k, date!(2026 - 10 - 05), 250_000, "Arbeitgeber Beispiel");
    umsatz(h, k, date!(2026 - 10 - 31), -40_000, "Vermieter Beispiel");
    umsatz(h, k, date!(2026 - 11 - 15), -10_000, "Supermarkt Beispiel"); // am Tag des Abgleichs
    umsatz(h, k, date!(2026 - 11 - 16), -5_000, "Tankstelle Beispiel"); // danach
    // Vorher: Anfang 0, also 2.000,00 € am 15.11. – die Bank nennt 3.200,00 €.
    assert_eq!(stand(h, k, date!(2026 - 11 - 15)), 200_000);

    let e = abgleich::abgleichen(h, k, &eingabe("15.11.2026", "3.200,00"), None, HEUTE).unwrap();
    assert!(e.gespeichert, "{}", e.text);
    assert!(e.abweichung.is_none());
    assert!(
        e.text.contains("zurückgerechnet (1.200,00 €)"),
        "{}",
        e.text
    );
    // Anfangsstand = 3.200,00 − (2.500,00 − 400,00 − 100,00) = 1.200,00 €.
    assert_eq!(anfang(h, k).1, 120_000);
    assert_eq!(stand(h, k, date!(2026 - 11 - 15)), 320_000);
    assert_eq!(stand(h, k, HEUTE), 315_000);

    // Rechenweg des Anfangsstands: Stand laut Banking-App, minus Umsätze, ergibt Anfangsstand.
    let z = abgleich::anfangsstand(h, k).unwrap().unwrap();
    assert_eq!(z.schluessel, format!("anfangsstand:{k}"));
    assert_eq!(z.betrag.text, "1.200,00 €");
    assert_eq!(z.rechenweg[0].text, "Stand laut Banking-App am 15.11.2026");
    assert_eq!(z.rechenweg[0].betrag.cent, 320_000);
    assert_eq!(z.rechenweg[1].text, "minus 3 Umsätze bis 15.11.2026");
    assert_eq!(z.rechenweg[1].betrag.cent, -200_000);
    assert_eq!(
        z.rechenweg.iter().map(|r| r.betrag.cent).sum::<i64>(),
        z.betrag.cent
    );
    // Der Rechenweg des Kontostands nennt die Herkunft des Anfangsstands.
    let weg = rechnen::kontostand(h, k, HEUTE).unwrap().rechenweg;
    assert_eq!(
        weg[0].text,
        "Anfangssaldo am 01.10.2026, zurückgerechnet aus dem Stand laut Banking-App am 15.11.2026"
    );
}

/// Der Alltag: Konto heute mit 0,00 € angelegt, danach die Vergangenheit eingelesen. Das
/// Anfangsdatum rückt vor den ersten Umsatz; kommen später noch ältere Umsätze dazu, bleibt der
/// Stand am Tag des Abgleichs, wie die Bank ihn nannte.
#[test]
fn aeltere_umsaetze_ziehen_den_anfangsstand_nach() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    db(h)
        .execute(
            "UPDATE konto SET anfangsdatum = '2026-11-30' WHERE id = ?1",
            [k],
        )
        .unwrap();
    export_einlesen(
        h,
        k,
        &export(
            &[
                (date!(2026 - 11 - 02), 200_000, "Arbeitgeber Beispiel"),
                (date!(2026 - 11 - 10), -30_000, "Supermarkt Beispiel"),
            ],
            HEUTE,
        ),
    );
    abgleich::abgleichen(h, k, &eingabe("30.11.2026", "2.000,00"), None, HEUTE).unwrap();
    assert_eq!(anfang(h, k), ("2026-11-01".to_string(), 30_000));
    assert_eq!(stand(h, k, HEUTE), 200_000);

    // Der Oktober kommt nach: −500,00 €. Der Stand von heute bleibt 2.000,00 €.
    export_einlesen(
        h,
        k,
        &export(
            &[(date!(2026 - 10 - 12), -50_000, "Werkstatt Beispiel")],
            date!(2026 - 10 - 31),
        ),
    );
    assert_eq!(anfang(h, k), ("2026-10-11".to_string(), 80_000));
    assert_eq!(stand(h, k, HEUTE), 200_000);
    let n = abgleich::nachweis(h, k).unwrap().unwrap();
    assert_eq!((n.bis, n.art), (HEUTE, NachweisArt::BankingApp));
}

#[test]
fn eingabe_wird_geprueft() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    let fehler = |e: AbgleichEingabe| {
        abgleich::abgleichen(h, k, &e, None, HEUTE)
            .unwrap_err()
            .to_string()
    };
    assert!(fehler(eingabe("01.12.2026", "10,00")).contains("Zukunft"));
    assert!(fehler(eingabe("30.09.2026", "10,00")).contains("vor dem Beginn"));
    assert!(fehler(eingabe("", "10,00")).contains("Tag angeben"));
    assert!(fehler(eingabe("30.11.2026", "")).contains("Stand laut Banking-App"));
    assert!(fehler(eingabe("30.11.2026", "zehn")).contains("kein gültiger Betrag"));
    assert!(
        abgleich::ansicht(h, HEUTE).unwrap().konten[0]
            .eintraege
            .is_empty()
    );
}

// ── Mehrere Abgleiche, Abweichung ───────────────────────────────────────────

#[test]
fn mehrere_abgleiche_der_juengste_passende_belegt() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    umsatz(h, k, date!(2026 - 10 - 05), 100_000, "Arbeitgeber Beispiel");
    abgleich::abgleichen(h, k, &eingabe("10.10.2026", "1.500,00"), None, HEUTE).unwrap();
    assert_eq!(anfang(h, k).1, 50_000);
    umsatz(h, k, date!(2026 - 11 - 03), -20_000, "Supermarkt Beispiel");
    let e = abgleich::abgleichen(h, k, &eingabe("20.11.2026", "1.300,00"), None, HEUTE).unwrap();
    assert!(e.gespeichert);
    assert!(e.text.contains("passt"), "{}", e.text);
    assert!(
        e.text.contains("Belegt bis 20.11.2026 laut Banking-App"),
        "{}",
        e.text
    );
    assert_eq!(
        anfang(h, k).1,
        50_000,
        "der zweite Abgleich ändert den Anfang nicht"
    );

    let a = abgleich::ansicht(h, HEUTE).unwrap();
    let konto = &a.konten[0];
    assert_eq!(konto.belegt_text, "Belegt bis 20.11.2026 laut Banking-App.");
    assert_eq!(konto.eintraege.len(), 2);
    assert_eq!(konto.eintraege[0].datum, "20.11.2026", "jüngster zuerst");
    assert!(konto.eintraege.iter().all(|z| z.zustand == Zustand::Passt));
    assert!(konto.eintraege[1].anker && !konto.eintraege[0].anker);

    // Derselbe Tag noch einmal ersetzt den Eintrag (Tippfehler berichtigen).
    abgleich::abgleichen(h, k, &eingabe("20.11.2026", "1.300,00"), None, HEUTE).unwrap();
    assert_eq!(
        abgleich::ansicht(h, HEUTE).unwrap().konten[0]
            .eintraege
            .len(),
        2
    );
}

#[test]
fn abweichung_wird_erst_gezeigt_dann_entschieden() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    umsatz(h, k, date!(2026 - 10 - 05), 100_000, "Arbeitgeber Beispiel");
    abgleich::abgleichen(h, k, &eingabe("10.10.2026", "1.200,00"), None, HEUTE).unwrap();
    // Zweimal dieselbe Zahlung – eine ist doppelt.
    umsatz(h, k, date!(2026 - 11 - 12), -5_000, "Tankstelle Beispiel");
    umsatz(h, k, date!(2026 - 11 - 12), -5_000, "Tankstelle Beispiel");

    let e = abgleich::abgleichen(h, k, &eingabe("28.11.2026", "1.150,00"), None, HEUTE).unwrap();
    assert!(!e.gespeichert);
    let a = e.abweichung.unwrap();
    assert_eq!(
        a.satz,
        "Gerechnet 1.100,00 €, laut Banking-App 1.150,00 € – es fehlen Umsätze für zusammen +50,00 € oder ein Umsatz ist doppelt."
    );
    assert_eq!(a.differenz.betrag.cent, 5_000);
    assert_eq!(
        a.differenz.schluessel,
        format!("abgleich_differenz:{k}:2026-11-28")
    );
    assert_eq!(a.gerechnet.schluessel, format!("kontostand:{k}:2026-11-28"));
    assert_eq!(a.gerechnet.betrag.cent, stand(h, k, date!(2026 - 11 - 28)));
    assert_eq!(
        a.zeitraum,
        "Seit dem passenden Abgleich vom 10.10.2026: 2 Umsätze bis 28.11.2026."
    );
    let doppelt = a.kandidaten.iter().find(|x| x.art == "doppelt").unwrap();
    assert!(doppelt.genau, "{}", doppelt.text);
    assert!(
        doppelt
            .text
            .starts_with("2 × −50,00 € am 12.11.2026 · Tankstelle Beispiel"),
        "{}",
        doppelt.text
    );
    // Vom 11.10. bis 11.11. gab es keinen Umsatz: 32 Tage.
    let luecke = a.kandidaten.iter().find(|x| x.art == "luecke").unwrap();
    assert_eq!(
        luecke.text,
        "Keine Umsätze vom 11.10.2026 bis 11.11.2026 (32 Tage) – fehlt hier ein Export?"
    );
    assert!(a.anpassen_moeglich);
    assert!(
        a.anpassen_text.contains("von 200,00 € auf 250,00 €"),
        "{}",
        a.anpassen_text
    );
    assert!(
        a.anpassen_text.contains("1 anderer Abgleich"),
        "{}",
        a.anpassen_text
    );
    // Nur geprüft: nichts gespeichert, keine Aufgabe.
    assert_eq!(
        abgleich::ansicht(h, HEUTE).unwrap().konten[0]
            .eintraege
            .len(),
        1
    );
    assert!(offene(h, ART_ABWEICHUNG).is_empty());

    // „Später prüfen“: gespeichert, Achtung im Konto, eine Aufgabe.
    let e = abgleich::abgleichen(
        h,
        k,
        &eingabe("28.11.2026", "1.150,00"),
        Some(SPAETER),
        HEUTE,
    )
    .unwrap();
    assert!(e.gespeichert);
    let konto = &e.ansicht.konten[0];
    assert_eq!(konto.eintraege[0].zustand, Zustand::Abweichung);
    assert_eq!(konto.eintraege[0].zustand_text, "weicht um 50,00 € ab");
    assert_eq!(konto.abweichungen.len(), 1);
    assert_eq!(konto.belegt_text, "Belegt bis 10.10.2026 laut Banking-App.");
    assert_eq!(anfang(h, k).1, 20_000, "der Anfangsstand bleibt");
    let aufgabe = offene(h, ART_ABWEICHUNG);
    assert_eq!(aufgabe.len(), 1);
    assert_eq!(aufgabe[0].titel, "Stand von Girokonto Tom weicht ab");
    assert!(aufgabe[0].wichtig);
    let zeile = ansicht::konten(h, HEUTE).unwrap().konten.remove(0);
    assert_eq!(zeile.zustand, "achtung");

    // Der doppelte Umsatz wird entfernt: Die Abweichung und ihre Aufgabe verschwinden von selbst.
    let doppelter: i64 = db(h)
        .query_row("SELECT MAX(id) FROM umsatz WHERE konto_id = ?1", [k], |r| {
            r.get(0)
        })
        .unwrap();
    buchungen::umsatz_entfernen(h, doppelter).unwrap();
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    assert!(offene(h, ART_ABWEICHUNG).is_empty());
    let konto = abgleich::ansicht(h, HEUTE).unwrap().konten.remove(0);
    assert_eq!(konto.eintraege[0].zustand, Zustand::Passt);
    assert_eq!(konto.belegt_text, "Belegt bis 28.11.2026 laut Banking-App.");
}

#[test]
fn anfangsstand_anpassen_macht_fruehere_abgleiche_ueberholt() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    umsatz(h, k, date!(2026 - 10 - 05), 100_000, "Arbeitgeber Beispiel");
    abgleich::abgleichen(h, k, &eingabe("10.10.2026", "1.200,00"), None, HEUTE).unwrap();
    umsatz(h, k, date!(2026 - 11 - 12), -5_000, "Tankstelle Beispiel");
    let e = abgleich::abgleichen(
        h,
        k,
        &eingabe("28.11.2026", "1.100,00"),
        Some(ANPASSEN),
        HEUTE,
    )
    .unwrap();
    assert!(e.gespeichert);
    assert!(e.text.contains("150,00 € statt 200,00 €"), "{}", e.text);
    assert!(e.text.contains("1 früherer Abgleich"), "{}", e.text);
    assert_eq!(anfang(h, k).1, 15_000);
    assert_eq!(stand(h, k, date!(2026 - 11 - 28)), 110_000);
    let konto = &e.ansicht.konten[0];
    assert_eq!(konto.eintraege[0].zustand, Zustand::Passt);
    assert!(konto.eintraege[0].anker);
    assert_eq!(konto.eintraege[1].zustand, Zustand::Ueberholt);
    assert!(konto.abweichungen.is_empty());
    assert!(offene(h, ART_ABWEICHUNG).is_empty());

    // Auch nachträglich für einen gespeicherten Abgleich mit Abweichung.
    umsatz(h, k, date!(2026 - 11 - 29), -1_000, "Bäckerei Beispiel");
    let e = abgleich::abgleichen(
        h,
        k,
        &eingabe("30.11.2026", "1.095,00"),
        Some(SPAETER),
        HEUTE,
    )
    .unwrap();
    let id = e.ansicht.konten[0].abweichungen[0].abgleich_id.unwrap();
    let e = abgleich::anfangsstand_anpassen(h, id, HEUTE).unwrap();
    assert!(e.gespeichert);
    assert_eq!(stand(h, k, HEUTE), 109_500);
    assert!(e.ansicht.konten[0].abweichungen.is_empty());
}

/// Ein von Hand eingetragener Anfangsstand wird nicht still überschrieben.
#[test]
fn eingetragener_anfangsstand_wird_nur_auf_wunsch_angepasst() {
    let t = haushalt_mit(50_000);
    let (h, k) = (&t.h, t.konto);
    umsatz(h, k, date!(2026 - 10 - 05), 10_000, "Arbeitgeber Beispiel");
    let e = abgleich::abgleichen(h, k, &eingabe("20.10.2026", "700,00"), None, HEUTE).unwrap();
    assert!(!e.gespeichert);
    assert_eq!(e.abweichung.unwrap().differenz.betrag.cent, 10_000);
    assert_eq!(anfang(h, k).1, 50_000);
    // Passt der Stand, ist es ein Nachweis – der Anfangsstand bleibt eingetragen.
    let e = abgleich::abgleichen(h, k, &eingabe("20.10.2026", "600,00"), None, HEUTE).unwrap();
    assert!(e.gespeichert);
    assert!(abgleich::anfangsstand(h, k).unwrap().is_none());
    assert!(
        e.ansicht.konten[0]
            .anfang_text
            .contains("von Hand eingetragen"),
        "{}",
        e.ansicht.konten[0].anfang_text
    );
}

#[test]
fn vorgemerkte_umsaetze_als_hinweis() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    umsatz(h, k, date!(2026 - 10 - 05), 100_000, "Arbeitgeber Beispiel");
    abgleich::abgleichen(h, k, &eingabe("10.10.2026", "1.000,00"), None, HEUTE).unwrap();
    umsatz_stufe(
        h,
        k,
        date!(2026 - 10 - 14),
        -2_500,
        "Kartenzahlung Beispiel",
        Stufe::Vorgemerkt,
    );
    let e = abgleich::abgleichen(h, k, &eingabe("15.10.2026", "1.000,00"), None, HEUTE).unwrap();
    let a = e.abweichung.unwrap();
    let v = a.kandidaten.iter().find(|x| x.art == "vorgemerkt").unwrap();
    assert!(v.genau);
    assert!(
        v.text
            .starts_with("1 vorgemerkter Umsatz über zusammen −25,00 €"),
        "{}",
        v.text
    );
    assert_eq!(a.kandidaten[0].art, "vorgemerkt", "genaue Erklärung zuerst");
}

#[test]
fn loeschen_entfernt_den_abgleich_und_den_nachweis() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    umsatz(h, k, date!(2026 - 10 - 05), 100_000, "Arbeitgeber Beispiel");
    let e = abgleich::abgleichen(h, k, &eingabe("10.10.2026", "1.200,00"), None, HEUTE).unwrap();
    let id = e.ansicht.konten[0].eintraege[0].id;
    let e = abgleich::loeschen(h, id, HEUTE).unwrap();
    assert!(e.text.contains("entfernt"), "{}", e.text);
    assert!(abgleich::nachweis(h, k).unwrap().is_none());
    assert_eq!(
        anfang(h, k).1,
        20_000,
        "der Anfangsstand bleibt, wie er war"
    );
    assert!(abgleich::loeschen(h, id, HEUTE).is_err());
}

// ── Kontoauszug gewinnt ─────────────────────────────────────────────────────

fn kontoauszug(h: &Haushalt, konto: i64) -> auszug::Einlesebericht {
    let mut a = export(
        &[(date!(2026 - 11 - 05), -10_000, "Supermarkt Beispiel")],
        date!(2026 - 11 - 20),
    );
    a.von = Some(date!(2026 - 11 - 01));
    a.anfangssaldo = Some(Cent::new(120_000));
    a.endsaldo = Some(Cent::new(110_000));
    auszug::buchen(
        h,
        konto,
        &a,
        &Herkunftsangabe {
            art: HerkunftArt::Auszug,
            bezeichnung: "Kontoauszug 11/2026",
            format: "test",
            dokument_id: None,
            datei_hash: None,
        },
    )
    .unwrap()
}

#[test]
fn kontoauszug_gewinnt_und_meldet_den_widerspruch() {
    let t = haushalt_mit(120_000);
    let (h, k) = (&t.h, t.konto);
    // Ein Abgleich mit Abweichung, „später prüfen“.
    abgleich::abgleichen(
        h,
        k,
        &eingabe("10.11.2026", "1.150,00"),
        Some(SPAETER),
        HEUTE,
    )
    .unwrap();
    assert_eq!(offene(h, ART_ABWEICHUNG).len(), 1);

    let bericht = kontoauszug(h, k);
    assert_eq!(bericht.saldenprobe, Saldenprobe::Stimmt);
    assert!(
        bericht.text.ends_with(
            "Der Abgleich vom 10.11.2026 (laut Banking-App 1.150,00 €, gerechnet 1.100,00 €) passt nicht dazu – der Kontoauszug gilt."
        ),
        "{}",
        bericht.text
    );
    let n = abgleich::nachweis(h, k).unwrap().unwrap();
    assert_eq!(
        (n.bis, n.art),
        (date!(2026 - 11 - 20), NachweisArt::Kontoauszug)
    );
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    assert!(
        offene(h, ART_ABWEICHUNG).is_empty(),
        "der Kontoauszug gilt – nichts zu tun"
    );
    let konto = abgleich::ansicht(h, HEUTE).unwrap().konten.remove(0);
    assert_eq!(konto.eintraege[0].zustand, Zustand::AuszugGilt);
    assert_eq!(
        konto.eintraege[0].zustand_text,
        "weicht um 50,00 € ab – der Kontoauszug gilt"
    );
    assert!(konto.anfang_belegt);
    assert!(konto.abweichungen.is_empty());

    // Nach dem Kontoauszug: Eine Abweichung wird gemeldet, der Anfangsstand aber nicht angepasst.
    let e = abgleich::abgleichen(h, k, &eingabe("25.11.2026", "1.000,00"), None, HEUTE).unwrap();
    let a = e.abweichung.unwrap();
    assert!(!a.anpassen_moeglich);
    assert!(
        a.anpassen_text
            .starts_with("Kontoauszüge belegen den Anfangsstand")
    );
    assert_eq!(
        a.zeitraum,
        "Seit dem Kontoauszug bis 20.11.2026: 0 Umsätze bis 25.11.2026."
    );
    let fehler = abgleich::abgleichen(
        h,
        k,
        &eingabe("25.11.2026", "1.000,00"),
        Some(ANPASSEN),
        HEUTE,
    )
    .unwrap_err()
    .to_string();
    assert!(fehler.contains("Kontoauszüge belegen"), "{fehler}");
    assert_eq!(anfang(h, k).1, 120_000);

    // Ein passender Abgleich nach dem Auszug verlängert „belegt bis“; am selben Tag zählt der Auszug.
    abgleich::abgleichen(h, k, &eingabe("20.11.2026", "1.100,00"), None, HEUTE).unwrap();
    assert_eq!(
        abgleich::nachweis(h, k).unwrap().unwrap().art,
        NachweisArt::Kontoauszug
    );
    abgleich::abgleichen(h, k, &eingabe("25.11.2026", "1.100,00"), None, HEUTE).unwrap();
    let n = abgleich::nachweis(h, k).unwrap().unwrap();
    assert_eq!(
        (n.bis, n.art),
        (date!(2026 - 11 - 25), NachweisArt::BankingApp)
    );
}

/// Mit Kontoauszug wird ein zurückgerechneter Anfangsstand nicht mehr nachgezogen.
#[test]
fn mit_kontoauszug_endet_das_nachziehen() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    abgleich::abgleichen(h, k, &eingabe("31.10.2026", "1.200,00"), None, HEUTE).unwrap();
    assert_eq!(anfang(h, k).1, 120_000);
    kontoauszug(h, k);
    umsatz(h, k, date!(2026 - 10 - 20), -3_000, "Bäckerei Beispiel");
    assert!(abgleich::nachziehen(h, k).unwrap().is_none());
    assert_eq!(anfang(h, k).1, 120_000);
    assert!(abgleich::anfangsstand(h, k).unwrap().is_none());
    assert_eq!(
        rechnen::kontostand(h, k, HEUTE).unwrap().rechenweg[0].text,
        "Anfangssaldo am 01.10.2026"
    );
}

// ── Aktualität: belegt bis, vorläufig nach Frist ────────────────────────────

#[test]
fn aktualitaet_nimmt_den_juengsten_nachweis_beider_arten() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    let zeile = |heute: Tag| ansicht::konten(h, heute).unwrap().konten.remove(0);
    assert_eq!(zeile(HEUTE).aktualitaet, "Nachweis fehlt");
    assert!(
        zeile(HEUTE)
            .erklaerung
            .unwrap()
            .contains("„Stand abgleichen“"),
        "die Erklärung nennt den Abgleich als Abhilfe"
    );

    abgleich::abgleichen(h, k, &eingabe("10.11.2026", "500,00"), None, HEUTE).unwrap();
    // Genau 20 Tage: noch nicht vorläufig; ein Tag mehr: vorläufig.
    let z = zeile(HEUTE);
    assert_eq!(
        (z.aktualitaet.as_str(), z.zustand.as_str()),
        ("abgeglichen bis 10.11.", "gut")
    );
    assert_eq!(z.erklaerung, None);
    let z = zeile(date!(2026 - 12 - 01));
    assert_eq!(z.aktualitaet, "vorläufig · abgeglichen bis 10.11.");
    assert_eq!(z.zustand, "achtung");
    assert!(
        z.erklaerung
            .unwrap()
            .starts_with("Der Stand ist bis 10.11.2026 mit der Banking-App abgeglichen. Für die 21 Tage danach fehlt ein Nachweis.")
    );
    let start = ansicht::start(h, date!(2026 - 12 - 01)).unwrap();
    assert_eq!(start.datenstand, "1 Konto vorläufig");
    assert_eq!(
        ansicht::start(h, HEUTE).unwrap().datenstand,
        "Alle Konten nachgewiesen"
    );
}

// ── Aufgaben ────────────────────────────────────────────────────────────────

#[test]
fn aufgabe_stand_abgleichen_entsteht_nach_dem_ersten_einlesen_und_verschwindet() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    assert!(
        offene(h, ART_ABGLEICHEN).is_empty(),
        "ohne Einlesen keine Aufgabe"
    );
    umsatz(h, k, date!(2026 - 10 - 02), -1_000, "Bäckerei Beispiel");
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    assert!(
        offene(h, ART_ABGLEICHEN).is_empty(),
        "von Hand gebucht ist kein Einlesen"
    );

    export_einlesen(
        h,
        k,
        &export(
            &[(date!(2026 - 11 - 10), -30_000, "Supermarkt Beispiel")],
            HEUTE,
        ),
    );
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    let a = offene(h, ART_ABGLEICHEN);
    assert_eq!(a.len(), 1, "eine je Konto");
    assert_eq!(a[0].titel, "Stand von Girokonto Tom abgleichen");
    let anzeige = erfassen::zu_erledigen(h, HEUTE).unwrap();
    let zeile = anzeige
        .aufgaben
        .iter()
        .find(|x| x.art == ART_ABGLEICHEN)
        .unwrap();
    assert_eq!(zeile.etikett, "Stand abgleichen");
    let sprung = zeile.sprung.as_ref().unwrap();
    assert_eq!(
        (sprung.seite.as_str(), sprung.reiter.as_deref(), sprung.id),
        ("geld", Some("konten"), Some(k))
    );

    abgleich::abgleichen(h, k, &eingabe("30.11.2026", "800,00"), None, HEUTE).unwrap();
    assert!(
        offene(h, ART_ABGLEICHEN).is_empty(),
        "verschwindet nach dem Abgleich"
    );
}

#[test]
fn aufgabe_stand_abgleichen_nicht_bei_kontoauszug() {
    let t = haushalt_mit(120_000);
    let (h, k) = (&t.h, t.konto);
    kontoauszug(h, k);
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    assert!(offene(h, ART_ABGLEICHEN).is_empty());
}

/// Entscheidung des Nutzers (Nacharbeiten zu Schritt 10): Die Erinnerung kommt, sobald das Konto
/// „vorläufig“ wird – eine Frist (`konten.vorlaeufig_nach_tagen`, Standard 20), Stichtag
/// inklusive: genau 20 Tage nach dem Abgleich noch nicht, am 21. Tag schon.
#[test]
fn erinnerung_sobald_das_konto_vorlaeufig_wird_tag_19_20_21() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    let abgleich_am = date!(2026 - 10 - 20);
    abgleich::abgleichen(h, k, &eingabe("20.10.2026", "500,00"), None, abgleich_am).unwrap();
    let ab = kern::rechnen::vorlaeufig_ab_tagen(h).unwrap();
    assert_eq!(ab, 20);
    // (Tag, Tage seit dem Abgleich, erinnert?) – der Monatswechsel liegt dazwischen.
    for (tag, tage, erwartet) in [
        (date!(2026 - 11 - 08), 19, false),
        (date!(2026 - 11 - 09), 20, false),
        (date!(2026 - 11 - 10), 21, true),
    ] {
        assert_eq!((tag - abgleich_am).whole_days(), tage);
        erfassen::aufgaben_aktualisieren(h, tag).unwrap();
        assert_eq!(
            !offene(h, ART_ERINNERN).is_empty(),
            erwartet,
            "Tag {tage} nach dem Abgleich"
        );
        // Dieselbe Regel wie das Zeichen „vorläufig“ am Kontostand.
        assert_eq!(
            kern::rechnen::vorlaeufig(Some(abgleich_am), tag, ab),
            erwartet,
            "Tag {tage}: Erinnerung und „vorläufig“ gehen zusammen"
        );
    }
    let a = offene(h, ART_ERINNERN);
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].titel, "Stand von Girokonto Tom wieder abgleichen");
    assert!(
        a[0].text
            .contains("vom 20.10.2026 (21 Tage her); der Stand gilt deshalb als vorläufig"),
        "{}",
        a[0].text
    );
    // Wer nur mit der Banking-App abgleicht, wird nicht zusätzlich an Kontoauszüge erinnert.
    erfassen::aufgaben_aktualisieren(h, date!(2026 - 12 - 15)).unwrap();
    assert!(offene(h, erfassen::ART_AUSZUG_FEHLT).is_empty());

    // Ein neuer Abgleich erledigt die Erinnerung.
    abgleich::abgleichen(
        h,
        k,
        &eingabe("15.12.2026", "500,00"),
        None,
        date!(2026 - 12 - 15),
    )
    .unwrap();
    assert!(offene(h, ART_ERINNERN).is_empty());

    // Nach der Frist kommt sie wieder (über den Jahreswechsel); „aus“ schaltet sie ab.
    erfassen::aufgaben_aktualisieren(h, date!(2027 - 01 - 04)).unwrap();
    assert!(offene(h, ART_ERINNERN).is_empty(), "20 Tage: noch nicht");
    let spaeter = date!(2027 - 01 - 05);
    erfassen::aufgaben_aktualisieren(h, spaeter).unwrap();
    assert_eq!(offene(h, ART_ERINNERN).len(), 1);
    einstellungen::setzen(h, "konten.abgleich_erinnerung", "aus").unwrap();
    erfassen::aufgaben_aktualisieren(h, spaeter).unwrap();
    assert!(offene(h, ART_ERINNERN).is_empty());
}

/// Die Erinnerung hat keine eigene Frist mehr: Wer „vorläufig nach“ ändert, verschiebt beide.
#[test]
fn erinnerung_folgt_der_eingestellten_frist_fuer_vorlaeufig() {
    let t = haushalt();
    let (h, k) = (&t.h, t.konto);
    abgleich::abgleichen(
        h,
        k,
        &eingabe("20.10.2026", "500,00"),
        None,
        date!(2026 - 10 - 20),
    )
    .unwrap();
    einstellungen::setzen(h, "konten.vorlaeufig_nach_tagen", "35").unwrap();
    erfassen::aufgaben_aktualisieren(h, date!(2026 - 11 - 24)).unwrap();
    assert!(offene(h, ART_ERINNERN).is_empty(), "35 Tage: noch nicht");
    erfassen::aufgaben_aktualisieren(h, date!(2026 - 11 - 25)).unwrap();
    assert_eq!(offene(h, ART_ERINNERN).len(), 1, "36 Tage");
    // Kürzere Frist: die Erinnerung bleibt; längere: sie verschwindet wieder von selbst.
    einstellungen::setzen(h, "konten.vorlaeufig_nach_tagen", "60").unwrap();
    erfassen::aufgaben_aktualisieren(h, date!(2026 - 11 - 25)).unwrap();
    assert!(offene(h, ART_ERINNERN).is_empty());
    // Die frühere Einstellung mit eigener Frist gibt es nicht mehr.
    assert!(einstellungen::definition("konten.abgleich_erinnern_tage").is_err());
    assert_eq!(
        einstellungen::definition("konten.abgleich_erinnerung")
            .unwrap()
            .standard,
        "vorlaeufig"
    );
}

/// Ein Kontoauszug als jüngster Nachweis: keine Erinnerung an die Banking-App, auch wenn das
/// Konto vorläufig ist (dafür gibt es „Kontoauszug fehlt“).
#[test]
fn keine_erinnerung_wenn_der_juengste_nachweis_ein_kontoauszug_ist() {
    let t = haushalt_mit(120_000);
    let (h, k) = (&t.h, t.konto);
    kontoauszug(h, k);
    erfassen::aufgaben_aktualisieren(h, date!(2027 - 01 - 20)).unwrap();
    assert!(offene(h, ART_ERINNERN).is_empty());
}

// ── Konto anlegen mit „Stand heute laut Bank“ ───────────────────────────────

fn neues_konto(name: &str, zugang: &str) -> erfassen::KontoEingabe {
    erfassen::KontoEingabe {
        name: name.into(),
        bank: "Erfundene Bank".into(),
        iban: String::new(),
        kartennummer: String::new(),
        bild: String::new(),
        art: "giro".into(),
        besitzer: "gemeinsam".into(),
        waehrung: "EUR".into(),
        zugang: zugang.into(),
        anfangsdatum: String::new(),
        anfangssaldo: String::new(),
        haushaltskonto: true,
    }
}

#[test]
fn konto_anlegen_mit_stand_heute_ist_sofort_belegt() {
    let t = haushalt();
    let h = &t.h;
    let e = erfassen::konto_anlegen_mit_stand(
        h,
        &neues_konto("Girokonto Lena", "import"),
        "1.250,00",
        HEUTE,
    )
    .unwrap();
    assert!(
        e.text
            .ends_with("Stand heute laut Bank: 1.250,00 € – belegt bis 30.11.2026."),
        "{}",
        e.text
    );
    let k = e.id.unwrap();
    assert_eq!(anfang(h, k), ("2026-11-30".to_string(), 125_000));
    let n = abgleich::nachweis(h, k).unwrap().unwrap();
    assert_eq!((n.bis, n.art), (HEUTE, NachweisArt::BankingApp));

    // Danach wird die Vergangenheit eingelesen: Der Stand von heute bleibt.
    let mut a = export(
        &[(date!(2026 - 11 - 10), -25_000, "Supermarkt Beispiel")],
        HEUTE,
    );
    a.konto.sonstiges = Some("Girokonto Lena".into());
    export_einlesen(h, k, &a);
    assert_eq!(stand(h, k, HEUTE), 125_000);
    assert_eq!(anfang(h, k), ("2026-11-09".to_string(), 150_000));
    erfassen::aufgaben_aktualisieren(h, HEUTE).unwrap();
    assert!(
        offene(h, ART_ABGLEICHEN)
            .iter()
            .all(|x| x.bezug.as_ref().unwrap().id != k)
    );

    // Wer den Anfangssaldo danach selbst ändert, löst ihn vom Abgleich.
    let mut eingabe = erfassen::konten_verwaltung(h, HEUTE)
        .unwrap()
        .konten
        .into_iter()
        .find(|x| x.id == k)
        .unwrap()
        .eingabe;
    eingabe.anfangssaldo = "1.400,00".into();
    erfassen::konto_speichern(h, Some(k), &eingabe, true, HEUTE).unwrap();
    assert!(abgleich::nachziehen(h, k).unwrap().is_none());
    assert_eq!(anfang(h, k).1, 140_000);

    // Erst werden die übrigen Felder geprüft (Name), dann der Stand.
    let fehler = erfassen::konto_anlegen_mit_stand(h, &neues_konto(" ", "import"), "", HEUTE)
        .unwrap_err()
        .to_string();
    assert_eq!(fehler, "Das Konto braucht einen Namen.");
    // Ohne Stand geht es nicht; ein leeres Konto mit Abgleich lässt sich löschen.
    assert!(
        erfassen::konto_anlegen_mit_stand(h, &neues_konto("Sparkonto", "import"), " ", HEUTE)
            .is_err()
    );
    let leer =
        erfassen::konto_anlegen_mit_stand(h, &neues_konto("Sparkonto", "import"), "10,00", HEUTE)
            .unwrap()
            .id
            .unwrap();
    erfassen::konto_loeschen(h, leer).unwrap();
}

// ── Lokale KI ───────────────────────────────────────────────────────────────

#[test]
fn lokale_adressen_werden_erkannt() {
    use kern::ki::anbindung::ist_lokal;
    for lokal in [
        "http://localhost:11434/v1",
        "http://127.0.0.1:1234/v1",
        "http://127.8.9.10/v1",
        "http://[::1]:11434/v1",
        "http://10.0.0.5:8080/v1",
        "http://172.16.0.2/v1",
        "http://172.31.255.1/v1",
        "http://192.168.1.50:11434/v1",
        "http://rechner.local:11434/v1",
        "https://192.168.1.50/v1",
        "https://localhost/v1",
    ] {
        assert!(ist_lokal(lokal), "{lokal} ist lokal");
    }
    for fremd in [
        "https://api.beispiel-anbieter.example/v1",
        "https://172.32.0.1/v1",
        "https://11.0.0.1/v1",
        "https://193.168.1.1/v1",
        "https://localhost.beispiel.example/v1",
        "https://name@192.168.1.2/v1",
        "192.168.1.2",
        "",
    ] {
        assert!(!ist_lokal(fremd), "{fremd} ist nicht lokal");
    }
}

fn ki(h: &Haushalt, adresse: &str) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.adresse", adresse),
        ("ki.modell", "beispielmodell"),
    ] {
        einstellungen::setzen(h, s, w).unwrap();
    }
}

#[test]
fn lokales_modell_ist_ohne_kosten_und_ohne_budget() {
    use kern::ki::{self, nach_einlesen, protokoll};
    let t = haushalt();
    let h = &t.h;
    // Anbieter im Internet: Kosten, Budget und „nur fragen“ wie bisher.
    ki(h, "https://api.beispiel-anbieter.example/v1");
    einstellungen::setzen(h, "ki.schluessel", "erfundener-schluessel").unwrap();
    let a = protokoll::anbindung(h).unwrap();
    assert!(!a.lokal() && !a.kostenlos());
    assert_eq!(
        (a.preis_ein, a.preis_aus, a.zeitlimit_sekunden),
        (50, 200, 60)
    );
    assert_eq!(
        nach_einlesen::modus(h).unwrap(),
        nach_einlesen::Modus::Fragen
    );
    einstellungen::setzen(h, "ki.monatsbudget_cent", "0").unwrap();
    assert!(protokoll::budget_erreicht(h, HEUTE).unwrap());

    // Lokales Modell, sonst nichts geändert: keine Kosten, kein Budget, längere Wartezeit,
    // automatisch nach dem Einlesen.
    ki(h, "http://192.168.1.50:11434/v1");
    let a = protokoll::anbindung(h).unwrap();
    assert!(a.lokal() && a.kostenlos());
    assert_eq!((a.preis_ein, a.preis_aus), (0, 0));
    assert_eq!(a.zeitlimit_sekunden, protokoll::ZEITLIMIT_LOKAL_SEKUNDEN);
    assert!(!protokoll::budget_erreicht(h, HEUTE).unwrap());
    assert_eq!(
        nach_einlesen::modus(h).unwrap(),
        nach_einlesen::Modus::Automatisch
    );
    let ansicht = ki::ansicht(h, HEUTE).unwrap();
    assert!(ansicht.anbindung.kostenlos && ansicht.anbindung.lokal);
    assert!(!ansicht.budget_erreicht);
    assert_eq!(
        ansicht.nach_einlesen.status,
        "automatisch (kostenloses Modell)"
    );

    // Eine kürzere Wartezeit gilt für ein lokales Modell nicht, eine längere schon.
    einstellungen::setzen(h, "ki.zeitlimit_sekunden", "120").unwrap();
    assert_eq!(protokoll::anbindung(h).unwrap().zeitlimit_sekunden, 300);
    einstellungen::setzen(h, "ki.zeitlimit_sekunden", "900").unwrap();
    assert_eq!(protokoll::anbindung(h).unwrap().zeitlimit_sekunden, 900);
    // Wer will, trägt Preise ein – dann gelten Kosten und Budget wie bei jedem Anbieter.
    einstellungen::setzen(h, "ki.preis_eingabe_cent_je_million", "30").unwrap();
    let a = protokoll::anbindung(h).unwrap();
    assert!(a.lokal() && !a.kostenlos());
    assert_eq!((a.preis_ein, a.preis_aus), (30, 200));
}

/// Bestehende Haushalte mit lokalem Modell wechseln auf „automatisch“ – aber nur, wenn sie
/// „Nach dem Einlesen“ nie selbst gewählt haben.
#[test]
fn nach_dem_einlesen_wechselt_nur_ohne_eigene_wahl() {
    use kern::ki::nach_einlesen::{self, Modus};
    let t = haushalt();
    let h = &t.h;
    ki(h, "http://localhost:11434/v1");
    assert!(!einstellungen::gesetzt(h, nach_einlesen::EINSTELLUNG).unwrap());
    assert_eq!(nach_einlesen::modus(h).unwrap(), Modus::Automatisch);

    for (wahl, modus) in [("fragen", Modus::Fragen), ("aus", Modus::Aus)] {
        einstellungen::setzen(h, nach_einlesen::EINSTELLUNG, wahl).unwrap();
        assert!(einstellungen::gesetzt(h, nach_einlesen::EINSTELLUNG).unwrap());
        assert_eq!(
            nach_einlesen::modus(h).unwrap(),
            modus,
            "eigene Wahl „{wahl}“ bleibt"
        );
    }
    einstellungen::zuruecksetzen(h, nach_einlesen::EINSTELLUNG).unwrap();
    assert_eq!(nach_einlesen::modus(h).unwrap(), Modus::Automatisch);
}

#[test]
fn groessere_stapel_nur_fuer_lokale_modelle() {
    use kern::ki::kategorisieren::stapel_einstellung;
    let d = |s: &str| einstellungen::definition(s).unwrap().standard;
    assert_eq!(d("ki.stapel_gruppen"), "25");
    assert_eq!(d("ki.stapel_gruppen_lokal"), "40");

    let t = haushalt();
    let h = &t.h;
    ki(h, "https://api.beispiel-anbieter.example/v1");
    assert_eq!(stapel_einstellung(h).unwrap(), "ki.stapel_gruppen");
    ki(h, "http://localhost:11434/v1");
    assert_eq!(stapel_einstellung(h).unwrap(), "ki.stapel_gruppen_lokal");
    // Wer die allgemeine Zahl selbst geändert hat (und die lokale nicht), behält seine Wahl.
    einstellungen::setzen(h, "ki.stapel_gruppen", "10").unwrap();
    assert_eq!(stapel_einstellung(h).unwrap(), "ki.stapel_gruppen");
    einstellungen::setzen(h, "ki.stapel_gruppen_lokal", "60").unwrap();
    assert_eq!(stapel_einstellung(h).unwrap(), "ki.stapel_gruppen_lokal");
}
