//! P4 · Energie: Zähler, Tarife, Ablesungen, Hochrechnung bis zur Abrechnung. Siehe docs/PLAN-SCHRITT-2.md.
//!
//! **Hochrechnung** ([`hochrechnen`], die eine Rechenstelle für „voraussichtliche Nachzahlung oder
//! Erstattung“):
//! 1. Verbrauch je Tag aus der ersten und letzten Ablesung (gleichmäßiger Verbrauch).
//! 2. Zählerstand zu Beginn des Abrechnungszeitraums: Ablesung an dem Tag, sonst zwischen zwei
//!    Ablesungen geteilt, sonst mit dem Verbrauch je Tag zurückgerechnet.
//! 3. Zählerstand am Ende: genauso, nach der letzten Ablesung mit dem Verbrauch je Tag weiter.
//! 4. Kosten = Verbrauch × Arbeitspreis + Grundpreis, je Tarif anteilig nach Tagen;
//!    Abschläge = je Monat der Abschlag des Tarifs, der an dem Monatsanfang gilt.
//! 5. Ergebnis = Abschläge − Kosten: positiv = Erstattung, negativ = Nachzahlung.
//!
//! Zählerstände sind ganze Tausendstel der Einheit, Arbeitspreise ganze Hundertstel Cent;
//! gerundet wird erst beim Betrag in Cent (kaufmännisch). Die Annahmen stehen bei der Zahl.
//!
//! **Zählerstand per Foto** (U2, Schritt 5): [`foto`] liest Stände und Zählernummer aus dem Text
//! eines Fotos und prüft die Plausibilität, [`exif`] das Aufnahmedatum, [`zaehlerfoto`] macht daraus
//! eine Ablesung mit dem Foto als Beleg (oder eine Rückfrage), [`foto_ki`] lässt optional die KI
//! einen der gelesenen Stände vorschlagen.

pub mod exif;
pub mod foto;
pub mod foto_ki;
pub mod zaehlerfoto;

pub use zaehlerfoto::{
    ART_FOTO, FotoAnsicht, FotoErgebnis, FotoRueckfrage, foto_ablesen, foto_ablesen_von_pfad,
    foto_ansicht, foto_antworten, foto_eintragen,
};

use crate::aufgaben::{self, Aufgabe, Bezug, NeueAufgabe};
use crate::besitz::ansicht::{Angabe, Pille, Wahl};
use crate::besitz::fristen::monate_spaeter;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use time::Duration;

pub const ART_ABWEICHUNG: &str = "energie.abweichung";

/// Weniger Tage zwischen erster und letzter Ablesung reichen nicht für eine Hochrechnung.
pub const MINDEST_TAGE: i64 = 14;

pub fn art_klartext(art: &str) -> &'static str {
    match art {
        "strom" => "Strom",
        "gas" => "Gas",
        "wasser" => "Wasser",
        _ => "Zähler",
    }
}

fn einheit_standard(art: &str) -> &'static str {
    match art {
        "strom" => "kWh",
        _ => "m³",
    }
}

// ───────────────────────── Zahlen lesen und zeigen ─────────────────────────

/// Liest eine Zahl mit bis zu `stellen` Nachkommastellen („43.920,5“) als ganze Zahl
/// in Einheiten von 10^-stellen.
fn festkomma_lesen(text: &str, stellen: u32) -> Option<i64> {
    let t = text
        .trim()
        .trim_end_matches(|c: char| c.is_alphabetic() || c == '³' || c == '/')
        .trim();
    if t.is_empty() || t.starts_with(['-', '−']) {
        return None;
    }
    let (ganz, nachkomma) = t.split_once(',').unwrap_or((t, ""));
    let ganz: String = ganz.chars().filter(|c| *c != '.' && *c != ' ').collect();
    if ganz.is_empty()
        || !ganz.chars().all(|c| c.is_ascii_digit())
        || !nachkomma.chars().all(|c| c.is_ascii_digit())
        || nachkomma.len() > stellen as usize
    {
        return None;
    }
    let faktor = 10_i64.pow(stellen);
    let mut wert = ganz.parse::<i64>().ok()?.checked_mul(faktor)?;
    if !nachkomma.is_empty() {
        let n: i64 = nachkomma.parse().ok()?;
        wert += n * 10_i64.pow(stellen - nachkomma.len() as u32);
    }
    Some(wert)
}

/// Zeigt eine ganze Zahl in Einheiten von 10^-stellen deutsch, ohne überflüssige Nullen.
fn festkomma_zeigen(wert: i64, stellen: u32, mindestens: u32) -> String {
    let faktor = 10_i64.pow(stellen);
    let ganz = Cent::new((wert.abs() / faktor) * 100).zahl();
    let ganz = ganz.trim_end_matches(",00");
    let mut rest = format!("{:0width$}", wert.abs() % faktor, width = stellen as usize);
    while rest.len() > mindestens as usize && rest.ends_with('0') {
        rest.pop();
    }
    let vorzeichen = if wert < 0 { "−" } else { "" };
    if rest.is_empty() {
        format!("{vorzeichen}{ganz}")
    } else {
        format!("{vorzeichen}{ganz},{rest}")
    }
}

/// „43.920,5“ → 43 920 500 Tausendstel.
pub fn stand_lesen(text: &str) -> Option<i64> {
    festkomma_lesen(text, 3)
}

pub fn menge_zeigen(milli: i64, einheit: &str) -> String {
    format!("{} {einheit}", festkomma_zeigen(milli, 3, 0))
}

/// Arbeitspreis in Cent je Einheit („32,45“) → Hundertstel Cent.
pub fn arbeitspreis_lesen(text: &str) -> Option<i64> {
    festkomma_lesen(text, 2)
}

pub fn arbeitspreis_zeigen(hundertstel: i64, einheit: &str) -> String {
    format!("{} ct/{einheit}", festkomma_zeigen(hundertstel, 2, 2))
}

/// Ganzzahlige Division mit kaufmännischer Rundung.
fn geteilt(zaehler: i128, nenner: i128) -> i64 {
    debug_assert!(nenner > 0);
    let halb = nenner / 2;
    if zaehler >= 0 {
        ((zaehler + halb) / nenner) as i64
    } else {
        -(((-zaehler) + halb) / nenner) as i64
    }
}

// ───────────────────────── Hochrechnung (rein) ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ablesung {
    pub datum: Tag,
    /// Tausendstel der Einheit.
    pub stand: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tarif {
    pub gueltig_ab: Tag,
    /// Hundertstel Cent je Einheit.
    pub arbeitspreis: i64,
    pub grundpreis: Cent,
    pub grundpreis_je_jahr: bool,
    pub abschlag: Cent,
}

impl Tarif {
    fn grundpreis_monat_text(&self) -> String {
        if self.grundpreis_je_jahr {
            format!("{} im Jahr", self.grundpreis.anzeigen())
        } else {
            format!("{} im Monat", self.grundpreis.anzeigen())
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hochrechnung {
    pub kennzahl: Kennzahl,
    /// Verbrauch vom Beginn des Zeitraums bis zur letzten Ablesung (Tausendstel).
    pub verbrauch_bisher: i64,
    /// Voraussichtlicher Verbrauch im ganzen Zeitraum (Tausendstel).
    pub verbrauch_gesamt: i64,
    pub kosten: Cent,
    pub abschlaege: Cent,
    /// Abschläge − Kosten: positiv = Erstattung, negativ = Nachzahlung.
    pub ergebnis: Cent,
    /// Ergebnis im Verhältnis zu den Abschlägen, in ganzen Prozent (ohne Vorzeichen).
    pub abweichung_prozent: Option<i64>,
    pub annahmen: Vec<String>,
}

pub fn schluessel(zaehler_id: i64) -> String {
    format!("energie_ergebnis:{zaehler_id}")
}

/// Zahl der ganzen Monate von `von` bis `bis_exkl` (z. B. 01.01. bis 01.01. des Folgejahres = 12).
fn ganze_monate(von: Tag, bis_exkl: Tag) -> Option<u32> {
    (1..=60).find(|n| monate_spaeter(von, *n) == bis_exkl)
}

fn tarif_am(tarife: &[Tarif], tag: Tag) -> &Tarif {
    tarife
        .iter()
        .rev()
        .find(|t| t.gueltig_ab <= tag)
        .unwrap_or(&tarife[0])
}

fn tage(von: Tag, bis_exkl: Tag) -> i64 {
    (bis_exkl - von).whole_days()
}

/// Hochrechnung für einen Abrechnungszeitraum (`von` bis `bis`, beide einschließlich).
/// Fehler-Text, wenn die Angaben nicht reichen.
pub fn hochrechnen(
    zaehler_id: i64,
    art: &str,
    einheit: &str,
    von: Tag,
    bis: Tag,
    tarife: &[Tarif],
    ablesungen: &[Ablesung],
) -> Result<Hochrechnung, String> {
    if bis < von {
        return Err("Der Abrechnungszeitraum endet vor seinem Beginn.".into());
    }
    if tarife.is_empty() {
        return Err("Noch kein Tarif eingetragen.".into());
    }
    let mut tarife = tarife.to_vec();
    tarife.sort_by_key(|t| t.gueltig_ab);
    let mut a: Vec<Ablesung> = ablesungen
        .iter()
        .copied()
        .filter(|x| x.datum <= bis + Duration::days(1) && x.datum >= von - Duration::days(400))
        .collect();
    a.sort_by_key(|x| x.datum);
    if a.len() < 2 {
        return Err("Für eine Hochrechnung braucht es mindestens zwei Ablesungen.".into());
    }
    let (erste, letzte) = (a[0], a[a.len() - 1]);
    let spanne = tage(erste.datum, letzte.datum);
    if spanne < MINDEST_TAGE {
        return Err(format!(
            "Zwischen erster und letzter Ablesung müssen mindestens {MINDEST_TAGE} Tage liegen."
        ));
    }
    let anstieg = letzte.stand - erste.stand;
    // Zählerstand am Morgen eines Tages: Ablesung, zwischen zwei Ablesungen geteilt oder fortgeschrieben.
    let stand_am = |tag: Tag| -> (i64, &'static str) {
        if let Some(x) = a.iter().find(|x| x.datum == tag) {
            return (x.stand, "abgelesen");
        }
        if let Some(w) = a.windows(2).find(|w| w[0].datum < tag && tag < w[1].datum) {
            let d = tage(w[0].datum, w[1].datum) as i128;
            let s = w[0].stand
                + geteilt(
                    (w[1].stand - w[0].stand) as i128 * tage(w[0].datum, tag) as i128,
                    d,
                );
            return (s, "zwischen zwei Ablesungen geteilt");
        }
        let basis = if tag < erste.datum { erste } else { letzte };
        let s = basis.stand
            + geteilt(
                anstieg as i128 * tage(basis.datum, tag) as i128,
                spanne as i128,
            );
        (s, "mit dem Verbrauch je Tag fortgeschrieben")
    };
    let bis_exkl = bis + Duration::days(1);
    let (start, start_art) = stand_am(von);
    let (ende, _) = stand_am(bis_exkl);
    let letzte_im_zeitraum = a
        .iter()
        .rev()
        .find(|x| x.datum <= bis_exkl)
        .copied()
        .unwrap_or(letzte);
    let gesamt = (ende - start).max(0);
    let bisher = (letzte_im_zeitraum.stand - start).max(0);
    let rest_tage = tage(letzte_im_zeitraum.datum, bis_exkl).max(0);

    // Tarifabschnitte im Zeitraum
    let mut grenzen = vec![von];
    for t in &tarife {
        if t.gueltig_ab > von && t.gueltig_ab < bis_exkl {
            grenzen.push(t.gueltig_ab);
        }
    }
    grenzen.push(bis_exkl);
    let gesamt_tage = tage(von, bis_exkl);
    let mut rechenweg = Vec::new();
    let mut kosten = Cent::NULL;
    let mut verteilt = 0_i64;
    let mehrere = grenzen.len() > 2;
    for (i, w) in grenzen.windows(2).enumerate() {
        let (a_von, a_bis) = (w[0], w[1]);
        let t = tarif_am(&tarife, a_von);
        let abschnitt_tage = tage(a_von, a_bis);
        let menge = if i + 2 == grenzen.len() {
            gesamt - verteilt
        } else {
            geteilt(gesamt as i128 * abschnitt_tage as i128, gesamt_tage as i128)
        };
        verteilt += menge;
        let arbeit = Cent::new(geteilt(menge as i128 * t.arbeitspreis as i128, 100_000));
        let zusatz = if mehrere {
            format!(
                " ({}–{})",
                datum::anzeigen_kurz(a_von),
                datum::anzeigen(a_bis - Duration::days(1))
            )
        } else {
            String::new()
        };
        rechenweg.push(RechenZeile {
            text: format!(
                "Arbeitspreis: {} × {}{zusatz}",
                menge_zeigen(menge, einheit),
                arbeitspreis_zeigen(t.arbeitspreis, einheit)
            ),
            betrag: (-arbeit).into(),
        });
        let (grund, grund_text) = match ganze_monate(a_von, a_bis) {
            Some(n) if t.grundpreis_je_jahr => (
                Cent::new(geteilt(t.grundpreis.als_cent() as i128 * n as i128, 12)),
                format!("{n} Monate von {}", t.grundpreis_monat_text()),
            ),
            Some(n) => (
                Cent::new(t.grundpreis.als_cent() * n as i64),
                format!("{n} × {}", t.grundpreis.anzeigen()),
            ),
            None => {
                let jahr = if t.grundpreis_je_jahr {
                    t.grundpreis.als_cent()
                } else {
                    t.grundpreis.als_cent() * 12
                };
                (
                    Cent::new(geteilt(jahr as i128 * abschnitt_tage as i128, 365)),
                    format!("{abschnitt_tage} Tage von {}", t.grundpreis_monat_text()),
                )
            }
        };
        rechenweg.push(RechenZeile {
            text: format!("Grundpreis: {grund_text}{zusatz}"),
            betrag: (-grund).into(),
        });
        kosten += arbeit + grund;
    }

    // Abschläge: je Monatsanfang im Zeitraum der dann gültige Abschlag.
    let monate = ganze_monate(von, bis_exkl)
        .unwrap_or_else(|| ((gesamt_tage * 12 + 182) / 365).max(1) as u32);
    let mut abschlaege = Cent::NULL;
    let mut gruppen: Vec<(Cent, u32)> = Vec::new();
    for i in 0..monate {
        let tag = monate_spaeter(von, i);
        let b = tarif_am(&tarife, tag).abschlag;
        abschlaege += b;
        match gruppen.last_mut() {
            Some((betrag, n)) if *betrag == b => *n += 1,
            _ => gruppen.push((b, 1)),
        }
    }
    for (betrag, n) in &gruppen {
        rechenweg.push(RechenZeile {
            text: format!("Abschläge: {n} × {}", betrag.anzeigen()),
            betrag: Cent::new(betrag.als_cent() * i64::from(*n)).into(),
        });
    }
    let ergebnis = abschlaege - kosten;
    let titel = if ergebnis.ist_negativ() {
        "Voraussichtliche Nachzahlung"
    } else if ergebnis == Cent::NULL {
        "Voraussichtlich ausgeglichen"
    } else {
        "Voraussichtliche Erstattung"
    };
    let je_tag = festkomma_zeigen(geteilt(anstieg as i128 * 10, spanne as i128 * 1000), 1, 0);
    let mut annahmen = vec![
        format!(
            "Verbrauch bisher: {} vom {} bis zur Ablesung am {}.",
            menge_zeigen(bisher, einheit),
            datum::anzeigen(von),
            datum::anzeigen(letzte_im_zeitraum.datum)
        ),
        format!(
            "Gleichmäßiger Verbrauch wie zwischen {} und {}: etwa {je_tag} {einheit} am Tag{}.",
            datum::anzeigen(erste.datum),
            datum::anzeigen(letzte.datum),
            if rest_tage > 0 {
                format!(
                    " – noch {} bis {}",
                    menge_zeigen((gesamt - bisher).max(0), einheit),
                    datum::anzeigen(bis)
                )
            } else {
                String::new()
            }
        ),
    ];
    if start_art != "abgelesen" {
        annahmen.push(format!(
            "Zählerstand am {}: {} ({start_art}).",
            datum::anzeigen(von),
            menge_zeigen(start, einheit)
        ));
    }
    if art == "gas" || art == "strom" {
        annahmen.push(
            "Jahreszeiten sind nicht berücksichtigt; im Winter liegt der Verbrauch meist höher."
                .into(),
        );
    }
    annahmen.push("Abschläge laut Tarif, nicht aus den Buchungen.".into());
    if tarife[0].gueltig_ab > von {
        annahmen.push(format!(
            "Der erste Tarif gilt erst ab {}; davor wurde er ebenfalls angenommen.",
            datum::anzeigen(tarife[0].gueltig_ab)
        ));
    }
    let abweichung_prozent = (abschlaege.als_cent() > 0).then(|| {
        geteilt(
            ergebnis.betrag().als_cent() as i128 * 100,
            abschlaege.als_cent() as i128,
        )
    });
    Ok(Hochrechnung {
        kennzahl: Kennzahl {
            schluessel: schluessel(zaehler_id),
            titel: titel.into(),
            // Schritt 10 · B2b: eine Hochrechnung ist eine Schätzung – „etwa 180 €“. Der Rechenweg
            // darunter bleibt centgenau.
            betrag: crate::geld::BetragAnzeige::etwa(ergebnis),
            rechenweg,
            untertitel: Some(if rest_tage > 0 {
                format!("vorläufig, hochgerechnet bis {}", datum::anzeigen(bis))
            } else {
                format!("Zeitraum bis {} abgelesen", datum::anzeigen(bis))
            }),
        },
        verbrauch_bisher: bisher,
        verbrauch_gesamt: gesamt,
        kosten,
        abschlaege,
        ergebnis,
        abweichung_prozent,
        annahmen,
    })
}

// ───────────────────────── Speichern ─────────────────────────

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZaehlerEingabe {
    pub id: Option<i64>,
    /// `strom`, `gas` oder `wasser`.
    pub art: String,
    pub name: String,
    pub nummer: String,
    /// Leer = üblich für die Art (kWh, m³).
    pub einheit: String,
    pub anbieter: String,
    pub abrechnung_von: String,
    pub abrechnung_bis: String,
}

fn tag_pflicht(text: &str, was: &str) -> Ergebnis<Tag> {
    datum::lesen(text).ok_or_else(|| {
        Fehler::Ungueltig(format!("Bitte {was} als Datum angeben, z. B. 01.01.2026."))
    })
}

pub fn zaehler_speichern(h: &Haushalt, e: &ZaehlerEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    if !["strom", "gas", "wasser"].contains(&e.art.as_str()) {
        return Err(Fehler::Ungueltig(
            "Bitte Strom, Gas oder Wasser wählen.".into(),
        ));
    }
    let name = if e.name.trim().is_empty() {
        art_klartext(&e.art).to_string()
    } else {
        e.name.trim().to_string()
    };
    let von = tag_pflicht(&e.abrechnung_von, "den Beginn der Abrechnung")?;
    let bis = tag_pflicht(&e.abrechnung_bis, "das Ende der Abrechnung")?;
    if bis <= von {
        return Err(Fehler::Ungueltig(
            "Das Ende der Abrechnung muss nach dem Beginn liegen.".into(),
        ));
    }
    let einheit = if e.einheit.trim().is_empty() {
        einheit_standard(&e.art).to_string()
    } else {
        e.einheit.trim().to_string()
    };
    match e.id {
        Some(id) => {
            h.conn.execute(
                "UPDATE zaehler SET art = ?2, name = ?3, nummer = ?4, einheit = ?5, anbieter = ?6,
                     abrechnung_von = ?7, abrechnung_bis = ?8 WHERE id = ?1",
                params![
                    id,
                    e.art,
                    name,
                    e.nummer.trim(),
                    einheit,
                    e.anbieter.trim(),
                    datum::iso(von),
                    datum::iso(bis)
                ],
            )?;
            h.protokollieren(
                Quelle::Hand,
                "energie",
                &format!("Zähler „{name}“ geändert"),
            )?;
            Ok(id)
        }
        None => {
            h.conn.execute(
                "INSERT INTO zaehler(art, name, nummer, einheit, anbieter, abrechnung_von, abrechnung_bis)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    e.art,
                    name,
                    e.nummer.trim(),
                    einheit,
                    e.anbieter.trim(),
                    datum::iso(von),
                    datum::iso(bis)
                ],
            )?;
            let id = h.conn.last_insert_rowid();
            h.protokollieren(
                Quelle::Hand,
                "energie",
                &format!("Zähler „{name}“ angelegt"),
            )?;
            Ok(id)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TarifEingabe {
    pub zaehler_id: i64,
    pub gueltig_ab: String,
    /// Cent je Einheit, z. B. „32,45“.
    pub arbeitspreis: String,
    /// Euro, z. B. „13,50“.
    pub grundpreis: String,
    /// `monat` oder `jahr`.
    pub grundpreis_je: String,
    /// Monatlicher Abschlag in Euro.
    pub abschlag: String,
}

fn euro(text: &str, was: &str) -> Ergebnis<Cent> {
    if text.trim().is_empty() {
        return Ok(Cent::NULL);
    }
    let c: Cent = text.parse().map_err(|_| {
        Fehler::Ungueltig(format!(
            "{was}: „{}“ ist kein Betrag, z. B. 13,50.",
            text.trim()
        ))
    })?;
    if c.ist_negativ() {
        return Err(Fehler::Ungueltig(format!("{was} kann nicht negativ sein.")));
    }
    Ok(c)
}

/// Legt einen Tarif an; gibt es schon einen mit demselben „gültig ab“, wird er ersetzt.
pub fn tarif_speichern(h: &Haushalt, e: &TarifEingabe) -> Ergebnis<()> {
    h.schreibbar()?;
    let ab = tag_pflicht(&e.gueltig_ab, "„gültig ab“")?;
    let arbeitspreis = arbeitspreis_lesen(&e.arbeitspreis).ok_or_else(|| {
        Fehler::Ungueltig("Arbeitspreis bitte in Cent je Einheit, z. B. 32,45.".into())
    })?;
    let grund = euro(&e.grundpreis, "Grundpreis")?;
    let abschlag = euro(&e.abschlag, "Abschlag")?;
    let je = if e.grundpreis_je == "jahr" {
        "jahr"
    } else {
        "monat"
    };
    let name: String = h
        .conn
        .query_row(
            "SELECT name FROM zaehler WHERE id = ?1",
            params![e.zaehler_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diesen Zähler gibt es nicht mehr.".into()))?;
    h.conn.execute(
        "INSERT INTO zaehler_tarif(zaehler_id, gueltig_ab, arbeitspreis_hundertstel, grundpreis_cent, grundpreis_je, abschlag_cent)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(zaehler_id, gueltig_ab) DO UPDATE SET arbeitspreis_hundertstel = excluded.arbeitspreis_hundertstel,
             grundpreis_cent = excluded.grundpreis_cent, grundpreis_je = excluded.grundpreis_je,
             abschlag_cent = excluded.abschlag_cent",
        params![
            e.zaehler_id,
            datum::iso(ab),
            arbeitspreis,
            grund.als_cent(),
            je,
            abschlag.als_cent()
        ],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "energie",
        &format!("Tarif für „{name}“ ab {} eingetragen", datum::anzeigen(ab)),
    )
}

/// Ablesung von Hand. Der Stand darf nicht kleiner sein als eine frühere Ablesung
/// (und nicht größer als eine spätere). Gleicher Tag = Ablesung wird ersetzt.
pub fn ablesung_erfassen(h: &Haushalt, zaehler_id: i64, tag: &str, stand: &str) -> Ergebnis<i64> {
    h.schreibbar()?;
    let tag = tag_pflicht(tag, "den Tag der Ablesung")?;
    let wert = stand_lesen(stand).ok_or_else(|| {
        Fehler::Ungueltig("Den Zählerstand bitte als Zahl angeben, z. B. 43.920,5.".into())
    })?;
    ablesung_speichern(h, zaehler_id, tag, wert, Quelle::Hand)
}

/// Speichert eine Ablesung (Tausendstel) nach denselben Regeln wie [`ablesung_erfassen`].
pub(crate) fn ablesung_speichern(
    h: &Haushalt,
    zaehler_id: i64,
    tag: Tag,
    wert: i64,
    quelle: Quelle,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    let einheit: String = h
        .conn
        .query_row(
            "SELECT einheit FROM zaehler WHERE id = ?1",
            params![zaehler_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diesen Zähler gibt es nicht mehr.".into()))?;
    let vorher: Option<(String, i64)> = h
        .conn
        .query_row(
            "SELECT datum, stand FROM zaehler_ablesung WHERE zaehler_id = ?1 AND datum < ?2 ORDER BY datum DESC LIMIT 1",
            params![zaehler_id, datum::iso(tag)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((d, s)) = vorher
        && wert < s
    {
        return Err(Fehler::Ungueltig(format!(
            "Der Stand ist kleiner als am {} ({}). Wurde der Zähler getauscht? Dann bitte einen neuen Zähler anlegen.",
            datum::lesen(&d).map(datum::anzeigen).unwrap_or(d),
            menge_zeigen(s, &einheit)
        )));
    }
    let nachher: Option<(String, i64)> = h
        .conn
        .query_row(
            "SELECT datum, stand FROM zaehler_ablesung WHERE zaehler_id = ?1 AND datum > ?2 ORDER BY datum LIMIT 1",
            params![zaehler_id, datum::iso(tag)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((d, s)) = nachher
        && wert > s
    {
        return Err(Fehler::Ungueltig(format!(
            "Der Stand ist größer als bei der späteren Ablesung am {} ({}).",
            datum::lesen(&d).map(datum::anzeigen).unwrap_or(d),
            menge_zeigen(s, &einheit)
        )));
    }
    h.conn.execute(
        "INSERT INTO zaehler_ablesung(zaehler_id, datum, stand) VALUES (?1, ?2, ?3)
         ON CONFLICT(zaehler_id, datum) DO UPDATE SET stand = excluded.stand",
        params![zaehler_id, datum::iso(tag), wert],
    )?;
    let id: i64 = h.conn.query_row(
        "SELECT id FROM zaehler_ablesung WHERE zaehler_id = ?1 AND datum = ?2",
        params![zaehler_id, datum::iso(tag)],
        |r| r.get(0),
    )?;
    h.protokollieren(
        quelle,
        "energie",
        &format!(
            "Ablesung {} am {}",
            menge_zeigen(wert, &einheit),
            datum::anzeigen(tag)
        ),
    )?;
    Ok(id)
}

pub fn ablesung_entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    // Erst das Foto lösen (es verweist auf die Ablesung), dann die Ablesung entfernen.
    zaehlerfoto::ablesung_entfernt(h, id)?;
    let n = h
        .conn
        .execute("DELETE FROM zaehler_ablesung WHERE id = ?1", params![id])?;
    if n == 0 {
        return Err(Fehler::Ungueltig(
            "Diese Ablesung gibt es nicht mehr.".into(),
        ));
    }
    h.protokollieren(Quelle::Hand, "energie", "Ablesung entfernt")?;
    schritt.commit()
}

// ───────────────────────── Laden ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zaehler {
    pub id: i64,
    pub art: String,
    pub name: String,
    pub nummer: String,
    pub einheit: String,
    pub anbieter: String,
    pub von: Tag,
    pub bis: Tag,
}

pub fn zaehler_liste(h: &Haushalt) -> Ergebnis<Vec<Zaehler>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, art, name, nummer, einheit, anbieter, abrechnung_von, abrechnung_bis
         FROM zaehler WHERE aktiv = 1 ORDER BY id",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })?
        .filter_map(Result::ok)
        .filter_map(|(id, art, name, nummer, einheit, anbieter, von, bis)| {
            Some(Zaehler {
                id,
                art,
                name,
                nummer,
                einheit,
                anbieter,
                von: datum::lesen(&von)?,
                bis: datum::lesen(&bis)?,
            })
        })
        .collect();
    Ok(liste)
}

pub fn tarife(h: &Haushalt, zaehler_id: i64) -> Ergebnis<Vec<Tarif>> {
    let mut stmt = h.conn.prepare(
        "SELECT gueltig_ab, arbeitspreis_hundertstel, grundpreis_cent, grundpreis_je, abschlag_cent
         FROM zaehler_tarif WHERE zaehler_id = ?1 ORDER BY gueltig_ab",
    )?;
    let liste = stmt
        .query_map(params![zaehler_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?
        .filter_map(Result::ok)
        .filter_map(|(ab, ap, gp, je, ab_cent)| {
            Some(Tarif {
                gueltig_ab: datum::lesen(&ab)?,
                arbeitspreis: ap,
                grundpreis: Cent::new(gp),
                grundpreis_je_jahr: je == "jahr",
                abschlag: Cent::new(ab_cent),
            })
        })
        .collect();
    Ok(liste)
}

pub fn ablesungen(h: &Haushalt, zaehler_id: i64) -> Ergebnis<Vec<(i64, Ablesung)>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, datum, stand FROM zaehler_ablesung WHERE zaehler_id = ?1 ORDER BY datum",
    )?;
    let liste = stmt
        .query_map(params![zaehler_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .filter_map(Result::ok)
        .filter_map(|(id, d, s)| {
            Some((
                id,
                Ablesung {
                    datum: datum::lesen(&d)?,
                    stand: s,
                },
            ))
        })
        .collect();
    Ok(liste)
}

/// Die Hochrechnung eines Zählers aus den gespeicherten Angaben.
pub fn hochrechnung(h: &Haushalt, z: &Zaehler) -> Ergebnis<Result<Hochrechnung, String>> {
    let a: Vec<Ablesung> = ablesungen(h, z.id)?.into_iter().map(|(_, a)| a).collect();
    Ok(hochrechnen(
        z.id,
        &z.art,
        &z.einheit,
        z.von,
        z.bis,
        &tarife(h, z.id)?,
        &a,
    ))
}

// ───────────────────────── Aufgaben ─────────────────────────

/// Ist die Abweichung deutlich? Beide Grenzen müssen erreicht sein (Prozent der Abschläge und Betrag).
pub fn deutlich(h: &Haushalt, r: &Hochrechnung) -> Ergebnis<bool> {
    let prozent = crate::besitz::zahl_einstellung(h, "energie.abweichung_prozent")?;
    let cent = crate::besitz::zahl_einstellung(h, "energie.abweichung_cent")?;
    Ok(
        r.abweichung_prozent.is_some_and(|p| p >= prozent)
            && r.ergebnis.betrag().als_cent() >= cent,
    )
}

/// Meldet eine deutliche Abweichung in „Zu erledigen“ und erledigt überholte Hinweise von selbst.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let schritt = h.schritt()?;
    let mut aktuell = HashSet::new();
    for z in zaehler_liste(h)? {
        if heute > z.bis {
            continue; // Zeitraum vorbei: jetzt zählt die echte Abrechnung
        }
        let Ok(r) = hochrechnung(h, &z)? else {
            continue;
        };
        if !deutlich(h, &r)? {
            continue;
        }
        let s = format!("energie:abweichung:{}:{}", z.id, datum::iso(z.bis));
        let nachzahlung = r.ergebnis.ist_negativ();
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &s,
                art: ART_ABWEICHUNG,
                titel: &format!(
                    "{}: voraussichtlich {} {}",
                    z.name,
                    r.ergebnis.betrag().anzeigen_etwa(),
                    if nachzahlung {
                        "Nachzahlung"
                    } else {
                        "Erstattung"
                    }
                ),
                text: &format!(
                    "Hochgerechnet bis {} ({} % der Abschläge). {} Das Programm ändert nichts; den Abschlag passt nur der Anbieter an.",
                    datum::anzeigen(z.bis),
                    r.abweichung_prozent.unwrap_or(0),
                    if nachzahlung {
                        "Abschlag erhöhen oder Geld zurücklegen?"
                    } else {
                        "Abschlag senken?"
                    }
                ),
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "zaehler".into(),
                    id: z.id,
                }),
                antworten: vec![],
            },
            false,
        )?;
        aktuell.insert(s);
    }
    for a in aufgaben::offene(h)? {
        if a.art == ART_ABWEICHUNG && !aktuell.contains(&a.schluessel) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    schritt.commit()
}

pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    if aufgabe.art == ART_FOTO {
        return zaehlerfoto::aufgabe_beantwortet(h, aufgabe, antwort);
    }
    Ok(())
}

// ───────────────────────── Ansicht ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AblesungZeile {
    pub id: i64,
    pub datum: String,
    pub stand: String,
    /// „+ 670 kWh in 91 Tagen“
    pub verbrauch: String,
    /// Foto als Beleg der Ablesung (Kennung des Dokuments), falls es eins gibt.
    pub foto: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ZaehlerKarte {
    pub id: i64,
    pub titel: String,
    pub unter: String,
    pub einheit: String,
    pub tarif: String,
    pub zeitraum: String,
    pub hochrechnung: Option<Kennzahl>,
    /// Warum es (noch) keine Hochrechnung gibt.
    pub hinweis: Option<String>,
    pub annahmen: Vec<String>,
    pub verbrauch: Vec<Angabe>,
    /// „deutliche Abweichung“ (Achtung) oder „im Rahmen“.
    pub bewertung: Option<Pille>,
    pub ablesungen: Vec<AblesungZeile>,
    pub eingabe: ZaehlerEingabe,
    pub tarif_eingabe: TarifEingabe,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EnergieAnsicht {
    pub nur_lesen: bool,
    pub zaehler: Vec<ZaehlerKarte>,
    pub arten: Vec<Wahl>,
    pub leer: String,
    /// Erklärung der Grenze für Hinweise.
    pub grenze: String,
}

pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<EnergieAnsicht> {
    let prozent = crate::besitz::zahl_einstellung(h, "energie.abweichung_prozent")?;
    let cent = crate::besitz::zahl_einstellung(h, "energie.abweichung_cent")?;
    let mut karten = Vec::new();
    for z in zaehler_liste(h)? {
        let tarife = tarife(h, z.id)?;
        let ablesungen = ablesungen(h, z.id)?;
        let tarif = tarife
            .iter()
            .rev()
            .find(|t| t.gueltig_ab <= heute)
            .or(tarife.first());
        let tarif_text = match tarif {
            Some(t) => format!(
                "{} · Grundpreis {} · Abschlag {} im Monat · gültig ab {}",
                arbeitspreis_zeigen(t.arbeitspreis, &z.einheit),
                t.grundpreis_monat_text(),
                t.abschlag.anzeigen(),
                datum::anzeigen(t.gueltig_ab)
            ),
            None => "Noch kein Tarif eingetragen.".into(),
        };
        let mut karte = ZaehlerKarte {
            id: z.id,
            titel: z.name.clone(),
            unter: [
                art_klartext(&z.art).to_string(),
                if z.nummer.is_empty() {
                    String::new()
                } else {
                    format!("Zähler {}", z.nummer)
                },
                z.anbieter.clone(),
            ]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
            einheit: z.einheit.clone(),
            tarif: tarif_text,
            zeitraum: format!(
                "Abrechnung {}–{}{}",
                datum::anzeigen(z.von),
                datum::anzeigen(z.bis),
                if heute > z.bis {
                    " · vorbei, bitte den neuen Zeitraum eintragen"
                } else {
                    ""
                }
            ),
            hochrechnung: None,
            hinweis: None,
            annahmen: vec![],
            verbrauch: vec![],
            bewertung: None,
            ablesungen: {
                let mut zeilen = Vec::new();
                let mut vorher: Option<Ablesung> = None;
                for (id, a) in &ablesungen {
                    zeilen.push(AblesungZeile {
                        id: *id,
                        datum: datum::anzeigen(a.datum),
                        stand: menge_zeigen(a.stand, &z.einheit),
                        verbrauch: match vorher {
                            Some(v) => format!(
                                "+ {} in {} Tagen",
                                menge_zeigen(a.stand - v.stand, &z.einheit),
                                tage(v.datum, a.datum)
                            ),
                            None => "erste Ablesung".into(),
                        },
                        foto: zaehlerfoto::foto_zur_ablesung(h, *id)?,
                    });
                    vorher = Some(*a);
                }
                zeilen.reverse();
                zeilen
            },
            eingabe: ZaehlerEingabe {
                id: Some(z.id),
                art: z.art.clone(),
                name: z.name.clone(),
                nummer: z.nummer.clone(),
                einheit: z.einheit.clone(),
                anbieter: z.anbieter.clone(),
                abrechnung_von: datum::anzeigen(z.von),
                abrechnung_bis: datum::anzeigen(z.bis),
            },
            tarif_eingabe: match tarif {
                Some(t) => TarifEingabe {
                    zaehler_id: z.id,
                    gueltig_ab: datum::anzeigen(t.gueltig_ab),
                    arbeitspreis: festkomma_zeigen(t.arbeitspreis, 2, 2),
                    grundpreis: t.grundpreis.zahl(),
                    grundpreis_je: if t.grundpreis_je_jahr {
                        "jahr"
                    } else {
                        "monat"
                    }
                    .into(),
                    abschlag: t.abschlag.zahl(),
                },
                None => TarifEingabe {
                    zaehler_id: z.id,
                    gueltig_ab: datum::anzeigen(z.von),
                    grundpreis_je: "monat".into(),
                    ..TarifEingabe::default()
                },
            },
        };
        match hochrechnung(h, &z)? {
            Ok(r) => {
                karte.verbrauch = vec![
                    Angabe {
                        name: "Bisher".into(),
                        wert: menge_zeigen(r.verbrauch_bisher, &z.einheit),
                    },
                    Angabe {
                        name: "Voraussichtlich".into(),
                        wert: format!(
                            "{} im Zeitraum",
                            menge_zeigen(r.verbrauch_gesamt, &z.einheit)
                        ),
                    },
                    Angabe {
                        name: "Kosten".into(),
                        wert: format!(
                            "{} · Abschläge {}",
                            r.kosten.anzeigen_etwa(),
                            r.abschlaege.anzeigen()
                        ),
                    },
                ];
                karte.bewertung = Some(if deutlich(h, &r)? {
                    Pille {
                        text: format!(
                            "deutliche Abweichung ({} %)",
                            r.abweichung_prozent.unwrap_or(0)
                        ),
                        ton: "achtung",
                    }
                } else {
                    Pille {
                        text: match r.abweichung_prozent {
                            Some(p) => format!("im Rahmen ({p} %)"),
                            None => "im Rahmen".into(),
                        },
                        ton: "gut",
                    }
                });
                karte.annahmen = r.annahmen;
                karte.hochrechnung = Some(r.kennzahl);
            }
            Err(grund) => karte.hinweis = Some(grund),
        }
        karten.push(karte);
    }
    Ok(EnergieAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        zaehler: karten,
        arten: vec![
            Wahl {
                wert: "strom".into(),
                text: "Strom".into(),
            },
            Wahl {
                wert: "gas".into(),
                text: "Gas".into(),
            },
            Wahl {
                wert: "wasser".into(),
                text: "Wasser".into(),
            },
        ],
        leer: "Noch kein Zähler. Mit Tarif und zwei Ablesungen rechnet das Programm hoch, was bei der Abrechnung voraussichtlich herauskommt.".into(),
        grenze: format!(
            "Ein Hinweis in „Zu erledigen“ erscheint erst ab {prozent} % der Abschläge und mindestens {}.",
            Cent::new(cent).anzeigen()
        ),
    })
}

/// U2 (Schritt 5): Ein Dokument wurde im Eingang als „Foto eines Zählerstands“ abgelegt. Rückgabe: ein
/// Satz für die Oberfläche, wenn daraus etwas entstanden ist. Mehrfach aufrufbar ohne Doppeltes.
/// Ablauf siehe [`zaehlerfoto`].
pub fn dokument_abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Option<String>> {
    zaehlerfoto::dokument_abgelegt(h, dokument_id, art)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn tarif(ab: Tag, ct: i64, grund: i64, abschlag: i64) -> Tarif {
        Tarif {
            gueltig_ab: ab,
            arbeitspreis: ct,
            grundpreis: Cent::new(grund),
            grundpreis_je_jahr: false,
            abschlag: Cent::new(abschlag),
        }
    }

    #[test]
    fn zahlen_lesen_und_zeigen() {
        assert_eq!(stand_lesen("43.920,5"), Some(43_920_500));
        assert_eq!(stand_lesen("12,345 m³"), Some(12_345));
        assert_eq!(stand_lesen("12,3456"), None);
        assert_eq!(stand_lesen("-1"), None);
        assert_eq!(menge_zeigen(43_920_500, "kWh"), "43.920,5 kWh");
        assert_eq!(menge_zeigen(2_944_000, "kWh"), "2.944 kWh");
        assert_eq!(arbeitspreis_lesen("32,45"), Some(3245));
        assert_eq!(arbeitspreis_lesen("32"), Some(3200));
        assert_eq!(arbeitspreis_zeigen(3200, "kWh"), "32,00 ct/kWh");
        assert_eq!(geteilt(5, 2), 3);
        assert_eq!(geteilt(-5, 2), -3);
    }

    /// Ganzes Jahr, Ablesungen zu Beginn und am 28.11.: gleichmäßig hochgerechnet.
    #[test]
    fn hochrechnung_ein_jahr_ein_tarif() {
        let a = [
            Ablesung {
                datum: date!(2026 - 01 - 01),
                stand: 41_250_000,
            },
            Ablesung {
                datum: date!(2026 - 07 - 01),
                stand: 42_700_000,
            },
            Ablesung {
                datum: date!(2026 - 11 - 28),
                stand: 43_920_000,
            },
        ];
        let r = hochrechnen(
            1,
            "strom",
            "kWh",
            date!(2026 - 01 - 01),
            date!(2026 - 12 - 31),
            &[tarif(date!(2026 - 01 - 01), 3200, 1350, 9600)],
            &a,
        )
        .unwrap();
        // 2.670 kWh in 331 Tagen; bis 01.01.2027 noch 34 Tage → 2.670 × 365 / 331 = 2.944,26 kWh
        assert_eq!(r.verbrauch_bisher, 2_670_000);
        assert_eq!(r.verbrauch_gesamt, 2_944_260);
        // 2.944,26 × 0,32 = 942,16 €; Grundpreis 12 × 13,50 = 162,00 €
        assert_eq!(r.kosten, Cent::new(94_216 + 16_200));
        assert_eq!(r.abschlaege, Cent::new(115_200));
        assert_eq!(r.ergebnis, Cent::new(115_200 - 110_416));
        assert_eq!(r.kennzahl.titel, "Voraussichtliche Erstattung");
        assert_eq!(r.kennzahl.betrag.text, "etwa 48 €");
        assert_eq!(r.kennzahl.betrag.cent, 4_784, "der genaue Wert bleibt");
        assert_eq!(r.abweichung_prozent, Some(4));
        let summe: i64 = r.kennzahl.rechenweg.iter().map(|z| z.betrag.cent).sum();
        assert_eq!(summe, r.ergebnis.als_cent());
        assert_eq!(
            r.kennzahl.rechenweg[0].text,
            "Arbeitspreis: 2.944,26 kWh × 32,00 ct/kWh"
        );
        assert_eq!(r.kennzahl.rechenweg[1].text, "Grundpreis: 12 × 13,50 €");
        assert_eq!(r.kennzahl.rechenweg[2].text, "Abschläge: 12 × 96,00 €");
        assert!(
            r.kennzahl
                .untertitel
                .as_deref()
                .unwrap()
                .starts_with("vorläufig")
        );
    }

    /// Preiserhöhung zum 01.07., Startstand zwischen zwei Ablesungen, Schaltjahr.
    #[test]
    fn hochrechnung_tarifwechsel_und_geteilter_startstand() {
        let a = [
            Ablesung {
                datum: date!(2027 - 12 - 01),
                stand: 10_000_000,
            },
            Ablesung {
                datum: date!(2028 - 02 - 01),
                stand: 10_620_000,
            },
            Ablesung {
                datum: date!(2028 - 06 - 01),
                stand: 11_830_000,
            },
        ];
        let r = hochrechnen(
            2,
            "gas",
            "m³",
            date!(2028 - 01 - 01),
            date!(2028 - 12 - 31),
            &[
                tarif(date!(2027 - 01 - 01), 1000, 1000, 10_000),
                tarif(date!(2028 - 07 - 01), 1200, 1000, 12_000),
            ],
            &a,
        )
        .unwrap();
        // Start 01.01.2028: zwischen 01.12. (10.000) und 01.02. (10.620): 31 von 62 Tagen → 10.310
        assert!(
            r.annahmen.iter().any(|a| a.contains("10.310 m³")),
            "{:?}",
            r.annahmen
        );
        // Verbrauch je Tag: 1.830 m³ in 183 Tagen = 10 m³; Ende 01.01.2029 = 11.830 + 214 × 10
        assert_eq!(r.verbrauch_gesamt, 13_970_000 - 10_310_000);
        // 366 Tage: 182 zum alten, 184 zum neuen Preis
        assert_eq!(r.kennzahl.rechenweg.len(), 6);
        assert!(r.kennzahl.rechenweg[0].text.contains("(01.01.–30.06.2028)"));
        assert_eq!(r.abschlaege, Cent::new(6 * 10_000 + 6 * 12_000));
        let summe: i64 = r.kennzahl.rechenweg.iter().map(|z| z.betrag.cent).sum();
        assert_eq!(summe, r.ergebnis.als_cent());
    }

    #[test]
    fn zu_wenig_ablesungen() {
        let t = [tarif(date!(2026 - 01 - 01), 3200, 0, 0)];
        let eine = [Ablesung {
            datum: date!(2026 - 03 - 01),
            stand: 1,
        }];
        assert!(
            hochrechnen(
                1,
                "strom",
                "kWh",
                date!(2026 - 01 - 01),
                date!(2026 - 12 - 31),
                &t,
                &eine
            )
            .unwrap_err()
            .contains("zwei Ablesungen")
        );
        let nah = [
            Ablesung {
                datum: date!(2026 - 03 - 01),
                stand: 1,
            },
            Ablesung {
                datum: date!(2026 - 03 - 05),
                stand: 2,
            },
        ];
        assert!(
            hochrechnen(
                1,
                "strom",
                "kWh",
                date!(2026 - 01 - 01),
                date!(2026 - 12 - 31),
                &t,
                &nah
            )
            .unwrap_err()
            .contains("14 Tage")
        );
        assert!(
            hochrechnen(
                1,
                "strom",
                "kWh",
                date!(2026 - 01 - 01),
                date!(2026 - 12 - 31),
                &[],
                &nah
            )
            .unwrap_err()
            .contains("Tarif")
        );
    }
}
