//! Ein Kontoauszug oder Export als gemeinsame Zwischenform – egal, woher er kommt.
//!
//! Wer Umsätze einliest (PDF-Auszug in AP2, CSV/camt-Export in AP1, Ordner, Paperless),
//! baut daraus einen [`Auszug`] und übergibt ihn an [`buchen`]. Nur hier werden Umsätze
//! aus fremden Quellen in den Haushalt geschrieben.
//!
//! **Dieselbe Buchung aus mehreren Quellen** (Bank-CSV, Finanzguru, camt, PDF-Auszug) wird nur
//! einmal gezählt (AP1). Ein eingelesener Umsatz gilt als schon vorhanden, wenn im selben Konto ein
//! Umsatz mit gleichem Betrag liegt, dessen Buchungstag oder Wertstellung höchstens
//! `import.abgleich_tage` Tage (Standard 3) abweicht und dessen Text ähnlich ist (gemeinsames
//! Stichwort, z. B. „REWE“). Jeder vorhandene Umsatz wird pro Einlesen höchstens einmal
//! zugeordnet – so bleiben zwei echte gleiche Käufe zwei. Bei mehreren Kandidaten gewinnt der
//! beste (gleicher Fingerabdruck, dann kleinster Tagesabstand, dann ähnlichster Text).
//!
//! Zugeordnete Umsätze werden ergänzt statt doppelt gebucht: fehlende Wertstellung, Mandatsreferenz,
//! Gläubiger-ID und leere Texte werden nachgetragen, eine Vormerkung wird zur Buchung, ein
//! Kontoauszug mit stimmender Saldenprobe macht sie „nachgewiesen“ (Tag laut Auszug). Jede gelesene
//! Zeile wird zusätzlich in `umsatz_quelle` festgehalten – nichts geht verloren.
//! Vormerkungen, die ein neuer Export derselben Quelle für seinen Zeitraum nicht mehr enthält,
//! sind entfallen und werden entfernt.

use crate::aufgaben::{self, Bezug, NeueAufgabe};
use crate::buchungen::Stufe;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use time::{Duration, OffsetDateTime};

// Schritt 6 · R2: Anfangsstand aus dem ersten Kontoauszug vorschlagen.
pub mod anfangsstand;

/// Woran das Konto eines Auszugs erkannt wird.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KontoHinweis {
    /// IBAN in beliebiger Schreibweise (Leerzeichen egal). Wird nicht auf Prüfziffer geprüft.
    pub iban: Option<String>,
    /// Kontonummer, Kartennummer (Endziffern) oder Name, falls keine IBAN da ist.
    pub sonstiges: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuszugUmsatz {
    pub datum: Tag,
    pub wertstellung: Option<Tag>,
    pub betrag: Cent,
    pub gegenpartei: String,
    pub verwendungszweck: String,
    pub mandatsreferenz: Option<String>,
    pub glaeubiger_id: Option<String>,
    /// IBAN der Gegenseite, falls die Quelle sie nennt (für Umbuchungen und Wächter).
    #[serde(default)]
    pub gegen_iban: Option<String>,
    /// Noch nicht gebucht (Vormerkung der Bank).
    pub vorgemerkt: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auszug {
    pub konto: KontoHinweis,
    /// Zeitraum des Auszugs. `von` fehlt bei manchen Exporten.
    pub von: Option<Tag>,
    pub bis: Tag,
    /// Salden laut Bank. Fehlen sie, ist keine Saldenprobe möglich.
    pub anfangssaldo: Option<Cent>,
    pub endsaldo: Option<Cent>,
    pub waehrung: String,
    pub umsaetze: Vec<AuszugUmsatz>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerkunftArt {
    /// Kontoauszug der Bank (PDF, Foto). Belegt Umsätze und Endsaldo.
    Auszug,
    /// Export aus Bank oder App (CSV, camt). Belegt Umsätze, aber keinen Monatsabschluss.
    Export,
    /// Früherer direkter Abruf bei der Bank (seit Schritt 6 ausgebaut). Bleibt, damit so
    /// eingelesene Umsätze alter Haushaltsdateien lesbar bleiben.
    Abruf,
}

impl HerkunftArt {
    pub fn als_text(self) -> &'static str {
        match self {
            HerkunftArt::Auszug => "auszug",
            HerkunftArt::Export => "export",
            HerkunftArt::Abruf => "abruf",
        }
    }

    pub fn aus_text(text: &str) -> HerkunftArt {
        match text {
            "auszug" => HerkunftArt::Auszug,
            "abruf" => HerkunftArt::Abruf,
            _ => HerkunftArt::Export,
        }
    }
}

pub struct Herkunftsangabe<'a> {
    pub art: HerkunftArt,
    /// Für Menschen, z. B. „Kontoauszug Sparkasse 11/2026“.
    pub bezeichnung: &'a str,
    /// Technisches Format, z. B. `pdf`, `csv-finanzguru`, `camt053`.
    pub format: &'a str,
    pub dokument_id: Option<i64>,
    pub datei_hash: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "ergebnis", rename_all = "snake_case")]
pub enum Saldenprobe {
    /// Anfangssaldo + Umsätze = Endsaldo.
    Stimmt,
    Abweichung {
        erwartet: Cent,
        berechnet: Cent,
    },
    /// Der Auszug enthält keine Salden.
    NichtMoeglich,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Einlesebericht {
    pub konto_id: i64,
    pub herkunft_id: i64,
    pub neu: usize,
    pub schon_vorhanden: usize,
    pub saldenprobe: Saldenprobe,
    /// Gesetzt, wenn der Endsaldo als Nachweis festgehalten wurde.
    pub nachweis_bis: Option<Tag>,
    /// Fertiger Satz für die Oberfläche, z. B. „12 neue Umsätze, 3 schon vorhanden. Saldenprobe stimmt.“
    pub text: String,
    /// Vorhandene Umsätze, bei denen fehlende Angaben nachgetragen wurden.
    pub ergaenzt: usize,
    /// Vormerkungen, die jetzt als gebucht kamen (aktualisiert statt neu angelegt).
    pub vormerkungen_gebucht: usize,
    /// Vormerkungen, die die Quelle nicht mehr meldet (entfernt).
    pub vormerkungen_entfallen: usize,
}

/// Merkt die IBAN der Gegenseite am Umsatz, wenn sie dort noch fehlt.
fn gegen_iban_ergaenzen(h: &Haushalt, umsatz_id: i64, u: &AuszugUmsatz) -> Ergebnis<()> {
    if let Some(iban) = &u.gegen_iban {
        h.conn.execute(
            "UPDATE umsatz SET gegen_iban = COALESCE(gegen_iban, ?2) WHERE id = ?1",
            params![umsatz_id, iban_normal(iban)],
        )?;
    }
    Ok(())
}

/// IBAN ohne Leerzeichen, in Großbuchstaben.
pub fn iban_normal(iban: &str) -> String {
    iban.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect()
}

/// Schlüssel, unter dem eine Zuordnung „dieser Hinweis → dieses Konto“ gemerkt wird
/// (Tabelle `import_konto`). `None`, wenn der Hinweis leer ist.
pub fn hinweis_schluessel(hinweis: &KontoHinweis) -> Option<String> {
    if let Some(iban) = hinweis.iban.as_deref().filter(|i| !i.trim().is_empty()) {
        return Some(format!("iban:{}", iban_normal(iban)));
    }
    hinweis
        .sonstiges
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("name:{}", s.to_lowercase()))
}

/// Sucht das Konto zum Auszug: zuerst über die IBAN, dann über eine gemerkte Zuordnung
/// (Antwort auf „Zu welchem Konto gehört …?“), zuletzt über den Namen. Ein Konto mit einer
/// anderen IBAN wird nie über den Namen gefunden.
pub fn konto_finden(h: &Haushalt, hinweis: &KontoHinweis) -> Ergebnis<Option<i64>> {
    let gesucht = hinweis
        .iban
        .as_deref()
        .map(iban_normal)
        .filter(|i| !i.is_empty());
    if let Some(gesucht) = &gesucht {
        let mut stmt = h
            .conn
            .prepare("SELECT id, iban FROM konto WHERE iban IS NOT NULL AND aktiv = 1")?;
        let treffer = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(Result::ok)
            .find(|(_, i)| iban_normal(i) == *gesucht);
        if let Some((id, _)) = treffer {
            return Ok(Some(id));
        }
    }
    if let Some(schluessel) = hinweis_schluessel(hinweis) {
        let gemerkt: Option<i64> = h
            .conn
            .query_row(
                "SELECT k.id FROM import_konto i JOIN konto k ON k.id = i.konto_id
                 WHERE i.schluessel = ?1 AND k.aktiv = 1",
                params![schluessel],
                |r| r.get(0),
            )
            .optional()?;
        if gemerkt.is_some() {
            return Ok(gemerkt);
        }
    }
    // Schritt 7 · B: Kreditkarte über die Kartennummer (Endziffern, dazu die bekannten
    // Anfangsziffern). Nur wenn genau ein Konto passt.
    if let Some(k) = karte_finden(h, hinweis)? {
        return Ok(Some(k));
    }
    if let Some(text) = &hinweis.sonstiges {
        let treffer: Option<(i64, Option<String>)> = h
            .conn
            .query_row(
                "SELECT id, iban FROM konto WHERE aktiv = 1 AND lower(name) = lower(?1)",
                params![text.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        return Ok(treffer
            .filter(|(_, iban)| match (&gesucht, iban) {
                (Some(g), Some(i)) => iban_normal(i) == *g,
                _ => true,
            })
            .map(|(id, _)| id));
    }
    Ok(None)
}

/// Kartennummer aus dem Hinweis (Feld „IBAN“ oder Name/Kontonummer), falls eine darin steht.
pub fn karte_im_hinweis(hinweis: &KontoHinweis) -> Option<crate::erfassen::karte::KartenMuster> {
    [hinweis.iban.as_deref(), hinweis.sonstiges.as_deref()]
        .into_iter()
        .flatten()
        .find_map(crate::erfassen::karte::karte_im_text)
}

/// Sucht das Kreditkartenkonto zu einer Kartennummer im Hinweis. Passen mehrere Konten
/// (gleiche Endziffern, Anfang unbekannt), entscheidet der Mensch.
fn karte_finden(h: &Haushalt, hinweis: &KontoHinweis) -> Ergebnis<Option<i64>> {
    use crate::erfassen::karte;
    let Some(gesucht) = karte_im_hinweis(hinweis) else {
        return Ok(None);
    };
    let mut stmt = h.conn.prepare(
        "SELECT id, kartennummer FROM konto
         WHERE aktiv = 1 AND kartennummer IS NOT NULL AND trim(kartennummer) <> ''",
    )?;
    let treffer: Vec<i64> = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .filter_map(Result::ok)
        .filter(|(_, k)| {
            karte::muster_aus_gespeichert(k).is_some_and(|m| karte::passt(&m, &gesucht))
        })
        .map(|(id, _)| id)
        .collect();
    Ok(match treffer.as_slice() {
        [eins] => Some(*eins),
        _ => None,
    })
}

/// Einfacher Fingerabdruck: Tag, Betrag und vereinfachter Text.
/// Zwei echte gleiche Käufe am selben Tag haben denselben Fingerabdruck; sie werden über
/// die Anzahl unterschieden (siehe [`buchen`]).
pub fn fingerabdruck(u: &AuszugUmsatz) -> String {
    let text: String = format!("{} {}", u.gegenpartei, u.verwendungszweck)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    format!("{}|{}|{}", datum::iso(u.datum), u.betrag.als_cent(), text)
}

/// Wörter, die in fast jedem Buchungstext vorkommen und nichts über die Gegenpartei sagen.
const FUELLWOERTER: &[&str] = &[
    "kartenzahlung",
    "lastschrift",
    "sepa",
    "gmbh",
    "und",
    "der",
    "die",
    "das",
    "fuer",
    "von",
    "mit",
    "zahlung",
    "ueberweisung",
    "dauerauftrag",
    "gutschrift",
    "basislastschrift",
    "folgelastschrift",
    "erstlastschrift",
    "einzug",
    "debitk",
    "visa",
    "mastercard",
    "girocard",
    "karte",
    "kauf",
    "umsatz",
    "online",
    "end",
    "ref",
    "mref",
    "cred",
    "eref",
    "svwz",
    "datum",
    "uhr",
    "bei",
    "the",
    "card",
    "payment",
    "transfer",
    "from",
    "nicht",
    "angegeben",
    "notprovided",
    "eur",
    "euro",
    "sagt",
    "danke",
    "buchung",
    "vorgemerkt",
    "auftrag",
    "kundenreferenz",
    "mandatsref",
    "glaeubiger",
    "elv",
    "pos",
    "ecom",
    "debit",
    "credit",
    "pending",
    "markt",
];

/// Bedeutsame Wörter eines Buchungstexts: klein, Umlaute ausgeschrieben, ohne Zahlen und Füllwörter.
fn stichwoerter(gegenpartei: &str, zweck: &str) -> HashSet<String> {
    let mut text = String::new();
    for c in format!("{gegenpartei} {zweck}").chars() {
        match c {
            'ä' | 'Ä' => text.push_str("ae"),
            'ö' | 'Ö' => text.push_str("oe"),
            'ü' | 'Ü' => text.push_str("ue"),
            'ß' => text.push_str("ss"),
            c if c.is_alphanumeric() => text.extend(c.to_lowercase()),
            _ => text.push(' '),
        }
    }
    text.split_whitespace()
        .filter(|w| w.chars().count() >= 3)
        .filter(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .filter(|w| !FUELLWOERTER.contains(w))
        .map(str::to_string)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Textvergleich {
    /// Mindestens ein gemeinsames Stichwort; Wert = Anteil gemeinsamer Wörter in Prozent.
    Aehnlich(u32),
    /// Einer der Texte hat keine Stichwörter.
    Unbekannt,
    Verschieden,
}

fn texte_vergleichen(a: &HashSet<String>, b: &HashSet<String>) -> Textvergleich {
    if a.is_empty() || b.is_empty() {
        return Textvergleich::Unbekannt;
    }
    let passt = |x: &String, y: &String| {
        x == y
            || (x.len() >= 4
                && y.len() >= 4
                && (x.starts_with(y.as_str()) || y.starts_with(x.as_str())))
    };
    let gemeinsam = a.iter().filter(|x| b.iter().any(|y| passt(x, y))).count();
    if gemeinsam == 0 {
        Textvergleich::Verschieden
    } else {
        Textvergleich::Aehnlich((gemeinsam * 100 / a.len().min(b.len())).min(100) as u32)
    }
}

/// Ein schon gebuchter Umsatz, der zum Abgleich in Frage kommt.
struct Vorhanden {
    id: i64,
    datum: Tag,
    wertstellung: Option<Tag>,
    betrag: i64,
    gegenpartei: String,
    zweck: String,
    stufe: String,
    fingerabdruck: Option<String>,
    format: Option<String>,
    mandatsreferenz: Option<String>,
    glaeubiger_id: Option<String>,
}

fn tagesabstand(a: Tag, a_wert: Option<Tag>, b: Tag, b_wert: Option<Tag>) -> i64 {
    let mut kleinster = i64::MAX;
    for x in [Some(a), a_wert].into_iter().flatten() {
        for y in [Some(b), b_wert].into_iter().flatten() {
            kleinster = kleinster.min((x - y).whole_days().abs());
        }
    }
    kleinster
}

/// Ordnet eingelesene Umsätze vorhandenen zu. Rückgabe je eingelesenem Umsatz: Index in `vorhanden`.
fn zuordnen(neu: &[AuszugUmsatz], vorhanden: &[Vorhanden], tage: i64) -> Vec<Option<usize>> {
    let neu_woerter: Vec<_> = neu
        .iter()
        .map(|u| stichwoerter(&u.gegenpartei, &u.verwendungszweck))
        .collect();
    let alt_woerter: Vec<_> = vorhanden
        .iter()
        .map(|v| stichwoerter(&v.gegenpartei, &v.zweck))
        .collect();
    // (gleicher Fingerabdruck? 0 : 1, Tagesabstand, 100 − Ähnlichkeit, i, j)
    let mut paare: Vec<(u8, i64, u32, usize, usize)> = Vec::new();
    for (i, u) in neu.iter().enumerate() {
        let fa = fingerabdruck(u);
        for (j, v) in vorhanden.iter().enumerate() {
            if v.betrag != u.betrag.als_cent() {
                continue;
            }
            let abstand = tagesabstand(u.datum, u.wertstellung, v.datum, v.wertstellung);
            if abstand > tage {
                continue;
            }
            let gleich = v.fingerabdruck.as_deref() == Some(fa.as_str());
            let aehnlichkeit = match texte_vergleichen(&neu_woerter[i], &alt_woerter[j]) {
                _ if gleich => 100,
                Textvergleich::Aehnlich(p) => p,
                Textvergleich::Unbekannt if abstand == 0 => 0,
                _ => continue,
            };
            paare.push((u8::from(!gleich), abstand, 100 - aehnlichkeit, i, j));
        }
    }
    paare.sort_unstable();
    let mut ergebnis = vec![None; neu.len()];
    let mut vergeben = vec![false; vorhanden.len()];
    for (_, _, _, i, j) in paare {
        if ergebnis[i].is_none() && !vergeben[j] {
            ergebnis[i] = Some(j);
            vergeben[j] = true;
        }
    }
    ergebnis
}

fn abgleich_tage(h: &Haushalt) -> i64 {
    crate::einstellungen::lesen(h, "import.abgleich_tage")
        .ok()
        .and_then(|w| w.trim().parse::<i64>().ok())
        .filter(|t| (0..=14).contains(t))
        .unwrap_or(3)
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Schreibt die Umsätze eines Auszugs in das Konto.
///
/// - Umsätze, die schon da sind – aus derselben oder einer anderen Quelle –, werden nicht doppelt
///   gebucht, sondern ergänzt (siehe Moduldokumentation). Jeder vorhandene Umsatz wird höchstens
///   einmal zugeordnet: derselbe Auszug zweimal → nichts Neues; zwei gleiche Käufe → zwei
///   (Abnahmefall 1).
/// - Stimmt die Saldenprobe eines Kontoauszugs, gelten alle seine Umsätze als nachgewiesen und
///   der Endsaldo wird als Nachweis festgehalten. Sonst werden sie gebucht und eine Aufgabe gemeldet.
pub fn buchen(
    h: &Haushalt,
    konto_id: i64,
    auszug: &Auszug,
    herkunft: &Herkunftsangabe,
) -> Ergebnis<Einlesebericht> {
    h.schreibbar()?;
    if auszug.umsaetze.iter().any(|u| u.datum > auszug.bis) {
        return Err(Fehler::Ungueltig(
            "Der Auszug enthält Umsätze nach seinem Enddatum.".into(),
        ));
    }
    let punkt = h.schritt()?;

    let saldenprobe = match (auszug.anfangssaldo, auszug.endsaldo) {
        (Some(anfang), Some(ende)) => {
            let summe: Cent = auszug
                .umsaetze
                .iter()
                .filter(|u| !u.vorgemerkt)
                .map(|u| u.betrag)
                .sum();
            let berechnet = anfang + summe;
            if berechnet == ende {
                Saldenprobe::Stimmt
            } else {
                Saldenprobe::Abweichung {
                    erwartet: ende,
                    berechnet,
                }
            }
        }
        _ => Saldenprobe::NichtMoeglich,
    };
    let belegt = herkunft.art == HerkunftArt::Auszug && saldenprobe == Saldenprobe::Stimmt;

    h.conn.execute(
        "INSERT INTO herkunft(art, bezeichnung, format, dokument_id, datei_hash, eingelesen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            herkunft.art.als_text(),
            herkunft.bezeichnung,
            herkunft.format,
            herkunft.dokument_id,
            herkunft.datei_hash,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    let herkunft_id = h.conn.last_insert_rowid();

    // Kandidaten für den Abgleich: dasselbe Konto, Zeitraum großzügig um den Auszug herum.
    let tage = abgleich_tage(h);
    let erster = auszug
        .umsaetze
        .iter()
        .flat_map(|u| [Some(u.datum), u.wertstellung])
        .flatten()
        .chain(auszug.von)
        .min()
        .unwrap_or(auszug.bis);
    let rand = Duration::days(tage + 7);
    let vorhanden: Vec<Vorhanden> = {
        let mut stmt = h.conn.prepare(
            "SELECT u.id, u.datum, u.wertstellung, u.betrag_cent, u.gegenpartei, u.verwendungszweck,
                    u.stufe, u.fingerabdruck, hk.format, u.mandatsreferenz, u.glaeubiger_id
             FROM umsatz u LEFT JOIN herkunft hk ON hk.id = u.herkunft_id
             WHERE u.konto_id = ?1 AND u.datum >= ?2 AND u.datum <= ?3
             ORDER BY u.datum, u.id",
        )?;
        let zeilen = stmt.query_map(
            params![
                konto_id,
                datum::iso(erster - rand),
                datum::iso(auszug.bis + rand)
            ],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, Option<String>>(10)?,
                ))
            },
        )?;
        let mut liste = Vec::new();
        for z in zeilen {
            let (id, d, w, betrag, gegenpartei, zweck, stufe, fa, format, mref, gid) = z?;
            let Some(d) = datum::lesen(&d) else { continue };
            liste.push(Vorhanden {
                id,
                datum: d,
                wertstellung: w.as_deref().and_then(datum::lesen),
                betrag,
                gegenpartei,
                zweck,
                stufe,
                fingerabdruck: fa,
                format,
                mandatsreferenz: mref,
                glaeubiger_id: gid,
            });
        }
        liste
    };
    let zuordnung = zuordnen(&auszug.umsaetze, &vorhanden, tage);

    let (mut neu, mut schon, mut ergaenzt, mut gebucht_jetzt) = (0, 0, 0, 0);
    let mut neue_ids = Vec::new();
    let mut zugeordnet = vec![false; vorhanden.len()];
    for (u, treffer) in auszug.umsaetze.iter().zip(&zuordnung) {
        let fa = fingerabdruck(u);
        let stufe = if u.vorgemerkt {
            Stufe::Vorgemerkt
        } else if belegt {
            Stufe::Nachgewiesen
        } else {
            Stufe::Gebucht
        };
        let umsatz_id = if let Some(j) = *treffer {
            let v = &vorhanden[j];
            zugeordnet[j] = true;
            schon += 1;
            if v.stufe == "vorgemerkt" && !u.vorgemerkt {
                // Die Vormerkung ist jetzt gebucht: dieselbe Zeile aktualisieren (Kategorie bleibt).
                h.conn.execute(
                    "UPDATE umsatz SET datum = ?2, wertstellung = COALESCE(?3, wertstellung),
                            gegenpartei = CASE WHEN ?4 <> '' THEN ?4 ELSE gegenpartei END,
                            verwendungszweck = CASE WHEN ?5 <> '' THEN ?5 ELSE verwendungszweck END,
                            mandatsreferenz = COALESCE(mandatsreferenz, ?6),
                            glaeubiger_id = COALESCE(glaeubiger_id, ?7),
                            stufe = ?8, quelle = ?9, herkunft_id = ?10, fingerabdruck = ?11
                     WHERE id = ?1",
                    params![
                        v.id,
                        datum::iso(u.datum),
                        u.wertstellung.map(datum::iso),
                        u.gegenpartei,
                        u.verwendungszweck,
                        u.mandatsreferenz,
                        u.glaeubiger_id,
                        stufe.als_text(),
                        herkunft.art.als_text(),
                        herkunft_id,
                        fa
                    ],
                )?;
                gegen_iban_ergaenzen(h, v.id, u)?;
                gebucht_jetzt += 1;
                neue_ids.push(v.id);
            } else {
                let fehlte = (v.wertstellung.is_none() && u.wertstellung.is_some())
                    || (v.mandatsreferenz.is_none() && u.mandatsreferenz.is_some())
                    || (v.glaeubiger_id.is_none() && u.glaeubiger_id.is_some())
                    || (v.gegenpartei.is_empty() && !u.gegenpartei.is_empty())
                    || (v.zweck.is_empty() && !u.verwendungszweck.is_empty());
                if fehlte {
                    ergaenzt += 1;
                }
                // Ein Kontoauszug mit stimmender Saldenprobe ist maßgeblich für Tag und Stufe.
                let nachweisen = belegt && !u.vorgemerkt;
                gegen_iban_ergaenzen(h, v.id, u)?;
                h.conn.execute(
                    "UPDATE umsatz SET
                            wertstellung = CASE WHEN ?8 THEN COALESCE(?2, wertstellung) ELSE COALESCE(wertstellung, ?2) END,
                            mandatsreferenz = COALESCE(mandatsreferenz, ?3),
                            glaeubiger_id = COALESCE(glaeubiger_id, ?4),
                            gegenpartei = CASE WHEN gegenpartei = '' THEN ?5 ELSE gegenpartei END,
                            verwendungszweck = CASE WHEN verwendungszweck = '' THEN ?6 ELSE verwendungszweck END,
                            datum = CASE WHEN ?8 THEN ?7 ELSE datum END,
                            stufe = CASE WHEN ?8 THEN 'nachgewiesen'
                                         WHEN stufe = 'vorgemerkt' AND ?9 = 0 THEN 'gebucht'
                                         ELSE stufe END
                     WHERE id = ?1",
                    params![
                        v.id,
                        u.wertstellung.map(datum::iso),
                        u.mandatsreferenz,
                        u.glaeubiger_id,
                        u.gegenpartei,
                        u.verwendungszweck,
                        datum::iso(u.datum),
                        nachweisen,
                        u.vorgemerkt
                    ],
                )?;
            }
            v.id
        } else {
            h.conn.execute(
                "INSERT INTO umsatz(konto_id, datum, wertstellung, betrag_cent, waehrung, gegenpartei,
                                    verwendungszweck, mandatsreferenz, glaeubiger_id, stufe, quelle,
                                    herkunft_id, fingerabdruck)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    konto_id,
                    datum::iso(u.datum),
                    u.wertstellung.map(datum::iso),
                    u.betrag.als_cent(),
                    auszug.waehrung,
                    u.gegenpartei,
                    u.verwendungszweck,
                    u.mandatsreferenz,
                    u.glaeubiger_id,
                    stufe.als_text(),
                    herkunft.art.als_text(),
                    herkunft_id,
                    fa
                ],
            )?;
            let id = h.conn.last_insert_rowid();
            gegen_iban_ergaenzen(h, id, u)?;
            neue_ids.push(id);
            neu += 1;
            id
        };
        h.conn.execute(
            "INSERT INTO umsatz_quelle(umsatz_id, herkunft_id, datum, wertstellung, betrag_cent,
                                       gegenpartei, verwendungszweck, mandatsreferenz, glaeubiger_id, vorgemerkt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                umsatz_id,
                herkunft_id,
                datum::iso(u.datum),
                u.wertstellung.map(datum::iso),
                u.betrag.als_cent(),
                u.gegenpartei,
                u.verwendungszweck,
                u.mandatsreferenz,
                u.glaeubiger_id,
                u.vorgemerkt
            ],
        )?;
    }

    // Vormerkungen derselben Quelle, die im Zeitraum dieses Exports nicht mehr vorkommen, sind entfallen.
    let mut entfallen = 0;
    if let Some(von) = auszug
        .von
        .or_else(|| auszug.umsaetze.iter().map(|u| u.datum).min())
    {
        for (j, v) in vorhanden.iter().enumerate() {
            if !zugeordnet[j]
                && v.stufe == "vorgemerkt"
                && v.format.as_deref() == Some(herkunft.format)
                && v.datum >= von
                && v.datum <= auszug.bis
            {
                crate::buchungen::umsatz_entfernen(h, v.id)?;
                entfallen += 1;
            }
        }
    }
    crate::buchungen::nach_dem_buchen(h, &neue_ids)?;
    // Schritt 8 · E: Die neuen Buchungen für die KI vormerken (der Lauf startet nach dem Einlesen).
    crate::ki::nach_einlesen::vormerken(h, &neue_ids)?;

    let mut nachweis_bis = None;
    if belegt && let Some(ende) = auszug.endsaldo {
        h.conn.execute(
            "INSERT INTO nachweis(konto_id, bis, endsaldo_cent, quelle) VALUES (?1, ?2, ?3, ?4)",
            params![
                konto_id,
                datum::iso(auszug.bis),
                ende.als_cent(),
                format!("herkunft:{herkunft_id}")
            ],
        )?;
        nachweis_bis = Some(auszug.bis);
    }
    // Schritt 10 · C: Ist der Anfangsstand aus einem Abgleich mit der Banking-App zurückgerechnet
    // (und kein Kontoauszug da), zieht er nach, wenn ältere Umsätze dazugekommen sind.
    crate::konten::abgleich::nach_dem_einlesen(h, konto_id)?;

    // R2: Passt der Anfangsstand des Kontos nicht zum Anfangssaldo des Auszugs, nachfragen.
    if saldenprobe == Saldenprobe::Stimmt
        && let Some(anfang) = auszug.anfangssaldo
        && let Some(von) = auszug
            .von
            .or_else(|| auszug.umsaetze.iter().map(|u| u.datum).min())
    {
        anfangsstand::nach_dem_einlesen(
            h,
            konto_id,
            von,
            anfang,
            herkunft.art == HerkunftArt::Auszug,
        )?;
    }

    let mut text = format!(
        "{}, {} schon vorhanden.",
        mehrzahl(neu, "neuer Umsatz", "neue Umsätze"),
        schon
    );
    if gebucht_jetzt > 0 {
        text.push_str(&format!(
            " {} jetzt gebucht.",
            mehrzahl(gebucht_jetzt, "Vormerkung", "Vormerkungen")
        ));
    }
    if entfallen > 0 {
        text.push_str(&format!(
            " {} entfallen.",
            mehrzahl(entfallen, "Vormerkung", "Vormerkungen")
        ));
    }
    if ergaenzt > 0 {
        text.push_str(&format!(
            " {} um fehlende Angaben ergänzt.",
            mehrzahl(ergaenzt, "Umsatz", "Umsätze")
        ));
    }
    match &saldenprobe {
        Saldenprobe::Stimmt => text.push_str(" Saldenprobe stimmt."),
        Saldenprobe::NichtMoeglich => {}
        Saldenprobe::Abweichung {
            erwartet,
            berechnet,
        } => {
            text.push_str(&format!(
                " Saldenprobe stimmt nicht: Bank meldet {}, gerechnet {}.",
                erwartet.anzeigen(),
                berechnet.anzeigen()
            ));
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &format!("saldenprobe:herkunft:{herkunft_id}"),
                    art: "auszug.saldenprobe",
                    titel: &format!("Saldenprobe prüfen: {}", herkunft.bezeichnung),
                    text: &format!(
                        "Laut Bank {}, aus den Umsätzen gerechnet {}. Differenz {}.",
                        erwartet.anzeigen(),
                        berechnet.anzeigen(),
                        (*erwartet - *berechnet).anzeigen()
                    ),
                    wichtig: true,
                    faellig: None,
                    bezug: Some(Bezug {
                        art: "herkunft".into(),
                        id: herkunft_id,
                    }),
                    antworten: vec![],
                },
                false,
            )?;
        }
    }
    // Schritt 10 · C: Ein Kontoauszug ist der stärkere Nachweis. Widerspricht ihm ein Abgleich
    // mit der Banking-App, gilt der Kontoauszug – und das wird gesagt.
    if let Some(bis) = nachweis_bis
        && let Some(satz) = crate::konten::abgleich::widerspruch_zum_auszug(h, konto_id, bis)?
    {
        text.push(' ');
        text.push_str(&satz);
    }
    h.protokollieren(Quelle::Automatik, "einlesen", &text)?;
    punkt.commit()?;
    Ok(Einlesebericht {
        konto_id,
        herkunft_id,
        neu,
        schon_vorhanden: schon,
        saldenprobe,
        nachweis_bis,
        text,
        ergaenzt,
        vormerkungen_gebucht: gebucht_jetzt,
        vormerkungen_entfallen: entfallen,
    })
}

/// Antwort auf eine Aufgabe dieses Moduls (`auszug.anfangsstand`; `auszug.saldenprobe` hat keine).
pub fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    if aufgabe.art == anfangsstand::ART {
        anfangsstand::aufgabe_beantwortet(h, aufgabe, antwort)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buchungen::{self, KontoArt, NeuesKonto, Zugang};
    use time::macros::date;

    fn haushalt_mit_konto() -> (tempfile::TempDir, Haushalt, i64) {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let id = buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name: "Testkonto",
                bank: "Erfundene Bank",
                art: KontoArt::Giro,
                besitzer: "gemeinsam",
                zugang: Zugang::Auszug,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 10 - 31),
                anfangssaldo: Cent::new(100_000),
            },
        )
        .unwrap();
        // Erfundene IBAN mit falscher Prüfziffer (siehe werkzeuge/geheimnis-pruefung.mjs).
        h.conn
            .execute(
                "UPDATE konto SET iban = 'DE00 1234 5678 9012 3456 78' WHERE id = ?1",
                params![id],
            )
            .unwrap();
        (tmp, h, id)
    }

    fn umsatz(tag: Tag, cent: i64, wer: &str) -> AuszugUmsatz {
        AuszugUmsatz {
            datum: tag,
            wertstellung: None,
            betrag: Cent::new(cent),
            gegenpartei: wer.into(),
            verwendungszweck: "Einkauf".into(),
            mandatsreferenz: None,
            glaeubiger_id: None,
            gegen_iban: None,
            vorgemerkt: false,
        }
    }

    fn auszug() -> Auszug {
        Auszug {
            konto: KontoHinweis {
                iban: Some("de00123456789012345678".into()),
                sonstiges: None,
            },
            von: Some(date!(2026 - 11 - 01)),
            bis: date!(2026 - 11 - 30),
            anfangssaldo: Some(Cent::new(100_000)),
            endsaldo: Some(Cent::new(100_000 - 2 * 1_250 - 4_599)),
            waehrung: "EUR".into(),
            umsaetze: vec![
                umsatz(date!(2026 - 11 - 03), -1_250, "Bäckerei Korn"),
                umsatz(date!(2026 - 11 - 03), -1_250, "Bäckerei Korn"),
                umsatz(date!(2026 - 11 - 10), -4_599, "Drogerie Hell"),
            ],
        }
    }

    fn herkunft() -> Herkunftsangabe<'static> {
        Herkunftsangabe {
            art: HerkunftArt::Auszug,
            bezeichnung: "Kontoauszug 11/2026",
            format: "test",
            dokument_id: None,
            datei_hash: None,
        }
    }

    #[test]
    fn abnahmefall_1_derselbe_auszug_zweimal() {
        let (_t, h, konto) = haushalt_mit_konto();
        assert_eq!(konto_finden(&h, &auszug().konto).unwrap(), Some(konto));
        let erst = buchen(&h, konto, &auszug(), &herkunft()).unwrap();
        assert_eq!(
            (erst.neu, erst.schon_vorhanden),
            (3, 0),
            "zwei gleiche Käufe bleiben zwei"
        );
        assert_eq!(erst.saldenprobe, Saldenprobe::Stimmt);
        assert_eq!(erst.nachweis_bis, Some(date!(2026 - 11 - 30)));
        let zweit = buchen(&h, konto, &auszug(), &herkunft()).unwrap();
        assert_eq!((zweit.neu, zweit.schon_vorhanden), (0, 3));
        let stand = crate::rechnen::kontostand(&h, konto, date!(2026 - 11 - 30)).unwrap();
        assert_eq!(stand.betrag.cent, 100_000 - 2 * 1_250 - 4_599);
    }

    #[test]
    fn falsche_saldenprobe_meldet_aufgabe_und_kein_nachweis() {
        let (_t, h, konto) = haushalt_mit_konto();
        let mut a = auszug();
        a.endsaldo = Some(Cent::new(1));
        let b = buchen(&h, konto, &a, &herkunft()).unwrap();
        assert!(matches!(b.saldenprobe, Saldenprobe::Abweichung { .. }));
        assert_eq!(b.nachweis_bis, None);
        // Die Sammelaufgabe „ohne Kategorie“ (AP3) zählt hier nicht mit.
        let offen: Vec<_> = aufgaben::offene(&h)
            .unwrap()
            .into_iter()
            .filter(|a| a.art != "kategorien.ohne_kategorie")
            .collect();
        assert_eq!(offen.len(), 1);
        assert!(offen[0].wichtig);
    }
}
