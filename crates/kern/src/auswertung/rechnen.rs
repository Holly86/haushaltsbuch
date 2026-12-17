//! Rechenstelle der Auswertungen: Abfrage → Spalten, Reihen, Werte mit Rechenweg.
//!
//! Die Buchungen kommen aus `kategorien::summen::auswaehlen` (dieselbe Auswahl wie Geld ›
//! Buchungen), Kontostände aus `rechnen::kontostand`/`auf_allen_konten`. Ein Wert, den Buchungen
//! auch zeigt (Ausgaben/Einnahmen eines Zeitraums, mit Konto-, Kategorie-, Personen- oder
//! Textfilter), trägt denselben Kennzahl-Namen – und hat denselben Text.

use super::abfrage::{
    self, Abfrage, Darstellung, Geprueft, Gruppe, KategorieWahl, Kennzahl, Spanne,
};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::kategorien::liste::Auswahlpunkt;
use crate::kategorien::summen::{self, Filter, KategorieFilter, PersonFilter};
use crate::kategorien::{self, BARGELD, Kategorie, normal};
use crate::plan::kalender::Monat;
use crate::rechnen::{self as rechenstelle, Kennzahl as KennzahlAnzeige, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use time::Duration;

/// So viele Segmente (Kategorien, Gegenparteien …) stehen einzeln da, je mit eigener Farbe;
/// der Rest heißt „Übrige“. Sieben Farben der Palette, keine wird wiederholt.
pub const SEGMENTE_HOECHSTENS: usize = 7;
/// So viele Kategorien bekommen als Reihe (gestapelt, Linie) eine eigene Farbe.
pub const REIHEN_HOECHSTENS: usize = 7;
/// So viele Zeilen zeigt der Rechenweg eines Werts einzeln.
const RECHENWEG_ZEILEN: usize = 6;
/// Farbe für „Übrige“ und „ohne Kategorie“ (grau).
pub const FARBE_REST: u8 = 8;

/// Ein Wert im Diagramm.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Wert {
    /// Betrag mit Namen, Titel und Rechenweg; `data-kennzahl` ist `kennzahl.schluessel`.
    pub kennzahl: KennzahlAnzeige,
    /// Was das Diagramm aufträgt (Ausgaben als Größe über null, Überschuss mit Vorzeichen).
    pub hoehe: i64,
    /// Anteil an der Summe, z. B. „23 %“ (nur bei Aufteilungen ohne Zeit).
    pub anteil: Option<String>,
    pub anzahl: usize,
    /// „12 Buchungen“; leer beim Kontostand.
    pub anzahl_text: String,
    pub vorlaeufig: bool,
}

/// Unterzeile einer Spalte (Kategorie → Unterkategorien), zum Aufklappen.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UnterZeile {
    pub schluessel: String,
    pub text: String,
    pub wert: Wert,
}

/// Eine Spalte (Zeitabschnitt) oder ein Segment (Kategorie, Konto …).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Spalte {
    pub schluessel: String,
    pub text: String,
    /// Kurz für die Achse: „Nov.“, „KW 48“.
    pub kurz: String,
    /// Farbe (0–6 Palette, 8 grau) für Ring und Balken ohne Reihen.
    pub farbe: u8,
    pub unter: Vec<UnterZeile>,
    /// Schritt 10 · B2a: Der Zeitabschnitt läuft noch (heute liegt darin, sein Ende danach) – das
    /// Diagramm zeichnet ihn schraffiert.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub laeuft: bool,
}

/// Eine Reihe (Einnahmen, Ausgaben, eine Kategorie im Verlauf …).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Reihe {
    pub schluessel: String,
    pub name: String,
    pub farbe: u8,
    /// „einnahme“, „ausgabe“ oder „neutral“ – nur für die Farbe.
    pub art: String,
    /// Je Spalte ein Wert; `None` = keine Zahl (z. B. Konto gab es noch nicht).
    pub werte: Vec<Option<Wert>>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Strich {
    pub cent: i64,
    pub text: String,
}

/// Achse: kleinster und größter Wert und beschriftete Striche (Texte aus dem Kern).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Skala {
    pub min: i64,
    pub max: i64,
    pub striche: Vec<Strich>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Hinweis {
    pub text: String,
    /// „achtung“ (vorläufig) oder „info“.
    pub ton: String,
    /// Sprung-Knopf zum nächsten Schritt (z. B. „Zuordnen →“).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sprung: Option<HinweisSprung>,
    /// Schritt 10 · A: Schlüssel aus `hinweise::VERZEICHNIS`. Mit Schlüssel ist es ein Hinweis, den
    /// „Verstanden“ dauerhaft ausblendet; ohne Schlüssel bleibt er stehen (Achtung, nächster Schritt).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kennung: Option<String>,
}

/// Schritt 10 · A: Schlüssel, die dieses Modul an seine Hinweise schreibt.
pub const HINWEIS_SCHLUESSEL: [&str; 4] = [
    "auswertung.zeitraum_laeuft",
    "auswertung.noch_nicht_belegt",
    "auswertung.beginn",
    "auswertung.hinweis",
];

/// Sprung nach Geld › Buchungen mit Filter (Monat und Kategorie).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct HinweisSprung {
    /// Knopftext, z. B. „Zuordnen →“.
    pub text: String,
    /// Monat der Buchungsliste („2026-11“).
    pub monat: String,
    /// Kategorie-Filter der Buchungsliste („ohne“ = ohne Kategorie).
    pub kategorie: String,
}

/// Ein Filter-Chip über dem Diagramm.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Chip {
    /// „kennzahl“, „gruppe“, „aufteilung“, „zeitraum“, „konto“, „person“, „kategorie“, „text“.
    pub feld: String,
    pub wert: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AuswertungErgebnis {
    /// Die geprüfte Abfrage (Darstellung gesetzt) – Grundlage für Chips und „Auf den Start legen“.
    pub abfrage: Abfrage,
    pub schluessel: String,
    pub titel: String,
    pub untertitel: String,
    pub darstellung: Darstellung,
    pub darstellungen: Vec<Auswahlpunkt>,
    /// Spalten sind Zeitabschnitte (Achse von links nach rechts).
    pub zeitachse: bool,
    pub spalten: Vec<Spalte>,
    pub reihen: Vec<Reihe>,
    pub summe: Option<KennzahlAnzeige>,
    /// Weitere Summen (bei „Einnahmen und Ausgaben“: Einnahmen, Ausgaben, Überschuss).
    pub weitere: Vec<KennzahlAnzeige>,
    pub skala: Skala,
    pub hinweise: Vec<Hinweis>,
    pub vorlaeufig: bool,
    /// Satz, wenn es nichts zu zeigen gibt.
    pub leer: Option<String>,
    pub chips: Vec<Chip>,
    /// Ein Klick auf einen Wert zeigt die Buchungen dazu (nicht beim Kontostand).
    pub buchungen_moeglich: bool,
    /// Auswahl für „+ Kategorie“ passend zur Kennzahl (bei Ausgaben keine Einnahme-Kategorien).
    pub kategorie_auswahl: Vec<Auswahlpunkt>,
    /// Schritt 8 · S: Vorjahresvergleich (nur mit „mit Vorjahr“). Die Werte des Vorjahrs stehen
    /// als eigene Reihen (Art „vorjahr“, Schlüssel „vorjahr:<Reihe>“) direkt hinter ihrer Reihe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vorjahr: Option<Vorjahr>,
    /// Texte für das exportierte Bild, das ohne die Seite drumherum weitergegeben wird.
    pub bild: BildTexte,
}

/// Was unter einem exportierten Diagramm steht: der Datenstand und – wenn Werte vorläufig sind –
/// derselbe Satz wie der Hinweis über dem Diagramm. So zeigt ein weitergegebenes Bild vorläufige
/// Zahlen nie als endgültig.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct BildTexte {
    /// „Datenstand 30.11.2026“
    pub stand: String,
    pub vorlaeufig: Option<String>,
}

/// Schritt 8 · S: Vergleich mit demselben Zeitraum ein Jahr früher.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Vorjahr {
    /// „Vorjahr: November 2025“
    pub titel: String,
    /// Satz zur Differenz (was das Vorzeichen heißt).
    pub erklaerung: String,
    /// Je Reihe des Zeitraums die Differenz je Spalte (Zeitraum minus Vorjahr), mit Rechenweg.
    pub differenzen: Vec<DifferenzReihe>,
    /// Summe im Vorjahr und Differenz der Summe; leer, wenn es im Vorjahr noch keine Daten gibt.
    pub summen: Vec<KennzahlAnzeige>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct DifferenzReihe {
    /// Schlüssel der Reihe des Zeitraums („wert“, „einnahmen“ …).
    pub reihe: String,
    pub werte: Vec<Option<KennzahlAnzeige>>,
}

// ── Kennzahl-Namen ──────────────────────────────────────────────────────────

/// Name eines Werts, aufgebaut wie die Namen in `kategorien::summen` („ausgaben:2026-11-01:2026-11-30|konto=3“),
/// damit dieselbe Zahl überall denselben Namen hat. Zusätze, die es dort nicht gibt, folgen danach.
#[derive(Clone, Debug, Default)]
pub(crate) struct Name {
    art: &'static str,
    von: Option<Tag>,
    bis: Option<Tag>,
    konto: Option<i64>,
    /// „ohne“ oder die Id.
    kategorie: Option<String>,
    mehrere_kategorien: bool,
    /// „“, „gemeinsam“ oder die Id.
    person: String,
    text: String,
    /// Schritt 8 · S: „ohne“, die Id oder mehrere („3,5“) – wie in Geld › Buchungen.
    schlagwort: Option<String>,
    extra: Vec<String>,
}

impl Name {
    fn aus(g: &Geprueft, art: &'static str) -> Name {
        let a = &g.abfrage;
        let mut n = Name {
            art,
            von: Some(g.spanne.von),
            bis: Some(g.spanne.bis),
            konto: a.konto,
            person: a
                .person
                .strip_prefix("person:")
                .unwrap_or(&a.person)
                .to_string(),
            text: normal(&a.text),
            schlagwort: (!g.schlagwoerter.ist_alle()).then(|| g.schlagwoerter.name()),
            ..Default::default()
        };
        match g.kategorien.as_slice() {
            [] => {}
            [KategorieWahl::Ohne] => n.kategorie = Some("ohne".into()),
            [KategorieWahl::Kategorie { id, .. }] => n.kategorie = Some(id.to_string()),
            viele => {
                n.mehrere_kategorien = true;
                n.extra.push(format!(
                    "kategorien={}",
                    viele
                        .iter()
                        .map(|k| match k {
                            KategorieWahl::Ohne => "ohne".to_string(),
                            KategorieWahl::Kategorie { id, .. } => id.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join(",")
                ));
            }
        }
        n
    }

    fn mit_art(&self, art: &'static str) -> Name {
        Name {
            art,
            ..self.clone()
        }
    }

    /// Engt den Namen auf eine Spalte oder Reihe ein.
    fn eingeengt(&self, schluessel: &str, ctx: &Kontext, spanne: &Spanne) -> Name {
        let mut n = self.clone();
        let (art, wert) = schluessel.split_once(':').unwrap_or((schluessel, ""));
        let frei = n.kategorie.is_none() && !n.mehrere_kategorien;
        match art {
            "monat" | "woche" => {
                if let Some((von, bis)) = abschnitt(schluessel) {
                    n.von = Some(von.max(spanne.von));
                    n.bis = Some(bis.min(spanne.bis));
                }
            }
            "kategorie" if frei => n.kategorie = Some(wert.to_string()),
            "unterkategorie" => {
                let id: Option<i64> = wert.parse().ok();
                let eltern = id.and_then(|i| ctx.eltern(i));
                let passt = n.kategorie.is_none()
                    || (eltern.is_some() && n.kategorie == eltern.map(|e| e.to_string()));
                match (id, eltern) {
                    (Some(i), Some(_)) if passt && !n.mehrere_kategorien => {
                        n.kategorie = Some(i.to_string())
                    }
                    (None, _) if frei => n.kategorie = Some("ohne".into()),
                    _ => n.extra.push(format!("genau={wert}")),
                }
            }
            "konto" if n.konto.is_none() => n.konto = wert.parse().ok(),
            "schlagwort" if n.schlagwort.is_none() => n.schlagwort = Some(wert.to_string()),
            "schlagwort" if n.schlagwort.as_deref() == Some(wert) => {}
            "person" if n.person.is_empty() => n.person = wert.to_string(),
            "einnahmen" => n.art = "einnahmen",
            "ausgaben" => n.art = "ausgaben",
            "wert" | "gesamt" | "konto" | "person" => {}
            _ => n.extra.push(format!("in={schluessel}")),
        }
        n
    }

    fn text(&self) -> String {
        let mut s = String::from(self.art);
        if let (Some(von), Some(bis)) = (self.von, self.bis) {
            s.push_str(&format!(":{}:{}", datum::iso(von), datum::iso(bis)));
        }
        if let Some(k) = self.konto {
            s.push_str(&format!("|konto={k}"));
        }
        if let Some(k) = &self.kategorie {
            s.push_str(&format!("|kategorie={k}"));
        }
        if !self.person.is_empty() {
            s.push_str(&format!("|person={}", self.person));
        }
        if !self.text.is_empty() {
            s.push_str(&format!("|text={}", self.text));
        }
        if let Some(sw) = &self.schlagwort {
            s.push_str(&format!("|schlagwort={sw}"));
        }
        for e in &self.extra {
            s.push('|');
            s.push_str(e);
        }
        s
    }
}

// ── Auswahl der Buchungen ───────────────────────────────────────────────────

/// Ein gezählter Posten mit allem, wonach gruppiert wird.
#[derive(Clone, Debug)]
pub(crate) struct Eintrag {
    pub umsatz_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub kategorie_id: Option<i64>,
    pub haupt_id: Option<i64>,
    /// „person:1“ oder „person:gemeinsam“.
    pub person: String,
    pub konto_id: i64,
    pub gegenpartei: String,
    pub vorgemerkt: bool,
    /// Spalte, Reihe und (bei Kategorien) Unterzeile, wie im Ergebnis.
    pub spalte: String,
    pub reihe: String,
    pub unter: Option<String>,
    /// Spalte vor dem Zusammenfassen zu „Übrige“ (zum Aufklappen von „Übrige“).
    pub ursprung: Option<String>,
    /// Schritt 8 · S: Schlagwörter des Postens (Ids).
    pub schlagwoerter: Vec<i64>,
    /// Schritt 9 · G: verbundene Gutschrift (Datum des Kaufs) – zählt bei den Ausgaben, die sie
    /// senkt, nie als Einnahme.
    pub erstattung: Option<Tag>,
    /// Nach Schlagwort aufgeteilt: das eine Schlagwort dieser Zeile (`None` = ohne Schlagwort).
    pub sw: Option<i64>,
    /// Weitere Zeile desselben Postens (mehrere Schlagwörter) – zählt in Summen nicht noch einmal.
    pub kopie: bool,
}

/// Namen und Zuordnungen für Texte.
pub(crate) struct Kontext {
    pub kategorien: Vec<Kategorie>,
    pub konten: Vec<KontoInfo>,
    pub personen: Vec<(i64, String)>,
    /// Schritt 8 · S: Schlagwörter (Id → Name) und ihre Zuordnung zu Buchungen.
    pub schlagwoerter: crate::schlagwoerter::Karte,
    /// Schritt 10 · A: Frist für „vorläufig“ (`rechnen::vorlaeufig_ab_tagen`).
    pub vorlaeufig_ab_tagen: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct KontoInfo {
    pub id: i64,
    pub name: String,
    pub art: String,
    pub aktiv: bool,
    pub von_hand: bool,
    pub waehrung: String,
    pub anfang: Option<Tag>,
    pub nachweis_bis: Option<Tag>,
}

impl Kontext {
    pub fn laden(h: &Haushalt) -> Ergebnis<Kontext> {
        let mut stmt = h.conn.prepare(
            "SELECT k.id, k.name, k.art, k.aktiv, k.zugang, k.waehrung, k.anfangsdatum,
                    (SELECT MAX(bis) FROM nachweis n WHERE n.konto_id = k.id)
             FROM konto k ORDER BY k.sortierung, k.id",
        )?;
        let mut konten: Vec<KontoInfo> = stmt
            .query_map([], |r| {
                let zugang: String = r.get(4)?;
                let anfang: String = r.get(6)?;
                let nachweis: Option<String> = r.get(7)?;
                Ok(KontoInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    art: r.get(2)?,
                    aktiv: r.get(3)?,
                    von_hand: zugang == "von_hand",
                    waehrung: r.get(5)?,
                    anfang: datum::lesen(&anfang),
                    nachweis_bis: nachweis.as_deref().and_then(datum::lesen),
                })
            })?
            .collect::<Result<_, _>>()?;
        // Schritt 10 · C: Nachweis ist der jüngste Kontoauszug oder passende Abgleich mit der
        // Banking-App – dieselbe Regel wie in Kopfleiste und Konten.
        for k in &mut konten {
            k.nachweis_bis = crate::konten::abgleich::nachweis_bis(h, k.id)?;
        }
        let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
        let personen = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(Kontext {
            kategorien: kategorien::alle(h)?,
            konten,
            personen,
            schlagwoerter: crate::schlagwoerter::Karte::laden(h)?,
            vorlaeufig_ab_tagen: rechenstelle::vorlaeufig_ab_tagen(h)?,
        })
    }

    fn eltern(&self, id: i64) -> Option<i64> {
        self.kategorien
            .iter()
            .find(|k| k.id == id)
            .and_then(|k| k.eltern_id)
    }

    pub(super) fn kategorie(&self, id: i64) -> Option<&Kategorie> {
        self.kategorien.iter().find(|k| k.id == id)
    }

    pub(super) fn kategorie_pfad(&self, id: Option<i64>) -> String {
        id.and_then(|i| self.kategorie(i))
            .map(|k| k.pfad.clone())
            .unwrap_or_else(|| "ohne Kategorie".into())
    }

    pub(super) fn reihenfolge(&self, id: Option<i64>) -> usize {
        id.and_then(|i| self.kategorien.iter().position(|k| k.id == i))
            .unwrap_or(usize::MAX)
    }

    pub fn konto(&self, id: i64) -> Option<&KontoInfo> {
        self.konten.iter().find(|k| k.id == id)
    }

    fn konto_name(&self, id: i64) -> String {
        self.konto(id).map(|k| k.name.clone()).unwrap_or_default()
    }

    fn person_name(&self, schluessel: &str) -> String {
        match schluessel
            .strip_prefix("person:")
            .and_then(|i| i.parse::<i64>().ok())
        {
            Some(id) => self
                .personen
                .iter()
                .find(|p| p.0 == id)
                .map(|p| p.1.clone())
                .unwrap_or_default(),
            None => "gemeinsam".into(),
        }
    }
}

/// Der Filter für `kategorien::summen` (eine Kategorie geht dort direkt, mehrere filtert dies hier).
fn summen_filter(g: &Geprueft) -> Filter {
    let a = &g.abfrage;
    Filter {
        von: g.spanne.von,
        bis: g.spanne.bis,
        konto_id: a.konto,
        kategorie: match g.kategorien.as_slice() {
            [KategorieWahl::Ohne] => KategorieFilter::Ohne,
            [KategorieWahl::Kategorie { id, .. }] => KategorieFilter::Kategorie(*id),
            _ => KategorieFilter::Alle,
        },
        person: match a.person.as_str() {
            "" => PersonFilter::Alle,
            "gemeinsam" => PersonFilter::Gemeinsam,
            p => PersonFilter::Person(
                p.strip_prefix("person:")
                    .and_then(|i| i.parse().ok())
                    .unwrap_or_default(),
            ),
        },
        text: a.text.clone(),
    }
}

/// Liegt das andere Ende dieser Umbuchung auf einem Bargeldkonto, oder sagt der Text „Geldautomat“?
fn ist_abhebung(
    h: &Haushalt,
    ctx: &Kontext,
    u: &kategorien::Umsatz,
    bargeld_ids: &HashSet<i64>,
    kategorie_id: Option<i64>,
) -> Ergebnis<bool> {
    if kategorie_id.is_some_and(|k| bargeld_ids.contains(&k)) {
        return Ok(true);
    }
    if ctx.konto(u.konto_id).is_some_and(|k| k.art == "bargeld") {
        return Ok(false);
    }
    if let Some(g) = u.gegenbuchung_id {
        let konto: Option<i64> = h
            .conn
            .query_row(
                "SELECT konto_id FROM umsatz WHERE id = ?1",
                params![g],
                |r| r.get(0),
            )
            .ok();
        return Ok(konto
            .and_then(|k| ctx.konto(k))
            .is_some_and(|k| k.art == "bargeld"));
    }
    let t = normal(&format!("{} {}", u.gegenpartei, u.zweck));
    Ok(["geldautomat", "bargeld", "barauszahlung", "abhebung"]
        .iter()
        .any(|w| t.contains(w)))
}

impl Eintrag {
    /// Schritt 9 · G: Einnahme sind Posten über null, außer verbundenen Gutschriften.
    pub(crate) fn ist_einnahme(&self) -> bool {
        self.betrag > Cent::NULL && self.erstattung.is_none()
    }
}

pub(crate) struct Auswahl {
    pub eintraege: Vec<Eintrag>,
    pub summen: Option<(KennzahlAnzeige, KennzahlAnzeige)>,
}

pub(super) fn auswaehlen(h: &Haushalt, g: &Geprueft, ctx: &Kontext) -> Ergebnis<Auswahl> {
    let f = summen_filter(g);
    let mut a = summen::auswaehlen(h, &f)?;
    // Schritt 8 · S: Schlagwörter grenzen die Posten ein (eines an einem Teil gilt nur dort).
    let sw = &g.schlagwoerter;
    if !sw.ist_alle() {
        a.posten
            .retain(|p| sw.passt_posten(&ctx.schlagwoerter, p.umsatz_id, p.teil, p.kauf()));
        let ids: HashSet<i64> = a.posten.iter().map(|p| p.umsatz_id).collect();
        a.umsaetze.retain(|u| ids.contains(&u.id));
    }
    let umsaetze: HashMap<i64, &kategorien::Umsatz> =
        a.umsaetze.iter().map(|u| (u.id, u)).collect();
    let bargeld_ids: HashSet<i64> = ctx
        .kategorien
        .iter()
        .filter(|k| {
            k.kennung.as_deref() == Some(BARGELD)
                || k.eltern_id
                    .and_then(|e| ctx.kategorie(e))
                    .is_some_and(|e| e.kennung.as_deref() == Some(BARGELD))
        })
        .map(|k| k.id)
        .collect();
    let mehrere = g.kategorien.len() > 1;
    let passt_kategorie = |p: &summen::Posten| {
        !mehrere
            || g.kategorien.iter().any(|w| match w {
                KategorieWahl::Ohne => p.kategorie_id.is_none() && !p.umbuchung,
                KategorieWahl::Kategorie { ids, .. } => {
                    p.kategorie_id.is_some_and(|k| ids.contains(&k))
                }
            })
    };
    let namen: HashMap<String, i64> = ctx
        .personen
        .iter()
        .map(|(id, n)| (n.to_lowercase(), *id))
        .collect();
    let mut eintraege = Vec::new();
    for p in a.posten.iter().filter(|p| passt_kategorie(p)) {
        let Some(u) = umsaetze.get(&p.umsatz_id) else {
            continue;
        };
        let zaehlt = match g.abfrage.kennzahl {
            Kennzahl::Ausgaben => !p.umbuchung && p.ist_ausgabe(),
            Kennzahl::Einnahmen => !p.umbuchung && p.ist_einnahme(),
            Kennzahl::EinnahmenAusgaben | Kennzahl::Ueberschuss => {
                !p.umbuchung && p.betrag != Cent::NULL
            }
            Kennzahl::Barabhebungen => {
                p.betrag.ist_negativ() && ist_abhebung(h, ctx, u, &bargeld_ids, p.kategorie_id)?
            }
            Kennzahl::Kontostand => false,
        };
        if !zaehlt {
            continue;
        }
        let person = match p.person.as_ref().and_then(|n| namen.get(n)) {
            Some(id) => format!("person:{id}"),
            None => "person:gemeinsam".into(),
        };
        eintraege.push(Eintrag {
            umsatz_id: p.umsatz_id,
            datum: p.datum,
            betrag: p.betrag,
            kategorie_id: p.kategorie_id,
            haupt_id: p.haupt_id,
            person,
            konto_id: u.konto_id,
            gegenpartei: u.gegenpartei.trim().to_string(),
            vorgemerkt: p.vorgemerkt,
            spalte: String::new(),
            reihe: String::new(),
            unter: None,
            ursprung: None,
            schlagwoerter: ctx.schlagwoerter.fuer_posten(p.umsatz_id, p.teil, p.kauf()),
            erstattung: p.erstattung.as_ref().map(|e| e.ausgabe_datum),
            sw: None,
            kopie: false,
        });
    }
    let summen = (!mehrere).then(|| {
        let (mut e, mut a) = summen::einnahmen_ausgaben_aus(&a, &f);
        if !sw.ist_alle() {
            e.schluessel = format!("{}|schlagwort={}", e.schluessel, sw.name());
            a.schluessel = format!("{}|schlagwort={}", a.schluessel, sw.name());
        }
        (e, a)
    });
    Ok(Auswahl { eintraege, summen })
}

// ── Gruppen ─────────────────────────────────────────────────────────────────

fn gruppen_schluessel(gruppe: Gruppe, e: &Eintrag) -> String {
    match gruppe {
        Gruppe::Gesamt => "gesamt".into(),
        Gruppe::Kategorie => match e.haupt_id {
            Some(k) => format!("kategorie:{k}"),
            None => "kategorie:ohne".into(),
        },
        Gruppe::Unterkategorie => match e.kategorie_id {
            Some(k) => format!("unterkategorie:{k}"),
            None => "unterkategorie:ohne".into(),
        },
        Gruppe::Monat => format!("monat:{}", Monat::von(e.datum).text()),
        Gruppe::Woche => format!("woche:{}", datum::iso(abfrage::wochenanfang(e.datum))),
        Gruppe::Gegenpartei => format!("gegenpartei:{}", normal(&e.gegenpartei)),
        Gruppe::Konto => format!("konto:{}", e.konto_id),
        Gruppe::Person => e.person.clone(),
        Gruppe::Schlagwort => match e.sw {
            Some(i) => format!("schlagwort:{i}"),
            None => "schlagwort:ohne".into(),
        },
    }
}

/// Von–bis eines Zeitabschnitts aus seinem Schlüssel („monat:2026-11“, „woche:2026-11-30“).
pub(crate) fn abschnitt(schluessel: &str) -> Option<(Tag, Tag)> {
    if let Some(m) = schluessel.strip_prefix("monat:").and_then(Monat::lesen) {
        return Some((m.erster(), m.letzter()));
    }
    let montag = schluessel.strip_prefix("woche:").and_then(datum::lesen)?;
    Some((montag, montag + Duration::days(6)))
}

const MONATE_KURZ: [&str; 12] = [
    "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sep.", "Okt.", "Nov.", "Dez.",
];

/// Zeitabschnitte im Zeitraum, ohne die vor dem ersten Datentag (`erster`) und die nach heute.
/// Ein Abschnitt, der nur bis zum ersten Datentag reicht, fehlt nicht – er hat Daten; einer, der
/// davor endet, fehlt (keine erfundene 0,00 €).
fn zeitspalten(gruppe: Gruppe, spanne: &Spanne, erster: Option<Tag>, heute: Tag) -> Vec<Spalte> {
    let mut spalten = Vec::new();
    let unten = erster.map_or(spanne.von, |b| b.max(spanne.von));
    match gruppe {
        Gruppe::Monat => {
            let mut m = Monat::von(spanne.von);
            while m.erster() <= spanne.bis {
                if m.letzter() >= unten && m.erster() <= heute.max(spanne.von) {
                    let mehrere_jahre = spanne.von.year() != spanne.bis.year();
                    spalten.push(Spalte {
                        schluessel: format!("monat:{}", m.text()),
                        text: m.titel(),
                        kurz: if mehrere_jahre {
                            format!("{} {:02}", MONATE_KURZ[m.monat as usize - 1], m.jahr % 100)
                        } else {
                            MONATE_KURZ[m.monat as usize - 1].to_string()
                        },
                        farbe: 0,
                        unter: Vec::new(),
                        laeuft: m.erster() <= heute && m.letzter() > heute,
                    });
                }
                m = m.plus(1);
            }
        }
        Gruppe::Woche => {
            let mut montag = abfrage::wochenanfang(spanne.von);
            while montag <= spanne.bis {
                let sonntag = montag + Duration::days(6);
                if sonntag >= unten && montag <= heute.max(spanne.von) {
                    // Kalenderwoche nach ISO: Die KW 53/KW 1 über den Jahreswechsel hat ihr Jahr
                    // vom Donnerstag; der Schlüssel bleibt der Montag.
                    let kw = montag.iso_week();
                    spalten.push(Spalte {
                        schluessel: format!("woche:{}", datum::iso(montag)),
                        text: format!(
                            "KW {kw} ({})",
                            wochen_spanne(montag.max(spanne.von), sonntag.min(spanne.bis), heute)
                        ),
                        kurz: format!("KW {kw}"),
                        farbe: 0,
                        unter: Vec::new(),
                        laeuft: montag <= heute && sonntag > heute,
                    });
                }
                montag += Duration::days(7);
            }
        }
        _ => {}
    }
    spalten
}

/// Tage einer Woche im Zeitraum, ehrlich beschriftet: „23.11. – 29.11.2026“, angeschnitten
/// „nur 01.11.“, eine laufende Woche „30.11. bis heute“ (kein Datum in der Zukunft).
fn wochen_spanne(von: Tag, bis: Tag, heute: Tag) -> String {
    if bis > heute && von <= heute {
        return if von == heute {
            format!("nur {}, heute", datum::anzeigen_kurz(von))
        } else {
            format!("{} bis heute", datum::anzeigen_kurz(von))
        };
    }
    if von == bis {
        return format!("nur {}", datum::anzeigen_kurz(von));
    }
    format!("{} – {}", datum::anzeigen_kurz(von), datum::anzeigen(bis))
}

fn spalten_text(gruppe: Gruppe, schluessel: &str, ctx: &Kontext, eintraege: &[Eintrag]) -> String {
    let wert = schluessel.split_once(':').map_or("", |(_, w)| w);
    match gruppe {
        Gruppe::Gesamt => "Gesamt".into(),
        Gruppe::Kategorie | Gruppe::Unterkategorie => ctx.kategorie_pfad(wert.parse().ok()),
        Gruppe::Gegenpartei => eintraege
            .iter()
            .find(|e| gruppen_schluessel(Gruppe::Gegenpartei, e) == schluessel)
            .map(|e| e.gegenpartei.clone())
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| "ohne Gegenpartei".into()),
        Gruppe::Konto => ctx.konto_name(wert.parse().unwrap_or_default()),
        Gruppe::Person => {
            let n = ctx.person_name(schluessel);
            if n == "gemeinsam" {
                "Gemeinsam".into()
            } else {
                n
            }
        }
        Gruppe::Schlagwort => match wert.parse::<i64>() {
            Ok(id) => ctx.schlagwoerter.name(id),
            Err(_) => "ohne Schlagwort".into(),
        },
        Gruppe::Monat | Gruppe::Woche => schluessel.to_string(),
    }
}

// ── Werte ───────────────────────────────────────────────────────────────────

/// Größe, die das Diagramm aufträgt.
fn hoehe(kennzahl: Kennzahl, reihe: &str, summe: Cent) -> i64 {
    match kennzahl {
        Kennzahl::Ausgaben | Kennzahl::Barabhebungen => -summe.als_cent(),
        Kennzahl::EinnahmenAusgaben if reihe == "ausgaben" => -summe.als_cent(),
        _ => summe.als_cent(),
    }
}

pub(super) fn anzahl_text(n: usize) -> String {
    if n == 1 {
        "1 Buchung".into()
    } else {
        format!("{n} Buchungen")
    }
}

fn zeile(text: impl Into<String>, betrag: Cent) -> RechenZeile {
    RechenZeile {
        text: text.into(),
        betrag: betrag.into(),
    }
}

/// Rechenweg eines Werts: die größten Teile nach einer zweiten Sicht, der Rest zusammen.
fn rechenweg(eintraege: &[&Eintrag], nach: Sicht, ctx: &Kontext) -> Vec<RechenZeile> {
    let mut teile: Vec<(String, String, Cent, usize)> = Vec::new();
    for e in eintraege {
        let (k, text) = match nach {
            Sicht::Unterkategorie => {
                let text = match e.kategorie_id {
                    Some(k) if Some(k) == e.haupt_id => {
                        format!("{} (ohne Unterkategorie)", ctx.kategorie_pfad(Some(k)))
                    }
                    k => ctx.kategorie_pfad(k),
                };
                (format!("{:?}", e.kategorie_id), text)
            }
            Sicht::Kategorie => (format!("{:?}", e.haupt_id), ctx.kategorie_pfad(e.haupt_id)),
            Sicht::Gegenpartei => (
                normal(&e.gegenpartei),
                if e.gegenpartei.is_empty() {
                    "ohne Gegenpartei".into()
                } else {
                    e.gegenpartei.clone()
                },
            ),
            Sicht::Konto => (e.konto_id.to_string(), ctx.konto_name(e.konto_id)),
            Sicht::Richtung => {
                if e.ist_einnahme() {
                    ("e".into(), "Einnahmen".into())
                } else {
                    ("a".into(), "Ausgaben".into())
                }
            }
        };
        match teile.iter_mut().find(|t| t.0 == k) {
            Some(t) => {
                t.2 += e.betrag;
                t.3 += 1;
            }
            None => teile.push((k, text, e.betrag, 1)),
        }
    }
    match nach {
        Sicht::Unterkategorie | Sicht::Kategorie => teile.sort_by_key(|t| {
            let id = if nach == Sicht::Unterkategorie {
                eintraege
                    .iter()
                    .find(|e| format!("{:?}", e.kategorie_id) == t.0)
                    .and_then(|e| e.kategorie_id)
            } else {
                eintraege
                    .iter()
                    .find(|e| format!("{:?}", e.haupt_id) == t.0)
                    .and_then(|e| e.haupt_id)
            };
            ctx.reihenfolge(id)
        }),
        Sicht::Richtung => teile.sort_by(|a, b| a.0.cmp(&b.0).reverse()),
        _ => teile.sort_by_key(|t| std::cmp::Reverse(t.2.als_cent().abs())),
    }
    let mut zeilen: Vec<RechenZeile> = Vec::new();
    if teile.len() > RECHENWEG_ZEILEN + 1 {
        let rest: Vec<_> = teile.split_off(RECHENWEG_ZEILEN);
        zeilen.extend(teile.iter().map(|t| zeile(t.1.clone(), t.2)));
        zeilen.push(zeile(
            format!("übrige ({})", rest.len()),
            rest.iter().map(|t| t.2).sum(),
        ));
    } else {
        zeilen.extend(teile.iter().map(|t| zeile(t.1.clone(), t.2)));
    }
    let vorgemerkt: Cent = eintraege
        .iter()
        .filter(|e| e.vorgemerkt)
        .map(|e| e.betrag)
        .sum();
    if vorgemerkt != Cent::NULL {
        zeilen.push(zeile("davon vorgemerkt (schon enthalten)", vorgemerkt));
    }
    // Schritt 9 · G: verbundene Gutschriften sind schon in ihrer Kategorie enthalten. Je
    // Gutschrift eine Zeile – auch wenn sie sich auf mehrere Teile eines Kaufs verteilt.
    let mut erstattet: Vec<(Tag, i64, Tag, Cent)> = Vec::new();
    for e in eintraege.iter() {
        let Some(kauf) = e.erstattung else { continue };
        match erstattet.iter_mut().find(|g| g.1 == e.umsatz_id) {
            Some(g) => g.3 += e.betrag,
            None => erstattet.push((e.datum, e.umsatz_id, kauf, e.betrag)),
        }
    }
    erstattet.sort_by_key(|g| (g.0, g.1));
    if erstattet.len() > 5 {
        zeilen.push(zeile(
            format!(
                "davon erstattet: {} Gutschriften zu Käufen (schon enthalten)",
                erstattet.len()
            ),
            erstattet.iter().map(|g| g.3).sum(),
        ));
    } else {
        for (tag, _, kauf, betrag) in erstattet {
            zeilen.push(zeile(
                format!(
                    "davon erstattet: Gutschrift vom {} zum Kauf vom {} (schon enthalten)",
                    datum::anzeigen(tag),
                    datum::anzeigen(kauf)
                ),
                betrag,
            ));
        }
    }
    zeilen
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sicht {
    Unterkategorie,
    Kategorie,
    Gegenpartei,
    Konto,
    Richtung,
}

fn sicht_fuer(kennzahl: Kennzahl, gruppe: Gruppe) -> Sicht {
    match (kennzahl, gruppe) {
        (Kennzahl::Ueberschuss, _) => Sicht::Richtung,
        (Kennzahl::Barabhebungen, Gruppe::Konto) => Sicht::Gegenpartei,
        (Kennzahl::Barabhebungen, _) => Sicht::Konto,
        (_, Gruppe::Kategorie) => Sicht::Unterkategorie,
        (_, Gruppe::Unterkategorie) => Sicht::Gegenpartei,
        _ => Sicht::Kategorie,
    }
}

/// Konten, um die es bis `ende` geht (nicht von Hand geführt, schon angelegt).
fn mit_nachweis_pflicht<'a>(
    ctx: &'a Kontext,
    konten: &'a [i64],
    ende: Tag,
) -> impl Iterator<Item = &'a KontoInfo> {
    konten
        .iter()
        .filter_map(|id| ctx.konto(*id))
        .filter(move |k| !k.von_hand && k.anfang.is_none_or(|a| a <= ende))
}

/// Vorläufigkeit: Welche Konten sind am Ende des Abschnitts vorläufig? Dieselbe Regel wie in
/// Kopfleiste und Konten (`rechnen::vorlaeufig`).
fn ohne_nachweis<'a>(ctx: &'a Kontext, konten: &'a [i64], ende: Tag) -> Vec<&'a KontoInfo> {
    mit_nachweis_pflicht(ctx, konten, ende)
        .filter(|k| rechenstelle::vorlaeufig(k.nachweis_bis, ende, ctx.vorlaeufig_ab_tagen))
        .collect()
}

/// Konten, deren letzter Kontoauszug vor `ende` endet, die aber nicht vorläufig sind: Die letzten
/// Tage sind „noch nicht belegt“ (schwächerer Fall, nur ein Hinweis).
fn noch_nicht_belegt<'a>(ctx: &'a Kontext, konten: &'a [i64], ende: Tag) -> Vec<&'a KontoInfo> {
    mit_nachweis_pflicht(ctx, konten, ende)
        .filter(|k| !rechenstelle::vorlaeufig(k.nachweis_bis, ende, ctx.vorlaeufig_ab_tagen))
        .filter(|k| k.nachweis_bis.is_some_and(|n| n < ende))
        .collect()
}

/// „Gemeinschaftskonto“, „Gemeinschaftskonto und Tagesgeld“, „A, B und C“.
pub(super) fn aufzaehlung(namen: &[String]) -> String {
    match namen {
        [] => String::new(),
        [eins] => eins.clone(),
        [anfang @ .., letzter] => format!("{} und {letzter}", anfang.join(", ")),
    }
}

struct Rechner<'a> {
    g: &'a Geprueft,
    ctx: &'a Kontext,
    heute: Tag,
    name: Name,
    /// Konten, um die es geht (Filter oder alle aktiven).
    konten: Vec<i64>,
}

impl Rechner<'_> {
    fn art(&self) -> &'static str {
        match self.g.abfrage.kennzahl {
            Kennzahl::Ausgaben => "ausgaben",
            Kennzahl::Einnahmen => "einnahmen",
            Kennzahl::Ueberschuss | Kennzahl::EinnahmenAusgaben => "ueberschuss",
            Kennzahl::Barabhebungen => "barabhebungen",
            Kennzahl::Kontostand => "kontostand",
        }
    }

    fn vorlaeufig(&self, name: &Name) -> bool {
        let ende = name.bis.unwrap_or(self.g.spanne.bis).min(self.heute);
        let konten: Vec<i64> = match name.konto {
            Some(k) => vec![k],
            None => self.konten.clone(),
        };
        !ohne_nachweis(self.ctx, &konten, ende).is_empty()
    }

    fn wert(&self, eintraege: &[&Eintrag], schluessel: &[&str], titel: String) -> Wert {
        self.wert_nach(
            eintraege,
            schluessel,
            titel,
            sicht_fuer(self.g.abfrage.kennzahl, self.g.abfrage.gruppe),
        )
    }

    /// Wie [`Rechner::wert`], aber mit frei gewählter Sicht für den Rechenweg (Drill-down).
    fn wert_nach(
        &self,
        eintraege: &[&Eintrag],
        schluessel: &[&str],
        titel: String,
        sicht: Sicht,
    ) -> Wert {
        let mut name = self.name.clone();
        for s in schluessel {
            name = name.eingeengt(s, self.ctx, &self.g.spanne);
        }
        let reihe = schluessel.last().copied().unwrap_or("wert");
        let summe: Cent = eintraege.iter().map(|e| e.betrag).sum();
        let anzahl: HashSet<i64> = eintraege.iter().map(|e| e.umsatz_id).collect();
        let vorlaeufig = self.vorlaeufig(&name);
        Wert {
            kennzahl: KennzahlAnzeige {
                schluessel: name.text(),
                titel,
                betrag: summe.into(),
                rechenweg: rechenweg(eintraege, sicht, self.ctx),
                untertitel: vorlaeufig.then(|| "vorläufig".to_string()),
            },
            hoehe: hoehe(self.g.abfrage.kennzahl, reihe, summe),
            anteil: None,
            anzahl: anzahl.len(),
            anzahl_text: anzahl_text(anzahl.len()),
            vorlaeufig,
        }
    }
}

// ── Schritt 10 · B2a: Bausteine für den Drill-down (`super::drill`) ───────────────────────

/// Die aktiven Konten einer geprüften Abfrage (Filter oder alle) und ihr frühester Anfangssaldo.
pub(super) fn konten_und_beginn(g: &Geprueft, ctx: &Kontext) -> (Vec<i64>, Option<Tag>) {
    let konten: Vec<i64> = match g.abfrage.konto {
        Some(k) => vec![k],
        None => ctx
            .konten
            .iter()
            .filter(|k| k.aktiv)
            .map(|k| k.id)
            .collect(),
    };
    let beginn = konten
        .iter()
        .filter_map(|k| ctx.konto(*k))
        .filter_map(|k| k.anfang)
        .min();
    (konten, beginn)
}

/// Ein Wert aus beliebigen Posten der Auswahl – benannt, betitelt und als „vorläufig“ gekennzeichnet
/// wie jeder Wert der Auswertungen (dieselbe Stelle: [`Rechner::wert_nach`]). `schluessel` engt
/// den Namen ein („kategorie:7“, „monat:2026-03“, „gegenpartei:…“).
pub(super) fn wert_fuer(
    g: &Geprueft,
    ctx: &Kontext,
    heute: Tag,
    eintraege: &[&Eintrag],
    schluessel: &[&str],
    titel: String,
    sicht: Sicht,
) -> Wert {
    let (konten, _) = konten_und_beginn(g, ctx);
    let art = Rechner {
        g,
        ctx,
        heute,
        name: Name::default(),
        konten: Vec::new(),
    }
    .art();
    Rechner {
        g,
        ctx,
        heute,
        name: Name::aus(g, art),
        konten,
    }
    .wert_nach(eintraege, schluessel, titel, sicht)
}

/// Dieselbe Abfrage ein Jahr früher (wie der Vorjahresvergleich).
pub(super) fn im_vorjahr(g: &Geprueft) -> Geprueft {
    let mut vj = g.clone();
    vj.spanne = abfrage::vorjahr_spanne(&g.spanne);
    vj.abfrage.vorjahr = false;
    vj
}

/// Schlüssel der Gegenpartei eines Postens, wie in „Größte Gegenparteien“.
pub(super) fn gegenpartei_schluessel(e: &Eintrag) -> String {
    gruppen_schluessel(Gruppe::Gegenpartei, e)
}

/// Anteil in ganzen Prozent, kaufmännisch gerundet („23 %“, „unter 1 %“).
pub(crate) fn anteil_text(teil: i64, ganzes: i64) -> Option<String> {
    if ganzes <= 0 || teil < 0 {
        return None;
    }
    let prozent = (teil * 200 + ganzes) / (ganzes * 2);
    Some(if prozent == 0 && teil > 0 {
        "unter 1 %".into()
    } else {
        format!("{prozent} %")
    })
}

/// Rundet eine Schrittweite auf 1, 2, 2,5 oder 5 × 10ⁿ Cent.
fn schoener_schritt(roh: i64) -> i64 {
    let roh = roh.max(1);
    let mut basis = 1i64;
    while basis * 10 <= roh {
        basis *= 10;
    }
    for f in [1, 2, 5, 10] {
        if basis * f >= roh {
            return basis * f;
        }
    }
    basis * 10
}

fn strich_text(cent: i64) -> String {
    let c = Cent::new(cent);
    if cent % 100 == 0 {
        format!("{} €", c.zahl().trim_end_matches(",00"))
    } else {
        c.anzeigen()
    }
}

/// Achse mit vier bis sechs beschrifteten Strichen.
pub(crate) fn skala(min: i64, max: i64) -> Skala {
    let min = min.min(0);
    let max = max.max(0);
    if min == 0 && max == 0 {
        return Skala {
            min: 0,
            max: 100,
            striche: vec![Strich {
                cent: 0,
                text: "0 €".into(),
            }],
        };
    }
    let schritt = schoener_schritt((max - min) / 4);
    let unten = if min < 0 {
        -((-min + schritt - 1) / schritt) * schritt
    } else {
        0
    };
    let oben = ((max + schritt - 1) / schritt).max(if max > 0 { 1 } else { 0 }) * schritt;
    let mut striche = Vec::new();
    let mut c = unten;
    while c <= oben {
        striche.push(Strich {
            cent: c,
            text: strich_text(c),
        });
        c += schritt;
    }
    Skala {
        min: unten,
        max: oben.max(unten + schritt),
        striche,
    }
}

fn titel_fuer(g: &Geprueft) -> String {
    let a = &g.abfrage;
    let mut t = a.kennzahl.text().to_string();
    let namen: Vec<String> = g
        .kategorien
        .iter()
        .map(|k| match k {
            KategorieWahl::Ohne => "ohne Kategorie".to_string(),
            KategorieWahl::Kategorie { name, .. } => {
                name.rsplit(" › ").next().unwrap_or(name).to_string()
            }
        })
        .collect();
    if !namen.is_empty() {
        t.push_str(&format!(" für {}", namen.join(", ")));
    }
    if !a.text.is_empty() {
        t.push_str(&format!(" mit „{}“", a.text));
    }
    if !a.schlagwoerter.is_empty() {
        let namen: Vec<String> = a
            .schlagwoerter
            .iter()
            .map(|n| {
                if n == "ohne" {
                    "ohne Schlagwort".to_string()
                } else {
                    format!("„{n}“")
                }
            })
            .collect();
        t.push_str(&format!(" · Schlagwort {}", namen.join(", ")));
    }
    if a.gruppe != Gruppe::Gesamt {
        t.push(' ');
        t.push_str(a.gruppe.text());
    }
    if let Some(auf) = a.aufteilung {
        t.push(' ');
        t.push_str(auf.text());
    }
    if a.kennzahl == Kennzahl::Kontostand && a.gruppe.ist_zeit() && a.aufteilung.is_none() {
        t = format!("Kontostand im Verlauf ({})", a.gruppe.text());
    }
    t
}

fn chips(g: &Geprueft, ctx: &Kontext, heute: Tag) -> Vec<Chip> {
    let a = &g.abfrage;
    let chip = |feld: &str, wert: String, text: String| Chip {
        feld: feld.into(),
        wert,
        text,
    };
    let mut c = vec![
        chip(
            "kennzahl",
            a.kennzahl.kennung().into(),
            a.kennzahl.text().into(),
        ),
        chip("gruppe", a.gruppe.kennung().into(), a.gruppe.text().into()),
    ];
    if let Some(auf) = a.aufteilung {
        c.push(chip(
            "aufteilung",
            auf.kennung().into(),
            format!("dazu {}", auf.text()),
        ));
    }
    c.push(chip(
        "zeitraum",
        a.zeitraum.clone(),
        abfrage::zeitraum_text(&a.zeitraum, heute),
    ));
    if let Some(k) = a.konto {
        c.push(chip("konto", k.to_string(), ctx.konto_name(k)));
    }
    if !a.person.is_empty() {
        let n = ctx.person_name(&a.person);
        c.push(chip(
            "person",
            a.person.clone(),
            if a.person == "gemeinsam" {
                "Gemeinsam".into()
            } else {
                n
            },
        ));
    }
    for (wert, k) in a.kategorien.iter().zip(&g.kategorien) {
        let text = match k {
            KategorieWahl::Ohne => "ohne Kategorie".to_string(),
            KategorieWahl::Kategorie { name, .. } => name.clone(),
        };
        c.push(chip(
            "kategorie",
            wert.clone(),
            format!("Kategorie: {text}"),
        ));
    }
    if !a.text.is_empty() {
        c.push(chip(
            "text",
            a.text.clone(),
            format!("enthält „{}“", a.text),
        ));
    }
    for n in &a.schlagwoerter {
        c.push(chip(
            "schlagwort",
            n.clone(),
            if n == "ohne" {
                "ohne Schlagwort".into()
            } else {
                format!("Schlagwort: {n}")
            },
        ));
    }
    if a.vorjahr {
        c.push(chip(
            "vorjahr",
            "ja".into(),
            format!("mit Vorjahr ({})", abfrage::vorjahr_spanne(&g.spanne).text),
        ));
    }
    c
}

fn untertitel(g: &Geprueft, ctx: &Kontext, anzahl: Option<usize>) -> String {
    let a = &g.abfrage;
    let mut teile = vec![g.spanne.text.clone()];
    teile.push(match a.konto {
        Some(k) => ctx.konto_name(k),
        None => "alle Konten".into(),
    });
    if !a.person.is_empty() {
        teile.push(if a.person == "gemeinsam" {
            "gemeinsam".into()
        } else {
            ctx.person_name(&a.person)
        });
    }
    if let Some(n) = anzahl {
        teile.push(anzahl_text(n));
    }
    teile.join(" · ")
}

/// Rechnet eine Auswertung. Die Abfrage wird vorher streng geprüft.
pub fn rechnen(h: &Haushalt, heute: Tag, abfrage: &Abfrage) -> Ergebnis<AuswertungErgebnis> {
    Ok(berechnen(h, heute, abfrage)?.0)
}

/// Wie [`rechnen`], dazu die gezählten Posten mit ihrer Spalte und Reihe (für die Buchungen je Wert).
pub(crate) fn berechnen(
    h: &Haushalt,
    heute: Tag,
    abfrage: &Abfrage,
) -> Ergebnis<(AuswertungErgebnis, Vec<Eintrag>)> {
    let g = abfrage::pruefen(h, heute, abfrage)?;
    let ctx = Kontext::laden(h)?;
    let konten: Vec<i64> = match g.abfrage.konto {
        Some(k) => vec![k],
        None => ctx
            .konten
            .iter()
            .filter(|k| k.aktiv)
            .map(|k| k.id)
            .collect(),
    };
    let beginn = konten
        .iter()
        .filter_map(|k| ctx.konto(*k))
        .filter_map(|k| k.anfang)
        .min();
    let r = Rechner {
        g: &g,
        ctx: &ctx,
        heute,
        name: Name::aus(&g, "ausgaben"),
        konten: konten.clone(),
    };
    let r = Rechner {
        name: r.name.mit_art(r.art()),
        ..r
    };

    let mut hinweise: Vec<Hinweis> = g
        .angepasst
        .iter()
        .map(|t| Hinweis {
            kennung: None,
            text: t.clone(),
            ton: "info".into(),
            sprung: None,
        })
        .collect();

    let (mut ergebnis, eintraege) = if g.abfrage.kennzahl == Kennzahl::Kontostand {
        (kontostand(h, &r, beginn, &mut hinweise)?, Vec::new())
    } else {
        buchungswerte(h, &r, beginn, &mut hinweise)?
    };
    if g.abfrage.vorjahr && ergebnis.leer.is_none() {
        vorjahr_anhaengen(h, &r, beginn, &mut ergebnis, &mut hinweise)?;
    }

    // Ehrlich über den Datenstand – mit derselben Regel wie Kopfleiste und Konten.
    let ende = g.spanne.bis.min(heute);
    let fehlend = ohne_nachweis(&ctx, &konten, ende);
    ergebnis.bild.stand = format!("Datenstand {}", datum::anzeigen(heute));
    if !fehlend.is_empty() {
        let liste: Vec<String> = fehlend
            .iter()
            .map(|k| match k.nachweis_bis {
                Some(n) => format!("{} (belegt bis {})", k.name, datum::anzeigen(n)),
                None => format!("{} (noch kein Kontoauszug)", k.name),
            })
            .collect();
        let text = format!(
            "Vorläufig: Für {} fehlen Kontoauszüge für mehr als {} Tage bis {}.",
            aufzaehlung(&liste),
            ctx.vorlaeufig_ab_tagen,
            datum::anzeigen(ende)
        );
        // Derselbe Satz steht auch unter dem exportierten Bild.
        ergebnis.bild.vorlaeufig = Some(text.clone());
        hinweise.insert(
            0,
            Hinweis {
                kennung: None,
                text,
                ton: "achtung".into(),
                sprung: None,
            },
        );
    }
    // Schwächerer Fall: die letzten Tage noch ohne Kontoauszug – kurz zusammengefasst.
    let offen = noch_nicht_belegt(&ctx, &konten, ende);
    if !offen.is_empty() {
        let mut ab: Vec<(Tag, Vec<String>)> = Vec::new();
        for k in &offen {
            let tag = k.nachweis_bis.unwrap_or(ende) + Duration::days(1);
            match ab.iter_mut().find(|(t, _)| *t == tag) {
                Some((_, namen)) => namen.push(k.name.clone()),
                None => ab.push((tag, vec![k.name.clone()])),
            }
        }
        ab.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        let teile: Vec<String> = ab
            .iter()
            .map(|(t, namen)| {
                let wer = if namen.len() > 2 {
                    format!("{} Konten", namen.len())
                } else {
                    aufzaehlung(namen)
                };
                format!("{wer} ab {}", datum::anzeigen_kurz(*t))
            })
            .collect();
        hinweise.push(Hinweis {
            kennung: Some("auswertung.noch_nicht_belegt".into()),
            text: format!(
                "Noch nicht durch Kontoauszüge belegt (bis {}): {}",
                datum::anzeigen(ende),
                aufzaehlung(&teile)
            ),
            ton: "info".into(),
            sprung: None,
        });
    }
    if g.spanne.bis > heute && g.spanne.von <= heute {
        hinweise.push(Hinweis {
            kennung: Some("auswertung.zeitraum_laeuft".into()),
            text: format!(
                "Der Zeitraum läuft noch bis {}. Enthalten sind die Buchungen bis heute und vorgemerkte.",
                datum::anzeigen(g.spanne.bis)
            ),
            ton: "info".into(),
            sprung: None,
        });
    }
    if let Some(b) = beginn
        && b > g.spanne.von
        && g.abfrage.gruppe.ist_zeit()
    {
        hinweise.push(Hinweis {
            kennung: Some("auswertung.beginn".into()),
            text: format!(
                "Die Konten beginnen mit dem Anfangssaldo vom {}; Abschnitte davor sind ausgelassen.",
                datum::anzeigen(b)
            ),
            ton: "info".into(),
            sprung: None,
        });
    }
    ergebnis.vorlaeufig = !fehlend.is_empty();
    ergebnis.hinweise = hinweise;
    ergebnis.chips = chips(&g, &ctx, heute);
    ergebnis.kategorie_auswahl =
        super::ansichten::kategorie_auswahl(&ctx.kategorien, Some(g.abfrage.kennzahl));
    Ok((ergebnis, eintraege))
}

fn grundgeruest(g: &Geprueft) -> AuswertungErgebnis {
    AuswertungErgebnis {
        abfrage: g.abfrage.clone(),
        schluessel: g.abfrage.schluessel(),
        titel: titel_fuer(g),
        untertitel: String::new(),
        darstellung: g.abfrage.darstellung.unwrap_or(Darstellung::Tabelle),
        darstellungen: g
            .darstellungen
            .iter()
            .map(|d| Auswahlpunkt {
                wert: d.kennung().into(),
                text: d.text().into(),
            })
            .collect(),
        zeitachse: g.abfrage.gruppe.ist_zeit(),
        spalten: Vec::new(),
        reihen: Vec::new(),
        summe: None,
        weitere: Vec::new(),
        skala: skala(0, 0),
        hinweise: Vec::new(),
        vorlaeufig: false,
        leer: None,
        chips: Vec::new(),
        buchungen_moeglich: g.abfrage.kennzahl != Kennzahl::Kontostand,
        kategorie_auswahl: Vec::new(),
        vorjahr: None,
        bild: BildTexte::default(),
    }
}

fn buchungswerte(
    h: &Haushalt,
    r: &Rechner,
    beginn: Option<Tag>,
    hinweise: &mut Vec<Hinweis>,
) -> Ergebnis<(AuswertungErgebnis, Vec<Eintrag>)> {
    let g = r.g;
    let ctx = r.ctx;
    let a = &g.abfrage;
    let auswahl = auswaehlen(h, g, ctx)?;
    let mut eintraege = auswahl.eintraege;
    let mut erg = grundgeruest(g);

    // Schritt 8 · S: Nach Schlagwort aufgeteilt steht ein Posten mit mehreren Schlagwörtern bei
    // jedem (als Kopie, die in Summen nicht noch einmal zählt). Im Vergleich (zweite Aufteilung)
    // fehlen Posten ohne Schlagwort – das sagt ein Hinweis.
    let nach_sw = a.gruppe == Gruppe::Schlagwort || a.aufteilung == Some(Gruppe::Schlagwort);
    if nach_sw {
        let mut mehrfach = false;
        let mut ohne: Vec<Eintrag> = Vec::new();
        let mut neu = Vec::with_capacity(eintraege.len());
        for e in eintraege {
            if e.schlagwoerter.is_empty() {
                if a.aufteilung == Some(Gruppe::Schlagwort) {
                    ohne.push(e);
                } else {
                    neu.push(e);
                }
                continue;
            }
            mehrfach |= e.schlagwoerter.len() > 1;
            for (i, id) in e.schlagwoerter.clone().into_iter().enumerate() {
                let mut k = e.clone();
                k.sw = Some(id);
                k.kopie = i > 0;
                neu.push(k);
            }
        }
        eintraege = neu;
        if ctx.schlagwoerter.ist_leer() {
            hinweise.push(Hinweis {
                kennung: None,
                text: "Noch trägt keine Buchung ein Schlagwort. Vergeben lassen sie sich unter Geld › Buchungen – im Buchungsdialog oder für mehrere Buchungen auf einmal („Auswählen“).".into(),
                ton: "info".into(),
                sprung: None,
            });
        } else if mehrfach {
            hinweise.push(Hinweis {
                kennung: Some("auswertung.hinweis".into()),
                text: "Eine Buchung mit mehreren Schlagwörtern zählt bei jedem – zusammen ergeben die Werte darum mehr als die Summe.".into(),
                ton: "info".into(),
                sprung: None,
            });
        }
        if !ohne.is_empty() {
            let summe: Cent = ohne.iter().map(|e| e.betrag).sum();
            let n: HashSet<i64> = ohne.iter().map(|e| e.umsatz_id).collect();
            hinweise.push(Hinweis {
                kennung: None,
                text: format!(
                    "{} ohne Schlagwort ({}) sind im Vergleich nicht dabei; die Summe oben gilt für alle.",
                    anzahl_text(n.len()),
                    summe.anzeigen()
                ),
                ton: "info".into(),
                sprung: None,
            });
        }
    }

    // Spalten: Zeitabschnitte fest, sonst aus den Daten (größte zuerst).
    // Erster Tag mit Buchungen: der Tag nach dem Anfangssaldo – oder eine frühere Buchung.
    // Ein Abschnitt, der nur den Tag des Anfangssaldos enthält (z. B. 30.09.), hat keine Daten.
    let erster = beginn
        .map(|b| b + Duration::days(1))
        .into_iter()
        .chain(eintraege.iter().map(|e| e.datum))
        .min();
    let mut spalten = if a.gruppe.ist_zeit() {
        zeitspalten(a.gruppe, &g.spanne, erster, r.heute)
    } else {
        Vec::new()
    };
    for e in eintraege.iter_mut() {
        e.spalte = gruppen_schluessel(a.gruppe, e);
        if a.gruppe == Gruppe::Kategorie {
            e.unter = Some(gruppen_schluessel(Gruppe::Unterkategorie, e));
        }
    }
    if !a.gruppe.ist_zeit() {
        let mut summen: Vec<(String, i64)> = Vec::new();
        for e in &eintraege {
            let hoehe = hoehe(
                a.kennzahl,
                if e.ist_einnahme() {
                    "einnahmen"
                } else {
                    "ausgaben"
                },
                e.betrag,
            );
            match summen.iter_mut().find(|s| s.0 == e.spalte) {
                Some(s) => s.1 += hoehe,
                None => summen.push((e.spalte.clone(), hoehe)),
            }
        }
        summen.sort_by(|x, y| {
            let rest = |s: &str| s.ends_with(":ohne") || s == "gegenpartei:";
            rest(&x.0)
                .cmp(&rest(&y.0))
                .then(y.1.abs().cmp(&x.1.abs()))
                .then(x.0.cmp(&y.0))
        });
        // Viele Segmente: die größten einzeln (eine Farbe je Segment, nie wiederholt), der Rest als „Übrige“.
        let ist_rest = |s: &str| s.ends_with(":ohne") || s == "gegenpartei:";
        let farbige = summen.iter().filter(|s| !ist_rest(&s.0)).count();
        let mut zusammengefasst = 0usize;
        if a.gruppe != Gruppe::Gesamt && farbige > SEGMENTE_HOECHSTENS + 1 {
            let (behalten, weg): (Vec<_>, Vec<_>) = summen
                .iter()
                .cloned()
                .enumerate()
                .partition(|(i, s)| ist_rest(&s.0) || *i < SEGMENTE_HOECHSTENS);
            let rest: HashSet<String> = weg.into_iter().map(|(_, s)| s.0).collect();
            zusammengefasst = rest.len();
            let uebrige = format!("uebrige:{}", a.gruppe.kennung());
            for e in eintraege.iter_mut().filter(|e| rest.contains(&e.spalte)) {
                e.ursprung = Some(std::mem::replace(&mut e.spalte, uebrige.clone()));
            }
            summen = behalten.into_iter().map(|(_, s)| s).collect();
            let pos = summen
                .iter()
                .position(|s| ist_rest(&s.0))
                .unwrap_or(summen.len());
            summen.insert(pos, (uebrige, 0));
        }
        let mut farbe = 0u8;
        for (s, _) in &summen {
            let rest = s.ends_with(":ohne") || s.starts_with("uebrige") || s == "gegenpartei:";
            let text = if s.starts_with("uebrige") {
                format!("Übrige ({zusammengefasst})")
            } else {
                spalten_text(a.gruppe, s, ctx, &eintraege)
            };
            spalten.push(Spalte {
                schluessel: s.clone(),
                kurz: text.clone(),
                text,
                farbe: if rest { FARBE_REST } else { farbe % 7 },
                unter: Vec::new(),
                laeuft: false,
            });
            if !rest {
                farbe += 1;
            }
        }
    }

    // Reihen.
    let mut reihen_def: Vec<(String, String, u8, &str)> = Vec::new();
    match (a.kennzahl, a.aufteilung) {
        (Kennzahl::EinnahmenAusgaben, _) => {
            reihen_def.push(("einnahmen".into(), "Einnahmen".into(), 0, "einnahme"));
            reihen_def.push(("ausgaben".into(), "Ausgaben".into(), 1, "ausgabe"));
            for e in eintraege.iter_mut() {
                e.reihe = if e.ist_einnahme() {
                    "einnahmen"
                } else {
                    "ausgaben"
                }
                .into();
            }
        }
        (_, Some(auf)) => {
            let mut summen: Vec<(String, i64)> = Vec::new();
            for e in eintraege.iter_mut() {
                e.reihe = gruppen_schluessel(auf, e);
                let h = hoehe(a.kennzahl, "", e.betrag);
                match summen.iter_mut().find(|s| s.0 == e.reihe) {
                    Some(s) => s.1 += h,
                    None => summen.push((e.reihe.clone(), h)),
                }
            }
            summen.sort_by(|x, y| y.1.abs().cmp(&x.1.abs()).then(x.0.cmp(&y.0)));
            if summen.len() > REIHEN_HOECHSTENS + 1 {
                let rest: HashSet<String> = summen
                    .split_off(REIHEN_HOECHSTENS)
                    .into_iter()
                    .map(|s| s.0)
                    .collect();
                let uebrige = format!(
                    "uebrige:{}:{}:{}",
                    auf.kennung(),
                    datum::iso(g.spanne.von),
                    datum::iso(g.spanne.bis)
                );
                for e in eintraege.iter_mut().filter(|e| rest.contains(&e.reihe)) {
                    e.reihe = uebrige.clone();
                }
                summen.push((uebrige, 0));
            }
            let mut farbe = 0u8;
            for (s, _) in summen {
                let rest = s.ends_with(":ohne") || s.starts_with("uebrige");
                let name = if s.starts_with("uebrige") {
                    "Übrige".to_string()
                } else {
                    spalten_text(auf, &s, ctx, &eintraege)
                };
                reihen_def.push((
                    s,
                    name,
                    if rest { FARBE_REST } else { farbe % 7 },
                    "neutral",
                ));
                if !rest {
                    farbe += 1;
                }
            }
        }
        _ => {
            let art = match a.kennzahl {
                Kennzahl::Einnahmen => "einnahme",
                Kennzahl::Ausgaben | Kennzahl::Barabhebungen => "ausgabe",
                _ => "neutral",
            };
            let farbe = if art == "einnahme" {
                0
            } else if art == "ausgabe" {
                1
            } else {
                2
            };
            reihen_def.push(("wert".into(), a.kennzahl.text().into(), farbe, art));
            for e in eintraege.iter_mut() {
                e.reihe = "wert".into();
            }
        }
    }

    // Werte je Spalte und Reihe.
    let gesamt_hoehe: i64 = if a.gruppe.ist_zeit() {
        0
    } else {
        eintraege
            .iter()
            .filter(|e| !e.kopie)
            .map(|e| hoehe(a.kennzahl, &e.reihe, e.betrag))
            .sum()
    };
    let mut reihen = Vec::new();
    for (schluessel, name, farbe, art) in &reihen_def {
        let mut werte = Vec::new();
        for s in &spalten {
            let teil: Vec<&Eintrag> = eintraege
                .iter()
                .filter(|e| e.spalte == s.schluessel && &e.reihe == schluessel)
                .collect();
            let reihe_text = if reihen_def.len() > 1 {
                format!("{name} · ")
            } else {
                String::new()
            };
            let mut w = r.wert(
                &teil,
                &[&s.schluessel, schluessel],
                format!("{reihe_text}{} · {}", s.text, a.kennzahl.text()),
            );
            if !a.gruppe.ist_zeit() && reihen_def.len() == 1 {
                w.anteil = anteil_text(w.hoehe, gesamt_hoehe);
            }
            werte.push(Some(w));
        }
        reihen.push(Reihe {
            schluessel: schluessel.clone(),
            name: name.clone(),
            farbe: *farbe,
            art: art.to_string(),
            werte,
        });
    }

    // „Übrige“ lässt sich aufklappen: die zusammengefassten Segmente einzeln.
    if reihen_def.len() == 1 {
        for s in spalten
            .iter_mut()
            .filter(|s| s.schluessel.starts_with("uebrige:"))
        {
            let eigene: Vec<&Eintrag> = eintraege
                .iter()
                .filter(|e| e.spalte == s.schluessel)
                .collect();
            let gesamt: i64 = eigene.iter().map(|e| hoehe(a.kennzahl, "", e.betrag)).sum();
            let mut teile: Vec<(String, i64)> = Vec::new();
            for e in &eigene {
                let k = e.ursprung.clone().unwrap_or_default();
                let h = hoehe(a.kennzahl, "", e.betrag);
                match teile.iter_mut().find(|t| t.0 == k) {
                    Some(t) => t.1 += h,
                    None => teile.push((k, h)),
                }
            }
            teile.sort_by(|x, y| y.1.abs().cmp(&x.1.abs()).then(x.0.cmp(&y.0)));
            for (k, _) in teile {
                let teil: Vec<&Eintrag> = eigene
                    .iter()
                    .copied()
                    .filter(|e| e.ursprung.as_deref() == Some(k.as_str()))
                    .collect();
                let text = spalten_text(a.gruppe, &k, ctx, &eintraege);
                let mut w = r.wert(
                    &teil,
                    &[&k, "wert"],
                    format!("{text} · {}", a.kennzahl.text()),
                );
                w.anteil = anteil_text(w.hoehe, gesamt);
                s.unter.push(UnterZeile {
                    schluessel: k,
                    text,
                    wert: w,
                });
            }
        }
    }

    // Unterkategorien zum Aufklappen.
    if a.gruppe == Gruppe::Kategorie && reihen_def.len() == 1 {
        for s in spalten.iter_mut() {
            let eigene: Vec<&Eintrag> = eintraege
                .iter()
                .filter(|e| e.spalte == s.schluessel)
                .collect();
            let mut unter: Vec<String> = Vec::new();
            for e in &eigene {
                let u = e.unter.clone().unwrap_or_default();
                if !unter.contains(&u) {
                    unter.push(u);
                }
            }
            let hat_unterkategorien = s
                .schluessel
                .strip_prefix("kategorie:")
                .and_then(|k| k.parse::<i64>().ok())
                .is_some_and(|k| ctx.kategorien.iter().any(|x| x.eltern_id == Some(k)));
            if !hat_unterkategorien {
                continue;
            }
            unter.sort_by_key(|u| {
                ctx.reihenfolge(
                    u.strip_prefix("unterkategorie:")
                        .and_then(|k| k.parse().ok()),
                )
            });
            let haupt_summe: i64 = eigene.iter().map(|e| hoehe(a.kennzahl, "", e.betrag)).sum();
            for u in unter {
                let teil: Vec<&Eintrag> = eigene
                    .iter()
                    .copied()
                    .filter(|e| e.unter.as_deref() == Some(&u))
                    .collect();
                let id: Option<i64> = u
                    .strip_prefix("unterkategorie:")
                    .and_then(|k| k.parse().ok());
                let text = match id {
                    Some(k)
                        if Some(k.to_string().as_str())
                            == s.schluessel.strip_prefix("kategorie:") =>
                    {
                        "ohne Unterkategorie".to_string()
                    }
                    Some(k) => ctx.kategorie(k).map(|x| x.name.clone()).unwrap_or_default(),
                    None => "ohne Kategorie".into(),
                };
                let mut w = r.wert(
                    &teil,
                    &[&s.schluessel, &u, "wert"],
                    format!("{} · {}", ctx.kategorie_pfad(id), a.kennzahl.text()),
                );
                w.anteil = anteil_text(w.hoehe, haupt_summe);
                s.unter.push(UnterZeile {
                    schluessel: u,
                    text,
                    wert: w,
                });
            }
        }
    }

    // Achse.
    let mut min = 0i64;
    let mut max = 0i64;
    for (i, _) in spalten.iter().enumerate() {
        let hoehen: Vec<i64> = reihen
            .iter()
            .filter_map(|r| r.werte[i].as_ref().map(|w| w.hoehe))
            .collect();
        if g.abfrage.darstellung == Some(Darstellung::Gestapelt) {
            max = max.max(hoehen.iter().filter(|x| **x > 0).sum());
            min = min.min(hoehen.iter().filter(|x| **x < 0).sum());
        } else {
            max = max.max(hoehen.iter().copied().max().unwrap_or(0));
            min = min.min(hoehen.iter().copied().min().unwrap_or(0));
        }
    }
    erg.skala = skala(min, max);

    // Summen (Kopien bei mehreren Schlagwörtern zählen nur einmal).
    let alle: Vec<&Eintrag> = eintraege.iter().filter(|e| !e.kopie).collect();
    let zeitraum_titel = format!(
        "vom {} bis {}",
        datum::anzeigen(g.spanne.von),
        datum::anzeigen(g.spanne.bis)
    );
    let anzahl: HashSet<i64> = eintraege.iter().map(|e| e.umsatz_id).collect();
    let eigene_summe = |art: &'static str, titel: String, teil: &[&Eintrag], sicht: Sicht| {
        let name = r.name.mit_art(art);
        let summe: Cent = teil.iter().map(|e| e.betrag).sum();
        KennzahlAnzeige {
            schluessel: name.text(),
            titel,
            betrag: summe.into(),
            rechenweg: rechenweg(teil, sicht, ctx),
            untertitel: r.vorlaeufig(&name).then(|| "vorläufig".to_string()),
        }
    };
    let einnahmen: Vec<&Eintrag> = alle.iter().copied().filter(|e| e.ist_einnahme()).collect();
    let ausgaben: Vec<&Eintrag> = alle
        .iter()
        .copied()
        .filter(|e| !e.ist_einnahme() && e.betrag != Cent::NULL)
        .collect();
    let richtung = |einnahme: bool| -> KennzahlAnzeige {
        match &auswahl.summen {
            Some((e, a)) => {
                let mut k = if einnahme { e.clone() } else { a.clone() };
                if r.vorlaeufig(&r.name) {
                    k.untertitel = Some("vorläufig".into());
                }
                k
            }
            None => {
                let teil = if einnahme { &einnahmen } else { &ausgaben };
                eigene_summe(
                    if einnahme { "einnahmen" } else { "ausgaben" },
                    format!(
                        "{} {zeitraum_titel} · {}",
                        if einnahme { "Einnahmen" } else { "Ausgaben" },
                        anzahl_text(
                            teil.iter()
                                .map(|e| e.umsatz_id)
                                .collect::<HashSet<_>>()
                                .len()
                        )
                    ),
                    teil,
                    Sicht::Kategorie,
                )
            }
        }
    };
    let ueberschuss = || {
        let e = richtung(true);
        let aus = richtung(false);
        let name = r.name.mit_art("ueberschuss");
        // Dieselbe Rechenstelle wie Monatsblatt und Start (`rechnen::ueberschuss`).
        let mut k = rechenstelle::ueberschuss_aus(
            name.text(),
            format!("Überschuss {zeitraum_titel}"),
            &e.betrag,
            &aus.betrag,
        );
        k.untertitel = r.vorlaeufig(&name).then(|| "vorläufig".to_string());
        k
    };
    match a.kennzahl {
        Kennzahl::Ausgaben => erg.summe = Some(richtung(false)),
        Kennzahl::Einnahmen => erg.summe = Some(richtung(true)),
        Kennzahl::Ueberschuss => erg.summe = Some(ueberschuss()),
        Kennzahl::EinnahmenAusgaben => {
            erg.weitere = vec![richtung(true), richtung(false), ueberschuss()];
        }
        Kennzahl::Barabhebungen => {
            erg.summe = Some(eigene_summe(
                "barabhebungen",
                format!(
                    "Barabhebungen {zeitraum_titel} · {}",
                    anzahl_text(anzahl.len())
                ),
                &alle,
                Sicht::Konto,
            ))
        }
        Kennzahl::Kontostand => {}
    }

    if eintraege.is_empty() && nach_sw && ctx.schlagwoerter.ist_leer() {
        erg.leer = Some("Noch trägt keine Buchung ein Schlagwort.".into());
    } else if eintraege.is_empty() {
        erg.leer = Some(format!(
            "Für {} gibt es keine passenden {}.",
            g.spanne.text,
            match a.kennzahl {
                Kennzahl::Ueberschuss | Kennzahl::EinnahmenAusgaben => "Einnahmen oder Ausgaben",
                k => k.text(),
            }
        ));
    }
    // Buchungen ohne Kategorie ehrlich nennen.
    if matches!(a.gruppe, Gruppe::Kategorie | Gruppe::Unterkategorie) {
        let ohne: Vec<&Eintrag> = eintraege
            .iter()
            .filter(|e| e.kategorie_id.is_none() && !e.kopie)
            .collect();
        if !ohne.is_empty() {
            let summe: Cent = ohne.iter().map(|e| e.betrag).sum();
            // Geld › Buchungen zeigt einen Monat: Sprung in den neuesten Monat mit solchen Buchungen.
            let mut monate: Vec<Monat> = ohne.iter().map(|e| Monat::von(e.datum)).collect();
            monate.sort();
            monate.dedup();
            let neuester = *monate.last().expect("nicht leer");
            hinweise.push(Hinweis {
                kennung: None,
                text: format!(
                    "{} ohne Kategorie ({}){}.",
                    anzahl_text(
                        ohne.iter()
                            .map(|e| e.umsatz_id)
                            .collect::<HashSet<_>>()
                            .len()
                    ),
                    summe.anzeigen(),
                    if monate.len() > 1 {
                        format!(" in {} Monaten", monate.len())
                    } else {
                        String::new()
                    }
                ),
                ton: "info".into(),
                sprung: Some(HinweisSprung {
                    text: if monate.len() > 1 {
                        format!("Zuordnen ({}) →", neuester.titel())
                    } else {
                        "Zuordnen →".into()
                    },
                    monat: neuester.text(),
                    kategorie: "ohne".into(),
                }),
            });
        }
    }
    erg.untertitel = untertitel(g, ctx, Some(anzahl.len()));
    erg.spalten = spalten;
    erg.reihen = reihen;
    Ok((erg, eintraege))
}

// ── Vorjahr (Schritt 8 · S) ─────────────────────────────────────────────────

/// Schlüssel einer Spalte ein Jahr früher: „monat:2026-11“ → „monat:2025-11“, eine Woche → dieselbe
/// Kalenderwoche des Vorjahrs (KW 53 gibt es nicht in jedem Jahr → `None`), sonst unverändert.
fn spalte_im_vorjahr(schluessel: &str) -> Option<String> {
    if let Some(m) = schluessel.strip_prefix("monat:").and_then(Monat::lesen) {
        return Some(format!("monat:{}", m.plus(-12).text()));
    }
    if let Some(montag) = schluessel.strip_prefix("woche:").and_then(datum::lesen) {
        let (jahr, woche, _) = montag.to_iso_week_date();
        return time::Date::from_iso_week_date(jahr - 1, woche, time::Weekday::Monday)
            .ok()
            .map(|d| format!("woche:{}", datum::iso(d)));
    }
    Some(schluessel.to_string())
}

pub(super) fn differenz(aktuell: &Wert, vorjahr: &Wert) -> KennzahlAnzeige {
    let jetzt = Cent::new(aktuell.kennzahl.betrag.cent);
    let vorher = Cent::new(vorjahr.kennzahl.betrag.cent);
    KennzahlAnzeige {
        schluessel: format!("{}|vorjahr=differenz", aktuell.kennzahl.schluessel),
        titel: format!("Differenz zum Vorjahr · {}", aktuell.kennzahl.titel),
        betrag: (jetzt - vorher).into(),
        rechenweg: vec![
            zeile(aktuell.kennzahl.titel.clone(), jetzt),
            zeile(format!("minus {}", vorjahr.kennzahl.titel), -vorher),
        ],
        untertitel: (aktuell.vorlaeufig || vorjahr.vorlaeufig).then(|| "vorläufig".to_string()),
    }
}

fn als_wert(k: &KennzahlAnzeige) -> Wert {
    Wert {
        kennzahl: k.clone(),
        hoehe: k.betrag.cent,
        anteil: None,
        anzahl: 0,
        anzahl_text: String::new(),
        vorlaeufig: k
            .untertitel
            .as_deref()
            .is_some_and(|u| u.starts_with("vorläufig")),
    }
}

/// Hängt an ein fertiges Ergebnis die Reihen des Vorjahrs, die Differenzen je Wert und die Summen
/// an. Gerechnet wird mit denselben Funktionen wie der Zeitraum selbst – nur ein Jahr früher.
fn vorjahr_anhaengen(
    h: &Haushalt,
    r: &Rechner,
    beginn: Option<Tag>,
    erg: &mut AuswertungErgebnis,
    hinweise: &mut Vec<Hinweis>,
) -> Ergebnis<()> {
    let g = r.g;
    let a = &g.abfrage;
    let spanne = abfrage::vorjahr_spanne(&g.spanne);
    let mut g_vj = g.clone();
    g_vj.spanne = spanne.clone();
    g_vj.abfrage.vorjahr = false;
    let r_vj = Rechner {
        g: &g_vj,
        ctx: r.ctx,
        heute: r.heute,
        name: Name::aus(&g_vj, r.art()),
        konten: r.konten.clone(),
    };
    let mut nebenbei = Vec::new();
    let (erg_vj, eintraege_vj) = if a.kennzahl == Kennzahl::Kontostand {
        (kontostand(h, &r_vj, beginn, &mut nebenbei)?, Vec::new())
    } else {
        buchungswerte(h, &r_vj, beginn, &mut nebenbei)?
    };
    // Daten gibt es erst ab dem Tag nach dem Anfangssaldo (oder einer früheren Buchung).
    let hat_daten = !eintraege_vj.is_empty()
        || beginn.is_none_or(|b| {
            if a.kennzahl == Kennzahl::Kontostand {
                b <= spanne.bis
            } else {
                b < spanne.bis
            }
        });
    let vorjahr_titel = |w: &mut Wert| {
        w.kennzahl.titel = format!("Vorjahr · {}", w.kennzahl.titel);
        w.anteil = None;
    };

    let basis: Vec<Reihe> = erg.reihen.clone();
    let mut neue_reihen: Vec<Reihe> = Vec::new();
    let mut differenzen = Vec::new();
    let zeitlich = a.gruppe.ist_zeit() || a.kennzahl == Kennzahl::Kontostand;
    // Nicht zeitlich: die Posten des Vorjahrs in die Spalten des Zeitraums (sonst „Übrige“).
    let uebrige = erg
        .spalten
        .iter()
        .find(|s| s.schluessel.starts_with("uebrige:"))
        .map(|s| s.schluessel.clone());
    let mut nicht_gezeigt: Vec<&Eintrag> = Vec::new();
    let mut ziel_vj: Vec<(String, &Eintrag)> = Vec::new();
    if !zeitlich {
        for e in &eintraege_vj {
            let grund = e.ursprung.clone().unwrap_or_else(|| e.spalte.clone());
            if erg.spalten.iter().any(|s| s.schluessel == grund) {
                ziel_vj.push((grund, e));
            } else if let Some(u) = &uebrige {
                ziel_vj.push((u.clone(), e));
            } else if !e.kopie {
                nicht_gezeigt.push(e);
            }
        }
    }
    for b in &basis {
        let mut werte = Vec::new();
        let mut diff = Vec::new();
        for (i, s) in erg.spalten.iter().enumerate() {
            let w_vj: Option<Wert> = if zeitlich {
                spalte_im_vorjahr(&s.schluessel)
                    .and_then(|k| erg_vj.spalten.iter().position(|x| x.schluessel == k))
                    .and_then(|j| {
                        erg_vj
                            .reihen
                            .iter()
                            .find(|x| x.schluessel == b.schluessel)
                            .and_then(|x| x.werte[j].clone())
                    })
            } else if hat_daten {
                let teil: Vec<&Eintrag> = ziel_vj
                    .iter()
                    .filter(|(k, e)| *k == s.schluessel && e.reihe == b.schluessel)
                    .map(|(_, e)| *e)
                    .collect();
                Some(r_vj.wert(
                    &teil,
                    &[&s.schluessel, &b.schluessel],
                    format!("{} · {} · {}", spanne.text, s.text, a.kennzahl.text()),
                ))
            } else {
                None
            };
            let w_vj = w_vj.map(|mut w| {
                vorjahr_titel(&mut w);
                w
            });
            diff.push(match (b.werte.get(i).cloned().flatten(), &w_vj) {
                (Some(jetzt), Some(vorher)) => Some(differenz(&jetzt, vorher)),
                _ => None,
            });
            werte.push(w_vj);
        }
        differenzen.push(DifferenzReihe {
            reihe: b.schluessel.clone(),
            werte: diff,
        });
        neue_reihen.push(b.clone());
        neue_reihen.push(Reihe {
            schluessel: format!("vorjahr:{}", b.schluessel),
            name: if basis.len() == 1 {
                format!("Vorjahr ({})", spanne.text)
            } else {
                format!("{} · Vorjahr", b.name)
            },
            farbe: b.farbe,
            art: "vorjahr".into(),
            werte,
        });
    }
    erg.reihen = neue_reihen;

    // Summen: Vorjahr und Differenz je Summe des Zeitraums.
    let mut summen = Vec::new();
    if hat_daten {
        let jetzt: Vec<KennzahlAnzeige> = if erg.weitere.is_empty() {
            erg.summe.clone().into_iter().collect()
        } else {
            erg.weitere.clone()
        };
        let vorher: Vec<KennzahlAnzeige> = if erg_vj.weitere.is_empty() {
            erg_vj.summe.clone().into_iter().collect()
        } else {
            erg_vj.weitere.clone()
        };
        for (j, v) in jetzt.iter().zip(&vorher) {
            let mut wv = als_wert(v);
            vorjahr_titel(&mut wv);
            summen.push(wv.kennzahl.clone());
            summen.push(differenz(&als_wert(j), &wv));
        }
    } else {
        let ab = beginn
            .map(|b| {
                format!(
                    " – die Konten beginnen mit dem Anfangssaldo vom {}",
                    datum::anzeigen(b)
                )
            })
            .unwrap_or_default();
        hinweise.push(Hinweis {
            kennung: None,
            text: format!(
                "Für das Vorjahr ({}) gibt es noch keine Daten{ab}. Die Vorjahreswerte bleiben leer.",
                spanne.text
            ),
            ton: "info".into(),
            sprung: None,
        });
    }
    if !nicht_gezeigt.is_empty() {
        let summe: Cent = nicht_gezeigt.iter().map(|e| e.betrag).sum();
        hinweise.push(Hinweis {
            kennung: None,
            text: format!(
                "Im Vorjahr außerdem {} ({}) in Gruppen, die es im Zeitraum nicht gibt – sie stehen nur in der Vorjahressumme.",
                anzahl_text(nicht_gezeigt.iter().map(|e| e.umsatz_id).collect::<HashSet<_>>().len()),
                summe.anzeigen()
            ),
            ton: "info".into(),
            sprung: None,
        });
    }
    // Achse über beide Jahre.
    let (mut min, mut max) = (0i64, 0i64);
    for w in erg.reihen.iter().flat_map(|r| r.werte.iter().flatten()) {
        min = min.min(w.hoehe);
        max = max.max(w.hoehe);
    }
    erg.skala = skala(min, max);
    erg.vorjahr = Some(Vorjahr {
        titel: format!("Vorjahr: {}", spanne.text),
        erklaerung: match a.kennzahl {
            Kennzahl::Ausgaben | Kennzahl::Barabhebungen => {
                "Differenz = Zeitraum minus Vorjahr. Bei Ausgaben heißt Minus: mehr ausgegeben als im Vorjahr."
            }
            Kennzahl::Kontostand => "Differenz = Stand minus Stand ein Jahr früher.",
            _ => "Differenz = Zeitraum minus Vorjahr. Plus heißt: mehr als im Vorjahr.",
        }
        .into(),
        differenzen,
        summen,
    });
    Ok(())
}

/// Kontostand eines Kontos am Stichtag in Euro (Fremdwährung umgerechnet, ohne Kurs `None`).
fn stand_in_euro(
    h: &Haushalt,
    konto: &KontoInfo,
    stichtag: Tag,
    heute: Tag,
) -> Ergebnis<Option<KennzahlAnzeige>> {
    let mut k = if konto.waehrung == "EUR" {
        rechenstelle::kontostand(h, konto.id, stichtag)?
    } else {
        match rechenstelle::euro_gegenwert(h, konto.id, stichtag)? {
            Some(k) => k,
            None => return Ok(None),
        }
    };
    if stichtag != heute {
        k.schluessel = format!("{}:{}", k.schluessel, datum::iso(stichtag));
    }
    k.titel = format!("{} am {}", konto.name, datum::anzeigen(stichtag));
    Ok(Some(k))
}

fn kontostand(
    h: &Haushalt,
    r: &Rechner,
    beginn: Option<Tag>,
    hinweise: &mut Vec<Hinweis>,
) -> Ergebnis<AuswertungErgebnis> {
    let g = r.g;
    let ctx = r.ctx;
    let a = &g.abfrage;
    let heute = r.heute;
    let mut erg = grundgeruest(g);
    let konten: Vec<&KontoInfo> = r.konten.iter().filter_map(|k| ctx.konto(*k)).collect();
    let ende = g.spanne.bis.min(heute).max(g.spanne.von);

    // Spalten: Zeitabschnitte (Stand am Ende), sonst Konten oder ein einziger Stand.
    let (spalten, stichtage): (Vec<Spalte>, Vec<Tag>) = if a.gruppe.ist_zeit() {
        let s = zeitspalten(a.gruppe, &g.spanne, beginn, heute);
        let t = s
            .iter()
            .map(|sp| abschnitt(&sp.schluessel).map_or(ende, |(_, bis)| bis.min(ende)))
            .collect();
        (s, t)
    } else if a.gruppe == Gruppe::Konto {
        let s: Vec<Spalte> = konten
            .iter()
            .enumerate()
            .map(|(i, k)| Spalte {
                schluessel: format!("konto:{}", k.id),
                text: k.name.clone(),
                kurz: k.name.clone(),
                farbe: (i % 7) as u8,
                unter: Vec::new(),
                laeuft: false,
            })
            .collect();
        let t = vec![ende; s.len()];
        (s, t)
    } else {
        (
            vec![Spalte {
                schluessel: "gesamt".into(),
                text: format!("Stand am {}", datum::anzeigen(ende)),
                kurz: datum::anzeigen(ende),
                farbe: 0,
                unter: Vec::new(),
                laeuft: false,
            }],
            vec![ende],
        )
    };

    let vorlaeufig = |ids: &[i64], tag: Tag| !ohne_nachweis(ctx, ids, tag).is_empty();
    let als_wert = |k: KennzahlAnzeige, ids: &[i64], tag: Tag| {
        let v = vorlaeufig(ids, tag);
        let mut k = k;
        if v {
            k.untertitel = Some("vorläufig".into());
        }
        Wert {
            hoehe: k.betrag.cent,
            kennzahl: k,
            anteil: None,
            anzahl: 0,
            anzahl_text: String::new(),
            vorlaeufig: v,
        }
    };
    let ohne_kurs = std::cell::RefCell::new(Vec::<String>::new());
    let einzeln = |konto: &KontoInfo, tag: Tag| -> Ergebnis<Option<Wert>> {
        if konto.anfang.is_some_and(|an| an > tag) {
            return Ok(None);
        }
        Ok(match stand_in_euro(h, konto, tag, heute)? {
            Some(k) => Some(als_wert(k, &[konto.id], tag)),
            None => {
                let mut l = ohne_kurs.borrow_mut();
                if !l.contains(&konto.name) {
                    l.push(konto.name.clone());
                }
                None
            }
        })
    };
    let alle_ids: Vec<i64> = konten.iter().map(|k| k.id).collect();
    let gesamt = |tag: Tag| -> Ergebnis<Option<Wert>> {
        if let Some(k) = a.konto {
            return einzeln(ctx.konto(k).expect("geprüft"), tag);
        }
        if beginn.is_some_and(|b| b > tag) {
            return Ok(None);
        }
        let mut k = rechenstelle::auf_allen_konten(h, tag)?;
        if tag != heute {
            k.schluessel = format!("{}:{}", k.schluessel, datum::iso(tag));
        }
        k.titel = format!("Auf allen Konten am {}", datum::anzeigen(tag));
        let unter = k.untertitel.take();
        let mut w = als_wert(k, &alle_ids, tag);
        if let Some(u) = unter {
            w.kennzahl.untertitel = Some(match w.kennzahl.untertitel {
                Some(v) => format!("{v} · {u}"),
                None => u,
            });
        }
        Ok(Some(w))
    };

    let mut reihen = Vec::new();
    if a.aufteilung == Some(Gruppe::Konto) {
        for (i, konto) in konten.iter().enumerate() {
            let mut werte = Vec::new();
            for tag in &stichtage {
                werte.push(einzeln(konto, *tag)?);
            }
            reihen.push(Reihe {
                schluessel: format!("konto:{}", konto.id),
                name: konto.name.clone(),
                farbe: (i % 7) as u8,
                art: "neutral".into(),
                werte,
            });
        }
    } else {
        let mut werte = Vec::new();
        for (i, tag) in stichtage.iter().enumerate() {
            werte.push(if a.gruppe == Gruppe::Konto {
                einzeln(konten[i], *tag)?
            } else {
                gesamt(*tag)?
            });
        }
        reihen.push(Reihe {
            schluessel: "wert".into(),
            name: "Kontostand".into(),
            farbe: 2,
            art: "neutral".into(),
            werte,
        });
    }
    erg.summe = gesamt(ende)?.map(|w| w.kennzahl);
    let (mut min, mut max) = (0i64, 0i64);
    for w in reihen.iter().flat_map(|r| r.werte.iter().flatten()) {
        min = min.min(w.hoehe);
        max = max.max(w.hoehe);
    }
    erg.skala = skala(min, max);
    if spalten.is_empty() || reihen.iter().all(|r| r.werte.iter().all(Option::is_none)) {
        erg.leer = Some(format!(
            "Für {} gibt es noch keinen Kontostand.",
            g.spanne.text
        ));
    }
    let ohne_kurs = ohne_kurs.into_inner();
    if !ohne_kurs.is_empty() {
        hinweise.push(Hinweis {
            kennung: None,
            text: format!("Ohne Kurs nicht umgerechnet: {}.", ohne_kurs.join(", ")),
            ton: "info".into(),
            sprung: None,
        });
    }
    erg.untertitel = untertitel(g, ctx, None);
    erg.spalten = spalten;
    erg.reihen = reihen;
    Ok(erg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achse_mit_schoenen_schritten() {
        let s = skala(0, 123_456);
        assert_eq!(s.min, 0);
        assert_eq!(s.max, 150_000);
        let texte: Vec<&str> = s.striche.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(texte, ["0 €", "500 €", "1.000 €", "1.500 €"]);
        let s = skala(-31_822, 80_000);
        assert!(s.min < 0 && s.striche.iter().any(|x| x.cent == 0));
        assert_eq!(s.striche.first().map(|x| x.text.as_str()), Some("−500 €"));
        assert_eq!(skala(0, 0).striche.len(), 1);
    }

    #[test]
    fn anteile_gerundet() {
        assert_eq!(anteil_text(1, 3).as_deref(), Some("33 %"));
        assert_eq!(anteil_text(1, 1000).as_deref(), Some("unter 1 %"));
        assert_eq!(anteil_text(5, 10).as_deref(), Some("50 %"));
        assert_eq!(anteil_text(5, 0), None);
    }
}
