//! Sicherung und Rücksicherung.
//!
//! Eine Sicherung ist ein ZIP-Archiv, dessen Einträge mit AES-256 und der Haushalts-Passphrase
//! verschlüsselt sind. Es lässt sich ohne das Programm mit 7-Zip öffnen und enthält:
//! - `haushalt.sqlite`: die vollständige Datenbank (unverschlüsselt im Archiv, also nur durch das Archiv geschützt)
//! - `tabellen/*.csv`: alle Tabellen als CSV, Geheimnisse ausgenommen
//! - `LIESMICH.txt`

use crate::datei::{
    Haushalt, MINDESTLAENGE_PASSPHRASE, SCHEMA_STAND, pruefe_schluessel, schluessel_setzen,
};
use crate::datum::{self, Tag};
use crate::fehler::{Ergebnis, Fehler};
use crate::sperre::{uhrzeit_ortszeit, zeit_lesen, zeit_schreiben};
use rusqlite::{Connection, MAIN_DB, OpenFlags, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use time::{Date, OffsetDateTime};
use zip::write::FileOptions;
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter};

const PRAEFIX: &str = "Haushaltsbuch-Sicherung-";
const DB_EINTRAG: &str = "haushalt.sqlite";
/// Geheimnisse liegen nur in `einstellung` (mit `geheim = 1`) und werden nie als CSV geschrieben.
/// Alle anderen Tabellen kommen automatisch mit – auch solche, die spätere Schritte anlegen.
fn tabellen(h: &Haushalt) -> Ergebnis<Vec<String>> {
    let mut stmt = h.conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let namen = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(namen)
}

const LIESMICH: &str = "Haushaltsbuch – Sicherung\r\n\
=========================\r\n\r\n\
Dieses Archiv ist mit der Haushalts-Passphrase verschlüsselt (AES-256).\r\n\
Öffnen ohne das Programm: mit 7-Zip, beim Entpacken die Passphrase eingeben.\r\n\r\n\
Inhalt\r\n\
- haushalt.sqlite: die vollständige Datenbank. Lesbar z. B. mit „DB Browser for SQLite“.\r\n\
- tabellen/*.csv: alle Tabellen zum Ansehen in einer Tabellenkalkulation.\r\n\
  Beträge stehen in ganzen Cent (12345 = 123,45 €). Geheime Einstellungen fehlen dort.\r\n\
- originale/: alle eingegangenen Dokumente (Kontoauszüge, Belege) im Original.\r\n\r\n\
Wiederherstellen: im Programm „Aus Sicherung wiederherstellen“ wählen.\r\n";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LetzteSicherung {
    pub zeit: String,
    pub datei: String,
    pub groesse: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Pruefbericht {
    pub in_ordnung: bool,
    pub text: String,
    pub konten: i64,
    pub umsaetze: i64,
}

/// Dateiname einer Sicherung zu einem Zeitpunkt (Ortszeit), z. B. `Haushaltsbuch-Sicherung-2026-11-30-0300.zip`.
pub fn dateiname(zeit: OffsetDateTime) -> String {
    let lokal = time::UtcOffset::current_local_offset()
        .map(|o| zeit.to_offset(o))
        .unwrap_or(zeit);
    format!(
        "{PRAEFIX}{}-{:02}{:02}.zip",
        datum::iso(lokal.date()),
        lokal.hour(),
        lokal.minute()
    )
}

/// Sicherung in `ziel_ordner` schreiben. Braucht die Passphrase, weil das Archiv damit verschlüsselt wird.
pub fn erstellen(h: &Haushalt, passphrase: &str, ziel_ordner: &Path) -> Ergebnis<PathBuf> {
    erstellen_zum(h, passphrase, ziel_ordner, OffsetDateTime::now_utc())
}

pub fn erstellen_zum(
    h: &Haushalt,
    passphrase: &str,
    ziel_ordner: &Path,
    zeit: OffsetDateTime,
) -> Ergebnis<PathBuf> {
    let ziel = erstellen_mit(h, passphrase, ziel_ordner, zeit, &|_| {})?;
    letzte_vermerken_zum(h, &ziel, zeit)?;
    Ok(ziel)
}

/// Review 4: Sicherung, ohne den offenen Haushalt dafür festzuhalten. Sie liest die Datei über eine
/// eigene, nur lesende Verbindung; das Programm bleibt währenddessen benutzbar (große Dateien mit
/// vielen Belegen brauchen eine Weile). `melden` bekommt fertige Sätze zum Fortschritt.
/// „Letzte Sicherung“ vermerkt danach [`letzte_vermerken`] über den offenen Haushalt.
pub fn erstellen_ohne_sperre(
    haushaltsdatei: &Path,
    passphrase: &str,
    ziel_ordner: &Path,
    melden: &dyn Fn(&str),
) -> Ergebnis<PathBuf> {
    let h = Haushalt::oeffnen(haushaltsdatei, passphrase, true)?;
    erstellen_mit(
        &h,
        passphrase,
        ziel_ordner,
        OffsetDateTime::now_utc(),
        melden,
    )
}

/// Vermerkt eine fertige Sicherung als „letzte Sicherung“ (Zeit, Datei, Größe).
pub fn letzte_vermerken(h: &Haushalt, ziel: &Path) -> Ergebnis<()> {
    letzte_vermerken_zum(h, ziel, OffsetDateTime::now_utc())
}

fn letzte_vermerken_zum(h: &Haushalt, ziel: &Path, zeit: OffsetDateTime) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let groesse = fs::metadata(ziel)?.len();
    let eintrag = LetzteSicherung {
        zeit: zeit_schreiben(zeit),
        datei: ziel.display().to_string(),
        groesse,
    };
    h.meta_setzen("sicherung.letzte", &serde_json::to_string(&eintrag)?)
}

/// Schreibt das Archiv und meldet unterwegs, wie weit es ist.
fn erstellen_mit(
    h: &Haushalt,
    passphrase: &str,
    ziel_ordner: &Path,
    zeit: OffsetDateTime,
    melden: &dyn Fn(&str),
) -> Ergebnis<PathBuf> {
    fs::create_dir_all(ziel_ordner)?;
    melden("Die Haushaltsdatei wird gesichert … Datenbank");
    let klartext = klartext_kopie(h.speicherort(), passphrase)?;
    let ziel = ziel_ordner.join(dateiname(zeit));
    let tmp = ziel.with_extension("zip.teil");
    {
        let datei = File::create(&tmp)?;
        let mut zip = ZipWriter::new(datei);
        let opt: FileOptions<'_, '_, ()> = FileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .with_aes_encryption(AesMode::Aes256, passphrase);
        zip.start_file(DB_EINTRAG, opt)?;
        zip.write_all(&klartext)?;
        melden("Die Haushaltsdatei wird gesichert … Tabellen");
        for tabelle in tabellen(h)? {
            zip.start_file(format!("tabellen/{tabelle}.csv"), opt)?;
            zip.write_all(&tabelle_als_csv(h, &tabelle)?)?;
        }
        let belege: i64 = h
            .conn
            .query_row("SELECT COUNT(*) FROM dokument", [], |r| r.get(0))?;
        let belege = belege.max(0) as u64;
        let mut stmt = h
            .conn
            .prepare("SELECT id, dateiname, inhalt FROM dokument ORDER BY id")?;
        let mut zeilen = stmt.query([])?;
        let mut nr: u64 = 0;
        let mut zuletzt = u64::MAX;
        while let Some(z) = zeilen.next()? {
            nr += 1;
            // Höchstens etwa zwanzig Meldungen, egal wie viele Belege.
            let stufe = nr * 20 / belege.max(1);
            if stufe != zuletzt {
                zuletzt = stufe;
                melden(&format!(
                    "Die Haushaltsdatei wird gesichert … Belege {nr} von {belege}"
                ));
            }
            let id: i64 = z.get(0)?;
            let name: String = z.get(1)?;
            let inhalt: Vec<u8> = z.get(2)?;
            zip.start_file(format!("originale/{id}-{}", sicherer_dateiname(&name)), opt)?;
            zip.write_all(&inhalt)?;
        }
        zip.start_file("LIESMICH.txt", opt)?;
        zip.write_all(LIESMICH.as_bytes())?;
        zip.finish()?;
    }
    fs::rename(&tmp, &ziel)?;
    // T5: auf Wunsch eine Ansichtsfassung daneben legen. Klappt das nicht, gilt die Sicherung trotzdem.
    if let Err(e) = crate::notfall::neben_sicherung(h, passphrase, ziel_ordner)
        && !h.ist_nur_lesend()
    {
        h.protokollieren(
            crate::datei::Quelle::Automatik,
            "ansichtsfassung_fehlgeschlagen",
            &format!("Ansichtsfassung neben der Sicherung: {e}"),
        )?;
    }
    Ok(ziel)
}

/// Prüft eine Sicherung: entschlüsseln, Datenbank öffnen, Integrität prüfen, Zeilen mit den CSV vergleichen.
pub fn pruefen(zip_pfad: &Path, passphrase: &str) -> Ergebnis<Pruefbericht> {
    let (mut conn, mut archiv) = sicherung_oeffnen(zip_pfad, passphrase)?;
    let integritaet: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let konten: i64 = conn.query_row("SELECT COUNT(*) FROM konto", [], |r| r.get(0))?;
    let umsaetze: i64 = conn.query_row("SELECT COUNT(*) FROM umsatz", [], |r| r.get(0))?;
    let csv_umsaetze = csv_zeilen(&mut archiv, "tabellen/umsatz.csv", passphrase)?;
    let stand: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let _ = &mut conn;
    let mut probleme = Vec::new();
    if integritaet != "ok" {
        probleme.push(format!("Datenbank beschädigt ({integritaet})"));
    }
    if csv_umsaetze != umsaetze {
        probleme.push(format!(
            "CSV hat {csv_umsaetze} Umsätze, Datenbank {umsaetze}"
        ));
    }
    if stand > SCHEMA_STAND {
        probleme.push("mit neuerer Programmversion erstellt".into());
    }
    let in_ordnung = probleme.is_empty();
    let text = if in_ordnung {
        format!(
            "Sicherung in Ordnung: {konten} Konten, {umsaetze} Umsätze, Prüfsummen und Datenbank fehlerfrei."
        )
    } else {
        format!("Sicherung fehlerhaft: {}", probleme.join("; "))
    };
    Ok(Pruefbericht {
        in_ordnung,
        text,
        konten,
        umsaetze,
    })
}

/// Prüfergebnis im Haushalt vermerken (für „Rücksicherung geprüft am …“).
pub fn pruefung_vermerken(h: &Haushalt, bericht: &Pruefbericht) -> Ergebnis<()> {
    if bericht.in_ordnung && !h.ist_nur_lesend() {
        h.meta_setzen(
            "sicherung.letzte_pruefung",
            &zeit_schreiben(OffsetDateTime::now_utc()),
        )?;
    }
    Ok(())
}

/// Stellt eine Sicherung als neue, verschlüsselte Haushaltsdatei wieder her.
/// Funktioniert auf jedem PC; nötig ist nur die Passphrase.
pub fn wiederherstellen(zip_pfad: &Path, passphrase: &str, ziel: &Path) -> Ergebnis<Haushalt> {
    if ziel.exists() {
        return Err(Fehler::DateiExistiertSchon(ziel.display().to_string()));
    }
    if passphrase.chars().count() < MINDESTLAENGE_PASSPHRASE {
        return Err(Fehler::PassphraseZuKurz(MINDESTLAENGE_PASSPHRASE));
    }
    let (conn, _) = sicherung_oeffnen(zip_pfad, passphrase)?;
    let integritaet: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integritaet != "ok" {
        return Err(Fehler::Sicherung(format!(
            "Datenbank im Archiv beschädigt ({integritaet})"
        )));
    }
    let stand: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if let Some(ordner) = ziel.parent() {
        fs::create_dir_all(ordner)?;
    }
    conn.execute(
        "ATTACH DATABASE ?1 AS ziel KEY ?2",
        params![ziel.display().to_string(), passphrase],
    )?;
    conn.query_row("SELECT sqlcipher_export('ziel')", [], |_| Ok(()))?;
    conn.pragma_update(Some("ziel"), "user_version", stand)?;
    conn.execute("DETACH DATABASE ziel", [])?;
    drop(conn);
    let h = Haushalt::oeffnen(ziel, passphrase, false)?;
    h.protokollieren(
        crate::datei::Quelle::System,
        "wiederhergestellt",
        &format!(
            "Aus Sicherung {} wiederhergestellt",
            zip_pfad
                .file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default()
        ),
    )?;
    Ok(h)
}

/// Welche Sicherungen nach der Aufbewahrungsregel weg können:
/// behalten werden die jeweils neueste Sicherung der letzten 7 Tage, der letzten 4 Wochen und der letzten 12 Monate.
pub fn zu_loeschen(mut sicherungen: Vec<(Date, PathBuf)>) -> Vec<PathBuf> {
    sicherungen.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut behalten: BTreeSet<PathBuf> = BTreeSet::new();
    let mut tage = Vec::new();
    let mut wochen = Vec::new();
    let mut monate = Vec::new();
    for (tag, pfad) in &sicherungen {
        if tage.len() < 7 && !tage.contains(tag) {
            tage.push(*tag);
            behalten.insert(pfad.clone());
        }
        let woche = (tag.to_iso_week_date().0, tag.to_iso_week_date().1);
        if wochen.len() < 4 && !wochen.contains(&woche) {
            wochen.push(woche);
            behalten.insert(pfad.clone());
        }
        let monat = (tag.year(), tag.month() as u8);
        if monate.len() < 12 && !monate.contains(&monat) {
            monate.push(monat);
            behalten.insert(pfad.clone());
        }
    }
    sicherungen
        .into_iter()
        .map(|(_, p)| p)
        .filter(|p| !behalten.contains(p))
        .collect()
}

/// Alte Sicherungen im Ordner nach der Aufbewahrungsregel entfernen. Fremde Dateien bleiben unberührt.
pub fn aufraeumen(ordner: &Path) -> Ergebnis<Vec<PathBuf>> {
    let mut liste = Vec::new();
    for eintrag in fs::read_dir(ordner)? {
        let pfad = eintrag?.path();
        if let Some(tag) = datum_aus_dateiname(&pfad) {
            liste.push((tag, pfad));
        }
    }
    let weg = zu_loeschen(liste);
    for p in &weg {
        fs::remove_file(p)?;
    }
    Ok(weg)
}

fn datum_aus_dateiname(pfad: &Path) -> Option<Tag> {
    let name = pfad.file_name()?.to_str()?;
    let rest = name.strip_prefix(PRAEFIX)?.strip_suffix(".zip")?;
    datum::lesen(rest.get(0..10)?)
}

pub fn letzte(h: &Haushalt) -> Ergebnis<Option<LetzteSicherung>> {
    Ok(match h.meta("sicherung.letzte")? {
        Some(t) => serde_json::from_str(&t).ok(),
        None => None,
    })
}

/// Ist heute noch keine Sicherung gelaufen?
pub fn ist_faellig(h: &Haushalt, jetzt: OffsetDateTime) -> Ergebnis<bool> {
    Ok(match letzte(h)?.and_then(|l| zeit_lesen(&l.zeit)) {
        Some(t) => (jetzt - t).whole_hours() >= 24,
        None => true,
    })
}

pub fn letzte_anzeige(h: &Haushalt) -> Ergebnis<Option<String>> {
    Ok(letzte(h)?.and_then(|l| {
        let t = zeit_lesen(&l.zeit)?;
        Some(format!(
            "{} um {} · {}",
            datum::anzeigen(t.date()),
            uhrzeit_ortszeit(t),
            crate::ansicht::groesse_anzeigen(l.groesse)
        ))
    }))
}

pub fn letzte_pruefung_anzeige(h: &Haushalt) -> Ergebnis<Option<String>> {
    Ok(h.meta("sicherung.letzte_pruefung")?
        .and_then(|t| zeit_lesen(&t))
        .map(|t| datum::anzeigen(t.date())))
}

/// Unverschlüsselte Kopie der Datenbank im Speicher, über eine eigene, nur lesende Verbindung.
/// Es entsteht dabei keine unverschlüsselte Datei auf der Platte.
fn klartext_kopie(pfad: &Path, passphrase: &str) -> Ergebnis<Vec<u8>> {
    // Schreibrecht braucht nur die angehängte Speicher-Datenbank; die Datei selbst wird nicht verändert.
    let mut conn = Connection::open_with_flags(pfad, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    schluessel_setzen(&conn, passphrase)?;
    pruefe_schluessel(&conn)?;
    let stand: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    conn.execute("ATTACH DATABASE ':memory:' AS klar KEY ''", [])?;
    conn.query_row("SELECT sqlcipher_export('klar')", [], |_| Ok(()))?;
    conn.pragma_update(Some("klar"), "user_version", stand)?;
    let daten = conn.serialize("klar")?;
    Ok(daten.to_vec())
}

fn sicherung_oeffnen(
    zip_pfad: &Path,
    passphrase: &str,
) -> Ergebnis<(Connection, ZipArchive<File>)> {
    let mut archiv = ZipArchive::new(File::open(zip_pfad)?)?;
    let mut bytes = Vec::new();
    {
        let mut eintrag = archiv
            .by_name_decrypt(DB_EINTRAG, passphrase.as_bytes())
            .map_err(|e| match e {
                zip::result::ZipError::InvalidPassword => Fehler::FalschePassphrase,
                zip::result::ZipError::FileNotFound => {
                    Fehler::Sicherung("keine Datenbank im Archiv".into())
                }
                other => Fehler::Archiv(other),
            })?;
        eintrag
            .read_to_end(&mut bytes)
            .map_err(|_| Fehler::FalschePassphrase)?;
    }
    let mut conn = Connection::open_in_memory()?;
    let groesse = bytes.len();
    conn.deserialize_read_exact(MAIN_DB, Cursor::new(bytes), groesse, false)?;
    Ok((conn, archiv))
}

fn csv_zeilen(archiv: &mut ZipArchive<File>, name: &str, passphrase: &str) -> Ergebnis<i64> {
    let mut eintrag = archiv.by_name_decrypt(name, passphrase.as_bytes())?;
    let mut text = Vec::new();
    eintrag.read_to_end(&mut text)?;
    let mut leser = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_reader(text.as_slice());
    Ok(leser.records().count() as i64)
}

/// Nur Zeichen, die in Windows-Dateinamen erlaubt sind.
fn sicherer_dateiname(name: &str) -> String {
    let sauber: String = name
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if sauber.trim().is_empty() {
        "dokument".into()
    } else {
        sauber
    }
}

fn tabelle_als_csv(h: &Haushalt, tabelle: &str) -> Ergebnis<Vec<u8>> {
    let filter = if tabelle == "einstellung" {
        " WHERE geheim = 0"
    } else {
        ""
    };
    let mut stmt = h
        .conn
        .prepare(&format!("SELECT * FROM {tabelle}{filter}"))?;
    let spalten: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
    let mut schreiber = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    schreiber.write_record(&spalten)?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let mut feld = Vec::with_capacity(spalten.len());
        for i in 0..spalten.len() {
            let wert: rusqlite::types::Value = r.get(i)?;
            feld.push(match wert {
                rusqlite::types::Value::Null => String::new(),
                rusqlite::types::Value::Integer(n) => n.to_string(),
                rusqlite::types::Value::Real(f) => f.to_string(),
                rusqlite::types::Value::Text(t) => t,
                rusqlite::types::Value::Blob(b) => format!("<{} Bytes>", b.len()),
            });
        }
        schreiber.write_record(&feld)?;
    }
    // UTF-8 mit BOM, damit Excel Umlaute richtig anzeigt.
    let mut aus = vec![0xEF, 0xBB, 0xBF];
    aus.extend(
        schreiber
            .into_inner()
            .map_err(|e| Fehler::Sicherung(e.to_string()))?,
    );
    Ok(aus)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn aufbewahrung_7_4_12() {
        let mut liste = Vec::new();
        let mut tag = date!(2026 - 11 - 30);
        for i in 0..400 {
            liste.push((tag, PathBuf::from(format!("s{i:03}.zip"))));
            tag = tag.previous_day().unwrap();
        }
        let weg = zu_loeschen(liste.clone());
        let bleibt = liste.len() - weg.len();
        // 7 Tage, dazu ältere Wochen- und Monatsstände; Überschneidungen zählen einmal.
        assert!((7..=7 + 4 + 12).contains(&bleibt), "bleibt {bleibt}");
        // Die neueste bleibt immer.
        assert!(!weg.contains(&PathBuf::from("s000.zip")));
        // Nichts aus den letzten 7 Tagen wird gelöscht.
        for i in 0..7 {
            assert!(!weg.contains(&PathBuf::from(format!("s{i:03}.zip"))));
        }
    }

    #[test]
    fn dateiname_lesbar() {
        let p = PathBuf::from("Haushaltsbuch-Sicherung-2026-11-30-0300.zip");
        assert_eq!(datum_aus_dateiname(&p), Some(date!(2026 - 11 - 30)));
        assert_eq!(datum_aus_dateiname(Path::new("fremd.zip")), None);
    }
}
