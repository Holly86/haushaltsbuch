//! Rechenstellen. Jede angezeigte Zahl hat hier genau eine Funktion, die sie rechnet.
//! Keine Ansicht summiert selbst (Grundsatz B3.1). Jede Kennzahl bringt ihren Rechenweg mit (B3.2).

use crate::datei::Haushalt;
use crate::datum::{self, Tag};
use crate::fehler::Ergebnis;
use crate::geld::{BetragAnzeige, Cent};
use rusqlite::params;
use serde::Serialize;

/// Eindeutige Namen der Kennzahlen. Dieselbe Zahl hat überall denselben Namen,
/// damit der Test „gleiche Zahl = gleicher Wert“ sie wiederfindet.
pub mod schluessel {
    pub const AUF_ALLEN_KONTEN: &str = "auf_allen_konten";
    pub fn kontostand(konto_id: i64) -> String {
        format!("kontostand:{konto_id}")
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct RechenZeile {
    pub text: String,
    pub betrag: BetragAnzeige,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Kennzahl {
    pub schluessel: String,
    pub titel: String,
    pub betrag: BetragAnzeige,
    pub rechenweg: Vec<RechenZeile>,
    /// Kurze Erläuterung unter der Zahl, z. B. „bis Gehalt am 15.12.“ (AP5). Meist leer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub untertitel: Option<String>,
}

/// Kontostand am Ende des Stichtags: Anfangssaldo + alle Umsätze bis einschließlich Stichtag,
/// vorgemerkte eingeschlossen.
pub fn kontostand(h: &Haushalt, konto_id: i64, stichtag: Tag) -> Ergebnis<Kennzahl> {
    let (name, anfangsdatum, anfang): (String, String, i64) = h.conn.query_row(
        "SELECT name, anfangsdatum, anfangssaldo_cent FROM konto WHERE id = ?1",
        params![konto_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let (summe, anzahl, vorgemerkt): (i64, i64, i64) = h.conn.query_row(
        "SELECT COALESCE(SUM(betrag_cent), 0), COUNT(*),
                COALESCE(SUM(CASE WHEN stufe = 'vorgemerkt' THEN betrag_cent END), 0)
         FROM umsatz WHERE konto_id = ?1 AND datum <= ?2",
        params![konto_id, datum::iso(stichtag)],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let anfang = Cent::new(anfang);
    let summe = Cent::new(summe);
    let anfang_text = datum::lesen(&anfangsdatum)
        .map(datum::anzeigen)
        .unwrap_or(anfangsdatum);
    let mut rechenweg = vec![
        RechenZeile {
            text: format!("Anfangssaldo am {anfang_text}"),
            betrag: anfang.into(),
        },
        RechenZeile {
            text: format!("{anzahl} Umsätze bis {}", datum::anzeigen(stichtag)),
            betrag: summe.into(),
        },
    ];
    if vorgemerkt != 0 {
        rechenweg.push(RechenZeile {
            text: "davon vorgemerkt (schon enthalten)".into(),
            betrag: Cent::new(vorgemerkt).into(),
        });
    }
    Ok(Kennzahl {
        schluessel: schluessel::kontostand(konto_id),
        titel: name,
        betrag: (anfang + summe).into(),
        rechenweg,
        untertitel: None,
    })
}

/// Summe aller Kontostände. Rechnet über `kontostand`, nicht über einen eigenen Weg.
pub fn auf_allen_konten(h: &Haushalt, stichtag: Tag) -> Ergebnis<Kennzahl> {
    let mut stmt = h
        .conn
        .prepare("SELECT id FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    let ids: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut rechenweg = Vec::new();
    let mut summe = Cent::NULL;
    for id in ids {
        let k = kontostand(h, id, stichtag)?;
        summe += Cent::new(k.betrag.cent);
        rechenweg.push(RechenZeile {
            text: k.titel,
            betrag: k.betrag,
        });
    }
    Ok(Kennzahl {
        schluessel: schluessel::AUF_ALLEN_KONTEN.into(),
        titel: "Auf allen Konten".into(),
        betrag: summe.into(),
        rechenweg,
        untertitel: None,
    })
}
