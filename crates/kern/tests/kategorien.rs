//! AP3 · Kategorien, Regeln, Aufteilen, Umbuchungen, Summen.
//! Abnahmefälle 6 (Umbuchung) und 7 (Aufteilen) stehen mit Nummer im Testnamen.

use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::kategorien::liste::{self, Anfrage, TeilWunsch};
use kern::kategorien::regeln::{self, NeueRegel, RegelArt, RegelHerkunft};
use kern::kategorien::summen::{self, Filter, KategorieFilter, PersonFilter};
use kern::kategorien::{self, aufteilen, umbuchungen};
use kern::{Cent, Haushalt, aufgaben, beispiel, datum, rechnen};
use time::Date;
use time::macros::date;

struct Probe {
    _dir: tempfile::TempDir,
    h: Haushalt,
    giro: i64,
    tagesgeld: i64,
    karte: i64,
    bar: i64,
}

const GIRO_IBAN: &str = "DE00 1111 2222 3333 4444 01";
const TAGESGELD_IBAN: &str = "DE00 5555 6666 7777 8888 02";

fn probe() -> Probe {
    let dir = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&dir.path().join("t.hhb"), "erfunden-123", "Probe").unwrap();
    // Diese Tests prüfen Regeln, Umbuchungen und Vorschläge. Das eingebaute Händlerwissen
    // (Schritt 7) ist hier aus; es hat eigene Tests in ki_kategorisieren.rs.
    kern::einstellungen::setzen(&h, kategorien::haendler::EINSTELLUNG, "nein").unwrap();
    buchungen::person_anlegen(&h, "Tom").unwrap();
    buchungen::person_anlegen(&h, "Lena").unwrap();
    let konto = |name: &str, bank: &str, art: KontoArt, besitzer: &str| {
        buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name,
                bank,
                art,
                besitzer,
                zugang: Zugang::VonHand,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 09 - 30),
                anfangssaldo: Cent::new(100_000),
            },
        )
        .unwrap()
    };
    let giro = konto("Girokonto", "Musterbank", KontoArt::Giro, "Tom");
    let tagesgeld = konto("Tagesgeld", "Sparbank", KontoArt::Tagesgeld, "gemeinsam");
    let karte = konto(
        "Kreditkarte",
        "Karten Finanz",
        KontoArt::Kreditkarte,
        "gemeinsam",
    );
    let bar = konto("Haushaltskasse", "zu Hause", KontoArt::Bargeld, "gemeinsam");
    Probe {
        _dir: dir,
        h,
        giro,
        tagesgeld,
        karte,
        bar,
    }
}

fn tag(text: &str) -> Date {
    datum::lesen(text).unwrap()
}

/// Bucht einen Umsatz wie ein Import: erfassen, dann `nach_dem_buchen`.
fn buchen(h: &Haushalt, konto: i64, am: &str, cent: i64, gegenpartei: &str, zweck: &str) -> i64 {
    let id = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id: konto,
            datum: tag(am),
            betrag: Cent::new(cent),
            gegenpartei,
            verwendungszweck: zweck,
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap();
    buchungen::nach_dem_buchen(h, &[id]).unwrap();
    id
}

fn detail(h: &Haushalt, id: i64) -> liste::BuchungDetail {
    liste::detail(h, id).unwrap()
}

fn november() -> Filter {
    Filter::zeitraum(date!(2026 - 11 - 01), date!(2026 - 11 - 30))
}

fn kategorie(h: &Haushalt, kennung: &str) -> i64 {
    kategorien::id_von(h, kennung).unwrap()
}

#[test]
fn standardkategorien_mit_festen_kennungen_und_unterkategorien() {
    let p = probe();
    let alle = kategorien::alle(&p.h).unwrap();
    for kennung in [
        "gehalt",
        "kindergeld",
        "unterhalt",
        "erstattung",
        "sonstige_einnahme",
        "wohnen",
        "energie",
        "lebensmittel",
        "mobilitaet",
        "versicherungen",
        "kredite",
        "abos",
        "kinder",
        "gesundheit",
        "freizeit",
        "bargeld",
        "umbuchung",
        "sonstiges",
    ] {
        let treffer: Vec<_> = alle
            .iter()
            .filter(|k| k.kennung.as_deref() == Some(kennung))
            .collect();
        assert_eq!(treffer.len(), 1, "{kennung} genau einmal");
        assert!(
            treffer[0].eltern_id.is_none(),
            "{kennung} ist Hauptkategorie"
        );
    }
    let wohnen = kategorie(&p.h, "wohnen");
    assert!(
        alle.iter()
            .any(|k| k.eltern_id == Some(wohnen) && k.pfad == "Wohnen › Miete")
    );
    assert_eq!(
        alle.iter()
            .find(|k| k.kennung.as_deref() == Some("gehalt"))
            .unwrap()
            .richtung,
        "einnahme"
    );
    assert_eq!(
        alle.iter()
            .find(|k| k.kennung.as_deref() == Some("umbuchung"))
            .unwrap()
            .richtung,
        "neutral"
    );
    // Gleicher Name auf gleicher Ebene wird nicht doppelt angelegt.
    assert!(kategorien::anlegen(&p.h, None, "wohnen", None).is_err());
    let neu = kategorien::anlegen(&p.h, Some(wohnen), "Garten", None).unwrap();
    assert_eq!(kategorien::finden(&p.h, neu).unwrap().richtung, "ausgabe");
    // Umbuchung lässt sich nicht ausblenden, andere schon.
    assert!(kategorien::ausblenden(&p.h, kategorie(&p.h, "umbuchung"), true).is_err());
    kategorien::ausblenden(&p.h, wohnen, true).unwrap();
    assert!(!kategorien::finden(&p.h, neu).unwrap().aktiv);
}

/// Abnahmefall 6: Umbuchung Giro → Tagesgeld ergibt zwei Seiten und null Haushaltsausgabe.
#[test]
fn abnahmefall_6_umbuchung_giro_tagesgeld_null_ausgabe() {
    let p = probe();
    let ab = buchen(
        &p.h,
        p.giro,
        "2026-11-27",
        -30_000,
        "Tagesgeld",
        "Dauerauftrag Sparen",
    );
    let an = buchen(
        &p.h,
        p.tagesgeld,
        "2026-11-28",
        30_000,
        "Tom Beispiel",
        "Dauerauftrag Sparen",
    );
    let d_ab = detail(&p.h, ab);
    let d_an = detail(&p.h, an);
    assert!(d_ab.umbuchung.is_some(), "Giro-Seite verbunden");
    assert!(d_an.umbuchung.is_some(), "Tagesgeld-Seite verbunden");
    assert_eq!(d_ab.kategorie.wert, "Umbuchung");
    assert_eq!(d_an.kategorie.wert, "Umbuchung");
    assert_eq!(d_ab.titel, "Umbuchung an Tagesgeld");
    assert_eq!(d_an.titel, "Umbuchung von Girokonto");

    let (einnahmen, ausgaben) = summen::einnahmen_ausgaben(&p.h, &november()).unwrap();
    assert_eq!(einnahmen.betrag.cent, 0);
    assert_eq!(ausgaben.betrag.cent, 0);
    assert!(summen::summen(&p.h, &november()).unwrap().is_empty());

    // Mit einer echten Ausgabe zählt nur diese.
    buchen(
        &p.h,
        p.giro,
        "2026-11-28",
        -4_250,
        "Bäckerei Beispiel",
        "Kartenzahlung",
    );
    let (_, ausgaben) = summen::einnahmen_ausgaben(&p.h, &november()).unwrap();
    assert_eq!(ausgaben.betrag.text, "−42,50 €");
    // Die Kontostände bleiben, was sie sind: Umbuchung ändert beide Konten.
    assert_eq!(
        rechnen::kontostand(&p.h, p.tagesgeld, date!(2026 - 11 - 30))
            .unwrap()
            .betrag
            .cent,
        130_000
    );
}

#[test]
fn umbuchung_ueber_iban_kreditkartenausgleich_und_bargeld() {
    let p = probe();
    kategorien_iban_setzen(&p);
    // Über die IBAN, obwohl der Text nichts verrät; Gegenstück erst später gebucht.
    let a = buchen(&p.h, p.giro, "2026-11-02", -5_000, "T. Beispiel", "Sparen");
    kategorien::gegen_iban_setzen(&p.h, a, TAGESGELD_IBAN).unwrap();
    kategorien::nach_dem_buchen(&p.h, &[a]).unwrap();
    assert_eq!(
        detail(&p.h, a).kategorie.wert,
        "Umbuchung",
        "IBAN eines eigenen Kontos"
    );
    assert!(detail(&p.h, a).umbuchung.is_none(), "Gegenstück fehlt noch");
    let b = buchen(&p.h, p.tagesgeld, "2026-11-03", 5_000, "Überweisung", "");
    assert!(
        detail(&p.h, b).umbuchung.is_some(),
        "jetzt als Paar erkannt"
    );

    // Kreditkartenausgleich: Gegenpartei ist die Kartenbank.
    let c = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -29_647,
        "Karten Finanz",
        "Abrechnung 10/2026",
    );
    let d = buchen(
        &p.h,
        p.karte,
        "2026-11-05",
        29_647,
        "Ausgleich",
        "Lastschrift",
    );
    assert!(detail(&p.h, c).umbuchung.is_some());
    assert!(detail(&p.h, d).umbuchung.is_some());

    // Bargeldabhebung mit eigenem Bargeld-Konto.
    let e = buchen(
        &p.h,
        p.giro,
        "2026-11-06",
        -20_000,
        "Geldautomat",
        "Bargeldauszahlung",
    );
    let f = buchen(&p.h, p.bar, "2026-11-06", 20_000, "Abhebung", "");
    assert!(detail(&p.h, e).umbuchung.is_some());
    assert!(detail(&p.h, f).umbuchung.is_some());

    let (einnahmen, ausgaben) = summen::einnahmen_ausgaben(&p.h, &november()).unwrap();
    assert_eq!((einnahmen.betrag.cent, ausgaben.betrag.cent), (0, 0));
}

fn kategorien_iban_setzen(p: &Probe) {
    // Konten-IBANs setzt sonst AP4 (Konten und Banken); hier über einen Auszug-Hinweis nicht nötig.
    let pfad = p.h.speicherort().to_path_buf();
    let conn = rusqlite_offen(&pfad, "erfunden-123");
    conn.execute(
        "UPDATE konto SET iban = ?1 WHERE id = ?2",
        (GIRO_IBAN, p.giro),
    )
    .unwrap();
    conn.execute(
        "UPDATE konto SET iban = ?1 WHERE id = ?2",
        (TAGESGELD_IBAN, p.tagesgeld),
    )
    .unwrap();
}

fn rusqlite_offen(pfad: &std::path::Path, passphrase: &str) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(pfad).unwrap();
    conn.pragma_update(None, "key", passphrase).unwrap();
    conn
}

#[test]
fn bargeldabhebung_ohne_bargeldkonto_ist_ausgabe_bargeld() {
    let dir = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&dir.path().join("t.hhb"), "erfunden-123", "Probe").unwrap();
    let giro = buchungen::konto_anlegen(
        &h,
        &NeuesKonto {
            name: "Girokonto",
            bank: "Musterbank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::VonHand,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 09 - 30),
            anfangssaldo: Cent::NULL,
        },
    )
    .unwrap();
    let a = buchen(
        &h,
        giro,
        "2026-11-06",
        -10_000,
        "Geldautomat Hauptstraße",
        "Auszahlung",
    );
    assert_eq!(detail(&h, a).kategorie.wert, "Bargeld");
    let (_, ausgaben) = summen::einnahmen_ausgaben(&h, &november()).unwrap();
    assert_eq!(ausgaben.betrag.cent, -10_000);
}

#[test]
fn umbuchung_nur_innerhalb_der_tage_stichtag_eingeschlossen() {
    let p = probe();
    // Genau 5 Tage auseinander (Standard, Schritt 7 · U): noch ein Paar.
    let a = buchen(&p.h, p.giro, "2026-11-01", -1_000, "Tagesgeld", "Sparen");
    let b = buchen(
        &p.h,
        p.tagesgeld,
        "2026-11-06",
        1_000,
        "Girokonto",
        "Sparen",
    );
    assert!(detail(&p.h, a).umbuchung.is_some());
    assert!(detail(&p.h, b).umbuchung.is_some());
    // 6 Tage auseinander, über den Monatswechsel: kein Paar.
    let c = buchen(&p.h, p.giro, "2026-11-28", -2_000, "Tagesgeld", "Sparen");
    let d = buchen(
        &p.h,
        p.tagesgeld,
        "2026-12-04",
        2_000,
        "Girokonto",
        "Sparen",
    );
    assert!(detail(&p.h, c).umbuchung.is_none());
    assert!(detail(&p.h, d).umbuchung.is_none());
    // Von Hand verbinden geht (bis 10 Tage).
    assert!(detail(&p.h, c).kandidaten.iter().any(|k| k.id == d));
    umbuchungen::verbinden(&p.h, c, d).unwrap();
    assert!(
        detail(&p.h, d)
            .umbuchung
            .unwrap()
            .notiz
            .contains("von Hand")
    );
}

#[test]
fn umbuchung_loesen_bleibt_geloest_und_verbinden_prueft_betraege() {
    let p = probe();
    let a = buchen(&p.h, p.giro, "2026-11-10", -7_500, "Tagesgeld", "Sparen");
    let b = buchen(
        &p.h,
        p.tagesgeld,
        "2026-11-10",
        7_500,
        "Girokonto",
        "Sparen",
    );
    assert!(detail(&p.h, a).umbuchung.is_some());
    umbuchungen::loesen(&p.h, a).unwrap();
    assert!(detail(&p.h, a).umbuchung.is_none());
    assert!(detail(&p.h, b).umbuchung.is_none());
    assert_eq!(detail(&p.h, a).kategorie.wert, "ohne Kategorie");
    // Erneutes Erkennen verbindet sie nicht wieder.
    kategorien::nach_dem_buchen(&p.h, &[a, b]).unwrap();
    assert!(detail(&p.h, a).umbuchung.is_none());
    // Lösen ohne Paar und Verbinden mit falschem Betrag sind Fehler.
    assert!(umbuchungen::loesen(&p.h, a).is_err());
    let c = buchen(&p.h, p.tagesgeld, "2026-11-11", 7_000, "Irgendwer", "");
    let fehler = umbuchungen::verbinden(&p.h, a, c).unwrap_err().to_string();
    assert!(fehler.contains("Beträge passen nicht"), "{fehler}");
    umbuchungen::verbinden(&p.h, a, b).unwrap();
    assert!(detail(&p.h, a).umbuchung.is_some());
}

/// Abnahmefall 7: 100 € → 60/25/15 centgenau; zählt nur über die Teile, nicht doppelt.
#[test]
fn abnahmefall_7_aufteilen_100_euro_60_25_15_centgenau() {
    let p = probe();
    let id = buchen(
        &p.h,
        p.giro,
        "2026-11-12",
        -10_000,
        "Kaufhaus Beispiel",
        "Einkauf",
    );
    let lebensmittel = kategorie(&p.h, "lebensmittel");
    let haushalt = kategorie(&p.h, "haushalt");
    let kinder = kategorie(&p.h, "kinder");
    let wunsch = |wert: &str, k: i64, person: Option<i64>| TeilWunsch {
        wert: wert.into(),
        kategorie: Some(k),
        person,
        notiz: String::new(),
    };
    liste::aufteilen_aus_eingabe(
        &p.h,
        id,
        "prozent",
        &[
            wunsch("60", lebensmittel, None),
            wunsch("25 %", haushalt, Some(2)),
            wunsch("15", kinder, None),
        ],
    )
    .unwrap();
    let teile = aufteilen::teile(&p.h, id).unwrap();
    let betraege: Vec<i64> = teile.iter().map(|t| t.betrag.als_cent()).collect();
    assert_eq!(betraege, vec![-6_000, -2_500, -1_500]);
    assert_eq!(
        teile.iter().map(|t| t.betrag).sum::<Cent>(),
        Cent::new(-10_000)
    );

    let je = summen::je_kategorie(&p.h, &november()).unwrap();
    let wert = |name: &str| {
        je.iter()
            .find(|s| s.kennzahl.titel == name)
            .unwrap()
            .kennzahl
            .betrag
            .cent
    };
    assert_eq!(wert("Lebensmittel"), -6_000);
    assert_eq!(wert("Haushalt"), -2_500);
    assert_eq!(wert("Kinder"), -1_500);
    let (_, ausgaben) = summen::einnahmen_ausgaben(&p.h, &november()).unwrap();
    assert_eq!(ausgaben.betrag.cent, -10_000, "nicht doppelt gezählt");
    assert_eq!(kategorien::anzahl_ohne_kategorie(&p.h).unwrap(), 0);

    // Person: nur Lenas Teil zählt für Lena.
    let lena = Filter {
        person: PersonFilter::Person(2),
        ..november()
    };
    assert_eq!(
        summen::einnahmen_ausgaben(&p.h, &lena)
            .unwrap()
            .1
            .betrag
            .cent,
        -2_500
    );

    // Ein Drittel geht nicht glatt auf: Rest-Cent an den ersten Teil.
    let drittel = buchen(&p.h, p.giro, "2026-11-13", -10_000, "Kaufhaus Beispiel", "");
    liste::aufteilen_aus_eingabe(
        &p.h,
        drittel,
        "betrag",
        &[
            wunsch("33,34", lebensmittel, None),
            wunsch("33,33", haushalt, None),
            wunsch("33,33", kinder, None),
        ],
    )
    .unwrap();
    // Falsche Summe: verständlicher Fehler, nichts geändert.
    let fehler = liste::aufteilen_aus_eingabe(
        &p.h,
        drittel,
        "betrag",
        &[
            wunsch("50,00", lebensmittel, None),
            wunsch("45,00", haushalt, None),
        ],
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        fehler,
        "Die Teile ergeben 95,00 €, die Buchung hat 100,00 €. Es fehlen 5,00 €."
    );
    assert_eq!(aufteilen::teile(&p.h, drittel).unwrap().len(), 3);
    let fehler = liste::aufteilen_aus_eingabe(
        &p.h,
        drittel,
        "prozent",
        &[
            wunsch("60", lebensmittel, None),
            wunsch("30", haushalt, None),
        ],
    )
    .unwrap_err()
    .to_string();
    assert_eq!(fehler, "Die Prozente ergeben 90 %, nicht 100 %.");

    // Aufheben: wieder ein ganzer Umsatz ohne Kategorie.
    aufteilen::aufheben(&p.h, id).unwrap();
    assert!(!detail(&p.h, id).aufgeteilt);
    assert_eq!(kategorien::anzahl_ohne_kategorie(&p.h).unwrap(), 1);
}

#[test]
fn regeln_stichwort_gegenpartei_iban_und_vorrang() {
    let p = probe();
    let neu = |art, muster: &str, kennung: &str, vorrang| {
        regeln::anlegen(
            &p.h,
            &NeueRegel {
                art,
                muster,
                kategorie_id: kategorie(&p.h, kennung),
                vorrang,
            },
            RegelHerkunft::Hand,
        )
        .unwrap()
    };
    let rewe = neu(RegelArt::Stichwort, "REWE", "lebensmittel", 0);
    neu(RegelArt::Gegenpartei, "Stadtwerke Muster", "energie", 0);
    neu(RegelArt::Iban, "DE00 9999 8888 7777 6666 55", "wohnen", 0);

    let a = buchen(
        &p.h,
        p.giro,
        "2026-11-04",
        -2_000,
        "REWE-Markt 123",
        "Kartenzahlung",
    );
    assert_eq!(detail(&p.h, a).kategorie.wert, "Lebensmittel");
    assert!(detail(&p.h, a).kategorie.notiz.contains("Regel „REWE“"));
    let b = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -9_600,
        "Stadtwerke Muster GmbH",
        "Abschlag",
    );
    assert_eq!(detail(&p.h, b).kategorie.wert, "Energie");
    // „Stadtwerke Muster“ passt nicht auf „Stadtwerke Musterstadt“ (ganze Wörter).
    let c = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -100,
        "Stadtwerke Musterstadt",
        "",
    );
    assert_eq!(detail(&p.h, c).kategorie.wert, "ohne Kategorie");

    // IBAN-Regel schlägt Stichwort-Regel bei gleichem Vorrang.
    let d_id = buchungen::umsatz_erfassen(
        &p.h,
        &NeuerUmsatz {
            konto_id: p.giro,
            datum: tag("2026-11-06"),
            betrag: Cent::new(-124_000),
            gegenpartei: "REWE Immobilien",
            verwendungszweck: "Miete",
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie: None,
        },
    )
    .unwrap();
    kategorien::gegen_iban_setzen(&p.h, d_id, "de00999988887777666655").unwrap();
    buchungen::nach_dem_buchen(&p.h, &[d_id]).unwrap();
    assert_eq!(detail(&p.h, d_id).kategorie.wert, "Wohnen");
    // Höherer Vorrang gewinnt aber.
    regeln::aendern(
        &p.h,
        rewe,
        &NeueRegel {
            art: RegelArt::Stichwort,
            muster: "REWE",
            kategorie_id: kategorie(&p.h, "lebensmittel"),
            vorrang: 10,
        },
    )
    .unwrap();
    assert_eq!(detail(&p.h, d_id).kategorie.wert, "Lebensmittel");
    // Trefferzahl
    assert_eq!(regeln::treffer(&p.h).unwrap().get(&rewe).copied(), Some(2));
    // Gelöschte Regel: Zuordnung bleibt.
    regeln::loeschen(&p.h, rewe).unwrap();
    assert_eq!(detail(&p.h, a).kategorie.wert, "Lebensmittel");
    // Ungültige Muster
    assert!(
        regeln::anlegen(
            &p.h,
            &NeueRegel {
                art: RegelArt::Stichwort,
                muster: " ",
                kategorie_id: kategorie(&p.h, "lebensmittel"),
                vorrang: 0
            },
            RegelHerkunft::Hand
        )
        .is_err()
    );
}

#[test]
fn von_hand_schlaegt_regel() {
    let p = probe();
    let a = buchen(
        &p.h,
        p.giro,
        "2026-11-04",
        -2_000,
        "REWE Markt",
        "Kartenzahlung",
    );
    kategorien::kategorie_setzen(&p.h, a, Some(kategorie(&p.h, "freizeit")), false).unwrap();
    regeln::anlegen(
        &p.h,
        &NeueRegel {
            art: RegelArt::Stichwort,
            muster: "REWE",
            kategorie_id: kategorie(&p.h, "lebensmittel"),
            vorrang: 100,
        },
        RegelHerkunft::Hand,
    )
    .unwrap();
    kategorien::nach_dem_buchen(&p.h, &[a]).unwrap();
    regeln::auf_alle_anwenden(&p.h).unwrap();
    let d = detail(&p.h, a);
    assert_eq!(d.kategorie.wert, "Freizeit");
    assert_eq!(d.kategorie.notiz, "von Hand zugeordnet");
    // Eine neue Buchung bekommt die Regel.
    let b = buchen(
        &p.h,
        p.giro,
        "2026-11-05",
        -1_000,
        "REWE Markt",
        "Kartenzahlung",
    );
    assert_eq!(detail(&p.h, b).kategorie.wert, "Lebensmittel");
}

#[test]
fn kuenftig_immer_so_legt_regel_an() {
    let p = probe();
    let a = buchen(
        &p.h,
        p.giro,
        "2026-11-04",
        -2_990,
        "Fitnessstudio Hafen",
        "Beitrag",
    );
    let b = buchen(
        &p.h,
        p.giro,
        "2026-10-04",
        -2_990,
        "Fitnessstudio Hafen",
        "Beitrag",
    );
    assert_eq!(kategorien::anzahl_ohne_kategorie(&p.h).unwrap(), 2);
    let regel = kategorien::kategorie_setzen(
        &p.h,
        a,
        Some(kategorie(&p.h, "abos.mitgliedschaften")),
        true,
    )
    .unwrap()
    .expect("Regel angelegt");
    // Vorhandene ohne Kategorie bekommen sie gleich mit.
    assert_eq!(detail(&p.h, b).kategorie.wert, "Abos › Mitgliedschaften");
    let c = buchen(
        &p.h,
        p.giro,
        "2026-12-04",
        -2_990,
        "FITNESSSTUDIO HAFEN",
        "Beitrag",
    );
    assert_eq!(detail(&p.h, c).kategorie.wert, "Abos › Mitgliedschaften");
    assert_eq!(regeln::treffer(&p.h).unwrap()[&regel], 2);
    // Nochmal mit anderer Kategorie: dieselbe Regel wird umgestellt, keine zweite.
    let regel2 = kategorien::kategorie_setzen(&p.h, a, Some(kategorie(&p.h, "freizeit")), true)
        .unwrap()
        .unwrap();
    assert_eq!(regel, regel2);
    assert_eq!(regeln::alle(&p.h).unwrap().len(), 1);
    assert_eq!(detail(&p.h, c).kategorie.wert, "Freizeit");
}

#[test]
fn regelvorschlag_nach_drei_gleichen_handzuordnungen() {
    let p = probe();
    let lebensmittel = kategorie(&p.h, "lebensmittel");
    let mut ids = Vec::new();
    for t in ["2026-11-03", "2026-11-10", "2026-11-17"] {
        let id = buchen(&p.h, p.giro, t, -500, "Hofladen Beispiel", "Einkauf");
        // Ab der dritten gäbe es einen Vorschlag aus früheren Buchungen; von Hand setzen wir trotzdem.
        kategorien::kategorie_setzen(&p.h, id, Some(lebensmittel), false).unwrap();
        ids.push(id);
    }
    let offen = aufgaben::offene(&p.h).unwrap();
    let vorschlag = offen
        .iter()
        .find(|a| a.art == "kategorien.regelvorschlag")
        .expect("Regelvorschlag gemeldet");
    assert_eq!(vorschlag.titel, "Regel für „Hofladen Beispiel“ anlegen?");
    let antworten: Vec<&str> = vorschlag
        .antworten
        .iter()
        .map(|a| a.text.as_str())
        .collect();
    assert_eq!(antworten, ["Regel anlegen", "Nein danke"]);

    aufgaben::beantworten(
        &p.h,
        vorschlag.id,
        Some("regel_anlegen"),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    let alle = regeln::alle(&p.h).unwrap();
    assert_eq!(alle.len(), 1);
    assert_eq!(alle[0].muster, "Hofladen Beispiel");
    let neu = buchen(&p.h, p.giro, "2026-11-24", -700, "Hofladen Beispiel", "");
    assert_eq!(
        detail(&p.h, neu).kategorie.notiz,
        "automatisch per Regel „Hofladen Beispiel“"
    );
}

#[test]
fn regelvorschlag_nein_danke_kommt_nicht_wieder() {
    let p = probe();
    let freizeit = kategorie(&p.h, "freizeit");
    for t in ["2026-11-03", "2026-11-10", "2026-11-17"] {
        let id = buchen(&p.h, p.giro, t, -500, "Kiosk Beispiel", "");
        kategorien::kategorie_setzen(&p.h, id, Some(freizeit), false).unwrap();
    }
    let id = aufgaben::offene(&p.h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == "kategorien.regelvorschlag")
        .unwrap()
        .id;
    aufgaben::beantworten(&p.h, id, Some("nein"), kern::datei::Quelle::Hand).unwrap();
    let vierte = buchen(&p.h, p.giro, "2026-11-24", -500, "Kiosk Beispiel", "");
    kategorien::kategorie_setzen(&p.h, vierte, Some(freizeit), false).unwrap();
    assert!(
        aufgaben::offene(&p.h)
            .unwrap()
            .iter()
            .all(|a| a.art != "kategorien.regelvorschlag")
    );
    assert!(regeln::alle(&p.h).unwrap().is_empty());
}

#[test]
fn vorschlag_aus_frueheren_buchungen_und_bestaetigen() {
    let p = probe();
    let lebensmittel = kategorie(&p.h, "lebensmittel");
    for t in ["2026-11-03", "2026-11-10"] {
        let id = buchen(&p.h, p.giro, t, -300, "Bäckerei Beispiel", "");
        kategorien::kategorie_setzen(&p.h, id, Some(lebensmittel), false).unwrap();
    }
    let neu = buchen(&p.h, p.giro, "2026-11-17", -300, "Bäckerei Beispiel", "");
    let d = detail(&p.h, neu);
    assert!(d.vorschlag);
    assert_eq!(d.kategorie.wert, "Lebensmittel");
    kategorien::vorschlag_bestaetigen(&p.h, neu).unwrap();
    let d = detail(&p.h, neu);
    assert!(!d.vorschlag);
    assert_eq!(d.kategorie.notiz, "von Hand zugeordnet");
}

#[test]
fn sammelaufgabe_ohne_kategorie_erledigt_sich_selbst() {
    let p = probe();
    let titel = |h: &Haushalt| {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .find(|a| a.art == "kategorien.ohne_kategorie")
            .map(|a| a.titel)
    };
    assert_eq!(titel(&p.h), None);
    let a = buchen(&p.h, p.giro, "2026-11-03", -300, "Unbekannt A", "");
    assert_eq!(titel(&p.h).as_deref(), Some("1 Buchung ohne Kategorie"));
    let b = buchen(&p.h, p.giro, "2026-11-04", -300, "Unbekannt B", "");
    assert_eq!(titel(&p.h).as_deref(), Some("2 Buchungen ohne Kategorie"));
    kategorien::kategorie_setzen(&p.h, a, Some(kategorie(&p.h, "sonstiges")), false).unwrap();
    kategorien::kategorie_setzen(&p.h, b, Some(kategorie(&p.h, "sonstiges")), false).unwrap();
    assert_eq!(titel(&p.h), None);
    // Kommt wieder, wenn eine neue ohne Kategorie kommt.
    buchen(&p.h, p.giro, "2026-11-05", -300, "Unbekannt C", "");
    assert_eq!(titel(&p.h).as_deref(), Some("1 Buchung ohne Kategorie"));
}

#[test]
fn summen_monatswechsel_und_stichtag_eingeschlossen() {
    let p = probe();
    let lebensmittel = kategorie(&p.h, "lebensmittel");
    for (t, cent) in [
        ("2026-10-31", -1_000),
        ("2026-11-01", -2_000),
        ("2026-11-30", -3_000),
        ("2026-12-01", -4_000),
    ] {
        let id = buchen(&p.h, p.giro, t, cent, "Markt", "");
        kategorien::kategorie_setzen(&p.h, id, Some(lebensmittel), false).unwrap();
    }
    let gehalt = buchen(&p.h, p.giro, "2026-11-30", 300_000, "Arbeitgeber", "Gehalt");
    kategorien::kategorie_setzen(&p.h, gehalt, Some(kategorie(&p.h, "gehalt")), false).unwrap();

    let je = summen::je_kategorie(&p.h, &november()).unwrap();
    assert_eq!(je.len(), 2);
    assert_eq!(je[0].kennzahl.titel, "Gehalt", "Einnahmen zuerst");
    assert_eq!(je[1].kennzahl.betrag.text, "−50,00 €");
    assert_eq!(je[1].anzahl, 2);
    assert_eq!(
        je[1].kennzahl.schluessel,
        "kategorie:lebensmittel:2026-11-01:2026-11-30"
    );
    let (e, a) = summen::einnahmen_ausgaben(&p.h, &november()).unwrap();
    assert_eq!(e.betrag.text, "3.000,00 €");
    assert_eq!(a.betrag.text, "−50,00 €");
    assert_eq!(e.schluessel, "einnahmen:2026-11-01:2026-11-30");
    // Ein einzelner Tag: von = bis.
    let tag = Filter::zeitraum(date!(2026 - 11 - 30), date!(2026 - 11 - 30));
    assert_eq!(
        summen::einnahmen_ausgaben(&p.h, &tag)
            .unwrap()
            .1
            .betrag
            .cent,
        -3_000
    );
    // Rechenweg nennt die Kategorien und ergibt die Summe.
    let zeilen: i64 = a.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(zeilen, a.betrag.cent);
}

#[test]
fn liste_filter_seitenweise_und_klick_auf_kategoriesumme() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let alle = liste::ansicht(&h, heute, &Anfrage::default()).unwrap();
    assert_eq!(alle.monat_text, "November 2026");
    // Schritt 9 · G: zehn Buchungen mehr im November (Erstattungen im Beispiel); eine Seite hat 50.
    assert_eq!(alle.zeilen.len(), 50);
    assert_eq!(alle.zeilen[0].datum, "30.11.");
    assert_eq!(alle.anzahl_text, "55 von 100 Buchungen, davon 2 vorgemerkt");
    assert_eq!(alle.monate.first().unwrap().text, "November 2026");
    assert_eq!(alle.monate.last().unwrap().text, "Oktober 2026");
    assert_eq!(alle.vorheriger.as_deref(), Some("2026-10"));

    // Seitenweise
    let s2 = liste::ansicht_mit_seitengroesse(
        &h,
        heute,
        &Anfrage {
            seite: Some(3),
            ..Anfrage::default()
        },
        20,
    )
    .unwrap();
    assert_eq!((s2.seite, s2.seiten, s2.zeilen.len()), (3, 3, 15));
    assert_eq!(s2.seiten_text, "Seite 3 von 3");

    // Klick auf die Kategoriesumme „Lebensmittel“ filtert die Liste; gleiche Zahl, gleicher Wert.
    let lm = alle
        .kategorie_summen
        .iter()
        .find(|s| s.name == "Lebensmittel")
        .unwrap();
    let gefiltert = liste::ansicht(
        &h,
        heute,
        &Anfrage {
            kategorie: lm.wert.clone(),
            ..Anfrage::default()
        },
    )
    .unwrap();
    // Eine aufgeteilte Buchung erscheint mit „aufgeteilt“ – sie hat einen Teil in Lebensmittel.
    assert!(
        gefiltert.zeilen.iter().all(
            |z| z.kategorie.text.starts_with("Lebensmittel") || z.kategorie.art == "aufgeteilt"
        )
    );
    assert!(
        gefiltert
            .zeilen
            .iter()
            .any(|z| z.kategorie.art == "aufgeteilt")
    );
    assert_eq!(gefiltert.ausgaben.betrag, lm.kennzahl.betrag);
    let lm2 = gefiltert
        .kategorie_summen
        .iter()
        .find(|s| s.wert == lm.wert)
        .unwrap();
    assert!(lm2.gewaehlt);
    assert_eq!(
        lm2.kennzahl, lm.kennzahl,
        "Summen je Kategorie bleiben beim Filtern gleich"
    );

    // Text, Konto, Person
    let rewe = liste::ansicht(
        &h,
        heute,
        &Anfrage {
            text: "rewe".into(),
            ..Anfrage::default()
        },
    )
    .unwrap();
    assert_eq!(rewe.zeilen.len(), 4);
    let bar = liste::ansicht(
        &h,
        heute,
        &Anfrage {
            konto: Some(6),
            ..Anfrage::default()
        },
    )
    .unwrap();
    assert!(bar.zeilen.iter().all(|z| z.konto == "Bargeld"));
    let tom = liste::ansicht(
        &h,
        heute,
        &Anfrage {
            person: "person:1".into(),
            ..Anfrage::default()
        },
    )
    .unwrap();
    assert!(tom.zeilen.iter().all(|z| z.konto == "Girokonto Tom"));
    assert_eq!(tom.einnahmen.betrag.text, "3.150,00 €");
    // Monat zurück
    let okt = liste::ansicht(
        &h,
        heute,
        &Anfrage {
            monat: Some("2026-10".into()),
            ..Anfrage::default()
        },
    )
    .unwrap();
    assert_eq!(okt.zeilen.len(), 45);
    assert_eq!(okt.einnahmen.betrag.text, "5.758,00 €");
}

#[test]
fn beispielhaushalt_zugeordnet_kontostaende_unveraendert() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    let k = kern::ansicht::konten(&h, heute).unwrap();
    assert_eq!(k.summe.betrag.text, "8.111,20 €");

    // Alle Textkategorien sind überführt; nur das Fitnessstudio hat keine.
    assert_eq!(kategorien::anzahl_ohne_kategorie(&h).unwrap(), 1);
    let offen = aufgaben::offene(&h).unwrap();
    assert!(offen.iter().any(|a| a.titel == "1 Buchung ohne Kategorie"));

    let nov = liste::ansicht(&h, heute, &Anfrage::default()).unwrap();
    let zeile = |name: &str, tag: &str| {
        nov.zeilen
            .iter()
            .find(|z| z.name == name && z.datum == tag)
            .unwrap_or_else(|| panic!("{name} {tag}"))
            .clone()
    };
    assert_eq!(
        zeile("Elektro Beispiel GmbH", "24.11.").kategorie.text,
        "Wohnen › Reparatur"
    );
    assert_eq!(
        zeile("Bäckerei Krume", "30.11.").kategorie.text,
        "Lebensmittel (Vorschlag)"
    );
    assert_eq!(zeile("Bäckerei Krume", "30.11.").kategorie.art, "vorschlag");
    assert_eq!(
        zeile("Fitnessstudio Hafenkante", "26.11.").kategorie.art,
        "ohne"
    );
    assert_eq!(
        zeile("Umbuchung an Tagesgeld", "27.11.").kategorie.art,
        "umbuchung"
    );
    assert_eq!(
        zeile("Umbuchung von Gemeinschaftskonto", "27.11.")
            .betrag
            .text,
        "+300,00 €"
    );
    assert_eq!(zeile("Muster GmbH", "27.11.").betrag.text, "+3.150,00 €");
    assert_eq!(zeile("Beispiel AG", "15.11.").kategorie.text, "Gehalt");

    // Alle Umbuchungen sind Paare (Okt und Nov je 10 Seiten in 5 Paaren … insgesamt 22 Umsätze,
    // dazu Lenas Sparrate: 2 Paare über die Person „Lena Beispiel“, Schritt 7 · U).
    let paare: i64 = kern_abfrage(
        &h,
        "SELECT COUNT(*) FROM umsatz WHERE gegenbuchung_id IS NOT NULL",
    );
    assert_eq!(paare, 26);
    let umbuchung_ohne_paar: i64 = kern_abfrage(
        &h,
        "SELECT COUNT(*) FROM umsatz WHERE kategorie = 'Umbuchung' AND gegenbuchung_id IS NULL",
    );
    assert_eq!(umbuchung_ohne_paar, 0);

    // Einnahmen November: Gehälter und Kindergeld, ohne Umbuchungen; dazu (Schritt 9 · G) der
    // Verkauf eines Kinderwagens (75 €) und eine noch nicht verbundene Gutschrift (25 €).
    assert_eq!(nov.einnahmen.betrag.text, "5.658,00 €");
    // Summe der Kategorien = Einnahmen + Ausgaben.
    let kategorien_summe: i64 = nov
        .kategorie_summen
        .iter()
        .map(|s| s.kennzahl.betrag.cent)
        .sum();
    assert_eq!(
        kategorien_summe,
        nov.einnahmen.betrag.cent + nov.ausgaben.betrag.cent
    );
    assert!(nov.kategorie_summen.iter().all(|s| s.name != "Umbuchung"));
    // Rechenwege gehen auf.
    for s in &nov.kategorie_summen {
        let zeilen: i64 = s
            .kennzahl
            .rechenweg
            .iter()
            .filter(|z| !z.text.starts_with("davon"))
            .map(|z| z.betrag.cent)
            .sum();
        assert_eq!(zeilen, s.kennzahl.betrag.cent, "{}", s.name);
    }
    // Erneutes Durchlaufen ändert nichts (keine doppelten Paare, keine neuen Aufgaben).
    let ids: Vec<i64> = (1..=90).collect();
    kategorien::nach_dem_buchen(&h, &ids).unwrap();
    assert_eq!(liste::ansicht(&h, heute, &Anfrage::default()).unwrap(), nov);
    let _ = KategorieFilter::Alle;
}

fn kern_abfrage(h: &Haushalt, sql: &str) -> i64 {
    let conn = rusqlite_offen(h.speicherort(), beispiel::PASSPHRASE);
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn kategorie_von_hand_laesst_sich_zuruecknehmen_herkunft_und_regel_wie_vorher() {
    let p = probe();
    let miete = kategorie(&p.h, "wohnen.miete");
    regeln::anlegen(
        &p.h,
        &NeueRegel {
            art: RegelArt::Gegenpartei,
            muster: "Hausverwaltung Beispiel",
            kategorie_id: miete,
            vorrang: 0,
        },
        RegelHerkunft::Hand,
    )
    .unwrap();
    let a = buchen(
        &p.h,
        p.giro,
        "01.11.2026",
        -124_000,
        "Hausverwaltung Beispiel",
        "Miete 11/2026",
    );
    kategorien::nach_dem_buchen(&p.h, &[a]).unwrap();
    let vorher = detail(&p.h, a);
    assert_eq!(vorher.kategorie.wert, "Wohnen › Miete");

    let rueckweg = kategorien::kategorie_setzen_mit_rueckweg(
        &p.h,
        a,
        Some(kategorie(&p.h, "freizeit")),
        false,
    )
    .unwrap()
    .expect("ohne Regel lässt sich zurücknehmen");
    assert_eq!(detail(&p.h, a).kategorie.wert, "Freizeit");

    kategorien::kategorie_zuruecknehmen(&p.h, a, &rueckweg).unwrap();
    let danach = detail(&p.h, a);
    assert_eq!(danach.kategorie.wert, vorher.kategorie.wert);
    assert_eq!(
        danach.kategorie.notiz, vorher.kategorie.notiz,
        "wieder „per Regel“, nicht „von Hand“"
    );
}

#[test]
fn kategorie_mit_kuenftig_immer_so_bietet_kein_zuruecknehmen() {
    let p = probe();
    let a = buchen(
        &p.h,
        p.giro,
        "03.11.2026",
        -2_990,
        "Fitnessstudio Hafenkante",
        "Beitrag",
    );
    let rueckweg =
        kategorien::kategorie_setzen_mit_rueckweg(&p.h, a, Some(kategorie(&p.h, "freizeit")), true)
            .unwrap();
    assert!(
        rueckweg.is_none(),
        "die Regel wirkt schon auf andere Buchungen"
    );
}

#[test]
fn zuruecknehmen_ohne_kategorie_meldet_wieder_ohne_kategorie() {
    let p = probe();
    let a = buchen(&p.h, p.giro, "04.11.2026", -1_000, "Kiosk Beispiel", "bar");
    kategorien::nach_dem_buchen(&p.h, &[a]).unwrap();
    assert_eq!(kategorien::anzahl_ohne_kategorie(&p.h).unwrap(), 1);
    let rueckweg = kategorien::kategorie_setzen_mit_rueckweg(
        &p.h,
        a,
        Some(kategorie(&p.h, "freizeit")),
        false,
    )
    .unwrap()
    .unwrap();
    assert_eq!(kategorien::anzahl_ohne_kategorie(&p.h).unwrap(), 0);
    kategorien::kategorie_zuruecknehmen(&p.h, a, &rueckweg).unwrap();
    assert_eq!(kategorien::anzahl_ohne_kategorie(&p.h).unwrap(), 1);
    let offen = aufgaben::offene(&p.h).unwrap();
    assert!(offen.iter().any(|x| x.titel == "1 Buchung ohne Kategorie"));
}

/// Im Beispielhaushalt sind Zuordnungen der KI und des Händlerwissens zu sehen
/// und zu filtern. Die Herkunft ändert keine Zahl: Der November bleibt bei 5.181,04 € Ausgaben (Schritt 9 · G: 100,00 € mehr durch die Erstattungs-Beispiele).
/// „Stimmt so“ macht daraus eine Zuordnung von Hand; Regeln lassen sich so nicht „bestätigen“.
#[test]
fn herkunft_ki_und_haendler_sichtbar_filterbar_und_bestaetigbar() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = date!(2026 - 11 - 30);
    let anfrage = |herkunft: &str| Anfrage {
        monat: Some("2026-11".into()),
        herkunft: herkunft.into(),
        ..Default::default()
    };
    let alle = liste::ansicht(&h, heute, &anfrage("")).unwrap();
    assert_eq!(alle.ausgaben.betrag.text, "−5.181,04 €");
    let arten: Vec<&str> = alle
        .herkunft_marken
        .values()
        .map(|m| m.art.as_str())
        .collect();
    // Zeichen gibt es für die Zeilen der gezeigten Seite (50); seit Schritt 9 · G hat der November
    // 55 Buchungen, eine Zuordnung des Händlerwissens vom Monatsanfang steht auf Seite 2.
    assert_eq!(arten.iter().filter(|a| **a == "ki").count(), 3);
    assert_eq!(arten.iter().filter(|a| **a == "haendler").count(), 2);
    assert!(alle.herkunft_hinweis.is_none());

    let ki = liste::ansicht(&h, heute, &anfrage("ki")).unwrap();
    assert_eq!(ki.zeilen.len(), 3);
    assert!(
        ki.zeilen
            .iter()
            .all(|z| ki.herkunft_marken[&z.id.to_string()].kurz == "KI")
    );
    assert_eq!(
        ki.herkunft_hinweis.as_deref(),
        Some(
            "3 Buchungen von der KI zugeordnet im November 2026. Zum Prüfen eine Zeile öffnen: „Stimmt so“ bestätigt, „Ändern“ korrigiert – auf Wunsch künftig immer so."
        )
    );
    assert!(ki.ausgaben.schluessel.ends_with("|herkunft=ki"));
    // Die Summe passt zu den Zeilen (Onlineshop 178,27 + 39,95, Kinderkleidung 120,00).
    assert_eq!(ki.ausgaben.betrag.text, "−338,22 €");

    // Alle Herkünfte zusammen ergeben wieder die ganze Zahl der Buchungen.
    let mut zeilen = 0;
    for p in alle.herkuenfte.iter().filter(|p| !p.wert.is_empty()) {
        zeilen += liste::ansicht(&h, heute, &anfrage(&p.wert))
            .unwrap()
            .anzahl_text
            .split(' ')
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap();
    }
    // Alle Zeilen des Monats (eine Seite reicht seit Schritt 9 · G nicht mehr).
    let umbuchungen = liste::ansicht_mit_seitengroesse(&h, heute, &anfrage(""), 500)
        .unwrap()
        .zeilen
        .iter()
        .filter(|z| z.kategorie.art == "umbuchung")
        .count();
    let gesamt: usize = alle.anzahl_text.split(' ').next().unwrap().parse().unwrap();
    assert_eq!(zeilen + umbuchungen, gesamt);
    assert!(liste::ansicht(&h, heute, &anfrage("unsinn")).is_err());

    // „Stimmt so“ für die KI und das Händlerwissen.
    let id = ki.zeilen[0].id;
    let d = liste::detail(&h, id).unwrap();
    assert!(d.von_der_ki);
    assert_eq!(d.bestaetigen_text.as_deref(), Some("Stimmt so"));
    kategorien::vorschlag_bestaetigen(&h, id).unwrap();
    let d = liste::detail(&h, id).unwrap();
    assert_eq!(d.kategorie.notiz, "von Hand zugeordnet");
    assert!(!d.von_der_ki && d.herkunft_marke.is_none() && d.bestaetigen_text.is_none());
    let haendler = liste::ansicht(&h, heute, &anfrage("haendler")).unwrap();
    let id = haendler.zeilen[0].id;
    assert_eq!(
        liste::detail(&h, id).unwrap().herkunft_marke.unwrap().kurz,
        "Händler"
    );
    kategorien::vorschlag_bestaetigen(&h, id).unwrap();
    assert_eq!(
        liste::ansicht(&h, heute, &anfrage("haendler"))
            .unwrap()
            .zeilen
            .len(),
        2
    );
    // Eine Regel hat nichts zu bestätigen.
    let regel = liste::ansicht(&h, heute, &anfrage("regel")).unwrap().zeilen[0].id;
    assert!(liste::detail(&h, regel).unwrap().bestaetigen_text.is_none());
    assert!(kategorien::vorschlag_bestaetigen(&h, regel).is_err());
    // Und keine Zahl hat sich geändert.
    assert_eq!(
        liste::ansicht(&h, heute, &anfrage(""))
            .unwrap()
            .ausgaben
            .betrag
            .text,
        "−5.181,04 €"
    );
}
