//! P4 · Suche über alles (Strg K): Seiten, Buchungen, Dokumente (auch im gelesenen Text),
//! Gegenstände, Verträge (S5), Konten, Zähler; seit T4 auch Betriebe, Rechnungen der Betriebe,
//! Steuerfälle und Nebenkostenabrechnungen. Siehe docs/PLAN-SCHRITT-2.md und -4.md.
//!
//! So bleibt sie bei vielen tausend Buchungen schnell, ohne eigenen Suchindex:
//! 1. Jedes Suchwort wird normalisiert (klein, „ä“ → „ae“, „ß“ → „ss“ …).
//! 2. SQLite filtert grob mit `LIKE` über das längste Stück des Worts, das nur aus einfachen
//!    Buchstaben besteht („möbel“ → „bel“). `LIKE` unterscheidet bei diesen nicht nach Groß/klein.
//! 3. Was übrig bleibt, prüft Rust genau gegen den normalisierten Text.
//!
//! Ein Wort, das ein Betrag ist („899“, „39,95“), passt auch auf den Betrag einer Buchung oder
//! den Preis eines Gegenstands; ein Datum („23.11.2026“) auf den Tag einer Buchung.

use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::{Ergebnis, Haushalt};
use rusqlite::{ToSql, params_from_iter};
use serde::Serialize;

/// So viele Treffer zeigt eine Gruppe; der Rest steht als „und n weitere“ darunter.
pub const JE_GRUPPE: usize = 6;

/// Klein, Umlaute ausgeschrieben, Akzente entfernt: „Möbelhaus“ → „moebelhaus“.
pub fn normalisieren(text: &str) -> String {
    let mut aus = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            'ä' | 'Ä' => aus.push_str("ae"),
            'ö' | 'Ö' => aus.push_str("oe"),
            'ü' | 'Ü' => aus.push_str("ue"),
            'ß' | 'ẞ' => aus.push_str("ss"),
            'á' | 'à' | 'â' | 'Á' | 'À' | 'Â' => aus.push('a'),
            'é' | 'è' | 'ê' | 'É' | 'È' | 'Ê' => aus.push('e'),
            'í' | 'ì' | 'î' => aus.push('i'),
            'ó' | 'ò' | 'ô' => aus.push('o'),
            'ú' | 'ù' | 'û' => aus.push('u'),
            'ç' => aus.push('c'),
            'ñ' => aus.push('n'),
            _ => aus.extend(c.to_lowercase()),
        }
    }
    aus
}

/// Das längste Stück eines normalisierten Worts, das in jedem Originaltext wörtlich vorkommt –
/// also ohne Umlaut-Umschreibungen (ae, oe, ue, ss) und nur aus ASCII. Mindestens 2 Zeichen.
pub fn sql_stueck(wort: &str) -> Option<String> {
    let zeichen: Vec<char> = wort.chars().collect();
    let mut stuecke: Vec<String> = Vec::new();
    let mut aktuell = String::new();
    let mut i = 0;
    while i < zeichen.len() {
        let c = zeichen[i];
        let naechstes = zeichen.get(i + 1).copied();
        let umschreibung = matches!(
            (c, naechstes),
            ('a', Some('e')) | ('o', Some('e')) | ('u', Some('e')) | ('s', Some('s'))
        );
        if umschreibung || !c.is_ascii() || c == '%' || c == '_' {
            // Das erste Zeichen der Umschreibung kann im Original ein Umlaut sein: Stück beenden.
            stuecke.push(std::mem::take(&mut aktuell));
            i += if umschreibung { 2 } else { 1 };
            continue;
        }
        aktuell.push(c);
        i += 1;
    }
    stuecke.push(aktuell);
    stuecke
        .into_iter()
        .filter(|s| s.chars().count() >= 2)
        .max_by_key(|s| s.chars().count())
}

/// Ein Suchwort mit dem, worauf es außer Text noch passen kann.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wort {
    pub text: String,
    pub betrag: Option<Cent>,
    pub datum: Option<Tag>,
}

/// Zerlegt die Eingabe in Wörter.
pub fn woerter(eingabe: &str) -> Vec<Wort> {
    eingabe
        .split_whitespace()
        .map(|w| {
            let roh = w.trim_matches(|c: char| c == '"' || c == '„' || c == '“');
            let betrag = if roh.chars().any(|c| c.is_ascii_digit())
                && roh
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '€' | '-' | '−'))
            {
                roh.parse::<Cent>().ok().map(Cent::betrag)
            } else {
                None
            };
            Wort {
                text: normalisieren(roh),
                betrag,
                datum: datum::lesen(roh),
            }
        })
        .filter(|w| !w.text.is_empty())
        .collect()
}

/// Passt jedes Wort auf den normalisierten Text (oder auf Betrag bzw. Datum)?
pub fn passt(normal: &str, woerter: &[Wort], betrag: Option<Cent>, tag: Option<Tag>) -> bool {
    woerter.iter().all(|w| {
        normal.contains(&w.text)
            || (w.betrag.is_some() && w.betrag == betrag.map(Cent::betrag))
            || (w.datum.is_some() && w.datum == tag)
    })
}

/// Grobfilter für SQL: je Wort `(<heu> LIKE ? [OR <betrag> = ?] [OR <datum> = ?])`.
/// Gibt die Bedingung (oder „1“) und die Werte zurück.
pub fn sql_filter(
    woerter: &[Wort],
    heu: &str,
    betrag_spalte: Option<&str>,
    datum_spalte: Option<&str>,
) -> (String, Vec<Box<dyn ToSql>>) {
    let mut teile = Vec::new();
    let mut werte: Vec<Box<dyn ToSql>> = Vec::new();
    for w in woerter {
        let Some(stueck) = sql_stueck(&w.text) else {
            continue; // kein gutes Stück: nur die genaue Prüfung in Rust
        };
        let mut oder = vec![format!("{heu} LIKE ?")];
        werte.push(Box::new(format!("%{stueck}%")));
        if let (Some(spalte), Some(b)) = (betrag_spalte, w.betrag) {
            oder.push(format!("abs({spalte}) = ?"));
            werte.push(Box::new(b.als_cent()));
        }
        if let (Some(spalte), Some(d)) = (datum_spalte, w.datum) {
            oder.push(format!("{spalte} = ?"));
            werte.push(Box::new(datum::iso(d)));
        }
        teile.push(format!("({})", oder.join(" OR ")));
    }
    if teile.is_empty() {
        ("1".into(), werte)
    } else {
        (teile.join(" AND "), werte)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Treffer {
    pub titel: String,
    pub unter: String,
    pub betrag: Option<BetragAnzeige>,
    /// Ziel für `springen` in der Oberfläche.
    pub seite: String,
    pub reiter: Option<String>,
    pub id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gruppe {
    pub titel: String,
    pub treffer: Vec<Treffer>,
    /// z. B. „und 23 weitere – Suche genauer fassen“.
    pub weitere: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SuchErgebnis {
    pub gruppen: Vec<Gruppe>,
    /// Satz, wenn es nichts zu zeigen gibt.
    pub leer: Option<String>,
}

/// Seiten und Reiter des Programms: (Titel, Stichwörter, Seite, Reiter).
const SEITEN: &[(&str, &str, &str, Option<&str>)] = &[
    ("Start", "zu erledigen aufgaben übersicht", "start", None),
    (
        "Eingang",
        "dokumente ablegen hochladen datei",
        "eingang",
        None,
    ),
    ("Geld › Konten", "kontostand konten", "geld", Some("konten")),
    (
        "Geld › Buchungen",
        "umsätze buchungen kategorien",
        "geld",
        Some("buchungen"),
    ),
    (
        "Geld › Vorschau",
        "liquidität prognose engpass frei",
        "geld",
        Some("vorschau"),
    ),
    (
        "Geld › Monatsabschluss",
        "abschluss abgleich saldo",
        "geld",
        Some("monatsabschluss"),
    ),
    (
        "Plan",
        "monatsblatt budget planposten rücklagen",
        "plan",
        None,
    ),
    (
        "Verträge",
        "kredit versicherung abo kündigung",
        "vertraege",
        None,
    ),
    (
        "Besitz › Gegenstände",
        "käufe garantie gewährleistung fristen rückgabe",
        "besitz",
        Some("gegenstaende"),
    ),
    (
        "Besitz › Belege",
        "belegarchiv kassenbon rechnung garantieschein dokumente",
        "besitz",
        Some("belege"),
    ),
    (
        "Besitz › Energie",
        "strom gas wasser zähler ablesung abschlag",
        "besitz",
        Some("energie"),
    ),
    ("Steuern", "steuer finanzamt", "steuern", None),
    (
        "System › KI und Automatik",
        "ki automatik budget",
        "ki",
        None,
    ),
    (
        "System › Konten und Banken",
        "iban bank konto anlegen",
        "einstellungen",
        Some("konten-und-banken"),
    ),
    (
        "System › Kategorien und Regeln",
        "kategorien regeln",
        "einstellungen",
        Some("kategorien-und-regeln"),
    ),
    (
        "System › Daten und Sicherung",
        "sicherung passphrase sperren backup",
        "einstellungen",
        Some("daten-und-sicherung"),
    ),
];

fn gruppe(titel: &str, kandidaten: Vec<Kandidat>) -> Option<Gruppe> {
    let mut treffer: Vec<Treffer> = kandidaten.into_iter().map(|(t, _)| t).collect();
    if treffer.is_empty() {
        return None;
    }
    let mehr = treffer.len().saturating_sub(JE_GRUPPE);
    treffer.truncate(JE_GRUPPE);
    Some(Gruppe {
        titel: titel.into(),
        treffer,
        weitere: (mehr > 0).then(|| {
            if mehr == 1 {
                "und 1 weiterer – Suche genauer fassen".into()
            } else {
                format!("und {mehr} weitere – Suche genauer fassen")
            }
        }),
    })
}

/// Die erste Zeile des Texts, in der das erste Wort vorkommt (für Treffer im Dokumenttext).
fn fundstelle(text: &str, woerter: &[Wort]) -> Option<String> {
    let erstes = woerter.first()?;
    text.lines()
        .find(|z| normalisieren(z).contains(&erstes.text))
        .map(|z| {
            let z = z.split_whitespace().collect::<Vec<_>>().join(" ");
            if z.chars().count() > 70 {
                format!("{} …", z.chars().take(70).collect::<String>())
            } else {
                z
            }
        })
}

fn tag_text(iso: &str) -> String {
    datum::lesen(iso).map(datum::anzeigen).unwrap_or_default()
}

fn tabelle_da(h: &Haushalt, name: &str) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |r| r.get(0),
    )?)
}

/// Ein Treffer mit dem normalisierten Text, gegen den gesucht wurde (für die Vorschau).
type Kandidat = (Treffer, String);

fn buchungen(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let heu = "(u.gegenpartei || ' ' || u.verwendungszweck || ' ' || u.notiz || ' ' || \
               COALESCE(k.name, u.kategorie, '') || ' ' || ko.name)";
    let (bedingung, werte) = sql_filter(woerter, heu, Some("u.betrag_cent"), Some("u.datum"));
    let sql = format!(
        "SELECT u.id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck, {heu}, ko.name
         FROM umsatz u JOIN konto ko ON ko.id = u.konto_id
         LEFT JOIN kategorie k ON k.id = u.kategorie_id
         WHERE {bedingung} ORDER BY u.datum DESC, u.id DESC"
    );
    let mut stmt = h.conn.prepare(&sql)?;
    let mut zeilen = stmt.query(params_from_iter(werte.iter().map(|w| w.as_ref())))?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let tag: String = z.get(1)?;
        let betrag = Cent::new(z.get(2)?);
        let heu: String = z.get(5)?;
        let normal = normalisieren(&format!("{heu} {}", betrag.anzeigen()));
        if !passt(&normal, woerter, Some(betrag), datum::lesen(&tag)) {
            continue;
        }
        let gegenpartei: String = z.get(3)?;
        let zweck: String = z.get(4)?;
        let konto: String = z.get(6)?;
        treffer.push((
            Treffer {
                titel: if gegenpartei.is_empty() {
                    zweck.clone()
                } else {
                    gegenpartei
                },
                unter: [tag_text(&tag), konto, zweck]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                betrag: Some(betrag.into()),
                seite: "geld".into(),
                reiter: Some("buchungen".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

fn dokumente(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let heu = "(d.dateiname || ' ' || d.art || ' ' || COALESCE(d.text, ''))";
    let (bedingung, werte) = sql_filter(woerter, heu, None, None);
    let sql = format!(
        "SELECT d.id, d.dateiname, d.art, d.eingegangen, COALESCE(d.text, '')
         FROM dokument d WHERE {bedingung} ORDER BY d.eingegangen DESC, d.id DESC"
    );
    let mut stmt = h.conn.prepare(&sql)?;
    let mut zeilen = stmt.query(params_from_iter(werte.iter().map(|w| w.as_ref())))?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let dateiname: String = z.get(1)?;
        let art: String = z.get(2)?;
        let text: String = z.get(4)?;
        let art_text = crate::besitz::ansicht::art_klartext(&art);
        let normal = normalisieren(&format!("{dateiname} {art} {art_text} {text}"));
        if !passt(&normal, woerter, None, None) {
            continue;
        }
        let eingegangen: String = z.get(3)?;
        let mut unter = vec![
            art_text.to_string(),
            tag_text(eingegangen.get(..10).unwrap_or_default()),
        ];
        if let Some(erstes) = woerter.first()
            && !normalisieren(&dateiname).contains(&erstes.text)
            && let Some(stelle) = fundstelle(&text, woerter)
        {
            unter.push(format!("„{stelle}“"));
        }
        treffer.push((
            Treffer {
                titel: dateiname,
                unter: unter
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                betrag: None,
                seite: "besitz".into(),
                reiter: Some("belege".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

fn gegenstaende(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let heu = "(g.name || ' ' || g.haendler || ' ' || g.seriennummer || ' ' || g.notiz || ' ' || \
               COALESCE((SELECT group_concat(p.text, ' ') FROM kauf_position p WHERE p.kauf_id = g.id), ''))";
    let (bedingung, werte) = sql_filter(woerter, heu, Some("g.preis_cent"), Some("g.kaufdatum"));
    let sql = format!(
        "SELECT g.id, g.name, g.haendler, g.kaufdatum, g.preis_cent, {heu}
         FROM kauf g WHERE {bedingung} ORDER BY g.kaufdatum DESC, g.id DESC"
    );
    let mut stmt = h.conn.prepare(&sql)?;
    let mut zeilen = stmt.query(params_from_iter(werte.iter().map(|w| w.as_ref())))?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let tag: String = z.get(3)?;
        let preis: Option<i64> = z.get(4)?;
        let heu: String = z.get(5)?;
        let normal = normalisieren(&format!(
            "{heu} {}",
            preis.map(|p| Cent::new(p).anzeigen()).unwrap_or_default()
        ));
        if !passt(&normal, woerter, preis.map(Cent::new), datum::lesen(&tag)) {
            continue;
        }
        let haendler: String = z.get(2)?;
        treffer.push((
            Treffer {
                titel: z.get(1)?,
                unter: [haendler, format!("gekauft {}", tag_text(&tag))]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                betrag: preis.map(|p| Cent::new(p).into()),
                seite: "besitz".into(),
                reiter: Some("gegenstaende".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

fn konten(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, name, bank, COALESCE(iban, ''), aktiv FROM konto ORDER BY aktiv DESC, sortierung, id",
    )?;
    let mut zeilen = stmt.query([])?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let name: String = z.get(1)?;
        let bank: String = z.get(2)?;
        let iban: String = z.get(3)?;
        let aktiv: bool = z.get(4)?;
        let normal = normalisieren(&format!("{name} {bank} {iban} {}", iban.replace(' ', "")));
        if !passt(&normal, woerter, None, None) {
            continue;
        }
        treffer.push((
            Treffer {
                titel: name,
                unter: if aktiv {
                    bank
                } else {
                    format!("{bank} · aufgelöst")
                },
                betrag: None,
                seite: "geld".into(),
                reiter: Some("konten".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

/// S5: Verträge nach Name, Anbieter und Referenz (Vertrags-, Kunden- oder Versicherungsnummer).
fn vertraege(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, name, anbieter, referenz, art FROM vertrag ORDER BY name, id")?;
    let mut zeilen = stmt.query([])?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let name: String = z.get(1)?;
        let anbieter: String = z.get(2)?;
        let referenz: String = z.get(3)?;
        let art: String = z.get(4)?;
        let art_text = match art.as_str() {
            "kredit" => "Kredit",
            "ratenkauf" => "Ratenkauf",
            "versicherung" => "Versicherung",
            "abo" => "Abo",
            _ => "Vertrag",
        };
        let normal = normalisieren(&format!(
            "{name} {anbieter} {referenz} {} {art_text} vertrag",
            // Nummern auch ohne Leer- und Trennzeichen („AK-2024-218“ ↔ „ak2024218“).
            referenz
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
        ));
        if !passt(&normal, woerter, None, None) {
            continue;
        }
        treffer.push((
            Treffer {
                titel: name,
                unter: [art_text.to_string(), anbieter, referenz]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                betrag: None,
                seite: "vertraege".into(),
                reiter: None,
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

fn zaehler(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, name, nummer, anbieter, art FROM zaehler ORDER BY id")?;
    let mut zeilen = stmt.query([])?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let name: String = z.get(1)?;
        let nummer: String = z.get(2)?;
        let anbieter: String = z.get(3)?;
        let art: String = z.get(4)?;
        let art_text = crate::energie::art_klartext(&art);
        let normal = normalisieren(&format!("{name} {nummer} {anbieter} {art_text} zähler"));
        if !passt(&normal, woerter, None, None) {
            continue;
        }
        treffer.push((
            Treffer {
                titel: name,
                unter: [art_text.to_string(), nummer, anbieter]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                betrag: None,
                seite: "besitz".into(),
                reiter: Some("energie".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

// ── T4: Betriebe, Rechnungen, Steuerfälle, Nebenkostenabrechnungen ──────────

fn verbinden(teile: impl IntoIterator<Item = String>) -> String {
    teile
        .into_iter()
        .filter(|t| !t.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Nummern auch ohne Leer- und Trennzeichen („RE-2026-014“ ↔ „re2026014“).
fn ohne_trennzeichen(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Betriebe nach Name, Tätigkeit, Inhaber und Steuernummer. Sprung: Steuern › Betriebe.
fn betriebe(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let mut stmt = h.conn.prepare(
        "SELECT b.id, b.name, b.taetigkeit, b.steuernummer, p.name, b.aktiv
         FROM betrieb b JOIN person p ON p.id = b.person_id ORDER BY b.aktiv DESC, b.name, b.id",
    )?;
    let mut zeilen = stmt.query([])?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let name: String = z.get(1)?;
        let taetigkeit: String = z.get(2)?;
        let steuernummer: String = z.get(3)?;
        let person: String = z.get(4)?;
        let aktiv: bool = z.get(5)?;
        let normal = normalisieren(&format!(
            "{name} {taetigkeit} {steuernummer} {} {person} betrieb",
            ohne_trennzeichen(&steuernummer)
        ));
        if !passt(&normal, woerter, None, None) {
            continue;
        }
        treffer.push((
            Treffer {
                titel: name,
                unter: verbinden([
                    taetigkeit,
                    format!("Betrieb von {person}"),
                    if aktiv {
                        String::new()
                    } else {
                        "beendet".into()
                    },
                ]),
                betrag: None,
                seite: "steuern".into(),
                reiter: Some("betriebe".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

/// Rechnungen der Betriebe (an Kunden und von Lieferanten) nach Partner, Nummer, Beschreibung,
/// Betrag und Rechnungsdatum. Sprung: Steuern › Betriebe, zum Betrieb der Rechnung.
fn rechnungen(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let mut stmt = h.conn.prepare(
        "SELECT r.betrieb_id, r.partner, r.nummer, r.beschreibung, r.rechnungsdatum, r.betrag_cent,
                r.richtung, r.status, b.name
         FROM betrieb_rechnung r JOIN betrieb b ON b.id = r.betrieb_id
         ORDER BY r.rechnungsdatum DESC, r.id DESC",
    )?;
    let mut zeilen = stmt.query([])?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let partner: String = z.get(1)?;
        let nummer: String = z.get(2)?;
        let beschreibung: String = z.get(3)?;
        let tag: String = z.get(4)?;
        let betrag = Cent::new(z.get(5)?);
        let richtung: String = z.get(6)?;
        let status: String = z.get(7)?;
        let betrieb: String = z.get(8)?;
        let art = if richtung == "forderung" {
            "Rechnung an Kunden"
        } else {
            "Rechnung an den Betrieb"
        };
        let normal = normalisieren(&format!(
            "{partner} {nummer} {} {beschreibung} {betrieb} {art} {}",
            ohne_trennzeichen(&nummer),
            betrag.anzeigen()
        ));
        if !passt(&normal, woerter, Some(betrag), datum::lesen(&tag)) {
            continue;
        }
        treffer.push((
            Treffer {
                titel: verbinden([partner, nummer]),
                unter: verbinden([
                    art.to_string(),
                    betrieb,
                    tag_text(&tag),
                    match status.as_str() {
                        "offen" => "offen".into(),
                        "erledigt" => "bezahlt".into(),
                        _ => "aufgegeben".into(),
                    },
                ]),
                betrag: Some(betrag.into()),
                seite: "steuern".into(),
                reiter: Some("betriebe".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

/// Fälle der Steuermappe nach Aussteller, Beschreibung, Art, Person, Jahr, Betrag und Datum.
/// Sprung: Steuern › Steuermappe, zum Fall.
fn steuerfaelle(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let mut stmt = h.conn.prepare(
        "SELECT f.id, f.aussteller, f.beschreibung, f.art, f.jahr, f.datum, f.betrag_cent,
                f.rechnung_cent, p.name
         FROM steuer_fall f JOIN person p ON p.id = f.person_id
         ORDER BY f.jahr DESC, f.datum DESC, f.id DESC",
    )?;
    let mut zeilen = stmt.query([])?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let aussteller: String = z.get(1)?;
        let beschreibung: String = z.get(2)?;
        let art: String = z.get(3)?;
        let jahr: i64 = z.get(4)?;
        let tag: Option<String> = z.get(5)?;
        let betrag: Option<i64> = z.get(6)?;
        let rechnung: Option<i64> = z.get(7)?;
        let person: String = z.get(8)?;
        let art_name = crate::steuermappe::arten::art(&art).name;
        let normal = normalisieren(&format!(
            "{aussteller} {beschreibung} {art_name} {person} {jahr} steuerfall steuermappe {} {}",
            betrag.map(|b| Cent::new(b).anzeigen()).unwrap_or_default(),
            rechnung
                .map(|b| Cent::new(b).anzeigen())
                .unwrap_or_default(),
        ));
        let tag = tag.as_deref().and_then(datum::lesen);
        // Ein Betrag als Suchwort passt auf den zählenden Betrag oder den Rechnungsbetrag.
        if !passt(&normal, woerter, betrag.map(Cent::new), tag)
            && !passt(&normal, woerter, rechnung.map(Cent::new), tag)
        {
            continue;
        }
        treffer.push((
            Treffer {
                titel: if aussteller.trim().is_empty() {
                    if beschreibung.trim().is_empty() {
                        art_name.to_string()
                    } else {
                        beschreibung.clone()
                    }
                } else {
                    aussteller.clone()
                },
                unter: verbinden([
                    art_name.to_string(),
                    format!("Steuermappe {person} {jahr}"),
                    if aussteller.trim().is_empty() {
                        String::new()
                    } else {
                        beschreibung
                    },
                ]),
                // Fehlt der zählende Betrag, steht hier nichts – keine 0,00 €.
                betrag: betrag.map(|b| Cent::new(b).into()),
                seite: "steuern".into(),
                reiter: Some("steuermappe".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

/// Nebenkostenabrechnungen nach Vermieter, Wohnung und Zeitraum (Jahr oder Datum).
/// Sprung: Besitz › Nebenkosten, zur Abrechnung.
fn nebenkosten(h: &Haushalt, woerter: &[Wort]) -> Ergebnis<Vec<Kandidat>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, vermieter, objekt, zeitraum_von, zeitraum_bis, ergebnis_cent
         FROM nk_abrechnung ORDER BY zeitraum_bis DESC, id DESC",
    )?;
    let mut zeilen = stmt.query([])?;
    let mut treffer = Vec::new();
    while let Some(z) = zeilen.next()? {
        let vermieter: String = z.get(1)?;
        let objekt: String = z.get(2)?;
        let von: Option<String> = z.get(3)?;
        let bis: Option<String> = z.get(4)?;
        let ergebnis: Option<i64> = z.get(5)?;
        let von_tag = von.as_deref().and_then(datum::lesen);
        let bis_tag = bis.as_deref().and_then(datum::lesen);
        let zeitraum = match (von_tag, bis_tag) {
            (Some(v), Some(b)) => format!("{} – {}", datum::anzeigen(v), datum::anzeigen(b)),
            (None, Some(b)) => format!("bis {}", datum::anzeigen(b)),
            (Some(v), None) => format!("ab {}", datum::anzeigen(v)),
            (None, None) => String::new(),
        };
        let normal = normalisieren(&format!(
            "{vermieter} {objekt} {zeitraum} nebenkostenabrechnung betriebskosten {}",
            ergebnis
                .map(|e| Cent::new(e).betrag().anzeigen())
                .unwrap_or_default()
        ));
        let betrag = ergebnis.map(Cent::new);
        if !passt(&normal, woerter, betrag, bis_tag) && !passt(&normal, woerter, betrag, von_tag) {
            continue;
        }
        treffer.push((
            Treffer {
                titel: if vermieter.trim().is_empty() {
                    "Nebenkostenabrechnung".into()
                } else {
                    vermieter
                },
                unter: verbinden([
                    "Nebenkostenabrechnung".to_string(),
                    zeitraum,
                    objekt,
                    match ergebnis {
                        Some(e) if e > 0 => "Nachzahlung".into(),
                        Some(e) if e < 0 => "Erstattung".into(),
                        _ => String::new(),
                    },
                ]),
                betrag: betrag.map(|b| b.betrag().into()),
                seite: "besitz".into(),
                reiter: Some("nebenkosten".into()),
                id: Some(z.get(0)?),
            },
            normal,
        ));
    }
    Ok(treffer)
}

fn seiten(woerter: &[Wort]) -> Vec<Kandidat> {
    SEITEN
        .iter()
        .map(|(titel, stichwoerter, seite, reiter)| {
            (
                Treffer {
                    titel: (*titel).into(),
                    unter: "Seite öffnen".into(),
                    betrag: None,
                    seite: (*seite).into(),
                    reiter: reiter.map(Into::into),
                    id: None,
                },
                normalisieren(&format!("{titel} {stichwoerter}")),
            )
        })
        .filter(|(_, normal)| passt(normal, woerter, None, None))
        .collect()
}

/// Sucht über alles. Leere oder sehr kurze Eingaben liefern nur einen Hinweis.
pub fn suchen(h: &Haushalt, eingabe: &str) -> Ergebnis<SuchErgebnis> {
    let woerter = woerter(eingabe);
    if woerter
        .iter()
        .map(|w| w.text.chars().count())
        .sum::<usize>()
        < 2
    {
        return Ok(SuchErgebnis {
            gruppen: vec![],
            leer: Some(
                "Wonach suchen? Zum Beispiel Händler, Betrag, Gegenstand, Belegtext oder Seite."
                    .into(),
            ),
        });
    }
    let mut gruppen = Vec::new();
    gruppen.extend(gruppe("Seiten", seiten(&woerter)));
    gruppen.extend(gruppe("Buchungen", buchungen(h, &woerter)?));
    gruppen.extend(gruppe("Gegenstände", gegenstaende(h, &woerter)?));
    gruppen.extend(gruppe("Dokumente", dokumente(h, &woerter)?));
    if tabelle_da(h, "vertrag")? {
        gruppen.extend(gruppe("Verträge", vertraege(h, &woerter)?));
    }
    gruppen.extend(gruppe("Konten", konten(h, &woerter)?));
    if tabelle_da(h, "zaehler")? {
        gruppen.extend(gruppe("Zähler", zaehler(h, &woerter)?));
    }
    // T4: Steuern und Nebenkosten.
    if tabelle_da(h, "betrieb")? {
        gruppen.extend(gruppe("Betriebe", betriebe(h, &woerter)?));
        gruppen.extend(gruppe("Rechnungen", rechnungen(h, &woerter)?));
    }
    if tabelle_da(h, "steuer_fall")? {
        gruppen.extend(gruppe("Steuerfälle", steuerfaelle(h, &woerter)?));
    }
    if tabelle_da(h, "nk_abrechnung")? {
        gruppen.extend(gruppe("Nebenkostenabrechnungen", nebenkosten(h, &woerter)?));
    }
    let leer = gruppen
        .is_empty()
        .then(|| format!("Nichts gefunden zu „{}“.", eingabe.trim()));
    Ok(SuchErgebnis { gruppen, leer })
}

/// Für die Browser-Vorschau: alle durchsuchbaren Einträge mit Gruppe und normalisiertem Text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IndexEintrag {
    pub gruppe: String,
    pub text: String,
    pub treffer: Treffer,
}

pub fn vorschau_index(h: &Haushalt) -> Ergebnis<Vec<IndexEintrag>> {
    let mut liste = Vec::new();
    for (gruppe, kandidaten) in [
        ("Seiten", seiten(&[])),
        ("Buchungen", buchungen(h, &[])?),
        ("Gegenstände", gegenstaende(h, &[])?),
        ("Dokumente", dokumente(h, &[])?),
        ("Verträge", vertraege(h, &[])?),
        ("Konten", konten(h, &[])?),
        ("Zähler", zaehler(h, &[])?),
        ("Betriebe", betriebe(h, &[])?),
        ("Rechnungen", rechnungen(h, &[])?),
        ("Steuerfälle", steuerfaelle(h, &[])?),
        ("Nebenkostenabrechnungen", nebenkosten(h, &[])?),
    ] {
        for (treffer, text) in kandidaten {
            liste.push(IndexEintrag {
                gruppe: gruppe.into(),
                text,
                treffer,
            });
        }
    }
    Ok(liste)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisieren_und_sql_stuecke() {
        assert_eq!(normalisieren("Möbelhaus NORDWERK"), "moebelhaus nordwerk");
        assert_eq!(normalisieren("Straße Café"), "strasse cafe");
        assert_eq!(sql_stueck("moebelhaus").as_deref(), Some("belhaus"));
        assert_eq!(sql_stueck("nordwerk").as_deref(), Some("nordwerk"));
        assert_eq!(sql_stueck("oel"), None);
        assert_eq!(sql_stueck("50%").as_deref(), Some("50"));
    }

    #[test]
    fn woerter_mit_betrag_und_datum() {
        let w = woerter("Sofa 899 23.11.2026");
        assert_eq!(w[0].betrag, None);
        assert_eq!(w[1].betrag, Some(Cent::new(89900)));
        assert_eq!(w[2].datum, datum::lesen("2026-11-23"));
        assert!(passt("sofa lindholm", &w[..1], None, None));
        assert!(passt("x", &w[1..2], Some(Cent::new(-89900)), None));
    }
}
