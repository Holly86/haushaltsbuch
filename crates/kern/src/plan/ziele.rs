//! P1 · Sparziele, Notfallreserve und der Vermögens- und Schuldenverlauf (Plan › Ziele).
//!
//! - **Tragbare Sparrate**: was laut Monatsblatt im Durchschnitt der nächsten zwölf Monate übrig bleibt
//!   (Jahreszahlungen eingerechnet), abzüglich der schon eingeplanten Zuführungen zu Rücklagen.
//! - **Sparziel**: Töpfe mit Ziel. Das Zieldatum folgt aus der eingestellten Zuführung – und daneben
//!   steht, wann es mit der tragbaren Rate zusätzlich erreicht wäre.
//! - **Notfallreserve**: Töpfe der Art „Notfall“ geteilt durch die notwendigen Ausgaben eines Monats
//!   (alle festen Ausgaben, dazu die Budgets der Kategorien aus `plan.notwendige_budgets`).
//! - **Verlauf**: Guthaben und Schulden an jedem Monatsende – vergangene Monate aus den Buchungen
//!   (`rechnen::kontostand`), der laufende und künftige aus der Vorschau „mit Sicherheit“.
//!   Schritt 9 · K: Zu den Schulden kommt die Restschuld jedes Kredits und Ratenkaufs laut
//!   Tilgungsplan ([`crate::vertraege::restschuld`], dieselbe Rechnung wie am Vertrag) – außer er
//!   wird schon als Konto geführt. Nach den zwölf Monaten der Vorschau folgt ein **Ausblick** mit
//!   Jahresenden bis zur letzten Rate (höchstens zehn Jahre), dann nur mit den Restschulden.

use super::blatt;
use super::kalender::Monat;
use super::ruecklagen::{self, TopfArt, TopfDaten};
use super::{Art, Richtung, termine};
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::{BetragAnzeige, Cent};
use crate::prognose::{Grundlage, Linie, MONATE, Prognose};
use crate::rechnen::{self, Kennzahl, RechenZeile};
use crate::vertraege::restschuld::{AlsKonto, Restschuld, als_konto};
use crate::vertraege::{self, zahlungen};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use time::Duration;

/// So viele vergangene Monatsenden zeigt der Verlauf höchstens.
const VERLAUF_ZURUECK: i32 = 12;
/// So viele Monate reicht der Ausblick mit den Restschulden höchstens (zehn Jahre).
const AUSBLICK_MONATE: i32 = 120;
/// Weiter als so viele Jahre wird kein Zieldatum gesucht.
const ZIEL_JAHRE: i64 = 40;

pub mod schluessel {
    pub const TRAGBARE_SPARRATE: &str = "tragbare_sparrate";
    pub const NOTFALLRESERVE: &str = "notfallreserve";
    pub const NOTWENDIGE_AUSGABEN: &str = "notwendige_ausgaben_monat";
    pub fn guthaben(monat: &str) -> String {
        format!("guthaben:{monat}")
    }
    pub fn schulden(monat: &str) -> String {
        format!("schulden:{monat}")
    }
    pub fn vermoegen(monat: &str) -> String {
        format!("vermoegen:{monat}")
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Sparziel {
    pub topf_id: i64,
    pub name: String,
    pub ziel: BetragAnzeige,
    /// Dieselbe Kennzahl wie in Plan › Rücklagen.
    pub reserviert: Kennzahl,
    pub fortschritt_promille: i64,
    /// „Mit 100,00 € im Monat erreicht am 01.07.2027.“
    pub mit_zufuehrung: String,
    /// „Mit der tragbaren Rate zusätzlich (… im Monat): am 01.03.2027.“ – leer, wenn es nichts zu sagen gibt.
    pub mit_tragbarer_rate: String,
    /// „gut“, „achtung“, „neutral“
    pub zustand: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Notfall {
    pub reserve: Kennzahl,
    pub notwendig: Kennzahl,
    /// „4,3 Monate“ – leer ohne notwendige Ausgaben im Plan.
    pub reichweite: String,
    /// „Ziel: 3 Monate = 9.600,00 €. Es fehlen 1.200,00 €.“
    pub ziel: String,
    /// „gut“, „achtung“, „neutral“
    pub zustand: String,
    pub hinweis: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct VerlaufZeile {
    /// „November 2026“
    pub monat: String,
    /// „30.11.2026“
    pub stichtag: String,
    pub guthaben: Kennzahl,
    pub schulden: Kennzahl,
    pub vermoegen: Kennzahl,
    /// „gebucht“ oder „erwartet“
    pub herkunft: String,
    /// Für den Balken: Anteil am größten Betrag des Verlaufs in Tausendsteln.
    pub guthaben_promille: i64,
    pub schulden_promille: i64,
    /// „Autokredit: letzte Rate am 01.12.2028 – danach frei: 289,00 €/Monat“ – für Kredite, deren
    /// letzte Rate in diesen Monat fällt.
    pub markierungen: Vec<String>,
}

/// Ein Jahresende nach den zwölf Monaten der Vorschau: nur die Restschulden laut Tilgungsplan.
#[derive(Clone, Debug, Serialize)]
pub struct AusblickZeile {
    /// „Dezember 2027“
    pub monat: String,
    pub stichtag: String,
    pub schulden: Kennzahl,
    pub schulden_promille: i64,
    pub markierungen: Vec<String>,
}

/// Verlauf je Monatsende, Ausblick je Jahresende und Warnungen (immer sichtbar).
#[derive(Clone, Debug)]
pub struct Verlauf {
    pub zeilen: Vec<VerlaufZeile>,
    pub ausblick: Vec<AusblickZeile>,
    pub warnungen: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ZieleAnsicht {
    /// Fehlt ohne Plan.
    pub tragbare_rate: Option<Kennzahl>,
    pub ziele: Vec<Sparziel>,
    pub notfall: Notfall,
    pub verlauf: Vec<VerlaufZeile>,
    pub verlauf_hinweis: String,
    /// Schritt 9 · K: Jahresenden nach der Vorschau, solange Kredite laufen (leer ohne Kredite).
    pub ausblick: Vec<AusblickZeile>,
    /// Satz über dem Ausblick: „Ab Dezember 2027 nur Jahresenden …“ – leer ohne Ausblick.
    pub ausblick_hinweis: String,
    /// Was im Verlauf fehlt oder doppelt sein könnte (Kredit ohne Tilgungsplan, unklares Konto).
    pub verlauf_warnungen: Vec<String>,
}

/// **Tragbare Sparrate**: Durchschnitt von „übrig laut Plan“ der nächsten zwölf Monate
/// (dieselbe Zahl wie im Monatsblatt), minus die schon eingeplanten Zuführungen zu Rücklagen.
pub fn tragbare_rate(h: &Haushalt, toepfe: &[TopfDaten], heute: Tag) -> Ergebnis<Kennzahl> {
    let erster = Monat::von(heute).plus(1);
    let mut summe = Cent::NULL;
    for n in 0..MONATE as i32 {
        let blatt = blatt::monatsblatt(h, erster.plus(n), heute)?;
        summe += Cent::new(blatt.uebrig_plan.cent);
    }
    let schnitt = Cent::new(summe.als_cent().div_euclid(MONATE as i64));
    let zufuehrungen: Cent = toepfe
        .iter()
        .filter(|t| {
            // Ein voller Topf nimmt nichts mehr auf.
            t.topf.ziel == Cent::NULL || t.bestand(heute).betrag < t.topf.ziel
        })
        .map(|t| t.topf.zufuehrung)
        .sum();
    let mut rechenweg = vec![RechenZeile {
        text: format!(
            "Übrig laut Monatsblatt, Durchschnitt {} bis {}",
            erster.titel(),
            erster.plus(MONATE as i32 - 1).titel()
        ),
        betrag: schnitt.into(),
    }];
    if zufuehrungen != Cent::NULL {
        rechenweg.push(RechenZeile {
            text: "Schon eingeplant: monatliche Zuführungen zu Rücklagen".into(),
            betrag: (-zufuehrungen).into(),
        });
    }
    Ok(Kennzahl {
        schluessel: schluessel::TRAGBARE_SPARRATE.into(),
        titel: "Tragbare Sparrate im Monat".into(),
        betrag: (schnitt - zufuehrungen).into(),
        rechenweg,
        untertitel: Some("zusätzlich zu den Rücklagen, im Durchschnitt von zwölf Monaten".into()),
    })
}

fn sparziel(t: &TopfDaten, tragbar: Option<Cent>, heute: Tag) -> Sparziel {
    let reserviert = ruecklagen::reserviert(t, heute);
    let bestand = Cent::new(reserviert.betrag.cent);
    let ziel = t.topf.ziel;
    let horizont = heute + Duration::days(366 * ZIEL_JAHRE);
    let erreicht = bestand >= ziel;
    let am = t.ziel_erreicht_am(heute, horizont);
    let mit_zufuehrung = if erreicht {
        "Das Ziel ist erreicht.".to_string()
    } else if t.topf.zufuehrung == Cent::NULL {
        "Ohne monatliche Zuführung wird das Ziel nicht erreicht.".to_string()
    } else {
        match am {
            Some(tag) => format!(
                "Mit {} im Monat erreicht am {}.",
                t.topf.zufuehrung.anzeigen(),
                datum::anzeigen(tag)
            ),
            None => format!(
                "Mit {} im Monat dauert es länger als {ZIEL_JAHRE} Jahre.",
                t.topf.zufuehrung.anzeigen()
            ),
        }
    };
    let mit_tragbarer_rate = match tragbar {
        Some(rate) if !erreicht && rate > Cent::NULL => {
            let mut schneller = t.clone();
            schneller.topf.angaben.zufuehrung = t.topf.zufuehrung + rate;
            match schneller.ziel_erreicht_am(heute, horizont) {
                Some(tag) if am != Some(tag) => format!(
                    "Mit der tragbaren Sparrate zusätzlich ({} im Monat): am {}.",
                    schneller.topf.zufuehrung.anzeigen(),
                    datum::anzeigen(tag)
                ),
                _ => String::new(),
            }
        }
        Some(_) if !erreicht => {
            "Laut Plan bleibt im Monat nichts übrig, um schneller zu sparen.".to_string()
        }
        _ => String::new(),
    };
    Sparziel {
        topf_id: t.topf.id,
        name: t.topf.name.clone(),
        ziel: ziel.into(),
        reserviert,
        fortschritt_promille: (bestand.als_cent() * 1000 / ziel.als_cent().max(1)).clamp(0, 1000),
        mit_zufuehrung,
        mit_tragbarer_rate,
        zustand: if erreicht {
            "gut"
        } else if am.is_none() {
            "achtung"
        } else {
            "neutral"
        }
        .into(),
    }
}

/// **Notwendige Ausgaben im Monat**: jede feste Ausgabe mit ihrem Monatsanteil (jährlich = ein Zwölftel)
/// und die Budgets der als notwendig eingestellten Kategorien.
pub fn notwendige_ausgaben(h: &Haushalt, g: &Grundlage, heute: Tag) -> Ergebnis<Kennzahl> {
    // U4: Kennungen (auch „id:42“ für eigene Kategorien), jeweils mit Unterkategorien.
    let notwendige_kategorien = einstellungen::kategorien_wahl::kategorie_ids(
        h,
        &einstellungen::lesen(h, "plan.notwendige_budgets")?,
    )?;
    let mut summe = Cent::NULL;
    let mut rechenweg = Vec::new();
    for p in g
        .posten
        .iter()
        .filter(|p| p.richtung == Richtung::Ausgabe && p.bis.is_none_or(|bis| bis >= heute))
    {
        let Some(abstand) = p.rhythmus.monate() else {
            continue;
        };
        if p.art == Art::Budget
            && !p
                .kategorie_id
                .is_some_and(|k| notwendige_kategorien.contains(&k))
        {
            continue;
        }
        let betrag = termine::betrag_am(p, heute.max(p.ab));
        let anteil = Cent::new(betrag.als_cent() / abstand as i64);
        if anteil == Cent::NULL {
            continue;
        }
        summe += anteil;
        rechenweg.push(RechenZeile {
            text: if abstand == 1 {
                p.name.clone()
            } else {
                format!(
                    "{} ({} {}, Monatsanteil)",
                    p.name,
                    betrag.anzeigen(),
                    p.rhythmus.anzeige()
                )
            },
            betrag: anteil.into(),
        });
    }
    Ok(Kennzahl {
        schluessel: schluessel::NOTWENDIGE_AUSGABEN.into(),
        titel: "Notwendige Ausgaben im Monat".into(),
        betrag: summe.into(),
        rechenweg,
        untertitel: Some("feste Ausgaben und notwendige Budgets laut Plan".into()),
    })
}

fn notfall(h: &Haushalt, g: &Grundlage, heute: Tag) -> Ergebnis<Notfall> {
    let toepfe: Vec<&TopfDaten> = g
        .toepfe
        .iter()
        .filter(|t| t.topf.art == TopfArt::Notfall)
        .collect();
    let mut reserve = Cent::NULL;
    let mut rechenweg = Vec::new();
    for t in &toepfe {
        let betrag = t.bestand(heute).betrag;
        reserve += betrag;
        rechenweg.push(RechenZeile {
            text: t.topf.name.clone(),
            betrag: betrag.into(),
        });
    }
    let notwendig = notwendige_ausgaben(h, g, heute)?;
    let monat = notwendig.betrag.cent;
    let ziel_monate = einstellungen::lesen(h, "plan.notfall_ziel_monate")?
        .trim()
        .parse::<i64>()
        .unwrap_or(3)
        .max(0);
    let (reichweite, ziel, zustand) = if monat <= 0 {
        (String::new(), String::new(), "neutral")
    } else {
        // Zehntel Monate, abgerundet – lieber eine Spur zu vorsichtig.
        let zehntel = reserve.als_cent() * 10 / monat;
        let ziel_betrag = Cent::new(monat * ziel_monate);
        let fehlt = ziel_betrag - reserve;
        (
            format!(
                "{},{} {}",
                zehntel / 10,
                zehntel % 10,
                if zehntel == 10 { "Monat" } else { "Monate" }
            ),
            if fehlt > Cent::NULL {
                format!(
                    "Ziel: {ziel_monate} Monate = {}. Es fehlen {}.",
                    ziel_betrag.anzeigen(),
                    fehlt.anzeigen()
                )
            } else {
                format!(
                    "Ziel: {ziel_monate} Monate = {}. Erreicht.",
                    ziel_betrag.anzeigen()
                )
            },
            if fehlt > Cent::NULL { "achtung" } else { "gut" },
        )
    };
    Ok(Notfall {
        reserve: Kennzahl {
            schluessel: schluessel::NOTFALLRESERVE.into(),
            titel: "Notfallreserve".into(),
            betrag: reserve.into(),
            rechenweg,
            untertitel: Some("Rücklagen der Art „Notfall“".into()),
        },
        notwendig,
        reichweite,
        ziel,
        zustand: zustand.into(),
        hinweis: if toepfe.is_empty() {
            "Noch keine Rücklage der Art „Notfall“. Legen Sie unter „Rücklagen“ eine an – dann steht hier, wie lange sie reicht."
                .into()
        } else if monat <= 0 {
            "Im Plan stehen noch keine festen Ausgaben – ohne sie lässt sich keine Reichweite rechnen.".into()
        } else {
            String::new()
        },
    })
}

/// Guthaben (Konten im Plus), Schulden (Konten im Minus, Kredite) und Vermögen (beides zusammen)
/// aus den Ständen je Konto an einem Stichtag.
fn drei_kennzahlen(
    monat: Monat,
    staende: &[(String, Cent)],
    notizen: &[String],
) -> (Kennzahl, Kennzahl, Kennzahl) {
    let text = monat.text();
    let stichtag = datum::anzeigen(monat.letzter());
    let teil =
        |name: &str, titel: &str, wahl: &dyn Fn(Cent) -> bool, mit_notizen: bool| -> Kennzahl {
            let mut zeilen: Vec<RechenZeile> = staende
                .iter()
                .filter(|(_, stand)| wahl(*stand) && *stand != Cent::NULL)
                .map(|(konto, stand)| RechenZeile {
                    text: konto.clone(),
                    betrag: (*stand).into(),
                })
                .collect();
            // Nie doppelt: Kredite, die schon als Konto zählen, stehen mit 0,00 € und Grund dabei.
            if mit_notizen {
                zeilen.extend(notizen.iter().map(|text| RechenZeile {
                    text: text.clone(),
                    betrag: Cent::NULL.into(),
                }));
            }
            Kennzahl {
                schluessel: name.to_string(),
                titel: format!("{titel} am {stichtag}"),
                betrag: zeilen
                    .iter()
                    .map(|z| Cent::new(z.betrag.cent))
                    .sum::<Cent>()
                    .into(),
                rechenweg: zeilen,
                untertitel: None,
            }
        };
    (
        teil(
            &schluessel::guthaben(&text),
            "Guthaben",
            &|c| !c.ist_negativ(),
            false,
        ),
        teil(
            &schluessel::schulden(&text),
            "Schulden",
            &|c| c.ist_negativ(),
            true,
        ),
        teil(&schluessel::vermoegen(&text), "Vermögen", &|_| true, true),
    )
}

/// Stände je Konto (Name, Betrag) an einem Stichtag.
type Staende = Vec<(String, Cent)>;

/// Ein Kredit oder Ratenkauf mit Tilgungsplan im Verlauf.
struct KreditImVerlauf {
    restschuld: Restschuld,
    als_konto: AlsKonto,
    /// Rate auf den Monat, die nach dem Ende frei wird (wie bei den frei werdenden Raten).
    frei: Cent,
}

/// Alle Verträge mit Tilgungsplan und was im Verlauf fehlt oder unklar ist.
fn kredite(h: &Haushalt) -> Ergebnis<(Vec<KreditImVerlauf>, Vec<String>)> {
    let mut liste = Vec::new();
    let mut warnungen = Vec::new();
    for v in vertraege::alle(h)? {
        if !v.art.mit_tilgung() {
            continue;
        }
        let restschuld = match Restschuld::laden(h, &v) {
            Ok(Some(r)) => r,
            Ok(None) => {
                if v.status == vertraege::Status::Laeuft {
                    warnungen.push(format!(
                        "„{}“ hat keinen Darlehensbetrag (bzw. keine regelmäßige Rate) – seine Restschuld fehlt in den Schulden.",
                        v.name
                    ));
                }
                continue;
            }
            Err(_) => {
                warnungen.push(format!(
                    "Für „{}“ lässt sich kein Tilgungsplan rechnen – seine Restschuld fehlt in den Schulden. Bitte die Angaben am Vertrag prüfen.",
                    v.name
                ));
                continue;
            }
        };
        let konto = als_konto(h, &v)?;
        if let AlsKonto::Unklar { namen } = &konto {
            warnungen.push(format!(
                "„{}“: Mehrere Kreditkonten passen zum Anbieter ({}). Die Restschuld laut Tilgungsplan zählt deshalb zusätzlich – bitte prüfen, ob sie doppelt ist.",
                v.name,
                namen.join(", ")
            ));
        }
        liste.push(KreditImVerlauf {
            frei: zahlungen::frei_im_monat(&v),
            restschuld,
            als_konto: konto,
        });
    }
    Ok((liste, warnungen))
}

/// Restschulden der Kredite am Stichtag. `mit_konten`: Die Kontostände sind bekannt – ein Kredit,
/// der als Konto geführt wird, zählt dann nicht noch einmal (nur ein Hinweis im Rechenweg).
fn kredit_staende(
    kredite: &[KreditImVerlauf],
    tag: Tag,
    mit_konten: bool,
) -> (Staende, Vec<String>) {
    let mut staende = Vec::new();
    let mut notizen = Vec::new();
    for k in kredite {
        if tag < k.restschuld.ab {
            continue;
        }
        let rest = k.restschuld.am(tag).betrag;
        if rest == Cent::NULL {
            continue;
        }
        let name = &k.restschuld.name;
        match &k.als_konto {
            AlsKonto::Ja { name: konto, .. } if mit_konten => notizen.push(format!(
                "{name}: als Konto „{konto}“ geführt – zählt nur dort ({} laut Tilgungsplan)",
                rest.anzeigen()
            )),
            AlsKonto::Ja { name: konto, .. } => staende.push((
                format!("{name} – Restschuld laut Tilgungsplan (Konto „{konto}“)"),
                -rest,
            )),
            _ => staende.push((format!("{name} – Restschuld laut Tilgungsplan"), -rest)),
        }
    }
    (staende, notizen)
}

/// „Autokredit: letzte Rate am 01.12.2028 – danach frei: 289,00 €/Monat“ für jede letzte Rate
/// nach `nach` (ausschließlich) bis `bis` (einschließlich).
fn markierungen(kredite: &[KreditImVerlauf], nach: Option<Tag>, bis: Tag) -> Vec<String> {
    let mut liste: Vec<(Tag, String)> = kredite
        .iter()
        .filter_map(|k| {
            let l = k.restschuld.letzte_rate()?;
            (l <= bis && nach.is_none_or(|n| l > n)).then(|| {
                let text = if k.frei > Cent::NULL {
                    format!(
                        "{}: letzte Rate am {} – danach frei: {}/Monat",
                        k.restschuld.name,
                        datum::anzeigen(l),
                        k.frei.anzeigen()
                    )
                } else {
                    format!(
                        "{}: letzte Rate am {}",
                        k.restschuld.name,
                        datum::anzeigen(l)
                    )
                };
                (l, text)
            })
        })
        .collect();
    liste.sort();
    liste.into_iter().map(|(_, t)| t).collect()
}

/// Vermögens- und Schuldenverlauf je Monatsende: vergangene Monate gebucht, ab dem laufenden erwartet.
pub fn verlauf(h: &Haushalt, p: &Prognose, heute: Tag) -> Ergebnis<Vec<VerlaufZeile>> {
    Ok(verlauf_mit_ausblick(h, p, heute)?.zeilen)
}

/// Wie [`verlauf`], dazu der Ausblick nach der Vorschau (Jahresenden, nur Restschulden laut
/// Tilgungsplan, bis zur letzten Rate, höchstens zehn Jahre) und die Warnungen.
pub fn verlauf_mit_ausblick(h: &Haushalt, p: &Prognose, heute: Tag) -> Ergebnis<Verlauf> {
    let laufend = Monat::von(heute);
    let (kredite, warnungen) = kredite(h)?;
    // Erst ab dem Monat, in dem alle heutigen Konten schon geführt wurden – davor wäre die Summe unvollständig.
    let mut stmt = h.conn.prepare(
        "SELECT id, name, anfangsdatum FROM konto WHERE aktiv = 1 ORDER BY sortierung, id",
    )?;
    let konten: Vec<(i64, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let spaetester_anfang = konten
        .iter()
        .filter_map(|k| datum::lesen(&k.2))
        .max()
        .unwrap_or(heute);
    let mut roh: Vec<(Monat, &'static str, Staende, Vec<String>)> = Vec::new();
    let mut monat = Monat::von(spaetester_anfang).max(laufend.plus(-VERLAUF_ZURUECK));
    while monat < laufend {
        let mut staende = Vec::new();
        for (id, name, _) in &konten {
            let stand = rechnen::kontostand(h, *id, monat.letzter())?;
            staende.push((name.clone(), Cent::new(stand.betrag.cent)));
        }
        let (dazu, notizen) = kredit_staende(&kredite, monat.letzter(), true);
        staende.extend(dazu);
        roh.push((monat, "gebucht", staende, notizen));
        monat = monat.plus(1);
    }
    for n in 0..MONATE as i32 {
        let monat = laufend.plus(n);
        let mut staende: Staende = p
            .konten
            .iter()
            .map(|k| {
                (
                    k.name.clone(),
                    p.stand_am(Some(k.konto_id), monat.letzter(), Linie::Sicher)
                        .unwrap_or_default(),
                )
            })
            .collect();
        let (dazu, notizen) = kredit_staende(&kredite, monat.letzter(), true);
        staende.extend(dazu);
        // Fällt der Stichtag auf heute, ist der Stand der gebuchte Kontostand plus heute Erwartetes.
        roh.push((monat, "erwartet", staende, notizen));
    }
    let teile: Vec<_> = roh
        .iter()
        .map(|(monat, herkunft, staende, notizen)| {
            (*monat, *herkunft, drei_kennzahlen(*monat, staende, notizen))
        })
        .collect();

    // Ausblick: Jahresenden nach der Vorschau, solange danach noch Restschulden laufen.
    let vorschau_ende = laufend.plus(MONATE as i32 - 1);
    let grenze = laufend.plus(AUSBLICK_MONATE);
    let spaetestes = kredite
        .iter()
        .filter(|k| k.restschuld.am(vorschau_ende.letzter()).betrag > Cent::NULL)
        .filter_map(|k| k.restschuld.letzte_rate())
        .max()
        .map(Monat::von);
    let mut ausblick_roh: Vec<(Monat, Kennzahl)> = Vec::new();
    if let Some(bis) = spaetestes {
        let mut m = vorschau_ende.plus(1);
        while m.monat != 12 {
            m = m.plus(1);
        }
        while m <= grenze {
            let (staende, _) = kredit_staende(&kredite, m.letzter(), false);
            let text = m.text();
            let zeilen: Vec<RechenZeile> = staende
                .iter()
                .map(|(t, c)| RechenZeile {
                    text: t.clone(),
                    betrag: (*c).into(),
                })
                .collect();
            ausblick_roh.push((
                m,
                Kennzahl {
                    schluessel: schluessel::schulden(&text),
                    titel: format!("Schulden am {}", datum::anzeigen(m.letzter())),
                    betrag: staende.iter().map(|(_, c)| *c).sum::<Cent>().into(),
                    rechenweg: zeilen,
                    untertitel: Some(
                        "nur Restschulden laut Tilgungsplan – Kontostände sagt die Vorschau nur zwölf Monate voraus"
                            .into(),
                    ),
                },
            ));
            if m >= bis {
                break;
            }
            m = m.plus(12);
        }
    }

    let groesster = teile
        .iter()
        .map(|(_, _, (g, s, _))| g.betrag.cent.max(-s.betrag.cent))
        .chain(ausblick_roh.iter().map(|(_, s)| -s.betrag.cent))
        .max()
        .unwrap_or(0)
        .max(1);
    let mut vorher: Option<Tag> = None;
    let mut zeilen = Vec::new();
    for (monat, herkunft, (guthaben, schulden, vermoegen)) in teile {
        let bis = monat.letzter();
        zeilen.push(VerlaufZeile {
            monat: monat.titel(),
            stichtag: datum::anzeigen(bis),
            guthaben_promille: guthaben.betrag.cent * 1000 / groesster,
            schulden_promille: -schulden.betrag.cent * 1000 / groesster,
            guthaben,
            schulden,
            vermoegen,
            herkunft: herkunft.into(),
            markierungen: markierungen(
                &kredite,
                Some(vorher.unwrap_or_else(|| monat.erster() - Duration::days(1))),
                bis,
            ),
        });
        vorher = Some(bis);
    }
    let mut ausblick = Vec::new();
    for (monat, schulden) in ausblick_roh {
        let bis = monat.letzter();
        ausblick.push(AusblickZeile {
            monat: monat.titel(),
            stichtag: datum::anzeigen(bis),
            schulden_promille: -schulden.betrag.cent * 1000 / groesster,
            schulden,
            markierungen: markierungen(&kredite, vorher, bis),
        });
        vorher = Some(bis);
    }
    Ok(Verlauf {
        zeilen,
        ausblick,
        warnungen,
    })
}

/// Die Ansicht „Plan › Ziele“.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<ZieleAnsicht> {
    let g = Grundlage::laden(h, heute)?;
    let p = g.prognose(&[], None);
    let tragbar = if super::hat_plan(h)? {
        Some(tragbare_rate(h, &g.toepfe, heute)?)
    } else {
        None
    };
    let rate = tragbar.as_ref().map(|k| Cent::new(k.betrag.cent));
    let verlauf = verlauf_mit_ausblick(h, &p, heute)?;
    let ausblick_hinweis = match verlauf.ausblick.first() {
        Some(erste) => format!(
            "Ab {} nur Jahresenden und nur die Restschulden der Kredite laut Tilgungsplan: Kontostände sagt die Vorschau nur zwölf Monate voraus.",
            erste.monat
        ),
        None => String::new(),
    };
    Ok(ZieleAnsicht {
        ziele: g
            .toepfe
            .iter()
            .filter(|t| t.topf.ziel > Cent::NULL)
            .map(|t| sparziel(t, rate, heute))
            .collect(),
        tragbare_rate: tragbar,
        notfall: notfall(h, &g, heute)?,
        verlauf: verlauf.zeilen,
        verlauf_hinweis: "Guthaben sind Konten im Plus, Schulden Konten im Minus (Kreditkarte, Kreditkonten) und die Restschuld jedes Kredits und Ratenkaufs laut Tilgungsplan – außer er wird schon als Konto geführt: Dann zählt nur das Konto. Vergangene Monatsenden stammen aus den Buchungen, der laufende und künftige Monate aus der Vorschau „mit Sicherheit“."
            .into(),
        ausblick: verlauf.ausblick,
        ausblick_hinweis,
        verlauf_warnungen: verlauf.warnungen,
    })
}
