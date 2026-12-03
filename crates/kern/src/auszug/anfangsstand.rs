//! Anfangsstand aus dem ersten Kontoauszug vorschlagen (Schritt 6 · R2).
//!
//! Wer ein Konto mit „heute“ und 0,00 € anlegt und danach einen älteren Kontoauszug einliest,
//! bekommt einen falschen Stand: Der Kontostand rechnet Anfangssaldo + alle Umsätze, der Auszug
//! beginnt aber mit seinem eigenen Anfangssaldo. Dann meldet der Kern eine Aufgabe
//! „Anfangsstand aus dem Kontoauszug übernehmen?“ mit „Übernehmen“ (Anfangsdatum = Tag vor
//! Auszugsbeginn, Anfangssaldo = Anfangssaldo des Auszugs) und „Nein“.
//!
//! Vorgeschlagen wird nur, wenn
//! - vor dem Auszug nichts im Konto gebucht ist (sonst fehlen Umsätze – das ist ein anderes Problem),
//! - der Auszug am oder vor dem bisherigen Anfangsdatum beginnt **oder** der Anfangssaldo 0 ist,
//! - und es nicht ohnehin passt (gleicher Saldo, Anfangsdatum vor dem Auszug).

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};

pub const ART: &str = "auszug.anfangsstand";
const UEBERNEHMEN: &str = "uebernehmen";
const NEIN: &str = "nein";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vorschlag {
    pub konto_id: i64,
    pub name: String,
    /// Neues Anfangsdatum: Tag vor Auszugsbeginn.
    pub tag: Tag,
    /// Neuer Anfangssaldo: Anfangssaldo des Auszugs.
    pub saldo: Cent,
    pub bisher_tag: Option<Tag>,
    pub bisher_saldo: Cent,
}

/// Legt ein Auszug, der am Tag `von` mit `saldo` beginnt, einen anderen Anfangsstand nahe?
pub fn vorschlag(
    h: &Haushalt,
    konto_id: i64,
    von: Tag,
    saldo: Cent,
) -> Ergebnis<Option<Vorschlag>> {
    let konto: Option<(String, String, i64, bool)> = h
        .conn
        .query_row(
            "SELECT name, anfangsdatum, anfangssaldo_cent, aktiv FROM konto WHERE id = ?1",
            params![konto_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((name, anfang, bisher, aktiv)) = konto else {
        return Ok(None);
    };
    if !aktiv {
        return Ok(None);
    }
    let davor: i64 = h.conn.query_row(
        "SELECT count(*) FROM umsatz WHERE konto_id = ?1 AND datum < ?2",
        params![konto_id, datum::iso(von)],
        |r| r.get(0),
    )?;
    if davor > 0 {
        return Ok(None);
    }
    let bisher_tag = datum::lesen(&anfang);
    let bisher_saldo = Cent::new(bisher);
    let beginnt_davor = bisher_tag.is_none_or(|t| von <= t);
    let passt = bisher_saldo == saldo && !beginnt_davor;
    if passt || !(beginnt_davor || bisher_saldo == Cent::NULL) {
        return Ok(None);
    }
    let Some(tag) = von.previous_day() else {
        return Ok(None);
    };
    Ok(Some(Vorschlag {
        konto_id,
        name,
        tag,
        saldo,
        bisher_tag,
        bisher_saldo,
    }))
}

/// Ein Schlüssel je Konto und vorgeschlagenem Anfangsstand: Derselbe Auszug noch einmal fragt
/// nach „Nein“ nicht wieder; ein früherer Auszug (anderer Vorschlag) fragt neu.
fn schluessel(v: &Vorschlag) -> String {
    format!(
        "{ART}:konto:{}:{}:{}",
        v.konto_id,
        datum::iso(v.tag),
        v.saldo.als_cent()
    )
}

/// Meldet den Vorschlag als Aufgabe. Wurde er schon mit „Nein“ beantwortet, bleibt es dabei.
pub fn melden(h: &Haushalt, v: &Vorschlag, woher: &str) -> Ergebnis<()> {
    let bisher = match v.bisher_tag {
        Some(t) => format!(
            "am {} mit {}",
            datum::anzeigen(t),
            v.bisher_saldo.anzeigen()
        ),
        None => format!("mit {}", v.bisher_saldo.anzeigen()),
    };
    let text = format!(
        "„{}“ beginnt bisher {bisher}. {woher} beginnt am {} mit {}. Übernehmen setzt den Anfangsstand auf {}: {} – dann passt der Kontostand zum Auszug.",
        v.name,
        datum::anzeigen(v.tag.next_day().unwrap_or(v.tag)),
        v.saldo.anzeigen(),
        datum::anzeigen(v.tag),
        v.saldo.anzeigen(),
    );
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel(v),
            art: ART,
            titel: "Anfangsstand aus dem Kontoauszug übernehmen?",
            text: &text,
            wichtig: false,
            faellig: None,
            bezug: Some(Bezug {
                art: "konto".into(),
                id: v.konto_id,
            }),
            antworten: vec![
                Antwort {
                    kennung: format!("{UEBERNEHMEN}:{}:{}", datum::iso(v.tag), v.saldo.als_cent()),
                    text: "Übernehmen".into(),
                },
                Antwort {
                    kennung: NEIN.into(),
                    text: "Nein".into(),
                },
            ],
        },
        false,
    )?;
    Ok(())
}

/// Nach dem Einlesen (`auszug::buchen`): genaue Werte aus dem Auszug.
pub(crate) fn nach_dem_einlesen(
    h: &Haushalt,
    konto_id: i64,
    von: Tag,
    saldo: Cent,
    kontoauszug: bool,
) -> Ergebnis<()> {
    if let Some(v) = vorschlag(h, konto_id, von, saldo)? {
        let woher = if kontoauszug {
            "Der eingelesene Kontoauszug"
        } else {
            "Der eingelesene Export"
        };
        melden(h, &v, woher)?;
    }
    Ok(())
}

/// Liest „uebernehmen:2026-09-29:77447“.
fn antwort_lesen(kennung: &str) -> Option<(Tag, Cent)> {
    let mut teile = kennung.split(':');
    if teile.next()? != UEBERNEHMEN {
        return None;
    }
    let tag = datum::lesen(teile.next()?)?;
    let cent = teile.next()?.parse::<i64>().ok()?;
    Some((tag, Cent::new(cent)))
}

fn vorgeschlagen(a: &Aufgabe) -> Option<(Tag, Cent)> {
    a.antworten.iter().find_map(|x| antwort_lesen(&x.kennung))
}

/// Hält die Aufgaben aktuell (aus „Zu erledigen“ gerufen):
/// - Ein offener Vorschlag, der nicht mehr passt (Anfangsstand inzwischen von Hand richtig,
///   ältere Umsätze dazugekommen), erledigt sich von selbst.
/// - Für Auszüge, die vor dieser Programmversion eingelesen wurden, wird der Vorschlag aus dem
///   Gespeicherten nachgeholt: Anfangssaldo = Endsaldo des Nachweises − Umsätze des Auszugs,
///   Beginn = erster Umsatz des Auszugs (den genauen Auszugsbeginn hat die Datei nicht gemerkt).
pub fn aktualisieren(h: &Haushalt) -> Ergebnis<()> {
    h.schreibbar()?;
    for a in aufgaben::offene(h)?.into_iter().filter(|a| a.art == ART) {
        let gilt = match (vorgeschlagen(&a), a.bezug.as_ref()) {
            (Some((tag, saldo)), Some(b)) => match tag.next_day() {
                Some(von) => vorschlag(h, b.id, von, saldo)?
                    .is_some_and(|v| v.tag == tag && v.saldo == saldo),
                None => false,
            },
            _ => false,
        };
        if !gilt {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }

    // Je Konto der früheste Kontoauszug mit Nachweis.
    let mut stmt = h.conn.prepare(
        "SELECT n.konto_id, CAST(substr(n.quelle, 10) AS INTEGER), n.endsaldo_cent,
                (SELECT min(uq.datum) FROM umsatz_quelle uq
                   JOIN umsatz u ON u.id = uq.umsatz_id
                  WHERE uq.herkunft_id = CAST(substr(n.quelle, 10) AS INTEGER) AND u.konto_id = n.konto_id),
                (SELECT COALESCE(sum(uq.betrag_cent), 0) FROM umsatz_quelle uq
                   JOIN umsatz u ON u.id = uq.umsatz_id
                  WHERE uq.herkunft_id = CAST(substr(n.quelle, 10) AS INTEGER) AND u.konto_id = n.konto_id
                    AND uq.vorgemerkt = 0)
         FROM nachweis n JOIN konto k ON k.id = n.konto_id
         WHERE n.quelle LIKE 'herkunft:%' AND k.aktiv = 1
         ORDER BY n.konto_id, 4",
    )?;
    let zeilen: Vec<(i64, i64, i64, Option<String>, i64)> = stmt
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut gesehen = std::collections::HashSet::new();
    for (konto_id, _herkunft_id, endsaldo, erster, summe) in zeilen {
        let Some(von) = erster.as_deref().and_then(datum::lesen) else {
            continue;
        };
        if !gesehen.insert(konto_id) {
            continue;
        }
        // Nur nachholen, wenn für das Konto noch nie gefragt wurde.
        let schon: i64 = h.conn.query_row(
            "SELECT count(*) FROM aufgabe WHERE schluessel LIKE ?1",
            params![format!("{ART}:konto:{konto_id}:%")],
            |r| r.get(0),
        )?;
        if schon > 0 {
            continue;
        }
        let saldo = Cent::new(endsaldo - summe);
        if let Some(v) = vorschlag(h, konto_id, von, saldo)? {
            melden(h, &v, "Der eingelesene Kontoauszug")?;
        }
    }
    Ok(())
}

/// Antwort auf „Anfangsstand aus dem Kontoauszug übernehmen?“.
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    let Some((tag, saldo)) = antwort.and_then(antwort_lesen) else {
        return Ok(()); // „Nein“: nichts ändern, die Aufgabe kommt nicht wieder.
    };
    let konto_id = aufgabe
        .bezug
        .as_ref()
        .filter(|b| b.art == "konto")
        .map(|b| b.id)
        .ok_or_else(|| Fehler::Ungueltig("Zu dieser Frage gehört kein Konto.".into()))?;
    let davor: i64 = h.conn.query_row(
        "SELECT count(*) FROM umsatz WHERE konto_id = ?1 AND datum <= ?2",
        params![konto_id, datum::iso(tag)],
        |r| r.get(0),
    )?;
    if davor > 0 {
        return Err(Fehler::Ungueltig(format!(
            "Inzwischen gibt es Umsätze bis zum {} – der Vorschlag passt nicht mehr. Bitte den Anfangsstand unter System › Konten und Banken prüfen.",
            datum::anzeigen(tag)
        )));
    }
    h.conn.execute(
        "UPDATE konto SET anfangsdatum = ?2, anfangssaldo_cent = ?3 WHERE id = ?1",
        params![konto_id, datum::iso(tag), saldo.als_cent()],
    )?;
    let name: String = h.conn.query_row(
        "SELECT name FROM konto WHERE id = ?1",
        params![konto_id],
        |r| r.get(0),
    )?;
    h.protokollieren(
        Quelle::Hand,
        "konto",
        &format!(
            "Anfangsstand von „{name}“ aus dem Kontoauszug übernommen: {} am {}",
            saldo.anzeigen(),
            datum::anzeigen(tag)
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auszug::{self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis};
    use crate::buchungen::{self, KontoArt, NeuesKonto, Zugang};
    use crate::rechnen;
    use time::macros::date;

    /// Konto wie gemeldet: Anfangsdatum „heute“ (03.12.2026), Anfangssaldo 0,00 €.
    fn konto(h: &Haushalt, anfang: Tag, saldo: i64) -> i64 {
        buchungen::konto_anlegen(
            h,
            &NeuesKonto {
                name: "Girokonto Lena",
                bank: "Erfundene Bank",
                art: KontoArt::Giro,
                besitzer: "gemeinsam",
                zugang: Zugang::Auszug,
                haushaltskonto: true,
                anfangsdatum: anfang,
                anfangssaldo: Cent::new(saldo),
            },
        )
        .unwrap()
    }

    fn umsatz(tag: Tag, cent: i64, wer: &str) -> AuszugUmsatz {
        AuszugUmsatz {
            datum: tag,
            wertstellung: None,
            betrag: Cent::new(cent),
            gegenpartei: wer.into(),
            verwendungszweck: "Einkauf".into(),
            mandatsreferenz: None,
            glaeubiger_id: None,
            gegen_iban: None,
            vorgemerkt: false,
        }
    }

    /// Auszug 30.09.–30.10.2026, Anfangssaldo 900,00 €, Endsaldo 774,47 €.
    fn oktober() -> Auszug {
        Auszug {
            konto: KontoHinweis::default(),
            von: Some(date!(2026 - 09 - 30)),
            bis: date!(2026 - 10 - 30),
            anfangssaldo: Some(Cent::new(90_000)),
            endsaldo: Some(Cent::new(77_447)),
            waehrung: "EUR".into(),
            umsaetze: vec![
                umsatz(date!(2026 - 10 - 02), -10_053, "Bäckerei Korn"),
                umsatz(date!(2026 - 10 - 15), -2_500, "Drogerie Hell"),
            ],
        }
    }

    fn einlesen(h: &Haushalt, konto: i64, a: &Auszug) {
        auszug::buchen(
            h,
            konto,
            a,
            &Herkunftsangabe {
                art: HerkunftArt::Auszug,
                bezeichnung: "Kontoauszug 10/2026",
                format: "test",
                dokument_id: None,
                datei_hash: None,
            },
        )
        .unwrap();
    }

    fn offene(h: &Haushalt) -> Vec<Aufgabe> {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art == ART)
            .collect()
    }

    fn haushalt() -> (tempfile::TempDir, Haushalt) {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        (tmp, h)
    }

    #[test]
    fn gemeldeter_fall_konto_heute_mit_null_dann_aelterer_auszug() {
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 12 - 03), 0);
        einlesen(&h, k, &oktober());
        // Ohne Übernahme ist der Stand falsch: 0 € + Umsätze statt Endsaldo des Auszugs.
        let falsch = rechnen::kontostand(&h, k, date!(2026 - 10 - 30)).unwrap();
        assert_eq!(falsch.betrag.cent, -12_553);

        let a = offene(&h);
        assert_eq!(a.len(), 1, "genau ein Vorschlag");
        assert_eq!(a[0].titel, "Anfangsstand aus dem Kontoauszug übernehmen?");
        assert!(
            a[0].text.contains("am 03.12.2026 mit 0,00 €"),
            "{}",
            a[0].text
        );
        assert!(
            a[0].text.contains("am 30.09.2026 mit 900,00 €"),
            "{}",
            a[0].text
        );
        assert!(
            a[0].text.contains("auf 29.09.2026: 900,00 €"),
            "{}",
            a[0].text
        );
        let texte: Vec<_> = a[0].antworten.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(texte, ["Übernehmen", "Nein"]);

        let kennung = a[0].antworten[0].kennung.clone();
        aufgaben::beantworten(&h, a[0].id, Some(&kennung), Quelle::Hand).unwrap();
        let (anfang, saldo): (String, i64) = h
            .conn
            .query_row(
                "SELECT anfangsdatum, anfangssaldo_cent FROM konto WHERE id = ?1",
                params![k],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((anfang.as_str(), saldo), ("2026-09-29", 90_000));
        let richtig = rechnen::kontostand(&h, k, date!(2026 - 10 - 30)).unwrap();
        assert_eq!(richtig.betrag.cent, 77_447, "Stand = Endsaldo des Auszugs");
        assert!(offene(&h).is_empty());
        // Später nachsehen meldet nichts Neues.
        aktualisieren(&h).unwrap();
        assert!(offene(&h).is_empty());
    }

    #[test]
    fn kein_vorschlag_wenn_alles_passt() {
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 09 - 29), 90_000);
        einlesen(&h, k, &oktober());
        aktualisieren(&h).unwrap();
        assert!(offene(&h).is_empty());
        // Auch ein früheres Anfangsdatum mit passendem Saldo passt.
        let (_t2, h2) = haushalt();
        let k2 = konto(&h2, date!(2026 - 01 - 01), 90_000);
        einlesen(&h2, k2, &oktober());
        aktualisieren(&h2).unwrap();
        assert!(offene(&h2).is_empty());
    }

    #[test]
    fn kein_vorschlag_wenn_davor_schon_gebucht_ist() {
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 01 - 01), 0);
        buchungen::umsatz_erfassen(
            &h,
            &buchungen::NeuerUmsatz {
                konto_id: k,
                datum: date!(2026 - 09 - 01),
                betrag: Cent::new(-1_000),
                gegenpartei: "Bäckerei Korn",
                verwendungszweck: "",
                stufe: crate::buchungen::Stufe::Gebucht,
                quelle: "hand",
                kategorie: None,
            },
        )
        .unwrap();
        einlesen(&h, k, &oktober());
        aktualisieren(&h).unwrap();
        assert!(
            offene(&h).is_empty(),
            "dann fehlen Umsätze – kein falscher Anfangsstand"
        );
    }

    #[test]
    fn kein_vorschlag_bei_eingetragenem_anfangssaldo_vor_dem_auszug() {
        // Anfangsstand von Hand eingetragen, Auszug beginnt später mit anderem Saldo: Dazwischen
        // fehlen Umsätze. Den Anfangsstand zu überschreiben würde die Lücke verdecken.
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 06 - 30), 50_000);
        einlesen(&h, k, &oktober());
        assert!(offene(&h).is_empty());
    }

    #[test]
    fn nein_bleibt_nein() {
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 12 - 03), 0);
        einlesen(&h, k, &oktober());
        let a = offene(&h).remove(0);
        aufgaben::beantworten(&h, a.id, Some(NEIN), Quelle::Hand).unwrap();
        aktualisieren(&h).unwrap();
        einlesen(&h, k, &oktober()); // derselbe Auszug noch einmal
        aktualisieren(&h).unwrap();
        assert!(offene(&h).is_empty());
        let saldo: i64 = h
            .conn
            .query_row(
                "SELECT anfangssaldo_cent FROM konto WHERE id = ?1",
                params![k],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(saldo, 0, "nichts geändert");
    }

    #[test]
    fn vorschlag_erledigt_sich_wenn_von_hand_korrigiert() {
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 12 - 03), 0);
        einlesen(&h, k, &oktober());
        assert_eq!(offene(&h).len(), 1);
        h.conn
            .execute(
                "UPDATE konto SET anfangsdatum = '2026-09-29', anfangssaldo_cent = 90000 WHERE id = ?1",
                params![k],
            )
            .unwrap();
        aktualisieren(&h).unwrap();
        assert!(offene(&h).is_empty());
    }

    #[test]
    fn frueher_eingelesener_auszug_wird_nachgeholt() {
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 12 - 03), 0);
        einlesen(&h, k, &oktober());
        // So sah es vor dieser Programmversion aus: Auszug gebucht, aber keine Aufgabe.
        h.conn
            .execute("DELETE FROM aufgabe WHERE art = ?1", params![ART])
            .unwrap();
        aktualisieren(&h).unwrap();
        let a = offene(&h);
        assert_eq!(a.len(), 1);
        // Der genaue Auszugsbeginn ist nicht gespeichert: Tag vor dem ersten Umsatz.
        assert_eq!(
            vorgeschlagen(&a[0]),
            Some((date!(2026 - 10 - 01), Cent::new(90_000)))
        );
        let kennung = a[0].antworten[0].kennung.clone();
        aufgaben::beantworten(&h, a[0].id, Some(&kennung), Quelle::Hand).unwrap();
        let stand = rechnen::kontostand(&h, k, date!(2026 - 10 - 30)).unwrap();
        assert_eq!(stand.betrag.cent, 77_447);
    }

    #[test]
    fn ohne_stimmende_saldenprobe_kein_vorschlag() {
        let (_t, h) = haushalt();
        let k = konto(&h, date!(2026 - 12 - 03), 0);
        let mut a = oktober();
        a.endsaldo = Some(Cent::new(1));
        einlesen(&h, k, &a);
        aktualisieren(&h).unwrap();
        assert!(offene(&h).is_empty());
    }
}
