//! Schritt 10 · V: Vergleich der eigenen Konsumausgaben mit Durchschnittshaushalten.
//!
//! **Woher die Vergleichswerte kommen:** aus der Datei `daten/destatis-lwr-2025.csv`, die mit dem
//! Programm ausgeliefert wird (Statistisches Bundesamt, Laufende Wirtschaftsrechnungen 2025,
//! Konsumausgaben je Haushalt und Monat nach Haushaltsgröße). Es gibt keinen Netzabruf. Lizenz:
//! Datenlizenz Deutschland – Namensnennung – Version 2.0.
//!
//! **Was verglichen wird (eine Wahrheit je Zahl):**
//! - Eigene Ausgaben kommen aus derselben Auswahl wie alle Summen
//!   ([`crate::kategorien::summen`]): netto je Kategorie, Umbuchungen zählen nie, eine verbundene
//!   Gutschrift senkt die Kategorie ihres Kaufs.
//! - Zeitraum: die letzten zwölf **abgeschlossenen** Monate vor heute. Gibt es Buchungen erst
//!   seit kürzerer Zeit, zählen nur die Monate ab dem Monat der ersten Buchung („Durchschnitt aus
//!   7 Monaten“); unter drei Monaten gibt es keinen Vergleich.
//! - Jede Kategorie zählt in genau einem Bereich der Statistik, nur in der Gesamtsumme oder gar
//!   nicht ([`Zuordnung`]). Für die mitgelieferten Kategorien gibt es einen Standard
//!   ([`standard`]); geändert wird im Kategoriedialog (Spalte `kategorie.vergleich_bereich`).
//! - Ein Bereich, dem keine Kategorie zugeordnet ist, bleibt leer – nicht 0.
//!
//! Der Vergleich ist kein Ratschlag: Er zeigt nur, wo der Haushalt über oder unter dem
//! Durchschnitt aller Haushalte gleicher Größe liegt.

use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::{BetragAnzeige, Cent};
use crate::kategorien::liste::Auswahlpunkt;
use crate::kategorien::summen::{self, Filter};
use crate::kategorien::{self, Kategorie};
use crate::plan::kalender::Monat;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashMap;

/// Die amtlichen Werte, unverändert wie veröffentlicht (Euro je Haushalt und Monat).
pub const DATEN: &str = include_str!("../daten/destatis-lwr-2025.csv");
/// Erhebungsjahr der Statistik.
pub const STATISTIK_JAHR: i32 = 2025;
/// Stand der Tabelle beim Statistischen Bundesamt.
pub const STATISTIK_STAND: &str = "10.12.2026";
pub const LIZENZ: &str = "Datenlizenz Deutschland – Namensnennung – Version 2.0, Quelle: Statistisches Bundesamt (Destatis)";
pub const QUELLE: &str = "Statistisches Bundesamt (Destatis), Laufende Wirtschaftsrechnungen 2025, Konsumausgaben privater Haushalte nach Haushaltsgröße, Stand 10.12.2026";

pub const EINSTELLUNG_GROESSE: &str = "vergleich.haushaltsgroesse";
/// Auswahl der Haushaltsgröße; „0“ = noch nicht angegeben (dann fragt die Ansicht nach).
pub const GROESSEN: &[(&str, &str)] = &[
    ("0", "noch nicht angegeben"),
    ("1", "1 Person"),
    ("2", "2 Personen"),
    ("3", "3 Personen"),
    ("4", "4 Personen"),
    ("5", "5 oder mehr Personen"),
];

/// So viele abgeschlossene Monate werden höchstens gemittelt.
pub const MONATE_HOECHSTENS: i32 = 12;
/// Mit weniger Monaten gibt es keinen Vergleich.
pub const MONATE_MINDESTENS: usize = 3;

/// Ein Bereich der Statistik (Abteilungen der Konsumausgaben).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bereich {
    Nahrung,
    Bekleidung,
    Wohnen,
    Innenausstattung,
    Gesundheit,
    Verkehr,
    Kommunikation,
    Freizeit,
    Bildung,
    Gastronomie,
    Finanz,
    Andere,
}

impl Bereich {
    pub const ALLE: [Bereich; 12] = [
        Bereich::Nahrung,
        Bereich::Bekleidung,
        Bereich::Wohnen,
        Bereich::Innenausstattung,
        Bereich::Gesundheit,
        Bereich::Verkehr,
        Bereich::Kommunikation,
        Bereich::Freizeit,
        Bereich::Bildung,
        Bereich::Gastronomie,
        Bereich::Finanz,
        Bereich::Andere,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Bereich::Nahrung => "nahrung",
            Bereich::Bekleidung => "bekleidung",
            Bereich::Wohnen => "wohnen",
            Bereich::Innenausstattung => "innenausstattung",
            Bereich::Gesundheit => "gesundheit",
            Bereich::Verkehr => "verkehr",
            Bereich::Kommunikation => "kommunikation",
            Bereich::Freizeit => "freizeit",
            Bereich::Bildung => "bildung",
            Bereich::Gastronomie => "gastronomie",
            Bereich::Finanz => "finanz",
            Bereich::Andere => "andere",
        }
    }

    /// Bezeichnung genau wie in der Tabelle des Statistischen Bundesamts.
    pub fn amtlich(self) -> &'static str {
        match self {
            Bereich::Nahrung => "Nahrungsmittel, Getränke, Tabakwaren u. Ä.",
            Bereich::Bekleidung => "Bekleidung und Schuhe",
            Bereich::Wohnen => "Wohnen, Energie, Wohnungsinstandhaltung",
            Bereich::Innenausstattung => "Innenausstattung, Haushaltsgeräte und -gegenstände",
            Bereich::Gesundheit => "Gesundheit",
            Bereich::Verkehr => "Verkehr",
            Bereich::Kommunikation => "Information und Kommunikation",
            Bereich::Freizeit => "Freizeit, Sport und Kultur",
            Bereich::Bildung => "Bildungsdienstleistungen",
            Bereich::Gastronomie => "Gastronomie- und Beherbergungsdienstleistungen",
            Bereich::Finanz => "Versicherungs- und Finanzdienstleistungen",
            Bereich::Andere => "Andere Waren und Dienstleistungen",
        }
    }

    /// Kurzer Name für Zeilen und Auswahl.
    pub fn titel(self) -> &'static str {
        match self {
            Bereich::Nahrung => "Lebensmittel und Getränke",
            Bereich::Bekleidung => "Kleidung und Schuhe",
            Bereich::Wohnen => "Wohnen und Energie",
            Bereich::Innenausstattung => "Einrichtung und Haushaltsgeräte",
            Bereich::Gesundheit => "Gesundheit",
            Bereich::Verkehr => "Verkehr",
            Bereich::Kommunikation => "Telefon, Internet, Medien-Abos",
            Bereich::Freizeit => "Freizeit, Sport und Kultur",
            Bereich::Bildung => "Bildung",
            Bereich::Gastronomie => "Restaurant und Übernachtung",
            Bereich::Finanz => "Gebühren für Bank und Versicherung",
            Bereich::Andere => "Anderes (Körperpflege, Dienstleistungen …)",
        }
    }

    pub fn lesen(text: &str) -> Option<Bereich> {
        Bereich::ALLE.into_iter().find(|b| b.kennung() == text)
    }

    fn aus_amtlich(text: &str) -> Option<Bereich> {
        Bereich::ALLE.into_iter().find(|b| b.amtlich() == text)
    }
}

/// Wie eine Kategorie im Vergleich zählt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zuordnung {
    Bereich(Bereich),
    /// Konsum, dessen Bereich unbekannt ist (z. B. Bargeld): zählt nur in der Gesamtsumme.
    NurGesamt,
    /// Kein Konsum im Sinn der Statistik (Sparen, Tilgung, Steuern, Versicherungsbeiträge …).
    Nicht,
}

pub const KENNUNG_GESAMT: &str = "gesamt";
pub const KENNUNG_NICHT: &str = "nicht";

impl Zuordnung {
    pub fn kennung(self) -> &'static str {
        match self {
            Zuordnung::Bereich(b) => b.kennung(),
            Zuordnung::NurGesamt => KENNUNG_GESAMT,
            Zuordnung::Nicht => KENNUNG_NICHT,
        }
    }

    pub fn titel(self) -> &'static str {
        match self {
            Zuordnung::Bereich(b) => b.titel(),
            Zuordnung::NurGesamt => "nur in der Gesamtsumme",
            Zuordnung::Nicht => "nicht vergleichen",
        }
    }

    pub fn lesen(text: &str) -> Option<Zuordnung> {
        match text {
            KENNUNG_GESAMT => Some(Zuordnung::NurGesamt),
            KENNUNG_NICHT => Some(Zuordnung::Nicht),
            t => Bereich::lesen(t).map(Zuordnung::Bereich),
        }
    }
}

/// Standard-Zuordnung der mitgelieferten Kategorien (Kennung → Zuordnung). Die Tabelle steht auch
/// in docs/ENTSCHEIDUNGEN.md. Eine Unterkategorie ohne eigenen Eintrag gilt wie ihre
/// Hauptkategorie.
const STANDARD: &[(&str, Zuordnung)] = {
    use Bereich::*;
    use Zuordnung::{Bereich as B, Nicht, NurGesamt};
    &[
        ("wohnen", B(Wohnen)),
        ("wohnen.einrichtung", B(Innenausstattung)),
        ("energie", B(Wohnen)),
        ("lebensmittel", B(Nahrung)),
        ("haushalt", B(Innenausstattung)),
        ("haushalt.drogerie", B(Andere)),
        ("mobilitaet", B(Verkehr)),
        // Beiträge zu Versicherungen sind in der Statistik kein Konsum (dort zählt nur ein
        // kleines Dienstleistungsentgelt).
        ("versicherungen", Nicht),
        // Tilgung und Zinsen sind kein Konsum.
        ("kredite", Nicht),
        ("abos", B(Kommunikation)),
        ("abos.zeitung", B(Freizeit)),
        ("abos.mitgliedschaften", B(Freizeit)),
        ("kinder", B(Andere)),
        ("kinder.kita_schule", B(Bildung)),
        ("kinder.kleidung", B(Bekleidung)),
        ("kinder.spielzeug", B(Freizeit)),
        ("gesundheit", B(Gesundheit)),
        ("freizeit", B(Freizeit)),
        ("freizeit.restaurant", B(Gastronomie)),
        ("persoenliches", B(Andere)),
        ("persoenliches.kleidung", B(Bekleidung)),
        // Wofür Bargeld ausgegeben wurde, weiß das Programm nicht.
        ("bargeld", NurGesamt),
        ("sonstiges", B(Andere)),
        ("sonstiges.gebuehren", B(Finanz)),
        ("sonstiges.spenden", Nicht),
        ("umbuchung", Nicht),
    ]
};

/// Standard für eine mitgelieferte Kategorie: der eigene Eintrag, sonst der der Hauptkategorie
/// (Teil der Kennung vor dem Punkt). `None`: Die Kennung kennt die Tabelle nicht.
pub fn standard(kennung: &str) -> Option<Zuordnung> {
    let finden = |k: &str| STANDARD.iter().find(|(s, _)| *s == k).map(|(_, z)| *z);
    finden(kennung).or_else(|| kennung.split_once('.').and_then(|(haupt, _)| finden(haupt)))
}

// ── Die amtliche Tabelle ─────────────────────────────────────────────────────

/// Die eingelesene Tabelle: je Bereich sechs Werte (insgesamt, 1, 2, 3, 4, 5 und mehr Personen).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statistik {
    pub gesamt: [Cent; 6],
    pub bereiche: Vec<(Bereich, [Cent; 6])>,
}

impl Statistik {
    /// Wert eines Bereichs für eine Haushaltsgröße (1 bis 5; 5 = „5 und mehr“).
    pub fn wert(&self, bereich: Bereich, groesse: usize) -> Cent {
        self.bereiche
            .iter()
            .find(|(b, _)| *b == bereich)
            .map(|(_, w)| w[groesse.clamp(1, 5)])
            .unwrap_or(Cent::NULL)
    }

    pub fn gesamt(&self, groesse: usize) -> Cent {
        self.gesamt[groesse.clamp(1, 5)]
    }
}

/// Liest die Tabelle: Zeilen mit `#` sind Quellenangaben, dann die Kopfzeile
/// `bereich;insgesamt;1;2;3;4;5+`, dann je Bereich ganze Euro. Euro werden hier zu Cent.
pub fn statistik_lesen(text: &str) -> Ergebnis<Statistik> {
    let falsch = |was: &str| Fehler::Ungueltig(format!("Vergleichswerte nicht lesbar: {was}"));
    let mut zeilen = text
        .lines()
        .map(str::trim)
        .filter(|z| !z.is_empty() && !z.starts_with('#'));
    let kopf = zeilen.next().ok_or_else(|| falsch("keine Kopfzeile"))?;
    if kopf != "bereich;insgesamt;1;2;3;4;5+" {
        return Err(falsch("unerwartete Kopfzeile"));
    }
    let mut gesamt = None;
    let mut bereiche = Vec::new();
    for zeile in zeilen {
        let teile: Vec<&str> = zeile.split(';').collect();
        if teile.len() != 7 {
            return Err(falsch(zeile));
        }
        let mut werte = [Cent::NULL; 6];
        for (i, t) in teile[1..].iter().enumerate() {
            let euro: i64 = t.trim().parse().map_err(|_| falsch(zeile))?;
            if !(0..=1_000_000).contains(&euro) {
                return Err(falsch(zeile));
            }
            werte[i] = Cent::new(euro * 100);
        }
        match Bereich::aus_amtlich(teile[0].trim()) {
            Some(b) => {
                if bereiche.iter().any(|(x, _)| *x == b) {
                    return Err(falsch("Bereich doppelt"));
                }
                bereiche.push((b, werte));
            }
            None if teile[0].trim() == "Private Konsumausgaben insgesamt" => gesamt = Some(werte),
            None => return Err(falsch(zeile)),
        }
    }
    if bereiche.len() != Bereich::ALLE.len() {
        return Err(falsch("es fehlen Bereiche"));
    }
    Ok(Statistik {
        gesamt: gesamt.ok_or_else(|| falsch("die Gesamtzeile fehlt"))?,
        bereiche,
    })
}

/// Die mitgelieferte Tabelle.
pub fn statistik() -> Ergebnis<Statistik> {
    statistik_lesen(DATEN)
}

// ── Zuordnung der Kategorien ─────────────────────────────────────────────────

fn gespeichert(h: &Haushalt) -> Ergebnis<HashMap<i64, Zuordnung>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, vergleich_bereich FROM kategorie WHERE vergleich_bereich IS NOT NULL",
    )?;
    let roh: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(roh
        .into_iter()
        .filter_map(|(id, t)| Zuordnung::lesen(&t).map(|z| (id, z)))
        .collect())
}

/// Zuordnungen aller Kategorien: was gewählt wurde und was ohne Wahl gilt.
pub struct Zuordnungen {
    kategorien: Vec<Kategorie>,
    gewaehlt: HashMap<i64, Zuordnung>,
}

impl Zuordnungen {
    pub fn lesen(h: &Haushalt) -> Ergebnis<Zuordnungen> {
        Ok(Zuordnungen {
            kategorien: kategorien::alle(h)?,
            gewaehlt: gespeichert(h)?,
        })
    }

    fn kategorie(&self, id: i64) -> Option<&Kategorie> {
        self.kategorien.iter().find(|k| k.id == id)
    }

    /// Was im Kategoriedialog gewählt wurde (`None` = Standard).
    pub fn gewaehlt(&self, id: i64) -> Option<Zuordnung> {
        self.gewaehlt.get(&id).copied()
    }

    /// Was ohne eigene Wahl gilt. Reihenfolge: Wahl an der Hauptkategorie, Standard der eigenen
    /// Kennung, Standard der Hauptkategorie, Einnahmen und „zählt nicht mit“ nie; sonst `None`
    /// („noch nicht zugeordnet“).
    pub fn ohne_wahl(&self, id: i64) -> Option<Zuordnung> {
        let k = self.kategorie(id)?;
        let eltern = k.eltern_id.and_then(|e| self.kategorie(e));
        if let Some(z) = eltern.and_then(|e| self.gewaehlt(e.id)) {
            return Some(z);
        }
        if k.richtung != "ausgabe" {
            return Some(Zuordnung::Nicht);
        }
        k.kennung
            .as_deref()
            .and_then(standard)
            .or_else(|| eltern.and_then(|e| e.kennung.as_deref()).and_then(standard))
    }

    /// Was gilt: die eigene Wahl, sonst [`Zuordnungen::ohne_wahl`].
    pub fn gilt(&self, id: i64) -> Option<Zuordnung> {
        self.gewaehlt(id).or_else(|| self.ohne_wahl(id))
    }

    /// Text für die erste Zeile der Auswahl: „Standard: Wohnen und Energie“.
    pub fn standard_text(&self, id: i64) -> String {
        match self.ohne_wahl(id) {
            Some(z) => format!("Standard: {}", z.titel()),
            None => "Standard: noch nicht zugeordnet".into(),
        }
    }
}

/// Auswahl für das Feld „Bereich für den Vergleich“ (ohne die Zeile „Standard“, die je Kategorie
/// anders heißt – siehe [`Zuordnungen::standard_text`]).
pub fn auswahl() -> Vec<Auswahlpunkt> {
    Bereich::ALLE
        .into_iter()
        .map(Zuordnung::Bereich)
        .chain([Zuordnung::NurGesamt, Zuordnung::Nicht])
        .map(|z| Auswahlpunkt {
            wert: z.kennung().into(),
            text: z.titel().into(),
        })
        .collect()
}

/// Setzt den Bereich einer Kategorie. Leerer Text = zurück zum Standard. Antwort: Meldungstext.
pub fn zuordnung_setzen(h: &Haushalt, kategorie_id: i64, wert: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let k = kategorien::finden(h, kategorie_id)?;
    let wert = wert.trim();
    let neu = if wert.is_empty() {
        None
    } else {
        Some(Zuordnung::lesen(wert).ok_or_else(|| {
            Fehler::Ungueltig("Diesen Bereich gibt es im Vergleich nicht.".into())
        })?)
    };
    h.conn.execute(
        "UPDATE kategorie SET vergleich_bereich = ?1 WHERE id = ?2",
        params![neu.map(Zuordnung::kennung), kategorie_id],
    )?;
    let text = match neu {
        Some(z) => format!("„{}“ zählt im Vergleich jetzt als: {}.", k.pfad, z.titel()),
        None => format!("„{}“ zählt im Vergleich wieder nach dem Standard.", k.pfad),
    };
    h.protokollieren(crate::datei::Quelle::Hand, "kategorie", &text)?;
    Ok(text)
}

// ── Haushaltsgröße ───────────────────────────────────────────────────────────

/// Die angegebene Haushaltsgröße (1 bis 5; 5 = fünf und mehr). `None` = noch nicht angegeben.
pub fn haushaltsgroesse(h: &Haushalt) -> Ergebnis<Option<usize>> {
    let wert = einstellungen::lesen(h, EINSTELLUNG_GROESSE)?;
    Ok(wert
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|g| (1..=5).contains(g)))
}

/// Setzt die Haushaltsgröße („1“ bis „5“; „0“ = nicht angegeben). Antwort: Meldungstext.
pub fn haushaltsgroesse_setzen(h: &Haushalt, wert: &str) -> Ergebnis<String> {
    let wert = wert.trim();
    let Some((_, text)) = GROESSEN.iter().find(|(k, _)| *k == wert) else {
        return Err(Fehler::Ungueltig(
            "Bitte 1 bis 4 Personen oder „5 oder mehr“ wählen.".into(),
        ));
    };
    einstellungen::setzen(h, EINSTELLUNG_GROESSE, wert)?;
    Ok(if wert == "0" {
        "Die Haushaltsgröße ist nicht mehr angegeben.".into()
    } else {
        format!("Verglichen wird jetzt mit Haushalten mit {text}.")
            .replace("mit 1 Person.", "mit einer Person.")
    })
}

fn personen_hinweis(h: &Haushalt) -> Ergebnis<String> {
    let mut stmt = h.conn.prepare("SELECT name FROM person ORDER BY id")?;
    let namen: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let zaehlen = "Bitte alle mitzählen, die im Haushalt leben – auch Kinder.";
    Ok(match namen.len() {
        0 => zaehlen.into(),
        1 => format!(
            "Im Programm ist eine Person eingetragen ({}). {zaehlen}",
            namen[0]
        ),
        n => format!(
            "Im Programm sind {n} Personen eingetragen ({}). {zaehlen}",
            namen.join(", ")
        ),
    })
}

// ── Zeitraum ─────────────────────────────────────────────────────────────────

/// Die Monate, über die gemittelt wird: die letzten zwölf abgeschlossenen vor `heute`, frühestens
/// ab dem Monat der ersten Buchung. Der laufende Monat zählt nie – auch nicht an seinem letzten Tag.
pub fn monate(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<Monat>> {
    let erste: Option<String> = h
        .conn
        .query_row("SELECT MIN(datum) FROM umsatz", [], |r| r.get(0))?;
    let Some(erste) = erste.as_deref().and_then(datum::lesen) else {
        return Ok(Vec::new());
    };
    let erster_monat = Monat::von(erste);
    let laufend = Monat::von(heute);
    Ok((1..=MONATE_HOECHSTENS)
        .rev()
        .map(|n| laufend.plus(-n))
        .filter(|m| m.abstand(erster_monat) >= 0)
        .collect())
}

// ── Die Ansicht ──────────────────────────────────────────────────────────────

pub mod schluessel {
    pub fn eigen(bereich: &str) -> String {
        format!("vergleich:eigen:{bereich}")
    }
    pub fn durchschnitt(bereich: &str, groesse: usize) -> String {
        format!("vergleich:durchschnitt:{bereich}:{groesse}")
    }
    pub fn unterschied(bereich: &str, groesse: usize) -> String {
        format!("vergleich:unterschied:{bereich}:{groesse}")
    }
}

/// Kennung der Zeile „Konsumausgaben insgesamt“.
pub const INSGESAMT: &str = "insgesamt";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct VergleichZeile {
    /// Kennung des Bereichs oder „insgesamt“.
    pub kennung: String,
    pub titel: String,
    /// Bezeichnung in der amtlichen Tabelle.
    pub amtlich: String,
    /// Eigene Ausgaben je Monat. Fehlt, wenn dem Bereich keine Kategorie zugeordnet ist.
    pub eigen: Option<Kennzahl>,
    /// Satz statt des eigenen Werts, z. B. „keine Kategorie zugeordnet“.
    pub leer: Option<String>,
    pub durchschnitt: Kennzahl,
    /// Eigen minus Durchschnitt, mit Vorzeichen („+120,00 €“).
    pub unterschied: Option<Kennzahl>,
    /// „+12 %“, „−8 %“ – Unterschied im Verhältnis zum Durchschnitt.
    pub prozent: Option<String>,
    /// „mehr“, „weniger“, „gleich“ oder „leer“.
    pub richtung: String,
    /// Länge der Balken in Cent (nie unter null); die Oberfläche trägt nur auf.
    pub eigen_hoehe: i64,
    pub durchschnitt_hoehe: i64,
    /// Welche Kategorien hier zählen: „Lebensmittel, Lebensmittel › Supermarkt“.
    pub kategorien: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct VergleichHinweis {
    pub text: String,
    /// „achtung“ oder „info“.
    pub ton: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct VergleichAnsicht {
    pub titel: String,
    pub nur_lesen: bool,
    /// „0“ bis „5“.
    pub groesse: String,
    pub groessen: Vec<Auswahlpunkt>,
    /// Rückfrage, solange die Haushaltsgröße fehlt.
    pub frage: Option<String>,
    pub personen_hinweis: String,
    /// „Durchschnitt aus 12 Monaten (November 2025 bis Oktober 2026)“
    pub zeitraum: String,
    /// „Haushalte mit 3 Personen · Statistik 2025“
    pub vergleichsgruppe: String,
    /// Warum es (noch) keinen Vergleich gibt.
    pub leer: Option<String>,
    pub gesamt: Option<VergleichZeile>,
    pub zeilen: Vec<VergleichZeile>,
    /// Größter Balken in Cent (Maß für die Breite).
    pub skala_max: i64,
    /// Bleiben sichtbar (nie hinter „?“).
    pub hinweise: Vec<VergleichHinweis>,
    /// Was nicht verglichen wird, als ein Satz.
    pub nicht_verglichen: String,
    /// Erklärsätze hinter „?“.
    pub erklaerung: Vec<String>,
    pub quelle: String,
    pub lizenz: String,
}

fn zeile(text: impl Into<String>, betrag: Cent) -> RechenZeile {
    RechenZeile {
        text: text.into(),
        betrag: betrag.into(),
    }
}

/// „+120,00 €“, „−80,00 €“, „0,00 €“.
fn mit_vorzeichen(c: Cent) -> BetragAnzeige {
    let mut b = BetragAnzeige::from(c);
    if c > Cent::NULL {
        b.text = format!("+{}", b.text);
    }
    b
}

/// Kaufmännisch gerundet teilen (halbe Cent vom Nullpunkt weg).
fn geteilt(summe: Cent, durch: i64) -> Cent {
    let s = summe.als_cent();
    let halb = durch / 2;
    Cent::new(if s >= 0 {
        (s + halb) / durch
    } else {
        (s - halb) / durch
    })
}

/// „+12 %“ – Unterschied in ganzen Prozent des Durchschnitts. `None` ohne Durchschnitt.
fn prozent_text(unterschied: Cent, durchschnitt: Cent) -> Option<String> {
    let d = durchschnitt.als_cent();
    if d <= 0 {
        return None;
    }
    let u = unterschied.als_cent();
    let p = (u.abs() * 100 + d / 2) / d;
    Some(match (p, u > 0) {
        (0, _) => "±0 %".into(),
        (p, true) => format!("+{p} %"),
        (p, false) => format!("−{p} %"),
    })
}

fn monate_text(monate: &[Monat]) -> String {
    let (Some(erster), Some(letzter)) = (monate.first(), monate.last()) else {
        return String::new();
    };
    match monate.len() {
        1 => format!("1 Monat ({})", erster.titel()),
        n => format!("{n} Monaten ({} bis {})", erster.titel(), letzter.titel()),
    }
}

fn groesse_text(groesse: usize) -> &'static str {
    match groesse {
        1 => "einer Person",
        2 => "2 Personen",
        3 => "3 Personen",
        4 => "4 Personen",
        _ => "5 und mehr Personen",
    }
}

/// Summe je Kategorie über die Monate (Ausgaben als Größe über null, Gutschriften senken sie).
struct Eigene {
    /// (Kategorie, Zuordnung, Summe über alle Monate, positiv = ausgegeben)
    je_kategorie: Vec<(Kategorie, Option<Zuordnung>, Cent)>,
    /// Posten ohne Kategorie (nur Ausgaben), als Größe über null.
    ohne_kategorie: Cent,
}

fn eigene(h: &Haushalt, z: &Zuordnungen, monate: &[Monat]) -> Ergebnis<Eigene> {
    let (Some(erster), Some(letzter)) = (monate.first(), monate.last()) else {
        return Ok(Eigene {
            je_kategorie: Vec::new(),
            ohne_kategorie: Cent::NULL,
        });
    };
    let filter = Filter::zeitraum(erster.erster(), letzter.letzter());
    let auswahl = summen::auswaehlen(h, &filter)?;
    let mut summe: HashMap<Option<i64>, Cent> = HashMap::new();
    for p in auswahl.posten.iter().filter(|p| !p.umbuchung) {
        // Ohne Kategorie zählen nur Ausgaben (ein Eingang ohne Kategorie ist kein Konsum).
        if p.kategorie_id.is_none() && !p.ist_ausgabe() {
            continue;
        }
        *summe.entry(p.kategorie_id).or_insert(Cent::NULL) += -p.betrag;
    }
    let je_kategorie = auswahl
        .kategorien
        .iter()
        .filter_map(|k| {
            summe
                .get(&Some(k.id))
                .map(|s| (k.clone(), z.gilt(k.id), *s))
        })
        .collect();
    Ok(Eigene {
        je_kategorie,
        ohne_kategorie: summe.get(&None).copied().unwrap_or(Cent::NULL),
    })
}

struct Rahmen<'a> {
    groesse: usize,
    monate: &'a [Monat],
}

impl Rahmen<'_> {
    fn n(&self) -> i64 {
        self.monate.len() as i64
    }

    /// Baut eine Zeile aus den Kategoriesummen eines Bereichs (oder aller).
    #[allow(clippy::too_many_arguments)]
    fn zeile(
        &self,
        kennung: &str,
        titel: &str,
        amtlich: &str,
        teile: &[(String, Cent)],
        zugeordnet: bool,
        durchschnitt: Cent,
        kategorien: String,
    ) -> VergleichZeile {
        let durchschnitt_kennzahl = Kennzahl {
            schluessel: schluessel::durchschnitt(kennung, self.groesse),
            titel: format!("{titel} – Durchschnitt"),
            betrag: durchschnitt.into(),
            rechenweg: vec![zeile(
                format!(
                    "{amtlich}: Haushalte mit {}, je Monat (Destatis, Laufende Wirtschaftsrechnungen {STATISTIK_JAHR})",
                    groesse_text(self.groesse)
                ),
                durchschnitt,
            )],
            untertitel: None,
        };
        if !zugeordnet {
            return VergleichZeile {
                kennung: kennung.into(),
                titel: titel.into(),
                amtlich: amtlich.into(),
                eigen: None,
                leer: Some("keine Kategorie zugeordnet".into()),
                durchschnitt: durchschnitt_kennzahl,
                unterschied: None,
                prozent: None,
                richtung: "leer".into(),
                eigen_hoehe: 0,
                durchschnitt_hoehe: durchschnitt.als_cent().max(0),
                kategorien,
            };
        }
        let summe: Cent = teile.iter().map(|(_, s)| *s).sum();
        let eigen = geteilt(summe, self.n());
        let mut rechenweg: Vec<RechenZeile> = teile
            .iter()
            .map(|(name, s)| {
                zeile(
                    format!("{name}: Ausgaben in {}", monate_text(self.monate)),
                    *s,
                )
            })
            .collect();
        if teile.is_empty() {
            rechenweg.push(zeile(
                format!("Keine Ausgaben in {}", monate_text(self.monate)),
                Cent::NULL,
            ));
        }
        if teile.len() > 1 {
            rechenweg.push(zeile("Zusammen", summe));
        }
        rechenweg.push(zeile(
            format!(
                "Geteilt durch {} {} (auf Cent gerundet)",
                self.n(),
                if self.n() == 1 { "Monat" } else { "Monate" }
            ),
            eigen,
        ));
        let unterschied = eigen - durchschnitt;
        VergleichZeile {
            kennung: kennung.into(),
            titel: titel.into(),
            amtlich: amtlich.into(),
            eigen: Some(Kennzahl {
                schluessel: schluessel::eigen(kennung),
                titel: format!("{titel} – eigene Ausgaben je Monat"),
                betrag: eigen.into(),
                rechenweg,
                untertitel: None,
            }),
            leer: None,
            unterschied: Some(Kennzahl {
                schluessel: schluessel::unterschied(kennung, self.groesse),
                titel: format!("{titel} – Unterschied zum Durchschnitt"),
                betrag: mit_vorzeichen(unterschied),
                rechenweg: vec![
                    zeile("Eigene Ausgaben je Monat", eigen),
                    zeile(
                        format!(
                            "minus Durchschnitt der Haushalte mit {}",
                            groesse_text(self.groesse)
                        ),
                        -durchschnitt,
                    ),
                ],
                untertitel: None,
            }),
            prozent: prozent_text(unterschied, durchschnitt),
            richtung: match unterschied.als_cent() {
                0 => "gleich",
                u if u > 0 => "mehr",
                _ => "weniger",
            }
            .into(),
            eigen_hoehe: eigen.als_cent().max(0),
            durchschnitt_hoehe: durchschnitt.als_cent().max(0),
            kategorien,
            durchschnitt: durchschnitt_kennzahl,
        }
    }
}

fn aufzaehlung(namen: &[String]) -> String {
    match namen.split_last() {
        None => String::new(),
        Some((letzter, [])) => letzter.clone(),
        Some((letzter, davor)) => format!("{} und {letzter}", davor.join(", ")),
    }
}

/// Die fertige Ansicht „Vergleich mit Durchschnittshaushalten“.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<VergleichAnsicht> {
    let statistik = statistik()?;
    let groesse = haushaltsgroesse(h)?;
    let monate = monate(h, heute)?;
    let zuordnungen = Zuordnungen::lesen(h)?;
    let mut a = VergleichAnsicht {
        titel: "Vergleich mit Durchschnittshaushalten".into(),
        nur_lesen: h.ist_nur_lesend(),
        groesse: groesse.map_or("0".into(), |g| g.to_string()),
        groessen: GROESSEN
            .iter()
            .map(|(k, t)| Auswahlpunkt {
                wert: (*k).into(),
                text: (*t).into(),
            })
            .collect(),
        frage: None,
        personen_hinweis: personen_hinweis(h)?,
        zeitraum: String::new(),
        vergleichsgruppe: String::new(),
        leer: None,
        gesamt: None,
        zeilen: Vec::new(),
        skala_max: 0,
        hinweise: Vec::new(),
        nicht_verglichen: String::new(),
        erklaerung: vec![
            "Der Durchschnitt gilt für alle Haushalte dieser Größe in Deutschland – unabhängig von Einkommen, Wohnort und Alter. Er ist keine Empfehlung und kein Richtwert.".into(),
            "Wohnen: Bei Haushalten im eigenen Haus oder in der eigenen Wohnung rechnet die Statistik eine unterstellte Miete mit ein. Wer im Eigentum wohnt, liegt hier deshalb meist scheinbar weit unter dem Durchschnitt.".into(),
            format!("Die Vergleichswerte stammen aus dem Jahr {STATISTIK_JAHR}; die eigenen Ausgaben aus den letzten zwölf abgeschlossenen Monaten. Preise können sich seitdem geändert haben."),
            "Eigene Ausgaben zählen netto: Eine Erstattung senkt die Kategorie ihres Kaufs. Umbuchungen zwischen eigenen Konten zählen nie.".into(),
            "Welcher Bereich für eine Kategorie gilt, lässt sich unter System › Kategorien und Regeln in der Kategorie ändern (Feld „Bereich für den Vergleich“).".into(),
        ],
        quelle: QUELLE.into(),
        lizenz: LIZENZ.into(),
    };
    let Some(groesse) = groesse else {
        a.frage = Some("Wie viele Personen leben im Haushalt?".into());
        return Ok(a);
    };
    a.vergleichsgruppe = format!(
        "Haushalte mit {} · Statistik {STATISTIK_JAHR}",
        groesse_text(groesse)
    );
    if monate.len() < MONATE_MINDESTENS {
        a.leer = Some(match monate.len() {
            0 => format!(
                "Noch kein Vergleich: Es gibt noch keinen abgeschlossenen Monat mit Buchungen. Ab {MONATE_MINDESTENS} abgeschlossenen Monaten wird verglichen."
            ),
            1 => format!(
                "Noch kein Vergleich: Bisher gibt es Buchungen nur für einen abgeschlossenen Monat ({}). Ab {MONATE_MINDESTENS} abgeschlossenen Monaten wird verglichen – ein einzelner Monat sagt zu wenig.",
                monate[0].titel()
            ),
            n => format!(
                "Noch kein Vergleich: Bisher gibt es Buchungen nur für {n} abgeschlossene Monate. Ab {MONATE_MINDESTENS} abgeschlossenen Monaten wird verglichen."
            ),
        });
        return Ok(a);
    }
    a.zeitraum = format!("Durchschnitt aus {}", monate_text(&monate));
    let eigene = eigene(h, &zuordnungen, &monate)?;
    let rahmen = Rahmen {
        groesse,
        monate: &monate,
    };

    // Welche Kategorien gehören wohin? Auch solche ohne Buchungen im Zeitraum (für „zugeordnet“).
    let zugeordnet = |ziel: Zuordnung| -> Vec<&Kategorie> {
        zuordnungen
            .kategorien
            .iter()
            .filter(|k| k.aktiv && zuordnungen.gilt(k.id) == Some(ziel))
            .collect()
    };
    for b in Bereich::ALLE {
        let ziel = Zuordnung::Bereich(b);
        let teile: Vec<(String, Cent)> = eigene
            .je_kategorie
            .iter()
            .filter(|(_, z, _)| *z == Some(ziel))
            .map(|(k, _, s)| (k.pfad.clone(), *s))
            .collect();
        let kategorien = zugeordnet(ziel);
        let namen: Vec<String> = kategorien.iter().map(|k| k.pfad.clone()).collect();
        a.zeilen.push(rahmen.zeile(
            b.kennung(),
            b.titel(),
            b.amtlich(),
            &teile,
            !kategorien.is_empty() || !teile.is_empty(),
            statistik.wert(b, groesse),
            namen.join(", "),
        ));
    }

    // Gesamt: alle Bereiche und „nur in der Gesamtsumme“.
    let teile_gesamt: Vec<(String, Cent)> = {
        let mut je: Vec<(String, Cent)> = Vec::new();
        for z in a.zeilen.iter().filter(|z| z.eigen.is_some()) {
            let summe: Cent = eigene
                .je_kategorie
                .iter()
                .filter(|(_, zu, _)| {
                    matches!(zu, Some(Zuordnung::Bereich(b)) if b.kennung() == z.kennung)
                })
                .map(|(_, _, s)| *s)
                .sum();
            je.push((z.titel.clone(), summe));
        }
        for (k, _, s) in eigene
            .je_kategorie
            .iter()
            .filter(|(_, z, _)| *z == Some(Zuordnung::NurGesamt))
        {
            je.push((format!("{} (nur in der Gesamtsumme)", k.pfad), *s));
        }
        je
    };
    a.gesamt = Some(rahmen.zeile(
        INSGESAMT,
        "Konsumausgaben insgesamt",
        "Private Konsumausgaben insgesamt",
        &teile_gesamt,
        true,
        statistik.gesamt(groesse),
        String::new(),
    ));
    a.skala_max = a
        .zeilen
        .iter()
        .flat_map(|z| [z.eigen_hoehe, z.durchschnitt_hoehe])
        .max()
        .unwrap_or(0);

    // Sichtbare Hinweise.
    if monate.len() < MONATE_HOECHSTENS as usize {
        a.hinweise.push(VergleichHinweis {
            text: format!(
                "Vorläufig: Der eigene Durchschnitt stammt erst aus {} – einzelne große Ausgaben fallen stärker ins Gewicht als in einem ganzen Jahr.",
                monate_text(&monate)
            ),
            ton: "achtung".into(),
        });
    }
    let offen: Vec<&(Kategorie, Option<Zuordnung>, Cent)> = eigene
        .je_kategorie
        .iter()
        .filter(|(_, z, s)| z.is_none() && *s != Cent::NULL)
        .collect();
    if !offen.is_empty() {
        let summe: Cent = offen.iter().map(|(_, _, s)| *s).sum();
        let namen: Vec<String> = offen
            .iter()
            .map(|(k, _, _)| format!("„{}“", k.pfad))
            .collect();
        a.hinweise.push(VergleichHinweis {
            text: format!(
                "Noch keinem Bereich zugeordnet und deshalb nicht enthalten: {} – zusammen {} je Monat. Zuordnen unter System › Kategorien und Regeln.",
                aufzaehlung(&namen),
                geteilt(summe, rahmen.n()).anzeigen()
            ),
            ton: "achtung".into(),
        });
    }
    if eigene.ohne_kategorie != Cent::NULL {
        a.hinweise.push(VergleichHinweis {
            text: format!(
                "Ausgaben ohne Kategorie sind nicht enthalten: {} je Monat. Erst mit Kategorie zählen sie in einem Bereich.",
                geteilt(eigene.ohne_kategorie, rahmen.n()).anzeigen()
            ),
            ton: "achtung".into(),
        });
    }
    let nicht: Vec<String> = zuordnungen
        .kategorien
        .iter()
        .filter(|k| k.aktiv && k.richtung == "ausgabe" && k.eltern_id.is_none())
        .filter(|k| zuordnungen.gilt(k.id) == Some(Zuordnung::Nicht))
        .map(|k| k.name.clone())
        .collect();
    a.nicht_verglichen = if nicht.is_empty() {
        "Nicht verglichen werden Einnahmen und Umbuchungen zwischen eigenen Konten.".into()
    } else {
        format!(
            "Nicht verglichen (kein Konsum im Sinn der Statistik): {} – dazu Einnahmen und Umbuchungen.",
            nicht.join(", ")
        )
    };
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabelle_wird_gelesen_euro_zu_cent() {
        let s = statistik().unwrap();
        assert_eq!(s.bereiche.len(), 12);
        assert_eq!(s.gesamt(1), Cent::new(209_700));
        assert_eq!(s.gesamt(3), Cent::new(454_600));
        // 5 und mehr = letzte Spalte; größere Angaben zählen auch dort.
        assert_eq!(s.gesamt(5), Cent::new(541_900));
        assert_eq!(s.gesamt(9), Cent::new(541_900));
        assert_eq!(s.wert(Bereich::Nahrung, 2), Cent::new(52_200));
        assert_eq!(s.wert(Bereich::Finanz, 4), Cent::new(600));
        assert_eq!(s.wert(Bereich::Wohnen, 5), Cent::new(180_400));
    }

    /// Die Bereiche ergeben je Spalte die Gesamtzeile – bis auf Rundung der veröffentlichten
    /// ganzen Euro (zwölf Bereiche, also höchstens 6 €).
    #[test]
    fn bereiche_ergeben_die_gesamtsumme() {
        let s = statistik().unwrap();
        for spalte in 0..6 {
            let summe: i64 = s.bereiche.iter().map(|(_, w)| w[spalte].als_cent()).sum();
            let gesamt = s.gesamt[spalte].als_cent();
            assert!(
                (summe - gesamt).abs() <= 600,
                "Spalte {spalte}: {summe} gegen {gesamt}"
            );
        }
    }

    #[test]
    fn quelle_und_stand_stehen_in_der_datei() {
        assert!(DATEN.contains("Statistisches Bundesamt (Destatis)"));
        assert!(DATEN.contains(&format!(
            "Laufende Wirtschaftsrechnungen (LWR) {STATISTIK_JAHR}"
        )));
        assert!(DATEN.contains(&format!("Stand {STATISTIK_STAND}")));
        assert!(QUELLE.contains(STATISTIK_STAND));
        assert!(LIZENZ.starts_with("Datenlizenz Deutschland – Namensnennung – Version 2.0"));
    }

    #[test]
    fn kaputte_tabellen_werden_abgelehnt() {
        assert!(statistik_lesen("").is_err());
        assert!(statistik_lesen("bereich;insgesamt;1;2;3;4;5+\nGesundheit;1;2;3;4;5;6").is_err());
        assert!(statistik_lesen("falsch\n").is_err());
        let ohne_gesamt: String = DATEN
            .lines()
            .filter(|z| !z.starts_with("Private"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(statistik_lesen(&ohne_gesamt).is_err());
        let komma = DATEN.replace("Gesundheit;111", "Gesundheit;111,5");
        assert!(statistik_lesen(&komma).is_err());
        let doppelt = format!("{DATEN}\nGesundheit;1;2;3;4;5;6");
        assert!(statistik_lesen(&doppelt).is_err());
    }

    #[test]
    fn standard_je_kennung_und_von_der_hauptkategorie() {
        use Zuordnung::*;
        assert_eq!(
            standard("wohnen.miete"),
            Some(Bereich(super::Bereich::Wohnen))
        );
        assert_eq!(
            standard("wohnen.einrichtung"),
            Some(Bereich(super::Bereich::Innenausstattung))
        );
        assert_eq!(
            standard("energie.strom"),
            Some(Bereich(super::Bereich::Wohnen))
        );
        assert_eq!(standard("versicherungen.kfz"), Some(Nicht));
        assert_eq!(standard("kredite"), Some(Nicht));
        assert_eq!(standard("bargeld"), Some(NurGesamt));
        assert_eq!(standard("sonstiges.spenden"), Some(Nicht));
        assert_eq!(standard("gibt_es_nicht"), None);
    }

    #[test]
    fn prozent_und_rundung() {
        assert_eq!(
            prozent_text(Cent::new(1200), Cent::new(10000)).as_deref(),
            Some("+12 %")
        );
        assert_eq!(
            prozent_text(Cent::new(-850), Cent::new(10000)).as_deref(),
            Some("−9 %")
        );
        assert_eq!(
            prozent_text(Cent::new(40), Cent::new(10000)).as_deref(),
            Some("±0 %")
        );
        assert_eq!(prozent_text(Cent::new(40), Cent::NULL), None);
        assert_eq!(geteilt(Cent::new(1000), 3), Cent::new(333));
        assert_eq!(geteilt(Cent::new(2000), 3), Cent::new(667));
        assert_eq!(geteilt(Cent::new(-2000), 3), Cent::new(-667));
        assert_eq!(mit_vorzeichen(Cent::new(12000)).text, "+120,00 €");
        assert_eq!(mit_vorzeichen(Cent::new(-8000)).text, "−80,00 €");
        assert_eq!(mit_vorzeichen(Cent::NULL).text, "0,00 €");
    }
}
