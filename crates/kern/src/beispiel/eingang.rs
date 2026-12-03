//! Beispielhaushalt: Ergänzungen von AP2 (siehe docs/PLAN-SCHRITT-1.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern.
//!
//! Drei Dokumente im Eingang: ein gebuchter Kontoauszug der Kreditkarte (seine Umsätze stehen
//! schon in mod.rs), ein abgelegter Garantieschein und eine Rechnung mit offener Rückfrage.

use crate::auszug::{Auszug, AuszugUmsatz, KontoHinweis};
use crate::datei::Quelle;
use crate::eingang::{self, pdf};
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt, aufgaben, datum, rechnen};
use rusqlite::params;
use time::macros::{date, datetime};

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    kreditkarten_auszug(h)?;

    let garantie = pdf::einfaches_pdf(&zeilen(&[
        "Elektrohaus Beispiel · Musterweg 5 · 30000 Beispielstadt",
        "",
        "Garantieschein",
        "",
        "Wasserkocher Modell Quelle 1,7 l",
        "Seriennummer WK-2026-004711",
        "Kaufdatum 27.11.2026",
        "Herstellergarantie 3 Jahre ab Kaufdatum",
        "",
        "Bitte zusammen mit dem Kassenbon aufbewahren.",
    ]));
    let v = eingang::aufnehmen_zum(
        h,
        &garantie,
        "Garantieschein Wasserkocher.pdf",
        datetime!(2026-11-27 12:00 UTC),
    )?;
    let frage = aufgaben::offene(h)?
        .into_iter()
        .find(|a| a.bezug.as_ref().is_some_and(|b| b.id == v.dokument_id))
        .ok_or_else(|| Fehler::Ungueltig("Beispiel: Rückfrage zum Garantieschein fehlt.".into()))?;
    aufgaben::beantworten(h, frage.id, Some("garantieschein"), Quelle::Hand)?;

    let rechnung = pdf::einfaches_pdf(&zeilen(&[
        "Druckerei Nordlicht · Musterweg 12 · 30000 Beispielstadt",
        "",
        "Rechnung Nr. 2026-118 vom 29.11.2026",
        "",
        "500 Visitenkarten, beidseitig                120,00 €",
        "Umsatzsteuer 19 %                             22,80 €",
        "Rechnungsbetrag                              142,80 €",
        "",
        "Zahlbar bis 13.12.2026 ohne Abzug.",
    ]));
    eingang::aufnehmen_zum(
        h,
        &rechnung,
        "Rechnung Druckerei Nordlicht.pdf",
        datetime!(2026-11-29 12:00 UTC),
    )?;
    Ok(())
}

fn zeilen(texte: &[&str]) -> Vec<String> {
    texte.iter().map(|t| t.to_string()).collect()
}

/// Kontoauszug der Kreditkarte 21.10.–20.11.2026, geschrieben aus den Umsätzen des Beispielhaushalts.
fn kreditkarten_auszug(h: &Haushalt) -> Ergebnis<()> {
    let (konto_id, karte): (i64, String) = h.conn.query_row(
        "SELECT id, replace(kartennummer, '•', 'X') FROM konto WHERE name = 'Kreditkarte'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let (von, bis) = (date!(2026 - 10 - 20), date!(2026 - 11 - 20));
    let anfang = Cent::new(rechnen::kontostand(h, konto_id, von)?.betrag.cent);
    let ende = Cent::new(rechnen::kontostand(h, konto_id, bis)?.betrag.cent);
    let mut stmt = h.conn.prepare(
        "SELECT datum, betrag_cent, gegenpartei, verwendungszweck FROM umsatz
         WHERE konto_id = ?1 AND datum > ?2 AND datum <= ?3 ORDER BY datum, id",
    )?;
    let umsaetze: Vec<AuszugUmsatz> = stmt
        .query_map(params![konto_id, datum::iso(von), datum::iso(bis)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .filter_map(Result::ok)
        .filter_map(|(tag, cent, gegenpartei, verwendungszweck)| {
            Some(AuszugUmsatz {
                datum: datum::lesen(&tag)?,
                wertstellung: None,
                betrag: Cent::new(cent),
                gegenpartei,
                verwendungszweck,
                mandatsreferenz: None,
                glaeubiger_id: None,
                gegen_iban: None,
                vorgemerkt: false,
            })
        })
        .collect();

    let mut text = zeilen(&[
        "Consors Finanz (erfunden)                    Kontoauszug Kreditkarte 11/2026",
        &format!("Tom und Lena Beispiel                        Kartennummer {karte}"),
        "",
        "Datum       Umsatz                                             Betrag EUR",
        &format!(
            "Alter Saldo vom {}  {:>49}",
            datum::anzeigen(von),
            anfang.zahl()
        ),
    ]);
    for u in &umsaetze {
        text.push(format!(
            "{}  {:<45} {:>12}",
            datum::anzeigen(u.datum),
            u.gegenpartei,
            u.betrag.zahl()
        ));
        if !u.verwendungszweck.is_empty() {
            text.push(format!("            {}", u.verwendungszweck));
        }
    }
    text.push(format!(
        "Neuer Saldo vom {}  {:>49}",
        datum::anzeigen(bis),
        ende.zahl()
    ));
    let auszug = Auszug {
        konto: KontoHinweis {
            iban: None,
            sonstiges: Some(format!("Kartennummer {karte}")),
        },
        von: Some(von),
        bis,
        anfangssaldo: Some(anfang),
        endsaldo: Some(ende),
        waehrung: "EUR".into(),
        umsaetze,
    };
    eingang::beispiel_auszug_eintragen(
        h,
        &pdf::einfaches_pdf(&text),
        "Kreditkarte-2026-11.pdf",
        datetime!(2026-11-21 12:00 UTC),
        konto_id,
        &auszug,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::eingang::{self, kontoauszug, pdf};
    use crate::{aufgaben, beispiel};

    #[test]
    fn beispiel_hat_drei_dokumente_und_eine_offene_rueckfrage() {
        let dir = tempfile::tempdir().unwrap();
        let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
        let ansicht = eingang::ansicht(&h).unwrap();
        let titel: Vec<&str> = ansicht.dokumente.iter().map(|d| d.titel.as_str()).collect();
        assert_eq!(
            titel,
            vec![
                "Rechnung Druckerei Nordlicht.pdf",
                "Garantieschein Wasserkocher.pdf",
                "Kontoauszug Kreditkarte 11/2026"
            ]
        );
        let pillen: Vec<&str> = ansicht
            .dokumente
            .iter()
            .map(|d| d.pille.text.as_str())
            .collect();
        assert_eq!(pillen, vec!["Rückfrage", "abgelegt", "gebucht"]);
        assert_eq!(
            ansicht.zusammenfassung,
            "3 Dokumente, 1 wartet auf eine Antwort"
        );
        assert!(
            ansicht.dokumente[0]
                .unter
                .starts_with("Art noch offen · 29.11.2026 · PDF")
        );
        let offen = aufgaben::offene(&h).unwrap();
        assert_eq!(
            offen
                .iter()
                .filter(|a| a.art.starts_with("eingang."))
                .count(),
            1
        );
    }

    #[test]
    fn der_beispiel_auszug_ist_ein_lesbarer_auszug_mit_stimmender_saldenprobe() {
        let dir = tempfile::tempdir().unwrap();
        let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
        let id = eingang::ansicht(&h).unwrap().dokumente[2].id;
        let (_, inhalt) = eingang::original(&h, id).unwrap();
        let g = kontoauszug::lesen(&pdf::lesen(&inhalt).unwrap()).unwrap();
        assert!(g.sicher);
        let a = g.auszug;
        assert!(!a.umsaetze.is_empty());
        let summe: i64 = a.umsaetze.iter().map(|u| u.betrag.als_cent()).sum();
        assert_eq!(
            a.anfangssaldo.unwrap().als_cent() + summe,
            a.endsaldo.unwrap().als_cent()
        );
        // Der Satz im Eingang nennt genau diese Umsätze.
        let text = &eingang::ansicht(&h).unwrap().dokumente[2].ergebnis;
        assert!(
            text.contains(&format!("{} neue Umsätze", a.umsaetze.len())),
            "{text}"
        );
    }
}
