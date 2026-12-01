//! Beispielhaushalt: Ergänzungen von S5 · Nebenkosten und KI-Aktionen (siehe docs/PLAN-SCHRITT-3.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.
//!
//! Eine Betriebskostenabrechnung 2025 der erfundenen „Musterwohnen GmbH“ für die Wohnung von Tom
//! und Lena: Verwaltungskosten und Kabel-TV sind nicht umlagefähig, die Gartenpflege ist auffällig
//! hoch, ein Posten hat keine erkennbare Kostenart. Angekommen am 20.10.2026 – die Einwandfrist
//! läuft bis 20.10.2027. Keine Buchung, kein Dokument: Die Kontostände bleiben, wie sie sind.

use crate::geld::Cent;
use crate::nebenkosten::{self, arten, lesen};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::macros::date;

/// (Bezeichnung, Gesamtkosten des Hauses, Umlageschlüssel, Anteil der Wohnung) in Cent.
const POSTEN: &[(&str, i64, &str, i64)] = &[
    ("Grundsteuer", 208_800, "Wohnfläche", 17_400),
    ("Wasser und Abwasser", 313_200, "Wohnfläche", 26_100),
    ("Müllabfuhr", 139_200, "Wohnfläche", 11_600),
    ("Treppenhausreinigung", 174_000, "Wohnfläche", 14_500),
    ("Gartenpflege", 278_400, "Wohnfläche", 23_200),
    ("Allgemeinstrom", 52_200, "Wohnfläche", 4_350),
    ("Gebäudeversicherung", 278_400, "Wohnfläche", 23_200),
    ("Hausmeister", 348_000, "Wohnfläche", 29_000),
    ("Verwaltungskosten", 300_000, "Wohnfläche", 25_000),
    ("Kabelanschluss (TV)", 144_000, "Wohneinheiten", 12_000),
    ("Rauchwarnmelder", 34_800, "Wohneinheiten", 2_900),
];

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let posten: Vec<lesen::GelesenerPosten> = POSTEN
        .iter()
        .map(
            |(bezeichnung, gesamt, schluessel, anteil)| lesen::GelesenerPosten {
                bezeichnung: (*bezeichnung).into(),
                art: arten::erkennen(bezeichnung).map(|a| a.kennung),
                gesamt: Some(Cent::new(*gesamt)),
                schluessel: (*schluessel).into(),
                anteil: Cent::new(*anteil),
            },
        )
        .collect();
    let kosten: Cent = posten.iter().map(|p| p.anteil).sum();
    let vorauszahlungen = Cent::new(174_000);
    let g = lesen::Gelesen {
        vermieter: Some("Musterwohnen GmbH".into()),
        anschrift: Some("Beispielweg 1\n12345 Musterstadt".into()),
        von: Some(date!(2025 - 01 - 01)),
        bis: Some(date!(2025 - 12 - 31)),
        flaeche: Some(7_250),
        gesamtflaeche: Some(87_000),
        posten,
        kosten: Some(kosten),
        vorauszahlungen: Some(vorauszahlungen),
        ergebnis: Some(kosten - vorauszahlungen),
    };
    let id = nebenkosten::aus_gelesen(h, &g, None, Some(date!(2026 - 10 - 20)), "beispiel")?;
    h.conn.execute(
        "UPDATE nk_abrechnung SET objekt = 'Lindenallee 5, 2. OG links' WHERE id = ?1",
        params![id],
    )?;
    Ok(())
}
