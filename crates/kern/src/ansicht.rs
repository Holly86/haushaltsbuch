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
    /// Kachel „Offene Fristen“ (eine Anzahl, kein Betrag – darum nicht unter `kennzahlen`).
    pub fristen: crate::aufgaben::FristenKachel,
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
                (SELECT MAX(bis) FROM nachweis n WHERE n.konto_id = k.id)
         FROM konto k WHERE k.aktiv = 1 ORDER BY k.sortierung, k.id",
    )?;
    type Roh = (i64, String, String, String, String, Option<String>);
    let roh: Vec<Roh> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut konten = Vec::new();
    for (id, name, bank, art, zugang, nachweis) in roh {
        // Konten in Fremdwährung zeigen ihre Währung statt „€“ (`rechnen::kontostand` formatiert).
        let k = rechnen::kontostand(h, id, heute)?;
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
        // T4: Fremdwährung rechnet `rechnen::auf_allen_konten` selbst (mit Kurs oder „nicht enthalten“).
        summe: rechnen::auf_allen_konten(h, heute)?,
    })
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
    // „Diesen Monat übrig“ – dieselbe Zahl wie im Monatsblatt, nur mit Plan.
    kennzahlen.extend(crate::plan::blatt::start_kennzahl(h, heute)?);
    Ok(StartAnsicht {
        haushalt: h.name()?,
        datum: format!("{}, {}", wochentag(heute), datum::anzeigen(heute)),
        datenstand,
        kennzahlen,
        fristen: crate::aufgaben::fristen_kachel(h, heute)?,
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
