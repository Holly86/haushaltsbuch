//! S4 · PSD2: Zustimmung, Gültigkeit, Kontostand und Umsätze – nur gegen einen simulierten Dienst
//! auf diesem Rechner. Alle Namen, Beträge und IBANs sind erfunden. Der Schlüssel der „Anwendung“
//! wird bei jedem Testlauf neu erzeugt; im Repository liegt keiner.

mod gemeinsam;
mod s4_hilfen;

use kern::{Haushalt, aufgaben, einstellungen, psd2, rechnen};
use ring::signature::{KeyPair, RSA_PKCS1_2048_8192_SHA256, RsaKeyPair, UnparsedPublicKey};
use rusqlite::Connection;
use s4_hilfen::{Anfrage, Antwort, Gegenstelle, tote_adresse};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use time::OffsetDateTime;
use time::macros::{date, datetime};

const ANWENDUNG: &str = "erfundene-anwendung-0000";
const RUECKKEHR: &str = "https://localhost/haushaltsbuch";
const IBAN: &str = "DE00500000000012345678";
const HEUTE: time::Date = date!(2026 - 11 - 30);
const JETZT: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);

// ── Ein Schlüssel nur für diesen Testlauf ────────────────────────────────────

fn base64(daten: &[u8]) -> String {
    const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::new();
    for block in daten.chunks(3) {
        let n = (block[0] as u32) << 16
            | (*block.get(1).unwrap_or(&0) as u32) << 8
            | *block.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= block.len() {
                aus.push(ZEICHEN[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

fn base64url_lesen(text: &str) -> Vec<u8> {
    let mut aus = Vec::new();
    let (mut puffer, mut bits) = (0u32, 0u8);
    for b in text.bytes() {
        let wert = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => panic!("kein Base64"),
        };
        puffer = puffer << 6 | wert as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            aus.push((puffer >> bits) as u8);
            puffer &= (1 << bits) - 1;
        }
    }
    aus
}

/// Erzeugt einen RSA-Schlüssel (2048 Bit) mit dem OpenSSL, das SQLCipher ohnehin mitbringt.
fn schluessel_erzeugen() -> Vec<u8> {
    use openssl_sys as o;
    // SAFETY: Jeder Zeiger wird geprüft und am Ende freigegeben; `i2d_RSAPrivateKey` legt den
    // Puffer selbst an, wenn der Zielzeiger null ist.
    unsafe {
        o::init();
        let rsa = o::RSA_new();
        let e = o::BN_new();
        assert!(!rsa.is_null() && !e.is_null());
        assert_eq!(o::BN_set_word(e, 65537), 1);
        assert_eq!(
            o::RSA_generate_key_ex(rsa, 2048, e, std::ptr::null_mut()),
            1
        );
        let mut puffer: *mut u8 = std::ptr::null_mut();
        let laenge = o::i2d_RSAPrivateKey(rsa, &mut puffer);
        assert!(laenge > 0 && !puffer.is_null());
        let der = std::slice::from_raw_parts(puffer, laenge as usize).to_vec();
        o::OPENSSL_free(puffer.cast());
        o::BN_free(e);
        o::RSA_free(rsa);
        der
    }
}

/// (Schlüsseltext wie in einer .pem-Datei, öffentlicher Teil zum Prüfen der Unterschrift).
fn schluessel() -> &'static (String, Vec<u8>) {
    static SCHLUESSEL: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    SCHLUESSEL.get_or_init(|| {
        let der = schluessel_erzeugen();
        let oeffentlich = RsaKeyPair::from_der(&der)
            .unwrap()
            .public_key()
            .as_ref()
            .to_vec();
        let zeilen: Vec<String> = base64(&der)
            .as_bytes()
            .chunks(64)
            .map(|z| String::from_utf8_lossy(z).into_owned())
            .collect();
        // Die Markierungen werden zusammengesetzt, damit hier nichts wie ein echter Schlüssel aussieht.
        let marke = format!("{} {} {}", "RSA", "PRIVATE", "KEY");
        let pem = format!(
            "-----BEGIN {marke}-----\n{}\n-----END {marke}-----\n",
            zeilen.join("\n")
        );
        (pem, oeffentlich)
    })
}

// ── Der simulierte Dienst ────────────────────────────────────────────────────

struct Sim {
    /// Freigegebene Konten: (Kennung, IBAN).
    konten: Vec<(&'static str, &'static str)>,
    umsaetze: Vec<Value>,
    saldo: &'static str,
    /// Gültigkeit, die der Dienst für die Sitzung nennt.
    gueltig_bis: Option<&'static str>,
    /// Zuletzt begonnener Vorgang (state).
    vorgang: Option<String>,
    /// Umsätze je Seite.
    je_seite: usize,
}

fn umsatz(tag: &str, betrag: &str, richtung: &str, name: &str, zweck: &str) -> Value {
    let (rolle, konto) = if richtung == "DBIT" {
        ("creditor", "creditor_account")
    } else {
        ("debtor", "debtor_account")
    };
    json!({
        "transaction_amount": {"currency": "EUR", "amount": betrag},
        "credit_debit_indicator": richtung, "status": "BOOK",
        "booking_date": tag, "value_date": tag,
        rolle: {"name": name}, konto: {"iban": "DE00999900001111222244"},
        "remittance_information": [zweck],
    })
}

/// Prüft das Kennzeichen jeder Anfrage: Unterschrift (RS256), Kennung der Anwendung, Laufzeit.
fn kennzeichen_gueltig(a: &Anfrage) -> bool {
    let Some(kennzeichen) = a
        .kopfzeile("authorization")
        .and_then(|k| k.strip_prefix("Bearer "))
    else {
        return false;
    };
    let teile: Vec<&str> = kennzeichen.split('.').collect();
    if teile.len() != 3 {
        return false;
    }
    let kopf: Value = serde_json::from_slice(&base64url_lesen(teile[0])).unwrap();
    let angaben: Value = serde_json::from_slice(&base64url_lesen(teile[1])).unwrap();
    let unterschrieben = format!("{}.{}", teile[0], teile[1]);
    let echt = UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, &schluessel().1)
        .verify(unterschrieben.as_bytes(), &base64url_lesen(teile[2]))
        .is_ok();
    let (iat, exp) = (
        angaben["iat"].as_i64().unwrap(),
        angaben["exp"].as_i64().unwrap(),
    );
    echt && kopf["alg"] == "RS256"
        && kopf["typ"] == "JWT"
        && kopf["kid"] == ANWENDUNG
        && angaben["iss"] == "enablebanking.com"
        && angaben["aud"] == "api.enablebanking.com"
        && iat >= JETZT.unix_timestamp()
        && exp > iat
        && exp - iat <= 3600
}

fn simulierter_dienst(sim: Arc<Mutex<Sim>>) -> Gegenstelle {
    Gegenstelle::starten(move |a: &Anfrage| {
        let mut sim = sim.lock().unwrap();
        if !kennzeichen_gueltig(a) {
            return Antwort {
                status: 401,
                ..Antwort::json(json!({"message": "Unauthorized"}))
            };
        }
        match (a.art.as_str(), a.pfad.as_str()) {
            ("POST", "/auth") => {
                let k: Value = serde_json::from_str(&a.koerper).unwrap();
                if k["aspsp"]["name"] != "Beispielbank" {
                    return Antwort {
                        status: 422,
                        ..Antwort::json(json!({"message": "ASPSP not found"}))
                    };
                }
                let vorgang = k["state"].as_str().unwrap().to_string();
                let adresse = format!("https://bank.beispiel.example/zustimmen?vorgang={vorgang}");
                sim.vorgang = Some(vorgang);
                Antwort::json(json!({"url": adresse, "authorization_id": "erfunden-1"}))
            }
            ("POST", "/sessions") => {
                let k: Value = serde_json::from_str(&a.koerper).unwrap();
                if k["code"] != "erfundener-code-1" {
                    return Antwort {
                        status: 400,
                        ..Antwort::json(json!({"message": "Wrong code"}))
                    };
                }
                Antwort::json(json!({
                    "session_id": "sitzung-1",
                    "accounts": sim.konten.iter().map(|(uid, iban)| json!({
                        "uid": uid, "account_id": {"iban": iban}, "currency": "EUR",
                    })).collect::<Vec<_>>(),
                    "access": sim.gueltig_bis.map(|g| json!({"valid_until": g})),
                }))
            }
            ("GET", "/accounts/konto-eins/balances") => Antwort::json(json!({"balances": [
                {"balance_type": "XPCD", "balance_amount": {"currency": "EUR", "amount": "1.00"}},
                {"balance_type": "CLBD", "reference_date": "2026-11-30",
                 "balance_amount": {"currency": "EUR", "amount": sim.saldo}},
            ]})),
            ("GET", "/accounts/konto-eins/transactions") => {
                let (von, bis) = (a.angabe("date_from").unwrap(), a.angabe("date_to").unwrap());
                let treffer: Vec<&Value> = sim
                    .umsaetze
                    .iter()
                    .filter(|u| {
                        let tag = u["booking_date"].as_str().unwrap_or("9999");
                        u["booking_date"].is_null() || (tag >= von && tag <= bis)
                    })
                    .collect();
                let ab: usize = a
                    .angabe("continuation_key")
                    .map(|k| k.parse().unwrap())
                    .unwrap_or(0);
                let ende = (ab + sim.je_seite).min(treffer.len());
                Antwort::json(json!({
                    "transactions": treffer[ab..ende],
                    "continuation_key": if ende < treffer.len() { json!(ende.to_string()) } else { json!(null) },
                }))
            }
            _ => Antwort::fehler(404),
        }
    })
}

struct Aufbau {
    t: gemeinsam::Test,
    konto: i64,
    sim: Arc<Mutex<Sim>>,
    server: Gegenstelle,
}

fn db(h: &Haushalt) -> Connection {
    let verbindung = Connection::open(h.speicherort()).unwrap();
    verbindung
        .pragma_update(None, "key", "erfunden-123")
        .unwrap();
    verbindung
}

/// Haushalt mit einem Girokonto (IBAN erfunden, Anfangssaldo 1.000,00 € am 01.01.2026),
/// simuliertem Dienst und eingetragenen Angaben der Anwendung.
fn aufbau() -> Aufbau {
    let t = gemeinsam::haushalt();
    let konto = gemeinsam::giro(&t.h, "Girokonto", 100_000);
    db(&t.h)
        .execute(
            "UPDATE konto SET iban = ?1 WHERE id = ?2",
            rusqlite::params![IBAN, konto],
        )
        .unwrap();
    let sim = Arc::new(Mutex::new(Sim {
        konten: vec![
            ("konto-zwei", "DE00500000000087654321"),
            ("konto-eins", IBAN),
        ],
        umsaetze: vec![
            umsatz(
                "2026-11-25",
                "42.50",
                "DBIT",
                "Buchhandlung Beispiel",
                "Rechnung 77",
            ),
            umsatz(
                "2026-11-27",
                "1800.00",
                "CRDT",
                "Arbeitgeber Beispiel GmbH",
                "Gehalt November",
            ),
            umsatz("2026-11-28", "19.99", "DBIT", "Streaming Beispiel", "Abo"),
        ],
        saldo: "2737.51",
        gueltig_bis: Some("2027-02-28T10:00:00Z"),
        vorgang: None,
        je_seite: 2,
    }));
    let server = simulierter_dienst(sim.clone());
    psd2::einstellung_setzen(&t.h, "psd2.adresse", &server.adresse).unwrap();
    psd2::einstellung_setzen(&t.h, "psd2.anwendung", ANWENDUNG).unwrap();
    psd2::einstellung_setzen(&t.h, "psd2.schluessel", &schluessel().0).unwrap();
    psd2::einstellung_setzen(&t.h, "psd2.rueckkehr_adresse", RUECKKEHR).unwrap();
    Aufbau {
        t,
        konto,
        sim,
        server,
    }
}

/// Zustimmung beginnen und die Rückkehr-Adresse einfügen, wie es ein Mensch täte.
fn zustimmen(a: &Aufbau, jetzt: OffsetDateTime) -> String {
    let h = &a.t.h;
    psd2::einschalten(h, a.konto).unwrap();
    psd2::bank_setzen(h, a.konto, "Beispielbank", "de").unwrap();
    let auftrag = psd2::zustimmung_auftrag(h, a.konto, jetzt).unwrap();
    let begonnen = psd2::zustimmung_beginnen(&auftrag).unwrap();
    psd2::zustimmung_eintragen(h, &begonnen).unwrap();
    let vorgang = a.sim.lock().unwrap().vorgang.clone().unwrap();
    let rueckkehr = format!("{RUECKKEHR}?code=erfundener-code-1&state={vorgang}");
    let auftrag = psd2::code_auftrag(h, a.konto, &rueckkehr, jetzt).unwrap();
    let geholt = psd2::sitzung_holen(&auftrag).unwrap();
    psd2::sitzung_eintragen(h, &geholt).unwrap()
}

fn abrufen(a: &Aufbau, heute: time::Date) -> String {
    let auftrag = psd2::abruf_auftrag(&a.t.h, a.konto, heute, JETZT).unwrap();
    let abgerufen = psd2::abrufen(&auftrag).unwrap();
    psd2::abruf_eintragen(&a.t.h, abgerufen).unwrap()
}

fn stand(h: &Haushalt, konto: i64, tag: time::Date) -> i64 {
    rechnen::kontostand(h, konto, tag).unwrap().betrag.cent
}

fn zugang(h: &Haushalt, konto: i64) -> String {
    db(h)
        .query_row("SELECT zugang FROM konto WHERE id = ?1", [konto], |r| {
            r.get(0)
        })
        .unwrap()
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[test]
fn standard_ist_aus_und_ausschalten_stellt_den_alten_zugang_wieder_her() {
    let a = aufbau();
    let h = &a.t.h;
    let ansicht = psd2::ansicht(h, a.konto, HEUTE).unwrap();
    assert!(!ansicht.eingeschaltet);
    assert_eq!(ansicht.schritt, "aus");
    assert_eq!(zugang(h, a.konto), "von_hand");
    // Ohne Einschalten geht nichts.
    assert!(psd2::zustimmung_auftrag(h, a.konto, JETZT).is_err());
    assert!(psd2::abruf_auftrag(h, a.konto, HEUTE, JETZT).is_err());

    psd2::einschalten(h, a.konto).unwrap();
    assert_eq!(zugang(h, a.konto), "psd2");
    let ansicht = psd2::ansicht(h, a.konto, HEUTE).unwrap();
    assert_eq!(ansicht.schritt, "bank_fehlt");
    assert!(psd2::bank_setzen(h, a.konto, "", "DE").is_err());
    assert!(psd2::bank_setzen(h, a.konto, "Beispielbank", "Deutschland").is_err());
    psd2::bank_setzen(h, a.konto, "Beispielbank", "DE").unwrap();
    assert_eq!(
        psd2::ansicht(h, a.konto, HEUTE).unwrap().schritt,
        "zustimmung_fehlt"
    );

    psd2::ausschalten(h, a.konto).unwrap();
    assert_eq!(zugang(h, a.konto), "von_hand");
    assert_eq!(psd2::ansicht(h, a.konto, HEUTE).unwrap().schritt, "aus");
    // Bis hier ging nichts ins Netz.
    assert!(a.server.anfragen().is_empty());
}

#[test]
fn zustimmung_ueber_die_bank_dann_umsaetze_und_kontostand() {
    let a = aufbau();
    let h = &a.t.h;
    psd2::einschalten(h, a.konto).unwrap();
    psd2::bank_setzen(h, a.konto, "Beispielbank", "de").unwrap();

    // 1. Zustimmung beginnen: Der Dienst nennt die Adresse der Bank.
    let auftrag = psd2::zustimmung_auftrag(h, a.konto, JETZT).unwrap();
    let begonnen = psd2::zustimmung_beginnen(&auftrag).unwrap();
    assert!(
        begonnen
            .adresse
            .starts_with("https://bank.beispiel.example/zustimmen?vorgang=")
    );
    psd2::zustimmung_eintragen(h, &begonnen).unwrap();
    let ansicht = psd2::ansicht(h, a.konto, HEUTE).unwrap();
    assert_eq!(ansicht.schritt, "wartet_auf_code");
    assert_eq!(
        ansicht.zustimmung_adresse.as_deref(),
        Some(begonnen.adresse.as_str())
    );
    let anfrage = &a.server.anfragen()[0];
    assert_eq!(
        (anfrage.art.as_str(), anfrage.pfad.as_str()),
        ("POST", "/auth")
    );
    let gesendet: Value = serde_json::from_str(&anfrage.koerper).unwrap();
    assert_eq!(
        gesendet["aspsp"],
        json!({"name": "Beispielbank", "country": "DE"})
    );
    assert_eq!(gesendet["redirect_url"], RUECKKEHR);
    assert_eq!(gesendet["psu_type"], "personal");
    // Standard: 90 Tage.
    assert_eq!(gesendet["access"]["valid_until"], "2027-02-28T10:00:00Z");
    let vorgang = gesendet["state"].as_str().unwrap().to_string();
    assert_eq!(vorgang.len(), 32);

    // 2. Der Mensch stimmt bei der Bank zu und fügt die Adresse ein, auf der er landet.
    let rueckkehr = format!("{RUECKKEHR}?state={vorgang}&code=erfundener-code-1");
    let auftrag = psd2::code_auftrag(h, a.konto, &rueckkehr, JETZT).unwrap();
    let geholt = psd2::sitzung_holen(&auftrag).unwrap();
    let text = psd2::sitzung_eintragen(h, &geholt).unwrap();
    assert_eq!(
        text,
        "Die Bank hat zugestimmt. Die Zustimmung gilt bis zum 28.02.2027. Jetzt lassen sich Umsätze abrufen."
    );
    let ansicht = psd2::ansicht(h, a.konto, HEUTE).unwrap();
    assert_eq!(ansicht.schritt, "verbunden");
    assert_eq!(
        ansicht.gueltig.as_deref(),
        Some("Zustimmung gültig bis 28.02.2027 (noch 90 Tage).")
    );
    assert!(ansicht.abrufbar);
    assert_eq!(ansicht.zustimmung_adresse, None);

    // 3. Abrufen: drei Umsätze über zwei Seiten, gebucht mit Herkunft „abruf“.
    assert_eq!(stand(h, a.konto, HEUTE), 100_000);
    let text = abrufen(&a, HEUTE);
    assert_eq!(text, "3 neue Umsätze gebucht.");
    assert_eq!(stand(h, a.konto, HEUTE), 100_000 - 4250 + 180_000 - 1999);
    let d = db(h);
    let (art, format, bezeichnung): (String, String, String) = d
        .query_row(
            "SELECT hk.art, hk.format, hk.bezeichnung FROM umsatz u JOIN herkunft hk ON hk.id = u.herkunft_id
             WHERE u.konto_id = ?1 AND u.gegenpartei = 'Buchhandlung Beispiel'",
            [a.konto],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!((art.as_str(), format.as_str()), ("abruf", "psd2"));
    assert_eq!(
        bezeichnung,
        "Abruf Girokonto über PSD2-Dienst, 01.09.2026 bis 30.11.2026"
    );
    // Gebucht, nicht „nachgewiesen“: Der Kontoauszug bleibt der Nachweis.
    let stufen: Vec<String> = d
        .prepare("SELECT DISTINCT stufe FROM umsatz WHERE konto_id = ?1")
        .unwrap()
        .query_map([a.konto], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(stufen, ["gebucht"]);
    let seiten: Vec<_> = a
        .server
        .anfragen()
        .into_iter()
        .filter(|x| x.pfad.ends_with("/transactions"))
        .collect();
    assert_eq!(seiten.len(), 2);
    // Erster Abruf: 90 Tage zurück.
    assert_eq!(seiten[0].angabe("date_from"), Some("2026-09-01"));
    assert_eq!(seiten[0].angabe("date_to"), Some("2026-11-30"));
    assert_eq!(seiten[1].angabe("continuation_key"), Some("2"));

    // Kontostand laut Bank: der gebuchte Schlussstand (nicht der erwartete).
    let ansicht = psd2::ansicht(h, a.konto, HEUTE).unwrap();
    let saldo = ansicht.saldo.unwrap();
    assert_eq!(saldo.titel, "Kontostand laut Bank am 30.11.2026");
    assert_eq!(saldo.betrag.text, "2.737,51 €");
    assert_eq!(saldo.schluessel, format!("psd2_saldo:{}", a.konto));
    assert_eq!(saldo.hinweis, None);
    assert_eq!(
        ansicht.zuletzt.as_deref(),
        Some("Zuletzt abgerufen am 30.11.2026: 3 neue Umsätze gebucht.")
    );

    // 4. Noch einmal abrufen: nichts doppelt. Ein neuer Umsatz kommt dazu.
    assert_eq!(
        abrufen(&a, HEUTE),
        "Nichts Neues: 3 Umsätze waren schon vorhanden."
    );
    a.sim.lock().unwrap().umsaetze.push(umsatz(
        "2026-12-01",
        "12.00",
        "DBIT",
        "Bäckerei Beispiel",
        "Karte",
    ));
    a.server.anfragen_vergessen();
    assert_eq!(
        abrufen(&a, date!(2026 - 12 - 02)),
        "1 neuer Umsatz gebucht, 3 schon vorhanden."
    );
    // Folgeabruf: ab dem letzten Abruf, mit zehn Tagen Überlappung.
    let folge = a.server.anfragen();
    assert_eq!(folge[0].angabe("date_from"), Some("2026-11-20"));
    assert_eq!(stand(h, a.konto, date!(2026 - 12 - 02)), 273_751 - 1200);

    // Nur die vier lesenden Stellen des Dienstes wurden je angesprochen.
    for x in a.server.anfragen() {
        assert!(
            x.art == "GET" && x.pfad.starts_with("/accounts/"),
            "{} {}",
            x.art,
            x.pfad
        );
    }
}

#[test]
fn stimmt_der_kontostand_mit_der_bank_ueberein_steht_kein_hinweis_da() {
    let a = aufbau();
    zustimmen(&a, JETZT);
    abrufen(&a, HEUTE);
    // 1.000,00 − 42,50 + 1.800,00 − 19,99 = 2.737,51 – genau der Stand der Bank.
    let saldo = psd2::ansicht(&a.t.h, a.konto, HEUTE)
        .unwrap()
        .saldo
        .unwrap();
    assert_eq!(saldo.betrag.cent, 273_751);
    assert_eq!(saldo.hinweis, None);
    // Weicht die Bank ab, steht es ehrlich dabei.
    a.sim.lock().unwrap().saldo = "2700.00";
    abrufen(&a, HEUTE);
    let saldo = psd2::ansicht(&a.t.h, a.konto, HEUTE)
        .unwrap()
        .saldo
        .unwrap();
    assert_eq!(saldo.betrag.text, "2.700,00 €");
    assert!(
        saldo
            .hinweis
            .unwrap()
            .starts_with("Das Programm rechnet für diesen Tag mit 2.737,51 €.")
    );
}

#[test]
fn vormerkungen_unlesbares_und_altes_werden_ehrlich_behandelt() {
    let a = aufbau();
    zustimmen(&a, JETZT);
    {
        let mut sim = a.sim.lock().unwrap();
        sim.je_seite = 50;
        // Vorgemerkt bei der Bank.
        let mut vorgemerkt = umsatz("2026-11-30", "5.00", "DBIT", "Kiosk Beispiel", "Karte");
        vorgemerkt["status"] = json!("PDNG");
        // Betrag als Kommazahl statt als Text, fremde Währung, ohne Datum: nicht sicher lesbar.
        let mut kommazahl = umsatz("2026-11-29", "0", "DBIT", "Unklar", "");
        kommazahl["transaction_amount"]["amount"] = json!(7.5);
        let mut dollar = umsatz("2026-11-29", "9.00", "DBIT", "Shop Beispiel", "");
        dollar["transaction_amount"]["currency"] = json!("USD");
        sim.umsaetze = vec![vorgemerkt, kommazahl, dollar];
    }
    let text = abrufen(&a, HEUTE);
    assert_eq!(
        text,
        "1 neuer Umsatz gebucht. 2 Einträge waren nicht sicher lesbar (ohne Datum, ohne Betrag oder in anderer Währung) und wurden ausgelassen – bitte mit dem Kontoauszug vergleichen."
    );
    let stufe: String = db(&a.t.h)
        .query_row(
            "SELECT stufe FROM umsatz WHERE gegenpartei = 'Kiosk Beispiel'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stufe, "vorgemerkt");
}

#[test]
fn rueckkehr_adresse_wird_geprueft() {
    let a = aufbau();
    let h = &a.t.h;
    psd2::einschalten(h, a.konto).unwrap();
    psd2::bank_setzen(h, a.konto, "Beispielbank", "DE").unwrap();
    // Ohne begonnene Zustimmung gibt es nichts einzufügen.
    assert!(psd2::code_auftrag(h, a.konto, "erfundener-code-1", JETZT).is_err());
    let begonnen =
        psd2::zustimmung_beginnen(&psd2::zustimmung_auftrag(h, a.konto, JETZT).unwrap()).unwrap();
    psd2::zustimmung_eintragen(h, &begonnen).unwrap();
    let fehler = |eingabe: &str| {
        psd2::code_auftrag(h, a.konto, eingabe, JETZT)
            .err()
            .unwrap()
            .to_string()
    };
    assert!(
        fehler(&format!("{RUECKKEHR}?code=x&state=fremder-vorgang")).contains("anderen Vorgang")
    );
    assert!(fehler(&format!("{RUECKKEHR}?error=access_denied&state=x")).contains("nicht erteilt"));
    assert!(fehler(&format!("{RUECKKEHR}?state=x")).contains("anderen Vorgang"));
    assert!(fehler("   ").contains("kein Code"));
    // Nur der Code allein geht auch; ein falscher Code wird vom Dienst abgelehnt – als Satz.
    let auftrag = psd2::code_auftrag(h, a.konto, "falscher-code", JETZT).unwrap();
    let text = psd2::sitzung_holen(&auftrag).err().unwrap();
    assert_eq!(
        text,
        "Der PSD2-Dienst hat die Angaben nicht angenommen. Meldung des Dienstes: „Wrong code“"
    );
    let auftrag = psd2::code_auftrag(h, a.konto, " erfundener-code-1 ", JETZT).unwrap();
    assert!(psd2::sitzung_holen(&auftrag).is_ok());
}

#[test]
fn nur_das_konto_mit_passender_iban_wird_verbunden() {
    let a = aufbau();
    a.sim.lock().unwrap().konten = vec![("konto-zwei", "DE00500000000087654321")];
    let h = &a.t.h;
    psd2::einschalten(h, a.konto).unwrap();
    psd2::bank_setzen(h, a.konto, "Beispielbank", "DE").unwrap();
    let begonnen =
        psd2::zustimmung_beginnen(&psd2::zustimmung_auftrag(h, a.konto, JETZT).unwrap()).unwrap();
    psd2::zustimmung_eintragen(h, &begonnen).unwrap();
    let geholt =
        psd2::sitzung_holen(&psd2::code_auftrag(h, a.konto, "erfundener-code-1", JETZT).unwrap())
            .unwrap();
    let fehler = psd2::sitzung_eintragen(h, &geholt)
        .err()
        .unwrap()
        .to_string();
    assert!(fehler.contains("keines mit dieser IBAN"), "{fehler}");
    assert_eq!(
        psd2::ansicht(h, a.konto, HEUTE).unwrap().schritt,
        "wartet_auf_code"
    );
}

#[test]
fn gueltigkeit_aufgabe_vor_ablauf_und_kein_abruf_danach() {
    let a = aufbau();
    let h = &a.t.h;
    zustimmen(&a, JETZT); // gültig bis 28.02.2027
    let offen = || -> Vec<aufgaben::Aufgabe> {
        aufgaben::offene(h)
            .unwrap()
            .into_iter()
            .filter(|x| x.art == "psd2.zustimmung_ablauf")
            .collect()
    };
    // 15 Tage vorher: noch nichts. 14 Tage vorher (Standard, Stichtag eingeschlossen): Aufgabe.
    psd2::aufgaben_aktualisieren(h, date!(2027 - 02 - 13)).unwrap();
    assert!(offen().is_empty());
    psd2::aufgaben_aktualisieren(h, date!(2027 - 02 - 14)).unwrap();
    psd2::aufgaben_aktualisieren(h, date!(2027 - 02 - 15)).unwrap();
    let aufgabe = offen();
    assert_eq!(aufgabe.len(), 1);
    assert_eq!(
        aufgabe[0].titel,
        "Zustimmung der Bank für „Girokonto“ läuft am 28.02.2027 ab"
    );
    assert_eq!(aufgabe[0].faellig, Some(date!(2027 - 02 - 28)));
    assert_eq!(
        aufgabe[0].bezug.as_ref().map(|b| (b.art.as_str(), b.id)),
        Some(("konto", a.konto))
    );
    assert_eq!(
        psd2::ansicht(h, a.konto, date!(2027 - 02 - 27))
            .unwrap()
            .gueltig
            .as_deref(),
        Some("Zustimmung gültig bis 28.02.2027 (noch 1 Tag).")
    );

    // Am letzten Tag geht der Abruf noch, am Tag danach nicht mehr – ohne den Dienst zu fragen.
    assert!(psd2::abruf_auftrag(h, a.konto, date!(2027 - 02 - 28), JETZT).is_ok());
    a.server.anfragen_vergessen();
    let fehler = psd2::abruf_auftrag(h, a.konto, date!(2027 - 03 - 01), JETZT)
        .err()
        .unwrap();
    assert_eq!(
        fehler.to_string(),
        "Die Zustimmung der Bank ist am 28.02.2027 abgelaufen. Bitte die Zustimmung erneuern."
    );
    assert!(a.server.anfragen().is_empty());
    psd2::aufgaben_aktualisieren(h, date!(2027 - 03 - 01)).unwrap();
    assert_eq!(
        offen()[0].titel,
        "Zustimmung der Bank für „Girokonto“ ist am 28.02.2027 abgelaufen"
    );
    let ansicht = psd2::ansicht(h, a.konto, date!(2027 - 03 - 01)).unwrap();
    assert_eq!((ansicht.schritt, ansicht.abrufbar), ("abgelaufen", false));

    // Erneuern: neue Gültigkeit, die alte Aufgabe verschwindet.
    a.sim.lock().unwrap().gueltig_bis = None; // Der Dienst nennt keine: es gilt die Einstellung.
    psd2::einstellung_setzen(h, "psd2.gueltigkeit_tage", "180").unwrap();
    let text = zustimmen(&a, datetime!(2027-03-01 10:00 UTC));
    assert!(text.contains("gilt bis zum 28.08.2027"), "{text}");
    assert!(offen().is_empty());
    assert_eq!(
        psd2::ansicht(h, a.konto, date!(2027 - 03 - 01))
            .unwrap()
            .schritt,
        "verbunden"
    );
    // Ausschalten räumt auch eine offene Aufgabe weg.
    psd2::aufgaben_aktualisieren(h, date!(2027 - 08 - 20)).unwrap();
    assert_eq!(offen().len(), 1);
    psd2::ausschalten(h, a.konto).unwrap();
    assert!(offen().is_empty());
}

#[test]
fn kennung_und_schluessel_bleiben_geheim_und_werden_geprueft() {
    let a = aufbau();
    let h = &a.t.h;
    zustimmen(&a, JETZT);
    abrufen(&a, HEUTE);
    let ansicht = psd2::ansicht(h, a.konto, HEUTE).unwrap();
    assert!(ansicht.dienst.anwendung_eingetragen && ansicht.dienst.schluessel_eingetragen);
    let alles = format!(
        "{}{}",
        serde_json::to_string(&ansicht).unwrap(),
        serde_json::to_string(&einstellungen::uebersicht(h).unwrap()).unwrap()
    );
    let kern_des_schluessels = schluessel().0.lines().nth(3).unwrap().to_string();
    assert!(!alles.contains(ANWENDUNG));
    assert!(!alles.contains(&kern_des_schluessels));
    let protokoll: String = db(h)
        .prepare("SELECT inhalt FROM protokoll")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(!protokoll.contains(ANWENDUNG) && !protokoll.contains(&kern_des_schluessels));
    // In keiner Anfrage steht der Schlüssel.
    for x in a.server.anfragen() {
        assert!(!format!("{x:?}").contains(&kern_des_schluessels));
    }

    // Unbrauchbares wird beim Eintragen abgelehnt.
    assert!(psd2::einstellung_setzen(h, "psd2.schluessel", "kein Schlüssel").is_err());
    assert!(
        psd2::einstellung_setzen(h, "psd2.anwendung", "mit leerzeichen und / zeichen").is_err()
    );
    assert!(psd2::einstellung_setzen(h, "psd2.adresse", "http://dienst.beispiel.example").is_err());
    assert!(psd2::einstellung_setzen(h, "psd2.rueckkehr_adresse", "haushaltsbuch").is_err());
    assert!(psd2::einstellung_setzen(h, "psd2.gueltigkeit_tage", "365").is_err());
    assert!(psd2::einstellung_setzen(h, "ki.schluessel", "x").is_err());
}

#[test]
fn fehler_des_dienstes_und_fehlendes_netz_sind_verstaendliche_saetze() {
    let a = aufbau();
    let h = &a.t.h;
    zustimmen(&a, JETZT);
    // Der Dienst kennt die Anwendung nicht (andere Kennung): Ablehnung als Satz, nichts gebucht.
    psd2::einstellung_setzen(h, "psd2.anwendung", "andere-anwendung").unwrap();
    let text = psd2::abrufen(&psd2::abruf_auftrag(h, a.konto, HEUTE, JETZT).unwrap())
        .err()
        .unwrap();
    assert!(
        text.starts_with("Der PSD2-Dienst lehnt den Zugang ab."),
        "{text}"
    );
    assert_eq!(stand(h, a.konto, HEUTE), 100_000);
    // Kein Netz.
    psd2::einstellung_setzen(h, "psd2.adresse", &tote_adresse()).unwrap();
    let text = psd2::abrufen(&psd2::abruf_auftrag(h, a.konto, HEUTE, JETZT).unwrap())
        .err()
        .unwrap();
    assert!(
        text.starts_with("Keine Verbindung zum PSD2-Dienst."),
        "{text}"
    );
    // Unbekannte Bank.
    psd2::einstellung_setzen(h, "psd2.adresse", &a.server.adresse).unwrap();
    psd2::einstellung_setzen(h, "psd2.anwendung", ANWENDUNG).unwrap();
    psd2::bank_setzen(h, a.konto, "Gibtesnichtbank", "DE").unwrap();
    let text = psd2::zustimmung_beginnen(&psd2::zustimmung_auftrag(h, a.konto, JETZT).unwrap())
        .err()
        .unwrap();
    assert_eq!(
        text,
        "Der PSD2-Dienst hat die Angaben nicht angenommen. Meldung des Dienstes: „ASPSP not found“"
    );
}

#[test]
fn ohne_angaben_zur_anwendung_geht_nichts_hinaus() {
    let t = gemeinsam::haushalt();
    let konto = gemeinsam::giro(&t.h, "Girokonto", 0);
    psd2::einschalten(&t.h, konto).unwrap();
    let ansicht = psd2::ansicht(&t.h, konto, HEUTE).unwrap();
    assert_eq!(ansicht.schritt, "dienst_fehlt");
    assert_eq!(ansicht.dienst.adresse, "https://api.enablebanking.com");
    assert_eq!(ansicht.dienst.gueltigkeit_tage, "90");
    psd2::bank_setzen(&t.h, konto, "Beispielbank", "DE").unwrap();
    let fehler = psd2::zustimmung_auftrag(&t.h, konto, JETZT)
        .err()
        .unwrap()
        .to_string();
    assert!(fehler.contains("Kennung und den Schlüssel"), "{fehler}");
}

#[test]
fn umsaetze_vor_dem_anfangsdatum_stecken_im_anfangssaldo() {
    let a = aufbau();
    // Das Konto beginnt erst am 26.11.2026.
    db(&a.t.h)
        .execute(
            "UPDATE konto SET anfangsdatum = '2026-11-26' WHERE id = ?1",
            [a.konto],
        )
        .unwrap();
    zustimmen(&a, JETZT);
    let text = abrufen(&a, HEUTE);
    assert_eq!(text, "2 neue Umsätze gebucht.");
    let anfrage = a
        .server
        .anfragen()
        .into_iter()
        .find(|x| x.pfad.ends_with("/transactions"))
        .unwrap();
    assert_eq!(anfrage.angabe("date_from"), Some("2026-11-27"));
    assert_eq!(stand(&a.t.h, a.konto, HEUTE), 100_000 + 180_000 - 1999);
}

/// T4: Konten mit PSD2-Dienst stehen in der Karte „Umsätze abrufen“ – mit Zustand, letztem Abruf
/// und dem Kontostand laut Bank als fertigem Satz. Abgerufen wird je Konto über den Dienst.
#[test]
fn t4_psd2_konten_fuer_die_karte_umsaetze_abrufen() {
    let a = aufbau();
    let h = &a.t.h;
    gemeinsam::giro(h, "Zweitkonto ohne Dienst", 0);
    assert!(
        psd2::abruf_konten(h, HEUTE).unwrap().is_empty(),
        "Standard: aus"
    );

    // Eingeschaltet, aber noch ohne Zustimmung: Zeile mit Hinweis auf die Einrichtung.
    psd2::einschalten(h, a.konto).unwrap();
    let liste = psd2::abruf_konten(h, HEUTE).unwrap();
    assert_eq!(liste.len(), 1, "nur das Konto mit eingeschaltetem Dienst");
    assert_eq!(liste[0].konto_id, a.konto);
    assert_eq!(liste[0].name, "Girokonto");
    assert!(!liste[0].abrufbar);
    assert_eq!(liste[0].zustand, "Bank fehlt");
    assert_eq!(
        liste[0].zuletzt,
        "Die Einrichtung im Konto ist noch nicht abgeschlossen."
    );

    // Verbunden: abrufbar, noch nie abgerufen.
    zustimmen(&a, JETZT);
    let k = &psd2::abruf_konten(h, HEUTE).unwrap()[0];
    assert!(k.abrufbar);
    assert_eq!((k.zustand.as_str(), k.ton), ("verbunden", "gut"));
    assert_eq!(k.unter, "Beispielbank · über PSD2-Dienst");
    assert_eq!(k.zuletzt, "Noch nie abgerufen");
    assert_eq!(k.saldo_satz, None);

    // Nach dem Abruf: Satz zum Kontostand, stimmt überein.
    abrufen(&a, HEUTE);
    let k = &psd2::abruf_konten(h, HEUTE).unwrap()[0];
    assert!(
        k.zuletzt.contains("3 neue Umsätze gebucht."),
        "{}",
        k.zuletzt
    );
    assert_eq!(
        k.saldo_satz.as_deref(),
        Some(
            "Kontostand laut Bank am 30.11.2026: 2.737,51 € – stimmt mit dem Haushaltsbuch überein."
        )
    );
    assert_eq!(k.saldo_stimmt, Some(true));

    // Weicht die Bank ab, nennt der Satz beide Stände.
    a.sim.lock().unwrap().saldo = "2700.00";
    abrufen(&a, HEUTE);
    let k = &psd2::abruf_konten(h, HEUTE).unwrap()[0];
    assert_eq!(
        k.saldo_satz.as_deref(),
        Some("Kontostand laut Bank am 30.11.2026: 2.700,00 €, im Haushaltsbuch 2.737,51 €.")
    );
    assert_eq!(k.saldo_stimmt, Some(false));

    // Abgelaufene Zustimmung: nicht mehr abrufbar, mit Grund.
    let spaeter = date!(2027 - 03 - 01);
    let k = &psd2::abruf_konten(h, spaeter).unwrap()[0];
    assert!(!k.abrufbar);
    assert_eq!(k.zustand, "Zustimmung abgelaufen");

    // Ausgeschaltet: verschwindet aus der Karte.
    psd2::ausschalten(h, a.konto).unwrap();
    assert!(psd2::abruf_konten(h, HEUTE).unwrap().is_empty());
    drop(a.server);
}
