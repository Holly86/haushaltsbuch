//! Schritt 10 · B2b: die Befehlsleiste (Strg K und „/“) – Suche, feste Befehle und Fragen an einer
//! Stelle.
//!
//! **Die Liste der Befehle ist fest** ([`BEFEHLE`]): Name, Beschreibung, Parameter mit Typen und
//! ein Ziel. Ohne KI ist die Leiste Suche und Befehlsliste: Ein Befehl wird gewählt, seine
//! Parameter kommen aus der Eingabe (Stichworte, [`vorschlagen`]) oder aus einem kleinen Formular.
//! Mit KI wählt das Modell aus derselben Liste **einen** Befehl und füllt die Parameter
//! (`ki::befehl`); geprüft wird hier ([`aus_json`]): Den Befehl gibt es, jeder Parameter ist
//! gültig, **Beträge und Tage stammen aus der Eingabe des Menschen**.
//!
//! Was ein Befehl bewirkt, hängt an seinem [`Ziel`]:
//!
//! - `Seite`, `Neu`, `Auswertung`, `Assistent` ändern nichts – sie öffnen etwas ([`Aktion`]).
//! - `Aendern` ändert Daten. Davor steht **immer** eine [`Vorschau`] aus dem Kern (alt → neu,
//!   Wirkung); erst „Übernehmen“ führt aus ([`ausfuehren`]). Jeder Lauf hinterlässt seinen Rückweg
//!   (Tabelle `befehl_lauf`), „Rückgängig“ stellt den Stand von vorher her ([`zuruecknehmen`]).
//!
//! Kein Befehl löst eine Zahlung, eine Vertragsänderung oder eine Steuerabgabe aus. „Umbuchung
//! vormerken“ legt nur einen einmaligen Planposten an – das Geld bewegt der Mensch bei seiner Bank.

use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::kategorien::regeln::{self, NeueRegel, RegelArt, RegelHerkunft};
use crate::kategorien::{self, Kategorie, normal};
use crate::ki::assistent::{self, frage};
use crate::konten::abgleich::{self, AbgleichEingabe};
use crate::plan::blatt::{self, PostenEingabe};
use crate::plan::budget::{self, BudgetZiel};
use crate::plan::{self, Rhythmus, Richtung};
use crate::sperre::zeit_schreiben;
use crate::{Cent, Ergebnis, Fehler, Haushalt, einstellungen, erfassen, hinweise, module, rechnen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use time::OffsetDateTime;

// ── Die feste Liste ─────────────────────────────────────────────────────────

/// Typ eines Parameters – bestimmt das Eingabefeld und die Prüfung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Typ {
    /// Eine Seite des Programms (Kennung aus [`SEITEN`]).
    Seite,
    /// Ein Eintrag aus „+ Neu“.
    Neu,
    /// Ein eigenes, aktives Konto (Nummer).
    Konto,
    /// Eine Kategorie (Wert wie in den Auswertungen: Kennung oder „id:42“).
    Kategorie,
    /// Freier Text aus der Eingabe (z. B. eine Gegenpartei).
    Text,
    /// Ein Betrag in deutscher Schreibweise („1.250,00“).
    Betrag,
    /// Ein Tag („30.11.2026“).
    Tag,
    /// Eine feste Auswahl (siehe [`Parameter::wahl`]).
    Wahl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: &'static str,
    /// Beschriftung des Felds.
    pub titel: &'static str,
    pub typ: Typ,
    pub pflicht: bool,
    /// Nur bei [`Typ::Wahl`]: (Wert, Text).
    pub wahl: &'static [(&'static str, &'static str)],
}

/// Wohin ein Befehl führt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ziel {
    /// Öffnet eine Seite.
    Seite,
    /// Öffnet ein Formular aus „+ Neu“.
    Neu,
    /// Zeigt eine Auswertung (Überblick › Auswertungen).
    Auswertung,
    /// Ändert Daten – mit Vorschau, „Übernehmen“ und „Rückgängig“.
    Aendern,
    /// Gibt die Eingabe an den Assistenten weiter (Frage oder vorausgefülltes Formular).
    Assistent,
}

impl Ziel {
    /// Ein kurzer Klartext für die Liste.
    pub fn text(self) -> &'static str {
        match self {
            Ziel::Seite => "öffnet eine Seite",
            Ziel::Neu => "öffnet ein Formular",
            Ziel::Auswertung => "zeigt eine Auswertung",
            Ziel::Aendern => "ändert Daten – erst Vorschau, dann „Übernehmen“",
            Ziel::Assistent => "beantwortet der Assistent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Befehl {
    pub kennung: &'static str,
    /// Name mit Platzhaltern, z. B. „Stand von <Konto> abgleichen“.
    pub name: &'static str,
    pub beschreibung: &'static str,
    pub parameter: &'static [Parameter],
    pub ziel: Ziel,
    /// Wörter (Anfänge), an denen die Eingabe ohne KI erkannt wird.
    pub stichworte: &'static [&'static str],
    /// Eine Eingabe als Beispiel (erfunden).
    pub beispiel: &'static str,
}

const fn p(name: &'static str, titel: &'static str, typ: Typ, pflicht: bool) -> Parameter {
    Parameter {
        name,
        titel,
        typ,
        pflicht,
        wahl: &[],
    }
}

/// Zeiträume einer Auswertung (wie `auswertung::abfrage`).
pub const ZEITRAEUME: &[(&str, &str)] = &[
    ("letzte_12_monate", "letzte 12 Monate"),
    ("dieses_jahr", "dieses Jahr"),
    ("letztes_jahr", "letztes Jahr"),
    ("letzte_6_monate", "letzte 6 Monate"),
    ("letzte_3_monate", "letzte 3 Monate"),
    ("dieser_monat", "dieser Monat"),
    ("letzter_monat", "letzter Monat"),
];

pub const GEHE_ZU: &str = "gehe_zu";
pub const NEU: &str = "neu";
pub const STAND_ABGLEICHEN: &str = "stand_abgleichen";
pub const REGEL_ANLEGEN: &str = "regel_anlegen";
pub const UMBUCHUNG_VORMERKEN: &str = "umbuchung_vormerken";
pub const AUSWERTUNG: &str = "auswertung";
pub const ERKLAERUNGEN: &str = "erklaerungen";
pub const BUDGET_SETZEN: &str = "budget_setzen";
pub const FRAGE: &str = "frage";

/// Alle Befehle der Leiste. Ein neuer Befehl wird hier eingetragen und bekommt in [`aktion`]
/// (öffnen) oder in [`vorschau`], [`ausfuehren`] und [`zuruecknehmen`] (ändern) sein Ziel.
pub const BEFEHLE: &[Befehl] = &[
    Befehl {
        kennung: GEHE_ZU,
        name: "Gehe zu <Seite>",
        beschreibung: "Eine Seite des Programms öffnen.",
        parameter: &[p("seite", "Seite", Typ::Seite, true)],
        ziel: Ziel::Seite,
        stichworte: &["gehe", "geh", "öffne", "seite", "zu"],
        beispiel: "Gehe zu Monatsabschluss",
    },
    Befehl {
        kennung: NEU,
        name: "Neu: <Was>",
        beschreibung: "Buchung, Umbuchung, Konto, Planposten, Kauf, Vertrag oder Zählerstand von Hand anlegen – öffnet das leere Formular.",
        parameter: &[p("was", "Was anlegen?", Typ::Neu, true)],
        ziel: Ziel::Neu,
        stichworte: &["neu", "neue", "neuer", "neues", "anlegen", "erfassen"],
        beispiel: "Neue Buchung",
    },
    Befehl {
        kennung: STAND_ABGLEICHEN,
        name: "Stand von <Konto> abgleichen",
        beschreibung: "Den Stand laut Banking-App eintragen: Passt er zum gerechneten Stand, ist das Konto bis zu diesem Tag belegt.",
        parameter: &[
            p("konto", "Konto", Typ::Konto, true),
            p("stand", "Stand laut Banking-App", Typ::Betrag, true),
            p("tag", "Tag (leer = heute)", Typ::Tag, false),
        ],
        ziel: Ziel::Aendern,
        stichworte: &["stand", "abgleich", "banking"],
        beispiel: "Stand von Girokonto abgleichen: 1.250,00 €",
    },
    Befehl {
        kennung: REGEL_ANLEGEN,
        name: "Regel anlegen für <Gegenpartei> → <Kategorie>",
        beschreibung: "Buchungen dieser Gegenpartei bekommen künftig – und rückwirkend – diese Kategorie. Von Hand Zugeordnetes bleibt.",
        parameter: &[
            p("gegenpartei", "Gegenpartei", Typ::Text, true),
            p("kategorie", "Kategorie", Typ::Kategorie, true),
        ],
        ziel: Ziel::Aendern,
        // Bewusst nur „Regel“: „Ordne … zu“ beantwortet ohne KI weiter der Assistent (Formular).
        stichworte: &["regel"],
        beispiel: "Regel anlegen für Bäckerei Beispiel → Lebensmittel",
    },
    Befehl {
        kennung: UMBUCHUNG_VORMERKEN,
        name: "Umbuchung vormerken: <Betrag> von <Konto> nach <Konto>",
        beschreibung: "Merkt eine Umbuchung zwischen eigenen Konten im Plan vor (einmaliger Planposten). Das Programm überweist nichts – das Geld bewegen Sie bei Ihrer Bank.",
        parameter: &[
            p("betrag", "Betrag", Typ::Betrag, true),
            p("von", "Von Konto", Typ::Konto, true),
            p("nach", "Nach Konto", Typ::Konto, true),
            p("tag", "Tag (leer = heute)", Typ::Tag, false),
        ],
        ziel: Ziel::Aendern,
        stichworte: &["umbuchung", "umbuchen", "vormerk", "verschieb"],
        beispiel: "Umbuchung vormerken: 200 € von Girokonto nach Tagesgeld am 15.12.2026",
    },
    Befehl {
        kennung: AUSWERTUNG,
        name: "Auswertung: <Bereich> <Zeitraum> je Monat",
        beschreibung: "Ausgaben eines Bereichs je Monat als Diagramm – öffnet Überblick › Auswertungen.",
        parameter: &[
            p("bereich", "Bereich", Typ::Kategorie, true),
            Parameter {
                name: "zeitraum",
                titel: "Zeitraum",
                typ: Typ::Wahl,
                pflicht: false,
                wahl: ZEITRAEUME,
            },
        ],
        ziel: Ziel::Auswertung,
        stichworte: &["auswertung", "auswerten", "diagramm", "verlauf"],
        beispiel: "Auswertung: Lebensmittel dieses Jahr je Monat",
    },
    Befehl {
        kennung: ERKLAERUNGEN,
        name: "Erklärungen: <immer / nur neue / nie>",
        beschreibung: "Legt fest, ob die einzeiligen Hinweise auf den Seiten erscheinen. Warnungen und „?“ bleiben immer.",
        parameter: &[Parameter {
            name: "modus",
            titel: "Erklärungen und Hinweise zeigen",
            typ: Typ::Wahl,
            pflicht: true,
            wahl: &[("immer", "immer"), ("neue", "nur neue"), ("nie", "nie")],
        }],
        ziel: Ziel::Aendern,
        stichworte: &["erklärung", "hinweis"],
        beispiel: "Erklärungen: nie",
    },
    Befehl {
        kennung: BUDGET_SETZEN,
        name: "Budget <Bereich> auf <Betrag> setzen",
        beschreibung: "Ändert das Monatsbudget eines Bereichs – mit Vorschau der Wirkung.",
        parameter: &[
            p("bereich", "Bereich", Typ::Kategorie, true),
            p("betrag", "Neues Budget im Monat", Typ::Betrag, true),
        ],
        ziel: Ziel::Aendern,
        stichworte: &["budget"],
        beispiel: "Budget Lebensmittel auf 500 € setzen",
    },
    Befehl {
        kennung: FRAGE,
        name: "Frage an den Assistenten",
        beschreibung: "Fragen zu den eigenen Daten („Wann ist … fällig?“) und Bitten mit Einzelheiten („Lege einen Vertrag über … an“) – der Assistent antwortet oder bereitet das Formular vor.",
        parameter: &[p("text", "Frage oder Bitte", Typ::Text, true)],
        ziel: Ziel::Assistent,
        stichworte: &[],
        beispiel: "Wann ist die Kfz-Versicherung fällig?",
    },
];

pub fn befehl(kennung: &str) -> Option<&'static Befehl> {
    BEFEHLE.iter().find(|b| b.kennung == kennung)
}

// ── Seiten ──────────────────────────────────────────────────────────────────

/// Eine Seite des Programms: (Kennung „seite/teil“, Titel, Seite, Teil in der Adresse, Stichwörter).
/// Die Kennung hat dieselbe Form wie in [`module::MODULE`]; ein Test vergleicht die Liste mit der
/// Seitenleiste (`app/src/bereiche.ts`).
pub struct SeitenEintrag {
    pub kennung: &'static str,
    pub titel: &'static str,
    pub seite: &'static str,
    pub teil: Option<&'static str>,
    pub stichworte: &'static str,
}

const fn s(
    kennung: &'static str,
    titel: &'static str,
    seite: &'static str,
    teil: Option<&'static str>,
    stichworte: &'static str,
) -> SeitenEintrag {
    SeitenEintrag {
        kennung,
        titel,
        seite,
        teil,
        stichworte,
    }
}

pub const SEITEN: &[SeitenEintrag] = &[
    s(
        "start",
        "Start",
        "start",
        None,
        "zu erledigen übersicht aufgefallen",
    ),
    s(
        "eingang",
        "Eingang",
        "eingang",
        None,
        "dokumente ablegen einlesen bons",
    ),
    s(
        "auswertungen",
        "Auswertungen",
        "auswertungen",
        None,
        "diagramm bericht jahresrückblick vergleich",
    ),
    s(
        "geld/konten",
        "Geld › Konten",
        "geld",
        Some("konten"),
        "kontostand",
    ),
    s(
        "geld/buchungen",
        "Geld › Buchungen",
        "geld",
        Some("buchungen"),
        "umsätze",
    ),
    s(
        "geld/vorschau",
        "Geld › Vorschau",
        "geld",
        Some("vorschau"),
        "liquidität prognose engpass",
    ),
    s(
        "geld/monatsabschluss",
        "Geld › Monatsabschluss",
        "geld",
        Some("monatsabschluss"),
        "abschluss saldenprobe",
    ),
    s(
        "plan/monatsblatt",
        "Plan › Monatsblatt",
        "plan",
        Some("monatsblatt"),
        "budget planposten",
    ),
    s(
        "plan/rücklagen",
        "Plan › Rücklagen",
        "plan",
        Some("rücklagen"),
        "sparen topf",
    ),
    s(
        "plan/was-wäre-wenn",
        "Plan › Was wäre wenn",
        "plan",
        Some("was-wäre-wenn"),
        "szenario",
    ),
    s(
        "plan/ziele",
        "Plan › Ziele",
        "plan",
        Some("ziele"),
        "sparziel",
    ),
    s(
        "vertraege/verträge",
        "Verträge › Alle Verträge",
        "vertraege",
        Some("verträge"),
        "kredit versicherung abo",
    ),
    s(
        "vertraege/vergleichen",
        "Verträge › Vergleichen",
        "vertraege",
        Some("vergleichen"),
        "tarif zinsen",
    ),
    s(
        "vertraege/maßnahmen",
        "Verträge › Maßnahmen",
        "vertraege",
        Some("maßnahmen"),
        "kündigen wechseln",
    ),
    s(
        "vertraege/wächter",
        "Verträge › Wächter",
        "vertraege",
        Some("wächter"),
        "preiserhöhung lastschrift",
    ),
    s(
        "vertraege/erstattungen",
        "Verträge › Erstattungen",
        "vertraege",
        Some("erstattungen"),
        "rücksendung",
    ),
    s(
        "besitz/gegenstände",
        "Besitz › Gegenstände",
        "besitz",
        Some("gegenstände"),
        "kauf garantie",
    ),
    s(
        "besitz/belege",
        "Besitz › Belege",
        "besitz",
        Some("belege"),
        "kassenbon rechnung",
    ),
    s(
        "besitz/energie",
        "Besitz › Energie",
        "besitz",
        Some("energie"),
        "strom gas wasser zähler",
    ),
    s(
        "besitz/nebenkosten",
        "Besitz › Nebenkosten",
        "besitz",
        Some("nebenkosten"),
        "nebenkostenabrechnung",
    ),
    s(
        "steuern/steuermappe",
        "Steuern › Steuermappe",
        "steuern",
        Some("steuermappe"),
        "steuer",
    ),
    s(
        "steuern/betriebe",
        "Steuern › Betriebe",
        "steuern",
        Some("betriebe"),
        "eür betrieb",
    ),
    s(
        "steuern/übergabe-an-wiso",
        "Steuern › Übergabe an WISO",
        "steuern",
        Some("übergabe-an-wiso"),
        "wiso",
    ),
    s(
        "steuern/jahresabschluss",
        "Steuern › Jahresabschluss",
        "steuern",
        Some("jahresabschluss"),
        "steuerjahr",
    ),
    s(
        "ki/automatik-und-datenschutz",
        "System › KI und Automatik",
        "ki",
        Some("automatik-und-datenschutz"),
        "protokoll schwärzen",
    ),
    s(
        "ki/anbindungen",
        "System › Anbindungen",
        "ki",
        Some("anbindungen"),
        "modell paperless ordner bank",
    ),
    s(
        "einstellungen/haushalt",
        "System › Haushalt",
        "einstellungen",
        Some("haushalt"),
        "personen module hinweise",
    ),
    s(
        "einstellungen/konten-und-banken",
        "System › Konten und Banken",
        "einstellungen",
        Some("konten-und-banken"),
        "iban bank",
    ),
    s(
        "einstellungen/kategorien-und-regeln",
        "System › Kategorien und Regeln",
        "einstellungen",
        Some("kategorien-und-regeln"),
        "regel kategorie",
    ),
    s(
        "einstellungen/berechnung",
        "System › Berechnung",
        "einstellungen",
        Some("berechnung"),
        "einstellungen",
    ),
    s(
        "einstellungen/daten-und-sicherung",
        "System › Daten und Sicherung",
        "einstellungen",
        Some("daten-und-sicherung"),
        "sicherung backup update",
    ),
    s("hilfe", "Hilfe", "hilfe", None, "anleitung"),
];

/// Ziel eines Sprungs (wie `springen` in der Oberfläche).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sprung {
    /// „Geld › Konten öffnen →“
    pub text: String,
    pub seite: String,
    pub reiter: Option<String>,
    pub id: Option<i64>,
}

/// Die Seiten, die dieser Haushalt sieht (ohne die ausgeblendeter Module).
fn sichtbare_seiten(h: &Haushalt) -> Ergebnis<Vec<&'static SeitenEintrag>> {
    let aus = module::aus(h)?;
    Ok(SEITEN
        .iter()
        .filter(|s| {
            !module::MODULE
                .iter()
                .any(|m| aus.contains(m.kennung) && m.unterseiten.contains(&s.kennung))
        })
        .collect())
}

/// Die Einträge von „+ Neu“, die dieser Haushalt sieht: (Kennung, Text, Erklärung).
fn neu_eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<(String, String, String)>> {
    let aus = module::aus(h)?;
    Ok(erfassen::neu_ansicht(h, heute)?
        .eintraege
        .into_iter()
        .filter(|e| e.verfuegbar)
        .filter(|e| {
            !module::MODULE
                .iter()
                .any(|m| aus.contains(m.kennung) && m.neu.contains(&e.kennung.as_str()))
        })
        .map(|e| (e.kennung, e.text, e.erklaerung))
        .collect())
}

// ── Die Liste für die Oberfläche ────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Auswahl {
    pub wert: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParameterAnzeige {
    pub name: String,
    pub titel: String,
    pub typ: Typ,
    pub pflicht: bool,
    /// Was zur Wahl steht (Seiten, Konten, Kategorien, feste Werte); leer bei Text, Betrag, Tag.
    pub auswahl: Vec<Auswahl>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BefehlAnzeige {
    pub kennung: String,
    pub name: String,
    pub beschreibung: String,
    pub ziel: Ziel,
    pub ziel_text: String,
    pub parameter: Vec<ParameterAnzeige>,
    pub beispiel: String,
}

/// Alles, was die Leiste beim Öffnen braucht.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Leiste {
    pub befehle: Vec<BefehlAnzeige>,
    /// Fertige Einträge ohne weitere Angaben: jede Seite („Gehe zu …“) und jeder „+ Neu“-Eintrag.
    pub fertig: Vec<Vorschlag>,
}

fn konten(h: &Haushalt) -> Ergebnis<Vec<(i64, String)>> {
    Ok(blatt::auswahl(h)?
        .konten
        .into_iter()
        .map(|k| (k.id, k.name))
        .collect())
}

fn kategorien_aktiv(h: &Haushalt) -> Ergebnis<Vec<Kategorie>> {
    Ok(kategorien::alle(h)?
        .into_iter()
        .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG))
        .collect())
}

fn kategorie_wert(k: &Kategorie) -> String {
    crate::auswertung::abfrage::kategorie_wert(k)
}

fn auswahl(h: &Haushalt, heute: Tag, p: &Parameter) -> Ergebnis<Vec<Auswahl>> {
    let a = |wert: String, text: String| Auswahl { wert, text };
    Ok(match p.typ {
        Typ::Seite => sichtbare_seiten(h)?
            .into_iter()
            .map(|s| a(s.kennung.into(), s.titel.into()))
            .collect(),
        Typ::Neu => neu_eintraege(h, heute)?
            .into_iter()
            .map(|(k, t, _)| a(k, t))
            .collect(),
        Typ::Konto => konten(h)?
            .into_iter()
            .map(|(id, name)| a(id.to_string(), name))
            .collect(),
        Typ::Kategorie => kategorien_aktiv(h)?
            .iter()
            .map(|k| a(kategorie_wert(k), k.pfad.clone()))
            .collect(),
        Typ::Wahl => p
            .wahl
            .iter()
            .map(|(w, t)| a(w.to_string(), t.to_string()))
            .collect(),
        Typ::Text | Typ::Betrag | Typ::Tag => Vec::new(),
    })
}

/// Die Befehle mit allem, was zur Wahl steht, und die fertigen Einträge (Seiten, „+ Neu“).
pub fn liste(h: &Haushalt, heute: Tag) -> Ergebnis<Leiste> {
    let mut befehle = Vec::new();
    for b in BEFEHLE {
        let mut parameter = Vec::new();
        for p in b.parameter {
            parameter.push(ParameterAnzeige {
                name: p.name.into(),
                titel: p.titel.into(),
                typ: p.typ,
                pflicht: p.pflicht,
                auswahl: auswahl(h, heute, p)?,
            });
        }
        befehle.push(BefehlAnzeige {
            kennung: b.kennung.into(),
            name: b.name.into(),
            beschreibung: b.beschreibung.into(),
            ziel: b.ziel,
            ziel_text: b.ziel.text().into(),
            parameter,
            beispiel: b.beispiel.into(),
        });
    }
    let mut fertig = Vec::new();
    for s in sichtbare_seiten(h)? {
        fertig.push(pruefen(
            h,
            heute,
            GEHE_ZU,
            &eins("seite", s.kennung),
            "liste",
        )?);
    }
    for (kennung, _, _) in neu_eintraege(h, heute)? {
        fertig.push(pruefen(h, heute, NEU, &eins("was", &kennung), "liste")?);
    }
    Ok(Leiste { befehle, fertig })
}

fn eins(name: &str, wert: &str) -> Werte {
    BTreeMap::from([(name.to_string(), wert.to_string())])
}

// ── Vorschlag: ein Befehl mit geprüften Parametern ──────────────────────────

/// Parameter eines Befehls: Name → Wert (Kontonummer, Kategorie-Wert, „1.250,00“, „30.11.2026“ …).
pub type Werte = BTreeMap<String, String>;

/// Was ein Befehl öffnet, der nichts ändert.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Aktion {
    Seite {
        sprung: Sprung,
    },
    /// Formular aus „+ Neu“ mit dieser Kennung.
    Neu {
        kennung: String,
    },
    /// Abfrage für Überblick › Auswertungen (wie `auswertung::abfrage::Abfrage`).
    Auswertung {
        abfrage: Value,
    },
    /// Weiter an den Assistenten mit diesem Text.
    Assistent {
        text: String,
    },
}

/// Ein Befehl mit dem, was aus der Eingabe erkannt und geprüft wurde.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Vorschlag {
    pub befehl: String,
    /// Fertiger Titel, z. B. „Stand von Girokonto abgleichen: 1.250,00 € am 30.11.2026“.
    pub titel: String,
    /// Zweite Zeile: Beschreibung – oder was noch fehlt.
    pub unter: String,
    pub ziel: Ziel,
    /// Geprüfte Werte in gespeicherter Form.
    pub parameter: Werte,
    /// Namen der Pflicht-Parameter, die noch fehlen (dann zeigt die Leiste das Formular).
    pub fehlt: Vec<String>,
    /// „liste“, „stichworte“ oder „ki“.
    pub quelle: String,
    /// Was die Prüfung verworfen hat, je ein Satz (immer sichtbar).
    pub verworfen: Vec<String>,
    /// Gesetzt, wenn der Befehl nichts ändert und alles da ist: Enter öffnet sofort.
    pub aktion: Option<Aktion>,
}

fn seite(kennung: &str) -> Option<&'static SeitenEintrag> {
    SEITEN.iter().find(|s| s.kennung == kennung)
}

fn konto_name(h: &Haushalt, wert: &str) -> Ergebnis<Option<(i64, String)>> {
    let Ok(id) = wert.trim().trim_start_matches('k').parse::<i64>() else {
        return Ok(None);
    };
    Ok(konten(h)?.into_iter().find(|(i, _)| *i == id))
}

fn kategorie(h: &Haushalt, wert: &str) -> Ergebnis<Option<Kategorie>> {
    let alle = kategorien_aktiv(h)?;
    Ok(crate::auswertung::abfrage::kategorie_finden(&alle, wert).cloned())
}

fn tag_von(werte: &Werte, heute: Tag) -> Tag {
    werte
        .get("tag")
        .and_then(|t| datum::lesen(t))
        .unwrap_or(heute)
}

/// Prüft die Werte eines Befehls Stück für Stück. Ungültiges wird verworfen und genannt; fehlt
/// danach ein Pflicht-Parameter, steht er in `fehlt`. Der Titel kommt fertig zurück.
pub fn pruefen(
    h: &Haushalt,
    heute: Tag,
    kennung: &str,
    werte: &Werte,
    quelle: &str,
) -> Ergebnis<Vorschlag> {
    let b = befehl(kennung)
        .ok_or_else(|| Fehler::Ungueltig(format!("Den Befehl „{kennung}“ gibt es nicht.")))?;
    let mut gut = Werte::new();
    let mut texte: BTreeMap<&str, String> = BTreeMap::new();
    let mut verworfen = Vec::new();
    for p in b.parameter {
        let Some(roh) = werte
            .get(p.name)
            .map(|w| w.trim())
            .filter(|w| !w.is_empty())
        else {
            continue;
        };
        let weg = |verworfen: &mut Vec<String>, warum: &str| {
            verworfen.push(format!("{}: „{roh}“ – {warum}", p.titel));
        };
        match p.typ {
            Typ::Seite => match sichtbare_seiten(h)?.into_iter().find(|s| s.kennung == roh) {
                Some(s) => {
                    gut.insert(p.name.into(), s.kennung.into());
                    texte.insert(p.name, s.titel.into());
                }
                None if seite(roh).is_some() => weg(
                    &mut verworfen,
                    "diese Seite ist ausgeblendet (System › Haushalt › Module).",
                ),
                None => weg(&mut verworfen, "diese Seite gibt es nicht."),
            },
            Typ::Neu => match neu_eintraege(h, heute)?
                .into_iter()
                .find(|(k, _, _)| k == roh)
            {
                Some((k, t, _)) => {
                    gut.insert(p.name.into(), k);
                    texte.insert(p.name, t);
                }
                None => weg(&mut verworfen, "das lässt sich hier nicht anlegen."),
            },
            Typ::Konto => match konto_name(h, roh)? {
                Some((id, name)) => {
                    gut.insert(p.name.into(), id.to_string());
                    texte.insert(p.name, name);
                }
                None => weg(&mut verworfen, "dieses Konto gibt es nicht."),
            },
            Typ::Kategorie => match kategorie(h, roh)? {
                Some(k) => {
                    gut.insert(p.name.into(), kategorie_wert(&k));
                    texte.insert(p.name, k.pfad);
                }
                None => weg(&mut verworfen, "diese Kategorie gibt es nicht."),
            },
            Typ::Betrag => match roh.parse::<Cent>() {
                Ok(c) => {
                    gut.insert(p.name.into(), c.zahl());
                    // Ein Budget steht überall in ganzen Euro da („500 €“), krumme genau.
                    let text = if b.kennung == BUDGET_SETZEN {
                        c.anzeigen_budget()
                    } else {
                        c.anzeigen()
                    };
                    texte.insert(p.name, text);
                }
                Err(f) => weg(&mut verworfen, &f.to_string()),
            },
            Typ::Tag => match datum::lesen(roh) {
                Some(t) => {
                    gut.insert(p.name.into(), datum::anzeigen(t));
                    texte.insert(p.name, datum::anzeigen(t));
                }
                None => weg(&mut verworfen, "kein Tag, z. B. 30.11.2026."),
            },
            Typ::Wahl => match p.wahl.iter().find(|(w, _)| *w == roh) {
                Some((w, t)) => {
                    gut.insert(p.name.into(), w.to_string());
                    texte.insert(p.name, t.to_string());
                }
                None => weg(&mut verworfen, "das steht nicht zur Wahl."),
            },
            Typ::Text => {
                let t: String = roh.chars().take(120).collect();
                gut.insert(p.name.into(), t.clone());
                texte.insert(p.name, t);
            }
        }
    }
    let fehlt: Vec<String> = b
        .parameter
        .iter()
        .filter(|p| p.pflicht && !gut.contains_key(p.name))
        .map(|p| p.name.to_string())
        .collect();
    let t = |name: &str, sonst: &str| texte.get(name).cloned().unwrap_or_else(|| sonst.into());
    let am = |texte: &BTreeMap<&str, String>| {
        texte
            .get("tag")
            .map(|t| format!(" am {t}"))
            .unwrap_or_default()
    };
    let titel = match b.kennung {
        GEHE_ZU => format!("Gehe zu {}", t("seite", "…")),
        NEU => format!("Neu: {}", t("was", "…")),
        STAND_ABGLEICHEN => format!(
            "Stand von {} abgleichen{}{}",
            t("konto", "…"),
            texte
                .get("stand")
                .map(|s| format!(": {s}"))
                .unwrap_or_default(),
            am(&texte)
        ),
        REGEL_ANLEGEN => format!(
            "Regel anlegen für {} → {}",
            t("gegenpartei", "…"),
            t("kategorie", "…")
        ),
        UMBUCHUNG_VORMERKEN => format!(
            "Umbuchung vormerken: {} von {} nach {}{}",
            t("betrag", "…"),
            t("von", "…"),
            t("nach", "…"),
            am(&texte)
        ),
        AUSWERTUNG => format!(
            "Auswertung: {} · {} je Monat",
            t("bereich", "…"),
            t("zeitraum", ZEITRAEUME[0].1)
        ),
        ERKLAERUNGEN => format!("Erklärungen: {}", t("modus", "…")),
        BUDGET_SETZEN => format!(
            "Budget {} auf {} setzen",
            t("bereich", "…"),
            t("betrag", "…")
        ),
        _ => b.name.to_string(),
    };
    let unter = if fehlt.is_empty() {
        match b.kennung {
            NEU => neu_eintraege(h, heute)?
                .into_iter()
                .find(|(k, _, _)| Some(k) == gut.get("was"))
                .map(|(_, _, e)| e)
                .unwrap_or_default(),
            GEHE_ZU => "Seite öffnen".into(),
            _ => b.ziel.text().into(),
        }
    } else {
        let namen: Vec<&str> = b
            .parameter
            .iter()
            .filter(|p| fehlt.iter().any(|f| f == p.name))
            .map(|p| p.titel)
            .collect();
        format!("Es fehlt noch: {}", namen.join(", "))
    };
    let aktion = if fehlt.is_empty() {
        aktion(b, &gut)?
    } else {
        None
    };
    Ok(Vorschlag {
        befehl: b.kennung.into(),
        titel,
        unter,
        ziel: b.ziel,
        parameter: gut,
        fehlt,
        quelle: quelle.into(),
        verworfen,
        aktion,
    })
}

/// Das Ziel eines Befehls, der nichts ändert. `None` bei Befehlen, die ändern (dann [`vorschau`]).
fn aktion(b: &Befehl, werte: &Werte) -> Ergebnis<Option<Aktion>> {
    let wert = |name: &str| werte.get(name).cloned().unwrap_or_default();
    Ok(match b.ziel {
        Ziel::Seite => seite(&wert("seite")).map(|s| Aktion::Seite {
            sprung: Sprung {
                text: format!("{} öffnen →", s.titel),
                seite: s.seite.into(),
                reiter: s.teil.map(str::to_string),
                id: None,
            },
        }),
        Ziel::Neu => Some(Aktion::Neu {
            kennung: wert("was"),
        }),
        Ziel::Auswertung => {
            let zeitraum = werte
                .get("zeitraum")
                .cloned()
                .unwrap_or_else(|| ZEITRAEUME[0].0.to_string());
            let abfrage = json!({
                "kennzahl": "ausgaben",
                "gruppe": "monat",
                "zeitraum": zeitraum,
                "kategorien": [wert("bereich")],
            });
            // Dieselbe Prüfung wie überall: Die Abfrage muss eine gültige Auswertung sein.
            serde_json::from_value::<crate::auswertung::abfrage::Abfrage>(abfrage.clone())
                .map_err(|e| Fehler::Ungueltig(format!("Auswertung nicht möglich: {e}")))?;
            Some(Aktion::Auswertung { abfrage })
        }
        Ziel::Assistent => Some(Aktion::Assistent { text: wert("text") }),
        Ziel::Aendern => None,
    })
}

// ── Ohne KI: Befehle an Stichworten erkennen ────────────────────────────────

fn woerter(text: &str) -> Vec<String> {
    normal(text).split(' ').map(str::to_string).collect()
}

/// Beginnt ein Wort der Eingabe mit einem der Stichworte?
fn hat_stichwort(eingabe: &[String], stichworte: &[&str]) -> bool {
    stichworte
        .iter()
        .any(|s| eingabe.iter().any(|w| w.starts_with(&normal(s))))
}

/// Wie gut passt ein Name zur Eingabe? Zahl der Wörter des Namens (ab 3 Zeichen), die in der
/// Eingabe stehen oder mit denen ein Wort der Eingabe (ab 4 Zeichen) beginnt bzw. umgekehrt.
fn treffer(name: &str, eingabe: &[String]) -> usize {
    woerter(name)
        .iter()
        .filter(|w| w.chars().count() >= 3)
        .filter(|w| {
            eingabe.iter().any(|e| {
                e == *w
                    || (e.chars().count() >= 4
                        && (w.starts_with(e.as_str()) || e.starts_with(w.as_str())))
            })
        })
        .count()
}

/// Das eine Konto, das die Eingabe am deutlichsten nennt (bei Gleichstand keines).
fn konto_in(alle: &[(i64, String)], eingabe: &[String]) -> Option<i64> {
    let mut beste: Vec<(usize, i64)> = alle
        .iter()
        .map(|(id, name)| (treffer(name, eingabe), *id))
        .filter(|(n, _)| *n > 0)
        .collect();
    beste.sort_by_key(|b| std::cmp::Reverse(b.0));
    match beste.as_slice() {
        [(_, id)] => Some(*id),
        [(a, id), (b, _), ..] if a > b => Some(*id),
        _ => None,
    }
}

/// Die Kategorie, deren Name in der Eingabe steht (der längste passende Name gewinnt).
fn kategorie_in(alle: &[Kategorie], text: &str) -> Option<String> {
    let n = format!(" {} ", normal(text));
    alle.iter()
        .filter(|k| {
            let name = normal(&k.name);
            !name.is_empty() && n.contains(&format!(" {name} "))
        })
        .max_by_key(|k| (k.name.chars().count(), k.eltern_id.is_none()))
        .map(kategorie_wert)
}

/// Teilt die Eingabe am ersten dieser Wörter: (davor, danach).
fn teilen<'a>(eingabe: &'a [String], bei: &[&str]) -> Option<(&'a [String], &'a [String])> {
    let i = eingabe.iter().position(|w| bei.contains(&w.as_str()))?;
    Some((&eingabe[..i], &eingabe[i + 1..]))
}

/// Die Gegenpartei einer Regel: der Text zwischen „für“/„von“ und „→“/„als“/„zu“/„nach“ – so,
/// wie der Mensch ihn geschrieben hat.
fn gegenpartei_in(text: &str) -> Option<String> {
    let klein = text.to_lowercase();
    let start = [" für ", " von ", "ordne "]
        .iter()
        .filter_map(|m| klein.find(m).map(|i| i + m.len()))
        .min()?;
    let rest = &text[start..];
    let rest_klein = rest.to_lowercase();
    let ende = [
        "→",
        "->",
        " als ",
        " zu ",
        " nach ",
        " immer ",
        " der kategorie ",
    ]
    .iter()
    .filter_map(|m| rest_klein.find(m))
    .min()
    .unwrap_or(rest.len());
    let mut t = rest[..ende].trim();
    for fuell in ["alle ", "die ", "buchungen von ", "buchungen "] {
        if t.to_lowercase().starts_with(fuell) {
            t = t[fuell.len()..].trim();
        }
    }
    let t = t
        .trim_end_matches("-Buchungen")
        .trim_end_matches(" Buchungen")
        .trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// Erkennt in der Eingabe die Parameter eines Befehls (ohne KI).
fn werte_aus_text(h: &Haushalt, heute: Tag, b: &Befehl, text: &str) -> Ergebnis<Werte> {
    let eingabe = woerter(text);
    let mut w = Werte::new();
    let betraege = frage::betraege(text);
    let tage = frage::tage(text, heute);
    let alle_konten = konten(h)?;
    let alle_kategorien = kategorien_aktiv(h)?;
    for p in b.parameter {
        let wert = match (p.typ, p.name) {
            (Typ::Betrag, _) => betraege.first().map(|c| c.zahl()),
            (Typ::Tag, _) => tage.first().map(|t| datum::anzeigen(*t)),
            (Typ::Konto, "von") => teilen(&eingabe, &["nach", "auf", "aufs"])
                .and_then(|(davor, _)| konto_in(&alle_konten, davor))
                .map(|id| id.to_string()),
            (Typ::Konto, "nach") => teilen(&eingabe, &["nach", "auf", "aufs"])
                .and_then(|(_, danach)| konto_in(&alle_konten, danach))
                .map(|id| id.to_string()),
            (Typ::Konto, _) => konto_in(&alle_konten, &eingabe).map(|id| id.to_string()),
            (Typ::Kategorie, _) if b.kennung == REGEL_ANLEGEN => {
                // Die Kategorie steht hinter dem Pfeil oder hinter „als“/„zu“.
                let klein = text.to_lowercase();
                let ab = ["→", "->", " als ", " zu ", " nach "]
                    .iter()
                    .filter_map(|m| klein.rfind(m).map(|i| i + m.len()))
                    .max();
                ab.and_then(|i| kategorie_in(&alle_kategorien, &klein[i..]))
            }
            (Typ::Kategorie, _) => kategorie_in(&alle_kategorien, text),
            (Typ::Text, "gegenpartei") => gegenpartei_in(text),
            (Typ::Text, _) => Some(text.trim().to_string()),
            (Typ::Wahl, _) => {
                let n = format!(" {} ", normal(text));
                p.wahl
                    .iter()
                    .filter(|(_, t)| n.contains(&format!(" {} ", normal(t))))
                    .max_by_key(|(_, t)| t.len())
                    .map(|(wert, _)| wert.to_string())
            }
            (Typ::Seite, _) | (Typ::Neu, _) => None,
        };
        if let Some(wert) = wert {
            w.insert(p.name.into(), wert);
        }
    }
    Ok(w)
}

/// Passt jedes Wort der Eingabe (nach den Füllwörtern) auf Titel oder Stichwörter?
fn passt_auf(rest: &[String], titel: &str, stichworte: &str) -> bool {
    let heu = woerter(&format!("{titel} {stichworte}"));
    !rest.is_empty()
        && rest
            .iter()
            .all(|w| heu.iter().any(|h| h.starts_with(w.as_str())))
}

/// So viele Vorschläge zeigt die Leiste höchstens.
pub const HOECHSTENS: usize = 6;

/// Befehle, die zur Eingabe passen – ohne KI, während des Tippens. Leere Eingabe: nichts (die
/// Leiste zeigt dann die ganze Liste).
pub fn vorschlagen(h: &Haushalt, heute: Tag, text: &str) -> Ergebnis<Vec<Vorschlag>> {
    let eingabe = woerter(text);
    if text.trim().is_empty() || eingabe.is_empty() {
        return Ok(Vec::new());
    }
    let mut liste = Vec::new();
    // Was das Programm nie selbst tut, wird auch nicht als Befehl angeboten.
    if assistent::nie_selbst(text) {
        return Ok(liste);
    }
    let fuell = |b: &Befehl| -> Vec<String> {
        eingabe
            .iter()
            .filter(|w| !b.stichworte.iter().any(|s| normal(s) == **w))
            .filter(|w| {
                ![
                    "bitte", "mal", "die", "den", "das", "der", "eine", "einen", "ein",
                ]
                .contains(&w.as_str())
            })
            .cloned()
            .collect()
    };
    for b in BEFEHLE {
        match b.kennung {
            GEHE_ZU => {
                // Mit „gehe zu …“: Seiten, die zum Rest passen. Ohne: nur genaue Seitentitel
                // (die Suche zeigt ihre Seiten-Treffer ohnehin).
                let ausdruecklich =
                    hat_stichwort(&eingabe[..1], &["gehe", "geh", "öffne", "zu", "seite"]);
                let rest = fuell(b);
                for s in sichtbare_seiten(h)? {
                    let genau = woerter(s.titel).ends_with(&eingabe);
                    if (ausdruecklich && passt_auf(&rest, s.titel, s.stichworte)) || genau {
                        liste.push(pruefen(
                            h,
                            heute,
                            GEHE_ZU,
                            &eins("seite", s.kennung),
                            "stichworte",
                        )?);
                    }
                }
            }
            NEU => {
                if !hat_stichwort(&eingabe, b.stichworte) {
                    continue;
                }
                let rest = fuell(b);
                for (kennung, titel, _) in neu_eintraege(h, heute)? {
                    if rest.is_empty() || passt_auf(&rest, &titel, "") {
                        liste.push(pruefen(
                            h,
                            heute,
                            NEU,
                            &eins("was", &kennung),
                            "stichworte",
                        )?);
                    }
                }
            }
            FRAGE => {}
            _ => {
                if hat_stichwort(&eingabe, b.stichworte) {
                    let werte = werte_aus_text(h, heute, b, text)?;
                    liste.push(pruefen(h, heute, b.kennung, &werte, "stichworte")?);
                }
            }
        }
    }
    liste.truncate(HOECHSTENS);
    Ok(liste)
}

// ── Mit KI: JSON des Modells prüfen ─────────────────────────────────────────

/// Liest die Antwort des Modells (`{"befehl": "…", "parameter": {…}}`) und prüft sie streng:
/// Den Befehl gibt es; Konten, Kategorien, Seiten und Auswahlwerte stammen aus dem Vorrat;
/// **Beträge sind nur `b1`, `b2` … und Tage nur `d1`, `d2` …** – Verweise auf das, was der Mensch
/// selbst geschrieben hat ([`frage::betraege`], [`frage::tage`]). Ein Betrag oder Tag, den das
/// Modell selbst nennt, gilt nur, wenn er genau so in der Eingabe steht. Freier Text muss in der
/// Eingabe vorkommen. `Err`: kein brauchbarer Befehl (mit Gründen).
pub fn aus_json(
    h: &Haushalt,
    heute: Tag,
    text: &str,
    json: &Value,
    zurueck: &dyn Fn(&str) -> String,
) -> Ergebnis<Result<Vorschlag, Vec<String>>> {
    let name = json
        .get("befehl")
        .and_then(Value::as_str)
        .map(|n| normal(n).replace(' ', "_"))
        .unwrap_or_default();
    let Some(b) = BEFEHLE
        .iter()
        .find(|b| normal(b.kennung).replace(' ', "_") == name)
    else {
        return Ok(Err(vec![if name.is_empty() {
            "Die Antwort nennt keinen Befehl.".to_string()
        } else {
            format!(
                "Den Befehl „{name}“ gibt es nicht; das Programm kann nur aus seiner festen Liste wählen."
            )
        }]));
    };
    let leer = Map::new();
    let felder = json
        .get("parameter")
        .and_then(Value::as_object)
        .unwrap_or(&leer);
    let betraege = frage::betraege(text);
    let tage = frage::tage(text, heute);
    let mut werte = Werte::new();
    let mut verworfen = Vec::new();
    for p in b.parameter {
        let Some(roh) = felder.get(p.name) else {
            continue;
        };
        let roh = match roh {
            Value::String(s) => zurueck(s.trim()),
            Value::Number(n) => n.to_string(),
            _ => continue,
        };
        if roh.is_empty() {
            continue;
        }
        let nummer = |vor: char| -> Option<usize> {
            roh.strip_prefix(vor)?.parse::<usize>().ok()?.checked_sub(1)
        };
        let wert = match p.typ {
            Typ::Betrag => {
                let c = nummer('b')
                    .and_then(|i| betraege.get(i).copied())
                    .or_else(|| roh.parse::<Cent>().ok().filter(|c| betraege.contains(c)));
                if c.is_none() {
                    verworfen.push(format!(
                        "{}: „{roh}“ steht nicht in Ihrer Eingabe – Beträge nennt nur der Mensch.",
                        p.titel
                    ));
                }
                c.map(|c| c.zahl())
            }
            Typ::Tag => {
                let t = nummer('d')
                    .and_then(|i| tage.get(i).copied())
                    .or_else(|| datum::lesen(&roh).filter(|t| tage.contains(t)));
                if t.is_none() {
                    verworfen.push(format!(
                        "{}: „{roh}“ steht nicht in Ihrer Eingabe.",
                        p.titel
                    ));
                }
                t.map(datum::anzeigen)
            }
            Typ::Text if p.name == "text" => Some(text.trim().to_string()),
            Typ::Text => {
                if assistent::steht_in(text, &roh) {
                    Some(roh.clone())
                } else {
                    verworfen.push(format!(
                        "{}: „{roh}“ steht nicht in Ihrer Eingabe.",
                        p.titel
                    ));
                    None
                }
            }
            _ => Some(roh.clone()),
        };
        if let Some(wert) = wert {
            werte.insert(p.name.into(), wert);
        }
    }
    if b.kennung == FRAGE {
        werte.insert("text".into(), text.trim().to_string());
    }
    let mut v = pruefen(h, heute, b.kennung, &werte, "ki")?;
    verworfen.append(&mut v.verworfen);
    v.verworfen = verworfen;
    Ok(Ok(v))
}

// ── Vorschau ────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VorschauZeile {
    pub titel: String,
    /// Der Stand von vorher; fehlt, wenn etwas neu entsteht.
    pub alt: Option<String>,
    pub neu: String,
}

/// Was ein Befehl bewirken würde – gerechnet im Kern, ohne etwas zu ändern.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Vorschau {
    pub befehl: String,
    pub titel: String,
    /// alt → neu
    pub zeilen: Vec<VorschauZeile>,
    /// Sätze zur Wirkung.
    pub wirkung: Vec<String>,
    /// Gesetzt, wenn etwas dagegen spricht oder der Befehl (noch) nicht ausführbar ist.
    pub achtung: Option<String>,
    /// „Übernehmen“ ist möglich.
    pub uebernehmbar: bool,
    /// Wohin es stattdessen oder zusätzlich geht (z. B. „Im Konto entscheiden →“).
    pub sprung: Option<Sprung>,
    pub parameter: Werte,
}

fn vollstaendig(
    h: &Haushalt,
    heute: Tag,
    kennung: &str,
    werte: &Werte,
) -> Ergebnis<(&'static Befehl, Vorschlag)> {
    let v = pruefen(h, heute, kennung, werte, "liste")?;
    let b = befehl(kennung).expect("geprüft");
    if b.ziel != Ziel::Aendern {
        return Err(Fehler::Ungueltig(format!(
            "„{}“ ändert nichts und braucht keine Vorschau.",
            b.name
        )));
    }
    if let Some(grund) = v.verworfen.first() {
        return Err(Fehler::Ungueltig(grund.clone()));
    }
    if !v.fehlt.is_empty() {
        return Err(Fehler::Ungueltig(v.unter.clone()));
    }
    Ok((b, v))
}

fn wahl_text(wert: &str) -> String {
    befehl(ERKLAERUNGEN)
        .and_then(|b| b.parameter[0].wahl.iter().find(|(w, _)| *w == wert))
        .map(|(_, t)| t.to_string())
        .unwrap_or_else(|| wert.to_string())
}

/// Das Budget eines Bereichs, wie es `plan::budget` versteht: das vorhandene der Kategorie
/// oder – gibt es keines – ein neues.
fn budget_ziel(k: &Kategorie) -> BudgetZiel {
    BudgetZiel {
        posten_id: None,
        kategorie_id: Some(k.id),
    }
}

/// Rechnet die Vorschau eines ändernden Befehls. Ändert nichts: Wo die Wirkung erst beim
/// Ausführen feststeht (Regel, Abgleich), läuft der Befehl in einem Schritt, der danach
/// vollständig zurückgerollt wird.
pub fn vorschau(h: &Haushalt, heute: Tag, kennung: &str, werte: &Werte) -> Ergebnis<Vorschau> {
    let (b, v) = vollstaendig(h, heute, kennung, werte)?;
    let w = &v.parameter;
    let mut vs = Vorschau {
        befehl: b.kennung.into(),
        titel: v.titel.clone(),
        zeilen: Vec::new(),
        wirkung: Vec::new(),
        achtung: None,
        uebernehmbar: true,
        sprung: None,
        parameter: w.clone(),
    };
    if h.ist_nur_lesend() {
        vs.uebernehmbar = false;
        vs.achtung =
            Some("Der Haushalt ist nur zum Ansehen geöffnet – ändern geht hier nicht.".into());
    }
    match b.kennung {
        ERKLAERUNGEN => {
            let alt = einstellungen::lesen(h, hinweise::EINSTELLUNG)?;
            let neu = &w["modus"];
            vs.zeilen.push(VorschauZeile {
                titel: "Erklärungen und Hinweise zeigen".into(),
                alt: Some(wahl_text(&alt)),
                neu: wahl_text(neu),
            });
            vs.wirkung.push(match neu.as_str() {
                "immer" => {
                    "Alle einzeiligen Hinweise stehen wieder da, auch schon Verstandenes.".into()
                }
                "nie" => "Die einzeiligen Hinweise auf den Seiten erscheinen nicht mehr.".into(),
                _ => "Hinweise erscheinen, bis „Verstanden“ gewählt wurde.".to_string(),
            });
            vs.wirkung.push(
                "Warnungen („Achtung“, „vorläufig“) und Erklärungen hinter „?“ bleiben immer."
                    .into(),
            );
            if &alt == neu {
                vs.uebernehmbar = false;
                vs.achtung = Some("So ist es schon eingestellt.".into());
            }
        }
        REGEL_ANLEGEN => {
            let k = kategorie(h, &w["kategorie"])?.expect("geprüft");
            vs.zeilen.push(VorschauZeile {
                titel: format!("Regel: Gegenpartei „{}“", w["gegenpartei"]),
                alt: None,
                neu: k.pfad.clone(),
            });
            if !h.ist_nur_lesend() {
                // Probelauf: anlegen, zählen, zurückrollen.
                let schritt = h.schritt()?;
                let probe = regel_ausfuehren(h, w);
                schritt.rollback()?;
                match probe {
                    Ok((_, geaendert)) => vs.wirkung.push(match geaendert.len() {
                        0 => "Heute passt keine Buchung dazu; die Regel gilt für künftige.".into(),
                        1 => format!("1 Buchung bekommt jetzt die Kategorie {}.", k.pfad),
                        n => format!("{n} Buchungen bekommen jetzt die Kategorie {}.", k.pfad),
                    }),
                    Err(e) => {
                        vs.uebernehmbar = false;
                        vs.achtung = Some(e.to_string());
                    }
                }
            }
            vs.wirkung
                .push("Von Hand zugeordnete Buchungen bleiben, wie sie sind.".into());
        }
        UMBUCHUNG_VORMERKEN => {
            let tag = tag_von(w, heute);
            let (_, von) = konto_name(h, &w["von"])?.expect("geprüft");
            let (_, nach) = konto_name(h, &w["nach"])?.expect("geprüft");
            let betrag: Cent = w["betrag"].parse().expect("geprüft");
            vs.zeilen.push(VorschauZeile {
                titel: "Neuer Planposten (einmalig)".into(),
                alt: None,
                neu: format!(
                    "{} · {von} → {nach} · {}",
                    betrag.anzeigen(),
                    datum::anzeigen(tag)
                ),
            });
            vs.wirkung.push(
                "Die Umbuchung steht dann im Monatsblatt und in der Vorschau der Kontostände."
                    .into(),
            );
            vs.wirkung.push(
                "Das Programm überweist nichts – das Geld bewegen Sie selbst bei Ihrer Bank."
                    .into(),
            );
            if w["von"] == w["nach"] {
                vs.uebernehmbar = false;
                vs.achtung = Some("Quelle und Ziel sind dasselbe Konto.".into());
            } else if betrag.als_cent() <= 0 {
                vs.uebernehmbar = false;
                vs.achtung = Some("Der Betrag muss größer als 0 sein.".into());
            } else if tag < heute {
                vs.uebernehmbar = false;
                vs.achtung = Some(
                    "Der Tag liegt in der Vergangenheit. Eine schon ausgeführte Umbuchung tragen Sie über „+ Neu › Umbuchung“ ein."
                        .into(),
                );
            }
        }
        STAND_ABGLEICHEN => {
            let tag = tag_von(w, heute);
            let (konto_id, name) = konto_name(h, &w["konto"])?.expect("geprüft");
            let gerechnet = rechnen::kontostand(h, konto_id, tag)?;
            let stand: Cent = w["stand"].parse().expect("geprüft");
            vs.zeilen.push(VorschauZeile {
                titel: format!("{name} am {}", datum::anzeigen(tag)),
                alt: Some(format!("gerechnet {}", gerechnet.betrag.text)),
                neu: format!("laut Banking-App {}", stand.anzeigen()),
            });
            vs.sprung = Some(Sprung {
                text: "Konto ansehen →".into(),
                seite: "geld".into(),
                reiter: Some("konten".into()),
                id: Some(konto_id),
            });
            if !h.ist_nur_lesend() {
                let schritt = h.schritt()?;
                let probe =
                    abgleich::abgleichen(h, konto_id, &abgleich_eingabe(w, heute), None, heute);
                schritt.rollback()?;
                match probe {
                    Ok(e) if e.gespeichert => {
                        vs.wirkung.push(e.text);
                        vs.wirkung.push(
                            "Der Abgleich zählt als Nachweis „laut Banking-App“ – schwächer als ein Kontoauszug.".into(),
                        );
                    }
                    Ok(e) => {
                        vs.uebernehmbar = false;
                        vs.achtung = Some(match e.abweichung {
                            Some(a) => format!(
                                "{} Das entscheiden Sie im Konto („Stand abgleichen“): dort stehen die Hilfen zur Abweichung.",
                                a.satz
                            ),
                            None => "Der Stand passt nicht zum gerechneten Stand.".into(),
                        });
                        if let Some(s) = &mut vs.sprung {
                            s.text = "Im Konto entscheiden →".into();
                        }
                    }
                    Err(e) => {
                        vs.uebernehmbar = false;
                        vs.achtung = Some(e.to_string());
                    }
                }
            }
        }
        BUDGET_SETZEN => {
            // Eine Kern-API für alle Wege zum Budget (Budgetlinie, Aktionsmenü, Befehlsleiste):
            // `plan::budget::vorschau` rechnet mit dem Monatsblatt selbst und ändert nichts.
            let k = kategorie(h, &w["bereich"])?.expect("geprüft");
            let betrag: Cent = w["betrag"].parse().expect("geprüft");
            let ziel = budget_ziel(&k);
            vs.sprung = Some(Sprung {
                text: "Zum Monatsblatt →".into(),
                seite: "plan".into(),
                reiter: Some("monatsblatt".into()),
                id: None,
            });
            let neu = format!("{} im Monat", betrag.anzeigen_budget());
            if betrag.als_cent() <= 0 {
                vs.zeilen.push(VorschauZeile {
                    titel: format!("Budget für {}", k.pfad),
                    alt: None,
                    neu,
                });
                vs.uebernehmbar = false;
                vs.achtung = Some(
                    "Der Betrag muss größer als 0 sein. Ein Budget entfernen Sie im Monatsblatt."
                        .into(),
                );
            } else if h.ist_nur_lesend() {
                vs.zeilen.push(VorschauZeile {
                    titel: format!("Budget für {}", k.pfad),
                    alt: None,
                    neu,
                });
            } else {
                match budget::vorschau(h, heute, &ziel, Some(betrag.als_cent())) {
                    Ok(bv) => {
                        vs.zeilen.push(VorschauZeile {
                            titel: bv.titel.clone(),
                            alt: bv.bisher.as_ref().map(|b| format!("{} im Monat", b.text)),
                            neu,
                        });
                        if bv.neu {
                            vs.wirkung.push(format!(
                                "Für {} gibt es noch kein Budget – es wird angelegt und zählt auf {}.",
                                bv.name, bv.konto
                            ));
                        }
                        vs.wirkung.extend(bv.wirkung);
                        if bv.unveraendert {
                            vs.uebernehmbar = false;
                            vs.achtung = Some(format!(
                                "Das Budget steht schon auf {}.",
                                betrag.anzeigen_budget()
                            ));
                        }
                    }
                    Err(e) => {
                        vs.zeilen.push(VorschauZeile {
                            titel: format!("Budget für {}", k.pfad),
                            alt: None,
                            neu,
                        });
                        vs.uebernehmbar = false;
                        vs.achtung = Some(e.to_string());
                    }
                }
            }
        }
        _ => unreachable!("jeder ändernde Befehl hat eine Vorschau (Test)"),
    }
    Ok(vs)
}

fn abgleich_eingabe(w: &Werte, heute: Tag) -> AbgleichEingabe {
    AbgleichEingabe {
        datum: datum::anzeigen(tag_von(w, heute)),
        stand: w["stand"].clone(),
    }
}

// ── Ausführen und Rückweg ───────────────────────────────────────────────────

/// Stand einer Buchung vor einer Regel: (Buchung, Kategorie, Herkunft, Regel).
type KategorieVorher = (i64, Option<i64>, Option<String>, Option<i64>);
/// Ein Abgleich, wie er gespeichert war: (id, datum, stand_cent, herkunft, angelegt, anker, status).
type AbgleichZeile = (i64, String, i64, String, String, bool, String);

/// Was „Rückgängig“ braucht, um den Stand von vorher herzustellen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Rueckweg {
    /// Die Einstellung stand vorher auf `vorher` (`None`: nicht gesetzt, es galt der Standard).
    Einstellung {
        schluessel: String,
        vorher: Option<String>,
        nachher: String,
    },
    /// Die angelegte Regel und die Buchungen, die sie geändert hat.
    Regel {
        regel_id: i64,
        buchungen: Vec<KategorieVorher>,
    },
    /// Der angelegte Planposten.
    Planposten { posten_id: i64 },
    /// Anfangsstand und Abgleiche des Kontos von vorher; `nachher`: die höchste Abgleich-Nummer
    /// nach dem Lauf (kam inzwischen ein weiterer dazu, geht der Rückweg nicht mehr).
    Abgleich {
        konto_id: i64,
        anfangssaldo_cent: i64,
        anfangsdatum: String,
        abgleiche: Vec<AbgleichZeile>,
        nachher: i64,
    },
    /// Der Vorgang in `plan::budget` – dort steht, was vorher galt.
    Budget { vorgang: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ausgefuehrt {
    /// Satz für die Meldung.
    pub text: String,
    /// Nummer des Laufs für „Rückgängig“.
    pub lauf_id: i64,
    pub sprung: Option<Sprung>,
}

fn kategorien_stand(h: &Haushalt) -> Ergebnis<Vec<KategorieVorher>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, kategorie_id, kategorie_herkunft, regel_id FROM umsatz ORDER BY id")?;
    let liste = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Legt die Regel an (sie wirkt sofort auf vorhandene Buchungen) und gibt zurück, welche
/// Buchungen sich geändert haben – mit ihrem Stand von vorher.
fn regel_ausfuehren(h: &Haushalt, w: &Werte) -> Ergebnis<(i64, Vec<KategorieVorher>)> {
    let k = kategorie(h, &w["kategorie"])?
        .ok_or_else(|| Fehler::Ungueltig("Diese Kategorie gibt es nicht.".into()))?;
    let vorher = kategorien_stand(h)?;
    let id = regeln::anlegen(
        h,
        &NeueRegel {
            art: RegelArt::Gegenpartei,
            muster: &w["gegenpartei"],
            kategorie_id: k.id,
            vorrang: 0,
        },
        RegelHerkunft::Hand,
    )?;
    let nachher = kategorien_stand(h)?;
    let geaendert = vorher
        .into_iter()
        .zip(nachher)
        .filter(|(a, b)| a != b)
        .map(|(a, _)| a)
        .collect();
    Ok((id, geaendert))
}

fn abgleich_stand(h: &Haushalt, konto_id: i64) -> Ergebnis<(i64, String, Vec<AbgleichZeile>)> {
    let (saldo, tag): (i64, String) = h.conn.query_row(
        "SELECT anfangssaldo_cent, anfangsdatum FROM konto WHERE id = ?1",
        params![konto_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut stmt = h.conn.prepare(
        "SELECT id, datum, stand_cent, herkunft, angelegt, anker, status FROM konto_abgleich
         WHERE konto_id = ?1 ORDER BY id",
    )?;
    let zeilen = stmt
        .query_map(params![konto_id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok((saldo, tag, zeilen))
}

/// Führt einen ändernden Befehl aus – nach derselben Prüfung wie die Vorschau – und hält den
/// Rückweg fest. Ganz oder gar nicht.
pub fn ausfuehren(h: &Haushalt, heute: Tag, kennung: &str, werte: &Werte) -> Ergebnis<Ausgefuehrt> {
    h.schreibbar()?;
    let vs = vorschau(h, heute, kennung, werte)?;
    if !vs.uebernehmbar {
        return Err(Fehler::Ungueltig(vs.achtung.unwrap_or_else(|| {
            "Dieser Befehl lässt sich so nicht ausführen.".into()
        })));
    }
    let w = &vs.parameter;
    let schritt = h.schritt()?;
    let (text, rueckweg, sprung) = match kennung {
        ERKLAERUNGEN => {
            let vorher = einstellungen::gesetzt(h, hinweise::EINSTELLUNG)?
                .then(|| einstellungen::lesen(h, hinweise::EINSTELLUNG))
                .transpose()?;
            einstellungen::setzen(h, hinweise::EINSTELLUNG, &w["modus"])?;
            (
                format!("Erklärungen und Hinweise: {}.", wahl_text(&w["modus"])),
                Rueckweg::Einstellung {
                    schluessel: hinweise::EINSTELLUNG.into(),
                    vorher,
                    nachher: w["modus"].clone(),
                },
                None,
            )
        }
        REGEL_ANLEGEN => {
            let (regel_id, buchungen) = regel_ausfuehren(h, w)?;
            let k = kategorie(h, &w["kategorie"])?.expect("geprüft");
            let n = buchungen.len();
            (
                format!(
                    "Regel „{}“ → {} angelegt{}.",
                    w["gegenpartei"],
                    k.pfad,
                    match n {
                        0 => String::new(),
                        1 => "; 1 Buchung zugeordnet".into(),
                        n => format!("; {n} Buchungen zugeordnet"),
                    }
                ),
                Rueckweg::Regel {
                    regel_id,
                    buchungen,
                },
                Some(Sprung {
                    text: "Regeln ansehen →".into(),
                    seite: "einstellungen".into(),
                    reiter: Some("kategorien-und-regeln".into()),
                    id: None,
                }),
            )
        }
        UMBUCHUNG_VORMERKEN => {
            let tag = tag_von(w, heute);
            let (von_id, von) = konto_name(h, &w["von"])?.expect("geprüft");
            let (nach_id, nach) = konto_name(h, &w["nach"])?.expect("geprüft");
            let betrag: Cent = w["betrag"].parse().expect("geprüft");
            let posten_id = blatt::posten_speichern(
                h,
                &PostenEingabe {
                    id: None,
                    name: format!("Umbuchung {von} → {nach}"),
                    konto_id: von_id,
                    gegenkonto_id: Some(nach_id),
                    kategorie_id: None,
                    richtung: Richtung::Umbuchung,
                    art: plan::Art::Fest,
                    betrag: betrag.zahl(),
                    rhythmus: Rhythmus::Einmalig,
                    faelligkeitstag: tag.day(),
                    ab: datum::anzeigen(tag),
                    bis: String::new(),
                    gehalt: false,
                    person_id: None,
                    suchtext: String::new(),
                },
            )?;
            (
                format!(
                    "Umbuchung über {} von {von} nach {nach} für den {} vorgemerkt – überwiesen wird nichts.",
                    betrag.anzeigen(),
                    datum::anzeigen(tag)
                ),
                Rueckweg::Planposten { posten_id },
                Some(Sprung {
                    text: "Im Monatsblatt ansehen →".into(),
                    seite: "plan".into(),
                    reiter: Some("monatsblatt".into()),
                    id: None,
                }),
            )
        }
        STAND_ABGLEICHEN => {
            let (konto_id, _) = konto_name(h, &w["konto"])?.expect("geprüft");
            let (anfangssaldo_cent, anfangsdatum, abgleiche) = abgleich_stand(h, konto_id)?;
            let e = abgleich::abgleichen(h, konto_id, &abgleich_eingabe(w, heute), None, heute)?;
            if !e.gespeichert {
                return Err(Fehler::Ungueltig(
                    "Der Stand passt nicht zum gerechneten Stand. Bitte im Konto entscheiden."
                        .into(),
                ));
            }
            let nachher: i64 = h.conn.query_row(
                "SELECT COALESCE(MAX(id), 0) FROM konto_abgleich WHERE konto_id = ?1",
                params![konto_id],
                |r| r.get(0),
            )?;
            (
                e.text,
                Rueckweg::Abgleich {
                    konto_id,
                    anfangssaldo_cent,
                    anfangsdatum,
                    abgleiche,
                    nachher,
                },
                vs.sprung.clone(),
            )
        }
        BUDGET_SETZEN => {
            let k = kategorie(h, &w["bereich"])?.expect("geprüft");
            let betrag: Cent = w["betrag"].parse().expect("geprüft");
            let g = budget::setzen(h, heute, &budget_ziel(&k), betrag.als_cent())?;
            (
                g.meldung,
                Rueckweg::Budget { vorgang: g.vorgang },
                vs.sprung.clone(),
            )
        }
        _ => unreachable!("jeder ändernde Befehl hat einen Ausführer (Test)"),
    };
    h.conn.execute(
        "INSERT INTO befehl_lauf(befehl, am, text, rueckweg) VALUES (?1, ?2, ?3, ?4)",
        params![
            kennung,
            zeit_schreiben(OffsetDateTime::now_utc()),
            text,
            serde_json::to_string(&rueckweg)?
        ],
    )?;
    let lauf_id = h.conn.last_insert_rowid();
    schritt.commit()?;
    Ok(Ausgefuehrt {
        text,
        lauf_id,
        sprung,
    })
}

/// „Rückgängig“: stellt den Stand vor dem Lauf her. Geht nur einmal – und nur, solange das,
/// was der Lauf angelegt hat, noch unverändert da ist. Gibt den Satz für die Meldung zurück.
pub fn zuruecknehmen(h: &Haushalt, heute: Tag, lauf_id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let zeile: Option<(String, String, bool)> = h
        .conn
        .query_row(
            "SELECT text, rueckweg, zurueck FROM befehl_lauf WHERE id = ?1",
            params![lauf_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((text, roh, zurueck)) = zeile else {
        return Err(Fehler::Ungueltig("Diesen Lauf gibt es nicht.".into()));
    };
    if zurueck {
        return Err(Fehler::Ungueltig("Das ist schon zurückgenommen.".into()));
    }
    let rueckweg: Rueckweg = serde_json::from_str(&roh)?;
    let nicht_mehr = |was: &str| {
        Fehler::Ungueltig(format!(
            "Rückgängig geht nicht mehr: {was} wurde inzwischen geändert."
        ))
    };
    let schritt = h.schritt()?;
    let mut budget_satz = None;
    match rueckweg {
        Rueckweg::Einstellung {
            schluessel,
            vorher,
            nachher,
        } => {
            if einstellungen::lesen(h, &schluessel)? != nachher {
                return Err(nicht_mehr("Die Einstellung"));
            }
            match vorher {
                Some(v) => einstellungen::setzen(h, &schluessel, &v)?,
                None => einstellungen::zuruecksetzen(h, &schluessel)?,
            }
        }
        Rueckweg::Regel {
            regel_id,
            buchungen,
        } => {
            if regeln::finden(h, regel_id).is_err() {
                return Err(nicht_mehr("Die Regel"));
            }
            // Nur Buchungen zurückstellen, die ihre Kategorie noch von dieser Regel haben.
            for (id, kategorie_id, herkunft, regel) in buchungen {
                h.conn.execute(
                    "UPDATE umsatz SET kategorie_id = ?2, kategorie_herkunft = ?3, regel_id = ?4
                     WHERE id = ?1 AND regel_id = ?5",
                    params![id, kategorie_id, herkunft, regel, regel_id],
                )?;
            }
            regeln::loeschen(h, regel_id)?;
            regeln::auf_alle_anwenden(h)?;
        }
        Rueckweg::Planposten { posten_id } => {
            plan::posten_loeschen(h, posten_id).map_err(|_| nicht_mehr("Der Planposten"))?;
        }
        Rueckweg::Abgleich {
            konto_id,
            anfangssaldo_cent,
            anfangsdatum,
            abgleiche,
            nachher,
        } => {
            let jetzt: i64 = h.conn.query_row(
                "SELECT COALESCE(MAX(id), 0) FROM konto_abgleich WHERE konto_id = ?1",
                params![konto_id],
                |r| r.get(0),
            )?;
            if jetzt != nachher {
                return Err(nicht_mehr("Der Abgleich des Kontos"));
            }
            h.conn.execute(
                "DELETE FROM konto_abgleich WHERE konto_id = ?1",
                params![konto_id],
            )?;
            for (id, tag, stand, herkunft, angelegt, anker, status) in abgleiche {
                h.conn.execute(
                    "INSERT INTO konto_abgleich(id, konto_id, datum, stand_cent, herkunft, angelegt, anker, status)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![id, konto_id, tag, stand, herkunft, angelegt, anker, status],
                )?;
            }
            h.conn.execute(
                "UPDATE konto SET anfangssaldo_cent = ?2, anfangsdatum = ?3 WHERE id = ?1",
                params![konto_id, anfangssaldo_cent, anfangsdatum],
            )?;
            abgleich::aufgaben_aktualisieren(h, heute)?;
        }
        Rueckweg::Budget { vorgang } => {
            // Derselbe Rückweg wie an der Budgetlinie; er sagt auch, wenn es nicht mehr geht.
            budget_satz = Some(budget::zuruecknehmen(h, vorgang)?);
        }
    }
    h.conn.execute(
        "UPDATE befehl_lauf SET zurueck = 1 WHERE id = ?1",
        params![lauf_id],
    )?;
    let satz = budget_satz.unwrap_or_else(|| format!("Zurückgenommen: {text}"));
    h.protokollieren(Quelle::Hand, "befehl", &satz)?;
    schritt.commit()?;
    Ok(satz)
}

// ── Eine Eingabe in natürlicher Sprache ─────────────────────────────────────

/// Kennung im KI-Protokoll.
pub const KI_AKTION: &str = "befehl";

/// Ein Schritt des Ablaufs, wie ihn die Leiste zeigt („Eingabe gelesen“, „Befehl gewählt“ …).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Schritt {
    pub text: String,
}

/// Antwort auf eine Eingabe in natürlicher Sprache.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Antwort {
    /// Der gewählte Befehl. `None`: kein Befehl – die Eingabe geht an den Assistenten.
    pub vorschlag: Option<Vorschlag>,
    /// Die Vorschau, wenn der Befehl Daten ändert und alle Angaben da sind.
    pub vorschau: Option<Vorschau>,
    /// Was geschehen ist, in Schritten.
    pub schritte: Vec<Schritt>,
    /// „ki“ oder „stichworte“.
    pub quelle: String,
}

fn schritt(text: impl Into<String>) -> Schritt {
    Schritt { text: text.into() }
}

/// Der Vorrat für die KI: die feste Liste und das, was zur Wahl steht (geschwärzt wird danach).
fn vorrat(h: &Haushalt, heute: Tag, text: &str) -> Ergebnis<String> {
    let mut befehle = Vec::new();
    for b in BEFEHLE {
        let parameter: Vec<String> = b
            .parameter
            .iter()
            .filter(|_| b.kennung != FRAGE)
            .map(|p| {
                let typ = match p.typ {
                    Typ::Seite => "Kennung aus SEITEN".to_string(),
                    Typ::Neu => "Kennung aus NEU".to_string(),
                    Typ::Konto => "k…".to_string(),
                    Typ::Kategorie => "Kennung aus KATEGORIEN".to_string(),
                    Typ::Text => "Text aus der Eingabe".to_string(),
                    Typ::Betrag => "b…".to_string(),
                    Typ::Tag => "d…, sonst heute".to_string(),
                    Typ::Wahl => p
                        .wahl
                        .iter()
                        .map(|(w, _)| *w)
                        .collect::<Vec<_>>()
                        .join(", "),
                };
                format!("{} ({typ})", p.name)
            })
            .collect();
        befehle.push(format!(
            "{}: {} {}",
            b.kennung,
            b.beschreibung,
            if parameter.is_empty() {
                "Keine Parameter".to_string()
            } else {
                format!("Parameter: {}", parameter.join(", "))
            }
        ));
    }
    let zeilen = |paare: Vec<(String, String)>| {
        paare
            .into_iter()
            .map(|(k, n)| format!("{k} = {n}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let oder_keine = |t: String| if t.is_empty() { "keine".to_string() } else { t };
    let betraege = frage::betraege(text)
        .into_iter()
        .enumerate()
        .map(|(i, c)| format!("b{} = {}", i + 1, c.anzeigen()))
        .collect::<Vec<_>>()
        .join(", ");
    let tage = frage::tage(text, heute)
        .into_iter()
        .enumerate()
        .map(|(i, t)| format!("d{} = {}", i + 1, datum::anzeigen(t)))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "HEUTE: {}\nEINGABE: {text}\nBETRAEGE: {}\nTAGE: {}\n\nBEFEHLE:\n{}\n\nSEITEN:\n{}\n\nNEU:\n{}\n\nKONTEN:\n{}\n\nKATEGORIEN:\n{}",
        datum::anzeigen(heute),
        oder_keine(betraege),
        oder_keine(tage),
        befehle.join("\n"),
        zeilen(
            sichtbare_seiten(h)?
                .into_iter()
                .map(|s| (s.kennung.to_string(), s.titel.to_string()))
                .collect()
        ),
        zeilen(
            neu_eintraege(h, heute)?
                .into_iter()
                .map(|(k, t, _)| (k, t))
                .collect()
        ),
        zeilen(
            konten(h)?
                .into_iter()
                .map(|(id, name)| (format!("k{id}"), name))
                .collect()
        ),
        zeilen(
            kategorien_aktiv(h)?
                .iter()
                .map(|k| (kategorie_wert(k), k.pfad.clone()))
                .collect()
        ),
    ))
}

/// Macht aus einem geprüften Vorschlag die Antwort: Befehle, die ändern, bekommen gleich ihre
/// Vorschau; „frage“ heißt „weiter an den Assistenten“.
fn antwort(
    h: &Haushalt,
    heute: Tag,
    v: Vorschlag,
    quelle: &str,
    mut schritte: Vec<Schritt>,
) -> Ergebnis<Antwort> {
    if v.befehl == FRAGE {
        schritte.push(schritt("Kein Befehl – weiter an den Assistenten"));
        return Ok(Antwort {
            vorschlag: None,
            vorschau: None,
            schritte,
            quelle: quelle.into(),
        });
    }
    schritte.push(schritt(format!("Befehl gewählt: {}", v.titel)));
    schritte.push(schritt(if v.verworfen.is_empty() {
        "Angaben geprüft".to_string()
    } else {
        format!("Angaben geprüft – {} verworfen", v.verworfen.len())
    }));
    let vorschau = if v.ziel == Ziel::Aendern && v.fehlt.is_empty() {
        schritte.push(schritt("Vorschau gerechnet – noch nichts geändert"));
        Some(vorschau(h, heute, &v.befehl, &v.parameter)?)
    } else {
        if !v.fehlt.is_empty() {
            schritte.push(schritt(v.unter.clone()));
        }
        None
    };
    Ok(Antwort {
        vorschlag: Some(v),
        vorschau,
        schritte,
        quelle: quelle.into(),
    })
}

/// Ohne KI: der deutlichste Befehl, den die Stichworte ergeben – nur Befehle, die etwas ändern
/// oder eine Auswertung zeigen (Seiten und „+ Neu“ stehen schon als Zeilen in der Liste; alles
/// andere beantwortet der Assistent).
fn nach_stichworten(
    h: &Haushalt,
    heute: Tag,
    text: &str,
    mut schritte: Vec<Schritt>,
) -> Ergebnis<Antwort> {
    let kandidat = vorschlagen(h, heute, text)?
        .into_iter()
        .find(|v| matches!(v.ziel, Ziel::Aendern | Ziel::Auswertung));
    match kandidat {
        Some(v) => {
            schritte.push(schritt("An Stichworten erkannt"));
            antwort(h, heute, v, "stichworte", schritte)
        }
        None => {
            schritte.push(schritt("Kein Befehl erkannt – weiter an den Assistenten"));
            Ok(Antwort {
                vorschlag: None,
                vorschau: None,
                schritte,
                quelle: "stichworte".into(),
            })
        }
    }
}

/// Für die Vorschau und Tests: eine rohe Antwort des Modells verarbeiten, ohne Netz und Protokoll.
pub fn antwort_verarbeiten(h: &Haushalt, heute: Tag, text: &str, roh: &str) -> Ergebnis<Antwort> {
    let schritte = vec![
        schritt("Eingabe gelesen"),
        schritt("Die KI hat geantwortet"),
    ];
    let gelesen = match crate::ki::antwort::json_finden(roh) {
        Some(json) => aus_json(h, heute, text, &json, &|t| t.to_string())?,
        None => Err(vec!["Die Antwort enthält kein JSON.".to_string()]),
    };
    match gelesen {
        Ok(v) => antwort(h, heute, v, "ki", schritte),
        Err(_) => {
            let mut schritte = schritte;
            schritte.push(schritt("Die Antwort der KI war nicht verwertbar"));
            nach_stichworten(h, heute, text, schritte)
        }
    }
}

/// Übersetzt eine Eingabe in natürlicher Sprache in einen Befehl: mit KI (ein Befehl aus der
/// Liste, streng geprüft) oder nach Stichworten. Ändert nichts außer dem KI-Protokoll.
///
/// Gar nicht erst gefragt wird die KI, wenn die Eingabe eine Frage ist oder etwas verlangt, das
/// das Programm nie selbst tut – beides beantwortet der Assistent (`vorschlag` ist dann leer).
pub fn fragen(h: &Haushalt, heute: Tag, text: &str) -> Ergebnis<Antwort> {
    use crate::ki::protokoll::{self, Auftrag};
    use crate::ki::schwaerzen::{self, Fallback};
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte etwas eingeben, z. B. „Stand von Girokonto abgleichen: 1.250,00 €“.".into(),
        ));
    }
    if text.chars().count() > assistent::HOECHSTENS_ZEICHEN {
        return Err(Fehler::Ungueltig(format!(
            "Bitte kürzer fassen (höchstens {} Zeichen).",
            assistent::HOECHSTENS_ZEICHEN
        )));
    }
    let mut schritte = vec![schritt("Eingabe gelesen")];
    if assistent::nie_selbst(&text) || assistent::ist_frage(&text) {
        schritte.push(schritt("Eine Frage – weiter an den Assistenten"));
        return Ok(Antwort {
            vorschlag: None,
            vorschau: None,
            schritte,
            quelle: "stichworte".into(),
        });
    }
    if !crate::ki::erklaeren::bereit(h)? {
        return nach_stichworten(h, heute, &text, schritte);
    }
    let liste = schwaerzen::liste(h)?;
    let gs = schwaerzen::schwaerzen(&liste, &vorrat(h, heute, &text)?);
    if !gs.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            KI_AKTION,
            &gs.text,
            None,
            "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        schritte.push(schritt(
            "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen",
        ));
        return nach_stichworten(h, heute, &text, schritte);
    }
    let e = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            prompt: &crate::ki::prompts::fertig("befehl", &[]),
            text: &crate::ki::als_dokument(&gs.text),
            ungeschwaerzt: !gs.sicher,
            bezug: None,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(grund) => {
            schritte.push(schritt(grund.text()));
            return nach_stichworten(h, heute, &text, schritte);
        }
    };
    schritte.push(schritt("Die KI hat einen Befehl vorgeschlagen"));
    let json = match e.json.get("antwort").and_then(Value::as_str) {
        Some(t) => crate::ki::antwort::json_finden(t).unwrap_or(e.json.clone()),
        None => e.json.clone(),
    };
    let zurueck = |t: &str| liste.zurueck(t);
    match aus_json(h, heute, &text, &json, &zurueck)? {
        Ok(v) => {
            if !e.wiederverwendet {
                protokoll::hinweis_setzen(h, e.auftrag_id, "Befehl geprüft; nichts geändert.")?;
            }
            antwort(h, heute, v, "ki", schritte)
        }
        Err(_) => {
            if !e.wiederverwendet {
                protokoll::unbrauchbar(h, e.auftrag_id, "Kein prüfbarer Befehl in der Antwort.")?;
            }
            schritte.push(schritt("Die Antwort der KI war nicht verwertbar"));
            nach_stichworten(h, heute, &text, schritte)
        }
    }
}
