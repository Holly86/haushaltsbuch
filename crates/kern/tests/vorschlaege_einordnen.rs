//! Schritt 7 · V · Vertragsvorschläge einordnen (docs/PLAN-SCHRITT-7.md). Nur erfundene Daten.
//!
//! Ohne KI: Gruppen, Sortierung nach Bedeutung, Ausblenden von „offensichtlich kein Vertrag“,
//! Doppelte über mehrere Konten, Betragsänderung, Ausgewählte anlegen mit Rückgängig.
//! Mit einer KI-Attrappe (unordentliche Antworten wie von lokalen Modellen): Einordnung in Schritten,
//! Nachfrage, „kein Vertrag“, Fortschritt und Abbruch.

mod gemeinsam;

use gemeinsam::{Test, giro, haushalt};
use kern::aufgaben::{self, Aufgabe};
use kern::auszug::{self, Auszug, AuszugUmsatz, HerkunftArt, Herkunftsangabe, KontoHinweis};
use kern::datum::Tag;
use kern::hintergrund::{Direkt, Fortschritt, Stand, Still};
use kern::ki::{self, Anbieter, Anfrage, Rohantwort};
use kern::vertraege;
use kern::vorschlaege::{self, ART_VERTRAG};
use kern::{Cent, Haushalt};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

/// (Tag, Cent, Gegenpartei, Verwendungszweck, Mandat)
type Zeile<'a> = (Tag, i64, &'a str, &'a str, &'a str);

fn einlesen(h: &Haushalt, konto_id: i64, zeilen: &[Zeile]) {
    let text = |s: &str| (!s.is_empty()).then(|| s.to_string());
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
                    mandatsreferenz: text(z.4),
                    gegen_iban: None,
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
}

fn offen(h: &Haushalt, art: &str) -> Vec<Aufgabe> {
    aufgaben::offene(h)
        .unwrap()
        .into_iter()
        .filter(|a| a.art == art)
        .collect()
}

fn monatlich<'a>(
    tage: &[Tag],
    cent: &[i64],
    gegenpartei: &'a str,
    zweck: &'a str,
    mandat: &'a str,
) -> Vec<Zeile<'a>> {
    tage.iter()
        .zip(cent)
        .map(|(t, c)| (*t, *c, gegenpartei, zweck, mandat))
        .collect()
}

/// Ein Haushalt mit allem, was nach dem Einlesen echter Daten gemischt in der Liste stand.
fn gemischt() -> (Test, i64, i64) {
    let t = haushalt();
    let tom = giro(&t.h, "Girokonto Tom", 500_000);
    let lena = giro(&t.h, "Girokonto Lena", 200_000);
    let sep_okt_nov = [
        date!(2026 - 09 - 02),
        date!(2026 - 10 - 02),
        date!(2026 - 11 - 02),
    ];
    let mut z: Vec<Zeile> = Vec::new();
    // Miete mit Erhöhung (1.120 → 1.240 ab Oktober).
    z.extend(monatlich(
        &[
            date!(2026 - 08 - 01),
            date!(2026 - 09 - 01),
            date!(2026 - 10 - 01),
            date!(2026 - 11 - 02),
        ],
        &[-112_000, -112_000, -124_000, -124_000],
        "Wohnungsbau Muster eG",
        "Nutzungsgebuehr Wohnung 12",
        "MIETE-12",
    ));
    z.extend(monatlich(
        &sep_okt_nov,
        &[-9_600, -9_600, -9_600],
        "Stadtwerke Beispielstadt",
        "Abschlag Strom",
        "SW-1",
    ));
    z.extend(monatlich(
        &sep_okt_nov,
        &[-3_999, -3_999, -3_999],
        "Mobilfunk Beispiel GmbH",
        "Rechnung",
        "MF-7",
    ));
    z.extend(monatlich(
        &sep_okt_nov,
        &[-1_399, -1_399, -1_399],
        "Streamingdienst Beispiel",
        "Abo",
        "ST-3",
    ));
    // Eine Versicherung, einmal im Jahr.
    z.push((
        date!(2025 - 11 - 14),
        -28_740,
        "Muster Versicherung AG",
        "Jahresbeitrag Hausrat 2026",
        "VS-9",
    ));
    z.push((
        date!(2026 - 11 - 15),
        -28_740,
        "Muster Versicherung AG",
        "Jahresbeitrag Hausrat 2027",
        "VS-9",
    ));
    // Offensichtlich kein Vertrag: PayPal mit wechselnden Beträgen, Kreditkarte, Baumarkt.
    z.extend(monatlich(
        &[
            date!(2026 - 09 - 05),
            date!(2026 - 10 - 05),
            date!(2026 - 11 - 05),
        ],
        &[-3_120, -2_990, -3_310],
        "PayPal Europe S.a.r.l. et Cie S.C.A",
        "Ihr Einkauf bei Haendler",
        "PP-1",
    ));
    z.extend(monatlich(
        &[
            date!(2026 - 07 - 06),
            date!(2026 - 08 - 06),
            date!(2026 - 09 - 07),
            date!(2026 - 10 - 06),
            date!(2026 - 11 - 06),
        ],
        &[-38_050, -39_510, -37_180, -36_900, -40_218],
        "Kartenbank Muster",
        "Kreditkartenabrechnung",
        "KK-2",
    ));
    z.extend(monatlich(
        &[
            date!(2026 - 09 - 12),
            date!(2026 - 10 - 12),
            date!(2026 - 11 - 12),
        ],
        &[-6_312, -5_840, -6_100],
        "HORNBACH Baumarkt AG",
        "Lastschrift Einkauf",
        "HB-4",
    ));
    // Verein auf beiden Konten: Tom bis Oktober, Lena ab Oktober – ein Vorschlag.
    z.extend(monatlich(
        &sep_okt_nov,
        &[-1_200, -1_200, -1_200],
        "Sportfreunde Beispiel e.V.",
        "Mitgliedsbeitrag",
        "",
    ));
    einlesen(&t.h, tom, &z);
    einlesen(
        &t.h,
        lena,
        &monatlich(
            &[date!(2026 - 10 - 20), date!(2026 - 11 - 20)],
            &[-1_200, -1_200],
            "Sportfreunde Beispiel e.V.",
            "Mitgliedsbeitrag",
            "",
        ),
    );
    vorschlaege::aktualisieren(&t.h).unwrap();
    (t, tom, lena)
}

fn titel_je_gruppe(a: &vorschlaege::VorschlaegeAnsicht) -> Vec<(String, Vec<String>)> {
    a.gruppen
        .iter()
        .map(|g| {
            (
                g.kennung.clone(),
                g.eintraege
                    .iter()
                    .map(|e| e.uebersicht.titel.clone())
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn ohne_ki_gruppiert_sortiert_und_blendet_offensichtliches_aus() {
    let (t, _, _) = gemischt();
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    let gruppen = titel_je_gruppe(&a);
    let erwartet: Vec<(String, Vec<String>)> = vec![
        (
            "wohnen".into(),
            vec!["Miete".into(), "Stadtwerke Beispielstadt".into()],
        ),
        (
            "versicherungen".into(),
            vec!["Muster Versicherung AG".into()],
        ),
        (
            "abos".into(),
            vec![
                "Telefon".into(),
                "Streamingdienst Beispiel".into(),
                "Sportfreunde Beispiel e.V.".into(),
            ],
        ),
    ];
    assert_eq!(gruppen, erwartet);
    assert_eq!(a.gruppen[0].titel, "Wohnen und Energie");

    // Ausgeblendet mit Grund – und nicht in „Zu erledigen“.
    let aus: Vec<(&str, &str)> = a
        .ausgeblendet
        .iter()
        .map(|x| (x.titel.as_str(), x.grund.as_str()))
        .collect();
    assert_eq!(aus.len(), 3, "{aus:#?}");
    assert!(
        aus.iter()
            .any(|(t, g)| t.starts_with("Kartenbank") && g.contains("Kreditkarte"))
    );
    assert!(
        aus.iter()
            .any(|(t, g)| t.starts_with("PayPal") && g.contains("Zahlungsdienst PayPal"))
    );
    assert!(
        aus.iter()
            .any(|(t, g)| t.starts_with("HORNBACH") && g.starts_with("Baumarkt"))
    );
    assert_eq!(a.ausgeblendet_titel, "3 ausgeblendet – wohl keine Verträge");
    let zu_erledigen: Vec<String> = offen(&t.h, ART_VERTRAG)
        .into_iter()
        .map(|x| x.titel)
        .collect();
    assert_eq!(zu_erledigen.len(), 6, "{zu_erledigen:#?}");
    assert!(
        !zu_erledigen
            .iter()
            .any(|x| x.contains("PayPal") || x.contains("HORNBACH") || x.contains("Kartenbank"))
    );

    // Ein Hauptweg, der Rest im Menü.
    let miete = &a.gruppen[0].eintraege[0];
    assert_eq!(miete.hauptweg.text, "Vertrag anlegen …");
    let weitere: Vec<&str> = miete.weitere.iter().map(|x| x.text.as_str()).collect();
    assert_eq!(weitere, ["Nur als Planposten …", "Nein, kein Vertrag"]);
    assert!(miete.sammel);

    // Große Angaben, Sicherheit, Betragsänderung als Text aus dem Kern.
    let u = &miete.uebersicht;
    // Review 3: ohne Vorzeichen, wie die Rate in der Vertragsliste.
    assert_eq!(u.betrag.text, "1.240,00 €");
    assert_eq!(u.rhythmus, "monatlich");
    assert_eq!(u.konto, "Girokonto Tom");
    assert_eq!(u.naechste, "02.12.2026");
    assert_eq!(u.zahlungen, "4 Zahlungen · zuletzt 02.11.2026");
    assert_eq!(u.sicherheit, "Vertrag: sehr wahrscheinlich");
    assert_eq!(u.sicherheit_quelle, "nach festen Regeln");
    assert_eq!(
        u.aenderung.as_deref(),
        Some("Zuletzt 1.240,00 €, vorher 1.120,00 € – Erhöhung ab 10/2026?")
    );
    assert_eq!(u.titel, "Miete");
    assert_eq!(u.anbieter, "Wohnungsbau Muster eG");
    // Die Versicherung: einmal im Jahr.
    let vers = &a.gruppen[1].eintraege[0].uebersicht;
    assert_eq!(vers.rhythmus, "jährlich");
    assert_eq!(vers.naechste, "15.11.2027");
    assert_eq!(vers.anbieter, "");

    // Doppelte: der Verein steht einmal da, mit Satz zu Lenas Konto.
    let verein = &a.gruppen[2].eintraege[2].uebersicht;
    assert_eq!(verein.konto, "Girokonto Lena");
    assert_eq!(
        verein.doppelt.as_deref(),
        Some(
            "Gleiche Gegenpartei auch von Girokonto Tom (3 Zahlungen, zuletzt 12,00 € am 02.11.2026) – als ein Vorschlag zusammengefasst."
        )
    );
    // Ohne KI: Hinweis, dass die KI genauer sortieren kann – aber kein Knopf.
    assert!(!a.ki.bereit);
    assert!(a.ki.knopf.is_none());
    assert!(a.ki.text.starts_with("Nach festen Regeln eingeordnet."));
}

/// Review 3 · Befund 21: Bei nur einer weiteren Antwort zeigt die Liste einen Knopf statt Menü –
/// hier prüfen wir, dass der Kern die Antworten so liefert (Hauptweg + genau eine weitere).
/// Review 3 · Befund 20: Der Satz zur KI nennt keine Anzahl (die steht am Abschnitt).
#[test]
fn review3_satz_zur_ki_ohne_anzahl() {
    let (t, _, _) = gemischt();
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    assert!(
        !a.ki.text.chars().any(|c| c.is_ascii_digit()),
        "{}",
        a.ki.text
    );
}

#[test]
fn doch_anzeigen_holt_einen_ausgeblendeten_zurueck() {
    let (t, _, _) = gemischt();
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    let paypal = a
        .ausgeblendet
        .iter()
        .find(|x| x.titel.starts_with("PayPal"))
        .unwrap();
    let satz = vorschlaege::liste::zeigen(&t.h, &paypal.herkunft).unwrap();
    assert_eq!(
        satz,
        "„PayPal Europe S.a.r.l. et Cie S.C.A“ steht wieder in der Liste."
    );
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    assert_eq!(a.ausgeblendet.len(), 2);
    assert!(
        offen(&t.h, ART_VERTRAG)
            .iter()
            .any(|x| x.titel.contains("PayPal"))
    );
    // „Nein, kein Vertrag“ beantwortet ihn dann wie jeden anderen.
    let id = offen(&t.h, ART_VERTRAG)
        .into_iter()
        .find(|x| x.titel.contains("PayPal"))
        .unwrap()
        .id;
    aufgaben::beantworten(&t.h, id, Some("nein"), kern::datei::Quelle::Hand).unwrap();
    vorschlaege::aktualisieren(&t.h).unwrap();
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    assert!(!a.ausgeblendet.iter().any(|x| x.titel.starts_with("PayPal")));
}

#[test]
fn doppelte_antwort_gilt_fuer_beide_konten() {
    let (t, _, _) = gemischt();
    let verein: Vec<Aufgabe> = offen(&t.h, ART_VERTRAG)
        .into_iter()
        .filter(|x| x.titel.contains("Sportfreunde"))
        .collect();
    assert_eq!(verein.len(), 1, "zusammengefasst: eine Aufgabe");
    aufgaben::beantworten(&t.h, verein[0].id, Some("nein"), kern::datei::Quelle::Hand).unwrap();
    vorschlaege::aktualisieren(&t.h).unwrap();
    assert!(
        !offen(&t.h, ART_VERTRAG)
            .iter()
            .any(|x| x.titel.contains("Sportfreunde"))
    );
}

#[test]
fn ausgewaehlte_anlegen_mit_ratenverlauf_und_rueckgaengig() {
    let (t, _, _) = gemischt();
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    let ids: Vec<i64> = a.gruppen[0]
        .eintraege
        .iter()
        .map(|e| e.aufgabe_id)
        .collect();
    assert_eq!(ids.len(), 2);
    let vorher = offen(&t.h, ART_VERTRAG).len();
    let e = vorschlaege::liste::ausgewaehlte_anlegen(&t.h, &ids, HEUTE).unwrap();
    assert_eq!(e.angelegt.len(), 2, "{:#?}", e.fehler);
    assert!(e.fehler.is_empty());
    assert_eq!(
        e.satz,
        "2 Verträge angelegt („Miete“, „Stadtwerke Beispielstadt“); die Buchungen sind zugeordnet. Bitte bei Gelegenheit Laufzeit und Kündigungsfrist ergänzen."
    );
    assert_eq!(offen(&t.h, ART_VERTRAG).len(), vorher - 2);
    // Die Miete hat den früheren Betrag bis zur Erhöhung und den neuen ab Oktober.
    let miete = vertraege::laden(&t.h, e.angelegt[0].id).unwrap();
    let stufen: Vec<(Tag, i64)> = miete
        .konditionen
        .iter()
        .map(|k| (k.gueltig_ab, k.rate.als_cent()))
        .collect();
    assert_eq!(
        stufen,
        [
            (date!(2026 - 08 - 01), 112_000),
            (date!(2026 - 10 - 01), 124_000)
        ]
    );
    assert_eq!(miete.art, vertraege::Art::Sonstiges);
    // Review 3 · Befund 10: Der Vertrag bleibt in der Gruppe seines Vorschlags.
    assert_eq!(miete.gruppe(), vertraege::gruppe::Gruppe::Wohnen);
    let liste = vertraege::ansicht::uebersicht(&t.h, HEUTE).unwrap();
    let wohnen = liste
        .gruppen
        .iter()
        .find(|g| g.kennung == "wohnen")
        .expect("Gruppe Wohnen und Energie");
    assert_eq!(wohnen.titel, "Wohnen und Energie");
    assert!(wohnen.zeilen.iter().any(|z| z.name == "Miete"));
    assert_eq!(
        vertraege::zahlungen::zahlungen(&t.h, miete.id)
            .unwrap()
            .len(),
        4
    );
    // Strom bleibt bei einer Kondition.
    assert_eq!(
        vertraege::laden(&t.h, e.angelegt[1].id)
            .unwrap()
            .konditionen
            .len(),
        1
    );

    // Rückgängig: Verträge weg, Vorschläge wieder offen, Buchungen bleiben.
    let satz = vorschlaege::liste::anlegen_zuruecknehmen(&t.h, &e.angelegt).unwrap();
    assert_eq!(
        satz,
        "Zurückgenommen: 2 Einträge wieder entfernt; die Vorschläge stehen wieder in der Liste."
    );
    assert!(vertraege::laden(&t.h, e.angelegt[0].id).is_err());
    assert_eq!(offen(&t.h, ART_VERTRAG).len(), vorher);
    // Ein zweites Rückgängig ändert nichts.
    let satz = vorschlaege::liste::anlegen_zuruecknehmen(&t.h, &e.angelegt).unwrap();
    assert!(satz.starts_with("Nichts zurückgenommen"));
}

#[test]
fn dialog_vorlage_hat_uebersicht_und_nimmt_den_ratenverlauf_beim_speichern() {
    let (t, _, _) = gemischt();
    let miete = offen(&t.h, ART_VERTRAG)
        .into_iter()
        .find(|x| x.titel.contains("Wohnungsbau"))
        .unwrap();
    let v = vorschlaege::vorlage(&t.h, miete.id, "vertrag", HEUTE).unwrap();
    let u = v.uebersicht.unwrap();
    assert_eq!(u.titel, "Miete");
    assert_eq!(u.gruppe, "Wohnen und Energie");
    assert!(u.aenderung.unwrap().contains("Erhöhung ab 10/2026?"));
    assert!(!v.ki_moeglich, "ohne KI kein „Mit KI ergänzen“");
    // Review 3 · Befund 30: der frühere Betrag direkt beim Feld; Befund 23: Überschrift der Buchungen.
    assert_eq!(
        v.betrag_vorher.as_deref(),
        Some("Bis 30.09.2026: 1.120,00 € (wird mitgespeichert) – dieser Betrag ab 01.10.2026.")
    );
    assert_eq!(v.buchungen_titel, "Zugehörige Buchungen (4)");
    let e = v.vertrag.unwrap();
    assert_eq!(e.rate, "1.240,00");
    assert_eq!(e.erste_faelligkeit, "01.08.2026");
    // Review 3 · Befund 10: Gruppe aus dem Vorschlag im Formular.
    assert_eq!(e.gruppe, "wohnen");
    let id = vertraege::ansicht::speichern(&t.h, &e, HEUTE).unwrap();
    let umsaetze: Vec<i64> = v.buchungen.iter().map(|b| b.umsatz_id).collect();
    let satz = vorschlaege::angenommen(&t.h, miete.id, "vertrag", id, &umsaetze, HEUTE).unwrap();
    assert_eq!(
        satz,
        "Vertrag „Miete“ angelegt; 4 Buchungen zugeordnet. Rate bis 30.09.2026 1.120,00 €, ab 01.10.2026 1.240,00 €."
    );
}

#[test]
fn name_aus_der_kategorie() {
    let (t, _, _) = gemischt();
    // Strom bekommt die Kategorie „Energie › Strom“: Name „Strom“, Anbieter darunter.
    let k = kern::kategorien::id_von(&t.h, "energie.strom").unwrap();
    let ids: Vec<i64> = (1..=40)
        .filter(|id| {
            kern::kategorien::liste::detail(&t.h, *id)
                .is_ok_and(|d| d.originaltext.starts_with("Stadtwerke"))
        })
        .collect();
    for id in &ids {
        kern::kategorien::kategorie_setzen(&t.h, *id, Some(k), false).unwrap();
    }
    vorschlaege::aktualisieren(&t.h).unwrap();
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    let strom = a.gruppen[0]
        .eintraege
        .iter()
        .find(|e| e.uebersicht.anbieter == "Stadtwerke Beispielstadt")
        .unwrap();
    assert_eq!(strom.uebersicht.titel, "Strom");
}

// ── Mit KI ─────────────────────────────────────────────────────────────────────────────────

const AUSGEDACHT: &str = "ausgedachtes-kennwort-fuer-tests";

/// Antwortet wie ein lokales Modell: Denk-Text, ein Satz, dann JSON – beim ersten Mal ohne einen
/// Eintrag (kommt erst auf die Nachfrage).
#[derive(Default)]
struct Unordentlich {
    gefragt: RefCell<Vec<String>>,
}

impl Anbieter for Unordentlich {
    fn fragen(&self, a: &Anfrage) -> Result<Rohantwort, String> {
        let erstes_mal = self.gefragt.borrow().is_empty();
        self.gefragt.borrow_mut().push(a.text.clone());
        let mut liste = Vec::new();
        for zeile in a.text.lines() {
            let Some((nr, rest)) = zeile.split_once(" | ") else {
                continue;
            };
            let Ok(nr) = nr.trim().parse::<usize>() else {
                continue;
            };
            let eintrag = if rest.contains("Wohnungsbau") {
                serde_json::json!({"vertrag": true, "gruppe": "wohnen", "vertragsart": "sonstiges",
                    "anbieter": "Wohnungsbau Muster eG", "name": "Mietvertrag",
                    "hinweis": "Mietverträge sind meist unbefristet; Mieter kündigen mit drei Monaten Frist.",
                    "sicherheit": "95 %"})
            } else if rest.contains("Mobilfunk") {
                if erstes_mal {
                    continue;
                }
                serde_json::json!({"vertrag": true, "gruppe": "abos", "vertragsart": "abo",
                    "anbieter": "Ganz Andere AG", "name": "Handyvertrag 24",
                    "hinweis": "Kostet meist 39,99 € im Monat.", "sicherheit": 0.8})
            } else if rest.contains("Sportfreunde") {
                serde_json::json!({"vertrag": false, "gruppe": "sonstiges",
                    "grund": "Spende an einen Verein, kein Vertrag", "sicherheit": 70})
            } else {
                serde_json::json!({"vertrag": true, "gruppe": "sonstiges", "sicherheit": 60})
            };
            let mut eintrag = eintrag;
            eintrag["nr"] = serde_json::json!(format!("Nr. {nr}"));
            liste.push(eintrag);
        }
        Ok(Rohantwort {
            inhalt: format!(
                "<think>\nIch prüfe jede Zeile …\n</think>\nGerne, hier die Einordnung:\n```json\n{}\n```\nViel Erfolg!",
                serde_json::json!({ "ergebnisse": liste })
            ),
            token_ein: Some(800),
            token_aus: Some(200),
        })
    }
}

fn ki_ein(t: &Test) {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.modell", "testmodell"),
        ("ki.schluessel", AUSGEDACHT),
    ] {
        ki::einstellung_setzen(&t.h, s, w).unwrap();
    }
}

#[derive(Default)]
struct Mitschrift {
    staende: RefCell<Vec<Stand>>,
    /// Abbrechen, sobald ein Ergebnis eingetragen wurde.
    nach_erstem: bool,
}

impl Fortschritt for Mitschrift {
    fn melden(&self, stand: &Stand) {
        self.staende.borrow_mut().push(stand.clone());
    }
    fn abgebrochen(&self) -> bool {
        self.nach_erstem
            && self
                .staende
                .borrow()
                .iter()
                .any(|s| s.schritt.contains("Ergebnis wird eingetragen"))
    }
}

#[test]
fn ki_ordnet_unordentlich_ein_fragt_nach_und_blendet_kein_vertrag_aus() {
    let (t, _, _) = gemischt();
    ki_ein(&t);
    let vorher = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    assert!(vorher.ki.bereit);
    assert_eq!(vorher.ki.knopf.as_deref(), Some("Mit KI einordnen"));
    let attrappe = Rc::new(Unordentlich::default());
    let mitschrift = Mitschrift::default();
    let e = ki::mit_anbieter(attrappe.clone(), || {
        ki::vorschlag::einordnen(&Direkt(&t.h), &mitschrift, HEUTE, None, false).unwrap()
    });
    // Ein Auftrag mit sechs Vorschlägen, eine Nachfrage zum fehlenden.
    let gefragt = attrappe.gefragt.borrow().clone();
    assert_eq!(gefragt.len(), 2);
    assert_eq!(
        gefragt[1]
            .lines()
            .filter(|z| z.contains(" | GEGENSEITE"))
            .count(),
        1
    );
    assert!(gefragt[1].contains("Mobilfunk"));
    // Keine Beträge gesendet.
    assert!(!gefragt[0].contains("1.240") && !gefragt[0].contains("124000"));
    assert_eq!(e.eingeordnet, 6);
    assert_eq!(e.kein_vertrag, 1);
    assert_eq!(
        e.text,
        "Die KI hat 6 Vorschläge eingeordnet. 1 ist wohl kein Vertrag und steht jetzt unter „Ausgeblendet“. Angelegt wird nur, was Sie bestätigen."
    );
    assert_eq!(e.ton, "gut");
    // Fortschritt: wartende Stände mit Zähler, eine Nachfrage, am Ende fertig.
    let staende = mitschrift.staende.borrow();
    assert!(staende.iter().any(|s| s.wartet_auf_ki
        && s.schritt == "Auftrag 1 von 1 · 6 Vorschläge · Das Modell antwortet …"
        && s.gesamt == 1));
    assert!(
        staende
            .iter()
            .any(|s| s.schritt.contains("Nachfrage zu 1 fehlenden Vorschlag"))
    );
    assert_eq!(staende.last().unwrap().titel, "Vorschläge einordnen");

    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    // Die KI hält den Verein für keinen Vertrag: ausgeblendet mit ihrem Grund.
    assert!(
        a.ausgeblendet
            .iter()
            .any(|x| x.titel.starts_with("Sportfreunde")
                && x.grund == "Laut KI kein Vertrag: Spende an einen Verein, kein Vertrag")
    );
    let miete = &a.gruppen[0].eintraege[0];
    assert_eq!(miete.uebersicht.titel, "Mietvertrag");
    assert_eq!(miete.uebersicht.anbieter, "Wohnungsbau Muster eG");
    assert_eq!(miete.uebersicht.sicherheit_quelle, "von der KI eingeordnet");
    assert!(miete.uebersicht.von_ki);
    assert!(
        miete
            .uebersicht
            .ki_hinweis
            .as_deref()
            .unwrap()
            .ends_with("Mieter kündigen mit drei Monaten Frist.")
    );
    // Erfundener Anbieter, Name mit Zahl und Hinweis mit Betrag fallen weg.
    let handy = a
        .gruppen
        .iter()
        .flat_map(|g| &g.eintraege)
        .find(|e| e.uebersicht.anbieter == "Mobilfunk Beispiel GmbH")
        .expect("Name ohne KI");
    assert_eq!(handy.uebersicht.ki_hinweis, None);
    assert_eq!(a.ki.knopf, None, "alles eingeordnet");
    assert_eq!(
        a.ki.text,
        "Alle Vertragsvorschläge sind von der KI eingeordnet. Angelegt wird nur, was Sie bestätigen."
    );
    // Ausgewählte anlegen nimmt Name und Art der KI.
    let e = vorschlaege::liste::ausgewaehlte_anlegen(&t.h, &[miete.aufgabe_id], HEUTE).unwrap();
    assert_eq!(e.angelegt[0].name, "Mietvertrag");
}

#[test]
fn abbrechen_nach_dem_ersten_auftrag_behaelt_das_eingeordnete() {
    let t = haushalt();
    let k = giro(&t.h, "Girokonto", 900_000);
    let namen: Vec<String> = (1..=10)
        .map(|i| format!("Dienst Nummer {}", "ABCDEFGHIJ".chars().nth(i - 1).unwrap()))
        .collect();
    let mut z = Vec::new();
    for n in &namen {
        z.extend(monatlich(
            &[
                date!(2026 - 09 - 10),
                date!(2026 - 10 - 10),
                date!(2026 - 11 - 10),
            ],
            &[-1_000, -1_000, -1_000],
            n,
            "Abo",
            "",
        ));
    }
    einlesen(&t.h, k, &z);
    vorschlaege::aktualisieren(&t.h).unwrap();
    assert_eq!(offen(&t.h, ART_VERTRAG).len(), 10);
    ki_ein(&t);
    let mitschrift = Mitschrift {
        nach_erstem: true,
        ..Mitschrift::default()
    };
    let attrappe = Rc::new(Unordentlich::default());
    // Erstes Mal fehlt nichts (kein Mobilfunk) – keine Nachfrage.
    let e = ki::mit_anbieter(attrappe.clone(), || {
        ki::vorschlag::einordnen(&Direkt(&t.h), &mitschrift, HEUTE, None, false).unwrap()
    });
    assert_eq!(attrappe.gefragt.borrow().len(), 1);
    assert_eq!(e.eingeordnet, ki::vorschlag::STAPEL);
    assert!(
        e.text
            .contains("Abgebrochen – was bis dahin eingeordnet war, bleibt.")
    );
    assert_eq!(e.ton, "achtung");
    let a = vorschlaege::ansicht(&t.h, "vertrag", HEUTE).unwrap();
    assert_eq!(
        a.ki.text,
        "Zum Teil von der KI eingeordnet (Kennzeichen „von der KI eingeordnet“), die übrigen nach festen Regeln."
    );
    // Ein neuer Lauf fragt nur noch nach dem Rest.
    let e = ki::mit_anbieter(attrappe.clone(), || {
        ki::vorschlag::einordnen(&Direkt(&t.h), &Still, HEUTE, None, false).unwrap()
    });
    assert_eq!(e.eingeordnet, 10 - ki::vorschlag::STAPEL);
}

#[test]
fn ohne_ki_sagt_die_arbeit_das_ehrlich() {
    let (t, _, _) = gemischt();
    let e = ki::vorschlag::einordnen(&Direkt(&t.h), &Still, HEUTE, None, false).unwrap();
    assert_eq!(e.eingeordnet, 0);
    assert!(e.text.starts_with("Die KI ist aus"));
}

/// Review 3 · Befund 22/23: Umbuchungs-Vorschlag ohne Vorzeichen, Buchungen mit Überschrift „je
/// zwei Seiten“, Auswahl „Wie oft“ aus derselben Quelle wie beim Vertrag (ohne „nur einmal“).
#[test]
fn review3_umbuchung_vorlage_aus_einer_quelle() {
    let ordner = tempfile::tempdir().unwrap();
    let h = kern::beispiel::anlegen(&ordner.path().join("b.hhb")).unwrap();
    let a = vorschlaege::ansicht(&h, "vertrag", kern::beispiel::HEUTE).unwrap();
    let umbuchung = a
        .gruppen
        .iter()
        .flat_map(|g| &g.eintraege)
        .find(|e| e.art == "umbuchung")
        .expect("Lenas Sparrate wird vorgeschlagen");
    assert!(!umbuchung.uebersicht.betrag.text.contains('−'));
    let v =
        vorschlaege::vorlage(&h, umbuchung.aufgabe_id, "umbuchung", kern::beispiel::HEUTE).unwrap();
    assert_eq!(
        v.buchungen_titel,
        "Zugehörige Buchungen: 4 (2 Umbuchungen, je zwei Seiten)"
    );
    let wie_oft: Vec<&str> = v.rhythmen.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        wie_oft,
        [
            "jeden Monat",
            "alle 3 Monate",
            "alle 6 Monate",
            "einmal im Jahr"
        ]
    );
    assert_eq!(v.betrag_vorher, None);
}
