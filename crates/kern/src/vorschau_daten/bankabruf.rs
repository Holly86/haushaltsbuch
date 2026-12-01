//! Vorschau-Daten von S3 · Bankabruf (FinTS).
//!
//! Neben den Ansichten werden ein Abruf und eine Verbindungsprüfung **nachgespielt**: Das Ergebnis
//! läuft durch `bankabruf::eintragen` wie im Programm, aber in einem Schritt, der danach
//! zurückgenommen wird – der Beispielhaushalt bleibt unverändert, die Sätze kommen aus dem Kern.

use crate::auszug::AuszugUmsatz;
use crate::bankabruf::{
    self, Abrufergebnis, AuftragKopf, BankKonto, Format, KontoErgebnis, TanVerfahren,
    dialog::Bankdaten,
};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde_json::{Map, Value, json};
use std::time::Duration;

fn kopf(konto_ids: Vec<i64>, bankname: &str, nur_pruefen: bool) -> AuftragKopf {
    AuftragKopf {
        konto_ids,
        bankname: bankname.into(),
        nur_pruefen,
        warten: Duration::from_secs(300),
    }
}

/// Abruf des Gemeinschaftskontos ab dem 14.11. (letzter Abruf 28.11. minus 14 Tage Überlappung):
/// Die Bank liefert, was schon im Haushaltsbuch steht – nichts wird doppelt gebucht.
fn abruf_nachspielen(h: &Haushalt, heute: Tag, gem: i64) -> Ergebnis<(Value, Value)> {
    let von = datum::lesen("2026-11-14").unwrap_or(heute);
    let mut stmt = h.conn.prepare(
        "SELECT datum, betrag_cent, gegenpartei, verwendungszweck, stufe FROM umsatz
         WHERE konto_id = ?1 AND datum >= ?2 ORDER BY datum, id",
    )?;
    let umsaetze = stmt
        .query_map(params![gem, datum::iso(von)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter_map(|(d, cent, gegenpartei, zweck, stufe)| {
            Some(AuszugUmsatz {
                datum: datum::lesen(&d)?,
                wertstellung: None,
                betrag: Cent::new(cent),
                gegenpartei,
                verwendungszweck: zweck,
                mandatsreferenz: None,
                glaeubiger_id: None,
                gegen_iban: None,
                vorgemerkt: stufe == "vorgemerkt",
            })
        })
        .collect();
    let saldo = crate::rechnen::kontostand(h, gem, heute)?;
    let mut bank = Bankdaten::default();
    bank.bankname = "Musterbank".into();
    bank.benutzt = Some("946".into());
    let ergebnis = Abrufergebnis {
        bank,
        konten: vec![KontoErgebnis {
            konto_id: gem,
            format: Format::Camt052,
            umsaetze,
            saldo: Some((Cent::new(saldo.betrag.cent), heute)),
            von,
            bis: heute,
            waehrung: "EUR".into(),
        }],
        problem: None,
        nur_pruefen: false,
    };
    let punkt = h.schritt()?;
    let bericht = bankabruf::eintragen(h, heute, &kopf(vec![gem], "Musterbank", false), &ergebnis)?;
    let danach = bankabruf::abruf_ansicht(h, heute)?;
    punkt.rollback()?;
    Ok((
        serde_json::to_value(bericht)?,
        serde_json::to_value(danach)?,
    ))
}

/// „Verbindung prüfen“ für Girokonto Tom: Bank, zwei TAN-Verfahren, ein Konto.
fn pruefung_nachspielen(h: &Haushalt, heute: Tag, tom: i64) -> Ergebnis<Value> {
    let iban: String = h.conn.query_row(
        "SELECT replace(COALESCE(iban, ''), ' ', '') FROM konto WHERE id = ?1",
        params![tom],
        |r| r.get(0),
    )?;
    let mut bank = Bankdaten::default();
    bank.bankname = "Direktbank".into();
    bank.system_id = Some("BEISPIEL-0002".into());
    bank.verfahren = vec![
        TanVerfahren {
            code: "912".into(),
            name: "SMS-TAN".into(),
            version: 7,
            erste_abfrage_s: 2,
            abstand_s: 2,
            hoechstens: 120,
            ..TanVerfahren::default()
        },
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
    ];
    bank.konten = vec![BankKonto {
        iban,
        kontonr: "2222".into(),
        blz: "09876543".into(),
        name: "Girokonto".into(),
        inhaber: "Tom Muster".into(),
        waehrung: "EUR".into(),
        ..BankKonto::default()
    }];
    let ergebnis = Abrufergebnis {
        bank,
        konten: vec![],
        problem: None,
        nur_pruefen: true,
    };
    let punkt = h.schritt()?;
    let bericht = bankabruf::eintragen(h, heute, &kopf(vec![tom], "Direktbank", true), &ergebnis)?;
    let zugang = bankabruf::bankzugang_ansicht(h, tom)?;
    punkt.rollback()?;
    Ok(json!({ "bericht": bericht, "zugang": zugang }))
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let konto = |name: &str| -> Ergebnis<i64> {
        Ok(h.conn
            .query_row("SELECT id FROM konto WHERE name = ?1", params![name], |r| {
                r.get(0)
            })?)
    };
    let gem = konto("Gemeinschaftskonto")?;
    let tom = konto("Girokonto Tom")?;
    let mut zugaenge = Map::new();
    let mut stmt = h.conn.prepare("SELECT id FROM konto ORDER BY id")?;
    let ids = stmt
        .query_map([], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for id in ids {
        zugaenge.insert(
            id.to_string(),
            serde_json::to_value(bankabruf::bankzugang_ansicht(h, id)?)?,
        );
    }
    let (bericht, danach) = abruf_nachspielen(h, heute, gem)?;
    let mut pruefung = Map::new();
    pruefung.insert(tom.to_string(), pruefung_nachspielen(h, heute, tom)?);
    let mut alle = Map::new();
    alle.insert(
        "bankabruf".into(),
        json!({
            "ansicht": bankabruf::abruf_ansicht(h, heute)?,
            "zugaenge": zugaenge,
            "abruf": { "konto_id": gem, "bericht": bericht, "ansicht": danach },
            "pruefung": pruefung,
            "produktnummer_erklaerung": bankabruf::PRODUKTNUMMER_ERKLAERUNG,
        }),
    );
    Ok(alle)
}
