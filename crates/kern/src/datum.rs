//! Kalendertage. Gespeichert wird ISO (2026-11-30), angezeigt deutsch (30.11.2026).

use time::{Date, Month, macros::format_description};

pub type Tag = Date;

pub fn anzeigen(tag: Tag) -> String {
    format!("{:02}.{:02}.{}", tag.day(), tag.month() as u8, tag.year())
}

/// Kurzform ohne Jahr: „30.11.“
pub fn anzeigen_kurz(tag: Tag) -> String {
    format!("{:02}.{:02}.", tag.day(), tag.month() as u8)
}

pub fn iso(tag: Tag) -> String {
    tag.format(format_description!("[year]-[month]-[day]"))
        .expect("Datum lässt sich immer formatieren")
}

/// Liest ISO („2026-11-30“) oder deutsch („30.11.2026“).
pub fn lesen(text: &str) -> Option<Tag> {
    let t = text.trim();
    if let Ok(d) = Date::parse(t, format_description!("[year]-[month]-[day]")) {
        return Some(d);
    }
    let teile: Vec<&str> = t.split('.').collect();
    if teile.len() == 3 {
        let tag: u8 = teile[0].parse().ok()?;
        let monat: u8 = teile[1].parse().ok()?;
        let jahr: i32 = teile[2].parse().ok()?;
        return Date::from_calendar_date(jahr, Month::try_from(monat).ok()?, tag).ok();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn formate() {
        assert_eq!(anzeigen(date!(2026 - 11 - 30)), "30.11.2026");
        assert_eq!(anzeigen(date!(2026 - 01 - 05)), "05.01.2026");
        assert_eq!(anzeigen_kurz(date!(2026 - 01 - 05)), "05.01.");
        assert_eq!(iso(date!(2026 - 01 - 05)), "2026-01-05");
        assert_eq!(lesen("2026-11-30"), Some(date!(2026 - 11 - 30)));
        assert_eq!(lesen("30.11.2026"), Some(date!(2026 - 11 - 30)));
        assert_eq!(lesen("31.02.2026"), None);
        assert_eq!(lesen("Montag"), None);
    }
}
