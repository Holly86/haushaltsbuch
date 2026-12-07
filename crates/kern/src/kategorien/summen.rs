//! Rechenstelle für Summen je Kategorie und Zeitraum, für Einnahmen und Ausgaben.
//!
//! Grundregeln (eine Wahrheit je Zahl):
//! - Zeitraum `von` bis `bis`, beide Tage eingeschlossen, nach Buchungstag.
//! - Ein aufgeteilter Umsatz zählt nur über seine Teile.
//! - Umbuchungen (Paare und alles in der Kategorie „Umbuchung“) zählen in keiner Summe.
//! - Einnahmen = alle Posten über null, Ausgaben = alle Posten unter null (mit Minus).
//! - Je Kategorie wird netto gerechnet: eine Erstattung im Lebensmittelladen senkt „Lebensmittel“.
//! - Schritt 9 · G: Eine mit einem Kauf verbundene Gutschrift zählt in der Kategorie (und bei der
//!   Person) des Kaufs bzw. seines Teils, im Monat der Gutschrift, und auf der Seite der Ausgaben
//!   (sie senkt sie) – nie als Einnahme. Woher das kommt, sagt `erstattungen::wirkungen`.
//!
//! Die Buchungsliste nutzt dieselbe Auswahl, damit Liste und Summen immer zusammenpassen.

use super::{Kategorie, UMBUCHUNG, Umsatz, normal};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum KategorieFilter {
    #[default]
    Alle,
    /// Nur Posten ohne Kategorie.
    Ohne,
    /// Diese Kategorie samt Unterkategorien.
    Kategorie(i64),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PersonFilter {
    #[default]
    Alle,
    /// Gemeinsame Konten (Besitzer „gemeinsam“) und Teile ohne Person.
    Gemeinsam,
    Person(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub von: Tag,
    pub bis: Tag,
    pub konto_id: Option<i64>,
    pub kategorie: KategorieFilter,
    pub person: PersonFilter,
    /// Sucht in Gegenpartei, Verwendungszweck und Notiz (Groß/klein egal).
    pub text: String,
}

impl Filter {
    /// Nur ein Zeitraum, sonst alles.
    pub fn zeitraum(von: Tag, bis: Tag) -> Filter {
        Filter {
            von,
            bis,
            konto_id: None,
            kategorie: KategorieFilter::Alle,
            person: PersonFilter::Alle,
            text: String::new(),
        }
    }

    /// Derselbe Filter ohne Kategorie (für die Summen je Kategorie).
    pub fn ohne_kategorie_wahl(&self) -> Filter {
        Filter {
            kategorie: KategorieFilter::Alle,
            ..self.clone()
        }
    }

    /// Anhang an Kennzahl-Namen, damit verschiedene Filter verschiedene Namen haben.
    fn zusatz(&self) -> String {
        let mut z = String::new();
        if let Some(k) = self.konto_id {
            z.push_str(&format!("|konto={k}"));
        }
        match self.kategorie {
            KategorieFilter::Alle => {}
            KategorieFilter::Ohne => z.push_str("|kategorie=ohne"),
            KategorieFilter::Kategorie(k) => z.push_str(&format!("|kategorie={k}")),
        }
        match self.person {
            PersonFilter::Alle => {}
            PersonFilter::Gemeinsam => z.push_str("|person=gemeinsam"),
            PersonFilter::Person(p) => z.push_str(&format!("|person={p}")),
        }
        let text = normal(&self.text);
        if !text.is_empty() {
            z.push_str(&format!("|text={text}"));
        }
        z
    }

    fn zeitraum_name(&self) -> String {
        format!("{}:{}", datum::iso(self.von), datum::iso(self.bis))
    }
}

/// Ein Posten: ein ganzer Umsatz oder ein Teil eines aufgeteilten Umsatzes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posten {
    pub umsatz_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub kategorie_id: Option<i64>,
    /// Hauptkategorie (bei Unterkategorien deren Eltern).
    pub haupt_id: Option<i64>,
    /// Name der Person; `None` = gemeinsam.
    pub person: Option<String>,
    pub umbuchung: bool,
    pub vorgemerkt: bool,
    /// Schritt 8 · S: 0 = ganze Buchung, sonst Nummer des Teils einer Aufteilung (1, 2, …) –
    /// für Schlagwörter an Teilen.
    pub teil: usize,
    /// Schritt 9 · G: verbundene Gutschrift – zählt in der Kategorie dieses Kaufs, nicht als Einnahme.
    pub erstattung: Option<ErstattungBezug>,
}

/// Schritt 9 · G: Zu welchem Kauf eine verbundene Gutschrift gehört.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErstattungBezug {
    pub ausgabe_id: i64,
    pub ausgabe_datum: Tag,
    /// Teil des Kaufs, in dem dieser Posten zählt (1, 2, …; 0 = Kauf nicht aufgeteilt) – die
    /// Schlagwörter des Kaufs (und dieses Teils) gelten auch für die Gutschrift.
    pub ausgabe_teil: usize,
}

impl Posten {
    /// Kauf (und Nummer seines Teils), dessen Schlagwörter für diesen Posten mitgelten.
    pub fn kauf(&self) -> Option<(i64, usize)> {
        self.erstattung
            .as_ref()
            .map(|e| (e.ausgabe_id, e.ausgabe_teil))
    }

    /// Zählt der Posten bei den Einnahmen? Posten über null, außer verbundenen Gutschriften.
    pub fn ist_einnahme(&self) -> bool {
        self.betrag > Cent::NULL && self.erstattung.is_none()
    }

    /// Zählt der Posten bei den Ausgaben? Posten unter null und verbundene Gutschriften (sie senken
    /// die Ausgaben).
    pub fn ist_ausgabe(&self) -> bool {
        self.betrag.ist_negativ() || (self.erstattung.is_some() && self.betrag != Cent::NULL)
    }
}

/// Was ein Filter auswählt: die passenden Umsätze (neueste zuerst) und ihre passenden Posten.
pub(crate) struct Auswahl {
    pub umsaetze: Vec<Umsatz>,
    pub posten: Vec<Posten>,
    pub kategorien: Vec<Kategorie>,
}

fn personen(h: &Haushalt) -> Ergebnis<HashMap<i64, String>> {
    let mut stmt = h.conn.prepare("SELECT id, name FROM person")?;
    let karte = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(karte)
}

fn besitzer(h: &Haushalt) -> Ergebnis<HashMap<i64, String>> {
    let mut stmt = h.conn.prepare("SELECT id, besitzer FROM konto")?;
    let karte = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(karte)
}

pub(crate) fn auswaehlen(h: &Haushalt, f: &Filter) -> Ergebnis<Auswahl> {
    let kategorien = super::alle(h)?;
    let eltern: HashMap<i64, Option<i64>> =
        kategorien.iter().map(|k| (k.id, k.eltern_id)).collect();
    let umbuchung_ids: HashSet<i64> = kategorien
        .iter()
        .filter(|k| {
            k.kennung.as_deref() == Some(UMBUCHUNG)
                || k.eltern_id.is_some_and(|e| {
                    kategorien
                        .iter()
                        .any(|x| x.id == e && x.kennung.as_deref() == Some(UMBUCHUNG))
                })
        })
        .map(|k| k.id)
        .collect();
    let gewaehlte_kategorien: Option<HashSet<i64>> = match f.kategorie {
        KategorieFilter::Kategorie(k) => {
            Some(super::mit_unterkategorien(h, k)?.into_iter().collect())
        }
        _ => None,
    };
    let personen = personen(h)?;
    let besitzer = besitzer(h)?;
    let person_name = |p: &PersonFilter| match p {
        PersonFilter::Person(id) => personen.get(id).map(|n| n.to_lowercase()),
        _ => None,
    };
    let gesuchte_person = person_name(&f.person);
    let personen_namen: HashSet<String> = personen.values().map(|n| n.to_lowercase()).collect();

    let mut bedingung = String::from("u.datum BETWEEN ?1 AND ?2");
    let mut werte: Vec<rusqlite::types::Value> =
        vec![datum::iso(f.von).into(), datum::iso(f.bis).into()];
    if let Some(k) = f.konto_id {
        bedingung.push_str(" AND u.konto_id = ?3");
        werte.push(k.into());
    }
    let mut kandidaten = super::umsaetze(h, &bedingung, &werte)?;
    let text = normal(&f.text);
    if !text.is_empty() {
        kandidaten.retain(|u| {
            normal(&format!("{} {} {}", u.gegenpartei, u.zweck, u.notiz)).contains(&text)
        });
    }
    let alle_teile = teile_je_umsatz(h, &kandidaten)?;
    // Schritt 9 · G: verbundene Gutschriften zählen wie ihr Kauf.
    let wirkungen = super::erstattungen::wirkungen(h)?;

    let mut umsaetze = Vec::new();
    let mut posten = Vec::new();
    for u in kandidaten {
        let konto_person = besitzer
            .get(&u.konto_id)
            .map(|b| b.to_lowercase())
            .filter(|b| personen_namen.contains(b));
        let wirkung = wirkungen.get(&u.id).filter(|_| !u.aufgeteilt);
        // (Betrag, Kategorie, Person, Teil des Kaufs bei einer verbundenen Gutschrift)
        let roh: Vec<(Cent, Option<i64>, Option<String>, usize)> = match alle_teile.get(&u.id) {
            _ if wirkung.is_some() => {
                let w = wirkung.expect("geprüft");
                // Ein Anteil je Teil des Kaufs (meist genau einer mit dem ganzen Betrag).
                w.anteile
                    .iter()
                    .map(|a| {
                        let person = a
                            .teil_person_id
                            .and_then(|p| personen.get(&p))
                            .map(|n| n.to_lowercase())
                            .or_else(|| {
                                besitzer
                                    .get(&w.ausgabe_konto_id)
                                    .map(|b| b.to_lowercase())
                                    .filter(|b| personen_namen.contains(b))
                            });
                        (a.betrag, a.kategorie_id, person, a.teil_nr)
                    })
                    .collect()
            }
            Some(teile) => teile
                .iter()
                .map(|t| {
                    let person = t
                        .person_id
                        .and_then(|p| personen.get(&p))
                        .map(|n| n.to_lowercase())
                        .or_else(|| konto_person.clone());
                    (t.betrag, t.kategorie_id, person, 0)
                })
                .collect(),
            None => vec![(u.betrag, u.kategorie_id, konto_person.clone(), 0)],
        };
        let mut passend = Vec::new();
        let aufgeteilt = alle_teile.contains_key(&u.id);
        for (nr, (betrag, kategorie_id, person, kauf_teil)) in roh.into_iter().enumerate() {
            let umbuchung = u.gegenbuchung_id.is_some()
                || kategorie_id.is_some_and(|k| umbuchung_ids.contains(&k));
            let kategorie_passt = match &f.kategorie {
                KategorieFilter::Alle => true,
                KategorieFilter::Ohne => kategorie_id.is_none() && !umbuchung,
                KategorieFilter::Kategorie(_) => kategorie_id.is_some_and(|k| {
                    gewaehlte_kategorien
                        .as_ref()
                        .is_some_and(|g| g.contains(&k))
                }),
            };
            let person_passt = match &f.person {
                PersonFilter::Alle => true,
                PersonFilter::Gemeinsam => person.is_none(),
                PersonFilter::Person(_) => person.is_some() && person == gesuchte_person,
            };
            if kategorie_passt && person_passt {
                passend.push(Posten {
                    umsatz_id: u.id,
                    datum: u.datum,
                    betrag,
                    kategorie_id,
                    haupt_id: kategorie_id.map(|k| eltern.get(&k).copied().flatten().unwrap_or(k)),
                    person,
                    umbuchung,
                    vorgemerkt: u.stufe == "vorgemerkt",
                    teil: if aufgeteilt { nr + 1 } else { 0 },
                    erstattung: wirkung.map(|w| ErstattungBezug {
                        ausgabe_id: w.ausgabe_id,
                        ausgabe_datum: w.ausgabe_datum,
                        ausgabe_teil: kauf_teil,
                    }),
                });
            }
        }
        if !passend.is_empty() {
            posten.extend(passend);
            umsaetze.push(u);
        }
    }
    umsaetze.sort_by(|a, b| b.datum.cmp(&a.datum).then(b.id.cmp(&a.id)));
    Ok(Auswahl {
        umsaetze,
        posten,
        kategorien,
    })
}

fn teile_je_umsatz(
    h: &Haushalt,
    umsaetze: &[Umsatz],
) -> Ergebnis<HashMap<i64, Vec<super::aufteilen::Teil>>> {
    let mut karte = HashMap::new();
    for u in umsaetze.iter().filter(|u| u.aufgeteilt) {
        karte.insert(u.id, super::aufteilen::teile(h, u.id)?);
    }
    Ok(karte)
}

fn zeile(text: impl Into<String>, betrag: Cent) -> RechenZeile {
    RechenZeile {
        text: text.into(),
        betrag: betrag.into(),
    }
}

fn kategorie_name(kategorien: &[Kategorie], id: Option<i64>) -> String {
    id.and_then(|i| kategorien.iter().find(|k| k.id == i))
        .map(|k| k.pfad.clone())
        .unwrap_or_else(|| "ohne Kategorie".into())
}

fn reihenfolge(kategorien: &[Kategorie], id: Option<i64>) -> usize {
    id.and_then(|i| kategorien.iter().position(|k| k.id == i))
        .unwrap_or(usize::MAX)
}

/// Schritt 9 · G: Rechenweg-Zeilen „davon erstattet: … (Gutschrift vom …)“ – schon enthalten.
/// Mehr als fünf Gutschriften werden zusammengefasst.
pub(crate) fn erstattet_zeilen(posten: &[&Posten]) -> Vec<RechenZeile> {
    // Je Gutschrift eine Zeile – auch wenn sie sich auf mehrere Teile eines Kaufs verteilt.
    let mut gutschriften: Vec<(Tag, i64, Tag, Cent)> = Vec::new();
    for p in posten {
        let Some(e) = &p.erstattung else { continue };
        match gutschriften.iter_mut().find(|g| g.1 == p.umsatz_id) {
            Some(g) => g.3 += p.betrag,
            None => gutschriften.push((p.datum, p.umsatz_id, e.ausgabe_datum, p.betrag)),
        }
    }
    gutschriften.sort_by_key(|g| (g.0, g.1));
    if gutschriften.len() > 5 {
        return vec![zeile(
            format!(
                "davon erstattet: {} Gutschriften zu Käufen (schon enthalten)",
                gutschriften.len()
            ),
            gutschriften.iter().map(|g| g.3).sum(),
        )];
    }
    gutschriften
        .into_iter()
        .map(|(tag, _, kauf, betrag)| {
            zeile(
                format!(
                    "davon erstattet: Gutschrift vom {} zum Kauf vom {} (schon enthalten)",
                    datum::anzeigen(tag),
                    datum::anzeigen(kauf)
                ),
                betrag,
            )
        })
        .collect()
}

/// Einnahmen oder Ausgaben einer Auswahl mit Rechenweg je Hauptkategorie.
fn richtungssumme(a: &Auswahl, f: &Filter, einnahmen: bool) -> Kennzahl {
    let passt = |p: &&Posten| {
        if einnahmen {
            p.ist_einnahme()
        } else {
            p.ist_ausgabe()
        }
    };
    let gezaehlt: Vec<&Posten> = a
        .posten
        .iter()
        .filter(|p| !p.umbuchung)
        .filter(passt)
        .collect();
    let mut je_haupt: Vec<(Option<i64>, Cent)> = Vec::new();
    for p in &gezaehlt {
        match je_haupt.iter_mut().find(|(k, _)| *k == p.haupt_id) {
            Some((_, s)) => *s += p.betrag,
            None => je_haupt.push((p.haupt_id, p.betrag)),
        }
    }
    je_haupt.sort_by_key(|(k, _)| reihenfolge(&a.kategorien, *k));
    let summe: Cent = gezaehlt.iter().map(|p| p.betrag).sum();
    let anzahl: HashSet<i64> = gezaehlt.iter().map(|p| p.umsatz_id).collect();
    let mut rechenweg: Vec<RechenZeile> = je_haupt
        .into_iter()
        .map(|(k, s)| zeile(kategorie_name(&a.kategorien, k), s))
        .collect();
    let vorgemerkt: Cent = gezaehlt
        .iter()
        .filter(|p| p.vorgemerkt)
        .map(|p| p.betrag)
        .sum();
    if vorgemerkt != Cent::NULL {
        rechenweg.push(zeile("davon vorgemerkt (schon enthalten)", vorgemerkt));
    }
    rechenweg.extend(erstattet_zeilen(&gezaehlt));
    let umbuchungen: Vec<&Posten> = a
        .posten
        .iter()
        .filter(|p| p.umbuchung)
        .filter(passt)
        .collect();
    if !umbuchungen.is_empty() {
        rechenweg.push(zeile(
            format!("nicht mitgezählt: {} Umbuchungen", umbuchungen.len()),
            umbuchungen.iter().map(|p| p.betrag).sum(),
        ));
    }
    let titel = if einnahmen { "Einnahmen" } else { "Ausgaben" };
    Kennzahl {
        untertitel: None,
        schluessel: format!(
            "{}:{}{}",
            if einnahmen { "einnahmen" } else { "ausgaben" },
            f.zeitraum_name(),
            f.zusatz()
        ),
        titel: format!(
            "{titel} vom {} bis {} · {} Buchungen",
            datum::anzeigen(f.von),
            datum::anzeigen(f.bis),
            anzahl.len()
        ),
        betrag: summe.into(),
        rechenweg,
    }
}

pub(crate) fn einnahmen_ausgaben_aus(a: &Auswahl, f: &Filter) -> (Kennzahl, Kennzahl) {
    (richtungssumme(a, f, true), richtungssumme(a, f, false))
}

/// Einnahmen und Ausgaben im Zeitraum (ohne Umbuchungen), je mit Rechenweg.
pub fn einnahmen_ausgaben(h: &Haushalt, f: &Filter) -> Ergebnis<(Kennzahl, Kennzahl)> {
    let a = auswaehlen(h, f)?;
    Ok(einnahmen_ausgaben_aus(&a, f))
}

/// Summe einer Hauptkategorie (oder „ohne Kategorie“) mit Angaben für die Oberfläche.
#[derive(Clone, Debug, PartialEq)]
pub struct KategorieSumme {
    /// `None` = ohne Kategorie.
    pub kategorie_id: Option<i64>,
    pub richtung: String,
    pub anzahl: usize,
    pub kennzahl: Kennzahl,
}

pub(crate) fn je_kategorie_aus(a: &Auswahl, f: &Filter) -> Vec<KategorieSumme> {
    let gezaehlt: Vec<&Posten> = a.posten.iter().filter(|p| !p.umbuchung).collect();
    let mut haupt: Vec<Option<i64>> = Vec::new();
    for p in &gezaehlt {
        if !haupt.contains(&p.haupt_id) {
            haupt.push(p.haupt_id);
        }
    }
    haupt.sort_by_key(|k| reihenfolge(&a.kategorien, *k));
    haupt
        .into_iter()
        .map(|hk| {
            let eigene: Vec<&&Posten> = gezaehlt.iter().filter(|p| p.haupt_id == hk).collect();
            let summe: Cent = eigene.iter().map(|p| p.betrag).sum();
            let mut je_kat: Vec<(Option<i64>, Cent)> = Vec::new();
            for p in &eigene {
                match je_kat.iter_mut().find(|(k, _)| *k == p.kategorie_id) {
                    Some((_, s)) => *s += p.betrag,
                    None => je_kat.push((p.kategorie_id, p.betrag)),
                }
            }
            je_kat.sort_by_key(|(k, _)| reihenfolge(&a.kategorien, *k));
            let mut rechenweg: Vec<RechenZeile> = je_kat
                .into_iter()
                .map(|(k, s)| {
                    let text = if k == hk && k.is_some() {
                        format!("{} (ohne Unterkategorie)", kategorie_name(&a.kategorien, k))
                    } else {
                        kategorie_name(&a.kategorien, k)
                    };
                    zeile(text, s)
                })
                .collect();
            let vorgemerkt: Cent = eigene
                .iter()
                .filter(|p| p.vorgemerkt)
                .map(|p| p.betrag)
                .sum();
            if vorgemerkt != Cent::NULL {
                rechenweg.push(zeile("davon vorgemerkt (schon enthalten)", vorgemerkt));
            }
            let eigene_posten: Vec<&Posten> = eigene.iter().map(|p| **p).collect();
            rechenweg.extend(erstattet_zeilen(&eigene_posten));
            let kategorie = hk.and_then(|i| a.kategorien.iter().find(|k| k.id == i));
            let name_im_schluessel = match kategorie {
                Some(k) => k.kennung.clone().unwrap_or_else(|| k.id.to_string()),
                None => "ohne".into(),
            };
            let anzahl: HashSet<i64> = eigene.iter().map(|p| p.umsatz_id).collect();
            KategorieSumme {
                kategorie_id: hk,
                richtung: kategorie
                    .map(|k| k.richtung.clone())
                    .unwrap_or_else(|| "ausgabe".into()),
                anzahl: anzahl.len(),
                kennzahl: Kennzahl {
                    untertitel: None,
                    schluessel: format!(
                        "kategorie:{name_im_schluessel}:{}{}",
                        f.zeitraum_name(),
                        f.zusatz()
                    ),
                    titel: kategorie_name(&a.kategorien, hk),
                    betrag: BetragAnzeige::from(summe),
                    rechenweg,
                },
            }
        })
        .collect()
}

/// Summen je Hauptkategorie im Zeitraum (ohne Umbuchungen), Einnahme-Kategorien zuerst.
/// Posten ohne Kategorie erscheinen als eigene Summe „ohne Kategorie“.
pub fn je_kategorie(h: &Haushalt, f: &Filter) -> Ergebnis<Vec<KategorieSumme>> {
    let a = auswaehlen(h, f)?;
    Ok(je_kategorie_aus(&a, f))
}

/// Kurzform für andere Programmteile (z. B. Monatsplan): nur die Kennzahlen.
pub fn summen(h: &Haushalt, f: &Filter) -> Ergebnis<Vec<Kennzahl>> {
    Ok(je_kategorie(h, f)?
        .into_iter()
        .map(|s| s.kennzahl)
        .collect())
}
