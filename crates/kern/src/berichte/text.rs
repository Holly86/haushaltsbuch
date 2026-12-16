//! Begleittext eines Berichts: ein paar Sätze zu den fertigen Zahlen.
//!
//! - Ohne KI (oder wenn sie ausfällt) steht ein **fester Textbaustein**, den der Bericht selbst aus
//!   seinen Zahlen baut.
//! - Mit KI bekommt das Modell nur die **Zahlenliste** des Berichts (kurze Zeilen „Name: Wert“,
//!   geschwärzt wie jeder Auftrag, im Protokoll vermerkt). Es rechnet nichts: **Jede Zahl** der
//!   Antwort muss in der Liste stehen ([`crate::ki::erklaeren::fremde_zahl`]) – sonst gilt der
//!   feste Textbaustein, und das Protokoll vermerkt, warum.
//! - Der Text wird gespeichert (Tabelle `bericht`) und nicht bei jedem Öffnen neu geschrieben.
//!   Haben sich die Zahlen seitdem geändert, zeigt der Bericht den festen Textbaustein zu den
//!   heutigen Zahlen und bietet „Neu schreiben“ an – ein alter Text mit alten Zahlen wäre falsch.
//! - Geschrieben wird im Hintergrund ohne Sperre (`ki::vorabruf`, im Programm `arbeit::mit_ki`):
//!   [`schreiben`] darf dafür mehrmals laufen und hinterlässt nur das letzte Ergebnis.

use crate::datum::{self, Tag};
use crate::ki::protokoll::{self, Auftrag};
use crate::ki::schwaerzen::{self, Fallback};
use crate::ki::{INHALT_REGEL, als_dokument, erklaeren};
use crate::{Ergebnis, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

/// Name der Aktion im KI-Protokoll.
pub const KI_AKTION: &str = "bericht_text";
/// So lang darf ein Begleittext höchstens sein (Zeichen).
pub const HOECHSTENS_ZEICHEN: usize = 900;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Monat,
    Jahr,
}

impl Art {
    pub fn als_text(self) -> &'static str {
        match self {
            Art::Monat => "monat",
            Art::Jahr => "jahr",
        }
    }

    pub fn lesen(text: &str) -> Option<Art> {
        match text {
            "monat" => Some(Art::Monat),
            "jahr" => Some(Art::Jahr),
            _ => None,
        }
    }
}

/// Der Begleittext, wie der Bericht ihn zeigt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Begleittext {
    pub text: String,
    /// „ki“ oder „baustein“.
    pub quelle: String,
    /// Satz zur Herkunft, z. B. „Von der KI formuliert, jede Zahl gegengeprüft.“
    pub hinweis: String,
    /// Ist die KI eingeschaltet und bereit? Dann gibt es „Neu schreiben“.
    pub ki_bereit: bool,
    /// Noch nie geschrieben und die KI ist bereit: Die Oberfläche lässt im Hintergrund schreiben.
    pub schreiben_faellig: bool,
}

/// Was ein Bericht für seinen Begleittext mitbringt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vorlage {
    pub art: Art,
    /// „2026-11“ bzw. „2026“.
    pub zeitraum: String,
    /// Die fertigen Zahlen als kurze Zeilen „Name: Wert“ – nur das geht an die KI.
    pub zahlen: Vec<String>,
    /// Der feste Textbaustein aus denselben Zahlen.
    pub baustein: String,
}

impl Vorlage {
    fn liste(&self) -> String {
        self.zahlen.join("\n")
    }
}

const HINWEIS_KI: &str = "Von der KI formuliert, jede Zahl gegengeprüft.";
const HINWEIS_OHNE_KI: &str = "Fester Text – die KI ist aus.";
const HINWEIS_NOCH_NICHT: &str = "Fester Text – die KI hat noch nichts dazu geschrieben.";
const HINWEIS_VERALTET: &str = "Fester Text zu den heutigen Zahlen – der gespeicherte Text der KI passt nicht mehr, weil sich Zahlen geändert haben.";
/// Steht im Protokoll und unter dem Bericht, wenn die Antwort fremde Zahlen nannte.
pub const HINWEIS_FREMDE_ZAHL: &str = "Fester Text – die KI nannte Zahlen, die nicht im Bericht stehen; ihre Antwort wurde verworfen.";

struct Gespeichert {
    text: String,
    quelle: String,
    hinweis: String,
    zahlen: String,
}

fn gespeichert(h: &Haushalt, art: Art, zeitraum: &str) -> Ergebnis<Option<Gespeichert>> {
    Ok(h.conn
        .query_row(
            "SELECT text, text_quelle, text_hinweis, COALESCE(text_zahlen, '') FROM bericht
             WHERE art = ?1 AND zeitraum = ?2 AND text IS NOT NULL AND text_quelle IS NOT NULL",
            params![art.als_text(), zeitraum],
            |r| {
                Ok(Gespeichert {
                    text: r.get(0)?,
                    quelle: r.get(1)?,
                    hinweis: r.get(2)?,
                    zahlen: r.get(3)?,
                })
            },
        )
        .optional()?)
}

/// Der Begleittext zum Anzeigen: der gespeicherte, wenn er zu den heutigen Zahlen passt, sonst der
/// feste Textbaustein. Schreibt nichts.
pub fn anzeigen(h: &Haushalt, v: &Vorlage) -> Ergebnis<Begleittext> {
    let ki_bereit = erklaeren::bereit(h)?;
    let baustein = |hinweis: &str, faellig: bool| Begleittext {
        text: v.baustein.clone(),
        quelle: "baustein".into(),
        hinweis: hinweis.into(),
        ki_bereit,
        schreiben_faellig: faellig,
    };
    Ok(match gespeichert(h, v.art, &v.zeitraum)? {
        Some(g) if g.zahlen == v.liste() => Begleittext {
            // Ein gespeicherter Baustein wird immer frisch gezeigt (gleiche Zahlen, gleicher Text).
            text: if g.quelle == "ki" {
                g.text
            } else {
                v.baustein.clone()
            },
            quelle: g.quelle,
            hinweis: g.hinweis,
            ki_bereit,
            schreiben_faellig: false,
        },
        Some(g) if g.quelle == "ki" => baustein(HINWEIS_VERALTET, false),
        // Ein alter Baustein (die KI fiel damals aus): mit neuen Zahlen ein neuer Versuch.
        Some(_) => baustein(HINWEIS_NOCH_NICHT, ki_bereit),
        None if ki_bereit => baustein(HINWEIS_NOCH_NICHT, true),
        None => baustein(HINWEIS_OHNE_KI, false),
    })
}

fn speichern(
    h: &Haushalt,
    heute: Tag,
    v: &Vorlage,
    text: &str,
    quelle: &str,
    hinweis: &str,
) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO bericht(art, zeitraum, erstellt, text, text_quelle, text_hinweis, text_zahlen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(art, zeitraum) DO UPDATE SET text = excluded.text,
            text_quelle = excluded.text_quelle, text_hinweis = excluded.text_hinweis,
            text_zahlen = excluded.text_zahlen",
        params![
            v.art.als_text(),
            v.zeitraum,
            datum::iso(heute),
            text,
            quelle,
            hinweis,
            v.liste()
        ],
    )?;
    Ok(())
}

fn anweisung() -> String {
    format!(
        "Du hilfst in einem Haushaltsbuch und schreibst einen kurzen Begleittext zu einem Bericht. \
         {INHALT_REGEL} Der Inhalt ist eine Liste fertiger Zahlen, je Zeile „Name: Wert“. \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: {{\"text\": \"…\"}}. \
         Der Text hat drei bis fünf kurze Sätze auf Deutsch, sachlich und freundlich, ohne Fachjargon, \
         ohne Ratschläge zu Geldanlagen und ohne Urteile über die Menschen. \
         Verwende nur Zahlen, Beträge und Daten, die genau so in der Liste stehen. \
         Rechne nichts aus, runde nichts, bilde keine Summen, Differenzen oder Prozente und erfinde nichts. \
         Platzhalter wie [Person 1] bleiben unverändert stehen."
    )
}

/// Lässt den Begleittext schreiben und speichert ihn. Ohne KI ändert sich nichts. `neu`: auch
/// dann neu fragen, wenn dieselbe Liste schon einmal beantwortet wurde („Neu schreiben“).
///
/// Bei jedem Ausgang steht danach ein Text da: der geprüfte der KI oder der feste Textbaustein mit
/// dem Grund. Ein Baustein wird mitgespeichert, damit nicht jedes Öffnen erneut fragt.
pub fn schreiben(h: &Haushalt, heute: Tag, v: &Vorlage, neu: bool) -> Ergebnis<Begleittext> {
    if !erklaeren::bereit(h)? {
        return anzeigen(h, v);
    }
    if !neu
        && let Some(g) = gespeichert(h, v.art, &v.zeitraum)?
        && g.zahlen == v.liste()
    {
        return anzeigen(h, v);
    }
    let fest = |h: &Haushalt, hinweis: &str| -> Ergebnis<Begleittext> {
        speichern(h, heute, v, &v.baustein, "baustein", hinweis)?;
        anzeigen(h, v)
    };
    let liste = schwaerzen::liste(h)?;
    let g = schwaerzen::schwaerzen(&liste, &v.liste());
    if !g.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            KI_AKTION,
            &g.text,
            None,
            "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        return fest(
            h,
            "Fester Text – nicht an die KI gesendet, weil das Schwärzen nicht sicher gelungen ist.",
        );
    }
    let gesendet = als_dokument(&g.text);
    let ergebnis = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            system: &anweisung(),
            text: &gesendet,
            ungeschwaerzt: !g.sicher,
            bezug: None,
            nie_wiederverwenden: neu,
        },
    )? {
        Ok(e) => e,
        Err(grund) => return fest(h, &format!("Fester Text – {}", grund.text())),
    };
    let antwort: String = ergebnis
        .json
        .get("text")
        .and_then(|w| w.as_str())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let verwerfen = |h: &Haushalt, vermerk: &str, hinweis: &str| -> Ergebnis<Begleittext> {
        if !ergebnis.wiederverwendet {
            protokoll::unbrauchbar(h, ergebnis.auftrag_id, vermerk)?;
        }
        fest(h, hinweis)
    };
    if antwort.is_empty() || antwort.chars().count() > HOECHSTENS_ZEICHEN {
        return verwerfen(
            h,
            "Der Begleittext fehlte oder war zu lang – verworfen, fester Textbaustein genommen.",
            "Fester Text – die Antwort der KI fehlte oder war zu lang.",
        );
    }
    // Gegenprüfung auf dem gesendeten (geschwärzten) Text: Platzhalter tragen eigene Ziffern.
    if let Some(zahl) = erklaeren::fremde_zahl(&antwort, &g.text) {
        return verwerfen(
            h,
            &format!(
                "Der Begleittext nannte eine Zahl, die nicht im Bericht steht („{zahl}“) – verworfen, fester Textbaustein genommen."
            ),
            HINWEIS_FREMDE_ZAHL,
        );
    }
    if !ergebnis.wiederverwendet {
        protokoll::hinweis_setzen(h, ergebnis.auftrag_id, "Begleittext gegengeprüft.")?;
    }
    speichern(h, heute, v, &liste.zurueck(&antwort), "ki", HINWEIS_KI)?;
    anzeigen(h, v)
}
