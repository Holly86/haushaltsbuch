//! Schritt 10 · B2b: Befehlsleiste – feste Liste, Erkennen ohne KI, Prüfung der KI-Antwort,
//! Vorschau, Ausführen und Rückgängig. Alle Konten, Beträge und Gegenparteien sind erfunden.

mod gemeinsam;

use gemeinsam::{buchen, giro, haushalt};
use kern::befehlsleiste::{
    self as bl, AUSWERTUNG, Aktion, BEFEHLE, BUDGET_SETZEN, ERKLAERUNGEN, FRAGE, GEHE_ZU, NEU,
    REGEL_ANLEGEN, STAND_ABGLEICHEN, Typ, UMBUCHUNG_VORMERKEN, Werte, Ziel,
};
use kern::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use kern::datum::Tag;
use kern::{
    Cent, Haushalt, beispiel, einstellungen, erfassen, hinweise, kategorien, module, rechnen,
};
use serde_json::json;
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);

fn werte(paare: &[(&str, &str)]) -> Werte {
    paare
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn beispielhaushalt() -> (tempfile::TempDir, Haushalt) {
    let tmp = tempfile::tempdir().unwrap();
    let h = beispiel::anlegen(&tmp.path().join("b.hhb")).unwrap();
    (tmp, h)
}

/// Ein Konto, das aus Exporten einer Banking-App gefüllt wird (Abgleich möglich).
fn import_konto(h: &Haushalt, name: &str, saldo: i64) -> i64 {
    buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name,
            bank: "Erfundene Bank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::Import,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 10 - 01),
            anfangssaldo: Cent::new(saldo),
        },
    )
    .unwrap()
}

/// Name der Kategorie einer Buchung, direkt aus der Datei gelesen.
fn kategorie_stand(h: &Haushalt, umsatz: i64) -> Option<String> {
    let c = rusqlite::Connection::open(h.speicherort()).unwrap();
    c.pragma_update(None, "key", "erfunden-123").unwrap();
    c.query_row(
        "SELECT k.name FROM umsatz u LEFT JOIN kategorie k ON k.id = u.kategorie_id WHERE u.id = ?1",
        [umsatz],
        |r| r.get(0),
    )
    .unwrap()
}

// ── Die feste Liste ─────────────────────────────────────────────────────────

#[test]
fn jeder_befehl_hat_ein_ziel_und_jeder_neu_eintrag_kommt_vor() {
    let (_t, h) = beispielhaushalt();
    let liste = bl::liste(&h, beispiel::HEUTE).unwrap();
    assert_eq!(liste.befehle.len(), BEFEHLE.len());

    // Kennungen eindeutig; Name, Beschreibung und Beispiel gefüllt; Parameter-Namen eindeutig.
    let mut kennungen: Vec<&str> = BEFEHLE.iter().map(|b| b.kennung).collect();
    kennungen.sort();
    kennungen.dedup();
    assert_eq!(kennungen.len(), BEFEHLE.len());
    for b in BEFEHLE {
        assert!(!b.name.is_empty() && !b.beschreibung.is_empty() && !b.beispiel.is_empty());
        let mut namen: Vec<&str> = b.parameter.iter().map(|p| p.name).collect();
        namen.sort();
        namen.dedup();
        assert_eq!(namen.len(), b.parameter.len(), "{}", b.kennung);
        for p in b.parameter {
            assert_eq!(
                p.typ == Typ::Wahl,
                !p.wahl.is_empty(),
                "{}.{}",
                b.kennung,
                p.name
            );
        }
    }

    // Jeder Befehl führt irgendwohin: Mit gültigen Angaben ergibt er eine Aktion (öffnen) oder
    // eine Vorschau (ändern) – nie nichts.
    let konten = &liste
        .befehle
        .iter()
        .find(|b| b.kennung == STAND_ABGLEICHEN)
        .unwrap()
        .parameter[0]
        .auswahl;
    let giro = konten
        .iter()
        .find(|k| k.text == "Girokonto Tom")
        .unwrap()
        .wert
        .clone();
    let tagesgeld = konten
        .iter()
        .find(|k| k.text == "Tagesgeld")
        .unwrap()
        .wert
        .clone();
    let gueltig = |kennung: &str| -> Werte {
        match kennung {
            GEHE_ZU => werte(&[("seite", "geld/konten")]),
            NEU => werte(&[("was", "buchung")]),
            STAND_ABGLEICHEN => werte(&[("konto", &giro), ("stand", "100,00")]),
            REGEL_ANLEGEN => werte(&[
                ("gegenpartei", "Beispielmarkt"),
                ("kategorie", "lebensmittel"),
            ]),
            UMBUCHUNG_VORMERKEN => {
                werte(&[("betrag", "200"), ("von", &giro), ("nach", &tagesgeld)])
            }
            AUSWERTUNG => werte(&[("bereich", "lebensmittel")]),
            ERKLAERUNGEN => werte(&[("modus", "nie")]),
            BUDGET_SETZEN => werte(&[("bereich", "lebensmittel"), ("betrag", "500")]),
            FRAGE => werte(&[("text", "Wann ist die Miete fällig?")]),
            andere => {
                panic!("Für den Befehl „{andere}“ fehlt in diesem Test eine gültige Eingabe.")
            }
        }
    };
    for b in BEFEHLE {
        let v = bl::pruefen(&h, beispiel::HEUTE, b.kennung, &gueltig(b.kennung), "liste").unwrap();
        assert!(v.verworfen.is_empty(), "{}: {:?}", b.kennung, v.verworfen);
        assert!(v.fehlt.is_empty(), "{}: {:?}", b.kennung, v.fehlt);
        if b.ziel == Ziel::Aendern {
            assert!(v.aktion.is_none());
            let vs = bl::vorschau(&h, beispiel::HEUTE, b.kennung, &v.parameter).unwrap();
            assert!(!vs.zeilen.is_empty(), "{}: Vorschau ohne Zeilen", b.kennung);
            assert!(
                vs.uebernehmbar || vs.achtung.is_some(),
                "{}: nicht übernehmbar ohne Grund",
                b.kennung
            );
        } else {
            assert!(v.aktion.is_some(), "{}: kein Ziel", b.kennung);
        }
    }

    // Jeder Eintrag aus „+ Neu“ kommt als fertiger Befehl vor – und umgekehrt.
    let neu: Vec<String> = erfassen::neu_ansicht(&h, beispiel::HEUTE)
        .unwrap()
        .eintraege
        .into_iter()
        .map(|e| e.kennung)
        .collect();
    let in_liste: Vec<String> = liste
        .fertig
        .iter()
        .filter(|v| v.befehl == NEU)
        .map(|v| v.parameter["was"].clone())
        .collect();
    assert_eq!(in_liste, neu);
    for v in liste.fertig.iter().filter(|v| v.befehl == NEU) {
        assert!(
            matches!(&v.aktion, Some(Aktion::Neu { kennung }) if kennung == &v.parameter["was"])
        );
        assert!(v.titel.starts_with("Neu: "), "{}", v.titel);
    }
    // Jede Seite hat ihr „Gehe zu …“.
    assert_eq!(
        liste.fertig.iter().filter(|v| v.befehl == GEHE_ZU).count(),
        bl::SEITEN.len()
    );
}

#[test]
fn seitenliste_deckt_die_seitenleiste_ab() {
    // Die Seitenleiste steht in der Oberfläche (app/src/bereiche.ts): Jede Unterseite dort muss
    // sich mit „Gehe zu …“ öffnen lassen, und die Liste hier nennt keine Seite, die es nicht gibt.
    let datei = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/bereiche.ts");
    let quelle = std::fs::read_to_string(datei).unwrap();
    let mut erwartet = Vec::new();
    for stueck in quelle.split("u('").skip(1) {
        let ende = stueck.find(')').unwrap();
        let aufruf = &stueck[..ende];
        // „Titel', 'seite', 'Teil“ → [Titel, ", ", seite, …] nach dem Teilen an Hochkommas.
        let teile: Vec<&str> = aufruf.split('\'').collect();
        let titel = teile[0];
        let Some(seite) = teile.get(2) else { continue };
        let teil = if aufruf.trim_end().ends_with("null") {
            None
        } else {
            Some(teile.get(4).copied().unwrap_or(titel))
        };
        erwartet.push(match teil {
            Some(t) => format!("{seite}/{}", t.to_lowercase().replace(' ', "-")),
            None => seite.to_string(),
        });
    }
    assert!(
        erwartet.len() >= 30,
        "bereiche.ts nicht gelesen: {erwartet:?}"
    );
    let mut vorhanden: Vec<String> = bl::SEITEN.iter().map(|s| s.kennung.to_string()).collect();
    for s in bl::SEITEN {
        // Kennung = Seite und Teil in der Adresse.
        let aus_teilen = match s.teil {
            Some(t) => format!("{}/{t}", s.seite),
            None => s.seite.to_string(),
        };
        assert_eq!(s.kennung, aus_teilen);
    }
    erwartet.sort();
    vorhanden.sort();
    assert_eq!(vorhanden, erwartet);
    // Die Unterseiten der Module heißen in beiden Listen gleich.
    for m in module::MODULE {
        for u in m.unterseiten {
            assert!(bl::SEITEN.iter().any(|s| s.kennung == *u), "{u}");
        }
    }
}

#[test]
fn ausgeblendete_module_fehlen_in_liste_und_vorschlaegen() {
    let (_t, h) = beispielhaushalt();
    module::setzen(&h, "energie", false, beispiel::HEUTE).unwrap();
    let liste = bl::liste(&h, beispiel::HEUTE).unwrap();
    assert!(!liste.fertig.iter().any(|v| v.titel.contains("Energie")));
    assert!(!liste.fertig.iter().any(|v| v.titel.contains("Zählerstand")));
    let v = bl::pruefen(
        &h,
        beispiel::HEUTE,
        GEHE_ZU,
        &werte(&[("seite", "besitz/energie")]),
        "ki",
    )
    .unwrap();
    assert_eq!(v.fehlt, vec!["seite"]);
    assert!(v.verworfen[0].contains("ausgeblendet"), "{:?}", v.verworfen);
    assert!(
        bl::vorschlagen(&h, beispiel::HEUTE, "gehe zu energie")
            .unwrap()
            .is_empty()
    );
    assert!(
        bl::vorschlagen(&h, beispiel::HEUTE, "neuer zählerstand")
            .unwrap()
            .is_empty()
    );
}

// ── Ohne KI ─────────────────────────────────────────────────────────────────

#[test]
fn ohne_ki_erkennt_die_leiste_befehle_an_stichworten() {
    let (_t, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let titel = |text: &str| -> Vec<String> {
        bl::vorschlagen(&h, heute, text)
            .unwrap()
            .into_iter()
            .map(|v| v.titel)
            .collect()
    };
    assert_eq!(titel(""), Vec::<String>::new());
    assert_eq!(
        titel("gehe zu monatsabschluss"),
        ["Gehe zu Geld › Monatsabschluss"]
    );
    assert_eq!(titel("Monatsabschluss"), ["Gehe zu Geld › Monatsabschluss"]);
    assert_eq!(titel("neue buchung"), ["Neu: Buchung"]);
    assert_eq!(
        titel("neu").len(),
        6,
        "alle Einträge aus „+ Neu“ (höchstens sechs Zeilen)"
    );
    assert_eq!(titel("Erklärungen nie"), ["Erklärungen: nie"]);
    assert_eq!(titel("Erklärungen: nur neue"), ["Erklärungen: nur neue"]);

    // Stand abgleichen: Konto, Betrag und Tag aus der Eingabe.
    let v = &bl::vorschlagen(
        &h,
        heute,
        "Stand von Girokonto Tom abgleichen: 1.250,00 € am 28.11.2026",
    )
    .unwrap()[0];
    assert_eq!(v.befehl, STAND_ABGLEICHEN);
    assert_eq!(
        v.titel,
        "Stand von Girokonto Tom abgleichen: 1.250,00 € am 28.11.2026"
    );
    assert!(v.fehlt.is_empty() && v.aktion.is_none());
    // „Giro“ allein ist nicht eindeutig (zwei Girokonten) – das Konto fehlt, geraten wird nicht.
    let v = &bl::vorschlagen(&h, heute, "Stand Girokonto 500 €").unwrap()[0];
    assert_eq!(v.fehlt, vec!["konto"]);
    assert_eq!(v.unter, "Es fehlt noch: Konto");
    assert_eq!(v.parameter["stand"], "500,00");

    // Umbuchung: von und nach.
    let v = &bl::vorschlagen(
        &h,
        heute,
        "Umbuchung vormerken: 200 € von Girokonto Tom nach Tagesgeld am 15.12.2026",
    )
    .unwrap()[0];
    assert_eq!(
        v.titel,
        "Umbuchung vormerken: 200,00 € von Girokonto Tom nach Tagesgeld am 15.12.2026"
    );
    // Regel: Gegenpartei wörtlich, Kategorie hinter dem Pfeil.
    let v = &bl::vorschlagen(
        &h,
        heute,
        "Regel anlegen für Bäckerei Beispiel → Lebensmittel",
    )
    .unwrap()[0];
    assert_eq!(v.parameter["gegenpartei"], "Bäckerei Beispiel");
    assert_eq!(
        v.titel,
        "Regel anlegen für Bäckerei Beispiel → Lebensmittel"
    );
    // Auswertung: öffnet sofort, mit geprüfter Abfrage.
    let v = &bl::vorschlagen(&h, heute, "Auswertung Lebensmittel dieses Jahr je Monat").unwrap()[0];
    assert_eq!(v.titel, "Auswertung: Lebensmittel · dieses Jahr je Monat");
    match v.aktion.as_ref().unwrap() {
        Aktion::Auswertung { abfrage } => {
            assert_eq!(abfrage["gruppe"], "monat");
            assert_eq!(abfrage["zeitraum"], "dieses_jahr");
            assert_eq!(abfrage["kategorien"], json!(["lebensmittel"]));
        }
        andere => panic!("{andere:?}"),
    }
    // Zahlungen bietet die Leiste nie als Befehl an.
    assert!(titel("Überweise 50 € an Lena").is_empty());
    // Ohne KI: `fragen` nimmt den deutlichsten ändernden Befehl – sonst geht es an den Assistenten.
    let a = bl::fragen(&h, heute, "Erklärungen nie").unwrap();
    assert_eq!(a.quelle, "stichworte");
    assert_eq!(a.vorschlag.unwrap().befehl, ERKLAERUNGEN);
    assert!(a.vorschau.unwrap().uebernehmbar);
    let a = bl::fragen(&h, heute, "Wann ist die Kfz-Versicherung fällig?").unwrap();
    assert!(a.vorschlag.is_none() && a.vorschau.is_none());
    let a = bl::fragen(&h, heute, "Überweise 50 € an Lena").unwrap();
    assert!(a.vorschlag.is_none());
    assert!(bl::fragen(&h, heute, "  ").is_err());
}

// ── Prüfung der KI-Antwort ──────────────────────────────────────────────────

#[test]
fn ki_antwort_nur_bekannte_befehle_gueltige_parameter_und_betraege_aus_der_eingabe() {
    let (_t, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let liste = bl::liste(&h, heute).unwrap();
    let konten = &liste
        .befehle
        .iter()
        .find(|b| b.kennung == STAND_ABGLEICHEN)
        .unwrap()
        .parameter[0]
        .auswahl;
    let giro = konten
        .iter()
        .find(|k| k.text == "Girokonto Tom")
        .unwrap()
        .wert
        .clone();
    let gleich = |t: &str| t.to_string();
    let lesen = |text: &str, antwort: serde_json::Value| {
        bl::aus_json(&h, heute, text, &antwort, &gleich).unwrap()
    };

    // Gültig: Betrag als Verweis b1 auf die Eingabe des Menschen.
    let text = "Das Girokonto von Tom steht bei 1.250,00 €";
    let v = lesen(text, json!({"befehl": "stand_abgleichen", "parameter": {"konto": format!("k{giro}"), "stand": "b1"}})).unwrap();
    assert_eq!(v.quelle, "ki");
    assert_eq!(v.titel, "Stand von Girokonto Tom abgleichen: 1.250,00 €");
    assert!(v.verworfen.is_empty() && v.fehlt.is_empty());

    // Erfundener Betrag: verworfen und genannt, der Parameter fehlt dann.
    let v = lesen(text, json!({"befehl": "stand_abgleichen", "parameter": {"konto": format!("k{giro}"), "stand": "1.300,00"}})).unwrap();
    assert_eq!(v.fehlt, vec!["stand"]);
    assert!(
        v.verworfen[0].contains("steht nicht in Ihrer Eingabe"),
        "{:?}",
        v.verworfen
    );
    // Ein Verweis ins Leere (b2) ebenso; derselbe Betrag ausgeschrieben gilt.
    let v = lesen(text, json!({"befehl": "stand_abgleichen", "parameter": {"konto": format!("k{giro}"), "stand": "b2"}})).unwrap();
    assert_eq!(v.fehlt, vec!["stand"]);
    let v = lesen(text, json!({"befehl": "stand_abgleichen", "parameter": {"konto": format!("k{giro}"), "stand": "1250,00"}})).unwrap();
    assert!(v.fehlt.is_empty());
    // Erfundener Tag.
    let v = lesen(text, json!({"befehl": "stand_abgleichen", "parameter": {"konto": format!("k{giro}"), "stand": "b1", "tag": "01.11.2026"}})).unwrap();
    assert!(v.verworfen[0].starts_with("Tag"), "{:?}", v.verworfen);
    assert!(!v.parameter.contains_key("tag"));

    // Unbekannter Befehl, unbekanntes Konto, unbekannte Kategorie, unbekannte Auswahl.
    let weg = lesen(
        text,
        json!({"befehl": "ueberweisen", "parameter": {"betrag": "b1"}}),
    )
    .unwrap_err();
    assert!(weg[0].contains("gibt es nicht"), "{weg:?}");
    assert!(lesen(text, json!({"antwort": "Gern!"})).is_err());
    let v = lesen(
        text,
        json!({"befehl": "stand_abgleichen", "parameter": {"konto": "k999", "stand": "b1"}}),
    )
    .unwrap();
    assert_eq!(v.fehlt, vec!["konto"]);
    let v = lesen("Bäckerei Beispiel immer als Lebensmittel", json!({"befehl": "regel_anlegen", "parameter": {"gegenpartei": "Bäckerei Beispiel", "kategorie": "gibtsnicht"}})).unwrap();
    assert_eq!(v.fehlt, vec!["kategorie"]);
    let v = lesen(
        "keine Hinweise mehr",
        json!({"befehl": "erklaerungen", "parameter": {"modus": "manchmal"}}),
    )
    .unwrap();
    assert_eq!(v.fehlt, vec!["modus"]);
    // Text, der nicht in der Eingabe steht (erfundene Gegenpartei).
    let v = lesen("Ordne das immer Lebensmittel zu", json!({"befehl": "regel_anlegen", "parameter": {"gegenpartei": "Supermarkt Nord", "kategorie": "lebensmittel"}})).unwrap();
    assert_eq!(v.fehlt, vec!["gegenpartei"]);

    // Unordentliche Antwort eines lokalen Modells (Denk-Text, Sätze, Codeblock) wird gelesen.
    let roh = format!(
        "<think>Der Mensch will den Stand eintragen.</think>\nGern, hier ist der Befehl:\n```json\n{{\"befehl\": \"stand_abgleichen\", \"parameter\": {{\"konto\": \"k{giro}\", \"stand\": \"b1\"}}}}\n```"
    );
    let a = bl::antwort_verarbeiten(&h, heute, text, &roh).unwrap();
    assert_eq!(a.quelle, "ki");
    assert_eq!(a.vorschlag.as_ref().unwrap().befehl, STAND_ABGLEICHEN);
    assert!(
        a.vorschau.is_some(),
        "ändernder Befehl mit allen Angaben: Vorschau"
    );
    assert!(
        a.schritte
            .iter()
            .any(|s| s.text.starts_with("Vorschau gerechnet"))
    );
    // „frage“: weiter an den Assistenten. Unbrauchbar: Stichworte.
    let a = bl::antwort_verarbeiten(
        &h,
        heute,
        "Wie teuer war der Urlaub",
        r#"{"befehl": "frage", "parameter": {}}"#,
    )
    .unwrap();
    assert!(a.vorschlag.is_none());
    let a = bl::antwort_verarbeiten(&h, heute, "Erklärungen nie", "Das kann ich leider nicht.")
        .unwrap();
    assert_eq!(a.quelle, "stichworte");
    assert_eq!(a.vorschlag.unwrap().befehl, ERKLAERUNGEN);
}

// ── Vorschau, Ausführen, Rückgängig ─────────────────────────────────────────

#[test]
fn erklaerungen_vorschau_alt_neu_ausfuehren_und_rueckgaengig() {
    let t = haushalt();
    let h = &t.h;
    let w = werte(&[("modus", "nie")]);
    let vs = bl::vorschau(h, HEUTE, ERKLAERUNGEN, &w).unwrap();
    assert_eq!(vs.zeilen[0].alt.as_deref(), Some("nur neue"));
    assert_eq!(vs.zeilen[0].neu, "nie");
    assert!(vs.uebernehmbar);
    // Die Vorschau ändert nichts.
    assert!(!einstellungen::gesetzt(h, hinweise::EINSTELLUNG).unwrap());

    let a = bl::ausfuehren(h, HEUTE, ERKLAERUNGEN, &w).unwrap();
    assert_eq!(a.text, "Erklärungen und Hinweise: nie.");
    assert_eq!(hinweise::modus(h).unwrap(), "nie");
    // Noch einmal dasselbe: nichts zu tun.
    let vs = bl::vorschau(h, HEUTE, ERKLAERUNGEN, &w).unwrap();
    assert!(!vs.uebernehmbar);
    assert!(bl::ausfuehren(h, HEUTE, ERKLAERUNGEN, &w).is_err());

    let satz = bl::zuruecknehmen(h, HEUTE, a.lauf_id).unwrap();
    assert!(satz.starts_with("Zurückgenommen:"), "{satz}");
    assert_eq!(hinweise::modus(h).unwrap(), "neue");
    assert!(
        !einstellungen::gesetzt(h, hinweise::EINSTELLUNG).unwrap(),
        "wieder: Standard"
    );
    // Nur einmal.
    assert!(bl::zuruecknehmen(h, HEUTE, a.lauf_id).is_err());

    // Inzwischen von Hand geändert: Rückgängig überschreibt das nicht.
    let a = bl::ausfuehren(h, HEUTE, ERKLAERUNGEN, &w).unwrap();
    einstellungen::setzen(h, hinweise::EINSTELLUNG, "immer").unwrap();
    let f = bl::zuruecknehmen(h, HEUTE, a.lauf_id).unwrap_err();
    assert!(f.to_string().contains("inzwischen geändert"), "{f}");
    assert_eq!(hinweise::modus(h).unwrap(), "immer");
}

#[test]
fn regel_anlegen_vorschau_zaehlt_ausfuehren_ordnet_zu_rueckgaengig_stellt_her() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Girokonto", 100_000);
    let a1 = buchen(h, g, date!(2026 - 11 - 03), -450, "Nordlicht GmbH", None);
    let a2 = buchen(h, g, date!(2026 - 11 - 10), -520, "Nordlicht GmbH", None);
    let von_hand = buchen(h, g, date!(2026 - 11 - 12), -380, "Nordlicht GmbH", None);
    let freizeit = kategorien::id_von(h, "freizeit").unwrap();
    kategorien::kategorie_setzen(h, von_hand, Some(freizeit), false).unwrap();
    let andere = buchen(
        h,
        g,
        date!(2026 - 11 - 14),
        -2_500,
        "Tankstelle Beispiel",
        None,
    );

    let w = werte(&[
        ("gegenpartei", "Nordlicht GmbH"),
        ("kategorie", "lebensmittel"),
    ]);
    let vs = bl::vorschau(h, HEUTE, REGEL_ANLEGEN, &w).unwrap();
    assert!(vs.uebernehmbar);
    assert_eq!(vs.zeilen[0].alt, None);
    assert_eq!(vs.zeilen[0].neu, "Lebensmittel");
    assert_eq!(
        vs.wirkung[0],
        "2 Buchungen bekommen jetzt die Kategorie Lebensmittel."
    );
    // Der Probelauf der Vorschau ist vollständig zurückgerollt.
    assert!(kern::kategorien::regeln::alle(h).unwrap().is_empty());
    assert_eq!(kategorie_stand(h, a1), None);

    let a = bl::ausfuehren(h, HEUTE, REGEL_ANLEGEN, &w).unwrap();
    assert_eq!(
        a.text,
        "Regel „Nordlicht GmbH“ → Lebensmittel angelegt; 2 Buchungen zugeordnet."
    );
    assert_eq!(kategorie_stand(h, a1).as_deref(), Some("Lebensmittel"));
    assert_eq!(kategorie_stand(h, a2).as_deref(), Some("Lebensmittel"));
    assert_eq!(
        kategorie_stand(h, von_hand).as_deref(),
        Some("Freizeit"),
        "von Hand bleibt"
    );
    assert_eq!(
        kategorie_stand(h, andere).as_deref(),
        Some("Tanken"),
        "andere Gegenpartei bleibt"
    );
    assert_eq!(kern::kategorien::regeln::alle(h).unwrap().len(), 1);

    bl::zuruecknehmen(h, HEUTE, a.lauf_id).unwrap();
    assert!(kern::kategorien::regeln::alle(h).unwrap().is_empty());
    assert_eq!(kategorie_stand(h, a1), None);
    assert_eq!(kategorie_stand(h, a2), None);
    assert_eq!(kategorie_stand(h, von_hand).as_deref(), Some("Freizeit"));
}

#[test]
fn umbuchung_vormerken_ist_nur_ein_planposten_und_laesst_sich_zuruecknehmen() {
    let t = haushalt();
    let h = &t.h;
    let g = giro(h, "Girokonto", 100_000);
    let s = giro(h, "Tagesgeld", 0);
    let w = werte(&[
        ("betrag", "200"),
        ("von", &g.to_string()),
        ("nach", &s.to_string()),
        ("tag", "15.12.2026"),
    ]);
    let vs = bl::vorschau(h, HEUTE, UMBUCHUNG_VORMERKEN, &w).unwrap();
    assert!(vs.uebernehmbar);
    assert_eq!(
        vs.zeilen[0].neu,
        "200,00 € · Girokonto → Tagesgeld · 15.12.2026"
    );
    assert!(vs.wirkung.iter().any(|s| s.contains("überweist nichts")));

    let vorher = (
        rechnen::kontostand(h, g, HEUTE).unwrap().betrag.cent,
        rechnen::kontostand(h, s, HEUTE).unwrap().betrag.cent,
    );
    let a = bl::ausfuehren(h, HEUTE, UMBUCHUNG_VORMERKEN, &w).unwrap();
    assert!(
        a.text.contains("vorgemerkt – überwiesen wird nichts"),
        "{}",
        a.text
    );
    // Keine Buchung, kein Kontostand ändert sich – nur ein einmaliger Planposten.
    let nachher = (
        rechnen::kontostand(h, g, date!(2026 - 12 - 31))
            .unwrap()
            .betrag
            .cent,
        rechnen::kontostand(h, s, date!(2026 - 12 - 31))
            .unwrap()
            .betrag
            .cent,
    );
    assert_eq!(vorher, nachher);
    let posten = kern::plan::alle_posten(h).unwrap();
    assert_eq!(posten.len(), 1);
    assert_eq!(posten[0].angaben.name, "Umbuchung Girokonto → Tagesgeld");
    assert_eq!(posten[0].angaben.rhythmus, kern::plan::Rhythmus::Einmalig);

    bl::zuruecknehmen(h, HEUTE, a.lauf_id).unwrap();
    assert!(kern::plan::alle_posten(h).unwrap().is_empty());

    // Randfälle: heute geht (Stichtag inklusive), gestern nicht; gleiches Konto; Betrag 0.
    let mit = |paare: &[(&str, &str)]| {
        let mut w = w.clone();
        for (k, v) in paare {
            w.insert(k.to_string(), v.to_string());
        }
        bl::vorschau(h, HEUTE, UMBUCHUNG_VORMERKEN, &w).unwrap()
    };
    assert!(mit(&[("tag", "30.11.2026")]).uebernehmbar);
    assert!(!mit(&[("tag", "29.11.2026")]).uebernehmbar);
    assert!(!mit(&[("nach", &g.to_string())]).uebernehmbar);
    assert!(!mit(&[("betrag", "0")]).uebernehmbar);
}

#[test]
fn stand_abgleichen_vorschau_ausfuehren_abweichung_und_rueckgaengig() {
    let t = haushalt();
    let h = &t.h;
    let k = import_konto(h, "Girokonto Tom", 0);
    buchen(h, k, date!(2026 - 11 - 03), 250_000, "Muster GmbH", None);
    buchen(
        h,
        k,
        date!(2026 - 11 - 10),
        -95_000,
        "Hausverwaltung Beispiel",
        None,
    );
    let anfang = |h: &Haushalt| {
        rechnen::kontostand(h, k, date!(2026 - 10 - 01))
            .unwrap()
            .betrag
            .cent
    };

    // Erster Abgleich: Der Anfangsstand wird zurückgerechnet – die Vorschau sagt es, ändert aber nichts.
    let w = werte(&[
        ("konto", &k.to_string()),
        ("stand", "1.655,20"),
        ("tag", "30.11.2026"),
    ]);
    let vs = bl::vorschau(h, HEUTE, STAND_ABGLEICHEN, &w).unwrap();
    assert!(vs.uebernehmbar, "{:?}", vs.achtung);
    assert_eq!(vs.zeilen[0].titel, "Girokonto Tom am 30.11.2026");
    assert_eq!(vs.zeilen[0].alt.as_deref(), Some("gerechnet 1.550,00 €"));
    assert_eq!(vs.zeilen[0].neu, "laut Banking-App 1.655,20 €");
    assert!(vs.wirkung.iter().any(|s| s.contains("laut Banking-App")));
    assert_eq!(anfang(h), 0);
    assert!(kern::konten::abgleich::nachweis(h, k).unwrap().is_none());

    let a = bl::ausfuehren(h, HEUTE, STAND_ABGLEICHEN, &w).unwrap();
    assert_eq!(anfang(h), 10_520, "Anfangsstand zurückgerechnet");
    assert_eq!(
        kern::konten::abgleich::nachweis_bis(h, k).unwrap(),
        Some(date!(2026 - 11 - 30))
    );

    // Ein zweiter, abweichender Stand: Die Leiste führt nicht aus, sie verweist ins Konto.
    let w2 = werte(&[
        ("konto", &k.to_string()),
        ("stand", "1.600,00"),
        ("tag", "29.11.2026"),
    ]);
    let vs = bl::vorschau(h, HEUTE, STAND_ABGLEICHEN, &w2).unwrap();
    assert!(!vs.uebernehmbar);
    assert!(
        vs.achtung.as_deref().unwrap().contains("im Konto"),
        "{:?}",
        vs.achtung
    );
    assert_eq!(vs.sprung.unwrap().text, "Im Konto entscheiden →");
    assert!(bl::ausfuehren(h, HEUTE, STAND_ABGLEICHEN, &w2).is_err());

    // Rückgängig: Abgleich weg, Anfangsstand wie vorher.
    bl::zuruecknehmen(h, HEUTE, a.lauf_id).unwrap();
    assert_eq!(anfang(h), 0);
    assert!(kern::konten::abgleich::nachweis(h, k).unwrap().is_none());

    // Tag in der Zukunft: die Prüfung des Abgleichs greift schon in der Vorschau.
    let w3 = werte(&[
        ("konto", &k.to_string()),
        ("stand", "1.655,20"),
        ("tag", "01.12.2026"),
    ]);
    let vs = bl::vorschau(h, HEUTE, STAND_ABGLEICHEN, &w3).unwrap();
    assert!(!vs.uebernehmbar);
    assert!(vs.achtung.unwrap().contains("Zukunft"));
    // Fehlende Angabe: keine Vorschau.
    assert!(
        bl::vorschau(
            h,
            HEUTE,
            STAND_ABGLEICHEN,
            &werte(&[("konto", &k.to_string())])
        )
        .is_err()
    );
}

/// Das Budget „Lebensmittel“ des Beispielhaushalts, wie es das Monatsblatt zeigt.
fn budget_im_blatt(h: &Haushalt) -> (i64, String, i64) {
    let blatt = kern::plan::blatt::monatsblatt(
        h,
        kern::plan::kalender::Monat::von(beispiel::HEUTE),
        beispiel::HEUTE,
    )
    .unwrap();
    let z = blatt
        .gruppen
        .iter()
        .flat_map(|g| &g.zeilen)
        .find(|z| z.name == "Lebensmittel" && z.balken.is_some())
        .expect("Budget Lebensmittel im Monatsblatt");
    (
        z.plan.cent,
        z.plan.text.clone(),
        blatt.plan_kennzahl.betrag.cent,
    )
}

#[test]
fn budget_setzen_vorschau_alt_neu_mit_wirkung_uebernehmen_und_rueckgaengig() {
    let (_t, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let (alt_cent, _, uebrig_alt) = budget_im_blatt(&h);
    assert_ne!(
        alt_cent, 50_000,
        "der Test braucht ein anderes Budget als 500 €"
    );
    let w = werte(&[("bereich", "lebensmittel"), ("betrag", "500")]);

    // Vorschau: alt → neu, Wirkung aus derselben Rechnung wie an der Budgetlinie; nichts ändert sich.
    let vs = bl::vorschau(&h, heute, BUDGET_SETZEN, &w).unwrap();
    assert!(vs.uebernehmbar, "{:?}", vs.achtung);
    let bv = kern::plan::budget::vorschau(
        &h,
        heute,
        &kern::plan::budget::BudgetZiel {
            posten_id: None,
            kategorie_id: Some(
                kern::kategorien::alle(&h)
                    .unwrap()
                    .into_iter()
                    .find(|k| k.pfad == "Lebensmittel")
                    .unwrap()
                    .id,
            ),
        },
        Some(50_000),
    )
    .unwrap();
    assert_eq!(vs.zeilen[0].titel, bv.titel);
    assert_eq!(
        vs.zeilen[0].alt.as_deref(),
        Some(format!("{} im Monat", bv.bisher.as_ref().unwrap().text).as_str())
    );
    assert_eq!(vs.zeilen[0].neu, "500 € im Monat");
    assert_eq!(
        vs.wirkung, bv.wirkung,
        "eine Wahrheit: dieselben Sätze wie am Regler"
    );
    assert!(vs.wirkung.iter().any(|s| s.starts_with("Übrig laut Plan")));
    assert_eq!(
        budget_im_blatt(&h).0,
        alt_cent,
        "die Vorschau ändert nichts"
    );

    // Übernehmen: Das Monatsblatt zeigt das neue Budget; „Übrig laut Plan“ wie angekündigt.
    let a = bl::ausfuehren(&h, heute, BUDGET_SETZEN, &w).unwrap();
    assert!(
        a.text.starts_with("Budget Lebensmittel: 500 € statt"),
        "{}",
        a.text
    );
    let (neu_cent, _, uebrig_neu) = budget_im_blatt(&h);
    assert_eq!(neu_cent, 50_000);
    assert_eq!(uebrig_neu, bv.uebrig.betrag.cent);
    assert_eq!(uebrig_neu, uebrig_alt - (50_000 - alt_cent));

    // Derselbe Betrag noch einmal: nichts zu übernehmen.
    let vs = bl::vorschau(&h, heute, BUDGET_SETZEN, &w).unwrap();
    assert!(!vs.uebernehmbar);
    assert_eq!(
        vs.achtung.as_deref(),
        Some("Das Budget steht schon auf 500 €.")
    );
    assert!(bl::ausfuehren(&h, heute, BUDGET_SETZEN, &w).is_err());

    // Rückgängig: wieder wie vorher – und nur einmal.
    let satz = bl::zuruecknehmen(&h, heute, a.lauf_id).unwrap();
    assert!(
        satz.starts_with("Zurückgenommen: Budget Lebensmittel steht wieder auf"),
        "{satz}"
    );
    assert_eq!(
        budget_im_blatt(&h),
        (alt_cent, budget_im_blatt(&h).1, uebrig_alt)
    );
    assert!(bl::zuruecknehmen(&h, heute, a.lauf_id).is_err());
}

#[test]
fn budget_rueckgaengig_nach_einer_weiteren_aenderung_laesst_das_budget_stehen() {
    let (_t, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let a = bl::ausfuehren(
        &h,
        heute,
        BUDGET_SETZEN,
        &werte(&[("bereich", "lebensmittel"), ("betrag", "500")]),
    )
    .unwrap();
    // Danach noch einmal geändert (hier über die Leiste; an der Budgetlinie ist es derselbe Weg).
    let b = bl::ausfuehren(
        &h,
        heute,
        BUDGET_SETZEN,
        &werte(&[("bereich", "lebensmittel"), ("betrag", "520")]),
    )
    .unwrap();
    let f = bl::zuruecknehmen(&h, heute, a.lauf_id).unwrap_err();
    assert!(
        f.to_string().contains("inzwischen noch einmal geändert"),
        "{f}"
    );
    assert_eq!(budget_im_blatt(&h).0, 52_000);
    // Der fehlgeschlagene Versuch verbraucht den Rückweg nicht; der jüngere Lauf geht zurück auf 500 €.
    bl::zuruecknehmen(&h, heute, b.lauf_id).unwrap();
    assert_eq!(budget_im_blatt(&h).0, 50_000);
    bl::zuruecknehmen(&h, heute, a.lauf_id).unwrap();
}

#[test]
fn budget_setzen_fuer_einen_bereich_ohne_budget_legt_eines_an_und_nimmt_es_zurueck() {
    let (_t, h) = beispielhaushalt();
    let heute = beispiel::HEUTE;
    let posten_vorher = kern::plan::alle_posten(&h).unwrap().len();
    let w = werte(&[("bereich", "mobilitaet"), ("betrag", "150")]);
    let vs = bl::vorschau(&h, heute, BUDGET_SETZEN, &w).unwrap();
    assert!(vs.uebernehmbar, "{:?}", vs.achtung);
    assert_eq!(vs.zeilen[0].alt, None, "neu: es gibt kein „vorher“");
    assert!(vs.zeilen[0].titel.starts_with("Neues Budget für Mobilität"));
    assert!(
        vs.wirkung[0].contains("noch kein Budget"),
        "{:?}",
        vs.wirkung
    );
    assert_eq!(kern::plan::alle_posten(&h).unwrap().len(), posten_vorher);

    let a = bl::ausfuehren(&h, heute, BUDGET_SETZEN, &w).unwrap();
    assert!(
        a.text
            .starts_with("Budget Mobilität angelegt: 150 € im Monat"),
        "{}",
        a.text
    );
    assert_eq!(
        kern::plan::alle_posten(&h).unwrap().len(),
        posten_vorher + 1
    );
    bl::zuruecknehmen(&h, heute, a.lauf_id).unwrap();
    assert_eq!(kern::plan::alle_posten(&h).unwrap().len(), posten_vorher);

    // Rand: 0 € und unsinnig hohe Beträge führt die Leiste nicht aus.
    for betrag in ["0", "200000"] {
        let w = werte(&[("bereich", "mobilitaet"), ("betrag", betrag)]);
        match bl::vorschau(&h, heute, BUDGET_SETZEN, &w) {
            Ok(vs) => assert!(!vs.uebernehmbar, "{betrag}"),
            Err(_) => {}
        }
        assert!(
            bl::ausfuehren(&h, heute, BUDGET_SETZEN, &w).is_err(),
            "{betrag}"
        );
    }
}

#[test]
fn befehle_die_nichts_aendern_haben_keine_vorschau_und_nur_lesen_aendert_nichts() {
    let (_t, h) = beispielhaushalt();
    assert!(bl::vorschau(&h, beispiel::HEUTE, GEHE_ZU, &werte(&[("seite", "start")])).is_err());
    assert!(bl::ausfuehren(&h, beispiel::HEUTE, GEHE_ZU, &werte(&[("seite", "start")])).is_err());
    assert!(bl::vorschau(&h, beispiel::HEUTE, "gibtsnicht", &Werte::new()).is_err());
}
