//! S4 · Paperless-ngx: neue Dokumente regelmäßig abholen und in den Eingang geben.
//! Siehe docs/PLAN-SCHRITT-3.md.
//!
//! **Nur lesen.** Dieses Modul fragt Paperless ausschließlich lesend ab (GET über
//! [`netz::Zugang::lesen`]): Liste der Dokumente, Dokumenttypen, Datei herunterladen. Es gibt hier
//! keine Abfrage, die in Paperless etwas anlegt, ändert oder löscht (kein POST, PATCH, PUT,
//! DELETE) – und das soll so bleiben. Empfohlen wird ein Paperless-Benutzer, der nur ansehen darf.
//!
//! **Ablauf in drei Teilen**, damit das Netzwerk nie unter der Sperre des Haushalts läuft:
//! 1. [`auftrag`] liest kurz aus dem Haushalt, was zu holen ist (Adresse, Token, Stand).
//! 2. [`abholen`] spricht mit Paperless – ohne Haushalt, darf dauern.
//! 3. [`eintragen`] schreibt das Ergebnis kurz in den Haushalt (über `eingang::aufnehmen_mit`).
//!
//! Abgeholt wird nur, was **nach dem Einschalten** in Paperless dazugekommen ist. Jede Fassung
//! eines Dokuments (Nummer in Paperless + Änderungszeit, dazu die Prüfsumme der Datei) wird genau
//! einmal geholt; eine geänderte Datei kommt als neue Fassung erneut in den Eingang. Ist Paperless
//! nicht erreichbar, ist das kein Fehler: Es wird später nachgeholt, und erst nach der
//! eingestellten Zeit erscheint eine Aufgabe.

pub mod erechnung;
pub mod netz;

pub use erechnung::{ERechnung, erechnung_lesen};

use crate::aufgaben::{self, Antwort, Aufgabe, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::eingang::{self, DOKUMENTARTEN, Mitgegeben};
use crate::sperre::{uhrzeit_ortszeit, zeit_lesen, zeit_schreiben};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use netz::{Fehlschlag, Zugang, kodieren};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use time::{Duration, OffsetDateTime};

/// So viele Dokumente höchstens je Durchgang (sie liegen dabei im Arbeitsspeicher); der Rest
/// folgt im nächsten Durchgang.
const JE_DURCHGANG: usize = 20;
/// Zusammen höchstens so viele Bytes je Durchgang.
const BYTES_JE_DURCHGANG: usize = 120 * 1024 * 1024;
const SEITENGROESSE: usize = 25;
const HOECHSTENS_SEITEN: usize = 40;
const ZEITLIMIT_SEKUNDEN: u64 = 30;
const QUELLE: &str = "paperless";
const ART_NICHT_ERREICHBAR: &str = "paperless.nicht_erreichbar";

fn lokal(t: OffsetDateTime) -> OffsetDateTime {
    time::UtcOffset::current_local_offset()
        .map(|o| t.to_offset(o))
        .unwrap_or(t)
}

/// „30.11.2026 um 14:05“ in Ortszeit.
fn zeit_text(t: OffsetDateTime) -> String {
    format!(
        "{} um {}",
        datum::anzeigen(lokal(t).date()),
        uhrzeit_ortszeit(t)
    )
}

fn zahl(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    let d = einstellungen::definition(schluessel)?;
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse()
        .unwrap_or_else(|_| d.standard.parse().unwrap_or(0)))
}

fn ist_aktiv(h: &Haushalt) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, "paperless.aktiv")? == "ja")
}

#[derive(Default)]
struct Stand {
    eingeschaltet_seit: Option<OffsetDateTime>,
    zuletzt_erreicht: Option<OffsetDateTime>,
    zuletzt_versucht: Option<OffsetDateTime>,
    letzter_fehler: String,
    abgeholt_bis: Option<String>,
}

fn stand_lesen(h: &Haushalt) -> Ergebnis<Stand> {
    Ok(h.conn
        .query_row(
            "SELECT eingeschaltet_seit, zuletzt_erreicht, zuletzt_versucht, letzter_fehler, abgeholt_bis
             FROM paperless_stand WHERE id = 1",
            [],
            |r| {
                let zeit = |i: usize| -> rusqlite::Result<Option<OffsetDateTime>> {
                    Ok(r.get::<_, Option<String>>(i)?.and_then(|t| zeit_lesen(&t)))
                };
                Ok(Stand {
                    eingeschaltet_seit: zeit(0)?,
                    zuletzt_erreicht: zeit(1)?,
                    zuletzt_versucht: zeit(2)?,
                    letzter_fehler: r.get(3)?,
                    abgeholt_bis: r.get(4)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

fn stand_anlegen(h: &Haushalt) -> Ergebnis<()> {
    h.conn
        .execute("INSERT OR IGNORE INTO paperless_stand(id) VALUES (1)", [])?;
    Ok(())
}

/// Merkt den Zeitpunkt des Einschaltens: Ab jetzt zählt, was in Paperless dazukommt.
fn neu_beginnen(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<()> {
    stand_anlegen(h)?;
    h.conn.execute(
        "UPDATE paperless_stand SET eingeschaltet_seit = ?1, zuletzt_versucht = NULL,
         letzter_fehler = '', abgeholt_bis = NULL WHERE id = 1",
        params![zeit_schreiben(jetzt)],
    )?;
    Ok(())
}

fn ganze_zahl(wert: &str, von: i64, bis: i64, was: &str) -> Ergebnis<String> {
    match wert.trim().parse::<i64>() {
        Ok(z) if (von..=bis).contains(&z) => Ok(z.to_string()),
        _ => Err(Fehler::Ungueltig(format!(
            "{was}: Bitte eine ganze Zahl von {von} bis {bis} eingeben."
        ))),
    }
}

/// Setzt eine Einstellung `paperless.…` (geprüft). Das Token kommt nie zurück.
pub fn einstellung_setzen(
    h: &Haushalt,
    schluessel: &str,
    wert: &str,
    jetzt: OffsetDateTime,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    match schluessel {
        "paperless.aktiv" if wert == "ja" || wert == "nein" => {
            let war_aktiv = ist_aktiv(h)?;
            einstellungen::setzen(h, schluessel, wert)?;
            if wert == "ja" && !war_aktiv {
                neu_beginnen(h, jetzt)?;
            }
        }
        "paperless.adresse" => {
            let neu = if wert.trim().is_empty() {
                String::new()
            } else {
                netz::adresse_pruefen(wert)
                    .map_err(Fehler::Ungueltig)?
                    .basis
            };
            let alt = einstellungen::lesen(h, schluessel)?;
            einstellungen::setzen(h, schluessel, &neu)?;
            if alt != neu {
                // Ein anderes Paperless zählt seine Dokumente anders: von vorn beginnen.
                h.conn.execute("DELETE FROM paperless_dokument", [])?;
                h.conn.execute("DELETE FROM paperless_typ", [])?;
                stand_anlegen(h)?;
                h.conn.execute(
                    "UPDATE paperless_stand SET zuletzt_erreicht = NULL WHERE id = 1",
                    [],
                )?;
                if ist_aktiv(h)? {
                    neu_beginnen(h, jetzt)?;
                }
            }
        }
        "paperless.token" => {
            let w = wert.trim();
            if w.chars().any(|c| c.is_control() || c.is_whitespace()) || w.chars().count() > 400 {
                return Err(Fehler::Ungueltig(
                    "Das Token darf keine Leerzeichen enthalten.".into(),
                ));
            }
            einstellungen::setzen(h, schluessel, w)?;
            stand_anlegen(h)?;
            // Mit neuem Zugang gleich wieder versuchen.
            h.conn.execute(
                "UPDATE paperless_stand SET zuletzt_versucht = NULL, letzter_fehler = '' WHERE id = 1",
                [],
            )?;
        }
        "paperless.abstand_minuten" => einstellungen::setzen(
            h,
            schluessel,
            &ganze_zahl(wert, 1, 1440, "Abstand in Minuten")?,
        )?,
        "paperless.melden_nach_tagen" => {
            einstellungen::setzen(h, schluessel, &ganze_zahl(wert, 0, 60, "Tage")?)?
        }
        _ => {
            return Err(Fehler::Ungueltig(
                "Diese Einstellung gibt es hier nicht.".into(),
            ));
        }
    }
    aufgaben_aktualisieren(h, lokal(jetzt).date())?;
    schritt.commit()
}

/// Legt fest, als welche Art Dokumente eines Paperless-Dokumenttyps in den Eingang kommen.
/// Leere Art = keine Zuordnung (der Eingang erkennt die Art selbst oder fragt).
pub fn typ_zuordnen(h: &Haushalt, typ_id: i64, art: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    if !art.is_empty() && !DOKUMENTARTEN.iter().any(|(k, _)| *k == art) {
        return Err(Fehler::Ungueltig("Diese Art gibt es nicht.".into()));
    }
    let geaendert = h.conn.execute(
        "UPDATE paperless_typ SET art = ?2 WHERE paperless_id = ?1",
        params![typ_id, art],
    )?;
    if geaendert == 0 {
        return Err(Fehler::Ungueltig(
            "Diesen Dokumenttyp hat Paperless nicht gemeldet.".into(),
        ));
    }
    Ok(())
}

// ── Abholen in drei Teilen ───────────────────────────────────────────────────

/// Was abzuholen ist. Bewusst ohne `Debug`: enthält das Token.
#[derive(Clone)]
pub struct Auftrag {
    /// Für welchen Haushalt (Datei) der Auftrag gilt; `eintragen` prüft das.
    fuer: PathBuf,
    zugang: Zugang,
    /// Zeitpunkt des Einschaltens.
    seit: OffsetDateTime,
    /// Änderungszeit des letzten eingetragenen Dokuments (Angabe von Paperless).
    ab: Option<String>,
    /// Schon bekannte Fassungen: (Nummer in Paperless, Änderungszeit).
    bekannt: HashSet<(i64, String)>,
}

fn zugang_lesen(h: &Haushalt) -> Ergebnis<Result<Zugang, String>> {
    let adresse = einstellungen::lesen(h, "paperless.adresse")?;
    let token = einstellungen::lesen(h, "paperless.token")?;
    if adresse.is_empty() {
        return Ok(Err(
            "Bitte zuerst die Adresse von Paperless eintragen.".into()
        ));
    }
    if token.is_empty() {
        return Ok(Err("Bitte zuerst das Token eintragen.".into()));
    }
    Ok(Ok(Zugang {
        basis: adresse,
        token,
        zeitlimit: std::time::Duration::from_secs(ZEITLIMIT_SEKUNDEN),
    }))
}

/// Teil 1: Liest aus dem Haushalt, ob und was jetzt abzuholen ist. `None`, wenn nichts zu tun ist
/// (ausgeschaltet, Angaben fehlen, nur zum Ansehen geöffnet oder der Abstand ist noch nicht um).
/// Mit `sofort` zählt der Abstand nicht („Jetzt nachsehen“).
pub fn auftrag(h: &Haushalt, jetzt: OffsetDateTime, sofort: bool) -> Ergebnis<Option<Auftrag>> {
    if h.ist_nur_lesend() || !ist_aktiv(h)? {
        return Ok(None);
    }
    let Ok(zugang) = zugang_lesen(h)? else {
        return Ok(None);
    };
    let mut stand = stand_lesen(h)?;
    if stand.eingeschaltet_seit.is_none() {
        // Eingeschaltet, ohne dass der Zeitpunkt gemerkt wurde (Einstellung auf anderem Weg
        // gesetzt): Dann gilt jetzt – nie rückwirkend alles holen.
        neu_beginnen(h, jetzt)?;
        stand = stand_lesen(h)?;
    }
    let Some(seit) = stand.eingeschaltet_seit else {
        return Ok(None);
    };
    if !sofort
        && let Some(versucht) = stand.zuletzt_versucht
        && jetzt < versucht + Duration::minutes(zahl(h, "paperless.abstand_minuten")?.max(1))
        // Eine verstellte Uhr (letzter Versuch „in der Zukunft“) hält das Abholen nicht auf.
        && versucht <= jetzt + Duration::minutes(1)
    {
        return Ok(None);
    }
    let mut stmt = h
        .conn
        .prepare("SELECT paperless_id, geaendert FROM paperless_dokument")?;
    let bekannt = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<HashSet<(i64, String)>, _>>()?;
    Ok(Some(Auftrag {
        fuer: h.speicherort().to_path_buf(),
        zugang,
        seit,
        ab: stand.abgeholt_bis,
        bekannt,
    }))
}

/// Ein abgeholtes Dokument, noch nicht im Haushalt.
#[derive(Clone)] // Review 3: für den Vorabruf der KI (mehrere Durchgänge)
pub struct Abgeholt {
    pub paperless_id: i64,
    /// Änderungszeit laut Paperless (wörtlich).
    pub geaendert: String,
    pub titel: String,
    pub dateiname: String,
    pub inhalt: Vec<u8>,
    /// Text aus Paperless (dort schon erkannt).
    pub text: String,
    /// Dokumenttyp in Paperless (Nummer), falls gesetzt.
    pub typ: Option<i64>,
}

/// Ein Dokument, das sich nicht laden ließ (z. B. zu groß) – wird vermerkt und nicht erneut versucht.
#[derive(Clone)] // Review 3: für den Vorabruf der KI (mehrere Durchgänge)
pub struct NichtLadbar {
    pub paperless_id: i64,
    pub geaendert: String,
    pub titel: String,
    pub grund: String,
}

/// Teil 2 liefert das: was Paperless gegeben hat.
#[derive(Clone)] // Review 3: für den Vorabruf der KI (mehrere Durchgänge)
pub struct Abholung {
    fuer: PathBuf,
    seit: OffsetDateTime,
    /// Paperless hat geantwortet (mindestens die Liste kam an).
    pub erreicht: bool,
    /// Fertiger Satz, falls etwas nicht ging.
    pub fehler: Option<String>,
    pub dokumente: Vec<Abgeholt>,
    pub nicht_ladbar: Vec<NichtLadbar>,
    /// Dokumenttypen (Nummer, Name), falls Paperless sie herausgibt.
    pub typen: Option<Vec<(i64, String)>>,
    /// Bis zu dieser Änderungszeit ist alles geholt.
    bis: Option<String>,
    /// Es gibt noch mehr: gleich noch einmal abholen.
    pub mehr: bool,
}

fn json(bytes: &[u8]) -> Result<Value, Fehlschlag> {
    serde_json::from_slice(bytes).map_err(|_| Fehlschlag::Unlesbar)
}

fn typen_lesen(zugang: &Zugang) -> Result<Vec<(i64, String)>, Fehlschlag> {
    let wert = json(&zugang.lesen("/api/document_types/?page_size=1000", 4 * 1024 * 1024)?)?;
    let liste = wert
        .get("results")
        .and_then(Value::as_array)
        .ok_or(Fehlschlag::Unlesbar)?;
    Ok(liste
        .iter()
        .filter_map(|t| {
            Some((
                t.get("id")?.as_i64()?,
                t.get("name")?.as_str()?.trim().to_string(),
            ))
        })
        .collect())
}

fn dateiname(d: &Value, titel: &str, id: i64) -> String {
    let aus = |feld: &str| {
        d.get(feld)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
    };
    let roh = aus("original_file_name")
        .or_else(|| aus("archived_file_name"))
        .unwrap_or_else(|| {
            if titel.is_empty() {
                format!("paperless-{id}.pdf")
            } else {
                format!("{titel}.pdf")
            }
        });
    // Nur der Name, kein Pfad, keine Steuerzeichen.
    let name: String = roh
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    if name.trim().is_empty() {
        format!("paperless-{id}.pdf")
    } else {
        name
    }
}

/// Teil 2: Spricht mit Paperless (nur lesend). Braucht keinen Haushalt und darf dauern.
/// Netzfehler sind kein Fehler – sie stehen als Satz in der [`Abholung`].
pub fn abholen(a: &Auftrag) -> Abholung {
    let mut ab = Abholung {
        fuer: a.fuer.clone(),
        seit: a.seit,
        erreicht: false,
        fehler: None,
        dokumente: Vec::new(),
        nicht_ladbar: Vec::new(),
        typen: None,
        bis: None,
        mehr: false,
    };
    let seit = kodieren(&zeit_schreiben(a.seit));
    let ab_teil =
        a.ab.as_deref()
            .map(|t| format!("&modified__gte={}", kodieren(t)))
            .unwrap_or_default();
    let mut bytes = 0usize;
    let mut seite = 1usize;
    'seiten: loop {
        let pfad = format!(
            "/api/documents/?added__gt={seit}{ab_teil}&ordering=modified&page_size={SEITENGROESSE}&page={seite}"
        );
        let liste = match a
            .zugang
            .lesen(&pfad, 64 * 1024 * 1024)
            .and_then(|b| json(&b))
        {
            Ok(l) => l,
            Err(f) => {
                ab.fehler = Some(f.text());
                break;
            }
        };
        let Some(ergebnisse) = liste.get("results").and_then(Value::as_array) else {
            ab.fehler = Some(Fehlschlag::Unlesbar.text());
            break;
        };
        ab.erreicht = true;
        for d in ergebnisse {
            let (Some(id), Some(geaendert)) = (
                d.get("id").and_then(Value::as_i64),
                d.get("modified").and_then(Value::as_str),
            ) else {
                continue;
            };
            let schon = a.bekannt.contains(&(id, geaendert.to_string()))
                || ab
                    .dokumente
                    .iter()
                    .any(|x| x.paperless_id == id && x.geaendert == geaendert);
            // Sicherheitsnetz: nie etwas holen, das vor dem Einschalten dazukam – auch wenn
            // Paperless den Filter nicht beachtet.
            let danach = d
                .get("added")
                .and_then(Value::as_str)
                .and_then(zeit_lesen)
                .is_some_and(|t| t > a.seit);
            if schon || !danach {
                ab.bis = Some(geaendert.to_string());
                continue;
            }
            if ab.dokumente.len() >= JE_DURCHGANG || bytes >= BYTES_JE_DURCHGANG {
                ab.mehr = true;
                break 'seiten;
            }
            let titel = d
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string();
            // Das Original (nicht die von Paperless erzeugte Archivfassung): Nur dort steckt bei
            // ZUGFeRD sicher noch die eingebettete Rechnung, und dieselbe Datei wird im Eingang
            // wiedererkannt, wenn sie schon von Hand abgelegt wurde.
            let hoechstens = eingang::HOECHSTGROESSE;
            let geladen = a
                .zugang
                .lesen(
                    &format!("/api/documents/{id}/download/?original=true"),
                    hoechstens,
                )
                .or_else(|f| match f {
                    Fehlschlag::Status(404) => a
                        .zugang
                        .lesen(&format!("/api/documents/{id}/download/"), hoechstens),
                    anderes => Err(anderes),
                });
            match geladen {
                Ok(inhalt) => {
                    bytes += inhalt.len();
                    ab.dokumente.push(Abgeholt {
                        paperless_id: id,
                        geaendert: geaendert.to_string(),
                        dateiname: dateiname(d, &titel, id),
                        titel,
                        inhalt,
                        text: d
                            .get("content")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        typ: d.get("document_type").and_then(Value::as_i64),
                    });
                }
                // Verbindung weg oder Störung: hier aufhören, beim nächsten Mal ab hier weiter.
                Err(
                    f @ (Fehlschlag::NichtErreichbar | Fehlschlag::Status(401 | 403 | 500..=599)),
                ) => {
                    ab.fehler = Some(f.text());
                    break 'seiten;
                }
                Err(f) => ab.nicht_ladbar.push(NichtLadbar {
                    paperless_id: id,
                    geaendert: geaendert.to_string(),
                    titel,
                    grund: f.text(),
                }),
            }
            ab.bis = Some(geaendert.to_string());
        }
        if liste.get("next").is_none_or(Value::is_null) {
            break;
        }
        seite += 1;
        if seite > HOECHSTENS_SEITEN {
            ab.mehr = true;
            break;
        }
    }
    // Die Dokumenttypen nur, wenn die Verbindung steht. Darf fehlen (z. B. ohne Recht dafür).
    if ab.erreicht && ab.fehler.is_none() {
        ab.typen = typen_lesen(&a.zugang).ok();
    }
    ab
}

/// Was ein Durchgang gebracht hat – mit fertigem Satz.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Abholbericht {
    /// Neu in den Eingang gekommen (auch neue Fassungen).
    pub neu: usize,
    /// Es gibt noch mehr abzuholen.
    pub mehr: bool,
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
}

fn typen_speichern(h: &Haushalt, typen: &[(i64, String)]) -> Ergebnis<()> {
    let ids: HashSet<i64> = typen.iter().map(|(id, _)| *id).collect();
    let vorhanden: Vec<i64> = h
        .conn
        .prepare("SELECT paperless_id FROM paperless_typ")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for id in vorhanden.into_iter().filter(|id| !ids.contains(id)) {
        h.conn.execute(
            "DELETE FROM paperless_typ WHERE paperless_id = ?1",
            params![id],
        )?;
    }
    for (id, name) in typen {
        h.conn.execute(
            "INSERT INTO paperless_typ(paperless_id, name) VALUES (?1, ?2)
             ON CONFLICT(paperless_id) DO UPDATE SET name = excluded.name",
            params![id, name],
        )?;
    }
    Ok(())
}

fn pruefsumme(inhalt: &[u8]) -> String {
    Sha256::digest(inhalt)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Teil 3: Trägt das Abgeholte in den Haushalt ein (kurz, ohne Netz).
///
/// Passt die Abholung nicht mehr zum Haushalt (anderer Haushalt geöffnet, inzwischen aus- oder
/// neu eingeschaltet), wird sie verworfen.
pub fn eintragen(h: &Haushalt, ab: Abholung, jetzt: OffsetDateTime) -> Ergebnis<Abholbericht> {
    let stand = stand_lesen(h)?;
    if h.ist_nur_lesend()
        || ab.fuer != h.speicherort()
        || !ist_aktiv(h)?
        || stand.eingeschaltet_seit != Some(ab.seit)
    {
        return Ok(Abholbericht {
            text: "Nichts eingetragen: Die Einstellungen haben sich inzwischen geändert.".into(),
            ton: "info",
            ..Abholbericht::default()
        });
    }
    let schritt = h.schritt()?;
    let arten: HashMap<i64, String> = h
        .conn
        .prepare("SELECT paperless_id, art FROM paperless_typ WHERE art <> ''")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let zeit = zeit_schreiben(jetzt);
    let mut neu = 0usize;
    let mut schon_da = 0usize;
    for d in &ab.dokumente {
        let bekannt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM paperless_dokument WHERE paperless_id = ?1 AND geaendert = ?2)",
            params![d.paperless_id, d.geaendert],
            |r| r.get(0),
        )?;
        if bekannt {
            continue;
        }
        let summe = pruefsumme(&d.inhalt);
        // Frühere Fassungen desselben Paperless-Dokuments.
        let frueher: Vec<(String, Option<i64>)> = h
            .conn
            .prepare(
                "SELECT pruefsumme, dokument_id FROM paperless_dokument
                 WHERE paperless_id = ?1 AND ergebnis <> 'fehler' ORDER BY id DESC",
            )?
            .query_map(params![d.paperless_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let (ergebnis, dokument_id, hinweis) =
            if let Some((_, dok)) = frueher.iter().find(|(p, _)| *p == summe) {
                // Nur Angaben in Paperless geändert (Titel, Schlagwörter): dieselbe Datei.
                ("unveraendert", *dok, String::new())
            } else {
                // E-Rechnung: die strukturierten Angaben stehen vor dem Text aus Paperless.
                let mut text = String::new();
                if let Some(rechnung) = erechnung_lesen(&d.inhalt) {
                    text.push_str(&rechnung.als_text());
                    text.push_str("\n\n");
                }
                text.push_str(&d.text);
                let mit = Mitgegeben {
                    quelle: QUELLE.into(),
                    text: Some(text).filter(|t| !t.trim().is_empty()),
                    art: d.typ.and_then(|t| arten.get(&t).cloned()),
                };
                match eingang::aufnehmen_mit(h, &d.inhalt, &d.dateiname, jetzt, &mit) {
                    Ok(v) if v.schon_da => {
                        schon_da += 1;
                        ("schon_da", Some(v.dokument_id), String::new())
                    }
                    Ok(v) => {
                        neu += 1;
                        let art = if frueher.is_empty() {
                            "neu"
                        } else {
                            "neue_fassung"
                        };
                        (art, Some(v.dokument_id), String::new())
                    }
                    Err(Fehler::Ungueltig(grund)) => ("fehler", None, grund),
                    Err(e) => return Err(e),
                }
            };
        h.conn.execute(
            "INSERT INTO paperless_dokument(paperless_id, geaendert, pruefsumme, dokument_id, titel, ergebnis, hinweis, abgeholt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                d.paperless_id,
                d.geaendert,
                summe,
                dokument_id,
                if d.titel.is_empty() { &d.dateiname } else { &d.titel },
                ergebnis,
                hinweis,
                zeit
            ],
        )?;
    }
    for n in &ab.nicht_ladbar {
        h.conn.execute(
            "INSERT OR IGNORE INTO paperless_dokument(paperless_id, geaendert, titel, ergebnis, hinweis, abgeholt)
             VALUES (?1, ?2, ?3, 'fehler', ?4, ?5)",
            params![n.paperless_id, n.geaendert, n.titel, n.grund, zeit],
        )?;
    }
    if let Some(typen) = &ab.typen {
        typen_speichern(h, typen)?;
    }
    stand_anlegen(h)?;
    h.conn.execute(
        "UPDATE paperless_stand SET zuletzt_versucht = ?1,
         zuletzt_erreicht = CASE WHEN ?2 THEN ?1 ELSE zuletzt_erreicht END,
         letzter_fehler = ?3, abgeholt_bis = COALESCE(?4, abgeholt_bis) WHERE id = 1",
        params![
            zeit,
            ab.erreicht && ab.fehler.is_none(),
            ab.fehler.clone().unwrap_or_default(),
            ab.bis
        ],
    )?;
    if neu > 0 {
        h.protokollieren(
            Quelle::Automatik,
            "paperless",
            &format!("{} aus Paperless abgeholt", anzahl_dokumente(neu)),
        )?;
    }
    aufgaben_aktualisieren(h, lokal(jetzt).date())?;
    schritt.commit()?;

    let (text, ton) = match (&ab.fehler, neu) {
        (Some(f), 0) => (
            format!("{f} Was inzwischen dazukommt, wird später nachgeholt."),
            "info",
        ),
        (Some(f), n) => (
            format!(
                "{} aus Paperless abgeholt. Dann: {f} Der Rest wird später nachgeholt.",
                anzahl_dokumente(n)
            ),
            "info",
        ),
        (None, 0) if schon_da > 0 => (
            format!(
                "Nichts Neues: {} schon im Eingang.",
                if schon_da == 1 {
                    "1 Dokument aus Paperless war".to_string()
                } else {
                    format!("{schon_da} Dokumente aus Paperless waren")
                }
            ),
            "info",
        ),
        (None, 0) => ("Nichts Neues in Paperless.".to_string(), "info"),
        (None, n) => (
            format!("{} aus Paperless abgeholt.", anzahl_dokumente(n)),
            "gut",
        ),
    };
    Ok(Abholbericht {
        neu,
        mehr: ab.mehr,
        text,
        ton,
    })
}

fn anzahl_dokumente(n: usize) -> String {
    if n == 1 {
        "1 Dokument".into()
    } else {
        format!("{n} Dokumente")
    }
}

/// Alle drei Teile hintereinander – für Tests und Werkzeuge. Im Programmfenster werden die Teile
/// einzeln aufgerufen, damit das Netzwerk nicht unter der Sperre des Haushalts läuft.
pub fn jetzt_abholen(
    h: &Haushalt,
    jetzt: OffsetDateTime,
    sofort: bool,
) -> Ergebnis<Option<Abholbericht>> {
    match auftrag(h, jetzt, sofort)? {
        Some(a) => Ok(Some(eintragen(h, abholen(&a), jetzt)?)),
        None => Ok(None),
    }
}

// ── Verbindung prüfen ────────────────────────────────────────────────────────

/// Auftrag für „Verbindung prüfen“. Bewusst ohne `Debug`: enthält das Token.
pub struct Pruefauftrag {
    fuer: PathBuf,
    zugang: Zugang,
}

/// Ergebnis von „Verbindung prüfen“.
pub struct Pruefung {
    fuer: PathBuf,
    pub in_ordnung: bool,
    pub text: String,
    typen: Option<Vec<(i64, String)>>,
}

/// Liest Adresse und Token für die Probe. Fehlt etwas, sagt der Fehler, was.
pub fn pruef_auftrag(h: &Haushalt) -> Ergebnis<Pruefauftrag> {
    let zugang = zugang_lesen(h)?.map_err(Fehler::Ungueltig)?;
    Ok(Pruefauftrag {
        fuer: h.speicherort().to_path_buf(),
        zugang,
    })
}

/// Fragt Paperless nach der Zahl der Dokumente und den Dokumenttypen (nur lesend, ohne Haushalt).
pub fn pruefen(a: &Pruefauftrag) -> Pruefung {
    let ergebnis = a
        .zugang
        .lesen("/api/documents/?page_size=1", 16 * 1024 * 1024)
        .and_then(|b| json(&b))
        .and_then(|w| {
            w.get("count")
                .and_then(Value::as_i64)
                .ok_or(Fehlschlag::Unlesbar)
        });
    match ergebnis {
        Ok(anzahl) => {
            let typen = typen_lesen(&a.zugang).ok();
            let zu_typen = match &typen {
                Some(t) if t.is_empty() => " Dokumenttypen gibt es dort noch keine.".to_string(),
                Some(t) if t.len() == 1 => " Paperless kennt 1 Dokumenttyp.".to_string(),
                Some(t) => format!(" Paperless kennt {} Dokumenttypen.", t.len()),
                None => " Die Dokumenttypen darf dieser Benutzer nicht sehen; eine Zuordnung der Art ist dann nicht möglich.".to_string(),
            };
            Pruefung {
                fuer: a.fuer.clone(),
                in_ordnung: true,
                text: format!(
                    "Verbindung steht. Dieser Benutzer sieht {} in Paperless.{zu_typen}",
                    anzahl_dokumente(anzahl.max(0) as usize)
                ),
                typen,
            }
        }
        Err(f) => Pruefung {
            fuer: a.fuer.clone(),
            in_ordnung: false,
            text: f.text(),
            typen: None,
        },
    }
}

/// Merkt das Ergebnis der Probe (Dokumenttypen, „zuletzt erreicht“).
pub fn pruefung_eintragen(h: &Haushalt, p: &Pruefung, jetzt: OffsetDateTime) -> Ergebnis<()> {
    if h.ist_nur_lesend() || p.fuer != h.speicherort() || !p.in_ordnung {
        return Ok(());
    }
    let schritt = h.schritt()?;
    if let Some(typen) = &p.typen {
        typen_speichern(h, typen)?;
    }
    stand_anlegen(h)?;
    h.conn.execute(
        "UPDATE paperless_stand SET zuletzt_erreicht = ?1 WHERE id = 1",
        params![zeit_schreiben(jetzt)],
    )?;
    schritt.commit()
}

// ── Aufgaben ─────────────────────────────────────────────────────────────────

fn offene_aufgaben_schliessen(h: &Haushalt, ausser: Option<&str>) -> Ergebnis<()> {
    let offene: Vec<String> = h
        .conn
        .prepare("SELECT schluessel FROM aufgabe WHERE art = ?1 AND status = 'offen'")?
        .query_map(params![ART_NICHT_ERREICHBAR], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for s in offene.iter().filter(|s| Some(s.as_str()) != ausser) {
        aufgaben::erledigen_per_schluessel(h, s, Quelle::Automatik)?;
    }
    Ok(())
}

/// Meldet „Paperless ist nicht erreichbar“ in „Zu erledigen“ – aber erst, wenn seit der letzten
/// Verbindung so viele Tage vergangen sind wie eingestellt (Standard 3; der Stichtag zählt mit).
/// Steht die Verbindung wieder oder ist das Abholen aus, verschwindet die Aufgabe von selbst.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let stand = stand_lesen(h)?;
    let seit = stand.zuletzt_erreicht.or(stand.eingeschaltet_seit);
    let (Some(seit), true, false) = (seit, ist_aktiv(h)?, stand.letzter_fehler.is_empty()) else {
        return offene_aufgaben_schliessen(h, None);
    };
    let tag = lokal(seit).date();
    if (heute - tag).whole_days() < zahl(h, "paperless.melden_nach_tagen")? {
        return offene_aufgaben_schliessen(h, None);
    }
    let schluessel = format!("paperless:nicht_erreichbar:{}", datum::iso(tag));
    offene_aufgaben_schliessen(h, Some(&schluessel))?;
    // War die Aufgabe von selbst verschwunden (kurz wieder erreichbar, Frist verlängert), darf sie
    // wiederkommen. Hat ein Mensch sie erledigt, bleibt sie erledigt.
    let wieder_oeffnen = h
        .conn
        .query_row(
            "SELECT erledigt_durch FROM aufgabe WHERE schluessel = ?1 AND status = 'erledigt'",
            params![schluessel],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .is_some_and(|durch| durch == Quelle::Automatik.als_text());
    let titel = if stand.zuletzt_erreicht.is_some() {
        format!(
            "Paperless ist seit dem {} nicht erreichbar",
            datum::anzeigen(tag)
        )
    } else {
        "Paperless wurde noch nie erreicht".to_string()
    };
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel,
            art: ART_NICHT_ERREICHBAR,
            titel: &titel,
            text: &format!(
                "{} Neue Dokumente werden nachgeholt, sobald die Verbindung wieder steht. Bitte prüfen, ob Paperless läuft und Adresse und Token noch stimmen (System › Anbindungen › Paperless).",
                stand.letzter_fehler
            ),
            wichtig: false,
            faellig: None,
            bezug: None,
            antworten: vec![Antwort {
                kennung: "ausschalten".into(),
                text: "Abholen ausschalten".into(),
            }],
        },
        wieder_oeffnen,
    )?;
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "paperless.…").
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    if aufgabe.art == ART_NICHT_ERREICHBAR && antwort == Some("ausschalten") {
        einstellungen::setzen(h, "paperless.aktiv", "nein")?;
    }
    Ok(())
}

// ── Ansicht ──────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ArtWahl {
    pub kennung: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TypZeile {
    pub id: i64,
    pub name: String,
    /// Kennung der gewählten Art; leer = keine Zuordnung.
    pub art: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AbgeholtZeile {
    pub titel: String,
    /// „30.11.2026 um 14:05“
    pub wann: String,
    /// Klartext, z. B. „in den Eingang aufgenommen“.
    pub ergebnis: String,
    /// `gut`, `neutral` oder `achtung`.
    pub ton: &'static str,
    /// Dokument im Eingang (für den Sprung dorthin).
    pub dokument_id: Option<i64>,
}

/// Alles für den Reiter „Paperless“ und die Zeile im Eingang – fertige Texte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PaperlessAnsicht {
    pub nur_lesen: bool,
    pub aktiv: bool,
    pub adresse: String,
    pub token_eingetragen: bool,
    pub abstand_minuten: String,
    pub melden_nach_tagen: String,
    /// Kurz für die Pille: „aus“, „verbunden“, „nicht erreichbar“ …
    pub zustand: String,
    /// `gut`, `neutral` oder `achtung`.
    pub ton: &'static str,
    /// Ein bis zwei Sätze zum Stand: zuletzt erreicht, nächster Versuch.
    pub stand: String,
    /// Ab wann abgeholt wird; fehlt, solange ausgeschaltet.
    pub seit: Option<String>,
    /// Deutlicher Hinweis bei unverschlüsselter Adresse im Heimnetz.
    pub hinweis_adresse: Option<String>,
    /// z. B. „12 Dokumente abgeholt.“
    pub zusammenfassung: String,
    /// „Jetzt nachsehen“ ist möglich (eingeschaltet, Adresse und Token da).
    pub bereit: bool,
    pub typen: Vec<TypZeile>,
    pub arten: Vec<ArtWahl>,
    /// Die zuletzt abgeholten Dokumente, neueste zuerst.
    pub letzte: Vec<AbgeholtZeile>,
}

fn naechster_text(naechster: OffsetDateTime, jetzt: OffsetDateTime) -> String {
    if naechster <= jetzt {
        "Nächster Versuch: gleich.".into()
    } else if lokal(naechster).date() == lokal(jetzt).date() {
        format!("Nächster Versuch gegen {}.", uhrzeit_ortszeit(naechster))
    } else {
        format!("Nächster Versuch am {}.", zeit_text(naechster))
    }
}

pub fn ansicht(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<PaperlessAnsicht> {
    let aktiv = ist_aktiv(h)?;
    let adresse = einstellungen::lesen(h, "paperless.adresse")?;
    let token_eingetragen = !einstellungen::lesen(h, "paperless.token")?.is_empty();
    let stand = stand_lesen(h)?;
    let abstand = zahl(h, "paperless.abstand_minuten")?.max(1);
    let melden_nach = zahl(h, "paperless.melden_nach_tagen")?;
    let bereit = aktiv && !adresse.is_empty() && token_eingetragen;
    let naechster = stand
        .zuletzt_versucht
        .map(|t| naechster_text(t + Duration::minutes(abstand), jetzt))
        .unwrap_or_else(|| "Der erste Versuch folgt gleich.".into());
    let erreicht_text = stand
        .zuletzt_erreicht
        .map(|t| format!("Zuletzt erreicht am {}.", zeit_text(t)));

    let (zustand, ton, stand_text) = if !aktiv {
        (
            "aus",
            "neutral",
            "Das Abholen ist ausgeschaltet. Es wird nichts aus Paperless geholt.".to_string(),
        )
    } else if !bereit {
        (
            "Angaben fehlen",
            "achtung",
            if adresse.is_empty() {
                "Es fehlt noch die Adresse von Paperless.".to_string()
            } else {
                "Es fehlt noch das Token.".to_string()
            },
        )
    } else if !stand.letzter_fehler.is_empty() {
        let lange = stand
            .zuletzt_erreicht
            .or(stand.eingeschaltet_seit)
            .is_some_and(|t| (lokal(jetzt).date() - lokal(t).date()).whole_days() >= melden_nach);
        (
            "nicht erreichbar",
            if lange { "achtung" } else { "neutral" },
            format!(
                "{} {} {naechster} Was inzwischen dazukommt, wird nachgeholt.",
                stand.letzter_fehler,
                erreicht_text.unwrap_or_else(|| "Bisher noch nie erreicht.".into())
            ),
        )
    } else if let Some(erreicht) = erreicht_text.filter(|_| stand.zuletzt_versucht.is_some()) {
        ("verbunden", "gut", format!("{erreicht} {naechster}"))
    } else {
        ("wartet", "neutral", naechster)
    };

    let abgeholt: i64 = h.conn.query_row(
        "SELECT COUNT(*) FROM paperless_dokument WHERE ergebnis IN ('neu', 'neue_fassung')",
        [],
        |r| r.get(0),
    )?;
    let zusammenfassung = if abgeholt == 0 {
        "Noch nichts abgeholt.".to_string()
    } else {
        format!("{} abgeholt.", anzahl_dokumente(abgeholt as usize))
    };

    let typen = h
        .conn
        .prepare("SELECT paperless_id, name, art FROM paperless_typ ORDER BY name COLLATE NOCASE")?
        .query_map([], |r| {
            Ok(TypZeile {
                id: r.get(0)?,
                name: r.get(1)?,
                art: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let letzte = h
        .conn
        .prepare(
            "SELECT titel, abgeholt, ergebnis, hinweis, dokument_id FROM paperless_dokument
             ORDER BY id DESC LIMIT 8",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<i64>>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(titel, wann, ergebnis, hinweis, dokument_id)| {
            let (text, ton) = match ergebnis.as_str() {
                "neu" => ("in den Eingang aufgenommen".to_string(), "gut"),
                "neue_fassung" => ("neue Fassung in den Eingang aufgenommen".to_string(), "gut"),
                "unveraendert" => (
                    "nur Angaben geändert, Datei unverändert".to_string(),
                    "neutral",
                ),
                "schon_da" => ("war schon im Eingang".to_string(), "neutral"),
                _ => (format!("nicht aufgenommen: {hinweis}"), "achtung"),
            };
            AbgeholtZeile {
                titel,
                wann: zeit_lesen(&wann).map(zeit_text).unwrap_or(wann),
                ergebnis: text,
                ton,
                dokument_id,
            }
        })
        .collect();

    Ok(PaperlessAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        aktiv,
        hinweis_adresse: netz::adresse_pruefen(&adresse)
            .ok()
            .filter(|a| a.unverschluesselt)
            .map(|_| netz::HINWEIS_UNVERSCHLUESSELT.to_string()),
        adresse,
        token_eingetragen,
        abstand_minuten: abstand.to_string(),
        melden_nach_tagen: melden_nach.to_string(),
        zustand: zustand.into(),
        ton,
        stand: stand_text,
        seit: stand.eingeschaltet_seit.filter(|_| aktiv).map(|t| {
            format!(
                "Abgeholt wird, was seit dem {} in Paperless dazugekommen ist. Älteres bleibt dort.",
                zeit_text(t)
            )
        }),
        zusammenfassung,
        bereit,
        typen,
        arten: DOKUMENTARTEN
            .iter()
            .map(|(k, t)| ArtWahl {
                kennung: (*k).into(),
                text: (*t).into(),
            })
            .collect(),
        letzte,
    })
}
