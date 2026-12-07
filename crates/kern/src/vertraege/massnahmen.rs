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
    /// U4: wegfallende Raten einer Kreditmaßnahme (geplant).
    pub fn raten(id: i64) -> String {
        format!("massnahme_raten:{id}")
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

/// Niedrigster gültiger Zins am Markt, mit dem sich Umschulden vorbelegen lässt. Durchschnitte der
/// Bundesbank zählen nicht: Ein Durchschnitt ist kein Angebot (Schritt 9 · K).
fn bester_marktzins(h: &Haushalt, heute: Tag) -> Ergebnis<Option<(i64, String)>> {
    Ok(markt::alle(h)?
        .into_iter()
        .filter(|k| {
            k.angaben.art == MarktArt::Kredit && k.im_vergleich(heute) && k.bundesbank.is_none()
        })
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

/// Welche Art von umgesetzter Maßnahme gemessen wird (Schritt 5 · U4: auch Kreditmaßnahmen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WirkungArt {
    /// Wechsel oder Umstellung: Die Zahlung je Termin ändert sich (Tarif, Beitrag, Anbieter).
    Wechsel,
    /// Sondertilgung eines Kredits: Rate bleibt, die Laufzeit wird kürzer.
    Sondertilgung,
    /// Kredit auf einmal abgelöst: Danach entfallen alle Raten.
    Abloesen,
    /// Restschuld zu einem neuen Zins umgeschuldet, gleiche Rate: Die Laufzeit wird kürzer.
    Umschulden,
}

impl WirkungArt {
    pub const ALLE: [WirkungArt; 4] = [
        WirkungArt::Wechsel,
        WirkungArt::Sondertilgung,
        WirkungArt::Abloesen,
        WirkungArt::Umschulden,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            WirkungArt::Wechsel => "wechsel",
            WirkungArt::Sondertilgung => "sondertilgung",
            WirkungArt::Abloesen => "abloesen",
            WirkungArt::Umschulden => "umschulden",
        }
    }

    pub fn lesen(text: &str) -> Option<WirkungArt> {
        Self::ALLE.into_iter().find(|a| a.als_text() == text)
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            WirkungArt::Wechsel => "Wechsel oder Umstellung (andere Zahlung je Termin)",
            WirkungArt::Sondertilgung => "Sondertilgung eines Kredits",
            WirkungArt::Abloesen => "Kredit abgelöst",
            WirkungArt::Umschulden => "Kredit umgeschuldet",
        }
    }

    /// Kurz für Sätze: „mit der Sondertilgung“.
    fn mit(self) -> &'static str {
        match self {
            WirkungArt::Wechsel => "mit der Maßnahme",
            WirkungArt::Sondertilgung => "mit der Sondertilgung",
            WirkungArt::Abloesen => "nach dem Ablösen",
            WirkungArt::Umschulden => "mit dem neuen Kredit",
        }
    }
}

/// Angaben einer Kreditmaßnahme (Sondertilgung, Ablösen, Umschulden).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KreditMassnahme {
    pub art: WirkungArt,
    /// Nur Sondertilgung.
    pub sondertilgung: Option<Cent>,
    /// Nur Umschulden: neuer Sollzins in Tausendstel Prozent.
    pub zins_neu: Option<i64>,
    /// Nur Umschulden: der neue Kredit, falls angelegt (seine Abbuchungen zählen mit).
    pub folge_vertrag_id: Option<i64>,
}

/// Tilgungsplan vorher und nachher ab dem Stichtag – beim Festhalten gerechnet und gespeichert.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilgungVergleich {
    /// Die Rate, mit der die Maßnahme wirkt: die erste an oder nach „umgesetzt am“.
    pub stichtag: Tag,
    /// Restschuld nach der Rate am Stichtag (vor der Maßnahme).
    pub restschuld: Cent,
    /// Was zusätzlich gezahlt wurde: Sondertilgung bzw. Restschuld beim Ablösen.
    pub einmalig: Cent,
    /// Raten nach dem Stichtag, wie vereinbart.
    pub vorher: Vec<(Tag, Cent)>,
    /// Raten nach dem Stichtag mit der Maßnahme.
    pub nachher: Vec<(Tag, Cent)>,
    /// Zinsen und Gebühren nach dem Stichtag.
    pub zinsen_vorher: Cent,
    pub zinsen_nachher: Cent,
}

impl TilgungVergleich {
    fn als_json(&self) -> String {
        let raten = |l: &[(Tag, Cent)]| {
            l.iter()
                .map(|(t, c)| serde_json::json!([datum::iso(*t), c.als_cent()]))
                .collect::<Vec<_>>()
        };
        serde_json::json!({
            "stichtag": datum::iso(self.stichtag),
            "restschuld": self.restschuld.als_cent(),
            "einmalig": self.einmalig.als_cent(),
            "vorher": raten(&self.vorher),
            "nachher": raten(&self.nachher),
            "zinsen_vorher": self.zinsen_vorher.als_cent(),
            "zinsen_nachher": self.zinsen_nachher.als_cent(),
        })
        .to_string()
    }

    fn aus_json(text: &str) -> Option<TilgungVergleich> {
        let w: serde_json::Value = serde_json::from_str(text).ok()?;
        let tag = |v: &serde_json::Value| v.as_str().and_then(datum::lesen);
        let cent = |v: &serde_json::Value| v.as_i64().map(Cent::new);
        let raten = |v: &serde_json::Value| -> Option<Vec<(Tag, Cent)>> {
            v.as_array()?
                .iter()
                .map(|r| Some((tag(r.get(0)?)?, cent(r.get(1)?)?)))
                .collect()
        };
        Some(TilgungVergleich {
            stichtag: tag(&w["stichtag"])?,
            restschuld: cent(&w["restschuld"])?,
            einmalig: cent(&w["einmalig"])?,
            vorher: raten(&w["vorher"])?,
            nachher: raten(&w["nachher"])?,
            zinsen_vorher: cent(&w["zinsen_vorher"])?,
            zinsen_nachher: cent(&w["zinsen_nachher"])?,
        })
    }

    /// Letzte Rate wie vereinbart (bzw. der Stichtag, wenn danach keine mehr kam).
    pub fn letzte_vorher(&self) -> Tag {
        self.vorher.last().map_or(self.stichtag, |r| r.0)
    }

    /// Letzte Rate mit der Maßnahme (beim Ablösen: der Stichtag).
    pub fn letzte_nachher(&self) -> Tag {
        self.nachher.last().map_or(self.stichtag, |r| r.0)
    }

    /// Um so viele Monate endet der Kredit früher.
    pub fn monate_kuerzer(&self) -> i32 {
        let m = |t: Tag| t.year() * 12 + t.month() as i32;
        (m(self.letzte_vorher()) - m(self.letzte_nachher())).max(0)
    }

    /// Raten, die wegfallen oder kleiner werden: (Tag wie vereinbart, Rate vorher, Rate nachher).
    /// Verglichen wird je Monat (der neue Kredit kann an einem anderen Tag abbuchen).
    pub fn entfallend(&self) -> Vec<(Tag, Cent, Cent)> {
        self.vorher
            .iter()
            .filter_map(|(tag, vorher)| {
                let nachher = self
                    .nachher
                    .iter()
                    .filter(|(t, _)| Monat::von(*t) == Monat::von(*tag))
                    .map(|(_, c)| *c)
                    .sum::<Cent>();
                (nachher < *vorher).then_some((*tag, *vorher, nachher))
            })
            .collect()
    }
}

/// Rate laut Vertrag am Tag (wie `tilgung::stand_am`).
fn rate_am(d: &tilgung::Darlehen, tag: Tag) -> Cent {
    d.staende
        .iter()
        .rfind(|s| s.ab <= tag)
        .or_else(|| d.staende.first())
        .map(|s| s.rate)
        .unwrap_or_default()
}

/// **Tilgungsplan vorher und nachher** zum Stichtag – dieselbe Rechnung wie die Varianten am Vertrag
/// ([`tilgung::varianten`]; ein Test prüft, dass Zinsersparnis, Zahl der Raten und letzte Rate gleich
/// sind), nur mit allen einzelnen Raten.
pub fn tilgung_vergleichen(
    d: &tilgung::Darlehen,
    k: &KreditMassnahme,
    umgesetzt_am: Tag,
) -> Ergebnis<TilgungVergleich> {
    let basis = tilgung::plan(d)?;
    let Some(stelle) = basis.iter().position(|z| z.datum >= umgesetzt_am) else {
        return ungueltig(format!(
            "Nach dem {} steht laut Vertrag keine Rate mehr aus – es fällt nichts weg.",
            datum::anzeigen(umgesetzt_am)
        ));
    };
    let tag = basis[stelle].datum;
    let rest = basis[stelle].rest;
    if rest == Cent::NULL {
        return ungueltig(format!(
            "Mit der Rate am {} ist der Kredit ohnehin bezahlt – es fällt nichts weg.",
            datum::anzeigen(tag)
        ));
    }
    let danach = |plan: &[tilgung::Rate]| -> (Vec<(Tag, Cent)>, Cent) {
        let raten: Vec<&tilgung::Rate> = plan.iter().filter(|z| z.datum > tag).collect();
        (
            raten.iter().map(|z| (z.datum, z.rate)).collect(),
            raten.iter().map(|z| z.zins + z.gebuehr).sum(),
        )
    };
    let (vorher, zinsen_vorher) = danach(&basis);
    let (einmalig, nachher, zinsen_nachher) = match k.art {
        WirkungArt::Sondertilgung => {
            let Some(sonder) = k.sondertilgung.filter(|s| *s > Cent::NULL) else {
                return ungueltig("Bitte den Betrag der Sondertilgung eingeben.");
            };
            let sonder = sonder.min(rest);
            let (nachher, zinsen) = danach(&tilgung::plan_mit(d, &[(tag, sonder)])?);
            (sonder, nachher, zinsen)
        }
        WirkungArt::Abloesen => (rest, Vec::new(), Cent::NULL),
        WirkungArt::Umschulden => {
            let Some(zins) = k.zins_neu else {
                return ungueltig("Zum Umschulden fehlt der neue Sollzins.");
            };
            // Wie die Variante „Umschulden“: neuer Kredit über die Restschuld, gleiche Rate,
            // ohne laufende Gebühr, erste Rate eine Ratenlänge nach dem Stichtag – am gleichen
            // Tag im Monat wie bisher (von der ersten Rate aus gezählt).
            let neu = tilgung::plan(&tilgung::Darlehen {
                betrag: rest,
                erste_rate: tilgung::ratentag(d.erste_rate, d.abstand_monate, stelle + 1),
                abstand_monate: d.abstand_monate,
                staende: vec![tilgung::Stand {
                    ab: tag,
                    rate: rate_am(d, tag),
                    zins,
                    gebuehr: Cent::NULL,
                }],
                letzte_rate: None,
            })?;
            let zinsen = neu.iter().map(|z| z.zins).sum();
            (
                Cent::NULL,
                neu.iter().map(|z| (z.datum, z.rate)).collect(),
                zinsen,
            )
        }
        WirkungArt::Wechsel => return ungueltig("Ein Wechsel hat keinen Tilgungsplan."),
    };
    Ok(TilgungVergleich {
        stichtag: tag,
        restschuld: rest,
        einmalig,
        vorher,
        nachher,
        zinsen_vorher,
        zinsen_nachher,
    })
}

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
    /// U4: Bei Sondertilgung, Ablösen und Umschulden die Angaben dazu; `None` = Wechsel.
    pub kredit: Option<KreditMassnahme>,
    /// U4: Tilgungsplan vorher und nachher (nur bei Kreditmaßnahmen).
    pub vergleich: Option<TilgungVergleich>,
}

fn massnahme_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Massnahme> {
    let art = WirkungArt::lesen(&r.get::<_, String>(9)?).unwrap_or(WirkungArt::Wechsel);
    let kredit = (art != WirkungArt::Wechsel).then(|| -> rusqlite::Result<KreditMassnahme> {
        Ok(KreditMassnahme {
            art,
            sondertilgung: r.get::<_, Option<i64>>(10)?.map(Cent::new),
            zins_neu: r.get(11)?,
            folge_vertrag_id: r.get(12)?,
        })
    });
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
        kredit: kredit.transpose()?,
        vergleich: r
            .get::<_, Option<String>>(13)?
            .as_deref()
            .and_then(TilgungVergleich::aus_json),
    })
}

const SPALTEN: &str = "id, name, vertrag_id, umgesetzt_am, vorher_cent, geplant_cent,
    wechselkosten_geplant_cent, wechselkosten_ist_cent, notiz,
    art, sondertilgung_cent, zins_neu, folge_vertrag_id, tilgung_vergleich";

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
    umgesetzt_speichern_mit(h, id, m, None, heute)
}

/// Prüft die Angaben und rechnet bei Kreditmaßnahmen den Tilgungsplan vorher/nachher – ohne zu
/// speichern (auch für die Vorschau).
fn bauen(
    h: &Haushalt,
    id: i64,
    m: &NeueMassnahme,
    kredit: Option<&KreditMassnahme>,
    heute: Tag,
) -> Ergebnis<Massnahme> {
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
    let kredit = kredit.filter(|k| k.art != WirkungArt::Wechsel);
    let mut m = m.clone();
    let mut vergleich = None;
    if let Some(k) = kredit {
        let Some(d) = v.darlehen_angaben() else {
            return ungueltig(format!(
                "{} hat keinen Tilgungsplan (Darlehensbetrag und regelmäßige Rate fehlen) – daran wird gemessen, welche Raten wegfallen.",
                v.name
            ));
        };
        if let Some(folge) = k.folge_vertrag_id {
            if folge == v.id {
                return ungueltig("Der neue Kredit muss ein anderer Vertrag sein als der alte.");
            }
            super::laden(h, folge)?;
        }
        let vg = tilgung_vergleichen(&d, k, m.umgesetzt_am)?;
        m.vorher = rate_am(&d, vg.stichtag);
        m.geplant = if k.art == WirkungArt::Abloesen {
            Cent::NULL
        } else {
            m.vorher
        };
        vergleich = Some(vg);
    }
    Ok(Massnahme {
        id,
        angaben: m,
        kredit: kredit.map(|k| KreditMassnahme {
            art: k.art,
            sondertilgung: k
                .sondertilgung
                .filter(|_| k.art == WirkungArt::Sondertilgung),
            zins_neu: k.zins_neu.filter(|_| k.art == WirkungArt::Umschulden),
            folge_vertrag_id: k
                .folge_vertrag_id
                .filter(|_| k.art == WirkungArt::Umschulden),
        }),
        vergleich,
    })
}

/// Wie [`umgesetzt_speichern`], bei Kreditmaßnahmen mit ihren Angaben. Dann wird der Tilgungsplan
/// vorher und nachher gerechnet und festgehalten; „vorher“ und „geplant“ je Termin setzt das
/// Programm selbst (Rate laut Vertrag am Stichtag; beim Ablösen danach 0,00 €).
pub fn umgesetzt_speichern_mit(
    h: &Haushalt,
    id: Option<i64>,
    m: &NeueMassnahme,
    kredit: Option<&KreditMassnahme>,
    heute: Tag,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    let fertig = bauen(h, id.unwrap_or(0), m, kredit, heute)?;
    let m = &fertig.angaben;
    let kredit = fertig.kredit.as_ref();
    let vergleich = fertig.vergleich;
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
        kredit.map_or(WirkungArt::Wechsel, |k| k.art).als_text(),
        kredit.and_then(|k| k.sondertilgung).map(Cent::als_cent),
        kredit.and_then(|k| k.zins_neu),
        kredit.and_then(|k| k.folge_vertrag_id),
        vergleich.as_ref().map(TilgungVergleich::als_json),
    ];
    match id {
        Some(nummer) => {
            let geaendert = h.conn.execute(
                "UPDATE massnahme SET name = ?2, vertrag_id = ?3, umgesetzt_am = ?4, vorher_cent = ?5,
                    geplant_cent = ?6, wechselkosten_geplant_cent = ?7, wechselkosten_ist_cent = ?8, notiz = ?9,
                    art = ?10, sondertilgung_cent = ?11, zins_neu = ?12, folge_vertrag_id = ?13,
                    tilgung_vergleich = ?14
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
                    wechselkosten_geplant_cent, wechselkosten_ist_cent, notiz,
                    art, sondertilgung_cent, zins_neu, folge_vertrag_id, tilgung_vergleich)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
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
    /// Fälligkeiten seit der Umsetzung, zu denen eine Abbuchung gebucht ist. Bei Kreditmaßnahmen:
    /// wegfallende Raten, die schon geklärt sind (ausgeblieben oder doch abgebucht).
    pub zahlungen: usize,
    pub mindestens: usize,
    /// Wechsel: geplante Ersparnis im ersten Jahr. Kreditmaßnahme: eingesparte Zinsen gesamt.
    /// Wechselkosten jeweils abgezogen.
    pub geplant_im_jahr: Kennzahl,
    /// Geplante Ersparnis für die bisher gebuchten Zahlungen. `None` ohne Zahlung.
    pub geplant: Option<Kennzahl>,
    /// Realisierte Ersparnis aus den Buchungen. `None`, solange es zu früh ist.
    pub realisiert: Option<Kennzahl>,
    /// Realisiert minus geplant, getrennt nach Zahlungen und Wechselkosten.
    pub prognosefehler: Option<Kennzahl>,
    /// Die tatsächlichen Wechselkosten sind noch nicht eingetragen: realisiert ist vorläufig.
    pub vorlaeufig: bool,
    /// U4, nur Kreditmaßnahmen: was sich am Tilgungsplan ändert.
    pub tilgung: Option<TilgungWirkung>,
}

/// U4: Was eine Sondertilgung, ein Ablösen oder ein Umschulden am Tilgungsplan ändert.
#[derive(Clone, Debug, Serialize)]
pub struct TilgungWirkung {
    /// „Letzte Rate am 01.06.2028 statt am 01.12.2028: 6 Monate kürzer (18 statt 24 Raten nach dem
    /// 01.11.2026).“
    pub laufzeit: String,
    pub monate_kuerzer: i32,
    /// Wegfallende (und kleinere) Raten gesamt, geplant – mit Rechenweg vorher/nachher.
    pub raten: Kennzahl,
    /// Wie viele Raten wegfallen oder kleiner werden.
    pub entfallend: usize,
    /// Die erste davon (ab da lässt sich messen).
    pub erste: Option<Tag>,
    /// Eine fällige wegfallende Rate, zu der noch Kontoauszüge fehlen: bis zu diesem Tag.
    pub offen_bis: Option<Tag>,
}

/// Eine verglichene Fälligkeit: Zahlung vorher, geplant, tatsächlich abgebucht.
struct Posten {
    tag: Tag,
    vorher: Cent,
    geplant: Cent,
    ist: Cent,
}

/// **Wirkung messen**: geplant, realisiert und Prognosefehler – die eine Rechenstelle dafür.
///
/// Wechsel: gezählt werden gebuchte (nicht vorgemerkte) Abbuchungen des Vertrags mit Fälligkeit ab
/// dem Tag der Umsetzung. Je Fälligkeit: Zahlung vorher − tatsächlich abgebucht (Erstattungen
/// mindern die Abbuchung). Buchungen ohne Fälligkeit zählen als zusätzliche Kosten.
///
/// Kreditmaßnahme (U4): verglichen werden die Raten, die laut Tilgungsplan wegfallen oder kleiner
/// werden. Realisiert ist eine davon erst, wenn sie geklärt ist: abgebucht (dann zählt, was weniger
/// abging) oder ausgeblieben – das heißt, die Kontoauszüge reichen mindestens
/// [`zahlungen::NACHSICHT_TAGE`] Tage über den Termin hinaus und es gibt keine Abbuchung dazu.
/// Vorher ist alles nur „geplant“.
pub fn wirkung(h: &Haushalt, m: &Massnahme, heute: Tag) -> Ergebnis<Wirkung> {
    match (&m.vergleich, &m.kredit) {
        (Some(vg), Some(k)) => kredit_wirkung(h, m, k, vg, heute),
        _ => wechsel_wirkung(h, m, heute),
    }
}

fn wechsel_wirkung(h: &Haushalt, m: &Massnahme, heute: Tag) -> Ergebnis<Wirkung> {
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
    let leer = Wirkung {
        zahlungen: n,
        mindestens,
        geplant_im_jahr,
        geplant: None,
        realisiert: None,
        prognosefehler: None,
        vorlaeufig: false,
        tilgung: None,
    };
    if n == 0 {
        return Ok(leer);
    }
    let posten: Vec<Posten> = je_termin
        .iter()
        .map(|(tag, ist)| Posten {
            tag: *tag,
            vorher: a.vorher,
            geplant: a.geplant,
            ist: *ist,
        })
        .collect();
    let geplant_zeile = RechenZeile {
        text: format!(
            "({} vorher − {} geplant) × {} seit dem {}",
            a.vorher.anzeigen(),
            a.geplant.anzeigen(),
            mehrzahl(n, "Zahlung", "Zahlungen"),
            datum::anzeigen(a.umgesetzt_am)
        ),
        betrag: Cent::new(je_zahlung.als_cent() * n as i64).into(),
    };
    Ok(messen(
        m,
        leer,
        &posten,
        ohne_termin,
        geplant_zeile,
        mehrzahl(n, "Zahlung", "Zahlungen"),
        "Abbuchung",
        "Abbuchungen",
    ))
}

/// Geplant, realisiert und Prognosefehler aus den verglichenen Fälligkeiten (gemeinsam für Wechsel
/// und Kreditmaßnahmen). Unter `w.mindestens` Fälligkeiten bleibt es bei „geplant“.
#[allow(clippy::too_many_arguments)]
fn messen(
    m: &Massnahme,
    mut w: Wirkung,
    posten: &[Posten],
    ohne_termin: Cent,
    geplant_zeile: RechenZeile,
    fuer: String,
    eins: &str,
    viele: &str,
) -> Wirkung {
    let a = &m.angaben;
    let n = posten.len();
    w.zahlungen = n;
    if n == 0 {
        return w;
    }
    let geplant_zahlungen: Cent = posten.iter().map(|p| p.vorher - p.geplant).sum();
    let geplant_cent = geplant_zahlungen - a.wechselkosten_geplant;
    w.geplant = Some(Kennzahl {
        schluessel: schluessel::geplant(m.id),
        titel: format!("{}: geplante Ersparnis bis heute", a.name),
        betrag: geplant_cent.into(),
        rechenweg: vec![
            geplant_zeile,
            RechenZeile {
                text: "Geplante Wechselkosten".into(),
                betrag: (-a.wechselkosten_geplant).into(),
            },
        ],
        untertitel: Some(format!("für {fuer}")),
    });
    if n < w.mindestens {
        return w;
    }
    let vorlaeufig = a.wechselkosten_ist.is_none();
    let wechselkosten = a.wechselkosten_ist.unwrap_or(a.wechselkosten_geplant);
    let mut weg: Vec<RechenZeile> = posten
        .iter()
        .map(|p| RechenZeile {
            text: if p.ist == Cent::NULL && p.geplant < p.vorher && m.kredit.is_some() {
                format!(
                    "{}: Rate von {} ausgeblieben",
                    datum::anzeigen(p.tag),
                    p.vorher.anzeigen()
                )
            } else {
                format!(
                    "{}: {} vorher − {} abgebucht",
                    datum::anzeigen(p.tag),
                    p.vorher.anzeigen(),
                    p.ist.anzeigen()
                )
            },
            betrag: (p.vorher - p.ist).into(),
        })
        .collect();
    let mut realisiert_zahlungen: Cent = posten.iter().map(|p| p.vorher - p.ist).sum();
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
    w.realisiert = Some(Kennzahl {
        schluessel: schluessel::realisiert(m.id),
        titel: format!("{}: realisierte Ersparnis bis heute", a.name),
        betrag: realisiert_cent.into(),
        rechenweg: weg,
        untertitel: Some(if vorlaeufig {
            "vorläufig – Wechselkosten noch nicht eingetragen".into()
        } else {
            format!("aus {}", mehrzahl(n, eins, viele))
        }),
    });
    let fehler_cent = realisiert_cent - geplant_cent;
    w.prognosefehler = Some(Kennzahl {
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
    });
    w.vorlaeufig = vorlaeufig;
    w
}

/// Bis zu welchem Tag die Kontoauszüge des Kontos reichen (jüngste gebuchte Buchung).
fn auszuege_bis(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Tag>> {
    let bis: Option<String> = h.conn.query_row(
        "SELECT MAX(datum) FROM umsatz WHERE konto_id = ?1 AND stufe = 'gebucht'",
        params![konto_id],
        |r| r.get(0),
    )?;
    Ok(bis.as_deref().and_then(datum::lesen))
}

fn kredit_wirkung(
    h: &Haushalt,
    m: &Massnahme,
    k: &KreditMassnahme,
    vg: &TilgungVergleich,
    heute: Tag,
) -> Ergebnis<Wirkung> {
    let a = &m.angaben;
    let v = super::laden(h, a.vertrag_id)?;
    let nachsicht = time::Duration::days(zahlungen::NACHSICHT_TAGE);
    let stichtag = datum::anzeigen(vg.stichtag);

    // Geplant gesamt: eingesparte Zinsen abzüglich Wechselkosten.
    let zinsersparnis = vg.zinsen_vorher - vg.zinsen_nachher;
    let geplant_im_jahr = Kennzahl {
        schluessel: schluessel::geplant_im_jahr(m.id),
        titel: format!("{}: eingesparte Zinsen gesamt", a.name),
        betrag: (zinsersparnis - a.wechselkosten_geplant).into(),
        rechenweg: vec![
            RechenZeile {
                text: format!("Zinsen und Gebühren nach dem {stichtag} wie vereinbart"),
                betrag: vg.zinsen_vorher.into(),
            },
            RechenZeile {
                text: format!("Zinsen und Gebühren {}", k.art.mit()),
                betrag: (-vg.zinsen_nachher).into(),
            },
            RechenZeile {
                text: "Geplante Wechselkosten".into(),
                betrag: (-a.wechselkosten_geplant).into(),
            },
        ],
        untertitel: Some("Wechselkosten sind abgezogen".into()),
    };

    // Was am Tilgungsplan wegfällt.
    let summe = |l: &[(Tag, Cent)]| l.iter().map(|(_, c)| *c).sum::<Cent>();
    let raten = Kennzahl {
        schluessel: schluessel::raten(m.id),
        titel: format!("{}: wegfallende Raten", a.name),
        betrag: (summe(&vg.vorher) - summe(&vg.nachher)).into(),
        rechenweg: vec![
            RechenZeile {
                text: format!(
                    "{} nach dem {stichtag} wie vereinbart, letzte am {}",
                    mehrzahl(vg.vorher.len(), "Rate", "Raten"),
                    datum::anzeigen(vg.letzte_vorher())
                ),
                betrag: summe(&vg.vorher).into(),
            },
            RechenZeile {
                text: if vg.nachher.is_empty() {
                    format!("{}: keine Rate mehr", k.art.mit())
                } else {
                    format!(
                        "{} {}, letzte am {}",
                        mehrzahl(vg.nachher.len(), "Rate", "Raten"),
                        k.art.mit(),
                        datum::anzeigen(vg.letzte_nachher())
                    )
                },
                betrag: (-summe(&vg.nachher)).into(),
            },
        ],
        untertitel: Some(match k.art {
            WirkungArt::Umschulden => format!("darin {} weniger Zinsen", zinsersparnis.anzeigen()),
            _ => format!(
                "darin {} {} zurück und {} weniger Zinsen",
                vg.einmalig.anzeigen(),
                if k.art == WirkungArt::Abloesen {
                    "Restschuld"
                } else {
                    "Sondertilgung"
                },
                zinsersparnis.anzeigen()
            ),
        }),
    };
    let monate = vg.monate_kuerzer();
    let laufzeit = match k.art {
        WirkungArt::Abloesen => format!(
            "Nach dem {stichtag} keine Rate mehr: {} entfallen, die letzte wäre am {} gewesen ({} früher fertig).",
            mehrzahl(vg.vorher.len(), "Rate", "Raten"),
            datum::anzeigen(vg.letzte_vorher()),
            mehrzahl(monate as usize, "Monat", "Monate")
        ),
        _ if monate == 0 => format!(
            "Die letzte Rate bleibt am {}; sie wird nur kleiner.",
            datum::anzeigen(vg.letzte_nachher())
        ),
        _ => format!(
            "Letzte Rate am {} statt am {}: {} kürzer ({} statt {} nach dem {stichtag}).",
            datum::anzeigen(vg.letzte_nachher()),
            datum::anzeigen(vg.letzte_vorher()),
            mehrzahl(monate as usize, "Monat", "Monate"),
            vg.nachher.len(),
            mehrzahl(vg.vorher.len(), "Rate", "Raten"),
        ),
    };

    // Geklärt ist eine wegfallende Rate, wenn sie abgebucht wurde oder sicher ausgeblieben ist.
    let mut buchungen = zahlungen::zahlungen(h, v.id)?;
    if let Some(folge) = k.folge_vertrag_id {
        buchungen.extend(zahlungen::zahlungen(h, folge)?);
    }
    let bis = auszuege_bis(h, v.konto_id)?;
    let entfallend = vg.entfallend();
    let mut posten = Vec::new();
    let mut offen_bis = None;
    for (tag, vorher, nachher) in &entfallend {
        if *tag > heute {
            break;
        }
        let dazu: Vec<_> = buchungen
            .iter()
            .filter(|z| !z.vorgemerkt && z.datum <= heute)
            .filter(|z| match z.faelligkeit {
                Some(f) => f == *tag,
                None => (z.datum - *tag).abs() <= nachsicht,
            })
            .collect();
        let geklaert =
            !dazu.is_empty() || (heute > *tag + nachsicht && bis >= Some(*tag + nachsicht));
        if !geklaert {
            offen_bis.get_or_insert(*tag + nachsicht);
            continue;
        }
        posten.push(Posten {
            tag: *tag,
            vorher: *vorher,
            geplant: *nachher,
            ist: dazu.iter().map(|z| -z.betrag).sum(),
        });
    }
    let n = posten.len();
    let leer = Wirkung {
        zahlungen: n,
        // Eine Kreditmaßnahme ist realisiert, sobald die erste Rate wirklich ausbleibt.
        mindestens: 1,
        geplant_im_jahr,
        geplant: None,
        realisiert: None,
        prognosefehler: None,
        vorlaeufig: false,
        tilgung: Some(TilgungWirkung {
            laufzeit,
            monate_kuerzer: monate,
            raten,
            entfallend: entfallend.len(),
            erste: entfallend.first().map(|e| e.0),
            offen_bis,
        }),
    };
    let geplant_zahlungen: Cent = posten.iter().map(|p| p.vorher - p.geplant).sum();
    let geplant_zeile = RechenZeile {
        text: format!(
            "{} von {} geprüft, bis {}",
            mehrzahl(n, "wegfallende Rate", "wegfallende Raten"),
            entfallend.len(),
            posten
                .last()
                .map_or(String::new(), |p| datum::anzeigen(p.tag))
        ),
        betrag: geplant_zahlungen.into(),
    };
    Ok(messen(
        m,
        leer,
        &posten,
        Cent::NULL,
        geplant_zeile,
        mehrzahl(n, "wegfallende Rate", "wegfallende Raten"),
        "wegfallenden Rate",
        "wegfallenden Raten",
    ))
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
    /// U4: „wechsel“ (Standard), „sondertilgung“, „abloesen“ oder „umschulden“.
    #[serde(default)]
    pub art: String,
    /// U4, nur Sondertilgung: Betrag, „2.000,00“.
    #[serde(default)]
    pub sondertilgung: String,
    /// U4, nur Umschulden: neuer Sollzins, „3,82“.
    #[serde(default)]
    pub zins: String,
    /// U4, nur Umschulden: der neue Kredit, falls angelegt.
    #[serde(default)]
    pub folge_vertrag_id: Option<i64>,
}

/// Liest das Formular: Angaben und (bei Kreditmaßnahmen) die Kreditangaben.
fn eingabe_lesen(e: &UmgesetztEingabe) -> Ergebnis<(NeueMassnahme, Option<KreditMassnahme>)> {
    let art = if e.art.trim().is_empty() {
        WirkungArt::Wechsel
    } else {
        WirkungArt::lesen(e.art.trim())
            .ok_or_else(|| Fehler::Ungueltig("Diese Art von Maßnahme gibt es nicht.".into()))?
    };
    let Some(vertrag_id) = e.vertrag_id else {
        return ungueltig(if art == WirkungArt::Wechsel {
            "Bitte den Vertrag wählen, an dessen Abbuchungen gemessen wird."
        } else {
            "Bitte den Kredit wählen, an dessen Tilgungsplan gemessen wird."
        });
    };
    let kredit = match art {
        WirkungArt::Wechsel => None,
        _ => Some(KreditMassnahme {
            art,
            sondertilgung: match art {
                WirkungArt::Sondertilgung => betrag_wenn(&e.sondertilgung)?,
                _ => None,
            },
            zins_neu: match art {
                WirkungArt::Umschulden if !e.zins.trim().is_empty() => {
                    Some(tilgung::zins_lesen(&e.zins)?)
                }
                _ => None,
            },
            folge_vertrag_id: e.folge_vertrag_id.filter(|_| art == WirkungArt::Umschulden),
        }),
    };
    // Bei Kreditmaßnahmen rechnet das Programm „vorher“ und „geplant“ selbst.
    let (vorher, geplant) = match kredit {
        None => (betrag_lesen(&e.vorher)?, betrag_lesen(&e.geplant)?),
        Some(_) => (Cent::NULL, Cent::NULL),
    };
    Ok((
        NeueMassnahme {
            name: e.name.clone(),
            vertrag_id,
            umgesetzt_am: tag_lesen(&e.umgesetzt_am, "umgesetzt am")?,
            vorher,
            geplant,
            wechselkosten_geplant: betrag_wenn(&e.wechselkosten_geplant)?.unwrap_or_default(),
            wechselkosten_ist: betrag_wenn(&e.wechselkosten_ist)?,
            notiz: e.notiz.clone(),
        },
        kredit,
    ))
}

pub fn umgesetzt_eingabe_speichern(
    h: &Haushalt,
    e: &UmgesetztEingabe,
    heute: Tag,
) -> Ergebnis<i64> {
    let (m, kredit) = eingabe_lesen(e)?;
    umgesetzt_speichern_mit(h, e.id, &m, kredit.as_ref(), heute)
}

/// Die Zeile, wie sie nach dem Speichern aussähe – ohne zu speichern (für die Vorschau im Browser,
/// die nicht rechnen kann).
pub fn umgesetzt_vorschau(
    h: &Haushalt,
    e: &UmgesetztEingabe,
    heute: Tag,
) -> Ergebnis<WirkungZeile> {
    let (m, kredit) = eingabe_lesen(e)?;
    let fertig = bauen(h, e.id.unwrap_or(0), &m, kredit.as_ref(), heute)?;
    wirkung_zeile(h, &fertig, heute)
}

#[derive(Clone, Debug, Serialize)]
pub struct WirkungZeile {
    pub id: i64,
    pub name: String,
    /// „Zeitung digital · seit 01.10.2026 · 2 Abbuchungen“
    pub unter: String,
    pub status: Pille,
    /// Wechsel: geplante Ersparnis im ersten Jahr; Kreditmaßnahme: eingesparte Zinsen gesamt.
    pub geplant_im_jahr: Kennzahl,
    /// U4: wofür „geplant“ steht: „im ersten Jahr“ oder „gesamt“.
    pub geplant_text: String,
    /// U4: Was eine Kreditmaßnahme am Tilgungsplan ändert (Laufzeit, wegfallende Raten).
    pub tilgung: Option<TilgungWirkung>,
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
            if let Some(t) = &w.tilgung {
                satz.push_str(&format!(
                    " {} von {} wegfallenden Raten geprüft.",
                    w.zahlungen, t.entfallend
                ));
            }
            if w.vorlaeufig {
                satz.push_str(
                    " Vorläufig: Die tatsächlichen Wechselkosten sind noch nicht eingetragen.",
                );
            }
            (status, satz)
        }
        _ if w.tilgung.is_some() => {
            let t = w.tilgung.as_ref().expect("geprüft");
            // Die Laufzeit steht in `tilgung.laufzeit` daneben; hier nur, ab wann gemessen wird.
            let mut satz = match t.erste {
                Some(erste) if erste > heute => format!(
                    "Geplant – gemessen wird ab dem {}: Erst die Abbuchungen zeigen, ob die Raten wirklich wegfallen.",
                    datum::anzeigen(erste)
                ),
                Some(_) => {
                    "Geplant – die fälligen wegfallenden Raten sind noch nicht geklärt.".into()
                }
                None => "Es fällt keine Rate weg.".into(),
            };
            if let Some(bis) = t.offen_bis {
                satz.push_str(&format!(
                    " Ob die fällige Rate ausgeblieben ist, zeigt sich mit den Kontoauszügen bis {}.",
                    datum::anzeigen(bis)
                ));
            }
            (pille("geplant", "info"), satz)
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
    let unter = match (&m.kredit, &m.vergleich) {
        (Some(k), Some(vg)) => format!(
            "{} · {} · zur Rate am {}{}",
            v.name,
            match k.art {
                WirkungArt::Sondertilgung => format!("Sondertilgung {}", vg.einmalig.anzeigen()),
                WirkungArt::Abloesen => format!("Restschuld {} abgelöst", vg.einmalig.anzeigen()),
                _ => format!(
                    "umgeschuldet zu {}",
                    tilgung::zins_text(k.zins_neu.unwrap_or_default())
                ),
            },
            datum::anzeigen(vg.stichtag),
            match k.folge_vertrag_id {
                Some(f) => format!(" · neuer Kredit: {}", super::laden(h, f)?.name),
                None => String::new(),
            }
        ),
        _ => format!(
            "{} · seit {seit} · {}",
            v.name,
            mehrzahl(w.zahlungen, "Abbuchung", "Abbuchungen")
        ),
    };
    let k = m.kredit.as_ref();
    Ok(WirkungZeile {
        id: m.id,
        name: a.name.clone(),
        unter,
        status,
        geplant_text: if w.tilgung.is_some() {
            "gesamt".into()
        } else {
            "im ersten Jahr".into()
        },
        tilgung: w.tilgung,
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
            art: k.map_or(WirkungArt::Wechsel, |k| k.art).als_text().into(),
            sondertilgung: k
                .and_then(|k| k.sondertilgung)
                .map(Cent::zahl)
                .unwrap_or_default(),
            zins: k
                .and_then(|k| k.zins_neu)
                .map(|z| tilgung::zins_text(z).trim_end_matches(" %").to_string())
                .unwrap_or_default(),
            folge_vertrag_id: k.and_then(|k| k.folge_vertrag_id),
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
    /// U4: Kredite mit Tilgungsplan (für Sondertilgung, Ablösen, Umschulden).
    pub kredite: Vec<ansicht::Wahl>,
    /// U4: Arten einer umgesetzten Maßnahme (Kennung und Klartext).
    pub arten: Vec<crate::einstellungen::seite::Auswahlpunkt>,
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
            art: WirkungArt::Wechsel.als_text().into(),
            sondertilgung: String::new(),
            zins: String::new(),
            folge_vertrag_id: None,
        },
        kredite: super::alle(h)?
            .into_iter()
            .filter(|v| v.darlehen_angaben().is_some())
            .map(|v| ansicht::Wahl {
                id: v.id,
                name: v.name,
            })
            .collect(),
        arten: WirkungArt::ALLE
            .iter()
            .map(|a| crate::einstellungen::seite::Auswahlpunkt {
                wert: a.als_text().into(),
                text: a.anzeige().into(),
            })
            .collect(),
        vertraege: wahl_liste(
            h,
            "SELECT id, name FROM vertrag WHERE rhythmus != 'einmalig' ORDER BY name, id",
        )?,
        hinweis: "Hier wird nur gerechnet. Das Programm überweist, kündigt und ändert nichts – am Plan und an den Verträgen bleibt alles, wie es ist.".into(),
        leer_moeglich: "Für die laufenden Verträge gibt es nichts zu rechnen. Maßnahmen gibt es für Kredite mit Tilgungsplan und für Verträge, die in Teilbeträgen gezahlt werden.".into(),
        leer_umgesetzt: "Noch keine umgesetzte Maßnahme festgehalten. Nach einem Wechsel oder einer Umstellung lässt sich hier messen, was sie wirklich gebracht hat.".into(),
    })
}
