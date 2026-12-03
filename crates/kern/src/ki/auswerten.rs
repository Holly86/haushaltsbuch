//! Schritt 7 · A: „Was möchten Sie wissen?“ – die KI übersetzt eine Frage in **eine Abfrage** aus
//! dem festen Vorrat der Auswertungen (Kennzahl, Gruppe, Zeitraum, Filter, Darstellung). Sie
//! bekommt keine Beträge und rechnet nichts. Das Programm liest die Antwort tolerant (Denk-Text,
//! Codeblock, Sätze davor und danach, Namen statt Kennungen), prüft jede Angabe gegen den Vorrat
//! und rechnet selbst ([`crate::auswertung::rechnen`]).
//!
//! Ohne KI (oder wenn sie nicht antwortet) erkennt das Programm einfache Stichworte
//! ([`crate::auswertung::stichworte`]) – die Eingabezeile funktioniert immer.

use super::protokoll::{self, Auftrag};
use super::schwaerzen::{self, Fallback};
use super::{INHALT_REGEL, als_dokument};
use crate::auswertung::abfrage::{
    self, Abfrage, Darstellung, Gruppe, Kennzahl, kategorie_finden, kategorie_wert,
};
use crate::auswertung::rechnen::AuswertungErgebnis;
use crate::auswertung::{self as auswertung, stichworte};
use crate::datum::{self, Tag};
use crate::kategorien::{self, normal};
use crate::{Ergebnis, Fehler, Haushalt};
use serde::Serialize;
use serde_json::Value;

/// Kennung im KI-Protokoll.
pub const KI_AKTION: &str = "auswertung";
/// So lang darf eine Frage sein (Zeichen).
pub const HOECHSTENS_ZEICHEN: usize = 300;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FrageAntwort {
    /// Das gerechnete Ergebnis (mit der geprüften Abfrage als Filter-Chips).
    pub ergebnis: Option<AuswertungErgebnis>,
    /// „ki“, „stichworte“ oder „vorschau“.
    pub quelle: String,
    /// Satz für die Oberfläche.
    pub text: String,
    /// „gut“, „info“ oder „achtung“.
    pub ton: String,
    /// Was erkannt wurde, in Klartext.
    pub verstanden: Vec<String>,
    /// Was die Prüfung verworfen hat, je ein Satz.
    pub verworfen: Vec<String>,
    /// Vorschlag für den Titel einer Kachel.
    pub titel: String,
}

// ── Antwort tolerant lesen ──────────────────────────────────────────────────

/// Entfernt Denk-Text (`<think>…</think>`, `<thinking>…</thinking>`); ein nicht geschlossener
/// Denk-Block am Anfang nimmt alles bis zum Ende mit.
fn ohne_denken(text: &str) -> String {
    let mut t = text.to_string();
    for (auf, zu) in [("<think>", "</think>"), ("<thinking>", "</thinking>")] {
        while let Some(a) = t.find(auf) {
            match t[a..].find(zu) {
                Some(z) => t.replace_range(a..a + z + zu.len(), " "),
                None => t.truncate(a),
            }
        }
        // Manche Modelle schicken nur das schließende Zeichen (der Anfang steckt im Vorlauf).
        if let Some(z) = t.find(zu) {
            t.replace_range(..z + zu.len(), " ");
        }
    }
    t
}

/// Alle Abschnitte `{ … }` auf oberster Ebene (Klammern in Texten zählen nicht).
fn objekte(text: &str) -> Vec<&str> {
    let mut liste = Vec::new();
    let mut tiefe = 0usize;
    let mut anfang = None;
    let mut in_text = false;
    let mut maskiert = false;
    for (i, c) in text.char_indices() {
        if in_text {
            match c {
                _ if maskiert => maskiert = false,
                '\\' => maskiert = true,
                '"' => in_text = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' if tiefe > 0 => in_text = true,
            '{' => {
                if tiefe == 0 {
                    anfang = Some(i);
                }
                tiefe += 1;
            }
            '}' if tiefe > 0 => {
                tiefe -= 1;
                if tiefe == 0
                    && let Some(a) = anfang.take()
                {
                    liste.push(&text[a..=i]);
                }
            }
            _ => {}
        }
    }
    liste
}

/// Entfernt Kommas vor `}` oder `]` (häufiger Fehler kleiner Modelle).
fn ohne_schlusskomma(t: &str) -> String {
    let mut aus = String::with_capacity(t.len());
    let zeichen: Vec<char> = t.chars().collect();
    let mut in_text = false;
    let mut i = 0;
    while i < zeichen.len() {
        let c = zeichen[i];
        if c == '"' && (i == 0 || zeichen[i - 1] != '\\') {
            in_text = !in_text;
        }
        if c == ',' && !in_text {
            let naechstes = zeichen[i + 1..].iter().find(|x| !x.is_whitespace());
            if matches!(naechstes, Some('}') | Some(']')) {
                i += 1;
                continue;
            }
        }
        aus.push(c);
        i += 1;
    }
    aus
}

/// Liest ein JSON-Objekt aus einer unordentlichen Antwort: Denk-Text, Codeblock, Sätze davor
/// und danach, Kommas am Ende. Bei mehreren Objekten gewinnt das erste, das nach einer Abfrage
/// aussieht.
pub fn json_aus_text(text: &str) -> Option<Value> {
    let t = ohne_denken(text);
    let mut kandidaten: Vec<Value> = Vec::new();
    for o in objekte(&t) {
        let v = serde_json::from_str::<Value>(o)
            .ok()
            .or_else(|| serde_json::from_str::<Value>(&ohne_schlusskomma(o)).ok());
        if let Some(v) = v.filter(Value::is_object) {
            kandidaten.push(v);
        }
    }
    let sieht_aus_wie_abfrage = |v: &Value| {
        ["kennzahl", "abfrage", "gruppe"]
            .iter()
            .any(|f| v.get(f).is_some())
    };
    kandidaten
        .iter()
        .find(|v| sieht_aus_wie_abfrage(v))
        .or(kandidaten.first())
        .cloned()
}

fn text_von(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
    .filter(|s| !s.is_empty())
}

fn kennzahl_lesen(t: &str) -> Option<Kennzahl> {
    let n = normal(t).replace(' ', "_");
    Kennzahl::aus_kennung(&n).or(match n.as_str() {
        "ausgabe" | "kosten" => Some(Kennzahl::Ausgaben),
        "einnahme" | "eingänge" => Some(Kennzahl::Einnahmen),
        "einnahmen_und_ausgaben" | "ausgaben_und_einnahmen" | "einnahmen_ausgaben_je_monat" => {
            Some(Kennzahl::EinnahmenAusgaben)
        }
        "überschuss" | "saldo" | "differenz" => Some(Kennzahl::Ueberschuss),
        "kontostände" | "kontostaende" | "stand" | "guthaben" => Some(Kennzahl::Kontostand),
        "bargeld" | "barabhebung" | "abhebungen" => Some(Kennzahl::Barabhebungen),
        _ => None,
    })
}

fn gruppe_lesen(t: &str) -> Option<Gruppe> {
    let n = normal(t).replace(' ', "_");
    let n = n
        .trim_start_matches("je_")
        .trim_start_matches("nach_")
        .trim_start_matches("pro_");
    Gruppe::aus_kennung(n).or(match n {
        "kategorien" | "hauptkategorie" => Some(Gruppe::Kategorie),
        "unterkategorien" => Some(Gruppe::Unterkategorie),
        "monate" | "monatlich" => Some(Gruppe::Monat),
        "wochen" | "wöchentlich" => Some(Gruppe::Woche),
        "gegenparteien" | "händler" | "empfänger" => Some(Gruppe::Gegenpartei),
        "konten" => Some(Gruppe::Konto),
        "personen" => Some(Gruppe::Person),
        "keine" | "summe" | "insgesamt" => Some(Gruppe::Gesamt),
        _ => None,
    })
}

fn darstellung_lesen(t: &str) -> Option<Darstellung> {
    let n = normal(t);
    Darstellung::aus_kennung(&n).or(match n.as_str() {
        "kreis" | "torte" | "donut" | "kuchen" | "ringdiagramm" => Some(Darstellung::Ring),
        "säulen" | "balkendiagramm" => Some(Darstellung::Balken),
        "linien" | "verlauf" | "liniendiagramm" => Some(Darstellung::Linie),
        "liste" => Some(Darstellung::Tabelle),
        _ => None,
    })
}

fn zeitraum_lesen(v: &Value, heute: Tag) -> Option<String> {
    let roh = match v {
        Value::Object(o) => {
            let von = o.get("von").and_then(text_von)?;
            let bis = o.get("bis").and_then(text_von)?;
            format!("{von}..{bis}")
        }
        andere => text_von(andere)?,
    };
    let roh = roh.trim().to_lowercase();
    let mut versuche = vec![roh.replace(' ', "_"), roh.clone()];
    for trenner in [" bis ", " - ", " – ", "/"] {
        if let Some((a, b)) = roh.split_once(trenner) {
            versuche.push(format!("{}..{}", a.trim(), b.trim()));
        }
    }
    versuche
        .iter()
        .find_map(|v| abfrage::zeitraum_normal(v, heute))
}

/// Abfrage aus der Antwort, verworfene Angaben (je ein Satz) und der Titel-Vorschlag der KI.
pub(crate) type Gelesen = (Abfrage, Vec<String>, Option<String>);

/// Liest die Abfrage aus der (schon tolerant gelesenen) Antwort. Jede Angabe wird gegen den
/// Vorrat geprüft; Unbekanntes wird verworfen und genannt. `None`: keine Kennzahl erkennbar.
pub(crate) fn abfrage_aus_json(
    h: &Haushalt,
    heute: Tag,
    json: &Value,
    zurueck: &dyn Fn(&str) -> String,
) -> Ergebnis<Option<Gelesen>> {
    let v = json
        .get("abfrage")
        .filter(|a| a.is_object())
        .unwrap_or(json);
    let mut verworfen = Vec::new();
    let Some(kennzahl) = v
        .get("kennzahl")
        .and_then(text_von)
        .and_then(|t| kennzahl_lesen(&t))
    else {
        return Ok(None);
    };
    let mut a = Abfrage::neu(kennzahl, Gruppe::Kategorie);

    // Kategorien: Kennung, „id:42“, Name oder Pfad.
    let alle = kategorien::alle(h)?;
    let roh_kategorien: Vec<String> = match v.get("kategorien").or(v.get("kategorie")) {
        Some(Value::Array(l)) => l.iter().filter_map(text_von).collect(),
        Some(x) => text_von(x).into_iter().collect(),
        None => Vec::new(),
    };
    for k in roh_kategorien.iter().take(8) {
        let k = zurueck(k);
        if normal(&k) == "ohne" || normal(&k) == "ohne kategorie" {
            a.kategorien.push("ohne".into());
            continue;
        }
        let gefunden = kategorie_finden(&alle, &k).or_else(|| {
            let n = normal(&k);
            alle.iter()
                .find(|x| normal(&x.pfad) == n)
                .or_else(|| alle.iter().find(|x| normal(&x.name) == n))
        });
        match gefunden {
            Some(x) if x.kennung.as_deref() != Some(kategorien::UMBUCHUNG) => {
                a.kategorien.push(kategorie_wert(x))
            }
            _ => verworfen.push(format!("Die Kategorie „{k}“ gibt es nicht.")),
        }
    }

    let gruppe = v.get("gruppe").and_then(text_von);
    a.gruppe = match gruppe.as_deref().map(gruppe_lesen) {
        Some(Some(g)) => g,
        anders => {
            if let Some(None) = anders {
                verworfen.push(format!(
                    "Die Gruppe „{}“ gibt es nicht.",
                    gruppe.unwrap_or_default()
                ));
            }
            match kennzahl {
                Kennzahl::Ausgaben | Kennzahl::Einnahmen if a.kategorien.is_empty() => {
                    Gruppe::Kategorie
                }
                Kennzahl::Kontostand => Gruppe::Woche,
                _ => Gruppe::Monat,
            }
        }
    };
    a.aufteilung = v
        .get("aufteilung")
        .and_then(text_von)
        .and_then(|t| gruppe_lesen(&t))
        .filter(|g| *g != Gruppe::Gesamt);

    if let Some(z) = v.get("zeitraum").filter(|z| !z.is_null()) {
        match zeitraum_lesen(z, heute) {
            Some(z) => a.zeitraum = z,
            None => verworfen.push(format!(
                "Den Zeitraum „{}“ kennt das Programm nicht; gezeigt wird dieses Jahr.",
                text_von(z).unwrap_or_else(|| z.to_string())
            )),
        }
    }

    // Konto: „k3“, 3 oder der Name.
    if let Some(k) = v.get("konto").and_then(text_von) {
        let k = zurueck(&k);
        let id = k
            .trim_start_matches(['k', 'K'])
            .parse::<i64>()
            .ok()
            .filter(|_| k.len() <= 6);
        let mut stmt = h
            .conn
            .prepare("SELECT id, name FROM konto WHERE aktiv = 1")?;
        let konten: Vec<(i64, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        match konten
            .iter()
            .find(|(i, n)| Some(*i) == id || normal(n) == normal(&k))
        {
            Some((i, _)) => a.konto = Some(*i),
            None if ["alle", "alle konten", ""].contains(&normal(&k).as_str()) => {}
            None => verworfen.push(format!("Das Konto „{k}“ gibt es nicht.")),
        }
    }

    // Person: „person:1“, „p1“, Name (auch als Platzhalter der Schwärzung) oder „gemeinsam“.
    if let Some(p) = v.get("person").and_then(text_von) {
        let p = zurueck(&p);
        let n = normal(&p);
        let mut stmt = h.conn.prepare("SELECT id, name FROM person")?;
        let personen: Vec<(i64, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let id = p
            .strip_prefix("person:")
            .or(p.strip_prefix('p'))
            .and_then(|i| i.trim().parse::<i64>().ok());
        if n == "gemeinsam" || n == "gemeinsame konten" {
            a.person = "gemeinsam".into();
        } else if ["alle", "alle personen", ""].contains(&n.as_str()) {
        } else if let Some((i, _)) = personen
            .iter()
            .find(|(i, name)| Some(*i) == id || normal(name) == n)
        {
            a.person = format!("person:{i}");
        } else {
            verworfen.push(format!("Die Person „{p}“ gibt es nicht."));
        }
    }

    if let Some(t) = v.get("text").and_then(text_von) {
        a.text = zurueck(&t)
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
    }
    if let Some(d) = v.get("darstellung").and_then(text_von) {
        a.darstellung = darstellung_lesen(&d);
    }
    let titel = v.get("titel").and_then(text_von).map(|t| {
        zurueck(&t)
            .chars()
            .filter(|c| !c.is_control())
            .take(60)
            .collect::<String>()
    });
    Ok(Some((a, verworfen, titel)))
}

// ── Anweisung und Vorrat ────────────────────────────────────────────────────

fn anweisung() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, eine Frage zu den eigenen Finanzen in EINE Abfrage für \
         ein Diagramm zu übersetzen. Gerechnet wird nicht von dir, sondern vom Programm; nenne nie Beträge. \
         {INHALT_REGEL} Der Inhalt besteht aus HEUTE, FRAGE und dem Vorrat: KENNZAHLEN, GRUPPEN, AUFTEILUNG, \
         ZEITRAEUME, DARSTELLUNGEN, KATEGORIEN (Kennung = Name), KONTEN (Kennung = Name), PERSONEN. \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"kennzahl\": \"ausgaben\", \"gruppe\": \"monat\", \"aufteilung\": null, \"zeitraum\": \"dieses_jahr\", \
         \"kategorien\": [\"mobilitaet.tanken\"], \"konto\": null, \"person\": \"\", \"text\": \"\", \
         \"darstellung\": \"balken\", \"titel\": \"Tanken je Monat\"}}. \
         Nur Werte aus dem Vorrat. \"aufteilung\" nur zusammen mit gruppe monat oder woche. \"text\" sucht \
         in Gegenpartei und Verwendungszweck (z. B. ein Händlername aus der Frage), sonst leer. \
         \"titel\" ist ein kurzer deutscher Titel (höchstens 40 Zeichen). Ohne Zeitangabe in der Frage gilt \
         dieses_jahr. Beispiele: „Was habe ich dieses Jahr für Tanken ausgegeben, je Monat?“ → kennzahl \
         ausgaben, gruppe monat, zeitraum dieses_jahr, kategorien [Kennung von Tanken]. „Wofür geben wir \
         am meisten aus?“ → kennzahl ausgaben, gruppe kategorie, darstellung ring. „Wie hat sich unser \
         Kontostand entwickelt?“ → kennzahl kontostand, gruppe woche, darstellung linie."
    )
}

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
            .map(|k| (kategorie_wert(&k), k.pfad))
            .collect(),
    );
    let mut stmt = h
        .conn
        .prepare("SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    let konten = liste(
        stmt.query_map([], |r| Ok((format!("k{}", r.get::<_, i64>(0)?), r.get(1)?)))?
            .collect::<Result<_, _>>()?,
    );
    let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
    let mut personen: Vec<(String, String)> = stmt
        .query_map([], |r| {
            Ok((format!("person:{}", r.get::<_, i64>(0)?), r.get(1)?))
        })?
        .collect::<Result<_, _>>()?;
    personen.push(("gemeinsam".into(), "gemeinsame Konten".into()));
    let kennzahlen = Kennzahl::ALLE
        .iter()
        .map(|k| format!("{} ({})", k.kennung(), k.text()))
        .collect::<Vec<_>>()
        .join(", ");
    let gruppen = Gruppe::ALLE
        .iter()
        .map(|g| format!("{} ({})", g.kennung(), g.text()))
        .collect::<Vec<_>>()
        .join(", ");
    let zeitraeume = abfrage::ZEITRAEUME
        .iter()
        .map(|(k, _)| *k)
        .collect::<Vec<_>>()
        .join(", ");
    let darstellungen = Darstellung::ALLE
        .iter()
        .map(|d| d.kennung())
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "HEUTE: {}\nFRAGE: {frage}\n\nKENNZAHLEN: {kennzahlen}\nGRUPPEN: {gruppen}\n\
         AUFTEILUNG: kategorie, konto, person oder null\n\
         ZEITRAEUME: {zeitraeume}, JJJJ, JJJJ-MM, JJJJ-MM-TT..JJJJ-MM-TT\n\
         DARSTELLUNGEN: {darstellungen}\n\nKATEGORIEN:\n{kategorien}\n\nKONTEN:\n{konten}\n\n\
         PERSONEN:\n{}",
        datum::iso(heute),
        liste(personen)
    ))
}

// ── Ablauf ──────────────────────────────────────────────────────────────────

fn frage_pruefen(frage: &str) -> Ergebnis<String> {
    let frage: String = frage
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    if frage.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte eine Frage eingeben, z. B. „Tanken 2026 je Monat“.".into(),
        ));
    }
    if frage.chars().count() > HOECHSTENS_ZEICHEN {
        return Err(Fehler::Ungueltig(format!(
            "Bitte die Frage kürzer fassen (höchstens {HOECHSTENS_ZEICHEN} Zeichen)."
        )));
    }
    Ok(frage)
}

/// Ohne KI: Stichworte erkennen, prüfen, rechnen. `vorweg` erklärt, warum nicht die KI antwortet.
fn nach_stichworten(
    h: &Haushalt,
    heute: Tag,
    frage: &str,
    vorweg: &str,
    ton: &str,
) -> Ergebnis<FrageAntwort> {
    let e = stichworte::erkennen(h, heute, frage)?;
    let ergebnis = auswertung::rechnen(h, heute, &e.abfrage)?;
    let text = if e.etwas {
        format!("{vorweg}Nach Stichworten erkannt – die Filter oben lassen sich ändern.")
    } else {
        format!(
            "{vorweg}Darin ließ sich nichts Bestimmtes erkennen; gezeigt wird {}. Tipp: Kategorie, Zeitraum und „je Monat“ nennen.",
            ergebnis.titel
        )
    };
    Ok(FrageAntwort {
        titel: ergebnis.titel.clone(),
        ergebnis: Some(ergebnis),
        quelle: "stichworte".into(),
        text,
        ton: if e.etwas {
            ton.to_string()
        } else {
            "info".into()
        },
        verstanden: e.verstanden,
        verworfen: Vec::new(),
    })
}

/// Rechnet die Abfrage aus einer (tolerant gelesenen) KI-Antwort. `None`, wenn keine Abfrage darin steckt.
fn aus_antwort(
    h: &Haushalt,
    heute: Tag,
    json: &Value,
    zurueck: &dyn Fn(&str) -> String,
    quelle: &str,
) -> Ergebnis<Option<FrageAntwort>> {
    let Some((a, verworfen, titel)) = abfrage_aus_json(h, heute, json, zurueck)? else {
        return Ok(None);
    };
    let ergebnis = match auswertung::rechnen(h, heute, &a) {
        Ok(e) => e,
        Err(Fehler::Ungueltig(_)) => return Ok(None),
        Err(f) => return Err(f),
    };
    let verstanden = ergebnis.chips.iter().map(|c| c.text.clone()).collect();
    Ok(Some(FrageAntwort {
        titel: titel
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| ergebnis.titel.clone()),
        ergebnis: Some(ergebnis),
        quelle: quelle.into(),
        text: "Die KI hat die Frage in Filter übersetzt; gerechnet hat das Programm. Die Filter oben lassen sich ändern.".into(),
        ton: if verworfen.is_empty() { "gut" } else { "info" }.into(),
        verstanden,
        verworfen,
    }))
}

/// Verarbeitet eine rohe Antwort (so, wie ein Modell sie schickt) – für die Vorschau und Tests.
/// Ohne Netz, ohne Protokoll.
pub fn antwort_verarbeiten(
    h: &Haushalt,
    heute: Tag,
    frage: &str,
    roh: &str,
) -> Ergebnis<FrageAntwort> {
    let frage = frage_pruefen(frage)?;
    let gelesen = match json_aus_text(roh) {
        Some(json) => aus_antwort(h, heute, &json, &|t| t.to_string(), "vorschau")?,
        None => None,
    };
    match gelesen {
        Some(a) => Ok(a),
        None => nach_stichworten(
            h,
            heute,
            &frage,
            "Die Antwort der KI war nicht verwertbar. ",
            "info",
        ),
    }
}

/// Beantwortet eine Frage: mit KI (nur Abfrage, geprüft) oder ohne KI nach Stichworten.
pub fn fragen(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<FrageAntwort> {
    let frage = frage_pruefen(frage)?;
    if !super::erklaeren::bereit(h)? {
        return nach_stichworten(h, heute, &frage, "Die KI ist aus. ", "info");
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
            "achtung",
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
            return nach_stichworten(h, heute, &frage, &format!("{} ", grund.text()), "achtung");
        }
    };
    // Die Antwort kann außen herum unordentlich sein oder die Abfrage verschachtelt enthalten.
    let json = match e.json.get("antwort").and_then(Value::as_str) {
        Some(t) => json_aus_text(t).unwrap_or(e.json.clone()),
        None => e.json.clone(),
    };
    let zurueck = |t: &str| liste.zurueck(t);
    match aus_antwort(h, heute, &json, &zurueck, "ki")? {
        Some(antwort) => {
            if !e.wiederverwendet {
                protokoll::hinweis_setzen(
                    h,
                    e.auftrag_id,
                    "Abfrage geprüft, vom Programm gerechnet.",
                )?;
            }
            Ok(antwort)
        }
        None => {
            if !e.wiederverwendet {
                protokoll::unbrauchbar(h, e.auftrag_id, "Keine prüfbare Abfrage in der Antwort.")?;
            }
            nach_stichworten(
                h,
                heute,
                &frage,
                "Die Antwort der KI war nicht verwertbar. ",
                "achtung",
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denk_text_codeblock_und_saetze_werden_ueberlesen() {
        let roh = "<think>Der Nutzer will Tanken {pro Monat}. Ich wähle …</think>\n\
                   Gern! Hier ist die Abfrage:\n```json\n{\"kennzahl\": \"ausgaben\", \"gruppe\": \"monat\",}\n```\nViel Erfolg.";
        let v = json_aus_text(roh).unwrap();
        assert_eq!(v["kennzahl"], "ausgaben");
        assert_eq!(v["gruppe"], "monat");
    }

    #[test]
    fn nicht_geschlossener_denk_text_und_klammern_in_texten() {
        assert!(json_aus_text("<think>noch am Überlegen {\"kennzahl\": \"x\"}").is_none());
        let v =
            json_aus_text("Antwort: {\"kennzahl\": \"ausgaben\", \"text\": \"a } b\"} – fertig")
                .unwrap();
        assert_eq!(v["text"], "a } b");
        // Nur das schließende Zeichen: alles davor ist Denk-Text.
        let v = json_aus_text("Überlegung {kaputt}</think>{\"kennzahl\": \"einnahmen\"}").unwrap();
        assert_eq!(v["kennzahl"], "einnahmen");
    }

    #[test]
    fn das_objekt_mit_der_abfrage_gewinnt() {
        let v = json_aus_text("{\"hinweis\": 1} und dann {\"kennzahl\": \"kontostand\"}").unwrap();
        assert_eq!(v["kennzahl"], "kontostand");
        assert!(json_aus_text("Kein JSON hier.").is_none());
    }

    #[test]
    fn namen_statt_kennungen() {
        assert_eq!(
            kennzahl_lesen("Einnahmen und Ausgaben"),
            Some(Kennzahl::EinnahmenAusgaben)
        );
        assert_eq!(kennzahl_lesen("Überschuss"), Some(Kennzahl::Ueberschuss));
        assert_eq!(gruppe_lesen("je Monat"), Some(Gruppe::Monat));
        assert_eq!(gruppe_lesen("nach Kategorie"), Some(Gruppe::Kategorie));
        assert_eq!(darstellung_lesen("Torte"), Some(Darstellung::Ring));
        assert_eq!(kennzahl_lesen("Wetter"), None);
    }
}
