//! Hilfen für die Tests von Plan und Vorschau: ein kleiner erfundener Haushalt.
#![allow(dead_code)]

use kern::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use kern::datum::Tag;
use kern::{Cent, Haushalt};
use time::macros::date;

pub struct Test {
    _ordner: tempfile::TempDir,
    pub h: Haushalt,
}

pub fn haushalt() -> Test {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    // Tests dürfen nicht vom Datum des Rechners abhängen: „heute“ ist hier immer der 30.11.2026.
    kern::plan::festen_tag_setzen(&h, time::macros::date!(2026 - 11 - 30)).unwrap();
    Test { _ordner: ordner, h }
}

pub fn konto(h: &Haushalt, name: &str, art: KontoArt, saldo: i64) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name,
            bank: "Testbank",
            art,
            besitzer: "gemeinsam",
            zugang: Zugang::VonHand,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 01 - 01),
            anfangssaldo: Cent::new(saldo),
        },
    )
    .unwrap()
}

pub fn giro(h: &Haushalt, name: &str, saldo: i64) -> i64 {
    konto(h, name, KontoArt::Giro, saldo)
}

/// Bucht einen Umsatz und ruft danach wie jedes Programmteil `nach_dem_buchen` auf.
pub fn buchen(
    h: &Haushalt,
    konto_id: i64,
    tag: Tag,
    cent: i64,
    gegenpartei: &str,
    kategorie: Option<&str>,
) -> i64 {
    let id = buchungen::umsatz_erfassen(
        h,
        &NeuerUmsatz {
            konto_id,
            datum: tag,
            betrag: Cent::new(cent),
            gegenpartei,
            verwendungszweck: "",
            stufe: Stufe::Gebucht,
            quelle: "test",
            kategorie,
        },
    )
    .unwrap();
    buchungen::nach_dem_buchen(h, &[id]).unwrap();
    id
}
