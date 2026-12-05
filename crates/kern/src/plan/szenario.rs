//! P1 · Szenarien „Was wäre wenn“: Änderungen am Plan durchspielen, ohne den Plan zu ändern.
//!
//! Ein Szenario ist eine Liste von Änderungen (Eingang verschieben, Posten ausblenden, Betrag ab Monat,
//! zusätzliche Sparrate, einmalige Ausgabe). Gerechnet wird mit derselben Vorschau-Rechnung wie der echte
//! Plan (`prognose::Grundlage::prognose`) – es gibt keine zweite Rechnung. Die Wirkung steht je Konto als
//! Kennzahl mit Rechenweg und in Sätzen da. Gespeichert wird nur die Eingabe; in den Plan kommt ein
//! Szenario erst mit [`uebernehmen`].

use super::blatt::{self, Wahl};
use super::kalender::Monat;
use super::ruecklagen::{self, NeuerTopf, TopfArt};
use super::{Art, Ausnahme, NeuerPlanposten, Rhythmus, Richtung, termine};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::prognose::{
    self, Aenderung, Engpass, Grundlage, Prognose, TAGE, engpaesse, frei_bis_eingang,
    niedrigster_stand,
};
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use time::Duration;

/// Eine Änderung, wie das Formular sie zeigt und zurückgibt. Je nach `art` zählen andere Felder.
/// Beträge und Datum als Text in deutscher Schreibweise; gelesen wird hier.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AenderungEingabe {
    /// „verschieben“, „ausblenden“, „betrag“, „sparrate“, „einmalig“ oder „neu“
    pub art: String,
    pub posten_id: Option<i64>,
    pub konto_id: Option<i64>,
    /// Nur Sparrate: wohin das Geld umgebucht wird (leer = es bleibt auf dem Konto).
    pub gegenkonto_id: Option<i64>,
    /// Nur Verschieben: so viele Tage später (negativ: früher).
    pub tage: Option<i64>,
    /// „2027-03“ – ab diesem Monat (Ausblenden, Betrag, Sparrate).
    pub monat: String,
    /// Nur Ausblenden: nur in diesem Monat statt ab diesem Monat für immer.
    pub nur_monat: bool,
    pub betrag: String,
    /// Nur Einmalig: „05.12.2026“
    pub datum: String,
    pub name: String,
    /// Nur Einmalig und Neu: Es kommt Geld, statt dass welches geht.
    pub einnahme: bool,
    /// Nur Neu (Schritt 8 · P): „monatlich“, „vierteljaehrlich“, „halbjaehrlich“, „jaehrlich“.
    pub rhythmus: String,
    /// Nur Neu: Tag im Monat (1 bis 31; 31 = Monatsletzter). Leer = 1.
    pub tag: Option<u8>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SzenarioEingabe {
    /// `None` = noch nicht gespeichert
    pub id: Option<i64>,
    pub name: String,
    pub aenderungen: Vec<AenderungEingabe>,
}

/// Wirkung auf einen Bereich: alle Haushaltskonten zusammen oder ein Konto.
#[derive(Clone, Debug, Serialize)]
pub struct KontoWirkung {
    /// `None` = Haushaltskonten zusammen
    pub konto_id: Option<i64>,
    pub name: String,
    /// Engster Tag heute (dieselbe Kennzahl wie in Geld › Vorschau) und im Szenario.
    pub niedrigster_vorher: Kennzahl,
    pub niedrigster_nachher: Kennzahl,
    pub frei_vorher: Kennzahl,
    pub frei_nachher: Kennzahl,
    /// „Girokonto Tom fällt am 02.12. auf −146,80 €“ – leer ohne Engpass.
    pub engpass_vorher: String,
    pub engpass_nachher: String,
    /// Ändert das Szenario in diesem Bereich etwas?
    pub geaendert: bool,
    /// Schritt 8 · P: Stand in 3, 6 und 12 Monaten vorher/nachher (soweit die Vorschau reicht).
    pub prognose: Vec<PrognoseVergleich>,
    /// Engpass nach den 90 Tagen (bis 12 Monate) – leer ohne.
    pub spaeter_vorher: String,
    pub spaeter_nachher: String,
}

/// Stand in n Monaten: heute geplant und im Szenario – dieselbe Kennzahl wie in Geld › Vorschau.
#[derive(Clone, Debug, Serialize)]
pub struct PrognoseVergleich {
    pub monate: i32,
    pub vorher: Kennzahl,
    pub nachher: Kennzahl,
}

#[derive(Clone, Debug, Serialize)]
pub struct SimulierteZahlung {
    pub datum: String,
    pub text: String,
    pub konto: String,
    pub betrag: BetragAnzeige,
    /// Immer „simuliert“ – die Herkunft dieses Werts.
    pub herkunft: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SzenarioErgebnis {
    /// Je Änderung ein Satz, in der Reihenfolge der Eingabe.
    pub aenderungen: Vec<String>,
    /// Die Wirkung in Sätzen: zuerst „Frei bis zum nächsten Eingang“, dann je Bereich genau ein Satz.
    pub saetze: Vec<String>,
    /// „Engpass entsteht“, „Engpass entsteht später“, „Reserve unterschritten“, „Engpass gelöst“,
    /// „Geld wird zurückgelegt“, „keine Änderung in 12 Monaten“, „wirkt erst nach 90 Tagen“, „tragbar“
    pub bewertung: String,
    /// „engpass“, „achtung“, „gut“, „neutral“
    pub zustand: String,
    pub wirkung: Vec<KontoWirkung>,
    /// Geänderte und hinzugefügte Zahlungen der nächsten 90 Tage.
    pub zahlungen: Vec<SimulierteZahlung>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GespeichertesSzenario {
    pub eingabe: SzenarioEingabe,
    pub ergebnis: SzenarioErgebnis,
}

#[derive(Clone, Debug, Serialize)]
pub struct MonatWahl {
    /// „2027-03“
    pub wert: String,
    /// „März 2027“
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SzenarioAuswahl {
    pub konten: Vec<Wahl>,
    /// Feste Planposten (Einnahmen, Ausgaben, Umbuchungen) – zum Verschieben, Ausblenden, Ändern.
    pub posten: Vec<Wahl>,
    pub monate: Vec<MonatWahl>,
    /// Schritt 8 · P: „Wie oft“ für einen neuen regelmäßigen Posten (ohne „nur einmal“).
    pub rhythmen: Vec<super::RhythmusWahl>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SzenarienAnsicht {
    /// Ohne Planposten gibt es nichts durchzuspielen.
    pub leer: bool,
    pub gespeichert: Vec<GespeichertesSzenario>,
    pub auswahl: SzenarioAuswahl,
    /// Vorbelegung für „Leisten wir uns das?“.
    pub leisten: super::leisten::LeistenEingabe,
    /// „30.11.2026“
    pub heute: String,
    pub hinweis: String,
    /// Schritt 8 · P: Eingabezeile „Was wäre, wenn …?“ (KI oder Stichworte).
    pub frage: crate::ki::szenario_frage::FrageHilfe,
}

fn ungueltig<T>(text: &str) -> Ergebnis<T> {
    Err(Fehler::Ungueltig(text.into()))
}

fn monat_lesen(text: &str) -> Ergebnis<Monat> {
    Monat::lesen(text).ok_or_else(|| Fehler::Ungueltig("Bitte einen Monat wählen.".into()))
}

fn betrag_ueber_null(text: &str) -> Ergebnis<Cent> {
    let betrag = blatt::betrag_lesen(text)?;
    if betrag == Cent::NULL {
        return ungueltig("Bitte einen Betrag über 0 eingeben.");
    }
    Ok(betrag)
}

/// Liest eine Änderung und beschreibt sie in einem Satz.
pub fn lesen(g: &Grundlage, e: &AenderungEingabe) -> Ergebnis<(Aenderung, String)> {
    let posten = || -> Ergebnis<&super::Planposten> {
        e.posten_id
            .and_then(|id| g.posten.iter().find(|p| p.id == id))
            .ok_or_else(|| {
                Fehler::Ungueltig(
                    "Bitte einen Planposten wählen. (Gibt es ihn vielleicht nicht mehr?)".into(),
                )
            })
    };
    let konto = |id: Option<i64>| -> Ergebnis<(i64, String)> {
        id.and_then(|id| g.konto_name(id).map(|n| (id, n.to_string())))
            .ok_or_else(|| Fehler::Ungueltig("Bitte ein Konto wählen.".into()))
    };
    match e.art.as_str() {
        "verschieben" => {
            let p = posten()?;
            let tage = e.tage.unwrap_or(0);
            if tage == 0 || tage.abs() > 365 {
                return ungueltig("Bitte eingeben, um wie viele Tage (1 bis 365) verschoben wird.");
            }
            if p.art == Art::Budget {
                return ungueltig("Ein Budget hat keinen Termin, der sich verschieben lässt.");
            }
            Ok((
                Aenderung::Verschieben {
                    posten_id: p.id,
                    tage,
                },
                format!(
                    "{}: Der nächste Termin kommt {} {} {}",
                    p.name,
                    tage.abs(),
                    if tage.abs() == 1 { "Tag" } else { "Tage" },
                    if tage > 0 { "später" } else { "früher" }
                ),
            ))
        }
        "ausblenden" => {
            let p = posten()?;
            let ab = monat_lesen(&e.monat)?;
            Ok((
                Aenderung::Ausblenden {
                    posten_id: p.id,
                    ab,
                    nur_monat: e.nur_monat,
                },
                if e.nur_monat {
                    format!("{} fällt im {} aus", p.name, ab.titel())
                } else {
                    format!("{} fällt ab {} weg", p.name, ab.titel())
                },
            ))
        }
        "betrag" => {
            let p = posten()?;
            let ab = monat_lesen(&e.monat)?;
            let betrag = blatt::betrag_lesen(&e.betrag)?;
            let bisher = termine::betrag_am(p, ab.erster());
            Ok((
                Aenderung::Betrag {
                    posten_id: p.id,
                    ab,
                    betrag,
                },
                format!(
                    "{} ab {}: {} statt {}",
                    p.name,
                    ab.titel(),
                    betrag.anzeigen(),
                    bisher.anzeigen()
                ),
            ))
        }
        "sparrate" => {
            let (konto_id, konto_name) = konto(e.konto_id)?;
            let ab = monat_lesen(&e.monat)?;
            let betrag = betrag_ueber_null(&e.betrag)?;
            let ziel = match e.gegenkonto_id {
                Some(id) if id == konto_id => {
                    return ungueltig("Das Zielkonto muss ein anderes Konto sein.");
                }
                Some(id) => Some(konto(Some(id))?),
                None => None,
            };
            let name = if e.name.trim().is_empty() {
                "Zusätzlich sparen".to_string()
            } else {
                e.name.trim().to_string()
            };
            Ok((
                Aenderung::Sparrate {
                    name: name.clone(),
                    konto_id,
                    gegenkonto_id: ziel.as_ref().map(|z| z.0),
                    ab,
                    betrag,
                },
                format!(
                    "{name}: ab {} jeden Monat {} zurücklegen ({})",
                    ab.titel(),
                    betrag.anzeigen(),
                    match &ziel {
                        Some((_, ziel_name)) => format!("{konto_name} → {ziel_name}"),
                        None => format!("bleibt auf {konto_name}"),
                    }
                ),
            ))
        }
        "einmalig" => {
            let (konto_id, konto_name) = konto(e.konto_id)?;
            let betrag = betrag_ueber_null(&e.betrag)?;
            let tag = blatt::tag_lesen(&e.datum, "am")?;
            if tag < g.heute || tag > g.ende {
                return ungueltig(
                    "Der Tag muss zwischen heute und dem Ende der Vorschau (12 Monate) liegen.",
                );
            }
            let name = if e.name.trim().is_empty() {
                if e.einnahme {
                    "Einmalige Einnahme".to_string()
                } else {
                    "Einmalige Ausgabe".to_string()
                }
            } else {
                e.name.trim().to_string()
            };
            Ok((
                Aenderung::Einmalig {
                    name: name.clone(),
                    konto_id,
                    datum: tag,
                    betrag,
                    einnahme: e.einnahme,
                },
                format!(
                    "{name}: {} am {} ({konto_name}, {})",
                    betrag.anzeigen(),
                    datum::anzeigen(tag),
                    if e.einnahme {
                        "einmalige Einnahme"
                    } else {
                        "einmalige Ausgabe"
                    }
                ),
            ))
        }
        "neu" => {
            let (konto_id, konto_name) = konto(e.konto_id)?;
            let ab = monat_lesen(&e.monat)?;
            let betrag = betrag_ueber_null(&e.betrag)?;
            let rhythmus = match e.rhythmus.as_str() {
                "" | "monatlich" => Rhythmus::Monatlich,
                "vierteljaehrlich" => Rhythmus::Vierteljaehrlich,
                "halbjaehrlich" => Rhythmus::Halbjaehrlich,
                "jaehrlich" => Rhythmus::Jaehrlich,
                _ => return ungueltig("Bitte wählen, wie oft gezahlt wird."),
            };
            let tag = e.tag.unwrap_or(1);
            if !(1..=31).contains(&tag) {
                return ungueltig("Der Tag im Monat liegt zwischen 1 und 31.");
            }
            let name = if e.name.trim().is_empty() {
                if e.einnahme {
                    "Neue Einnahme".to_string()
                } else {
                    "Neue Ausgabe".to_string()
                }
            } else {
                e.name.trim().to_string()
            };
            // Beginnt im Startmonat; ein Tag vor heute zählt erst ab dem nächsten Termin.
            let ab_tag = ab.tag(tag).max(g.heute);
            let angaben = NeuerPlanposten {
                rhythmus,
                ..NeuerPlanposten::monatlich(
                    &name,
                    konto_id,
                    if e.einnahme {
                        Richtung::Einnahme
                    } else {
                        Richtung::Ausgabe
                    },
                    betrag,
                    tag,
                    ab_tag,
                )
            };
            Ok((
                Aenderung::Neu { angaben },
                format!(
                    "{name}: ab {} {} {} ({konto_name}, {})",
                    ab.titel(),
                    rhythmus.wahl_text(),
                    betrag.anzeigen(),
                    if e.einnahme {
                        "neue Einnahme"
                    } else {
                        "neue Ausgabe"
                    }
                ),
            ))
        }
        _ => ungueltig("Diese Art von Änderung gibt es nicht."),
    }
}

fn alle_lesen(
    g: &Grundlage,
    eingaben: &[AenderungEingabe],
) -> Ergebnis<(Vec<Aenderung>, Vec<String>)> {
    let mut aenderungen = Vec::new();
    let mut saetze = Vec::new();
    for e in eingaben {
        let (a, satz) = lesen(g, e)?;
        aenderungen.push(a);
        saetze.push(satz);
    }
    Ok((aenderungen, saetze))
}

fn engpass_von(liste: &[Engpass], konto: Option<i64>) -> Option<&Engpass> {
    konto.and_then(|id| liste.iter().find(|e| e.konto_id == id))
}

/// Vergleicht die Vorschau eines Szenarios mit der echten: je Bereich engster Tag, frei bis zum
/// Eingang und Engpass, dazu die Wirkung in Sätzen.
pub fn vergleichen(
    vorher: &Prognose,
    nachher: &Prognose,
    beschreibung: Vec<String>,
) -> SzenarioErgebnis {
    let engpaesse_vorher = engpaesse(vorher);
    let engpaesse_nachher = engpaesse(nachher);
    // Schritt 8 · P: Auch nach den 90 Tagen vergleichen – bis 12 Monate, soweit beide reichen.
    let bis_12 =
        vorher.stelle(prognose::in_monaten(vorher.heute, 12).min(vorher.ende.min(nachher.ende)));
    let spaeter_vorher = prognose::engpaesse_spaeter(vorher, bis_12);
    let spaeter_nachher = prognose::engpaesse_spaeter(nachher, bis_12);
    let mut spaeter_neu = false;
    let mut wirkung = Vec::new();
    let mut saetze = Vec::new();
    let mut neuer_engpass = false;
    let mut geloest = false;
    let mut gebunden_neu = false;
    let mut sonst_geaendert = false;
    let bereiche = std::iter::once(None).chain(vorher.konten.iter().map(|k| Some(k.konto_id)));
    for konto in bereiche {
        let name = match konto.and_then(|id| vorher.konto(id)) {
            Some(k) => k.name.clone(),
            None => "Haushaltskonten zusammen".to_string(),
        };
        let tief_v = niedrigster_stand(vorher, konto);
        let tief_n = niedrigster_stand(nachher, konto);
        let frei_v = frei_bis_eingang(vorher, konto);
        let frei_n = frei_bis_eingang(nachher, konto);
        let e_v = engpass_von(&engpaesse_vorher, konto);
        let e_n = engpass_von(&engpaesse_nachher, konto);
        let tief_anders = tief_v.betrag != tief_n.betrag || tief_v.am != tief_n.am;
        let band_v = prognose::band::band(vorher, konto, 0);
        let band_n = prognose::band::band(nachher, konto, 0);
        let stand_vergleich: Vec<PrognoseVergleich> = prognose::HORIZONTE
            .iter()
            .filter_map(|m| {
                let v = prognose::band::stand_in(vorher, &band_v, konto, *m)?;
                let n = prognose::band::stand_in(nachher, &band_n, konto, *m)?;
                Some(PrognoseVergleich {
                    monate: *m,
                    vorher: v.stand,
                    nachher: n.stand,
                })
            })
            .collect();
        let stand_anders = stand_vergleich
            .iter()
            .any(|p| p.vorher.betrag != p.nachher.betrag);
        let sp_v = engpass_von(&spaeter_vorher, konto);
        let sp_n = engpass_von(&spaeter_nachher, konto);
        let geaendert = tief_anders
            || stand_anders
            || frei_v.kennzahl.betrag != frei_n.kennzahl.betrag
            || e_v.map(|e| (e.am, e.tiefster)) != e_n.map(|e| (e.am, e.tiefster))
            || sp_v.map(|e| (e.am, e.tiefster)) != sp_n.map(|e| (e.am, e.tiefster));
        // Zusätzlich zurückgelegtes Geld (Sparrate des Szenarios) am Ende der 12 Monate.
        let gebunden_mehr = nachher.gebunden(konto, bis_12) - vorher.gebunden(konto, bis_12);
        sonst_geaendert |= geaendert;
        let geaendert = geaendert || gebunden_mehr != Cent::NULL;
        if gebunden_mehr > Cent::NULL {
            gebunden_neu = true;
        }
        // Je Konto ein Satz (Review 4): Beginn eines Engpasses, tiefster Stand, ein späterer Engpass
        // und der Stand in 12 Monaten – in dieser zeitlichen Reihenfolge.
        let mut teile: Vec<String> = Vec::new();
        let tief_teil = |teile: &mut Vec<String>| {
            teile.push(format!(
                "tiefster Stand {} am {} statt {} am {}",
                tief_n.betrag.anzeigen(),
                datum::anzeigen_kurz(tief_n.am),
                tief_v.betrag.anzeigen(),
                datum::anzeigen_kurz(tief_v.am)
            ));
        };
        let beginn = |e: &Engpass| {
            if e.schon_heute {
                format!("schon heute unter der Grenze ({})", e.stand.anzeigen())
            } else if konto.is_some() && tief_n.am == e.am {
                format!("Engpass ab {}", datum::anzeigen_kurz(e.am))
            } else {
                format!(
                    "Engpass ab {} ({})",
                    datum::anzeigen_kurz(e.am),
                    e.stand.anzeigen()
                )
            }
        };
        match (e_v, e_n) {
            (None, Some(e)) => {
                neuer_engpass = true;
                teile.push(beginn(e));
            }
            (Some(v), Some(n)) if n.tiefster < v.tiefster => {
                neuer_engpass = true;
                teile.push(format!("{}, tiefer als bisher", beginn(n)));
            }
            (Some(_), None) => {
                geloest = true;
                teile.push("der Engpass entfällt".into());
            }
            _ => {}
        }
        if konto.is_some() && tief_anders {
            tief_teil(&mut teile);
        }
        match (sp_v, sp_n) {
            (None, Some(e)) => {
                spaeter_neu = true;
                teile.push(format!(
                    "{} ab {} ({})",
                    if e_n.is_some() {
                        "danach erneut Engpass"
                    } else {
                        "später Engpass"
                    },
                    datum::anzeigen_kurz(e.am),
                    e.stand.anzeigen()
                ));
            }
            (Some(_), None) => teile.push("der spätere Engpass entfällt".into()),
            _ => {}
        }
        // Der Stand in 12 Monaten (oder so weit die Vorschau reicht), wenn er sich ändert.
        if let Some(p) = stand_vergleich
            .last()
            .filter(|p| p.vorher.betrag != p.nachher.betrag)
            && (konto.is_none() || tief_anders || stand_anders)
        {
            teile.push(format!(
                "in {} Monaten {} statt {}",
                p.monate, p.nachher.betrag.text, p.vorher.betrag.text
            ));
        }
        if gebunden_mehr > Cent::NULL {
            // Frei = Stand − zweckgebunden. Kommt das Geld per Umbuchung herein, bleibt frei gleich.
            let stand = |p: &Prognose| {
                p.verlauf(konto, prognose::Linie::Sicher)
                    .get(bis_12)
                    .copied()
                    .unwrap_or_default()
                    - p.gebunden(konto, bis_12)
            };
            let frei_weniger = stand(vorher) - stand(nachher);
            teile.push(if frei_weniger > Cent::NULL {
                format!(
                    "bis {} {} zusätzlich zurückgelegt – „frei“ sinkt um {}",
                    datum::anzeigen(vorher.tag(bis_12)),
                    gebunden_mehr.anzeigen(),
                    frei_weniger.anzeigen()
                )
            } else {
                format!(
                    "bis {} {} zusätzlich zurückgelegt (zweckgebunden)",
                    datum::anzeigen(vorher.tag(bis_12)),
                    gebunden_mehr.anzeigen()
                )
            });
        }
        if !teile.is_empty() {
            saetze.push(format!("{name}: {}.", teile.join(", ")));
        }
        wirkung.push(KontoWirkung {
            konto_id: konto,
            name,
            niedrigster_vorher: tief_v.kennzahl,
            niedrigster_nachher: tief_n.kennzahl,
            frei_vorher: frei_v.kennzahl,
            frei_nachher: frei_n.kennzahl,
            engpass_vorher: e_v.map(Engpass::titel).unwrap_or_default(),
            engpass_nachher: e_n.map(Engpass::titel).unwrap_or_default(),
            geaendert,
            prognose: stand_vergleich,
            spaeter_vorher: sp_v.map(Engpass::titel).unwrap_or_default(),
            spaeter_nachher: sp_n.map(Engpass::titel).unwrap_or_default(),
        });
    }
    // Frei bis zum nächsten Eingang (alle Haushaltskonten) steht als erster Satz da.
    let frei_v = Cent::new(wirkung[0].frei_vorher.betrag.cent);
    let frei_n = Cent::new(wirkung[0].frei_nachher.betrag.cent);
    saetze.insert(
        0,
        match frei_n.cmp(&frei_v) {
            std::cmp::Ordering::Less => format!(
                "„Frei bis zum nächsten Eingang“ sinkt von {} auf {}.",
                frei_v.anzeigen(),
                frei_n.anzeigen()
            ),
            std::cmp::Ordering::Greater => format!(
                "„Frei bis zum nächsten Eingang“ steigt von {} auf {}.",
                frei_v.anzeigen(),
                frei_n.anzeigen()
            ),
            std::cmp::Ordering::Equal => format!(
                "„Frei bis zum nächsten Eingang“ ändert sich nicht ({}).",
                frei_v.anzeigen()
            ),
        },
    );
    if engpaesse_nachher.is_empty() {
        saetze.push("Kein Konto rutscht in den nächsten 90 Tagen unter die Untergrenze.".into());
    }
    let etwas_geaendert = wirkung.iter().any(|w| w.geaendert);
    let nur_spaeter = !wirkung.iter().any(|w| {
        w.niedrigster_vorher.betrag != w.niedrigster_nachher.betrag
            || w.frei_vorher.betrag != w.frei_nachher.betrag
            || w.engpass_vorher != w.engpass_nachher
    });
    let (bewertung, zustand) = if neuer_engpass {
        ("Engpass entsteht", "engpass")
    } else if spaeter_neu {
        ("Engpass entsteht später", "achtung")
    } else if frei_n.ist_negativ() && frei_n < frei_v {
        ("Reserve unterschritten", "achtung")
    } else if geloest {
        ("Engpass gelöst", "gut")
    } else if gebunden_neu && !sonst_geaendert {
        // Nur zurückgelegt: Der Stand bleibt, aber das Geld ist gebunden (Review 4).
        ("Geld wird zurückgelegt", "gut")
    } else if !etwas_geaendert {
        ("keine Änderung in 12 Monaten", "neutral")
    } else if nur_spaeter {
        ("wirkt erst nach 90 Tagen", "neutral")
    } else {
        ("tragbar", "gut")
    };
    let bis = nachher.heute + Duration::days(TAGE as i64);
    let zahlungen = nachher
        .ereignisse
        .iter()
        .filter(|e| e.simuliert && e.datum <= bis)
        .take(24)
        .map(|e| SimulierteZahlung {
            datum: datum::anzeigen_kurz(e.datum),
            text: e.text.clone(),
            konto: nachher
                .konto(e.konto_id)
                .map(|k| k.name.clone())
                .unwrap_or_default(),
            betrag: e.real.into(),
            herkunft: "simuliert".into(),
        })
        .collect();
    SzenarioErgebnis {
        aenderungen: beschreibung,
        saetze,
        bewertung: bewertung.into(),
        zustand: zustand.into(),
        wirkung,
        zahlungen,
    }
}

fn rechnen_mit(
    g: &Grundlage,
    vorher: &Prognose,
    s: &SzenarioEingabe,
) -> Ergebnis<SzenarioErgebnis> {
    let (aenderungen, saetze) = alle_lesen(g, &s.aenderungen)?;
    let kennung = match s.id {
        Some(id) => id.to_string(),
        None => "entwurf".to_string(),
    };
    let nachher = g.prognose(&aenderungen, Some(&kennung));
    Ok(vergleichen(vorher, &nachher, saetze))
}

/// Rechnet ein Szenario durch. Geändert wird dabei nichts.
pub fn rechnen(h: &Haushalt, s: &SzenarioEingabe, heute: Tag) -> Ergebnis<SzenarioErgebnis> {
    let g = Grundlage::laden_bis(h, heute, prognose::prognose_ende(heute))?;
    let vorher = g.prognose(&[], None);
    rechnen_mit(&g, &vorher, s)
}

fn gespeicherte(h: &Haushalt) -> Ergebnis<Vec<SzenarioEingabe>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, name FROM szenario ORDER BY id")?;
    let mut liste: Vec<SzenarioEingabe> = stmt
        .query_map([], |r| {
            Ok(SzenarioEingabe {
                id: Some(r.get(0)?),
                name: r.get(1)?,
                aenderungen: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut stmt = h.conn.prepare(
        "SELECT szenario_id, angaben FROM szenario_aenderung ORDER BY szenario_id, position, id",
    )?;
    let zeilen: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, angaben) in zeilen {
        if let (Some(s), Ok(e)) = (
            liste.iter_mut().find(|s| s.id == Some(id)),
            serde_json::from_str::<AenderungEingabe>(&angaben),
        ) {
            s.aenderungen.push(e);
        }
    }
    Ok(liste)
}

/// Die Ansicht „Plan › Was wäre wenn“: gespeicherte Szenarien mit ihrer Wirkung und die Auswahlfelder.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<SzenarienAnsicht> {
    let hinweis = "Gerechnet mit der Vorschau „mit Sicherheit“. Ein Szenario ändert den Plan nicht – erst „In den Plan übernehmen“ tut das. Gebucht oder überwiesen wird nie von selbst.".to_string();
    let g = Grundlage::laden_bis(h, heute, prognose::prognose_ende(heute))?;
    let vorher = g.prognose(&[], None);
    let mut gespeichert = Vec::new();
    for s in gespeicherte(h)? {
        // Verweist ein gespeichertes Szenario auf etwas, das es nicht mehr gibt, bleibt es ohne die Änderung sichtbar.
        let lesbar: Vec<AenderungEingabe> = s
            .aenderungen
            .iter()
            .filter(|e| lesen(&g, e).is_ok())
            .cloned()
            .collect();
        let eingabe = SzenarioEingabe {
            aenderungen: lesbar,
            ..s
        };
        let ergebnis = rechnen_mit(&g, &vorher, &eingabe)?;
        gespeichert.push(GespeichertesSzenario { eingabe, ergebnis });
    }
    let laufend = Monat::von(heute);
    Ok(SzenarienAnsicht {
        leer: !super::hat_plan(h)?,
        gespeichert,
        auswahl: SzenarioAuswahl {
            konten: blatt::auswahl(h)?.konten,
            posten: g
                .posten
                .iter()
                .filter(|p| p.art == Art::Fest && p.bis.is_none_or(|bis| bis >= heute))
                .map(|p| Wahl {
                    id: p.id,
                    name: format!(
                        "{} ({}, {})",
                        p.name,
                        termine::betrag_am(p, heute).anzeigen(),
                        p.rhythmus.anzeige()
                    ),
                })
                .collect(),
            monate: (0..prognose::MONATE as i32)
                .map(|n| laufend.plus(n))
                .map(|m| MonatWahl {
                    wert: m.text(),
                    text: m.titel(),
                })
                .collect(),
            rhythmen: Rhythmus::wahl(false),
        },
        leisten: super::leisten::vorbelegung(h, heute)?,
        heute: datum::anzeigen(heute),
        hinweis,
        frage: crate::ki::szenario_frage::hilfe(h)?,
    })
}

/// Speichert ein Szenario (legt an oder ersetzt). Der Plan bleibt unverändert.
pub fn speichern(h: &Haushalt, s: &SzenarioEingabe, heute: Tag) -> Ergebnis<i64> {
    h.schreibbar()?;
    if s.name.trim().is_empty() {
        return ungueltig("Das Szenario braucht einen Namen.");
    }
    if s.aenderungen.is_empty() {
        return ungueltig("Ein Szenario braucht mindestens eine Änderung.");
    }
    let g = Grundlage::laden(h, heute)?;
    alle_lesen(&g, &s.aenderungen)?;
    let schritt = h.schritt()?;
    let id = match s.id {
        Some(id) => {
            let da = h.conn.execute(
                "UPDATE szenario SET name = ?2 WHERE id = ?1",
                params![id, s.name.trim()],
            )?;
            if da == 0 {
                return ungueltig("Dieses Szenario gibt es nicht mehr.");
            }
            h.conn.execute(
                "DELETE FROM szenario_aenderung WHERE szenario_id = ?1",
                params![id],
            )?;
            id
        }
        None => {
            h.conn.execute(
                "INSERT INTO szenario(name, angelegt) VALUES (?1, ?2)",
                params![s.name.trim(), datum::iso(heute)],
            )?;
            h.conn.last_insert_rowid()
        }
    };
    for (position, e) in s.aenderungen.iter().enumerate() {
        h.conn.execute(
            "INSERT INTO szenario_aenderung(szenario_id, position, angaben) VALUES (?1, ?2, ?3)",
            params![id, position as i64, serde_json::to_string(e)?],
        )?;
    }
    h.protokollieren(
        Quelle::Hand,
        "szenario",
        &format!(
            "Szenario „{}“ gespeichert (Plan unverändert)",
            s.name.trim()
        ),
    )?;
    schritt.commit()?;
    Ok(id)
}

pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "DELETE FROM szenario_aenderung WHERE szenario_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM szenario WHERE id = ?1", params![id])?;
    Ok(())
}

/// Trägt eine Änderung in den echten Plan ein. Überwiesen oder gebucht wird nichts.
pub(crate) fn in_den_plan(h: &Haushalt, g: &Grundlage, a: &Aenderung) -> Ergebnis<()> {
    let heute = g.heute;
    match a {
        Aenderung::Verschieben { posten_id, tage } => {
            let p = super::posten_laden(h, *posten_id)?;
            // Der nächste offene Termin, wie die Vorschau ihn sieht.
            let vorschau = g.prognose(&[], None);
            let Some(naechster) = vorschau
                .ereignisse
                .iter()
                .filter(|e| e.posten_id == Some(p.id))
                .min_by_key(|e| e.faellig)
            else {
                return ungueltig("Dieser Planposten hat keinen offenen Termin mehr.");
            };
            let Some(termin) = termine::termine(&p, Monat::von(heute).plus(-3), Monat::von(g.ende))
                .into_iter()
                .find(|t| !t.entfaellt && t.datum == naechster.faellig)
            else {
                return ungueltig("Dieser Planposten hat keinen offenen Termin mehr.");
            };
            let bisher = p.ausnahmen.iter().find(|x| x.monat == termin.monat);
            super::ausnahme_setzen(
                h,
                p.id,
                &Ausnahme {
                    monat: termin.monat,
                    entfaellt: false,
                    betrag: bisher.and_then(|x| x.betrag),
                    datum: Some((naechster.datum + Duration::days(*tage)).max(heute)),
                },
            )
        }
        Aenderung::Ausblenden {
            posten_id,
            ab,
            nur_monat,
        } => {
            let p = super::posten_laden(h, *posten_id)?;
            if *nur_monat {
                super::ausnahme_setzen(
                    h,
                    p.id,
                    &Ausnahme {
                        monat: *ab,
                        entfaellt: true,
                        betrag: None,
                        datum: None,
                    },
                )
            } else {
                let letzter = ab.erster() - Duration::days(1);
                if letzter < p.ab {
                    return super::posten_loeschen(h, p.id);
                }
                let mut angaben = p.angaben.clone();
                angaben.bis = Some(p.bis.map_or(letzter, |b| b.min(letzter)));
                super::posten_aendern(h, p.id, &angaben)
            }
        }
        Aenderung::Betrag {
            posten_id,
            ab,
            betrag,
        } => super::betrag_aendern_ab(h, *posten_id, ab.erster(), *betrag),
        Aenderung::Sparrate {
            name,
            konto_id,
            gegenkonto_id,
            ab,
            betrag,
        } => {
            if let Some(ziel) = gegenkonto_id {
                super::posten_anlegen(
                    h,
                    &NeuerPlanposten {
                        gegenkonto_id: Some(*ziel),
                        ..NeuerPlanposten::monatlich(
                            name,
                            *konto_id,
                            Richtung::Umbuchung,
                            *betrag,
                            1,
                            ab.erster(),
                        )
                    },
                )?;
            }
            // Das Zurückgelegte ist gebunden: ein Topf ohne Ziel, dessen erste Zuführung im Startmonat liegt.
            let stichtag = (ab.erster() - Duration::days(1)).max(heute);
            ruecklagen::topf_anlegen(
                h,
                &NeuerTopf {
                    zufuehrung: *betrag,
                    zufuehrung_tag: 1,
                    ..NeuerTopf::einfach(
                        name,
                        TopfArt::Sonstiges,
                        gegenkonto_id.unwrap_or(*konto_id),
                        Cent::NULL,
                    )
                },
                Cent::NULL,
                stichtag,
            )?;
            Ok(())
        }
        Aenderung::Einmalig {
            name,
            konto_id,
            datum,
            betrag,
            einnahme,
        } => {
            super::posten_anlegen(
                h,
                &NeuerPlanposten {
                    rhythmus: Rhythmus::Einmalig,
                    ..NeuerPlanposten::monatlich(
                        name,
                        *konto_id,
                        if *einnahme {
                            Richtung::Einnahme
                        } else {
                            Richtung::Ausgabe
                        },
                        *betrag,
                        datum.day(),
                        *datum,
                    )
                },
            )?;
            Ok(())
        }
        Aenderung::Raten {
            name,
            konto_id,
            erste,
            raten,
        } => {
            let Some(rate) = raten.first() else {
                return Ok(());
            };
            let erster_monat = Monat::von(*erste);
            let id = super::posten_anlegen(
                h,
                &NeuerPlanposten {
                    bis: Some(erster_monat.plus(raten.len() as i32 - 1).letzter()),
                    ..NeuerPlanposten::monatlich(
                        name,
                        *konto_id,
                        Richtung::Ausgabe,
                        *rate,
                        erste.day(),
                        *erste,
                    )
                },
            )?;
            for (n, r) in raten.iter().enumerate().filter(|(_, r)| *r != rate) {
                super::betrag_nur_im_monat(h, id, erster_monat.plus(n as i32), *r)?;
            }
            Ok(())
        }
        Aenderung::Neu { angaben } => {
            super::posten_anlegen(h, angaben)?;
            Ok(())
        }
    }
}

/// Ausdrückliche Übernahme: Alle Änderungen des Szenarios werden in den echten Plan eingetragen.
/// Danach gibt es das Szenario nicht mehr – es ist jetzt der Plan.
pub fn uebernehmen(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let Some(s) = gespeicherte(h)?.into_iter().find(|s| s.id == Some(id)) else {
        return ungueltig("Dieses Szenario gibt es nicht mehr.");
    };
    let schritt = h.schritt()?;
    for e in &s.aenderungen {
        // Nach jeder Änderung neu laden: Die nächste Änderung sieht den Plan, wie er jetzt ist.
        let g = Grundlage::laden(h, heute)?;
        let (a, _) = lesen(&g, e)?;
        in_den_plan(h, &g, &a)?;
    }
    loeschen(h, id)?;
    h.protokollieren(
        Quelle::Hand,
        "szenario",
        &format!("Szenario „{}“ in den Plan übernommen", s.name),
    )?;
    schritt.commit()
}
