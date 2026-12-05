//! Schritt 8 · R: Updates aus den GitHub-Releases.
//!
//! Das Programm fragt (beim Start, abschaltbar, oder auf Knopfdruck) die Datei `latest.json` des
//! neuesten Releases ab (Adresse in `tauri.conf.json`, `plugins.updater.endpoints`). Gibt es eine
//! neuere Version, zeigt die Oberfläche sie mit ihren Neuigkeiten. Installiert wird nur auf Klick:
//! erst wird die Haushaltsdatei gesichert, dann der Installer geladen und seine Signatur mit dem
//! öffentlichen Schlüssel aus `tauri.conf.json` geprüft; danach schließt das Programm den Haushalt
//! (Sperrdatei weg), der Installer läuft und das Programm startet neu.
//!
//! Hier wird nichts aus dem Haushalt gesendet; die Abfrage ist ein einfaches Herunterladen.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use kern::notfall::neuigkeiten::{self, Neuigkeit, VERSION};
use kern::{Fehler, datum, einstellungen, sicherung};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use time::OffsetDateTime;

use crate::befehle::Antwort;
use crate::sitzung::{self, Programm};

/// Einstellung „Beim Start nach Updates suchen“ (Standard: ja).
pub const EINSTELLUNG_BEIM_START: &str = "update.beim_start";

/// So beginnt `plugins.updater.pubkey`, solange kein Schlüssel eingetragen ist
/// (gleicher Text wie in `werkzeuge/version.mjs`).
const PLATZHALTER_SCHLUESSEL: &str = "OEFFENTLICHER-SCHLUESSEL-FEHLT";

/// Unterordner neben der Haushaltsdatei, wenn noch kein Sicherungsziel gewählt ist.
const ORDNER_OHNE_ZIEL: &str = "Sicherungen vor Updates";

/// Ereignis an die Oberfläche während des Ladens (fertiger Text).
const EREIGNIS_FORTSCHRITT: &str = "update-fortschritt";

/// Ergebnis der letzten Suche in dieser Sitzung.
enum Gefunden {
    Aktuell,
    Neu(Box<Update>),
    Fehler(String),
}

struct Suche {
    zeit: OffsetDateTime,
    gefunden: Gefunden,
}

/// Hält das Ergebnis der letzten Suche, damit „Jetzt aktualisieren“ genau das gezeigte Update nimmt
/// und der Start nicht bei jedem Seitenwechsel neu fragt.
#[derive(Default)]
pub struct UpdateStand {
    letzte: Mutex<Option<Suche>>,
    installiert_gerade: AtomicBool,
}

/// Für die Oberfläche: Abschnitt „Programmversion und Updates“, Meldung beim Start, Hilfe › Über.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UpdateAnsicht {
    /// „Version 0.8.0“ – die laufende Version.
    pub version: String,
    /// `nicht_gesucht`, `aktuell`, `neu`, `fehler`, `nicht_eingerichtet`.
    pub stand: &'static str,
    /// Hauptsatz: „Version 0.8.1 verfügbar“, „Sie haben die neueste Version.“ …
    pub text: String,
    /// Kurzzeile des zugeklappten Abschnitts: „Update auf 0.8.1 verfügbar“ (die Version steht schon
    /// bei „Programmversion und Neuigkeiten“).
    pub kurz: String,
    /// „0.8.1“, nur wenn es ein Update gibt.
    pub neue_version: Option<String>,
    /// „Veröffentlicht am 04.12.2026“
    pub veroeffentlicht: Option<String>,
    /// Neuigkeiten der neuen Version (aus dem Release-Text, wie docs/WAS-IST-NEU.md aufgebaut).
    pub neuigkeiten: Vec<Neuigkeit>,
    /// „Zuletzt gesucht: 04.12.2026, 10:12“
    pub gesucht: Option<String>,
    /// Was beim Aktualisieren passiert.
    pub hinweis: String,
    /// Kann „Nach Updates suchen“ überhaupt etwas finden (öffentlicher Schlüssel eingetragen)?
    pub eingerichtet: bool,
    /// Läuft gerade eine Installation?
    pub laeuft: bool,
}

/// Neuigkeiten aus dem Release-Text. Der Text ist der oberste Abschnitt von docs/WAS-IST-NEU.md
/// („## Titel“ und Punkte „- …“); fehlt die Überschrift, gilt „Version x“ als Titel.
pub fn neuigkeiten_aus(text: Option<&str>, version: &str) -> Vec<Neuigkeit> {
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Vec::new();
    };
    let liste = neuigkeiten::lesen(text);
    if !liste.is_empty() {
        return liste;
    }
    let mit_titel = format!("## Version {version}\n{text}");
    let liste = neuigkeiten::lesen(&mit_titel);
    if !liste.is_empty() {
        return liste;
    }
    // Freier Text ohne Punkte: jede Zeile ein Punkt.
    vec![Neuigkeit {
        titel: format!("Version {version}"),
        punkte: text
            .lines()
            .map(str::trim)
            .filter(|z| !z.is_empty() && !z.starts_with('#'))
            .map(String::from)
            .collect(),
    }]
}

fn zeit_anzeigen(zeit: OffsetDateTime) -> String {
    let lokal = time::UtcOffset::current_local_offset()
        .map(|o| zeit.to_offset(o))
        .unwrap_or(zeit);
    format!(
        "{}, {:02}:{:02}",
        datum::anzeigen(lokal.date()),
        lokal.hour(),
        lokal.minute()
    )
}

const HINWEIS: &str = "Vor dem Update wird die Haushaltsdatei gesichert (ins gewählte Sicherungsziel, sonst in den Ordner „Sicherungen vor Updates“ neben der Datei). Danach schließt das Programm, installiert die neue Version und startet neu. Die Haushaltsdatei bleibt, wo sie ist.";

/// Baut die Ansicht aus dem Ergebnis der letzten Suche. Ohne Netz, ohne Haushalt.
fn ansicht(letzte: Option<&Suche>, eingerichtet: bool, laeuft: bool) -> UpdateAnsicht {
    let version = format!("Version {VERSION}");
    let mut a = UpdateAnsicht {
        version,
        stand: "nicht_gesucht",
        text: "Noch nicht nach Updates gesucht.".into(),
        kurz: "Noch nicht gesucht".into(),
        neue_version: None,
        veroeffentlicht: None,
        neuigkeiten: Vec::new(),
        gesucht: letzte.map(|s| format!("Zuletzt gesucht: {}", zeit_anzeigen(s.zeit))),
        hinweis: HINWEIS.into(),
        eingerichtet,
        laeuft,
    };
    if !eingerichtet {
        a.stand = "nicht_eingerichtet";
        a.kurz = "Nicht eingerichtet".into();
        a.text = "In dieser Fassung sind Updates nicht eingerichtet (selbst gebaut, ohne Signaturschlüssel). Neue Versionen gibt es auf der GitHub-Seite des Projekts.".into();
        return a;
    }
    match letzte.map(|s| &s.gefunden) {
        None => {}
        Some(Gefunden::Aktuell) => {
            a.stand = "aktuell";
            a.text = "Sie haben die neueste Version.".into();
            a.kurz = "Sie haben die neueste Version".into();
        }
        Some(Gefunden::Neu(update)) => {
            a.stand = "neu";
            a.text = format!("Version {} verfügbar", update.version);
            a.kurz = format!("Update auf {} verfügbar", update.version);
            a.neue_version = Some(update.version.clone());
            a.veroeffentlicht = update
                .date
                .map(|d| format!("Veröffentlicht am {}", datum::anzeigen(d.date())));
            a.neuigkeiten = neuigkeiten_aus(update.body.as_deref(), &update.version);
        }
        Some(Gefunden::Fehler(text)) => {
            a.stand = "fehler";
            a.text = text.clone();
            a.kurz = "Suche fehlgeschlagen".into();
        }
    }
    a
}

/// Verständlicher Text zu einem Fehler des Updaters.
pub fn fehlertext(fehler: &tauri_plugin_updater::Error) -> String {
    use tauri_plugin_updater::Error as E;
    match fehler {
        E::Reqwest(_) | E::Network(_) | E::Http(_) => {
            "GitHub ist gerade nicht erreichbar. Bitte die Internetverbindung prüfen und später noch einmal versuchen.".into()
        }
        E::ReleaseNotFound => {
            "Auf GitHub ist noch keine Version zum Aktualisieren veröffentlicht.".into()
        }
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::SignedVersionMismatch { .. }
        | E::MissingSignedVersion => {
            "Die Signatur des Updates passt nicht zum Schlüssel dieses Programms. Zur Sicherheit wird es nicht installiert.".into()
        }
        E::TargetNotFound(_) | E::TargetsNotFound(_) | E::UnsupportedOs | E::UnsupportedArch => {
            "Für dieses System gibt es in der neuen Version kein Update.".into()
        }
        E::Serialization(_) | E::Semver(_) => {
            "Die Angaben zur neuen Version auf GitHub sind unvollständig. Bitte später noch einmal versuchen.".into()
        }
        andere => format!("Das Update hat nicht geklappt: {andere}"),
    }
}

/// Ist ein echter öffentlicher Schlüssel eingetragen?
fn eingerichtet(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty() && !k.contains(PLATZHALTER_SCHLUESSEL))
}

fn updater(app: &AppHandle) -> Result<tauri_plugin_updater::Updater, String> {
    let fenster = app.clone();
    app.updater_builder()
        // Windows: Der Installer beendet das Programm mit `exit(0)`; vorher den Haushalt sauber
        // schließen, damit keine Sperrdatei liegen bleibt.
        .on_before_exit(move || {
            if let Some(programm) = fenster.try_state::<Programm>() {
                programm.schliessen();
            }
        })
        .build()
        .map_err(|e| fehlertext(&e))
}

/// Ordner für die Sicherung vor dem Update: das gewählte Sicherungsziel, sonst neben der Datei.
pub fn sicherungsordner(ziel: Option<PathBuf>, haushaltsdatei: &Path) -> PathBuf {
    ziel.unwrap_or_else(|| {
        haushaltsdatei
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(ORDNER_OHNE_ZIEL)
    })
}

/// Was vor dem Update gesichert wird – kurz unter der Sperre festgestellt.
enum Vorher {
    /// Offener echter Haushalt: normale Sicherung (ZIP mit Passphrase).
    Sicherung {
        datei: PathBuf,
        passphrase: String,
        ordner: PathBuf,
    },
    /// Beispielhaushalt offen oder Haushalt gesperrt: Kopie der verschlüsselten Datei.
    Kopie { datei: PathBuf, ordner: PathBuf },
    /// Es gibt keine Haushaltsdatei.
    Nichts,
}

fn vorher_feststellen(programm: &Programm) -> Vorher {
    let stand = programm.stand();
    if let Some(offen) = stand.offen.as_ref().filter(|o| !o.beispiel) {
        let ziel = stand.sicherungsziel().ok();
        return Vorher::Sicherung {
            datei: offen.haushalt.speicherort().to_path_buf(),
            passphrase: offen.passphrase.clone(),
            ordner: sicherungsordner(ziel, offen.haushalt.speicherort()),
        };
    }
    if !stand.speicherort.exists() {
        return Vorher::Nichts;
    }
    let ziel = stand
        .offen
        .as_ref()
        .and_then(|_| stand.sicherungsziel().ok());
    Vorher::Kopie {
        datei: stand.speicherort.clone(),
        ordner: sicherungsordner(ziel, &stand.speicherort),
    }
}

/// Sichert die Haushaltsdatei vor dem Update. Offen: eine normale Sicherung (ZIP mit Passphrase).
/// Sonst (Beispielhaushalt offen, Haushalt gesperrt): eine Kopie der verschlüsselten Datei.
/// Ergebnis: Satz für die Meldung, oder `None`, wenn es keine Haushaltsdatei gibt.
///
/// Review 4: Gesichert wird in einem eigenen Faden über eine eigene, nur lesende Verbindung zur
/// Datei (`sicherung::erstellen_ohne_sperre`). Fenster und andere Befehle bleiben frei, auch bei
/// einer großen Datei mit vielen Belegen; der Fortschritt kommt über `melden`.
async fn vorher_sichern(app: &AppHandle, programm: &Programm) -> Result<Option<String>, Fehler> {
    let vorher = vorher_feststellen(programm);
    let app2 = app.clone();
    let ergebnis = tauri::async_runtime::spawn_blocking(move || match vorher {
        Vorher::Nichts => Ok(None),
        Vorher::Kopie { datei, ordner } => {
            datei_kopieren(&datei, &ordner, sitzung::jetzt()).map(|t| Some((t, None)))
        }
        Vorher::Sicherung {
            datei,
            passphrase,
            ordner,
        } => {
            let melden = |text: &str| {
                let _ = app2.emit(EREIGNIS_FORTSCHRITT, text.to_string());
            };
            let zip = sicherung::erstellen_ohne_sperre(&datei, &passphrase, &ordner, &melden)?;
            Ok(Some((
                format!("Die Haushaltsdatei ist gesichert: {}", zip.display()),
                Some((datei, zip)),
            )))
        }
    })
    .await
    .map_err(|_| Fehler::Ungueltig("Das Sichern wurde unerwartet beendet.".into()))??;
    let Some((text, sicherung_von)) = ergebnis else {
        return Ok(None);
    };
    // „Letzte Sicherung“ vermerken – kurz unter der Sperre, nur wenn derselbe Haushalt noch offen ist.
    if let Some((datei, zip)) = sicherung_von {
        let stand = programm.stand();
        if let Some(offen) = stand
            .offen
            .as_ref()
            .filter(|o| o.haushalt.speicherort() == datei && !o.haushalt.ist_nur_lesend())
        {
            sicherung::letzte_vermerken(&offen.haushalt, &zip)?;
        }
    }
    Ok(Some(text))
}

/// Kopie der (verschlüsselten) Haushaltsdatei, z. B. `haushalt-vor-Update-2026-12-04-1012.hhb`.
pub fn datei_kopieren(datei: &Path, ordner: &Path, zeit: OffsetDateTime) -> Result<String, Fehler> {
    std::fs::create_dir_all(ordner)?;
    let stamm = datei
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "haushalt".into());
    let endung = datei
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let ziel = ordner.join(format!(
        "{stamm}-vor-Update-{}-{:02}{:02}{endung}",
        datum::iso(zeit.date()),
        zeit.hour(),
        zeit.minute()
    ));
    std::fs::copy(datei, &ziel)?;
    Ok(format!(
        "Die Haushaltsdatei ist gesichert (verschlüsselte Kopie): {}",
        ziel.display()
    ))
}

fn letzte_ansicht(app: &AppHandle, stand: &UpdateStand) -> UpdateAnsicht {
    let letzte = stand.letzte.lock().unwrap_or_else(|e| e.into_inner());
    ansicht(
        letzte.as_ref(),
        eingerichtet(app),
        stand.installiert_gerade.load(Ordering::SeqCst),
    )
}

/// Stand ohne Netz: laufende Version und das Ergebnis der letzten Suche dieser Sitzung.
#[tauri::command]
pub async fn update_ansicht(
    app: AppHandle,
    stand: State<'_, UpdateStand>,
) -> Antwort<UpdateAnsicht> {
    Ok(letzte_ansicht(&app, &stand))
}

/// Sucht nach einer neueren Version. `beim_start`: nur, wenn die Einstellung es erlaubt und in
/// dieser Sitzung noch nicht gesucht wurde (sonst bleibt es beim letzten Ergebnis).
#[tauri::command]
pub async fn update_pruefen(
    app: AppHandle,
    programm: State<'_, Programm>,
    stand: State<'_, UpdateStand>,
    beim_start: bool,
) -> Antwort<UpdateAnsicht> {
    if !eingerichtet(&app) {
        return Ok(letzte_ansicht(&app, &stand));
    }
    if beim_start {
        let schon = stand
            .letzte
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some();
        let erlaubt = {
            let s = programm.stand();
            match s.offen.as_ref() {
                Some(o) => einstellungen::lesen(&o.haushalt, EINSTELLUNG_BEIM_START)? != "nein",
                None => false,
            }
        };
        if schon || !erlaubt {
            return Ok(letzte_ansicht(&app, &stand));
        }
    }
    // Ohne Sperre des Haushalts: die Abfrage kann einige Sekunden dauern.
    let gefunden = match updater(&app) {
        Err(text) => Gefunden::Fehler(text),
        Ok(u) => match u.check().await {
            Ok(Some(update)) => Gefunden::Neu(Box::new(update)),
            Ok(None) => Gefunden::Aktuell,
            Err(e) => Gefunden::Fehler(fehlertext(&e)),
        },
    };
    *stand.letzte.lock().unwrap_or_else(|e| e.into_inner()) = Some(Suche {
        zeit: OffsetDateTime::now_utc(),
        gefunden,
    });
    Ok(letzte_ansicht(&app, &stand))
}

/// Sichert die Haushaltsdatei, lädt das gefundene Update, prüft die Signatur und installiert es.
/// Unter Windows endet das Programm dabei (der Installer startet es neu). Antwort: fertiger Text,
/// wenn das Programm weiterläuft (andere Systeme: Neustart folgt).
#[tauri::command]
pub async fn update_installieren(
    app: AppHandle,
    programm: State<'_, Programm>,
    stand: State<'_, UpdateStand>,
) -> Antwort<String> {
    let update = match stand
        .letzte
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|s| &s.gefunden)
    {
        Some(Gefunden::Neu(u)) => (**u).clone(),
        _ => {
            return Err(Fehler::Ungueltig(
                "Es ist kein Update gefunden. Bitte zuerst „Nach Updates suchen“.".into(),
            )
            .into());
        }
    };
    if stand.installiert_gerade.swap(true, Ordering::SeqCst) {
        return Err(Fehler::Ungueltig("Das Update wird schon installiert.".into()).into());
    }
    let ergebnis = installieren(&app, &programm, update).await;
    stand.installiert_gerade.store(false, Ordering::SeqCst);
    ergebnis
}

async fn installieren(app: &AppHandle, programm: &Programm, update: Update) -> Antwort<String> {
    let melden = |text: String| {
        let _ = app.emit(EREIGNIS_FORTSCHRITT, text);
    };

    melden("Die Haushaltsdatei wird gesichert …".into());
    let gesichert = vorher_sichern(app, programm).await.map_err(|e| {
        Fehler::Ungueltig(format!(
            "Vor dem Update ließ sich die Haushaltsdatei nicht sichern: {e} Das Update wurde nicht installiert."
        ))
    })?;
    if let Some(text) = &gesichert {
        melden(text.clone());
    }

    // Laden ohne Sperre des Haushalts.
    let mut geladen: usize = 0;
    let mut zuletzt_mb = u64::MAX;
    let bytes = update
        .download(
            |stueck, gesamt| {
                geladen += stueck;
                let mb = geladen as u64 / 1_000_000;
                if mb != zuletzt_mb {
                    zuletzt_mb = mb;
                    melden(match gesamt {
                        Some(g) => format!(
                            "Version {} wird geladen … {mb} von {} MB",
                            update.version,
                            g.div_ceil(1_000_000)
                        ),
                        None => format!("Version {} wird geladen … {mb} MB", update.version),
                    });
                }
            },
            || {},
        )
        .await
        .map_err(|e| Fehler::Ungueltig(fehlertext(&e)))?;

    melden(
        "Die Signatur ist geprüft. Das Programm schließt jetzt und installiert das Update …".into(),
    );
    // Windows: `install` schließt vorher den Haushalt (on_before_exit) und beendet das Programm.
    update
        .install(bytes)
        .map_err(|e| Fehler::Ungueltig(fehlertext(&e)))?;
    // Andere Systeme kommen hierher zurück: Haushalt schließen und neu starten.
    programm.schliessen();
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neuigkeiten_aus_dem_release_text() {
        let n = neuigkeiten_aus(
            Some("## Version 0.8.1 · Kleinigkeiten\n- Eins\n- Zwei\n  mit Umbruch\n"),
            "0.8.1",
        );
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].titel, "Version 0.8.1 · Kleinigkeiten");
        assert_eq!(n[0].punkte, vec!["Eins", "Zwei mit Umbruch"]);

        let ohne_titel = neuigkeiten_aus(Some("- Eins\n- Zwei"), "0.8.1");
        assert_eq!(ohne_titel[0].titel, "Version 0.8.1");
        assert_eq!(ohne_titel[0].punkte.len(), 2);

        let frei = neuigkeiten_aus(Some("Fehler behoben.\n\nSchneller."), "0.8.2");
        assert_eq!(frei[0].punkte, vec!["Fehler behoben.", "Schneller."]);

        assert!(neuigkeiten_aus(None, "1.0.0").is_empty());
        assert!(neuigkeiten_aus(Some("  \n"), "1.0.0").is_empty());
    }

    #[test]
    fn ansicht_je_stand() {
        let a = ansicht(None, true, false);
        assert_eq!(a.stand, "nicht_gesucht");
        assert_eq!(a.version, format!("Version {VERSION}"));
        assert!(a.gesucht.is_none());

        let aus = ansicht(None, false, false);
        assert_eq!(aus.stand, "nicht_eingerichtet");
        assert!(!aus.eingerichtet);

        let zeit = time::macros::datetime!(2026-12-04 09:12 UTC);
        let aktuell = ansicht(
            Some(&Suche {
                zeit,
                gefunden: Gefunden::Aktuell,
            }),
            true,
            false,
        );
        assert_eq!(aktuell.stand, "aktuell");
        assert_eq!(aktuell.kurz, "Sie haben die neueste Version");
        assert!(
            aktuell
                .gesucht
                .unwrap()
                .starts_with("Zuletzt gesucht: 04.12.2026, ")
        );

        let fehler = ansicht(
            Some(&Suche {
                zeit,
                gefunden: Gefunden::Fehler("GitHub ist gerade nicht erreichbar.".into()),
            }),
            true,
            false,
        );
        assert_eq!(fehler.stand, "fehler");
        assert_eq!(fehler.text, "GitHub ist gerade nicht erreichbar.");
    }

    #[test]
    fn fehler_verstaendlich() {
        use tauri_plugin_updater::Error as E;
        assert!(fehlertext(&E::ReleaseNotFound).contains("noch keine Version"));
        assert!(fehlertext(&E::MissingSignedVersion).contains("Signatur"));
        assert!(fehlertext(&E::Network("weg".into())).contains("nicht erreichbar"));
        assert!(fehlertext(&E::TargetNotFound("windows-x86_64".into())).contains("kein Update"));
    }

    #[test]
    fn sicherung_ohne_ziel_neben_der_datei() {
        let datei = Path::new("/daten/Haushaltsbuch/haushalt.hhb");
        assert_eq!(
            sicherungsordner(None, datei),
            Path::new("/daten/Haushaltsbuch/Sicherungen vor Updates")
        );
        assert_eq!(
            sicherungsordner(Some(PathBuf::from("/usb/sicherung")), datei),
            Path::new("/usb/sicherung")
        );
    }

    #[test]
    fn verschluesselte_kopie_vor_dem_update() {
        let tmp = tempfile::tempdir().unwrap();
        let datei = tmp.path().join("haushalt.hhb");
        std::fs::write(&datei, b"verschluesselt").unwrap();
        let ordner = tmp.path().join(ORDNER_OHNE_ZIEL);
        let text = datei_kopieren(
            &datei,
            &ordner,
            time::macros::datetime!(2026-12-04 10:12 UTC),
        )
        .unwrap();
        let kopie = ordner.join("haushalt-vor-Update-2026-12-04-1012.hhb");
        assert_eq!(std::fs::read(&kopie).unwrap(), b"verschluesselt");
        assert!(text.contains("verschlüsselte Kopie"));
    }

    /// Der Platzhalter in tauri.conf.json beginnt mit demselben Text, den das Programm erkennt.
    #[test]
    fn platzhalter_wie_in_der_konfiguration() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater = &conf["plugins"]["updater"];
        let schluessel = updater["pubkey"].as_str().unwrap();
        assert!(
            schluessel.contains(PLATZHALTER_SCHLUESSEL) || schluessel.len() > 40,
            "pubkey ist weder Platzhalter noch ein Schlüssel: {schluessel}"
        );
        assert_eq!(
            updater["endpoints"][0].as_str(),
            Some("https://github.com/Holly86/haushaltsbuch/releases/latest/download/latest.json")
        );
    }
}
