//! AP0 (Schritt 3) · Steuerliche Zuordnung – gemeinsam für Steuermappe (S1) und Betriebe (S2).
//!
//! Eine Buchung oder ein Teil davon (aus der Aufteilung, `umsatz_teil`) kann steuerlich genau
//! einem Ort zugeordnet werden: der privaten Steuermappe einer Person oder der EÜR eines Betriebs.
//! So zählt derselbe Anteil steuerlich nur einmal (Abnahmefall 7: 100 € → 60 € privat,
//! 25 € Betrieb A, 15 € Betrieb B).
//!
//! Der zugeordnete Betrag darf kleiner sein als die Buchung (Abnahmefall 14: von einer
//! Handwerkerrechnung über 480 € zählen nur 180 € Arbeitslohn), nie größer.

use crate::geld::Cent;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Wohin ein Betrag steuerlich gehört.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ziel {
    /// Private Steuermappe; `ziel_id` ist die Person.
    Mappe,
    /// EÜR eines Betriebs; `ziel_id` ist der Betrieb.
    Betrieb,
}

impl Ziel {
    pub fn als_text(self) -> &'static str {
        match self {
            Ziel::Mappe => "mappe",
            Ziel::Betrieb => "betrieb",
        }
    }

    fn lesen(text: &str) -> Ziel {
        if text == "betrieb" {
            Ziel::Betrieb
        } else {
            Ziel::Mappe
        }
    }
}

/// Eine gespeicherte Zuordnung.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Zuordnung {
    pub id: i64,
    pub umsatz_id: i64,
    pub teil_id: Option<i64>,
    pub ziel: Ziel,
    pub ziel_id: i64,
    pub betrag: Cent,
    pub jahr: i32,
    /// Fachliche Art, vom jeweiligen Paket festgelegt (z. B. „handwerker“, „einnahme“).
    pub art: String,
    pub notiz: String,
}

/// Eingabe für [`zuordnen`].
#[derive(Clone, Debug, Deserialize)]
pub struct NeueZuordnung {
    pub umsatz_id: i64,
    #[serde(default)]
    pub teil_id: Option<i64>,
    pub ziel: Ziel,
    pub ziel_id: i64,
    /// Steuerlich zählender Betrag; `None` = der ganze Betrag der Buchung bzw. des Teils.
    #[serde(default)]
    pub betrag: Option<Cent>,
    pub jahr: i32,
    #[serde(default)]
    pub art: String,
    #[serde(default)]
    pub notiz: String,
}

fn zeile(r: &rusqlite::Row<'_>) -> rusqlite::Result<Zuordnung> {
    Ok(Zuordnung {
        id: r.get(0)?,
        umsatz_id: r.get(1)?,
        teil_id: r.get(2)?,
        ziel: Ziel::lesen(&r.get::<_, String>(3)?),
        ziel_id: r.get(4)?,
        betrag: Cent::new(r.get(5)?),
        jahr: r.get(6)?,
        art: r.get(7)?,
        notiz: r.get(8)?,
    })
}

const SPALTEN: &str = "id, umsatz_id, teil_id, ziel, ziel_id, betrag_cent, jahr, art, notiz";

/// Ordnet eine Buchung oder einen Teil steuerlich zu. Fehler, wenn derselbe Betrag schon zählt –
/// als ganze Buchung oder als Teil derselben Buchung.
pub fn zuordnen(h: &Haushalt, z: &NeueZuordnung) -> Ergebnis<i64> {
    h.schreibbar()?;
    let voll: i64 = match z.teil_id {
        None => h
            .conn
            .query_row(
                "SELECT betrag_cent FROM umsatz WHERE id = ?1",
                params![z.umsatz_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| Fehler::Ungueltig("Diese Buchung gibt es nicht.".into()))?,
        Some(teil) => h
            .conn
            .query_row(
                "SELECT betrag_cent FROM umsatz_teil WHERE id = ?1 AND umsatz_id = ?2",
                params![teil, z.umsatz_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| Fehler::Ungueltig("Diesen Teil der Buchung gibt es nicht.".into()))?,
    };
    let betrag = z.betrag.unwrap_or(Cent::new(voll));
    if betrag.betrag().als_cent() > voll.abs() {
        return Err(Fehler::Ungueltig(format!(
            "Steuerlich können höchstens {} zählen.",
            Cent::new(voll.abs()).anzeigen()
        )));
    }
    if let Some(alt) = vorhandene(h, z.umsatz_id)?
        .into_iter()
        .find(|a| a.teil_id.is_none() || z.teil_id.is_none() || a.teil_id == z.teil_id)
    {
        return Err(Fehler::Ungueltig(format!(
            "Dieser Betrag zählt steuerlich schon ({}). Derselbe Anteil darf nur einmal zählen.",
            ort_text(h, &alt)?
        )));
    }
    h.conn.execute(
        "INSERT INTO steuer_zuordnung(umsatz_id, teil_id, ziel, ziel_id, betrag_cent, jahr, art, notiz, erstellt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            z.umsatz_id,
            z.teil_id,
            z.ziel.als_text(),
            z.ziel_id,
            betrag.als_cent(),
            z.jahr,
            z.art.trim(),
            z.notiz.trim(),
            zeit_schreiben(OffsetDateTime::now_utc()),
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Hebt eine Zuordnung auf.
pub fn entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn
        .execute("DELETE FROM steuer_zuordnung WHERE id = ?1", params![id])?;
    Ok(())
}

/// Alle Zuordnungen einer Buchung (ganze Buchung und Teile).
pub fn vorhandene(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Vec<Zuordnung>> {
    let mut abfrage = h.conn.prepare(&format!(
        "SELECT {SPALTEN} FROM steuer_zuordnung WHERE umsatz_id = ?1 ORDER BY id"
    ))?;
    let liste = abfrage
        .query_map(params![umsatz_id], zeile)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Alle Zuordnungen eines Ziels in einem Jahr.
pub fn im_jahr(h: &Haushalt, ziel: Ziel, ziel_id: i64, jahr: i32) -> Ergebnis<Vec<Zuordnung>> {
    let mut abfrage = h.conn.prepare(&format!(
        "SELECT {SPALTEN} FROM steuer_zuordnung WHERE ziel = ?1 AND ziel_id = ?2 AND jahr = ?3 ORDER BY id"
    ))?;
    let liste = abfrage
        .query_map(params![ziel.als_text(), ziel_id, jahr], zeile)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Klartext, wo eine Zuordnung zählt: „Steuermappe Tom 2026“ oder „Betrieb 3, 2026“.
/// Betriebsnamen liefert S2 über die Tabelle `betrieb`, sobald es sie gibt.
pub fn ort_text(h: &Haushalt, z: &Zuordnung) -> Ergebnis<String> {
    match z.ziel {
        Ziel::Mappe => {
            let name: Option<String> = h
                .conn
                .query_row(
                    "SELECT name FROM person WHERE id = ?1",
                    params![z.ziel_id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(format!(
                "Steuermappe {} {}",
                name.unwrap_or_else(|| "ohne Person".into()),
                z.jahr
            ))
        }
        Ziel::Betrieb => {
            let gibt_tabelle: bool = h.conn.query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'betrieb'",
                [],
                |r| r.get(0),
            )?;
            let name: Option<String> = if gibt_tabelle {
                h.conn
                    .query_row(
                        "SELECT name FROM betrieb WHERE id = ?1",
                        params![z.ziel_id],
                        |r| r.get(0),
                    )
                    .optional()?
            } else {
                None
            };
            Ok(format!(
                "{} {}",
                name.unwrap_or_else(|| format!("Betrieb {}", z.ziel_id)),
                z.jahr
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Haushalt;

    fn haushalt() -> (tempfile::TempDir, Haushalt) {
        let ordner = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "geheim-genug-1", "Test").unwrap();
        h.conn
            .execute_batch(
                "INSERT INTO person(id, name) VALUES (1, 'Tom'), (2, 'Lena');
                 INSERT INTO konto(id, name, art, anfangsdatum, anfangssaldo_cent)
                     VALUES (1, 'Giro', 'giro', '2026-01-01', 0);",
            )
            .unwrap();
        (ordner, h)
    }

    fn umsatz(h: &Haushalt, cent: i64) -> i64 {
        h.conn
            .execute(
                "INSERT INTO umsatz(konto_id, datum, betrag_cent, verwendungszweck, stufe, quelle)
                 VALUES (1, '2026-03-02', ?1, 'Beleg', 'gebucht', 'von_hand')",
                params![cent],
            )
            .unwrap();
        h.conn.last_insert_rowid()
    }

    fn teil(h: &Haushalt, umsatz_id: i64, cent: i64) -> i64 {
        h.conn
            .execute(
                "INSERT INTO umsatz_teil(umsatz_id, betrag_cent) VALUES (?1, ?2)",
                params![umsatz_id, cent],
            )
            .unwrap();
        h.conn.last_insert_rowid()
    }

    fn neu(umsatz_id: i64, teil_id: Option<i64>, ziel: Ziel, ziel_id: i64) -> NeueZuordnung {
        NeueZuordnung {
            umsatz_id,
            teil_id,
            ziel,
            ziel_id,
            betrag: None,
            jahr: 2026,
            art: String::new(),
            notiz: String::new(),
        }
    }

    #[test]
    fn abnahme_07_gemischter_beleg_zaehlt_je_anteil_einmal() {
        let (_o, h) = haushalt();
        let u = umsatz(&h, -10_000);
        let privat = teil(&h, u, -6_000);
        let a = teil(&h, u, -2_500);
        let b = teil(&h, u, -1_500);
        zuordnen(&h, &neu(u, Some(privat), Ziel::Mappe, 1)).unwrap();
        zuordnen(&h, &neu(u, Some(a), Ziel::Betrieb, 1)).unwrap();
        zuordnen(&h, &neu(u, Some(b), Ziel::Betrieb, 2)).unwrap();
        // Derselbe Teil ein zweites Mal: abgelehnt.
        let fehler = zuordnen(&h, &neu(u, Some(a), Ziel::Mappe, 2)).unwrap_err();
        assert!(fehler.to_string().contains("nur einmal"), "{fehler}");
        // Die ganze Buchung zusätzlich: abgelehnt.
        assert!(zuordnen(&h, &neu(u, None, Ziel::Mappe, 1)).is_err());
        let summe: i64 = vorhandene(&h, u)
            .unwrap()
            .iter()
            .map(|z| z.betrag.als_cent())
            .sum();
        assert_eq!(summe, -10_000);
    }

    #[test]
    fn abnahme_14_nur_arbeitslohn_zaehlt() {
        let (_o, h) = haushalt();
        let u = umsatz(&h, -48_000);
        let mut z = neu(u, None, Ziel::Mappe, 1);
        z.betrag = Some(Cent::new(18_000));
        z.art = "handwerker".into();
        zuordnen(&h, &z).unwrap();
        let liste = im_jahr(&h, Ziel::Mappe, 1, 2026).unwrap();
        assert_eq!(liste.len(), 1);
        assert_eq!(liste[0].betrag, Cent::new(18_000));
        assert_eq!(ort_text(&h, &liste[0]).unwrap(), "Steuermappe Tom 2026");
        // Teil dazu, wenn die ganze Buchung schon zählt: abgelehnt.
        let t = teil(&h, u, -10_000);
        assert!(zuordnen(&h, &neu(u, Some(t), Ziel::Betrieb, 1)).is_err());
    }

    #[test]
    fn mehr_als_die_buchung_geht_nicht() {
        let (_o, h) = haushalt();
        let u = umsatz(&h, -5_000);
        let mut z = neu(u, None, Ziel::Mappe, 2);
        z.betrag = Some(Cent::new(6_000));
        assert!(zuordnen(&h, &z).is_err());
    }

    #[test]
    fn entfernen_gibt_den_anteil_frei() {
        let (_o, h) = haushalt();
        let u = umsatz(&h, -5_000);
        let id = zuordnen(&h, &neu(u, None, Ziel::Mappe, 2)).unwrap();
        entfernen(&h, id).unwrap();
        zuordnen(&h, &neu(u, None, Ziel::Betrieb, 1)).unwrap();
        assert_eq!(
            ort_text(&h, &vorhandene(&h, u).unwrap()[0]).unwrap(),
            "Betrieb 1 2026"
        );
    }
}
