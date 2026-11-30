//! Beispielhaushalt: Ergänzungen von P2 (siehe docs/PLAN-SCHRITT-2.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.
//!
//! - Bargeld wurde am 31.10. gezählt (108,70 € – stimmt), Oktober ist am 03.11. abgeschlossen.
//! - November läuft noch: Am 30.11. zählen Tom und Lena 84,00 € in der Kasse, das Programm rechnet
//!   86,50 € – eine Differenz von −2,50 €, für die der Abschluss eine Kontrollbuchung vorschlägt.
//! - Wocheneinkäufe (Supermarkt, Drogerie) sind als „kein Beleg nötig“ vermerkt.
//! - Kontoauszüge und Buchungen bleiben, wie sie sind (Kontostände unverändert).

use super::HEUTE;
use crate::abschluss;
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use time::macros::date;

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let bargeld: i64 = h
        .conn
        .query_row("SELECT id FROM konto WHERE art = 'bargeld'", [], |r| {
            r.get(0)
        })
        .map_err(|_| Fehler::Ungueltig("Beispiel: Bargeldkonto fehlt.".into()))?;
    let oktober = Monat::von(date!(2026 - 10 - 01));
    let november = Monat::von(HEUTE);

    abschluss::bestand_zaehlen(h, bargeld, oktober, "108,70", HEUTE)?;
    abschluss::abschliessen(h, oktober, HEUTE, false)?;
    // Fester Zeitpunkt, damit Ansicht und Bildvergleich stabil bleiben.
    h.conn.execute(
        "UPDATE abschluss SET abgeschlossen = '2026-11-03T18:30:00Z' WHERE monat = ?1",
        params![oktober.text()],
    )?;
    h.conn.execute(
        "UPDATE protokoll SET zeit = '2026-11-03T18:30:00Z' WHERE art = 'abschluss'",
        [],
    )?;

    abschluss::bestand_zaehlen(h, bargeld, november, "84,00", HEUTE)?;

    // Für Wocheneinkäufe heben Tom und Lena keine Kassenbons auf („kein Beleg nötig“).
    let einkaeufe: Vec<i64> = {
        let mut stmt = h.conn.prepare(
            "SELECT id FROM umsatz WHERE gegenpartei IN ('REWE Markt', 'Drogerie Beispiel') ORDER BY id",
        )?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    for id in einkaeufe {
        abschluss::beleg_nicht_noetig(h, id)?;
    }
    Ok(())
}
