//! S3 · Direkter Bankabruf per FinTS 3.0 (PIN/TAN) – **nur lesend**: Kontostand und Umsätze.
//!
//! Das Programm kennt keine Segmente für Überweisungen, Lastschriften, Daueraufträge oder sonst
//! etwas, das Geld bewegt (siehe `bankabruf/dialog.rs`). Es löst nie eine Zahlung aus.
//!
//! **Ablauf in drei Teilen**, damit das Netz nie unter der Sperre des Haushalts läuft:
//! 1. [`auftrag_lesen`] – kurz mit dem Haushalt: Zugang, Konten, Zeitraum, Produktnummer.
//! 2. [`starten`] / [`Laufend::tan`] / [`Laufend::weiter`] – ohne Haushalt: Dialog mit der Bank.
//!    Will die Bank eine TAN oder eine Freigabe in der App, bleibt der Dialog als [`Laufend`]
//!    offen (Zeitlimit `fints.tan_warten_minuten`).
//! 3. [`eintragen`] – kurz mit dem Haushalt: Umsätze über `auszug::buchen` (Herkunft „abruf“,
//!    Dubletten wie beim Import), Saldo der Bank zum Vergleich (kein Nachweis – das bleibt der
//!    Kontoauszug), Kundensystem-ID, TAN-Verfahren und Konten der Bank für den Bankzugang.
//!
//! **Geheimnisse:** Die PIN wird bei jedem Abruf abgefragt, nie gespeichert, nie protokolliert und
//! nach dem Abruf im Speicher überschrieben ([`Geheim`]). Die Produktregistrierungsnummer
//! (`fints.produktnummer`) und die Benutzerkennung liegen nur in der verschlüsselten Haushaltsdatei.
//!
//! Zeitraum: seit dem letzten Abruf minus `fints.ueberlappung_tage` (Standard 14), beim ersten
//! Abruf `fints.erster_abruf_tage` (Standard 90) – nie vor das Anfangsdatum des Kontos.

pub mod dialog;
pub mod mt940;
pub mod nachricht;
pub mod tan;

pub use dialog::{
    Abrufergebnis, BankKonto, Format, KontoErgebnis, KontoWunsch, Zugangsdaten, adresse_pruefen,
};
pub use tan::{Geheim, TanBild, TanFrage, TanVerfahren};

use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::auszug::{self, Auszug, HerkunftArt, Herkunftsangabe, KontoHinweis, iban_normal};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{self, Kennzahl};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use time::OffsetDateTime;

const PRODUKTNUMMER: &str = "fints.produktnummer";

/// Wo man die Produktnummer bekommt (steht im Bankzugang und auf der Karte im Eingang).
pub const PRODUKTNUMMER_ERKLAERUNG: &str = "Die FinTS-Produktregistrierungsnummer bekommt man kostenlos bei der Registrierung des FinTS-Produkts bei der Deutschen Kreditwirtschaft. Jeder Haushalt trägt seine eigene Nummer ein; sie gilt für alle Konten und liegt nur verschlüsselt in der Haushaltsdatei.";

const NUR_LESEN_HINWEIS: &str = "Das Programm liest nur Kontostand und Umsätze – Zahlungen löst es nie aus. Die PIN wird bei jedem Abruf abgefragt und nie gespeichert.";

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "bankabruf.…").
/// „Kontostand weicht ab“ ist nur ein Hinweis; erledigt wird er von `aufgaben::beantworten`.
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

fn zahl_einstellung(h: &Haushalt, schluessel: &str, standard: i64, bereich: (i64, i64)) -> i64 {
    einstellungen::lesen(h, schluessel)
        .ok()
        .and_then(|w| w.trim().parse::<i64>().ok())
        .filter(|z| (bereich.0..=bereich.1).contains(z))
        .unwrap_or(standard)
}

fn produktnummer(h: &Haushalt) -> Ergebnis<String> {
    Ok(einstellungen::lesen(h, PRODUKTNUMMER)?.trim().to_string())
}

/// Trägt die Produktregistrierungsnummer ein (geheime Einstellung). Leer löscht sie.
pub fn produktnummer_setzen(h: &Haushalt, wert: &str) -> Ergebnis<String> {
    let wert = wert.trim();
    if wert.is_empty() {
        einstellungen::zuruecksetzen(h, PRODUKTNUMMER)?;
        return Ok("Produktnummer entfernt. Ohne sie ist kein Bankabruf möglich.".into());
    }
    if wert.len() > 30 || !wert.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(Fehler::Ungueltig(
            "Die Produktnummer besteht aus Buchstaben und Ziffern (höchstens 30 Zeichen).".into(),
        ));
    }
    einstellungen::setzen(h, PRODUKTNUMMER, wert)?;
    Ok("Produktnummer gespeichert.".into())
}

// ───────────────────────────── Bankzugang ─────────────────────────────

/// Felder des Bankzugangs, alles als Text wie im Formular.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankzugangEingabe {
    pub blz: String,
    pub adresse: String,
    pub benutzerkennung: String,
    /// Code des TAN-Verfahrens aus der Liste der Bank; leer = noch nicht gewählt.
    #[serde(default)]
    pub tan_verfahren: String,
    #[serde(default)]
    pub tan_medium: String,
    /// IBAN aus der Kontenliste der Bank; leer = IBAN des Kontos.
    #[serde(default)]
    pub bank_iban: String,
}

struct Zugang {
    konto_id: i64,
    konto_name: String,
    konto_bank: String,
    konto_iban: String,
    anfangsdatum: Tag,
    e: BankzugangEingabe,
    system_id: String,
    bankname: String,
    verfahren: Vec<TanVerfahren>,
    konten: Vec<BankKonto>,
    geprueft: Option<String>,
}

impl Zugang {
    fn anmeldung(&self) -> (&str, &str, &str) {
        (&self.e.adresse, &self.e.blz, &self.e.benutzerkennung)
    }

    fn bank_text(&self) -> String {
        if self.bankname.is_empty() {
            if self.konto_bank.is_empty() {
                format!("BLZ {}", self.e.blz)
            } else {
                self.konto_bank.clone()
            }
        } else {
            self.bankname.clone()
        }
    }

    fn iban(&self) -> String {
        let i = if self.e.bank_iban.is_empty() {
            &self.konto_iban
        } else {
            &self.e.bank_iban
        };
        iban_normal(i)
    }
}

const ZUGANG_SQL: &str = "SELECT z.konto_id, k.name, k.bank, COALESCE(k.iban, ''), k.anfangsdatum,
        z.blz, z.adresse, z.benutzerkennung, z.tan_verfahren, z.tan_medium, z.bank_iban,
        z.system_id, z.bankname, z.verfahren_json, z.konten_json, z.geprueft
 FROM bank_zugang z JOIN konto k ON k.id = z.konto_id
 WHERE k.aktiv = 1";

fn zugang_aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Zugang> {
    let anfang: String = r.get(4)?;
    let verfahren: String = r.get(13)?;
    let konten: String = r.get(14)?;
    Ok(Zugang {
        konto_id: r.get(0)?,
        konto_name: r.get(1)?,
        konto_bank: r.get(2)?,
        konto_iban: r.get(3)?,
        anfangsdatum: datum::lesen(&anfang).unwrap_or(Tag::MIN),
        e: BankzugangEingabe {
            blz: r.get(5)?,
            adresse: r.get(6)?,
            benutzerkennung: r.get(7)?,
            tan_verfahren: r.get(8)?,
            tan_medium: r.get(9)?,
            bank_iban: r.get(10)?,
        },
        system_id: r.get(11)?,
        bankname: r.get(12)?,
        verfahren: serde_json::from_str(&verfahren).unwrap_or_default(),
        konten: serde_json::from_str(&konten).unwrap_or_default(),
        geprueft: r.get(15)?,
    })
}

/// Alle eingerichteten Zugänge aktiver Konten, in der Reihenfolge der Kontenliste.
fn zugaenge(h: &Haushalt) -> Ergebnis<Vec<Zugang>> {
    let mut stmt = h
        .conn
        .prepare(&format!("{ZUGANG_SQL} ORDER BY k.sortierung, k.id"))?;
    let liste = stmt
        .query_map([], zugang_aus_zeile)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

fn zugang(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Zugang>> {
    Ok(h.conn
        .query_row(
            &format!("{ZUGANG_SQL} AND z.konto_id = ?1"),
            params![konto_id],
            zugang_aus_zeile,
        )
        .optional()?)
}

fn konto_name(h: &Haushalt, konto_id: i64) -> Ergebnis<String> {
    h.conn
        .query_row(
            "SELECT name FROM konto WHERE id = ?1 AND aktiv = 1",
            params![konto_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gibt es nicht (mehr).".into()))
}

/// Richtet den Bankzugang eines Kontos ein oder ändert ihn. Setzt `konto.zugang = 'fints'`.
/// Ändert sich die Anmeldung (Adresse, BLZ, Benutzerkennung), gilt alles von der Bank Gemeldete
/// nicht mehr: Kundensystem-ID, Verfahren und Konten werden neu geholt.
pub fn zugang_speichern(h: &Haushalt, konto_id: i64, e: &BankzugangEingabe) -> Ergebnis<String> {
    h.schreibbar()?;
    let name = konto_name(h, konto_id)?;
    let blz: String = e.blz.chars().filter(|c| !c.is_whitespace()).collect();
    if blz.len() != 8 || !blz.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Fehler::Ungueltig("Die Bankleitzahl hat 8 Ziffern.".into()));
    }
    let adresse = adresse_pruefen(&e.adresse).map_err(Fehler::Ungueltig)?;
    let benutzer = e.benutzerkennung.trim();
    if benutzer.is_empty()
        || benutzer.chars().count() > 30
        || benutzer.chars().any(char::is_control)
    {
        return Err(Fehler::Ungueltig(
            "Bitte die Benutzerkennung (Anmeldename oder Legitimations-ID) fürs Online-Banking eingeben.".into(),
        ));
    }
    let medium = e.tan_medium.trim();
    if medium.chars().count() > 32 || medium.chars().any(char::is_control) {
        return Err(Fehler::Ungueltig(
            "Der Name des TAN-Geräts ist zu lang.".into(),
        ));
    }
    let alt = zugang(h, konto_id)?;
    let gleiche_anmeldung = alt.as_ref().is_some_and(|a| {
        a.e.blz == blz && a.e.adresse == adresse && a.e.benutzerkennung == benutzer
    });
    let (verfahren, konten) = match &alt {
        Some(a) if gleiche_anmeldung => (a.verfahren.clone(), a.konten.clone()),
        _ => (Vec::new(), Vec::new()),
    };
    let code = e.tan_verfahren.trim();
    if !code.is_empty() && !verfahren.iter().any(|v| v.code == code) {
        return Err(Fehler::Ungueltig(
            "Dieses TAN-Verfahren bietet die Bank nicht an. Bitte zuerst „Verbindung prüfen“."
                .into(),
        ));
    }
    let bank_iban = iban_normal(&e.bank_iban);
    if !bank_iban.is_empty() && !konten.iter().any(|k| iban_normal(&k.iban) == bank_iban) {
        return Err(Fehler::Ungueltig(
            "Dieses Konto steht nicht in der Kontenliste der Bank.".into(),
        ));
    }
    let punkt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO bank_zugang(konto_id, blz, adresse, benutzerkennung, tan_verfahren, tan_medium,
                                 bank_iban, erstellt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(konto_id) DO UPDATE SET blz = excluded.blz, adresse = excluded.adresse,
             benutzerkennung = excluded.benutzerkennung, tan_verfahren = excluded.tan_verfahren,
             tan_medium = excluded.tan_medium, bank_iban = excluded.bank_iban",
        params![
            konto_id,
            blz,
            adresse,
            benutzer,
            code,
            medium,
            bank_iban,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    if !gleiche_anmeldung {
        h.conn.execute(
            "UPDATE bank_zugang SET system_id = '', bankname = '', verfahren_json = '[]',
                    konten_json = '[]', geprueft = NULL, tan_verfahren = '', bank_iban = ''
             WHERE konto_id = ?1",
            params![konto_id],
        )?;
        // Eine schon bekannte Anmeldung (anderes Konto derselben Bank) übernehmen.
        h.conn.execute(
            "UPDATE bank_zugang SET (system_id, bankname, verfahren_json, konten_json, geprueft, tan_verfahren) =
                 (SELECT a.system_id, a.bankname, a.verfahren_json, a.konten_json, a.geprueft, a.tan_verfahren
                  FROM bank_zugang a JOIN konto k ON k.id = a.konto_id
                  WHERE k.aktiv = 1 AND a.konto_id <> ?1 AND a.blz = ?2 AND a.adresse = ?3
                        AND a.benutzerkennung = ?4 AND a.system_id <> '' LIMIT 1)
             WHERE konto_id = ?1 AND EXISTS (
                  SELECT 1 FROM bank_zugang a JOIN konto k ON k.id = a.konto_id
                  WHERE k.aktiv = 1 AND a.konto_id <> ?1 AND a.blz = ?2 AND a.adresse = ?3
                        AND a.benutzerkennung = ?4 AND a.system_id <> '')",
            params![konto_id, blz, adresse, benutzer],
        )?;
    }
    h.conn.execute(
        "UPDATE konto SET zugang = 'fints' WHERE id = ?1",
        params![konto_id],
    )?;
    let text = format!("Bankzugang für „{name}“ gespeichert.");
    h.protokollieren(Quelle::Hand, "bankabruf", &text)?;
    punkt.commit()?;
    Ok(text)
}

/// Entfernt den Bankzugang. Das Konto bekommt Umsätze danach über Auszüge und Exporte.
pub fn zugang_entfernen(h: &Haushalt, konto_id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let name = konto_name(h, konto_id)?;
    let punkt = h.schritt()?;
    h.conn.execute(
        "DELETE FROM bank_zugang WHERE konto_id = ?1",
        params![konto_id],
    )?;
    h.conn.execute(
        "UPDATE konto SET zugang = 'auszug' WHERE id = ?1 AND zugang = 'fints'",
        params![konto_id],
    )?;
    let text = format!("Bankzugang für „{name}“ entfernt.");
    h.protokollieren(Quelle::Hand, "bankabruf", &text)?;
    punkt.commit()?;
    Ok(text)
}

// ───────────────────────────── Ansichten ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Auswahl {
    pub wert: String,
    pub text: String,
    /// Nur bei TAN-Verfahren: Die Bank will den Namen des TAN-Geräts wissen.
    pub medium_noetig: bool,
}

/// Abschnitt „Bankzugang“ im Seitenpanel eines Kontos.
#[derive(Clone, Debug, Serialize)]
pub struct BankzugangAnsicht {
    pub konto_id: i64,
    pub eingerichtet: bool,
    pub eingabe: BankzugangEingabe,
    /// TAN-Verfahren der Bank; leer, solange die Verbindung nicht geprüft ist.
    pub verfahren: Vec<Auswahl>,
    /// Konten laut Bank, z. B. „DE00 … · Girokonto“.
    pub bank_konten: Vec<Auswahl>,
    pub produktnummer_eingetragen: bool,
    pub produktnummer_erklaerung: String,
    /// z. B. „Verbindung geprüft am 30.11.2026 · Musterbank“.
    pub stand: String,
    /// z. B. „Zuletzt abgerufen am 30.11.2026.“ oder „Noch nie abgerufen.“
    pub zuletzt: String,
    pub hinweis: String,
    pub nur_lesen: bool,
}

fn iban_anzeigen(iban: &str) -> String {
    let i = iban_normal(iban);
    i.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// „2026-11-28“ (oder ein Zeitpunkt) → „28.11.2026“.
fn tag_anzeigen(text: &str) -> String {
    datum::lesen(text.get(..10).unwrap_or(text))
        .map(datum::anzeigen)
        .unwrap_or_default()
}

pub fn bankzugang_ansicht(h: &Haushalt, konto_id: i64) -> Ergebnis<BankzugangAnsicht> {
    konto_name(h, konto_id)?;
    let produkt = !produktnummer(h)?.is_empty();
    let z = zugang(h, konto_id)?;
    let letzter = letzter_abruf(h, konto_id)?;
    let zuletzt = match &letzter {
        Some(a) => format!("Zuletzt abgerufen am {}.", datum::anzeigen(a.tag)),
        None => "Noch nie abgerufen.".into(),
    };
    let Some(z) = z else {
        return Ok(BankzugangAnsicht {
            konto_id,
            eingerichtet: false,
            eingabe: BankzugangEingabe::default(),
            verfahren: vec![],
            bank_konten: vec![],
            produktnummer_eingetragen: produkt,
            produktnummer_erklaerung: PRODUKTNUMMER_ERKLAERUNG.into(),
            stand: "Noch kein Bankzugang. Bankleitzahl, FinTS-Adresse und Benutzerkennung stehen in den Unterlagen der Bank zum Online-Banking mit Finanzsoftware.".into(),
            zuletzt,
            hinweis: NUR_LESEN_HINWEIS.into(),
            nur_lesen: h.ist_nur_lesend(),
        });
    };
    let stand = match &z.geprueft {
        Some(t) => format!(
            "Verbindung geprüft am {} · {}",
            tag_anzeigen(t),
            z.bank_text()
        ),
        None => {
            "Noch nicht geprüft. „Verbindung prüfen“ holt TAN-Verfahren und Konten der Bank.".into()
        }
    };
    Ok(BankzugangAnsicht {
        konto_id,
        eingerichtet: true,
        verfahren: z
            .verfahren
            .iter()
            .map(|v| Auswahl {
                wert: v.code.clone(),
                text: v.name.clone(),
                medium_noetig: v.medium_noetig,
            })
            .collect(),
        bank_konten: z
            .konten
            .iter()
            .filter(|k| !k.iban.is_empty())
            .map(|k| Auswahl {
                wert: k.iban.clone(),
                text: [iban_anzeigen(&k.iban), k.name.clone()]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                medium_noetig: false,
            })
            .collect(),
        eingabe: z.e,
        produktnummer_eingetragen: produkt,
        produktnummer_erklaerung: PRODUKTNUMMER_ERKLAERUNG.into(),
        stand,
        zuletzt,
        hinweis: NUR_LESEN_HINWEIS.into(),
        nur_lesen: h.ist_nur_lesend(),
    })
}

/// Kontostand laut Bank neben dem Stand im Haushaltsbuch am selben Tag.
#[derive(Clone, Debug, Serialize)]
pub struct Vergleich {
    /// z. B. „Bank meldet am 30.11.2026“
    pub bank_text: String,
    pub bank: BetragAnzeige,
    /// Kennzahl-Name für `data-kennzahl`, z. B. „bank_saldo:3“.
    pub bank_schluessel: String,
    /// Kontostand im Haushaltsbuch am selben Tag, aus `rechnen::kontostand` (mit Rechenweg).
    pub buch: Kennzahl,
    pub stimmt: bool,
    /// Kurz, z. B. „stimmt überein“ oder „Unterschied −12,50 €“.
    pub urteil: String,
    /// Fertiger Satz für den Eingang: „Bank meldet am 27.11.2026 1.234,56 €, im Haushaltsbuch 1.234,56 €.“
    pub satz: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AbrufKonto {
    pub konto_id: i64,
    pub name: String,
    /// z. B. „Musterbank · DE00 0123 …“
    pub unter: String,
    /// „Zuletzt abgerufen am 30.11.2026“ oder „Noch nie abgerufen“.
    pub zuletzt: String,
    pub vergleich: Option<Vergleich>,
}

/// Konten derselben Anmeldung: ein Dialog, eine PIN.
#[derive(Clone, Debug, Serialize)]
pub struct AbrufGruppe {
    /// Kennung für `bankabruf_starten` (ein Konto der Gruppe).
    pub konto_id: i64,
    /// z. B. „PIN für Musterbank“
    pub titel: String,
    /// z. B. „Gemeinschaftskonto und Girokonto Tom · Benutzerkennung tom-lena“
    pub text: String,
}

/// Karte „Umsätze abrufen“ im Eingang.
#[derive(Clone, Debug, Serialize)]
pub struct AbrufAnsicht {
    pub produktnummer_fehlt: bool,
    /// Erklärung, wenn kein Abruf möglich ist (keine Produktnummer, kein Zugang); sonst leer.
    pub hinweis: String,
    /// Wohin „→“ springt: Konto, in dessen Seitenpanel Bankzugang und Produktnummer stehen.
    pub einrichten_konto_id: Option<i64>,
    pub konten: Vec<AbrufKonto>,
    pub gruppen: Vec<AbrufGruppe>,
    pub nur_lesen: bool,
}

struct LetzterAbruf {
    tag: Tag,
    saldo: Option<(Cent, Tag)>,
}

fn letzter_abruf(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<LetzterAbruf>> {
    let zeile: Option<(String, Option<i64>, Option<String>)> = h
        .conn
        .query_row(
            "SELECT tag, bank_saldo_cent, saldo_tag FROM bank_abruf WHERE konto_id = ?1
             ORDER BY tag DESC, id DESC LIMIT 1",
            params![konto_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(zeile.and_then(|(tag, cent, saldo_tag)| {
        Some(LetzterAbruf {
            tag: datum::lesen(&tag)?,
            saldo: cent
                .zip(saldo_tag.as_deref().and_then(datum::lesen))
                .map(|(c, t)| (Cent::new(c), t)),
        })
    }))
}

/// Vergleicht den Saldo der Bank mit dem Kontostand im Haushaltsbuch am selben Tag.
pub fn vergleich(
    h: &Haushalt,
    konto_id: i64,
    bank: Cent,
    tag: Tag,
    heute: Tag,
) -> Ergebnis<Vergleich> {
    let mut buch = rechnen::kontostand(h, konto_id, tag)?;
    if tag != heute {
        // Ein anderer Tag ist eine andere Zahl als der Kontostand heute.
        buch.schluessel = format!("{}:{}", buch.schluessel, datum::iso(tag));
    }
    let differenz = Cent::new(buch.betrag.cent) - bank;
    let stimmt = differenz == Cent::NULL;
    Ok(Vergleich {
        bank_text: format!("Bank meldet am {}", datum::anzeigen(tag)),
        bank: bank.into(),
        bank_schluessel: format!("bank_saldo:{konto_id}"),
        satz: format!(
            "Bank meldet am {} {}, im Haushaltsbuch {}.",
            datum::anzeigen(tag),
            bank.anzeigen(),
            buch.betrag.text
        ),
        buch,
        stimmt,
        urteil: if stimmt {
            "stimmt überein".into()
        } else {
            format!("Unterschied {}", differenz.anzeigen())
        },
    })
}

fn aufzaehlen(namen: &[String]) -> String {
    match namen {
        [] => String::new(),
        [eins] => eins.clone(),
        [vorne @ .., letztes] => format!("{} und {letztes}", vorne.join(", ")),
    }
}

/// Gruppiert Zugänge nach Anmeldung (Adresse, BLZ, Benutzerkennung), in Kontenreihenfolge.
fn gruppieren(liste: &[Zugang]) -> Vec<Vec<&Zugang>> {
    let mut gruppen: Vec<Vec<&Zugang>> = Vec::new();
    for z in liste {
        match gruppen
            .iter_mut()
            .find(|g| g[0].anmeldung() == z.anmeldung())
        {
            Some(g) => g.push(z),
            None => gruppen.push(vec![z]),
        }
    }
    gruppen
}

pub fn abruf_ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<AbrufAnsicht> {
    let liste = zugaenge(h)?;
    let fehlt = produktnummer(h)?.is_empty();
    let erstes_konto: Option<i64> = h
        .conn
        .query_row(
            "SELECT id FROM konto WHERE aktiv = 1 ORDER BY zugang <> 'fints', sortierung, id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let mut konten = Vec::new();
    for z in &liste {
        let letzter = letzter_abruf(h, z.konto_id)?;
        let vergleich = match letzter.as_ref().and_then(|l| l.saldo) {
            Some((cent, tag)) => Some(vergleich(h, z.konto_id, cent, tag, heute)?),
            None => None,
        };
        let iban = z.iban();
        konten.push(AbrufKonto {
            konto_id: z.konto_id,
            name: z.konto_name.clone(),
            unter: [z.bank_text(), iban_anzeigen(&iban)]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            zuletzt: match &letzter {
                Some(l) => format!("Zuletzt abgerufen am {}", datum::anzeigen(l.tag)),
                None => "Noch nie abgerufen".into(),
            },
            vergleich,
        });
    }
    let gruppen = gruppieren(&liste)
        .into_iter()
        .map(|g| AbrufGruppe {
            konto_id: g[0].konto_id,
            titel: format!("PIN für {}", g[0].bank_text()),
            text: format!(
                "{} · Benutzerkennung {}",
                aufzaehlen(&g.iter().map(|z| z.konto_name.clone()).collect::<Vec<_>>()),
                g[0].e.benutzerkennung
            ),
        })
        .collect();
    let hinweis = if liste.is_empty() {
        "Noch kein Konto mit Bankzugang. Umsätze und Kontostand lassen sich direkt bei der Bank abrufen (FinTS), sobald im Konto ein Bankzugang eingerichtet ist.".to_string()
    } else if fehlt {
        format!("Für den Abruf fehlt noch die FinTS-Produktnummer. {PRODUKTNUMMER_ERKLAERUNG}")
    } else {
        String::new()
    };
    Ok(AbrufAnsicht {
        produktnummer_fehlt: fehlt,
        hinweis,
        einrichten_konto_id: liste.first().map(|z| z.konto_id).or(erstes_konto),
        konten,
        gruppen,
        nur_lesen: h.ist_nur_lesend(),
    })
}

// ───────────────────────────── Ablauf ─────────────────────────────

/// Was nach dem Abruf zum Eintragen gebraucht wird. Ohne Geheimnisse.
#[derive(Clone, Debug)]
pub struct AuftragKopf {
    pub konto_ids: Vec<i64>,
    pub bankname: String,
    pub nur_pruefen: bool,
    pub warten: Duration,
}

/// Auftrag für einen Dialog: Teil 1 des Ablaufs, aus dem Haushalt gelesen.
pub struct Auftrag {
    pub kopf: AuftragKopf,
    pub zugang: Zugangsdaten,
    pub wuensche: Vec<KontoWunsch>,
}

/// Liest, was für den Abruf (oder nur die Verbindungsprüfung) der Anmeldung dieses Kontos nötig ist.
/// Alle Konten mit derselben Anmeldung werden zusammen abgerufen.
pub fn auftrag_lesen(
    h: &Haushalt,
    heute: Tag,
    konto_id: i64,
    nur_pruefen: bool,
) -> Ergebnis<Auftrag> {
    h.schreibbar()?;
    let produkt = produktnummer(h)?;
    if produkt.is_empty() {
        return Err(Fehler::Ungueltig(format!(
            "Für den Bankabruf fehlt die FinTS-Produktnummer. Sie wird einmal im Bankzugang eines Kontos eingetragen (Einstellungen › Konten und Banken). {PRODUKTNUMMER_ERKLAERUNG}"
        )));
    }
    let eigener = zugang(h, konto_id)?.ok_or_else(|| {
        Fehler::Ungueltig("Für dieses Konto ist noch kein Bankzugang eingerichtet.".into())
    })?;
    let alle = zugaenge(h)?;
    let gruppe: Vec<&Zugang> = alle
        .iter()
        .filter(|z| z.anmeldung() == eigener.anmeldung())
        .collect();
    let ueberlappung = zahl_einstellung(h, "fints.ueberlappung_tage", 14, (0, 365));
    let erster = zahl_einstellung(h, "fints.erster_abruf_tage", 90, (1, 3650));
    let mut wuensche = Vec::new();
    if !nur_pruefen {
        for z in &gruppe {
            let iban = z.iban();
            if iban.is_empty() {
                return Err(Fehler::Ungueltig(format!(
                    "Für „{}“ fehlt die IBAN. Bitte im Bankzugang „Verbindung prüfen“ und das Konto der Bank wählen.",
                    z.konto_name
                )));
            }
            let bisher: Option<String> = h
                .conn
                .query_row(
                    "SELECT max(bis) FROM bank_abruf WHERE konto_id = ?1",
                    params![z.konto_id],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            let von = match bisher.as_deref().and_then(datum::lesen) {
                Some(bis) => bis - time::Duration::days(ueberlappung),
                None => heute - time::Duration::days(erster),
            };
            // Vor dem Anfangsdatum steckt alles im Anfangssaldo.
            let von = von
                .max(z.anfangsdatum.next_day().unwrap_or(z.anfangsdatum))
                .min(heute);
            wuensche.push(KontoWunsch {
                konto_id: z.konto_id,
                iban,
                von,
                bis: heute,
            });
        }
    }
    let erster_wert = |f: fn(&Zugang) -> &str| {
        std::iter::once(&eigener)
            .chain(gruppe.iter().copied())
            .map(f)
            .find(|t| !t.is_empty())
            .map(str::to_string)
    };
    let zugang = Zugangsdaten {
        adresse: eigener.e.adresse.clone(),
        blz: eigener.e.blz.clone(),
        benutzer: eigener.e.benutzerkennung.clone(),
        produkt,
        system_id: erster_wert(|z| &z.system_id),
        tan_verfahren: erster_wert(|z| &z.e.tan_verfahren),
        tan_medium: erster_wert(|z| &z.e.tan_medium),
        bekannte_verfahren: gruppe
            .iter()
            .map(|z| z.verfahren.clone())
            .find(|v| !v.is_empty())
            .unwrap_or_default(),
        zeitlimit_s: zahl_einstellung(h, "fints.zeitlimit_sekunden", 60, (5, 600)) as u64,
    };
    Ok(Auftrag {
        kopf: AuftragKopf {
            konto_ids: gruppe.iter().map(|z| z.konto_id).collect(),
            bankname: eigener.bank_text(),
            nur_pruefen,
            warten: Duration::from_secs(
                zahl_einstellung(h, "fints.tan_warten_minuten", 5, (1, 30)) as u64 * 60,
            ),
        },
        zugang,
        wuensche,
    })
}

/// Ein Dialog, der auf TAN oder Freigabe wartet. Hält die PIN bis zum Ende; verwerfen löscht sie.
pub struct Laufend {
    sitzung: Box<dialog::Sitzung>,
    pub kopf: AuftragKopf,
    zuletzt: Instant,
}

/// Wie es nach einem Schritt weitergeht.
pub enum Schritt {
    Frage(Laufend, TanFrage),
    Fertig(AuftragKopf, Box<Abrufergebnis>),
}

fn schritt(kopf: AuftragKopf, w: dialog::Weiter) -> Schritt {
    match w {
        dialog::Weiter::Frage(sitzung, frage) => Schritt::Frage(
            Laufend {
                sitzung,
                kopf,
                zuletzt: Instant::now(),
            },
            frage,
        ),
        dialog::Weiter::Fertig(ergebnis) => Schritt::Fertig(kopf, ergebnis),
    }
}

/// Teil 2: Dialog mit der Bank. Läuft ohne Haushalt (Netzwerk).
pub fn starten(auftrag: Auftrag, pin: Geheim) -> Ergebnis<Schritt> {
    let Auftrag {
        kopf,
        zugang,
        wuensche,
    } = auftrag;
    let w = dialog::Sitzung::starten(zugang, pin, wuensche, kopf.nur_pruefen)?;
    Ok(schritt(kopf, w))
}

impl Laufend {
    /// Ist die Rückfrage zu alt? Dann verwerfen.
    pub fn abgelaufen(&self) -> bool {
        self.zuletzt.elapsed() > self.kopf.warten
    }

    pub fn tan(self, tan: Geheim) -> Ergebnis<Schritt> {
        let kopf = self.kopf;
        Ok(schritt(kopf, self.sitzung.tan_eingeben(tan)?))
    }

    /// Bei Freigabe in der App: nachfragen.
    pub fn weiter(self) -> Ergebnis<Schritt> {
        let kopf = self.kopf;
        Ok(schritt(kopf, self.sitzung.weiter()?))
    }

    pub fn abbrechen(self) {
        self.sitzung.abbrechen();
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct KontoBericht {
    pub konto_id: i64,
    pub name: String,
    pub text: String,
    pub neu: usize,
    pub schon_vorhanden: usize,
}

/// Ergebnis als Sätze für die Oberfläche.
#[derive(Clone, Debug, Serialize)]
pub struct AbrufBericht {
    pub erfolg: bool,
    pub text: String,
    pub konten: Vec<KontoBericht>,
}

/// Was die Oberfläche nach einem Schritt zeigt.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum AbrufSchritt {
    /// Rückfrage mittig: TAN eingeben oder in der App freigeben.
    Tan {
        titel: String,
        verfahren: String,
        text: String,
        entkoppelt: bool,
        abstand_ms: u64,
        /// T4: Grafik der Bank (photoTAN, QR-Code) als geprüftes Bild, sonst `None`.
        bild: Option<TanBild>,
        /// T4: Satz, wenn die Bank etwas schickt, das das Programm nicht zeigt (Flickercode).
        hinweis: Option<String>,
    },
    Fertig {
        bericht: AbrufBericht,
    },
}

impl AbrufSchritt {
    pub fn frage(kopf: &AuftragKopf, f: &TanFrage) -> AbrufSchritt {
        AbrufSchritt::Tan {
            titel: if f.entkoppelt {
                format!("Freigabe für {}", kopf.bankname)
            } else {
                format!("TAN für {}", kopf.bankname)
            },
            verfahren: f.verfahren.clone(),
            text: f.text.clone(),
            entkoppelt: f.entkoppelt,
            abstand_ms: f.abstand_ms,
            bild: f.bild.clone(),
            hinweis: f.hinweis.clone(),
        }
    }
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Teil 3: trägt das Ergebnis ein. Bucht über `auszug::buchen` (Herkunft „abruf“); derselbe
/// Zeitraum zweimal abgerufen bucht nichts doppelt.
pub fn eintragen(
    h: &Haushalt,
    heute: Tag,
    kopf: &AuftragKopf,
    ergebnis: &Abrufergebnis,
) -> Ergebnis<AbrufBericht> {
    h.schreibbar()?;
    let punkt = h.schritt()?;
    let bank = &ergebnis.bank;
    let ids = kopf
        .konto_ids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let jetzt = zeit_schreiben(OffsetDateTime::now_utc());
    let angeboten = bank.angebotene();
    // Gemeldetes für alle Konten dieser Anmeldung merken.
    h.conn.execute(
        &format!(
            "UPDATE bank_zugang SET
                 system_id = CASE WHEN ?1 <> '' THEN ?1 ELSE system_id END,
                 bankname = CASE WHEN ?2 <> '' THEN ?2 ELSE bankname END,
                 verfahren_json = CASE WHEN ?3 THEN ?4 ELSE verfahren_json END,
                 konten_json = CASE WHEN ?5 THEN ?6 ELSE konten_json END,
                 tan_verfahren = CASE WHEN tan_verfahren = '' THEN ?7 ELSE tan_verfahren END,
                 geprueft = ?8
             WHERE konto_id IN ({ids})"
        ),
        params![
            bank.system_id.clone().unwrap_or_default(),
            bank.bankname,
            !bank.verfahren.is_empty(),
            serde_json::to_string(&angeboten)?,
            !bank.konten.is_empty(),
            serde_json::to_string(&bank.konten)?,
            bank.benutzt.clone().unwrap_or_default(),
            datum::iso(heute)
        ],
    )?;
    let bankname = if bank.bankname.is_empty() {
        kopf.bankname.clone()
    } else {
        bank.bankname.clone()
    };
    // Konten ohne gewähltes Bankkonto: über die IBAN zuordnen (passt sie, ist nichts zu tun).
    if let Some(problem) = &ergebnis.problem {
        h.protokollieren(Quelle::Automatik, "bankabruf", problem)?;
        punkt.commit()?;
        return Ok(AbrufBericht {
            erfolg: false,
            text: problem.clone(),
            konten: vec![],
        });
    }
    if ergebnis.nur_pruefen {
        let namen: Vec<String> = angeboten.iter().map(|v| format!("„{}“", v.name)).collect();
        let mut text = format!(
            "Verbindung steht: {bankname}, {} bei der Bank.",
            mehrzahl(bank.konten.len(), "Konto", "Konten")
        );
        if !namen.is_empty() {
            text.push_str(&format!(" TAN-Verfahren: {}.", aufzaehlen(&namen)));
        }
        h.protokollieren(Quelle::Hand, "bankabruf", &text)?;
        punkt.commit()?;
        return Ok(AbrufBericht {
            erfolg: true,
            text,
            konten: vec![],
        });
    }

    let mut konten = Vec::new();
    for k in &ergebnis.konten {
        let (name, anfang): (String, String) = h.conn.query_row(
            "SELECT name, anfangsdatum FROM konto WHERE id = ?1",
            params![k.konto_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let anfang = datum::lesen(&anfang).unwrap_or(Tag::MIN);
        let umsaetze: Vec<_> = k
            .umsaetze
            .iter()
            .filter(|u| u.datum > anfang)
            .cloned()
            .collect();
        let uebergangen = k.umsaetze.len() - umsaetze.len();
        let bis = umsaetze
            .iter()
            .map(|u| u.datum)
            .chain([k.bis])
            .max()
            .unwrap_or(k.bis);
        let iban: Option<String> = h
            .conn
            .query_row(
                "SELECT COALESCE(NULLIF(z.bank_iban, ''), k.iban) FROM konto k
                 LEFT JOIN bank_zugang z ON z.konto_id = k.id WHERE k.id = ?1",
                params![k.konto_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let auszug = Auszug {
            konto: KontoHinweis {
                iban,
                sonstiges: None,
            },
            von: Some(k.von),
            bis,
            // Salden laufen nicht über die Saldenprobe: Der Abruf ist kein Nachweis.
            anfangssaldo: None,
            endsaldo: None,
            waehrung: k.waehrung.clone(),
            umsaetze,
        };
        let bezeichnung = format!("Abruf {bankname} {}", datum::anzeigen(heute));
        let bericht = auszug::buchen(
            h,
            k.konto_id,
            &auszug,
            &Herkunftsangabe {
                art: HerkunftArt::Abruf,
                bezeichnung: &bezeichnung,
                format: k.format.kennung(),
                dokument_id: None,
                datei_hash: None,
            },
        )?;
        let mut text = format!("{name}: {}", bericht.text);
        if uebergangen > 0 {
            text.push_str(&format!(
                " {} vor dem Anfangsdatum übergangen (stecken im Anfangssaldo).",
                mehrzahl(uebergangen, "Umsatz", "Umsätze")
            ));
        }
        if let Some((saldo, tag)) = k.saldo {
            let v = vergleich(h, k.konto_id, saldo, tag, heute)?;
            text.push(' ');
            text.push_str(&v.satz);
            let schluessel = format!("bankabruf.saldo:konto:{}", k.konto_id);
            if v.stimmt {
                aufgaben::erledigen_per_schluessel(h, &schluessel, Quelle::Automatik)?;
            } else {
                text.push_str(&format!(" {}.", v.urteil));
                aufgaben::melden(
                    h,
                    &NeueAufgabe {
                        schluessel: &schluessel,
                        art: "bankabruf.saldo",
                        titel: &format!("Kontostand weicht von der Bank ab: {name}"),
                        text: &format!(
                            "{} {}. Fehlen Umsätze, oder stimmt der Anfangssaldo nicht? Den Nachweis bringt der nächste Kontoauszug.",
                            v.satz, v.urteil
                        ),
                        wichtig: false,
                        faellig: None,
                        bezug: Some(Bezug {
                            art: "konto".into(),
                            id: k.konto_id,
                        }),
                        antworten: vec![Antwort {
                            kennung: "gesehen".into(),
                            text: "Zur Kenntnis genommen".into(),
                        }],
                    },
                    true,
                )?;
            }
        }
        h.conn.execute(
            "INSERT INTO bank_abruf(konto_id, zeitpunkt, tag, von, bis, herkunft_id, format, neu,
                                    schon_vorhanden, bank_saldo_cent, saldo_tag, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                k.konto_id,
                jetzt,
                datum::iso(heute),
                datum::iso(k.von),
                datum::iso(k.bis),
                bericht.herkunft_id,
                k.format.kennung(),
                bericht.neu as i64,
                bericht.schon_vorhanden as i64,
                k.saldo.map(|s| s.0.als_cent()),
                k.saldo.map(|s| datum::iso(s.1)),
                text
            ],
        )?;
        konten.push(KontoBericht {
            konto_id: k.konto_id,
            name,
            text,
            neu: bericht.neu,
            schon_vorhanden: bericht.schon_vorhanden,
        });
    }
    let text = if konten.is_empty() {
        format!("{bankname}: keine Konten abgerufen.")
    } else {
        konten
            .iter()
            .map(|k| k.text.clone())
            .collect::<Vec<_>>()
            .join(" ")
    };
    punkt.commit()?;
    Ok(AbrufBericht {
        erfolg: true,
        text,
        konten,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buchungen::{self, KontoArt, NeuesKonto, Zugang as KontoZugang};
    use time::macros::date;

    fn haushalt() -> (tempfile::TempDir, Haushalt, i64) {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let id = buchungen::konto_anlegen(
            &h,
            &NeuesKonto {
                name: "Girokonto",
                bank: "Musterbank",
                art: KontoArt::Giro,
                besitzer: "gemeinsam",
                zugang: KontoZugang::Auszug,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 09 - 30),
                anfangssaldo: Cent::new(100_000),
            },
        )
        .unwrap();
        (tmp, h, id)
    }

    fn eingabe() -> BankzugangEingabe {
        BankzugangEingabe {
            blz: "0123 4567".into(),
            adresse: "https://fints.example.invalid/fints".into(),
            benutzerkennung: "tom-muster".into(),
            ..BankzugangEingabe::default()
        }
    }

    #[test]
    fn zugang_pruefen_speichern_und_entfernen() {
        let (_t, h, id) = haushalt();
        let mut e = eingabe();
        e.blz = "1234".into();
        assert!(
            zugang_speichern(&h, id, &e)
                .unwrap_err()
                .to_string()
                .contains("8 Ziffern")
        );
        let mut e = eingabe();
        e.adresse = "http://fints.example.invalid/".into();
        assert!(
            zugang_speichern(&h, id, &e)
                .unwrap_err()
                .to_string()
                .contains("https://")
        );
        let mut e = eingabe();
        e.tan_verfahren = "942".into();
        assert!(
            zugang_speichern(&h, id, &e)
                .unwrap_err()
                .to_string()
                .contains("Verbindung prüfen")
        );

        zugang_speichern(&h, id, &eingabe()).unwrap();
        let zugang: String = h
            .conn
            .query_row("SELECT zugang FROM konto WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert_eq!(zugang, "fints");
        let a = bankzugang_ansicht(&h, id).unwrap();
        assert!(a.eingerichtet);
        assert_eq!(a.eingabe.blz, "01234567");
        assert!(!a.produktnummer_eingetragen);

        zugang_entfernen(&h, id).unwrap();
        assert!(!bankzugang_ansicht(&h, id).unwrap().eingerichtet);
    }

    #[test]
    fn ohne_produktnummer_kein_abruf_und_ehrlicher_hinweis() {
        let (_t, h, id) = haushalt();
        zugang_speichern(&h, id, &eingabe()).unwrap();
        let a = abruf_ansicht(&h, date!(2026 - 11 - 30)).unwrap();
        assert!(a.produktnummer_fehlt);
        assert!(a.hinweis.contains("Deutschen Kreditwirtschaft"));
        assert_eq!(a.einrichten_konto_id, Some(id));
        let f = auftrag_lesen(&h, date!(2026 - 11 - 30), id, false)
            .err()
            .unwrap();
        assert!(f.to_string().contains("Produktnummer"));

        assert!(produktnummer_setzen(&h, "nicht erlaubt!").is_err());
        produktnummer_setzen(&h, "ERFUNDEN0001").unwrap();
        assert!(
            !abruf_ansicht(&h, date!(2026 - 11 - 30))
                .unwrap()
                .produktnummer_fehlt
        );
    }

    #[test]
    fn zeitraum_erster_abruf_und_ueberlappung_nie_vor_dem_anfang() {
        let (_t, h, id) = haushalt();
        h.conn
            .execute(
                "UPDATE konto SET iban = 'DE00012345670000000001' WHERE id = ?1",
                [id],
            )
            .unwrap();
        zugang_speichern(&h, id, &eingabe()).unwrap();
        produktnummer_setzen(&h, "ERFUNDEN0001").unwrap();
        let heute = date!(2026 - 11 - 30);
        let a = auftrag_lesen(&h, heute, id, false).unwrap();
        // 90 Tage zurück wäre der 01.09.; das Konto beginnt am 30.09. → ab 01.10.
        assert_eq!(a.wuensche[0].von, date!(2026 - 10 - 01));
        assert_eq!(a.wuensche[0].bis, heute);

        h.conn
            .execute(
                "INSERT INTO bank_abruf(konto_id, zeitpunkt, tag, von, bis, format, text)
                 VALUES (?1, 'x', '2026-11-20', '2026-10-01', '2026-11-20', 'fints-camt052', '')",
                [id],
            )
            .unwrap();
        let a = auftrag_lesen(&h, heute, id, false).unwrap();
        assert_eq!(
            a.wuensche[0].von,
            date!(2026 - 11 - 06),
            "20.11. minus 14 Tage"
        );
        einstellungen::setzen(&h, "fints.ueberlappung_tage", "0").unwrap();
        let a = auftrag_lesen(&h, heute, id, false).unwrap();
        assert_eq!(
            a.wuensche[0].von,
            date!(2026 - 11 - 20),
            "Stichtag inklusive"
        );
    }
}
