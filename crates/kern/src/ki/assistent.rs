//! Schritt 8 · A: der Assistent hinter „Suchen oder fragen …“ (Kopfleiste, Strg K).
//!
//! Eine Bitte („Lege einen Vertrag für die neue Handyrechnung an“, „Zeig mir die Tankkosten“, „Wann
//! ist die Kfz-Versicherung fällig?“, „Ordne alle Lidl-Buchungen Lebensmittel zu“) wird in **genau
//! eine Aktion aus einem festen Vorrat** übersetzt:
//!
//! | Aktion | Ergebnis |
//! |---|---|
//! | `seite` | Sprung an einen Ort des Programms |
//! | `auswertung` | Auswertung, vom Programm gerechnet (wie Überblick › Auswertungen) |
//! | `buchungen` | Buchungen mit Filter, Summe mit Rechenweg |
//! | `vertrag`, `planposten`, `ziel`, `kauf`, `regel` | das vorhandene Formular, vorausgefüllt |
//! | `faelligkeit`, `kontostand` | Antwort mit Zahlen aus dem Kern |
//! | `suchen` | die gewöhnliche Suche |
//! | `ablehnen` | Zahlungen, Kündigungen, Löschen: macht das Programm nie selbst |
//!
//! **Nichts wird hier geändert.** Gespeichert wird erst im Formular, auf Klick des Menschen.
//!
//! Die KI bekommt Frage und Vorrat (geschwärzt, keine Beträge des Haushalts) und antwortet mit
//! einem JSON-Objekt. Gelesen wird tolerant (Denk-Text, Sätze, Codeblock, fehlende Felder), dann
//! wird jede Angabe streng gegen den Vorrat geprüft; Unbekanntes wird verworfen und genannt.
//! **Beträge und Tage stammen nur aus der Frage des Menschen** ([`frage`]): Die KI darf unter
//! ihnen wählen, aber keine eigenen nennen. Ohne KI (oder bei unbrauchbarer Antwort) erkennt das
//! Programm einfache Stichworte ([`stichworte`]) – sie liefern dasselbe JSON und durchlaufen
//! dieselbe Prüfung.

mod frage;
mod stichworte;

use super::antwort;
use super::protokoll::{self, Auftrag};
use super::schwaerzen::{self, Fallback};
use super::{INHALT_REGEL, als_dokument};
use crate::ansicht;
use crate::auswertung::abfrage::{self, kategorie_finden};
use crate::auswertung::{self, AuswertungBuchungen, AuswertungErgebnis};
use crate::besitz::KaufEingabe;
use crate::datum::{self, Tag};
use crate::kategorien::regeln::{self, Regel, RegelArt};
use crate::kategorien::{self, Herkunft, Kategorie, enthaelt_woerter, normal};
use crate::plan::blatt::{self, PostenEingabe};
use crate::plan::kalender::Monat;
use crate::plan::ruecklagen::TopfArt;
use crate::plan::ruecklagen::ansicht::TopfEingabe;
use crate::plan::{self, Rhythmus, Richtung};
use crate::rechnen::Kennzahl;
use crate::vertraege::ansicht::VertragEingabe;
use crate::vertraege::{self, Vertrag, fristen};
use crate::{Cent, Ergebnis, Fehler, Haushalt};
use serde::Serialize;
use serde_json::{Map, Value, json};

/// Kennung im KI-Protokoll.
pub const KI_AKTION: &str = "assistent";
/// So lang darf eine Frage sein (Zeichen).
pub const HOECHSTENS_ZEICHEN: usize = 300;

// ── Ergebnis ────────────────────────────────────────────────────────────────

/// Ziel eines „→“-Knopfs (wie `springen` in der Oberfläche).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Sprung {
    /// „Vertrag ansehen →“
    pub text: String,
    pub seite: String,
    pub reiter: Option<String>,
    pub id: Option<i64>,
}

/// Eine vorbereitete Regel für das Formular „Neue Regel“; gezählt hat das Programm.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RegelVorlage {
    /// „gegenpartei“ oder „stichwort“
    pub art: String,
    pub muster: String,
    pub kategorie_id: Option<i64>,
    /// „Lebensmittel › Supermarkt“; leer ohne Kategorie.
    pub kategorie: String,
    /// „5 Buchungen passen; 4 bekämen die Kategorie, 1 ist von Hand zugeordnet und bleibt.“
    pub treffer_text: String,
}

/// Die eine Aktion aus dem festen Vorrat. Nichts davon ändert Daten.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Aktion {
    /// Die gewöhnliche Suche mit diesem Text.
    Suchen {
        text: String,
    },
    Seite {
        sprung: Sprung,
    },
    Auswertung {
        ergebnis: Box<AuswertungErgebnis>,
    },
    Buchungen {
        liste: Box<AuswertungBuchungen>,
    },
    Vertrag {
        eingabe: Box<VertragEingabe>,
    },
    Planposten {
        eingabe: Box<PostenEingabe>,
    },
    Ziel {
        eingabe: Box<TopfEingabe>,
    },
    Kauf {
        eingabe: Box<KaufEingabe>,
    },
    Regel {
        regel: RegelVorlage,
    },
    /// Eine Antwort in Sätzen; Zahlen als Kennzahlen mit Rechenweg (gleiche Namen wie anderswo).
    Antwort {
        saetze: Vec<String>,
        kennzahlen: Vec<Kennzahl>,
        sprung: Option<Sprung>,
    },
    /// Zahlungen, Kündigungen, Löschen: Das Programm führt so etwas nie selbst aus.
    Ablehnen {
        sprung: Option<Sprung>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct AssistentAntwort {
    pub frage: String,
    /// „ki“, „stichworte“ oder „vorschau“.
    pub quelle: String,
    /// Woher die Antwort kommt, in einem Satz.
    pub quelle_text: String,
    /// „Vertrag vorbereiten“, „Kfz-Versicherung“ …
    pub titel: String,
    pub text: String,
    /// „gut“, „info“ oder „achtung“.
    pub ton: String,
    /// Was erkannt wurde, in Klartext („Betrag: 19,99 € – aus Ihrer Frage“).
    pub verstanden: Vec<String>,
    /// Was die Prüfung verworfen hat, je ein Satz.
    pub verworfen: Vec<String>,
    /// Text des Hauptknopfs („Vertrag anlegen …“); fehlt, wenn die Antwort für sich steht.
    pub knopf: Option<String>,
    /// Review 4: `false`, wenn der Knopf nichts sofort bewirkt (Regel, deren Buchungen die Kategorie
    /// schon haben) – dann ist er umrandet statt rot.
    pub knopf_haupt: bool,
    pub aktion: Aktion,
}

/// Was die Eingabezeile beim Öffnen braucht.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct AssistentStand {
    pub ki_bereit: bool,
    /// Ein Satz unter der Eingabezeile: wer antwortet, und dass nichts ohne Klick geändert wird.
    pub hinweis: String,
    pub beispiele: Vec<String>,
    /// Beginnt die Eingabe mit einem dieser Wörter (oder endet sie mit „?“), ist sie eher eine Bitte
    /// als ein Suchbegriff: Dann steht „Fragen“ oben. Die Suche läuft trotzdem.
    pub signalwoerter: Vec<String>,
}

const SIGNALWOERTER: &[&str] = &[
    "wann",
    "wie",
    "was",
    "wo",
    "wer",
    "warum",
    "wieso",
    "welche",
    "welcher",
    "welches",
    "wieviel",
    "zeig",
    "zeige",
    "zeigt",
    "lege",
    "leg",
    "erstelle",
    "erstell",
    "ordne",
    "plane",
    "öffne",
    "geh",
    "gehe",
    "trage",
    "notiere",
    "merke",
    "neuer",
    "neue",
    "neues",
    "kündige",
    "überweise",
    "zahle",
    "bezahle",
    "lösche",
    "bitte",
    "kannst",
    "können",
    "könntest",
    "habe",
    "haben",
    "hab",
    "gib",
    "liste",
    "nenne",
    "sind",
    "ist",
    "spare",
    "sparen",
];

const BEISPIELE: &[&str] = &[
    "Wann ist die Kfz-Versicherung fällig?",
    "Zeig mir die Tankkosten",
    "Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat",
    "Ordne alle Lidl-Buchungen Lebensmittel zu",
];

/// Satz unter der Eingabezeile. `modell`: „lokales Modell“ oder der Name des Modells.
pub(crate) fn hinweis(bereit: bool, modell: &str) -> String {
    if bereit {
        format!(
            "Fragen übersetzt die KI ({modell}) in einen Vorschlag, gerechnet wird im Programm. Nichts wird ohne Ihren Klick geändert."
        )
    } else {
        "KI aus: Fragen erkennt das Programm an Stichworten. Nichts wird ohne Ihren Klick geändert."
            .into()
    }
}

/// Stand für die Eingabezeile.
pub fn stand(h: &Haushalt) -> Ergebnis<AssistentStand> {
    let bereit = super::erklaeren::bereit(h)?;
    let a = protokoll::anbindung(h)?;
    let modell = if a.lokal() {
        "lokales Modell".to_string()
    } else {
        a.modell.clone()
    };
    Ok(AssistentStand {
        ki_bereit: bereit,
        hinweis: hinweis(bereit, &modell),
        beispiele: BEISPIELE.iter().map(|b| b.to_string()).collect(),
        signalwoerter: SIGNALWOERTER.iter().map(|w| w.to_string()).collect(),
    })
}

// ── Orte im Programm ────────────────────────────────────────────────────────

/// (Kennung, Titel, Seite, Reiter, Stichwörter). Reiter wie in der Adresse (`?reiter=…`).
const ORTE: &[(&str, &str, &str, Option<&str>, &str)] = &[
    ("start", "Start", "start", None, "zu erledigen übersicht"),
    (
        "eingang",
        "Eingang",
        "eingang",
        None,
        "dokumente hochladen kontoauszug einlesen",
    ),
    (
        "auswertungen",
        "Auswertungen",
        "auswertungen",
        None,
        "diagramm dashboard",
    ),
    (
        "geld.konten",
        "Geld › Konten",
        "geld",
        Some("konten"),
        "kontostand konten",
    ),
    (
        "geld.buchungen",
        "Geld › Buchungen",
        "geld",
        Some("buchungen"),
        "umsätze buchungen",
    ),
    (
        "geld.vorschau",
        "Geld › Vorschau",
        "geld",
        Some("vorschau"),
        "prognose engpass liquidität",
    ),
    (
        "geld.monatsabschluss",
        "Geld › Monatsabschluss",
        "geld",
        Some("monatsabschluss"),
        "abschluss abgleich",
    ),
    (
        "plan.monatsblatt",
        "Plan › Monatsblatt",
        "plan",
        Some("monatsblatt"),
        "plan budget planposten",
    ),
    (
        "plan.ruecklagen",
        "Plan › Rücklagen",
        "plan",
        Some("rücklagen"),
        "rücklage töpfe",
    ),
    (
        "plan.was_waere_wenn",
        "Plan › Was wäre wenn",
        "plan",
        Some("was-wäre-wenn"),
        "szenario",
    ),
    (
        "plan.ziele",
        "Plan › Ziele",
        "plan",
        Some("ziele"),
        "sparziel notfallreserve vermögen",
    ),
    (
        "vertraege",
        "Verträge",
        "vertraege",
        None,
        "verträge versicherungen abos kredite",
    ),
    (
        "vertraege.vergleichen",
        "Verträge › Vergleichen",
        "vertraege",
        Some("vergleichen"),
        "tarif vergleich",
    ),
    (
        "vertraege.massnahmen",
        "Verträge › Maßnahmen",
        "vertraege",
        Some("maßnahmen"),
        "sondertilgung umschulden",
    ),
    (
        "vertraege.waechter",
        "Verträge › Wächter",
        "vertraege",
        Some("wächter"),
        "lastschrift preiserhöhung",
    ),
    (
        "vertraege.erstattungen",
        "Verträge › Erstattungen",
        "vertraege",
        Some("erstattungen"),
        "forderungen erstattung",
    ),
    (
        "besitz.gegenstaende",
        "Besitz › Gegenstände",
        "besitz",
        Some("gegenstände"),
        "garantie käufe",
    ),
    (
        "besitz.belege",
        "Besitz › Belege",
        "besitz",
        Some("belege"),
        "kassenbon rechnung",
    ),
    (
        "besitz.energie",
        "Besitz › Energie",
        "besitz",
        Some("energie"),
        "zähler strom gas wasser",
    ),
    (
        "besitz.nebenkosten",
        "Besitz › Nebenkosten",
        "besitz",
        Some("nebenkosten"),
        "nebenkostenabrechnung",
    ),
    (
        "steuern.steuermappe",
        "Steuern › Steuermappe",
        "steuern",
        Some("steuermappe"),
        "steuer",
    ),
    (
        "steuern.betriebe",
        "Steuern › Betriebe",
        "steuern",
        Some("betriebe"),
        "eür betrieb",
    ),
    (
        "steuern.uebergabe",
        "Steuern › Übergabe an WISO",
        "steuern",
        Some("übergabe-an-wiso"),
        "wiso",
    ),
    (
        "system.ki",
        "System › KI und Automatik",
        "ki",
        None,
        "ki automatik protokoll",
    ),
    (
        "system.anbindungen",
        "System › Anbindungen",
        "ki",
        Some("anbindungen"),
        "paperless ordner modell",
    ),
    (
        "system.haushalt",
        "System › Haushalt",
        "einstellungen",
        Some("haushalt"),
        "personen",
    ),
    (
        "system.konten",
        "System › Konten und Banken",
        "einstellungen",
        Some("konten-und-banken"),
        "bank iban",
    ),
    (
        "system.kategorien",
        "System › Kategorien und Regeln",
        "einstellungen",
        Some("kategorien-und-regeln"),
        "kategorien regeln",
    ),
    (
        "system.berechnung",
        "System › Berechnung",
        "einstellungen",
        Some("berechnung"),
        "einstellungen",
    ),
    (
        "system.sicherung",
        "System › Daten und Sicherung",
        "einstellungen",
        Some("daten-und-sicherung"),
        "sicherung backup update",
    ),
    ("hilfe", "Hilfe", "hilfe", None, "hilfe"),
];

fn ort_finden(
    wert: &str,
) -> Option<&'static (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    &'static str,
)> {
    let n = normal(wert);
    if n.is_empty() {
        return None;
    }
    ORTE.iter()
        .find(|o| o.0 == wert.trim())
        .or_else(|| ORTE.iter().find(|o| normal(o.1) == n))
        .or_else(|| {
            ORTE.iter().find(|o| {
                normal(o.1)
                    .rsplit(' ')
                    .next()
                    .is_some_and(|letztes| letztes == n)
                    || normal(o.1).ends_with(&format!(" {n}"))
            })
        })
}

fn sprung_zu(o: &(&str, &str, &str, Option<&str>, &str)) -> Sprung {
    Sprung {
        text: format!("{} öffnen →", o.1),
        seite: o.2.into(),
        reiter: o.3.map(str::to_string),
        id: None,
    }
}

// ── Prüfen: JSON (von der KI oder aus Stichworten) → Aktion ─────────────────

fn text_von(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
    .filter(|s| !s.is_empty() && s != "null")
}

fn sauber(t: &str, hoechstens: usize) -> String {
    t.chars()
        .filter(|c| !c.is_control())
        .take(hoechstens)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Felder einer Antwort: oberste Ebene, dazu ein verschachteltes Objekt unter `aktion`,
/// `felder`, `parameter` oder `daten` (kleine Modelle verschachteln gern).
fn felder(v: &Value) -> Map<String, Value> {
    let mut m = v.as_object().cloned().unwrap_or_default();
    for innen in [
        "aktion",
        "action",
        "felder",
        "parameter",
        "daten",
        "werte",
        "args",
    ] {
        if let Some(Value::Object(o)) = v.get(innen) {
            for (k, w) in o {
                m.entry(k.clone()).or_insert_with(|| w.clone());
            }
        }
    }
    m
}

fn aktion_name(v: &Value) -> Option<String> {
    let roh = ["aktion", "action", "typ", "art_der_aktion", "intent"]
        .iter()
        .find_map(|k| match v.get(*k) {
            Some(Value::Object(o)) => o
                .get("art")
                .or(o.get("name"))
                .or(o.get("typ"))
                .and_then(text_von),
            Some(x) => text_von(x),
            None => None,
        })?;
    let n = normal(&roh).replace(' ', "_");
    let n = n
        .trim_end_matches("_vorbereiten")
        .trim_end_matches("_anlegen")
        .trim_end_matches("_zeigen")
        .trim_end_matches("_beantworten");
    Some(
        match n {
            "auswertung" | "auswerten" | "diagramm" | "analyse" => "auswertung",
            "buchungen" | "buchungen_filtern" | "filtern" | "liste" | "umsaetze" | "umsätze" => {
                "buchungen"
            }
            "seite" | "navigieren" | "oeffnen" | "öffnen" | "ort" | "gehe_zu" => "seite",
            "vertrag" => "vertrag",
            "planposten" | "plan" | "posten" => "planposten",
            "ziel" | "sparziel" | "ruecklage" | "rücklage" => "ziel",
            "kauf" | "gegenstand" | "besitz" => "kauf",
            "regel" | "kategorie_regel" | "zuordnen" => "regel",
            "faelligkeit" | "fälligkeit" | "faellig" | "fällig" | "frage" => "faelligkeit",
            "kontostand" | "guthaben" => "kontostand",
            "suchen" | "suche" => "suchen",
            "ablehnen" | "nicht_erlaubt" | "verboten" => "ablehnen",
            andere => return Some(andere.to_string()),
        }
        .to_string(),
    )
}

/// Steht `wort` (schon `normal`) als ganzes Wort in `frage` (schon `normal`)? Eine Endung der
/// Beugung (s, es, n, en, e) darf in der Frage dranhängen: „Tom“ passt zu „Toms“, „Fernseher“ zu
/// „Fernsehers“ – „Hand“ aber nicht zu „Handyrechnung“.
fn wort_in(frage: &str, wort: &str) -> bool {
    frage.split(' ').any(|w| {
        w == wort
            || w.strip_prefix(wort)
                .is_some_and(|rest| ["s", "es", "n", "en", "e"].contains(&rest))
    })
}

/// Steht der Name in der Frage – als ganze Wörter? Wörter unter 3 Zeichen zählen nur mit, wenn der
/// Name aus nichts anderem besteht („O2“, „1&1“): dann muss er als Ganzes dastehen.
fn in_frage(frage: &str, t: &str) -> bool {
    let f = normal(frage);
    let n = normal(t);
    if n.is_empty() {
        return false;
    }
    if enthaelt_woerter(&f, &n) {
        return true;
    }
    let lange: Vec<&str> = n.split(' ').filter(|w| w.chars().count() >= 3).collect();
    !lange.is_empty() && lange.iter().all(|w| wort_in(&f, w))
}

/// Alles, was eine Prüfung braucht, und was sie unterwegs erkennt oder verwirft.
struct Pruefung<'a> {
    h: &'a Haushalt,
    heute: Tag,
    frage: &'a str,
    zurueck: &'a dyn Fn(&str) -> String,
    f: Map<String, Value>,
    betraege: Vec<Cent>,
    tage: Vec<Tag>,
    verstanden: Vec<String>,
    verworfen: Vec<String>,
}

impl Pruefung<'_> {
    fn text(&self, namen: &[&str], hoechstens: usize) -> Option<String> {
        namen
            .iter()
            .find_map(|n| self.f.get(*n).and_then(text_von))
            .map(|t| sauber(&(self.zurueck)(&t), hoechstens))
            .filter(|t| !t.is_empty())
    }

    /// Steht der Text (als Wörter) in der Frage? Gegen erfundene Namen und Händler.
    fn in_frage(&self, t: &str) -> bool {
        in_frage(self.frage, t)
    }

    /// Nennt die Frage wenigstens ein Wort dieses Namens (z. B. „Tagesgeld“ für „Tagesgeld Lena“)?
    fn genannt(&self, name: &str) -> bool {
        let f = normal(self.frage);
        let n = normal(name);
        enthaelt_woerter(&f, &n)
            || n.split(' ')
                .any(|w| w.chars().count() >= 3 && wort_in(&f, w))
    }

    /// Konto für ein vorbereitetes Formular: nur, wenn die Frage es nennt; sonst `standard` (gleich,
    /// ob die KI eines gewählt hat oder die Stichworte keines) – gekennzeichnet zum Prüfen.
    fn konto_vorbelegen(
        &mut self,
        standard: impl FnOnce(&Self) -> Ergebnis<(i64, String)>,
    ) -> Ergebnis<(i64, String)> {
        match self.konto(&["konto"])? {
            Some(k) if self.genannt(&k.1) => {
                self.verstanden.push(format!("Konto: {}", k.1));
                Ok(k)
            }
            _ => {
                let k = standard(self)?;
                self.verstanden
                    .push(format!("Konto: {} – vorbelegt, bitte prüfen", k.1));
                Ok(k)
            }
        }
    }

    /// Name mit Kennzeichen, wenn die Frage ihn so nicht nennt (die KI hat ihn vorgeschlagen).
    fn name_verstanden(&mut self, was: &str, name: &str) {
        if name.is_empty() {
            return;
        }
        if self.genannt(name) {
            self.verstanden.push(format!("{was}: {name}"));
        } else {
            self.verstanden
                .push(format!("{was}: {name} – vorgeschlagen, bitte prüfen"));
        }
    }

    /// Ein Betrag – nur einer, der in der Frage steht. „b2“ wählt den zweiten.
    fn betrag(&mut self, namen: &[&str], was: &str) -> Option<Cent> {
        let einziger = (self.betraege.len() == 1).then(|| self.betraege[0]);
        let Some(t) = self.text(namen, 40) else {
            return einziger;
        };
        let gewaehlt = match t
            .strip_prefix(['b', 'B'])
            .and_then(|n| n.trim().parse::<usize>().ok())
        {
            Some(nr) => nr
                .checked_sub(1)
                .and_then(|i| self.betraege.get(i))
                .copied(),
            None => {
                crate::erfassen::betrag_lesen(t.trim_end_matches(|c: char| !c.is_ascii_digit()))
                    .ok()
            }
        };
        match gewaehlt {
            Some(c) if self.betraege.contains(&c) => Some(c),
            Some(c) => {
                self.verworfen.push(format!(
                    "{was} {} steht nicht in Ihrer Frage und wurde nicht übernommen – Beträge kommen nur von Ihnen.",
                    c.anzeigen()
                ));
                einziger
            }
            None => einziger,
        }
    }

    /// Ein Tag – nur einer, der in der Frage steht („d1“ wählt den ersten).
    fn tag(&mut self, namen: &[&str], was: &str) -> Option<Tag> {
        let einziger = (self.tage.len() == 1).then(|| self.tage[0]);
        let Some(t) = self.text(namen, 40) else {
            return einziger;
        };
        let gewaehlt = match t
            .strip_prefix(['d', 'D'])
            .and_then(|n| n.trim().parse::<usize>().ok())
        {
            Some(nr) => nr.checked_sub(1).and_then(|i| self.tage.get(i)).copied(),
            None => datum::lesen(&t),
        };
        match gewaehlt {
            Some(d) if self.tage.contains(&d) => Some(d),
            Some(d) => {
                self.verworfen.push(format!(
                    "{was} {} steht nicht in Ihrer Frage und wurde nicht übernommen.",
                    datum::anzeigen(d)
                ));
                einziger
            }
            None => einziger,
        }
    }

    fn rhythmus(&mut self, namen: &[&str]) -> Option<Rhythmus> {
        let aus_frage = frage::rhythmus(self.frage);
        match self.text(namen, 30) {
            Some(t) => {
                let n = normal(&t).replace(['ä'], "ae");
                let r = Rhythmus::ALLE
                    .into_iter()
                    .find(|r| r.als_text() == n || normal(r.wahl_text()) == normal(&t));
                match r.or_else(|| frage::rhythmus(&t)) {
                    Some(r) => Some(r),
                    None => {
                        self.verworfen
                            .push(format!("„{t}“ ist kein Rhythmus des Programms."));
                        aus_frage
                    }
                }
            }
            None => aus_frage,
        }
    }

    fn konto(&mut self, namen: &[&str]) -> Ergebnis<Option<(i64, String)>> {
        let konten = blatt::auswahl(self.h)?.konten;
        let Some(t) = self.text(namen, 60) else {
            return Ok(None);
        };
        let id = t
            .trim_start_matches(['k', 'K'])
            .parse::<i64>()
            .ok()
            .filter(|_| t.len() <= 6);
        match konten
            .iter()
            .find(|k| Some(k.id) == id || normal(&k.name) == normal(&t))
        {
            Some(k) => Ok(Some((k.id, k.name.clone()))),
            None if ["alle", "alle konten"].contains(&normal(&t).as_str()) => Ok(None),
            None => {
                self.verworfen
                    .push(format!("Das Konto „{t}“ gibt es nicht."));
                Ok(None)
            }
        }
    }

    fn kategorie(&mut self, namen: &[&str], alle: &[Kategorie]) -> Option<Kategorie> {
        let t = self.text(namen, 80)?;
        let n = normal(&t);
        let gefunden = kategorie_finden(alle, &t)
            .or_else(|| alle.iter().find(|k| normal(&k.pfad) == n))
            .or_else(|| alle.iter().find(|k| normal(&k.name) == n))
            .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG));
        if gefunden.is_none() {
            self.verworfen
                .push(format!("Die Kategorie „{t}“ gibt es nicht."));
        }
        gefunden.cloned()
    }

    fn erstes_konto(&self) -> Ergebnis<(i64, String)> {
        blatt::auswahl(self.h)?
            .konten
            .into_iter()
            .next()
            .map(|k| (k.id, k.name))
            .ok_or_else(|| Fehler::Ungueltig("Es gibt noch kein Konto.".into()))
    }
}

/// Fertige Antwort ohne Quelle (die setzt der Aufrufer).
struct Teil {
    titel: String,
    text: String,
    ton: &'static str,
    knopf: Option<String>,
    /// Ist der Knopf der rote Hauptknopf? Nein, wenn er nichts sofort bewirkt (Regel ohne Treffer).
    knopf_haupt: bool,
    aktion: Aktion,
}

fn teil(
    titel: impl Into<String>,
    text: impl Into<String>,
    knopf: Option<&str>,
    aktion: Aktion,
) -> Option<Teil> {
    Some(Teil {
        titel: titel.into(),
        text: text.into(),
        ton: "gut",
        knopf: knopf.map(str::to_string),
        knopf_haupt: true,
        aktion,
    })
}

const FORMULAR_SATZ: &str =
    "Das Formular ist vorausgefüllt. Gespeichert wird erst, wenn Sie dort „Speichern“ wählen.";

fn betrag_verstanden(p: &mut Pruefung, was: &str, c: Option<Cent>) {
    match c {
        Some(c) => p
            .verstanden
            .push(format!("{was}: {} – aus Ihrer Frage", c.anzeigen())),
        None if p.betraege.len() > 1 => p.verstanden.push(format!(
            "{was}: bitte wählen – Ihre Frage nennt mehrere Beträge"
        )),
        None => p.verstanden.push(format!("{was}: bitte eintragen")),
    }
}

fn vertrag_art(t: &str) -> Option<vertraege::Art> {
    let n = normal(t);
    vertraege::Art::ALLE
        .into_iter()
        .find(|a| a.als_text() == n || normal(a.anzeige()) == n)
}

/// Art aus Wörtern der Frage (ohne KI).
fn art_raten(frage: &str) -> vertraege::Art {
    let n = normal(frage);
    let hat = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if hat(&["versicherung", "haftpflicht", "kasko"]) {
        vertraege::Art::Versicherung
    } else if hat(&["ratenkauf", "raten "]) {
        vertraege::Art::Ratenkauf
    } else if hat(&["kredit", "darlehen", "finanzierung"]) {
        vertraege::Art::Kredit
    } else if hat(&[
        "handy",
        "mobilfunk",
        "abo",
        "streaming",
        "zeitung",
        "mitgliedschaft",
        "verein",
        "fitness",
        "internet",
        "telefon",
        "dsl",
    ]) {
        vertraege::Art::Abo
    } else {
        vertraege::Art::Sonstiges
    }
}

fn vertrag_vorbereiten(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let art = match p.text(&["art", "vertragsart"], 30) {
        Some(t) => vertrag_art(&t).unwrap_or_else(|| {
            p.verworfen
                .push(format!("„{t}“ ist keine Vertragsart des Programms."));
            art_raten(p.frage)
        }),
        None => art_raten(p.frage),
    };
    let name = p
        .text(&["name", "bezeichnung", "titel"], 60)
        .or_else(|| frage::name_nach(p.frage, &["für", "vertrag", "versicherung"]))
        .or_else(|| frage::hauptwort(p.frage))
        .unwrap_or_default();
    let anbieter = match p.text(&["anbieter", "firma", "gegenpartei"], 60) {
        Some(a) if p.in_frage(&a) => a,
        Some(a) => {
            p.verworfen.push(format!(
                "Den Anbieter „{a}“ nennt Ihre Frage nicht; er wurde nicht übernommen."
            ));
            String::new()
        }
        None => String::new(),
    };
    let betrag = p.betrag(&["betrag", "rate", "preis"], "Der Betrag");
    let rhythmus = p.rhythmus(&["rhythmus", "wie_oft", "intervall"]);
    let erste = p.tag(
        &[
            "erste_zahlung",
            "erste_faelligkeit",
            "ab",
            "datum",
            "beginn",
        ],
        "Der Tag",
    );
    // Ohne genannten Tag bleibt das Feld leer (Pflichtangabe im Formular): eine erfundene erste
    // Zahlung „heute“ wäre sofort fällig und verfälschte die Vorschau.
    let erste = erste.or_else(|| naechster_tag_im_monat(p.frage, p.heute));
    p.verstanden.push(format!("Art: {}", art.anzeige()));
    p.name_verstanden("Name", &name);
    if !anbieter.is_empty() {
        p.verstanden.push(format!("Anbieter: {anbieter}"));
    }
    betrag_verstanden(p, "Betrag", betrag);
    p.verstanden.push(match rhythmus {
        Some(r) => format!("Wie oft: {}", r.wahl_text()),
        None => "Wie oft: jeden Monat – bitte prüfen".into(),
    });
    p.verstanden.push(match erste {
        Some(d) => format!("Erste Zahlung: {}", datum::anzeigen(d)),
        None => "Erste Zahlung: bitte eintragen – Ihre Frage nennt keinen Tag".into(),
    });
    let (konto_id, _) = p.konto_vorbelegen(Pruefung::erstes_konto)?;
    let eingabe = VertragEingabe {
        id: None,
        art,
        name,
        anbieter,
        anbieter_anschrift: String::new(),
        referenz: String::new(),
        konto_id,
        rhythmus: rhythmus.unwrap_or(Rhythmus::Monatlich),
        erste_faelligkeit: erste.map(datum::anzeigen).unwrap_or_default(),
        letzte_faelligkeit: String::new(),
        schlussrate: String::new(),
        darlehen: String::new(),
        rate: betrag.map(Cent::zahl).unwrap_or_default(),
        zins: String::new(),
        gebuehr: String::new(),
        bindung_bis: String::new(),
        bindung_fundstelle: String::new(),
        kondition_ab: String::new(),
        suchtext: String::new(),
        glaeubiger_id: String::new(),
        mandatsreferenz: String::new(),
        gegen_iban: String::new(),
        laufzeit_bis: String::new(),
        verlaengerung_monate: String::new(),
        kuendigungsfrist_zahl: String::new(),
        kuendigungsfrist_einheit: vertraege::Einheit::Monate,
        kuendigung_fundstelle: String::new(),
        plan: "neu".into(),
        planposten_id: None,
        dokumente: Vec::new(),
        notiz: String::new(),
        gruppe: String::new(),
    };
    Ok(teil(
        "Vertrag vorbereiten",
        FORMULAR_SATZ,
        Some("Vertrag anlegen …"),
        Aktion::Vertrag {
            eingabe: Box::new(eingabe),
        },
    ))
}

/// Ohne genannten Tag: „am 15.“ → der nächste 15. ab heute (heute zählt mit); sonst keiner.
fn naechster_tag_im_monat(frage: &str, heute: Tag) -> Option<Tag> {
    let t = frage::tag_im_monat(frage)?;
    let m = Monat::von(heute);
    let diesen = m.tag(t.min(m.tage()));
    Some(if diesen >= heute {
        diesen
    } else {
        let n = m.plus(1);
        n.tag(t.min(n.tage()))
    })
}

fn planposten_vorbereiten(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let alle = kategorien::alle(p.h)?;
    let n = normal(p.frage);
    let richtung = match p.text(&["richtung"], 20).map(|t| normal(&t)) {
        Some(t) if t.starts_with("einnahme") => Richtung::Einnahme,
        Some(t) if t.starts_with("ausgabe") => Richtung::Ausgabe,
        Some(t) => {
            p.verworfen
                .push(format!("„{t}“ ist keine Richtung (Einnahme oder Ausgabe)."));
            Richtung::Ausgabe
        }
        None if [
            "gehalt",
            "einnahme",
            "kindergeld",
            "bekomme",
            "bekommen",
            "lohn",
            "rente",
        ]
        .iter()
        .any(|w| n.contains(w)) =>
        {
            Richtung::Einnahme
        }
        None => Richtung::Ausgabe,
    };
    let art = match p.text(&["art"], 20).map(|t| normal(&t)) {
        Some(t) if t.contains("budget") => plan::Art::Budget,
        Some(t) if t.contains("fest") => plan::Art::Fest,
        Some(t) => {
            p.verworfen
                .push(format!("„{t}“ ist keine Art eines Planpostens."));
            plan::Art::Fest
        }
        None if n.contains("budget") => plan::Art::Budget,
        None => plan::Art::Fest,
    };
    let name = p
        .text(&["name", "bezeichnung", "titel"], 60)
        .or_else(|| frage::name_nach(p.frage, &["für", "planposten", "budget"]))
        .or_else(|| frage::hauptwort(p.frage))
        .unwrap_or_default();
    let betrag = p.betrag(&["betrag"], "Der Betrag");
    let rhythmus = p.rhythmus(&["rhythmus", "wie_oft"]);
    let ab = p.tag(&["ab", "beginn", "erste_zahlung", "datum"], "Der Tag");
    let tag = match p
        .f
        .get("tag")
        .or(p.f.get("faelligkeitstag"))
        .and_then(antwort::nummer)
    {
        Some(t) if (1..=31).contains(&t) && frage::tag_im_monat(p.frage) == Some(t as u8) => {
            Some(t as u8)
        }
        Some(t) => {
            p.verworfen.push(format!(
                "Den Tag {t}. nennt Ihre Frage nicht; er wurde nicht übernommen."
            ));
            frage::tag_im_monat(p.frage)
        }
        None => frage::tag_im_monat(p.frage),
    }
    .or(ab.map(|d| d.day()))
    .unwrap_or(1);
    let ab = ab.unwrap_or_else(|| Monat::von(p.heute).plus(1).tag(1));
    let kategorie = p.kategorie(&["kategorie"], &alle);
    p.verstanden.push(format!(
        "{}{}",
        match richtung {
            Richtung::Einnahme => "Einnahme",
            _ => "Ausgabe",
        },
        if art == plan::Art::Budget {
            " · Budget"
        } else {
            ""
        }
    ));
    p.name_verstanden("Name", &name);
    betrag_verstanden(p, "Betrag", betrag);
    p.verstanden.push(format!(
        "Wie oft: {}{}",
        rhythmus.unwrap_or(Rhythmus::Monatlich).wahl_text(),
        if rhythmus.is_none() {
            " – bitte prüfen"
        } else {
            ""
        }
    ));
    p.verstanden
        .push(format!("Am {tag}. · ab {}", datum::anzeigen(ab)));
    if let Some(k) = &kategorie {
        p.verstanden.push(format!("Kategorie: {}", k.pfad));
    }
    let (konto_id, _) = p.konto_vorbelegen(Pruefung::erstes_konto)?;
    let gehalt = richtung == Richtung::Einnahme && normal(&name).contains("gehalt");
    let eingabe = PostenEingabe {
        id: None,
        name,
        konto_id,
        gegenkonto_id: None,
        kategorie_id: kategorie.map(|k| k.id),
        richtung,
        art,
        betrag: betrag.map(Cent::zahl).unwrap_or_default(),
        rhythmus: rhythmus.unwrap_or(Rhythmus::Monatlich),
        faelligkeitstag: tag,
        ab: datum::anzeigen(ab),
        bis: String::new(),
        gehalt,
        person_id: None,
        suchtext: String::new(),
    };
    Ok(teil(
        "Planposten vorbereiten",
        FORMULAR_SATZ,
        Some("Planposten anlegen …"),
        Aktion::Planposten {
            eingabe: Box::new(eingabe),
        },
    ))
}

fn ziel_vorbereiten(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let name = p
        .text(&["name", "bezeichnung", "titel"], 60)
        .or_else(|| frage::name_nach(p.frage, &["für", "ziel", "sparziel"]))
        .or_else(|| frage::hauptwort(p.frage))
        .unwrap_or_default();
    let art = match p.text(&["art"], 30) {
        Some(t) => match TopfArt::ALLE
            .into_iter()
            .find(|a| a.als_text() == normal(&t) || normal(a.anzeige()) == normal(&t))
        {
            Some(a) => a,
            None => {
                p.verworfen
                    .push(format!("„{t}“ ist keine Art einer Rücklage."));
                TopfArt::Sonstiges
            }
        },
        None => {
            let n = normal(&format!("{name} {}", p.frage));
            if n.contains("urlaub") || n.contains("reise") {
                TopfArt::Urlaub
            } else if n.contains("notfall") || n.contains("notgroschen") {
                TopfArt::Notfall
            } else if n.contains("reparatur") {
                TopfArt::Reparatur
            } else if !name.is_empty() {
                TopfArt::Anschaffung
            } else {
                TopfArt::Sonstiges
            }
        }
    };
    let betrag = p.betrag(&["betrag", "ziel", "zielbetrag"], "Der Zielbetrag");
    let bis = p.tag(&["bis", "faellig", "zieldatum", "datum"], "Der Tag");
    p.verstanden.push(format!("Art: {}", art.anzeige()));
    p.name_verstanden("Name", &name);
    betrag_verstanden(p, "Ziel", betrag);
    p.verstanden.push(match bis {
        Some(d) => format!("Bis: {}", datum::anzeigen(d)),
        None => "Bis: ohne Termin".into(),
    });
    // Ein Sparziel liegt meist auf dem Tagesgeld.
    let konto = p.konto_vorbelegen(|p| {
        let tagesgeld: Option<(i64, String)> = p
            .h
            .conn
            .query_row(
                "SELECT id, name FROM konto WHERE aktiv = 1 AND art = 'tagesgeld' ORDER BY sortierung, id LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        match tagesgeld {
            Some(k) => Ok(k),
            None => p.erstes_konto(),
        }
    })?;
    let eingabe = TopfEingabe {
        id: None,
        name,
        art: art.als_text().into(),
        konto_id: konto.0,
        ziel: betrag.map(Cent::zahl).unwrap_or_default(),
        faellig: bis.map(datum::anzeigen).unwrap_or_default(),
        zufuehrung: String::new(),
        zufuehrung_tag: 1,
        planposten_id: None,
        reserviert: String::new(),
    };
    Ok(teil(
        "Sparziel vorbereiten",
        format!(
            "{FORMULAR_SATZ} Ein Sparziel ist eine Rücklage mit Zielbetrag; es erscheint unter Plan › Ziele."
        ),
        Some("Sparziel anlegen …"),
        Aktion::Ziel {
            eingabe: Box::new(eingabe),
        },
    ))
}

fn kauf_vorbereiten(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let name = p
        .text(&["name", "gegenstand", "bezeichnung"], 60)
        .or_else(|| frage::name_nach(p.frage, &["kauf", "gekauft", "gegenstand", "für"]))
        .or_else(|| frage::hauptwort(p.frage))
        .unwrap_or_default();
    let haendler = match p.text(&["haendler", "händler", "anbieter", "laden"], 60) {
        Some(a) if p.in_frage(&a) => a,
        Some(a) => {
            p.verworfen.push(format!(
                "Den Händler „{a}“ nennt Ihre Frage nicht; er wurde nicht übernommen."
            ));
            String::new()
        }
        None => String::new(),
    };
    let preis = p.betrag(&["preis", "betrag"], "Der Preis");
    // Ohne genannten Tag bleibt das Kaufdatum leer (Pflichtangabe im Formular).
    let tag = p.tag(&["datum", "kaufdatum"], "Der Tag");
    let garantie = frage::garantie_monate(p.frage);
    p.name_verstanden("Gegenstand", &name);
    if !haendler.is_empty() {
        p.verstanden.push(format!("Händler: {haendler}"));
    }
    betrag_verstanden(p, "Preis", preis);
    p.verstanden.push(match tag {
        Some(t) => format!("Gekauft am {}", datum::anzeigen(t)),
        None => "Gekauft am: bitte eintragen".into(),
    });
    if let Some(g) = garantie {
        p.verstanden.push(format!("Garantie: {g} Monate"));
    }
    let eingabe = KaufEingabe {
        id: None,
        name,
        haendler,
        kaufdatum: tag.map(datum::anzeigen).unwrap_or_default(),
        lieferdatum: String::new(),
        preis: preis.map(Cent::zahl).unwrap_or_default(),
        online: normal(p.frage).contains("online"),
        betrieb: false,
        seriennummer: String::new(),
        garantie_monate: garantie.map(|g| g.to_string()).unwrap_or_default(),
        notiz: String::new(),
    };
    Ok(teil(
        "Kauf vorbereiten",
        FORMULAR_SATZ,
        Some("Kauf erfassen …"),
        Aktion::Kauf {
            eingabe: Box::new(eingabe),
        },
    ))
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

fn regel_vorbereiten(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let alle = kategorien::alle(p.h)?;
    let muster = match p.text(
        &[
            "muster",
            "gegenpartei",
            "haendler",
            "händler",
            "text",
            "wort",
        ],
        60,
    ) {
        Some(m) if p.in_frage(&m) && normal(&m).chars().count() >= 2 => m,
        Some(m) => {
            p.verworfen.push(format!(
                "„{m}“ steht nicht in Ihrer Frage; die Regel braucht ein Wort aus Ihrer Bitte."
            ));
            String::new()
        }
        None => String::new(),
    };
    let kategorie = p.kategorie(&["kategorie", "ziel"], &alle);
    let umsaetze = kategorien::umsaetze(p.h, "u.gegenbuchung_id IS NULL", &[])?;
    let art = match p.text(&["art", "regelart"], 20).map(|t| normal(&t)) {
        Some(t) if t.starts_with("stich") || t.contains("text") => RegelArt::Stichwort,
        Some(t) if t.starts_with("gegen") => RegelArt::Gegenpartei,
        _ => {
            // Passt das Muster auf eine Gegenpartei, gilt die Regel für sie; sonst für Text.
            let m = normal(&muster);
            if !m.is_empty()
                && umsaetze
                    .iter()
                    .any(|u| enthaelt_woerter(&normal(&u.gegenpartei), &m))
            {
                RegelArt::Gegenpartei
            } else {
                RegelArt::Stichwort
            }
        }
    };
    let mut ohne_wirkung = false;
    let treffer_text = if muster.is_empty() {
        "Bitte das Wort eintragen, an dem die Buchungen zu erkennen sind.".to_string()
    } else {
        let probe = Regel {
            id: 0,
            art,
            muster: muster.clone(),
            kategorie_id: kategorie.as_ref().map_or(0, |k| k.id),
            vorrang: 0,
            aktiv: true,
            herkunft_text: String::new(),
        };
        let passend: Vec<&kategorien::Umsatz> = umsaetze
            .iter()
            .filter(|u| regeln::passt(&probe, u))
            .collect();
        let bleiben = passend
            .iter()
            .filter(|u| u.aufgeteilt || !Herkunft::regel_darf_ersetzen(u.herkunft))
            .count();
        let schon = passend
            .iter()
            .filter(|u| {
                !(u.aufgeteilt || !Herkunft::regel_darf_ersetzen(u.herkunft))
                    && kategorie
                        .as_ref()
                        .is_some_and(|k| u.kategorie_id == Some(k.id))
            })
            .count();
        let neu = passend.len() - bleiben - schon;
        ohne_wirkung = kategorie.is_some() && !passend.is_empty() && neu == 0;
        if passend.is_empty() {
            format!("Bisher passt keine Buchung auf „{muster}“; die Regel gilt für künftige.")
        } else if ohne_wirkung && bleiben == 0 {
            format!(
                "{} die Kategorie schon; die Regel wirkt nur für künftige.",
                if schon == 1 {
                    "Die eine passende Buchung hat".to_string()
                } else {
                    format!("Alle {schon} passenden Buchungen haben")
                }
            )
        } else {
            let mut teile = vec![format!(
                "{} {}",
                mehrzahl(passend.len(), "Buchung", "Buchungen"),
                if passend.len() == 1 {
                    "passt"
                } else {
                    "passen"
                }
            )];
            if kategorie.is_some() && neu > 0 {
                teile.push(format!(
                    "{neu} {} die Kategorie",
                    if neu == 1 { "bekäme" } else { "bekämen" }
                ));
            }
            if schon > 0 {
                teile.push(format!(
                    "{schon} {} sie schon",
                    if schon == 1 { "hat" } else { "haben" }
                ));
            }
            if bleiben > 0 {
                teile.push(format!(
                    "{bleiben} {} von Hand zugeordnet und {}",
                    if bleiben == 1 { "ist" } else { "sind" },
                    if bleiben == 1 { "bleibt" } else { "bleiben" }
                ));
            }
            let mut satz = format!("{}.", teile.join("; "));
            if ohne_wirkung {
                satz.push_str(" Die Regel wirkt nur für künftige Buchungen.");
            }
            satz
        }
    };
    let vorhanden = regeln::alle(p.h)?
        .into_iter()
        .find(|r| r.art == art && normal(&r.muster) == normal(&muster) && !muster.is_empty());
    if !muster.is_empty() {
        p.verstanden
            .push(format!("Wenn {} „{muster}“", art.anzeige()));
    }
    match &kategorie {
        Some(k) => p.verstanden.push(format!("dann Kategorie: {}", k.pfad)),
        None => p.verstanden.push("dann Kategorie: bitte wählen".into()),
    }
    if let Some(r) = vorhanden {
        let pfad = alle
            .iter()
            .find(|k| k.id == r.kategorie_id)
            .map(|k| k.pfad.clone())
            .unwrap_or_default();
        p.verworfen.push(format!(
            "Eine Regel „{} {}“ gibt es schon (→ {pfad}); eine zweite mit höherem Vorrang würde gewinnen.",
            r.art.anzeige(),
            r.muster
        ));
    }
    let regel = RegelVorlage {
        art: art.als_text().into(),
        muster,
        kategorie_id: kategorie.as_ref().map(|k| k.id),
        kategorie: kategorie.map(|k| k.pfad).unwrap_or_default(),
        treffer_text,
    };
    Ok(teil(
        "Regel vorbereiten",
        "Die Regel ist vorbereitet. Angelegt wird sie erst im Formular; von Hand zugeordnete Buchungen ändert eine Regel nie.",
        Some("Regel prüfen und anlegen …"),
        Aktion::Regel { regel },
    )
    .map(|t| Teil {
        knopf_haupt: !ohne_wirkung,
        ..t
    }))
}

/// Verträge, deren Name, Anbieter oder Erkennungstext in der Frage steht – der längste Treffer zuerst.
fn vertrag_in(text: &str, alle: &[Vertrag]) -> Option<Vertrag> {
    let f = format!(" {} ", normal(text));
    let mut beste: Option<(usize, &Vertrag)> = None;
    for v in alle {
        for name in [&v.name, &v.anbieter, &v.suchtext] {
            let n = normal(name);
            if n.chars().count() < 3 {
                continue;
            }
            // Ganzer Name, oder ohne Klammerzusatz („Kfz-Versicherung (jährlich)“).
            let kurz = normal(name.split('(').next().unwrap_or(name));
            let passt = f.contains(&format!(" {n} "))
                || (kurz.chars().count() >= 4 && f.contains(&format!(" {kurz} ")));
            if passt && beste.is_none_or(|(l, _)| kurz.len() > l) {
                beste = Some((kurz.len(), v));
            }
        }
    }
    beste.map(|(_, v)| v.clone())
}

fn faelligkeit(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let alle = vertraege::alle(p.h)?;
    let gewaehlt = match p.text(&["vertrag", "name"], 80) {
        Some(t) => {
            let id = t
                .trim_start_matches(['v', 'V'])
                .parse::<i64>()
                .ok()
                .filter(|_| t.len() <= 6);
            match alle
                .iter()
                .find(|v| Some(v.id) == id)
                .cloned()
                .or_else(|| vertrag_in(&t, &alle))
            {
                Some(v) => Some(v),
                None => {
                    p.verworfen
                        .push(format!("Einen Vertrag „{t}“ gibt es nicht."));
                    vertrag_in(p.frage, &alle)
                }
            }
        }
        None => vertrag_in(p.frage, &alle),
    };
    let Some(v) = gewaehlt else {
        return Ok(None);
    };
    let heute = p.heute;
    let mut saetze = Vec::new();
    match v.status {
        vertraege::Status::Laeuft => match v.naechster_termin(heute) {
            Some(t) => saetze.push(format!(
                "Nächste Zahlung: {}{} · {} ({}).",
                datum::anzeigen(t.datum),
                if t.datum == heute { " (heute)" } else { "" },
                t.soll.anzeigen(),
                v.rhythmus.wahl_text()
            )),
            None => saetze.push("Laut Vertrag ist keine Zahlung mehr offen.".into()),
        },
        vertraege::Status::Gekuendigt => saetze.push(match v.beendet_zum {
            Some(z) => format!("Der Vertrag ist gekündigt zum {}.", datum::anzeigen(z)),
            None => "Der Vertrag ist gekündigt.".into(),
        }),
        _ => saetze.push("Der Vertrag ist beendet.".into()),
    }
    if v.status == vertraege::Status::Laeuft
        && let Some((bis, ablauf, danach)) = fristen::naechste_kuendigung(&v, heute)
    {
        saetze.push(format!(
            "Kündigen bis {}{} zum {}{}.",
            datum::anzeigen(bis),
            if bis == heute { " (heute)" } else { "" },
            datum::anzeigen(ablauf),
            match danach {
                Some(d) => format!(" – sonst läuft er bis {}", datum::anzeigen(d)),
                None => String::new(),
            }
        ));
    }
    let konto: Option<String> =
        p.h.conn
            .query_row("SELECT name FROM konto WHERE id = ?1", [v.konto_id], |r| {
                r.get(0)
            })
            .ok();
    if let Some(k) = konto {
        saetze.push(format!("Abgebucht von: {k}."));
    }
    p.verstanden.push(format!("Vertrag: {}", v.name));
    Ok(Some(Teil {
        titel: v.name.clone(),
        text: "Aus den Angaben des Vertrags – die Rate rechnet das Programm nicht neu.".into(),
        ton: "gut",
        knopf: None,
        knopf_haupt: true,
        aktion: Aktion::Antwort {
            saetze,
            kennzahlen: Vec::new(),
            sprung: Some(Sprung {
                text: "Vertrag ansehen →".into(),
                seite: "vertraege".into(),
                reiter: None,
                id: Some(v.id),
            }),
        },
    }))
}

fn kontostand(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let k = ansicht::konten(p.h, p.heute)?;
    let gewaehlt = match p.konto(&["konto"])? {
        Some((id, _)) => k.konten.iter().find(|z| z.id == id),
        None => {
            // Ohne Angabe: ein Kontoname in der Frage?
            let f = format!(" {} ", normal(p.frage));
            k.konten
                .iter()
                .filter(|z| f.contains(&format!(" {} ", normal(&z.name))))
                .max_by_key(|z| z.name.len())
        }
    };
    let mut saetze = Vec::new();
    let kennzahlen = match gewaehlt {
        Some(z) => {
            p.verstanden.push(format!("Konto: {}", z.name));
            let satz = format!("Datenstand: {}", z.aktualitaet);
            saetze.push(if satz.ends_with('.') {
                satz
            } else {
                format!("{satz}.")
            });
            if let Some(e) = &z.erklaerung {
                saetze.push(e.clone());
            }
            vec![Kennzahl {
                schluessel: z.stand_schluessel.clone(),
                titel: z.name.clone(),
                betrag: z.stand.clone(),
                rechenweg: z.rechenweg.clone(),
                untertitel: None,
            }]
        }
        None => {
            p.verstanden.push("Alle Konten".into());
            let vorlaeufig: Vec<&str> = k
                .konten
                .iter()
                .filter(|z| z.zustand == "achtung")
                .map(|z| z.name.as_str())
                .collect();
            if !vorlaeufig.is_empty() {
                saetze.push(format!(
                    "Vorläufig: {} – dort fehlt ein aktueller Kontoauszug.",
                    vorlaeufig.join(", ")
                ));
            }
            vec![k.summe.clone()]
        }
    };
    Ok(Some(Teil {
        titel: "Kontostand".into(),
        text: "Gerechnet vom Programm – ein Klick auf die Zahl zeigt den Rechenweg.".into(),
        ton: "gut",
        knopf: None,
        knopf_haupt: true,
        aktion: Aktion::Antwort {
            saetze,
            kennzahlen,
            sprung: Some(Sprung {
                text: "Konten ansehen →".into(),
                seite: "geld".into(),
                reiter: Some("konten".into()),
                id: gewaehlt.map(|z| z.id),
            }),
        },
    }))
}

/// Auswertung: die Felder sind die einer Abfrage ([`super::auswerten::abfrage_aus_json`]).
fn auswertung_zeigen(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let mut v = Value::Object(p.f.clone());
    if v.get("kennzahl").is_none() {
        v["kennzahl"] = json!("ausgaben");
    }
    let zurueck = p.zurueck;
    let Some((a, verworfen, titel)) =
        super::auswerten::abfrage_aus_json(p.h, p.heute, &v, zurueck)?
    else {
        return Ok(None);
    };
    p.verworfen.extend(verworfen);
    let ergebnis = match auswertung::rechnen(p.h, p.heute, &a) {
        Ok(e) => e,
        Err(Fehler::Ungueltig(t)) => {
            p.verworfen.push(t);
            return Ok(None);
        }
        Err(f) => return Err(f),
    };
    p.verstanden
        .extend(ergebnis.chips.iter().map(|c| c.text.clone()));
    let titel = titel
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| ergebnis.titel.clone());
    Ok(teil(
        titel,
        "Gerechnet vom Programm; ein Klick auf einen Wert zeigt die Buchungen dahinter.",
        None,
        Aktion::Auswertung {
            ergebnis: Box::new(ergebnis),
        },
    ))
}

fn buchungen_zeigen(p: &mut Pruefung) -> Ergebnis<Option<Teil>> {
    let mut v = Value::Object(p.f.clone());
    let richtung = p
        .text(&["richtung"], 20)
        .map(|t| normal(&t))
        .unwrap_or_default();
    // Ohne Angabe: Ausgaben (das Häufigste); „alle“ zeigt Ein- und Ausgänge als Überschuss.
    let einnahmen = ["gehalt", "einnahme", "eingang", "eingänge", "gutschrift"]
        .iter()
        .any(|w| normal(p.frage).contains(w));
    v["kennzahl"] = json!(
        if richtung.starts_with("einnahme") || (richtung.is_empty() && einnahmen) {
            "einnahmen"
        } else if richtung.starts_with("alle") || richtung.contains("beide") {
            "ueberschuss"
        } else {
            "ausgaben"
        }
    );
    v["gruppe"] = json!("gesamt");
    v["aufteilung"] = Value::Null;
    if let Some(t) = p.text(
        &["text", "gegenpartei", "haendler", "händler", "suchtext"],
        80,
    ) {
        if p.in_frage(&t) {
            v["text"] = json!(t);
        } else {
            p.verworfen.push(format!(
                "„{t}“ steht nicht in Ihrer Frage; danach wird nicht gefiltert."
            ));
            v["text"] = json!("");
        }
    }
    let zurueck = p.zurueck;
    let Some((a, verworfen, _)) = super::auswerten::abfrage_aus_json(p.h, p.heute, &v, zurueck)?
    else {
        return Ok(None);
    };
    p.verworfen.extend(verworfen);
    let ergebnis = match auswertung::rechnen(p.h, p.heute, &a) {
        Ok(e) => e,
        Err(Fehler::Ungueltig(t)) => {
            p.verworfen.push(t);
            return Ok(None);
        }
        Err(f) => return Err(f),
    };
    p.verstanden
        .extend(ergebnis.chips.iter().map(|c| c.text.clone()));
    let Some(spalte) = ergebnis.spalten.first() else {
        return Ok(Some(Teil {
            titel: "Buchungen".into(),
            text: ergebnis
                .leer
                .clone()
                .unwrap_or_else(|| "Dazu gibt es keine Buchungen.".into()),
            ton: "info",
            knopf: None,
            knopf_haupt: true,
            aktion: Aktion::Suchen {
                text: a.text.clone(),
            },
        }));
    };
    let liste = auswertung::buchungen(p.h, p.heute, &a, &spalte.schluessel.clone(), "")?;
    Ok(teil(
        "Buchungen",
        "Die Summe rechnet das Programm wie in Geld › Buchungen; eine Zeile öffnet die Buchung.",
        None,
        Aktion::Buchungen {
            liste: Box::new(liste),
        },
    ))
}

fn seite_oeffnen(p: &mut Pruefung) -> Option<Teil> {
    let t = p.text(&["ziel", "ort", "seite", "kennung"], 60)?;
    match ort_finden(&t) {
        Some(o) => {
            p.verstanden.push(format!("Ort: {}", o.1));
            teil(
                o.1,
                "Diese Seite öffnet sich mit einem Klick.",
                Some(&format!("{} öffnen →", o.1)),
                Aktion::Seite {
                    sprung: sprung_zu(o),
                },
            )
        }
        None => {
            p.verworfen
                .push(format!("Den Ort „{t}“ gibt es im Programm nicht."));
            None
        }
    }
}

/// Art der Bitte, die das Programm nie selbst ausführt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verboten {
    Zahlung,
    Kuendigung,
    Loeschen,
    Steuer,
}

const FRAGEWOERTER: &[&str] = &[
    "wann", "wie", "was", "wo", "welche", "welcher", "welches", "warum", "wieso", "wieviel", "bis",
    "wer",
];

/// Erkennt Bitten, etwas auszuführen, das das Programm nie selbst tut. Fragen dazu („Wann muss ich
/// kündigen?“, „Was habe ich überwiesen?“) sind keine solche Bitte.
fn verboten(frage: &str) -> Option<Verboten> {
    let n = normal(frage);
    let woerter: Vec<&str> = n.split(' ').collect();
    let erstes = woerter
        .iter()
        .find(|w| !["bitte", "jetzt", "sofort", "mal", "doch"].contains(w))
        .copied()
        .unwrap_or_default();
    if FRAGEWOERTER.contains(&erstes) {
        return None;
    }
    let hat = |stamm: &[&str]| {
        woerter
            .iter()
            .any(|w| stamm.iter().any(|s| w.starts_with(s)))
    };
    if hat(&["kündig", "storn", "widerruf"]) {
        return Some(Verboten::Kuendigung);
    }
    if hat(&["überweis", "bezahl"])
        || ["zahle", "zahl", "sende", "schicke"].contains(&erstes)
            && hat(&["zahl", "geld", "euro", "miete", "rechnung"])
        || erstes == "zahle"
    {
        return Some(Verboten::Zahlung);
    }
    if ["lösche", "lösch", "entferne"].contains(&erstes) || hat(&["löschen"]) {
        return Some(Verboten::Loeschen);
    }
    if n.contains("steuer")
        && hat(&[
            "abgeben",
            "abschicken",
            "einreichen",
            "senden",
            "übermitteln",
        ])
    {
        return Some(Verboten::Steuer);
    }
    None
}

fn ablehnen(h: &Haushalt, frage: &str, art: Verboten) -> Ergebnis<Teil> {
    let (text, sprung) = match art {
        Verboten::Kuendigung => {
            let v = vertrag_in(frage, &vertraege::alle(h)?);
            (
                "Kündigen löst das Programm nie selbst aus. Es formuliert höchstens ein Kündigungsschreiben beim Vertrag – abschicken tun Sie es selbst.".to_string(),
                Some(match v {
                    Some(v) => Sprung {
                        text: format!("Vertrag „{}“ ansehen →", v.name),
                        seite: "vertraege".into(),
                        reiter: None,
                        id: Some(v.id),
                    },
                    None => Sprung {
                        text: "Verträge öffnen →".into(),
                        seite: "vertraege".into(),
                        reiter: None,
                        id: None,
                    },
                }),
            )
        }
        Verboten::Zahlung => (
            "Zahlungen und Überweisungen löst das Programm nie aus – das tun Sie selbst in Ihrer Bank. Planen lässt sich eine Zahlung im Monatsblatt.".to_string(),
            Some(Sprung {
                text: "Monatsblatt öffnen →".into(),
                seite: "plan".into(),
                reiter: Some("monatsblatt".into()),
                id: None,
            }),
        ),
        Verboten::Loeschen => (
            "Gelöscht wird nur von Hand an der jeweiligen Stelle, nie über den Assistenten.".to_string(),
            None,
        ),
        Verboten::Steuer => (
            "Eine Steuererklärung gibt das Programm nie selbst ab. Es stellt die Unterlagen für WISO zusammen; abgeben tun Sie selbst.".to_string(),
            Some(Sprung {
                text: "Übergabe an WISO öffnen →".into(),
                seite: "steuern".into(),
                reiter: Some("übergabe-an-wiso".into()),
                id: None,
            }),
        ),
    };
    Ok(Teil {
        titel: "Das macht das Programm nicht selbst".into(),
        text,
        ton: "achtung",
        knopf: None,
        knopf_haupt: true,
        aktion: Aktion::Ablehnen { sprung },
    })
}

/// Prüft eine Antwort (KI oder Stichworte) streng. `None`: keine brauchbare Aktion darin.
fn pruefen(
    h: &Haushalt,
    heute: Tag,
    frage: &str,
    json: &Value,
    zurueck: &dyn Fn(&str) -> String,
) -> Ergebnis<(Option<Teil>, Vec<String>, Vec<String>)> {
    let Some(name) = aktion_name(json) else {
        return Ok((
            None,
            Vec::new(),
            vec!["Die Antwort nennt keine Aktion.".into()],
        ));
    };
    let mut p = Pruefung {
        h,
        heute,
        frage,
        zurueck,
        f: felder(json),
        betraege: frage::betraege(frage),
        tage: frage::tage(frage, heute),
        verstanden: Vec::new(),
        verworfen: Vec::new(),
    };
    let ergebnis = match name.as_str() {
        "auswertung" => auswertung_zeigen(&mut p)?,
        "buchungen" => buchungen_zeigen(&mut p)?,
        "seite" => seite_oeffnen(&mut p),
        "vertrag" => vertrag_vorbereiten(&mut p)?,
        "planposten" => planposten_vorbereiten(&mut p)?,
        "ziel" => ziel_vorbereiten(&mut p)?,
        "kauf" => kauf_vorbereiten(&mut p)?,
        "regel" => regel_vorbereiten(&mut p)?,
        "faelligkeit" => faelligkeit(&mut p)?,
        "kontostand" => kontostand(&mut p)?,
        "suchen" => {
            let text = p
                .text(&["text", "suchtext", "begriff"], 80)
                .unwrap_or_else(|| frage.to_string());
            teil(
                "Suche",
                "Dazu passt am ehesten die Suche.",
                None,
                Aktion::Suchen { text },
            )
        }
        // Die KI meint, das Programm solle es nicht tun – den Satz schreibt das Programm selbst.
        "ablehnen" => Some(ablehnen(
            h,
            frage,
            verboten(frage).unwrap_or(Verboten::Zahlung),
        )?),
        andere => {
            p.verworfen.push(format!("Die Aktion „{andere}“ gibt es nicht; das Programm kann nur aus seinem festen Vorrat wählen."));
            None
        }
    };
    Ok((ergebnis, p.verstanden, p.verworfen))
}

// ── Anweisung und Vorrat für die KI ─────────────────────────────────────────

fn anweisung() -> String {
    format!(
        "Du bist der Assistent eines privaten Haushaltsbuchs. Du übersetzt eine Frage oder Bitte in GENAU EINE \
         Aktion aus einem festen Vorrat. Du führst nichts aus, rechnest nichts und nennst nie eigene Beträge oder \
         Daten: Beträge wählst du nur aus BETRAEGE (b1, b2 …), Tage nur aus TAGE (d1 …). {INHALT_REGEL} \
         Der Inhalt besteht aus HEUTE, FRAGE, BETRAEGE, TAGE und dem Vorrat: AKTIONEN, ORTE, KATEGORIEN, KONTEN, \
         PERSONEN, VERTRAEGE. Antworte ausschließlich mit einem JSON-Objekt, z. B. \
         {{\"aktion\": \"vertrag\", \"name\": \"Handy\", \"art\": \"abo\", \"betrag\": \"b1\", \"rhythmus\": \"monatlich\", \
         \"erste_zahlung\": \"d1\", \"konto\": \"k1\"}}. Felder, die die Frage nicht hergibt, lässt du weg. \
         Zahlungen, Überweisungen, Kündigungen, Löschen oder Steuer abgeben: aktion \"ablehnen\". \
         Beispiele: „Zeig mir die Tankkosten“ → {{\"aktion\": \"auswertung\", \"kennzahl\": \"ausgaben\", \"gruppe\": \
         \"monat\", \"kategorien\": [Kennung von Tanken]}}. „Wann ist die Kfz-Versicherung fällig?“ → \
         {{\"aktion\": \"faelligkeit\", \"vertrag\": \"v…\"}}. „Ordne alle Lidl-Buchungen Lebensmittel zu“ → \
         {{\"aktion\": \"regel\", \"muster\": \"Lidl\", \"kategorie\": Kennung von Lebensmittel}}. „Wo stelle ich die \
         Sicherung ein?“ → {{\"aktion\": \"seite\", \"ziel\": \"system.sicherung\"}}."
    )
}

const AKTIONEN: &str = "\
auswertung: Diagramm oder Summe. Felder wie eine Abfrage: kennzahl (ausgaben, einnahmen, einnahmen_ausgaben, ueberschuss, kontostand, barabhebungen), gruppe (kategorie, unterkategorie, monat, woche, gegenpartei, konto, person, gesamt), zeitraum (dieser_monat, letzter_monat, letzte_3_monate, letzte_6_monate, letzte_12_monate, dieses_jahr, letztes_jahr, JJJJ, JJJJ-MM), kategorien [Kennung], konto, person, text, darstellung, titel
buchungen: Buchungen auflisten. Felder: zeitraum, kategorien, text (Gegenpartei oder Wort aus der Frage), konto, person, richtung (ausgaben, einnahmen, alle)
seite: einen Ort öffnen. Feld: ziel (Kennung aus ORTE)
vertrag: Vertrag vorbereiten. Felder: name, anbieter (nur wenn in der Frage), art (kredit, ratenkauf, versicherung, abo, sonstiges), betrag (b…), rhythmus (monatlich, vierteljaehrlich, halbjaehrlich, jaehrlich, einmalig), erste_zahlung (d…), konto (k…)
planposten: geplante Einnahme oder Ausgabe. Felder: name, richtung (einnahme, ausgabe), art (fest, budget), betrag (b…), rhythmus, tag (1–31, nur wenn in der Frage), ab (d…), konto (k…), kategorie
ziel: Sparziel. Felder: name, art (urlaub, reparatur, jahresversicherung, anschaffung, notfall, steuern, sonstiges), betrag (b…), bis (d…), konto (k…)
kauf: Gegenstand erfassen. Felder: name, haendler (nur wenn in der Frage), preis (b…), datum (d…)
regel: Buchungen künftig einer Kategorie zuordnen. Felder: muster (Wort aus der Frage), art (gegenpartei, stichwort), kategorie
faelligkeit: wann ein Vertrag fällig oder kündbar ist. Feld: vertrag (v…)
kontostand: Feld: konto (k…; weglassen = alle Konten)
suchen: Feld: text
ablehnen: Zahlungen, Überweisungen, Kündigungen, Löschen, Steuer abgeben";

fn vorrat(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<String> {
    let liste = |paare: Vec<(String, String)>| {
        paare
            .into_iter()
            .map(|(k, n)| format!("{k} = {n}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let kategorien = liste(
        kategorien::alle(h)?
            .into_iter()
            .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG))
            .map(|k| (abfrage::kategorie_wert(&k), k.pfad))
            .collect(),
    );
    let konten = liste(
        blatt::auswahl(h)?
            .konten
            .into_iter()
            .map(|k| (format!("k{}", k.id), k.name))
            .collect(),
    );
    let mut personen: Vec<(String, String)> = blatt::auswahl(h)?
        .personen
        .into_iter()
        .map(|p| (format!("person:{}", p.id), p.name))
        .collect();
    personen.push(("gemeinsam".into(), "gemeinsame Konten".into()));
    let vertraege = liste(
        vertraege::alle(h)?
            .into_iter()
            .filter(|v| v.status == vertraege::Status::Laeuft)
            .map(|v| (format!("v{}", v.id), format!("{} · {}", v.name, v.anbieter)))
            .collect(),
    );
    let orte = liste(
        ORTE.iter()
            .map(|o| (o.0.to_string(), o.1.to_string()))
            .collect(),
    );
    let betraege = frage::betraege(frage)
        .into_iter()
        .enumerate()
        .map(|(i, c)| format!("b{} = {}", i + 1, c.anzeigen()))
        .collect::<Vec<_>>()
        .join(", ");
    let tage = frage::tage(frage, heute)
        .into_iter()
        .enumerate()
        .map(|(i, t)| format!("d{} = {}", i + 1, datum::anzeigen(t)))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "HEUTE: {}\nFRAGE: {frage}\nBETRAEGE: {}\nTAGE: {}\n\nAKTIONEN:\n{AKTIONEN}\n\nORTE:\n{orte}\n\n\
         KATEGORIEN:\n{kategorien}\n\nKONTEN:\n{konten}\n\nPERSONEN:\n{}\n\nVERTRAEGE:\n{vertraege}",
        datum::iso(heute),
        if betraege.is_empty() {
            "keine".into()
        } else {
            betraege
        },
        if tage.is_empty() {
            "keine".into()
        } else {
            tage
        },
        liste(personen)
    ))
}

// ── Ablauf ──────────────────────────────────────────────────────────────────

fn frage_pruefen(frage: &str) -> Ergebnis<String> {
    let frage = sauber(frage, usize::MAX);
    if frage.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte eine Frage oder Bitte eingeben, z. B. „Wann ist die Kfz-Versicherung fällig?“."
                .into(),
        ));
    }
    if frage.chars().count() > HOECHSTENS_ZEICHEN {
        return Err(Fehler::Ungueltig(format!(
            "Bitte kürzer fassen (höchstens {HOECHSTENS_ZEICHEN} Zeichen)."
        )));
    }
    Ok(frage)
}

fn fertig(
    frage: &str,
    quelle: &str,
    teil: Teil,
    verstanden: Vec<String>,
    mut verworfen: Vec<String>,
    vorweg: &str,
) -> AssistentAntwort {
    verworfen.dedup();
    let quelle_text = match quelle {
        "ki" => "Von der KI in eine Aktion übersetzt; geprüft und gerechnet hat das Programm.",
        "vorschau" => "Vorschau: vorbereitete Antwort im Stil eines lokalen Modells – das Programm hat sie gelesen und geprüft.",
        _ => "Vom Programm an Stichworten erkannt.",
    }
    .to_string();
    let ton = if teil.ton == "achtung" || vorweg.starts_with("Nicht") {
        "achtung"
    } else if verworfen.is_empty() && vorweg.is_empty() {
        teil.ton
    } else {
        "info"
    };
    AssistentAntwort {
        frage: frage.to_string(),
        quelle: quelle.into(),
        quelle_text,
        titel: teil.titel,
        text: format!("{vorweg}{}", teil.text),
        ton: ton.into(),
        verstanden,
        verworfen,
        knopf: teil.knopf,
        knopf_haupt: teil.knopf_haupt,
        aktion: teil.aktion,
    }
}

/// Ohne KI: Stichworte → dasselbe JSON → dieselbe Prüfung. Findet nichts: die Suche.
fn nach_stichworten(
    h: &Haushalt,
    heute: Tag,
    frage: &str,
    vorweg: &str,
    mut verworfen: Vec<String>,
) -> Ergebnis<AssistentAntwort> {
    let json = stichworte::erkennen(h, heute, frage)?;
    let (teil_, verstanden, weg) = pruefen(h, heute, frage, &json, &|t| t.to_string())?;
    verworfen.extend(weg);
    let t = match teil_ {
        Some(t) => t,
        None => Teil {
            titel: "Suche".into(),
            text: "Darin ließ sich keine Aufgabe erkennen; gezeigt wird die Suche. Tipp: z. B. „Wann ist … fällig?“, „Zeig mir …“, „Lege … an“.".into(),
            ton: "info",
            knopf: None,
            knopf_haupt: true,
            aktion: Aktion::Suchen {
                text: frage.to_string(),
            },
        },
    };
    Ok(fertig(
        frage,
        "stichworte",
        t,
        verstanden,
        verworfen,
        vorweg,
    ))
}

/// Liest eine rohe Antwort (so, wie ein Modell sie schickt) und prüft sie. `None`: unbrauchbar.
fn aus_roher_antwort(
    h: &Haushalt,
    heute: Tag,
    frage: &str,
    json: &Value,
    zurueck: &dyn Fn(&str) -> String,
    quelle: &str,
) -> Ergebnis<Result<AssistentAntwort, Vec<String>>> {
    let (teil, verstanden, verworfen) = pruefen(h, heute, frage, json, zurueck)?;
    Ok(match teil {
        Some(t) => Ok(fertig(frage, quelle, t, verstanden, verworfen, "")),
        None => Err(verworfen),
    })
}

/// Für die Vorschau und Tests: eine rohe Antwort verarbeiten, ohne Netz und ohne Protokoll.
pub fn antwort_verarbeiten(
    h: &Haushalt,
    heute: Tag,
    frage: &str,
    roh: &str,
) -> Ergebnis<AssistentAntwort> {
    let frage = frage_pruefen(frage)?;
    if let Some(art) = verboten(&frage) {
        return Ok(fertig(
            &frage,
            "stichworte",
            ablehnen(h, &frage, art)?,
            Vec::new(),
            Vec::new(),
            "",
        ));
    }
    let gelesen = match antwort::json_finden(roh) {
        Some(json) => aus_roher_antwort(h, heute, &frage, &json, &|t| t.to_string(), "vorschau")?,
        None => Err(Vec::new()),
    };
    match gelesen {
        Ok(a) => Ok(a),
        Err(weg) => nach_stichworten(
            h,
            heute,
            &frage,
            "Die Antwort der KI war nicht verwertbar. ",
            weg,
        ),
    }
}

/// Beantwortet eine Frage oder Bitte: mit KI (eine Aktion, streng geprüft) oder nach Stichworten.
/// Ändert nichts außer dem KI-Protokoll. Läuft im Programm über den Vorabruf (ohne Sperre).
pub fn fragen(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<AssistentAntwort> {
    let frage = frage_pruefen(frage)?;
    // Was das Programm nie tut, fragt es auch die KI nicht.
    if let Some(art) = verboten(&frage) {
        return Ok(fertig(
            &frage,
            "stichworte",
            ablehnen(h, &frage, art)?,
            Vec::new(),
            Vec::new(),
            "",
        ));
    }
    if !super::erklaeren::bereit(h)? {
        return nach_stichworten(h, heute, &frage, "", Vec::new());
    }
    let liste = schwaerzen::liste(h)?;
    let gs = schwaerzen::schwaerzen(&liste, &vorrat(h, heute, &frage)?);
    if !gs.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            KI_AKTION,
            &gs.text,
            None,
            "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        return nach_stichworten(
            h,
            heute,
            &frage,
            "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen. ",
            Vec::new(),
        );
    }
    let e = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            system: &anweisung(),
            text: &als_dokument(&gs.text),
            ungeschwaerzt: !gs.sicher,
            bezug: None,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(grund) => {
            return nach_stichworten(h, heute, &frage, &format!("{} ", grund.text()), Vec::new());
        }
    };
    let json = match e.json.get("antwort").and_then(Value::as_str) {
        Some(t) => antwort::json_finden(t).unwrap_or(e.json.clone()),
        None => e.json.clone(),
    };
    let zurueck = |t: &str| liste.zurueck(t);
    match aus_roher_antwort(h, heute, &frage, &json, &zurueck, "ki")? {
        Ok(a) => {
            if !e.wiederverwendet {
                protokoll::hinweis_setzen(h, e.auftrag_id, "Aktion geprüft; nichts geändert.")?;
            }
            Ok(a)
        }
        Err(weg) => {
            if !e.wiederverwendet {
                protokoll::unbrauchbar(h, e.auftrag_id, "Keine prüfbare Aktion in der Antwort.")?;
            }
            nach_stichworten(
                h,
                heute,
                &frage,
                "Die Antwort der KI war nicht verwertbar; nach Stichworten erkannt. ",
                weg,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbotenes_erkennen_fragen_dazu_nicht() {
        assert_eq!(
            verboten("Kündige die Kfz-Versicherung"),
            Some(Verboten::Kuendigung)
        );
        assert_eq!(
            verboten("Kannst du die Kfz-Versicherung kündigen?"),
            Some(Verboten::Kuendigung)
        );
        assert_eq!(verboten("Überweise 50 € an Lena"), Some(Verboten::Zahlung));
        assert_eq!(verboten("Bitte zahle die Miete"), Some(Verboten::Zahlung));
        assert_eq!(
            verboten("Lösche alle Buchungen vom Oktober"),
            Some(Verboten::Loeschen)
        );
        assert_eq!(
            verboten("Gib die Steuererklärung ab, bitte abschicken"),
            Some(Verboten::Steuer)
        );
        assert_eq!(
            verboten("Wann muss ich die Kfz-Versicherung kündigen?"),
            None
        );
        assert_eq!(verboten("Was habe ich an Lena überwiesen?"), None);
        assert_eq!(verboten("Zeig mir die Tankkosten"), None);
        assert_eq!(verboten("Zahlungen im November"), None);
    }

    #[test]
    fn aktionsnamen_grosszuegig() {
        for (roh, name) in [
            (json!({"aktion": "Vertrag vorbereiten"}), "vertrag"),
            (json!({"action": "buchungen_filtern"}), "buchungen"),
            (json!({"aktion": {"art": "Regel", "muster": "x"}}), "regel"),
            (json!({"typ": "navigieren"}), "seite"),
            (
                json!({"aktion": "zahlung_ausfuehren"}),
                "zahlung_ausfuehren",
            ),
        ] {
            assert_eq!(aktion_name(&roh).as_deref(), Some(name), "{roh}");
        }
        assert_eq!(aktion_name(&json!({"name": "x"})), None);
        let f = felder(&json!({"aktion": {"art": "regel", "muster": "Lidl"}, "kategorie": "x"}));
        assert_eq!(f["muster"], "Lidl");
        assert_eq!(f["kategorie"], "x");
    }

    #[test]
    fn orte_nach_kennung_und_titel() {
        assert_eq!(
            ort_finden("plan.ruecklagen").map(|o| o.3),
            Some(Some("rücklagen"))
        );
        assert_eq!(
            ort_finden("Rücklagen").map(|o| o.0),
            Some("plan.ruecklagen")
        );
        assert_eq!(
            ort_finden("Daten und Sicherung").map(|o| o.0),
            Some("system.sicherung")
        );
        assert!(ort_finden("Mondbasis").is_none());
    }
}
