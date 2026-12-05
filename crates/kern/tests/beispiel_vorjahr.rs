//! Szenario „Vorjahr“ (Vorschau): eine Kopie des Beispielhaushalts mit erfundenem Jahr davor.
//! Geprüft wird, dass ab dem 30.09.2026 alles gleich bleibt, die erfundenen Stände plausibel sind
//! und der Vorjahresvergleich Werte zeigt – vor dem 30.09.2025 aber ehrlich keine.

use kern::auswertung::{self, Abfrage, Gruppe, Kennzahl};
use kern::datum::Tag;
use kern::{Haushalt, ansicht, beispiel, rechnen};
use time::macros::date;

const HEUTE: Tag = beispiel::HEUTE;
const HAUPTKONTEN: [&str; 6] = [
    "Gemeinschaftskonto",
    "Girokonto Tom",
    "Girokonto Lena",
    "Tagesgeld",
    "Kreditkarte",
    "Bargeld",
];

/// (Kennung, Name, Stand am neuen Beginn 30.09.2025 = Anfangssaldo).
fn konten(h: &Haushalt) -> Vec<(i64, String, i64)> {
    ansicht::konten(h, HEUTE)
        .unwrap()
        .konten
        .into_iter()
        .filter(|k| HAUPTKONTEN.contains(&k.name.as_str()))
        .map(|k| {
            let beginn = rechnen::kontostand(h, k.id, beispiel::vorjahr::BEGINN).unwrap();
            (k.id, k.name, beginn.betrag.cent)
        })
        .collect()
}

fn abfrage(kennzahl: Kennzahl, gruppe: Gruppe, zeitraum: &str, vorjahr: bool) -> Abfrage {
    let mut a = Abfrage::neu(kennzahl, gruppe);
    a.zeitraum = zeitraum.into();
    a.vorjahr = vorjahr;
    a
}

#[test]
fn vorjahr_aendert_nichts_ab_oktober_2026_und_zeigt_den_vergleich() {
    let ordner = tempfile::tempdir().unwrap();
    let alt = beispiel::anlegen(&ordner.path().join("a.hhb")).unwrap();
    let neu = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    beispiel::vorjahr::ergaenzen(&neu).unwrap();

    // Gleiche Stände am 30.09.2026, am Monatswechsel und heute (Stichtag eingeschlossen).
    for ((id, name, _), (id2, _, saldo)) in konten(&alt).iter().zip(konten(&neu)) {
        for tag in [
            date!(2026 - 09 - 30),
            date!(2026 - 10 - 31),
            date!(2026 - 11 - 01),
            HEUTE,
        ] {
            assert_eq!(
                rechnen::kontostand(&alt, *id, tag).unwrap().betrag,
                rechnen::kontostand(&neu, id2, tag).unwrap().betrag,
                "{name} am {tag}"
            );
        }
        // Plausibel: kein Konto außer der Kreditkarte beginnt im Minus, und kein Stand im
        // erfundenen Jahr fällt unter null (Monatsenden).
        if name == "Kreditkarte" {
            assert_eq!(
                saldo, -30_000,
                "Kreditkarte: der September 2025, im Oktober ausgeglichen"
            );
        } else {
            assert!(saldo >= 0, "{name}: Anfangssaldo {saldo}");
            for (jahr, monat) in [(2025, 10), (2025, 12), (2026, 3), (2026, 6), (2026, 8)] {
                let tag = Tag::from_calendar_date(jahr, time::Month::try_from(monat).unwrap(), 28)
                    .unwrap();
                let stand = rechnen::kontostand(&neu, id2, tag).unwrap().betrag.cent;
                assert!(stand >= 0, "{name} am {tag}: {stand}");
            }
        }
    }

    // November 2026: dieselben Ausgaben je Kategorie wie im Beispielhaushalt.
    let a = abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieser_monat", false);
    let e_alt = auswertung::rechnen(&alt, HEUTE, &a).unwrap();
    let e_neu = auswertung::rechnen(&neu, HEUTE, &a).unwrap();
    assert_eq!(e_alt.summe.unwrap().betrag, e_neu.summe.unwrap().betrag);

    // Mit Vorjahr: November 2025 hat Werte und eine Differenz.
    let mit = auswertung::rechnen(
        &neu,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Kategorie, "dieser_monat", true),
    )
    .unwrap();
    let vorjahr = mit.vorjahr.as_ref().expect("Vorjahr");
    assert!(!vorjahr.summen.is_empty(), "Summe im Vorjahr: {vorjahr:?}");
    assert!(
        mit.reihen
            .iter()
            .filter(|r| r.schluessel.starts_with("vorjahr:"))
            .flat_map(|r| r.werte.iter())
            .any(|w| w.is_some())
    );

    // „Dieses Jahr“ je Monat mit Vorjahr: Oktober bis Dezember 2025 gefüllt, davor ehrlich leer.
    let jahr = auswertung::rechnen(
        &neu,
        HEUTE,
        &abfrage(Kennzahl::Ausgaben, Gruppe::Monat, "dieses_jahr", true),
    )
    .unwrap();
    let vj = jahr
        .reihen
        .iter()
        .find(|r| r.schluessel.starts_with("vorjahr:"))
        .expect("Reihe Vorjahr");
    let spalte = |s: &str| jahr.spalten.iter().position(|x| x.schluessel == s).unwrap();
    assert!(vj.werte[spalte("monat:2026-11")].is_some());
    assert!(vj.werte[spalte("monat:2026-10")].is_some());
    assert!(
        vj.werte[spalte("monat:2026-03")].is_none(),
        "März 2025 liegt vor dem Beginn"
    );
    // 2026 hat jetzt alle Monate bis November.
    assert!(jahr.spalten.iter().any(|s| s.schluessel == "monat:2026-01"));
}
