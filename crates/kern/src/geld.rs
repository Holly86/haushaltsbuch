//! Geldbeträge. Alle Beträge sind ganze Cent; Kommazahlen gibt es nicht.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};
use std::str::FromStr;

/// Ein Geldbetrag in ganzen Cent. Negativ heißt: Geld geht ab.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Cent(i64);

impl Cent {
    pub const NULL: Cent = Cent(0);

    pub const fn new(cent: i64) -> Self {
        Cent(cent)
    }

    pub const fn als_cent(self) -> i64 {
        self.0
    }

    pub const fn ist_negativ(self) -> bool {
        self.0 < 0
    }

    pub const fn betrag(self) -> Cent {
        Cent(self.0.abs())
    }

    /// Deutsche Schreibweise mit Tausenderpunkt, Komma, echtem Minuszeichen und Euro: „−1.234,56 €“.
    pub fn anzeigen(self) -> String {
        format!("{} €", self.zahl())
    }

    /// Wie `anzeigen`, aber ohne Eurozeichen: „−1.234,56“.
    pub fn zahl(self) -> String {
        let negativ = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let euro = abs / 100;
        let cent = abs % 100;
        let ziffern = euro.to_string();
        let mut mit_punkten = String::new();
        for (i, z) in ziffern.chars().enumerate() {
            if i > 0 && (ziffern.len() - i).is_multiple_of(3) {
                mit_punkten.push('.');
            }
            mit_punkten.push(z);
        }
        format!(
            "{}{},{:02}",
            if negativ { "−" } else { "" },
            mit_punkten,
            cent
        )
    }

    /// Ganze Euro, kaufmännisch gerundet (ab 50 Cent vom Nullpunkt weg): „1.235 €“, „−12 €“.
    /// Für Schätzungen und Hochrechnungen – Buchungen und Kontostände zeigen immer die Cent.
    pub fn anzeigen_euro(self) -> String {
        let abs = self.0.unsigned_abs();
        let euro = (abs + 50) / 100;
        let ganz = Cent((euro * 100) as i64).zahl();
        let ohne_cent = ganz.strip_suffix(",00").unwrap_or(&ganz);
        // Aus −0,49 € wird 0 €, nicht „−0 €“.
        let minus = if self.0 < 0 && euro > 0 { "−" } else { "" };
        format!("{minus}{ohne_cent} €")
    }

    /// Schätzung als Text: „etwa 520 €“. Der genaue Betrag bleibt im Rechenweg.
    pub fn anzeigen_etwa(self) -> String {
        format!("etwa {}", self.anzeigen_euro())
    }

    /// Ein Budget, wie es der Mensch festgelegt hat: glatte Beträge ohne Cent („450 €“),
    /// krumme genau („449,50 €“) – ein Budget wird nie gerundet gezeigt. Die eine Regel für
    /// jede Stelle, die einen Budget-Betrag zeigt (Monatsblatt, Start, Regler, Befehlsleiste,
    /// Meldungen); siehe [`crate::plan::plan_anzeige`].
    pub fn anzeigen_budget(self) -> String {
        if self.0 % 100 == 0 {
            self.anzeigen_euro()
        } else {
            self.anzeigen()
        }
    }

    /// Teilt den Betrag centgenau im Verhältnis der Anteile auf.
    /// Rest-Cent gehen an die Anteile mit dem größten Rest, bei Gleichstand an den vorderen.
    /// Die Summe der Teile ist immer genau der Ausgangsbetrag.
    pub fn aufteilen(self, anteile: &[u64]) -> Vec<Cent> {
        let summe: u64 = anteile.iter().sum();
        if anteile.is_empty() || summe == 0 {
            return Vec::new();
        }
        let vorzeichen = if self.0 < 0 { -1 } else { 1 };
        let gesamt = self.0.unsigned_abs() as u128;
        let summe = summe as u128;
        let mut teile: Vec<u128> = anteile
            .iter()
            .map(|a| gesamt * (*a as u128) / summe)
            .collect();
        let mut reste: Vec<(usize, u128)> = anteile
            .iter()
            .enumerate()
            .map(|(i, a)| (i, gesamt * (*a as u128) % summe))
            .collect();
        let verteilt: u128 = teile.iter().sum();
        let mut offen = gesamt - verteilt;
        reste.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (i, _) in reste {
            if offen == 0 {
                break;
            }
            teile[i] += 1;
            offen -= 1;
        }
        teile
            .into_iter()
            .map(|t| Cent(vorzeichen * t as i64))
            .collect()
    }
}

impl fmt::Display for Cent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.anzeigen())
    }
}

/// Fehler beim Lesen eines Betrags.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("„{0}“ ist kein gültiger Betrag. Erwartet wird zum Beispiel 1.234,56")]
pub struct KeinBetrag(pub String);

impl FromStr for Cent {
    type Err = KeinBetrag;

    /// Liest deutsche Schreibweisen: „1.234,56“, „-12,5“, „−12,50 €“, „12“.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let fehler = || KeinBetrag(s.to_string());
        let t = s.trim().trim_end_matches('€').trim();
        let (negativ, t) = if let Some(rest) = t.strip_prefix(['-', '−']) {
            (true, rest.trim())
        } else if let Some(rest) = t.strip_prefix('+') {
            (false, rest.trim())
        } else {
            (false, t)
        };
        if t.is_empty() {
            return Err(fehler());
        }
        let (ganz, nachkomma) = t.split_once(',').unwrap_or((t, ""));
        let ganz_ohne_punkte: String = ganz.chars().filter(|c| *c != '.').collect();
        if ganz_ohne_punkte.is_empty() || !ganz_ohne_punkte.chars().all(|c| c.is_ascii_digit()) {
            return Err(fehler());
        }
        if nachkomma.len() > 2 || !nachkomma.chars().all(|c| c.is_ascii_digit()) {
            return Err(fehler());
        }
        let euro: i64 = ganz_ohne_punkte.parse().map_err(|_| fehler())?;
        let cent: i64 = match nachkomma.len() {
            0 => 0,
            1 => nachkomma.parse::<i64>().map_err(|_| fehler())? * 10,
            _ => nachkomma.parse().map_err(|_| fehler())?,
        };
        let wert = euro
            .checked_mul(100)
            .and_then(|e| e.checked_add(cent))
            .ok_or_else(fehler)?;
        Ok(Cent(if negativ { -wert } else { wert }))
    }
}

impl Add for Cent {
    type Output = Cent;
    fn add(self, rhs: Cent) -> Cent {
        Cent(self.0 + rhs.0)
    }
}
impl Sub for Cent {
    type Output = Cent;
    fn sub(self, rhs: Cent) -> Cent {
        Cent(self.0 - rhs.0)
    }
}
impl Neg for Cent {
    type Output = Cent;
    fn neg(self) -> Cent {
        Cent(-self.0)
    }
}
impl AddAssign for Cent {
    fn add_assign(&mut self, rhs: Cent) {
        self.0 += rhs.0;
    }
}
impl SubAssign for Cent {
    fn sub_assign(&mut self, rhs: Cent) {
        self.0 -= rhs.0;
    }
}
impl Sum for Cent {
    fn sum<I: Iterator<Item = Cent>>(iter: I) -> Cent {
        Cent(iter.map(|c| c.0).sum())
    }
}

/// Ein Betrag, wie die Oberfläche ihn bekommt: Zahl und fertiger Text.
/// Die Oberfläche formatiert nichts selbst.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BetragAnzeige {
    pub cent: i64,
    pub text: String,
    pub negativ: bool,
}

impl From<Cent> for BetragAnzeige {
    fn from(c: Cent) -> Self {
        BetragAnzeige {
            cent: c.als_cent(),
            text: c.anzeigen(),
            negativ: c.ist_negativ(),
        }
    }
}

impl BetragAnzeige {
    /// Ein Budget: der Text ist „850 €“ bei glattem Betrag, „850,50 €“ bei krummem
    /// ([`Cent::anzeigen_budget`]); `cent` bleibt der genaue Wert.
    pub fn budget(c: Cent) -> Self {
        BetragAnzeige {
            cent: c.als_cent(),
            text: c.anzeigen_budget(),
            negativ: c.ist_negativ(),
        }
    }

    /// Schätzung: der Text ist „etwa 520 €“, `cent` bleibt der genau gerechnete Wert.
    pub fn etwa(c: Cent) -> Self {
        BetragAnzeige {
            cent: c.als_cent(),
            text: c.anzeigen_etwa(),
            negativ: c.ist_negativ(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ganze_euro_runden_kaufmaennisch_in_beide_richtungen() {
        assert_eq!(Cent(0).anzeigen_euro(), "0 €");
        assert_eq!(Cent(49).anzeigen_euro(), "0 €");
        assert_eq!(Cent(50).anzeigen_euro(), "1 €");
        assert_eq!(Cent(123_449).anzeigen_euro(), "1.234 €");
        assert_eq!(Cent(123_450).anzeigen_euro(), "1.235 €");
        assert_eq!(Cent(-1_250).anzeigen_euro(), "−13 €");
        assert_eq!(Cent(-1_249).anzeigen_euro(), "−12 €");
        // Kein „−0 €“
        assert_eq!(Cent(-49).anzeigen_euro(), "0 €");
        assert_eq!(Cent(99_999_950).anzeigen_euro(), "1.000.000 €");
    }

    #[test]
    fn schaetzung_heisst_etwa_und_behaelt_den_genauen_wert() {
        assert_eq!(Cent(51_980).anzeigen_etwa(), "etwa 520 €");
        let a = BetragAnzeige::etwa(Cent(51_980));
        assert_eq!(a.text, "etwa 520 €");
        assert_eq!(a.cent, 51_980);
        assert!(!a.negativ);
        assert!(BetragAnzeige::etwa(Cent(-18_000)).negativ);
    }

    #[test]
    fn budget_glatt_ohne_cent_krumm_genau() {
        assert_eq!(Cent(45_000).anzeigen_budget(), "450 €");
        assert_eq!(Cent(44_950).anzeigen_budget(), "449,50 €");
        assert_eq!(Cent(0).anzeigen_budget(), "0 €");
        // Glatt heißt: kein einziger Cent. Schon 1 Cent oder 99 Cent zeigen die Cent.
        assert_eq!(Cent(85_000).anzeigen_budget(), "850 €");
        assert_eq!(Cent(85_050).anzeigen_budget(), "850,50 €");
        assert_eq!(Cent(85_001).anzeigen_budget(), "850,01 €");
        assert_eq!(Cent(84_999).anzeigen_budget(), "849,99 €");
        assert_eq!(Cent(12_340_000).anzeigen_budget(), "123.400 €");
        let glatt = BetragAnzeige::budget(Cent(85_000));
        assert_eq!((glatt.cent, glatt.text.as_str()), (85_000, "850 €"));
        let krumm = BetragAnzeige::budget(Cent(85_050));
        assert_eq!((krumm.cent, krumm.text.as_str()), (85_050, "850,50 €"));
    }

    #[test]
    fn anzeige_deutsch() {
        assert_eq!(Cent::new(123456).anzeigen(), "1.234,56 €");
        assert_eq!(Cent::new(-31822).anzeigen(), "−318,22 €");
        assert_eq!(Cent::new(5).anzeigen(), "0,05 €");
        assert_eq!(Cent::new(-5).anzeigen(), "−0,05 €");
        assert_eq!(Cent::new(100000000).anzeigen(), "1.000.000,00 €");
        assert_eq!(Cent::NULL.anzeigen(), "0,00 €");
    }

    #[test]
    fn lesen() {
        assert_eq!("1.234,56".parse::<Cent>().unwrap(), Cent::new(123456));
        assert_eq!("−318,22 €".parse::<Cent>().unwrap(), Cent::new(-31822));
        assert_eq!("-12,5".parse::<Cent>().unwrap(), Cent::new(-1250));
        assert_eq!("12".parse::<Cent>().unwrap(), Cent::new(1200));
        assert_eq!("+0,99".parse::<Cent>().unwrap(), Cent::new(99));
        assert!("12,345".parse::<Cent>().is_err());
        assert!("abc".parse::<Cent>().is_err());
        assert!("".parse::<Cent>().is_err());
        assert!("1,2,3".parse::<Cent>().is_err());
    }

    #[test]
    fn hin_und_zurueck() {
        for c in [-123456789, -1, 0, 1, 99, 100, 101, 999999] {
            let c = Cent::new(c);
            assert_eq!(c.anzeigen().parse::<Cent>().unwrap(), c);
        }
    }

    /// Abnahmefall 7: Split 100 € → 60/25/15 centgenau.
    #[test]
    fn aufteilen_centgenau() {
        assert_eq!(
            Cent::new(10000).aufteilen(&[60, 25, 15]),
            vec![Cent::new(6000), Cent::new(2500), Cent::new(1500)]
        );
        let drittel = Cent::new(10000).aufteilen(&[1, 1, 1]);
        assert_eq!(
            drittel,
            vec![Cent::new(3334), Cent::new(3333), Cent::new(3333)]
        );
        assert_eq!(drittel.iter().copied().sum::<Cent>(), Cent::new(10000));
        let negativ = Cent::new(-101).aufteilen(&[1, 1]);
        assert_eq!(negativ.iter().copied().sum::<Cent>(), Cent::new(-101));
        assert!(Cent::new(100).aufteilen(&[]).is_empty());
    }
}
