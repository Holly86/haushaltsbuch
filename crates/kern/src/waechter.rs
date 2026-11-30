//! P3 · Wächter für Lastschriften und Preise: neue Lastschrift, doppelte Abbuchung, Preiserhöhung.
//! Siehe docs/PLAN-SCHRITT-2.md.
//!
//! Der Wächter sieht sich jede neue Abbuchung an (aufgerufen aus `vertraege::abgleichen`) und
//! meldet Auffälliges als Aufgabe `waechter.*` mit den Antworten „Ist in Ordnung“ und
//! „Schreiben entwerfen“. Jeder Hinweis hat einen Schlüssel je Sachverhalt: Erneutes Einlesen
//! meldet nichts doppelt, und ein beantworteter Hinweis kommt nicht wieder.
//!
//! Das Programm gibt keine Lastschrift zurück und kündigt nichts – es weist hin und formuliert.

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::Cent;
use crate::schreiben::Schreiben;
use crate::sperre::zeit_schreiben;
use crate::vertraege::{self, ANTWORT_OK, ANTWORT_SCHREIBEN, Buchung, briefe, zahlungen};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use time::{Duration, OffsetDateTime};

pub const AUFGABE_NEUE_LASTSCHRIFT: &str = "waechter.neue_lastschrift";
pub const AUFGABE_DOPPELT: &str = "waechter.doppelt";
pub const AUFGABE_PREIS: &str = "waechter.preis";

pub const EINSTELLUNG_DOPPELT_TAGE: &str = "waechter.doppelt_tage";
pub const EINSTELLUNG_RUECKBLICK: &str = "waechter.rueckblick_tage";
pub const EINSTELLUNG_BEOBACHTUNG: &str = "waechter.beobachtung_tage";

/// Eine Lastschrift lässt sich acht Wochen ab dem Belastungstag bei der Bank zurückgeben.
pub const RUECKGABE_TAGE: i64 = 56;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HinweisArt {
    NeueLastschrift,
    Doppelt,
    Preis,
}

impl HinweisArt {
    pub fn als_text(self) -> &'static str {
        match self {
            HinweisArt::NeueLastschrift => "neue_lastschrift",
            HinweisArt::Doppelt => "doppelt",
            HinweisArt::Preis => "preis",
        }
    }

    fn lesen(text: &str) -> HinweisArt {
        match text {
            "doppelt" => HinweisArt::Doppelt,
            "preis" => HinweisArt::Preis,
            _ => HinweisArt::NeueLastschrift,
        }
    }

    pub fn aufgabe(self) -> &'static str {
        match self {
            HinweisArt::NeueLastschrift => AUFGABE_NEUE_LASTSCHRIFT,
            HinweisArt::Doppelt => AUFGABE_DOPPELT,
            HinweisArt::Preis => AUFGABE_PREIS,
        }
    }

    pub fn etikett(self) -> &'static str {
        match self {
            HinweisArt::NeueLastschrift => "Neue Lastschrift",
            HinweisArt::Doppelt => "Doppelt abgebucht",
            HinweisArt::Preis => "Preiserhöhung",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HinweisStatus {
    Offen,
    InOrdnung,
    /// Ein Schreiben wurde entworfen; der Hinweis bleibt sichtbar, bis er abgehakt wird.
    Schreiben,
}

impl HinweisStatus {
    fn als_text(self) -> &'static str {
        match self {
            HinweisStatus::Offen => "offen",
            HinweisStatus::InOrdnung => "in_ordnung",
            HinweisStatus::Schreiben => "schreiben",
        }
    }
}

/// Ein Hinweis des Wächters mit fertigen Texten.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hinweis {
    pub id: i64,
    pub schluessel: String,
    pub art: HinweisArt,
    pub status: HinweisStatus,
    pub umsatz_id: i64,
    pub vergleich_id: Option<i64>,
    pub vertrag_id: Option<i64>,
    pub konto_id: i64,
    pub gegenpartei: String,
    pub datum: Tag,
    /// Betrag der Abbuchung als positive Zahl.
    pub betrag: Cent,
    pub alt: Option<Cent>,
    pub neu: Option<Cent>,
    pub abstand_monate: Option<i64>,
    /// Letzter Tag für die Rückgabe der Lastschrift.
    pub frist: Option<Tag>,
    pub titel: String,
    pub text: String,
    /// Offene Aufgabe in „Zu erledigen“, falls noch nicht beantwortet.
    pub aufgabe_id: Option<i64>,
}

fn einstellung_tage(h: &Haushalt, schluessel: &str, hoechstens: i64) -> Ergebnis<i64> {
    let standard = einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(0);
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|t| (0..=hoechstens).contains(t))
        .unwrap_or(standard))
}

/// „+5,00 € je Monat, +60,00 € im Jahr“ (Abnahmefall 13). Bei jährlicher Zahlung nur „im Jahr“.
pub fn mehrkosten_text(mehr: Cent, abstand_monate: i64) -> String {
    let plus = |c: Cent| format!("+{}", c.anzeigen());
    let im_jahr = |mal: i64| plus(Cent::new(mehr.als_cent() * mal));
    match abstand_monate {
        1 => format!("{} je Monat, {} im Jahr", plus(mehr), im_jahr(12)),
        3 => format!("{} je Vierteljahr, {} im Jahr", plus(mehr), im_jahr(4)),
        6 => format!("{} je Halbjahr, {} im Jahr", plus(mehr), im_jahr(2)),
        12 => format!("{} im Jahr", plus(mehr)),
        _ => format!("{} je Zahlung", plus(mehr)),
    }
}

/// Mehrkosten im Jahr aus dem Unterschied je Zahlung.
pub fn mehrkosten_im_jahr(mehr: Cent, abstand_monate: i64) -> Cent {
    match abstand_monate {
        1 | 3 | 6 | 12 => Cent::new(mehr.als_cent() * (12 / abstand_monate)),
        _ => mehr,
    }
}

/// Abstand regelmäßiger Zahlungen in Monaten aus dem Abstand in Tagen; `None` = unregelmäßig.
fn abstand_aus_tagen(tage: i64) -> Option<i64> {
    match tage {
        25..=35 => Some(1),
        80..=100 => Some(3),
        170..=195 => Some(6),
        350..=380 => Some(12),
        _ => None,
    }
}

/// Dieselbe Lastschrift-Herkunft? Gläubiger-ID zählt zuerst; ohne sie die genaue Gegenpartei.
fn gleiche_herkunft(a: &Buchung, b: &Buchung) -> bool {
    if !a.glaeubiger.is_empty() || !b.glaeubiger.is_empty() {
        return a.glaeubiger.eq_ignore_ascii_case(&b.glaeubiger)
            && (a.mandat.is_empty()
                || b.mandat.is_empty()
                || a.mandat.eq_ignore_ascii_case(&b.mandat));
    }
    if !a.mandat.is_empty() || !b.mandat.is_empty() {
        return a.mandat.eq_ignore_ascii_case(&b.mandat);
    }
    let name = |x: &Buchung| x.gegenpartei.trim().to_lowercase();
    !name(a).is_empty() && name(a) == name(b)
}

fn frueher(a: &Buchung, b: &Buchung) -> bool {
    (a.datum, a.id) < (b.datum, b.id)
}

struct Fund {
    schluessel: String,
    art: HinweisArt,
    umsatz_id: i64,
    vergleich_id: Option<i64>,
    vertrag_id: Option<i64>,
    alt: Option<Cent>,
    neu: Option<Cent>,
    abstand_monate: Option<i64>,
    frist: Option<Tag>,
}

fn doppelt_finden(
    h: &Haushalt,
    b: &Buchung,
    alle: &[Buchung],
    tage: i64,
) -> Ergebnis<Option<Fund>> {
    let vertrag = zahlungen::vertrag_von(h, b.id)?;
    let mut partner: Vec<&Buchung> = Vec::new();
    for o in alle {
        if o.id == b.id
            || o.konto_id != b.konto_id
            || o.betrag != b.betrag
            || o.umbuchung
            || (o.datum - b.datum).whole_days().abs() > tage
        {
            continue;
        }
        // Zwei gleiche Kartenzahlungen sind zwei Einkäufe. Verdächtig ist nur dieselbe Lastschrift
        // (gleicher Gläubiger, gleiches Mandat) oder dieselbe Vertragszahlung zweimal.
        let gleiche_lastschrift = !b.glaeubiger.is_empty() && gleiche_herkunft(b, o);
        let gleicher_vertrag = vertrag.is_some() && zahlungen::vertrag_von(h, o.id)? == vertrag;
        if gleiche_lastschrift || gleicher_vertrag {
            partner.push(o);
        }
    }
    let Some(o) = partner
        .into_iter()
        .min_by_key(|o| ((o.datum - b.datum).whole_days().abs(), o.id))
    else {
        return Ok(None);
    };
    let spaeter = b.datum.max(o.datum);
    Ok(Some(Fund {
        schluessel: format!("{AUFGABE_DOPPELT}:{}:{}", b.id.min(o.id), b.id.max(o.id)),
        art: HinweisArt::Doppelt,
        umsatz_id: b.id.max(o.id),
        vergleich_id: Some(b.id.min(o.id)),
        vertrag_id: vertrag,
        alt: None,
        neu: None,
        abstand_monate: None,
        frist: Some(spaeter + Duration::days(RUECKGABE_TAGE)),
    }))
}

fn preis_finden(h: &Haushalt, b: &Buchung, alle: &[Buchung]) -> Ergebnis<Option<Fund>> {
    // Mit Vertrag: Was für diese Fälligkeit belastet wurde, gegen die vereinbarte Rate.
    if let Some(vertrag) = zahlungen::vertrag_von(h, b.id)? {
        let v = vertraege::laden(h, vertrag)?;
        let alle_zahlungen = zahlungen::zahlungen(h, vertrag)?;
        let Some(faellig) = alle_zahlungen
            .iter()
            .find(|z| z.umsatz_id == b.id)
            .and_then(|z| z.faelligkeit)
        else {
            return Ok(None);
        };
        let Some(termin) = v.termine(faellig).into_iter().find(|t| t.datum == faellig) else {
            return Ok(None);
        };
        let ist: Cent = alle_zahlungen
            .iter()
            .filter(|z| z.faelligkeit == Some(faellig))
            .map(|z| -z.betrag)
            .sum();
        if ist <= termin.soll || termin.soll == Cent::NULL {
            return Ok(None);
        }
        let vorher = alle_zahlungen
            .iter()
            .rfind(|z| z.faelligkeit.is_some_and(|f| f < faellig) && z.betrag.ist_negativ())
            .map(|z| z.umsatz_id);
        return Ok(Some(Fund {
            schluessel: format!("{AUFGABE_PREIS}:vertrag:{vertrag}:{}", ist.als_cent()),
            art: HinweisArt::Preis,
            umsatz_id: b.id,
            vergleich_id: vorher,
            vertrag_id: Some(vertrag),
            alt: Some(termin.soll),
            neu: Some(ist),
            abstand_monate: Some(v.rhythmus.monate().unwrap_or(0) as i64),
            frist: None,
        }));
    }
    // Ohne Vertrag: wiederkehrende Zahlung – mindestens zwei frühere mit gleichem Betrag in
    // regelmäßigem Abstand, und die neue kommt im selben Abstand, aber höher.
    let reihe: Vec<&Buchung> = alle
        .iter()
        .filter(|o| {
            o.konto_id == b.konto_id
                && o.betrag.ist_negativ()
                && !o.umbuchung
                && frueher(o, b)
                && gleiche_herkunft(o, b)
        })
        .collect();
    let [.., vorletzte, letzte] = reihe.as_slice() else {
        return Ok(None);
    };
    if vorletzte.betrag != letzte.betrag || b.betrag >= letzte.betrag {
        return Ok(None);
    }
    let Some(abstand) = abstand_aus_tagen((letzte.datum - vorletzte.datum).whole_days()) else {
        return Ok(None);
    };
    if abstand_aus_tagen((b.datum - letzte.datum).whole_days()) != Some(abstand) {
        return Ok(None);
    }
    let herkunft = if !b.glaeubiger.is_empty() {
        format!(
            "{}|{}",
            b.glaeubiger.to_lowercase(),
            b.mandat.to_lowercase()
        )
    } else if !b.mandat.is_empty() {
        format!("|{}", b.mandat.to_lowercase())
    } else {
        b.gegenpartei.trim().to_lowercase()
    };
    Ok(Some(Fund {
        schluessel: format!(
            "{AUFGABE_PREIS}:reihe:{}:{herkunft}:{}",
            b.konto_id,
            -b.betrag.als_cent()
        ),
        art: HinweisArt::Preis,
        umsatz_id: b.id,
        vergleich_id: Some(letzte.id),
        vertrag_id: None,
        alt: Some(-letzte.betrag),
        neu: Some(-b.betrag),
        abstand_monate: Some(abstand),
        frist: None,
    }))
}

fn neue_lastschrift_finden(
    h: &Haushalt,
    b: &Buchung,
    alle: &[Buchung],
    beobachtung_tage: i64,
) -> Ergebnis<Option<Fund>> {
    if b.glaeubiger.is_empty() && b.mandat.is_empty() {
        return Ok(None);
    }
    // Gehört die Abbuchung zu einem Vertrag, ist sie bekannt.
    if zahlungen::vertrag_von(h, b.id)?.is_some() {
        return Ok(None);
    }
    let bekannt = alle.iter().any(|o| {
        o.id != b.id
            && frueher(o, b)
            && o.glaeubiger.eq_ignore_ascii_case(&b.glaeubiger)
            && o.mandat.eq_ignore_ascii_case(&b.mandat)
    });
    if bekannt {
        return Ok(None);
    }
    // „Erstmals“ kann das Programm nur sagen, wenn es das Konto schon eine Weile kennt.
    let seit = alle
        .iter()
        .filter(|o| o.konto_id == b.konto_id)
        .map(|o| o.datum)
        .min()
        .unwrap_or(b.datum);
    let anfang: Option<String> = h
        .conn
        .query_row(
            "SELECT anfangsdatum FROM konto WHERE id = ?1",
            params![b.konto_id],
            |r| r.get(0),
        )
        .optional()?;
    let seit = anfang
        .as_deref()
        .and_then(datum::lesen)
        .map_or(seit, |a| a.min(seit));
    if (b.datum - seit).whole_days() < beobachtung_tage {
        return Ok(None);
    }
    Ok(Some(Fund {
        schluessel: format!(
            "{AUFGABE_NEUE_LASTSCHRIFT}:{}:{}",
            b.glaeubiger.to_lowercase(),
            b.mandat.to_lowercase()
        ),
        art: HinweisArt::NeueLastschrift,
        umsatz_id: b.id,
        vergleich_id: None,
        vertrag_id: None,
        alt: None,
        neu: None,
        abstand_monate: None,
        frist: Some(b.datum + Duration::days(RUECKGABE_TAGE)),
    }))
}

/// Legt den Hinweis und seine Aufgabe an – nur, wenn es den Schlüssel noch nicht gibt.
fn melden(h: &Haushalt, f: &Fund) -> Ergebnis<bool> {
    let neu = h.conn.execute(
        "INSERT OR IGNORE INTO waechter_hinweis(schluessel, art, umsatz_id, vergleich_id, vertrag_id,
                alt_cent, neu_cent, abstand_monate, frist, erstellt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            f.schluessel,
            f.art.als_text(),
            f.umsatz_id,
            f.vergleich_id,
            f.vertrag_id,
            f.alt.map(Cent::als_cent),
            f.neu.map(Cent::als_cent),
            f.abstand_monate,
            f.frist.map(datum::iso),
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    if neu == 0 {
        return Ok(false);
    }
    let Some(hinweis) = hinweise_laden(h, Some(&f.schluessel))?.into_iter().next() else {
        return Ok(false);
    };
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &f.schluessel,
            art: f.art.aufgabe(),
            titel: &hinweis.titel,
            text: &hinweis.text,
            wichtig: f.art == HinweisArt::Doppelt,
            faellig: f.frist,
            bezug: Some(Bezug {
                art: "umsatz".into(),
                id: f.umsatz_id,
            }),
            antworten: vec![
                Antwort {
                    kennung: ANTWORT_OK.into(),
                    text: "Ist in Ordnung".into(),
                },
                Antwort {
                    kennung: ANTWORT_SCHREIBEN.into(),
                    text: "Schreiben entwerfen".into(),
                },
            ],
        },
        false,
    )?;
    Ok(true)
}

/// Prüft die neuen Buchungen. `heute` begrenzt den Rückblick: Ältere Abbuchungen als
/// `waechter.rueckblick_tage` werden nicht mehr gemeldet (z. B. beim Einlesen alter Jahre).
pub fn pruefen(h: &Haushalt, neue_umsaetze: &[i64], heute: Tag) -> Ergebnis<usize> {
    if h.ist_nur_lesend() {
        return Ok(0);
    }
    aufraeumen(h)?;
    if neue_umsaetze.is_empty() {
        return Ok(0);
    }
    let rueckblick = einstellung_tage(h, EINSTELLUNG_RUECKBLICK, 3650)?;
    let doppelt_tage = einstellung_tage(h, EINSTELLUNG_DOPPELT_TAGE, 60)?;
    let beobachtung = einstellung_tage(h, EINSTELLUNG_BEOBACHTUNG, 3650)?;
    let alle = vertraege::buchungen(h, None)?;
    let mut gemeldet = 0;
    for b in alle.iter().filter(|b| neue_umsaetze.contains(&b.id)) {
        if b.umbuchung || (heute - b.datum).whole_days() > rueckblick {
            continue;
        }
        if !b.betrag.ist_negativ() {
            continue;
        }
        let doppelt = doppelt_finden(h, b, &alle, doppelt_tage)?;
        let funde = match doppelt {
            Some(d) => vec![Some(d)],
            None => vec![
                preis_finden(h, b, &alle)?,
                neue_lastschrift_finden(h, b, &alle, beobachtung)?,
            ],
        };
        for f in funde.into_iter().flatten() {
            if melden(h, &f)? {
                gemeldet += 1;
            }
        }
    }
    preise_nachpruefen(h)?;
    Ok(gemeldet)
}

/// Aufgaben ohne Hinweis (die Buchung gibt es nicht mehr) erledigen sich von selbst.
fn aufraeumen(h: &Haushalt) -> Ergebnis<()> {
    for a in aufgaben::offene(h)? {
        if !a.art.starts_with("waechter.") {
            continue;
        }
        let da: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM waechter_hinweis w JOIN umsatz u ON u.id = w.umsatz_id
                           WHERE w.schluessel = ?1)",
            params![a.schluessel],
            |r| r.get(0),
        )?;
        if !da {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    Ok(())
}

/// Offene Preis-Hinweise mit Vertrag: Kam inzwischen eine Erstattung und stimmt die Fälligkeit
/// wieder, erledigt sich der Hinweis von selbst.
fn preise_nachpruefen(h: &Haushalt) -> Ergebnis<()> {
    for hinweis in hinweise_laden(h, None)? {
        if hinweis.art != HinweisArt::Preis || hinweis.status != HinweisStatus::Offen {
            continue;
        }
        let Some(vertrag) = hinweis.vertrag_id else {
            continue;
        };
        let alle = zahlungen::zahlungen(h, vertrag)?;
        let Some(faellig) = alle
            .iter()
            .find(|z| z.umsatz_id == hinweis.umsatz_id)
            .and_then(|z| z.faelligkeit)
        else {
            continue;
        };
        let ist: Cent = alle
            .iter()
            .filter(|z| z.faelligkeit == Some(faellig))
            .map(|z| -z.betrag)
            .sum();
        if hinweis.alt.is_some_and(|alt| ist <= alt) {
            status_setzen(h, hinweis.id, HinweisStatus::InOrdnung)?;
            aufgaben::erledigen_per_schluessel(h, &hinweis.schluessel, Quelle::Automatik)?;
        }
    }
    Ok(())
}

fn status_setzen(h: &Haushalt, id: i64, status: HinweisStatus) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE waechter_hinweis SET status = ?2 WHERE id = ?1",
        params![id, status.als_text()],
    )?;
    Ok(())
}

fn hinweise_laden(h: &Haushalt, schluessel: Option<&str>) -> Ergebnis<Vec<Hinweis>> {
    let mut stmt = h.conn.prepare(
        "SELECT w.id, w.schluessel, w.art, w.status, w.umsatz_id, w.vergleich_id, w.vertrag_id,
                w.alt_cent, w.neu_cent, w.abstand_monate, w.frist,
                u.konto_id, u.gegenpartei, u.datum, u.betrag_cent, k.name,
                COALESCE(u.mandatsreferenz, ''), COALESCE(u.glaeubiger_id, ''),
                (SELECT datum FROM umsatz v WHERE v.id = w.vergleich_id),
                (SELECT a.id FROM aufgabe a WHERE a.schluessel = w.schluessel AND a.status = 'offen')
         FROM waechter_hinweis w
         JOIN umsatz u ON u.id = w.umsatz_id
         JOIN konto k ON k.id = u.konto_id
         WHERE ?1 IS NULL OR w.schluessel = ?1
         ORDER BY u.datum DESC, w.id DESC",
    )?;
    let liste = stmt
        .query_map(params![schluessel], |r| {
            let art = HinweisArt::lesen(&r.get::<_, String>(2)?);
            let status: String = r.get(3)?;
            let tag = |i: usize| -> rusqlite::Result<Option<Tag>> {
                Ok(r.get::<_, Option<String>>(i)?
                    .as_deref()
                    .and_then(datum::lesen))
            };
            let cent = |i: usize| -> rusqlite::Result<Option<Cent>> {
                Ok(r.get::<_, Option<i64>>(i)?.map(Cent::new))
            };
            let konto: String = r.get(15)?;
            let mandat: String = r.get(16)?;
            let glaeubiger: String = r.get(17)?;
            let mut hinweis = Hinweis {
                id: r.get(0)?,
                schluessel: r.get(1)?,
                art,
                status: match status.as_str() {
                    "in_ordnung" => HinweisStatus::InOrdnung,
                    "schreiben" => HinweisStatus::Schreiben,
                    _ => HinweisStatus::Offen,
                },
                umsatz_id: r.get(4)?,
                vergleich_id: r.get(5)?,
                vertrag_id: r.get(6)?,
                alt: cent(7)?,
                neu: cent(8)?,
                abstand_monate: r.get(9)?,
                frist: tag(10)?,
                konto_id: r.get(11)?,
                gegenpartei: r.get(12)?,
                datum: tag(13)?.unwrap_or(Tag::MIN),
                betrag: -Cent::new(r.get(14)?),
                titel: String::new(),
                text: String::new(),
                aufgabe_id: r.get(19)?,
            };
            let (titel, text) = beschreiben(&hinweis, &konto, &mandat, &glaeubiger, tag(18)?);
            hinweis.titel = titel;
            hinweis.text = text;
            Ok(hinweis)
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Titel und Text eines Hinweises – nur Tatsachen aus den Daten, keine Tage „bis heute“.
fn beschreiben(
    w: &Hinweis,
    konto: &str,
    mandat: &str,
    glaeubiger: &str,
    vergleich_am: Option<Tag>,
) -> (String, String) {
    let wer = if w.gegenpartei.trim().is_empty() {
        "Unbekannter Empfänger"
    } else {
        w.gegenpartei.trim()
    };
    let frist = w
        .frist
        .map(|f| {
            format!(
                " Eine Lastschrift lässt sich acht Wochen lang bei der Bank zurückgeben – hier bis {}.",
                datum::anzeigen(f)
            )
        })
        .unwrap_or_default();
    match w.art {
        HinweisArt::NeueLastschrift => {
            let mut merkmale = Vec::new();
            if !mandat.is_empty() {
                merkmale.push(format!("Mandat {mandat}"));
            }
            if !glaeubiger.is_empty() {
                merkmale.push(format!("Gläubiger-ID {glaeubiger}"));
            }
            (
                format!("Neue Lastschrift: {wer} {}", w.betrag.anzeigen()),
                format!(
                    "Am {} erstmals von {konto} abgebucht ({}).{frist}",
                    datum::anzeigen(w.datum),
                    merkmale.join(", ")
                ),
            )
        }
        HinweisArt::Doppelt => {
            let erste = vergleich_am.unwrap_or(w.datum);
            let wann = if erste == w.datum {
                format!("Am {} zweimal", datum::anzeigen(w.datum))
            } else {
                format!(
                    "Am {} und am {} je",
                    datum::anzeigen(erste.min(w.datum)),
                    datum::anzeigen(erste.max(w.datum))
                )
            };
            (
                format!("Doppelte Abbuchung? {wer} {}", w.betrag.anzeigen()),
                format!(
                    "{wann} {} von {konto} abgebucht.{frist}",
                    w.betrag.anzeigen()
                ),
            )
        }
        HinweisArt::Preis => {
            let alt = w.alt.unwrap_or_default();
            let neu = w.neu.unwrap_or(w.betrag);
            (
                format!("Preiserhöhung: {wer}"),
                format!(
                    "{} statt {} seit {}: {}. Bei einer Preiserhöhung gibt es oft ein Sonderkündigungsrecht – bitte prüfen.",
                    neu.anzeigen(),
                    alt.anzeigen(),
                    datum::anzeigen(w.datum),
                    mehrkosten_text(neu - alt, w.abstand_monate.unwrap_or(0))
                ),
            )
        }
    }
}

/// Hinweise für den Bereich Verträge: offene und solche mit entworfenem Schreiben, neueste zuerst.
pub fn hinweise(h: &Haushalt) -> Ergebnis<Vec<Hinweis>> {
    Ok(hinweise_laden(h, None)?
        .into_iter()
        .filter(|w| w.status != HinweisStatus::InOrdnung)
        .collect())
}

/// Alle Hinweise, auch die abgehakten (für Tests und Historie).
pub fn alle_hinweise(h: &Haushalt) -> Ergebnis<Vec<Hinweis>> {
    hinweise_laden(h, None)
}

fn hinweis(h: &Haushalt, id: i64) -> Ergebnis<Hinweis> {
    hinweise_laden(h, None)?
        .into_iter()
        .find(|w| w.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diesen Hinweis gibt es nicht mehr.".into()))
}

/// Antwort auf eine Aufgabe `waechter.*` (aus „Zu erledigen“ oder dem Bereich Verträge).
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    let Some(w) = hinweise_laden(h, Some(&aufgabe.schluessel))?
        .into_iter()
        .next()
    else {
        return Ok(());
    };
    match antwort {
        Some(ANTWORT_SCHREIBEN) => status_setzen(h, w.id, HinweisStatus::Schreiben),
        _ => abhaken(h, &w),
    }
}

/// „Ist in Ordnung“: Der Hinweis ist erledigt. Bei einer Preiserhöhung mit Vertrag gilt der neue
/// Betrag ab dieser Fälligkeit als vereinbart (neue Kondition, Planposten angepasst).
fn abhaken(h: &Haushalt, w: &Hinweis) -> Ergebnis<()> {
    let war_offen = w.status == HinweisStatus::Offen;
    status_setzen(h, w.id, HinweisStatus::InOrdnung)?;
    if w.art == HinweisArt::Preis
        && war_offen
        && let (Some(vertrag), Some(neu)) = (w.vertrag_id, w.neu)
    {
        let ab = zahlungen::zahlungen(h, vertrag)?
            .iter()
            .find(|z| z.umsatz_id == w.umsatz_id)
            .and_then(|z| z.faelligkeit)
            .unwrap_or(w.datum);
        vertraege::rate_aendern_ab(h, vertrag, ab, neu, Quelle::Hand)?;
    }
    Ok(())
}

/// „Ist in Ordnung“ aus dem Bereich Verträge.
pub fn in_ordnung(h: &Haushalt, hinweis_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let w = hinweis(h, hinweis_id)?;
    match w.aufgabe_id {
        Some(aufgabe) => aufgaben::beantworten(h, aufgabe, Some(ANTWORT_OK), Quelle::Hand),
        None => {
            // Nach einem entworfenen Schreiben: nur noch abhaken, nichts am Vertrag ändern.
            status_setzen(h, w.id, HinweisStatus::InOrdnung)
        }
    }
}

/// „Schreiben entwerfen“: Entwurf mit den Fakten aus den Daten. Verschickt wird nichts.
/// Die Aufgabe in „Zu erledigen“ ist damit beantwortet; der Hinweis bleibt im Bereich Verträge
/// stehen, bis er abgehakt wird.
pub fn schreiben_entwerfen(h: &Haushalt, hinweis_id: i64, heute: Tag) -> Ergebnis<Schreiben> {
    let w = hinweis(h, hinweis_id)?;
    if let Some(aufgabe) = w.aufgabe_id
        && !h.ist_nur_lesend()
    {
        aufgaben::beantworten(h, aufgabe, Some(ANTWORT_SCHREIBEN), Quelle::Hand)?;
    }
    briefe::zum_hinweis(h, &w, heute)
}
