//! Beispielhaushalt: Ergänzungen von P3 (siehe docs/PLAN-SCHRITT-2.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs ändern sich dadurch nicht: Verträge buchen
//! nichts, und jeder Vertrag hängt an einem **vorhandenen** Planposten des Beispielplans
//! (kein zweiter Plan, keine neuen Zahlen in Vorschau und Monatsblatt).
//!
//! Zu sehen sind: Autokredit mit Tilgungsplan, ein abgezahlter 0-%-Ratenkauf, Kfz-Versicherung
//! (Kündigung bis heute), Versicherungspaket, Mobilfunk mit Preiserhöhung (39,99 → 44,99 €),
//! Zeitungs-Abo, eine neue Lastschrift (Fitnessstudio) und eine offene Erstattung.
//!
//! Schritt 4 (T2): Leistung der Hausrat-/Haftpflichtversicherung mit zwei Angeboten (eines davon
//! abgelaufen), zwei Marktkonditionen für Kredite und eine umgesetzte Maßnahme (höherer Selbstbehalt),
//! deren Wirkung aus den Abbuchungen gemessen wird. Auch das bucht nichts und plant nichts.

use super::HEUTE;
use crate::geld::Cent;
use crate::plan::Rhythmus;
use crate::vertraege::forderungen::{self, NeueForderung};
use crate::vertraege::markt::{self, MarktArt, NeueKondition};
use crate::vertraege::massnahmen::{self, NeueMassnahme};
use crate::vertraege::vergleich::{self, Angaben};
use crate::vertraege::zinsstatistik;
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
    let hausrat = vertraege::anlegen(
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
    vertraege::alles_abgleichen(h, HEUTE)?;
    vergleichen_und_messen(h, hausrat)
}

/// Schritt 4 (T2): Versicherungsvergleich, Markt und eine umgesetzte Maßnahme. Alles erfunden;
/// die Adressen enden auf „.example“ und führen nirgendwohin.
fn vergleichen_und_messen(h: &Haushalt, hausrat: i64) -> Ergebnis<()> {
    vergleich::angaben_speichern(
        h,
        hausrat,
        &Angaben {
            leistung: "Hausrat bis 65.000 €, Haftpflicht bis 10 Mio. €".into(),
            selbstbehalt: Some(Cent::new(15_000)),
            ausschluesse: "Fahrraddiebstahl, Elementarschäden".into(),
        },
    )?;
    // Gültiges Angebot, vom Haushalt als vergleichbar bestätigt: 2.064,00 € statt 2.236,80 € im Jahr.
    markt::speichern(
        h,
        None,
        &NeueKondition {
            vertrag_id: Some(hausrat),
            anbieter: "Versicherung Nordlicht".into(),
            bezeichnung: "Kombi Plus".into(),
            beitrag: Some(Cent::new(206_400)),
            rhythmus: Rhythmus::Jaehrlich,
            leistung:
                "Hausrat bis 65.000 €, Haftpflicht bis 10 Mio. €, Fahrraddiebstahl bis 1.000 €"
                    .into(),
            selbstbehalt: Some(Cent::new(15_000)),
            ausschluesse: "Elementarschäden".into(),
            kuendigungsfrist: "3 Monate zum Ablauf".into(),
            vergleichbar: true,
            quelle_adresse: "www.versicherung-nordlicht.example/angebot".into(),
            ..NeueKondition::mit_beleg(
                MarktArt::Tarif,
                "Angebot per E-Mail",
                date!(2026 - 11 - 18),
                date!(2026 - 12 - 18),
            )
        },
        HEUTE,
    )?;
    // Abgelaufenes Angebot: bleibt sichtbar, zählt aber nicht mehr.
    markt::speichern(
        h,
        None,
        &NeueKondition {
            vertrag_id: Some(hausrat),
            anbieter: "Direktversicherung Beispiel".into(),
            bezeichnung: "Basis".into(),
            beitrag: Some(Cent::new(16_350)),
            rhythmus: Rhythmus::Monatlich,
            leistung: "Hausrat bis 50.000 €, Haftpflicht bis 5 Mio. €".into(),
            selbstbehalt: Some(Cent::new(25_000)),
            ausschluesse: "Fahrraddiebstahl, Elementarschäden, grobe Fahrlässigkeit".into(),
            kuendigungsfrist: "1 Monat zum Ablauf".into(),
            ..NeueKondition::mit_beleg(
                MarktArt::Tarif,
                "Vergleichsrechner (Ausdruck)",
                date!(2026 - 10 - 02),
                date!(2026 - 10 - 31),
            )
        },
        HEUTE,
    )?;
    // Markt: zwei Produkte – beide mit Quelle und Gültigkeit. (Durchschnittszinsen kommen aus dem
    // Abruf der Bundesbank weiter unten; ein zweiter „Durchschnitt“ von Hand widerspräche ihnen.)
    markt::speichern(
        h,
        None,
        &NeueKondition {
            anbieter: "Hausbank Beispiel".into(),
            bezeichnung: "Ratenkredit laut Preisaushang".into(),
            zins_effektiv: Some(6_450),
            laufzeit_von: Some(12),
            laufzeit_bis: Some(60),
            quelle_adresse: "www.hausbank-beispiel.example/preisaushang".into(),
            notiz: "Beispielwert, erfunden.".into(),
            ..NeueKondition::mit_beleg(
                MarktArt::Kredit,
                "Preisaushang der Hausbank (Beispielwert)",
                date!(2026 - 11 - 05),
                date!(2026 - 12 - 31),
            )
        },
        HEUTE,
    )?;
    markt::speichern(
        h,
        None,
        &NeueKondition {
            anbieter: "Onlinebank Beispiel".into(),
            bezeichnung: "Ratenkredit".into(),
            zins_effektiv: Some(3_890),
            zins_nominal: Some(3_820),
            laufzeit_von: Some(12),
            laufzeit_bis: Some(84),
            betrag_von: Some(Cent::new(250_000)),
            betrag_bis: Some(Cent::new(5_000_000)),
            quelle_adresse: "www.onlinebank-beispiel.example/ratenkredit".into(),
            ..NeueKondition::mit_beleg(
                MarktArt::Kredit,
                "Produktseite der Onlinebank Beispiel",
                date!(2026 - 11 - 12),
                date!(2026 - 12 - 31),
            )
        },
        HEUTE,
    )?;
    // Schritt 9 · K: Durchschnittszinsen der Bundesbank, schon abgerufen am 12.11.2026 – feste,
    // erfundene Werte (Stand September 2026, gültig bis 31.12.2026); es geht nichts ins Netz.
    zinsstatistik::abrufen(
        &crate::hintergrund::Direkt(h),
        &crate::hintergrund::Still,
        &zinsstatistik::BeispielNetz,
        date!(2026 - 11 - 12),
        true,
    )?;
    // Umgesetzt: Seit Oktober gilt ein höherer Selbstbehalt, dafür sollte der Beitrag von 198,40 €
    // auf 184,40 € sinken. Abgebucht werden 186,40 € – die Wirkung misst das Programm aus den
    // Abbuchungen: geplant 28,00 €, realisiert 24,00 €, Prognosefehler −4,00 €.
    massnahmen::umgesetzt_speichern(
        h,
        None,
        &NeueMassnahme {
            name: "Hausrat: Selbstbehalt auf 150 € erhöht".into(),
            vertrag_id: hausrat,
            umgesetzt_am: date!(2026 - 10 - 01),
            vorher: Cent::new(19_840),
            geplant: Cent::new(18_440),
            wechselkosten_geplant: Cent::NULL,
            wechselkosten_ist: Some(Cent::NULL),
            notiz: "Umstellung ohne Gebühr.".into(),
        },
        HEUTE,
    )?;
    Ok(())
}
