//! Gespräch mit dem PSD2-Dienst (Schnittstelle von Enable Banking, Kontoinformationen).
//!
//! Aufgerufen werden nur diese vier Stellen des Dienstes:
//! `POST /auth` (Zustimmung bei der Bank beginnen), `POST /sessions` (Code gegen Sitzung tauschen),
//! `GET /accounts/{konto}/balances` und `GET /accounts/{konto}/transactions`.
//! Es gibt hier keinen Aufruf, der eine Zahlung vorbereitet oder auslöst – und das soll so bleiben.
//!
//! Jede Anfrage trägt ein kurzlebiges Kennzeichen (JWT, Verfahren RS256), unterschrieben mit dem
//! privaten Schlüssel der Anwendung, die der Nutzer **selbst** beim Dienst registriert hat.
//! Kennung und Schlüssel stehen nie im Code, in keiner Meldung und in keinem Protokoll.

use crate::auszug::AuszugUmsatz;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::paperless::erechnung::cent_aus_dezimal;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use serde_json::{Value, json};
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const ZEITLIMIT: Duration = Duration::from_secs(40);
/// So lange gilt ein Kennzeichen (Sekunden). Kurz, weil es je Anfrage neu entsteht.
const KENNZEICHEN_GILT: i64 = 300;
const HOECHSTENS_SEITEN: usize = 60;

/// Zugang zum Dienst. Bewusst ohne `Debug`: enthält den privaten Schlüssel.
#[derive(Clone)]
pub struct Zugangsdaten {
    pub adresse: String,
    pub anwendung: String,
    pub schluessel_pem: String,
}

/// Prüft die Adresse des Dienstes: verschlüsselt (https) oder – für Tests – dieser PC.
pub fn adresse_pruefen(adresse: &str) -> Result<String, String> {
    let a = adresse.trim().trim_end_matches('/');
    let lokal = ["http://localhost", "http://127.0.0.1"].iter().any(|p| {
        a.strip_prefix(p)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
    });
    let sauber = !a
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "@?#\\\"<>".contains(c));
    if sauber && (a.starts_with("https://") && a.len() > "https://".len() || lokal) {
        Ok(a.to_string())
    } else {
        Err("Die Adresse des Dienstes muss mit https:// beginnen.".into())
    }
}

// ── Base64 (klein, ohne weitere Abhängigkeit) ────────────────────────────────

const B64_URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 in der Schreibweise für Adressen, ohne Füllzeichen (für JWT).
pub(crate) fn base64url(daten: &[u8]) -> String {
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let n = (block[0] as u32) << 16
            | (*block.get(1).unwrap_or(&0) as u32) << 8
            | *block.get(2).unwrap_or(&0) as u32;
        for i in 0..=block.len() {
            aus.push(B64_URL[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    aus
}

/// Liest übliches Base64 (wie in einer .pem-Datei); Leerraum wird übergangen.
fn base64_lesen(text: &str) -> Option<Vec<u8>> {
    let mut aus = Vec::with_capacity(text.len() / 4 * 3);
    let (mut puffer, mut bits) = (0u32, 0u8);
    for b in text.bytes() {
        let wert = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        puffer = puffer << 6 | wert as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            aus.push((puffer >> bits) as u8);
            puffer &= (1 << bits) - 1;
        }
    }
    Some(aus)
}

/// Liest den privaten RSA-Schlüssel aus dem Text einer .pem-Datei (PKCS#8 oder PKCS#1).
fn schluessel_lesen(pem: &str) -> Result<RsaKeyPair, String> {
    let unlesbar = || {
        "Der private Schlüssel ist nicht lesbar. Bitte den ganzen Inhalt der Schlüsseldatei (.pem) einfügen, mit der ersten und der letzten Zeile.".to_string()
    };
    let mut marke: Option<String> = None;
    let mut inhalt = String::new();
    let mut fertig = false;
    for zeile in pem.lines().map(str::trim) {
        if let Some(rest) = zeile.strip_prefix("-----BEGIN ") {
            marke = Some(rest.trim_end_matches('-').trim().to_string());
            inhalt.clear();
        } else if zeile.starts_with("-----END ") {
            fertig = marke.is_some();
            break;
        } else if marke.is_some() {
            inhalt.push_str(zeile);
        }
    }
    if !fertig {
        return Err(unlesbar());
    }
    let der = base64_lesen(&inhalt).ok_or_else(unlesbar)?;
    match marke.as_deref() {
        Some("PRIVATE KEY") => RsaKeyPair::from_pkcs8(&der),
        Some("RSA PRIVATE KEY") => RsaKeyPair::from_der(&der),
        _ => return Err(unlesbar()),
    }
    .map_err(|_| {
        "Das ist kein passender Schlüssel. Gebraucht wird der private RSA-Schlüssel der Anwendung (mindestens 2048 Bit).".to_string()
    })
}

/// Prüft beim Eintragen, ob sich mit dem Schlüssel unterschreiben lässt.
pub fn schluessel_pruefen(pem: &str) -> Result<(), String> {
    schluessel_lesen(pem).map(|_| ())
}

/// Das Kennzeichen für eine Anfrage: Kopf, Angaben, Unterschrift (RS256).
pub(crate) fn kennzeichen(z: &Zugangsdaten, jetzt: OffsetDateTime) -> Result<String, String> {
    let schluessel = schluessel_lesen(&z.schluessel_pem)?;
    let kopf = json!({ "typ": "JWT", "alg": "RS256", "kid": z.anwendung });
    let beginn = jetzt.unix_timestamp();
    let angaben = json!({
        "iss": "enablebanking.com",
        "aud": "api.enablebanking.com",
        "iat": beginn,
        "exp": beginn + KENNZEICHEN_GILT,
    });
    let text = format!(
        "{}.{}",
        base64url(kopf.to_string().as_bytes()),
        base64url(angaben.to_string().as_bytes())
    );
    let mut unterschrift = vec![0u8; schluessel.public().modulus_len()];
    schluessel
        .sign(
            &RSA_PKCS1_SHA256,
            &SystemRandom::new(),
            text.as_bytes(),
            &mut unterschrift,
        )
        .map_err(|_| "Mit diesem Schlüssel lässt sich nicht unterschreiben.".to_string())?;
    Ok(format!("{text}.{}", base64url(&unterschrift)))
}

/// Ein zufälliges Kennzeichen für einen Zustimmungsvorgang (32 Zeichen).
pub fn vorgang_neu() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Dieser PC liefert gerade keine Zufallszahlen.".to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn status_text(status: u16, koerper: &[u8]) -> String {
    // Der Dienst erklärt Ablehnungen in „message“; nur kurze, einzeilige Texte werden gezeigt.
    let grund = serde_json::from_slice::<Value>(koerper)
        .ok()
        .and_then(|w| {
            w.get("message")
                .or_else(|| w.get("error"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .filter(|t| !t.is_empty() && t.len() <= 200 && !t.chars().any(char::is_control))
        .map(|t| format!(" Meldung des Dienstes: „{t}“"))
        .unwrap_or_default();
    match status {
        401 | 403 => format!(
            "Der PSD2-Dienst lehnt den Zugang ab. Bitte Kennung und Schlüssel der Anwendung prüfen – oder die Zustimmung bei der Bank erneuern.{grund}"
        ),
        404 => format!("Der PSD2-Dienst kennt diese Adresse oder dieses Konto nicht.{grund}"),
        422 | 400 => format!("Der PSD2-Dienst hat die Angaben nicht angenommen.{grund}"),
        429 => "Der PSD2-Dienst nimmt gerade nichts an: zu viele Abrufe. Banken erlauben ohne erneute Freigabe nur wenige Abrufe am Tag.".into(),
        500..=599 => format!("Der PSD2-Dienst oder die Bank hat eine Störung gemeldet (Fehler {status}).{grund}"),
        _ => format!("Der PSD2-Dienst hat die Anfrage abgelehnt (Fehler {status}).{grund}"),
    }
}

fn senden(
    z: &Zugangsdaten,
    pfad: &str,
    koerper: Option<&Value>,
    jetzt: OffsetDateTime,
) -> Result<Value, String> {
    let adresse = adresse_pruefen(&z.adresse)?;
    let kennzeichen = kennzeichen(z, jetzt)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(ZEITLIMIT))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    let ziel = format!("{adresse}{pfad}");
    let kein_netz = |_| {
        "Keine Verbindung zum PSD2-Dienst. Bitte die Internetverbindung prüfen und später noch einmal versuchen.".to_string()
    };
    let mut antwort = match koerper {
        Some(k) => agent
            .post(&ziel)
            .header("Authorization", format!("Bearer {kennzeichen}"))
            .header("Content-Type", "application/json")
            .send(k.to_string())
            .map_err(kein_netz)?,
        None => agent
            .get(&ziel)
            .header("Authorization", format!("Bearer {kennzeichen}"))
            .call()
            .map_err(kein_netz)?,
    };
    let status = antwort.status().as_u16();
    let bytes = antwort
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| "Die Antwort des PSD2-Dienstes kam nicht vollständig an.".to_string())?;
    if !(200..300).contains(&status) {
        return Err(status_text(status, &bytes));
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| "Die Antwort des PSD2-Dienstes hat nicht die erwartete Form.".to_string())
}

/// Beginnt die Zustimmung: Der Dienst nennt die Adresse der Bank, die im Browser zu öffnen ist.
pub fn zustimmung_beginnen(
    z: &Zugangsdaten,
    bank: &str,
    land: &str,
    gueltig_bis: OffsetDateTime,
    rueckkehr: &str,
    vorgang: &str,
    jetzt: OffsetDateTime,
) -> Result<String, String> {
    let koerper = json!({
        "access": { "valid_until": gueltig_bis.format(&Rfc3339).unwrap_or_default() },
        "aspsp": { "name": bank, "country": land },
        "state": vorgang,
        "redirect_url": rueckkehr,
        "psu_type": "personal",
    });
    let antwort = senden(z, "/auth", Some(&koerper), jetzt)?;
    antwort
        .get("url")
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("https://") || u.starts_with("http://127.0.0.1"))
        .map(str::to_string)
        .ok_or_else(|| "Der PSD2-Dienst hat keine Adresse für die Zustimmung genannt.".to_string())
}

/// Ein Konto, das die Bank für diese Sitzung freigegeben hat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreigegebenesKonto {
    pub kennung: String,
    pub iban: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sitzung {
    pub kennung: String,
    pub konten: Vec<FreigegebenesKonto>,
    /// Bis wann die Zustimmung gilt, falls der Dienst es nennt.
    pub gueltig_bis: Option<OffsetDateTime>,
}

/// Tauscht den Code aus der Rückkehr-Adresse gegen eine Sitzung.
pub fn sitzung_holen(
    z: &Zugangsdaten,
    code: &str,
    jetzt: OffsetDateTime,
) -> Result<Sitzung, String> {
    let antwort = senden(z, "/sessions", Some(&json!({ "code": code })), jetzt)?;
    let unlesbar = || "Die Antwort des PSD2-Dienstes hat nicht die erwartete Form.".to_string();
    let kennung = antwort
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(unlesbar)?
        .to_string();
    let konten = antwort
        .get("accounts")
        .and_then(Value::as_array)
        .ok_or_else(unlesbar)?
        .iter()
        .filter_map(|k| {
            Some(FreigegebenesKonto {
                kennung: k.get("uid")?.as_str()?.to_string(),
                iban: k
                    .pointer("/account_id/iban")
                    .and_then(Value::as_str)
                    .map(crate::auszug::iban_normal),
            })
        })
        .collect();
    Ok(Sitzung {
        kennung,
        konten,
        gueltig_bis: antwort
            .pointer("/access/valid_until")
            .and_then(Value::as_str)
            .and_then(|t| OffsetDateTime::parse(t, &Rfc3339).ok()),
    })
}

/// Ein Kontostand laut Bank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saldo {
    pub betrag: Cent,
    pub waehrung: String,
    pub tag: Option<Tag>,
}

fn kennung_pruefen(kennung: &str) -> Result<&str, String> {
    if !kennung.is_empty()
        && kennung
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Ok(kennung)
    } else {
        Err("Die Kennung des Kontos beim PSD2-Dienst ist nicht gültig. Bitte die Zustimmung erneuern.".into())
    }
}

fn betrag_lesen(wert: Option<&Value>) -> Option<(Cent, String)> {
    let w = wert?;
    // Der Dienst liefert Beträge als Text („12.34“). Zahlen (Kommazahlen) werden nicht angenommen.
    let betrag = cent_aus_dezimal(w.get("amount")?.as_str()?)?;
    let waehrung = w.get("currency")?.as_str()?.to_string();
    Some((betrag, waehrung))
}

/// Liest den Kontostand: bevorzugt der gebuchte Schlussstand, sonst die erste Angabe der Bank.
pub fn saldo(
    z: &Zugangsdaten,
    konto: &str,
    jetzt: OffsetDateTime,
) -> Result<Option<Saldo>, String> {
    let antwort = senden(
        z,
        &format!("/accounts/{}/balances", kennung_pruefen(konto)?),
        None,
        jetzt,
    )?;
    let leer = Vec::new();
    let salden = antwort
        .get("balances")
        .and_then(Value::as_array)
        .unwrap_or(&leer);
    let rang = |s: &&Value| match s.get("balance_type").and_then(Value::as_str) {
        Some("CLBD") => 0,
        Some("ITBD") => 1,
        Some("XPCD") => 2,
        _ => 3,
    };
    Ok(salden.iter().min_by_key(rang).and_then(|s| {
        let (betrag, waehrung) = betrag_lesen(s.get("balance_amount"))?;
        Some(Saldo {
            betrag,
            waehrung,
            tag: s
                .get("reference_date")
                .and_then(Value::as_str)
                .and_then(|t| datum::lesen(t.get(..10)?)),
        })
    }))
}

/// Die Umsätze eines Zeitraums.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Umsaetze {
    pub umsaetze: Vec<AuszugUmsatz>,
    /// Einträge, die sich nicht sicher lesen ließen (ohne Datum, ohne Betrag, andere Währung).
    pub uebersprungen: usize,
}

fn name(wert: Option<&Value>) -> String {
    wert.and_then(|w| w.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn iban(wert: Option<&Value>) -> Option<String> {
    wert.and_then(|w| w.get("iban"))
        .and_then(Value::as_str)
        .map(crate::auszug::iban_normal)
        .filter(|i| !i.is_empty())
}

fn umsatz_lesen(u: &Value, waehrung: &str) -> Option<AuszugUmsatz> {
    let (betrag, w) = betrag_lesen(u.get("transaction_amount"))?;
    if w != waehrung {
        return None;
    }
    let tag = |feld: &str| {
        u.get(feld)
            .and_then(Value::as_str)
            .and_then(|t| datum::lesen(t.get(..10)?))
    };
    let ausgang = match u.get("credit_debit_indicator").and_then(Value::as_str)? {
        "DBIT" => true,
        "CRDT" => false,
        _ => return None,
    };
    let buchung = tag("booking_date");
    let wert = tag("value_date");
    let datum = buchung.or(wert).or_else(|| tag("transaction_date"))?;
    let zweck = match u.get("remittance_information") {
        Some(Value::Array(teile)) => teile
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        Some(Value::String(t)) => t.trim().to_string(),
        _ => String::new(),
    };
    let (gegenseite, gegen_konto) = if ausgang {
        (u.get("creditor"), u.get("creditor_account"))
    } else {
        (u.get("debtor"), u.get("debtor_account"))
    };
    let text = |feld: &str| {
        u.get(feld)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    Some(AuszugUmsatz {
        datum,
        wertstellung: wert,
        betrag: if ausgang {
            -betrag.betrag()
        } else {
            betrag.betrag()
        },
        gegenpartei: name(gegenseite),
        verwendungszweck: zweck,
        mandatsreferenz: text("mandate_id"),
        glaeubiger_id: text("creditor_id"),
        gegen_iban: iban(gegen_konto),
        vorgemerkt: u.get("status").and_then(Value::as_str) == Some("PDNG"),
    })
}

/// Liest die Umsätze von `von` bis `bis` (beide eingeschlossen), Seite für Seite.
pub fn umsaetze(
    z: &Zugangsdaten,
    konto: &str,
    von: Tag,
    bis: Tag,
    waehrung: &str,
    jetzt: OffsetDateTime,
) -> Result<Umsaetze, String> {
    let konto = kennung_pruefen(konto)?;
    let mut aus = Umsaetze::default();
    let mut weiter: Option<String> = None;
    for _ in 0..HOECHSTENS_SEITEN {
        let mut pfad = format!(
            "/accounts/{konto}/transactions?date_from={}&date_to={}",
            datum::iso(von),
            datum::iso(bis)
        );
        if let Some(w) = &weiter {
            pfad.push_str(&format!(
                "&continuation_key={}",
                crate::paperless::netz::kodieren(w)
            ));
        }
        let antwort = senden(z, &pfad, None, jetzt)?;
        for u in antwort
            .get("transactions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match umsatz_lesen(u, waehrung) {
                Some(umsatz) => aus.umsaetze.push(umsatz),
                None => aus.uebersprungen += 1,
            }
        }
        weiter = antwort
            .get("continuation_key")
            .and_then(Value::as_str)
            .filter(|k| !k.is_empty())
            .map(str::to_string);
        if weiter.is_none() {
            return Ok(aus);
        }
    }
    Err("Der PSD2-Dienst liefert für diesen Zeitraum ungewöhnlich viele Seiten. Es wurde nichts gebucht.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_hin_und_zurueck() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
        assert_eq!(base64_lesen("Zm9v\nYmFy").unwrap(), b"foobar");
        assert_eq!(base64_lesen("Zm8=").unwrap(), b"fo");
        assert_eq!(base64_lesen("+/8=").unwrap(), [0xfb, 0xff]);
        assert!(base64_lesen("Zm9v!").is_none());
    }

    #[test]
    fn adresse_des_dienstes_nur_verschluesselt() {
        assert_eq!(
            adresse_pruefen(" https://api.beispiel.example/ ").unwrap(),
            "https://api.beispiel.example"
        );
        assert!(adresse_pruefen("http://127.0.0.1:4000").is_ok());
        assert!(adresse_pruefen("http://api.beispiel.example").is_err());
        assert!(adresse_pruefen("http://192.168.1.5").is_err());
        assert!(adresse_pruefen("https://x@beispiel.example").is_err());
    }

    #[test]
    fn umsatz_mit_vorzeichen_und_gegenseite() {
        let u = json!({
            "transaction_amount": {"currency": "EUR", "amount": "42.50"},
            "credit_debit_indicator": "DBIT", "status": "BOOK",
            "booking_date": "2026-11-27", "value_date": "2026-11-28",
            "creditor": {"name": "Buchhandlung Beispiel"},
            "creditor_account": {"iban": "DE00 1111 2222 3333 4444 55"},
            "debtor": {"name": "Tom Beispiel"},
            "remittance_information": ["Rechnung 77", " Danke "],
        });
        let gelesen = umsatz_lesen(&u, "EUR").unwrap();
        assert_eq!(gelesen.betrag, Cent::new(-4250));
        assert_eq!(gelesen.gegenpartei, "Buchhandlung Beispiel");
        assert_eq!(gelesen.verwendungszweck, "Rechnung 77 Danke");
        assert_eq!(
            gelesen.gegen_iban.as_deref(),
            Some("DE0011112222333344445 5".replace(' ', "").as_str())
        );
        assert!(!gelesen.vorgemerkt);
        // Betrag als Kommazahl, fremde Währung oder ohne Datum: lieber auslassen als raten.
        let mut zahl = u.clone();
        zahl["transaction_amount"]["amount"] = json!(42.5);
        assert!(umsatz_lesen(&zahl, "EUR").is_none());
        assert!(umsatz_lesen(&u, "USD").is_none());
        let mut ohne = u.clone();
        ohne.as_object_mut().unwrap().remove("booking_date");
        ohne.as_object_mut().unwrap().remove("value_date");
        assert!(umsatz_lesen(&ohne, "EUR").is_none());
    }
}
