//! T4 · Fremdwährung: Kurse mit Beleg, Euro-Gegenwert, „Auf allen Konten“ ehrlich über Währungen.
//! Alle Daten sind erfunden (Kurse, Konten, Beträge).

mod gemeinsam;

use gemeinsam::{giro, haushalt};
use kern::datum::Tag;
use kern::kurse::{self, KursEingabe};
use kern::{Haushalt, ansicht, einstellungen, import, rechnen};
use std::path::Path;
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

fn konto(h: &Haushalt, name: &str, saldo: &str, waehrung: &str) -> i64 {
    kern::erfassen::konto_speichern(
        h,
        None,
        &kern::erfassen::KontoEingabe {
            name: name.into(),
            bank: "Revolut".into(),
            iban: String::new(),
            kartennummer: String::new(),
            bild: String::new(),
            art: "giro".into(),
            besitzer: "gemeinsam".into(),
            waehrung: waehrung.into(),
            zugang: "import".into(),
            anfangsdatum: "01.01.2026".into(),
            anfangssaldo: saldo.into(),
            haushaltskonto: true,
        },
        true,
        HEUTE,
    )
    .unwrap()
    .id
    .unwrap()
}

fn eintragen(h: &Haushalt, waehrung: &str, tag: &str, kurs: &str) -> String {
    kurse::eintragen(
        h,
        HEUTE,
        &KursEingabe {
            waehrung: waehrung.into(),
            tag: tag.into(),
            kurs: kurs.into(),
            richtung: "euro_je_einheit".into(),
            quelle: "EZB-Referenzkurs".into(),
        },
    )
    .unwrap()
}

#[test]
fn gegenwert_mit_kurs_datum_und_quelle_im_rechenweg() {
    let t = haushalt();
    giro(&t.h, "Gemeinschaftskonto", 100_000);
    let usd = konto(&t.h, "Reisekonto", "250,00", "USD");
    assert_eq!(rechnen::euro_gegenwert(&t.h, usd, HEUTE).unwrap(), None);

    let satz = eintragen(&t.h, "usd", "27.11.2026", "0,92");
    assert_eq!(
        satz,
        "Kurs für USD am 27.11.2026 eingetragen: 1 USD = 0,9200 € (EZB-Referenzkurs)."
    );
    let stand = rechnen::kontostand(&t.h, usd, HEUTE).unwrap();
    assert_eq!(stand.betrag.text, "250,00 USD");
    let g = rechnen::euro_gegenwert(&t.h, usd, HEUTE).unwrap().unwrap();
    assert_eq!(g.schluessel, format!("gegenwert:{usd}"));
    assert_eq!(g.titel, "Reisekonto in Euro");
    assert_eq!(g.betrag.text, "230,00 €");
    assert_eq!(g.untertitel, None);
    assert_eq!(g.rechenweg[0].text, "Stand am 30.11.2026 in USD");
    assert_eq!(g.rechenweg[0].betrag.text, "250,00 USD");
    assert_eq!(
        g.rechenweg[1].text,
        "umgerechnet mit 1 USD = 0,9200 € (Kurs vom 27.11.2026, EZB-Referenzkurs), auf ganze Cent gerundet"
    );
    assert_eq!(g.rechenweg[1].betrag.text, "230,00 €");

    // „Auf allen Konten“ zählt das Konto mit; dieselbe Zahl auf Start und in Konten.
    let summe = rechnen::auf_allen_konten(&t.h, HEUTE).unwrap();
    assert_eq!(summe.betrag.text, "1.230,00 €");
    assert_eq!(
        summe.untertitel.as_deref(),
        Some("mit 1 Konto in USD (umgerechnet)")
    );
    assert_eq!(
        summe.rechenweg[1].text,
        "Reisekonto: 250,00 USD × 0,9200 € (Kurs vom 27.11.2026, EZB-Referenzkurs)"
    );
    assert_eq!(summe.rechenweg[1].betrag.text, "230,00 €");
    let teile: i64 = summe.rechenweg.iter().map(|z| z.betrag.cent).sum();
    assert_eq!(teile, summe.betrag.cent, "Rechenweg ergibt die Summe");
    assert_eq!(ansicht::konten(&t.h, HEUTE).unwrap().summe, summe);
    assert_eq!(ansicht::start(&t.h, HEUTE).unwrap().kennzahlen[0], summe);

    // Die Ansicht fürs Seitenpanel zeigt dieselbe Kennzahl.
    let a = kurse::ansicht(&t.h, HEUTE).unwrap();
    assert_eq!(a.konten.len(), 1);
    assert_eq!(a.konten[0].gegenwert.as_ref(), Some(&g));
    assert_eq!(a.konten[0].zustand, "Kurs vom 27.11.2026");
    assert!(a.konten[0].kurse[0].gilt && a.konten[0].kurse[0].loeschbar);
}

#[test]
fn ohne_kurs_bis_zum_stichtag_bleibt_das_konto_nicht_enthalten() {
    let t = haushalt();
    giro(&t.h, "Gemeinschaftskonto", 100_000);
    let usd = konto(&t.h, "Reisekonto", "250,00", "USD");
    eintragen(&t.h, "USD", "2026-11-20", "0,92");

    // Stichtag vor dem ersten Kurs: ehrlich nicht enthalten.
    let davor = rechnen::auf_allen_konten(&t.h, date!(2026 - 11 - 19)).unwrap();
    assert_eq!(davor.betrag.text, "1.000,00 €");
    assert_eq!(
        davor.untertitel.as_deref(),
        Some("ohne 1 Konto in USD (nicht umgerechnet)")
    );
    assert_eq!(
        davor.rechenweg[1].text,
        "Reisekonto – nicht enthalten (in USD, kein Kurs hinterlegt)"
    );
    assert_eq!(davor.rechenweg[1].betrag.text, "250,00 USD");
    assert_eq!(
        rechnen::euro_gegenwert(&t.h, usd, date!(2026 - 11 - 19)).unwrap(),
        None
    );
    // Der Stichtag selbst zählt mit.
    let am_tag = rechnen::auf_allen_konten(&t.h, date!(2026 - 11 - 20)).unwrap();
    assert_eq!(am_tag.betrag.text, "1.230,00 €");

    // Ein Kurs für eine andere Währung hilft nicht.
    let chf = konto(&t.h, "Sparkonto Schweiz", "100,00", "CHF");
    let s = rechnen::auf_allen_konten(&t.h, HEUTE).unwrap();
    assert_eq!(s.betrag.text, "1.230,00 €");
    assert!(
        s.untertitel.as_deref().unwrap().ends_with(
            "mit 1 Konto in USD (umgerechnet) · ohne 1 Konto in CHF (nicht umgerechnet)"
        )
    );
    let a = kurse::ansicht(&t.h, HEUTE).unwrap();
    let z = a.konten.iter().find(|k| k.konto_id == chf).unwrap();
    assert_eq!((z.zustand.as_str(), z.ton), ("Kurs fehlt", "achtung"));
    assert!(z.gegenwert.is_none());
    assert!(z.hinweis.contains("zählt deshalb nicht"));
}

#[test]
fn alter_kurs_macht_gegenwert_und_summe_vorlaeufig() {
    let t = haushalt();
    giro(&t.h, "Gemeinschaftskonto", 100_000);
    let usd = konto(&t.h, "Reisekonto", "250,00", "USD");
    // Genau 7 Tage alt (23.11. → 30.11.): noch nicht vorläufig.
    eintragen(&t.h, "USD", "23.11.2026", "0,92");
    let g = rechnen::euro_gegenwert(&t.h, usd, HEUTE).unwrap().unwrap();
    assert_eq!(g.untertitel, None);
    // Am Tag danach (8 Tage): vorläufig – auch über den Monatswechsel.
    let morgen = date!(2026 - 12 - 01);
    let g = rechnen::euro_gegenwert(&t.h, usd, morgen).unwrap().unwrap();
    assert_eq!(
        g.untertitel.as_deref(),
        Some("vorläufig: Kurs für USD vom 23.11.2026 ist älter als 7 Tage")
    );
    assert_eq!(g.betrag.text, "230,00 €", "gerechnet wird trotzdem");
    let s = rechnen::auf_allen_konten(&t.h, morgen).unwrap();
    assert_eq!(s.betrag.text, "1.230,00 €");
    assert_eq!(
        s.untertitel.as_deref(),
        Some(
            "vorläufig: Kurs für USD vom 23.11.2026 ist älter als 7 Tage · mit 1 Konto in USD (umgerechnet)"
        )
    );
    assert!(s.rechenweg[1].text.ends_with("– vorläufig"));
    let a = kurse::ansicht(&t.h, morgen).unwrap();
    assert!(a.konten[0].vorlaeufig);
    assert_eq!(a.konten[0].zustand, "vorläufig · Kurs vom 23.11.2026");

    // Die Frist ist eine Einstellung.
    einstellungen::setzen(&t.h, "kurse.vorlaeufig_ab_tagen", "3").unwrap();
    let g = rechnen::euro_gegenwert(&t.h, usd, HEUTE).unwrap().unwrap();
    assert!(g.untertitel.unwrap().ends_with("älter als 3 Tage"));
    einstellungen::setzen(&t.h, "kurse.vorlaeufig_ab_tagen", "30").unwrap();
    assert!(!kurse::ansicht(&t.h, morgen).unwrap().konten[0].vorlaeufig);
}

#[test]
fn juengster_kurs_gilt_und_rundung_ist_centgenau() {
    let t = haushalt();
    let usd = konto(&t.h, "Reisekonto", "33,33", "USD");
    eintragen(&t.h, "USD", "20.11.2026", "0,90");
    eintragen(&t.h, "USD", "27.11.2026", "0,925");
    // 33,33 × 0,925 = 30,83025 → 30,83 €
    let g = rechnen::euro_gegenwert(&t.h, usd, HEUTE).unwrap().unwrap();
    assert_eq!(g.betrag.cent, 3_083);
    // Am 26.11. galt noch der Kurs vom 20.11.: 33,33 × 0,90 = 29,997 → 30,00 €
    let g = rechnen::euro_gegenwert(&t.h, usd, date!(2026 - 11 - 26))
        .unwrap()
        .unwrap();
    assert_eq!(g.betrag.cent, 3_000);
    // Negativer Stand (überzogen): Rundung weg von null. −0,05 USD × 0,90 = −0,045 → −0,05 €
    let minus = konto(&t.h, "Kreditkarte USD", "-0,05", "USD");
    let g = rechnen::euro_gegenwert(&t.h, minus, date!(2026 - 11 - 26))
        .unwrap()
        .unwrap();
    assert_eq!(g.betrag.text, "−0,05 €");

    // Derselbe Tag noch einmal von Hand: ersetzt, kein zweiter Eintrag.
    eintragen(&t.h, "USD", "27.11.2026", "0,93");
    let liste = kurse::kurse(&t.h, "USD").unwrap();
    assert_eq!(liste.len(), 2);
    assert_eq!(liste[0].euro_millionstel, 930_000);
}

#[test]
fn eingabe_wie_die_ezb_und_pruefungen() {
    let t = haushalt();
    konto(&t.h, "Reisekonto", "100,00", "USD");
    let eingabe = |tag: &str, kurs: &str, richtung: &str, quelle: &str| KursEingabe {
        waehrung: "USD".into(),
        tag: tag.into(),
        kurs: kurs.into(),
        richtung: richtung.into(),
        quelle: quelle.into(),
    };
    let satz = kurse::eintragen(
        &t.h,
        HEUTE,
        &eingabe(
            "27.11.2026",
            "1,0870",
            "einheiten_je_euro",
            "EZB-Referenzkurs",
        ),
    )
    .unwrap();
    assert!(satz.contains("1 USD = 0,919963 €"), "{satz}");
    let a = kurse::ansicht(&t.h, HEUTE).unwrap();
    assert_eq!(a.konten[0].kurse[0].eingabe, "1 € = 1,0870 USD");
    assert_eq!(a.konten[0].kurse[0].herkunft, "von Hand eingetragen");
    assert_eq!(
        a.konten[0].gegenwert.as_ref().unwrap().betrag.text,
        "92,00 €"
    );

    for (e, wort) in [
        (
            eingabe("27.11.2026", "0,92", "euro_je_einheit", " "),
            "woher",
        ),
        (
            eingabe("01.12.2026", "0,92", "euro_je_einheit", "Bank"),
            "Zukunft",
        ),
        (eingabe("", "0,92", "euro_je_einheit", "Bank"), "Tag"),
        (
            eingabe("27.11.2026", "0", "euro_je_einheit", "Bank"),
            "größer als null",
        ),
        (
            eingabe("27.11.2026", "1,5 ungefähr", "euro_je_einheit", "Bank"),
            "Zahl",
        ),
    ] {
        let fehler = kurse::eintragen(&t.h, HEUTE, &e).unwrap_err().to_string();
        assert!(fehler.contains(wort), "{fehler}");
    }
    let euro = KursEingabe {
        waehrung: "EUR".into(),
        ..eingabe("27.11.2026", "1", "euro_je_einheit", "Bank")
    };
    assert!(kurse::eintragen(&t.h, HEUTE, &euro).is_err());
    assert_eq!(kurse::kurse(&t.h, "USD").unwrap().len(), 1);

    // Entfernen: Das Konto ist wieder ehrlich „nicht enthalten“.
    let id = kurse::kurse(&t.h, "USD").unwrap()[0].id;
    assert_eq!(
        kurse::loeschen(&t.h, id).unwrap(),
        "Kurs für USD vom 27.11.2026 entfernt."
    );
    assert!(kurse::loeschen(&t.h, id).is_err());
    let s = rechnen::auf_allen_konten(&t.h, HEUTE).unwrap();
    assert_eq!(s.betrag.cent, 0);
    assert!(s.rechenweg[0].text.contains("nicht enthalten"));
}

fn revolut() -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/daten/import/revolut.csv"))
        .unwrap()
}

/// Der Export zeigt einen Umtausch 100,50 € (mit Gebühr) → 107,20 USD am 07.11.2026.
#[test]
fn kurs_aus_dem_umtausch_im_export_erkannt() {
    let t = haushalt();
    let eur = konto(&t.h, "Revolut Current EUR", "0,00", "EUR");
    let usd = konto(&t.h, "Revolut Current USD", "0,00", "USD");
    let e = import::einlesen(&t.h, &revolut(), "revolut.csv", None).unwrap();
    assert!(
        e.text.contains("1 Kurs aus einem Umtausch erkannt."),
        "{}",
        e.text
    );

    let liste = kurse::kurse(&t.h, "USD").unwrap();
    assert_eq!(liste.len(), 1);
    let k = &liste[0];
    assert_eq!(k.tag, date!(2026 - 11 - 07));
    // 100,50 € ÷ 107,20 USD = 0,9375 genau.
    assert_eq!(k.euro_millionstel, 937_500);
    assert_eq!(k.herkunft, kurse::Herkunft::Export);
    assert_eq!(k.quelle, "tatsächlicher Kurs eines Umtauschs bei Revolut");
    assert_eq!(k.eingabe, "100,50 € für 107,20 USD");
    assert!(
        k.umsatz_id.is_some(),
        "der Beleg ist die Buchung in US-Dollar"
    );
    let _ = usd;

    // Stand 74,80 USD × 0,9375 = 70,125 → 70,13 €; mit dem Euro-Konto (81,50 € gebucht,
    // dazu 41,00 € vorgemerkt) in der Summe.
    let g = rechnen::euro_gegenwert(&t.h, usd, date!(2026 - 11 - 10))
        .unwrap()
        .unwrap();
    assert_eq!(g.betrag.text, "70,13 €");
    assert!(
        g.rechenweg[1]
            .text
            .contains("Kurs vom 07.11.2026, tatsächlicher Kurs eines Umtauschs bei Revolut")
    );
    let euro_stand = rechnen::kontostand(&t.h, eur, date!(2026 - 11 - 10)).unwrap();
    let s = rechnen::auf_allen_konten(&t.h, date!(2026 - 11 - 10)).unwrap();
    assert_eq!(s.betrag.cent, euro_stand.betrag.cent + 7_013);

    // Am 30.11. ist der Kurs 23 Tage alt: vorläufig.
    let a = kurse::ansicht(&t.h, HEUTE).unwrap();
    assert!(a.konten[0].vorlaeufig);
    let zeile = &a.konten[0].kurse[0];
    assert_eq!(zeile.herkunft, "aus einem Umtausch erkannt");
    assert!(!zeile.loeschbar);
    assert_eq!(zeile.buchung_id, k.umsatz_id);
    assert!(kurse::loeschen(&t.h, k.id).is_err(), "hängt an der Buchung");

    // Derselbe Export noch einmal: kein zweiter Kurs.
    import::einlesen(&t.h, &revolut(), "revolut.csv", None).unwrap();
    assert_eq!(kurse::aus_umtausch_erkennen(&t.h).unwrap(), 0);
    assert_eq!(kurse::kurse(&t.h, "USD").unwrap().len(), 1);

    // Ein von Hand eingetragener Kurs für denselben Tag geht vor.
    eintragen(&t.h, "USD", "07.11.2026", "0,93");
    let gilt = kurse::kurs_am(&t.h, "USD", date!(2026 - 11 - 07))
        .unwrap()
        .unwrap();
    assert_eq!(gilt.herkunft, kurse::Herkunft::Hand);

    // Wird die Buchung gelöscht, ist der Kurs aus dem Export ohne Beleg und gilt nicht mehr.
    kern::buchungen::umsatz_entfernen(&t.h, k.umsatz_id.unwrap()).unwrap();
    let rest = kurse::kurse(&t.h, "USD").unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].herkunft, kurse::Herkunft::Hand);
}

/// Erst nach der Antwort auf „Zu welchem Konto gehört …?“ sind beide Seiten gebucht.
#[test]
fn kurs_wird_auch_nach_der_kontozuordnung_erkannt() {
    let t = haushalt();
    konto(&t.h, "Revolut Current EUR", "0,00", "EUR");
    let e = import::einlesen(&t.h, &revolut(), "revolut.csv", None).unwrap();
    assert_eq!(e.wartend.len(), 1, "das Dollar-Konto ist noch unbekannt");
    assert!(kurse::kurse(&t.h, "USD").unwrap().is_empty());
    let aufgabe = kern::aufgaben::offene(&t.h)
        .unwrap()
        .into_iter()
        .find(|a| a.art == "import.konto_zuordnen")
        .unwrap();
    kern::aufgaben::beantworten(&t.h, aufgabe.id, Some("neu"), kern::datei::Quelle::Hand).unwrap();
    let liste = kurse::kurse(&t.h, "USD").unwrap();
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].euro_millionstel, 937_500);
}

/// Kein Kurs aus Zufallspaaren: gleiche Bank und gleicher Tag reichen nicht.
#[test]
fn kein_kurs_ohne_eindeutigen_umtausch() {
    let t = haushalt();
    konto(&t.h, "Revolut Current EUR", "0,00", "EUR");
    konto(&t.h, "Revolut Current USD", "0,00", "USD");
    let csv = "Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance\n\
CARD_PAYMENT,Current,2026-11-07 10:00:00,2026-11-07 10:00:01,Museum Beispiel,-100.00,0.00,EUR,COMPLETED,100.00\n\
TOPUP,Current,2026-11-07 10:00:00,2026-11-07 10:00:01,Top-up,107.20,0.00,USD,COMPLETED,107.20\n\
EXCHANGE,Current,2026-11-08 10:00:00,2026-11-08 10:00:01,Exchanged to USD,-50.00,0.00,EUR,COMPLETED,50.00\n\
EXCHANGE,Current,2026-11-08 11:00:00,2026-11-08 11:00:01,Exchanged to USD,-20.00,0.00,EUR,COMPLETED,30.00\n\
EXCHANGE,Current,2026-11-08 10:00:00,2026-11-08 10:00:01,Exchanged from EUR,54.00,0.00,USD,COMPLETED,161.20\n\
EXCHANGE,Current,2026-11-08 11:00:00,2026-11-08 11:00:01,Exchanged from EUR,21.50,0.00,USD,COMPLETED,182.70\n";
    import::einlesen(&t.h, csv.as_bytes(), "revolut.csv", None).unwrap();
    assert!(
        kurse::kurse(&t.h, "USD").unwrap().is_empty(),
        "zwei Umtausche am selben Tag lassen sich nicht sicher paaren"
    );
}

/// Der Beispielhaushalt führt nur Euro: Seine festgeschriebene Summe bleibt, ohne Untertitel.
#[test]
fn beispielhaushalt_bleibt_in_euro_unveraendert() {
    let ordner = tempfile::tempdir().unwrap();
    let h = kern::beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let s = rechnen::auf_allen_konten(&h, kern::beispiel::HEUTE).unwrap();
    assert_eq!(s.betrag.text, "8.111,20 €");
    assert_eq!(s.untertitel, None);
    assert!(
        kurse::ansicht(&h, kern::beispiel::HEUTE)
            .unwrap()
            .konten
            .is_empty()
    );
}
