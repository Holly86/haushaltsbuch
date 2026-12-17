//! Schritt 8 · P · Prognose „Kontostand in 3, 6 und 12 Monaten“ mit Band.
//!
//! **Die Linie** ist die Linie „mit Sicherheit“ der Vorschau – dieselbe Rechnung
//! ([`super::Grundlage::prognose`]), nur bis heute + 12 Monate gerechnet: gebuchter Stand, vorgemerkte
//! Buchungen, feste Planposten (Gehälter mit dem eingestellten Anteil), Budgets und aus den bisherigen
//! Ausgaben geschätzte Beträge.
//!
//! **Das Band** zeigt, wie unsicher das ist. Budgets und Schätzungen aus der Historie sind keine festen
//! Zahlungen – sie können höher oder niedriger ausfallen. Einstellung `plan.band_prozent` (Standard 10):
//! - unterer Rand („vorsichtig“) = Linie − Anteil der bis dahin geschätzten Ausgaben,
//! - oberer Rand („günstig“) = Linie + Rest der Gehälter (voll statt mit Sicherheit) + derselbe Anteil.
//!
//! Feste Planposten und Gebuchtes verbreitern das Band nicht; je weiter weg, desto breiter wird es,
//! weil sich die Schätzungen aufsummieren. Jede Zahl hat einen Rechenweg.

use super::{Herkunft, Linie, Prognose, in_monaten};
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::BetragAnzeige;
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};

/// Namen der Kennzahlen dieses Moduls. Im Szenario steht „szenario:<kennung>:“ davor.
pub mod schluessel {
    fn mit_konto(name: String, konto: Option<i64>) -> String {
        match konto {
            Some(id) => format!("{name}:{id}"),
            None => name,
        }
    }
    /// „prognose:3“ (Haushaltskonten) bzw. „prognose:3:5“ (Konto 5).
    pub fn stand(monate: i32, konto: Option<i64>) -> String {
        mit_konto(format!("prognose:{monate}"), konto)
    }
    pub fn unten(monate: i32, konto: Option<i64>) -> String {
        mit_konto(format!("prognose:{monate}:unten"), konto)
    }
    pub fn oben(monate: i32, konto: Option<i64>) -> String {
        mit_konto(format!("prognose:{monate}:oben"), konto)
    }
}

/// Anteil in Prozent, um den Schätzungen abweichen können (Einstellung `plan.band_prozent`).
pub fn prozent(h: &Haushalt) -> Ergebnis<i64> {
    Ok(einstellungen::lesen(h, "plan.band_prozent")?
        .trim()
        .parse::<i64>()
        .unwrap_or(10)
        .clamp(0, 100))
}

/// Das Band eines Bereichs Tag für Tag (Stelle 0 = heute).
#[derive(Clone, Debug)]
pub struct Band {
    pub prozent: i64,
    /// Bis zum Ende des Tages aufsummierte geschätzte Ausgaben (Budgets und Historie), positiv.
    pub geschaetzt: Vec<Cent>,
    /// Die Linie: Stand „mit Sicherheit“.
    pub linie: Vec<Cent>,
    /// Stand „real“ (Gehälter voll).
    pub real: Vec<Cent>,
    pub unten: Vec<Cent>,
    pub oben: Vec<Cent>,
}

impl Band {
    /// Abweichung der Schätzungen bis zum Ende des Tages (kaufmännisch gerundet).
    pub fn spiel(&self, stelle: usize) -> Cent {
        Cent::new((self.geschaetzt[stelle].als_cent() * self.prozent + 50) / 100)
    }
}

/// Rechnet das Band für einen Bereich: ein Konto oder die Haushaltskonten zusammen.
pub fn band(p: &Prognose, konto: Option<i64>, prozent: i64) -> Band {
    let linie = p.verlauf(konto, Linie::Sicher);
    let real = p.verlauf(konto, Linie::Real);
    let mut je_tag = vec![Cent::NULL; linie.len()];
    for e in p.ereignisse.iter().filter(|e| {
        e.herkunft == Herkunft::Geschaetzt
            && !e.umbuchung
            && e.real.ist_negativ()
            && p.gehoert(e, konto)
    }) {
        if let Some(wert) = je_tag.get_mut(p.stelle(e.datum)) {
            *wert += e.real.betrag();
        }
    }
    let mut summe = Cent::NULL;
    let geschaetzt: Vec<Cent> = je_tag
        .into_iter()
        .map(|w| {
            summe += w;
            summe
        })
        .collect();
    let mut b = Band {
        prozent,
        geschaetzt,
        linie: linie.clone(),
        real: real.clone(),
        unten: Vec::new(),
        oben: Vec::new(),
    };
    let spiel: Vec<Cent> = (0..linie.len()).map(|s| b.spiel(s)).collect();
    b.unten = (0..linie.len()).map(|s| linie[s] - spiel[s]).collect();
    b.oben = (0..linie.len()).map(|s| real[s] + spiel[s]).collect();
    b
}

/// Stand in `monate` Monaten mit den beiden Rändern des Bands – je eine Kennzahl mit Rechenweg.
#[derive(Clone, Debug)]
pub struct StandIn {
    pub monate: i32,
    pub am: Tag,
    pub stelle: usize,
    pub stand: Kennzahl,
    pub unten: Kennzahl,
    pub oben: Kennzahl,
}

/// „in 3 Monaten“, „in 12 Monaten“
pub fn titel(monate: i32) -> String {
    format!("In {monate} Monaten")
}

/// Stand am Tag heute + `monate` Monate (gleicher Tag, sonst der Monatsletzte). `None`, wenn die
/// Prognose nicht so weit reicht.
pub fn stand_in(p: &Prognose, b: &Band, konto: Option<i64>, monate: i32) -> Option<StandIn> {
    let am = in_monaten(p.heute, monate);
    if am > p.ende {
        return None;
    }
    let stelle = p.stelle(am);
    let linie = b.linie[stelle];
    let am_text = datum::anzeigen(am);
    let bereich = if konto.is_some() {
        ""
    } else {
        " (Haushaltskonten zusammen)"
    };
    // Schritt 10 · B2b: Der Stand in Monaten ist eine Schätzung – „etwa 3.700 €“; der Rechenweg
    // darunter und die Tabelle Tag für Tag bleiben centgenau.
    let stand = Kennzahl {
        schluessel: p.kennzahl_name(schluessel::stand(monate, konto)),
        titel: titel(monate),
        betrag: BetragAnzeige::etwa(linie),
        rechenweg: p.weg_bis(konto, stelle),
        untertitel: Some(format!("am {am_text} · mit Sicherheit gerechnet")),
    };
    let ausgang = RechenZeile {
        text: format!("Mit Sicherheit gerechnet am {am_text}{bereich}"),
        betrag: linie.into(),
    };
    let spiel = b.spiel(stelle);
    let schaetzung = |richtung: &str| {
        format!(
            "Schätzungen {} % {richtung} (Budgets und geschätzte Ausgaben bis dahin: {})",
            b.prozent,
            b.geschaetzt[stelle].anzeigen()
        )
    };
    let mut weg_unten = vec![ausgang.clone()];
    if spiel != Cent::NULL {
        weg_unten.push(RechenZeile {
            text: schaetzung("höher"),
            betrag: (-spiel).into(),
        });
    }
    let mut weg_oben = vec![ausgang];
    let gehaelter = b.real[stelle] - linie;
    if gehaelter != Cent::NULL {
        weg_oben.push(RechenZeile {
            text: format!("Gehälter voll statt zu {} %", p.prozent),
            betrag: gehaelter.into(),
        });
    }
    if spiel != Cent::NULL {
        weg_oben.push(RechenZeile {
            text: schaetzung("niedriger"),
            betrag: spiel.into(),
        });
    }
    Some(StandIn {
        monate,
        am,
        stelle,
        stand,
        unten: Kennzahl {
            schluessel: p.kennzahl_name(schluessel::unten(monate, konto)),
            titel: format!("{}, vorsichtig", titel(monate)),
            betrag: BetragAnzeige::etwa(b.unten[stelle]),
            rechenweg: weg_unten,
            untertitel: Some(format!("unterer Rand des Bands am {am_text}")),
        },
        oben: Kennzahl {
            schluessel: p.kennzahl_name(schluessel::oben(monate, konto)),
            titel: format!("{}, günstig", titel(monate)),
            betrag: BetragAnzeige::etwa(b.oben[stelle]),
            rechenweg: weg_oben,
            untertitel: Some(format!("oberer Rand des Bands am {am_text}")),
        },
    })
}
