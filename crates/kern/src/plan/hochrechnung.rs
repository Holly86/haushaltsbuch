//! Schritt 10 · R: Budget-Hochrechnung – „Bei diesem Tempo: etwa 520 € von 450 €“.
//!
//! Für jedes Budget des **laufenden** Monats schätzt das Programm, wo die Ausgaben am Monatsende
//! stehen. Gerechnet wird nur hier; Monatsblatt und Start zeigen dieselbe Kennzahl
//! (`plan:<Monat>:posten:<Nr>:hochrechnung`) mit Rechenweg.
//!
//! Regeln (auch in docs/ENTSCHEIDUNGEN.md):
//! - **Grundlage** ist der Verbrauch des Budgets wie im Monatsblatt ([`abgleich::budget_buchungen`]):
//!   Ausgaben der Kategorie auf dem Konto, Erstattungen abgezogen, ohne Buchungen, die einen festen
//!   Planposten erfüllen. Feste Posten selbst werden nie hochgerechnet.
//! - **Üblicher Verlauf:** In den letzten [`VERGLEICHSMONATE`] Monaten vor dem laufenden wird
//!   gezählt, wie viel bis zum gleichen Tag des Monats ausgegeben war und wie viel danach noch kam.
//!   Erwartet bis Monatsende = bisher × (danach ÷ bis dahin). Ist der Monat kürzer als der Tag
//!   (30. im Februar), zählt der ganze Monat als „bis dahin“.
//! - **Rückfall linear:** Gibt es weniger als [`MINDESTENS_MONATE`] Vergleichsmonate mit Ausgaben
//!   oder waren bis zum gleichen Tag üblich weniger als [`ANTEIL_MINDESTENS_PROZENT`] % ausgegeben
//!   (dann würde ein kleiner Betrag riesig hochgerechnet), gilt: bisher × (restliche Tage ÷
//!   vergangene Tage).
//! - **Keine Hochrechnung** vor dem eingestellten Tag (`budgets.hochrechnung_ab_tag`, Standard 5),
//!   ohne bisherige Ausgaben, für einen Monat, der nicht der laufende ist, und wenn das Budget in
//!   diesem Monat entfällt. Am letzten Tag des Monats ist die Hochrechnung der bisherige Stand –
//!   gezeigt wird sie dann nicht mehr, weil der Stand schon in der Zeile steht.
//! - **Große Einzelausgabe:** Eine einzelne Ausgabe, die mindestens [`AUSREISSER_BUDGET_PROZENT`] %
//!   des Budgets ausmacht **und** mindestens das [`AUSREISSER_FAKTOR`]-Fache einer üblichen Ausgabe
//!   dieses Budgets ist (Median aller Einzelausgaben im laufenden Monat und in den
//!   Vergleichsmonaten, bei mindestens [`AUSREISSER_AB_AUSGABEN`] Ausgaben), zählt mit ihrem Betrag,
//!   wird aber nicht hochgerechnet – auch nicht im üblichen Verlauf der Vergleichsmonate.
//! - **Hinweis** erst, wenn die Hochrechnung das Budget um mehr als die Schwelle überschreitet
//!   (`budgets.hochrechnung_schwelle_prozent`, Standard 10).

use super::abgleich;
use super::kalender::Monat;
use super::termine;
use super::{Art, Planposten};
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;

pub const EINSTELLUNG_SCHWELLE: &str = "budgets.hochrechnung_schwelle_prozent";
pub const EINSTELLUNG_AB_TAG: &str = "budgets.hochrechnung_ab_tag";

/// So viele Monate vor dem laufenden bilden den üblichen Verlauf.
pub const VERGLEICHSMONATE: i32 = 6;
/// Mindestens so viele Vergleichsmonate müssen Ausgaben haben, sonst wird linear gerechnet.
pub const MINDESTENS_MONATE: usize = 3;
/// Waren bis zum gleichen Tag üblich weniger als so viel Prozent ausgegeben, wird linear gerechnet.
pub const ANTEIL_MINDESTENS_PROZENT: i64 = 10;
/// Große Einzelausgabe: mindestens so viel Prozent des Budgets …
pub const AUSREISSER_BUDGET_PROZENT: i64 = 25;
/// … und mindestens das Soundsovielfache einer üblichen Ausgabe (Median).
pub const AUSREISSER_FAKTOR: i64 = 3;
/// Erst ab so vielen Einzelausgaben gibt es eine „übliche Ausgabe“.
pub const AUSREISSER_AB_AUSGABEN: usize = 5;

/// Wie gerechnet wurde.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verfahren {
    /// Nach dem üblichen Verlauf der Vergleichsmonate.
    Verlauf,
    /// Gleichmäßig über die Tage des Monats.
    Linear,
    /// Letzter Tag des Monats: Es kommt nichts mehr dazu.
    Monatsende,
}

/// Eine Buchung des Budgets: Tag und Betrag (Ausgabe unter null, Erstattung über null).
pub type Bewegung = (Tag, Cent);

/// Was die Rechnung braucht – ohne Datenbank, damit jeder Randfall einzeln prüfbar ist.
#[derive(Clone, Debug)]
pub struct Eingabe<'a> {
    pub heute: Tag,
    /// Budget laut Plan in diesem Monat (über null).
    pub plan: Cent,
    /// Buchungen des laufenden Monats bis heute.
    pub laufend: &'a [Bewegung],
    /// Buchungen der Vergleichsmonate, je Monat.
    pub verlauf: &'a [(Monat, Vec<Bewegung>)],
    pub ab_tag: u8,
    pub schwelle_prozent: i64,
}

/// Ergebnis der Rechnung in Cent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rechnung {
    /// Bisher ausgegeben (Erstattungen abgezogen, nie unter null).
    pub ist: Cent,
    /// Davon große Einzelausgaben, die nicht hochgerechnet werden.
    pub ausreisser: Cent,
    /// Was bis Monatsende noch erwartet wird.
    pub rest: Cent,
    /// `ist + rest`.
    pub erwartet: Cent,
    pub verfahren: Verfahren,
    /// Im üblichen Verlauf: Ausgaben der Vergleichsmonate bis zum gleichen Tag und danach.
    pub bis_dahin: Cent,
    pub danach: Cent,
    /// Vergleichsmonate mit Ausgaben.
    pub monate: Vec<Monat>,
    /// Überschreitet die Hochrechnung das Budget um mehr als die Schwelle?
    pub ueber_schwelle: bool,
}

/// `a × zaehler ÷ nenner`, kaufmännisch gerundet (alle Werte nicht negativ, `nenner` über null).
fn anteilig(a: Cent, zaehler: i64, nenner: i64) -> Cent {
    let produkt = a.als_cent() as i128 * zaehler as i128;
    Cent::new(((produkt + nenner as i128 / 2) / nenner as i128) as i64)
}

fn median(werte: &mut [i64]) -> i64 {
    werte.sort_unstable();
    let n = werte.len();
    if n % 2 == 1 {
        werte[n / 2]
    } else {
        (werte[n / 2 - 1] + werte[n / 2]) / 2
    }
}

/// Ab welchem Betrag eine Einzelausgabe als „groß“ gilt; `None` = es gibt keine übliche Ausgabe.
fn ausreisser_grenze(e: &Eingabe) -> Option<i64> {
    let mut ausgaben: Vec<i64> = e
        .laufend
        .iter()
        .chain(e.verlauf.iter().flat_map(|(_, b)| b.iter()))
        .filter(|(_, c)| c.ist_negativ())
        .map(|(_, c)| -c.als_cent())
        .collect();
    if ausgaben.len() < AUSREISSER_AB_AUSGABEN {
        return None;
    }
    let ueblich = median(&mut ausgaben);
    // Beide Bedingungen: groß gegen das Budget und groß gegen das Übliche.
    let gegen_budget = (e.plan.als_cent() * AUSREISSER_BUDGET_PROZENT + 99) / 100;
    Some(gegen_budget.max(ueblich * AUSREISSER_FAKTOR).max(1))
}

/// Die Hochrechnung eines Budgets. `None` = keine Hochrechnung (siehe Modul).
pub fn rechnen(e: &Eingabe) -> Option<Rechnung> {
    let monat = Monat::von(e.heute);
    let tag = e.heute.day();
    if e.plan <= Cent::NULL || tag < e.ab_tag {
        return None;
    }
    let bisher: Vec<&Bewegung> = e
        .laufend
        .iter()
        .filter(|(t, _)| Monat::von(*t) == monat && *t <= e.heute)
        .collect();
    let ist: Cent = bisher.iter().map(|(_, c)| -*c).sum();
    if ist <= Cent::NULL {
        return None;
    }
    let grenze = ausreisser_grenze(e);
    let gross = |c: &Cent| c.ist_negativ() && grenze.is_some_and(|g| -c.als_cent() >= g);
    let ausreisser: Cent = bisher
        .iter()
        .filter(|(_, c)| gross(c))
        .map(|(_, c)| -*c)
        .sum();
    // Was hochgerechnet wird: der Verbrauch ohne große Einzelausgaben, nie unter null.
    let basis = (ist - ausreisser).max(Cent::NULL);
    let tage = monat.tage();
    let fertig = |rest: Cent, verfahren, bis_dahin, danach, monate| {
        let erwartet = ist + rest;
        Some(Rechnung {
            ist,
            ausreisser,
            rest,
            erwartet,
            verfahren,
            bis_dahin,
            danach,
            monate,
            ueber_schwelle: erwartet.als_cent() as i128 * 100
                > e.plan.als_cent() as i128 * (100 + e.schwelle_prozent.max(0)) as i128,
        })
    };
    if tag >= tage {
        return fertig(
            Cent::NULL,
            Verfahren::Monatsende,
            Cent::NULL,
            Cent::NULL,
            Vec::new(),
        );
    }
    // Üblicher Verlauf: je Vergleichsmonat bis zum gleichen Tag und danach (ohne große Einzelausgaben).
    let mut bis_dahin = Cent::NULL;
    let mut danach = Cent::NULL;
    let mut monate = Vec::new();
    for (m, bewegungen) in e.verlauf {
        let zaehlt = |c: &Cent| !gross(c);
        let gesamt: Cent = bewegungen
            .iter()
            .filter(|(_, c)| zaehlt(c))
            .map(|(_, c)| -*c)
            .sum();
        if gesamt <= Cent::NULL {
            continue;
        }
        // Ein kürzerer Monat (Februar) ist am gleichen Tag schon zu Ende: alles zählt als „bis dahin“.
        let frueh: Cent = bewegungen
            .iter()
            .filter(|(t, c)| zaehlt(c) && (t.day() <= tag || tag >= m.tage()))
            .map(|(_, c)| -*c)
            .sum();
        let frueh = frueh.max(Cent::NULL).min(gesamt);
        bis_dahin += frueh;
        danach += gesamt - frueh;
        monate.push(*m);
    }
    let gesamt = bis_dahin + danach;
    let verlauf_gilt = monate.len() >= MINDESTENS_MONATE
        && bis_dahin > Cent::NULL
        && bis_dahin.als_cent() as i128 * 100
            >= gesamt.als_cent() as i128 * ANTEIL_MINDESTENS_PROZENT as i128;
    if verlauf_gilt {
        let rest = anteilig(basis, danach.als_cent(), bis_dahin.als_cent());
        return fertig(rest, Verfahren::Verlauf, bis_dahin, danach, monate);
    }
    let rest = anteilig(basis, (tage - tag) as i64, tag as i64);
    fertig(rest, Verfahren::Linear, Cent::NULL, Cent::NULL, monate)
}

/// Die Hochrechnung, wie Monatsblatt und Start sie zeigen.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Hochrechnung {
    pub posten_id: i64,
    /// Name des Budgets.
    pub name: String,
    /// „Bei diesem Tempo: etwa 520 € von 450 €“ (Schätzung: ganze Euro mit „etwa“)
    pub text: String,
    /// Die erwarteten Ausgaben am Monatsende, mit Rechenweg.
    pub kennzahl: Kennzahl,
    pub plan: BetragAnzeige,
    /// Mehr als die Schwelle über dem Budget: als Hinweis zeigen.
    pub ueber_schwelle: bool,
    /// „voraussichtlich etwa 70 € über dem Budget“ – nur über der Schwelle.
    pub hinweis: Option<String>,
    pub verfahren: Verfahren,
}

/// Name der Kennzahl – derselbe in Monatsblatt und Start.
pub fn schluessel(monat: Monat, posten: i64) -> String {
    format!("plan:{}:posten:{posten}:hochrechnung", monat.text())
}

fn zahl_einstellung(h: &Haushalt, schluessel: &str, von: i64, bis: i64) -> Ergebnis<i64> {
    let standard = einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(von);
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|w| (von..=bis).contains(w))
        .unwrap_or(standard))
}

/// Schwelle in Prozent (0 bis 100) und frühester Tag (1 bis 28).
pub fn regeln(h: &Haushalt) -> Ergebnis<(i64, u8)> {
    Ok((
        zahl_einstellung(h, EINSTELLUNG_SCHWELLE, 0, 100)?,
        zahl_einstellung(h, EINSTELLUNG_AB_TAG, 1, 28)? as u8,
    ))
}

fn monatsliste(monate: &[Monat]) -> String {
    match (monate.iter().min(), monate.iter().max()) {
        (Some(a), Some(b)) if a == b => a.titel(),
        (Some(a), Some(b)) if a.jahr == b.jahr => format!("{} bis {}", a.name(), b.titel()),
        (Some(a), Some(b)) => format!("{} bis {}", a.titel(), b.titel()),
        _ => String::new(),
    }
}

fn rechenweg(r: &Rechnung, heute: Tag) -> Vec<RechenZeile> {
    let tag = heute.day();
    let monat = Monat::von(heute);
    let mut zeilen = vec![RechenZeile {
        text: format!(
            "Bisher ausgegeben bis {} (Erstattungen abgezogen)",
            datum::anzeigen(heute)
        ),
        betrag: r.ist.into(),
    }];
    let ohne = if r.ausreisser > Cent::NULL {
        format!(
            " Große Einzelausgaben ({}) zählen mit, werden aber nicht hochgerechnet.",
            r.ausreisser.anzeigen()
        )
    } else {
        String::new()
    };
    let basis = (r.ist - r.ausreisser).max(Cent::NULL);
    let text = match r.verfahren {
        Verfahren::Monatsende => "Der Monat ist zu Ende: Es kommt nichts mehr dazu.".to_string(),
        Verfahren::Verlauf => format!(
            "Noch erwartet bis Monatsende: {} × {} ÷ {} – so viel kam in den Vergleichsmonaten ({}) nach dem {}. noch dazu, gemessen an den Ausgaben bis dahin.{ohne}",
            basis.anzeigen(),
            r.danach.anzeigen(),
            r.bis_dahin.anzeigen(),
            monatsliste(&r.monate),
            tag
        ),
        Verfahren::Linear => format!(
            "Noch erwartet bis Monatsende: {} × {} restliche Tage ÷ {} vergangene Tage (gleichmäßig über den Monat – für den üblichen Verlauf fehlen Vergleichsmonate).{ohne}",
            basis.anzeigen(),
            monat.tage() - tag,
            tag
        ),
    };
    zeilen.push(RechenZeile {
        text,
        betrag: r.rest.into(),
    });
    zeilen
}

/// Baut die Anzeige aus der Rechnung.
pub fn anzeige(p: &Planposten, plan: Cent, r: &Rechnung, heute: Tag) -> Hochrechnung {
    let monat = Monat::von(heute);
    let mehr = r.erwartet - plan;
    Hochrechnung {
        posten_id: p.id,
        name: p.name.clone(),
        text: format!(
            "Bei diesem Tempo: {} von {}",
            r.erwartet.anzeigen_etwa(),
            plan.anzeigen_budget()
        ),
        kennzahl: Kennzahl {
            schluessel: schluessel(monat, p.id),
            titel: format!("{} · Hochrechnung bis Monatsende", p.name),
            // Schritt 10 · B: Eine Hochrechnung ist eine Schätzung – „etwa“ und ganze Euro; der
            // Rechenweg darunter bleibt centgenau.
            betrag: BetragAnzeige::etwa(r.erwartet),
            rechenweg: rechenweg(r, heute),
            untertitel: Some(format!("Budget {}", plan.anzeigen_budget())),
        },
        plan: BetragAnzeige::budget(plan),
        ueber_schwelle: r.ueber_schwelle,
        hinweis: r
            .ueber_schwelle
            .then(|| format!("voraussichtlich {} über dem Budget", mehr.anzeigen_etwa())),
        verfahren: r.verfahren,
    }
}

fn bewegungen(h: &Haushalt, p: &Planposten, monat: Monat) -> Ergebnis<Vec<Bewegung>> {
    Ok(abgleich::budget_buchungen(h, p, monat)?
        .into_iter()
        .map(|b| (b.datum, b.betrag))
        .collect())
}

/// Hochrechnung für ein Budget im laufenden Monat. `None`: kein Budget, anderer Monat, entfällt,
/// zu früh im Monat, noch nichts ausgegeben oder letzter Tag des Monats (dann gilt der Stand).
pub fn fuer_posten(h: &Haushalt, p: &Planposten, heute: Tag) -> Ergebnis<Option<Hochrechnung>> {
    if p.art != Art::Budget {
        return Ok(None);
    }
    let monat = Monat::von(heute);
    let Some(t) = termine::termin(p, monat).filter(|t| !t.entfaellt) else {
        return Ok(None);
    };
    let (schwelle_prozent, ab_tag) = regeln(h)?;
    if heute.day() < ab_tag {
        return Ok(None);
    }
    let laufend = bewegungen(h, p, monat)?;
    let mut verlauf = Vec::new();
    for n in 1..=VERGLEICHSMONATE {
        let m = monat.plus(-n);
        verlauf.push((m, bewegungen(h, p, m)?));
    }
    Ok(rechnen(&Eingabe {
        heute,
        plan: t.betrag,
        laufend: &laufend,
        verlauf: &verlauf,
        ab_tag,
        schwelle_prozent,
    })
    // Am letzten Tag gibt es nichts mehr hochzurechnen: Der Stand steht schon in der Zeile.
    .filter(|r| r.verfahren != Verfahren::Monatsende)
    .map(|r| anzeige(p, t.betrag, &r, heute)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn c(euro: i64) -> Cent {
        Cent::new(euro * 100)
    }

    fn m(jahr: i32, monat: u8) -> Monat {
        Monat { jahr, monat }
    }

    /// Ein Vergleichsmonat: Ausgaben je (Tag, Euro).
    fn monat_mit(monat: Monat, ausgaben: &[(u8, i64)]) -> (Monat, Vec<Bewegung>) {
        (
            monat,
            ausgaben
                .iter()
                .map(|(t, euro)| (monat.tag(*t), -c(*euro)))
                .collect(),
        )
    }

    /// Sechs gleiche Vergleichsmonate vor dem Monat von `heute`.
    fn sechs(heute: Tag, ausgaben: &[(u8, i64)]) -> Vec<(Monat, Vec<Bewegung>)> {
        (1..=6)
            .map(|n| monat_mit(Monat::von(heute).plus(-n), ausgaben))
            .collect()
    }

    fn eingabe<'a>(
        heute: Tag,
        plan: i64,
        laufend: &'a [Bewegung],
        verlauf: &'a [(Monat, Vec<Bewegung>)],
    ) -> Eingabe<'a> {
        Eingabe {
            heute,
            plan: c(plan),
            laufend,
            verlauf,
            ab_tag: 5,
            schwelle_prozent: 10,
        }
    }

    #[test]
    fn monatsanfang_noch_keine_hochrechnung() {
        let verlauf = sechs(date!(2026 - 12 - 01), &[(3, 100), (20, 100)]);
        for tag in [
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 02),
            date!(2026 - 12 - 04),
        ] {
            let laufend = [(date!(2026 - 12 - 01), -c(80))];
            assert_eq!(
                rechnen(&eingabe(tag, 450, &laufend, &verlauf)),
                None,
                "{tag}"
            );
        }
    }

    #[test]
    fn fuenfter_tag_ist_der_erste_mit_hochrechnung() {
        // Üblich: bis zum 5. sind 100 € von 400 € ausgegeben, danach kommen 300 €.
        let heute = date!(2026 - 12 - 05);
        let verlauf = sechs(heute, &[(3, 100), (12, 150), (25, 150)]);
        let laufend = [(date!(2026 - 12 - 02), -c(120))];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).expect("ab dem 5.");
        assert_eq!(r.verfahren, Verfahren::Verlauf);
        assert_eq!(r.ist, c(120));
        // 120 € × 300 ÷ 100 = 360 € kommen noch dazu.
        assert_eq!(r.rest, c(360));
        assert_eq!(r.erwartet, c(480));
        // 480 € sind weniger als 450 € + 10 % (495 €): noch kein Hinweis.
        assert!(!r.ueber_schwelle);
        // Der eingestellte Tag gilt: mit „ab dem 6.“ gibt es am 5. noch nichts.
        let spaeter = Eingabe {
            ab_tag: 6,
            ..eingabe(heute, 450, &laufend, &verlauf)
        };
        assert_eq!(rechnen(&spaeter), None);
    }

    #[test]
    fn schwelle_genau_erreicht_ist_noch_kein_hinweis() {
        let heute = date!(2026 - 12 - 15);
        // Üblich: Hälfte bis zum 15., Hälfte danach.
        let verlauf = sechs(heute, &[(10, 200), (20, 200)]);
        // 247,50 € bisher → 495,00 € erwartet = genau 450 € + 10 %.
        let laufend = [(date!(2026 - 12 - 10), Cent::new(-24750))];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.erwartet, c(495));
        assert!(!r.ueber_schwelle, "genau die Schwelle ist noch in Ordnung");
        // Ein Cent mehr bisher → zwei Cent mehr erwartet → Hinweis.
        let laufend = [(date!(2026 - 12 - 10), Cent::new(-24751))];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.erwartet, Cent::new(49502));
        assert!(r.ueber_schwelle);
        // Schwelle 0 %: jede Überschreitung zählt.
        let streng = Eingabe {
            schwelle_prozent: 0,
            ..eingabe(heute, 450, &laufend, &verlauf)
        };
        assert!(rechnen(&streng).unwrap().ueber_schwelle);
    }

    #[test]
    fn monatsende_es_kommt_nichts_mehr_dazu() {
        let heute = date!(2026 - 11 - 30);
        let verlauf = sechs(heute, &[(10, 200), (20, 200)]);
        let laufend = [
            (date!(2026 - 11 - 05), -c(300)),
            (date!(2026 - 11 - 28), -c(220)),
        ];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.verfahren, Verfahren::Monatsende);
        assert_eq!(r.rest, Cent::NULL);
        assert_eq!(r.erwartet, c(520));
        assert!(r.ueber_schwelle);
        // Silvester genauso.
        let laufend = [(date!(2026 - 12 - 30), -c(100))];
        let r = rechnen(&eingabe(date!(2026 - 12 - 31), 450, &laufend, &[])).unwrap();
        assert_eq!((r.verfahren, r.erwartet), (Verfahren::Monatsende, c(100)));
    }

    #[test]
    fn februar_letzter_tag_und_kuerzerer_vergleichsmonat() {
        // 28.02.2027 ist der letzte Tag: Monatsende.
        let laufend = [(date!(2027 - 02 - 10), -c(100))];
        let r = rechnen(&eingabe(date!(2027 - 02 - 28), 450, &laufend, &[])).unwrap();
        assert_eq!(r.verfahren, Verfahren::Monatsende);
        // Schaltjahr: Am 28.02.2028 fehlt noch ein Tag – linear 100 € × 1 ÷ 28 = 3,57 €.
        let laufend = [(date!(2028 - 02 - 10), -c(100))];
        let r = rechnen(&eingabe(date!(2028 - 02 - 28), 450, &laufend, &[])).unwrap();
        assert_eq!(r.verfahren, Verfahren::Linear);
        assert_eq!(r.rest, Cent::new(357));
        // Am 30.03. zählt der Februar (28 Tage) ganz als „bis dahin“ – auch die Ausgabe vom 28.
        let heute = date!(2027 - 03 - 30);
        let verlauf = vec![
            monat_mit(m(2027, 2), &[(10, 100), (28, 100)]),
            monat_mit(m(2027, 1), &[(10, 100), (31, 100)]),
            monat_mit(m(2026, 12), &[(10, 100), (31, 100)]),
        ];
        let laufend = [(date!(2027 - 03 - 12), -c(250))];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.verfahren, Verfahren::Verlauf);
        assert_eq!((r.bis_dahin, r.danach), (c(400), c(200)));
        // 250 € × 200 ÷ 400 = 125 €.
        assert_eq!(r.erwartet, c(375));
    }

    #[test]
    fn wenige_daten_rueckfall_linear() {
        let heute = date!(2026 - 12 - 10);
        let laufend = [(date!(2026 - 12 - 03), -c(100))];
        // Nur zwei Vergleichsmonate mit Ausgaben: linear, 100 € × 21 ÷ 10 = 210 €.
        let verlauf = vec![
            monat_mit(m(2026, 11), &[(5, 100), (25, 300)]),
            monat_mit(m(2026, 10), &[(5, 100), (25, 300)]),
            monat_mit(m(2026, 9), &[]),
        ];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.verfahren, Verfahren::Linear);
        assert_eq!(r.rest, c(210));
        assert_eq!(r.erwartet, c(310));
        // Ganz ohne Vergleichsmonate ebenso.
        let r = rechnen(&eingabe(heute, 450, &laufend, &[])).unwrap();
        assert_eq!((r.verfahren, r.erwartet), (Verfahren::Linear, c(310)));
        // Üblich war bis zum 10. fast nichts ausgegeben (5 %): Der Verlauf würde 100 € auf 2.000 €
        // hochrechnen – stattdessen linear.
        let verlauf = sechs(heute, &[(8, 10), (20, 190)]);
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!((r.verfahren, r.erwartet), (Verfahren::Linear, c(310)));
    }

    #[test]
    fn ohne_ausgaben_keine_hochrechnung() {
        let heute = date!(2026 - 12 - 10);
        let verlauf = sechs(heute, &[(5, 100), (25, 100)]);
        assert_eq!(rechnen(&eingabe(heute, 450, &[], &verlauf)), None);
        // Eine Buchung nach heute (vorgemerkt) und eine aus dem Vormonat zählen nicht.
        let laufend = [
            (date!(2026 - 12 - 20), -c(50)),
            (date!(2026 - 11 - 20), -c(50)),
        ];
        assert_eq!(rechnen(&eingabe(heute, 450, &laufend, &verlauf)), None);
        // Budget 0 €: nichts zu vergleichen.
        let laufend = [(date!(2026 - 12 - 02), -c(50))];
        assert_eq!(rechnen(&eingabe(heute, 0, &laufend, &verlauf)), None);
    }

    #[test]
    fn grosse_einzelausgabe_wird_nicht_hochgerechnet() {
        let heute = date!(2026 - 12 - 10);
        // Üblich: Ausgaben um 40 €; bis zum 10. ein Drittel, danach zwei Drittel.
        let verlauf = sechs(
            heute,
            &[(4, 40), (9, 40), (14, 40), (19, 40), (24, 40), (29, 40)],
        );
        // Laufender Monat: zwei übliche Einkäufe und einmal 300 € (Feier).
        let laufend = [
            (date!(2026 - 12 - 03), -c(40)),
            (date!(2026 - 12 - 06), -c(300)),
            (date!(2026 - 12 - 09), -c(45)),
        ];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.ist, c(385));
        assert_eq!(r.ausreisser, c(300));
        // Hochgerechnet werden nur 85 €: 85 € × 960 ÷ 480 = 170 €.
        assert_eq!(r.rest, c(170));
        assert_eq!(r.erwartet, c(555));
        // Ohne die Regel wären es 385 € × 2 = 770 € mehr gewesen.
        // Groß gegen das Budget allein reicht nicht: Bei üblichen Ausgaben um 150 € sind 300 € normal.
        let verlauf = sechs(heute, &[(4, 150), (14, 150), (24, 150)]);
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.ausreisser, Cent::NULL);
        // Groß gegen das Übliche allein reicht auch nicht: 100 € sind unter 25 % von 450 €.
        let verlauf = sechs(heute, &[(4, 10), (9, 10), (14, 10), (19, 10), (24, 10)]);
        let laufend = [
            (date!(2026 - 12 - 03), -c(10)),
            (date!(2026 - 12 - 06), -c(100)),
        ];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.ausreisser, Cent::NULL);
    }

    #[test]
    fn grosse_einzelausgabe_zaehlt_auch_im_verlauf_nicht() {
        let heute = date!(2026 - 12 - 10);
        let mut verlauf = sechs(
            heute,
            &[(4, 40), (9, 40), (14, 40), (19, 40), (24, 40), (29, 40)],
        );
        // Im November gab es am 3. einmal 400 €: Das verschöbe den üblichen Verlauf nach vorn.
        verlauf[0].1.push((date!(2026 - 11 - 03), -c(400)));
        let laufend = [(date!(2026 - 12 - 03), -c(80))];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!((r.bis_dahin, r.danach), (c(480), c(960)));
        assert_eq!(r.erwartet, c(240));
    }

    #[test]
    fn wenige_ausgaben_keine_uebliche_ausgabe() {
        // Vier Ausgaben insgesamt: Es gibt noch kein „üblich“, also auch keine große Einzelausgabe.
        let heute = date!(2026 - 12 - 10);
        let laufend = [
            (date!(2026 - 12 - 03), -c(10)),
            (date!(2026 - 12 - 06), -c(300)),
        ];
        let verlauf = vec![monat_mit(m(2026, 11), &[(5, 10), (25, 10)])];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.ausreisser, Cent::NULL);
        assert_eq!(r.verfahren, Verfahren::Linear);
    }

    #[test]
    fn erstattungen_zaehlen_netto() {
        let heute = date!(2026 - 12 - 15);
        let verlauf = sechs(heute, &[(10, 200), (20, 200)]);
        // 300 € ausgegeben, 60 € zurück: 240 € bisher, hochgerechnet 480 €.
        let laufend = [
            (date!(2026 - 12 - 05), -c(300)),
            (date!(2026 - 12 - 12), c(60)),
        ];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!(r.ist, c(240));
        assert_eq!(r.erwartet, c(480));
        // Alles zurückbekommen: nichts auszugeben, keine Hochrechnung.
        let laufend = [
            (date!(2026 - 12 - 05), -c(300)),
            (date!(2026 - 12 - 12), c(300)),
        ];
        assert_eq!(rechnen(&eingabe(heute, 450, &laufend, &verlauf)), None);
        // Auch im Verlauf netto: Eine Erstattung nach dem 15. senkt, was danach noch kam.
        let mut verlauf = sechs(heute, &[(10, 200), (20, 200)]);
        for (monat, b) in &mut verlauf {
            b.push((monat.tag(25), c(100)));
        }
        let laufend = [(date!(2026 - 12 - 05), -c(240))];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        assert_eq!((r.bis_dahin, r.danach), (c(1200), c(600)));
        assert_eq!(r.erwartet, c(360));
    }

    #[test]
    fn rechenweg_ergibt_die_hochrechnung() {
        let heute = date!(2026 - 12 - 10);
        let verlauf = sechs(
            heute,
            &[(4, 40), (9, 40), (14, 40), (19, 40), (24, 40), (29, 40)],
        );
        let laufend = [
            (date!(2026 - 12 - 03), -c(40)),
            (date!(2026 - 12 - 06), -c(300)),
            (date!(2026 - 12 - 09), -c(45)),
        ];
        let r = rechnen(&eingabe(heute, 450, &laufend, &verlauf)).unwrap();
        let zeilen = rechenweg(&r, heute);
        let summe: i64 = zeilen.iter().map(|z| z.betrag.cent).sum();
        assert_eq!(summe, r.erwartet.als_cent());
        assert!(zeilen[1].text.contains("85,00 € × 960,00 € ÷ 480,00 €"));
        assert!(zeilen[1].text.contains("Juni bis November 2026"));
        assert!(zeilen[1].text.contains("Große Einzelausgaben (300,00 €)"));
    }

    /// Mit Datenbank: Eine Buchung, die einen festen Posten erfüllt, zählt nicht zum Budget und
    /// wird nicht hochgerechnet; die Einstellungen (Tag, Schwelle) gelten.
    #[test]
    fn feste_posten_ausgenommen_und_einstellungen_gelten() {
        use crate::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
        use crate::plan::{NeuerPlanposten, Richtung, posten_anlegen, posten_laden};
        let ordner = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let konto = buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name: "Giro",
                bank: "",
                art: KontoArt::Giro,
                besitzer: "gemeinsam",
                zugang: Zugang::VonHand,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 01 - 01),
                anfangssaldo: Cent::NULL,
            },
        )
        .unwrap();
        h.conn
            .execute_batch("INSERT INTO kategorie(id, name) VALUES (9010, 'Test-Freizeit');")
            .unwrap();
        let budget = posten_anlegen(
            &h,
            &NeuerPlanposten {
                art: Art::Budget,
                kategorie_id: Some(9010),
                ..NeuerPlanposten::monatlich(
                    "Freizeit",
                    konto,
                    Richtung::Ausgabe,
                    c(200),
                    31,
                    date!(2026 - 01 - 01),
                )
            },
        )
        .unwrap();
        let fest = posten_anlegen(
            &h,
            &NeuerPlanposten {
                kategorie_id: Some(9010),
                ..NeuerPlanposten::monatlich(
                    "Sportverein",
                    konto,
                    Richtung::Ausgabe,
                    c(60),
                    3,
                    date!(2026 - 01 - 01),
                )
            },
        )
        .unwrap();
        let buchen = |tag: Tag, euro: i64, wer: &str| {
            let id = buchungen::umsatz_erfassen(
                &h,
                &NeuerUmsatz {
                    konto_id: konto,
                    datum: tag,
                    betrag: -c(euro),
                    gegenpartei: wer,
                    verwendungszweck: "",
                    stufe: Stufe::Gebucht,
                    quelle: "test",
                    kategorie: None,
                },
            )
            .unwrap();
            h.conn
                .execute(
                    "UPDATE umsatz SET kategorie_id = 9010 WHERE id = ?1",
                    rusqlite::params![id],
                )
                .unwrap();
            id
        };
        let beitrag = buchen(date!(2026 - 12 - 03), 60, "Sportverein Beispiel");
        buchen(date!(2026 - 12 - 04), 50, "Kino Beispiel");
        abgleich::zuordnen(&h, fest, m(2026, 12), beitrag).unwrap();
        let p = posten_laden(&h, budget).unwrap();
        // Am 10.12.: nur das Kino zählt – linear 50 € × 21 ÷ 10 = 105 €, zusammen 155 €.
        let hr = fuer_posten(&h, &p, date!(2026 - 12 - 10))
            .unwrap()
            .expect("Hochrechnung");
        assert_eq!(hr.kennzahl.betrag.cent, 15500);
        assert_eq!(
            hr.kennzahl.schluessel,
            format!("plan:2026-12:posten:{budget}:hochrechnung")
        );
        assert_eq!(hr.text, "Bei diesem Tempo: etwa 155 € von 200 €");
        assert!(!hr.ueber_schwelle && hr.hinweis.is_none());
        // Der feste Posten selbst hat nie eine Hochrechnung.
        let f = posten_laden(&h, fest).unwrap();
        assert_eq!(fuer_posten(&h, &f, date!(2026 - 12 - 10)).unwrap(), None);
        // Vor dem 5. nichts; mit Einstellung „ab dem 3.“ schon am 4.
        assert_eq!(fuer_posten(&h, &p, date!(2026 - 12 - 04)).unwrap(), None);
        einstellungen::setzen(&h, EINSTELLUNG_AB_TAG, "3").unwrap();
        // 50 € × 27 ÷ 4 = 337,50 € → 387,50 €: weit über 200 € + 10 %.
        let hr = fuer_posten(&h, &p, date!(2026 - 12 - 04)).unwrap().unwrap();
        assert_eq!(hr.kennzahl.betrag.cent, 38750);
        assert!(hr.ueber_schwelle);
        assert_eq!(
            hr.hinweis.as_deref(),
            Some("voraussichtlich etwa 188 € über dem Budget")
        );
        // Schwelle 100 %: 387,50 € sind nicht mehr als 400 €.
        einstellungen::setzen(&h, EINSTELLUNG_SCHWELLE, "100").unwrap();
        assert!(
            !fuer_posten(&h, &p, date!(2026 - 12 - 04))
                .unwrap()
                .unwrap()
                .ueber_schwelle
        );
        // Im Monatsblatt steht dieselbe Kennzahl an der Budget-Zeile – und nur im laufenden Monat.
        let blatt =
            crate::plan::blatt::monatsblatt(&h, m(2026, 12), date!(2026 - 12 - 04)).unwrap();
        let zeile = blatt
            .gruppen
            .iter()
            .flat_map(|g| &g.zeilen)
            .find(|z| z.posten_id == budget)
            .unwrap();
        assert_eq!(zeile.hochrechnung.as_ref(), Some(&hr_neu(&h, &p)));
        let vormonat =
            crate::plan::blatt::monatsblatt(&h, m(2026, 11), date!(2026 - 12 - 04)).unwrap();
        assert!(
            vormonat
                .gruppen
                .iter()
                .flat_map(|g| &g.zeilen)
                .all(|z| z.hochrechnung.is_none())
        );
    }

    fn hr_neu(h: &Haushalt, p: &Planposten) -> Hochrechnung {
        fuer_posten(h, p, date!(2026 - 12 - 04)).unwrap().unwrap()
    }
}
