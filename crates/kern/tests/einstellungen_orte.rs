//! Schritt 5 · U4: Jede Einstellung, deren Ort nicht „Einstellungen › Berechnung“ ist, lässt sich
//! **an ihrem Ort ändern** – nicht nur ansehen.
//!
//! Die Liste unten hält fest, mit welchem Befehl und in welcher Oberflächen-Datei das geschieht.
//! Der Test prüft, dass (1) jede solche Einstellung genau einmal in der Liste steht, (2) der Befehl im
//! Programmfenster angemeldet ist, (3) die Oberflächen-Datei den Befehl bzw. den Schlüssel nennt und
//! (4) der Kern-Aufruf hinter dem Befehl den Wert wirklich ändert. Nur erfundene Werte.

use kern::einstellungen::orte::{self, Ort};
use kern::einstellungen::{self, DEFINITIONEN, seite};
use kern::{Haushalt, ki, nebenkosten, notfall, paperless};
use std::path::PathBuf;

/// (Schlüssel, Befehl, Oberflächen-Datei unter app/src, Merkmal in der Datei, Eingabe oder `None`,
/// wenn die Eingabe nur zur Laufzeit erzeugt werden kann).
type Weg = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
);

const WEGE: &[Weg] = &[
    // Einstellungen › Daten und Sicherung
    (
        "sicherheit.sperren_nach_minuten",
        "einstellung_setzen",
        "seiten/Sicherung.tsx",
        "sicherheit.sperren_nach_minuten",
        Some("30"),
    ),
    (
        "sicherung.ziel",
        "sicherungsziel_waehlen",
        "seiten/Sicherung.tsx",
        "sicherungsziel_waehlen",
        Some("E:\\Sicherung"),
    ),
    (
        "sicherung.automatisch",
        "einstellung_am_ort_eingeben",
        "seiten/Sicherung.tsx",
        "sicherung.automatisch",
        Some("aus"),
    ),
    // Schritt 8 · R: Abschnitt „Updates“
    (
        "update.beim_start",
        "einstellung_am_ort_eingeben",
        "update/Updates.tsx",
        "update.beim_start",
        Some("nein"),
    ),
    (
        "notfall.mit_sicherung",
        "notfall_mit_sicherung_setzen",
        "notfall/Ansichtsfassung.tsx",
        "notfall_mit_sicherung_setzen",
        Some("ja"),
    ),
    // Einstellungen › Haushalt
    (
        "kalender.bundesland",
        "einstellung_eingeben",
        "einstellungen/Haushalt.tsx",
        "einstellung_eingeben",
        Some("Bayern"),
    ),
    // Schritt 10 · A: Haushaltsgröße und „Erklärungen und Hinweise zeigen“ stehen unter Haushalt.
    (
        "vergleich.haushaltsgroesse",
        "einstellung_eingeben",
        "einstellungen/Haushalt.tsx",
        "einstellung_eingeben",
        Some("4"),
    ),
    (
        "hinweise.erklaerungen",
        "einstellung_eingeben",
        "einstellungen/Haushalt.tsx",
        "einstellung_eingeben",
        Some("nie"),
    ),
    // Einstellungen › Kategorien und Regeln
    (
        "kategorien.regelvorschlag_ab",
        "einstellung_setzen",
        "seiten/KategorienUndRegeln.tsx",
        "einstellung_setzen",
        Some("5"),
    ),
    (
        "kategorien.umbuchung_tage",
        "einstellung_setzen",
        "seiten/KategorienUndRegeln.tsx",
        "einstellung_setzen",
        Some("7"),
    ),
    // Schritt 7 · K
    (
        "kategorien.haendlerwissen",
        "einstellung_setzen",
        "seiten/KategorienUndRegeln.tsx",
        "einstellung_setzen",
        Some("nein"),
    ),
    // Schritt 9 · G
    (
        "erstattungen.automatisch",
        "einstellung_setzen",
        "seiten/KategorienUndRegeln.tsx",
        "einstellung_setzen",
        Some("nein"),
    ),
    (
        "erstattungen.frist_tage",
        "einstellung_setzen",
        "seiten/KategorienUndRegeln.tsx",
        "einstellung_setzen",
        Some("60"),
    ),
    // Schritt 10 · I: Analyse im Hintergrund („Aufgefallen“)
    (
        "ki.analyse",
        "ki_einstellung_setzen",
        "ki/Automatik.tsx",
        "'ki.analyse'",
        Some("aus"),
    ),
    (
        "ki.analyse_bei_kosten",
        "ki_einstellung_setzen",
        "ki/Automatik.tsx",
        "'ki.analyse_bei_kosten'",
        Some("ja"),
    ),
    (
        "ki.analyse_mindestens_cent",
        "einstellung_am_ort_eingeben",
        "ki/Automatik.tsx",
        "ki.analyse_mindestens_cent",
        Some("80,00"),
    ),
    (
        "ki.analyse_ausreisser_prozent",
        "einstellung_am_ort_eingeben",
        "ki/Automatik.tsx",
        "ki.analyse_ausreisser_prozent",
        Some("200"),
    ),
    (
        "ki.analyse_trend_monate",
        "einstellung_am_ort_eingeben",
        "ki/Automatik.tsx",
        "ki.analyse_trend_monate",
        Some("4"),
    ),
    (
        "ki.analyse_fristen_tage",
        "einstellung_am_ort_eingeben",
        "ki/Automatik.tsx",
        "ki.analyse_fristen_tage",
        Some("45"),
    ),
    (
        "ki.analyse_puffer_cent",
        "einstellung_am_ort_eingeben",
        "ki/Automatik.tsx",
        "ki.analyse_puffer_cent",
        Some("300,00"),
    ),
    (
        "ki.stapel_gruppen",
        "einstellung_am_ort_eingeben",
        "ki/ZeitraumKategorisieren.tsx",
        "ki.stapel_gruppen",
        Some("10"),
    ),
    (
        "ki.stapel_gruppen_lokal", // Schritt 10 · C
        "einstellung_am_ort_eingeben",
        "ki/ZeitraumKategorisieren.tsx",
        "ki.stapel_gruppen_lokal",
        Some("30"),
    ),
    (
        "ki.neue_kategorien",
        "einstellung_am_ort_eingeben",
        "ki/ZeitraumKategorisieren.tsx",
        "ki.neue_kategorien",
        Some("nein"),
    ),
    // Schritt 8 · E: KI nach dem Einlesen
    (
        "ki.nach_einlesen",
        "ki_einstellung_setzen",
        "ki/NachEinlesen.tsx",
        "ki.nach_einlesen",
        Some("aus"),
    ),
    // KI und Automatik
    (
        "ki.aktiv",
        "ki_einstellung_setzen",
        "ki/Anbindung.tsx",
        "ki.aktiv",
        Some("ja"),
    ),
    (
        "ki.adresse",
        "ki_einstellung_setzen",
        "ki/Anbindung.tsx",
        "ki.adresse",
        Some("https://ki.beispiel.example/v1"),
    ),
    (
        "ki.modell",
        "ki_einstellung_setzen",
        "ki/Anbindung.tsx",
        "ki.modell",
        Some("erfundenes-modell"),
    ),
    (
        "ki.schluessel",
        "ki_einstellung_setzen",
        "ki/Anbindung.tsx",
        "ki.schluessel",
        Some("erfunden"),
    ),
    (
        "ki.zeitlimit_sekunden",
        "einstellung_am_ort_eingeben",
        "ki/Anbindung.tsx",
        "ki.zeitlimit_sekunden",
        Some("90 Sekunden"),
    ),
    (
        "ki.monatsbudget_cent",
        "ki_einstellung_setzen",
        "ki/Anbindung.tsx",
        "ki.monatsbudget",
        Some("12,00 €"),
    ),
    (
        "ki.preis_eingabe_cent_je_million",
        "ki_einstellung_setzen",
        "ki/Anbindung.tsx",
        "ki.preis_eingabe_cent_je_million",
        Some("500"),
    ),
    (
        "ki.preis_ausgabe_cent_je_million",
        "ki_einstellung_setzen",
        "ki/Anbindung.tsx",
        "ki.preis_ausgabe_cent_je_million",
        Some("900"),
    ),
    (
        "ki.voreinstellung",
        "ki_voreinstellung_waehlen",
        "ki/Automatik.tsx",
        "ki_voreinstellung_waehlen",
        Some("vorsichtig"),
    ),
    (
        "ki.schwaerzen_fallback",
        "ki_einstellung_setzen",
        "ki/Automatik.tsx",
        "ki.schwaerzen_fallback",
        Some("nicht_verarbeiten"),
    ),
    (
        "ki.anschrift",
        "ki_einstellung_setzen",
        "ki/SchwaerzenPanel.tsx",
        "ki.anschrift",
        Some("Beispielweg 1"),
    ),
    (
        "ki.schwaerzen_begriffe",
        "ki_einstellung_setzen",
        "ki/SchwaerzenPanel.tsx",
        "ki.schwaerzen_begriffe",
        Some("Tom"),
    ),
    (
        "ki.schritte_tage",
        "ki_einstellung_setzen",
        "ki/Schritte.tsx",
        "ki.schritte_tage",
        Some("30"),
    ),
    // KI und Automatik › Paperless
    (
        "paperless.aktiv",
        "paperless_einstellung_setzen",
        "paperless/PaperlessEinstellungen.tsx",
        "paperless.aktiv",
        Some("ja"),
    ),
    (
        "paperless.adresse",
        "paperless_einstellung_setzen",
        "paperless/PaperlessEinstellungen.tsx",
        "paperless.adresse",
        Some("https://paperless.beispiel.example"),
    ),
    (
        "paperless.token",
        "paperless_einstellung_setzen",
        "paperless/PaperlessEinstellungen.tsx",
        "paperless.token",
        Some("erfunden"),
    ),
    (
        "paperless.abstand_minuten",
        "paperless_einstellung_setzen",
        "paperless/PaperlessEinstellungen.tsx",
        "paperless.abstand_minuten",
        Some("30"),
    ),
    (
        "paperless.melden_nach_tagen",
        "paperless_einstellung_setzen",
        "paperless/PaperlessEinstellungen.tsx",
        "paperless.melden_nach_tagen",
        Some("7"),
    ),
    // KI und Automatik › Ordner
    (
        "ordner.aktiv",
        "ordner_einstellung_setzen",
        "ordner/OrdnerEinstellungen.tsx",
        "ordner.aktiv",
        Some("ja"),
    ),
    (
        "ordner.pfad",
        "ordner_einstellung_setzen",
        "ordner/OrdnerEinstellungen.tsx",
        "ordner.pfad",
        Some("/tmp/erfundener-ordner"),
    ),
    (
        "ordner.abstand_minuten",
        "ordner_einstellung_setzen",
        "ordner/OrdnerEinstellungen.tsx",
        "ordner.abstand_minuten",
        Some("15"),
    ),
    (
        "ordner.unterordner",
        "ordner_einstellung_setzen",
        "ordner/OrdnerEinstellungen.tsx",
        "ordner.unterordner",
        Some("ja"),
    ),
    (
        "ordner.art",
        "ordner_einstellung_setzen",
        "ordner/OrdnerEinstellungen.tsx",
        "ordner.art",
        Some("rechnung"),
    ),
    (
        "ordner.melden_nach_tagen",
        "ordner_einstellung_setzen",
        "ordner/OrdnerEinstellungen.tsx",
        "ordner.melden_nach_tagen",
        Some("7"),
    ),
    // Besitz › Nebenkosten
    (
        "nebenkosten.vergleichswerte",
        "nebenkosten_einstellung_setzen",
        "nebenkosten/Nebenkosten.tsx",
        "nebenkosten.vergleichswerte",
        Some("grundsteuer=20; wasser=30"),
    ),
    (
        "nebenkosten.vergleich_quelle",
        "nebenkosten_einstellung_setzen",
        "nebenkosten/Nebenkosten.tsx",
        "nebenkosten.vergleich_quelle",
        Some("Eigene Übersicht"),
    ),
    (
        "nebenkosten.vergleich_stand",
        "nebenkosten_einstellung_setzen",
        "nebenkosten/Nebenkosten.tsx",
        "nebenkosten.vergleich_stand",
        Some("01.11.2026"),
    ),
    (
        "nebenkosten.abweichung_prozent",
        "nebenkosten_einstellung_setzen",
        "nebenkosten/Nebenkosten.tsx",
        "nebenkosten.abweichung_prozent",
        Some("40"),
    ),
    (
        "nebenkosten.vorlauf_tage",
        "nebenkosten_einstellung_setzen",
        "nebenkosten/Nebenkosten.tsx",
        "nebenkosten.vorlauf_tage",
        Some("20"),
    ),
];

fn wurzel() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn leer() -> (tempfile::TempDir, Haushalt) {
    let dir = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&dir.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    (dir, h)
}

/// Der Kern-Aufruf hinter dem Befehl (die Befehle reichen nur weiter).
fn ausfuehren(h: &Haushalt, schluessel: &str, befehl: &str, eingabe: &str) -> kern::Ergebnis<()> {
    let ort = orte::ort(schluessel);
    match befehl {
        "einstellung_setzen" | "sicherungsziel_waehlen" => {
            einstellungen::setzen(h, schluessel, eingabe)
        }
        "einstellung_eingeben" => seite::eingeben(h, schluessel, eingabe).map(|_| ()),
        "einstellung_am_ort_eingeben" => {
            seite::am_ort_eingeben(h, ort.kennung(), schluessel, eingabe).map(|_| ())
        }
        "notfall_mit_sicherung_setzen" => notfall::mit_sicherung_setzen(h, eingabe == "ja"),
        "ki_einstellung_setzen" => {
            // Das Monatsbudget gibt die Oberfläche in Euro ein („ki.monatsbudget“).
            let als = if schluessel == "ki.monatsbudget_cent" {
                "ki.monatsbudget"
            } else {
                schluessel
            };
            ki::einstellung_setzen(h, als, eingabe)
        }
        "ki_voreinstellung_waehlen" => ki::schwellen::voreinstellung_waehlen(h, eingabe),
        "paperless_einstellung_setzen" => paperless::einstellung_setzen(
            h,
            schluessel,
            eingabe,
            time::macros::datetime!(2026-11-30 12:00 UTC),
        ),
        "nebenkosten_einstellung_setzen" => nebenkosten::einstellung_setzen(h, schluessel, eingabe),
        "ordner_einstellung_setzen" => kern::ordner::einstellung_setzen(
            h,
            schluessel,
            eingabe,
            time::macros::datetime!(2026-11-30 12:00 UTC),
        ),
        andere => panic!("Befehl {andere} ist im Test nicht bekannt"),
    }
}

#[test]
fn jede_einstellung_ausserhalb_von_berechnung_ist_an_ihrem_ort_aenderbar() {
    // (1) Genau die Einstellungen mit eigenem Ort, jede einmal.
    let erwartet: Vec<&str> = DEFINITIONEN
        .iter()
        .filter(|d| !matches!(orte::ort(d.schluessel), Ort::Berechnung(_)))
        .map(|d| d.schluessel)
        .collect();
    for s in &erwartet {
        assert_eq!(
            WEGE.iter().filter(|w| w.0 == *s).count(),
            1,
            "„{s}“ hat einen eigenen Ort, aber keinen (oder mehr als einen) Weg zum Ändern in WEGE"
        );
    }
    for w in WEGE {
        assert!(erwartet.contains(&w.0), "„{}“ steht unter Berechnung", w.0);
    }

    let lib = std::fs::read_to_string(wurzel().join("app/src-tauri/src/lib.rs")).unwrap();
    let (_dir, h) = leer();
    for &(schluessel, befehl, datei, merkmal, eingabe) in WEGE {
        // (2) Befehl angemeldet.
        assert!(
            lib.contains(&format!("::{befehl},")),
            "Befehl {befehl} ist in app/src-tauri/src/lib.rs nicht angemeldet"
        );
        // (3) Die Oberfläche am Ort nennt ihn.
        let text = std::fs::read_to_string(wurzel().join("app/src").join(datei))
            .unwrap_or_else(|_| panic!("app/src/{datei} fehlt"));
        assert!(
            text.contains(merkmal),
            "app/src/{datei} nennt „{merkmal}“ nicht (für {schluessel})"
        );
        // (4) Der Kern-Aufruf ändert den Wert.
        let Some(eingabe) = eingabe else { continue };
        let vorher = einstellungen::lesen(&h, schluessel).unwrap();
        ausfuehren(&h, schluessel, befehl, eingabe)
            .unwrap_or_else(|f| panic!("{schluessel} über {befehl}: {f}"));
        let nachher = einstellungen::lesen(&h, schluessel).unwrap();
        assert_ne!(
            vorher, nachher,
            "{schluessel} über {befehl} hat nichts geändert"
        );
    }
}

#[test]
fn an_ihrem_ort_nur_dort_ohne_geheimnisse_und_mit_den_pruefungen_des_orts() {
    let (_dir, h) = leer();
    // Anzeige wie unter Berechnung.
    let z = seite::am_ort(&h, "ki", "ki.zeitlimit_sekunden").unwrap();
    assert_eq!(z.zeile.wert_text, "60 Sekunden");
    assert_eq!(z.zeile.eingabe.art, "zahl");
    assert_eq!(z.ort, "System › Anbindungen › KI");
    assert!(!z.zeile.geaendert);

    // Eingabe in deutscher Schreibweise, Meldung mit Klartext.
    assert_eq!(
        seite::am_ort_eingeben(&h, "ki", "ki.zeitlimit_sekunden", "90 Sekunden").unwrap(),
        "Gespeichert: KI: höchstens warten – 90 Sekunden."
    );
    assert!(
        seite::am_ort(&h, "ki", "ki.zeitlimit_sekunden")
            .unwrap()
            .zeile
            .geaendert
    );
    // Prüfung des Orts: die KI wartet 5 bis 1800 Sekunden (Schritt 7: lokale Modelle brauchen länger).
    let fehler = seite::am_ort_eingeben(&h, "ki", "ki.zeitlimit_sekunden", "3")
        .unwrap_err()
        .to_string();
    assert!(fehler.contains("5 bis 1800"), "{fehler}");
    assert_eq!(
        einstellungen::lesen(&h, "ki.zeitlimit_sekunden").unwrap(),
        "90"
    );
    // Standard wiederherstellen.
    assert_eq!(
        seite::am_ort_standard(&h, "ki", "ki.zeitlimit_sekunden").unwrap(),
        "KI: höchstens warten: wieder der Standard – 60 Sekunden."
    );
    assert!(
        !seite::am_ort(&h, "ki", "ki.zeitlimit_sekunden")
            .unwrap()
            .zeile
            .geaendert
    );

    // Nur am eigenen Ort.
    assert_eq!(
        seite::am_ort_eingeben(&h, "ki", "sicherung.automatisch", "aus")
            .unwrap_err()
            .to_string(),
        "„Automatisch sichern“ wird unter System › Daten und Sicherung eingestellt."
    );
    assert!(seite::am_ort(&h, "daten-und-sicherung", "rechnen.mindestreserve_cent").is_err());
    // Geheimnisse nie – auch nicht an ihrem Ort, und nie als Wert in der Anzeige.
    let fehler = seite::am_ort_eingeben(&h, "ki", "ki.schluessel", "x")
        .unwrap_err()
        .to_string();
    assert!(fehler.contains("eigenes Feld"), "{fehler}");
    assert!(seite::am_ort(&h, "ki", "ki.schluessel").is_err());

    // Sicherung: Wahl mit Klartext.
    let z = seite::am_ort(&h, "daten-und-sicherung", "sicherung.automatisch").unwrap();
    assert_eq!(z.zeile.eingabe.art, "wahl");
    assert_eq!(z.zeile.wert_text, "täglich, beim ersten Öffnen nach 03:00");
    assert_eq!(
        seite::am_ort_eingeben(&h, "daten-und-sicherung", "sicherung.automatisch", "aus").unwrap(),
        "Gespeichert: Automatisch sichern – aus."
    );
    assert_eq!(
        einstellungen::lesen(&h, "sicherung.automatisch").unwrap(),
        "aus"
    );
    let falsch = seite::am_ort_eingeben(
        &h,
        "daten-und-sicherung",
        "sicherung.automatisch",
        "stündlich",
    )
    .unwrap_err()
    .to_string();
    assert!(
        falsch.starts_with("Automatisch sichern: Bitte eine der Möglichkeiten wählen"),
        "{falsch}"
    );

    // Nebenkosten: 0 bis 1000 Tage (Prüfung des Orts), der Standard gilt wieder als Standard.
    assert!(
        seite::am_ort_eingeben(&h, "nebenkosten", "nebenkosten.vorlauf_tage", "1001")
            .unwrap_err()
            .to_string()
            .contains("0 bis 1000")
    );
    seite::am_ort_eingeben(&h, "nebenkosten", "nebenkosten.vorlauf_tage", "0").unwrap();
    assert_eq!(
        einstellungen::lesen(&h, "nebenkosten.vorlauf_tage").unwrap(),
        "0"
    );
    seite::am_ort_eingeben(&h, "nebenkosten", "nebenkosten.vorlauf_tage", "30 Tage").unwrap();
    let z = seite::am_ort(&h, "nebenkosten", "nebenkosten.vorlauf_tage").unwrap();
    assert!(!z.zeile.geaendert);
    assert_eq!(z.zeile.wert_text, "30 Tage");
}

#[test]
fn notwendige_budgets_mit_namen_und_kaestchen() {
    let (_dir, h) = leer();
    let d = einstellungen::definition("plan.notwendige_budgets").unwrap();
    let z = seite::zeile(&h, d).unwrap();
    assert_eq!(z.eingabe.art, "kategorien");
    assert_eq!(
        z.wert_text,
        "Lebensmittel, Wohnen, Energie, Mobilität, Gesundheit, Kinder"
    );
    assert_eq!(z.standard_text, z.wert_text);
    assert!(
        z.eingabe
            .wahl
            .iter()
            .any(|p| p.wert == "wohnen" && p.text == "Wohnen")
    );
    assert_eq!(
        z.eingabe.wert,
        "lebensmittel,wohnen,energie,mobilitaet,gesundheit,kinder"
    );

    // Andere Reihenfolge derselben Auswahl = Standard.
    seite::eingeben(
        &h,
        "plan.notwendige_budgets",
        "kinder,wohnen,lebensmittel,energie,mobilitaet,gesundheit",
    )
    .unwrap();
    assert!(!seite::zeile(&h, d).unwrap().geaendert);
    // Weniger gewählt: gespeichert als Kennungen (kompatibel), angezeigt mit Namen.
    assert_eq!(
        seite::eingeben(&h, "plan.notwendige_budgets", "wohnen,lebensmittel").unwrap(),
        "Gespeichert: Notwendige Budgets – Wohnen, Lebensmittel."
    );
    assert_eq!(
        einstellungen::lesen(&h, "plan.notwendige_budgets").unwrap(),
        "wohnen,lebensmittel"
    );
    assert!(seite::zeile(&h, d).unwrap().geaendert);
    // Unbekannte Kennung (z. B. aus einer älteren Datei) wird ehrlich gezeigt und lässt sich abwählen.
    einstellungen::setzen(&h, "plan.notwendige_budgets", "wohnen,garten").unwrap();
    let z = seite::zeile(&h, d).unwrap();
    assert_eq!(z.wert_text, "Wohnen, unbekannt: garten");
    assert!(
        z.eingabe
            .wahl
            .iter()
            .any(|p| p.wert == "garten" && p.text == "unbekannt: garten")
    );
    assert!(
        seite::eingeben(&h, "plan.notwendige_budgets", "wohnen,mars")
            .unwrap_err()
            .to_string()
            .contains("„mars“ gibt es nicht")
    );
    seite::eingeben(&h, "plan.notwendige_budgets", "wohnen").unwrap();
    assert_eq!(seite::zeile(&h, d).unwrap().wert_text, "Wohnen");
    // Keine: nur feste Ausgaben.
    seite::eingeben(&h, "plan.notwendige_budgets", "").unwrap();
    assert_eq!(
        seite::zeile(&h, d).unwrap().wert_text,
        "keine – nur feste Ausgaben"
    );
}
