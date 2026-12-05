//! Beispielhaushalt: Ergänzungen von S1 · Steuermappe (siehe docs/PLAN-SCHRITT-3.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs ändern sich dadurch nicht: Es werden nur
//! vorhandene Buchungen steuerlich zugeordnet und Fälle ohne Bankbewegung erfasst.
//!
//! Tom 2026: Handwerkerrechnung Elektro Beispiel 480 €, davon 180 € Arbeit (Abnahmefall 14;
//! Rechnung fehlt noch), Fachbücher 96,47 € (Kreditkarte). Die Kita-Beiträge erscheinen als
//! „Vielleicht steuerlich?“.
//! Lena 2026: Spende 50 € bar (Bestätigung auf Papier), Versicherungsbescheinigung 624 € ohne
//! Bankbewegung, Schornsteinfeger 98,50 € bar ohne Angabe der Arbeitskosten (Prüfpunkt).

use crate::steuermappe::{self, FallEingabe};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;

fn umsatz(h: &Haushalt, gegenpartei: &str, cent: i64) -> Ergebnis<i64> {
    h.conn
        .query_row(
            "SELECT id FROM umsatz WHERE gegenpartei = ?1 AND betrag_cent = ?2 ORDER BY datum LIMIT 1",
            params![gegenpartei, cent],
            |r| r.get(0),
        )
        .map_err(|_| Fehler::Ungueltig(format!("Beispiel: Buchung {gegenpartei} fehlt.")))
}

fn person(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    Ok(h.conn.query_row(
        "SELECT id FROM person WHERE name = ?1",
        params![name],
        |r| r.get(0),
    )?)
}

fn fall(h: &Haushalt, person_id: i64, art: &str, felder: [&str; 6]) -> Ergebnis<i64> {
    let [datum, aussteller, beschreibung, betrag, rechnung, zahlung] = felder;
    steuermappe::fall_speichern(
        h,
        &FallEingabe {
            id: None,
            person_id,
            jahr: "2026".into(),
            art: art.into(),
            datum: datum.into(),
            aussteller: aussteller.into(),
            beschreibung: beschreibung.into(),
            betrag: betrag.into(),
            rechnung: rechnung.into(),
            zahlung: zahlung.into(),
        },
    )
}

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let tom = person(h, "Tom")?;
    let lena = person(h, "Lena")?;

    // Abnahmefall 14: Die Buchung bleibt 480 € Ausgabe, die Mappe zählt 180 € Arbeit.
    let elektro = fall(
        h,
        tom,
        "handwerker",
        [
            "24.11.2026",
            "Elektro Beispiel GmbH",
            "Austausch Sicherungskasten",
            "180,00",
            "480,00",
            "offen",
        ],
    )?;
    steuermappe::zahlung_setzen(
        h,
        elektro,
        &format!("umsatz:{}", umsatz(h, "Elektro Beispiel GmbH", -48000)?),
    )?;

    let buecher = fall(
        h,
        tom,
        "arbeitsmittel",
        ["", "", "Fachbücher für den Beruf", "", "", "offen"],
    )?;
    steuermappe::zahlung_setzen(
        h,
        buecher,
        &format!("umsatz:{}", umsatz(h, "Buchhandlung Beispiel", -9647)?),
    )?;
    steuermappe::beleg_setzen(h, buecher, "papier")?;

    let spende = fall(
        h,
        lena,
        "spende",
        [
            "12.05.2026",
            "Tierheim Beispielstadt e. V.",
            "Spende beim Sommerfest",
            "50,00",
            "",
            "bar",
        ],
    )?;
    steuermappe::beleg_setzen(h, spende, "papier")?;

    let versicherung = fall(
        h,
        lena,
        "versicherung",
        [
            "02.11.2026",
            "Vorsorge Beispiel Versicherung a. G.",
            "Beitragsbescheinigung Berufsunfähigkeit 2026",
            "624,00",
            "",
            "ohne",
        ],
    )?;
    steuermappe::beleg_setzen(h, versicherung, "papier")?;

    let schornstein = fall(
        h,
        lena,
        "handwerker",
        [
            "12.03.2026",
            "Schornsteinfeger Beispiel",
            "Kehren und Messen",
            "",
            "98,50",
            "bar",
        ],
    )?;
    steuermappe::beleg_setzen(h, schornstein, "papier")?;
    Ok(())
}
