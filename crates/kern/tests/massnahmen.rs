//! T2 · Verträge+ (docs/PLAN-SCHRITT-4.md): Versicherungen vergleichen, Markt, Maßnahmen gemeinsam
//! rechnen (Abnahmefall 12 mit Sondertilgung) und Wirkung messen. Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{Test, buchen, giro, haushalt};
use kern::ki::anbindung::{Anbieter, Anfrage, Rohantwort};
use kern::plan::{self, NeuerPlanposten, Rhythmus, Richtung};
use kern::prognose;
use kern::rechnen::Kennzahl;
use kern::vertraege::markt::{self, Gueltigkeit, MarktArt, NeueKondition};
use kern::vertraege::massnahmen::{self, MassnahmeEingabe, NeueMassnahme};
use kern::vertraege::vergleich::{self, Angaben};
use kern::vertraege::{self, Art, Einheit, NeuerVertrag, PlanWahl};
use kern::{Cent, Haushalt, beispiel, einstellungen, ki};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn summe(k: &Kennzahl) -> i64 {
    k.rechenweg.iter().map(|z| z.betrag.cent).sum()
}

fn beispielhaushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    (ordner, h)
}

/// Kredit über 10.000,00 € zu 6 %, 300,00 € am 16. jedes Monats, mit eigenem Planposten.
fn kredit(t: &Test, konto: i64) -> i64 {
    vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            anbieter: "Musterbank".into(),
            darlehen: Some(Cent::new(1_000_000)),
            zins: 6_000,
            plan: PlanWahl::Neu,
            ..NeuerVertrag::einfach(
                Art::Kredit,
                "Autokredit",
                konto,
                Cent::new(30_000),
                Rhythmus::Monatlich,
                date!(2026 - 01 - 16),
            )
        },
        HEUTE,
    )
    .unwrap()
}

/// Versicherung mit 80,00 € am 15. jedes Monats, mit eigenem Planposten.
fn versicherung(t: &Test, konto: i64) -> i64 {
    vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            anbieter: "Versicherung Beispiel AG".into(),
            kuendigungsfrist: Some((3, Einheit::Monate)),
            plan: PlanWahl::Neu,
            ..NeuerVertrag::einfach(
                Art::Versicherung,
                "Hausrat",
                konto,
                Cent::new(8_000),
                Rhythmus::Monatlich,
                date!(2026 - 01 - 15),
            )
        },
        HEUTE,
    )
    .unwrap()
}

fn eingabe(art: &str, vertrag: i64, betrag: &str, datum: &str) -> MassnahmeEingabe {
    MassnahmeEingabe {
        art: art.into(),
        vertrag_id: vertrag,
        betrag: betrag.into(),
        datum: datum.into(),
        zins: String::new(),
        kosten: "0,00".into(),
    }
}

// ── Maßnahmen gemeinsam rechnen ─────────────────────────────────────────────────────────────

/// Abnahmefall 12: Jahreszahlung und Sondertilgung **gemeinsam** auf allen Konten → niedrigster
/// Saldo mit Datum und Konto. Einzeln wäre der Engpass nicht aufgefallen.
#[test]
fn abnahme_12_jahreszahlung_und_sondertilgung_gemeinsam_niedrigster_saldo_mit_datum() {
    let t = haushalt();
    // 4.600,00 €; die Kreditrate vom 16.11. ist noch nicht gebucht und zählt als überfällig für heute.
    let k = giro(&t.h, "Giro Tom", 460_000);
    let zweites = giro(&t.h, "Giro Lena", 50_000);
    let monatlich = |name: &str, richtung, cent, tag| {
        NeuerPlanposten::monatlich(
            name,
            k,
            richtung,
            Cent::new(cent),
            tag,
            date!(2026 - 01 - 01),
        )
    };
    plan::posten_anlegen(
        &t.h,
        &NeuerPlanposten {
            gehalt: true,
            ab: date!(2026 - 12 - 01),
            ..monatlich("Gehalt", Richtung::Einnahme, 250_000, 28)
        },
    )
    .unwrap();
    plan::posten_anlegen(&t.h, &monatlich("Miete", Richtung::Ausgabe, 100_000, 1)).unwrap();
    let v = versicherung(&t, k);
    let kr = kredit(&t, k);

    // Ausgangslage: 4.600 − 300 (überfällig) − 1.000 (01.12.) − 80 (15.12.) − 300 (16.12.) = 2.920,00 € am 16.12.
    let vorher = prognose::erstellen(&t.h, HEUTE).unwrap();
    let tief = prognose::niedrigster_stand(&vorher, Some(k));
    assert_eq!(
        (tief.betrag.als_cent(), tief.am),
        (292_000, date!(2026 - 12 - 16))
    );

    // Zur Wahl stehen Jahreszahlung, Sondertilgung, Ablösen und Umschulden.
    let moeglich = massnahmen::moegliche(&t.h, HEUTE).unwrap();
    let kennungen: Vec<&str> = moeglich.iter().map(|m| m.kennung.as_str()).collect();
    assert_eq!(
        kennungen,
        vec![
            format!("jahreszahlung:{v}"),
            format!("sondertilgung:{kr}"),
            format!("abloesen:{kr}"),
            format!("umschulden:{kr}"),
        ]
    );
    // Die Jahreszahlung ist mit dem Beitrag im Jahr und dem nächsten Termin vorbelegt.
    assert_eq!(moeglich[0].eingabe.betrag, "960,00");
    assert_eq!(moeglich[0].eingabe.datum, "15.12.2026");
    // Sich ausschließende Varianten sind gekennzeichnet: dieselbe Gruppe, mit Satz dazu.
    assert!(
        moeglich[1..]
            .iter()
            .all(|m| m.gruppe == format!("kredit:{kr}"))
    );
    assert!(moeglich[1].ausschluss.contains("Ablösen oder Umschulden"));
    assert_ne!(moeglich[0].gruppe, moeglich[1].gruppe);
    assert!(moeglich[0].ausschluss.is_empty());

    // Jahreszahlung 900,00 € am 15.12. und Sondertilgung 2.000,00 € zur nächsten Rate (16.12.).
    let jahr = eingabe("jahreszahlung", v, "900,00", "15.12.2026");
    let sonder = eingabe("sondertilgung", kr, "2.000,00", "");
    let e = massnahmen::rechnen(&t.h, &[jahr.clone(), sonder.clone()], HEUTE).unwrap();
    // 4.300 (nach der überfälligen Rate) − 1.000 (01.12.) − 900 (15.12.) − 300 − 2.000 (16.12.) = 100,00 € am 16.12.
    assert_eq!(e.tiefster.betrag.text, "100,00 €");
    assert_eq!(e.tiefster.untertitel.as_deref(), Some("am 16.12.2026"));
    assert_eq!(e.tiefster_konto, "Giro Tom");
    assert_eq!(summe(&e.tiefster), 10_000);
    assert_eq!(
        e.tiefster_satz,
        "Niedrigster Stand mit allen 2 Maßnahmen: 100,00 € am 16.12.2026 auf Giro Tom."
    );
    // Auf allen Konten: Haushaltskonten zusammen und jedes Konto einzeln.
    let namen: Vec<&str> = e.wirkung.wirkung.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(
        namen,
        vec!["Haushaltskonten zusammen", "Giro Tom", "Giro Lena"]
    );
    let zusammen = &e.wirkung.wirkung[0];
    assert_eq!(zusammen.niedrigster_vorher.betrag.cent, 342_000);
    assert_eq!(zusammen.niedrigster_nachher.betrag.cent, 60_000);
    assert_eq!(
        zusammen.niedrigster_nachher.untertitel.as_deref(),
        Some("am 16.12.2026")
    );
    // Dieselbe Zahl, derselbe Name: Der niedrigste Stand ist die Kennzahl des Kontos.
    let tom = &e.wirkung.wirkung[1];
    assert_eq!(tom.niedrigster_nachher, e.tiefster);
    assert_eq!(
        e.tiefster.schluessel,
        format!("szenario:massnahmen:niedrigster_stand:{k}")
    );
    assert!(tom.geaendert);
    assert!(!e.wirkung.wirkung[2].geaendert);
    assert_eq!(e.wirkung.wirkung[2].konto_id, Some(zweites));
    // Je Maßnahme ein Satz und eine Ersparnis mit Rechenweg; die Summe steht darüber.
    assert_eq!(e.massnahmen.len(), 2);
    assert!(
        e.massnahmen[0]
            .satz
            .contains("900,00 € am 15.12.2026 von Giro Tom")
    );
    assert!(e.massnahmen[0].satz.contains("Ab Dezember 2026 entfallen"));
    assert_eq!(e.massnahmen[0].ersparnis.betrag.text, "60,00 €");
    assert!(
        e.massnahmen[1]
            .satz
            .contains("2.000,00 € am 16.12.2026 von Giro Tom")
    );
    for m in &e.massnahmen {
        assert_eq!(summe(&m.ersparnis), m.ersparnis.betrag.cent);
    }
    assert!(e.massnahmen[1].ersparnis.betrag.cent > 0);
    assert_eq!(
        e.ersparnis.betrag.cent,
        e.massnahmen
            .iter()
            .map(|m| m.ersparnis.betrag.cent)
            .sum::<i64>()
    );
    assert_eq!(summe(&e.ersparnis), e.ersparnis.betrag.cent);

    // Einzeln gerechnet bleibt das Konto weit im Plus – erst zusammen wird es eng.
    let nur_jahr = massnahmen::rechnen(&t.h, std::slice::from_ref(&jahr), HEUTE).unwrap();
    assert_eq!(nur_jahr.tiefster.betrag.cent, 210_000);
    let nur_sonder = massnahmen::rechnen(&t.h, &[sonder], HEUTE).unwrap();
    assert_eq!(nur_sonder.tiefster.betrag.cent, 92_000);
    assert_eq!(
        nur_sonder.tiefster.untertitel.as_deref(),
        Some("am 16.12.2026")
    );

    // 200 € mehr Sondertilgung: Das Konto rutscht am 16.12. ins Minus → Engpass an diesem Tag.
    let mehr = eingabe("sondertilgung", kr, "2.200,00", "");
    let e = massnahmen::rechnen(&t.h, &[jahr.clone(), mehr.clone()], HEUTE).unwrap();
    assert_eq!(e.tiefster.betrag.text, "−100,00 €");
    assert_eq!(e.tiefster.untertitel.as_deref(), Some("am 16.12.2026"));
    assert_eq!(e.wirkung.zustand, "engpass");
    assert!(
        e.wirkung
            .saetze
            .iter()
            .any(|s| s.contains("Engpass ab 16.12.")),
        "{:?}",
        e.wirkung.saetze
    );

    // Ablösen und Sondertilgung desselben Kredits schließen sich aus.
    let abloesen = eingabe("abloesen", kr, "", "");
    let fehler = massnahmen::rechnen(&t.h, &[jahr.clone(), mehr, abloesen.clone()], HEUTE)
        .unwrap_err()
        .to_string();
    assert!(
        fehler.contains("„Sondertilgung“ und „Ablösen“ für Autokredit schließen sich aus"),
        "{fehler}"
    );
    // Ablösen allein mit der Jahreszahlung geht: Restschuld auf einmal, danach keine Raten mehr.
    let e = massnahmen::rechnen(&t.h, &[jahr, abloesen], HEUTE).unwrap();
    assert!(e.massnahmen[1].satz.contains("Danach entfallen die Raten"));
    assert!(e.tiefster.betrag.cent < 0);

    // Gerechnet heißt nicht geändert: Der Plan und die Vorschau sind wie vorher.
    let danach = prognose::erstellen(&t.h, HEUTE).unwrap();
    let tief = prognose::niedrigster_stand(&danach, Some(k));
    assert_eq!(
        (tief.betrag.als_cent(), tief.am),
        (292_000, date!(2026 - 12 - 16))
    );
    assert_eq!(vorher.ereignisse, danach.ereignisse);
}

#[test]
fn massnahmen_pruefen_ihre_eingaben() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let v = versicherung(&t, k);
    let kr = kredit(&t, k);
    let fehler =
        |e: &[MassnahmeEingabe]| massnahmen::rechnen(&t.h, e, HEUTE).unwrap_err().to_string();
    assert!(fehler(&[]).contains("mindestens eine Maßnahme"));
    assert!(fehler(&[eingabe("zaubern", v, "1,00", "")]).contains("gibt es nicht"));
    assert!(
        fehler(&[eingabe("jahreszahlung", v, "900,00", "29.11.2026")]).contains("zwischen heute")
    );
    assert!(fehler(&[eingabe("sondertilgung", kr, "", "")]).contains("Betrag"));
    assert!(fehler(&[eingabe("umschulden", kr, "", "")]).contains("neue Sollzins"));
    assert!(fehler(&[eingabe("sondertilgung", v, "100,00", "")]).contains("keinen Tilgungsplan"));
    let doppelt = eingabe("jahreszahlung", v, "900,00", "15.12.2026");
    assert!(fehler(&[doppelt.clone(), doppelt]).contains("doppelt gewählt"));

    // Umschulden zu 3,5 %: nur die Wechselkosten fließen, die Raten enden früher.
    let um = MassnahmeEingabe {
        zins: "3,5".into(),
        kosten: "50,00".into(),
        ..eingabe("umschulden", kr, "", "")
    };
    let e = massnahmen::rechnen(&t.h, &[um], HEUTE).unwrap();
    assert!(e.massnahmen[0].satz.contains("zu 3,50 % umschulden"));
    assert!(
        e.massnahmen[0]
            .satz
            .contains("50,00 € Wechselkosten am 16.12.2026")
    );
    assert_eq!(
        summe(&e.massnahmen[0].ersparnis),
        e.massnahmen[0].ersparnis.betrag.cent
    );
    // Ohne eingegebene Wechselkosten gilt die gesetzliche Obergrenze – und das steht dabei.
    let ab = MassnahmeEingabe {
        kosten: String::new(),
        ..eingabe("abloesen", kr, "", "")
    };
    let e = massnahmen::rechnen(&t.h, &[ab], HEUTE).unwrap();
    assert!(
        e.massnahmen[0]
            .satz
            .contains("gesetzliche Obergrenze angenommen")
    );
}

// ── Versicherungen vergleichen ──────────────────────────────────────────────────────────────

fn angebot(
    vertrag: i64,
    anbieter: &str,
    beitrag: Option<i64>,
    rhythmus: Rhythmus,
) -> NeueKondition {
    NeueKondition {
        vertrag_id: Some(vertrag),
        anbieter: anbieter.into(),
        bezeichnung: "Komfort".into(),
        beitrag: beitrag.map(Cent::new),
        rhythmus,
        ..NeueKondition::mit_beleg(
            MarktArt::Tarif,
            "Angebot per Brief",
            date!(2026 - 11 - 20),
            date!(2026 - 12 - 31),
        )
    }
}

#[test]
fn versicherung_beitrag_auf_ein_jahr_und_ersparnis_nur_wenn_vergleichbar() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let v = versicherung(&t, k);
    vergleich::angaben_speichern(
        &t.h,
        v,
        &Angaben {
            leistung: "Hausrat bis 50.000 €".into(),
            selbstbehalt: Some(Cent::new(15_000)),
            ausschluesse: "Fahrraddiebstahl".into(),
        },
    )
    .unwrap();
    // Vierteljährlich 222,22 € → 888,88 € im Jahr; 15,00 € Wechselkosten.
    let a = markt::speichern(
        &t.h,
        None,
        &NeueKondition {
            wechselkosten: Cent::new(1_500),
            selbstbehalt: Some(Cent::NULL),
            ..angebot(v, "Anbieter A", Some(22_222), Rhythmus::Vierteljaehrlich)
        },
        HEUTE,
    )
    .unwrap();
    // Ohne Beitrag: „Angebot erforderlich“.
    let b = markt::speichern(
        &t.h,
        None,
        &angebot(v, "Anbieter B", None, Rhythmus::Jaehrlich),
        HEUTE,
    )
    .unwrap();
    // Seit gestern abgelaufen.
    let c = markt::speichern(
        &t.h,
        None,
        &NeueKondition {
            vergleichbar: true,
            gueltig_bis: date!(2026 - 11 - 29),
            ..angebot(v, "Anbieter C", Some(50_000), Rhythmus::Jaehrlich)
        },
        HEUTE,
    )
    .unwrap();

    let sicht = vergleich::ansicht(&t.h, HEUTE).unwrap();
    assert_eq!(sicht.versicherungen.len(), 1);
    let vs = &sicht.versicherungen[0];
    assert_eq!(vs.spalten.len(), 4);
    let spalte = |id: i64| {
        vs.spalten
            .iter()
            .find(|s| s.kondition_id == Some(id))
            .unwrap()
    };
    // Eigener Vertrag: 80,00 € × 12 = 960,00 € – dieselbe Kennzahl wie in den Einzelheiten.
    let eigen = &vs.spalten[0];
    assert_eq!(eigen.art, "eigen");
    let jahr = eigen.im_jahr.as_ref().unwrap();
    assert_eq!(jahr.betrag.text, "960,00 €");
    assert_eq!(jahr.schluessel, format!("vertrag_im_jahr:{v}"));
    assert_eq!(jahr.rechenweg[0].text, "80,00 € × 12");
    assert_eq!(eigen.selbstbehalt, "150,00 €");
    assert_eq!(eigen.kuendigungsfrist, "3 Monate zum Ablauf");
    assert_eq!(eigen.ausschluesse, "Fahrraddiebstahl");

    // Angebot A: Rhythmus beachtet, centgenau, mit Rechenweg. Noch nicht vergleichbar → keine Ersparnis.
    let sa = spalte(a);
    let jahr_a = sa.im_jahr.as_ref().unwrap();
    assert_eq!(jahr_a.betrag.text, "888,88 €");
    assert_eq!(jahr_a.rechenweg[0].text, "222,22 € × 4");
    assert_eq!(sa.beitrag, "222,22 € je Vierteljahr");
    assert_eq!(sa.selbstbehalt, "keiner");
    assert_eq!(sa.leistung, "nicht angegeben");
    assert!(sa.ersparnis.is_none());
    assert!(sa.ersparnis_text.contains("vergleichbar bestätigt"));
    assert!(sa.bestaetigbar && !sa.vergleichbar);
    assert!(
        sa.beleg
            .contains("Quelle: Angebot per Brief · abgerufen 20.11.2026 · gültig bis 31.12.2026")
    );
    assert!(vs.satz.contains("Noch keine Ersparnis"));

    // Angebot B: kein Beitrag → „Angebot erforderlich“, nie eine geschätzte Zahl.
    let sb = spalte(b);
    assert_eq!(sb.beitrag, "Angebot erforderlich");
    assert_eq!(sb.status.text, "Angebot erforderlich");
    assert!(sb.im_jahr.is_none() && sb.ersparnis.is_none());
    assert!(!sb.bestaetigbar);
    assert!(
        markt::vergleichbar_setzen(&t.h, b, true)
            .unwrap_err()
            .to_string()
            .contains("Ohne Beitrag")
    );

    // Angebot C: abgelaufen → veraltet, nicht mehr im Vergleich – obwohl als vergleichbar bestätigt.
    let sc = spalte(c);
    assert_eq!(sc.status.text, "veraltet");
    assert!(!sc.im_vergleich && sc.ersparnis.is_none());
    assert!(sc.ersparnis_text.contains("Veraltet seit 29.11.2026"));
    assert!(
        vs.satz
            .contains("1 veraltetes Angebot wird nicht mehr mitgerechnet")
    );

    // Der Mensch bestätigt „vergleichbar“ → Ersparnis im ersten Jahr: 960,00 − 888,88 − 15,00 = 56,12 €.
    markt::vergleichbar_setzen(&t.h, a, true).unwrap();
    let sicht = vergleich::ansicht(&t.h, HEUTE).unwrap();
    let vs = &sicht.versicherungen[0];
    let sa = vs
        .spalten
        .iter()
        .find(|s| s.kondition_id == Some(a))
        .unwrap();
    let ersparnis = sa.ersparnis.as_ref().unwrap();
    assert_eq!(ersparnis.betrag.text, "56,12 €");
    assert_eq!(summe(ersparnis), 5_612);
    assert_eq!(ersparnis.rechenweg.len(), 3);
    assert!(vs.satz.starts_with(
        "Bei vergleichbarer Leistung spart Anbieter A · Komfort im ersten Jahr 56,12 €."
    ));

    // Stichtag inklusive: Am Tag „gültig bis“ gilt das Angebot noch, am Tag danach nicht mehr.
    let k_a = markt::laden(&t.h, a).unwrap();
    assert!(k_a.im_vergleich(date!(2026 - 12 - 31)));
    assert!(!k_a.im_vergleich(date!(2027 - 01 - 01)));
    assert_eq!(k_a.gueltigkeit(HEUTE, 14), Gueltigkeit::Gueltig);
    assert_eq!(
        k_a.gueltigkeit(date!(2026 - 12 - 17), 14),
        Gueltigkeit::LaeuftBaldAb
    );
    assert_eq!(
        k_a.gueltigkeit(date!(2027 - 01 - 01), 14),
        Gueltigkeit::Veraltet
    );
    let spaeter = vergleich::ansicht(&t.h, date!(2027 - 01 - 01)).unwrap();
    assert!(
        spaeter.versicherungen[0]
            .spalten
            .iter()
            .all(|s| s.ersparnis.is_none())
    );
    assert!(
        spaeter.versicherungen[0]
            .satz
            .contains("Kein Angebot gilt mehr")
    );

    // Löschen des Vertrags nimmt seine Angebote mit.
    vertraege::loeschen(&t.h, v).unwrap();
    assert!(markt::alle(&t.h).unwrap().is_empty());
}

#[test]
fn markt_ohne_quelle_wird_nichts_gespeichert() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let kr = kredit(&t, k);
    let gut = NeueKondition {
        zins_effektiv: Some(3_890),
        ..NeueKondition::mit_beleg(
            MarktArt::Kredit,
            "Zinsstatistik (erfunden)",
            date!(2026 - 11 - 12),
            date!(2026 - 12 - 31),
        )
    };
    let fehler = |k: &NeueKondition| {
        markt::speichern(&t.h, None, k, HEUTE)
            .unwrap_err()
            .to_string()
    };
    assert!(
        fehler(&NeueKondition {
            quelle: "  ".into(),
            ..gut.clone()
        })
        .contains("Quelle")
    );
    assert!(
        fehler(&NeueKondition {
            zins_effektiv: None,
            ..gut.clone()
        })
        .contains("Sollzins")
    );
    assert!(
        fehler(&NeueKondition {
            abgerufen: date!(2026 - 12 - 01),
            ..gut.clone()
        })
        .contains("Zukunft")
    );
    assert!(
        fehler(&NeueKondition {
            gueltig_bis: date!(2026 - 11 - 01),
            ..gut.clone()
        })
        .contains("vor dem Abrufdatum")
    );
    assert!(
        fehler(&NeueKondition {
            laufzeit_von: Some(48),
            laufzeit_bis: Some(12),
            ..gut.clone()
        })
        .contains("Laufzeit")
    );
    // Ein Angebot gehört zu einer Versicherung, nicht zu einem Kredit.
    assert!(
        fehler(&angebot(kr, "Anbieter", Some(100), Rhythmus::Jaehrlich)).contains("Versicherung")
    );
    assert!(markt::alle(&t.h).unwrap().is_empty());
    let id = markt::speichern(&t.h, None, &gut, HEUTE).unwrap();
    // Das Formular liest und zeigt dieselben Werte.
    let mut e = markt::eingabe_von(&markt::laden(&t.h, id).unwrap());
    assert_eq!(
        (e.zins_effektiv.as_str(), e.abgerufen.as_str()),
        ("3,89", "12.11.2026")
    );
    e.zins_nominal = "3,82".into();
    e.laufzeit_bis = "84".into();
    e.betrag_von = "2.500,00".into();
    assert_eq!(markt::eingabe_speichern(&t.h, &e, HEUTE).unwrap(), id);
    let k = markt::laden(&t.h, id).unwrap();
    assert_eq!(k.rechenzins(), Some((3_820, true)));
    assert_eq!(k.angaben.betrag_von, Some(Cent::new(250_000)));
    markt::loeschen(&t.h, id).unwrap();
    assert!(markt::alle(&t.h).unwrap().is_empty());
}

#[test]
fn eigener_kredit_gegen_den_markt_mit_grenze_der_wechselkosten() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 100_000);
    let kr = kredit(&t, k);
    let kondition = |zins: i64, bis: time::Date| NeueKondition {
        anbieter: "Onlinebank Beispiel".into(),
        zins_effektiv: Some(zins),
        ..NeueKondition::mit_beleg(
            MarktArt::Kredit,
            "Produktseite (erfunden)",
            date!(2026 - 11 - 12),
            bis,
        )
    };
    let guenstig =
        markt::speichern(&t.h, None, &kondition(3_500, date!(2026 - 12 - 31)), HEUTE).unwrap();
    let teuer =
        markt::speichern(&t.h, None, &kondition(7_900, date!(2026 - 12 - 31)), HEUTE).unwrap();
    let veraltet =
        markt::speichern(&t.h, None, &kondition(1_000, date!(2026 - 11 - 20)), HEUTE).unwrap();
    let zu_gross = markt::speichern(
        &t.h,
        None,
        &NeueKondition {
            betrag_von: Some(Cent::new(2_000_000)),
            ..kondition(2_000, date!(2026 - 12 - 31))
        },
        HEUTE,
    )
    .unwrap();

    let sicht = vergleich::ansicht(&t.h, HEUTE).unwrap();
    assert_eq!(sicht.kredite.len(), 1);
    let kv = &sicht.kredite[0];
    assert!(kv.unter.starts_with("Restschuld "), "{}", kv.unter);
    assert!(
        kv.unter
            .contains("nach der Rate am 16.12.2026 · Sollzins 6,00 %")
    );
    // Veraltete Konditionen werden nicht verglichen – auch wenn sie die günstigsten wären.
    assert!(kv.zeilen.iter().all(|z| z.kondition_id != veraltet));
    assert!(
        kv.satz
            .contains("1 veraltete Kondition wird nicht mehr verglichen")
    );
    assert_eq!(sicht.markt.len(), 4);
    assert_eq!(
        sicht
            .markt
            .iter()
            .find(|m| m.id == veraltet)
            .unwrap()
            .status
            .text,
        "veraltet"
    );
    // Die größte Zinsersparnis steht oben.
    assert_eq!(kv.zeilen[0].kondition_id, guenstig);
    let z = &kv.zeilen[0];
    let grenze = z.grenze.as_ref().unwrap();
    assert!(grenze.betrag.cent > 0);
    assert_eq!(summe(grenze), grenze.betrag.cent);
    assert_eq!(
        grenze.schluessel,
        format!("markt_umschulden:{kr}:{guenstig}:grenze")
    );
    assert!(z.satz.contains(&format!(
        "solange die Wechselkosten unter {} bleiben",
        grenze.betrag.text
    )));
    assert!(z.satz.contains("effektiven Jahreszins"));
    let ersparnis = z.ersparnis.as_ref().unwrap();
    assert_eq!(summe(ersparnis), ersparnis.betrag.cent);
    assert_eq!(
        ersparnis.betrag.cent,
        grenze.betrag.cent - z.kosten.as_ref().unwrap().cent
    );
    // Dieselbe Rechnung wie die Variante „Umschulden“ am Vertrag.
    let v = vertraege::laden(&t.h, kr).unwrap();
    let varianten = kern::vertraege::tilgung::varianten(
        &v.darlehen_angaben().unwrap(),
        HEUTE,
        &kern::vertraege::tilgung::Wuensche {
            neuer_zins: Some(3_500),
            ..Default::default()
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        varianten.liste.last().unwrap().grenze.als_cent(),
        grenze.betrag.cent
    );
    // Teurer als der eigene Kredit: kein Vorteil.
    let zt = kv.zeilen.iter().find(|z| z.kondition_id == teuer).unwrap();
    assert_eq!(zt.bewertung.text, "kein Vorteil");
    // Betragsspanne passt nicht: nicht verglichen, mit Grund.
    let zg = kv
        .zeilen
        .iter()
        .find(|z| z.kondition_id == zu_gross)
        .unwrap();
    assert_eq!(zg.bewertung.text, "passt nicht");
    assert!(zg.grenze.is_none() && zg.satz.contains("unter dem kleinsten Betrag"));
    // Umschulden ist mit dem niedrigsten gültigen Zins vorbelegt – nicht mit dem veralteten.
    let um = massnahmen::moegliche(&t.h, HEUTE)
        .unwrap()
        .into_iter()
        .find(|m| m.kennung == format!("umschulden:{kr}"))
        .unwrap();
    assert_eq!(um.eingabe.zins, "2,00");
}

// ── Aus Text lesen (KI) ─────────────────────────────────────────────────────────────────────

struct Attrappe {
    antwort: String,
    gefragt: RefCell<Vec<String>>,
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        self.gefragt.borrow_mut().push(a.text.clone());
        Ok(Rohantwort {
            inhalt: self.antwort.clone(),
            token_ein: Some(200),
            token_aus: Some(60),
        })
    }
}

#[test]
fn aus_text_lesen_uebernimmt_zahlen_nur_woertlich_und_speichert_nichts() {
    let t = haushalt();
    let text = "Ratenkredit der Onlinebank Beispiel: effektiver Jahreszins 3,89 % p. a., \
                gebundener Sollzins 3,82 % p. a., Nettodarlehensbetrag 2.500,00 € bis 50.000,00 €, \
                Laufzeit 12 bis 84 Monate. Angebot gültig bis 31.12.2026.";
    // Ohne KI: ein klarer Satz, kein Aufruf – alles geht von Hand.
    let fehler = markt::aus_text_lesen(&t.h, HEUTE, MarktArt::Kredit, None, text)
        .unwrap_err()
        .to_string();
    assert!(fehler.contains("Die KI ist aus"), "{fehler}");
    assert!(!vergleich::ansicht(&t.h, HEUTE).unwrap().ki_bereit);

    for (schluessel, wert) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", "ausgedacht-fuer-den-test"),
    ] {
        ki::einstellung_setzen(&t.h, schluessel, wert).unwrap();
    }
    assert!(vergleich::ansicht(&t.h, HEUTE).unwrap().ki_bereit);
    // Die Antwort nennt einen Sollzins (3,49) und einen Höchstbetrag (75.000,00), die nicht im Text stehen.
    let attrappe = Rc::new(Attrappe {
        antwort: r#"{"anbieter": "Onlinebank Beispiel", "bezeichnung": "Ratenkredit",
            "zins_effektiv": "3,89", "zins_nominal": "3,49", "laufzeit_von_monate": 12,
            "laufzeit_bis_monate": 84, "betrag_von": "2.500,00", "betrag_bis": "75.000,00",
            "gueltig_bis": "2026-12-31"}"#
            .into(),
        gefragt: RefCell::default(),
    });
    let gelesen = ki::mit_anbieter(attrappe.clone(), || {
        markt::aus_text_lesen(&t.h, HEUTE, MarktArt::Kredit, None, text)
    })
    .unwrap();
    assert_eq!(attrappe.gefragt.borrow().len(), 1);
    assert!(attrappe.gefragt.borrow()[0].contains("<<<INHALT"));
    let e = &gelesen.eingabe;
    assert_eq!(e.anbieter, "Onlinebank Beispiel");
    assert_eq!(e.zins_effektiv, "3,89");
    assert_eq!(e.zins_nominal, "", "3,49 steht nicht im Text");
    assert_eq!(
        (e.laufzeit_von.as_str(), e.laufzeit_bis.as_str()),
        ("12", "84")
    );
    assert_eq!(e.betrag_von, "2.500,00");
    assert_eq!(e.betrag_bis, "", "75.000,00 steht nicht im Text");
    assert_eq!(e.gueltig_bis, "31.12.2026");
    // Quelle bleibt leer, abgerufen ist heute: Das trägt der Mensch ein.
    assert_eq!(
        (e.quelle.as_str(), e.abgerufen.as_str()),
        ("", "30.11.2026")
    );
    assert!(
        gelesen.hinweise[1].contains("Sollzins") && gelesen.hinweise[1].contains("Betrag bis"),
        "{:?}",
        gelesen.hinweise
    );
    // Gespeichert ist nichts – erst das bestätigte Formular speichert, und nur mit Quelle.
    assert!(markt::alle(&t.h).unwrap().is_empty());
    assert!(
        markt::eingabe_speichern(&t.h, e, HEUTE)
            .unwrap_err()
            .to_string()
            .contains("Quelle")
    );
    let mut bestaetigt = e.clone();
    bestaetigt.quelle = "Produktseite (erfunden)".into();
    markt::eingabe_speichern(&t.h, &bestaetigt, HEUTE).unwrap();
    assert_eq!(markt::alle(&t.h).unwrap().len(), 1);
}

// ── Wirkung messen ──────────────────────────────────────────────────────────────────────────

#[test]
fn wirkung_geplant_realisiert_und_prognosefehler_getrennt() {
    let t = haushalt();
    let k = giro(&t.h, "Giro", 500_000);
    let v = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            anbieter: "Stromversorger Beispiel".into(),
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                Art::Abo,
                "Strom",
                k,
                Cent::new(8_000),
                Rhythmus::Monatlich,
                date!(2026 - 01 - 01),
            )
        },
        HEUTE,
    )
    .unwrap();
    let abbuchung = |tag: time::Date, cent: i64| {
        buchen(&t.h, k, tag, cent, "Stromversorger Beispiel", None);
        vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    };
    abbuchung(date!(2026 - 09 - 01), -9_500);
    // Tarifwechsel zum 01.10.: vorher 95,00 €, geplant 80,00 €, Wechselkosten geplant 20,00 €.
    let neu = NeueMassnahme {
        name: "Stromtarif gewechselt".into(),
        vertrag_id: v,
        umgesetzt_am: date!(2026 - 10 - 01),
        vorher: Cent::new(9_500),
        geplant: Cent::new(8_000),
        wechselkosten_geplant: Cent::new(2_000),
        wechselkosten_ist: None,
        notiz: String::new(),
    };
    // In der Zukunft umgesetzt gibt es nicht.
    assert!(
        massnahmen::umgesetzt_speichern(
            &t.h,
            None,
            &NeueMassnahme {
                umgesetzt_am: date!(2026 - 12 - 01),
                ..neu.clone()
            },
            HEUTE
        )
        .unwrap_err()
        .to_string()
        .contains("Zukunft")
    );
    let id = massnahmen::umgesetzt_speichern(&t.h, None, &neu, HEUTE).unwrap();
    let laden = || massnahmen::umgesetzte_laden(&t.h, id).unwrap();

    // Noch keine Abbuchung seit der Umsetzung: geplant im Jahr steht da, sonst nichts.
    let w = massnahmen::wirkung(&t.h, &laden(), HEUTE).unwrap();
    assert_eq!(w.zahlungen, 0);
    // (95 − 80) × 12 − 20 = 160,00 €
    assert_eq!(w.geplant_im_jahr.betrag.text, "160,00 €");
    assert_eq!(summe(&w.geplant_im_jahr), 16_000);
    assert!(w.geplant.is_none() && w.realisiert.is_none() && w.prognosefehler.is_none());
    let zeile = &massnahmen::ansicht(&t.h, HEUTE).unwrap().umgesetzt[0];
    assert_eq!(zeile.status.text, "noch zu früh");
    assert!(zeile.satz.contains("keine Abbuchung"));

    // Eine Abbuchung: noch zu früh (Standard: ab 2) – ehrlich, ohne realisierte Zahl.
    abbuchung(date!(2026 - 10 - 01), -8_200);
    let w = massnahmen::wirkung(&t.h, &laden(), HEUTE).unwrap();
    assert_eq!((w.zahlungen, w.mindestens), (1, 2));
    assert_eq!(w.geplant.as_ref().unwrap().betrag.text, "−5,00 €");
    assert!(w.realisiert.is_none() && w.prognosefehler.is_none());
    let zeile = &massnahmen::ansicht(&t.h, HEUTE).unwrap().umgesetzt[0];
    assert!(
        zeile
            .satz
            .contains("ist 1 Abbuchung gebucht, gemessen wird ab 2 Abbuchungen")
    );

    // Zweite Abbuchung: jetzt wird gemessen. Die Abbuchung vom 01.09. zählt nicht (vor der Umsetzung).
    abbuchung(date!(2026 - 11 - 01), -8_200);
    let w = massnahmen::wirkung(&t.h, &laden(), HEUTE).unwrap();
    assert_eq!(w.zahlungen, 2);
    // Geplant: 2 × 15,00 − 20,00 = 10,00 €
    let geplant = w.geplant.as_ref().unwrap();
    assert_eq!(geplant.betrag.text, "10,00 €");
    assert_eq!(summe(geplant), 1_000);
    // Realisiert (vorläufig, Wechselkosten wie geplant): 2 × 13,00 − 20,00 = 6,00 €
    let realisiert = w.realisiert.as_ref().unwrap();
    assert!(w.vorlaeufig);
    assert_eq!(realisiert.betrag.text, "6,00 €");
    assert_eq!(summe(realisiert), 600);
    assert!(
        realisiert
            .untertitel
            .as_deref()
            .unwrap()
            .contains("vorläufig")
    );
    assert_eq!(
        realisiert.rechenweg[0].text,
        "01.10.2026: 95,00 € vorher − 82,00 € abgebucht"
    );

    // Tatsächliche Wechselkosten 25,00 €: realisiert 1,00 €, Prognosefehler −9,00 € = −4,00 − 5,00.
    massnahmen::umgesetzt_speichern(
        &t.h,
        Some(id),
        &NeueMassnahme {
            wechselkosten_ist: Some(Cent::new(2_500)),
            ..neu.clone()
        },
        HEUTE,
    )
    .unwrap();
    let w = massnahmen::wirkung(&t.h, &laden(), HEUTE).unwrap();
    assert!(!w.vorlaeufig);
    assert_eq!(w.realisiert.as_ref().unwrap().betrag.text, "1,00 €");
    let fehler = w.prognosefehler.as_ref().unwrap();
    assert_eq!(fehler.betrag.text, "−9,00 €");
    assert_eq!(fehler.rechenweg.len(), 2);
    assert_eq!(fehler.rechenweg[0].betrag.cent, -400);
    assert_eq!(fehler.rechenweg[1].betrag.cent, -500);
    assert_eq!(summe(fehler), -900);
    assert_eq!(
        fehler.untertitel.as_deref(),
        Some("weniger gespart als geplant")
    );
    // Geplant, realisiert und Fehler haben verschiedene Namen und stehen getrennt da.
    let zeile = &massnahmen::ansicht(&t.h, HEUTE).unwrap().umgesetzt[0];
    assert_eq!(zeile.status.text, "unter Plan");
    assert_eq!(
        zeile.satz,
        "Bis heute 1,00 € gespart, geplant waren 10,00 €. Prognosefehler: −9,00 €."
    );
    assert_eq!(zeile.unter, "Strom · seit 01.10.2026 · 2 Abbuchungen");

    // Erneutes Abgleichen ändert nichts: Dieselbe Buchung zählt nie doppelt.
    vertraege::alles_abgleichen(&t.h, HEUTE).unwrap();
    let nochmal = massnahmen::wirkung(&t.h, &laden(), HEUTE).unwrap();
    assert_eq!(nochmal.realisiert.unwrap().betrag.cent, 100);

    // Einstellung: erst ab drei Abbuchungen messen → wieder „noch zu früh“.
    einstellungen::setzen(&t.h, "massnahmen.wirkung_ab_zahlungen", "3").unwrap();
    let w = massnahmen::wirkung(&t.h, &laden(), HEUTE).unwrap();
    assert!(w.realisiert.is_none());
    massnahmen::umgesetzt_loeschen(&t.h, id).unwrap();
    assert!(
        massnahmen::ansicht(&t.h, HEUTE)
            .unwrap()
            .umgesetzt
            .is_empty()
    );
}

// ── Beispielhaushalt ────────────────────────────────────────────────────────────────────────

#[test]
fn beispielhaushalt_zeigt_vergleich_markt_und_wirkung() {
    let (_ordner, h) = beispielhaushalt();
    let sicht = vergleich::ansicht(&h, HEUTE).unwrap();
    // Hausrat und Haftpflicht mit zwei Angeboten, eines davon abgelaufen.
    let vs = sicht
        .versicherungen
        .iter()
        .find(|v| v.name == "Hausrat und Haftpflicht")
        .unwrap();
    assert_eq!(vs.spalten.len(), 3);
    assert_eq!(
        vs.spalten
            .iter()
            .filter(|s| s.status.text == "veraltet")
            .count(),
        1
    );
    let ersparnisse: Vec<&Kennzahl> = vs
        .spalten
        .iter()
        .filter_map(|s| s.ersparnis.as_ref())
        .collect();
    assert_eq!(ersparnisse.len(), 1);
    assert!(ersparnisse[0].betrag.cent > 0);
    assert_eq!(summe(ersparnisse[0]), ersparnisse[0].betrag.cent);
    // Die Kfz-Versicherung hat kein Angebot: „Angebot erforderlich“.
    let kfz = sicht
        .versicherungen
        .iter()
        .find(|v| v.name == "Kfz-Versicherung")
        .unwrap();
    assert!(kfz.satz.starts_with("Angebot erforderlich"));
    // Zwei Marktkonditionen für Kredite, beide gültig; der Autokredit wird mit beiden verglichen.
    // Dazu (Schritt 9 · K) neun Durchschnitte der Bundesbank – sie sind kein Angebot zum Umschulden.
    assert_eq!(sicht.markt.len(), 2 + 9);
    assert_eq!(
        sicht
            .markt
            .iter()
            .filter(|m| m.titel.starts_with("Deutsche Bundesbank"))
            .count(),
        9
    );
    assert_eq!(sicht.kredite.len(), 1);
    assert_eq!(sicht.kredite[0].name, "Autokredit");
    assert_eq!(sicht.kredite[0].zeilen.len(), 2);
    assert!(
        sicht.kredite[0].zeilen[0]
            .grenze
            .as_ref()
            .unwrap()
            .betrag
            .cent
            > 0
    );

    // Eine umgesetzte Maßnahme mit gemessener Wirkung.
    let m = massnahmen::ansicht(&h, HEUTE).unwrap();
    assert_eq!(m.umgesetzt.len(), 1);
    let w = &m.umgesetzt[0];
    assert!(
        w.realisiert.is_some() && w.prognosefehler.is_some(),
        "{}",
        w.satz
    );
    for k in [
        &w.geplant_im_jahr,
        w.geplant.as_ref().unwrap(),
        w.realisiert.as_ref().unwrap(),
        w.prognosefehler.as_ref().unwrap(),
    ] {
        assert_eq!(summe(k), k.betrag.cent, "{}", k.titel);
    }
    // Die Jahreszahlung der Kfz-Versicherung steht schon im Plan.
    assert!(
        m.im_plan
            .iter()
            .any(|s| s.starts_with("Kfz-Versicherung: 412,80 € am 15.12.2026"))
    );
    // Gemeinsam rechnen im Beispiel: Sondertilgung Autokredit und Jahreszahlung Hausrat.
    let wahl: Vec<MassnahmeEingabe> = m
        .moeglich
        .iter()
        .filter(|x| {
            x.kennung.starts_with("sondertilgung:")
                || x.titel == "Jahreszahlung Hausrat und Haftpflicht"
        })
        .map(|x| x.eingabe.clone())
        .collect();
    assert_eq!(wahl.len(), 2);
    let e = massnahmen::rechnen(&h, &wahl, HEUTE).unwrap();
    assert!(
        e.tiefster_satz
            .starts_with("Niedrigster Stand mit allen 2 Maßnahmen: ")
    );
    assert_eq!(summe(&e.tiefster), e.tiefster.betrag.cent);
}
