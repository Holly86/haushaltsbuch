//! Beispielhaushalt: Ergänzungen von S3 · Bankabruf (FinTS) (siehe docs/PLAN-SCHRITT-3.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs ändern sich dadurch nicht: Es wird nichts gebucht.
//!
//! Zu sehen sind: Gemeinschaftskonto mit geprüftem Bankzugang bei der erfundenen „Musterbank“
//! (Adresse unter `example.invalid`, BLZ mit führender 0 – die gibt es in Deutschland nicht) und
//! einem Abruf vom 28.11., dessen Saldo zum Haushaltsbuch passt; Girokonto Tom mit eingetragenem,
//! aber noch nicht geprüftem Zugang. Eine Produktnummer ist **nicht** eingetragen.

use super::HEUTE;
use crate::bankabruf::{self, BankKonto, BankzugangEingabe, TanVerfahren};
use crate::datum;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::macros::date;

fn konto(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    Ok(h.conn
        .query_row("SELECT id FROM konto WHERE name = ?1", params![name], |r| {
            r.get(0)
        })?)
}

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let gem = konto(h, "Gemeinschaftskonto")?;
    let tom = konto(h, "Girokonto Tom")?;
    bankabruf::zugang_speichern(
        h,
        gem,
        &BankzugangEingabe {
            blz: "01234567".into(),
            adresse: "https://fints.example.invalid/musterbank".into(),
            benutzerkennung: "tom-und-lena".into(),
            ..BankzugangEingabe::default()
        },
    )?;
    bankabruf::zugang_speichern(
        h,
        tom,
        &BankzugangEingabe {
            blz: "09876543".into(),
            adresse: "https://fints.example.invalid/direktbank".into(),
            benutzerkennung: "tom-muster".into(),
            ..BankzugangEingabe::default()
        },
    )?;

    // So sähe es nach „Verbindung prüfen“ aus.
    let iban: String = h.conn.query_row(
        "SELECT replace(iban, ' ', '') FROM konto WHERE id = ?1",
        params![gem],
        |r| r.get(0),
    )?;
    let verfahren = [
        TanVerfahren {
            code: "946".into(),
            name: "App-Freigabe".into(),
            entkoppelt: true,
            version: 7,
            erste_abfrage_s: 2,
            abstand_s: 2,
            hoechstens: 120,
            ..TanVerfahren::default()
        },
        TanVerfahren {
            code: "912".into(),
            name: "SMS-TAN".into(),
            version: 7,
            erste_abfrage_s: 2,
            abstand_s: 2,
            hoechstens: 120,
            ..TanVerfahren::default()
        },
    ];
    let konten = [
        BankKonto {
            iban: iban.clone(),
            kontonr: "1111".into(),
            blz: "01234567".into(),
            name: "Girokonto".into(),
            inhaber: "Tom und Lena Muster".into(),
            waehrung: "EUR".into(),
            ..BankKonto::default()
        },
        BankKonto {
            iban: "DE00012345670000009999".into(),
            kontonr: "9999".into(),
            blz: "01234567".into(),
            name: "Sparkonto".into(),
            inhaber: "Tom und Lena Muster".into(),
            waehrung: "EUR".into(),
            ..BankKonto::default()
        },
    ];
    h.conn.execute(
        "UPDATE bank_zugang SET system_id = 'BEISPIEL-0001', bankname = 'Musterbank',
                verfahren_json = ?2, konten_json = ?3, tan_verfahren = '946', bank_iban = ?4,
                geprueft = '2026-11-28'
         WHERE konto_id = ?1",
        params![
            gem,
            serde_json::to_string(&verfahren)?,
            serde_json::to_string(&konten)?,
            iban
        ],
    )?;

    // Ein Abruf vom 28.11.: Die Bank meldete den Stand vom 27.11. – er passt zum Haushaltsbuch.
    let saldo_tag = date!(2026 - 11 - 27);
    let stand = crate::rechnen::kontostand(h, gem, saldo_tag)?;
    h.conn.execute(
        "INSERT INTO bank_abruf(konto_id, zeitpunkt, tag, von, bis, format, neu, schon_vorhanden,
                                bank_saldo_cent, saldo_tag, text)
         VALUES (?1, '2026-11-28T08:01:00Z', ?2, '2026-11-01', ?2, 'fints-camt052', 0, 0, ?3, ?4,
                 'Gemeinschaftskonto: 0 neue Umsätze, 0 schon vorhanden.')",
        params![
            gem,
            datum::iso(date!(2026 - 11 - 28)),
            stand.betrag.cent,
            datum::iso(saldo_tag)
        ],
    )?;
    debug_assert!(saldo_tag < HEUTE);
    Ok(())
}
