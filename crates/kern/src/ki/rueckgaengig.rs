//! T3 · Protokoll automatischer Schritte mit „Zurücknehmen“ – und Korrekturen, die abhängige
//! Schritte neu ausführen.
//!
//! Die Liste entsteht aus den Spuren, die die Schritte selbst hinterlassen: Entscheidungen der KI
//! (`ki_entscheidung` mit Bezug), Kategorien per Regel (`umsatz.kategorie_herkunft = 'regel'`),
//! Käufe und Zahlungen der Automatik (`kauf.quelle`, `kauf.zahlung_quelle`). Zurückgenommenes steht
//! in `ki_zurueck` und geschieht nicht noch einmal von selbst; bei der KI zählt es in der Statistik
//! als „korrigiert“.
//!
//! Zurücknehmen geht nur, wo es fachlich möglich ist: Kategorie zurück auf „ohne“ (von Hand), Kauf
//! entfernen ohne weitere Bezüge, Zahlung-Verknüpfung lösen, Bargeld-Buchung entfernen (nicht in
//! abgeschlossenen Monaten), Garantieschein lösen, Forderung/Ausgabe entfernen solange unbezahlt,
//! Vorschlag ablehnen. Gebuchte Kontoauszüge werden nie über „Zurücknehmen“ gelöscht.

use super::Auswahl;
use super::aktionen::{vorschlag, vorschlag_speichern, vorschlag_status};
use super::schwellen::{
    self, BARGELD, BETRIEBSAUSGABE, DOKUMENTART, FORDERUNG, GARANTIESCHEIN, KATEGORIE,
    KAUF_ANLEGEN, KONTOAUSZUG, NEBENKOSTEN, ZAHLUNG_VERKNUEPFEN,
};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::kategorien::{self, Herkunft};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt, aufgaben, besitz, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::{Duration, OffsetDateTime};

/// Höchstens so viele Zeilen zeigt das Protokoll.
pub const HOECHSTENS_ZEILEN: usize = 200;

/// Ein automatischer Schritt, wie er in den Spuren steht.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schritt {
    /// `ki`, `regel` oder `automatik`.
    pub quelle: &'static str,
    pub aktion: String,
    pub bezug_art: String,
    pub bezug_id: i64,
    /// Was der Schritt gesetzt hat (Kategorie-Id, `umsatz:17`, Dokumentart …).
    pub wert: String,
    /// `automatisch` oder `gefragt` (offener Vorschlag).
    pub ausgang: String,
    pub sicherheit: Option<u8>,
    pub tag: Tag,
}

impl Schritt {
    pub fn schluessel(&self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.quelle, self.aktion, self.bezug_art, self.bezug_id
        )
    }
}

/// Was sich an einem Schritt korrigieren lässt (Seitenpanel „Angaben korrigieren“).
#[derive(Clone, Debug, Default, Serialize)]
pub struct KorrekturFelder {
    /// Dokumentart (leer = nicht korrigierbar).
    pub arten: Vec<Auswahl>,
    /// Betrag als Text zum Bearbeiten („899,00“), `None` = nicht korrigierbar.
    pub betrag: Option<String>,
    /// Datum „12.11.2026“, `None` = nicht korrigierbar.
    pub datum: Option<String>,
    /// Betriebe zur Auswahl (leer = nicht korrigierbar).
    pub betriebe: Vec<Auswahl>,
    /// Satz, was nach dem Speichern neu läuft.
    pub hinweis: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SchrittZeile {
    pub schluessel: String,
    /// „28.11.2026“
    pub tag: String,
    /// „KI“, „Regel“ oder „Automatik“.
    pub wer: &'static str,
    /// Was geschah, in einem Satz.
    pub was: String,
    /// „automatisch · 96 %“, „Vorschlag · 72 %“, „zurückgenommen“ …
    pub zustand: String,
    /// `gut`, `info`, `achtung` oder `neutral`.
    pub ton: &'static str,
    /// Beschriftung des Knopfs („Zurücknehmen“, „Ablehnen“, „Verknüpfung lösen“ …); leer = keiner.
    pub knopf: String,
    /// Warum es keinen Knopf gibt (leer, wenn es einen gibt oder schon zurückgenommen ist).
    pub grund: String,
    pub korrektur: Option<KorrekturFelder>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SchritteAnsicht {
    pub zeilen: Vec<SchrittZeile>,
    /// Satz über der Liste.
    pub hinweis: String,
    /// Einstellung `ki.schritte_tage` (für die Auswahl über der Liste).
    pub tage: String,
    /// Einträge, die noch etwas zum Zurücknehmen oder Ablehnen haben.
    pub offen: usize,
}

/// Eingabe aus dem Seitenpanel „Angaben korrigieren“. Leere Felder bleiben, wie sie sind.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct KorrekturEingabe {
    pub schluessel: String,
    pub art: Option<String>,
    pub betrag: Option<String>,
    pub datum: Option<String>,
    pub betrieb_id: Option<i64>,
}

// ───────────────────────── Spuren lesen ─────────────────────────

/// id, erstellt, kaufdatum, quelle, zahlung, zahlung_quelle, umsatz_id
type KaufSpur = (
    i64,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<i64>,
);

/// Wie viele Tage zurück das Protokoll reicht (Einstellung `ki.schritte_tage`).
pub fn tage(h: &Haushalt) -> Ergebnis<i64> {
    Ok(einstellungen::lesen(h, "ki.schritte_tage")?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|t| (1..=3650).contains(t))
        .unwrap_or(90))
}

/// Wurde dieser Schritt im Protokoll zurückgenommen? Dann geschieht er nicht noch einmal von selbst.
pub fn ist_zurueckgenommen(h: &Haushalt, aktion: &str, art: &str, id: i64) -> Ergebnis<bool> {
    zurueckgenommen(h, aktion, art, id)
}

fn zurueckgenommen(h: &Haushalt, aktion: &str, art: &str, id: i64) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM ki_zurueck WHERE aktion = ?1 AND bezug_art = ?2 AND bezug_id = ?3)",
        params![aktion, art, id],
        |r| r.get(0),
    )?)
}

/// Alle automatischen Schritte von `von` bis `heute` (beide eingeschlossen), neueste zuerst.
pub fn spuren(h: &Haushalt, von: Tag, heute: Tag) -> Ergebnis<Vec<Schritt>> {
    let mut liste = Vec::new();
    let von_iso = datum::iso(von);
    // 1. Entscheidungen der KI mit Bezug.
    let mut stmt = h.conn.prepare(
        "SELECT aktion, bezug_art, bezug_id, wert, ausgang, sicherheit, tag FROM ki_entscheidung
         WHERE bezug_art IS NOT NULL AND bezug_id IS NOT NULL AND tag >= ?1
         ORDER BY tag DESC, id DESC",
    )?;
    let zeilen: Vec<(String, String, i64, String, String, i64, String)> = stmt
        .query_map(params![von_iso], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (aktion, art, id, wert, ausgang, sicherheit, tag) in zeilen {
        // Eine unsichere Dokumentart ist eine Rückfrage des Eingangs, kein Schritt.
        if aktion == DOKUMENTART && ausgang != "automatisch" {
            continue;
        }
        let Some(tag) = datum::lesen(&tag) else {
            continue;
        };
        liste.push(Schritt {
            quelle: "ki",
            aktion,
            bezug_art: art,
            bezug_id: id,
            wert,
            ausgang,
            sicherheit: Some(sicherheit.clamp(0, 100) as u8),
            tag,
        });
    }
    // 2. Kategorien per Regel (Buchungstag im Zeitraum).
    let mut stmt = h.conn.prepare(
        "SELECT id, datum, COALESCE(kategorie_id, 0) FROM umsatz
         WHERE kategorie_herkunft = 'regel' AND datum >= ?1 ORDER BY datum DESC, id DESC LIMIT ?2",
    )?;
    let regeln: Vec<(i64, String, i64)> = stmt
        .query_map(params![von_iso, HOECHSTENS_ZEILEN as i64], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<Result<_, _>>()?;
    for (id, tag, kategorie) in regeln {
        if let Some(tag) = datum::lesen(&tag) {
            liste.push(Schritt {
                quelle: "regel",
                aktion: KATEGORIE.into(),
                bezug_art: "umsatz".into(),
                bezug_id: id,
                wert: kategorie.to_string(),
                ausgang: "automatisch".into(),
                sicherheit: None,
                tag,
            });
        }
    }
    // 3. Käufe und Zahlungen der Automatik (Besitz).
    let mut stmt = h.conn.prepare(
        "SELECT id, substr(erstellt, 1, 10), kaufdatum, quelle, zahlung, zahlung_quelle, umsatz_id FROM kauf
         WHERE quelle = 'automatik' OR (zahlung = 'verknuepft' AND zahlung_quelle = 'automatik')",
    )?;
    let kaeufe: Vec<KaufSpur> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (id, erstellt, kaufdatum, quelle, zahlung, zahlung_quelle, umsatz) in kaeufe {
        // Angelegt wurde zur Uhrzeit des Rechners; im Beispiel und in Tests gilt ein fester Tag.
        let tag = datum::lesen(&erstellt)
            .or_else(|| datum::lesen(&kaufdatum))
            .unwrap_or(von)
            .min(heute);
        if tag < von {
            continue;
        }
        if quelle == "automatik" {
            liste.push(Schritt {
                quelle: "automatik",
                aktion: KAUF_ANLEGEN.into(),
                bezug_art: "kauf".into(),
                bezug_id: id,
                wert: String::new(),
                ausgang: "automatisch".into(),
                sicherheit: None,
                tag,
            });
        }
        if zahlung == "verknuepft" && zahlung_quelle.as_deref() == Some("automatik") {
            liste.push(Schritt {
                quelle: "automatik",
                aktion: ZAHLUNG_VERKNUEPFEN.into(),
                bezug_art: "kauf".into(),
                bezug_id: id,
                wert: umsatz.map(|u| format!("umsatz:{u}")).unwrap_or_default(),
                ausgang: "automatisch".into(),
                sicherheit: None,
                tag,
            });
        }
    }
    liste.sort_by_key(|s| std::cmp::Reverse(s.tag));
    Ok(liste)
}

// ───────────────────────── Bewerten ─────────────────────────

struct Bewertung {
    was: String,
    /// Beschriftung des Knopfs; `None` = nicht zurücknehmbar.
    knopf: Option<&'static str>,
    grund: String,
    korrektur: Option<KorrekturFelder>,
    /// Abweichender Zustand (z. B. „korrigiert auf „Rechnung““).
    zustand: Option<String>,
    /// Nicht zeigen (z. B. ein Vorschlag, den ein Mensch schon beantwortet hat).
    ausblenden: bool,
}

impl Bewertung {
    fn mit(was: String, knopf: &'static str) -> Bewertung {
        Bewertung {
            was,
            knopf: Some(knopf),
            grund: String::new(),
            korrektur: None,
            zustand: None,
            ausblenden: false,
        }
    }
    fn ohne(was: String, grund: &str) -> Bewertung {
        Bewertung {
            was,
            knopf: None,
            grund: grund.into(),
            korrektur: None,
            zustand: None,
            ausblenden: false,
        }
    }
    fn weg() -> Bewertung {
        Bewertung {
            was: String::new(),
            knopf: None,
            grund: String::new(),
            korrektur: None,
            zustand: None,
            ausblenden: true,
        }
    }
}

fn dateiname(h: &Haushalt, id: i64) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row(
            "SELECT dateiname FROM dokument WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?)
}

fn dokument_art(h: &Haushalt, id: i64) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row("SELECT art FROM dokument WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?)
}

fn art_klartext(art: &str) -> String {
    crate::eingang::DOKUMENTARTEN
        .iter()
        .find(|(k, _)| *k == art)
        .map(|(_, t)| t.to_string())
        .unwrap_or_else(|| art.to_string())
}

/// Wurden aus diesem Dokument schon Buchungen? (Kontoauszug, Export)
fn hat_buchungen(h: &Haushalt, dokument_id: i64) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM herkunft hk JOIN umsatz u ON u.herkunft_id = hk.id
                        WHERE hk.dokument_id = ?1 AND u.quelle <> 'ki')",
        params![dokument_id],
        |r| r.get(0),
    )?)
}

fn umsatz_text(u: &kategorien::Umsatz) -> String {
    let wer = if u.gegenpartei.trim().is_empty() {
        u.zweck.chars().take(40).collect::<String>()
    } else {
        u.gegenpartei.clone()
    };
    format!(
        "{wer} · {} vom {}",
        u.betrag.anzeigen(),
        datum::anzeigen(u.datum)
    )
}

fn kategorie_pfad(h: &Haushalt, id: &str) -> String {
    id.parse::<i64>()
        .ok()
        .and_then(|id| kategorien::finden(h, id).ok())
        .map(|k| k.pfad)
        .unwrap_or_else(|| "(gelöschte Kategorie)".into())
}

/// Hat ein Kauf Bezüge über den einen Beleg hinaus (weitere Belege, Zahlung von Hand, Rückgabe)?
fn kauf_hat_bezuege(h: &Haushalt, kauf_id: i64) -> Ergebnis<Option<&'static str>> {
    let k = besitz::kauf_laden(h, kauf_id)?;
    let belege: i64 = h.conn.query_row(
        "SELECT count(*) FROM kauf_beleg WHERE kauf_id = ?1",
        params![kauf_id],
        |r| r.get(0),
    )?;
    let quelle: Option<String> = h.conn.query_row(
        "SELECT zahlung_quelle FROM kauf WHERE id = ?1",
        params![kauf_id],
        |r| r.get(0),
    )?;
    Ok(if belege > 1 {
        Some("Am Gegenstand hängen inzwischen weitere Belege.")
    } else if quelle.as_deref() == Some("hand") && k.zahlung != "wartet" {
        Some("Die Zahlung wurde inzwischen von Hand festgelegt.")
    } else if k.rueckgabe.is_some() {
        Some("Zur Rückgabe wurde schon entschieden.")
    } else {
        None
    })
}

fn kauf_korrektur(k: &besitz::Kauf) -> KorrekturFelder {
    KorrekturFelder {
        betrag: Some(k.preis.map(Cent::zahl).unwrap_or_default()),
        datum: Some(datum::anzeigen(k.kaufdatum)),
        hinweis:
            "Nach dem Speichern sucht das Programm die Zahlung neu und rechnet die Fristen neu."
                .into(),
        ..Default::default()
    }
}

fn betriebe_auswahl(h: &Haushalt, gewaehlt: Option<i64>) -> Ergebnis<Vec<Auswahl>> {
    Ok(super::betrieb::betriebe_lesen(h)?
        .into_iter()
        .map(|b| Auswahl {
            kennung: b.id.to_string(),
            titel: b.name.clone(),
            text: String::new(),
            gewaehlt: Some(b.id) == gewaehlt,
        })
        .collect())
}

fn rechnung_zum_dokument(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT id FROM betrieb_rechnung WHERE dokument_id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?)
}

fn bargeld_umsatz(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT u.id FROM umsatz u JOIN umsatz_beleg b ON b.umsatz_id = u.id
             WHERE b.dokument_id = ?1 AND u.quelle = 'ki' ORDER BY u.id LIMIT 1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?)
}

fn offener_vorschlag(h: &Haushalt, s: &Schritt) -> Ergebnis<bool> {
    Ok(vorschlag(h, &s.aktion, &s.bezug_art, s.bezug_id)?.is_some_and(|v| v.status == "offen"))
}

fn bewerten(h: &Haushalt, s: &Schritt) -> Ergebnis<Bewertung> {
    let automatisch = s.ausgang == "automatisch";
    Ok(match (s.aktion.as_str(), s.bezug_art.as_str()) {
        (KATEGORIE, "umsatz") => {
            let Ok(u) = kategorien::umsatz(h, s.bezug_id) else {
                return Ok(Bewertung::weg());
            };
            let pfad = kategorie_pfad(h, &s.wert);
            let was = format!("Kategorie „{pfad}“ · {}", umsatz_text(&u));
            let gleich = u.kategorie_id.map(|k| k.to_string()).as_deref() == Some(&s.wert);
            let erwartet = match (s.quelle, automatisch) {
                ("regel", _) => Herkunft::Regel,
                (_, true) => Herkunft::Ki,
                (_, false) => Herkunft::Vorschlag,
            };
            if !automatisch && !(gleich && u.herkunft == Some(Herkunft::Vorschlag)) {
                return Ok(Bewertung::weg());
            }
            if u.aufgeteilt {
                Bewertung::ohne(was, "Die Buchung ist inzwischen aufgeteilt.")
            } else if gleich && u.herkunft == Some(erwartet) {
                Bewertung::mit(
                    was,
                    if automatisch {
                        "Zurücknehmen"
                    } else {
                        "Ablehnen"
                    },
                )
            } else if u.herkunft == Some(Herkunft::Hand) {
                Bewertung::ohne(was, "Inzwischen von Hand zugeordnet – bleibt so.")
            } else {
                Bewertung::ohne(was, "Die Kategorie wurde inzwischen geändert.")
            }
        }
        (DOKUMENTART, "dokument") => {
            let Some(name) = dateiname(h, s.bezug_id)? else {
                return Ok(Bewertung::weg());
            };
            let jetzt = dokument_art(h, s.bezug_id)?.unwrap_or_default();
            let was = format!("Dokumentart „{}“ · {name}", art_klartext(&s.wert));
            if hat_buchungen(h, s.bezug_id)? {
                return Ok(Bewertung::ohne(
                    was,
                    "Daraus wurde schon gebucht. Gebuchte Kontoauszüge werden nicht über „Zurücknehmen“ gelöscht.",
                ));
            }
            let mut b = Bewertung::ohne(
                was,
                "Eine Art lässt sich nicht weglassen – aber korrigieren. Dann laufen die abhängigen Schritte neu.",
            );
            if jetzt != s.wert && jetzt != "unbekannt" {
                b.zustand = Some(format!("korrigiert auf „{}“", art_klartext(&jetzt)));
            }
            b.korrektur = Some(KorrekturFelder {
                arten: crate::eingang::DOKUMENTARTEN
                    .iter()
                    .filter(|(k, _)| *k != "unbekannt")
                    .map(|(k, t)| Auswahl {
                        kennung: (*k).into(),
                        titel: (*t).into(),
                        text: String::new(),
                        gewaehlt: *k == jetzt,
                    })
                    .collect(),
                hinweis: "Nach dem Speichern legt das Programm das Dokument neu ab: Was aus der alten Art von selbst entstand, wird entfernt, die Schritte der neuen Art laufen neu."
                    .into(),
                ..Default::default()
            });
            b
        }
        (KAUF_ANLEGEN, "dokument") => {
            let name = dateiname(h, s.bezug_id)?.unwrap_or_default();
            if !automatisch {
                if s.wert == "kein" || !offener_vorschlag(h, s)? {
                    return Ok(Bewertung::weg());
                }
                return Ok(Bewertung::mit(
                    format!("Vorschlag: Gegenstand aus {name} anlegen"),
                    "Ablehnen",
                ));
            }
            match besitz::kauf_zum_beleg(h, s.bezug_id)? {
                Some(kauf) => kauf_bewerten(h, kauf, &format!(" aus {name}"))?,
                None => Bewertung::ohne(
                    format!("Gegenstand aus {name} angelegt"),
                    "Den Gegenstand gibt es nicht mehr.",
                ),
            }
        }
        (KAUF_ANLEGEN, "kauf") => {
            if besitz::kauf_laden(h, s.bezug_id).is_err() {
                return Ok(Bewertung::weg());
            }
            kauf_bewerten(h, s.bezug_id, " aus einem Kassenbon")?
        }
        (ZAHLUNG_VERKNUEPFEN, "kauf") => {
            let Ok(k) = besitz::kauf_laden(h, s.bezug_id) else {
                return Ok(Bewertung::weg());
            };
            let was = format!("Zahlung mit „{}“ verknüpft", k.name);
            if !automatisch {
                if !offener_vorschlag(h, s)? {
                    return Ok(Bewertung::weg());
                }
                return Ok(Bewertung::mit(
                    format!("Vorschlag: Zahlung mit „{}“ verknüpfen", k.name),
                    "Ablehnen",
                ));
            }
            let jetzt = k.umsatz_id.map(|u| format!("umsatz:{u}"));
            if k.zahlung == "verknuepft" && jetzt.as_deref() == Some(&s.wert) {
                Bewertung::mit(was, "Verknüpfung lösen")
            } else {
                Bewertung::ohne(was, "Die Zahlung wurde inzwischen anders festgelegt.")
            }
        }
        (BARGELD, "dokument") => {
            let name = dateiname(h, s.bezug_id)?.unwrap_or_default();
            if !automatisch {
                if !offener_vorschlag(h, s)? {
                    return Ok(Bewertung::weg());
                }
                return Ok(Bewertung::mit(
                    format!("Vorschlag: Bargeld-Ausgabe aus {name} buchen"),
                    "Ablehnen",
                ));
            }
            let Some(u) = bargeld_umsatz(h, s.bezug_id)? else {
                return Ok(Bewertung::ohne(
                    format!("Bargeld-Ausgabe aus {name} gebucht"),
                    "Die Buchung gibt es nicht mehr.",
                ));
            };
            let u = kategorien::umsatz(h, u)?;
            let was = format!("Bargeld-Ausgabe gebucht · {}", umsatz_text(&u));
            let mut b = match crate::abschluss::buchen_pruefen(h, u.konto_id, u.datum) {
                Ok(()) => Bewertung::mit(was, "Buchung entfernen"),
                Err(Fehler::Ungueltig(t)) => Bewertung::ohne(was, &t),
                Err(e) => return Err(e),
            };
            if b.knopf.is_some() {
                b.korrektur = Some(KorrekturFelder {
                    betrag: Some(u.betrag.betrag().zahl()),
                    datum: Some(datum::anzeigen(u.datum)),
                    hinweis: "Nach dem Speichern wird die Buchung mit den richtigen Angaben neu gebucht – nichts doppelt.".into(),
                    ..Default::default()
                });
            }
            b
        }
        (GARANTIESCHEIN, "dokument") => {
            let name = dateiname(h, s.bezug_id)?.unwrap_or_default();
            if !automatisch {
                if !offener_vorschlag(h, s)? {
                    return Ok(Bewertung::weg());
                }
                return Ok(Bewertung::mit(
                    format!("Vorschlag: Garantieschein {name} zuordnen"),
                    "Ablehnen",
                ));
            }
            let kauf = besitz::kauf_zum_beleg(h, s.bezug_id)?;
            let gegenstand = kauf
                .and_then(|k| besitz::kauf_laden(h, k).ok())
                .map(|k| k.name)
                .unwrap_or_default();
            let was = format!("{name} als Garantieschein an „{gegenstand}“ gehängt");
            if kauf.map(|k| format!("kauf:{k}")).as_deref() == Some(&s.wert) {
                Bewertung::mit(was, "Zuordnung lösen")
            } else {
                Bewertung::ohne(
                    was,
                    "Der Garantieschein wurde inzwischen anders zugeordnet.",
                )
            }
        }
        (FORDERUNG | BETRIEBSAUSGABE, "dokument") => {
            let forderung = s.aktion == FORDERUNG;
            let name = dateiname(h, s.bezug_id)?.unwrap_or_default();
            let wort = if forderung {
                "Forderung"
            } else {
                "Betriebsausgabe"
            };
            let Some(v) = vorschlag(h, &s.aktion, "dokument", s.bezug_id)? else {
                return Ok(Bewertung::weg());
            };
            if !automatisch {
                if v.status != "offen" {
                    return Ok(Bewertung::weg());
                }
                return Ok(Bewertung::mit(
                    format!("Vorschlag: {wort} aus {name}"),
                    "Ablehnen",
                ));
            }
            let was = format!("{wort} aus {name}");
            let datum_feld = if forderung { "rechnungsdatum" } else { "datum" };
            let korrektur = KorrekturFelder {
                betrag: Some(
                    v.daten["brutto"]
                        .as_i64()
                        .map(|c| Cent::new(c).zahl())
                        .unwrap_or_default(),
                ),
                datum: Some(
                    v.daten[datum_feld]
                        .as_str()
                        .and_then(datum::lesen)
                        .map(datum::anzeigen)
                        .unwrap_or_default(),
                ),
                betriebe: betriebe_auswahl(h, v.daten["betrieb_id"].as_i64())?,
                hinweis: format!(
                    "Nach dem Speichern wird die {wort} mit den richtigen Angaben neu an den Betrieb übergeben – nichts doppelt."
                ),
                ..Default::default()
            };
            if v.status == "abgelehnt" {
                return Ok(Bewertung::ohne(was, "Inzwischen abgelehnt."));
            }
            let mut b = match rechnung_zum_dokument(h, s.bezug_id)? {
                Some(r) => {
                    let r = crate::betrieb::rechnungen::laden(h, r)?;
                    if r.zahlungen.is_empty() {
                        Bewertung::mit(
                            was,
                            if forderung {
                                "Forderung entfernen"
                            } else {
                                "Ausgabe entfernen"
                            },
                        )
                    } else {
                        Bewertung::ohne(
                            was,
                            "Dazu gibt es schon eine Zahlung – bitte unter Steuern › Betriebe ändern.",
                        )
                    }
                }
                None => Bewertung::mit(was, "Zurücknehmen"),
            };
            if b.knopf.is_some() {
                b.korrektur = Some(korrektur);
            }
            b
        }
        (NEBENKOSTEN, "nk_posten") => {
            let posten: Option<(String, String, String)> = h
                .conn
                .query_row(
                    "SELECT bezeichnung, art, art_herkunft FROM nk_posten WHERE id = ?1",
                    params![s.bezug_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let Some((bezeichnung, art, herkunft)) = posten else {
                return Ok(Bewertung::weg());
            };
            let titel = crate::nebenkosten::arten::art(&s.wert)
                .map(|a| a.titel.to_string())
                .unwrap_or_else(|| s.wert.clone());
            let was = format!("Nebenkosten-Posten „{bezeichnung}“ als „{titel}“");
            let erwartet = if automatisch { "ki" } else { "vorschlag" };
            if art == s.wert && herkunft == erwartet {
                Bewertung::mit(
                    was,
                    if automatisch {
                        "Zurücknehmen"
                    } else {
                        "Ablehnen"
                    },
                )
            } else if !automatisch {
                Bewertung::weg()
            } else {
                Bewertung::ohne(was, "Inzwischen geändert.")
            }
        }
        (KONTOAUSZUG, "dokument") => {
            let name = dateiname(h, s.bezug_id)?.unwrap_or_default();
            if !automatisch {
                if !offener_vorschlag(h, s)? {
                    return Ok(Bewertung::weg());
                }
                return Ok(Bewertung::mit(
                    format!("Vorschlag: Kontoauszug {name} wie von der KI gelesen buchen"),
                    "Ablehnen",
                ));
            }
            Bewertung::ohne(
                format!("Kontoauszug {name} von der KI gelesen"),
                "Gebuchte Kontoauszüge werden nicht über „Zurücknehmen“ gelöscht. Einzelne Buchungen lassen sich unter Geld › Buchungen prüfen.",
            )
        }
        _ => Bewertung::weg(),
    })
}

fn kauf_bewerten(h: &Haushalt, kauf: i64, woher: &str) -> Ergebnis<Bewertung> {
    let k = besitz::kauf_laden(h, kauf)?;
    let was = format!(
        "Gegenstand „{}“{woher} angelegt{}",
        k.name,
        k.preis
            .map(|p| format!(" · {}", p.anzeigen()))
            .unwrap_or_default()
    );
    Ok(match kauf_hat_bezuege(h, kauf)? {
        Some(grund) => Bewertung::ohne(was, grund),
        None => {
            let mut b = Bewertung::mit(was, "Gegenstand entfernen");
            b.korrektur = Some(kauf_korrektur(&k));
            b
        }
    })
}

// ───────────────────────── Ansicht ─────────────────────────

fn wer(quelle: &str) -> &'static str {
    match quelle {
        "ki" => "KI",
        "regel" => "Regel",
        _ => "Automatik",
    }
}

/// Die Liste für die Seite „KI und Automatik“ › Protokoll.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<SchritteAnsicht> {
    let tage = tage(h)?;
    let von = heute - Duration::days(tage - 1);
    let mut zeilen = Vec::new();
    for s in spuren(h, von, heute)? {
        if zeilen.len() >= HOECHSTENS_ZEILEN {
            break;
        }
        if zurueckgenommen(h, &s.aktion, &s.bezug_art, s.bezug_id)? {
            continue;
        }
        let b = bewerten(h, &s)?;
        if b.ausblenden {
            continue;
        }
        let zustand = match (s.quelle, s.ausgang.as_str(), s.sicherheit) {
            _ if b.zustand.is_some() => b.zustand.clone().unwrap_or_default(),
            ("regel", _, _) => {
                let muster: Option<String> = h
                    .conn
                    .query_row(
                        "SELECT r.muster FROM umsatz u JOIN regel r ON r.id = u.regel_id WHERE u.id = ?1",
                        params![s.bezug_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                match muster {
                    Some(m) => format!("Regel „{m}“"),
                    None => "per Regel".into(),
                }
            }
            (_, "automatisch", Some(p)) => format!("automatisch · {p} %"),
            (_, "automatisch", None) => "automatisch".into(),
            (_, _, Some(p)) => format!("Vorschlag · {p} %"),
            _ => "Vorschlag".into(),
        };
        zeilen.push(SchrittZeile {
            schluessel: s.schluessel(),
            tag: datum::anzeigen(s.tag),
            wer: wer(s.quelle),
            was: b.was,
            ton: if s.ausgang == "automatisch" {
                "gut"
            } else {
                "info"
            },
            zustand,
            knopf: b.knopf.unwrap_or_default().into(),
            grund: if b.knopf.is_some() {
                String::new()
            } else {
                b.grund
            },
            korrektur: b.korrektur,
        });
    }
    // Zurückgenommenes bleibt sichtbar.
    let mut stmt = h.conn.prepare(
        "SELECT quelle, aktion, bezug_art, bezug_id, tag, text FROM ki_zurueck
         WHERE tag >= ?1 ORDER BY tag DESC, id DESC",
    )?;
    let zurueck: Vec<(String, String, String, i64, String, String)> = stmt
        .query_map(params![datum::iso(von)], |r| {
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
    for (quelle, aktion, art, id, tag, text) in zurueck {
        let tag = datum::lesen(&tag).unwrap_or(heute);
        zeilen.push(SchrittZeile {
            schluessel: format!("{quelle}:{aktion}:{art}:{id}"),
            tag: datum::anzeigen(tag),
            wer: wer(&quelle),
            was: text,
            zustand: "zurückgenommen".into(),
            ton: "neutral",
            knopf: String::new(),
            grund: String::new(),
            korrektur: None,
        });
    }
    // Neueste zuerst (Tag absteigend, bei gleichem Tag in der Reihenfolge oben).
    zeilen.sort_by_key(|z| std::cmp::Reverse(datum::lesen(&z.tag)));
    let offen = zeilen.iter().filter(|z| !z.knopf.is_empty()).count();
    Ok(SchritteAnsicht {
        hinweis: format!(
            "Was KI, Regeln und Automatik in den letzten {tage} Tagen von selbst getan haben. Zurückgenommenes geschieht nicht noch einmal von selbst und zählt bei der KI als „korrigiert“."
        ),
        zeilen,
        offen,
        tage: tage.to_string(),
    })
}

// ───────────────────────── Zurücknehmen ─────────────────────────

fn schritt_finden(h: &Haushalt, heute: Tag, schluessel: &str) -> Ergebnis<Schritt> {
    let von = heute - Duration::days(tage(h)? - 1);
    spuren(h, von, heute)?
        .into_iter()
        .find(|s| s.schluessel() == schluessel)
        .ok_or_else(|| {
            Fehler::Ungueltig("Diesen Schritt gibt es nicht (mehr) im Protokoll.".into())
        })
}

fn merken(h: &Haushalt, heute: Tag, s: &Schritt, text: &str) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO ki_zurueck(zeit, tag, quelle, aktion, bezug_art, bezug_id, wert, text)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(aktion, bezug_art, bezug_id) DO UPDATE SET zeit = excluded.zeit,
            tag = excluded.tag, wert = excluded.wert, text = excluded.text",
        params![
            zeit_schreiben(OffsetDateTime::now_utc()),
            datum::iso(heute),
            s.quelle,
            s.aktion,
            s.bezug_art,
            s.bezug_id,
            s.wert,
            text
        ],
    )?;
    Ok(())
}

/// Nimmt einen automatischen Schritt zurück (oder lehnt einen offenen Vorschlag ab). Gibt einen
/// fertigen Satz zurück. Was nicht geht, endet mit einem verständlichen Fehler.
pub fn zuruecknehmen(h: &Haushalt, heute: Tag, schluessel: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let s = schritt_finden(h, heute, schluessel)?;
    if zurueckgenommen(h, &s.aktion, &s.bezug_art, s.bezug_id)? {
        return Err(Fehler::Ungueltig(
            "Dieser Schritt ist schon zurückgenommen.".into(),
        ));
    }
    let b = bewerten(h, &s)?;
    if b.ausblenden || b.knopf.is_none() {
        return Err(Fehler::Ungueltig(if b.grund.is_empty() {
            "Dieser Schritt lässt sich nicht zurücknehmen.".into()
        } else {
            b.grund
        }));
    }
    let automatisch = s.ausgang == "automatisch";
    let schritt = h.schritt()?;
    let satz = ausfuehren(h, &s, automatisch)?;
    if s.quelle == "ki" {
        schwellen::korrektur_melden(h, &s.aktion, &s.bezug_art, s.bezug_id)?;
    }
    merken(h, heute, &s, &satz)?;
    h.protokollieren(Quelle::Hand, "zuruecknehmen", &satz)?;
    schritt.commit()?;
    Ok(satz)
}

/// Führt das Zurücknehmen aus. Gibt einen Satz ohne Belegtexte zurück (für `ki_zurueck`).
fn ausfuehren(h: &Haushalt, s: &Schritt, automatisch: bool) -> Ergebnis<String> {
    let id = s.bezug_id;
    let ablehnen_aufgabe = |schluessel: String| -> Ergebnis<()> {
        aufgaben::erledigen_per_schluessel(h, &schluessel, Quelle::Hand)?;
        Ok(())
    };
    Ok(match (s.aktion.as_str(), s.bezug_art.as_str()) {
        (KATEGORIE, "umsatz") => {
            let u = kategorien::umsatz(h, id)?;
            kategorien::kategorie_setzen(h, id, None, false)?;
            format!(
                "Kategorie „{}“ der Buchung vom {} {} – jetzt ohne Kategorie.",
                kategorie_pfad(h, &s.wert),
                datum::anzeigen(u.datum),
                if automatisch {
                    "zurückgenommen"
                } else {
                    "abgelehnt"
                }
            )
        }
        (KAUF_ANLEGEN, art) => {
            if !automatisch {
                vorschlag_status(h, KAUF_ANLEGEN, ("dokument", id), "abgelehnt")?;
                ablehnen_aufgabe(format!("ki:kauf:{id}"))?;
                return Ok("Vorschlag „Gegenstand anlegen“ abgelehnt.".into());
            }
            let kauf = if art == "kauf" {
                id
            } else {
                besitz::kauf_zum_beleg(h, id)?
                    .ok_or_else(|| Fehler::Ungueltig("Den Gegenstand gibt es nicht mehr.".into()))?
            };
            let name = besitz::kauf_laden(h, kauf)?.name;
            besitz::kauf_entfernen(h, kauf)?;
            if art == "dokument" {
                vorschlag_status(h, KAUF_ANLEGEN, ("dokument", id), "abgelehnt")?;
            }
            format!("Gegenstand „{name}“ entfernt (der Beleg bleibt).")
        }
        (ZAHLUNG_VERKNUEPFEN, "kauf") => {
            let name = besitz::kauf_laden(h, id)?.name;
            if !automatisch {
                vorschlag_status(h, ZAHLUNG_VERKNUEPFEN, ("kauf", id), "abgelehnt")?;
                ablehnen_aufgabe(format!("ki:zahlung:{id}"))?;
                return Ok(format!("Vorschlag „Zahlung zu „{name}““ abgelehnt."));
            }
            besitz::zahlung_setzen(h, id, "wartet")?;
            if s.quelle == "ki" {
                vorschlag_status(h, ZAHLUNG_VERKNUEPFEN, ("kauf", id), "abgelehnt")?;
            }
            format!("Verknüpfung der Zahlung mit „{name}“ gelöst – der Gegenstand wartet wieder.")
        }
        (BARGELD, "dokument") => {
            if !automatisch {
                vorschlag_status(h, BARGELD, ("dokument", id), "abgelehnt")?;
                ablehnen_aufgabe(format!("ki:bargeld:{id}"))?;
                return Ok("Vorschlag „Bargeld-Ausgabe buchen“ abgelehnt.".into());
            }
            let u = bargeld_umsatz(h, id)?
                .ok_or_else(|| Fehler::Ungueltig("Die Buchung gibt es nicht mehr.".into()))?;
            let satz = bargeld_entfernen(h, u)?;
            vorschlag_status(h, BARGELD, ("dokument", id), "abgelehnt")?;
            satz
        }
        (GARANTIESCHEIN, "dokument") => {
            vorschlag_status(h, GARANTIESCHEIN, ("dokument", id), "abgelehnt")?;
            if !automatisch {
                return Ok("Vorschlag „Garantieschein zuordnen“ abgelehnt.".into());
            }
            h.conn
                .execute("DELETE FROM kauf_beleg WHERE dokument_id = ?1", params![id])?;
            "Garantieschein vom Gegenstand gelöst (das Dokument bleibt).".into()
        }
        (FORDERUNG | BETRIEBSAUSGABE, "dokument") => {
            let wort = if s.aktion == FORDERUNG {
                "Forderung"
            } else {
                "Betriebsausgabe"
            };
            vorschlag_status(h, &s.aktion, ("dokument", id), "abgelehnt")?;
            if !automatisch {
                ablehnen_aufgabe(format!("ki:{}:{id}", s.aktion))?;
                return Ok(format!("Vorschlag „{wort}“ abgelehnt."));
            }
            if let Some(r) = rechnung_zum_dokument(h, id)? {
                crate::betrieb::rechnungen::loeschen(h, r)?;
                format!("{wort} entfernt (unbezahlt, das Dokument bleibt).")
            } else {
                format!("{wort} zurückgenommen.")
            }
        }
        (NEBENKOSTEN, "nk_posten") => {
            h.conn.execute(
                "UPDATE nk_posten SET art = '', art_herkunft = 'hand' WHERE id = ?1",
                params![id],
            )?;
            format!(
                "Kostenart eines Nebenkosten-Postens {} – bitte von Hand zuordnen.",
                if automatisch {
                    "zurückgenommen"
                } else {
                    "abgelehnt"
                }
            )
        }
        (KONTOAUSZUG, "dokument") => {
            vorschlag_status(h, KONTOAUSZUG, ("dokument", id), "abgelehnt")?;
            ablehnen_aufgabe(format!("ki:auszug:{id}"))?;
            "Vorschlag „Kontoauszug buchen“ abgelehnt – es wurde nichts gebucht.".into()
        }
        _ => {
            return Err(Fehler::Ungueltig(
                "Dieser Schritt lässt sich nicht zurücknehmen.".into(),
            ));
        }
    })
}

/// Entfernt eine von der KI erfasste Bargeld-Buchung samt Herkunft (nicht in abgeschlossenen Monaten).
fn bargeld_entfernen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<String> {
    let u = kategorien::umsatz(h, umsatz_id)?;
    crate::abschluss::buchen_pruefen(h, u.konto_id, u.datum)?;
    crate::buchungen::umsatz_entfernen(h, umsatz_id)?;
    if let Some(herkunft) = u.herkunft_id {
        h.conn.execute(
            "DELETE FROM herkunft WHERE id = ?1 AND format = 'ki'
               AND NOT EXISTS(SELECT 1 FROM umsatz WHERE herkunft_id = ?1)",
            params![herkunft],
        )?;
    }
    kategorien::ohne_kategorie_melden(h)?;
    Ok(format!(
        "Bargeld-Buchung über {} vom {} entfernt (der Kassenbon bleibt).",
        u.betrag.betrag().anzeigen(),
        datum::anzeigen(u.datum)
    ))
}

// ───────────────────────── Korrigieren ─────────────────────────

fn betrag_eingabe(text: &Option<String>) -> Ergebnis<Option<Cent>> {
    match text.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) => {
            let c: Cent = t
                .parse()
                .map_err(|e: crate::geld::KeinBetrag| Fehler::Ungueltig(e.to_string()))?;
            if c.ist_negativ() || c == Cent::NULL {
                return Err(Fehler::Ungueltig(
                    "Bitte einen Betrag über 0 ohne Minus eingeben.".into(),
                ));
            }
            Ok(Some(c))
        }
    }
}

fn datum_eingabe(text: &Option<String>) -> Ergebnis<Option<Tag>> {
    match text.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) => datum::lesen(t).map(Some).ok_or_else(|| {
            Fehler::Ungueltig(format!(
                "„{t}“ ist kein gültiges Datum. Erwartet wird zum Beispiel 12.11.2026."
            ))
        }),
    }
}

/// Ein Mensch korrigiert eine erkannte Angabe (Dokumentart, Betrag, Datum, Betrieb). Die Korrektur
/// gilt als bestätigt; die abhängigen Schritte laufen neu – nichts doppelt.
pub fn korrigieren(h: &Haushalt, heute: Tag, k: &KorrekturEingabe) -> Ergebnis<String> {
    h.schreibbar()?;
    let s = schritt_finden(h, heute, &k.schluessel)?;
    if s.ausgang != "automatisch" {
        return Err(Fehler::Ungueltig(
            "Ein offener Vorschlag wird in „Zu erledigen“ beantwortet.".into(),
        ));
    }
    let betrag = betrag_eingabe(&k.betrag)?;
    let tag = datum_eingabe(&k.datum)?;
    let satz = match (s.aktion.as_str(), s.bezug_art.as_str()) {
        (DOKUMENTART, "dokument") => {
            let art = k
                .art
                .as_deref()
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .ok_or_else(|| Fehler::Ungueltig("Bitte eine Dokumentart wählen.".into()))?;
            dokumentart_korrigieren(h, s.bezug_id, art)?
        }
        (KAUF_ANLEGEN, art) => {
            let kauf = if art == "kauf" {
                s.bezug_id
            } else {
                besitz::kauf_zum_beleg(h, s.bezug_id)?
                    .ok_or_else(|| Fehler::Ungueltig("Den Gegenstand gibt es nicht mehr.".into()))?
            };
            let satz = kauf_korrigieren(h, heute, kauf, betrag, tag)?;
            if art == "dokument"
                && let Some(v) = vorschlag(h, KAUF_ANLEGEN, "dokument", s.bezug_id)?
            {
                let mut daten = v.daten.clone();
                if let Some(b) = betrag {
                    daten["preis"] = json!(b.als_cent());
                }
                if let Some(t) = tag {
                    daten["datum"] = json!(datum::iso(t));
                }
                vorschlag_speichern(
                    h,
                    heute,
                    KAUF_ANLEGEN,
                    ("dokument", s.bezug_id),
                    &daten,
                    v.sicherheit,
                    "angenommen",
                    None,
                )?;
            }
            satz
        }
        (BARGELD, "dokument") => bargeld_korrigieren(h, heute, s.bezug_id, betrag, tag)?,
        (FORDERUNG | BETRIEBSAUSGABE, "dokument") => {
            betrieb_korrigieren(h, heute, &s, betrag, tag, k.betrieb_id)?
        }
        _ => {
            return Err(Fehler::Ungueltig(
                "Hier lässt sich nichts korrigieren.".into(),
            ));
        }
    };
    if s.quelle == "ki" {
        schwellen::korrektur_melden(h, &s.aktion, &s.bezug_art, s.bezug_id)?;
    }
    h.protokollieren(Quelle::Hand, "korrektur", &satz)?;
    Ok(satz)
}

/// Dokumentart korrigieren: was aus der alten Art von selbst entstand, wird entfernt (wo das geht),
/// offene Rückfragen dazu erledigt; danach legt der Eingang das Dokument mit der neuen Art neu ab.
///
/// Einhängepunkt: nutzt `eingang::erneut_versuchen`. Die gewählte Art steht wie eine Antwort auf
/// die Rückfrage „Was ist das?“ im Stand des Dokuments (`art_gewaehlt`).
pub fn dokumentart_korrigieren(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    if !crate::eingang::DOKUMENTARTEN
        .iter()
        .any(|(k, _)| *k == art && *k != "unbekannt")
    {
        return Err(Fehler::Ungueltig("Diese Dokumentart gibt es nicht.".into()));
    }
    let alt = dokument_art(h, dokument_id)?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Dokument gibt es nicht mehr.".into()))?;
    if alt == art {
        return Err(Fehler::Ungueltig(
            "Das Dokument hat schon diese Art.".into(),
        ));
    }
    if hat_buchungen(h, dokument_id)? {
        return Err(Fehler::Ungueltig(
            "Aus diesem Dokument wurde schon gebucht. Gebuchte Kontoauszüge werden nicht über eine Korrektur gelöscht."
                .into(),
        ));
    }
    let schritt = h.schritt()?;
    let mut entfernt = Vec::new();
    // Was aus der alten Art von selbst entstand.
    if let Some(kauf) = besitz::kauf_zum_beleg(h, dokument_id)? {
        let k = besitz::kauf_laden(h, kauf)?;
        let quelle: String = h.conn.query_row(
            "SELECT quelle FROM kauf WHERE id = ?1",
            params![kauf],
            |r| r.get(0),
        )?;
        let belege: i64 = h.conn.query_row(
            "SELECT count(*) FROM kauf_beleg WHERE kauf_id = ?1",
            params![kauf],
            |r| r.get(0),
        )?;
        if matches!(quelle.as_str(), "automatik" | "ki") && kauf_hat_bezuege(h, kauf)?.is_none() {
            besitz::kauf_entfernen(h, kauf)?;
            entfernt.push(format!("Gegenstand „{}“", k.name));
        } else if belege > 1 || !matches!(quelle.as_str(), "automatik" | "ki") {
            // Von Hand angelegter Gegenstand: nur den Beleg lösen.
            h.conn.execute(
                "DELETE FROM kauf_beleg WHERE dokument_id = ?1",
                params![dokument_id],
            )?;
        }
    }
    if let Some(u) = bargeld_umsatz(h, dokument_id)? {
        bargeld_entfernen(h, u)?;
        entfernt.push("Bargeld-Buchung".into());
    }
    if let Some(r) = rechnung_zum_dokument(h, dokument_id)? {
        let rechnung = crate::betrieb::rechnungen::laden(h, r)?;
        let von_der_ki = [FORDERUNG, BETRIEBSAUSGABE]
            .iter()
            .map(|a| vorschlag(h, a, "dokument", dokument_id))
            .collect::<Ergebnis<Vec<_>>>()?
            .into_iter()
            .flatten()
            .any(|v| v.status != "abgelehnt");
        if rechnung.zahlungen.is_empty() && von_der_ki {
            crate::betrieb::rechnungen::loeschen(h, r)?;
            entfernt.push("Rechnung im Betrieb".into());
        }
    }
    // Die Vorschläge der KI zu diesem Dokument gelten für die alte Art – sie dürfen neu entstehen.
    h.conn.execute(
        "DELETE FROM ki_vorschlag WHERE bezug_art = 'dokument' AND bezug_id = ?1 AND aktion <> ?2",
        params![dokument_id, KONTOAUSZUG],
    )?;
    // Rückfragen der Bereiche zur alten Art (offen oder beantwortet) gelten nicht mehr: Sie dürfen
    // für die neue Art neu entstehen. Die Rückfragen des Eingangs selbst bleiben.
    h.conn.execute(
        "DELETE FROM aufgabe WHERE bezug_art = 'dokument' AND bezug_id = ?1 AND art NOT LIKE 'eingang.%'",
        params![dokument_id],
    )?;
    // Die neue Art gilt wie von Hand gewählt.
    let stand: Option<String> = h.conn.query_row(
        "SELECT ergebnis FROM dokument WHERE id = ?1",
        params![dokument_id],
        |r| r.get(0),
    )?;
    let mut stand: serde_json::Value = stand
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}));
    if !stand.is_object() {
        stand = json!({});
    }
    stand["art_gewaehlt"] = json!(art);
    h.conn.execute(
        "UPDATE dokument SET art = ?2, ergebnis = ?3 WHERE id = ?1",
        params![dokument_id, art, stand.to_string()],
    )?;
    schritt.commit()?;
    let v = crate::eingang::erneut_versuchen(h, dokument_id)?;
    Ok(format!(
        "Dokumentart von „{}“ auf „{}“ korrigiert{}. {}",
        art_klartext(&alt),
        art_klartext(art),
        if entfernt.is_empty() {
            String::new()
        } else {
            format!(" – entfernt: {}", entfernt.join(", "))
        },
        v.text
    )
    .trim()
    .to_string())
}

fn kauf_korrigieren(
    h: &Haushalt,
    heute: Tag,
    kauf: i64,
    betrag: Option<Cent>,
    tag: Option<Tag>,
) -> Ergebnis<String> {
    let k = besitz::kauf_laden(h, kauf)?;
    if betrag.is_none() && tag.is_none() {
        return Err(Fehler::Ungueltig("Bitte Betrag oder Datum ändern.".into()));
    }
    let neu_preis = betrag.or(k.preis);
    let neu_tag = tag.unwrap_or(k.kaufdatum);
    if k.lieferdatum.is_some_and(|l| l < neu_tag) {
        return Err(Fehler::Ungueltig(
            "Die Lieferung kann nicht vor dem Kauf liegen.".into(),
        ));
    }
    let geaendert = neu_preis != k.preis || neu_tag != k.kaufdatum;
    if !geaendert {
        return Err(Fehler::Ungueltig(
            "Das sind schon die eingetragenen Angaben.".into(),
        ));
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "UPDATE kauf SET preis_cent = ?2, kaufdatum = ?3 WHERE id = ?1",
        params![kauf, neu_preis.map(Cent::als_cent), datum::iso(neu_tag)],
    )?;
    // Abhängig: Eine von selbst verknüpfte Zahlung passt vielleicht nicht mehr – neu suchen.
    let quelle: Option<String> = h.conn.query_row(
        "SELECT zahlung_quelle FROM kauf WHERE id = ?1",
        params![kauf],
        |r| r.get(0),
    )?;
    let mut neu_gesucht = false;
    if k.zahlung == "verknuepft" && matches!(quelle.as_deref(), Some("automatik" | "ki")) {
        h.conn.execute(
            "UPDATE kauf SET zahlung = 'wartet', umsatz_id = NULL, zahlung_quelle = NULL WHERE id = ?1",
            params![kauf],
        )?;
        neu_gesucht = true;
    }
    let gefunden = if k.zahlung == "wartet" || neu_gesucht {
        besitz::zahlung_suchen(h, kauf, None)?
    } else {
        false
    };
    schritt.commit()?;
    besitz::aufgaben_aktualisieren(h, heute)?;
    Ok(format!(
        "Angaben zu „{}“ korrigiert ({}{}). {}",
        k.name,
        neu_preis.map(Cent::anzeigen).unwrap_or_default(),
        format_args!(", {}", datum::anzeigen(neu_tag)),
        match (neu_gesucht || k.zahlung == "wartet", gefunden) {
            (true, true) => "Die passende Zahlung ist verknüpft; Fristen neu berechnet.",
            (true, false) => "Die Zahlung wird neu gesucht; Fristen neu berechnet.",
            _ => "Fristen neu berechnet.",
        }
    ))
}

fn bargeld_korrigieren(
    h: &Haushalt,
    heute: Tag,
    dokument_id: i64,
    betrag: Option<Cent>,
    tag: Option<Tag>,
) -> Ergebnis<String> {
    let v = vorschlag(h, BARGELD, "dokument", dokument_id)?.ok_or_else(|| {
        Fehler::Ungueltig("Zu diesem Beleg gibt es keine Bargeld-Ausgabe.".into())
    })?;
    let u = bargeld_umsatz(h, dokument_id)?
        .ok_or_else(|| Fehler::Ungueltig("Die Buchung gibt es nicht mehr.".into()))?;
    let alt = kategorien::umsatz(h, u)?;
    let mut daten = v.daten.clone();
    if let Some(b) = betrag {
        daten["betrag"] = json!(b.als_cent());
    }
    if let Some(t) = tag {
        daten["datum"] = json!(datum::iso(t));
    }
    if daten == v.daten {
        return Err(Fehler::Ungueltig(
            "Das sind schon die eingetragenen Angaben.".into(),
        ));
    }
    // Die Kategorie bleibt, wie sie jetzt ist (auch wenn sie inzwischen von Hand gesetzt wurde).
    daten["kategorie_id"] = json!(alt.kategorie_id);
    let konto = daten["konto_id"].as_i64().unwrap_or(alt.konto_id);
    let schritt = h.schritt()?;
    bargeld_entfernen(h, u)?;
    let neu = super::belege::bargeld_buchen(h, dokument_id, konto, &daten)?;
    vorschlag_speichern(
        h,
        heute,
        BARGELD,
        ("dokument", dokument_id),
        &daten,
        v.sicherheit,
        "angenommen",
        None,
    )?;
    schritt.commit()?;
    let n = kategorien::umsatz(h, neu)?;
    Ok(format!(
        "Bargeld-Ausgabe korrigiert: jetzt {} am {} (neu gebucht, nichts doppelt).",
        n.betrag.betrag().anzeigen(),
        datum::anzeigen(n.datum)
    ))
}

fn betrieb_korrigieren(
    h: &Haushalt,
    heute: Tag,
    s: &Schritt,
    betrag: Option<Cent>,
    tag: Option<Tag>,
    betrieb: Option<i64>,
) -> Ergebnis<String> {
    let forderung = s.aktion == FORDERUNG;
    let v = vorschlag(h, &s.aktion, "dokument", s.bezug_id)?
        .ok_or_else(|| Fehler::Ungueltig("Dazu gibt es keinen Vorschlag mehr.".into()))?;
    if let Some(b) = betrieb
        && !super::betrieb::betriebe_lesen(h)?.iter().any(|x| x.id == b)
    {
        return Err(Fehler::Ungueltig("Diesen Betrieb gibt es nicht.".into()));
    }
    let mut daten = v.daten.clone();
    if let Some(b) = betrag {
        daten["brutto"] = json!(b.als_cent());
        // Netto und Steuer passen dann nicht mehr sicher: der Mensch ergänzt den Steuersatz.
        daten["netto"] = serde_json::Value::Null;
        daten["umsatzsteuer"] = serde_json::Value::Null;
    }
    if let Some(t) = tag {
        daten[if forderung { "rechnungsdatum" } else { "datum" }] = json!(datum::iso(t));
    }
    if let Some(b) = betrieb {
        daten["betrieb_id"] = json!(b);
    }
    if daten == v.daten {
        return Err(Fehler::Ungueltig(
            "Das sind schon die eingetragenen Angaben.".into(),
        ));
    }
    let schritt = h.schritt()?;
    if let Some(r) = rechnung_zum_dokument(h, s.bezug_id)? {
        let rechnung = crate::betrieb::rechnungen::laden(h, r)?;
        if !rechnung.zahlungen.is_empty() {
            return Err(Fehler::Ungueltig(
                "Dazu gibt es schon eine Zahlung – bitte unter Steuern › Betriebe ändern.".into(),
            ));
        }
        crate::betrieb::rechnungen::loeschen(h, r)?;
    }
    vorschlag_speichern(
        h,
        heute,
        &s.aktion,
        ("dokument", s.bezug_id),
        &daten,
        v.sicherheit,
        "angenommen",
        None,
    )?;
    let saetze = crate::betrieb::ki_uebernehmen(h)?;
    schritt.commit()?;
    let wort = if forderung {
        "Forderung"
    } else {
        "Betriebsausgabe"
    };
    Ok(if saetze.is_empty() {
        format!(
            "{wort} korrigiert. Übergeben wird sie, sobald Betrieb, Betrag und Datum vollständig sind."
        )
    } else {
        format!("{wort} korrigiert und neu übergeben: {}", saetze.join(" "))
    })
}
