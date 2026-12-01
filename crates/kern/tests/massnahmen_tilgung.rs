//! Schritt 5 · U4: „Wirkung messen“ bei Sondertilgung, Ablösen und Umschulden. Die am Ende
//! wegfallenden Raten werden beziffert (Tilgungsplan vorher/nachher: kürzere Laufzeit, eingesparte
//! Zinsen, letzte Rate); realisiert ist eine Rate erst, wenn sie wirklich ausbleibt. Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{Test, buchen, giro, haushalt};
use kern::plan::Rhythmus;
use kern::rechnen::Kennzahl;
use kern::vertraege::massnahmen::{
    self, KreditMassnahme, NeueMassnahme, UmgesetztEingabe, WirkungArt,
};
use kern::vertraege::tilgung::{self, VarianteArt, Wuensche};
use kern::vertraege::{self, Art, NeuerVertrag, PlanWahl, zahlungen};
use kern::{Cent, datum};
use time::Duration;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn summe(k: &Kennzahl) -> i64 {
    k.rechenweg.iter().map(|z| z.betrag.cent).sum()
}

/// Kredit über 10.000,00 € zu 6 %, 300,00 € am Monatsende (erste Rate 31.01.2026).
fn kredit(t: &Test, konto: i64, name: &str) -> i64 {
    vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            anbieter: "Musterbank".into(),
            darlehen: Some(Cent::new(1_000_000)),
            zins: 6_000,
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                Art::Kredit,
                name,
                konto,
                Cent::new(30_000),
                Rhythmus::Monatlich,
                date!(2026 - 01 - 31),
            )
        },
        HEUTE,
    )
    .unwrap()
}

fn neu(vertrag_id: i64, umgesetzt_am: time::Date, name: &str) -> NeueMassnahme {
    NeueMassnahme {
        name: name.into(),
        vertrag_id,
        umgesetzt_am,
        vorher: Cent::NULL,
        geplant: Cent::NULL,
        wechselkosten_geplant: Cent::new(5_000),
        wechselkosten_ist: None,
        notiz: String::new(),
    }
}

fn kredit_art(art: WirkungArt) -> KreditMassnahme {
    KreditMassnahme {
        art,
        sondertilgung: None,
        zins_neu: None,
        folge_vertrag_id: None,
    }
}

/// Dieselbe Rechnung wie die Varianten am Vertrag: Zinsersparnis, Zahl der Raten, letzte Rate.
fn wie_die_variante(
    t: &Test,
    vertrag: i64,
    umgesetzt_am: time::Date,
    k: &KreditMassnahme,
    variante: VarianteArt,
) -> massnahmen::TilgungVergleich {
    let d = vertraege::laden(&t.h, vertrag)
        .unwrap()
        .darlehen_angaben()
        .unwrap();
    let vg = massnahmen::tilgung_vergleichen(&d, k, umgesetzt_am).unwrap();
    let w = Wuensche {
        sondertilgung: k.sondertilgung,
        kosten: Some(Cent::NULL),
        neuer_zins: k.zins_neu,
    };
    let v = tilgung::varianten(&d, umgesetzt_am, &w).unwrap().unwrap();
    assert_eq!(v.stichtag, vg.stichtag);
    assert_eq!(v.restschuld, vg.restschuld);
    let weiter = &v.liste[0];
    assert_eq!(weiter.raten, vg.vorher.len());
    assert_eq!(weiter.zinsen, vg.zinsen_vorher);
    let x = v.liste.iter().find(|x| x.art == variante).unwrap();
    assert_eq!(x.raten, vg.nachher.len());
    assert_eq!(x.zinsen, vg.zinsen_nachher);
    assert_eq!(x.zinsersparnis, vg.zinsen_vorher - vg.zinsen_nachher);
    assert_eq!(x.letzte_rate, Some(vg.letzte_nachher()));
    vg
}

#[test]
fn sondertilgung_beziffert_wegfallende_raten_und_ist_erst_realisiert_wenn_sie_ausbleiben() {
    let t = haushalt();
    let konto = giro(&t.h, "Giro", 500_000);
    let v = kredit(&t, konto, "Autokredit");
    // Sondertilgung am 15.11.2026: Sie wirkt mit der Rate am 30.11.2026 (Monatsende im November).
    let k = KreditMassnahme {
        sondertilgung: Some(Cent::new(200_000)),
        ..kredit_art(WirkungArt::Sondertilgung)
    };
    let vg = wie_die_variante(&t, v, date!(2026 - 11 - 15), &k, VarianteArt::Sondertilgen);
    assert_eq!(vg.stichtag, date!(2026 - 11 - 30));
    assert_eq!(vg.einmalig, Cent::new(200_000));
    // Monatswechsel: Die Raten bleiben am Monatsende (28.02., 31.03. …).
    assert!(
        vg.vorher
            .iter()
            .any(|(tag, _)| *tag == date!(2027 - 02 - 28))
    );
    assert!(vg.monate_kuerzer() > 0);

    let id = massnahmen::umgesetzt_speichern_mit(
        &t.h,
        None,
        &neu(v, date!(2026 - 11 - 15), "Sondertilgung Autokredit"),
        Some(&k),
        HEUTE,
    )
    .unwrap();
    let m = massnahmen::umgesetzte_laden(&t.h, id).unwrap();
    // Festgehalten: Plan vorher/nachher, Rate je Termin aus dem Vertrag.
    assert_eq!(m.vergleich.as_ref(), Some(&vg));
    assert_eq!(m.angaben.vorher, Cent::new(30_000));
    assert_eq!(m.angaben.geplant, Cent::new(30_000));

    // Heute: alles nur geplant.
    let w = massnahmen::wirkung(&t.h, &m, HEUTE).unwrap();
    let tw = w.tilgung.as_ref().unwrap();
    let zinsen = vg.zinsen_vorher - vg.zinsen_nachher;
    assert_eq!(w.geplant_im_jahr.betrag.cent, zinsen.als_cent() - 5_000);
    assert_eq!(summe(&w.geplant_im_jahr), w.geplant_im_jahr.betrag.cent);
    assert!(
        w.geplant_im_jahr
            .titel
            .ends_with("eingesparte Zinsen gesamt")
    );
    // Wegfallende Raten = Sondertilgung zurück + eingesparte Zinsen.
    assert_eq!(tw.raten.betrag.cent, 200_000 + zinsen.als_cent());
    assert_eq!(summe(&tw.raten), tw.raten.betrag.cent);
    assert_eq!(tw.monate_kuerzer, vg.monate_kuerzer());
    assert_eq!(
        tw.laufzeit,
        format!(
            "Letzte Rate am {} statt am {}: {} Monate kürzer ({} statt {} Raten nach dem 30.11.2026).",
            datum::anzeigen(vg.letzte_nachher()),
            datum::anzeigen(vg.letzte_vorher()),
            vg.monate_kuerzer(),
            vg.nachher.len(),
            vg.vorher.len()
        )
    );
    assert!(w.geplant.is_none() && w.realisiert.is_none());
    let zeile = &massnahmen::ansicht(&t.h, HEUTE).unwrap().umgesetzt[0];
    assert_eq!(zeile.status.text, "geplant");
    assert_eq!(zeile.geplant_text, "gesamt");
    assert!(
        zeile.satz.contains("wenn die erste wegfallende Rate am"),
        "{}",
        zeile.satz
    );
    assert!(
        zeile
            .unter
            .contains("Sondertilgung 2.000,00 € · zur Rate am 30.11.2026")
    );

    // Die erste „wegfallende“ ist die kleinere letzte Rate, danach fallen sie ganz weg.
    let entfallend = vg.entfallend();
    let (e1, v1, n1) = entfallend[0];
    let (e2, v2, n2) = entfallend[1];
    assert_eq!(e1, vg.letzte_nachher());
    assert!(n1 > Cent::NULL && n1 < v1);
    assert_eq!(n2, Cent::NULL);

    // Fünf Tage nach der letzten Rate: noch nicht geklärt (Nachsicht 10 Tage).
    let tag = e1 + Duration::days(5);
    let w = massnahmen::wirkung(&t.h, &m, tag).unwrap();
    assert!(w.realisiert.is_none());
    assert_eq!(
        w.tilgung.as_ref().unwrap().offen_bis,
        Some(e1 + Duration::days(10))
    );

    // Die kleinere letzte Rate wird abgebucht; Kontoauszüge reichen bis 12 Tage nach e2.
    let rate = buchen(&t.h, konto, e1, -n1.als_cent(), "Musterbank", None);
    zahlungen::zuordnen(&t.h, v, rate, e1).unwrap();
    // Stichtag inklusive: Auszüge genau bis e2 + 10 Tage genügen.
    buchen(
        &t.h,
        konto,
        e2 + Duration::days(10),
        -500,
        "Bäckerei Beispiel",
        None,
    );
    let tag = e2 + Duration::days(11);
    let w = massnahmen::wirkung(&t.h, &m, tag).unwrap();
    assert_eq!(w.zahlungen, 2);
    let geplant = w.geplant.as_ref().unwrap();
    let realisiert = w.realisiert.as_ref().unwrap();
    // Geplant bis heute: (300 − kleinere Rate) + 300 − 50 Wechselkosten.
    let erwartet = (v1 - n1 + v2 - n2).als_cent() - 5_000;
    assert_eq!(geplant.betrag.cent, erwartet);
    assert_eq!(summe(geplant), erwartet);
    assert_eq!(realisiert.betrag.cent, erwartet);
    assert_eq!(summe(realisiert), erwartet);
    assert!(w.vorlaeufig);
    assert_eq!(
        realisiert.rechenweg[1].text,
        format!("{}: Rate von 300,00 € ausgeblieben", datum::anzeigen(e2))
    );
    assert_eq!(w.prognosefehler.as_ref().unwrap().betrag.cent, 0);

    // Ohne Auszüge bis e2 + 10 Tage wäre e2 noch offen: Stichtag einen Tag früher.
    let w = massnahmen::wirkung(&t.h, &m, e2 + Duration::days(10)).unwrap();
    assert_eq!(w.zahlungen, 1);

    // Tatsächliche Wechselkosten 60,00 €: 10,00 € unter Plan.
    massnahmen::umgesetzt_speichern_mit(
        &t.h,
        Some(id),
        &NeueMassnahme {
            wechselkosten_ist: Some(Cent::new(6_000)),
            ..neu(v, date!(2026 - 11 - 15), "Sondertilgung Autokredit")
        },
        Some(&k),
        HEUTE,
    )
    .unwrap();
    let m = massnahmen::umgesetzte_laden(&t.h, id).unwrap();
    let w = massnahmen::wirkung(&t.h, &m, tag).unwrap();
    assert!(!w.vorlaeufig);
    assert_eq!(w.prognosefehler.as_ref().unwrap().betrag.cent, -1_000);

    // Wird eine wegfallende Rate doch abgebucht, ist sie nicht gespart.
    let (e3, v3, _) = entfallend[2];
    let falsch = buchen(&t.h, konto, e3, -v3.als_cent(), "Musterbank", None);
    zahlungen::zuordnen(&t.h, v, falsch, e3).unwrap();
    let w = massnahmen::wirkung(&t.h, &m, e3 + Duration::days(1)).unwrap();
    assert_eq!(w.zahlungen, 3);
    assert_eq!(
        w.prognosefehler.as_ref().unwrap().betrag.cent,
        -1_000 - 30_000
    );
}

#[test]
fn abloesen_zum_stichtag_inklusive_und_ueber_den_monatswechsel() {
    let t = haushalt();
    let konto = giro(&t.h, "Giro", 500_000);
    let v = kredit(&t, konto, "Ratenkredit");
    let k = kredit_art(WirkungArt::Abloesen);
    // Genau am Tag einer Rate umgesetzt: Diese Rate ist der Stichtag (inklusive).
    let vg = wie_die_variante(&t, v, date!(2027 - 02 - 28), &k, VarianteArt::Abloesen);
    assert_eq!(vg.stichtag, date!(2027 - 02 - 28));
    // Einen Tag danach (01.03.): die Rate am Monatsende im März.
    let vg = wie_die_variante(&t, v, date!(2027 - 03 - 01), &k, VarianteArt::Abloesen);
    assert_eq!(vg.stichtag, date!(2027 - 03 - 31));
    assert!(vg.nachher.is_empty());
    assert_eq!(vg.einmalig, vg.restschuld);
    assert_eq!(vg.entfallend().len(), vg.vorher.len());

    let heute = date!(2027 - 03 - 31);
    let id = massnahmen::umgesetzt_speichern_mit(
        &t.h,
        None,
        &neu(v, date!(2027 - 03 - 01), "Ratenkredit abgelöst"),
        Some(&k),
        heute,
    )
    .unwrap();
    let m = massnahmen::umgesetzte_laden(&t.h, id).unwrap();
    assert_eq!(m.angaben.geplant, Cent::NULL);
    let w = massnahmen::wirkung(&t.h, &m, heute).unwrap();
    let tw = w.tilgung.unwrap();
    assert_eq!(
        tw.laufzeit,
        format!(
            "Nach dem 31.03.2027 keine Rate mehr: {} Raten entfallen, die letzte wäre am {} gewesen ({} Monate früher fertig).",
            vg.vorher.len(),
            datum::anzeigen(vg.letzte_vorher()),
            vg.monate_kuerzer()
        )
    );
    assert_eq!(
        tw.raten.betrag.cent,
        (vg.restschuld + vg.zinsen_vorher).als_cent()
    );
    // Die erste Rate danach (30.04.2027) bleibt aus, Auszüge bis 10.05.2027: realisiert 300,00 €.
    buchen(
        &t.h,
        konto,
        date!(2027 - 05 - 10),
        -500,
        "Bäckerei Beispiel",
        None,
    );
    let w = massnahmen::wirkung(&t.h, &m, date!(2027 - 05 - 11)).unwrap();
    assert_eq!(w.zahlungen, 1);
    assert_eq!(w.realisiert.unwrap().betrag.cent, 30_000 - 5_000);
}

#[test]
fn umschulden_mit_neuem_kredit_und_formular() {
    let t = haushalt();
    let konto = giro(&t.h, "Giro", 500_000);
    let alt = kredit(&t, konto, "Alter Kredit");
    let folge = kredit(&t, konto, "Neuer Kredit");
    let k = KreditMassnahme {
        zins_neu: Some(3_000),
        folge_vertrag_id: Some(folge),
        ..kredit_art(WirkungArt::Umschulden)
    };
    let vg = wie_die_variante(&t, alt, date!(2026 - 11 - 01), &k, VarianteArt::Umschulden);
    assert_eq!(vg.einmalig, Cent::NULL);
    assert!(vg.monate_kuerzer() > 0);

    // Über das Formular (Texte wie in der Oberfläche).
    let ansicht = massnahmen::ansicht(&t.h, HEUTE).unwrap();
    assert!(ansicht.kredite.iter().any(|w| w.name == "Alter Kredit"));
    assert_eq!(ansicht.arten.len(), 4);
    assert_eq!(ansicht.neu_umgesetzt.art, "wechsel");
    let e = UmgesetztEingabe {
        name: "Umgeschuldet".into(),
        vertrag_id: Some(alt),
        umgesetzt_am: "01.11.2026".into(),
        art: "umschulden".into(),
        zins: "3,00".into(),
        folge_vertrag_id: Some(folge),
        wechselkosten_geplant: "50,00".into(),
        ..ansicht.neu_umgesetzt.clone()
    };
    let id = massnahmen::umgesetzt_eingabe_speichern(&t.h, &e, HEUTE).unwrap();
    let zeile = massnahmen::ansicht(&t.h, HEUTE)
        .unwrap()
        .umgesetzt
        .into_iter()
        .find(|z| z.id == id)
        .unwrap();
    assert_eq!(zeile.eingabe.art, "umschulden");
    assert_eq!(zeile.eingabe.zins, "3,00");
    assert_eq!(zeile.eingabe.folge_vertrag_id, Some(folge));
    assert!(
        zeile.unter.contains("umgeschuldet zu 3,00 %"),
        "{}",
        zeile.unter
    );
    assert!(
        zeile.unter.ends_with("neuer Kredit: Neuer Kredit"),
        "{}",
        zeile.unter
    );
    let tw = zeile.tilgung.unwrap();
    assert_eq!(
        tw.raten.betrag.cent,
        (vg.zinsen_vorher - vg.zinsen_nachher).als_cent()
    );

    // Fehler werden erklärt.
    let fehler = |e: UmgesetztEingabe| {
        massnahmen::umgesetzt_eingabe_speichern(&t.h, &e, HEUTE)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        fehler(UmgesetztEingabe {
            zins: String::new(),
            ..e.clone()
        }),
        "Zum Umschulden fehlt der neue Sollzins."
    );
    assert_eq!(
        fehler(UmgesetztEingabe {
            folge_vertrag_id: Some(alt),
            ..e.clone()
        }),
        "Der neue Kredit muss ein anderer Vertrag sein als der alte."
    );
    assert_eq!(
        fehler(UmgesetztEingabe {
            art: "sondertilgung".into(),
            ..e.clone()
        }),
        "Bitte den Betrag der Sondertilgung eingeben."
    );
    // Ein Vertrag ohne Tilgungsplan lässt sich so nicht messen.
    let abo = vertraege::anlegen(
        &t.h,
        &NeuerVertrag {
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                Art::Abo,
                "Zeitung",
                konto,
                Cent::new(2_000),
                Rhythmus::Monatlich,
                date!(2026 - 01 - 01),
            )
        },
        HEUTE,
    )
    .unwrap();
    assert!(
        fehler(UmgesetztEingabe {
            vertrag_id: Some(abo),
            ..e.clone()
        })
        .contains("keinen Tilgungsplan")
    );
    // Nach der letzten Rate fällt nichts mehr weg.
    let spaet = date!(2029 - 12 - 31);
    assert!(
        massnahmen::umgesetzt_speichern_mit(
            &t.h,
            None,
            &neu(alt, spaet, "Zu spät"),
            Some(&kredit_art(WirkungArt::Abloesen)),
            spaet,
        )
        .unwrap_err()
        .to_string()
        .contains("keine Rate mehr aus")
    );
}

#[test]
fn wechsel_bleibt_wie_bisher() {
    let t = haushalt();
    let konto = giro(&t.h, "Giro", 500_000);
    let v = kredit(&t, konto, "Kredit");
    // Ohne Kreditangaben: ein Wechsel mit Zahlung vorher/geplant wie in Schritt 4.
    let id = massnahmen::umgesetzt_speichern(
        &t.h,
        None,
        &NeueMassnahme {
            vorher: Cent::new(30_000),
            geplant: Cent::new(28_000),
            ..neu(v, date!(2026 - 10 - 01), "Rate gesenkt")
        },
        HEUTE,
    )
    .unwrap();
    let m = massnahmen::umgesetzte_laden(&t.h, id).unwrap();
    assert!(m.kredit.is_none() && m.vergleich.is_none());
    let w = massnahmen::wirkung(&t.h, &m, HEUTE).unwrap();
    assert!(w.tilgung.is_none());
    assert_eq!(w.geplant_im_jahr.betrag.cent, 2_000 * 12 - 5_000);
    let zeile = &massnahmen::ansicht(&t.h, HEUTE).unwrap().umgesetzt[0];
    assert_eq!(zeile.geplant_text, "im ersten Jahr");
    assert_eq!(zeile.eingabe.art, "wechsel");
}
