//! Forderungen (Ausgangsrechnungen) und Verbindlichkeiten (unbezahlte Eingangsrechnungen).
//!
//! Eine Rechnung ändert die EÜR nicht. Erst ihre Zahlung wird eine Journalzeile – als Einnahme
//! oder Ausgabe im Jahr der Zahlung (Abnahmefall 5). Zahlungen sind die Journalzeilen, die auf die
//! Rechnung zeigen; der offene Rest ist Rechnungsbetrag minus diese Zahlungen. Weil jede Buchung
//! steuerlich nur einmal zählen kann (`steuern::zuordnen`), zählt ein Eingang nie zweimal – auch
//! nicht, wenn derselbe Auszug noch einmal eingelesen wird.

use super::journal::{self, Art, NeuerPosten, Posten, betrag_lesen};
use super::{Betrieb, UstStatus, schluessel, tag_lesen, tag_optional, ungueltig};
use crate::aufgaben::{self, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::suche::normalisieren;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::Duration;

/// Ohne Angabe gilt dieses Zahlungsziel ab Rechnungsdatum.
pub const ZAHLUNGSZIEL_TAGE: i64 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Richtung {
    Forderung,
    Verbindlichkeit,
}

impl Richtung {
    pub fn als_text(self) -> &'static str {
        match self {
            Richtung::Forderung => "forderung",
            Richtung::Verbindlichkeit => "verbindlichkeit",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Offen,
    Erledigt,
    /// Mit dem Geld wird nicht mehr gerechnet.
    Aufgegeben,
}

impl Status {
    pub fn als_text(self) -> &'static str {
        match self {
            Status::Offen => "offen",
            Status::Erledigt => "erledigt",
            Status::Aufgegeben => "aufgegeben",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rechnung {
    pub id: i64,
    pub betrieb_id: i64,
    pub richtung: Richtung,
    pub partner: String,
    pub nummer: String,
    pub beschreibung: String,
    pub rechnungsdatum: Tag,
    pub leistungsdatum: Option<Tag>,
    pub faellig: Tag,
    pub erwartet: Option<Tag>,
    /// Brutto.
    pub betrag: Cent,
    pub ust_satz: u8,
    pub zeile: String,
    pub status: Status,
    pub dokument_id: Option<i64>,
    pub notiz: String,
    pub herkunft: String,
    /// Die Journalzeilen, mit denen gezahlt wurde.
    pub zahlungen: Vec<Posten>,
}

impl Rechnung {
    pub fn gezahlt(&self) -> Cent {
        self.zahlungen.iter().map(|p| p.betrag).sum()
    }

    /// **Offener Rest**: Rechnungsbetrag minus Zahlungen, nie unter 0. Die eine Rechenstelle dafür.
    pub fn offen(&self) -> Cent {
        (self.betrag - self.gezahlt()).max(Cent::NULL)
    }

    /// Tag, an dem die Vorschau die Zahlung erwartet: der abweichend eingetragene Tag, sonst die
    /// Fälligkeit; Überfälliges ab heute.
    pub fn erwartet_am(&self, heute: Tag) -> Tag {
        self.erwartet.unwrap_or(self.faellig).max(heute)
    }

    pub fn titel(&self) -> String {
        if self.nummer.is_empty() {
            self.partner.clone()
        } else {
            format!("{} · Rechnung {}", self.partner, self.nummer)
        }
    }

    pub fn offen_kennzahl(&self) -> Kennzahl {
        let mut rechenweg = vec![RechenZeile {
            text: format!("Rechnung vom {}", datum::anzeigen(self.rechnungsdatum)),
            betrag: self.betrag.into(),
        }];
        for z in &self.zahlungen {
            rechenweg.push(RechenZeile {
                text: format!("Zahlung am {}", datum::anzeigen(z.zahlungsdatum)),
                betrag: (-z.betrag).into(),
            });
        }
        Kennzahl {
            schluessel: schluessel::forderung_offen(self.id),
            titel: "Noch offen".into(),
            betrag: self.offen().into(),
            rechenweg,
            untertitel: None,
        }
    }
}

/// Eingabe aus der Oberfläche.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RechnungEingabe {
    #[serde(default)]
    pub id: Option<i64>,
    pub betrieb_id: i64,
    /// „forderung“ oder „verbindlichkeit“.
    pub richtung: String,
    pub partner: String,
    #[serde(default)]
    pub nummer: String,
    #[serde(default)]
    pub beschreibung: String,
    pub rechnungsdatum: String,
    #[serde(default)]
    pub leistungsdatum: String,
    /// Leer = 14 Tage nach dem Rechnungsdatum.
    #[serde(default)]
    pub faellig: String,
    pub betrag: String,
    #[serde(default)]
    pub ust_satz: u8,
    #[serde(default)]
    pub zeile: String,
    #[serde(default)]
    pub dokument_id: Option<i64>,
    #[serde(default)]
    pub notiz: String,
}

pub fn alle(h: &Haushalt, betrieb_id: i64) -> Ergebnis<Vec<Rechnung>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, betrieb_id, richtung, partner, nummer, beschreibung, rechnungsdatum, leistungsdatum, faellig,
                erwartet, betrag_cent, ust_satz, zeile, status, dokument_id, notiz, herkunft
         FROM betrieb_rechnung WHERE betrieb_id = ?1 ORDER BY faellig, id",
    )?;
    let mut liste: Vec<Rechnung> = stmt
        .query_map(params![betrieb_id], |r| {
            let tag = |spalte: usize| -> rusqlite::Result<Option<Tag>> {
                Ok(r.get::<_, Option<String>>(spalte)?
                    .as_deref()
                    .and_then(datum::lesen))
            };
            Ok(Rechnung {
                id: r.get(0)?,
                betrieb_id: r.get(1)?,
                richtung: if r.get::<_, String>(2)? == "verbindlichkeit" {
                    Richtung::Verbindlichkeit
                } else {
                    Richtung::Forderung
                },
                partner: r.get(3)?,
                nummer: r.get(4)?,
                beschreibung: r.get(5)?,
                rechnungsdatum: tag(6)?.unwrap_or(Tag::MIN),
                leistungsdatum: tag(7)?,
                faellig: tag(8)?.unwrap_or(Tag::MIN),
                erwartet: tag(9)?,
                betrag: Cent::new(r.get(10)?),
                ust_satz: r.get(11)?,
                zeile: r.get(12)?,
                status: match r.get::<_, String>(13)?.as_str() {
                    "erledigt" => Status::Erledigt,
                    "aufgegeben" => Status::Aufgegeben,
                    _ => Status::Offen,
                },
                dokument_id: r.get(14)?,
                notiz: r.get(15)?,
                herkunft: r.get(16)?,
                zahlungen: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    for r in &mut liste {
        r.zahlungen = journal::posten_zur_rechnung(h, r.id)?;
    }
    Ok(liste)
}

pub fn laden(h: &Haushalt, id: i64) -> Ergebnis<Rechnung> {
    let betrieb: Option<i64> = h
        .conn
        .query_row(
            "SELECT betrieb_id FROM betrieb_rechnung WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    betrieb
        .map(|b| alle(h, b))
        .transpose()?
        .and_then(|l| l.into_iter().find(|r| r.id == id))
        .ok_or_else(|| Fehler::Ungueltig("Diese Rechnung gibt es nicht mehr.".into()))
}

/// Setzt den Status aller nicht aufgegebenen Rechnungen nach ihren Zahlungen: bezahlt = erledigt.
pub(crate) fn status_nachziehen(h: &Haushalt) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE betrieb_rechnung SET status = CASE WHEN
            (SELECT COALESCE(SUM(p.betrag_cent), 0) FROM betrieb_posten p WHERE p.rechnung_id = betrieb_rechnung.id)
            >= betrag_cent THEN 'erledigt' ELSE 'offen' END
         WHERE status <> 'aufgegeben'",
        [],
    )?;
    Ok(())
}

/// Umsatzsteuersatz, der für eine Rechnung gilt: beim Kleinunternehmer immer 0.
fn satz_fuer(b: &Betrieb, tag: Tag, gewuenscht: u8) -> Ergebnis<u8> {
    if ![0, 7, 19].contains(&gewuenscht) {
        return ungueltig("Als Umsatzsteuer gibt es 19 %, 7 % oder keine.");
    }
    Ok(if b.ust_am(tag) == UstStatus::Regel {
        gewuenscht
    } else {
        0
    })
}

/// Legt eine Rechnung an oder ändert sie. Antwort: ihre Kennung.
pub fn speichern(h: &Haushalt, e: &RechnungEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let b = super::laden(h, e.betrieb_id)?;
    let richtung = match e.richtung.as_str() {
        "forderung" => Richtung::Forderung,
        "verbindlichkeit" => Richtung::Verbindlichkeit,
        _ => {
            return ungueltig(
                "Bitte wählen: Rechnung an einen Kunden oder Rechnung an den Betrieb.",
            );
        }
    };
    let partner = e.partner.trim();
    if partner.is_empty() {
        return ungueltig(match richtung {
            Richtung::Forderung => "Bitte angeben, wer zahlen soll.",
            Richtung::Verbindlichkeit => "Bitte angeben, an wen gezahlt wird.",
        });
    }
    let rechnungsdatum = tag_lesen(&e.rechnungsdatum, "das Rechnungsdatum")?;
    let leistungsdatum = tag_optional(&e.leistungsdatum, "das Leistungsdatum")?;
    let faellig = tag_optional(&e.faellig, "die Fälligkeit")?
        .unwrap_or(rechnungsdatum + Duration::days(ZAHLUNGSZIEL_TAGE));
    if faellig < rechnungsdatum {
        return ungueltig("Die Fälligkeit kann nicht vor dem Rechnungsdatum liegen.");
    }
    let betrag = betrag_lesen(&e.betrag, "den Rechnungsbetrag")?;
    let satz = satz_fuer(&b, leistungsdatum.unwrap_or(rechnungsdatum), e.ust_satz)?;
    let zeile = match richtung {
        Richtung::Forderung => e.zeile.trim().to_string(),
        Richtung::Verbindlichkeit => match journal::zeile(e.zeile.trim()) {
            Some(z) if !z.einnahme && !z.gerechnet => z.kennung.to_string(),
            _ => return ungueltig("Bitte wählen, in welche Zeile der EÜR die Ausgabe gehört."),
        },
    };
    let id = match e.id {
        Some(id) => {
            let alt = laden(h, id)?;
            if alt.richtung != richtung {
                return ungueltig(
                    "Aus einer Forderung wird keine Verbindlichkeit. Bitte neu anlegen.",
                );
            }
            h.conn.execute(
                "UPDATE betrieb_rechnung SET partner = ?2, nummer = ?3, beschreibung = ?4, rechnungsdatum = ?5,
                        leistungsdatum = ?6, faellig = ?7, betrag_cent = ?8, ust_satz = ?9, zeile = ?10,
                        dokument_id = COALESCE(?11, dokument_id), notiz = ?12 WHERE id = ?1",
                params![
                    id,
                    partner,
                    e.nummer.trim(),
                    e.beschreibung.trim(),
                    datum::iso(rechnungsdatum),
                    leistungsdatum.map(datum::iso),
                    datum::iso(faellig),
                    betrag.als_cent(),
                    satz,
                    zeile,
                    e.dokument_id,
                    e.notiz.trim()
                ],
            )?;
            status_nachziehen(h)?;
            id
        }
        None => {
            h.conn.execute(
                "INSERT INTO betrieb_rechnung(betrieb_id, richtung, partner, nummer, beschreibung, rechnungsdatum,
                        leistungsdatum, faellig, betrag_cent, ust_satz, zeile, dokument_id, notiz)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    b.id,
                    richtung.als_text(),
                    partner,
                    e.nummer.trim(),
                    e.beschreibung.trim(),
                    datum::iso(rechnungsdatum),
                    leistungsdatum.map(datum::iso),
                    datum::iso(faellig),
                    betrag.als_cent(),
                    satz,
                    zeile,
                    e.dokument_id,
                    e.notiz.trim()
                ],
            )?;
            let id = h.conn.last_insert_rowid();
            h.protokollieren(
                Quelle::Hand,
                "betrieb",
                &format!(
                    "{}: {} über {} angelegt",
                    b.name,
                    match richtung {
                        Richtung::Forderung => "Forderung",
                        Richtung::Verbindlichkeit => "Verbindlichkeit",
                    },
                    betrag.anzeigen()
                ),
            )?;
            id
        }
    };
    Ok(id)
}

/// Löscht eine Rechnung, zu der noch keine Zahlung gehört.
pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let r = laden(h, id)?;
    if !r.zahlungen.is_empty() {
        return ungueltig(
            "Zu dieser Rechnung gibt es schon eine Zahlung. Bitte erst die Zahlung lösen – oder die Rechnung behalten.",
        );
    }
    h.conn
        .execute("DELETE FROM betrieb_rechnung WHERE id = ?1", params![id])?;
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!("Rechnung „{}“ gelöscht", r.titel()),
    )
}

/// „Damit rechne ich nicht mehr“ – oder wieder offen.
pub fn aufgeben(h: &Haushalt, id: i64, aufgegeben: bool) -> Ergebnis<()> {
    h.schreibbar()?;
    laden(h, id)?;
    h.conn.execute(
        "UPDATE betrieb_rechnung SET status = ?2 WHERE id = ?1",
        params![id, if aufgegeben { "aufgegeben" } else { "offen" }],
    )?;
    status_nachziehen(h)
}

/// Trägt ein, wann die Zahlung abweichend von der Fälligkeit erwartet wird („Kunde zahlt später“).
/// `None` = wieder zur Fälligkeit. Ändert die Vorschau und die vorgeschlagene Entnahme (Abnahmefall 15).
pub fn erwartet_setzen(h: &Haushalt, id: i64, tag: Option<Tag>) -> Ergebnis<()> {
    h.schreibbar()?;
    let r = laden(h, id)?;
    if tag.is_some_and(|t| t < r.rechnungsdatum) {
        return ungueltig("Die Zahlung kann nicht vor der Rechnung erwartet werden.");
    }
    h.conn.execute(
        "UPDATE betrieb_rechnung SET erwartet = ?2 WHERE id = ?1",
        params![id, tag.map(datum::iso)],
    )?;
    Ok(())
}

fn zahlung_posten(r: &Rechnung) -> NeuerPosten {
    NeuerPosten {
        text: if r.nummer.is_empty() {
            r.beschreibung.clone()
        } else if r.beschreibung.is_empty() {
            format!("Rechnung {}", r.nummer)
        } else {
            format!("Rechnung {} · {}", r.nummer, r.beschreibung)
        },
        partner: r.partner.clone(),
        rechnungsdatum: Some(r.rechnungsdatum),
        leistungsdatum: r.leistungsdatum,
        ust_satz: r.ust_satz,
        rechnung_id: Some(r.id),
        dokument_id: r.dokument_id,
        ..NeuerPosten::einfach(
            r.betrieb_id,
            match r.richtung {
                Richtung::Forderung => Art::Einnahme,
                Richtung::Verbindlichkeit => Art::Ausgabe,
            },
            &r.zeile,
        )
    }
}

/// Ordnet eine Buchung der Rechnung als Zahlung zu: Sie wird Einnahme (Forderung) oder Ausgabe
/// (Verbindlichkeit) im Jahr der Zahlung und senkt den offenen Rest. Dieselbe Buchung noch einmal
/// zuzuordnen ändert nichts. Antwort: die Journalzeile.
pub fn zahlung_zuordnen(
    h: &Haushalt,
    rechnung_id: i64,
    umsatz_id: i64,
    herkunft: &'static str,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    let r = laden(h, rechnung_id)?;
    if let Some(p) = r.zahlungen.iter().find(|p| p.umsatz_id == Some(umsatz_id)) {
        return Ok(p.id);
    }
    let b = super::laden(h, r.betrieb_id)?;
    let schritt = h.schritt()?;
    let id = journal::einfuegen(
        h,
        &b,
        &NeuerPosten {
            umsatz: Some((umsatz_id, None)),
            herkunft,
            ..zahlung_posten(&r)
        },
    )?;
    status_nachziehen(h)?;
    schritt.commit()?;
    Ok(id)
}

/// Zahlung ohne Bankbewegung (bar, Kasse).
pub fn zahlung_bar(h: &Haushalt, rechnung_id: i64, tag: Tag, betrag: Cent) -> Ergebnis<i64> {
    h.schreibbar()?;
    let r = laden(h, rechnung_id)?;
    if betrag <= Cent::NULL {
        return ungueltig("Bitte einen Betrag größer als 0 eingeben.");
    }
    let b = super::laden(h, r.betrieb_id)?;
    let schritt = h.schritt()?;
    let id = journal::einfuegen(
        h,
        &b,
        &NeuerPosten {
            zahlungsdatum: Some(tag),
            betrag: Some(betrag),
            ..zahlung_posten(&r)
        },
    )?;
    status_nachziehen(h)?;
    schritt.commit()?;
    Ok(id)
}

fn nur_zeichen(text: &str) -> String {
    normalisieren(text)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Sucht zu neuen Buchungen die passende offene Rechnung (Abnahmefall 5).
///
/// Eine Buchung passt, wenn sie zwischen Rechnungsdatum und Fälligkeit (bzw. erwartetem Tag) plus
/// `betrieb.zahlung_tage` liegt, die Richtung stimmt und sie zu erkennen ist:
/// - die Rechnungsnummer steht im Verwendungszweck, oder
/// - der Name des Kunden bzw. Lieferanten steht in Gegenpartei oder Zweck **und** die Buchung liegt
///   auf einem Konto des Betriebs (hat der Betrieb kein Konto: nur bei genau dem offenen Betrag).
///
/// Mehr als der offene Rest wird nur mit Rechnungsnummer zugeordnet. Bei mehreren passenden
/// Rechnungen gewinnt: Rechnungsnummer, dann genauer Betrag, dann die früheste Fälligkeit.
/// Umbuchungen, aufgeteilte und schon steuerlich zählende Buchungen bleiben unberührt.
pub fn abgleichen(h: &Haushalt, neue: &[i64]) -> Ergebnis<()> {
    let tage = Duration::days(super::zahl_einstellung(h, "betrieb.zahlung_tage")?);
    let betriebe: Vec<Betrieb> = super::alle(h)?.into_iter().filter(|b| b.aktiv).collect();
    for umsatz_id in neue {
        let Ok(u) = journal::buchung_info(h, *umsatz_id, None) else {
            continue;
        };
        let belegt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM steuer_zuordnung WHERE umsatz_id = ?1)
                 OR EXISTS(SELECT 1 FROM umsatz_teil WHERE umsatz_id = ?1)",
            params![umsatz_id],
            |r| r.get(0),
        )?;
        if belegt || u.umbuchung || u.betrag == Cent::NULL {
            continue;
        }
        let richtung = if u.betrag.ist_negativ() {
            Richtung::Verbindlichkeit
        } else {
            Richtung::Forderung
        };
        let betrag = u.betrag.betrag();
        let text = nur_zeichen(&format!("{} {}", u.gegenpartei, u.zweck));
        // (Nummer passt, Betrag genau, Fälligkeit, Rechnung)
        let mut beste: Option<(bool, bool, Tag, i64)> = None;
        for b in &betriebe {
            for r in alle(h, b.id)? {
                if r.status != Status::Offen
                    || r.richtung != richtung
                    || u.datum < r.rechnungsdatum
                    || u.datum > r.faellig.max(r.erwartet.unwrap_or(r.faellig)) + tage
                {
                    continue;
                }
                let nummer = nur_zeichen(&r.nummer);
                let nummer_passt = nummer.len() >= 3 && text.contains(&nummer);
                let name_passt = crate::besitz::name_passt(&r.partner, &u.gegenpartei, &u.zweck);
                let genau = betrag == r.offen();
                let erkannt = nummer_passt
                    || (name_passt
                        && betrag <= r.offen()
                        && (b.konten.contains(&u.konto_id) || (b.konten.is_empty() && genau)));
                if !erkannt {
                    continue;
                }
                let wertung = (nummer_passt, genau, r.faellig, r.id);
                let besser = match &beste {
                    None => true,
                    Some(alt) => {
                        (wertung.0, wertung.1) > (alt.0, alt.1)
                            || ((wertung.0, wertung.1) == (alt.0, alt.1) && wertung.2 < alt.2)
                    }
                };
                if besser {
                    beste = Some(wertung);
                }
            }
        }
        if let Some((_, _, _, rechnung_id)) = beste {
            zahlung_zuordnen(h, rechnung_id, *umsatz_id, "automatik")?;
        }
    }
    Ok(())
}

/// Was sich aus dem Text einer Ausgangsrechnung lesen lässt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gelesen {
    pub betrag: Option<Cent>,
    pub datum: Option<Tag>,
    pub faellig: Option<Tag>,
    pub nummer: String,
    pub kunde: String,
    pub ust_satz: u8,
}

fn erstes_datum(zeile: &str) -> Option<Tag> {
    zeile
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|w| datum::lesen(w.trim_matches('.')))
        .next()
}

/// Liest Betrag, Datum, Fälligkeit, Rechnungsnummer und Kunde aus dem Text einer Rechnung.
pub fn lesen(text: &str) -> Gelesen {
    let allgemein = crate::besitz::lesen::lesen(text);
    let mut g = Gelesen {
        betrag: allgemein.summe,
        datum: allgemein.datum,
        ..Gelesen::default()
    };
    let zeilen: Vec<&str> = text.lines().map(str::trim).collect();
    for (nr, zeile) in zeilen.iter().enumerate() {
        let klein = normalisieren(zeile);
        if g.nummer.is_empty()
            && (klein.contains("rechnungsnummer")
                || klein.contains("rechnung nr")
                || klein.contains("rechnungs-nr")
                || klein.contains("rechnungsnr"))
        {
            g.nummer = zeile
                .split(|c: char| c.is_whitespace() || c == ':')
                .rev()
                .find(|w| w.chars().any(|c| c.is_ascii_digit()))
                .unwrap_or("")
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_string();
        }
        if g.faellig.is_none()
            && (klein.contains("zahlbar bis")
                || klein.contains("faellig am")
                || klein.contains("faellig bis"))
        {
            g.faellig = erstes_datum(zeile);
        }
        if g.faellig.is_none()
            && (klein.contains("zahlungsziel") || klein.contains("innerhalb von"))
            && klein.contains("tag")
            && let Some(tage) = klein
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|w| w.parse::<i64>().ok())
                .find(|t| (1..=120).contains(t))
        {
            g.faellig = g.datum.map(|d| d + Duration::days(tage));
        }
        if g.kunde.is_empty() {
            for anfang in ["rechnung an:", "kunde:", "an:"] {
                if klein.starts_with(anfang) {
                    let rest = zeile[anfang.len().min(zeile.len())..].trim();
                    g.kunde = if rest.is_empty() {
                        zeilen
                            .get(nr + 1)
                            .map(|z| z.to_string())
                            .unwrap_or_default()
                    } else {
                        rest.to_string()
                    };
                    break;
                }
            }
        }
    }
    let klein = normalisieren(text);
    let steuer = klein.contains("umsatzsteuer")
        || klein.contains("mwst")
        || klein.contains("mehrwertsteuer");
    if steuer && (klein.contains("19 %") || klein.contains("19%")) {
        g.ust_satz = 19;
    } else if steuer && (klein.contains("7 %") || klein.contains("7%")) {
        g.ust_satz = 7;
    }
    g
}

/// Der Betrieb, dessen Name im Kopf des Texts (erste zehn Zeilen) oder dessen Steuernummer
/// irgendwo im Text steht.
fn eigener_betrieb<'a>(betriebe: &'a [Betrieb], text: &str) -> Option<&'a Betrieb> {
    let kopf: String = text
        .lines()
        .filter(|z| !z.trim().is_empty())
        .take(10)
        .collect::<Vec<_>>()
        .join(" ");
    let kopf = nur_zeichen(&kopf);
    let ziffern: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    betriebe.iter().find(|b| {
        let nummer: String = b
            .steuernummer
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let name = nur_zeichen(&b.name);
        (nummer.len() >= 8 && ziffern.contains(&nummer))
            || (name.len() >= 4 && kopf.contains(&name))
    })
}

/// Macht aus einer abgelegten Rechnung eine Forderung, wenn sie von einem eigenen Betrieb stammt.
/// Dasselbe Dokument erzeugt höchstens eine Forderung. Lässt sich der Betrag oder das Datum nicht
/// lesen, wird nichts geschätzt: Es entsteht eine Aufgabe.
pub fn aus_dokument(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<String>> {
    let betriebe: Vec<Betrieb> = super::alle(h)?.into_iter().filter(|b| b.aktiv).collect();
    if betriebe.is_empty() {
        return Ok(None);
    }
    let vorhanden: Option<i64> = h
        .conn
        .query_row(
            "SELECT id FROM betrieb_rechnung WHERE dokument_id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = vorhanden {
        let r = laden(h, id)?;
        return Ok(Some(format!(
            "Forderung an {} über {} ist schon angelegt.",
            r.partner,
            r.betrag.anzeigen()
        )));
    }
    let text = crate::besitz::dokument_text(h, dokument_id)?;
    let Some(b) = eigener_betrieb(&betriebe, &text) else {
        return Ok(None);
    };
    let g = lesen(&text);
    let (Some(betrag), Some(tag)) = (g.betrag.filter(|b| *b > Cent::NULL), g.datum) else {
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &format!("{}:{dokument_id}", super::AUFGABE_RECHNUNG_LESEN),
                art: super::AUFGABE_RECHNUNG_LESEN,
                titel: &format!("Rechnung von „{}“ von Hand erfassen", b.name),
                text: "Betrag oder Datum der Rechnung ließen sich nicht lesen. Bitte die Forderung unter Steuern › Betriebe anlegen.",
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "dokument".into(),
                    id: dokument_id,
                }),
                antworten: Vec::new(),
            },
            false,
        )?;
        return Ok(Some(format!(
            "Rechnung von „{}“ erkannt, aber Betrag oder Datum nicht lesbar: bitte unter Steuern › Betriebe erfassen.",
            b.name
        )));
    };
    let faellig = g
        .faellig
        .filter(|f| *f >= tag)
        .unwrap_or(tag + Duration::days(ZAHLUNGSZIEL_TAGE));
    let kunde = if g.kunde.trim().is_empty() {
        "Kunde (bitte ergänzen)".to_string()
    } else {
        g.kunde.trim().to_string()
    };
    h.conn.execute(
        "INSERT INTO betrieb_rechnung(betrieb_id, richtung, partner, nummer, rechnungsdatum, faellig, betrag_cent,
                ust_satz, dokument_id, herkunft)
         VALUES (?1, 'forderung', ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'dokument')",
        params![
            b.id,
            kunde,
            g.nummer,
            datum::iso(tag),
            datum::iso(faellig),
            betrag.als_cent(),
            satz_fuer(b, tag, g.ust_satz)?,
            dokument_id
        ],
    )?;
    h.protokollieren(
        Quelle::Automatik,
        "betrieb",
        &format!(
            "{}: Forderung über {} aus Rechnung angelegt",
            b.name,
            betrag.anzeigen()
        ),
    )?;
    Ok(Some(format!(
        "Forderung für „{}“ angelegt: {} von {}, fällig am {}.",
        b.name,
        betrag.anzeigen(),
        kunde,
        datum::anzeigen(faellig)
    )))
}
