//! Kategorien vergeben (Schritt 7 · K, vorher T3 „Zeitraum kategorisieren“).
//!
//! Reihenfolge: eigene Regeln und Umbuchungen (schon beim Einlesen) → eingebautes Händlerwissen
//! (ohne KI, [`crate::kategorien::haendler`]) → KI. Was von Hand, per Regel oder sonst schon
//! zugeordnet ist, wird nie angefasst.
//!
//! Die KI bekommt **eine Frage je Gegenpartei** (alle Buchungen von „ARAL STATION …“ zusammen), in
//! kleinen Stapeln (Einstellung `ki.stapel_gruppen`, Standard 25), damit auch ein lokales Modell mit
//! kurzem Kontext alles sieht. Die Antwort wird robust gelesen (Denk-Text, Sätze, Codeblock,
//! Kategorie als Kennung oder Name). Fehlen Einträge, wird einmal nachgefragt; eine lückenhafte
//! Antwort wird nie wiederverwendet. Je Gegenpartei antwortet die KI mit einer Kategorie und ihrer
//! Sicherheit, mit einer **neuen Kategorie** (Unterkategorie einer Hauptkategorie, höchstens 10 je
//! Lauf) oder mit einer **Rückfrage** an den Menschen ([`super::rueckfragen`]).
//!
//! Die Arbeit läuft in Schritten über [`Zugriff`]: Der Haushalt wird nur kurz gehalten (vorbereiten,
//! eintragen); auf die KI wird ohne ihn gewartet. [`Fortschritt`] meldet den Stand und kann abbrechen.

use super::antwort;
use super::protokoll::{self, Auftrag, Grund, Vorbereitung};
use super::rueckfragen::{self, NeueRueckfrage};
use super::schwaerzen::{self, Fallback};
use super::schwellen::{self, Entscheidung, Festhalten, Modus};
use super::{INHALT_REGEL, als_dokument};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::hintergrund::{Direkt, Fortschritt, Stand, Still, Zugriff};
use crate::kategorien::{self, Herkunft, Kategorie, haendler};
use crate::{Ergebnis, Haushalt, einstellungen};
use rusqlite::params;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// So viele Gegenparteien gehen standardmäßig in einen Auftrag (Einstellung `ki.stapel_gruppen`).
pub const STAPEL: usize = 25;
/// So viele Kategorien darf die KI in einem Lauf höchstens anlegen.
pub const NEUE_KATEGORIEN_JE_LAUF: usize = 10;
/// Titel der Arbeit für die Statusanzeige.
pub const TITEL: &str = "Kategorien vergeben";

/// Abzug, wenn die Richtung nicht passt (Einnahme in einer Ausgaben-Kategorie oder umgekehrt).
const ABZUG_RICHTUNG: u8 = 30;
/// Sicherheit, wenn die KI eine Kategorie ohne Sicherheit nennt.
const SICHERHEIT_OHNE_ANGABE: u8 = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct KategorisierErgebnis {
    /// Buchungen ohne Kategorie (bzw. mit unbestätigtem Vorschlag) im gewählten Zeitraum.
    pub gefunden: usize,
    /// Davon vom eingebauten Händlerwissen zugeordnet (ohne KI).
    pub haendler: usize,
    /// Davon an die KI gegeben.
    pub gesendet: usize,
    pub automatisch: usize,
    pub vorgeschlagen: usize,
    /// Buchungen, zu denen die KI eine Rückfrage gestellt hat (oder schon eine offen ist).
    pub rueckfragen_buchungen: usize,
    /// Neue Rückfragen (Gegenparteien) aus diesem Lauf.
    pub rueckfragen: usize,
    /// Von der KI angelegte Kategorien (Pfade).
    pub neue_kategorien: Vec<String>,
    /// Buchungen, zu denen auch nach der Nachfrage keine Antwort kam.
    pub ohne_antwort: usize,
    /// Angesehene Buchungen, zu denen die KI in diesem Lauf zurückgefragt hat.
    pub mit_rueckfrage: usize,
    /// Angesehene Buchungen, die inzwischen von Hand oder per Regel zugeordnet wurden.
    pub inzwischen_geaendert: usize,
    /// Angesehene Buchungen mit Vorschlag, zu denen die KI nichts Neues wusste: Vorschlag bleibt.
    pub vorschlag_bleibt: usize,
    /// Übrige angesehene Buchungen ohne Änderung. Damit geht der Satz auf: die Teile ergeben
    /// „angesehen“.
    pub unveraendert: usize,
    /// Bleiben ohne Kategorie.
    pub offen: usize,
    /// Aufträge, die neu bezahlt bzw. gesendet wurden (wiederverwendete zählen nicht).
    pub auftraege: usize,
    /// Der Mensch hat abgebrochen.
    pub abgebrochen: bool,
    /// Fertiger Satz für die Oberfläche.
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
}

fn anweisung(neue_erlaubt: bool) -> String {
    let neu = if neue_erlaubt {
        "4. Passt keine Kategorie, die Art ist aber klar, schlage eine neue Unterkategorie vor: \
         {\"nr\": 4, \"neu\": {\"name\": \"Haustiere\", \"haupt\": \"k40\"}, \"sicherheit\": 80}. \
         \"haupt\" ist die Kennung einer Hauptkategorie (ohne ›) aus der Liste. Nur wenn wirklich nichts passt.\n"
    } else {
        "4. Neue Kategorien legst du nicht an.\n"
    };
    format!(
        "Du ordnest Buchungen eines privaten deutschen Haushaltsbuchs Kategorien zu. {INHALT_REGEL}\n\
         Der Inhalt hat zwei Teile. KATEGORIEN: je Zeile „Kennung = Pfad (Einnahme/Ausgabe)“. \
         GEGENPARTEIEN: je Zeile „Nummer | Richtung | Anzahl Buchungen | Beispielbetrag | Gegenpartei · Buchungstext“. \
         Alle Buchungen einer Zeile gehören zur selben Gegenpartei und bekommen dieselbe Antwort.\n\
         So sehen deutsche Buchungstexte aus: „WESTFALEN.TANKSTELLE/MUSTERSTADT · VISA Debitkartenumsatz vom 12.11.2026“, \
         „REWE SAGT DANKE 4711 · girocard“, „DM-DROGERIE MARKT · Kartenzahlung“. Der Händler steht vorn; \
         Wörter wie VISA, Debitkartenumsatz, girocard, Kartenzahlung, Lastschrift, SEPA sowie Orte, Daten und Nummern \
         sagen nichts über die Kategorie. Bei Zahlungsdiensten (PayPal, Klarna, Amazon Payments) steht der eigentliche \
         Händler im Buchungstext.\n\
         Regeln:\n\
         1. Gib für jede Nummer genau eine Antwort – keine Nummer auslassen.\n\
         2. Kennst du den Händler oder ist die Art klar (Tankstelle, Supermarkt, Drogerie, Apotheke, Versicherung, \
         Streaming, Mobilfunk …), wähle die passende Kategorie und nenne deine Sicherheit (0–100): \
         {{\"nr\": 1, \"kategorie\": \"k12\", \"sicherheit\": 90}}. Ordne auch bei mittlerer Sicherheit zu – der Mensch \
         korrigiert später, was nicht passt.\n\
         3. Achte auf die Richtung: Einnahmen nur in Einnahme-Kategorien, Ausgaben nur in Ausgabe-Kategorien.\n\
         {neu}\
         5. Bist du unsicher, weil die Gegenpartei mehrdeutig ist (ein Personenname, ein unbekanntes Kürzel), stelle eine \
         kurze Rückfrage mit 2 bis 4 passenden Kennungen: {{\"nr\": 3, \"frage\": \"Wofür zahlen Sie an „Max Beispielmann“?\", \
         \"antworten\": [\"k12\", \"k30\"]}}.\n\
         6. Überweisungen zwischen eigenen Konten (Übertrag, Sparen, Umbuchung) rätst du nie – dafür stellst du eine Rückfrage.\n\
         7. Rechne nichts aus und erfinde keine Kennungen.\n\
         Beispiele (Kategorien nur zur Veranschaulichung): „ARAL STATION 4711 · Kartenzahlung“ (Ausgabe) → Mobilität › Tanken; \
         „DM-DROGERIE MARKT“ (Ausgabe) → Haushalt › Drogerie; „Familienkasse“ (Einnahme) → Kindergeld; \
         „Max Beispielmann · Danke“ (Ausgabe) → Rückfrage.\n\
         Antworte nur mit einem JSON-Objekt, ohne Text davor oder danach:\n\
         {{\"ergebnisse\": [{{\"nr\": 1, \"kategorie\": \"k12\", \"sicherheit\": 90}}, …]}}"
    )
}

fn zeile_kuerzen(text: &str, laenge: usize) -> String {
    let einzeilig = text.split_whitespace().collect::<Vec<_>>().join(" ");
    einzeilig.replace('|', "/").chars().take(laenge).collect()
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Welche Buchungen ein Lauf ansieht: ein Zeitraum (Buchungstag, beide Grenzen eingeschlossen; ohne
/// Angabe alle) oder – Schritt 8 · E, nach dem Einlesen – nur bestimmte Buchungen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bereich {
    Zeitraum { von: Option<Tag>, bis: Option<Tag> },
    Nur(Vec<i64>),
}

impl Bereich {
    /// Hängt die Eingrenzung an eine Bedingung über `umsatz u` an und gibt die Werte dazu zurück.
    fn eingrenzen(&self, bedingung: &mut String) -> Vec<rusqlite::types::Value> {
        let mut werte: Vec<rusqlite::types::Value> = Vec::new();
        match self {
            Bereich::Zeitraum { von, bis } => {
                if let Some(von) = von {
                    werte.push(datum::iso(*von).into());
                    bedingung.push_str(&format!(" AND u.datum >= ?{}", werte.len()));
                }
                if let Some(bis) = bis {
                    werte.push(datum::iso(*bis).into());
                    bedingung.push_str(&format!(" AND u.datum <= ?{}", werte.len()));
                }
            }
            Bereich::Nur(ids) if ids.is_empty() => bedingung.push_str(" AND 0"),
            Bereich::Nur(ids) => {
                // Ganze Zahlen – direkt in die Bedingung (keine Grenze für die Zahl der Platzhalter).
                let liste = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
                bedingung.push_str(&format!(" AND u.id IN ({liste})"));
            }
        }
        werte
    }

    /// „ vom 01.11.2026 bis 30.11.2026“ – für Sätze über einen Zeitraum; leer bei ausgewählten Buchungen.
    fn text(&self) -> String {
        match self {
            Bereich::Zeitraum { von, bis } => zeitraum_text(*von, *bis),
            Bereich::Nur(_) => String::new(),
        }
    }

    /// „im Zeitraum“ bzw. „unter den neuen Buchungen“ (Ergebnissatz).
    fn wo(&self) -> &'static str {
        match self {
            Bereich::Zeitraum { .. } => "im Zeitraum",
            Bereich::Nur(_) => "unter den neuen Buchungen",
        }
    }
}

/// Die Buchungen, die zugeordnet werden sollen: ohne Kategorie (nie von Hand, per Regel oder sonst
/// zugeordnet), auf Wunsch auch solche mit einem unbestätigten Vorschlag des Programms. Was die KI
/// schon eingeschätzt hat oder was zurückgenommen wurde, geht nicht noch einmal hinaus.
fn auswahl(
    h: &Haushalt,
    bereich: &Bereich,
    mit_vorschlaegen: bool,
) -> Ergebnis<Vec<kategorien::Umsatz>> {
    let mut bedingung = format!(
        "((u.kategorie_id IS NULL AND u.kategorie_herkunft IS NULL){}) AND u.gegenbuchung_id IS NULL
         AND NOT EXISTS(SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)
         AND NOT EXISTS(SELECT 1 FROM erstattung_wirkung w WHERE w.umsatz_id = u.id)
         AND NOT EXISTS(SELECT 1 FROM ki_zurueck z WHERE z.aktion = 'kategorie'
                         AND z.bezug_art = 'umsatz' AND z.bezug_id = u.id)",
        if mit_vorschlaegen {
            " OR (u.kategorie_herkunft = 'vorschlag' AND NOT EXISTS(SELECT 1 FROM ki_entscheidung e
                  WHERE e.aktion = 'kategorie' AND e.bezug_art = 'umsatz' AND e.bezug_id = u.id))"
        } else {
            ""
        }
    );
    let werte = bereich.eingrenzen(&mut bedingung);
    kategorien::umsaetze(h, &bedingung, &werte)
}

fn erlaubte(h: &Haushalt) -> Ergebnis<Vec<Kategorie>> {
    Ok(kategorien::alle(h)?
        .into_iter()
        .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG))
        .collect())
}

fn richtung_text(r: &str) -> &'static str {
    match r {
        "einnahme" => "Einnahme",
        "ausgabe" => "Ausgabe",
        _ => "neutral",
    }
}

fn kategorien_liste(erlaubt: &[Kategorie]) -> String {
    erlaubt
        .iter()
        .map(|k| format!("k{} = {} ({})", k.id, k.pfad, richtung_text(&k.richtung)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Buchungen einer Gegenpartei (gleiche Richtung, gleiche Kennwörter).
struct Gruppe {
    schluessel: String,
    anzeige: String,
    ausgabe: bool,
    umsaetze: Vec<kategorien::Umsatz>,
}

impl Gruppe {
    /// Buchungen ganz ohne Kategorie (unbestätigte Vorschläge zählen nicht).
    fn ohne_kategorie(&self) -> usize {
        self.umsaetze
            .iter()
            .filter(|u| u.kategorie_id.is_none())
            .count()
    }

    /// Gegenpartei und bis zu zwei verschiedene Buchungstexte, noch ungeschwärzt.
    fn rohtext(&self) -> String {
        let erste = &self.umsaetze[0];
        let mut texte: Vec<String> = Vec::new();
        for u in &self.umsaetze {
            let z = zeile_kuerzen(&u.zweck, 100);
            if !z.is_empty() && !texte.contains(&z) {
                texte.push(z);
            }
            if texte.len() == 2 {
                break;
            }
        }
        let gp = zeile_kuerzen(&erste.gegenpartei, 80);
        match (gp.is_empty(), texte.is_empty()) {
            (true, true) => "(ohne Text)".into(),
            (true, false) => texte.join(" / "),
            (false, true) => gp,
            (false, false) => format!("{gp} · {}", texte.join(" / ")),
        }
    }

    fn zeile(&self, nr: usize, text: &str) -> String {
        format!(
            "{nr} | {} | {} | z. B. {} | {text}",
            if self.ausgabe { "Ausgabe" } else { "Einnahme" },
            mehrzahl(self.umsaetze.len(), "Buchung", "Buchungen"),
            self.umsaetze[0].betrag.anzeigen()
        )
    }
}

fn gruppieren(offene: Vec<kategorien::Umsatz>) -> Vec<Gruppe> {
    let mut je: BTreeMap<(usize, String), Gruppe> = BTreeMap::new();
    let mut reihenfolge: HashMap<String, usize> = HashMap::new();
    for u in offene {
        let mut s = rueckfragen::schluessel(&u);
        if s.is_empty() {
            s = format!("einzeln:{}", u.id);
        }
        let n = reihenfolge.len();
        let pos = *reihenfolge.entry(s.clone()).or_insert(n);
        je.entry((pos, s.clone()))
            .or_insert_with(|| Gruppe {
                schluessel: s,
                anzeige: rueckfragen::anzeige(&u),
                ausgabe: u.betrag.ist_negativ(),
                umsaetze: Vec::new(),
            })
            .umsaetze
            .push(u);
    }
    let mut gruppen: Vec<Gruppe> = je.into_values().collect();
    // Die neueste Buchung zuerst (als Beispiel), große Gruppen zuerst (lohnen am meisten).
    for g in &mut gruppen {
        g.umsaetze
            .sort_by(|a, b| b.datum.cmp(&a.datum).then(b.id.cmp(&a.id)));
    }
    gruppen.sort_by_key(|g| std::cmp::Reverse(g.umsaetze.len()));
    gruppen
}

/// Eine Gruppe, die gesendet wird: Platz in der Liste, Gruppe, geschwärzter Text, ungeschwärzt?
type Sendbar<'a> = (usize, &'a Gruppe, &'a (String, bool));

/// Was die KI zu einer Gegenpartei gesagt hat.
#[derive(Clone, Debug, PartialEq)]
enum Antwort {
    Kategorie {
        id: i64,
        sicherheit: u8,
    },
    Neu {
        name: String,
        haupt: i64,
        sicherheit: u8,
    },
    Frage {
        frage: String,
        antworten: Vec<i64>,
    },
    /// Ausdrücklich keine Kategorie und keine Frage.
    Keine,
}

/// Kategorie aus der Antwort: „k12“, „12“, 12, „K12“ oder der Name/Pfad („Mobilität › Tanken“,
/// „Tanken“ wenn eindeutig, auch mit „>“ oder „/“ statt „›“).
fn kategorie_lesen(wert: &Value, erlaubt: &[Kategorie]) -> Option<i64> {
    let nach_id = |id: i64| erlaubt.iter().find(|k| k.id == id).map(|k| k.id);
    match wert {
        Value::Number(n) => n.as_i64().and_then(nach_id),
        Value::String(s) => {
            let t = s.trim();
            let ohne_k = t.strip_prefix(['k', 'K']).unwrap_or(t);
            if let Ok(id) = ohne_k.trim().parse::<i64>() {
                return nach_id(id);
            }
            let norm = |x: &str| kategorien::normal(&x.replace(['›', '>', '/', '»'], " "));
            let gesucht = norm(t);
            if gesucht.is_empty() {
                return None;
            }
            if let Some(k) = erlaubt.iter().find(|k| norm(&k.pfad) == gesucht) {
                return Some(k.id);
            }
            let gleich: Vec<&Kategorie> = erlaubt
                .iter()
                .filter(|k| norm(&k.name) == gesucht)
                .collect();
            match gleich.as_slice() {
                [eine] => Some(eine.id),
                // Gleicher Name als Haupt- und Unterkategorie: die Unterkategorie ist genauer.
                mehrere => mehrere
                    .iter()
                    .find(|k| k.eltern_id.is_some())
                    .filter(|_| mehrere.len() == 2)
                    .map(|k| k.id),
            }
        }
        _ => None,
    }
}

/// Liest die Antwort: je Nummer höchstens eine Antwort. `None` = keine Liste gefunden.
fn antwort_lesen(
    json: &Value,
    nummern: &[usize],
    erlaubt: &[Kategorie],
) -> Option<HashMap<usize, Antwort>> {
    let liste = ["ergebnisse", "zuordnungen", "antworten", "liste", "results"]
        .iter()
        .find_map(|k| json.get(*k).and_then(Value::as_array))
        .or_else(|| {
            // Irgendeine Liste von Objekten mit „nr“.
            json.as_object()?.values().find_map(|v| {
                v.as_array()
                    .filter(|a| a.iter().any(|e| e.get("nr").is_some()))
            })
        })?;
    let mut ergebnis = HashMap::new();
    for eintrag in liste {
        let Some(nr) = eintrag
            .get("nr")
            .or_else(|| eintrag.get("nummer"))
            .and_then(antwort::nummer)
        else {
            continue;
        };
        if !nummern.contains(&nr) || ergebnis.contains_key(&nr) {
            continue;
        }
        let sicherheit = eintrag
            .get("sicherheit")
            .and_then(antwort::sicherheit)
            .unwrap_or(SICHERHEIT_OHNE_ANGABE);
        // Neue Kategorie?
        if let Some(neu) = eintrag.get("neu").or_else(|| eintrag.get("neue_kategorie")) {
            let name = neu
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or_default()
                .to_string();
            let haupt = neu
                .get("haupt")
                .or_else(|| neu.get("hauptkategorie"))
                .and_then(|w| kategorie_lesen(w, erlaubt))
                .and_then(|id| erlaubt.iter().find(|k| k.id == id))
                .map(|k| k.eltern_id.unwrap_or(k.id));
            if let Some(haupt) = haupt
                && !name.is_empty()
            {
                ergebnis.insert(
                    nr,
                    Antwort::Neu {
                        name,
                        haupt,
                        sicherheit,
                    },
                );
                continue;
            }
        }
        if let Some(frage) = eintrag
            .get("frage")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|f| !f.is_empty())
        {
            let antworten = eintrag
                .get("antworten")
                .and_then(Value::as_array)
                .map(|a| {
                    let mut ids: Vec<i64> = Vec::new();
                    for w in a {
                        if let Some(id) = kategorie_lesen(w, erlaubt)
                            && !ids.contains(&id)
                        {
                            ids.push(id);
                        }
                    }
                    ids.truncate(4);
                    ids
                })
                .unwrap_or_default();
            ergebnis.insert(
                nr,
                Antwort::Frage {
                    frage: frage.chars().take(200).collect(),
                    antworten,
                },
            );
            continue;
        }
        match eintrag
            .get("kategorie")
            .and_then(|w| kategorie_lesen(w, erlaubt))
        {
            Some(id) => {
                ergebnis.insert(nr, Antwort::Kategorie { id, sicherheit });
            }
            None if eintrag.get("kategorie").is_some_and(Value::is_null) => {
                ergebnis.insert(nr, Antwort::Keine);
            }
            // Erfundene Kennung oder unlesbar: zählt als fehlend (wird nachgefragt).
            None => {}
        }
    }
    Some(ergebnis)
}

/// Ein Name, den die KI für eine neue Kategorie vorschlägt, ist brauchbar?
fn name_brauchbar(name: &str) -> bool {
    let n = name.chars().count();
    (2..=40).contains(&n)
        && name.chars().any(char::is_alphabetic)
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '›' | '>' | '|' | '<'))
}

// ── Schätzung ───────────────────────────────────────────────────────────────

/// Was „Kategorien vergeben“ tun und kosten würde – vorher, ohne etwas zu senden.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Schaetzung {
    /// Buchungen ohne Kategorie im Zeitraum.
    pub ohne: usize,
    /// Buchungen mit unbestätigtem Vorschlag des Programms (nur, wenn gewünscht).
    pub vorschlaege: usize,
    /// Davon erkennt das eingebaute Händlerwissen (ohne KI).
    pub haendler: usize,
    /// So viele Gegenparteien gehen an die KI.
    pub gegenparteien: usize,
    /// So viele Aufträge.
    pub auftraege: usize,
    /// Schritt 8 · E: So viele Buchungen gehen an die KI (ohne Händlerwissen und offene Rückfragen).
    pub an_ki: usize,
    /// „höchstens 0,42 ct“, „keine“ (lokales Modell) oder leer.
    pub kosten: String,
    /// Fertiger Satz für die Oberfläche.
    pub text: String,
    /// Kann gestartet werden (Händlerwissen hat etwas zu tun oder die KI ist bereit)?
    pub moeglich: bool,
}

/// Grobe Ausgabe je Gegenpartei: `{"nr": 12, "kategorie": "k34", "sicherheit": 90},`
const AUSGABE_JE_GRUPPE: usize = 50;

/// Standard für lokale Modelle (Einstellung `ki.stapel_gruppen_lokal`): größere Stapel, weil
/// kein Auftrag etwas kostet und weniger Aufträge schneller fertig sind.
pub const STAPEL_LOKAL: usize = 40;

/// Welche Einstellung die Stapelgröße bestimmt. Schritt 10 · C: Für ein lokales Modell gilt
/// `ki.stapel_gruppen_lokal` – außer der Haushalt hat nur die allgemeine Einstellung
/// `ki.stapel_gruppen` selbst geändert; dann bleibt es bei seiner Wahl.
pub fn stapel_einstellung(h: &Haushalt) -> Ergebnis<&'static str> {
    let lokal = protokoll::anbindung(h)?.lokal()
        && (einstellungen::gesetzt(h, "ki.stapel_gruppen_lokal")?
            || !einstellungen::gesetzt(h, "ki.stapel_gruppen")?);
    Ok(if lokal {
        "ki.stapel_gruppen_lokal"
    } else {
        "ki.stapel_gruppen"
    })
}

/// So viele Gegenparteien gehen in einen Auftrag.
fn stapelgroesse(h: &Haushalt) -> Ergebnis<usize> {
    let schluessel = stapel_einstellung(h)?;
    let standard = if schluessel == "ki.stapel_gruppen" {
        STAPEL
    } else {
        STAPEL_LOKAL
    };
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
        .unwrap_or(standard)
        .min(200))
}

fn neue_erlaubt(h: &Haushalt) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, "ki.neue_kategorien")?.trim() != "nein")
}

fn zeitraum_text(von: Option<Tag>, bis: Option<Tag>) -> String {
    match (von, bis) {
        (Some(v), Some(b)) => format!(" vom {} bis {}", datum::anzeigen(v), datum::anzeigen(b)),
        (Some(v), None) => format!(" ab {}", datum::anzeigen(v)),
        (None, Some(b)) => format!(" bis {}", datum::anzeigen(b)),
        (None, None) => String::new(),
    }
}

/// Schätzt, was „Kategorien vergeben“ täte, bevor etwas gesendet wird. Kosten lieber zu hoch als
/// zu niedrig (3 Zeichen je Token). Wiederverwendete Ergebnisse kosten nichts; ein lokales Modell
/// (Preis 0) auch nicht – dann steht keine Kostenangabe da.
pub fn zeitraum_schaetzen(
    h: &Haushalt,
    heute: Tag,
    von: Option<Tag>,
    bis: Option<Tag>,
    mit_vorschlaegen: bool,
) -> Ergebnis<Schaetzung> {
    if let (Some(v), Some(b)) = (von, bis)
        && v > b
    {
        return Err(crate::Fehler::Ungueltig(
            "„Von“ liegt nach „bis“. Bitte den Zeitraum prüfen.".into(),
        ));
    }
    schaetzen(h, heute, &Bereich::Zeitraum { von, bis }, mit_vorschlaegen)
}

/// Wie [`zeitraum_schaetzen`] für einen beliebigen [`Bereich`] (Schritt 8 · E: nur die neuen
/// Buchungen eines Einlesens). Die Zahlen sind dieselben, mit denen der Lauf arbeitet.
pub fn schaetzen(
    h: &Haushalt,
    heute: Tag,
    bereich: &Bereich,
    mit_vorschlaegen: bool,
) -> Ergebnis<Schaetzung> {
    let liste = auswahl(h, bereich, mit_vorschlaegen)?;
    // Zurückgenommenes bleibt außen vor – das soll man sehen, nicht nur ahnen.
    let mut zurueck_bedingung = String::from(
        "u.kategorie_id IS NULL AND EXISTS(SELECT 1 FROM ki_zurueck z WHERE z.aktion = 'kategorie'
           AND z.bezug_art = 'umsatz' AND z.bezug_id = u.id)",
    );
    let werte = bereich.eingrenzen(&mut zurueck_bedingung);
    let zurueckgenommen = kategorien::umsaetze(h, &zurueck_bedingung, &werte)?.len();
    let ausser_vor = if zurueckgenommen > 0 {
        format!(
            " {} außen vor, weil die Zuordnung der KI zurückgenommen wurde.",
            mehrzahl(zurueckgenommen, "Buchung bleibt", "Buchungen bleiben")
        )
    } else {
        String::new()
    };
    let vorschlaege = liste
        .iter()
        .filter(|u| u.herkunft == Some(Herkunft::Vorschlag))
        .count();
    let ohne = liste.len() - vorschlaege;
    let haendler_ids = haendler::erkennbare(h, &liste)?;
    let haendler_n = haendler_ids.len();
    let mut s = Schaetzung {
        ohne,
        vorschlaege,
        haendler: haendler_n,
        ..Default::default()
    };
    let zeitraum = bereich.text();
    let was = match (ohne, vorschlaege) {
        (o, 0) => mehrzahl(o, "Buchung ohne Kategorie", "Buchungen ohne Kategorie"),
        (0, v) => mehrzahl(
            v,
            "Buchung mit unbestätigtem Vorschlag",
            "Buchungen mit unbestätigtem Vorschlag",
        ),
        (o, v) => format!(
            "{} und {}",
            mehrzahl(o, "Buchung ohne Kategorie", "Buchungen ohne Kategorie"),
            mehrzahl(
                v,
                "mit unbestätigtem Vorschlag",
                "mit unbestätigtem Vorschlag"
            )
        ),
    };
    if liste.is_empty() {
        s.text = format!(
            "Im Zeitraum{zeitraum} gibt es nichts zu kategorisieren{}.{ausser_vor}",
            if mit_vorschlaegen {
                ""
            } else {
                " (Buchungen mit Vorschlag sind nicht gewählt)"
            }
        );
        return Ok(s);
    }
    let selbst = if haendler_n > 0 {
        format!(
            " Davon erkennt das Programm {} selbst (eingebautes Händlerwissen).",
            haendler_n
        )
    } else {
        String::new()
    };
    let a = protokoll::anbindung(h)?;
    if !a.bereit() || h.ist_nur_lesend() {
        s.moeglich = haendler_n > 0 && !h.ist_nur_lesend();
        s.text = format!(
            "{was}{zeitraum}.{selbst} Die KI ist aus – {} bitte von Hand zuordnen (Geld › Buchungen).{ausser_vor}",
            if haendler_n > 0 { "den Rest" } else { "bitte" }
        )
        .replace("– bitte bitte", "– bitte");
        return Ok(s);
    }
    let modus = schwellen::schwelle(h, schwellen::KATEGORIE)?;
    if modus == Modus::Aus {
        s.moeglich = haendler_n > 0;
        s.text =
            format!("{was}{zeitraum}.{selbst} „Kategorie vergeben“ ist für die KI ausgeschaltet.");
        return Ok(s);
    }
    // Was das Händlerwissen nicht schafft, geht gruppiert an die KI (offene Rückfragen nicht noch einmal).
    let rest: Vec<kategorien::Umsatz> = liste
        .into_iter()
        .filter(|u| !haendler_ids.contains(&u.id))
        .collect();
    let mut gruppen = gruppieren(rest);
    let mut wartend = 0;
    gruppen.retain(|g| {
        let offen = rueckfragen::offen_fuer(h, &g.schluessel).unwrap_or(false);
        if offen {
            wartend += g.umsaetze.len();
        }
        !offen
    });
    let stapel = stapelgroesse(h)?;
    s.gegenparteien = gruppen.len();
    s.auftraege = gruppen.len().div_ceil(stapel);
    let rueckfragen_satz = if wartend > 0 {
        format!(
            " {} auf Ihre Antwort zu einer Rückfrage.",
            mehrzahl(wartend, "Buchung wartet", "Buchungen warten")
        )
    } else {
        String::new()
    };
    if gruppen.is_empty() {
        s.moeglich = haendler_n > 0;
        s.text = format!("{was}{zeitraum}.{selbst}{rueckfragen_satz}{ausser_vor}");
        return Ok(s);
    }
    let erlaubt = erlaubte(h)?;
    let kopf = anweisung(neue_erlaubt(h)?).chars().count()
        + als_dokument(&format!(
            "KATEGORIEN:\n{}\n\nGEGENPARTEIEN:\n",
            kategorien_liste(&erlaubt)
        ))
        .chars()
        .count();
    let mut ein = 0;
    let mut aus = 0;
    for teil in gruppen.chunks(stapel) {
        ein += kopf;
        for (i, g) in teil.iter().enumerate() {
            ein += g.zeile(i + 1, &g.rohtext()).chars().count() + 1;
        }
        aus += 20 + teil.len() * AUSGABE_JE_GRUPPE;
    }
    let kosten_satz = if a.kostenlos() {
        s.kosten = "keine".into();
        " Ein lokales Modell kostet nichts.".to_string()
    } else {
        let millicent = protokoll::kosten_millicent(
            protokoll::token_schaetzen(ein),
            protokoll::token_schaetzen(aus),
            a.preis_ein,
            a.preis_aus,
        );
        s.kosten = format!("höchstens {}", protokoll::kosten_text(millicent));
        let rest =
            a.budget.als_cent().saturating_mul(1000) - protokoll::verbrauch_millicent(h, heute)?;
        format!(
            " Geschätzte Kosten: {}.{}",
            s.kosten,
            if millicent > rest {
                " Das übersteigt das restliche Monatsbudget: Gesendet wird nur, solange Budget da ist; der Rest bleibt ohne Kategorie."
            } else {
                ""
            }
        )
    };
    let n_rest: usize = gruppen.iter().map(|g| g.umsaetze.len()).sum();
    s.an_ki = n_rest;
    s.text = format!(
        "{was}{zeitraum}.{selbst} {} von {} {} in {} an die KI (je höchstens {stapel} Gegenparteien).{kosten_satz}{rueckfragen_satz}{ausser_vor} Danach gilt Ihre Schwelle für „Kategorie vergeben“ ({}): Was sicher genug ist, wird zugeordnet; bei Unklarem fragt die KI nach.",
        if haendler_n > 0 {
            format!("Die übrigen {n_rest}")
        } else {
            mehrzahl(n_rest, "Buchung", "Buchungen")
        },
        mehrzahl(gruppen.len(), "Gegenpartei", "Gegenparteien"),
        if n_rest == 1 { "geht" } else { "gehen" },
        mehrzahl(s.auftraege, "Auftrag", "Aufträgen"),
        modus.text()
    );
    s.moeglich = true;
    Ok(s)
}

// ── Der Lauf ────────────────────────────────────────────────────────────────

/// Lässt Buchungen ohne Kategorie zuordnen (Händlerwissen, dann KI). `von`/`bis` (beide
/// eingeschlossen) grenzen nach Buchungstag ein; ohne Angabe zählen alle. Hält den Haushalt die
/// ganze Zeit (Tests, Werkzeug); das Programm nimmt [`zeitraum_kategorisieren`] mit Schritten.
pub fn kategorien_vorschlagen(
    h: &Haushalt,
    heute: Tag,
    von: Option<Tag>,
    bis: Option<Tag>,
) -> Ergebnis<KategorisierErgebnis> {
    zeitraum_kategorisieren(&Direkt(h), &Still, heute, von, bis, false)
}

/// Alles, was der Lauf aus dem ersten Schritt mitnimmt.
struct Plan {
    e: KategorisierErgebnis,
    gruppen: Vec<Gruppe>,
    /// Geschwärzte Zeilentexte je Gruppe (gleiche Reihenfolge); `None` = nicht senden.
    texte: Vec<Option<(String, bool)>>,
    erlaubt: Vec<Kategorie>,
    stapel: usize,
    neue_erlaubt: bool,
    unsicher_geschwaerzt: usize,
    fallback: Fallback,
    /// Buchungen, deren Gegenpartei schon eine offene Rückfrage hat.
    wartend: usize,
    /// KI nicht bereit oder Aktion aus: nur Händlerwissen.
    ohne_ki: Option<String>,
}

fn vorbereiten(h: &Haushalt, bereich: &Bereich, mit_vorschlaegen: bool) -> Ergebnis<Plan> {
    h.schreibbar()?;
    let mut e = KategorisierErgebnis {
        ton: "info",
        ..Default::default()
    };
    let offene = auswahl(h, bereich, mit_vorschlaegen)?;
    e.gefunden = offene.len();
    // 1. Eingebautes Händlerwissen (nur Buchungen ganz ohne Zuordnung).
    let ids: Vec<i64> = offene
        .iter()
        .filter(|u| u.herkunft.is_none())
        .map(|u| u.id)
        .collect();
    e.haendler = kategorien::sicher(h, || haendler::anwenden(h, &ids))?;
    let offene = if e.haendler > 0 {
        auswahl(h, bereich, mit_vorschlaegen)?
    } else {
        offene
    };
    let mut plan = Plan {
        e,
        gruppen: Vec::new(),
        texte: Vec::new(),
        erlaubt: Vec::new(),
        stapel: stapelgroesse(h)?,
        neue_erlaubt: neue_erlaubt(h)?,
        unsicher_geschwaerzt: 0,
        fallback: schwaerzen::fallback(h)?,
        wartend: 0,
        ohne_ki: None,
    };
    if offene.is_empty() {
        return Ok(plan);
    }
    if !protokoll::anbindung(h)?.bereit() {
        plan.ohne_ki = Some("Die KI ist aus.".into());
        return Ok(plan);
    }
    if schwellen::schwelle(h, schwellen::KATEGORIE)? == Modus::Aus {
        plan.ohne_ki = Some("„Kategorie vergeben“ ist für die KI ausgeschaltet.".into());
        return Ok(plan);
    }
    plan.erlaubt = erlaubte(h)?;
    let schwarzliste = schwaerzen::liste(h)?;
    for g in gruppieren(offene) {
        if rueckfragen::offen_fuer(h, &g.schluessel)? {
            plan.wartend += g.ohne_kategorie();
            continue;
        }
        let geschwaerzt = schwaerzen::schwaerzen(&schwarzliste, &g.rohtext());
        let text = if geschwaerzt.sicher {
            Some((geschwaerzt.text, false))
        } else {
            plan.unsicher_geschwaerzt += g.umsaetze.len();
            (plan.fallback == Fallback::Ungeschwaerzt).then_some((geschwaerzt.text, true))
        };
        plan.texte.push(text);
        plan.gruppen.push(g);
    }
    Ok(plan)
}

/// Ein Auftrag an die KI in Schritten: vorbereiten (mit Haushalt), fragen (ohne), eintragen (mit).
fn auftrag_in_schritten(
    z: &impl Zugriff,
    f: &impl Fortschritt,
    heute: Tag,
    system: &str,
    text: &str,
    ungeschwaerzt: bool,
) -> Ergebnis<protokoll::Ausgang> {
    let auftrag = Auftrag {
        aktion: schwellen::KATEGORIE,
        system,
        text,
        ungeschwaerzt,
        bezug: None,
        nie_wiederverwenden: false,
    };
    let s = match z.mit(|h| protokoll::vorbereiten(h, heute, &auftrag, true))? {
        Vorbereitung::Fertig(ausgang) => return Ok(ausgang),
        Vorbereitung::Senden(s) => s,
    };
    // Hier wird gewartet – ohne den Haushalt zu sperren; „Abbrechen“ wirkt sofort.
    protokoll::senden_in_schritten(z, f, heute, &s)
}

struct Zaehler {
    neue: Vec<String>,
}

/// Trägt die Antworten zu einem Stapel ein (ein Schritt mit dem Haushalt).
#[allow(clippy::too_many_arguments)]
fn eintragen(
    h: &Haushalt,
    heute: Tag,
    plan_erlaubt: &mut Vec<Kategorie>,
    neue_erlaubt: bool,
    zaehler: &mut Zaehler,
    gruppen: &[(usize, &Gruppe)],
    antworten: &HashMap<usize, Antwort>,
    auftrag_id: Option<i64>,
    e: &mut KategorisierErgebnis,
) -> Ergebnis<()> {
    kategorien::sicher(h, || {
        for (nr, g) in gruppen {
            let Some(antwort) = antworten.get(nr) else {
                continue;
            };
            let (kategorie_id, sicherheit) = match antwort {
                Antwort::Kategorie { id, sicherheit } => (*id, *sicherheit),
                Antwort::Neu {
                    name,
                    haupt,
                    sicherheit,
                } => match neue_kategorie(
                    h,
                    plan_erlaubt,
                    neue_erlaubt,
                    zaehler,
                    name,
                    *haupt,
                    g.ausgabe,
                )? {
                    Some(id) => (id, *sicherheit),
                    None => {
                        rueckfrage(
                            h,
                            heute,
                            g,
                            &format!("Welche Kategorie passt zu „{}“?", g.anzeige),
                            &[],
                            auftrag_id,
                        )?;
                        e.rueckfragen += 1;
                        e.rueckfragen_buchungen += g.ohne_kategorie();
                        e.mit_rueckfrage += g.ohne_kategorie();
                        e.vorschlag_bleibt += g.umsaetze.len() - g.ohne_kategorie();
                        continue;
                    }
                },
                Antwort::Frage { frage, antworten } => {
                    rueckfrage(h, heute, g, frage, antworten, auftrag_id)?;
                    e.rueckfragen += 1;
                    e.rueckfragen_buchungen += g.ohne_kategorie();
                    e.mit_rueckfrage += g.ohne_kategorie();
                    e.vorschlag_bleibt += g.umsaetze.len() - g.ohne_kategorie();
                    continue;
                }
                // Hat die Gegenpartei nur unbestätigte Vorschläge, bleiben sie einfach stehen.
                Antwort::Keine if g.ohne_kategorie() == 0 => {
                    e.vorschlag_bleibt += g.umsaetze.len();
                    continue;
                }
                Antwort::Keine => {
                    // Lieber nachfragen als still schweigen.
                    rueckfrage(
                        h,
                        heute,
                        g,
                        &format!(
                            "Die KI kennt „{}“ nicht. Welche Kategorie passt?",
                            g.anzeige
                        ),
                        &[],
                        auftrag_id,
                    )?;
                    e.rueckfragen += 1;
                    e.rueckfragen_buchungen += g.ohne_kategorie();
                    e.mit_rueckfrage += g.ohne_kategorie();
                    e.vorschlag_bleibt += g.umsaetze.len() - g.ohne_kategorie();
                    continue;
                }
            };
            let Some(k) = plan_erlaubt.iter().find(|k| k.id == kategorie_id) else {
                continue;
            };
            // Gegenprüfung: Geld kommt herein, die Kategorie ist aber eine Ausgabe (oder umgekehrt).
            let passt = match k.richtung.as_str() {
                "einnahme" => !g.ausgabe,
                "ausgabe" => g.ausgabe,
                _ => true,
            };
            let sicherheit = if passt {
                sicherheit
            } else {
                sicherheit.saturating_sub(ABZUG_RICHTUNG)
            };
            let von_selbst = schwellen::entscheiden(h, schwellen::KATEGORIE, sicherheit)?
                == Entscheidung::Automatisch;
            for u in &g.umsaetze {
                // Inzwischen von Hand oder per Regel zugeordnet? Dann bleibt es dabei.
                let jetzt = kategorien::umsatz(h, u.id)?;
                let unveraendert = (jetzt.kategorie_id.is_none() && jetzt.herkunft.is_none())
                    || (jetzt.herkunft == Some(Herkunft::Vorschlag)
                        && u.herkunft == Some(Herkunft::Vorschlag)
                        && jetzt.kategorie_id == u.kategorie_id);
                if !unveraendert || jetzt.aufgeteilt || jetzt.gegenbuchung_id.is_some() {
                    e.inzwischen_geaendert += 1;
                    continue;
                }
                kategorien::kategorie_schreiben(
                    h,
                    u.id,
                    Some(k.id),
                    Some(if von_selbst {
                        Herkunft::Ki
                    } else {
                        Herkunft::Vorschlag
                    }),
                    None,
                )?;
                schwellen::festhalten(
                    h,
                    heute,
                    &Festhalten {
                        aktion: schwellen::KATEGORIE,
                        automatisch: von_selbst,
                        sicherheit,
                        bezug: Some(("umsatz", u.id)),
                        wert: &k.id.to_string(),
                        auftrag_id,
                    },
                )?;
                if von_selbst {
                    e.automatisch += 1;
                } else {
                    e.vorgeschlagen += 1;
                }
            }
        }
        Ok(())
    })
}

fn rueckfrage(
    h: &Haushalt,
    heute: Tag,
    g: &Gruppe,
    frage: &str,
    antworten: &[i64],
    auftrag_id: Option<i64>,
) -> Ergebnis<()> {
    let beispiel = {
        let u = &g.umsaetze[0];
        let mut t = u
            .gegenpartei
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let z = u.zweck.split_whitespace().collect::<Vec<_>>().join(" ");
        if !z.is_empty() {
            if !t.is_empty() {
                t.push_str(" · ");
            }
            t.push_str(&z);
        }
        format!("{} · {}", datum::anzeigen(u.datum), zeile_kuerzen(&t, 160))
            + &format!(" · {}", u.betrag.anzeigen())
    };
    rueckfragen::speichern(
        h,
        heute,
        &NeueRueckfrage {
            schluessel: &g.schluessel,
            gegenpartei: &g.anzeige,
            beispiel: &beispiel,
            frage,
            antworten,
            auftrag_id,
        },
    )?;
    Ok(())
}

/// Legt eine von der KI vorgeschlagene Unterkategorie an (oder nimmt eine gleichnamige). `None`,
/// wenn das nicht geht (ausgeschaltet, Grenze erreicht, Name unbrauchbar, Richtung passt nicht).
fn neue_kategorie(
    h: &Haushalt,
    erlaubt: &mut Vec<Kategorie>,
    neue_erlaubt: bool,
    zaehler: &mut Zaehler,
    name: &str,
    haupt: i64,
    ausgabe: bool,
) -> Ergebnis<Option<i64>> {
    let name = name.trim();
    let Some(eltern) = erlaubt
        .iter()
        .find(|k| k.id == haupt && k.eltern_id.is_none())
        .cloned()
    else {
        return Ok(None);
    };
    let richtung_passt = match eltern.richtung.as_str() {
        "einnahme" => !ausgabe,
        "ausgabe" => ausgabe,
        _ => false,
    };
    if !richtung_passt
        || !name_brauchbar(name)
        || eltern.kennung.as_deref() == Some(kategorien::BARGELD)
    {
        return Ok(None);
    }
    // Gibt es den Namen schon (irgendwo)? Dann diese Kategorie.
    if let Some(k) = erlaubt
        .iter()
        .find(|k| k.name.to_lowercase() == name.to_lowercase() && k.richtung == eltern.richtung)
    {
        return Ok(Some(k.id));
    }
    if !neue_erlaubt || zaehler.neue.len() >= NEUE_KATEGORIEN_JE_LAUF {
        return Ok(None);
    }
    let id = match kategorien::anlegen_von_ki(h, haupt, name) {
        Ok(id) => id,
        Err(crate::Fehler::Ungueltig(_)) => return Ok(None),
        Err(f) => return Err(f),
    };
    let k = kategorien::finden(h, id)?;
    zaehler.neue.push(k.pfad.clone());
    erlaubt.push(k);
    Ok(Some(id))
}

fn stand(schritt: String, erledigt: usize, gesamt: usize, wartet: bool) -> Stand {
    Stand {
        titel: TITEL.into(),
        schritt,
        erledigt: erledigt as u32,
        gesamt: gesamt as u32,
        wartet_auf_ki: wartet,
    }
}

/// „Kategorien vergeben“: Händlerwissen, dann die KI – in Schritten, mit Fortschritt und Abbruch.
/// Auf Wunsch auch für Buchungen, die nur einen unbestätigten Vorschlag des Programms haben.
pub fn zeitraum_kategorisieren(
    z: &impl Zugriff,
    f: &impl Fortschritt,
    heute: Tag,
    von: Option<Tag>,
    bis: Option<Tag>,
    mit_vorschlaegen: bool,
) -> Ergebnis<KategorisierErgebnis> {
    kategorisieren(
        z,
        f,
        heute,
        &Bereich::Zeitraum { von, bis },
        mit_vorschlaegen,
        true,
    )
}

/// Wie [`zeitraum_kategorisieren`] für einen beliebigen [`Bereich`]. `protokollieren`: einen
/// Eintrag „Kategorien vergeben: …“ ins Protokoll schreiben (Schritt 8 · E schreibt stattdessen
/// einen Eintrag für den ganzen Lauf nach dem Einlesen).
pub fn kategorisieren(
    z: &impl Zugriff,
    f: &impl Fortschritt,
    heute: Tag,
    bereich: &Bereich,
    mit_vorschlaegen: bool,
    protokollieren: bool,
) -> Ergebnis<KategorisierErgebnis> {
    f.melden(&stand(
        "Eingebautes Händlerwissen und offene Buchungen …".into(),
        0,
        0,
        false,
    ));
    let mut plan = z.mit(|h| vorbereiten(h, bereich, mit_vorschlaegen))?;
    let mut e = std::mem::take(&mut plan.e);
    let mut letzter_grund: Option<Grund> = None;
    let mut zaehler = Zaehler { neue: Vec::new() };
    let sendbar: Vec<Sendbar> = plan
        .gruppen
        .iter()
        .zip(&plan.texte)
        .enumerate()
        .filter_map(|(i, (g, t))| t.as_ref().map(|t| (i, g, t)))
        .collect();
    let stapel_liste: Vec<&[Sendbar]> = sendbar.chunks(plan.stapel).collect();
    let gesamt = stapel_liste.len();
    let mut erlaubt = std::mem::take(&mut plan.erlaubt);

    'stapel: for (b, teil) in stapel_liste.iter().enumerate() {
        if f.abgebrochen() {
            e.abgebrochen = true;
            break;
        }
        let nr_von = |i: usize| i + 1;
        let alle_nummern: Vec<usize> = (0..teil.len()).map(nr_von).collect();
        let mut antworten: HashMap<usize, Antwort> = HashMap::new();
        let mut fehlend = alle_nummern.clone();
        let mut auftrag_id = None;
        // Erster Versuch, dann höchstens eine Nachfrage zu fehlenden Einträgen.
        for versuch in 0..2 {
            if versuch == 1 && f.abgebrochen() {
                e.abgebrochen = true;
            }
            if fehlend.is_empty() || e.abgebrochen {
                break;
            }
            let zeilen: Vec<String> = teil
                .iter()
                .enumerate()
                .filter(|(i, _)| fehlend.contains(&nr_von(*i)))
                .map(|(i, (_, g, (text, _)))| g.zeile(nr_von(i), text))
                .collect();
            let ungeschwaerzt = teil.iter().any(|(_, _, (_, u))| *u);
            let schritt = if versuch == 0 {
                format!(
                    "Auftrag {} von {gesamt} · {}",
                    b + 1,
                    mehrzahl(teil.len(), "Gegenpartei", "Gegenparteien")
                )
            } else {
                format!(
                    "Auftrag {} von {gesamt} · Nachfrage zu {}",
                    b + 1,
                    mehrzahl(
                        fehlend.len(),
                        "fehlenden Gegenpartei",
                        "fehlenden Gegenparteien"
                    )
                )
            };
            f.melden(&stand(schritt, b, gesamt, true));
            let system =
                anweisung(plan.neue_erlaubt && zaehler.neue.len() < NEUE_KATEGORIEN_JE_LAUF);
            let text = als_dokument(&format!(
                "KATEGORIEN:\n{}\n\nGEGENPARTEIEN:\n{}",
                kategorien_liste(&erlaubt),
                zeilen.join("\n")
            ));
            let ausgang = auftrag_in_schritten(z, f, heute, &system, &text, ungeschwaerzt)?;
            let ergebnis = match ausgang {
                Ok(ergebnis) => ergebnis,
                Err(grund) => {
                    let ende = grund == Grund::BudgetErreicht;
                    letzter_grund = Some(grund);
                    if ende {
                        break 'stapel;
                    }
                    break;
                }
            };
            if !ergebnis.wiederverwendet {
                e.auftraege += 1;
            }
            auftrag_id = Some(ergebnis.auftrag_id);
            let gelesen = antwort_lesen(&ergebnis.json, &fehlend, &erlaubt);
            let neu_fehlend: Vec<usize> = match &gelesen {
                Some(g) => fehlend
                    .iter()
                    .copied()
                    .filter(|n| !g.contains_key(n))
                    .collect(),
                None => fehlend.clone(),
            };
            if !ergebnis.wiederverwendet {
                let anzahl = fehlend.len();
                let geantwortet = anzahl - neu_fehlend.len();
                z.mit(|h| {
                    if gelesen.is_none() {
                        protokoll::unbrauchbar(
                            h,
                            ergebnis.auftrag_id,
                            "Die Antwort der KI enthielt keine Liste der Ergebnisse.",
                        )
                    } else if !neu_fehlend.is_empty() {
                        protokoll::nicht_wiederverwenden(h, ergebnis.auftrag_id)?;
                        protokoll::hinweis_setzen(
                            h,
                            ergebnis.auftrag_id,
                            &format!(
                                "Lückenhaft: zu {geantwortet} von {anzahl} Gegenparteien eine Antwort."
                            ),
                        )
                    } else {
                        protokoll::hinweis_setzen(
                            h,
                            ergebnis.auftrag_id,
                            &format!("{} beantwortet.", mehrzahl(anzahl, "Gegenpartei", "Gegenparteien")),
                        )
                    }
                })?;
            }
            if let Some(g) = gelesen {
                antworten.extend(g);
            }
            fehlend = neu_fehlend;
        }
        // Eintragen (ein kurzer Schritt mit dem Haushalt).
        f.melden(&stand(
            format!("Auftrag {} von {gesamt} · Ergebnis wird eingetragen", b + 1),
            b,
            gesamt,
            false,
        ));
        let gruppen: Vec<(usize, &Gruppe)> = teil
            .iter()
            .enumerate()
            .map(|(i, (_, g, _))| (nr_von(i), *g))
            .collect();
        let gesendet: usize = gruppen.iter().map(|(_, g)| g.umsaetze.len()).sum();
        if auftrag_id.is_some() {
            e.gesendet += gesendet;
            e.ohne_antwort += gruppen
                .iter()
                .filter(|(nr, _)| fehlend.contains(nr))
                .map(|(_, g)| g.umsaetze.len())
                .sum::<usize>();
        }
        z.mit(|h| {
            eintragen(
                h,
                heute,
                &mut erlaubt,
                plan.neue_erlaubt,
                &mut zaehler,
                &gruppen,
                &antworten,
                auftrag_id,
                &mut e,
            )
        })?;
        f.melden(&stand(
            format!("Auftrag {} von {gesamt} erledigt", b + 1),
            b + 1,
            gesamt,
            false,
        ));
    }
    e.neue_kategorien = zaehler.neue;
    e.rueckfragen_buchungen += plan.wartend;
    // Was die KI angesehen, aber nicht verändert hat (Vorschlag bleibt, Antwort passte nicht).
    e.unveraendert = e.gesendet.saturating_sub(
        e.automatisch
            + e.vorgeschlagen
            + e.mit_rueckfrage
            + e.ohne_antwort
            + e.inzwischen_geaendert
            + e.vorschlag_bleibt,
    );

    // Abschluss (ein kurzer Schritt): Protokoll, „ohne Kategorie“, Rückfragen in „Zu erledigen“.
    let offen_jetzt = z.mit(|h| {
        if protokollieren && e.automatisch + e.vorgeschlagen + e.haendler > 0 {
            h.protokollieren(
                Quelle::Ki,
                "kategorie",
                &format!(
                    "Kategorien vergeben: {} per Händlerwissen, {} von der KI automatisch, {} als Vorschlag, {} Rückfragen",
                    e.haendler, e.automatisch, e.vorgeschlagen, e.rueckfragen
                ),
            )?;
        }
        kategorien::ohne_kategorie_melden(h)?;
        rueckfragen::aufgabe_melden(h)?;
        // Was im Zeitraum jetzt noch ohne Kategorie ist.
        Ok(auswahl(h, bereich, false)?.len())
    })?;
    e.offen = offen_jetzt;
    e.text = ergebnis_text(&e, &plan, letzter_grund.as_ref(), bereich);
    e.ton = if letzter_grund.is_some() || e.abgebrochen {
        "achtung"
    } else if e.offen == 0 && e.rueckfragen_buchungen == 0 {
        "gut"
    } else {
        "info"
    };
    Ok(e)
}

/// Der Ergebnissatz – mit dem Grund, warum etwas offen bleibt.
fn ergebnis_text(
    e: &KategorisierErgebnis,
    plan: &Plan,
    grund: Option<&Grund>,
    bereich: &Bereich,
) -> String {
    if e.gefunden == 0 {
        return "Es gibt keine Buchungen ohne Kategorie.".into();
    }
    let mut saetze = Vec::new();
    if e.abgebrochen {
        saetze.push("Abgebrochen – was bis dahin zugeordnet war, bleibt.".to_string());
    }
    if e.haendler > 0 {
        saetze.push(format!(
            "{} am Händler erkannt (ohne KI).",
            mehrzahl(e.haendler, "Buchung", "Buchungen")
        ));
    }
    if e.gesendet > 0 {
        // Jede angesehene Buchung steht in genau einem Teil – die Teile ergeben „angesehen“.
        let mut teile = vec![format!("{} automatisch zugeordnet", e.automatisch)];
        if e.vorgeschlagen > 0 {
            teile.push(format!("{} als Vorschlag", e.vorgeschlagen));
        }
        if e.mit_rueckfrage > 0 {
            teile.push(format!("{} mit Rückfrage", e.mit_rueckfrage));
        }
        if e.ohne_antwort > 0 {
            teile.push(format!("{} ohne Antwort", e.ohne_antwort));
        }
        if e.inzwischen_geaendert > 0 {
            teile.push(format!(
                "{} inzwischen von Hand zugeordnet",
                e.inzwischen_geaendert
            ));
        }
        if e.vorschlag_bleibt > 0 {
            teile.push(format!(
                "{} unverändert (Vorschlag bleibt)",
                e.vorschlag_bleibt
            ));
        }
        if e.unveraendert > 0 {
            teile.push(format!("{} unverändert", e.unveraendert));
        }
        saetze.push(format!(
            "Die KI hat {} angesehen: {}.",
            mehrzahl(e.gesendet, "Buchung", "Buchungen"),
            teile.join(", ")
        ));
    }
    if !e.neue_kategorien.is_empty() {
        saetze.push(format!(
            "Neu angelegt von der KI: {}.",
            e.neue_kategorien
                .iter()
                .map(|p| format!("„{p}“"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if let Some(grund) = &plan.ohne_ki {
        saetze.push(grund.clone());
    }
    if let Some(grund) = grund {
        saetze.push(grund.text());
    }
    // Warum etwas offen bleibt.
    let mut offen_gruende = Vec::new();
    if e.rueckfragen_buchungen > 0 {
        offen_gruende.push(format!(
            "{} auf Ihre Antwort ({})",
            mehrzahl(
                e.rueckfragen_buchungen,
                "Buchung wartet",
                "Buchungen warten"
            ),
            if e.rueckfragen == 1 {
                "1 Rückfrage".to_string()
            } else if e.rueckfragen > 1 {
                format!("{} Rückfragen", e.rueckfragen)
            } else {
                "Rückfragen von früher".into()
            }
        ));
    }
    if e.ohne_antwort > 0 {
        offen_gruende.push(format!("{} ohne Antwort der KI", e.ohne_antwort));
    }
    if plan.unsicher_geschwaerzt > 0 && plan.fallback != Fallback::Ungeschwaerzt {
        offen_gruende.push(format!(
            "{} nicht gesendet, weil das Schwärzen nicht sicher gelang",
            plan.unsicher_geschwaerzt
        ));
    }
    if e.offen > 0 {
        let rest = e
            .offen
            .saturating_sub(e.rueckfragen_buchungen + e.ohne_antwort + plan.unsicher_geschwaerzt);
        if rest > 0 && (grund.is_some() || plan.ohne_ki.is_some() || e.abgebrochen) {
            offen_gruende.push(format!("{rest} nicht an die KI gegangen"));
        }
        saetze.push(format!(
            "{} ohne Kategorie{}.",
            mehrzahl(e.offen, "Buchung bleibt", "Buchungen bleiben"),
            if offen_gruende.is_empty() {
                String::new()
            } else {
                format!(": {}", offen_gruende.join("; "))
            }
        ));
    } else if !offen_gruende.is_empty() {
        saetze.push(format!("{}.", offen_gruende.join("; ")));
    } else {
        saetze.push(format!(
            "Alle Buchungen {} haben jetzt eine Kategorie.",
            bereich.wo()
        ));
    }
    saetze.join(" ")
}

/// Von der KI angelegte Kategorie zurücknehmen: Buchungen, die die KI ihr zugeordnet hat, sind
/// wieder ohne Kategorie; hängt sonst nichts daran, verschwindet sie, sonst wird sie ausgeblendet.
pub fn neue_kategorie_zuruecknehmen(h: &Haushalt, kategorie_id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let k = kategorien::finden(h, kategorie_id)?;
    let von_ki: bool = h.conn.query_row(
        "SELECT von_ki FROM kategorie WHERE id = ?1",
        params![kategorie_id],
        |r| r.get(0),
    )?;
    if !von_ki {
        return Err(crate::Fehler::Ungueltig(
            "Diese Kategorie hat nicht die KI angelegt.".into(),
        ));
    }
    kategorien::sicher(h, || {
        let frei = h.conn.execute(
            "UPDATE umsatz SET kategorie_id = NULL, kategorie_herkunft = NULL, regel_id = NULL
             WHERE kategorie_id = ?1 AND kategorie_herkunft IN ('ki', 'vorschlag')",
            params![kategorie_id],
        )?;
        let haengt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM umsatz WHERE kategorie_id = ?1)
                 OR EXISTS(SELECT 1 FROM umsatz_teil WHERE kategorie_id = ?1)
                 OR EXISTS(SELECT 1 FROM regel WHERE kategorie_id = ?1)",
            params![kategorie_id],
            |r| r.get(0),
        )?;
        let satz = if haengt {
            kategorien::ausblenden(h, kategorie_id, true)?;
            format!(
                "„{}“ ist ausgeblendet; {} wieder ohne Kategorie. Was von Hand zugeordnet ist, bleibt.",
                k.pfad,
                mehrzahl(frei, "Buchung ist", "Buchungen sind")
            )
        } else {
            kategorien::von_ki_entfernen(h, kategorie_id)?;
            format!(
                "„{}“ ist entfernt; {} wieder ohne Kategorie.",
                k.pfad,
                mehrzahl(frei, "Buchung ist", "Buchungen sind")
            )
        };
        h.protokollieren(
            Quelle::Hand,
            "kategorie",
            &format!("Kategorie der KI zurückgenommen: {}", k.pfad),
        )?;
        kategorien::ohne_kategorie_melden(h)?;
        Ok(satz)
    })
}

/// Von der KI angelegte Kategorien, die noch da sind (für die Seite KI und Automatik).
#[derive(Clone, Debug, Serialize)]
pub struct NeueKategorie {
    pub id: i64,
    pub pfad: String,
    /// „3 Buchungen“
    pub umfang: String,
}

pub fn neue_kategorien(h: &Haushalt) -> Ergebnis<Vec<NeueKategorie>> {
    let mut stmt = h.conn.prepare(
        "SELECT k.id, (SELECT COUNT(*) FROM umsatz u WHERE u.kategorie_id = k.id)
         FROM kategorie k WHERE k.von_ki = 1 AND k.aktiv = 1 ORDER BY k.id",
    )?;
    let zeilen: Vec<(i64, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let alle = kategorien::alle(h)?;
    Ok(zeilen
        .into_iter()
        .filter_map(|(id, n)| {
            alle.iter().find(|k| k.id == id).map(|k| NeueKategorie {
                id,
                pfad: k.pfad.clone(),
                umfang: mehrzahl(n as usize, "Buchung", "Buchungen"),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn k(id: i64, name: &str, eltern: Option<(i64, &str)>, richtung: &str) -> Kategorie {
        Kategorie {
            id,
            name: name.into(),
            eltern_id: eltern.map(|e| e.0),
            richtung: richtung.into(),
            kennung: None,
            aktiv: true,
            pfad: match eltern {
                Some((_, e)) => format!("{e} › {name}"),
                None => name.into(),
            },
        }
    }

    fn liste() -> Vec<Kategorie> {
        vec![
            k(1, "Mobilität", None, "ausgabe"),
            k(2, "Tanken", Some((1, "Mobilität")), "ausgabe"),
            k(3, "Freizeit", None, "ausgabe"),
            k(4, "Sport", Some((3, "Freizeit")), "ausgabe"),
            k(5, "Sport", None, "ausgabe"),
        ]
    }

    #[test]
    fn kategorie_als_kennung_zahl_oder_name() {
        let l = liste();
        assert_eq!(kategorie_lesen(&json!("k2"), &l), Some(2));
        assert_eq!(kategorie_lesen(&json!("K2"), &l), Some(2));
        assert_eq!(kategorie_lesen(&json!("2"), &l), Some(2));
        assert_eq!(kategorie_lesen(&json!(2), &l), Some(2));
        assert_eq!(kategorie_lesen(&json!("k99"), &l), None);
        assert_eq!(kategorie_lesen(&json!("Mobilität › Tanken"), &l), Some(2));
        assert_eq!(kategorie_lesen(&json!("Mobilität > Tanken"), &l), Some(2));
        assert_eq!(kategorie_lesen(&json!("mobilität/tanken"), &l), Some(2));
        assert_eq!(kategorie_lesen(&json!("Tanken"), &l), Some(2));
        // „Sport“ ist genau der Pfad der Hauptkategorie; „Freizeit › Sport“ die Unterkategorie.
        assert_eq!(kategorie_lesen(&json!("Sport"), &l), Some(5));
        assert_eq!(kategorie_lesen(&json!("Freizeit › Sport"), &l), Some(4));
        assert_eq!(kategorie_lesen(&json!("Backwaren"), &l), None);
        assert_eq!(kategorie_lesen(&json!(null), &l), None);
    }

    #[test]
    fn antworten_aller_arten_werden_gelesen() {
        let l = liste();
        let a = antwort_lesen(
            &json!({"ergebnisse": [
                {"nr": 1, "kategorie": "k2", "sicherheit": "85 %"},
                {"nr": "2", "neu": {"name": "Haustiere", "haupt": "k3"}, "sicherheit": 0.8},
                {"nr": 3, "frage": "Wofür?", "antworten": ["k2", "Sport", "k99"]},
                {"nr": 4, "kategorie": null},
                {"nr": 5, "kategorie": "k99"},
                {"nr": 6, "kategorie": "k2"},
                {"nr": 1, "kategorie": "k4", "sicherheit": 99},
                {"nr": 17, "kategorie": "k2"}
            ]}),
            &[1, 2, 3, 4, 5, 6],
            &l,
        )
        .unwrap();
        assert_eq!(
            a[&1],
            Antwort::Kategorie {
                id: 2,
                sicherheit: 85
            }
        );
        assert_eq!(
            a[&2],
            Antwort::Neu {
                name: "Haustiere".into(),
                haupt: 3,
                sicherheit: 80
            }
        );
        assert_eq!(
            a[&3],
            Antwort::Frage {
                frage: "Wofür?".into(),
                antworten: vec![2, 5]
            }
        );
        assert_eq!(a[&4], Antwort::Keine);
        assert!(!a.contains_key(&5), "erfundene Kennung zählt als fehlend");
        assert_eq!(
            a[&6],
            Antwort::Kategorie {
                id: 2,
                sicherheit: 50
            }
        );
        assert!(!a.contains_key(&17));
        // Alte Form und eine bloße Liste gehen auch.
        assert!(
            antwort_lesen(
                &json!({"zuordnungen": [{"nr": 1, "kategorie": "k2"}]}),
                &[1],
                &l
            )
            .unwrap()
            .contains_key(&1)
        );
        assert!(
            antwort_lesen(&json!({"liste": [{"nr": 1, "kategorie": "k2"}]}), &[1], &l)
                .unwrap()
                .contains_key(&1)
        );
        assert!(antwort_lesen(&json!({"text": "keine Ahnung"}), &[1], &l).is_none());
    }

    #[test]
    fn namen_fuer_neue_kategorien() {
        assert!(name_brauchbar("Haustiere"));
        assert!(!name_brauchbar("X"));
        assert!(!name_brauchbar("123"));
        assert!(!name_brauchbar("A › B"));
        assert!(!name_brauchbar(&"a".repeat(41)));
    }
}
