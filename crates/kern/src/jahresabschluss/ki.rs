//! Schritt 8 · J: Die KI schlägt fehlende Bescheinigungen vor – nur Vorschläge, nichts wird von
//! selbst aufgenommen.
//!
//! Gesendet wird eine nummerierte Liste der Quellen (Verträge mit Art, Gehalts-Planposten, Konten,
//! Betriebe) und was schon erwartet wird – geschwärzt, ohne Beträge. Die KI antwortet mit der
//! Nummer der Quelle und dem Namen der Bescheinigung. Übernommen wird ein Vorschlag nur, wenn die
//! Nummer zu einer Quelle gehört (der Aussteller kommt aus dem Haushalt, nie aus der Antwort), der
//! Text kurz ist, keinen Betrag nennt und nicht schon erwartet wird. Ohne KI geht alles von Hand
//! („+ Bescheinigung ergänzen“). Gefragt wird über den Vorabruf (`ki::vorabruf`), also ohne den
//! Haushalt beim Warten zu sperren.

use super::{Erwartet, erwartete};
use crate::datum::Tag;
use crate::ki::protokoll::{self, Auftrag, Grund};
use crate::ki::schwaerzen::{self, Fallback};
use crate::ki::{INHALT_REGEL, als_dokument};
use crate::steuermappe::{self, pruefen::versicherer_gleich};
use crate::suche::normalisieren;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::Serialize;
use serde_json::Value;

/// Kennung der Aktion im Protokoll der KI.
pub const KI_AKTION: &str = "bescheinigungen_vorschlagen";
/// Höchstens so viele Vorschläge je Antwort.
pub const HOECHSTENS: usize = 8;

/// Eine Quelle, zu der eine Bescheinigung gehören kann.
#[derive(Clone, Debug)]
struct Herkunft {
    /// „Vertrag (Versicherung): Hausrat und Haftpflicht · Versicherung Muster AG“
    text: String,
    aussteller: String,
    person_id: Option<i64>,
}

/// Ein geprüfter Vorschlag der KI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KiVorschlag {
    /// „Jahresbescheinigung der Kita“
    pub titel: String,
    pub aussteller: String,
    pub grund: String,
    pub person_id: Option<i64>,
    /// „für Tom“ oder „gemeinsam“
    pub person: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KiErgebnis {
    pub jahr: i32,
    pub vorschlaege: Vec<KiVorschlag>,
    /// Satz über das Ergebnis („Die KI schlägt 2 Bescheinigungen vor …“) oder warum es keins gibt.
    pub text: String,
    /// `info`, `gut` oder `achtung`.
    pub ton: String,
}

fn ergebnis(jahr: i32, text: &str, ton: &str) -> KiErgebnis {
    KiErgebnis {
        jahr,
        vorschlaege: Vec::new(),
        text: text.into(),
        ton: ton.into(),
    }
}

fn person_zum_besitzer(h: &Haushalt, besitzer: &str) -> Ergebnis<Option<i64>> {
    Ok(steuermappe::personen(h)?
        .into_iter()
        .find(|p| normalisieren(&p.name) == normalisieren(besitzer))
        .map(|p| p.id))
}

/// Die Quellen eines Jahres: Verträge, Planposten mit Einnahmen, Konten, Betriebe.
fn herkuenfte(h: &Haushalt, jahr: i32) -> Ergebnis<Vec<Herkunft>> {
    let von = format!("{jahr}-01-01");
    let bis = format!("{jahr}-12-31");
    let mut liste = Vec::new();
    let mut stmt = h.conn.prepare(
        "SELECT v.art, v.name, v.anbieter, k.besitzer, COALESCE(kat.name, '')
         FROM vertrag v JOIN konto k ON k.id = v.konto_id
         LEFT JOIN planposten p ON p.id = v.planposten_id
         LEFT JOIN kategorie kat ON kat.id = p.kategorie_id
         WHERE v.erste_faelligkeit <= ?2
           AND (v.beendet_zum IS NULL OR v.beendet_zum >= ?1)
           AND (v.letzte_faelligkeit IS NULL OR v.letzte_faelligkeit >= ?1)
         ORDER BY v.id",
    )?;
    let zeilen: Vec<(String, String, String, String, String)> = stmt
        .query_map(params![von, bis], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    for (art, name, anbieter, besitzer, kategorie) in zeilen {
        let art = match art.as_str() {
            "kredit" => "Kredit",
            "ratenkauf" => "Ratenkauf",
            "versicherung" => "Versicherung",
            "abo" => "Abo",
            _ => "Sonstiger Vertrag",
        };
        let mut text = format!("Vertrag ({art}): {name}");
        if !anbieter.trim().is_empty() {
            text.push_str(&format!(" · {}", anbieter.trim()));
        }
        if !kategorie.is_empty() {
            text.push_str(&format!(" · Kategorie {kategorie}"));
        }
        liste.push(Herkunft {
            text,
            aussteller: if anbieter.trim().is_empty() {
                name
            } else {
                anbieter.trim().to_string()
            },
            person_id: person_zum_besitzer(h, &besitzer)?,
        });
    }
    let mut stmt = h.conn.prepare(
        "SELECT p.name, p.suchtext, p.person_id, COALESCE(kat.name, '') FROM planposten p
         LEFT JOIN kategorie kat ON kat.id = p.kategorie_id
         WHERE p.richtung = 'einnahme' AND p.ab <= ?2 AND (p.bis IS NULL OR p.bis >= ?1)
         ORDER BY p.id",
    )?;
    let zeilen: Vec<(String, String, Option<i64>, String)> = stmt
        .query_map(params![von, bis], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    for (name, suchtext, person_id, kategorie) in zeilen {
        liste.push(Herkunft {
            text: format!("Regelmäßige Einnahme: {name} · Kategorie {kategorie}"),
            aussteller: if suchtext.trim().is_empty() {
                name
            } else {
                suchtext.trim().to_string()
            },
            person_id,
        });
    }
    let mut stmt = h.conn.prepare(
        "SELECT name, bank, art, besitzer FROM konto WHERE aktiv = 1 AND anfangsdatum <= ?1
           AND art IN ('tagesgeld', 'kredit') ORDER BY sortierung, id",
    )?;
    let zeilen: Vec<(String, String, String, String)> = stmt
        .query_map(params![bis], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    for (name, bank, art, besitzer) in zeilen {
        liste.push(Herkunft {
            text: format!(
                "Konto ({}): {name}{}",
                if art == "kredit" {
                    "Kredit"
                } else {
                    "Tagesgeld"
                },
                if bank.trim().is_empty() {
                    String::new()
                } else {
                    format!(" · {}", bank.trim())
                }
            ),
            aussteller: if bank.trim().is_empty() {
                name
            } else {
                bank.trim().to_string()
            },
            person_id: person_zum_besitzer(h, &besitzer)?,
        });
    }
    let mut stmt = h.conn.prepare(
        "SELECT b.name, b.taetigkeit, b.person_id FROM betrieb b WHERE b.aktiv = 1 ORDER BY b.id",
    )?;
    let zeilen: Vec<(String, String, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (name, taetigkeit, person_id) in zeilen {
        liste.push(Herkunft {
            text: format!("Betrieb: {name} · {taetigkeit}"),
            aussteller: name,
            person_id: Some(person_id),
        });
    }
    Ok(liste)
}

fn anweisung(jahr: i32) -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch beim Steuer-Jahresabschluss {jahr}. {INHALT_REGEL} \
         Der Inhalt hat zwei Teile: QUELLEN (nummerierte Verträge, Einnahmen, Konten und Betriebe des Haushalts) \
         und ERWARTET (Bescheinigungen, die schon in der Liste stehen). Nenne Bescheinigungen oder Jahresbelege, \
         die zu einer Quelle gehören und für die Einkommensteuererklärung {jahr} gebraucht werden könnten, \
         aber unter ERWARTET fehlen. Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"vorschlaege\": [{{\"nr\": 3, \"bescheinigung\": \"…\", \"grund\": \"…\"}}]}}. \
         \"nr\" ist die Nummer der Quelle, \"bescheinigung\" ein kurzer Name (höchstens acht Wörter), \
         \"grund\" ein kurzer Satz, wofür sie gebraucht wird. Nenne keine Beträge und rechne nichts. \
         Höchstens {HOECHSTENS} Vorschläge; wenn nichts fehlt, eine leere Liste."
    )
}

fn inhalt(herkuenfte: &[Herkunft], schon: &[Erwartet]) -> String {
    let mut t = String::from("QUELLEN\n");
    for (i, x) in herkuenfte.iter().enumerate() {
        t.push_str(&format!("{}. {}\n", i + 1, x.text));
    }
    t.push_str("\nERWARTET\n");
    if schon.is_empty() {
        t.push_str("(noch nichts)\n");
    }
    for e in schon {
        t.push_str(&format!("- {} · {}\n", e.titel, e.aussteller));
    }
    t
}

/// Kurz, ohne Platzhalter, ohne Betrag. Eine Jahreszahl ist erlaubt.
fn text_pruefen(wert: Option<&Value>, hoechstens: usize) -> Option<String> {
    let t = wert?.as_str()?.trim();
    if t.is_empty() || t.chars().count() > hoechstens || t.contains('[') || t.contains('€') {
        return None;
    }
    // Ziffern nur als vierstellige Jahreszahl („2026“), nie als Betrag.
    let ohne_jahre: String = t
        .split(|c: char| !c.is_ascii_digit())
        .filter(|z| {
            !z.is_empty() && !(z.len() == 4 && (z.starts_with("19") || z.starts_with("20")))
        })
        .collect();
    if !ohne_jahre.is_empty() {
        return None;
    }
    Some(t.chars().filter(|c| !c.is_control()).collect())
}

/// Wörter, die in fast jedem Namen einer Bescheinigung stehen und darum nichts unterscheiden.
const ALLGEMEIN: &[&str] = &[
    "bescheinigung",
    "bescheinigungen",
    "nachweis",
    "jahresbescheinigung",
    "bestaetigung",
];

fn aehnlich(a: &str, b: &str) -> bool {
    let woerter = |t: &str| -> Vec<String> {
        normalisieren(t)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| {
                w.chars().count() >= 5 && w.parse::<i32>().is_err() && !ALLGEMEIN.contains(w)
            })
            .map(String::from)
            .collect()
    };
    let wa = woerter(a);
    let wb = woerter(b);
    wa.iter().any(|w| {
        wb.iter()
            .any(|v| v.contains(w.as_str()) || w.contains(v.as_str()))
    })
}

/// Fragt die KI nach fehlenden Bescheinigungen für `jahr`. Ändert nichts im Haushalt (nur das
/// Protokoll der KI); aufgenommen wird erst mit [`super::bescheinigung_aufnehmen`].
pub fn vorschlagen(h: &Haushalt, heute: Tag, jahr: i32) -> Ergebnis<KiErgebnis> {
    if h.ist_nur_lesend() || !protokoll::anbindung(h)?.bereit() {
        return Ok(ergebnis(
            jahr,
            "Die KI ist aus. Bescheinigungen lassen sich mit „+ Bescheinigung ergänzen“ selbst aufnehmen.",
            "info",
        ));
    }
    let quellen = herkuenfte(h, jahr)?;
    if quellen.is_empty() {
        return Ok(ergebnis(
            jahr,
            "Es gibt keine Verträge, Einnahmen oder Konten, zu denen die KI etwas vorschlagen könnte.",
            "info",
        ));
    }
    let schon = erwartete(h, jahr, heute)?;
    let g = schwaerzen::schwaerzen(&schwaerzen::liste(h)?, &inhalt(&quellen, &schon));
    if !g.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        let satz = "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen.";
        protokoll::nicht_gesendet(h, heute, KI_AKTION, &g.text, None, satz)?;
        return Ok(ergebnis(jahr, satz, "achtung"));
    }
    let antwort = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            system: &anweisung(jahr),
            text: &als_dokument(&g.text),
            ungeschwaerzt: !g.sicher,
            bezug: None,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(Grund::Fehler(t)) => {
            return Ok(ergebnis(
                jahr,
                &format!("{t} Bescheinigungen lassen sich selbst ergänzen."),
                "achtung",
            ));
        }
        Err(grund) => {
            return Ok(ergebnis(
                jahr,
                &format!(
                    "{} Bescheinigungen lassen sich selbst ergänzen.",
                    grund.text()
                ),
                "info",
            ));
        }
    };
    let personen = steuermappe::personen(h)?;
    let eintraege: Vec<Value> = match antwort.json.get("vorschlaege") {
        Some(Value::Array(a)) => a.clone(),
        _ => match &antwort.json {
            Value::Array(a) => a.clone(),
            _ => Vec::new(),
        },
    };
    let mut vorschlaege: Vec<KiVorschlag> = Vec::new();
    let mut verworfen = 0usize;
    for e in &eintraege {
        let nr = e
            .get("nr")
            .and_then(crate::ki::antwort::nummer)
            .filter(|n| *n >= 1 && *n <= quellen.len());
        let titel = text_pruefen(e.get("bescheinigung").or_else(|| e.get("titel")), 80);
        let (Some(nr), Some(titel)) = (nr, titel) else {
            verworfen += 1;
            continue;
        };
        let q = &quellen[nr - 1];
        let grund = text_pruefen(e.get("grund"), 200).unwrap_or_default();
        let doppelt = schon.iter().any(|s| {
            (s.aussteller.is_empty() || versicherer_gleich(&s.aussteller, &q.aussteller))
                && aehnlich(&s.titel, &titel)
        }) || vorschlaege
            .iter()
            .any(|v| v.aussteller == q.aussteller && aehnlich(&v.titel, &titel));
        if doppelt {
            continue;
        }
        if vorschlaege.len() >= HOECHSTENS {
            break;
        }
        vorschlaege.push(KiVorschlag {
            titel,
            aussteller: q.aussteller.clone(),
            grund,
            person_id: q.person_id,
            person: q
                .person_id
                .and_then(|i| personen.iter().find(|p| p.id == i))
                .map(|p| format!("für {}", p.name))
                .unwrap_or_else(|| "gemeinsam".into()),
        });
    }
    if vorschlaege.is_empty() && verworfen > 0 && !antwort.wiederverwendet {
        protokoll::unbrauchbar(
            h,
            antwort.auftrag_id,
            "Kein Vorschlag passte zu einer Quelle – verworfen.",
        )?;
    }
    let text = match vorschlaege.len() {
        0 if verworfen > 0 => {
            "Die Antwort der KI passte zu keiner Quelle im Haushalt und wurde verworfen."
                .to_string()
        }
        0 => "Die KI sieht keine weitere Bescheinigung, die fehlt.".to_string(),
        1 => "Die KI schlägt 1 Bescheinigung vor. Aufgenommen wird nur, was Sie auswählen."
            .to_string(),
        n => format!(
            "Die KI schlägt {n} Bescheinigungen vor. Aufgenommen wird nur, was Sie auswählen."
        ),
    };
    let ton = if vorschlaege.is_empty() && verworfen > 0 {
        "achtung"
    } else {
        "info"
    };
    Ok(KiErgebnis {
        jahr,
        vorschlaege,
        text,
        ton: ton.into(),
    })
}
