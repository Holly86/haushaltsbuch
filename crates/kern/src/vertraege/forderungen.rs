//! Offene Erstattungen und Forderungen: Jemand schuldet dem Haushalt Geld.
//!
//! Eingänge werden der Forderung zugeordnet und senken den offenen Rest. Der Umsatz ist dabei
//! der Schlüssel: Derselbe Eingang reduziert nie zweimal – auch nicht, wenn er noch einmal
//! eingelesen wird (Abnahmefall 11).

use super::schluessel;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeueForderung {
    pub name: String,
    /// Wer zahlen soll. Daran (oder am Erkennungstext) wird der Eingang erkannt.
    pub gegenpartei: String,
    pub betrag: Cent,
    /// Konto, auf dem das Geld erwartet wird. Leer = jedes Konto.
    pub konto_id: Option<i64>,
    pub vertrag_id: Option<i64>,
    pub entstanden: Tag,
    pub faellig: Option<Tag>,
    pub suchtext: String,
    pub notiz: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Offen,
    Erledigt,
    /// Der Haushalt rechnet nicht mehr mit dem Geld.
    Aufgegeben,
}

impl Status {
    pub fn als_text(self) -> &'static str {
        match self {
            Status::Offen => "offen",
            Status::Erledigt => "erledigt",
            Status::Aufgegeben => "aufgegeben",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eingang {
    pub umsatz_id: i64,
    pub datum: Tag,
    /// Betrag der Buchung.
    pub betrag: Cent,
    /// Davon auf die Forderung angerechnet (höchstens der damals offene Rest).
    pub angerechnet: Cent,
    pub gegenpartei: String,
    pub zweck: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forderung {
    pub id: i64,
    pub angaben: NeueForderung,
    pub status: Status,
    pub eingaenge: Vec<Eingang>,
}

impl Forderung {
    pub fn eingegangen(&self) -> Cent {
        self.eingaenge.iter().map(|e| e.angerechnet).sum()
    }

    /// **Offener Rest**: Anspruch minus angerechnete Eingänge. Die eine Rechenstelle dafür.
    pub fn offen(&self) -> Cent {
        self.angaben.betrag - self.eingegangen()
    }

    pub fn offen_kennzahl(&self) -> Kennzahl {
        let mut rechenweg = vec![RechenZeile {
            text: format!("Anspruch vom {}", datum::anzeigen(self.angaben.entstanden)),
            betrag: self.angaben.betrag.into(),
        }];
        for e in &self.eingaenge {
            rechenweg.push(RechenZeile {
                text: format!("Eingang am {}", datum::anzeigen(e.datum)),
                betrag: (-e.angerechnet).into(),
            });
        }
        Kennzahl {
            schluessel: schluessel::forderung_offen(self.id),
            titel: format!("Noch offen: {}", self.angaben.name),
            betrag: self.offen().into(),
            rechenweg,
            untertitel: None,
        }
    }
}

fn pruefen(h: &Haushalt, f: &NeueForderung) -> Ergebnis<()> {
    if f.name.trim().is_empty() {
        return Err(Fehler::Ungueltig(
            "Die Erstattung braucht einen Namen.".into(),
        ));
    }
    if f.betrag <= Cent::NULL {
        return Err(Fehler::Ungueltig(
            "Bitte den erwarteten Betrag eingeben (größer als 0).".into(),
        ));
    }
    if let Some(konto) = f.konto_id {
        let da: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM konto WHERE id = ?1)",
            params![konto],
            |r| r.get(0),
        )?;
        if !da {
            return Err(Fehler::Ungueltig("Dieses Konto gibt es nicht.".into()));
        }
    }
    Ok(())
}

/// Legt eine Forderung an. Schon gebuchte passende Eingänge (ab dem Tag des Anspruchs) zählen gleich.
pub fn anlegen(h: &Haushalt, f: &NeueForderung) -> Ergebnis<i64> {
    h.schreibbar()?;
    pruefen(h, f)?;
    let schritt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO forderung(name, gegenpartei, betrag_cent, konto_id, vertrag_id, entstanden, faellig, suchtext, notiz)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            f.name.trim(),
            f.gegenpartei.trim(),
            f.betrag.als_cent(),
            f.konto_id,
            f.vertrag_id,
            datum::iso(f.entstanden),
            f.faellig.map(datum::iso),
            f.suchtext.trim(),
            f.notiz.trim()
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    h.protokollieren(
        Quelle::Hand,
        "forderung",
        &format!(
            "Erstattung „{}“ über {} angelegt",
            f.name.trim(),
            f.betrag.anzeigen()
        ),
    )?;
    eingaenge_zuordnen(h, None)?;
    schritt.commit()?;
    Ok(id)
}

/// Ändert die Angaben. Schon angerechnete Eingänge bleiben.
pub fn aendern(h: &Haushalt, id: i64, f: &NeueForderung) -> Ergebnis<()> {
    h.schreibbar()?;
    pruefen(h, f)?;
    let alt = laden(h, id)?;
    if f.betrag < alt.eingegangen() {
        return Err(Fehler::Ungueltig(format!(
            "Es sind schon {} eingegangen – der Anspruch kann nicht kleiner sein.",
            alt.eingegangen().anzeigen()
        )));
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "UPDATE forderung SET name = ?2, gegenpartei = ?3, betrag_cent = ?4, konto_id = ?5, vertrag_id = ?6,
                entstanden = ?7, faellig = ?8, suchtext = ?9, notiz = ?10
         WHERE id = ?1",
        params![
            id,
            f.name.trim(),
            f.gegenpartei.trim(),
            f.betrag.als_cent(),
            f.konto_id,
            f.vertrag_id,
            datum::iso(f.entstanden),
            f.faellig.map(datum::iso),
            f.suchtext.trim(),
            f.notiz.trim()
        ],
    )?;
    status_nachziehen(h, id)?;
    eingaenge_zuordnen(h, None)?;
    schritt.commit()
}

pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let f = laden(h, id)?;
    h.conn.execute(
        "DELETE FROM forderung_eingang WHERE forderung_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM forderung WHERE id = ?1", params![id])?;
    h.protokollieren(
        Quelle::Hand,
        "forderung",
        &format!("Erstattung „{}“ gelöscht", f.angaben.name),
    )
}

/// „Kommt nicht mehr“ bzw. wieder öffnen.
pub fn aufgeben(h: &Haushalt, id: i64, aufgegeben: bool) -> Ergebnis<()> {
    h.schreibbar()?;
    let f = laden(h, id)?;
    h.conn.execute(
        "UPDATE forderung SET status = ?2 WHERE id = ?1",
        params![
            id,
            if aufgegeben {
                Status::Aufgegeben.als_text()
            } else {
                Status::Offen.als_text()
            }
        ],
    )?;
    status_nachziehen(h, id)?;
    h.protokollieren(
        Quelle::Hand,
        "forderung",
        &format!(
            "Erstattung „{}“ {}",
            f.angaben.name,
            if aufgegeben {
                "aufgegeben"
            } else {
                "wieder offen"
            }
        ),
    )
}

pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Forderung>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, name, gegenpartei, betrag_cent, konto_id, vertrag_id, entstanden, faellig, suchtext,
                notiz, status
         FROM forderung ORDER BY entstanden, id",
    )?;
    let mut liste: Vec<Forderung> = stmt
        .query_map([], |r| {
            let status: String = r.get(10)?;
            Ok(Forderung {
                id: r.get(0)?,
                angaben: NeueForderung {
                    name: r.get(1)?,
                    gegenpartei: r.get(2)?,
                    betrag: Cent::new(r.get(3)?),
                    konto_id: r.get(4)?,
                    vertrag_id: r.get(5)?,
                    entstanden: datum::lesen(&r.get::<_, String>(6)?).unwrap_or(Tag::MIN),
                    faellig: r
                        .get::<_, Option<String>>(7)?
                        .as_deref()
                        .and_then(datum::lesen),
                    suchtext: r.get(8)?,
                    notiz: r.get(9)?,
                },
                status: match status.as_str() {
                    "erledigt" => Status::Erledigt,
                    "aufgegeben" => Status::Aufgegeben,
                    _ => Status::Offen,
                },
                eingaenge: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut stmt = h.conn.prepare(
        "SELECT e.forderung_id, u.id, u.datum, u.betrag_cent, e.betrag_cent, u.gegenpartei, u.verwendungszweck
         FROM forderung_eingang e JOIN umsatz u ON u.id = e.umsatz_id
         WHERE e.forderung_id IS NOT NULL ORDER BY u.datum, u.id",
    )?;
    let eingaenge: Vec<(i64, Eingang)> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                Eingang {
                    umsatz_id: r.get(1)?,
                    datum: datum::lesen(&r.get::<_, String>(2)?).unwrap_or(Tag::MIN),
                    betrag: Cent::new(r.get(3)?),
                    angerechnet: Cent::new(r.get(4)?),
                    gegenpartei: r.get(5)?,
                    zweck: r.get(6)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (forderung, eingang) in eingaenge {
        if let Some(f) = liste.iter_mut().find(|f| f.id == forderung) {
            f.eingaenge.push(eingang);
        }
    }
    Ok(liste)
}

pub fn laden(h: &Haushalt, id: i64) -> Ergebnis<Forderung> {
    alle(h)?
        .into_iter()
        .find(|f| f.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diese Erstattung gibt es nicht mehr.".into()))
}

/// Offen ↔ erledigt nach dem Rest; „aufgegeben“ bleibt, bis es jemand zurücknimmt.
fn status_nachziehen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    let f = laden(h, id)?;
    let neu = match (f.status, f.offen() <= Cent::NULL) {
        (Status::Aufgegeben, _) => return Ok(()),
        (_, true) => Status::Erledigt,
        (_, false) => Status::Offen,
    };
    if neu != f.status {
        h.conn.execute(
            "UPDATE forderung SET status = ?2 WHERE id = ?1",
            params![id, neu.als_text()],
        )?;
        if neu == Status::Erledigt {
            h.protokollieren(
                Quelle::Automatik,
                "forderung",
                &format!("Erstattung „{}“ vollständig eingegangen", f.angaben.name),
            )?;
        }
    }
    Ok(())
}

fn anrechnen(
    h: &Haushalt,
    f: &Forderung,
    umsatz_id: i64,
    betrag: Cent,
    von_hand: bool,
) -> Ergebnis<()> {
    let angerechnet = betrag.min(f.offen()).max(Cent::NULL);
    h.conn.execute(
        "INSERT INTO forderung_eingang(umsatz_id, forderung_id, betrag_cent, von_hand) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(umsatz_id) DO UPDATE SET forderung_id = excluded.forderung_id,
            betrag_cent = excluded.betrag_cent, von_hand = excluded.von_hand",
        params![umsatz_id, f.id, angerechnet.als_cent(), von_hand],
    )?;
    status_nachziehen(h, f.id)
}

/// Ordnet Eingänge offenen Forderungen zu (alle Buchungen oder nur die genannten).
///
/// Passt, wenn: Geldeingang, keine Umbuchung, ab dem Tag des Anspruchs, auf dem erwarteten Konto
/// (falls eines angegeben ist), Gegenpartei oder Erkennungstext steht in der Buchung, und der
/// Betrag ist nicht höher als der offene Rest. Die älteste passende Forderung bekommt den Eingang.
/// Eine Buchung, die schon einmal zugeordnet oder von Hand gelöst wurde, wird übersprungen.
pub fn eingaenge_zuordnen(h: &Haushalt, nur: Option<&[i64]>) -> Ergebnis<usize> {
    let mut forderungen: Vec<Forderung> = alle(h)?
        .into_iter()
        .filter(|f| f.status == Status::Offen)
        .collect();
    if forderungen.is_empty() {
        return Ok(0);
    }
    let mut stmt = h.conn.prepare("SELECT umsatz_id FROM forderung_eingang")?;
    let bekannt: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut neu = 0;
    for b in super::buchungen(h, nur)? {
        if bekannt.contains(&b.id) || b.umbuchung || b.betrag <= Cent::NULL {
            continue;
        }
        let text = b.text();
        let stelle = forderungen.iter().position(|f| {
            let a = &f.angaben;
            let enthaelt = |muster: &str| {
                let m = muster.trim().to_lowercase();
                m.chars().count() >= 3 && text.contains(&m)
            };
            f.status == Status::Offen
                && b.datum >= a.entstanden
                && a.konto_id.is_none_or(|k| k == b.konto_id)
                && (enthaelt(&a.suchtext) || enthaelt(&a.gegenpartei))
                && b.betrag <= f.offen()
        });
        if let Some(i) = stelle {
            anrechnen(h, &forderungen[i], b.id, b.betrag, false)?;
            forderungen[i] = laden(h, forderungen[i].id)?;
            neu += 1;
        }
    }
    Ok(neu)
}

/// Ordnet einen Eingang von Hand zu. Angerechnet wird höchstens der offene Rest.
pub fn eingang_zuordnen(h: &Haushalt, forderung_id: i64, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let b = super::buchungen(h, Some(&[umsatz_id]))?
        .into_iter()
        .next()
        .ok_or_else(|| Fehler::Ungueltig("Diese Buchung gibt es nicht mehr.".into()))?;
    if b.betrag <= Cent::NULL {
        return Err(Fehler::Ungueltig(
            "Nur ein Geldeingang kann eine Erstattung sein.".into(),
        ));
    }
    let schritt = h.schritt()?;
    // Hing der Eingang an einer anderen Forderung, wird er dort zuerst gelöst.
    let vorher: Option<i64> = h
        .conn
        .query_row(
            "SELECT forderung_id FROM forderung_eingang WHERE umsatz_id = ?1",
            params![umsatz_id],
            |r| r.get::<_, Option<i64>>(0),
        )
        .ok()
        .flatten();
    if vorher == Some(forderung_id) {
        return Ok(());
    }
    h.conn.execute(
        "DELETE FROM forderung_eingang WHERE umsatz_id = ?1",
        params![umsatz_id],
    )?;
    if let Some(alt) = vorher {
        status_nachziehen(h, alt)?;
    }
    let f = laden(h, forderung_id)?;
    anrechnen(h, &f, umsatz_id, b.betrag, true)?;
    h.protokollieren(
        Quelle::Hand,
        "forderung",
        &format!(
            "Eingang vom {} ({}) der Erstattung „{}“ zugeordnet",
            datum::anzeigen(b.datum),
            b.betrag.anzeigen(),
            f.angaben.name
        ),
    )?;
    schritt.commit()
}

/// Löst einen Eingang von seiner Forderung. Die Automatik ordnet ihn nicht wieder zu.
pub fn eingang_loesen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let vorher: Option<i64> = h
        .conn
        .query_row(
            "SELECT forderung_id FROM forderung_eingang WHERE umsatz_id = ?1",
            params![umsatz_id],
            |r| r.get::<_, Option<i64>>(0),
        )
        .ok()
        .flatten();
    h.conn.execute(
        "INSERT INTO forderung_eingang(umsatz_id, forderung_id, betrag_cent, von_hand) VALUES (?1, NULL, 0, 1)
         ON CONFLICT(umsatz_id) DO UPDATE SET forderung_id = NULL, betrag_cent = 0, von_hand = 1",
        params![umsatz_id],
    )?;
    if let Some(alt) = vorher {
        status_nachziehen(h, alt)?;
    }
    h.protokollieren(
        Quelle::Hand,
        "forderung",
        "Eingang von der Erstattung gelöst",
    )
}

/// **Offene Erstattungen** zusammen: Summe der offenen Reste aller offenen Forderungen.
pub fn summe_kennzahl(h: &Haushalt) -> Ergebnis<Kennzahl> {
    let offene: Vec<Forderung> = alle(h)?
        .into_iter()
        .filter(|f| f.status == Status::Offen)
        .collect();
    Ok(Kennzahl {
        schluessel: schluessel::FORDERUNGEN_OFFEN.into(),
        titel: "Offene Erstattungen".into(),
        betrag: offene.iter().map(Forderung::offen).sum::<Cent>().into(),
        rechenweg: offene
            .iter()
            .map(|f| RechenZeile {
                text: f.angaben.name.clone(),
                betrag: f.offen().into(),
            })
            .collect(),
        untertitel: None,
    })
}
