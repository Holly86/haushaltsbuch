//! Schritt 8 · J · Steuer-Jahresabschluss: Prüfpunkte aus vorhandenen Daten, erwartete
//! Bescheinigungen, Fortschritt, Abgabefrist (Einstellung, Wochenende, Feiertag, Schaltjahr),
//! Erinnerung in „Zu erledigen“ ab Januar, Haken von Hand und Vorschläge der KI (Attrappe).
//! Alle Daten sind erfunden (Beispielhaushalt „Tom und Lena“), der „Schlüssel“ ist ausgedacht.

use kern::hintergrund::{Direkt, Still};
use kern::jahresabschluss::{
    self, BescheinigungEingabe, JahresabschlussAnsicht, Punkt, Stand, frist_regulaer,
    naechster_werktag,
};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort, vorabruf};
use kern::steuermappe::{self, FallEingabe};
use kern::{Haushalt, aufgaben, beispiel, einstellungen, erfassen};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use time::macros::date;

const HEUTE: time::Date = date!(2026 - 11 - 30);
const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";

fn beispielhaushalt() -> (tempfile::TempDir, Haushalt) {
    let ordner = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    (ordner, h)
}

fn punkt<'a>(a: &'a JahresabschlussAnsicht, titel: &str) -> &'a Punkt {
    a.gruppen
        .iter()
        .flat_map(|g| g.punkte.iter())
        .find(|p| p.titel.starts_with(titel))
        .unwrap_or_else(|| panic!("Punkt „{titel}“ fehlt"))
}

fn alle(a: &JahresabschlussAnsicht) -> Vec<&Punkt> {
    a.gruppen.iter().flat_map(|g| g.punkte.iter()).collect()
}

fn erinnerungen(h: &Haushalt) -> Vec<aufgaben::Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == jahresabschluss::ART_ERINNERUNG)
        .collect()
}

// ───────────────────────── Frist ─────────────────────────

#[test]
fn frist_ende_juli_des_folgejahres_und_wochenende() {
    // Standard 7: Ende Juli des Folgejahres. Der 31.07.2027 ist ein Samstag → Montag 02.08.2027.
    assert_eq!(frist_regulaer(2026, 7), date!(2027 - 07 - 31));
    assert_eq!(
        naechster_werktag(date!(2027 - 07 - 31), "NI"),
        date!(2027 - 08 - 02)
    );
    // Werktag bleibt (Stichtag inklusive).
    assert_eq!(frist_regulaer(2025, 7), date!(2026 - 07 - 31));
    assert_eq!(
        naechster_werktag(date!(2026 - 07 - 31), "NI"),
        date!(2026 - 07 - 31)
    );
    // Sonntag → Montag.
    assert_eq!(frist_regulaer(2025, 14), date!(2027 - 02 - 28));
    assert_eq!(
        naechster_werktag(date!(2027 - 02 - 28), "NI"),
        date!(2027 - 03 - 01)
    );
}

#[test]
fn frist_monatswechsel_schaltjahr_und_feiertag() {
    // 14 Monate nach Ende 2026 = Ende Februar 2028, ein Schaltjahr.
    assert_eq!(frist_regulaer(2026, 14), date!(2028 - 02 - 29));
    // 12 Monate: Jahreswechsel richtig.
    assert_eq!(frist_regulaer(2026, 12), date!(2027 - 12 - 31));
    assert_eq!(frist_regulaer(2026, 1), date!(2027 - 01 - 31));
    // Reformationstag: Feiertag in Niedersachsen, nicht in Bayern.
    assert_eq!(frist_regulaer(2028, 10), date!(2029 - 10 - 31));
    assert_eq!(
        naechster_werktag(date!(2029 - 10 - 31), "NI"),
        date!(2029 - 11 - 01)
    );
    assert_eq!(
        naechster_werktag(date!(2029 - 10 - 31), "BY"),
        date!(2029 - 10 - 31)
    );
}

#[test]
fn frist_kommt_aus_der_einstellung() {
    let (_o, h) = beispielhaushalt();
    let f = jahresabschluss::frist(&h, 2026, HEUTE, false).unwrap();
    assert_eq!(f.text, "Montag, 02.08.2027");
    assert_eq!(
        f.hinweis.as_deref(),
        Some("Der 31.07.2027 ist ein Samstag: Es reicht der nächste Werktag.")
    );
    assert_eq!(f.unter, "noch 245 Tage");
    assert_eq!(f.ton, "neutral");
    einstellungen::setzen(&h, jahresabschluss::EINSTELLUNG_FRIST, "14").unwrap();
    let f = jahresabschluss::frist(&h, 2026, HEUTE, false).unwrap();
    assert_eq!(f.text, "Dienstag, 29.02.2028");
    assert_eq!(f.hinweis, None);
    // Kurz vor und nach der Frist: Achtung.
    let f = jahresabschluss::frist(&h, 2026, date!(2028 - 02 - 28), false).unwrap();
    assert_eq!(
        (f.unter.as_str(), f.ton.as_str()),
        ("noch 1 Tag", "achtung")
    );
    let f = jahresabschluss::frist(&h, 2026, date!(2028 - 02 - 29), false).unwrap();
    assert_eq!(f.unter, "heute");
    let f = jahresabschluss::frist(&h, 2026, date!(2028 - 03 - 03), false).unwrap();
    assert_eq!(f.unter, "seit 3 Tagen vorbei");
    let f = jahresabschluss::frist(&h, 2026, date!(2028 - 03 - 03), true).unwrap();
    assert_eq!(
        (f.unter.as_str(), f.ton.as_str()),
        ("als abgegeben vermerkt", "gut")
    );
}

// ───────────────────────── Prüfliste aus vorhandenen Daten ─────────────────────────

#[test]
fn beispiel_2026_teils_offen_aus_vorhandenen_daten() {
    let (_o, h) = beispielhaushalt();
    let a = jahresabschluss::ansicht(&h, None, HEUTE).unwrap();
    // Am 30.11.2026 ist die Frist für 2025 vorbei: Es gilt das laufende Jahr.
    assert_eq!(a.jahr, 2026);
    assert_eq!(a.jahre, vec![2026, 2025]);
    assert!(a.laufend.as_deref().unwrap().contains("läuft noch"));
    let kennungen: Vec<&str> = a.gruppen.iter().map(|g| g.kennung.as_str()).collect();
    assert_eq!(
        kennungen,
        ["mappen", "betriebe", "bescheinigungen", "abgabe"]
    );

    // Je Person: Steuermappe aus der Prüfliste der Steuermappe (dieselben Sätze).
    let tom = punkt(&a, "Steuermappe Tom");
    assert_eq!(
        (tom.stand, tom.stand_text.as_str()),
        (Stand::Offen, "1 Angabe fehlt")
    );
    assert!(tom.text.contains("Elektro Beispiel GmbH"));
    let sprung = tom.sprung.as_ref().unwrap();
    assert_eq!(
        (sprung.seite.as_str(), sprung.reiter.as_deref(), sprung.jahr),
        ("steuern", Some("steuermappe"), Some(2026))
    );
    assert!(sprung.person_id.is_some());
    let lena = punkt(&a, "Steuermappe Lena");
    assert!(lena.text.contains("Arbeitskosten fehlen"));
    // „Vielleicht steuerlich?“: die Kita-Beiträge bei Tom.
    let v = punkt(&a, "„Vielleicht steuerlich?“ · Tom");
    assert_eq!(v.stand, Stand::Offen);
    assert!(v.text.contains("Kinderbetreuung"));
    assert_eq!(
        punkt(&a, "„Vielleicht steuerlich?“ · Lena").stand,
        Stand::Erledigt
    );

    // Je Betrieb: Buchungen, Belege, Anlagen, Steuerrücklage.
    assert_eq!(punkt(&a, "Grafikdesign · Buchungen").stand, Stand::Erledigt);
    let belege = punkt(&a, "Fotografie · Belege");
    assert_eq!(belege.stand, Stand::Offen);
    assert!(belege.stand_text.ends_with("Belege fehlen"));
    // Die Anlage ohne Kaufbeleg bleibt offen, auch wenn das Verzeichnis abgehakt ist.
    let anlagen = punkt(&a, "Grafikdesign · Anlagen");
    assert_eq!(
        (anlagen.stand, anlagen.stand_text.as_str()),
        (Stand::Offen, "1 Anlage ohne Beleg")
    );
    let ruecklage = punkt(&a, "Fotografie · Steuerrücklage");
    assert_eq!(ruecklage.stand, Stand::Offen);
    // Dieselbe Kennzahl wie auf der Seite Betriebe – kein neuer Betrag, keine Steuerberechnung.
    let k = ruecklage.kennzahl.as_ref().unwrap();
    assert_eq!(k.titel, "Fehlt in der Rücklage");
    let betriebe = kern::betrieb::ansicht::betriebe(&h, HEUTE, Some(2), Some(2026)).unwrap();
    let dort = serde_json::to_string(&betriebe).unwrap();
    assert!(dort.contains(&format!("\"schluessel\":\"{}\"", k.schluessel)));
    assert!(dort.contains(&k.betrag.text));

    // Bescheinigungen aus Verträgen, Planposten, Konten, KI und Fällen.
    let kfz = punkt(&a, "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel");
    assert_eq!(
        (kfz.stand, kfz.stand_text.as_str()),
        (Stand::Wartet, "erwartet Anfang 2027")
    );
    assert!(
        kfz.text
            .starts_with("Vertrag Kfz-Versicherung · gemeinsam.")
    );
    assert_eq!(kfz.vorlage.as_ref().unwrap().art, "versicherung");
    let kredit = punkt(&a, "Zinsbescheinigung 2026 · Autobank Muster");
    assert_eq!(
        (kredit.stand, kredit.stand_text.as_str()),
        (Stand::Entfaellt, "nicht nötig")
    );
    let lohn = punkt(&a, "Lohnsteuerbescheinigung 2026 · Muster GmbH");
    assert_eq!(lohn.stand, Stand::Wartet);
    assert!(lohn.text.contains("für Tom"));
    assert_eq!(
        punkt(&a, "Jahressteuerbescheinigung 2026").stand,
        Stand::Wartet
    );
    let kita = punkt(
        &a,
        "Jahresbescheinigung über Betreuungskosten · Kita Sonnenschein",
    );
    assert!(kita.von_der_ki);
    assert!(kita.eigene_id.is_some());
    let vorsorge = punkt(&a, "Versicherungen · Vorsorge Beispiel Versicherung a. G.");
    assert_eq!(
        (vorsorge.stand, vorsorge.stand_text.as_str()),
        (Stand::Erledigt, "eingetroffen")
    );
    assert_eq!(
        punkt(&a, "Spenden und Mitgliedsbeiträge · Tierheim").stand,
        Stand::Erledigt
    );
    // Kein Ratenkauf, kein Abo als Bescheinigung.
    assert!(
        !alle(&a)
            .iter()
            .any(|p| p.titel.contains("Elektrohaus") || p.titel.contains("Mobilfunk"))
    );

    // Übergabe und Abgabe am Ende.
    let ueb = punkt(&a, "Übergabe an WISO 2026");
    assert_eq!(ueb.stand, Stand::Offen);
    assert_eq!(
        ueb.sprung.as_ref().unwrap().reiter.as_deref(),
        Some("übergabe-an-wiso")
    );
    let abgabe = punkt(&a, "Steuererklärung 2026 abgegeben");
    assert_eq!(abgabe.stand, Stand::Wartet);
    assert!(
        abgabe.knoepfe.is_empty(),
        "Vor Jahresende lässt sich nichts als abgegeben vermerken"
    );
    assert!(abgabe.text.contains("Montag, 02.08.2027"));
    assert_eq!(a.uebergabe.text, "Übergabe an WISO erstellen");

    // Fortschritt: erledigte unter den zählenden Punkten, abgerundet.
    let zaehlend: Vec<&Punkt> = alle(&a)
        .into_iter()
        .filter(|p| p.stand != Stand::Entfaellt)
        .collect();
    let erledigt = zaehlend
        .iter()
        .filter(|p| p.stand == Stand::Erledigt)
        .count();
    assert_eq!(a.fortschritt.gesamt, zaehlend.len());
    assert_eq!(a.fortschritt.erledigt, erledigt);
    assert_eq!(
        a.fortschritt.prozent as usize,
        erledigt * 100 / zaehlend.len()
    );
    assert_eq!(a.fortschritt.text, format!("{} %", a.fortschritt.prozent));
    assert_eq!(a.fortschritt.schluessel, "jahresabschluss:2026:fortschritt");
    assert!(
        a.fortschritt.prozent > 0 && a.fortschritt.prozent < 50,
        "teils offen"
    );
    // Gruppen-Kurzzeile passt zu den Punkten.
    let g = &a.gruppen[0];
    assert_eq!(g.kurz, format!("{} von 4 erledigt", 4 - g.offen));
}

#[test]
fn keine_berechnete_steuer() {
    let (_o, h) = beispielhaushalt();
    let a = jahresabschluss::ansicht(&h, Some(2026), HEUTE).unwrap();
    assert!(a.keine_steuer.contains("keine Steuer berechnet"));
    // Die einzigen Beträge sind vorhandene Kennzahlen der Steuerrücklage.
    for p in alle(&a) {
        if let Some(k) = &p.kennzahl {
            assert!(k.schluessel.contains("ruecklage"), "{}", k.schluessel);
        }
        let t = format!("{} {} {}", p.titel, p.text, p.stand_text).to_lowercase();
        for wort in [
            "erstattung von",
            "steuerlast",
            "zu erwartende steuer",
            "nachzahlung von",
        ] {
            assert!(!t.contains(wort), "„{wort}“ in {t}");
        }
    }
}

#[test]
fn vorjahr_wird_standard_ab_januar_bis_zur_frist() {
    let (_o, h) = beispielhaushalt();
    // Der Beispielhaushalt erinnert erst ab Februar; hier gilt der Standard Januar.
    einstellungen::zuruecksetzen(&h, jahresabschluss::EINSTELLUNG_ERINNERN).unwrap();
    assert_eq!(
        jahresabschluss::standardjahr(&h, date!(2026 - 12 - 31)).unwrap(),
        2026
    );
    assert_eq!(
        jahresabschluss::standardjahr(&h, date!(2027 - 01 - 01)).unwrap(),
        2026
    );
    assert_eq!(
        jahresabschluss::standardjahr(&h, date!(2027 - 08 - 02)).unwrap(),
        2026
    );
    assert_eq!(
        jahresabschluss::standardjahr(&h, date!(2027 - 08 - 03)).unwrap(),
        2027
    );
    // Nach dem Jahreswechsel: Bescheinigungen „fehlen noch“ statt „erwartet“, Abgabe abhakbar.
    let a = jahresabschluss::ansicht(&h, None, date!(2027 - 02 - 01)).unwrap();
    assert_eq!(a.jahr, 2026);
    assert!(a.laufend.is_none());
    let lohn = punkt(&a, "Lohnsteuerbescheinigung 2026 · Muster GmbH");
    assert_eq!(
        (lohn.stand, lohn.stand_text.as_str()),
        (Stand::Offen, "fehlt noch")
    );
    let abgabe = punkt(&a, "Steuererklärung 2026 abgegeben");
    assert_eq!(
        (abgabe.stand, abgabe.stand_text.as_str()),
        (Stand::Offen, "bis 02.08.2027")
    );
    assert_eq!(abgabe.knoepfe[0].text, "Als abgegeben vermerken");
}

// ───────────────────────── Haken von Hand ─────────────────────────

#[test]
fn haken_setzen_und_zuruecknehmen() {
    let (_o, h) = beispielhaushalt();
    let heute = date!(2027 - 02 - 01);
    let a = jahresabschluss::ansicht(&h, Some(2026), heute).unwrap();
    let lohn = punkt(&a, "Lohnsteuerbescheinigung 2026 · Muster GmbH")
        .schluessel
        .clone();
    let vorher = a.fortschritt.clone();
    jahresabschluss::haken_setzen(&h, 2026, &lohn, "erledigt").unwrap();
    let a = jahresabschluss::ansicht(&h, Some(2026), heute).unwrap();
    let p = punkt(&a, "Lohnsteuerbescheinigung 2026 · Muster GmbH");
    assert_eq!(
        (p.stand, p.stand_text.as_str()),
        (Stand::Erledigt, "liegt vor")
    );
    assert_eq!(p.knoepfe[0].wert, "zuruecknehmen");
    assert_eq!(a.fortschritt.erledigt, vorher.erledigt + 1);
    assert_eq!(a.fortschritt.gesamt, vorher.gesamt);
    // „Nicht nötig“ zählt nicht mehr mit.
    jahresabschluss::haken_setzen(&h, 2026, &lohn, "nicht_noetig").unwrap();
    let a = jahresabschluss::ansicht(&h, Some(2026), heute).unwrap();
    assert_eq!(a.fortschritt.gesamt, vorher.gesamt - 1);
    assert_eq!(a.fortschritt.erledigt, vorher.erledigt);
    jahresabschluss::haken_setzen(&h, 2026, &lohn, "zuruecknehmen").unwrap();
    let a = jahresabschluss::ansicht(&h, Some(2026), heute).unwrap();
    assert_eq!(a.fortschritt, vorher);
    assert!(jahresabschluss::haken_setzen(&h, 2026, &lohn, "vielleicht").is_err());
    assert!(jahresabschluss::haken_setzen(&h, 2026, "", "erledigt").is_err());
}

#[test]
fn versicherung_nicht_noetig_gilt_auch_in_der_steuermappe() {
    let (_o, h) = beispielhaushalt();
    let heute = date!(2027 - 02 - 01);
    let tom = steuermappe::personen(&h).unwrap()[0].id;
    let erwartet = |h: &Haushalt| -> Vec<String> {
        steuermappe::pruefen::pruefliste(h, tom, 2026, heute)
            .unwrap()
            .into_iter()
            .filter(|p| p.art == "bescheinigung")
            .map(|p| p.schluessel)
            .collect()
    };
    let a = jahresabschluss::ansicht(&h, Some(2026), heute).unwrap();
    let hausrat = punkt(&a, "Beitragsbescheinigung 2026 · Versicherung Muster AG")
        .schluessel
        .clone();
    assert!(
        erwartet(&h).contains(&hausrat),
        "dieselbe Erwartung wie in der Steuermappe"
    );
    jahresabschluss::haken_setzen(&h, 2026, &hausrat, "nicht_noetig").unwrap();
    assert!(!erwartet(&h).contains(&hausrat));
    // Umgekehrt: „nicht steuerlich“ in der Steuermappe gilt im Jahresabschluss.
    let a = jahresabschluss::ansicht(&h, Some(2026), heute).unwrap();
    let kfz = punkt(&a, "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel")
        .schluessel
        .clone();
    steuermappe::nicht_steuerlich(&h, &kfz).unwrap();
    let a = jahresabschluss::ansicht(&h, Some(2026), heute).unwrap();
    assert_eq!(
        punkt(&a, "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel").stand,
        Stand::Entfaellt
    );
    // Zurücknehmen erwartet sie wieder – an beiden Stellen.
    jahresabschluss::haken_setzen(&h, 2026, &hausrat, "zuruecknehmen").unwrap();
    assert!(erwartet(&h).contains(&hausrat));
}

#[test]
fn bescheinigung_eingetroffen_wenn_fall_erfasst() {
    let (_o, h) = beispielhaushalt();
    let a = jahresabschluss::ansicht(&h, Some(2026), HEUTE).unwrap();
    let kfz = punkt(&a, "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel");
    let vorlage = kfz.vorlage.clone().unwrap();
    let id = steuermappe::fall_speichern(
        &h,
        &FallEingabe {
            datum: "20.01.2027".into(),
            betrag: "120,00".into(),
            ..vorlage
        },
    )
    .unwrap();
    let a = jahresabschluss::ansicht(&h, Some(2026), HEUTE).unwrap();
    let kfz = punkt(&a, "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel");
    assert_eq!(
        (kfz.stand, kfz.stand_text.as_str()),
        (Stand::Erledigt, "eingetroffen")
    );
    assert_eq!(kfz.sprung.as_ref().unwrap().id, Some(id));
    // Der Fall erscheint nicht noch einmal als eigener Punkt.
    assert_eq!(
        alle(&a)
            .iter()
            .filter(|p| p.titel.contains("Kfz-Versicherung"))
            .count(),
        1
    );
}

#[test]
fn bescheinigung_selbst_aufnehmen_und_entfernen() {
    let (_o, h) = beispielhaushalt();
    let lena = steuermappe::personen(&h).unwrap()[1].id;
    let neu = BescheinigungEingabe {
        jahr: 2026,
        person_id: Some(lena),
        titel: "Bescheinigung der Pflegekasse".into(),
        aussteller: "Pflegekasse Beispiel".into(),
        grund: String::new(),
        quelle: "hand".into(),
    };
    let id = jahresabschluss::bescheinigung_aufnehmen(&h, &neu).unwrap();
    let a = jahresabschluss::ansicht(&h, Some(2026), HEUTE).unwrap();
    let p = punkt(&a, "Bescheinigung der Pflegekasse · Pflegekasse Beispiel");
    assert!(!p.von_der_ki);
    assert_eq!(p.eigene_id, Some(id));
    assert!(p.text.starts_with("selbst ergänzt · für Lena."));
    jahresabschluss::bescheinigung_entfernen(&h, id).unwrap();
    let a = jahresabschluss::ansicht(&h, Some(2026), HEUTE).unwrap();
    assert!(!alle(&a).iter().any(|p| p.titel.contains("Pflegekasse")));
    assert!(jahresabschluss::bescheinigung_entfernen(&h, id).is_err());
    let leer = BescheinigungEingabe {
        titel: "  ".into(),
        ..neu.clone()
    };
    assert!(jahresabschluss::bescheinigung_aufnehmen(&h, &leer).is_err());
    let fremd = BescheinigungEingabe {
        person_id: Some(999),
        ..neu
    };
    assert!(jahresabschluss::bescheinigung_aufnehmen(&h, &fremd).is_err());
}

// ───────────────────────── „Zu erledigen“ ab Januar ─────────────────────────

#[test]
fn erinnerung_ab_januar_bis_zur_frist() {
    let (_o, h) = beispielhaushalt();
    // Der Beispielhaushalt erinnert erst ab Februar; hier gilt der Standard Januar.
    einstellungen::zuruecksetzen(&h, jahresabschluss::EINSTELLUNG_ERINNERN).unwrap();
    // Im laufenden Jahr: keine Erinnerung (auch nicht am 31.12.).
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2026 - 12 - 31)).unwrap();
    assert!(erinnerungen(&h).is_empty());
    // Ab dem 01.01. des Folgejahres: eine Erinnerung, fällig am Tag der Frist.
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2027 - 01 - 01)).unwrap();
    let e = erinnerungen(&h);
    assert_eq!(e.len(), 1);
    assert!(
        e[0].titel.starts_with("Jahresabschluss 2026: "),
        "{}",
        e[0].titel
    );
    assert!(e[0].titel.ends_with("Punkten offen"));
    assert_eq!(e[0].faellig, Some(date!(2027 - 08 - 02)));
    assert!(e[0].text.contains("berechnet keine Steuer"));
    // Mehrfach aufrufen: keine Doppelten. Über „Zu erledigen“ mit Sprung zum Jahresabschluss.
    let z = erfassen::zu_erledigen(&h, date!(2027 - 01 - 04)).unwrap();
    let zeile = z
        .aufgaben
        .iter()
        .filter(|a| a.art == jahresabschluss::ART_ERINNERUNG)
        .collect::<Vec<_>>();
    assert_eq!(zeile.len(), 1);
    assert_eq!(zeile[0].etikett, "Jahresabschluss");
    let s = zeile[0].sprung.as_ref().unwrap();
    assert_eq!(
        (s.seite.as_str(), s.reiter.as_deref(), s.id),
        ("steuern", Some("jahresabschluss"), Some(2026))
    );
    // Als abgegeben vermerkt → erledigt sich von selbst.
    jahresabschluss::haken_setzen(&h, 2026, "abgabe", "erledigt").unwrap();
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2027 - 03 - 01)).unwrap();
    assert!(erinnerungen(&h).is_empty());
    jahresabschluss::haken_setzen(&h, 2026, "abgabe", "zuruecknehmen").unwrap();
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2027 - 08 - 02)).unwrap();
    assert_eq!(
        erinnerungen(&h).len(),
        1,
        "am Tag der Frist noch da (Stichtag inklusive)"
    );
    // Nach der Frist still: Das Programm weiß nicht, ob verlängert wurde.
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2027 - 08 - 03)).unwrap();
    assert!(erinnerungen(&h).is_empty());
}

#[test]
fn erinnerung_ab_eingestelltem_monat() {
    let (_o, h) = beispielhaushalt();
    einstellungen::setzen(&h, jahresabschluss::EINSTELLUNG_ERINNERN, "3").unwrap();
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2027 - 02 - 28)).unwrap();
    assert!(erinnerungen(&h).is_empty());
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2027 - 03 - 01)).unwrap();
    assert_eq!(erinnerungen(&h).len(), 1);
}

#[test]
fn ohne_steuerdaten_keine_erinnerung() {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("leer.hhb"), "geheim-1234", "Leer").unwrap();
    jahresabschluss::aufgaben_aktualisieren(&h, date!(2027 - 01 - 10)).unwrap();
    assert!(erinnerungen(&h).is_empty());
    let a = jahresabschluss::ansicht(&h, None, date!(2027 - 01 - 10)).unwrap();
    assert_eq!(a.jahr, 2026);
    assert!(a.gruppen[1].punkte.is_empty());
}

// ───────────────────────── KI schlägt fehlende Bescheinigungen vor ─────────────────────────

/// Antwortet wie ein lokales Modell: Denk-Text, ein Satz davor, dann JSON – mit Fehlern darin.
struct Attrappe {
    aufrufe: Cell<usize>,
    gesehen: RefCell<String>,
}

fn nr(text: &str, teil: &str) -> usize {
    text.lines()
        .find(|z| z.contains(teil))
        .and_then(|z| z.split('.').next())
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or_else(|| panic!("Quelle „{teil}“ fehlt in: {text}"))
}

impl Anbieter for Attrappe {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        self.aufrufe.set(self.aufrufe.get() + 1);
        *self.gesehen.borrow_mut() = a.text.clone();
        let t = &a.text;
        let inhalt = format!(
            r#"<think>Mal sehen, was fehlt …</think> Gern, hier meine Vorschläge:
{{"vorschlaege": [
  {{"nr": {tagesgeld}, "bescheinigung": "Jahressteuerbescheinigung 2026", "grund": "Zinsen"}},
  {{"nr": "{mobil}", "bescheinigung": "Rechnungen über 120,00 € Telefon", "grund": "Arbeitsmittel"}},
  {{"nr": 99, "bescheinigung": "Riester-Bescheinigung", "grund": "Zulage"}},
  {{"nr": "Nr. {lena}", "bescheinigung": "Bescheinigung über vermögenswirksame Leistungen", "grund": "Für die Arbeitnehmer-Sparzulage."}},
  {{"nr": {kfz}, "bescheinigung": "Nachweis über den Schadenfreiheitsrabatt", "grund": "Für [Person 1]"}},
  {{"bescheinigung": "ohne Nummer"}}
]}}"#,
            tagesgeld = nr(t, "Tagesgeld"),
            mobil = nr(t, "Mobilfunk"),
            lena = nr(t, "Gehalt [Person 2]"),
            kfz = nr(t, "Kfz-Versicherung"),
        );
        Ok(Rohantwort {
            inhalt,
            token_ein: Some(500),
            token_aus: Some(80),
        })
    }
}

fn ki_einschalten(h: &Haushalt) {
    for (schluessel, wert) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", AUSGEDACHT),
    ] {
        ki::einstellung_setzen(h, schluessel, wert).unwrap();
    }
}

#[test]
fn ki_schlaegt_nur_passende_bescheinigungen_vor() {
    let (_o, h) = beispielhaushalt();
    ki_einschalten(&h);
    assert!(
        jahresabschluss::ansicht(&h, Some(2026), HEUTE)
            .unwrap()
            .ki_bereit
    );
    let a = Rc::new(Attrappe {
        aufrufe: Cell::new(0),
        gesehen: RefCell::new(String::new()),
    });
    let e = ki::mit_anbieter(a.clone(), || {
        vorabruf::ausfuehren(
            &Direkt(&h),
            &Still,
            HEUTE,
            "Bescheinigungen vorschlagen",
            |h| jahresabschluss::ki::vorschlagen(h, HEUTE, 2026),
        )
        .unwrap()
    });
    assert_eq!(a.aufrufe.get(), 1);
    // Geschwärzt, ohne Beträge: Namen der Personen sind ersetzt, kein Eurobetrag geht hinaus.
    let gesehen = a.gesehen.borrow().clone();
    assert!(!gesehen.contains('€'), "{gesehen}");
    assert!(gesehen.contains("ERWARTET"));
    // Doppelt (Tagesgeld), Betrag, unbekannte Nummer und ohne Nummer fallen weg.
    let titel: Vec<&str> = e.vorschlaege.iter().map(|v| v.titel.as_str()).collect();
    assert_eq!(
        titel,
        [
            "Bescheinigung über vermögenswirksame Leistungen",
            "Nachweis über den Schadenfreiheitsrabatt"
        ]
    );
    // Der Aussteller kommt aus dem Haushalt, nicht aus der Antwort.
    assert_eq!(e.vorschlaege[0].aussteller, "Beispiel AG");
    assert_eq!(e.vorschlaege[0].person, "für Lena");
    assert_eq!(e.vorschlaege[1].aussteller, "Kfz-Versicherung Beispiel");
    assert_eq!(
        e.vorschlaege[1].grund, "",
        "Platzhalter im Grund wird nicht gezeigt"
    );
    assert!(e.text.contains("2 Bescheinigungen"));
    // Nichts wurde von selbst aufgenommen.
    let vorher = jahresabschluss::ansicht(&h, Some(2026), HEUTE).unwrap();
    assert!(
        !alle(&vorher)
            .iter()
            .any(|p| p.titel.contains("vermögenswirksame"))
    );
    // Aufnehmen erst auf Klick – mit Kennzeichen „KI“.
    let v = &e.vorschlaege[0];
    jahresabschluss::bescheinigung_aufnehmen(
        &h,
        &BescheinigungEingabe {
            jahr: 2026,
            person_id: v.person_id,
            titel: v.titel.clone(),
            aussteller: v.aussteller.clone(),
            grund: v.grund.clone(),
            quelle: "ki".into(),
        },
    )
    .unwrap();
    let nachher = jahresabschluss::ansicht(&h, Some(2026), HEUTE).unwrap();
    assert!(punkt(&nachher, "Bescheinigung über vermögenswirksame Leistungen").von_der_ki);
    // Im Protokoll der KI mit Klartext-Titel.
    let protokoll = ki::ansicht(&h, HEUTE).unwrap().protokoll;
    assert!(
        protokoll
            .iter()
            .any(|z| z.aktion == "Fehlende Bescheinigungen vorschlagen")
    );
}

#[test]
fn ki_aus_oder_unbrauchbar() {
    let (_o, h) = beispielhaushalt();
    let e = jahresabschluss::ki::vorschlagen(&h, HEUTE, 2026).unwrap();
    assert!(e.vorschlaege.is_empty());
    assert!(e.text.starts_with("Die KI ist aus."));
    assert!(
        !jahresabschluss::ansicht(&h, Some(2026), HEUTE)
            .unwrap()
            .ki_bereit
    );

    struct Unsinn;
    impl Anbieter for Unsinn {
        fn fragen(&self, _a: &Anfrage) -> Result<Rohantwort, String> {
            Ok(Rohantwort {
                inhalt: "Ich denke, alles ist vollständig. {\"vorschlaege\": [{\"nr\": 0, \"bescheinigung\": \"Irgendwas\"}]}".into(),
                token_ein: None,
                token_aus: None,
            })
        }
    }
    ki_einschalten(&h);
    let e = ki::mit_anbieter(Rc::new(Unsinn), || {
        vorabruf::ausfuehren(
            &Direkt(&h),
            &Still,
            HEUTE,
            "Bescheinigungen vorschlagen",
            |h| jahresabschluss::ki::vorschlagen(h, HEUTE, 2026),
        )
        .unwrap()
    });
    assert!(e.vorschlaege.is_empty());
    assert_eq!(e.ton, "achtung");
    assert!(e.text.contains("verworfen"));
}
