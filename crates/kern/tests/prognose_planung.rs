//! Schritt 8 · P · Prognose und Planung: Kontostand in 3, 6, 12 Monaten mit Band, spätere Engpässe
//! mit Grund und Vorschlag, Rücklagen für Jahres- und Quartalszahlungen, „Was wäre wenn“ als Frage
//! (mit KI-Attrappe und ohne KI nach Stichworten). Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{buchen, giro, haushalt, konto};
use kern::buchungen::KontoArt;
use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
use kern::plan::kalender::Monat;
use kern::plan::ruecklagen::{self, NeuerTopf, TopfArt, jahreszahlungen};
use kern::plan::szenario;
use kern::plan::{self, Art, NeuerPlanposten, Rhythmus, Richtung};
use kern::prognose::{self, band};
use kern::{Cent, Haushalt, aufgaben, beispiel, einstellungen, rechnen};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn posten(name: &str, konto: i64, richtung: Richtung, cent: i64, tag: u8) -> NeuerPlanposten {
    NeuerPlanposten::monatlich(
        name,
        konto,
        richtung,
        Cent::new(cent),
        tag,
        date!(2026 - 12 - 01),
    )
}

fn anlegen(h: &Haushalt, p: NeuerPlanposten) -> i64 {
    plan::posten_anlegen(h, &p).unwrap()
}

fn summe(k: &rechnen::Kennzahl) -> i64 {
    k.rechenweg.iter().map(|z| z.betrag.cent).sum()
}

fn beispielhaushalt() -> (tempfile::TempDir, Haushalt) {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    (dir, h)
}

// ── Prognose in 3, 6, 12 Monaten ──

#[test]
fn horizont_ueber_monatswechsel_und_schaltjahr() {
    // Gleicher Tag n Monate später, sonst der Monatsletzte.
    assert_eq!(prognose::in_monaten(HEUTE, 3), date!(2027 - 02 - 28));
    assert_eq!(prognose::in_monaten(HEUTE, 6), date!(2027 - 05 - 30));
    assert_eq!(prognose::in_monaten(HEUTE, 12), date!(2027 - 11 - 30));
    assert_eq!(
        prognose::in_monaten(date!(2027 - 11 - 30), 3),
        date!(2028 - 02 - 29),
        "Schaltjahr"
    );
    assert_eq!(
        prognose::in_monaten(date!(2027 - 08 - 31), 6),
        date!(2028 - 02 - 29)
    );
    assert_eq!(
        prognose::in_monaten(date!(2027 - 01 - 31), 1),
        date!(2027 - 02 - 28)
    );
    assert_eq!(
        prognose::in_monaten(date!(2026 - 12 - 31), 2),
        date!(2027 - 02 - 28),
        "über den Jahreswechsel"
    );
    // Die Prognose reicht bis heute + 12 Monate, auch wenn das hinter dem üblichen Ende liegt.
    assert_eq!(prognose::standard_ende(HEUTE), date!(2027 - 10 - 31));
    assert_eq!(prognose::prognose_ende(HEUTE), date!(2027 - 11 - 30));
    assert_eq!(
        prognose::prognose_ende(date!(2026 - 11 - 01)),
        date!(2027 - 11 - 01)
    );
}

#[test]
fn band_nur_aus_schaetzungen_und_gehaeltern_mit_rechenweg() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 100000);
    let lebensmittel =
        plan::kategorie_finden_oder_anlegen(h, "lebensmittel", "Lebensmittel", "ausgabe").unwrap();
    anlegen(
        h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 300000, 28)
        },
    );
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 120000, 1));
    anlegen(
        h,
        NeuerPlanposten {
            art: Art::Budget,
            kategorie_id: Some(lebensmittel),
            ..posten("Lebensmittel", k, Richtung::Ausgabe, 60000, 31)
        },
    );
    let g = prognose::Grundlage::laden_bis(h, HEUTE, prognose::prognose_ende(HEUTE)).unwrap();
    let p = g.prognose(&[], None);
    assert_eq!(p.ende, date!(2027 - 11 - 30));
    let b = band::band(&p, Some(k), 10);
    // Am 28.02.2027: Dezember bis Februar je 600 € Budget = 1.800 € geschätzt → Band ± 180 €.
    let drei = band::stand_in(&p, &b, Some(k), 3).unwrap();
    assert_eq!(drei.am, date!(2027 - 02 - 28));
    assert_eq!(b.geschaetzt[drei.stelle].als_cent(), 180000);
    assert_eq!(drei.stand.schluessel, format!("prognose:3:{k}"));
    // Linie = Linie „mit Sicherheit“ der Vorschau – dieselbe Rechnung.
    assert_eq!(
        drei.stand.betrag.cent,
        p.stand_am(Some(k), drei.am, prognose::Linie::Sicher)
            .unwrap()
            .als_cent()
    );
    // 1.000 + 3 × (2.700 − 1.200 − 600) = 3.700 € mit Sicherheit (Gehälter zu 90 %).
    assert_eq!(drei.stand.betrag.text, "etwa 3.700 €");
    assert_eq!(drei.stand.betrag.cent, 370_000, "der genaue Wert bleibt");
    assert_eq!(drei.unten.betrag.text, "etwa 3.520 €");
    // Oben: Gehälter voll (+ 3 × 300 €) und Schätzungen 10 % niedriger (+ 180 €).
    assert_eq!(drei.oben.betrag.text, "etwa 4.780 €");
    for k in [&drei.stand, &drei.unten, &drei.oben] {
        assert_eq!(summe(k), k.betrag.cent, "Rechenweg von {}", k.schluessel);
    }
    assert!(drei.unten.rechenweg[1].text.contains("10 % höher"));
    // Je weiter weg, desto breiter.
    let zwoelf = band::stand_in(&p, &b, Some(k), 12).unwrap();
    assert_eq!(zwoelf.am, date!(2027 - 11 - 30));
    assert!(
        zwoelf.stand.betrag.cent - zwoelf.unten.betrag.cent
            > drei.stand.betrag.cent - drei.unten.betrag.cent
    );
    // Ohne Band (0 %) fallen Linie und unterer Rand zusammen; feste Posten verbreitern nie.
    let ohne = band::band(&p, Some(k), 0);
    assert_eq!(ohne.unten, ohne.linie);
    assert_eq!(ohne.oben, ohne.real);
    // Einstellung mit Standard 10.
    assert_eq!(band::prozent(h).unwrap(), 10);
    einstellungen::setzen(h, "plan.band_prozent", "25").unwrap();
    assert_eq!(band::prozent(h).unwrap(), 25);
}

#[test]
fn beispielhaushalt_prognose_in_der_ansicht_und_die_90_tage_bleiben_gleich() {
    let (_d, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let a = prognose::ansicht::liquiditaet(&h, heute).unwrap();
    // Die bisherigen Zahlen sind unverändert (Start = Vorschau).
    assert_eq!(a.bereiche[0].frei.betrag.text, "656,41 €");
    assert_eq!(a.bereiche[0].tage.len(), 91);
    assert_eq!(a.engpaesse.len(), 1);
    for b in &a.bereiche {
        let pr = &b.prognose;
        let monate: Vec<i32> = pr.horizonte.iter().map(|h| h.monate).collect();
        assert_eq!(monate, vec![3, 6, 12], "{}", b.titel);
        let letzter = pr.horizonte.last().unwrap();
        assert_eq!(pr.verlauf.len(), letzter.bis + 1);
        assert_eq!(pr.verlauf[letzter.bis].datum, "30.11.2027");
        // Die ersten 90 Tage: dieselben Werte wie die Tageswerte der Vorschau.
        for (tag, punkt) in b.tage.iter().zip(&pr.verlauf) {
            assert_eq!(tag.sicher, punkt.sicher, "{} {}", b.titel, tag.datum);
            assert_eq!(tag.real, punkt.real);
        }
        for hz in &pr.horizonte {
            // Schritt 10 · B2b: Die Kennzahl ist eine Schätzung („etwa … €“), ihr Wert bleibt der
            // centgenaue Punkt der Linie.
            assert_eq!(pr.verlauf[hz.bis].sicher.cent, hz.stand.betrag.cent);
            assert_eq!(pr.verlauf[hz.bis].unten.cent, hz.unten.betrag.cent);
            assert_eq!(pr.verlauf[hz.bis].oben.cent, hz.oben.betrag.cent);
            assert!(hz.stand.betrag.text.starts_with("etwa "));
            for k in [&hz.stand, &hz.unten, &hz.oben] {
                assert_eq!(summe(k), k.betrag.cent, "{} {}", b.titel, k.schluessel);
            }
            for p in &pr.verlauf[..=hz.bis] {
                assert!(p.unten.cent <= p.sicher.cent && p.sicher.cent <= p.oben.cent);
                assert!(p.unten.cent >= hz.diagramm.unten && p.oben.cent <= hz.diagramm.oben);
            }
        }
        // 3 Monate: Tageswerte; 12 Monate: Monatsenden (Nov. 2026 bis Okt. 2027) und der 30.11.2027.
        assert_eq!(pr.horizonte[0].zeilen.len(), pr.horizonte[0].bis + 1);
        let zeilen = &pr.horizonte[2].zeilen;
        assert_eq!(zeilen.len(), 13, "{}: {zeilen:?}", b.titel);
        assert!(zeilen[0].text.starts_with("Heute, Ende November 2026"));
        assert_eq!(zeilen[12].text, "Ende November 2027");
    }
    let gesamt = &a.bereiche[0].prognose.horizonte[0];
    assert_eq!(gesamt.stand.schluessel, "prognose:3");
    assert_eq!(gesamt.unten.schluessel, "prognose:3:unten");
    assert!(gesamt.engpaesse.is_empty());
    // Toms Konto: der Engpass vom 02.12. ist im Diagramm markiert.
    let tom = a
        .bereiche
        .iter()
        .find(|b| b.titel == "Girokonto Tom")
        .unwrap();
    assert_eq!(
        tom.prognose.horizonte[0].engpaesse[0].text,
        "Engpass 02.12."
    );
    assert!(a.band_titel.contains("± 10 %"));
}

// ── Engpässe nach den 90 Tagen ──

#[test]
fn spaeterer_engpass_mit_grund_vorschlag_am_wochenende_und_ohne_aufgabe() {
    let t = haushalt();
    let h = &t.h;
    let knapp = giro(h, "Knapp", 50000);
    konto(h, "Tagesgeld", KontoArt::Tagesgeld, 900000);
    // Jahreszahlung am Samstag, 05.06.2027 – weit hinter den 90 Tagen.
    anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ab: date!(2027 - 06 - 05),
            ..posten(
                "Versicherung (jährlich)",
                knapp,
                Richtung::Ausgabe,
                80000,
                5,
            )
        },
    );
    let g = prognose::Grundlage::laden_bis(h, HEUTE, prognose::prognose_ende(HEUTE)).unwrap();
    let p = g.prognose(&[], None);
    assert!(
        prognose::engpaesse(&p).is_empty(),
        "in 90 Tagen kein Engpass"
    );
    let bis = p.stelle(prognose::in_monaten(HEUTE, 12));
    let spaeter = prognose::engpaesse_spaeter(&p, bis);
    assert_eq!(spaeter.len(), 1);
    let e = &spaeter[0];
    assert_eq!(e.am, date!(2027 - 06 - 05));
    assert!(!e.schon_heute);
    assert_eq!(e.titel(), "Knapp fällt am 05.06. auf −300,00 €");
    assert_eq!(
        e.grund(Cent::NULL),
        "Versicherung (jährlich) 800,00 € (05.06.) trifft auf 500,00 € Guthaben am 04.05."
    );
    let v = e.vorschlag.as_ref().unwrap();
    assert_eq!(v.quelle, "Tagesgeld");
    assert_eq!(v.betrag.als_cent(), 30000);
    // Samstag: Das Geld muss am Freitag da sein, der Auftrag einen Bankarbeitstag vorher – Donnerstag.
    assert_eq!(v.spaetestens, date!(2027 - 06 - 03));
    assert_eq!(
        e.vorschlag_text(),
        "300,00 € von „Tagesgeld“ auf „Knapp“ umbuchen"
    );
    // In der Ansicht: unter „später“, ohne Aufgabe; im 12-Monats-Diagramm markiert, im 3-Monats nicht.
    prognose::engpaesse_melden(h, HEUTE).unwrap();
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .all(|a| a.art != prognose::AUFGABE_ENGPASS),
        "nur ein Vorschlag, noch keine Aufgabe"
    );
    let a = prognose::ansicht::liquiditaet(h, HEUTE).unwrap();
    assert!(a.engpaesse.is_empty());
    assert_eq!(a.spaeter.len(), 1);
    assert!(a.spaeter[0].aufgabe_id.is_none() && a.spaeter[0].antworten.is_empty());
    assert!(
        a.spaeter[0]
            .termin
            .as_ref()
            .unwrap()
            .contains("Donnerstag, 03.06.2027")
    );
    let b = a
        .bereiche
        .iter()
        .find(|b| b.kennung == format!("konto:{knapp}"))
        .unwrap();
    assert!(b.prognose.horizonte[0].engpaesse.is_empty());
    assert_eq!(b.prognose.horizonte[2].engpaesse[0].text, "Engpass 05.06.");
}

// ── Rücklagen für Jahres- und Quartalszahlungen ──

fn zahlung<'a>(
    a: &'a jahreszahlungen::JahreszahlungenAnsicht,
    name: &str,
) -> &'a jahreszahlungen::Jahreszahlung {
    a.zahlungen
        .iter()
        .find(|z| z.name == name)
        .unwrap_or_else(|| panic!("{name}: {:?}", a.zahlungen))
}

fn jz(h: &Haushalt, heute: time::Date) -> jahreszahlungen::JahreszahlungenAnsicht {
    ruecklagen::ansicht::ansicht(h, heute)
        .unwrap()
        .jahreszahlungen
}

#[test]
fn jahreszahlung_im_februar_monatsbetrag_soll_stand_und_luecke() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    let tagesgeld = konto(h, "Tagesgeld", KontoArt::Tagesgeld, 300000);
    let jahr = anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ab: date!(2027 - 02 - 15),
            ..posten("Haftpflicht", k, Richtung::Ausgabe, 12000, 15)
        },
    );
    anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Vierteljaehrlich,
            ab: date!(2027 - 01 - 10),
            ..posten("Wasser", k, Richtung::Ausgabe, 30000, 10)
        },
    );
    anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ab: date!(2027 - 10 - 01),
            ..posten("Beitrag", k, Richtung::Ausgabe, 10000, 1)
        },
    );
    // Monatliches zählt nicht.
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 100000, 1));
    let a = jz(h, HEUTE);
    assert_eq!(a.zahlungen.len(), 3);
    // Sortiert nach der nächsten Zahlung.
    let namen: Vec<&str> = a.zahlungen.iter().map(|z| z.name.as_str()).collect();
    assert_eq!(namen, vec!["Wasser", "Haftpflicht", "Beitrag"]);

    let hp = zahlung(&a, "Haftpflicht");
    assert_eq!(hp.naechste, "15.02.2027");
    assert_eq!(hp.rhythmus, "einmal im Jahr");
    assert_eq!(hp.monatlich.betrag.text, "10,00 €");
    // Monatserste bis zur Zahlung: 01.12., 01.01., 01.02. → 120 − 3 × 10 = 90 € sollten da sein.
    assert_eq!(hp.soll.betrag.text, "90,00 €");
    assert!(hp.stand.is_none());
    assert_eq!(hp.luecke.betrag.text, "90,00 €");
    assert_eq!(hp.zustand_text, "keine Rücklage");
    // Ab jetzt nötig: 120 € auf 3 Monatserste.
    assert_eq!(hp.noetig.as_ref().unwrap().betrag.text, "40,00 €");
    let vorlage = hp.vorlage.as_ref().unwrap();
    assert_eq!(vorlage.planposten_id, Some(jahr));
    assert_eq!(vorlage.zufuehrung, "10,00");
    assert_eq!(vorlage.ziel, "120,00");

    // Quartal: 300 € alle 3 Monate → 100 € im Monat; bis 10.01.: zwei Monatserste → 100 € Soll.
    let wasser = zahlung(&a, "Wasser");
    assert_eq!(wasser.rhythmus, "alle 3 Monate");
    assert_eq!(wasser.monatlich.betrag.text, "100,00 €");
    assert_eq!(wasser.soll.betrag.text, "100,00 €");
    // Weit weg: 100 € einmal im Jahr → 8,34 € (aufgerundet), elf Monatserste bis 01.10. → Soll 8,26 €.
    let beitrag = zahlung(&a, "Beitrag");
    assert_eq!(beitrag.monatlich.betrag.text, "8,34 €");
    assert_eq!(beitrag.soll.betrag.text, "8,26 €");
    for z in &a.zahlungen {
        for k in [&z.monatlich, &z.soll, &z.luecke] {
            assert_eq!(summe(k), k.betrag.cent, "{} {}", z.name, k.schluessel);
        }
    }
    assert_eq!(a.monatlich.as_ref().unwrap().betrag.text, "118,34 €");
    assert_eq!(summe(a.monatlich.as_ref().unwrap()), 11834);

    // Mit verknüpfter Rücklage: Stand ist dieselbe Kennzahl wie in der Tabelle, die Lücke schließt sich.
    let topf = ruecklagen::topf_anlegen(
        h,
        &NeuerTopf {
            planposten_id: Some(jahr),
            zufuehrung: Cent::new(1000),
            ..NeuerTopf::einfach(
                "Haftpflicht",
                TopfArt::Jahresversicherung,
                tagesgeld,
                Cent::new(12000),
            )
        },
        Cent::new(9000),
        HEUTE,
    )
    .unwrap();
    let a = jz(h, HEUTE);
    let hp = zahlung(&a, "Haftpflicht");
    let stand = hp.stand.as_ref().unwrap();
    assert_eq!(stand.schluessel, ruecklagen::schluessel::reserviert(topf));
    assert_eq!(stand.betrag.text, "90,00 €");
    assert_eq!(hp.luecke.betrag.text, "0,00 €");
    assert!(hp.noetig.is_none());
    assert_eq!(hp.zustand_text, "im Plan");
    assert_eq!(hp.topf_id, Some(topf));
    assert!(hp.vorlage.is_none());
    let r = ruecklagen::ansicht::ansicht(h, HEUTE).unwrap();
    let zeile = r.toepfe.iter().find(|z| z.id == topf).unwrap();
    assert_eq!(zeile.reserviert, *stand);

    // Am Zahltag selbst: noch offen, also diese Zahlung; ist sie gebucht, die nächste (2028).
    let a = jz(h, date!(2027 - 02 - 15));
    assert_eq!(zahlung(&a, "Haftpflicht").naechste, "15.02.2027");
    let umsatz = buchen(h, k, date!(2027 - 02 - 15), -12000, "Haftpflicht", None);
    plan::abgleich::zuordnen(h, jahr, Monat::lesen("2027-02").unwrap(), umsatz).unwrap();
    let a = jz(h, date!(2027 - 02 - 15));
    assert_eq!(zahlung(&a, "Haftpflicht").naechste, "15.02.2028");
}

#[test]
fn jahreszahlung_am_29_februar_im_schaltjahr() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ab: date!(2027 - 02 - 01),
            ..posten("Kfz-Steuer", k, Richtung::Ausgabe, 24000, 31)
        },
    );
    let heute = date!(2027 - 11 - 30);
    let a = jz(h, heute);
    let z = zahlung(&a, "Kfz-Steuer");
    assert_eq!(z.naechste, "29.02.2028");
    assert_eq!(z.monatlich.betrag.text, "20,00 €");
    // 01.12., 01.01., 01.02. → 240 − 60 = 180 €.
    assert_eq!(z.soll.betrag.text, "180,00 €");
    assert_eq!(
        jahreszahlungen::einzahltage(heute, date!(2028 - 02 - 29)),
        3
    );
    assert_eq!(
        jahreszahlungen::einzahltage(date!(2028 - 01 - 31), date!(2028 - 02 - 01)),
        1,
        "Monatserster am Zahltag zählt"
    );
}

#[test]
fn beispielhaushalt_jahreszahlungen() {
    let (_d, h) = beispielhaushalt();
    let a = jz(&h, beispiel::HEUTE);
    // Kfz-Versicherung (Vertrag, Rücklage verknüpft) und Sportverein (ohne Rücklage).
    let kfz = zahlung(&a, "Kfz-Versicherung (jährlich)");
    assert_eq!(kfz.herkunft, "aus dem Vertrag „Kfz-Versicherung“");
    assert_eq!(kfz.monatlich.betrag.text, "34,40 €");
    assert_eq!(kfz.soll.betrag.text, "378,40 €");
    assert_eq!(kfz.stand.as_ref().unwrap().betrag.text, "378,40 €");
    assert_eq!(kfz.luecke.betrag.text, "0,00 €");
    let sport = zahlung(&a, "Sportverein (jährlich)");
    assert_eq!(sport.naechste, "30.10.2027");
    assert_eq!(sport.monatlich.betrag.text, "13,34 €");
    assert_eq!(sport.soll.betrag.text, "13,26 €");
    assert_eq!(sport.luecke.betrag.text, "13,26 €");
    assert_eq!(sport.zustand, "achtung");
    assert_eq!(a.monatlich.as_ref().unwrap().betrag.text, "47,74 €");
}

// ── Was wäre wenn als Frage ──

fn frage(h: &Haushalt, text: &str) -> ki::szenario_frage::SzenarioAntwort {
    ki::szenario_frage::fragen(h, beispiel::HEUTE, text).unwrap()
}

fn gespeichert(h: &Haushalt) -> usize {
    szenario::ansicht(h, beispiel::HEUTE)
        .unwrap()
        .gespeichert
        .len()
}

#[test]
fn frage_ohne_ki_nach_stichworten_aus_dem_festen_vorrat() {
    let (_d, h) = beispielhaushalt();
    let vorher = gespeichert(&h);
    let hilfe = ki::szenario_frage::hilfe(&h).unwrap();
    assert!(!hilfe.ki_bereit && hilfe.hinweis.contains("Stichworte"));

    // Miete ab März 80 € mehr: den neuen Betrag rechnet das Programm (1.240 + 80).
    let a = frage(&h, "Was, wenn die Miete ab März 80 € steigt?");
    assert!(a.moeglich, "{}", a.text);
    assert_eq!(a.quelle, "stichworte");
    let e = a.eingabe.as_ref().unwrap();
    assert_eq!(e.aenderungen[0].art, "betrag");
    assert_eq!(e.aenderungen[0].monat, "2027-03");
    assert_eq!(e.aenderungen[0].betrag, "1.320,00");
    let ergebnis = a.ergebnis.as_ref().unwrap();
    assert_eq!(
        ergebnis.aenderungen[0],
        "Miete ab März 2027: 1.320,00 € statt 1.240,00 €"
    );
    // Vergleich vorher/nachher kommt aus derselben Rechnung.
    let selbst = szenario::rechnen(&h, e, beispiel::HEUTE).unwrap();
    assert_eq!(ergebnis.bewertung, selbst.bewertung);
    assert_eq!(ergebnis.wirkung[0].frei_vorher.betrag.text, "656,41 €");
    // Die Miete steigt erst im März: In 90 Tagen ändert sich nichts, in 6 und 12 Monaten schon.
    assert_eq!(ergebnis.bewertung, "wirkt erst nach 90 Tagen");
    let p = &ergebnis.wirkung[0].prognose;
    assert_eq!(p.len(), 3);
    assert_eq!(
        p[0].vorher.betrag, p[0].nachher.betrag,
        "28.02.: noch keine höhere Miete"
    );
    assert_eq!(p[1].vorher.betrag.cent - p[1].nachher.betrag.cent, 3 * 8000);
    assert_eq!(p[2].vorher.betrag.cent - p[2].nachher.betrag.cent, 9 * 8000);
    // Vorher = dieselbe Kennzahl wie in Geld › Vorschau, nachher unter eigenem Namen.
    let vorschau = prognose::ansicht::liquiditaet(&h, beispiel::HEUTE).unwrap();
    assert_eq!(
        p[2].vorher,
        vorschau.bereiche[0].prognose.horizonte[2].stand
    );
    assert_eq!(p[2].nachher.schluessel, "szenario:entwurf:prognose:12");
    assert!(ergebnis.saetze.iter().any(|s| s.contains("in 12 Monaten")));

    let a = frage(&h, "Was, wenn das Gehalt von Lena 10 Tage später kommt?");
    let e = &a.eingabe.unwrap().aenderungen[0];
    assert_eq!((e.art.as_str(), e.tage), ("verschieben", Some(10)));
    let lena = a.ergebnis.unwrap().aenderungen[0].clone();
    assert!(lena.starts_with("Gehalt Lena: "), "{lena}");

    let a = frage(&h, "Und wenn die Zeitung ab Januar wegfällt?");
    let e = &a.eingabe.unwrap().aenderungen[0];
    assert_eq!(
        (e.art.as_str(), e.monat.as_str()),
        ("ausblenden", "2027-01")
    );

    let a = frage(&h, "Was, wenn wir ab Januar jeden Monat 100 € sparen?");
    let e = &a.eingabe.unwrap().aenderungen[0];
    assert_eq!((e.art.as_str(), e.betrag.as_str()), ("sparrate", "100,00"));

    let a = frage(&h, "Was, wenn im Juli eine Reparatur 600 € kostet?");
    let e = &a.eingabe.unwrap().aenderungen[0];
    assert_eq!(e.art, "einmalig");
    assert_eq!(e.datum, "01.07.2027");
    assert_eq!(e.name, "Reparatur");

    let a = frage(
        &h,
        "Was, wenn wir ein neues Abo für 15 € im Monat abschließen?",
    );
    assert!(a.moeglich, "{}", a.text);
    let e = &a.eingabe.as_ref().unwrap().aenderungen[0];
    assert_eq!(e.art, "neu");
    assert_eq!(e.rhythmus, "monatlich");
    assert_eq!(e.name, "Abo");
    assert!(
        a.ergebnis
            .as_ref()
            .unwrap()
            .zahlungen
            .iter()
            .any(|z| z.text == "Abo")
    );

    let a = frage(&h, "Was ist mit dem Wetter?");
    assert!(!a.moeglich);
    assert!(a.text.contains("Beispiele"));
    // Gefragt ist nicht gespeichert.
    assert_eq!(gespeichert(&h), vorher);
}

#[test]
fn neuer_posten_im_szenario_erst_auf_klick_im_plan() {
    let (_d, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let a = frage(
        &h,
        "Was, wenn wir ein neues Abo für 15 € im Monat abschließen?",
    );
    let eingabe = a.eingabe.unwrap();
    let posten_vorher = plan::alle_posten(&h).unwrap().len();
    let id = szenario::speichern(&h, &eingabe, heute).unwrap();
    assert_eq!(
        plan::alle_posten(&h).unwrap().len(),
        posten_vorher,
        "Plan unverändert"
    );
    szenario::uebernehmen(&h, id, heute).unwrap();
    let alle = plan::alle_posten(&h).unwrap();
    assert_eq!(alle.len(), posten_vorher + 1);
    let abo = alle.iter().find(|p| p.name == "Abo").unwrap();
    assert_eq!(abo.betrag.als_cent(), 1500);
    assert_eq!(abo.rhythmus, Rhythmus::Monatlich);
    assert_eq!(abo.ab, date!(2026 - 12 - 01));
}

/// Antwortet der Reihe nach mit vorbereiteten Antworten (wie ein lokales Modell, auch unordentlich).
struct Attrappe {
    antworten: RefCell<Vec<String>>,
    gefragt: RefCell<usize>,
}

impl Anbieter for Attrappe {
    fn fragen(&self, _a: &Anfrage) -> Result<Rohantwort, String> {
        *self.gefragt.borrow_mut() += 1;
        Ok(Rohantwort {
            inhalt: self.antworten.borrow_mut().remove(0),
            token_ein: Some(300),
            token_aus: Some(40),
        })
    }
}

fn ki_einschalten(h: &Haushalt) {
    for (schluessel, wert) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", "ausgedachtes-kennwort-fuer-tests"),
    ] {
        ki::einstellung_setzen(h, schluessel, wert).unwrap();
    }
}

fn posten_id(h: &Haushalt, name: &str) -> i64 {
    plan::alle_posten(h)
        .unwrap()
        .into_iter()
        .find(|p| p.name == name)
        .unwrap()
        .id
}

#[test]
fn frage_mit_ki_unordentliche_antwort_und_rueckfall_auf_stichworte() {
    let (_d, h) = beispielhaushalt();
    ki_einschalten(&h);
    assert!(ki::szenario_frage::hilfe(&h).unwrap().ki_bereit);
    let miete = posten_id(&h, "Miete");
    // Denk-Text und ein Satz vor dem JSON, wie lokale Modelle antworten.
    let attrappe = Rc::new(Attrappe {
        antworten: RefCell::new(vec![
            format!(
                "<think>Die Miete steigt, also Betrag ändern.</think>\nGern, hier das Ergebnis:\n{{\"name\":\"Miete steigt\",\"sicherheit\":85,\"aenderungen\":[{{\"art\":\"betrag\",\"posten\":\"p{miete}\",\"monat\":\"2027-03\",\"mehr\":\"80 €\"}}]}}"
            ),
            "Das kann ich leider nicht beantworten.".to_string(),
        ]),
        gefragt: RefCell::new(0),
    });
    let a = ki::mit_anbieter(attrappe.clone(), || {
        ki::szenario_frage::fragen(
            &h,
            beispiel::HEUTE,
            "Was, wenn die Miete ab März 80 € steigt?",
        )
        .unwrap()
    });
    assert!(a.moeglich, "{}", a.text);
    assert_eq!(a.quelle, "ki");
    let e = &a.eingabe.as_ref().unwrap().aenderungen[0];
    assert_eq!(
        e.betrag, "1.320,00",
        "den neuen Betrag rechnet das Programm"
    );
    assert_eq!(a.eingabe.unwrap().name, "Miete steigt");

    // Eine Antwort ohne verwertbares JSON: Das Programm versucht es mit Stichworten.
    let a = ki::mit_anbieter(attrappe.clone(), || {
        ki::szenario_frage::fragen(
            &h,
            beispiel::HEUTE,
            "Was, wenn das Gehalt von Lena 10 Tage später kommt?",
        )
        .unwrap()
    });
    assert_eq!(*attrappe.gefragt.borrow(), 2);
    assert!(a.moeglich, "{}", a.text);
    assert_eq!(a.quelle, "stichworte");
    assert!(a.text.contains("nach Stichworten"), "{}", a.text);
    assert_eq!(a.eingabe.unwrap().aenderungen[0].art, "verschieben");
}

#[test]
fn ki_darf_einen_neuen_posten_vorschlagen_betrag_nur_aus_der_frage() {
    let (_d, h) = beispielhaushalt();
    ki_einschalten(&h);
    let konto = szenario::ansicht(&h, beispiel::HEUTE)
        .unwrap()
        .auswahl
        .konten
        .into_iter()
        .find(|k| k.name == "Gemeinschaftskonto")
        .unwrap()
        .id;
    let attrappe = Rc::new(Attrappe {
        antworten: RefCell::new(vec![format!(
            "{{\"name\":\"Neues Abo\",\"sicherheit\":90,\"aenderungen\":[{{\"art\":\"neu\",\"konto\":\"k{konto}\",\"monat\":\"2027-01\",\"betrag\":\"12,99 €\",\"name\":\"Streaming\",\"rhythmus\":\"monatlich\"}},{{\"art\":\"neu\",\"konto\":\"k{konto}\",\"monat\":\"2027-01\",\"betrag\":\"99,00\",\"name\":\"Erfunden\"}}]}}"
        )]),
        gefragt: RefCell::new(0),
    });
    let a = ki::mit_anbieter(attrappe, || {
        ki::szenario_frage::fragen(
            &h,
            beispiel::HEUTE,
            "Was, wenn wir ab Januar ein Streaming-Abo für 12,99 € im Monat nehmen?",
        )
        .unwrap()
    });
    assert!(a.moeglich, "{}", a.text);
    let e = a.eingabe.unwrap();
    assert_eq!(e.aenderungen.len(), 1, "99,00 € steht nicht in der Frage");
    assert_eq!(e.aenderungen[0].art, "neu");
    assert_eq!(a.verworfen.len(), 1);
    assert!(
        a.ergebnis.unwrap().aenderungen[0]
            .starts_with("Streaming: ab Januar 2027 jeden Monat 12,99 €")
    );
}

// ── ein Satz je Konto, Sparen ohne KI, Vorschlag am tiefsten Stand, erste Tabellenzeile ──

/// Die Sätze, die ein Konto nennen (ohne die Zeile zu allen Haushaltskonten).
fn saetze_zu<'a>(e: &'a szenario::SzenarioErgebnis, konto: &str) -> Vec<&'a String> {
    e.saetze.iter().filter(|s| s.contains(konto)).collect()
}

/// Stelle eines Textstücks im Satz (für die zeitliche Reihenfolge).
fn stelle(satz: &str, stueck: &str) -> usize {
    satz.find(stueck)
        .unwrap_or_else(|| panic!("„{stueck}“ fehlt in: {satz}"))
}

#[test]
fn szenario_je_konto_ein_satz_zeitlich_geordnet() {
    let (_d, h) = beispielhaushalt();
    let ansicht = szenario::ansicht(&h, beispiel::HEUTE).unwrap();
    let s = ansicht
        .gespeichert
        .iter()
        .find(|s| s.eingabe.name == "Gehalt später, mehr sparen")
        .unwrap();
    let e = &s.ergebnis;
    assert_eq!(e.bewertung, "Engpass entsteht");
    // Je Konto höchstens ein Satz – auch für die Summe.
    for w in &e.wirkung {
        let anzahl = e
            .saetze
            .iter()
            .filter(|s| s.starts_with(&format!("{}:", w.name)))
            .count();
        assert!(anzahl <= 1, "{}: {:?}", w.name, e.saetze);
    }
    let gem = saetze_zu(e, "Gemeinschaftskonto");
    assert_eq!(gem.len(), 1, "{:?}", e.saetze);
    let satz = gem[0].as_str();
    assert!(
        satz.starts_with("Gemeinschaftskonto: Engpass ab "),
        "{satz}"
    );
    // Beginn (90 Tage), tiefster Stand, danach erneut (nach 90 Tagen), Stand in 12 Monaten – in dieser Reihenfolge.
    let w = e
        .wirkung
        .iter()
        .find(|w| w.name == "Gemeinschaftskonto")
        .unwrap();
    let beginn = w.engpass_nachher.split(" fällt am ").nth(1).unwrap();
    let beginn_tag = &beginn[..6];
    let tief_tag = &w.niedrigster_nachher.untertitel.as_deref().unwrap()[3..9];
    let spaeter = w.spaeter_nachher.split(" fällt am ").nth(1).unwrap();
    let spaeter_tag = &spaeter[..6];
    let a = stelle(satz, &format!("ab {beginn_tag}"));
    let b = stelle(satz, &format!("am {tief_tag}"));
    let c = stelle(satz, &format!("danach erneut Engpass ab {spaeter_tag}"));
    let d = stelle(satz, "in 12 Monaten");
    assert!(a < b && b < c && c < d, "{satz}");
    assert!(satz.contains(&w.niedrigster_nachher.betrag.text), "{satz}");
    assert!(satz.contains(&w.niedrigster_vorher.betrag.text), "{satz}");
    assert!(satz.ends_with('.'));
    // Kein zweiter Satz „Später entsteht …“ oder „Engpass entsteht: …“ mehr.
    assert!(!e.saetze.iter().any(|s| s.starts_with("Später entsteht")));
    assert!(!e.saetze.iter().any(|s| s.starts_with("Engpass entsteht:")));
}

#[test]
fn sparen_ohne_ki_nimmt_das_sparkonto_aus_dem_plan_wie_die_ki() {
    let (_d, h) = beispielhaushalt();
    let konto = |name: &str| -> i64 {
        szenario::ansicht(&h, beispiel::HEUTE)
            .unwrap()
            .auswahl
            .konten
            .into_iter()
            .find(|k| k.name == name)
            .unwrap()
            .id
    };
    let a = frage(&h, "Was, wenn wir ab Januar jeden Monat 100 € sparen?");
    assert!(a.moeglich, "{}", a.text);
    let e = &a.eingabe.as_ref().unwrap().aenderungen[0];
    // Im Plan steht die Umbuchung „Sparen“ vom Gemeinschaftskonto aufs Tagesgeld – dasselbe Ziel wie mit KI.
    assert_eq!(e.art, "sparrate");
    assert_eq!(e.konto_id, Some(konto("Gemeinschaftskonto")));
    assert_eq!(e.gegenkonto_id, Some(konto("Tagesgeld")));
    let r = a.ergebnis.unwrap();
    assert!(
        r.aenderungen[0].contains("Gemeinschaftskonto → Tagesgeld"),
        "{}",
        r.aenderungen[0]
    );
    assert_ne!(r.bewertung, "keine Änderung in 12 Monaten");
    let w = r
        .wirkung
        .iter()
        .find(|w| w.name == "Gemeinschaftskonto")
        .unwrap();
    let p = w.prognose.last().unwrap();
    assert_eq!(p.vorher.betrag.cent - p.nachher.betrag.cent, 11 * 10000);
    // Ein genanntes Konto gilt: „vom Girokonto Tom“ spart von dort aufs Tagesgeld.
    let a = frage(
        &h,
        "Was, wenn wir ab Januar jeden Monat 100 € vom Girokonto Tom sparen?",
    );
    let e = &a.eingabe.as_ref().unwrap().aenderungen[0];
    assert_eq!(e.konto_id, Some(konto("Girokonto Tom")));
    assert_eq!(e.gegenkonto_id, Some(konto("Tagesgeld")));
}

#[test]
fn sparen_ohne_sparkonto_im_plan_zeigt_die_bindung_statt_keine_aenderung() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    anlegen(h, posten("Einnahme", k, Richtung::Einnahme, 300000, 28));
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 120000, 1));
    let a = ki::szenario_frage::nach_stichworten(h, HEUTE, "Ab Januar jeden Monat 100 € sparen")
        .unwrap();
    assert!(a.moeglich, "{}", a.text);
    let e = &a.eingabe.as_ref().unwrap().aenderungen[0];
    assert_eq!((e.konto_id, e.gegenkonto_id), (Some(k), None));
    let r = a.ergebnis.unwrap();
    assert_ne!(
        r.bewertung, "keine Änderung in 12 Monaten",
        "{:?}",
        r.saetze
    );
    assert_eq!(r.bewertung, "Geld wird zurückgelegt");
    // Januar bis November 2027: 11 × 100 € zweckgebunden – „frei“ sinkt um diesen Betrag.
    let satz = saetze_zu(&r, "Giro");
    assert_eq!(satz.len(), 1, "{:?}", r.saetze);
    assert!(
        satz[0].contains("1.100,00 € zusätzlich zurückgelegt"),
        "{}",
        satz[0]
    );
    assert!(r.wirkung.iter().any(|w| w.geaendert));
}

#[test]
fn engpass_vorschlag_am_tiefsten_stand_mit_untergrenze_und_rechenweg() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Knapp", 50000);
    konto(h, "Tagesgeld", KontoArt::Tagesgeld, 900000);
    einstellungen::setzen(h, "plan.untergrenze_je_konto_cent", "5000").unwrap();
    let einmal = |name: &str, richtung: Richtung, cent: i64, tag: time::Date| NeuerPlanposten {
        rhythmus: Rhythmus::Einmalig,
        ab: tag,
        ..posten(name, k, richtung, cent, tag.day())
    };
    // 500 € → 05.12. −100 € (Engpass) → 10.12. +100 € (wieder drüber) → 20.12. −300 € → 28.12. +700 €.
    anlegen(
        h,
        einmal("Werkstatt", Richtung::Ausgabe, 60000, date!(2026 - 12 - 05)),
    );
    anlegen(
        h,
        einmal(
            "Erstattung",
            Richtung::Einnahme,
            20000,
            date!(2026 - 12 - 10),
        ),
    );
    anlegen(
        h,
        einmal("Geschenke", Richtung::Ausgabe, 40000, date!(2026 - 12 - 20)),
    );
    anlegen(
        h,
        einmal("Bonus", Richtung::Einnahme, 100000, date!(2026 - 12 - 28)),
    );
    let p = prognose::erstellen(h, HEUTE).unwrap();
    let e = prognose::engpaesse(&p);
    assert_eq!(e.len(), 1);
    let e = &e[0];
    assert_eq!(e.am, date!(2026 - 12 - 05));
    assert_eq!(e.stand.als_cent(), -10000);
    // Der tiefste Stand nach Beginn zählt – auch wenn das Konto zwischendurch wieder drüber war.
    assert_eq!(
        (e.tiefster.als_cent(), e.tiefster_am),
        (-30000, date!(2026 - 12 - 20))
    );
    let v = e.vorschlag.as_ref().unwrap();
    // 300 € bis 0 und 50 € Untergrenze = 350 € (schon ein Vielfaches von 50 €).
    assert_eq!(v.betrag.als_cent(), 35000);
    let kz = e.vorschlag_kennzahl(&p).unwrap();
    assert_eq!(kz.betrag.text, "350,00 €");
    assert_eq!(summe(&kz), 35000, "Rechenweg geht auf: {:?}", kz.rechenweg);
    assert!(
        kz.rechenweg[0].text.contains("20.12.2026"),
        "{:?}",
        kz.rechenweg
    );
    assert!(
        kz.rechenweg
            .iter()
            .any(|z| z.text == "Untergrenze je Konto")
    );
    let unter = kz.untertitel.as_deref().unwrap();
    assert!(unter.contains("50,00 €"), "{unter}");
    assert!(unter.contains("Mindestreserve"), "{unter}");
    assert_eq!(kz.schluessel, format!("engpass:{k}:2026-12-05:vorschlag"));
    // In der Ansicht: tiefster Stand in der Karte, Betrag als Kennzahl, keine Warnung zur Reserve.
    let a = prognose::ansicht::liquiditaet(h, HEUTE).unwrap();
    let anzeige = &a.engpaesse[0];
    assert_eq!(
        anzeige.tiefster.as_deref(),
        Some("Am tiefsten am 20.12.: −300,00 €")
    );
    assert_eq!(anzeige.vorschlag_betrag.as_ref().unwrap(), &kz);
    assert_eq!(
        anzeige.vorschlag_rest,
        "von „Tagesgeld“ auf „Knapp“ umbuchen"
    );
    assert!(anzeige.reserve_warnung.is_none());
    // Reicht das Geld aller Haushaltskonten nicht für die Mindestreserve, sagt die Karte es sichtbar.
    einstellungen::setzen(h, "rechnen.mindestreserve_cent", "2000000").unwrap();
    let a = prognose::ansicht::liquiditaet(h, HEUTE).unwrap();
    let w = a.engpaesse[0].reserve_warnung.as_deref().unwrap();
    assert!(
        w.contains("Mindestreserve") && w.contains("20.000,00 €"),
        "{w}"
    );
}

#[test]
fn erste_tabellenzeile_heisst_heute_nach_den_terminen_von_heute() {
    let (_d, h) = beispielhaushalt();
    let a = prognose::ansicht::liquiditaet(&h, beispiel::HEUTE).unwrap();
    let mut mit_terminen = 0;
    for b in &a.bereiche {
        let pr = &b.prognose;
        let punkt = &pr.verlauf[0];
        let gleich = punkt.sicher == b.heute.betrag && punkt.real == b.heute.betrag;
        let zusatz = if gleich {
            ""
        } else {
            mit_terminen += 1;
            " – nach den Terminen von heute"
        };
        assert_eq!(
            pr.horizonte[0].zeilen[0].text,
            format!("Heute, 30.11.2026{zusatz}"),
            "{}",
            b.titel
        );
        assert_eq!(
            pr.horizonte[2].zeilen[0].text,
            format!("Heute, Ende November 2026{zusatz}"),
            "{}",
            b.titel
        );
        assert_eq!(pr.horizonte[0].zeilen[1].text, "01.12.2026");
    }
    assert!(
        mit_terminen > 0,
        "im Beispiel ist heute „Zeitung digital“ geplant"
    );
}
