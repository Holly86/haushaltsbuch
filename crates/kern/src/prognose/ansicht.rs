//! Fertige Ansicht „Geld › Vorschau“: Texte und Zahlen für Diagramm, Tabellen und Kennzahlen.
//! Gerechnet wird in `prognose`; hier wird nur zusammengestellt und beschriftet.

use super::{
    Engpass, Ereignis, Grundlage, Herkunft, Linie, Prognose, TAGE, engpaesse, frei_bis_eingang,
    niedrigster_stand, schluessel,
};
use crate::aufgaben::{self, Antwort};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::plan;
use crate::plan::kalender::Monat;
use crate::plan::ruecklagen::{self, TopfDaten};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use time::Duration;

/// In der Tabelle „Nächste Termine“ stehen die Zahlungen der nächsten so vielen Tage.
const TERMINE_TAGE: i64 = 31;

#[derive(Clone, Debug, Serialize)]
pub struct TagPunkt {
    /// „01.12.2026“
    pub datum: String,
    pub real: BetragAnzeige,
    pub sicher: BetragAnzeige,
}

#[derive(Clone, Debug, Serialize)]
pub struct MonatPunkt {
    /// „Dezember 2026“
    pub monat: String,
    /// „31.12.2026“
    pub stichtag: String,
    pub real: BetragAnzeige,
    pub sicher: BetragAnzeige,
}

#[derive(Clone, Debug, Serialize)]
pub struct Marke {
    /// Stelle in `tage` (0 = heute).
    pub stelle: usize,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Achsenwert {
    pub cent: i64,
    /// „5.000 €“
    pub text: String,
}

/// Alles, was das Diagramm außer den Tageswerten braucht. Die Oberfläche setzt nur noch Punkte.
#[derive(Clone, Debug, Serialize)]
pub struct Diagramm {
    /// Unterer und oberer Rand der Hochachse in Cent.
    pub unten: i64,
    pub oben: i64,
    pub achse: Vec<Achsenwert>,
    /// Waagerechte Linie: Mindestreserve (Summe) oder Untergrenze (einzelnes Konto). Fehlt bei 0.
    pub grenze: Option<BetragAnzeige>,
    pub grenze_titel: String,
    /// Beschriftungen der Zeitachse (heute und jeder Monatsanfang).
    pub zeit: Vec<Marke>,
    pub tiefpunkt: Marke,
    pub engpass: Option<Marke>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TerminZeile {
    /// „01.12.“ oder bei Budgets „01.12.–31.12.“
    pub datum: String,
    pub text: String,
    pub konto: String,
    pub betrag: BetragAnzeige,
    /// Nur wenn „mit Sicherheit“ ein anderer Betrag gilt (Gehalt).
    pub sicher: Option<BetragAnzeige>,
    /// „geplant“, „erwartet · mit Sicherheit 90 %“, „geschätzt (Budget)“, „vorgemerkt“, „überfällig“
    pub herkunft: String,
    /// Nur für die Farbe: „gut“, „achtung“, „info“, „neutral“.
    pub herkunft_art: String,
}

/// Ein Bereich der Vorschau: die Haushaltskonten zusammen oder ein einzelnes Konto.
#[derive(Clone, Debug, Serialize)]
pub struct Bereich {
    /// „gesamt“ oder „konto:3“
    pub kennung: String,
    pub titel: String,
    /// Stand heute (bei einem Konto dieselbe Kennzahl wie auf Start und in Konten).
    pub heute: Kennzahl,
    pub frei: Kennzahl,
    pub niedrigster: Kennzahl,
    /// Heute in Rücklagen gebundenes Geld im Bereich (dieselbe Kennzahl wie in Plan › Rücklagen).
    /// Fehlt, wenn dort nichts gebunden ist.
    pub zweckgebunden: Option<Kennzahl>,
    pub diagramm: Diagramm,
    /// Heute und die nächsten 90 Tage.
    pub tage: Vec<TagPunkt>,
    pub monate: Vec<MonatPunkt>,
    pub termine: Vec<TerminZeile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EngpassAnzeige {
    pub konto_id: i64,
    /// Offene Aufgabe zu diesem Engpass; fehlt, wenn schon entschieden wurde.
    pub aufgabe_id: Option<i64>,
    pub titel: String,
    pub grund: String,
    pub vorschlag: String,
    pub termin: Option<String>,
    pub antworten: Vec<Antwort>,
}

#[derive(Clone, Debug, Serialize)]
pub struct KontoUeberblick {
    pub konto_id: i64,
    pub name: String,
    pub heute: BetragAnzeige,
    /// Kennzahl-Name des Stands heute, z. B. „kontostand:3“.
    pub heute_schluessel: String,
    pub niedrigster: BetragAnzeige,
    pub niedrigster_schluessel: String,
    /// „02.12.“ oder „heute“
    pub am: String,
    pub bewertung: String,
    /// „gut“, „achtung“, „engpass“, „neutral“
    pub zustand: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LiquiditaetAnsicht {
    /// Ohne Planposten gibt es keine Vorschau; dann sind die Listen leer.
    pub leer: bool,
    /// „Gehälter zu 90 %“
    pub sicher_titel: String,
    pub real_titel: String,
    pub hinweis: String,
    pub bereiche: Vec<Bereich>,
    pub engpaesse: Vec<EngpassAnzeige>,
    pub konten: Vec<KontoUeberblick>,
}

/// Ganze Euro ohne Nachkommastellen: „5.000 €“.
fn glatt(c: Cent) -> String {
    format!("{} €", c.zahl().trim_end_matches(",00"))
}

/// Hochachse: 0 ist immer dabei; höchstens etwa sechs Schritte in glatten Beträgen.
fn achse(werte: impl Iterator<Item = Cent>) -> (i64, i64, Vec<Achsenwert>) {
    let (mut unten, mut oben) = (0i64, 0i64);
    for w in werte {
        unten = unten.min(w.als_cent());
        oben = oben.max(w.als_cent());
    }
    let spanne = (oben - unten).max(10_000);
    let mut schritt = 10_000i64; // 100 €
    'suche: loop {
        for faktor in [1, 2, 5] {
            if spanne / (schritt * faktor) <= 5 {
                schritt *= faktor;
                break 'suche;
            }
        }
        schritt *= 10;
    }
    let unten = unten.div_euclid(schritt) * schritt;
    let oben = (oben + schritt - 1).div_euclid(schritt) * schritt;
    let oben = if oben == unten { unten + schritt } else { oben };
    let achse = (0..=(oben - unten) / schritt)
        .map(|n| {
            let cent = unten + n * schritt;
            Achsenwert {
                cent,
                text: glatt(Cent::new(cent)),
            }
        })
        .collect();
    (unten, oben, achse)
}

fn herkunft_text(e: &Ereignis, p: &Prognose) -> (String, &'static str) {
    if e.simuliert {
        return ("simuliert".into(), "info");
    }
    if e.faellig < e.datum {
        return (
            format!("überfällig seit {}", datum::anzeigen_kurz(e.faellig)),
            "achtung",
        );
    }
    match e.herkunft {
        Herkunft::Vorgemerkt => ("vorgemerkt".into(), "info"),
        Herkunft::Geplant if e.umbuchung => ("geplant · Umbuchung".into(), "neutral"),
        Herkunft::Geplant => ("geplant".into(), "neutral"),
        Herkunft::Erwartet => (format!("erwartet · mit Sicherheit {} %", p.prozent), "gut"),
        Herkunft::Geschaetzt if e.aus_historie => {
            ("geschätzt (bisherige Ausgaben)".into(), "neutral")
        }
        Herkunft::Geschaetzt => ("geschätzt (Budget)".into(), "neutral"),
    }
}

fn termine(p: &Prognose, konto: Option<i64>) -> Vec<TerminZeile> {
    let bis = p.heute + Duration::days(TERMINE_TAGE);
    let name = |id: i64| p.konto(id).map(|k| k.name.clone()).unwrap_or_default();
    let mut zeilen: Vec<(Tag, TerminZeile)> = Vec::new();
    // Budgets: je Posten eine Zeile für den ganzen Zeitraum statt einer je Tag.
    let mut budgets: Vec<(i64, Tag, Tag, Cent, &Ereignis)> = Vec::new();
    for e in p
        .ereignisse
        .iter()
        .filter(|e| e.datum <= bis && p.gehoert(e, konto))
    {
        if e.herkunft == Herkunft::Geschaetzt {
            let posten = e.posten_id.unwrap_or_default();
            match budgets.iter_mut().find(|b| b.0 == posten) {
                Some(b) => {
                    b.2 = e.datum;
                    b.3 += e.real;
                }
                None => budgets.push((posten, e.datum, e.datum, e.real, e)),
            }
            continue;
        }
        // In der Summe erscheint eine Umbuchung zwischen zwei Haushaltskonten einmal (beim Abgang).
        let intern = konto.is_none()
            && e.umbuchung
            && e.gegenkonto_id
                .and_then(|g| p.konto(g))
                .is_some_and(|g| g.zaehlt);
        if intern && e.eingang {
            let abgang_dabei = p.ereignisse.iter().any(|x| {
                x.posten_id == e.posten_id && x.faellig == e.faellig && !x.eingang && x.datum <= bis
            });
            if abgang_dabei {
                continue;
            }
        }
        let (herkunft, herkunft_art) = herkunft_text(e, p);
        let konto_text = match (e.umbuchung, e.gegenkonto_id) {
            (true, Some(g)) if e.eingang => format!("{} → {}", name(g), name(e.konto_id)),
            (true, Some(g)) => format!("{} → {}", name(e.konto_id), name(g)),
            _ => name(e.konto_id),
        };
        zeilen.push((
            e.datum,
            TerminZeile {
                datum: datum::anzeigen_kurz(e.datum),
                text: e.text.clone(),
                konto: konto_text,
                betrag: if intern {
                    e.real.betrag().into()
                } else {
                    e.real.into()
                },
                sicher: (e.sicher != e.real).then(|| e.sicher.into()),
                herkunft,
                herkunft_art: herkunft_art.into(),
            },
        ));
    }
    for (_, von, bis, summe, e) in budgets {
        let (herkunft, herkunft_art) = herkunft_text(e, p);
        zeilen.push((
            von,
            TerminZeile {
                datum: format!(
                    "{}–{}",
                    datum::anzeigen_kurz(von),
                    datum::anzeigen_kurz(bis)
                ),
                text: e.text.clone(),
                konto: name(e.konto_id),
                betrag: summe.into(),
                sicher: None,
                herkunft,
                herkunft_art: herkunft_art.into(),
            },
        ));
    }
    zeilen.sort_by_key(|z| z.0);
    zeilen.into_iter().map(|z| z.1).collect()
}

fn bereich(
    p: &Prognose,
    toepfe: &[TopfDaten],
    konto: Option<i64>,
    engpass: Option<&Engpass>,
) -> Bereich {
    let real = p.verlauf(konto, Linie::Real);
    let sicher = p.verlauf(konto, Linie::Sicher);
    let letzte = TAGE.min(real.len() - 1);
    let tag = |stelle: usize| p.heute + Duration::days(stelle as i64);
    let tage: Vec<TagPunkt> = (0..=letzte)
        .map(|s| TagPunkt {
            datum: datum::anzeigen(tag(s)),
            real: real[s].into(),
            sicher: sicher[s].into(),
        })
        .collect();
    let (titel, heute, grenze, grenze_titel) = match konto.and_then(|id| p.konto(id)) {
        Some(k) => (
            k.name.clone(),
            k.start.clone(),
            p.untergrenze,
            "Untergrenze je Konto",
        ),
        None => (
            "Haushaltskonten zusammen".to_string(),
            Kennzahl {
                schluessel: schluessel::HAUSHALTSKONTEN_HEUTE.into(),
                titel: "Haushaltskonten heute".into(),
                betrag: p.start(None).into(),
                rechenweg: p
                    .konten
                    .iter()
                    .filter(|k| k.zaehlt)
                    .map(|k| RechenZeile {
                        text: k.name.clone(),
                        betrag: k.start.betrag.clone(),
                    })
                    .collect(),
                untertitel: None,
            },
            p.reserve,
            "Mindestreserve",
        ),
    };
    let tief = niedrigster_stand(p, konto);
    let (unten, oben, achsenwerte) = achse(
        real[..=letzte]
            .iter()
            .chain(sicher[..=letzte].iter())
            .copied()
            .chain([grenze, p.start(konto)]),
    );
    let mut zeit = vec![Marke {
        stelle: 0,
        text: datum::anzeigen_kurz(p.heute),
    }];
    for s in 1..=letzte {
        // Monatsanfänge; der erste nur, wenn er nicht direkt neben „heute“ klebt.
        if tag(s).day() == 1 && s >= 6 && s + 4 <= letzte {
            zeit.push(Marke {
                stelle: s,
                text: datum::anzeigen_kurz(tag(s)),
            });
        }
    }
    zeit.push(Marke {
        stelle: letzte,
        text: datum::anzeigen_kurz(tag(letzte)),
    });
    Bereich {
        kennung: match konto {
            Some(id) => format!("konto:{id}"),
            None => "gesamt".into(),
        },
        titel,
        heute,
        frei: frei_bis_eingang(p, konto).kennzahl,
        zweckgebunden: Some(ruecklagen::gebunden(toepfe, konto, p.heute))
            .filter(|k| !k.rechenweg.is_empty()),
        diagramm: Diagramm {
            unten,
            oben,
            achse: achsenwerte,
            grenze: (grenze != Cent::NULL).then(|| grenze.into()),
            grenze_titel: grenze_titel.into(),
            zeit,
            tiefpunkt: Marke {
                stelle: (tief.am - p.heute).whole_days() as usize,
                text: format!("tiefster Stand {}", datum::anzeigen_kurz(tief.am)),
            },
            engpass: engpass.map(|e| Marke {
                stelle: (e.am - p.heute).whole_days() as usize,
                text: format!("Engpass {}", datum::anzeigen_kurz(e.am)),
            }),
        },
        niedrigster: tief.kennzahl,
        tage,
        monate: p
            .monatsenden(konto)
            .into_iter()
            .map(|(monat, real, sicher): (Monat, Cent, Cent)| MonatPunkt {
                monat: monat.titel(),
                stichtag: datum::anzeigen(monat.letzter()),
                real: real.into(),
                sicher: sicher.into(),
            })
            .collect(),
        termine: termine(p, konto),
    }
}

/// Die Ansicht „Geld › Vorschau“.
pub fn liquiditaet(h: &Haushalt, heute: Tag) -> Ergebnis<LiquiditaetAnsicht> {
    if !plan::hat_plan(h)? {
        return Ok(LiquiditaetAnsicht {
            leer: true,
            sicher_titel: String::new(),
            real_titel: String::new(),
            hinweis: "Für die Vorschau braucht es einen Plan: Legen Sie im Bereich „Plan“ Gehälter, feste Ausgaben und Budgets an."
                .into(),
            bereiche: Vec::new(),
            engpaesse: Vec::new(),
            konten: Vec::new(),
        });
    }
    let g = Grundlage::laden(h, heute)?;
    let p = g.prognose(&[], None);
    // Für die Summe zählen nur Töpfe auf Haushaltskonten – wie in „Frei bis zum nächsten Eingang“.
    let toepfe_summe: Vec<TopfDaten> = g
        .toepfe
        .iter()
        .filter(|t| p.konto(t.topf.konto_id).is_some_and(|k| k.zaehlt))
        .cloned()
        .collect();
    let alle_engpaesse = engpaesse(&p);
    let offene = aufgaben::offene(h)?;
    let mut gesamt = bereich(&p, &toepfe_summe, None, None);
    if toepfe_summe.len() != g.toepfe.len()
        && let Some(k) = gesamt.zweckgebunden.as_mut()
    {
        // Nicht alle Töpfe liegen auf Haushaltskonten: Diese Summe ist eine andere Zahl als in Plan › Rücklagen.
        k.schluessel = format!("{}:haushaltskonten", k.schluessel);
        k.titel = "Zweckgebunden (Haushaltskonten)".into();
    }
    let mut bereiche = vec![gesamt];
    let mut konten = Vec::new();
    for k in &p.konten {
        let engpass = alle_engpaesse.iter().find(|e| e.konto_id == k.konto_id);
        bereiche.push(bereich(&p, &g.toepfe, Some(k.konto_id), engpass));
        let tief = niedrigster_stand(&p, Some(k.konto_id));
        let (bewertung, zustand) = match engpass {
            Some(_) => ("Engpass".to_string(), "engpass"),
            None if !super::engpass_moeglich(&k.art) => ("ohne Untergrenze".to_string(), "neutral"),
            None if p.untergrenze == Cent::NULL => ("bleibt im Plus".to_string(), "gut"),
            None => ("über der Untergrenze".to_string(), "gut"),
        };
        konten.push(KontoUeberblick {
            konto_id: k.konto_id,
            name: k.name.clone(),
            heute: k.start.betrag.clone(),
            heute_schluessel: k.start.schluessel.clone(),
            niedrigster: tief.betrag.into(),
            niedrigster_schluessel: schluessel::niedrigster_stand(Some(k.konto_id)),
            am: if tief.am == heute {
                "heute".into()
            } else {
                datum::anzeigen_kurz(tief.am)
            },
            bewertung,
            zustand: zustand.into(),
        });
    }
    let engpass_anzeigen = alle_engpaesse
        .iter()
        .map(|e| {
            let aufgabe = offene
                .iter()
                .find(|a| a.schluessel == e.aufgaben_schluessel());
            let start = p
                .konto(e.konto_id)
                .map(|k| Cent::new(k.start.betrag.cent))
                .unwrap_or_default();
            EngpassAnzeige {
                konto_id: e.konto_id,
                aufgabe_id: aufgabe.map(|a| a.id),
                titel: e.titel(),
                grund: e.grund(start),
                vorschlag: e.vorschlag_text(),
                termin: e.termin_text(heute),
                antworten: aufgabe.map(|a| a.antworten.clone()).unwrap_or_default(),
            }
        })
        .collect();
    Ok(LiquiditaetAnsicht {
        leer: false,
        sicher_titel: format!("Mit Sicherheit (Gehälter zu {} %)", p.prozent),
        real_titel: "Real (Gehälter zu 100 %)".into(),
        hinweis: format!(
            "Stand heute ist der gebuchte Kontostand. Danach folgen vorgemerkte, geplante und geschätzte Zahlungen. Überwiesen wird nie von selbst – Vorschläge führt der Mensch bei seiner Bank aus. Bankarbeitstage nach Bundesland {}.",
            p.bundesland
        ),
        bereiche,
        engpaesse: engpass_anzeigen,
        konten,
    })
}
