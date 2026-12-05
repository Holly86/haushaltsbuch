//! P1 · Planen: Rücklagentöpfe, Szenarien „Was wäre wenn“, „Leisten wir uns das?“, Sparziele,
//! Notfallreserve, Vermögensverlauf, Schätzung aus der Historie.
//! Abnahmefälle 15 und 16 aus der Anforderungsdatei (Teil F5). Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{buchen, giro, haushalt, konto};
use kern::buchungen::{self, KontoArt};
use kern::plan::kalender::Monat;
use kern::plan::leisten::{self, LeistenEingabe};
use kern::plan::ruecklagen::{self, NeuerTopf, TopfArt, bedarf};
use kern::plan::szenario::{self, AenderungEingabe, SzenarioEingabe};
use kern::plan::{self, Art, NeuerPlanposten, Rhythmus, Richtung, ziele};
use kern::prognose::{self, Aenderung, Grundlage};
use kern::{Cent, Haushalt, aufgaben, beispiel, einstellungen, rechnen};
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

fn einmalig(
    h: &Haushalt,
    name: &str,
    konto: i64,
    richtung: Richtung,
    cent: i64,
    tag: time::Date,
) -> i64 {
    anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Einmalig,
            ab: tag,
            ..posten(name, konto, richtung, cent, tag.day())
        },
    )
}

fn topf(h: &Haushalt, angaben: NeuerTopf, reserviert: i64) -> i64 {
    ruecklagen::topf_anlegen(h, &angaben, Cent::new(reserviert), HEUTE).unwrap()
}

fn reserviert(h: &Haushalt, id: i64, tag: time::Date) -> i64 {
    ruecklagen::topf_laden(h, id)
        .unwrap()
        .bestand(tag)
        .betrag
        .als_cent()
}

fn summe(k: &rechnen::Kennzahl) -> i64 {
    k.rechenweg.iter().map(|z| z.betrag.cent).sum()
}

fn frei(h: &Haushalt, konto: Option<i64>) -> rechnen::Kennzahl {
    prognose::frei_bis_eingang(&prognose::erstellen(h, HEUTE).unwrap(), konto).kennzahl
}

// ── Rücklagen ──

#[test]
fn ruecklage_zufuehrung_ueber_monats_und_jahreswechsel_und_fehlender_betrag_je_termin() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    let id = topf(
        h,
        NeuerTopf {
            faellig: Some(date!(2027 - 06 - 30)),
            zufuehrung: Cent::new(10000),
            zufuehrung_tag: 1,
            ..NeuerTopf::einfach("Urlaub", TopfArt::Urlaub, k, Cent::new(120000))
        },
        30000,
    );
    // Am Stichtag selbst kommt nichts dazu; die erste Zuführung ist am 01.12.
    assert_eq!(reserviert(h, id, HEUTE), 30000);
    assert_eq!(reserviert(h, id, date!(2026 - 12 - 01)), 40000);
    assert_eq!(reserviert(h, id, date!(2026 - 12 - 31)), 40000);
    assert_eq!(reserviert(h, id, date!(2027 - 01 - 01)), 50000);
    let daten = ruecklagen::topf_laden(h, id).unwrap();
    let b = bedarf(&daten, &[], HEUTE);
    assert_eq!(b.fehlt.als_cent(), 90000);
    // Einzahltermine nach heute bis einschließlich Fälligkeit: 01.12. bis 01.06. = 7.
    assert_eq!(b.termine, Some(7));
    // 900,00 € auf 7 Termine centgenau: 128,58 € ist der größte Teil.
    assert_eq!(b.je_termin, Some(Cent::new(12858)));
    assert!(!b.reicht, "100 € im Monat reichen nicht");
    // Kennzahl mit Rechenweg, der aufgeht.
    let kennzahl = ruecklagen::reserviert(&daten, date!(2027 - 01 - 01));
    assert_eq!(kennzahl.betrag.cent, 50000);
    assert_eq!(summe(&kennzahl), 50000);
    assert!(
        kennzahl.rechenweg[1]
            .text
            .starts_with("2 monatliche Zuführungen")
    );
    // Fälligkeit inklusive: Liegt sie genau auf einem Einzahltag, zählt dieser Tag mit.
    let mut am_ersten = daten.clone();
    am_ersten.topf.angaben.faellig = Some(date!(2027 - 06 - 01));
    assert_eq!(bedarf(&am_ersten, &[], HEUTE).termine, Some(7));
    am_ersten.topf.angaben.faellig = Some(date!(2027 - 05 - 31));
    assert_eq!(bedarf(&am_ersten, &[], HEUTE).termine, Some(6));
}

#[test]
fn ruecklage_waechst_nur_bis_zum_ziel_und_der_31_ist_der_monatsletzte() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    let id = topf(
        h,
        NeuerTopf {
            zufuehrung: Cent::new(20000),
            zufuehrung_tag: 31,
            ..NeuerTopf::einfach("Reparatur", TopfArt::Reparatur, k, Cent::new(50000))
        },
        0,
    );
    // 30.11. ist der Stichtag (Monatsletzter): Die Zuführung dieses Tages steckt schon im Bestand.
    assert_eq!(reserviert(h, id, date!(2026 - 12 - 30)), 0);
    assert_eq!(reserviert(h, id, date!(2026 - 12 - 31)), 20000);
    assert_eq!(reserviert(h, id, date!(2027 - 02 - 27)), 40000);
    // Februar hat keinen 31.: letzter Tag. Und mehr als das Ziel wird es nicht.
    assert_eq!(reserviert(h, id, date!(2027 - 02 - 28)), 50000);
    assert_eq!(reserviert(h, id, date!(2027 - 12 - 31)), 50000);
    let daten = ruecklagen::topf_laden(h, id).unwrap();
    assert_eq!(
        daten.ziel_erreicht_am(HEUTE, date!(2030 - 01 - 01)),
        Some(date!(2027 - 02 - 28))
    );
}

#[test]
fn reserviertes_geld_ist_nicht_frei_und_steht_im_rechenweg() {
    let t = haushalt();
    let h = &t.h;
    einstellungen::setzen(h, "rechnen.mindestreserve_cent", "50000").unwrap();
    let k = giro(h, "Giro", 400000);
    anlegen(
        h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 250000, 15)
        },
    );
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 100000, 1));
    // 4.000 − 1.000 Miete = 3.000 tiefster Stand; − 500 Reserve.
    assert_eq!(frei(h, None).betrag.cent, 250000);
    let id = topf(
        h,
        NeuerTopf {
            zufuehrung: Cent::new(5000),
            zufuehrung_tag: 10,
            ..NeuerTopf::einfach("Urlaub", TopfArt::Urlaub, k, Cent::new(200000))
        },
        80000,
    );
    // Bis zum 14.12. sind 800 + 50 (Zuführung am 10.12.) gebunden.
    let f = frei(h, None);
    assert_eq!(f.betrag.cent, 250000 - 85000);
    assert_eq!(summe(&f), f.betrag.cent, "Der Rechenweg geht auf");
    let zeile = f
        .rechenweg
        .iter()
        .find(|z| z.text == "zweckgebunden: Urlaub")
        .expect("Rechenweg nennt den Topf");
    assert_eq!(zeile.betrag.text, "−850,00 €");
    assert!(
        f.untertitel
            .unwrap()
            .contains("am wenigsten frei am 10.12.")
    );
    // Für das einzelne Konto gilt dasselbe.
    assert_eq!(frei(h, Some(k)).betrag.cent, 300000 - 85000);
    // Der niedrigste Stand ist der Kontostand – Rücklagen liegen ja auf dem Konto.
    let p = prognose::erstellen(h, HEUTE).unwrap();
    assert_eq!(
        prognose::niedrigster_stand(&p, None).betrag.als_cent(),
        300000
    );
    // Von Hand entnommen: wieder frei.
    ruecklagen::von_hand(h, id, Cent::new(30000), true, HEUTE).unwrap();
    assert_eq!(frei(h, None).betrag.cent, 250000 - 55000);
    assert!(ruecklagen::von_hand(h, id, Cent::new(999999), true, HEUTE).is_err());
    // Topf gelöscht: alles wieder frei.
    ruecklagen::topf_loeschen(h, id).unwrap();
    assert_eq!(frei(h, None).betrag.cent, 250000);
}

#[test]
fn engpass_vorschlag_nimmt_kein_zweckgebundenes_geld() {
    let t = haushalt();
    let h = &t.h;
    let knapp = giro(h, "Giro knapp", 10000);
    let tagesgeld = konto(h, "Tagesgeld", KontoArt::Tagesgeld, 100000);
    einmalig(
        h,
        "Rechnung",
        knapp,
        Richtung::Ausgabe,
        30000,
        date!(2026 - 12 - 03),
    );
    let p = prognose::erstellen(h, HEUTE).unwrap();
    let e = &prognose::engpaesse(&p)[0];
    assert_eq!(e.vorschlag.as_ref().unwrap().betrag.als_cent(), 20000);
    // 950 € des Tagesgelds sind reserviert: Es bleiben 50 € – zu wenig für die Umbuchung.
    let id = topf(
        h,
        NeuerTopf::einfach("Notgroschen", TopfArt::Notfall, tagesgeld, Cent::NULL),
        95000,
    );
    let p = prognose::erstellen(h, HEUTE).unwrap();
    assert!(prognose::engpaesse(&p)[0].vorschlag.is_none());
    ruecklagen::bestand_setzen(h, id, Cent::new(80000), HEUTE).unwrap();
    let p = prognose::erstellen(h, HEUTE).unwrap();
    assert_eq!(
        prognose::engpaesse(&p)[0]
            .vorschlag
            .as_ref()
            .unwrap()
            .betrag
            .als_cent(),
        20000
    );
}

/// Abnahmefall 16 (allgemein): Eine Zahlung aus einer Rücklage löst die Bindung genau einmal –
/// auch wenn sie noch einmal zugeordnet, neu eingelesen oder der Plan neu abgeglichen wird.
#[test]
fn fall_16_zahlung_aus_ruecklage_loest_die_bindung_genau_einmal() {
    let t = haushalt();
    let h = &t.h;
    einstellungen::setzen(h, "rechnen.mindestreserve_cent", "0").unwrap();
    let k = giro(h, "Giro", 500000);
    anlegen(
        h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 250000, 15)
        },
    );
    let id = topf(
        h,
        NeuerTopf::einfach("Steuern", TopfArt::Steuern, k, Cent::NULL),
        300000,
    );
    assert_eq!(frei(h, None).betrag.cent, 200000);

    // Die Steuerzahlung wird gebucht: Das Geld ist weg, die Bindung besteht noch.
    let zahlung = buchen(h, k, HEUTE, -240000, "Finanzamt Musterstadt", None);
    assert_eq!(reserviert(h, id, HEUTE), 300000);
    assert_eq!(frei(h, None).betrag.cent, 200000 - 240000);

    // Zuordnen löst die Bindung um den Betrag der Zahlung.
    ruecklagen::zahlung_zuordnen(h, id, zahlung).unwrap();
    assert_eq!(reserviert(h, id, HEUTE), 60000);
    assert_eq!(
        frei(h, None).betrag.cent,
        200000,
        "frei wie vor der Zahlung"
    );

    // Noch einmal zuordnen, noch einmal „nach dem Buchen“ (erneuter Import), Plan neu abgleichen: nichts ändert sich.
    ruecklagen::zahlung_zuordnen(h, id, zahlung).unwrap();
    buchungen::nach_dem_buchen(h, &[zahlung]).unwrap();
    plan::abgleich::neu_abgleichen(h).unwrap();
    ruecklagen::nach_dem_buchen(h).unwrap();
    assert_eq!(reserviert(h, id, HEUTE), 60000);
    assert_eq!(frei(h, None).betrag.cent, 200000);
    let angaben = ruecklagen::ansicht::topf_angaben(h, id, HEUTE).unwrap();
    assert_eq!(angaben.zahlungen.len(), 1);
    assert!(angaben.moeglich.iter().all(|z| z.umsatz_id != zahlung));

    // Der Topf wird geändert (Bestand festgeschrieben): Die Zahlung wirkt weiter genau einmal.
    let mut angaben = ruecklagen::topf_laden(h, id).unwrap().topf.angaben;
    angaben.zufuehrung = Cent::new(10000);
    ruecklagen::topf_aendern(h, id, &angaben, HEUTE).unwrap();
    ruecklagen::zahlung_zuordnen(h, id, zahlung).unwrap();
    assert_eq!(reserviert(h, id, HEUTE), 60000);
    let kennzahl = ruecklagen::reserviert(&ruecklagen::topf_laden(h, id).unwrap(), HEUTE);
    assert_eq!(summe(&kennzahl), 60000);

    // Eine zweite Rücklage kann dieselbe Zahlung nicht auch noch für sich verbuchen.
    let anderer = topf(
        h,
        NeuerTopf::einfach("Urlaub", TopfArt::Urlaub, k, Cent::NULL),
        10000,
    );
    assert!(ruecklagen::zahlung_zuordnen(h, anderer, zahlung).is_err());

    // Lösen nimmt genau diese Wirkung zurück – auch nach dem Festschreiben.
    ruecklagen::zahlung_loesen(h, zahlung).unwrap();
    assert_eq!(reserviert(h, id, HEUTE), 300000);
    ruecklagen::zahlung_loesen(h, zahlung).unwrap();
    assert_eq!(reserviert(h, id, HEUTE), 300000);

    // Eine Zahlung über dem Bestand löst höchstens, was im Topf ist.
    let grosse = buchen(h, k, HEUTE, -50000, "Reisebüro Beispiel", None);
    ruecklagen::zahlung_zuordnen(h, anderer, grosse).unwrap();
    assert_eq!(reserviert(h, anderer, HEUTE), 0);
    // Ein Eingang ist keine Zahlung aus einer Rücklage.
    let eingang = buchen(h, k, HEUTE, 5000, "Erstattung", None);
    assert!(ruecklagen::zahlung_zuordnen(h, id, eingang).is_err());
}

/// Abnahmefall 16 mit geplanter Ausgabe: Der Topf gehört zu einem Planposten. In der Vorschau zählt die
/// Verpflichtung nicht doppelt, und die Buchung, die den Posten erfüllt, löst die Bindung von selbst – einmal.
#[test]
fn fall_16_geplante_zahlung_aus_ruecklage_zaehlt_nicht_doppelt_und_loest_sich_von_selbst() {
    let t = haushalt();
    let h = &t.h;
    einstellungen::setzen(h, "rechnen.mindestreserve_cent", "0").unwrap();
    let k = giro(h, "Giro", 500000);
    anlegen(
        h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 250000, 20)
        },
    );
    let steuer = anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Einmalig,
            ab: date!(2026 - 12 - 05),
            suchtext: "Finanzamt".into(),
            ..posten("Steuernachzahlung", k, Richtung::Ausgabe, 240000, 5)
        },
    );
    // Ohne Topf: 5.000 − 2.400 = 2.600 frei.
    assert_eq!(frei(h, None).betrag.cent, 260000);
    let id = topf(
        h,
        NeuerTopf {
            planposten_id: Some(steuer),
            ..NeuerTopf::einfach("Steuern", TopfArt::Steuern, k, Cent::new(240000))
        },
        240000,
    );
    // Mit Topf: Bis zum 04.12. sind 2.400 gebunden (frei 2.600); am 05.12. geht das Geld ab und die Bindung löst
    // sich – wieder 2.600. Die 2.400 werden also nicht zweimal abgezogen.
    let f = frei(h, None);
    assert_eq!(f.betrag.cent, 260000);
    assert_eq!(summe(&f), 260000);
    let daten = ruecklagen::topf_laden(h, id).unwrap();
    assert_eq!(
        daten.faellig_am(&plan::alle_posten(h).unwrap(), HEUTE),
        Some(date!(2026 - 12 - 05)),
        "Fälligkeit kommt aus dem Planposten"
    );

    // Die Zahlung wird gebucht und erfüllt den Planposten: Die Bindung ist von selbst gelöst.
    let zahlung = buchen(h, k, HEUTE, -240000, "Finanzamt Musterstadt", None);
    assert_eq!(reserviert(h, id, HEUTE), 0);
    assert_eq!(frei(h, None).betrag.cent, 260000);
    buchungen::nach_dem_buchen(h, &[zahlung]).unwrap();
    plan::abgleich::neu_abgleichen(h).unwrap();
    ruecklagen::nach_dem_buchen(h).unwrap();
    assert_eq!(reserviert(h, id, HEUTE), 0);
    assert_eq!(frei(h, None).betrag.cent, 260000);
    // Von Hand gelöst bleibt gelöst – die Automatik ordnet nicht wieder zu.
    ruecklagen::zahlung_loesen(h, zahlung).unwrap();
    buchungen::nach_dem_buchen(h, &[zahlung]).unwrap();
    assert_eq!(reserviert(h, id, HEUTE), 240000);
    // Der Planposten wird gelöscht: Der Topf bleibt, nur die Verknüpfung fällt weg.
    plan::posten_loeschen(h, steuer).unwrap();
    assert_eq!(
        ruecklagen::topf_laden(h, id).unwrap().topf.planposten_id,
        None
    );
}

#[test]
fn ruecklage_die_nicht_reicht_wird_erst_kurz_vor_faelligkeit_gemeldet() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    let knapp = |faellig| NeuerTopf {
        faellig: Some(faellig),
        zufuehrung: Cent::new(5000),
        ..NeuerTopf::einfach(
            "Versicherung",
            TopfArt::Jahresversicherung,
            k,
            Cent::new(60000),
        )
    };
    let art = |h: &Haushalt| -> Vec<String> {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art == ruecklagen::AUFGABE_KNAPP)
            .map(|a| a.text)
            .collect()
    };
    let fern = topf(h, knapp(date!(2027 - 06 - 30)), 10000);
    assert!(art(h).is_empty(), "noch weit weg: keine Aufgabe");
    ruecklagen::topf_loeschen(h, fern).unwrap();
    let nah = topf(h, knapp(date!(2027 - 01 - 15)), 10000);
    let texte = art(h);
    assert_eq!(texte.len(), 1);
    assert!(texte[0].contains("fehlen 500,00 €"), "{}", texte[0]);
    assert!(
        texte[0].contains("nötig wären 250,00 € an jedem der 2 Einzahltermine"),
        "{}",
        texte[0]
    );
    // Ein-Klick-Antwort: Zuführung auf den nötigen Betrag setzen – dann ist die Aufgabe erledigt.
    let aufgabe = aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == ruecklagen::AUFGABE_KNAPP)
        .unwrap();
    aufgaben::beantworten(
        h,
        aufgabe.id,
        Some(ruecklagen::ANTWORT_ZUFUEHRUNG_ANPASSEN),
        kern::datei::Quelle::Hand,
    )
    .unwrap();
    assert_eq!(
        ruecklagen::topf_laden(h, nah)
            .unwrap()
            .topf
            .zufuehrung
            .als_cent(),
        25000
    );
    prognose::engpaesse_melden(h, HEUTE).unwrap();
    assert!(art(h).is_empty());
    assert_eq!(reserviert(h, nah, date!(2027 - 01 - 15)), 60000);
}

// ── Szenarien ──

fn aenderung(art: &str) -> AenderungEingabe {
    AenderungEingabe {
        art: art.into(),
        ..AenderungEingabe::default()
    }
}

/// Abnahmefall 15: Ein erwarteter Eingang kommt 30 Tage später → der engste Tag wird neu berechnet,
/// je Konto, mit Rechenweg. Der echte Plan bleibt, wie er ist, bis ausdrücklich übernommen wird.
#[test]
fn fall_15_eingang_30_tage_spaeter_engster_tag_neu() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Betriebskonto", 50000);
    let anderes = giro(h, "Privatkonto", 300000);
    let zahlung = einmalig(
        h,
        "Rechnung 2026-031",
        k,
        Richtung::Einnahme,
        200000,
        date!(2026 - 12 - 10),
    );
    anlegen(h, posten("Büromiete", k, Richtung::Ausgabe, 150000, 15));
    anlegen(h, posten("Stammkunde", k, Richtung::Einnahme, 150000, 16));
    anlegen(h, posten("Miete", anderes, Richtung::Ausgabe, 90000, 3));

    let vorher = prognose::erstellen(h, HEUTE).unwrap();
    let tief = prognose::niedrigster_stand(&vorher, Some(k));
    assert_eq!((tief.betrag.als_cent(), tief.am), (50000, HEUTE));
    assert!(prognose::engpaesse(&vorher).is_empty());

    let eingabe = SzenarioEingabe {
        id: None,
        name: "Kunde zahlt später".into(),
        aenderungen: vec![AenderungEingabe {
            posten_id: Some(zahlung),
            tage: Some(30),
            ..aenderung("verschieben")
        }],
    };
    let ergebnis = szenario::rechnen(h, &eingabe, HEUTE).unwrap();
    assert_eq!(
        ergebnis.aenderungen,
        vec!["Rechnung 2026-031: Der nächste Termin kommt 30 Tage später"]
    );
    // Das Konto: Die Büromiete (1.500 €) am 15.12. trifft auf 500 € – engster Tag ist jetzt der 15.12. mit −1.000 €.
    let w = ergebnis
        .wirkung
        .iter()
        .find(|w| w.konto_id == Some(k))
        .unwrap();
    assert!(w.geaendert);
    assert_eq!(w.niedrigster_vorher.betrag.text, "500,00 €");
    assert_eq!(
        w.niedrigster_vorher, tief.kennzahl,
        "vorher = dieselbe Kennzahl wie in der Vorschau"
    );
    assert_eq!(w.niedrigster_nachher.betrag.text, "−1.000,00 €");
    assert_eq!(
        w.niedrigster_nachher.untertitel.as_deref(),
        Some("am 15.12.2026")
    );
    assert_eq!(summe(&w.niedrigster_nachher), -100000, "Rechenweg geht auf");
    assert_ne!(
        w.niedrigster_nachher.schluessel,
        w.niedrigster_vorher.schluessel
    );
    assert!(
        w.niedrigster_nachher
            .schluessel
            .starts_with("szenario:entwurf:")
    );
    assert_eq!(w.engpass_vorher, "");
    assert_eq!(
        w.engpass_nachher,
        "Betriebskonto fällt am 15.12. auf −1.000,00 €"
    );
    // Das andere Konto ist nicht betroffen.
    let w2 = ergebnis
        .wirkung
        .iter()
        .find(|w| w.konto_id == Some(anderes))
        .unwrap();
    assert!(!w2.geaendert);
    assert_eq!(w2.niedrigster_nachher.betrag, w2.niedrigster_vorher.betrag);
    // In Sätzen.
    assert_eq!(ergebnis.bewertung, "Engpass entsteht");
    assert!(
        ergebnis
            .saetze
            .iter()
            .any(|s| s.starts_with(
                "Betriebskonto: Engpass ab 15.12., tiefster Stand −1.000,00 € am 15.12. statt 500,00 € am 30.11."
            )),
        "{:?}",
        ergebnis.saetze
    );
    // Ein Satz je Konto (Review 4): Beginn und Tiefe stehen zusammen.
    assert_eq!(
        ergebnis
            .saetze
            .iter()
            .filter(|s| s.contains("Betriebskonto"))
            .count(),
        1
    );
    // Herkunft „simuliert“: die verschobene Zahlung am 09.01.
    assert_eq!(ergebnis.zahlungen.len(), 1);
    assert_eq!(ergebnis.zahlungen[0].datum, "09.01.");
    assert_eq!(ergebnis.zahlungen[0].herkunft, "simuliert");

    // Der echte Plan ist unverändert – auch nach dem Speichern.
    let id = szenario::speichern(h, &eingabe, HEUTE).unwrap();
    let danach = prognose::erstellen(h, HEUTE).unwrap();
    assert_eq!(
        prognose::niedrigster_stand(&danach, Some(k)).kennzahl,
        tief.kennzahl
    );
    assert!(plan::posten_laden(h, zahlung).unwrap().ausnahmen.is_empty());
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .all(|a| a.art != prognose::AUFGABE_ENGPASS)
    );
    let ansicht = szenario::ansicht(h, HEUTE).unwrap();
    assert_eq!(ansicht.gespeichert.len(), 1);
    assert_eq!(ansicht.gespeichert[0].eingabe.name, "Kunde zahlt später");
    let gespeichert = &ansicht.gespeichert[0].ergebnis.wirkung[1];
    assert_eq!(gespeichert.niedrigster_nachher.betrag.text, "−1.000,00 €");
    assert_eq!(
        gespeichert.niedrigster_nachher.schluessel,
        format!("szenario:{id}:niedrigster_stand:{k}")
    );

    // Ausdrücklich übernehmen: Jetzt steht die Verschiebung im Plan, und die echte Vorschau zeigt,
    // was das Szenario gezeigt hat (dieselbe Rechnung).
    szenario::uebernehmen(h, id, HEUTE).unwrap();
    let p = plan::posten_laden(h, zahlung).unwrap();
    assert_eq!(p.ausnahmen[0].datum, Some(date!(2027 - 01 - 09)));
    let echt = prognose::erstellen(h, HEUTE).unwrap();
    let tief_echt = prognose::niedrigster_stand(&echt, Some(k));
    assert_eq!(
        (tief_echt.betrag.als_cent(), tief_echt.am),
        (-100000, date!(2026 - 12 - 15))
    );
    assert_eq!(
        tief_echt.kennzahl.rechenweg,
        w.niedrigster_nachher.rechenweg
    );
    assert!(szenario::ansicht(h, HEUTE).unwrap().gespeichert.is_empty());
    assert!(
        aufgaben::offene(h)
            .unwrap()
            .iter()
            .any(|a| a.art == prognose::AUFGABE_ENGPASS)
    );
}

#[test]
fn szenario_mehrere_aenderungen_zusammen() {
    let t = haushalt();
    let h = &t.h;
    einstellungen::setzen(h, "rechnen.mindestreserve_cent", "0").unwrap();
    let k = giro(h, "Giro", 300000);
    let spar = konto(h, "Tagesgeld", KontoArt::Tagesgeld, 100000);
    let gehalt = anlegen(
        h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 200000, 20)
        },
    );
    let miete = anlegen(h, posten("Miete", k, Richtung::Ausgabe, 100000, 1));
    let abo = anlegen(h, posten("Abo", k, Richtung::Ausgabe, 5000, 5));

    let g = Grundlage::laden(h, HEUTE).unwrap();
    let echt = g.prognose(&[], None);
    let monat = |text: &str| Monat::lesen(text).unwrap();
    let sim = g.prognose(
        &[
            // Gehalt 5 Tage später: nur der nächste Termin (20.12. → 25.12.).
            Aenderung::Verschieben {
                posten_id: gehalt,
                tage: 5,
            },
            // Abo fällt ab Januar weg; im Dezember bleibt es.
            Aenderung::Ausblenden {
                posten_id: abo,
                ab: monat("2027-01"),
                nur_monat: false,
            },
            // Miete ab Februar 1.100 €.
            Aenderung::Betrag {
                posten_id: miete,
                ab: monat("2027-02"),
                betrag: Cent::new(110000),
            },
            // Ab Januar 200 € im Monat aufs Tagesgeld.
            Aenderung::Sparrate {
                name: "Mehr sparen".into(),
                konto_id: k,
                gegenkonto_id: Some(spar),
                ab: monat("2027-01"),
                betrag: Cent::new(20000),
            },
            Aenderung::Einmalig {
                name: "Reparatur".into(),
                konto_id: k,
                datum: date!(2026 - 12 - 12),
                betrag: Cent::new(40000),
                einnahme: false,
            },
        ],
        Some("test"),
    );
    let stand = |p: &prognose::Prognose, konto: i64, tag| {
        p.stand_am(Some(konto), tag, prognose::Linie::Sicher)
            .unwrap()
            .als_cent()
    };
    // 12.12.: echt 3.000 − 1.000 − 50 = 1.950; simuliert − 400 Reparatur.
    assert_eq!(stand(&echt, k, date!(2026 - 12 - 12)), 195000);
    assert_eq!(stand(&sim, k, date!(2026 - 12 - 12)), 155000);
    // 20.12.: echt + 1.800 (90 %); simuliert kommt das Gehalt erst am 25.12.
    assert_eq!(stand(&echt, k, date!(2026 - 12 - 20)), 375000);
    assert_eq!(stand(&sim, k, date!(2026 - 12 - 24)), 155000);
    assert_eq!(stand(&sim, k, date!(2026 - 12 - 25)), 335000);
    // 05.01.: echt − 1.000 − 50; simuliert − 1.000 − 200 Sparrate, kein Abo.
    assert_eq!(stand(&echt, k, date!(2027 - 01 - 05)), 270000);
    assert_eq!(stand(&sim, k, date!(2027 - 01 - 05)), 215000);
    assert_eq!(stand(&sim, spar, date!(2027 - 01 - 05)), 120000);
    // Januar-Gehalt kommt wieder am 20. (nur der nächste Termin war verschoben).
    assert_eq!(stand(&sim, k, date!(2027 - 01 - 20)), 395000);
    // 01.02.: Miete 1.100 und zweite Sparrate.
    assert_eq!(
        stand(&sim, k, date!(2027 - 02 - 01)),
        395000 - 110000 - 20000
    );
    // Das Gesparte ist gebunden: Auf dem Tagesgeld ist nicht mehr frei als vorher.
    let stelle = sim.stelle(date!(2027 - 02 - 01));
    assert_eq!(sim.gebunden(Some(spar), stelle).als_cent(), 40000);
    assert_eq!(sim.gebunden(None, stelle).als_cent(), 40000);
    assert_eq!(echt.gebunden(None, stelle).als_cent(), 0);
    // Simulierte Werte tragen ihre Herkunft; unveränderte nicht.
    assert!(
        sim.ereignisse
            .iter()
            .filter(|e| e.text == "Reparatur")
            .all(|e| e.simuliert)
    );
    assert!(
        sim.ereignisse
            .iter()
            .filter(|e| e.text == "Abo")
            .all(|e| !e.simuliert)
    );
    let miete_sim: Vec<_> = sim
        .ereignisse
        .iter()
        .filter(|e| e.text == "Miete" && e.simuliert)
        .collect();
    assert_eq!(miete_sim.first().unwrap().datum, date!(2027 - 02 - 01));
    assert!(echt.ereignisse.iter().all(|e| !e.simuliert));
    // Die Grundlage ist unverändert: Noch einmal ohne Änderungen gerechnet kommt dasselbe heraus.
    assert_eq!(
        g.prognose(&[], None).verlauf(None, prognose::Linie::Sicher),
        echt.verlauf(None, prognose::Linie::Sicher)
    );
}

#[test]
fn szenario_uebernehmen_traegt_jede_aenderung_in_den_plan_ein() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 300000);
    let spar = konto(h, "Tagesgeld", KontoArt::Tagesgeld, 100000);
    anlegen(
        h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 200000, 20)
        },
    );
    let miete = anlegen(h, posten("Miete", k, Richtung::Ausgabe, 100000, 1));
    let abo = anlegen(h, posten("Abo", k, Richtung::Ausgabe, 5000, 5));
    let eingabe = SzenarioEingabe {
        id: None,
        name: "Alles zusammen".into(),
        aenderungen: vec![
            AenderungEingabe {
                posten_id: Some(abo),
                monat: "2027-01".into(),
                ..aenderung("ausblenden")
            },
            AenderungEingabe {
                posten_id: Some(miete),
                monat: "2027-02".into(),
                betrag: "1.100,00".into(),
                ..aenderung("betrag")
            },
            AenderungEingabe {
                konto_id: Some(k),
                gegenkonto_id: Some(spar),
                monat: "2027-01".into(),
                betrag: "200".into(),
                name: "Mehr sparen".into(),
                ..aenderung("sparrate")
            },
            AenderungEingabe {
                konto_id: Some(k),
                datum: "12.12.2026".into(),
                betrag: "400,00".into(),
                name: "Reparatur".into(),
                ..aenderung("einmalig")
            },
        ],
    };
    let simuliert = szenario::rechnen(h, &eingabe, HEUTE).unwrap();
    let anzahl_vorher = plan::alle_posten(h).unwrap().len();
    // Fehlerhafte Eingaben werden mit einem lesbaren Satz abgelehnt, gespeichert wird dann nichts.
    let mut falsch = eingabe.clone();
    falsch.aenderungen[1].betrag = "viel".into();
    assert!(szenario::speichern(h, &falsch, HEUTE).is_err());
    assert!(
        szenario::speichern(
            h,
            &SzenarioEingabe {
                name: " ".into(),
                ..eingabe.clone()
            },
            HEUTE
        )
        .is_err()
    );
    let id = szenario::speichern(h, &eingabe, HEUTE).unwrap();
    assert_eq!(
        plan::alle_posten(h).unwrap().len(),
        anzahl_vorher,
        "Speichern ändert den Plan nicht"
    );

    szenario::uebernehmen(h, id, HEUTE).unwrap();
    let alle = plan::alle_posten(h).unwrap();
    assert_eq!(
        alle.len(),
        anzahl_vorher + 2,
        "Sparrate und Reparatur sind neue Planposten"
    );
    assert_eq!(
        plan::posten_laden(h, abo).unwrap().bis,
        Some(date!(2026 - 12 - 31))
    );
    assert_eq!(
        plan::posten_laden(h, miete).unwrap().aenderungen,
        vec![(date!(2027 - 02 - 01), Cent::new(110000))]
    );
    let sparen = alle.iter().find(|p| p.name == "Mehr sparen").unwrap();
    assert_eq!(
        (sparen.richtung, sparen.gegenkonto_id, sparen.ab),
        (Richtung::Umbuchung, Some(spar), date!(2027 - 01 - 01))
    );
    assert_eq!(sparen.art, Art::Fest);
    let toepfe = ruecklagen::alle(h).unwrap();
    assert_eq!(toepfe.len(), 1, "das Gesparte ist als Rücklage gebunden");
    assert_eq!(
        toepfe[0].bestand(date!(2026 - 12 - 31)).betrag.als_cent(),
        0
    );
    assert_eq!(
        toepfe[0].bestand(date!(2027 - 02 - 01)).betrag.als_cent(),
        40000
    );
    // Die echte Vorschau zeigt jetzt, was das Szenario gezeigt hat.
    let echt = prognose::erstellen(h, HEUTE).unwrap();
    for w in &simuliert.wirkung {
        let tief = prognose::niedrigster_stand(&echt, w.konto_id);
        assert_eq!(
            tief.kennzahl.betrag, w.niedrigster_nachher.betrag,
            "{}",
            w.name
        );
        let frei = prognose::frei_bis_eingang(&echt, w.konto_id);
        assert_eq!(frei.kennzahl.betrag, w.frei_nachher.betrag, "{}", w.name);
    }
}

// ── Leisten wir uns das? ──

fn leisten_haushalt() -> (gemeinsam::Test, i64) {
    let t = haushalt();
    einstellungen::setzen(&t.h, "rechnen.mindestreserve_cent", "100000").unwrap();
    let k = giro(&t.h, "Giro", 300000);
    anlegen(
        &t.h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 300000, 28)
        },
    );
    anlegen(&t.h, posten("Miete", k, Richtung::Ausgabe, 120000, 1));
    anlegen(&t.h, posten("Leben", k, Richtung::Ausgabe, 100000, 10));
    (t, k)
}

fn kauf(konto: i64, betrag: &str, termin: &str, raten: u32) -> LeistenEingabe {
    LeistenEingabe {
        was: "Sofa".into(),
        betrag: betrag.into(),
        termin: termin.into(),
        konto_id: konto,
        raten,
    }
}

#[test]
fn leisten_ampel_gut_knapp_nein_mit_fruehestem_tragbaren_tag() {
    let (t, k) = leisten_haushalt();
    let h = &t.h;
    // Ohne Kauf: 3.000 − 1.200 − 1.000 = 800 am 10.12.; minus 1.000 Reserve = −200 … also erst Reserve senken:
    einstellungen::setzen(h, "rechnen.mindestreserve_cent", "0").unwrap();
    // Tiefster Stand je Monat: 10.12. 800; 10.01. 800 + 2.700 − 2.200 = 1.300; danach + 500 je Monat.
    // 200 € am 05.12.: Am knappsten Tag (10.12.) bleiben 600 → über der Schwelle 500: grün.
    let gut = leisten::pruefen(h, &kauf(k, "200,00", "05.12.2026", 0), HEUTE).unwrap();
    assert_eq!(gut.titel, "Sofa, 200,00 € von „Giro“");
    assert_eq!(gut.varianten.len(), 1);
    let v = &gut.varianten[0];
    assert_eq!(
        (v.kennung.as_str(), v.ampel.as_str(), v.pille.as_str()),
        ("einmalig", "gut", "tragbar")
    );
    let s = v.spielraum.as_ref().unwrap();
    assert_eq!(s.betrag.text, "600,00 €");
    assert_eq!(summe(s), 60000);
    assert_eq!(s.untertitel.as_deref(), Some("am 10.12.2026"));
    assert!(s.schluessel.starts_with("szenario:"));
    // 500 €: es bleiben 300 → gelb.
    let knapp = leisten::pruefen(h, &kauf(k, "500,00", "05.12.2026", 0), HEUTE).unwrap();
    assert_eq!(knapp.varianten[0].ampel, "achtung");
    assert!(
        knapp.varianten[0]
            .text
            .contains("bleiben nur 300,00 € frei")
    );
    assert!(knapp.varianten[0].uebernehmbar);
    // 1.200 €: am 10.12. fehlen 400 → rot. Frühester tragbarer Tag ist nach dem Gehalt (28.12.):
    // Dann ist der knappste Tag der 10.01. mit 1.300 − 1.200 = 100 → tragbar, aber knapp.
    let nein = leisten::pruefen(h, &kauf(k, "1.200,00", "05.12.2026", 12), HEUTE).unwrap();
    let [sofort, spaeter, raten] = &nein.varianten[..] else {
        panic!("drei Varianten erwartet: {:?}", nein.varianten.len());
    };
    assert_eq!(
        (sofort.ampel.as_str(), sofort.pille.as_str()),
        ("nein", "nicht tragbar")
    );
    assert!(
        sofort
            .text
            .contains("„Giro“ fiele am 10.12.2026 auf −400,00 €."),
        "{}",
        sofort.text
    );
    assert!(sofort.text.contains("fehlen 400,00 €"), "{}", sofort.text);
    assert!(!sofort.uebernehmbar);
    assert_eq!(spaeter.kennung, "spaeter");
    assert_eq!(spaeter.titel, "Einmalig ab 28.12.");
    assert_eq!(spaeter.ampel, "achtung");
    assert_eq!(spaeter.spielraum.as_ref().unwrap().betrag.text, "100,00 €");
    // Zwölf Raten zu 100 €: am 10.12. bleiben 700 → grün.
    assert_eq!(raten.titel, "12 Raten ohne Zinsen, ab 05.12.");
    assert_eq!(raten.ampel, "gut");
    assert!(
        raten.text.starts_with("12 Raten zu 100,00 €."),
        "{}",
        raten.text
    );

    // Prüfen ändert nichts; übernommen wird nur ausdrücklich, und Rotes gar nicht.
    let anzahl = plan::alle_posten(h).unwrap().len();
    assert!(
        leisten::uebernehmen(h, &kauf(k, "1.200,00", "05.12.2026", 12), "einmalig", HEUTE).is_err()
    );
    assert_eq!(plan::alle_posten(h).unwrap().len(), anzahl);
    leisten::uebernehmen(h, &kauf(k, "1.200,00", "05.12.2026", 12), "raten", HEUTE).unwrap();
    let alle = plan::alle_posten(h).unwrap();
    let rate = alle.iter().find(|p| p.name == "Sofa (Rate)").unwrap();
    assert_eq!(
        (rate.betrag.als_cent(), rate.ab, rate.bis),
        (10000, date!(2026 - 12 - 05), Some(date!(2027 - 11 - 30)))
    );
    // Falsche Eingaben: lesbare Ablehnung.
    assert!(leisten::pruefen(h, &kauf(k, "", "05.12.2026", 0), HEUTE).is_err());
    assert!(leisten::pruefen(h, &kauf(k, "100", "29.11.2026", 0), HEUTE).is_err());
    assert!(leisten::pruefen(h, &kauf(999, "100", "05.12.2026", 0), HEUTE).is_err());
}

#[test]
fn leisten_raten_centgenau_und_ruecklagen_zaehlen_nicht_als_frei() {
    let (t, k) = leisten_haushalt();
    let h = &t.h;
    einstellungen::setzen(h, "rechnen.mindestreserve_cent", "0").unwrap();
    // 1.000 € in drei Raten: 333,34 + 333,33 + 333,33.
    let e = leisten::pruefen(h, &kauf(k, "1.000,00", "05.12.2026", 3), HEUTE).unwrap();
    let raten = e.varianten.iter().find(|v| v.kennung == "raten").unwrap();
    assert!(
        raten
            .text
            .starts_with("1 Rate zu 333,34 € und 2 Raten zu 333,33 €."),
        "{}",
        raten.text
    );
    leisten::uebernehmen(h, &kauf(k, "1.000,00", "05.12.2026", 3), "raten", HEUTE).unwrap();
    let p = prognose::erstellen(h, HEUTE).unwrap();
    let summe: i64 = p
        .ereignisse
        .iter()
        .filter(|e| e.text == "Sofa (Rate)")
        .map(|e| e.real.als_cent())
        .sum();
    assert_eq!(summe, -100000, "die Raten ergeben zusammen genau den Preis");
    // Mit einer Rücklage von 700 € auf dem Konto ist ein Kauf über 200 € nicht mehr tragbar:
    // 800 − 333,34 (Rate) − 700 gebunden − 200 < 0.
    topf(
        h,
        NeuerTopf::einfach("Urlaub", TopfArt::Urlaub, k, Cent::NULL),
        70000,
    );
    let mit_topf = leisten::pruefen(h, &kauf(k, "200,00", "05.12.2026", 0), HEUTE).unwrap();
    assert_eq!(mit_topf.varianten[0].ampel, "nein");
    let s = mit_topf.varianten[0].spielraum.as_ref().unwrap();
    assert!(
        s.rechenweg
            .iter()
            .any(|z| z.text == "zweckgebunden: Urlaub")
    );
    assert_eq!(summe_kennzahl(s), s.betrag.cent);
}

fn summe_kennzahl(k: &rechnen::Kennzahl) -> i64 {
    summe(k)
}

// ── Ziele, Notfallreserve, Vermögen ──

#[test]
fn zieldatum_aus_der_rate_ueber_den_jahreswechsel_und_mit_tragbarer_rate() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    anlegen(
        h,
        NeuerPlanposten {
            gehalt: true,
            ..posten("Gehalt", k, Richtung::Einnahme, 250000, 15)
        },
    );
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 100000, 1));
    anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ..posten("Versicherung", k, Richtung::Ausgabe, 120000, 20)
        },
    );
    let id = topf(
        h,
        NeuerTopf {
            zufuehrung: Cent::new(20000),
            zufuehrung_tag: 15,
            ..NeuerTopf::einfach("Fahrrad", TopfArt::Anschaffung, k, Cent::new(100000))
        },
        40000,
    );
    // 400 + 200 (15.12.) + 200 (15.01.) + 200 (15.02.) = 1.000 am 15.02.2027.
    let daten = ruecklagen::topf_laden(h, id).unwrap();
    assert_eq!(
        daten.ziel_erreicht_am(HEUTE, date!(2030 - 01 - 01)),
        Some(date!(2027 - 02 - 15))
    );
    let ansicht = ziele::ansicht(h, HEUTE).unwrap();
    // Tragbare Sparrate: übrig laut Monatsblatt im Schnitt (2.500 − 1.000) − 1.200/12 = 1.400; − 200 Zuführung.
    let rate = ansicht.tragbare_rate.as_ref().unwrap();
    assert_eq!(rate.betrag.text, "1.200,00 €");
    assert_eq!(summe(rate), 120000);
    let ziel = &ansicht.ziele[0];
    assert_eq!(
        ziel.mit_zufuehrung,
        "Mit 200,00 € im Monat erreicht am 15.02.2027."
    );
    assert_eq!(
        ziel.mit_tragbarer_rate,
        "Mit der tragbaren Sparrate zusätzlich (1.400,00 € im Monat): am 15.12.2026."
    );
    assert_eq!(ziel.fortschritt_promille, 400);
    assert_eq!(ziel.reserviert, ruecklagen::reserviert(&daten, HEUTE));
}

#[test]
fn notfallreserve_reichweite_in_monaten() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 900000);
    let lebensmittel =
        plan::kategorie_finden_oder_anlegen(h, "lebensmittel", "Lebensmittel", "ausgabe").unwrap();
    let freizeit =
        plan::kategorie_finden_oder_anlegen(h, "freizeit", "Freizeit", "ausgabe").unwrap();
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 100000, 1));
    anlegen(
        h,
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ..posten("Versicherung", k, Richtung::Ausgabe, 120000, 20)
        },
    );
    let budget = |name: &str, kategorie: i64, cent: i64| NeuerPlanposten {
        art: Art::Budget,
        kategorie_id: Some(kategorie),
        ..posten(name, k, Richtung::Ausgabe, cent, 31)
    };
    anlegen(h, budget("Lebensmittel", lebensmittel, 40000));
    // Freizeit ist nicht notwendig und zählt nicht mit.
    anlegen(h, budget("Freizeit", freizeit, 30000));
    let ohne = ziele::ansicht(h, HEUTE).unwrap().notfall;
    assert!(
        ohne.hinweis
            .contains("Noch keine Rücklage der Art „Notfall“")
    );
    topf(
        h,
        NeuerTopf::einfach("Notgroschen", TopfArt::Notfall, k, Cent::NULL),
        330000,
    );
    topf(
        h,
        NeuerTopf::einfach("Urlaub", TopfArt::Urlaub, k, Cent::NULL),
        50000,
    );
    let n = ziele::ansicht(h, HEUTE).unwrap().notfall;
    // 1.000 Miete + 100 Versicherung (ein Zwölftel) + 400 Lebensmittel = 1.500 im Monat.
    assert_eq!(n.notwendig.betrag.text, "1.500,00 €");
    assert_eq!(summe(&n.notwendig), 150000);
    assert_eq!(n.reserve.betrag.text, "3.300,00 €");
    assert_eq!(n.reichweite, "2,2 Monate");
    assert_eq!(n.ziel, "Ziel: 3 Monate = 4.500,00 €. Es fehlen 1.200,00 €.");
    assert_eq!(n.zustand, "achtung");
    einstellungen::setzen(h, "plan.notfall_ziel_monate", "2").unwrap();
    let n = ziele::ansicht(h, HEUTE).unwrap().notfall;
    assert_eq!(n.ziel, "Ziel: 2 Monate = 3.000,00 €. Erreicht.");
    assert_eq!(n.zustand, "gut");
}

#[test]
fn vermoegensverlauf_je_monatsende_mit_schulden_gebucht_und_erwartet() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 200000);
    let kredit = konto(h, "Autokredit", KontoArt::Kredit, -500000);
    buchen(h, k, date!(2026 - 10 - 15), 50000, "Erstattung", None);
    buchen(h, kredit, date!(2026 - 11 - 02), 20000, "Rate", None);
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 30000, 1));
    let p = prognose::erstellen(h, HEUTE).unwrap();
    let verlauf = ziele::verlauf(h, &p, HEUTE).unwrap();
    // Höchstens zwölf Monate zurück (Konten gibt es seit Januar), dann zwölf Monate ab dem laufenden.
    assert_eq!(verlauf.len(), 10 + 12);
    assert_eq!(verlauf[0].monat, "Januar 2026");
    let zeile = |monat: &str| verlauf.iter().find(|v| v.monat == monat).unwrap();
    let september = zeile("September 2026");
    assert_eq!(september.herkunft, "gebucht");
    assert_eq!(
        (
            september.guthaben.betrag.cent,
            september.schulden.betrag.cent,
            september.vermoegen.betrag.cent
        ),
        (200000, -500000, -300000)
    );
    let oktober = zeile("Oktober 2026");
    assert_eq!(
        (oktober.guthaben.betrag.cent, oktober.schulden.betrag.cent),
        (250000, -500000)
    );
    assert_eq!(oktober.stichtag, "31.10.2026");
    // Laufender Monat (Stichtag heute): erwartet = Kontostand heute.
    let november = zeile("November 2026");
    assert_eq!(november.herkunft, "erwartet");
    assert_eq!(
        (november.guthaben.betrag.cent, november.schulden.betrag.cent),
        (250000, -480000)
    );
    // Jahreswechsel: Dezember −300, Januar −300.
    assert_eq!(zeile("Dezember 2026").guthaben.betrag.cent, 220000);
    assert_eq!(zeile("Januar 2027").guthaben.betrag.cent, 190000);
    assert_eq!(
        zeile("Januar 2027").vermoegen.schluessel,
        "vermoegen:2027-01"
    );
    for v in &verlauf {
        assert_eq!(summe(&v.vermoegen), v.vermoegen.betrag.cent);
        assert_eq!(
            v.guthaben.betrag.cent + v.schulden.betrag.cent,
            v.vermoegen.betrag.cent
        );
    }
    assert_eq!(
        verlauf.iter().map(|v| v.schulden_promille).max(),
        Some(1000)
    );
}

// ── Schätzung aus der Historie ──

#[test]
fn variable_ausgaben_ohne_budget_werden_aus_der_historie_geschaetzt() {
    let t = haushalt();
    let h = &t.h;
    let k = giro(h, "Giro", 500000);
    let mobil =
        plan::kategorie_finden_oder_anlegen(h, "mobilitaet", "Mobilität", "ausgabe").unwrap();
    let _ = mobil;
    let tanken = |tag, cent: i64| {
        buchen(h, k, tag, cent, "Tankstelle Beispiel", Some("Mobilität"));
    };
    anlegen(h, posten("Miete", k, Richtung::Ausgabe, 100000, 1));
    // Nur ein voller Monat mit Ausgaben im Fenster? Das Konto gibt es seit Januar, also zählen August bis Oktober voll.
    tanken(date!(2026 - 08 - 10), -9000);
    tanken(date!(2026 - 09 - 12), -12000);
    tanken(date!(2026 - 10 - 20), -6000);
    tanken(date!(2026 - 11 - 05), -3000);
    let p = prognose::erstellen(h, HEUTE).unwrap();
    let geschaetzt: Vec<_> = p.ereignisse.iter().filter(|e| e.aus_historie).collect();
    assert!(!geschaetzt.is_empty());
    assert!(
        geschaetzt
            .iter()
            .all(|e| e.herkunft == prognose::Herkunft::Geschaetzt)
    );
    assert_eq!(geschaetzt[0].text, "Mobilität (Schnitt aus 3 Monaten)");
    // Schnitt (90 + 120 + 60) / 3 = 90 € im Monat. November ist vorbei (heute ist der 30.): nichts mehr;
    // Dezember 90 €, verteilt auf 31 Tage.
    let dezember: i64 = geschaetzt
        .iter()
        .filter(|e| Monat::von(e.datum) == Monat::lesen("2026-12").unwrap())
        .map(|e| e.real.als_cent())
        .sum();
    assert_eq!(dezember, -9000);
    assert!(geschaetzt.iter().all(|e| e.datum > HEUTE));
    // Im laufenden Monat zählt nur der Rest: am 10.11. sind von 90 € schon 30 € ausgegeben.
    let frueher = prognose::erstellen(h, date!(2026 - 11 - 10)).unwrap();
    let november: i64 = frueher
        .ereignisse
        .iter()
        .filter(|e| e.aus_historie && e.datum <= date!(2026 - 11 - 30))
        .map(|e| e.real.als_cent())
        .sum();
    assert_eq!(november, -6000);
    // In der Ansicht steht die Herkunft dabei.
    let ansicht = prognose::ansicht::liquiditaet(h, HEUTE).unwrap();
    assert!(
        ansicht.bereiche[0]
            .termine
            .iter()
            .any(|z| z.herkunft == "geschätzt (bisherige Ausgaben)")
    );
    // Gibt es ein Budget für die Kategorie auf dem Konto, gilt das Budget.
    let budget = anlegen(
        h,
        NeuerPlanposten {
            art: Art::Budget,
            kategorie_id: Some(mobil),
            ..posten("Mobilität", k, Richtung::Ausgabe, 15000, 31)
        },
    );
    let p = prognose::erstellen(h, HEUTE).unwrap();
    assert!(p.ereignisse.iter().all(|e| !e.aus_historie));
    plan::posten_loeschen(h, budget).unwrap();
    // Abschaltbar.
    einstellungen::setzen(h, "plan.schaetzung_monate", "0").unwrap();
    assert!(
        prognose::erstellen(h, HEUTE)
            .unwrap()
            .ereignisse
            .iter()
            .all(|e| !e.aus_historie)
    );
    // Ein einzelner voller Monat ist kein Muster.
    einstellungen::setzen(h, "plan.schaetzung_monate", "1").unwrap();
    assert!(
        prognose::erstellen(h, HEUTE)
            .unwrap()
            .ereignisse
            .iter()
            .all(|e| !e.aus_historie)
    );
}

// ── Beispielhaushalt ──

#[test]
fn beispielhaushalt_hat_ruecklagen_und_ein_szenario_und_bleibt_sonst_wie_er_war() {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    let heute = beispiel::HEUTE;
    // Kontostände unverändert: Rücklagen und Szenarien buchen nichts.
    assert_eq!(
        rechnen::auf_allen_konten(&h, heute).unwrap().betrag.text,
        "8.111,20 €"
    );
    let r = ruecklagen::ansicht::ansicht(&h, heute).unwrap();
    assert_eq!(r.toepfe.len(), 4);
    assert_eq!(r.gebunden.betrag.text, "3.328,40 €");
    assert_eq!(summe(&r.gebunden), r.gebunden.betrag.cent);
    assert!(r.konten.iter().all(|k| k.gedeckt));
    // Frei bis zum nächsten Eingang: dieselbe Kennzahl wie auf dem Start, mit den Töpfen im Rechenweg.
    let start = kern::ansicht::start(&h, heute).unwrap();
    let frei = start
        .kennzahlen
        .iter()
        .find(|k| k.schluessel == "frei_bis_eingang")
        .unwrap();
    assert_eq!(r.frei.as_ref(), Some(frei));
    assert_eq!(frei.betrag.text, "656,41 €");
    assert_eq!(
        frei.rechenweg
            .iter()
            .filter(|z| z.text.starts_with("zweckgebunden: "))
            .count(),
        4
    );
    // Der Engpass-Vorschlag bleibt möglich: Auf dem Tagesgeld ist genug nicht gebunden.
    let p = prognose::erstellen(&h, heute).unwrap();
    let engpaesse = prognose::engpaesse(&p);
    assert_eq!(engpaesse.len(), 1);
    assert_eq!(
        engpaesse[0].vorschlag.as_ref().unwrap().betrag.als_cent(),
        20000
    );
    // Keine neue Aufgabe durch die Rücklagen (der Urlaub ist noch weit weg).
    assert!(
        aufgaben::offene(&h)
            .unwrap()
            .iter()
            .all(|a| a.art != ruecklagen::AUFGABE_KNAPP)
    );
    // Im Beispiel wird nichts aus der Historie geschätzt (erst ein voller Monat).
    assert!(p.ereignisse.iter().all(|e| !e.aus_historie));
    let s = szenario::ansicht(&h, heute).unwrap();
    assert_eq!(s.gespeichert.len(), 1);
    assert_eq!(s.gespeichert[0].ergebnis.aenderungen.len(), 2);
    assert_eq!(s.gespeichert[0].ergebnis.bewertung, "Engpass entsteht");
    // Das Szenario hat den Plan nicht geändert: Die Vorschau-Kennzahlen „vorher“ sind die echten.
    let echt = prognose::niedrigster_stand(&p, None).kennzahl;
    assert_eq!(
        s.gespeichert[0].ergebnis.wirkung[0].niedrigster_vorher,
        echt
    );
}
