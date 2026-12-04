//! Schritt 8 · P · Rücklagen für Jahres-, Halbjahres- und Quartalszahlungen.
//!
//! Für jede feste geplante Ausgabe, die nicht jeden Monat fällig ist (auch aus Verträgen – ein Vertrag
//! trägt seine Zahlung als Planposten ein), rechnet das Programm hier und nur hier:
//! - **Monatlich zurücklegen** = Betrag der nächsten Zahlung ÷ Monate des Rhythmus (3, 6 oder 12),
//!   auf den Cent aufgerundet – so reicht es sicher.
//! - **Sollte jetzt zurückgelegt sein** = Betrag − Monatsbetrag × Einzahltage bis zur Zahlung
//!   (jeder Monatserste nach heute bis einschließlich zum Zahltag), nie unter 0. Wer ab jetzt jeden
//!   Monat den Monatsbetrag zurücklegt, hat am Zahltag genau genug.
//! - **Stand der Rücklage** = was in Rücklagen liegt, die mit dieser Zahlung verknüpft sind
//!   (dieselbe Kennzahl wie in der Tabelle der Rücklagen). Ohne verknüpfte Rücklage: keine.
//! - **Lücke** = Soll − Stand, nie unter 0.
//! - **Nötig im Monat ab jetzt** = (Betrag − Stand) ÷ verbleibende Einzahltage, aufgerundet – nur bei Lücke.
//!
//! Gebucht wird nichts: Eine Rücklage merkt nur vor (siehe [`super`]).

use super::ansicht::TopfEingabe;
use super::{TopfArt, TopfDaten, reserviert};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::plan::abgleich::{Erfuellungen, Seite};
use crate::plan::kalender::Monat;
use crate::plan::{Art, Planposten, Rhythmus, Richtung, termine};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

/// Namen der Kennzahlen.
pub mod schluessel {
    pub const MONATLICH: &str = "jahreszahlungen:monatlich";
    pub const LUECKE: &str = "jahreszahlungen:luecke";
    pub fn monatlich(posten: i64) -> String {
        format!("jahreszahlung:{posten}:monatlich")
    }
    pub fn soll(posten: i64) -> String {
        format!("jahreszahlung:{posten}:soll")
    }
    pub fn stand(posten: i64) -> String {
        format!("jahreszahlung:{posten}:stand")
    }
    pub fn luecke(posten: i64) -> String {
        format!("jahreszahlung:{posten}:luecke")
    }
    pub fn noetig(posten: i64) -> String {
        format!("jahreszahlung:{posten}:noetig")
    }
}

/// So weit voraus wird die nächste Zahlung gesucht (Monate).
const SUCHE_MONATE: i32 = 25;

/// Eine Jahres-, Halbjahres- oder Quartalszahlung mit allem, was zum Zurücklegen gehört.
#[derive(Clone, Debug, Serialize)]
pub struct Jahreszahlung {
    pub posten_id: i64,
    pub name: String,
    /// „aus dem Vertrag „Kfz-Versicherung““ – leer ohne Vertrag.
    pub herkunft: String,
    /// „einmal im Jahr“, „alle 3 Monate“ …
    pub rhythmus: String,
    pub konto: String,
    /// „15.12.2026“
    pub naechste: String,
    pub betrag: BetragAnzeige,
    pub monatlich: Kennzahl,
    pub soll: Kennzahl,
    /// Fehlt ohne verknüpfte Rücklage.
    pub stand: Option<Kennzahl>,
    pub luecke: Kennzahl,
    /// Nur bei einer Lücke.
    pub noetig: Option<Kennzahl>,
    /// „keine Rücklage“, „Lücke“, „im Plan“
    pub zustand_text: String,
    /// „gut“, „achtung“, „neutral“
    pub zustand: String,
    /// Verknüpfte Rücklage (die erste), zum Öffnen.
    pub topf_id: Option<i64>,
    /// Vorbelegtes Formular „Rücklage anlegen“ – nur ohne verknüpfte Rücklage.
    pub vorlage: Option<TopfEingabe>,
}

#[derive(Clone, Debug, Serialize)]
pub struct JahreszahlungenAnsicht {
    pub zahlungen: Vec<Jahreszahlung>,
    /// Summe der Monatsbeträge – fehlt ohne Zahlungen.
    pub monatlich: Option<Kennzahl>,
    pub luecke: Option<Kennzahl>,
    pub hinweis: String,
}

/// Was im Rhythmus nicht jeden Monat fällig ist: 3, 6 oder 12 Monate.
fn zyklus(r: Rhythmus) -> Option<i64> {
    match r {
        Rhythmus::Vierteljaehrlich | Rhythmus::Halbjaehrlich | Rhythmus::Jaehrlich => {
            r.monate().map(i64::from)
        }
        _ => None,
    }
}

/// Teilt aufgerundet auf den Cent.
fn aufgerundet(betrag: Cent, teile: i64) -> Cent {
    Cent::new((betrag.als_cent() + teile - 1) / teile.max(1))
}

/// Monatserste nach `heute` bis einschließlich `bis`.
pub fn einzahltage(heute: Tag, bis: Tag) -> i64 {
    let mut anzahl = 0;
    let mut monat = Monat::von(heute).plus(1);
    while monat.erster() <= bis {
        anzahl += 1;
        monat = monat.plus(1);
    }
    anzahl
}

/// Nächster offener Termin des Postens ab heute: (Tag, Betrag). Ein heute schon bezahlter zählt nicht.
fn naechster(p: &Planposten, erfuellt: &Erfuellungen, heute: Tag) -> Option<(Tag, Cent)> {
    termine::termine(p, Monat::von(heute), Monat::von(heute).plus(SUCHE_MONATE))
        .into_iter()
        .filter(|t| !t.entfaellt && t.datum >= heute && t.betrag > Cent::NULL)
        .find(|t| erfuellt.stand(p.id, t.monat, Seite::Quelle).offen(t.betrag) > Cent::NULL)
        .map(|t| (t.datum, t.betrag))
}

fn vertrag_name(h: &Haushalt, posten: i64) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row(
            "SELECT name FROM vertrag WHERE planposten_id = ?1 ORDER BY id LIMIT 1",
            params![posten],
            |r| r.get(0),
        )
        .optional()?)
}

/// Die Zahlen einer Zahlung.
#[derive(Clone, Debug)]
pub struct Rechnung {
    pub tag: Tag,
    pub betrag: Cent,
    pub monatlich: Kennzahl,
    pub soll: Kennzahl,
    pub stand: Option<Kennzahl>,
    pub luecke: Kennzahl,
    pub noetig: Option<Kennzahl>,
}

/// Rechnet eine Zahlung; `None`, wenn sie nicht alle 3, 6 oder 12 Monate fällig ist oder kein
/// offener Termin mehr kommt. `toepfe`: alle Rücklagen.
pub fn rechnen(
    p: &Planposten,
    erfuellt: &Erfuellungen,
    toepfe: &[TopfDaten],
    heute: Tag,
) -> Option<Rechnung> {
    let n = zyklus(p.rhythmus)?;
    let (tag, betrag) = naechster(p, erfuellt, heute)?;
    let tag_text = datum::anzeigen(tag);
    let monatsbetrag = aufgerundet(betrag, n);
    let monatlich = Kennzahl {
        schluessel: schluessel::monatlich(p.id),
        titel: format!("Monatlich zurücklegen für {}", p.name),
        betrag: monatsbetrag.into(),
        rechenweg: vec![RechenZeile {
            text: format!(
                "{} {} ÷ {n} Monate (auf den Cent aufgerundet)",
                betrag.anzeigen(),
                p.rhythmus.wahl_text()
            ),
            betrag: monatsbetrag.into(),
        }],
        untertitel: None,
    };
    let e = einzahltage(heute, tag);
    let noch = Cent::new(monatsbetrag.als_cent() * e);
    let soll_betrag = (betrag - noch).max(Cent::NULL);
    let mut soll_weg = vec![RechenZeile {
        text: format!("Nächste Zahlung am {tag_text}"),
        betrag: betrag.into(),
    }];
    if e > 0 {
        soll_weg.push(RechenZeile {
            text: format!(
                "kommt noch dazu: {} × {} (jeden Monatsersten bis zur Zahlung)",
                e,
                monatsbetrag.anzeigen()
            ),
            betrag: (-(noch.min(betrag))).into(),
        });
    }
    let soll = Kennzahl {
        schluessel: schluessel::soll(p.id),
        titel: format!("Sollte jetzt zurückgelegt sein für {}", p.name),
        betrag: soll_betrag.into(),
        rechenweg: soll_weg,
        untertitel: Some(format!("damit es bis {tag_text} reicht")),
    };
    let verknuepft: Vec<&TopfDaten> = toepfe
        .iter()
        .filter(|t| t.topf.planposten_id == Some(p.id))
        .collect();
    let stand = match verknuepft.as_slice() {
        [] => None,
        // Eine Rücklage: dieselbe Kennzahl wie in der Tabelle der Rücklagen.
        [t] => Some(reserviert(t, heute)),
        mehrere => {
            let zeilen: Vec<RechenZeile> = mehrere
                .iter()
                .map(|t| RechenZeile {
                    text: t.topf.name.clone(),
                    betrag: t.bestand(heute).betrag.into(),
                })
                .collect();
            Some(Kennzahl {
                schluessel: schluessel::stand(p.id),
                titel: format!("Zurückgelegt für {}", p.name),
                betrag: Cent::new(zeilen.iter().map(|z| z.betrag.cent).sum()).into(),
                rechenweg: zeilen,
                untertitel: None,
            })
        }
    };
    let stand_betrag = stand
        .as_ref()
        .map(|k| Cent::new(k.betrag.cent))
        .unwrap_or_default();
    let luecke_betrag = (soll_betrag - stand_betrag).max(Cent::NULL);
    let luecke = Kennzahl {
        schluessel: schluessel::luecke(p.id),
        titel: format!("Lücke bei {}", p.name),
        betrag: luecke_betrag.into(),
        rechenweg: vec![
            RechenZeile {
                text: "sollte jetzt zurückgelegt sein".into(),
                betrag: soll_betrag.into(),
            },
            RechenZeile {
                text: if stand.is_some() {
                    "liegt in der Rücklage".into()
                } else {
                    "keine Rücklage verknüpft".into()
                },
                betrag: (-stand_betrag.min(soll_betrag)).into(),
            },
        ],
        untertitel: None,
    };
    let noetig = (luecke_betrag > Cent::NULL && e > 0).then(|| {
        let rest = (betrag - stand_betrag).max(Cent::NULL);
        let je = aufgerundet(rest, e);
        Kennzahl {
            schluessel: schluessel::noetig(p.id),
            titel: format!("Nötig im Monat ab jetzt für {}", p.name),
            betrag: je.into(),
            rechenweg: vec![RechenZeile {
                text: format!(
                    "Es fehlen {}, verteilt auf {e} Monatserste bis {tag_text} (aufgerundet)",
                    rest.anzeigen()
                ),
                betrag: je.into(),
            }],
            untertitel: None,
        }
    });
    Some(Rechnung {
        tag,
        betrag,
        monatlich,
        soll,
        stand,
        luecke,
        noetig,
    })
}

/// Die Ansicht: alle festen Ausgaben mit Rhythmus 3, 6 oder 12 Monate, die noch laufen.
pub fn ansicht(
    h: &Haushalt,
    posten: &[Planposten],
    toepfe: &[TopfDaten],
    heute: Tag,
) -> Ergebnis<JahreszahlungenAnsicht> {
    let erfuellt = Erfuellungen::laden(h)?;
    let mut zahlungen = Vec::new();
    for p in posten.iter().filter(|p| {
        p.art == Art::Fest
            && p.richtung == Richtung::Ausgabe
            && zyklus(p.rhythmus).is_some()
            && p.bis.is_none_or(|bis| bis >= heute)
    }) {
        let Some(Rechnung {
            tag,
            betrag,
            monatlich,
            soll,
            stand,
            luecke,
            noetig,
        }) = rechnen(p, &erfuellt, toepfe, heute)
        else {
            continue;
        };
        let konto: String = h
            .conn
            .query_row(
                "SELECT name FROM konto WHERE id = ?1",
                params![p.konto_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        let topf_id = toepfe
            .iter()
            .find(|t| t.topf.planposten_id == Some(p.id))
            .map(|t| t.topf.id);
        let (zustand_text, zustand) = if stand.is_none() && luecke.betrag.cent > 0 {
            ("keine Rücklage", "achtung")
        } else if stand.is_none() {
            ("noch nichts nötig", "neutral")
        } else if luecke.betrag.cent > 0 {
            ("Lücke", "achtung")
        } else {
            ("im Plan", "gut")
        };
        zahlungen.push((
            tag,
            Jahreszahlung {
                posten_id: p.id,
                name: p.name.clone(),
                herkunft: vertrag_name(h, p.id)?
                    .map(|n| format!("aus dem Vertrag „{n}“"))
                    .unwrap_or_default(),
                rhythmus: p.rhythmus.wahl_text().into(),
                konto,
                naechste: datum::anzeigen(tag),
                betrag: betrag.into(),
                vorlage: topf_id.is_none().then(|| TopfEingabe {
                    id: None,
                    name: p.name.clone(),
                    art: TopfArt::Jahresversicherung.als_text().into(),
                    konto_id: p.konto_id,
                    ziel: betrag.zahl(),
                    faellig: String::new(),
                    zufuehrung: Cent::new(monatlich.betrag.cent).zahl(),
                    zufuehrung_tag: 1,
                    planposten_id: Some(p.id),
                    reserviert: String::new(),
                }),
                monatlich,
                soll,
                stand,
                luecke,
                noetig,
                zustand_text: zustand_text.into(),
                zustand: zustand.into(),
                topf_id,
            },
        ));
    }
    zahlungen.sort_by_key(|(tag, z)| (*tag, z.posten_id));
    let zahlungen: Vec<Jahreszahlung> = zahlungen.into_iter().map(|(_, z)| z).collect();
    let summe = |name: &str, titel: &str, wahl: &dyn Fn(&Jahreszahlung) -> &Kennzahl| {
        (!zahlungen.is_empty()).then(|| {
            let rechenweg: Vec<RechenZeile> = zahlungen
                .iter()
                .map(|z| RechenZeile {
                    text: z.name.clone(),
                    betrag: wahl(z).betrag.clone(),
                })
                .collect();
            Kennzahl {
                schluessel: name.into(),
                titel: titel.into(),
                betrag: Cent::new(rechenweg.iter().map(|z| z.betrag.cent).sum()).into(),
                rechenweg,
                untertitel: None,
            }
        })
    };
    let monatlich = summe(
        schluessel::MONATLICH,
        "Für Jahreszahlungen monatlich zurücklegen",
        &|z| &z.monatlich,
    );
    let luecke = summe(schluessel::LUECKE, "Lücke bei den Jahreszahlungen", &|z| {
        &z.luecke
    });
    Ok(JahreszahlungenAnsicht {
        zahlungen,
        monatlich,
        luecke,
        hinweis: "Zahlungen, die nicht jeden Monat fällig sind (einmal im Jahr, alle 6 oder alle 3 Monate), aus dem Plan und aus Verträgen. Wer jeden Monat den Monatsbetrag zurücklegt, hat am Zahltag genug. „Sollte jetzt zurückgelegt sein“ ist, was dafür heute schon da sein müsste; die Lücke ist der Unterschied zur verknüpften Rücklage. Gebucht wird nichts.".into(),
    })
}
