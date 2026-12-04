//! Die Abfrage einer Auswertung: fester Vorrat an Kennzahlen, Gruppen, Zeiträumen, Filtern und
//! Darstellungen. Dieselbe Form kommt von der Seite (fertige Ansichten, Filter-Chips), aus der
//! Stichwort-Erkennung und von der KI – und wird hier streng geprüft.

use crate::datum::{self, Tag};
use crate::kategorien::{self, Kategorie};
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use time::Duration;

/// Was gezählt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kennzahl {
    Ausgaben,
    Einnahmen,
    /// Einnahmen und Ausgaben nebeneinander (zwei Reihen).
    EinnahmenAusgaben,
    /// Einnahmen minus Ausgaben.
    Ueberschuss,
    /// Stand aller (gewählten) Konten am Ende jedes Abschnitts.
    Kontostand,
    /// Bargeld abgehoben (Umbuchung auf ein Bargeldkonto oder Kategorie „Bargeld“).
    Barabhebungen,
}

impl Kennzahl {
    pub const ALLE: [Kennzahl; 6] = [
        Kennzahl::Ausgaben,
        Kennzahl::Einnahmen,
        Kennzahl::EinnahmenAusgaben,
        Kennzahl::Ueberschuss,
        Kennzahl::Kontostand,
        Kennzahl::Barabhebungen,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Kennzahl::Ausgaben => "ausgaben",
            Kennzahl::Einnahmen => "einnahmen",
            Kennzahl::EinnahmenAusgaben => "einnahmen_ausgaben",
            Kennzahl::Ueberschuss => "ueberschuss",
            Kennzahl::Kontostand => "kontostand",
            Kennzahl::Barabhebungen => "barabhebungen",
        }
    }

    pub fn aus_kennung(text: &str) -> Option<Kennzahl> {
        Kennzahl::ALLE.into_iter().find(|k| k.kennung() == text)
    }

    pub fn text(self) -> &'static str {
        match self {
            Kennzahl::Ausgaben => "Ausgaben",
            Kennzahl::Einnahmen => "Einnahmen",
            Kennzahl::EinnahmenAusgaben => "Einnahmen und Ausgaben",
            Kennzahl::Ueberschuss => "Überschuss",
            Kennzahl::Kontostand => "Kontostand",
            Kennzahl::Barabhebungen => "Barabhebungen",
        }
    }
}

/// Wonach aufgeteilt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gruppe {
    Gesamt,
    Kategorie,
    Unterkategorie,
    Monat,
    Woche,
    Gegenpartei,
    Konto,
    Person,
    /// Schritt 8 · S: nach Schlagwort (eine Buchung mit mehreren zählt bei jedem).
    Schlagwort,
}

impl Gruppe {
    pub const ALLE: [Gruppe; 9] = [
        Gruppe::Kategorie,
        Gruppe::Unterkategorie,
        Gruppe::Monat,
        Gruppe::Woche,
        Gruppe::Gegenpartei,
        Gruppe::Konto,
        Gruppe::Person,
        Gruppe::Schlagwort,
        Gruppe::Gesamt,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Gruppe::Gesamt => "gesamt",
            Gruppe::Kategorie => "kategorie",
            Gruppe::Unterkategorie => "unterkategorie",
            Gruppe::Monat => "monat",
            Gruppe::Woche => "woche",
            Gruppe::Gegenpartei => "gegenpartei",
            Gruppe::Konto => "konto",
            Gruppe::Person => "person",
            Gruppe::Schlagwort => "schlagwort",
        }
    }

    pub fn aus_kennung(text: &str) -> Option<Gruppe> {
        Gruppe::ALLE.into_iter().find(|g| g.kennung() == text)
    }

    /// „nach Kategorie“, „je Monat“ …
    pub fn text(self) -> &'static str {
        match self {
            Gruppe::Gesamt => "insgesamt",
            Gruppe::Kategorie => "nach Kategorie",
            Gruppe::Unterkategorie => "nach Unterkategorie",
            Gruppe::Monat => "je Monat",
            Gruppe::Woche => "je Woche",
            Gruppe::Gegenpartei => "nach Gegenpartei",
            Gruppe::Konto => "nach Konto",
            Gruppe::Person => "nach Person",
            Gruppe::Schlagwort => "nach Schlagwort",
        }
    }

    pub fn ist_zeit(self) -> bool {
        matches!(self, Gruppe::Monat | Gruppe::Woche)
    }
}

/// Wie gezeigt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Darstellung {
    Ring,
    Balken,
    Gestapelt,
    Linie,
    Tabelle,
}

impl Darstellung {
    pub const ALLE: [Darstellung; 5] = [
        Darstellung::Ring,
        Darstellung::Balken,
        Darstellung::Gestapelt,
        Darstellung::Linie,
        Darstellung::Tabelle,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Darstellung::Ring => "ring",
            Darstellung::Balken => "balken",
            Darstellung::Gestapelt => "gestapelt",
            Darstellung::Linie => "linie",
            Darstellung::Tabelle => "tabelle",
        }
    }

    pub fn aus_kennung(text: &str) -> Option<Darstellung> {
        Darstellung::ALLE.into_iter().find(|d| d.kennung() == text)
    }

    pub fn text(self) -> &'static str {
        match self {
            Darstellung::Ring => "Ring",
            Darstellung::Balken => "Balken",
            Darstellung::Gestapelt => "Gestapelt",
            Darstellung::Linie => "Linie",
            Darstellung::Tabelle => "Tabelle",
        }
    }
}

/// Standard-Zeitraum, wenn keiner genannt ist.
pub const STANDARD_ZEITRAUM: &str = "dieses_jahr";

fn standard_zeitraum() -> String {
    STANDARD_ZEITRAUM.into()
}

/// Eine Auswertung. Leere Texte und leere Listen heißen „alle“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Abfrage {
    pub kennzahl: Kennzahl,
    pub gruppe: Gruppe,
    /// Zweite Aufteilung (Reihen), nur mit „je Monat“/„je Woche“: Kategorie, Konto oder Person.
    #[serde(default)]
    pub aufteilung: Option<Gruppe>,
    /// „dieser_monat“, „letzter_monat“, „letzte_3_monate“, „letzte_6_monate“, „letzte_12_monate“,
    /// „dieses_jahr“, „letztes_jahr“, „2026“, „2026-11“ oder „2026-01-01..2026-03-31“.
    #[serde(default = "standard_zeitraum")]
    pub zeitraum: String,
    #[serde(default)]
    pub konto: Option<i64>,
    /// „“ = alle, „gemeinsam“, „person:<id>“ – wie in Geld › Buchungen.
    #[serde(default)]
    pub person: String,
    /// Kennung der Kategorie („mobilitaet.tanken“), „id:42“ ohne Kennung oder „ohne“.
    #[serde(default)]
    pub kategorien: Vec<String>,
    /// Sucht in Gegenpartei, Verwendungszweck und Notiz.
    #[serde(default)]
    pub text: String,
    /// Fehlt sie oder passt sie nicht, wählt das Programm die erste passende.
    #[serde(default)]
    pub darstellung: Option<Darstellung>,
    /// Schritt 8 · S: Schlagwörter (Namen) oder „ohne“; ein Posten passt, wenn er eines trägt.
    #[serde(default)]
    pub schlagwoerter: Vec<String>,
    /// Schritt 8 · S: Vorjahresvergleich – zweite Reihe mit demselben Zeitraum ein Jahr früher.
    #[serde(default)]
    pub vorjahr: bool,
}

impl Abfrage {
    pub fn neu(kennzahl: Kennzahl, gruppe: Gruppe) -> Abfrage {
        Abfrage {
            kennzahl,
            gruppe,
            aufteilung: None,
            zeitraum: standard_zeitraum(),
            konto: None,
            person: String::new(),
            kategorien: Vec::new(),
            text: String::new(),
            darstellung: None,
            schlagwoerter: Vec::new(),
            vorjahr: false,
        }
    }

    /// Name der Abfrage ohne Darstellung (gleiche Zahlen, andere Darstellung = gleicher Name).
    /// Die Vorschau sucht damit vorbereitete Ergebnisse; dieselbe Form baut `app/src/vorschau/auswertung.ts`.
    /// Schlagwörter und Vorjahr hängen nur an, wenn gesetzt – frühere Namen bleiben gleich.
    pub fn schluessel(&self) -> String {
        let mut s = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}",
            self.kennzahl.kennung(),
            self.gruppe.kennung(),
            self.aufteilung.map(Gruppe::kennung).unwrap_or_default(),
            self.zeitraum,
            self.konto.map(|k| k.to_string()).unwrap_or_default(),
            self.person,
            self.kategorien.join(","),
            self.text.trim()
        );
        if !self.schlagwoerter.is_empty() {
            s.push_str(&format!("|sw={}", self.schlagwoerter.join(",")));
        }
        if self.vorjahr {
            s.push_str("|vorjahr");
        }
        s
    }
}

/// Ein aufgelöster Zeitraum, beide Tage eingeschlossen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spanne {
    pub von: Tag,
    pub bis: Tag,
    /// „November 2026“, „2026“, „01.01.2026 – 31.03.2026“
    pub text: String,
}

fn monat_spanne(m: Monat) -> Spanne {
    Spanne {
        von: m.erster(),
        bis: m.letzter(),
        text: m.titel(),
    }
}

fn jahr_spanne(jahr: i32) -> Option<Spanne> {
    let von = time::Date::from_calendar_date(jahr, time::Month::January, 1).ok()?;
    let bis = time::Date::from_calendar_date(jahr, time::Month::December, 31).ok()?;
    Some(Spanne {
        von,
        bis,
        text: jahr.to_string(),
    })
}

/// Schritt 8 · S: Derselbe Zeitraum ein Jahr früher. Ganze Monate bleiben ganze Monate (Februar
/// 2025 → 01.–29.02.2024 im Schaltjahr); sonst wandert jeder Tag ein Jahr zurück, der 29.02.
/// wird zum 28.02.
pub fn vorjahr_spanne(s: &Spanne) -> Spanne {
    let zurueck = |t: Tag| {
        time::Date::from_calendar_date(t.year() - 1, t.month(), t.day()).unwrap_or_else(|_| {
            time::Date::from_calendar_date(t.year() - 1, t.month(), t.day() - 1)
                .expect("28. gibt es immer")
        })
    };
    let ganze_monate = s.von.day() == 1 && Monat::von(s.bis).letzter() == s.bis;
    let (von, bis) = if ganze_monate {
        let bis_monat = Monat::von(s.bis).plus(-12);
        (Monat::von(s.von).plus(-12).erster(), bis_monat.letzter())
    } else {
        (zurueck(s.von), zurueck(s.bis))
    };
    let ganzes_jahr = ganze_monate
        && von.month() == time::Month::January
        && bis.month() == time::Month::December
        && von.year() == bis.year();
    let text = if ganzes_jahr {
        von.year().to_string()
    } else if ganze_monate && Monat::von(von) == Monat::von(bis) {
        Monat::von(von).titel()
    } else if ganze_monate {
        format!("{} – {}", Monat::von(von).titel(), Monat::von(bis).titel())
    } else {
        format!("{} – {}", datum::anzeigen(von), datum::anzeigen(bis))
    };
    Spanne { von, bis, text }
}

/// Zeiträume, die die Seite immer anbietet (Kennung, Klartext).
pub const ZEITRAEUME: &[(&str, &str)] = &[
    ("dieser_monat", "Dieser Monat"),
    ("letzter_monat", "Letzter Monat"),
    ("letzte_3_monate", "Letzte 3 Monate"),
    ("letzte_6_monate", "Letzte 6 Monate"),
    ("letzte_12_monate", "Letzte 12 Monate"),
    ("dieses_jahr", "Dieses Jahr"),
    ("letztes_jahr", "Letztes Jahr"),
];

/// Löst einen Zeitraum relativ zu `heute` auf. `None`: unbekannte oder unmögliche Angabe.
pub fn zeitraum_aufloesen(wert: &str, heute: Tag) -> Option<Spanne> {
    let w = wert.trim();
    let jetzt = Monat::von(heute);
    let letzte = |n: i32| {
        let erster = jetzt.plus(-(n - 1));
        Spanne {
            von: erster.erster(),
            bis: jetzt.letzter(),
            text: format!("{} – {}", erster.titel(), jetzt.titel()),
        }
    };
    match w {
        "dieser_monat" => return Some(monat_spanne(jetzt)),
        "letzter_monat" => return Some(monat_spanne(jetzt.plus(-1))),
        "letzte_3_monate" => return Some(letzte(3)),
        "letzte_6_monate" => return Some(letzte(6)),
        "letzte_12_monate" => return Some(letzte(12)),
        "dieses_jahr" => return jahr_spanne(heute.year()),
        "letztes_jahr" => return jahr_spanne(heute.year() - 1),
        _ => {}
    }
    if w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()) {
        let jahr: i32 = w.parse().ok()?;
        return (1900..=2200)
            .contains(&jahr)
            .then(|| jahr_spanne(jahr))
            .flatten();
    }
    if w.len() == 7
        && let Some(m) = Monat::lesen(w)
    {
        return Some(monat_spanne(m));
    }
    let (a, b) = w.split_once("..")?;
    let von = datum::lesen(a)?;
    let bis = datum::lesen(b)?;
    if bis < von || (bis - von).whole_days() > 3700 {
        return None;
    }
    Some(Spanne {
        von,
        bis,
        text: format!("{} – {}", datum::anzeigen(von), datum::anzeigen(bis)),
    })
}

/// Schreibt einen Zeitraum in die feste Form („2026-01-01..2026-03-31“ statt deutscher Tage).
pub fn zeitraum_normal(wert: &str, heute: Tag) -> Option<String> {
    let w = wert.trim();
    zeitraum_aufloesen(w, heute)?;
    if let Some((a, b)) = w.split_once("..") {
        let (von, bis) = (datum::lesen(a)?, datum::lesen(b)?);
        // Ganze Monate und Jahre in ihrer kurzen Form.
        if von.day() == 1 && Monat::von(von) == Monat::von(bis) && Monat::von(bis).letzter() == bis
        {
            return Some(Monat::von(von).text());
        }
        if von.day() == 1
            && von.month() == time::Month::January
            && bis.year() == von.year()
            && bis.month() == time::Month::December
            && bis.day() == 31
        {
            return Some(von.year().to_string());
        }
        return Some(format!("{}..{}", datum::iso(von), datum::iso(bis)));
    }
    Some(w.to_string())
}

/// Klartext eines Zeitraums für Auswahl und Chips: „Dieses Jahr (2026)“, „November 2026“.
pub fn zeitraum_text(wert: &str, heute: Tag) -> String {
    let Some(s) = zeitraum_aufloesen(wert, heute) else {
        return wert.to_string();
    };
    match ZEITRAEUME.iter().find(|(k, _)| *k == wert) {
        Some((_, name)) => format!("{name} ({})", s.text),
        None => s.text,
    }
}

/// Eine gewählte Kategorie, aufgelöst.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KategorieWahl {
    /// Buchungen ohne Kategorie.
    Ohne,
    /// Diese Kategorie samt Unterkategorien.
    Kategorie {
        id: i64,
        name: String,
        ids: Vec<i64>,
    },
}

/// Wert einer Kategorie in der Abfrage: Kennung, sonst „id:42“.
pub fn kategorie_wert(k: &Kategorie) -> String {
    k.kennung.clone().unwrap_or_else(|| format!("id:{}", k.id))
}

/// Findet eine Kategorie über ihren Wert in der Abfrage.
pub fn kategorie_finden<'a>(alle: &'a [Kategorie], wert: &str) -> Option<&'a Kategorie> {
    let w = wert.trim();
    match w.strip_prefix("id:").and_then(|i| i.parse::<i64>().ok()) {
        Some(id) => alle.iter().find(|k| k.id == id),
        None => alle.iter().find(|k| k.kennung.as_deref() == Some(w)),
    }
}

/// Die geprüfte Abfrage mit allem, was das Rechnen braucht.
#[derive(Clone, Debug)]
pub struct Geprueft {
    pub abfrage: Abfrage,
    pub spanne: Spanne,
    pub kategorien: Vec<KategorieWahl>,
    pub darstellungen: Vec<Darstellung>,
    /// Sätze, wenn etwas angepasst wurde (z. B. „Kontostand lässt sich nicht nach Kategorie …“).
    pub angepasst: Vec<String>,
    /// Schritt 8 · S: die gewählten Schlagwörter, aufgelöst.
    pub schlagwoerter: crate::schlagwoerter::Wahl,
}

/// Welche Darstellungen passen? Die erste ist der Standard.
pub fn darstellungen(
    kennzahl: Kennzahl,
    gruppe: Gruppe,
    aufteilung: Option<Gruppe>,
) -> Vec<Darstellung> {
    darstellungen_mit(kennzahl, gruppe, aufteilung, false)
}

/// Wie [`darstellungen`], mit Vorjahresvergleich (Schritt 8 · S): Dann gibt es weder Ring noch
/// gestapelte Säulen – Jahr und Vorjahr stehen nebeneinander. Schlagwörter überlappen (eine
/// Buchung kann mehrere tragen); darum auch dort weder Ring noch Stapel.
pub fn darstellungen_mit(
    kennzahl: Kennzahl,
    gruppe: Gruppe,
    aufteilung: Option<Gruppe>,
    vorjahr: bool,
) -> Vec<Darstellung> {
    let mut liste = darstellungen_grund(kennzahl, gruppe, aufteilung);
    if vorjahr || gruppe == Gruppe::Schlagwort || aufteilung == Some(Gruppe::Schlagwort) {
        liste.retain(|d| !matches!(d, Darstellung::Ring | Darstellung::Gestapelt));
        if gruppe.ist_zeit() && !liste.contains(&Darstellung::Balken) {
            liste.insert(0, Darstellung::Balken);
        }
    }
    liste
}

fn darstellungen_grund(
    kennzahl: Kennzahl,
    gruppe: Gruppe,
    aufteilung: Option<Gruppe>,
) -> Vec<Darstellung> {
    use Darstellung::*;
    if gruppe.ist_zeit() {
        if aufteilung.is_some() {
            if kennzahl == Kennzahl::Kontostand || kennzahl == Kennzahl::Ueberschuss {
                return vec![Linie, Tabelle];
            }
            return vec![Gestapelt, Linie, Tabelle];
        }
        if kennzahl == Kennzahl::Kontostand {
            return vec![Linie, Balken, Tabelle];
        }
        return vec![Balken, Linie, Tabelle];
    }
    match kennzahl {
        Kennzahl::Ausgaben | Kennzahl::Einnahmen | Kennzahl::Barabhebungen
            if gruppe != Gruppe::Gesamt =>
        {
            vec![Ring, Balken, Tabelle]
        }
        _ => vec![Balken, Tabelle],
    }
}

fn konto_vorhanden(h: &Haushalt, id: i64) -> Ergebnis<bool> {
    Ok(h.conn
        .query_row("SELECT 1 FROM konto WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

fn person_vorhanden(h: &Haushalt, id: i64) -> Ergebnis<bool> {
    Ok(h.conn
        .query_row("SELECT 1 FROM person WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

/// Prüft eine Abfrage streng. Unbekannte Konten, Personen, Kategorien oder Zeiträume sind Fehler;
/// unpassende Kombinationen (z. B. Kontostand nach Kategorie) passt das Programm an und sagt es.
pub fn pruefen(h: &Haushalt, heute: Tag, a: &Abfrage) -> Ergebnis<Geprueft> {
    let mut abfrage = a.clone();
    let mut angepasst = Vec::new();
    abfrage.zeitraum = zeitraum_normal(&abfrage.zeitraum, heute).ok_or_else(|| {
        Fehler::Ungueltig(format!(
            "Den Zeitraum „{}“ kennt das Programm nicht.",
            a.zeitraum
        ))
    })?;
    let spanne = zeitraum_aufloesen(&abfrage.zeitraum, heute).expect("eben geprüft");

    if let Some(k) = abfrage.konto
        && !konto_vorhanden(h, k)?
    {
        return Err(Fehler::Ungueltig("Dieses Konto gibt es nicht.".into()));
    }
    abfrage.person = abfrage.person.trim().to_string();
    match abfrage.person.as_str() {
        "" | "gemeinsam" => {}
        p => {
            let id = p
                .strip_prefix("person:")
                .and_then(|i| i.parse::<i64>().ok())
                .ok_or_else(|| Fehler::Ungueltig("Unbekannte Person im Filter.".into()))?;
            if !person_vorhanden(h, id)? {
                return Err(Fehler::Ungueltig("Diese Person gibt es nicht.".into()));
            }
        }
    }
    abfrage.text = abfrage.text.trim().chars().take(80).collect();

    let alle = kategorien::alle(h)?;
    let mut wahl = Vec::new();
    let mut werte = Vec::new();
    for w in &abfrage.kategorien {
        let w = w.trim();
        if w == "ohne" {
            if !wahl.contains(&KategorieWahl::Ohne) {
                wahl.push(KategorieWahl::Ohne);
                werte.push("ohne".to_string());
            }
            continue;
        }
        let k = kategorie_finden(&alle, w)
            .ok_or_else(|| Fehler::Ungueltig(format!("Die Kategorie „{w}“ gibt es nicht.")))?;
        let wert = kategorie_wert(k);
        if werte.contains(&wert) {
            continue;
        }
        let mut ids = vec![k.id];
        ids.extend(
            alle.iter()
                .filter(|x| x.eltern_id == Some(k.id))
                .map(|x| x.id),
        );
        wahl.push(KategorieWahl::Kategorie {
            id: k.id,
            name: k.pfad.clone(),
            ids,
        });
        werte.push(wert);
    }
    abfrage.kategorien = werte;

    // Schritt 8 · S: Schlagwörter über ihren Namen (Groß/klein egal), „ohne“ = ohne Schlagwort.
    let mut sw_werte: Vec<String> = Vec::new();
    let mut sw_wahl = crate::schlagwoerter::Wahl::default();
    for w in &abfrage.schlagwoerter {
        let w = w.trim();
        let wert = if w == "ohne" {
            sw_wahl.ohne = true;
            "ohne".to_string()
        } else {
            let s = crate::schlagwoerter::finden(h, w)?
                .ok_or_else(|| Fehler::Ungueltig(format!("Das Schlagwort „{w}“ gibt es nicht.")))?;
            if !sw_wahl.ids.contains(&s.id) {
                sw_wahl.ids.push(s.id);
            }
            s.name
        };
        if !sw_werte.contains(&wert) {
            sw_werte.push(wert);
        }
    }
    abfrage.schlagwoerter = sw_werte;

    // Kontostand kennt keine Kategorien, Gegenparteien oder Texte – nur Konten und Zeit.
    if abfrage.kennzahl == Kennzahl::Kontostand {
        if !abfrage.kategorien.is_empty()
            || !abfrage.text.is_empty()
            || !abfrage.person.is_empty()
            || !abfrage.schlagwoerter.is_empty()
        {
            angepasst.push(
                "Der Kontostand gilt für ganze Konten; Kategorie-, Text- und Personenfilter wirken hier nicht.".into(),
            );
            abfrage.kategorien.clear();
            wahl.clear();
            abfrage.text.clear();
            abfrage.person.clear();
            abfrage.schlagwoerter.clear();
            sw_wahl = crate::schlagwoerter::Wahl::default();
        }
        if !matches!(
            abfrage.gruppe,
            Gruppe::Monat | Gruppe::Woche | Gruppe::Konto | Gruppe::Gesamt
        ) {
            angepasst.push(format!(
                "Der Kontostand lässt sich nicht {} aufteilen; gezeigt wird er je Monat.",
                abfrage.gruppe.text()
            ));
            abfrage.gruppe = Gruppe::Monat;
        }
    }
    // Die zweite Aufteilung gibt es nur im zeitlichen Verlauf.
    if let Some(auf) = abfrage.aufteilung {
        let erlaubt = abfrage.gruppe.ist_zeit()
            && match abfrage.kennzahl {
                Kennzahl::Kontostand => auf == Gruppe::Konto,
                Kennzahl::EinnahmenAusgaben => false,
                _ => matches!(
                    auf,
                    Gruppe::Kategorie | Gruppe::Konto | Gruppe::Person | Gruppe::Schlagwort
                ),
            };
        if !erlaubt {
            angepasst.push(format!(
                "Eine zweite Aufteilung {} gibt es hier nicht; sie wurde weggelassen.",
                auf.text()
            ));
            abfrage.aufteilung = None;
        }
    }
    // Wochen nur für überschaubare Zeiträume.
    if abfrage.gruppe == Gruppe::Woche && (spanne.bis - spanne.von).whole_days() > 7 * 60 {
        angepasst.push("Für so lange Zeiträume wird je Monat statt je Woche gezeigt.".into());
        abfrage.gruppe = Gruppe::Monat;
    }
    // Schritt 8 · S: Der Vorjahresvergleich setzt neben jede Reihe ihr Vorjahr – mit einer zweiten
    // Aufteilung würden es zu viele Reihen.
    if abfrage.vorjahr && abfrage.aufteilung.is_some() {
        angepasst.push(
            "Mit einer zweiten Aufteilung gibt es keinen Vorjahresvergleich; er wurde ausgeschaltet."
                .into(),
        );
        abfrage.vorjahr = false;
    }
    let moegliche = darstellungen_mit(
        abfrage.kennzahl,
        abfrage.gruppe,
        abfrage.aufteilung,
        abfrage.vorjahr,
    );
    abfrage.darstellung = Some(match abfrage.darstellung {
        Some(d) if moegliche.contains(&d) => d,
        _ => moegliche[0],
    });
    Ok(Geprueft {
        abfrage,
        spanne,
        kategorien: wahl,
        darstellungen: moegliche,
        angepasst,
        schlagwoerter: sw_wahl,
    })
}

/// Montag der Woche eines Tages.
pub fn wochenanfang(tag: Tag) -> Tag {
    tag - Duration::days(tag.weekday().number_days_from_monday() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    const HEUTE: Tag = date!(2026 - 11 - 30);

    #[test]
    fn zeitraeume_relativ_zu_heute() {
        let s = zeitraum_aufloesen("dieser_monat", HEUTE).unwrap();
        assert_eq!(
            (s.von, s.bis),
            (date!(2026 - 11 - 01), date!(2026 - 11 - 30))
        );
        assert_eq!(s.text, "November 2026");
        let s = zeitraum_aufloesen("letzter_monat", HEUTE).unwrap();
        assert_eq!(
            (s.von, s.bis),
            (date!(2026 - 10 - 01), date!(2026 - 10 - 31))
        );
        // Monatswechsel über den Jahreswechsel.
        let s = zeitraum_aufloesen("letzter_monat", date!(2027 - 01 - 01)).unwrap();
        assert_eq!(
            (s.von, s.bis),
            (date!(2026 - 12 - 01), date!(2026 - 12 - 31))
        );
        let s = zeitraum_aufloesen("letzte_12_monate", HEUTE).unwrap();
        assert_eq!(
            (s.von, s.bis),
            (date!(2025 - 12 - 01), date!(2026 - 11 - 30))
        );
        assert_eq!(s.text, "Dezember 2025 – November 2026");
        let s = zeitraum_aufloesen("letztes_jahr", HEUTE).unwrap();
        assert_eq!(
            (s.von, s.bis),
            (date!(2025 - 01 - 01), date!(2025 - 12 - 31))
        );
        let s = zeitraum_aufloesen("2026-02", HEUTE).unwrap();
        assert_eq!(s.bis, date!(2026 - 02 - 28));
        let s = zeitraum_aufloesen("2026-01-15..2026-03-31", HEUTE).unwrap();
        assert_eq!(s.text, "15.01.2026 – 31.03.2026");
        assert!(zeitraum_aufloesen("2026-03-31..2026-01-01", HEUTE).is_none());
        assert!(zeitraum_aufloesen("irgendwann", HEUTE).is_none());
        assert!(zeitraum_aufloesen("2026-13", HEUTE).is_none());
    }

    #[test]
    fn zeitraum_in_fester_form() {
        assert_eq!(
            zeitraum_normal("01.11.2026..30.11.2026", HEUTE).as_deref(),
            Some("2026-11")
        );
        assert_eq!(
            zeitraum_normal("2026-01-01..2026-12-31", HEUTE).as_deref(),
            Some("2026")
        );
        assert_eq!(
            zeitraum_normal("01.01.2026..15.02.2026", HEUTE).as_deref(),
            Some("2026-01-01..2026-02-15")
        );
        assert_eq!(zeitraum_text("dieses_jahr", HEUTE), "Dieses Jahr (2026)");
    }

    #[test]
    fn darstellungen_passen_zur_gruppe() {
        assert_eq!(
            darstellungen(Kennzahl::Ausgaben, Gruppe::Kategorie, None)[0],
            Darstellung::Ring
        );
        assert_eq!(
            darstellungen(Kennzahl::Ausgaben, Gruppe::Monat, Some(Gruppe::Kategorie))[0],
            Darstellung::Gestapelt
        );
        assert!(
            !darstellungen(Kennzahl::Ueberschuss, Gruppe::Konto, None).contains(&Darstellung::Ring)
        );
        assert_eq!(
            darstellungen(Kennzahl::Kontostand, Gruppe::Monat, None)[0],
            Darstellung::Linie
        );
    }

    #[test]
    fn vorjahr_mit_monatswechsel_und_schaltjahr() {
        let s = |w: &str| zeitraum_aufloesen(w, HEUTE).unwrap();
        // Ganzer Monat: Februar 2025 → Februar 2024 mit 29 Tagen.
        let v = vorjahr_spanne(&s("2025-02"));
        assert_eq!(
            (v.von, v.bis),
            (date!(2024 - 02 - 01), date!(2024 - 02 - 29))
        );
        assert_eq!(v.text, "Februar 2024");
        // Februar im Schaltjahr → Februar mit 28 Tagen.
        let v = vorjahr_spanne(&s("2028-02"));
        assert_eq!(v.bis, date!(2027 - 02 - 28));
        // Tage: 29.02. wird zum 28.02.
        let v = vorjahr_spanne(&s("2028-02-29..2028-03-15"));
        assert_eq!(
            (v.von, v.bis),
            (date!(2027 - 02 - 28), date!(2027 - 03 - 15))
        );
        // Über den Jahreswechsel: letzte 12 Monate bis November 2026.
        let v = vorjahr_spanne(&s("letzte_12_monate"));
        assert_eq!(
            (v.von, v.bis),
            (date!(2024 - 12 - 01), date!(2025 - 11 - 30))
        );
        // Ein Monat bleibt ein ganzer Monat (31 Tage), ein Jahr ein Jahr.
        let v = vorjahr_spanne(&s("dieser_monat"));
        assert_eq!(
            (v.von, v.bis),
            (date!(2025 - 11 - 01), date!(2025 - 11 - 30))
        );
        assert_eq!(vorjahr_spanne(&s("dieses_jahr")).text, "2025");
    }

    #[test]
    fn darstellungen_ohne_ring_mit_vorjahr_oder_schlagwort() {
        let d = darstellungen_mit(Kennzahl::Ausgaben, Gruppe::Kategorie, None, true);
        assert_eq!(d, [Darstellung::Balken, Darstellung::Tabelle]);
        let d = darstellungen_mit(Kennzahl::Ausgaben, Gruppe::Schlagwort, None, false);
        assert!(!d.contains(&Darstellung::Ring));
        let d = darstellungen_mit(
            Kennzahl::Ausgaben,
            Gruppe::Monat,
            Some(Gruppe::Schlagwort),
            false,
        );
        assert_eq!(d[0], Darstellung::Balken);
        assert!(!d.contains(&Darstellung::Gestapelt));
    }

    #[test]
    fn schluessel_bleibt_ohne_neue_felder_gleich() {
        let mut a = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Monat);
        assert_eq!(a.schluessel(), "ausgaben|monat||dieses_jahr||||");
        a.schlagwoerter = vec!["Urlaub 2026".into()];
        a.vorjahr = true;
        assert_eq!(
            a.schluessel(),
            "ausgaben|monat||dieses_jahr||||".to_string() + "|sw=Urlaub 2026|vorjahr"
        );
    }

    #[test]
    fn wochenanfang_ist_montag() {
        // 30.11.2026 ist ein Montag, 29.11. ein Sonntag.
        assert_eq!(wochenanfang(date!(2026 - 11 - 30)), date!(2026 - 11 - 30));
        assert_eq!(wochenanfang(date!(2026 - 11 - 29)), date!(2026 - 11 - 23));
    }
}
