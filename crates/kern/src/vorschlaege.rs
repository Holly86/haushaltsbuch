//! Schritt 6 · R3 · Vorschläge aus Buchungen (docs/PLAN-SCHRITT-6.md).
//!
//! „Kontoauszug ist importiert – warum erkennt er keine Verträge?“ Dieses Modul sieht sich nach
//! jedem Einlesen **alle** Buchungen an (nicht nur ein Rückblickfenster wie der Wächter) und fragt
//! in „Zu erledigen“ nach:
//!
//! - **Vertrag:** wiederkehrend dieselbe Gegenpartei (Gläubiger-ID, Mandat oder Name) mit ähnlichem
//!   Betrag im Abstand Monat/Vierteljahr/Halbjahr/Jahr – oder eine einzelne Lastschrift, deren
//!   Kategorie eindeutig ein Vertrag ist (Versicherung, Kredit, Miete, Strom, Telefon, Abo).
//! - **Planposten:** regelmäßige Ein- und Ausgaben, die noch keinen Posten im Monatsblatt haben
//!   (auch Gehalt).
//! - **Besitz:** ein Kauf ab einem einstellbaren Betrag in Kategorien mit Garantie-Bedeutung
//!   (Elektronik, Haushaltsgeräte, Möbel).
//!
//! Je Fund eine Aufgabe; die Antwort „Vertrag anlegen …“ öffnet in der Oberfläche das bekannte
//! Formular **vorausgefüllt** ([`vorlage`]); erst wenn der Mensch speichert, ist der Vorschlag
//! angenommen ([`angenommen`]). „Nein“ gilt für diese Gegenpartei dauerhaft.
//!
//! Der Zustand eines Vorschlags ist der Zustand seiner Aufgabe (eine Wahrheit, keine eigene
//! Tabelle): offen, beantwortet mit „nein“, angenommen (`formular:…`) oder von selbst erledigt.
//! Die Regeln stehen in [`erkennen`]; die KI ergänzt beim Öffnen nur Art, Anbieter und Namen
//! (`ki::vorschlag`) – Rhythmus und Beträge kommen immer aus den Buchungen.

pub mod einordnen; // Schritt 7 · V: Gruppe, Rang, „kein Vertrag“ ohne KI
pub mod erkennen;
pub mod liste; // Schritt 7 · V: Liste „In den Buchungen gefunden“, Ausgewählte anlegen

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::besitz::KaufEingabe;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::erfassen::AufgabeAnzeige;
use crate::geld::{BetragAnzeige, Cent};
use crate::plan::blatt::PostenEingabe;
use crate::plan::{self, Rhythmus, Richtung};
use crate::sperre::zeit_schreiben;
use crate::vertraege::ansicht::VertragEingabe;
use crate::vertraege::{self, Einheit};
use crate::{Ergebnis, Fehler, Haushalt};
use erkennen::{Fund, FundArt, Regeln, Zeile};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use time::OffsetDateTime;

pub const ART_VERTRAG: &str = "vorschlaege.vertrag";
pub const ART_PLANPOSTEN: &str = "vorschlaege.planposten";
pub const ART_BESITZ: &str = "vorschlaege.besitz";
/// Schritt 7 · U: regelmäßige Umbuchung zwischen eigenen Konten, noch nicht im Plan.
pub const ART_UMBUCHUNG: &str = "vorschlaege.umbuchung";

/// Öffnet in der Oberfläche das Formular; im Kern zählt der Vorschlag erst nach dem Speichern.
pub const ANTWORT_VERTRAG: &str = "formular:vertrag";
pub const ANTWORT_PLANPOSTEN: &str = "formular:planposten";
pub const ANTWORT_BESITZ: &str = "formular:besitz";
/// Öffnet das Formular „Regelmäßige Umbuchung“.
pub const ANTWORT_UMBUCHUNG: &str = "formular:umbuchung";
/// „Nein, kein Vertrag“: kommt für diese Gegenpartei nicht wieder.
pub const ANTWORT_NEIN: &str = "nein";

pub const EINSTELLUNG_VERTRAG: &str = "vorschlaege.vertrag";
pub const EINSTELLUNG_PLANPOSTEN: &str = "vorschlaege.planposten";
pub const EINSTELLUNG_BESITZ: &str = "vorschlaege.besitz";
pub const EINSTELLUNG_MINDESTENS: &str = "vorschlaege.mindestens_zahlungen";
pub const EINSTELLUNG_BESITZ_AB: &str = "vorschlaege.besitz_ab_cent";
pub const EINSTELLUNG_UMBUCHUNG: &str = "plan.umbuchung_vorschlagen";

fn art_der_aufgabe(art: FundArt) -> &'static str {
    match art {
        FundArt::Vertrag => ART_VERTRAG,
        FundArt::Planposten => ART_PLANPOSTEN,
        FundArt::Besitz => ART_BESITZ,
        FundArt::Umbuchung => ART_UMBUCHUNG,
    }
}

fn zahl(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    let standard = einstellungen::definition(schluessel)?
        .standard
        .parse::<i64>()
        .unwrap_or(0);
    Ok(einstellungen::lesen(h, schluessel)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|w| *w >= 0)
        .unwrap_or(standard))
}

fn an(h: &Haushalt, schluessel: &str) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, schluessel)?.trim() != "nein")
}

/// Die eingestellten Regeln; Budgets aus dem Plan kommen dazu.
pub fn regeln(h: &Haushalt) -> Ergebnis<Regeln> {
    let mut budget_kategorien = HashSet::new();
    for p in plan::alle_posten(h)? {
        if p.art == plan::Art::Budget
            && let Some(k) = p.kategorie_id
        {
            budget_kategorien.insert(k);
            // Ein Budget für „Wohnen“ deckt auch „Wohnen › Einrichtung“.
            let mut stmt = h
                .conn
                .prepare_cached("SELECT id FROM kategorie WHERE eltern_id = ?1")?;
            for kind in stmt.query_map(params![k], |r| r.get::<_, i64>(0))? {
                budget_kategorien.insert(kind?);
            }
        }
    }
    Ok(Regeln {
        vertrag: an(h, EINSTELLUNG_VERTRAG)?,
        planposten: an(h, EINSTELLUNG_PLANPOSTEN)?,
        besitz: an(h, EINSTELLUNG_BESITZ)?,
        mindestens: zahl(h, EINSTELLUNG_MINDESTENS)?.clamp(2, 24) as usize,
        besitz_ab: Cent::new(zahl(h, EINSTELLUNG_BESITZ_AB)?),
        budget_kategorien,
        umbuchung: an(h, EINSTELLUNG_UMBUCHUNG)?,
    })
}

/// Alle Buchungen mit Kategorie und dem, was schon an ihnen hängt.
fn zeilen(h: &Haushalt) -> Ergebnis<Vec<Zeile>> {
    let mut stmt = h.conn.prepare(
        "SELECT u.id, u.konto_id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck,
                COALESCE(u.mandatsreferenz, ''), COALESCE(u.glaeubiger_id, ''), COALESCE(u.gegen_iban, ''),
                u.kategorie_id, COALESCE(k.kennung, ''), COALESCE(e.kennung, ''),
                CASE WHEN e.id IS NULL THEN COALESCE(k.name, '') ELSE e.name || ' › ' || k.name END,
                u.stufe = 'vorgemerkt',
                u.gegenbuchung_id IS NOT NULL OR COALESCE(k.kennung, '') = 'umbuchung',
                EXISTS(SELECT 1 FROM vertrag_zahlung z WHERE z.umsatz_id = u.id),
                (SELECT p.planposten_id FROM plan_erfuellung p WHERE p.umsatz_id = u.id),
                EXISTS(SELECT 1 FROM kauf x WHERE x.umsatz_id = u.id)
         FROM umsatz u
         JOIN konto ko ON ko.id = u.konto_id
         LEFT JOIN kategorie k ON k.id = u.kategorie_id
         LEFT JOIN kategorie e ON e.id = k.eltern_id
         WHERE ko.aktiv = 1",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Zeile {
                id: r.get(0)?,
                konto_id: r.get(1)?,
                datum: datum::lesen(&r.get::<_, String>(2)?).unwrap_or(Tag::MIN),
                betrag: Cent::new(r.get(3)?),
                gegenpartei: r.get(4)?,
                zweck: r.get(5)?,
                mandat: r.get::<_, String>(6)?.trim().to_string(),
                glaeubiger: r.get::<_, String>(7)?.trim().to_string(),
                iban: r.get::<_, String>(8)?.trim().to_string(),
                kategorie_id: r.get(9)?,
                kennung: r.get(10)?,
                eltern_kennung: r.get(11)?,
                kategorie_pfad: r.get(12)?,
                vorgemerkt: r.get(13)?,
                umbuchung: r.get(14)?,
                vertrag: r.get(15)?,
                planposten: r.get(16)?,
                kauf: r.get(17)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

/// Herkunft (Gegenpartei) aus dem Schlüssel einer Vorschlags-Aufgabe:
/// `vorschlaege.<art>:<konto>:<herkunft>`.
fn herkunft_aus_schluessel(schluessel: &str) -> Option<&str> {
    let (_, rest) = schluessel.split_once(':')?;
    let (_, herkunft) = rest.split_once(':')?;
    Some(herkunft)
}

/// Gegenparteien, zu denen schon geantwortet wurde („nein“ oder angenommen): Sie kommen nicht
/// wieder – auch nicht als andere Art oder auf einem anderen Konto.
fn beantwortete_herkunft(h: &Haushalt) -> Ergebnis<HashSet<String>> {
    let mut stmt = h.conn.prepare(
        "SELECT schluessel FROM aufgabe
         WHERE art LIKE 'vorschlaege.%' AND status = 'erledigt' AND antwort IS NOT NULL",
    )?;
    let liste = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste
        .iter()
        .filter_map(|s| herkunft_aus_schluessel(s).map(str::to_string))
        .collect())
}

/// Passt ein vorhandener Vertrag (auch ein beendeter) zu diesem Fund?
fn vertrag_passt(v: &vertraege::Vertrag, f: &Fund) -> bool {
    let gleich = |a: &str, b: &str| !a.trim().is_empty() && a.trim().eq_ignore_ascii_case(b.trim());
    if gleich(&v.mandatsreferenz, &f.mandat) {
        return true;
    }
    if gleich(&v.glaeubiger_id, &f.glaeubiger)
        && (v.mandatsreferenz.is_empty() || f.mandat.is_empty())
    {
        return true;
    }
    if v.konto_id != f.konto_id {
        return false;
    }
    let text = format!("{} {}", f.gegenpartei, f.zweck).to_lowercase();
    let enthaelt = |muster: &str, mindestens: usize| {
        let m = muster.trim().to_lowercase();
        m.chars().count() >= mindestens && text.contains(&m)
    };
    enthaelt(&v.anbieter, 4)
        || enthaelt(&v.suchtext, 3)
        || enthaelt(&v.referenz, 4)
        || gleich(&v.gegen_iban, &f.iban)
}

/// Erkennt ein vorhandener Planposten diese Zahlungen schon am Text?
fn planposten_passt(p: &plan::Planposten, f: &Fund) -> bool {
    let such = p.suchtext.trim().to_lowercase();
    p.konto_id == f.konto_id
        && (p.richtung == Richtung::Einnahme) == f.einnahme
        && such.chars().count() >= 3
        && format!("{} {}", f.gegenpartei, f.zweck)
            .to_lowercase()
            .contains(&such)
}

/// Steht diese Umbuchung schon im Plan (gleiche Konten und ähnlicher Betrag oder Erkennungstext)?
fn umbuchung_geplant(p: &plan::Planposten, f: &Fund) -> bool {
    let gleiche_konten = p.konto_id == f.konto_id
        && match f.gegenkonto_id {
            Some(an) => p.richtung == Richtung::Umbuchung && p.gegenkonto_id == Some(an),
            None => p.richtung != Richtung::Einnahme && p.gegenkonto_id.is_none(),
        };
    if !gleiche_konten {
        return false;
    }
    let such = p.suchtext.trim().to_lowercase();
    let text_passt = such.chars().count() >= 3
        && format!("{} {}", f.gegenpartei, f.zweck)
            .to_lowercase()
            .contains(&such);
    let abstand = (p.betrag.als_cent() - f.betrag.als_cent()).abs();
    text_passt || (f.gegenkonto_id.is_some() && abstand * 100 <= f.betrag.als_cent() * 15)
}

/// Die Funde, die heute gefragt werden dürfen: ohne Doppeltes (Vertrag oder Planposten gibt es
/// schon, der Wächter fragt schon, schon geantwortet, Gegenstand schon erfasst), ohne
/// Ausgeblendetes („kein Vertrag“ nach Regel oder KI, Schritt 7 · V) und mit zusammengefassten
/// Doppelten (gleiche Gegenpartei auf mehreren Konten). Schreibt nichts.
pub fn funde(h: &Haushalt) -> Ergebnis<Vec<Fund>> {
    Ok(aufteilen(h)?.0)
}

/// Funde, die als „offensichtlich kein Vertrag“ ausgeblendet sind, mit dem Grund (Schritt 7 · V).
pub fn ausgeblendete(h: &Haushalt) -> Ergebnis<Vec<(Fund, String)>> {
    Ok(aufteilen(h)?.1)
}

/// Sichtbare Funde (Doppelte zusammengefasst) und ausgeblendete mit Grund.
type Aufgeteilt = (Vec<Fund>, Vec<(Fund, String)>);

/// Teilt die Funde in sichtbare und ausgeblendete.
fn aufteilen(h: &Haushalt) -> Ergebnis<Aufgeteilt> {
    let roh = funde_roh(h)?;
    if roh.is_empty() {
        return Ok((roh, Vec::new()));
    }
    let gespeichert = liste::gespeichert(h)?;
    let mut sichtbar = Vec::new();
    let mut aus = Vec::new();
    for f in roh {
        let g = gespeichert.get(&f.herkunft);
        match liste::kein_vertrag(&f, g) {
            Some(grund) if !g.is_some_and(|g| g.zeigen) => aus.push((f, grund)),
            _ => sichtbar.push(f),
        }
    }
    Ok((zusammenfassen(sichtbar), aus))
}

/// Gleiche Gegenpartei (gleiche Herkunft) auf mehreren Konten: ein Vorschlag. Er steht beim Konto
/// mit der jüngsten Zahlung (dann mit den meisten Zahlungen); die anderen hängen als `doppelt` daran.
/// Eine Antwort gilt ohnehin für die Herkunft auf allen Konten ([`beantwortete_herkunft`]).
fn zusammenfassen(funde: Vec<Fund>) -> Vec<Fund> {
    let mut aus: Vec<Fund> = Vec::with_capacity(funde.len());
    for f in funde {
        let teilbar = matches!(f.art, FundArt::Vertrag | FundArt::Planposten);
        let vorhanden = aus.iter().position(|x| {
            teilbar && x.art == f.art && x.herkunft == f.herkunft && x.konto_id != f.konto_id
        });
        let Some(i) = vorhanden else {
            aus.push(f);
            continue;
        };
        let besser = |a: &Fund, b: &Fund| {
            (a.letzte, a.anzahl(), -a.konto_id) > (b.letzte, b.anzahl(), -b.konto_id)
        };
        let (mut haupt, neben) = if besser(&f, &aus[i]) {
            (f, aus[i].clone())
        } else {
            (aus[i].clone(), f)
        };
        haupt.doppelt.extend(neben.doppelt.iter().cloned());
        haupt.doppelt.push(erkennen::Doppelt {
            konto_id: neben.konto_id,
            umsaetze: neben.umsaetze.clone(),
            betrag: neben.betrag,
            letzte: neben.letzte,
        });
        aus[i] = haupt;
    }
    aus
}

/// Alle Funde ohne Ausblenden und Zusammenfassen.
fn funde_roh(h: &Haushalt) -> Ergebnis<Vec<Fund>> {
    let regeln = regeln(h)?;
    if !regeln.vertrag && !regeln.planposten && !regeln.besitz && !regeln.umbuchung {
        return Ok(Vec::new());
    }
    let zeilen = zeilen(h)?;
    let mut alle = erkennen::finden(&zeilen, &regeln);
    if regeln.umbuchung {
        let mut konto_bis: BTreeMap<i64, Tag> = BTreeMap::new();
        for z in &zeilen {
            let e = konto_bis.entry(z.konto_id).or_insert(z.datum);
            *e = (*e).max(z.datum);
        }
        alle.extend(erkennen::umbuchungen_finden(
            &crate::kategorien::umbuchungen::alle(h)?,
            &regeln,
            &konto_bis,
        ));
    }
    if alle.is_empty() {
        return Ok(alle);
    }
    let vertraege = vertraege::alle(h)?;
    let posten = plan::alle_posten(h)?;
    let beantwortet = beantwortete_herkunft(h)?;
    // Fragt der Wächter schon nach einer dieser Lastschriften („neue Lastschrift“ – dort gibt es
    // auch „Vertrag anlegen“), wartet der Vorschlag. Preiserhöhung und doppelte Abbuchung sind
    // andere Fragen und halten ihn nicht auf.
    let waechter: HashSet<i64> = aufgaben::offene(h)?
        .into_iter()
        .filter(|a| a.art == crate::waechter::AUFGABE_NEUE_LASTSCHRIFT)
        .filter_map(|a| a.bezug.filter(|b| b.art == "umsatz").map(|b| b.id))
        .collect();
    let kaeufe = crate::besitz::kaeufe(h)?;
    let tage = zahl(h, "besitz.zahlung_tage")?;
    Ok(alle
        .into_iter()
        .filter(|f| !beantwortet.contains(&f.herkunft))
        .filter(|f| match f.art {
            FundArt::Besitz => !kaeufe.iter().any(|k| {
                k.preis == Some(f.betrag) && (k.kaufdatum - f.letzte).whole_days().abs() <= tage
            }),
            FundArt::Umbuchung => !posten.iter().any(|p| umbuchung_geplant(p, f)),
            _ => {
                !f.umsaetze.iter().any(|u| waechter.contains(u))
                    && !vertraege.iter().any(|v| vertrag_passt(v, f))
                    && !(f.art == FundArt::Planposten
                        && posten.iter().any(|p| planposten_passt(p, f)))
            }
        })
        .collect())
}

pub(crate) fn konto_namen(h: &Haushalt) -> Ergebnis<HashMap<i64, String>> {
    let mut stmt = h.conn.prepare("SELECT id, name FROM konto")?;
    let liste = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

pub(crate) fn wer(f: &Fund) -> &str {
    if f.gegenpartei.is_empty() {
        "Unbekannte Gegenpartei"
    } else {
        &f.gegenpartei
    }
}

pub(crate) fn rhythmus_wort(r: Rhythmus) -> &'static str {
    match r {
        Rhythmus::Monatlich => "jeden Monat",
        Rhythmus::Vierteljaehrlich => "alle drei Monate",
        Rhythmus::Halbjaehrlich => "jedes halbe Jahr",
        Rhythmus::Jaehrlich => "einmal im Jahr",
        Rhythmus::Einmalig => "einmal",
    }
}

/// Titel (die Frage) und Text (nur Tatsachen aus den Buchungen) eines Fundes.
pub fn beschreiben(f: &Fund, konto: &str) -> (String, String) {
    let wer = wer(f);
    let titel = match (f.art, f.einnahme) {
        (FundArt::Vertrag, _) => format!("Vertrag mit „{wer}“?"),
        (FundArt::Planposten, true) => format!("Regelmäßiger Eingang von „{wer}“ – planen?"),
        (FundArt::Planposten, false) => format!("Regelmäßige Zahlung an „{wer}“ – planen?"),
        (FundArt::Besitz, _) => format!("„{wer}“ {} – in Besitz aufnehmen?", f.betrag.anzeigen()),
        (FundArt::Umbuchung, _) => format!("Regelmäßige Umbuchung „{wer}“ – planen?"),
    };
    let richtung = if f.einnahme { "auf" } else { "von" };
    let kategorie = if f.kategorie_pfad.is_empty() {
        String::new()
    } else {
        format!(" Kategorie: {}.", f.kategorie_pfad)
    };
    let text = match f.art {
        FundArt::Besitz => format!(
            "Am {} für {} {richtung} {konto} bezahlt.{kategorie} Als Gegenstand behält das Programm Garantie und Rückgabe im Blick.",
            datum::anzeigen(f.letzte),
            f.betrag.anzeigen()
        ),
        _ => {
            let mut saetze = Vec::new();
            match (f.rhythmus, f.rhythmus_aus_abstand) {
                (Some(r), true) => saetze.push(format!(
                    "{} Zahlungen {}, zuletzt {} am {} {richtung} {konto}.",
                    f.anzahl(),
                    rhythmus_wort(r),
                    f.betrag.anzeigen(),
                    datum::anzeigen(f.letzte)
                )),
                (Some(r), false) => saetze.push(format!(
                    "{} am {} {richtung} {konto}; laut Verwendungszweck {}.",
                    f.betrag.anzeigen(),
                    datum::anzeigen(f.letzte),
                    rhythmus_wort(r)
                )),
                (None, _) => saetze.push(format!(
                    "{} am {} {richtung} {konto}. Wie oft gezahlt wird, zeigt eine einzelne Buchung noch nicht.",
                    f.betrag.anzeigen(),
                    datum::anzeigen(f.letzte)
                )),
            }
            if let Some(satz) = aenderung_text(f) {
                saetze.push(satz);
            } else if f.schwankt() {
                saetze.push(format!(
                    "Der Betrag lag zwischen {} und {}.",
                    f.kleinster.anzeigen(),
                    f.groesster.anzeigen()
                ));
            }
            if !f.mandat.is_empty() {
                saetze.push(format!("Lastschrift mit Mandat {}.", f.mandat));
            }
            if !kategorie.is_empty() {
                saetze.push(kategorie.trim().to_string());
            }
            if let Some(n) = f.naechste {
                saetze.push(format!(
                    "Geht es so weiter, kommt die nächste am {}.",
                    datum::anzeigen(n)
                ));
            }
            saetze.join(" ")
        }
    };
    (titel, text)
}

/// Schritt 7 · V: Satz zu einer einmaligen Betragsänderung, z. B. „Zuletzt 1.240,00 €, vorher
/// 1.120,00 € – Erhöhung ab 10/2026?“ (als Frage: Ob es eine Erhöhung ist, weiß nur der Vertrag).
pub fn aenderung_text(f: &Fund) -> Option<String> {
    let (vorher, ab) = f.aenderung?;
    let wort = if f.betrag > vorher {
        "Erhöhung"
    } else {
        "Senkung"
    };
    Some(format!(
        "Zuletzt {}, vorher {} – {wort} ab {:02}/{}?",
        f.betrag.anzeigen(),
        vorher.anzeigen(),
        u8::from(ab.month()),
        ab.year()
    ))
}

/// Schritt 7 · V: Satz zu zusammengefassten Doppelten (gleiche Gegenpartei auf anderen Konten).
pub fn doppelt_text(f: &Fund, konten: &HashMap<i64, String>) -> Option<String> {
    if f.doppelt.is_empty() {
        return None;
    }
    let teile: Vec<String> = f
        .doppelt
        .iter()
        .map(|d| {
            let konto = konten
                .get(&d.konto_id)
                .map(String::as_str)
                .unwrap_or("einem anderen Konto");
            let n = d.umsaetze.len();
            format!(
                "{konto} ({} {}, zuletzt {} am {})",
                n,
                if n == 1 { "Zahlung" } else { "Zahlungen" },
                d.betrag.anzeigen(),
                datum::anzeigen(d.letzte)
            )
        })
        .collect();
    let anders = f.doppelt.iter().any(|d| d.betrag != f.betrag);
    Some(format!(
        "Gleiche Gegenpartei auch von {} – als ein Vorschlag zusammengefasst{}",
        teile.join(" und "),
        if anders {
            "; der Betrag ist anders – vielleicht ein zweiter Vertrag."
        } else {
            "."
        }
    ))
}

/// Titel und Text einer regelmäßigen Umbuchung mit den Namen beider Konten.
pub fn beschreiben_umbuchung(f: &Fund, von: &str, an: &str) -> (String, String) {
    let titel = format!("Regelmäßige Umbuchung {von} → {an} – planen?");
    let mut saetze = vec![format!(
        "{} Umbuchungen {}, zuletzt {} am {}{}.",
        f.umbuchungen,
        rhythmus_wort(f.rhythmus.unwrap_or(Rhythmus::Monatlich)),
        f.betrag.anzeigen(),
        datum::anzeigen(f.letzte),
        if f.zweck.is_empty() {
            String::new()
        } else {
            format!(" („{}“)", f.zweck)
        }
    )];
    if f.schwankt() {
        saetze.push(format!(
            "Der Betrag lag zwischen {} und {}.",
            f.kleinster.anzeigen(),
            f.groesster.anzeigen()
        ));
    }
    saetze.push(
        "Noch nicht im Plan – die Vorschau beider Konten kennt sie erst, wenn sie geplant ist."
            .into(),
    );
    if let Some(n) = f.naechste {
        saetze.push(format!(
            "Geht es so weiter, kommt die nächste am {}.",
            datum::anzeigen(n)
        ));
    }
    (titel, saetze.join(" "))
}

/// Name des Ziels einer Umbuchung: das Konto im Programm oder die Gegenpartei außerhalb.
pub(crate) fn ziel_name(f: &Fund, konten: &HashMap<i64, String>) -> String {
    match f.gegenkonto_id {
        Some(an) => konten.get(&an).cloned().unwrap_or_default(),
        None if !f.gegenpartei.is_empty() => format!("{} (eigenes Konto außerhalb)", f.gegenpartei),
        None => "eigenes Konto außerhalb".into(),
    }
}

fn antworten(f: &Fund) -> Vec<Antwort> {
    let a = |kennung: &str, text: &str| Antwort {
        kennung: kennung.into(),
        text: text.into(),
    };
    match f.art {
        FundArt::Vertrag => {
            let mut liste = vec![a(ANTWORT_VERTRAG, "Vertrag anlegen …")];
            if f.planposten_id.is_none() {
                liste.push(a(ANTWORT_PLANPOSTEN, "Nur als Planposten …"));
            }
            liste.push(a(ANTWORT_NEIN, "Nein, kein Vertrag"));
            liste
        }
        FundArt::Planposten if f.einnahme => vec![
            a(ANTWORT_PLANPOSTEN, "Als Planposten …"),
            a(ANTWORT_NEIN, "Nein, nicht planen"),
        ],
        FundArt::Planposten => vec![
            a(ANTWORT_PLANPOSTEN, "Als Planposten …"),
            a(ANTWORT_VERTRAG, "Vertrag anlegen …"),
            a(ANTWORT_NEIN, "Nein, nicht planen"),
        ],
        FundArt::Besitz => vec![
            a(ANTWORT_BESITZ, "In Besitz aufnehmen …"),
            a(ANTWORT_NEIN, "Nein, nicht aufnehmen"),
        ],
        FundArt::Umbuchung => vec![
            a(ANTWORT_UMBUCHUNG, "Als regelmäßige Umbuchung planen …"),
            a(ANTWORT_NEIN, "Nein, nicht planen"),
        ],
    }
}

/// Stand einer Aufgabe: (Status, Antwort).
fn aufgabe_stand(h: &Haushalt, schluessel: &str) -> Ergebnis<Option<(String, Option<String>)>> {
    use rusqlite::OptionalExtension;
    Ok(h.conn
        .query_row(
            "SELECT status, antwort FROM aufgabe WHERE schluessel = ?1",
            params![schluessel],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Meldet jeden Fund als Aufgabe (ein Schlüssel je Art, Konto und Gegenpartei) und erledigt
/// Vorschläge, die nicht mehr passen (z. B. weil der Vertrag inzwischen anders angelegt wurde).
/// Ein so von selbst erledigter Vorschlag darf wiederkommen; einer mit Antwort nicht.
/// Rückgabe: die gemeldeten Funde mit ihrer Aufgabe.
pub fn aktualisieren(h: &Haushalt) -> Ergebnis<Vec<(Fund, i64)>> {
    if h.ist_nur_lesend() {
        return Ok(Vec::new());
    }
    let funde = funde(h)?;
    let konten = konto_namen(h)?;
    let schritt = h.schritt()?;
    let mut gemeldet = Vec::new();
    let mut aktuell = HashSet::new();
    for f in funde {
        let schluessel = f.schluessel();
        let stand = aufgabe_stand(h, &schluessel)?;
        // Mit Antwort erledigt: bleibt erledigt. Von selbst erledigt: darf wieder aufgehen.
        let wieder = match &stand {
            Some((status, antwort)) if status != "offen" => {
                if antwort.is_some() {
                    continue;
                }
                true
            }
            _ => false,
        };
        let konto = konten
            .get(&f.konto_id)
            .map(String::as_str)
            .unwrap_or("dem Konto");
        let (titel, mut text) = if f.art == FundArt::Umbuchung {
            beschreiben_umbuchung(&f, konto, &ziel_name(&f, &konten))
        } else {
            beschreiben(&f, konto)
        };
        if let Some(satz) = doppelt_text(&f, &konten) {
            text = format!("{text} {satz}");
        }
        let id = aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &schluessel,
                art: art_der_aufgabe(f.art),
                titel: &titel,
                text: &text,
                wichtig: false,
                faellig: None,
                bezug: f.umsaetze.last().map(|u| Bezug {
                    art: "umsatz".into(),
                    id: *u,
                }),
                antworten: antworten(&f),
            },
            wieder,
        )?;
        aktuell.insert(schluessel);
        gemeldet.push((f, id));
    }
    for a in aufgaben::offene(h)? {
        if a.art.starts_with("vorschlaege.") && !aktuell.contains(&a.schluessel) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    schritt.commit()?;
    Ok(gemeldet)
}

/// Nach jedem Einlesen und Buchen (`buchungen::nach_dem_buchen`): alle Zeiträume prüfen.
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    if neue_umsaetze.is_empty() || h.ist_nur_lesend() {
        return Ok(());
    }
    aktualisieren(h).map(|_| ())
}

/// Antwort aus „Zu erledigen“. „nein“ und `formular:…` werden in der Aufgabe selbst gemerkt;
/// angelegt wird nichts – das tut der Mensch im Formular (siehe [`angenommen`]).
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

// ───────────────────────── Folgefrage nach dem Zuordnen ─────────────────────────

/// Kurze Folgefrage nach dem Zuordnen einer Kategorie im Buchungsdialog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Folgefrage {
    pub aufgabe_id: i64,
    /// `vertrag`, `planposten` oder `besitz`.
    pub art: String,
    /// Ganzer Satz, z. B. „Steckt ein Vertrag hinter „Versicherung Muster AG“?“
    pub text: String,
    /// Beschriftung des Knopfs, z. B. „Vertrag anlegen …“.
    pub aktion: String,
    /// Zweiter Knopf, z. B. „Nein, kein Vertrag“; gilt für diese Gegenpartei dauerhaft.
    pub nein: String,
    /// Antwort-Kennung für „Nein“ (an `aufgabe_beantworten`).
    pub nein_kennung: String,
}

/// Gibt es zu dieser Buchung (jetzt, nach dem Zuordnen) einen offenen Vorschlag?
pub fn zur_buchung(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Option<Folgefrage>> {
    let gemeldet = aktualisieren(h)?;
    let offen: HashSet<i64> = aufgaben::offene(h)?.iter().map(|a| a.id).collect();
    Ok(gemeldet
        .into_iter()
        .find(|(f, id)| offen.contains(id) && f.umsaetze.contains(&umsatz_id))
        .map(|(f, id)| {
            let wer = wer(&f).to_string();
            let (text, aktion, nein) = match f.art {
                FundArt::Vertrag => (
                    format!("Steckt ein Vertrag hinter „{wer}“?"),
                    "Vertrag anlegen …",
                    "Nein, kein Vertrag",
                ),
                FundArt::Planposten => (
                    format!("„{wer}“ kommt regelmäßig – als Planposten aufnehmen?"),
                    "Als Planposten …",
                    "Nein, nicht planen",
                ),
                FundArt::Besitz => (
                    format!("„{wer}“ als Gegenstand mit Garantie aufnehmen?"),
                    "In Besitz aufnehmen …",
                    "Nein, nicht aufnehmen",
                ),
                FundArt::Umbuchung => (
                    "Diese Umbuchung kommt regelmäßig – als regelmäßige Umbuchung planen?".into(),
                    "Als regelmäßige Umbuchung planen …",
                    "Nein, nicht planen",
                ),
            };
            Folgefrage {
                aufgabe_id: id,
                art: f.art.kennung().into(),
                text,
                aktion: aktion.into(),
                nein: nein.into(),
                nein_kennung: ANTWORT_NEIN.into(),
            }
        }))
}

// ───────────────────────── Vorausgefülltes Formular ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VorschlagBuchung {
    pub umsatz_id: i64,
    pub datum: String,
    pub betrag: BetragAnzeige,
    /// „Versicherung Muster AG · Beiträge 10/2026“
    pub text: String,
}

/// Alles, was das Formular zum Vorausfüllen braucht. Genau eines von `vertrag`, `planposten`,
/// `besitz` ist gesetzt (nach `art`).
#[derive(Clone, Debug, Serialize)]
pub struct Vorlage {
    pub aufgabe_id: i64,
    /// `vertrag`, `planposten` oder `besitz`.
    pub art: String,
    /// Ein Satz über dem Formular: woraus vorausgefüllt wurde und was zu prüfen ist.
    pub hinweis: String,
    /// Was die KI ergänzt hat (oder warum nicht); `None` ohne KI.
    pub ki: Option<String>,
    pub buchungen: Vec<VorschlagBuchung>,
    pub vertrag: Option<VertragEingabe>,
    pub planposten: Option<PostenEingabe>,
    pub besitz: Option<KaufEingabe>,
    /// Schritt 7 · U: Formular „Regelmäßige Umbuchung“.
    pub umbuchung: Option<UmbuchungEingabe>,
    /// Konten zur Auswahl (nur für das Umbuchungs-Formular gefüllt).
    pub konten: Vec<KontoWahl>,
    /// Schritt 7 · V: große Angaben oben im Dialog (Anbieter, Betrag, Rhythmus, Konto, nächste
    /// Fälligkeit, Sicherheit, Betragsänderung). Bei Verträgen und Umbuchungen.
    pub uebersicht: Option<liste::Uebersicht>,
    /// Die KI ist bereit, hat diesen Vorschlag aber noch nicht eingeordnet: „Mit KI ergänzen“
    /// startet die Einordnung im Hintergrund (der Dialog wartet nicht).
    pub ki_moeglich: bool,
    /// Review 3: Überschrift der zugehörigen Buchungen (zugeklappt am Ende jedes Dialogs), z. B.
    /// „Zugehörige Buchungen: 4 (2 Umbuchungen, je zwei Seiten)“.
    pub buchungen_titel: String,
    /// Review 3: Bei einer Betragsänderung die Zeile direkt unter dem Betrag, z. B. „Bis
    /// 30.09.2026: 1.120,00 € (wird mitgespeichert) – dieser Betrag ab 01.10.2026.“
    pub betrag_vorher: Option<String>,
    /// Review 3: Auswahl „Wie oft“ (nur beim Umbuchungs-Formular gefüllt; Vertrag: aus der Ansicht).
    pub rhythmen: Vec<plan::RhythmusWahl>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KontoWahl {
    pub id: i64,
    pub name: String,
}

/// Formular „Regelmäßige Umbuchung“: von Konto, an Konto, Betrag, Rhythmus, nächster Termin.
/// Texte wie im Formular (Betrag „135,00“, Datum „05.12.2026“); geprüft wird beim Planen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UmbuchungEingabe {
    pub aufgabe_id: i64,
    pub name: String,
    pub von_konto_id: i64,
    /// `None` = eigenes Konto außerhalb des Programms (Depot, weitere eigene IBAN).
    pub an_konto_id: Option<i64>,
    /// Anzeige des Ziels außerhalb, z. B. „Depotbank Beispiel“; sonst leer.
    #[serde(default)]
    pub ausserhalb: String,
    pub betrag: String,
    pub rhythmus: Rhythmus,
    /// Nächster Termin „05.12.2026“.
    pub naechster: String,
    /// Erkennungstext, an dem die Buchungen den Termin erfüllen.
    #[serde(default)]
    pub suchtext: String,
    /// Die Buchungen des Vorschlags (beide Seiten), werden dem Posten zugeordnet.
    #[serde(default)]
    pub umsaetze: Vec<i64>,
}

/// Ergebnis von [`umbuchung_planen`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UmbuchungGeplant {
    pub planposten_id: i64,
    /// Satz für die Meldung.
    pub satz: String,
}

/// Was die KI zu einem Vorschlag beitragen darf: nur Namen und Art, nie Beträge oder Daten.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ergaenzung {
    pub vertrag_art: Option<vertraege::Art>,
    pub anbieter: Option<String>,
    pub name: Option<String>,
    pub gegenstand: Option<String>,
    /// Ein Satz für den Menschen.
    pub satz: String,
}

/// Offene Vorschläge „regelmäßige Umbuchung“: (Aufgabe, Umsätze der Reihe). Für „Planen →“ in der
/// Übersicht der Umbuchungen (Review 3, Befund 13).
pub(crate) fn umbuchung_aufgaben(h: &Haushalt) -> Ergebnis<Vec<(i64, Vec<i64>)>> {
    let offen: HashMap<String, i64> = aufgaben::offene(h)?
        .into_iter()
        .filter(|a| a.art == ART_UMBUCHUNG)
        .map(|a| (a.schluessel, a.id))
        .collect();
    if offen.is_empty() {
        return Ok(Vec::new());
    }
    Ok(funde(h)?
        .into_iter()
        .filter(|f| f.art == FundArt::Umbuchung)
        .filter_map(|f| offen.get(&f.schluessel()).map(|id| (*id, f.umsaetze)))
        .collect())
}

fn fund_zur_aufgabe(h: &Haushalt, aufgabe_id: i64) -> Ergebnis<(Aufgabe, Fund)> {
    let aufgabe = aufgaben::offene(h)?
        .into_iter()
        .find(|a| a.id == aufgabe_id)
        .ok_or_else(|| Fehler::Ungueltig("Dieser Vorschlag ist schon erledigt.".into()))?;
    let fund = funde(h)?
        .into_iter()
        .find(|f| f.schluessel() == aufgabe.schluessel)
        .ok_or_else(|| {
            Fehler::Ungueltig(
                "Dieser Vorschlag passt nicht mehr zu den Buchungen (inzwischen zugeordnet oder geändert)."
                    .into(),
            )
        })?;
    Ok((aufgabe, fund))
}

fn buchungen_zum_fund(h: &Haushalt, f: &Fund) -> Ergebnis<Vec<VorschlagBuchung>> {
    let mut stmt = h.conn.prepare_cached(
        "SELECT datum, betrag_cent, gegenpartei, verwendungszweck FROM umsatz WHERE id = ?1",
    )?;
    let mut liste = Vec::new();
    for id in f.umsaetze.iter().rev() {
        let (tag, cent, gp, zweck): (String, i64, String, String) = stmt
            .query_row(params![id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
        let text = [gp.trim(), zweck.trim()]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        liste.push(VorschlagBuchung {
            umsatz_id: *id,
            datum: datum::lesen(&tag).map(datum::anzeigen).unwrap_or(tag),
            betrag: Cent::new(cent).into(),
            text,
        });
    }
    Ok(liste)
}

/// Review 3: Überschrift der zugehörigen Buchungen. Bei Umbuchungen zwischen eigenen Konten hat
/// jede Umbuchung zwei Seiten – das sagt die Überschrift, damit die Zahlen zusammenpassen.
fn buchungen_titel(f: &Fund, anzahl: usize) -> String {
    if f.art == FundArt::Umbuchung && f.umbuchungen > 0 && anzahl == 2 * f.umbuchungen {
        format!(
            "Zugehörige Buchungen: {anzahl} ({} {}, je zwei Seiten)",
            f.umbuchungen,
            if f.umbuchungen == 1 {
                "Umbuchung"
            } else {
                "Umbuchungen"
            }
        )
    } else {
        format!("Zugehörige Buchungen ({anzahl})")
    }
}

/// Review 3: Der frühere Betrag bei einer Betragsänderung, als Zeile unter dem Feld „Betrag“
/// (gespeichert wird er in [`ratenverlauf_uebernehmen`], außer bei Kredit und Ratenkauf).
pub fn betrag_vorher_text(f: &Fund) -> Option<String> {
    let (vorher, ab) = f.aenderung?;
    Some(format!(
        "Bis {}: {} (wird mitgespeichert) – dieser Betrag ab {}.",
        datum::anzeigen(ab - time::Duration::days(1)),
        vorher.anzeigen(),
        datum::anzeigen(ab)
    ))
}

/// Vorausgefülltes Vertragsformular mit der Gruppe der Einordnung (Regel oder KI), damit der
/// angelegte Vertrag in derselben Gruppe steht wie sein Vorschlag (Review 3).
fn vertrag_eingabe_eingeordnet(f: &Fund, g: Option<&liste::Gespeichert>) -> VertragEingabe {
    let e = liste::ergaenzung(f, g);
    let mut eingabe = vertrag_eingabe(f, &e);
    let gruppe = liste::gesamt(f, g).gruppe;
    eingabe.gruppe = vertraege::gruppe::Gruppe::zum_speichern(eingabe.art, Some(gruppe))
        .map(|g| g.kennung().to_string())
        .unwrap_or_default();
    eingabe
}

fn vertrag_eingabe(f: &Fund, e: &Ergaenzung) -> VertragEingabe {
    VertragEingabe {
        id: None,
        art: e.vertrag_art.unwrap_or(f.vertrag_art),
        name: e.name.clone().unwrap_or_else(|| f.gegenpartei.clone()),
        anbieter: e.anbieter.clone().unwrap_or_else(|| f.gegenpartei.clone()),
        anbieter_anschrift: String::new(),
        referenz: String::new(),
        konto_id: f.konto_id,
        rhythmus: f.rhythmus.unwrap_or(Rhythmus::Monatlich),
        erste_faelligkeit: datum::anzeigen(f.erste),
        letzte_faelligkeit: String::new(),
        schlussrate: String::new(),
        darlehen: String::new(),
        rate: f.betrag.zahl(),
        zins: String::new(),
        gebuehr: String::new(),
        bindung_bis: String::new(),
        bindung_fundstelle: String::new(),
        kondition_ab: String::new(),
        suchtext: String::new(),
        glaeubiger_id: f.glaeubiger.clone(),
        mandatsreferenz: f.mandat.clone(),
        gegen_iban: f.iban.clone(),
        laufzeit_bis: String::new(),
        verlaengerung_monate: String::new(),
        kuendigungsfrist_zahl: String::new(),
        kuendigungsfrist_einheit: Einheit::Monate,
        kuendigung_fundstelle: String::new(),
        plan: if f.planposten_id.is_some() {
            "vorhanden".into()
        } else {
            "neu".into()
        },
        planposten_id: f.planposten_id,
        dokumente: Vec::new(),
        notiz: String::new(),
        gruppe: String::new(),
    }
}

fn posten_eingabe(f: &Fund, e: &Ergaenzung) -> PostenEingabe {
    PostenEingabe {
        id: None,
        name: e.name.clone().unwrap_or_else(|| f.gegenpartei.clone()),
        konto_id: f.konto_id,
        gegenkonto_id: None,
        kategorie_id: f.kategorie_id,
        richtung: if f.einnahme {
            Richtung::Einnahme
        } else {
            Richtung::Ausgabe
        },
        art: plan::Art::Fest,
        betrag: f.betrag.zahl(),
        rhythmus: f.rhythmus.unwrap_or(Rhythmus::Monatlich),
        faelligkeitstag: f.letzte.day(),
        ab: datum::anzeigen(f.erste),
        bis: String::new(),
        gehalt: f.gehalt,
        person_id: None,
        suchtext: f.gegenpartei.clone(),
    }
}

fn kauf_eingabe(f: &Fund, e: &Ergaenzung) -> KaufEingabe {
    KaufEingabe {
        id: None,
        name: e.gegenstand.clone().unwrap_or_default(),
        haendler: e.anbieter.clone().unwrap_or_else(|| f.gegenpartei.clone()),
        kaufdatum: datum::anzeigen(f.letzte),
        lieferdatum: String::new(),
        preis: f.betrag.zahl(),
        online: crate::suche::normalisieren(&format!("{} {}", f.gegenpartei, f.zweck))
            .contains("online"),
        betrieb: false,
        seriennummer: String::new(),
        garantie_monate: String::new(),
        notiz: String::new(),
    }
}

fn umbuchung_eingabe(f: &Fund, aufgabe_id: i64) -> UmbuchungEingabe {
    let name = if f.zweck.chars().filter(|c| c.is_alphabetic()).count() >= 3 {
        f.zweck.clone()
    } else {
        "Umbuchung".into()
    };
    UmbuchungEingabe {
        aufgabe_id,
        name,
        von_konto_id: f.konto_id,
        an_konto_id: f.gegenkonto_id,
        ausserhalb: if f.gegenkonto_id.is_none() {
            f.gegenpartei.clone()
        } else {
            String::new()
        },
        betrag: f.betrag.zahl(),
        rhythmus: f.rhythmus.unwrap_or(Rhythmus::Monatlich),
        naechster: f.naechste.map(datum::anzeigen).unwrap_or_default(),
        suchtext: if f.gegenkonto_id.is_none() {
            f.gegenpartei.clone()
        } else {
            String::new()
        },
        umsaetze: f.umsaetze.clone(),
    }
}

fn hinweis_text(f: &Fund, art: FundArt) -> String {
    let aus = if f.anzahl() == 1 {
        "Vorausgefüllt aus einer Buchung".to_string()
    } else {
        format!("Vorausgefüllt aus {} Buchungen", f.anzahl())
    };
    match art {
        FundArt::Vertrag if f.rhythmus.is_none() => format!(
            "{aus}. Wie oft gezahlt wird, ist noch unbekannt – bitte prüfen; Laufzeit und Kündigungsfrist stehen im Vertrag."
        ),
        FundArt::Vertrag if f.aenderung.is_some() => format!(
            "{aus}. Der Betrag hat sich geändert: Beim Speichern gilt der frühere Betrag bis zur Änderung, danach der neue. Bitte prüfen und ergänzen, z. B. Laufzeit und Kündigungsfrist aus dem Vertrag."
        ),
        FundArt::Vertrag => format!(
            "{aus}. Bitte prüfen und ergänzen, z. B. Laufzeit und Kündigungsfrist aus dem Vertrag."
        ),
        FundArt::Planposten => {
            format!("{aus}. Bitte prüfen; die Buchungen werden dem Posten zugeordnet.")
        }
        FundArt::Besitz => {
            format!("{aus}. Bitte den Gegenstand benennen; Garantie in Monaten, wenn bekannt.")
        }
        FundArt::Umbuchung => format!(
            "Vorausgefüllt aus {} Umbuchungen. Geplant erscheint sie in der Vorschau beider Konten; die bisherigen Umbuchungen erfüllen ihre Termine. Überwiesen wird nichts.",
            f.umbuchungen
        ),
    }
}

/// Vorausgefülltes Formular zu einem Vorschlag. `art`: welches Formular (ein Vertrags-Fund lässt
/// sich auch nur als Planposten anlegen). Mit KI ergänzt sie Art und Namen; das Ergebnis wird
/// wiederverwendet, ein zweites Öffnen kostet nichts.
pub fn vorlage(h: &Haushalt, aufgabe_id: i64, art: &str, heute: Tag) -> Ergebnis<Vorlage> {
    let (_, f) = fund_zur_aufgabe(h, aufgabe_id)?;
    let ziel = match art {
        "vertrag" => FundArt::Vertrag,
        "planposten" => FundArt::Planposten,
        "besitz" => FundArt::Besitz,
        "umbuchung" if f.art == FundArt::Umbuchung => FundArt::Umbuchung,
        _ => return Err(Fehler::Ungueltig("Dieses Formular gibt es nicht.".into())),
    };
    let buchungen = buchungen_zum_fund(h, &f)?;
    if ziel == FundArt::Umbuchung {
        // Ohne KI: Konten, Betrag und Rhythmus stehen vollständig in den Buchungen.
        let mut stmt = h
            .conn
            .prepare("SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
        let konten = stmt
            .query_map([], |r| {
                Ok(KontoWahl {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        return Ok(Vorlage {
            aufgabe_id,
            art: ziel.kennung().into(),
            hinweis: hinweis_text(&f, ziel),
            ki: None,
            buchungen: buchungen.clone(),
            vertrag: None,
            planposten: None,
            besitz: None,
            umbuchung: Some(umbuchung_eingabe(&f, aufgabe_id)),
            konten,
            uebersicht: Some(liste::uebersicht(&f, None, &konto_namen(h)?)),
            ki_moeglich: false,
            buchungen_titel: buchungen_titel(&f, buchungen.len()),
            betrag_vorher: None,
            rhythmen: Rhythmus::wahl(false),
        });
    }
    if ziel == FundArt::Vertrag {
        // Schritt 7 · V: Der Dialog wartet nie auf die KI. Hat sie den Vorschlag schon eingeordnet
        // (im Hintergrund, „Mit KI einordnen“), gilt ihr Ergebnis; sonst die festen Regeln.
        let gespeichert = liste::gespeichert(h)?;
        let g = gespeichert.get(&f.herkunft);
        let e = liste::ergaenzung(&f, g);
        let von_ki = g.is_some_and(|g| g.ki.is_some());
        return Ok(Vorlage {
            aufgabe_id,
            art: ziel.kennung().into(),
            hinweis: hinweis_text(&f, ziel),
            ki: von_ki.then(|| e.satz.clone()),
            buchungen_titel: buchungen_titel(&f, buchungen.len()),
            betrag_vorher: betrag_vorher_text(&f),
            rhythmen: Vec::new(),
            buchungen,
            vertrag: Some(vertrag_eingabe_eingeordnet(&f, g)),
            planposten: None,
            besitz: None,
            umbuchung: None,
            konten: Vec::new(),
            uebersicht: Some(liste::uebersicht(&f, g, &konto_namen(h)?)),
            ki_moeglich: !von_ki
                && !h.ist_nur_lesend()
                && crate::ki::protokoll::anbindung(h)?.bereit(),
        });
    }
    let ergaenzung = crate::ki::vorschlag::ergaenzen(h, heute, aufgabe_id, &f, ziel)?;
    let leer = Ergaenzung::default();
    let e = ergaenzung.as_ref().unwrap_or(&leer);
    Ok(Vorlage {
        aufgabe_id,
        art: ziel.kennung().into(),
        hinweis: hinweis_text(&f, ziel),
        ki: ergaenzung.as_ref().map(|e| e.satz.clone()),
        buchungen_titel: buchungen_titel(&f, buchungen.len()),
        betrag_vorher: None,
        rhythmen: Vec::new(),
        buchungen,
        vertrag: None,
        planposten: (ziel == FundArt::Planposten).then(|| posten_eingabe(&f, e)),
        besitz: (ziel == FundArt::Besitz).then(|| kauf_eingabe(&f, e)),
        umbuchung: None,
        konten: Vec::new(),
        uebersicht: None,
        ki_moeglich: false,
    })
}

/// Formular „Regelmäßige Umbuchung“ gespeichert: legt den Planposten an (zwischen eigenen Konten
/// eine Umbuchung mit zwei Seiten; zu einem eigenen Konto außerhalb eine Ausgabe der Kategorie
/// „Umbuchung“, die nicht als Ausgabe zählt), ordnet die bisherigen Buchungen zu und nimmt den
/// Vorschlag an. Überwiesen wird nichts.
pub fn umbuchung_planen(
    h: &Haushalt,
    e: &UmbuchungEingabe,
    heute: Tag,
) -> Ergebnis<UmbuchungGeplant> {
    h.schreibbar()?;
    let name = e.name.trim();
    if name.is_empty() {
        return Err(Fehler::Ungueltig("Bitte einen Namen eingeben.".into()));
    }
    let betrag = plan::blatt::betrag_lesen(&e.betrag)?;
    if betrag == Cent::NULL {
        return Err(Fehler::Ungueltig(
            "Bitte einen Betrag über 0 eingeben.".into(),
        ));
    }
    let naechster = plan::blatt::tag_lesen(&e.naechster, "Nächster Termin")?;
    if e.an_konto_id == Some(e.von_konto_id) {
        return Err(Fehler::Ungueltig(
            "Eine Umbuchung verbindet zwei verschiedene Konten.".into(),
        ));
    }
    if e.rhythmus == Rhythmus::Einmalig {
        return Err(Fehler::Ungueltig(
            "Eine regelmäßige Umbuchung braucht einen Rhythmus.".into(),
        ));
    }
    // Beginn: Passt der nächste Termin in den Rhythmus der bisherigen Umbuchungen, beginnt der
    // Posten mit der ersten von ihnen – so erfüllen sie ihre Termine und zählen nicht doppelt.
    let erste: Option<Tag> = {
        let mut erste = None;
        let mut stmt = h
            .conn
            .prepare_cached("SELECT datum FROM umsatz WHERE id = ?1")?;
        for id in &e.umsaetze {
            if let Ok(t) = stmt.query_row(params![id], |r| r.get::<_, String>(0))
                && let Some(t) = datum::lesen(&t)
            {
                erste = Some(erste.map_or(t, |x: Tag| x.min(t)));
            }
        }
        erste
    };
    let monate = e.rhythmus.monate().unwrap_or(1);
    let ab = match erste {
        Some(t)
            if t < naechster
                && plan::kalender::Monat::von(naechster)
                    .abstand(plan::kalender::Monat::von(t))
                    .rem_euclid(monate)
                    == 0 =>
        {
            plan::kalender::Monat::von(t).erster()
        }
        _ => plan::kalender::Monat::von(naechster).erster(),
    };
    let umbuchung_kategorie = crate::kategorien::id_von(h, crate::kategorien::UMBUCHUNG).ok();
    let richtung = if e.an_konto_id.is_some() {
        Richtung::Umbuchung
    } else {
        Richtung::Ausgabe
    };
    let neu = plan::NeuerPlanposten {
        gegenkonto_id: e.an_konto_id,
        kategorie_id: umbuchung_kategorie,
        suchtext: e.suchtext.trim().to_string(),
        rhythmus: e.rhythmus,
        ..plan::NeuerPlanposten::monatlich(
            name,
            e.von_konto_id,
            richtung,
            betrag,
            naechster.day(),
            ab,
        )
    };
    let schritt = h.schritt()?;
    let id = plan::posten_anlegen(h, &neu)?;
    if !e.umsaetze.is_empty() {
        plan::abgleich::abgleichen(h, Some(&e.umsaetze))?;
    }
    h.conn.execute(
        "UPDATE aufgabe SET status = 'erledigt', antwort = ?2, erledigt = ?3, erledigt_durch = 'hand'
         WHERE id = ?1 AND art LIKE 'vorschlaege.%' AND (status = 'offen' OR antwort IS NULL)",
        params![
            e.aufgabe_id,
            ANTWORT_UMBUCHUNG,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    crate::prognose::engpaesse_melden(h, heute)?;
    schritt.commit()?;
    Ok(UmbuchungGeplant {
        planposten_id: id,
        satz: format!(
            "Regelmäßige Umbuchung „{name}“ geplant ({} {}); nächste am {}. Überwiesen wird nichts.",
            betrag.anzeigen(),
            e.rhythmus.anzeige(),
            datum::anzeigen(naechster)
        ),
    })
}

/// Der Mensch hat das Formular gespeichert: Die Buchungen des Vorschlags hängen jetzt am Neuen
/// (soweit nicht schon von selbst geschehen), und der Vorschlag ist angenommen.
/// `umsaetze` sind die Buchungen aus der Vorlage. Rückgabe: ein Satz für die Meldung.
pub fn angenommen(
    h: &Haushalt,
    aufgabe_id: i64,
    art: &str,
    angelegt_id: i64,
    umsaetze: &[i64],
    heute: Tag,
) -> Ergebnis<String> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    let satz = match art {
        "vertrag" => {
            let v = vertraege::laden(h, angelegt_id)?;
            for b in vertraege::buchungen(h, Some(umsaetze))? {
                if b.konto_id == v.konto_id && vertraege::zahlungen::vertrag_von(h, b.id)?.is_none()
                {
                    vertraege::zahlungen::zuordnen(h, v.id, b.id, heute)?;
                }
            }
            let n = vertraege::zahlungen::zahlungen(h, v.id)?.len();
            let verlauf = ratenverlauf_uebernehmen(h, &v, umsaetze)?;
            format!(
                "Vertrag „{}“ angelegt{}.{}",
                v.name,
                match n {
                    0 => String::new(),
                    1 => "; 1 Buchung zugeordnet".into(),
                    n => format!("; {n} Buchungen zugeordnet"),
                },
                verlauf.map(|s| format!(" {s}")).unwrap_or_default()
            )
        }
        "planposten" => {
            let p = plan::posten_laden(h, angelegt_id)?;
            plan::abgleich::abgleichen(h, Some(umsaetze))?;
            format!("Planposten „{}“ angelegt.", p.name)
        }
        "besitz" => {
            let k = crate::besitz::kauf_laden(h, angelegt_id)?;
            if k.zahlung == "wartet"
                && let Some(u) = umsaetze.last()
            {
                crate::besitz::zahlung_setzen(h, k.id, &format!("umsatz:{u}"))?;
            }
            format!(
                "„{}“ in Besitz aufgenommen; die Zahlung ist verknüpft.",
                k.name
            )
        }
        _ => return Err(Fehler::Ungueltig("Dieses Formular gibt es nicht.".into())),
    };
    // Auch wenn die Aufgabe beim Neuladen schon von selbst erledigt wurde (die Buchungen gehören
    // jetzt zum Vertrag): Sie gilt als angenommen und kommt nicht wieder.
    h.conn.execute(
        "UPDATE aufgabe SET status = 'erledigt', antwort = ?2, erledigt = ?3, erledigt_durch = 'hand'
         WHERE id = ?1 AND art LIKE 'vorschlaege.%' AND (status = 'offen' OR antwort IS NULL)",
        params![
            aufgabe_id,
            format!("formular:{art}"),
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    schritt.commit()?;
    Ok(satz)
}

/// Schritt 7 · V: Hat sich der Betrag in den Buchungen des Vorschlags einmal geändert (z. B.
/// Mieterhöhung) und gilt im neuen Vertrag der jüngste Betrag von Anfang an, bekommt er den
/// früheren Betrag bis zur Änderung (zweite Kondition ab der ersten Zahlung mit neuem Betrag).
/// So stimmen Zahlungen, Plan und Wächter auch für die Monate davor. Rückgabe: ein Satz.
fn ratenverlauf_uebernehmen(
    h: &Haushalt,
    v: &vertraege::Vertrag,
    umsaetze: &[i64],
) -> Ergebnis<Option<String>> {
    if v.art.mit_tilgung() || v.konditionen.len() != 1 {
        return Ok(None);
    }
    let mut stmt = h.conn.prepare_cached(
        "SELECT u.datum, u.betrag_cent FROM umsatz u
         JOIN vertrag_zahlung z ON z.umsatz_id = u.id AND z.vertrag_id = ?1
         WHERE u.id = ?2",
    )?;
    let mut zahlungen: Vec<(Tag, Cent)> = Vec::new();
    for id in umsaetze {
        if let Ok((tag, cent)) = stmt.query_row(params![v.id, id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        }) && let Some(tag) = datum::lesen(&tag)
        {
            zahlungen.push((tag, Cent::new(cent).betrag()));
        }
    }
    zahlungen.sort();
    let Some((vorher, ab)) = erkennen::aenderung(&zahlungen) else {
        return Ok(None);
    };
    let rate = v.konditionen[0].rate;
    if zahlungen.last().map(|z| z.1) != Some(rate) || ab <= v.erste_faelligkeit {
        return Ok(None);
    }
    vertraege::rate_vorher_setzen(h, v.id, vorher, ab)?;
    Ok(Some(format!(
        "Rate bis {} {}, ab {} {}.",
        datum::anzeigen(ab - time::Duration::days(1)),
        vorher.anzeigen(),
        datum::anzeigen(ab),
        rate.anzeigen()
    )))
}

// ───────────────────────── Liste für den Bereich Verträge ─────────────────────────

#[derive(Clone, Debug, Serialize)]
pub struct VorschlaegeAnsicht {
    /// „Gefunden in Ihren Buchungen“
    pub titel: String,
    /// Ein Satz, was das ist.
    pub hinweis: String,
    /// Offene Vorschläge dieser Art, wie in „Zu erledigen“.
    pub aufgaben: Vec<AufgabeAnzeige>,
    /// Schritt 7 · V: gruppiert und nach Bedeutung sortiert, je Eintrag ein Hauptweg.
    pub gruppen: Vec<liste::VorschlagGruppe>,
    /// Wie sortiert wird (Satz für das „?“).
    pub sortierung: String,
    /// Offensichtlich kein Vertrag – ausgeblendet, mit Grund.
    pub ausgeblendet: Vec<liste::AusgeblendetEintrag>,
    /// „3 ausgeblendet – offensichtlich kein Vertrag“; leer, wenn nichts ausgeblendet ist.
    pub ausgeblendet_titel: String,
    pub ki: liste::KiStand,
}

/// Offene Vorschläge einer Art (`vertrag`, `planposten`, `besitz`) für die Seite des Bereichs.
pub fn ansicht(h: &Haushalt, art: &str, heute: Tag) -> Ergebnis<VorschlaegeAnsicht> {
    if !h.ist_nur_lesend() {
        aktualisieren(h)?;
    }
    let gesucht = format!("vorschlaege.{art}");
    // Auf der Seite Verträge stehen auch die regelmäßigen Umbuchungen („In den Buchungen gefunden“).
    let auch_umbuchung = art == "vertrag";
    let aufgaben = aufgaben::offene(h)?
        .iter()
        .filter(|a| a.art == gesucht || (auch_umbuchung && a.art == ART_UMBUCHUNG))
        .map(|a| crate::erfassen::aufgabe_anzeige(a, heute))
        .collect();
    let (gruppen, ausgeblendet, ki) = liste::eintraege(h, art)?;
    Ok(VorschlaegeAnsicht {
        titel: "In den Buchungen gefunden".into(),
        hinweis: "Wiederkehrende Abbuchungen, hinter denen ein Vertrag stecken kann, und regelmäßige Umbuchungen zwischen eigenen Konten, die noch nicht im Plan stehen. Ein Knopf öffnet das Formular vorausgefüllt; gespeichert wird erst, wenn Sie es bestätigen.".into(),
        aufgaben,
        gruppen,
        sortierung: "Gruppiert nach Art und innerhalb jeder Gruppe nach Bedeutung sortiert: Betrag mal Zahlungen im Jahr, dann wie sicher ein Vertrag dahintersteckt. Was offensichtlich kein Vertrag ist (Einkäufe, Zahlungsdienste mit wechselnden Beträgen, Kreditkarten-Abrechnungen, Bargeld), steht unter „Ausgeblendet“.".into(),
        ausgeblendet_titel: match ausgeblendet.len() {
            0 => String::new(),
            1 => "1 ausgeblendet – wohl kein Vertrag".into(),
            n => format!("{n} ausgeblendet – wohl keine Verträge"),
        },
        ausgeblendet,
        ki,
    })
}
