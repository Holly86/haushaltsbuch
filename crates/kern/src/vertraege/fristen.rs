//! Fristen: Kündigung, Ende der Zinsbindung, Ende der 0-%-Phase, Angebotsgültigkeit.
//!
//! Kündigung, Zinsbindung und 0-%-Phase ergeben sich aus den Vertragsangaben; alles andere
//! (z. B. „Angebot gültig bis“) wird von Hand eingetragen. Jede Frist hat ein Datum und – wenn
//! bekannt – die Fundstelle im Dokument. Rechtzeitig vorher steht sie in „Zu erledigen“
//! (Einstellung `vertraege.frist_vorlauf_tage`).

use super::{ANTWORT_OK, ANTWORT_SCHREIBEN, AUFGABE_FRIST, Einheit, Status, Vertrag};
use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use std::collections::HashSet;
use time::Duration;

pub const EINSTELLUNG_VORLAUF: &str = "vertraege.frist_vorlauf_tage";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FristArt {
    Kuendigung,
    Zinsbindung,
    NullProzent,
    Angebot,
    Sonstiges,
}

impl FristArt {
    pub fn als_text(self) -> &'static str {
        match self {
            FristArt::Kuendigung => "kuendigung",
            FristArt::Zinsbindung => "zinsbindung",
            FristArt::NullProzent => "null_prozent",
            FristArt::Angebot => "angebot",
            FristArt::Sonstiges => "sonstiges",
        }
    }

    pub fn lesen(text: &str) -> Option<FristArt> {
        Some(match text {
            "kuendigung" => FristArt::Kuendigung,
            "zinsbindung" => FristArt::Zinsbindung,
            "null_prozent" => FristArt::NullProzent,
            "angebot" => FristArt::Angebot,
            "sonstiges" => FristArt::Sonstiges,
            _ => return None,
        })
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            FristArt::Kuendigung => "Kündigung",
            FristArt::Zinsbindung => "Zinsbindung endet",
            FristArt::NullProzent => "0-%-Phase endet",
            FristArt::Angebot => "Angebot gültig bis",
            FristArt::Sonstiges => "Frist",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frist {
    pub vertrag_id: i64,
    /// Nur bei Fristen von Hand (zum Ändern und Löschen).
    pub id: Option<i64>,
    pub art: FristArt,
    /// Letzter Tag, an dem noch gehandelt werden kann.
    pub datum: Tag,
    /// Eigener Titel einer Frist von Hand (sonst leer).
    pub titel: String,
    /// Fertiger Satz, z. B. „Kündigung bis 30.11.2026, sonst läuft der Vertrag bis 31.12.2027.“
    pub text: String,
    pub fundstelle: String,
    pub dokument_id: Option<i64>,
}

/// Der Tag `zahl` Einheiten vor dem Ablauf. „3 Monate zum 31.12.“ → 30.09.
pub fn kuendigung_bis(ablauf: Tag, zahl: i64, einheit: Einheit) -> Tag {
    match einheit {
        Einheit::Tage => ablauf - Duration::days(zahl),
        Einheit::Wochen => ablauf - Duration::days(zahl * 7),
        Einheit::Monate => {
            // Vom Tag nach dem Ablauf die Monate zurück, dann einen Tag davor.
            let danach = ablauf + Duration::days(1);
            Monat::von(danach).plus(-(zahl as i32)).tag(danach.day()) - Duration::days(1)
        }
    }
}

/// Der nächste Ablauf, zu dem heute noch gekündigt werden kann: (Kündigung bis, Ablauf, Ablauf danach).
pub fn naechste_kuendigung(v: &Vertrag, heute: Tag) -> Option<(Tag, Tag, Option<Tag>)> {
    let (zahl, einheit) = v.kuendigungsfrist?;
    let mut ablauf = v.laufzeit_bis?;
    let verlaengern = |tag: Tag, monate: i64| -> Tag {
        let danach = tag + Duration::days(1);
        Monat::von(danach).plus(monate as i32).tag(danach.day()) - Duration::days(1)
    };
    for _ in 0..600 {
        let bis = kuendigung_bis(ablauf, zahl, einheit);
        if bis >= heute {
            return Some((
                bis,
                ablauf,
                v.verlaengerung_monate.map(|m| verlaengern(ablauf, m)),
            ));
        }
        ablauf = verlaengern(ablauf, v.verlaengerung_monate?);
    }
    None
}

/// Alle Fristen eines Vertrags, die heute oder später ablaufen, nach Datum.
pub fn fristen(h: &Haushalt, v: &Vertrag, heute: Tag) -> Ergebnis<Vec<Frist>> {
    let mut liste = Vec::new();
    let dokument = v.dokumente.first().copied();
    if v.status == Status::Laeuft
        && let Some((bis, ablauf, danach)) = naechste_kuendigung(v, heute)
    {
        let folge = match danach {
            Some(d) => format!("sonst läuft der Vertrag bis {} weiter", datum::anzeigen(d)),
            None => format!("der Vertrag endet am {}", datum::anzeigen(ablauf)),
        };
        liste.push(Frist {
            vertrag_id: v.id,
            id: None,
            art: FristArt::Kuendigung,
            datum: bis,
            titel: String::new(),
            text: format!(
                "Kündigung zum {} bis {} möglich, {folge}.",
                datum::anzeigen(ablauf),
                datum::anzeigen(bis)
            ),
            fundstelle: v.kuendigung_fundstelle.clone(),
            dokument_id: dokument,
        });
    }
    if v.status == Status::Laeuft {
        for (i, k) in v.konditionen.iter().enumerate() {
            let Some(bis) = k.bindung_bis.filter(|b| *b >= heute) else {
                continue;
            };
            let danach = v.konditionen.get(i + 1);
            let (art, text) = if k.zins == 0 {
                (
                    FristArt::NullProzent,
                    match danach.filter(|d| d.zins > 0) {
                        Some(d) => format!(
                            "Die 0-%-Phase endet am {}. Danach gelten {} Zinsen.",
                            datum::anzeigen(bis),
                            super::tilgung::zins_text(d.zins)
                        ),
                        None => format!(
                            "Die 0-%-Phase endet am {}. Was danach noch offen ist, kostet meist Zinsen.",
                            datum::anzeigen(bis)
                        ),
                    },
                )
            } else {
                (
                    FristArt::Zinsbindung,
                    format!(
                        "Die Zinsbindung ({}) endet am {}. Rechtzeitig Angebote für die Anschlussfinanzierung einholen.",
                        super::tilgung::zins_text(k.zins),
                        datum::anzeigen(bis)
                    ),
                )
            };
            liste.push(Frist {
                vertrag_id: v.id,
                id: None,
                art,
                datum: bis,
                titel: String::new(),
                text,
                fundstelle: k.fundstelle.clone(),
                dokument_id: dokument,
            });
        }
    }
    let mut stmt = h.conn.prepare(
        "SELECT id, art, datum, titel, dokument_id, fundstelle FROM vertrag_frist
         WHERE vertrag_id = ?1 AND datum >= ?2 ORDER BY datum, id",
    )?;
    type Roh = (i64, String, String, String, Option<i64>, String);
    let von_hand: Vec<Roh> = stmt
        .query_map(params![v.id, datum::iso(heute)], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (id, art, tag, titel, dok, fundstelle) in von_hand {
        let (Some(art), Some(tag)) = (FristArt::lesen(&art), datum::lesen(&tag)) else {
            continue;
        };
        let text = if titel.trim().is_empty() {
            format!("{} {}.", art.anzeige(), datum::anzeigen(tag))
        } else {
            format!("{}: bis {}.", titel.trim(), datum::anzeigen(tag))
        };
        liste.push(Frist {
            vertrag_id: v.id,
            id: Some(id),
            art,
            datum: tag,
            titel: titel.trim().to_string(),
            text,
            fundstelle,
            dokument_id: dok.or(dokument),
        });
    }
    liste.sort_by_key(|f| f.datum);
    Ok(liste)
}

/// Eine Frist von Hand, wie sie eingetragen wird.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeueFrist {
    pub vertrag_id: i64,
    pub art: FristArt,
    pub datum: Tag,
    pub titel: String,
    pub dokument_id: Option<i64>,
    pub fundstelle: String,
}

/// Legt eine Frist an (`id` leer) oder ändert sie.
pub fn speichern(h: &Haushalt, id: Option<i64>, f: &NeueFrist, heute: Tag) -> Ergebnis<i64> {
    h.schreibbar()?;
    super::laden(h, f.vertrag_id)?;
    let id = match id {
        Some(id) => {
            let geaendert = h.conn.execute(
                "UPDATE vertrag_frist SET art = ?2, datum = ?3, titel = ?4, dokument_id = ?5, fundstelle = ?6
                 WHERE id = ?1 AND vertrag_id = ?7",
                params![
                    id,
                    f.art.als_text(),
                    datum::iso(f.datum),
                    f.titel.trim(),
                    f.dokument_id,
                    f.fundstelle.trim(),
                    f.vertrag_id
                ],
            )?;
            if geaendert == 0 {
                return Err(Fehler::Ungueltig("Diese Frist gibt es nicht mehr.".into()));
            }
            id
        }
        None => {
            h.conn.execute(
                "INSERT INTO vertrag_frist(vertrag_id, art, datum, titel, dokument_id, fundstelle)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    f.vertrag_id,
                    f.art.als_text(),
                    datum::iso(f.datum),
                    f.titel.trim(),
                    f.dokument_id,
                    f.fundstelle.trim()
                ],
            )?;
            h.conn.last_insert_rowid()
        }
    };
    aufgaben_aktualisieren(h, heute)?;
    Ok(id)
}

pub fn loeschen(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn
        .execute("DELETE FROM vertrag_frist WHERE id = ?1", params![id])?;
    aufgaben_aktualisieren(h, heute)
}

/// Wie viele Tage vor Ablauf eine Frist in „Zu erledigen“ erscheint.
pub fn vorlauf_tage(h: &Haushalt) -> Ergebnis<i64> {
    let standard = einstellungen::definition(EINSTELLUNG_VORLAUF)?
        .standard
        .parse::<i64>()
        .unwrap_or(30);
    Ok(einstellungen::lesen(h, EINSTELLUNG_VORLAUF)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|t| (0..=730).contains(t))
        .unwrap_or(standard))
}

fn aufgaben_schluessel(f: &Frist) -> String {
    format!(
        "{AUFGABE_FRIST}:{}:{}:{}",
        f.vertrag_id,
        f.art.als_text(),
        datum::iso(f.datum)
    )
}

/// Meldet Fristen, die innerhalb des Vorlaufs ablaufen (heute und Stichtag eingeschlossen), und
/// erledigt Aufgaben zu Fristen, die es nicht mehr gibt oder die abgelaufen sind.
/// Eine einmal beantwortete Frist wird nicht erneut gemeldet.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let vorlauf = vorlauf_tage(h)?;
    let mut aktuell = HashSet::new();
    for v in super::alle(h)? {
        for f in fristen(h, &v, heute)? {
            if (f.datum - heute).whole_days() > vorlauf {
                continue;
            }
            let schluessel = aufgaben_schluessel(&f);
            let kuendigung = f.art == FristArt::Kuendigung;
            let mut antworten = vec![Antwort {
                kennung: ANTWORT_OK.into(),
                text: if kuendigung {
                    "Vertrag behalten".into()
                } else {
                    "Ist erledigt".into()
                },
            }];
            if kuendigung {
                antworten.push(Antwort {
                    kennung: ANTWORT_SCHREIBEN.into(),
                    text: "Kündigung entwerfen".into(),
                });
            }
            let mut text = f.text.clone();
            if kuendigung {
                text.push_str(
                    " Den Entwurf einer Kündigung gibt es beim Vertrag im Bereich Verträge.",
                );
            }
            if !f.fundstelle.is_empty() {
                text.push_str(&format!(" Fundstelle: {}.", f.fundstelle));
            }
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &schluessel,
                    art: AUFGABE_FRIST,
                    titel: &format!("{}: {}", f.art.anzeige(), v.name),
                    text: &text,
                    wichtig: false,
                    faellig: Some(f.datum),
                    bezug: Some(Bezug {
                        art: "vertrag".into(),
                        id: v.id,
                    }),
                    antworten,
                },
                false,
            )?;
            aktuell.insert(schluessel);
        }
    }
    for a in aufgaben::offene(h)? {
        if a.art == AUFGABE_FRIST && !aktuell.contains(&a.schluessel) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    Ok(())
}
