//! Beispielhaushalt: Ergänzungen von Schritt 10 · R (Berichte und Budget-Hochrechnung).
//! Nur erfundene Daten.
//!
//! Im gewöhnlichen Beispielhaushalt (fester Tag 30.11.2026) ist der Monatsbericht über den Oktober
//! schon gelesen – so kommt kein Punkt in „Zu erledigen“ dazu und kein Kontostand ändert sich.
//!
//! Das Szenario „Dezember“ ([`dezember`], nur Vorschau: `&szenario=dezember`) spielt den
//! 16.12.2026: Der Monatsbericht über den November ist neu und ungelesen, das Budget
//! „Lebensmittel“ wird bei diesem Tempo überschritten, und der Jahresrückblick 2026 hat ein
//! vollständiges Vorjahr zum Vergleichen. Dafür bekommt eine Kopie des Beispielhaushalts das
//! erfundene Jahr aus [`super::vorjahr`] (Oktober 2025 bis September 2026), davor noch Januar bis
//! September 2025 nach demselben Muster und danach die ersten sechzehn Tage des Dezembers 2026.

use super::vorjahr;
use super::{GEM, KK, UMSAETZE};
use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::Month;
use time::macros::date;

/// „Heute“ im Szenario „Dezember“.
pub const HEUTE_DEZEMBER: Tag = date!(2026 - 12 - 16);
/// Beginn aller Konten im Szenario: Das Jahr 2025 ist damit vollständig.
pub const BEGINN_DEZEMBER: Tag = date!(2024 - 12 - 31);
/// Was im Dezember 2024 auf der Kreditkarte aufgelaufen ist (im Januar 2025 ausgeglichen).
const KK_DEZEMBER_2024: i64 = 28_000;

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    // Der Bericht über den Oktober entstand Anfang November und wurde am Tag darauf gelesen.
    h.conn.execute(
        "INSERT INTO bericht(art, zeitraum, erstellt, geoeffnet)
         VALUES ('monat', '2026-10', '2026-11-01', '2026-11-02')",
        [],
    )?;
    Ok(())
}

struct Neu {
    konto: usize,
    tag: Tag,
    cent: i64,
    gegenpartei: String,
    zweck: String,
    kategorie: String,
    stufe: Stufe,
}

fn monatstext(jahr: i32, monat: u8) -> String {
    format!("{monat:02}/{jahr}")
}

fn zweck_fuer(zweck: &str, jahr: i32, monat: u8) -> String {
    zweck.replace("10/2026", &monatstext(jahr, monat)).replace(
        "Oktober",
        crate::plan::kalender::Monat { jahr, monat }.name(),
    )
}

/// Januar bis September 2025 nach dem Muster des Oktobers 2026; Alltagsausgaben 84 bis 104 % –
/// im Schnitt etwas niedriger als 2026, damit der Vorjahresvergleich etwas zeigt.
fn jahr_2025() -> Vec<Neu> {
    let muster = vorjahr::muster();
    let mut alle = Vec::new();
    let mut kk_vormonat = KK_DEZEMBER_2024;
    for monat in 1..=9u8 {
        let m = Month::try_from(monat).expect("Monat 1–9");
        let letzter = m.length(2025);
        let (vj, vm) = if monat == 1 {
            (2024, 12)
        } else {
            (2025, monat - 1)
        };
        let tag = Tag::from_calendar_date(2025, m, 5).expect("gültiger Tag");
        alle.push(Neu {
            konto: GEM,
            tag,
            cent: -kk_vormonat,
            gegenpartei: "Consors Finanz".into(),
            zweck: format!("Kreditkartenabrechnung {}", monatstext(vj, vm)),
            kategorie: "Umbuchung".into(),
            stufe: Stufe::Nachgewiesen,
        });
        alle.push(Neu {
            konto: KK,
            tag,
            cent: kk_vormonat,
            gegenpartei: "Gemeinschaftskonto".into(),
            zweck: format!("Ausgleich Abrechnung {}", monatstext(vj, vm)),
            kategorie: "Umbuchung".into(),
            stufe: Stufe::Nachgewiesen,
        });
        let mut kk_monat = 0;
        for (n, (konto, t, cent, gegen, zweck, kat)) in muster.iter().enumerate() {
            let cent = if vorjahr::SCHWANKEND.contains(kat) {
                cent * (84 + ((n as i64 * 5 + monat as i64 * 7) % 21)) / 100
            } else {
                *cent
            };
            if *konto == KK {
                kk_monat -= cent;
            }
            alle.push(Neu {
                konto: *konto,
                tag: Tag::from_calendar_date(2025, m, (*t).min(letzter)).expect("gültiger Tag"),
                cent,
                gegenpartei: (*gegen).into(),
                zweck: zweck_fuer(zweck, 2025, monat),
                kategorie: (*kat).into(),
                stufe: Stufe::Nachgewiesen,
            });
        }
        kk_vormonat = kk_monat;
    }
    // Eine größere Anschaffung im Sommer 2025.
    alle.push(Neu {
        konto: GEM,
        tag: date!(2025 - 07 - 18),
        cent: -120_000,
        gegenpartei: "Reisebüro Beispiel".into(),
        zweck: "Sommerurlaub an der Ostsee".into(),
        kategorie: "Freizeit".into(),
        stufe: Stufe::Nachgewiesen,
    });
    alle
}

/// Die ersten sechzehn Tage des Dezembers 2026 nach dem Muster des Oktobers; die Einkäufe im
/// Supermarkt fallen vor den Feiertagen höher aus (120 %).
fn dezember_2026() -> Vec<Neu> {
    let mut alle = Vec::new();
    // Ausgleich der Kreditkarte für den November (wie am 05.10. und 05.11.).
    let kk_november: i64 = UMSAETZE
        .iter()
        .filter(|(konto, tag, cent, ..)| *konto == KK && tag.starts_with("2026-11-") && *cent < 0)
        .map(|(_, _, cent, ..)| -*cent)
        .sum();
    let tag = date!(2026 - 12 - 04);
    alle.push(Neu {
        konto: GEM,
        tag,
        cent: -kk_november,
        gegenpartei: "Consors Finanz".into(),
        zweck: "Kreditkartenabrechnung 11/2026".into(),
        kategorie: "Umbuchung".into(),
        stufe: Stufe::Gebucht,
    });
    alle.push(Neu {
        konto: KK,
        tag,
        cent: kk_november,
        gegenpartei: "Gemeinschaftskonto".into(),
        zweck: "Ausgleich Abrechnung 11/2026".into(),
        kategorie: "Umbuchung".into(),
        stufe: Stufe::Gebucht,
    });
    // Weihnachtsgeld und die jährliche Kfz-Versicherung (beide erfunden).
    for (konto, tag, cent, gegen, zweck, kat) in [
        (
            super::TOM,
            date!(2026 - 12 - 01),
            180_000,
            "Muster GmbH",
            "Weihnachtsgeld 2026",
            "Gehalt",
        ),
        (
            GEM,
            date!(2026 - 12 - 15),
            -41_280,
            "Versicherung Muster AG",
            "Kfz-Versicherung 2027",
            "Versicherungen",
        ),
    ] {
        alle.push(Neu {
            konto,
            tag,
            cent,
            gegenpartei: gegen.into(),
            zweck: zweck.into(),
            kategorie: kat.into(),
            stufe: Stufe::Gebucht,
        });
    }
    for (konto, t, cent, gegen, zweck, kat) in vorjahr::muster() {
        if t > HEUTE_DEZEMBER.day() {
            continue;
        }
        let haushaltsgeld = zweck == "Umbuchung Haushaltsgeld";
        // Tom überweist sein Haushaltsgeld ab Dezember erst nach dem Gehalt (am 28.).
        if haushaltsgeld && (gegen == "Girokonto Tom" || konto == super::TOM) {
            continue;
        }
        let cent = if kat == "Lebensmittel" && konto == GEM {
            cent * 120 / 100
        } else if haushaltsgeld {
            // Lena überweist ab Dezember 1.000,00 € (wie im Plan).
            100_000 * cent.signum()
        } else {
            cent
        };
        alle.push(Neu {
            konto,
            tag: Tag::from_calendar_date(2026, Month::December, t).expect("gültiger Tag"),
            cent,
            gegenpartei: gegen.into(),
            zweck: zweck_fuer(zweck, 2026, 12),
            kategorie: kat.into(),
            stufe: Stufe::Gebucht,
        });
    }
    alle
}

/// Macht aus einem frisch angelegten Beispielhaushalt das Szenario „Dezember“ und gibt dessen
/// „heute“ zurück. Die Kontostände am 30.11.2026 bleiben die des Beispielhaushalts.
pub fn dezember(h: &Haushalt) -> Ergebnis<Tag> {
    vorjahr::ergaenzen(h)?;
    let schritt = h.schritt()?;
    let ids: Vec<i64> = {
        let mut stmt = h.conn.prepare("SELECT id FROM konto ORDER BY id")?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut neue = Vec::new();
    let mut buchen = |liste: Vec<Neu>| -> Ergebnis<Vec<i64>> {
        let mut summe = vec![0i64; ids.len()];
        for u in liste {
            summe[u.konto] += u.cent;
            neue.push(buchungen::umsatz_erfassen(
                h,
                &NeuerUmsatz {
                    konto_id: ids[u.konto],
                    datum: u.tag,
                    betrag: Cent::new(u.cent),
                    gegenpartei: &u.gegenpartei,
                    verwendungszweck: &u.zweck,
                    stufe: u.stufe,
                    quelle: "beispiel",
                    kategorie: Some(&u.kategorie),
                },
            )?);
        }
        Ok(summe)
    };
    // Gleiche Stände ab dem 30.09.2025: Der neue Anfangssaldo ist der alte minus das Jahr 2025.
    let summe = buchen(jahr_2025())?;
    for (i, id) in ids.iter().enumerate() {
        h.conn.execute(
            "UPDATE konto SET anfangsdatum = ?1, anfangssaldo_cent = anfangssaldo_cent - ?2
             WHERE id = ?3 AND anfangsdatum = ?4",
            params![
                datum::iso(BEGINN_DEZEMBER),
                summe[i],
                id,
                datum::iso(vorjahr::BEGINN)
            ],
        )?;
    }
    buchen(dezember_2026())?;
    crate::kategorien::nach_dem_buchen(h, &neue)?;
    crate::plan::abgleich::abgleichen(h, None)?;
    crate::plan::festen_tag_setzen(h, HEUTE_DEZEMBER)?;
    schritt.commit()?;
    Ok(HEUTE_DEZEMBER)
}
