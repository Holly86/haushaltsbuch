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

#[cfg(test)]
mod tests {
    use super::*;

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
