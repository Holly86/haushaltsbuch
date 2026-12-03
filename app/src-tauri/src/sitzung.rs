//! Was gerade geöffnet ist: Haushaltsdatei, Sperre, Passphrase (nur im Arbeitsspeicher).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use kern::datum::Tag;
use kern::speicherort::{self, Herkunft};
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
    /// R2: Woher der Ort kommt (Umgebungsvariable, gemerkt, bisher, Vorschlag).
    herkunft: Herkunft,
    /// R2: Beim ersten Start – warum nicht „Dokumente“ vorgeschlagen wird.
    vorschlag_grund: Option<String>,
    /// R2: Ordner der Programm-Einstellungsdatei. `None`: nichts merken (z. B. bei `HHB_DATEI`).
    programm_ordner: Option<PathBuf>,
    /// R2: Nach einem Umzug in diesem Programmlauf: die alte Datei (bis „entfernen“ oder „behalten“).
    alte_datei: Option<PathBuf>,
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
    /// R2: Ordner der Haushaltsdatei.
    pub ordner: String,
    /// R2: Warnung zum Ort (OneDrive, gemerkter Ort nicht erreichbar). Sonst leer.
    pub ort_hinweis: Option<String>,
    /// R2: Erster Start mit Vorschlag – warum nicht „Dokumente“. Sonst leer.
    pub ort_vorschlag: Option<String>,
    /// R2: Alte Datei nach einem Umzug, solange noch nicht entschieden ist, was mit ihr geschieht.
    pub alte_datei: Option<String>,
}

pub fn jetzt() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

impl Programm {
    /// R2: Ort der Haushaltsdatei: `HHB_DATEI` (Tests) → gemerkter Ort (Programm-Einstellungsdatei
    /// in `app_config_dir`) → bisheriger Ort `Dokumente\Haushaltsbuch`, wenn dort eine Datei liegt →
    /// Vorschlag (lokal, wenn „Dokumente“ in OneDrive liegt).
    pub fn neu(app: &tauri::AppHandle) -> Result<Programm, Box<dyn std::error::Error>> {
        let umgebung = std::env::var_os(DATEI_VARIABLE).map(PathBuf::from);
        let programm_ordner = if umgebung.is_some() {
            None
        } else {
            app.path().app_config_dir().ok()
        };
        let gewaehlt = programm_ordner
            .as_deref()
            .map(speicherort::programm_lesen)
            .and_then(|e| e.haushaltsdatei);
        let dokumente = app.path().document_dir().ok();
        let heim = app.path().home_dir()?;
        let ort = speicherort::bestimmen(umgebung, gewaehlt, dokumente.as_deref(), &heim);
        let beispiel_ordner = app
            .path()
            .app_local_data_dir()?
            .join(format!("beispiel-{}", std::process::id()));
        Ok(Programm(Mutex::new(Stand {
            offen: None,
            speicherort: ort.datei,
            beispiel_ordner,
            herkunft: ort.herkunft,
            vorschlag_grund: ort.grund,
            programm_ordner,
            alte_datei: None,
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
            ordner: self
                .speicherort
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            ort_hinweis: speicherort::hinweis(&self.speicherort, self.herkunft),
            ort_vorschlag: if datei_vorhanden {
                None
            } else {
                self.vorschlag_grund.clone()
            },
            alte_datei: self.alte_datei.as_ref().map(|p| p.display().to_string()),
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
        // R2: Was sich öffnen ließ, ist ab jetzt der gemerkte Ort.
        let _ = self.ort_merken();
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
        let _ = self.ort_merken();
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

    // ── R2 Speicherort ──────────────────────────────────────────────────────

    /// Schreibt den jetzigen Ort in die Programm-Einstellungsdatei (nicht bei `HHB_DATEI`).
    fn ort_merken(&mut self) -> Ergebnis<()> {
        let Some(ordner) = &self.programm_ordner else {
            return Ok(());
        };
        let mut e = speicherort::programm_lesen(ordner);
        if e.haushaltsdatei.as_deref() != Some(self.speicherort.as_path()) {
            e.haushaltsdatei = Some(self.speicherort.clone());
            speicherort::programm_schreiben(ordner, &e)?;
        }
        self.herkunft = Herkunft::Gewaehlt;
        Ok(())
    }

    /// Vor dem Anlegen: anderen Ordner für die neue Haushaltsdatei wählen. Liegt dort schon eine,
    /// wird sie beim Entsperren geöffnet. Gemerkt wird der Ort erst, wenn das Öffnen gelingt.
    pub fn ordner_waehlen(&mut self, ordner: &Path) -> Ergebnis<()> {
        if self.offen.is_some() {
            return Err(Fehler::Ungueltig(
                "Bitte den Haushalt erst sperren. Umziehen geht unter System › Daten und Sicherung."
                    .into(),
            ));
        }
        self.speicherort = ordner.join(speicherort::DATEINAME);
        self.vorschlag_grund = None;
        if self.herkunft != Herkunft::Umgebung {
            self.herkunft = Herkunft::Vorschlag;
        }
        Ok(())
    }

    /// „Andere Haushaltsdatei öffnen …“: schließt den offenen Haushalt und zeigt beim Entsperren
    /// die gewählte Datei. Gemerkt wird sie, sobald sie sich öffnen lässt.
    pub fn andere_datei(&mut self, datei: &Path) -> Ergebnis<()> {
        if !datei.is_file() {
            return Err(Fehler::DateiFehlt(datei.display().to_string()));
        }
        self.schliessen();
        self.speicherort = datei.to_path_buf();
        self.vorschlag_grund = None;
        self.alte_datei = None;
        if self.herkunft != Herkunft::Umgebung {
            self.herkunft = Herkunft::Vorschlag;
        }
        Ok(())
    }

    /// „Speicherort ändern …“: Haushaltsdatei sicher in `ziel_ordner` umziehen
    /// (siehe `kern::speicherort::umziehen`). Ist der Haushalt offen, wird er mit seiner Sperre
    /// umgezogen und am neuen Ort wieder geöffnet; sonst braucht es die Passphrase.
    /// Die alte Datei bleibt liegen, bis der Mensch über `alte_datei` entscheidet.
    pub fn umziehen(&mut self, ziel_ordner: &Path, passphrase: Option<&str>) -> Ergebnis<String> {
        let alt = self.speicherort.clone();
        let Some(offen) = self.offen.take() else {
            let passphrase = passphrase.filter(|p| !p.is_empty()).ok_or_else(|| {
                Fehler::Ungueltig(
                    "Bitte erst die Passphrase eingeben – damit wird die Kopie am neuen Ort geprüft."
                        .into(),
                )
            })?;
            let umzug = speicherort::umziehen(&alt, ziel_ordner, passphrase, None)?;
            let neu = umzug.datei.clone();
            if let Err(e) = self.umschalten(&alt, &neu) {
                aufraeumen(umzug);
                return Err(e);
            }
            drop(umzug.sperre); // geschlossen umgezogen: nichts bleibt gesperrt
            return Ok(umzug_text(&neu, &alt));
        };
        if offen.beispiel {
            self.offen = Some(offen);
            return Err(Fehler::Ungueltig(
                "Der Beispielhaushalt hat keinen Speicherort. Bitte erst sperren und den eigenen Haushalt öffnen.".into(),
            ));
        }
        if offen.haushalt.ist_nur_lesend() {
            self.offen = Some(offen);
            return Err(Fehler::Ungueltig(
                "Nur zum Ansehen geöffnet: Umziehen geht erst, wenn die Datei woanders geschlossen ist."
                    .into(),
            ));
        }
        let Offen {
            haushalt,
            sperre,
            passphrase,
            beispiel,
        } = offen;
        // Verbindung schließen, Sperre behalten: So kann niemand dazwischen öffnen.
        drop(haushalt);
        let wieder_oeffnen = |stand: &mut Stand, sperre: Option<Sperre>| -> Ergebnis<()> {
            let haushalt = Haushalt::oeffnen(&alt, &passphrase, false)?;
            stand.offen = Some(Offen {
                haushalt,
                sperre,
                passphrase: passphrase.clone(),
                beispiel,
            });
            Ok(())
        };
        let umzug = match speicherort::umziehen(&alt, ziel_ordner, &passphrase, sperre.as_ref()) {
            Ok(u) => u,
            Err(e) => {
                wieder_oeffnen(self, sperre)?;
                return Err(e);
            }
        };
        let neu = umzug.datei.clone();
        if let Err(e) = self.umschalten(&alt, &neu) {
            aufraeumen(umzug);
            wieder_oeffnen(self, sperre)?;
            return Err(e);
        }
        drop(sperre); // alte Sperrdatei verschwindet
        let haushalt = Haushalt::oeffnen(&neu, &passphrase, false)?;
        self.offen = Some(Offen {
            haushalt,
            sperre: Some(umzug.sperre),
            passphrase,
            beispiel,
        });
        Ok(umzug_text(&neu, &alt))
    }

    /// Neuen Ort merken (zuerst – misslingt das, bleibt alles beim Alten) und umschalten.
    fn umschalten(&mut self, alt: &Path, neu: &Path) -> Ergebnis<()> {
        let vorher = (self.speicherort.clone(), self.herkunft);
        self.speicherort = neu.to_path_buf();
        if let Err(e) = self.ort_merken() {
            (self.speicherort, self.herkunft) = vorher;
            return Err(Fehler::Ungueltig(format!(
                "Der neue Ort ließ sich nicht merken ({e}). Die Haushaltsdatei bleibt am alten Ort."
            )));
        }
        self.vorschlag_grund = None;
        self.alte_datei = Some(alt.to_path_buf());
        Ok(())
    }

    /// Nach einem Umzug: alte Datei entfernen (nur auf ausdrücklichen Wunsch) oder behalten.
    pub fn alte_datei(&mut self, entfernen: bool) -> Ergebnis<String> {
        let alt = self
            .alte_datei
            .clone()
            .ok_or_else(|| Fehler::Ungueltig("Es gibt keine alte Datei mehr.".into()))?;
        if entfernen {
            speicherort::alte_entfernen(&alt, &self.speicherort)?;
            self.alte_datei = None;
            Ok(format!(
                "Die alte Haushaltsdatei unter {} ist entfernt.",
                alt.display()
            ))
        } else {
            self.alte_datei = None;
            Ok(format!(
                "Die alte Haushaltsdatei bleibt unter {} liegen – als Kopie vom Stand des Umzugs. Bitte nicht mehr mit ihr weiterarbeiten.",
                alt.display()
            ))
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

/// Misslungenes Umschalten: Kopie am neuen Ort wieder entfernen (die alte Datei ist unberührt).
fn aufraeumen(umzug: speicherort::Umzug) {
    let datei = umzug.datei.clone();
    drop(umzug.sperre);
    let _ = std::fs::remove_file(datei);
}

fn umzug_text(neu: &Path, alt: &Path) -> String {
    format!(
        "Die Haushaltsdatei liegt jetzt unter {}. Die Kopie ist geprüft. Die alte Datei liegt noch unter {}.",
        neu.display(),
        alt.display()
    )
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
            herkunft: Herkunft::Vorschlag,
            vorschlag_grund: None,
            programm_ordner: Some(ordner.join("programm")),
            alte_datei: None,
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

    // ── R2 Speicherort ──

    #[test]
    fn angelegter_ort_wird_gemerkt() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.ordner_waehlen(&tmp.path().join("lokal")).unwrap();
        assert!(!s.zustand().datei_vorhanden);
        s.anlegen("Testhaushalt", PASS).unwrap();
        let gemerkt = speicherort::programm_lesen(&tmp.path().join("programm"));
        assert_eq!(
            gemerkt.haushaltsdatei,
            Some(tmp.path().join("lokal").join(speicherort::DATEINAME))
        );
        // Während der Haushalt offen ist, wird kein anderer Ordner „gewählt“.
        assert!(s.ordner_waehlen(&tmp.path().join("x")).is_err());
    }

    #[test]
    fn umzug_des_offenen_haushalts() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.anlegen("Testhaushalt", PASS).unwrap();
        let alt = s.speicherort.clone();
        let ziel = tmp.path().join("lokal");
        let text = s.umziehen(&ziel, None).unwrap();
        assert!(text.contains("Die Kopie ist geprüft"), "{text}");
        let neu = ziel.join(speicherort::DATEINAME);
        assert_eq!(s.speicherort, neu);
        let z = s.zustand();
        assert!(z.offen, "bleibt offen – jetzt am neuen Ort");
        assert_eq!(
            z.alte_datei.as_deref(),
            Some(alt.display().to_string().as_str())
        );
        assert!(Sperre::pfad_fuer(&neu).exists());
        assert!(!Sperre::pfad_fuer(&alt).exists(), "alte Sperre ist weg");
        assert!(alt.exists(), "alte Datei bleibt bis zur Rückfrage");
        assert_eq!(
            speicherort::programm_lesen(&tmp.path().join("programm")).haushaltsdatei,
            Some(neu.clone())
        );
        // Weiterarbeiten geht am neuen Ort.
        einstellungen::setzen(&s.offen().unwrap().haushalt, "sicherung.ziel", "x").unwrap();
        // Erst auf ausdrücklichen Wunsch entfernen.
        s.alte_datei(true).unwrap();
        assert!(!alt.exists());
        assert!(s.zustand().alte_datei.is_none());
        assert!(s.alte_datei(true).is_err());
    }

    #[test]
    fn misslungener_umzug_laesst_alles_beim_alten() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.anlegen("Testhaushalt", PASS).unwrap();
        let alt = s.speicherort.clone();
        let ordner = alt.parent().unwrap().to_path_buf();
        assert!(s.umziehen(&ordner, None).is_err(), "gleicher Ort");
        assert_eq!(s.speicherort, alt);
        assert!(s.zustand().offen, "wieder offen");
        assert!(Sperre::pfad_fuer(&alt).exists(), "Sperre gehalten");
        assert!(s.zustand().alte_datei.is_none());
        // Beispielhaushalt hat keinen Ort zum Umziehen.
        s.beispiel_oeffnen().unwrap();
        assert!(s.umziehen(&tmp.path().join("y"), None).is_err());
        assert!(s.zustand().beispiel);
    }

    #[test]
    fn umzug_gesperrt_braucht_passphrase_und_beachtet_fremde_sperre() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.anlegen("Testhaushalt", PASS).unwrap();
        s.schliessen();
        let alt = s.speicherort.clone();
        let ziel = tmp.path().join("lokal");
        assert!(s.umziehen(&ziel, None).is_err(), "ohne Passphrase nicht");
        // Woanders geöffnet: nicht umziehen.
        let mut anderer = stand(tmp.path());
        anderer.entsperren(PASS, false).unwrap();
        assert!(matches!(
            s.umziehen(&ziel, Some(PASS)),
            Err(Fehler::Gesperrt { .. })
        ));
        anderer.schliessen();
        s.umziehen(&ziel, Some(PASS)).unwrap();
        assert!(!s.zustand().offen);
        assert!(s.zustand().datei_vorhanden);
        assert!(
            !Sperre::pfad_fuer(&s.speicherort).exists(),
            "nichts bleibt gesperrt"
        );
        s.alte_datei(false).unwrap();
        assert!(alt.exists(), "behalten heißt behalten");
        s.entsperren(PASS, false).unwrap();
    }

    #[test]
    fn andere_datei_oeffnen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = stand(tmp.path());
        s.anlegen("Erster", PASS).unwrap();
        let zweite = tmp.path().join("zweiter").join("haushalt.hhb");
        drop(Haushalt::anlegen(&zweite, PASS, "Zweiter").unwrap());
        assert!(s.andere_datei(&tmp.path().join("fehlt.hhb")).is_err());
        s.andere_datei(&zweite).unwrap();
        assert!(!s.zustand().offen, "der erste ist geschlossen");
        s.entsperren(PASS, false).unwrap();
        assert_eq!(s.zustand().haushalt.as_deref(), Some("Zweiter"));
        assert_eq!(
            speicherort::programm_lesen(&tmp.path().join("programm")).haushaltsdatei,
            Some(zweite)
        );
    }
}
