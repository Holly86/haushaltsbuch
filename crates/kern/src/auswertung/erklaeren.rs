//! Schritt 10 · B2a: **„Erklären lassen“** an einem Wert des Drill-downs.
//!
//! Das Programm stellt die **Belege** zusammen – jede Zahl mit Rechenweg: woraus der Wert
//! besteht, die größten Buchungen, der Vergleich mit dem Vorjahr und mit dem Zeitraum davor, neue
//! Gegenparteien. Die KI formuliert daraus höchstens zwei bis vier Sätze (Prompt `erklaeren`);
//! **jede Zahl ihres Textes muss in den Belegen stehen**, sonst gilt der feste Satz des Programms
//! ([`crate::ki::erklaeren`], dieselbe Gegenprüfung wie am Rechenweg). Ohne KI gibt es nur die
//! Belege und den festen Satz. Die KI rechnet nichts.

use super::buchungen::zeilen_aus;
use super::drill::{self, DrillAnfrage, DrillErgebnis, GLIED_BUCHUNGEN};
use super::rechnen::{self, Eintrag};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::ki::erklaeren::{ErklaerEingabe, ErklaerZeile};
use crate::plan::kalender::Monat;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use std::collections::HashSet;

/// So viele Zeilen je Art von Beleg.
const JE_ART: usize = 3;
/// Neue Gegenparteien: Es gab sie in den zwölf Monaten vor dem Zeitraum nicht.
const MONATE_DAVOR: i32 = 12;

/// Wohin ein Beleg führt: zu einer Buchung oder in eine Ebene des Drill-downs.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct BelegSprung {
    pub buchung_id: Option<i64>,
    pub pfad: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Beleg {
    /// „teil“, „buchung“, „vorjahr“, „davor“ oder „neu“.
    pub art: String,
    pub text: String,
    /// Fertiger Betragstext.
    pub betrag: String,
    /// Die Zahl mit Rechenweg, wenn sie eine Kennzahl ist.
    pub wert: Option<Kennzahl>,
    pub sprung: Option<BelegSprung>,
}

/// Gruppe von Belegen mit Überschrift („Größte Buchungen“).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BelegGruppe {
    pub titel: String,
    pub belege: Vec<Beleg>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ErklaerBelege {
    /// „Mobilität“
    pub titel: String,
    /// „Ausgaben · März bis Mai 2026 · 12 Buchungen“
    pub untertitel: String,
    pub wert: Kennzahl,
    pub vorlaeufig: bool,
    pub gruppen: Vec<BelegGruppe>,
    /// Der feste Satz des Programms – gilt ohne KI und wenn ihre Antwort verworfen wird.
    pub satz: String,
    /// Ist die KI eingeschaltet und bereit?
    pub ki_bereit: bool,
    /// Was (geschwärzt) an die KI geht.
    #[serde(skip)]
    pub eingabe: ErklaerEingabe,
}

/// Der Text zur Erklärung.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Erklaert {
    pub text: String,
    /// Der Text ist von der KI formuliert und gegengeprüft; sonst der feste Satz.
    pub von_ki: bool,
    /// Klein darunter: „Zahlen vom Programm, Text von der KI · …“.
    pub hinweis: String,
    /// Warum der feste Satz gilt (KI aus, Antwort verworfen, nicht erreichbar).
    pub grund: Option<String>,
    /// „info“ oder „achtung“.
    pub ton: String,
}

fn ohne_buchungen(pfad: &[String]) -> Vec<String> {
    pfad.iter()
        .filter(|g| g.as_str() != GLIED_BUCHUNGEN)
        .cloned()
        .collect()
}

/// Die ganzen Monate eines genauen Zeitraums („2026-03-01..2026-05-31“), sonst `None`.
fn ganze_monate(zeitraum: &str) -> Option<(Monat, Monat)> {
    let (a, b) = zeitraum.split_once("..")?;
    let (von, bis) = (datum::lesen(a)?, datum::lesen(b)?);
    let (m1, m2) = (Monat::von(von), Monat::von(bis));
    (m1.erster() == von && m2.letzter() == bis).then_some((m1, m2))
}

fn davor(
    h: &Haushalt,
    heute: Tag,
    a: &DrillAnfrage,
    e: &DrillErgebnis,
) -> Option<(DrillErgebnis, Kennzahl)> {
    let (von, bis) = ganze_monate(&e.zeitraum_genau)?;
    let n = bis.abstand(von).abs() + 1;
    let (v, b) = (von.plus(-n), bis.plus(-n));
    let mut frage = a.clone();
    frage.zeitraum = format!("{}..{}", datum::iso(v.erster()), datum::iso(b.letzter()));
    frage.von.clear();
    frage.bis.clear();
    frage.vergleich.clear();
    frage.pfad = ohne_buchungen(&a.pfad);
    let d = drill::drill(h, heute, &frage).ok()?;
    // Nur mit Daten für alle Monate davor – sonst wäre der Vergleich schief.
    if d.monate.len() as i32 != n {
        return None;
    }
    let (jetzt, vorher) = (
        Cent::new(e.summe.betrag.cent),
        Cent::new(d.summe.betrag.cent),
    );
    let differenz = Kennzahl {
        schluessel: format!("{}|davor=differenz", e.summe.schluessel),
        titel: format!("Differenz zum Zeitraum davor · {}", e.summe.titel),
        betrag: (jetzt - vorher).into(),
        rechenweg: vec![
            RechenZeile {
                text: e.summe.titel.clone(),
                betrag: jetzt.into(),
            },
            RechenZeile {
                text: format!("minus {}", d.summe.titel),
                betrag: (-vorher).into(),
            },
        ],
        untertitel: (e.vorlaeufig || d.vorlaeufig).then(|| "vorläufig".to_string()),
    };
    Some((d, differenz))
}

/// „mehr“ oder „weniger“ aus Sicht der Kennzahl (bei Ausgaben heißt ein kleinerer Betrag „mehr“).
fn richtung(ausgaben: bool, differenz_cent: i64) -> &'static str {
    let mehr = if ausgaben {
        differenz_cent < 0
    } else {
        differenz_cent > 0
    };
    if differenz_cent == 0 {
        "gleich viel"
    } else if mehr {
        "mehr"
    } else {
        "weniger"
    }
}

fn ohne_vorzeichen(cent: i64) -> String {
    Cent::new(cent.abs()).anzeigen()
}

/// Stellt die Belege zu einem Knoten des Drill-downs zusammen (der Pfad der Anfrage ist der
/// Wert, der erklärt werden soll).
pub fn belege(h: &Haushalt, heute: Tag, anfrage: &DrillAnfrage) -> Ergebnis<ErklaerBelege> {
    let mut a = anfrage.clone();
    a.pfad = ohne_buchungen(&a.pfad);
    a.vergleich = "vorjahr".into();
    a.alle = false;
    let e = drill::drill(h, heute, &a)?;
    let ausgaben = e.anfrage.kennzahl == "ausgaben";
    let art = if ausgaben { "Ausgaben" } else { "Einnahmen" };
    let mut gruppen: Vec<BelegGruppe> = Vec::new();
    let mut satz = vec![if e.leer.is_some() {
        format!("{}: in {} keine {art}.", e.titel, e.abschnitt_text)
    } else {
        format!(
            "{}: {} in {} ({}).",
            e.titel, e.summe.betrag.text, e.abschnitt_text, e.anzahl_text
        )
    }];

    // Woraus der Wert besteht: die größten Zeilen der nächsten Ebene.
    let teile: Vec<Beleg> = e
        .zeilen
        .iter()
        .filter(|z| !z.rest)
        .take(JE_ART)
        .map(|z| {
            let mut pfad = e.anfrage.pfad.clone();
            pfad.push(z.schluessel.clone());
            Beleg {
                art: "teil".into(),
                text: match &z.anteil {
                    Some(anteil) => format!("{} ({anteil})", z.text),
                    None => z.text.clone(),
                },
                betrag: z.wert.betrag.text.clone(),
                wert: Some(z.wert.clone()),
                sprung: Some(BelegSprung {
                    buchung_id: None,
                    pfad: Some(pfad),
                }),
            }
        })
        .collect();
    if let (Some(erster), true) = (e.zeilen.first(), e.zeilen.len() > 1) {
        satz.push(format!(
            "Der größte Teil ist {} mit {}.",
            erster.text, erster.wert.betrag.text
        ));
    }
    if !teile.is_empty() {
        gruppen.push(BelegGruppe {
            titel: format!("Größte {}", e.ebene_text),
            belege: teile,
        });
    }

    // Die größten Buchungen im Abschnitt.
    let posten = drill::posten_im(h, heute, &e.anfrage, &e.zeitraum_genau)?;
    let mut nach_groesse: Vec<&Eintrag> = posten.iter().collect();
    nach_groesse.sort_by(|x, y| {
        y.betrag
            .als_cent()
            .abs()
            .cmp(&x.betrag.als_cent().abs())
            .then(y.datum.cmp(&x.datum))
            .then(y.umsatz_id.cmp(&x.umsatz_id))
    });
    nach_groesse.truncate(JE_ART);
    let buchungen: Vec<Beleg> = zeilen_aus(h, &nach_groesse)?
        .into_iter()
        .map(|b| Beleg {
            art: "buchung".into(),
            text: format!("{} am {}", b.name, b.datum),
            betrag: b.betrag.text.clone(),
            wert: None,
            sprung: Some(BelegSprung {
                buchung_id: Some(b.id),
                pfad: None,
            }),
        })
        .collect();
    if let Some(b) = buchungen.first() {
        satz.push(format!("Die größte Buchung: {} ({}).", b.text, b.betrag));
    }
    if !buchungen.is_empty() {
        gruppen.push(BelegGruppe {
            titel: "Größte Buchungen".into(),
            belege: buchungen,
        });
    }

    // Veränderung: Vorjahr und der gleich lange Zeitraum davor.
    let mut vergleich: Vec<Beleg> = Vec::new();
    if let Some(v) = &e.summe_vergleich
        && let (Some(wert), Some(differenz)) = (&v.wert, &v.differenz)
    {
        vergleich.push(Beleg {
            art: "vorjahr".into(),
            text: wert.titel.clone(),
            betrag: wert.betrag.text.clone(),
            wert: Some(wert.clone()),
            sprung: None,
        });
        vergleich.push(Beleg {
            art: "vorjahr".into(),
            text: format!(
                "Gegenüber dem Vorjahr {}",
                richtung(ausgaben, differenz.betrag.cent)
            ),
            betrag: ohne_vorzeichen(differenz.betrag.cent),
            wert: Some(differenz.clone()),
            sprung: None,
        });
        satz.push(if differenz.betrag.cent == 0 {
            "Im Vorjahr war es gleich viel.".to_string()
        } else {
            format!(
                "Das sind {} {} als im Vorjahr ({}).",
                ohne_vorzeichen(differenz.betrag.cent),
                richtung(ausgaben, differenz.betrag.cent),
                wert.betrag.text
            )
        });
    }
    if let Some((d, differenz)) = davor(h, heute, &e.anfrage, &e) {
        vergleich.push(Beleg {
            art: "davor".into(),
            text: format!("Im Zeitraum davor ({})", d.abschnitt_text),
            betrag: d.summe.betrag.text.clone(),
            wert: Some(d.summe.clone()),
            sprung: None,
        });
        vergleich.push(Beleg {
            art: "davor".into(),
            text: format!(
                "Gegenüber dem Zeitraum davor {}",
                richtung(ausgaben, differenz.betrag.cent)
            ),
            betrag: ohne_vorzeichen(differenz.betrag.cent),
            wert: Some(differenz),
            sprung: None,
        });
    }
    if !vergleich.is_empty() {
        gruppen.push(BelegGruppe {
            titel: "Veränderung".into(),
            belege: vergleich,
        });
    }

    // Neue Gegenparteien: im Abschnitt dabei, in den zwölf Monaten davor nicht – nur wenn es
    // für diese Monate überhaupt Daten gibt.
    if let Some((von, _)) = ganze_monate(&e.zeitraum_genau)
        && e.ebene != "buchungen"
    {
        let frueher = format!(
            "{}..{}",
            datum::iso(von.plus(-MONATE_DAVOR).erster()),
            datum::iso(von.plus(-1).letzter())
        );
        let mut wurzel = e.anfrage.clone();
        wurzel.pfad.clear();
        let hat_daten = !drill::posten_im(h, heute, &wurzel, &frueher)?.is_empty();
        let alt: HashSet<String> = drill::posten_im(h, heute, &e.anfrage, &frueher)?
            .iter()
            .map(rechnen::gegenpartei_schluessel)
            .collect();
        let mut neu: Vec<(String, String, Cent, i64)> = Vec::new();
        for p in posten.iter().filter(|p| !p.gegenpartei.is_empty()) {
            let s = rechnen::gegenpartei_schluessel(p);
            if alt.contains(&s) {
                continue;
            }
            match neu.iter_mut().find(|n| n.0 == s) {
                Some(n) => n.2 += p.betrag,
                None => neu.push((s, p.gegenpartei.clone(), p.betrag, p.umsatz_id)),
            }
        }
        neu.sort_by(|x, y| {
            y.2.als_cent()
                .abs()
                .cmp(&x.2.als_cent().abs())
                .then(x.1.cmp(&y.1))
        });
        if hat_daten && !neu.is_empty() {
            let anzahl = neu.len();
            let belege: Vec<Beleg> = neu
                .into_iter()
                .take(JE_ART)
                .map(|(_, name, summe, buchung)| Beleg {
                    art: "neu".into(),
                    text: format!("Neu: {name}"),
                    betrag: summe.anzeigen(),
                    wert: None,
                    sprung: Some(BelegSprung {
                        buchung_id: Some(buchung),
                        pfad: None,
                    }),
                })
                .collect();
            gruppen.push(BelegGruppe {
                titel: if anzahl > JE_ART {
                    format!("Neue Gegenparteien (die größten {JE_ART} von {anzahl})")
                } else {
                    "Neue Gegenparteien".into()
                },
                belege,
            });
        }
    }

    let eingabe = ErklaerEingabe {
        titel: format!("{} · {art} · {}", e.titel, e.abschnitt_text),
        zeilen: gruppen
            .iter()
            .flat_map(|g| {
                g.belege.iter().map(move |b| ErklaerZeile {
                    text: format!("{}: {}", g.titel, b.text),
                    betrag: b.betrag.clone(),
                })
            })
            .collect(),
        ergebnis_titel: format!("{art} im Zeitraum ({})", e.anzahl_text),
        ergebnis: e.summe.betrag.text.clone(),
    };
    Ok(ErklaerBelege {
        titel: e.titel.clone(),
        untertitel: format!("{art} · {} · {}", e.abschnitt_text, e.anzahl_text),
        wert: e.summe.clone(),
        vorlaeufig: e.vorlaeufig,
        gruppen,
        satz: satz.join(" "),
        ki_bereit: crate::ki::erklaeren::bereit(h)?,
        eingabe,
    })
}

/// Lässt die KI aus den Belegen zwei bis vier Sätze formulieren. Ohne KI, bei Ausfall oder wenn
/// die Antwort eine Zahl nennt, die nicht in den Belegen steht, gilt der feste Satz.
pub fn erklaeren(h: &Haushalt, heute: Tag, anfrage: &DrillAnfrage) -> Ergebnis<Erklaert> {
    let b = belege(h, heute, anfrage)?;
    if !b.ki_bereit {
        return Ok(Erklaert {
            text: b.satz,
            von_ki: false,
            hinweis: "Fester Satz des Programms aus den Belegen.".into(),
            grund: Some("Die KI ist aus.".into()),
            ton: "info".into(),
        });
    }
    let antwort = crate::ki::erklaeren(h, heute, &b.eingabe)?;
    if antwort.verlaesslich {
        return Ok(Erklaert {
            text: antwort.text,
            von_ki: true,
            hinweis: format!(
                "Zahlen vom Programm, Text von der KI{}",
                antwort
                    .hinweis
                    .split_once(" · ")
                    .map(|(_, rest)| format!(" · {}", rest.replace("Kosten keine", "ohne Kosten")))
                    .unwrap_or_default()
            ),
            grund: None,
            ton: "info".into(),
        });
    }
    Ok(Erklaert {
        text: b.satz,
        von_ki: false,
        hinweis: "Fester Satz des Programms aus den Belegen.".into(),
        // Der Satz der Rechenweg-Erklärung spricht vom „Rechenweg oben“ – hier sind es die Belege.
        grund: Some(
            antwort
                .text
                .replace("im Rechenweg stehen", "in den Belegen stehen")
                .replace("Der Rechenweg oben gilt.", "Die Belege gelten.")
                .replace(
                    "Der Rechenweg oben zeigt, wie gerechnet wurde.",
                    "Die Belege zeigen die Zahlen.",
                ),
        ),
        ton: antwort.ton.to_string(),
    })
}
