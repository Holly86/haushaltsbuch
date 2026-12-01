//! Anlagenverzeichnis: lineare Abschreibung, monatsgenau.
//!
//! So wird gerechnet (nur hier):
//! - Die Anschaffungskosten verteilen sich gleichmäßig auf Nutzungsjahre × 12 Monate. Der Monat
//!   der Anschaffung zählt voll.
//! - Abgeschrieben bis zum Ende eines Monats = Kosten × abgelaufene Monate ÷ alle Monate, auf ganze
//!   Cent abgerundet; die Abschreibung eines Jahres ist der Unterschied zweier solcher Stände.
//!   So ergibt die Summe aller Jahre genau die Kosten.
//! - Geht die Anlage ab (Verkauf, Verlust), endet die Abschreibung mit dem Monat davor; der
//!   Restbuchwert ist im Jahr des Abgangs Betriebsausgabe.
//! - Geringwertige Wirtschaftsgüter (bis zur eingestellten Grenze) werden im Jahr der
//!   Anschaffung ganz abgezogen.

use super::journal::betrag_lesen;
use super::{Betrieb, schluessel, tag_lesen, tag_optional, ungueltig};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anlage {
    pub id: i64,
    pub betrieb_id: i64,
    pub name: String,
    pub angeschafft: Tag,
    pub kosten: Cent,
    pub nutzungsjahre: u8,
    pub sofort: bool,
    pub abgang: Option<Tag>,
    pub dokument_id: Option<i64>,
    pub notiz: String,
}

/// Was eine Anlage in einem Wirtschaftsjahr vom Gewinn abzieht.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abzug {
    pub afa: Cent,
    pub restbuchwert: Cent,
}

impl Anlage {
    fn monate(&self) -> i64 {
        self.nutzungsjahre as i64 * 12
    }

    /// Letzter Monat, in dem abgeschrieben wird, wenn die Anlage abgegangen ist.
    fn letzter_monat(&self) -> Option<Monat> {
        self.abgang.map(|t| Monat::von(t).plus(-1))
    }

    /// Bis zum Ende dieses Monats abgeschrieben.
    pub fn abgeschrieben_bis(&self, monat: Monat) -> Cent {
        let erster = Monat::von(self.angeschafft);
        if self.sofort {
            return if monat >= erster {
                self.kosten
            } else {
                Cent::NULL
            };
        }
        let monat = match self.letzter_monat() {
            Some(letzter) if letzter < monat => letzter,
            _ => monat,
        };
        let abgelaufen = (monat.abstand(erster) as i64 + 1).clamp(0, self.monate());
        Cent::new(self.kosten.als_cent() * abgelaufen / self.monate())
    }

    /// Abschreibung und Restbuchwert im Wirtschaftsjahr.
    pub fn abzug_im_jahr(&self, b: &Betrieb, jahr: i32) -> Abzug {
        let start = b.wj_start(jahr);
        let ende = start.plus(11);
        let afa = self.abgeschrieben_bis(ende) - self.abgeschrieben_bis(start.plus(-1));
        let restbuchwert = match self.abgang {
            Some(tag) if !self.sofort && Monat::von(tag) >= start && Monat::von(tag) <= ende => {
                self.kosten - self.abgeschrieben_bis(ende)
            }
            _ => Cent::NULL,
        };
        Abzug { afa, restbuchwert }
    }

    /// Buchwert am Ende des Wirtschaftsjahrs. Nach einem Abgang 0.
    pub fn buchwert_ende(&self, b: &Betrieb, jahr: i32) -> Cent {
        let ende = b.wj_start(jahr).plus(11);
        if self.abgang.is_some_and(|t| Monat::von(t) <= ende) {
            return Cent::NULL;
        }
        self.kosten - self.abgeschrieben_bis(ende)
    }

    /// Im Verzeichnis dieses Jahres: angeschafft bis zu seinem Ende und nicht schon vorher abgegangen.
    pub fn gehoert_ins_jahr(&self, b: &Betrieb, jahr: i32) -> bool {
        let (von, bis) = b.wj_grenzen(jahr);
        self.angeschafft <= bis && self.abgang.is_none_or(|t| t >= von)
    }

    pub fn afa_kennzahl(&self, b: &Betrieb, jahr: i32) -> Kennzahl {
        let start = b.wj_start(jahr);
        let abzug = self.abzug_im_jahr(b, jahr);
        let vorher = self.abgeschrieben_bis(start.plus(-1));
        let rechenweg = if self.sofort {
            vec![RechenZeile {
                text: "Geringwertiges Wirtschaftsgut: im Jahr der Anschaffung ganz abgezogen"
                    .into(),
                betrag: abzug.afa.into(),
            }]
        } else {
            vec![
                RechenZeile {
                    text: format!("Anschaffungskosten, verteilt auf {} Monate", self.monate()),
                    betrag: self.kosten.into(),
                },
                RechenZeile {
                    text: format!("Abgeschrieben bis Ende {}", start.plus(11).titel()),
                    betrag: self.abgeschrieben_bis(start.plus(11)).into(),
                },
                RechenZeile {
                    text: format!("Abgeschrieben bis Ende {}", start.plus(-1).titel()),
                    betrag: (-vorher).into(),
                },
            ]
        };
        Kennzahl {
            schluessel: schluessel::afa(self.id, jahr),
            titel: format!("Abschreibung {}", b.wj_text(jahr)),
            betrag: abzug.afa.into(),
            rechenweg,
            untertitel: None,
        }
    }

    pub fn buchwert_kennzahl(&self, b: &Betrieb, jahr: i32) -> Kennzahl {
        let ende = b.wj_start(jahr).plus(11);
        let wert = self.buchwert_ende(b, jahr);
        let mut rechenweg = vec![
            RechenZeile {
                text: format!(
                    "Anschaffungskosten am {}",
                    datum::anzeigen(self.angeschafft)
                ),
                betrag: self.kosten.into(),
            },
            RechenZeile {
                text: format!("Abgeschrieben bis Ende {}", ende.titel()),
                betrag: (-self.abgeschrieben_bis(ende)).into(),
            },
        ];
        if let Some(tag) = self.abgang.filter(|t| Monat::von(*t) <= ende) {
            rechenweg.push(RechenZeile {
                text: format!(
                    "Abgang am {}: Restbuchwert ausgebucht",
                    datum::anzeigen(tag)
                ),
                betrag: (-(self.kosten - self.abgeschrieben_bis(ende))).into(),
            });
        }
        Kennzahl {
            schluessel: schluessel::buchwert(self.id, jahr),
            titel: format!("Buchwert Ende {}", ende.titel()),
            betrag: wert.into(),
            rechenweg,
            untertitel: None,
        }
    }
}

/// Eingabe aus der Oberfläche.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnlageEingabe {
    #[serde(default)]
    pub id: Option<i64>,
    pub betrieb_id: i64,
    pub name: String,
    pub angeschafft: String,
    pub kosten: String,
    #[serde(default)]
    pub nutzungsjahre: u8,
    /// Leer = das Programm entscheidet nach der Grenze für geringwertige Wirtschaftsgüter.
    #[serde(default)]
    pub sofort: Option<bool>,
    #[serde(default)]
    pub abgang: String,
    #[serde(default)]
    pub dokument_id: Option<i64>,
    #[serde(default)]
    pub notiz: String,
}

pub fn alle(h: &Haushalt, betrieb_id: i64) -> Ergebnis<Vec<Anlage>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, betrieb_id, name, angeschafft, kosten_cent, nutzungsjahre, sofort, abgang, dokument_id, notiz
         FROM betrieb_anlage WHERE betrieb_id = ?1 ORDER BY angeschafft, id",
    )?;
    let liste = stmt
        .query_map(params![betrieb_id], |r| {
            Ok(Anlage {
                id: r.get(0)?,
                betrieb_id: r.get(1)?,
                name: r.get(2)?,
                angeschafft: datum::lesen(&r.get::<_, String>(3)?).unwrap_or(Tag::MIN),
                kosten: Cent::new(r.get(4)?),
                nutzungsjahre: r.get(5)?,
                sofort: r.get(6)?,
                abgang: r
                    .get::<_, Option<String>>(7)?
                    .as_deref()
                    .and_then(datum::lesen),
                dokument_id: r.get(8)?,
                notiz: r.get(9)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

pub fn laden(h: &Haushalt, id: i64) -> Ergebnis<Anlage> {
    let betrieb: Option<i64> = h
        .conn
        .query_row(
            "SELECT betrieb_id FROM betrieb_anlage WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .ok();
    betrieb
        .map(|b| alle(h, b))
        .transpose()?
        .and_then(|l| l.into_iter().find(|a| a.id == id))
        .ok_or_else(|| Fehler::Ungueltig("Diese Anlage gibt es nicht mehr.".into()))
}

/// Grenze für geringwertige Wirtschaftsgüter (ohne Umsatzsteuer).
pub fn gwg_grenze(h: &Haushalt) -> Ergebnis<Cent> {
    Ok(Cent::new(super::zahl_einstellung(
        h,
        "betrieb.gwg_grenze_cent",
    )?))
}

/// Legt eine Anlage an oder ändert sie. Antwort: ihre Kennung.
pub fn speichern(h: &Haushalt, e: &AnlageEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let b = super::laden(h, e.betrieb_id)?;
    let name = e.name.trim();
    if name.is_empty() {
        return ungueltig("Die Anlage braucht einen Namen.");
    }
    let angeschafft = tag_lesen(&e.angeschafft, "das Kaufdatum")?;
    let kosten = betrag_lesen(&e.kosten, "die Anschaffungskosten")?;
    let abgang = tag_optional(&e.abgang, "den Tag des Abgangs")?;
    if abgang.is_some_and(|t| t < angeschafft) {
        return ungueltig("Der Abgang kann nicht vor dem Kauf liegen.");
    }
    let grenze = gwg_grenze(h)?;
    let sofort = e.sofort.unwrap_or(kosten <= grenze);
    if sofort && kosten > grenze {
        return ungueltig(format!(
            "Sofort abziehen geht nur bis {} (ohne Umsatzsteuer). Darüber wird über die Nutzungsdauer abgeschrieben.",
            grenze.anzeigen()
        ));
    }
    let jahre = if sofort {
        e.nutzungsjahre.max(1)
    } else {
        e.nutzungsjahre
    };
    if !(1..=50).contains(&jahre) {
        return ungueltig("Bitte die Nutzungsdauer in Jahren angeben (1 bis 50).");
    }
    let id = match e.id {
        Some(id) => {
            laden(h, id)?;
            h.conn.execute(
                "UPDATE betrieb_anlage SET name = ?2, angeschafft = ?3, kosten_cent = ?4, nutzungsjahre = ?5,
                        sofort = ?6, abgang = ?7, dokument_id = ?8, notiz = ?9 WHERE id = ?1",
                params![
                    id,
                    name,
                    datum::iso(angeschafft),
                    kosten.als_cent(),
                    jahre,
                    sofort,
                    abgang.map(datum::iso),
                    e.dokument_id,
                    e.notiz.trim()
                ],
            )?;
            id
        }
        None => {
            h.conn.execute(
                "INSERT INTO betrieb_anlage(betrieb_id, name, angeschafft, kosten_cent, nutzungsjahre, sofort,
                                            abgang, dokument_id, notiz)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    b.id,
                    name,
                    datum::iso(angeschafft),
                    kosten.als_cent(),
                    jahre,
                    sofort,
                    abgang.map(datum::iso),
                    e.dokument_id,
                    e.notiz.trim()
                ],
            )?;
            h.conn.last_insert_rowid()
        }
    };
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!("{}: Anlage „{name}“ gespeichert", b.name),
    )?;
    Ok(id)
}

pub fn entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let a = laden(h, id)?;
    h.conn
        .execute("DELETE FROM betrieb_anlage WHERE id = ?1", params![id])?;
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!("Anlage „{}“ entfernt", a.name),
    )
}
