//! U3 · Beobachteter Ordner: neue Dateien (z. B. Fotos vom Handy über OneDrive, Dropbox oder einen
//! Netzwerkordner) regelmäßig nur lesend in den Eingang übernehmen. Siehe docs/PLAN-SCHRITT-5.md.
//!
//! **Nur lesen.** Im beobachteten Ordner wird nie etwas angelegt, geändert, verschoben, umbenannt
//! oder gelöscht. Alle Zugriffe auf das Dateisystem stehen in [`blick`]; was schon übernommen
//! wurde, merkt sich allein die Haushaltsdatei (Tabelle `ordner_datei`).
//!
//! **Ablauf in drei Teilen**, damit ein langsames oder hängendes Laufwerk nie unter der Sperre
//! des Haushalts gelesen wird (wie bei Paperless):
//! 1. [`auftrag`] liest kurz aus dem Haushalt, was zu tun ist (Ordner, Stand, schon Bekanntes).
//! 2. [`nachsehen`] sieht in den Ordner und liest die neuen Dateien – ohne Haushalt, darf dauern.
//! 3. [`eintragen`] schreibt das Ergebnis kurz in den Haushalt (über `eingang::aufnehmen_mit`).
//!
//! Übernommen wird nur, was **nach dem Einschalten** dazukam (Änderungszeit der Datei ab dem
//! Zeitpunkt des Einschaltens) – oder auf Wunsch einmalig auch das, was schon da lag. Jede
//! Fassung einer Datei (Pfad, Größe, Änderungszeit; dazu die Prüfsumme) wird genau einmal
//! gelesen; eine geänderte Datei kommt als neue Fassung erneut in den Eingang. Dateien, die gerade
//! noch geschrieben werden, folgen beim nächsten Blick. Ist der Ordner nicht erreichbar (z. B.
//! Netzlaufwerk aus), ist das kein Fehler: Es wird später nachgeholt, und erst nach der
//! eingestellten Zeit erscheint eine Aufgabe.

mod blick;
// Schritt 10 · V: Cloud-Ordner erkennen und den Bon-Ordner einrichten („Bons vom Handy“).
// Die einzige Stelle, die einen Ordner anlegt – auf Klick, genau einen leeren Unterordner.
pub mod cloud;

use crate::aufgaben::{self, Antwort, Aufgabe, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::eingang::{self, DOKUMENTARTEN, Mitgegeben};
use crate::sperre::{uhrzeit_ortszeit, zeit_lesen, zeit_schreiben};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use time::{Duration, OffsetDateTime};

/// So viele Dateien höchstens je Durchgang (sie liegen dabei im Arbeitsspeicher); der Rest folgt
/// gleich im nächsten Durchgang.
const JE_DURCHGANG: usize = 20;
/// Zusammen höchstens so viele Bytes je Durchgang.
const BYTES_JE_DURCHGANG: u64 = 120 * 1024 * 1024;
/// Pause zwischen den zwei Blicken auf eine neue Datei: Hat sich in dieser Zeit Größe oder
/// Änderungszeit bewegt, wird sie gerade noch geschrieben.
const PAUSE_ZWISCHEN_BLICKEN: std::time::Duration = std::time::Duration::from_secs(2);
/// Manche Laufwerke runden die Änderungszeit (FAT: auf zwei Sekunden). Eine Datei, die im
/// Augenblick des Einschaltens abgelegt wird, soll deshalb nicht durchfallen.
const RUNDUNG_NS: i128 = 2_000_000_000;
const QUELLE: &str = "ordner";
const ART_NICHT_ERREICHBAR: &str = "ordner.nicht_erreichbar";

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

fn ja(h: &Haushalt, schluessel: &str) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, schluessel)? == "ja")
}

fn ist_aktiv(h: &Haushalt) -> Ergebnis<bool> {
    ja(h, "ordner.aktiv")
}

fn anzahl_dateien(n: usize) -> String {
    if n == 1 {
        "1 Datei".into()
    } else {
        format!("{n} Dateien")
    }
}

/// Die erlaubten Dateitypen als Aufzählung für die Oberfläche: „PDF, JPG, … und TXT“.
fn dateitypen_text() -> String {
    let gross: Vec<String> = blick::ENDUNGEN.iter().map(|e| e.to_uppercase()).collect();
    match gross.split_last() {
        Some((letzte, davor)) if !davor.is_empty() => {
            format!("{} und {letzte}", davor.join(", "))
        }
        _ => gross.join(""),
    }
}

#[derive(Default)]
struct Stand {
    eingeschaltet_seit: Option<OffsetDateTime>,
    zuletzt_erreicht: Option<OffsetDateTime>,
    zuletzt_versucht: Option<OffsetDateTime>,
    letzter_fehler: String,
    vorhandene: bool,
    mehr: bool,
}

fn stand_lesen(h: &Haushalt) -> Ergebnis<Stand> {
    Ok(h.conn
        .query_row(
            "SELECT eingeschaltet_seit, zuletzt_erreicht, zuletzt_versucht, letzter_fehler,
                    vorhandene, mehr
             FROM ordner_stand WHERE id = 1",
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
                    vorhandene: r.get(4)?,
                    mehr: r.get(5)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

fn stand_anlegen(h: &Haushalt) -> Ergebnis<()> {
    h.conn
        .execute("INSERT OR IGNORE INTO ordner_stand(id) VALUES (1)", [])?;
    Ok(())
}

/// Merkt den Zeitpunkt des Einschaltens: Ab jetzt zählt, was im Ordner dazukommt.
fn neu_beginnen(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<()> {
    stand_anlegen(h)?;
    h.conn.execute(
        "UPDATE ordner_stand SET eingeschaltet_seit = ?1, zuletzt_versucht = NULL,
         letzter_fehler = '', vorhandene = 0, mehr = 0 WHERE id = 1",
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

/// Prüft die Schreibweise eines Ordners und räumt sie auf (Anführungszeichen aus „Als Pfad
/// kopieren“, Trennzeichen am Ende). Ob es den Ordner gibt, zeigt erst der Blick hinein – hier
/// wird das Dateisystem bewusst nicht gefragt (ein Netzlaufwerk kann hängen).
/// Unabhängig vom Betriebssystem gilt als voller Pfad: `C:\…`, `\\Rechner\Freigabe\…` oder `/…`.
pub fn pfad_pruefen(wert: &str) -> Result<String, String> {
    let mut w = wert.trim();
    if w.len() >= 2 && w.starts_with('"') && w.ends_with('"') {
        w = w[1..w.len() - 1].trim();
    }
    if w.is_empty() {
        return Ok(String::new());
    }
    if w.chars().any(char::is_control) || w.chars().count() > 1000 {
        return Err("Diesen Ordner kann das Programm nicht verwenden.".into());
    }
    let b = w.as_bytes();
    let laufwerk = b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b[2] == b'\\' || b[2] == b'/');
    if !(laufwerk || w.starts_with("\\\\") || w.starts_with('/')) {
        return Err(
            "Bitte den vollen Pfad des Ordners angeben, so wie er im Explorer oben in der Adresszeile steht (zum Beispiel C:\\Users\\…\\OneDrive\\Bilder)."
                .into(),
        );
    }
    let kleinste = if laufwerk { 3 } else { 1 };
    let mut ende = w.len();
    while ende > kleinste && (b[ende - 1] == b'\\' || b[ende - 1] == b'/') {
        ende -= 1;
    }
    Ok(w[..ende].to_string())
}

/// Setzt eine Einstellung `ordner.…` (geprüft). Dabei wird der Ordner selbst nicht angefasst.
pub fn einstellung_setzen(
    h: &Haushalt,
    schluessel: &str,
    wert: &str,
    jetzt: OffsetDateTime,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    let wert = wert.trim();
    match schluessel {
        "ordner.aktiv" if wert == "ja" || wert == "nein" => {
            let war_aktiv = ist_aktiv(h)?;
            einstellungen::setzen(h, schluessel, wert)?;
            if wert == "ja" && !war_aktiv {
                neu_beginnen(h, jetzt)?;
            }
        }
        "ordner.pfad" => {
            let neu = pfad_pruefen(wert).map_err(Fehler::Ungueltig)?;
            let alt = einstellungen::lesen(h, schluessel)?;
            einstellungen::setzen(h, schluessel, &neu)?;
            if alt != neu {
                // Ein anderer Ordner: von vorn beginnen – auch dort nur, was ab jetzt dazukommt.
                stand_anlegen(h)?;
                h.conn.execute(
                    "UPDATE ordner_stand SET zuletzt_erreicht = NULL, zuletzt_versucht = NULL,
                     letzter_fehler = '', vorhandene = 0, mehr = 0 WHERE id = 1",
                    [],
                )?;
                if ist_aktiv(h)? {
                    neu_beginnen(h, jetzt)?;
                }
            }
        }
        "ordner.unterordner" if wert == "ja" || wert == "nein" => {
            einstellungen::setzen(h, schluessel, wert)?
        }
        "ordner.art" => {
            if !wert.is_empty() && !DOKUMENTARTEN.iter().any(|(k, _)| *k == wert) {
                return Err(Fehler::Ungueltig("Diese Art gibt es nicht.".into()));
            }
            einstellungen::setzen(h, schluessel, wert)?
        }
        "ordner.abstand_minuten" => einstellungen::setzen(
            h,
            schluessel,
            &ganze_zahl(wert, 1, 1440, "Abstand in Minuten")?,
        )?,
        "ordner.melden_nach_tagen" => {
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

/// „Auch vorhandene übernehmen“: merkt vor, dass der nächste Blick einmalig auch die Dateien
/// mitnimmt, die schon vor dem Einschalten im Ordner lagen. Danach gilt wieder nur Neues.
pub fn vorhandene_vormerken(h: &Haushalt) -> Ergebnis<()> {
    h.schreibbar()?;
    if !ist_aktiv(h)? || einstellungen::lesen(h, "ordner.pfad")?.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte zuerst den Ordner wählen und das Beobachten einschalten.".into(),
        ));
    }
    stand_anlegen(h)?;
    h.conn
        .execute("UPDATE ordner_stand SET vorhandene = 1 WHERE id = 1", [])?;
    Ok(())
}

// ── Nachsehen in drei Teilen ─────────────────────────────────────────────────

/// Was nachzusehen ist.
#[derive(Clone, Debug)]
pub struct Auftrag {
    /// Für welchen Haushalt (Datei) der Auftrag gilt; `eintragen` prüft das.
    fuer: PathBuf,
    ordner: String,
    /// Zeitpunkt des Einschaltens.
    seit: OffsetDateTime,
    unterordner: bool,
    /// Einmalig auch, was schon vor dem Einschalten da lag.
    vorhandene: bool,
    /// Schon bekannte Fassungen: (Pfad im Ordner, Größe, Änderungszeit).
    bekannt: HashSet<(String, u64, i64)>,
}

/// Teil 1: Liest aus dem Haushalt, ob und was jetzt nachzusehen ist. `None`, wenn nichts zu tun
/// ist (ausgeschaltet, kein Ordner gewählt, nur zum Ansehen geöffnet oder der Abstand ist noch
/// nicht um). Mit `sofort` zählt der Abstand nicht („Jetzt nachsehen“).
pub fn auftrag(h: &Haushalt, jetzt: OffsetDateTime, sofort: bool) -> Ergebnis<Option<Auftrag>> {
    if h.ist_nur_lesend() || !ist_aktiv(h)? {
        return Ok(None);
    }
    let ordner = einstellungen::lesen(h, "ordner.pfad")?;
    if ordner.is_empty() {
        return Ok(None);
    }
    let mut stand = stand_lesen(h)?;
    if stand.eingeschaltet_seit.is_none() {
        // Eingeschaltet, ohne dass der Zeitpunkt gemerkt wurde (Einstellung auf anderem Weg
        // gesetzt): Dann gilt jetzt – nie rückwirkend alles übernehmen.
        neu_beginnen(h, jetzt)?;
        stand = stand_lesen(h)?;
    }
    let Some(seit) = stand.eingeschaltet_seit else {
        return Ok(None);
    };
    if !sofort
        && !stand.mehr
        && let Some(versucht) = stand.zuletzt_versucht
        && jetzt < versucht + Duration::minutes(zahl(h, "ordner.abstand_minuten")?.max(1))
        // Eine verstellte Uhr (letzter Blick „in der Zukunft“) hält das Nachsehen nicht auf.
        && versucht <= jetzt + Duration::minutes(1)
    {
        return Ok(None);
    }
    let bekannt = h
        .conn
        .prepare("SELECT pfad, groesse, geaendert_ns FROM ordner_datei WHERE ordner = ?1")?
        .query_map(params![ordner], |r| {
            Ok((r.get(0)?, r.get::<_, i64>(1)? as u64, r.get(2)?))
        })?
        .collect::<Result<HashSet<(String, u64, i64)>, _>>()?;
    Ok(Some(Auftrag {
        fuer: h.speicherort().to_path_buf(),
        ordner,
        seit,
        unterordner: ja(h, "ordner.unterordner")?,
        vorhandene: stand.vorhandene,
        bekannt,
    }))
}

/// Eine gelesene Datei, noch nicht im Haushalt.
#[derive(Clone)] // für den Vorabruf der KI (mehrere Durchgänge)
pub struct Gelesen {
    /// Pfad im Ordner, Teile getrennt mit „/“.
    pub pfad: String,
    pub groesse: u64,
    pub geaendert_ns: i64,
    pub inhalt: Vec<u8>,
}

/// Eine Datei, die nicht in den Eingang kann (z. B. zu groß) – wird vermerkt und in dieser
/// Fassung nicht erneut versucht.
#[derive(Clone)] // für den Vorabruf der KI (mehrere Durchgänge)
pub struct Uebergangen {
    pub pfad: String,
    pub groesse: u64,
    pub geaendert_ns: i64,
    pub grund: String,
}

/// Teil 2 liefert das: was im Ordner lag.
#[derive(Clone)] // für den Vorabruf der KI (mehrere Durchgänge)
pub struct Fund {
    fuer: PathBuf,
    ordner: String,
    seit: OffsetDateTime,
    vorhandene: bool,
    /// Der Ordner ließ sich auflisten.
    pub erreicht: bool,
    /// Fertiger Satz, falls der Ordner nicht erreichbar war.
    pub fehler: Option<String>,
    pub dateien: Vec<Gelesen>,
    pub uebergangen: Vec<Uebergangen>,
    /// So viele Dateien werden gerade noch geschrieben oder ließen sich noch nicht lesen;
    /// sie folgen beim nächsten Blick.
    pub spaeter: usize,
    /// Es liegt noch mehr da: gleich noch einmal nachsehen.
    pub mehr: bool,
}

fn dateiname(pfad: &str) -> &str {
    pfad.rsplit('/').next().unwrap_or(pfad)
}

/// Teil 2: Sieht in den Ordner und liest die neuen Dateien (nur lesend). Braucht keinen Haushalt
/// und darf dauern. Ein nicht erreichbarer Ordner ist kein Fehler – er steht als Satz im [`Fund`].
pub fn nachsehen(a: &Auftrag) -> Fund {
    nachsehen_mit(a, || std::thread::sleep(PAUSE_ZWISCHEN_BLICKEN))
}

/// Wie [`nachsehen`]; `zwischen` läuft zwischen dem ersten und dem zweiten Blick auf neue Dateien
/// (im Programm eine kurze Pause, in Tests z. B. „die Datei wächst weiter“).
pub fn nachsehen_mit(a: &Auftrag, zwischen: impl FnOnce()) -> Fund {
    let mut fund = Fund {
        fuer: a.fuer.clone(),
        ordner: a.ordner.clone(),
        seit: a.seit,
        vorhandene: a.vorhandene,
        erreicht: false,
        fehler: None,
        dateien: Vec::new(),
        uebergangen: Vec::new(),
        spaeter: 0,
        mehr: false,
    };
    let Ok(mut gefunden) = blick::auflisten(Path::new(&a.ordner), a.unterordner) else {
        fund.fehler = Some(format!(
            "Der Ordner „{}“ ist gerade nicht erreichbar.",
            a.ordner
        ));
        return fund;
    };
    fund.erreicht = true;
    // Älteste zuerst, damit bei vielen Dateien nichts verhungert.
    gefunden.sort_by(|x, y| (x.geaendert_ns, &x.pfad).cmp(&(y.geaendert_ns, &y.pfad)));
    let ab = a.seit.unix_timestamp_nanos() - RUNDUNG_NS;
    let mut kandidaten = Vec::new();
    let mut bytes = 0u64;
    for g in gefunden {
        if a.bekannt
            .contains(&(g.pfad.clone(), g.groesse, g.geaendert_ns))
            || !(a.vorhandene || i128::from(g.geaendert_ns) >= ab)
        {
            continue;
        }
        if g.groesse == 0 {
            // Eben erst angelegt und noch leer: beim nächsten Blick.
            fund.spaeter += 1;
        } else if g.groesse > eingang::HOECHSTGROESSE {
            fund.uebergangen.push(Uebergangen {
                grund: format!(
                    "„{}“ ist größer als 50 MB und wurde nicht aufgenommen.",
                    dateiname(&g.pfad)
                ),
                pfad: g.pfad,
                groesse: g.groesse,
                geaendert_ns: g.geaendert_ns,
            });
        } else if kandidaten.len() >= JE_DURCHGANG || bytes >= BYTES_JE_DURCHGANG {
            fund.mehr = true;
        } else {
            bytes += g.groesse;
            kandidaten.push(g);
        }
    }
    if kandidaten.is_empty() {
        return fund;
    }
    zwischen();
    for g in kandidaten {
        let gleich = |p: &Path| blick::angaben(p) == Some((g.groesse, g.geaendert_ns));
        // Zweiter Blick: Hat sich die Datei bewegt, wird sie noch geschrieben.
        let inhalt = gleich(&g.voll)
            .then(|| blick::lesen(&g.voll, g.groesse))
            .flatten()
            .filter(|i| i.len() as u64 == g.groesse)
            // Und nach dem Lesen noch einmal: unverändert geblieben?
            .filter(|_| gleich(&g.voll));
        match inhalt {
            Some(inhalt) => fund.dateien.push(Gelesen {
                pfad: g.pfad,
                groesse: g.groesse,
                geaendert_ns: g.geaendert_ns,
                inhalt,
            }),
            None => fund.spaeter += 1,
        }
    }
    fund
}

/// Was ein Durchgang gebracht hat – mit fertigem Satz.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Bericht {
    /// Neu in den Eingang gekommen (auch neue Fassungen).
    pub neu: usize,
    /// Es liegt noch mehr im Ordner; der Rest folgt gleich.
    pub mehr: bool,
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
}

fn pruefsumme(inhalt: &[u8]) -> String {
    Sha256::digest(inhalt)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Teil 3: Trägt das Gefundene in den Haushalt ein (kurz, ohne Zugriff auf den Ordner).
///
/// Passt der Fund nicht mehr zum Haushalt (anderer Haushalt geöffnet, anderer Ordner gewählt,
/// inzwischen aus- oder neu eingeschaltet), wird er verworfen.
pub fn eintragen(h: &Haushalt, fund: Fund, jetzt: OffsetDateTime) -> Ergebnis<Bericht> {
    let stand = stand_lesen(h)?;
    if h.ist_nur_lesend()
        || fund.fuer != h.speicherort()
        || !ist_aktiv(h)?
        || stand.eingeschaltet_seit != Some(fund.seit)
        || einstellungen::lesen(h, "ordner.pfad")? != fund.ordner
    {
        return Ok(Bericht {
            text: "Nichts eingetragen: Die Einstellungen haben sich inzwischen geändert.".into(),
            ton: "info",
            ..Bericht::default()
        });
    }
    let schritt = h.schritt()?;
    let art = Some(einstellungen::lesen(h, "ordner.art")?).filter(|a| !a.is_empty());
    let zeit = zeit_schreiben(jetzt);
    let mut neu = 0usize;
    let mut schon_da = 0usize;
    for d in &fund.dateien {
        let bekannt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM ordner_datei
             WHERE ordner = ?1 AND pfad = ?2 AND groesse = ?3 AND geaendert_ns = ?4)",
            params![fund.ordner, d.pfad, d.groesse as i64, d.geaendert_ns],
            |r| r.get(0),
        )?;
        if bekannt {
            continue;
        }
        let summe = pruefsumme(&d.inhalt);
        // Frühere Fassungen derselben Datei (gleicher Pfad im selben Ordner).
        let frueher: Vec<(String, Option<i64>)> = h
            .conn
            .prepare(
                "SELECT pruefsumme, dokument_id FROM ordner_datei
                 WHERE ordner = ?1 AND pfad = ?2 AND ergebnis <> 'fehler' ORDER BY id DESC",
            )?
            .query_map(params![fund.ordner, d.pfad], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let (ergebnis, dokument_id, hinweis) =
            if let Some((_, dok)) = frueher.iter().find(|(p, _)| *p == summe) {
                // Nur die Änderungszeit ist neu (z. B. neu synchronisiert): derselbe Inhalt.
                ("unveraendert", *dok, String::new())
            } else {
                let mit = Mitgegeben {
                    quelle: QUELLE.into(),
                    text: None,
                    art: art.clone(),
                };
                match eingang::aufnehmen_mit(h, &d.inhalt, dateiname(&d.pfad), jetzt, &mit) {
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
            "INSERT INTO ordner_datei(ordner, pfad, groesse, geaendert_ns, pruefsumme, dokument_id,
                                      ergebnis, hinweis, aufgenommen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                fund.ordner,
                d.pfad,
                d.groesse as i64,
                d.geaendert_ns,
                summe,
                dokument_id,
                ergebnis,
                hinweis,
                zeit
            ],
        )?;
    }
    for u in &fund.uebergangen {
        h.conn.execute(
            "INSERT OR IGNORE INTO ordner_datei(ordner, pfad, groesse, geaendert_ns, ergebnis,
                                                hinweis, aufgenommen)
             VALUES (?1, ?2, ?3, ?4, 'fehler', ?5, ?6)",
            params![
                fund.ordner,
                u.pfad,
                u.groesse as i64,
                u.geaendert_ns,
                u.grund,
                zeit
            ],
        )?;
    }
    stand_anlegen(h)?;
    // „Auch vorhandene“ gilt einmalig: erledigt, sobald ein Blick mit diesem Wunsch alles
    // mitgenommen hat. Wurde der Wunsch erst nach diesem Blick vorgemerkt, bleibt er stehen.
    let vorhandene_erledigt = fund.erreicht && fund.vorhandene && !fund.mehr;
    h.conn.execute(
        "UPDATE ordner_stand SET zuletzt_versucht = ?1,
         zuletzt_erreicht = CASE WHEN ?2 THEN ?1 ELSE zuletzt_erreicht END,
         letzter_fehler = ?3, mehr = ?4,
         vorhandene = CASE WHEN ?5 THEN 0 ELSE vorhandene END WHERE id = 1",
        params![
            zeit,
            fund.erreicht,
            fund.fehler.clone().unwrap_or_default(),
            fund.mehr,
            vorhandene_erledigt
        ],
    )?;
    if neu > 0 {
        h.protokollieren(
            Quelle::Automatik,
            "ordner",
            &format!(
                "{} aus dem beobachteten Ordner übernommen",
                anzahl_dateien(neu)
            ),
        )?;
    }
    aufgaben_aktualisieren(h, lokal(jetzt).date())?;
    schritt.commit()?;

    let nicht_moeglich = fund.uebergangen.len();
    let mut text = match (&fund.fehler, neu) {
        (Some(f), _) => format!("{f} Was inzwischen dazukommt, wird später nachgeholt."),
        (None, 0) if schon_da > 0 => format!(
            "Nichts Neues: {} schon im Eingang.",
            if schon_da == 1 {
                "1 Datei aus dem Ordner war".to_string()
            } else {
                format!("{schon_da} Dateien aus dem Ordner waren")
            }
        ),
        (None, 0) => "Nichts Neues im Ordner.".to_string(),
        (None, n) => format!(
            "{} aus dem Ordner in den Eingang übernommen.",
            anzahl_dateien(n)
        ),
    };
    if fund.spaeter > 0 {
        text.push_str(&format!(
            " {} noch geschrieben und {} beim nächsten Blick.",
            if fund.spaeter == 1 {
                "1 Datei wird gerade".to_string()
            } else {
                format!("{} Dateien werden gerade", fund.spaeter)
            },
            if fund.spaeter == 1 { "folgt" } else { "folgen" }
        ));
    }
    if nicht_moeglich > 0 {
        text.push_str(&format!(
            " {} zu groß (über 50 MB) und {} im Ordner.",
            if nicht_moeglich == 1 {
                "1 Datei ist".to_string()
            } else {
                format!("{nicht_moeglich} Dateien sind")
            },
            if nicht_moeglich == 1 {
                "bleibt"
            } else {
                "bleiben"
            }
        ));
    }
    Ok(Bericht {
        neu,
        mehr: fund.mehr,
        text,
        ton: if fund.fehler.is_none() && neu > 0 {
            "gut"
        } else {
            "info"
        },
    })
}

/// Alle drei Teile hintereinander – für Tests und Werkzeuge, ohne Pause zwischen den Blicken.
/// Im Programmfenster werden die Teile einzeln aufgerufen, damit der Ordner nicht unter der
/// Sperre des Haushalts gelesen wird.
pub fn jetzt_nachsehen(
    h: &Haushalt,
    jetzt: OffsetDateTime,
    sofort: bool,
) -> Ergebnis<Option<Bericht>> {
    match auftrag(h, jetzt, sofort)? {
        Some(a) => Ok(Some(eintragen(h, nachsehen_mit(&a, || ()), jetzt)?)),
        None => Ok(None),
    }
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

/// Meldet „Der beobachtete Ordner ist nicht erreichbar“ in „Zu erledigen“ – aber erst, wenn seit
/// dem letzten gelungenen Blick so viele Tage vergangen sind wie eingestellt (Standard 3; der
/// Stichtag zählt mit). Ist der Ordner wieder da oder das Beobachten aus, verschwindet die
/// Aufgabe von selbst.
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
    if (heute - tag).whole_days() < zahl(h, "ordner.melden_nach_tagen")? {
        return offene_aufgaben_schliessen(h, None);
    }
    let schluessel = format!("ordner:nicht_erreichbar:{}", datum::iso(tag));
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
            "Der beobachtete Ordner ist seit dem {} nicht erreichbar",
            datum::anzeigen(tag)
        )
    } else {
        "Der beobachtete Ordner wurde noch nie erreicht".to_string()
    };
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel,
            art: ART_NICHT_ERREICHBAR,
            titel: &titel,
            text: &format!(
                "{} Neue Dateien werden nachgeholt, sobald der Ordner wieder da ist. Bitte prüfen, ob das Laufwerk verbunden ist und der Ordner noch so heißt (System › Anbindungen › Ordner).",
                stand.letzter_fehler
            ),
            wichtig: false,
            faellig: None,
            bezug: None,
            antworten: vec![Antwort {
                kennung: "ausschalten".into(),
                text: "Beobachten ausschalten".into(),
            }],
        },
        wieder_oeffnen,
    )?;
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "ordner.…").
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    if aufgabe.art == ART_NICHT_ERREICHBAR && antwort == Some("ausschalten") {
        einstellungen::setzen(h, "ordner.aktiv", "nein")?;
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
pub struct DateiZeile {
    /// Pfad im Ordner, z. B. „2026-11/IMG_0412.jpg“.
    pub name: String,
    /// „30.11.2026 um 14:05“
    pub wann: String,
    /// Klartext, z. B. „in den Eingang aufgenommen“.
    pub ergebnis: String,
    /// `gut`, `neutral` oder `achtung`.
    pub ton: &'static str,
    /// Dokument im Eingang (für den Sprung dorthin).
    pub dokument_id: Option<i64>,
}

/// Alles für den Reiter „Ordner“ und die Zeile im Eingang – fertige Texte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OrdnerAnsicht {
    pub nur_lesen: bool,
    pub aktiv: bool,
    /// Der gewählte Ordner; leer, solange keiner gewählt ist.
    pub pfad: String,
    pub abstand_minuten: String,
    pub unterordner: bool,
    /// Kennung der Art für alle Dateien; leer = der Eingang erkennt die Art selbst.
    pub art: String,
    pub arten: Vec<ArtWahl>,
    pub melden_nach_tagen: String,
    /// „PDF, JPG, … und TXT“
    pub dateitypen: String,
    /// Kurz für die Pille: „aus“, „beobachtet“, „nicht erreichbar“ …
    pub zustand: String,
    /// `gut`, `neutral` oder `achtung`.
    pub ton: &'static str,
    /// Ein bis zwei Sätze zum Stand: zuletzt erreicht, nächster Blick.
    pub stand: String,
    /// Ab wann übernommen wird; fehlt, solange ausgeschaltet.
    pub seit: Option<String>,
    /// „Auch vorhandene übernehmen“ ist vorgemerkt und läuft noch.
    pub vorhandene_vorgemerkt: bool,
    /// z. B. „12 Dateien übernommen.“
    pub zusammenfassung: String,
    /// „Jetzt nachsehen“ ist möglich (eingeschaltet und ein Ordner gewählt).
    pub bereit: bool,
    /// Die zuletzt gelesenen Dateien, neueste zuerst.
    pub letzte: Vec<DateiZeile>,
}

fn naechster_text(naechster: OffsetDateTime, jetzt: OffsetDateTime) -> String {
    if naechster <= jetzt {
        "Nächster Blick: gleich.".into()
    } else if lokal(naechster).date() == lokal(jetzt).date() {
        format!("Nächster Blick gegen {}.", uhrzeit_ortszeit(naechster))
    } else {
        format!("Nächster Blick am {}.", zeit_text(naechster))
    }
}

pub fn ansicht(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<OrdnerAnsicht> {
    let aktiv = ist_aktiv(h)?;
    let pfad = einstellungen::lesen(h, "ordner.pfad")?;
    let stand = stand_lesen(h)?;
    let abstand = zahl(h, "ordner.abstand_minuten")?.max(1);
    let melden_nach = zahl(h, "ordner.melden_nach_tagen")?;
    let bereit = aktiv && !pfad.is_empty();
    let naechster = match stand.zuletzt_versucht {
        _ if stand.mehr => "Es liegt noch mehr im Ordner; der Rest folgt gleich.".to_string(),
        Some(t) => naechster_text(t + Duration::minutes(abstand), jetzt),
        None => "Der erste Blick folgt gleich.".to_string(),
    };
    let erreicht_text = stand
        .zuletzt_erreicht
        .map(|t| format!("Zuletzt erreicht am {}.", zeit_text(t)));

    let (zustand, ton, stand_text) = if !aktiv {
        (
            "aus",
            "neutral",
            "Das Beobachten ist ausgeschaltet. Es wird nichts aus einem Ordner übernommen."
                .to_string(),
        )
    } else if !bereit {
        (
            "Ordner fehlt",
            "achtung",
            "Es ist noch kein Ordner gewählt.".to_string(),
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
    } else if let Some(t) = stand
        .zuletzt_erreicht
        .filter(|_| stand.zuletzt_versucht.is_some())
    {
        (
            "beobachtet",
            "gut",
            format!("Zuletzt nachgesehen am {}. {naechster}", zeit_text(t)),
        )
    } else {
        ("wartet", "neutral", naechster)
    };

    let uebernommen: i64 = h.conn.query_row(
        "SELECT COUNT(*) FROM ordner_datei WHERE ergebnis IN ('neu', 'neue_fassung')",
        [],
        |r| r.get(0),
    )?;
    let zusammenfassung = if uebernommen == 0 {
        "Noch nichts übernommen.".to_string()
    } else {
        format!("{} übernommen.", anzahl_dateien(uebernommen as usize))
    };

    let letzte = h
        .conn
        .prepare(
            "SELECT pfad, aufgenommen, ergebnis, hinweis, dokument_id FROM ordner_datei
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
        .map(|(name, wann, ergebnis, hinweis, dokument_id)| {
            let (text, ton) = match ergebnis.as_str() {
                "neu" => ("in den Eingang aufgenommen".to_string(), "gut"),
                "neue_fassung" => (
                    "geändert – neue Fassung in den Eingang aufgenommen".to_string(),
                    "gut",
                ),
                "unveraendert" => (
                    "nur die Änderungszeit ist neu, Inhalt unverändert".to_string(),
                    "neutral",
                ),
                "schon_da" => ("war schon im Eingang".to_string(), "neutral"),
                _ => (format!("nicht aufgenommen: {hinweis}"), "achtung"),
            };
            DateiZeile {
                name,
                wann: zeit_lesen(&wann).map(zeit_text).unwrap_or(wann),
                ergebnis: text,
                ton,
                dokument_id,
            }
        })
        .collect();

    Ok(OrdnerAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        aktiv,
        pfad,
        abstand_minuten: abstand.to_string(),
        unterordner: ja(h, "ordner.unterordner")?,
        art: einstellungen::lesen(h, "ordner.art")?,
        arten: DOKUMENTARTEN
            .iter()
            .map(|(k, t)| ArtWahl {
                kennung: (*k).into(),
                text: (*t).into(),
            })
            .collect(),
        melden_nach_tagen: melden_nach.to_string(),
        dateitypen: dateitypen_text(),
        zustand: zustand.into(),
        ton,
        stand: stand_text,
        seit: stand.eingeschaltet_seit.filter(|_| aktiv).map(|t| {
            if stand.vorhandene {
                "Vorgemerkt: Beim nächsten Blick kommen einmalig auch die Dateien in den Eingang, die schon im Ordner liegen.".to_string()
            } else {
                format!(
                    "Übernommen wird, was seit dem {} im Ordner neu abgelegt oder geändert wurde. Älteres bleibt unberührt liegen.",
                    zeit_text(t)
                )
            }
        }),
        vorhandene_vorgemerkt: aktiv && stand.vorhandene,
        zusammenfassung,
        bereit,
        letzte,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pfad_schreibweise() {
        assert_eq!(pfad_pruefen("  ").unwrap(), "");
        assert_eq!(
            pfad_pruefen("\"C:\\Users\\Lena\\OneDrive\\Bilder\\\"").unwrap(),
            "C:\\Users\\Lena\\OneDrive\\Bilder"
        );
        assert_eq!(pfad_pruefen("D:\\").unwrap(), "D:\\");
        assert_eq!(pfad_pruefen("\\\\nas\\scans\\").unwrap(), "\\\\nas\\scans");
        assert_eq!(pfad_pruefen("/home/tom/scans/").unwrap(), "/home/tom/scans");
        assert_eq!(pfad_pruefen("/").unwrap(), "/");
        assert!(pfad_pruefen("Bilder\\Kamera").is_err());
        assert!(pfad_pruefen("C:Bilder").is_err());
        assert!(pfad_pruefen("C:\\Bil\u{7}der").is_err());
    }

    #[test]
    fn dateitypen_als_satzteil() {
        assert_eq!(
            dateitypen_text(),
            "PDF, JPG, JPEG, PNG, CSV, XLSX, XML und TXT"
        );
    }
}
