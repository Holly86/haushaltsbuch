//! U2 · Foto eines Zählerstands → Ablesung mit dem Foto als Beleg (docs/PLAN-SCHRITT-5.md).
//!
//! Zwei Wege, ein Ablauf:
//! - **Eingang**: Ein Dokument der Art „zaehler“ („Foto eines Zählerstands“) ruft über
//!   `dokumente::abgelegt` den Haken [`dokument_abgelegt`].
//! - **Beim Zähler** („Foto ablesen“, [`foto_ablesen`]): Die Datei geht ebenfalls über den Eingang
//!   (Art vorgegeben); der Zähler ist über den Fingerabdruck der Datei vorgewählt.
//!
//! Ablauf ([`auswerten`]): Text holen (gespeicherter Text, PDF-Text oder Texterkennung von Windows) →
//! Zähler bestimmen (vorgewählt, Zählernummer im Text, sonst eindeutig über die Einheit oder weil es
//! nur einen gibt) → Kandidaten lesen und bewerten ([`super::foto`]). Genau ein plausibler Stand und
//! ein eindeutiger Zähler → Ablesung am Aufnahmetag (EXIF, sonst Eingangstag) mit dem Foto als Beleg.
//! Sonst eine Rückfrage `energie.foto` mit Vorschlägen (Zähler wählen, Stand wählen, selbst eintragen);
//! ist die KI eingeschaltet, darf sie einen der gelesenen Stände vorschlagen ([`super::foto_ki`]).
//! Mehrfach aufrufbar: Was eingetragen oder entschieden ist, bleibt; nichts entsteht doppelt.

use super::foto::{self, Bewertung, Kandidat, NummerTreffer};
use super::{Ablesung, Zaehler, menge_zeigen};
use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::besitz::ansicht::Angabe;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::sperre::zeit_lesen;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use time::{Duration, OffsetDateTime};

/// Art der Rückfrage „Zählerfoto: welcher Zähler / welcher Stand?“.
pub const ART_FOTO: &str = "energie.foto";
/// Dokumentart im Eingang.
pub const DOKUMENTART: &str = "zaehler";
/// Einstellung: Verbrauch je Tag höchstens so viel-mal so hoch wie bisher.
pub const EINSTELLUNG_FACH: &str = "energie.foto_hoechstens_fach";
/// Größere Bilder werden im Panel nicht gezeigt (nur „Original öffnen“).
const BILD_HOECHSTENS: usize = 20 * 1024 * 1024;

thread_local! {
    /// Schlüssel der Rückfrage, deren Antwort gerade verarbeitet wird: Sie erledigt
    /// `aufgaben::beantworten` selbst und darf hier nicht angefasst werden.
    static BEANTWORTET: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn schluessel_zaehler(dokument_id: i64) -> String {
    format!("energie:foto:{dokument_id}:zaehler")
}

fn schluessel_stand(dokument_id: i64) -> String {
    format!("energie:foto:{dokument_id}:stand")
}

fn aufraeumen(h: &Haushalt, schluessel: &str) -> Ergebnis<()> {
    let gerade = BEANTWORTET.with(|b| b.borrow().as_deref() == Some(schluessel));
    if !gerade {
        aufgaben::erledigen_per_schluessel(h, schluessel, Quelle::Automatik)?;
    }
    Ok(())
}

// ───────────────────────── Gespeicherter Stand ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
struct Foto {
    dokument_id: i64,
    zaehler_id: Option<i64>,
    tag: Tag,
    /// Aufnahmedatum aus dem Foto (sonst Eingangstag).
    aus_foto: bool,
    ablesung_id: Option<i64>,
    status: String,
    satz: String,
}

fn foto_laden(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<Foto>> {
    Ok(h.conn
        .query_row(
            "SELECT zaehler_id, tag, tag_herkunft, ablesung_id, status, satz FROM zaehler_foto WHERE dokument_id = ?1",
            params![dokument_id],
            |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                ))
            },
        )
        .optional()?
        .and_then(|(zaehler_id, tag, herkunft, ablesung_id, status, satz)| {
            Some(Foto {
                dokument_id,
                zaehler_id,
                tag: datum::lesen(&tag)?,
                aus_foto: herkunft == "foto",
                ablesung_id,
                status,
                satz,
            })
        }))
}

fn foto_speichern(h: &Haushalt, f: &Foto) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO zaehler_foto(dokument_id, zaehler_id, tag, tag_herkunft, ablesung_id, status, satz)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(dokument_id) DO UPDATE SET zaehler_id = excluded.zaehler_id, tag = excluded.tag,
             tag_herkunft = excluded.tag_herkunft, ablesung_id = excluded.ablesung_id,
             status = excluded.status, satz = excluded.satz",
        params![
            f.dokument_id,
            f.zaehler_id,
            datum::iso(f.tag),
            if f.aus_foto { "foto" } else { "eingang" },
            f.ablesung_id,
            f.status,
            f.satz
        ],
    )?;
    Ok(())
}

/// Foto der Ablesung (Kennung des Dokuments), falls es eins gibt.
pub fn foto_zur_ablesung(h: &Haushalt, ablesung_id: i64) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT dokument_id FROM zaehler_foto WHERE ablesung_id = ?1 ORDER BY dokument_id DESC LIMIT 1",
            params![ablesung_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// Wird eine Ablesung entfernt, ist ihr Foto kein Beleg mehr; der Stand kann neu eingetragen werden.
pub(crate) fn ablesung_entfernt(h: &Haushalt, ablesung_id: i64) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE zaehler_foto SET ablesung_id = NULL, status = 'selbst',
             satz = 'Die Ablesung zu diesem Foto wurde entfernt. Der Stand lässt sich beim Zähler mit „Foto ablesen“ neu eintragen.'
         WHERE ablesung_id = ?1",
        params![ablesung_id],
    )?;
    Ok(())
}

// ───────────────────────── Tag der Ablesung ─────────────────────────

fn eingangstag(eingegangen: &str) -> Option<Tag> {
    let t = zeit_lesen(eingegangen)?;
    let lokal = time::UtcOffset::current_local_offset()
        .map(|o| t.to_offset(o))
        .unwrap_or(t);
    Some(lokal.date())
}

/// Aufnahmetag aus dem Foto (EXIF), wenn er glaubwürdig ist (nicht nach dem Eingang); sonst der
/// Eingangstag. `true` = aus dem Foto.
pub fn ablesetag(inhalt: &[u8], eingang: Tag) -> (Tag, bool) {
    match super::exif::aufnahme(inhalt).map(|z| z.date()) {
        // Ein Tag Spielraum: Die Kamera kennt nur Ortszeit, der Eingang wird in UTC gespeichert.
        Some(tag) if tag <= eingang + Duration::days(1) => (tag, true),
        _ => (eingang, false),
    }
}

fn tag_text(f: &Foto) -> String {
    format!(
        "{} ({})",
        datum::anzeigen(f.tag),
        if f.aus_foto {
            "Aufnahmedatum des Fotos"
        } else {
            "Eingangstag; im Foto stand kein Aufnahmedatum"
        }
    )
}

// ───────────────────────── Eingang ─────────────────────────

/// Haken des Eingangs (über `energie::dokument_abgelegt`). Rückgabe: ein Satz für die Oberfläche.
pub fn dokument_abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Option<String>> {
    if art != DOKUMENTART || h.ist_nur_lesend() {
        return Ok(None);
    }
    let alt = foto_laden(h, dokument_id)?;
    if let Some(f) = &alt
        && matches!(f.status.as_str(), "eingetragen" | "selbst")
    {
        return Ok(Some(f.satz.clone()));
    }
    let (inhalt, eingegangen, hash): (Vec<u8>, String, String) = h.conn.query_row(
        "SELECT inhalt, eingegangen, hash FROM dokument WHERE id = ?1",
        params![dokument_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let vorwahl: Option<i64> = h
        .conn
        .query_row(
            "SELECT zaehler_id FROM zaehler_foto_vorwahl WHERE hash = ?1",
            params![hash],
            |r| r.get(0),
        )
        .optional()?;
    let eingang = eingangstag(&eingegangen).unwrap_or_else(|| crate::plan::heute(h));
    let mut f = match alt {
        Some(f) => f,
        None => {
            let (tag, aus_foto) = ablesetag(&inhalt, eingang);
            Foto {
                dokument_id,
                zaehler_id: None,
                tag,
                aus_foto,
                ablesung_id: None,
                status: "offen".into(),
                satz: String::new(),
            }
        }
    };
    if f.zaehler_id.is_none() {
        f.zaehler_id = vorwahl;
    }
    let text = crate::besitz::dokument_text(h, dokument_id)?;
    auswerten(h, &mut f, &text)?;
    foto_speichern(h, &f)?;
    Ok(Some(f.satz))
}

fn aktiver_zaehler(liste: &[Zaehler], id: Option<i64>) -> Option<&Zaehler> {
    id.and_then(|id| liste.iter().find(|z| z.id == id))
}

fn zaehler_text(z: &Zaehler) -> String {
    if z.nummer.is_empty() {
        z.name.clone()
    } else {
        format!("{} · Zähler {}", z.name, z.nummer)
    }
}

fn antwort(kennung: String, text: String) -> Antwort {
    Antwort { kennung, text }
}

fn bezug(dokument_id: i64) -> Option<Bezug> {
    Some(Bezug {
        art: "dokument".into(),
        id: dokument_id,
    })
}

/// Liest das Foto aus und trägt ein oder fragt nach. Setzt Status und Satz von `f`.
fn auswerten(h: &Haushalt, f: &mut Foto, text: &str) -> Ergebnis<()> {
    let liste = super::zaehler_liste(h)?;
    if liste.is_empty() {
        f.status = "offen".into();
        f.satz = "Es gibt noch keinen Zähler. Bitte unter Besitz › Energie einen Zähler anlegen und dort mit „Foto ablesen“ dieses Foto wählen.".into();
        aufraeumen(h, &schluessel_zaehler(f.dokument_id))?;
        aufraeumen(h, &schluessel_stand(f.dokument_id))?;
        return Ok(());
    }
    let nummern: Vec<&str> = liste.iter().map(|z| z.nummer.as_str()).collect();
    let z = match aktiver_zaehler(&liste, f.zaehler_id) {
        Some(z) => z,
        None => match zaehler_bestimmen(&liste, text) {
            Ok(z) => z,
            Err((hinweis, auswahl)) => {
                f.zaehler_id = None;
                zaehler_fragen(h, f, &hinweis, &auswahl, text, &nummern)?;
                return Ok(());
            }
        },
    };
    f.zaehler_id = Some(z.id);
    aufraeumen(h, &schluessel_zaehler(f.dokument_id))?;
    let ablesungen: Vec<Ablesung> = super::ablesungen(h, z.id)?
        .into_iter()
        .map(|(_, a)| a)
        .collect();
    let fach = crate::besitz::zahl_einstellung(h, EINSTELLUNG_FACH)?;
    let zaehler_einheit = foto::einheit_normal(&z.einheit);
    let bewertet: Vec<(Kandidat, Bewertung)> = foto::kandidaten(text, &nummern)
        .into_iter()
        .filter(|k| {
            k.einheit.is_none() || zaehler_einheit.is_none() || k.einheit == zaehler_einheit
        })
        .map(|k| {
            let b = foto::bewerten(k.wert, f.tag, &ablesungen, fach, &z.einheit);
            (k, b)
        })
        .collect();
    let plausibel: Vec<&Kandidat> = bewertet
        .iter()
        .filter(|(_, b)| *b == Bewertung::Plausibel)
        .map(|(k, _)| k)
        .collect();
    if let [k] = plausibel.as_slice() {
        eintragen(h, f, z, k.wert, Quelle::Automatik, "")?;
        return Ok(());
    }
    // Nicht eindeutig: Die KI darf (wenn eingeschaltet) einen der gelesenen Stände vorschlagen.
    let waehlbar: Vec<Kandidat> = bewertet
        .iter()
        .filter(|(_, b)| b.waehlbar())
        .map(|(k, _)| k.clone())
        .collect();
    let ki = if waehlbar.len() > 1 {
        super::foto_ki::vorschlagen(h, f.dokument_id, text, &waehlbar)?
    } else {
        None
    };
    stand_fragen(h, f, z, &bewertet, ki.as_ref())
}

/// Der Zähler zum Foto – oder (Hinweis, Auswahl) für die Rückfrage.
fn zaehler_bestimmen<'a>(
    liste: &'a [Zaehler],
    text: &str,
) -> Result<&'a Zaehler, (String, Vec<&'a Zaehler>)> {
    let paare: Vec<(i64, &str)> = liste.iter().map(|z| (z.id, z.nummer.as_str())).collect();
    let alle: Vec<&Zaehler> = liste.iter().collect();
    match foto::nummer_suchen(text, &paare) {
        NummerTreffer::Zaehler(ids) if ids.len() == 1 => Ok(liste
            .iter()
            .find(|z| z.id == ids[0])
            .expect("aus der Liste")),
        NummerTreffer::Zaehler(ids) => Err((
            "Die Zählernummer im Foto passt zu mehreren Zählern.".into(),
            liste.iter().filter(|z| ids.contains(&z.id)).collect(),
        )),
        NummerTreffer::Fremd(nummer) => Err((
            format!("Die Zählernummer „{nummer}“ im Foto passt zu keinem eingetragenen Zähler."),
            alle,
        )),
        NummerTreffer::Keine => {
            let nummern: Vec<&str> = liste.iter().map(|z| z.nummer.as_str()).collect();
            let einheiten: Vec<&str> = foto::kandidaten(text, &nummern)
                .into_iter()
                .filter_map(|k| k.einheit)
                .collect();
            let passend: Vec<&Zaehler> = if einheiten.is_empty() {
                alle.clone()
            } else {
                liste
                    .iter()
                    .filter(|z| {
                        foto::einheit_normal(&z.einheit).is_some_and(|e| einheiten.contains(&e))
                    })
                    .collect()
            };
            match passend.as_slice() {
                [z] => Ok(z),
                [] => Err((
                    format!(
                        "Die Einheit im Foto ({}) passt zu keinem eingetragenen Zähler.",
                        einheiten[0]
                    ),
                    alle,
                )),
                _ => Err((
                    "Im Foto ist keine Zählernummer zu erkennen.".into(),
                    passend,
                )),
            }
        }
    }
}

fn gelesen_text(kandidaten: &[Kandidat]) -> String {
    kandidaten
        .iter()
        .map(|k| format!("„{}“", k.roh))
        .collect::<Vec<_>>()
        .join(", ")
}

fn zaehler_fragen(
    h: &Haushalt,
    f: &mut Foto,
    hinweis: &str,
    auswahl: &[&Zaehler],
    text: &str,
    nummern: &[&str],
) -> Ergebnis<()> {
    let k = foto::kandidaten(text, nummern);
    let gelesen = if k.is_empty() {
        String::new()
    } else {
        format!(" Gelesen: {}.", gelesen_text(&k))
    };
    let frage = format!(
        "Foto eines Zählerstands vom {}: {hinweis}{gelesen} Zu welchem Zähler gehört es?",
        datum::anzeigen(f.tag)
    );
    let mut antworten: Vec<Antwort> = auswahl
        .iter()
        .map(|z| antwort(format!("zaehler:{}", z.id), zaehler_text(z)))
        .collect();
    antworten.push(antwort("selbst".into(), "Selbst eintragen".into()));
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel_zaehler(f.dokument_id),
            art: ART_FOTO,
            titel: "Zählerfoto: welcher Zähler?",
            text: &frage,
            wichtig: false,
            faellig: None,
            bezug: bezug(f.dokument_id),
            antworten,
        },
        false,
    )?;
    aufraeumen(h, &schluessel_stand(f.dokument_id))?;
    f.status = "rueckfrage".into();
    f.satz = format!("{hinweis} Rückfrage: Zu welchem Zähler gehört das Foto?");
    Ok(())
}

fn stand_fragen(
    h: &Haushalt,
    f: &mut Foto,
    z: &Zaehler,
    bewertet: &[(Kandidat, Bewertung)],
    ki: Option<&Kandidat>,
) -> Ergebnis<()> {
    let plausibel = bewertet
        .iter()
        .filter(|(_, b)| *b == Bewertung::Plausibel)
        .count();
    let beschreibung = |(k, b): &(Kandidat, Bewertung)| match b.grund() {
        Some(g) => format!("{} ({g})", menge_zeigen(k.wert, &z.einheit)),
        None => menge_zeigen(k.wert, &z.einheit),
    };
    let lage = if bewertet.is_empty() {
        "Im Foto wurde kein Zählerstand erkannt.".to_string()
    } else if plausibel > 1 {
        format!(
            "Mehrere Zahlen kommen als Stand in Frage: {}.",
            bewertet
                .iter()
                .filter(|(_, b)| *b == Bewertung::Plausibel)
                .map(beschreibung)
                .collect::<Vec<_>>()
                .join(", ")
        )
    } else {
        format!(
            "Gelesen: {}.",
            bewertet
                .iter()
                .map(beschreibung)
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let mut antworten = Vec::new();
    if let Some(k) = ki {
        antworten.push(antwort(
            format!("stand:{}", k.wert),
            format!("{} (Vorschlag der KI)", menge_zeigen(k.wert, &z.einheit)),
        ));
    }
    for (k, b) in bewertet {
        if !b.waehlbar() || ki.is_some_and(|x| x.wert == k.wert) {
            continue;
        }
        antworten.push(antwort(
            format!("stand:{}", k.wert),
            match b {
                Bewertung::AndererStand(_) => {
                    format!(
                        "{} (ersetzt den eingetragenen)",
                        menge_zeigen(k.wert, &z.einheit)
                    )
                }
                _ => menge_zeigen(k.wert, &z.einheit),
            },
        ));
    }
    let frage_ende = if antworten.is_empty() {
        "Bitte den Stand selbst eintragen."
    } else {
        "Welcher Stand stimmt?"
    };
    antworten.push(antwort("selbst".into(), "Selbst eintragen".into()));
    let frage = format!(
        "Foto vom {} für „{}“: {lage} {frage_ende}",
        datum::anzeigen(f.tag),
        z.name
    );
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel_stand(f.dokument_id),
            art: ART_FOTO,
            titel: &format!("Zählerfoto: Stand für „{}“ prüfen", z.name),
            text: &frage,
            wichtig: false,
            faellig: None,
            bezug: bezug(f.dokument_id),
            antworten,
        },
        false,
    )?;
    f.status = "rueckfrage".into();
    f.satz = format!(
        "Zählerfoto für „{}“: {lage} Rückfrage: {frage_ende}",
        z.name
    );
    Ok(())
}

/// Trägt die Ablesung ein und verknüpft das Foto als Beleg.
fn eintragen(
    h: &Haushalt,
    f: &mut Foto,
    z: &Zaehler,
    wert: i64,
    quelle: Quelle,
    wie: &str,
) -> Ergebnis<()> {
    let schon_gleich: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM zaehler_ablesung WHERE zaehler_id = ?1 AND datum = ?2 AND stand = ?3)",
        params![z.id, datum::iso(f.tag), wert],
        |r| r.get(0),
    )?;
    let id = super::ablesung_speichern(h, z.id, f.tag, wert, quelle)?;
    f.zaehler_id = Some(z.id);
    f.ablesung_id = Some(id);
    f.status = "eingetragen".into();
    f.satz = if schon_gleich {
        format!(
            "Zählerstand {} vom {} bei „{}“ stimmt mit der eingetragenen Ablesung überein; das Foto ist jetzt ihr Beleg.",
            menge_zeigen(wert, &z.einheit),
            tag_text(f),
            z.name
        )
    } else {
        format!(
            "Zählerstand {} vom {} bei „{}“{wie} eingetragen; das Foto ist der Beleg.",
            menge_zeigen(wert, &z.einheit),
            tag_text(f),
            z.name
        )
    };
    aufraeumen(h, &schluessel_zaehler(f.dokument_id))?;
    aufraeumen(h, &schluessel_stand(f.dokument_id))?;
    Ok(())
}

/// Die Eingangszeile zeigt danach den neuen Satz (Eingang und Zähler teilen einen Stand).
fn eingang_aktualisieren(h: &Haushalt, dokument_id: i64) -> Ergebnis<()> {
    crate::eingang::erneut_versuchen(h, dokument_id)?;
    Ok(())
}

/// Antwort auf eine Rückfrage `energie.foto` (über `energie::aufgabe_beantwortet`).
pub fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    let Some(dokument_id) = aufgabe
        .bezug
        .as_ref()
        .filter(|b| b.art == "dokument")
        .map(|b| b.id)
    else {
        return Ok(());
    };
    let Some(mut f) = foto_laden(h, dokument_id)? else {
        return Ok(());
    };
    struct Zurueck;
    impl Drop for Zurueck {
        fn drop(&mut self) {
            BEANTWORTET.with(|b| *b.borrow_mut() = None);
        }
    }
    BEANTWORTET.with(|b| *b.borrow_mut() = Some(aufgabe.schluessel.clone()));
    let _zurueck = Zurueck;
    let liste = super::zaehler_liste(h)?;
    match antwort {
        Some(a) if a.starts_with("zaehler:") => {
            let id: Option<i64> = a["zaehler:".len()..].parse().ok();
            if aktiver_zaehler(&liste, id).is_none() {
                return Err(Fehler::Ungueltig(
                    "Diesen Zähler gibt es nicht mehr.".into(),
                ));
            }
            f.zaehler_id = id;
            let text = crate::besitz::dokument_text(h, dokument_id)?;
            auswerten(h, &mut f, &text)?;
        }
        Some(a) if a.starts_with("stand:") => {
            let wert: i64 = a["stand:".len()..]
                .parse()
                .map_err(|_| Fehler::Ungueltig("Diese Antwort passt nicht zur Frage.".into()))?;
            let z = aktiver_zaehler(&liste, f.zaehler_id)
                .ok_or_else(|| Fehler::Ungueltig("Diesen Zähler gibt es nicht mehr.".into()))?
                .clone();
            eintragen(h, &mut f, &z, wert, Quelle::Hand, " nach Rückfrage")?;
        }
        _ => {
            f.status = "selbst".into();
            f.satz = "Der Stand wird selbst eingetragen: beim Zähler unter Besitz › Energie mit „Foto ablesen“ (das Foto bleibt im Eingang).".into();
            aufraeumen(h, &schluessel_zaehler(dokument_id))?;
            aufraeumen(h, &schluessel_stand(dokument_id))?;
        }
    }
    foto_speichern(h, &f)?;
    eingang_aktualisieren(h, dokument_id)
}

// ───────────────────────── Beim Zähler: „Foto ablesen“ ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FotoRueckfrage {
    pub aufgabe_id: i64,
    pub frage: String,
    pub antworten: Vec<Antwort>,
}

/// Was aus einem Zählerfoto geworden ist – für das Panel beim Zähler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FotoErgebnis {
    pub dokument_id: i64,
    pub zaehler_id: Option<i64>,
    /// Fertiger Satz.
    pub satz: String,
    /// `gut` (eingetragen), `achtung` (Rückfrage) oder `info`.
    pub ton: &'static str,
    /// Die Datei war schon im Eingang.
    pub schon_da: bool,
    pub rueckfrage: Option<FotoRueckfrage>,
    /// Stand von Hand eintragen anbieten (mit dem Foto als Beleg).
    pub selbst_eintragen: bool,
    /// Vorbelegung für „Tag“: Aufnahme- oder Eingangstag.
    pub tag: String,
}

/// Der Stand eines Zählerfotos für die Oberfläche.
pub fn ergebnis(h: &Haushalt, dokument_id: i64) -> Ergebnis<FotoErgebnis> {
    let f = foto_laden(h, dokument_id)?
        .ok_or_else(|| Fehler::Ungueltig("Zu diesem Dokument gibt es kein Zählerfoto.".into()))?;
    let rueckfrage = aufgaben::offene(h)?
        .into_iter()
        .find(|a| {
            a.art == ART_FOTO
                && a.bezug
                    .as_ref()
                    .is_some_and(|b| b.art == "dokument" && b.id == dokument_id)
        })
        .map(|a| FotoRueckfrage {
            aufgabe_id: a.id,
            frage: a.text,
            antworten: a.antworten,
        });
    Ok(FotoErgebnis {
        dokument_id,
        zaehler_id: f.zaehler_id,
        satz: f.satz,
        ton: match f.status.as_str() {
            "eingetragen" => "gut",
            "rueckfrage" => "achtung",
            _ => "info",
        },
        schon_da: false,
        selbst_eintragen: matches!(f.status.as_str(), "rueckfrage" | "selbst" | "offen"),
        rueckfrage,
        tag: datum::anzeigen(f.tag),
    })
}

fn fingerabdruck(inhalt: &[u8]) -> String {
    Sha256::digest(inhalt)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// „Foto ablesen“ beim Zähler: Die Datei geht über den Eingang (Art „Foto eines Zählerstands“),
/// der Zähler ist vorgewählt. `text`: schon erkannter Text (Tests, Anbindungen); sonst liest die
/// Texterkennung von Windows.
pub fn foto_ablesen(
    h: &Haushalt,
    zaehler_id: i64,
    inhalt: &[u8],
    dateiname: &str,
    zeit: OffsetDateTime,
    text: Option<&str>,
) -> Ergebnis<FotoErgebnis> {
    h.schreibbar()?;
    if aktiver_zaehler(&super::zaehler_liste(h)?, Some(zaehler_id)).is_none() {
        return Err(Fehler::Ungueltig(
            "Diesen Zähler gibt es nicht mehr.".into(),
        ));
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO zaehler_foto_vorwahl(hash, zaehler_id) VALUES (?1, ?2)
         ON CONFLICT(hash) DO UPDATE SET zaehler_id = excluded.zaehler_id",
        params![fingerabdruck(inhalt), zaehler_id],
    )?;
    let v = crate::eingang::aufnehmen_mit(
        h,
        inhalt,
        dateiname,
        zeit,
        &crate::eingang::Mitgegeben {
            quelle: String::new(),
            text: text.map(str::to_string),
            art: Some(DOKUMENTART.into()),
        },
    )?;
    if !v.schon_da {
        let e = ergebnis(h, v.dokument_id)?;
        schritt.commit()?;
        return Ok(e);
    }
    // Die Datei war schon im Eingang.
    if v.art != DOKUMENTART {
        schritt.commit()?;
        return Ok(FotoErgebnis {
            dokument_id: v.dokument_id,
            zaehler_id: None,
            satz: format!(
                "{} Dort ist sie nicht als Foto eines Zählerstands abgelegt.",
                v.text
            ),
            ton: "info",
            schon_da: true,
            rueckfrage: None,
            selbst_eintragen: false,
            tag: String::new(),
        });
    }
    if let Some(mut f) = foto_laden(h, v.dokument_id)?
        && matches!(f.status.as_str(), "offen" | "rueckfrage")
        && f.zaehler_id != Some(zaehler_id)
    {
        f.zaehler_id = Some(zaehler_id);
        foto_speichern(h, &f)?;
        eingang_aktualisieren(h, v.dokument_id)?;
    }
    let mut e = ergebnis(h, v.dokument_id)?;
    e.schon_da = true;
    e.satz = format!("Dieses Foto ist schon im Eingang. {}", e.satz);
    schritt.commit()?;
    Ok(e)
}

/// Wie [`foto_ablesen`] für eine Datei auf der Festplatte (Dateiauswahl beim Zähler).
pub fn foto_ablesen_von_pfad(
    h: &Haushalt,
    zaehler_id: i64,
    pfad: &std::path::Path,
) -> Ergebnis<FotoErgebnis> {
    let name = pfad
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Zählerfoto".into());
    let unlesbar = || Fehler::Ungueltig(format!("„{name}“ ließ sich nicht lesen."));
    let groesse = std::fs::metadata(pfad).map_err(|_| unlesbar())?.len();
    if groesse > crate::eingang::HOECHSTGROESSE {
        return Err(Fehler::Ungueltig(format!(
            "„{name}“ ist größer als 50 MB und wurde nicht aufgenommen."
        )));
    }
    let inhalt = std::fs::read(pfad).map_err(|_| unlesbar())?;
    foto_ablesen(
        h,
        zaehler_id,
        &inhalt,
        &name,
        OffsetDateTime::now_utc(),
        None,
    )
}

/// Stand von Hand eintragen – mit dem Foto als Beleg (nach „Selbst eintragen“ oder statt der Rückfrage).
pub fn foto_eintragen(
    h: &Haushalt,
    dokument_id: i64,
    zaehler_id: i64,
    tag: &str,
    stand: &str,
) -> Ergebnis<FotoErgebnis> {
    h.schreibbar()?;
    let mut f = foto_laden(h, dokument_id)?
        .ok_or_else(|| Fehler::Ungueltig("Zu diesem Dokument gibt es kein Zählerfoto.".into()))?;
    let z = aktiver_zaehler(&super::zaehler_liste(h)?, Some(zaehler_id))
        .ok_or_else(|| Fehler::Ungueltig("Diesen Zähler gibt es nicht mehr.".into()))?
        .clone();
    let neuer_tag = super::tag_pflicht(tag, "den Tag der Ablesung")?;
    let wert = super::stand_lesen(stand).ok_or_else(|| {
        Fehler::Ungueltig("Den Zählerstand bitte als Zahl angeben, z. B. 43.920,5.".into())
    })?;
    let schritt = h.schritt()?;
    if neuer_tag != f.tag {
        f.tag = neuer_tag;
        f.aus_foto = false;
    }
    eintragen(h, &mut f, &z, wert, Quelle::Hand, " von Hand")?;
    if !f.aus_foto {
        f.satz = format!(
            "Zählerstand {} vom {} bei „{}“ von Hand eingetragen; das Foto ist der Beleg.",
            menge_zeigen(wert, &z.einheit),
            datum::anzeigen(f.tag),
            z.name
        );
    }
    foto_speichern(h, &f)?;
    eingang_aktualisieren(h, dokument_id)?;
    let e = ergebnis(h, dokument_id)?;
    schritt.commit()?;
    Ok(e)
}

/// Antwort aus dem Panel beim Zähler; danach der neue Stand des Fotos.
pub fn foto_antworten(h: &Haushalt, aufgabe_id: i64, antwort: &str) -> Ergebnis<FotoErgebnis> {
    let aufgabe = aufgaben::offene(h)?
        .into_iter()
        .find(|a| a.id == aufgabe_id && a.art == ART_FOTO)
        .ok_or_else(|| Fehler::Ungueltig("Diese Rückfrage ist schon beantwortet.".into()))?;
    let dokument_id = aufgabe
        .bezug
        .as_ref()
        .map(|b| b.id)
        .ok_or_else(|| Fehler::Ungueltig("Diese Rückfrage gehört zu keinem Foto.".into()))?;
    aufgaben::beantworten(h, aufgabe_id, Some(antwort), Quelle::Hand)?;
    ergebnis(h, dokument_id)
}

// ───────────────────────── Foto ansehen ─────────────────────────

/// Das Foto im Panel: Bild (als data-URL), Angaben, Satz und gelesener Text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FotoAnsicht {
    pub dokument_id: i64,
    pub titel: String,
    pub angaben: Vec<Angabe>,
    /// `data:image/jpeg;base64,…` – nur bei JPEG/PNG bis 20 MB.
    pub bild: Option<String>,
    /// Warum kein Bild gezeigt wird.
    pub hinweis: Option<String>,
    pub satz: String,
    /// Von der Texterkennung gelesener Text (leer, wenn keiner da ist).
    pub text: String,
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 (Standardalphabet, mit Auffüllung) für data-URLs.
pub(crate) fn base64(daten: &[u8]) -> String {
    let mut s = String::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let b = [
            block[0],
            *block.get(1).unwrap_or(&0),
            *block.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= block.len() {
                s.push(BASE64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

pub fn foto_ansicht(h: &Haushalt, dokument_id: i64) -> Ergebnis<FotoAnsicht> {
    let (dateiname, medientyp, groesse, inhalt, text): (
        String,
        String,
        i64,
        Vec<u8>,
        Option<String>,
    ) = h
        .conn
        .query_row(
            "SELECT dateiname, medientyp, groesse, inhalt, text FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Dokument gibt es nicht mehr.".into()))?;
    let f = foto_laden(h, dokument_id)?;
    let liste = super::zaehler_liste(h)?;
    let mut angaben = Vec::new();
    if let Some(f) = &f {
        angaben.push(Angabe {
            name: if f.aus_foto {
                "Aufgenommen".into()
            } else {
                "Eingegangen".into()
            },
            wert: if f.aus_foto {
                format!("{} (laut Foto)", datum::anzeigen(f.tag))
            } else {
                format!("{} (kein Aufnahmedatum im Foto)", datum::anzeigen(f.tag))
            },
        });
        if let Some(z) = aktiver_zaehler(&liste, f.zaehler_id) {
            angaben.push(Angabe {
                name: "Zähler".into(),
                wert: zaehler_text(z),
            });
            if let Some(a) = f.ablesung_id
                && let Some((_, a)) = super::ablesungen(h, z.id)?
                    .into_iter()
                    .find(|(id, _)| *id == a)
            {
                angaben.push(Angabe {
                    name: "Ablesung".into(),
                    wert: format!(
                        "{} am {}",
                        menge_zeigen(a.stand, &z.einheit),
                        datum::anzeigen(a.datum)
                    ),
                });
            }
        }
    }
    angaben.push(Angabe {
        name: "Datei".into(),
        wert: format!(
            "{dateiname} · {}",
            crate::ansicht::groesse_anzeigen(groesse.max(0) as u64)
        ),
    });
    let ist_bild = matches!(medientyp.as_str(), "image/jpeg" | "image/png");
    let (bild, hinweis) = if ist_bild && inhalt.len() <= BILD_HOECHSTENS {
        (
            Some(format!("data:{medientyp};base64,{}", base64(&inhalt))),
            None,
        )
    } else if ist_bild {
        (
            None,
            Some("Das Bild ist zu groß für die Ansicht hier. „Original öffnen“ zeigt es im Bildprogramm.".into()),
        )
    } else {
        (
            None,
            Some(
                "Dieses Dokument ist kein Bild. „Original öffnen“ zeigt es im passenden Programm."
                    .into(),
            ),
        )
    };
    Ok(FotoAnsicht {
        dokument_id,
        titel: dateiname,
        angaben,
        bild,
        hinweis,
        satz: f.map(|f| f.satz).unwrap_or_default(),
        text: text.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn base64_wie_ueblich() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foob"), "Zm9vYg==");
        assert_eq!(base64(&[0xFF, 0xD8, 0xFF]), "/9j/");
    }

    #[test]
    fn ablesetag_aus_dem_foto_oder_vom_eingang() {
        let jpeg = super::super::exif::test_jpeg("2026:11:30 23:58:00", false);
        // Monatswechsel: aufgenommen am 30.11. kurz vor Mitternacht, eingegangen am 01.12.
        assert_eq!(
            ablesetag(&jpeg, date!(2026 - 12 - 01)),
            (date!(2026 - 11 - 30), true)
        );
        // Aufnahmedatum nach dem Eingang (Uhr der Kamera falsch): Eingangstag
        assert_eq!(
            ablesetag(&jpeg, date!(2026 - 11 - 20)),
            (date!(2026 - 11 - 20), false)
        );
        assert_eq!(
            ablesetag(b"kein Bild", date!(2026 - 12 - 01)),
            (date!(2026 - 12 - 01), false)
        );
    }
}
