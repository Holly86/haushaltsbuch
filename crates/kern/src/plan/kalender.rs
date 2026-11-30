//! Kalender für den Plan: Monate, Feiertage je Bundesland, Bankarbeitstage.
//!
//! Bewegliche Feiertage hängen an Ostern und werden gerechnet, nicht aus einer Liste gelesen.

use crate::datum::Tag;
use time::{Date, Duration, Month, Weekday};

/// Ein Kalendermonat, z. B. November 2026. Gespeichert als „2026-11“.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Monat {
    pub jahr: i32,
    pub monat: u8,
}

const MONATSNAMEN: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

impl Monat {
    pub fn von(tag: Tag) -> Monat {
        Monat {
            jahr: tag.year(),
            monat: tag.month() as u8,
        }
    }

    /// Liest „2026-11“.
    pub fn lesen(text: &str) -> Option<Monat> {
        let (jahr, monat) = text.trim().split_once('-')?;
        let jahr: i32 = jahr.parse().ok()?;
        let monat: u8 = monat.parse().ok()?;
        ((1..=12).contains(&monat) && (1900..=2200).contains(&jahr))
            .then_some(Monat { jahr, monat })
    }

    pub fn text(self) -> String {
        format!("{:04}-{:02}", self.jahr, self.monat)
    }

    /// „November 2026“
    pub fn titel(self) -> String {
        format!("{} {}", self.name(), self.jahr)
    }

    /// „November“
    pub fn name(self) -> &'static str {
        MONATSNAMEN[(self.monat - 1) as usize]
    }

    /// Dieser Monat plus `n` Monate (auch negativ, auch über den Jahreswechsel).
    pub fn plus(self, n: i32) -> Monat {
        let laufend = self.jahr * 12 + (self.monat as i32 - 1) + n;
        Monat {
            jahr: laufend.div_euclid(12),
            monat: (laufend.rem_euclid(12) + 1) as u8,
        }
    }

    /// Wie viele Monate liegt dieser Monat nach `anderer` (negativ = davor).
    pub fn abstand(self, anderer: Monat) -> i32 {
        (self.jahr - anderer.jahr) * 12 + (self.monat as i32 - anderer.monat as i32)
    }

    pub fn tage(self) -> u8 {
        self.zeit_monat().length(self.jahr)
    }

    pub fn erster(self) -> Tag {
        self.tag(1)
    }

    pub fn letzter(self) -> Tag {
        self.tag(31)
    }

    /// Der Tag im Monat; gibt es ihn nicht (31. im Februar), der letzte Tag des Monats.
    pub fn tag(self, tag: u8) -> Tag {
        let tag = tag.clamp(1, self.tage());
        Date::from_calendar_date(self.jahr, self.zeit_monat(), tag).expect("Tag liegt im Monat")
    }

    fn zeit_monat(self) -> Month {
        Month::try_from(self.monat).expect("Monat 1 bis 12")
    }
}

/// Ostersonntag nach der gregorianischen Osterformel.
pub fn ostersonntag(jahr: i32) -> Tag {
    let a = jahr % 19;
    let b = jahr / 100;
    let c = jahr % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let monat = (h + l - 7 * m + 114) / 31;
    let tag = (h + l - 7 * m + 114) % 31 + 1;
    Date::from_calendar_date(
        jahr,
        Month::try_from(monat as u8).expect("März oder April"),
        tag as u8,
    )
    .expect("Ostern ist ein gültiger Tag")
}

/// Kürzel der Bundesländer, wie sie in der Einstellung `kalender.bundesland` stehen.
pub const BUNDESLAENDER: [(&str, &str); 16] = [
    ("BW", "Baden-Württemberg"),
    ("BY", "Bayern"),
    ("BE", "Berlin"),
    ("BB", "Brandenburg"),
    ("HB", "Bremen"),
    ("HH", "Hamburg"),
    ("HE", "Hessen"),
    ("MV", "Mecklenburg-Vorpommern"),
    ("NI", "Niedersachsen"),
    ("NW", "Nordrhein-Westfalen"),
    ("RP", "Rheinland-Pfalz"),
    ("SL", "Saarland"),
    ("SN", "Sachsen"),
    ("ST", "Sachsen-Anhalt"),
    ("SH", "Schleswig-Holstein"),
    ("TH", "Thüringen"),
];

/// Gesetzliche Feiertage eines Jahres im Bundesland (Kürzel wie „NI“), nach Datum sortiert.
/// Unbekanntes Kürzel: nur die bundesweiten Feiertage.
///
/// Vereinfachungen: Feiertage, die nur in einzelnen Gemeinden gelten, zählen nicht
/// (Fronleichnam in Teilen von Sachsen und Thüringen, Augsburger Friedensfest).
/// Mariä Himmelfahrt gilt in Bayern in den meisten Gemeinden und zählt deshalb für ganz Bayern.
pub fn feiertage(jahr: i32, bundesland: &str) -> Vec<(Tag, &'static str)> {
    let land = bundesland.trim().to_uppercase();
    let land = land.as_str();
    let fest = |monat: Month, tag: u8| {
        Date::from_calendar_date(jahr, monat, tag).expect("fester Feiertag")
    };
    let ostern = ostersonntag(jahr);
    let mut liste = vec![
        (fest(Month::January, 1), "Neujahr"),
        (ostern - Duration::days(2), "Karfreitag"),
        (ostern + Duration::days(1), "Ostermontag"),
        (fest(Month::May, 1), "Tag der Arbeit"),
        (ostern + Duration::days(39), "Christi Himmelfahrt"),
        (ostern + Duration::days(50), "Pfingstmontag"),
        (fest(Month::October, 3), "Tag der Deutschen Einheit"),
        (fest(Month::December, 25), "1. Weihnachtstag"),
        (fest(Month::December, 26), "2. Weihnachtstag"),
    ];
    if ["BW", "BY", "ST"].contains(&land) {
        liste.push((fest(Month::January, 6), "Heilige Drei Könige"));
    }
    if ["BE", "MV"].contains(&land) {
        liste.push((fest(Month::March, 8), "Internationaler Frauentag"));
    }
    if ["BW", "BY", "HE", "NW", "RP", "SL"].contains(&land) {
        liste.push((ostern + Duration::days(60), "Fronleichnam"));
    }
    if ["BY", "SL"].contains(&land) {
        liste.push((fest(Month::August, 15), "Mariä Himmelfahrt"));
    }
    if land == "TH" {
        liste.push((fest(Month::September, 20), "Weltkindertag"));
    }
    if ["BB", "HB", "HH", "MV", "NI", "SN", "ST", "SH", "TH"].contains(&land) {
        liste.push((fest(Month::October, 31), "Reformationstag"));
    }
    if ["BW", "BY", "NW", "RP", "SL"].contains(&land) {
        liste.push((fest(Month::November, 1), "Allerheiligen"));
    }
    if land == "SN" {
        // Mittwoch vor dem 23. November
        let mut tag = fest(Month::November, 22);
        while tag.weekday() != Weekday::Wednesday {
            tag -= Duration::days(1);
        }
        liste.push((tag, "Buß- und Bettag"));
    }
    liste.sort();
    liste
}

/// Name des Feiertags, falls der Tag im Bundesland einer ist.
pub fn feiertag(tag: Tag, bundesland: &str) -> Option<&'static str> {
    feiertage(tag.year(), bundesland)
        .into_iter()
        .find(|(t, _)| *t == tag)
        .map(|(_, name)| name)
}

/// Arbeitet die Bank an diesem Tag? Nicht am Wochenende, nicht an Feiertagen des Bundeslands
/// und – wie bei deutschen Banken üblich – nicht am 24.12. und 31.12.
pub fn ist_bankarbeitstag(tag: Tag, bundesland: &str) -> bool {
    if matches!(tag.weekday(), Weekday::Saturday | Weekday::Sunday) {
        return false;
    }
    if tag.month() == Month::December && (tag.day() == 24 || tag.day() == 31) {
        return false;
    }
    feiertag(tag, bundesland).is_none()
}

/// Der nächste Bankarbeitstag nach diesem Tag.
pub fn naechster_bankarbeitstag(tag: Tag, bundesland: &str) -> Tag {
    let mut t = tag + Duration::days(1);
    while !ist_bankarbeitstag(t, bundesland) {
        t += Duration::days(1);
    }
    t
}

/// Spätester Tag für den Auftrag einer Überweisung, damit das Geld am Tag `faellig` da ist:
/// ein Bankarbeitstag, dessen folgender Bankarbeitstag nicht nach `faellig` liegt.
pub fn spaetester_auftrag(faellig: Tag, bundesland: &str) -> Tag {
    let mut t = faellig - Duration::days(1);
    while !(ist_bankarbeitstag(t, bundesland) && naechster_bankarbeitstag(t, bundesland) <= faellig)
    {
        t -= Duration::days(1);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn monate_rechnen_ueber_den_jahreswechsel() {
        let nov = Monat::lesen("2026-11").unwrap();
        assert_eq!(nov.titel(), "November 2026");
        assert_eq!(nov.plus(2).text(), "2027-01");
        assert_eq!(nov.plus(-11).text(), "2025-12");
        assert_eq!(nov.plus(14).abstand(nov), 14);
        assert_eq!(
            Monat::lesen("2027-02").unwrap().tag(31),
            date!(2027 - 02 - 28)
        );
        assert_eq!(
            Monat::lesen("2028-02").unwrap().letzter(),
            date!(2028 - 02 - 29)
        );
        assert_eq!(Monat::lesen("2026-13"), None);
    }

    #[test]
    fn ostern() {
        assert_eq!(ostersonntag(2024), date!(2024 - 03 - 31));
        assert_eq!(ostersonntag(2025), date!(2025 - 04 - 20));
        assert_eq!(ostersonntag(2026), date!(2026 - 04 - 05));
        assert_eq!(ostersonntag(2027), date!(2027 - 03 - 28));
        assert_eq!(ostersonntag(2038), date!(2038 - 04 - 25));
    }
}
