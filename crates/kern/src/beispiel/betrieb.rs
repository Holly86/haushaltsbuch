//! Beispielhaushalt: Ergänzungen von S2 · Betriebe, EÜR und Übergabe an WISO (siehe docs/PLAN-SCHRITT-3.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern:
//! Hier entstehen keine neuen Buchungen und keine neuen Konten – nur Betriebe, Rechnungen,
//! Barzahlungen (ohne Bankbewegung), Anlagen und Zuordnungen vorhandener Buchungen.
//! Die Betriebe haben bewusst kein eigenes Konto: Sonst stünden offene Forderungen und Entnahmen
//! in der Vorschau des Haushalts und die Zahlen der Mockups (Start, Plan) würden sich ändern.
//! Vorschau und Entnahme der Betriebe (Abnahmefall 15) zeigen die Tests in `tests/betrieb.rs`.
//!
//! - **Grafikdesign** (Lena, Regelbesteuerung ab 01.07.2026): Die Rechnung an die Beispiel GmbH ist
//!   mit dem vorhandenen Honorar vom 20.10. bezahlt; die Rechnung an die Agentur Nordlicht ist offen.
//!   Rechner als Anlage über drei Jahre, zwei bar bezahlte Ausgaben, eine festgesetzte Vorauszahlung.
//! - **Fotografie** (Tom, Kleinunternehmer): eine bar bezahlte und eine offene Rechnung, Kamera über
//!   sieben Jahre, Stativ als geringwertiges Wirtschaftsgut, die Hälfte der Mobilfunkrechnung als
//!   privat bezahlte Betriebsausgabe, eine geschätzte Nachzahlung ohne Rücklage.

use super::HEUTE;
use crate::betrieb::anlagen::{self, AnlageEingabe};
use crate::betrieb::journal::{self, PostenEingabe};
use crate::betrieb::rechnungen::{self, RechnungEingabe};
use crate::betrieb::ruecklage::{self, SteuerEingabe};
use crate::betrieb::{self, BetriebEingabe, UstStatus};
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt, datum};
use rusqlite::params;

fn id(h: &Haushalt, sql: &str, wert: &str) -> Ergebnis<i64> {
    Ok(h.conn.query_row(sql, params![wert], |r| r.get(0))?)
}

fn tag(text: &str) -> Ergebnis<crate::datum::Tag> {
    datum::lesen(text)
        .ok_or_else(|| Fehler::Ungueltig(format!("Beispieldatum {text} ist ungültig.")))
}

#[allow(clippy::too_many_arguments)]
fn rechnung(
    betrieb_id: i64,
    kunde: &str,
    nummer: &str,
    was: &str,
    vom: &str,
    leistung: &str,
    faellig: &str,
    betrag: &str,
    ust_satz: u8,
) -> RechnungEingabe {
    RechnungEingabe {
        betrieb_id,
        richtung: "forderung".into(),
        partner: kunde.into(),
        nummer: nummer.into(),
        beschreibung: was.into(),
        rechnungsdatum: vom.into(),
        leistungsdatum: leistung.into(),
        faellig: faellig.into(),
        betrag: betrag.into(),
        ust_satz,
        ..RechnungEingabe::default()
    }
}

fn bar(
    betrieb_id: i64,
    was: &str,
    wo: &str,
    am: &str,
    betrag: &str,
    zeile: &str,
    ust_satz: u8,
) -> PostenEingabe {
    PostenEingabe {
        betrieb_id,
        art: "ausgabe".into(),
        zeile: zeile.into(),
        text: was.into(),
        partner: wo.into(),
        zahlungsdatum: am.into(),
        betrag: betrag.into(),
        ust_satz,
        ..PostenEingabe::default()
    }
}

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let tom = id(h, "SELECT id FROM person WHERE name = ?1", "Tom")?;
    let lena = id(h, "SELECT id FROM person WHERE name = ?1", "Lena")?;
    let giro_lena = id(h, "SELECT id FROM konto WHERE name = ?1", "Girokonto Lena")?;

    // ── Grafikdesign (Lena) ──
    let grafik = betrieb::speichern(
        h,
        &BetriebEingabe {
            name: "Grafikdesign".into(),
            person_id: lena,
            taetigkeit: "Gestaltung und Kurse".into(),
            steuernummer: "00/000/00017".into(),
            wj_beginn: 1,
            ..BetriebEingabe::default()
        },
    )?;
    betrieb::ust_setzen(h, grafik, tag("2026-07-01")?, UstStatus::Regel)?;
    let kurs = rechnungen::speichern(
        h,
        &rechnung(
            grafik,
            "Beispiel GmbH",
            "RE-2026-011",
            "Kurs Bildbearbeitung Oktober",
            "05.10.2026",
            "02.10.2026",
            "19.10.2026",
            "200,00",
            19,
        ),
    )?;
    let honorar: i64 = h.conn.query_row(
        "SELECT id FROM umsatz WHERE konto_id = ?1 AND datum = '2026-10-20' AND betrag_cent = 20000",
        params![giro_lena],
        |r| r.get(0),
    )?;
    rechnungen::zahlung_zuordnen(h, kurs, honorar, "automatik")?;
    rechnungen::speichern(
        h,
        &rechnung(
            grafik,
            "Agentur Nordlicht",
            "RE-2026-014",
            "Logo und Geschäftspapier",
            "16.11.2026",
            "13.11.2026",
            "14.12.2026",
            "1.190,00",
            19,
        ),
    )?;
    journal::posten_speichern(
        h,
        &bar(
            grafik,
            "Fachbuch Typografie",
            "Buchladen am Markt",
            "22.10.2026",
            "42,00",
            "fortbildung",
            7,
        ),
    )?;
    journal::posten_speichern(
        h,
        &bar(
            grafik,
            "Druckerpatronen",
            "Papierladen Erfunden",
            "06.11.2026",
            "38,90",
            "arbeitsmittel",
            19,
        ),
    )?;
    anlagen::speichern(
        h,
        &AnlageEingabe {
            betrieb_id: grafik,
            name: "Rechner mit Bildschirm".into(),
            angeschafft: "15.07.2026".into(),
            kosten: "1.440,00".into(),
            nutzungsjahre: 3,
            notiz: "Anschaffungskosten ohne Umsatzsteuer".into(),
            ..AnlageEingabe::default()
        },
    )?;
    ruecklage::steuer_speichern(
        h,
        &SteuerEingabe {
            betrieb_id: grafik,
            bezeichnung: "Einkommensteuer-Vorauszahlung 1. Quartal 2027".into(),
            betrag: "450,00".into(),
            faellig: "10.03.2027".into(),
            festgesetzt: true,
            ..SteuerEingabe::default()
        },
        HEUTE,
    )?;

    // ── Fotografie (Tom) ──
    let foto = betrieb::speichern(
        h,
        &BetriebEingabe {
            name: "Fotografie".into(),
            person_id: tom,
            taetigkeit: "Porträts und Feiern".into(),
            steuernummer: "00/000/00025".into(),
            wj_beginn: 1,
            ..BetriebEingabe::default()
        },
    )?;
    let hochzeit = rechnungen::speichern(
        h,
        &rechnung(
            foto,
            "Familie Sommer",
            "2026-07",
            "Fotos Familienfeier",
            "02.11.2026",
            "31.10.2026",
            "16.11.2026",
            "350,00",
            0,
        ),
    )?;
    rechnungen::zahlung_bar(h, hochzeit, tag("2026-11-07")?, Cent::new(35_000))?;
    rechnungen::speichern(
        h,
        &rechnung(
            foto,
            "Sportverein Beispiel",
            "2026-08",
            "Mannschaftsfotos",
            "12.11.2026",
            "08.11.2026",
            "26.11.2026",
            "280,00",
            0,
        ),
    )?;
    journal::posten_speichern(
        h,
        &bar(
            foto,
            "Speicherkarten",
            "Elektromarkt Hafenstadt",
            "14.11.2026",
            "59,90",
            "arbeitsmittel",
            0,
        ),
    )?;
    // Die Hälfte der Mobilfunkrechnung ist betrieblich: privat bezahlt, zählt nur mit dem Anteil.
    let mobilfunk: i64 = h.conn.query_row(
        "SELECT id FROM umsatz WHERE gegenpartei = 'Mobilfunk Anbieter' AND datum = '2026-11-25'",
        [],
        |r| r.get(0),
    )?;
    journal::posten_speichern(
        h,
        &PostenEingabe {
            betrieb_id: foto,
            umsatz_id: Some(mobilfunk),
            art: "ausgabe".into(),
            zeile: "telekommunikation".into(),
            text: "Mobilfunk 11/2026, betrieblicher Anteil 50 %".into(),
            betrag: "22,50".into(),
            ..PostenEingabe::default()
        },
    )?;
    anlagen::speichern(
        h,
        &AnlageEingabe {
            betrieb_id: foto,
            name: "Kamera mit Objektiv".into(),
            angeschafft: "10.03.2025".into(),
            kosten: "2.400,00".into(),
            nutzungsjahre: 7,
            ..AnlageEingabe::default()
        },
    )?;
    anlagen::speichern(
        h,
        &AnlageEingabe {
            betrieb_id: foto,
            name: "Stativ".into(),
            angeschafft: "04.05.2026".into(),
            kosten: "189,00".into(),
            nutzungsjahre: 1,
            ..AnlageEingabe::default()
        },
    )?;
    ruecklage::steuer_speichern(
        h,
        &SteuerEingabe {
            betrieb_id: foto,
            bezeichnung: "Nachzahlung Einkommensteuer 2025".into(),
            betrag: "300,00".into(),
            faellig: "31.03.2027".into(),
            festgesetzt: false,
            ..SteuerEingabe::default()
        },
        HEUTE,
    )?;

    // Übergabe 2026: Zwei Posten sind schon in WISO, einer davon abgeglichen.
    for (schluessel, status) in [
        (
            format!("betrieb:{grafik}:zeile:fortbildung"),
            crate::uebergabe::Status::Abgeglichen,
        ),
        (
            format!("betrieb:{foto}:zeile:{}", journal::EINNAHMEN_KU),
            crate::uebergabe::Status::InWiso,
        ),
    ] {
        crate::uebergabe::status_setzen(h, 2026, &schluessel, status, HEUTE)?;
    }
    Ok(())
}
