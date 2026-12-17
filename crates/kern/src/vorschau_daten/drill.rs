//! Vorschau-Daten von Schritt 10 · B2a: Drill-down, „Erklären lassen“ und Budget ändern.
//! Gelesen in app/src/vorschau/auswertung.ts (`drill`) und app/src/vorschau/plan.ts (`budget`).
//!
//! Die Vorschau hat keinen Rechenkern. Darum liegen hier fertige Ergebnisse:
//! - der ganze Baum (Bereich → Unterbereich → Gegenpartei → Buchungen) für „Dieses Jahr“, auch
//!   für jeden Abschnitt der Monate, solange es wenige Monate sind; sonst nur die oberste Ebene
//!   je Abschnitt. Für die übrigen Zeiträume die oberen beiden Ebenen;
//! - die Belege zu „Erklären lassen“ für jeden Knoten des ganzen Zeitraums und der feste Satz;
//!   `?ki=1` spielt die KI nach (Attrappe im Stil eines lokalen Modells, vom Kern gegengeprüft –
//!   eine Antwort nennt absichtlich eine fremde Zahl und wird verworfen);
//! - die Budget-Vorschau für jeden Schritt des Reglers der vorhandenen Budgets.

use crate::auswertung::drill::{self, DrillAnfrage, DrillErgebnis, GLIED_BUCHUNGEN};
use crate::auswertung::erklaeren;
use crate::datum::Tag;
use crate::hintergrund::{Direkt, Still};
use crate::ki::{self, Anbieter, Anfrage, Rohantwort};
use crate::plan::budget::{self, BudgetZiel};
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};
use std::rc::Rc;

/// So viele Monate darf ein Zeitraum haben, damit jeder Abschnitt den ganzen Baum bekommt.
const BAUM_JE_ABSCHNITT_BIS: usize = 3;

struct Sammlung<'a> {
    h: &'a Haushalt,
    heute: Tag,
    ergebnisse: Map<String, Value>,
    belege: Map<String, Value>,
    saetze: Map<String, Value>,
}

impl Sammlung<'_> {
    fn rein(&mut self, a: &DrillAnfrage) -> Ergebnis<Option<DrillErgebnis>> {
        let Ok(e) = drill::drill(self.h, self.heute, a) else {
            return Ok(None);
        };
        // Unter dem gefragten und dem verstandenen Namen (z. B. Abschnitt = ganzer Zeitraum).
        for k in [a.schluessel(), e.schluessel.clone()] {
            if !self.ergebnisse.contains_key(&k) {
                self.ergebnisse.insert(k, serde_json::to_value(&e)?);
            }
        }
        Ok(Some(e))
    }

    fn belege_rein(&mut self, a: &DrillAnfrage) -> Ergebnis<()> {
        let mut ohne = a.clone();
        ohne.vergleich.clear();
        ohne.alle = false;
        let k = ohne.schluessel();
        if self.belege.contains_key(&k) {
            return Ok(());
        }
        let b = erklaeren::belege(self.h, self.heute, &ohne)?;
        self.saetze.insert(
            k.clone(),
            serde_json::to_value(erklaeren::erklaeren(self.h, self.heute, &ohne)?)?,
        );
        self.belege.insert(k, serde_json::to_value(b)?);
        Ok(())
    }

    /// Geht von `a` aus tiefer: bis `tiefe` Ebenen (0 = nur diese).
    fn baum(&mut self, a: &DrillAnfrage, tiefe: usize, mit_belegen: bool) -> Ergebnis<()> {
        let Some(e) = self.rein(a)? else {
            return Ok(());
        };
        if mit_belegen {
            self.belege_rein(a)?;
        }
        if e.ebene == "buchungen" || tiefe == 0 {
            return Ok(());
        }
        // „Buchungen zeigen“ auf diesem Knoten (ganz oben nur für einen Abschnitt – ein Monat
        // lässt sich so ansehen; das ganze Jahr wäre eine sehr lange Liste).
        if !a.pfad.is_empty() || !a.von.is_empty() {
            let mut liste = a.clone();
            liste.pfad.push(GLIED_BUCHUNGEN.into());
            self.rein(&liste)?;
        }
        for z in &e.zeilen {
            let mut tiefer = a.clone();
            if z.rest {
                tiefer.alle = true;
                self.baum(&tiefer, tiefe, false)?;
                continue;
            }
            tiefer.pfad.push(z.schluessel.clone());
            self.baum(&tiefer, tiefe - 1, mit_belegen)?;
        }
        Ok(())
    }
}

/// Die Daten des Drill-downs für einen Haushalt.
/// `voll`: der ganze Baum bis zu den Buchungen (der gewöhnliche Beispielhaushalt). Sonst – für das
/// Szenario mit Vorjahr und elf Monaten – nur die oberen beiden Ebenen und je Abschnitt die
/// oberste, damit die Datei klein bleibt.
pub(super) fn drill_daten(h: &Haushalt, heute: Tag, voll: bool) -> Ergebnis<Value> {
    let seite = crate::auswertung::seite(h, heute)?;
    let mut s = Sammlung {
        h,
        heute,
        ergebnisse: Map::new(),
        belege: Map::new(),
        saetze: Map::new(),
    };
    for z in &seite.zeitraeume {
        let wurzel = DrillAnfrage {
            kennzahl: "ausgaben".into(),
            zeitraum: z.wert.clone(),
            ..Default::default()
        };
        let haupt = z.wert == seite.standard_zeitraum || z.wert == "dieses_jahr";
        if !voll && !haupt {
            continue;
        }
        // Der ganze Zeitraum, ohne und mit Vorjahr; oben auch mit Durchschnitt.
        for vergleich in ["", "vorjahr"] {
            let mut a = wurzel.clone();
            a.vergleich = vergleich.into();
            let tiefe = match (haupt, voll) {
                (true, true) => 9,
                (true, false) => 1,
                _ => 1,
            };
            s.baum(&a, tiefe, haupt && vergleich.is_empty())?;
        }
        let mut d = wurzel.clone();
        d.vergleich = "durchschnitt".into();
        s.rein(&d)?;
        if !haupt {
            continue;
        }
        // Abschnitte der Monate.
        let Some(e) = s.rein(&wurzel)? else { continue };
        let monate: Vec<String> = e.monate.iter().map(|m| m.monat.clone()).collect();
        for i in 0..monate.len() {
            for j in i..monate.len() {
                for vergleich in ["", "vorjahr"] {
                    // Im großen Szenario „mit Vorjahr“ nur für Abschnitte der letzten drei Monate
                    // (dort ist das Vorjahr vollständig).
                    if !voll && !vergleich.is_empty() && monate.len() - i > 3 {
                        continue;
                    }
                    let mut a = wurzel.clone();
                    a.von = monate[i].clone();
                    a.bis = monate[j].clone();
                    a.vergleich = vergleich.into();
                    let klein = monate.len() <= BAUM_JE_ABSCHNITT_BIS;
                    if klein && vergleich.is_empty() {
                        s.baum(&a, 9, i == j)?;
                    } else {
                        s.baum(&a, if i == j && voll { 1 } else { 0 }, false)?;
                    }
                }
            }
        }
    }
    Ok(json!({
        "ergebnisse": s.ergebnisse,
        "belege": s.belege,
        "erklaert": s.saetze,
        "erklaert_ki": {},
    }))
}

// ── `?ki=1`: die KI nachgespielt ────────────────────────────────────────────

/// Antwortet wie ein lokales Modell: Denk-Text, ein Satz davor, dann das JSON. Die Sätze nennen
/// nur Zahlen aus den Belegen – außer bei „Freizeit“: Dort rechnet das Modell selbst (wird
/// verworfen).
struct Nachgespielt;

impl Anbieter for Nachgespielt {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let zeile = |anfang: &str| -> Option<(String, String)> {
            a.text.lines().find_map(|z| {
                let rest = z.strip_prefix(anfang)?;
                let (text, betrag) = rest.rsplit_once(" | ")?;
                Some((text.trim().to_string(), betrag.trim().to_string()))
            })
        };
        let titel = a
            .text
            .lines()
            .find_map(|z| z.strip_prefix("TITEL: "))
            .unwrap_or_default();
        let name = titel.split(" · ").next().unwrap_or_default();
        let inhalt = if name == "Freizeit" {
            "{\"erklaerung\": \"Für Freizeit wurden im Schnitt 37,25 € je Woche ausgegeben.\"}"
                .to_string()
        } else {
            let mut saetze = Vec::new();
            if let Some((_, betrag)) = zeile("ERGEBNIS: ") {
                saetze.push(format!(
                    "Für {name} wurden in diesem Zeitraum {} ausgegeben.",
                    betrag.trim_start_matches('−')
                ));
            }
            if let Some((text, betrag)) = zeile("Größte Buchungen: ") {
                saetze.push(format!(
                    "Am meisten fiel {text} mit {} ins Gewicht.",
                    betrag.trim_start_matches('−')
                ));
            }
            if let Some((text, betrag)) = zeile("Veränderung: Gegenüber") {
                saetze.push(format!("Gegenüber{text} – um {betrag}."));
            }
            if let Some((text, betrag)) = zeile("Neue Gegenparteien: ") {
                saetze.push(format!("{text} kam mit {betrag} dazu."));
            }
            format!(
                "<think>\nIch nehme nur Zahlen aus den Belegen und rechne nichts.\n</think>\nGern:\n```json\n{}\n```",
                json!({ "erklaerung": saetze.join(" ") })
            )
        };
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(500),
            token_aus: Some(90),
        })
    }
}

/// Texte mit eingeschalteter KI für die obersten beiden Ebenen von „Dieses Jahr“ (und jeden
/// einzelnen Monat ganz oben). Schaltet die KI ein – nur auf einer Kopie aufrufen.
pub(super) fn ki_texte(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "deepseek-r1:14b"),
        ("ki.vorlage", "lokal"),
        ("ki.adresse", "http://192.168.178.20:11434/v1"),
    ] {
        ki::einstellung_setzen(h, s, w)?;
    }
    let wurzel = DrillAnfrage {
        kennzahl: "ausgaben".into(),
        zeitraum: "dieses_jahr".into(),
        ..Default::default()
    };
    let oben = drill::drill(h, heute, &wurzel)?;
    let mut ziele = vec![wurzel.clone()];
    for z in oben.zeilen.iter().filter(|z| !z.rest) {
        let mut a = wurzel.clone();
        a.pfad.push(z.schluessel.clone());
        ziele.push(a);
    }
    for m in &oben.monate {
        let mut a = wurzel.clone();
        a.von = m.monat.clone();
        a.bis = m.monat.clone();
        ziele.push(a);
    }
    let mut texte = Map::new();
    for a in ziele {
        let t = ki::mit_anbieter(Rc::new(Nachgespielt), || {
            ki::vorabruf::ausfuehren(&Direkt(h), &Still, heute, "Wert erklären", |h| {
                erklaeren::erklaeren(h, heute, &a)
            })
        })?;
        let verstanden = drill::drill(h, heute, &a)?.anfrage;
        texte.insert(verstanden.schluessel(), serde_json::to_value(t)?);
    }
    Ok(Value::Object(texte))
}

// ── Budget ──────────────────────────────────────────────────────────────────

/// Kategorien ohne Budget, für die die Vorschau jeden Schritt des Reglers kennt (sonst nur den
/// Vorschlag).
const NEU_MIT_REGLER: &[&str] = &["mobilitaet", "mobilitaet.tanken"];

fn ziel_schluessel(z: &BudgetZiel) -> String {
    match (z.posten_id, z.kategorie_id) {
        (Some(p), _) => format!("posten:{p}"),
        (None, Some(k)) => format!("kategorie:{k}"),
        _ => String::new(),
    }
}

/// Budget-Vorschau: je Ziel der gespeicherte Stand (`stand`) und je Betrag die Wirkung.
pub(super) fn budget_daten(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    let mut ziele = Map::new();
    let eintragen =
        |ziele: &mut Map<String, Value>, ziel: &BudgetZiel, alle_schritte: bool| -> Ergebnis<()> {
            let Ok(stand) = budget::vorschau(h, heute, ziel, None) else {
                return Ok(());
            };
            let mut betraege = Map::new();
            if alle_schritte {
                let mut cent = stand.regler.min;
                while cent <= stand.regler.max {
                    betraege.insert(
                        cent.to_string(),
                        serde_json::to_value(budget::vorschau(h, heute, ziel, Some(cent))?)?,
                    );
                    cent += stand.regler.schritt;
                }
            }
            betraege.insert(
                stand.betrag.cent.to_string(),
                serde_json::to_value(budget::vorschau(h, heute, ziel, Some(stand.betrag.cent))?)?,
            );
            ziele.insert(
                ziel_schluessel(ziel),
                json!({ "stand": stand, "betraege": betraege }),
            );
            Ok(())
        };
    let monat = Monat::von(heute);
    let blatt = crate::plan::blatt::monatsblatt(h, monat, heute)?;
    let mut mit_budget = Vec::new();
    for z in blatt
        .gruppen
        .iter()
        .filter(|g| g.kennung == "budget")
        .flat_map(|g| g.zeilen.iter())
    {
        eintragen(
            &mut ziele,
            &BudgetZiel {
                posten_id: Some(z.posten_id),
                kategorie_id: None,
            },
            true,
        )?;
        mit_budget.push(z.posten_id);
    }
    // „Budget festlegen“ im Drill-down: jede Kategorie mit Ausgaben.
    for k in crate::kategorien::alle(h)?
        .iter()
        .filter(|k| k.aktiv && k.richtung != "einnahme")
    {
        let regler = k
            .kennung
            .as_deref()
            .is_some_and(|x| NEU_MIT_REGLER.contains(&x));
        let ziel = BudgetZiel {
            posten_id: None,
            kategorie_id: Some(k.id),
        };
        // Hat die Kategorie schon ein Budget, reicht dessen Regler (Verweis über `ziel`).
        let vorhanden = budget::vorschau(h, heute, &ziel, None)
            .ok()
            .and_then(|v| v.ziel.posten_id);
        match vorhanden {
            Some(p) => {
                ziele.insert(
                    ziel_schluessel(&ziel),
                    json!({ "wie": format!("posten:{p}") }),
                );
            }
            None => eintragen(&mut ziele, &ziel, regler)?,
        }
    }
    Ok(json!({ "ziele": ziele }))
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut alle = Map::new();
    let mut d = drill_daten(h, heute, true)?;
    d["erklaert_ki"] = mit_kopie(|kopie| ki_texte(kopie, heute))?;
    alle.insert("drill".into(), d);
    alle.insert("budget".into(), budget_daten(h, heute)?);
    Ok(alle)
}

fn mit_kopie<T>(tun: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
    let ordner = std::env::temp_dir().join(format!(
        "hhb-vorschau-drill-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir_all(&ordner)?;
    let ergebnis = (|| {
        let h = crate::beispiel::anlegen(&ordner.join("kopie.hhb"))?;
        tun(&h)
    })();
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}
