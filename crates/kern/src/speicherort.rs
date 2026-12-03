//! Wo die Haushaltsdatei liegt (Schritt 6 · R2).
//!
//! - **Vorschlag beim ersten Start:** `Dokumente\Haushaltsbuch`. Liegt „Dokumente“ in OneDrive
//!   (Windows leitet den Ordner oft dorthin um, bei Firmen-PCs in „OneDrive - <Firma>“), schlägt
//!   das Programm stattdessen einen Ordner nur auf diesem PC vor und sagt in einem Satz, warum.
//! - **Programm-Einstellungsdatei:** Der gewählte Ort steht in einer kleinen Datei des Programms
//!   (nicht in der Haushaltsdatei – die muss man ja erst finden).
//! - **Umzug:** Sperre beachten, Datei kopieren, Kopie öffnen und prüfen, erst dann umschalten.
//!   Die alte Datei bleibt liegen, bis der Mensch ausdrücklich „entfernen“ sagt.

use crate::datei::Haushalt;
use crate::fehler::{Ergebnis, Fehler};
use crate::sperre::Sperre;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

/// Name der Haushaltsdatei in einem neu gewählten Ordner.
pub const DATEINAME: &str = "haushalt.hhb";
/// Name des Ordners, den das Programm vorschlägt.
pub const ORDNERNAME: &str = "Haushaltsbuch";
/// Name der Programm-Einstellungsdatei im Einstellungsordner des Programms.
pub const PROGRAMM_DATEI: &str = "programm.json";

/// Hilfsdateien, die SQLite neben der Datenbank anlegt, solange sie benutzt wird.
const HILFSDATEIEN: [&str; 3] = ["-journal", "-wal", "-shm"];

// ── OneDrive erkennen ──────────────────────────────────────────────────────

/// Name des OneDrive-Ordners im Pfad, z. B. „OneDrive - Beispiel GmbH“ oder „OneDrive“.
/// `None`: Der Pfad liegt nicht in OneDrive. Erkennt `\` und `/` als Trenner, damit es auch
/// Windows-Pfade auf anderen Systemen richtig liest.
pub fn onedrive_ordner(pfad: &Path) -> Option<String> {
    let text = pfad.to_string_lossy();
    text.split(['\\', '/'])
        .find(|teil| ist_onedrive_name(teil))
        .map(str::to_string)
}

fn ist_onedrive_name(teil: &str) -> bool {
    let klein = teil.to_lowercase();
    let Some(rest) = klein.strip_prefix("onedrive") else {
        return false;
    };
    // „OneDrive“, „OneDrive - Firma“, „OneDrive-Firma“, „OneDrive (Firma)“ – nicht „OneDriveTemp“.
    rest.is_empty() || rest.starts_with([' ', '-', '–', '('])
}

/// „OneDrive - Beispiel GmbH“ ist das Konto einer Firma oder Schule, „OneDrive“ das private.
fn ist_dienstlich(onedrive: &str) -> bool {
    onedrive.len() > "OneDrive".len()
}

// ── Vorschlag und Ort beim Start ───────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ortsvorschlag {
    pub datei: PathBuf,
    /// Satz, warum nicht „Dokumente“ vorgeschlagen wird. `None`, wenn es „Dokumente“ ist.
    pub grund: Option<String>,
}

/// Vorschlag für den ersten Start: `Dokumente\Haushaltsbuch\haushalt.hhb` – außer „Dokumente“
/// liegt in OneDrive (oder ist unbekannt), dann `<Benutzerordner>\Haushaltsbuch\haushalt.hhb`.
pub fn vorschlagen(dokumente: Option<&Path>, benutzerordner: &Path) -> Ortsvorschlag {
    match dokumente {
        Some(d) => match onedrive_ordner(d) {
            None => Ortsvorschlag {
                datei: d.join(ORDNERNAME).join(DATEINAME),
                grund: None,
            },
            Some(od) => Ortsvorschlag {
                datei: benutzerordner.join(ORDNERNAME).join(DATEINAME),
                grund: Some(format!(
                    "Ihr Ordner „Dokumente“ wird mit OneDrive („{od}“) abgeglichen{}. Darum schlägt das Programm einen Ordner nur auf diesem PC vor.",
                    if ist_dienstlich(&od) {
                        " – das ist meist das Konto einer Firma oder Schule"
                    } else {
                        ""
                    }
                )),
            },
        },
        None => Ortsvorschlag {
            datei: benutzerordner.join(ORDNERNAME).join(DATEINAME),
            grund: None,
        },
    }
}

/// Woher der Ort beim Start kommt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herkunft {
    /// Umgebungsvariable `HHB_DATEI` (Tests). Hat Vorrang vor allem anderen.
    Umgebung,
    /// Vom Menschen gewählt und in der Programm-Einstellungsdatei gemerkt.
    Gewaehlt,
    /// Ältere Programmversionen legten die Datei immer unter `Dokumente\Haushaltsbuch` an.
    /// Liegt dort eine, wird sie weiter benutzt.
    Bisher,
    /// Erster Start: noch keine Datei, der Ort ist ein Vorschlag.
    Vorschlag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ort {
    pub datei: PathBuf,
    pub herkunft: Herkunft,
    /// Nur beim Vorschlag: warum nicht „Dokumente“.
    pub grund: Option<String>,
}

/// Bestimmt den Ort der Haushaltsdatei beim Start.
/// Reihenfolge: `HHB_DATEI` → gemerkter Ort → bisheriger Ort mit vorhandener Datei → Vorschlag.
pub fn bestimmen(
    umgebung: Option<PathBuf>,
    gewaehlt: Option<PathBuf>,
    dokumente: Option<&Path>,
    benutzerordner: &Path,
) -> Ort {
    if let Some(datei) = umgebung {
        return Ort {
            datei,
            herkunft: Herkunft::Umgebung,
            grund: None,
        };
    }
    if let Some(datei) = gewaehlt {
        return Ort {
            datei,
            herkunft: Herkunft::Gewaehlt,
            grund: None,
        };
    }
    if let Some(d) = dokumente {
        let bisher = d.join(ORDNERNAME).join(DATEINAME);
        if bisher.exists() {
            return Ort {
                datei: bisher,
                herkunft: Herkunft::Bisher,
                grund: None,
            };
        }
    }
    let v = vorschlagen(dokumente, benutzerordner);
    Ort {
        datei: v.datei,
        herkunft: Herkunft::Vorschlag,
        grund: v.grund,
    }
}

/// Warnung zum jetzigen Ort, wenn es eine gibt: Datei liegt in OneDrive, oder der gemerkte Ort
/// ist nicht erreichbar.
pub fn hinweis(datei: &Path, herkunft: Herkunft) -> Option<String> {
    if herkunft == Herkunft::Gewaehlt && !datei.exists() {
        return Some(
            "Am gemerkten Ort liegt keine Haushaltsdatei – vielleicht ist das Laufwerk nicht verbunden. „Andere Haushaltsdatei öffnen …“ sucht sie; ein neuer Haushalt würde hier leer angelegt."
                .into(),
        );
    }
    let od = onedrive_ordner(datei)?;
    Some(if ist_dienstlich(&od) {
        format!(
            "Die Haushaltsdatei liegt in „{od}“ – das ist meist das OneDrive einer Firma oder Schule, und private Finanzen gehören nicht dorthin. „Speicherort ändern …“ zieht sie an einen Ort nur auf diesem PC um."
        )
    } else {
        "Die Haushaltsdatei liegt in OneDrive und wird (verschlüsselt) mit der Cloud abgeglichen. Soll sie nur auf diesem PC liegen: „Speicherort ändern …“."
            .into()
    })
}

// ── Programm-Einstellungsdatei ─────────────────────────────────────────────

/// Inhalt der Programm-Einstellungsdatei. Steht außerhalb der Haushaltsdatei, enthält nur den Ort.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgrammEinstellungen {
    /// Vom Menschen gewählte Haushaltsdatei (voller Pfad).
    #[serde(default)]
    pub haushaltsdatei: Option<PathBuf>,
}

/// Liest die Programm-Einstellungsdatei. Fehlt sie oder ist sie unlesbar, gelten die Standards
/// (dann schlägt das Programm den Ort wie beim ersten Start vor – nichts geht verloren).
pub fn programm_lesen(ordner: &Path) -> ProgrammEinstellungen {
    fs::read_to_string(ordner.join(PROGRAMM_DATEI))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Schreibt die Programm-Einstellungsdatei (erst unter anderem Namen, dann umbenennen).
pub fn programm_schreiben(ordner: &Path, e: &ProgrammEinstellungen) -> Ergebnis<()> {
    fs::create_dir_all(ordner)?;
    let ziel = ordner.join(PROGRAMM_DATEI);
    let tmp = ordner.join(format!("{PROGRAMM_DATEI}.neu"));
    fs::write(&tmp, serde_json::to_string_pretty(e)?)?;
    fs::rename(&tmp, &ziel)?;
    Ok(())
}

// ── Umzug ──────────────────────────────────────────────────────────────────

/// Ergebnis eines gelungenen Umzugs: die geprüfte Kopie und ihre Sperre.
#[derive(Debug)]
pub struct Umzug {
    pub datei: PathBuf,
    /// Sperre der neuen Datei. Wer sie fallen lässt, gibt die Datei frei.
    pub sperre: Sperre,
}

fn nicht_beschreibbar(ordner: &Path) -> Fehler {
    Fehler::Ungueltig(format!(
        "In den Ordner {} kann das Programm nicht schreiben. Bitte einen anderen Ordner wählen. Die Haushaltsdatei bleibt am alten Ort.",
        ordner.display()
    ))
}

/// Gleicher Ordner? Vergleicht die echten Pfade, wenn es sie gibt (Groß/klein, „..“, Verknüpfungen).
fn gleicher_ordner(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Zieht die Haushaltsdatei `alt` in den Ordner `ziel_ordner` um – sicher:
///
/// 1. Die Datei muss frei sein: Entweder hält der Aufrufer ihre Sperre (`eigene`, z. B. weil der
///    Haushalt offen ist), oder die Sperre wird hier für die Dauer des Umzugs erworben – ist die
///    Datei woanders geöffnet, kommt `Fehler::Gesperrt` und nichts passiert.
/// 2. Gleicher Ort, schon vorhandene Haushaltsdatei im Ziel oder ein Ziel ohne Schreibrecht
///    werden abgewiesen. Nichts wird überschrieben.
/// 3. Die Passphrase wird an der alten Datei geprüft; dabei räumt SQLite eine unterbrochene
///    Änderung auf. Bleiben danach Hilfsdateien liegen (`-journal`, `-wal`, `-shm`), ist die
///    Datei noch in Benutzung – dann wird nicht kopiert.
/// 4. Kopiert wird nur die Haushaltsdatei (die Sperrdatei nicht – das Ziel bekommt eine eigene),
///    erst unter anderem Namen, dann umbenannt.
/// 5. Die Kopie wird Byte für Byte verglichen, mit der Passphrase geöffnet und von SQLite auf
///    Unversehrtheit geprüft. Erst dann gilt der Umzug als gelungen. Misslingt etwas, wird die
///    Kopie entfernt; die alte Datei bleibt unberührt.
///
/// Die alte Datei bleibt liegen. Der Aufrufer muss eine eigene Verbindung zur alten Datei vorher
/// schließen (die Sperre darf er behalten).
pub fn umziehen(
    alt: &Path,
    ziel_ordner: &Path,
    passphrase: &str,
    eigene: Option<&Sperre>,
) -> Ergebnis<Umzug> {
    if !alt.exists() {
        return Err(Fehler::DateiFehlt(alt.display().to_string()));
    }
    // 1. Sperre
    let _geliehen = match eigene {
        Some(s) => {
            let gehoert_uns = Sperre::lesen(alt).is_some_and(|i| i.kennung == s.kennung());
            if !gehoert_uns {
                return Err(Fehler::SperreVerloren);
            }
            None
        }
        None => Some(Sperre::erwerben(alt)?),
    };

    // 2. Ziel prüfen
    let name = alt
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| DATEINAME.into());
    let ziel = ziel_ordner.join(&name);
    if let Some(ordner_alt) = alt.parent()
        && gleicher_ordner(ordner_alt, ziel_ordner)
    {
        return Err(Fehler::Ungueltig(
            "Die Haushaltsdatei liegt schon in diesem Ordner. Bitte einen anderen wählen.".into(),
        ));
    }
    if ziel.exists() || Sperre::pfad_fuer(&ziel).exists() {
        return Err(Fehler::Ungueltig(format!(
            "Im Ordner {} liegt schon eine Haushaltsdatei ({}). Sie wird nicht überschrieben. Bitte einen anderen Ordner wählen – oder die vorhandene mit „Andere Haushaltsdatei öffnen …“ öffnen.",
            ziel_ordner.display(),
            name.to_string_lossy()
        )));
    }
    match fs::create_dir_all(ziel_ordner) {
        Ok(()) if ziel_ordner.is_dir() => {}
        _ => return Err(nicht_beschreibbar(ziel_ordner)),
    }
    let sperre_neu = match Sperre::erwerben(&ziel) {
        Ok(s) => s,
        Err(Fehler::Datei(_)) => return Err(nicht_beschreibbar(ziel_ordner)),
        Err(e) => return Err(e),
    };

    // 3. Passphrase prüfen, unterbrochene Änderungen aufräumen
    drop(Haushalt::oeffnen(alt, passphrase, false)?);
    for endung in HILFSDATEIEN {
        let hilf = hilfsdatei(alt, endung);
        if hilf.exists() {
            return Err(Fehler::Ungueltig(format!(
                "Die Haushaltsdatei ist gerade noch in Benutzung ({} liegt daneben). Bitte das Programm neu starten und den Umzug noch einmal versuchen.",
                hilf.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            )));
        }
    }

    // 4. Kopieren
    let mut tmp_name = name.clone();
    tmp_name.push(".kopie");
    let tmp = ziel_ordner.join(tmp_name);
    let kopiert = fs::copy(alt, &tmp)
        // Unter Windows verlangt das Festschreiben (FlushFileBuffers) Schreibzugriff auf die Datei.
        .and_then(|_| fs::OpenOptions::new().write(true).open(&tmp)?.sync_all())
        .and_then(|_| fs::rename(&tmp, &ziel));
    if let Err(e) = kopiert {
        let _ = fs::remove_file(&tmp);
        let _ = fs::remove_file(&ziel);
        return Err(match e.kind() {
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                nicht_beschreibbar(ziel_ordner)
            }
            _ => Fehler::Ungueltig(format!(
                "Die Haushaltsdatei ließ sich nicht kopieren ({e}). Sie bleibt am alten Ort."
            )),
        });
    }

    // 5. Kopie prüfen
    if let Err(e) = kopie_pruefen(alt, &ziel, passphrase) {
        let _ = fs::remove_file(&ziel);
        for endung in HILFSDATEIEN {
            let _ = fs::remove_file(hilfsdatei(&ziel, endung));
        }
        return Err(Fehler::Ungueltig(format!(
            "Die Kopie am neuen Ort ließ sich nicht prüfen ({e}). Sie wurde wieder entfernt; die Haushaltsdatei bleibt am alten Ort."
        )));
    }
    Ok(Umzug {
        datei: ziel,
        sperre: sperre_neu,
    })
}

fn hilfsdatei(datei: &Path, endung: &str) -> PathBuf {
    let mut name = datei.as_os_str().to_os_string();
    name.push(endung);
    PathBuf::from(name)
}

/// Kopie Byte für Byte gleich, mit der Passphrase lesbar und laut SQLite unversehrt?
fn kopie_pruefen(alt: &Path, kopie: &Path, passphrase: &str) -> Ergebnis<()> {
    if !gleicher_inhalt(alt, kopie)? {
        return Err(Fehler::Ungueltig("Inhalt weicht ab".into()));
    }
    let h = Haushalt::oeffnen(kopie, passphrase, true)?;
    let pruefung: String = h.conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if pruefung != "ok" {
        return Err(Fehler::Ungueltig(format!("SQLite meldet: {pruefung}")));
    }
    h.name()?;
    Ok(())
}

fn gleicher_inhalt(a: &Path, b: &Path) -> Ergebnis<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut fa, mut fb) = (File::open(a)?, File::open(b)?);
    let (mut pa, mut pb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    loop {
        let na = voll_lesen(&mut fa, &mut pa)?;
        let nb = voll_lesen(&mut fb, &mut pb)?;
        if na != nb || pa[..na] != pb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

fn voll_lesen(f: &mut File, puffer: &mut [u8]) -> std::io::Result<usize> {
    let mut gelesen = 0;
    while gelesen < puffer.len() {
        match f.read(&mut puffer[gelesen..])? {
            0 => break,
            n => gelesen += n,
        }
    }
    Ok(gelesen)
}

/// Entfernt die alte Datei nach einem Umzug – nur nach ausdrücklicher Rückfrage aufrufen.
/// Abgewiesen, wenn die neue Datei fehlt, beide dieselbe sind oder die alte gerade woanders
/// geöffnet ist (dann hat dort jemand mit ihr weitergearbeitet).
pub fn alte_entfernen(alt: &Path, neu: &Path) -> Ergebnis<()> {
    if !neu.exists() {
        return Err(Fehler::Ungueltig(
            "Die neue Haushaltsdatei ist nicht zu finden. Die alte bleibt deshalb liegen.".into(),
        ));
    }
    if alt == neu || fs::canonicalize(alt).ok() == fs::canonicalize(neu).ok() {
        return Err(Fehler::Ungueltig(
            "Das ist die Datei, die gerade benutzt wird. Sie bleibt liegen.".into(),
        ));
    }
    if let Some(info) = Sperre::lesen(alt) {
        return Err(Fehler::Ungueltig(format!(
            "Die alte Datei ist gerade geöffnet ({} an {}). Sie bleibt liegen.",
            info.benutzer, info.pc
        )));
    }
    if alt.exists() {
        fs::remove_file(alt)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASS: &str = "erfundene-passphrase";

    // ── Ortsvorschlag ──

    #[test]
    fn onedrive_wird_an_pfadteilen_erkannt() {
        let ja = [
            r"C:\Users\tom\OneDrive - Beispiel GmbH\Dokumente",
            r"C:\Users\tom\OneDrive\Dokumente\Haushaltsbuch\haushalt.hhb",
            r"C:\Users\tom\OneDrive-Beispiel\Documents",
            "/home/tom/OneDrive (Schule)/Dokumente",
            r"D:\onedrive - firma\x",
        ];
        for p in ja {
            assert!(onedrive_ordner(Path::new(p)).is_some(), "{p}");
        }
        assert_eq!(
            onedrive_ordner(Path::new(
                r"C:\Users\tom\OneDrive - Beispiel GmbH\Dokumente"
            ))
            .as_deref(),
            Some("OneDrive - Beispiel GmbH")
        );
        let nein = [
            r"C:\Users\tom\Documents",
            r"C:\OneDriveTemp\x",
            r"C:\Users\tom\Dokumente\MeinOneDrive",
            "/home/tom/Dokumente",
        ];
        for p in nein {
            assert!(onedrive_ordner(Path::new(p)).is_none(), "{p}");
        }
    }

    #[test]
    fn vorschlag_dokumente_ohne_onedrive() {
        let v = vorschlagen(
            Some(Path::new("/home/tom/Dokumente")),
            Path::new("/home/tom"),
        );
        assert_eq!(
            v.datei,
            Path::new("/home/tom/Dokumente/Haushaltsbuch/haushalt.hhb")
        );
        assert_eq!(v.grund, None);
    }

    #[test]
    fn vorschlag_bei_dienstlichem_onedrive_lokal_mit_grund() {
        let v = vorschlagen(
            Some(Path::new("/home/tom/OneDrive - Beispiel GmbH/Dokumente")),
            Path::new("/home/tom"),
        );
        assert_eq!(v.datei, Path::new("/home/tom/Haushaltsbuch/haushalt.hhb"));
        let grund = v.grund.expect("Grund");
        assert!(grund.contains("„OneDrive - Beispiel GmbH“"), "{grund}");
        assert!(grund.contains("Firma oder Schule"), "{grund}");
        assert!(grund.contains("nur auf diesem PC"), "{grund}");
    }

    #[test]
    fn vorschlag_bei_privatem_onedrive_lokal() {
        let v = vorschlagen(
            Some(Path::new("/home/tom/OneDrive/Dokumente")),
            Path::new("/home/tom"),
        );
        assert_eq!(v.datei, Path::new("/home/tom/Haushaltsbuch/haushalt.hhb"));
        assert!(!v.grund.expect("Grund").contains("Firma"));
    }

    #[test]
    fn vorschlag_ohne_dokumente_im_benutzerordner() {
        let v = vorschlagen(None, Path::new("/home/tom"));
        assert_eq!(v.datei, Path::new("/home/tom/Haushaltsbuch/haushalt.hhb"));
        assert_eq!(v.grund, None);
    }

    #[test]
    fn ort_beim_start_reihenfolge() {
        let tmp = tempfile::tempdir().unwrap();
        let dok = tmp
            .path()
            .join("OneDrive - Beispiel GmbH")
            .join("Dokumente");
        let heim = tmp.path().join("heim");
        let env = PathBuf::from("/test/env.hhb");
        let gemerkt = PathBuf::from("/test/gemerkt.hhb");

        // Umgebungsvariable hat Vorrang vor allem.
        let o = bestimmen(Some(env.clone()), Some(gemerkt.clone()), Some(&dok), &heim);
        assert_eq!((o.datei, o.herkunft), (env, Herkunft::Umgebung));
        // Dann der gemerkte Ort.
        let o = bestimmen(None, Some(gemerkt.clone()), Some(&dok), &heim);
        assert_eq!((o.datei, o.herkunft), (gemerkt, Herkunft::Gewaehlt));
        // Ohne Datei am bisherigen Ort: Vorschlag (hier lokal, weil Dokumente in OneDrive liegt).
        let o = bestimmen(None, None, Some(&dok), &heim);
        assert_eq!(o.herkunft, Herkunft::Vorschlag);
        assert_eq!(o.datei, heim.join(ORDNERNAME).join(DATEINAME));
        assert!(o.grund.is_some());
        // Liegt schon eine Datei am bisherigen Ort, wird sie weiter benutzt – mit Hinweis.
        let bisher = dok.join(ORDNERNAME).join(DATEINAME);
        fs::create_dir_all(bisher.parent().unwrap()).unwrap();
        fs::write(&bisher, b"x").unwrap();
        let o = bestimmen(None, None, Some(&dok), &heim);
        assert_eq!((o.datei.clone(), o.herkunft), (bisher, Herkunft::Bisher));
        let h = hinweis(&o.datei, o.herkunft).expect("Hinweis OneDrive");
        assert!(h.contains("Speicherort ändern"), "{h}");
    }

    #[test]
    fn hinweis_wenn_gemerkter_ort_fehlt() {
        let tmp = tempfile::tempdir().unwrap();
        let weg = tmp.path().join("weg.hhb");
        assert!(
            hinweis(&weg, Herkunft::Gewaehlt)
                .unwrap()
                .contains("Laufwerk")
        );
        // Beim Vorschlag ist eine fehlende Datei normal.
        assert_eq!(hinweis(&weg, Herkunft::Vorschlag), None);
    }

    #[test]
    fn programm_einstellungen_lesen_und_schreiben() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("einstellungen");
        assert_eq!(programm_lesen(&ordner), ProgrammEinstellungen::default());
        let e = ProgrammEinstellungen {
            haushaltsdatei: Some(PathBuf::from("/daten/haushalt.hhb")),
        };
        programm_schreiben(&ordner, &e).unwrap();
        assert_eq!(programm_lesen(&ordner), e);
        // Kaputte Datei: Standard statt Absturz.
        fs::write(ordner.join(PROGRAMM_DATEI), "{kaputt").unwrap();
        assert_eq!(programm_lesen(&ordner), ProgrammEinstellungen::default());
    }

    // ── Umzug ──

    fn haushalt(ordner: &Path) -> PathBuf {
        let datei = ordner.join("alt").join(DATEINAME);
        drop(Haushalt::anlegen(&datei, PASS, "Tom und Lena").unwrap());
        datei
    }

    #[test]
    fn umzug_kopiert_prueft_und_laesst_alte_liegen() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        let ziel = tmp.path().join("neu").join("tiefer");
        let u = umziehen(&alt, &ziel, PASS, None).unwrap();
        assert_eq!(u.datei, ziel.join(DATEINAME));
        assert!(alt.exists(), "alte Datei bleibt liegen");
        assert!(
            !Sperre::pfad_fuer(&alt).exists(),
            "geliehene Sperre ist weg"
        );
        assert!(
            Sperre::pfad_fuer(&u.datei).exists(),
            "neue Datei ist gesperrt"
        );
        assert!(!ziel.join("haushalt.hhb.kopie").exists());
        let h = Haushalt::oeffnen(&u.datei, PASS, true).unwrap();
        assert_eq!(h.name().unwrap(), "Tom und Lena");
        drop(h);
        drop(u);
        assert!(!Sperre::pfad_fuer(&ziel.join(DATEINAME)).exists());
        // Alte Datei erst auf ausdrücklichen Wunsch entfernen.
        alte_entfernen(&alt, &ziel.join(DATEINAME)).unwrap();
        assert!(!alt.exists());
    }

    #[test]
    fn umzug_mit_eigener_sperre_des_offenen_haushalts() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        let meine = Sperre::erwerben(&alt).unwrap();
        let u = umziehen(&alt, &tmp.path().join("neu"), PASS, Some(&meine)).unwrap();
        assert!(
            Sperre::pfad_fuer(&alt).exists(),
            "eigene Sperre bleibt beim Aufrufer"
        );
        drop(meine);
        assert!(!Sperre::pfad_fuer(&alt).exists());
        assert!(u.datei.exists());
    }

    #[test]
    fn umzug_an_den_gleichen_ort_wird_abgewiesen() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        let ordner = alt.parent().unwrap().to_path_buf();
        let e = umziehen(&alt, &ordner, PASS, None).unwrap_err();
        assert!(e.to_string().contains("schon in diesem Ordner"), "{e}");
        // Auch über einen Umweg im Pfad.
        let umweg = ordner.join("..").join("alt");
        let e = umziehen(&alt, &umweg, PASS, None).unwrap_err();
        assert!(e.to_string().contains("schon in diesem Ordner"), "{e}");
        assert!(!Sperre::pfad_fuer(&alt).exists());
    }

    #[test]
    fn umzug_ueberschreibt_keine_vorhandene_datei() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        let ziel = tmp.path().join("neu");
        fs::create_dir_all(&ziel).unwrap();
        fs::write(ziel.join(DATEINAME), b"anderer Haushalt").unwrap();
        let e = umziehen(&alt, &ziel, PASS, None).unwrap_err();
        assert!(e.to_string().contains("nicht überschrieben"), "{e}");
        assert_eq!(fs::read(ziel.join(DATEINAME)).unwrap(), b"anderer Haushalt");
        assert!(!Sperre::pfad_fuer(&ziel.join(DATEINAME)).exists());
    }

    #[test]
    fn umzug_in_nicht_beschreibbares_ziel() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        // Eine Datei, wo ein Ordner sein müsste: Dort kann niemand schreiben (auch nicht als
        // Verwalter, anders als bei bloß fehlenden Rechten).
        let datei_statt_ordner = tmp.path().join("kein-ordner");
        fs::write(&datei_statt_ordner, b"x").unwrap();
        let e = umziehen(&alt, &datei_statt_ordner.join("unter"), PASS, None).unwrap_err();
        assert!(e.to_string().contains("nicht schreiben"), "{e}");
        assert!(alt.exists());
        assert!(!Sperre::pfad_fuer(&alt).exists());
    }

    #[test]
    fn umzug_einer_woanders_geoeffneten_datei_wird_abgewiesen() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        let fremd = Sperre::erwerben(&alt).unwrap();
        let ziel = tmp.path().join("neu");
        assert!(matches!(
            umziehen(&alt, &ziel, PASS, None),
            Err(Fehler::Gesperrt { .. })
        ));
        assert!(!ziel.join(DATEINAME).exists(), "nichts kopiert");
        // Eine fremde Sperre lässt sich auch nicht als eigene ausgeben.
        let andere = tmp.path().join("andere.hhb");
        drop(Haushalt::anlegen(&andere, PASS, "Andere").unwrap());
        let nicht_meine = Sperre::erwerben(&andere).unwrap();
        assert!(matches!(
            umziehen(&alt, &ziel, PASS, Some(&nicht_meine)),
            Err(Fehler::SperreVerloren)
        ));
        drop(fremd);
        // Und die alte Datei ist nicht zu entfernen, solange sie woanders offen ist.
        let u = umziehen(&alt, &ziel, PASS, None).unwrap();
        let wieder_offen = Sperre::erwerben(&alt).unwrap();
        assert!(alte_entfernen(&alt, &u.datei).is_err());
        assert!(alt.exists());
        drop(wieder_offen);
    }

    #[test]
    fn umzug_mit_falscher_passphrase_kopiert_nichts() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        let ziel = tmp.path().join("neu");
        assert!(matches!(
            umziehen(&alt, &ziel, "ganz-falsch", None),
            Err(Fehler::FalschePassphrase)
        ));
        assert!(!ziel.join(DATEINAME).exists());
        assert!(!Sperre::pfad_fuer(&ziel.join(DATEINAME)).exists());
    }

    #[test]
    fn umzug_wartet_nicht_auf_liegengebliebene_hilfsdatei() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = haushalt(tmp.path());
        // Eine WAL-Datei, die SQLite beim Öffnen nicht wegräumt (fremdes Programm hält sie offen).
        let wal = hilfsdatei(&alt, "-shm");
        fs::write(&wal, b"").unwrap();
        let ziel = tmp.path().join("neu");
        let e = umziehen(&alt, &ziel, PASS, None).unwrap_err();
        assert!(e.to_string().contains("in Benutzung"), "{e}");
        assert!(!ziel.join(DATEINAME).exists());
    }
}
