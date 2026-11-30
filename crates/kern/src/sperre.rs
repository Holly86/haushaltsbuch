//! Sperrdatei neben der Haushaltsdatei: Nur ein Programm darf gleichzeitig ändern.
//!
//! Das offene Programm frischt die Sperre regelmäßig auf („Lebenszeichen“).
//! Ist das Lebenszeichen älter als [`VERALTET_NACH_SEKUNDEN`], ist das Programm dort
//! vermutlich abgestürzt; dann darf man die Sperre nach Rückfrage übernehmen.

use crate::fehler::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// Nach so vielen Sekunden ohne Lebenszeichen gilt eine Sperre als vermutlich veraltet.
pub const VERALTET_NACH_SEKUNDEN: i64 = 180;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SperrInfo {
    pub pc: String,
    pub benutzer: String,
    /// Zeitpunkt des Öffnens (RFC 3339, UTC).
    pub seit: String,
    /// Letztes Lebenszeichen (RFC 3339, UTC).
    pub lebenszeichen: String,
    /// Zufällige Kennung dieses Programmlaufs.
    pub kennung: String,
}

impl SperrInfo {
    /// Uhrzeit des Öffnens in Ortszeit, z. B. „08:12“.
    pub fn seit_anzeige(&self) -> String {
        zeit_lesen(&self.seit)
            .map(uhrzeit_ortszeit)
            .unwrap_or_else(|| "unbekannt".into())
    }

    pub fn ist_veraltet(&self, jetzt: OffsetDateTime) -> bool {
        match zeit_lesen(&self.lebenszeichen) {
            Some(t) => (jetzt - t).whole_seconds() > VERALTET_NACH_SEKUNDEN,
            None => true,
        }
    }
}

/// Eine gehaltene Sperre. Wird sie fallen gelassen, verschwindet die Sperrdatei.
#[derive(Debug)]
pub struct Sperre {
    pfad: PathBuf,
    kennung: String,
}

impl Sperre {
    /// Pfad der Sperrdatei zu einer Haushaltsdatei: `haushalt.hhb` → `haushalt.lock`.
    pub fn pfad_fuer(datei: &Path) -> PathBuf {
        datei.with_extension("lock")
    }

    pub fn lesen(datei: &Path) -> Option<SperrInfo> {
        let text = fs::read_to_string(Self::pfad_fuer(datei)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Sperre erwerben. Ist die Datei schon gesperrt, kommt `Fehler::Gesperrt` mit Angaben, wer sie hält.
    pub fn erwerben(datei: &Path) -> Ergebnis<Sperre> {
        Self::erwerben_zum(datei, OffsetDateTime::now_utc())
    }

    pub fn erwerben_zum(datei: &Path, jetzt: OffsetDateTime) -> Ergebnis<Sperre> {
        let pfad = Self::pfad_fuer(datei);
        let info = neue_info(jetzt);
        match OpenOptions::new().write(true).create_new(true).open(&pfad) {
            Ok(mut f) => {
                f.write_all(serde_json::to_string_pretty(&info)?.as_bytes())?;
                Ok(Sperre {
                    pfad,
                    kennung: info.kennung,
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => match Self::lesen(datei) {
                Some(fremd) => {
                    let vermutlich_veraltet = fremd.ist_veraltet(jetzt);
                    Err(Fehler::Gesperrt {
                        info: Box::new(fremd),
                        vermutlich_veraltet,
                    })
                }
                // Unlesbare Sperrdatei (z. B. halb geschrieben): wie veraltet behandeln.
                None => Err(Fehler::Gesperrt {
                    info: Box::new(SperrInfo {
                        pc: "unbekannt".into(),
                        benutzer: "unbekannt".into(),
                        seit: String::new(),
                        lebenszeichen: String::new(),
                        kennung: String::new(),
                    }),
                    vermutlich_veraltet: true,
                }),
            },
            Err(e) => Err(e.into()),
        }
    }

    /// Fremde Sperre übernehmen. Nur nach ausdrücklicher Rückfrage aufrufen.
    pub fn uebernehmen(datei: &Path) -> Ergebnis<Sperre> {
        let pfad = Self::pfad_fuer(datei);
        let info = neue_info(OffsetDateTime::now_utc());
        let tmp = pfad.with_extension("lock.neu");
        fs::write(&tmp, serde_json::to_string_pretty(&info)?)?;
        fs::rename(&tmp, &pfad)?;
        Ok(Sperre {
            pfad,
            kennung: info.kennung,
        })
    }

    /// Lebenszeichen schreiben. Gehört die Sperre inzwischen jemand anderem, kommt `SperreVerloren`.
    pub fn auffrischen(&self) -> Ergebnis<()> {
        let text = fs::read_to_string(&self.pfad).map_err(|_| Fehler::SperreVerloren)?;
        let mut info: SperrInfo =
            serde_json::from_str(&text).map_err(|_| Fehler::SperreVerloren)?;
        if info.kennung != self.kennung {
            return Err(Fehler::SperreVerloren);
        }
        info.lebenszeichen = zeit_schreiben(OffsetDateTime::now_utc());
        let tmp = self.pfad.with_extension("lock.neu");
        fs::write(&tmp, serde_json::to_string_pretty(&info)?)?;
        fs::rename(&tmp, &self.pfad)?;
        Ok(())
    }

    pub fn kennung(&self) -> &str {
        &self.kennung
    }
}

impl Drop for Sperre {
    fn drop(&mut self) {
        // Nur die eigene Sperre entfernen, nie eine übernommene fremde.
        if let Ok(text) = fs::read_to_string(&self.pfad)
            && let Ok(info) = serde_json::from_str::<SperrInfo>(&text)
            && info.kennung == self.kennung
        {
            let _ = fs::remove_file(&self.pfad);
        }
    }
}

fn neue_info(jetzt: OffsetDateTime) -> SperrInfo {
    let zeit = zeit_schreiben(jetzt);
    SperrInfo {
        pc: rechnername(),
        benutzer: benutzername(),
        seit: zeit.clone(),
        lebenszeichen: zeit,
        kennung: format!("{}-{}", std::process::id(), jetzt.unix_timestamp_nanos()),
    }
}

fn rechnername() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| {
            fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unbekannter PC".into())
}

fn benutzername() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unbekannt".into())
}

pub(crate) fn zeit_schreiben(t: OffsetDateTime) -> String {
    t.format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

pub(crate) fn zeit_lesen(text: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339).ok()
}

pub(crate) fn uhrzeit_ortszeit(t: OffsetDateTime) -> String {
    let lokal = time::UtcOffset::current_local_offset()
        .map(|o| t.to_offset(o))
        .unwrap_or(t);
    format!("{:02}:{:02}", lokal.hour(), lokal.minute())
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Duration;

    #[test]
    fn zweiter_start_wird_abgewiesen_und_erste_sperre_verschwindet() {
        let dir = tempfile::tempdir().unwrap();
        let datei = dir.path().join("haushalt.hhb");
        let erste = Sperre::erwerben(&datei).unwrap();
        match Sperre::erwerben(&datei) {
            Err(Fehler::Gesperrt {
                vermutlich_veraltet,
                ..
            }) => assert!(!vermutlich_veraltet),
            other => panic!("erwartet Gesperrt, war {other:?}"),
        }
        erste.auffrischen().unwrap();
        drop(erste);
        assert!(!Sperre::pfad_fuer(&datei).exists());
        Sperre::erwerben(&datei).unwrap();
    }

    #[test]
    fn veraltete_sperre_wird_erkannt_und_uebernommen() {
        let dir = tempfile::tempdir().unwrap();
        let datei = dir.path().join("haushalt.hhb");
        let alt = OffsetDateTime::now_utc() - Duration::minutes(10);
        let erste = Sperre::erwerben_zum(&datei, alt).unwrap();
        let fehler = Sperre::erwerben(&datei).unwrap_err();
        assert!(matches!(
            fehler,
            Fehler::Gesperrt {
                vermutlich_veraltet: true,
                ..
            }
        ));
        let zweite = Sperre::uebernehmen(&datei).unwrap();
        // Die alte Instanz merkt, dass ihr die Sperre nicht mehr gehört, und löscht sie nicht.
        assert!(matches!(erste.auffrischen(), Err(Fehler::SperreVerloren)));
        drop(erste);
        assert!(Sperre::pfad_fuer(&datei).exists());
        drop(zweite);
        assert!(!Sperre::pfad_fuer(&datei).exists());
    }
}
