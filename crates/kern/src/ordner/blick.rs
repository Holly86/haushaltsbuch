//! Der Blick in den Ordner – die einzige Stelle dieses Moduls, die das Dateisystem anfasst.
//!
//! **Nur lesen.** Hier wird ausschließlich aufgelistet (`read_dir`), nach Größe und Änderungszeit
//! gefragt (`metadata`) und zum Lesen geöffnet (`File::open`). Es gibt keinen Aufruf, der im
//! Ordner etwas anlegt, ändert, verschiebt, umbenennt oder löscht – und das soll so bleiben.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Dateien mit diesen Endungen kommen in den Eingang (wie dort: Dokumente, Fotos, Exporte).
/// Alles andere bleibt unbeachtet liegen.
pub(super) const ENDUNGEN: &[&str] = &["pdf", "jpg", "jpeg", "png", "csv", "xlsx", "xml", "txt"];

/// So tief wird in Unterordner hineingesehen.
const TIEFE: usize = 8;
/// Nach so vielen Einträgen hört ein Blick auf (Schutz vor riesigen Ordnern).
const HOECHSTENS_EINTRAEGE: usize = 100_000;

/// Eine passende Datei, wie sie beim Blick in den Ordner aussah.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Gefunden {
    /// Pfad im Ordner, Teile getrennt mit „/“.
    pub pfad: String,
    pub voll: PathBuf,
    pub groesse: u64,
    /// Änderungszeit in Nanosekunden seit dem 01.01.1970 (UTC).
    pub geaendert_ns: i64,
}

/// Passt der Dateiname? Versteckte und Zwischendateien (Punkt oder Tilde am Anfang) nie.
pub(super) fn erlaubt(name: &str) -> bool {
    if name.starts_with('.') || name.starts_with('~') {
        return false;
    }
    name.rsplit_once('.')
        .is_some_and(|(_, endung)| ENDUNGEN.contains(&endung.to_lowercase().as_str()))
}

fn ns(zeit: SystemTime) -> i64 {
    match zeit.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_nanos())
            .map(|n| -n)
            .unwrap_or(i64::MIN),
    }
}

/// Größe und Änderungszeit einer Datei – `None`, wenn sie (gerade) nicht zu sehen ist.
pub(super) fn angaben(pfad: &Path) -> Option<(u64, i64)> {
    let m = fs::metadata(pfad).ok()?;
    if !m.is_file() {
        return None;
    }
    Some((m.len(), ns(m.modified().ok()?)))
}

/// Listet die passenden Dateien auf. `Err`, wenn der Ordner selbst nicht zu lesen ist (z. B.
/// Netzlaufwerk nicht verbunden). Einzelne unlesbare Einträge oder Unterordner werden übergangen.
/// Verknüpfungen (symbolische Links) wird nicht gefolgt.
pub(super) fn auflisten(ordner: &Path, unterordner: bool) -> Result<Vec<Gefunden>, ()> {
    let mut gefunden = Vec::new();
    let mut gezaehlt = 0usize;
    let mut offen: Vec<(PathBuf, String, usize)> = vec![(ordner.to_path_buf(), String::new(), 0)];
    let mut erster = true;
    while let Some((verzeichnis, vorsilbe, tiefe)) = offen.pop() {
        let eintraege = match fs::read_dir(&verzeichnis) {
            Ok(e) => e,
            Err(_) if erster => return Err(()),
            Err(_) => continue,
        };
        erster = false;
        for eintrag in eintraege.flatten() {
            gezaehlt += 1;
            if gezaehlt > HOECHSTENS_EINTRAEGE {
                return Ok(gefunden);
            }
            let Ok(typ) = eintrag.file_type() else {
                continue;
            };
            let name = eintrag.file_name().to_string_lossy().into_owned();
            let pfad = format!("{vorsilbe}{name}");
            if typ.is_dir() {
                if unterordner && tiefe < TIEFE && !name.starts_with('.') {
                    offen.push((eintrag.path(), format!("{pfad}/"), tiefe + 1));
                }
            } else if typ.is_file()
                && erlaubt(&name)
                && let Some((groesse, geaendert_ns)) = angaben(&eintrag.path())
            {
                gefunden.push(Gefunden {
                    pfad,
                    voll: eintrag.path(),
                    groesse,
                    geaendert_ns,
                });
            }
        }
    }
    Ok(gefunden)
}

/// Liest den Inhalt einer Datei, höchstens `groesse + 1` Bytes (wächst die Datei gerade, fällt das
/// an der Länge auf). `None`, wenn sie sich (gerade) nicht lesen lässt.
pub(super) fn lesen(pfad: &Path, groesse: u64) -> Option<Vec<u8>> {
    let datei = fs::File::open(pfad).ok()?;
    let mut inhalt = Vec::with_capacity(usize::try_from(groesse).ok()?.saturating_add(1));
    datei
        .take(groesse.saturating_add(1))
        .read_to_end(&mut inhalt)
        .ok()?;
    Some(inhalt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_passende_endungen_und_keine_zwischendateien() {
        for name in [
            "bon.pdf",
            "IMG_0001.JPG",
            "foto.jpeg",
            "scan.PNG",
            "umsaetze.csv",
            "export.xlsx",
            "rechnung.xml",
            "notiz.txt",
        ] {
            assert!(erlaubt(name), "{name}");
        }
        for name in [
            "video.mp4",
            "programm.exe",
            "ohne-endung",
            ".versteckt.pdf",
            "~$export.xlsx",
            "bon.pdf.part",
            "bon.pdf.crdownload",
            "desktop.ini",
        ] {
            assert!(!erlaubt(name), "{name}");
        }
    }
}
