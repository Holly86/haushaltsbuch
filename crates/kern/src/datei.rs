//! Die Haushaltsdatei: eine mit SQLCipher verschlüsselte SQLite-Datenbank.

use crate::fehler::{Ergebnis, Fehler};
use crate::sperre::zeit_schreiben;
use rusqlite::{Connection, ErrorCode, OpenFlags, params};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

pub const MINDESTLAENGE_PASSPHRASE: usize = 8;

/// Aktueller Stand des Datenbankaufbaus. Jede Änderung bekommt eine neue Migration.
pub const SCHEMA_STAND: i64 = 27;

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
        let conn = Connection::open_with_flags(
            pfad,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )?;
        schluessel_setzen(&conn, passphrase)?;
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
        let conn = Connection::open_with_flags(pfad, flags)?;
        schluessel_setzen(&conn, passphrase)?;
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
}
