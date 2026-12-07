//! Fristen eines Kaufs: Rückgabe (Widerruf, nur online), Beweislastumkehr, Gewährleistung,
//! Herstellergarantie. Jede Frist hat ihr Enddatum und einen Rechenweg in Sätzen.
//!
//! Zählweise (einfach erklärt, keine Rechtsberatung):
//! - Fristen beginnen mit der **Übergabe** der Ware (Lieferdatum, sonst Kaufdatum), die
//!   Herstellergarantie mit dem **Kaufdatum** (so steht es auf den meisten Garantiescheinen).
//! - Der Tag der Übergabe zählt nicht mit. Eine Frist in Tagen endet am letzten Tag;
//!   eine Frist in Monaten am Tag mit derselben Zahl – gibt es den nicht (31. → Februar),
//!   am letzten Tag des Monats.
//! - Endet die Rückgabefrist an einem Samstag, Sonntag oder Feiertag, reicht der nächste
//!   Werktag (die Rückgabe ist eine Erklärung). Bei Gewährleistung und Garantie verschiebt das
//!   Programm nichts – es zeigt lieber den früheren Tag.

use crate::datum::{self, Tag};
use crate::plan::kalender;
use time::{Duration, Month, Weekday};

pub const WIDERRUF_TAGE: i64 = 14;
pub const BEWEISLAST_MONATE: u32 = 12;
pub const GEWAEHRLEISTUNG_MONATE: u32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FristArt {
    Widerruf,
    Beweislastumkehr,
    Gewaehrleistung,
    Garantie,
}

impl FristArt {
    pub fn kennung(self) -> &'static str {
        match self {
            FristArt::Widerruf => "widerruf",
            FristArt::Beweislastumkehr => "beweislast",
            FristArt::Gewaehrleistung => "gewaehrleistung",
            FristArt::Garantie => "garantie",
        }
    }

    /// Kurzname für Listen, z. B. „Rückgabe“.
    pub fn kurz(self) -> &'static str {
        match self {
            FristArt::Widerruf => "Rückgabe",
            FristArt::Beweislastumkehr => "Beweislastumkehr",
            FristArt::Gewaehrleistung => "Gewährleistung",
            FristArt::Garantie => "Herstellergarantie",
        }
    }
}

/// Was die Fristen eines Kaufs bestimmt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KaufFakten {
    pub kaufdatum: Tag,
    pub lieferdatum: Option<Tag>,
    pub online: bool,
    pub garantie_monate: Option<u32>,
}

impl KaufFakten {
    pub fn uebergabe(&self) -> Tag {
        self.lieferdatum.unwrap_or(self.kaufdatum)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frist {
    pub art: FristArt,
    /// z. B. „Rückgabe (online, 14 Tage)“.
    pub titel: String,
    /// Letzter Tag der Frist (einschließlich). Fehlt, wenn die Frist nicht gilt.
    pub ende: Option<Tag>,
    /// Warum sie nicht gilt, z. B. „im Laden gekauft“ oder „kein Garantieschein“.
    pub gilt_nicht: Option<String>,
    pub rechenweg: Vec<String>,
}

fn tage_im_monat(jahr: i32, monat: Month) -> u8 {
    monat.length(jahr)
}

/// Gleicher Tag `monate` Monate später; gibt es ihn nicht, der letzte Tag jenes Monats.
pub fn monate_spaeter(tag: Tag, monate: u32) -> Tag {
    let gesamt = tag.year() * 12 + (tag.month() as i32 - 1) + monate as i32;
    let jahr = gesamt.div_euclid(12);
    let monat = Month::try_from((gesamt.rem_euclid(12) + 1) as u8).expect("Monat 1–12");
    let t = tag.day().min(tage_im_monat(jahr, monat));
    Tag::from_calendar_date(jahr, monat, t).expect("gültiger Tag")
}

/// Ist das ein Werktag für eine Erklärung? Nicht Samstag, Sonntag oder Feiertag im Bundesland.
fn ist_werktag(tag: Tag, bundesland: &str) -> bool {
    !matches!(tag.weekday(), Weekday::Saturday | Weekday::Sunday)
        && kalender::feiertag(tag, bundesland).is_none()
}

fn wochentag(tag: Tag) -> &'static str {
    match tag.weekday() {
        Weekday::Monday => "Montag",
        Weekday::Tuesday => "Dienstag",
        Weekday::Wednesday => "Mittwoch",
        Weekday::Thursday => "Donnerstag",
        Weekday::Friday => "Freitag",
        Weekday::Saturday => "Samstag",
        Weekday::Sunday => "Sonntag",
    }
}

fn monate_text(n: u32) -> String {
    if n == 1 {
        "1 Monat".into()
    } else if n.is_multiple_of(12) && n >= 24 {
        format!("{n} Monate ({} Jahre)", n / 12)
    } else if n == 12 {
        "12 Monate (1 Jahr)".into()
    } else {
        format!("{n} Monate")
    }
}

/// „3 Jahre“, „1 Jahr“ oder „18 Monate“.
fn dauer_kurz(n: u32) -> String {
    match n {
        12 => "1 Jahr".into(),
        n if n.is_multiple_of(12) => format!("{} Jahre", n / 12),
        1 => "1 Monat".into(),
        n => format!("{n} Monate"),
    }
}

fn monatsfrist(beginn: Tag, monate: u32, beginn_text: &str) -> (Tag, Vec<String>) {
    let ende = monate_spaeter(beginn, monate);
    let mut weg = vec![
        format!("{beginn_text} am {}", datum::anzeigen(beginn)),
        format!("+ {} → {}", monate_text(monate), datum::anzeigen(ende)),
    ];
    if ende.day() != beginn.day() {
        weg.push(format!(
            "Den {}. gibt es im {} nicht: Die Frist endet am letzten Tag des Monats.",
            beginn.day(),
            monatsname(ende.month())
        ));
    }
    (ende, weg)
}

fn monatsname(m: Month) -> &'static str {
    match m {
        Month::January => "Januar",
        Month::February => "Februar",
        Month::March => "März",
        Month::April => "April",
        Month::May => "Mai",
        Month::June => "Juni",
        Month::July => "Juli",
        Month::August => "August",
        Month::September => "September",
        Month::October => "Oktober",
        Month::November => "November",
        Month::December => "Dezember",
    }
}

/// Alle vier Fristen eines Kaufs, in fester Reihenfolge.
pub fn berechnen(k: &KaufFakten, bundesland: &str) -> Vec<Frist> {
    let uebergabe = k.uebergabe();
    let uebergabe_text = if k.lieferdatum.is_some_and(|l| l != k.kaufdatum) {
        "Lieferung"
    } else {
        "Übergabe"
    };
    let mut liste = Vec::new();

    // Rückgabe (Widerruf): nur bei Käufen im Internet, per Telefon oder Katalog.
    liste.push(if k.online {
        let roh = uebergabe + Duration::days(WIDERRUF_TAGE);
        let mut weg = vec![
            format!("{uebergabe_text} am {}", datum::anzeigen(uebergabe)),
            format!("+ {WIDERRUF_TAGE} Tage → {}", datum::anzeigen(roh)),
        ];
        let mut ende = roh;
        while !ist_werktag(ende, bundesland) {
            ende += Duration::days(1);
        }
        if ende != roh {
            let grund = kalender::feiertag(roh, bundesland)
                .map(|f| format!("ein Feiertag ({f})"))
                .unwrap_or_else(|| format!("ein {}", wochentag(roh)));
            weg.push(format!(
                "Der {} ist {grund}: Es reicht der nächste Werktag, {} {}.",
                datum::anzeigen(roh),
                wochentag(ende),
                datum::anzeigen(ende)
            ));
        }
        Frist {
            art: FristArt::Widerruf,
            titel: "Rückgabe (online, 14 Tage)".into(),
            ende: Some(ende),
            gilt_nicht: None,
            rechenweg: weg,
        }
    } else {
        Frist {
            art: FristArt::Widerruf,
            titel: "Rückgabe (online, 14 Tage)".into(),
            ende: None,
            gilt_nicht: Some("im Laden gekauft".into()),
            rechenweg: vec![
                "Im Laden gekauft: Ein gesetzliches Rückgaberecht gibt es nur bei Käufen im Internet, am Telefon oder per Katalog. Manche Läden nehmen freiwillig zurück.".into(),
            ],
        }
    });

    let (ende, weg) = monatsfrist(uebergabe, BEWEISLAST_MONATE, uebergabe_text);
    liste.push(Frist {
        art: FristArt::Beweislastumkehr,
        titel: "Beweislastumkehr (12 Monate)".into(),
        ende: Some(ende),
        gilt_nicht: None,
        rechenweg: {
            let mut w = weg;
            w.push("Bis dahin wird vermutet, dass ein Mangel schon beim Kauf da war. Danach muss man es selbst zeigen.".into());
            w
        },
    });

    let (ende, weg) = monatsfrist(uebergabe, GEWAEHRLEISTUNG_MONATE, uebergabe_text);
    liste.push(Frist {
        art: FristArt::Gewaehrleistung,
        titel: "Gewährleistung (24 Monate)".into(),
        ende: Some(ende),
        gilt_nicht: None,
        rechenweg: {
            let mut w = weg;
            w.push(
                "So lange muss der Händler Mängel beheben, die schon beim Kauf angelegt waren."
                    .into(),
            );
            w
        },
    });

    liste.push(match k.garantie_monate.filter(|m| *m > 0) {
        Some(monate) => {
            let (ende, weg) = monatsfrist(k.kaufdatum, monate, "Kauf");
            Frist {
                art: FristArt::Garantie,
                titel: format!("Herstellergarantie ({})", dauer_kurz(monate)),
                ende: Some(ende),
                gilt_nicht: None,
                rechenweg: {
                    let mut w = weg;
                    w.push(
                        "Freiwillig vom Hersteller; die Bedingungen stehen auf dem Garantieschein."
                            .into(),
                    );
                    w
                },
            }
        }
        None => Frist {
            art: FristArt::Garantie,
            titel: "Herstellergarantie".into(),
            ende: None,
            gilt_nicht: Some("kein Schein".into()),
            rechenweg: vec!["Kein Garantieschein und keine Garantiedauer eingetragen.".into()],
        },
    });
    liste
}

/// Wie steht eine Frist heute? Text für die Pille und ob sie Achtung braucht.
/// `vorlauf`: so viele Tage vor dem Ende gilt sie als „bald“.
pub fn stand(frist: &Frist, heute: Tag, vorlauf: i64) -> (String, bool) {
    match (frist.ende, &frist.gilt_nicht) {
        (_, Some(grund)) => (grund.clone(), false),
        (Some(ende), None) => {
            let tage = (ende - heute).whole_days();
            if tage < 0 {
                ("abgelaufen".into(), false)
            } else if tage == 0 {
                ("endet heute".into(), true)
            } else if tage <= vorlauf {
                (
                    if tage == 1 {
                        "noch 1 Tag".into()
                    } else {
                        format!("noch {tage} Tage")
                    },
                    true,
                )
            } else {
                ("läuft".into(), false)
            }
        }
        (None, None) => ("–".into(), false),
    }
}

/// Schritt 9 · G: Was Gutschriften zum Kauf für die Rückgabe heißen. Ist der ganze Preis der
/// Zahlung erstattet, gilt der Gegenstand als zurückgegeben (die Rückgabefrist ist erledigt);
/// ein Teil erstattet heißt „teilweise erstattet“ – der Gegenstand bleibt, die Fristen auch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erstattet {
    Nichts,
    Teilweise,
    Ganz,
}

impl Erstattet {
    /// `bezahlt` und `erstattet` ohne Vorzeichen.
    pub fn aus(bezahlt: crate::geld::Cent, erstattet: crate::geld::Cent) -> Erstattet {
        if erstattet <= crate::geld::Cent::NULL {
            Erstattet::Nichts
        } else if erstattet >= bezahlt {
            Erstattet::Ganz
        } else {
            Erstattet::Teilweise
        }
    }

    /// Vermerk am Gegenstand, z. B. „teilweise erstattet“.
    pub fn vermerk(self) -> Option<&'static str> {
        match self {
            Erstattet::Nichts => None,
            Erstattet::Teilweise => Some("teilweise erstattet"),
            Erstattet::Ganz => Some("zurückgegeben"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn kauf(tag: Tag, online: bool) -> KaufFakten {
        KaufFakten {
            kaufdatum: tag,
            lieferdatum: None,
            online,
            garantie_monate: None,
        }
    }

    #[test]
    fn monate_an_monatsenden_und_im_schaltjahr() {
        assert_eq!(
            monate_spaeter(date!(2026 - 01 - 31), 1),
            date!(2026 - 02 - 28)
        );
        assert_eq!(
            monate_spaeter(date!(2028 - 01 - 31), 1),
            date!(2028 - 02 - 29)
        );
        assert_eq!(
            monate_spaeter(date!(2028 - 02 - 29), 12),
            date!(2029 - 02 - 28)
        );
        assert_eq!(
            monate_spaeter(date!(2028 - 02 - 29), 48),
            date!(2032 - 02 - 29)
        );
        assert_eq!(
            monate_spaeter(date!(2026 - 11 - 30), 3),
            date!(2027 - 02 - 28)
        );
        assert_eq!(
            monate_spaeter(date!(2026 - 12 - 15), 1),
            date!(2027 - 01 - 15)
        );
        assert_eq!(
            monate_spaeter(date!(2026 - 08 - 31), 24),
            date!(2028 - 08 - 31)
        );
    }

    #[test]
    fn widerruf_vierzehn_tage_und_wochenende() {
        // Mockup: geliefert Freitag 20.11.2026 → Freitag 04.12.2026
        let f = berechnen(&kauf(date!(2026 - 11 - 20), true), "NI");
        assert_eq!(f[0].ende, Some(date!(2026 - 12 - 04)));
        assert_eq!(f[0].rechenweg.len(), 2);
        // Samstag 21.11. → Samstag 05.12. → Montag 07.12.
        let f = berechnen(&kauf(date!(2026 - 11 - 21), true), "NI");
        assert_eq!(f[0].ende, Some(date!(2026 - 12 - 07)));
        assert!(
            f[0].rechenweg[2].contains("Samstag"),
            "{:?}",
            f[0].rechenweg
        );
        // Feiertag: 11.12. + 14 = 25.12. (1. Weihnachtstag, Freitag) → 26.12. Samstag → 28.12. Montag
        let f = berechnen(&kauf(date!(2026 - 12 - 11), true), "NI");
        assert_eq!(f[0].ende, Some(date!(2026 - 12 - 28)));
        assert!(f[0].rechenweg[2].contains("Weihnachtstag"));
        // Im Laden: keine gesetzliche Rückgabe
        let f = berechnen(&kauf(date!(2026 - 11 - 20), false), "NI");
        assert_eq!(f[0].ende, None);
        assert_eq!(f[0].gilt_nicht.as_deref(), Some("im Laden gekauft"));
    }

    #[test]
    fn gewaehrleistung_ab_lieferung_garantie_ab_kauf() {
        let k = KaufFakten {
            kaufdatum: date!(2026 - 11 - 23),
            lieferdatum: Some(date!(2026 - 11 - 28)),
            online: false,
            garantie_monate: Some(36),
        };
        let f = berechnen(&k, "NI");
        assert_eq!(f[1].ende, Some(date!(2027 - 11 - 28)));
        assert_eq!(f[2].ende, Some(date!(2028 - 11 - 28)));
        assert_eq!(f[3].ende, Some(date!(2029 - 11 - 23)));
        assert_eq!(f[3].titel, "Herstellergarantie (3 Jahre)");
        assert!(f[1].rechenweg[0].starts_with("Lieferung am 28.11.2026"));
        // Schaltjahr: Übergabe 29.02.2028
        let f = berechnen(&kauf(date!(2028 - 02 - 29), false), "NI");
        assert_eq!(f[1].ende, Some(date!(2029 - 02 - 28)));
        assert_eq!(f[2].ende, Some(date!(2030 - 02 - 28)));
        assert!(f[1].rechenweg[2].contains("letzten Tag"));
    }

    #[test]
    fn stand_heute_morgen_vorbei() {
        let f = &berechnen(&kauf(date!(2026 - 11 - 20), true), "NI")[0];
        assert_eq!(
            stand(f, date!(2026 - 11 - 30), 7),
            ("noch 4 Tage".into(), true)
        );
        assert_eq!(
            stand(f, date!(2026 - 12 - 03), 7),
            ("noch 1 Tag".into(), true)
        );
        assert_eq!(
            stand(f, date!(2026 - 12 - 04), 7),
            ("endet heute".into(), true)
        );
        assert_eq!(
            stand(f, date!(2026 - 12 - 05), 7),
            ("abgelaufen".into(), false)
        );
        assert_eq!(stand(f, date!(2026 - 11 - 21), 7), ("läuft".into(), false));
    }
}
