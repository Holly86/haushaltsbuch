//! Schritt 9 · K: Kredite im Vermögensverlauf (Plan › Ziele). Die Restschuld laut Tilgungsplan
//! zählt zu den Schulden – vergangen und künftig, mit Ausblick bis zur letzten Rate. Dieselbe Zahl
//! wie die Kennzahl „Restschuld“ am Vertrag. Nie doppelt, wenn der Kredit schon als Konto geführt
//! wird. Nur erfundene Daten.

mod gemeinsam;

use gemeinsam::{Test, giro, haushalt, konto};
use kern::buchungen::KontoArt;
use kern::plan::Rhythmus;
use kern::plan::ziele::{self, AusblickZeile, Verlauf, VerlaufZeile};
use kern::prognose;
use kern::rechnen::Kennzahl;
use kern::vertraege::massnahmen::{self, KreditMassnahme, NeueMassnahme, WirkungArt};
use kern::vertraege::{self, Art, NeuerVertrag, PlanWahl, Status, ansicht};
use kern::{Cent, Haushalt};
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);

fn summe(k: &Kennzahl) -> i64 {
    k.rechenweg.iter().map(|z| z.betrag.cent).sum()
}

#[allow(clippy::too_many_arguments)]
fn vertrag(
    h: &Haushalt,
    art: Art,
    name: &str,
    konto: i64,
    darlehen: i64,
    rate: i64,
    zins: i64,
    erste: time::Date,
) -> i64 {
    vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Musterbank".into(),
            darlehen: Some(Cent::new(darlehen)),
            zins,
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                art,
                name,
                konto,
                Cent::new(rate),
                Rhythmus::Monatlich,
                erste,
            )
        },
        HEUTE,
    )
    .unwrap()
}

fn verlauf(h: &Haushalt) -> Verlauf {
    let p = prognose::erstellen(h, HEUTE).unwrap();
    ziele::verlauf_mit_ausblick(h, &p, HEUTE).unwrap()
}

fn zeile<'a>(v: &'a Verlauf, monat: &str) -> &'a VerlaufZeile {
    v.zeilen
        .iter()
        .find(|z| z.monat == monat)
        .unwrap_or_else(|| panic!("{monat} fehlt"))
}

fn ausblick<'a>(v: &'a Verlauf, monat: &str) -> &'a AusblickZeile {
    v.ausblick
        .iter()
        .find(|z| z.monat == monat)
        .unwrap_or_else(|| panic!("{monat} fehlt im Ausblick"))
}

/// Die Zeile „<Name> – Restschuld laut Tilgungsplan“ im Rechenweg der Schulden.
fn restschuld_im_rechenweg(k: &Kennzahl, name: &str) -> Option<i64> {
    k.rechenweg
        .iter()
        .find(|z| z.text.starts_with(&format!("{name} – Restschuld")))
        .map(|z| z.betrag.cent)
}

/// Die Kennzahl „Restschuld“ am Vertrag (Stand heute).
fn kachel(t: &Test, id: i64) -> Kennzahl {
    ansicht::detail(&t.h, id, None, None, HEUTE)
        .unwrap()
        .kacheln
        .into_iter()
        .find(|k| k.titel == "Restschuld")
        .and_then(|k| k.kennzahl)
        .unwrap()
}

#[test]
fn restschuld_je_monatsende_rate_am_monatsletzten_und_gleiche_zahl_wie_am_vertrag() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Giro", 1_000_000);
    // 10.000,00 € zu 6 %, 300,00 € am Monatsletzten ab 31.01.2026.
    let id = vertrag(
        h,
        Art::Kredit,
        "Kredit",
        g,
        1_000_000,
        30_000,
        6_000,
        date!(2026 - 01 - 31),
    );
    let d = vertraege::laden(h, id)
        .unwrap()
        .tilgungsplan()
        .unwrap()
        .unwrap();
    let rest_nach = |tag: time::Date| d.iter().rfind(|z| z.datum <= tag).unwrap().rest.als_cent();
    let v = verlauf(h);
    // Januar: Die Rate am 31.01. (Stichtag = Monatsletzter) zählt schon mit.
    let januar = zeile(&v, "Januar 2026");
    assert_eq!(januar.herkunft, "gebucht");
    assert_eq!(
        restschuld_im_rechenweg(&januar.schulden, "Kredit"),
        Some(-rest_nach(date!(2026 - 01 - 31)))
    );
    // Februar: Rate am 28.02. (kurzer Monat) zählt mit.
    assert_eq!(
        restschuld_im_rechenweg(&zeile(&v, "Februar 2026").schulden, "Kredit"),
        Some(-rest_nach(date!(2026 - 02 - 28)))
    );
    // Laufender Monat: Stichtag heute (30.11.) = Rate des Monats am 30.11.
    let november = zeile(&v, "November 2026");
    assert_eq!(november.herkunft, "erwartet");
    let rest = kachel(&t, id);
    assert_eq!(rest.schluessel, format!("vertrag_restschuld:{id}"));
    assert_eq!(
        restschuld_im_rechenweg(&november.schulden, "Kredit"),
        Some(-rest.betrag.cent),
        "dieselbe Zahl wie am Vertrag"
    );
    assert_eq!(rest.betrag.cent, rest_nach(date!(2026 - 11 - 30)));
    assert_eq!(summe(&rest), rest.betrag.cent);
    // Jahreswechsel: Dezember und Januar je eine Rate weniger.
    assert_eq!(
        restschuld_im_rechenweg(&zeile(&v, "Januar 2027").schulden, "Kredit"),
        Some(-rest_nach(date!(2027 - 01 - 31)))
    );
    for z in &v.zeilen {
        assert_eq!(summe(&z.schulden), z.schulden.betrag.cent, "{}", z.monat);
        assert_eq!(summe(&z.vermoegen), z.vermoegen.betrag.cent, "{}", z.monat);
        assert_eq!(
            z.guthaben.betrag.cent + z.schulden.betrag.cent,
            z.vermoegen.betrag.cent
        );
    }
    // Ausblick: nach Oktober 2027 nur Jahresenden bis zur letzten Rate.
    let letzte = d.last().unwrap().datum;
    assert!(letzte.year() >= 2028, "{letzte}");
    assert_eq!(v.ausblick.first().unwrap().monat, "Dezember 2027");
    let ende = v.ausblick.last().unwrap();
    assert_eq!(ende.monat, format!("Dezember {}", letzte.year()));
    assert_eq!(ende.schulden.betrag.cent, 0);
    assert_eq!(
        ende.markierungen,
        vec![format!(
            "Kredit: letzte Rate am {} – danach frei: 300,00 €/Monat",
            kern::datum::anzeigen(letzte)
        )]
    );
    let dez27 = ausblick(&v, "Dezember 2027");
    assert_eq!(dez27.schulden.schluessel, "schulden:2027-12");
    assert_eq!(
        dez27.schulden.betrag.cent,
        -rest_nach(date!(2027 - 12 - 31))
    );
    assert_eq!(summe(&dez27.schulden), dez27.schulden.betrag.cent);
    assert!(dez27.markierungen.is_empty());
    // Vor der Auszahlung (eine Ratenlänge vor der ersten Rate) gibt es keine Schuld.
    let vorher = Restschuld::laden(h, &vertraege::laden(h, id).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(vorher.ab, date!(2025 - 12 - 31));
}

use kern::vertraege::restschuld::Restschuld;

#[test]
fn null_prozent_ratenkauf_beginnt_mit_dem_kaufpreis_und_endet_mit_markierung() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Giro", 500_000);
    // 1.200,00 € in zwölf Raten zu 100,00 €, erste Rate 15.12.2026.
    vertrag(
        h,
        Art::Ratenkauf,
        "Fernseher 0 %",
        g,
        120_000,
        10_000,
        0,
        date!(2026 - 12 - 15),
    );
    let v = verlauf(h);
    // Oktober: noch nicht gekauft (Auszahlung angenommen am 15.11.2026).
    assert_eq!(
        restschuld_im_rechenweg(&zeile(&v, "Oktober 2026").schulden, "Fernseher 0 %"),
        None
    );
    let nov = zeile(&v, "November 2026");
    assert_eq!(
        restschuld_im_rechenweg(&nov.schulden, "Fernseher 0 %"),
        Some(-120_000)
    );
    assert_eq!(
        restschuld_im_rechenweg(&zeile(&v, "Dezember 2026").schulden, "Fernseher 0 %"),
        Some(-110_000)
    );
    assert_eq!(
        restschuld_im_rechenweg(&zeile(&v, "Oktober 2027").schulden, "Fernseher 0 %"),
        Some(-10_000)
    );
    // Die letzte Rate am 15.11.2027 liegt nach der Vorschau: Ausblick Dezember 2027 mit 0,00 €.
    assert_eq!(v.ausblick.len(), 1);
    let dez = &v.ausblick[0];
    assert_eq!(dez.monat, "Dezember 2027");
    assert_eq!(dez.schulden.betrag.cent, 0);
    assert_eq!(
        dez.markierungen,
        vec!["Fernseher 0 %: letzte Rate am 15.11.2027 – danach frei: 100,00 €/Monat".to_string()]
    );
}

#[test]
fn sondertilgung_senkt_die_restschuld_ab_ihrer_rate_am_vertrag_und_im_verlauf() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Giro", 1_000_000);
    let id = vertrag(
        h,
        Art::Kredit,
        "Kredit",
        g,
        1_000_000,
        30_000,
        6_000,
        date!(2026 - 01 - 31),
    );
    let ohne = verlauf(h);
    massnahmen::umgesetzt_speichern_mit(
        h,
        None,
        &NeueMassnahme {
            name: "Sondertilgung Juni".into(),
            vertrag_id: id,
            umgesetzt_am: date!(2026 - 06 - 15),
            vorher: Cent::NULL,
            geplant: Cent::NULL,
            wechselkosten_geplant: Cent::NULL,
            wechselkosten_ist: None,
            notiz: String::new(),
        },
        Some(&KreditMassnahme {
            art: WirkungArt::Sondertilgung,
            sondertilgung: Some(Cent::new(200_000)),
            zins_neu: None,
            folge_vertrag_id: None,
        }),
        HEUTE,
    )
    .unwrap();
    let mit = verlauf(h);
    let rest = |v: &Verlauf, monat: &str| {
        restschuld_im_rechenweg(&zeile(v, monat).schulden, "Kredit").unwrap()
    };
    // Mai: noch gleich. Juni: mit der Rate am 30.06. zusätzlich 2.000,00 € getilgt.
    assert_eq!(rest(&mit, "Mai 2026"), rest(&ohne, "Mai 2026"));
    assert_eq!(rest(&mit, "Juni 2026"), rest(&ohne, "Juni 2026") + 200_000);
    // Danach weniger Zinsen: Der Abstand wächst.
    assert!(rest(&mit, "November 2026") - rest(&ohne, "November 2026") > 200_000);
    let k = kachel(&t, id);
    assert_eq!(
        restschuld_im_rechenweg(&zeile(&mit, "November 2026").schulden, "Kredit"),
        Some(-k.betrag.cent)
    );
    assert!(
        k.rechenweg
            .iter()
            .any(|z| z.text == "Sondertilgung mit der Rate am 30.06.2026"
                && z.betrag.cent == -200_000)
    );
    assert_eq!(summe(&k), k.betrag.cent);
    // Der Kredit endet früher.
    assert!(mit.ausblick.len() <= ohne.ausblick.len());
}

#[test]
fn kredit_als_konto_gefuehrt_zaehlt_nicht_doppelt() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Giro", 500_000);
    // Das Kreditkonto bei derselben Bank (Testbank) steht schon mit −5.000,00 € in den Konten.
    let kreditkonto = konto(h, "Ratenkredit", KontoArt::Kredit, -500_000);
    let id = vertraege::anlegen(
        h,
        &NeuerVertrag {
            anbieter: "Testbank".into(),
            darlehen: Some(Cent::new(600_000)),
            zins: 5_000,
            plan: PlanWahl::Keiner,
            ..NeuerVertrag::einfach(
                Art::Kredit,
                "Autokredit",
                g,
                Cent::new(20_000),
                Rhythmus::Monatlich,
                date!(2026 - 03 - 01),
            )
        },
        HEUTE,
    )
    .unwrap();
    let v = verlauf(h);
    for monat in ["Juni 2026", "November 2026", "März 2027"] {
        let s = &zeile(&v, monat).schulden;
        assert_eq!(restschuld_im_rechenweg(s, "Autokredit"), None, "{monat}");
        assert!(
            s.rechenweg.iter().any(|z| z
                .text
                .starts_with("Autokredit: als Konto „Ratenkredit“ geführt – zählt nur dort")
                && z.betrag.cent == 0),
            "{monat}: Regel im Rechenweg"
        );
        assert_eq!(summe(s), s.betrag.cent);
    }
    assert_eq!(zeile(&v, "Juni 2026").schulden.betrag.cent, -500_000);
    let regel =
        kern::vertraege::restschuld::als_konto(h, &vertraege::laden(h, id).unwrap()).unwrap();
    assert!(
        matches!(regel, kern::vertraege::restschuld::AlsKonto::Ja { konto_id, .. } if konto_id == kreditkonto)
    );
    // Im Ausblick (ohne Kontostände) zählt die Restschuld laut Plan – mit dem Konto im Namen.
    let a = v.ausblick.first().unwrap();
    assert!(
        a.schulden
            .rechenweg
            .iter()
            .any(|z| z.text == "Autokredit – Restschuld laut Tilgungsplan (Konto „Ratenkredit“)")
    );
    assert!(v.warnungen.is_empty());

    // Zweites Kreditkonto bei derselben Bank: nicht eindeutig – zählt, mit Warnung.
    konto(h, "Rahmenkredit", KontoArt::Kredit, -100_000);
    let v = verlauf(h);
    assert!(restschuld_im_rechenweg(&zeile(&v, "Juni 2026").schulden, "Autokredit").is_some());
    assert_eq!(v.warnungen.len(), 1);
    assert!(
        v.warnungen[0].contains("Ratenkredit, Rahmenkredit"),
        "{}",
        v.warnungen[0]
    );
}

#[test]
fn belastungskonto_ist_das_kreditkonto() {
    let t = haushalt();
    let h = &t.h;
    let kreditkonto = konto(h, "Darlehenskonto", KontoArt::Kredit, -300_000);
    vertrag(
        h,
        Art::Kredit,
        "Darlehen",
        kreditkonto,
        300_000,
        10_000,
        3_000,
        date!(2026 - 02 - 28),
    );
    let v = verlauf(h);
    let s = &zeile(&v, "Mai 2026").schulden;
    assert_eq!(restschuld_im_rechenweg(s, "Darlehen"), None);
    assert_eq!(s.betrag.cent, -300_000);
}

#[test]
fn abgezahlter_vertrag_zaehlt_ab_dem_ende_nicht_mehr() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Giro", 500_000);
    // Plan bis 01.12.2026, aber schon am 01.08.2026 als abgezahlt vermerkt (Rest auf einmal bezahlt).
    let id = vertrag(
        h,
        Art::Ratenkauf,
        "Waschmaschine",
        g,
        120_000,
        10_000,
        0,
        date!(2026 - 01 - 01),
    );
    vertraege::status_setzen(h, id, Status::Abgezahlt, Some(date!(2026 - 08 - 01)), HEUTE).unwrap();
    let v = verlauf(h);
    assert_eq!(
        restschuld_im_rechenweg(&zeile(&v, "Juli 2026").schulden, "Waschmaschine"),
        Some(-50_000)
    );
    for monat in ["August 2026", "November 2026"] {
        assert_eq!(
            restschuld_im_rechenweg(&zeile(&v, monat).schulden, "Waschmaschine"),
            None
        );
    }
    assert_eq!(
        zeile(&v, "August 2026").markierungen,
        vec!["Waschmaschine: letzte Rate am 01.08.2026 – danach frei: 100,00 €/Monat".to_string()]
    );
    assert!(v.ausblick.is_empty());
    let k = kachel(&t, id);
    assert_eq!(k.betrag.cent, 0);
    assert!(
        k.rechenweg
            .iter()
            .any(|z| z.text == "Als abgezahlt vermerkt zum 01.08.2026")
    );
    assert_eq!(summe(&k), 0);
}

#[test]
fn ausblick_hoechstens_zehn_jahre() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Giro", 500_000);
    // 300.000,00 € zu 3 %, 1.000,00 € im Monat: läuft über 40 Jahre.
    vertrag(
        h,
        Art::Kredit,
        "Baufinanzierung",
        g,
        30_000_000,
        100_000,
        3_000,
        date!(2026 - 01 - 30),
    );
    let v = verlauf(h);
    let monate: Vec<&str> = v.ausblick.iter().map(|z| z.monat.as_str()).collect();
    assert_eq!(monate.first(), Some(&"Dezember 2027"));
    // November 2026 + 120 Monate = November 2036: letztes Jahresende davor ist Dezember 2035.
    assert_eq!(monate.last(), Some(&"Dezember 2035"));
    assert_eq!(monate.len(), 9);
    assert!(
        v.ausblick
            .iter()
            .all(|z| z.schulden.betrag.cent < 0 && z.markierungen.is_empty())
    );
    // Fallende Schuld, Balken im Verhältnis zum größten Betrag.
    assert!(
        v.ausblick
            .windows(2)
            .all(|w| w[0].schulden.betrag.cent < w[1].schulden.betrag.cent)
    );
    assert!(
        v.ausblick
            .iter()
            .all(|z| (0..=1000).contains(&z.schulden_promille))
    );
}
