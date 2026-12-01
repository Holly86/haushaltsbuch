//! Die eine Rechenstelle für alle Zahlen einer Nebenkostenabrechnung: Fristen, nicht umlagefähige
//! Posten, möglicher Einwand, Plausibilität je m² und Jahr, Vorauszahlungen laut Buchungen.
//! Jede Zahl hat einen Rechenweg. Nichts wird geschätzt; fehlt eine Angabe, steht „vorläufig“ dabei.

use super::arten::{self, KABEL_TV_NICHT_MEHR_AB, Umlage};
use super::{Abrechnung, Posten, Vergleich};
use crate::besitz::fristen::monate_spaeter;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::suche::normalisieren;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::Serialize;
use time::Duration;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PostenBewertung {
    pub id: i64,
    pub bezeichnung: String,
    /// Kennung der Kostenart oder leer.
    pub art: String,
    pub art_titel: String,
    /// programm, hand, ki, vorschlag.
    pub art_herkunft: String,
    pub anteil: Cent,
    pub gesamt: Option<Cent>,
    pub schluessel: String,
    /// `ja`, `nein`, `teilweise` oder `unbekannt`.
    pub umlage: &'static str,
    /// Nicht umlagefähiger Teil des Anteils.
    pub nicht_umlagefaehig: Cent,
    pub grund: String,
    pub quelle: String,
    /// Kosten je m² und Jahr (nur mit Fläche und Zeitraum).
    pub je_qm_jahr: Option<Cent>,
    /// Vergleichswert je m² und Jahr aus der Einstellung.
    pub vergleich_je_qm_jahr: Option<Cent>,
    pub auffaellig: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Frist {
    pub titel: String,
    /// Fristende (steht für die Oberfläche fertig in `text`).
    #[serde(skip)]
    pub datum: Option<Tag>,
    /// Fertiger Satz zum Stand.
    pub text: String,
    /// `gut`, `achtung`, `info` oder `neutral`.
    pub ton: &'static str,
    pub rechenweg: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Einwand {
    /// Zeile im Rechenweg.
    pub text: String,
    pub betrag: Cent,
    /// Satz für den Brief.
    pub brieftext: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bewertung {
    pub posten: Vec<PostenBewertung>,
    pub abrechnungsfrist: Frist,
    pub einwandfrist_zeile: Frist,
    /// Letzter Tag für Einwände (12 Monate nach Zugang).
    pub einwandfrist: Option<Tag>,
    /// Abrechnung kam nach Ablauf der Abrechnungsfrist.
    pub verspaetet: bool,
    /// „Nachzahlung“ bzw. „Erstattung laut Abrechnung“.
    pub ergebnis: Option<Kennzahl>,
    pub einwand_kennzahl: Kennzahl,
    pub einwand: Cent,
    pub einwaende: Vec<Einwand>,
    pub vorauszahlungen_buchungen: Option<Kennzahl>,
    /// Weitere Hinweise (Plausibilität, Vorauszahlungen, unbekannte Arten …).
    pub hinweise: Vec<String>,
    /// Was noch fehlt (für „vorläufig“).
    pub fehlt: Vec<String>,
    /// Woher der Vergleich stammt.
    pub vergleich_text: String,
}

pub fn schluessel_ergebnis(id: i64) -> String {
    format!("nebenkosten_ergebnis:{id}")
}

pub fn schluessel_einwand(id: i64) -> String {
    format!("nebenkosten_einwand:{id}")
}

pub fn schluessel_vorauszahlungen(id: i64) -> String {
    format!("nebenkosten_vorauszahlungen:{id}")
}

/// Letzter Tag des Monats.
fn monatsende(tag: Tag) -> Tag {
    let letzter = tag.month().length(tag.year());
    tag.replace_day(letzter).expect("gültiger Tag")
}

/// Abrechnungsfrist: Ablauf des zwölften Monats nach Ende des Zeitraums (§ 556 Abs. 3 Satz 2 BGB).
pub fn abrechnungsfrist(bis: Tag) -> Tag {
    monatsende(monate_spaeter(bis, 12))
}

/// Einwandfrist: zwölf Monate nach Zugang (§ 556 Abs. 3 Satz 5 BGB), vorsichtig am selben Kalendertag.
pub fn einwandfrist(zugang: Tag) -> Tag {
    monate_spaeter(zugang, 12)
}

/// Tage im Zeitraum, beide Enden eingeschlossen.
fn tage(von: Tag, bis: Tag) -> i64 {
    (bis - von).whole_days() + 1
}

/// Cent je m² und Jahr, kaufmännisch gerundet. Fläche in Hundertstel m².
fn je_qm_jahr(anteil: Cent, flaeche: i64, tage: i64) -> Option<Cent> {
    if flaeche <= 0 || tage <= 0 {
        return None;
    }
    let zaehler = anteil.als_cent() as i128 * 100 * 365;
    let nenner = flaeche as i128 * tage as i128;
    Some(Cent::new(((2 * zaehler + nenner) / (2 * nenner)) as i64))
}

fn zeile(text: impl Into<String>, c: Cent) -> RechenZeile {
    RechenZeile {
        text: text.into(),
        betrag: c.into(),
    }
}

/// Buchungen, die erkennbar Nebenkosten-Vorauszahlungen an diesen Vermieter im Zeitraum sind.
pub fn vorauszahlungen_aus_buchungen(
    h: &Haushalt,
    a: &Abrechnung,
) -> Ergebnis<Vec<(Tag, Cent, String)>> {
    let (Some(von), Some(bis)) = (a.von, a.bis) else {
        return Ok(vec![]);
    };
    if a.vermieter.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut stmt = h.conn.prepare(
        "SELECT datum, betrag_cent, gegenpartei, verwendungszweck FROM umsatz
         WHERE betrag_cent < 0 AND datum >= ?1 AND datum <= ?2 AND gegenbuchung_id IS NULL
         ORDER BY datum, id",
    )?;
    let zeilen = stmt
        .query_map(params![datum::iso(von), datum::iso(bis)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(zeilen
        .into_iter()
        .filter(|(_, _, gegen, zweck)| {
            let text = normalisieren(&format!("{gegen} {zweck}"));
            crate::besitz::name_passt(&a.vermieter, gegen, zweck)
                && ["nebenkosten", "betriebskosten", "vorauszahlung"]
                    .iter()
                    .any(|w| text.contains(w))
        })
        .filter_map(|(tag, cent, gegen, _)| {
            Some((datum::lesen(&tag)?, Cent::new(cent).betrag(), gegen))
        })
        .collect())
}

/// Bewertet eine Abrechnung mit den Einstellungen und Buchungen des Haushalts.
pub fn bewerten(h: &Haushalt, a: &Abrechnung, heute: Tag) -> Ergebnis<Bewertung> {
    let posten = super::posten(h, a.id)?;
    let vergleich = super::vergleich(h)?;
    let vorlauf = super::zahl(h, "nebenkosten.vorlauf_tage")?;
    let buchungen = vorauszahlungen_aus_buchungen(h, a)?;
    Ok(berechnen(
        a, &posten, &vergleich, &buchungen, vorlauf, heute,
    ))
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Reine Rechnung ohne Datenbank (für Tests).
pub fn berechnen(
    a: &Abrechnung,
    posten: &[Posten],
    vergleich: &Vergleich,
    buchungen: &[(Tag, Cent, String)],
    vorlauf: i64,
    heute: Tag,
) -> Bewertung {
    let mut fehlt = Vec::new();
    let mut hinweise = Vec::new();
    let zeitraum_tage = match (a.von, a.bis) {
        (Some(v), Some(b)) if b >= v => Some(tage(v, b)),
        _ => None,
    };
    if a.vermieter.trim().is_empty() {
        fehlt.push("wer abrechnet".to_string());
    }
    if zeitraum_tage.is_none() {
        fehlt.push("Abrechnungszeitraum".into());
    }
    if a.zugang.is_none() {
        fehlt.push("Tag des Zugangs".into());
    }
    if a.flaeche.is_none() {
        fehlt.push("Wohnfläche".into());
    }
    if posten.is_empty() {
        fehlt.push("Posten".into());
    }

    // ── Fristen ──
    let (abrechnungsfrist_zeile, verspaetet) = match a.bis {
        Some(bis) => {
            let ende = abrechnungsfrist(bis);
            let mut rechenweg = vec![
                format!("Ende des Abrechnungszeitraums: {}", datum::anzeigen(bis)),
                format!(
                    "Abrechnen bis zum Ablauf des zwölften Monats danach (§ 556 Abs. 3 Satz 2 BGB): {}",
                    datum::anzeigen(ende)
                ),
            ];
            match a.zugang {
                Some(z) if z <= ende => {
                    rechenweg.push(format!("Zugang am {}: rechtzeitig", datum::anzeigen(z)));
                    (
                        Frist {
                            titel: "Abrechnungsfrist".into(),
                            datum: Some(ende),
                            text: format!("eingehalten (bis {})", datum::anzeigen(ende)),
                            ton: "gut",
                            rechenweg,
                        },
                        false,
                    )
                }
                Some(z) => {
                    rechenweg.push(format!(
                        "Zugang am {}: {} zu spät",
                        datum::anzeigen(z),
                        mehrzahl((z - ende).whole_days() as usize, "Tag", "Tage")
                    ));
                    rechenweg.push("Nach Ablauf der Frist darf der Vermieter keine Nachzahlung mehr verlangen, außer er hat die Verspätung nicht zu vertreten (§ 556 Abs. 3 Satz 3 BGB). Eine Erstattung bleibt bestehen.".into());
                    (
                        Frist {
                            titel: "Abrechnungsfrist".into(),
                            datum: Some(ende),
                            text: format!(
                                "versäumt – Frist war {}, keine Nachzahlung mehr",
                                datum::anzeigen(ende)
                            ),
                            ton: "achtung",
                            rechenweg,
                        },
                        true,
                    )
                }
                None => {
                    rechenweg.push("Zugang fehlt noch – bitte eintragen.".into());
                    (
                        Frist {
                            titel: "Abrechnungsfrist".into(),
                            datum: Some(ende),
                            text: format!("bis {} – Zugang fehlt", datum::anzeigen(ende)),
                            ton: "neutral",
                            rechenweg,
                        },
                        false,
                    )
                }
            }
        }
        None => (
            Frist {
                titel: "Abrechnungsfrist".into(),
                datum: None,
                text: "Zeitraum fehlt".into(),
                ton: "neutral",
                rechenweg: vec![
                    "Ohne Abrechnungszeitraum lässt sich die Frist nicht prüfen.".into(),
                ],
            },
            false,
        ),
    };

    let frist_einwand = a.zugang.map(einwandfrist);
    let einwandfrist_zeile = match (a.zugang, frist_einwand) {
        (Some(z), Some(ende)) => {
            let rechenweg = vec![
                format!("Zugang der Abrechnung: {}", datum::anzeigen(z)),
                format!(
                    "Einwände bis zum Ablauf des zwölften Monats danach (§ 556 Abs. 3 Satz 5 BGB): {}",
                    datum::anzeigen(ende)
                ),
                "Vorsichtig gerechnet bis zum selben Kalendertag. Die Frist gilt für eine formell ordnungsgemäße Abrechnung.".into(),
            ];
            let rest = (ende - heute).whole_days();
            let (text, ton) = match (a.einwand.as_deref(), a.einwand_am) {
                (Some("erhoben"), am) => (
                    format!(
                        "Einwand verschickt{}",
                        am.map(|t| format!(" am {}", datum::anzeigen(t))).unwrap_or_default()
                    ),
                    "gut",
                ),
                (Some(_), _) => ("kein Einwand".to_string(), "neutral"),
                _ if rest < 0 => (format!("abgelaufen am {}", datum::anzeigen(ende)), "neutral"),
                _ if rest == 0 => (format!("endet heute ({})", datum::anzeigen(ende)), "achtung"),
                _ => (
                    format!(
                        "bis {} · noch {}",
                        datum::anzeigen(ende),
                        mehrzahl(rest as usize, "Tag", "Tage")
                    ),
                    if rest <= vorlauf { "achtung" } else { "info" },
                ),
            };
            Frist {
                titel: "Einwandfrist".into(),
                datum: Some(ende),
                text,
                ton,
                rechenweg,
            }
        }
        _ => Frist {
            titel: "Einwandfrist".into(),
            datum: None,
            text: "Zugang fehlt".into(),
            ton: "neutral",
            rechenweg: vec!["Die Frist beginnt mit dem Tag, an dem die Abrechnung angekommen ist. Bitte eintragen.".into()],
        },
    };

    // ── Posten ──
    let werte = |k: &str| {
        vergleich
            .werte
            .iter()
            .find(|(x, _)| x == k)
            .map(|(_, w)| *w)
    };
    let mut bewertet = Vec::new();
    let mut unbekannt = 0;
    for p in posten {
        let art = arten::art(&p.art);
        let anteil_pos = Cent::new(p.anteil.als_cent().max(0));
        let (umlage, nicht, grund) = match art.map(|x| x.umlage) {
            None => {
                unbekannt += 1;
                (
                    "unbekannt",
                    Cent::NULL,
                    "Kostenart nicht erkannt – bitte zuordnen.".to_string(),
                )
            }
            Some(Umlage::Ja) => (
                "ja",
                Cent::NULL,
                art.map(|x| x.grund).unwrap_or_default().to_string(),
            ),
            Some(Umlage::Nein) => (
                "nein",
                anteil_pos,
                art.map(|x| x.grund).unwrap_or_default().to_string(),
            ),
            Some(Umlage::BisKabelStichtag) => match (a.von, a.bis) {
                (Some(_), Some(b)) if b < KABEL_TV_NICHT_MEHR_AB => (
                    "ja",
                    Cent::NULL,
                    "Zeitraum liegt vor dem 01.07.2024: damals noch umlagefähig.".to_string(),
                ),
                (Some(v), Some(_)) if v >= KABEL_TV_NICHT_MEHR_AB => (
                    "nein",
                    anteil_pos,
                    art.map(|x| x.grund).unwrap_or_default().to_string(),
                ),
                (Some(v), Some(b)) => {
                    let ab = tage(KABEL_TV_NICHT_MEHR_AB, b) as u64;
                    let vor = tage(v, KABEL_TV_NICHT_MEHR_AB - Duration::days(1)) as u64;
                    let teile = anteil_pos.aufteilen(&[ab, vor]);
                    (
                        "teilweise",
                        teile.first().copied().unwrap_or(Cent::NULL),
                        format!(
                            "Ab 01.07.2024 nicht mehr umlagefähig: {} von {} Tagen des Zeitraums.",
                            ab,
                            ab + vor
                        ),
                    )
                }
                _ => {
                    fehlt.push("Zeitraum (für Kabel-TV)".into());
                    (
                        "unbekannt",
                        Cent::NULL,
                        "Ohne Zeitraum unklar: Kabel-TV ist seit 01.07.2024 nicht mehr umlagefähig.".to_string(),
                    )
                }
            },
        };
        let qm = match (a.flaeche, zeitraum_tage) {
            (Some(f), Some(t)) => je_qm_jahr(p.anteil, f, t),
            _ => None,
        };
        let vergl = art
            .and_then(|x| x.vergleich)
            .and_then(werte)
            .map(|w| Cent::new(w * 12));
        // Nur Umlagefähiges vergleichen: Was gar nicht umgelegt werden darf, steckt schon im Einwand.
        let auffaellig = match (qm, vergl) {
            (Some(q), Some(v)) if v.als_cent() > 0 && umlage == "ja" => {
                q.als_cent() as i128 * 100
                    > v.als_cent() as i128 * (100 + vergleich.abweichung_prozent) as i128
            }
            _ => false,
        };
        bewertet.push(PostenBewertung {
            id: p.id,
            bezeichnung: p.bezeichnung.clone(),
            art: p.art.clone(),
            art_titel: art.map(|x| x.titel).unwrap_or("unbekannt").to_string(),
            art_herkunft: p.art_herkunft.clone(),
            anteil: p.anteil,
            gesamt: p.gesamt,
            schluessel: p.schluessel.clone(),
            umlage,
            nicht_umlagefaehig: nicht,
            grund,
            quelle: art.map(|x| x.quelle).unwrap_or_default().to_string(),
            je_qm_jahr: qm,
            vergleich_je_qm_jahr: vergl,
            auffaellig,
        });
    }
    let vorschlaege = posten
        .iter()
        .filter(|p| p.art_herkunft == "vorschlag")
        .count();
    if vorschlaege > 0 {
        fehlt.push(format!(
            "Bestätigung von {}",
            mehrzahl(vorschlaege, "Vorschlag der KI", "Vorschlägen der KI")
        ));
    }
    if unbekannt > 0 {
        fehlt.push(mehrzahl(unbekannt, "Kostenart", "Kostenarten"));
        hinweise.push(format!(
            "{} ohne erkannte Kostenart – bitte im Seitenpanel zuordnen. Bis dahin zählt {} nicht zum möglichen Einwand.",
            mehrzahl(unbekannt, "Posten", "Posten"),
            if unbekannt == 1 { "er" } else { "keiner davon" }
        ));
    }
    for p in bewertet.iter().filter(|p| p.auffaellig) {
        if let (Some(q), Some(v)) = (p.je_qm_jahr, p.vergleich_je_qm_jahr) {
            hinweise.push(format!(
                "Auffällig hoch: {} mit {} je m² und Jahr (Orientierung {}). Belege einsehen lohnt sich – ein Einwand ist das allein noch nicht.",
                p.bezeichnung,
                q.anzeigen(),
                v.anzeigen()
            ));
        }
    }

    // ── Einwände ──
    let summe_posten: Cent = posten.iter().map(|p| p.anteil).sum();
    let mut einwaende = Vec::new();
    for p in bewertet
        .iter()
        .filter(|p| p.nicht_umlagefaehig.als_cent() > 0)
    {
        einwaende.push(Einwand {
            text: format!("{}: {}", p.bezeichnung, if p.umlage == "teilweise" { "teilweise nicht umlagefähig" } else { "nicht umlagefähig" }),
            betrag: p.nicht_umlagefaehig,
            brieftext: format!(
                "Der Posten „{}“ (Ihr Anteil {}) ist {}umlagefähig: {} ({}). Ich bitte, {} herauszunehmen.",
                p.bezeichnung,
                p.anteil.anzeigen(),
                if p.umlage == "teilweise" { "zum Teil nicht " } else { "nicht " },
                p.grund.trim_end_matches('.'),
                p.quelle,
                if p.umlage == "teilweise" {
                    format!("{} davon", p.nicht_umlagefaehig.anzeigen())
                } else {
                    "ihn".into()
                }
            ),
        });
    }
    if let Some(k) = a.kosten
        && !posten.is_empty()
        && summe_posten < k
    {
        let d = k - summe_posten;
        einwaende.push(Einwand {
            text: "Ihre Kosten höher als die Summe der Posten".into(),
            betrag: d,
            brieftext: format!(
                "Die Summe der einzelnen Posten ergibt {}, abgerechnet sind aber {}. Die Differenz von {} ist nicht nachvollziehbar.",
                summe_posten.anzeigen(),
                k.anzeigen(),
                d.anzeigen()
            ),
        });
    }
    if let (Some(k), Some(v), Some(e)) = (a.kosten, a.vorauszahlungen, a.ergebnis) {
        let soll = k - v;
        if e > soll {
            let d = e - soll;
            einwaende.push(Einwand {
                text: "Ergebnis passt nicht zu Kosten und Vorauszahlungen".into(),
                betrag: d,
                brieftext: format!(
                    "Kosten von {} abzüglich Vorauszahlungen von {} ergeben {}, abgerechnet sind {} – {} zu viel.",
                    k.anzeigen(),
                    v.anzeigen(),
                    soll.anzeigen(),
                    e.anzeigen(),
                    d.anzeigen()
                ),
            });
        }
    }
    let gezahlt: Cent = buchungen.iter().map(|b| b.1).sum();
    if !buchungen.is_empty()
        && let Some(v) = a.vorauszahlungen
        && gezahlt > v
    {
        let d = gezahlt - v;
        einwaende.push(Einwand {
            text: "Vorauszahlungen zu niedrig angerechnet".into(),
            betrag: d,
            brieftext: format!(
                "Laut meinen Kontoauszügen habe ich im Abrechnungszeitraum {} an Vorauszahlungen geleistet, angerechnet sind nur {}.",
                gezahlt.anzeigen(),
                v.anzeigen()
            ),
        });
    }
    if verspaetet && let Some(e) = a.ergebnis.filter(|e| e.als_cent() > 0) {
        // Keine Nachforderung mehr: die ganze Nachzahlung entfällt. Weitere Punkte zählen
        // nur, soweit sie eine Erstattung ergäben – darum hier nur diese eine Zeile.
        einwaende = vec![Einwand {
            text: "Abrechnung zu spät: keine Nachzahlung".into(),
            betrag: e,
            brieftext: format!(
                "Die Abrechnung ist mir erst nach Ablauf der Abrechnungsfrist ({}) zugegangen. Eine Nachforderung ist damit ausgeschlossen (§ 556 Abs. 3 Satz 3 BGB). Die Nachzahlung von {} leiste ich nicht.",
                abrechnungsfrist_zeile
                    .datum
                    .map(datum::anzeigen)
                    .unwrap_or_default(),
                e.anzeigen()
            ),
        }];
    }
    let einwand: Cent = einwaende.iter().map(|e| e.betrag).sum();
    let vorlaeufig = !fehlt.is_empty();
    let einwand_kennzahl = Kennzahl {
        schluessel: schluessel_einwand(a.id),
        titel: "Möglicher Einwand".into(),
        betrag: einwand.into(),
        rechenweg: if einwaende.is_empty() {
            vec![zeile(
                "Nichts gefunden, was nicht umgelegt werden darf",
                Cent::NULL,
            )]
        } else {
            einwaende.iter().map(|e| zeile(&e.text, e.betrag)).collect()
        },
        untertitel: Some(if vorlaeufig {
            "vorläufig – es fehlen noch Angaben".into()
        } else {
            "Orientierung, keine Rechtsberatung".into()
        }),
    };

    // ── Ergebnis laut Abrechnung ──
    let ergebnis = match (a.ergebnis, a.kosten, a.vorauszahlungen) {
        (Some(e), k, v) => {
            let mut rechenweg = Vec::new();
            if let Some(k) = k {
                rechenweg.push(zeile("Ihre Kosten laut Abrechnung", k));
            }
            if let Some(v) = v {
                rechenweg.push(zeile("Vorauszahlungen laut Abrechnung", -v));
            }
            rechenweg.push(zeile("Ergebnis laut Abrechnung", e));
            Some(Kennzahl {
                schluessel: schluessel_ergebnis(a.id),
                titel: if e.ist_negativ() {
                    "Erstattung laut Abrechnung".into()
                } else {
                    "Nachzahlung laut Abrechnung".into()
                },
                betrag: e.betrag().into(),
                rechenweg,
                untertitel: None,
            })
        }
        (None, Some(k), Some(v)) => {
            let e = k - v;
            Some(Kennzahl {
                schluessel: schluessel_ergebnis(a.id),
                titel: if e.ist_negativ() {
                    "Erstattung".into()
                } else {
                    "Nachzahlung".into()
                },
                betrag: e.betrag().into(),
                rechenweg: vec![
                    zeile("Ihre Kosten laut Abrechnung", k),
                    zeile("Vorauszahlungen laut Abrechnung", -v),
                    zeile("Ergebnis", e),
                ],
                untertitel: Some("vorläufig – aus Kosten und Vorauszahlungen gerechnet".into()),
            })
        }
        _ => {
            fehlt.push("Ergebnis (Nachzahlung oder Erstattung)".into());
            None
        }
    };

    // ── Vorauszahlungen laut Buchungen ──
    let vorauszahlungen_buchungen = if buchungen.is_empty() {
        if a.vorauszahlungen.is_some() && !a.vermieter.trim().is_empty() && zeitraum_tage.is_some()
        {
            hinweise.push(format!(
                "In den Buchungen sind keine Vorauszahlungen an {} im Abrechnungszeitraum erkennbar – oft stecken sie in der Miete. Dann bitte selbst mit den Kontoauszügen vergleichen.",
                a.vermieter.trim()
            ));
        }
        None
    } else {
        if let Some(v) = a.vorauszahlungen
            && gezahlt < v
        {
            hinweise.push(format!(
                "Laut Buchungen sind {} Vorauszahlungen erkennbar, angerechnet sind {} – vielleicht fehlen Buchungen im Haushaltsbuch.",
                gezahlt.anzeigen(),
                v.anzeigen()
            ));
        }
        Some(Kennzahl {
            schluessel: schluessel_vorauszahlungen(a.id),
            titel: "Vorauszahlungen laut Buchungen".into(),
            betrag: gezahlt.into(),
            rechenweg: buchungen
                .iter()
                .map(|(t, c, g)| zeile(format!("{} · {}", datum::anzeigen(*t), g), *c))
                .collect(),
            untertitel: Some(mehrzahl(buchungen.len(), "Buchung", "Buchungen")),
        })
    };

    let vergleich_text = if vergleich.werte.is_empty() {
        "Keine Vergleichswerte eingestellt.".into()
    } else {
        format!(
            "Vergleich je m² und Jahr nur zur Orientierung: {}, Stand {}. Höhere Kosten können berechtigt sein (Lage, Haus, Verbrauch).",
            vergleich.quelle, vergleich.stand
        )
    };

    Bewertung {
        posten: bewertet,
        abrechnungsfrist: abrechnungsfrist_zeile,
        einwandfrist_zeile,
        einwandfrist: frist_einwand,
        verspaetet,
        ergebnis,
        einwand_kennzahl,
        einwand,
        einwaende,
        vorauszahlungen_buchungen,
        hinweise,
        fehlt,
        vergleich_text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn fristen_rechnen() {
        assert_eq!(
            abrechnungsfrist(date!(2025 - 12 - 31)),
            date!(2026 - 12 - 31)
        );
        assert_eq!(
            abrechnungsfrist(date!(2025 - 06 - 30)),
            date!(2026 - 06 - 30)
        );
        // Endet der Zeitraum mitten im Monat, zählt der ganze zwölfte Monat danach.
        assert_eq!(
            abrechnungsfrist(date!(2025 - 06 - 15)),
            date!(2026 - 06 - 30)
        );
        assert_eq!(einwandfrist(date!(2026 - 10 - 20)), date!(2027 - 10 - 20));
        // Schaltjahr: 29.02. → 28.02. des Folgejahres.
        assert_eq!(einwandfrist(date!(2028 - 02 - 29)), date!(2029 - 02 - 28));
    }

    #[test]
    fn je_qm_und_jahr_ohne_kommazahlen() {
        // 174,00 € für 72,50 m² über 365 Tage = 2,40 € je m² und Jahr.
        assert_eq!(
            je_qm_jahr(Cent::new(17_400), 7250, 365),
            Some(Cent::new(240))
        );
        // Halbes Jahr: doppelt so viel je Jahr.
        assert_eq!(
            je_qm_jahr(Cent::new(17_400), 7250, 182),
            Some(Cent::new(481))
        );
        assert_eq!(je_qm_jahr(Cent::new(17_400), 0, 365), None);
    }
}
