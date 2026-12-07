//! Schritt 9 · K: **Zinsvergleich mit der Deutschen Bundesbank.**
//!
//! Die Bundesbank veröffentlicht monatlich die durchschnittlichen Zinsen neu abgeschlossener Kredite
//! (MFI-Zinsstatistik, Datenfluss `BBIM1`) über eine öffentliche SDMX-Schnittstelle. Das Programm
//! fragt dort nur einzelne Reihen ab – die Anfrage enthält den Reihenschlüssel und
//! `lastNObservations=1`, **keine Daten des Haushalts**. Das Ergebnis jeder Reihe wird eine
//! Marktkondition ([`super::markt`]) mit Quelle, Abrufdatum und Gültigkeit; ein neuer Abruf ersetzt
//! nur die Bundesbank-Kondition derselben Reihe, von Hand eingetragene bleiben.
//!
//! Abgerufen wird von Hand („Marktzinsen abrufen“) oder höchstens einmal im Monat beim Start
//! (Einstellung `markt.bundesbank_automatisch`). Netz nur über [`Netz`], damit Tests ohne Netz mit
//! festen Antworten laufen. Fehlt eine Reihe oder ist das Netz weg, heißt es ehrlich „nicht
//! abrufbar“; geschätzt wird nichts.
//!
//! **Vergleich je eigenem Kredit** ([`vergleiche`]): eigener Sollzins gegen den Durchschnitt passender
//! Art (Konsum/Wohnungsbau, am Vertrag einstellbar) und anfänglicher Zinsbindung. Die Wirkung in €
//! rechnet der Tilgungsplan ([`tilgung::bei_anderem_zins`]): gleiche Rate, ab der nächsten Rate.
//! Ein Durchschnitt ist kein Angebot; ist er veraltet, wird nicht verglichen.

use super::markt::{Kondition, MarktArt};
use super::tilgung;
use super::zahlungen::mehrzahl;
use super::{Art, Status, Vertrag};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::hintergrund::{Fortschritt, Stand, Zugriff};
use crate::plan::kalender::Monat;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::time::Duration;

/// Öffentliche SDMX-REST-Schnittstelle der Bundesbank.
pub const BASIS: &str = "https://api.statistiken.bundesbank.de/rest";
pub const EINSTELLUNG_AUTOMATISCH: &str = "markt.bundesbank_automatisch";
pub const EINSTELLUNG_REIHEN: &str = "markt.bundesbank_reihen";
/// Titel der Arbeit in der Statusanzeige.
pub const TITEL: &str = "Marktzinsen abrufen";
/// Anfang der Quelle jeder abgerufenen Kondition.
pub const QUELLE: &str = "Deutsche Bundesbank, MFI-Zinsstatistik";
/// Monat des letzten gelungenen Abrufs („2026-12“) – automatisch höchstens einmal je Monat.
const META_MONAT: &str = "bundesbank.abruf_monat";
/// Tag des letzten automatischen Versuchs – ohne Netz nicht bei jedem Blick erneut.
const META_VERSUCH: &str = "bundesbank.versuch_tag";
/// Größer ist keine Antwort auf eine einzelne Reihe.
const HOECHSTENS_BYTES: u64 = 1_000_000;
/// Höchster glaubhafter Durchschnittszins in Tausendstel Prozent (30 %).
const HOECHSTENS_ZINS: i64 = 30_000;

/// Standard-Reihen (Einstellung `markt.bundesbank_reihen`). Nur die erste ist am echten Dienst
/// bestätigt; die übrigen folgen demselben Schema (siehe docs/ENTSCHEIDUNGEN.md).
pub const STANDARD_REIHEN: &str = "Konsumentenkredite, effektiver Jahreszins | konsum | insgesamt | BBIM1.M.DE.B.A2B.A.C.A.2250.EUR.N
Konsumentenkredite, Zinsbindung bis 1 Jahr | konsum | bis1 | BBIM1.M.DE.B.A2B.F.R.A.2250.EUR.N
Konsumentenkredite, Zinsbindung 1 bis 5 Jahre | konsum | 1bis5 | BBIM1.M.DE.B.A2B.I.R.A.2250.EUR.N
Konsumentenkredite, Zinsbindung über 5 Jahre | konsum | ueber5 | BBIM1.M.DE.B.A2B.J.R.A.2250.EUR.N
Wohnungsbaukredite, effektiver Jahreszins | wohnbau | insgesamt | BBIM1.M.DE.B.A2C.A.C.A.2250.EUR.N
Wohnungsbaukredite, Zinsbindung bis 1 Jahr | wohnbau | bis1 | BBIM1.M.DE.B.A2C.F.R.A.2250.EUR.N
Wohnungsbaukredite, Zinsbindung 1 bis 5 Jahre | wohnbau | 1bis5 | BBIM1.M.DE.B.A2C.I.R.A.2250.EUR.N
Wohnungsbaukredite, Zinsbindung 5 bis 10 Jahre | wohnbau | 5bis10 | BBIM1.M.DE.B.A2C.O.R.A.2250.EUR.N
Wohnungsbaukredite, Zinsbindung über 10 Jahre | wohnbau | ueber10 | BBIM1.M.DE.B.A2C.P.R.A.2250.EUR.N";

// ── Reihen ──────────────────────────────────────────────────────────────────────────────────

/// Art eines Kredits im Sinne der Zinsstatistik.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KreditArt {
    Konsum,
    Wohnbau,
}

impl KreditArt {
    pub const ALLE: [KreditArt; 2] = [KreditArt::Konsum, KreditArt::Wohnbau];

    pub fn als_text(self) -> &'static str {
        match self {
            KreditArt::Konsum => "konsum",
            KreditArt::Wohnbau => "wohnbau",
        }
    }

    pub fn lesen(text: &str) -> Option<KreditArt> {
        match text.trim().to_lowercase().as_str() {
            "konsum" | "konsumentenkredit" | "konsumentenkredite" => Some(KreditArt::Konsum),
            "wohnbau" | "wohnungsbau" | "wohnungsbaukredit" | "wohnungsbaukredite" => {
                Some(KreditArt::Wohnbau)
            }
            _ => None,
        }
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            KreditArt::Konsum => "Konsumentenkredit",
            KreditArt::Wohnbau => "Wohnungsbaukredit",
        }
    }
}

/// Anfängliche Zinsbindung einer Reihe (bzw. eines eigenen Kredits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bindung {
    Insgesamt,
    BisEins,
    EinsBisFuenf,
    UeberFuenf,
    FuenfBisZehn,
    UeberZehn,
}

impl Bindung {
    const ALLE: [Bindung; 6] = [
        Bindung::Insgesamt,
        Bindung::BisEins,
        Bindung::EinsBisFuenf,
        Bindung::UeberFuenf,
        Bindung::FuenfBisZehn,
        Bindung::UeberZehn,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            Bindung::Insgesamt => "insgesamt",
            Bindung::BisEins => "bis1",
            Bindung::EinsBisFuenf => "1bis5",
            Bindung::UeberFuenf => "ueber5",
            Bindung::FuenfBisZehn => "5bis10",
            Bindung::UeberZehn => "ueber10",
        }
    }

    pub fn lesen(text: &str) -> Option<Bindung> {
        let t = text.trim().to_lowercase().replace([' ', '-'], "");
        Self::ALLE
            .into_iter()
            .find(|b| b.als_text() == t || b.anzeige().to_lowercase().replace([' ', '-'], "") == t)
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            Bindung::Insgesamt => "alle Zinsbindungen",
            Bindung::BisEins => "bis 1 Jahr",
            Bindung::EinsBisFuenf => "1 bis 5 Jahre",
            Bindung::UeberFuenf => "über 5 Jahre",
            Bindung::FuenfBisZehn => "5 bis 10 Jahre",
            Bindung::UeberZehn => "über 10 Jahre",
        }
    }

    /// Klasse eines eigenen Kredits nach der Zahl der Monate fester Zinsen.
    fn von_monaten(art: KreditArt, monate: i32) -> Bindung {
        match (art, monate) {
            (_, ..=12) => Bindung::BisEins,
            (_, 13..=60) => Bindung::EinsBisFuenf,
            (KreditArt::Konsum, _) => Bindung::UeberFuenf,
            (KreditArt::Wohnbau, 61..=120) => Bindung::FuenfBisZehn,
            (KreditArt::Wohnbau, _) => Bindung::UeberZehn,
        }
    }
}

/// Eine Reihe der Zinsstatistik, wie sie in der Einstellung steht.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reihe {
    pub name: String,
    pub art: KreditArt,
    pub bindung: Bindung,
    /// „BBIM1.M.DE.B.A2B.A.C.A.2250.EUR.N“: Datenfluss, Punkt, Schlüssel der Reihe.
    pub schluessel: String,
}

impl Reihe {
    /// Datenfluss und Schlüssel („BBIM1“, „M.DE.B.A2B.A.C.A.2250.EUR.N“).
    fn teile(&self) -> (&str, &str) {
        self.schluessel
            .split_once('.')
            .unwrap_or((&self.schluessel, ""))
    }

    /// Adresse der Abfrage. Enthält nur Datenfluss, Reihenschlüssel und `lastNObservations=1`.
    pub fn adresse(&self) -> String {
        let (fluss, schluessel) = self.teile();
        format!("{BASIS}/data/{fluss}/{schluessel}?lastNObservations=1")
    }
}

/// Ein Reihenschlüssel besteht nur aus Buchstaben, Ziffern und Unterstrichen, getrennt durch Punkte
/// (mindestens Datenfluss und ein Teil) – so kann nie etwas anderes in die Adresse geraten.
fn schluessel_gueltig(text: &str) -> bool {
    let teile: Vec<&str> = text.split('.').collect();
    teile.len() >= 2
        && text.len() <= 120
        && teile
            .iter()
            .all(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// Liest die Liste der Reihen (eine je Zeile: Name | Art | Zinsbindung | Schlüssel). Leere Zeilen
/// und Zeilen mit „#“ am Anfang zählen nicht. Unverständliche Zeilen kommen als Satz zurück.
pub fn reihen_lesen(text: &str) -> (Vec<Reihe>, Vec<String>) {
    let mut reihen = Vec::new();
    let mut fehler = Vec::new();
    for (nr, zeile) in text.lines().enumerate() {
        let zeile = zeile.trim();
        if zeile.is_empty() || zeile.starts_with('#') {
            continue;
        }
        let teile: Vec<&str> = zeile.split('|').map(str::trim).collect();
        let gelesen = match teile.as_slice() {
            [name, art, bindung, schluessel] if !name.is_empty() => {
                match (KreditArt::lesen(art), Bindung::lesen(bindung)) {
                    (Some(art), Some(bindung)) if schluessel_gueltig(schluessel) => Some(Reihe {
                        name: name.to_string(),
                        art,
                        bindung,
                        schluessel: schluessel.to_string(),
                    }),
                    _ => None,
                }
            }
            _ => None,
        };
        match gelesen {
            Some(r) if reihen.iter().any(|x: &Reihe| x.schluessel == r.schluessel) => {}
            Some(r) => reihen.push(r),
            None => fehler.push(format!(
                "Zeile {} der Reihenliste ist unverständlich und wird übersprungen: „{zeile}“. Erwartet: Name | konsum oder wohnbau | insgesamt, bis1, 1bis5, ueber5, 5bis10 oder ueber10 | BBIM1.…",
                nr + 1
            )),
        }
    }
    (reihen, fehler)
}

/// Die Reihen aus der Einstellung.
pub fn reihen(h: &Haushalt) -> Ergebnis<(Vec<Reihe>, Vec<String>)> {
    Ok(reihen_lesen(&einstellungen::lesen(h, EINSTELLUNG_REIHEN)?))
}

/// Woher eine Marktkondition stammt, wenn die Bundesbank sie geliefert hat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Herkunft {
    pub reihe: String,
    pub art: KreditArt,
    pub bindung: Bindung,
    /// Monat des Werts.
    pub stand: Monat,
}

impl Herkunft {
    /// Aus den Spalten `reihe`, `reihe_art`, `reihe_bindung`, `reihe_stand`.
    pub fn lesen(
        reihe: Option<String>,
        art: Option<String>,
        bindung: Option<String>,
        stand: Option<String>,
    ) -> Option<Herkunft> {
        Some(Herkunft {
            reihe: reihe?,
            art: KreditArt::lesen(&art?)?,
            bindung: Bindung::lesen(&bindung?)?,
            stand: Monat::lesen(&stand?)?,
        })
    }
}

/// Bis wann ein Wert gilt: Die Bundesbank veröffentlicht einen Monat etwa fünf Wochen nach seinem
/// Ende (Werte für September Anfang November). Gültig ist er bis zum Ende des Folgemonats der
/// Veröffentlichung – also bis zum Ende des dritten Monats nach dem Monat des Werts.
pub fn gueltig_bis(stand: Monat) -> Tag {
    stand.plus(3).letzter()
}

// ── Antwort lesen (SDMX-CSV) ────────────────────────────────────────────────────────────────

/// Was eine Antwort enthält.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wert {
    /// Der jüngste Wert: Monat und Zins in Tausendstel Prozent (7820 = 7,82 %).
    Zins { monat: Monat, zins: i64 },
    /// Kopfzeile, aber kein Wert.
    Leer,
}

/// Teilt eine CSV-Zeile; Felder in Anführungszeichen dürfen das Trennzeichen enthalten, `""` ist ein
/// Anführungszeichen im Feld.
fn felder(zeile: &str, trenner: char) -> Vec<String> {
    let mut liste = Vec::new();
    let mut feld = String::new();
    let mut zitat = false;
    let mut zeichen = zeile.chars().peekable();
    while let Some(c) = zeichen.next() {
        match c {
            '"' if zitat && zeichen.peek() == Some(&'"') => {
                feld.push('"');
                zeichen.next();
            }
            '"' => zitat = !zitat,
            c if c == trenner && !zitat => liste.push(std::mem::take(&mut feld)),
            c => feld.push(c),
        }
    }
    liste.push(feld);
    liste.into_iter().map(|f| f.trim().to_string()).collect()
}

/// Prozent als Text („7.82“, „7,8“, „10“) in Tausendstel Prozent, auf drei Stellen kaufmännisch
/// gerundet – ohne Kommazahlen. Negative und unlesbare Werte: `None`.
pub fn prozent_lesen(text: &str) -> Option<i64> {
    let t = text.trim().trim_start_matches('+');
    if t.is_empty() || t.len() > 20 {
        return None;
    }
    let (ganz, nach) = match t.find(['.', ',']) {
        Some(i) => (&t[..i], &t[i + 1..]),
        None => (t, ""),
    };
    let ziffern = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if (ganz.is_empty() && nach.is_empty()) || !ziffern(ganz) || !ziffern(nach) {
        return None;
    }
    let ganz: i64 = if ganz.is_empty() {
        0
    } else {
        ganz.parse().ok()?
    };
    let mut stellen: Vec<i64> = nach.bytes().map(|b| (b - b'0') as i64).collect();
    stellen.resize(stellen.len().max(4), 0);
    let tausendstel = stellen[0] * 100 + stellen[1] * 10 + stellen[2];
    let runden = i64::from(stellen[3] >= 5);
    ganz.checked_mul(1000)?.checked_add(tausendstel + runden)
}

/// Monat aus „2026-09“, „2026-9“, „2026M09“ oder „2026-M09“.
fn monat_lesen(text: &str) -> Option<Monat> {
    let t = text.trim().replace("-M", "-").replace('M', "-");
    Monat::lesen(&t)
}

/// Liest die CSV-Antwort der Bundesbank (SDMX-CSV). Die Spalten werden über die Kopfzeile
/// gefunden (`TIME_PERIOD`, `OBS_VALUE`), Trennzeichen Komma, Semikolon oder Tabulator,
/// Dezimalpunkt oder -komma. Ist die Antwort keine solche Tabelle, kommt ein Satz zurück.
pub fn csv_lesen(text: &str) -> Result<Wert, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Ok(Wert::Leer);
    }
    if text.starts_with('<') || text.starts_with('{') {
        return Err(
            "Die Antwort ist keine Tabelle (CSV), sondern eine Webseite oder Meldung.".into(),
        );
    }
    let mut zeilen = text.lines().map(str::trim).filter(|z| !z.is_empty());
    let kopf = zeilen.next().unwrap_or_default();
    let trenner = [',', ';', '\t']
        .into_iter()
        .max_by_key(|t| kopf.matches(*t).count())
        .unwrap_or(',');
    let spalten: Vec<String> = felder(kopf, trenner)
        .into_iter()
        .map(|s| s.to_uppercase())
        .collect();
    let stelle = |name: &str| spalten.iter().position(|s| s == name);
    let (Some(zeit), Some(wert)) = (stelle("TIME_PERIOD"), stelle("OBS_VALUE")) else {
        return Err("Die Antwort hat nicht den erwarteten Aufbau (Spalten TIME_PERIOD und OBS_VALUE fehlen).".into());
    };
    let mut juengster: Option<(Monat, i64)> = None;
    for zeile in zeilen {
        let f = felder(zeile, trenner);
        let (Some(z), Some(w)) = (f.get(zeit), f.get(wert)) else {
            continue;
        };
        if w.is_empty() || ["nan", ".", "-", "na"].contains(&w.to_lowercase().as_str()) {
            continue;
        }
        let Some(monat) = monat_lesen(z) else {
            return Err(format!("Unbekannte Zeitangabe „{z}“ in der Antwort."));
        };
        let Some(zins) = prozent_lesen(w) else {
            return Err(format!("Der Wert „{w}“ ist kein lesbarer Zinssatz."));
        };
        if juengster.is_none_or(|(m, _)| monat > m) {
            juengster = Some((monat, zins));
        }
    }
    Ok(match juengster {
        Some((monat, zins)) => Wert::Zins { monat, zins },
        None => Wert::Leer,
    })
}

// ── Netz ────────────────────────────────────────────────────────────────────────────────────

/// Antwort einer Abfrage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetzAntwort {
    pub status: u16,
    pub inhalt: String,
}

/// Der einzige Weg ins Netz: lesende Abfragen (GET). `None` = nicht erreichbar (kein Netz,
/// Zeit abgelaufen). Tests setzen feste Antworten ein.
pub trait Netz {
    fn holen(&self, adresse: &str) -> Option<NetzAntwort>;
}

/// Die echte Schnittstelle der Bundesbank (über `ureq`, mit Zeitlimit).
pub struct Bundesbank {
    pub zeitlimit: Duration,
}

impl Default for Bundesbank {
    fn default() -> Self {
        Bundesbank {
            zeitlimit: Duration::from_secs(20),
        }
    }
}

impl Netz for Bundesbank {
    fn holen(&self, adresse: &str) -> Option<NetzAntwort> {
        // Nur Adressen dieser Schnittstelle (aus [`Reihe::adresse`]).
        if !adresse.starts_with(BASIS) {
            return None;
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(self.zeitlimit))
            .http_status_as_error(false)
            .max_redirects(3)
            .build()
            .into();
        let mut antwort = agent
            .get(adresse)
            .header("Accept", "application/vnd.sdmx.data+csv;version=1.0.0")
            .call()
            .ok()?;
        let status = antwort.status().as_u16();
        let inhalt = antwort
            .body_mut()
            .with_config()
            .limit(HOECHSTENS_BYTES)
            .read_to_string()
            .unwrap_or_default();
        Some(NetzAntwort { status, inhalt })
    }
}

/// Feste Antworten für den Beispielhaushalt und die Vorschau: erfundene, runde Durchschnittszinsen
/// (Stand September 2026) für die Standard-Reihen. Geht nie ins Netz.
pub struct BeispielNetz;

/// (Reihenschlüssel ohne „BBIM1.“, Wert) – erfunden.
const BEISPIEL_WERTE: [(&str, &str); 9] = [
    ("M.DE.B.A2B.A.C.A.2250.EUR.N", "4.50"),
    ("M.DE.B.A2B.F.R.A.2250.EUR.N", "5.50"),
    ("M.DE.B.A2B.I.R.A.2250.EUR.N", "4.00"),
    ("M.DE.B.A2B.J.R.A.2250.EUR.N", "4.50"),
    ("M.DE.B.A2C.A.C.A.2250.EUR.N", "3.50"),
    ("M.DE.B.A2C.F.R.A.2250.EUR.N", "4.00"),
    ("M.DE.B.A2C.I.R.A.2250.EUR.N", "3.50"),
    ("M.DE.B.A2C.O.R.A.2250.EUR.N", "3.50"),
    ("M.DE.B.A2C.P.R.A.2250.EUR.N", "3.00"),
];

impl Netz for BeispielNetz {
    fn holen(&self, adresse: &str) -> Option<NetzAntwort> {
        let schluessel = adresse
            .strip_prefix(&format!("{BASIS}/data/BBIM1/"))?
            .split('?')
            .next()?;
        Some(
            match BEISPIEL_WERTE.iter().find(|(s, _)| *s == schluessel) {
                Some((_, wert)) => NetzAntwort {
                    status: 200,
                    inhalt: format!(
                        "DATAFLOW,KEY,TIME_PERIOD,OBS_VALUE\nBBK:BBIM1(1.0),{schluessel},2026-09,{wert}\n"
                    ),
                },
                None => NetzAntwort {
                    status: 404,
                    inhalt: "NoResultsFound".into(),
                },
            },
        )
    }
}

// ── Abrufen ─────────────────────────────────────────────────────────────────────────────────

/// Ergebnis einer Reihe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReihenErgebnis {
    Wert {
        monat: Monat,
        zins: i64,
    },
    /// HTTP 404 oder keine Werte: „Reihe nicht gefunden – Schlüssel prüfen“.
    NichtGefunden,
    /// Antwort, aber nicht lesbar (z. B. eine Fehlerseite statt CSV).
    Unlesbar(String),
    /// Abgelehnt oder Störung (Statuscode).
    Status(u16),
    NichtErreichbar,
}

/// Fragt eine Reihe ab (ohne Haushalt, ohne Sperre).
pub fn abfragen(reihe: &Reihe, netz: &dyn Netz) -> ReihenErgebnis {
    let Some(antwort) = netz.holen(&reihe.adresse()) else {
        return ReihenErgebnis::NichtErreichbar;
    };
    match antwort.status {
        404 => ReihenErgebnis::NichtGefunden,
        200..=299 => match csv_lesen(&antwort.inhalt) {
            // Ein Durchschnittszins über 30 % ist kein glaubhafter Wert dieser Statistik (falsche
            // Reihe, anderer Aufbau) – lieber eine Lücke als eine falsche Zahl.
            Ok(Wert::Zins { zins, .. }) if zins > HOECHSTENS_ZINS => {
                ReihenErgebnis::Unlesbar(format!(
                    "Der Wert {} ist als Durchschnittszins nicht glaubhaft – bitte den Schlüssel der Reihe prüfen.",
                    tilgung::zins_text(zins)
                ))
            }
            Ok(Wert::Zins { monat, zins }) => ReihenErgebnis::Wert { monat, zins },
            Ok(Wert::Leer) => ReihenErgebnis::NichtGefunden,
            Err(grund) => ReihenErgebnis::Unlesbar(grund),
        },
        s => ReihenErgebnis::Status(s),
    }
}

/// Was abgerufen werden soll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Auftrag {
    pub reihen: Vec<Reihe>,
    /// Unverständliche Zeilen der Reihenliste.
    pub fehler: Vec<String>,
    pub von_hand: bool,
}

/// Bericht nach dem Abruf: ein Satz, ein Ton und je Reihe, was nicht klappte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Bericht {
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: String,
    pub zeilen: Vec<String>,
}

/// Soll abgerufen werden? Von Hand immer; automatisch nur, wenn eingeschaltet, in diesem Monat
/// noch nichts abgerufen wurde und heute noch kein Versuch war. Merkt sich den Versuch.
pub fn auftrag(h: &Haushalt, heute: Tag, von_hand: bool) -> Ergebnis<Option<Auftrag>> {
    if von_hand {
        h.schreibbar()?;
    } else {
        if h.ist_nur_lesend() || einstellungen::lesen(h, EINSTELLUNG_AUTOMATISCH)?.trim() != "ja" {
            return Ok(None);
        }
        let monat = Monat::von(heute).text();
        if h.meta(META_MONAT)?.as_deref() == Some(monat.as_str())
            || h.meta(META_VERSUCH)?.as_deref() == Some(datum::iso(heute).as_str())
        {
            return Ok(None);
        }
    }
    let (reihen, fehler) = reihen(h)?;
    if reihen.is_empty() && !von_hand {
        return Ok(None);
    }
    // Von selbst geht das Programm nur ins Netz, wenn es etwas zu vergleichen gibt: einen
    // laufenden Kredit oder Ratenkauf mit Zins. Ohne ihn bleibt es still (von Hand geht immer).
    if !von_hand && !hat_kredit_mit_zins(h, heute)? {
        return Ok(None);
    }
    if !von_hand {
        h.meta_setzen(META_VERSUCH, &datum::iso(heute))?;
    }
    Ok(Some(Auftrag {
        reihen,
        fehler,
        von_hand,
    }))
}

/// Gibt es einen laufenden Kredit oder Ratenkauf mit Zins über 0 % (also etwas zu vergleichen)?
fn hat_kredit_mit_zins(h: &Haushalt, heute: Tag) -> Ergebnis<bool> {
    Ok(crate::vertraege::alle(h)?.iter().any(|v| {
        matches!(v.art, Art::Kredit | Art::Ratenkauf)
            && v.status == Status::Laeuft
            && v.aktiv_am(heute)
            && v.darlehen_angaben().is_some()
            && v.kondition_am(heute).zins > 0
    }))
}

/// Trägt das Ergebnis einer Reihe als Marktkondition ein und ersetzt die bisherige Bundesbank-
/// Kondition derselben Reihe. Von Hand eingetragene Konditionen bleiben unberührt.
fn ersetzen(h: &Haushalt, reihe: &Reihe, monat: Monat, zins: i64, heute: Tag) -> Ergebnis<()> {
    let (fluss, schluessel) = reihe.teile();
    h.conn.execute(
        "DELETE FROM markt_kondition WHERE reihe = ?1",
        params![reihe.schluessel],
    )?;
    h.conn.execute(
        "INSERT INTO markt_kondition(art, anbieter, bezeichnung, zins_effektiv, rhythmus, quelle,
            quelle_adresse, abgerufen, gueltig_bis, notiz, reihe, reihe_art, reihe_bindung, reihe_stand)
         VALUES ('kredit', 'Deutsche Bundesbank', ?1, ?2, 'jaehrlich', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            format!("{} (Durchschnitt)", reihe.name),
            zins,
            format!(
                "{QUELLE}, Reihe {}, Stand {}",
                reihe.schluessel,
                monat.titel()
            ),
            format!("api.statistiken.bundesbank.de/rest/data/{fluss}/{schluessel}"),
            datum::iso(heute),
            datum::iso(gueltig_bis(monat)),
            "Durchschnitt neu abgeschlossener Kredite in Deutschland – kein Angebot.",
            reihe.schluessel,
            reihe.art.als_text(),
            reihe.bindung.als_text(),
            monat.text(),
        ],
    )?;
    Ok(())
}

/// Schreibt die Ergebnisse (kurz, mit Sperre) und fasst sie in einem Bericht zusammen.
pub fn eintragen(
    h: &Haushalt,
    auftrag: &Auftrag,
    ergebnisse: &[(Reihe, ReihenErgebnis)],
    heute: Tag,
) -> Ergebnis<Bericht> {
    h.schreibbar()?;
    let mut zeilen = auftrag.fehler.clone();
    let mut gut = 0;
    let mut monate: Vec<Monat> = Vec::new();
    let schritt = h.schritt()?;
    for (reihe, e) in ergebnisse {
        match e {
            ReihenErgebnis::Wert { monat, zins } => {
                ersetzen(h, reihe, *monat, *zins, heute)?;
                gut += 1;
                monate.push(*monat);
            }
            ReihenErgebnis::NichtGefunden => zeilen.push(format!(
                "{}: Reihe nicht gefunden – Schlüssel prüfen ({}).",
                reihe.name, reihe.schluessel
            )),
            ReihenErgebnis::Unlesbar(grund) => {
                zeilen.push(format!("{}: nicht abrufbar – {grund}", reihe.name))
            }
            ReihenErgebnis::Status(s) => zeilen.push(format!(
                "{}: nicht abrufbar – die Bundesbank hat die Abfrage abgelehnt (Fehler {s}).",
                reihe.name
            )),
            ReihenErgebnis::NichtErreichbar => {}
        }
    }
    let nicht_erreichbar = ergebnisse
        .iter()
        .any(|(_, e)| *e == ReihenErgebnis::NichtErreichbar);
    // Der Monat gilt erst als erledigt, wenn der Abruf nicht am Netz abbrach – sonst blieben die
    // übrigen Reihen bis zum nächsten Monat auf dem alten Stand (morgen kommt der nächste Versuch).
    if gut > 0 && !nicht_erreichbar {
        h.meta_setzen(META_MONAT, &Monat::von(heute).text())?;
    }
    schritt.commit()?;
    let gesamt = auftrag.reihen.len();
    let stand = monate.iter().max().map(|m| m.titel());
    let (mut text, ton) = if auftrag.reihen.is_empty() {
        (
            "Es ist keine Reihe eingetragen. Die Liste steht unter System › Einstellungen › Berechnung (Marktzinsen: Reihen der Bundesbank).".to_string(),
            "achtung",
        )
    } else if gut == 0 && nicht_erreichbar {
        (
            "Die Bundesbank ist gerade nicht erreichbar (kein Netz?). Nichts wurde geändert – die bisherigen Werte bleiben.".to_string(),
            "achtung",
        )
    } else if gut == 0 {
        (
            "Keine Reihe ließ sich abrufen. Nichts wurde geändert – die bisherigen Werte bleiben."
                .to_string(),
            "achtung",
        )
    } else {
        (
            format!(
                "{} von {gesamt} abgerufen{}.",
                mehrzahl(gut, "Reihe", "Reihen"),
                stand.map(|s| format!(", Stand {s}")).unwrap_or_default()
            ),
            if gut == gesamt && zeilen.is_empty() {
                "gut"
            } else {
                "info"
            },
        )
    };
    if gut > 0 && nicht_erreichbar {
        text.push_str(" Danach war die Bundesbank nicht mehr erreichbar; die übrigen Reihen behalten ihre bisherigen Werte.");
    }
    if gut > 0 {
        h.protokollieren(
            if auftrag.von_hand {
                Quelle::Hand
            } else {
                Quelle::Automatik
            },
            "markt",
            &format!("Marktzinsen der Bundesbank: {text}"),
        )?;
    }
    Ok(Bericht {
        text,
        ton: ton.into(),
        zeilen,
    })
}

/// **Abrufen in Schritten**: Auftrag (kurz mit Haushalt), je Reihe eine Abfrage ohne Haushalt,
/// am Ende kurz eintragen. Ohne Netz hört der Abruf bei der ersten nicht erreichbaren Reihe auf.
/// `Ok(None)`: automatisch und nichts zu tun.
pub fn abrufen(
    zugriff: &impl Zugriff,
    fortschritt: &impl Fortschritt,
    netz: &dyn Netz,
    heute: Tag,
    von_hand: bool,
) -> Ergebnis<Option<Bericht>> {
    let Some(auftrag) = zugriff.mit(|h| auftrag(h, heute, von_hand))? else {
        return Ok(None);
    };
    let gesamt = auftrag.reihen.len();
    let mut ergebnisse = Vec::new();
    for (i, reihe) in auftrag.reihen.iter().enumerate() {
        if fortschritt.abgebrochen() {
            break;
        }
        fortschritt.melden(&Stand {
            titel: TITEL.into(),
            schritt: format!("Reihe {} von {gesamt} · {}", i + 1, reihe.name),
            erledigt: i as u32,
            gesamt: gesamt as u32,
            wartet_auf_ki: false,
        });
        let e = abfragen(reihe, netz);
        let weg = e == ReihenErgebnis::NichtErreichbar;
        ergebnisse.push((reihe.clone(), e));
        if weg {
            break;
        }
    }
    zugriff
        .mit(|h| eintragen(h, &auftrag, &ergebnisse, heute))
        .map(Some)
}

// ── Kreditart am Vertrag ────────────────────────────────────────────────────────────────────

/// Art eines eigenen Kredits für den Vergleich (Standard: Konsumentenkredit).
pub fn kreditart(h: &Haushalt, vertrag_id: i64) -> Ergebnis<KreditArt> {
    let text: Option<Option<String>> = h
        .conn
        .query_row(
            "SELECT kreditart FROM vertrag WHERE id = ?1",
            params![vertrag_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(text
        .flatten()
        .as_deref()
        .and_then(KreditArt::lesen)
        .unwrap_or(KreditArt::Konsum))
}

pub fn kreditart_setzen(h: &Haushalt, vertrag_id: i64, art: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let art = KreditArt::lesen(art)
        .ok_or_else(|| Fehler::Ungueltig("Unbekannte Art des Kredits.".into()))?;
    let v = super::laden(h, vertrag_id)?;
    if !v.art.mit_tilgung() {
        return Err(Fehler::Ungueltig(
            "Die Art „Konsum“ oder „Wohnungsbau“ gibt es nur bei Krediten und Ratenkäufen.".into(),
        ));
    }
    h.conn.execute(
        "UPDATE vertrag SET kreditart = ?2 WHERE id = ?1",
        params![vertrag_id, art.als_text()],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "vertrag",
        &format!("{}: als {} verglichen", v.name, art.anzeige()),
    )
}

// ── Vergleich je eigenem Kredit ─────────────────────────────────────────────────────────────

/// Namen der Kennzahlen dieses Teils.
pub mod schluessel {
    pub fn wirkung(vertrag: i64) -> String {
        format!("zinsvergleich:{vertrag}:wirkung")
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Auswahl {
    pub wert: String,
    pub text: String,
}

/// Ein eigener Kredit neben dem Durchschnitt der Bundesbank.
#[derive(Clone, Debug, Serialize)]
pub struct DurchschnittVergleich {
    pub vertrag_id: i64,
    pub name: String,
    /// `konsum` oder `wohnbau` – am Vertrag änderbar.
    pub kreditart: String,
    pub kreditarten: Vec<Auswahl>,
    /// „Zinsbindung 5 Jahre (fest bis Laufzeitende) – verglichen mit 1 bis 5 Jahre“
    pub bindung: String,
    /// „4,79 % Sollzins“
    pub eigener_zins: String,
    /// „4,00 % effektiv · Konsumentenkredite, Zinsbindung 1 bis 5 Jahre · Stand September 2026“
    pub durchschnitt: Option<String>,
    /// „0,79 Prozentpunkte über dem Durchschnitt“
    pub unterschied: Option<String>,
    /// Zinsen bis zum Ende: eigener Zins minus Durchschnitt (gleiche Rate).
    pub wirkung: Option<Kennzahl>,
    pub satz: String,
    /// `gut`, `info`, `neutral` oder `achtung`.
    pub ton: String,
}

/// Was oben im Abschnitt steht: letzter Abruf, Automatik, Warnungen, Hinweis.
#[derive(Clone, Debug, Serialize)]
pub struct BundesbankStand {
    /// „Zuletzt abgerufen am 30.11.2026 · Werte bis September 2026“
    pub text: String,
    pub automatisch: String,
    /// Unverständliche Zeilen der Reihenliste, veraltete Werte – immer sichtbar.
    pub warnungen: Vec<String>,
    /// Ein Durchschnitt ist kein Angebot …
    pub hinweis: String,
}

/// „0,79 Prozentpunkte“ aus 790.
pub fn punkte_text(tausendstel: i64) -> String {
    let t = tilgung::zins_text(tausendstel.abs());
    format!("{} Prozentpunkte", t.trim_end_matches(" %"))
}

fn monat_kurz(tag: Tag) -> String {
    format!("{:02}/{}", tag.month() as u8, tag.year())
}

/// Anfängliche Zinsbindung des eigenen Kredits: von der Auszahlung (bzw. dem Beginn der jetzigen
/// Kondition) bis „fest bis“ oder – ohne Angabe – bis zum Vertragsende.
fn bindung_von(v: &Vertrag, art: KreditArt, heute: Tag) -> Option<(Bindung, String)> {
    let d = v.darlehen_angaben()?;
    let k = v.kondition_am(heute);
    let erste = v.konditionen.first().map(|f| f.id) == Some(k.id);
    let beginn = if erste {
        Monat::von(d.erste_rate).plus(-d.abstand_monate)
    } else {
        Monat::von(k.gueltig_ab)
    };
    let (ende, wie) = match k.bindung_bis {
        Some(b) => (b, format!("fest bis {}", datum::anzeigen(b))),
        None => (v.ende()?, "fest bis Laufzeitende".to_string()),
    };
    let monate = Monat::von(ende).abstand(beginn).max(1);
    let dauer = if monate % 12 == 0 {
        mehrzahl((monate / 12) as usize, "Jahr", "Jahre")
    } else {
        mehrzahl(monate as usize, "Monat", "Monate")
    };
    Some((
        Bindung::von_monaten(art, monate),
        format!("Zinsbindung {dauer} ({wie})"),
    ))
}

fn passende(konditionen: &[Kondition], art: KreditArt, bindung: Bindung) -> Option<&Kondition> {
    konditionen
        .iter()
        .filter(|k| {
            k.angaben.art == MarktArt::Kredit
                && k.angaben.zins_effektiv.is_some()
                && k.bundesbank
                    .as_ref()
                    .is_some_and(|b| b.art == art && b.bindung == bindung)
        })
        .max_by_key(|k| (k.bundesbank.as_ref().map(|b| b.stand), k.id))
}

/// Vergleich eines Kredits mit dem passenden Durchschnitt.
pub fn vergleich(
    h: &Haushalt,
    v: &Vertrag,
    konditionen: &[Kondition],
    heute: Tag,
) -> Ergebnis<Option<DurchschnittVergleich>> {
    let Some(d) = v.darlehen_angaben() else {
        return Ok(None);
    };
    let eigener = v.kondition_am(heute).zins;
    if eigener <= 0 || v.status == Status::Abgezahlt || !v.aktiv_am(heute) {
        return Ok(None);
    }
    let art = kreditart(h, v.id)?;
    let Some((bindung, bindung_text)) = bindung_von(v, art, heute) else {
        return Ok(None);
    };
    // Dieselbe Restschuld wie am Vertrag und im Verlauf: Umgesetzte Sondertilgungen zählen mit;
    // ist der Kredit abgelöst oder umgeschuldet, gibt es nichts mehr zu vergleichen.
    let massnahmen = super::restschuld::massnahmen_von(h, v.id)?;
    if let Some(Ok(r)) = super::restschuld::Restschuld::rechnen(v, &massnahmen)
        && r.am(heute).betrag == Cent::NULL
    {
        return Ok(None);
    }
    let sonder = super::restschuld::sondertilgungen(&massnahmen);
    let mut ergebnis = DurchschnittVergleich {
        vertrag_id: v.id,
        name: v.name.clone(),
        kreditart: art.als_text().into(),
        kreditarten: KreditArt::ALLE
            .iter()
            .map(|a| Auswahl {
                wert: a.als_text().into(),
                text: a.anzeige().into(),
            })
            .collect(),
        bindung: bindung_text,
        eigener_zins: format!("{} Sollzins", tilgung::zins_text(eigener)),
        durchschnitt: None,
        unterschied: None,
        wirkung: None,
        satz: String::new(),
        ton: "neutral".into(),
    };
    let genau = passende(konditionen, art, bindung);
    let insgesamt = passende(konditionen, art, Bindung::Insgesamt);
    let gilt = |k: &&Kondition| k.im_vergleich(heute);
    let (k, ersatz) = match (genau.filter(gilt), insgesamt.filter(gilt)) {
        (Some(k), _) => (k, false),
        (None, Some(k)) => (k, true),
        (None, None) => {
            let veraltet = genau.or(insgesamt);
            (ergebnis.satz, ergebnis.ton) = match veraltet {
                Some(alt) => (
                    format!(
                        "Der Durchschnitt der Bundesbank ist veraltet (gültig bis {}) – kein Vergleich. Bitte „Marktzinsen abrufen“.",
                        datum::anzeigen(alt.angaben.gueltig_bis)
                    ),
                    "achtung".into(),
                ),
                None => (
                    format!(
                        "Noch kein Durchschnitt für {} abgerufen – „Marktzinsen abrufen“ holt ihn.",
                        match art {
                            KreditArt::Konsum => "Konsumentenkredite",
                            KreditArt::Wohnbau => "Wohnungsbaukredite",
                        }
                    ),
                    "neutral".into(),
                ),
            };
            return Ok(Some(ergebnis));
        }
    };
    let herkunft = k.bundesbank.as_ref().expect("nur Bundesbank-Konditionen");
    let schnitt = k.angaben.zins_effektiv.expect("gefiltert");
    ergebnis.bindung = if ersatz {
        format!(
            "{} – für diese Zinsbindung ({}) fehlt eine gültige Reihe, verglichen mit allen Zinsbindungen",
            ergebnis.bindung,
            bindung.anzeige()
        )
    } else {
        format!(
            "{} – verglichen mit {}",
            ergebnis.bindung,
            bindung.anzeige()
        )
    };
    ergebnis.durchschnitt = Some(format!(
        "{} effektiv · {} · Stand {}",
        tilgung::zins_text(schnitt),
        k.angaben.bezeichnung.trim_end_matches(" (Durchschnitt)"),
        herkunft.stand.titel()
    ));
    let abstand = eigener - schnitt;
    ergebnis.unterschied = Some(match abstand {
        0 => "genau der Durchschnitt".to_string(),
        a if a > 0 => format!("{} über dem Durchschnitt", punkte_text(a)),
        a => format!("{} unter dem Durchschnitt", punkte_text(a)),
    });
    let vg = match tilgung::bei_anderem_zins_mit(&d, heute, schnitt, &sonder) {
        Ok(Some(vg)) => vg,
        Ok(None) => {
            ergebnis.satz =
                "Nach der nächsten Rate ist nichts mehr offen – es gibt keine Wirkung zu rechnen."
                    .into();
            return Ok(Some(ergebnis));
        }
        Err(_) => {
            ergebnis.satz = "Mit dem Durchschnittszins deckt die gleiche Rate die Zinsen nicht – die Wirkung lässt sich so nicht rechnen.".into();
            ergebnis.ton = "info".into();
            return Ok(Some(ergebnis));
        }
    };
    let wirkung = vg.zinsen_eigen - vg.zinsen_anders;
    let stichtag = datum::anzeigen(vg.stichtag);
    ergebnis.wirkung = Some(Kennzahl {
        schluessel: schluessel::wirkung(v.id),
        titel: format!("{}: Ihr Zins gegen den Durchschnitt", v.name),
        betrag: wirkung.into(),
        rechenweg: vec![
            RechenZeile {
                text: format!(
                    "Zinsen von {} nach dem {stichtag} mit Ihrem Sollzins {} (letzte Rate {})",
                    mehrzahl(vg.raten_eigen, "Rate", "Raten"),
                    tilgung::zins_text(eigener),
                    monat_kurz(vg.letzte_eigen)
                ),
                betrag: vg.zinsen_eigen.into(),
            },
            RechenZeile {
                text: format!(
                    "Zinsen mit {} (Durchschnitt, wie ein Sollzins gerechnet), gleiche Rate: {} (letzte Rate {})",
                    tilgung::zins_text(schnitt),
                    mehrzahl(vg.raten_anders, "Rate", "Raten"),
                    monat_kurz(vg.letzte_anders)
                ),
                betrag: (-vg.zinsen_anders).into(),
            },
        ],
        untertitel: Some(format!(
            "Restschuld {} nach der Rate am {stichtag}",
            vg.restschuld.anzeigen()
        )),
    });
    (ergebnis.satz, ergebnis.ton) = if wirkung > Cent::NULL {
        (
            format!(
                "Läge Ihr Zins beim Durchschnitt, zahlten Sie bis zum Ende (letzte Rate {}) etwa {} weniger Zinsen.",
                monat_kurz(vg.letzte_anders),
                wirkung.anzeigen()
            ),
            "info".into(),
        )
    } else if wirkung < Cent::NULL {
        (
            format!(
                "Ihr Zins liegt unter dem Durchschnitt: Zum Durchschnittszins zahlten Sie bis zum Ende etwa {} mehr Zinsen.",
                wirkung.betrag().anzeigen()
            ),
            "gut".into(),
        )
    } else {
        (
            "Zum Durchschnittszins zahlten Sie bis zum Ende gleich viel Zinsen.".into(),
            "neutral".into(),
        )
    };
    Ok(Some(ergebnis))
}

/// Alle eigenen Kredite mit Zins (Kredite und Ratenkäufe, die laufen).
pub fn vergleiche(
    h: &Haushalt,
    vertraege: &[Vertrag],
    konditionen: &[Kondition],
    heute: Tag,
) -> Ergebnis<Vec<DurchschnittVergleich>> {
    let mut liste = Vec::new();
    for v in vertraege
        .iter()
        .filter(|v| matches!(v.art, Art::Kredit | Art::Ratenkauf))
    {
        if let Some(x) = vergleich(h, v, konditionen, heute)? {
            liste.push(x);
        }
    }
    Ok(liste)
}

/// Stand der Bundesbank-Werte für den Kopf des Abschnitts.
pub fn stand(h: &Haushalt, konditionen: &[Kondition], heute: Tag) -> Ergebnis<BundesbankStand> {
    let eigene: Vec<&Kondition> = konditionen
        .iter()
        .filter(|k| k.bundesbank.is_some())
        .collect();
    let zuletzt = eigene.iter().map(|k| k.angaben.abgerufen).max();
    let monat = eigene
        .iter()
        .filter_map(|k| k.bundesbank.as_ref().map(|b| b.stand))
        .max();
    let text = match (zuletzt, monat) {
        (Some(tag), Some(m)) => format!(
            "Zuletzt abgerufen am {} · Werte bis {}",
            datum::anzeigen(tag),
            m.titel()
        ),
        _ => "Noch keine Durchschnittszinsen der Bundesbank abgerufen.".into(),
    };
    let (_, mut warnungen) = reihen(h)?;
    let veraltet = eigene.iter().filter(|k| !k.im_vergleich(heute)).count();
    if veraltet > 0 {
        warnungen.push(format!(
            "{} der Bundesbank {} veraltet und {} nicht mehr verglichen. „Marktzinsen abrufen“ holt neue.",
            mehrzahl(veraltet, "Wert", "Werte"),
            if veraltet == 1 { "ist" } else { "sind" },
            if veraltet == 1 { "wird" } else { "werden" }
        ));
    }
    Ok(BundesbankStand {
        text,
        automatisch: if einstellungen::lesen(h, EINSTELLUNG_AUTOMATISCH)?.trim() == "ja" {
            "Automatisch höchstens einmal im Monat beim Start (abschaltbar unter System › Einstellungen › Berechnung).".into()
        } else {
            "Automatischer Abruf ist ausgeschaltet – nur von Hand.".into()
        },
        warnungen,
        hinweis: "Die Bundesbank veröffentlicht jeden Monat den durchschnittlichen effektiven Jahreszins neu abgeschlossener Kredite in Deutschland (MFI-Zinsstatistik). Das Programm fragt nur die Reihen ab – ohne Daten Ihres Haushalts. Ein Durchschnitt ist kein Angebot: Ihre Bank oder eine andere kann mehr oder weniger verlangen. Verglichen wird Ihr Sollzins mit dem effektiven Durchschnitt, der auch Kosten enthält; gerechnet wird damit wie mit einem Sollzins, gleiche Rate, ab der nächsten Rate. Ob sich ein Wechsel lohnt, hängt von den Wechselkosten ab (Vorfälligkeitsentschädigung) – das rechnen die Varianten am Vertrag.".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn m(jahr: i32, monat: u8) -> Monat {
        Monat { jahr, monat }
    }

    #[test]
    fn prozent_ohne_kommazahlen() {
        assert_eq!(prozent_lesen("7.82"), Some(7820));
        assert_eq!(prozent_lesen("7,82"), Some(7820));
        assert_eq!(prozent_lesen("7.8"), Some(7800));
        assert_eq!(prozent_lesen("10"), Some(10_000));
        assert_eq!(prozent_lesen("0.5"), Some(500));
        assert_eq!(prozent_lesen(".5"), Some(500));
        assert_eq!(prozent_lesen("3.1245"), Some(3125));
        assert_eq!(prozent_lesen("3.1244"), Some(3124));
        assert_eq!(prozent_lesen("-1.00"), None);
        assert_eq!(prozent_lesen("7,8E0"), None);
        assert_eq!(prozent_lesen(""), None);
    }

    #[test]
    fn standard_reihen_sind_lesbar() {
        let (reihen, fehler) = reihen_lesen(STANDARD_REIHEN);
        assert!(fehler.is_empty(), "{fehler:?}");
        assert_eq!(reihen.len(), 9);
        assert_eq!(
            reihen[0].adresse(),
            "https://api.statistiken.bundesbank.de/rest/data/BBIM1/M.DE.B.A2B.A.C.A.2250.EUR.N?lastNObservations=1"
        );
        assert_eq!(reihen[8].bindung, Bindung::UeberZehn);
        assert_eq!(reihen[8].art, KreditArt::Wohnbau);
    }

    #[test]
    fn unverstaendliche_zeilen_und_fremde_zeichen_im_schluessel() {
        let (reihen, fehler) = reihen_lesen(
            "# Kommentar\n\nA | konsum | insgesamt | BBIM1.M.DE\nB | auto | insgesamt | BBIM1.X\nC | konsum | 1bis5 | BBIM1.M/../x\nD | wohnbau | 5 bis 10 Jahre | BBIM1.Y.Z",
        );
        assert_eq!(
            reihen.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            vec!["A", "D"]
        );
        assert_eq!(reihen[1].bindung, Bindung::FuenfBisZehn);
        assert_eq!(fehler.len(), 2);
        assert!(fehler[0].starts_with("Zeile 4 "), "{}", fehler[0]);
    }

    #[test]
    fn gueltig_bis_ende_des_dritten_monats() {
        assert_eq!(gueltig_bis(m(2026, 9)), date!(2026 - 12 - 31));
        assert_eq!(gueltig_bis(m(2026, 11)), date!(2027 - 02 - 28));
    }

    #[test]
    fn bindung_nach_monaten() {
        assert_eq!(
            Bindung::von_monaten(KreditArt::Konsum, 12),
            Bindung::BisEins
        );
        assert_eq!(
            Bindung::von_monaten(KreditArt::Konsum, 60),
            Bindung::EinsBisFuenf
        );
        assert_eq!(
            Bindung::von_monaten(KreditArt::Konsum, 61),
            Bindung::UeberFuenf
        );
        assert_eq!(
            Bindung::von_monaten(KreditArt::Wohnbau, 120),
            Bindung::FuenfBisZehn
        );
        assert_eq!(
            Bindung::von_monaten(KreditArt::Wohnbau, 121),
            Bindung::UeberZehn
        );
        assert_eq!(punkte_text(-790), "0,79 Prozentpunkte");
    }
}
