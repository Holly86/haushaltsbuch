//! Szenario „Vorjahr“ für Vorschau und Bildvergleich: eine Kopie des Beispielhaushalts, deren
//! Konten schon am 30.09.2025 beginnen. Die zwölf Monate davor (Oktober 2025 bis September 2026)
//! sind erfunden – nach dem Muster des Oktobers 2026, mit leicht schwankenden Alltagsausgaben,
//! Monatsangaben im Verwendungszweck und ein paar größeren Anschaffungen. So lassen sich der
//! Vorjahresvergleich (November 2026 gegen November 2025) und „Dieses Jahr“ mit fast vollem Jahr
//! zeigen; vor dem 30.09.2025 bleibt das Vorjahr ehrlich leer.
//!
//! Die Anfangssalden werden so zurückgerechnet, dass jeder Kontostand ab dem 30.09.2026 genau
//! derselbe ist wie im Beispielhaushalt – die Zahlen ab Oktober 2026 ändern sich nicht. Nur für
//! die Vorschau (`vorschau_daten`), nie im gewöhnlichen Beispielhaushalt.

use super::{GEM, KK, LENA, TOM, UMSAETZE};
use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::Month;
use time::macros::date;

/// Neuer Beginn aller Konten.
pub const BEGINN: Tag = date!(2025 - 09 - 30);
/// Bisheriger Beginn (Beispielhaushalt).
const BISHER: Tag = date!(2026 - 09 - 30);
/// Was im September 2025 auf der Kreditkarte aufgelaufen ist (im Oktober 2025 ausgeglichen).
const KK_SEPTEMBER_2025: i64 = 30_000;
/// Stand der Kreditkarte am 30.09.2026 im Beispielhaushalt: die Ausgaben des Septembers 2026.
const KK_SEPTEMBER_2026: i64 = 40_218;

/// Alltagsausgaben schwanken von Monat zu Monat (88 bis 112 % des Oktobers 2026).
pub(super) const SCHWANKEND: &[&str] = &[
    "Lebensmittel",
    "Freizeit",
    "Haushalt",
    "Mobilität",
    "Persönliches",
];

/// Größere Anschaffungen im erfundenen Jahr: (Konto, Tag, Cent, Gegenpartei, Zweck, Kategorie).
const EINMALIG: &[(usize, &str, i64, &str, &str, &str)] = &[
    (
        KK,
        "2025-10-24",
        -64_900,
        "Elektronikmarkt Beispiel",
        "Waschmaschine",
        "Haushalt",
    ),
    (
        GEM,
        "2025-11-12",
        -45_000,
        "Hausverwaltung Beispiel",
        "Nebenkosten Nachzahlung 2024",
        "Wohnen",
    ),
    (
        KK,
        "2025-12-12",
        -38_500,
        "Onlineshop",
        "Weihnachtsgeschenke",
        "Kinder",
    ),
    (
        GEM,
        "2025-12-19",
        -60_000,
        "Möbelhaus Beispiel",
        "Kinderzimmer",
        "Haushalt",
    ),
    (
        TOM,
        "2026-01-15",
        -42_000,
        "Fahrradladen Speiche",
        "Fahrrad Inspektion und Reifen",
        "Mobilität",
    ),
    (
        GEM,
        "2026-02-20",
        -39_000,
        "Zahnarztpraxis Beispiel",
        "Rechnung Zahnersatz",
        "Gesundheit",
    ),
    (
        TOM,
        "2026-03-09",
        -91_000,
        "Autowerkstatt Beispiel",
        "Inspektion und Bremsen",
        "Mobilität",
    ),
    (
        LENA,
        "2026-04-11",
        -48_000,
        "Modehaus Beispiel",
        "Frühjahrskleidung Kinder",
        "Kinder",
    ),
    (
        GEM,
        "2026-05-16",
        -120_000,
        "Möbelhaus Beispiel",
        "Sofa",
        "Haushalt",
    ),
    (
        LENA,
        "2026-06-06",
        -55_000,
        "Reisebüro Beispiel",
        "Anzahlung Sommerurlaub",
        "Freizeit",
    ),
    (
        GEM,
        "2026-07-27",
        -180_000,
        "Ferienwohnung Ostsee Beispiel",
        "Sommerurlaub",
        "Freizeit",
    ),
    (
        TOM,
        "2026-08-14",
        -38_000,
        "Elektronikmarkt Beispiel",
        "Laptop Schule",
        "Kinder",
    ),
    (
        LENA,
        "2026-09-05",
        -62_000,
        "Schulbedarf Beispiel",
        "Einschulung und Ranzen",
        "Kinder",
    ),
    (
        GEM,
        "2026-03-25",
        -150_000,
        "Autohaus Beispiel",
        "Winterreifen und Zulassung",
        "Mobilität",
    ),
    (
        GEM,
        "2026-06-24",
        -140_000,
        "Reisebüro Beispiel",
        "Restzahlung Sommerurlaub",
        "Freizeit",
    ),
];

/// Der Oktober 2026 ohne die Umsätze, die das Szenario selbst bildet (Ausgleich der Kreditkarte)
/// oder weglässt (Sparen aufs Tagesgeld und Lenas Sparrate gab es im erfundenen Jahr noch nicht).
pub(super) fn muster() -> Vec<(usize, u8, i64, &'static str, &'static str, &'static str)> {
    UMSAETZE
        .iter()
        .filter(|(_, tag, ..)| tag.starts_with("2026-10-"))
        .filter(|(_, _, _, gegen, zweck, ..)| {
            !zweck.starts_with("Kreditkartenabrechnung")
                && !zweck.starts_with("Ausgleich Abrechnung")
                && *zweck != "Dauerauftrag Sparen"
                && *zweck != "Sparrate"
                && *gegen != "Openbank Tagesgeld"
        })
        .map(|(konto, tag, cent, gegen, zweck, _, kat)| {
            let t: u8 = tag[8..].parse().expect("Tag im Muster");
            (*konto, t, *cent, *gegen, *zweck, *kat)
        })
        .collect()
}

fn monatstext(jahr: i32, monat: u8) -> String {
    format!("{monat:02}/{jahr}")
}

fn vormonat(jahr: i32, monat: u8) -> (i32, u8) {
    if monat == 1 {
        (jahr - 1, 12)
    } else {
        (jahr, monat - 1)
    }
}

struct Neu {
    konto: usize,
    tag: Tag,
    cent: i64,
    gegenpartei: String,
    zweck: String,
    kategorie: String,
}

/// Alle erfundenen Umsätze vom 01.10.2025 bis 30.09.2026.
fn umsaetze() -> Vec<Neu> {
    let muster = muster();
    let mut alle = Vec::new();
    let mut kk_vormonat = KK_SEPTEMBER_2025;
    for i in 0..12u8 {
        let (jahr, monat) = if i < 3 { (2025, 10 + i) } else { (2026, i - 2) };
        let m = Month::try_from(monat).expect("Monat 1–12");
        let letzter = m.length(jahr);
        let (vj, vm) = vormonat(jahr, monat);
        let mut kk_monat = 0;
        // Ausgleich der Kreditkarte für den Vormonat (wie am 05.10.2026).
        let tag = Tag::from_calendar_date(jahr, m, 5).expect("gültiger Tag");
        alle.push(Neu {
            konto: GEM,
            tag,
            cent: -kk_vormonat,
            gegenpartei: "Consors Finanz".into(),
            zweck: format!("Kreditkartenabrechnung {}", monatstext(vj, vm)),
            kategorie: "Umbuchung".into(),
        });
        alle.push(Neu {
            konto: KK,
            tag,
            cent: kk_vormonat,
            gegenpartei: "Gemeinschaftskonto".into(),
            zweck: format!("Ausgleich Abrechnung {}", monatstext(vj, vm)),
            kategorie: "Umbuchung".into(),
        });
        for (n, (konto, t, cent, gegen, zweck, kat)) in muster.iter().enumerate() {
            let tag = Tag::from_calendar_date(jahr, m, (*t).min(letzter)).expect("gültiger Tag");
            let cent = if SCHWANKEND.contains(kat) {
                // Ganzzahlig in Cent: 88 … 112 Prozent, je Zeile und Monat anders.
                let prozent = 88 + ((n as i64 * 7 + i as i64 * 5) % 25);
                cent * prozent / 100
            } else {
                *cent
            };
            if *konto == KK {
                kk_monat -= cent;
            }
            alle.push(Neu {
                konto: *konto,
                tag,
                cent,
                gegenpartei: (*gegen).into(),
                zweck: zweck.replace("10/2026", &monatstext(jahr, monat)).replace(
                    "Oktober",
                    crate::plan::kalender::Monat { jahr, monat }.name(),
                ),
                kategorie: (*kat).into(),
            });
        }
        for (konto, t, cent, gegen, zweck, kat) in EINMALIG {
            let tag = datum::lesen(t).expect("gültiger Tag");
            if tag.year() == jahr && u8::from(tag.month()) == monat {
                if *konto == KK {
                    kk_monat -= cent;
                }
                alle.push(Neu {
                    konto: *konto,
                    tag,
                    cent: *cent,
                    gegenpartei: (*gegen).into(),
                    zweck: (*zweck).into(),
                    kategorie: (*kat).into(),
                });
            }
        }
        // Im September 2026 läuft genau auf, was am 05.10.2026 ausgeglichen wird.
        if (jahr, monat) == (2026, 9) && kk_monat < KK_SEPTEMBER_2026 {
            alle.push(Neu {
                konto: KK,
                tag: date!(2026 - 09 - 22),
                cent: kk_monat - KK_SEPTEMBER_2026,
                gegenpartei: "Onlineshop".into(),
                zweck: "Bestellung".into(),
                kategorie: "Haushalt".into(),
            });
            kk_monat = KK_SEPTEMBER_2026;
        }
        kk_vormonat = kk_monat;
    }
    alle
}

/// Ergänzt einen frisch angelegten Beispielhaushalt um das erfundene Vorjahr.
pub fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let schritt = h.schritt()?;
    let ids: Vec<i64> = {
        let mut stmt = h.conn.prepare("SELECT id FROM konto ORDER BY id")?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut neue = Vec::new();
    let mut summe = vec![0i64; ids.len()];
    for u in umsaetze() {
        summe[u.konto] += u.cent;
        neue.push(buchungen::umsatz_erfassen(
            h,
            &NeuerUmsatz {
                konto_id: ids[u.konto],
                datum: u.tag,
                betrag: Cent::new(u.cent),
                gegenpartei: &u.gegenpartei,
                verwendungszweck: &u.zweck,
                stufe: Stufe::Nachgewiesen,
                quelle: "beispiel",
                kategorie: Some(&u.kategorie),
            },
        )?);
    }
    // Gleiche Stände ab dem 30.09.2026: Der neue Anfangssaldo ist der alte minus das erfundene Jahr.
    for (i, id) in ids.iter().enumerate() {
        h.conn.execute(
            "UPDATE konto SET anfangsdatum = ?1, anfangssaldo_cent = anfangssaldo_cent - ?2
             WHERE id = ?3 AND anfangsdatum = ?4",
            params![datum::iso(BEGINN), summe[i], id, datum::iso(BISHER)],
        )?;
    }
    crate::kategorien::nach_dem_buchen(h, &neue)?;
    schritt.commit()?;
    Ok(())
}
