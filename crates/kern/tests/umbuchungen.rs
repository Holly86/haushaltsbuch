//! Schritt 7 · U · Umbuchungen zuverlässig erkennen – auch regelmäßige – und nirgends doppelt zählen.
//! Nur erfundene Daten (Beispielhaushalt „Tom und Lena“, IBANs mit Prüfziffer „00“).
//!
//! Die Fälle tragen eine Nummer (U1 …), damit der Bericht „Fall · vorher · nachher“ sie nennen kann.
//! Abnahmefall 6 steht weiter in `kategorien.rs`.

use kern::aufgaben;
use kern::auszug::{self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis};
use kern::datum::Tag;
use kern::kategorien::liste;
use kern::kategorien::summen::{self, Filter};
use kern::plan::kalender::Monat;
use kern::plan::{self, Art, NeuerPlanposten, Rhythmus, Richtung};
use kern::prognose;
use kern::vorschlaege;
use kern::{Cent, Haushalt, beispiel, einstellungen};
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);
// Konten des Beispielhaushalts in der Reihenfolge des Anlegens.
const GEM: i64 = 1;
const TOM: i64 = 2;
const LENA: i64 = 3;
const TG: i64 = 4;
const KK: i64 = 5;
const GEM_IBAN: &str = "DE00 2505 0180 0000 1111 01";
const TG_IBAN: &str = "ES00 0073 0100 5000 4444 0404";
/// Erfundenes Depot – ein eigenes Konto, das nicht im Programm geführt ist.
const DEPOT_IBAN: &str = "DE00 5001 0517 0000 7777 07";
/// Erfundenes Konto eines fremden Händlers.
const FREMD_IBAN: &str = "DE00 3704 0044 0000 8888 08";

struct Probe {
    _ordner: tempfile::TempDir,
    h: Haushalt,
}

fn beispielhaushalt() -> Probe {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    Probe { _ordner: ordner, h }
}

/// (Tag, Cent, Gegenpartei, Verwendungszweck, IBAN der Gegenseite)
type Zeile<'a> = (Tag, i64, &'a str, &'a str, &'a str);

/// Liest Zeilen wie einen Export ein (mit allen Haken nach dem Buchen). Rückgabe: neue Kennungen.
fn einlesen(h: &Haushalt, konto_id: i64, zeilen: &[Zeile]) -> Vec<i64> {
    let vorher = hoechste_id(h);
    auszug::buchen(
        h,
        konto_id,
        &Auszug {
            konto: KontoHinweis::default(),
            von: None,
            bis: zeilen.iter().map(|z| z.0).max().unwrap(),
            anfangssaldo: None,
            endsaldo: None,
            waehrung: "EUR".into(),
            umsaetze: zeilen
                .iter()
                .map(|z| AuszugUmsatz {
                    datum: z.0,
                    wertstellung: None,
                    betrag: Cent::new(z.1),
                    gegenpartei: z.2.into(),
                    verwendungszweck: z.3.into(),
                    glaeubiger_id: None,
                    mandatsreferenz: None,
                    gegen_iban: (!z.4.is_empty()).then(|| z.4.to_string()),
                    vorgemerkt: false,
                })
                .collect(),
        },
        &Herkunftsangabe {
            art: HerkunftArt::Export,
            bezeichnung: "Test-Export",
            format: "test",
            dokument_id: None,
            datei_hash: None,
        },
    )
    .unwrap();
    (vorher + 1..=hoechste_id(h)).collect()
}

fn hoechste_id(h: &Haushalt) -> i64 {
    let mut n = 0;
    while liste::detail(h, n + 1).is_ok() {
        n += 1;
    }
    n
}

fn ist_paar(h: &Haushalt, id: i64) -> bool {
    liste::detail(h, id).unwrap().umbuchung.is_some()
}

fn kategorie(h: &Haushalt, id: i64) -> String {
    liste::detail(h, id).unwrap().kategorie.wert
}

/// (Einnahmen, Ausgaben) in Cent im Zeitraum, ohne Umbuchungen.
fn summen(h: &Haushalt, von: Tag, bis: Tag) -> (i64, i64) {
    let (e, a) = summen::einnahmen_ausgaben(h, &Filter::zeitraum(von, bis)).unwrap();
    (e.betrag.cent, a.betrag.cent)
}

fn november(h: &Haushalt) -> (i64, i64) {
    summen(h, date!(2026 - 11 - 01), date!(2026 - 11 - 30))
}

fn offene_umbuchungs_vorschlaege(h: &Haushalt) -> Vec<aufgaben::Aufgabe> {
    vorschlaege::aktualisieren(h).unwrap();
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == "vorschlaege.umbuchung")
        .collect()
}

/// U1: Gegenstück fünf Tage später (Wochenende und Feiertag dazwischen) – Standard jetzt 5 Tage.
/// Vorher (3 Tage) blieb der Eingang auf dem Gemeinschaftskonto über die Regel „Miete“ eine
/// Einnahme „Wohnen › Miete“ – die Miete zählte doppelt.
#[test]
fn u1_paar_mit_fuenf_tagen_abstand_ueber_das_wochenende() {
    let p = beispielhaushalt();
    let vorher = november(&p.h);
    let ab = einlesen(
        &p.h,
        TOM,
        &[(
            date!(2026 - 11 - 20),
            -45_000,
            "Lena und Tom Beispiel",
            "Miete Dezember",
            GEM_IBAN,
        )],
    )[0];
    let an = einlesen(
        &p.h,
        GEM,
        &[(
            date!(2026 - 11 - 25),
            45_000,
            "Tom Beispiel",
            "Miete Dezember",
            "",
        )],
    )[0];
    assert!(
        ist_paar(&p.h, ab) && ist_paar(&p.h, an),
        "fünf Tage: ein Paar"
    );
    assert_eq!(kategorie(&p.h, an), "Umbuchung");
    assert_eq!(
        november(&p.h),
        vorher,
        "zählt weder als Einnahme noch als Ausgabe"
    );
    // Sechs Tage auseinander: kein Paar mehr (Stichtag eingeschlossen, danach nicht).
    let c = einlesen(
        &p.h,
        TOM,
        &[(date!(2026 - 11 - 02), -1_234, "Tagesgeld", "Sparen", "")],
    )[0];
    let d = einlesen(
        &p.h,
        TG,
        &[(date!(2026 - 11 - 08), 1_234, "Girokonto Tom", "Sparen", "")],
    )[0];
    assert!(!ist_paar(&p.h, c) && !ist_paar(&p.h, d));
}

/// U2: Lena überweist aufs Gemeinschaftskonto; dort steht nur „Lena Beispiel“ als Gegenpartei,
/// bei Lena nur „Lena und Tom Beispiel“. Die Person des Haushalts (Besitzerin des Kontos) verbindet.
#[test]
fn u2_paar_ueber_die_eigene_person_als_gegenpartei() {
    let p = beispielhaushalt();
    let vorher = november(&p.h);
    let ab = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 16),
            -30_000,
            "Lena und Tom Beispiel",
            "Anteil Urlaub",
            "",
        )],
    )[0];
    let an = einlesen(
        &p.h,
        GEM,
        &[(
            date!(2026 - 11 - 17),
            30_000,
            "Lena Beispiel",
            "Anteil Urlaub",
            "",
        )],
    )[0];
    assert!(ist_paar(&p.h, ab) && ist_paar(&p.h, an));
    assert_eq!(november(&p.h), vorher);
}

/// U3: Kreditkartenausgleich, bei dem nur die Endziffern der Karte im Text stehen (kein Wort
/// „Kreditkarte“, kein Bankname). Die Kartennummer ist maskiert gespeichert (Paket B).
#[test]
fn u3_kreditkartenausgleich_ueber_die_endziffern() {
    let p = beispielhaushalt();
    kartennummer_setzen(&p.h, KK, "5100 00•• •••• 4711");
    let vorher = november(&p.h);
    let ab = einlesen(
        &p.h,
        GEM,
        &[(
            date!(2026 - 11 - 23),
            -8_870,
            "VISA",
            "Abrechnung Karte ****4711",
            "",
        )],
    )[0];
    let an = einlesen(
        &p.h,
        KK,
        &[(
            date!(2026 - 11 - 24),
            8_870,
            "Zahlung erhalten",
            "Danke",
            "",
        )],
    )[0];
    assert!(ist_paar(&p.h, ab) && ist_paar(&p.h, an));
    assert_eq!(november(&p.h), vorher);
    // Andere Endziffern: kein Paar.
    let c = einlesen(
        &p.h,
        GEM,
        &[(
            date!(2026 - 11 - 26),
            -5_555,
            "VISA",
            "Abrechnung Karte ****9999",
            "",
        )],
    )[0];
    einlesen(
        &p.h,
        KK,
        &[(date!(2026 - 11 - 26), 5_555, "Zahlung erhalten", "", "")],
    );
    assert!(!ist_paar(&p.h, c));
}

/// Die Kartennummer liegt maskiert im eigenen Feld des Kontos (Paket B), die IBAN ist leer.
fn kartennummer_setzen(h: &Haushalt, konto: i64, nummer: &str) {
    let conn = rusqlite::Connection::open(h.speicherort()).unwrap();
    conn.pragma_update(None, "key", beispiel::PASSPHRASE)
        .unwrap();
    conn.execute(
        "UPDATE konto SET kartennummer = ?1, iban = NULL WHERE id = ?2",
        (nummer, konto),
    )
    .unwrap();
}

/// U4: Nur ein Konto ist eingelesen (einseitig): Über die IBAN eines eigenen Kontos ist es eine
/// Umbuchung, auch ohne Gegenstück – keine Ausgabe.
#[test]
fn u4_einseitig_ueber_die_iban_eines_eigenen_kontos() {
    let p = beispielhaushalt();
    let vorher = november(&p.h);
    let id = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 18),
            -5_200,
            "Openbank",
            "Sparrate",
            TG_IBAN,
        )],
    )[0];
    assert_eq!(kategorie(&p.h, id), "Umbuchung");
    assert!(!ist_paar(&p.h, id), "das Gegenstück fehlt noch");
    assert_eq!(november(&p.h), vorher);
}

/// U5: Überweisung an Tom auf ein Konto, das nicht im Programm geführt ist. Den Namen „Tom
/// Beispiel“ kennt das Programm aus einem erkannten Paar (Tom → Gemeinschaftskonto).
#[test]
fn u5_ueberweisung_an_die_eigene_person_auf_ein_fremdes_konto() {
    let p = beispielhaushalt();
    // Ein Paar, bei dem „Tom Beispiel“ als Absender auf dem Gemeinschaftskonto steht.
    einlesen(
        &p.h,
        TOM,
        &[(
            date!(2026 - 11 - 10),
            -7_700,
            "Lena und Tom Beispiel",
            "Zuschuss",
            GEM_IBAN,
        )],
    );
    einlesen(
        &p.h,
        GEM,
        &[(date!(2026 - 11 - 10), 7_700, "Tom Beispiel", "Zuschuss", "")],
    );
    let vorher = november(&p.h);
    let id = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 19),
            -12_300,
            "Tom Beispiel",
            "Geburtstagsgeschenk Oma",
            FREMD_IBAN,
        )],
    )[0];
    assert_eq!(kategorie(&p.h, id), "Umbuchung", "an die eigene Person");
    assert_eq!(november(&p.h), vorher);
    // Ein Laden, dessen Name mit einem Vornamen beginnt, bleibt eine Ausgabe.
    let laden = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 21),
            -3_990,
            "Tom Tailor Filiale",
            "Kartenzahlung",
            FREMD_IBAN,
        )],
    )[0];
    assert_ne!(kategorie(&p.h, laden), "Umbuchung");
}

/// U6: Weitere eigene IBANs (Einstellung, z. B. Depot): Überweisungen dorthin sind Umbuchungen
/// nach draußen – keine Ausgabe, auch nicht in der Schätzung aus der Historie. Das Wort
/// „Sparplan“ allein (ohne eigene IBAN) macht nichts zur Umbuchung.
#[test]
fn u6_weitere_eigene_iban_depot_und_sparplan_nur_mit_eigener_iban() {
    let p = beispielhaushalt();
    einstellungen::setzen(&p.h, "plan.umbuchung_weitere_ibans", DEPOT_IBAN).unwrap();
    let vorher = november(&p.h);
    let id = einlesen(
        &p.h,
        GEM,
        &[(
            date!(2026 - 11 - 15),
            -20_000,
            "Depotbank Beispiel",
            "Sparplan ETF",
            DEPOT_IBAN,
        )],
    )[0];
    assert_eq!(kategorie(&p.h, id), "Umbuchung");
    assert_eq!(november(&p.h), vorher);
    // Sparplan an eine fremde IBAN: bleibt, was die Regeln sagen (keine Umbuchung).
    let fremd = einlesen(
        &p.h,
        GEM,
        &[(
            date!(2026 - 11 - 16),
            -2_500,
            "Fondsgesellschaft Beispiel",
            "Sparplan Kinder",
            FREMD_IBAN,
        )],
    )[0];
    assert_ne!(kategorie(&p.h, fremd), "Umbuchung");
}

/// U7: Eine schon vorgemerkte Umbuchung mit späterem Datum steht in der Vorschau als Umbuchung,
/// nicht als Ausgabe oder Eingang.
#[test]
fn u7_vorgemerkte_umbuchung_in_der_vorschau_keine_ausgabe() {
    let p = beispielhaushalt();
    einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 12 - 03),
            -4_400,
            "Tagesgeld",
            "Sparen",
            TG_IBAN,
        )],
    );
    let v = prognose::erstellen(&p.h, HEUTE).unwrap();
    let e = v
        .ereignisse
        .iter()
        .find(|e| e.konto_id == LENA && e.real == Cent::new(-4_400))
        .expect("vorgemerkt in der Vorschau");
    assert!(e.umbuchung, "als Umbuchung, nicht als Ausgabe");
}

/// U8: Eine geplante Umbuchung (ohne Erkennungstext) erfüllt sich nur durch eine Umbuchung –
/// nicht durch eine fremde Zahlung mit gleichem Betrag in derselben Woche.
#[test]
fn u8_geplante_umbuchung_erfuellt_sich_nur_durch_umbuchungen() {
    let p = beispielhaushalt();
    let posten = plan::posten_anlegen(
        &p.h,
        &NeuerPlanposten {
            gegenkonto_id: Some(TG),
            ..NeuerPlanposten::monatlich(
                "Rücklage Auto",
                LENA,
                Richtung::Umbuchung,
                Cent::new(6_600),
                20,
                date!(2026 - 11 - 01),
            )
        },
    )
    .unwrap();
    let moebel = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 19),
            -6_600,
            "Möbelhaus Beispiel",
            "Rechnung 4711",
            FREMD_IBAN,
        )],
    )[0];
    let erfuellt = |id: i64| {
        plan::abgleich::termin_buchungen(&p.h, posten, Monat::lesen("2026-11").unwrap())
            .unwrap()
            .iter()
            .any(|(b, _)| b.id == id)
    };
    assert!(!erfuellt(moebel), "Möbelkauf ist keine Umbuchung");
    let ab = einlesen(
        &p.h,
        LENA,
        &[(date!(2026 - 11 - 20), -6_600, "Tagesgeld", "Rücklage", "")],
    )[0];
    let an = einlesen(
        &p.h,
        TG,
        &[(
            date!(2026 - 11 - 21),
            6_600,
            "Girokonto Lena",
            "Rücklage",
            "",
        )],
    )[0];
    assert!(ist_paar(&p.h, ab));
    assert!(
        erfuellt(ab) && erfuellt(an),
        "beide Seiten des Paares erfüllen den Termin"
    );
}

/// U9: Eine Umbuchung erfüllt keinen Ausgaben-Posten ohne Erkennungstext und Kategorie.
#[test]
fn u9_umbuchung_erfuellt_keinen_ausgabenposten() {
    let p = beispielhaushalt();
    let posten = plan::posten_anlegen(
        &p.h,
        &NeuerPlanposten::monatlich(
            "Handwerker",
            LENA,
            Richtung::Ausgabe,
            Cent::new(5_100),
            22,
            date!(2026 - 11 - 01),
        ),
    )
    .unwrap();
    let ab = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 22),
            -5_100,
            "Tagesgeld",
            "Sparen",
            TG_IBAN,
        )],
    )[0];
    let zugeordnet =
        plan::abgleich::termin_buchungen(&p.h, posten, Monat::lesen("2026-11").unwrap())
            .unwrap()
            .iter()
            .any(|(b, _)| b.id == ab);
    assert!(!zugeordnet);
}

/// U10: Eine einseitige Buchung, die eine geplante Umbuchung am Erkennungstext erfüllt, ist eine
/// Umbuchung (nur das Girokonto ist eingelesen, das Tagesgeld noch nicht).
#[test]
fn u10_einseitige_buchung_erfuellt_geplante_umbuchung_und_ist_keine_ausgabe() {
    let p = beispielhaushalt();
    let posten = plan::posten_anlegen(
        &p.h,
        &NeuerPlanposten {
            gegenkonto_id: Some(TG),
            suchtext: "Sparrate".into(),
            ..NeuerPlanposten::monatlich(
                "Sparrate Lena",
                LENA,
                Richtung::Umbuchung,
                Cent::new(2_500),
                24,
                date!(2026 - 11 - 01),
            )
        },
    )
    .unwrap();
    let vorher = november(&p.h);
    let id = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 24),
            -2_500,
            "Openbank",
            "Sparrate November",
            "",
        )],
    )[0];
    let erfuellt = plan::abgleich::termin_buchungen(&p.h, posten, Monat::lesen("2026-11").unwrap())
        .unwrap()
        .iter()
        .any(|(b, _)| b.id == id);
    assert!(erfuellt);
    assert_eq!(kategorie(&p.h, id), "Umbuchung");
    assert_eq!(november(&p.h), vorher);
}

/// U11: Eine regelmäßige Umbuchung, die noch nicht geplant ist, wird vorgeschlagen – mit
/// vorausgefülltem Formular (von, an, Betrag, Rhythmus, nächster Termin). Angenommen wirkt sie in
/// der Vorschau beider Konten; die bisherigen Paare erfüllen ihre Termine (nicht doppelt).
#[test]
fn u11_regelmaessige_umbuchung_vorschlagen_planen_und_in_der_vorschau() {
    let p = beispielhaushalt();
    // Im Beispielhaushalt ungeplant: Lenas Sparrate (Girokonto Lena → Tagesgeld), 15./16.10. und
    // 16./17.11.; auf dem Tagesgeld steht nur „Lena Beispiel“.
    let vorschlaege = offene_umbuchungs_vorschlaege(&p.h);
    assert_eq!(vorschlaege.len(), 1, "{vorschlaege:?}");
    let a = &vorschlaege[0];
    assert_eq!(
        a.titel,
        "Regelmäßige Umbuchung Girokonto Lena → Tagesgeld – planen?"
    );
    assert!(a.text.contains("2 Umbuchungen jeden Monat"), "{}", a.text);
    let vorlage =
        serde_json::to_value(vorschlaege::vorlage(&p.h, a.id, "umbuchung", HEUTE).unwrap())
            .unwrap();
    let u = &vorlage["umbuchung"];
    assert_eq!(u["name"], "Sparrate");
    assert_eq!(u["von_konto_id"], LENA);
    assert_eq!(u["an_konto_id"], TG);
    assert_eq!(u["betrag"], "50,00");
    assert_eq!(u["rhythmus"], "monatlich");
    assert_eq!(u["naechster"], "16.12.2026");
    assert_eq!(
        u["umsaetze"].as_array().unwrap().len(),
        4,
        "beide Seiten, zwei Monate"
    );

    // Vorschau vorher: Am 16.12. bewegt sich zwischen den beiden Konten nichts Geplantes.
    let stelle = (date!(2026 - 12 - 16) - HEUTE).whole_days() as usize;
    let vorher = prognose::erstellen(&p.h, HEUTE).unwrap();
    let stand = |v: &prognose::Prognose, konto: i64| {
        let k = v.konto(konto).unwrap();
        k.real[stelle] - k.real[stelle - 1]
    };
    let lena_vorher = stand(&vorher, LENA);
    let tg_vorher = stand(&vorher, TG);

    let posten =
        vorschlaege::umbuchung_planen(&p.h, &serde_json::from_value(u.clone()).unwrap(), HEUTE)
            .unwrap();
    assert_eq!(
        posten.satz,
        "Regelmäßige Umbuchung „Sparrate“ geplant (50,00 € monatlich); nächste am 16.12.2026. Überwiesen wird nichts."
    );
    let neu = plan::posten_laden(&p.h, posten.planposten_id).unwrap();
    assert_eq!(neu.richtung, Richtung::Umbuchung);
    assert_eq!((neu.konto_id, neu.gegenkonto_id), (LENA, Some(TG)));
    assert_eq!(neu.faelligkeitstag, 16);
    assert_eq!(neu.art, Art::Fest);
    assert_eq!(neu.rhythmus, Rhythmus::Monatlich);
    // Die bisherigen Paare erfüllen Oktober und November: dort ist nichts mehr offen.
    for monat in ["2026-10", "2026-11"] {
        assert_eq!(
            plan::abgleich::termin_buchungen(&p.h, neu.id, Monat::lesen(monat).unwrap())
                .unwrap()
                .len(),
            2,
            "beide Seiten im {monat}"
        );
    }
    let nachher = prognose::erstellen(&p.h, HEUTE).unwrap();
    assert_eq!(stand(&nachher, LENA) - lena_vorher, Cent::new(-5_000));
    assert_eq!(stand(&nachher, TG) - tg_vorher, Cent::new(5_000));
    // Im Dezember ist genau ein Termin offen (nicht doppelt, Oktober und November sind erfüllt).
    let termine: Vec<_> = nachher
        .ereignisse
        .iter()
        .filter(|e| e.posten_id == Some(neu.id) && e.konto_id == LENA)
        .filter(|e| e.datum <= date!(2026 - 12 - 31))
        .collect();
    assert_eq!(termine.len(), 1, "{termine:?}");
    assert!(termine[0].umbuchung);
    assert!(offene_umbuchungs_vorschlaege(&p.h).is_empty(), "angenommen");
}

/// U12: Der Monat zeigt, wie viele Umbuchungen erkannt wurden und wie viele davon regelmäßig sind.
#[test]
fn u12_uebersicht_n_umbuchungen_davon_m_regelmaessig() {
    let p = beispielhaushalt();
    let ansicht = liste::ansicht(
        &p.h,
        HEUTE,
        &liste::Anfrage {
            monat: Some("2026-11".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let json = serde_json::to_value(&ansicht).unwrap();
    let text = json["umbuchungen"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert_eq!(text, "6 Umbuchungen erkannt, davon 6 regelmäßig");
    let zeilen = json["umbuchungen"]["zeilen"].as_array().unwrap();
    let sparrate = zeilen
        .iter()
        .find(|z| z["weg"] == "Girokonto Lena → Tagesgeld")
        .expect("Sparrate in der Liste");
    assert_eq!(sparrate["regelmaessig"], "monatlich · noch nicht geplant");
    assert_eq!(sparrate["art"], "beide Seiten verbunden");
    assert!(
        zeilen
            .iter()
            .any(|z| z["regelmaessig"] == "monatlich · geplant")
    );
    // Ein Konto gewählt: nur dessen Umbuchungen.
    let lena = liste::ansicht(
        &p.h,
        HEUTE,
        &liste::Anfrage {
            monat: Some("2026-11".into()),
            konto: Some(LENA),
            ..Default::default()
        },
    )
    .unwrap();
    let json = serde_json::to_value(&lena).unwrap();
    assert_eq!(
        json["umbuchungen"]["text"],
        "2 Umbuchungen erkannt, davon 2 regelmäßig"
    );
}

/// U13: Regelmäßig aufs eigene Depot (weitere eigene IBAN, nicht im Programm): Vorschlag, geplant
/// als Abgang ohne Zielkonto. Er steht im Monatsblatt bei den Umbuchungen (nicht gegen „Bleibt
/// übrig“), die Vorschau zieht ihn vom Konto ab, aber nicht als Ausgabe.
#[test]
fn u13_regelmaessig_aufs_eigene_depot_planen() {
    let p = beispielhaushalt();
    einstellungen::setzen(&p.h, "plan.umbuchung_weitere_ibans", DEPOT_IBAN).unwrap();
    einlesen(
        &p.h,
        TOM,
        &[
            (
                date!(2026 - 10 - 02),
                -10_000,
                "Depotbank Beispiel",
                "Sparplan ETF",
                DEPOT_IBAN,
            ),
            (
                date!(2026 - 11 - 02),
                -10_000,
                "Depotbank Beispiel",
                "Sparplan ETF",
                DEPOT_IBAN,
            ),
        ],
    );
    let vorschlag = offene_umbuchungs_vorschlaege(&p.h)
        .into_iter()
        .find(|a| a.titel.contains("Depotbank"))
        .expect("Vorschlag fürs Depot");
    assert_eq!(
        vorschlag.titel,
        "Regelmäßige Umbuchung Girokonto Tom → Depotbank Beispiel (eigenes Konto außerhalb) – planen?"
    );
    let vorlage =
        serde_json::to_value(vorschlaege::vorlage(&p.h, vorschlag.id, "umbuchung", HEUTE).unwrap())
            .unwrap();
    let u = &vorlage["umbuchung"];
    assert_eq!(u["an_konto_id"], serde_json::Value::Null);
    assert_eq!(u["ausserhalb"], "Depotbank Beispiel");
    assert_eq!(u["naechster"], "02.12.2026");
    let geplant =
        vorschlaege::umbuchung_planen(&p.h, &serde_json::from_value(u.clone()).unwrap(), HEUTE)
            .unwrap();
    let blatt = plan::blatt::monatsblatt(&p.h, Monat::lesen("2026-12").unwrap(), HEUTE).unwrap();
    let gruppe = blatt
        .gruppen
        .iter()
        .find(|g| {
            g.zeilen
                .iter()
                .any(|z| z.posten_id == geplant.planposten_id)
        })
        .unwrap();
    assert_eq!(gruppe.kennung, "umbuchung");
    let zeile = gruppe
        .zeilen
        .iter()
        .find(|z| z.posten_id == geplant.planposten_id)
        .unwrap();
    assert_eq!(zeile.konto, "Girokonto Tom → eigenes Konto außerhalb");
    let v = prognose::erstellen(&p.h, HEUTE).unwrap();
    let dezember: Vec<_> = v
        .ereignisse
        .iter()
        .filter(|e| e.posten_id == Some(geplant.planposten_id))
        .filter(|e| e.datum <= date!(2026 - 12 - 31))
        .collect();
    assert_eq!(
        dezember.len(),
        1,
        "nur Dezember offen, Oktober und November erfüllt"
    );
    assert_eq!(dezember[0].real, Cent::new(-10_000));
    assert!(dezember[0].umbuchung);
}

/// U14: Die Engpass-Prüfung rechnet mit geplanten Umbuchungen – der Abgang kann ein Konto ins
/// Minus bringen, der Zugang hilft dem anderen. Ursache nennt den Posten.
#[test]
fn u14_engpass_beruecksichtigt_geplante_umbuchung() {
    let p = beispielhaushalt();
    let vorher = prognose::engpaesse(&prognose::erstellen(&p.h, HEUTE).unwrap());
    assert!(
        !vorher
            .iter()
            .any(|e| e.konto_id == LENA && e.am <= date!(2026 - 12 - 10))
    );
    plan::posten_anlegen(
        &p.h,
        &NeuerPlanposten {
            gegenkonto_id: Some(TG),
            rhythmus: Rhythmus::Einmalig,
            ..NeuerPlanposten::monatlich(
                "Festgeld anlegen",
                LENA,
                Richtung::Umbuchung,
                Cent::new(250_000),
                3,
                date!(2026 - 12 - 03),
            )
        },
    )
    .unwrap();
    let v = prognose::erstellen(&p.h, HEUTE).unwrap();
    let engpass = prognose::engpaesse(&v)
        .into_iter()
        .find(|e| e.konto_id == LENA)
        .expect("Engpass auf Girokonto Lena");
    assert_eq!(engpass.am, date!(2026 - 12 - 03));
    assert!(
        engpass
            .ursachen
            .iter()
            .any(|(name, _, _)| name == "Festgeld anlegen")
    );
    let stelle = (date!(2026 - 12 - 03) - HEUTE).whole_days() as usize;
    let tg = v.konto(TG).unwrap();
    assert_eq!(tg.real[stelle] - tg.real[stelle - 1], Cent::new(250_000));
}

// ── Monatsgrenze, gleiche Beträge, fremde Vornamen, Monatsanfang ──

fn stand_am(h: &Haushalt, konto: i64, tag: Tag) -> i64 {
    kern::rechnen::kontostand(h, konto, tag)
        .unwrap()
        .betrag
        .cent
}

fn gegenstueck(h: &Haushalt, id: i64) -> Option<String> {
    liste::detail(h, id).unwrap().umbuchung.map(|a| a.wert)
}

/// U15: Ein Paar über die Monatsgrenze (Tom → Tagesgeld, nicht geplant), von dem
/// zuerst nur eine Seite eingelesen ist (Ausgang am 30.11. ohne Beleg, der ohne Gegenstück reicht →
/// zählt erst als Ausgabe). Der November wird abgeschlossen; danach kommt der Eingang am 02.12.
/// Das Paar entsteht trotzdem: Der Abschluss sichert Kontostände, nicht Kategorien. Die Ausgaben
/// des Novembers sinken wieder auf den Stand ohne die Umbuchung, kein Kontostand ändert sich, und es
/// entsteht kein Nachtrag. (Im Beispielhaushalt ist der Oktober schon abgeschlossen.)
#[test]
fn u15_paar_ueber_die_monatsgrenze_nach_dem_abschluss() {
    let p = beispielhaushalt();
    let spaeter = date!(2026 - 12 - 03);
    let monat = Monat::lesen("2026-11").unwrap();
    // Das Beispiel hat beim Bargeld eine kleine Differenz zum gezählten Bestand: erst ausgleichen.
    const BARGELD: i64 = 6;
    kern::abschluss::kontrollbuchung(&p.h, BARGELD, monat, spaeter).unwrap();
    // Schritt 10 · B2b: Lenas Abgleich mit der Banking-App vom 28.11. weicht ab und zählt beim
    // Abschluss als Differenz – ebenfalls ausgleichen.
    kern::abschluss::kontrollbuchung(&p.h, LENA, monat, spaeter).unwrap();
    let nov_vorher = november(&p.h);
    let dezember = |h: &Haushalt| summen(h, date!(2026 - 12 - 01), date!(2026 - 12 - 31));
    let dez_vorher = dezember(&p.h);
    let ab = einlesen(
        &p.h,
        TOM,
        &[(
            date!(2026 - 11 - 30),
            -20_000,
            "Tagesgeld Openbank",
            "Sparen",
            "",
        )],
    )[0];
    assert!(!ist_paar(&p.h, ab));
    assert_eq!(
        november(&p.h),
        (nov_vorher.0, nov_vorher.1 - 20_000),
        "solange nur eine Seite da ist, ist es eine Ausgabe"
    );
    let stand_tom = stand_am(&p.h, TOM, date!(2026 - 11 - 30));
    kern::abschluss::abschliessen(&p.h, monat, spaeter, true).unwrap();
    assert!(kern::abschluss::ist_abgeschlossen(&p.h, TOM, date!(2026 - 11 - 30)).unwrap());

    let an = einlesen(
        &p.h,
        TG,
        &[(date!(2026 - 12 - 02), 20_000, "Tom Beispiel", "Sparen", "")],
    )[0];
    assert!(
        ist_paar(&p.h, ab) && ist_paar(&p.h, an),
        "Paar über die Monatsgrenze"
    );
    assert_eq!(november(&p.h), nov_vorher, "November ohne die Umbuchung");
    assert_eq!(dezember(&p.h), dez_vorher, "der Eingang ist keine Einnahme");
    assert_eq!(
        stand_am(&p.h, TOM, date!(2026 - 11 - 30)),
        stand_tom,
        "Kontostand im abgeschlossenen Monat unverändert"
    );
    assert!(kern::abschluss::ist_abgeschlossen(&p.h, TOM, date!(2026 - 11 - 30)).unwrap());
    let nachtraege = aufgaben::offene(&p.h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == kern::abschluss::ART_NACHTRAG)
        .count();
    assert_eq!(nachtraege, 0, "der Eingang liegt im offenen Dezember");
}

/// U16: Zwei gleich hohe Umbuchungen im Fenster von fünf Tagen – Tom und Lena zahlen
/// je 200 € aufs Gemeinschaftskonto. Jede Seite gehört zu der, auf die sie zeigt: Tom zu „Tom
/// Beispiel“, Lena zu „Lena Beispiel“ – nicht nach dem kürzesten Abstand über Kreuz.
#[test]
fn u16_zwei_gleich_hohe_umbuchungen_im_fenster() {
    let p = beispielhaushalt();
    let vorher = november(&p.h);
    let tom = einlesen(
        &p.h,
        TOM,
        &[(
            date!(2026 - 11 - 10),
            -20_000,
            "Lena und Tom Beispiel",
            "Urlaubskasse",
            "",
        )],
    )[0];
    let lena = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 11),
            -20_000,
            "Lena und Tom Beispiel",
            "Urlaubskasse",
            "",
        )],
    )[0];
    let gem = einlesen(
        &p.h,
        GEM,
        &[
            (
                date!(2026 - 11 - 11),
                20_000,
                "Tom Beispiel",
                "Urlaubskasse",
                "",
            ),
            (
                date!(2026 - 11 - 12),
                20_000,
                "Lena Beispiel",
                "Urlaubskasse",
                "",
            ),
        ],
    );
    assert!(ist_paar(&p.h, tom) && ist_paar(&p.h, lena));
    let von_tom = gegenstueck(&p.h, gem[0]).unwrap();
    let von_lena = gegenstueck(&p.h, gem[1]).unwrap();
    assert!(
        von_tom.starts_with("Gegenstück: Girokonto Tom · 10.11.2026"),
        "{von_tom}"
    );
    assert!(
        von_lena.starts_with("Gegenstück: Girokonto Lena · 11.11.2026"),
        "{von_lena}"
    );
    assert_eq!(november(&p.h), vorher);
}

/// U16b: Zweimal derselbe Weg mit gleichem Betrag (Tom → Gemeinschaftskonto, 10.11. und 13.11.):
/// Die Paare folgen der Zeit, keine Seite bleibt übrig.
#[test]
fn u16b_gleicher_weg_zweimal_im_fenster() {
    let p = beispielhaushalt();
    let tom = einlesen(
        &p.h,
        TOM,
        &[
            (
                date!(2026 - 11 - 10),
                -15_000,
                "Gemeinschaftskonto",
                "Rate 1",
                "",
            ),
            (
                date!(2026 - 11 - 13),
                -15_000,
                "Gemeinschaftskonto",
                "Rate 2",
                "",
            ),
        ],
    );
    let gem = einlesen(
        &p.h,
        GEM,
        &[
            (date!(2026 - 11 - 11), 15_000, "Tom Beispiel", "Rate 1", ""),
            (date!(2026 - 11 - 14), 15_000, "Tom Beispiel", "Rate 2", ""),
        ],
    );
    assert!(tom.iter().chain(&gem).all(|id| ist_paar(&p.h, *id)));
    assert!(gegenstueck(&p.h, gem[0]).unwrap().contains("10.11.2026"));
    assert!(gegenstueck(&p.h, gem[1]).unwrap().contains("13.11.2026"));
}

/// U17: Eine fremde Person mit gleichem Vornamen („Lena Muster“) zahlt Tom 300 €;
/// zufällig hat Lena am Vortag 300 € beim Fahrradladen bezahlt. Kein Paar: Der Vorname allein
/// mit fremdem Nachnamen reicht nur, wenn auch die andere Seite auf das Konto zeigt.
#[test]
fn u17_fremde_person_mit_gleichem_vornamen() {
    let p = beispielhaushalt();
    let vorher = november(&p.h);
    let laden = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 11),
            -30_000,
            "Fahrradladen Beispielstadt",
            "Rechnung 4711",
            "",
        )],
    )[0];
    let fremd = einlesen(
        &p.h,
        TOM,
        &[(
            date!(2026 - 11 - 12),
            30_000,
            "Lena Muster",
            "Rueckzahlung Konzertkarten",
            FREMD_IBAN,
        )],
    )[0];
    assert!(!ist_paar(&p.h, laden) && !ist_paar(&p.h, fremd));
    assert_ne!(kategorie(&p.h, fremd), "Umbuchung");
    assert_eq!(
        november(&p.h),
        (vorher.0 + 30_000, vorher.1 - 30_000),
        "Einnahme und Ausgabe zählen"
    );
    // Gegenprobe: Lena selbst („Lena Beispiel“, Nachname bekannt) – dann ist es ein Paar.
    let p = beispielhaushalt();
    let laden = einlesen(
        &p.h,
        LENA,
        &[(
            date!(2026 - 11 - 11),
            -30_000,
            "Tom Beispiel",
            "Konzertkarten",
            "",
        )],
    )[0];
    let eigen = einlesen(
        &p.h,
        TOM,
        &[(
            date!(2026 - 11 - 12),
            30_000,
            "Lena Beispiel",
            "Konzertkarten",
            "",
        )],
    )[0];
    assert!(ist_paar(&p.h, laden) && ist_paar(&p.h, eigen));
}

/// U18: Geplante Umbuchung am Monatsanfang in der Vorschau. Haushaltsgeld Lena (am 1.)
/// steht am 01.12. in der Vorschau beider Konten (ab Dezember 1.000 €). Tom überweist ab Dezember
/// erst nach dem Gehalt (am 28.): kein Termin am 01.12., einer am 28.12. Der Engpass auf Toms Konto
/// am 02.12. kommt von Kreditrate und Kita, nicht vom Haushaltsgeld. Das Monatsblatt zeigt im
/// November den Tag 01. mit dem Hinweis auf den neuen Tag, im Dezember den 28.
#[test]
fn u18_geplante_umbuchung_am_monatsanfang_in_der_vorschau() {
    let p = beispielhaushalt();
    let v = prognose::erstellen(&p.h, HEUTE).unwrap();
    let am = |konto: i64, tag: Tag| -> Vec<(String, i64)> {
        v.ereignisse
            .iter()
            .filter(|e| e.konto_id == konto && e.datum == tag)
            .map(|e| (e.text.clone(), e.real.als_cent()))
            .collect()
    };
    let lena = am(LENA, date!(2026 - 12 - 01));
    assert!(
        lena.contains(&("Haushaltsgeld Lena".to_string(), -100_000)),
        "{lena:?}"
    );
    let gem = am(GEM, date!(2026 - 12 - 01));
    assert!(
        gem.contains(&("Haushaltsgeld Lena".to_string(), 100_000)),
        "{gem:?}"
    );
    assert!(
        v.ereignisse
            .iter()
            .filter(|e| e.konto_id == LENA && e.text == "Haushaltsgeld Lena")
            .all(|e| e.umbuchung)
    );
    let tom_erster = am(TOM, date!(2026 - 12 - 01));
    assert!(
        !tom_erster
            .iter()
            .any(|(n, _)| n.starts_with("Haushaltsgeld")),
        "{tom_erster:?}"
    );
    let tom_spaeter = am(TOM, date!(2026 - 12 - 28));
    assert!(
        tom_spaeter.contains(&("Haushaltsgeld Tom (nach Gehalt)".to_string(), -180_000)),
        "{tom_spaeter:?}"
    );
    // Engpass auf Toms Konto am 02.12. – Ursachen Kreditrate und Kita, nicht das Haushaltsgeld.
    let engpass = prognose::engpaesse(&v)
        .into_iter()
        .find(|e| e.konto_id == TOM)
        .expect("Engpass auf Girokonto Tom");
    assert_eq!(engpass.am, date!(2026 - 12 - 02));
    assert!(
        !engpass
            .ursachen
            .iter()
            .any(|(name, _, _)| name.starts_with("Haushaltsgeld")),
        "{:?}",
        engpass.ursachen
    );
    // Stand nach dem 02.12. = Stand heute − Kreditrate − Kita.
    let stelle = (date!(2026 - 12 - 02) - HEUTE).whole_days() as usize;
    let k = v.konto(TOM).unwrap();
    assert_eq!(
        k.real[stelle],
        Cent::new(stand_am(&p.h, TOM, HEUTE) - 28_900 - 47_020)
    );

    // Monatsblatt: November Tag 01. mit Hinweis auf den neuen Tag, Dezember 28.
    let zeile = |monat: &str, name: &str| {
        plan::blatt::monatsblatt(&p.h, Monat::lesen(monat).unwrap(), HEUTE)
            .unwrap()
            .gruppen
            .into_iter()
            .flat_map(|g| g.zeilen)
            .find(|z| z.name == name)
    };
    let nov = zeile("2026-11", "Haushaltsgeld Tom").unwrap();
    assert_eq!(nov.faellig, "01.");
    assert!(
        !nov.erledigt,
        "die Zeile bleibt offen, damit der Satz zu sehen ist"
    );
    assert_eq!(
        nov.hinweis.as_deref(),
        Some("Ab Dezember 2026 am 28. („Haushaltsgeld Tom (nach Gehalt)“)")
    );
    assert!(zeile("2026-12", "Haushaltsgeld Tom").is_none());
    let dez = zeile("2026-12", "Haushaltsgeld Tom (nach Gehalt)").unwrap();
    assert_eq!(dez.faellig, "28.");
    assert_eq!(
        dez.hinweis.as_deref(),
        Some("Bis November 2026 am 1. („Haushaltsgeld Tom“)")
    );
    // Haushaltsgeld Lena läuft einfach weiter: kein Hinweis.
    assert_eq!(
        zeile("2026-11", "Haushaltsgeld Lena").unwrap().hinweis,
        None
    );
}
