//! Beispielhaushalt: Ergänzungen von P4 (siehe docs/PLAN-SCHRITT-2.md).
//! Nur erfundene Daten. Die Kontostände aus mod.rs dürfen sich dadurch nicht ändern:
//! Hier werden nur Gegenstände, ein Stromzähler und Verknüpfungen zu vorhandenen Umsätzen angelegt.
//!
//! - Wasserkocher (online, 20.11.): Rückgabe bis 04.12. → steht in „Zu erledigen“;
//!   Zahlung von der Kreditkarte selbst gefunden; Garantieschein aus dem Eingang angehängt.
//! - Kopfhörer (online bestellt 08.11., geliefert 24.11.): Rückgabe bis 08.12.
//! - Sofa Lindholm (Laden, 23.11.): wartet auf die Zahlung.
//! - Waschmaschine (März 2026) mit 5 Jahren Herstellergarantie, Kinderfahrrad, Kaffeemaschine:
//!   vor Beginn der Buchungen bezahlt.
//! - Stromzähler mit Tarif und fünf Ablesungen; die Hochrechnung bleibt im Rahmen.

use super::HEUTE;
use crate::besitz::{self, NeuerKauf, lesen::Position};
use crate::datei::Quelle;
use crate::energie::{self, TarifEingabe, ZaehlerEingabe};
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt, aufgaben, datum};

fn tag(text: &str) -> Option<crate::datum::Tag> {
    datum::lesen(text)
}

#[allow(clippy::too_many_arguments)]
fn kauf(
    name: &str,
    haendler: &str,
    kaufdatum: &str,
    lieferdatum: Option<&str>,
    cent: i64,
    online: bool,
    seriennummer: &str,
    garantie_monate: Option<u32>,
    zahlung: Option<&str>,
) -> NeuerKauf {
    NeuerKauf {
        name: name.into(),
        haendler: haendler.into(),
        kaufdatum: tag(kaufdatum),
        lieferdatum: lieferdatum.and_then(tag),
        preis: Some(Cent::new(cent)),
        online,
        betrieb: false,
        seriennummer: seriennummer.into(),
        garantie_monate,
        notiz: String::new(),
        positionen: vec![Position {
            text: name.into(),
            menge: 1,
            betrag: Cent::new(cent),
        }],
        zahlung: zahlung.map(Into::into),
    }
}

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let kaeufe = [
        kauf(
            "Kaffeemaschine",
            "Onlineshop",
            "2025-02-02",
            None,
            18900,
            true,
            "",
            None,
            Some("keine"),
        ),
        kauf(
            "Waschmaschine Frontlader 8 kg",
            "Elektromarkt Hafenstadt",
            "2026-03-12",
            None,
            59900,
            false,
            "WM-8-330271",
            Some(60),
            Some("keine"),
        ),
        kauf(
            "Kinderfahrrad 20 Zoll",
            "Fahrradladen Speiche",
            "2026-04-18",
            None,
            27900,
            false,
            "",
            Some(24),
            Some("keine"),
        ),
        kauf(
            "Kopfhörer Funk",
            "Onlineshop",
            "2026-11-08",
            Some("2026-11-24"),
            17827,
            true,
            "",
            None,
            None,
        ),
        kauf(
            "Wasserkocher",
            "Onlineshop",
            "2026-11-20",
            Some("2026-11-20"),
            3995,
            true,
            "",
            None,
            None,
        ),
        kauf(
            "Sofa Lindholm 3-Sitzer",
            "Möbelhaus Nordwerk",
            "2026-11-23",
            None,
            89900,
            false,
            "LH-2026-0815",
            None,
            None,
        ),
    ];
    let mut wasserkocher = None;
    for k in &kaeufe {
        let id = besitz::kauf_anlegen(h, k, Quelle::Hand)?;
        if k.name == "Wasserkocher" {
            wasserkocher = Some(id);
        }
    }
    let wasserkocher = wasserkocher.expect("Beispiel hat einen Wasserkocher");

    // Der Garantieschein aus dem Eingang (beispiel/eingang.rs) kam vor den Käufen an: Seine Rückfrage
    // bekommt jetzt die passenden Vorschläge und wird beantwortet.
    let schein: i64 = h.conn.query_row(
        "SELECT id FROM dokument WHERE art = 'garantieschein' ORDER BY id LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    besitz::dokument_abgelegt(h, schein, "garantieschein")?;
    let frage = aufgaben::offene(h)?
        .into_iter()
        .find(|a| a.art == besitz::ART_GARANTIE)
        .ok_or_else(|| Fehler::Ungueltig("Beispiel: Rückfrage zum Garantieschein fehlt.".into()))?;
    aufgaben::beantworten(
        h,
        frage.id,
        Some(&format!("kauf:{wasserkocher}")),
        Quelle::Hand,
    )?;

    let strom = energie::zaehler_speichern(
        h,
        &ZaehlerEingabe {
            id: None,
            art: "strom".into(),
            name: "Strom Wohnung".into(),
            nummer: "1ESY 0012 3456".into(),
            einheit: String::new(),
            anbieter: "Stadtwerke".into(),
            abrechnung_von: "01.01.2026".into(),
            abrechnung_bis: "31.12.2026".into(),
        },
    )?;
    energie::tarif_speichern(
        h,
        &TarifEingabe {
            zaehler_id: strom,
            gueltig_ab: "01.01.2026".into(),
            arbeitspreis: "32,00".into(),
            grundpreis: "13,50".into(),
            grundpreis_je: "monat".into(),
            abschlag: "96,00".into(),
        },
    )?;
    for (tag, stand) in [
        ("01.01.2026", "41.250"),
        ("01.04.2026", "42.010"),
        ("01.07.2026", "42.700"),
        ("01.10.2026", "43.290"),
        ("28.11.2026", "43.920"),
    ] {
        energie::ablesung_erfassen(h, strom, tag, stand)?;
    }

    besitz::aufgaben_aktualisieren(h, HEUTE)?;
    energie::aufgaben_aktualisieren(h, HEUTE)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{aufgaben, beispiel, besitz, energie, rechnen};

    #[test]
    fn beispiel_hat_gegenstaende_fristen_und_einen_stromzaehler() {
        let dir = tempfile::tempdir().unwrap();
        let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
        let a = besitz::ansicht::besitz(&h, beispiel::HEUTE).unwrap();
        let namen: Vec<&str> = a.gegenstaende.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            namen,
            vec![
                "Sofa Lindholm 3-Sitzer",
                "Wasserkocher",
                "Kopfhörer Funk",
                // Schritt 9 · G: zurückgegeben (beispiel/erstattungen.rs)
                "Stabmixer",
                "Kinderfahrrad 20 Zoll",
                "Waschmaschine Frontlader 8 kg",
                "Kaffeemaschine"
            ]
        );
        let fristen: Vec<&str> = a
            .gegenstaende
            .iter()
            .map(|g| g.frist.text.as_str())
            .collect();
        assert_eq!(fristen[1], "Rückgabe bis 04.12. · noch 4 Tage");
        assert_eq!(fristen[2], "Rückgabe bis 08.12.2026");
        assert_eq!(fristen[0], "Beweislastumkehr bis 23.11.2027");
        assert!(a.gegenstaende[0].unter.ends_with("wartet auf Zahlung"));
        // Wasserkocher und Kopfhörer haben ihre Zahlung selbst gefunden.
        for k in besitz::kaeufe(&h).unwrap() {
            let erwartet = match k.name.as_str() {
                "Wasserkocher" | "Kopfhörer Funk" | "Stabmixer" => "verknuepft",
                "Sofa Lindholm 3-Sitzer" => "wartet",
                _ => "keine",
            };
            assert_eq!(k.zahlung, erwartet, "{}", k.name);
        }
        // Garantieschein hängt am Wasserkocher: 3 Jahre ab 20.11.2026, Seriennummer übernommen.
        let w = besitz::kaeufe(&h)
            .unwrap()
            .into_iter()
            .find(|k| k.name == "Wasserkocher")
            .unwrap();
        assert_eq!(w.garantie_monate, Some(36));
        assert_eq!(w.seriennummer, "WK-2026-004711");
        assert_eq!(besitz::belege(&h, w.id).unwrap().len(), 1);
        // Genau eine Besitz-Aufgabe (Rückgabe Wasserkocher), keine Energie-Aufgabe, keine offene Rückfrage.
        let offen = aufgaben::offene(&h).unwrap();
        let besitz_aufgaben: Vec<_> = offen
            .iter()
            .filter(|a| a.art.starts_with("besitz.") || a.art.starts_with("energie."))
            .collect();
        assert_eq!(besitz_aufgaben.len(), 1, "{besitz_aufgaben:?}");
        assert_eq!(
            besitz_aufgaben[0].titel,
            "„Wasserkocher“ behalten? Rückgabe bis 04.12."
        );
        // Kontostände unverändert (Mockup): 8.111,20 €
        assert_eq!(
            rechnen::auf_allen_konten(&h, beispiel::HEUTE)
                .unwrap()
                .betrag
                .text,
            "8.111,20 €"
        );
        let e = energie::ansicht(&h, beispiel::HEUTE).unwrap();
        let k = e.zaehler[0].hochrechnung.as_ref().unwrap();
        assert_eq!(k.titel, "Voraussichtliche Erstattung");
        assert_eq!(k.betrag.text, "etwa 48 €");
        assert_eq!(k.betrag.cent, 4_784);
    }
}
