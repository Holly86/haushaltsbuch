//! Beispielhaushalt: Ergänzungen von Schritt 9 · G (Erstattungen dem Kauf zuordnen).
//! Nur erfundene Daten mit runden Beträgen. Die Kontostände am 30.11.2026 bleiben gleich: Alle
//! Buchungen liegen auf dem Girokonto Lena (letzter Auszug 31.10.) und ergeben zusammen 0,00 €.
//!
//! - Modeversand: Bestellung 60 € am 03.11., ganz zurückgeschickt, Gutschrift 12.11. → automatisch
//!   verbunden.
//! - Sportversand: Bestellung 80 € am 05.11., ein Teil zurück, Gutschrift 30 € am 17.11. →
//!   Vorschlag, angenommen („teilweise erstattet“).
//! - Haushaltsversand: Stabmixer 50 € (online, Gegenstand unter Besitz mit Rückgabefrist) am
//!   06.11., zurückgegeben, Gutschrift 18.11. → automatisch verbunden, Gegenstand „zurückgegeben“.
//! - Buchversand: zwei Bestellungen über je 25 € (09.11., 13.11.), Gutschrift 25 € am 23.11. →
//!   bleibt als Vorschlag in „Zu erledigen“ (welcher Kauf?).
//! - Verkauf eines Kinderwagens, 75 € am 25.11. (gleicht das Konto aus, keine Erstattung).

use crate::besitz::{self, NeuerKauf, lesen::Position};
use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::datei::Quelle;
use crate::geld::Cent;
use crate::kategorien::erstattungen;
use crate::{Ergebnis, Fehler, Haushalt, aufgaben, datum};

/// (Tag, Cent, Gegenpartei, Verwendungszweck, Kategorie)
const UMSAETZE: &[(&str, i64, &str, &str, &str)] = &[
    (
        "2026-11-03",
        -6000,
        "Modeversand Beispiel",
        "Bestellung 10-4471",
        "Persönliches › Kleidung",
    ),
    (
        "2026-11-05",
        -8000,
        "Sportversand Beispiel",
        "Bestellung 2 Artikel",
        "Freizeit › Sport und Verein",
    ),
    (
        "2026-11-06",
        -5000,
        "Haushaltsversand Beispiel",
        "Stabmixer",
        "Haushalt › Haushaltswaren",
    ),
    (
        "2026-11-09",
        -2500,
        "Buchversand Beispiel",
        "Bestellung Kinderbuch",
        "Freizeit › Bücher und Medien",
    ),
    (
        "2026-11-12",
        6000,
        "MODEVERSAND BEISPIEL GMBH",
        "Gutschrift Rücksendung 10-4471",
        "",
    ),
    (
        "2026-11-13",
        -2500,
        "Buchversand Beispiel",
        "Bestellung Kinderbuch",
        "Freizeit › Bücher und Medien",
    ),
    (
        "2026-11-17",
        3000,
        "Sportversand Beispiel",
        "Gutschrift Teilrücksendung",
        "",
    ),
    (
        "2026-11-18",
        5000,
        "Haushaltsversand Beispiel",
        "Gutschrift Rückgabe Stabmixer",
        "",
    ),
    (
        "2026-11-23",
        2500,
        "Buchversand Beispiel",
        "Gutschrift",
        "Freizeit › Bücher und Medien",
    ),
    (
        "2026-11-25",
        7500,
        "Anna Muster",
        "Kinderwagen, danke",
        "Sonstige Einnahmen › Verkäufe",
    ),
];

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    let lena: i64 = h.conn.query_row(
        "SELECT id FROM konto WHERE name = 'Girokonto Lena'",
        [],
        |r| r.get(0),
    )?;
    // Der Stabmixer steht schon unter Besitz und wartet auf seine Zahlung.
    besitz::kauf_anlegen(
        h,
        &NeuerKauf {
            name: "Stabmixer".into(),
            haendler: "Haushaltsversand Beispiel".into(),
            kaufdatum: datum::lesen("2026-11-06"),
            lieferdatum: datum::lesen("2026-11-07"),
            preis: Some(Cent::new(5000)),
            online: true,
            betrieb: false,
            seriennummer: String::new(),
            garantie_monate: None,
            notiz: String::new(),
            positionen: vec![Position {
                text: "Stabmixer".into(),
                menge: 1,
                betrag: Cent::new(5000),
            }],
            zahlung: None,
        },
        Quelle::Hand,
    )?;
    let mut ids = Vec::new();
    for (tag, cent, gegenpartei, zweck, kategorie) in UMSAETZE {
        ids.push(buchungen::umsatz_erfassen(
            h,
            &NeuerUmsatz {
                konto_id: lena,
                datum: datum::lesen(tag).expect("Beispieldaten haben gültige Daten"),
                betrag: Cent::new(*cent),
                gegenpartei,
                verwendungszweck: zweck,
                stufe: Stufe::Gebucht,
                quelle: "beispiel",
                kategorie: (!kategorie.is_empty()).then_some(*kategorie),
            },
        )?);
    }
    // Wie beim Einlesen: dieselbe Kette nach dem Buchen.
    buchungen::nach_dem_buchen(h, &ids)?;
    // Die Teilrücksendung hat Lena in „Zu erledigen“ bestätigt.
    let teil = aufgaben::offene(h)?
        .into_iter()
        .find(|a| a.art == erstattungen::ART_VORSCHLAG && a.titel.contains("Sportversand"))
        .ok_or_else(|| {
            Fehler::Ungueltig("Beispiel: Vorschlag zur Teilrücksendung fehlt.".into())
        })?;
    let antwort = teil
        .antworten
        .first()
        .map(|a| a.kennung.clone())
        .unwrap_or_default();
    aufgaben::beantworten(h, teil.id, Some(&antwort), Quelle::Hand)?;
    // Der Stabmixer wurde erst nach der Gutschrift mit seiner Zahlung verknüpft: Vermerk nachziehen.
    erstattungen::aufgaben_aktualisieren(h)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::kategorien::{erstattungen, liste};
    use crate::{aufgaben, beispiel, besitz, rechnen};

    #[test]
    fn beispiel_zeigt_alle_erstattungsfaelle_ohne_kontostaende_zu_aendern() {
        let dir = tempfile::tempdir().unwrap();
        let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
        let stand = |name: &str| -> String {
            let id: i64 = h
                .conn
                .query_row("SELECT id FROM konto WHERE name = ?1", [name], |r| r.get(0))
                .unwrap();
            rechnen::kontostand(&h, id, beispiel::HEUTE)
                .unwrap()
                .betrag
                .text
        };
        assert_eq!(stand("Girokonto Lena"), "1.046,15 €");
        let zeilen: Vec<(String, String, String)> = h
            .conn
            .prepare(
                "SELECT g.gegenpartei, a.datum, e.herkunft FROM erstattung e
                 JOIN umsatz g ON g.id = e.gutschrift_umsatz_id
                 JOIN umsatz a ON a.id = e.ausgabe_umsatz_id ORDER BY g.datum",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            zeilen,
            [
                (
                    "MODEVERSAND BEISPIEL GMBH".into(),
                    "2026-11-03".into(),
                    "automatisch".into()
                ),
                (
                    "Sportversand Beispiel".into(),
                    "2026-11-05".into(),
                    "vorschlag_bestaetigt".into()
                ),
                (
                    "Haushaltsversand Beispiel".into(),
                    "2026-11-06".into(),
                    "automatisch".into()
                ),
            ]
        );
        let offen: Vec<String> = aufgaben::offene(&h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art == erstattungen::ART_VORSCHLAG)
            .map(|a| a.titel)
            .collect();
        assert_eq!(
            offen,
            ["Gutschrift 25,00 € von Buchversand Beispiel – zu welchem Kauf gehört sie?"]
        );
        let stabmixer = besitz::kaeufe(&h)
            .unwrap()
            .into_iter()
            .find(|k| k.name == "Stabmixer")
            .unwrap();
        assert_eq!(stabmixer.rueckgabe.as_deref(), Some("zurueckgegeben"));
        // Die Liste kennzeichnet die Erstattungen.
        let a = liste::ansicht(&h, beispiel::HEUTE, &liste::Anfrage::default()).unwrap();
        let kurz: Vec<&str> = a
            .erstattung_marken
            .values()
            .map(|m| m.kurz.as_str())
            .collect();
        assert!(kurz.contains(&"teilweise erstattet"), "{kurz:?}");
        assert!(kurz.contains(&"erstattet"), "{kurz:?}");
        assert!(kurz.contains(&"Erstattung"), "{kurz:?}");
    }
}
