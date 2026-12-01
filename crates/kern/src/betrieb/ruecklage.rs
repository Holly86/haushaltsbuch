//! Steuerrücklage, geplante Entnahme und die erwarteten Geldbewegungen der Betriebe.
//!
//! **Steuerrücklage (Abnahmefall 16):** Die geplante oder festgesetzte Steuer trägt der Mensch ein.
//! Das Geld dafür liegt in einem Rücklagentopf der Art „Steuern“ (`plan::ruecklagen`) und gilt
//! dort als gebunden. Wird die Steuer gezahlt, löst die Buchung die Bindung – genau einmal, weil
//! jede Buchung höchstens einmal bei den Rücklagen und höchstens einmal bei einer Steuer steht.
//!
//! **Entnahme (Abnahmefall 15):** Was der Betrieb am Entnahmetag abgeben kann =
//! Stand des Hauptkontos (heute + erwartete Kundenzahlungen − fällige Verbindlichkeiten − frühere
//! Entnahmen) − Reserve (`betrieb.reserve_cent`) − Steuerrücklage auf diesem Konto − später fällige
//! Verbindlichkeiten, auf volle Euro abgerundet. Geplante Posten aus dem Plan auf dem Betriebskonto
//! sind nicht eingerechnet (die Vorschau zeigt sie auf dem Konto).

use super::journal::{self, Art, NeuerPosten, betrag_lesen};
use super::rechnungen::{self, Richtung, Status};
use super::{Betrieb, schluessel, tag_lesen, ungueltig};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::plan::ruecklagen::{self, NeuerTopf, TopfArt, TopfDaten};
use crate::prognose::{Ereignis, Herkunft};
use crate::rechnen::{self, Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// So nah an der Fälligkeit muss eine Abbuchung liegen, um von selbst als Steuerzahlung zu gelten.
const STEUERZAHLUNG_TAGE: i64 = 15;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Steuer {
    pub id: i64,
    pub betrieb_id: i64,
    pub bezeichnung: String,
    pub betrag: Cent,
    pub faellig: Tag,
    pub festgesetzt: bool,
    /// Die Buchung, mit der gezahlt wurde.
    pub umsatz_id: Option<i64>,
    pub notiz: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SteuerEingabe {
    #[serde(default)]
    pub id: Option<i64>,
    pub betrieb_id: i64,
    pub bezeichnung: String,
    pub betrag: String,
    pub faellig: String,
    #[serde(default)]
    pub festgesetzt: bool,
    #[serde(default)]
    pub notiz: String,
}

/// Eingetragene Steuern eines Betriebs, nach Fälligkeit.
pub fn steuern(h: &Haushalt, betrieb_id: i64) -> Ergebnis<Vec<Steuer>> {
    let mut stmt = h.conn.prepare(
        "SELECT s.id, s.betrieb_id, s.bezeichnung, s.betrag_cent, s.faellig, s.festgesetzt,
                (SELECT u.id FROM umsatz u WHERE u.id = s.umsatz_id), s.notiz
         FROM betrieb_steuer s WHERE s.betrieb_id = ?1 ORDER BY s.faellig, s.id",
    )?;
    let liste = stmt
        .query_map(params![betrieb_id], |r| {
            Ok(Steuer {
                id: r.get(0)?,
                betrieb_id: r.get(1)?,
                bezeichnung: r.get(2)?,
                betrag: Cent::new(r.get(3)?),
                faellig: datum::lesen(&r.get::<_, String>(4)?).unwrap_or(Tag::MIN),
                festgesetzt: r.get(5)?,
                umsatz_id: r.get(6)?,
                notiz: r.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn steuer_laden(h: &Haushalt, id: i64) -> Ergebnis<Steuer> {
    let betrieb: Option<i64> = h
        .conn
        .query_row(
            "SELECT betrieb_id FROM betrieb_steuer WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    betrieb
        .map(|b| steuern(h, b))
        .transpose()?
        .and_then(|l| l.into_iter().find(|s| s.id == id))
        .ok_or_else(|| Fehler::Ungueltig("Diese Steuerzahlung gibt es nicht mehr.".into()))
}

/// Der Rücklagentopf des Betriebs, wenn er einen hat.
pub fn topf(h: &Haushalt, b: &Betrieb) -> Ergebnis<Option<TopfDaten>> {
    let Some(id) = b.ruecklage_id else {
        return Ok(None);
    };
    Ok(ruecklagen::alle(h)?.into_iter().find(|t| t.topf.id == id))
}

/// Hält Ziel und Fälligkeit des Topfs gleich mit den noch nicht gezahlten Steuern.
fn topf_abgleichen(h: &Haushalt, betrieb_id: i64, heute: Tag) -> Ergebnis<()> {
    let b = super::laden(h, betrieb_id)?;
    let Some(t) = topf(h, &b)? else {
        return Ok(());
    };
    let offene: Vec<Steuer> = steuern(h, b.id)?
        .into_iter()
        .filter(|s| s.umsatz_id.is_none())
        .collect();
    let ziel: Cent = offene.iter().map(|s| s.betrag).sum();
    let faellig = offene.iter().map(|s| s.faellig).min();
    if t.topf.ziel == ziel && t.topf.faellig == faellig {
        return Ok(());
    }
    ruecklagen::topf_aendern(
        h,
        t.topf.id,
        &NeuerTopf {
            ziel,
            faellig,
            ..t.topf.angaben.clone()
        },
        heute,
    )
}

/// Trägt eine geplante oder festgesetzte Steuer ein oder ändert sie.
pub fn steuer_speichern(h: &Haushalt, e: &SteuerEingabe, heute: Tag) -> Ergebnis<i64> {
    h.schreibbar()?;
    let b = super::laden(h, e.betrieb_id)?;
    let bezeichnung = e.bezeichnung.trim();
    if bezeichnung.is_empty() {
        return ungueltig(
            "Bitte angeben, welche Steuer das ist (zum Beispiel „Vorauszahlung 4. Quartal“).",
        );
    }
    let betrag = betrag_lesen(&e.betrag, "den Betrag")?;
    let faellig = tag_lesen(&e.faellig, "die Fälligkeit")?;
    let schritt = h.schritt()?;
    let id = match e.id {
        Some(id) => {
            steuer_laden(h, id)?;
            h.conn.execute(
                "UPDATE betrieb_steuer SET bezeichnung = ?2, betrag_cent = ?3, faellig = ?4, festgesetzt = ?5,
                        notiz = ?6 WHERE id = ?1",
                params![
                    id,
                    bezeichnung,
                    betrag.als_cent(),
                    datum::iso(faellig),
                    e.festgesetzt,
                    e.notiz.trim()
                ],
            )?;
            id
        }
        None => {
            h.conn.execute(
                "INSERT INTO betrieb_steuer(betrieb_id, bezeichnung, betrag_cent, faellig, festgesetzt, notiz)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    b.id,
                    bezeichnung,
                    betrag.als_cent(),
                    datum::iso(faellig),
                    e.festgesetzt,
                    e.notiz.trim()
                ],
            )?;
            h.conn.last_insert_rowid()
        }
    };
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!(
            "{}: {} über {} eingetragen",
            b.name,
            bezeichnung,
            betrag.anzeigen()
        ),
    )?;
    topf_abgleichen(h, b.id, heute)?;
    schritt.commit()?;
    Ok(id)
}

/// Löscht eine eingetragene Steuer. Eine schon zugeordnete Zahlung wird vorher gelöst.
pub fn steuer_loeschen(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let s = steuer_laden(h, id)?;
    let schritt = h.schritt()?;
    if let Some(umsatz) = s.umsatz_id {
        for p in journal::posten_zum_umsatz(h, umsatz)? {
            if p.art == Art::Steuer {
                journal::posten_entfernen(h, p.id)?;
            }
        }
    }
    h.conn
        .execute("DELETE FROM betrieb_steuer WHERE id = ?1", params![id])?;
    topf_abgleichen(h, s.betrieb_id, heute)?;
    schritt.commit()
}

/// Richtet die Steuerrücklage ein: ein Rücklagentopf der Art „Steuern“ auf dem gewählten Konto.
/// `reserviert` ist, was heute schon dafür zurückgelegt ist; `zufuehrung` kommt jeden Monat dazu.
/// Hat der Betrieb schon einen Topf, wird dieser zurückgegeben.
pub fn topf_einrichten(
    h: &Haushalt,
    betrieb_id: i64,
    konto_id: i64,
    reserviert: Cent,
    zufuehrung: Cent,
    heute: Tag,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    let b = super::laden(h, betrieb_id)?;
    if let Some(t) = topf(h, &b)? {
        return Ok(t.topf.id);
    }
    let schritt = h.schritt()?;
    let id = ruecklagen::topf_anlegen(
        h,
        &NeuerTopf {
            zufuehrung,
            ..NeuerTopf::einfach(
                &format!("Steuern {}", b.name),
                TopfArt::Steuern,
                konto_id,
                Cent::NULL,
            )
        },
        reserviert,
        heute,
    )?;
    h.conn.execute(
        "UPDATE betrieb SET ruecklage_id = ?2 WHERE id = ?1",
        params![b.id, id],
    )?;
    topf_abgleichen(h, b.id, heute)?;
    schritt.commit()?;
    Ok(id)
}

/// Die Steuer wurde mit dieser Buchung gezahlt: Die Buchung steht im Journal (ohne den Gewinn zu
/// ändern) und löst die Bindung im Rücklagentopf – genau einmal. Ein zweiter Aufruf mit derselben
/// Buchung ändert nichts (Abnahmefall 16).
pub fn steuerzahlung_zuordnen(
    h: &Haushalt,
    steuer_id: i64,
    umsatz_id: i64,
    heute: Tag,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let s = steuer_laden(h, steuer_id)?;
    match s.umsatz_id {
        Some(alt) if alt == umsatz_id => return Ok(()),
        Some(_) => {
            return ungueltig(
                "Diese Steuer ist schon bezahlt. Bitte die alte Zahlung zuerst lösen.",
            );
        }
        None => {}
    }
    let andere: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM betrieb_steuer WHERE umsatz_id = ?1)",
        params![umsatz_id],
        |r| r.get(0),
    )?;
    if andere {
        return ungueltig("Mit dieser Buchung ist schon eine andere Steuer bezahlt.");
    }
    let b = super::laden(h, s.betrieb_id)?;
    let schritt = h.schritt()?;
    journal::einfuegen(
        h,
        &b,
        &NeuerPosten {
            umsatz: Some((umsatz_id, None)),
            text: s.bezeichnung.clone(),
            partner: "Finanzamt".into(),
            ..NeuerPosten::einfach(b.id, Art::Steuer, "")
        },
    )?;
    h.conn.execute(
        "UPDATE betrieb_steuer SET umsatz_id = ?2 WHERE id = ?1",
        params![steuer_id, umsatz_id],
    )?;
    if let Some(t) = topf(h, &b)? {
        ruecklagen::zahlung_zuordnen(h, t.topf.id, umsatz_id)?;
    }
    topf_abgleichen(h, b.id, heute)?;
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!("{}: {} bezahlt", b.name, s.bezeichnung),
    )?;
    schritt.commit()
}

/// Nimmt die Zuordnung einer Steuerzahlung zurück: Die Steuer ist wieder offen. Die Bindung im
/// Topf bleibt gelöst, bis die Zahlung dort von Hand wieder zugeordnet wird (Plan › Rücklagen).
pub(crate) fn steuerzahlung_loesen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE betrieb_steuer SET umsatz_id = NULL WHERE umsatz_id = ?1",
        params![umsatz_id],
    )?;
    ruecklagen::zahlung_loesen(h, umsatz_id)
}

/// Erkennt neue Abbuchungen als Zahlung einer eingetragenen Steuer: genau der Betrag, höchstens
/// 15 Tage um die Fälligkeit, und „Finanzamt“ oder die Steuernummer steht im Text.
pub fn steuerzahlungen_erkennen(h: &Haushalt, neue: &[i64]) -> Ergebnis<()> {
    let betriebe: Vec<Betrieb> = super::alle(h)?.into_iter().filter(|b| b.aktiv).collect();
    for umsatz_id in neue {
        let Ok(u) = journal::buchung_info(h, *umsatz_id, None) else {
            continue;
        };
        if !u.betrag.ist_negativ() || u.umbuchung {
            continue;
        }
        let belegt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM steuer_zuordnung WHERE umsatz_id = ?1)
                 OR EXISTS(SELECT 1 FROM umsatz_teil WHERE umsatz_id = ?1)
                 OR EXISTS(SELECT 1 FROM betrieb_steuer WHERE umsatz_id = ?1)",
            params![umsatz_id],
            |r| r.get(0),
        )?;
        if belegt {
            continue;
        }
        let text = crate::suche::normalisieren(&format!("{} {}", u.gegenpartei, u.zweck));
        let ziffern: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        'suche: for b in &betriebe {
            let nummer: String = b
                .steuernummer
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
            if !(text.contains("finanzamt") || (nummer.len() >= 8 && ziffern.contains(&nummer))) {
                continue;
            }
            for s in steuern(h, b.id)? {
                if s.umsatz_id.is_none()
                    && s.betrag == u.betrag.betrag()
                    && (s.faellig - u.datum).whole_days().abs() <= STEUERZAHLUNG_TAGE
                {
                    match steuerzahlung_zuordnen(h, s.id, *umsatz_id, crate::plan::heute(h)) {
                        Ok(()) | Err(Fehler::Ungueltig(_)) => {}
                        Err(e) => return Err(e),
                    }
                    break 'suche;
                }
            }
        }
    }
    Ok(())
}

/// Die Zahlen der Steuerrücklage eines Betriebs.
#[derive(Clone, Debug)]
pub struct Stand {
    pub topf: Option<TopfDaten>,
    /// Dieselbe Kennzahl wie in Plan › Rücklagen.
    pub reserviert: Option<Kennzahl>,
    pub offen: Kennzahl,
    pub fehlt: Kennzahl,
    pub steuern: Vec<Steuer>,
}

/// **Steuerrücklage**: noch zu zahlende eingetragene Steuern, reserviert im Topf, was noch fehlt.
pub fn stand(h: &Haushalt, b: &Betrieb, heute: Tag) -> Ergebnis<Stand> {
    let alle = steuern(h, b.id)?;
    let topf = topf(h, b)?;
    let mut summe = Cent::NULL;
    let mut weg = Vec::new();
    for s in alle.iter().filter(|s| s.umsatz_id.is_none()) {
        summe += s.betrag;
        weg.push(RechenZeile {
            text: format!(
                "{} · fällig {} · {}",
                s.bezeichnung,
                datum::anzeigen(s.faellig),
                if s.festgesetzt {
                    "festgesetzt"
                } else {
                    "geschätzt"
                }
            ),
            betrag: s.betrag.into(),
        });
    }
    let offen = Kennzahl {
        schluessel: schluessel::steuer_offen(b.id),
        titel: "Steuern noch zu zahlen".into(),
        betrag: summe.into(),
        rechenweg: weg,
        untertitel: Some("eingetragen laut Bescheid oder eigener Schätzung".into()),
    };
    let reserviert = topf.as_ref().map(|t| ruecklagen::reserviert(t, heute));
    let drin = reserviert
        .as_ref()
        .map(|k| Cent::new(k.betrag.cent))
        .unwrap_or(Cent::NULL);
    let fehlt = Kennzahl {
        schluessel: schluessel::ruecklage_fehlt(b.id),
        titel: "Fehlt in der Rücklage".into(),
        betrag: (summe - drin).max(Cent::NULL).into(),
        rechenweg: vec![
            RechenZeile {
                text: "Steuern noch zu zahlen".into(),
                betrag: summe.into(),
            },
            RechenZeile {
                text: if topf.is_some() {
                    "Reserviert in der Rücklage".to_string()
                } else {
                    "Noch keine Rücklage eingerichtet".to_string()
                },
                betrag: (-drin).into(),
            },
        ],
        untertitel: (drin > summe).then(|| "mehr reserviert als eingetragen".to_string()),
    };
    Ok(Stand {
        topf,
        reserviert,
        offen,
        fehlt,
        steuern: alle,
    })
}

/// Vorschlag „x % des Gewinns“ – nur wenn die Einstellung `betrieb.ruecklage_prozent` über 0 liegt.
/// Das ist keine Steuerberechnung.
pub fn vorschlag(h: &Haushalt, b: &Betrieb, jahr: i32) -> Ergebnis<Option<Kennzahl>> {
    let prozent = super::zahl_einstellung(h, "betrieb.ruecklage_prozent")?.clamp(0, 100);
    if prozent == 0 {
        return Ok(None);
    }
    let gewinn = journal::euer(h, b, jahr)?.gewinn.max(Cent::NULL);
    let betrag = Cent::new(gewinn.als_cent() * prozent / 100);
    Ok(Some(Kennzahl {
        schluessel: schluessel::ruecklage_vorschlag(b.id, jahr),
        titel: format!("Vorschlag: {prozent} % des Gewinns zurücklegen"),
        betrag: betrag.into(),
        rechenweg: vec![
            RechenZeile {
                text: format!("Gewinn {} bisher", b.wj_text(jahr)),
                betrag: gewinn.into(),
            },
            RechenZeile {
                text: format!("davon {prozent} % (eingestellt)"),
                betrag: betrag.into(),
            },
        ],
        untertitel: Some("Faustregel aus den Einstellungen, keine Steuerberechnung".into()),
    }))
}

/// Eine geplante Entnahme mit ihrem Rechenweg.
#[derive(Clone, Debug, PartialEq)]
pub struct Entnahme {
    pub tag: Tag,
    pub betrag: Cent,
    pub von_konto: i64,
    pub auf_konto: i64,
    pub rechenweg: Vec<RechenZeile>,
}

fn konto_aktiv(h: &Haushalt, id: i64) -> Ergebnis<bool> {
    Ok(h.conn
        .query_row("SELECT aktiv FROM konto WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or(false))
}

/// Geplante Entnahmen von heute (ausgeschlossen) bis `ende`: an jedem Entnahmetag das, was der
/// Betrieb über Reserve und Steuerrücklage hinaus abgeben kann. Auch ein Tag mit 0,00 € steht in
/// der Liste – sein Rechenweg zeigt, warum nichts geht.
pub fn entnahmen(h: &Haushalt, b: &Betrieb, heute: Tag, ende: Tag) -> Ergebnis<Vec<Entnahme>> {
    let (Some(ziel), Some(tag_im_monat), Some(haupt)) =
        (b.entnahme_konto_id, b.entnahme_tag, b.hauptkonto())
    else {
        return Ok(Vec::new());
    };
    if ziel == haupt || !konto_aktiv(h, ziel)? || !konto_aktiv(h, haupt)? {
        return Ok(Vec::new());
    }
    let start = Cent::new(rechnen::kontostand(h, haupt, heute)?.betrag.cent);
    let reserve = Cent::new(super::zahl_einstellung(h, "betrieb.reserve_cent")?);
    let topf = topf(h, b)?.filter(|t| t.topf.konto_id == haupt);
    let offene: Vec<_> = rechnungen::alle(h, b.id)?
        .into_iter()
        .filter(|r| r.status == Status::Offen && r.offen() > Cent::NULL)
        .collect();
    // Schon erfasste Buchungen mit späterem Datum stehen noch nicht im Kontostand von heute.
    let mut stmt = h.conn.prepare(
        "SELECT datum, betrag_cent FROM umsatz WHERE konto_id = ?1 AND datum > ?2 AND datum <= ?3",
    )?;
    let spaeter: Vec<(Tag, Cent)> = stmt
        .query_map(params![haupt, datum::iso(heute), datum::iso(ende)], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?
        .filter_map(|z| z.ok())
        .filter_map(|(t, c)| Some((datum::lesen(&t)?, Cent::new(c))))
        .collect();

    let mut liste = Vec::new();
    let mut entnommen = Cent::NULL;
    let mut monat = Monat::von(heute);
    while monat <= Monat::von(ende) {
        let tag = monat.tag(tag_im_monat);
        monat = monat.plus(1);
        if tag <= heute || tag > ende {
            continue;
        }
        let bis = |r: &&rechnungen::Rechnung| r.erwartet_am(heute) <= tag;
        let kunden: Cent = offene
            .iter()
            .filter(|r| r.richtung == Richtung::Forderung)
            .filter(bis)
            .map(|r| r.offen())
            .sum();
        let schulden: Cent = offene
            .iter()
            .filter(|r| r.richtung == Richtung::Verbindlichkeit)
            .map(|r| r.offen())
            .sum();
        let vorgemerkt: Cent = spaeter
            .iter()
            .filter(|(t, _)| *t <= tag)
            .map(|(_, c)| *c)
            .sum();
        let gebunden = topf
            .as_ref()
            .map(|t| t.bestand(tag).betrag)
            .unwrap_or(Cent::NULL);
        let frei = start + kunden + vorgemerkt - schulden - entnommen - reserve - gebunden;
        let betrag = Cent::new((frei.als_cent().max(0) / 100) * 100);
        let mut weg = vec![RechenZeile {
            text: format!("Kontostand heute, {}", datum::anzeigen(heute)),
            betrag: start.into(),
        }];
        let mut zeile = |text: String, wert: Cent| {
            if wert != Cent::NULL {
                weg.push(RechenZeile {
                    text,
                    betrag: wert.into(),
                });
            }
        };
        zeile(
            format!("Erwartete Kundenzahlungen bis {}", datum::anzeigen(tag)),
            kunden,
        );
        zeile("Schon erfasste Buchungen bis dahin".into(), vorgemerkt);
        zeile("Offene Rechnungen an den Betrieb".into(), -schulden);
        zeile("Frühere geplante Entnahmen".into(), -entnommen);
        zeile("Reserve des Betriebs (eingestellt)".into(), -reserve);
        zeile("Für Steuern reserviert".into(), -gebunden);
        zeile(
            "Abgerundet auf volle Euro".into(),
            betrag - frei.max(Cent::NULL),
        );
        if frei.ist_negativ() {
            zeile("Nichts frei: Es bleibt bei 0,00 €".into(), -frei);
        }
        entnommen += betrag;
        liste.push(Entnahme {
            tag,
            betrag,
            von_konto: haupt,
            auf_konto: ziel,
            rechenweg: weg,
        });
    }
    Ok(liste)
}

/// **Nächste Entnahme**: die erste geplante Entnahme mit Rechenweg. `None` ohne geplante Entnahme.
pub fn naechste_entnahme(h: &Haushalt, b: &Betrieb, heute: Tag) -> Ergebnis<Option<Kennzahl>> {
    let ende = Monat::von(heute).plus(2).letzter();
    let Some(e) = entnahmen(h, b, heute, ende)?.into_iter().next() else {
        return Ok(None);
    };
    let ziel: String = h.conn.query_row(
        "SELECT name FROM konto WHERE id = ?1",
        params![e.auf_konto],
        |r| r.get(0),
    )?;
    Ok(Some(Kennzahl {
        schluessel: schluessel::entnahme(b.id),
        titel: "Nächste Entnahme möglich".into(),
        betrag: e.betrag.into(),
        rechenweg: e.rechenweg,
        untertitel: Some(format!("am {} auf {ziel}", datum::anzeigen(e.tag))),
    }))
}

fn ereignis(
    tag: Tag,
    faellig: Tag,
    konto_id: i64,
    betrag: Cent,
    text: String,
    herkunft: Herkunft,
) -> Ereignis {
    Ereignis {
        datum: tag,
        faellig,
        konto_id,
        real: betrag,
        sicher: betrag,
        text,
        herkunft,
        posten_id: None,
        eingang: false,
        umbuchung: false,
        gegenkonto_id: None,
        simuliert: false,
        aus_historie: false,
    }
}

/// Siehe [`super::prognose_ereignisse`]. Betriebe ohne Konto liefern nichts: Dann ist nicht
/// bekannt, wo das Geld ankommt.
pub fn prognose_ereignisse(h: &Haushalt, heute: Tag, ende: Tag) -> Ergebnis<Vec<Ereignis>> {
    let gibt_tabelle: bool = h.conn.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'betrieb'",
        [],
        |r| r.get(0),
    )?;
    if !gibt_tabelle {
        return Ok(Vec::new());
    }
    let mut liste = Vec::new();
    for b in super::alle(h)?.into_iter().filter(|b| b.aktiv) {
        let Some(haupt) = b.hauptkonto() else {
            continue;
        };
        if !konto_aktiv(h, haupt)? {
            continue;
        }
        for r in rechnungen::alle(h, b.id)? {
            let rest = r.offen();
            let tag = r.erwartet_am(heute);
            if r.status != Status::Offen || rest == Cent::NULL || tag > ende {
                continue;
            }
            liste.push(match r.richtung {
                Richtung::Forderung => ereignis(
                    tag,
                    r.faellig,
                    haupt,
                    rest,
                    format!("Kundenzahlung {}", r.partner),
                    Herkunft::Erwartet,
                ),
                Richtung::Verbindlichkeit => ereignis(
                    tag,
                    r.faellig,
                    haupt,
                    -rest,
                    format!("Rechnung {}", r.partner),
                    Herkunft::Geplant,
                ),
            });
        }
        for e in entnahmen(h, &b, heute, ende)? {
            if e.betrag == Cent::NULL {
                continue;
            }
            let text = format!("Entnahme {}", b.name);
            liste.push(Ereignis {
                umbuchung: true,
                gegenkonto_id: Some(e.auf_konto),
                ..ereignis(
                    e.tag,
                    e.tag,
                    e.von_konto,
                    -e.betrag,
                    text.clone(),
                    Herkunft::Geplant,
                )
            });
            liste.push(Ereignis {
                umbuchung: true,
                gegenkonto_id: Some(e.von_konto),
                ..ereignis(e.tag, e.tag, e.auf_konto, e.betrag, text, Herkunft::Geplant)
            });
        }
    }
    Ok(liste)
}
