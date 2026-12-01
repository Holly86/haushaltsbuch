//! T1 · Einstellungen: Anzeige und Prüfung je Art, Ort jeder Einstellung, Reiter Berechnung
//! und Haushalt (Name, Personen, Bundesland). Daten: Beispielhaushalt „Tom und Lena“.

use kern::einstellungen::orte::{self, Gruppe, Ort};
use kern::einstellungen::{self, Art, DEFINITIONEN, haushalt, seite, wert};
use kern::{Haushalt, beispiel};

fn beispiel() -> (tempfile::TempDir, Haushalt) {
    let dir = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&dir.path().join("b.hhb")).unwrap();
    (dir, h)
}

fn leer() -> (tempfile::TempDir, Haushalt) {
    let dir = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&dir.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    (dir, h)
}

#[test]
fn jeder_standard_passt_zu_seiner_art_und_hat_klartext() {
    for d in DEFINITIONEN {
        let gespeichert = wert::gespeichert_pruefen(d, d.standard)
            .unwrap_or_else(|f| panic!("Standard von {} passt nicht: {f}", d.schluessel));
        assert_eq!(gespeichert.trim(), d.standard.trim(), "{}", d.schluessel);
        let text = wert::anzeigen(d, d.standard);
        assert!(!text.contains("nicht lesbar"), "{}: {text}", d.schluessel);
        assert!(
            !d.hinweis.is_empty(),
            "{} braucht eine Erklärung",
            d.schluessel
        );
        // Was angezeigt wird, lässt sich wieder eingeben (außer Geheimnissen).
        if !d.geheim && !matches!(d.art, Art::Text | Art::Mehrzeilig) {
            let feld = wert::eingabe_wert(d, d.standard);
            assert_eq!(
                wert::eingabe_lesen(d, &feld).unwrap(),
                gespeichert,
                "{}",
                d.schluessel
            );
        }
    }
}

#[test]
fn auswahl_einstellungen_haben_klartext() {
    let art = |s: &str| einstellungen::definition(s).unwrap().art;
    for s in [
        "sicherung.automatisch",
        "kalender.bundesland",
        "ki.voreinstellung",
        "ki.schwaerzen_fallback",
    ] {
        assert!(matches!(art(s), Art::Wahl(_)), "{s} ist eine Wahl");
    }
    let Art::Wahl(laender) = art("kalender.bundesland") else {
        unreachable!()
    };
    assert_eq!(laender.len(), 16);
    let d = einstellungen::definition("kalender.bundesland").unwrap();
    assert_eq!(wert::anzeigen(d, "NI"), "Niedersachsen");
    assert_eq!(wert::anzeigen(d, "BW"), "Baden-Württemberg");
    let d = einstellungen::definition("sicherung.automatisch").unwrap();
    assert_eq!(wert::anzeigen(d, "aus"), "aus");
    assert_eq!(
        wert::anzeigen(d, "taeglich"),
        "täglich, beim ersten Öffnen nach 03:00"
    );
}

#[test]
fn setzen_prueft_nach_art_und_bestehende_aufrufer_bleiben_gueltig() {
    let (_d, h) = leer();
    // Werte, wie sie andere Bereiche schreiben (KI, Paperless, Bankabruf, Sicherung, Tests).
    for (s, w) in [
        ("rechnen.mindestreserve_cent", "50000"),
        ("plan.untergrenze_je_konto_cent", "0"),
        ("kalender.bundesland", "BY"),
        ("ki.voreinstellung", "mutig"),
        ("ki.schwaerzen_fallback", "nicht_verarbeiten"),
        ("ki.aktiv", "ja"),
        ("paperless.melden_nach_tagen", "3"),
        ("sicherung.automatisch", "aus"),
        ("sicherung.ziel", "/irgendwo/sicherung"),
        ("fints.ueberlappung_tage", "0"),
        ("energie.abweichung_prozent", "90"),
        ("nebenkosten.abweichung_prozent", "150"),
        ("aufgaben.auszug_fehlt_nach_tagen", "28"),
        ("steuermappe.erinnern_ab_monat", "3"),
        (
            "psd2.schluessel",
            "-----BEGIN ERFUNDEN-----\nAAAA\n-----END ERFUNDEN-----",
        ),
    ] {
        einstellungen::setzen(&h, s, w).unwrap_or_else(|f| panic!("{s} = {w}: {f}"));
        assert_eq!(einstellungen::lesen(&h, s).unwrap(), w, "{s}");
    }
    for (s, w) in [
        ("rechnen.mindestreserve_cent", "500,00"),
        ("rechnen.mindestreserve_cent", "-1"),
        ("rechnen.gehaelter_prozent", "101"),
        ("ki.aktiv", "vielleicht"),
        ("kalender.bundesland", "XX"),
        ("waechter.doppelt_tage", "-2"),
        ("steuermappe.erinnern_ab_monat", "13"),
    ] {
        let fehler = einstellungen::setzen(&h, s, w).unwrap_err().to_string();
        assert!(
            fehler.contains("ist hier nicht möglich"),
            "{s} = {w}: {fehler}"
        );
    }
}

#[test]
fn jede_einstellung_hat_genau_einen_ort() {
    let ansicht = {
        let (_d, h) = leer();
        seite::berechnung(&h).unwrap()
    };
    let mut gezaehlt = std::collections::HashMap::new();
    for g in &ansicht.gruppen {
        for e in &g.eintraege {
            *gezaehlt.entry(e.schluessel.clone()).or_insert(0) += 1;
        }
    }
    for d in DEFINITIONEN {
        let (_, ort) = orte::eintrag(d.schluessel)
            .unwrap_or_else(|| panic!("{} hat keinen Ort in einstellungen/orte.rs", d.schluessel));
        let auf_berechnung = gezaehlt.get(d.schluessel).copied().unwrap_or(0);
        match ort {
            Ort::Berechnung(_) => assert_eq!(auf_berechnung, 1, "{}", d.schluessel),
            _ => assert_eq!(auf_berechnung, 0, "{} steht woanders", d.schluessel),
        }
    }
    // Geheimnisse stehen nie auf der Seite Berechnung.
    for d in DEFINITIONEN.iter().filter(|d| d.geheim) {
        assert!(
            !orte::ort(d.schluessel).auf_einstellungsseite(),
            "{}",
            d.schluessel
        );
    }
    // Gruppen in fester Reihenfolge, ohne „Weitere“.
    let titel: Vec<&str> = ansicht.gruppen.iter().map(|g| g.titel.as_str()).collect();
    assert_eq!(
        titel,
        [
            "Plan und Vorschau",
            "Monatsabschluss",
            "Verträge und Wächter",
            "Besitz und Energie",
            "Steuern und Betriebe",
            "Bankabruf",
            "Eingang und Kontoauszüge",
        ]
    );
    assert!(!titel.contains(&Gruppe::Weitere.titel()));
    let anderswo: Vec<&str> = ansicht.anderswo.iter().map(|o| o.titel.as_str()).collect();
    assert_eq!(
        anderswo,
        [
            "System › Haushalt",
            "System › Kategorien und Regeln",
            "System › Konten und Banken › Bankzugang im Konto",
            "System › Daten und Sicherung",
            "System › KI und Automatik",
            "System › Anbindungen › KI",
            "System › Anbindungen › Paperless",
            "System › Anbindungen › Ordner",
            "System › Anbindungen › Bank",
            "Besitz › Nebenkosten",
        ]
    );
}

#[test]
fn orte_passen_zu_den_seiten_mit_eigener_eingabe() {
    // Kategorien und Regeln zeigt seine Automatik-Einstellungen selbst.
    let (_d, h) = beispiel();
    let kategorien = kern::kategorien::verwaltung::ansicht(&h).unwrap();
    assert!(!kategorien.einstellungen.is_empty());
    for e in &kategorien.einstellungen {
        assert_eq!(
            orte::ort(&e.schluessel),
            Ort::KategorienUndRegeln,
            "{}",
            e.schluessel
        );
    }
    // Nebenkosten (Besitz › Nebenkosten) nimmt nur seine eigenen Einstellungen an.
    for d in DEFINITIONEN {
        let dort = kern::nebenkosten::einstellung_setzen(&h, d.schluessel, d.standard).is_ok();
        assert_eq!(
            dort,
            orte::ort(d.schluessel) == Ort::Nebenkosten,
            "{}",
            d.schluessel
        );
    }
}

#[test]
fn berechnung_im_beispiel_klartext_und_geaendert() {
    let (_d, h) = beispiel();
    let a = seite::berechnung(&h).unwrap();
    let alle: Vec<_> = a.gruppen.iter().flat_map(|g| &g.eintraege).collect();
    let finde = |s: &str| alle.iter().find(|e| e.schluessel == s).unwrap();

    let reserve = finde("rechnen.mindestreserve_cent");
    assert_eq!(reserve.wert_text, "1.000,00 €");
    assert_eq!(reserve.eingabe.art, "betrag");
    assert_eq!(reserve.eingabe.einheit, "€");
    assert_eq!(reserve.eingabe.wert, "1.000,00");
    assert!(!reserve.geaendert);

    let auszug = finde("aufgaben.auszug_fehlt_nach_tagen");
    assert_eq!(auszug.wert_text, "28 Tage");
    assert_eq!(auszug.standard_text, "35 Tage");
    assert!(auszug.geaendert);

    let tan = finde("fints.tan_warten_minuten");
    assert_eq!(tan.wert_text, "10 Minuten");
    assert!(tan.geaendert);

    assert_eq!(finde("rechnen.gehaelter_prozent").wert_text, "90 %");
    assert_eq!(finde("steuermappe.erinnern_ab_monat").wert_text, "Januar");
    // Hinweise sprechen von Euro, nicht von Cent.
    assert!(
        !finde("steuermappe.spende_kontoauszug_bis_cent")
            .hinweis
            .contains("Cent")
    );
    let steuern = a.gruppen.iter().find(|g| g.kennung == "steuern").unwrap();
    assert_eq!(steuern.geaendert_text, "");
    let bank = a.gruppen.iter().find(|g| g.kennung == "bankabruf").unwrap();
    assert_eq!(bank.geaendert_text, "1 von 4 geändert");
}

#[test]
fn eingeben_prueft_im_kern_mit_verstaendlichen_saetzen() {
    let (_d, h) = beispiel();
    assert_eq!(
        seite::eingeben(&h, "plan.knapp_unter_cent", "750").unwrap(),
        "Gespeichert: Anschaffung gilt als knapp unter – 750,00 €."
    );
    assert_eq!(
        einstellungen::lesen(&h, "plan.knapp_unter_cent").unwrap(),
        "75000"
    );
    assert_eq!(
        seite::eingeben(&h, "plan.knapp_unter_cent", "sieben")
            .unwrap_err()
            .to_string(),
        "Anschaffung gilt als knapp unter: „sieben“ ist kein Betrag. Bitte z. B. 500,00 eingeben."
    );
    assert_eq!(
        seite::eingeben(&h, "rechnen.gehaelter_prozent", "120")
            .unwrap_err()
            .to_string(),
        "Erwartete Gehälter zählen mit: Bitte eine ganze Zahl von 0 bis 100 eingeben."
    );
    assert_eq!(
        seite::eingeben(&h, "waechter.doppelt_tage", "-1")
            .unwrap_err()
            .to_string(),
        "Doppelte Abbuchung: Abstand bis: Bitte keine negative Zahl eingeben."
    );
    // Wert unverändert nach Fehlern.
    assert_eq!(
        einstellungen::lesen(&h, "waechter.doppelt_tage").unwrap(),
        "5"
    );
    // Standard wiederherstellen nennt den Standard im Klartext.
    assert_eq!(
        seite::standard_wiederherstellen(&h, "aufgaben.auszug_fehlt_nach_tagen").unwrap(),
        "Kontoauszug fehlt nach: wieder der Standard – 35 Tage."
    );
    // Was woanders steht, wird hier nicht eingegeben.
    assert!(seite::eingeben(&h, "paperless.adresse", "http://x").is_err());
    assert!(seite::eingeben(&h, "fints.produktnummer", "ERFUNDEN").is_err());
    assert!(seite::standard_wiederherstellen(&h, "ki.schluessel").is_err());
}

#[test]
fn geheimnisse_kommen_nie_zurueck() {
    let (_d, h) = beispiel();
    einstellungen::setzen(&h, "fints.produktnummer", "ERFUNDEN-GEHEIM-1").unwrap();
    let d = einstellungen::definition("fints.produktnummer").unwrap();
    assert_eq!(wert::anzeigen(d, "ERFUNDEN-GEHEIM-1"), "eingetragen");
    let json = serde_json::to_string(&seite::berechnung(&h).unwrap()).unwrap()
        + &serde_json::to_string(&haushalt::ansicht(&h).unwrap()).unwrap();
    assert!(!json.contains("ERFUNDEN-GEHEIM-1"));
}

#[test]
fn nur_zum_ansehen_aendert_nichts() {
    let dir = tempfile::tempdir().unwrap();
    let pfad = dir.path().join("t.hhb");
    drop(Haushalt::anlegen(&pfad, "erfunden-123", "Test").unwrap());
    let h = Haushalt::oeffnen(&pfad, "erfunden-123", true).unwrap();
    assert!(seite::berechnung(&h).unwrap().nur_lesen);
    assert!(seite::eingeben(&h, "plan.knapp_unter_cent", "1").is_err());
    assert!(haushalt::name_setzen(&h, "Neu").is_err());
    assert!(haushalt::person_anlegen(&h, "Mia").is_err());
}

#[test]
fn haushalt_name_und_bundesland() {
    let (_d, h) = beispiel();
    let a = haushalt::ansicht(&h).unwrap();
    assert_eq!(a.bundesland.wert_text, "Niedersachsen");
    assert_eq!(a.bundesland.eingabe.art, "wahl");
    assert_eq!(a.bundesland.eingabe.wahl.len(), 16);
    assert_eq!(a.bundesland.eingabe.wahl[0].text, "Baden-Württemberg");

    assert_eq!(
        haushalt::name_setzen(&h, "  Tom   und Lena ").unwrap(),
        "Der Haushalt heißt jetzt „Tom und Lena“."
    );
    assert_eq!(h.name().unwrap(), "Tom und Lena");
    assert!(haushalt::name_setzen(&h, "   ").is_err());

    seite::eingeben(&h, "kalender.bundesland", "Bayern").unwrap();
    assert_eq!(
        einstellungen::lesen(&h, "kalender.bundesland").unwrap(),
        "BY"
    );
    let a = haushalt::ansicht(&h).unwrap();
    assert_eq!(a.bundesland.wert_text, "Bayern");
    assert!(a.bundesland.geaendert);
}

#[test]
fn personen_anlegen_umbenennen_entfernen_nur_ohne_bezuege() {
    let (_d, h) = beispiel();
    let a = haushalt::ansicht(&h).unwrap();
    let namen: Vec<&str> = a.personen.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(namen, ["Tom", "Lena"]);
    let lena = a.personen.iter().find(|p| p.name == "Lena").unwrap();
    assert!(!lena.entfernbar);
    assert!(lena.bezuege_text.contains("Konto"), "{}", lena.bezuege_text);
    assert!(
        lena.bezuege_text.contains("1 Betrieb"),
        "{}",
        lena.bezuege_text
    );

    // Entfernen mit Bezügen: ein Satz, warum nicht.
    let fehler = haushalt::person_entfernen(&h, lena.id)
        .unwrap_err()
        .to_string();
    assert!(
        fehler.starts_with("Lena lässt sich nicht entfernen, weil noch etwas zugeordnet ist: "),
        "{fehler}"
    );
    assert!(fehler.contains("Bitte das zuerst einer anderen Person zuordnen oder entfernen."));

    // Anlegen, doppelt, „gemeinsam“.
    let mia = haushalt::person_anlegen(&h, " Mia ").unwrap();
    assert!(haushalt::person_anlegen(&h, "mia").is_err());
    assert!(haushalt::person_anlegen(&h, "Gemeinsam").is_err());
    assert!(haushalt::person_anlegen(&h, "").is_err());
    let a = haushalt::ansicht(&h).unwrap();
    let neu = a.personen.iter().find(|p| p.id == mia).unwrap();
    assert_eq!(neu.name, "Mia");
    assert!(neu.entfernbar);
    assert_eq!(neu.bezuege_text, "noch nichts zugeordnet");

    // Umbenennen: Konten ziehen mit (sie merken sich den Besitzer mit Namen).
    assert_eq!(
        haushalt::person_umbenennen(&h, lena.id, "Lena M.").unwrap(),
        "„Lena“ heißt jetzt „Lena M.“."
    );
    assert!(haushalt::person_umbenennen(&h, lena.id, "Tom").is_err());
    let a = haushalt::ansicht(&h).unwrap();
    let umbenannt = a.personen.iter().find(|p| p.id == lena.id).unwrap();
    assert_eq!(umbenannt.bezuege_text, lena.bezuege_text);

    // Entfernen ohne Bezüge.
    assert_eq!(
        haushalt::person_entfernen(&h, mia).unwrap(),
        "Mia wurde entfernt."
    );
    assert_eq!(haushalt::ansicht(&h).unwrap().personen.len(), 2);
    assert!(haushalt::person_entfernen(&h, mia).is_err());
}
