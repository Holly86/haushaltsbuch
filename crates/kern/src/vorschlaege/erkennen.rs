//! Die Regeln hinter den Vorschlägen – ohne Datenbank, ohne KI, ohne „heute“.
//!
//! Eingabe sind alle Buchungen mit ihrer Kategorie und dem, was schon an ihnen hängt (Vertrag,
//! Planposten, Gegenstand). Ausgabe sind Funde: „dahinter steckt vermutlich ein Vertrag“,
//! „regelmäßig, aber noch nicht im Plan“ oder „ein Kauf mit Garantie-Bedeutung“.
//!
//! Rhythmus und Beträge kommen allein aus den Buchungen. Gerechnet wird nur, was dort steht:
//! der letzte Betrag, der kleinste und größte, die Abstände in Tagen.

use crate::datum::Tag;
use crate::geld::Cent;
use crate::plan::Rhythmus;
use crate::plan::kalender::Monat;
use crate::suche::normalisieren;
use crate::vertraege::Art as VertragArt;
use std::collections::{BTreeMap, HashSet};

/// Eine Buchung mit allem, was die Regeln brauchen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zeile {
    pub id: i64,
    pub konto_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    pub mandat: String,
    pub glaeubiger: String,
    pub iban: String,
    pub kategorie_id: Option<i64>,
    /// Kennung der Kategorie (z. B. `versicherungen.kfz`), leer bei eigenen Kategorien.
    pub kennung: String,
    /// Kennung der Hauptkategorie, leer wenn keine.
    pub eltern_kennung: String,
    /// „Versicherungen › Kfz-Versicherung“
    pub kategorie_pfad: String,
    pub vorgemerkt: bool,
    /// Zwischen eigenen Konten – nie ein Vorschlag.
    pub umbuchung: bool,
    /// Gehört schon zu einem Vertrag.
    pub vertrag: bool,
    /// Erfüllt schon einen Termin dieses Planpostens.
    pub planposten: Option<i64>,
    /// Ist schon die Zahlung eines Gegenstands.
    pub kauf: bool,
}

impl Zeile {
    /// Leere Zeile an einem Tag (für Tests und als Ausgangspunkt).
    pub fn leer(datum: Tag) -> Zeile {
        Zeile {
            id: 0,
            konto_id: 0,
            datum,
            betrag: Cent::NULL,
            gegenpartei: String::new(),
            zweck: String::new(),
            mandat: String::new(),
            glaeubiger: String::new(),
            iban: String::new(),
            kategorie_id: None,
            kennung: String::new(),
            eltern_kennung: String::new(),
            kategorie_pfad: String::new(),
            vorgemerkt: false,
            umbuchung: false,
            vertrag: false,
            planposten: None,
            kauf: false,
        }
    }

    fn ist_eingang(&self) -> bool {
        !self.betrag.ist_negativ()
    }
}

/// Was die Regeln einstellen lässt (Standardwerte siehe `einstellungen.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regeln {
    pub vertrag: bool,
    pub planposten: bool,
    pub besitz: bool,
    /// So viele Zahlungen im gleichen Abstand braucht ein wiederkehrender Fund (mindestens 2).
    pub mindestens: usize,
    /// Ab diesem Betrag ist ein Kauf ein möglicher Gegenstand für Besitz.
    pub besitz_ab: Cent,
    /// Kategorien mit einem Budget im Plan: Was dort anfällt, braucht keinen eigenen Planposten.
    pub budget_kategorien: HashSet<i64>,
    /// Regelmäßige Umbuchungen zwischen eigenen Konten vorschlagen.
    pub umbuchung: bool,
}

impl Default for Regeln {
    fn default() -> Self {
        Regeln {
            vertrag: true,
            planposten: true,
            besitz: true,
            mindestens: 2,
            besitz_ab: Cent::new(15_000),
            budget_kategorien: HashSet::new(),
            umbuchung: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FundArt {
    Vertrag,
    Planposten,
    Besitz,
    /// Regelmäßige Umbuchung zwischen eigenen Konten (Schritt 7 · U).
    Umbuchung,
}

impl FundArt {
    pub fn kennung(self) -> &'static str {
        match self {
            FundArt::Vertrag => "vertrag",
            FundArt::Planposten => "planposten",
            FundArt::Besitz => "besitz",
            FundArt::Umbuchung => "umbuchung",
        }
    }
}

/// Ein Fund mit den Tatsachen aus den Buchungen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fund {
    pub art: FundArt,
    /// Woran die Zahlungen zusammengehören (Gläubiger-ID und Mandat, sonst der Name).
    /// Gleiche Herkunft = gleiche Gegenpartei; ein „Nein“ gilt für sie auf allen Konten.
    pub herkunft: String,
    pub konto_id: i64,
    /// Gegenpartei der jüngsten Buchung, wie sie im Auszug steht.
    pub gegenpartei: String,
    pub zweck: String,
    /// Die Buchungen, aus denen der Fund stammt, älteste zuerst.
    pub umsaetze: Vec<i64>,
    /// Betrag der jüngsten Buchung (immer positiv).
    pub betrag: Cent,
    pub kleinster: Cent,
    pub groesster: Cent,
    pub einnahme: bool,
    /// `None`: aus einer einzelnen Buchung ohne Hinweis auf den Abstand.
    pub rhythmus: Option<Rhythmus>,
    /// Woher der Rhythmus stammt: aus den Abständen (`true`) oder aus dem Text (`false`).
    pub rhythmus_aus_abstand: bool,
    pub erste: Tag,
    pub letzte: Tag,
    /// Nächste Zahlung, wenn es im gleichen Rhythmus weitergeht.
    pub naechste: Option<Tag>,
    pub kategorie_id: Option<i64>,
    pub kategorie_pfad: String,
    /// Kennung der Kategorie (z. B. `wohnen.miete`), leer bei eigenen Kategorien oder ohne.
    pub kennung: String,
    pub vertrag_art: VertragArt,
    pub gehalt: bool,
    pub glaeubiger: String,
    pub mandat: String,
    pub iban: String,
    /// Ein vorhandener Planposten, den diese Zahlungen schon erfüllen.
    pub planposten_id: Option<i64>,
    /// Nur bei Umbuchungen: das Konto, auf dem das Geld ankommt; `None` = eigenes Konto außerhalb
    /// des Programms (Depot, weitere eigene IBAN, eigene Person).
    pub gegenkonto_id: Option<i64>,
    /// Nur bei Umbuchungen: wie viele Umbuchungen die Reihe hat (ein Paar zählt einmal).
    pub umbuchungen: usize,
    /// Schritt 7 · V: Der Betrag hat sich einmal geändert – (Betrag vorher, erste Zahlung mit dem
    /// neuen Betrag). Nur bei genau zwei gleichbleibenden Stufen (z. B. Mieterhöhung).
    pub aenderung: Option<(Cent, Tag)>,
    /// Schritt 7 · V: Gleiche Gegenpartei (gleiche Herkunft) auch auf anderen Konten – als ein
    /// Vorschlag zusammengefasst. Eine Antwort gilt für alle (siehe `vorschlaege::funde`).
    pub doppelt: Vec<Doppelt>,
}

/// Dieselbe Gegenpartei auf einem weiteren Konto (Schritt 7 · V).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doppelt {
    pub konto_id: i64,
    pub umsaetze: Vec<i64>,
    pub betrag: Cent,
    pub letzte: Tag,
}

impl Fund {
    /// Schlüssel der Aufgabe in „Zu erledigen“ – je Art, Konto und Gegenpartei einer.
    pub fn schluessel(&self) -> String {
        match self.art {
            FundArt::Besitz => format!(
                "vorschlaege.besitz:umsatz:{}",
                self.umsaetze.last().copied().unwrap_or_default()
            ),
            art => format!(
                "vorschlaege.{}:{}:{}",
                art.kennung(),
                self.konto_id,
                self.herkunft
            ),
        }
    }

    pub fn anzahl(&self) -> usize {
        self.umsaetze.len()
    }

    pub fn schwankt(&self) -> bool {
        self.kleinster != self.groesster
    }
}

/// Woran gehören Zahlungen zusammen? Gläubiger-ID (mit Mandat) zuerst, dann das Mandat,
/// sonst der Name der Gegenpartei ohne Ziffern (Monat, Rechnungsnummer). Leer = nicht erkennbar.
pub fn herkunft(z: &Zeile) -> Option<String> {
    let g = z.glaeubiger.trim().to_lowercase();
    let m = z.mandat.trim().to_lowercase();
    if !g.is_empty() {
        return Some(format!("g:{g}|{m}"));
    }
    if !m.is_empty() {
        return Some(format!("m:{m}"));
    }
    let name = name_normal(&z.gegenpartei);
    (name.chars().count() >= 3).then(|| format!("n:{name}"))
}

/// Name zum Vergleichen: klein, ohne Umlaute, nur Buchstaben und einzelne Leerzeichen.
pub fn name_normal(text: &str) -> String {
    normalisieren(text)
        .chars()
        .map(|c| if c.is_alphabetic() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Abstand regelmäßiger Zahlungen aus dem Abstand in Tagen; `None` = unregelmäßig.
/// Gleiche Spannen wie der Wächter (ein Monat 25–35 Tage usw.).
pub fn rhythmus_aus_tagen(tage: i64) -> Option<Rhythmus> {
    match tage {
        25..=35 => Some(Rhythmus::Monatlich),
        80..=100 => Some(Rhythmus::Vierteljaehrlich),
        170..=195 => Some(Rhythmus::Halbjaehrlich),
        350..=380 => Some(Rhythmus::Jaehrlich),
        _ => None,
    }
}

/// Rhythmus aus dem Text einer einzelnen Buchung („Jahresbeitrag“, „Beitrag 10/2026“).
pub fn rhythmus_aus_text(text: &str) -> Option<Rhythmus> {
    let t = normalisieren(text);
    let hat = |w: &str| t.contains(w);
    if hat("halbjaehr") {
        Some(Rhythmus::Halbjaehrlich)
    } else if hat("vierteljaehr") || hat("quartal") {
        Some(Rhythmus::Vierteljaehrlich)
    } else if hat("jaehrlich") || hat("jahresbeitrag") || hat("jahresabo") || hat("jahresrate") {
        Some(Rhythmus::Jaehrlich)
    } else if hat("monatlich") || hat("monatsbeitrag") || monat_im_text(&t) {
        Some(Rhythmus::Monatlich)
    } else {
        None
    }
}

/// „10/2026“ oder „10.2026“ im Text: so schreiben Anbieter den Monat einer Monatszahlung.
fn monat_im_text(t: &str) -> bool {
    let z: Vec<char> = t.chars().collect();
    z.windows(7).any(|w| {
        w[0].is_ascii_digit()
            && w[1].is_ascii_digit()
            && (w[2] == '/' || w[2] == '.')
            && w[3..7].iter().all(char::is_ascii_digit)
            && matches!((w[0], w[1]), ('0', '1'..='9') | ('1', '0'..='2'))
    })
}

/// Steht im Text, dass sich die Zahlung wiederholt (Lastschrift, Dauerauftrag, Beitrag …)?
pub fn wiederkehrend_im_text(text: &str) -> bool {
    let t = normalisieren(text);
    [
        "wiederkehrend",
        "wiederholend",
        "dauerauftrag",
        "lastschrift",
        "beitrag",
        "abschlag",
        "monatlich",
        "jaehrlich",
        "rate ",
        "kreditrate",
        "miete",
        "abo",
    ]
    .iter()
    .any(|w| t.contains(w))
        || monat_im_text(&t)
}

/// Wörter, die für einen Vertrag sprechen, mit der Art des Vertrags.
/// `true` = das Wort muss ein ganzes Wort sein (zu kurz für „beginnt mit“).
const VERTRAGSWOERTER: &[(&str, bool, VertragArt)] = &[
    ("versicherung", false, VertragArt::Versicherung),
    ("versich", false, VertragArt::Versicherung),
    ("police", false, VertragArt::Versicherung),
    ("krankenkasse", false, VertragArt::Versicherung),
    ("haftpflicht", false, VertragArt::Versicherung),
    ("kredit", false, VertragArt::Kredit),
    ("darlehen", false, VertragArt::Kredit),
    ("finanzierung", false, VertragArt::Kredit),
    ("leasing", false, VertragArt::Kredit),
    ("ratenkauf", false, VertragArt::Ratenkauf),
    ("abo", true, VertragArt::Abo),
    ("abonnement", false, VertragArt::Abo),
    ("streaming", false, VertragArt::Abo),
    ("zeitung", false, VertragArt::Abo),
    ("mitglied", false, VertragArt::Abo),
    ("verein", false, VertragArt::Abo),
    ("fitness", false, VertragArt::Abo),
    ("telefon", false, VertragArt::Abo),
    ("mobilfunk", false, VertragArt::Abo),
    ("handy", false, VertragArt::Abo),
    ("internet", false, VertragArt::Abo),
    ("dsl", true, VertragArt::Abo),
    ("rundfunk", false, VertragArt::Abo),
    ("miete", false, VertragArt::Sonstiges),
    ("hausverwaltung", false, VertragArt::Sonstiges),
    ("wohnungsbau", false, VertragArt::Sonstiges),
    ("stadtwerke", false, VertragArt::Sonstiges),
    ("strom", false, VertragArt::Sonstiges),
    ("gas", true, VertragArt::Sonstiges),
    ("erdgas", false, VertragArt::Sonstiges),
    ("energie", false, VertragArt::Sonstiges),
    ("fernwaerme", false, VertragArt::Sonstiges),
    ("wasser", false, VertragArt::Sonstiges),
];

fn woerter(text: &str) -> Vec<String> {
    name_normal(text)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Vertragsart aus Wörtern eines Textes (Kategoriename, Gegenpartei, Zweck).
fn art_aus_woertern(text: &str) -> Option<VertragArt> {
    let w = woerter(text);
    VERTRAGSWOERTER.iter().find_map(|(wort, ganz, art)| {
        w.iter()
            .any(|x| {
                if *ganz {
                    x == wort
                } else {
                    x.starts_with(wort) || (wort.len() >= 5 && x.contains(wort))
                }
            })
            .then_some(*art)
    })
}

/// Vertragsart aus der Kategorie (feste Kennungen zuerst, dann der Name eigener Kategorien).
pub fn art_aus_kategorie(z: &Zeile) -> Option<VertragArt> {
    let k = z.kennung.as_str();
    let e = z.eltern_kennung.as_str();
    let ist = |kennung: &str| k == kennung || e == kennung;
    if ist("versicherungen") {
        return Some(VertragArt::Versicherung);
    }
    if ist("kredite") {
        return Some(VertragArt::Kredit);
    }
    if ist("abos") || k == "freizeit.sport_verein" {
        return Some(VertragArt::Abo);
    }
    if k == "wohnen.miete" || k == "wohnen.nebenkosten" || ist("energie") {
        return Some(VertragArt::Sonstiges);
    }
    if !k.is_empty() {
        // Standardkategorien ohne Vertragsbezug (Lebensmittel, Kinder …) zählen nicht.
        return None;
    }
    art_aus_woertern(&z.kategorie_pfad)
}

/// Vertragsart aus Gegenpartei und Verwendungszweck.
pub fn art_aus_text(z: &Zeile) -> Option<VertragArt> {
    art_aus_woertern(&format!("{} {}", z.gegenpartei, z.zweck))
}

/// Kategorien für wechselnde Ausgaben: Einkäufe, Tanken, Bargeld. Hier steckt kein Vertrag und
/// kein fester Planposten dahinter (dafür gibt es Budgets).
fn wechselnd(z: &Zeile) -> bool {
    const PRAEFIXE: &[&str] = &[
        "lebensmittel",
        "bargeld",
        "umbuchung",
        "haushalt.drogerie",
        "mobilitaet.tanken",
        "freizeit.restaurant",
        "freizeit.ausfluege",
        "persoenliches.kleidung",
        "gesundheit.apotheke",
    ];
    PRAEFIXE.iter().any(|p| {
        z.kennung == *p || z.kennung.starts_with(&format!("{p}.")) || z.eltern_kennung == *p
    })
}

/// Einkommen (Gehalt, Kindergeld, Unterhalt): Ein regelmäßiger Eingang gehört in den Plan.
/// Rückgabe: `Some(true)` = Gehalt.
fn einkommen(z: &Zeile) -> Option<bool> {
    let ist = |kennung: &str| z.kennung == kennung || z.eltern_kennung == kennung;
    if ist("gehalt") {
        return Some(true);
    }
    if ist("kindergeld") || ist("unterhalt") {
        return Some(false);
    }
    let w = woerter(&format!("{} {}", z.gegenpartei, z.zweck));
    let hat = |p: &str| w.iter().any(|x| x.starts_with(p));
    if hat("gehalt") || hat("lohn") || hat("bezuege") {
        return Some(true);
    }
    if hat("kindergeld") || hat("rente") || hat("unterhalt") {
        return Some(false);
    }
    None
}

/// Kategorien mit Garantie-Bedeutung: Elektronik, Haushaltsgeräte, Möbel und Einrichtung.
pub fn besitz_kategorie(z: &Zeile) -> bool {
    if z.kennung == "wohnen.einrichtung" || z.kennung == "haushalt.haushaltswaren" {
        return true;
    }
    if !z.kennung.is_empty() {
        return false;
    }
    let w = woerter(&z.kategorie_pfad);
    [
        "elektronik",
        "elektro",
        "technik",
        "computer",
        "haushaltsgeraet",
        "geraete",
        "moebel",
        "einrichtung",
        "fahrrad",
    ]
    .iter()
    .any(|p| w.iter().any(|x| x.starts_with(p)))
}

/// Die jüngste Reihe im gleichen Rhythmus mit ähnlichem Betrag (von hinten gezählt).
/// `toleranz` in Prozent des jüngsten Betrags.
/// `auch`: ein früherer Betrag, der ebenfalls dazugehört (eine erkannte Änderung, Schritt 7 · V).
fn reihe<'a>(
    zahlungen: &[&'a Zeile],
    toleranz: i64,
    auch: Option<Cent>,
) -> (Vec<&'a Zeile>, Option<Rhythmus>) {
    let Some(letzte) = zahlungen.last() else {
        return (Vec::new(), None);
    };
    let bezug = letzte.betrag.betrag().als_cent();
    let aehnlich = |z: &Zeile| {
        (z.betrag.betrag().als_cent() - bezug).abs() * 100 <= bezug * toleranz
            || auch == Some(z.betrag.betrag())
    };
    let mut reihe = vec![*letzte];
    let mut rhythmus = None;
    for z in zahlungen.iter().rev().skip(1) {
        let juengere = reihe.last().expect("mindestens eine");
        let Some(r) = rhythmus_aus_tagen((juengere.datum - z.datum).whole_days()) else {
            break;
        };
        if rhythmus.is_some_and(|alt| alt != r) || !aehnlich(z) {
            break;
        }
        rhythmus = Some(r);
        reihe.push(*z);
    }
    reihe.reverse();
    (reihe, rhythmus)
}

/// Hat sich der Betrag einmal geändert? Betrachtet wird die jüngste Kette von Zahlungen im
/// gleichen Abstand (mindestens drei, höchstens sechs – bei nur zwei verschiedenen Zahlungen lässt
/// sich eine Änderung nicht von Schwankung unterscheiden). Besteht sie aus genau zwei gleichbleibenden Stufen – erst
/// immer `vorher`, dann immer der neue Betrag –, ist das eine Änderung (z. B. Mieterhöhung):
/// Rückgabe `(vorher, Tag der ersten Zahlung mit dem neuen Betrag)`. Schwankt der Betrag (drei oder
/// mehr verschiedene Beträge) oder hat er sich mehr als verdoppelt bzw. halbiert, ist es keine.
/// `zahlungen`: (Tag, Betrag ohne Vorzeichen), älteste zuerst.
pub fn aenderung(zahlungen: &[(Tag, Cent)]) -> Option<(Cent, Tag)> {
    let n = zahlungen.len();
    if n < 2 {
        return None;
    }
    // Kette im Rhythmus von hinten.
    let mut start = n - 1;
    let mut rhythmus = None;
    while start > 0 && n - start < 6 {
        let Some(r) =
            rhythmus_aus_tagen((zahlungen[start].0 - zahlungen[start - 1].0).whole_days())
        else {
            break;
        };
        if rhythmus.is_some_and(|alt| alt != r) {
            break;
        }
        rhythmus = Some(r);
        start -= 1;
    }
    let kette = &zahlungen[start..];
    if kette.len() < 3 {
        return None;
    }
    let neu = kette.last()?.1;
    let ab = kette.iter().rposition(|(_, b)| *b != neu)? + 1;
    let vorher = kette[ab - 1].1;
    let zwei_stufen = kette[..ab].iter().all(|(_, b)| *b == vorher);
    let massvoll = vorher.als_cent() > 0
        && neu.als_cent() <= vorher.als_cent() * 2
        && vorher.als_cent() <= neu.als_cent() * 2;
    (zwei_stufen && massvoll).then_some((vorher, kette[ab].0))
}

/// Nächster Termin im Rhythmus: gleicher Tag im Monat (am Monatsende der letzte Tag).
pub fn naechster_termin(letzte: Tag, rhythmus: Rhythmus) -> Option<Tag> {
    let monate = rhythmus.monate()?;
    Some(Monat::von(letzte).plus(monate).tag(letzte.day()))
}

fn spanne_tage(r: Option<Rhythmus>) -> i64 {
    match r.and_then(Rhythmus::monate) {
        Some(m) => i64::from(m) * 31 + 20,
        None => 45,
    }
}

/// Alle Funde. `zeilen` in beliebiger Reihenfolge.
pub fn finden(zeilen: &[Zeile], regeln: &Regeln) -> Vec<Fund> {
    let mindestens = regeln.mindestens.max(2);
    // Letzter bekannter Tag je Konto: Eine Reihe, die lange davor endet, ist vorbei.
    let mut konto_bis: BTreeMap<i64, Tag> = BTreeMap::new();
    for z in zeilen {
        let e = konto_bis.entry(z.konto_id).or_insert(z.datum);
        *e = (*e).max(z.datum);
    }
    // Gruppen: Konto, Richtung, Herkunft.
    let mut gruppen: BTreeMap<(i64, bool, String), Vec<&Zeile>> = BTreeMap::new();
    for z in zeilen {
        if z.umbuchung || z.vorgemerkt || z.betrag == Cent::NULL {
            continue;
        }
        if let Some(h) = herkunft(z) {
            gruppen
                .entry((z.konto_id, z.ist_eingang(), h))
                .or_default()
                .push(z);
        }
    }
    let mut funde = Vec::new();
    for ((konto_id, eingang, herkunft), mut zahlungen) in gruppen {
        zahlungen.sort_by_key(|z| (z.datum, z.id));
        let jung = *zahlungen.last().expect("Gruppe ist nie leer");
        if zahlungen.iter().any(|z| z.vertrag) || wechselnd(jung) {
            continue;
        }
        let kategorie_art = art_aus_kategorie(jung);
        let text_art = art_aus_text(jung);
        let lastschrift = !jung.mandat.is_empty() || !jung.glaeubiger.is_empty();
        // Strom, Gas und Wasser: Abschläge ändern sich, darum großzügiger.
        let schwankend = jung.eltern_kennung == "energie"
            || jung.kennung == "energie"
            || normalisieren(&jung.zweck).contains("abschlag");
        // Eine einmalige Änderung (Mieterhöhung) gehört zur Reihe, auch wenn sie groß ist.
        let stufen: Vec<(Tag, Cent)> = zahlungen
            .iter()
            .map(|z| (z.datum, z.betrag.betrag()))
            .collect();
        let aenderung = aenderung(&stufen);
        let (reihe, rhythmus) = reihe(
            &zahlungen,
            if schwankend { 50 } else { 15 },
            aenderung.map(|(vorher, _)| vorher),
        );
        let regelmaessig = rhythmus.is_some() && reihe.len() >= mindestens;

        let einnahme_art = if eingang { einkommen(jung) } else { None };
        let vertrag_art = if eingang {
            None
        } else {
            kategorie_art.or(text_art)
        };

        // Eine einzelne Buchung reicht, wenn die Kategorie (oder der Text) eindeutig für einen
        // Vertrag spricht und sie als Lastschrift oder wiederkehrend gekennzeichnet ist.
        let einzeln_vertrag = !regelmaessig
            && vertrag_art.is_some()
            && (kategorie_art.is_some() || lastschrift)
            && (lastschrift
                || wiederkehrend_im_text(&format!("{} {}", jung.gegenpartei, jung.zweck)));
        let einzeln_einkommen = !regelmaessig && einnahme_art.is_some();

        let (art, reihe, rhythmus, aus_abstand) = if regelmaessig {
            let art = if !eingang && (vertrag_art.is_some() || lastschrift) {
                FundArt::Vertrag
            } else {
                FundArt::Planposten
            };
            (art, reihe, rhythmus, true)
        } else if einzeln_vertrag {
            (
                FundArt::Vertrag,
                vec![jung],
                rhythmus_aus_text(&jung.zweck),
                false,
            )
        } else if einzeln_einkommen {
            (
                FundArt::Planposten,
                vec![jung],
                rhythmus_aus_text(&jung.zweck).or(Some(Rhythmus::Monatlich)),
                false,
            )
        } else {
            continue;
        };
        let letzte = reihe.last().expect("Reihe ist nie leer").datum;
        // Vorbei: Das Konto hat Buchungen weit nach der letzten Zahlung, aber keine neue.
        if konto_bis
            .get(&konto_id)
            .is_some_and(|bis| (*bis - letzte).whole_days() > spanne_tage(rhythmus))
        {
            continue;
        }
        let planposten_id = reihe.iter().rev().find_map(|z| z.planposten);
        let in_budget = jung
            .kategorie_id
            .is_some_and(|k| regeln.budget_kategorien.contains(&k));
        match art {
            FundArt::Vertrag if !regeln.vertrag => continue,
            FundArt::Planposten if !regeln.planposten || planposten_id.is_some() || in_budget => {
                continue;
            }
            _ => {}
        }
        let betraege: Vec<Cent> = reihe.iter().map(|z| z.betrag.betrag()).collect();
        funde.push(Fund {
            art,
            herkunft,
            konto_id,
            gegenpartei: jung.gegenpartei.trim().to_string(),
            zweck: jung.zweck.trim().to_string(),
            umsaetze: reihe.iter().map(|z| z.id).collect(),
            betrag: jung.betrag.betrag(),
            kleinster: betraege.iter().copied().min().unwrap_or_default(),
            groesster: betraege.iter().copied().max().unwrap_or_default(),
            einnahme: eingang,
            rhythmus,
            rhythmus_aus_abstand: aus_abstand,
            erste: reihe.first().expect("Reihe ist nie leer").datum,
            letzte,
            naechste: rhythmus.and_then(|r| naechster_termin(letzte, r)),
            kategorie_id: jung.kategorie_id,
            kategorie_pfad: jung.kategorie_pfad.clone(),
            kennung: jung.kennung.clone(),
            vertrag_art: vertrag_art.unwrap_or(VertragArt::Sonstiges),
            gehalt: einnahme_art == Some(true),
            glaeubiger: jung.glaeubiger.clone(),
            mandat: jung.mandat.clone(),
            iban: jung.iban.clone(),
            planposten_id,
            gegenkonto_id: None,
            umbuchungen: 0,
            // Nur, wenn beide Stufen in der Reihe stehen.
            aenderung: aenderung.filter(|(_, ab)| reihe.iter().any(|z| z.datum < *ab)),
            doppelt: Vec::new(),
        });
    }
    if regeln.besitz {
        funde.extend(besitz_finden(zeilen, regeln));
    }
    funde
}

/// Käufe ab dem Mindestbetrag in Kategorien mit Garantie-Bedeutung, die noch kein Gegenstand sind.
fn besitz_finden(zeilen: &[Zeile], regeln: &Regeln) -> Vec<Fund> {
    zeilen
        .iter()
        .filter(|z| {
            z.betrag.ist_negativ()
                && !z.umbuchung
                && !z.vorgemerkt
                && !z.kauf
                && !z.vertrag
                && z.betrag.betrag() >= regeln.besitz_ab
                && besitz_kategorie(z)
        })
        .map(|z| Fund {
            art: FundArt::Besitz,
            herkunft: format!("u:{}", z.id),
            konto_id: z.konto_id,
            gegenpartei: z.gegenpartei.trim().to_string(),
            zweck: z.zweck.trim().to_string(),
            umsaetze: vec![z.id],
            betrag: z.betrag.betrag(),
            kleinster: z.betrag.betrag(),
            groesster: z.betrag.betrag(),
            einnahme: false,
            rhythmus: None,
            rhythmus_aus_abstand: false,
            erste: z.datum,
            letzte: z.datum,
            naechste: None,
            kategorie_id: z.kategorie_id,
            kategorie_pfad: z.kategorie_pfad.clone(),
            kennung: z.kennung.clone(),
            vertrag_art: VertragArt::Sonstiges,
            gehalt: false,
            glaeubiger: String::new(),
            mandat: String::new(),
            iban: z.iban.clone(),
            planposten_id: None,
            gegenkonto_id: None,
            umbuchungen: 0,
            aenderung: None,
            doppelt: Vec::new(),
        })
        .collect()
}

// ───────────────────────── Regelmäßige Umbuchungen ─────────────────────────

/// Eine erkannte Umbuchung: ein Paar (beide Seiten) oder eine einzelne Seite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UmbuchungZeile {
    /// Abgangsseite zuerst (bei einem Paar beide Umsätze).
    pub ids: Vec<i64>,
    /// Konto, von dem das Geld kommt; `None` = von außerhalb des Programms.
    pub von: Option<i64>,
    /// Konto, auf dem es ankommt; `None` = eigenes Konto außerhalb des Programms.
    pub an: Option<i64>,
    /// Woran das Ziel außerhalb zu erkennen ist (IBAN oder Name), sonst leer.
    pub ziel: String,
    pub datum: Tag,
    /// Immer positiv.
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    /// Erfüllt schon einen Termin dieses Planpostens (eine der Seiten).
    pub planposten: Option<i64>,
    pub vorgemerkt: bool,
    /// Beide Seiten sind eingelesen und verbunden.
    pub paar: bool,
}

/// Gruppe einer Umbuchung: von → an (bzw. → Ziel außerhalb).
fn umbuchung_gruppe(u: &UmbuchungZeile) -> Option<(i64, String)> {
    let von = u.von?;
    Some(match u.an {
        Some(an) => (von, format!("k:{von}-{an}")),
        None if !u.ziel.is_empty() => (von, format!("d:{von}-{}", u.ziel)),
        None => return None,
    })
}

/// Regelmäßige Reihen unter den Umbuchungen: gleiche Konten, ähnlicher Betrag (15 %), gleicher
/// Abstand (Monat, Vierteljahr, Halbjahr, Jahr), mindestens `mindestens` Mal. Rückgabe: je Reihe die
/// Stellen in `liste` (älteste zuerst) und der Rhythmus. Ob die Reihe noch läuft, prüft der Aufrufer.
pub fn umbuchungs_reihen(
    liste: &[UmbuchungZeile],
    mindestens: usize,
) -> Vec<(String, Vec<usize>, Rhythmus)> {
    let mut gruppen: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, u) in liste.iter().enumerate() {
        if u.vorgemerkt || u.betrag == Cent::NULL {
            continue;
        }
        if let Some((_, schluessel)) = umbuchung_gruppe(u) {
            gruppen.entry(schluessel).or_default().push(i);
        }
    }
    let mut reihen = Vec::new();
    for (schluessel, mut stellen) in gruppen {
        stellen.sort_by_key(|i| (liste[*i].datum, liste[*i].ids.first().copied()));
        // Als Zeilen gesehen, damit dieselbe Reihen-Regel gilt wie bei Verträgen.
        let zeilen: Vec<Zeile> = stellen
            .iter()
            .map(|i| Zeile {
                id: *i as i64,
                konto_id: liste[*i].von.unwrap_or_default(),
                betrag: -liste[*i].betrag,
                ..Zeile::leer(liste[*i].datum)
            })
            .collect();
        let bezuege: Vec<&Zeile> = zeilen.iter().collect();
        let (reihe, rhythmus) = reihe(&bezuege, 15, None);
        if let Some(r) = rhythmus
            && reihe.len() >= mindestens.max(2)
        {
            reihen.push((schluessel, reihe.iter().map(|z| z.id as usize).collect(), r));
        }
    }
    reihen
}

/// Regelmäßige Umbuchungen, die noch keinen Planposten haben und noch laufen.
/// `konto_bis`: letzter bekannter Buchungstag je Konto.
pub fn umbuchungen_finden(
    liste: &[UmbuchungZeile],
    regeln: &Regeln,
    konto_bis: &BTreeMap<i64, Tag>,
) -> Vec<Fund> {
    if !regeln.umbuchung {
        return Vec::new();
    }
    let mut funde = Vec::new();
    for (herkunft, stellen, rhythmus) in umbuchungs_reihen(liste, regeln.mindestens) {
        let glieder: Vec<&UmbuchungZeile> = stellen.iter().map(|i| &liste[*i]).collect();
        let jung = *glieder.last().expect("Reihe ist nie leer");
        let Some(von) = jung.von else { continue };
        let letzte = jung.datum;
        let bis = [Some(von), jung.an]
            .into_iter()
            .flatten()
            .filter_map(|k| konto_bis.get(&k))
            .max()
            .copied();
        if bis.is_some_and(|b| (b - letzte).whole_days() > spanne_tage(Some(rhythmus))) {
            continue;
        }
        if glieder.iter().any(|g| g.planposten.is_some()) {
            continue;
        }
        let betraege: Vec<Cent> = glieder.iter().map(|g| g.betrag).collect();
        funde.push(Fund {
            art: FundArt::Umbuchung,
            herkunft,
            konto_id: von,
            gegenpartei: jung.gegenpartei.trim().to_string(),
            zweck: jung.zweck.trim().to_string(),
            umsaetze: glieder.iter().flat_map(|g| g.ids.iter().copied()).collect(),
            betrag: jung.betrag,
            kleinster: betraege.iter().copied().min().unwrap_or_default(),
            groesster: betraege.iter().copied().max().unwrap_or_default(),
            einnahme: false,
            rhythmus: Some(rhythmus),
            rhythmus_aus_abstand: true,
            erste: glieder.first().expect("Reihe ist nie leer").datum,
            letzte,
            naechste: naechster_termin(letzte, rhythmus),
            kategorie_id: None,
            kategorie_pfad: String::new(),
            kennung: String::new(),
            vertrag_art: VertragArt::Sonstiges,
            gehalt: false,
            glaeubiger: String::new(),
            mandat: String::new(),
            iban: String::new(),
            planposten_id: None,
            gegenkonto_id: jung.an,
            umbuchungen: glieder.len(),
            aenderung: None,
            doppelt: Vec::new(),
        });
    }
    funde
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn zeile(id: i64, datum: Tag, cent: i64, gegenpartei: &str, zweck: &str) -> Zeile {
        Zeile {
            id,
            konto_id: 1,
            datum,
            betrag: Cent::new(cent),
            gegenpartei: gegenpartei.into(),
            zweck: zweck.into(),
            ..Zeile::leer(datum)
        }
    }

    fn mit_kategorie(mut z: Zeile, kennung: &str, eltern: &str, pfad: &str) -> Zeile {
        z.kategorie_id = Some(7);
        z.kennung = kennung.into();
        z.eltern_kennung = eltern.into();
        z.kategorie_pfad = pfad.into();
        z
    }

    #[test]
    fn rhythmus_aus_abstand_und_text() {
        assert_eq!(rhythmus_aus_tagen(31), Some(Rhythmus::Monatlich));
        assert_eq!(rhythmus_aus_tagen(28), Some(Rhythmus::Monatlich));
        assert_eq!(rhythmus_aus_tagen(92), Some(Rhythmus::Vierteljaehrlich));
        assert_eq!(rhythmus_aus_tagen(365), Some(Rhythmus::Jaehrlich));
        assert_eq!(rhythmus_aus_tagen(7), None);
        assert_eq!(rhythmus_aus_tagen(60), None);
        assert_eq!(
            rhythmus_aus_text("Beitrag 10/2026"),
            Some(Rhythmus::Monatlich)
        );
        assert_eq!(
            rhythmus_aus_text("Jahresbeitrag 2027"),
            Some(Rhythmus::Jaehrlich)
        );
        assert_eq!(
            rhythmus_aus_text("Beitrag 1. Quartal"),
            Some(Rhythmus::Vierteljaehrlich)
        );
        assert_eq!(rhythmus_aus_text("Kartenzahlung"), None);
        // Eine Postleitzahl oder Uhrzeit ist kein Monat.
        assert_eq!(rhythmus_aus_text("Filiale 30159"), None);
    }

    #[test]
    fn naechster_termin_am_monatsende_und_jahreswechsel() {
        assert_eq!(
            naechster_termin(date!(2026 - 11 - 01), Rhythmus::Monatlich),
            Some(date!(2026 - 12 - 01))
        );
        assert_eq!(
            naechster_termin(date!(2026 - 01 - 31), Rhythmus::Monatlich),
            Some(date!(2026 - 02 - 28))
        );
        assert_eq!(
            naechster_termin(date!(2026 - 11 - 15), Rhythmus::Jaehrlich),
            Some(date!(2027 - 11 - 15))
        );
    }

    #[test]
    fn woerter_nicht_mitten_im_wort() {
        assert_eq!(
            art_aus_woertern("Versicherung Muster AG"),
            Some(VertragArt::Versicherung)
        );
        assert_eq!(art_aus_woertern("Gasthaus Linde"), None);
        assert_eq!(art_aus_woertern("Labor Beispiel"), None);
        assert_eq!(
            art_aus_woertern("Gas und Strom"),
            Some(VertragArt::Sonstiges)
        );
        assert_eq!(
            art_aus_woertern("Hausverwaltung Beispiel"),
            Some(VertragArt::Sonstiges)
        );
    }

    #[test]
    fn wochenendeinkauf_ist_kein_fund() {
        let z = [
            zeile(
                1,
                date!(2026 - 10 - 04),
                -2_348,
                "Markt am Eck",
                "Kartenzahlung",
            ),
            zeile(
                2,
                date!(2026 - 10 - 11),
                -2_814,
                "Markt am Eck",
                "Kartenzahlung",
            ),
            zeile(
                3,
                date!(2026 - 10 - 18),
                -3_127,
                "Markt am Eck",
                "Kartenzahlung",
            ),
        ];
        assert!(finden(&z, &Regeln::default()).is_empty());
    }

    #[test]
    fn einkauf_im_monatsabstand_bleibt_budget_kein_planposten() {
        let z = [
            mit_kategorie(
                zeile(
                    1,
                    date!(2026 - 10 - 04),
                    -5_000,
                    "Markt am Eck",
                    "Kartenzahlung",
                ),
                "lebensmittel.supermarkt",
                "lebensmittel",
                "Lebensmittel › Supermarkt",
            ),
            mit_kategorie(
                zeile(
                    2,
                    date!(2026 - 11 - 04),
                    -5_000,
                    "Markt am Eck",
                    "Kartenzahlung",
                ),
                "lebensmittel.supermarkt",
                "lebensmittel",
                "Lebensmittel › Supermarkt",
            ),
        ];
        assert!(finden(&z, &Regeln::default()).is_empty());
        // Dieselben Zahlungen ohne Kategorie: regelmäßig, also ein Planposten.
        let ohne: Vec<Zeile> = z
            .iter()
            .map(|x| Zeile {
                kategorie_id: None,
                kennung: String::new(),
                eltern_kennung: String::new(),
                kategorie_pfad: String::new(),
                ..x.clone()
            })
            .collect();
        let f = finden(&ohne, &Regeln::default());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].art, FundArt::Planposten);
    }

    // ── Schritt 7 · V: Betragsänderung ──

    fn c(cent: i64) -> Cent {
        Cent::new(cent)
    }

    #[test]
    fn mieterhoehung_ist_eine_aenderung_mit_tag() {
        let z = [
            (date!(2026 - 08 - 01), c(112_000)),
            (date!(2026 - 09 - 01), c(112_000)),
            (date!(2026 - 10 - 01), c(124_000)),
            (date!(2026 - 11 - 02), c(124_000)),
        ];
        assert_eq!(aenderung(&z), Some((c(112_000), date!(2026 - 10 - 01))));
        // Erhöhung genau im letzten Monat (Monatswechsel, Wochenende verschiebt den Tag).
        assert_eq!(
            aenderung(&z[..3]),
            Some((c(112_000), date!(2026 - 10 - 01)))
        );
        // Ohne Änderung, schwankend oder nur eine Zahlung: keine.
        assert_eq!(aenderung(&[z[2], z[3]]), None);
        assert_eq!(aenderung(&z[..1]), None);
        let schwankend = [
            (date!(2026 - 09 - 03), c(2_341)),
            (date!(2026 - 10 - 03), c(2_512)),
            (date!(2026 - 11 - 03), c(2_280)),
        ];
        assert_eq!(aenderung(&schwankend), None);
        // Nur zwei verschiedene Zahlungen: Änderung oder Schwankung? Nicht zu sagen.
        assert_eq!(aenderung(&[z[1], z[2]]), None);
        // Mehr als verdoppelt: kein Preisschritt, sondern etwas anderes.
        assert_eq!(
            aenderung(&[
                (date!(2026 - 09 - 01), c(1_000)),
                (date!(2026 - 10 - 01), c(1_000)),
                (date!(2026 - 11 - 01), c(2_500))
            ]),
            None
        );
        // Lücke (kein Rhythmus) vor der Änderung: nicht vergleichbar.
        assert_eq!(
            aenderung(&[
                (date!(2026 - 05 - 01), c(1_000)),
                (date!(2026 - 06 - 01), c(1_000)),
                (date!(2026 - 10 - 01), c(1_100)),
                (date!(2026 - 11 - 01), c(1_100))
            ]),
            None
        );
    }

    #[test]
    fn grosse_mieterhoehung_bleibt_eine_reihe_mit_aenderung() {
        // 1.000 € → 1.200 € (20 %): ohne Änderungserkennung bräche die Reihe ab.
        let z: Vec<Zeile> = [
            ("2026-08-01", -100_000),
            ("2026-09-01", -100_000),
            ("2026-10-01", -120_000),
            ("2026-11-02", -120_000),
        ]
        .iter()
        .enumerate()
        .map(|(i, (tag, cent))| {
            let mut x = zeile(
                i as i64 + 1,
                crate::datum::lesen(tag).unwrap(),
                *cent,
                "Wohnungsbau Muster eG",
                "Miete",
            );
            x.mandat = "M-1".into();
            x
        })
        .collect();
        let f = finden(&z, &Regeln::default());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].art, FundArt::Vertrag);
        assert_eq!(f[0].anzahl(), 4);
        assert_eq!(f[0].aenderung, Some((c(100_000), date!(2026 - 10 - 01))));
        assert_eq!(f[0].betrag, c(120_000));
    }
}
