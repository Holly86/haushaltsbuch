//! T2 · Maßnahmen gemeinsam rechnen und ihre Wirkung messen.
//!
//! **Gemeinsam rechnen** (Abnahmefall 12): Mehrere Maßnahmen – Jahreszahlung einer Versicherung,
//! Sondertilgung, Ablösen, Umschulden – wirken zusammen auf die Vorschau aller Konten. Gerechnet
//! wird mit derselben Vorschau wie überall ([`crate::prognose::Grundlage::prognose`]) und denselben
//! Varianten wie am Vertrag ([`super::tilgung::varianten`]); am Plan ändert sich nichts. Das
//! Ergebnis nennt den niedrigsten Stand mit Tag und Konto. Varianten, die sich ausschließen
//! (z. B. Ablösen und Sondertilgung desselben Kredits), lassen sich nicht zusammen rechnen.
//!
//! **Wirkung messen**: Zu einer umgesetzten Maßnahme steht fest, was geplant war. Was sie wirklich
//! gebracht hat, kommt aus den Abbuchungen des Vertrags seit der Umsetzung. Geplante Ersparnis,
//! realisierte Ersparnis und der Prognosefehler stehen getrennt da, jede mit Rechenweg. Gibt es
//! noch zu wenige Abbuchungen, heißt es ehrlich „noch zu früh“.

use super::ansicht::{self, Pille, betrag_wenn, monat_kurz, pille, wahl_liste};
use super::markt::{self, MarktArt};
use super::tilgung::{self, VarianteArt, Wuensche};
use super::zahlungen::{self, je_text, mehrzahl};
use super::{Art, Status, Vertrag};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::Rhythmus;
use crate::plan::blatt::{betrag_lesen, tag_lesen};
use crate::plan::kalender::Monat;
use crate::plan::szenario::{self, SzenarioErgebnis};
use crate::prognose::{Aenderung, Grundlage, niedrigster_stand};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const EINSTELLUNG_AB_ZAHLUNGEN: &str = "massnahmen.wirkung_ab_zahlungen";

/// Kennung der gemeinsamen Rechnung: Ihre Kennzahlen heißen „szenario:massnahmen:…“.
const KENNUNG: &str = "massnahmen";

/// Namen der Kennzahlen dieses Teils.
pub mod schluessel {
    pub const ERSPARNIS: &str = "massnahmen_ersparnis";
    pub fn ersparnis(art: &str, vertrag: i64) -> String {
        format!("massnahme:{art}:{vertrag}:ersparnis")
    }
    pub fn geplant_im_jahr(id: i64) -> String {
        format!("massnahme_geplant_im_jahr:{id}")
    }
    pub fn geplant(id: i64) -> String {
        format!("massnahme_geplant:{id}")
    }
    pub fn realisiert(id: i64) -> String {
        format!("massnahme_realisiert:{id}")
    }
    pub fn prognosefehler(id: i64) -> String {
        format!("massnahme_prognosefehler:{id}")
    }
}

// ── Gemeinsam rechnen ───────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MassnahmeArt {
    /// Eine Versicherung (oder ein Abo) einmal im Jahr zahlen statt in Teilbeträgen.
    Jahreszahlung,
    Sondertilgung,
    Abloesen,
    Umschulden,
}

impl MassnahmeArt {
    pub const ALLE: [MassnahmeArt; 4] = [
        MassnahmeArt::Jahreszahlung,
        MassnahmeArt::Sondertilgung,
        MassnahmeArt::Abloesen,
        MassnahmeArt::Umschulden,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            MassnahmeArt::Jahreszahlung => "jahreszahlung",
            MassnahmeArt::Sondertilgung => "sondertilgung",
            MassnahmeArt::Abloesen => "abloesen",
            MassnahmeArt::Umschulden => "umschulden",
        }
    }

    pub fn lesen(text: &str) -> Option<MassnahmeArt> {
        Self::ALLE.into_iter().find(|a| a.als_text() == text)
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            MassnahmeArt::Jahreszahlung => "Jahreszahlung",
            MassnahmeArt::Sondertilgung => "Sondertilgung",
            MassnahmeArt::Abloesen => "Ablösen",
            MassnahmeArt::Umschulden => "Umschulden",
        }
    }

    /// Maßnahmen mit derselben Gruppe am selben Vertrag schließen sich aus.
    fn gruppe(self) -> &'static str {
        match self {
            MassnahmeArt::Jahreszahlung => "beitrag",
            _ => "kredit",
        }
    }
}

/// Eine Maßnahme, wie das Formular sie zeigt und zurückgibt. Je nach `art` zählen andere Felder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MassnahmeEingabe {
    /// `jahreszahlung`, `sondertilgung`, `abloesen` oder `umschulden`
    pub art: String,
    pub vertrag_id: i64,
    /// Jahreszahlung: Betrag im Jahr. Sondertilgung: zusätzlicher Betrag.
    pub betrag: String,
    /// Nur Jahreszahlung: Tag der Zahlung, „15.12.2026“.
    pub datum: String,
    /// Nur Umschulden: neuer Sollzins, „3,82“.
    pub zins: String,
    /// Wechselkosten; leer = gesetzliche Obergrenze annehmen (Kredit) bzw. keine.
    pub kosten: String,
}

/// Eine wählbare Maßnahme mit Vorbelegung.
#[derive(Clone, Debug, Serialize)]
pub struct Moeglich {
    /// „sondertilgung:3“
    pub kennung: String,
    pub titel: String,
    pub unter: String,
    /// Maßnahmen mit derselben Gruppe schließen sich aus – nur eine davon ist wählbar.
    pub gruppe: String,
    /// „Nicht zusammen mit Ablösen oder Umschulden desselben Kredits.“ – leer ohne Ausschluss.
    pub ausschluss: String,
    /// Welche Felder das Formular zeigt: `betrag`, `datum`, `zins`, `kosten`.
    pub felder: Vec<String>,
    pub eingabe: MassnahmeEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct GerechneteMassnahme {
    pub kennung: String,
    pub titel: String,
    /// Was die Maßnahme in der Vorschau bewegt.
    pub satz: String,
    pub ersparnis: Kennzahl,
    pub bewertung: Pille,
}

#[derive(Clone, Debug, Serialize)]
pub struct MassnahmenErgebnis {
    pub massnahmen: Vec<GerechneteMassnahme>,
    /// Summe der Ersparnisse aller gewählten Maßnahmen (Wechselkosten abgezogen).
    pub ersparnis: Kennzahl,
    /// Niedrigster Stand der belasteten Konten in der Vorschau mit allen Maßnahmen – dieselbe
    /// Kennzahl wie in `wirkung` bei diesem Konto.
    pub tiefster: Kennzahl,
    pub tiefster_konto: String,
    /// „Niedrigster Stand: 100,00 € am 16.12.2026 auf Girokonto Tom.“
    pub tiefster_satz: String,
    /// Wirkung je Konto und für die Haushaltskonten zusammen, wie bei „Was wäre wenn“.
    pub wirkung: SzenarioErgebnis,
}

struct Gelesen {
    art: MassnahmeArt,
    vertrag: Vertrag,
    aenderungen: Vec<Aenderung>,
    titel: String,
    satz: String,
    ersparnis: Kennzahl,
}

fn ungueltig<T>(text: impl Into<String>) -> Ergebnis<T> {
    Err(Fehler::Ungueltig(text.into()))
}

fn posten_im_plan(g: &Grundlage, v: &Vertrag) -> Option<i64> {
    v.planposten_id
        .filter(|id| g.posten.iter().any(|p| p.id == *id))
}

fn jahreszahlung_lesen(g: &Grundlage, v: &Vertrag, e: &MassnahmeEingabe) -> Ergebnis<Gelesen> {
    if v.rhythmus.monate().is_none_or(|m| m >= 12) {
        return ungueltig(format!(
            "{} wird schon einmal im Jahr gezahlt – die Zahlung steht im Plan.",
            v.name
        ));
    }
    let betrag = betrag_lesen(&e.betrag)?;
    if betrag == Cent::NULL {
        return ungueltig("Bitte den Betrag der Jahreszahlung eingeben.");
    }
    let tag = tag_lesen(&e.datum, "Jahreszahlung am")?;
    if tag < g.heute || tag > g.ende {
        return ungueltig(
            "Der Tag der Jahreszahlung muss zwischen heute und dem Ende der Vorschau (12 Monate) liegen.",
        );
    }
    let kosten = betrag_wenn(&e.kosten)?.unwrap_or_default();
    let name = format!("Jahreszahlung {}", v.name);
    let mut aenderungen = vec![Aenderung::Einmalig {
        name: name.clone(),
        konto_id: v.konto_id,
        datum: tag,
        betrag: betrag + kosten,
        einnahme: false,
    }];
    let konto = g.konto_name(v.konto_id).unwrap_or("unbekanntes Konto");
    let rate = v.rate_am(g.heute);
    let mut satz = format!(
        "{} am {} von {konto} statt {} {}.",
        betrag.anzeigen(),
        datum::anzeigen(tag),
        rate.anzeigen(),
        je_text(v.rhythmus)
    );
    match posten_im_plan(g, v) {
        Some(posten_id) => {
            let ab = Monat::von(tag);
            aenderungen.push(Aenderung::Ausblenden {
                posten_id,
                ab,
                nur_monat: false,
            });
            satz.push_str(&format!(
                " Ab {} entfallen die bisherigen Zahlungen.",
                ab.titel()
            ));
        }
        None => satz.push_str(
            " Der Vertrag steht nicht im Monatsplan; die bisherigen Zahlungen fehlen dort ohnehin.",
        ),
    }
    let bisher = ansicht::im_jahr(v, g.heute);
    let ergebnis = bisher - betrag - kosten;
    Ok(Gelesen {
        art: MassnahmeArt::Jahreszahlung,
        vertrag: v.clone(),
        aenderungen,
        titel: name,
        satz,
        ersparnis: Kennzahl {
            schluessel: schluessel::ersparnis("jahreszahlung", v.id),
            titel: format!("Jahreszahlung {}: Ersparnis im Jahr", v.name),
            betrag: ergebnis.into(),
            rechenweg: vec![
                RechenZeile {
                    text: format!("Bisher: {} × {}", rate.anzeigen(), v.zahlungen_im_jahr()),
                    betrag: bisher.into(),
                },
                RechenZeile {
                    text: "Jahreszahlung laut Eingabe".into(),
                    betrag: (-betrag).into(),
                },
                RechenZeile {
                    text: "Kosten der Umstellung laut Eingabe".into(),
                    betrag: (-kosten).into(),
                },
            ],
            untertitel: None,
        },
    })
}

fn kredit_lesen(
    g: &Grundlage,
    v: &Vertrag,
    art: MassnahmeArt,
    e: &MassnahmeEingabe,
) -> Ergebnis<Gelesen> {
    let Some(d) = v
        .darlehen_angaben()
        .filter(|_| v.status != Status::Abgezahlt)
    else {
        return ungueltig(format!(
            "{} hat keinen Tilgungsplan (Darlehensbetrag und regelmäßige Rate fehlen).",
            v.name
        ));
    };
    let variante_art = match art {
        MassnahmeArt::Sondertilgung => VarianteArt::Sondertilgen,
        MassnahmeArt::Abloesen => VarianteArt::Abloesen,
        _ => VarianteArt::Umschulden,
    };
    let mut w = Wuensche {
        sondertilgung: None,
        kosten: betrag_wenn(&e.kosten)?,
        neuer_zins: None,
    };
    match art {
        MassnahmeArt::Sondertilgung => {
            let betrag = betrag_lesen(&e.betrag)?;
            if betrag == Cent::NULL {
                return ungueltig("Bitte den Betrag der Sondertilgung eingeben.");
            }
            w.sondertilgung = Some(betrag);
        }
        MassnahmeArt::Umschulden => {
            if e.zins.trim().is_empty() {
                return ungueltig(
                    "Zum Umschulden fehlt der neue Sollzins – aus einem Angebot oder einer gültigen Marktkondition.",
                );
            }
            w.neuer_zins = Some(tilgung::zins_lesen(&e.zins)?);
        }
        _ => {}
    }
    let fertig = || {
        Fehler::Ungueltig(format!(
            "{} ist schon bezahlt – es gibt nichts mehr zu rechnen.",
            v.name
        ))
    };
    let ergebnis = tilgung::varianten(&d, g.heute, &w)?.ok_or_else(fertig)?;
    let weiter = ergebnis.liste[0].clone();
    let x = ergebnis
        .liste
        .iter()
        .find(|x| x.art == variante_art)
        .ok_or_else(fertig)?;
    let stichtag = ergebnis.stichtag;
    if stichtag > g.ende {
        return ungueltig("Die nächste Rate liegt hinter dem Ende der Vorschau.");
    }
    let konto = g.konto_name(v.konto_id).unwrap_or("unbekanntes Konto");
    let name = format!("{} {}", art.anzeige(), v.name);
    let mut aenderungen = Vec::new();
    let auf_einmal = x.einmalig + x.kosten;
    if auf_einmal > Cent::NULL {
        aenderungen.push(Aenderung::Einmalig {
            name: name.clone(),
            konto_id: v.konto_id,
            datum: stichtag,
            betrag: auf_einmal,
            einnahme: false,
        });
    }
    // Die Raten enden früher: Der Planposten des Vertrags fällt ab dem Monat danach weg.
    let alt_ende = weiter.letzte_rate;
    let neu_ende = x.letzte_rate;
    let mut ende_satz = String::new();
    if let (Some(posten_id), Some(neu)) = (posten_im_plan(g, v), neu_ende)
        && alt_ende.is_some_and(|alt| neu < alt)
    {
        aenderungen.push(Aenderung::Ausblenden {
            posten_id,
            ab: Monat::von(neu).plus(1),
            nur_monat: false,
        });
        ende_satz = match art {
            MassnahmeArt::Abloesen => " Danach entfallen die Raten.".to_string(),
            _ => format!(" Die letzte Rate ist dann {}.", monat_kurz(neu)),
        };
    }
    let kosten_wort = if x.kosten == Cent::NULL {
        String::new()
    } else if x.kosten_geschaetzt {
        format!(
            " einschließlich {} Wechselkosten (gesetzliche Obergrenze angenommen)",
            x.kosten.anzeigen()
        )
    } else {
        format!(" einschließlich {} Wechselkosten", x.kosten.anzeigen())
    };
    let satz = match art {
        MassnahmeArt::Umschulden => format!(
            "Restschuld {} zum {} zu {} umschulden, Rate bleibt gleich. {} am {} von {konto}.{ende_satz}",
            ergebnis.restschuld.anzeigen(),
            datum::anzeigen(stichtag),
            tilgung::zins_text(w.neuer_zins.unwrap_or_default()),
            if x.kosten == Cent::NULL {
                "Keine Wechselkosten".to_string()
            } else {
                format!("{} Wechselkosten", x.kosten.anzeigen())
            },
            datum::anzeigen(stichtag),
        ),
        _ => format!(
            "{} am {} von {konto}{kosten_wort}, zusätzlich zur Rate.{ende_satz}",
            auf_einmal.anzeigen(),
            datum::anzeigen(stichtag),
        ),
    };
    Ok(Gelesen {
        art,
        vertrag: v.clone(),
        aenderungen,
        titel: match art {
            MassnahmeArt::Sondertilgung => {
                format!("Sondertilgung {} · {}", x.einmalig.anzeigen(), v.name)
            }
            _ => name,
        },
        satz,
        ersparnis: Kennzahl {
            schluessel: schluessel::ersparnis(art.als_text(), v.id),
            titel: format!("{} {}: Ersparnis", art.anzeige(), v.name),
            betrag: x.ersparnis.into(),
            rechenweg: vec![
                RechenZeile {
                    text: "Zinsen und Gebühren, wenn alles bleibt".into(),
                    betrag: weiter.zinsen.into(),
                },
                RechenZeile {
                    text: "Zinsen und Gebühren mit dieser Maßnahme".into(),
                    betrag: (-x.zinsen).into(),
                },
                RechenZeile {
                    text: if x.kosten_geschaetzt {
                        "Wechselkosten (gesetzliche Obergrenze angenommen)".into()
                    } else {
                        "Wechselkosten laut Eingabe".into()
                    },
                    betrag: (-x.kosten).into(),
                },
            ],
            untertitel: Some(format!(
                "lohnt sich bis zu Wechselkosten von {}",
                x.grenze.anzeigen()
            )),
        },
    })
}

fn lesen(h: &Haushalt, g: &Grundlage, e: &MassnahmeEingabe) -> Ergebnis<Gelesen> {
    let Some(art) = MassnahmeArt::lesen(&e.art) else {
        return ungueltig("Diese Art von Maßnahme gibt es nicht.");
    };
    let v = super::laden(h, e.vertrag_id)?;
    if !v.aktiv_am(g.heute) {
        return ungueltig(format!("{} läuft nicht mehr.", v.name));
    }
    match art {
        MassnahmeArt::Jahreszahlung => jahreszahlung_lesen(g, &v, e),
        _ => kredit_lesen(g, &v, art, e),
    }
}

/// Rechnet die gewählten Maßnahmen **gemeinsam** durch. Geändert wird dabei nichts.
pub fn rechnen(
    h: &Haushalt,
    eingaben: &[MassnahmeEingabe],
    heute: Tag,
) -> Ergebnis<MassnahmenErgebnis> {
    if eingaben.is_empty() {
        return ungueltig("Bitte mindestens eine Maßnahme wählen.");
    }
    let g = Grundlage::laden(h, heute)?;
    let mut gelesen: Vec<Gelesen> = Vec::new();
    for e in eingaben {
        let neu = lesen(h, &g, e)?;
        if let Some(andere) = gelesen
            .iter()
            .find(|x| x.vertrag.id == neu.vertrag.id && x.art.gruppe() == neu.art.gruppe())
        {
            return ungueltig(if andere.art == neu.art {
                format!(
                    "„{}“ ist für {} doppelt gewählt.",
                    neu.art.anzeige(),
                    neu.vertrag.name
                )
            } else {
                format!(
                    "„{}“ und „{}“ für {} schließen sich aus – bitte nur eine davon wählen.",
                    andere.art.anzeige(),
                    neu.art.anzeige(),
                    neu.vertrag.name
                )
            });
        }
        gelesen.push(neu);
    }
    let aenderungen: Vec<Aenderung> = gelesen
        .iter()
        .flat_map(|x| x.aenderungen.iter().cloned())
        .collect();
    let vorher = g.prognose(&[], None);
    let nachher = g.prognose(&aenderungen, Some(KENNUNG));
    let beschreibung = gelesen
        .iter()
        .map(|x| format!("{}: {}", x.titel, x.satz))
        .collect();
    let wirkung = szenario::vergleichen(&vorher, &nachher, beschreibung);
    // Niedrigster Stand der Konten, von denen die Maßnahmen bezahlt werden: der tiefste, bei
    // Gleichstand der früheste Tag. (Ein unbeteiligtes Konto mit wenig Guthaben sagt hier nichts;
    // es steht mit allen anderen in `wirkung`.)
    let tiefster = nachher
        .konten
        .iter()
        .filter(|k| gelesen.iter().any(|x| x.vertrag.konto_id == k.konto_id))
        .map(|k| {
            (
                niedrigster_stand(&nachher, Some(k.konto_id)),
                k.name.clone(),
            )
        })
        .min_by_key(|(t, _)| (t.betrag, t.am));
    let Some((tief, konto)) = tiefster else {
        return ungueltig(
            "Das Belastungskonto der Verträge ist nicht mehr aktiv – es gibt nichts zu rechnen.",
        );
    };
    let summe: Cent = gelesen
        .iter()
        .map(|x| Cent::new(x.ersparnis.betrag.cent))
        .sum();
    let ersparnis = Kennzahl {
        schluessel: schluessel::ERSPARNIS.into(),
        titel: "Ersparnis aller gewählten Maßnahmen".into(),
        betrag: summe.into(),
        rechenweg: gelesen
            .iter()
            .map(|x| RechenZeile {
                text: x.ersparnis.titel.clone(),
                betrag: x.ersparnis.betrag.clone(),
            })
            .collect(),
        untertitel: Some("Wechselkosten sind abgezogen".into()),
    };
    let tiefster_satz = format!(
        "Niedrigster Stand mit {}: {} am {} auf {konto}.",
        if gelesen.len() == 1 {
            "dieser Maßnahme".to_string()
        } else {
            format!("allen {} Maßnahmen", gelesen.len())
        },
        tief.betrag.anzeigen(),
        datum::anzeigen(tief.am)
    );
    Ok(MassnahmenErgebnis {
        massnahmen: gelesen
            .into_iter()
            .map(|x| {
                let cent = x.ersparnis.betrag.cent;
                GerechneteMassnahme {
                    kennung: format!("{}:{}", x.art.als_text(), x.vertrag.id),
                    titel: x.titel,
                    satz: x.satz,
                    bewertung: if cent > 0 {
                        pille("spart", "gut")
                    } else if cent == 0 {
                        pille("spart nichts", "neutral")
                    } else {
                        pille("kostet mehr", "wichtig")
                    },
                    ersparnis: x.ersparnis,
                }
            })
            .collect(),
        ersparnis,
        tiefster: tief.kennzahl,
        tiefster_konto: konto,
        tiefster_satz,
        wirkung,
    })
}

/// Niedrigster gültiger Zins am Markt, mit dem sich Umschulden vorbelegen lässt.
fn bester_marktzins(h: &Haushalt, heute: Tag) -> Ergebnis<Option<(i64, String)>> {
    Ok(markt::alle(h)?
        .into_iter()
        .filter(|k| k.angaben.art == MarktArt::Kredit && k.im_vergleich(heute))
        .filter_map(|k| k.rechenzins().map(|(z, _)| (z, k.titel())))
        .min())
}

/// Welche Maßnahmen sich für die laufenden Verträge rechnen lassen, mit Vorbelegung.
pub fn moegliche(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<Moeglich>> {
    let marktzins = bester_marktzins(h, heute)?;
    let mut liste = Vec::new();
    for v in super::alle(h)?.iter().filter(|v| v.aktiv_am(heute)) {
        let leer = |art: MassnahmeArt| MassnahmeEingabe {
            art: art.als_text().into(),
            vertrag_id: v.id,
            ..MassnahmeEingabe::default()
        };
        if matches!(v.art, Art::Versicherung | Art::Abo | Art::Sonstiges)
            && v.rhythmus.monate().is_some_and(|m| m < 12)
            && let Some(termin) = v.naechster_termin(heute)
        {
            let jahr = ansicht::im_jahr(v, heute);
            liste.push(Moeglich {
                kennung: format!("jahreszahlung:{}", v.id),
                titel: format!("Jahreszahlung {}", v.name),
                unter: format!(
                    "einmal im Jahr statt {} {} – Betrag laut Angebot des Anbieters eintragen",
                    v.rate_am(heute).anzeigen(),
                    je_text(v.rhythmus)
                ),
                gruppe: format!("beitrag:{}", v.id),
                ausschluss: String::new(),
                felder: vec!["betrag".into(), "datum".into(), "kosten".into()],
                eingabe: MassnahmeEingabe {
                    betrag: jahr.zahl(),
                    datum: datum::anzeigen(termin.datum),
                    ..leer(MassnahmeArt::Jahreszahlung)
                },
            });
        }
        if !v.art.mit_tilgung() || v.status == Status::Abgezahlt {
            continue;
        }
        let Some(d) = v.darlehen_angaben() else {
            continue;
        };
        let Some(basis) = tilgung::varianten(&d, heute, &Wuensche::default())
            .ok()
            .flatten()
            .filter(|b| b.restschuld > Cent::NULL)
        else {
            continue;
        };
        let stichtag = datum::anzeigen(basis.stichtag);
        let gruppe = format!("kredit:{}", v.id);
        let ausschluss = |andere: &str| {
            format!(
                "Nicht zusammen mit {andere} desselben Kredits – nur eine der drei ist wählbar."
            )
        };
        liste.push(Moeglich {
            kennung: format!("sondertilgung:{}", v.id),
            titel: format!("Sondertilgung {}", v.name),
            unter: format!("am {stichtag} zusätzlich zur Rate; die Laufzeit wird kürzer"),
            gruppe: gruppe.clone(),
            ausschluss: ausschluss("Ablösen oder Umschulden"),
            felder: vec!["betrag".into(), "kosten".into()],
            eingabe: MassnahmeEingabe {
                betrag: Cent::new(100_000.min(basis.restschuld.als_cent() / 2)).zahl(),
                ..leer(MassnahmeArt::Sondertilgung)
            },
        });
        liste.push(Moeglich {
            kennung: format!("abloesen:{}", v.id),
            titel: format!("Ablösen {}", v.name),
            unter: format!(
                "Restschuld {} am {stichtag} auf einmal zahlen",
                basis.restschuld.anzeigen()
            ),
            gruppe: gruppe.clone(),
            ausschluss: ausschluss("Sondertilgung oder Umschulden"),
            felder: vec!["kosten".into()],
            eingabe: leer(MassnahmeArt::Abloesen),
        });
        liste.push(Moeglich {
            kennung: format!("umschulden:{}", v.id),
            titel: format!("Umschulden {}", v.name),
            unter: match &marktzins {
                Some((_, quelle)) => format!(
                    "Restschuld zum {stichtag} in einen neuen Kredit, Rate bleibt gleich – vorbelegt mit dem niedrigsten gültigen Zins am Markt ({quelle})"
                ),
                None => format!(
                    "Restschuld zum {stichtag} in einen neuen Kredit, Rate bleibt gleich – Zins aus einem Angebot eintragen"
                ),
            },
            gruppe,
            ausschluss: ausschluss("Sondertilgung oder Ablösen"),
            felder: vec!["zins".into(), "kosten".into()],
            eingabe: MassnahmeEingabe {
                zins: marktzins
                    .as_ref()
                    .map(|(z, _)| tilgung::zins_text(*z).trim_end_matches(" %").to_string())
                    .unwrap_or_default(),
                ..leer(MassnahmeArt::Umschulden)
            },
        });
    }
    Ok(liste)
}

// ── Wirkung messen ──────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeueMassnahme {
    pub name: String,
    /// Der Vertrag, dessen Abbuchungen gemessen werden.
    pub vertrag_id: i64,
    pub umgesetzt_am: Tag,
    /// Zahlung je Termin vorher.
    pub vorher: Cent,
    /// Zahlung je Termin, wie sie nach der Maßnahme geplant war.
    pub geplant: Cent,
    pub wechselkosten_geplant: Cent,
    /// Tatsächlich gezahlte Wechselkosten; `None` = noch nicht bekannt.
    pub wechselkosten_ist: Option<Cent>,
    pub notiz: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Massnahme {
    pub id: i64,
    pub angaben: NeueMassnahme,
}

fn massnahme_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Massnahme> {
    Ok(Massnahme {
        id: r.get(0)?,
        angaben: NeueMassnahme {
            name: r.get(1)?,
            vertrag_id: r.get(2)?,
            umgesetzt_am: datum::lesen(&r.get::<_, String>(3)?).unwrap_or(Tag::MIN),
            vorher: Cent::new(r.get(4)?),
            geplant: Cent::new(r.get(5)?),
            wechselkosten_geplant: Cent::new(r.get(6)?),
            wechselkosten_ist: r.get::<_, Option<i64>>(7)?.map(Cent::new),
            notiz: r.get(8)?,
        },
    })
}

const SPALTEN: &str = "id, name, vertrag_id, umgesetzt_am, vorher_cent, geplant_cent,
    wechselkosten_geplant_cent, wechselkosten_ist_cent, notiz";

pub fn umgesetzte(h: &Haushalt) -> Ergebnis<Vec<Massnahme>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {SPALTEN} FROM massnahme ORDER BY umgesetzt_am DESC, id DESC"
    ))?;
    let liste = stmt
        .query_map([], massnahme_aus_zeile)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

pub fn umgesetzte_laden(h: &Haushalt, id: i64) -> Ergebnis<Massnahme> {
    h.conn
        .query_row(
            &format!("SELECT {SPALTEN} FROM massnahme WHERE id = ?1"),
            params![id],
            massnahme_aus_zeile,
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diese Maßnahme gibt es nicht mehr.".into()))
}

/// Hält eine umgesetzte Maßnahme fest (ohne `id`) oder ändert sie. Am Vertrag ändert das nichts.
pub fn umgesetzt_speichern(
    h: &Haushalt,
    id: Option<i64>,
    m: &NeueMassnahme,
    heute: Tag,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    if m.name.trim().is_empty() {
        return ungueltig("Die Maßnahme braucht einen Namen.");
    }
    let v = super::laden(h, m.vertrag_id)?;
    if v.rhythmus == Rhythmus::Einmalig {
        return ungueltig(
            "Gemessen wird an wiederkehrenden Zahlungen – dieser Vertrag zahlt nur einmal.",
        );
    }
    if m.umgesetzt_am > heute {
        return ungueltig(
            "„Umgesetzt am“ liegt in der Zukunft. Geplante Maßnahmen lassen sich oben gemeinsam rechnen.",
        );
    }
    let werte = params![
        id,
        m.name.trim(),
        m.vertrag_id,
        datum::iso(m.umgesetzt_am),
        m.vorher.als_cent(),
        m.geplant.als_cent(),
        m.wechselkosten_geplant.als_cent(),
        m.wechselkosten_ist.map(Cent::als_cent),
        m.notiz.trim(),
    ];
    match id {
        Some(nummer) => {
            let geaendert = h.conn.execute(
                "UPDATE massnahme SET name = ?2, vertrag_id = ?3, umgesetzt_am = ?4, vorher_cent = ?5,
                    geplant_cent = ?6, wechselkosten_geplant_cent = ?7, wechselkosten_ist_cent = ?8, notiz = ?9
                 WHERE id = ?1",
                werte,
            )?;
            if geaendert == 0 {
                return ungueltig("Diese Maßnahme gibt es nicht mehr.");
            }
            Ok(nummer)
        }
        None => {
            h.conn.execute(
                "INSERT INTO massnahme(id, name, vertrag_id, umgesetzt_am, vorher_cent, geplant_cent,
                    wechselkosten_geplant_cent, wechselkosten_ist_cent, notiz)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                werte,
            )?;
            Ok(h.conn.last_insert_rowid())
        }
    }
}

pub fn umgesetzt_loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn
        .execute("DELETE FROM massnahme WHERE id = ?1", params![id])?;
    Ok(())
}

/// Ab wie vielen Abbuchungen seit der Umsetzung die Wirkung als gemessen gilt.
pub fn ab_zahlungen(h: &Haushalt) -> Ergebnis<usize> {
    Ok(einstellungen::lesen(h, EINSTELLUNG_AB_ZAHLUNGEN)?
        .trim()
        .parse::<usize>()
        .unwrap_or(2)
        .clamp(1, 24))
}

/// Die gemessene Wirkung einer umgesetzten Maßnahme.
#[derive(Clone, Debug)]
pub struct Wirkung {
    /// Fälligkeiten seit der Umsetzung, zu denen eine Abbuchung gebucht ist.
    pub zahlungen: usize,
    pub mindestens: usize,
    /// Geplante Ersparnis im ersten Jahr, Wechselkosten abgezogen.
    pub geplant_im_jahr: Kennzahl,
    /// Geplante Ersparnis für die bisher gebuchten Zahlungen. `None` ohne Zahlung.
    pub geplant: Option<Kennzahl>,
    /// Realisierte Ersparnis aus den Buchungen. `None`, solange es zu früh ist.
    pub realisiert: Option<Kennzahl>,
    /// Realisiert minus geplant, getrennt nach Zahlungen und Wechselkosten.
    pub prognosefehler: Option<Kennzahl>,
    /// Die tatsächlichen Wechselkosten sind noch nicht eingetragen: realisiert ist vorläufig.
    pub vorlaeufig: bool,
}

/// **Wirkung messen**: geplant, realisiert und Prognosefehler – die eine Rechenstelle dafür.
///
/// Gezählt werden gebuchte (nicht vorgemerkte) Abbuchungen des Vertrags mit Fälligkeit ab dem Tag
/// der Umsetzung. Je Fälligkeit: Zahlung vorher − tatsächlich abgebucht (Erstattungen mindern die
/// Abbuchung). Buchungen ohne Fälligkeit zählen als zusätzliche Kosten.
pub fn wirkung(h: &Haushalt, m: &Massnahme, heute: Tag) -> Ergebnis<Wirkung> {
    let a = &m.angaben;
    let v = super::laden(h, a.vertrag_id)?;
    let mindestens = ab_zahlungen(h)?;
    let mut je_termin: BTreeMap<Tag, Cent> = BTreeMap::new();
    let mut ohne_termin = Cent::NULL;
    for z in zahlungen::zahlungen(h, v.id)? {
        if z.vorgemerkt || z.datum > heute {
            continue;
        }
        match z.faelligkeit {
            Some(f) if f >= a.umgesetzt_am => *je_termin.entry(f).or_default() += -z.betrag,
            None if z.datum >= a.umgesetzt_am => ohne_termin += -z.betrag,
            _ => {}
        }
    }
    let n = je_termin.len();
    let je_zahlung = a.vorher - a.geplant;
    let im_jahr_zahlungen = v.zahlungen_im_jahr();
    let geplant_im_jahr_cent =
        Cent::new(je_zahlung.als_cent() * im_jahr_zahlungen) - a.wechselkosten_geplant;
    let geplant_im_jahr = Kennzahl {
        schluessel: schluessel::geplant_im_jahr(m.id),
        titel: format!("{}: geplante Ersparnis im ersten Jahr", a.name),
        betrag: geplant_im_jahr_cent.into(),
        rechenweg: vec![
            RechenZeile {
                text: format!(
                    "({} vorher − {} geplant) × {} im Jahr",
                    a.vorher.anzeigen(),
                    a.geplant.anzeigen(),
                    mehrzahl(im_jahr_zahlungen as usize, "Zahlung", "Zahlungen")
                ),
                betrag: Cent::new(je_zahlung.als_cent() * im_jahr_zahlungen).into(),
            },
            RechenZeile {
                text: "Geplante Wechselkosten".into(),
                betrag: (-a.wechselkosten_geplant).into(),
            },
        ],
        untertitel: Some("Wechselkosten sind abgezogen".into()),
    };
    if n == 0 {
        return Ok(Wirkung {
            zahlungen: 0,
            mindestens,
            geplant_im_jahr,
            geplant: None,
            realisiert: None,
            prognosefehler: None,
            vorlaeufig: false,
        });
    }
    let geplant_zahlungen = Cent::new(je_zahlung.als_cent() * n as i64);
    let geplant_cent = geplant_zahlungen - a.wechselkosten_geplant;
    let seit = datum::anzeigen(a.umgesetzt_am);
    let geplant = Kennzahl {
        schluessel: schluessel::geplant(m.id),
        titel: format!("{}: geplante Ersparnis bis heute", a.name),
        betrag: geplant_cent.into(),
        rechenweg: vec![
            RechenZeile {
                text: format!(
                    "({} vorher − {} geplant) × {} seit dem {seit}",
                    a.vorher.anzeigen(),
                    a.geplant.anzeigen(),
                    mehrzahl(n, "Zahlung", "Zahlungen")
                ),
                betrag: geplant_zahlungen.into(),
            },
            RechenZeile {
                text: "Geplante Wechselkosten".into(),
                betrag: (-a.wechselkosten_geplant).into(),
            },
        ],
        untertitel: Some(format!("für {}", mehrzahl(n, "Zahlung", "Zahlungen"))),
    };
    if n < mindestens {
        return Ok(Wirkung {
            zahlungen: n,
            mindestens,
            geplant_im_jahr,
            geplant: Some(geplant),
            realisiert: None,
            prognosefehler: None,
            vorlaeufig: false,
        });
    }
    let vorlaeufig = a.wechselkosten_ist.is_none();
    let wechselkosten = a.wechselkosten_ist.unwrap_or(a.wechselkosten_geplant);
    let mut weg: Vec<RechenZeile> = je_termin
        .iter()
        .map(|(tag, ist)| RechenZeile {
            text: format!(
                "{}: {} vorher − {} abgebucht",
                datum::anzeigen(*tag),
                a.vorher.anzeigen(),
                ist.anzeigen()
            ),
            betrag: (a.vorher - *ist).into(),
        })
        .collect();
    let mut realisiert_zahlungen: Cent = je_termin.values().map(|ist| a.vorher - *ist).sum();
    if ohne_termin != Cent::NULL {
        weg.push(RechenZeile {
            text: "Weitere Abbuchungen des Vertrags ohne Fälligkeit".into(),
            betrag: (-ohne_termin).into(),
        });
        realisiert_zahlungen -= ohne_termin;
    }
    weg.push(RechenZeile {
        text: if vorlaeufig {
            "Wechselkosten: noch nicht eingetragen, wie geplant angesetzt".into()
        } else {
            "Wechselkosten laut Eingabe".into()
        },
        betrag: (-wechselkosten).into(),
    });
    let realisiert_cent = realisiert_zahlungen - wechselkosten;
    let realisiert = Kennzahl {
        schluessel: schluessel::realisiert(m.id),
        titel: format!("{}: realisierte Ersparnis bis heute", a.name),
        betrag: realisiert_cent.into(),
        rechenweg: weg,
        untertitel: Some(if vorlaeufig {
            "vorläufig – Wechselkosten noch nicht eingetragen".into()
        } else {
            format!("aus {}", mehrzahl(n, "Abbuchung", "Abbuchungen"))
        }),
    };
    let fehler_cent = realisiert_cent - geplant_cent;
    let prognosefehler = Kennzahl {
        schluessel: schluessel::prognosefehler(m.id),
        titel: format!("{}: Prognosefehler", a.name),
        betrag: fehler_cent.into(),
        rechenweg: vec![
            RechenZeile {
                text: "Aus den Zahlungen: realisiert − geplant".into(),
                betrag: (realisiert_zahlungen - geplant_zahlungen).into(),
            },
            RechenZeile {
                text: "Aus den Wechselkosten: geplant − tatsächlich".into(),
                betrag: (a.wechselkosten_geplant - wechselkosten).into(),
            },
        ],
        untertitel: Some(match fehler_cent.als_cent() {
            0 => "wie geplant".to_string(),
            c if c < 0 => "weniger gespart als geplant".to_string(),
            _ => "mehr gespart als geplant".to_string(),
        }),
    };
    Ok(Wirkung {
        zahlungen: n,
        mindestens,
        geplant_im_jahr,
        geplant: Some(geplant),
        realisiert: Some(realisiert),
        prognosefehler: Some(prognosefehler),
        vorlaeufig,
    })
}

// ── Ansicht ─────────────────────────────────────────────────────────────────────────────────

/// Formular „Umgesetzte Maßnahme“. Beträge und Datum als Text; gelesen wird hier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UmgesetztEingabe {
    /// Leer = neu.
    pub id: Option<i64>,
    pub name: String,
    pub vertrag_id: Option<i64>,
    /// „01.10.2026“
    pub umgesetzt_am: String,
    pub vorher: String,
    pub geplant: String,
    pub wechselkosten_geplant: String,
    /// Leer = noch nicht bekannt.
    pub wechselkosten_ist: String,
    pub notiz: String,
}

pub fn umgesetzt_eingabe_speichern(
    h: &Haushalt,
    e: &UmgesetztEingabe,
    heute: Tag,
) -> Ergebnis<i64> {
    let Some(vertrag_id) = e.vertrag_id else {
        return ungueltig("Bitte den Vertrag wählen, an dessen Abbuchungen gemessen wird.");
    };
    umgesetzt_speichern(
        h,
        e.id,
        &NeueMassnahme {
            name: e.name.clone(),
            vertrag_id,
            umgesetzt_am: tag_lesen(&e.umgesetzt_am, "umgesetzt am")?,
            vorher: betrag_lesen(&e.vorher)?,
            geplant: betrag_lesen(&e.geplant)?,
            wechselkosten_geplant: betrag_wenn(&e.wechselkosten_geplant)?.unwrap_or_default(),
            wechselkosten_ist: betrag_wenn(&e.wechselkosten_ist)?,
            notiz: e.notiz.clone(),
        },
        heute,
    )
}

#[derive(Clone, Debug, Serialize)]
pub struct WirkungZeile {
    pub id: i64,
    pub name: String,
    /// „Zeitung digital · seit 01.10.2026 · 2 Abbuchungen“
    pub unter: String,
    pub status: Pille,
    pub geplant_im_jahr: Kennzahl,
    pub geplant: Option<Kennzahl>,
    pub realisiert: Option<Kennzahl>,
    pub prognosefehler: Option<Kennzahl>,
    /// Ergebnis oder „noch zu früh“ in einem Satz.
    pub satz: String,
    pub eingabe: UmgesetztEingabe,
}

fn wirkung_zeile(h: &Haushalt, m: &Massnahme, heute: Tag) -> Ergebnis<WirkungZeile> {
    let a = &m.angaben;
    let w = wirkung(h, m, heute)?;
    let v = super::laden(h, a.vertrag_id)?;
    let seit = datum::anzeigen(a.umgesetzt_am);
    let (status, satz) = match (&w.realisiert, &w.prognosefehler) {
        (Some(r), Some(f)) => {
            let fehler = Cent::new(f.betrag.cent);
            let status = if w.vorlaeufig {
                pille("vorläufig", "info")
            } else if fehler.ist_negativ() {
                pille("unter Plan", "achtung")
            } else {
                pille("wie geplant", "gut")
            };
            let mut satz = format!(
                "Bis heute {} gespart, geplant waren {}. Prognosefehler: {}.",
                r.betrag.text,
                w.geplant.as_ref().map_or("–", |g| g.betrag.text.as_str()),
                f.betrag.text
            );
            if w.vorlaeufig {
                satz.push_str(
                    " Vorläufig: Die tatsächlichen Wechselkosten sind noch nicht eingetragen.",
                );
            }
            (status, satz)
        }
        _ => (
            pille("noch zu früh", "info"),
            if w.zahlungen == 0 {
                format!(
                    "Noch zu früh: Seit dem {seit} ist keine Abbuchung dieses Vertrags gebucht. Eine realisierte Ersparnis nennt das Programm erst ab {}.",
                    mehrzahl(w.mindestens, "Abbuchung", "Abbuchungen")
                )
            } else {
                format!(
                    "Noch zu früh: Seit dem {seit} {} gebucht, gemessen wird ab {}.",
                    if w.zahlungen == 1 {
                        "ist 1 Abbuchung".to_string()
                    } else {
                        format!("sind {} Abbuchungen", w.zahlungen)
                    },
                    mehrzahl(w.mindestens, "Abbuchung", "Abbuchungen")
                )
            },
        ),
    };
    Ok(WirkungZeile {
        id: m.id,
        name: a.name.clone(),
        unter: format!(
            "{} · seit {seit} · {}",
            v.name,
            mehrzahl(w.zahlungen, "Abbuchung", "Abbuchungen")
        ),
        status,
        geplant_im_jahr: w.geplant_im_jahr,
        geplant: w.geplant,
        realisiert: w.realisiert,
        prognosefehler: w.prognosefehler,
        satz,
        eingabe: UmgesetztEingabe {
            id: Some(m.id),
            name: a.name.clone(),
            vertrag_id: Some(a.vertrag_id),
            umgesetzt_am: seit,
            vorher: a.vorher.zahl(),
            geplant: a.geplant.zahl(),
            wechselkosten_geplant: a.wechselkosten_geplant.zahl(),
            wechselkosten_ist: a.wechselkosten_ist.map(Cent::zahl).unwrap_or_default(),
            notiz: a.notiz.clone(),
        },
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct MassnahmenAnsicht {
    pub moeglich: Vec<Moeglich>,
    /// Jahreszahlungen, die schon im Plan stehen – sie sind in jeder Rechnung enthalten.
    pub im_plan: Vec<String>,
    pub umgesetzt: Vec<WirkungZeile>,
    pub neu_umgesetzt: UmgesetztEingabe,
    /// Verträge mit wiederkehrender Zahlung, zur Auswahl im Formular.
    pub vertraege: Vec<ansicht::Wahl>,
    pub hinweis: String,
    pub leer_moeglich: String,
    pub leer_umgesetzt: String,
}

/// Alles für den Reiter „Maßnahmen“.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<MassnahmenAnsicht> {
    let mut im_plan = Vec::new();
    for v in super::alle(h)?.iter().filter(|v| v.aktiv_am(heute)) {
        if v.rhythmus == Rhythmus::Jaehrlich
            && v.planposten_id.is_some()
            && let Some(t) = v.naechster_termin(heute)
        {
            im_plan.push(format!(
                "{}: {} am {} von {} – steht schon im Plan und ist in jeder Rechnung enthalten.",
                v.name,
                t.soll.anzeigen(),
                datum::anzeigen(t.datum),
                super::konto_name(h, v.konto_id)?
            ));
        }
    }
    let mut umgesetzt = Vec::new();
    for m in umgesetzte(h)? {
        umgesetzt.push(wirkung_zeile(h, &m, heute)?);
    }
    Ok(MassnahmenAnsicht {
        moeglich: moegliche(h, heute)?,
        im_plan,
        umgesetzt,
        neu_umgesetzt: UmgesetztEingabe {
            id: None,
            name: String::new(),
            vertrag_id: None,
            umgesetzt_am: datum::anzeigen(heute),
            vorher: String::new(),
            geplant: String::new(),
            wechselkosten_geplant: String::new(),
            wechselkosten_ist: String::new(),
            notiz: String::new(),
        },
        vertraege: wahl_liste(
            h,
            "SELECT id, name FROM vertrag WHERE rhythmus != 'einmalig' ORDER BY name, id",
        )?,
        hinweis: "Hier wird nur gerechnet. Das Programm überweist, kündigt und ändert nichts – am Plan und an den Verträgen bleibt alles, wie es ist.".into(),
        leer_moeglich: "Für die laufenden Verträge gibt es nichts zu rechnen. Maßnahmen gibt es für Kredite mit Tilgungsplan und für Verträge, die in Teilbeträgen gezahlt werden.".into(),
        leer_umgesetzt: "Noch keine umgesetzte Maßnahme festgehalten. Nach einem Wechsel oder einer Umstellung lässt sich hier messen, was sie wirklich gebracht hat.".into(),
    })
}
