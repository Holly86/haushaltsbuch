//! Schritt 9 · K: Zinsvergleich mit der Bundesbank (MFI-Zinsstatistik). Abruf ohne Netz mit festen
//! Antworten, Ersetzen nur eigener Bundesbank-Konditionen, höchstens einmal im Monat, Vergleich je
//! eigenem Kredit. Nur erfundene Daten und Werte.

mod gemeinsam;

use gemeinsam::{giro, haushalt};
use kern::hintergrund::{Direkt, Still};
use kern::plan::Rhythmus;
use kern::vertraege::markt::{self, MarktArt, NeueKondition};
use kern::vertraege::tilgung;
use kern::vertraege::vergleich;
use kern::vertraege::zinsstatistik::{self, BASIS, Bericht, Netz, NetzAntwort, Wert, csv_lesen};
use kern::vertraege::{self, Art, NeuerVertrag, PlanWahl};
use kern::{Cent, Haushalt, einstellungen};
use std::cell::RefCell;
use std::collections::HashMap;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

/// Netz mit festen Antworten je Reihenschlüssel (ohne „BBIM1.“); merkt sich jede Adresse.
#[derive(Default)]
struct Attrappe {
    antworten: HashMap<String, Option<NetzAntwort>>,
    gefragt: RefCell<Vec<String>>,
}

impl Attrappe {
    fn csv(mut self, schluessel: &str, monat: &str, wert: &str) -> Self {
        self.antworten.insert(
            schluessel.into(),
            Some(NetzAntwort {
                status: 200,
                inhalt: format!("DATAFLOW,KEY,TIME_PERIOD,OBS_VALUE\nBBK:BBIM1(1.0),{schluessel},{monat},{wert}\n"),
            }),
        );
        self
    }
    fn antwort(mut self, schluessel: &str, a: Option<NetzAntwort>) -> Self {
        self.antworten.insert(schluessel.into(), a);
        self
    }
}

impl Netz for Attrappe {
    fn holen(&self, adresse: &str) -> Option<NetzAntwort> {
        self.gefragt.borrow_mut().push(adresse.to_string());
        let schluessel = adresse
            .strip_prefix(&format!("{BASIS}/data/BBIM1/"))
            .and_then(|r| r.split('?').next())
            .unwrap_or_default();
        self.antworten
            .get(schluessel)
            .cloned()
            .unwrap_or(Some(NetzAntwort {
                status: 404,
                inhalt: String::new(),
            }))
    }
}

/// Netz ist weg.
struct Weg;
impl Netz for Weg {
    fn holen(&self, _: &str) -> Option<NetzAntwort> {
        None
    }
}

const KONSUM: &str = "M.DE.B.A2B.A.C.A.2250.EUR.N";
const KONSUM_1_5: &str = "M.DE.B.A2B.I.R.A.2250.EUR.N";
const WOHNBAU: &str = "M.DE.B.A2C.A.C.A.2250.EUR.N";

fn zwei_reihen(h: &Haushalt) {
    einstellungen::setzen(
        h,
        zinsstatistik::EINSTELLUNG_REIHEN,
        &format!(
            "Konsum insgesamt | konsum | insgesamt | BBIM1.{KONSUM}\nKonsum 1 bis 5 | konsum | 1bis5 | BBIM1.{KONSUM_1_5}"
        ),
    )
    .unwrap();
}

fn abrufen(h: &Haushalt, netz: &dyn Netz, heute: time::Date, von_hand: bool) -> Option<Bericht> {
    zinsstatistik::abrufen(&Direkt(h), &Still, netz, heute, von_hand).unwrap()
}

/// (Bezeichnung, Zins effektiv, Quelle, gültig bis) aller Bundesbank-Konditionen.
fn bundesbank(h: &Haushalt) -> Vec<(String, i64, String, time::Date)> {
    let mut l: Vec<_> = markt::alle(h)
        .unwrap()
        .into_iter()
        .filter(|k| k.bundesbank.is_some())
        .map(|k| {
            (
                k.angaben.bezeichnung,
                k.angaben.zins_effektiv.unwrap(),
                k.angaben.quelle,
                k.angaben.gueltig_bis,
            )
        })
        .collect();
    l.sort();
    l
}

#[test]
fn csv_lesen_kopfzeile_spaltenreihenfolge_leer_und_fehlerseite() {
    // Wie SDMX-CSV: Komma, Dezimalpunkt, zwei Monate (der jüngste zählt).
    assert_eq!(
        csv_lesen(
            "DATAFLOW,BBK_STD_FREQ,TIME_PERIOD,OBS_VALUE,BBK_OBS_STATUS\nBBK:BBIM1(1.0),M,2026-08,7.61,A\nBBK:BBIM1(1.0),M,2026-09,7.82,A\n"
        ),
        Ok(Wert::Zins {
            monat: kern::plan::kalender::Monat {
                jahr: 2026,
                monat: 9
            },
            zins: 7820
        })
    );
    // Andere Reihenfolge, Semikolon, Anführungszeichen, Dezimalkomma, Byte-Order-Mark, Windows-Zeilenenden.
    assert_eq!(
        csv_lesen(
            "\u{feff}\"OBS_VALUE\";\"TITLE\";\"TIME_PERIOD\"\r\n\"3,5\";\"Effektivzinssatz; Wohnungsbau\";\"2026-M10\"\r\n"
        ),
        Ok(Wert::Zins {
            monat: kern::plan::kalender::Monat {
                jahr: 2026,
                monat: 10
            },
            zins: 3500
        })
    );
    // Kleinbuchstaben im Kopf, Tabulator.
    assert_eq!(
        csv_lesen("time_period\tobs_value\n2026-07\t4\n"),
        Ok(Wert::Zins {
            monat: kern::plan::kalender::Monat {
                jahr: 2026,
                monat: 7
            },
            zins: 4000
        })
    );
    // Leer: nichts oder nur die Kopfzeile oder ein fehlender Wert.
    assert_eq!(csv_lesen(""), Ok(Wert::Leer));
    assert_eq!(csv_lesen("TIME_PERIOD,OBS_VALUE\n"), Ok(Wert::Leer));
    assert_eq!(
        csv_lesen("TIME_PERIOD,OBS_VALUE\n2026-09,NaN\n"),
        Ok(Wert::Leer)
    );
    // Fehlerseite statt CSV, fremder Aufbau, unlesbarer Wert: ehrlicher Fehler.
    let html = csv_lesen("<!DOCTYPE html><html><body>Wartungsarbeiten</body></html>").unwrap_err();
    assert!(html.contains("keine Tabelle"), "{html}");
    assert!(csv_lesen("<?xml version=\"1.0\"?><message:Error/>").is_err());
    assert!(
        csv_lesen("DATUM,WERT\n2026-09,7.8\n")
            .unwrap_err()
            .contains("Aufbau")
    );
    assert!(csv_lesen("TIME_PERIOD,OBS_VALUE\n2026-09,hoch\n").is_err());
}

#[test]
fn abruf_legt_konditionen_an_und_fragt_nur_die_reihe() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    let netz = Attrappe::default()
        .csv(KONSUM, "2026-09", "7.82")
        .csv(KONSUM_1_5, "2026-09", "6.50");
    let b = abrufen(h, &netz, HEUTE, true).unwrap();
    assert_eq!(b.text, "2 Reihen von 2 abgerufen, Stand September 2026.");
    assert_eq!(b.ton, "gut");
    assert!(b.zeilen.is_empty());
    // Nur Reihe und Parameter – keine Daten des Haushalts.
    assert_eq!(
        *netz.gefragt.borrow(),
        vec![
            format!("{BASIS}/data/BBIM1/{KONSUM}?lastNObservations=1"),
            format!("{BASIS}/data/BBIM1/{KONSUM_1_5}?lastNObservations=1"),
        ]
    );
    let liste = bundesbank(h);
    assert_eq!(
        liste[0],
        (
            "Konsum 1 bis 5 (Durchschnitt)".to_string(),
            6500,
            format!(
                "Deutsche Bundesbank, MFI-Zinsstatistik, Reihe BBIM1.{KONSUM_1_5}, Stand September 2026"
            ),
            date!(2026 - 12 - 31)
        )
    );
    let k = markt::alle(h).unwrap();
    let k = k.iter().find(|k| k.bundesbank.is_some()).unwrap();
    assert_eq!(k.angaben.abgerufen, HEUTE);
    assert_eq!(k.angaben.art, MarktArt::Kredit);
}

#[test]
fn reihe_nicht_gefunden_wird_uebersprungen() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    // Erste Reihe: leere Antwort; zweite: 404.
    let netz = Attrappe::default().antwort(
        KONSUM,
        Some(NetzAntwort {
            status: 200,
            inhalt: "TIME_PERIOD,OBS_VALUE\n".into(),
        }),
    );
    let b = abrufen(h, &netz, HEUTE, true).unwrap();
    assert_eq!(b.ton, "achtung");
    assert_eq!(
        b.zeilen,
        vec![
            format!("Konsum insgesamt: Reihe nicht gefunden – Schlüssel prüfen (BBIM1.{KONSUM})."),
            format!(
                "Konsum 1 bis 5: Reihe nicht gefunden – Schlüssel prüfen (BBIM1.{KONSUM_1_5})."
            ),
        ]
    );
    assert!(bundesbank(h).is_empty());
    // Eine gefunden, eine nicht: Die gefundene zählt, Bericht „info“.
    let netz = Attrappe::default().csv(KONSUM, "2026-09", "7.82");
    let b = abrufen(h, &netz, HEUTE, true).unwrap();
    assert_eq!(b.text, "1 Reihe von 2 abgerufen, Stand September 2026.");
    assert_eq!(b.ton, "info");
    assert_eq!(b.zeilen.len(), 1);
    // Fehlerseite statt CSV und abgelehnt: ehrlich „nicht abrufbar“.
    let netz = Attrappe::default()
        .antwort(
            KONSUM,
            Some(NetzAntwort {
                status: 200,
                inhalt: "<html>Wartung</html>".into(),
            }),
        )
        .antwort(
            KONSUM_1_5,
            Some(NetzAntwort {
                status: 503,
                inhalt: String::new(),
            }),
        );
    let b = abrufen(h, &netz, HEUTE, true).unwrap();
    assert!(
        b.zeilen[0].starts_with("Konsum insgesamt: nicht abrufbar – Die Antwort ist keine Tabelle"),
        "{:?}",
        b.zeilen
    );
    assert!(b.zeilen[1].contains("Fehler 503"));
    // Der Wert vom vorigen Abruf bleibt.
    assert_eq!(bundesbank(h).len(), 1);
}

#[test]
fn netz_weg_aendert_nichts() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    abrufen(
        h,
        &Attrappe::default().csv(KONSUM, "2026-09", "7.82"),
        HEUTE,
        true,
    );
    let vorher = bundesbank(h);
    let b = abrufen(h, &Weg, HEUTE, true).unwrap();
    assert_eq!(b.ton, "achtung");
    assert!(
        b.text
            .starts_with("Die Bundesbank ist gerade nicht erreichbar"),
        "{}",
        b.text
    );
    assert_eq!(bundesbank(h), vorher);
}

#[test]
fn automatisch_hoechstens_einmal_im_monat() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    autokredit(h);
    let netz = Attrappe::default().csv(KONSUM, "2026-09", "7.82");
    // Ohne Netz: Versuch heute, dann heute nicht noch einmal; morgen wieder.
    let b = abrufen(h, &Weg, HEUTE, false).unwrap();
    assert_eq!(b.ton, "achtung");
    assert_eq!(abrufen(h, &netz, HEUTE, false), None);
    assert!(abrufen(h, &netz, date!(2026 - 12 - 01), false).is_some());
    // Im Dezember gelungen: im Dezember nicht noch einmal (auch nicht an einem anderen Tag).
    assert_eq!(abrufen(h, &netz, date!(2026 - 12 - 02), false), None);
    assert_eq!(abrufen(h, &netz, date!(2026 - 12 - 31), false), None);
    // Von Hand geht immer.
    assert!(abrufen(h, &netz, date!(2026 - 12 - 31), true).is_some());
    // Neuer Monat: wieder automatisch.
    assert!(abrufen(h, &netz, date!(2027 - 01 - 02), false).is_some());
    // Ausgeschaltet: nie automatisch.
    einstellungen::setzen(h, zinsstatistik::EINSTELLUNG_AUTOMATISCH, "nein").unwrap();
    assert_eq!(abrufen(h, &netz, date!(2027 - 02 - 02), false), None);
    assert!(abrufen(h, &netz, date!(2027 - 02 - 02), true).is_some());
}

#[test]
fn neuer_abruf_ersetzt_nur_eigene_bundesbank_konditionen() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    // Von Hand eingetragen, sogar mit „Bundesbank“ in der Quelle: bleibt.
    let hand = markt::speichern(
        h,
        None,
        &NeueKondition {
            bezeichnung: "Durchschnitt aus der Zeitung".into(),
            zins_effektiv: Some(6_450),
            ..NeueKondition::mit_beleg(
                MarktArt::Kredit,
                "Bundesbank laut Zeitung",
                date!(2026 - 11 - 01),
                date!(2026 - 12 - 31),
            )
        },
        HEUTE,
    )
    .unwrap();
    abrufen(
        h,
        &Attrappe::default()
            .csv(KONSUM, "2026-09", "7.82")
            .csv(KONSUM_1_5, "2026-09", "6.50"),
        HEUTE,
        true,
    );
    // Zweiter Abruf: neue Werte für die erste Reihe, die zweite fehlt diesmal.
    abrufen(
        h,
        &Attrappe::default().csv(KONSUM, "2026-10", "7.70"),
        date!(2026 - 12 - 05),
        true,
    );
    let liste = bundesbank(h);
    assert_eq!(liste.len(), 2, "{liste:?}");
    assert_eq!(liste[0].1, 6500, "nicht gefundene Reihe behält ihren Wert");
    assert_eq!(liste[1].1, 7700);
    assert!(liste[1].2.ends_with("Stand Oktober 2026"));
    assert_eq!(liste[1].3, date!(2027 - 01 - 31));
    let k = markt::laden(h, hand).unwrap();
    assert_eq!(k.angaben.zins_effektiv, Some(6_450));
    assert!(k.bundesbank.is_none());
    assert_eq!(markt::alle(h).unwrap().len(), 3);
}

/// Autokredit: 15.000,00 € zu 4,79 %, 300,00 € ab 01.02.2025, Zins fest bis Laufzeitende.
fn autokredit(h: &Haushalt) -> i64 {
    let g = giro(h, "Giro", 500_000);
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Autobank".into(),
            darlehen: Some(Cent::new(1_500_000)),
            zins: 4_790,
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                Art::Kredit,
                "Autokredit",
                g,
                Cent::new(30_000),
                Rhythmus::Monatlich,
                date!(2025 - 02 - 01),
            )
        },
        HEUTE,
    )
    .unwrap()
}

#[test]
fn vergleich_mit_dem_durchschnitt_passender_art_und_zinsbindung() {
    let t = haushalt();
    let h = &t.h;
    let id = autokredit(h);
    // Ohne Abruf: kein Vergleich, ein Satz.
    let a = vergleich::ansicht(h, HEUTE).unwrap();
    assert_eq!(a.durchschnitt.len(), 1);
    assert!(a.durchschnitt[0].wirkung.is_none());
    assert!(a.durchschnitt[0].satz.starts_with("Noch kein Durchschnitt"));
    assert_eq!(
        a.bundesbank.text,
        "Noch keine Durchschnittszinsen der Bundesbank abgerufen."
    );

    abrufen(h, &zinsstatistik::BeispielNetz, HEUTE, true);
    let a = vergleich::ansicht(h, HEUTE).unwrap();
    let v = &a.durchschnitt[0];
    assert_eq!(v.vertrag_id, id);
    assert_eq!(v.kreditart, "konsum");
    // Laufzeit (Auszahlung 01.01.2025 bis letzte Rate) über 5 Jahre? Dann Reihe „über 5 Jahre“.
    let d = vertraege::laden(h, id).unwrap().darlehen_angaben().unwrap();
    let letzte = tilgung::plan(&d).unwrap().last().unwrap().datum;
    let monate = (letzte.year() - 2025) * 12 + letzte.month() as i32 - 1;
    let (schnitt, klasse) = if monate <= 60 {
        (4_000, "1 bis 5 Jahre")
    } else {
        (4_500, "über 5 Jahre")
    };
    assert!(
        v.bindung.ends_with(&format!("verglichen mit {klasse}")),
        "{}",
        v.bindung
    );
    assert_eq!(v.eigener_zins, "4,79 % Sollzins");
    let punkte = 4_790 - schnitt;
    assert_eq!(
        v.unterschied.as_deref(),
        Some(
            format!(
                "{} über dem Durchschnitt",
                zinsstatistik::punkte_text(punkte)
            )
            .as_str()
        )
    );
    // Wirkung: dieselbe Rechnung wie der Tilgungsplan (gleiche Rate, ab der nächsten Rate).
    let vg = tilgung::bei_anderem_zins(&d, HEUTE, schnitt)
        .unwrap()
        .unwrap();
    let w = v.wirkung.as_ref().unwrap();
    assert_eq!(w.schluessel, format!("zinsvergleich:{id}:wirkung"));
    assert_eq!(
        w.betrag.cent,
        (vg.zinsen_eigen - vg.zinsen_anders).als_cent()
    );
    assert!(w.betrag.cent > 0);
    assert_eq!(
        w.rechenweg.iter().map(|z| z.betrag.cent).sum::<i64>(),
        w.betrag.cent
    );
    assert!(
        v.satz
            .starts_with("Läge Ihr Zins beim Durchschnitt, zahlten Sie bis zum Ende"),
        "{}",
        v.satz
    );
    assert!(v.satz.contains(&format!(
        "etwa {} weniger Zinsen",
        Cent::new(w.betrag.cent).anzeigen()
    )));
    assert!(
        a.bundesbank
            .hinweis
            .contains("Ein Durchschnitt ist kein Angebot")
    );
    assert!(a.bundesbank.hinweis.contains("Vorfälligkeitsentschädigung"));
    assert_eq!(
        a.bundesbank.text,
        "Zuletzt abgerufen am 30.11.2026 · Werte bis September 2026"
    );
    // Bundesbank-Durchschnitte stehen nicht als Umschulden-Angebot beim Kredit.
    assert!(
        a.kredite
            .iter()
            .all(|k| k.zeilen.iter().all(|z| !z.titel.contains("Bundesbank")))
    );
    // Als Wohnungsbaukredit: Reihen für Wohnungsbau (3,50 % bzw. 3,00 %), mehr Ersparnis.
    zinsstatistik::kreditart_setzen(h, id, "wohnbau").unwrap();
    let w2 = vergleich::ansicht(h, HEUTE).unwrap().durchschnitt.remove(0);
    assert_eq!(w2.kreditart, "wohnbau");
    assert!(
        w2.durchschnitt.as_deref().unwrap().starts_with("3,5"),
        "{:?}",
        w2.durchschnitt
    );
    assert!(w2.wirkung.unwrap().betrag.cent > w.betrag.cent);
    assert!(zinsstatistik::kreditart_setzen(h, id, "auto").is_err());
}

#[test]
fn ohne_passende_zinsbindung_der_durchschnitt_insgesamt_und_eigener_zins_darunter() {
    let t = haushalt();
    let h = &t.h;
    autokredit(h);
    // Nur die Reihe „insgesamt“ (6,00 %): Ersatz mit Satz; der eigene Zins liegt darunter.
    einstellungen::setzen(
        h,
        zinsstatistik::EINSTELLUNG_REIHEN,
        &format!("Konsum | konsum | insgesamt | BBIM1.{KONSUM}"),
    )
    .unwrap();
    abrufen(
        h,
        &Attrappe::default().csv(KONSUM, "2026-09", "6.00"),
        HEUTE,
        true,
    );
    let v = vergleich::ansicht(h, HEUTE).unwrap().durchschnitt.remove(0);
    assert!(
        v.bindung
            .contains("fehlt eine gültige Reihe, verglichen mit allen Zinsbindungen"),
        "{}",
        v.bindung
    );
    assert_eq!(
        v.unterschied.as_deref(),
        Some("1,21 Prozentpunkte unter dem Durchschnitt")
    );
    assert!(v.wirkung.as_ref().unwrap().betrag.cent < 0);
    assert!(
        v.satz.starts_with("Ihr Zins liegt unter dem Durchschnitt"),
        "{}",
        v.satz
    );
    assert_eq!(v.ton, "gut");
    let _ = WOHNBAU;
}

#[test]
fn veraltet_wird_nicht_verglichen() {
    let t = haushalt();
    let h = &t.h;
    autokredit(h);
    abrufen(h, &zinsstatistik::BeispielNetz, HEUTE, true);
    // Stand September 2026 gilt bis 31.12.2026 (der Tag zählt mit), danach veraltet.
    let am = vergleich::ansicht(h, date!(2026 - 12 - 31)).unwrap();
    assert!(am.durchschnitt[0].wirkung.is_some());
    let danach = vergleich::ansicht(h, date!(2027 - 01 - 01)).unwrap();
    let v = &danach.durchschnitt[0];
    assert!(v.wirkung.is_none());
    assert!(v.unterschied.is_none());
    assert_eq!(v.ton, "achtung");
    assert_eq!(
        v.satz,
        "Der Durchschnitt der Bundesbank ist veraltet (gültig bis 31.12.2026) – kein Vergleich. Bitte „Marktzinsen abrufen“."
    );
    assert!(
        danach
            .bundesbank
            .warnungen
            .iter()
            .any(|w| w.starts_with("9 Werte der Bundesbank sind veraltet"))
    );
    // In der Liste „Am Markt“ steht „veraltet“.
    assert!(
        danach
            .markt
            .iter()
            .filter(|m| m.titel.starts_with("Deutsche Bundesbank"))
            .all(|m| m.status.text == "veraltet")
    );
}

#[test]
fn null_prozent_und_abgezahlt_werden_nicht_verglichen() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Giro", 500_000);
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            darlehen: Some(Cent::new(60_000)),
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                Art::Ratenkauf,
                "Sofa 0 %",
                g,
                Cent::new(5_000),
                Rhythmus::Monatlich,
                date!(2026 - 06 - 01),
            )
        },
        HEUTE,
    )
    .unwrap();
    abrufen(h, &zinsstatistik::BeispielNetz, HEUTE, true);
    assert!(
        vergleich::ansicht(h, HEUTE)
            .unwrap()
            .durchschnitt
            .is_empty()
    );
}

// ── Schritt 9 · Review 5 ────────────────────────────────────────────────────

#[test]
fn automatisch_nur_wenn_es_einen_kredit_mit_zins_gibt() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    let netz = Attrappe::default().csv(KONSUM, "2026-09", "7.82");
    // Kein Kredit: Von selbst geht nichts ins Netz – auch kein Versuch wird vermerkt.
    assert_eq!(abrufen(h, &netz, HEUTE, false), None);
    assert!(netz.gefragt.borrow().is_empty());
    // Mit einem Kredit mit Zins: am selben Tag automatisch (es gab noch keinen Versuch).
    autokredit(h);
    let netz = Attrappe::default().csv(KONSUM, "2026-09", "7.82");
    assert!(abrufen(h, &netz, HEUTE, false).is_some());
    assert_eq!(netz.gefragt.borrow().len(), 2);
}

/// Erste Reihe da, bei der zweiten ist das Netz weg.
struct BrichtAb;
impl Netz for BrichtAb {
    fn holen(&self, adresse: &str) -> Option<NetzAntwort> {
        adresse
            .contains(&format!("/{KONSUM}?"))
            .then(|| NetzAntwort {
                status: 200,
                inhalt: "TIME_PERIOD,OBS_VALUE\n2026-09,7.82\n".into(),
            })
    }
}

#[test]
fn bricht_das_netz_mitten_im_abruf_ab_kommt_am_naechsten_tag_ein_neuer_versuch() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    autokredit(h);
    let b = abrufen(h, &BrichtAb, HEUTE, false).unwrap();
    assert!(b.text.contains("1 Reihe von 2 abgerufen"), "{}", b.text);
    assert!(b.text.contains("nicht mehr erreichbar"), "{}", b.text);
    let voll = Attrappe::default()
        .csv(KONSUM, "2026-09", "7.82")
        .csv(KONSUM_1_5, "2026-09", "6.50");
    // Heute nicht noch einmal, morgen (im selben Monat) schon: Die zweite Reihe fehlt noch.
    assert_eq!(abrufen(h, &voll, HEUTE, false), None);
    let morgen = date!(2026 - 12 - 01);
    assert_eq!(
        abrufen(h, &BrichtAb, morgen, false).map(|b| b.ton),
        Some("info".into())
    );
    let uebermorgen = date!(2026 - 12 - 02);
    assert!(abrufen(h, &voll, uebermorgen, false).is_some());
    assert_eq!(bundesbank(h).len(), 2);
    // Jetzt vollständig: im Dezember kein weiterer Abruf.
    assert_eq!(abrufen(h, &voll, date!(2026 - 12 - 03), false), None);
}

#[test]
fn unglaubhafter_wert_wird_nicht_eingetragen() {
    let t = haushalt();
    let h = &t.h;
    zwei_reihen(h);
    // 782 % (Dezimalpunkt verloren oder falsche Reihe): keine Kondition, ein klarer Satz.
    let netz = Attrappe::default()
        .csv(KONSUM, "2026-09", "782")
        .csv(KONSUM_1_5, "2026-09", "30.00");
    let b = abrufen(h, &netz, HEUTE, true).unwrap();
    assert!(
        b.zeilen
            .iter()
            .any(|z| z.contains("nicht abrufbar") && z.contains("nicht glaubhaft")),
        "{:?}",
        b.zeilen
    );
    // Genau 30 % gilt noch.
    let da = bundesbank(h);
    assert_eq!(da.len(), 1);
    assert_eq!(da[0].1, 30_000);
}

#[test]
fn vergleich_rechnet_mit_der_restschuld_nach_einer_sondertilgung() {
    use kern::vertraege::massnahmen::{self, KreditMassnahme, NeueMassnahme, WirkungArt};
    let t = haushalt();
    let h = &t.h;
    let id = autokredit(h);
    abrufen(h, &zinsstatistik::BeispielNetz, HEUTE, true);
    let wirkung = |h: &Haushalt| {
        let a = vergleich::ansicht(h, HEUTE).unwrap();
        let k = a.durchschnitt[0].wirkung.clone().unwrap();
        (k.betrag.cent, k.untertitel.unwrap())
    };
    let (ohne, _) = wirkung(h);
    massnahmen::umgesetzt_speichern_mit(
        h,
        None,
        &NeueMassnahme {
            name: "Sondertilgung".into(),
            vertrag_id: id,
            umgesetzt_am: date!(2026 - 06 - 15),
            vorher: Cent::NULL,
            geplant: Cent::NULL,
            wechselkosten_geplant: Cent::NULL,
            wechselkosten_ist: None,
            notiz: String::new(),
        },
        Some(&KreditMassnahme {
            art: WirkungArt::Sondertilgung,
            sondertilgung: Some(Cent::new(500_000)),
            zins_neu: None,
            folge_vertrag_id: None,
        }),
        HEUTE,
    )
    .unwrap();
    let (mit, untertitel) = wirkung(h);
    // Weniger Restschuld, kürzere Laufzeit: Der Unterschied in Euro ist deutlich kleiner.
    assert!(mit > 0 && mit < ohne / 2, "{mit} gegen {ohne}");
    // Die genannte Restschuld ist die des Vertrags (dieselbe Rechenstelle wie die Kachel).
    let v = vertraege::laden(h, id).unwrap();
    let r = kern::vertraege::restschuld::Restschuld::laden(h, &v)
        .unwrap()
        .unwrap();
    let nach_naechster = r.am(date!(2026 - 12 - 01)).betrag;
    assert!(
        untertitel.contains(&nach_naechster.anzeigen()),
        "{untertitel} – erwartet {}",
        nach_naechster.anzeigen()
    );
}
