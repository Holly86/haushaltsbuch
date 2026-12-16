//! Der Beispielhaushalt: vollständig erfundene Daten zum Ausprobieren und für Tests.
//! Namen, Firmen und Beträge sind ausgedacht. Echte Daten gehören nie hierher.
//!
//! Die Stände am 30.11.2026 entsprechen den Mockups:
//! Gemeinschaftskonto 2.184,37 · Girokonto Tom 612,40 · Girokonto Lena 1.046,15 ·
//! Tagesgeld 4.500,00 · Kreditkarte −318,22 · Bargeld 86,50 · zusammen 8.111,20 €.

use crate::buchungen::{self, KontoArt, NeuerUmsatz, NeuesKonto, Stufe, Zugang};
use crate::datei::Haushalt;
use crate::datum;
use crate::fehler::Ergebnis;
use crate::geld::Cent;
use std::path::Path;
use time::Date;
use time::macros::date;

/// Erfundene Passphrase des Beispielhaushalts. Kein Geheimnis.
pub const PASSPHRASE: &str = "beispielhaushalt";
pub const NAME: &str = "Beispielhaushalt";
/// Fester „Heute“-Tag für Vorschau und Tests, damit Bilder und Zahlen gleich bleiben.
pub const HEUTE: Date = date!(2026 - 11 - 30);

const GEM: usize = 0;
const TOM: usize = 1;
const LENA: usize = 2;
const TG: usize = 3;
const KK: usize = 4;
const BAR: usize = 5;

mod abschluss;
pub mod analyse; // Schritt 10 · I (Szenario „Aufgefallen“ nur für die Vorschau)
mod aufgaben;
pub mod berichte; // Schritt 10 · R (Szenario „Dezember“ nur für die Vorschau)
mod besitz;
mod eingang;
mod erstattungen; // Schritt 9 · G
mod import;
mod kategorien;
mod ki;
mod plan;
mod vertraege;
// Schritt 3
mod betrieb;
mod nebenkosten;
mod paperless;
mod steuermappe;
// Schritt 4
mod einstellungen;
mod kurse;
mod notfall;
mod schlagwoerter; // Schritt 8 · S
// Schritt 8
mod jahresabschluss;
pub mod vorjahr; // Szenario „Vorjahr“ (nur Vorschau)

use Stufe::{Gebucht as G, Nachgewiesen as N, Vorgemerkt as V};

/// (Konto, Datum, Cent, Gegenpartei, Verwendungszweck, Stufe, Kategorie)
type Zeile = (
    usize,
    &'static str,
    i64,
    &'static str,
    &'static str,
    Stufe,
    &'static str,
);

const UMSAETZE: &[Zeile] = &[
    // ── Oktober 2026 ──
    (
        GEM,
        "2026-10-01",
        180000,
        "Girokonto Tom",
        "Umbuchung Haushaltsgeld",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-10-01",
        170200,
        "Girokonto Lena",
        "Umbuchung Haushaltsgeld",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-10-01",
        -124000,
        "Hausverwaltung Beispiel",
        "Miete 10/2026",
        N,
        "Wohnen",
    ),
    (
        GEM,
        "2026-10-01",
        -18640,
        "Versicherung Muster AG",
        "Beiträge 10/2026",
        N,
        "Versicherungen",
    ),
    (
        GEM,
        "2026-10-04",
        -23488,
        "REWE Markt",
        "Kartenzahlung",
        N,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-10-05",
        -40218,
        "Consors Finanz",
        "Kreditkartenabrechnung 09/2026",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-10-05",
        -13500,
        "Tagesgeld",
        "Rücklagen Urlaub und Kfz",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-10-06",
        -20000,
        "Geldautomat",
        "Bargeldauszahlung",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-10-11",
        -28145,
        "REWE Markt",
        "Kartenzahlung",
        N,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-10-14",
        -9130,
        "Drogerie Beispiel",
        "Kartenzahlung",
        N,
        "Haushalt",
    ),
    (
        GEM,
        "2026-10-18",
        -31277,
        "REWE Markt",
        "Kartenzahlung",
        N,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-10-21",
        -9600,
        "Stadtwerke",
        "Abschlag Strom 10/2026",
        N,
        "Energie",
    ),
    (
        GEM,
        "2026-10-22",
        51800,
        "Familienkasse",
        "Kindergeld 10/2026",
        N,
        "Kindergeld",
    ),
    (
        GEM,
        "2026-10-25",
        -24612,
        "REWE Markt",
        "Kartenzahlung",
        N,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-10-27",
        -30000,
        "Tagesgeld",
        "Dauerauftrag Sparen",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-10-30",
        -4699,
        "Zeitung digital",
        "Abo 10/2026",
        N,
        "Abos",
    ),
    (
        TOM,
        "2026-10-01",
        -180000,
        "Gemeinschaftskonto",
        "Umbuchung Haushaltsgeld",
        N,
        "Umbuchung",
    ),
    (
        TOM,
        "2026-10-01",
        -28900,
        "Autobank Muster",
        "Kreditrate 10/2026",
        N,
        "Kredit",
    ),
    (
        TOM,
        "2026-10-02",
        -47020,
        "Kita Sonnenschein",
        "Beitrag 10/2026",
        N,
        "Kinder",
    ),
    (
        TOM,
        "2026-10-12",
        -8496,
        "Tankstelle Nord",
        "Kartenzahlung",
        N,
        "Mobilität",
    ),
    (
        TOM,
        "2026-10-19",
        -12000,
        "Kino und Essen",
        "Kartenzahlung",
        N,
        "Freizeit",
    ),
    (
        TOM,
        "2026-10-25",
        -3999,
        "Mobilfunk Anbieter",
        "Rechnung 10/2026",
        N,
        "Abos",
    ),
    (
        TOM,
        "2026-10-26",
        -7600,
        "Tankstelle Nord",
        "Kartenzahlung",
        N,
        "Mobilität",
    ),
    (
        TOM,
        "2026-10-27",
        315000,
        "Muster GmbH",
        "Gehalt 10/2026",
        N,
        "Gehalt",
    ),
    (
        TOM,
        "2026-10-30",
        -16000,
        "Sportverein Beispiel",
        "Jahresbeitrag",
        N,
        "Freizeit",
    ),
    (
        LENA,
        "2026-10-01",
        -170200,
        "Gemeinschaftskonto",
        "Umbuchung Haushaltsgeld",
        N,
        "Umbuchung",
    ),
    (
        LENA,
        "2026-10-08",
        -6930,
        "Drogerie Beispiel",
        "Kartenzahlung",
        N,
        "Haushalt",
    ),
    (
        LENA,
        "2026-10-15",
        189000,
        "Beispiel AG",
        "Gehalt 10/2026",
        N,
        "Gehalt",
    ),
    (
        LENA,
        "2026-10-16",
        -10000,
        "Schuhhaus Beispiel",
        "Kinderschuhe",
        N,
        "Kinder",
    ),
    (
        LENA,
        "2026-10-20",
        20000,
        "Beispiel GmbH",
        "Honorar Kurs Oktober",
        N,
        "Betrieb Lena",
    ),
    (
        TG,
        "2026-10-05",
        13500,
        "Gemeinschaftskonto",
        "Rücklagen Urlaub und Kfz",
        N,
        "Umbuchung",
    ),
    (
        TG,
        "2026-10-27",
        30000,
        "Gemeinschaftskonto",
        "Dauerauftrag Sparen",
        N,
        "Umbuchung",
    ),
    (
        KK,
        "2026-10-05",
        40218,
        "Gemeinschaftskonto",
        "Ausgleich Abrechnung 09/2026",
        N,
        "Umbuchung",
    ),
    (
        KK,
        "2026-10-09",
        -12000,
        "Onlineshop",
        "Bestellung",
        N,
        "Haushalt",
    ),
    (
        KK,
        "2026-10-17",
        -9647,
        "Buchhandlung Beispiel",
        "Kartenzahlung",
        N,
        "Freizeit",
    ),
    (
        KK,
        "2026-10-23",
        -8000,
        "Restaurant Am Markt",
        "Kartenzahlung",
        N,
        "Freizeit",
    ),
    (
        BAR,
        "2026-10-03",
        -640,
        "Bäckerei Krume",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-10-06",
        20000,
        "Gemeinschaftskonto",
        "Bargeldauszahlung",
        G,
        "Umbuchung",
    ),
    (
        BAR,
        "2026-10-10",
        -4590,
        "Wochenmarkt",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-10-17",
        -720,
        "Bäckerei Krume",
        "bar",
        G,
        "Lebensmittel",
    ),
    (BAR, "2026-10-18", -1180, "Eisdiele", "bar", G, "Freizeit"),
    (
        BAR,
        "2026-10-24",
        -5200,
        "Wochenmarkt",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-10-29",
        -8800,
        "Friseur",
        "bar",
        G,
        "Persönliches",
    ),
    // ── November 2026 ──
    (
        GEM,
        "2026-11-01",
        180000,
        "Girokonto Tom",
        "Umbuchung Haushaltsgeld",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-11-01",
        170200,
        "Girokonto Lena",
        "Umbuchung Haushaltsgeld",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-11-01",
        -124000,
        "Hausverwaltung Beispiel",
        "Miete 11/2026",
        N,
        "Wohnen",
    ),
    (
        GEM,
        "2026-11-01",
        -18640,
        "Versicherung Muster AG",
        "Beiträge 11/2026",
        N,
        "Versicherungen",
    ),
    (
        GEM,
        "2026-11-04",
        -24855,
        "REWE Markt",
        "Kartenzahlung",
        N,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-11-05",
        -29647,
        "Consors Finanz",
        "Kreditkartenabrechnung 10/2026",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-11-06",
        -20000,
        "Geldautomat",
        "Bargeldauszahlung",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-11-11",
        -21310,
        "REWE Markt",
        "Kartenzahlung",
        N,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-11-13",
        -12700,
        "Drogerie Beispiel",
        "Kartenzahlung",
        N,
        "Haushalt",
    ),
    (
        GEM,
        "2026-11-18",
        -26140,
        "REWE Markt",
        "Kartenzahlung",
        N,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-11-21",
        -9600,
        "Stadtwerke",
        "Abschlag Strom 11/2026",
        N,
        "Energie",
    ),
    (
        GEM,
        "2026-11-22",
        51800,
        "Familienkasse",
        "Kindergeld 11/2026",
        N,
        "Kindergeld",
    ),
    (
        GEM,
        "2026-11-24",
        -48000,
        "Elektro Beispiel GmbH",
        "RE 2026-1142 KD 5531",
        N,
        "Wohnen",
    ),
    (
        GEM,
        "2026-11-26",
        -2990,
        "Fitnessstudio Hafenkante",
        "Lastschrift Mitgliedsbeitrag",
        N,
        "",
    ),
    (
        GEM,
        "2026-11-27",
        -30000,
        "Tagesgeld",
        "Dauerauftrag Sparen",
        N,
        "Umbuchung",
    ),
    (
        GEM,
        "2026-11-28",
        -5412,
        "REWE Markt",
        "Kartenzahlung",
        G,
        "Lebensmittel",
    ),
    (
        GEM,
        "2026-11-30",
        -480,
        "Bäckerei Krume",
        "Kartenzahlung",
        V,
        "",
    ),
    (
        TOM,
        "2026-11-01",
        -180000,
        "Gemeinschaftskonto",
        "Umbuchung Haushaltsgeld",
        N,
        "Umbuchung",
    ),
    (
        TOM,
        "2026-11-01",
        -28900,
        "Autobank Muster",
        "Kreditrate 11/2026",
        N,
        "Kredit",
    ),
    (
        TOM,
        "2026-11-02",
        -47020,
        "Kita Sonnenschein",
        "Beitrag 11/2026",
        N,
        "Kinder",
    ),
    (
        TOM,
        "2026-11-09",
        -8130,
        "Tankstelle Nord",
        "Kartenzahlung",
        N,
        "Mobilität",
    ),
    (
        TOM,
        "2026-11-14",
        -4600,
        "Kino und Essen",
        "Kartenzahlung",
        N,
        "Freizeit",
    ),
    (
        TOM,
        "2026-11-20",
        -33000,
        "Spielwaren Beispiel",
        "Geschenk",
        N,
        "Geschenke",
    ),
    (
        TOM,
        "2026-11-23",
        -7491,
        "Tankstelle Nord",
        "Kartenzahlung",
        N,
        "Mobilität",
    ),
    (
        TOM,
        "2026-11-25",
        -4499,
        "Mobilfunk Anbieter",
        "Rechnung 11/2026",
        N,
        "Abos",
    ),
    (
        TOM,
        "2026-11-27",
        315000,
        "Muster GmbH",
        "Gehalt 11/2026",
        N,
        "Gehalt",
    ),
    (
        LENA,
        "2026-11-01",
        -170200,
        "Gemeinschaftskonto",
        "Umbuchung Haushaltsgeld",
        G,
        "Umbuchung",
    ),
    (
        LENA,
        "2026-11-12",
        -8055,
        "Drogerie Beispiel",
        "Kartenzahlung",
        G,
        "Haushalt",
    ),
    (
        LENA,
        "2026-11-15",
        189000,
        "Beispiel AG",
        "Gehalt 11/2026",
        G,
        "Gehalt",
    ),
    (
        LENA,
        "2026-11-19",
        -12000,
        "Kinderkleidung Beispiel",
        "Kartenzahlung",
        G,
        "Kinder",
    ),
    (
        LENA,
        "2026-11-29",
        -6240,
        "Tankstelle Nord",
        "Kartenzahlung",
        V,
        "Mobilität",
    ),
    (
        TG,
        "2026-11-27",
        30000,
        "Gemeinschaftskonto",
        "Dauerauftrag Sparen",
        N,
        "Umbuchung",
    ),
    (
        KK,
        "2026-11-05",
        29647,
        "Gemeinschaftskonto",
        "Ausgleich Abrechnung 10/2026",
        N,
        "Umbuchung",
    ),
    (
        KK,
        "2026-11-08",
        -17827,
        "Onlineshop",
        "Bestellung",
        N,
        "Haushalt",
    ),
    (
        KK,
        "2026-11-15",
        -10000,
        "Restaurant Am Markt",
        "Kartenzahlung",
        N,
        "Freizeit",
    ),
    (
        KK,
        "2026-11-20",
        -3995,
        "Onlineshop",
        "Wasserkocher",
        N,
        "Haushalt",
    ),
    (
        BAR,
        "2026-11-03",
        -590,
        "Bäckerei Krume",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-11-06",
        20000,
        "Gemeinschaftskonto",
        "Bargeldauszahlung",
        G,
        "Umbuchung",
    ),
    (
        BAR,
        "2026-11-07",
        -5100,
        "Wochenmarkt",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-11-14",
        -4930,
        "Wochenmarkt",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-11-21",
        -4860,
        "Wochenmarkt",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-11-24",
        -640,
        "Bäckerei Krume",
        "bar",
        G,
        "Lebensmittel",
    ),
    (
        BAR,
        "2026-11-28",
        -6100,
        "Kinderflohmarkt",
        "bar",
        G,
        "Kinder",
    ), // Schritt 7 · U: Lenas Sparrate aufs Tagesgeld, noch nicht im Plan. Auf dem Tagesgeld steht
    // nur „Lena Beispiel“ als Absender, eine Kategorie bringt der Export nicht mit – das Programm
    // erkennt das Paar über die Person und schlägt eine regelmäßige Umbuchung vor. Die Anfangssalden
    // von Girokonto Lena und Tagesgeld gleichen die 100 € aus: Die Stände am 30.11. bleiben.
    (
        LENA,
        "2026-10-15",
        -5000,
        "Openbank Tagesgeld",
        "Sparrate",
        N,
        "",
    ),
    (TG, "2026-10-16", 5000, "Lena Beispiel", "Sparrate", N, ""),
    (
        LENA,
        "2026-11-16",
        -5000,
        "Openbank Tagesgeld",
        "Sparrate",
        G,
        "",
    ),
    (TG, "2026-11-17", 5000, "Lena Beispiel", "Sparrate", N, ""),
];

/// Legt den Beispielhaushalt an. Die Datei darf noch nicht existieren.
pub fn anlegen(pfad: &Path) -> Ergebnis<Haushalt> {
    let h = Haushalt::anlegen(pfad, PASSPHRASE, NAME)?;
    // Alles in einem Schritt: Unter Windows kostet jeder einzelne Schreibvorgang ein Warten
    // auf die Festplatte – Hunderte davon machten das Anlegen minutenlang.
    let schritt = h.schritt()?;
    fuellen(&h)?;
    schritt.commit()?;
    Ok(h)
}

fn fuellen(h: &Haushalt) -> Ergebnis<()> {
    buchungen::person_anlegen(h, "Tom")?;
    buchungen::person_anlegen(h, "Lena")?;
    let start = date!(2026 - 09 - 30);
    let konten: [(&str, &str, KontoArt, &str, Zugang, i64); 6] = [
        (
            "Gemeinschaftskonto",
            "Sparkasse",
            KontoArt::Giro,
            "gemeinsam",
            Zugang::Auszug,
            165520,
        ),
        (
            "Girokonto Tom",
            "DKB",
            KontoArt::Giro,
            "Tom",
            Zugang::Import,
            48895,
        ),
        (
            "Girokonto Lena",
            "Commerzbank",
            KontoArt::Giro,
            "Lena",
            Zugang::Auszug,
            100240,
        ),
        (
            "Tagesgeld",
            "Openbank",
            KontoArt::Tagesgeld,
            "gemeinsam",
            Zugang::Auszug,
            366500,
        ),
        (
            "Kreditkarte",
            "Consors Finanz",
            KontoArt::Kreditkarte,
            "gemeinsam",
            Zugang::Import,
            -40218,
        ),
        (
            "Bargeld",
            "Kasse zu Hause",
            KontoArt::Bargeld,
            "gemeinsam",
            Zugang::VonHand,
            12000,
        ),
    ];
    let mut ids = Vec::new();
    for (name, bank, art, besitzer, zugang, saldo) in konten {
        ids.push(buchungen::konto_anlegen(
            h,
            &NeuesKonto {
                name,
                bank,
                art,
                besitzer,
                zugang,
                haushaltskonto: true,
                anfangsdatum: start,
                anfangssaldo: Cent::new(saldo),
            },
        )?);
    }
    for (konto, tag, cent, gegenpartei, zweck, stufe, kategorie) in UMSAETZE {
        buchungen::umsatz_erfassen(
            h,
            &NeuerUmsatz {
                konto_id: ids[*konto],
                datum: datum::lesen(tag).expect("Beispieldaten haben gültige Daten"),
                betrag: Cent::new(*cent),
                gegenpartei,
                verwendungszweck: zweck,
                stufe: *stufe,
                quelle: "beispiel",
                kategorie: if kategorie.is_empty() {
                    None
                } else {
                    Some(kategorie)
                },
            },
        )?;
    }
    // Kontoauszüge: Endsalden werden aus den Umsätzen gerechnet, damit die Saldenprobe aufgeht.
    let auszuege: [(usize, Date); 9] = [
        (GEM, date!(2026 - 10 - 31)),
        (GEM, date!(2026 - 11 - 27)),
        (TOM, date!(2026 - 10 - 31)),
        (TOM, date!(2026 - 11 - 27)),
        (LENA, date!(2026 - 10 - 31)),
        (TG, date!(2026 - 10 - 31)),
        (TG, date!(2026 - 11 - 27)),
        (KK, date!(2026 - 10 - 20)),
        (KK, date!(2026 - 11 - 20)),
    ];
    for (konto, bis) in auszuege {
        let stand = crate::rechnen::kontostand(h, ids[konto], bis)?;
        buchungen::nachweis_erfassen(h, ids[konto], bis, Cent::new(stand.betrag.cent), "beispiel")?;
    }
    // Schritt 10 · C: Lena gleicht ihr Girokonto zusätzlich mit der Banking-App ab. Der Abgleich
    // vom 20.10. passt; der vom 28.11. nennt 12,00 € weniger als gerechnet (Achtung im Konto und
    // in „Zu erledigen“). Die Kontoauszüge bleiben der stärkere Nachweis.
    for (tag, abweichung) in [(date!(2026 - 10 - 20), 0), (date!(2026 - 11 - 28), -1_200)] {
        let stand = crate::rechnen::kontostand(h, ids[LENA], tag)?;
        crate::konten::abgleich::festhalten(
            h,
            ids[LENA],
            tag,
            Cent::new(stand.betrag.cent + abweichung),
        )?;
    }
    // Erfundene IBANs mit absichtlich falscher Prüfziffer „00“ (Geheimnis-Prüfung, keine echten Konten).
    let ibans: [(usize, &str); 4] = [
        (GEM, "DE00 2505 0180 0000 1111 01"),
        (TOM, "DE00 1203 0000 0000 2222 02"),
        (LENA, "DE00 2504 0066 0000 3333 03"),
        (TG, "ES00 0073 0100 5000 4444 0404"),
    ];
    for (konto, iban) in ibans {
        h.conn.execute(
            "UPDATE konto SET iban = ?1 WHERE id = ?2",
            rusqlite::params![iban, ids[konto]],
        )?;
    }
    // Schritt 7 · B: Die Kreditkarte hat statt einer IBAN eine Kartennummer – erfunden und nur
    // maskiert (erste sechs und letzte vier Ziffern), so wie das Programm sie speichert.
    h.conn.execute(
        "UPDATE konto SET kartennummer = '5100 00•• •••• 4711' WHERE id = ?1",
        rusqlite::params![ids[KK]],
    )?;
    // Ergänzungen der Arbeitspakete, in fester Reihenfolge (Kategorien zuerst, Aufgaben zuletzt).
    kategorien::ergaenzen(h)?;
    import::ergaenzen(h)?;
    eingang::ergaenzen(h)?;
    plan::ergaenzen(h)?;
    // Schritt 2 (docs/PLAN-SCHRITT-2.md)
    vertraege::ergaenzen(h)?;
    besitz::ergaenzen(h)?;
    abschluss::ergaenzen(h)?;
    ki::ergaenzen(h)?;
    kategorien::automatik_zeigen(h)?; // Herkunft „von der KI“ und „Händlerwissen“
    steuermappe::ergaenzen(h)?; // S1
    betrieb::ergaenzen(h)?; // S2
    paperless::ergaenzen(h)?; // S4
    nebenkosten::ergaenzen(h)?; // S5
    einstellungen::ergaenzen(h)?; // T1
    einstellungen::vergleich(h)?; // Schritt 10 · V
    kurse::ergaenzen(h)?; // T4
    notfall::ergaenzen(h)?; // T5
    schlagwoerter::ergaenzen(h)?; // Schritt 8 · S
    jahresabschluss::ergaenzen(h)?; // Schritt 8 · J
    erstattungen::ergaenzen(h)?; // Schritt 9 · G
    berichte::ergaenzen(h)?; // Schritt 10 · R: vor den Aufgaben (Oktober-Bericht schon gelesen)
    analyse::ergaenzen(h)?; // Schritt 10 · I: Prompt-Namen im KI-Protokoll
    aufgaben::ergaenzen(h)?;
    Ok(())
}
