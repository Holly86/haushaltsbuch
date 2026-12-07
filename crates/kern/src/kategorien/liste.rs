//! Fertige Ansichten für Geld › Buchungen: Liste mit Filtern, Summen, Seitenpanel.
//! Alle Texte sind fertig formatiert; die Oberfläche rechnet nichts.

use super::aufteilen::{self, ProzentEingabe, TeilEingabe};
use super::summen::{self, Filter, KategorieFilter, PersonFilter};
use super::{Herkunft, UMBUCHUNG, Umsatz};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use time::{Date, Month};

/// So viele Buchungen zeigt eine Seite der Liste.
pub const SEITENGROESSE: usize = 50;

/// Was die Oberfläche als Filter schickt. Leere Texte heißen „alle“.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Anfrage {
    /// Monat als „2026-11“. Fehlt er, gilt der Monat von heute.
    #[serde(default)]
    pub monat: Option<String>,
    #[serde(default)]
    pub konto: Option<i64>,
    /// „“ = alle, „ohne“ = ohne Kategorie, sonst die Id der Kategorie.
    #[serde(default)]
    pub kategorie: String,
    /// „“ = alle, „gemeinsam“, sonst „person:<id>“.
    #[serde(default)]
    pub person: String,
    #[serde(default)]
    pub text: String,
    /// Woher die Kategorie kommt. „“ = alle, sonst „ki“, „haendler“, „regel“,
    /// „hand“, „uebernommen“, „vorschlag“ oder „ohne“ (noch ohne Kategorie).
    #[serde(default)]
    pub herkunft: String,
    /// Schritt 8 · S: „“ = alle, „ohne“ = ohne Schlagwort, sonst die Id des Schlagworts.
    #[serde(default)]
    pub schlagwort: String,
    /// Schritt 8 · S: „“ = alle, „ohne“ = nur Buchungen ohne Planposten („Nicht im Plan“).
    #[serde(default)]
    pub plan: String,
    /// Schritt 9 · G: „“ = alle, „erstattet“ = Käufe mit Gutschrift und ihre Gutschriften,
    /// „ohne_kauf“ = Gutschriften, die mit keinem Kauf verbunden sind.
    #[serde(default)]
    pub erstattung: String,
    /// Seite, ab 1.
    #[serde(default)]
    pub seite: Option<usize>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Auswahlpunkt {
    pub wert: String,
    pub text: String,
}

fn punkt(wert: impl Into<String>, text: impl Into<String>) -> Auswahlpunkt {
    Auswahlpunkt {
        wert: wert.into(),
        text: text.into(),
    }
}

/// Kategorie als Pille. `art` bestimmt nur die Farbe:
/// „normal“, „umbuchung“, „ohne“ (orange), „vorschlag“ (blau), „aufgeteilt“.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct KategoriePille {
    pub text: String,
    pub art: String,
}

/// Kleines Zeichen an der Kategorie: woher sie automatisch kam.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct HerkunftMarke {
    /// „ki“ oder „haendler“ (nur für Farbe und Tests).
    pub art: String,
    /// Kurz im Zeichen: „KI“ bzw. „Händler“.
    pub kurz: String,
    /// Ausgeschrieben für Beschriftung und Hinweis: „von der KI zugeordnet“.
    pub text: String,
}

/// Herkunft einer Kategorie für Filter und Zeichen (eine Wahrheit für Liste, Filter und Dialog).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Woher {
    Ki,
    Haendler,
    Regel,
    Hand,
    Uebernommen,
    Vorschlag,
    Ohne,
    Sonst,
}

impl Woher {
    fn wert(self) -> &'static str {
        match self {
            Woher::Ki => "ki",
            Woher::Haendler => "haendler",
            Woher::Regel => "regel",
            Woher::Hand => "hand",
            Woher::Uebernommen => "uebernommen",
            Woher::Vorschlag => "vorschlag",
            Woher::Ohne => "ohne",
            Woher::Sonst => "",
        }
    }
}

/// Auswahl „Herkunft“ hinter „Filter ▾“.
const HERKUNFT_PUNKTE: [(&str, &str); 8] = [
    ("", "Alle"),
    ("ki", "von der KI"),
    ("haendler", "Händlerwissen"),
    ("regel", "Regel"),
    ("hand", "von Hand"),
    ("uebernommen", "übernommen (Import)"),
    ("vorschlag", "Vorschlag, unbestätigt"),
    ("ohne", "ohne Kategorie"),
];

/// Umsätze, deren Kategorie ein (unbestätigter) Vorschlag der KI ist.
fn ki_vorschlaege(h: &Haushalt) -> Ergebnis<std::collections::HashSet<i64>> {
    let mut stmt = h.conn.prepare(
        "SELECT u.id FROM umsatz u JOIN ki_entscheidung e
           ON e.aktion = 'kategorie' AND e.bezug_art = 'umsatz' AND e.bezug_id = u.id
          AND e.wert = CAST(u.kategorie_id AS TEXT)
         WHERE u.kategorie_herkunft = 'vorschlag'",
    )?;
    let ids = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

fn woher(u: &Umsatz, ki_vorschlag: &std::collections::HashSet<i64>) -> Woher {
    if u.aufgeteilt {
        return Woher::Hand;
    }
    if u.gegenbuchung_id.is_some() {
        return Woher::Sonst;
    }
    match u.herkunft {
        _ if u.kategorie_id.is_none() => Woher::Ohne,
        Some(Herkunft::Ki) => Woher::Ki,
        Some(Herkunft::Vorschlag) if ki_vorschlag.contains(&u.id) => Woher::Ki,
        Some(Herkunft::Vorschlag) => Woher::Vorschlag,
        Some(Herkunft::Haendler) => Woher::Haendler,
        Some(Herkunft::Regel) => Woher::Regel,
        Some(Herkunft::Hand) => Woher::Hand,
        Some(Herkunft::Uebernommen) => Woher::Uebernommen,
        Some(Herkunft::Automatik) | None => Woher::Sonst,
    }
}

fn marke(w: Woher) -> Option<HerkunftMarke> {
    let (kurz, text) = match w {
        Woher::Ki => ("KI", "von der KI zugeordnet"),
        Woher::Haendler => ("Händler", "vom eingebauten Händlerwissen zugeordnet"),
        _ => return None,
    };
    Some(HerkunftMarke {
        art: w.wert().into(),
        kurz: kurz.into(),
        text: text.into(),
    })
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct BuchungZeile {
    pub id: i64,
    /// „30.11.“
    pub datum: String,
    pub name: String,
    pub zweck: String,
    pub kategorie: KategoriePille,
    pub konto: String,
    /// „vorgemerkt“, „gebucht“ oder „nachgewiesen“.
    pub stufe: String,
    /// Betrag mit Plus bei Eingängen, z. B. „+3.150,00 €“.
    pub betrag: BetragAnzeige,
    pub eingang: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct KategorieSummeZeile {
    /// Wert für den Kategorie-Filter („7“ oder „ohne“).
    pub wert: String,
    pub name: String,
    pub anzahl_text: String,
    pub kennzahl: Kennzahl,
    pub gewaehlt: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BuchungenAnsicht {
    pub monat: String,
    pub monat_text: String,
    pub vorheriger: Option<String>,
    pub naechster: Option<String>,
    pub monate: Vec<Auswahlpunkt>,
    pub konten: Vec<Auswahlpunkt>,
    pub kategorien: Vec<Auswahlpunkt>,
    pub personen: Vec<Auswahlpunkt>,
    /// Auswahl „Herkunft“.
    pub herkuenfte: Vec<Auswahlpunkt>,
    /// Mit Herkunftsfilter ein Satz, was man hier tun kann; sonst `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub herkunft_hinweis: Option<String>,
    pub zeilen: Vec<BuchungZeile>,
    /// Zeichen an der Kategorie je Zeile (Schlüssel: Kennung der Buchung als
    /// Text), nur für Zuordnungen der KI und des Händlerwissens – damit man sie findet und prüft.
    pub herkunft_marken: std::collections::BTreeMap<String, HerkunftMarke>,
    /// Schritt 8 · S: Auswahl „Schlagwort“ („“ alle, „ohne“, Id).
    pub schlagwoerter: Vec<Auswahlpunkt>,
    /// Schritt 8 · S: Schlagwörter je Zeile (Schlüssel: Kennung der Buchung als Text), auch die
    /// ihrer Teile; Zeilen ohne Schlagwort fehlen.
    pub schlagwort_marken: std::collections::BTreeMap<String, Vec<String>>,
    /// Alle vorhandenen Schlagwörter (für „Schlagwort vergeben“ bei mehreren Buchungen).
    pub alle_schlagwoerter: Vec<String>,
    /// Schritt 8 · S: Auswahl „Plan“ („“ alle, „ohne“ = ohne Planposten).
    pub plaene: Vec<Auswahlpunkt>,
    /// Mit „ohne Planposten“: die Zahl „Nicht im Plan“ aus dem Monatsblatt; sonst `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nicht_im_plan: Option<crate::auswertung::nicht_im_plan::NichtImPlan>,
    /// Schritt 9 · G: Auswahl „Erstattung“ („“ alle, „erstattet“, „ohne_kauf“).
    pub erstattungen: Vec<Auswahlpunkt>,
    /// Zeichen „erstattet“, „teilweise erstattet“ bzw. „Erstattung“ je Zeile (Schlüssel: Kennung
    /// der Buchung als Text); Zeilen ohne Erstattung fehlen.
    pub erstattung_marken: std::collections::BTreeMap<String, super::erstattungen::ErstattungMarke>,
    /// Mit Filter „Gutschrift ohne Kauf“ ein Satz, was man hier tun kann.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub erstattung_hinweis: Option<String>,
    pub seite: usize,
    pub seiten: usize,
    pub seiten_text: String,
    /// „43 von 89 Buchungen, davon 2 vorgemerkt“
    pub anzahl_text: String,
    pub einnahmen: Kennzahl,
    pub ausgaben: Kennzahl,
    pub hinweis_umbuchungen: String,
    /// Schritt 7 · U: „8 Umbuchungen erkannt, davon 6 regelmäßig“ mit Liste; `None` ohne Umbuchungen.
    pub umbuchungen: Option<super::umbuchungen::UmbuchungenUebersicht>,
    pub summen_titel: String,
    pub kategorie_summen: Vec<KategorieSummeZeile>,
    pub leer_text: String,
    /// Zusätzlicher Hinweis (z. B. in der Vorschau, wenn ein Filter dort nicht wirkt).
    pub hinweis: Option<String>,
}

const MONATE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

fn monat_lesen(text: &str) -> Option<(i32, Month)> {
    let (j, m) = text.trim().split_once('-')?;
    let jahr: i32 = j.parse().ok()?;
    let monat = Month::try_from(m.parse::<u8>().ok()?).ok()?;
    Some((jahr, monat))
}

fn monat_wert(jahr: i32, monat: Month) -> String {
    format!("{jahr:04}-{:02}", monat as u8)
}

fn monat_text(jahr: i32, monat: Month) -> String {
    format!("{} {jahr}", MONATE[monat as usize - 1])
}

fn monatsgrenzen(jahr: i32, monat: Month) -> (Tag, Tag) {
    let von = Date::from_calendar_date(jahr, monat, 1).expect("erster Tag gibt es immer");
    let bis = Date::from_calendar_date(jahr, monat, monat.length(jahr))
        .expect("letzter Tag gibt es immer");
    (von, bis)
}

fn naechster_monat(jahr: i32, monat: Month) -> (i32, Month) {
    if monat == Month::December {
        (jahr + 1, Month::January)
    } else {
        (jahr, monat.next())
    }
}

fn vorheriger_monat(jahr: i32, monat: Month) -> (i32, Month) {
    if monat == Month::January {
        (jahr - 1, Month::December)
    } else {
        (jahr, monat.previous())
    }
}

/// Filter aus der Anfrage der Oberfläche.
pub fn filter(h: &Haushalt, heute: Tag, a: &Anfrage) -> Ergebnis<Filter> {
    let (jahr, monat) = a
        .monat
        .as_deref()
        .and_then(monat_lesen)
        .unwrap_or((heute.year(), heute.month()));
    let (von, bis) = monatsgrenzen(jahr, monat);
    let kategorie = match a.kategorie.trim() {
        "" => KategorieFilter::Alle,
        "ohne" => KategorieFilter::Ohne,
        t => KategorieFilter::Kategorie(
            t.parse()
                .map_err(|_| Fehler::Ungueltig("Unbekannte Kategorie im Filter.".into()))?,
        ),
    };
    let person = match a.person.trim() {
        "" => PersonFilter::Alle,
        "gemeinsam" => PersonFilter::Gemeinsam,
        t => PersonFilter::Person(
            t.strip_prefix("person:")
                .and_then(|p| p.parse().ok())
                .ok_or_else(|| Fehler::Ungueltig("Unbekannte Person im Filter.".into()))?,
        ),
    };
    let _ = h;
    Ok(Filter {
        von,
        bis,
        konto_id: a.konto,
        kategorie,
        person,
        text: a.text.trim().to_string(),
    })
}

/// Betrag mit Plus bei Eingängen („+3.150,00 €“), sonst wie gewohnt.
pub fn betrag_mit_vorzeichen(c: Cent) -> BetragAnzeige {
    let mut b = BetragAnzeige::from(c);
    if c > Cent::NULL {
        b.text = format!("+{}", b.text);
    }
    b
}

fn konten_namen(h: &Haushalt) -> Ergebnis<Vec<(i64, String, bool)>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, name, aktiv FROM konto ORDER BY sortierung, id")?;
    let liste = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn personen_auswahl(h: &Haushalt) -> Ergebnis<Vec<(i64, String)>> {
    let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
    let liste = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Kategorien zur Auswahl (aktive; ausgeblendete nur, wenn `auch` sie nennt).
pub(crate) fn kategorie_auswahl(h: &Haushalt, auch: Option<i64>) -> Ergebnis<Vec<Auswahlpunkt>> {
    Ok(super::alle(h)?
        .into_iter()
        .filter(|k| k.aktiv || Some(k.id) == auch)
        .map(|k| punkt(k.id.to_string(), k.pfad))
        .collect())
}

fn pille(u: &Umsatz, kategorien: &HashMap<i64, super::Kategorie>) -> KategoriePille {
    let k = u.kategorie_id.and_then(|i| kategorien.get(&i));
    let (text, art) = if u.aufgeteilt {
        ("aufgeteilt".to_string(), "aufgeteilt")
    } else if let Some(k) = k {
        if k.kennung.as_deref() == Some(UMBUCHUNG) {
            (k.pfad.clone(), "umbuchung")
        } else if u.herkunft == Some(Herkunft::Vorschlag) {
            (format!("{} (Vorschlag)", k.pfad), "vorschlag")
        } else {
            (k.pfad.clone(), "normal")
        }
    } else if u.gegenbuchung_id.is_some() {
        ("Umbuchung".to_string(), "umbuchung")
    } else {
        ("ohne Kategorie".to_string(), "ohne")
    };
    KategoriePille {
        text,
        art: art.into(),
    }
}

fn kontoname(konten: &[(i64, String, bool)], id: i64) -> String {
    konten
        .iter()
        .find(|k| k.0 == id)
        .map(|k| k.1.clone())
        .unwrap_or_default()
}

/// Anzeigename: Umbuchungspaare zeigen das andere Konto, sonst die Gegenpartei.
fn anzeigename(h: &Haushalt, u: &Umsatz, konten: &[(i64, String, bool)]) -> Ergebnis<String> {
    if let Some(g) = u.gegenbuchung_id {
        let gegen_konto: Option<i64> = h
            .conn
            .query_row(
                "SELECT konto_id FROM umsatz WHERE id = ?1",
                params![g],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(k) = gegen_konto {
            let name = kontoname(konten, k);
            return Ok(if u.betrag.ist_negativ() {
                format!("Umbuchung an {name}")
            } else {
                format!("Umbuchung von {name}")
            });
        }
    }
    Ok(if u.gegenpartei.trim().is_empty() {
        "ohne Gegenpartei".into()
    } else {
        u.gegenpartei.trim().to_string()
    })
}

pub fn ansicht(h: &Haushalt, heute: Tag, a: &Anfrage) -> Ergebnis<BuchungenAnsicht> {
    ansicht_mit_seitengroesse(h, heute, a, SEITENGROESSE)
}

pub fn ansicht_mit_seitengroesse(
    h: &Haushalt,
    heute: Tag,
    a: &Anfrage,
    groesse: usize,
) -> Ergebnis<BuchungenAnsicht> {
    let f = filter(h, heute, a)?;
    let (jahr, monat) = (f.von.year(), f.von.month());
    let ki_vorschlag = ki_vorschlaege(h)?;
    let herkunft_wahl = HERKUNFT_PUNKTE
        .iter()
        .map(|(w, _)| *w)
        .find(|w| *w == a.herkunft.trim())
        .ok_or_else(|| Fehler::Ungueltig("Unbekannte Herkunft im Filter.".into()))?;
    // Herkunft grenzt Buchungen und ihre Posten ein; Summen und Kennzahl-Namen tragen es mit.
    let eingrenzen = |mut a: summen::Auswahl| {
        if !herkunft_wahl.is_empty() {
            a.umsaetze
                .retain(|u| woher(u, &ki_vorschlag).wert() == herkunft_wahl);
            let ids: std::collections::HashSet<i64> = a.umsaetze.iter().map(|u| u.id).collect();
            a.posten.retain(|p| ids.contains(&p.umsatz_id));
        }
        a
    };
    // Schritt 8 · S: Schlagwort und „ohne Planposten“ grenzen die Posten ein (ein Schlagwort an
    // einem Teil gilt nur für diesen Teil); danach bleiben die Buchungen mit passenden Posten.
    let karte = crate::schlagwoerter::Karte::laden(h)?;
    let alle_sw = crate::schlagwoerter::alle(h)?;
    let schlagwort_wahl = match a.schlagwort.trim() {
        "" => crate::schlagwoerter::Wahl::default(),
        "ohne" => crate::schlagwoerter::Wahl {
            ohne: true,
            ids: Vec::new(),
        },
        t => {
            let id: i64 = t
                .parse()
                .map_err(|_| Fehler::Ungueltig("Unbekanntes Schlagwort im Filter.".into()))?;
            if !alle_sw.iter().any(|s| s.id == id) {
                return Err(Fehler::Ungueltig(
                    "Dieses Schlagwort gibt es nicht mehr.".into(),
                ));
            }
            crate::schlagwoerter::Wahl {
                ohne: false,
                ids: vec![id],
            }
        }
    };
    let ohne_plan = match a.plan.trim() {
        "" => false,
        "ohne" => true,
        _ => return Err(Fehler::Ungueltig("Unbekannter Plan-Filter.".into())),
    };
    let monat_wahl = crate::plan::kalender::Monat::von(f.von);
    let im_plan = if ohne_plan {
        crate::auswertung::nicht_im_plan::im_plan(h, monat_wahl)?
    } else {
        Default::default()
    };
    let eingrenzen = |a: summen::Auswahl| {
        let mut a = eingrenzen(a);
        if !schlagwort_wahl.ist_alle() || ohne_plan {
            a.posten.retain(|p| {
                schlagwort_wahl.passt_posten(&karte, p.umsatz_id, p.teil, p.kauf())
                    && (!ohne_plan
                        || (!p.umbuchung
                            && !im_plan.zaehlt(p.umsatz_id, p.kauf().map_or(p.teil, |k| k.1))))
            });
            let ids: std::collections::HashSet<i64> =
                a.posten.iter().map(|p| p.umsatz_id).collect();
            a.umsaetze.retain(|u| ids.contains(&u.id));
        }
        a
    };
    // Schritt 9 · G: Filter „Erstattung“ grenzt die Buchungen ein (alle ihre Posten bleiben).
    let erstattung_wahl = match a.erstattung.trim() {
        "" => "",
        "erstattet" => "erstattet",
        "ohne_kauf" => "ohne_kauf",
        _ => return Err(Fehler::Ungueltig("Unbekannter Erstattungs-Filter.".into())),
    };
    let stand = super::erstattungen::Stand::laden(h)?;
    let alle_kategorien = super::alle(h)?;
    let mut ohne_kauf: std::collections::HashSet<i64> = std::collections::HashSet::new();
    if erstattung_wahl == "ohne_kauf" {
        for u in summen::auswaehlen(h, &f.ohne_kategorie_wahl())?.umsaetze {
            if stand.gutschrift_ohne_kauf(h, &u, &alle_kategorien)? {
                ohne_kauf.insert(u.id);
            }
        }
    }
    let eingrenzen = |a: summen::Auswahl| {
        let mut a = eingrenzen(a);
        if !erstattung_wahl.is_empty() {
            a.umsaetze.retain(|u| match erstattung_wahl {
                "erstattet" => stand.beteiligt(u.id),
                _ => ohne_kauf.contains(&u.id),
            });
            let ids: std::collections::HashSet<i64> = a.umsaetze.iter().map(|u| u.id).collect();
            a.posten.retain(|p| ids.contains(&p.umsatz_id));
        }
        a
    };
    let zusatz = |mut k: Kennzahl| {
        if !erstattung_wahl.is_empty() {
            k.schluessel = format!("{}|erstattung={erstattung_wahl}", k.schluessel);
        }
        if !herkunft_wahl.is_empty() {
            k.schluessel = format!("{}|herkunft={herkunft_wahl}", k.schluessel);
        }
        if !a.schlagwort.trim().is_empty() {
            k.schluessel = format!("{}|schlagwort={}", k.schluessel, a.schlagwort.trim());
        }
        if ohne_plan {
            k.schluessel = format!("{}|plan=ohne", k.schluessel);
        }
        k
    };
    let auswahl = eingrenzen(summen::auswaehlen(h, &f)?);
    let (einnahmen, ausgaben) = summen::einnahmen_ausgaben_aus(&auswahl, &f);
    let (einnahmen, ausgaben) = (zusatz(einnahmen), zusatz(ausgaben));
    let ohne_kat = f.ohne_kategorie_wahl();
    let summen_auswahl = if ohne_kat == f {
        None
    } else {
        Some(eingrenzen(summen::auswaehlen(h, &ohne_kat)?))
    };
    let je_kategorie =
        summen::je_kategorie_aus(summen_auswahl.as_ref().unwrap_or(&auswahl), &ohne_kat);
    let gewaehlt = match f.kategorie {
        KategorieFilter::Alle => None,
        KategorieFilter::Ohne => Some("ohne".to_string()),
        KategorieFilter::Kategorie(k) => Some(k.to_string()),
    };
    let kategorie_summen = je_kategorie
        .into_iter()
        .map(|s| {
            let wert = s
                .kategorie_id
                .map(|k| k.to_string())
                .unwrap_or_else(|| "ohne".into());
            KategorieSummeZeile {
                gewaehlt: gewaehlt.as_deref() == Some(wert.as_str()),
                wert,
                name: s.kennzahl.titel.clone(),
                anzahl_text: if s.anzahl == 1 {
                    "1 Buchung".into()
                } else {
                    format!("{} Buchungen", s.anzahl)
                },
                kennzahl: zusatz(s.kennzahl),
            }
        })
        .collect();

    let konten = konten_namen(h)?;
    let kategorien: HashMap<i64, super::Kategorie> = auswahl
        .kategorien
        .iter()
        .map(|k| (k.id, k.clone()))
        .collect();
    let gesamt: i64 = h
        .conn
        .query_row("SELECT COUNT(*) FROM umsatz", [], |r| r.get(0))?;
    let anzahl = auswahl.umsaetze.len();
    let vorgemerkt = auswahl
        .umsaetze
        .iter()
        .filter(|u| u.stufe == "vorgemerkt")
        .count();
    let groesse = groesse.max(1);
    let seiten = anzahl.div_ceil(groesse).max(1);
    let seite = a.seite.unwrap_or(1).clamp(1, seiten);
    let mut zeilen = Vec::new();
    let mut herkunft_marken = std::collections::BTreeMap::new();
    let mut schlagwort_marken = std::collections::BTreeMap::new();
    let mut erstattung_marken = std::collections::BTreeMap::new();
    for u in auswahl
        .umsaetze
        .iter()
        .skip((seite - 1) * groesse)
        .take(groesse)
    {
        let wirkung = stand.wirkung(u.id);
        if wirkung.is_none()
            && let Some(m) = marke(woher(u, &ki_vorschlag))
        {
            herkunft_marken.insert(u.id.to_string(), m);
        }
        if let Some(m) = stand.marke(u) {
            erstattung_marken.insert(u.id.to_string(), m);
        }
        let sw = karte.an_buchung(u.id);
        if !sw.is_empty() {
            schlagwort_marken.insert(u.id.to_string(), sw);
        }
        zeilen.push(BuchungZeile {
            id: u.id,
            datum: datum::anzeigen_kurz(u.datum),
            name: anzeigename(h, u, &konten)?,
            zweck: u.zweck.trim().to_string(),
            kategorie: match wirkung {
                // Schritt 9 · G: Eine verbundene Gutschrift zählt in der Kategorie des Kaufs.
                Some(w) => KategoriePille {
                    text: w
                        .kategorie_id
                        .and_then(|k| kategorien.get(&k))
                        .map(|k| k.pfad.clone())
                        .unwrap_or_else(|| "ohne Kategorie".into()),
                    art: if w.kategorie_id.is_some() {
                        "normal"
                    } else {
                        "ohne"
                    }
                    .into(),
                },
                None => pille(u, &kategorien),
            },
            konto: kontoname(&konten, u.konto_id),
            stufe: u.stufe.clone(),
            betrag: betrag_mit_vorzeichen(u.betrag),
            eingang: u.betrag > Cent::NULL,
        });
    }

    // Monate zur Auswahl: vom ersten Umsatz bis heute (oder zum letzten Umsatz), neueste zuerst.
    let grenzen: (Option<String>, Option<String>) =
        h.conn
            .query_row("SELECT MIN(datum), MAX(datum) FROM umsatz", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
    let erster = grenzen
        .0
        .as_deref()
        .and_then(datum::lesen)
        .map(|d| d.min(heute))
        .unwrap_or(heute);
    let letzter = grenzen
        .1
        .as_deref()
        .and_then(datum::lesen)
        .map(|d| d.max(heute))
        .unwrap_or(heute);
    let mut monate = Vec::new();
    let mut m = (letzter.year(), letzter.month());
    let anfang = (erster.year(), erster.month());
    let gewaehlt_m = (jahr, monat);
    let mut gewaehlt_dabei = false;
    loop {
        if m == gewaehlt_m {
            gewaehlt_dabei = true;
        }
        monate.push(punkt(monat_wert(m.0, m.1), monat_text(m.0, m.1)));
        if (m.0, m.1 as u8) <= (anfang.0, anfang.1 as u8) || monate.len() >= 240 {
            break;
        }
        m = vorheriger_monat(m.0, m.1);
    }
    if !gewaehlt_dabei {
        monate.push(punkt(monat_wert(jahr, monat), monat_text(jahr, monat)));
    }
    let (vj, vm) = vorheriger_monat(jahr, monat);
    let (nj, nm) = naechster_monat(jahr, monat);

    let mut kategorie_punkte = vec![punkt("", "Alle"), punkt("ohne", "ohne Kategorie")];
    let gewaehlte_kategorie = match f.kategorie {
        KategorieFilter::Kategorie(k) => Some(k),
        _ => None,
    };
    kategorie_punkte.extend(kategorie_auswahl(h, gewaehlte_kategorie)?);
    let mut personen = vec![punkt("", "Alle")];
    for (id, name) in personen_auswahl(h)? {
        personen.push(punkt(format!("person:{id}"), name));
    }
    personen.push(punkt("gemeinsam", "gemeinsam"));
    let mut konto_punkte = vec![punkt("", "Alle Konten")];
    for (id, name, aktiv) in &konten {
        if *aktiv || f.konto_id == Some(*id) {
            konto_punkte.push(punkt(id.to_string(), name.clone()));
        }
    }

    let gefiltert = f.konto_id.is_some()
        || f.kategorie != KategorieFilter::Alle
        || f.person != PersonFilter::Alle
        || !f.text.is_empty()
        || !herkunft_wahl.is_empty()
        || !schlagwort_wahl.ist_alle()
        || ohne_plan
        || !erstattung_wahl.is_empty();
    let nicht_im_plan = if ohne_plan {
        let kennzahl = crate::auswertung::nicht_im_plan::kennzahl(h, monat_wahl, heute)?;
        let liste = Cent::new(einnahmen.betrag.cent) + Cent::new(ausgaben.betrag.cent);
        let weiter = f.konto_id.is_some()
            || f.kategorie != KategorieFilter::Alle
            || f.person != PersonFilter::Alle
            || !f.text.is_empty()
            || !herkunft_wahl.is_empty()
            || !schlagwort_wahl.ist_alle();
        Some(crate::auswertung::nicht_im_plan::NichtImPlan {
            hinweis: crate::auswertung::nicht_im_plan::abgleich_hinweis(
                Cent::new(kennzahl.betrag.cent),
                liste,
                weiter,
            ),
            text: format!(
                "Buchungen ohne Planposten im {} – Einnahmen minus Ausgaben ergeben „Nicht im Plan“ aus dem Monatsblatt.",
                monat_text(jahr, monat)
            ),
            kennzahl,
        })
    } else {
        None
    };
    let mut schlagwort_punkte = vec![punkt("", "Alle"), punkt("ohne", "ohne Schlagwort")];
    schlagwort_punkte.extend(
        alle_sw
            .iter()
            .map(|s| punkt(s.id.to_string(), s.name.clone())),
    );
    let herkunft_hinweis = match herkunft_wahl {
        "ki" | "haendler" if anzahl > 0 => Some(format!(
            "{} {} {} im {}. Zum Prüfen eine Zeile öffnen: „Stimmt so“ bestätigt, „Ändern“ korrigiert – auf Wunsch künftig immer so.",
            anzahl,
            if anzahl == 1 { "Buchung" } else { "Buchungen" },
            if herkunft_wahl == "ki" {
                "von der KI zugeordnet"
            } else {
                "vom Händlerwissen zugeordnet"
            },
            monat_text(jahr, monat)
        )),
        _ => None,
    };
    Ok(BuchungenAnsicht {
        monat: monat_wert(jahr, monat),
        monat_text: monat_text(jahr, monat),
        vorheriger: Some(monat_wert(vj, vm)),
        naechster: Some(monat_wert(nj, nm)),
        monate,
        konten: konto_punkte,
        kategorien: kategorie_punkte,
        personen,
        herkuenfte: HERKUNFT_PUNKTE.iter().map(|(w, t)| punkt(*w, *t)).collect(),
        herkunft_hinweis,
        zeilen,
        herkunft_marken,
        schlagwoerter: schlagwort_punkte,
        schlagwort_marken,
        alle_schlagwoerter: alle_sw.iter().map(|s| s.name.clone()).collect(),
        plaene: vec![
            punkt("", "Alle"),
            punkt("ohne", "ohne Planposten (Nicht im Plan)"),
        ],
        nicht_im_plan,
        erstattungen: vec![
            punkt("", "Alle"),
            punkt("erstattet", "erstattet (Kauf mit Gutschrift)"),
            punkt("ohne_kauf", "Gutschrift ohne Kauf"),
        ],
        erstattung_hinweis: (erstattung_wahl == "ohne_kauf" && anzahl > 0).then(|| {
            format!(
                "{} {} im {}, {} nach einer Erstattung {}. Zum Verbinden eine Zeile öffnen: Abschnitt „Erstattung“.",
                anzahl,
                if anzahl == 1 { "Eingang" } else { "Eingänge" },
                monat_text(jahr, monat),
                if anzahl == 1 { "der" } else { "die" },
                if anzahl == 1 { "aussieht" } else { "aussehen" }
            )
        }),
        erstattung_marken,
        seite,
        seiten,
        seiten_text: format!("Seite {seite} von {seiten}"),
        anzahl_text: match (anzahl, vorgemerkt) {
            (n, 0) => format!("{n} von {gesamt} Buchungen"),
            (n, v) => format!("{n} von {gesamt} Buchungen, davon {v} vorgemerkt"),
        },
        einnahmen,
        ausgaben,
        hinweis_umbuchungen: "Umbuchungen zwischen eigenen Konten zählen nicht mit.".into(),
        umbuchungen: super::umbuchungen::uebersicht(h, f.von, f.bis, f.konto_id)?,
        summen_titel: format!("Je Kategorie · {}", monat_text(jahr, monat)),
        kategorie_summen,
        leer_text: if gefiltert {
            "Keine Buchungen für diese Filter.".into()
        } else {
            format!("Keine Buchungen im {}.", monat_text(jahr, monat))
        },
        hinweis: None,
    })
}

// ── Seitenpanel ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Angabe {
    pub wert: String,
    pub notiz: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct TeilZeile {
    pub betrag: BetragAnzeige,
    pub kategorie: String,
    pub person: String,
    pub notiz: String,
    /// Schritt 8 · S: Schlagwörter nur dieses Teils (die der ganzen Buchung stehen an der Buchung).
    pub schlagwoerter: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Kandidat {
    pub id: i64,
    pub text: String,
    pub betrag: BetragAnzeige,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BuchungDetail {
    pub id: i64,
    pub titel: String,
    pub betrag: BetragAnzeige,
    /// „24.11.2026 · Wertstellung 24.11. · Gemeinschaftskonto“
    pub unterzeile: String,
    pub stufe: String,
    pub stufe_text: String,
    /// Gegenpartei und Verwendungszweck, wie sie gekommen sind.
    pub originaltext: String,
    pub herkunft: String,
    pub kategorie: Angabe,
    /// Wert für die Kategorie-Auswahl („“ = ohne).
    pub kategorie_wahl: String,
    pub vorschlag: bool,
    /// Schritt 7 · K: Die Kategorie hat die KI gesetzt (automatisch oder als Vorschlag) – die
    /// Buchung zeigt „von der KI“ und lädt zum schnellen Ändern ein.
    pub von_der_ki: bool,
    /// Zeichen „KI“ bzw. „Händler“ wie in der Liste; sonst `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub herkunft_marke: Option<HerkunftMarke>,
    /// Knopf zum Bestätigen einer automatischen Zuordnung: „Übernehmen“ (Vorschlag) oder
    /// „Stimmt so“ (KI, Händlerwissen); `None`, wenn es nichts zu bestätigen gibt.
    pub bestaetigen_text: Option<String>,
    /// Beschriftung für „künftig immer so“, falls eine Gegenpartei da ist.
    pub kuenftig_text: Option<String>,
    pub aufgeteilt: bool,
    pub teile: Vec<TeilZeile>,
    pub teile_text: String,
    pub umbuchung: Option<Angabe>,
    pub umbuchung_moeglich: bool,
    pub kandidaten: Vec<Kandidat>,
    pub notiz: String,
    pub kategorien: Vec<Auswahlpunkt>,
    pub personen: Vec<Auswahlpunkt>,
    /// Schritt 8 · S: Schlagwörter der ganzen Buchung.
    pub schlagwoerter: Vec<String>,
    /// Vorschläge ohne KI: Schlagwörter anderer Buchungen derselben Gegenpartei.
    pub schlagwort_vorschlaege: Vec<String>,
    /// Alle vorhandenen Schlagwörter (zum Auswählen beim Eintippen).
    pub alle_schlagwoerter: Vec<String>,
    /// Schritt 9 · G: Abschnitt „Erstattung“ (Gutschrift ↔ Kauf); `None`, wenn es nichts zu sagen gibt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub erstattung: Option<super::erstattungen::ErstattungAngabe>,
    /// Schritt 9 · G: Die Kategorie kommt vom verbundenen Kauf (Gutschrift) – ändern geht dort.
    pub kategorie_vom_kauf: bool,
}

fn stufe_text(stufe: &str) -> &'static str {
    match stufe {
        "vorgemerkt" => "vorgemerkt – noch nicht gebucht",
        "nachgewiesen" => "nachgewiesen durch Kontoauszug",
        _ => "gebucht, noch ohne Kontoauszug",
    }
}

fn herkunft_text(h: &Haushalt, u: &Umsatz) -> Ergebnis<String> {
    if let Some(id) = u.herkunft_id {
        let bez: Option<(String, String)> = h
            .conn
            .query_row(
                "SELECT bezeichnung, eingelesen FROM herkunft WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((b, eingelesen)) = bez {
            let tag = datum::lesen(eingelesen.get(..10).unwrap_or_default())
                .map(|d| format!(" · eingelesen am {}", datum::anzeigen(d)))
                .unwrap_or_default();
            return Ok(format!("Herkunft: {b}{tag}"));
        }
    }
    Ok(match u.quelle.as_str() {
        "beispiel" => "Herkunft: erfundene Beispieldaten".into(),
        "hand" | "von_hand" => "Herkunft: von Hand erfasst".into(),
        q => format!("Herkunft: {q}"),
    })
}

pub fn detail(h: &Haushalt, id: i64) -> Ergebnis<BuchungDetail> {
    let u = super::umsatz(h, id)?;
    let herkunft_detail = woher(&u, &ki_vorschlaege(h)?);
    let konten = konten_namen(h)?;
    let kategorien = super::alle(h)?;
    let pfad = |k: Option<i64>| {
        k.and_then(|i| kategorien.iter().find(|x| x.id == i))
            .map(|x| x.pfad.clone())
    };
    let personen = personen_auswahl(h)?;

    let regel_text = match u.regel_id {
        Some(r) => super::regeln::finden(h, r)
            .ok()
            .map(|r| format!("automatisch per Regel „{}“", r.muster)),
        None => None,
    };
    let kategorie = if u.aufgeteilt {
        Angabe {
            wert: "aufgeteilt".into(),
            notiz: "Die Kategorien stehen an den Teilen.".into(),
        }
    } else {
        Angabe {
            wert: pfad(u.kategorie_id).unwrap_or_else(|| "ohne Kategorie".into()),
            notiz: match u.herkunft {
                Some(Herkunft::Hand) => "von Hand zugeordnet".into(),
                Some(Herkunft::Regel) => {
                    regel_text.unwrap_or_else(|| "per Regel (Regel inzwischen gelöscht)".into())
                }
                Some(Herkunft::Automatik) if u.gegenbuchung_id.is_some() => {
                    "automatisch: Umbuchung zwischen eigenen Konten".into()
                }
                Some(Herkunft::Automatik) => "automatisch erkannt".into(),
                Some(Herkunft::Uebernommen) => match &u.kategorie_text {
                    Some(t) => format!("übernommen aus der Quelle („{t}“)"),
                    None => "übernommen aus der Quelle".into(),
                },
                Some(Herkunft::Vorschlag) if crate::ki::kategorie_von_der_ki(h, u.id)? => {
                    "Vorschlag der KI – bitte bestätigen".into()
                }
                Some(Herkunft::Vorschlag) => {
                    "Vorschlag aus früheren Buchungen derselben Gegenpartei – bitte bestätigen"
                        .into()
                }
                Some(Herkunft::Ki) => "von der KI zugeordnet".into(),
                Some(Herkunft::Haendler) => {
                    super::haendler::notiz(&u.gegenpartei, &u.zweck, u.betrag)
                }
                None => "Noch keine Kategorie. Bitte zuordnen.".into(),
            },
        }
    };

    // Schritt 9 · G: Eine verbundene Gutschrift zählt in der Kategorie ihres Kaufs.
    let wirkung = super::erstattungen::wirkungen(h)?.remove(&id);
    let kategorie = match &wirkung {
        Some(w) => Angabe {
            wert: pfad(w.kategorie_id).unwrap_or_else(|| "ohne Kategorie".into()),
            notiz: format!(
                "vom Kauf vom {} übernommen (Erstattung) · zum Ändern dort ändern oder die Verbindung lösen",
                datum::anzeigen(w.ausgabe_datum)
            ),
        },
        None => kategorie,
    };
    let teile = aufteilen::teile(h, id)?;
    let sw = crate::schlagwoerter::an_buchung(h, id)?;
    let person_name = |p: Option<i64>| {
        p.and_then(|p| personen.iter().find(|(i, _)| *i == p))
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| "gemeinsam".into())
    };
    let teile_zeilen: Vec<TeilZeile> = teile
        .iter()
        .map(|t| TeilZeile {
            betrag: BetragAnzeige::from(t.betrag),
            kategorie: pfad(t.kategorie_id).unwrap_or_else(|| "ohne Kategorie".into()),
            person: person_name(t.person_id),
            notiz: t.notiz.clone(),
            schlagwoerter: Vec::new(),
        })
        .collect();
    let mut teile_zeilen = teile_zeilen;
    for (z, namen) in teile_zeilen.iter_mut().zip(&sw.teile) {
        z.schlagwoerter = namen.clone();
    }

    let umbuchung = match u.gegenbuchung_id {
        Some(g) => {
            let v = super::umsatz(h, g)?;
            Some(Angabe {
                wert: format!(
                    "Gegenstück: {} · {} · {}",
                    kontoname(&konten, v.konto_id),
                    datum::anzeigen(v.datum),
                    betrag_mit_vorzeichen(v.betrag).text
                ),
                notiz: match u.umbuchung_herkunft.as_deref() {
                    Some("hand") => "von Hand verbunden · zählt nicht als Einnahme oder Ausgabe",
                    _ => "automatisch erkannt · zählt nicht als Einnahme oder Ausgabe",
                }
                .into(),
            })
        }
        None => None,
    };
    let kandidaten = super::umbuchungen::kandidaten(h, id)?
        .into_iter()
        .map(|v| Kandidat {
            id: v.id,
            text: format!(
                "{} · {} · {}",
                kontoname(&konten, v.konto_id),
                datum::anzeigen(v.datum),
                v.gegenpartei.trim()
            ),
            betrag: betrag_mit_vorzeichen(v.betrag),
        })
        .collect();

    let mut unterzeile = vec![datum::anzeigen(u.datum)];
    if let Some(w) = u.wertstellung
        && w != u.datum
    {
        unterzeile.push(format!("Wertstellung {}", datum::anzeigen_kurz(w)));
    }
    unterzeile.push(kontoname(&konten, u.konto_id));
    let mut original = u.gegenpartei.trim().to_string();
    if !u.zweck.trim().is_empty() {
        if !original.is_empty() {
            original.push_str(" · ");
        }
        original.push_str(u.zweck.trim());
    }
    let mut personen_punkte = vec![punkt("", "gemeinsam")];
    for (pid, name) in &personen {
        personen_punkte.push(punkt(pid.to_string(), name.clone()));
    }
    let summe_teile: Cent = teile.iter().map(|t| t.betrag).sum();
    Ok(BuchungDetail {
        id,
        titel: anzeigename(h, &u, &konten)?,
        betrag: betrag_mit_vorzeichen(u.betrag),
        unterzeile: unterzeile.join(" · "),
        stufe: u.stufe.clone(),
        stufe_text: stufe_text(&u.stufe).into(),
        originaltext: if original.is_empty() {
            "(ohne Text)".into()
        } else {
            original
        },
        herkunft: herkunft_text(h, &u)?,
        kategorie,
        kategorie_wahl: u.kategorie_id.map(|k| k.to_string()).unwrap_or_default(),
        vorschlag: wirkung.is_none() && u.herkunft == Some(Herkunft::Vorschlag),
        herkunft_marke: if wirkung.is_some() {
            None
        } else {
            marke(herkunft_detail)
        },
        bestaetigen_text: match (u.aufgeteilt, u.herkunft) {
            (true, _) => None,
            _ if wirkung.is_some() => None,
            (false, Some(Herkunft::Vorschlag)) => Some("Übernehmen".into()),
            (false, Some(Herkunft::Ki | Herkunft::Haendler)) if u.kategorie_id.is_some() => {
                Some("Stimmt so".into())
            }
            _ => None,
        },
        von_der_ki: wirkung.is_none()
            && !u.aufgeteilt
            && (u.herkunft == Some(Herkunft::Ki)
                || (u.herkunft == Some(Herkunft::Vorschlag)
                    && crate::ki::kategorie_von_der_ki(h, u.id)?)),
        kuenftig_text: if super::normal(&u.gegenpartei).is_empty() {
            None
        } else {
            Some(format!("Künftig immer so für „{}“", u.gegenpartei.trim()))
        },
        aufgeteilt: u.aufgeteilt,
        teile_text: if u.aufgeteilt {
            format!("{} Teile, zusammen {}", teile.len(), summe_teile)
        } else {
            String::new()
        },
        teile: teile_zeilen,
        umbuchung,
        umbuchung_moeglich: u.gegenbuchung_id.is_none() && !u.aufgeteilt,
        kandidaten,
        notiz: u.notiz.clone(),
        kategorien: kategorie_auswahl(h, u.kategorie_id)?,
        personen: personen_punkte,
        schlagwoerter: sw.ganz,
        schlagwort_vorschlaege: crate::schlagwoerter::vorschlaege(h, id)?,
        alle_schlagwoerter: crate::schlagwoerter::alle(h)?
            .into_iter()
            .map(|s| s.name)
            .collect(),
        erstattung: super::erstattungen::angabe(h, id)?,
        kategorie_vom_kauf: wirkung.is_some(),
    })
}

// ── Aufteilen aus der Eingabe der Oberfläche ────────────────────────────────

/// Ein Teil, wie er im Formular steht. `wert` ist ein Betrag („60,00“) oder Prozent („60“).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct TeilWunsch {
    pub wert: String,
    #[serde(default)]
    pub kategorie: Option<i64>,
    #[serde(default)]
    pub person: Option<i64>,
    #[serde(default)]
    pub notiz: String,
}

/// Aufteilen nach Eingabe: `art` = „betrag“ oder „prozent“.
pub fn aufteilen_aus_eingabe(
    h: &Haushalt,
    umsatz_id: i64,
    art: &str,
    teile: &[TeilWunsch],
) -> Ergebnis<()> {
    let teile: Vec<&TeilWunsch> = teile
        .iter()
        .filter(|t| !t.wert.trim().is_empty() || t.kategorie.is_some())
        .collect();
    match art {
        "prozent" => {
            let mut eingaben = Vec::new();
            for (i, t) in teile.iter().enumerate() {
                let text = t.wert.trim().trim_end_matches('%').trim();
                let prozent: u64 = text.parse().map_err(|_| {
                    Fehler::Ungueltig(format!(
                        "Teil {}: „{}“ ist keine ganze Prozentzahl.",
                        i + 1,
                        t.wert.trim()
                    ))
                })?;
                eingaben.push(ProzentEingabe {
                    prozent,
                    kategorie_id: t.kategorie,
                    person_id: t.person,
                    notiz: t.notiz.clone(),
                });
            }
            aufteilen::aufteilen_prozent(h, umsatz_id, &eingaben)
        }
        _ => {
            let mut eingaben = Vec::new();
            for (i, t) in teile.iter().enumerate() {
                let betrag: Cent = t.wert.parse().map_err(|e: crate::geld::KeinBetrag| {
                    Fehler::Ungueltig(format!("Teil {}: {e}", i + 1))
                })?;
                eingaben.push(TeilEingabe {
                    betrag: betrag.betrag(),
                    kategorie_id: t.kategorie,
                    person_id: t.person,
                    notiz: t.notiz.clone(),
                });
            }
            aufteilen::aufteilen(h, umsatz_id, &eingaben)
        }
    }
}
