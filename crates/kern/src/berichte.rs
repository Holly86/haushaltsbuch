//! Schritt 10 · R: Berichte – Jahresrückblick ([`jahr`]) und Monatsbericht ([`monat`]) unter
//! Überblick › Auswertungen, dazu die Start-Kacheln „Monatsbericht“ und „Budgets im Blick“
//! ([`start`]).
//!
//! Grundsätze:
//! - Jede Zahl kommt aus den bestehenden Rechenstellen (Auswertungen, Summen je Kategorie,
//!   Monatsblatt, Budget-Hochrechnung) und trägt deren Kennzahl-Namen und Rechenweg.
//! - Die KI schreibt höchstens den Begleittext aus der fertigen Zahlenliste ([`text`]); ohne KI
//!   steht ein fester Textbaustein. Gerechnet wird nie von der KI.
//! - Fehlen Kontoauszüge, steht „vorläufig“ sichtbar über den Zahlen.

pub mod jahr;
pub mod monat;
pub mod text;

use crate::auswertung::export::{self, Datei};
use crate::datum::Tag;
use crate::geld::BetragAnzeige;
use crate::kategorien::liste::Auswahlpunkt;
use crate::plan::hochrechnung::{self, Hochrechnung};
use crate::plan::kalender::Monat;
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Fehler, Haushalt};
use serde::Serialize;

pub use jahr::{Jahresrueckblick, rueckblick};
pub use monat::{Monatsbericht, bericht as monatsbericht};
pub use text::Begleittext;

/// Eine Zeile einer Liste im Bericht (Vertrag, Zahlung, Einzelausgabe): fertige Texte.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Zeile {
    pub titel: String,
    pub text: String,
    pub betrag: Option<String>,
}

pub(crate) fn punkt(wert: impl Into<String>, text: impl Into<String>) -> Auswahlpunkt {
    Auswahlpunkt {
        wert: wert.into(),
        text: text.into(),
    }
}

/// Aufgaben dieses Moduls für „Zu erledigen“ (Monatsbericht lesen).
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    monat::aufgaben_aktualisieren(h, heute)
}

/// Einträge für die Liste „Fertige Ansichten“ unter Überblick › Auswertungen:
/// (Kennung, Titel, Beschreibung, Art des Berichts).
pub fn ansichten(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<(String, String, String, String)>> {
    let mut liste = vec![(
        "jahresrueckblick".to_string(),
        format!("Jahresrückblick {}", jahr::standard_jahr(h, heute)?),
        "Einnahmen, Ausgaben, Überschuss und Sparquote eines Jahres, die größten Bereiche und was sich bei den Verträgen getan hat.".to_string(),
        "jahr".to_string(),
    )];
    if let Some(m) = monat::faelliger_monat(h, heute)? {
        liste.push((
            "monatsbericht".to_string(),
            format!("Monatsbericht {}", m.titel()),
            "Plan und Ist, Überschuss und Auffälliges im letzten Monat.".to_string(),
            "monat".to_string(),
        ));
    }
    Ok(liste)
}

fn vorlage(h: &Haushalt, heute: Tag, art: &str, zeitraum: &str) -> Ergebnis<text::Vorlage> {
    let unbekannt = || Fehler::Ungueltig("Diesen Bericht gibt es nicht.".into());
    match text::Art::lesen(art).ok_or_else(unbekannt)? {
        text::Art::Jahr => {
            let j = zeitraum.trim().parse::<i32>().map_err(|_| unbekannt())?;
            Ok(jahr::rechnen(h, heute, Some(j))?.1)
        }
        text::Art::Monat => {
            let m = Monat::lesen(zeitraum.trim()).ok_or_else(unbekannt)?;
            Ok(monat::rechnen(h, heute, Some(m))?.1)
        }
    }
}

/// Lässt den Begleittext eines Berichts von der KI schreiben (oder nimmt den festen Textbaustein)
/// und speichert ihn. Für den Vorabruf gebaut: darf mehrmals laufen. `neu` = „Neu schreiben“.
pub fn text_schreiben(
    h: &Haushalt,
    heute: Tag,
    art: &str,
    zeitraum: &str,
    neu: bool,
) -> Ergebnis<Begleittext> {
    h.schreibbar()?;
    let v = vorlage(h, heute, art, zeitraum)?;
    text::schreiben(h, heute, &v, neu)
}

/// Der Bericht als CSV-Datei (alle Zahlen als Tabelle, dazu der Begleittext).
pub fn csv(h: &Haushalt, heute: Tag, art: &str, zeitraum: &str) -> Ergebnis<Datei> {
    let unbekannt = || Fehler::Ungueltig("Diesen Bericht gibt es nicht.".into());
    let (titel, zeilen) = match text::Art::lesen(art).ok_or_else(unbekannt)? {
        text::Art::Jahr => {
            let j = zeitraum.trim().parse::<i32>().map_err(|_| unbekannt())?;
            let r = rueckblick(h, heute, Some(j))?;
            (r.titel.clone(), jahr::csv_zeilen(&r))
        }
        text::Art::Monat => {
            let m = Monat::lesen(zeitraum.trim()).ok_or_else(unbekannt)?;
            let b = monatsbericht(h, heute, Some(m))?;
            (b.titel.clone(), monat::csv_zeilen(&b))
        }
    };
    Ok(Datei {
        dateiname: export::dateiname(&titel, "csv"),
        inhalt: export::als_text(&zeilen)?,
    })
}

// ── Start-Kacheln ───────────────────────────────────────────────────────────

/// Kennungen der beiden Kacheln in der Anordnung der Startseite.
pub const KACHEL_MONATSBERICHT: &str = "monatsbericht";
pub const KACHEL_BUDGETS: &str = "budgets_im_blick";

/// Kachel „Monatsbericht“: der Bericht über den Vormonat in Kürze.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct MonatsberichtKachel {
    /// „2026-11“
    pub monat: String,
    /// Monat als Zahl für den Sprung (202611).
    pub sprung_id: i64,
    /// „Monatsbericht November 2026“
    pub titel: String,
    pub ungelesen: bool,
    pub vorlaeufig: bool,
    /// Überschuss des Monats (Name in `StartAnsicht.kennzahlen`).
    pub ueberschuss: Option<String>,
    /// Bis zu drei kurze Sätze zu Auffälligem.
    pub punkte: Vec<String>,
}

/// Ein Budget des laufenden Monats.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BudgetZeile {
    pub posten_id: i64,
    pub name: String,
    pub plan: BetragAnzeige,
    /// Bisher verbraucht (0,00 €, solange nichts gebucht ist).
    pub ist: BetragAnzeige,
    /// Anfang der Kennzahl-Namen der Zeile, wie im Monatsblatt („:plan“, „:ist“).
    pub schluessel: String,
    /// „66 % verbraucht“, „40,00 € über dem Budget“
    pub stand: String,
    /// „achtung“ oder „neutral“.
    pub zustand: String,
    pub hochrechnung: Option<Hochrechnung>,
    /// Schritt 10 · B2a: Balken (verbraucht, hochgerechnet, Budget) – fertig aus dem Monatsblatt.
    pub balken: Option<crate::plan::budget::Balken>,
}

/// Kachel „Budgets im Blick“.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BudgetsKachel {
    /// „2026-12“ – für den Sprung ins Monatsblatt.
    pub monat: String,
    /// „Dezember 2026 · Hochrechnung bis Monatsende“
    pub untertitel: String,
    pub zeilen: Vec<BudgetZeile>,
    /// Wie viele Budgets voraussichtlich deutlich überschritten werden.
    pub ueber: usize,
}

/// Was der Start für die beiden Kacheln braucht.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct StartBerichte {
    pub monatsbericht: Option<MonatsberichtKachel>,
    pub budgets: Option<BudgetsKachel>,
}

fn monatsbericht_kachel(
    h: &Haushalt,
    heute: Tag,
    kennzahlen: &mut Vec<Kennzahl>,
) -> Ergebnis<Option<MonatsberichtKachel>> {
    let Some(m) = monat::faelliger_monat(h, heute)? else {
        return Ok(None);
    };
    let b = monatsbericht(h, heute, Some(m))?;
    let mut punkte: Vec<String> = Vec::new();
    if let Some(a) = b.abweichungen.first() {
        punkte.push(format!("{}: {}", a.name, a.stand));
    }
    match b.neue_zahlungen.len() {
        0 => {}
        1 => punkte.push(format!(
            "Neue wiederkehrende Zahlung: {}",
            b.neue_zahlungen[0].titel
        )),
        n => punkte.push(format!("{n} neue wiederkehrende Zahlungen")),
    }
    match b.teurer.len() {
        0 => {}
        1 => punkte.push(format!("Teurer geworden: {}", b.teurer[0].titel)),
        n => punkte.push(format!("{n} Verträge sind teurer geworden")),
    }
    if punkte.is_empty() && b.ohne_plan.is_none() {
        punkte.push("Nichts Auffälliges – die Planposten liefen wie geplant.".into());
    }
    let ueberschuss = b.kennzahlen.first().cloned();
    let schluessel = ueberschuss.as_ref().map(|k| k.schluessel.clone());
    if let Some(k) = ueberschuss
        && !kennzahlen.iter().any(|x| x.schluessel == k.schluessel)
    {
        kennzahlen.push(k);
    }
    Ok(Some(MonatsberichtKachel {
        monat: m.text(),
        sprung_id: monat::als_zahl(m),
        titel: b.titel,
        ungelesen: b.ungelesen,
        vorlaeufig: b.vorlaeufig.is_some(),
        ueberschuss: schluessel,
        punkte,
    }))
}

fn budgets_kachel(
    h: &Haushalt,
    heute: Tag,
    kennzahlen: &mut Vec<Kennzahl>,
) -> Ergebnis<Option<BudgetsKachel>> {
    if !crate::plan::hat_plan(h)? {
        return Ok(None);
    }
    let m = Monat::von(heute);
    let blatt = crate::plan::blatt::monatsblatt(h, m, heute)?;
    let Some(gruppe) = blatt.gruppen.iter().find(|g| g.kennung == "budget") else {
        return Ok(None);
    };
    let zeilen: Vec<BudgetZeile> = gruppe
        .zeilen
        .iter()
        .map(|z| BudgetZeile {
            posten_id: z.posten_id,
            name: z.name.clone(),
            plan: z.plan.clone(),
            ist: z
                .ist
                .clone()
                .unwrap_or_else(|| crate::geld::Cent::NULL.into()),
            schluessel: z.schluessel.clone(),
            stand: z.stand.clone(),
            zustand: z.zustand.clone(),
            hochrechnung: z.hochrechnung.clone(),
            balken: z.balken.clone(),
        })
        .collect();
    for z in &zeilen {
        if let Some(hr) = &z.hochrechnung
            && !kennzahlen
                .iter()
                .any(|x| x.schluessel == hr.kennzahl.schluessel)
        {
            kennzahlen.push(hr.kennzahl.clone());
        }
    }
    let (_, ab_tag) = hochrechnung::regeln(h)?;
    let ueber = zeilen
        .iter()
        .filter(|z| z.hochrechnung.as_ref().is_some_and(|x| x.ueber_schwelle))
        .count();
    Ok(Some(BudgetsKachel {
        monat: m.text(),
        untertitel: if heute.day() < ab_tag {
            format!("{} · Hochrechnung ab dem {ab_tag}.", m.titel())
        } else if heute.day() >= m.tage() {
            format!("{} · Stand am Monatsende", m.titel())
        } else {
            format!("{} · Hochrechnung bis Monatsende", m.titel())
        },
        zeilen,
        ueber,
    }))
}

/// Die Daten beider Kacheln. Ihre Kennzahlen (Überschuss des Vormonats, Hochrechnungen) kommen in
/// `kennzahlen` dazu, damit der Start ihren Rechenweg zeigen kann.
pub fn start(h: &Haushalt, heute: Tag, kennzahlen: &mut Vec<Kennzahl>) -> Ergebnis<StartBerichte> {
    Ok(StartBerichte {
        monatsbericht: monatsbericht_kachel(h, heute, kennzahlen)?,
        budgets: budgets_kachel(h, heute, kennzahlen)?,
    })
}

#[cfg(test)]
mod tests;
