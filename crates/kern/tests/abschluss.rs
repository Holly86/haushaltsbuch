//! P2 · Monatsabschluss: Saldenprobe je Konto und Monat, Nachweis-Vergleich, Lücken,
//! Sperre nach dem Abschluss, Nachträge, wieder öffnen, Abnahmefall 17.
//! Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{buchen, haushalt};
use kern::abschluss::{self, NachtragEingabe, Status, stand};
use kern::aufgaben;
use kern::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use kern::datei::Quelle;
use kern::datum::Tag;
use kern::erfassen::{self, BuchungEingabe, KontoEingabe};
use kern::plan::kalender::Monat;
use kern::{Cent, Haushalt, beispiel, rechnen};
use time::macros::date;

const OKTOBER: Monat = Monat {
    jahr: 2026,
    monat: 10,
};
const NOVEMBER: Monat = Monat {
    jahr: 2026,
    monat: 11,
};
/// Ein Tag nach dem Oktober: Oktober ist vorbei, November läuft.
const HEUTE: Tag = date!(2026 - 11 - 15);

fn konto(h: &Haushalt, name: &str, art: KontoArt, zugang: Zugang, saldo: i64) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name,
            bank: "Erfundene Bank",
            art,
            besitzer: "gemeinsam",
            zugang,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 09 - 30),
            anfangssaldo: Cent::new(saldo),
        },
    )
    .unwrap()
}

fn giro(h: &Haushalt) -> i64 {
    konto(h, "Girokonto", KontoArt::Giro, Zugang::Auszug, 100000)
}

fn stand_am(h: &Haushalt, konto: i64, tag: Tag) -> i64 {
    rechnen::kontostand(h, konto, tag).unwrap().betrag.cent
}

/// Nachweis wie aus einem Kontoauszug: Endsaldo am Tag `bis`, um `abweichung` Cent anders als gerechnet.
fn auszug(h: &Haushalt, konto: i64, bis: Tag, abweichung: i64) {
    let saldo = stand_am(h, konto, bis) + abweichung;
    buchungen::nachweis_erfassen(h, konto, bis, Cent::new(saldo), "test").unwrap();
}

fn zeile(h: &Haushalt, konto: i64, monat: Monat, heute: Tag) -> stand::KontoMonat {
    let k = stand::konten_im_monat(h, monat)
        .unwrap()
        .into_iter()
        .find(|k| k.id == konto)
        .unwrap();
    stand::konto_monat(h, &k, monat, heute).unwrap()
}

fn oktober_gebucht(h: &Haushalt, konto: i64) {
    buchen(
        h,
        konto,
        date!(2026 - 10 - 01),
        250000,
        "Muster GmbH",
        Some("Gehalt"),
    );
    buchen(
        h,
        konto,
        date!(2026 - 10 - 03),
        -95000,
        "Hausverwaltung Beispiel",
        Some("Wohnen"),
    );
    buchen(
        h,
        konto,
        date!(2026 - 10 - 14),
        -1250,
        "Parkhaus Zentrum",
        Some("Mobilität"),
    );
    buchen(
        h,
        konto,
        date!(2026 - 10 - 31),
        -4500,
        "Wochenmarkt",
        Some("Lebensmittel"),
    );
}

#[test]
fn anfang_plus_bewegungen_gleich_ende_und_kontostand() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.anfang.betrag.cent, 100000);
    assert_eq!(z.eingaenge, Cent::new(250000));
    assert_eq!(z.ausgaenge, Cent::new(-100750));
    assert_eq!(z.ende.betrag.cent, 249250);
    assert_eq!(z.anfang_cent() + z.eingaenge + z.ausgaenge, z.ende_cent());
    // Ende Oktober = Kontostand am 31.10. aus der einen Rechenstelle.
    assert_eq!(z.ende.betrag.cent, stand_am(&t.h, g, date!(2026 - 10 - 31)));
    assert_eq!(z.ende.schluessel, format!("kontostand:{g}:2026-10-31"));
    // Anfang November = Ende Oktober (gleiche Kennzahl, gleicher Wert).
    let n = zeile(&t.h, g, NOVEMBER, HEUTE);
    assert_eq!(n.anfang.schluessel, z.ende.schluessel);
    assert_eq!(n.anfang.betrag, z.ende.betrag);
    // Laufender Monat endet heute: Kennzahl ist der Kontostand aus Konten.
    assert_eq!(n.ende.schluessel, format!("kontostand:{g}"));
    assert_eq!(
        n.ende.betrag,
        rechnen::kontostand(&t.h, g, HEUTE).unwrap().betrag
    );
}

/// Abnahmefall 17: Monat mit Fehlbetrag bleibt offen; nach Kontrollbuchung centgenau abgeschlossen.
#[test]
fn abnahmefall_17_fehlbetrag_bleibt_offen_bis_kontrollbuchung() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    // Der Auszug kennt 12,50 € mehr Ausgaben als das Programm.
    auszug(&t.h, g, date!(2026 - 10 - 31), -1250);

    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Differenz);
    assert_eq!(z.abweichung.as_ref().unwrap().differenz, Cent::new(-1250));

    let fehler = abschluss::abschliessen(&t.h, OKTOBER, HEUTE, true).unwrap_err();
    assert!(fehler.to_string().contains("bleibt offen"), "{fehler}");
    assert!(!abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 10 - 15)).unwrap());
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert!(!a.abgeschlossen);
    assert_eq!(a.status, "offen");
    let knopf = a.abschliessen.unwrap();
    assert!(!knopf.moeglich);
    assert_eq!(a.differenzen.len(), 1);
    assert!(
        a.differenzen[0].frage.contains("−12,50 €"),
        "{}",
        a.differenzen[0].frage
    );
    assert_eq!(a.zeilen[0].status_text, "Differenz −12,50 €");
    assert!(
        a.noch_offen.starts_with("Noch offen: 1 Differenz"),
        "{}",
        a.noch_offen
    );

    let erfasst = abschluss::kontrollbuchung(&t.h, g, OKTOBER, HEUTE).unwrap();
    assert_eq!(erfasst.umsatz_ids.len(), 1);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Stimmt);
    // Centgenau: Ende = Nachweis.
    assert_eq!(z.ende_cent(), z.massgeblich().unwrap().nachweis.endsaldo);
    // Eine zweite Kontrollbuchung gibt es nicht.
    assert!(abschluss::kontrollbuchung(&t.h, g, OKTOBER, HEUTE).is_err());

    let satz = abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).unwrap();
    assert!(satz.contains("Oktober 2026 abgeschlossen"), "{satz}");
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert!(a.abgeschlossen);
    assert_eq!(a.zeilen[0].status, "stimmt");
    assert!(abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 10 - 15)).unwrap());
}

#[test]
fn kontrollbuchung_ist_von_hand_mit_festem_text() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    auszug(&t.h, g, date!(2026 - 10 - 31), 700);
    let e = abschluss::kontrollbuchung(&t.h, g, OKTOBER, HEUTE).unwrap();
    let d = kern::kategorien::liste::detail(&t.h, e.umsatz_ids[0]).unwrap();
    let text = format!("{d:?}");
    assert!(text.contains(abschluss::KONTROLLBUCHUNG_TEXT), "{text}");
    assert!(text.contains("Sonstiges"), "{text}");
    assert_eq!(stand_am(&t.h, g, date!(2026 - 10 - 31)), 249250 + 700);
}

#[test]
fn nachweis_vor_monatsende_braucht_den_naechsten_auszug() {
    let t = haushalt();
    let kk = konto(
        &t.h,
        "Kreditkarte",
        KontoArt::Kreditkarte,
        Zugang::Import,
        -40000,
    );
    buchen(&t.h, kk, date!(2026 - 10 - 05), 40000, "Ausgleich", None);
    buchen(
        &t.h,
        kk,
        date!(2026 - 10 - 09),
        -12000,
        "Onlineshop",
        Some("Haushalt"),
    );
    buchen(
        &t.h,
        kk,
        date!(2026 - 10 - 23),
        -8000,
        "Restaurant Am Markt",
        Some("Freizeit"),
    );
    auszug(&t.h, kk, date!(2026 - 10 - 20), 0);

    let heute = date!(2026 - 11 - 10);
    let z = zeile(&t.h, kk, OKTOBER, heute);
    assert_eq!(z.status, Status::Offen);
    assert_eq!(
        z.offen,
        Some((date!(2026 - 10 - 21), date!(2026 - 10 - 31)))
    );
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), heute).unwrap();
    let auszuege = a.gruppen.iter().find(|g| g.kennung == "auszuege").unwrap();
    assert_eq!(auszuege.anzahl, 1);
    assert!(auszuege.punkte[0].text.contains("Kreditkarte"));

    // Der nächste Auszug (bis 20.11.) stimmt → auch 21.–31.10. sind belegt.
    let heute = date!(2026 - 11 - 25);
    auszug(&t.h, kk, date!(2026 - 11 - 20), 0);
    let z = zeile(&t.h, kk, OKTOBER, heute);
    assert_eq!(z.status, Status::Stimmt);
    assert_eq!(z.offen, None);
    assert_eq!(z.massgeblich().unwrap().nachweis.bis, date!(2026 - 10 - 20));
}

#[test]
fn naechster_auszug_mit_abweichung_belegt_nicht() {
    let t = haushalt();
    let kk = konto(
        &t.h,
        "Kreditkarte",
        KontoArt::Kreditkarte,
        Zugang::Import,
        0,
    );
    buchen(
        &t.h,
        kk,
        date!(2026 - 10 - 09),
        -12000,
        "Onlineshop",
        Some("Haushalt"),
    );
    auszug(&t.h, kk, date!(2026 - 10 - 20), 0);
    auszug(&t.h, kk, date!(2026 - 11 - 20), -999);
    let heute = date!(2026 - 11 - 25);
    let z = zeile(&t.h, kk, OKTOBER, heute);
    assert_eq!(z.status, Status::Offen);
    // Die Abweichung gehört zum November.
    assert_eq!(zeile(&t.h, kk, NOVEMBER, heute).status, Status::Differenz);
}

#[test]
fn luecken_und_fehlende_auszuege_getrennt() {
    let t = haushalt();
    let g = giro(&t.h);
    let bar = konto(&t.h, "Bargeld", KontoArt::Bargeld, Zugang::VonHand, 5000);
    oktober_gebucht(&t.h, g);
    buchen(
        &t.h,
        bar,
        date!(2026 - 10 - 10),
        -1200,
        "Bäckerei",
        Some("Lebensmittel"),
    );
    buchen(
        &t.h,
        g,
        date!(2026 - 11 - 02),
        -3000,
        "Tankstelle Nord",
        Some("Mobilität"),
    );
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    auszug(&t.h, g, date!(2026 - 11 - 06), 0);

    // Oktober: Giro belegt, Bargeld nicht gezählt → offener Zeitraum, kein fehlender Auszug.
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    let gruppe = |k: &str| a.gruppen.iter().find(|g| g.kennung == k).unwrap().clone();
    assert_eq!(gruppe("auszuege").anzahl, 0);
    let z = gruppe("zeitraeume");
    assert_eq!(z.anzahl, 1);
    assert_eq!(z.punkte[0].text, "Bargeld · 01.10.–31.10.");
    assert_eq!(z.punkte[0].zusatz, "noch nicht gezählt");

    // November läuft noch: Giro offen ab dem Tag nach dem letzten Auszug bis heute.
    let a = abschluss::ansicht(&t.h, Some(NOVEMBER), HEUTE).unwrap();
    let z = a
        .gruppen
        .iter()
        .find(|g| g.kennung == "zeitraeume")
        .unwrap();
    assert!(
        z.punkte
            .iter()
            .any(|p| p.text == "Girokonto · 07.11.–15.11."),
        "{:?}",
        z.punkte
    );
    assert_eq!(a.status, "läuft noch");
    let knopf = a.abschliessen.unwrap();
    assert!(!knopf.moeglich);
    assert!(
        knopf
            .grund
            .unwrap()
            .contains("Abschließen geht ab 01.12.2026")
    );

    // Bestand zählen belegt Bargeld.
    abschluss::bestand_zaehlen(&t.h, bar, OKTOBER, "38,00", HEUTE).unwrap();
    assert_eq!(zeile(&t.h, bar, OKTOBER, HEUTE).status, Status::Stimmt);
    // Zählen geht nur bei von Hand geführten Konten.
    assert!(abschluss::bestand_zaehlen(&t.h, g, OKTOBER, "1,00", HEUTE).is_err());
}

#[test]
fn ohne_nachweis_nur_mit_bestaetigung() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    let knopf = a.abschliessen.unwrap();
    assert!(knopf.moeglich);
    assert!(knopf.ohne_nachweis);
    assert!(knopf.frage_text.contains("Ohne Nachweis: Girokonto"));
    assert!(abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).is_err());
    abschluss::abschliessen(&t.h, OKTOBER, HEUTE, true).unwrap();
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert_eq!(a.zeilen[0].status_text, "ohne Nachweis abgeschlossen");
    assert!(
        a.status_text
            .unwrap()
            .contains("Ohne Nachweis abgeschlossen: Girokonto")
    );
}

#[test]
fn monate_der_reihe_nach_und_stichtag_inklusive() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    buchen(
        &t.h,
        g,
        date!(2026 - 11 - 01),
        -2000,
        "Bäckerei",
        Some("Lebensmittel"),
    );
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    auszug(&t.h, g, date!(2026 - 11 - 30), 0);

    // Am 31.10. läuft der Oktober noch, am 01.11. nicht mehr.
    assert!(abschluss::abschliessen(&t.h, OKTOBER, date!(2026 - 10 - 31), false).is_err());
    // Buchung vom 31.10. gehört zum Oktober, vom 01.11. zum November.
    let okt = zeile(&t.h, g, OKTOBER, date!(2026 - 12 - 01));
    assert_eq!(okt.anzahl, 4);
    assert_eq!(zeile(&t.h, g, NOVEMBER, date!(2026 - 12 - 01)).anzahl, 1);
    // November vor Oktober geht nicht.
    let f = abschluss::abschliessen(&t.h, NOVEMBER, date!(2026 - 12 - 01), false).unwrap_err();
    assert!(f.to_string().contains("zuerst Oktober 2026"), "{f}");
    abschluss::abschliessen(&t.h, OKTOBER, date!(2026 - 11 - 01), false).unwrap();
    assert!(abschluss::abschliessen(&t.h, OKTOBER, date!(2026 - 11 - 01), false).is_err());

    // Gesperrt bis einschließlich 31.10., der 01.11. ist frei.
    assert!(abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 10 - 31)).unwrap());
    assert!(abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 09 - 30)).unwrap());
    assert!(!abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 11 - 01)).unwrap());
    assert!(abschluss::buchen_pruefen(&t.h, g, date!(2026 - 11 - 01)).is_ok());
    let f = abschluss::buchen_pruefen(&t.h, g, date!(2026 - 10 - 31)).unwrap_err();
    assert!(f.to_string().contains("nur noch als Nachtrag"), "{f}");
}

#[test]
fn februar_endet_am_28() {
    let t = haushalt();
    let g = giro(&t.h);
    buchen(&t.h, g, date!(2027 - 02 - 28), -100, "Bäckerei", None);
    buchen(&t.h, g, date!(2027 - 03 - 01), -200, "Bäckerei", None);
    let feb = Monat {
        jahr: 2027,
        monat: 2,
    };
    let z = zeile(&t.h, g, feb, date!(2027 - 03 - 05));
    assert_eq!(z.stichtag, date!(2027 - 02 - 28));
    assert_eq!(z.ausgaenge, Cent::new(-100));
}

fn nachtrag(konto_id: i64, datum: &str, betrag: &str, grund: &str) -> NachtragEingabe {
    NachtragEingabe {
        konto_id,
        datum: datum.into(),
        betrag: betrag.into(),
        richtung: "ausgabe".into(),
        text: "Parkhaus Zentrum".into(),
        grund: grund.into(),
    }
}

#[test]
fn nachtrag_nach_abschluss_ist_sichtbar_und_begruendet() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).unwrap();
    let vorher = stand_am(&t.h, g, date!(2026 - 10 - 31));

    // Ohne Grund geht es nicht, außerhalb eines abgeschlossenen Monats auch nicht.
    assert!(
        abschluss::nachtrag_erfassen(&t.h, &nachtrag(g, "20.10.2026", "8,00", " "), HEUTE).is_err()
    );
    assert!(
        abschluss::nachtrag_erfassen(&t.h, &nachtrag(g, "02.11.2026", "8,00", "vergessen"), HEUTE)
            .is_err()
    );
    abschluss::nachtrag_erfassen(
        &t.h,
        &nachtrag(g, "20.10.2026", "8,00", "Quittung erst jetzt gefunden"),
        HEUTE,
    )
    .unwrap();
    assert_eq!(stand_am(&t.h, g, date!(2026 - 10 - 31)), vorher - 800);
    // Danach ist der Monat wieder gesperrt.
    assert!(abschluss::buchen_pruefen(&t.h, g, date!(2026 - 10 - 20)).is_err());

    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert!(a.abgeschlossen);
    let z = &a.zeilen[0];
    assert_eq!(z.status, "nachtrag");
    assert_eq!(z.status_text, "Nachtrag −8,00 €");
    assert!(z.unbegruendet.is_none());
    assert_eq!(a.nachtraege.len(), 1);
    assert_eq!(a.nachtraege[0].grund, "Quittung erst jetzt gefunden");
    assert_eq!(a.nachtraege[0].datum, "20.10.2026");
    assert!(
        abschluss::verlauf(&t.h)
            .unwrap()
            .iter()
            .any(|e| e.contains("Nachtrag im abgeschlossenen Oktober 2026"))
    );
}

#[test]
fn spaeter_auszug_wird_nachtrag_mit_aufgabe() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).unwrap();

    // Eine Buchung kommt aus einem Export in den abgeschlossenen Oktober (ohne Haken).
    let id = buchen_ohne_haken(
        &t.h,
        g,
        date!(2026 - 10 - 28),
        -1999,
        "Mobilfunk Anbieter",
        None,
    );
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert_eq!(a.zeilen[0].status_text, "Differenz seit Abschluss −19,99 €");
    assert!(a.zeilen[0].unbegruendet.is_some());

    // Mit dem Haken nach dem Buchen wird daraus ein Nachtrag und eine Aufgabe – genau einmal.
    abschluss::nach_dem_buchen(&t.h, &[id]).unwrap();
    abschluss::nach_dem_buchen(&t.h, &[id]).unwrap();
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert_eq!(a.zeilen[0].status_text, "Nachtrag −19,99 €");
    assert_eq!(a.nachtraege.len(), 1);
    assert_eq!(a.nachtraege[0].herkunft, "aus Auszug, noch nicht geprüft");
    let offen: Vec<_> = aufgaben::offene(&t.h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == abschluss::ART_NACHTRAG)
        .collect();
    assert_eq!(offen.len(), 1);
    assert_eq!(offen[0].bezug.as_ref().unwrap().id, 202610);
    aufgaben::beantworten(&t.h, offen[0].id, Some("ok"), Quelle::Hand).unwrap();
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert_eq!(a.nachtraege[0].herkunft, "aus Auszug, geprüft");
}

#[test]
fn unbegruendete_differenz_begruenden() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).unwrap();
    buchen_ohne_haken(&t.h, g, date!(2026 - 10 - 28), 500, "Erstattung", None);
    assert!(abschluss::begruenden(&t.h, OKTOBER, g, "", HEUTE).is_err());
    abschluss::begruenden(&t.h, OKTOBER, g, "Erstattung nachträglich gebucht", HEUTE).unwrap();
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    assert_eq!(a.zeilen[0].status_text, "Nachtrag 5,00 €");
    assert!(abschluss::begruenden(&t.h, OKTOBER, g, "noch mal", HEUTE).is_err());
}

#[test]
fn wieder_oeffnen_nur_mit_grund_und_der_reihe_nach() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    auszug(&t.h, g, date!(2026 - 11 - 30), 0);
    let heute = date!(2026 - 12 - 02);
    abschluss::abschliessen(&t.h, OKTOBER, heute, false).unwrap();
    abschluss::abschliessen(&t.h, NOVEMBER, heute, false).unwrap();

    assert!(abschluss::wieder_oeffnen(&t.h, NOVEMBER, "  ").is_err());
    let f = abschluss::wieder_oeffnen(&t.h, OKTOBER, "Tippfehler").unwrap_err();
    assert!(f.to_string().contains("zuerst November 2026"), "{f}");
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), heute).unwrap();
    assert_eq!(a.wieder_oeffnen, None);
    let a = abschluss::ansicht(&t.h, Some(NOVEMBER), heute).unwrap();
    assert_eq!(a.wieder_oeffnen.as_deref(), Some("November wieder öffnen"));

    abschluss::wieder_oeffnen(&t.h, NOVEMBER, "Auszug war falsch").unwrap();
    abschluss::wieder_oeffnen(&t.h, OKTOBER, "Kategorie korrigieren").unwrap();
    assert!(!abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 10 - 15)).unwrap());
    // Wieder buchen geht normal.
    erfassen::buchung_erfassen(
        &t.h,
        &BuchungEingabe {
            konto_id: g,
            datum: "15.10.2026".into(),
            betrag: "1,00".into(),
            richtung: "ausgabe".into(),
            zweck: "Kaugummi".into(),
            ..Default::default()
        },
        heute,
    )
    .unwrap();
    let verlauf = abschluss::verlauf(&t.h).unwrap();
    assert!(
        verlauf
            .iter()
            .any(|e| e == "Oktober 2026 wieder geöffnet. Grund: Kategorie korrigieren")
    );
    // Erneut abschließen ist ein neuer Abschluss.
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    let z = zeile(&t.h, g, OKTOBER, heute);
    assert_eq!(z.status, Status::Stimmt);
    abschluss::abschliessen(&t.h, OKTOBER, heute, false).unwrap();
    assert!(abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 10 - 15)).unwrap());
}

#[test]
fn fremdwaehrung_getrennt() {
    let t = haushalt();
    let g = giro(&t.h);
    let usd = erfassen::konto_speichern(
        &t.h,
        None,
        &KontoEingabe {
            name: "Reisekonto".into(),
            bank: "Erfundene Bank".into(),
            iban: String::new(),
            kartennummer: String::new(),
            bild: String::new(),
            art: "giro".into(),
            besitzer: "gemeinsam".into(),
            waehrung: "USD".into(),
            zugang: "von_hand".into(),
            anfangsdatum: "30.09.2026".into(),
            anfangssaldo: "200,00".into(),
            haushaltskonto: true,
        },
        false,
        HEUTE,
    )
    .unwrap()
    .id
    .unwrap();
    oktober_gebucht(&t.h, g);
    buchen(
        &t.h,
        usd,
        date!(2026 - 10 - 12),
        -4500,
        "Diner",
        Some("Freizeit"),
    );

    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    let r = a.zeilen.iter().find(|z| z.konto_id == usd).unwrap();
    assert_eq!(r.waehrung, "USD");
    assert_eq!(r.ende.betrag.text, "155,00 USD");
    assert_eq!(r.ausgaenge.betrag.text, "45,00 USD");
    let e = a.zeilen.iter().find(|z| z.konto_id == g).unwrap();
    assert_eq!(e.ende.betrag.text, "2.492,50 €");
    assert!(a.kennzahlen.hinweis.unwrap().contains("Reisekonto (USD)"));
}

#[test]
fn monatskennzahlen_aus_den_kategoriesummen() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    let f = kern::kategorien::summen::Filter::zeitraum(OKTOBER.erster(), OKTOBER.letzter());
    let (e, x) = kern::kategorien::summen::einnahmen_ausgaben(&t.h, &f).unwrap();
    assert_eq!(a.kennzahlen.einnahmen.schluessel, e.schluessel);
    assert_eq!(a.kennzahlen.einnahmen.betrag, e.betrag);
    assert_eq!(a.kennzahlen.ausgaben.betrag, x.betrag);
    assert_eq!(a.kennzahlen.gespart.betrag.cent, 250000 - 100750);
    // 149.250 / 250.000 = 59,7 %
    assert_eq!(a.kennzahlen.sparquote.text, "59,7 %");
}

#[test]
fn belege_ab_schwelle_ohne_lastschrift() {
    let t = haushalt();
    let g = giro(&t.h);
    let gross = buchen(
        &t.h,
        g,
        date!(2026 - 10 - 08),
        -15000,
        "Elektrohaus",
        Some("Haushalt"),
    );
    buchen(
        &t.h,
        g,
        date!(2026 - 10 - 09),
        -9999,
        "Drogerie",
        Some("Haushalt"),
    );
    buchen(
        &t.h,
        g,
        date!(2026 - 10 - 10),
        -10000,
        "Werkstatt",
        Some("Mobilität"),
    );
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    let belege = a.gruppen.iter().find(|g| g.kennung == "belege").unwrap();
    assert_eq!(belege.anzahl, 2, "ab 100,00 € einschließlich");
    abschluss::beleg_nicht_noetig(&t.h, gross).unwrap();
    let a = abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE).unwrap();
    let belege = a.gruppen.iter().find(|g| g.kennung == "belege").unwrap();
    assert_eq!(belege.anzahl, 1);
    assert!(belege.punkte[0].text.contains("Werkstatt"));
}

#[test]
fn aufgabe_monat_abschliessen() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    let offene = |h: &Haushalt| -> Vec<aufgaben::Aufgabe> {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art == abschluss::ART_MONAT)
            .collect()
    };
    // Auszug fehlt: erst nach 10 Tagen erinnern (Monatsende 31.10. + 10 = 10.11.).
    abschluss::aufgaben_aktualisieren(&t.h, date!(2026 - 11 - 09)).unwrap();
    assert!(offene(&t.h).is_empty());
    abschluss::aufgaben_aktualisieren(&t.h, date!(2026 - 11 - 10)).unwrap();
    let a = offene(&t.h);
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].titel, "Oktober abschließen");
    assert!(a[0].text.contains("Girokonto"), "{}", a[0].text);

    // Sobald der Monat abgeschlossen ist, erledigt sich die Aufgabe.
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    abschluss::abschliessen(&t.h, OKTOBER, date!(2026 - 11 - 10), false).unwrap();
    abschluss::aufgaben_aktualisieren(&t.h, date!(2026 - 11 - 11)).unwrap();
    assert!(offene(&t.h).is_empty());
}

#[test]
fn aufgabe_sofort_wenn_alle_auszuege_da() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    abschluss::aufgaben_aktualisieren(&t.h, date!(2026 - 10 - 31)).unwrap();
    assert!(
        aufgaben::offene(&t.h)
            .unwrap()
            .iter()
            .all(|a| a.art != abschluss::ART_MONAT)
    );
    abschluss::aufgaben_aktualisieren(&t.h, date!(2026 - 11 - 01)).unwrap();
    let a: Vec<_> = aufgaben::offene(&t.h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == abschluss::ART_MONAT)
        .collect();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].bezug.as_ref().unwrap().art, "monat");
}

#[test]
fn beispielhaushalt_oktober_abgeschlossen_november_erklaerbar() {
    let tmp = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&tmp.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    // Kontostände unverändert (siehe beispiel/mod.rs).
    assert_eq!(
        rechnen::auf_allen_konten(&h, heute).unwrap().betrag.text,
        "8.111,20 €"
    );

    let okt = abschluss::ansicht(&h, Some(OKTOBER), heute).unwrap();
    assert!(okt.abgeschlossen);
    assert!(
        okt.zeilen.iter().all(|z| z.status == "stimmt"),
        "{:?}",
        okt.zeilen
    );
    let gem = &okt.zeilen[0];
    assert_eq!(gem.name, "Gemeinschaftskonto");
    assert_eq!(gem.anfang.betrag.text, "1.655,20 €");
    assert_eq!(gem.eingaenge.betrag.text, "4.020,00 €");
    assert_eq!(gem.ausgaenge.betrag.text, "3.773,09 €");
    assert_eq!(gem.ende.betrag.text, "1.902,11 €");
    let bar = okt.zeilen.iter().find(|z| z.name == "Bargeld").unwrap();
    assert_eq!(bar.nachweis.as_ref().unwrap().zusatz, "gezählt");
    assert_eq!(bar.ende.betrag.text, "108,70 €");

    // Ohne Angabe zeigt die Seite den November (Oktober ist abgeschlossen).
    let nov = abschluss::ansicht(&h, None, heute).unwrap();
    assert_eq!(nov.monat, "2026-11");
    assert_eq!(nov.status, "läuft noch");
    assert_eq!(nov.vorher.as_deref(), Some("2026-10"));
    assert_eq!(nov.nachher, None);
    // Ende November = Kontostand in Konten (gleiche Kennzahl, gleicher Wert).
    let konten = kern::ansicht::konten(&h, heute).unwrap();
    for z in &nov.zeilen {
        let k = konten.konten.iter().find(|k| k.id == z.konto_id).unwrap();
        assert_eq!(z.ende.schluessel, k.stand_schluessel);
        assert_eq!(z.ende.betrag.text, k.stand.text);
    }
    let bar = nov.zeilen.iter().find(|z| z.name == "Bargeld").unwrap();
    assert_eq!(bar.status_text, "Differenz −2,50 €");
    // Schritt 10 · B2b: Lenas Abgleich mit der Banking-App vom 28.11. weicht um 12,00 € ab und
    // kein Kontoauszug reicht bis dahin – das zählt im November als Differenz.
    assert_eq!(nov.differenzen.len(), 2);
    let lena = nov
        .zeilen
        .iter()
        .find(|z| z.name == "Girokonto Lena")
        .unwrap();
    assert_eq!(lena.status_text, "Differenz −12,00 €");
    assert_eq!(
        lena.nachweis.as_ref().unwrap().zusatz,
        "laut Banking-App am 28.11."
    );
    assert!(lena.rangfolge.is_some());
    assert!(!nov.abschliessen.as_ref().unwrap().moeglich);
    let anzahl = |k: &str| nov.gruppen.iter().find(|g| g.kennung == k).unwrap().anzahl;
    assert_eq!(anzahl("ohne_kategorie"), 1);
    assert_eq!(anzahl("vorschlaege"), 1);
    assert_eq!(anzahl("umbuchungen"), 0);
    assert_eq!(anzahl("vormerkungen"), 2);
    assert_eq!(anzahl("belege"), 5);
    assert_eq!(
        nov.noch_offen,
        "Noch offen: 2 Differenzen, 2 Zuordnungen, 5 Belege"
    );
}

/// Bucht wie ein Export, aber ohne `buchungen::nach_dem_buchen` – so wie ein Programmteil,
/// das den Haken vergisst. Der Abschluss muss das trotzdem als Differenz zeigen.
fn buchen_ohne_haken(
    h: &kern::Haushalt,
    konto_id: i64,
    tag: kern::datum::Tag,
    cent: i64,
    gegenpartei: &str,
    kategorie: Option<&str>,
) -> i64 {
    kern::buchungen::umsatz_erfassen(
        h,
        &kern::buchungen::NeuerUmsatz {
            konto_id,
            datum: tag,
            betrag: kern::Cent::new(cent),
            gegenpartei,
            verwendungszweck: "",
            stufe: kern::buchungen::Stufe::Gebucht,
            quelle: "test",
            kategorie,
        },
    )
    .unwrap()
}

#[test]
fn hinweis_aelterer_offener_monat_nur_wenn_spaeterer_gewaehlt_ist() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    // Oktober ist vergangen und offen; gewählt ist der laufende November.
    let nov = abschluss::ansicht(&t.h, Some(NOVEMBER), HEUTE).unwrap();
    let hinweis = nov.aelter_offen.expect("Oktober ist noch offen");
    assert_eq!(hinweis.monat, "2026-10");
    assert_eq!(hinweis.text, "Oktober 2026 ist noch nicht abgeschlossen.");
    assert_eq!(hinweis.knopf, "Zu Oktober 2026 →");
    // Ohne Wahl zeigt die Seite schon den ältesten offenen Monat: kein Hinweis.
    assert!(
        abschluss::ansicht(&t.h, None, HEUTE)
            .unwrap()
            .aelter_offen
            .is_none()
    );
    assert!(
        abschluss::ansicht(&t.h, Some(OKTOBER), HEUTE)
            .unwrap()
            .aelter_offen
            .is_none()
    );

    // Im Beispielhaushalt ist der Oktober abgeschlossen: kein Hinweis im November.
    let tmp = tempfile::tempdir().unwrap();
    let b = beispiel::anlegen(&tmp.path().join("b.hhb")).unwrap();
    assert!(
        abschluss::ansicht(&b, Some(NOVEMBER), beispiel::HEUTE)
            .unwrap()
            .aelter_offen
            .is_none()
    );
}

// ── Schritt 10 · B2b: Abgleich mit der Banking-App als Nachweis ─────────────

/// Trägt einen Abgleich ein: Stand laut Banking-App = gerechneter Stand + `abweichung` Cent.
fn abgleich(h: &Haushalt, konto: i64, tag: Tag, abweichung: i64, heute: Tag) {
    use kern::konten::abgleich::{self, AbgleichEingabe, SPAETER};
    let stand = Cent::new(stand_am(h, konto, tag) + abweichung);
    let e = AbgleichEingabe {
        datum: kern::datum::iso(tag),
        stand: stand.zahl(),
    };
    let entscheidung = (abweichung != 0).then_some(SPAETER);
    let ergebnis = abgleich::abgleichen(h, konto, &e, entscheidung, heute).unwrap();
    assert!(ergebnis.gespeichert, "{}", ergebnis.text);
}

fn ansicht_zeile(h: &Haushalt, konto: i64, monat: Monat, heute: Tag) -> abschluss::ansicht::Zeile {
    abschluss::ansicht(h, Some(monat), heute)
        .unwrap()
        .zeilen
        .into_iter()
        .find(|z| z.konto_id == konto)
        .unwrap()
}

#[test]
fn abgleich_am_monatsletzten_belegt_den_monat_laut_banking_app() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    // Ohne Nachweis: kein Abschluss ohne Bestätigung.
    assert_eq!(zeile(&t.h, g, OKTOBER, HEUTE).status, Status::KeinNachweis);
    assert!(abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).is_err());

    // Abgleich am Monatsletzten (Stichtag inklusive).
    abgleich(&t.h, g, date!(2026 - 10 - 31), 0, HEUTE);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Stimmt);
    let m = z.massgeblich().unwrap();
    assert!(m.nachweis.laut_app());
    assert_eq!(m.nachweis.bis, date!(2026 - 10 - 31));
    assert_eq!(z.offen, None);

    // Gekennzeichnet „laut Banking-App“, mit Rangfolge im Rechenweg.
    let a = ansicht_zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(a.status, "stimmt");
    assert_eq!(a.status_text, "stimmt · laut Banking-App");
    assert_eq!(a.nachweis.as_ref().unwrap().zusatz, "laut Banking-App");
    assert!(
        a.erklaerung.contains("laut Banking-App") && a.erklaerung.contains("Kontoauszug"),
        "{}",
        a.erklaerung
    );
    assert_eq!(a.vergleich[0].text, "Stand laut Banking-App am 31.10.2026");
    assert!(
        a.rangfolge
            .as_deref()
            .unwrap()
            .starts_with("Rangfolge: Kontoauszug vor Banking-App"),
        "{:?}",
        a.rangfolge
    );

    // Der Abgleich zählt beim Abschluss als Nachweis: keine Bestätigung nötig.
    let satz = abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).unwrap();
    assert!(satz.contains("Oktober 2026"), "{satz}");
    assert!(abschluss::ist_abgeschlossen(&t.h, g, date!(2026 - 10 - 31)).unwrap());
}

#[test]
fn abgleich_im_folgemonat_vor_dem_abschluss_belegt_das_monatsende() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    buchen(
        &t.h,
        g,
        date!(2026 - 11 - 03),
        -4200,
        "Supermarkt Beispiel",
        None,
    );
    // Am 05.11. in die Banking-App geschaut – der Oktober ist noch nicht abgeschlossen.
    abgleich(&t.h, g, date!(2026 - 11 - 05), 0, HEUTE);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Stimmt);
    assert!(z.im_monat.is_empty());
    assert!(z.danach.as_ref().unwrap().nachweis.laut_app());
    let a = ansicht_zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(a.nachweis.unwrap().zusatz, "laut Banking-App am 05.11.");
    abschluss::abschliessen(&t.h, OKTOBER, HEUTE, false).unwrap();

    // Der laufende November ist bis zum 05.11. belegt, aber noch offen.
    let n = zeile(&t.h, g, NOVEMBER, HEUTE);
    assert_eq!(n.status, Status::Offen);
    assert_eq!(
        ansicht_zeile(&t.h, g, NOVEMBER, HEUTE).status_text,
        "stimmt bis 05.11. · laut Banking-App"
    );
}

#[test]
fn abgleich_mitten_im_monat_belegt_nur_bis_dahin() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    abgleich(&t.h, g, date!(2026 - 10 - 20), 0, HEUTE);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Offen);
    assert_eq!(
        z.offen,
        Some((date!(2026 - 10 - 21), date!(2026 - 10 - 31)))
    );
    // Einen Tag vor dem Monatsende reicht nicht (Monatswechsel).
    abgleich(&t.h, g, date!(2026 - 10 - 30), 0, HEUTE);
    assert_eq!(zeile(&t.h, g, OKTOBER, HEUTE).status, Status::Offen);
    // Der erste Tag des Folgemonats belegt das Monatsende.
    abgleich(&t.h, g, date!(2026 - 11 - 01), 0, HEUTE);
    assert_eq!(zeile(&t.h, g, OKTOBER, HEUTE).status, Status::Stimmt);
}

#[test]
fn abgleich_mit_abweichung_verhindert_den_abschluss() {
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    abgleich(&t.h, g, date!(2026 - 10 - 31), -5000, HEUTE);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Differenz);
    let v = z.abweichung.unwrap();
    assert!(v.nachweis.laut_app());
    assert_eq!(v.differenz, Cent::new(-5000));
    let a = ansicht_zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(a.status_text, "Differenz −50,00 €");
    assert!(
        a.erklaerung
            .starts_with("Stand laut Banking-App am 31.10.2026 sagt"),
        "{}",
        a.erklaerung
    );
    let fehler = abschluss::abschliessen(&t.h, OKTOBER, HEUTE, true).unwrap_err();
    assert!(fehler.to_string().contains("Differenz"), "{fehler}");

    // Die fehlende Buchung nachgetragen: Der Abgleich passt, der Monat stimmt.
    buchen(
        &t.h,
        g,
        date!(2026 - 10 - 29),
        -5000,
        "Baumarkt Beispiel",
        None,
    );
    assert_eq!(zeile(&t.h, g, OKTOBER, HEUTE).status, Status::Stimmt);
}

#[test]
fn widersprechender_kontoauszug_gewinnt_gegen_den_abgleich() {
    // Gleicher Tag: Der Abgleich passt, der Kontoauszug sagt etwas anderes – der Auszug gilt.
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    abgleich(&t.h, g, date!(2026 - 10 - 31), 0, HEUTE);
    auszug(&t.h, g, date!(2026 - 10 - 31), -1250);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Differenz);
    assert_eq!(z.im_monat.len(), 1, "je Tag ein Nachweis – der stärkere");
    let v = z.abweichung.unwrap();
    assert!(!v.nachweis.laut_app());
    assert_eq!(v.differenz, Cent::new(-1250));

    // Früherer Kontoauszug weicht ab, späterer Abgleich passt: Der Auszug gewinnt trotzdem.
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    auszug(&t.h, g, date!(2026 - 10 - 20), -1250);
    abgleich(&t.h, g, date!(2026 - 10 - 31), 0, HEUTE);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Differenz);
    assert!(!z.abweichung.unwrap().nachweis.laut_app());

    // Abgleich weicht ab, ein Kontoauszug bis zum Monatsende stimmt: Der Auszug gilt,
    // der Abgleich zählt nicht mehr.
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    abgleich(&t.h, g, date!(2026 - 10 - 20), 700, HEUTE);
    assert_eq!(zeile(&t.h, g, OKTOBER, HEUTE).status, Status::Differenz);
    auszug(&t.h, g, date!(2026 - 10 - 31), 0);
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(z.status, Status::Stimmt);
    assert!(z.im_monat.iter().all(|v| !v.nachweis.laut_app()));
    let a = ansicht_zeile(&t.h, g, OKTOBER, HEUTE);
    assert_eq!(a.status_text, "stimmt");
    assert!(!a.erklaerung.contains("Banking-App"), "{}", a.erklaerung);
    assert_eq!(a.rangfolge, None);
}

#[test]
fn ueberholter_abgleich_zaehlt_nicht_als_nachweis() {
    use kern::konten::abgleich::{self, ANPASSEN, AbgleichEingabe};
    let t = haushalt();
    let g = giro(&t.h);
    oktober_gebucht(&t.h, g);
    abgleich(&t.h, g, date!(2026 - 10 - 31), 0, HEUTE);
    // Ein späterer Abgleich mit „Anfangsstand anpassen“ macht den ersten überholt.
    let e = AbgleichEingabe {
        datum: "10.11.2026".into(),
        stand: Cent::new(stand_am(&t.h, g, date!(2026 - 11 - 10)) + 3000).zahl(),
    };
    abgleich::abgleichen(&t.h, g, &e, Some(ANPASSEN), HEUTE).unwrap();
    let z = zeile(&t.h, g, OKTOBER, HEUTE);
    assert!(z.im_monat.is_empty(), "der überholte Abgleich zählt nicht");
    // Der neue passt und belegt das Monatsende mit.
    assert_eq!(z.status, Status::Stimmt);
    assert_eq!(z.danach.unwrap().nachweis.bis, date!(2026 - 11 - 10));
}
