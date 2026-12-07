//! Schritt 8 · S: „Nicht im Plan“ als Liste – der Buchungsfilter „ohne Planposten“.
//!
//! Das Monatsblatt rechnet „Nicht im Plan“ als Rest: Überschuss aller Buchungen minus Ist der
//! Planposten (`plan::blatt`). Hier steht, **welche** Buchungen dieses Ist ausmachen – mit denselben
//! Regeln wie das Monatsblatt: feste Posten über ihre zugeordneten Zahlungen des Monats, Budgets über
//! die Ausgaben ihrer Kategorie auf ihrem Konto (`plan::abgleich::budget_buchungen`); Umbuchungen und
//! Posten an eigene Konten außerhalb zählen in beiden nicht. Alles andere ist „ohne Planposten“.
//!
//! Die Zahl selbst kommt immer aus dem Monatsblatt (eine Wahrheit). Weicht die Summe der Liste
//! davon ab – eine Zahlung zu einem Planposten liegt in einem anderen Monat, oder Erstattungen
//! übersteigen ein Budget –, sagt [`abgleich_hinweis`] es mit Betrag.

use crate::geld::Cent;
use crate::kategorien;
use crate::plan::kalender::Monat;
use crate::plan::{self, Art, Richtung, abgleich, blatt, termine};
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashSet;

/// Posten, die im Monatsblatt als Ist eines Planpostens zählen: (Buchung, Teil). Teil 0 = die
/// ganze Buchung; sonst nur dieser Teil einer aufgeteilten Buchung (ein Budget zählt nur die Teile
/// seiner Kategorie) bzw. bei einer verbundenen Gutschrift der Teil ihres Kaufs.
#[derive(Clone, Debug, Default)]
pub struct ImPlan(HashSet<(i64, usize)>);

impl ImPlan {
    /// Zählt dieser Posten im Plan? `teil`: Nummer des Teils (0 = ganze Buchung); bei einer
    /// verbundenen Gutschrift die Nummer des Teils ihres Kaufs.
    pub fn zaehlt(&self, umsatz_id: i64, teil: usize) -> bool {
        self.0.contains(&(umsatz_id, 0)) || (teil > 0 && self.0.contains(&(umsatz_id, teil)))
    }
}

/// Umsätze (bzw. Teile), deren Betrag im Monatsblatt dieses Monats als Ist eines Planpostens zählt
/// (Einnahmen, feste Ausgaben, Budgets – nicht Umbuchungen).
pub fn im_plan(h: &Haushalt, monat: Monat) -> Ergebnis<ImPlan> {
    let umbuchung_kategorie = kategorien::id_von(h, kategorien::UMBUCHUNG).ok();
    let mut ids = HashSet::new();
    for p in plan::alle_posten(h)? {
        if termine::termin(&p, monat).is_none() || p.richtung == Richtung::Umbuchung {
            continue;
        }
        // Wie im Monatsblatt: eine feste Ausgabe der Kategorie „Umbuchung“ geht an ein eigenes
        // Konto außerhalb und zählt nicht gegen „Übrig laut Plan“.
        let nach_draussen = p.richtung == Richtung::Ausgabe
            && p.art == Art::Fest
            && p.kategorie_id.is_some()
            && p.kategorie_id == umbuchung_kategorie;
        if nach_draussen {
            continue;
        }
        match p.art {
            Art::Fest => {
                let mut stmt = h.conn.prepare_cached(
                    "SELECT umsatz_id FROM plan_erfuellung WHERE planposten_id = ?1 AND monat = ?2",
                )?;
                for id in stmt.query_map(params![p.id, monat.text()], |r| r.get::<_, i64>(0))? {
                    ids.insert((id?, 0));
                }
            }
            Art::Budget => {
                ids.extend(abgleich::budget_posten(h, &p, monat)?);
            }
        }
    }
    Ok(ImPlan(ids))
}

/// Was Geld › Buchungen mit dem Filter „ohne Planposten“ über der Liste zeigt.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NichtImPlan {
    /// „Nicht im Plan · November 2026“ – dieselbe Kennzahl (Name, Betrag, Rechenweg) wie im
    /// Monatsblatt.
    pub kennzahl: Kennzahl,
    /// Satz dazu.
    pub text: String,
    /// Nur wenn die Liste nicht genau die Zahl ergibt (oder weiter gefiltert ist): warum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hinweis: Option<String>,
}

/// Die Kennzahl „Nicht im Plan“ eines Monats aus dem Monatsblatt.
pub fn kennzahl(h: &Haushalt, monat: Monat, heute: crate::datum::Tag) -> Ergebnis<Kennzahl> {
    Ok(blatt::monatsblatt(h, monat, heute)?.ungeplant)
}

/// Satz, wenn die Summe der Liste (Einnahmen − Ausgaben der Buchungen ohne Planposten) nicht die
/// Zahl des Monatsblatts ergibt. `weiter_gefiltert`: Die Liste ist zusätzlich eingegrenzt.
pub fn abgleich_hinweis(zahl: Cent, liste: Cent, weiter_gefiltert: bool) -> Option<String> {
    if weiter_gefiltert {
        return Some(
            "Die Liste ist zusätzlich gefiltert; die Zahl gilt für alle Buchungen des Monats ohne Planposten."
                .into(),
        );
    }
    if zahl == liste {
        return None;
    }
    Some(format!(
        "Die Buchungen hier ergeben {}, das Monatsblatt {} (Unterschied {}): Eine Zahlung zu einem Planposten dieses Monats ist in einem anderen Monat gebucht, oder Erstattungen übersteigen ein Budget.",
        liste.anzeigen(),
        zahl.anzeigen(),
        (zahl - liste).anzeigen()
    ))
}
