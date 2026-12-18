//! Schritt 10 · B2a: Budget ändern – Vorschau → Setzen → Rückgängig. Beispielhaushalt (erfunden).
//!
//! Randfälle: Die Vorschau speichert nichts; Setzen gilt ab dem laufenden Monat (der Vormonat
//! bleibt); Rückgängig stellt auch eine frühere Betragsänderung und eine Ausnahme des Monats
//! wieder her; nach einer weiteren Änderung wird nichts zurückgenommen; ein neues Budget
//! verschwindet beim Zurücknehmen wieder.

use kern::datum::Tag;
use kern::plan::budget::{self, Balken, BudgetZiel};
use kern::plan::kalender::Monat;
use kern::plan::{self, blatt};
use kern::{Cent, Haushalt, beispiel};
use time::macros::date;

const HEUTE: Tag = beispiel::HEUTE;

fn haushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    (ordner, h)
}

fn budget_zeile(h: &Haushalt, monat: Monat, heute: Tag, name: &str) -> blatt::Blattzeile {
    blatt::monatsblatt(h, monat, heute)
        .unwrap()
        .gruppen
        .into_iter()
        .find(|g| g.kennung == "budget")
        .unwrap()
        .zeilen
        .into_iter()
        .find(|z| z.name == name)
        .unwrap_or_else(|| panic!("Budget {name} fehlt"))
}

fn erstes_budget(h: &Haushalt) -> blatt::Blattzeile {
    blatt::monatsblatt(h, Monat::von(HEUTE), HEUTE)
        .unwrap()
        .gruppen
        .into_iter()
        .find(|g| g.kennung == "budget")
        .unwrap()
        .zeilen
        .remove(0)
}

fn ziel(posten: i64) -> BudgetZiel {
    BudgetZiel {
        posten_id: Some(posten),
        kategorie_id: None,
    }
}

#[test]
fn vorschau_zeigt_die_wirkung_und_speichert_nichts() {
    let (_o, h) = haushalt();
    let monat = Monat::von(HEUTE);
    let z = erstes_budget(&h);
    let vorher = blatt::monatsblatt(&h, monat, HEUTE).unwrap();

    // Ohne Betrag: der gespeicherte Stand.
    let v = budget::vorschau(&h, HEUTE, &ziel(z.posten_id), None).unwrap();
    assert!(v.unveraendert);
    assert!(!v.neu);
    assert_eq!(v.betrag.cent, z.plan.cent);
    assert_eq!(v.bisher.as_ref().unwrap().cent, z.plan.cent);
    assert_eq!(v.uebrig.betrag, vorher.plan_kennzahl.betrag);
    assert_eq!(v.frei.schluessel, format!("{}:offen", z.schluessel));
    assert_eq!(
        v.frei.betrag.cent,
        z.offen.as_ref().map_or(0, |o| o.cent),
        "wie „offen“ im Monatsblatt"
    );
    assert!(v.regler.max >= 2 * z.plan.cent && v.regler.max % v.regler.schritt == 0);

    // 100 € mehr Budget: 100 € mehr frei, 100 € weniger „Übrig laut Plan“.
    let mehr = z.plan.cent + 10_000;
    let w = budget::vorschau(&h, HEUTE, &ziel(z.posten_id), Some(mehr)).unwrap();
    assert!(!w.unveraendert);
    assert_eq!(w.betrag.cent, mehr);
    assert_eq!(
        w.uebrig.betrag.cent,
        vorher.plan_kennzahl.betrag.cent - 10_000
    );
    assert_eq!(w.uebrig_bisher, vorher.plan_kennzahl.betrag);
    // Andere Zahl als gespeichert → eigener Name (dieselbe Seite zeigt beide).
    assert_eq!(
        w.uebrig.schluessel,
        format!("{}|vorschau={mehr}", vorher.plan_kennzahl.schluessel)
    );
    assert_eq!(
        w.betrag_schluessel,
        format!("{}:plan|vorschau={mehr}", z.schluessel)
    );
    assert_eq!(v.betrag_schluessel, format!("{}:plan", z.schluessel));
    assert_eq!(v.uebrig.schluessel, vorher.plan_kennzahl.schluessel);
    assert_eq!(w.verbraucht_schluessel, format!("{}:ist", z.schluessel));
    assert_eq!(
        w.regler.max, v.regler.max,
        "die Skala bleibt beim Ziehen stehen"
    );
    assert!(w.balken.budget > v.balken.budget);
    assert_eq!(w.balken.verbraucht, v.balken.verbraucht);
    assert!(
        w.wirkung
            .iter()
            .any(|s| s.starts_with("Übrig laut Plan:") && s.contains("statt"))
    );

    // Unter das schon Ausgegebene gezogen: frei wird 0, nie negativ.
    let ist = z.ist.as_ref().unwrap().cent;
    assert!(ist > 1_000);
    let knapp = budget::vorschau(&h, HEUTE, &ziel(z.posten_id), Some(1_000)).unwrap();
    assert_eq!(knapp.frei.betrag.cent, 0);
    assert!(knapp.balken.ueber);
    assert_eq!(knapp.zustand, "achtung");
    assert!(knapp.wirkung[0].contains("über diesem Budget"));

    // Nichts gespeichert.
    let nachher = blatt::monatsblatt(&h, monat, HEUTE).unwrap();
    assert_eq!(
        serde_json::to_string(&vorher).unwrap(),
        serde_json::to_string(&nachher).unwrap()
    );
    // Ungültige Beträge.
    assert!(budget::vorschau(&h, HEUTE, &ziel(z.posten_id), Some(-1)).is_err());
    assert!(budget::vorschau(&h, HEUTE, &ziel(z.posten_id), Some(99_999_999)).is_err());
    assert!(budget::vorschau(&h, HEUTE, &BudgetZiel::default(), None).is_err());
}

#[test]
fn setzen_gilt_ab_dem_laufenden_monat_und_laesst_sich_zuruecknehmen() {
    let (_o, h) = haushalt();
    let monat = Monat::von(HEUTE);
    let z = erstes_budget(&h);
    let alt = z.plan.cent;
    let vorher = serde_json::to_string(&blatt::monatsblatt(&h, monat, HEUTE).unwrap()).unwrap();

    let g = budget::setzen(&h, HEUTE, &ziel(z.posten_id), alt + 5_000).unwrap();
    assert!(
        g.meldung
            .contains(&Cent::new(alt + 5_000).anzeigen_budget()),
        "{}",
        g.meldung
    );
    assert!(g.meldung.contains("statt"));
    assert_eq!(
        budget_zeile(&h, monat, HEUTE, &z.name).plan.cent,
        alt + 5_000
    );
    // Der Vormonat bleibt, der Folgemonat hat den neuen Betrag (dauerhaft).
    assert_eq!(
        budget_zeile(&h, monat.plus(-1), HEUTE, &z.name).plan.cent,
        alt
    );
    assert_eq!(
        budget_zeile(&h, monat.plus(1), HEUTE, &z.name).plan.cent,
        alt + 5_000
    );
    // Derselbe Betrag noch einmal: nichts zu tun.
    assert!(budget::setzen(&h, HEUTE, &ziel(z.posten_id), alt + 5_000).is_err());

    let m = budget::zuruecknehmen(&h, g.vorgang).unwrap();
    assert!(m.contains(&Cent::new(alt).anzeigen_budget()), "{m}");
    assert_eq!(
        serde_json::to_string(&blatt::monatsblatt(&h, monat, HEUTE).unwrap()).unwrap(),
        vorher
    );
    assert_eq!(
        budget_zeile(&h, monat.plus(1), HEUTE, &z.name).plan.cent,
        alt
    );
    // Zweimal zurücknehmen geht nicht; einen unbekannten Vorgang gibt es nicht.
    assert!(budget::zuruecknehmen(&h, g.vorgang).is_err());
    assert!(budget::zuruecknehmen(&h, 9_999).is_err());
}

#[test]
fn zuruecknehmen_stellt_fruehere_aenderung_und_ausnahme_wieder_her() {
    let (_o, h) = haushalt();
    let monat = Monat::von(HEUTE);
    let z = erstes_budget(&h);
    // Vorher: dauerhaft ab diesem Monat 300 €, dazu eine Ausnahme nur für diesen Monat 350 €.
    plan::betrag_aendern_ab(&h, z.posten_id, monat.erster(), Cent::new(30_000)).unwrap();
    plan::betrag_nur_im_monat(&h, z.posten_id, monat, Cent::new(35_000)).unwrap();
    assert_eq!(budget_zeile(&h, monat, HEUTE, &z.name).plan.cent, 35_000);
    assert_eq!(
        budget_zeile(&h, monat.plus(1), HEUTE, &z.name).plan.cent,
        30_000
    );

    let g = budget::setzen(&h, HEUTE, &ziel(z.posten_id), 40_000).unwrap();
    assert_eq!(budget_zeile(&h, monat, HEUTE, &z.name).plan.cent, 40_000);
    assert_eq!(
        budget_zeile(&h, monat.plus(1), HEUTE, &z.name).plan.cent,
        40_000
    );
    budget::zuruecknehmen(&h, g.vorgang).unwrap();
    assert_eq!(budget_zeile(&h, monat, HEUTE, &z.name).plan.cent, 35_000);
    assert!(budget_zeile(&h, monat, HEUTE, &z.name).ausnahme);
    assert_eq!(
        budget_zeile(&h, monat.plus(1), HEUTE, &z.name).plan.cent,
        30_000
    );

    // Seither noch einmal geändert: Rückgängig lässt es, wie es ist.
    let g = budget::setzen(&h, HEUTE, &ziel(z.posten_id), 42_000).unwrap();
    blatt::betrag_aendern(&h, z.posten_id, monat, "500", true).unwrap();
    let fehler = budget::zuruecknehmen(&h, g.vorgang)
        .unwrap_err()
        .to_string();
    assert!(
        fehler.contains("inzwischen noch einmal geändert"),
        "{fehler}"
    );
    assert_eq!(budget_zeile(&h, monat, HEUTE, &z.name).plan.cent, 50_000);
}

#[test]
fn neues_budget_fuer_eine_kategorie_anlegen_und_zuruecknehmen() {
    let (_o, h) = haushalt();
    let monat = Monat::von(HEUTE);
    // Eine Kategorie mit Ausgaben, aber ohne Budget.
    let mit_budget: Vec<i64> = plan::alle_posten(&h)
        .unwrap()
        .iter()
        .filter(|p| p.art == plan::Art::Budget)
        .filter_map(|p| p.kategorie_id)
        .collect();
    let kategorie = kern::kategorien::id_von(&h, "mobilitaet.tanken").unwrap();
    let name = "Tanken".to_string();
    assert!(!mit_budget.contains(&kategorie));
    let ziel = BudgetZiel {
        posten_id: None,
        kategorie_id: Some(kategorie),
    };
    let anzahl = plan::alle_posten(&h).unwrap().len();

    // Vorschau ohne Betrag: Vorschlag aus dem bisher Ausgegebenen, auf 10 € aufgerundet.
    let v = budget::vorschau(&h, HEUTE, &ziel, None).unwrap();
    assert!(v.neu);
    assert_eq!(v.name, name);
    assert!(!v.konto.is_empty());
    assert!(v.bisher.is_none());
    assert!(v.verbraucht.cent > 0);
    assert_eq!(v.betrag.cent % 1_000, 0);
    assert!(v.betrag.cent >= v.verbraucht.cent && v.betrag.cent < v.verbraucht.cent + 1_000);
    assert_eq!(v.ziel.posten_id, None);
    assert_eq!(
        plan::alle_posten(&h).unwrap().len(),
        anzahl,
        "die Vorschau legt nichts an"
    );

    let g = budget::setzen(&h, HEUTE, &ziel, v.betrag.cent).unwrap();
    assert!(g.meldung.contains("angelegt"), "{}", g.meldung);
    assert_eq!(
        budget_zeile(&h, monat, HEUTE, &name).plan.cent,
        v.betrag.cent
    );
    // Jetzt findet dasselbe Ziel das vorhandene Budget.
    let w = budget::vorschau(&h, HEUTE, &ziel, None).unwrap();
    assert!(!w.neu && w.unveraendert);
    assert_eq!(w.ziel.posten_id, Some(g.posten_id));
    let m = budget::zuruecknehmen(&h, g.vorgang).unwrap();
    assert!(m.contains("gibt es nicht mehr"), "{m}");
    assert_eq!(plan::alle_posten(&h).unwrap().len(), anzahl);
}

#[test]
fn balken_aus_fertigen_werten() {
    let c = Cent::new;
    // 268 € von 450 €, hochgerechnet 520 €: die Hochrechnung bestimmt das Ende der Skala.
    let b = Balken::neu(c(45_000), c(26_800), Some(c(52_000)), None);
    assert_eq!(
        (b.verbraucht, b.hochgerechnet, b.budget),
        (515, Some(1000), 865)
    );
    assert!(!b.ueber && b.hochrechnung_ueber);
    assert_eq!(
        b.text,
        "268,00 € von 450 € verbraucht, bei diesem Tempo etwa 520 €"
    );
    // Überschritten, ohne Hochrechnung; nichts ausgegeben; Budget 0.
    let b = Balken::neu(c(10_000), c(12_500), None, None);
    assert_eq!(
        (b.verbraucht, b.hochgerechnet, b.budget, b.ueber),
        (1000, None, 800, true)
    );
    let b = Balken::neu(c(10_000), c(0), None, None);
    assert_eq!((b.verbraucht, b.budget), (0, 1000));
    let b = Balken::neu(c(0), c(0), None, None);
    assert_eq!((b.verbraucht, b.budget), (0, 0));
    // Feste Skala (Vorschau beim Ziehen).
    let b = Balken::neu(c(30_000), c(15_000), None, Some(60_000));
    assert_eq!((b.verbraucht, b.budget, b.skala), (250, 500, 60_000));
}

#[test]
fn hochrechnung_mitten_im_monat_folgt_dem_betrag_der_vorschau() {
    let (_o, h) = haushalt();
    let mitte = date!(2026 - 11 - 16);
    let blatt = blatt::monatsblatt(&h, Monat::von(mitte), mitte).unwrap();
    let Some(z) = blatt
        .gruppen
        .iter()
        .find(|g| g.kennung == "budget")
        .unwrap()
        .zeilen
        .iter()
        .find(|z| z.hochrechnung.is_some())
    else {
        panic!("kein Budget mit Hochrechnung am 16.11.");
    };
    let hoch = z.hochrechnung.as_ref().unwrap().kennzahl.betrag.cent;
    assert!(z.balken.as_ref().unwrap().hochgerechnet.is_some());
    // Budget knapp unter der Hochrechnung → Hinweis „über dem Budget“ je nach Schwelle; Text nennt das neue Budget.
    let v = budget::vorschau(&h, mitte, &ziel(z.posten_id), Some(hoch / 2 / 100 * 100)).unwrap();
    let text = v.hochrechnung.as_ref().unwrap();
    assert!(text.ends_with(&format!("von {}", v.betrag.text)), "{text}");
    assert!(
        v.hochrechnung_hinweis
            .as_ref()
            .unwrap()
            .contains("über dem Budget")
    );
    assert!(v.balken.hochrechnung_ueber);
    assert!(v.wirkung.iter().any(|s| s.starts_with("Bei diesem Tempo")));
}

/// Die Vorschau nimmt einen kürzeren Weg als das Speichern (ohne Protokoll und Abgleich). Beide
/// müssen dasselbe zeigen – für ein vorhandenes Budget (auch mit Ausnahme im Monat) und ein neues.
#[test]
fn vorschau_zeigt_genau_das_was_nach_dem_setzen_gilt() {
    let (_o, h) = haushalt();
    let mitte = date!(2026 - 11 - 16);
    let monat = Monat::von(mitte);
    let z = erstes_budget(&h);
    plan::betrag_nur_im_monat(&h, z.posten_id, monat, Cent::new(70_000)).unwrap();
    let tanken = kern::kategorien::id_von(&h, "mobilitaet.tanken").unwrap();
    for (ziel, cent) in [
        (ziel(z.posten_id), 91_000),
        (
            BudgetZiel {
                posten_id: None,
                kategorie_id: Some(tanken),
            },
            20_000,
        ),
    ] {
        let v = budget::vorschau(&h, mitte, &ziel, Some(cent)).unwrap();
        let g = budget::setzen(&h, mitte, &ziel, cent).unwrap();
        let blatt = blatt::monatsblatt(&h, monat, mitte).unwrap();
        let zeile = blatt
            .gruppen
            .iter()
            .flat_map(|g| g.zeilen.iter())
            .find(|x| x.posten_id == g.posten_id)
            .unwrap();
        assert_eq!(zeile.plan, v.betrag_im_blatt);
        assert_eq!(zeile.stand, v.stand);
        assert_eq!(zeile.zustand, v.zustand);
        assert_eq!(zeile.ist.as_ref().map_or(0, |i| i.cent), v.verbraucht.cent);
        assert_eq!(
            zeile.offen.as_ref().map_or(0, |o| o.cent),
            v.frei.betrag.cent
        );
        assert_eq!(
            zeile.hochrechnung.as_ref().map(|x| x.text.clone()),
            v.hochrechnung
        );
        assert_eq!(blatt.plan_kennzahl.betrag, v.uebrig.betrag);
        assert_eq!(blatt.plan_kennzahl.rechenweg, v.uebrig.rechenweg);
        // Der Balken der Zeile zeigt dieselben Werte (die Vorschau hat nur eine feste Skala).
        let b = zeile.balken.as_ref().unwrap();
        assert_eq!(
            (b.ueber, b.hochrechnung_ueber, &b.text),
            (v.balken.ueber, v.balken.hochrechnung_ueber, &v.balken.text)
        );
    }
}

/// Review 6: Ein Budget für einen Unterbereich, dessen Bereich schon ein Budget hat, zählt
/// dieselben Buchungen noch einmal – die Vorschau muss das sagen (in beide Richtungen).
#[test]
fn vorschau_nennt_ein_budget_das_dieselben_ausgaben_schon_zaehlt() {
    let (_o, h) = haushalt();
    let kategorie = |kennung: &str| {
        kern::kategorien::alle(&h)
            .unwrap()
            .into_iter()
            .find(|k| k.kennung.as_deref() == Some(kennung))
            .unwrap()
            .id
    };
    let unter = BudgetZiel {
        posten_id: None,
        kategorie_id: Some(kategorie("lebensmittel.supermarkt")),
    };
    let v = budget::vorschau(&h, HEUTE, &unter, Some(30_000)).unwrap();
    assert!(v.neu);
    let satz = v
        .wirkung
        .iter()
        .find(|s| s.contains("zählt diese Ausgaben schon mit"))
        .unwrap_or_else(|| panic!("Hinweis auf das Budget des Bereichs fehlt: {:?}", v.wirkung));
    assert!(satz.contains("„Lebensmittel“ (850 €)"), "{satz}");

    // Ein Bereich ohne anderes Budget: kein solcher Satz.
    let frei = BudgetZiel {
        posten_id: None,
        kategorie_id: Some(kategorie("mobilitaet")),
    };
    let v = budget::vorschau(&h, HEUTE, &frei, Some(15_000)).unwrap();
    assert!(
        !v.wirkung.iter().any(|s| s.contains("schon mit")),
        "{:?}",
        v.wirkung
    );

    // Umgekehrt: Gibt es das Budget des Unterbereichs, nennt es die Vorschau des Bereichs.
    budget::setzen(&h, HEUTE, &unter, 30_000).unwrap();
    let oben = BudgetZiel {
        posten_id: None,
        kategorie_id: Some(kategorie("lebensmittel")),
    };
    let v = budget::vorschau(&h, HEUTE, &oben, Some(90_000)).unwrap();
    assert!(
        v.wirkung
            .iter()
            .any(|s| s.contains("„Supermarkt“ (300 €)") && s.contains("zählt")),
        "{:?}",
        v.wirkung
    );
}
