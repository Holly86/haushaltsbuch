//! Die Haushaltsdatei: eine mit SQLCipher verschlüsselte SQLite-Datenbank.

use crate::fehler::{Ergebnis, Fehler};
use crate::sperre::zeit_schreiben;
use rusqlite::{Connection, ErrorCode, OpenFlags, params};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

pub const MINDESTLAENGE_PASSPHRASE: usize = 8;

/// Aktueller Stand des Datenbankaufbaus. Jede Änderung bekommt eine neue Migration.
pub const SCHEMA_STAND: i64 = 46;

/// Migrationen in Reihenfolge; Eintrag `i` hebt die Datei von Stand `i` auf `i + 1`.
const MIGRATIONEN: &[&str] = &[
    include_str!("schema/v1.sql"),
    include_str!("schema/v2.sql"), // AP0: gemeinsame Grundlage Schritt 1
    include_str!("schema/v3.sql"), // AP1: Import
    include_str!("schema/v4.sql"), // AP2: Eingang
    include_str!("schema/v5.sql"), // AP3: Kategorien und Regeln
    include_str!("schema/v6.sql"), // AP4: Aufgaben und Erfassen
    include_str!("schema/v7.sql"), // AP5: Plan und Liquidität
    // Schritt 2 (docs/PLAN-SCHRITT-2.md)
    include_str!("schema/v8.sql"),  // P1: Planen (Rücklagen, Szenarien)
    include_str!("schema/v9.sql"),  // P2: Monatsabschluss
    include_str!("schema/v10.sql"), // P3: Verträge und Wächter
    include_str!("schema/v11.sql"), // P4: Besitz und Energie
    include_str!("schema/v12.sql"), // P5: KI und Automatik
    // Schritt 3 (docs/PLAN-SCHRITT-3.md)
    include_str!("schema/v13.sql"), // AP0: steuerliche Zuordnung (gemeinsam)
    include_str!("schema/v14.sql"), // S1: Steuermappe
    include_str!("schema/v15.sql"), // S2: Betriebe, EÜR, WISO-Übergabe
    include_str!("schema/v16.sql"), // S3: Bankabruf (FinTS)
    include_str!("schema/v17.sql"), // S4: Paperless, PSD2
    include_str!("schema/v18.sql"), // S5: Nebenkosten, KI-Aktionen
    // Schritt 4 (docs/PLAN-SCHRITT-4.md)
    include_str!("schema/v19.sql"), // T1: Einstellungen, Haushalt, Darstellung
    include_str!("schema/v20.sql"), // T2: Versicherungen, Markt, Maßnahmen
    include_str!("schema/v21.sql"), // T3: KI erklärt, Rückgängig
    include_str!("schema/v22.sql"), // T4: Kurse, Fremdwährung
    include_str!("schema/v23.sql"), // T5: Notfallfassung
    // Schritt 5 (docs/PLAN-SCHRITT-5.md)
    include_str!("schema/v24.sql"), // U1: Excel-Exporte
    include_str!("schema/v25.sql"), // U2: Zählerstand per Foto
    include_str!("schema/v26.sql"), // U3: Beobachteter Ordner
    include_str!("schema/v27.sql"), // U4: Kleinigkeiten
    // Schritt 6 (docs/PLAN-SCHRITT-6.md)
    include_str!("schema/v28.sql"), // Bankabruf und PSD2 ausgebaut
    // Schritt 7 (docs/PLAN-SCHRITT-7.md)
    include_str!("schema/v29.sql"), // B: Kartennummer, Bild je Konto
    include_str!("schema/v30.sql"), // K: Händlerwissen, KI-Rückfragen, Kategorien der KI
    include_str!("schema/v31.sql"), // A: gespeicherte Auswertungen, Anordnung der Startseite
    include_str!("schema/v32.sql"), // Schritt 7 · V: Vertragsvorschläge einordnen
    include_str!("schema/v33.sql"), // Schritt 7: Gruppe eines Vertrags
    // Schritt 8 (docs/PLAN-SCHRITT-8.md)
    include_str!("schema/v34.sql"), // S: Schlagwörter
    include_str!("schema/v35.sql"), // E: KI nach dem Einlesen
    include_str!("schema/v36.sql"), // J: Steuer-Jahresabschluss
    include_str!("schema/v37.sql"), // Schritt 9 · K: Bundesbank-Zinsen, Kreditart
    include_str!("schema/v38.sql"), // Schritt 9 · G: Erstattungen dem Kauf zuordnen
    include_str!("schema/v39.sql"), // Schritt 9 · Review 5: Erstattung aufgeteilter Käufe anteilig
    include_str!("schema/v40.sql"), // Schritt 10 · V: Bereich einer Kategorie für den Vergleich
    include_str!("schema/v41.sql"), // Schritt 10 · C: Kontostand mit der Banking-App abgleichen
    include_str!("schema/v42.sql"), // Schritt 10 · R: Berichte
    include_str!("schema/v43.sql"), // Schritt 10 · A: Hinweise ausblenden, Module
    include_str!("schema/v44.sql"), // Schritt 10 · I: Analyse im Hintergrund, Prompt im Protokoll
    include_str!("schema/v45.sql"), // Schritt 10 · B2a: Budget ändern mit „Rückgängig“
    include_str!("schema/v46.sql"), // Schritt 10 · B2b: Befehlsleiste – Läufe mit Rückweg
];

/// Woher eine Änderung kommt. Steht im Protokoll und entscheidet später,
/// ob die Automatik etwas überschreiben darf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quelle {
    Hand,
    Automatik,
    Ki,
    System,
}

impl Quelle {
    pub fn als_text(self) -> &'static str {
        match self {
            Quelle::Hand => "hand",
            Quelle::Automatik => "automatik",
            Quelle::Ki => "ki",
            Quelle::System => "system",
        }
    }
}

/// Eine geöffnete Haushaltsdatei.
pub struct Haushalt {
    pub(crate) conn: Connection,
    pfad: PathBuf,
    nur_lesen: bool,
}

impl Haushalt {
    /// Neue, leere Haushaltsdatei anlegen.
    pub fn anlegen(pfad: &Path, passphrase: &str, name: &str) -> Ergebnis<Haushalt> {
        if passphrase.chars().count() < MINDESTLAENGE_PASSPHRASE {
            return Err(Fehler::PassphraseZuKurz(MINDESTLAENGE_PASSPHRASE));
        }
        if pfad.exists() {
            return Err(Fehler::DateiExistiertSchon(pfad.display().to_string()));
        }
        if let Some(ordner) = pfad.parent()
            && !ordner.as_os_str().is_empty()
        {
            std::fs::create_dir_all(ordner)?;
        }
        let conn = verbinden(
            pfad,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
            passphrase,
        )?;
        let h = Haushalt {
            conn,
            pfad: pfad.to_path_buf(),
            nur_lesen: false,
        };
        h.migrieren()?;
        let jetzt = zeit_schreiben(OffsetDateTime::now_utc());
        h.conn.execute(
            "INSERT INTO meta(schluessel, wert) VALUES ('name', ?1), ('angelegt', ?2)",
            params![name, jetzt],
        )?;
        h.protokollieren(
            Quelle::System,
            "angelegt",
            &format!("Haushalt „{name}“ angelegt"),
        )?;
        Ok(h)
    }

    /// Vorhandene Haushaltsdatei öffnen. `nur_lesen` öffnet ohne Schreibrecht.
    pub fn oeffnen(pfad: &Path, passphrase: &str, nur_lesen: bool) -> Ergebnis<Haushalt> {
        if !pfad.exists() {
            return Err(Fehler::DateiFehlt(pfad.display().to_string()));
        }
        let flags = if nur_lesen {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        };
        let conn = verbinden(pfad, flags, passphrase)?;
        pruefe_schluessel(&conn)?;
        let h = Haushalt {
            conn,
            pfad: pfad.to_path_buf(),
            nur_lesen,
        };
        let stand = h.schema_stand()?;
        if stand > SCHEMA_STAND {
            return Err(Fehler::ZuNeu(stand));
        }
        if stand < SCHEMA_STAND && !nur_lesen {
            h.migrieren()?;
        }
        Ok(h)
    }

    pub fn speicherort(&self) -> &Path {
        &self.pfad
    }

    pub fn ist_nur_lesend(&self) -> bool {
        self.nur_lesen
    }

    pub fn name(&self) -> Ergebnis<String> {
        Ok(self.meta("name")?.unwrap_or_else(|| "Haushalt".into()))
    }

    pub fn schema_stand(&self) -> Ergebnis<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    /// Passphrase ändern. Die Datei wird dabei neu verschlüsselt.
    pub fn passphrase_aendern(&self, neu: &str) -> Ergebnis<()> {
        self.schreibbar()?;
        if neu.chars().count() < MINDESTLAENGE_PASSPHRASE {
            return Err(Fehler::PassphraseZuKurz(MINDESTLAENGE_PASSPHRASE));
        }
        self.conn.pragma_update(None, "rekey", neu)?;
        self.protokollieren(Quelle::Hand, "passphrase", "Passphrase geändert")?;
        Ok(())
    }

    /// Fehler `NurLesen`, wenn die Datei nur zum Ansehen geöffnet ist.
    pub fn schreibbar(&self) -> Ergebnis<()> {
        if self.nur_lesen {
            Err(Fehler::NurLesen)
        } else {
            Ok(())
        }
    }

    pub(crate) fn meta(&self, schluessel: &str) -> Ergebnis<Option<String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT wert FROM meta WHERE schluessel = ?1")?;
        let mut rows = stmt.query(params![schluessel])?;
        Ok(match rows.next()? {
            Some(r) => Some(r.get(0)?),
            None => None,
        })
    }

    pub(crate) fn meta_setzen(&self, schluessel: &str, wert: &str) -> Ergebnis<()> {
        self.schreibbar()?;
        self.conn.execute(
            "INSERT INTO meta(schluessel, wert) VALUES (?1, ?2)
             ON CONFLICT(schluessel) DO UPDATE SET wert = excluded.wert",
            params![schluessel, wert],
        )?;
        Ok(())
    }

    /// Eintrag ins Änderungsprotokoll.
    pub fn protokollieren(&self, quelle: Quelle, art: &str, inhalt: &str) -> Ergebnis<()> {
        self.schreibbar()?;
        self.conn.execute(
            "INSERT INTO protokoll(zeit, quelle, art, inhalt) VALUES (?1, ?2, ?3, ?4)",
            params![
                zeit_schreiben(OffsetDateTime::now_utc()),
                quelle.als_text(),
                art,
                inhalt
            ],
        )?;
        Ok(())
    }

    fn migrieren(&self) -> Ergebnis<()> {
        let mut stand = self.schema_stand()?;
        while stand < SCHEMA_STAND {
            let sql = MIGRATIONEN[stand as usize];
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", stand + 1)?;
            tx.commit()?;
            stand += 1;
        }
        Ok(())
    }
}

/// Öffnet die Datei und setzt den Schlüssel. SQLCipher lehnt das Setzen unter Last selten ohne
/// erkennbaren Grund ab („PRAGMA key requires a key of one or more characters“, obwohl ein Schlüssel
/// da ist; gesehen in der Testsammlung auf dem Prüfrechner). Dann mit einer frischen Verbindung bis
/// zu dreimal neu versuchen – eine falsche Passphrase fällt erst danach bei `pruefe_schluessel` auf
/// und wird dadurch nicht verdeckt.
fn verbinden(pfad: &Path, flags: OpenFlags, passphrase: &str) -> Ergebnis<Connection> {
    let mut versuch = 0;
    loop {
        let conn = Connection::open_with_flags(pfad, flags)?;
        match schluessel_setzen(&conn, passphrase) {
            Ok(()) => return Ok(conn),
            Err(Fehler::Datenbank(e)) if versuch < 3 && !passphrase.is_empty() => {
                versuch += 1;
                drop(conn);
                eprintln!("Schlüssel setzen, Versuch {versuch} misslungen: {e}");
                std::thread::sleep(std::time::Duration::from_millis(50 * versuch));
            }
            Err(e) => return Err(e),
        }
    }
}

pub(crate) fn schluessel_setzen(conn: &Connection, passphrase: &str) -> Ergebnis<()> {
    conn.pragma_update(None, "key", passphrase)?;
    Ok(())
}

/// Mit falschem Schlüssel lässt sich die Datei nicht lesen; SQLite meldet dann „keine Datenbank“.
pub(crate) fn pruefe_schluessel(conn: &Connection) -> Ergebnis<()> {
    match conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
        r.get::<_, i64>(0)
    }) {
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == ErrorCode::NotADatabase => {
            Err(Fehler::FalschePassphrase)
        }
        Err(e) => Err(e.into()),
    }
}

/// Ein Arbeitsschritt, der ganz oder gar nicht passiert (SQLite-Sicherungspunkt).
///
/// Anders als eine Transaktion lassen sich Schritte ineinander schachteln: Beantwortet
/// jemand eine Rückfrage und daraufhin wird ein Auszug gebucht, ist das Buchen ein Schritt
/// im Schritt. Wird ein Schritt ohne `commit` verlassen (Fehler, `?`), wird er zurückgenommen.
pub struct Schritt<'a> {
    conn: &'a Connection,
    name: String,
    fertig: bool,
}

static SCHRITT_ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Haushalt {
    /// Beginnt einen Schritt. Immer statt `conn.unchecked_transaction()` verwenden.
    pub fn schritt(&self) -> Ergebnis<Schritt<'_>> {
        let nr = SCHRITT_ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("schritt_{nr}");
        self.conn.execute_batch(&format!("SAVEPOINT {name}"))?;
        Ok(Schritt {
            conn: &self.conn,
            name,
            fertig: false,
        })
    }
}

impl Schritt<'_> {
    pub fn commit(mut self) -> Ergebnis<()> {
        self.fertig = true;
        self.conn.execute_batch(&format!("RELEASE {}", self.name))?;
        Ok(())
    }

    pub fn rollback(mut self) -> Ergebnis<()> {
        self.fertig = true;
        self.conn.execute_batch(&format!(
            "ROLLBACK TO {name}; RELEASE {name}",
            name = self.name
        ))?;
        Ok(())
    }
}

impl Drop for Schritt<'_> {
    fn drop(&mut self) {
        if !self.fertig {
            let _ = self.conn.execute_batch(&format!(
                "ROLLBACK TO {name}; RELEASE {name}",
                name = self.name
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anlegen_oeffnen_falsche_passphrase() {
        let dir = tempfile::tempdir().unwrap();
        let pfad = dir.path().join("unter/ordner/haushalt.hhb");
        {
            let h = Haushalt::anlegen(&pfad, "geheim-1234", "Test").unwrap();
            assert_eq!(h.name().unwrap(), "Test");
            assert_eq!(h.schema_stand().unwrap(), SCHEMA_STAND);
        }
        assert!(matches!(
            Haushalt::oeffnen(&pfad, "falsch-1234", false),
            Err(Fehler::FalschePassphrase)
        ));
        let h = Haushalt::oeffnen(&pfad, "geheim-1234", false).unwrap();
        assert_eq!(h.name().unwrap(), "Test");
        assert!(matches!(
            Haushalt::anlegen(&pfad, "geheim-1234", "Nochmal"),
            Err(Fehler::DateiExistiertSchon(_))
        ));
    }

    #[test]
    fn datei_ist_verschluesselt() {
        let dir = tempfile::tempdir().unwrap();
        let pfad = dir.path().join("haushalt.hhb");
        Haushalt::anlegen(&pfad, "geheim-1234", "Unverwechselbarer Name").unwrap();
        let roh = std::fs::read(&pfad).unwrap();
        assert!(!roh.starts_with(b"SQLite format 3"));
        let text = String::from_utf8_lossy(&roh);
        assert!(!text.contains("Unverwechselbarer Name"));
    }

    #[test]
    fn kurze_passphrase_abgelehnt() {
        let dir = tempfile::tempdir().unwrap();
        let r = Haushalt::anlegen(&dir.path().join("h.hhb"), "kurz", "X");
        assert!(matches!(r, Err(Fehler::PassphraseZuKurz(_))));
    }

    #[test]
    fn nur_lesen_verhindert_aenderungen() {
        let dir = tempfile::tempdir().unwrap();
        let pfad = dir.path().join("haushalt.hhb");
        Haushalt::anlegen(&pfad, "geheim-1234", "Test").unwrap();
        let h = Haushalt::oeffnen(&pfad, "geheim-1234", true).unwrap();
        assert!(h.ist_nur_lesend());
        assert!(matches!(
            h.protokollieren(Quelle::Hand, "x", "y"),
            Err(Fehler::NurLesen)
        ));
    }

    #[test]
    fn passphrase_aendern() {
        let dir = tempfile::tempdir().unwrap();
        let pfad = dir.path().join("haushalt.hhb");
        Haushalt::anlegen(&pfad, "geheim-1234", "Test")
            .unwrap()
            .passphrase_aendern("neu-geheim-99")
            .unwrap();
        assert!(matches!(
            Haushalt::oeffnen(&pfad, "geheim-1234", true),
            Err(Fehler::FalschePassphrase)
        ));
        Haushalt::oeffnen(&pfad, "neu-geheim-99", true).unwrap();
    }

    /// Schritt 6: Eine Datei mit Stand 27 mit FinTS-Konto, Produktnummer und PSD2-Zugang öffnet
    /// sich weiter. Danach ist das Konto „nur Kontoauszüge“, Zugangsdaten stehen nirgends mehr in
    /// der Datei, abgerufene Umsätze bleiben, offene Aufgaben des Abrufs sind erledigt.
    #[test]
    fn stand_27_mit_bankabruf_und_psd2_oeffnet_ohne_zugangsdaten() {
        let dir = tempfile::tempdir().unwrap();
        let pfad = dir.path().join("alt.hhb");
        {
            let conn = Connection::open(&pfad).unwrap();
            schluessel_setzen(&conn, "geheim-1234").unwrap();
            for (i, sql) in MIGRATIONEN.iter().take(27).enumerate() {
                conn.execute_batch(sql).unwrap();
                conn.pragma_update(None, "user_version", i as i64 + 1)
                    .unwrap();
            }
            conn.execute_batch(
                "INSERT INTO meta(schluessel, wert) VALUES ('name', 'Alt'), ('angelegt', '2026-01-01T00:00:00Z');
                 INSERT INTO konto(id, name, bank, art, zugang, anfangsdatum, anfangssaldo_cent)
                 VALUES (1, 'Girokonto Tom', 'Erfundene Bank', 'giro', 'fints', '2026-09-30', 10000),
                        (2, 'Tagesgeld', 'Erfundene Bank', 'tagesgeld', 'psd2', '2026-09-30', 50000),
                        (3, 'Bargeld', '', 'bargeld', 'von_hand', '2026-09-30', 1200);
                 INSERT INTO einstellung(schluessel, wert, geheim) VALUES
                        ('fints.produktnummer', 'ERFUNDEN-PRODUKT-77', 1),
                        ('fints.ueberlappung_tage', '7', 0),
                        ('psd2.anwendung', 'ERFUNDENE-ANWENDUNG-88', 1),
                        ('psd2.schluessel', 'ERFUNDENER-SCHLUESSEL-99', 1),
                        ('rechnen.gehaelter_prozent', '85', 0);
                 INSERT INTO bank_zugang(konto_id, blz, adresse, benutzerkennung, system_id, erstellt)
                 VALUES (1, '12345678', 'https://bank.beispiel.example/fints', 'ERFUNDENE-KENNUNG-55',
                         'ERFUNDENE-SYSTEM-ID', '2026-10-01T08:00:00Z');
                 INSERT INTO psd2_zugang(konto_id, zugang_vorher, bank, sitzung, konto_kennung)
                 VALUES (2, 'auszug', 'Erfundene Bank', 'ERFUNDENE-SITZUNG-66', 'ERFUNDENES-KONTO');
                 INSERT INTO herkunft(id, art, bezeichnung, eingelesen)
                 VALUES (1, 'abruf', 'Abruf bei der Bank', '2026-10-01T08:00:00Z');
                 INSERT INTO bank_abruf(konto_id, zeitpunkt, tag, von, bis, herkunft_id, format, neu, text)
                 VALUES (1, '2026-10-01T08:00:00Z', '2026-10-01', '2026-09-30', '2026-10-01', 1, 'camt', 1, 'Ein Umsatz neu.');
                 INSERT INTO umsatz(id, konto_id, datum, betrag_cent, gegenpartei, stufe, quelle, herkunft_id)
                 VALUES (1, 1, '2026-10-01', -1234, 'Bäckerei Beispiel', 'gebucht', 'abruf', 1);
                 INSERT INTO aufgabe(schluessel, art, titel, erstellt) VALUES
                        ('bankabruf.saldo:konto:1', 'bankabruf.saldo', 'Kontostand weicht ab', '2026-10-01T08:00:00Z'),
                        ('psd2.zustimmung_ablauf:konto:2', 'psd2.zustimmung_ablauf', 'Zustimmung läuft ab', '2026-10-01T08:00:00Z'),
                        ('anderes:1', 'erfassen.auszug_fehlt', 'Kontoauszug fehlt', '2026-10-01T08:00:00Z');",
            )
            .unwrap();
        }

        let h = Haushalt::oeffnen(&pfad, "geheim-1234", false).unwrap();
        assert_eq!(h.schema_stand().unwrap(), SCHEMA_STAND);
        let zugaenge: Vec<(String, String)> = h
            .conn
            .prepare("SELECT name, zugang FROM konto ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            zugaenge,
            vec![
                ("Girokonto Tom".into(), "auszug".into()),
                ("Tagesgeld".into(), "auszug".into()),
                ("Bargeld".into(), "von_hand".into()),
            ]
        );
        assert_eq!(
            crate::buchungen::Zugang::anzeige(&zugaenge[0].1),
            "nur Kontoauszüge"
        );

        // Andere Einstellungen bleiben, die des Abrufs sind weg.
        let einstellungen: Vec<String> = h
            .conn
            .prepare("SELECT schluessel FROM einstellung ORDER BY schluessel")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(einstellungen, vec!["rechnen.gehaelter_prozent".to_string()]);

        // Die Tabellen des Abrufs gibt es nicht mehr.
        let tabellen: i64 = h
            .conn
            .query_row(
                "SELECT count(*) FROM sqlite_master
                 WHERE name IN ('bank_zugang', 'bank_abruf', 'psd2_zugang', 'bank_zugang_konto_geloescht')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tabellen, 0);

        // Kein Zugangsdatum steht mehr in irgendeiner Tabelle.
        let namen: Vec<String> = h
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut inhalt = String::new();
        for name in namen {
            let mut stmt = h
                .conn
                .prepare(&format!("SELECT * FROM \"{name}\""))
                .unwrap();
            let spalten = stmt.column_count();
            let mut zeilen = stmt.query([]).unwrap();
            while let Some(z) = zeilen.next().unwrap() {
                for i in 0..spalten {
                    if let Ok(rusqlite::types::ValueRef::Text(t)) = z.get_ref(i) {
                        inhalt.push_str(&String::from_utf8_lossy(t));
                        inhalt.push('|');
                    }
                }
            }
        }
        for geheim in [
            "ERFUNDEN-PRODUKT-77",
            "ERFUNDENE-ANWENDUNG-88",
            "ERFUNDENER-SCHLUESSEL-99",
            "ERFUNDENE-KENNUNG-55",
            "ERFUNDENE-SYSTEM-ID",
            "ERFUNDENE-SITZUNG-66",
        ] {
            assert!(!inhalt.contains(geheim), "{geheim} steht noch in der Datei");
        }

        // Der früher abgerufene Umsatz bleibt unverändert.
        let umsatz: (i64, String, String) = h
            .conn
            .query_row(
                "SELECT u.betrag_cent, u.gegenpartei, q.art FROM umsatz u JOIN herkunft q ON q.id = u.herkunft_id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(umsatz, (-1234, "Bäckerei Beispiel".into(), "abruf".into()));

        // Offene Aufgaben des Abrufs sind vom System erledigt, andere bleiben offen.
        let aufgaben: Vec<(String, String, Option<String>)> = h
            .conn
            .prepare("SELECT art, status, erledigt_durch FROM aufgabe ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            aufgaben,
            vec![
                (
                    "bankabruf.saldo".into(),
                    "erledigt".into(),
                    Some("system".into())
                ),
                (
                    "psd2.zustimmung_ablauf".into(),
                    "erledigt".into(),
                    Some("system".into())
                ),
                ("erfassen.auszug_fehlt".into(), "offen".into(), None),
            ]
        );
        drop(h);

        // Die Datei öffnet sich danach auch zum Ansehen, und ein Konto lässt sich weiter löschen.
        let h = Haushalt::oeffnen(&pfad, "geheim-1234", false).unwrap();
        h.conn
            .execute("DELETE FROM konto WHERE id = 3", [])
            .unwrap();
    }
}
