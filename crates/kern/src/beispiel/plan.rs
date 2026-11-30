//! Beispielhaushalt: Monatsplan von AP5 (siehe docs/PLAN-SCHRITT-1.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs ändern sich dadurch nicht –
//! ein Plan bucht nichts, er beschreibt nur, was erwartet wird.
//!
//! Der Plan passt zu den Beispielumsätzen von Oktober und November 2026. Ab Dezember gilt:
//! Tom überweist sein Haushaltsgeld erst nach dem Gehalt (28.), Lena überweist 1.000 € statt 1.702 €.
//! Dadurch wird das Girokonto von Tom Anfang Dezember knapp – das Beispiel für den Engpass.

use super::HEUTE;
use crate::geld::Cent;
use crate::plan::ruecklagen::{self, NeuerTopf, TopfArt};
use crate::plan::szenario::{self, AenderungEingabe, SzenarioEingabe};
use crate::plan::{self, Art, NeuerPlanposten, Rhythmus, Richtung};
use crate::{Ergebnis, Haushalt, prognose};
use rusqlite::params;
use time::macros::date;

use Richtung::{Ausgabe, Einnahme, Umbuchung};

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    plan::festen_tag_setzen(h, HEUTE)?;
    let konto = |name: &str| -> Ergebnis<i64> {
        Ok(h.conn
            .query_row("SELECT id FROM konto WHERE name = ?1", params![name], |r| {
                r.get(0)
            })?)
    };
    let person = |name: &str| -> Ergebnis<i64> {
        Ok(h.conn.query_row(
            "SELECT id FROM person WHERE name = ?1",
            params![name],
            |r| r.get(0),
        )?)
    };
    // Kategorien über ihre feste Kennung (legt AP3 an; fehlen sie noch, entstehen sie hier).
    let kategorie = |kennung: &str, name: &str, richtung: &str| {
        plan::kategorie_finden_oder_anlegen(h, kennung, name, richtung)
    };
    let gem = konto("Gemeinschaftskonto")?;
    let tom = konto("Girokonto Tom")?;
    let lena = konto("Girokonto Lena")?;
    let tagesgeld = konto("Tagesgeld")?;
    let kreditkarte = konto("Kreditkarte")?;
    let bargeld = konto("Bargeld")?;
    let gehalt = kategorie("gehalt", "Gehalt", "einnahme")?;
    let kindergeld = kategorie("kindergeld", "Kindergeld", "einnahme")?;
    let wohnen = kategorie("wohnen", "Wohnen", "ausgabe")?;
    let energie = kategorie("energie", "Energie", "ausgabe")?;
    let lebensmittel = kategorie("lebensmittel", "Lebensmittel", "ausgabe")?;
    let versicherungen = kategorie("versicherungen", "Versicherungen", "ausgabe")?;
    let kredite = kategorie("kredite", "Kredite", "ausgabe")?;
    let abos = kategorie("abos", "Abos", "ausgabe")?;
    let kinder = kategorie("kinder", "Kinder", "ausgabe")?;
    let freizeit = kategorie("freizeit", "Freizeit", "ausgabe")?;
    let umbuchung = kategorie("umbuchung", "Umbuchung", "neutral")?;

    let ab = date!(2026 - 10 - 01);
    let posten = |name: &str, konto_id: i64, richtung: Richtung, cent: i64, tag: u8| {
        NeuerPlanposten::monatlich(name, konto_id, richtung, Cent::new(cent), tag, ab)
    };
    let fest = |name: &str,
                konto_id: i64,
                richtung: Richtung,
                cent: i64,
                tag: u8,
                kategorie: i64,
                suchtext: &str| {
        NeuerPlanposten {
            kategorie_id: Some(kategorie),
            suchtext: suchtext.into(),
            ..posten(name, konto_id, richtung, cent, tag)
        }
    };
    let um =
        |name: &str, von: i64, nach: i64, cent: i64, tag: u8, suchtext: &str| NeuerPlanposten {
            gegenkonto_id: Some(nach),
            kategorie_id: Some(umbuchung),
            suchtext: suchtext.into(),
            ..posten(name, von, Umbuchung, cent, tag)
        };
    let budget = |name: &str, konto_id: i64, cent: i64, kategorie: i64| NeuerPlanposten {
        art: Art::Budget,
        kategorie_id: Some(kategorie),
        ..posten(name, konto_id, Ausgabe, cent, 31)
    };

    let liste = vec![
        // Einnahmen
        NeuerPlanposten {
            gehalt: true,
            person_id: Some(person("Tom")?),
            ..fest(
                "Gehalt Tom",
                tom,
                Einnahme,
                315000,
                27,
                gehalt,
                "Muster GmbH",
            )
        },
        NeuerPlanposten {
            gehalt: true,
            person_id: Some(person("Lena")?),
            ..fest(
                "Gehalt Lena",
                lena,
                Einnahme,
                189000,
                15,
                gehalt,
                "Beispiel AG",
            )
        },
        fest(
            "Kindergeld",
            gem,
            Einnahme,
            51800,
            22,
            kindergeld,
            "Familienkasse",
        ),
        // Feste Ausgaben
        fest("Miete", gem, Ausgabe, 124000, 1, wohnen, "Hausverwaltung"),
        fest(
            "Versicherungen (monatlich)",
            gem,
            Ausgabe,
            18640,
            1,
            versicherungen,
            "Versicherung Muster",
        ),
        fest(
            "Strom Abschlag",
            gem,
            Ausgabe,
            9600,
            21,
            energie,
            "Stadtwerke",
        ),
        fest(
            "Zeitung digital",
            gem,
            Ausgabe,
            4699,
            30,
            abos,
            "Zeitung digital",
        ),
        fest(
            "Kreditrate Auto",
            tom,
            Ausgabe,
            28900,
            1,
            kredite,
            "Autobank",
        ),
        fest("Kita", tom, Ausgabe, 47020, 2, kinder, "Kita"),
        fest("Mobilfunk", tom, Ausgabe, 3999, 25, abos, "Mobilfunk"),
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ab: date!(2026 - 10 - 30),
            ..fest(
                "Sportverein (jährlich)",
                tom,
                Ausgabe,
                16000,
                30,
                freizeit,
                "Sportverein",
            )
        },
        NeuerPlanposten {
            rhythmus: Rhythmus::Jaehrlich,
            ab: date!(2026 - 12 - 15),
            ..fest(
                "Kfz-Versicherung (jährlich)",
                gem,
                Ausgabe,
                41280,
                15,
                versicherungen,
                "Kfz-Versicherung",
            )
        },
        // Budgets: zählen die Ausgaben ihrer Kategorie auf ihrem Konto
        budget("Lebensmittel", gem, 85000, lebensmittel),
        budget("Lebensmittel bar", bargeld, 15000, lebensmittel),
        budget("Freizeit mit Karte", kreditkarte, 15000, freizeit),
        // Umbuchungen zwischen eigenen Konten
        NeuerPlanposten {
            bis: Some(date!(2026 - 11 - 30)),
            ..um("Haushaltsgeld Tom", tom, gem, 180000, 1, "Haushaltsgeld")
        },
        NeuerPlanposten {
            ab: date!(2026 - 12 - 01),
            ..um(
                "Haushaltsgeld Tom (nach Gehalt)",
                tom,
                gem,
                180000,
                28,
                "Haushaltsgeld",
            )
        },
        um("Haushaltsgeld Lena", lena, gem, 170200, 1, "Haushaltsgeld"),
        um(
            "Kreditkarte ausgleichen",
            gem,
            kreditkarte,
            30000,
            5,
            "abrechnung",
        ),
        um("Bargeld holen", gem, bargeld, 20000, 6, "Bargeld"),
        um("Sparen", gem, tagesgeld, 30000, 27, "Sparen"),
    ];
    let mut haushaltsgeld_lena = 0;
    let mut kfz_versicherung = 0;
    let mut gehalt_lena = 0;
    for p in &liste {
        let id = plan::posten_anlegen_still(h, p, "beispiel")?;
        match p.name.as_str() {
            "Haushaltsgeld Lena" => haushaltsgeld_lena = id,
            "Kfz-Versicherung (jährlich)" => kfz_versicherung = id,
            "Gehalt Lena" => gehalt_lena = id,
            _ => {}
        }
    }
    // Betragsänderung ab Datum: Lena überweist ab Dezember 1.000 €.
    h.conn.execute(
        "INSERT INTO planposten_betrag(planposten_id, ab, betrag_cent) VALUES (?1, '2026-12-01', 100000)",
        params![haushaltsgeld_lena],
    )?;
    plan::abgleich::neu_abgleichen(h)?;

    // P1 · Rücklagen: Das Tagesgeld (4.500,00 €) ist zum größten Teil schon verplant.
    let topf = |name: &str, art: TopfArt, ziel: i64, zufuehrung: i64| NeuerTopf {
        zufuehrung: Cent::new(zufuehrung),
        ..NeuerTopf::einfach(name, art, tagesgeld, Cent::new(ziel))
    };
    let toepfe = [
        (
            // Wird aus der geplanten Jahreszahlung am 15.12. bezahlt: zählt in der Vorschau nicht doppelt.
            NeuerTopf {
                planposten_id: Some(kfz_versicherung),
                ..topf("Kfz-Versicherung", TopfArt::Jahresversicherung, 41280, 3440)
            },
            37840,
        ),
        (
            // Die Zuführung reicht bis zum Sommer nicht – das Beispiel für „Zuführung reicht nicht“.
            NeuerTopf {
                faellig: Some(date!(2027 - 07 - 01)),
                ..topf("Urlaub Sommer 2027", TopfArt::Urlaub, 240000, 15000)
            },
            60000,
        ),
        (topf("Notgroschen", TopfArt::Notfall, 600000, 10000), 200000),
        (
            NeuerTopf {
                faellig: Some(date!(2027 - 03 - 31)),
                ..topf("Neue Waschmaschine", TopfArt::Anschaffung, 70000, 9000)
            },
            35000,
        ),
    ];
    for (angaben, reserviert) in &toepfe {
        ruecklagen::topf_anlegen_still(h, angaben, Cent::new(*reserviert), HEUTE, "beispiel")?;
    }
    // P1 · Ein gespeichertes Szenario. Es ändert den Plan nicht.
    szenario::speichern(
        h,
        &SzenarioEingabe {
            id: None,
            name: "Gehalt später, mehr sparen".into(),
            aenderungen: vec![
                AenderungEingabe {
                    art: "verschieben".into(),
                    posten_id: Some(gehalt_lena),
                    tage: Some(10),
                    ..AenderungEingabe::default()
                },
                AenderungEingabe {
                    art: "sparrate".into(),
                    konto_id: Some(gem),
                    gegenkonto_id: Some(tagesgeld),
                    monat: "2027-01".into(),
                    betrag: "200,00".into(),
                    ..AenderungEingabe::default()
                },
            ],
        },
        HEUTE,
    )?;
    prognose::engpaesse_melden(h, HEUTE)?;
    Ok(())
}
