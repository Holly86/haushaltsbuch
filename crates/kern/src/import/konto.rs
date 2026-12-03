//! Konto eines Exports unbekannt: Auszug zurückstellen, Rückfrage „Zu welchem Konto gehört …?“,
//! nach der Antwort buchen und die Zuordnung für die Zukunft merken.

use super::WartenderAuszug;
use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::auszug::{self, Auszug, HerkunftArt, Herkunftsangabe};
use crate::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use crate::datei::Quelle;
use crate::datum;
use crate::geld::Cent;
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use time::{Duration, OffsetDateTime};

pub const ART: &str = "import.konto_zuordnen";
const NEU: &str = "neu";

pub struct Wartend<'a> {
    pub auszug: &'a Auszug,
    pub format: &'a str,
    pub format_name: &'a str,
    pub bezeichnung: &'a str,
    pub herkunft_art: HerkunftArt,
    pub kontoname: &'a str,
    pub bank: &'a str,
    pub dokument_id: Option<i64>,
    pub datei_hash: Option<&'a str>,
}

/// IBAN in Vierergruppen: „DE00 1234 5678 …“
fn iban_lesbar(iban: &str) -> String {
    let n = auszug::iban_normal(iban);
    n.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn beschreibung(a: &Auszug) -> Option<String> {
    if let Some(i) = &a.konto.iban {
        return Some(format!("Konto {}", iban_lesbar(i)));
    }
    a.konto.sonstiges.as_ref().map(|s| format!("„{s}“"))
}

/// Stellt einen Auszug zurück, bis das Konto feststeht, und meldet die Rückfrage.
pub fn warten(h: &Haushalt, w: &Wartend) -> Ergebnis<WartenderAuszug> {
    let hinweis = auszug::hinweis_schluessel(&w.auszug.konto);
    h.conn.execute(
        "INSERT INTO import_wartend(hinweis_schluessel, auszug, format, bezeichnung, herkunft_art,
                                    kontoname, bank, dokument_id, datei_hash, eingegangen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            hinweis,
            serde_json::to_string(w.auszug)?,
            w.format,
            w.bezeichnung,
            w.herkunft_art.als_text(),
            w.kontoname,
            w.bank,
            w.dokument_id,
            w.datei_hash,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    let wartend_id = h.conn.last_insert_rowid();
    let schluessel = match &hinweis {
        Some(s) => format!("{ART}:{s}"),
        None => format!("{ART}:wartend:{wartend_id}"),
    };

    // Alle Auszüge, die auf dieselbe Antwort warten (gleicher Konto-Hinweis), zählen in den Text.
    let mut anzahl = w.auszug.umsaetze.len();
    let mut von = w
        .auszug
        .umsaetze
        .iter()
        .map(|u| u.datum)
        .min()
        .unwrap_or(w.auszug.bis);
    let mut bis = w.auszug.bis;
    if let Some(s) = &hinweis {
        let mut stmt = h.conn.prepare(
            "SELECT auszug FROM import_wartend WHERE hinweis_schluessel = ?1 AND id <> ?2",
        )?;
        let andere: Vec<String> = stmt
            .query_map(params![s, wartend_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for json in andere {
            if let Ok(a) = serde_json::from_str::<Auszug>(&json) {
                anzahl += a.umsaetze.len();
                von = von.min(a.umsaetze.iter().map(|u| u.datum).min().unwrap_or(a.bis));
                bis = bis.max(a.bis);
            }
        }
    }
    let wer = beschreibung(w.auszug).unwrap_or_else(|| "ohne Kontoangabe".into());
    let titel = format!("Zu welchem Konto gehört der {}?", w.format_name);
    let text = format!(
        "{} – {} {} vom {} bis {}. Das Programm kennt dieses Konto noch nicht. \
         Nach der Antwort wird gebucht{}.",
        wer,
        anzahl,
        if anzahl == 1 { "Umsatz" } else { "Umsätze" },
        datum::anzeigen(von),
        datum::anzeigen(bis),
        if hinweis.is_some() {
            " und die Zuordnung für künftige Exporte gemerkt"
        } else {
            ""
        }
    );
    let mut antworten: Vec<Antwort> = {
        let mut stmt = h
            .conn
            .prepare("SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
        stmt.query_map([], |r| {
            Ok(Antwort {
                kennung: format!("konto:{}", r.get::<_, i64>(0)?),
                text: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?
    };
    antworten.push(Antwort {
        kennung: NEU.into(),
        text: format!("Neues Konto „{}“ anlegen", w.kontoname),
    });
    let aufgabe_id = aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &schluessel,
            art: ART,
            titel: &titel,
            text: &text,
            wichtig: false,
            faellig: None,
            bezug: w.dokument_id.map(|id| Bezug {
                art: "dokument".into(),
                id,
            }),
            antworten,
        },
        true,
    )?;
    h.conn.execute(
        "UPDATE import_wartend SET aufgabe_id = ?1 WHERE id = ?2
            OR (hinweis_schluessel IS NOT NULL AND hinweis_schluessel = ?3)",
        params![aufgabe_id, wartend_id, hinweis],
    )?;
    Ok(WartenderAuszug { aufgabe_id, text })
}

struct Zeile {
    id: i64,
    hinweis: Option<String>,
    auszug: Auszug,
    format: String,
    bezeichnung: String,
    herkunft_art: String,
    kontoname: String,
    bank: String,
    dokument_id: Option<i64>,
    datei_hash: Option<String>,
}

fn wartende(h: &Haushalt, aufgabe_id: i64) -> Ergebnis<Vec<Zeile>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, hinweis_schluessel, auszug, format, bezeichnung, herkunft_art, kontoname, bank,
                dokument_id, datei_hash
         FROM import_wartend WHERE aufgabe_id = ?1 ORDER BY id",
    )?;
    let roh = stmt.query_map(params![aufgabe_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, Option<i64>>(8)?,
            r.get::<_, Option<String>>(9)?,
        ))
    })?;
    let mut liste = Vec::new();
    for z in roh {
        let (
            id,
            hinweis,
            json,
            format,
            bezeichnung,
            herkunft_art,
            kontoname,
            bank,
            dokument_id,
            datei_hash,
        ) = z?;
        liste.push(Zeile {
            id,
            hinweis,
            auszug: serde_json::from_str(&json)?,
            format,
            bezeichnung,
            herkunft_art,
            kontoname,
            bank,
            dokument_id,
            datei_hash,
        });
    }
    Ok(liste)
}

/// Legt ein Konto aus den Angaben des Exports an. Anfangsstand: Anfangssaldo des frühesten
/// Auszugs, sonst Endsaldo minus gebuchte Umsätze, sonst 0 mit Rückfrage.
fn konto_anlegen(h: &Haushalt, zeilen: &[Zeile]) -> Ergebnis<i64> {
    let erste = &zeilen[0];
    let a = &erste.auszug;
    let frueheste = zeilen
        .iter()
        .flat_map(|z| {
            z.auszug
                .umsaetze
                .iter()
                .map(|u| u.datum)
                .chain(z.auszug.von)
        })
        .min()
        .unwrap_or(a.bis);
    let anfangsdatum = frueheste - Duration::days(1);
    // Auszug mit dem frühesten Beginn liefert den Anfangsstand.
    let mit_saldo = zeilen
        .iter()
        .map(|z| &z.auszug)
        .min_by_key(|x| x.von.or_else(|| x.umsaetze.iter().map(|u| u.datum).min()));
    let (anfangssaldo, bekannt) = match mit_saldo {
        Some(x) if x.anfangssaldo.is_some() => (x.anfangssaldo.unwrap_or_default(), true),
        Some(x) if x.endsaldo.is_some() => {
            let summe: Cent = x
                .umsaetze
                .iter()
                .filter(|u| !u.vorgemerkt && u.datum <= x.bis)
                .map(|u| u.betrag)
                .sum();
            (x.endsaldo.unwrap_or_default() - summe, true)
        }
        _ => (Cent::NULL, false),
    };
    let klein = erste.kontoname.to_lowercase();
    let art = if ["kredit", "karte", "visa", "mastercard", "amex"]
        .iter()
        .any(|w| klein.contains(w))
    {
        KontoArt::Kreditkarte
    } else if ["tagesgeld", "savings", "spar"]
        .iter()
        .any(|w| klein.contains(w))
    {
        KontoArt::Tagesgeld
    } else {
        KontoArt::Giro
    };
    // Name eindeutig halten.
    let mut name = erste.kontoname.clone();
    let mut n = 2;
    while h.conn.query_row(
        "SELECT count(*) FROM konto WHERE lower(name) = lower(?1)",
        params![name],
        |r| r.get::<_, i64>(0),
    )? > 0
    {
        name = format!("{} ({n})", erste.kontoname);
        n += 1;
    }
    let id = buchungen::konto_anlegen(
        h,
        &NeuesKonto {
            name: &name,
            bank: &erste.bank,
            art,
            besitzer: "gemeinsam",
            zugang: if erste.herkunft_art == "auszug" {
                Zugang::Auszug
            } else {
                Zugang::Import
            },
            haushaltskonto: true,
            anfangsdatum,
            anfangssaldo,
        },
    )?;
    h.conn.execute(
        "UPDATE konto SET iban = ?2, waehrung = ?3 WHERE id = ?1",
        params![
            id,
            a.konto.iban.as_deref().map(auszug::iban_normal),
            a.waehrung
        ],
    )?;
    // Schritt 7 · B: Kartennummer einer neuen Kreditkarte (nur maskiert) gleich mitmerken.
    if art == KontoArt::Kreditkarte {
        crate::eingang::karte_merken(h, id, &a.konto)?;
    }
    if !bekannt {
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &format!("import.anfangsstand:konto:{id}"),
                art: "import.anfangsstand",
                titel: &format!("Kontostand für „{name}“ eintragen"),
                text: &format!(
                    "Das Konto wurde aus einem Export ohne Kontostand angelegt. Bitte den Stand am {} \
                     unter System › Konten und Banken eintragen – bis dahin ist der Kontostand vorläufig.",
                    datum::anzeigen(anfangsdatum)
                ),
                wichtig: true,
                faellig: None,
                bezug: Some(Bezug {
                    art: "konto".into(),
                    id,
                }),
                antworten: vec![],
            },
            false,
        )?;
    }
    Ok(id)
}

/// Antwort auf „Zu welchem Konto gehört …?“: Konto festlegen, merken, alles Wartende buchen.
/// Ohne Antwort (Aufgabe verworfen) werden die wartenden Auszüge verworfen.
pub fn beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    let zeilen = wartende(h, aufgabe.id)?;
    let Some(antwort) = antwort else {
        h.conn.execute(
            "DELETE FROM import_wartend WHERE aufgabe_id = ?1",
            params![aufgabe.id],
        )?;
        return Ok(());
    };
    if zeilen.is_empty() {
        return Ok(());
    }
    let konto_id = if antwort == NEU {
        konto_anlegen(h, &zeilen)?
    } else {
        antwort
            .strip_prefix("konto:")
            .and_then(|i| i.parse::<i64>().ok())
            .ok_or_else(|| Fehler::Ungueltig("Diese Antwort passt nicht zur Frage.".into()))?
    };
    // Fehlende IBAN am gewählten Konto ergänzen, wenn kein anderes Konto sie hat.
    if let Some(iban) = zeilen[0]
        .auszug
        .konto
        .iban
        .as_deref()
        .map(auszug::iban_normal)
    {
        let vergeben: i64 = h.conn.query_row(
            "SELECT count(*) FROM konto WHERE iban IS NOT NULL AND replace(upper(iban), ' ', '') = ?1",
            params![iban],
            |r| r.get(0),
        )?;
        if vergeben == 0 {
            h.conn.execute(
                "UPDATE konto SET iban = ?2 WHERE id = ?1 AND (iban IS NULL OR iban = '')",
                params![konto_id, iban],
            )?;
        }
    }
    // Schritt 7 · B: ebenso die Kartennummer am gewählten Kreditkartenkonto.
    crate::eingang::karte_merken(h, konto_id, &zeilen[0].auszug.konto)?;
    let jetzt = zeit_schreiben(OffsetDateTime::now_utc());
    for z in &zeilen {
        if let Some(s) = &z.hinweis {
            h.conn.execute(
                "INSERT INTO import_konto(schluessel, konto_id, gemerkt) VALUES (?1, ?2, ?3)
                 ON CONFLICT(schluessel) DO UPDATE SET konto_id = excluded.konto_id, gemerkt = excluded.gemerkt",
                params![s, konto_id, jetzt],
            )?;
        }
        auszug::buchen(
            h,
            konto_id,
            &z.auszug,
            &Herkunftsangabe {
                art: HerkunftArt::aus_text(&z.herkunft_art),
                bezeichnung: &z.bezeichnung,
                format: &z.format,
                dokument_id: z.dokument_id,
                datei_hash: z.datei_hash.as_deref(),
            },
        )?;
        h.conn
            .execute("DELETE FROM import_wartend WHERE id = ?1", params![z.id])?;
    }
    h.protokollieren(
        Quelle::Hand,
        "import",
        &format!(
            "Export dem Konto „{}“ zugeordnet",
            super::konto_name(h, konto_id)?
        ),
    )?;
    Ok(())
}
