//! T3 · Szenario-Vorschläge: Eine Frage in Klartext („Was, wenn das Gehalt fünf Tage später
//! kommt?“) wird von der KI in Szenario-Änderungen übersetzt – nur aus den vorhandenen Arten
//! (verschieben, ausblenden, betrag, sparrate, einmalig; Schritt 8 · P: neu), nur mit Planposten und Konten aus der
//! Liste. Das Programm prüft jede Änderung mit derselben Prüfung wie das Formular
//! (`plan::szenario::lesen`) und **rechnet selbst** (`plan::szenario::rechnen`).
//!
//! Die KI rechnet keine Beträge: Ein Betrag zählt nur, wenn er genau so in der Frage steht.
//! „50 € mehr“ gibt die KI als Änderung an; den neuen Betrag rechnet das Programm.
//! Das Ergebnis ist immer nur ein Vorschlag – als Szenario übernimmt es der Mensch.

use super::aktionen::kurztext;
use super::dokumentart::{betraege_im_text, betrag_aus_antwort};
use super::protokoll::{self, Auftrag};
use super::schwaerzen::{self, Fallback};
use super::schwellen::SZENARIO;
use super::{INHALT_REGEL, als_dokument};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::plan::szenario::{self, AenderungEingabe, SzenarioEingabe, SzenarioErgebnis};
use crate::prognose::Grundlage;
use crate::{Ergebnis, Fehler, Haushalt};
use serde::Serialize;
use serde_json::Value;

/// So lang darf eine Frage sein (Zeichen).
pub const HOECHSTENS_ZEICHEN: usize = 400;
/// So viele Änderungen nimmt ein Vorschlag höchstens auf.
const HOECHSTENS_AENDERUNGEN: usize = 5;

#[derive(Clone, Debug, Serialize)]
pub struct SzenarioVorschlag {
    /// Gibt es einen geprüften, gerechneten Vorschlag?
    pub moeglich: bool,
    /// Fertiger Satz für die Oberfläche.
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
    /// Die geprüften Änderungen (zum Übernehmen als Szenario).
    pub eingabe: Option<SzenarioEingabe>,
    /// Vom Programm gerechnet – dieselbe Rechnung wie Plan › Was wäre wenn.
    pub ergebnis: Option<SzenarioErgebnis>,
    /// Was die Prüfung verworfen hat, je ein Satz.
    pub verworfen: Vec<String>,
}

fn nichts(text: &str, ton: &'static str) -> SzenarioVorschlag {
    SzenarioVorschlag {
        moeglich: false,
        text: text.into(),
        ton,
        eingabe: None,
        ergebnis: None,
        verworfen: Vec::new(),
    }
}

fn anweisung() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, eine Frage „Was wäre, wenn …?“ in Änderungen am Finanzplan \
         zu übersetzen. Gerechnet wird nicht von dir, sondern vom Programm. {INHALT_REGEL} \
         Der Inhalt besteht aus HEUTE, FRAGE, POSTEN (Kennung = Name (Betrag, Rhythmus)), KONTEN \
         (Kennung = Name) und MONATE (JJJJ-MM). Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"name\": \"kurzer Name\", \"aenderungen\": [ … ], \"sicherheit\": 0}}. Erlaubte Änderungen: \
         {{\"art\": \"verschieben\", \"posten\": \"p1\", \"tage\": 5}} (Termin später, negativ = früher); \
         {{\"art\": \"ausblenden\", \"posten\": \"p1\", \"monat\": \"JJJJ-MM\", \"nur_monat\": false}}; \
         {{\"art\": \"betrag\", \"posten\": \"p1\", \"monat\": \"JJJJ-MM\", \"neu\": \"…\"}} oder statt \"neu\" \
         \"mehr\": \"…\" bzw. \"weniger\": \"…\"; \
         {{\"art\": \"sparrate\", \"konto\": \"k1\", \"ziel\": \"k2\" oder null, \"monat\": \"JJJJ-MM\", \"betrag\": \"…\"}}; \
         {{\"art\": \"einmalig\", \"konto\": \"k1\", \"datum\": \"JJJJ-MM-TT\", \"betrag\": \"…\", \"name\": \"…\", \
         \"einnahme\": false}}; \
         {{\"art\": \"neu\", \"konto\": \"k1\", \"monat\": \"JJJJ-MM\", \"betrag\": \"…\", \"name\": \"…\", \
         \"rhythmus\": \"monatlich\" oder \"vierteljaehrlich\", \"halbjaehrlich\", \"jaehrlich\", \"einnahme\": false}} \
         (ein neuer regelmäßiger Posten). Beträge nur genau so, wie sie in der FRAGE stehen; rechne nichts aus. \
         Nur Kennungen aus den Listen. Passt nichts, ist \"aenderungen\" leer. \
         \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl."
    )
}

/// Ein Betrag aus der Antwort, nur wenn er wörtlich in der Frage steht.
fn betrag_aus_frage(wert: Option<&Value>, frage: &str) -> Option<Cent> {
    let cent = betrag_aus_antwort(wert?)?;
    (cent > 0 && betraege_im_text(frage).contains(&cent)).then_some(Cent::new(cent))
}

fn kennung(wert: Option<&Value>, praefix: char, erlaubt: &[i64]) -> Option<i64> {
    let id: i64 = wert?.as_str()?.strip_prefix(praefix)?.parse().ok()?;
    erlaubt.contains(&id).then_some(id)
}

/// Übersetzt eine Änderung der KI in eine Eingabe des Formulars. `Err` = Satz, warum verworfen.
fn uebersetzen(
    a: &Value,
    frage: &str,
    g: &Grundlage,
    posten: &[i64],
    konten: &[i64],
) -> Result<AenderungEingabe, String> {
    let art = a.get("art").and_then(Value::as_str).unwrap_or_default();
    let posten_id = || {
        kennung(a.get("posten"), 'p', posten)
            .ok_or_else(|| "Ein genannter Planposten steht nicht in der Liste.".to_string())
    };
    let konto_id = |feld: &str| {
        kennung(a.get(feld), 'k', konten)
            .ok_or_else(|| "Ein genanntes Konto steht nicht in der Liste.".to_string())
    };
    let monat = || {
        a.get("monat")
            .and_then(Value::as_str)
            .and_then(Monat::lesen)
            .map(Monat::text)
            .ok_or_else(|| "Der Monat fehlt oder ist ungültig.".to_string())
    };
    let betrag = |feld: &str| {
        betrag_aus_frage(a.get(feld), frage).ok_or_else(|| {
            "Ein Betrag steht so nicht in der Frage – die KI rechnet nicht.".to_string()
        })
    };
    let name = kurztext(a, "name", 60).unwrap_or_default();
    Ok(match art {
        "verschieben" => AenderungEingabe {
            art: art.into(),
            posten_id: Some(posten_id()?),
            tage: a.get("tage").and_then(Value::as_i64),
            ..Default::default()
        },
        "ausblenden" => AenderungEingabe {
            art: art.into(),
            posten_id: Some(posten_id()?),
            monat: monat()?,
            nur_monat: a.get("nur_monat").and_then(Value::as_bool).unwrap_or(false),
            ..Default::default()
        },
        "betrag" => {
            let id = posten_id()?;
            let m = monat()?;
            let neu = if a.get("neu").is_some_and(|w| !w.is_null()) {
                betrag("neu")?
            } else {
                // „50 € mehr“: Das Programm rechnet den neuen Betrag – nicht die KI.
                let p = g
                    .posten
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or("Ein genannter Planposten steht nicht in der Liste.")?;
                let bisher = crate::plan::termine::betrag_am(
                    p,
                    Monat::lesen(&m).expect("eben geprüft").erster(),
                );
                let neu = match (a.get("mehr"), a.get("weniger")) {
                    (Some(w), _) if !w.is_null() => bisher + betrag("mehr")?,
                    (_, Some(w)) if !w.is_null() => bisher - betrag("weniger")?,
                    _ => return Err("Der neue Betrag fehlt.".into()),
                };
                if neu.ist_negativ() {
                    return Err("Der neue Betrag wäre kleiner als null.".into());
                }
                neu
            };
            AenderungEingabe {
                art: art.into(),
                posten_id: Some(id),
                monat: m,
                betrag: neu.zahl(),
                ..Default::default()
            }
        }
        "sparrate" => AenderungEingabe {
            art: art.into(),
            konto_id: Some(konto_id("konto")?),
            gegenkonto_id: match a.get("ziel") {
                None | Some(Value::Null) => None,
                Some(_) => Some(konto_id("ziel")?),
            },
            monat: monat()?,
            betrag: betrag("betrag")?.zahl(),
            name,
            ..Default::default()
        },
        "einmalig" => AenderungEingabe {
            art: art.into(),
            konto_id: Some(konto_id("konto")?),
            datum: a
                .get("datum")
                .and_then(Value::as_str)
                .and_then(datum::lesen)
                .map(datum::anzeigen)
                .ok_or("Der Tag fehlt oder ist ungültig.")?,
            betrag: betrag("betrag")?.zahl(),
            name,
            einnahme: a.get("einnahme").and_then(Value::as_bool).unwrap_or(false),
            ..Default::default()
        },
        // Schritt 8 · P: ein neuer regelmäßiger Posten (Abo, Nebeneinkommen …).
        "neu" => AenderungEingabe {
            art: art.into(),
            konto_id: Some(konto_id("konto")?),
            monat: monat()?,
            betrag: betrag("betrag")?.zahl(),
            rhythmus: a
                .get("rhythmus")
                .and_then(Value::as_str)
                .unwrap_or("monatlich")
                .into(),
            tag: Some(1),
            name,
            einnahme: a.get("einnahme").and_then(Value::as_bool).unwrap_or(false),
            ..Default::default()
        },
        _ => return Err("Diese Art von Änderung gibt es nicht.".into()),
    })
}

/// Lässt die KI zu einer Frage ein Szenario vorschlagen und rechnet es durch. Geändert wird nichts.
pub fn vorschlagen(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<SzenarioVorschlag> {
    let frage: String = frage
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    if frage.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte eine Frage eingeben, z. B. „Was, wenn das Gehalt fünf Tage später kommt?“"
                .into(),
        ));
    }
    if frage.chars().count() > HOECHSTENS_ZEICHEN {
        return Err(Fehler::Ungueltig(format!(
            "Bitte die Frage kürzer fassen (höchstens {HOECHSTENS_ZEICHEN} Zeichen)."
        )));
    }
    if !super::erklaeren::bereit(h)? {
        return Ok(nichts(
            "Die KI ist aus. Szenarien lassen sich weiter von Hand anlegen.",
            "info",
        ));
    }
    if !crate::plan::hat_plan(h)? {
        return Ok(nichts(
            "Es gibt noch keinen Plan – ohne Planposten gibt es nichts durchzuspielen.",
            "info",
        ));
    }
    let ansicht = szenario::ansicht(h, heute)?;
    let g = Grundlage::laden(h, heute)?;
    let posten: Vec<i64> = ansicht.auswahl.posten.iter().map(|p| p.id).collect();
    let konten: Vec<i64> = ansicht.auswahl.konten.iter().map(|k| k.id).collect();
    let inhalt = format!(
        "HEUTE: {}\nFRAGE: {frage}\n\nPOSTEN:\n{}\n\nKONTEN:\n{}\n\nMONATE: {}",
        datum::iso(heute),
        ansicht
            .auswahl
            .posten
            .iter()
            .map(|p| format!("p{} = {}", p.id, p.name))
            .collect::<Vec<_>>()
            .join("\n"),
        ansicht
            .auswahl
            .konten
            .iter()
            .map(|k| format!("k{} = {}", k.id, k.name))
            .collect::<Vec<_>>()
            .join("\n"),
        ansicht
            .auswahl
            .monate
            .iter()
            .map(|m| m.wert.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let liste = schwaerzen::liste(h)?;
    let gs = schwaerzen::schwaerzen(&liste, &inhalt);
    if !gs.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            SZENARIO,
            &gs.text,
            None,
            "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        return Ok(nichts(
            "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen. Bitte das Szenario von Hand anlegen.",
            "achtung",
        ));
    }
    let e = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: SZENARIO,
            system: &anweisung(),
            text: &als_dokument(&gs.text),
            ungeschwaerzt: !gs.sicher,
            bezug: None,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(grund) => {
            return Ok(nichts(
                &format!(
                    "{} Szenarien lassen sich weiter von Hand anlegen.",
                    grund.text()
                ),
                "achtung",
            ));
        }
    };
    let Some(liste_kis) = e.json.get("aenderungen").and_then(Value::as_array) else {
        if !e.wiederverwendet {
            protokoll::unbrauchbar(h, e.auftrag_id, "Die Antwort passte nicht zur Frage.")?;
        }
        return Ok(nichts(
            "Die Antwort der KI war nicht verwertbar. Bitte das Szenario von Hand anlegen.",
            "achtung",
        ));
    };
    let frage_geschwaerzt = schwaerzen::schwaerzen(&liste, &frage).text;
    let mut aenderungen = Vec::new();
    let mut verworfen = Vec::new();
    for a in liste_kis.iter().take(HOECHSTENS_AENDERUNGEN) {
        match uebersetzen(a, &frage_geschwaerzt, &g, &posten, &konten) {
            Ok(eingabe) => match szenario::lesen(&g, &eingabe) {
                Ok(_) => aenderungen.push(eingabe),
                Err(Fehler::Ungueltig(t)) => verworfen.push(t),
                Err(f) => return Err(f),
            },
            Err(t) => verworfen.push(t),
        }
    }
    let name = kurztext(&e.json, "name", 60)
        .map(|n| liste.zurueck(&n))
        .unwrap_or_else(|| "Vorschlag der KI".into());
    if aenderungen.is_empty() {
        if !e.wiederverwendet {
            protokoll::hinweis_setzen(h, e.auftrag_id, "Kein prüfbarer Vorschlag.")?;
        }
        return Ok(SzenarioVorschlag {
            verworfen,
            ..nichts(
                "Daraus ließ sich kein Szenario ableiten, das die Prüfung besteht. Bitte anders fragen oder von Hand anlegen.",
                "info",
            )
        });
    }
    let eingabe = SzenarioEingabe {
        id: None,
        name,
        aenderungen,
    };
    let ergebnis = szenario::rechnen(h, &eingabe, heute)?;
    if !e.wiederverwendet {
        protokoll::hinweis_setzen(
            h,
            e.auftrag_id,
            &format!(
                "{} vorgeschlagen, vom Programm gerechnet.",
                super::aktionen::mehrzahl(eingabe.aenderungen.len(), "Änderung", "Änderungen")
            ),
        )?;
    }
    Ok(SzenarioVorschlag {
        moeglich: true,
        text: "Vorschlag der KI – gerechnet hat das Programm, mit derselben Vorschau wie der Plan. Erst „Als Szenario übernehmen“ speichert ihn; der Plan bleibt unverändert.".into(),
        ton: "gut",
        eingabe: Some(eingabe),
        ergebnis: Some(ergebnis),
        verworfen,
    })
}

/// Speichert einen geprüften Vorschlag als Szenario (der Plan selbst bleibt unverändert).
pub fn uebernehmen(h: &Haushalt, heute: Tag, eingabe: &SzenarioEingabe) -> Ergebnis<i64> {
    szenario::speichern(
        h,
        &SzenarioEingabe {
            id: None,
            ..eingabe.clone()
        },
        heute,
    )
}
