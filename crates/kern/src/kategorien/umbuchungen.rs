//! Umbuchungen zwischen eigenen Konten als Paar erkennen (auch Kreditkartenausgleich und
//! Bargeldabhebung). Beide Seiten zeigen über `gegenbuchung_id` aufeinander, bekommen die
//! Kategorie „Umbuchung“ und zählen in keiner Einnahmen- oder Ausgabensumme (Abnahmefall 6).

use super::{
    BARGELD, Herkunft, UMBUCHUNG, Umsatz, enthaelt_woerter, id_von, kategorie_schreiben, normal,
    sicher,
};
use crate::auszug::iban_normal;
use crate::datei::Quelle;
use crate::datum;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::params;
use time::Duration;

/// Wie weit das Gegenstück beim Verbinden von Hand auseinander liegen darf.
const TAGE_VON_HAND: i64 = 10;

#[derive(Clone, Debug)]
struct Konto {
    id: i64,
    name: String,
    bank: String,
    art: String,
    iban: Option<String>,
}

fn konten(h: &Haushalt) -> Ergebnis<Vec<Konto>> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, name, bank, art, iban FROM konto ORDER BY id")?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Konto {
                id: r.get(0)?,
                name: r.get(1)?,
                bank: r.get(2)?,
                art: r.get(3)?,
                iban: r.get(4)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

const BARGELD_WOERTER: [&str; 4] = ["geldautomat", "bargeld", "abhebung", "auszahlung"];

/// Klingt der Umsatz nach Bargeld am Automaten?
fn ist_bargeldabhebung(u: &Umsatz) -> bool {
    let text = normal(&format!("{} {}", u.gegenpartei, u.zweck));
    u.betrag.ist_negativ() && BARGELD_WOERTER.iter().any(|w| text.contains(w))
}

/// Zeigt die Gegenseite des Umsatzes auf dieses (andere) eigene Konto?
fn zeigt_auf(u: &Umsatz, k: &Konto, eigenes: Option<&Konto>) -> bool {
    if k.id == u.konto_id {
        return false;
    }
    if let (Some(gi), Some(ki)) = (&u.gegen_iban, &k.iban)
        && !ki.trim().is_empty()
        && iban_normal(gi) == iban_normal(ki)
    {
        return true;
    }
    let gp = normal(&u.gegenpartei);
    let text = normal(&format!("{} {}", u.gegenpartei, u.zweck));
    let name = normal(&k.name);
    if name.chars().count() >= 4 && enthaelt_woerter(&text, &name) {
        return true;
    }
    match k.art.as_str() {
        "kreditkarte" => {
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

/// Zeigt die Gegenseite über die IBAN eindeutig auf ein eigenes Konto?
fn iban_eigenes_konto(u: &Umsatz, konten: &[Konto]) -> bool {
    let Some(gi) = &u.gegen_iban else {
        return false;
    };
    konten.iter().any(|k| {
        k.id != u.konto_id
            && k.iban
                .as_deref()
                .is_some_and(|ki| !ki.trim().is_empty() && iban_normal(ki) == iban_normal(gi))
    })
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
/// `kategorien.umbuchung_tage` auseinander, bei denen mindestens eine Seite auf das Konto der
/// anderen zeigt (IBAN, Kontoname, Kreditkartenbank, Bargeld). Ohne Gegenstück:
/// IBAN eines eigenen Kontos → „Umbuchung“; Geldautomat ohne Bargeld-Konto → „Bargeld“.
pub(crate) fn erkennen(h: &Haushalt, ids: &[i64]) -> Ergebnis<usize> {
    let tage: i64 = einstellungen::lesen(h, "kategorien.umbuchung_tage")?
        .trim()
        .parse()
        .unwrap_or(3)
        .clamp(0, 31);
    let konten = konten(h)?;
    let umbuchung = umbuchung_id(h)?;
    let hat_bargeldkonto = konten.iter().any(|k| k.art == "bargeld");
    let mut paare = 0;
    let mut reihenfolge = super::umsaetze_mit_ids(h, ids)?;
    reihenfolge.sort_by_key(|u| (u.datum, u.id));
    for alt in reihenfolge {
        // Frisch lesen: kann in dieser Runde schon Teil eines Paares geworden sein.
        let u = super::umsatz(h, alt.id)?;
        if !automatisch_moeglich(&u, umbuchung) {
            continue;
        }
        let eigenes = konten.iter().find(|k| k.id == u.konto_id);
        let partner = gegenstuecke(h, &u, tage)?.into_iter().find(|v| {
            automatisch_moeglich(v, umbuchung) && {
                let konto_v = konten.iter().find(|k| k.id == v.konto_id);
                konto_v.is_some_and(|kv| zeigt_auf(&u, kv, eigenes))
                    || eigenes.is_some_and(|ku| zeigt_auf(v, ku, konto_v))
            }
        });
        if let Some(v) = partner {
            paaren(h, &u, &v, false)?;
            paare += 1;
        } else if !Herkunft::regel_darf_ersetzen(u.herkunft) {
            continue;
        } else if iban_eigenes_konto(&u, &konten) {
            kategorie_schreiben(h, u.id, Some(umbuchung), Some(Herkunft::Automatik), None)?;
        } else if !hat_bargeldkonto && ist_bargeldabhebung(&u) {
            let bargeld = id_von(h, BARGELD)?;
            kategorie_schreiben(h, u.id, Some(bargeld), Some(Herkunft::Automatik), None)?;
        }
    }
    Ok(paare)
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
