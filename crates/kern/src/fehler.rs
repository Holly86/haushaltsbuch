//! Fehler mit Texten, die man ohne Fachwissen versteht.

use crate::sperre::SperrInfo;

#[derive(Debug, thiserror::Error)]
pub enum Fehler {
    #[error("Die Passphrase stimmt nicht.")]
    FalschePassphrase,
    #[error("Die Passphrase braucht mindestens {0} Zeichen.")]
    PassphraseZuKurz(usize),
    #[error("Hier liegt schon eine Haushaltsdatei: {0}")]
    DateiExistiertSchon(String),
    #[error("Die Haushaltsdatei wurde nicht gefunden: {0}")]
    DateiFehlt(String),
    #[error("Die Datei ist gerade geöffnet: {} an {} seit {}.", .info.benutzer, .info.pc, .info.seit_anzeige())]
    Gesperrt {
        info: Box<SperrInfo>,
        vermutlich_veraltet: bool,
    },
    #[error("Die Sperre gehört inzwischen jemand anderem. Bitte die Datei neu öffnen.")]
    SperreVerloren,
    #[error("Die Datei ist nur zum Ansehen geöffnet.")]
    NurLesen,
    #[error(
        "Diese Datei wurde mit einer neueren Programmversion gespeichert (Stand {0}). Bitte das Programm aktualisieren."
    )]
    ZuNeu(i64),
    #[error("Die Sicherung ist nicht in Ordnung: {0}")]
    Sicherung(String),
    #[error("{0}")]
    Ungueltig(String),
    #[error("Datei- oder Ordnerfehler: {0}")]
    Datei(#[from] std::io::Error),
    #[error("Datenbankfehler: {0}")]
    Datenbank(#[from] rusqlite::Error),
    #[error("Fehler im Sicherungsarchiv: {0}")]
    Archiv(#[from] zip::result::ZipError),
    #[error("Fehler beim Schreiben der Tabelle: {0}")]
    Csv(#[from] csv::Error),
    #[error("Fehler beim Lesen gespeicherter Angaben: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Ergebnis<T> = Result<T, Fehler>;
