//! Umbuchungen zwischen eigenen Konten als Paar erkennen (auch Kreditkartenausgleich und
//! Bargeldabhebung). Beide Seiten zeigen über `gegenbuchung_id` aufeinander, bekommen die
//! Kategorie „Umbuchung“ und zählen in keiner Einnahmen- oder Ausgabensumme (Abnahmefall 6).

use super::{
    BARGELD, Herkunft, UMBUCHUNG, Umsatz, enthaelt_woerter, id_von, kategorie_schreiben, normal,
    sicher,
};
use crate::auszug::iban_normal;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::BetragAnzeige;
use crate::plan::Rhythmus;
use crate::vorschlaege::erkennen::{UmbuchungZeile, umbuchungs_reihen};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::params;
use serde::Serialize;
use time::Duration;

/// Wie weit das Gegenstück beim Verbinden von Hand auseinander liegen darf.
const TAGE_VON_HAND: i64 = 10;

/// Einstellung: Tage zwischen den beiden Seiten eines Paares (Standard 5).
pub const EINSTELLUNG_TAGE: &str = "kategorien.umbuchung_tage";
/// Einstellung: IBANs eigener Konten, die nicht im Programm geführt sind (z. B. Depot).
pub const EINSTELLUNG_WEITERE_IBANS: &str = "plan.umbuchung_weitere_ibans";
/// Einstellung: eigene Namen, wie sie auf Kontoauszügen stehen.
pub const EINSTELLUNG_EIGENE_NAMEN: &str = "plan.umbuchung_eigene_namen";

#[derive(Clone, Debug)]
pub(crate) struct Konto {
    pub id: i64,
    pub name: String,
    bank: String,
    art: String,
    /// „gemeinsam“ oder der Name einer Person des Haushalts.
    besitzer: String,
    iban: Option<String>,
    /// Bei Kreditkarten: die letzten vier Ziffern der (maskiert gespeicherten) Kartennummer.
    karte: Option<String>,
}

/// Hat die Tabelle `konto` eine eigene Spalte für die Kartennummer (Paket B)?
fn hat_spalte_kartennummer(h: &Haushalt) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('konto') WHERE name = 'kartennummer')",
        [],
        |r| r.get(0),
    )?)
}

/// Die letzten vier Ziffern einer Kartennummer („5100 00•• •••• 4711“ → „4711“). Eine IBAN
/// (zwei Buchstaben vorn) ist keine Kartennummer.
pub(crate) fn endziffern(nummer: &str) -> Option<String> {
    let t = nummer.trim();
    if t.chars().take(2).all(|c| c.is_ascii_alphabetic()) && t.chars().count() >= 2 {
        return None;
    }
    let ziffern: Vec<char> = t.chars().filter(char::is_ascii_digit).collect();
    (ziffern.len() >= 4).then(|| ziffern[ziffern.len() - 4..].iter().collect())
}

pub(crate) fn konten(h: &Haushalt) -> Ergebnis<Vec<Konto>> {
    let karte = if hat_spalte_kartennummer(h)? {
        "COALESCE(kartennummer, '')"
    } else {
        "''"
    };
    let mut stmt = h.conn.prepare(&format!(
        "SELECT id, name, bank, art, besitzer, iban, {karte} FROM konto ORDER BY id"
    ))?;
    let liste = stmt
        .query_map([], |r| {
            let art: String = r.get(3)?;
            let iban: Option<String> = r.get(5)?;
            let kartennummer: String = r.get(6)?;
            let karte = if art == "kreditkarte" {
                endziffern(&kartennummer).or_else(|| iban.as_deref().and_then(endziffern))
            } else {
                None
            };
            Ok(Konto {
                id: r.get(0)?,
                name: r.get(1)?,
                bank: r.get(2)?,
                art,
                besitzer: r.get(4)?,
                // Eine Kartennummer im Feld der IBAN ist keine IBAN.
                iban: iban.filter(|i| endziffern(i).is_none()),
                karte,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

const BARGELD_WOERTER: [&str; 4] = ["geldautomat", "bargeld", "abhebung", "auszahlung"];

/// Wörter, die in Namen auf Kontoauszügen nur verbinden („Lena und Tom Beispiel“, „Herrn Tom …“).
const FUELLWOERTER: [&str; 6] = ["und", "u", "herr", "herrn", "frau", "familie"];

/// Was die Erkennung über den Haushalt wissen muss: eigene Konten, Personen, eigene Namen auf
/// Kontoauszügen und weitere eigene IBANs (Konten außerhalb des Programms).
pub(crate) struct Kontext {
    pub konten: Vec<Konto>,
    /// Namen der Personen des Haushalts, `normal`.
    personen: Vec<String>,
    /// Eigene Namen (Einstellung und aus erkannten Paaren gelernt), je als sortierte Wortliste.
    eigene_namen: Vec<Vec<String>>,
    /// Weitere eigene IBANs (Einstellung), ohne Leerzeichen, groß.
    weitere_ibans: Vec<String>,
}

/// Liste aus einer Einstellung: getrennt durch Komma, Semikolon oder Zeilenumbruch.
fn liste_lesen(text: &str) -> Vec<String> {
    text.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Wörter eines Namens ohne Füllwörter, sortiert („Beispiel, Tom“ = „Tom Beispiel“).
fn namenswoerter(text: &str) -> Vec<String> {
    let mut w: Vec<String> = normal(text)
        .split(' ')
        .filter(|w| !w.is_empty() && !FUELLWOERTER.contains(w))
        .map(str::to_string)
        .collect();
    w.sort();
    w.dedup();
    w
}

impl Kontext {
    pub(crate) fn laden(h: &Haushalt) -> Ergebnis<Kontext> {
        let konten = konten(h)?;
        let personen: Vec<String> = {
            let mut stmt = h.conn.prepare("SELECT name FROM person")?;
            stmt.query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
                .iter()
                .map(|n| normal(n))
                .filter(|n| n.chars().count() >= 2)
                .collect()
        };
        let mut eigene_namen: Vec<Vec<String>> =
            liste_lesen(&einstellungen::lesen(h, EINSTELLUNG_EIGENE_NAMEN)?)
                .iter()
                .map(|n| namenswoerter(n))
                .filter(|w| !w.is_empty())
                .collect();
        // Gelernt: Wer bei einem erkannten Paar als Gegenpartei steht und eine Person des
        // Haushalts im Namen trägt („Tom Beispiel“), ist ein eigener Name – auch auf fremden Konten.
        let mut stmt = h
            .conn
            .prepare("SELECT DISTINCT gegenpartei FROM umsatz WHERE gegenbuchung_id IS NOT NULL")?;
        for gp in stmt.query_map([], |r| r.get::<_, String>(0))? {
            let gp = gp?;
            let w = namenswoerter(&gp);
            let mit_person = personen.iter().any(|p| enthaelt_woerter(&normal(&gp), p));
            if mit_person && (2..=4).contains(&w.len()) && !eigene_namen.contains(&w) {
                eigene_namen.push(w);
            }
        }
        let weitere_ibans = liste_lesen(&einstellungen::lesen(h, EINSTELLUNG_WEITERE_IBANS)?)
            .iter()
            .map(|i| iban_normal(i))
            .filter(|i| i.len() >= 12)
            .collect();
        Ok(Kontext {
            konten,
            personen,
            eigene_namen,
            weitere_ibans,
        })
    }

    pub(crate) fn konto(&self, id: i64) -> Option<&Konto> {
        self.konten.iter().find(|k| k.id == id)
    }

    /// Personen des Haushalts, die als ganze Wörter in der Gegenpartei stehen.
    fn personen_in(&self, gegenpartei: &str) -> Vec<&str> {
        let gp = normal(gegenpartei);
        self.personen
            .iter()
            .filter(|p| enthaelt_woerter(&gp, p))
            .map(String::as_str)
            .collect()
    }

    /// Steht als Gegenpartei ein eigener Name (genau, nicht nur ein Vorname in einem Ladennamen)?
    pub(crate) fn eigener_name(&self, gegenpartei: &str) -> bool {
        let w = namenswoerter(gegenpartei);
        if w.is_empty() {
            return false;
        }
        self.eigene_namen.contains(&w)
            || (w.len() == 1 && self.personen.contains(&w[0]))
            || (w.len() >= 2 && w.iter().all(|x| self.personen.contains(x)))
    }

    /// Stehen in der Gegenpartei Wörter, die weder eine Person des Haushalts noch Teil eines
    /// eigenen Namens sind („Lena Muster“, wenn der Haushalt „Lena Beispiel“ heißt)? Dann kann es
    /// eine fremde Person mit gleichem Vornamen sein (Review 3, Befund 17c).
    fn fremde_woerter(&self, gegenpartei: &str) -> bool {
        namenswoerter(gegenpartei)
            .iter()
            .any(|w| !self.personen.contains(w) && !self.eigene_namen.iter().any(|n| n.contains(w)))
    }

    /// Ist die IBAN eine weitere eigene (Konto außerhalb des Programms)?
    pub(crate) fn weitere_iban(&self, iban: &str) -> bool {
        let i = iban_normal(iban);
        !i.is_empty() && self.weitere_ibans.contains(&i)
    }

    /// Eigenes Konto im Programm mit dieser IBAN (außer `ausser`).
    pub(crate) fn konto_mit_iban(&self, iban: &str, ausser: i64) -> Option<&Konto> {
        let i = iban_normal(iban);
        if i.is_empty() {
            return None;
        }
        self.konten.iter().find(|k| {
            k.id != ausser
                && k.iban
                    .as_deref()
                    .is_some_and(|ki| !ki.trim().is_empty() && iban_normal(ki) == i)
        })
    }
}

/// Klingt der Umsatz nach Bargeld am Automaten?
fn ist_bargeldabhebung(u: &Umsatz) -> bool {
    let text = normal(&format!("{} {}", u.gegenpartei, u.zweck));
    u.betrag.ist_negativ() && BARGELD_WOERTER.iter().any(|w| text.contains(w))
}

/// Stehen die Endziffern einer Karte im Text – als eigene Zahl (nicht Teil einer längeren), und
/// entweder maskiert davor („****4711“, „xx4711“) oder mit einem Wort für Karte im Text?
pub(crate) fn endziffern_im_text(text: &str, ziffern: &str) -> bool {
    let zeichen: Vec<char> = text.chars().collect();
    let muster: Vec<char> = ziffern.chars().collect();
    let n = muster.len();
    if n == 0 || zeichen.len() < n {
        return false;
    }
    let klein = normal(text);
    let kartenwort = ["karte", "visa", "master", "card", "amex", "kk"]
        .iter()
        .any(|w| {
            klein
                .split(' ')
                .any(|x| x.starts_with(w) || x.ends_with("karte"))
        });
    (0..=zeichen.len() - n).any(|i| {
        if zeichen[i..i + n] != muster[..] {
            return false;
        }
        let davor = i.checked_sub(1).map(|j| zeichen[j]);
        let danach = zeichen.get(i + n).copied();
        if davor.is_some_and(|c| c.is_ascii_digit()) || danach.is_some_and(|c| c.is_ascii_digit()) {
            return false;
        }
        let maskiert = davor.is_some_and(|c| matches!(c, '*' | '•' | '·' | 'x' | 'X' | '.'));
        maskiert || kartenwort
    })
}

/// Wie sicher zeigt die Gegenseite eines Umsatzes auf ein eigenes Konto?
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Bindung {
    Keine,
    /// Nur über den Vornamen einer Person des Haushalts, mit fremden Wörtern daneben
    /// („Lena Muster“): reicht nur, wenn auch die andere Seite zurückzeigt.
    Vorname,
    /// IBAN, Kontoname, Kartennummer, Bank, Bargeld oder ein eigener Name.
    Sicher,
}

/// Zeigt die Gegenseite des Umsatzes auf dieses (andere) eigene Konto?
fn zeigt_auf(u: &Umsatz, k: &Konto, eigenes: Option<&Konto>, kontext: &Kontext) -> bool {
    bindung(u, k, eigenes, kontext) != Bindung::Keine
}

fn bindung(u: &Umsatz, k: &Konto, eigenes: Option<&Konto>, kontext: &Kontext) -> Bindung {
    if k.id == u.konto_id {
        return Bindung::Keine;
    }
    if zeigt_sicher_auf(u, k, eigenes, kontext) {
        return Bindung::Sicher;
    }
    // Eine Person des Haushalts als Gegenpartei: ihr eigenes Konto; zwei oder mehr Personen
    // („Lena und Tom Beispiel“): ein gemeinsames Konto.
    let personen = kontext.personen_in(&u.gegenpartei);
    let besitzer = normal(&k.besitzer);
    let person_passt = (personen.len() == 1 && personen[0] == besitzer)
        || (personen.len() >= 2 && !kontext.personen.contains(&besitzer));
    match (person_passt, kontext.fremde_woerter(&u.gegenpartei)) {
        (false, _) => Bindung::Keine,
        (true, false) => Bindung::Sicher,
        (true, true) => Bindung::Vorname,
    }
}

/// Belege außer der Person: IBAN, Kontoname, Kartennummer, Bank der Kreditkarte, Bargeld.
fn zeigt_sicher_auf(u: &Umsatz, k: &Konto, eigenes: Option<&Konto>, kontext: &Kontext) -> bool {
    let _ = kontext;
    if let (Some(gi), Some(ki)) = (&u.gegen_iban, &k.iban)
        && !ki.trim().is_empty()
        && iban_normal(gi) == iban_normal(ki)
    {
        return true;
    }
    let gp = normal(&u.gegenpartei);
    let roh = format!("{} {}", u.gegenpartei, u.zweck);
    let text = normal(&roh);
    let name = normal(&k.name);
    if name.chars().count() >= 4 && enthaelt_woerter(&text, &name) {
        return true;
    }
    match k.art.as_str() {
        "kreditkarte" => {
            if let Some(z) = &k.karte
                && endziffern_im_text(&roh, z)
            {
                return true;
            }
            let bank = normal(&k.bank);
            let eigene_bank = eigenes.map(|e| normal(&e.bank)).unwrap_or_default();
            text.contains("kreditkarte")
                || (bank.chars().count() >= 4
                    && bank != eigene_bank
                    && enthaelt_woerter(&gp, &bank))
        }
        "bargeld" => BARGELD_WOERTER.iter().any(|w| text.contains(w)),
        _ => false,
    }
}

/// Wohin (woher) zeigt ein Umsatz ohne Gegenstück? Ein eigenes Konto im Programm (über die IBAN,
/// sonst eindeutig über Kontoname, Person oder Kartennummer) oder `None`.
pub(crate) fn ziel_konto(u: &Umsatz, kontext: &Kontext) -> Option<i64> {
    if let Some(gi) = &u.gegen_iban
        && let Some(k) = kontext.konto_mit_iban(gi, u.konto_id)
    {
        return Some(k.id);
    }
    let eigenes = kontext.konto(u.konto_id);
    let passend: Vec<i64> = kontext
        .konten
        .iter()
        .filter(|k| k.art != "bargeld" && zeigt_auf(u, k, eigenes, kontext))
        .map(|k| k.id)
        .collect();
    (passend.len() == 1).then(|| passend[0])
}

/// Ist ein Umsatz ohne Gegenstück eine Umbuchung? Nur über Belege, die nicht raten:
/// IBAN eines eigenen Kontos, eine weitere eigene IBAN (Einstellung) oder ein eigener Name.
/// Wörter wie „Übertrag“ oder „Sparplan“ allein reichen nie.
fn einseitig_eigen(u: &Umsatz, kontext: &Kontext) -> bool {
    let iban = u.gegen_iban.as_deref().unwrap_or_default();
    kontext.konto_mit_iban(iban, u.konto_id).is_some()
        || kontext.weitere_iban(iban)
        || kontext.eigener_name(&u.gegenpartei)
}

fn umbuchung_id(h: &Haushalt) -> Ergebnis<i64> {
    id_von(h, UMBUCHUNG)
}

/// Verbindet zwei Umsätze als Paar.
fn paaren(h: &Haushalt, a: &Umsatz, b: &Umsatz, von_hand: bool) -> Ergebnis<()> {
    let umbuchung = umbuchung_id(h)?;
    let herkunft = if von_hand { "hand" } else { "automatik" };
    for (selbst, gegen) in [(a, b), (b, a)] {
        h.conn.execute(
            "UPDATE umsatz SET gegenbuchung_id = ?2, umbuchung_herkunft = ?3 WHERE id = ?1",
            params![selbst.id, gegen.id, herkunft],
        )?;
        if von_hand {
            kategorie_schreiben(h, selbst.id, Some(umbuchung), Some(Herkunft::Hand), None)?;
        } else if selbst.herkunft != Some(Herkunft::Hand) {
            kategorie_schreiben(
                h,
                selbst.id,
                Some(umbuchung),
                Some(Herkunft::Automatik),
                None,
            )?;
        }
    }
    Ok(())
}

/// Darf die Automatik diesen Umsatz als Umbuchung behandeln?
fn automatisch_moeglich(u: &Umsatz, umbuchung: i64) -> bool {
    u.gegenbuchung_id.is_none()
        && u.umbuchung_herkunft.as_deref() != Some("geloest")
        && !u.aufgeteilt
        && (u.herkunft != Some(Herkunft::Hand) || u.kategorie_id == Some(umbuchung))
}

fn gegenstuecke(h: &Haushalt, u: &Umsatz, tage: i64) -> Ergebnis<Vec<Umsatz>> {
    let von = datum::iso(u.datum - Duration::days(tage));
    let bis = datum::iso(u.datum + Duration::days(tage));
    let mut liste = super::umsaetze(
        h,
        "u.konto_id <> ?1 AND u.betrag_cent = ?2 AND u.gegenbuchung_id IS NULL
         AND u.datum BETWEEN ?3 AND ?4",
        &[
            u.konto_id.into(),
            (-u.betrag.als_cent()).into(),
            von.into(),
            bis.into(),
        ],
    )?;
    liste.sort_by_key(|v| ((v.datum - u.datum).whole_days().abs(), v.id));
    Ok(liste)
}

/// Umbuchungspaare unter diesen (neuen) Umsätzen erkennen. Rückgabe: Anzahl neuer Paare.
///
/// Ein Paar sind zwei Umsätze auf verschiedenen eigenen Konten mit Gegenbetrag, höchstens
/// `kategorien.umbuchung_tage` auseinander (Standard 5), bei denen mindestens eine Seite auf das
/// Konto der anderen zeigt (IBAN, Kontoname, Person des Haushalts als Besitzer, Endziffern oder Bank
/// der Kreditkarte, Bargeld). Ohne Gegenstück: IBAN eines eigenen Kontos, weitere eigene IBAN oder
/// eigener Name → „Umbuchung“ (nach draußen); Geldautomat ohne Bargeld-Konto → „Bargeld“.
pub(crate) fn erkennen(h: &Haushalt, ids: &[i64]) -> Ergebnis<usize> {
    let tage = tage(h)?;
    let kontext = Kontext::laden(h)?;
    let umbuchung = umbuchung_id(h)?;
    let hat_bargeldkonto = kontext.konten.iter().any(|k| k.art == "bargeld");
    let mut paare = 0;
    let mut reihenfolge = super::umsaetze_mit_ids(h, ids)?;
    reihenfolge.sort_by_key(|u| (u.datum, u.id));
    for alt in reihenfolge {
        // Frisch lesen: kann in dieser Runde schon Teil eines Paares geworden sein.
        let u = super::umsatz(h, alt.id)?;
        if !automatisch_moeglich(&u, umbuchung) {
            continue;
        }
        let eigenes = kontext.konto(u.konto_id);
        // Gegenstücke nach Abstand (näher zuerst). Gewählt wird zuerst eines, bei dem beide Seiten
        // aufeinander zeigen (zwei gleich hohe Umbuchungen im Fenster, Review 3, Befund 17b), sonst
        // das nächste, bei dem eine Seite sicher zeigt. Nur über einen Vornamen mit fremden Wörtern
        // reicht es nur, wenn auch die andere Seite zurückzeigt (Befund 17c).
        let mut beste: Option<(bool, Umsatz)> = None;
        for v in gegenstuecke(h, &u, tage)? {
            if !automatisch_moeglich(&v, umbuchung) {
                continue;
            }
            let konto_v = kontext.konto(v.konto_id);
            let hin = konto_v.map_or(Bindung::Keine, |kv| bindung(&u, kv, eigenes, &kontext));
            let her = eigenes.map_or(Bindung::Keine, |ku| bindung(&v, ku, konto_v, &kontext));
            let beide = hin != Bindung::Keine && her != Bindung::Keine;
            if !(beide || hin == Bindung::Sicher || her == Bindung::Sicher) {
                continue;
            }
            if beide {
                beste = Some((true, v));
                break;
            }
            if beste.is_none() {
                beste = Some((false, v));
            }
        }
        let partner = beste.map(|(_, v)| v);
        if let Some(v) = partner {
            paaren(h, &u, &v, false)?;
            paare += 1;
        } else if !Herkunft::regel_darf_ersetzen(u.herkunft) {
            continue;
        } else if einseitig_eigen(&u, &kontext) {
            kategorie_schreiben(h, u.id, Some(umbuchung), Some(Herkunft::Automatik), None)?;
        } else if !hat_bargeldkonto && ist_bargeldabhebung(&u) {
            let bargeld = id_von(h, BARGELD)?;
            kategorie_schreiben(h, u.id, Some(bargeld), Some(Herkunft::Automatik), None)?;
        }
    }
    Ok(paare)
}

/// Tage zwischen den Seiten eines Paares (Einstellung, 0–31).
fn tage(h: &Haushalt) -> Ergebnis<i64> {
    let standard: i64 = einstellungen::definition(EINSTELLUNG_TAGE)?
        .standard
        .parse()
        .unwrap_or(5);
    Ok(einstellungen::lesen(h, EINSTELLUNG_TAGE)?
        .trim()
        .parse()
        .unwrap_or(standard)
        .clamp(0, 31))
}

/// Zwei Umsätze von Hand als Umbuchung verbinden.
pub fn verbinden(h: &Haushalt, a_id: i64, b_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let a = super::umsatz(h, a_id)?;
    let b = super::umsatz(h, b_id)?;
    if a.konto_id == b.konto_id {
        return Err(Fehler::Ungueltig(
            "Eine Umbuchung verbindet zwei verschiedene Konten.".into(),
        ));
    }
    if a.betrag != -b.betrag {
        return Err(Fehler::Ungueltig(format!(
            "Die Beträge passen nicht zusammen: {} und {}.",
            a.betrag, b.betrag
        )));
    }
    if a.gegenbuchung_id.is_some() || b.gegenbuchung_id.is_some() {
        return Err(Fehler::Ungueltig(
            "Eine der Buchungen ist schon mit einer anderen verbunden. Bitte zuerst lösen.".into(),
        ));
    }
    if a.aufgeteilt || b.aufgeteilt {
        return Err(Fehler::Ungueltig(
            "Aufgeteilte Buchungen lassen sich nicht als Umbuchung verbinden.".into(),
        ));
    }
    sicher(h, || {
        paaren(h, &a, &b, true)?;
        h.protokollieren(
            Quelle::Hand,
            "umbuchung",
            &format!("Buchungen {a_id} und {b_id} als Umbuchung verbunden"),
        )?;
        super::ohne_kategorie_melden(h)
    })
}

/// Ein Paar von Hand lösen. Die Automatik verbindet diese beiden danach nie wieder.
pub fn loesen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let a = super::umsatz(h, id)?;
    let Some(b_id) = a.gegenbuchung_id else {
        return Err(Fehler::Ungueltig(
            "Diese Buchung ist mit keiner anderen verbunden.".into(),
        ));
    };
    let b = super::umsatz(h, b_id)?;
    let umbuchung = umbuchung_id(h)?;
    sicher(h, || {
        for u in [&a, &b] {
            h.conn.execute(
                "UPDATE umsatz SET gegenbuchung_id = NULL, umbuchung_herkunft = 'geloest' WHERE id = ?1",
                params![u.id],
            )?;
            if u.kategorie_id == Some(umbuchung) {
                kategorie_schreiben(h, u.id, None, None, None)?;
            }
        }
        super::regeln::anwenden(h, &[a.id, b.id])?;
        h.protokollieren(
            Quelle::Hand,
            "umbuchung",
            &format!("Umbuchung {} und {} gelöst", a.id, b.id),
        )?;
        super::ohne_kategorie_melden(h)
    })
}

/// Mögliche Gegenstücke zum Verbinden von Hand: anderes Konto, Gegenbetrag, noch frei,
/// höchstens zehn Tage entfernt, nächstes zuerst.
pub(crate) fn kandidaten(h: &Haushalt, id: i64) -> Ergebnis<Vec<Umsatz>> {
    let u = super::umsatz(h, id)?;
    if u.gegenbuchung_id.is_some() {
        return Ok(Vec::new());
    }
    Ok(gegenstuecke(h, &u, TAGE_VON_HAND)?
        .into_iter()
        .filter(|v| !v.aufgeteilt)
        .take(8)
        .collect())
}

// ───────────────────────── Alle Umbuchungen, regelmäßige ─────────────────────────

/// Alle erkannten Umbuchungen: ein Paar einmal (von der Abgangsseite aus), einseitige mit dem
/// Konto, auf das sie zeigen – oder „außerhalb“ mit IBAN bzw. Namen als Ziel.
pub(crate) fn alle(h: &Haushalt) -> Ergebnis<Vec<UmbuchungZeile>> {
    let kontext = Kontext::laden(h)?;
    let liste = super::umsaetze(
        h,
        "(u.gegenbuchung_id IS NOT NULL OR u.kategorie_id IN
            (SELECT id FROM kategorie WHERE kennung = 'umbuchung'))
         AND NOT EXISTS(SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)",
        &[],
    )?;
    let planposten: std::collections::HashMap<i64, i64> = {
        let mut stmt = h.conn.prepare(
            "SELECT umsatz_id, planposten_id FROM plan_erfuellung WHERE planposten_id IS NOT NULL",
        )?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?
    };
    let konto_von: std::collections::HashMap<i64, i64> =
        liste.iter().map(|u| (u.id, u.konto_id)).collect();
    let mut aus = Vec::new();
    for u in &liste {
        let eingang = !u.betrag.ist_negativ();
        let (ids, von, an, ziel) = match u.gegenbuchung_id {
            Some(g) => {
                if eingang {
                    continue; // Das Paar zählt einmal, von der Abgangsseite aus.
                }
                (
                    vec![u.id, g],
                    Some(u.konto_id),
                    konto_von.get(&g).copied(),
                    String::new(),
                )
            }
            None => {
                let anderes = ziel_konto(u, &kontext);
                let ziel = if anderes.is_some() {
                    String::new()
                } else {
                    match u.gegen_iban.as_deref().map(iban_normal) {
                        Some(i) if !i.is_empty() => i,
                        _ => namenswoerter(&u.gegenpartei).join(" "),
                    }
                };
                if eingang {
                    (vec![u.id], anderes, Some(u.konto_id), ziel)
                } else {
                    (vec![u.id], Some(u.konto_id), anderes, ziel)
                }
            }
        };
        aus.push(UmbuchungZeile {
            planposten: ids.iter().find_map(|i| planposten.get(i).copied()),
            paar: ids.len() == 2,
            ids,
            von,
            an,
            ziel,
            datum: u.datum,
            betrag: u.betrag.betrag(),
            gegenpartei: u.gegenpartei.clone(),
            zweck: u.zweck.clone(),
            vorgemerkt: u.stufe == "vorgemerkt",
        });
    }
    aus.sort_by_key(|u| (u.datum, u.ids.first().copied()));
    Ok(aus)
}

/// Eine Umbuchung im Zeitraum, für die Übersicht „n Umbuchungen erkannt, davon m regelmäßig“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UmbuchungEintrag {
    /// Abgangsseite (bzw. die einzige Seite); öffnet die Buchung.
    pub umsatz_id: i64,
    pub datum: String,
    /// „Gemeinschaftskonto → Tagesgeld“
    pub weg: String,
    pub betrag: BetragAnzeige,
    /// „beide Seiten verbunden“, „nur diese Seite eingelesen“, „an eigenes Konto außerhalb“ …
    pub art: String,
    /// „monatlich · geplant“, „monatlich · noch nicht geplant“ oder leer (einzeln).
    pub regelmaessig: String,
    /// Erfüllt einen Termin im Plan.
    pub geplant: bool,
    /// Review 3 (Befund 13): Regelmäßig, noch nicht geplant und es gibt den Vorschlag dazu – dann
    /// öffnet „Planen →“ das vorausgefüllte Formular (Aufgabe „Umbuchung?“). Sonst `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aufgabe_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UmbuchungenUebersicht {
    /// „8 Umbuchungen erkannt, davon 6 regelmäßig“
    pub text: String,
    /// Ein Satz, was gezählt ist und warum Umbuchungen keine Ausgabe sind.
    pub hinweis: String,
    pub zeilen: Vec<UmbuchungEintrag>,
}

fn rhythmus_wort(r: Rhythmus) -> &'static str {
    match r {
        Rhythmus::Monatlich => "monatlich",
        Rhythmus::Vierteljaehrlich => "alle drei Monate",
        Rhythmus::Halbjaehrlich => "halbjährlich",
        Rhythmus::Jaehrlich => "jährlich",
        Rhythmus::Einmalig => "einmalig",
    }
}

/// Umbuchungen im Zeitraum (optional nur eines Kontos): wie viele erkannt, wie viele davon
/// regelmäßig (geplant oder in einer Reihe im gleichen Abstand). `None`, wenn es keine gibt.
pub fn uebersicht(
    h: &Haushalt,
    von: Tag,
    bis: Tag,
    konto: Option<i64>,
) -> Ergebnis<Option<UmbuchungenUebersicht>> {
    let alle = alle(h)?;
    let mindestens = einstellungen::lesen(h, "vorschlaege.mindestens_zahlungen")?
        .trim()
        .parse::<usize>()
        .unwrap_or(2)
        .clamp(2, 24);
    let mut rhythmus_je: std::collections::HashMap<usize, Rhythmus> =
        std::collections::HashMap::new();
    for (_, stellen, r) in umbuchungs_reihen(&alle, mindestens) {
        for i in stellen {
            rhythmus_je.insert(i, r);
        }
    }
    let geplant: std::collections::HashMap<i64, Rhythmus> = crate::plan::alle_posten(h)?
        .into_iter()
        .map(|p| (p.id, p.rhythmus))
        .collect();
    let namen: std::collections::HashMap<i64, String> =
        konten(h)?.into_iter().map(|k| (k.id, k.name)).collect();
    let name = |id: Option<i64>, u: &UmbuchungZeile| match id {
        Some(i) => namen.get(&i).cloned().unwrap_or_default(),
        None if !u.gegenpartei.trim().is_empty() => {
            format!("{} (nicht im Programm)", u.gegenpartei.trim())
        }
        None => "eigenes Konto außerhalb".into(),
    };
    let mut zeilen = Vec::new();
    let mut regelmaessig = 0;
    for (i, u) in alle.iter().enumerate() {
        if u.datum < von || u.datum > bis {
            continue;
        }
        if let Some(k) = konto
            && u.von != Some(k)
            && u.an != Some(k)
        {
            continue;
        }
        let rhythmus = u
            .planposten
            .and_then(|p| geplant.get(&p).copied())
            .or_else(|| rhythmus_je.get(&i).copied());
        let regel = match (rhythmus, u.planposten) {
            (Some(r), Some(_)) => format!("{} · geplant", rhythmus_wort(r)),
            (Some(r), None) => format!("{} · noch nicht geplant", rhythmus_wort(r)),
            (None, _) => String::new(),
        };
        if rhythmus.is_some() {
            regelmaessig += 1;
        }
        let art = if u.paar {
            "beide Seiten verbunden"
        } else if u.von.is_none() {
            "von eigenem Konto außerhalb"
        } else if u.an.is_none() {
            "an eigenes Konto außerhalb"
        } else {
            "nur eine Seite eingelesen"
        };
        zeilen.push(UmbuchungEintrag {
            umsatz_id: u.ids[0],
            datum: datum::anzeigen(u.datum),
            weg: format!("{} → {}", name(u.von, u), name(u.an, u)),
            betrag: u.betrag.into(),
            art: art.into(),
            regelmaessig: regel,
            geplant: u.planposten.is_some(),
            aufgabe_id: None,
        });
    }
    if zeilen.is_empty() {
        return Ok(None);
    }
    // „Planen →“ nur, wo der Vorschlag noch offen ist (nicht abgelehnt, nicht schon geplant).
    if zeilen
        .iter()
        .any(|z| !z.geplant && !z.regelmaessig.is_empty())
    {
        let offen = crate::vorschlaege::umbuchung_aufgaben(h)?;
        for z in zeilen
            .iter_mut()
            .filter(|z| !z.geplant && !z.regelmaessig.is_empty())
        {
            z.aufgabe_id = offen
                .iter()
                .find(|(_, ids)| ids.contains(&z.umsatz_id))
                .map(|(id, _)| *id);
        }
    }
    let n = zeilen.len();
    let text = format!(
        "{n} {} erkannt, davon {}",
        if n == 1 { "Umbuchung" } else { "Umbuchungen" },
        match regelmaessig {
            0 => "keine regelmäßig".to_string(),
            m => format!("{m} regelmäßig"),
        }
    );
    Ok(Some(UmbuchungenUebersicht {
        text,
        hinweis: "Umbuchungen zwischen eigenen Konten – auch zu eigenen Konten außerhalb des Programms – zählen weder als Einnahme noch als Ausgabe. Regelmäßig heißt: im Plan oder mehrmals im gleichen Abstand mit ähnlichem Betrag.".into(),
        zeilen,
    }))
}
