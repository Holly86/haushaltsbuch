//! Die Suche nach Funden – fest gerechnet, ohne KI. Jede Regel steht hier und in
//! `docs/ENTSCHEIDUNGEN.md`; die Schwellen sind Einstellungen (`ki.analyse_…`).
//!
//! Zahlenquellen sind die Stellen, die diese Zahlen auch sonst rechnen: Summen je Bereich aus
//! [`crate::kategorien::summen`] (wie Auswertungen und Monatsblatt), Preiserhöhungen aus dem
//! Wächter, Fristen aus [`crate::kalender_export::termine`], Energie aus
//! [`crate::energie::hochrechnung`], Kontostände aus [`crate::prognose`].
//!
//! **Nichts doppelt:** Was schon als offener Punkt in „Zu erledigen“ steht (Preiserhöhung des
//! Wächters, Abweichung der Energie-Hochrechnung, Engpass, Frist mit demselben Tag), wird hier
//! nicht noch einmal gemeldet.

use super::{
    Art, EINSTELLUNG_AUSREISSER, EINSTELLUNG_FRISTEN, EINSTELLUNG_MINDESTENS, EINSTELLUNG_PUFFER,
    EINSTELLUNG_TREND, Fund, FundKennzahl, Sprung, Thema, Zahl, Zeile, betrag, wert,
    zahl_einstellung,
};
use crate::auswertung::abfrage::{self, Abfrage, Darstellung, Gruppe, Kennzahl as AbfrageKennzahl};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::kategorien::summen::{self, Filter};
use crate::kategorien::{self, Kategorie};
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Haushalt, aufgaben, energie, kalender_export, prognose, waechter};
use std::collections::HashMap;
use time::Duration;

/// Ausreißer im Monat: verglichen wird mit bis zu so vielen Monaten davor …
pub const VERGLEICH_MONATE: i32 = 6;
/// … und mindestens so vielen.
pub const VERGLEICH_MINDESTENS: usize = 3;
/// Trend: Der Wert muss sich über die Monate um mindestens so viel Prozent des ersten ändern.
pub const TREND_PROZENT: i64 = 20;
/// Ungewöhnliche Buchung: die letzten so vielen Tage (heute eingeschlossen).
pub const BUCHUNG_TAGE: i64 = 30;
/// Ungewöhnliche Buchung: mindestens so viele frühere Buchungen im Bereich zum Vergleichen …
pub const BUCHUNG_VERGLEICH_AB: usize = 5;
/// … und mindestens das So-vielfache des mittleren Betrags.
pub const BUCHUNG_FAKTOR: i64 = 3;
/// Bereich bis Jahresende: Hinweis ab so viel Prozent des Vorjahrs.
pub const BEREICH_PROZENT: i64 = 120;
/// Bereich bis Jahresende: frühestens nach so vielen abgeschlossenen Monaten des Jahres.
pub const BEREICH_AB_MONATEN: i32 = 3;
/// Höchstens so viele Funde je Art (die deutlichsten).
pub const JE_ART: usize = 3;
/// Kontostand: Bleiben bis zum Monatsende weniger Tage, gilt das Ende des Folgemonats.
pub const STAND_MINDESTENS_TAGE: i64 = 7;

struct Regeln {
    mindestens: i64,
    ausreisser_prozent: i64,
    trend_monate: i32,
    fristen_tage: i64,
    puffer: i64,
}

fn regeln(h: &Haushalt) -> Ergebnis<Regeln> {
    Ok(Regeln {
        mindestens: zahl_einstellung(h, EINSTELLUNG_MINDESTENS, 0, 10_000_000)?,
        ausreisser_prozent: zahl_einstellung(h, EINSTELLUNG_AUSREISSER, 101, 1000)?,
        trend_monate: zahl_einstellung(h, EINSTELLUNG_TREND, 2, 11)? as i32,
        fristen_tage: zahl_einstellung(h, EINSTELLUNG_FRISTEN, 1, 365)?,
        puffer: zahl_einstellung(h, EINSTELLUNG_PUFFER, 0, 100_000_000)?,
    })
}

fn euro(cent: i64) -> String {
    Cent::new(cent).anzeigen()
}

/// Schritt 10 · B2b: Schätzungen in ganzen Euro („180 €“) – im Satz steht „etwa“ davor, der
/// centgenaue Wert bleibt im Rechenweg.
fn rund(cent: i64) -> String {
    Cent::new(cent).anzeigen_euro()
}

/// Kennzahl einer Schätzung: „etwa 180 €“ (der genaue Wert bleibt in `cent`).
fn etwa(cent: i64) -> crate::geld::BetragAnzeige {
    crate::geld::BetragAnzeige::etwa(Cent::new(cent))
}

fn zahl(name: impl Into<String>, wert: impl Into<String>) -> Zahl {
    Zahl {
        name: name.into(),
        wert: wert.into(),
    }
}

fn thema(frage: String, abfrage: Abfrage) -> Thema {
    Thema { frage, abfrage }
}

fn zeile(text: impl Into<String>, cent: i64) -> Zeile {
    Zeile {
        text: text.into(),
        betrag: betrag(Cent::new(cent)),
    }
}

/// Kaufmännisch gerundeter Durchschnitt ganzer Cent.
pub(crate) fn durchschnitt(werte: &[i64]) -> i64 {
    let n = werte.len() as i64;
    if n == 0 {
        return 0;
    }
    let summe: i64 = werte.iter().sum();
    (2 * summe + n).div_euclid(2 * n)
}

/// Mittlerer Wert (Median); bei gerader Anzahl der kaufmännisch gerundete Durchschnitt der beiden mittleren.
pub(crate) fn median(werte: &[i64]) -> i64 {
    let mut w = werte.to_vec();
    w.sort_unstable();
    match w.len() {
        0 => 0,
        n if n % 2 == 1 => w[n / 2],
        n => durchschnitt(&[w[n / 2 - 1], w[n / 2]]),
    }
}

/// Die Ausgaben-Bereiche (Hauptkategorien) mit ihren Ausgaben je Monat, als Größe über null.
struct Bereiche {
    /// Hauptkategorien mit Richtung „ausgabe“.
    kategorien: Vec<Kategorie>,
    /// (Kategorie, Monat) → Ausgaben in Cent (netto; Erstattungen senken sie).
    werte: HashMap<(i64, Monat), i64>,
    /// Ab diesem Monat liegen die Daten vollständig vor.
    erster_voller: Option<Monat>,
}

impl Bereiche {
    fn laden(h: &Haushalt, heute: Tag, monate: i32) -> Ergebnis<Bereiche> {
        let kategorien: Vec<Kategorie> = kategorien::alle(h)?
            .into_iter()
            .filter(|k| {
                k.eltern_id.is_none()
                    && k.richtung == "ausgabe"
                    && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG)
            })
            .collect();
        let jetzt = Monat::von(heute);
        let mut werte = HashMap::new();
        for n in 1..=monate {
            let m = jetzt.plus(-n);
            for s in summen::je_kategorie(h, &Filter::zeitraum(m.erster(), m.letzter()))? {
                if let Some(id) = s.kategorie_id
                    && kategorien.iter().any(|k| k.id == id)
                {
                    werte.insert((id, m), -s.kennzahl.betrag.cent);
                }
            }
        }
        // Ein Monat ist vollständig, wenn die Daten spätestens an seinem ersten Tag beginnen.
        let erster_voller = crate::berichte::jahr::daten_ab(h)?.map(|ab| {
            let m = Monat::von(ab);
            // Der Anfangssaldo steht am Tag vor dem ersten Umsatz: Beginn am Monatsletzten zählt
            // den Folgemonat ganz.
            if ab <= m.erster() { m } else { m.plus(1) }
        });
        Ok(Bereiche {
            kategorien,
            werte,
            erster_voller,
        })
    }

    fn voll(&self, m: Monat) -> bool {
        self.erster_voller.is_some_and(|e| m >= e)
    }

    fn wert(&self, kategorie: i64, m: Monat) -> i64 {
        self.werte.get(&(kategorie, m)).copied().unwrap_or(0)
    }
}

fn kennung(k: &Kategorie) -> String {
    k.kennung.clone().unwrap_or_else(|| format!("id{}", k.id))
}

/// „Ausgaben für diesen Bereich je Monat“ – die Auswertung hinter Ausreißer, Trend und Prognose.
fn verlauf_abfrage(k: &Kategorie, zeitraum: &str) -> Abfrage {
    let mut a = Abfrage::neu(AbfrageKennzahl::Ausgaben, Gruppe::Monat);
    a.zeitraum = zeitraum.into();
    a.kategorien = vec![abfrage::kategorie_wert(k)];
    a.darstellung = Some(Darstellung::Balken);
    a
}

fn verlauf_frage(k: &Kategorie) -> String {
    format!("Wie haben sich die Ausgaben für {} entwickelt?", k.name)
}

// ── Ausreißer im Monat ──────────────────────────────────────────────────────

fn ausreisser_monat(b: &Bereiche, heute: Tag, r: &Regeln) -> Vec<Fund> {
    let letzter = Monat::von(heute).plus(-1);
    if !b.voll(letzter) {
        return Vec::new();
    }
    let vergleich: Vec<Monat> = (1..=VERGLEICH_MONATE)
        .map(|n| letzter.plus(-n))
        .filter(|m| b.voll(*m))
        .collect();
    if vergleich.len() < VERGLEICH_MINDESTENS {
        return Vec::new();
    }
    let mut funde: Vec<(i64, Fund)> = Vec::new();
    for k in &b.kategorien {
        let ist = b.wert(k.id, letzter);
        let frueher: Vec<i64> = vergleich.iter().map(|m| b.wert(k.id, *m)).collect();
        // Üblich ist der mittlere Monat (Median): Eine einzelne große Anschaffung in den Monaten
        // davor verschiebt ihn nicht.
        let ueblich = median(&frueher);
        let mehr = ist - ueblich;
        if ueblich <= 0 || mehr < r.mindestens.max(1) || ist * 100 < ueblich * r.ausreisser_prozent
        {
            continue;
        }
        let spanne = format!(
            "{} bis {}",
            vergleich.last().map(|m| m.titel()).unwrap_or_default(),
            vergleich[0].titel()
        );
        funde.push((
            mehr,
            Fund {
                schluessel: format!("ausreisser.monat:{}:{}", kennung(k), letzter.text()),
                art: Art::AusreisserMonat.kennung().into(),
                titel: format!("{}: im {} mehr als üblich", k.name, letzter.name()),
                text: format!(
                    "Im {} lagen die Ausgaben für {} bei {}. Üblich sind {} (mittlerer Monat, {}).",
                    letzter.titel(),
                    k.name,
                    euro(ist),
                    euro(ueblich),
                    spanne
                ),
                worum: format!("{} im {}", k.name, letzter.titel()),
                kennzahl: FundKennzahl {
                    schluessel: format!(
                        "analyse:ausreisser.monat:{}:{}",
                        kennung(k),
                        letzter.text()
                    ),
                    titel: "Mehr als üblich".into(),
                    betrag: betrag(Cent::new(mehr)),
                    rechenweg: vec![
                        zeile(format!("{} im {}", k.name, letzter.titel()), ist),
                        zeile(
                            format!(
                                "Üblich: mittlerer Wert aus {} Monaten ({spanne})",
                                vergleich.len()
                            ),
                            -ueblich,
                        ),
                    ],
                },
                zahlen: vec![
                    zahl(letzter.titel(), euro(ist)),
                    zahl("üblich", euro(ueblich)),
                    zahl("mehr als üblich", euro(mehr)),
                ],
                sprung: Sprung::auswertung(verlauf_abfrage(k, "letzte_12_monate")),
                gewicht: 55 + (mehr / 2500).min(20),
                ton: "info".into(),
                thema: Some(thema(
                    verlauf_frage(k),
                    verlauf_abfrage(k, "letzte_12_monate"),
                )),
            },
        ));
    }
    spitze(funde)
}

/// Die deutlichsten zuerst, höchstens [`JE_ART`].
fn spitze(mut funde: Vec<(i64, Fund)>) -> Vec<Fund> {
    funde.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.schluessel.cmp(&b.1.schluessel)));
    funde.into_iter().take(JE_ART).map(|(_, f)| f).collect()
}

// ── Trends ──────────────────────────────────────────────────────────────────

fn trends(b: &Bereiche, heute: Tag, r: &Regeln) -> Vec<Fund> {
    let letzter = Monat::von(heute).plus(-1);
    // n Monate in Folge höher (oder niedriger) als der Monat davor: n + 1 Monate, alle vollständig.
    let monate: Vec<Monat> = (0..=r.trend_monate)
        .rev()
        .map(|n| letzter.plus(-n))
        .collect();
    if !monate.iter().all(|m| b.voll(*m)) {
        return Vec::new();
    }
    let mut funde: Vec<(i64, Fund)> = Vec::new();
    for k in &b.kategorien {
        let werte: Vec<i64> = monate.iter().map(|m| b.wert(k.id, *m)).collect();
        if werte.iter().any(|w| *w <= 0) {
            continue;
        }
        let steigt = werte.windows(2).all(|w| w[1] > w[0]);
        let faellt = werte.windows(2).all(|w| w[1] < w[0]);
        if !steigt && !faellt {
            continue;
        }
        let (erster, neuester) = (werte[0], werte[werte.len() - 1]);
        let unterschied = (neuester - erster).abs();
        if unterschied < r.mindestens.max(1) || unterschied * 100 < erster * TREND_PROZENT {
            continue;
        }
        let richtung = if steigt { "auf" } else { "ab" };
        let wort = if steigt { "gestiegen" } else { "gesunken" };
        let mut rechenweg: Vec<Zeile> = vec![zeile(
            format!("{} im {}", k.name, letzter.titel()),
            neuester,
        )];
        rechenweg.push(zeile(
            format!("{} im {}", k.name, monate[0].titel()),
            -erster,
        ));
        for (m, w) in monate.iter().zip(&werte).skip(1).take(werte.len() - 2) {
            rechenweg.push(Zeile {
                text: format!("Zum Vergleich: {}", m.titel()),
                betrag: wert(*w, euro(*w)),
            });
        }
        let mut zahlen: Vec<Zahl> = monate
            .iter()
            .zip(&werte)
            .map(|(m, w)| zahl(m.titel(), euro(*w)))
            .collect();
        zahlen.push(zahl("Monate in Folge", r.trend_monate.to_string()));
        zahlen.push(zahl(
            if steigt { "Anstieg" } else { "Rückgang" },
            euro(unterschied),
        ));
        funde.push((
            unterschied,
            Fund {
                schluessel: format!("trend:{}:{richtung}:{}", kennung(k), letzter.text()),
                art: Art::Trend.kennung().into(),
                titel: format!(
                    "{}: {} Monate in Folge {wort}",
                    k.name, r.trend_monate
                ),
                text: format!(
                    "Die Ausgaben für {} sind {} Monate in Folge {wort}: von {} im {} auf {} im {}.",
                    k.name,
                    r.trend_monate,
                    euro(erster),
                    monate[0].titel(),
                    euro(neuester),
                    letzter.titel()
                ),
                worum: format!("{} seit {}", k.name, monate[0].titel()),
                kennzahl: FundKennzahl {
                    schluessel: format!("analyse:trend:{}:{richtung}:{}", kennung(k), letzter.text()),
                    titel: if steigt { "Anstieg" } else { "Rückgang" }.into(),
                    betrag: betrag(Cent::new(neuester - erster)),
                    rechenweg,
                },
                zahlen,
                sprung: Sprung::auswertung(verlauf_abfrage(k, "letzte_6_monate")),
                gewicht: if steigt { 50 + (unterschied / 5000).min(15) } else { 30 },
                ton: if steigt { "info" } else { "gut" }.into(),
                thema: Some(thema(verlauf_frage(k), verlauf_abfrage(k, "letzte_6_monate"))),
            },
        ));
    }
    spitze(funde)
}

// ── Ungewöhnliche Buchung ───────────────────────────────────────────────────

fn ausreisser_buchung(h: &Haushalt, heute: Tag, r: &Regeln) -> Ergebnis<Vec<Fund>> {
    let fenster_ab = heute - Duration::days(BUCHUNG_TAGE - 1);
    let vergleich_ab = fenster_ab - Duration::days(365);
    let a = summen::auswaehlen(h, &Filter::zeitraum(vergleich_ab, heute))?;
    // Nur ganze Ausgaben-Buchungen: keine Umbuchung, nicht aufgeteilt, keine verbundene Gutschrift.
    let ausgaben: Vec<&summen::Posten> = a
        .posten
        .iter()
        .filter(|p| {
            !p.umbuchung
                && p.teil == 0
                && p.erstattung.is_none()
                && p.betrag.ist_negativ()
                && p.haupt_id.is_some()
        })
        .collect();
    let umsatz = |id: i64| a.umsaetze.iter().find(|u| u.id == id);
    let mut funde: Vec<(i64, String, Fund)> = Vec::new();
    for p in ausgaben.iter().filter(|p| p.datum >= fenster_ab) {
        let Some(u) = umsatz(p.umsatz_id) else {
            continue;
        };
        let Some(k) = a
            .kategorien
            .iter()
            .find(|k| Some(k.id) == p.haupt_id && k.richtung == "ausgabe")
        else {
            continue;
        };
        let cent = -p.betrag.als_cent();
        let frueher: Vec<i64> = ausgaben
            .iter()
            .filter(|x| x.haupt_id == p.haupt_id && x.datum < fenster_ab)
            .map(|x| -x.betrag.als_cent())
            .collect();
        if frueher.len() < BUCHUNG_VERGLEICH_AB {
            continue;
        }
        let ueblich = median(&frueher);
        if ueblich <= 0 || cent < ueblich * BUCHUNG_FAKTOR || cent - ueblich < r.mindestens.max(1) {
            continue;
        }
        // Keine Einzelausgabe: Dieselbe Gegenpartei bekam denselben Betrag schon einmal
        // (Miete, Beitrag, Rate).
        let gegen = kategorien::normal(&u.gegenpartei);
        let wiederkehrend = ausgaben.iter().any(|x| {
            x.umsatz_id != p.umsatz_id
                && x.betrag == p.betrag
                && umsatz(x.umsatz_id).is_some_and(|y| kategorien::normal(&y.gegenpartei) == gegen)
        });
        if wiederkehrend {
            continue;
        }
        let name = if u.gegenpartei.trim().is_empty() {
            "ohne Gegenpartei".to_string()
        } else {
            u.gegenpartei.trim().to_string()
        };
        funde.push((
            cent - ueblich,
            gegen,
            Fund {
                schluessel: format!("ausreisser.buchung:u{}", u.id),
                art: Art::AusreisserBuchung.kennung().into(),
                titel: format!("{}: ungewöhnlich große Buchung", k.name),
                text: format!(
                    "Am {} gingen {} an „{name}“ ({}). Üblich sind in diesem Bereich {} je Buchung.",
                    datum::anzeigen(p.datum),
                    euro(cent),
                    k.name,
                    euro(ueblich)
                ),
                worum: format!("Buchung an „{name}“ ({})", k.name),
                kennzahl: FundKennzahl {
                    schluessel: format!("analyse:ausreisser.buchung:u{}", u.id),
                    titel: "Mehr als üblich".into(),
                    betrag: betrag(Cent::new(cent - ueblich)),
                    rechenweg: vec![
                        zeile(
                            format!("Buchung am {} an „{name}“", datum::anzeigen(p.datum)),
                            cent,
                        ),
                        zeile(
                            format!(
                                "Üblich in {}: mittlerer Betrag aus {} Buchungen der zwölf Monate davor",
                                k.name,
                                frueher.len()
                            ),
                            -ueblich,
                        ),
                    ],
                },
                zahlen: vec![
                    zahl("Buchung", euro(cent)),
                    zahl("am", datum::anzeigen(p.datum)),
                    zahl("üblich je Buchung", euro(ueblich)),
                    zahl("mehr als üblich", euro(cent - ueblich)),
                ],
                sprung: Sprung::seite("geld", Some("buchungen"), Some(u.id)),
                gewicht: 55 + ((cent / ueblich - BUCHUNG_FAKTOR) * 5).clamp(0, 20),
                ton: "info".into(),
                thema: None,
            },
        ));
    }
    // Je Gegenpartei höchstens eine – die größte.
    funde.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.schluessel.cmp(&b.2.schluessel)));
    let mut gesehen: Vec<String> = Vec::new();
    let mut einzeln = Vec::new();
    for (mehr, gegen, fund) in funde {
        if !gesehen.contains(&gegen) {
            gesehen.push(gegen);
            einzeln.push((mehr, fund));
        }
    }
    Ok(spitze(einzeln))
}

// ── Preiserhöhungen ─────────────────────────────────────────────────────────

fn preise(h: &Haushalt, heute: Tag, r: &Regeln) -> Ergebnis<Vec<Fund>> {
    let seit = heute - Duration::days(365);
    let hinweise: Vec<(waechter::Hinweis, Cent)> = waechter::alle_hinweise(h)?
        .into_iter()
        .filter(|w| w.art == waechter::HinweisArt::Preis && w.datum >= seit && w.datum <= heute)
        .filter_map(|w| {
            let mehr = Cent::new(w.neu?.als_cent() - w.alt?.als_cent());
            let im_jahr = waechter::mehrkosten_im_jahr(mehr, w.abstand_monate.unwrap_or(0));
            (im_jahr > Cent::NULL).then_some((w, im_jahr))
        })
        .collect();
    // Nicht doppelt: Steht jede dieser Erhöhungen noch als offener Punkt in „Zu erledigen“, ist
    // dort alles gesagt. Die Summe ist erst eine eigene Aussage, wenn mindestens eine erledigt ist
    // oder mehrere zusammenkommen.
    let alle_offen = hinweise.iter().all(|(w, _)| w.aufgabe_id.is_some());
    if hinweise.is_empty() || (alle_offen && hinweise.len() < 2) {
        return Ok(Vec::new());
    }
    let summe: i64 = hinweise.iter().map(|(_, c)| c.als_cent()).sum();
    if summe < r.mindestens.max(1) {
        return Ok(Vec::new());
    }
    let hoechste = hinweise.iter().map(|(w, _)| w.id).max().unwrap_or(0);
    let anzahl = hinweise.len();
    let wort = if anzahl == 1 {
        "1 Preiserhöhung".to_string()
    } else {
        format!("{anzahl} Preiserhöhungen")
    };
    Ok(vec![Fund {
        schluessel: format!("preis:{anzahl}:{hoechste}"),
        art: Art::Preis.kennung().into(),
        titel: format!("{wort} in zwölf Monaten"),
        text: format!(
            "Seit dem {} hat der Wächter {wort} bemerkt. Zusammen kosten sie {} mehr im Jahr.",
            datum::anzeigen(seit),
            euro(summe)
        ),
        worum: "Preiserhöhungen wiederkehrender Zahlungen".into(),
        kennzahl: FundKennzahl {
            schluessel: format!("analyse:preis:{anzahl}:{hoechste}"),
            titel: "Mehrkosten im Jahr".into(),
            betrag: betrag(Cent::new(summe)),
            rechenweg: hinweise
                .iter()
                .map(|(w, im_jahr)| {
                    zeile(
                        format!(
                            "{} seit {} ({} statt {})",
                            w.gegenpartei,
                            datum::anzeigen(w.datum),
                            w.neu.map(|c| c.anzeigen()).unwrap_or_default(),
                            w.alt.map(|c| c.anzeigen()).unwrap_or_default()
                        ),
                        im_jahr.als_cent(),
                    )
                })
                .collect(),
        },
        zahlen: vec![
            zahl("Preiserhöhungen", anzahl.to_string()),
            zahl("seit", datum::anzeigen(seit)),
            zahl("Mehrkosten im Jahr", euro(summe)),
        ],
        sprung: Sprung::seite("vertraege", Some("wächter"), None),
        gewicht: 50 + (summe / 5000).min(20),
        ton: "info".into(),
        thema: None,
    }])
}

// ── Fristen ─────────────────────────────────────────────────────────────────

fn tage_text(tage: i64) -> String {
    match tage {
        0 => "heute".into(),
        1 => "noch 1 Tag".into(),
        n => format!("noch {n} Tage"),
    }
}

fn fristen(h: &Haushalt, heute: Tag, r: &Regeln) -> Ergebnis<Vec<Fund>> {
    use kalender_export::Art as T;
    let bis = heute + Duration::days(r.fristen_tage);
    let termine = kalender_export::termine(
        h,
        heute,
        bis,
        &[T::Kuendigung, T::Vertragsende, T::Steuer, T::Besitz],
    )?;
    // Nicht doppelt: Ein offener Punkt in „Zu erledigen“ mit derselben Frist sagt es schon.
    let schon: Vec<Tag> = aufgaben::offene(h)?
        .into_iter()
        .filter_map(|a| a.faellig)
        .collect();
    Ok(termine
        .into_iter()
        .filter(|t| !schon.contains(&t.tag))
        .take(JE_ART)
        .map(|t| {
            let tage = (t.tag - heute).whole_days();
            let sprung = match t.art {
                T::Steuer => Sprung::seite("steuern", None, None),
                T::Besitz => Sprung::seite("besitz", Some("gegenstände"), None),
                _ => Sprung::seite("vertraege", Some("verträge"), None),
            };
            // Die Titel der Termine sind für den Kalendertag geschrieben („… bis heute“); hier
            // steht der Tag selbst.
            let tag_text = datum::anzeigen(t.tag);
            let titel = t
                .titel
                .replace(" bis heute", &format!(" bis {tag_text}"))
                .replace(" spätestens heute", &format!(" spätestens am {tag_text}"));
            // Der Titel nennt die Sache; der Text die Zeit (und den Tag, wenn der Titel ihn nicht hat).
            let zeit = {
                let mut z = tage_text(tage);
                if let Some(erstes) = z.get(..1) {
                    z = format!("{}{}", erstes.to_uppercase(), &z[1..]);
                }
                if titel == t.titel && tage > 0 {
                    format!("Am {tag_text} – {}", tage_text(tage))
                } else {
                    z
                }
            };
            Fund {
                schluessel: format!("frist:{}:{}", t.kennung, datum::iso(t.tag)),
                art: Art::Frist.kennung().into(),
                titel: titel.clone(),
                text: format!(
                    "{zeit}.{}",
                    if t.beschreibung.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", t.beschreibung)
                    }
                ),
                worum: titel,
                kennzahl: FundKennzahl {
                    schluessel: format!("analyse:frist:{}:{}", t.kennung, datum::iso(t.tag)),
                    titel: "Zeit bis zur Frist".into(),
                    betrag: wert(
                        tage,
                        match tage {
                            0 => "heute".to_string(),
                            1 => "1 Tag".to_string(),
                            n => format!("{n} Tage"),
                        },
                    ),
                    rechenweg: vec![
                        Zeile {
                            text: "Frist".into(),
                            betrag: wert(0, datum::anzeigen(t.tag)),
                        },
                        Zeile {
                            text: "Heute".into(),
                            betrag: wert(0, datum::anzeigen(heute)),
                        },
                    ],
                },
                zahlen: vec![
                    zahl("Frist", datum::anzeigen(t.tag)),
                    zahl("Tage bis dahin", tage.to_string()),
                ],
                sprung,
                gewicht: match tage {
                    0..=7 => 90,
                    8..=14 => 75,
                    15..=30 => 60,
                    _ => 45,
                },
                ton: if tage <= 14 { "achtung" } else { "info" }.into(),
                thema: None,
            }
        })
        .collect())
}

// ── Prognose: Energie ───────────────────────────────────────────────────────

fn energie_prognose(h: &Haushalt, heute: Tag, r: &Regeln) -> Ergebnis<Vec<Fund>> {
    let offen: Vec<String> = aufgaben::offene(h)?
        .into_iter()
        .map(|a| a.schluessel)
        .collect();
    let prozent = prognose::band::prozent(h)?;
    let mut funde = Vec::new();
    for z in energie::zaehler_liste(h)? {
        if heute > z.bis {
            continue; // Zeitraum vorbei: jetzt zählt die echte Abrechnung
        }
        let Ok(hr) = energie::hochrechnung(h, &z)? else {
            continue;
        };
        let nachzahlung = -hr.ergebnis.als_cent();
        if nachzahlung < r.mindestens.max(1) {
            continue;
        }
        // Nicht doppelt: Eine deutliche Abweichung steht schon in „Zu erledigen“.
        if offen.contains(&format!(
            "energie:abweichung:{}:{}",
            z.id,
            datum::iso(z.bis)
        )) {
            continue;
        }
        // Spanne: Unsicher ist nur der Verbrauch, der noch nicht abgelesen ist. Sein Anteil an den
        // Kosten, mal dem Prozentwert der Prognose-Spanne (ganze Cent, kaufmännisch gerundet).
        let rest = (hr.verbrauch_gesamt - hr.verbrauch_bisher).max(0) as i128;
        let gesamt = hr.verbrauch_gesamt.max(1) as i128;
        let teiler = gesamt * 100;
        let spanne = ((hr.kosten.als_cent() as i128 * rest * prozent as i128 * 2 + teiler)
            / (2 * teiler)) as i64;
        let (von, bis) = ((nachzahlung - spanne).max(0), nachzahlung + spanne);
        let name = if z.name.trim().is_empty() {
            energie::art_klartext(&z.art).to_string()
        } else {
            z.name.clone()
        };
        funde.push(Fund {
            schluessel: format!("prognose.energie:{}:{}", z.id, datum::iso(z.bis)),
            art: Art::PrognoseEnergie.kennung().into(),
            titel: format!("{name}: Nachzahlung zu erwarten"),
            text: format!(
                "Bei gleichem Verbrauch kommt zur Abrechnung am {} eine Nachzahlung von etwa {} ({} bis {}).",
                datum::anzeigen(z.bis),
                rund(nachzahlung),
                rund(von),
                rund(bis)
            ),
            worum: format!("{name}, Abrechnung zum {}", datum::anzeigen(z.bis)),
            kennzahl: FundKennzahl {
                schluessel: format!("analyse:prognose.energie:{}:{}", z.id, datum::iso(z.bis)),
                titel: "Voraussichtliche Nachzahlung".into(),
                betrag: etwa(nachzahlung),
                rechenweg: vec![
                    zeile(
                        format!("Voraussichtliche Kosten bis {}", datum::anzeigen(z.bis)),
                        hr.kosten.als_cent(),
                    ),
                    zeile("Abschläge im Zeitraum", -hr.abschlaege.als_cent()),
                    Zeile {
                        text: format!(
                            "Spanne: ± {prozent} % auf die Kosten des noch nicht abgelesenen Verbrauchs"
                        ),
                        betrag: wert(spanne, format!("± {}", euro(spanne))),
                    },
                ],
            },
            zahlen: vec![
                zahl("Abrechnung am", datum::anzeigen(z.bis)),
                zahl("voraussichtliche Nachzahlung", rund(nachzahlung)),
                zahl("mindestens", rund(von)),
                zahl("höchstens", rund(bis)),
            ],
            sprung: Sprung::seite("besitz", Some("energie"), None),
            gewicht: 65 + (nachzahlung / 5000).min(20),
            ton: "achtung".into(),
            thema: None,
        });
    }
    funde.truncate(JE_ART);
    Ok(funde)
}

// ── Prognose: tiefster Kontostand ───────────────────────────────────────────

/// Bis wann geschaut wird: Ende des laufenden Monats; sind es bis dahin weniger als
/// [`STAND_MINDESTENS_TAGE`] Tage, das Ende des Folgemonats.
pub(crate) fn stand_bis(heute: Tag) -> Tag {
    let ende = Monat::von(heute).letzter();
    if (ende - heute).whole_days() < STAND_MINDESTENS_TAGE {
        Monat::von(heute).plus(1).letzter()
    } else {
        ende
    }
}

fn tiefster_stand(h: &Haushalt, heute: Tag, r: &Regeln) -> Ergebnis<Vec<Fund>> {
    // Nicht doppelt: Ein Engpass steht schon in „Zu erledigen“ (mit Vorschlag zur Umbuchung).
    if aufgaben::offene(h)?
        .iter()
        .any(|a| a.art == prognose::AUFGABE_ENGPASS)
    {
        return Ok(Vec::new());
    }
    let p = prognose::erstellen(h, heute)?;
    let bis = stand_bis(heute);
    let letzte = (bis - heute).whole_days().max(0) as usize;
    let mut funde: Vec<(i64, Fund)> = Vec::new();
    for k in p.konten.iter().filter(|k| k.art == "giro") {
        if k.sicher.is_empty() {
            continue;
        }
        let ende = letzte.min(k.sicher.len() - 1);
        // Der früheste Tag mit dem tiefsten Stand; heute selbst ist keine Prognose.
        let Some(stelle) = (1..=ende).min_by_key(|s| (k.sicher[*s], *s)) else {
            continue;
        };
        let tief = k.sicher[stelle].als_cent();
        let jetzt = k.sicher[0].als_cent();
        if tief >= r.puffer || tief >= jetzt {
            continue;
        }
        let am = p.tag(stelle);
        funde.push((
            r.puffer - tief,
            Fund {
                schluessel: format!("prognose.stand:{}:{}", k.konto_id, Monat::von(bis).text()),
                art: Art::PrognoseStand.kennung().into(),
                titel: format!("{}: wenig Luft bis {}", k.name, datum::anzeigen(bis)),
                text: format!(
                    "Der tiefste Stand von „{}“ bis zum {} liegt voraussichtlich bei etwa {} – am {}. Das ist weniger als der Puffer von {}.",
                    k.name,
                    datum::anzeigen(bis),
                    rund(tief),
                    datum::anzeigen(am),
                    euro(r.puffer)
                ),
                worum: format!("Tiefster Stand von „{}“ bis {}", k.name, datum::anzeigen(bis)),
                kennzahl: FundKennzahl {
                    schluessel: format!(
                        "analyse:prognose.stand:{}:{}",
                        k.konto_id,
                        Monat::von(bis).text()
                    ),
                    titel: format!("Tiefster Stand am {}", datum::anzeigen(am)),
                    betrag: etwa(tief),
                    rechenweg: vec![
                        zeile(format!("Stand von „{}“ am Ende von heute", k.name), jetzt),
                        zeile(
                            format!(
                                "Erwartete Zahlungen bis {} (mit Sicherheit gerechnet)",
                                datum::anzeigen(am)
                            ),
                            tief - jetzt,
                        ),
                    ],
                },
                zahlen: vec![
                    zahl("tiefster Stand", rund(tief)),
                    zahl("am", datum::anzeigen(am)),
                    zahl("bis", datum::anzeigen(bis)),
                    zahl("Puffer", euro(r.puffer)),
                ],
                sprung: Sprung::seite("geld", Some("vorschau"), None),
                gewicht: 70 + ((r.puffer - tief) / 10_000).min(15),
                ton: "achtung".into(),
                thema: Some(thema("Wie hat sich der Kontostand entwickelt?".into(), {
                    let mut a = Abfrage::neu(AbfrageKennzahl::Kontostand, Gruppe::Woche);
                    a.zeitraum = "letzte_3_monate".into();
                    a.konto = Some(k.konto_id);
                    a.darstellung = Some(Darstellung::Linie);
                    a
                })),
            },
        ));
    }
    Ok(spitze(funde))
}

// ── Prognose: Bereich bis Jahresende ────────────────────────────────────────

fn bereich_jahr(h: &Haushalt, b: &Bereiche, heute: Tag, r: &Regeln) -> Ergebnis<Vec<Fund>> {
    let jetzt = Monat::von(heute);
    let jahr = jetzt.jahr;
    let fertig = jetzt.monat as i32 - 1; // abgeschlossene Monate dieses Jahres
    let januar_vorjahr = Monat {
        jahr: jahr - 1,
        monat: 1,
    };
    if fertig < BEREICH_AB_MONATEN || !b.voll(januar_vorjahr) {
        return Ok(Vec::new());
    }
    let letzter = jetzt.plus(-1);
    let erster = Monat { jahr, monat: 1 };
    let summe = |von: Tag, bis: Tag| -> Ergebnis<HashMap<i64, i64>> {
        Ok(summen::je_kategorie(h, &Filter::zeitraum(von, bis))?
            .into_iter()
            .filter_map(|s| Some((s.kategorie_id?, -s.kennzahl.betrag.cent)))
            .collect())
    };
    let bisher = summe(erster.erster(), letzter.letzter())?;
    let vorjahr = summe(
        januar_vorjahr.erster(),
        Monat {
            jahr: jahr - 1,
            monat: 12,
        }
        .letzter(),
    )?;
    let rest_monate = 12 - fertig as i64;
    let prozent = prognose::band::prozent(h)?;
    let mut funde: Vec<(i64, Fund)> = Vec::new();
    for k in &b.kategorien {
        let ist = bisher.get(&k.id).copied().unwrap_or(0);
        let vj = vorjahr.get(&k.id).copied().unwrap_or(0);
        let letzte: Vec<i64> = (0..3).map(|n| b.wert(k.id, letzter.plus(-n))).collect();
        let je_monat = durchschnitt(&letzte);
        let rest = je_monat * rest_monate;
        let erwartet = ist + rest;
        let mehr = erwartet - vj;
        if vj <= 0 || mehr < 2 * r.mindestens.max(1) || erwartet * 100 < vj * BEREICH_PROZENT {
            continue;
        }
        let spanne = (2 * rest * prozent + 100).div_euclid(200);
        let vergleich = {
            let mut a = verlauf_abfrage(k, "dieses_jahr");
            a.vorjahr = true;
            a
        };
        funde.push((
            mehr,
            Fund {
                schluessel: format!("prognose.bereich:{}:{jahr}", kennung(k)),
                art: Art::PrognoseBereich.kennung().into(),
                titel: format!("{}: {jahr} voraussichtlich über dem Vorjahr", k.name),
                text: format!(
                    "Bei gleichem Tempo liegen die Ausgaben für {} am Jahresende bei etwa {} ({} bis {}). Im Vorjahr waren es {}.",
                    k.name,
                    rund(erwartet),
                    rund(erwartet - spanne),
                    rund(erwartet + spanne),
                    euro(vj)
                ),
                worum: format!("{} bis Ende {jahr}", k.name),
                kennzahl: FundKennzahl {
                    schluessel: format!("analyse:prognose.bereich:{}:{jahr}", kennung(k)),
                    titel: format!("Voraussichtlich im Jahr {jahr}"),
                    betrag: etwa(erwartet),
                    rechenweg: vec![
                        zeile(
                            format!("{} von Januar bis {}", k.name, letzter.titel()),
                            ist,
                        ),
                        zeile(
                            format!(
                                "Noch {rest_monate} Monate zu je {} (Durchschnitt der letzten drei Monate)",
                                euro(je_monat)
                            ),
                            rest,
                        ),
                        Zeile {
                            text: format!("Spanne: ± {prozent} % auf den noch offenen Teil"),
                            betrag: wert(spanne, format!("± {}", euro(spanne))),
                        },
                        Zeile {
                            text: format!("Zum Vergleich: {} im Jahr {}", k.name, jahr - 1),
                            betrag: wert(vj, euro(vj)),
                        },
                    ],
                },
                zahlen: vec![
                    zahl(format!("voraussichtlich {jahr}"), rund(erwartet)),
                    zahl("mindestens", rund(erwartet - spanne)),
                    zahl("höchstens", rund(erwartet + spanne)),
                    zahl(format!("Vorjahr {}", jahr - 1), euro(vj)),
                    zahl(format!("bisher bis {}", letzter.titel()), euro(ist)),
                ],
                sprung: Sprung::auswertung(vergleich.clone()),
                gewicht: 45 + (mehr / 10_000).min(15),
                ton: "info".into(),
                thema: Some(thema(
                    format!(
                        "Wie stehen die Ausgaben für {} im Vergleich zum Vorjahr?",
                        k.name
                    ),
                    vergleich,
                )),
            },
        ));
    }
    Ok(spitze(funde))
}

/// Alle Funde von heute, nach Gewicht (das wichtigste zuerst).
pub fn alle(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<Fund>> {
    let r = regeln(h)?;
    let monate = (VERGLEICH_MONATE + 1).max(r.trend_monate + 1);
    let b = Bereiche::laden(h, heute, monate)?;
    let mut funde = Vec::new();
    funde.extend(fristen(h, heute, &r)?);
    funde.extend(tiefster_stand(h, heute, &r)?);
    funde.extend(energie_prognose(h, heute, &r)?);
    funde.extend(ausreisser_buchung(h, heute, &r)?);
    funde.extend(ausreisser_monat(&b, heute, &r));
    funde.extend(trends(&b, heute, &r));
    funde.extend(preise(h, heute, &r)?);
    funde.extend(bereich_jahr(h, &b, heute, &r)?);
    funde.sort_by(|a, b| {
        b.gewicht
            .cmp(&a.gewicht)
            .then(a.schluessel.cmp(&b.schluessel))
    });
    Ok(funde)
}
