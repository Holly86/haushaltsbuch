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
        assert_eq!(zeile.plan, v.betrag);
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

// ── Anzeigeform: Budgets in ganzen Euro, Buchungen mit Cent ─────────────────

fn glatt_ohne_cent(a: &kern::geld::BetragAnzeige) -> bool {
    !a.text.contains(',') && a.text.ends_with(" €")
}

/// Entscheidung des Nutzers (Nacharbeiten zu Schritt 10): Ein glattes Budget steht überall ohne
/// Cent („850 €“) – im Monatsblatt, in „Budgets im Blick“, bei den Buchungen des Budgets, in der
/// Vorschau des Reglers und im Monatsbericht. Feste Posten und alles Gebuchte (Ist, offen)
/// behalten die Cent. Jeder Kennzahl-Name trägt an jeder Stelle denselben Text.
#[test]
fn glatte_budgets_ohne_cent_feste_posten_und_ist_mit_cent() {
    let (_o, h) = haushalt();
    let monat = Monat::von(HEUTE);
    let b = blatt::monatsblatt(&h, monat, HEUTE).unwrap();
    let mut gesehen = 0;
    for g in &b.gruppen {
        for z in &g.zeilen {
            if g.kennung == "budget" {
                gesehen += 1;
                assert_eq!(
                    z.plan.cent % 100,
                    0,
                    "Beispiel-Budgets sind glatt: {}",
                    z.name
                );
                assert!(glatt_ohne_cent(&z.plan), "{}: {}", z.name, z.plan.text);
                assert_eq!(z.plan.text, Cent::new(z.plan.cent).anzeigen_budget());
            } else {
                // Auch ein glatter fester Posten („1.180,00 €“) ist eine Zahlung: mit Cent.
                assert_eq!(z.plan.text, Cent::new(z.plan.cent).anzeigen(), "{}", z.name);
            }
            for gebucht in z.ist.iter().chain(&z.offen).chain(&z.abweichung) {
                assert!(gebucht.text.contains(','), "{}: {}", z.name, gebucht.text);
            }
        }
        if g.kennung == "budget" {
            assert!(
                glatt_ohne_cent(&g.plan),
                "Summe der Budgets: {}",
                g.plan.text
            );
        } else {
            assert_eq!(g.plan.text, Cent::new(g.plan.cent).anzeigen());
        }
        assert_eq!(g.ist.text, Cent::new(g.ist.cent).anzeigen());
    }
    assert!(gesehen >= 2);
    // „Übrig laut Plan“ ist kein Budget: mit Cent.
    assert!(b.plan_kennzahl.betrag.text.contains(','));

    // Derselbe Name, derselbe Text: Start-Kachel, Buchungen des Budgets, Vorschau, Monatsbericht.
    let z = budget_zeile(&h, monat, HEUTE, "Lebensmittel");
    assert_eq!(z.plan.text, "850 €");
    let start = kern::berichte::start(&h, HEUTE, &mut Vec::new()).unwrap();
    let kachel = start.budgets.expect("Kachel „Budgets im Blick“");
    for k in &kachel.zeilen {
        let im_blatt = b
            .gruppen
            .iter()
            .flat_map(|g| &g.zeilen)
            .find(|x| x.posten_id == k.posten_id)
            .unwrap();
        assert_eq!(k.schluessel, im_blatt.schluessel);
        assert_eq!(k.plan, im_blatt.plan);
        assert!(glatt_ohne_cent(&k.plan));
        assert!(k.ist.text.contains(','));
    }
    let buchungen = blatt::buchungen(&h, z.posten_id, monat, HEUTE).unwrap();
    assert_eq!(buchungen.schluessel, z.schluessel);
    assert_eq!(buchungen.plan, z.plan);
    assert!(buchungen.ist.text.contains(','));
    let v = budget::vorschau(&h, HEUTE, &ziel(z.posten_id), None).unwrap();
    assert_eq!(v.betrag_schluessel, format!("{}:plan", z.schluessel));
    assert_eq!(v.betrag, z.plan);
    // Den Monatsbericht gibt es erst, wenn der Monat vorbei ist.
    let danach = date!(2026 - 12 - 05);
    let bericht = kern::berichte::monat::bericht(&h, danach, Some(monat)).unwrap();
    let gruppe = bericht
        .plan_ist
        .iter()
        .find(|g| g.schluessel.ends_with(":budget"))
        .unwrap();
    let spaeter = blatt::monatsblatt(&h, monat, danach).unwrap();
    let im_blatt = spaeter
        .gruppen
        .iter()
        .find(|g| g.kennung == "budget")
        .unwrap();
    assert_eq!(gruppe.plan, im_blatt.plan);
    assert!(glatt_ohne_cent(&gruppe.plan));
}

/// Die Regel für krumme Budgets: Sobald ein Budget nicht auf ganze Euro lautet, steht es genau
/// da, mit Cent – nie gerundet. Das gilt je Betrag: Die Summe der Budgets ist glatt, wenn sie
/// selbst auf ganze Euro lautet, sonst mit Cent.
#[test]
fn krummes_budget_zeigt_die_cent_ueberall_gleich() {
    let (_o, h) = haushalt();
    let monat = Monat::von(HEUTE);
    let z = budget_zeile(&h, monat, HEUTE, "Lebensmittel");
    let v = budget::vorschau(&h, HEUTE, &ziel(z.posten_id), Some(85_050)).unwrap();
    assert_eq!(v.betrag.text, "850,50 €");
    assert_eq!(v.bisher.as_ref().unwrap().text, "850 €");
    let g = budget::setzen(&h, HEUTE, &ziel(z.posten_id), 85_050).unwrap();
    assert!(g.meldung.contains("850,50 €"), "{}", g.meldung);

    let b = blatt::monatsblatt(&h, monat, HEUTE).unwrap();
    let gruppe = b.gruppen.iter().find(|g| g.kennung == "budget").unwrap();
    let zeile = gruppe
        .zeilen
        .iter()
        .find(|x| x.posten_id == z.posten_id)
        .unwrap();
    assert_eq!(zeile.plan.text, "850,50 €");
    assert_eq!(zeile.plan, v.betrag);
    // Die anderen Budgets bleiben glatt; die Summe ist jetzt krumm und zeigt die Cent.
    assert!(
        gruppe
            .zeilen
            .iter()
            .filter(|x| x.posten_id != z.posten_id)
            .all(|x| glatt_ohne_cent(&x.plan))
    );
    assert_eq!(gruppe.plan.cent % 100, 50);
    assert_eq!(gruppe.plan.text, Cent::new(gruppe.plan.cent).anzeigen());
    assert_eq!(
        blatt::buchungen(&h, z.posten_id, monat, HEUTE)
            .unwrap()
            .plan,
        zeile.plan
    );
    let start = kern::berichte::start(&h, HEUTE, &mut Vec::new()).unwrap();
    let kachel = start.budgets.unwrap();
    let k = kachel
        .zeilen
        .iter()
        .find(|k| k.posten_id == z.posten_id)
        .unwrap();
    assert_eq!(k.plan.text, "850,50 €");
    // Die Frage beim Ändern in der Tabelle nennt beide Beträge in derselben Form.
    let frage = blatt::betrag_frage(&h, z.posten_id, monat, "900").unwrap();
    assert!(
        frage.text.contains("von 850,50 € auf 900 €"),
        "{}",
        frage.text
    );

    // 99 Cent und 1 Cent sind krumm; zurück auf einen glatten Betrag fallen die Cent wieder weg.
    for (cent, text) in [
        (84_999, "849,99 €"),
        (85_001, "850,01 €"),
        (90_000, "900 €"),
    ] {
        budget::setzen(&h, HEUTE, &ziel(z.posten_id), cent).unwrap();
        assert_eq!(
            budget_zeile(&h, monat, HEUTE, "Lebensmittel").plan.text,
            text
        );
    }
}

/// Ein fester Posten bleibt in der Frage beim Ändern mit Cent („von 39,99 € auf 45,00 €“).
#[test]
fn fester_posten_bleibt_in_saetzen_mit_cent() {
    let (_o, h) = haushalt();
    let monat = Monat::von(HEUTE);
    let b = blatt::monatsblatt(&h, monat, HEUTE).unwrap();
    let fest = b
        .gruppen
        .iter()
        .find(|g| g.kennung == "fest")
        .unwrap()
        .zeilen
        .first()
        .unwrap();
    let frage = blatt::betrag_frage(&h, fest.posten_id, monat, "45").unwrap();
    assert!(
        frage
            .text
            .contains(&format!("von {} auf 45,00 €", fest.plan.text)),
        "{}",
        frage.text
    );
}
