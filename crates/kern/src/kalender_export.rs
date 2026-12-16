//! Schritt 10 · V: Fristen und Termine als Kalender-Datei (ICS, RFC 5545).
//!
//! Hier wird nichts neu gerechnet: Jeder Termin kommt aus der Stelle, die ihn auch sonst
//! bestimmt – Kündigungs- und andere Vertragsfristen aus [`crate::vertraege::fristen`],
//! Vertragsenden aus dem Vertrag, große Zahlungen aus den Planposten (wie Plan › Rücklagen:
//! feste Ausgaben, die nur alle 3, 6 oder 12 Monate fällig sind), Steuertermine aus dem
//! Steuer-Jahresabschluss und den eingetragenen Steuern der Betriebe, Rückgabe-, Gewährleistungs-
//! und Garantiefristen aus [`crate::besitz::fristen`].
//!
//! **Die Datei:**
//! - Jeder Termin ist ganztägig (`DTSTART;VALUE=DATE`), auf Wunsch mit Erinnerung (`VALARM`).
//! - Die Kennung (`UID`) entsteht nur aus Art und Nummer des Eintrags im Haushalt – kein Name,
//!   kein Betrag. Sie bleibt gleich, solange es den Eintrag gibt: Wer die Datei später noch einmal
//!   in denselben Kalender einliest, bekommt die Termine ersetzt statt verdoppelt.
//! - Zeilenende CRLF, Zeilen nach 75 Oktetten gefaltet, `\`, `;`, `,` und Zeilenumbrüche maskiert.
//! - Mit „ohne Beträge“ steht in der Datei kein Geldbetrag. IBANs stehen nie darin.
//!
//! Das Programm trägt nichts in einen Kalender ein; es schreibt nur die Datei, die der Mensch
//! selbst öffnet.

use crate::besitz::{self, fristen::FristArt as BesitzFrist};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::kategorien::liste::Auswahlpunkt;
use crate::plan::kalender::Monat;
use crate::plan::{self, Rhythmus, Richtung};
use crate::vertraege::{self, Status, fristen as vertragsfristen};
use crate::{Ergebnis, Fehler, Haushalt, betrieb, einstellungen, jahresabschluss};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime, UtcOffset};

/// Die Arten von Terminen, die sich auswählen lassen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Art {
    Kuendigung,
    Vertragsende,
    Zahlung,
    Steuer,
    Besitz,
}

impl Art {
    pub const ALLE: [Art; 5] = [
        Art::Kuendigung,
        Art::Vertragsende,
        Art::Zahlung,
        Art::Steuer,
        Art::Besitz,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Art::Kuendigung => "kuendigung",
            Art::Vertragsende => "vertragsende",
            Art::Zahlung => "zahlung",
            Art::Steuer => "steuer",
            Art::Besitz => "besitz",
        }
    }

    pub fn titel(self) -> &'static str {
        match self {
            Art::Kuendigung => "Kündigungs- und Vertragsfristen",
            Art::Vertragsende => "Vertragsenden und letzte Raten",
            Art::Zahlung => "Große Zahlungen (jährlich, halb- und vierteljährlich)",
            Art::Steuer => "Steuertermine",
            Art::Besitz => "Rückgabe, Gewährleistung und Garantie",
        }
    }

    pub fn lesen(text: &str) -> Option<Art> {
        Art::ALLE.into_iter().find(|a| a.kennung() == text)
    }
}

/// Ein Termin für die Datei.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Termin {
    pub art: Art,
    /// Stabile Kennung ohne persönliche Angaben, z. B. `kuendigung-v12`.
    pub kennung: String,
    pub tag: Tag,
    /// Ohne Betrag.
    pub titel: String,
    /// Ohne Betrag.
    pub beschreibung: String,
    /// Wird an den Titel gehängt – außer bei „ohne Beträge“.
    pub betrag: Option<Cent>,
}

impl Termin {
    /// Titel, wie er im Kalender steht.
    pub fn zeile(&self, ohne_betraege: bool) -> String {
        match self.betrag.filter(|_| !ohne_betraege) {
            Some(b) => format!("{} – {}", self.titel, b.anzeigen()),
            None => self.titel.clone(),
        }
    }
}

fn konto_name(h: &Haushalt, konto_id: i64) -> Ergebnis<String> {
    Ok(h.conn
        .query_row(
            "SELECT name FROM konto WHERE id = ?1",
            params![konto_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default())
}

/// Alle Termine der gewählten Arten von `von` bis `bis` (beide Tage eingeschlossen), nach Tag.
pub fn termine(h: &Haushalt, von: Tag, bis: Tag, arten: &[Art]) -> Ergebnis<Vec<Termin>> {
    let mut liste = Vec::new();
    let im_zeitraum = |t: Tag| t >= von && t <= bis;
    let will = |a: Art| arten.contains(&a);

    if will(Art::Kuendigung) || will(Art::Vertragsende) {
        for v in vertraege::alle(h)? {
            if will(Art::Kuendigung) {
                for (nr, f) in vertragsfristen::fristen(h, &v, von)?
                    .into_iter()
                    .enumerate()
                {
                    if !im_zeitraum(f.datum) {
                        continue;
                    }
                    let (kennung, titel) = match (f.art, f.id) {
                        (_, Some(id)) => (
                            format!("frist-{id}"),
                            if f.titel.is_empty() {
                                format!("{}: {}", f.art.anzeige(), v.name)
                            } else {
                                format!("{}: {}", f.titel, v.name)
                            },
                        ),
                        (vertragsfristen::FristArt::Kuendigung, None) => (
                            format!("kuendigung-v{}", v.id),
                            format!("Kündigung spätestens heute: {}", v.name),
                        ),
                        (art, None) => (
                            // Mehrere Zinsbindungen eines Vertrags: nach ihrer Reihenfolge.
                            format!("{}-v{}-{nr}", art.als_text().replace('_', "-"), v.id),
                            format!("{}: {}", art.anzeige(), v.name),
                        ),
                    };
                    liste.push(Termin {
                        art: Art::Kuendigung,
                        kennung,
                        tag: f.datum,
                        titel,
                        beschreibung: f.text,
                        betrag: None,
                    });
                }
            }
            if will(Art::Vertragsende)
                && let Some((tag, titel, beschreibung)) = vertragsende(&v)
                && im_zeitraum(tag)
            {
                liste.push(Termin {
                    art: Art::Vertragsende,
                    kennung: format!("vertragsende-v{}", v.id),
                    tag,
                    titel,
                    beschreibung,
                    betrag: None,
                });
            }
        }
    }

    if will(Art::Zahlung) {
        for p in plan::alle_posten(h)? {
            let selten = matches!(
                p.rhythmus,
                Rhythmus::Vierteljaehrlich | Rhythmus::Halbjaehrlich | Rhythmus::Jaehrlich
            );
            if !selten || p.richtung != Richtung::Ausgabe || p.art != plan::Art::Fest {
                continue;
            }
            let konto = konto_name(h, p.konto_id)?;
            for t in plan::termine::termine(&p, Monat::von(von), Monat::von(bis)) {
                if t.entfaellt || t.betrag <= Cent::NULL || !im_zeitraum(t.datum) {
                    continue;
                }
                liste.push(Termin {
                    art: Art::Zahlung,
                    kennung: format!("zahlung-p{}-{}", p.id, t.monat.text()),
                    tag: t.datum,
                    titel: format!("Zahlung fällig: {}", p.name),
                    beschreibung: if konto.is_empty() {
                        format!("Geplante Zahlung, {}.", p.rhythmus.wahl_text())
                    } else {
                        format!(
                            "Geplante Zahlung, {}, vom Konto „{konto}“.",
                            p.rhythmus.wahl_text()
                        )
                    },
                    betrag: Some(t.betrag),
                });
            }
        }
    }

    if will(Art::Steuer) {
        // Abgabefristen: jedes Steuerjahr, dessen Frist in den Zeitraum fällt und das noch nicht
        // als abgegeben vermerkt ist.
        for jahr in (von.year() - 5)..=bis.year() {
            let abgegeben: Option<String> = h
                .conn
                .query_row(
                    "SELECT wert FROM jahresabschluss_haken WHERE jahr = ?1 AND schluessel = 'abgabe'",
                    params![jahr],
                    |r| r.get(0),
                )
                .optional()?;
            if abgegeben.is_some() {
                continue;
            }
            let f = jahresabschluss::frist(h, jahr, von, false)?;
            if im_zeitraum(f.gilt) {
                liste.push(Termin {
                    art: Art::Steuer,
                    kennung: format!("steuererklaerung-{jahr}"),
                    tag: f.gilt,
                    titel: format!("Steuererklärung {jahr} abgeben"),
                    beschreibung: format!(
                        "Abgabefrist laut Einstellung im Haushaltsbuch. Bitte die für Sie gültige Frist selbst prüfen.{}",
                        f.hinweis.map(|t| format!(" {t}")).unwrap_or_default()
                    ),
                    betrag: None,
                });
            }
        }
        for b in betrieb::alle(h)? {
            for s in betrieb::ruecklage::steuern(h, b.id)? {
                if s.umsatz_id.is_some() || !im_zeitraum(s.faellig) {
                    continue;
                }
                liste.push(Termin {
                    art: Art::Steuer,
                    kennung: format!("betriebssteuer-{}", s.id),
                    tag: s.faellig,
                    titel: format!("Steuer fällig: {} ({})", s.bezeichnung, b.name),
                    beschreibung: if s.festgesetzt {
                        "Vom Finanzamt festgesetzt.".into()
                    } else {
                        "Erwartet, noch nicht festgesetzt.".into()
                    },
                    betrag: Some(s.betrag),
                });
            }
        }
    }

    if will(Art::Besitz) {
        let bundesland = einstellungen::lesen(h, "kalender.bundesland")?;
        for k in besitz::kaeufe(h)? {
            if k.rueckgabe.as_deref() == Some("zurueckgegeben") {
                continue;
            }
            for f in k.fristen(&bundesland) {
                let was = match f.art {
                    BesitzFrist::Widerruf => "Rückgabe möglich bis heute",
                    BesitzFrist::Gewaehrleistung => "Gewährleistung endet",
                    BesitzFrist::Garantie => "Herstellergarantie endet",
                    // Die Beweislastumkehr ist ein Zwischenstand der Gewährleistung – kein Termin.
                    BesitzFrist::Beweislastumkehr => continue,
                };
                // Wer behalten will, braucht keine Erinnerung an die Rückgabe.
                if f.art == BesitzFrist::Widerruf && k.rueckgabe.as_deref() == Some("behalten") {
                    continue;
                }
                let Some(ende) = f.ende.filter(|e| im_zeitraum(*e)) else {
                    continue;
                };
                liste.push(Termin {
                    art: Art::Besitz,
                    kennung: format!("besitz-{}-k{}", f.art.kennung(), k.id),
                    tag: ende,
                    titel: format!("{was}: {}", k.name),
                    beschreibung: if k.haendler.trim().is_empty() {
                        format!("{}. Gekauft am {}.", f.titel, datum::anzeigen(k.kaufdatum))
                    } else {
                        format!(
                            "{}. Gekauft am {} bei {}.",
                            f.titel,
                            datum::anzeigen(k.kaufdatum),
                            k.haendler.trim()
                        )
                    },
                    betrag: None,
                });
            }
        }
    }

    liste.sort_by(|a, b| a.tag.cmp(&b.tag).then_with(|| a.kennung.cmp(&b.kennung)));
    Ok(liste)
}

/// Wann ein Vertrag endet, wenn das feststeht: gekündigt zum …, feste Laufzeit ohne Verlängerung,
/// letzte Rate eines Kredits oder Ratenkaufs. `None`: läuft unbefristet weiter oder ist vorbei.
fn vertragsende(v: &vertraege::Vertrag) -> Option<(Tag, String, String)> {
    match v.status {
        Status::Abgezahlt => None,
        Status::Gekuendigt => v.beendet_zum.map(|zum| {
            (
                zum,
                format!("Vertrag endet (gekündigt): {}", v.name),
                format!("Der Vertrag ist zum {} gekündigt.", datum::anzeigen(zum)),
            )
        }),
        Status::Laeuft => {
            if v.art.mit_tilgung() && v.rhythmus != Rhythmus::Einmalig {
                return v.ende().map(|e| {
                    (
                        e,
                        format!("Letzte Rate: {}", v.name),
                        format!("Letzte Rate laut Vertrag am {}.", datum::anzeigen(e)),
                    )
                });
            }
            match (v.laufzeit_bis, v.verlaengerung_monate) {
                (Some(bis), None) => Some((
                    bis,
                    format!("Vertrag endet: {}", v.name),
                    format!(
                        "Die Laufzeit endet am {}; eine Verlängerung ist nicht eingetragen.",
                        datum::anzeigen(bis)
                    ),
                )),
                _ => None,
            }
        }
    }
}

// ── ICS ──────────────────────────────────────────────────────────────────────

/// Maskiert einen Text für die Datei (RFC 5545, 3.3.11): `\`, `;`, `,` und Zeilenumbrüche.
/// Andere Steuerzeichen fallen weg.
pub fn maskieren(text: &str) -> String {
    let mut aus = String::with_capacity(text.len() + 8);
    let mut zeichen = text.chars().peekable();
    while let Some(z) = zeichen.next() {
        match z {
            '\\' => aus.push_str("\\\\"),
            ';' => aus.push_str("\\;"),
            ',' => aus.push_str("\\,"),
            '\r' => {
                if zeichen.peek() == Some(&'\n') {
                    zeichen.next();
                }
                aus.push_str("\\n");
            }
            '\n' => aus.push_str("\\n"),
            z if z.is_control() => {}
            z => aus.push(z),
        }
    }
    aus
}

/// Faltet eine Zeile: höchstens 75 Oktette je Zeile, Fortsetzungen beginnen mit einem
/// Leerzeichen (das mitzählt). Getrennt wird nie mitten in einem Zeichen.
pub fn falten(zeile: &str) -> String {
    const GRENZE: usize = 75;
    let mut aus = String::with_capacity(zeile.len() + zeile.len() / 60 * 3);
    let mut laenge = 0;
    for z in zeile.chars() {
        if laenge + z.len_utf8() > GRENZE {
            aus.push_str("\r\n ");
            laenge = 1;
        }
        aus.push(z);
        laenge += z.len_utf8();
    }
    aus
}

fn tag_ics(t: Tag) -> String {
    format!("{:04}{:02}{:02}", t.year(), t.month() as u8, t.day())
}

/// `DTSTAMP` in UTC: `20261130T085000Z`.
fn zeitstempel(jetzt: OffsetDateTime) -> String {
    let u = jetzt.to_offset(UtcOffset::UTC);
    format!(
        "{}T{:02}{:02}{:02}Z",
        tag_ics(u.date()),
        u.hour(),
        u.minute(),
        u.second()
    )
}

/// Erinnerung um 9 Uhr, `tage` Tage vor dem Termin (0 = am Tag selbst). Ein ganztägiger Termin
/// beginnt um Mitternacht; „7 Tage vorher um 9 Uhr“ ist also 6 Tage und 15 Stunden davor.
fn ausloeser(tage: i64) -> String {
    if tage <= 0 {
        "PT9H".into()
    } else {
        format!("-P{}DT15H", tage - 1)
    }
}

/// Die ganze Datei. `erinnerung`: Tage vorher, `None` = keine Erinnerung.
pub fn ics(
    termine: &[Termin],
    erinnerung: Option<i64>,
    ohne_betraege: bool,
    jetzt: OffsetDateTime,
) -> String {
    let mut zeilen: Vec<String> = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//Haushaltsbuch//Fristen und Termine//DE".into(),
        "CALSCALE:GREGORIAN".into(),
        "METHOD:PUBLISH".into(),
        "X-WR-CALNAME:Haushaltsbuch".into(),
    ];
    let stempel = zeitstempel(jetzt);
    for t in termine {
        let titel = maskieren(&t.zeile(ohne_betraege));
        zeilen.push("BEGIN:VEVENT".into());
        zeilen.push(format!("UID:{}@haushaltsbuch.invalid", t.kennung));
        zeilen.push(format!("DTSTAMP:{stempel}"));
        zeilen.push(format!("DTSTART;VALUE=DATE:{}", tag_ics(t.tag)));
        zeilen.push(format!(
            "DTEND;VALUE=DATE:{}",
            tag_ics(t.tag + Duration::days(1))
        ));
        zeilen.push(format!("SUMMARY:{titel}"));
        if !t.beschreibung.is_empty() {
            zeilen.push(format!(
                "DESCRIPTION:{}",
                maskieren(&format!("{}\nAus dem Haushaltsbuch.", t.beschreibung))
            ));
        }
        zeilen.push("CATEGORIES:Haushaltsbuch".into());
        zeilen.push("TRANSP:TRANSPARENT".into());
        if let Some(tage) = erinnerung {
            zeilen.push("BEGIN:VALARM".into());
            zeilen.push("ACTION:DISPLAY".into());
            zeilen.push(format!("DESCRIPTION:{titel}"));
            zeilen.push(format!("TRIGGER:{}", ausloeser(tage)));
            zeilen.push("END:VALARM".into());
        }
        zeilen.push("END:VEVENT".into());
    }
    zeilen.push("END:VCALENDAR".into());
    let mut aus = String::new();
    for z in zeilen {
        aus.push_str(&falten(&z));
        aus.push_str("\r\n");
    }
    aus
}

// ── Dialog ───────────────────────────────────────────────────────────────────

/// Was der Dialog schickt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wunsch {
    /// Kennungen der Arten.
    pub arten: Vec<String>,
    /// „30.11.2026“ oder ISO.
    pub von: String,
    pub bis: String,
    /// Tage vorher („7“), „0“ = am Tag selbst, leer = keine Erinnerung.
    pub erinnerung: String,
    pub ohne_betraege: bool,
}

struct Gelesen {
    arten: Vec<Art>,
    von: Tag,
    bis: Tag,
    erinnerung: Option<i64>,
}

fn lesen(w: &Wunsch) -> Ergebnis<Gelesen> {
    let falsch = |t: &str| Fehler::Ungueltig(t.into());
    let mut arten: Vec<Art> = w.arten.iter().filter_map(|a| Art::lesen(a)).collect();
    arten.sort();
    arten.dedup();
    if arten.is_empty() {
        return Err(falsch("Bitte mindestens eine Art von Terminen wählen."));
    }
    let von = datum::lesen(&w.von)
        .ok_or_else(|| falsch("Bitte bei „Von“ ein Datum eingeben, z. B. 30.11.2026."))?;
    let bis = datum::lesen(&w.bis)
        .ok_or_else(|| falsch("Bitte bei „Bis“ ein Datum eingeben, z. B. 30.11.2027."))?;
    if bis < von {
        return Err(falsch("„Bis“ liegt vor „Von“."));
    }
    if (bis - von).whole_days() > 366 * 10 {
        return Err(falsch("Bitte höchstens zehn Jahre auf einmal wählen."));
    }
    let erinnerung = match w.erinnerung.trim() {
        "" => None,
        t => Some(
            t.parse::<i64>()
                .ok()
                .filter(|n| (0..=365).contains(n))
                .ok_or_else(|| falsch("Erinnerung: Bitte 0 bis 365 Tage vorher wählen."))?,
        ),
    };
    Ok(Gelesen {
        arten,
        von,
        bis,
        erinnerung,
    })
}

fn anzahl_text(n: usize) -> String {
    match n {
        0 => "keine Termine".into(),
        1 => "1 Termin".into(),
        n => format!("{n} Termine"),
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ArtZeile {
    pub kennung: String,
    pub titel: String,
    /// „3 Termine“ im gewählten Zeitraum.
    pub anzahl: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct TerminZeile {
    pub art: String,
    /// „31.12.2026“
    pub tag: String,
    /// Titel wie in der Datei (mit oder ohne Betrag).
    pub titel: String,
}

/// Was mit dieser Auswahl in die Datei käme.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Vorschau {
    /// „14 Termine vom 30.11.2026 bis 30.11.2027“
    pub zusammenfassung: String,
    pub leer: bool,
    /// Alle Arten (auch nicht gewählte) mit ihrer Anzahl im Zeitraum.
    pub arten: Vec<ArtZeile>,
    pub zeilen: Vec<TerminZeile>,
}

/// Vorbelegung und Texte des Dialogs.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct KalenderAnsicht {
    pub wunsch: Wunsch,
    pub erinnerungen: Vec<Auswahlpunkt>,
    pub vorschau: Vorschau,
    /// Sichtbar: Kalender sind oft geteilt.
    pub hinweis_betraege: String,
    /// Hinter „?“.
    pub erklaerung: String,
}

/// Was die gewählte Auswahl ergibt (für die Liste im Dialog).
pub fn vorschau(h: &Haushalt, w: &Wunsch) -> Ergebnis<Vorschau> {
    let g = lesen(w)?;
    let alle = termine(h, g.von, g.bis, &Art::ALLE)?;
    let gewaehlt: Vec<&Termin> = alle.iter().filter(|t| g.arten.contains(&t.art)).collect();
    Ok(Vorschau {
        zusammenfassung: format!(
            "{} vom {} bis {}",
            anzahl_text(gewaehlt.len()),
            datum::anzeigen(g.von),
            datum::anzeigen(g.bis)
        ),
        leer: gewaehlt.is_empty(),
        arten: Art::ALLE
            .into_iter()
            .map(|a| ArtZeile {
                kennung: a.kennung().into(),
                titel: a.titel().into(),
                anzahl: anzahl_text(alle.iter().filter(|t| t.art == a).count()),
            })
            .collect(),
        zeilen: gewaehlt
            .iter()
            .map(|t| TerminZeile {
                art: t.art.kennung().into(),
                tag: datum::anzeigen(t.tag),
                titel: t.zeile(w.ohne_betraege),
            })
            .collect(),
    })
}

/// Derselbe Tag ein Jahr später (29.02. → 28.02.).
fn ein_jahr_spaeter(tag: Tag) -> Tag {
    Monat::von(tag).plus(12).tag(tag.day())
}

pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<KalenderAnsicht> {
    let wunsch = Wunsch {
        arten: Art::ALLE.iter().map(|a| a.kennung().into()).collect(),
        von: datum::anzeigen(heute),
        bis: datum::anzeigen(ein_jahr_spaeter(heute)),
        erinnerung: "7".into(),
        ohne_betraege: false,
    };
    let punkt = |w: &str, t: &str| Auswahlpunkt {
        wert: w.into(),
        text: t.into(),
    };
    Ok(KalenderAnsicht {
        vorschau: vorschau(h, &wunsch)?,
        wunsch,
        erinnerungen: vec![
            punkt("", "keine Erinnerung"),
            punkt("0", "am Tag selbst"),
            punkt("1", "1 Tag vorher"),
            punkt("3", "3 Tage vorher"),
            punkt("7", "7 Tage vorher"),
            punkt("14", "14 Tage vorher"),
            punkt("30", "30 Tage vorher"),
        ],
        hinweis_betraege: "Kalender sind oft mit anderen geteilt (Familie, Arbeit). Mit „ohne Beträge“ steht in der Datei kein Geldbetrag.".into(),
        erklaerung: "Die Datei lässt sich in jeden üblichen Kalender einlesen (Outlook, Google Kalender, Apple Kalender). Jeder Termin ist ganztägig; die Erinnerung kommt um 9 Uhr. Wer später eine neue Datei in denselben Kalender einliest, bekommt die Termine aktualisiert statt doppelt – die meisten Kalender erkennen sie wieder. Das Programm selbst trägt nichts in einen Kalender ein. IBANs stehen nie in der Datei.".into(),
    })
}

/// Die fertige Datei.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Datei {
    pub dateiname: String,
    pub inhalt: String,
    /// „14 Termine“
    pub anzahl: String,
}

pub fn exportieren(h: &Haushalt, heute: Tag, w: &Wunsch, jetzt: OffsetDateTime) -> Ergebnis<Datei> {
    let g = lesen(w)?;
    let liste = termine(h, g.von, g.bis, &g.arten)?;
    if liste.is_empty() {
        return Err(Fehler::Ungueltig(
            "Im gewählten Zeitraum gibt es keine Termine dieser Arten – es wurde keine Datei geschrieben.".into(),
        ));
    }
    Ok(Datei {
        dateiname: format!("Haushaltsbuch-Termine-{}.ics", datum::iso(heute)),
        inhalt: ics(&liste, g.erinnerung, w.ohne_betraege, jetzt),
        anzahl: anzahl_text(liste.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime};

    fn termin(kennung: &str, tag: Tag, titel: &str, betrag: Option<i64>) -> Termin {
        Termin {
            art: Art::Zahlung,
            kennung: kennung.into(),
            tag,
            titel: titel.into(),
            beschreibung: "Geplante Zahlung, einmal im Jahr.".into(),
            betrag: betrag.map(Cent::new),
        }
    }

    #[test]
    fn maskieren_nach_rfc() {
        assert_eq!(maskieren("a,b;c\\d"), "a\\,b\\;c\\\\d");
        assert_eq!(
            maskieren("eins\nzwei\r\ndrei\rvier"),
            "eins\\nzwei\\ndrei\\nvier"
        );
        assert_eq!(maskieren("mit\tTab\u{7}"), "mitTab");
        assert_eq!(maskieren("Müller & Söhne: 5 %"), "Müller & Söhne: 5 %");
    }

    #[test]
    fn falten_bei_75_oktetten_nie_im_zeichen() {
        // Genau 75 Oktette: keine Faltung.
        let genau = "x".repeat(75);
        assert_eq!(falten(&genau), genau);
        // 76: ein Zeichen auf die nächste Zeile.
        let mehr = "x".repeat(76);
        assert_eq!(falten(&mehr), format!("{}\r\n x", "x".repeat(75)));
        // Umlaute (2 Oktette) und € (3 Oktette) werden nicht zerschnitten.
        let lang = format!("SUMMARY:{}", "äö€".repeat(40));
        let gefaltet = falten(&lang);
        for (nr, teil) in gefaltet.split("\r\n").enumerate() {
            assert!(teil.len() <= 75, "Zeile {nr} hat {} Oktette", teil.len());
            if nr > 0 {
                assert!(teil.starts_with(' '));
            }
        }
        // Entfalten ergibt wieder den Text.
        assert_eq!(gefaltet.replace("\r\n ", ""), lang);
    }

    #[test]
    fn datei_hat_crlf_ganztag_uid_stempel_und_erinnerung() {
        let liste = vec![
            termin(
                "zahlung-p7-2026-12",
                date!(2026 - 12 - 31),
                "Zahlung fällig: Kfz-Versicherung, Haftpflicht; Teilkasko",
                Some(48_000),
            ),
            termin(
                "zahlung-p8-2027-02",
                date!(2027 - 02 - 28),
                "Zahlung fällig: Verein",
                None,
            ),
        ];
        // 09:50 Uhr in Berlin (Winter) = 08:50 UTC.
        let jetzt = datetime!(2026-11-30 09:50:07 +1);
        let text = ics(&liste, Some(7), false, jetzt);
        // Nur CRLF, kein einzelnes LF.
        assert!(text.ends_with("END:VCALENDAR\r\n"));
        assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
        assert!(text.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:"));
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 2);
        assert_eq!(text.matches("END:VEVENT").count(), 2);
        assert!(text.contains("UID:zahlung-p7-2026-12@haushaltsbuch.invalid\r\n"));
        assert!(text.contains("DTSTAMP:20261130T085007Z\r\n"));
        assert!(text.contains("DTSTART;VALUE=DATE:20261231\r\n"));
        // Ende ist der Folgetag – auch über den Jahres- und Monatswechsel.
        assert!(text.contains("DTEND;VALUE=DATE:20270101\r\n"));
        assert!(text.contains("DTEND;VALUE=DATE:20270301\r\n"));
        let entfaltet = text.replace("\r\n ", "");
        assert!(entfaltet.contains(
            "SUMMARY:Zahlung fällig: Kfz-Versicherung\\, Haftpflicht\\; Teilkasko – 480\\,00 €\r\n"
        ));
        assert!(entfaltet.contains(
            "DESCRIPTION:Geplante Zahlung\\, einmal im Jahr.\\nAus dem Haushaltsbuch.\r\n"
        ));
        assert_eq!(text.matches("BEGIN:VALARM").count(), 2);
        assert!(text.contains("ACTION:DISPLAY\r\n"));
        assert!(text.contains("TRIGGER:-P6DT15H\r\n"));
        for zeile in text.split("\r\n") {
            assert!(zeile.len() <= 75, "zu lang: {zeile}");
        }
    }

    #[test]
    fn ohne_betraege_und_ohne_erinnerung() {
        let liste = vec![termin(
            "zahlung-p7-2026-12",
            date!(2026 - 12 - 31),
            "Zahlung fällig: Kfz",
            Some(48_000),
        )];
        let jetzt = datetime!(2026-11-30 09:50:00 UTC);
        let text = ics(&liste, None, true, jetzt);
        assert!(!text.contains('€'));
        assert!(!text.contains("480"));
        assert!(!text.contains("VALARM"));
        assert!(text.contains("SUMMARY:Zahlung fällig: Kfz\r\n"));
        // Am Tag selbst und einen Tag vorher.
        assert!(ics(&liste, Some(0), true, jetzt).contains("TRIGGER:PT9H\r\n"));
        assert!(ics(&liste, Some(1), true, jetzt).contains("TRIGGER:-P0DT15H\r\n"));
        // Dieselbe Liste ergibt dieselben Kennungen – ein neuer Export ersetzt.
        let nochmal = ics(&liste, Some(3), false, datetime!(2027-01-05 12:00:00 UTC));
        assert!(nochmal.contains("UID:zahlung-p7-2026-12@haushaltsbuch.invalid"));
    }

    #[test]
    fn wunsch_wird_geprueft() {
        let gut = Wunsch {
            arten: vec!["steuer".into(), "steuer".into(), "unbekannt".into()],
            von: "30.11.2026".into(),
            bis: "2027-11-30".into(),
            erinnerung: "7".into(),
            ohne_betraege: false,
        };
        let g = lesen(&gut).unwrap();
        assert_eq!(g.arten, vec![Art::Steuer]);
        assert_eq!(g.erinnerung, Some(7));
        let fehler = |aendern: &dyn Fn(&mut Wunsch)| {
            let mut w = gut.clone();
            aendern(&mut w);
            lesen(&w).is_err()
        };
        assert!(fehler(&|w| w.arten.clear()));
        assert!(fehler(&|w| w.von = "morgen".into()));
        assert!(fehler(&|w| w.bis = "29.11.2026".into()));
        assert!(fehler(&|w| w.bis = "30.11.2040".into()));
        assert!(fehler(&|w| w.erinnerung = "-1".into()));
        assert!(fehler(&|w| w.erinnerung = "400".into()));
        // Von = Bis ist ein Tag; ohne Erinnerung geht auch.
        let mut tag = gut.clone();
        tag.bis = tag.von.clone();
        tag.erinnerung = String::new();
        assert_eq!(lesen(&tag).unwrap().erinnerung, None);
        assert_eq!(
            ein_jahr_spaeter(date!(2028 - 02 - 29)),
            date!(2029 - 02 - 28)
        );
    }
}
