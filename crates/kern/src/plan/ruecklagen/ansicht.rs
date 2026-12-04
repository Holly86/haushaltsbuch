//! Fertige Ansicht „Plan › Rücklagen“ und das Formular eines Topfs.
//! Gerechnet wird in `ruecklagen` und `prognose`; hier wird nur zusammengestellt und beschriftet.

use super::{Bedarf, NeuerTopf, TopfArt, TopfDaten, bedarf, gebunden, reserviert, schluessel};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::plan::blatt::{self, Wahl};
use crate::plan::{self, Art, Planposten, Richtung};
use crate::prognose;
use crate::rechnen::{self, Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use time::Duration;

/// So viele Tage zurück werden Buchungen zum Zuordnen angeboten.
const ZAHLUNGEN_TAGE: i64 = 60;

#[derive(Clone, Debug, Serialize)]
pub struct TopfZeile {
    pub id: i64,
    pub name: String,
    /// „Jahreszahlung“, „Urlaub“ …
    pub art: String,
    pub konto: String,
    pub ziel: Option<BetragAnzeige>,
    /// „15.12.2026“ oder „ohne Termin“
    pub faellig: String,
    pub reserviert: Kennzahl,
    /// Fehlt bei Töpfen ohne Ziel.
    pub fehlt: Option<Kennzahl>,
    /// Nötiger Betrag je verbleibendem Einzahltermin; fehlt ohne Fälligkeit oder wenn nichts fehlt.
    pub je_termin: Option<Kennzahl>,
    /// „34,40 € am 1.“ oder „keine“
    pub zufuehrung: String,
    /// Kurztext, z. B. „im Plan“, „Ziel erreicht“, „Zuführung reicht nicht“.
    pub stand: String,
    /// „gut“, „achtung“, „neutral“
    pub zustand: String,
    /// Anteil des Ziels in Tausendsteln (für den Balken); 0 ohne Ziel.
    pub fortschritt_promille: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct KontoDeckung {
    pub konto_id: i64,
    pub konto: String,
    pub gebunden: Kennzahl,
    pub kontostand: BetragAnzeige,
    pub kontostand_schluessel: String,
    pub gedeckt: bool,
    /// „Auf dem Konto liegen 300,00 € weniger, als reserviert sind.“ – leer, wenn gedeckt.
    pub hinweis: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArtWahl {
    pub wert: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TopfAuswahl {
    pub konten: Vec<Wahl>,
    /// Feste geplante Ausgaben, die aus einem Topf bezahlt werden können.
    pub posten: Vec<Wahl>,
    pub arten: Vec<ArtWahl>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RuecklagenAnsicht {
    /// Noch kein Topf angelegt.
    pub leer: bool,
    pub gebunden: Kennzahl,
    /// „Frei bis zum nächsten Eingang“ – dieselbe Kennzahl wie auf dem Start. Fehlt ohne Plan.
    pub frei: Option<Kennzahl>,
    pub toepfe: Vec<TopfZeile>,
    pub konten: Vec<KontoDeckung>,
    pub auswahl: TopfAuswahl,
    /// „30.11.2026“
    pub heute: String,
    pub hinweis: String,
    /// Schritt 8 · P: Rücklagen für Jahres-, Halbjahres- und Quartalszahlungen.
    pub jahreszahlungen: super::jahreszahlungen::JahreszahlungenAnsicht,
}

/// Ein Topf, wie das Formular ihn zeigt und zurückgibt. Beträge und Datum als Text; gelesen wird im Kern.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TopfEingabe {
    /// `None` = neuer Topf
    pub id: Option<i64>,
    pub name: String,
    pub art: String,
    pub konto_id: i64,
    /// leer = ohne Ziel
    pub ziel: String,
    /// leer = ohne Termin
    pub faellig: String,
    /// leer = keine Zuführung
    pub zufuehrung: String,
    pub zufuehrung_tag: u8,
    pub planposten_id: Option<i64>,
    /// Was heute reserviert ist.
    pub reserviert: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ZahlungZeile {
    pub umsatz_id: i64,
    pub datum: String,
    pub konto: String,
    pub text: String,
    pub betrag: BetragAnzeige,
    /// Von selbst zugeordnet, weil die Buchung die verknüpfte geplante Ausgabe erfüllt.
    pub automatisch: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TopfAngaben {
    pub eingabe: TopfEingabe,
    pub zeile: TopfZeile,
    /// Buchungen, die aus dem Topf bezahlt wurden.
    pub zahlungen: Vec<ZahlungZeile>,
    /// Ausgaben der letzten Wochen, die sich zuordnen lassen.
    pub moeglich: Vec<ZahlungZeile>,
}

fn konto_namen(h: &Haushalt) -> Ergebnis<Vec<(i64, String)>> {
    let mut stmt = h.conn.prepare("SELECT id, name FROM konto")?;
    let liste = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn zeile(t: &TopfDaten, posten: &[Planposten], konten: &[(i64, String)], heute: Tag) -> TopfZeile {
    let b: Bedarf = bedarf(t, posten, heute);
    let res = reserviert(t, heute);
    let res_cent = Cent::new(res.betrag.cent);
    let ziel = t.topf.ziel;
    let fehlt = (ziel != Cent::NULL).then(|| Kennzahl {
        schluessel: schluessel::fehlt(t.topf.id),
        titel: format!("Fehlt noch für {}", t.topf.name),
        betrag: b.fehlt.into(),
        rechenweg: vec![
            RechenZeile {
                text: "Ziel".into(),
                betrag: ziel.into(),
            },
            RechenZeile {
                text: "schon reserviert".into(),
                betrag: (-res_cent.min(ziel)).into(),
            },
        ],
        untertitel: None,
    });
    let je_termin = match (b.je_termin, b.termine, b.faellig) {
        (Some(betrag), Some(n), Some(faellig)) => Some(Kennzahl {
            schluessel: schluessel::je_termin(t.topf.id),
            titel: "Nötig je Einzahltermin".into(),
            betrag: betrag.into(),
            rechenweg: vec![RechenZeile {
                text: format!(
                    "Es fehlen {}, verteilt auf {} bis {}",
                    b.fehlt.anzeigen(),
                    if n == 1 {
                        "1 Einzahltermin".to_string()
                    } else {
                        format!("{n} Einzahltermine")
                    },
                    datum::anzeigen(faellig)
                ),
                betrag: betrag.into(),
            }],
            untertitel: Some(if n == 1 {
                "1 Einzahltermin bleibt".to_string()
            } else {
                format!("{n} Einzahltermine bleiben")
            }),
        }),
        _ => None,
    };
    let (stand, zustand) = if ziel == Cent::NULL {
        ("ohne Ziel".to_string(), "neutral")
    } else if b.fehlt == Cent::NULL {
        ("Ziel erreicht".to_string(), "gut")
    } else if b.faellig.is_some_and(|f| f < heute) {
        ("Fälligkeit vorbei".to_string(), "achtung")
    } else if !b.reicht {
        (
            match b.je_termin {
                Some(_) => "Zuführung reicht nicht".to_string(),
                None => "kein Einzahltermin mehr".to_string(),
            },
            "achtung",
        )
    } else if b.faellig.is_none() && t.topf.zufuehrung == Cent::NULL {
        ("ohne Zuführung".to_string(), "neutral")
    } else {
        ("im Plan".to_string(), "gut")
    };
    TopfZeile {
        id: t.topf.id,
        name: t.topf.name.clone(),
        art: t.topf.art.anzeige().into(),
        konto: konten
            .iter()
            .find(|k| k.0 == t.topf.konto_id)
            .map(|k| k.1.clone())
            .unwrap_or_default(),
        ziel: (ziel != Cent::NULL).then(|| ziel.into()),
        faellig: b
            .faellig
            .map(datum::anzeigen)
            .unwrap_or_else(|| "ohne Termin".into()),
        reserviert: res,
        fehlt,
        je_termin,
        zufuehrung: if t.topf.zufuehrung == Cent::NULL {
            "keine".into()
        } else if t.topf.zufuehrung_tag >= 31 {
            format!("{} am Monatsletzten", t.topf.zufuehrung.anzeigen())
        } else {
            format!(
                "{} am {}.",
                t.topf.zufuehrung.anzeigen(),
                t.topf.zufuehrung_tag
            )
        },
        stand,
        zustand: zustand.into(),
        fortschritt_promille: if ziel > Cent::NULL {
            (res_cent.als_cent() * 1000 / ziel.als_cent()).clamp(0, 1000)
        } else {
            0
        },
    }
}

fn auswahl(h: &Haushalt, posten: &[Planposten]) -> Ergebnis<TopfAuswahl> {
    Ok(TopfAuswahl {
        konten: blatt::auswahl(h)?.konten,
        posten: posten
            .iter()
            .filter(|p| p.richtung == Richtung::Ausgabe && p.art == Art::Fest)
            .map(|p| Wahl {
                id: p.id,
                name: format!("{} ({})", p.name, p.rhythmus.anzeige()),
            })
            .collect(),
        arten: TopfArt::ALLE
            .into_iter()
            .map(|a| ArtWahl {
                wert: a.als_text().into(),
                text: a.anzeige().into(),
            })
            .collect(),
    })
}

/// Die Ansicht „Plan › Rücklagen“.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<RuecklagenAnsicht> {
    let toepfe = super::alle(h)?;
    let posten = plan::alle_posten(h)?;
    let konten = konto_namen(h)?;
    let mut deckung = Vec::new();
    for (konto_id, name) in &konten {
        if !toepfe.iter().any(|t| t.topf.konto_id == *konto_id) {
            continue;
        }
        let g = gebunden(&toepfe, Some(*konto_id), heute);
        let stand = rechnen::kontostand(h, *konto_id, heute)?;
        let luecke = Cent::new(g.betrag.cent - stand.betrag.cent);
        deckung.push(KontoDeckung {
            konto_id: *konto_id,
            konto: name.clone(),
            gebunden: g,
            kontostand: stand.betrag,
            kontostand_schluessel: stand.schluessel,
            gedeckt: luecke <= Cent::NULL,
            hinweis: if luecke > Cent::NULL {
                format!(
                    "Auf „{name}“ liegen {} weniger, als dort reserviert sind.",
                    luecke.anzeigen()
                )
            } else {
                String::new()
            },
        });
    }
    Ok(RuecklagenAnsicht {
        leer: toepfe.is_empty(),
        gebunden: gebunden(&toepfe, None, heute),
        frei: prognose::start_kennzahl(h, heute)?,
        toepfe: toepfe
            .iter()
            .map(|t| zeile(t, &posten, &konten, heute))
            .collect(),
        konten: deckung,
        auswahl: auswahl(h, &posten)?,
        jahreszahlungen: super::jahreszahlungen::ansicht(h, &posten, &toepfe, heute)?,
        heute: datum::anzeigen(heute),
        hinweis: "Eine Rücklage bucht nichts. Sie merkt vor, wofür Geld auf einem Konto gedacht ist – dieses Geld gilt nicht als frei. Wird eine Zahlung aus der Rücklage bezahlt, löst sie die Bindung genau einmal."
            .into(),
    })
}

fn zahlung_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<ZahlungZeile> {
    let tag: String = r.get(1)?;
    let gegenpartei: String = r.get(3)?;
    let zweck: String = r.get(4)?;
    Ok(ZahlungZeile {
        umsatz_id: r.get(0)?,
        datum: datum::lesen(&tag).map(datum::anzeigen).unwrap_or(tag),
        konto: r.get(2)?,
        text: match (gegenpartei.trim(), zweck.trim()) {
            ("", z) => z.to_string(),
            (g, "") => g.to_string(),
            (g, z) => format!("{g} · {z}"),
        },
        betrag: Cent::new(r.get(5)?).into(),
        automatisch: r.get(6)?,
    })
}

/// Formular und Zahlungen eines Topfs.
pub fn topf_angaben(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<TopfAngaben> {
    let t = super::topf_laden(h, id)?;
    let posten = plan::alle_posten(h)?;
    let konten = konto_namen(h)?;
    let z = zeile(&t, &posten, &konten, heute);
    let mut stmt = h.conn.prepare(
        "SELECT u.id, u.datum, k.name, u.gegenpartei, u.verwendungszweck, u.betrag_cent, b.von_hand = 0
         FROM ruecklage_bewegung b JOIN umsatz u ON u.id = b.umsatz_id JOIN konto k ON k.id = u.konto_id
         WHERE b.ruecklage_id = ?1 ORDER BY u.datum DESC, u.id DESC",
    )?;
    let zahlungen = stmt
        .query_map(params![id], zahlung_aus_zeile)?
        .collect::<Result<_, _>>()?;
    let mut stmt = h.conn.prepare(
        "SELECT u.id, u.datum, k.name, u.gegenpartei, u.verwendungszweck, u.betrag_cent, 0
         FROM umsatz u JOIN konto k ON k.id = u.konto_id
         WHERE u.betrag_cent < 0 AND u.gegenbuchung_id IS NULL AND u.datum >= ?1
           AND u.id NOT IN (SELECT umsatz_id FROM ruecklage_bewegung
                            WHERE umsatz_id IS NOT NULL AND ruecklage_id IS NOT NULL)
         ORDER BY u.datum DESC, u.id DESC LIMIT 25",
    )?;
    let moeglich = stmt
        .query_map(
            params![datum::iso(heute - Duration::days(ZAHLUNGEN_TAGE))],
            zahlung_aus_zeile,
        )?
        .collect::<Result<_, _>>()?;
    let leer_oder = |c: Cent| {
        if c == Cent::NULL {
            String::new()
        } else {
            c.zahl()
        }
    };
    Ok(TopfAngaben {
        eingabe: TopfEingabe {
            id: Some(id),
            name: t.topf.name.clone(),
            art: t.topf.art.als_text().into(),
            konto_id: t.topf.konto_id,
            ziel: leer_oder(t.topf.ziel),
            faellig: t.topf.faellig.map(datum::anzeigen).unwrap_or_default(),
            zufuehrung: leer_oder(t.topf.zufuehrung),
            zufuehrung_tag: t.topf.zufuehrung_tag,
            planposten_id: t.topf.planposten_id,
            reserviert: Cent::new(z.reserviert.betrag.cent).zahl(),
        },
        zeile: z,
        zahlungen,
        moeglich,
    })
}

fn betrag_oder_null(text: &str) -> Ergebnis<Cent> {
    if text.trim().is_empty() {
        Ok(Cent::NULL)
    } else {
        blatt::betrag_lesen(text)
    }
}

/// Speichert das Formular: legt an (ohne `id`) oder ändert. Gibt die Nummer des Topfs zurück.
/// Weicht „reserviert“ vom gerechneten Bestand ab, wird der Bestand von heute neu festgelegt.
pub fn topf_speichern(h: &Haushalt, e: &TopfEingabe, heute: Tag) -> Ergebnis<i64> {
    let angaben = NeuerTopf {
        name: e.name.clone(),
        art: TopfArt::lesen(&e.art),
        konto_id: e.konto_id,
        ziel: betrag_oder_null(&e.ziel)?,
        faellig: if e.faellig.trim().is_empty() {
            None
        } else {
            Some(blatt::tag_lesen(&e.faellig, "fällig am")?)
        },
        zufuehrung: betrag_oder_null(&e.zufuehrung)?,
        zufuehrung_tag: e.zufuehrung_tag,
        planposten_id: e.planposten_id,
    };
    let reserviert_neu = betrag_oder_null(&e.reserviert)?;
    match e.id {
        None => super::topf_anlegen(h, &angaben, reserviert_neu, heute),
        Some(id) => {
            let schritt = h.schritt()?;
            super::topf_aendern(h, id, &angaben, heute)?;
            if super::topf_laden(h, id)?.bestand(heute).betrag != reserviert_neu {
                super::bestand_setzen(h, id, reserviert_neu, heute)?;
            }
            schritt.commit()?;
            Ok(id)
        }
    }
}
