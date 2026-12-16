//! Jahresrückblick: Einnahmen, Ausgaben, Überschuss und Sparquote eines Jahres, die größten
//! Bereiche mit Veränderung zum Vorjahr, Verträge (teurer, neu, beendet), Erstattungen, die größten
//! Einzelausgaben und der beste und schwächste Monat.
//!
//! Eine Wahrheit je Zahl: Summen, Monatswerte, Bereiche und der Vorjahresvergleich kommen aus
//! [`crate::auswertung::rechnen`] – mit denselben Kennzahl-Namen wie Überblick › Auswertungen,
//! Geld › Buchungen und das Monatsblatt. Der Jahresüberschuss ist die Summe der Monatsüberschüsse
//! (derselbe Wert `ueberschuss:<Monat>` wie im Monatsblatt). Eigene Zahlen dieses Moduls sind nur
//! die Sparquote und die Summe der Erstattungen, beide mit Rechenweg.

use super::text::{self, Art as TextArt, Begleittext, Vorlage};
use super::{Zeile, punkt};
use crate::auswertung::{self, Abfrage, AuswertungErgebnis, Gruppe, Kennzahl as Was};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::kategorien::liste::Auswahlpunkt;
use crate::kategorien::summen::{self, Filter};
use crate::plan::kalender::Monat;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt, vertraege, waechter};
use serde::Serialize;
use time::Month;

/// So viele Einzelausgaben zeigt der Rückblick.
pub const EINZELAUSGABEN: usize = 5;

/// Ein Bereich der Ausgaben (Hauptkategorie) mit Vorjahr.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Bereich {
    pub name: String,
    pub kennzahl: Kennzahl,
    /// „23 %“ – Anteil an allen Ausgaben.
    pub anteil: Option<String>,
    pub vorjahr: Option<Kennzahl>,
    /// Zeitraum minus Vorjahr, mit Rechenweg.
    pub differenz: Option<Kennzahl>,
    /// „mehr als im Vorjahr“, „weniger als im Vorjahr“, „wie im Vorjahr“ – nur mit Vorjahr.
    pub richtung: Option<String>,
    /// Nur für die Farbe: „achtung“ (mehr ausgegeben), „gut“ (weniger) oder „neutral“.
    pub ton: String,
}

/// Ein Monat mit seinem Überschuss („Höchster Überschuss · Oktober 2026“).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct MonatWert {
    pub titel: String,
    pub monat: String,
    pub kennzahl: Kennzahl,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Jahresrueckblick {
    pub jahr: i32,
    /// „Jahresrückblick 2026“
    pub titel: String,
    /// „01.01.2026 – 31.12.2026 · Stand 16.12.2026“
    pub untertitel: String,
    /// Jahre zur Auswahl (Kopfleiste), neuestes zuerst.
    pub jahre: Vec<Auswahlpunkt>,
    /// Satz, wenn das Jahr noch läuft.
    pub laeuft: Option<String>,
    /// Satz, wenn Kontoauszüge fehlen – steht sichtbar über den Zahlen.
    pub vorlaeufig: Option<String>,
    /// Weitere Hinweise zum Datenstand.
    pub hinweise: Vec<String>,
    /// Satz, wenn es im Jahr keine Buchungen gibt (dann fehlen alle Zahlen).
    pub leer: Option<String>,
    /// Einnahmen, Ausgaben, Überschuss, Sparquote.
    pub kennzahlen: Vec<Kennzahl>,
    /// „Vorjahr: 2025“ – nur wenn verglichen wird.
    pub vorjahr_titel: Option<String>,
    /// Vorjahressummen und Differenzen (Einnahmen, Ausgaben, Überschuss).
    pub vorjahr_summen: Vec<Kennzahl>,
    /// Satz, warum es keinen Vergleich gibt (keine oder unvollständige Daten im Vorjahr).
    pub vorjahr_hinweis: Option<String>,
    /// Überschuss je Monat – dasselbe Ergebnis wie die fertige Ansicht „Überschuss je Monat“.
    pub verlauf: Option<AuswertungErgebnis>,
    pub bester_monat: Option<MonatWert>,
    pub schwaechster_monat: Option<MonatWert>,
    pub bereiche: Vec<Bereich>,
    /// Verträge, deren Preis im Jahr gestiegen ist.
    pub teurer: Vec<Zeile>,
    pub vertraege_neu: Vec<Zeile>,
    pub vertraege_beendet: Vec<Zeile>,
    /// Summe der Gutschriften, die einem Kauf zugeordnet sind (schon in den Ausgaben abgezogen).
    pub erstattungen: Option<Kennzahl>,
    pub einzelausgaben: Vec<Zeile>,
    pub text: Begleittext,
}

/// Welches Jahr der Rückblick zuerst zeigt: ab dem 1. Dezember das laufende, sonst das Vorjahr.
/// Hat das Vorjahr keine Buchungen (Haushalt neu begonnen), das laufende Jahr.
pub fn standard_jahr(h: &Haushalt, heute: Tag) -> Ergebnis<i32> {
    if heute.month() == Month::December {
        return Ok(heute.year());
    }
    let vorjahr = heute.year() - 1;
    Ok(if jahre_mit_buchungen(h)?.contains(&vorjahr) {
        vorjahr
    } else {
        heute.year()
    })
}

fn jahre_mit_buchungen(h: &Haushalt) -> Ergebnis<Vec<i32>> {
    let mut stmt = h
        .conn
        .prepare("SELECT DISTINCT substr(datum, 1, 4) FROM umsatz ORDER BY 1 DESC")?;
    let jahre: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(jahre.iter().filter_map(|j| j.parse().ok()).collect())
}

/// Ab wann es Daten gibt: der früheste Anfangssaldo eines aktiven Kontos oder die erste Buchung.
pub(crate) fn daten_ab(h: &Haushalt) -> Ergebnis<Option<Tag>> {
    let text: Option<String> = h.conn.query_row(
        "SELECT MIN(t) FROM (SELECT MIN(anfangsdatum) AS t FROM konto WHERE aktiv = 1
                             UNION ALL SELECT MIN(datum) FROM umsatz)",
        [],
        |r| r.get(0),
    )?;
    Ok(text.as_deref().and_then(datum::lesen))
}

fn tag(jahr: i32, monat: Month, tag: u8) -> Tag {
    Tag::from_calendar_date(jahr, monat, tag).expect("gültiger Tag")
}

/// Zeitraum des Rückblicks: das ganze Jahr; im laufenden Jahr die ganzen Monate bis zum laufenden
/// (so vergleicht „mit Vorjahr“ dieselben Monate, und die Monatswerte ergeben genau die Summe).
pub fn zeitraum(jahr: i32, heute: Tag) -> (Tag, Tag, String) {
    let von = tag(jahr, Month::January, 1);
    if jahr == heute.year() && heute.month() != Month::December {
        let bis = Monat::von(heute).letzter();
        (
            von,
            bis,
            format!("{}..{}", datum::iso(von), datum::iso(bis)),
        )
    } else {
        (von, tag(jahr, Month::December, 31), jahr.to_string())
    }
}

fn abfrage(was: Was, gruppe: Gruppe, zeitraum: &str, vorjahr: bool) -> Abfrage {
    let mut a = Abfrage::neu(was, gruppe);
    a.zeitraum = zeitraum.into();
    a.vorjahr = vorjahr;
    a
}

pub(crate) fn sparquote(
    jahr: i32,
    einnahmen: &Kennzahl,
    ueberschuss: &Kennzahl,
) -> Option<Kennzahl> {
    let e = einnahmen.betrag.cent;
    if e <= 0 {
        return None;
    }
    let u = ueberschuss.betrag.cent;
    // Ganze Prozent, kaufmännisch gerundet; unter null bleibt es bei 0 %.
    let prozent = if u <= 0 { 0 } else { (u * 100 + e / 2) / e };
    Some(Kennzahl {
        schluessel: format!("bericht:jahr:{jahr}:sparquote"),
        titel: format!("Sparquote {jahr}"),
        betrag: BetragAnzeige {
            cent: prozent,
            text: format!("{prozent} %"),
            negativ: false,
        },
        rechenweg: vec![
            RechenZeile {
                text: "Überschuss (Einnahmen − Ausgaben)".into(),
                betrag: ueberschuss.betrag.clone(),
            },
            RechenZeile {
                text: "geteilt durch die Einnahmen, in ganzen Prozent".into(),
                betrag: einnahmen.betrag.clone(),
            },
        ],
        untertitel: Some(if u <= 0 {
            "nichts übrig: Die Ausgaben waren höher als die Einnahmen".into()
        } else {
            "vom Eingenommenen blieb so viel übrig".into()
        }),
    })
}

fn betrag_text(cent: i64) -> String {
    Cent::new(cent.abs()).anzeigen()
}

/// Verträge, deren Preis im Zeitraum gestiegen ist: Hinweise des Wächters und neue Konditionen
/// mit höherer Rate.
pub(crate) fn teurer(h: &Haushalt, von: Tag, bis: Tag) -> Ergebnis<Vec<Zeile>> {
    let alle = vertraege::alle(h)?;
    let mut zeilen = Vec::new();
    let mut schon: Vec<i64> = Vec::new();
    let mut hinweise = waechter::alle_hinweise(h)?;
    hinweise.sort_by_key(|w| (w.datum, w.id));
    for w in hinweise {
        let (Some(alt), Some(neu)) = (w.alt, w.neu) else {
            continue;
        };
        if w.art != waechter::HinweisArt::Preis || w.datum < von || w.datum > bis || neu <= alt {
            continue;
        }
        let name = w
            .vertrag_id
            .and_then(|id| alle.iter().find(|v| v.id == id))
            .map(|v| v.name.clone())
            .unwrap_or_else(|| w.gegenpartei.clone());
        if let Some(id) = w.vertrag_id {
            schon.push(id);
        }
        zeilen.push(Zeile {
            titel: name,
            text: format!(
                "{} → {} seit {} · {}",
                alt.anzeigen(),
                neu.anzeigen(),
                datum::anzeigen(w.datum),
                waechter::mehrkosten_text(neu - alt, w.abstand_monate.unwrap_or(0))
            ),
            betrag: Some(format!("+{}", (neu - alt).anzeigen())),
        });
    }
    for v in alle.iter().filter(|v| !schon.contains(&v.id)) {
        for paar in v.konditionen.windows(2) {
            let (alt, neu) = (&paar[0], &paar[1]);
            if neu.gueltig_ab >= von && neu.gueltig_ab <= bis && neu.rate > alt.rate {
                zeilen.push(Zeile {
                    titel: v.name.clone(),
                    text: format!(
                        "{} → {} seit {}",
                        alt.rate.anzeigen(),
                        neu.rate.anzeigen(),
                        datum::anzeigen(neu.gueltig_ab)
                    ),
                    betrag: Some(format!("+{}", (neu.rate - alt.rate).anzeigen())),
                });
            }
        }
    }
    Ok(zeilen)
}

fn vertraege_neu_beendet(h: &Haushalt, von: Tag, bis: Tag) -> Ergebnis<(Vec<Zeile>, Vec<Zeile>)> {
    let mut neu = Vec::new();
    let mut beendet = Vec::new();
    for v in vertraege::alle(h)? {
        let anbieter = if v.anbieter.trim().is_empty() {
            String::new()
        } else {
            format!("{} · ", v.anbieter.trim())
        };
        if v.erste_faelligkeit >= von && v.erste_faelligkeit <= bis {
            neu.push(Zeile {
                titel: v.name.clone(),
                text: format!(
                    "{anbieter}erste Zahlung am {}",
                    datum::anzeigen(v.erste_faelligkeit)
                ),
                betrag: Some(v.kondition_am(v.erste_faelligkeit).rate.anzeigen()),
            });
        }
        let ende = v.beendet_zum.or(if v.status != vertraege::Status::Laeuft {
            v.letzte_faelligkeit
        } else {
            None
        });
        if let Some(e) = ende.filter(|e| *e >= von && *e <= bis) {
            beendet.push(Zeile {
                titel: v.name.clone(),
                text: format!(
                    "{anbieter}{} zum {}",
                    if v.status == vertraege::Status::Abgezahlt {
                        "abgezahlt"
                    } else {
                        "beendet"
                    },
                    datum::anzeigen(e)
                ),
                betrag: None,
            });
        }
    }
    Ok((neu, beendet))
}

/// Erstattungen (Gutschriften zu Käufen) und die größten Einzelausgaben – aus derselben Auswahl
/// wie alle Summen. Wiederkehrende Zahlungen (gleiche Gegenpartei, gleicher Betrag) sind keine
/// Einzelausgaben.
fn aus_buchungen(
    h: &Haushalt,
    jahr: i32,
    von: Tag,
    bis: Tag,
) -> Ergebnis<(Option<Kennzahl>, Vec<Zeile>)> {
    let auswahl = summen::auswaehlen(h, &Filter::zeitraum(von, bis))?;
    let gutschriften: Vec<&summen::Posten> = auswahl
        .posten
        .iter()
        .filter(|p| p.erstattung.is_some() && !p.umbuchung)
        .collect();
    let erstattungen = if gutschriften.is_empty() {
        None
    } else {
        let mut ids: Vec<i64> = gutschriften.iter().map(|p| p.umsatz_id).collect();
        ids.sort_unstable();
        ids.dedup();
        let summe: Cent = gutschriften.iter().map(|p| p.betrag).sum();
        let mut rechenweg = summen::erstattet_zeilen(&gutschriften);
        for z in &mut rechenweg {
            z.text = z
                .text
                .replace("davon erstattet: ", "")
                .replace(" (schon enthalten)", "");
        }
        Some(Kennzahl {
            schluessel: format!("bericht:jahr:{jahr}:erstattungen"),
            titel: format!("Erstattungen {jahr}"),
            betrag: summe.into(),
            rechenweg,
            untertitel: Some(format!(
                "{} – in den Ausgaben schon abgezogen",
                match ids.len() {
                    1 => "1 Gutschrift zu einem Kauf".to_string(),
                    n => format!("{n} Gutschriften zu Käufen"),
                }
            )),
        })
    };
    // Größte Einzelausgaben: je Buchung ihre Ausgaben-Posten (ohne Umbuchungen und Gutschriften).
    let mut je_buchung: Vec<(i64, Cent, Option<i64>)> = Vec::new();
    for p in auswahl
        .posten
        .iter()
        .filter(|p| !p.umbuchung && p.erstattung.is_none() && p.betrag.ist_negativ())
    {
        match je_buchung.iter_mut().find(|x| x.0 == p.umsatz_id) {
            Some(x) => x.1 += p.betrag,
            None => je_buchung.push((p.umsatz_id, p.betrag, p.haupt_id)),
        }
    }
    je_buchung.sort_by_key(|x| (x.1, x.0));
    // Einzelausgabe heißt: einmalig. Zahlt dieselbe Gegenpartei im Zeitraum denselben Betrag noch
    // einmal (Miete, Beitrag, Rate), ist es eine wiederkehrende Zahlung und steht hier nicht.
    let gegen = |id: i64| {
        auswahl
            .umsaetze
            .iter()
            .find(|u| u.id == id)
            .map(|u| u.gegenpartei.trim().to_lowercase())
            .unwrap_or_default()
    };
    let einmalig: Vec<&(i64, Cent, Option<i64>)> = je_buchung
        .iter()
        .filter(|x| {
            !je_buchung
                .iter()
                .any(|y| y.0 != x.0 && y.1 == x.1 && gegen(y.0) == gegen(x.0))
        })
        .collect();
    let einzel = einmalig
        .iter()
        .take(EINZELAUSGABEN)
        .filter_map(|(id, betrag, haupt)| {
            let u = auswahl.umsaetze.iter().find(|u| u.id == *id)?;
            let kategorie = haupt
                .and_then(|k| auswahl.kategorien.iter().find(|x| x.id == k))
                .map(|k| k.name.clone())
                .unwrap_or_else(|| "ohne Kategorie".into());
            let zweck = u.zweck.trim();
            Some(Zeile {
                titel: if u.gegenpartei.trim().is_empty() {
                    "ohne Gegenpartei".into()
                } else {
                    u.gegenpartei.trim().to_string()
                },
                text: format!(
                    "{} · {kategorie}{}",
                    datum::anzeigen(u.datum),
                    if zweck.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", zweck.chars().take(60).collect::<String>())
                    }
                ),
                betrag: Some(betrag.anzeigen()),
            })
        })
        .collect();
    Ok((erstattungen, einzel))
}

fn bereiche(e: &AuswertungErgebnis) -> Vec<Bereich> {
    let Some(reihe) = e.reihen.iter().find(|r| r.art != "vorjahr") else {
        return Vec::new();
    };
    let vorjahr = e.reihen.iter().find(|r| r.art == "vorjahr");
    let differenzen = e
        .vorjahr
        .as_ref()
        .and_then(|v| v.differenzen.iter().find(|d| d.reihe == reihe.schluessel));
    e.spalten
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let w = reihe.werte.get(i)?.as_ref()?;
            let vj = vorjahr
                .and_then(|r| r.werte.get(i))
                .and_then(|w| w.as_ref())
                .map(|w| w.kennzahl.clone());
            let differenz = differenzen
                .and_then(|d| d.werte.get(i))
                .and_then(|d| d.clone());
            // Ausgaben stehen mit Minus: Eine Differenz unter null heißt „mehr ausgegeben“.
            let (richtung, ton) = match differenz.as_ref().map(|d| d.betrag.cent) {
                Some(c) if c < 0 => (Some("mehr als im Vorjahr"), "achtung"),
                Some(c) if c > 0 => (Some("weniger als im Vorjahr"), "gut"),
                Some(_) => (Some("wie im Vorjahr"), "neutral"),
                None => (None, "neutral"),
            };
            Some(Bereich {
                name: s.text.clone(),
                kennzahl: w.kennzahl.clone(),
                anteil: w.anteil.clone(),
                vorjahr: vj,
                differenz,
                richtung: richtung.map(String::from),
                ton: ton.into(),
            })
        })
        .collect()
}

fn monate(e: &AuswertungErgebnis) -> (Option<MonatWert>, Option<MonatWert>) {
    let Some(reihe) = e.reihen.iter().find(|r| r.art != "vorjahr") else {
        return (None, None);
    };
    let werte: Vec<(&str, &Kennzahl)> = e
        .spalten
        .iter()
        .zip(&reihe.werte)
        .filter_map(|(s, w)| {
            w.as_ref()
                .filter(|w| w.anzahl > 0)
                .map(|w| (s.text.as_str(), &w.kennzahl))
        })
        .collect();
    if werte.len() < 2 {
        return (None, None);
    }
    let wert = |titel: &str, (monat, k): &(&str, &Kennzahl)| MonatWert {
        titel: titel.into(),
        monat: monat.to_string(),
        kennzahl: (*k).clone(),
    };
    // Bei Gleichstand der frühere Monat.
    let bester = werte.iter().rev().max_by_key(|(_, k)| k.betrag.cent);
    let schwach = werte.iter().rev().min_by_key(|(_, k)| k.betrag.cent);
    (
        bester.map(|w| wert("Höchster Überschuss", w)),
        schwach.map(|w| wert("Niedrigster Überschuss", w)),
    )
}

fn zahlenliste(r: &Jahresrueckblick) -> Vec<String> {
    let mut z = vec![format!("Bericht: {}", r.titel)];
    for k in &r.kennzahlen {
        let name = k.titel.split(" vom ").next().unwrap_or(&k.titel);
        z.push(format!("{name}: {}", k.betrag.text));
    }
    for (nr, b) in r
        .bereiche
        .iter()
        .filter(|b| !b.name.starts_with("Übrige") && b.name != "ohne Kategorie")
        .take(3)
        .enumerate()
    {
        let mut zeile = format!(
            "Bereich {} der Ausgaben: {} mit {}",
            ["eins", "zwei", "drei"][nr],
            b.name,
            betrag_text(b.kennzahl.betrag.cent)
        );
        if let Some(a) = &b.anteil {
            zeile.push_str(&format!(" ({a} der Ausgaben)"));
        }
        if let (Some(d), Some(richtung)) = (&b.differenz, &b.richtung)
            && d.betrag.cent != 0
        {
            zeile.push_str(&format!(", {} {richtung}", betrag_text(d.betrag.cent)));
        }
        z.push(zeile);
    }
    for m in [&r.bester_monat, &r.schwaechster_monat]
        .into_iter()
        .flatten()
    {
        z.push(format!(
            "{}: {} mit {}",
            m.titel, m.monat, m.kennzahl.betrag.text
        ));
    }
    for t in &r.teurer {
        z.push(format!("Teurer geworden: {} ({})", t.titel, t.text));
    }
    for v in &r.vertraege_neu {
        z.push(format!("Neuer Vertrag: {}", v.titel));
    }
    for v in &r.vertraege_beendet {
        z.push(format!("Beendeter Vertrag: {}", v.titel));
    }
    if let Some(e) = &r.erstattungen {
        z.push(format!("Erstattungen zu Käufen: {}", e.betrag.text));
    }
    if let Some(e) = r.einzelausgaben.first() {
        z.push(format!(
            "Größte Einzelausgabe: {} mit {}",
            e.titel,
            e.betrag
                .as_deref()
                .unwrap_or_default()
                .trim_start_matches('−')
        ));
    }
    if r.laeuft.is_some() {
        z.push("Stand: Das Jahr läuft noch.".into());
    }
    if r.vorlaeufig.is_some() {
        z.push("Stand: vorläufig, es fehlen Kontoauszüge.".into());
    }
    z
}

fn aufzaehlung(namen: &[String]) -> String {
    match namen {
        [] => String::new(),
        [a] => a.clone(),
        [anfang @ .., letzter] => format!("{} und {letzter}", anfang.join(", ")),
    }
}

fn baustein(r: &Jahresrueckblick) -> String {
    let wert = |nr: usize| r.kennzahlen.get(nr).map(|k| k.betrag.clone());
    let (Some(e), Some(a), Some(u)) = (wert(0), wert(1), wert(2)) else {
        return r.leer.clone().unwrap_or_default();
    };
    let mut saetze = vec![format!(
        "{} standen Einnahmen von {} Ausgaben von {} gegenüber.",
        r.jahr,
        e.text,
        betrag_text(a.cent)
    )];
    saetze.push(if u.cent >= 0 {
        match r.kennzahlen.get(3) {
            Some(s) => format!(
                "Übrig blieben {} – eine Sparquote von {}.",
                u.text, s.betrag.text
            ),
            None => format!("Übrig blieben {}.", u.text),
        }
    } else {
        format!(
            "Es wurden {} mehr ausgegeben als eingenommen.",
            betrag_text(u.cent)
        )
    });
    let gross: Vec<String> = r
        .bereiche
        .iter()
        .filter(|b| !b.name.starts_with("Übrige") && b.name != "ohne Kategorie")
        .take(3)
        .map(|b| format!("{} ({})", b.name, betrag_text(b.kennzahl.betrag.cent)))
        .collect();
    if !gross.is_empty() {
        saetze.push(format!("Am meisten ging für {} weg.", aufzaehlung(&gross)));
    }
    if let (Some(b), Some(s)) = (&r.bester_monat, &r.schwaechster_monat) {
        saetze.push(format!(
            "Der beste Monat war {} mit {}, der schwächste {} mit {}.",
            b.monat, b.kennzahl.betrag.text, s.monat, s.kennzahl.betrag.text
        ));
    }
    if !r.teurer.is_empty() {
        let namen: Vec<String> = r.teurer.iter().map(|t| t.titel.clone()).collect();
        saetze.push(format!("Teurer geworden: {}.", aufzaehlung(&namen)));
    }
    if r.laeuft.is_some() {
        saetze.push("Das Jahr läuft noch; die Zahlen ändern sich bis zum Jahresende.".into());
    } else if r.vorlaeufig.is_some() {
        saetze.push("Die Zahlen sind vorläufig, weil Kontoauszüge fehlen.".into());
    }
    saetze.join(" ")
}

/// Der Rückblick samt Vorlage für den Begleittext. `jahr` leer = [`standard_jahr`].
pub(crate) fn rechnen(
    h: &Haushalt,
    heute: Tag,
    jahr: Option<i32>,
) -> Ergebnis<(Jahresrueckblick, Vorlage)> {
    let mit_buchungen = jahre_mit_buchungen(h)?;
    let jahr = match jahr {
        Some(j) if (1900..=heute.year()).contains(&j) => j,
        Some(_) => {
            return Err(crate::Fehler::Ungueltig(
                "Für dieses Jahr gibt es keinen Rückblick.".into(),
            ));
        }
        None => standard_jahr(h, heute)?,
    };
    let mut jahre: Vec<i32> = mit_buchungen
        .iter()
        .copied()
        .filter(|j| *j <= heute.year())
        .collect();
    if !jahre.contains(&jahr) {
        jahre.push(jahr);
    }
    jahre.sort_unstable_by(|a, b| b.cmp(a));
    let (von, bis, zeitraum_text) = zeitraum(jahr, heute);
    let laeuft = (bis >= heute).then(|| {
        format!(
            "Das Jahr läuft noch: Enthalten ist alles bis heute ({}).",
            datum::anzeigen(heute)
        )
    });
    let mut r = Jahresrueckblick {
        jahr,
        titel: format!("Jahresrückblick {jahr}"),
        untertitel: format!(
            "{} – {} · Stand {}",
            datum::anzeigen(von),
            datum::anzeigen(bis),
            datum::anzeigen(heute)
        ),
        jahre: jahre
            .iter()
            .map(|j| punkt(j.to_string(), j.to_string()))
            .collect(),
        laeuft,
        vorlaeufig: None,
        hinweise: Vec::new(),
        leer: None,
        kennzahlen: Vec::new(),
        vorjahr_titel: None,
        vorjahr_summen: Vec::new(),
        vorjahr_hinweis: None,
        verlauf: None,
        bester_monat: None,
        schwaechster_monat: None,
        bereiche: Vec::new(),
        teurer: Vec::new(),
        vertraege_neu: Vec::new(),
        vertraege_beendet: Vec::new(),
        erstattungen: None,
        einzelausgaben: Vec::new(),
        text: Begleittext {
            text: String::new(),
            quelle: "baustein".into(),
            hinweis: String::new(),
            ki_bereit: false,
            schreiben_faellig: false,
        },
    };
    let vorlage = |r: &Jahresrueckblick| Vorlage {
        art: TextArt::Jahr,
        zeitraum: jahr.to_string(),
        zahlen: zahlenliste(r),
        baustein: baustein(r),
    };
    if !mit_buchungen.contains(&jahr) {
        r.leer = Some(format!("Für {jahr} gibt es keine Buchungen."));
        r.laeuft = None;
        let v = vorlage(&r);
        r.text = text::anzeigen(h, &v)?;
        r.text.schreiben_faellig = false;
        return Ok((r, v));
    }
    // Vorjahr nur vergleichen, wenn es vollständig da ist (Daten ab dem 1. Januar des Vorjahrs).
    let beginn = daten_ab(h)?;
    let vj_von = tag(jahr - 1, Month::January, 1);
    let vergleichen = beginn.is_some_and(|b| b <= vj_von);
    if !vergleichen {
        r.vorjahr_hinweis = Some(match beginn {
            Some(b) if mit_buchungen.contains(&(jahr - 1)) => format!(
                "Kein Vergleich mit {}: Die Daten beginnen erst am {} – das Vorjahr wäre unvollständig.",
                jahr - 1,
                datum::anzeigen(b)
            ),
            _ => format!(
                "Kein Vergleich mit {}: Aus dem Vorjahr gibt es keine Daten.",
                jahr - 1
            ),
        });
    }
    let summen_e = auswertung::rechnen(
        h,
        heute,
        &abfrage(
            Was::EinnahmenAusgaben,
            Gruppe::Monat,
            &zeitraum_text,
            vergleichen,
        ),
    )?;
    let verlauf = auswertung::rechnen(
        h,
        heute,
        &abfrage(Was::Ueberschuss, Gruppe::Monat, &zeitraum_text, false),
    )?;
    let kategorien = auswertung::rechnen(
        h,
        heute,
        &abfrage(
            Was::Ausgaben,
            Gruppe::Kategorie,
            &zeitraum_text,
            vergleichen,
        ),
    )?;
    r.kennzahlen = summen_e.weitere.clone();
    if let (Some(e), Some(u)) = (r.kennzahlen.first(), r.kennzahlen.get(2))
        && let Some(s) = sparquote(jahr, e, u)
    {
        r.kennzahlen.push(s);
    }
    if let Some(v) = &summen_e.vorjahr {
        r.vorjahr_titel = Some(v.titel.clone());
        r.vorjahr_summen = v.summen.clone();
    }
    for hinweis in &summen_e.hinweise {
        if hinweis.ton == "achtung" {
            r.vorlaeufig = Some(hinweis.text.clone());
        } else if !hinweis.text.starts_with("Der Zeitraum läuft noch") {
            r.hinweise.push(hinweis.text.clone());
        }
    }
    let (bester, schwach) = monate(&verlauf);
    r.bester_monat = bester;
    r.schwaechster_monat = schwach;
    r.verlauf = Some(verlauf);
    r.bereiche = bereiche(&kategorien);
    r.teurer = teurer(h, von, bis)?;
    let (neu, beendet) = vertraege_neu_beendet(h, von, bis)?;
    r.vertraege_neu = neu;
    r.vertraege_beendet = beendet;
    let (erstattungen, einzel) = aus_buchungen(h, jahr, von, bis)?;
    r.erstattungen = erstattungen;
    r.einzelausgaben = einzel;
    let v = vorlage(&r);
    r.text = text::anzeigen(h, &v)?;
    Ok((r, v))
}

/// Der Jahresrückblick. `jahr` leer = [`standard_jahr`]. Schreibt nichts.
pub fn rueckblick(h: &Haushalt, heute: Tag, jahr: Option<i32>) -> Ergebnis<Jahresrueckblick> {
    Ok(rechnen(h, heute, jahr)?.0)
}

/// Die Zeilen der CSV-Datei: alle Zahlen des Rückblicks als Tabelle.
pub fn csv_zeilen(r: &Jahresrueckblick) -> Vec<Vec<String>> {
    let z = |teile: &[&str]| teile.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    let mut zeilen = vec![z(&[&r.titel]), z(&[&r.untertitel])];
    for satz in r.vorlaeufig.iter().chain(&r.laeuft).chain(&r.hinweise) {
        zeilen.push(z(&[satz]));
    }
    if let Some(leer) = &r.leer {
        zeilen.push(z(&[leer]));
        return zeilen;
    }
    zeilen.push(Vec::new());
    zeilen.push(z(&["Kennzahl", "Wert"]));
    for k in r.kennzahlen.iter().chain(&r.vorjahr_summen) {
        zeilen.push(z(&[&k.titel, &k.betrag.text]));
    }
    if let Some(e) = &r.erstattungen {
        zeilen.push(z(&[&e.titel, &e.betrag.text]));
    }
    if let Some(v) = &r.verlauf {
        zeilen.push(Vec::new());
        zeilen.push(z(&["Monat", "Überschuss"]));
        if let Some(reihe) = v.reihen.first() {
            for (s, w) in v.spalten.iter().zip(&reihe.werte) {
                if let Some(w) = w {
                    zeilen.push(z(&[&s.text, &w.kennzahl.betrag.text]));
                }
            }
        }
    }
    zeilen.push(Vec::new());
    zeilen.push(z(&[
        "Bereich",
        "Ausgaben",
        "Anteil",
        "Vorjahr",
        "Differenz",
    ]));
    for b in &r.bereiche {
        zeilen.push(z(&[
            &b.name,
            &b.kennzahl.betrag.text,
            b.anteil.as_deref().unwrap_or_default(),
            b.vorjahr.as_ref().map_or("", |k| &k.betrag.text),
            b.differenz.as_ref().map_or("", |k| &k.betrag.text),
        ]));
    }
    if let Some(satz) = &r.vorjahr_hinweis {
        zeilen.push(z(&[satz]));
    }
    for (titel, liste) in [
        ("Verträge, die teurer geworden sind", &r.teurer),
        ("Neue Verträge", &r.vertraege_neu),
        ("Beendete Verträge", &r.vertraege_beendet),
        ("Größte Einzelausgaben", &r.einzelausgaben),
    ] {
        if liste.is_empty() {
            continue;
        }
        zeilen.push(Vec::new());
        zeilen.push(z(&[titel, "Einzelheiten", "Betrag"]));
        for e in liste {
            zeilen.push(z(&[
                &e.titel,
                &e.text,
                e.betrag.as_deref().unwrap_or_default(),
            ]));
        }
    }
    zeilen.push(Vec::new());
    zeilen.push(z(&["Begleittext", &r.text.text]));
    zeilen
}
