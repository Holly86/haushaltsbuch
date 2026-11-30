//! Was gerade geöffnet ist: Haushaltsdatei, Sperre, Passphrase (nur im Arbeitsspeicher).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use kern::datum::Tag;
use kern::sperre::Sperre;
use kern::{Ergebnis, Fehler, Haushalt, beispiel, einstellungen, sicherung};
use serde::Serialize;
use tauri::Manager;
use time::OffsetDateTime;

/// Umgebungsvariable, um eine andere Haushaltsdatei zu öffnen (z. B. für Tests).
const DATEI_VARIABLE: &str = "HHB_DATEI";

pub struct Offen {
    pub haushalt: Haushalt,
    /// Keine Sperre bei „Nur ansehen“.
    sperre: Option<Sperre>,
    /// Wird für die verschlüsselte Sicherung gebraucht. Verlässt nie das Programm.
    pub passphrase: String,
    pub beispiel: bool,
}

impl Offen {
    /// Stichtag für alle Ansichten. Der Beispielhaushalt hat ein festes Datum,
    /// damit seine Zahlen immer zu den Mockups passen.
    pub fn heute(&self) -> Tag {
        if self.beispiel {
            beispiel::HEUTE
        } else {
            jetzt().date()
        }
    }
}

pub struct Stand {
    pub offen: Option<Offen>,
    /// Pfad der echten Haushaltsdatei.
    pub speicherort: PathBuf,
    /// Ordner, in dem der Beispielhaushalt für diesen Programmlauf liegt.
    beispiel_ordner: PathBuf,
}

pub struct Programm(Mutex<Stand>);

#[derive(Serialize)]
pub struct SperrAnzeige {
    pub pc: String,
    pub benutzer: String,
    pub seit: String,
    pub vermutlich_veraltet: bool,
}

#[derive(Serialize)]
pub struct Zustand {
    pub offen: bool,
    pub beispiel: bool,
    pub nur_lesen: bool,
    pub haushalt: Option<String>,
    pub speicherort: String,
    pub datei_vorhanden: bool,
    pub sperre: Option<SperrAnzeige>,
    pub sperren_nach_minuten: u32,
}

pub fn jetzt() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

impl Programm {
    pub fn neu(app: &tauri::AppHandle) -> Result<Programm, Box<dyn std::error::Error>> {
        let speicherort = match std::env::var_os(DATEI_VARIABLE) {
            Some(p) => PathBuf::from(p),
            None => app
                .path()
                .document_dir()?
                .join("Haushaltsbuch")
                .join("haushalt.hhb"),
        };
        let beispiel_ordner = app
            .path()
            .app_local_data_dir()?
            .join(format!("beispiel-{}", std::process::id()));
        Ok(Programm(Mutex::new(Stand {
            offen: None,
            speicherort,
            beispiel_ordner,
        })))
    }

    pub fn stand(&self) -> MutexGuard<'_, Stand> {
        // Ein vergifteter Mutex heißt nur, dass ein Befehl abgebrochen ist; der Stand ist trotzdem gültig.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Lebenszeichen in die Sperrdatei schreiben. Rückgabe: Hinweistext, falls geschlossen werden musste.
    pub fn lebenszeichen(&self) -> Option<String> {
        let mut stand = self.stand();
        let ergebnis = stand.offen.as_ref()?.sperre.as_ref()?.auffrischen();
        match ergebnis {
            Ok(()) => None,
            Err(Fehler::SperreVerloren) => {
                stand.schliessen();
                Some(
                    "Der Haushalt wurde an einem anderen PC übernommen und hier geschlossen."
                        .into(),
                )
            }
            // Kurz nicht erreichbar (z. B. Netzlaufwerk): beim nächsten Mal erneut versuchen.
            Err(_) => None,
        }
    }

    pub fn schliessen(&self) {
        self.stand().schliessen();
    }
}

impl Stand {
    pub fn zustand(&self) -> Zustand {
        let datei_vorhanden = self.speicherort.exists();
        let sperre = match &self.offen {
            Some(_) => None,
            None => Sperre::lesen(&self.speicherort).map(|info| SperrAnzeige {
                vermutlich_veraltet: info.ist_veraltet(OffsetDateTime::now_utc()),
                seit: info.seit_anzeige(),
                pc: info.pc,
                benutzer: info.benutzer,
            }),
        };
        let sperren_nach_minuten = self
            .offen
            .as_ref()
            .and_then(|o| einstellungen::lesen(&o.haushalt, "sicherheit.sperren_nach_minuten").ok())
            .and_then(|w| w.parse().ok())
            .unwrap_or(15);
        Zustand {
            offen: self.offen.is_some(),
            beispiel: self.offen.as_ref().is_some_and(|o| o.beispiel),
            nur_lesen: self
                .offen
                .as_ref()
                .is_some_and(|o| o.haushalt.ist_nur_lesend()),
            haushalt: self.offen.as_ref().and_then(|o| o.haushalt.name().ok()),
            speicherort: self.speicherort.display().to_string(),
            datei_vorhanden,
            sperre,
            sperren_nach_minuten,
        }
    }

    pub fn offen(&self) -> Ergebnis<&Offen> {
        self.offen.as_ref().ok_or_else(|| {
            Fehler::Ungueltig("Der Haushalt ist gesperrt. Bitte erst öffnen.".into())
        })
    }

    /// Echten Haushalt öffnen. Bei `nur_lesen` ohne Sperre.
    pub fn entsperren(&mut self, passphrase: &str, nur_lesen: bool) -> Ergebnis<()> {
        self.schliessen();
        let pfad = self.speicherort.clone();
        let sperre = if nur_lesen {
            None
        } else {
            Some(Sperre::erwerben(&pfad)?)
        };
        // Schlägt das Öffnen fehl (falsche Passphrase), wird die Sperre beim Verlassen wieder entfernt.
        let haushalt = Haushalt::oeffnen(&pfad, passphrase, nur_lesen)?;
        self.offen = Some(Offen {
            haushalt,
            sperre,
            passphrase: passphrase.to_string(),
            beispiel: false,
        });
        self.automatisch_sichern();
        Ok(())
    }

    /// Fremde Sperre übernehmen, nachdem der Mensch das ausdrücklich bestätigt hat.
    pub fn sperre_uebernehmen(&mut self, passphrase: &str) -> Ergebnis<()> {
        self.schliessen();
        let pfad = self.speicherort.clone();
        // Erst die Passphrase prüfen, damit niemand ohne sie eine Sperre wegnehmen kann.
        drop(Haushalt::oeffnen(&pfad, passphrase, true)?);
        let sperre = Sperre::uebernehmen(&pfad)?;
        let haushalt = Haushalt::oeffnen(&pfad, passphrase, false)?;
        self.offen = Some(Offen {
            haushalt,
            sperre: Some(sperre),
            passphrase: passphrase.to_string(),
            beispiel: false,
        });
        self.automatisch_sichern();
        Ok(())
    }

    pub fn anlegen(&mut self, name: &str, passphrase: &str) -> Ergebnis<()> {
        self.schliessen();
        let name = name.trim();
        if name.is_empty() {
            return Err(Fehler::Ungueltig(
                "Bitte einen Namen für den Haushalt eingeben.".into(),
            ));
        }
        let pfad = self.speicherort.clone();
        let haushalt = Haushalt::anlegen(&pfad, passphrase, name)?;
        drop(haushalt);
        self.entsperren(passphrase, false)
    }

    /// Beispielhaushalt frisch anlegen und öffnen. Er liegt getrennt von echten Daten.
    pub fn beispiel_oeffnen(&mut self) -> Ergebnis<()> {
        self.schliessen();
        let pfad = self.beispiel_ordner.join("beispiel.hhb");
        if self.beispiel_ordner.exists() {
            std::fs::remove_dir_all(&self.beispiel_ordner)?;
        }
        std::fs::create_dir_all(&self.beispiel_ordner)?;
        let haushalt = beispiel::anlegen(&pfad)?;
        self.offen = Some(Offen {
            haushalt,
            sperre: None,
            passphrase: beispiel::PASSPHRASE.into(),
            beispiel: true,
        });
        Ok(())
    }

    /// Schließt den Haushalt. Die Sperre verschwindet, Beispieldaten werden gelöscht.
    pub fn schliessen(&mut self) {
        if let Some(offen) = self.offen.take() {
            let beispiel = offen.beispiel;
            drop(offen);
            if beispiel {
                let _ = std::fs::remove_dir_all(&self.beispiel_ordner);
            }
        }
    }

    /// Ordner, in den gesichert wird. Fehler, wenn noch keiner gewählt ist.
    pub fn sicherungsziel(&self) -> Ergebnis<PathBuf> {
        let offen = self.offen()?;
        let ziel = einstellungen::lesen(&offen.haushalt, "sicherung.ziel")?;
        if ziel.trim().is_empty() {
            return Err(Fehler::Ungueltig(
                "Bitte zuerst einen Ordner für die Sicherung wählen.".into(),
            ));
        }
        Ok(PathBuf::from(ziel))
    }

    /// Sichert ins eingestellte Ziel und räumt alte Sicherungen auf.
    pub fn sichern(&self) -> Ergebnis<PathBuf> {
        let offen = self.offen()?;
        if offen.beispiel {
            return Err(Fehler::Ungueltig(
                "Der Beispielhaushalt wird nicht gesichert.".into(),
            ));
        }
        let ziel = self.sicherungsziel()?;
        let datei = sicherung::erstellen(&offen.haushalt, &offen.passphrase, &ziel)?;
        sicherung::aufraeumen(&ziel)?;
        Ok(datei)
    }

    /// Die neueste Sicherung im Ziel suchen und prüfen.
    pub fn pruefen(&self) -> Ergebnis<sicherung::Pruefbericht> {
        let offen = self.offen()?;
        let ziel = self.sicherungsziel()?;
        let datei = sicherung::letzte(&offen.haushalt)?
            .map(|l| PathBuf::from(l.datei))
            .filter(|p| p.exists())
            .or_else(|| neueste_sicherung(&ziel))
            .ok_or_else(|| {
                Fehler::Ungueltig("Im Sicherungsordner liegt noch keine Sicherung.".into())
            })?;
        let bericht = sicherung::pruefen(&datei, &offen.passphrase)?;
        if !offen.haushalt.ist_nur_lesend() {
            sicherung::pruefung_vermerken(&offen.haushalt, &bericht)?;
        }
        Ok(bericht)
    }

    /// Tägliche Sicherung beim Öffnen nachholen. Fehler werden protokolliert, blockieren aber nicht.
    fn automatisch_sichern(&self) {
        let Ok(offen) = self.offen() else { return };
        if offen.beispiel || offen.haushalt.ist_nur_lesend() {
            return;
        }
        let aktiv = einstellungen::lesen(&offen.haushalt, "sicherung.automatisch")
            .map(|w| w != "aus")
            .unwrap_or(false);
        let ziel_gesetzt = self.sicherungsziel().is_ok();
        let faellig =
            sicherung::ist_faellig(&offen.haushalt, OffsetDateTime::now_utc()).unwrap_or(false);
        if aktiv
            && ziel_gesetzt
            && faellig
            && let Err(e) = self.sichern()
        {
            let _ = offen.haushalt.protokollieren(
                kern::datei::Quelle::Automatik,
                "sicherung_fehlgeschlagen",
                &e.to_string(),
            );
        }
    }
}

fn neueste_sicherung(ordner: &Path) -> Option<PathBuf> {
    std::fs::read_dir(ordner)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("Haushaltsbuch-Sicherung-") && n.ends_with(".zip"))
        })
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stand(ordner: &Path) -> Stand {
        Stand {
            offen: None,
            speicherort: ordner.join("daten").join("haushalt.hhb"),
            beispiel_ordner: ordner.join("beispiel-test"),
        }
    }

    const PASS: &str = "erfundene-passphrase";

    #[test]
    fn anlegen_sperren_und_zweiter_start() {
        let tmp = tempfile::tempdir().unwrap();
        let mut erster = stand(tmp.path());
        assert!(!erster.zustand().datei_vorhanden);
        erster.anlegen("Testhaushalt", PASS).unwrap();
        let z = erster.zustand();
        assert!(z.offen && !z.nur_lesen && !z.beispiel);
        assert_eq!(z.haushalt.as_deref(), Some("Testhaushalt"));
        assert_eq!(z.sperren_nach_minuten, 15);

        // Zweiter Programmlauf: sieht die Sperre, darf aber nur ansehen.
        let mut zweiter = stand(tmp.path());
        let sperre = zweiter.zustand().sperre.expect("Sperre sichtbar");
        assert!(!sperre.vermutlich_veraltet);
        assert!(matches!(
            zweiter.entsperren(PASS, false),
            Err(Fehler::Gesperrt { .. })
        ));
        zweiter.entsperren(PASS, true).unwrap();
        assert!(zweiter.zustand().nur_lesen);
        assert!(matches!(zweiter.sichern(), Err(Fehler::Ungueltig(_))));

        // Übernehmen nur mit richtiger Passphrase.
        let mut dritter = stand(tmp.path());
        assert!(matches!(
            dritter.sperre_uebernehmen("falsch-falsch"),
            Err(Fehler::FalschePassphrase)
        ));
        dritter.sperre_uebernehmen(PASS).unwrap();
        assert!(dritter.offen.as_ref().unwrap().sperre.is_some());

        // Der erste merkt beim nächsten Lebenszeichen, dass er die Sperre verloren hat.
        let verloren = erster
            .offen
            .as_ref()
            .unwrap()
            .sperre
            .as_ref()
            .unwrap()
            .auffrischen();
        assert!(matches!(verloren, Err(Fehler::SperreVerloren)));

        dritter.schliessen();
        assert!(!Sperre::pfad_fuer(&dritter.speicherort).exists());
    }

    #[test]
    fn falsche_passphrase_hinterlaesst_keine_sperre() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.anlegen("Testhaushalt", PASS).unwrap();
        s.schliessen();
        assert!(matches!(
            s.entsperren("ganz-falsch", false),
            Err(Fehler::FalschePassphrase)
        ));
        assert!(s.zustand().sperre.is_none());
        assert!(!s.zustand().offen);
    }

    #[test]
    fn sichern_und_pruefen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.anlegen("Testhaushalt", PASS).unwrap();
        assert!(matches!(s.sichern(), Err(Fehler::Ungueltig(_))));
        let ziel = tmp.path().join("sicherung");
        einstellungen::setzen(
            &s.offen().unwrap().haushalt,
            "sicherung.ziel",
            &ziel.display().to_string(),
        )
        .unwrap();
        let datei = s.sichern().unwrap();
        assert!(datei.exists());
        let bericht = s.pruefen().unwrap();
        assert!(bericht.in_ordnung, "{}", bericht.text);
    }

    #[test]
    fn beispiel_liegt_getrennt_und_verschwindet() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.beispiel_oeffnen().unwrap();
        let z = s.zustand();
        assert!(z.offen && z.beispiel);
        assert!(!z.datei_vorhanden, "echte Datei bleibt unberührt");
        assert_eq!(s.offen().unwrap().heute(), beispiel::HEUTE);
        assert!(matches!(s.sichern(), Err(Fehler::Ungueltig(_))));
        s.schliessen();
        assert!(!s.beispiel_ordner.exists());
    }
}
