//! Fertige Daten für die Oberfläche. Alle Texte sind schon deutsch formatiert,
//! alle Zahlen kommen aus `rechnen`. Die Oberfläche zeigt nur an.

use crate::buchungen::Zugang;
use crate::datei::Haushalt;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::fehler::Ergebnis;
use crate::geld::BetragAnzeige;
use crate::rechnen::{self, Kennzahl};
use crate::sicherung;
use serde::Serialize;
use time::Weekday;

/// Ab so vielen Tagen ohne Kontoauszug gilt ein Konto als „vorläufig“.
const VORLAEUFIG_AB_TAGEN: i64 = 20;

#[derive(Clone, Debug, Serialize)]
pub struct KontoZeile {
    pub id: i64,
    pub name: String,
    pub bank: String,
    pub art: String,
    pub zugang: String,
    pub stand: BetragAnzeige,
    /// Name der Kennzahl, aus der `stand` kommt.
    pub stand_schluessel: String,
    pub rechenweg: Vec<rechnen::RechenZeile>,
    pub aktualitaet: String,
    /// „gut“, „achtung“ oder „neutral“ – bestimmt nur die Farbe.
    pub zustand: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct StartAnsicht {
    pub haushalt: String,
    pub datum: String,
    pub datenstand: String,
    pub kennzahlen: Vec<Kennzahl>,
    pub konten: Vec<KontoZeile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct KontenAnsicht {
    pub konten: Vec<KontoZeile>,
    pub summe: Kennzahl,
}

#[derive(Clone, Debug, Serialize)]
pub struct SicherungsAnsicht {
    pub speicherort: String,
    pub ordner: String,
    pub dateigroesse: String,
    pub nur_lesen: bool,
    pub ziel: String,
    pub automatisch: String,
    pub letzte: Option<String>,
    pub letzte_pruefung: Option<String>,
    pub aufbewahrung: String,
    pub einstellungen: Vec<einstellungen::EinstellungAnzeige>,
}

pub fn wochentag(tag: Tag) -> &'static str {
    match tag.weekday() {
        Weekday::Monday => "Montag",
        Weekday::Tuesday => "Dienstag",
        Weekday::Wednesday => "Mittwoch",
        Weekday::Thursday => "Donnerstag",
        Weekday::Friday => "Freitag",
        Weekday::Saturday => "Samstag",
        Weekday::Sunday => "Sonntag",
    }
}

pub fn konten(h: &Haushalt, heute: Tag) -> Ergebnis<KontenAnsicht> {
    let mut stmt = h.conn.prepare(
        "SELECT k.id, k.name, k.bank, k.art, k.zugang,
                (SELECT MAX(bis) FROM nachweis n WHERE n.konto_id = k.id), k.waehrung
         FROM konto k WHERE k.aktiv = 1 ORDER BY k.sortierung, k.id",
    )?;
    type Roh = (i64, String, String, String, String, Option<String>, String);
    let roh: Vec<Roh> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut konten = Vec::new();
    for (id, name, bank, art, zugang, nachweis, waehrung) in roh {
        // S5: Konten in Fremdwährung zeigen ihre Währung statt „€“ (Kern formatiert).
        let k = in_waehrung(rechnen::kontostand(h, id, heute)?, &waehrung);
        let nachweis = nachweis.as_deref().and_then(datum::lesen);
        let (aktualitaet, zustand) = match (zugang.as_str(), nachweis) {
            ("von_hand", _) => ("von Hand geführt".to_string(), "neutral"),
            (_, Some(n)) if (heute - n).whole_days() > VORLAEUFIG_AB_TAGEN => (
                format!("vorläufig · Nachweis bis {}", datum::anzeigen_kurz(n)),
                "achtung",
            ),
            (_, Some(n)) => (format!("Nachweis bis {}", datum::anzeigen_kurz(n)), "gut"),
            (_, None) => ("Nachweis fehlt".to_string(), "achtung"),
        };
        konten.push(KontoZeile {
            id,
            name,
            bank,
            art: art_anzeige(&art).into(),
            zugang: Zugang::anzeige(&zugang).into(),
            stand: k.betrag,
            stand_schluessel: k.schluessel,
            rechenweg: k.rechenweg,
            aktualitaet,
            zustand: zustand.into(),
        });
    }
    Ok(KontenAnsicht {
        konten,
        summe: auf_allen_konten_in_euro(h, heute)?,
    })
}

// ── S5: Fremdwährung ────────────────────────────────────────────────────────

/// Schreibt Stand und Rechenweg eines Kontostands in der Währung des Kontos („12,00 USD“).
/// Die Zahlen selbst kommen unverändert aus `rechnen::kontostand`.
fn in_waehrung(mut k: Kennzahl, waehrung: &str) -> Kennzahl {
    if waehrung == "EUR" {
        return k;
    }
    let neu =
        |b: &BetragAnzeige| crate::abschluss::stand::betrag(crate::Cent::new(b.cent), waehrung);
    k.betrag = neu(&k.betrag);
    for z in &mut k.rechenweg {
        z.betrag = neu(&z.betrag);
    }
    k
}

/// „Auf allen Konten“ ehrlich über Währungen hinweg: Es gibt keinen hinterlegten Kurs, darum
/// werden Konten in Fremdwährung **nicht** addiert. Sie stehen mit ihrer Währung im Rechenweg
/// („nicht enthalten“), und der Untertitel sagt es. Ohne Fremdwährung genau
/// `rechnen::auf_allen_konten` – dieselbe Rechenstelle, derselbe Schlüssel.
pub fn auf_allen_konten_in_euro(h: &Haushalt, heute: Tag) -> Ergebnis<Kennzahl> {
    let mut stmt = h.conn.prepare(
        "SELECT id, waehrung FROM konto WHERE aktiv = 1 AND waehrung <> 'EUR' ORDER BY sortierung, id",
    )?;
    let fremd: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut summe = rechnen::auf_allen_konten(h, heute)?;
    if fremd.is_empty() {
        return Ok(summe);
    }
    let mut cent = summe.betrag.cent;
    let mut rechenweg = Vec::new();
    for zeile in summe.rechenweg {
        rechenweg.push(zeile);
    }
    // Die Zeilen von `auf_allen_konten` stehen in derselben Reihenfolge wie die aktiven Konten.
    let mut stmt = h
        .conn
        .prepare("SELECT id, waehrung FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    let alle: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (zeile, (_, waehrung)) in rechenweg.iter_mut().zip(&alle) {
        if waehrung != "EUR" {
            cent -= zeile.betrag.cent;
            zeile.text = format!(
                "{} – nicht enthalten (in {waehrung}, kein Kurs hinterlegt)",
                zeile.text
            );
            zeile.betrag =
                crate::abschluss::stand::betrag(crate::Cent::new(zeile.betrag.cent), waehrung);
        }
    }
    let waehrungen: Vec<&str> = {
        let mut w: Vec<&str> = fremd.iter().map(|(_, w)| w.as_str()).collect();
        w.sort_unstable();
        w.dedup();
        w
    };
    summe.betrag = crate::Cent::new(cent).into();
    summe.rechenweg = rechenweg;
    summe.untertitel = Some(match fremd.len() {
        1 => format!(
            "ohne 1 Konto in {} (nicht umgerechnet)",
            waehrungen.join(", ")
        ),
        n => format!(
            "ohne {n} Konten in {} (nicht umgerechnet)",
            waehrungen.join(", ")
        ),
    });
    Ok(summe)
}

pub fn start(h: &Haushalt, heute: Tag) -> Ergebnis<StartAnsicht> {
    let k = konten(h, heute)?;
    let vorlaeufig = k.konten.iter().filter(|z| z.zustand == "achtung").count();
    let datenstand = match vorlaeufig {
        _ if k.konten.is_empty() => "Noch keine Konten".to_string(),
        0 => "Alle Konten nachgewiesen".to_string(),
        1 => "1 Konto vorläufig".to_string(),
        n => format!("{n} Konten vorläufig"),
    };
    let mut kennzahlen = vec![k.summe];
    // AP5: „Frei bis zum nächsten Eingang“ – nur wenn es einen Plan gibt.
    kennzahlen.extend(crate::prognose::start_kennzahl(h, heute)?);
    Ok(StartAnsicht {
        haushalt: h.name()?,
        datum: format!("{}, {}", wochentag(heute), datum::anzeigen(heute)),
        datenstand,
        kennzahlen,
        konten: k.konten,
    })
}

pub fn sicherung(h: &Haushalt) -> Ergebnis<SicherungsAnsicht> {
    let pfad = h.speicherort();
    let groesse = std::fs::metadata(pfad).map(|m| m.len()).unwrap_or(0);
    let ziel = einstellungen::lesen(h, "sicherung.ziel")?;
    Ok(SicherungsAnsicht {
        speicherort: pfad.display().to_string(),
        ordner: pfad
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        dateigroesse: groesse_anzeigen(groesse),
        nur_lesen: h.ist_nur_lesend(),
        ziel: if ziel.is_empty() {
            "noch kein Ziel gewählt".into()
        } else {
            ziel
        },
        automatisch: match einstellungen::lesen(h, "sicherung.automatisch")?.as_str() {
            "aus" => "aus".into(),
            _ => "täglich, beim ersten Öffnen nach 03:00".into(),
        },
        letzte: sicherung::letzte_anzeige(h)?,
        letzte_pruefung: sicherung::letzte_pruefung_anzeige(h)?,
        aufbewahrung: "7 tägliche, 4 wöchentliche, 12 monatliche".into(),
        einstellungen: einstellungen::uebersicht(h)?,
    })
}

fn art_anzeige(art: &str) -> &'static str {
    match art {
        "giro" => "Girokonto",
        "tagesgeld" => "Tagesgeld",
        "kreditkarte" => "Kreditkarte",
        "bargeld" => "Bargeld",
        "kredit" => "Kredit",
        _ => "Betriebskonto",
    }
}

pub fn groesse_anzeigen(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB * KB {
        format!("{} KB", ((b / KB).ceil() as u64).max(1))
    } else if b < KB * KB * KB {
        format!("{:.1} MB", b / KB / KB).replace('.', ",")
    } else {
        format!("{:.1} GB", b / KB / KB / KB).replace('.', ",")
    }
}
