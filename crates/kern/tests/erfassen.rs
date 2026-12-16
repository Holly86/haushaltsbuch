//! AP4: von Hand erfassen, Konten verwalten, „Zu erledigen“.
//! Nur erfundene Daten (IBANs mit Prüfziffer 00).

use kern::aufgaben::{self, Antwort, NeueAufgabe};
use kern::datei::Quelle;
use kern::erfassen::{
    self, BuchungEingabe, KontoEingabe, UmbuchungEingabe, buchung_erfassen, konto_speichern,
    umbuchung_erfassen, zu_erledigen,
};
use kern::{Fehler, Haushalt, beispiel, buchungen, einstellungen, rechnen};
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);
const PASS: &str = "erfunden-123";

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let tmp = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), PASS, "Test").unwrap();
    (tmp, h)
}

fn konto(name: &str, art: &str, zugang: &str, iban: &str, saldo: &str) -> KontoEingabe {
    KontoEingabe {
        name: name.into(),
        bank: "Erfundene Bank".into(),
        iban: iban.into(),
        kartennummer: String::new(),
        bild: String::new(),
        art: art.into(),
        besitzer: "gemeinsam".into(),
        waehrung: "EUR".into(),
        zugang: zugang.into(),
        anfangsdatum: "2026-10-31".into(),
        anfangssaldo: saldo.into(),
        haushaltskonto: true,
    }
}

fn anlegen(h: &Haushalt, k: &KontoEingabe) -> i64 {
    let e = konto_speichern(h, None, k, false, HEUTE).unwrap();
    assert!(e.gespeichert);
    e.id.unwrap()
}

/// Girokonto (Auszug, mit IBAN) und Bargeld (von Hand).
fn mit_konten() -> (tempfile::TempDir, Haushalt, i64, i64) {
    let (t, h) = haushalt();
    let giro = anlegen(
        &h,
        &konto(
            "Girokonto",
            "giro",
            "auszug",
            "DE00 1111 2222 3333 4444 55",
            "1.000,00",
        ),
    );
    let bar = anlegen(&h, &konto("Bargeld", "bargeld", "von_hand", "", "50"));
    (t, h, giro, bar)
}

fn stand(h: &Haushalt, konto: i64) -> i64 {
    rechnen::kontostand(h, konto, HEUTE).unwrap().betrag.cent
}

fn ausgabe(konto: i64, betrag: &str, wer: &str) -> BuchungEingabe {
    BuchungEingabe {
        konto_id: konto,
        datum: "2026-11-29".into(),
        betrag: betrag.into(),
        richtung: "ausgabe".into(),
        gegenpartei: wer.into(),
        zweck: String::new(),
        kategorie_id: None,
        notiz: String::new(),
    }
}

fn ungueltig<T: std::fmt::Debug>(r: Result<T, Fehler>) -> String {
    match r {
        Err(Fehler::Ungueltig(t)) => t,
        anders => panic!("erwartet Ungueltig, bekommen {anders:?}"),
    }
}

#[test]
fn barkauf_von_hand_aendert_den_stand_centgenau() {
    let (_t, h, giro, bar) = mit_konten();
    let vorher = rechnen::auf_allen_konten(&h, HEUTE).unwrap().betrag.cent;
    let e = buchung_erfassen(&h, &ausgabe(bar, "12,50", "Bäckerei Krume"), HEUTE).unwrap();
    assert_eq!(e.umsatz_ids.len(), 1);
    assert_eq!(
        e.text,
        "Ausgabe über 12,50 € auf Bargeld am 29.11.2026 gespeichert."
    );
    assert_eq!(stand(&h, bar), 5_000 - 1_250);
    assert_eq!(stand(&h, giro), 100_000);

    let mut einnahme = ausgabe(giro, "1.234,56", "Erfundene GmbH");
    einnahme.richtung = "einnahme".into();
    einnahme.datum = "30.11.2026".into();
    buchung_erfassen(&h, &einnahme, HEUTE).unwrap();
    assert_eq!(stand(&h, giro), 100_000 + 123_456);
    assert_eq!(
        rechnen::auf_allen_konten(&h, HEUTE).unwrap().betrag.cent,
        vorher - 1_250 + 123_456
    );
    // Stichtag inklusive: am Vortag zählt die heutige Einnahme noch nicht.
    assert_eq!(
        rechnen::kontostand(&h, giro, date!(2026 - 11 - 29))
            .unwrap()
            .betrag
            .cent,
        100_000
    );
}

#[test]
fn umbuchung_bargeld_abheben_zwei_seiten_zusammen_null() {
    let (_t, h, giro, bar) = mit_konten();
    let vorher = rechnen::auf_allen_konten(&h, HEUTE).unwrap().betrag.cent;
    let e = umbuchung_erfassen(
        &h,
        &UmbuchungEingabe {
            von_konto_id: giro,
            nach_konto_id: bar,
            datum: "2026-11-30".into(),
            betrag: "200".into(),
            zweck: String::new(),
        },
        HEUTE,
    )
    .unwrap();
    assert_eq!(e.umsatz_ids.len(), 2);
    assert_eq!(stand(&h, giro), 100_000 - 20_000);
    assert_eq!(stand(&h, bar), 5_000 + 20_000);
    // Geld hat nur das Konto gewechselt: auf allen Konten zusammen unverändert.
    assert_eq!(
        rechnen::auf_allen_konten(&h, HEUTE).unwrap().betrag.cent,
        vorher
    );
    assert_eq!(
        e.text,
        "Umbuchung über 200,00 € von Girokonto auf Bargeld am 30.11.2026 gespeichert."
    );
}

#[test]
fn pruefungen_beim_erfassen() {
    let (t, h, giro, bar) = mit_konten();
    assert!(ungueltig(buchung_erfassen(&h, &ausgabe(bar, "0", "X"), HEUTE)).contains("nicht 0"));
    assert!(ungueltig(buchung_erfassen(&h, &ausgabe(bar, "", "X"), HEUTE)).contains("Betrag"));
    assert!(
        ungueltig(buchung_erfassen(&h, &ausgabe(bar, "-5", "X"), HEUTE)).contains("Vorzeichen")
    );
    assert!(ungueltig(buchung_erfassen(&h, &ausgabe(bar, "5", ""), HEUTE)).contains("Gegenpartei"));
    assert!(
        ungueltig(buchung_erfassen(&h, &ausgabe(999, "5", "X"), HEUTE)).contains("Konto wählen")
    );

    let mut b = ausgabe(bar, "5", "X");
    b.datum = "2026-10-30".into();
    assert!(ungueltig(buchung_erfassen(&h, &b, HEUTE)).contains("vor dem Anfangsdatum"));
    b.datum = "2026-10-31".into();
    buchung_erfassen(&h, &b, HEUTE).expect("am Anfangsdatum selbst geht es");
    b.datum = "2026-12-01".into();
    assert!(ungueltig(buchung_erfassen(&h, &b, HEUTE)).contains("Zukunft"));
    b.datum = "31.02.2026".into();
    assert!(ungueltig(buchung_erfassen(&h, &b, HEUTE)).contains("Datum"));
    b.datum = "2026-11-30".into();
    b.richtung = "irgendwas".into();
    assert!(ungueltig(buchung_erfassen(&h, &b, HEUTE)).contains("Ausgabe oder Einnahme"));
    b.richtung = "ausgabe".into();
    b.kategorie_id = Some(4711);
    assert!(ungueltig(buchung_erfassen(&h, &b, HEUTE)).contains("Kategorie"));

    let gleich = UmbuchungEingabe {
        von_konto_id: giro,
        nach_konto_id: giro,
        datum: "2026-11-30".into(),
        betrag: "10".into(),
        zweck: String::new(),
    };
    assert!(ungueltig(umbuchung_erfassen(&h, &gleich, HEUTE)).contains("dasselbe Konto"));

    // Aufgelöstes Konto: nicht mehr bebuchbar (erst auf 0 bringen, dann auflösen).
    let leer = anlegen(&h, &konto("Altes Konto", "giro", "von_hand", "", "0"));
    erfassen::konto_aufloesen(&h, leer, HEUTE).unwrap();
    assert!(ungueltig(buchung_erfassen(&h, &ausgabe(leer, "1", "X"), HEUTE)).contains("aufgelöst"));

    // Nur zum Ansehen geöffnet: nichts wird geschrieben.
    let pfad = h.speicherort().to_path_buf();
    drop(h);
    let nur = Haushalt::oeffnen(&pfad, PASS, true).unwrap();
    assert!(matches!(
        buchung_erfassen(&nur, &ausgabe(bar, "1", "X"), HEUTE),
        Err(Fehler::NurLesen)
    ));
    // „Zu erledigen“ lässt sich trotzdem ansehen.
    zu_erledigen(&nur, HEUTE).unwrap();
    drop(t);
}

fn offene_arten(h: &Haushalt) -> Vec<String> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .map(|a| a.schluessel)
        .collect()
}

#[test]
fn iban_fehlt_entsteht_und_erledigt_sich_selbst() {
    let (_t, h) = haushalt();
    let id = anlegen(&h, &konto("Karte", "kreditkarte", "import", "", "0"));
    anlegen(&h, &konto("Kasse", "bargeld", "von_hand", "", "0"));
    let v = zu_erledigen(&h, date!(2026 - 11 - 01)).unwrap();
    assert_eq!(v.anzahl, 1, "nur das Importkonto ohne IBAN");
    let a = &v.aufgaben[0];
    // Schritt 7 · B: Bei einer Kreditkarte fragt das Programm nach der Kartennummer.
    assert_eq!(a.titel, "Kartennummer für Karte fehlt");
    assert_eq!(a.etikett, "Kartennummer fehlt");
    let sprung = a.sprung.as_ref().unwrap();
    assert_eq!(
        (sprung.seite.as_str(), sprung.reiter.as_deref(), sprung.id),
        ("einstellungen", Some("konten-und-banken"), Some(id))
    );
    // Zweimal aktualisieren ergibt keine Doppelte.
    zu_erledigen(&h, date!(2026 - 11 - 01)).unwrap();
    assert_eq!(offene_arten(&h).len(), 1);

    // IBAN eintragen → Aufgabe erledigt sich selbst.
    let mut k = konto(
        "Karte",
        "kreditkarte",
        "import",
        "de00 9999 8888 7777 6666 55",
        "0",
    );
    k.anfangssaldo = "0,00".into();
    konto_speichern(&h, Some(id), &k, false, HEUTE).unwrap();
    assert_eq!(zu_erledigen(&h, date!(2026 - 11 - 01)).unwrap().anzahl, 0);
}

#[test]
fn kontoauszug_fehlt_nach_einstellbaren_tagen_und_erledigt_sich_mit_nachweis() {
    let (_t, h, giro, _bar) = mit_konten();
    // Anfangsdatum 31.10., Standard 35 Tage: am 05.12. (35 Tage) noch nichts, am 06.12. fällig.
    assert_eq!(zu_erledigen(&h, date!(2026 - 12 - 05)).unwrap().anzahl, 0);
    let v = zu_erledigen(&h, date!(2026 - 12 - 06)).unwrap();
    assert_eq!(v.anzahl, 1);
    assert_eq!(v.aufgaben[0].titel, "Kontoauszug für Girokonto fehlt");
    assert_eq!(v.aufgaben[0].etikett, "Nachweis fehlt");
    assert!(v.aufgaben[0].text.contains("31.10.2026"));

    // Ein Kontoauszug als Nachweis behebt es.
    buchungen::nachweis_erfassen(
        &h,
        giro,
        date!(2026 - 11 - 30),
        kern::Cent::new(100_000),
        "test",
    )
    .unwrap();
    // (Danach darf „November abschließen“ erscheinen – das ist eine andere Aufgabe.)
    assert!(
        !zu_erledigen(&h, date!(2026 - 12 - 06))
            .unwrap()
            .aufgaben
            .iter()
            .any(|a| a.etikett == "Nachweis fehlt")
    );

    // Die Grenze ist eine Einstellung des Haushalts.
    einstellungen::setzen(&h, "aufgaben.auszug_fehlt_nach_tagen", "5").unwrap();
    let v = zu_erledigen(&h, date!(2026 - 12 - 06)).unwrap();
    let fehlt: Vec<_> = v
        .aufgaben
        .iter()
        .filter(|a| a.etikett == "Nachweis fehlt")
        .collect();
    assert_eq!(fehlt.len(), 1);
    assert!(fehlt[0].text.contains("Nachweis bis 30.11.2026"));
}

#[test]
fn abnahmefall_4_ein_klick_antwort_erledigt_die_rueckfrage_genau_einmal() {
    let (_t, h) = haushalt();
    let id = anlegen(&h, &konto("Sparbuch", "tagesgeld", "auszug", "", "0"));
    let v = zu_erledigen(&h, HEUTE).unwrap();
    let frage = v
        .aufgaben
        .iter()
        .find(|a| a.art == erfassen::ART_IBAN_FEHLT)
        .unwrap()
        .clone();
    assert_eq!(
        frage
            .antworten
            .iter()
            .map(|a| a.text.as_str())
            .collect::<Vec<_>>(),
        ["Hat keine IBAN", "Nur von Hand führen"]
    );

    // Ein Klick: übrige Schritte laufen (Konto wird von Hand geführt), Rückfrage ist erledigt.
    aufgaben::beantworten(&h, frage.id, Some("von_hand"), Quelle::Hand).unwrap();
    let k = erfassen::konten_verwaltung(&h, HEUTE).unwrap();
    assert_eq!(
        k.konten.iter().find(|x| x.id == id).unwrap().eingabe.zugang,
        "von_hand"
    );
    // Ein zweiter Klick ändert nichts mehr.
    assert!(aufgaben::beantworten(&h, frage.id, Some("von_hand"), Quelle::Hand).is_err());
    // Auch beim nächsten Aktualisieren kommt sie nicht wieder.
    let v = zu_erledigen(&h, HEUTE).unwrap();
    assert!(v.aufgaben.iter().all(|a| a.art != erfassen::ART_IBAN_FEHLT));

    // Eine Antwort, die nicht zur Frage gehört, wird abgelehnt.
    let id2 = anlegen(
        &h,
        &konto("Zweites Sparbuch", "tagesgeld", "import", "", "0"),
    );
    let frage2 = zu_erledigen(&h, HEUTE)
        .unwrap()
        .aufgaben
        .into_iter()
        .find(|a| a.art == erfassen::ART_IBAN_FEHLT)
        .unwrap();
    assert!(aufgaben::beantworten(&h, frage2.id, Some("gibt_es_nicht"), Quelle::Hand).is_err());
    // „Hat keine IBAN“ blendet sie dauerhaft aus, ohne das Konto zu ändern.
    aufgaben::beantworten(&h, frage2.id, Some("keine_iban"), Quelle::Hand).unwrap();
    assert!(
        zu_erledigen(&h, HEUTE)
            .unwrap()
            .aufgaben
            .iter()
            .all(|a| a.art != erfassen::ART_IBAN_FEHLT)
    );
    let k = erfassen::konten_verwaltung(&h, HEUTE).unwrap();
    assert_eq!(
        k.konten
            .iter()
            .find(|x| x.id == id2)
            .unwrap()
            .eingabe
            .zugang,
        "import"
    );
}

#[test]
fn ansicht_sortiert_zeigt_faelligkeit_und_buendelt_gleichartige() {
    let (_t, h) = haushalt();
    assert_eq!(zu_erledigen(&h, HEUTE).unwrap().titel, "Zu erledigen");
    for i in 0..7 {
        aufgaben::melden(
            &h,
            &NeueAufgabe {
                schluessel: &format!("test:{i}"),
                art: "eingang.dokumentart",
                titel: &format!("Frage {i}"),
                text: "",
                wichtig: i == 5,
                faellig: (i == 3).then_some(date!(2026 - 12 - 03)),
                bezug: None,
                antworten: vec![Antwort {
                    kennung: "ja".into(),
                    text: "Ja".into(),
                }],
            },
            false,
        )
        .unwrap();
    }
    let v = zu_erledigen(&h, HEUTE).unwrap();
    // Schritt 10 · A: Die wichtige und die mit naher Frist stehen einzeln, die fünf übrigen
    // gleichartigen als ein Bündel – drei Punkte, sieben Aufgaben.
    assert_eq!(v.titel, "3 Entscheidungen");
    assert_eq!((v.anzahl, v.einzeln, v.wichtige), (3, 7, 1));
    assert_eq!(v.alle_zeigen, None);
    assert_eq!(v.sofort_sichtbar, 5);
    assert_eq!(v.punkte.len(), 3);
    assert!(!v.punkte[0].buendel && !v.punkte[1].buendel && v.punkte[2].buendel);
    assert_eq!(v.punkte[2].titel, "5 Dokumente: Was ist das?");
    assert_eq!(v.punkte[2].aufgaben.len(), 5);
    assert_eq!(v.aufgaben[0].titel, "Frage 5");
    assert_eq!(v.aufgaben[0].ton, "wichtig");
    assert_eq!(v.aufgaben[1].titel, "Frage 3");
    assert_eq!(v.aufgaben[1].faellig.as_deref(), Some("bis 03.12."));
    assert_eq!(v.aufgaben[2].etikett, "Rückfrage");
    assert_eq!(v.aufgaben[2].ton, "info");
}

#[test]
fn anfangssaldo_aendern_fragt_vorher_mit_altem_und_neuem_stand() {
    let (_t, h, giro, _bar) = mit_konten();
    buchung_erfassen(&h, &ausgabe(giro, "100", "Miete"), HEUTE).unwrap();
    let mut k = konto(
        "Girokonto",
        "giro",
        "auszug",
        "DE00 1111 2222 3333 4444 55",
        "1.200,00",
    );
    let e = konto_speichern(&h, Some(giro), &k, false, HEUTE).unwrap();
    assert!(!e.gespeichert);
    assert_eq!(
        e.rueckfrage.as_deref(),
        Some(
            "Der Anfangssaldo ändert sich von 1.000,00 € auf 1.200,00 €. Dadurch ändert sich jeder Stand von „Girokonto“, heute von 900,00 € auf 1.100,00 €."
        )
    );
    assert_eq!(stand(&h, giro), 90_000, "ohne Bestätigung nichts geändert");
    let e = konto_speichern(&h, Some(giro), &k, true, HEUTE).unwrap();
    assert!(e.gespeichert);
    assert_eq!(e.text, "Konto „Girokonto“ geändert: Anfangssaldo.");
    assert_eq!(stand(&h, giro), 110_000);

    // Name und Bank ohne Saldoänderung: keine Rückfrage.
    k.name = "Hauptkonto".into();
    k.bank = "Andere Bank".into();
    let e = konto_speichern(&h, Some(giro), &k, false, HEUTE).unwrap();
    assert!(e.gespeichert);
    assert_eq!(e.text, "Konto „Hauptkonto“ geändert: Name, Bank.");

    // Anfangsdatum nach der ersten Buchung geht nicht.
    k.anfangsdatum = "2026-11-30".into();
    assert!(
        ungueltig(konto_speichern(&h, Some(giro), &k, true, HEUTE)).contains("Buchungen ab dem")
    );
}

#[test]
fn konto_pruefungen_iban_normal_und_doppelt() {
    let (_t, h, _giro, bar) = mit_konten();
    let v = erfassen::konten_verwaltung(&h, HEUTE).unwrap();
    assert_eq!(v.konten[0].iban, "DE00 1111 2222 3333 4444 55");
    assert_eq!(v.konten[0].anfangssaldo_text, "1.000,00 €");
    assert_eq!(v.konten[0].anfangsdatum_text, "ab 31.10.2026");
    assert_eq!(v.konten[1].eingabe.anfangssaldo, "50,00");

    let k = |name: &str, iban: &str| konto(name, "giro", "auszug", iban, "0");
    assert!(
        ungueltig(konto_speichern(&h, None, &k("bargeld", ""), false, HEUTE)).contains("Namen")
    );
    assert!(ungueltig(konto_speichern(&h, None, &k(" ", ""), false, HEUTE)).contains("Namen"));
    assert!(
        ungueltig(konto_speichern(
            &h,
            None,
            &k("Neu", "de00111122223333444455"),
            false,
            HEUTE
        ))
        .contains("Girokonto")
    );
    assert!(
        ungueltig(konto_speichern(
            &h,
            None,
            &k("Neu", "DE00 12"),
            false,
            HEUTE
        ))
        .contains("IBAN")
    );
    let mut falsch = k("Neu", "");
    falsch.waehrung = "Euro".into();
    assert!(ungueltig(konto_speichern(&h, None, &falsch, false, HEUTE)).contains("Währung"));
    falsch = k("Neu", "");
    falsch.besitzer = "Unbekannt".into();
    assert!(ungueltig(konto_speichern(&h, None, &falsch, false, HEUTE)).contains("Besitzer"));
    falsch = k("Neu", "");
    falsch.anfangsdatum = "2027-01-01".into();
    assert!(ungueltig(konto_speichern(&h, None, &falsch, false, HEUTE)).contains("Zukunft"));
    falsch = k("Neu", "");
    falsch.anfangssaldo = "zwölf".into();
    assert!(ungueltig(konto_speichern(&h, None, &falsch, false, HEUTE)).contains("Anfangssaldo"));

    // Bargeld mit Stand 50,00 € lässt sich nicht auflösen.
    assert!(ungueltig(erfassen::konto_aufloesen(&h, bar, HEUTE)).contains("50,00 €"));
}

#[test]
fn aufloesen_loeschen_und_reihenfolge() {
    let (_t, h, giro, bar) = mit_konten();
    let leer = anlegen(&h, &konto("Leer", "giro", "von_hand", "", "0"));
    let v = erfassen::konten_verwaltung(&h, HEUTE).unwrap();
    assert_eq!(
        v.konten.iter().map(|k| k.id).collect::<Vec<_>>(),
        [giro, bar, leer]
    );
    assert!(!v.konten[0].nach_oben && v.konten[0].nach_unten);
    assert!(v.konten[2].loeschbar);

    erfassen::konto_verschieben(&h, leer, true).unwrap();
    let v = erfassen::konten_verwaltung(&h, HEUTE).unwrap();
    assert_eq!(
        v.konten.iter().map(|k| k.id).collect::<Vec<_>>(),
        [giro, leer, bar]
    );

    // Mit Buchung: nicht löschbar, nur auflösen (Stand 0).
    buchung_erfassen(&h, &ausgabe(giro, "1.000", "Umzug"), HEUTE).unwrap();
    assert!(ungueltig(erfassen::konto_loeschen(&h, giro)).contains("nur auflösen"));
    erfassen::konto_aufloesen(&h, giro, HEUTE).unwrap();
    let v = erfassen::konten_verwaltung(&h, HEUTE).unwrap();
    let letztes = v.konten.last().unwrap();
    assert_eq!((letztes.id, letztes.aktiv), (giro, false));
    assert_eq!(letztes.zustand_text, "aufgelöst");
    assert_eq!(letztes.buchungen_text, "1 Buchung");
    // Aufgelöste Konten fehlen bei „+ Neu“.
    let neu = erfassen::neu_ansicht(&h, HEUTE).unwrap();
    assert!(neu.konten.iter().all(|k| k.id != giro));
    erfassen::konto_wieder_oeffnen(&h, giro).unwrap();
    assert!(
        erfassen::neu_ansicht(&h, HEUTE)
            .unwrap()
            .konten
            .iter()
            .any(|k| k.id == giro)
    );

    erfassen::konto_loeschen(&h, leer).unwrap();
    assert_eq!(
        erfassen::konten_verwaltung(&h, HEUTE).unwrap().konten.len(),
        2
    );
}

#[test]
fn beispielhaushalt_meldet_fehlenden_auszug_von_lena() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let v = zu_erledigen(&h, beispiel::HEUTE).unwrap();
    let titel: Vec<&str> = v.aufgaben.iter().map(|a| a.titel.as_str()).collect();
    assert!(titel.contains(&"Kontoauszug für Girokonto Lena fehlt"));
    // Andere Konten sind frisch belegt oder werden von Hand geführt.
    assert!(
        v.aufgaben
            .iter()
            .filter(|a| a.art == erfassen::ART_AUSZUG_FEHLT)
            .count()
            == 1
    );
    let neu = erfassen::neu_ansicht(&h, beispiel::HEUTE).unwrap();
    assert_eq!(neu.konten.len(), 6);
    assert_eq!(neu.heute, "30.11.2026");
    assert!(neu.konten.iter().any(|k| k.bargeld));
}

#[test]
fn kachel_offene_fristen_zaehlt_offene_aufgaben_mit_frist_frueheste_zuerst() {
    let (_t, h) = haushalt();
    let leer = aufgaben::fristen_kachel(&h, HEUTE).unwrap();
    assert_eq!(
        (leer.wert.as_str(), leer.untertitel.as_str()),
        ("0", "nichts in Sicht")
    );
    assert!(!leer.achtung);
    let melden = |schluessel: &str, titel: &str, faellig: Option<time::Date>| {
        aufgaben::melden(
            &h,
            &NeueAufgabe {
                schluessel,
                art: "vertraege.frist",
                titel,
                text: "",
                wichtig: false,
                faellig,
                bezug: None,
                antworten: vec![],
            },
            false,
        )
        .unwrap()
    };
    melden("f:spaeter", "Kündigung Handy", Some(date!(2026 - 12 - 04)));
    melden("f:ohne", "Ohne Frist", None);
    melden("f:heute", "Rückgabe Jacke", Some(HEUTE));
    melden("f:vorbei", "Garantie Toaster", Some(date!(2026 - 11 - 28)));
    let erledigt = melden(
        "f:erledigt",
        "Schon beantwortet",
        Some(date!(2026 - 12 - 01)),
    );
    aufgaben::erledigen(&h, erledigt, None, Quelle::Hand).unwrap();

    let k = aufgaben::fristen_kachel(&h, HEUTE).unwrap();
    assert_eq!(k.schluessel, "start:fristen");
    assert_eq!(k.wert, "3", "nur offene mit Frist");
    let zeilen: Vec<(&str, &str, bool)> = k
        .zeilen
        .iter()
        .map(|z| (z.titel.as_str(), z.frist.as_str(), z.achtung))
        .collect();
    assert_eq!(
        zeilen,
        [
            ("Garantie Toaster", "seit 28.11.2026 vorbei", true),
            ("Rückgabe Jacke", "heute", true),
            ("Kündigung Handy", "bis 04.12.2026", false),
        ]
    );
    assert_eq!(
        k.untertitel,
        "nächste: Garantie Toaster (seit 28.11.2026 vorbei)"
    );
    assert!(k.achtung);
}
