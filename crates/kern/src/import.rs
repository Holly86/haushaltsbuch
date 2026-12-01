//! AP1 · Import aus Bank- und App-Exporten (CSV, camt) und Erkennen derselben Buchung über
//! mehrere Quellen. Liefert `crate::auszug::Auszug` an `crate::auszug::buchen`.
//! Siehe docs/PLAN-SCHRITT-1.md.
//!
//! # Aufruf aus dem Eingang (AP2)
//!
//! ```text
//! import::erkennen(inhalt: &[u8], dateiname: &str) -> bool
//!     Schnell: Ist das ein Export, den der Import versteht (camt-XML, ZIP mit camt, CSV-Tabelle,
//!     Excel-Datei `.xlsx`)? Auch `true` für Excel-Dateien, die sich nicht lesen lassen (altes
//!     `.xls`, Kennwort, beschädigt) – `lesen` antwortet dann mit einem verständlichen Satz.
//!
//! import::einlesen(h, inhalt: &[u8], dateiname: &str, dokument_id: Option<i64>)
//!     -> Ergebnis<ImportErgebnis>
//!     Liest und bucht alles, was geht – je Konto ein Auszug, Dubletten über alle Quellen erkannt.
//!     · berichte:  ein `Einlesebericht` je gebuchtem Konto
//!     · wartend:   Auszüge, deren Konto unbekannt ist. Dafür gibt es eine Rückfrage
//!                  `import.konto_zuordnen` in „Zu erledigen“ (Ein-Klick: vorhandene Konten oder
//!                  „Neues Konto anlegen“). Nach der Antwort wird automatisch gebucht.
//!     · spalten_vorschlag: gesetzt, wenn die Spalten einer CSV-Datei unbekannt sind. Dann ist noch
//!                  nichts gebucht. Der Eingang zeigt `<ImportZuordnung dokumentId=… />`; nach dem
//!                  Bestätigen bucht `spalten_bestaetigen` (und merkt die Zuordnung für diese Kopfzeile).
//!     · text:      fertiger Satz für die Oberfläche.
//!     Läuft als Ganzes oder gar nicht (Sicherungspunkt), auch innerhalb einer Transaktion.
//! ```
//!
//! Für ein Original im Eingang (`dokument`-Zeile) gibt es dieselben Schritte über die Kennung:
//! [`spalten_vorschlag`], [`spalten_probe`], [`spalten_bestaetigen`].

mod camt;
mod konto;
mod profile;
mod tabelle;
mod text;
mod xlsx;
mod zuordnung;

pub use zuordnung::{ProbeZeile, ROLLEN, Rolle, Spaltenprobe, Zuordnung};

use crate::auszug::{self, Einlesebericht, HerkunftArt, Herkunftsangabe};
use crate::datum;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use zuordnung::{Regeln, Teil};

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "<modul>.…").
/// Führt die übrigen Schritte aus. Danach erledigt `aufgaben::beantworten` die Aufgabe.
pub fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &crate::aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    if aufgabe.art == konto::ART {
        konto::beantwortet(h, aufgabe, antwort)?;
        // T4: Sind jetzt beide Seiten eines Umtauschs gebucht, den tatsächlichen Kurs festhalten.
        crate::kurse::aus_umtausch_erkennen(h)?;
    }
    Ok(())
}

/// Ergebnis des Lesens einer Exportdatei. Ein Export kann mehrere Konten enthalten.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gelesen {
    /// Für Menschen, z. B. „Finanzguru-Export“ oder „camt.053 (Sparkasse)“.
    pub format: String,
    /// Technisch, z. B. `csv-finanzguru`, `camt053`. Steht in `herkunft.format`.
    pub kennung: String,
    pub auszuege: Vec<crate::auszug::Auszug>,
    pub hinweise: Vec<String>,
    /// Kontoauszug (camt.053) oder Export.
    pub herkunft_art: HerkunftArt,
    /// Je Auszug (gleiche Reihenfolge) ein Name für ein neues Konto, z. B. „DKB …3456“.
    pub kontonamen: Vec<String>,
    /// Bank, falls aus dem Format bekannt (für ein neues Konto).
    pub bank: String,
    /// Gesetzt, wenn die Spalten unbekannt sind: Vorschlag zum Bestätigen. `auszuege` ist dann leer.
    pub spalten_vorschlag: Option<Spaltenvorschlag>,
}

/// Vorschlag, welche Spalte einer unbekannten CSV-Datei was enthält.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Spaltenvorschlag {
    /// Erkennungszeichen der Kopfzeile; unter ihm wird die bestätigte Zuordnung gemerkt.
    pub signatur: String,
    /// Spaltennamen aus der Kopfzeile, z. B. „Buchungstag“.
    pub spalten: Vec<String>,
    pub zuordnung: Zuordnung,
    /// Bedeutungen in der Reihenfolge, in der die Oberfläche sie anbietet.
    pub rollen: Vec<Rolle>,
    /// So werden die ersten Zeilen mit dem Vorschlag gelesen.
    pub probe: Spaltenprobe,
    pub dateiname: String,
}

/// Ein Auszug, der auf die Antwort „Zu welchem Konto gehört …?“ wartet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WartenderAuszug {
    pub aufgabe_id: i64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ImportErgebnis {
    pub format: String,
    pub kennung: String,
    pub berichte: Vec<Einlesebericht>,
    pub wartend: Vec<WartenderAuszug>,
    pub spalten_vorschlag: Option<Spaltenvorschlag>,
    pub hinweise: Vec<String>,
    /// Fertiger Satz für die Oberfläche.
    pub text: String,
}

/// Versteht der Import diese Datei (Bank- oder App-Export)? Schnell, ohne alles zu lesen.
pub fn erkennen(inhalt: &[u8], dateiname: &str) -> bool {
    if inhalt.starts_with(b"%PDF") {
        return false;
    }
    // U1: Excel-Dateien. Nicht lesbare (altes .xls, Kennwort, beschädigt) gehören auch hierher,
    // damit der Mensch den Satz dazu sieht. Eine .xlsx ohne Tabelle ist kein Export.
    match xlsx::art(inhalt, dateiname) {
        Some(xlsx::Art::Xlsx) => {
            return match xlsx::lesen(inhalt) {
                Ok(mappe) => mappe.umsatzblatt().is_ok(),
                Err(_) => true,
            };
        }
        Some(_) => return true,
        None => {}
    }
    if camt::ist_zip(inhalt) {
        return camt::zip_auspacken(inhalt).is_ok_and(|d| {
            d.iter()
                .any(|(_, x)| camt::ist_camt(&text::dekodieren(x)).is_some())
        });
    }
    let t = text::dekodieren(&inhalt[..inhalt.len().min(256 * 1024)]);
    if camt::ist_camt(&t).is_some() {
        return true;
    }
    if t.trim_start().starts_with('<') {
        return false;
    }
    let klein = dateiname.to_lowercase();
    if [".pdf", ".jpg", ".jpeg", ".png", ".heic", ".tif", ".tiff"]
        .iter()
        .any(|e| klein.ends_with(e))
    {
        return false;
    }
    tabelle::lesen(&t).is_some()
}

fn nicht_lesbar() -> Fehler {
    Fehler::Ungueltig(
        "Diese Datei ist kein bekannter Export. Unterstützt werden camt.053/camt.052 (XML) sowie \
         CSV- und Excel-Dateien (.xlsx) mit einer Zeile je Umsatz."
            .into(),
    )
}

fn aus_teilen(
    format: &str,
    kennung: &str,
    art: HerkunftArt,
    bank: &str,
    teile: Vec<Teil>,
    hinweise: Vec<String>,
) -> Gelesen {
    let (auszuege, kontonamen) = teile
        .into_iter()
        .filter(|t| !t.auszug.umsaetze.is_empty() || t.auszug.endsaldo.is_some())
        .map(|t| (t.auszug, t.kontoname))
        .unzip();
    Gelesen {
        format: format.into(),
        kennung: kennung.into(),
        auszuege,
        hinweise,
        herkunft_art: art,
        kontonamen,
        bank: bank.into(),
        spalten_vorschlag: None,
    }
}

/// Eine Tabelle aus einer Datei: CSV-Text oder das Umsatzblatt einer Excel-Datei.
struct Quelltabelle {
    tabelle: tabelle::Tabelle,
    /// Für Menschen und technisch, wenn kein bekanntes Format erkannt wird.
    format: &'static str,
    kennung: &'static str,
    /// Bei Excel-Dateien mit mehreren Blättern: welches Blatt gelesen wurde.
    hinweis: Option<String>,
}

/// U1 · Weiche nach Dateityp: Excel (`PK` + `xl/workbook.xml`) oder CSV-Text. Danach ist beides
/// dieselbe Tabelle. Nicht lesbare Excel-Dateien geben einen verständlichen Satz.
fn tabelle_aus(inhalt: &[u8], dateiname: &str) -> Ergebnis<Quelltabelle> {
    match xlsx::art(inhalt, dateiname) {
        Some(xlsx::Art::Xlsx) => {
            let blatt = xlsx::umsatzblatt(inhalt)?;
            Ok(Quelltabelle {
                hinweis: blatt.hinweis(),
                tabelle: blatt.tabelle,
                format: "Excel-Export",
                kennung: "xlsx",
            })
        }
        Some(art) => Err(xlsx::nicht_lesbar(art)),
        None => Ok(Quelltabelle {
            tabelle: tabelle::lesen(&text::dekodieren(inhalt)).ok_or_else(nicht_lesbar)?,
            format: "CSV-Export",
            kennung: "csv",
            hinweis: None,
        }),
    }
}

fn camt_lesen(xmls: &[String]) -> Ergebnis<Gelesen> {
    let mut teile = Vec::new();
    let mut art = camt::Art::Auszug;
    for x in xmls {
        match camt::ist_camt(x) {
            Some(a) => art = a,
            None => continue,
        }
        teile.extend(camt::lesen(x)?);
    }
    Ok(match art {
        camt::Art::Auszug => aus_teilen(
            "Kontoauszug camt.053",
            "camt053",
            HerkunftArt::Auszug,
            "",
            teile,
            vec![],
        ),
        camt::Art::Umsatzliste => aus_teilen(
            "Umsatzliste camt.052",
            "camt052",
            HerkunftArt::Export,
            "",
            teile,
            vec![],
        ),
    })
}

fn hinweise_kuerzen(mut fehler: Vec<String>) -> Vec<String> {
    if fehler.len() > 5 {
        let rest = fehler.len() - 5;
        fehler.truncate(5);
        fehler.push(format!("… und {rest} weitere Zeilen übergangen."));
    }
    fehler
}

/// Liest einen Export in Auszüge (je Konto einer). Unbekannte CSV-Spalten → `spalten_vorschlag`.
pub fn lesen(inhalt: &[u8], dateiname: &str) -> Ergebnis<Gelesen> {
    if xlsx::art(inhalt, dateiname).is_some() {
        return tabelle_lesen(tabelle_aus(inhalt, dateiname)?, dateiname);
    }
    if camt::ist_zip(inhalt) {
        let xmls: Vec<String> = camt::zip_auspacken(inhalt)?
            .iter()
            .map(|(_, d)| text::dekodieren(d))
            .collect();
        if !xmls.iter().any(|x| camt::ist_camt(x).is_some()) {
            return Err(nicht_lesbar());
        }
        return camt_lesen(&xmls);
    }
    let t = text::dekodieren(inhalt);
    if camt::ist_camt(&t).is_some() {
        return camt_lesen(&[t]);
    }
    tabelle_lesen(tabelle_aus(inhalt, dateiname)?, dateiname)
}

/// Liest eine Tabelle (aus CSV oder Excel): bekanntes Format → Auszüge, sonst Spaltenvorschlag.
fn tabelle_lesen(quelle: Quelltabelle, dateiname: &str) -> Ergebnis<Gelesen> {
    let tab = quelle.tabelle;
    if let Some((profil, kopf, regeln)) = profile::erkennen(&tab) {
        let (teile, fehler) = regeln.anwenden(tab.daten(kopf));
        let mut hinweise = hinweise_kuerzen(fehler);
        hinweise.extend(quelle.hinweis);
        return Ok(aus_teilen(
            profil.name,
            profil.kennung,
            HerkunftArt::Export,
            regeln.bank,
            teile,
            hinweise,
        ));
    }
    let kopf = tab.kopfzeile().ok_or_else(nicht_lesbar)?;
    let spalten = tab.zeilen[kopf].clone();
    let daten = tab.daten(kopf);
    let zuordnung = zuordnung::vorschlagen(&spalten, daten);
    let probe = zuordnung::probe(&zuordnung, daten);
    let mut hinweise = vec![
        "Die Spalten dieser Datei sind noch unbekannt. Bitte die Zuordnung prüfen und bestätigen."
            .to_string(),
    ];
    hinweise.extend(quelle.hinweis);
    Ok(Gelesen {
        format: quelle.format.into(),
        kennung: quelle.kennung.into(),
        auszuege: vec![],
        hinweise,
        herkunft_art: HerkunftArt::Export,
        kontonamen: vec![],
        bank: String::new(),
        spalten_vorschlag: Some(Spaltenvorschlag {
            signatur: tabelle::signatur(&spalten),
            spalten,
            zuordnung,
            rollen: ROLLEN.to_vec(),
            probe,
            dateiname: dateiname.into(),
        }),
    })
}

/// Liest eine CSV- oder Excel-Datei mit einer festen Zuordnung (bestätigt oder gemerkt).
pub fn lesen_mit_zuordnung(inhalt: &[u8], zuordnung: &Zuordnung) -> Ergebnis<Gelesen> {
    let quelle = tabelle_aus(inhalt, "")?;
    let tab = quelle.tabelle;
    let kopf = tab.kopfzeile().ok_or_else(nicht_lesbar)?;
    let regeln = Regeln {
        zuordnung: zuordnung.clone(),
        ..Regeln::default()
    };
    let (teile, fehler) = regeln.anwenden(tab.daten(kopf));
    let mut hinweise = hinweise_kuerzen(fehler);
    hinweise.extend(quelle.hinweis);
    Ok(aus_teilen(
        quelle.format,
        quelle.kennung,
        HerkunftArt::Export,
        "",
        teile,
        hinweise,
    ))
}

fn hash(inhalt: &[u8]) -> String {
    Sha256::digest(inhalt)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(crate) fn gemerkte_zuordnung(h: &Haushalt, signatur: &str) -> Ergebnis<Option<Zuordnung>> {
    let json: Option<String> = h
        .conn
        .query_row(
            "SELECT zuordnung FROM import_spalten WHERE signatur = ?1",
            params![signatur],
            |r| r.get(0),
        )
        .optional()?;
    Ok(json.and_then(|j| serde_json::from_str(&j).ok()))
}

fn konto_name(h: &Haushalt, konto_id: i64) -> Ergebnis<String> {
    Ok(h.conn.query_row(
        "SELECT name FROM konto WHERE id = ?1",
        params![konto_id],
        |r| r.get(0),
    )?)
}

/// Bezeichnung einer Herkunft, z. B. „DKB-Export 01.11.2026–30.11.2026“.
fn bezeichnung(format: &str, a: &auszug::Auszug) -> String {
    match a.von {
        Some(von) if von != a.bis => format!(
            "{format} {}–{}",
            datum::anzeigen(von),
            datum::anzeigen(a.bis)
        ),
        _ => format!("{format} bis {}", datum::anzeigen(a.bis)),
    }
}

/// Liest und bucht einen Export. Siehe Moduldokumentation (Aufruf aus dem Eingang).
pub fn einlesen(
    h: &Haushalt,
    inhalt: &[u8],
    dateiname: &str,
    dokument_id: Option<i64>,
) -> Ergebnis<ImportErgebnis> {
    h.schreibbar()?;
    let mut gelesen = lesen(inhalt, dateiname)?;
    if let Some(v) = &gelesen.spalten_vorschlag
        && let Some(z) = gemerkte_zuordnung(h, &v.signatur)?
    {
        gelesen = lesen_mit_zuordnung(inhalt, &z)?;
    }
    buchen_gelesen(h, gelesen, inhalt, dokument_id)
}

fn buchen_gelesen(
    h: &Haushalt,
    gelesen: Gelesen,
    inhalt: &[u8],
    dokument_id: Option<i64>,
) -> Ergebnis<ImportErgebnis> {
    if let Some(v) = gelesen.spalten_vorschlag {
        return Ok(ImportErgebnis {
            text: format!(
                "{}: Die Spalten sind unbekannt. Bitte die Zuordnung prüfen und bestätigen.",
                gelesen.format
            ),
            format: gelesen.format,
            kennung: gelesen.kennung,
            berichte: vec![],
            wartend: vec![],
            spalten_vorschlag: Some(v),
            hinweise: gelesen.hinweise,
        });
    }
    if gelesen.auszuege.is_empty() {
        return Err(Fehler::Ungueltig(format!(
            "{}: In der Datei steht kein Umsatz.",
            gelesen.format
        )));
    }
    let datei_hash = hash(inhalt);
    let punkt = h.schritt()?;
    let mut berichte = Vec::new();
    let mut wartend = Vec::new();
    let mut saetze = Vec::new();
    for (a, kontoname) in gelesen.auszuege.iter().zip(&gelesen.kontonamen) {
        let bez = bezeichnung(&gelesen.format, a);
        match auszug::konto_finden(h, &a.konto)? {
            Some(konto_id) => {
                let b = auszug::buchen(
                    h,
                    konto_id,
                    a,
                    &Herkunftsangabe {
                        art: gelesen.herkunft_art,
                        bezeichnung: &bez,
                        format: &gelesen.kennung,
                        dokument_id,
                        datei_hash: Some(&datei_hash),
                    },
                )?;
                saetze.push(format!("{}: {}", konto_name(h, konto_id)?, b.text));
                berichte.push(b);
            }
            None => {
                let w = konto::warten(
                    h,
                    &konto::Wartend {
                        auszug: a,
                        format: &gelesen.kennung,
                        format_name: &gelesen.format,
                        bezeichnung: &bez,
                        herkunft_art: gelesen.herkunft_art,
                        kontoname,
                        bank: &gelesen.bank,
                        dokument_id,
                        datei_hash: Some(&datei_hash),
                    },
                )?;
                wartend.push(w);
            }
        }
    }
    if !wartend.is_empty() {
        saetze.push(if wartend.len() == 1 {
            "Für 1 Konto steht eine Rückfrage unter „Zu erledigen“.".to_string()
        } else {
            format!(
                "Für {} Konten steht eine Rückfrage unter „Zu erledigen“.",
                wartend.len()
            )
        });
    }
    // T4: Zeigt der Export einen Umtausch (z. B. Euro → US-Dollar), den tatsächlichen Kurs festhalten.
    let kurse = crate::kurse::aus_umtausch_erkennen(h)?;
    if kurse > 0 {
        saetze.push(if kurse == 1 {
            "1 Kurs aus einem Umtausch erkannt.".to_string()
        } else {
            format!("{kurse} Kurse aus Umtauschen erkannt.")
        });
    }
    punkt.commit()?;
    Ok(ImportErgebnis {
        text: format!("{} gelesen. {}", gelesen.format, saetze.join(" ")),
        format: gelesen.format,
        kennung: gelesen.kennung,
        berichte,
        wartend,
        spalten_vorschlag: None,
        hinweise: gelesen.hinweise,
    })
}

fn dokument_laden(h: &Haushalt, dokument_id: i64) -> Ergebnis<(String, Vec<u8>)> {
    h.conn
        .query_row(
            "SELECT dateiname, inhalt FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Dokument gibt es nicht mehr.".into()))
}

fn tabelle_laden(inhalt: &[u8]) -> Ergebnis<(Vec<String>, Vec<Vec<String>>)> {
    let tab = tabelle_aus(inhalt, "")?.tabelle;
    let kopf = tab.kopfzeile().ok_or_else(nicht_lesbar)?;
    Ok((tab.zeilen[kopf].clone(), tab.daten(kopf).to_vec()))
}

/// Vorschlag zur Spaltenzuordnung eines Dokuments aus dem Eingang. Ist für diese Kopfzeile schon
/// eine Zuordnung gemerkt, wird sie vorgeschlagen.
pub fn spalten_vorschlag(h: &Haushalt, dokument_id: i64) -> Ergebnis<Spaltenvorschlag> {
    let (dateiname, inhalt) = dokument_laden(h, dokument_id)?;
    spalten_vorschlag_aus(h, &inhalt, &dateiname)
}

/// Wie [`spalten_vorschlag`], aber für Dateiinhalt ohne gespeichertes Dokument.
pub fn spalten_vorschlag_aus(
    h: &Haushalt,
    inhalt: &[u8],
    dateiname: &str,
) -> Ergebnis<Spaltenvorschlag> {
    let (spalten, daten) = tabelle_laden(inhalt)?;
    let signatur = tabelle::signatur(&spalten);
    let zuordnung = match gemerkte_zuordnung(h, &signatur)? {
        Some(z) => z,
        None => zuordnung::vorschlagen(&spalten, &daten),
    };
    Ok(Spaltenvorschlag {
        probe: zuordnung::probe(&zuordnung, &daten),
        signatur,
        spalten,
        zuordnung,
        rollen: ROLLEN.to_vec(),
        dateiname: dateiname.into(),
    })
}

/// Liest die ersten Zeilen mit einer (geänderten) Zuordnung – zum Prüfen vor dem Bestätigen.
pub fn spalten_probe(
    h: &Haushalt,
    dokument_id: i64,
    zuordnung: &Zuordnung,
) -> Ergebnis<Spaltenprobe> {
    let (_, inhalt) = dokument_laden(h, dokument_id)?;
    spalten_probe_aus(&inhalt, zuordnung)
}

/// Wie [`spalten_probe`], aber für Dateiinhalt ohne gespeichertes Dokument.
pub fn spalten_probe_aus(inhalt: &[u8], zuordnung: &Zuordnung) -> Ergebnis<Spaltenprobe> {
    let (_, daten) = tabelle_laden(inhalt)?;
    Ok(zuordnung::probe(zuordnung, &daten))
}

/// Merkt die Zuordnung für diese Kopfzeile und liest das Dokument damit ein.
pub fn spalten_bestaetigen(
    h: &Haushalt,
    dokument_id: i64,
    zuordnung: &Zuordnung,
) -> Ergebnis<ImportErgebnis> {
    let (_, inhalt) = dokument_laden(h, dokument_id)?;
    zuordnung_bestaetigen(h, &inhalt, Some(dokument_id), zuordnung)
}

/// Wie [`spalten_bestaetigen`], aber für Dateiinhalt ohne gespeichertes Dokument.
pub fn zuordnung_bestaetigen(
    h: &Haushalt,
    inhalt: &[u8],
    dokument_id: Option<i64>,
    zuordnung: &Zuordnung,
) -> Ergebnis<ImportErgebnis> {
    h.schreibbar()?;
    let (spalten, daten) = tabelle_laden(inhalt)?;
    let probe = zuordnung::probe(zuordnung, &daten);
    if !probe.bereit {
        return Err(Fehler::Ungueltig(probe.text));
    }
    let punkt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO import_spalten(signatur, kopfzeile, zuordnung, gemerkt) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(signatur) DO UPDATE SET kopfzeile = excluded.kopfzeile,
             zuordnung = excluded.zuordnung, gemerkt = excluded.gemerkt",
        params![
            tabelle::signatur(&spalten),
            spalten.join(" | "),
            serde_json::to_string(zuordnung)?,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    h.protokollieren(
        crate::datei::Quelle::Hand,
        "import",
        &format!("Spaltenzuordnung für „{}“ gemerkt", spalten.join(" | ")),
    )?;
    // Ein Original im Eingang verarbeitet der Eingang selbst weiter (gleiche Rückfragen,
    // Status am Dokument). Die Zuordnung ist jetzt gemerkt, also liest er die Datei richtig.
    if let Some(id) = dokument_id {
        let v = crate::eingang::erneut_versuchen(h, id)?;
        punkt.commit()?;
        return Ok(ImportErgebnis {
            format: "CSV-Export".into(),
            kennung: "csv".into(),
            berichte: vec![],
            wartend: vec![],
            spalten_vorschlag: None,
            hinweise: vec![],
            text: v.text,
        });
    }
    let gelesen = lesen_mit_zuordnung(inhalt, zuordnung)?;
    let ergebnis = buchen_gelesen(h, gelesen, inhalt, dokument_id)?;
    punkt.commit()?;
    Ok(ergebnis)
}
