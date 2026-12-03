//! AP2 · Eingang: Dokumente aufnehmen (Original speichern), Art erkennen, Kontoauszüge aus PDF
//! lesen und über `crate::auszug::buchen` buchen. Siehe docs/PLAN-SCHRITT-1.md.
//!
//! Ablauf je Datei ([`aufnehmen`]):
//! 1. Original speichern (SHA-256 über den Inhalt; dieselbe Datei gibt es nur einmal).
//! 2. Art erkennen – ohne KI: Export (→ `crate::import`), Kontoauszug-PDF mit Textebene, sonst Rückfrage.
//! 3. Verarbeiten: Konto suchen, Saldenprobe, buchen. Was nicht von selbst geht, wird zur Rückfrage
//!    (Aufgabe mit Ein-Klick-Antworten). Nach der Antwort läuft derselbe Ablauf weiter.
//! 4. Das Ergebnis steht am Dokument (`status`, `art`, `ergebnis`) – die Ansicht liest nur das.

pub mod kontoauszug;
pub mod pdf;

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::auszug::{self, Auszug, HerkunftArt, Herkunftsangabe, Saldenprobe};
use crate::datei::Quelle;
use crate::datum;
use crate::geld::Cent;
use crate::sperre::{zeit_lesen, zeit_schreiben};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// Größere Dateien werden nicht aufgenommen (sie lägen sonst in jeder Sicherung).
pub const HOECHSTGROESSE: u64 = 50 * 1024 * 1024;

/// Die Arten, die ein Mensch bei der Rückfrage „Was ist das?“ wählen kann: (Kennung, Klartext).
pub const DOKUMENTARTEN: &[(&str, &str)] = &[
    ("kontoauszug", "Kontoauszug"),
    ("kassenbon", "Kassenbon"),
    ("rechnung", "Rechnung"),
    ("garantieschein", "Garantieschein"),
    ("vertrag", "Vertrag oder Versicherung"),
    // Schritt 3: Steuerbelege und Bescheinigungen (S1), Nebenkostenabrechnung (S5).
    ("steuer", "Steuerbeleg oder Bescheinigung"),
    ("nebenkosten", "Nebenkostenabrechnung"),
    // Schritt 5: Foto eines Zählers (U2) – Stand wird gelesen und beim Zähler eingetragen.
    ("zaehler", "Foto eines Zählerstands"),
    ("sonstiges", "Sonstiges"),
];

const ART_DOKUMENTART: &str = "eingang.dokumentart";
const ART_KONTO: &str = "eingang.konto_zuordnen";
const ART_SALDENPROBE: &str = "eingang.saldenprobe";

fn art_klartext(art: &str) -> &'static str {
    match art {
        "export" => "Export",
        "unbekannt" => "Art noch offen",
        _ => DOKUMENTARTEN
            .iter()
            .find(|(k, _)| *k == art)
            .map(|(_, t)| *t)
            .unwrap_or("Sonstiges"),
    }
}

/// Was mit einer aufgenommenen Datei passiert ist – mit fertigem Satz für die Oberfläche.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Verarbeitung {
    pub dokument_id: i64,
    pub dateiname: String,
    /// Diese Datei war schon im Eingang; es wurde nichts noch einmal verarbeitet.
    pub schon_da: bool,
    /// `rueckfrage`, `erledigt` oder `fehler`.
    pub status: String,
    pub art: String,
    pub text: String,
    /// Für die Farbe der Meldung: `gut`, `info` oder `achtung`.
    pub ton: &'static str,
}

/// Ein Auszug innerhalb eines Dokuments (ein Export kann mehrere Konten enthalten).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Teil {
    konto_id: Option<i64>,
    /// Das Konto hat ein Mensch gewählt (nicht über die IBAN gefunden).
    konto_gewaehlt: bool,
    /// Antwort „trotzdem buchen“, obwohl die Saldenprobe nicht aufgeht.
    trotzdem: bool,
    /// Antwort „nicht buchen“.
    verworfen: bool,
    /// Worauf dieser Teil wartet: `konto` oder `saldenprobe`.
    offen: Option<String>,
    herkunft_id: Option<i64>,
    neu: usize,
    schon_vorhanden: usize,
    text: String,
}

/// Stand der Verarbeitung; liegt als JSON in `dokument.ergebnis`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stand {
    /// Fertiger Satz für die Oberfläche.
    text: String,
    /// Überschrift in der Liste, wenn es eine bessere gibt als den Dateinamen.
    titel: Option<String>,
    /// Die Art hat ein Mensch gewählt.
    art_gewaehlt: Option<String>,
    teile: Vec<Teil>,
    hinweise: Vec<String>,
}

struct Dokument {
    id: i64,
    dateiname: String,
    inhalt: Vec<u8>,
    /// Gespeicherter Text (mitgegeben oder früher erkannt).
    text: Option<String>,
    stand: Stand,
}

fn dokument_laden(h: &Haushalt, id: i64) -> Ergebnis<Dokument> {
    h.conn
        .query_row(
            "SELECT dateiname, inhalt, ergebnis, text FROM dokument WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Vec<u8>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()?
        .map(|(dateiname, inhalt, ergebnis, text)| Dokument {
            id,
            dateiname,
            inhalt,
            text,
            stand: ergebnis
                .and_then(|e| serde_json::from_str(&e).ok())
                .unwrap_or_default(),
        })
        .ok_or_else(|| Fehler::Ungueltig("Dieses Dokument gibt es nicht mehr.".into()))
}

fn stand_speichern(h: &Haushalt, id: i64, art: &str, status: &str, stand: &Stand) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE dokument SET art = ?2, status = ?3, ergebnis = ?4 WHERE id = ?1",
        params![id, art, status, serde_json::to_string(stand)?],
    )?;
    Ok(())
}

fn medientyp(inhalt: &[u8], dateiname: &str) -> &'static str {
    let klein = dateiname.to_lowercase();
    if pdf::ist_pdf(inhalt) {
        "application/pdf"
    } else if inhalt.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if inhalt.starts_with(b"\x89PNG") {
        "image/png"
    } else if klein.ends_with(".csv") {
        "text/csv"
    } else if klein.ends_with(".xlsx") {
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    } else if klein.ends_with(".xml") {
        "application/xml"
    } else if klein.ends_with(".txt") {
        "text/plain"
    } else {
        "application/octet-stream"
    }
}

fn hash(inhalt: &[u8]) -> String {
    Sha256::digest(inhalt)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Nimmt eine Datei in den Eingang auf und verarbeitet sie so weit, wie es ohne Rückfrage geht.
pub fn aufnehmen(h: &Haushalt, inhalt: &[u8], dateiname: &str) -> Ergebnis<Verarbeitung> {
    aufnehmen_zum(h, inhalt, dateiname, OffsetDateTime::now_utc())
}

/// Was eine Anbindung (Paperless, S4) zu einer Datei mitgibt.
#[derive(Clone, Debug, Default)]
pub struct Mitgegeben {
    /// Woher die Datei kommt, z. B. „paperless“ (Spalte `dokument.quelle`).
    pub quelle: String,
    /// Schon erkannter Text (z. B. Paperless-OCR); ersetzt die eigene Texterkennung bei Scans.
    /// Seiten getrennt durch `\u{000C}`.
    pub text: Option<String>,
    /// Art aus `DOKUMENTARTEN`, wenn die Anbindung sie sicher kennt (wie von Hand gewählt).
    pub art: Option<String>,
}

/// Wie [`aufnehmen`], mit festem Eingangszeitpunkt (Beispielhaushalt, Tests).
pub fn aufnehmen_zum(
    h: &Haushalt,
    inhalt: &[u8],
    dateiname: &str,
    zeit: OffsetDateTime,
) -> Ergebnis<Verarbeitung> {
    aufnehmen_mit(h, inhalt, dateiname, zeit, &Mitgegeben::default())
}

/// Nimmt eine Datei aus einer Anbindung auf (Schritt 3, S4). Dieselbe Datei wird nur einmal
/// aufgenommen; `schon_da` im Ergebnis sagt, ob sie schon im Eingang war.
pub fn aufnehmen_mit(
    h: &Haushalt,
    inhalt: &[u8],
    dateiname: &str,
    zeit: OffsetDateTime,
    mit: &Mitgegeben,
) -> Ergebnis<Verarbeitung> {
    h.schreibbar()?;
    if inhalt.is_empty() {
        return Err(Fehler::Ungueltig(format!(
            "„{dateiname}“ ist leer und wurde nicht aufgenommen."
        )));
    }
    if inhalt.len() as u64 > HOECHSTGROESSE {
        return Err(Fehler::Ungueltig(format!(
            "„{dateiname}“ ist größer als 50 MB und wurde nicht aufgenommen."
        )));
    }
    let fingerabdruck = hash(inhalt);
    let vorhanden: Option<(i64, String)> = h
        .conn
        .query_row(
            "SELECT id, eingegangen FROM dokument WHERE hash = ?1",
            params![fingerabdruck],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((id, eingegangen)) = vorhanden {
        let mut v = verarbeitung(h, id)?;
        v.schon_da = true;
        v.ton = "info";
        v.text = format!(
            "Diese Datei ist schon im Eingang (seit {}). Es wurde nichts doppelt aufgenommen oder gebucht.",
            tag_anzeigen(&eingegangen)
        );
        return Ok(v);
    }
    h.conn.execute(
        "INSERT INTO dokument(dateiname, medientyp, groesse, hash, inhalt, eingegangen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            dateiname,
            medientyp(inhalt, dateiname),
            inhalt.len() as i64,
            fingerabdruck,
            inhalt,
            zeit_schreiben(zeit)
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    if !mit.quelle.trim().is_empty() {
        h.conn.execute(
            "UPDATE dokument SET quelle = ?2 WHERE id = ?1",
            params![id, mit.quelle.trim()],
        )?;
    }
    if let Some(text) = mit.text.as_deref().filter(|t| !t.trim().is_empty()) {
        h.conn.execute(
            "UPDATE dokument SET text = ?2 WHERE id = ?1",
            params![id, text],
        )?;
    }
    if let Some(art) = mit
        .art
        .as_deref()
        .filter(|a| DOKUMENTARTEN.iter().any(|(k, _)| k == a))
    {
        let stand = Stand {
            art_gewaehlt: Some(art.to_string()),
            ..Stand::default()
        };
        h.conn.execute(
            "UPDATE dokument SET ergebnis = ?2 WHERE id = ?1",
            params![id, serde_json::to_string(&stand)?],
        )?;
    }
    h.protokollieren(
        if mit.quelle.trim().is_empty() {
            Quelle::Hand
        } else {
            Quelle::Automatik
        },
        "eingang",
        &format!("Dokument „{dateiname}“ aufgenommen"),
    )?;
    verarbeiten(h, id, None)?;
    verarbeitung(h, id)
}

/// Liest eine Datei von der Festplatte (Ziehen ins Fenster, Dateiauswahl) und nimmt sie auf.
pub fn aufnehmen_von_pfad(h: &Haushalt, pfad: &Path) -> Ergebnis<Verarbeitung> {
    let name = pfad
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Datei".into());
    let angaben = std::fs::metadata(pfad)
        .map_err(|_| Fehler::Ungueltig(format!("„{name}“ ließ sich nicht lesen.")))?;
    if angaben.is_dir() {
        return Err(Fehler::Ungueltig(format!(
            "„{name}“ ist ein Ordner. Bitte die Dateien einzeln ablegen."
        )));
    }
    if angaben.len() > HOECHSTGROESSE {
        return Err(Fehler::Ungueltig(format!(
            "„{name}“ ist größer als 50 MB und wurde nicht aufgenommen."
        )));
    }
    let inhalt = std::fs::read(pfad)
        .map_err(|_| Fehler::Ungueltig(format!("„{name}“ ließ sich nicht lesen.")))?;
    aufnehmen(h, &inhalt, &name)
}

/// Kurze Rückmeldung zu einer Datei – für die Hinweisfläche nach dem Ablegen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Meldung {
    pub dateiname: String,
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
    /// Fehlt, wenn die Datei nicht aufgenommen werden konnte.
    pub dokument_id: Option<i64>,
}

impl From<Verarbeitung> for Meldung {
    fn from(v: Verarbeitung) -> Self {
        Meldung {
            dateiname: v.dateiname,
            text: v.text,
            ton: v.ton,
            dokument_id: Some(v.dokument_id),
        }
    }
}

/// Nimmt mehrere Dateien auf. Eine Datei, die sich nicht lesen lässt, hält die anderen nicht auf.
pub fn aufnehmen_von_pfaden(h: &Haushalt, pfade: &[PathBuf]) -> Ergebnis<Vec<Meldung>> {
    h.schreibbar()?;
    Ok(pfade
        .iter()
        .map(|pfad| match aufnehmen_von_pfad(h, pfad) {
            Ok(v) => v.into(),
            Err(fehler) => Meldung {
                dateiname: pfad
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                text: fehler.to_string(),
                ton: "achtung",
                dokument_id: None,
            },
        })
        .collect())
}

/// Versucht ein Dokument noch einmal zu verarbeiten – etwa nachdem das passende Konto angelegt wurde.
/// Bereits gegebene Antworten bleiben gültig; schon Gebuchtes wird nicht noch einmal gebucht.
pub fn erneut_versuchen(h: &Haushalt, dokument_id: i64) -> Ergebnis<Verarbeitung> {
    h.schreibbar()?;
    verarbeiten(h, dokument_id, None)?;
    verarbeitung(h, dokument_id)
}

/// Dateiname und Inhalt des Originals.
pub fn original(h: &Haushalt, dokument_id: i64) -> Ergebnis<(String, Vec<u8>)> {
    let d = dokument_laden(h, dokument_id)?;
    Ok((d.dateiname, d.inhalt))
}

fn verarbeitung(h: &Haushalt, id: i64) -> Ergebnis<Verarbeitung> {
    let (dateiname, art, status, ergebnis): (String, String, String, Option<String>) =
        h.conn.query_row(
            "SELECT dateiname, art, status, ergebnis FROM dokument WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
    let stand: Stand = ergebnis
        .and_then(|e| serde_json::from_str(&e).ok())
        .unwrap_or_default();
    let gebucht = stand.teile.iter().any(|t| t.herkunft_id.is_some());
    let ton = match status.as_str() {
        "erledigt" if gebucht => "gut",
        "erledigt" => "info",
        _ => "achtung",
    };
    Ok(Verarbeitung {
        dokument_id: id,
        dateiname,
        schon_da: false,
        status,
        art,
        text: stand.text,
        ton,
    })
}

/// Was in einem Dokument steckt.
enum Gelesen {
    Auszuege {
        art: HerkunftArt,
        /// Für Menschen („Kontoauszug“, „Finanzguru-Export“) und technisch (`pdf`, `csv-…`).
        format: String,
        kennung: String,
        /// Je Auszug die IBANs, über die das Konto gefunden werden kann.
        auszuege: Vec<(Auszug, Vec<String>)>,
        hinweise: Vec<String>,
    },
    /// Die Art ist nicht sicher: nachfragen. Mit Hinweis, warum.
    Unklar(String),
    /// Abgelegt, aber (noch) nicht auswertbar.
    Abgelegt(String),
    NichtLesbar(String),
}

/// JPEG oder PNG?
fn ist_bild(inhalt: &[u8]) -> bool {
    inhalt.starts_with(&[0xFF, 0xD8, 0xFF]) || inhalt.starts_with(&[0x89, b'P', b'N', b'G'])
}

/// Lokale Texterkennung (nur unter Windows verfügbar). Seiten getrennt durch Seitenvorschub.
/// Fehler (z. B. Sprachpaket fehlt) gelten hier als „kein Text“ – dann fragt der Eingang nach.
fn texterkennung(d: &Dokument) -> Option<Vec<pdf::Seite>> {
    // Schon vorhandener Text (Anbindung wie Paperless, oder frühere Erkennung) geht vor.
    let text = match d.text.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(t) => t.to_string(),
        None => crate::ki::text_erkennen(&d.inhalt).ok().flatten()?,
    };
    if text.trim().is_empty() {
        return None;
    }
    let teile: Vec<&str> = text.split('\u{000C}').collect();
    Some(pdf::seiten_aus_text(&teile))
}

/// Findet die lokale Erkennung im Kontoauszug nichts, darf die KI ihn lesen (Schritt 4, T3).
/// Die Saldenprobe bleibt die Sicherung; ohne KI bleibt es beim bisherigen Satz.
fn auszug_per_ki(h: &Haushalt, id: i64, text: &str, bisher: String) -> Ergebnis<(String, Gelesen)> {
    let k = crate::ki::kontoauszug_lesen(h, id, text)?;
    if let Some((auszug, ibans)) = k.gelesen {
        return Ok((
            "kontoauszug".into(),
            Gelesen::Auszuege {
                art: HerkunftArt::Auszug,
                format: crate::ki::kontoauszug::FORMAT.into(),
                kennung: crate::ki::kontoauszug::KENNUNG.into(),
                auszuege: vec![(auszug, ibans)],
                hinweise: vec![],
            },
        ));
    }
    let satz = match k.satz {
        Some(s) => format!("{bisher} {s}"),
        None => bisher,
    };
    Ok(("kontoauszug".into(), Gelesen::NichtLesbar(satz)))
}

fn lesen(h: &Haushalt, d: &Dokument) -> Ergebnis<(String, Gelesen)> {
    let gewaehlt = d.stand.art_gewaehlt.as_deref();
    if let Some(art) = gewaehlt
        && art != "kontoauszug"
    {
        return Ok((
            art.to_string(),
            Gelesen::Abgelegt(format!(
                "Als {} abgelegt. Das Original bleibt hier abrufbar.",
                art_klartext(art)
            )),
        ));
    }
    let als_auszug = gewaehlt == Some("kontoauszug");
    // E-Rechnung (XRechnung, ZUGFeRD/Factur-X): strukturierte Angaben gehen vor dem Text (S4).
    if !als_auszug && let Some(r) = crate::paperless::erechnung_lesen(&d.inhalt) {
        if d.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
            // Strukturierte Angaben zuerst, dahinter der Text des PDFs (falls lesbar).
            let mut text = r.als_text();
            if pdf::ist_pdf(&d.inhalt)
                && let Ok(seiten) = pdf::lesen(&d.inhalt)
            {
                text.push_str("\n\n");
                text.push_str(&pdf::als_text(&seiten));
            }
            h.conn.execute(
                "UPDATE dokument SET text = ?2 WHERE id = ?1",
                params![d.id, text],
            )?;
        }
        return Ok(("rechnung".into(), Gelesen::Abgelegt(r.satz())));
    }
    if pdf::ist_pdf(&d.inhalt) {
        let seiten = match pdf::lesen(&d.inhalt) {
            Ok(s) => s,
            Err(e) if als_auszug => {
                return Ok((
                    "kontoauszug".into(),
                    Gelesen::NichtLesbar(format!("Als Kontoauszug abgelegt. {e}")),
                ));
            }
            Err(e) => return Ok(("unbekannt".into(), Gelesen::Unklar(e.to_string()))),
        };
        // Scan ohne Textebene: lokale Texterkennung (Windows) versuchen. Die Saldenprobe bleibt die Sicherung.
        let (seiten, erkannt) = if pdf::als_text(&seiten).trim().is_empty() {
            match texterkennung(d) {
                Some(s) => (s, true),
                None => (seiten, false),
            }
        } else {
            (seiten, false)
        };
        let text = pdf::als_text(&seiten);
        h.conn.execute(
            "UPDATE dokument SET text = ?2 WHERE id = ?1",
            params![d.id, text],
        )?;
        let ohne_text = text.trim().is_empty();
        return Ok(match kontoauszug::lesen(&seiten) {
            Some(g) if g.sicher || als_auszug => (
                "kontoauszug".into(),
                Gelesen::Auszuege {
                    art: HerkunftArt::Auszug,
                    format: if erkannt {
                        "Kontoauszug (Texterkennung)"
                    } else {
                        "Kontoauszug"
                    }
                    .into(),
                    kennung: if erkannt { "pdf-ocr" } else { "pdf" }.into(),
                    auszuege: vec![(g.auszug, g.ibans)],
                    hinweise: vec![],
                },
            ),
            _ if als_auszug => auszug_per_ki(
                h,
                d.id,
                &text,
                if ohne_text {
                    "Als Kontoauszug abgelegt. Das PDF enthält keinen lesbaren Text (Scan oder Foto), und die Texterkennung von Windows hat keinen Auszug darin gefunden. Es wurde nichts gebucht.".into()
                } else {
                    "Als Kontoauszug abgelegt. Darin wurden keine Umsätze gefunden. Es wurde nichts gebucht.".into()
                },
            )?,
            _ if ohne_text => (
                "unbekannt".into(),
                Gelesen::Unklar("Das PDF enthält keinen lesbaren Text (Scan oder Foto).".into()),
            ),
            _ => ("unbekannt".into(), Gelesen::Unklar(String::new())),
        });
    }
    // Foto (JPEG/PNG): mit lokaler Texterkennung wie ein Kontoauszug lesen, wenn möglich.
    let mut foto_text = String::new();
    if ist_bild(&d.inhalt)
        && let Some(seiten) = texterkennung(d)
    {
        let text = pdf::als_text(&seiten);
        foto_text = text.clone();
        h.conn.execute(
            "UPDATE dokument SET text = ?2 WHERE id = ?1",
            params![d.id, text],
        )?;
        if let Some(g) = kontoauszug::lesen(&seiten)
            && (g.sicher || als_auszug)
        {
            return Ok((
                "kontoauszug".into(),
                Gelesen::Auszuege {
                    art: HerkunftArt::Auszug,
                    format: "Kontoauszug (Foto, Texterkennung)".into(),
                    kennung: "bild-ocr".into(),
                    auszuege: vec![(g.auszug, g.ibans)],
                    hinweise: vec![],
                },
            ));
        }
        if !als_auszug {
            return Ok(("unbekannt".into(), Gelesen::Unklar(String::new())));
        }
    }
    if als_auszug {
        let bisher = "Als Kontoauszug abgelegt. Die Texterkennung von Windows hat darin keinen Auszug gefunden (oder ist auf diesem PC nicht verfügbar). Es wurde nichts gebucht.".to_string();
        if foto_text.trim().is_empty() {
            return Ok(("kontoauszug".into(), Gelesen::NichtLesbar(bisher)));
        }
        return auszug_per_ki(h, d.id, &foto_text, bisher);
    }
    if crate::import::erkennen(&d.inhalt, &d.dateiname) {
        return Ok((
            "export".into(),
            match crate::import::lesen(&d.inhalt, &d.dateiname).and_then(|g| {
                // Unbekannte Spalten: gemerkte Zuordnung nehmen, sonst fragen (ImportZuordnung).
                match &g.spalten_vorschlag {
                    Some(v) => match crate::import::gemerkte_zuordnung(h, &v.signatur)? {
                        Some(z) => crate::import::lesen_mit_zuordnung(&d.inhalt, &z),
                        None => Err(Fehler::Ungueltig(
                            "Die Spalten dieser Datei sind noch unbekannt. Bitte unten zuordnen – danach wird gebucht."
                                .into(),
                        )),
                    },
                    None => Ok(g),
                }
            }) {
                Ok(g) => Gelesen::Auszuege {
                    art: g.herkunft_art,
                    format: g.format,
                    kennung: g.kennung,
                    auszuege: g
                        .auszuege
                        .into_iter()
                        .map(|a| {
                            let ibans = a.konto.iban.iter().cloned().collect();
                            (a, ibans)
                        })
                        .collect(),
                    hinweise: g.hinweise,
                },
                Err(Fehler::Ungueltig(text)) => Gelesen::NichtLesbar(text),
                Err(e) => return Err(e),
            },
        ));
    }
    Ok(("unbekannt".into(), Gelesen::Unklar(String::new())))
}

fn schluessel_art(dokument: i64) -> String {
    format!("eingang:art:{dokument}")
}
fn schluessel_konto(dokument: i64, teil: usize) -> String {
    format!("eingang:konto:{dokument}:{teil}")
}
fn schluessel_saldo(dokument: i64, teil: usize) -> String {
    format!("eingang:saldo:{dokument}:{teil}")
}

fn bezug(dokument: i64) -> Option<Bezug> {
    Some(Bezug {
        art: "dokument".into(),
        id: dokument,
    })
}

fn zeitraum_text(a: &Auszug) -> String {
    match a.von {
        Some(von) if von.year() == a.bis.year() => {
            format!("{}–{}", datum::anzeigen_kurz(von), datum::anzeigen(a.bis))
        }
        Some(von) => format!("{}–{}", datum::anzeigen(von), datum::anzeigen(a.bis)),
        None => format!("bis {}", datum::anzeigen(a.bis)),
    }
}

/// Merkt die Kartennummer aus einem Hinweis an einem Kreditkartenkonto ohne Kartennummer.
pub(crate) fn karte_merken(
    h: &Haushalt,
    konto_id: i64,
    hinweis: &auszug::KontoHinweis,
) -> Ergebnis<()> {
    if let Some(m) = auszug::karte_im_hinweis(hinweis) {
        let text = if m.erste.is_empty() {
            format!("****{}", m.letzte)
        } else {
            format!("{}XXXXXX{}", m.erste, m.letzte)
        };
        if let Ok(Some(k)) = crate::erfassen::karte::kartennummer_pruefen(&text) {
            h.conn.execute(
                "UPDATE konto SET kartennummer = ?2
                 WHERE id = ?1 AND art = 'kreditkarte' AND trim(COALESCE(kartennummer, '')) = ''",
                params![konto_id, k.anzeige],
            )?;
        }
    }
    Ok(())
}

fn iban_lesbar(iban: &str) -> String {
    auszug::iban_normal(iban)
        .chars()
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

fn umsaetze_text(n: usize) -> String {
    if n == 1 {
        "1 Umsatz".into()
    } else {
        format!("{n} Umsätze")
    }
}

fn konto_name(h: &Haushalt, id: i64) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row("SELECT name FROM konto WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?)
}

/// Saldenprobe vor dem Buchen: alter Kontostand + Umsätze = neuer Kontostand?
fn saldenprobe(a: &Auszug) -> Saldenprobe {
    match (a.anfangssaldo, a.endsaldo) {
        (Some(anfang), Some(ende)) => {
            let berechnet = anfang
                + a.umsaetze
                    .iter()
                    .filter(|u| !u.vorgemerkt)
                    .map(|u| u.betrag)
                    .sum::<Cent>();
            if berechnet == ende {
                Saldenprobe::Stimmt
            } else {
                Saldenprobe::Abweichung {
                    erwartet: ende,
                    berechnet,
                }
            }
        }
        _ => Saldenprobe::NichtMoeglich,
    }
}

/// Der eigentliche Ablauf. Kann beliebig oft laufen: Was schon gebucht oder entschieden ist, bleibt.
/// `beantwortet`: Schlüssel der Aufgabe, deren Antwort gerade verarbeitet wird (sie wird vom
/// Aufrufer erledigt und darf hier nicht angefasst werden).
fn verarbeiten(h: &Haushalt, id: i64, beantwortet: Option<&str>) -> Ergebnis<()> {
    let d = dokument_laden(h, id)?;
    let mut stand = d.stand.clone();
    let (art, gelesen) = lesen(h, &d)?;
    let aufraeumen = |schluessel: String| -> Ergebnis<()> {
        if beantwortet != Some(schluessel.as_str()) {
            aufgaben::erledigen_per_schluessel(h, &schluessel, Quelle::Automatik)?;
        }
        Ok(())
    };

    // Erkennt der Eingang die Art nicht selbst, darf die KI sie einschätzen (P5). Ist sie sicher
    // genug, gilt die Art wie von Hand gewählt und das Dokument wird gleich passend verarbeitet.
    if matches!(gelesen, Gelesen::Unklar(_))
        && stand.art_gewaehlt.is_none()
        && let Some(art_ki) = crate::ki::dokumentart_einschaetzen(h, id)?
    {
        stand.art_gewaehlt = Some(art_ki);
        h.conn.execute(
            "UPDATE dokument SET ergebnis = ?2 WHERE id = ?1",
            params![id, serde_json::to_string(&stand)?],
        )?;
        return verarbeiten(h, id, beantwortet);
    }

    let status = match gelesen {
        Gelesen::Unklar(hinweis) => {
            stand.text = if hinweis.is_empty() {
                "Was für ein Dokument ist das? Nach der Antwort wird es passend abgelegt.".into()
            } else {
                format!("{hinweis} Was für ein Dokument ist das?")
            };
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &schluessel_art(id),
                    art: ART_DOKUMENTART,
                    titel: &format!("Was ist das? {}", d.dateiname),
                    text: &stand.text,
                    wichtig: false,
                    faellig: None,
                    bezug: bezug(id),
                    antworten: DOKUMENTARTEN
                        .iter()
                        .map(|(kennung, text)| Antwort {
                            kennung: (*kennung).into(),
                            text: (*text).into(),
                        })
                        .collect(),
                },
                true,
            )?;
            "rueckfrage"
        }
        Gelesen::Abgelegt(text) => {
            // Besitz, Verträge … machen aus dem Dokument, was zu ihnen gehört (Schritt 2).
            let saetze = crate::dokumente::abgelegt(h, id, &art)?;
            stand.text = std::iter::once(text)
                .chain(saetze)
                .collect::<Vec<_>>()
                .join(" ");
            aufraeumen(schluessel_art(id))?;
            "erledigt"
        }
        Gelesen::NichtLesbar(text) => {
            stand.text = text;
            aufraeumen(schluessel_art(id))?;
            "fehler"
        }
        Gelesen::Auszuege {
            art: herkunft_art,
            format,
            kennung,
            auszuege,
            hinweise,
        } => {
            aufraeumen(schluessel_art(id))?;
            if stand.teile.len() != auszuege.len() {
                stand.teile = vec![Teil::default(); auszuege.len()];
            }
            stand.hinweise = hinweise;
            let hash_text = hash(&d.inhalt);
            for (i, (auszug, ibans)) in auszuege.iter().enumerate() {
                let teil = &mut stand.teile[i];
                teil_verarbeiten(
                    h,
                    &d,
                    i,
                    teil,
                    auszug,
                    ibans,
                    &Herkunftsangabe {
                        art: herkunft_art,
                        bezeichnung: &format,
                        format: &kennung,
                        dokument_id: Some(id),
                        datei_hash: Some(&hash_text),
                    },
                )?;
                if teil.offen.as_deref() != Some("konto") {
                    aufraeumen(schluessel_konto(id, i))?;
                }
                if teil.offen.as_deref() != Some("saldenprobe") {
                    aufraeumen(schluessel_saldo(id, i))?;
                }
            }
            // Überschrift: bei genau einem gebuchten Kontoauszug „Kontoauszug <Konto> 11/2026“.
            stand.titel = match (auszuege.as_slice(), stand.teile.as_slice()) {
                ([(a, _)], [t]) if herkunft_art == HerkunftArt::Auszug => {
                    let konto = match t.konto_id {
                        Some(k) => konto_name(h, k)?,
                        None => None,
                    };
                    Some(match konto {
                        Some(name) => format!(
                            "Kontoauszug {name} {:02}/{}",
                            a.bis.month() as u8,
                            a.bis.year()
                        ),
                        None => format!("Kontoauszug bis {}", datum::anzeigen(a.bis)),
                    })
                }
                _ => None,
            };
            let mut saetze: Vec<String> = stand.teile.iter().map(|t| t.text.clone()).collect();
            if auszuege.is_empty() {
                saetze.push(format!("{format}: Die Datei enthält keine Umsätze."));
            }
            saetze.extend(stand.hinweise.iter().cloned());
            stand.text = saetze.join(" ");
            if stand.teile.iter().any(|t| t.offen.is_some()) {
                "rueckfrage"
            } else {
                "erledigt"
            }
        }
    };
    stand_speichern(h, id, &art, status, &stand)
}

/// Ein Auszug: Konto suchen, Saldenprobe, buchen – oder die passende Rückfrage stellen.
fn teil_verarbeiten(
    h: &Haushalt,
    d: &Dokument,
    nummer: usize,
    teil: &mut Teil,
    a: &Auszug,
    ibans: &[String],
    herkunft: &Herkunftsangabe,
) -> Ergebnis<()> {
    if teil.herkunft_id.is_some() {
        return Ok(()); // schon gebucht
    }
    teil.offen = None;
    let zeitraum = zeitraum_text(a);
    if teil.verworfen {
        teil.text = format!("{} {zeitraum}: nicht gebucht.", herkunft.bezeichnung);
        return Ok(());
    }

    // 1. Konto: über eine der IBANs aus dem Kopf, sonst über den Namen, sonst fragen.
    if teil.konto_id.is_none() {
        for iban in ibans {
            let hinweis = auszug::KontoHinweis {
                iban: Some(iban.clone()),
                sonstiges: None,
            };
            if let Some(k) = auszug::konto_finden(h, &hinweis)? {
                teil.konto_id = Some(k);
                break;
            }
        }
        if teil.konto_id.is_none() && a.konto.sonstiges.is_some() {
            teil.konto_id = auszug::konto_finden(h, &a.konto)?;
        }
    }
    let erkennung = match (ibans.first(), &a.konto.sonstiges) {
        (Some(iban), _) => format!("IBAN {}", iban_lesbar(iban)),
        (None, Some(text)) => format!("„{text}“"),
        (None, None) => "ohne IBAN".into(),
    };
    let Some(konto_id) = teil.konto_id else {
        let mut stmt = h
            .conn
            .prepare("SELECT id, name, bank FROM konto WHERE aktiv = 1 ORDER BY id")?;
        let mut antworten: Vec<Antwort> = stmt
            .query_map([], |r| {
                Ok(Antwort {
                    kennung: format!("konto:{}", r.get::<_, i64>(0)?),
                    text: format!("{} · {}", r.get::<_, String>(1)?, r.get::<_, String>(2)?),
                })
            })?
            .collect::<Result<_, _>>()?;
        let ohne_konten = antworten.is_empty();
        antworten.push(Antwort {
            kennung: "nicht".into(),
            text: "Nicht buchen".into(),
        });
        let mut frage = format!(
            "Zu welchem Konto gehört das? {} ({erkennung}), {zeitraum}, {}. Es wurde noch nichts gebucht.",
            herkunft.bezeichnung,
            umsaetze_text(a.umsaetze.len())
        );
        if ohne_konten {
            frage.push_str(
                " Es gibt noch kein Konto: bitte zuerst das Konto anlegen und dann „Noch einmal versuchen“.",
            );
        }
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &schluessel_konto(d.id, nummer),
                art: ART_KONTO,
                titel: &format!("Konto zuordnen: {}", d.dateiname),
                text: &frage,
                wichtig: false,
                faellig: None,
                bezug: bezug(d.id),
                antworten,
            },
            true,
        )?;
        teil.offen = Some("konto".into());
        teil.text = frage;
        return Ok(());
    };
    let konto = konto_name(h, konto_id)?
        .ok_or_else(|| Fehler::Ungueltig("Das gewählte Konto gibt es nicht mehr.".into()))?;

    // 2. Saldenprobe: Ein gelesener PDF-Auszug wird nur von selbst gebucht, wenn sie aufgeht.
    let probe = saldenprobe(a);
    if herkunft.art == HerkunftArt::Auszug && probe != Saldenprobe::Stimmt && !teil.trotzdem {
        let grund = match &probe {
            Saldenprobe::Abweichung {
                erwartet,
                berechnet,
            } => format!(
                "Die gelesenen Umsätze ergeben nicht den neuen Kontostand: laut Bank {}, gerechnet {}.",
                erwartet.anzeigen(),
                berechnet.anzeigen()
            ),
            _ => "Im Auszug wurden alter und neuer Kontostand nicht gefunden; die Saldenprobe ist nicht möglich.".to_string(),
        };
        let frage = format!(
            "{konto}, {zeitraum}: {grund} Vermutlich wurde der Auszug nicht vollständig gelesen. Es wurde noch nichts gebucht. {} trotzdem buchen?",
            umsaetze_text(a.umsaetze.len())
        );
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &schluessel_saldo(d.id, nummer),
                art: ART_SALDENPROBE,
                titel: &format!("Saldenprobe stimmt nicht: {}", d.dateiname),
                text: &frage,
                wichtig: true,
                faellig: None,
                bezug: bezug(d.id),
                antworten: vec![
                    Antwort {
                        kennung: "nicht".into(),
                        text: "Nicht buchen".into(),
                    },
                    Antwort {
                        kennung: "buchen".into(),
                        text: "Trotzdem buchen".into(),
                    },
                ],
            },
            true,
        )?;
        teil.offen = Some("saldenprobe".into());
        teil.text = frage;
        return Ok(());
    }

    // 3. Buchen. Dubletten, Nachweis und Saldenprobe-Aufgabe erledigt `auszug::buchen`.
    let bezeichnung = format!("{} {konto} {zeitraum}", herkunft.bezeichnung);
    let bericht = auszug::buchen(
        h,
        konto_id,
        a,
        &Herkunftsangabe {
            art: herkunft.art,
            bezeichnung: &bezeichnung,
            format: herkunft.format,
            dokument_id: herkunft.dokument_id,
            datei_hash: herkunft.datei_hash,
        },
    )?;
    // Hat ein Mensch das Konto gewählt und es hat noch keine IBAN, wird sie gemerkt:
    // der nächste Auszug findet das Konto dann von selbst.
    if teil.konto_gewaehlt
        && let Some(iban) = ibans.first()
    {
        h.conn.execute(
            "UPDATE konto SET iban = ?2 WHERE id = ?1 AND (iban IS NULL OR trim(iban) = '')",
            params![konto_id, iban_lesbar(iban)],
        )?;
    }
    // Schritt 7 · B: ebenso die Kartennummer einer Kreditkarte (nur maskiert).
    if teil.konto_gewaehlt && ibans.is_empty() {
        karte_merken(h, konto_id, &a.konto)?;
    }
    teil.herkunft_id = Some(bericht.herkunft_id);
    teil.neu = bericht.neu;
    teil.schon_vorhanden = bericht.schon_vorhanden;
    teil.text = format!("{konto}, {zeitraum}: {}", bericht.text);
    if let Some(bis) = bericht.nachweis_bis {
        teil.text.push_str(&format!(
            " Kontostand zum {} als Nachweis festgehalten.",
            datum::anzeigen(bis)
        ));
    }
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "eingang.…").
/// Führt die übrigen Schritte aus. Danach erledigt `aufgaben::beantworten` die Aufgabe.
/// Ohne Antwort (Aufgabe nur abgehakt) wird abgelegt und nichts gebucht.
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    let Some(dokument_id) = aufgabe
        .bezug
        .as_ref()
        .filter(|b| b.art == "dokument")
        .map(|b| b.id)
    else {
        return Ok(());
    };
    let d = dokument_laden(h, dokument_id)?;
    let mut stand = d.stand;
    let nummer: usize = aufgabe
        .schluessel
        .rsplit(':')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    match aufgabe.art.as_str() {
        ART_DOKUMENTART => {
            stand.art_gewaehlt = Some(antwort.unwrap_or("sonstiges").to_string());
        }
        ART_KONTO => {
            let Some(teil) = stand.teile.get_mut(nummer) else {
                return Ok(());
            };
            match antwort
                .and_then(|a| a.strip_prefix("konto:"))
                .and_then(|n| n.parse().ok())
            {
                Some(konto) => {
                    teil.konto_id = Some(konto);
                    teil.konto_gewaehlt = true;
                }
                None => teil.verworfen = true,
            }
        }
        ART_SALDENPROBE => {
            let Some(teil) = stand.teile.get_mut(nummer) else {
                return Ok(());
            };
            if antwort == Some("buchen") {
                teil.trotzdem = true;
            } else {
                teil.verworfen = true;
            }
        }
        _ => return Ok(()),
    }
    // Art und Status setzt `verarbeiten` gleich neu; hier wird nur die Entscheidung gemerkt.
    h.conn.execute(
        "UPDATE dokument SET ergebnis = ?2 WHERE id = ?1",
        params![dokument_id, serde_json::to_string(&stand)?],
    )?;

    // Buchen läuft als Schritt im Schritt von `aufgaben::beantworten` (Sicherungspunkte):
    // Bricht es ab, wird alles zusammen zurückgenommen und die Rückfrage bleibt offen.
    verarbeiten(h, dokument_id, Some(&aufgabe.schluessel))
}

// ───────────────────────── Ansicht für die Oberfläche ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pille {
    pub text: String,
    /// `gut`, `achtung`, `info` oder `neutral` (CSS-Klasse `pille--…`).
    pub ton: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rueckfrage {
    pub aufgabe_id: i64,
    pub frage: String,
    pub wichtig: bool,
    pub antworten: Vec<Antwort>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DokumentZeile {
    pub id: i64,
    pub titel: String,
    /// Zweite Zeile: Art, Eingangsdatum, Dateiart, Größe, Dateiname.
    pub unter: String,
    pub art: String,
    pub pille: Pille,
    /// Fertiger Satz: was mit dem Dokument passiert ist. Leer, solange nur eine Rückfrage offen ist.
    pub ergebnis: String,
    pub rueckfragen: Vec<Rueckfrage>,
    /// „Noch einmal versuchen“ anbieten (wartet auf ein Konto oder ließ sich nicht lesen).
    pub erneut_moeglich: bool,
    /// Ein Export wurde nicht von selbst verstanden: Spalten zuordnen anbieten (AP1).
    pub spalten_zuordnen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EingangAnsicht {
    pub nur_lesen: bool,
    /// Fertiger Satz über der Liste, z. B. „3 Dokumente, 1 wartet auf eine Antwort“.
    pub zusammenfassung: String,
    pub dokumente: Vec<DokumentZeile>,
}

fn tag_anzeigen(zeit: &str) -> String {
    match zeit_lesen(zeit) {
        Some(t) => {
            let lokal = time::UtcOffset::current_local_offset()
                .map(|o| t.to_offset(o))
                .unwrap_or(t);
            datum::anzeigen(lokal.date())
        }
        None => zeit.to_string(),
    }
}

fn dateiart(medientyp: &str) -> &'static str {
    match medientyp {
        "application/pdf" => "PDF",
        "text/csv" => "CSV",
        "application/xml" => "XML",
        "image/jpeg" | "image/png" => "Bild",
        "text/plain" => "Text",
        _ => "Datei",
    }
}

/// Alle Dokumente im Eingang, neueste zuerst.
pub fn ansicht(h: &Haushalt) -> Ergebnis<EingangAnsicht> {
    let offene = aufgaben::offene(h)?;
    let mut stmt = h.conn.prepare(
        "SELECT d.id, d.dateiname, d.medientyp, d.groesse, d.eingegangen, d.art, d.status, d.ergebnis,
                (SELECT count(*) FROM aufgabe a JOIN herkunft k ON k.id = a.bezug_id
                  WHERE a.status = 'offen' AND a.bezug_art = 'herkunft' AND k.dokument_id = d.id)
         FROM dokument d ORDER BY d.eingegangen DESC, d.id DESC",
    )?;
    let mut zeilen = stmt.query([])?;
    let mut dokumente = Vec::new();
    while let Some(z) = zeilen.next()? {
        let id: i64 = z.get(0)?;
        let dateiname: String = z.get(1)?;
        let medientyp: String = z.get(2)?;
        let groesse: i64 = z.get(3)?;
        let eingegangen: String = z.get(4)?;
        let art: String = z.get(5)?;
        let status: String = z.get(6)?;
        let stand: Stand = z
            .get::<_, Option<String>>(7)?
            .and_then(|e| serde_json::from_str(&e).ok())
            .unwrap_or_default();
        let pruefen: i64 = z.get(8)?;

        let rueckfragen: Vec<Rueckfrage> = offene
            .iter()
            .filter(|a| {
                (a.art.starts_with("eingang.") || a.art == crate::energie::ART_FOTO)
                    && a.bezug
                        .as_ref()
                        .is_some_and(|b| b.art == "dokument" && b.id == id)
            })
            .map(|a| Rueckfrage {
                aufgabe_id: a.id,
                frage: a.text.clone(),
                wichtig: a.wichtig,
                antworten: a.antworten.clone(),
            })
            .collect();
        let gebucht = stand.teile.iter().any(|t| t.herkunft_id.is_some());
        let wartet_auf_konto = stand
            .teile
            .iter()
            .any(|t| t.offen.as_deref() == Some("konto"));
        let pille = match status.as_str() {
            _ if !rueckfragen.is_empty() => Pille {
                text: "Rückfrage".into(),
                ton: "achtung",
            },
            "erledigt" if pruefen > 0 => Pille {
                text: "Saldenprobe prüfen".into(),
                ton: "achtung",
            },
            "erledigt" if gebucht => Pille {
                text: "gebucht".into(),
                ton: "gut",
            },
            "erledigt" => Pille {
                text: "abgelegt".into(),
                ton: "neutral",
            },
            "fehler" => Pille {
                text: "nicht gelesen".into(),
                ton: "achtung",
            },
            _ => Pille {
                text: "wartet".into(),
                ton: "info",
            },
        };
        let titel = stand.titel.clone().unwrap_or_else(|| dateiname.clone());
        let mut unter = vec![
            art_klartext(&art).to_string(),
            tag_anzeigen(&eingegangen),
            dateiart(&medientyp).to_string(),
            crate::ansicht::groesse_anzeigen(groesse.max(0) as u64),
        ];
        if titel != dateiname {
            unter.push(dateiname);
        }
        dokumente.push(DokumentZeile {
            id,
            titel,
            unter: unter.join(" · "),
            art: art.clone(),
            pille,
            // Solange nur gefragt wird, steht alles Nötige in der Frage.
            ergebnis: if !rueckfragen.is_empty() && !gebucht {
                String::new()
            } else {
                stand.text
            },
            erneut_moeglich: wartet_auf_konto || status == "fehler" || status == "neu",
            spalten_zuordnen: art == "export" && status == "fehler",
            rueckfragen,
        });
    }
    let wartend = dokumente
        .iter()
        .filter(|d| !d.rueckfragen.is_empty())
        .count();
    let anzahl = match dokumente.len() {
        1 => "1 Dokument".to_string(),
        n => format!("{n} Dokumente"),
    };
    let zusammenfassung = match wartend {
        0 => anzahl,
        1 => format!("{anzahl}, 1 wartet auf eine Antwort"),
        n => format!("{anzahl}, {n} warten auf eine Antwort"),
    };
    Ok(EingangAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        zusammenfassung,
        dokumente,
    })
}

/// Nur für den Beispielhaushalt: legt ein Dokument so ab, als wäre dieser Kontoauszug schon früher
/// eingeworfen und gebucht worden. Die Umsätze gibt es dort bereits; sie bekommen nur ihre Herkunft.
/// Es wird nichts gebucht – die Kontostände bleiben, wie sie sind.
pub(crate) fn beispiel_auszug_eintragen(
    h: &Haushalt,
    inhalt: &[u8],
    dateiname: &str,
    zeit: OffsetDateTime,
    konto_id: i64,
    a: &Auszug,
) -> Ergebnis<i64> {
    let konto = konto_name(h, konto_id)?.unwrap_or_default();
    let zeitraum = zeitraum_text(a);
    let fingerabdruck = hash(inhalt);
    h.conn.execute(
        "INSERT INTO dokument(dateiname, medientyp, groesse, hash, inhalt, eingegangen, art, status)
         VALUES (?1, 'application/pdf', ?2, ?3, ?4, ?5, 'kontoauszug', 'erledigt')",
        params![
            dateiname,
            inhalt.len() as i64,
            fingerabdruck,
            inhalt,
            zeit_schreiben(zeit)
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    h.conn.execute(
        "INSERT INTO herkunft(art, bezeichnung, format, dokument_id, datei_hash, eingelesen)
         VALUES ('auszug', ?1, 'pdf', ?2, ?3, ?4)",
        params![
            format!("Kontoauszug {konto} {zeitraum}"),
            id,
            fingerabdruck,
            zeit_schreiben(zeit)
        ],
    )?;
    let herkunft_id = h.conn.last_insert_rowid();
    let neu = h.conn.execute(
        "UPDATE umsatz SET herkunft_id = ?1
         WHERE konto_id = ?2 AND datum > ?3 AND datum <= ?4 AND herkunft_id IS NULL",
        params![
            herkunft_id,
            konto_id,
            a.von.map(datum::iso).unwrap_or_default(),
            datum::iso(a.bis)
        ],
    )?;
    let stand = Stand {
        text: format!(
            "{konto}, {zeitraum}: {} neue Umsätze, 0 schon vorhanden. Saldenprobe stimmt. Kontostand zum {} als Nachweis festgehalten.",
            neu,
            datum::anzeigen(a.bis)
        ),
        titel: Some(format!(
            "Kontoauszug {konto} {:02}/{}",
            a.bis.month() as u8,
            a.bis.year()
        )),
        art_gewaehlt: None,
        teile: vec![Teil {
            konto_id: Some(konto_id),
            herkunft_id: Some(herkunft_id),
            neu,
            ..Teil::default()
        }],
        hinweise: vec![],
    };
    stand_speichern(h, id, "kontoauszug", "erledigt", &stand)?;
    Ok(id)
}
