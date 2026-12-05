//! Prüfliste der Steuermappe, passende Zahlungen zu einem Fall und Vorschläge
//! „Vielleicht steuerlich?“. Hier wird nichts geändert, nur gefunden.

use super::{Fall, arten, belege, entschieden, person_des_kontos, zahlung_von, zeitfenster};
use crate::besitz::name_passt;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::suche::normalisieren;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::Serialize;
use std::collections::BTreeMap;

// ───────────────────────── Prüfpunkte ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pruefpunkt {
    /// Eindeutig je Sachverhalt, z. B. `fall:3:arbeitskosten`.
    pub schluessel: String,
    /// `datum`, `betrag`, `arbeitskosten`, `beleg`, `zahlung`, `bar`, `jahr`, `bescheinigung`.
    pub art: &'static str,
    /// Wenige Wörter für Pillen und den Satz im Eingang, z. B. „Arbeitskosten fehlen“.
    pub kurz: String,
    /// Ganzer Satz für die Prüfliste.
    pub text: String,
    /// `achtung` = Angabe fehlt (zählt als offen), `info` = Hinweis, keine Entscheidung.
    pub ton: &'static str,
    pub fall_id: Option<i64>,
    /// Nur bei „Bescheinigung erwartet“: Vorlage für „Fall anlegen“.
    pub vorlage: Option<super::FallEingabe>,
    /// Nur bei „Bescheinigung erwartet“: Schlüssel für „nicht steuerlich“.
    pub nicht_steuerlich: Option<String>,
}

fn punkt(f: &Fall, art: &'static str, kurz: &str, text: String, ton: &'static str) -> Pruefpunkt {
    Pruefpunkt {
        schluessel: format!("fall:{}:{art}", f.id),
        art,
        kurz: kurz.into(),
        text,
        ton,
        fall_id: Some(f.id),
        vorlage: None,
        nicht_steuerlich: None,
    }
}

/// Was an einem Fall fehlt oder auffällt.
pub fn fall_pruefen(h: &Haushalt, f: &Fall) -> Ergebnis<Vec<Pruefpunkt>> {
    let art = f.art();
    let titel = f.titel();
    let mut liste = Vec::new();
    if f.datum.is_none() {
        liste.push(punkt(
            f,
            "datum",
            "Datum fehlt",
            format!("„{titel}“: Das Datum fehlt."),
            "achtung",
        ));
    }
    if f.betrag.is_none() {
        if art.nur_arbeitskosten {
            liste.push(punkt(
                f,
                "arbeitskosten",
                "Arbeitskosten fehlen",
                format!(
                    "„{titel}“: Arbeitskosten fehlen. Es zählt nur der Arbeitsanteil laut Rechnung – bitte von der Rechnung übernehmen. Geschätzt wird nichts."
                ),
                "achtung",
            ));
        } else {
            liste.push(punkt(
                f,
                "betrag",
                "Betrag fehlt",
                format!("„{titel}“: Der Betrag fehlt."),
                "achtung",
            ));
        }
    }
    let zahlung = zahlung_von(h, f)?;
    let hat_beleg = f.beleg_papier || !belege(h, f.id)?.is_empty();
    let kontoauszug_genuegt = f.art == "spende"
        && zahlung.is_some()
        && f.betrag
            .is_some_and(|b| b <= super::spende_ohne_bescheinigung_bis(h).unwrap_or(Cent::NULL));
    if !hat_beleg && !kontoauszug_genuegt {
        let (kurz, was) = if art.bescheinigung {
            ("Bescheinigung fehlt", "die Bescheinigung")
        } else if art.nur_arbeitskosten {
            ("Rechnung fehlt", "die Rechnung")
        } else {
            ("Beleg fehlt", "der Beleg")
        };
        liste.push(punkt(
            f,
            "beleg",
            kurz,
            format!(
                "„{titel}“: Es fehlt {was}. In den Eingang legen und hier anhängen – oder „Beleg liegt auf Papier vor“ ankreuzen."
            ),
            "achtung",
        ));
    }
    match f.zahlung.as_str() {
        "bar" if art.nur_arbeitskosten => liste.push(punkt(
            f,
            "bar",
            "bar bezahlt",
            format!(
                "„{titel}“ wurde bar bezahlt. Für {} erkennt das Finanzamt in der Regel nur Überweisungen an. Bitte selbst prüfen – das Programm entscheidet das nicht.",
                art.name
            ),
            "info",
        )),
        "offen" if art.nur_arbeitskosten || f.art == "kinderbetreuung" => liste.push(punkt(
            f,
            "zahlung",
            "Zahlung fehlt",
            format!(
                "„{titel}“: Die Überweisung ist noch nicht zugeordnet. Im Fall „Zahlung zuordnen“ wählen."
            ),
            "achtung",
        )),
        "bank" => match &zahlung {
            None => liste.push(punkt(
                f,
                "zahlung",
                "Zahlung fehlt",
                format!(
                    "„{titel}“: Die zugeordnete Buchung gibt es nicht mehr. Bitte die Zahlung neu zuordnen."
                ),
                "achtung",
            )),
            Some(z) if z.datum.year() != f.jahr => liste.push(punkt(
                f,
                "jahr",
                "anderes Jahr",
                format!(
                    "„{titel}“ wurde am {} bezahlt. Steuerlich zählt meist das Jahr der Zahlung – bitte das Jahr prüfen.",
                    datum::anzeigen(z.datum)
                ),
                "info",
            )),
            _ => {}
        },
        _ => {}
    }
    Ok(liste)
}

/// Kennung einer Kategorie und ihrer Hauptkategorie, z. B. `versicherungen.kfz`.
fn ist_versicherung(kennung: &str) -> bool {
    kennung == "versicherungen" || kennung.starts_with("versicherungen.")
}

/// Wörter, die in vielen Versicherernamen stehen und darum nichts beweisen.
const VERSICHERER_WOERTER: &[&str] = &[
    "versicherung",
    "versicherungen",
    "versicherungs",
    "krankenkasse",
    "krankenversicherung",
    "lebensversicherung",
    "beispiel",
    "gruppe",
];

/// Derselbe Versicherer? Ein gemeinsames, aussagekräftiges Wort im Namen genügt.
pub fn versicherer_gleich(a: &str, b: &str) -> bool {
    let woerter = |t: &str| -> Vec<String> {
        normalisieren(t)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 3 && !VERSICHERER_WOERTER.contains(w))
            .map(String::from)
            .collect()
    };
    let wa = woerter(a);
    let wb = woerter(b);
    if wa.is_empty() || wb.is_empty() {
        return normalisieren(a).trim() == normalisieren(b).trim();
    }
    wa.iter().any(|w| wb.contains(w))
}

/// Prüfliste einer Mappe: Prüfpunkte aller Fälle und erwartete, aber fehlende Bescheinigungen
/// (Versicherungsbeiträge im Jahr gebucht, aber kein Fall mit Bescheinigung dieses Versicherers).
pub fn pruefliste(
    h: &Haushalt,
    person_id: i64,
    jahr: i32,
    heute: Tag,
) -> Ergebnis<Vec<Pruefpunkt>> {
    let mut liste = Vec::new();
    for f in super::faelle(h, person_id, jahr)? {
        liste.extend(fall_pruefen(h, &f)?);
    }
    liste.extend(bescheinigungen_erwartet(h, person_id, jahr, heute)?);
    // Was fehlt zuerst, Hinweise danach.
    liste.sort_by_key(|p| p.ton != "achtung");
    Ok(liste)
}

fn bescheinigungen_erwartet(
    h: &Haushalt,
    person_id: i64,
    jahr: i32,
    heute: Tag,
) -> Ergebnis<Vec<Pruefpunkt>> {
    let mut stmt = h.conn.prepare(
        "SELECT u.gegenpartei, k.besitzer, kat.kennung
         FROM umsatz u JOIN konto k ON k.id = u.konto_id
         JOIN kategorie kat ON kat.id = u.kategorie_id
         WHERE u.datum >= ?1 AND u.datum <= ?2 AND u.betrag_cent < 0 AND u.gegenbuchung_id IS NULL
         ORDER BY u.datum, u.id",
    )?;
    let zeilen: Vec<(String, String, Option<String>)> = stmt
        .query_map(
            params![format!("{jahr}-01-01"), format!("{jahr}-12-31")],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?
        .collect::<Result<_, _>>()?;
    // Versicherer → Anzahl Beiträge
    let mut versicherer: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for (gegen, besitzer, kennung) in zeilen {
        if !kennung.as_deref().is_some_and(ist_versicherung) || gegen.trim().is_empty() {
            continue;
        }
        if let Some(p) = person_des_kontos(h, &besitzer)?
            && p != person_id
        {
            continue;
        }
        let eintrag = versicherer
            .entry(normalisieren(gegen.trim()))
            .or_insert((gegen.trim().to_string(), 0));
        eintrag.1 += 1;
    }
    let mut vorhandene: Vec<String> = Vec::new();
    {
        let mut stmt = h.conn.prepare(
            "SELECT aussteller FROM steuer_fall WHERE jahr = ?1 AND art = 'versicherung'",
        )?;
        for a in stmt.query_map(params![jahr], |r| r.get::<_, String>(0))? {
            vorhandene.push(a?);
        }
    }
    let laufend = heute.year() <= jahr;
    let mut liste = Vec::new();
    for (normal, (name, anzahl)) in versicherer {
        let schluessel = format!("bescheinigung:{jahr}:{normal}");
        if entschieden(h, &schluessel)? || vorhandene.iter().any(|a| versicherer_gleich(a, &name)) {
            continue;
        }
        let beitraege = if anzahl == 1 {
            "1 Beitrag".to_string()
        } else {
            format!("{anzahl} Beiträge")
        };
        let text = if laufend {
            format!(
                "{name}: {beitraege} {jahr} gebucht. Die Beitragsbescheinigung kommt meist Anfang {} – dann als Fall erfassen.",
                jahr + 1
            )
        } else {
            format!(
                "{name}: {beitraege} {jahr} gebucht, aber keine Beitragsbescheinigung in der Mappe."
            )
        };
        liste.push(Pruefpunkt {
            schluessel: schluessel.clone(),
            art: "bescheinigung",
            kurz: "Bescheinigung erwartet".into(),
            text,
            ton: if laufend { "info" } else { "achtung" },
            fall_id: None,
            vorlage: Some(super::FallEingabe {
                person_id,
                jahr: jahr.to_string(),
                art: "versicherung".into(),
                aussteller: name.clone(),
                beschreibung: format!("Beitragsbescheinigung {jahr}"),
                zahlung: "ohne".into(),
                ..Default::default()
            }),
            nicht_steuerlich: Some(schluessel),
        });
    }
    Ok(liste)
}

// ───────────────────────── Buchungen (frei für die Mappe) ─────────────────────────

/// Eine Buchung oder ein Teil davon, der steuerlich noch nirgends zählt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frei {
    pub umsatz_id: i64,
    pub teil_id: Option<i64>,
    pub datum: Tag,
    /// Mit Vorzeichen.
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    pub konto: String,
    pub besitzer: String,
    pub kennung: Option<String>,
    pub kategorie: Option<String>,
    /// Person am Teil (Aufteilung), falls gesetzt.
    pub teil_person: Option<i64>,
}

impl Frei {
    /// `umsatz:<id>` oder `teil:<umsatz>:<teil>` – Wahl für `zahlung_setzen` und `nicht_steuerlich`.
    pub fn wert(&self) -> String {
        match self.teil_id {
            None => format!("umsatz:{}", self.umsatz_id),
            Some(t) => format!("teil:{}:{t}", self.umsatz_id),
        }
    }

    /// „24.11.2026 · Elektro Beispiel GmbH · −480,00 € · Gemeinschaftskonto“
    pub fn text(&self) -> String {
        let mut teile = vec![datum::anzeigen(self.datum)];
        if !self.gegenpartei.trim().is_empty() {
            teile.push(self.gegenpartei.clone());
        }
        teile.push(self.betrag.anzeigen());
        if self.teil_id.is_some() {
            teile.push("Teil der Buchung".into());
        }
        teile.push(self.konto.clone());
        teile.join(" · ")
    }
}

/// Alle Buchungen und Teile zwischen zwei Tagen, die steuerlich noch nirgends zählen.
/// Umbuchungen zählen nie. Ein aufgeteilter Umsatz erscheint nur über seine freien Teile.
pub fn freie_buchungen(h: &Haushalt, von: Tag, bis: Tag) -> Ergebnis<Vec<Frei>> {
    let mut stmt = h.conn.prepare(
        "SELECT u.id, NULL, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck, k.name, k.besitzer,
                kat.kennung, kat.name, NULL
         FROM umsatz u JOIN konto k ON k.id = u.konto_id
         LEFT JOIN kategorie kat ON kat.id = u.kategorie_id
         WHERE u.datum >= ?1 AND u.datum <= ?2 AND u.gegenbuchung_id IS NULL
           AND NOT EXISTS (SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)
           AND NOT EXISTS (SELECT 1 FROM steuer_zuordnung z WHERE z.umsatz_id = u.id)
         UNION ALL
         SELECT u.id, t.id, u.datum, t.betrag_cent, u.gegenpartei, u.verwendungszweck, k.name, k.besitzer,
                kat.kennung, kat.name, t.person_id
         FROM umsatz_teil t JOIN umsatz u ON u.id = t.umsatz_id JOIN konto k ON k.id = u.konto_id
         LEFT JOIN kategorie kat ON kat.id = t.kategorie_id
         WHERE u.datum >= ?1 AND u.datum <= ?2 AND u.gegenbuchung_id IS NULL
           AND NOT EXISTS (SELECT 1 FROM steuer_zuordnung z
                           WHERE z.umsatz_id = u.id AND (z.teil_id IS NULL OR z.teil_id = t.id))
         ORDER BY 3 DESC, 1 DESC, 2",
    )?;
    let zeilen = stmt.query_map(params![datum::iso(von), datum::iso(bis)], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<i64>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, Option<String>>(9)?,
            r.get::<_, Option<i64>>(10)?,
        ))
    })?;
    let mut liste = Vec::new();
    for z in zeilen {
        let (u, t, tag, cent, gegen, zweck, konto, besitzer, kennung, kategorie, person) = z?;
        let Some(tag) = datum::lesen(&tag) else {
            continue;
        };
        liste.push(Frei {
            umsatz_id: u,
            teil_id: t,
            datum: tag,
            betrag: Cent::new(cent),
            gegenpartei: gegen,
            zweck,
            konto,
            besitzer,
            kennung,
            kategorie,
            teil_person: person,
        });
    }
    Ok(liste)
}

fn jahr_grenzen(jahr: i32) -> (Tag, Tag) {
    (
        datum::lesen(&format!("{jahr}-01-01")).expect("gültiges Jahr"),
        datum::lesen(&format!("{jahr}-12-31")).expect("gültiges Jahr"),
    )
}

// ───────────────────────── Zahlung zu einem Fall ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kandidat {
    pub umsatz_id: i64,
    pub teil_id: Option<i64>,
    pub wert: String,
    /// „24.11.2026 · Elektro Beispiel GmbH · −480,00 € · Gemeinschaftskonto“
    pub text: String,
    /// Betrag = Rechnungsbetrag (oder zählender Betrag, wenn keine Rechnung bekannt).
    pub betrag_passt: bool,
    /// Aussteller in Gegenpartei oder Verwendungszweck wiederzuerkennen.
    pub name_passt: bool,
    /// Datum höchstens `steuermappe.zahlung_tage` vom Datum des Falls entfernt.
    pub im_zeitfenster: bool,
}

/// Buchungen, die als Zahlung dieses Falls in Frage kommen: gleicher Betrag oder erkennbarer
/// Aussteller im Zeitfenster, steuerlich noch frei, nicht als „gehört nicht dazu“ abgelehnt.
/// Beste zuerst. `nur`: nur unter diesen Umsätzen suchen (nach dem Buchen).
pub fn zahlung_kandidaten(h: &Haushalt, f: &Fall, nur: Option<&[i64]>) -> Ergebnis<Vec<Kandidat>> {
    let ziel = f.rechnung.or(f.betrag).filter(|b| b.als_cent() > 0);
    let fenster = zeitfenster(h, f)?;
    let (jahr_von, jahr_bis) = jahr_grenzen(f.jahr);
    let (von, bis) = match fenster {
        Some((a, b)) => (a.min(jahr_von), b.max(jahr_bis)),
        None => (jahr_von, jahr_bis),
    };
    let eingang = arten::ist_eingang(&f.art);
    let mut liste = Vec::new();
    for b in freie_buchungen(h, von, bis)? {
        if nur.is_some_and(|n| !n.contains(&b.umsatz_id)) || b.betrag.ist_negativ() == eingang {
            continue;
        }
        if entschieden(h, &format!("zahlung:{}:{}", f.id, b.umsatz_id))? {
            continue;
        }
        let im_zeitfenster = fenster.is_some_and(|(a, z)| b.datum >= a && b.datum <= z);
        let im_jahr = b.datum.year() == f.jahr;
        let betrag_passt = ziel.is_some_and(|z| z == b.betrag.betrag());
        let name_passt =
            !f.aussteller.trim().is_empty() && name_passt(&f.aussteller, &b.gegenpartei, &b.zweck);
        let zeit_ok = im_zeitfenster || (fenster.is_none() && im_jahr);
        if !((betrag_passt && (im_jahr || im_zeitfenster)) || (name_passt && zeit_ok)) {
            continue;
        }
        liste.push((
            b.datum,
            Kandidat {
                umsatz_id: b.umsatz_id,
                teil_id: b.teil_id,
                wert: b.wert(),
                text: b.text(),
                betrag_passt,
                name_passt,
                im_zeitfenster,
            },
        ));
    }
    let abstand = |t: Tag| f.datum.map_or(0, |d| (t - d).whole_days().abs());
    liste.sort_by_key(|(t, k)| {
        (
            !(k.betrag_passt && k.name_passt),
            !k.betrag_passt,
            !k.name_passt,
            abstand(*t),
            k.umsatz_id,
        )
    });
    Ok(liste.into_iter().map(|(_, k)| k).collect())
}

/// Auswahl für „Zahlung zuordnen“: alle freien Buchungen des Jahres in passender Richtung,
/// passende zuerst.
pub fn zahlung_auswahl(h: &Haushalt, f: &Fall) -> Ergebnis<Vec<(String, String)>> {
    let mut liste: Vec<(String, String)> = zahlung_kandidaten(h, f, None)?
        .into_iter()
        .map(|k| (k.wert, format!("{} (passt)", k.text)))
        .collect();
    let (von, bis) = jahr_grenzen(f.jahr);
    let eingang = arten::ist_eingang(&f.art);
    for b in freie_buchungen(h, von, bis)? {
        if b.betrag.ist_negativ() == eingang || liste.iter().any(|(w, _)| *w == b.wert()) {
            continue;
        }
        liste.push((b.wert(), b.text()));
    }
    Ok(liste)
}

// ───────────────────────── Vielleicht steuerlich? ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vorschlag {
    pub buchung: Frei,
    pub art: &'static arten::Art,
    /// Schlüssel für „nicht steuerlich“ (`umsatz:<id>` oder `teil:<umsatz>:<teil>`).
    pub schluessel: String,
}

/// Buchungen des Jahres mit einer Kategorie, die zu einer Art passt (Spenden, Handwerker,
/// Kita …), die noch nirgends steuerlich zählen und nicht als „nicht steuerlich“ vermerkt sind.
/// Gehört die Buchung erkennbar einer anderen Person (Konto, Teil), erscheint sie dort.
pub fn vorschlaege(h: &Haushalt, person_id: i64, jahr: i32) -> Ergebnis<Vec<Vorschlag>> {
    let (von, bis) = jahr_grenzen(jahr);
    let mut liste = Vec::new();
    for b in freie_buchungen(h, von, bis)? {
        let Some(art) = b.kennung.as_deref().and_then(arten::zur_kategorie) else {
            continue;
        };
        if b.betrag.ist_negativ() == arten::ist_eingang(art.kennung) || b.betrag == Cent::NULL {
            continue;
        }
        let gehoert = match b.teil_person {
            Some(p) => Some(p),
            None => person_des_kontos(h, &b.besitzer)?,
        };
        if gehoert.is_some_and(|p| p != person_id) {
            continue;
        }
        let schluessel = b.wert();
        if entschieden(h, &schluessel)? {
            continue;
        }
        liste.push(Vorschlag {
            buchung: b,
            art,
            schluessel,
        });
    }
    liste.sort_by_key(|v| (v.buchung.datum, v.buchung.umsatz_id));
    Ok(liste)
}
