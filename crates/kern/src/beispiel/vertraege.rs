//! Beispielhaushalt: Ergänzungen von P3 (siehe docs/PLAN-SCHRITT-2.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs ändern sich dadurch nicht: Verträge buchen
//! nichts, und jeder Vertrag hängt an einem **vorhandenen** Planposten des Beispielplans
//! (kein zweiter Plan, keine neuen Zahlen in Vorschau und Monatsblatt).
//!
//! Zu sehen sind: Autokredit mit Tilgungsplan, ein abgezahlter 0-%-Ratenkauf, Kfz-Versicherung
//! (Kündigung bis heute), Versicherungspaket, Mobilfunk mit Preiserhöhung (39,99 → 44,99 €),
//! Zeitungs-Abo, eine neue Lastschrift (Fitnessstudio) und eine offene Erstattung.

use super::HEUTE;
use crate::geld::Cent;
use crate::plan::Rhythmus;
use crate::vertraege::forderungen::{self, NeueForderung};
use crate::vertraege::{self, Art, Einheit, NeuerVertrag, PlanWahl, Status};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::macros::date;

/// Lastschrift-Angaben zu Beispielumsätzen: (Gegenpartei, Gläubiger-ID, Mandat, IBAN).
/// Erfunden; die IBANs haben absichtlich die falsche Prüfziffer „00“.
const LASTSCHRIFTEN: &[(&str, &str, &str, &str)] = &[
    (
        "Autobank Muster",
        "DE00ZZZ00000000218",
        "AK-2024-218",
        "DE00300000000000141414",
    ),
    (
        "Mobilfunk Anbieter",
        "DE00ZZZ00000099999",
        "MOB-4711",
        "DE00300000000000131313",
    ),
    (
        "Versicherung Muster AG",
        "DE00ZZZ00000000042",
        "VS-1001",
        "DE00250500000000151515",
    ),
    (
        "Zeitung digital",
        "DE00ZZZ00000000077",
        "ZD-55",
        "DE00200500000000161616",
    ),
    (
        "Fitnessstudio Hafenkante",
        "DE00ZZZ00000012345",
        "FIT-0815",
        "DE00200505500000666606",
    ),
];

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    for (gegenpartei, glaeubiger, mandat, iban) in LASTSCHRIFTEN {
        h.conn.execute(
            "UPDATE umsatz SET glaeubiger_id = ?2, mandatsreferenz = ?3, gegen_iban = ?4
             WHERE gegenpartei = ?1 AND betrag_cent < 0",
            params![gegenpartei, glaeubiger, mandat, iban],
        )?;
    }
    let konto = |name: &str| -> Ergebnis<i64> {
        Ok(h.conn
            .query_row("SELECT id FROM konto WHERE name = ?1", params![name], |r| {
                r.get(0)
            })?)
    };
    let posten = |name: &str| -> Ergebnis<PlanWahl> {
        Ok(PlanWahl::Vorhanden(h.conn.query_row(
            "SELECT id FROM planposten WHERE name = ?1",
            params![name],
            |r| r.get(0),
        )?))
    };
    let gem = konto("Gemeinschaftskonto")?;
    let tom = konto("Girokonto Tom")?;
    let kreditkarte = konto("Kreditkarte")?;

    // Autokredit: 15.100,00 € zu 4,79 %, 59 Raten ab 01.02.2024, Schlussrate 206,64 € am 01.12.2028.
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Autobank Muster".into(),
            anbieter_anschrift: "Autobank Muster\nBeispielallee 1\n30159 Hannover".into(),
            referenz: "AK-2024-218".into(),
            darlehen: Some(Cent::new(1_510_000)),
            zins: 4_790,
            schlussrate: Some(Cent::new(20_664)),
            letzte_faelligkeit: Some(date!(2028 - 12 - 01)),
            plan: posten("Kreditrate Auto")?,
            ..NeuerVertrag::einfach(
                Art::Kredit,
                "Autokredit",
                tom,
                Cent::new(28_900),
                Rhythmus::Monatlich,
                date!(2024 - 02 - 01),
            )
        },
        HEUTE,
    )?;
    // Ratenkauf zu 0 %: zwölf Raten, seit August abgezahlt – bleibt mit Historie stehen.
    let waschtrockner = vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Elektrohaus Beispiel".into(),
            referenz: "RK-77120".into(),
            darlehen: Some(Cent::new(59_880)),
            letzte_faelligkeit: Some(date!(2026 - 08 - 01)),
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                Art::Ratenkauf,
                "Ratenkauf Waschtrockner 0 %",
                tom,
                Cent::new(4_990),
                Rhythmus::Monatlich,
                date!(2025 - 09 - 01),
            )
        },
        HEUTE,
    )?;
    vertraege::status_setzen(
        h,
        waschtrockner,
        Status::Abgezahlt,
        Some(date!(2026 - 08 - 01)),
        HEUTE,
    )?;
    // Kfz-Versicherung: jährlich am 15.12., kündbar bis einen Monat vor Jahresende – also bis heute.
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Kfz-Versicherung Beispiel".into(),
            referenz: "KFZ-55-2031".into(),
            suchtext: "Kfz-Versicherung".into(),
            laufzeit_bis: Some(date!(2026 - 12 - 31)),
            verlaengerung_monate: Some(12),
            kuendigungsfrist: Some((1, Einheit::Monate)),
            kuendigung_fundstelle: "Versicherungsschein, Abschnitt „Vertragsdauer“".into(),
            plan: posten("Kfz-Versicherung (jährlich)")?,
            ..NeuerVertrag::einfach(
                Art::Versicherung,
                "Kfz-Versicherung",
                gem,
                Cent::new(41_280),
                Rhythmus::Jaehrlich,
                date!(2025 - 12 - 15),
            )
        },
        HEUTE,
    )?;
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Versicherung Muster AG".into(),
            referenz: "VS-1001".into(),
            laufzeit_bis: Some(date!(2027 - 09 - 30)),
            verlaengerung_monate: Some(12),
            kuendigungsfrist: Some((3, Einheit::Monate)),
            plan: posten("Versicherungen (monatlich)")?,
            ..NeuerVertrag::einfach(
                Art::Versicherung,
                "Hausrat und Haftpflicht",
                gem,
                Cent::new(18_640),
                Rhythmus::Monatlich,
                date!(2025 - 10 - 01),
            )
        },
        HEUTE,
    )?;
    // Mobilfunk: vereinbart sind 39,99 €; im November wurden 44,99 € abgebucht (Abnahmefall 13).
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Mobilfunk Anbieter".into(),
            referenz: "MOB-4711".into(),
            laufzeit_bis: Some(date!(2027 - 07 - 24)),
            verlaengerung_monate: Some(1),
            kuendigungsfrist: Some((1, Einheit::Monate)),
            plan: posten("Mobilfunk")?,
            ..NeuerVertrag::einfach(
                Art::Abo,
                "Mobilfunk",
                tom,
                Cent::new(3_999),
                Rhythmus::Monatlich,
                date!(2025 - 07 - 25),
            )
        },
        HEUTE,
    )?;
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Zeitung digital".into(),
            plan: posten("Zeitung digital")?,
            ..NeuerVertrag::einfach(
                Art::Abo,
                "Zeitung digital",
                gem,
                Cent::new(4_699),
                Rhythmus::Monatlich,
                date!(2026 - 01 - 30),
            )
        },
        HEUTE,
    )?;
    // Offene Erstattung: Der Wasserkocher vom 20.11. ging zurück, das Geld ist noch nicht da.
    forderungen::anlegen(
        h,
        &NeueForderung {
            name: "Rücksendung Wasserkocher".into(),
            gegenpartei: "Onlineshop".into(),
            betrag: Cent::new(3_995),
            konto_id: Some(kreditkarte),
            vertrag_id: None,
            entstanden: date!(2026 - 11 - 24),
            faellig: Some(date!(2026 - 12 - 08)),
            suchtext: String::new(),
            notiz: "Paket am 24.11. abgegeben.".into(),
        },
    )?;
    // Wie nach jedem Einlesen: Abbuchungen zuordnen, Wächter und Fristen prüfen.
    vertraege::alles_abgleichen(h, HEUTE)
}
