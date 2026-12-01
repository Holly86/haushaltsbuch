//! S4 · Bankzugang über einen PSD2-Dienst (je Konto einschaltbar, standardmäßig aus).
//! Siehe docs/PLAN-SCHRITT-3.md.
//!
//! Der Dienst ist **Enable Banking**: Dort kann eine Privatperson selbst eine Anwendung
//! registrieren und die eigenen Konten freischalten. Kennung und privaten Schlüssel dieser
//! Anwendung trägt jeder Nutzer selbst ein; im Code steht nichts davon.
//!
//! **Nur lesend:** Zustimmung holen, Kontostand und Umsätze lesen. Zahlungen kann dieses Modul
//! nicht auslösen (siehe [`dienst`]).
//!
//! Wie bei Paperless läuft das Netzwerk nie unter der Sperre des Haushalts – jeder Schritt hat
//! drei Teile: Auftrag lesen (`…_auftrag`), mit dem Dienst sprechen (ohne Haushalt), eintragen.
//!
//! Ablauf für ein Konto:
//! 1. Einschalten ([`einschalten`]) und Bank nennen ([`bank_setzen`]).
//! 2. Zustimmung: [`zustimmung_auftrag`] → [`zustimmung_beginnen`] → [`zustimmung_eintragen`];
//!    der Mensch öffnet die Adresse der Bank im Browser, stimmt dort zu und fügt die Adresse ein,
//!    auf der er danach landet (oder nur den Code daraus).
//! 3. Code tauschen: [`code_auftrag`] → [`sitzung_holen`] → [`sitzung_eintragen`].
//! 4. Abrufen: [`abruf_auftrag`] → [`abrufen`] → [`abruf_eintragen`] (bucht über
//!    `auszug::buchen` mit Herkunft „abruf“).

pub mod dienst;

use crate::aufgaben::{self, Aufgabe, Bezug, NeueAufgabe};
use crate::auszug::{self, Auszug, HerkunftArt, Herkunftsangabe, KontoHinweis};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::sperre::{zeit_lesen, zeit_schreiben};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use dienst::{Sitzung, Zugangsdaten};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::path::PathBuf;
use time::{Duration, OffsetDateTime};

const ART_ABLAUF: &str = "psd2.zustimmung_ablauf";
/// Beim ersten Abruf höchstens so weit zurück (Banken geben meist 90 Tage heraus).
const ERSTER_ABRUF_TAGE: i64 = 90;
/// Jeder weitere Abruf greift so viele Tage zurück, damit nachträglich Gebuchtes nicht fehlt.
const UEBERLAPPUNG_TAGE: i64 = 10;

fn lokal(t: OffsetDateTime) -> OffsetDateTime {
    time::UtcOffset::current_local_offset()
        .map(|o| t.to_offset(o))
        .unwrap_or(t)
}

fn zahl(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    let d = einstellungen::definition(schluessel)?;
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse()
        .unwrap_or_else(|_| d.standard.parse().unwrap_or(0)))
}

struct Konto {
    name: String,
    iban: Option<String>,
    waehrung: String,
    zugang: String,
    anfangsdatum: Tag,
}

fn konto_lesen(h: &Haushalt, konto_id: i64) -> Ergebnis<Konto> {
    h.conn
        .query_row(
            "SELECT name, iban, waehrung, zugang, anfangsdatum FROM konto WHERE id = ?1",
            params![konto_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?
        .map(|(name, iban, waehrung, zugang, anfang)| Konto {
            name,
            iban: iban
                .map(|i| auszug::iban_normal(&i))
                .filter(|i| !i.is_empty()),
            waehrung,
            zugang,
            anfangsdatum: datum::lesen(&anfang).unwrap_or(Tag::MIN),
        })
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gibt es nicht mehr.".into()))
}

#[derive(Default)]
struct Zeile {
    zugang_vorher: String,
    bank: String,
    land: String,
    vorgang: Option<String>,
    zustimmung_adresse: Option<String>,
    sitzung: Option<String>,
    konto_kennung: Option<String>,
    gueltig_bis: Option<Tag>,
    zuletzt_abgerufen: Option<OffsetDateTime>,
    abgerufen_bis: Option<Tag>,
    saldo: Option<Cent>,
    saldo_tag: Option<Tag>,
    letzter_text: String,
}

fn zeile_lesen(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Zeile>> {
    Ok(h.conn
        .query_row(
            "SELECT zugang_vorher, bank, land, vorgang, zustimmung_adresse, sitzung, konto_kennung,
                    gueltig_bis, zuletzt_abgerufen, abgerufen_bis, saldo_cent, saldo_tag, letzter_text
             FROM psd2_zugang WHERE konto_id = ?1",
            params![konto_id],
            |r| {
                let tag = |i: usize| -> rusqlite::Result<Option<Tag>> {
                    Ok(r.get::<_, Option<String>>(i)?
                        .and_then(|t| datum::lesen(&t)))
                };
                Ok(Zeile {
                    zugang_vorher: r.get(0)?,
                    bank: r.get(1)?,
                    land: r.get(2)?,
                    vorgang: r.get(3)?,
                    zustimmung_adresse: r.get(4)?,
                    sitzung: r.get(5)?,
                    konto_kennung: r.get(6)?,
                    gueltig_bis: tag(7)?,
                    zuletzt_abgerufen: r
                        .get::<_, Option<String>>(8)?
                        .and_then(|t| zeit_lesen(&t)),
                    abgerufen_bis: tag(9)?,
                    saldo: r.get::<_, Option<i64>>(10)?.map(Cent::new),
                    saldo_tag: tag(11)?,
                    letzter_text: r.get(12)?,
                })
            },
        )
        .optional()?)
}

fn zeile_noetig(h: &Haushalt, konto_id: i64) -> Ergebnis<Zeile> {
    zeile_lesen(h, konto_id)?
        .ok_or_else(|| Fehler::Ungueltig("PSD2 ist für dieses Konto nicht eingeschaltet.".into()))
}

// ── Einstellungen des Dienstes (gelten für alle Konten) ──────────────────────

fn zugangsdaten(h: &Haushalt) -> Ergebnis<Result<Zugangsdaten, String>> {
    let adresse = einstellungen::lesen(h, "psd2.adresse")?;
    let anwendung = einstellungen::lesen(h, "psd2.anwendung")?;
    let schluessel_pem = einstellungen::lesen(h, "psd2.schluessel")?;
    if anwendung.is_empty() || schluessel_pem.is_empty() {
        return Ok(Err(
            "Bitte zuerst die Kennung und den Schlüssel Ihrer Anwendung beim PSD2-Dienst eintragen."
                .into(),
        ));
    }
    Ok(Ok(Zugangsdaten {
        adresse,
        anwendung,
        schluessel_pem,
    }))
}

/// Setzt eine Einstellung `psd2.…` (geprüft). Kennung und Schlüssel kommen nie zurück.
pub fn einstellung_setzen(h: &Haushalt, schluessel: &str, wert: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let ganze = |von: i64, bis: i64, was: &str| -> Ergebnis<String> {
        match wert.trim().parse::<i64>() {
            Ok(z) if (von..=bis).contains(&z) => Ok(z.to_string()),
            _ => Err(Fehler::Ungueltig(format!(
                "{was}: Bitte eine ganze Zahl von {von} bis {bis} eingeben."
            ))),
        }
    };
    let neu = match schluessel {
        "psd2.adresse" => dienst::adresse_pruefen(wert).map_err(Fehler::Ungueltig)?,
        "psd2.anwendung" => {
            let w = wert.trim();
            if w.chars().count() > 200
                || !w
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(Fehler::Ungueltig(
                    "Die Kennung der Anwendung besteht nur aus Buchstaben, Ziffern und Bindestrichen."
                        .into(),
                ));
            }
            w.to_string()
        }
        "psd2.schluessel" => {
            let w = wert.trim();
            if !w.is_empty() {
                dienst::schluessel_pruefen(w).map_err(Fehler::Ungueltig)?;
            }
            w.to_string()
        }
        "psd2.rueckkehr_adresse" => {
            let w = wert.trim();
            let gut = w.is_empty()
                || ((w.starts_with("https://")
                    || w.starts_with("http://localhost")
                    || w.starts_with("http://127.0.0.1"))
                    && w.len() <= 300
                    && !w.chars().any(|c| c.is_whitespace() || c.is_control()));
            if !gut {
                return Err(Fehler::Ungueltig(
                    "Die Rückkehr-Adresse muss mit https:// beginnen – genau so, wie sie beim Dienst hinterlegt ist.".into(),
                ));
            }
            w.to_string()
        }
        "psd2.gueltigkeit_tage" => ganze(1, 180, "Gültigkeit in Tagen")?,
        "psd2.erinnern_tage_vorher" => ganze(0, 60, "Tage vor Ablauf")?,
        _ => {
            return Err(Fehler::Ungueltig(
                "Diese Einstellung gibt es hier nicht.".into(),
            ));
        }
    };
    einstellungen::setzen(h, schluessel, &neu)?;
    aufgaben_aktualisieren(h, crate::plan::heute(h))
}

// ── Ein- und Ausschalten ─────────────────────────────────────────────────────

/// Schaltet PSD2 für ein Konto ein. Es wird noch nichts abgerufen – erst nach der Zustimmung.
pub fn einschalten(h: &Haushalt, konto_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let konto = konto_lesen(h, konto_id)?;
    if zeile_lesen(h, konto_id)?.is_some() {
        return Ok(());
    }
    let schritt = h.schritt()?;
    let vorher = if konto.zugang == "psd2" {
        "von_hand"
    } else {
        konto.zugang.as_str()
    };
    h.conn.execute(
        "INSERT INTO psd2_zugang(konto_id, zugang_vorher) VALUES (?1, ?2)",
        params![konto_id, vorher],
    )?;
    h.conn.execute(
        "UPDATE konto SET zugang = 'psd2' WHERE id = ?1",
        params![konto_id],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "psd2",
        &format!("PSD2 für „{}“ eingeschaltet", konto.name),
    )?;
    schritt.commit()
}

/// Schaltet PSD2 für ein Konto aus: Sitzung und Stand werden gelöscht, der frühere Zugang des
/// Kontos gilt wieder. Gebuchte Umsätze bleiben.
pub fn ausschalten(h: &Haushalt, konto_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let konto = konto_lesen(h, konto_id)?;
    let Some(zeile) = zeile_lesen(h, konto_id)? else {
        return Ok(());
    };
    let schritt = h.schritt()?;
    h.conn.execute(
        "DELETE FROM psd2_zugang WHERE konto_id = ?1",
        params![konto_id],
    )?;
    h.conn.execute(
        "UPDATE konto SET zugang = ?2 WHERE id = ?1 AND zugang = 'psd2'",
        params![konto_id, zeile.zugang_vorher],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "psd2",
        &format!("PSD2 für „{}“ ausgeschaltet", konto.name),
    )?;
    aufgaben_aktualisieren(h, crate::plan::heute(h))?;
    schritt.commit()
}

/// Merkt, wie die Bank beim Dienst heißt, und das Land (zwei Buchstaben, z. B. „DE“).
pub fn bank_setzen(h: &Haushalt, konto_id: i64, bank: &str, land: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    zeile_noetig(h, konto_id)?;
    let bank = bank.trim();
    let land = land.trim().to_uppercase();
    if bank.is_empty() || bank.chars().count() > 120 || bank.chars().any(char::is_control) {
        return Err(Fehler::Ungueltig(
            "Bitte den Namen der Bank so eintragen, wie ihn der Dienst führt.".into(),
        ));
    }
    if land.len() != 2 || !land.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(Fehler::Ungueltig(
            "Das Land besteht aus zwei Buchstaben, z. B. DE.".into(),
        ));
    }
    h.conn.execute(
        "UPDATE psd2_zugang SET bank = ?2, land = ?3 WHERE konto_id = ?1",
        params![konto_id, bank, land],
    )?;
    Ok(())
}

// ── Zustimmung ───────────────────────────────────────────────────────────────

/// Auftrag „Zustimmung beginnen“. Bewusst ohne `Debug`: enthält den Schlüssel.
pub struct ZustimmungAuftrag {
    fuer: PathBuf,
    konto_id: i64,
    zugang: Zugangsdaten,
    bank: String,
    land: String,
    rueckkehr: String,
    gueltig_bis: OffsetDateTime,
    jetzt: OffsetDateTime,
}

pub fn zustimmung_auftrag(
    h: &Haushalt,
    konto_id: i64,
    jetzt: OffsetDateTime,
) -> Ergebnis<ZustimmungAuftrag> {
    h.schreibbar()?;
    let zeile = zeile_noetig(h, konto_id)?;
    let zugang = zugangsdaten(h)?.map_err(Fehler::Ungueltig)?;
    let rueckkehr = einstellungen::lesen(h, "psd2.rueckkehr_adresse")?;
    if rueckkehr.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte zuerst die Rückkehr-Adresse eintragen, die beim Dienst für Ihre Anwendung hinterlegt ist.".into(),
        ));
    }
    if zeile.bank.is_empty() {
        return Err(Fehler::Ungueltig("Bitte zuerst die Bank eintragen.".into()));
    }
    Ok(ZustimmungAuftrag {
        fuer: h.speicherort().to_path_buf(),
        konto_id,
        zugang,
        bank: zeile.bank,
        land: zeile.land,
        rueckkehr,
        gueltig_bis: jetzt + Duration::days(zahl(h, "psd2.gueltigkeit_tage")?.clamp(1, 180)),
        jetzt,
    })
}

/// Der Dienst hat eine Adresse der Bank genannt.
pub struct Begonnen {
    fuer: PathBuf,
    konto_id: i64,
    vorgang: String,
    /// Diese Adresse öffnet der Mensch im Browser.
    pub adresse: String,
}

/// Spricht mit dem Dienst (ohne Haushalt). Fehler sind fertige Sätze.
pub fn zustimmung_beginnen(a: &ZustimmungAuftrag) -> Result<Begonnen, String> {
    let vorgang = dienst::vorgang_neu()?;
    let adresse = dienst::zustimmung_beginnen(
        &a.zugang,
        &a.bank,
        &a.land,
        a.gueltig_bis,
        &a.rueckkehr,
        &vorgang,
        a.jetzt,
    )?;
    Ok(Begonnen {
        fuer: a.fuer.clone(),
        konto_id: a.konto_id,
        vorgang,
        adresse,
    })
}

pub fn zustimmung_eintragen(h: &Haushalt, b: &Begonnen) -> Ergebnis<()> {
    h.schreibbar()?;
    if b.fuer != h.speicherort() {
        return Ok(());
    }
    h.conn.execute(
        "UPDATE psd2_zugang SET vorgang = ?2, zustimmung_adresse = ?3 WHERE konto_id = ?1",
        params![b.konto_id, b.vorgang, b.adresse],
    )?;
    Ok(())
}

/// Auftrag „Code gegen Sitzung tauschen“. Bewusst ohne `Debug`.
pub struct CodeAuftrag {
    fuer: PathBuf,
    konto_id: i64,
    zugang: Zugangsdaten,
    code: String,
    jetzt: OffsetDateTime,
}

/// Holt eine Angabe (`code`, `state`, `error`) aus einer eingefügten Adresse.
fn aus_adresse(eingabe: &str, name: &str) -> Option<String> {
    let abfrage = eingabe.split_once('?')?.1;
    let abfrage = abfrage.split('#').next().unwrap_or_default();
    abfrage.split('&').find_map(|teil| {
        let (n, w) = teil.split_once('=')?;
        (n == name).then(|| prozent_lesen(w))
    })
}

fn prozent_lesen(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut aus = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%' && i + 2 < bytes.len())
            .then(|| std::str::from_utf8(&bytes[i + 1..i + 3]).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(b) => {
                aus.push(b);
                i += 3;
            }
            None => {
                aus.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&aus).into_owned()
}

/// Nimmt die eingefügte Rückkehr-Adresse (oder nur den Code) entgegen und prüft, ob sie zum
/// begonnenen Vorgang gehört.
pub fn code_auftrag(
    h: &Haushalt,
    konto_id: i64,
    eingabe: &str,
    jetzt: OffsetDateTime,
) -> Ergebnis<CodeAuftrag> {
    h.schreibbar()?;
    let zeile = zeile_noetig(h, konto_id)?;
    let zugang = zugangsdaten(h)?.map_err(Fehler::Ungueltig)?;
    let Some(vorgang) = zeile.vorgang else {
        return Err(Fehler::Ungueltig(
            "Für dieses Konto läuft gerade keine Zustimmung. Bitte zuerst „Zustimmung bei der Bank beginnen“.".into(),
        ));
    };
    let eingabe = eingabe.trim();
    let code = if eingabe.contains('?') {
        if aus_adresse(eingabe, "error").is_some() {
            return Err(Fehler::Ungueltig(
                "Die Bank hat die Zustimmung nicht erteilt (abgebrochen oder abgelehnt). Bitte die Zustimmung neu beginnen.".into(),
            ));
        }
        if aus_adresse(eingabe, "state").is_some_and(|s| s != vorgang) {
            return Err(Fehler::Ungueltig(
                "Diese Adresse gehört zu einem anderen Vorgang. Bitte die Zustimmung neu beginnen und die Adresse einfügen, auf der Sie danach landen.".into(),
            ));
        }
        aus_adresse(eingabe, "code").unwrap_or_default()
    } else {
        eingabe.to_string()
    };
    if code.is_empty()
        || code.len() > 2000
        || code.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(Fehler::Ungueltig(
            "Darin steht kein Code. Bitte die ganze Adresse einfügen, auf der Sie nach der Zustimmung gelandet sind.".into(),
        ));
    }
    Ok(CodeAuftrag {
        fuer: h.speicherort().to_path_buf(),
        konto_id,
        zugang,
        code,
        jetzt,
    })
}

/// Die Sitzung vom Dienst, noch nicht im Haushalt.
pub struct Geholt {
    fuer: PathBuf,
    konto_id: i64,
    sitzung: Sitzung,
    jetzt: OffsetDateTime,
}

/// Spricht mit dem Dienst (ohne Haushalt).
pub fn sitzung_holen(a: &CodeAuftrag) -> Result<Geholt, String> {
    Ok(Geholt {
        fuer: a.fuer.clone(),
        konto_id: a.konto_id,
        sitzung: dienst::sitzung_holen(&a.zugang, &a.code, a.jetzt)?,
        jetzt: a.jetzt,
    })
}

/// Trägt die Sitzung ein. Das freigegebene Konto wird über die IBAN gefunden; hat das Konto hier
/// keine IBAN und hat die Bank genau ein Konto freigegeben, gilt dieses.
pub fn sitzung_eintragen(h: &Haushalt, g: &Geholt) -> Ergebnis<String> {
    h.schreibbar()?;
    if g.fuer != h.speicherort() {
        return Err(Fehler::Ungueltig(
            "Inzwischen ist ein anderer Haushalt geöffnet. Es wurde nichts eingetragen.".into(),
        ));
    }
    zeile_noetig(h, g.konto_id)?;
    let konto = konto_lesen(h, g.konto_id)?;
    let passend = match &konto.iban {
        Some(iban) => g
            .sitzung
            .konten
            .iter()
            .find(|k| k.iban.as_deref() == Some(iban.as_str())),
        None if g.sitzung.konten.len() == 1 => g.sitzung.konten.first(),
        None => None,
    };
    let Some(passend) = passend else {
        return Err(Fehler::Ungueltig(if konto.iban.is_some() {
            format!(
                "Die Bank hat „{}“ nicht freigegeben: Unter den freigegebenen Konten ist keines mit dieser IBAN. Bitte bei der Zustimmung dieses Konto auswählen.",
                konto.name
            )
        } else {
            format!(
                "Die Bank hat mehrere Konten freigegeben, und „{}“ hat hier keine IBAN. Bitte die IBAN beim Konto eintragen und die Zustimmung wiederholen.",
                konto.name
            )
        }));
    };
    let tage = zahl(h, "psd2.gueltigkeit_tage")?.clamp(1, 180);
    let gueltig_bis = lokal(
        g.sitzung
            .gueltig_bis
            .unwrap_or(g.jetzt + Duration::days(tage)),
    )
    .date();
    let schritt = h.schritt()?;
    h.conn.execute(
        "UPDATE psd2_zugang SET vorgang = NULL, zustimmung_adresse = NULL, sitzung = ?2,
         konto_kennung = ?3, gueltig_bis = ?4, letzter_text = '' WHERE konto_id = ?1",
        params![
            g.konto_id,
            g.sitzung.kennung,
            passend.kennung,
            datum::iso(gueltig_bis)
        ],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "psd2",
        &format!(
            "Zustimmung der Bank für „{}“ eingetragen, gültig bis {}",
            konto.name,
            datum::anzeigen(gueltig_bis)
        ),
    )?;
    aufgaben_aktualisieren(h, lokal(g.jetzt).date())?;
    schritt.commit()?;
    Ok(format!(
        "Die Bank hat zugestimmt. Die Zustimmung gilt bis zum {}. Jetzt lassen sich Umsätze abrufen.",
        datum::anzeigen(gueltig_bis)
    ))
}

// ── T4: PSD2-Konten in der Karte „Umsätze abrufen“ (Eingang) ─────────────────

/// Ein Konto mit eingeschaltetem PSD2-Dienst, wie es die Karte „Umsätze abrufen“ zeigt.
/// Abgerufen wird dort; im Seitenpanel des Kontos steht nur die Einrichtung.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AbrufKonto {
    pub konto_id: i64,
    pub name: String,
    /// z. B. „Beispielbank · über PSD2-Dienst“
    pub unter: String,
    /// Kurz für die Pille, z. B. „verbunden“ oder „Zustimmung abgelaufen“.
    pub zustand: String,
    /// `gut`, `neutral` oder `achtung`.
    pub ton: &'static str,
    /// „Zuletzt abgerufen am …“ oder was noch fehlt.
    pub zuletzt: String,
    /// Fertiger Satz zum Kontostand laut Bank beim letzten Abruf, mit Vergleich.
    pub saldo_satz: Option<String>,
    pub saldo_stimmt: Option<bool>,
    /// Der Abruf ist möglich. Sonst führt „→“ zur Einrichtung im Konto.
    pub abrufbar: bool,
}

/// Alle aktiven Konten mit eingeschaltetem PSD2-Dienst, in Kontenreihenfolge.
pub fn abruf_konten(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<AbrufKonto>> {
    let ids: Vec<(i64, String, String)> = h
        .conn
        .prepare(
            "SELECT k.id, k.name, k.bank FROM konto k JOIN psd2_zugang z ON z.konto_id = k.id
             WHERE k.aktiv = 1 ORDER BY k.sortierung, k.id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut konten = Vec::new();
    for (konto_id, name, bank) in ids {
        let a = ansicht(h, konto_id, heute)?;
        let bank = if a.bank.is_empty() {
            bank
        } else {
            a.bank.clone()
        };
        let saldo_satz = a.saldo.as_ref().map(|s| match &s.hinweis {
            None => format!(
                "{}: {} – stimmt mit dem Haushaltsbuch überein.",
                s.titel, s.betrag.text
            ),
            Some(_) => {
                let gerechnet = s.gerechnet.as_deref().unwrap_or("einem anderen Stand");
                format!(
                    "{}: {}, im Haushaltsbuch {gerechnet}.",
                    s.titel, s.betrag.text
                )
            }
        });
        konten.push(AbrufKonto {
            konto_id,
            name,
            unter: [bank.as_str(), "über PSD2-Dienst"]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            zustand: a.zustand.clone(),
            ton: a.ton,
            zuletzt: match (&a.zuletzt, a.schritt) {
                (Some(z), _) => z.clone(),
                (None, "verbunden") => "Noch nie abgerufen".into(),
                (None, "abgelaufen") => a.stand.clone(),
                _ => "Die Einrichtung im Konto ist noch nicht abgeschlossen.".into(),
            },
            saldo_stimmt: a.saldo.as_ref().map(|s| s.hinweis.is_none()),
            saldo_satz,
            abrufbar: a.abrufbar,
        });
    }
    Ok(konten)
}

// ── Abrufen ──────────────────────────────────────────────────────────────────

/// Auftrag „Umsätze und Kontostand abrufen“. Bewusst ohne `Debug`.
pub struct AbrufAuftrag {
    fuer: PathBuf,
    konto_id: i64,
    zugang: Zugangsdaten,
    konto_kennung: String,
    waehrung: String,
    von: Tag,
    bis: Tag,
    jetzt: OffsetDateTime,
}

pub fn abruf_auftrag(
    h: &Haushalt,
    konto_id: i64,
    heute: Tag,
    jetzt: OffsetDateTime,
) -> Ergebnis<AbrufAuftrag> {
    h.schreibbar()?;
    let zeile = zeile_noetig(h, konto_id)?;
    let konto = konto_lesen(h, konto_id)?;
    let zugang = zugangsdaten(h)?.map_err(Fehler::Ungueltig)?;
    let (Some(_), Some(konto_kennung), Some(gueltig_bis)) =
        (zeile.sitzung, zeile.konto_kennung, zeile.gueltig_bis)
    else {
        return Err(Fehler::Ungueltig(
            "Für dieses Konto fehlt noch die Zustimmung der Bank.".into(),
        ));
    };
    if heute > gueltig_bis {
        return Err(Fehler::Ungueltig(format!(
            "Die Zustimmung der Bank ist am {} abgelaufen. Bitte die Zustimmung erneuern.",
            datum::anzeigen(gueltig_bis)
        )));
    }
    // Der Anfangssaldo gilt am Ende des Anfangstags: Umsätze zählen ab dem Tag danach.
    let fruehestens = konto.anfangsdatum.next_day().unwrap_or(konto.anfangsdatum);
    let von = match zeile.abgerufen_bis {
        Some(bis) => bis - Duration::days(UEBERLAPPUNG_TAGE),
        None => heute - Duration::days(ERSTER_ABRUF_TAGE),
    }
    .max(fruehestens)
    .min(heute);
    Ok(AbrufAuftrag {
        fuer: h.speicherort().to_path_buf(),
        konto_id,
        zugang,
        konto_kennung,
        waehrung: konto.waehrung,
        von,
        bis: heute,
        jetzt,
    })
}

/// Was der Dienst geliefert hat, noch nicht im Haushalt.
pub struct Abgerufen {
    fuer: PathBuf,
    konto_id: i64,
    von: Tag,
    bis: Tag,
    waehrung: String,
    umsaetze: dienst::Umsaetze,
    saldo: Option<dienst::Saldo>,
    jetzt: OffsetDateTime,
}

/// Spricht mit dem Dienst (ohne Haushalt): Umsätze, dann Kontostand.
pub fn abrufen(a: &AbrufAuftrag) -> Result<Abgerufen, String> {
    let umsaetze = dienst::umsaetze(
        &a.zugang,
        &a.konto_kennung,
        a.von,
        a.bis,
        &a.waehrung,
        a.jetzt,
    )?;
    // Der Kontostand ist eine Zugabe: Gibt die Bank ihn nicht heraus, zählen trotzdem die Umsätze.
    let saldo = dienst::saldo(&a.zugang, &a.konto_kennung, a.jetzt)
        .ok()
        .flatten()
        .filter(|s| s.waehrung == a.waehrung);
    Ok(Abgerufen {
        fuer: a.fuer.clone(),
        konto_id: a.konto_id,
        von: a.von,
        bis: a.bis,
        waehrung: a.waehrung.clone(),
        umsaetze,
        saldo,
        jetzt: a.jetzt,
    })
}

/// Bucht das Abgerufene über `auszug::buchen` (Herkunft „abruf“). Was schon da ist – aus einem
/// früheren Abruf, einem Export oder einem Kontoauszug –, wird nicht doppelt gebucht.
pub fn abruf_eintragen(h: &Haushalt, a: Abgerufen) -> Ergebnis<String> {
    h.schreibbar()?;
    if a.fuer != h.speicherort() {
        return Err(Fehler::Ungueltig(
            "Inzwischen ist ein anderer Haushalt geöffnet. Es wurde nichts gebucht.".into(),
        ));
    }
    zeile_noetig(h, a.konto_id)?;
    let konto = konto_lesen(h, a.konto_id)?;
    let schritt = h.schritt()?;
    // Umsätze vor dem Anfangsdatum des Kontos stecken schon im Anfangssaldo.
    let (umsaetze, davor): (Vec<_>, Vec<_>) = a
        .umsaetze
        .umsaetze
        .into_iter()
        .partition(|u| u.datum > konto.anfangsdatum);
    let bis = umsaetze
        .iter()
        .map(|u| u.datum)
        .max()
        .unwrap_or(a.bis)
        .max(a.bis);
    let bericht = auszug::buchen(
        h,
        a.konto_id,
        &Auszug {
            konto: KontoHinweis {
                iban: konto.iban.clone(),
                sonstiges: None,
            },
            von: Some(a.von),
            bis,
            // Der Abruf belegt keinen Monatsabschluss: Der Kontoauszug bleibt der Nachweis.
            anfangssaldo: None,
            endsaldo: None,
            waehrung: a.waehrung.clone(),
            umsaetze,
        },
        &Herkunftsangabe {
            art: HerkunftArt::Abruf,
            bezeichnung: &format!(
                "Abruf {} über PSD2-Dienst, {} bis {}",
                konto.name,
                datum::anzeigen(a.von),
                datum::anzeigen(a.bis)
            ),
            format: "psd2",
            dokument_id: None,
            datei_hash: None,
        },
    )?;
    let mut text = match (bericht.neu, bericht.schon_vorhanden) {
        (0, 0) => "Keine Umsätze in diesem Zeitraum.".to_string(),
        (0, v) => format!(
            "Nichts Neues: {v} {} schon vorhanden.",
            wort(v, "Umsatz war", "Umsätze waren")
        ),
        (n, 0) => format!("{n} {} gebucht.", wort(n, "neuer Umsatz", "neue Umsätze")),
        (n, v) => format!(
            "{n} {} gebucht, {v} schon vorhanden.",
            wort(n, "neuer Umsatz", "neue Umsätze")
        ),
    };
    let ausgelassen = a.umsaetze.uebersprungen;
    if ausgelassen > 0 {
        text.push_str(&format!(
            " {ausgelassen} {} nicht sicher lesbar (ohne Datum, ohne Betrag oder in anderer Währung) und {} ausgelassen – bitte mit dem Kontoauszug vergleichen.",
            wort(ausgelassen, "Eintrag war", "Einträge waren"),
            if ausgelassen == 1 { "wurde" } else { "wurden" }
        ));
    }
    if !davor.is_empty() {
        text.push_str(&format!(
            " {} vor dem Anfangsdatum des Kontos {} nicht gebucht (im Anfangssaldo enthalten).",
            davor.len(),
            if davor.len() == 1 { "wurde" } else { "wurden" }
        ));
    }
    h.conn.execute(
        "UPDATE psd2_zugang SET zuletzt_abgerufen = ?2, abgerufen_bis = ?3,
         saldo_cent = ?4, saldo_tag = ?5, letzter_text = ?6 WHERE konto_id = ?1",
        params![
            a.konto_id,
            zeit_schreiben(a.jetzt),
            datum::iso(a.bis),
            a.saldo.as_ref().map(|s| s.betrag.als_cent()),
            a.saldo.as_ref().map(|s| datum::iso(s.tag.unwrap_or(a.bis))),
            text
        ],
    )?;
    schritt.commit()?;
    Ok(text)
}

fn wort<'a>(n: usize, eins: &'a str, viele: &'a str) -> &'a str {
    if n == 1 { eins } else { viele }
}

// ── Aufgaben ─────────────────────────────────────────────────────────────────

/// Erinnert in „Zu erledigen“ vor Ablauf der Zustimmung (Standard 14 Tage vorher, der Stichtag
/// zählt mit) und danach, bis sie erneuert oder PSD2 für das Konto ausgeschaltet ist.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let vorher = zahl(h, "psd2.erinnern_tage_vorher")?;
    let zugaenge: Vec<(i64, String, String)> = h
        .conn
        .prepare(
            "SELECT p.konto_id, k.name, p.gueltig_bis FROM psd2_zugang p
             JOIN konto k ON k.id = p.konto_id
             WHERE p.sitzung IS NOT NULL AND p.gueltig_bis IS NOT NULL",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut gueltige = Vec::new();
    for (konto_id, name, bis_text) in zugaenge {
        let Some(bis) = datum::lesen(&bis_text) else {
            continue;
        };
        if (bis - heute).whole_days() > vorher {
            continue;
        }
        let schluessel = format!("psd2:ablauf:{konto_id}:{bis_text}");
        let abgelaufen = heute > bis;
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &schluessel,
                art: ART_ABLAUF,
                titel: &if abgelaufen {
                    format!(
                        "Zustimmung der Bank für „{name}“ ist am {} abgelaufen",
                        datum::anzeigen(bis)
                    )
                } else {
                    format!(
                        "Zustimmung der Bank für „{name}“ läuft am {} ab",
                        datum::anzeigen(bis)
                    )
                },
                text: "Ohne gültige Zustimmung lassen sich über den PSD2-Dienst keine Umsätze abrufen. Erneuern: Einstellungen › Konten und Banken, Konto öffnen, Abschnitt „PSD2-Dienst“.",
                wichtig: false,
                faellig: Some(bis),
                bezug: Some(Bezug {
                    art: "konto".into(),
                    id: konto_id,
                }),
                antworten: Vec::new(),
            },
            false,
        )?;
        gueltige.push(schluessel);
    }
    let offene: Vec<String> = h
        .conn
        .prepare("SELECT schluessel FROM aufgabe WHERE art = ?1 AND status = 'offen'")?
        .query_map(params![ART_ABLAUF], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for s in offene.iter().filter(|s| !gueltige.contains(s)) {
        aufgaben::erledigen_per_schluessel(h, s, Quelle::Automatik)?;
    }
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "psd2.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

// ── Ansicht ──────────────────────────────────────────────────────────────────

/// Die Angaben zum Dienst (gelten für alle Konten). Kennung und Schlüssel nur als „eingetragen“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DienstAnsicht {
    pub adresse: String,
    pub anwendung_eingetragen: bool,
    pub schluessel_eingetragen: bool,
    pub rueckkehr_adresse: String,
    pub gueltigkeit_tage: String,
    /// Kennung, Schlüssel und Rückkehr-Adresse sind da.
    pub vollstaendig: bool,
}

/// Der Kontostand laut Bank beim letzten Abruf.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BankSaldo {
    /// Für `data-kennzahl`.
    pub schluessel: String,
    pub betrag: BetragAnzeige,
    /// z. B. „Kontostand laut Bank am 30.11.2026“
    pub titel: String,
    /// Steht da, wenn das Programm für diesen Tag einen anderen Stand rechnet.
    pub hinweis: Option<String>,
    /// T4: der Stand, den das Programm für diesen Tag rechnet (fertiger Text), wenn er abweicht.
    pub gerechnet: Option<String>,
}

/// Alles für den Abschnitt „PSD2-Dienst“ im Seitenpanel eines Kontos – fertige Texte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Psd2Ansicht {
    pub konto_id: i64,
    pub nur_lesen: bool,
    pub eingeschaltet: bool,
    /// `aus`, `dienst_fehlt`, `bank_fehlt`, `zustimmung_fehlt`, `wartet_auf_code`, `verbunden`
    /// oder `abgelaufen` – entscheidet, welcher Schritt gezeigt wird.
    pub schritt: &'static str,
    /// Kurz für die Pille.
    pub zustand: String,
    /// `gut`, `neutral` oder `achtung`.
    pub ton: &'static str,
    /// Ein bis zwei Sätze: was als Nächstes zu tun ist.
    pub stand: String,
    pub dienst: DienstAnsicht,
    pub bank: String,
    pub land: String,
    /// Adresse der Bank für die laufende Zustimmung (im Browser öffnen).
    pub zustimmung_adresse: Option<String>,
    /// z. B. „Zustimmung gültig bis 28.02.2027 (noch 90 Tage).“
    pub gueltig: Option<String>,
    /// z. B. „Zuletzt abgerufen am 30.11.2026: 3 neue Umsätze gebucht.“
    pub zuletzt: Option<String>,
    pub saldo: Option<BankSaldo>,
    /// „Jetzt abrufen“ ist möglich.
    pub abrufbar: bool,
}

pub fn ansicht(h: &Haushalt, konto_id: i64, heute: Tag) -> Ergebnis<Psd2Ansicht> {
    let konto = konto_lesen(h, konto_id)?;
    let zeile = zeile_lesen(h, konto_id)?;
    let anwendung_eingetragen = !einstellungen::lesen(h, "psd2.anwendung")?.is_empty();
    let schluessel_eingetragen = !einstellungen::lesen(h, "psd2.schluessel")?.is_empty();
    let rueckkehr_adresse = einstellungen::lesen(h, "psd2.rueckkehr_adresse")?;
    let dienst = DienstAnsicht {
        adresse: einstellungen::lesen(h, "psd2.adresse")?,
        vollstaendig: anwendung_eingetragen
            && schluessel_eingetragen
            && !rueckkehr_adresse.is_empty(),
        anwendung_eingetragen,
        schluessel_eingetragen,
        rueckkehr_adresse,
        gueltigkeit_tage: zahl(h, "psd2.gueltigkeit_tage")?.to_string(),
    };
    let eingeschaltet = zeile.is_some();
    let z = zeile.unwrap_or_default();
    let verbunden = z.sitzung.is_some() && z.konto_kennung.is_some();
    let abgelaufen = verbunden && z.gueltig_bis.is_none_or(|bis| heute > bis);

    let (schritt, zustand, ton, stand) = if !eingeschaltet {
        (
            "aus",
            "aus",
            "neutral",
            "Für dieses Konto ist kein PSD2-Dienst eingeschaltet. Umsätze kommen über Kontoauszüge und Exporte im Eingang.".to_string(),
        )
    } else if !dienst.vollstaendig {
        (
            "dienst_fehlt",
            "Angaben fehlen",
            "achtung",
            "Es fehlen noch Angaben zu Ihrer Anwendung beim Dienst.".to_string(),
        )
    } else if abgelaufen {
        (
            "abgelaufen",
            "Zustimmung abgelaufen",
            "achtung",
            "Die Zustimmung der Bank ist abgelaufen. Bitte erneuern – erst dann lassen sich wieder Umsätze abrufen.".to_string(),
        )
    } else if verbunden {
        (
            "verbunden",
            "verbunden",
            "gut",
            "Umsätze und Kontostand lassen sich abrufen. Das Programm liest nur – Zahlungen löst es nie aus.".to_string(),
        )
    } else if z.vorgang.is_some() {
        (
            "wartet_auf_code",
            "wartet auf Zustimmung",
            "neutral",
            "Bitte die Adresse der Bank im Browser öffnen und dort zustimmen. Danach die Adresse einfügen, auf der Sie landen.".to_string(),
        )
    } else if z.bank.is_empty() {
        (
            "bank_fehlt",
            "Bank fehlt",
            "neutral",
            "Bitte eintragen, wie die Bank beim Dienst heißt.".to_string(),
        )
    } else {
        (
            "zustimmung_fehlt",
            "Zustimmung fehlt",
            "neutral",
            "Als Nächstes stimmen Sie bei Ihrer Bank zu, dass der Dienst Umsätze und Kontostand lesen darf.".to_string(),
        )
    };

    let gueltig = z.gueltig_bis.filter(|_| verbunden).map(|bis| {
        let tage = (bis - heute).whole_days();
        match tage {
            t if t < 0 => format!("Zustimmung abgelaufen am {}.", datum::anzeigen(bis)),
            0 => format!(
                "Zustimmung gültig bis {} (läuft heute ab).",
                datum::anzeigen(bis)
            ),
            1 => format!(
                "Zustimmung gültig bis {} (noch 1 Tag).",
                datum::anzeigen(bis)
            ),
            t => format!(
                "Zustimmung gültig bis {} (noch {t} Tage).",
                datum::anzeigen(bis)
            ),
        }
    });
    let zuletzt = z.zuletzt_abgerufen.map(|t| {
        format!(
            "Zuletzt abgerufen am {}: {}",
            datum::anzeigen(lokal(t).date()),
            z.letzter_text
        )
    });
    let saldo = match (z.saldo, z.saldo_tag) {
        (Some(betrag), Some(tag)) => {
            let gerechnet = crate::rechnen::kontostand(h, konto_id, tag)?.betrag;
            let anzeige = |b: Cent| {
                if konto.waehrung == "EUR" {
                    b.anzeigen()
                } else {
                    format!("{} {}", b.zahl(), konto.waehrung)
                }
            };
            Some(BankSaldo {
                schluessel: format!("psd2_saldo:{konto_id}"),
                betrag: BetragAnzeige {
                    text: anzeige(betrag),
                    ..BetragAnzeige::from(betrag)
                },
                titel: format!("Kontostand laut Bank am {}", datum::anzeigen(tag)),
                gerechnet: (gerechnet.cent != betrag.als_cent()).then(|| gerechnet.text.clone()),
                hinweis: (gerechnet.cent != betrag.als_cent()).then(|| {
                    format!(
                        "Das Programm rechnet für diesen Tag mit {}. Der Unterschied klärt sich meist mit dem nächsten Kontoauszug (noch nicht gebuchte oder fehlende Umsätze).",
                        gerechnet.text
                    )
                }),
            })
        }
        _ => None,
    };

    Ok(Psd2Ansicht {
        konto_id,
        nur_lesen: h.ist_nur_lesend(),
        eingeschaltet,
        schritt,
        zustand: zustand.into(),
        ton,
        stand,
        dienst,
        bank: z.bank,
        land: if z.land.is_empty() {
            "DE".into()
        } else {
            z.land
        },
        zustimmung_adresse: z.zustimmung_adresse.filter(|_| z.vorgang.is_some()),
        gueltig,
        zuletzt,
        saldo,
        abrufbar: verbunden && !abgelaufen && !h.ist_nur_lesend(),
    })
}
