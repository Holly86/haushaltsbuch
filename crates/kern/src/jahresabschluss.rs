//! Schritt 8 · J · Steuer-Jahresabschluss: eine geführte Prüfliste je Steuerjahr.
//!
//! **Keine zweite Rechnung.** Jeder Punkt liest seinen Stand aus dem Teil, dem die Sache gehört:
//! Steuermappe je Person ([`crate::steuermappe`]: Prüfliste und „Vielleicht steuerlich?“), Betriebe
//! ([`crate::betrieb`]: offene Buchungen, Prüffälle am Jahreswechsel, Anlagen, Steuerrücklage),
//! Belege und Fassungen aus der Übergabe an WISO ([`crate::uebergabe`]). Erwartete Bescheinigungen
//! folgen aus Verträgen (Art Versicherung oder Kredit, Planposten-Kategorie Spenden), Gehalts-
//! Planposten, Tagesgeldkonten, Versicherungsbeiträgen in den Buchungen und Bescheinigungen, die
//! jemand selbst (oder auf Vorschlag der KI) aufgenommen hat.
//!
//! Gespeichert wird nur, was das Programm nicht selbst sehen kann: ein Haken von Hand („liegt vor“,
//! „geprüft“, „abgegeben“, „nicht nötig“) und selbst aufgenommene Bescheinigungen (`schema/v34.sql`).
//!
//! **Keine Steuer.** Hier wird keine Steuer, keine Erstattung und keine Nachzahlung berechnet. Die
//! Abgabefrist kommt aus der Einstellung `steuermappe.abgabe_monate` (Standard: Ende Juli des
//! Folgejahres); fällt sie auf ein Wochenende oder einen Feiertag, gilt der nächste Werktag. Das
//! Programm gibt nichts ab – „abgegeben“ setzt ein Mensch.

pub mod ki;

use crate::aufgaben::{self, Bezug, NeueAufgabe};
use crate::betrieb::{self, anlagen, journal, ruecklage};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::rechnen::Kennzahl;
use crate::sperre::zeit_schreiben;
use crate::steuermappe::ansicht::{ArtWahl, PersonWahl, arten_wahl};
use crate::steuermappe::pruefen::{self, versicherer_gleich};
use crate::steuermappe::{self, FallEingabe};
use crate::suche::normalisieren;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen, uebergabe};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::{Duration, Month, OffsetDateTime, Weekday};

/// Erinnerung in „Zu erledigen“ an den Abschluss des Vorjahres.
pub const ART_ERINNERUNG: &str = "jahresabschluss.erinnerung";
/// Bezug der Erinnerung: `id` ist das Steuerjahr.
pub const BEZUG: &str = "jahresabschluss";
/// Einstellung: Ende des wievielten Monats nach Jahresende die Erklärung abgegeben sein soll.
pub const EINSTELLUNG_FRIST: &str = "steuermappe.abgabe_monate";
/// Ab diesem Monat des Folgejahres erinnert „Zu erledigen“ (dieselbe Einstellung wie die Steuermappe).
pub const EINSTELLUNG_ERINNERN: &str = "steuermappe.erinnern_ab_monat";

/// Stand eines Prüfpunkts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stand {
    /// Erledigt – vom Programm erkannt oder von Hand abgehakt.
    Erledigt,
    /// Es fehlt noch etwas.
    Offen,
    /// Noch nicht dran (das Jahr läuft noch, Bescheinigungen kommen erst im Folgejahr).
    Wartet,
    /// Gilt nicht (nichts da oder „nicht nötig“); zählt nicht mit.
    Entfaellt,
}

/// Sprung „→“ zu der Stelle, an der man den Punkt erledigt. Person und Jahr setzt die Oberfläche
/// vorher als Kontext der Kopfleiste, damit die Zielseite gleich richtig steht.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sprung {
    /// Beschriftung ohne Pfeil, z. B. „Zur Steuermappe“.
    pub text: String,
    pub seite: String,
    pub reiter: Option<String>,
    pub id: Option<i64>,
    pub person_id: Option<i64>,
    pub jahr: Option<i32>,
    /// Abschnitt der Zielseite, der offen sein und ins Bild rücken soll (z. B. „ruecklage“) –
    /// dort, wo man den Punkt erledigt (Review 4).
    pub abschnitt: Option<String>,
}

fn sprung(text: &str, seite: &str, reiter: Option<&str>, id: Option<i64>) -> Sprung {
    Sprung {
        text: text.into(),
        seite: seite.into(),
        reiter: reiter.map(Into::into),
        id,
        person_id: None,
        jahr: None,
        abschnitt: None,
    }
}

/// Ein Knopf am Punkt: `wert` geht an [`haken_setzen`] (`erledigt`, `nicht_noetig`, `zuruecknehmen`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Knopf {
    pub wert: String,
    pub text: String,
}

fn knopf(wert: &str, text: &str) -> Knopf {
    Knopf {
        wert: wert.into(),
        text: text.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Punkt {
    /// Eindeutig im Jahr, z. B. `mappe:1`, `betrieb:2:belege`, `bescheinigung:2026:…`.
    pub schluessel: String,
    pub titel: String,
    /// Ein Satz: was fehlt oder was erledigt ist.
    pub text: String,
    pub stand: Stand,
    /// Text der Pille, z. B. „3 Angaben fehlen“, „eingetroffen“.
    pub stand_text: String,
    /// Farbe der Pille: `gut`, `neutral`, `info` oder `achtung` (nur wenn die Frist drängt).
    pub ton: String,
    pub sprung: Option<Sprung>,
    pub knoepfe: Vec<Knopf>,
    /// Bescheinigung als Fall der Steuermappe erfassen (Formular vorausgefüllt).
    pub vorlage: Option<FallEingabe>,
    /// Zahl zum Punkt (z. B. „Fehlt in der Rücklage“) – dieselbe Kennzahl wie auf der Seite Betriebe.
    pub kennzahl: Option<Kennzahl>,
    /// Kleines Zeichen „KI“: Die KI hat diese Bescheinigung vorgeschlagen.
    pub von_der_ki: bool,
    /// Selbst aufgenommene Bescheinigung: Kennung zum Entfernen.
    pub eigene_id: Option<i64>,
}

impl Punkt {
    fn neu(schluessel: String, titel: String) -> Punkt {
        Punkt {
            schluessel,
            titel,
            text: String::new(),
            stand: Stand::Offen,
            stand_text: String::new(),
            ton: "neutral".into(),
            sprung: None,
            knoepfe: Vec::new(),
            vorlage: None,
            kennzahl: None,
            von_der_ki: false,
            eigene_id: None,
        }
    }

    fn zaehlt(&self) -> bool {
        self.stand != Stand::Entfaellt
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Gruppe {
    /// `mappen`, `betriebe`, `bescheinigungen`, `abgabe`.
    pub kennung: String,
    pub titel: String,
    /// Kurzzeile für den zugeklappten Abschnitt: „2 von 4 erledigt“.
    pub kurz: String,
    /// Offene (nicht erledigte, zählende) Punkte.
    pub offen: usize,
    pub punkte: Vec<Punkt>,
    /// Satz, wenn die Gruppe leer ist.
    pub leer: String,
}

/// Fortschritt: Anteil der erledigten unter den zählenden Punkten (abgerundet – 100 % erst, wenn
/// wirklich alles erledigt ist). Eine Anzahl, kein Geld.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fortschritt {
    /// Kennzahl-Name, z. B. `jahresabschluss:2026:fortschritt`.
    pub schluessel: String,
    pub prozent: u8,
    /// „31 %“
    pub text: String,
    /// „5 von 16 Punkten erledigt“
    pub unter: String,
    pub erledigt: usize,
    pub gesamt: usize,
}

/// Die Abgabefrist eines Steuerjahres.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Frist {
    /// Letzter Tag der Frist laut Einstellung.
    #[serde(skip)]
    pub regulaer: Tag,
    /// Nach Wochenende und Feiertag verschoben: der Tag, der gilt.
    #[serde(skip)]
    pub gilt: Tag,
    /// „Montag, 02.08.2027“
    pub text: String,
    /// „noch 245 Tage“, „heute“, „seit 3 Tagen vorbei“ oder „abgegeben“.
    pub unter: String,
    pub ton: String,
    /// „Der 31.07.2027 ist ein Samstag: Es reicht der nächste Werktag.“ – nur bei Verschiebung.
    pub hinweis: Option<String>,
    /// Woher die Frist kommt (Einstellung, keine Rechtsauskunft).
    pub erklaerung: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct JahresabschlussAnsicht {
    pub nur_lesen: bool,
    pub jahr: i32,
    pub jahre: Vec<i32>,
    /// „Stand 30.11.2026“
    pub stand: String,
    /// Das Jahr läuft noch: was das bedeutet (sichtbar, kein „?“).
    pub laufend: Option<String>,
    pub fortschritt: Fortschritt,
    pub frist: Frist,
    pub gruppen: Vec<Gruppe>,
    /// Die KI kann fehlende Bescheinigungen vorschlagen (an, Modell, Schlüssel).
    pub ki_bereit: bool,
    /// Für das Formular „Fall erfassen“ und „Bescheinigung ergänzen“.
    pub personen: Vec<PersonWahl>,
    pub arten: Vec<ArtWahl>,
    /// „Hier wird keine Steuer berechnet …“
    pub keine_steuer: String,
    /// Am Ende: „Übergabe an WISO erstellen →“.
    pub uebergabe: Sprung,
}

// ───────────────────────── Frist ─────────────────────────

fn zahl_einstellung(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    let standard = einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(0);
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .unwrap_or(standard))
}

/// Letzter Tag des `monate`-ten Monats nach dem Ende von `jahr` (7 → 31.07. des Folgejahres,
/// 14 → Ende Februar des übernächsten Jahres, auch im Schaltjahr richtig).
pub fn frist_regulaer(jahr: i32, monate: i64) -> Tag {
    let monate = monate.clamp(1, 48) as i32;
    let index = (jahr + 1) * 12 + (monate - 1);
    let j = index.div_euclid(12);
    let monat = Month::try_from((index.rem_euclid(12) + 1) as u8).expect("Monat 1–12");
    Tag::from_calendar_date(j, monat, monat.length(j)).expect("gültiger Tag")
}

/// Fällt der Tag auf Samstag, Sonntag oder einen Feiertag im Bundesland, gilt der nächste Werktag.
pub fn naechster_werktag(tag: Tag, bundesland: &str) -> Tag {
    let mut t = tag;
    while matches!(t.weekday(), Weekday::Saturday | Weekday::Sunday)
        || crate::plan::kalender::feiertag(t, bundesland).is_some()
    {
        t += Duration::days(1);
    }
    t
}

fn tage_text(n: i64) -> String {
    if n == 1 {
        "1 Tag".into()
    } else {
        format!("{n} Tage")
    }
}

/// Abgabefrist für das Steuerjahr `jahr` laut Einstellung.
pub fn frist(h: &Haushalt, jahr: i32, heute: Tag, abgegeben: bool) -> Ergebnis<Frist> {
    let monate = zahl_einstellung(h, EINSTELLUNG_FRIST)?;
    let bundesland = einstellungen::lesen(h, "kalender.bundesland")?;
    let regulaer = frist_regulaer(jahr, monate);
    let gilt = naechster_werktag(regulaer, &bundesland);
    let hinweis = (gilt != regulaer).then(|| {
        let grund = crate::plan::kalender::feiertag(regulaer, &bundesland)
            .map(|f| format!("ein Feiertag ({f})"))
            .unwrap_or_else(|| format!("ein {}", crate::ansicht::wochentag(regulaer)));
        format!(
            "Der {} ist {grund}: Es reicht der nächste Werktag.",
            datum::anzeigen(regulaer)
        )
    });
    let rest = (gilt - heute).whole_days();
    let (unter, ton) = if abgegeben {
        ("als abgegeben vermerkt".to_string(), "gut")
    } else if rest > 30 {
        (format!("noch {}", tage_text(rest)), "neutral")
    } else if rest > 0 {
        (format!("noch {}", tage_text(rest)), "achtung")
    } else if rest == 0 {
        ("heute".to_string(), "achtung")
    } else {
        let seit = if rest == -1 {
            "1 Tag".to_string()
        } else {
            format!("{} Tagen", -rest)
        };
        (format!("seit {seit} vorbei"), "achtung")
    };
    Ok(Frist {
        regulaer,
        gilt,
        text: format!(
            "{}, {}",
            crate::ansicht::wochentag(gilt),
            datum::anzeigen(gilt)
        ),
        unter,
        ton: ton.into(),
        hinweis,
        erklaerung: format!(
            "Eingestellt: Ende des {monate}. Monats nach Jahresende (System › Berechnung › Steuern und Betriebe). Mit Steuerberatung gilt meist eine längere Frist – bitte selbst prüfen. Das Programm gibt keine Steuerberatung und übermittelt nichts."
        ),
    })
}

// ───────────────────────── Haken ─────────────────────────

/// Gespeicherter Haken eines Punkts: `erledigt` oder `nicht_noetig`.
fn haken(h: &Haushalt, jahr: i32, schluessel: &str) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row(
            "SELECT wert FROM jahresabschluss_haken WHERE jahr = ?1 AND schluessel = ?2",
            params![jahr, schluessel],
            |r| r.get(0),
        )
        .optional()?)
}

/// Schlüssel der Steuermappe für „Bescheinigung erwartet“ eines Versicherers.
fn mappe_schluessel(jahr: i32, name: &str) -> String {
    format!("bescheinigung:{jahr}:{}", normalisieren(name.trim()))
}

/// Setzt oder nimmt einen Haken: `erledigt`, `nicht_noetig` oder `zuruecknehmen`.
/// Bei Versicherungen gilt „nicht nötig“ auch in der Steuermappe (ein Vorgang, ein Status).
pub fn haken_setzen(h: &Haushalt, jahr: i32, schluessel: &str, wert: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    if schluessel.trim().is_empty() || !(1990..=2100).contains(&jahr) {
        return Err(Fehler::Ungueltig("Diesen Punkt gibt es nicht.".into()));
    }
    let schritt = h.schritt()?;
    match wert {
        "erledigt" | "nicht_noetig" => {
            h.conn.execute(
                "INSERT INTO jahresabschluss_haken(jahr, schluessel, wert, gesetzt) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(jahr, schluessel) DO UPDATE SET wert = excluded.wert, gesetzt = excluded.gesetzt",
                params![jahr, schluessel, wert, zeit_schreiben(OffsetDateTime::now_utc())],
            )?;
            if wert == "nicht_noetig" && schluessel.starts_with("bescheinigung:") {
                h.conn.execute(
                    "INSERT OR IGNORE INTO steuer_entscheidung(schluessel, erstellt) VALUES (?1, ?2)",
                    params![schluessel, zeit_schreiben(OffsetDateTime::now_utc())],
                )?;
            }
        }
        "zuruecknehmen" => {
            h.conn.execute(
                "DELETE FROM jahresabschluss_haken WHERE jahr = ?1 AND schluessel = ?2",
                params![jahr, schluessel],
            )?;
            if schluessel.starts_with("bescheinigung:") {
                h.conn.execute(
                    "DELETE FROM steuer_entscheidung WHERE schluessel = ?1",
                    params![schluessel],
                )?;
            }
        }
        _ => return Err(Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into())),
    }
    h.protokollieren(
        Quelle::Hand,
        "jahresabschluss",
        &format!(
            "Jahresabschluss {jahr}: {}",
            match wert {
                "erledigt" => "Punkt abgehakt",
                "nicht_noetig" => "Punkt als „nicht nötig“ vermerkt",
                _ => "Haken zurückgenommen",
            }
        ),
    )?;
    schritt.commit()
}

// ───────────────────────── Eigene Bescheinigungen ─────────────────────────

/// Eine Bescheinigung, die jemand selbst (oder auf Vorschlag der KI) in die Liste aufnimmt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BescheinigungEingabe {
    pub jahr: i32,
    pub person_id: Option<i64>,
    /// „Jahresbescheinigung der Kita“
    pub titel: String,
    pub aussteller: String,
    pub grund: String,
    /// `hand` oder `ki`.
    pub quelle: String,
}

pub fn bescheinigung_aufnehmen(h: &Haushalt, e: &BescheinigungEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let titel = e.titel.trim();
    if titel.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte angeben, welche Bescheinigung erwartet wird.".into(),
        ));
    }
    if titel.chars().count() > 120 || e.aussteller.chars().count() > 120 {
        return Err(Fehler::Ungueltig("Der Text ist zu lang.".into()));
    }
    if !(1990..=2100).contains(&e.jahr) {
        return Err(Fehler::Ungueltig("Dieses Jahr gibt es nicht.".into()));
    }
    if let Some(p) = e.person_id {
        steuermappe::person_name(h, p)?;
    }
    let quelle = if e.quelle == "ki" { "ki" } else { "hand" };
    h.conn.execute(
        "INSERT INTO jahresabschluss_bescheinigung(jahr, person_id, titel, aussteller, grund, quelle, erstellt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            e.jahr,
            e.person_id,
            titel,
            e.aussteller.trim(),
            e.grund.trim(),
            quelle,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    h.protokollieren(
        if quelle == "ki" {
            Quelle::Ki
        } else {
            Quelle::Hand
        },
        "jahresabschluss",
        &format!(
            "Jahresabschluss {}: erwartete Bescheinigung „{titel}“ aufgenommen",
            e.jahr
        ),
    )?;
    Ok(id)
}

pub fn bescheinigung_entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let jahr: Option<i32> = h
        .conn
        .query_row(
            "SELECT jahr FROM jahresabschluss_bescheinigung WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(jahr) = jahr else {
        return Err(Fehler::Ungueltig(
            "Diese Bescheinigung gibt es nicht.".into(),
        ));
    };
    let schritt = h.schritt()?;
    h.conn.execute(
        "DELETE FROM jahresabschluss_bescheinigung WHERE id = ?1",
        params![id],
    )?;
    h.conn.execute(
        "DELETE FROM jahresabschluss_haken WHERE jahr = ?1 AND schluessel = ?2",
        params![jahr, format!("eigen:{id}")],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "jahresabschluss",
        &format!("Jahresabschluss {jahr}: erwartete Bescheinigung entfernt"),
    )?;
    schritt.commit()
}

// ───────────────────────── Erwartete Bescheinigungen ─────────────────────────

/// Eine Bescheinigung, die für das Jahr erwartet wird – noch ohne Stand.
#[derive(Clone, Debug)]
pub(crate) struct Erwartet {
    pub schluessel: String,
    /// „Beitragsbescheinigung 2026“
    pub titel: String,
    pub aussteller: String,
    /// Woher die Erwartung kommt: „Vertrag Kfz-Versicherung“, „Tagesgeld“ …
    pub woher: String,
    pub person_id: Option<i64>,
    /// Art des Falls in der Steuermappe, an dem man sie als eingetroffen erkennt.
    pub fall_art: Option<&'static str>,
    /// Zusatz im Satz, z. B. wann sie nötig ist.
    pub hinweis: String,
    pub sprung: Option<Sprung>,
    pub eigene_id: Option<i64>,
    pub von_der_ki: bool,
}

fn person_zum_besitzer(h: &Haushalt, besitzer: &str) -> Ergebnis<Option<i64>> {
    Ok(steuermappe::personen(h)?
        .into_iter()
        .find(|p| normalisieren(&p.name) == normalisieren(besitzer))
        .map(|p| p.id))
}

fn grenzen(jahr: i32) -> (String, String) {
    (format!("{jahr}-01-01"), format!("{jahr}-12-31"))
}

/// Alle erwarteten Bescheinigungen eines Jahres (ohne Fälle, die einfach da sind).
pub(crate) fn erwartete(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<Vec<Erwartet>> {
    let (von, bis) = grenzen(jahr);
    let mut liste: Vec<Erwartet> = Vec::new();

    // Verträge, die im Jahr liefen.
    let mut stmt = h.conn.prepare(
        "SELECT v.id, v.art, v.name, v.anbieter, k.besitzer, COALESCE(kat.kennung, '')
         FROM vertrag v JOIN konto k ON k.id = v.konto_id
         LEFT JOIN planposten p ON p.id = v.planposten_id
         LEFT JOIN kategorie kat ON kat.id = p.kategorie_id
         WHERE v.erste_faelligkeit <= ?2
           AND (v.beendet_zum IS NULL OR v.beendet_zum >= ?1)
           AND (v.letzte_faelligkeit IS NULL OR v.letzte_faelligkeit >= ?1)
         ORDER BY v.id",
    )?;
    let vertraege: Vec<(i64, String, String, String, String, String)> = stmt
        .query_map(params![von, bis], |r| {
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
    for (id, art, name, anbieter, besitzer, kennung) in vertraege {
        let aussteller = if anbieter.trim().is_empty() {
            name.clone()
        } else {
            anbieter.trim().to_string()
        };
        let person_id = person_zum_besitzer(h, &besitzer)?;
        let vertrag_sprung = Some(sprung("Vertrag ansehen", "vertraege", None, Some(id)));
        let spende = kennung == "sonstiges.spenden" || kennung.starts_with("sonstiges.spenden.");
        match art.as_str() {
            "versicherung" => liste.push(Erwartet {
                schluessel: mappe_schluessel(jahr, &aussteller),
                titel: format!("Beitragsbescheinigung {jahr}"),
                aussteller,
                woher: format!("Vertrag {name}"),
                person_id,
                fall_art: Some("versicherung"),
                hinweis: "Ob die Beiträge steuerlich zählen, hängt von der Versicherung ab – wenn nicht: „Nicht nötig“.".into(),
                sprung: vertrag_sprung,
                eigene_id: None,
                von_der_ki: false,
            }),
            "kredit" => liste.push(Erwartet {
                schluessel: format!("vertrag:{id}"),
                titel: format!("Zinsbescheinigung {jahr}"),
                aussteller,
                woher: format!("Vertrag {name}"),
                person_id,
                fall_art: None,
                hinweis: "Nur nötig, wenn der Kredit zum Beispiel für eine vermietete Wohnung oder einen Betrieb ist – sonst „Nicht nötig“.".into(),
                sprung: vertrag_sprung,
                eigene_id: None,
                von_der_ki: false,
            }),
            _ if spende => liste.push(Erwartet {
                schluessel: format!("vertrag:{id}"),
                titel: format!("Zuwendungsbestätigung {jahr}"),
                aussteller,
                woher: format!("Vertrag {name}"),
                person_id,
                fall_art: Some("spende"),
                hinweis: "Für Spenden und Mitgliedsbeiträge an gemeinnützige Vereine.".into(),
                sprung: vertrag_sprung,
                eigene_id: None,
                von_der_ki: false,
            }),
            _ => {}
        }
    }

    // Versicherungsbeiträge in den Buchungen ohne Vertrag (aus der Prüfliste der Steuermappe).
    for p in steuermappe::personen(h)? {
        for punkt in pruefen::pruefliste(h, p.id, jahr, heute)? {
            let Some(vorlage) = punkt.vorlage.filter(|_| punkt.art == "bescheinigung") else {
                continue;
            };
            let name = vorlage.aussteller.clone();
            if let Some(da) = liste.iter_mut().find(|e| {
                e.fall_art == Some("versicherung") && versicherer_gleich(&e.aussteller, &name)
            }) {
                // Derselbe Versicherer erscheint bei mehreren Personen (Gemeinschaftskonto).
                if da.person_id != Some(p.id) && da.woher.starts_with("Buchungen") {
                    da.person_id = None;
                }
                continue;
            }
            liste.push(Erwartet {
                schluessel: punkt.schluessel.clone(),
                titel: format!("Beitragsbescheinigung {jahr}"),
                aussteller: name,
                woher: "Buchungen in der Kategorie Versicherungen".into(),
                person_id: Some(p.id),
                fall_art: Some("versicherung"),
                hinweis: "Ob die Beiträge steuerlich zählen, hängt von der Versicherung ab – wenn nicht: „Nicht nötig“.".into(),
                sprung: None,
                eigene_id: None,
                von_der_ki: false,
            });
        }
    }

    // Gehalt laut Plan → Lohnsteuerbescheinigung des Arbeitgebers.
    let mut stmt = h.conn.prepare(
        "SELECT id, name, suchtext, person_id FROM planposten
         WHERE gehalt = 1 AND richtung = 'einnahme' AND ab <= ?2 AND (bis IS NULL OR bis >= ?1)
         ORDER BY id",
    )?;
    let gehaelter: Vec<(i64, String, String, Option<i64>)> = stmt
        .query_map(params![von, bis], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    for (id, name, suchtext, person_id) in gehaelter {
        liste.push(Erwartet {
            schluessel: format!("lohn:{id}"),
            titel: format!("Lohnsteuerbescheinigung {jahr}"),
            aussteller: if suchtext.trim().is_empty() {
                String::new()
            } else {
                suchtext.trim().to_string()
            },
            woher: format!("Planposten {name}"),
            person_id,
            fall_art: None,
            hinweis: "Kommt vom Arbeitgeber, meist bis Ende Februar.".into(),
            sprung: Some(sprung("Zum Plan", "plan", Some("monatsblatt"), None)),
            eigene_id: None,
            von_der_ki: false,
        });
    }

    // Tagesgeld → Jahressteuerbescheinigung der Bank.
    let mut stmt = h.conn.prepare(
        "SELECT id, name, bank, besitzer FROM konto
         WHERE art = 'tagesgeld' AND aktiv = 1 AND anfangsdatum <= ?1 ORDER BY sortierung, id",
    )?;
    let konten: Vec<(i64, String, String, String)> = stmt
        .query_map(params![bis], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    for (id, name, bank, besitzer) in konten {
        liste.push(Erwartet {
            schluessel: format!("konto:{id}"),
            titel: format!("Jahressteuerbescheinigung {jahr}"),
            aussteller: if bank.trim().is_empty() {
                name.clone()
            } else {
                bank.trim().to_string()
            },
            woher: format!("Konto {name}"),
            person_id: person_zum_besitzer(h, &besitzer)?,
            fall_art: None,
            hinweis: "Für Zinsen und andere Kapitalerträge. Nur nötig, wenn sie in die Erklärung gehören – sonst „Nicht nötig“.".into(),
            sprung: Some(sprung("Konto ansehen", "geld", Some("konten"), Some(id))),
            eigene_id: None,
            von_der_ki: false,
        });
    }

    // Selbst oder auf Vorschlag der KI aufgenommen.
    let mut stmt = h.conn.prepare(
        "SELECT id, person_id, titel, aussteller, grund, quelle FROM jahresabschluss_bescheinigung
         WHERE jahr = ?1 ORDER BY id",
    )?;
    let eigene: Vec<(i64, Option<i64>, String, String, String, String)> = stmt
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
    for (id, person_id, titel, aussteller, grund, quelle) in eigene {
        liste.push(Erwartet {
            schluessel: format!("eigen:{id}"),
            titel,
            aussteller,
            woher: if quelle == "ki" {
                "von der KI vorgeschlagen".into()
            } else {
                "selbst ergänzt".into()
            },
            person_id,
            fall_art: None,
            hinweis: grund,
            sprung: None,
            eigene_id: Some(id),
            von_der_ki: quelle == "ki",
        });
    }
    Ok(liste)
}

// ───────────────────────── Ansicht ─────────────────────────

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Jahre zur Auswahl: das laufende und das Vorjahr immer, dazu jedes Jahr mit Fällen, Journal,
/// Fassungen oder eigenen Angaben – neuestes zuerst, nichts in der Zukunft.
pub fn jahre(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<i32>> {
    let mut liste = vec![heute.year(), heute.year() - 1];
    let mut stmt = h.conn.prepare(
        "SELECT jahr FROM steuer_fall UNION SELECT jahr FROM betrieb_posten
         UNION SELECT jahr FROM uebergabe_fassung UNION SELECT jahr FROM jahresabschluss_haken
         UNION SELECT jahr FROM jahresabschluss_bescheinigung",
    )?;
    for j in stmt.query_map([], |r| r.get::<_, i32>(0))? {
        liste.push(j?);
    }
    liste.retain(|j| *j <= heute.year());
    liste.sort_unstable_by(|a, b| b.cmp(a));
    liste.dedup();
    Ok(liste)
}

/// Welches Jahr ohne Wahl gilt: das Vorjahr, solange seine Frist läuft und „Zu erledigen“ schon
/// daran erinnert (ab dem eingestellten Monat), sonst das laufende Jahr.
pub fn standardjahr(h: &Haushalt, heute: Tag) -> Ergebnis<i32> {
    let vorjahr = heute.year() - 1;
    let ab_monat = zahl_einstellung(h, EINSTELLUNG_ERINNERN)?.clamp(1, 12);
    let f = frist(h, vorjahr, heute, false)?;
    Ok(
        if i64::from(heute.month() as u8) >= ab_monat && heute <= f.gilt {
            vorjahr
        } else {
            heute.year()
        },
    )
}

/// Wird der Punkt von selbst nicht erledigt, kann ein Haken ihn erledigen oder ausnehmen.
fn haken_anwenden(p: &mut Punkt, wert: Option<&str>, erledigt_text: &str) {
    match wert {
        Some("erledigt") => {
            p.stand = Stand::Erledigt;
            p.stand_text = erledigt_text.into();
            p.ton = "gut".into();
            p.knoepfe = vec![knopf("zuruecknehmen", "Haken zurücknehmen")];
        }
        Some("nicht_noetig") => {
            p.stand = Stand::Entfaellt;
            p.stand_text = "nicht nötig".into();
            p.ton = "neutral".into();
            p.knoepfe = vec![knopf("zuruecknehmen", "Wieder aufnehmen")];
        }
        _ => {}
    }
}

fn mappen(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<Vec<Punkt>> {
    let mut punkte = Vec::new();
    for p in steuermappe::personen(h)? {
        let faelle = steuermappe::faelle(h, p.id, jahr)?;
        let fehlend: Vec<_> = pruefen::pruefliste(h, p.id, jahr, heute)?
            .into_iter()
            .filter(|x| x.ton == "achtung" && x.art != "bescheinigung")
            .collect();
        let mut zur_mappe = sprung("Zur Steuermappe", "steuern", Some("steuermappe"), None);
        zur_mappe.person_id = Some(p.id);
        zur_mappe.jahr = Some(jahr);

        let schluessel = format!("mappe:{}", p.id);
        let mut punkt = Punkt::neu(schluessel.clone(), format!("Steuermappe {}", p.name));
        punkt.sprung = Some(zur_mappe.clone());
        if !fehlend.is_empty() {
            punkt.stand_text = if fehlend.len() == 1 {
                "1 Angabe fehlt".into()
            } else {
                format!("{} Angaben fehlen", fehlend.len())
            };
            let beispiele: Vec<String> = fehlend.iter().take(3).map(|x| x.text.clone()).collect();
            punkt.text = beispiele.join(" ");
            if fehlend.len() > 3 {
                punkt
                    .text
                    .push_str(&format!(" Dazu {} weitere.", fehlend.len() - 3));
            }
        } else if faelle.is_empty() {
            punkt.stand_text = "noch leer".into();
            punkt.text = format!(
                "Für {jahr} steht noch nichts in der Mappe von {}. Fällt nichts an, „Nichts zu erfassen“ wählen.",
                p.name
            );
            punkt.knoepfe = vec![knopf("erledigt", "Nichts zu erfassen")];
            haken_anwenden(
                &mut punkt,
                haken(h, jahr, &schluessel)?.as_deref(),
                "nichts zu erfassen",
            );
        } else {
            punkt.stand = Stand::Erledigt;
            punkt.stand_text = format!("{} vollständig", mehrzahl(faelle.len(), "Fall", "Fälle"));
            punkt.ton = "gut".into();
            punkt.text = "Zu jedem Fall sind Datum, Betrag, Beleg und Zahlung angegeben.".into();
        }
        punkte.push(punkt);

        let vorschlaege = pruefen::vorschlaege(h, p.id, jahr)?;
        let mut punkt = Punkt::neu(
            format!("vorschlaege:{}", p.id),
            format!("„Vielleicht steuerlich?“ · {}", p.name),
        );
        punkt.sprung = Some(Sprung {
            text: "Vorschläge ansehen".into(),
            ..zur_mappe
        });
        if vorschlaege.is_empty() {
            punkt.stand = Stand::Erledigt;
            punkt.stand_text = "alles entschieden".into();
            punkt.ton = "gut".into();
            punkt.text =
                "Keine Buchung wartet auf die Entscheidung „übernehmen“ oder „nicht steuerlich“."
                    .into();
        } else {
            punkt.stand_text = format!(
                "{} offen",
                mehrzahl(vorschlaege.len(), "Buchung", "Buchungen")
            );
            punkt.text = format!(
                "{} könnten steuerlich zählen (z. B. {}). Übernehmen oder als „nicht steuerlich“ vermerken.",
                mehrzahl(vorschlaege.len(), "Buchung", "Buchungen"),
                vorschlaege[0].art.name
            );
        }
        punkte.push(punkt);
    }
    Ok(punkte)
}

fn betriebe(h: &Haushalt, jahr: i32, heute: Tag, paket: &uebergabe::Paket) -> Ergebnis<Vec<Punkt>> {
    let mut punkte = Vec::new();
    for b in betrieb::alle(h)? {
        if !betrieb::ansicht::jahre(h, &b, heute)?.contains(&jahr) {
            continue;
        }
        if !b.aktiv && journal::posten(h, b.id, jahr)?.is_empty() {
            continue;
        }
        let mut zum_betrieb = sprung("Zum Betrieb", "steuern", Some("betriebe"), Some(b.id));
        zum_betrieb.jahr = Some(jahr);
        let wj = b.wj_text(jahr);

        // Buchungen zugeordnet, Jahreswechsel geprüft.
        let offene = journal::offene_buchungen(h, &b, jahr)?.len();
        let pruef = journal::euer(h, &b, jahr)?.pruefaelle;
        let mut p = Punkt::neu(
            format!("betrieb:{}:buchungen", b.id),
            format!("{} · Buchungen zugeordnet", b.name),
        );
        p.sprung = Some(zum_betrieb.clone());
        if offene == 0 && pruef == 0 {
            p.stand = Stand::Erledigt;
            p.stand_text = "alles zugeordnet".into();
            p.ton = "gut".into();
            p.text = format!("Keine offene Buchung auf dem Betriebskonto ({wj}).");
        } else {
            let mut teile = Vec::new();
            if offene > 0 {
                teile.push(format!(
                    "{} nicht zugeordnet",
                    mehrzahl(offene, "Buchung", "Buchungen")
                ));
            }
            if pruef > 0 {
                teile.push(format!(
                    "{} am Jahreswechsel zu prüfen",
                    mehrzahl(pruef, "Zahlung", "Zahlungen")
                ));
            }
            p.stand_text = mehrzahl(offene + pruef, "Punkt offen", "Punkte offen");
            p.text = format!("{} ({wj}).", teile.join(", "));
        }
        punkte.push(p);

        // Belege zu den Posten der EÜR (dieselbe Liste wie für die WISO-Steuer-Box).
        let belege: Vec<&uebergabe::BoxBeleg> = paket
            .abschnitte
            .iter()
            .filter(|a| a.betrieb_id == Some(b.id))
            .flat_map(|a| a.posten.iter())
            .flat_map(|x| x.belege.iter())
            .collect();
        let mut wozu: Vec<&str> = belege.iter().map(|x| x.wozu.as_str()).collect();
        wozu.sort_unstable();
        wozu.dedup();
        let mut fehlt: Vec<&str> = belege
            .iter()
            .filter(|x| x.art == "fehlt")
            .map(|x| x.wozu.as_str())
            .collect();
        fehlt.sort_unstable();
        fehlt.dedup();
        let mut p = Punkt::neu(
            format!("betrieb:{}:belege", b.id),
            format!("{} · Belege", b.name),
        );
        p.sprung = Some(Sprung {
            text: "Zum Journal".into(),
            abschnitt: Some("journal".into()),
            ..zum_betrieb.clone()
        });
        if wozu.is_empty() {
            p.stand = Stand::Entfaellt;
            p.stand_text = "keine Posten".into();
            p.text = format!("Für {wj} zählt noch nichts in der EÜR.");
        } else if fehlt.is_empty() {
            p.stand = Stand::Erledigt;
            p.stand_text = format!("{} da", mehrzahl(wozu.len(), "Beleg", "Belege"));
            p.ton = "gut".into();
            p.text = "Zu jedem Posten der EÜR gibt es einen Beleg.".into();
        } else {
            p.stand_text = if fehlt.len() == 1 {
                "1 Beleg fehlt".into()
            } else {
                format!("{} Belege fehlen", fehlt.len())
            };
            let beispiele: Vec<&str> = fehlt.iter().take(3).copied().collect();
            p.text = format!(
                "Ohne Beleg: {}{}. Im Journal anhängen.",
                beispiele.join("; "),
                if fehlt.len() > 3 {
                    format!(" und {} weitere", fehlt.len() - 3)
                } else {
                    String::new()
                }
            );
        }
        punkte.push(p);

        // Anlagen und Abschreibung.
        let im_jahr: Vec<anlagen::Anlage> = anlagen::alle(h, b.id)?
            .into_iter()
            .filter(|a| a.gehoert_ins_jahr(&b, jahr))
            .collect();
        let schluessel = format!("betrieb:{}:anlagen", b.id);
        let mut p = Punkt::neu(
            schluessel.clone(),
            format!("{} · Anlagen und Abschreibung", b.name),
        );
        p.sprung = Some(Sprung {
            text: "Zu den Anlagen".into(),
            abschnitt: Some("anlagen".into()),
            ..zum_betrieb.clone()
        });
        let ohne_beleg: Vec<&str> = im_jahr
            .iter()
            .filter(|a| a.dokument_id.is_none())
            .map(|a| a.name.as_str())
            .collect();
        if im_jahr.is_empty() {
            p.stand = Stand::Entfaellt;
            p.stand_text = "keine Anlagen".into();
            p.text = format!("In {wj} wird keine Anlage abgeschrieben.");
        } else if !ohne_beleg.is_empty() {
            p.stand_text = if ohne_beleg.len() == 1 {
                "1 Anlage ohne Beleg".into()
            } else {
                format!("{} Anlagen ohne Beleg", ohne_beleg.len())
            };
            p.text = format!(
                "Ohne Kaufbeleg: {}. Den Beleg an der Anlage anhängen.",
                ohne_beleg.join(", ")
            );
        } else {
            p.stand_text = "prüfen".into();
            p.text = format!(
                "{} im Anlagenverzeichnis. Kaufdatum, Kosten und Nutzungsdauer ansehen und abhaken.",
                mehrzahl(im_jahr.len(), "Anlage", "Anlagen")
            );
            p.knoepfe = vec![knopf("erledigt", "Geprüft")];
            haken_anwenden(&mut p, haken(h, jahr, &schluessel)?.as_deref(), "geprüft");
        }
        punkte.push(p);

        // Steuerrücklage (Stand heute).
        let stand = ruecklage::stand(h, &b, heute)?;
        let mut p = Punkt::neu(
            format!("betrieb:{}:ruecklage", b.id),
            format!("{} · Steuerrücklage", b.name),
        );
        p.sprung = Some(Sprung {
            text: "Zur Steuerrücklage".into(),
            abschnitt: Some("ruecklage".into()),
            ..zum_betrieb
        });
        if stand.offen.betrag.cent == 0 {
            p.stand = Stand::Erledigt;
            p.stand_text = "nichts offen".into();
            p.ton = "gut".into();
            p.text = "Keine offenen Steuern eingetragen. Kommt ein Bescheid mit Nachzahlung, dort eintragen.".into();
        } else if stand.fehlt.betrag.cent == 0 {
            p.stand = Stand::Erledigt;
            p.stand_text = "gedeckt".into();
            p.ton = "gut".into();
            p.text = "Die eingetragenen Steuern sind in der Rücklage reserviert.".into();
        } else {
            p.stand_text = "Rücklage reicht nicht".into();
            p.text = "Für eingetragene Steuern ist nicht genug zurückgelegt (Stand heute). Das ist keine Steuerberechnung – es zählen nur eingetragene Beträge.".into();
            p.kennzahl = Some(stand.fehlt.clone());
        }
        punkte.push(p);
    }
    Ok(punkte)
}

fn bescheinigungen(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<Vec<Punkt>> {
    let personen = steuermappe::personen(h)?;
    let name_von = |id: Option<i64>| -> String {
        id.and_then(|i| personen.iter().find(|p| p.id == i))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "gemeinsam".into())
    };
    // Alle Fälle des Jahres mit einer Art, die eine Bescheinigung braucht.
    let mut faelle = Vec::new();
    for p in &personen {
        for f in steuermappe::faelle(h, p.id, jahr)? {
            if f.art().bescheinigung {
                faelle.push(f);
            }
        }
    }
    let mut benutzt: Vec<i64> = Vec::new();
    let laufend = jahr >= heute.year();
    let mut punkte = Vec::new();
    for e in erwartete(h, jahr, heute)? {
        let mut p = Punkt::neu(
            e.schluessel.clone(),
            if e.aussteller.is_empty() {
                e.titel.clone()
            } else {
                format!("{} · {}", e.titel, e.aussteller)
            },
        );
        p.von_der_ki = e.von_der_ki;
        p.eigene_id = e.eigene_id;
        let fuer = e
            .person_id
            .and_then(|i| personen.iter().find(|p| p.id == i))
            .map(|p| format!("für {}", p.name))
            .unwrap_or_else(|| "gemeinsam".to_string());
        let eingetroffen = e.fall_art.and_then(|art| {
            faelle.iter().find(|f| {
                f.art == art
                    && !benutzt.contains(&f.id)
                    && versicherer_gleich(&f.aussteller, &e.aussteller)
            })
        });
        if let Some(f) = eingetroffen {
            benutzt.push(f.id);
            p.stand = Stand::Erledigt;
            p.stand_text = "eingetroffen".into();
            p.ton = "gut".into();
            p.text = format!(
                "{} · {} · in der Mappe von {}.",
                e.woher,
                f.titel(),
                name_von(Some(f.person_id))
            );
            p.sprung = Some(sprung(
                "Fall ansehen",
                "steuern",
                Some("steuermappe"),
                Some(f.id),
            ));
            punkte.push(p);
            continue;
        }
        p.text = format!("{} · {fuer}. {}", e.woher, e.hinweis)
            .trim()
            .to_string();
        p.sprung = e.sprung.clone();
        if laufend {
            p.stand = Stand::Wartet;
            p.stand_text = format!("erwartet Anfang {}", jahr + 1);
        } else {
            p.stand_text = "fehlt noch".into();
        }
        let mut knoepfe = Vec::new();
        if let Some(art) = e.fall_art {
            p.vorlage = Some(FallEingabe {
                person_id: e
                    .person_id
                    .or_else(|| personen.first().map(|x| x.id))
                    .unwrap_or_default(),
                jahr: jahr.to_string(),
                art: art.into(),
                aussteller: e.aussteller.clone(),
                beschreibung: e.titel.clone(),
                zahlung: "ohne".into(),
                ..Default::default()
            });
        } else {
            knoepfe.push(knopf("erledigt", "Liegt vor"));
        }
        knoepfe.push(knopf("nicht_noetig", "Nicht nötig"));
        p.knoepfe = knoepfe;
        let mut wert = haken(h, jahr, &e.schluessel)?;
        if wert.is_none()
            && e.schluessel.starts_with("bescheinigung:")
            && steuer_entschieden(h, &e.schluessel)?
        {
            wert = Some("nicht_noetig".into());
        }
        haken_anwenden(&mut p, wert.as_deref(), "liegt vor");
        punkte.push(p);
    }
    // Fälle mit Bescheinigung, die zu keiner Erwartung passten: eingetroffen.
    for f in faelle.iter().filter(|f| !benutzt.contains(&f.id)) {
        let mut p = Punkt::neu(
            format!("fall:{}", f.id),
            format!("{} · {}", f.art().name, f.titel()),
        );
        p.stand = Stand::Erledigt;
        p.stand_text = "eingetroffen".into();
        p.ton = "gut".into();
        p.text = format!("In der Mappe von {}.", name_von(Some(f.person_id)));
        p.sprung = Some(sprung(
            "Fall ansehen",
            "steuern",
            Some("steuermappe"),
            Some(f.id),
        ));
        punkte.push(p);
    }
    Ok(punkte)
}

fn steuer_entschieden(h: &Haushalt, schluessel: &str) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT count(*) > 0 FROM steuer_entscheidung WHERE schluessel = ?1",
        params![schluessel],
        |r| r.get(0),
    )?)
}

fn abgabe(
    h: &Haushalt,
    jahr: i32,
    heute: Tag,
    paket: &uebergabe::Paket,
    f: &Frist,
) -> Ergebnis<Vec<Punkt>> {
    let mut punkte = Vec::new();
    // Übergabe an WISO: Fassung bestätigt und seitdem unverändert?
    let mut p = Punkt::neu("uebergabe".into(), format!("Übergabe an WISO {jahr}"));
    let mut zur_uebergabe = sprung(
        "Übergabe an WISO erstellen",
        "steuern",
        Some("übergabe-an-wiso"),
        None,
    );
    zur_uebergabe.jahr = Some(jahr);
    p.sprung = Some(zur_uebergabe);
    let fassungen = uebergabe::fassungen(h, jahr)?;
    if paket.inhalt.is_empty() {
        p.stand = Stand::Entfaellt;
        p.stand_text = "nichts zu übergeben".into();
        p.text = format!("Für {jahr} gibt es noch keinen Posten für WISO.");
    } else {
        match fassungen.last() {
            None => {
                p.stand_text = "noch nicht erstellt".into();
                p.text = "Als ZIP speichern (Tabellen, Anleitung, Belege für die WISO-Steuer-Box) und den Jahresstand bestätigen. Ein direkter Import in WISO existiert nicht.".into();
            }
            Some(letzte) => {
                let summe = uebergabe::pruefsumme(jahr, &paket.inhalt);
                let am = datum::lesen(&letzte.bestaetigt)
                    .map(datum::anzeigen)
                    .unwrap_or_default();
                if letzte.pruefsumme == summe {
                    p.stand = Stand::Erledigt;
                    p.stand_text = format!("Fassung {} bestätigt", letzte.nummer);
                    p.ton = "gut".into();
                    p.text = format!("Bestätigt am {am}, seitdem unverändert.");
                } else {
                    let n = uebergabe::differenzen(&letzte.inhalt, &paket.inhalt).len();
                    p.stand_text = "Nachtrag offen".into();
                    p.text = format!(
                        "Seit Fassung {} vom {am}: {}. In WISO nachtragen und neu bestätigen.",
                        letzte.nummer,
                        mehrzahl(n, "Änderung", "Änderungen")
                    );
                }
            }
        }
    }
    punkte.push(p);

    // Abgabe der Erklärung – nur ein Vermerk, das Programm gibt nichts ab.
    let mut p = Punkt::neu("abgabe".into(), format!("Steuererklärung {jahr} abgegeben"));
    let mut zur_frist = sprung(
        "Frist einstellen",
        "einstellungen",
        Some("berechnung"),
        None,
    );
    zur_frist.jahr = Some(jahr);
    p.sprung = Some(zur_frist);
    p.text = format!(
        "Abgabe bis {}.{} Abgegeben wird in WISO; das Programm übermittelt nichts.",
        f.text,
        f.hinweis
            .as_ref()
            .map(|x| format!(" {x}"))
            .unwrap_or_default()
    );
    if jahr >= heute.year() {
        p.stand = Stand::Wartet;
        p.stand_text = format!("ab Januar {}", jahr + 1);
    } else {
        p.stand_text = format!("bis {}", datum::anzeigen(f.gilt));
        p.ton = if f.ton == "achtung" {
            "achtung"
        } else {
            "neutral"
        }
        .into();
        p.knoepfe = vec![knopf("erledigt", "Als abgegeben vermerken")];
    }
    haken_anwenden(&mut p, haken(h, jahr, "abgabe")?.as_deref(), "abgegeben");
    punkte.push(p);
    Ok(punkte)
}

fn gruppe(kennung: &str, titel: &str, punkte: Vec<Punkt>, leer: &str) -> Gruppe {
    let zaehlend = punkte.iter().filter(|p| p.zaehlt()).count();
    let erledigt = punkte.iter().filter(|p| p.stand == Stand::Erledigt).count();
    let kurz = if zaehlend == 0 {
        if punkte.is_empty() {
            "nichts zu tun".to_string()
        } else {
            "entfällt".to_string()
        }
    } else if erledigt == zaehlend {
        "alles erledigt".to_string()
    } else {
        format!("{erledigt} von {zaehlend} erledigt")
    };
    Gruppe {
        kennung: kennung.into(),
        titel: titel.into(),
        kurz,
        offen: zaehlend - erledigt,
        punkte,
        leer: leer.into(),
    }
}

fn fortschritt(jahr: i32, gruppen: &[Gruppe]) -> Fortschritt {
    let alle: Vec<&Punkt> = gruppen.iter().flat_map(|g| g.punkte.iter()).collect();
    let gesamt = alle.iter().filter(|p| p.zaehlt()).count();
    let erledigt = alle.iter().filter(|p| p.stand == Stand::Erledigt).count();
    // Ohne zählende Punkte ist nichts offen: 100 %.
    let prozent = (erledigt * 100)
        .checked_div(gesamt)
        .map_or(100, |p| p as u8);
    Fortschritt {
        schluessel: format!("jahresabschluss:{jahr}:fortschritt"),
        prozent,
        text: format!("{prozent} %"),
        unter: format!(
            "{erledigt} von {} erledigt",
            mehrzahl(gesamt, "Punkt", "Punkten")
        ),
        erledigt,
        gesamt,
    }
}

/// Die Prüfliste eines Jahres ohne Seitenrahmen (auch für die Erinnerung).
pub fn gruppen(h: &Haushalt, jahr: i32, heute: Tag) -> Ergebnis<(Vec<Gruppe>, Frist)> {
    let paket = uebergabe::paket(h, jahr, heute)?;
    let abgegeben = haken(h, jahr, "abgabe")?.as_deref() == Some("erledigt");
    let f = frist(h, jahr, heute, abgegeben)?;
    let gruppen = vec![
        gruppe(
            "mappen",
            "Steuermappen",
            mappen(h, jahr, heute)?,
            "Im Haushalt ist keine Person eingetragen.",
        ),
        gruppe(
            "betriebe",
            "Betriebe und EÜR",
            betriebe(h, jahr, heute, &paket)?,
            "Kein Betrieb in diesem Jahr.",
        ),
        gruppe(
            "bescheinigungen",
            "Bescheinigungen",
            bescheinigungen(h, jahr, heute)?,
            "Aus Verträgen, Konten und Plan wird keine Bescheinigung erwartet.",
        ),
        gruppe(
            "abgabe",
            "Übergabe und Abgabe",
            abgabe(h, jahr, heute, &paket, &f)?,
            "",
        ),
    ];
    Ok((gruppen, f))
}

/// Fertige Ansicht für Steuern › Jahresabschluss. Ohne Jahr: [`standardjahr`].
pub fn ansicht(h: &Haushalt, jahr: Option<i32>, heute: Tag) -> Ergebnis<JahresabschlussAnsicht> {
    betrieb::aufraeumen(h)?;
    let jahr = match jahr {
        Some(j) => j,
        None => standardjahr(h, heute)?,
    };
    let (gruppen, f) = gruppen(h, jahr, heute)?;
    let mut uebergabe_sprung = sprung(
        "Übergabe an WISO erstellen",
        "steuern",
        Some("übergabe-an-wiso"),
        None,
    );
    uebergabe_sprung.jahr = Some(jahr);
    Ok(JahresabschlussAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        jahr,
        jahre: jahre(h, heute)?,
        stand: format!("Stand {}", datum::anzeigen(heute)),
        laufend: (jahr >= heute.year()).then(|| {
            format!(
                "Das Jahr {jahr} läuft noch. Bescheinigungen kommen meist Anfang {}; ab Januar erinnert „Zu erledigen“ an das, was dann noch offen ist.",
                jahr + 1
            )
        }),
        fortschritt: fortschritt(jahr, &gruppen),
        frist: f,
        gruppen,
        ki_bereit: !h.ist_nur_lesend() && crate::ki::protokoll::anbindung(h)?.bereit(),
        personen: steuermappe::personen(h)?
            .into_iter()
            .map(|p| PersonWahl {
                id: p.id,
                name: p.name,
            })
            .collect(),
        arten: arten_wahl(),
        keine_steuer: "Hier wird keine Steuer berechnet – keine Erstattung, keine Nachzahlung. Die Liste zeigt, was für die Erklärung bereitliegt und was noch fehlt; ausgefüllt und abgegeben wird in WISO.".into(),
        uebergabe: uebergabe_sprung,
    })
}

// ───────────────────────── „Zu erledigen“ ─────────────────────────

/// Hat das Jahr überhaupt etwas für eine Erklärung (Fälle, Betriebe, Fassungen, eigene Angaben)?
fn hat_daten(h: &Haushalt, jahr: i32) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM steuer_fall WHERE jahr = ?1)
             OR EXISTS(SELECT 1 FROM betrieb_posten WHERE jahr = ?1)
             OR EXISTS(SELECT 1 FROM uebergabe_fassung WHERE jahr = ?1)
             OR EXISTS(SELECT 1 FROM jahresabschluss_bescheinigung WHERE jahr = ?1)",
        params![jahr],
        |r| r.get(0),
    )?)
}

/// Ab dem eingestellten Monat (Standard Januar) des Folgejahres bis zur Abgabefrist steht in
/// „Zu erledigen“ eine Erinnerung je Steuerjahr: „Jahresabschluss 2026: 8 von 14 Punkten offen“,
/// fällig am Tag der Frist. Sie verschwindet, sobald alles erledigt oder die Erklärung als
/// abgegeben vermerkt ist, und nach Ablauf der Frist (das Programm weiß nicht, ob verlängert wurde).
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let ab_monat = zahl_einstellung(h, EINSTELLUNG_ERINNERN)?.clamp(1, 12);
    let mut aktuell = Vec::new();
    // Mit langer Frist (Steuerberatung) kann auch das Vorvorjahr noch laufen.
    for jahr in (heute.year() - 3)..heute.year() {
        if jahr == heute.year() - 1 && i64::from(heute.month() as u8) < ab_monat {
            continue;
        }
        if !hat_daten(h, jahr)? {
            continue;
        }
        let (gruppen, f) = gruppen(h, jahr, heute)?;
        if heute > f.gilt || haken(h, jahr, "abgabe")?.as_deref() == Some("erledigt") {
            continue;
        }
        let fs = fortschritt(jahr, &gruppen);
        let offen = fs.gesamt - fs.erledigt;
        if offen == 0 {
            continue;
        }
        let schluessel = format!("{BEZUG}:{jahr}");
        // Hat das Programm die Erinnerung selbst erledigt (z. B. „abgegeben“, dann zurückgenommen),
        // kommt sie wieder; hat ein Mensch sie erledigt, bleibt sie zu.
        let von_selbst_erledigt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM aufgabe WHERE schluessel = ?1 AND status = 'erledigt' AND erledigt_durch = ?2)",
            params![schluessel, Quelle::Automatik.als_text()],
            |r| r.get(0),
        )?;
        let schritt = h.schritt()?;
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &schluessel,
                art: ART_ERINNERUNG,
                titel: &format!(
                    "Jahresabschluss {jahr}: {offen} von {} offen",
                    mehrzahl(fs.gesamt, "Punkt", "Punkten")
                ),
                text: &format!(
                    "Abgabe der Steuererklärung bis {}. Mappen, Belege und Bescheinigungen prüfen, dann die Übergabe an WISO erstellen. Das Programm berechnet keine Steuer und gibt nichts ab.",
                    f.text
                ),
                wichtig: false,
                faellig: Some(f.gilt),
                bezug: Some(Bezug {
                    art: BEZUG.into(),
                    id: i64::from(jahr),
                }),
                antworten: Vec::new(),
            },
            von_selbst_erledigt,
        )?;
        schritt.commit()?;
        aktuell.push(schluessel);
    }
    let schritt = h.schritt()?;
    for a in aufgaben::offene(h)? {
        if a.art == ART_ERINNERUNG && !aktuell.contains(&a.schluessel) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    schritt.commit()
}
