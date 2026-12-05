//! S2 · Übergabe an WISO und Jahresstand: Paket je Jahr, Status je Posten, Fassungen mit Differenzen.
//! Siehe docs/PLAN-SCHRITT-3.md.
//!
//! Das Paket eines Jahres enthält je Person die private Erfassungsliste (aus der Steuermappe) und
//! je Betrieb die Summen nach Zeilen der Anlage EÜR mit Einzelposten, das Journal, das
//! Anlagenverzeichnis und den Belegindex. Nichts davon wird hier neu gerechnet: Die Zahlen kommen
//! aus `betrieb::journal::euer` und `betrieb::anlagen`.
//!
//! - **Status je Posten**: offen → in WISO vorhanden → abgeglichen. Der Status gilt für den Betrag,
//!   bei dem er gesetzt wurde; ändert sich der Posten, ist er wieder offen.
//! - **Jahresstand bestätigen**: Der Inhalt wird als Fassung mit Prüfsumme (SHA-256 über alle
//!   Posten) festgehalten. Derselbe Inhalt ergibt immer dieselbe Prüfsumme.
//! - **Nachträge**: Weicht der heutige Inhalt von der letzten Fassung ab, zeigt die Differenzliste,
//!   was neu ist, sich geändert hat oder entfallen ist; bestätigt wird als nächste Fassung.
//! - **Export**: ZIP mit CSV-Dateien (Semikolon, UTF-8 mit BOM, Beträge `1234,56`). Es gibt keinen
//!   direkten Import in WISO; nichts wird an das Finanzamt übermittelt.
//! - **Belege für die WISO-Steuer-Box** (Schritt 6, R4): Je Posten liegen die Belege, die der
//!   Haushalt als Datei hat, im Ordner [`STEUERBOX_ORDNER`] des ZIP (sprechende Namen ohne
//!   Sonderzeichen, jede Datei nur einmal). Fehlt ein Beleg oder liegt er nur auf Papier, steht das
//!   in der Liste. Dazu eine Anleitung (`Anleitung-WISO.html`), welche Angabe wohin gehört. Das
//!   Programm lädt nichts hoch und schickt keine E-Mail.

use crate::aufgaben::{self, Bezug, NeueAufgabe};
use crate::betrieb::{self, Betrieb, anlagen, journal};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use time::OffsetDateTime;

pub const AUFGABE_NACHTRAG: &str = "uebergabe.nachtrag";

/// Ordner im ZIP mit den Belegen zum Hochladen in die WISO-Steuer-Box. Ohne Umlaut und Leerzeichen,
/// damit ihn jedes Entpackprogramm unter Windows richtig anzeigt.
pub const STEUERBOX_ORDNER: &str = "Fuer-die-WISO-Steuer-Box";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Offen,
    InWiso,
    Abgeglichen,
}

impl Status {
    pub fn als_text(self) -> &'static str {
        match self {
            Status::Offen => "offen",
            Status::InWiso => "in_wiso",
            Status::Abgeglichen => "abgeglichen",
        }
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            Status::Offen => "offen",
            Status::InWiso => "in WISO vorhanden",
            Status::Abgeglichen => "abgeglichen",
        }
    }

    pub fn lesen(text: &str) -> Option<Status> {
        [Status::Offen, Status::InWiso, Status::Abgeglichen]
            .into_iter()
            .find(|s| s.als_text() == text)
    }
}

/// Eine Zeile, die zum Inhalt einer Fassung gehört (und in die Prüfsumme eingeht).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inhalt {
    pub schluessel: String,
    pub text: String,
    pub cent: i64,
}

/// Ein einzelner Betrag hinter einem Posten.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Einzel {
    pub datum: String,
    pub text: String,
    pub betrag: BetragAnzeige,
}

/// Ein Beleg zu einem Posten für die WISO-Steuer-Box: eine Datei im ZIP oder eine ehrliche Lücke.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BoxBeleg {
    /// Wozu er gehört: „24.11.2026 · Elektro Beispiel GmbH“.
    pub wozu: String,
    /// `datei` (liegt im ZIP), `papier` (nur auf Papier) oder `fehlt`.
    pub art: String,
    /// Dateiname im Ordner für die Steuer-Box; nur bei `datei`.
    pub datei: Option<String>,
    /// „Im ZIP: 01-…pdf“, „Liegt auf Papier vor – …“ oder „Fehlt – …“.
    pub text: String,
    #[serde(skip)]
    dokument_id: Option<i64>,
    #[serde(skip)]
    datum: Option<Tag>,
    /// Betrag des Einzelpostens, für die Liste im ZIP („fehlt“, wenn er fehlt).
    #[serde(skip)]
    betrag: Option<BetragAnzeige>,
    /// Kurzer Text für den Dateinamen (ohne Datum).
    #[serde(skip)]
    name: String,
}

const TEXT_FEHLT: &str = "Fehlt – im Haushaltsbuch liegt kein Beleg dazu.";
const TEXT_PAPIER: &str = "Liegt auf Papier vor – zum Hochladen einscannen oder fotografieren und selbst in die Steuer-Box legen.";

impl BoxBeleg {
    fn datei(wozu: String, dokument_id: i64, datum: Option<Tag>, name: String) -> BoxBeleg {
        BoxBeleg {
            wozu,
            art: "datei".into(),
            datei: None,
            text: String::new(),
            dokument_id: Some(dokument_id),
            datum,
            betrag: None,
            name,
        }
    }

    fn ohne(wozu: String, papier: bool) -> BoxBeleg {
        BoxBeleg {
            wozu,
            art: if papier { "papier" } else { "fehlt" }.into(),
            datei: None,
            text: if papier { TEXT_PAPIER } else { TEXT_FEHLT }.into(),
            dokument_id: None,
            datum: None,
            betrag: None,
            name: String::new(),
        }
    }

    fn mit_betrag(mut self, betrag: BetragAnzeige) -> BoxBeleg {
        self.betrag = Some(betrag);
        self
    }
}

/// „1 Beleg“, „2 Belege · 1 fehlt“, „auf Papier“, „Beleg fehlt“ – kurz für die Zeile eines Postens.
fn belege_kurz(belege: &[BoxBeleg]) -> String {
    let zahl = |art: &str| belege.iter().filter(|b| b.art == art).count();
    let (dateien, papier, fehlt) = (zahl("datei"), zahl("papier"), zahl("fehlt"));
    if belege.is_empty() {
        return String::new();
    }
    if dateien == 0 && papier == 0 {
        return if fehlt == 1 {
            "Beleg fehlt".into()
        } else {
            format!("{fehlt} Belege fehlen")
        };
    }
    if dateien == 0 && fehlt == 0 {
        return "auf Papier".into();
    }
    let mut teile = Vec::new();
    if dateien > 0 {
        teile.push(if dateien == 1 {
            "1 Beleg".to_string()
        } else {
            format!("{dateien} Belege")
        });
    }
    if papier > 0 {
        teile.push(format!("{papier} auf Papier"));
    }
    if fehlt > 0 {
        teile.push(if fehlt == 1 {
            "1 fehlt".to_string()
        } else {
            format!("{fehlt} fehlen")
        });
    }
    teile.join(" · ")
}

/// Ein Posten des Pakets: eine Zeile der Anlage EÜR eines Betriebs oder eine private Position.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Posten {
    pub schluessel: String,
    pub text: String,
    /// Wohin der Posten in WISO gehört, im Klartext.
    pub unter: String,
    pub betrag: BetragAnzeige,
    /// Kennzahl-Name, wenn dieselbe Zahl auch woanders steht (EÜR-Zeile im Reiter Betriebe).
    pub kennzahl: Option<String>,
    pub status: Status,
    pub status_text: String,
    pub einzel: Vec<Einzel>,
    /// Belege für die WISO-Steuer-Box, je Einzelposten (eine Datei nur einmal je Posten).
    pub belege: Vec<BoxBeleg>,
    /// „1 Beleg · 1 fehlt“ – leer ohne Einzelposten.
    pub belege_text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JournalDruck {
    pub datum: String,
    pub text: String,
    pub art: String,
    pub zeile: String,
    pub zahlweg: String,
    pub beleg: String,
    pub betrag: BetragAnzeige,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AnlageDruck {
    pub name: String,
    pub angeschafft: String,
    pub kosten: BetragAnzeige,
    pub nutzung: String,
    pub afa: BetragAnzeige,
    pub buchwert: BetragAnzeige,
    pub abgang: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BelegDruck {
    pub nr: usize,
    pub dateiname: String,
    pub wozu: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Summe {
    pub text: String,
    pub betrag: BetragAnzeige,
    pub kennzahl: Option<String>,
}

/// Ein Abschnitt des Pakets: eine Person (privat) oder ein Betrieb.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Abschnitt {
    pub titel: String,
    pub unter: String,
    /// Kurzname für Dateinamen im Export.
    pub kurz: String,
    pub betrieb: bool,
    /// z. B. „folgt mit der Steuermappe“ oder „vorläufig: …“.
    pub hinweis: Option<String>,
    /// Kurzform für die zugeklappte Zeile, z. B. „2 Punkte offen“ (die Sätze stehen aufgeklappt).
    pub hinweis_kurz: Option<String>,
    pub posten: Vec<Posten>,
    pub summen: Vec<Summe>,
    pub journal: Vec<JournalDruck>,
    pub anlagen: Vec<AnlageDruck>,
    pub belege: Vec<BelegDruck>,
    /// Schritt 8 · J: Betrieb dieses Abschnitts (None = privat). Nur im Kern, nicht in der Ansicht.
    #[serde(skip)]
    pub betrieb_id: Option<i64>,
}

/// Das ganze Paket eines Jahres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paket {
    pub jahr: i32,
    pub abschnitte: Vec<Abschnitt>,
    pub inhalt: Vec<Inhalt>,
    /// Dateien für die WISO-Steuer-Box: (Dokument, Dateiname im Ordner), jede nur einmal.
    pub steuerbox: Vec<(i64, String)>,
}

/// Dateiendung für die Steuer-Box: aus dem Namen im Eingang, sonst aus der Art der Datei.
fn endung(dateiname: &str, medientyp: &str) -> String {
    dateiname
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| {
            match medientyp {
                "application/pdf" => "pdf",
                "image/jpeg" => "jpg",
                "image/png" => "png",
                "application/xml" | "text/xml" => "xml",
                "text/plain" => "txt",
                _ => "bin",
            }
            .to_string()
        })
}

/// Sprechender Dateiname ohne Sonderzeichen: „01-privat-tom-2026-11-24-handwerker-elektro.pdf“.
fn boxname(nr: usize, teil: &str, datum: Option<Tag>, text: &str, endung: &str) -> String {
    let mut kurz = kurzname(text);
    if kurz.len() > 40 {
        kurz.truncate(40);
        if let Some(stelle) = kurz.rfind('-') {
            kurz.truncate(stelle);
        }
    }
    let mut teile = vec![format!("{nr:02}"), teil.to_string()];
    if let Some(tag) = datum {
        teile.push(datum::iso(tag));
    }
    if !kurz.is_empty() {
        teile.push(kurz);
    }
    format!("{}.{endung}", teile.join("-"))
}

/// Vergibt die Dateinamen im Ordner für die Steuer-Box (laufende Nummer, Teil, Datum, Text) und
/// die Kurztexte je Posten. Dieselbe Datei bekommt überall denselben Namen und liegt nur einmal im
/// ZIP. Ein Dokument, das es nicht mehr gibt, zählt als fehlend.
fn dateinamen_vergeben(h: &Haushalt, abschnitte: &mut [Abschnitt]) -> Ergebnis<Vec<(i64, String)>> {
    let mut vergeben: Vec<(i64, String)> = Vec::new();
    for a in abschnitte.iter_mut() {
        for p in a.posten.iter_mut() {
            for b in p.belege.iter_mut() {
                let Some(id) = b.dokument_id else {
                    continue;
                };
                let name = match vergeben.iter().find(|(d, _)| *d == id) {
                    Some((_, n)) => Some(n.clone()),
                    None => {
                        let da: Option<(String, String)> = h
                            .conn
                            .query_row(
                                "SELECT dateiname, medientyp FROM dokument WHERE id = ?1",
                                params![id],
                                |r| Ok((r.get(0)?, r.get(1)?)),
                            )
                            .optional()?;
                        da.map(|(dateiname, medientyp)| {
                            let n = boxname(
                                vergeben.len() + 1,
                                &a.kurz,
                                b.datum,
                                &b.name,
                                &endung(&dateiname, &medientyp),
                            );
                            vergeben.push((id, n.clone()));
                            n
                        })
                    }
                };
                match name {
                    Some(n) => {
                        b.text = format!("Im ZIP: {n}");
                        b.datei = Some(n);
                    }
                    None => {
                        let betrag = b.betrag.take();
                        *b = BoxBeleg::ohne(b.wozu.clone(), false);
                        b.betrag = betrag;
                    }
                }
            }
            p.belege_text = belege_kurz(&p.belege);
        }
    }
    Ok(vergeben)
}

/// „2 Belege als Datei · 1 auf Papier · 3 fehlen“ für das ganze Jahr; leer ohne Einzelposten.
fn steuerbox_text(abschnitte: &[Abschnitt], dateien: usize) -> String {
    let mut ohne: Vec<(&str, &str)> = Vec::new();
    let mut irgendwas = false;
    for b in abschnitte
        .iter()
        .flat_map(|a| a.posten.iter())
        .flat_map(|p| p.belege.iter())
    {
        irgendwas = true;
        if b.art != "datei" && !ohne.contains(&(b.art.as_str(), b.wozu.as_str())) {
            ohne.push((b.art.as_str(), b.wozu.as_str()));
        }
    }
    if !irgendwas {
        return String::new();
    }
    let papier = ohne.iter().filter(|(a, _)| *a == "papier").count();
    let fehlt = ohne.iter().filter(|(a, _)| *a == "fehlt").count();
    let mut teile = vec![match dateien {
        0 => "Keine Belege als Datei".to_string(),
        1 => "1 Beleg als Datei".to_string(),
        n => format!("{n} Belege als Datei"),
    }];
    if papier > 0 {
        teile.push(format!("{papier} auf Papier"));
    }
    match fehlt {
        0 => {}
        1 => teile.push("1 fehlt".into()),
        n => teile.push(format!("{n} fehlen")),
    }
    teile.join(" · ")
}

fn status_laden(h: &Haushalt, jahr: i32) -> Ergebnis<Vec<(String, Status, i64)>> {
    let mut stmt = h
        .conn
        .prepare("SELECT schluessel, status, betrag_cent FROM uebergabe_status WHERE jahr = ?1")?;
    let liste = stmt
        .query_map(params![jahr], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .filter_map(|z| z.ok())
        .filter_map(|(k, s, c)| Some((k, Status::lesen(&s)?, c)))
        .collect();
    Ok(liste)
}

fn status_fuer(
    gespeichert: &[(String, Status, i64)],
    schluessel: &str,
    cent: i64,
) -> (Status, String) {
    match gespeichert.iter().find(|(k, _, _)| k == schluessel) {
        Some((_, s, c)) if *c == cent => (*s, s.anzeige().to_string()),
        Some((_, s, c)) => (
            Status::Offen,
            format!(
                "offen – geändert, war „{}“ mit {}",
                s.anzeige(),
                Cent::new(*c).anzeigen()
            ),
        ),
        None => (Status::Offen, Status::Offen.anzeige().to_string()),
    }
}

fn kurzname(text: &str) -> String {
    let mut aus = String::new();
    for c in crate::suche::normalisieren(text).chars() {
        if c.is_ascii_alphanumeric() {
            aus.push(c);
        } else if !aus.ends_with('-') && !aus.is_empty() {
            aus.push('-');
        }
    }
    aus.trim_matches('-').to_string()
}

fn dateiname(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row(
            "SELECT dateiname FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// Belege einer Journalzeile: ihr eigenes Dokument und die Belege ihrer Buchung.
fn belege_zum_posten(h: &Haushalt, p: &journal::Posten) -> Ergebnis<Vec<i64>> {
    let mut ids: Vec<i64> = p.dokument_id.into_iter().collect();
    if let Some(umsatz) = p.umsatz_id {
        let mut stmt = h.conn.prepare(
            "SELECT dokument_id FROM umsatz_beleg WHERE umsatz_id = ?1 AND dokument_id IS NOT NULL ORDER BY dokument_id",
        )?;
        for id in stmt.query_map(params![umsatz], |r| r.get::<_, i64>(0))? {
            let id = id?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    Ok(ids)
}

/// Private Erfassungsliste einer Person (aus der Steuermappe): je Formularposition ein Posten
/// (Schlüssel „privat:<person>:<position>“, Betrag = Summe, Einzelposten darunter), dazu die
/// offenen Fragen.
fn privat(
    h: &Haushalt,
    person_id: i64,
    jahr: i32,
    gespeichert: &[(String, Status, i64)],
) -> Ergebnis<(Vec<Posten>, Vec<Inhalt>, Vec<String>)> {
    let liste = crate::steuermappe::erfassungsliste(h, person_id, jahr)?;
    let mut posten = Vec::new();
    let mut inhalt = Vec::new();
    for p in &liste.positionen {
        let key = format!("privat:{person_id}:{}", p.art);
        let (status, status_text) = status_fuer(gespeichert, &key, p.summe_cent);
        inhalt.push(Inhalt {
            schluessel: key.clone(),
            text: format!("{} · {}", liste.person, p.position),
            cent: p.summe_cent,
        });
        let mut belege = Vec::new();
        for e in &p.einzelposten {
            let wozu = format!("{} · {}", e.datum_anzeige, e.text);
            let tag = e.datum.as_deref().and_then(datum::lesen);
            let betrag = e
                .betrag
                .clone()
                .unwrap_or_else(crate::steuermappe::summen::betrag_fehlt);
            if e.beleg_ids.is_empty() {
                belege
                    .push(BoxBeleg::ohne(wozu.clone(), e.beleg_papier).mit_betrag(betrag.clone()));
            }
            for id in &e.beleg_ids {
                belege.push(
                    BoxBeleg::datei(wozu.clone(), *id, tag, format!("{} {}", p.art, e.text))
                        .mit_betrag(betrag.clone()),
                );
            }
        }
        posten.push(Posten {
            schluessel: key,
            belege_text: String::new(),
            belege,
            text: if p.vorlaeufig {
                format!("{} (vorläufig)", p.position)
            } else {
                p.position.clone()
            },
            unter: p.formular.clone(),
            // T4: der fertige Text der Steuermappe – „fehlt“, wenn kein Fall der Position zählt.
            betrag: p.summe.clone(),
            kennzahl: Some(crate::steuermappe::summen::schluessel(
                person_id, jahr, &p.art,
            )),
            status,
            status_text,
            einzel: p
                .einzelposten
                .iter()
                .map(|e| Einzel {
                    datum: e.datum_anzeige.clone(),
                    text: e.text.clone(),
                    betrag: match &e.betrag {
                        Some(b) => b.clone(),
                        None => crate::steuermappe::summen::betrag_fehlt(),
                    },
                })
                .collect(),
        });
    }
    let mut offen = liste.offene_fragen.clone();
    offen.extend(liste.hinweise.iter().cloned());
    Ok((posten, inhalt, offen))
}

fn betrieb_abschnitt(
    h: &Haushalt,
    b: &Betrieb,
    jahr: i32,
    heute: Tag,
    gespeichert: &[(String, Status, i64)],
    inhalt: &mut Vec<Inhalt>,
) -> Ergebnis<Abschnitt> {
    let e = journal::euer(h, b, jahr)?;
    let alle_posten = journal::posten(h, b.id, jahr)?;
    let alle_anlagen = anlagen::alle(h, b.id)?;
    let mut posten = Vec::new();
    for z in &e.zeilen {
        let mut belege: Vec<BoxBeleg> = Vec::new();
        for x in &z.beitraege {
            let wozu = format!("{} · {}", datum::anzeigen(x.datum), x.text);
            let ids = if let Some(id) = x.posten_id {
                match alle_posten.iter().find(|p| p.id == id) {
                    Some(p) => belege_zum_posten(h, p)?,
                    None => Vec::new(),
                }
            } else if let Some(id) = x.anlage_id {
                alle_anlagen
                    .iter()
                    .find(|a| a.id == id)
                    .and_then(|a| a.dokument_id)
                    .into_iter()
                    .collect()
            } else {
                Vec::new()
            };
            if ids.is_empty() {
                belege.push(BoxBeleg::ohne(wozu.clone(), false).mit_betrag(x.betrag.into()));
            }
            for id in ids {
                if !belege.iter().any(|b| b.dokument_id == Some(id)) {
                    belege.push(
                        BoxBeleg::datei(wozu.clone(), id, Some(x.datum), x.text.clone())
                            .mit_betrag(x.betrag.into()),
                    );
                }
            }
        }
        let key = format!("betrieb:{}:zeile:{}", b.id, z.zeile.kennung);
        let (status, status_text) = status_fuer(gespeichert, &key, z.summe.als_cent());
        inhalt.push(Inhalt {
            schluessel: key.clone(),
            text: format!("{} · {}", b.name, z.zeile.text),
            cent: z.summe.als_cent(),
        });
        posten.push(Posten {
            schluessel: key,
            belege_text: String::new(),
            belege,
            text: z.zeile.text.into(),
            unter: if z.zeile.einnahme {
                "Anlage EÜR · Betriebseinnahmen".into()
            } else {
                "Anlage EÜR · Betriebsausgaben".into()
            },
            betrag: z.summe.into(),
            kennzahl: Some(betrieb::schluessel::zeile(b.id, jahr, z.zeile.kennung)),
            status,
            status_text,
            einzel: z
                .beitraege
                .iter()
                .map(|x| Einzel {
                    datum: datum::anzeigen(x.datum),
                    text: x.text.clone(),
                    betrag: x.betrag.into(),
                })
                .collect(),
        });
    }
    let mut journal_druck = Vec::new();
    let mut belege: Vec<BelegDruck> = Vec::new();
    let beleg_nr = |h: &Haushalt,
                    id: i64,
                    wozu: &str,
                    belege: &mut Vec<BelegDruck>|
     -> Ergebnis<Option<usize>> {
        let Some(name) = dateiname(h, id)? else {
            return Ok(None);
        };
        if let Some(b) = belege.iter_mut().find(|b| b.dateiname == name) {
            if !b.wozu.contains(wozu) {
                b.wozu = format!("{}; {wozu}", b.wozu);
            }
            return Ok(Some(b.nr));
        }
        let nr = belege.len() + 1;
        belege.push(BelegDruck {
            nr,
            dateiname: name,
            wozu: wozu.into(),
        });
        Ok(Some(nr))
    };
    for p in &alle_posten {
        let mut nummern = Vec::new();
        for id in belege_zum_posten(h, p)? {
            let wozu = format!("{} {}", datum::anzeigen(p.zahlungsdatum), p.titel());
            if let Some(nr) = beleg_nr(h, id, &wozu, &mut belege)? {
                nummern.push(format!("Nr. {nr}"));
            }
        }
        inhalt.push(Inhalt {
            schluessel: format!("betrieb:{}:posten:{}", b.id, p.id),
            text: format!(
                "{} · {} · {} · {}",
                b.name,
                datum::anzeigen(p.zahlungsdatum),
                p.titel(),
                p.art.kurz()
            ),
            cent: p.fluss().als_cent(),
        });
        journal_druck.push(JournalDruck {
            datum: datum::anzeigen(p.zahlungsdatum),
            text: if p.partner.is_empty() || p.partner == p.titel() {
                p.titel()
            } else {
                format!("{} · {}", p.titel(), p.partner)
            },
            art: p.art.kurz().into(),
            zeile: journal::zeile(&p.zeile)
                .map(|z| z.text)
                .unwrap_or("")
                .into(),
            zahlweg: match p.zahlweise.as_str() {
                "bar" => "bar".into(),
                "privat" => format!("privat ({})", p.konto.clone().unwrap_or_default()),
                _ => p.konto.clone().unwrap_or_else(|| "Bank".into()),
            },
            beleg: if nummern.is_empty() {
                "kein Beleg".into()
            } else {
                nummern.join(", ")
            },
            betrag: p.fluss().into(),
        });
    }
    let mut anlagen_druck = Vec::new();
    for a in alle_anlagen.iter().filter(|a| a.gehoert_ins_jahr(b, jahr)) {
        let abzug = a.abzug_im_jahr(b, jahr);
        if let Some(id) = a.dokument_id {
            beleg_nr(h, id, &format!("Anlage {}", a.name), &mut belege)?;
        }
        inhalt.push(Inhalt {
            schluessel: format!("betrieb:{}:anlage:{}", b.id, a.id),
            text: format!("{} · Anlage {}", b.name, a.name),
            cent: (abzug.afa + abzug.restbuchwert).als_cent(),
        });
        anlagen_druck.push(AnlageDruck {
            name: a.name.clone(),
            angeschafft: datum::anzeigen(a.angeschafft),
            kosten: a.kosten.into(),
            nutzung: if a.sofort {
                "sofort abgezogen".into()
            } else {
                format!("{} Jahre", a.nutzungsjahre)
            },
            afa: (abzug.afa + abzug.restbuchwert).into(),
            buchwert: a.buchwert_ende(b, jahr).into(),
            abgang: a.abgang.map(datum::anzeigen).unwrap_or_default(),
        });
    }
    let offene = journal::offene_buchungen(h, b, jahr)?.len();
    let (_, wj_ende) = b.wj_grenzen(jahr);
    let mut gruende = Vec::new();
    if wj_ende >= heute {
        gruende.push("das Jahr läuft noch".to_string());
    }
    if offene > 0 {
        gruende.push(format!("{offene} Buchungen nicht zugeordnet"));
    }
    if e.pruefaelle > 0 {
        gruende.push(format!(
            "{} Zahlungen am Jahreswechsel zu prüfen",
            e.pruefaelle
        ));
    }
    Ok(Abschnitt {
        titel: format!("Betrieb {}", b.name),
        unter: [b.person.clone(), b.taetigkeit.clone(), b.wj_text(jahr)]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        kurz: format!("betrieb-{}", kurzname(&b.name)),
        betrieb: true,
        hinweis: (!gruende.is_empty()).then(|| format!("Vorläufig: {}.", gruende.join(", "))),
        hinweis_kurz: (!gruende.is_empty()).then(|| "vorläufig".to_string()),
        posten,
        summen: vec![
            Summe {
                text: "Summe Betriebseinnahmen".into(),
                betrag: e.einnahmen.into(),
                kennzahl: Some(betrieb::schluessel::einnahmen(b.id, jahr)),
            },
            Summe {
                text: "Summe Betriebsausgaben".into(),
                betrag: e.ausgaben.into(),
                kennzahl: Some(betrieb::schluessel::ausgaben(b.id, jahr)),
            },
            Summe {
                text: if e.gewinn.ist_negativ() {
                    "Verlust".into()
                } else {
                    "Gewinn".into()
                },
                betrag: e.gewinn.into(),
                kennzahl: Some(betrieb::schluessel::gewinn(b.id, jahr)),
            },
        ],
        journal: journal_druck,
        anlagen: anlagen_druck,
        belege,
        betrieb_id: Some(b.id),
    })
}

/// Stellt das Paket eines Jahres zusammen. Bei Betrieben mit abweichendem Wirtschaftsjahr gehört
/// das Wirtschaftsjahr dazu, das in diesem Kalenderjahr endet.
pub fn paket(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<Paket> {
    let gespeichert = status_laden(h, jahr)?;
    let mut abschnitte = Vec::new();
    let mut inhalt = Vec::new();
    let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
    let personen: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (person_id, name) in personen {
        let (posten, zeilen, offen) = privat(h, person_id, jahr, &gespeichert)?;
        let leer = posten.is_empty();
        inhalt.extend(zeilen);
        abschnitte.push(Abschnitt {
            titel: format!("Privat · {name}"),
            unter: format!("Einkommensteuererklärung {jahr}"),
            kurz: format!("privat-{}", kurzname(&name)),
            betrieb: false,
            hinweis: if leer {
                Some("Für dieses Jahr steht nichts in der Steuermappe.".to_string())
            } else if offen.is_empty() {
                None
            } else {
                Some(format!("Offen in der Steuermappe: {}", offen.join(" ")))
            },
            hinweis_kurz: if leer {
                Some("nichts in der Steuermappe".to_string())
            } else {
                match offen.len() {
                    0 => None,
                    1 => Some("1 Punkt offen".to_string()),
                    n => Some(format!("{n} Punkte offen")),
                }
            },
            posten,
            summen: Vec::new(),
            journal: Vec::new(),
            anlagen: Vec::new(),
            belege: Vec::new(),
            betrieb_id: None,
        });
    }
    for b in betrieb::alle(h)? {
        let abschnitt = betrieb_abschnitt(h, &b, jahr, heute, &gespeichert, &mut inhalt)?;
        // Stillgelegte Betriebe nur, wenn in diesem Jahr noch etwas zählt.
        if b.aktiv || !abschnitt.posten.is_empty() || !abschnitt.journal.is_empty() {
            abschnitte.push(abschnitt);
        }
    }
    inhalt.sort_by(|a, b| a.schluessel.cmp(&b.schluessel));
    let steuerbox = dateinamen_vergeben(h, &mut abschnitte)?;
    Ok(Paket {
        jahr,
        abschnitte,
        inhalt,
        steuerbox,
    })
}

/// Prüfsumme über den Inhalt: SHA-256 über Jahr und alle Zeilen in fester Reihenfolge.
/// Derselbe Inhalt ergibt immer dieselbe Prüfsumme.
pub fn pruefsumme(jahr: i32, inhalt: &[Inhalt]) -> String {
    let mut sortiert: Vec<&Inhalt> = inhalt.iter().collect();
    sortiert.sort_by(|a, b| a.schluessel.cmp(&b.schluessel));
    let mut h = Sha256::new();
    h.update(format!("jahr\t{jahr}\n").as_bytes());
    for z in sortiert {
        h.update(format!("{}\t{}\t{}\n", z.schluessel, z.text, z.cent).as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Kurzform der Prüfsumme zum Vergleichen mit dem Auge: die ersten 12 Zeichen in Vierergruppen.
pub fn pruefsumme_kurz(summe: &str) -> String {
    summe
        .chars()
        .take(12)
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fassung {
    pub id: i64,
    pub jahr: i32,
    pub nummer: i64,
    pub bestaetigt: String,
    pub pruefsumme: String,
    pub inhalt: Vec<Inhalt>,
}

pub fn fassungen(h: &Haushalt, jahr: i32) -> Ergebnis<Vec<Fassung>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, jahr, nummer, bestaetigt, pruefsumme, inhalt FROM uebergabe_fassung WHERE jahr = ?1 ORDER BY nummer",
    )?;
    let roh: Vec<(i64, i32, i64, String, String, String)> = stmt
        .query_map(params![jahr], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    roh.into_iter()
        .map(|(id, jahr, nummer, bestaetigt, pruefsumme, inhalt)| {
            Ok(Fassung {
                id,
                jahr,
                nummer,
                bestaetigt,
                pruefsumme,
                inhalt: serde_json::from_str(&inhalt)?,
            })
        })
        .collect()
}

/// Ein Unterschied zwischen zwei Ständen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Differenz {
    /// `neu`, `geaendert` oder `entfallen`.
    pub art: String,
    pub art_text: String,
    pub text: String,
    pub vorher: Option<BetragAnzeige>,
    pub jetzt: Option<BetragAnzeige>,
}

/// Was sich von `alt` nach `neu` geändert hat, nach Schlüssel sortiert.
pub fn differenzen(alt: &[Inhalt], neu: &[Inhalt]) -> Vec<Differenz> {
    let mut liste = Vec::new();
    for n in neu {
        match alt.iter().find(|a| a.schluessel == n.schluessel) {
            None => liste.push((
                n.schluessel.clone(),
                Differenz {
                    art: "neu".into(),
                    art_text: "neu".into(),
                    text: n.text.clone(),
                    vorher: None,
                    jetzt: Some(Cent::new(n.cent).into()),
                },
            )),
            Some(a) if a.cent != n.cent || a.text != n.text => liste.push((
                n.schluessel.clone(),
                Differenz {
                    art: "geaendert".into(),
                    art_text: "geändert".into(),
                    text: n.text.clone(),
                    vorher: Some(Cent::new(a.cent).into()),
                    jetzt: Some(Cent::new(n.cent).into()),
                },
            )),
            Some(_) => {}
        }
    }
    for a in alt {
        if !neu.iter().any(|n| n.schluessel == a.schluessel) {
            liste.push((
                a.schluessel.clone(),
                Differenz {
                    art: "entfallen".into(),
                    art_text: "entfallen".into(),
                    text: a.text.clone(),
                    vorher: Some(Cent::new(a.cent).into()),
                    jetzt: None,
                },
            ));
        }
    }
    liste.sort_by(|a, b| a.0.cmp(&b.0));
    liste.into_iter().map(|(_, d)| d).collect()
}

/// Bestätigt den heutigen Stand des Jahres als Fassung. Hat sich seit der letzten Fassung nichts
/// geändert, entsteht keine neue. Antwort: die Nummer der gültigen Fassung.
pub fn bestaetigen(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<i64> {
    h.schreibbar()?;
    let p = paket(h, jahr, heute)?;
    if p.inhalt.is_empty() {
        return Err(Fehler::Ungueltig(format!(
            "Für {jahr} gibt es noch nichts zu bestätigen."
        )));
    }
    let summe = pruefsumme(jahr, &p.inhalt);
    let bisher = fassungen(h, jahr)?;
    if let Some(letzte) = bisher.last()
        && letzte.pruefsumme == summe
    {
        return Ok(letzte.nummer);
    }
    let nummer = bisher.last().map(|f| f.nummer + 1).unwrap_or(1);
    h.conn.execute(
        "INSERT INTO uebergabe_fassung(jahr, nummer, bestaetigt, pruefsumme, inhalt) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            jahr,
            nummer,
            datum::iso(heute),
            summe,
            serde_json::to_string(&p.inhalt)?
        ],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "uebergabe",
        &format!("Jahresstand {jahr} bestätigt: Fassung {nummer}"),
    )?;
    aufgaben_aktualisieren(h, heute)?;
    Ok(nummer)
}

/// Setzt den Status eines Postens. Er gilt für den Betrag, den der Posten jetzt hat.
pub fn status_setzen(
    h: &Haushalt,
    jahr: i32,
    schluessel: &str,
    status: Status,
    heute: Tag,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let p = paket(h, jahr, heute)?;
    let Some(posten) = p
        .abschnitte
        .iter()
        .flat_map(|a| a.posten.iter())
        .find(|x| x.schluessel == schluessel)
    else {
        return Err(Fehler::Ungueltig(
            "Diesen Posten gibt es in diesem Jahr nicht mehr.".into(),
        ));
    };
    if status == Status::Offen {
        h.conn.execute(
            "DELETE FROM uebergabe_status WHERE jahr = ?1 AND schluessel = ?2",
            params![jahr, schluessel],
        )?;
    } else {
        h.conn.execute(
            "INSERT INTO uebergabe_status(jahr, schluessel, status, betrag_cent, gesetzt) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(jahr, schluessel) DO UPDATE SET status = excluded.status,
                 betrag_cent = excluded.betrag_cent, gesetzt = excluded.gesetzt",
            params![
                jahr,
                schluessel,
                status.als_text(),
                posten.betrag.cent,
                zeit_schreiben(OffsetDateTime::now_utc())
            ],
        )?;
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FassungZeile {
    pub nummer: i64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JahrWahl {
    pub jahr: i32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StatusWahl {
    pub wert: String,
    pub text: String,
}

/// Fertige Ansicht für den Reiter „Übergabe an WISO“ – zugleich die Druckfassung.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UebergabeAnsicht {
    pub nur_lesen: bool,
    pub haushalt: String,
    pub jahr: i32,
    pub jahre: Vec<JahrWahl>,
    /// „Stand 30.11.2026“
    pub stand: String,
    /// z. B. „Fassung 1 vom 30.11.2026 · seitdem 2 Änderungen“
    pub fassung_text: String,
    /// `gut` (bestätigt, unverändert), `achtung` (Nachtrag offen) oder `neutral` (noch nie bestätigt).
    pub fassung_ton: String,
    pub pruefsumme: String,
    pub pruefsumme_kurz: String,
    /// Der heutige Stand weicht von der letzten Fassung ab (oder es gibt noch keine).
    pub bestaetigen_moeglich: bool,
    pub bestaetigen_text: String,
    pub differenzen: Vec<Differenz>,
    pub fassungen: Vec<FassungZeile>,
    /// „7 Posten · 4 offen · 2 in WISO vorhanden · 1 abgeglichen“
    pub zusammenfassung: String,
    pub status_wahl: Vec<StatusWahl>,
    pub abschnitte: Vec<Abschnitt>,
    pub leer: String,
    pub export_hinweis: String,
    /// „2 Belege als Datei · 1 auf Papier · 3 fehlen“ – leer, wenn es keine Einzelposten gibt.
    pub steuerbox_text: String,
    /// Wie es weitergeht, in drei kurzen Schritten (ZIP, Steuer-Box, Eintragen und Abhaken).
    pub schritte: Vec<String>,
}

/// Die drei Schritte nach dem Export – auf der Seite und in der Anleitung im ZIP gleich.
pub fn schritte() -> Vec<String> {
    vec![
        "Als ZIP speichern und entpacken.".to_string(),
        format!(
            "Die Dateien aus dem Ordner „{STEUERBOX_ORDNER}“ in die WISO-Steuer-Box ziehen (oder per E-Mail an Ihre Steuer-Box schicken)."
        ),
        "Die Angaben laut Liste in WISO Steuer eintragen und je Zeile abhaken („in WISO vorhanden“).".to_string(),
    ]
}

/// Jahre zur Auswahl: alle mit Journalzeilen oder Fassungen, das laufende und das Vorjahr immer.
fn jahre(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<i32>> {
    let mut liste = vec![heute.year(), heute.year() - 1];
    let mut stmt = h.conn.prepare(
        "SELECT DISTINCT jahr FROM betrieb_posten UNION SELECT DISTINCT jahr FROM uebergabe_fassung",
    )?;
    for j in stmt.query_map([], |r| r.get::<_, i32>(0))? {
        liste.push(j?);
    }
    liste.sort_unstable_by(|a, b| b.cmp(a));
    liste.dedup();
    Ok(liste)
}

pub fn ansicht(h: &Haushalt, jahr: Option<i32>, heute: Tag) -> Ergebnis<UebergabeAnsicht> {
    betrieb::aufraeumen(h)?;
    let jahr = jahr.unwrap_or(heute.year());
    let p = paket(h, jahr, heute)?;
    let summe = pruefsumme(jahr, &p.inhalt);
    let alle = fassungen(h, jahr)?;
    let letzte = alle.last();
    let unterschiede = match letzte {
        Some(f) if f.pruefsumme != summe => differenzen(&f.inhalt, &p.inhalt),
        _ => Vec::new(),
    };
    let (fassung_text, ton) = match letzte {
        None => ("Noch nicht bestätigt".to_string(), "neutral"),
        Some(f) if unterschiede.is_empty() => (
            format!(
                "Fassung {} vom {} · seitdem unverändert",
                f.nummer,
                datum::lesen(&f.bestaetigt)
                    .map(datum::anzeigen)
                    .unwrap_or_default()
            ),
            "gut",
        ),
        Some(f) => (
            format!(
                "Fassung {} vom {} · seitdem {}",
                f.nummer,
                datum::lesen(&f.bestaetigt)
                    .map(datum::anzeigen)
                    .unwrap_or_default(),
                match unterschiede.len() {
                    1 => "1 Änderung".to_string(),
                    n => format!("{n} Änderungen"),
                }
            ),
            "achtung",
        ),
    };
    let posten: Vec<&Posten> = p.abschnitte.iter().flat_map(|a| a.posten.iter()).collect();
    let zahl = |s: Status| posten.iter().filter(|x| x.status == s).count();
    let zusammenfassung = if posten.is_empty() {
        "Keine Posten".to_string()
    } else {
        format!(
            "{} · {} offen · {} in WISO vorhanden · {} abgeglichen",
            match posten.len() {
                1 => "1 Posten".to_string(),
                n => format!("{n} Posten"),
            },
            zahl(Status::Offen),
            zahl(Status::InWiso),
            zahl(Status::Abgeglichen)
        )
    };
    let naechste = letzte.map(|f| f.nummer + 1).unwrap_or(1);
    Ok(UebergabeAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        haushalt: h.name()?,
        jahr,
        jahre: jahre(h, heute)?
            .into_iter()
            .map(|j| JahrWahl {
                jahr: j,
                text: j.to_string(),
            })
            .collect(),
        stand: format!("Stand {}", datum::anzeigen(heute)),
        fassung_text,
        fassung_ton: ton.into(),
        pruefsumme_kurz: pruefsumme_kurz(&summe),
        pruefsumme: summe,
        bestaetigen_moeglich: !p.inhalt.is_empty() && (letzte.is_none() || !unterschiede.is_empty()),
        bestaetigen_text: if letzte.is_some() {
            format!("Nachtrag als Fassung {naechste} bestätigen")
        } else {
            format!("Jahresstand {jahr} bestätigen")
        },
        differenzen: unterschiede,
        fassungen: alle
            .iter()
            .rev()
            .map(|f| FassungZeile {
                nummer: f.nummer,
                text: format!(
                    "Fassung {} · bestätigt am {} · Prüfsumme {}",
                    f.nummer,
                    datum::lesen(&f.bestaetigt)
                        .map(datum::anzeigen)
                        .unwrap_or_default(),
                    pruefsumme_kurz(&f.pruefsumme)
                ),
            })
            .collect(),
        zusammenfassung,
        status_wahl: [Status::Offen, Status::InWiso, Status::Abgeglichen]
            .into_iter()
            .map(|s| StatusWahl {
                wert: s.als_text().into(),
                text: s.anzeige().into(),
            })
            .collect(),
        leer: format!("Für {jahr} gibt es noch nichts zu übergeben."),
        steuerbox_text: steuerbox_text(&p.abschnitte, p.steuerbox.len()),
        schritte: schritte(),
        abschnitte: p.abschnitte,
        export_hinweis: "Im ZIP: Tabellen (CSV), eine Anleitung (Anleitung-WISO.html) und die vorhandenen Belege als Dateien. Das Programm lädt nichts hoch, schickt keine E-Mail und übermittelt nichts an WISO oder das Finanzamt.".into(),
    })
}

// ── Export ───────────────────────────────────────────────────────────────────

/// T4: Ein fehlender zählender Betrag steht auch in der Tabelle als „fehlt“, nicht als 0,00.
fn csv_betrag_oder_fehlt(b: &BetragAnzeige) -> String {
    if *b == crate::steuermappe::summen::betrag_fehlt() {
        b.text.clone()
    } else {
        csv_betrag(b.cent)
    }
}

/// Betrag für Tabellen: `1234,56` ohne Tausenderpunkt und Eurozeichen, Minus als `-`.
pub fn csv_betrag(cent: i64) -> String {
    let abs = cent.unsigned_abs();
    format!(
        "{}{},{:02}",
        if cent < 0 { "-" } else { "" },
        abs / 100,
        abs % 100
    )
}

/// Eine Tabelle als CSV: Semikolon, UTF-8 mit BOM, Zeilenenden für Windows.
pub fn csv_datei(zeilen: &[Vec<String>]) -> Ergebnis<Vec<u8>> {
    let mut aus = vec![0xEF, 0xBB, 0xBF];
    {
        let mut schreiber = csv::WriterBuilder::new()
            .delimiter(b';')
            .terminator(csv::Terminator::CRLF)
            .flexible(true)
            .from_writer(&mut aus);
        for z in zeilen {
            schreiber.write_record(z)?;
        }
        schreiber.flush()?;
    }
    Ok(aus)
}

fn kopf(spalten: &[&str]) -> Vec<String> {
    spalten.iter().map(|s| s.to_string()).collect()
}

/// Alle Tabellen des Pakets: (Dateiname, Zeilen). Die erste Zeile ist jeweils die Überschrift.
pub fn tabellen(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<Vec<(String, Vec<Vec<String>>)>> {
    tabellen_von(h, &paket(h, jahr, heute)?, heute)
}

fn tabellen_von(h: &Haushalt, p: &Paket, heute: Tag) -> Ergebnis<Vec<(String, Vec<Vec<String>>)>> {
    let jahr = p.jahr;
    let summe = pruefsumme(jahr, &p.inhalt);
    let alle = fassungen(h, jahr)?;
    let mut dateien = Vec::new();

    let mut uebersicht = vec![kopf(&["Abschnitt", "Wohin", "Posten", "Betrag", "Status"])];
    for a in &p.abschnitte {
        for x in &a.posten {
            uebersicht.push(vec![
                a.titel.clone(),
                x.unter.clone(),
                x.text.clone(),
                csv_betrag_oder_fehlt(&x.betrag),
                x.status_text.clone(),
            ]);
        }
        for s in &a.summen {
            uebersicht.push(vec![
                a.titel.clone(),
                String::new(),
                s.text.clone(),
                csv_betrag(s.betrag.cent),
                String::new(),
            ]);
        }
    }
    dateien.push(("00-uebersicht.csv".to_string(), uebersicht));

    let mut stand = vec![kopf(&["Jahr", "Fassung", "Bestätigt am", "Prüfsumme"])];
    for f in &alle {
        stand.push(vec![
            jahr.to_string(),
            f.nummer.to_string(),
            datum::lesen(&f.bestaetigt)
                .map(datum::anzeigen)
                .unwrap_or_default(),
            f.pruefsumme.clone(),
        ]);
    }
    stand.push(vec![
        jahr.to_string(),
        match alle.last() {
            Some(f) if f.pruefsumme == summe => format!("dieser Export = Fassung {}", f.nummer),
            Some(_) => "dieser Export (Nachtrag, noch nicht bestätigt)".into(),
            None => "dieser Export (noch nicht bestätigt)".into(),
        },
        datum::anzeigen(heute),
        summe,
    ]);
    dateien.push(("01-jahresstand.csv".to_string(), stand));

    let mut box_liste = vec![kopf(&[
        "Teil",
        "Posten",
        "Gehört zu",
        "Betrag",
        "Datei",
        "Stand",
    ])];
    for a in &p.abschnitte {
        for x in &a.posten {
            for b in &x.belege {
                box_liste.push(vec![
                    a.titel.clone(),
                    x.text.clone(),
                    b.wozu.clone(),
                    b.betrag
                        .as_ref()
                        .map(csv_betrag_oder_fehlt)
                        .unwrap_or_default(),
                    b.datei.clone().unwrap_or_default(),
                    match &b.datei {
                        Some(_) => format!("liegt im Ordner „{STEUERBOX_ORDNER}“"),
                        None => b.text.clone(),
                    },
                ]);
            }
        }
    }
    dateien.push(("02-belege-fuer-die-steuer-box.csv".to_string(), box_liste));

    for a in &p.abschnitte {
        let mut einzel = vec![kopf(&["Posten", "Datum", "Text", "Betrag"])];
        for x in &a.posten {
            for e in &x.einzel {
                einzel.push(vec![
                    x.text.clone(),
                    e.datum.clone(),
                    e.text.clone(),
                    csv_betrag_oder_fehlt(&e.betrag),
                ]);
            }
        }
        if !a.betrieb {
            let mut liste = vec![kopf(&["Wohin", "Posten", "Betrag", "Status"])];
            for x in &a.posten {
                liste.push(vec![
                    x.unter.clone(),
                    x.text.clone(),
                    csv_betrag_oder_fehlt(&x.betrag),
                    x.status_text.clone(),
                ]);
            }
            dateien.push((format!("{}-erfassungsliste.csv", a.kurz), liste));
            dateien.push((format!("{}-einzelposten.csv", a.kurz), einzel));
            continue;
        }
        let mut euer = vec![kopf(&[
            "Bereich",
            "Zeile der Anlage EÜR",
            "Betrag",
            "Status",
        ])];
        for x in &a.posten {
            euer.push(vec![
                x.unter.clone(),
                x.text.clone(),
                csv_betrag(x.betrag.cent),
                x.status_text.clone(),
            ]);
        }
        for s in &a.summen {
            euer.push(vec![
                String::new(),
                s.text.clone(),
                csv_betrag(s.betrag.cent),
                String::new(),
            ]);
        }
        dateien.push((format!("{}-euer.csv", a.kurz), euer));
        dateien.push((format!("{}-einzelposten.csv", a.kurz), einzel));
        let mut journal = vec![kopf(&[
            "Datum",
            "Text",
            "Art",
            "Zeile der Anlage EÜR",
            "Zahlweg",
            "Beleg",
            "Betrag",
        ])];
        for j in &a.journal {
            journal.push(vec![
                j.datum.clone(),
                j.text.clone(),
                j.art.clone(),
                j.zeile.clone(),
                j.zahlweg.clone(),
                j.beleg.clone(),
                csv_betrag(j.betrag.cent),
            ]);
        }
        dateien.push((format!("{}-journal.csv", a.kurz), journal));
        let mut anlagen = vec![kopf(&[
            "Anlage",
            "Gekauft am",
            "Anschaffungskosten",
            "Nutzung",
            "Abzug im Jahr",
            "Buchwert am Jahresende",
            "Abgang",
        ])];
        for x in &a.anlagen {
            anlagen.push(vec![
                x.name.clone(),
                x.angeschafft.clone(),
                csv_betrag(x.kosten.cent),
                x.nutzung.clone(),
                csv_betrag(x.afa.cent),
                csv_betrag(x.buchwert.cent),
                x.abgang.clone(),
            ]);
        }
        dateien.push((format!("{}-anlagen.csv", a.kurz), anlagen));
        let mut belege = vec![kopf(&["Nr.", "Datei", "Gehört zu"])];
        for x in &a.belege {
            belege.push(vec![x.nr.to_string(), x.dateiname.clone(), x.wozu.clone()]);
        }
        dateien.push((format!("{}-belege.csv", a.kurz), belege));
    }
    Ok(dateien)
}

/// Das Paket als ZIP: (vorgeschlagener Dateiname, Inhalt). Gleicher Stand am selben Tag ergibt
/// dieselbe Datei – die Einträge tragen kein Datum der Erzeugung.
pub fn zip_erstellen(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<(String, Vec<u8>)> {
    let p = paket(h, jahr, heute)?;
    let dateien = tabellen_von(h, &p, heute)?;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt: zip::write::FileOptions<'_, '_, ()> = zip::write::FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for (name, zeilen) in &dateien {
        zip.start_file(name.as_str(), opt)?;
        zip.write_all(&csv_datei(zeilen)?)?;
    }
    for (id, name) in &p.steuerbox {
        let inhalt: Vec<u8> = h.conn.query_row(
            "SELECT inhalt FROM dokument WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        zip.start_file(format!("{STEUERBOX_ORDNER}/{name}"), opt)?;
        zip.write_all(&inhalt)?;
    }
    zip.start_file("Anleitung-WISO.html", opt)?;
    zip.write_all(anleitung_html(&p, &h.name()?, heute).as_bytes())?;
    zip.start_file("LIESMICH.txt", opt)?;
    let liesmich = format!(
        "Übergabe an WISO für {jahr}\r\nStand {}\r\n\r\n\
         Zuerst lesen: Anleitung-WISO.html (im Browser öffnen) – was wohin gehört.\r\n\
         {STEUERBOX_ORDNER}: die Belege, die im Haushaltsbuch als Datei vorliegen, zum Hochladen in die WISO-Steuer-Box.\r\n\r\n\
         Die Tabellen (CSV, Semikolon, UTF-8) lassen sich in einer Tabellenkalkulation öffnen.\r\n\
         00-uebersicht.csv: alle Posten mit Betrag und Status.\r\n\
         01-jahresstand.csv: bestätigte Fassungen mit Prüfsumme.\r\n\
         02-belege-fuer-die-steuer-box.csv: je Posten der Beleg – als Datei, auf Papier oder fehlt.\r\n\
         Je Betrieb: Summen nach Zeilen der Anlage EÜR, Einzelposten, Journal, Anlagenverzeichnis, Belegindex.\r\n\
         Je Person: private Erfassungsliste.\r\n\r\n\
         Das Programm lädt nichts hoch, schickt keine E-Mail und übermittelt nichts an WISO oder das Finanzamt. Es berechnet keine Steuer.\r\n",
        datum::anzeigen(heute)
    );
    let mut text = vec![0xEF, 0xBB, 0xBF];
    text.extend(liesmich.into_bytes());
    zip.write_all(&text)?;
    let fertig = zip.finish()?;
    Ok((format!("Uebergabe-WISO-{jahr}.zip"), fertig.into_inner()))
}

/// Text für HTML: `<`, `>`, `&` und Anführungszeichen maskiert.
fn html(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => aus.push_str("&lt;"),
            '>' => aus.push_str("&gt;"),
            '&' => aus.push_str("&amp;"),
            '"' => aus.push_str("&quot;"),
            _ => aus.push(c),
        }
    }
    aus
}

/// Wo eine Angabe in WISO Steuer meist steht – vorsichtig, weil die Wege je Version abweichen.
fn wiso_weg(unter: &str) -> String {
    let weg = if unter.starts_with("Anlage EÜR") {
        "Bereich für die selbstständige Tätigkeit bzw. den Gewerbebetrieb, dort die Einnahmen-Überschuss-Rechnung (Anlage EÜR)"
    } else if unter.contains("Haushaltsnahe") {
        "Bereich „Haushaltsnahe Aufwendungen“ (Handwerkerleistungen, haushaltsnahe Dienstleistungen)"
    } else if unter.contains("Sonderausgaben") {
        "Bereich „Sonderausgaben“ (z. B. Spenden und Mitgliedsbeiträge, Kinderbetreuung)"
    } else if unter.contains("Vorsorgeaufwand") {
        "Bereich „Versicherungen“ bzw. „Vorsorgeaufwand“"
    } else if unter == "Anlage N" {
        "Bereich für Arbeitnehmer, dort „Werbungskosten“"
    } else if unter.contains("Kind") {
        "Bereich „Kinder“"
    } else if unter.contains("Außergewöhnliche") {
        "Bereich „Außergewöhnliche Belastungen“ (z. B. Krankheitskosten)"
    } else {
        return "Stelle in WISO selbst suchen (Suche mit dem Namen des Postens).".into();
    };
    format!("meist im {weg}")
}

/// Kurze Anleitung im ZIP: wie es weitergeht und welche Angabe wohin gehört, mit den Belegen.
fn anleitung_html(p: &Paket, haushalt: &str, heute: Tag) -> String {
    let mut t = String::new();
    t.push_str("<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n");
    t.push_str(&format!(
        "<title>Übergabe an WISO Steuer {} · {}</title>\n",
        p.jahr,
        html(haushalt)
    ));
    t.push_str(
        "<style>body{font-family:Segoe UI,Arial,sans-serif;max-width:60rem;margin:2rem auto;padding:0 1rem;line-height:1.5;color:#1d2026}\
         h1{border-bottom:3px solid #c4122f;padding-bottom:.3rem}table{border-collapse:collapse;width:100%;margin:.5rem 0 1.5rem}\
         th,td{border:1px solid #d0d3da;padding:.35rem .5rem;text-align:left;vertical-align:top}th{background:#f0f1f4}\
         .betrag{text-align:right;white-space:nowrap}.leise{color:#5a606b}.fehlt{color:#c4122f}.papier{color:#8a4b08}.hinweis{background:#f6f7f9;padding:.6rem .8rem;border-radius:6px}</style>\n</head>\n<body>\n",
    );
    t.push_str(&format!(
        "<h1>Übergabe an WISO Steuer · {}</h1>\n<p class=\"leise\">{} · Stand {}</p>\n",
        p.jahr,
        html(haushalt),
        datum::anzeigen(heute)
    ));
    t.push_str("<h2>So geht es weiter</h2>\n<ol>\n");
    for s in schritte() {
        t.push_str(&format!("<li>{}</li>\n", html(&s)));
    }
    t.push_str("</ol>\n");
    t.push_str(
        "<p class=\"hinweis\">WISO Steuer kann diese Angaben nicht direkt einlesen. Darum gehen die Belege über die \
         Steuer-Box und die Beträge von Hand. Das Haushaltsbuch lädt nichts hoch, schickt keine E-Mail und \
         übermittelt nichts an WISO oder das Finanzamt. Es berechnet keine Steuer.</p>\n",
    );
    t.push_str(&format!(
        "<h2>Belege in die Steuer-Box</h2>\n<p>In WISO Steuer die Steuer-Box öffnen und die Dateien aus dem Ordner \
         „{STEUERBOX_ORDNER}“ hineinziehen oder hochladen. Die Steuer-Box liest die Belege aus und schlägt vor, \
         wohin sie gehören – bitte jeden Vorschlag prüfen. Wer mag, schickt die Dateien stattdessen per E-Mail an \
         die eigene Adresse der Steuer-Box (sie steht in WISO bei der Steuer-Box). Belege, die nur auf Papier \
         vorliegen, vorher einscannen oder fotografieren.</p>\n"
    ));
    t.push_str(
        "<h2>Welche Angabe wohin</h2>\n<p class=\"hinweis\">Die Menüwege heißen je nach Version und Jahr von WISO \
         Steuer etwas anders. Die Angaben unten sind darum nur ein Wegweiser. Am sichersten: in WISO die Suche \
         öffnen und den Namen der Anlage oder des Postens eingeben. Nach dem Eintragen die Zeile im Haushaltsbuch \
         auf „in WISO vorhanden“ setzen.</p>\n",
    );
    for a in &p.abschnitte {
        t.push_str(&format!(
            "<h3>{}</h3>\n<p class=\"leise\">{}</p>\n",
            html(&a.titel),
            html(&a.unter)
        ));
        if let Some(hinweis) = &a.hinweis {
            t.push_str(&format!("<p>{}</p>\n", html(hinweis)));
        }
        if a.posten.is_empty() {
            continue;
        }
        t.push_str("<table>\n<tr><th>Posten</th><th>Wohin in WISO</th><th class=\"betrag\">Betrag</th><th>Belege</th></tr>\n");
        for x in &a.posten {
            let mut belege = String::new();
            for b in &x.belege {
                let stand = match &b.datei {
                    Some(name) => format!("Datei {}", html(name)),
                    None => format!(
                        "<span class=\"{}\">{}</span>",
                        if b.art == "papier" { "papier" } else { "fehlt" },
                        html(&b.text)
                    ),
                };
                belege.push_str(&format!("<div>{} – {stand}</div>", html(&b.wozu)));
            }
            t.push_str(&format!(
                "<tr><td>{}<div class=\"leise\">{}</div></td><td>{}</td><td class=\"betrag\">{}</td><td>{belege}</td></tr>\n",
                html(&x.text),
                html(&x.unter),
                html(&wiso_weg(&x.unter)),
                html(&x.betrag.text)
            ));
        }
        for s in &a.summen {
            t.push_str(&format!(
                "<tr><th colspan=\"2\">{}</th><th class=\"betrag\">{}</th><th></th></tr>\n",
                html(&s.text),
                html(&s.betrag.text)
            ));
        }
        t.push_str("</table>\n");
    }
    t.push_str("</body>\n</html>\n");
    t
}

// ── Aufgaben ─────────────────────────────────────────────────────────────────

/// Meldet „Nachtrag nach der Übergabe“: Ein bestätigtes Jahr hat sich seit seiner letzten Fassung
/// geändert. Erledigt sich, wenn der Stand wieder passt oder als neue Fassung bestätigt ist.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let mut stmt = h
        .conn
        .prepare("SELECT DISTINCT jahr FROM uebergabe_fassung ORDER BY jahr")?;
    let jahre: Vec<i32> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut aktuell = Vec::new();
    for jahr in jahre {
        let p = paket(h, jahr, heute)?;
        let alle = fassungen(h, jahr)?;
        let Some(letzte) = alle.last() else {
            continue;
        };
        let unterschiede = differenzen(&letzte.inhalt, &p.inhalt);
        if unterschiede.is_empty() {
            continue;
        }
        // Der Schlüssel nennt die Fassung: „Ist in Ordnung“ gilt nur, bis neu bestätigt wurde.
        let key = format!("{AUFGABE_NACHTRAG}:{jahr}:{}", letzte.nummer);
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &key,
                art: AUFGABE_NACHTRAG,
                titel: &format!("Nachtrag zur Übergabe {jahr}"),
                text: &format!(
                    "Seit Fassung {} hat sich etwas geändert ({}). Bitte in WISO nachtragen und den neuen Stand bestätigen.",
                    letzte.nummer,
                    match unterschiede.len() {
                        1 => "1 Änderung".to_string(),
                        n => format!("{n} Änderungen"),
                    }
                ),
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "uebergabe_jahr".into(),
                    id: jahr as i64,
                }),
                antworten: Vec::new(),
            },
            false,
        )?;
        aktuell.push(key);
    }
    for a in aufgaben::offene(h)? {
        if a.art == AUFGABE_NACHTRAG && !aktuell.contains(&a.schluessel) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    Ok(())
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "uebergabe.…").
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}
