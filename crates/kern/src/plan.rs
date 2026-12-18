//! AP5 · Monatsplan: Planposten, Rhythmus, Ausnahmen, Plan ↔ Ist. Siehe docs/PLAN-SCHRITT-1.md.
//!
//! Ein Planposten ist eine erwartete Zahlung. Aus Rhythmus, Fälligkeitstag, Betragsänderungen und
//! Ausnahmen entstehen Termine ([`termine`]). Gebuchte Zahlungen erfüllen Termine ([`abgleich`]).
//! Das Monatsblatt ([`blatt`]) zeigt Plan, Ist und den offenen Rest je Monat.

pub mod abgleich;
pub mod blatt;
pub mod budget; // Schritt 10 · B2a: Vorschau → Setzen → Rückgängig
pub mod hochrechnung; // Schritt 10 · R
pub mod kalender;
pub mod leisten;
pub mod ruecklagen;
pub mod szenario;
pub mod termine;
pub mod ziele;

use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Fehler, Haushalt};
use kalender::Monat;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Fester „Heute“-Tag einer Datei (nur der Beispielhaushalt hat einen), sonst gilt das Datum des PCs.
const FESTER_TAG: &str = "plan.fester_tag";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Richtung {
    Einnahme,
    Ausgabe,
    /// Zwischen zwei eigenen Konten; keine Ausgabe des Haushalts.
    Umbuchung,
}

impl Richtung {
    pub fn als_text(self) -> &'static str {
        match self {
            Richtung::Einnahme => "einnahme",
            Richtung::Ausgabe => "ausgabe",
            Richtung::Umbuchung => "umbuchung",
        }
    }

    fn lesen(text: &str) -> Richtung {
        match text {
            "einnahme" => Richtung::Einnahme,
            "umbuchung" => Richtung::Umbuchung,
            _ => Richtung::Ausgabe,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rhythmus {
    Monatlich,
    Vierteljaehrlich,
    Halbjaehrlich,
    Jaehrlich,
    Einmalig,
}

/// Eintrag einer Auswahl „Wie oft“ (eine Quelle für alle Formulare).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RhythmusWahl {
    pub wert: Rhythmus,
    /// „jeden Monat“, „alle 3 Monate“ …
    pub text: String,
}

impl Rhythmus {
    pub const ALLE: [Rhythmus; 5] = [
        Rhythmus::Monatlich,
        Rhythmus::Vierteljaehrlich,
        Rhythmus::Halbjaehrlich,
        Rhythmus::Jaehrlich,
        Rhythmus::Einmalig,
    ];

    /// Text in einer Auswahl „Wie oft“ – für Vertrag, regelmäßige Umbuchung und Planposten gleich.
    pub fn wahl_text(self) -> &'static str {
        match self {
            Rhythmus::Monatlich => "jeden Monat",
            Rhythmus::Vierteljaehrlich => "alle 3 Monate",
            Rhythmus::Halbjaehrlich => "alle 6 Monate",
            Rhythmus::Jaehrlich => "einmal im Jahr",
            Rhythmus::Einmalig => "nur einmal",
        }
    }

    /// Die Auswahl „Wie oft“; `mit_einmalig = false` für Regelmäßiges (Umbuchung).
    pub fn wahl(mit_einmalig: bool) -> Vec<RhythmusWahl> {
        Rhythmus::ALLE
            .into_iter()
            .filter(|r| mit_einmalig || *r != Rhythmus::Einmalig)
            .map(|wert| RhythmusWahl {
                wert,
                text: wert.wahl_text().into(),
            })
            .collect()
    }

    pub fn als_text(self) -> &'static str {
        match self {
            Rhythmus::Monatlich => "monatlich",
            Rhythmus::Vierteljaehrlich => "vierteljaehrlich",
            Rhythmus::Halbjaehrlich => "halbjaehrlich",
            Rhythmus::Jaehrlich => "jaehrlich",
            Rhythmus::Einmalig => "einmalig",
        }
    }

    fn lesen(text: &str) -> Rhythmus {
        match text {
            "vierteljaehrlich" => Rhythmus::Vierteljaehrlich,
            "halbjaehrlich" => Rhythmus::Halbjaehrlich,
            "jaehrlich" => Rhythmus::Jaehrlich,
            "einmalig" => Rhythmus::Einmalig,
            _ => Rhythmus::Monatlich,
        }
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            Rhythmus::Monatlich => "monatlich",
            Rhythmus::Vierteljaehrlich => "vierteljährlich",
            Rhythmus::Halbjaehrlich => "halbjährlich",
            Rhythmus::Jaehrlich => "jährlich",
            Rhythmus::Einmalig => "einmalig",
        }
    }

    /// Abstand zwischen zwei Terminen in Monaten; `None` bei einmaligen Posten.
    pub fn monate(self) -> Option<i32> {
        match self {
            Rhythmus::Monatlich => Some(1),
            Rhythmus::Vierteljaehrlich => Some(3),
            Rhythmus::Halbjaehrlich => Some(6),
            Rhythmus::Jaehrlich => Some(12),
            Rhythmus::Einmalig => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    /// Ein Termin mit festem Betrag.
    Fest,
    /// Monatsbetrag für variable Ausgaben einer Kategorie.
    Budget,
}

/// Der geplante Betrag eines Postens, wie er angezeigt wird – **die eine Stelle** dafür.
/// Ein Budget hat der Mensch selbst festgelegt: glatt in ganzen Euro („850 €“), ein krummes
/// genau („850,50 €“, [`Cent::anzeigen_budget`]). Feste Posten sind Zahlungen und stehen immer
/// mit Cent („39,99 €“). Ist-Beträge, „offen“ und Abweichungen sind Buchungen: immer mit Cent.
/// Der Kennzahl-Name `plan:<Monat>:posten:<Nr>:plan` trägt damit überall denselben Text
/// (Monatsblatt, „Budgets im Blick“, Buchungen eines Postens, Budget-Vorschau, Monatsbericht).
pub fn plan_anzeige(art: Art, betrag: Cent) -> crate::geld::BetragAnzeige {
    match art {
        Art::Budget => crate::geld::BetragAnzeige::budget(betrag),
        Art::Fest => betrag.into(),
    }
}

/// [`plan_anzeige`] als Text für Sätze („Lebensmittel von 850 € auf 900 € ändern“).
pub fn plan_text(art: Art, betrag: Cent) -> String {
    plan_anzeige(art, betrag).text
}

impl Art {
    pub fn als_text(self) -> &'static str {
        match self {
            Art::Fest => "fest",
            Art::Budget => "budget",
        }
    }
}

/// Angaben zu einem Planposten, wie sie angelegt oder geändert werden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuerPlanposten {
    pub name: String,
    pub konto_id: i64,
    /// Nur bei Umbuchungen: Konto, auf dem das Geld ankommt.
    pub gegenkonto_id: Option<i64>,
    pub kategorie_id: Option<i64>,
    pub richtung: Richtung,
    pub art: Art,
    /// Immer positiv; die Richtung sagt, ob das Geld kommt oder geht.
    pub betrag: Cent,
    pub rhythmus: Rhythmus,
    /// 1 bis 31; 31 heißt „letzter Tag des Monats“. Bei einmaligen Posten zählt das Datum `ab`.
    pub faelligkeitstag: u8,
    pub ab: Tag,
    pub bis: Option<Tag>,
    pub gehalt: bool,
    pub person_id: Option<i64>,
    /// Woran die Zahlung erkannt wird (Teil von Gegenpartei oder Verwendungszweck).
    pub suchtext: String,
}

impl NeuerPlanposten {
    /// Fester monatlicher Posten als Ausgangspunkt; die übrigen Felder nach Bedarf überschreiben.
    pub fn monatlich(
        name: &str,
        konto_id: i64,
        richtung: Richtung,
        betrag: Cent,
        tag: u8,
        ab: Tag,
    ) -> NeuerPlanposten {
        NeuerPlanposten {
            name: name.into(),
            konto_id,
            gegenkonto_id: None,
            kategorie_id: None,
            richtung,
            art: Art::Fest,
            betrag,
            rhythmus: Rhythmus::Monatlich,
            faelligkeitstag: tag,
            ab,
            bis: None,
            gehalt: false,
            person_id: None,
            suchtext: String::new(),
        }
    }
}

/// Ausnahme für genau einen Monat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ausnahme {
    pub monat: Monat,
    pub entfaellt: bool,
    pub betrag: Option<Cent>,
    pub datum: Option<Tag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planposten {
    pub id: i64,
    pub angaben: NeuerPlanposten,
    pub herkunft: String,
    /// Betragsänderungen (ab Datum, neuer Betrag), aufsteigend nach Datum.
    pub aenderungen: Vec<(Tag, Cent)>,
    pub ausnahmen: Vec<Ausnahme>,
}

impl std::ops::Deref for Planposten {
    type Target = NeuerPlanposten;
    fn deref(&self) -> &NeuerPlanposten {
        &self.angaben
    }
}

/// Der Tag, der für Plan und Vorschau als „heute“ gilt.
pub fn heute(h: &Haushalt) -> Tag {
    h.meta(FESTER_TAG)
        .ok()
        .flatten()
        .and_then(|t| datum::lesen(&t))
        .unwrap_or_else(|| {
            OffsetDateTime::now_local()
                .unwrap_or_else(|_| OffsetDateTime::now_utc())
                .date()
        })
}

/// Für den Beispielhaushalt und für Tests: Dort ist „heute“ immer derselbe Tag.
pub fn festen_tag_setzen(h: &Haushalt, tag: Tag) -> Ergebnis<()> {
    h.meta_setzen(FESTER_TAG, &datum::iso(tag))
}

/// Gibt es überhaupt Planposten? Ohne Plan zeigt das Programm keine Vorschau-Zahlen.
pub fn hat_plan(h: &Haushalt) -> Ergebnis<bool> {
    Ok(h.conn
        .query_row("SELECT EXISTS(SELECT 1 FROM planposten)", [], |r| {
            r.get::<_, bool>(0)
        })?)
}

fn pruefen(h: &Haushalt, p: &NeuerPlanposten) -> Ergebnis<()> {
    let ungueltig = |text: &str| Err(Fehler::Ungueltig(text.into()));
    if p.name.trim().is_empty() {
        return ungueltig("Der Planposten braucht einen Namen.");
    }
    if p.betrag.ist_negativ() {
        return ungueltig(
            "Bitte den Betrag ohne Minus eingeben. Ob Geld kommt oder geht, sagt die Richtung.",
        );
    }
    if !(1..=31).contains(&p.faelligkeitstag) {
        return ungueltig("Der Fälligkeitstag liegt zwischen 1 und 31.");
    }
    if let Some(bis) = p.bis
        && bis < p.ab
    {
        return ungueltig("„bis“ liegt vor „ab“.");
    }
    let konto_da = |id: i64| -> Ergebnis<bool> {
        Ok(h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM konto WHERE id = ?1)",
            params![id],
            |r| r.get(0),
        )?)
    };
    if !konto_da(p.konto_id)? {
        return ungueltig("Bitte ein Konto wählen.");
    }
    match p.richtung {
        Richtung::Umbuchung => match p.gegenkonto_id {
            Some(g) if g != p.konto_id && konto_da(g)? => {}
            _ => return ungueltig("Eine Umbuchung braucht ein anderes Konto als Ziel."),
        },
        _ if p.gegenkonto_id.is_some() => {
            return ungueltig("Ein Zielkonto gibt es nur bei Umbuchungen.");
        }
        _ => {}
    }
    if p.art == Art::Budget {
        if p.richtung != Richtung::Ausgabe {
            return ungueltig("Ein Budget gibt es nur für Ausgaben.");
        }
        if p.rhythmus != Rhythmus::Monatlich {
            return ungueltig("Ein Budget gilt immer für einen Monat.");
        }
        if p.kategorie_id.is_none() {
            return ungueltig("Ein Budget braucht eine Kategorie, deren Ausgaben es zählt.");
        }
    }
    if p.gehalt && p.richtung != Richtung::Einnahme {
        return ungueltig("Nur eine Einnahme kann ein Gehalt sein.");
    }
    Ok(())
}

fn einfuegen(h: &Haushalt, p: &NeuerPlanposten, herkunft: &str) -> Ergebnis<i64> {
    h.schreibbar()?;
    pruefen(h, p)?;
    h.conn.execute(
        "INSERT INTO planposten(name, konto_id, gegenkonto_id, kategorie_id, richtung, art, betrag_cent,
                                rhythmus, faelligkeitstag, ab, bis, gehalt, person_id, suchtext, herkunft)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            p.name.trim(),
            p.konto_id,
            p.gegenkonto_id,
            p.kategorie_id,
            p.richtung.als_text(),
            p.art.als_text(),
            p.betrag.als_cent(),
            p.rhythmus.als_text(),
            p.faelligkeitstag,
            datum::iso(p.ab),
            p.bis.map(datum::iso),
            p.gehalt,
            p.person_id,
            p.suchtext.trim(),
            herkunft
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Nach jeder Änderung am Plan: automatische Zuordnungen neu bilden und Engpässe neu prüfen.
fn nach_aenderung(h: &Haushalt) -> Ergebnis<()> {
    abgleich::neu_abgleichen(h)?;
    ruecklagen::nach_dem_buchen(h)?;
    crate::prognose::engpaesse_melden(h, heute(h))
}

/// Legt einen Planposten an. Schon gebuchte Zahlungen, die dazu passen, werden gleich zugeordnet.
pub fn posten_anlegen(h: &Haushalt, p: &NeuerPlanposten) -> Ergebnis<i64> {
    let id = einfuegen(h, p, "hand")?;
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!("Planposten „{}“ angelegt", p.name.trim()),
    )?;
    nach_aenderung(h)?;
    Ok(id)
}

/// Wie [`posten_anlegen`], aber ohne Abgleich und Engpassprüfung – für viele Posten nacheinander
/// (Beispielhaushalt). Danach [`abgleich::neu_abgleichen`] aufrufen.
pub(crate) fn posten_anlegen_still(
    h: &Haushalt,
    p: &NeuerPlanposten,
    herkunft: &str,
) -> Ergebnis<i64> {
    einfuegen(h, p, herkunft)
}

/// Ändert die Angaben eines Planpostens. Betragsänderungen und Ausnahmen bleiben erhalten.
pub fn posten_aendern(h: &Haushalt, id: i64, p: &NeuerPlanposten) -> Ergebnis<()> {
    h.schreibbar()?;
    pruefen(h, p)?;
    let geaendert = h.conn.execute(
        "UPDATE planposten SET name = ?2, konto_id = ?3, gegenkonto_id = ?4, kategorie_id = ?5, richtung = ?6,
                art = ?7, betrag_cent = ?8, rhythmus = ?9, faelligkeitstag = ?10, ab = ?11, bis = ?12,
                gehalt = ?13, person_id = ?14, suchtext = ?15
         WHERE id = ?1",
        params![
            id,
            p.name.trim(),
            p.konto_id,
            p.gegenkonto_id,
            p.kategorie_id,
            p.richtung.als_text(),
            p.art.als_text(),
            p.betrag.als_cent(),
            p.rhythmus.als_text(),
            p.faelligkeitstag,
            datum::iso(p.ab),
            p.bis.map(datum::iso),
            p.gehalt,
            p.person_id,
            p.suchtext.trim()
        ],
    )?;
    if geaendert == 0 {
        return Err(Fehler::Ungueltig(
            "Diesen Planposten gibt es nicht mehr.".into(),
        ));
    }
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!("Planposten „{}“ geändert", p.name.trim()),
    )?;
    nach_aenderung(h)
}

/// Löscht einen Planposten samt Ausnahmen und Zuordnungen. Die Buchungen selbst bleiben.
pub fn posten_loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let p = posten_laden(h, id)?;
    for tabelle in [
        "planposten_betrag",
        "planposten_ausnahme",
        "plan_erfuellung",
    ] {
        h.conn.execute(
            &format!("DELETE FROM {tabelle} WHERE planposten_id = ?1"),
            params![id],
        )?;
    }
    h.conn.execute(
        "UPDATE ruecklage SET planposten_id = NULL WHERE planposten_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM planposten WHERE id = ?1", params![id])?;
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!("Planposten „{}“ gelöscht", p.name),
    )?;
    nach_aenderung(h)
}

const SPALTEN: &str =
    "id, name, konto_id, gegenkonto_id, kategorie_id, richtung, art, betrag_cent, rhythmus,
                       faelligkeitstag, ab, bis, gehalt, person_id, suchtext, herkunft";

fn aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Planposten> {
    let richtung: String = r.get(5)?;
    let art: String = r.get(6)?;
    let rhythmus: String = r.get(8)?;
    let ab: String = r.get(10)?;
    let bis: Option<String> = r.get(11)?;
    Ok(Planposten {
        id: r.get(0)?,
        angaben: NeuerPlanposten {
            name: r.get(1)?,
            konto_id: r.get(2)?,
            gegenkonto_id: r.get(3)?,
            kategorie_id: r.get(4)?,
            richtung: Richtung::lesen(&richtung),
            art: if art == "budget" {
                Art::Budget
            } else {
                Art::Fest
            },
            betrag: Cent::new(r.get(7)?),
            rhythmus: Rhythmus::lesen(&rhythmus),
            faelligkeitstag: r.get(9)?,
            ab: datum::lesen(&ab).unwrap_or(Tag::MIN),
            bis: bis.as_deref().and_then(datum::lesen),
            gehalt: r.get(12)?,
            person_id: r.get(13)?,
            suchtext: r.get(14)?,
        },
        herkunft: r.get(15)?,
        aenderungen: Vec::new(),
        ausnahmen: Vec::new(),
    })
}

/// Alle Planposten mit ihren Betragsänderungen und Ausnahmen.
pub fn alle_posten(h: &Haushalt) -> Ergebnis<Vec<Planposten>> {
    let mut stmt = h
        .conn
        .prepare(&format!("SELECT {SPALTEN} FROM planposten ORDER BY id"))?;
    let mut liste: Vec<Planposten> = stmt.query_map([], aus_zeile)?.collect::<Result<_, _>>()?;
    let mut stmt = h
        .conn
        .prepare("SELECT planposten_id, ab, betrag_cent FROM planposten_betrag ORDER BY ab")?;
    let aenderungen: Vec<(i64, String, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (posten, ab, betrag) in aenderungen {
        if let (Some(p), Some(ab)) = (liste.iter_mut().find(|p| p.id == posten), datum::lesen(&ab))
        {
            p.aenderungen.push((ab, Cent::new(betrag)));
        }
    }
    let mut stmt = h.conn.prepare(
        "SELECT planposten_id, monat, entfaellt, betrag_cent, datum FROM planposten_ausnahme ORDER BY monat",
    )?;
    type Roh = (i64, String, bool, Option<i64>, Option<String>);
    let ausnahmen: Vec<Roh> = stmt
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    for (posten, monat, entfaellt, betrag, tag) in ausnahmen {
        if let (Some(p), Some(monat)) = (
            liste.iter_mut().find(|p| p.id == posten),
            Monat::lesen(&monat),
        ) {
            p.ausnahmen.push(Ausnahme {
                monat,
                entfaellt,
                betrag: betrag.map(Cent::new),
                datum: tag.as_deref().and_then(datum::lesen),
            });
        }
    }
    Ok(liste)
}

pub fn posten_laden(h: &Haushalt, id: i64) -> Ergebnis<Planposten> {
    alle_posten(h)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diesen Planposten gibt es nicht mehr.".into()))
}

/// Betragsänderung ab einem Datum: Alle Termine ab diesem Tag haben den neuen Betrag.
/// Spätere Betragsänderungen bleiben bestehen.
pub fn betrag_aendern_ab(h: &Haushalt, id: i64, ab: Tag, betrag: Cent) -> Ergebnis<()> {
    h.schreibbar()?;
    if betrag.ist_negativ() {
        return Err(Fehler::Ungueltig(
            "Bitte den Betrag ohne Minus eingeben.".into(),
        ));
    }
    let p = posten_laden(h, id)?;
    h.conn.execute(
        "INSERT INTO planposten_betrag(planposten_id, ab, betrag_cent) VALUES (?1, ?2, ?3)
         ON CONFLICT(planposten_id, ab) DO UPDATE SET betrag_cent = excluded.betrag_cent",
        params![id, datum::iso(ab), betrag.als_cent()],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!(
            "„{}“ ab {} auf {} geändert",
            p.name,
            datum::anzeigen(ab),
            plan_text(p.art, betrag)
        ),
    )?;
    nach_aenderung(h)
}

/// Ausnahme für einen Monat setzen (ersetzt eine vorhandene Ausnahme dieses Monats).
/// Die Folgemonate ändern sich dadurch nicht.
pub fn ausnahme_setzen(h: &Haushalt, id: i64, a: &Ausnahme) -> Ergebnis<()> {
    h.schreibbar()?;
    let p = posten_laden(h, id)?;
    if termine::regulaerer_tag(&p, a.monat).is_none() {
        return Err(Fehler::Ungueltig(format!(
            "„{}“ hat im {} keinen Termin.",
            p.name,
            a.monat.titel()
        )));
    }
    if a.betrag.is_some_and(Cent::ist_negativ) {
        return Err(Fehler::Ungueltig(
            "Bitte den Betrag ohne Minus eingeben.".into(),
        ));
    }
    if !a.entfaellt && a.betrag.is_none() && a.datum.is_none() {
        return Err(Fehler::Ungueltig(
            "Eine Ausnahme braucht einen anderen Betrag, einen anderen Tag oder „entfällt“.".into(),
        ));
    }
    h.conn.execute(
        "INSERT INTO planposten_ausnahme(planposten_id, monat, entfaellt, betrag_cent, datum)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(planposten_id, monat) DO UPDATE SET
            entfaellt = excluded.entfaellt, betrag_cent = excluded.betrag_cent, datum = excluded.datum",
        params![
            id,
            a.monat.text(),
            a.entfaellt,
            a.betrag.map(Cent::als_cent),
            a.datum.map(datum::iso)
        ],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!("Ausnahme für „{}“ im {}", p.name, a.monat.titel()),
    )?;
    nach_aenderung(h)
}

/// Nur den Betrag eines Monats ändern; ein verschobener Tag dieses Monats bleibt.
pub fn betrag_nur_im_monat(h: &Haushalt, id: i64, monat: Monat, betrag: Cent) -> Ergebnis<()> {
    let p = posten_laden(h, id)?;
    let bisher = p.ausnahmen.iter().find(|a| a.monat == monat);
    ausnahme_setzen(
        h,
        id,
        &Ausnahme {
            monat,
            entfaellt: false,
            betrag: Some(betrag),
            datum: bisher.and_then(|a| a.datum),
        },
    )
}

pub fn ausnahme_entfernen(h: &Haushalt, id: i64, monat: Monat) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "DELETE FROM planposten_ausnahme WHERE planposten_id = ?1 AND monat = ?2",
        params![id, monat.text()],
    )?;
    nach_aenderung(h)
}

/// Ausdrückliche Übernahme: Der Ausnahme-Betrag dieses Monats gilt ab jetzt für alle Folgemonate.
/// Ein verschobener Tag oder „entfällt“ lässt sich nicht übernehmen – dafür den Posten ändern.
pub fn ausnahme_uebernehmen(h: &Haushalt, id: i64, monat: Monat) -> Ergebnis<()> {
    h.schreibbar()?;
    let p = posten_laden(h, id)?;
    let betrag = p
        .ausnahmen
        .iter()
        .find(|a| a.monat == monat)
        .and_then(|a| if a.entfaellt { None } else { a.betrag })
        .ok_or_else(|| {
            Fehler::Ungueltig(
                "In diesem Monat gibt es keinen abweichenden Betrag zum Übernehmen.".into(),
            )
        })?;
    let tx = h.conn.unchecked_transaction()?;
    h.conn.execute(
        "DELETE FROM planposten_ausnahme WHERE planposten_id = ?1 AND monat = ?2",
        params![id, monat.text()],
    )?;
    h.conn.execute(
        "INSERT INTO planposten_betrag(planposten_id, ab, betrag_cent) VALUES (?1, ?2, ?3)
         ON CONFLICT(planposten_id, ab) DO UPDATE SET betrag_cent = excluded.betrag_cent",
        params![id, datum::iso(monat.erster()), betrag.als_cent()],
    )?;
    tx.commit()?;
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!(
            "„{}“ ab {} dauerhaft {}",
            p.name,
            monat.titel(),
            plan_text(p.art, betrag)
        ),
    )?;
    nach_aenderung(h)
}

/// Kategorie über ihre feste Kennung finden (z. B. „lebensmittel“).
pub fn kategorie_per_kennung(h: &Haushalt, kennung: &str) -> Ergebnis<Option<i64>> {
    Ok(h.conn
        .query_row(
            "SELECT id FROM kategorie WHERE kennung = ?1",
            params![kennung],
            |r| r.get(0),
        )
        .optional()?)
}

/// Kategorie über ihre Kennung finden; gibt es sie noch nicht, wird sie angelegt.
/// Gedacht für Beispielhaushalt und Tests – im Programm legt die Kategorienverwaltung (AP3) sie an.
pub fn kategorie_finden_oder_anlegen(
    h: &Haushalt,
    kennung: &str,
    name: &str,
    richtung: &str,
) -> Ergebnis<i64> {
    if let Some(id) = kategorie_per_kennung(h, kennung)? {
        return Ok(id);
    }
    h.schreibbar()?;
    h.conn.execute(
        "INSERT INTO kategorie(name, richtung, kennung) VALUES (?1, ?2, ?3)",
        params![name, richtung, kennung],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Wird nach jedem Buchen neuer Umsätze aufgerufen: Gebuchte Zahlungen erfüllen Planposten,
/// danach wird neu geprüft, ob ein Konto knapp wird.
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    if neue_umsaetze.is_empty() {
        return Ok(());
    }
    if !hat_plan(h)? {
        return ruecklagen::nach_dem_buchen(h);
    }
    abgleich::abgleichen(h, Some(neue_umsaetze))?;
    ruecklagen::nach_dem_buchen(h)?;
    crate::prognose::engpaesse_melden(h, heute(h))
}

/// Kennung der Ein-Klick-Antwort „Umbuchung vormerken“ auf eine Engpass-Aufgabe.
pub const ANTWORT_UMBUCHUNG_VORMERKEN: &str = "umbuchung_vormerken";
pub const ANTWORT_ANDERS_LOESEN: &str = "anders_loesen";

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "plan.…").
/// „Umbuchung vormerken“ legt einen einmaligen Planposten für beide Konten an –
/// überwiesen wird nichts; das macht der Mensch bei seiner Bank.
/// Danach erledigt `aufgaben::beantworten` die Aufgabe.
pub fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &crate::aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    if aufgabe.art == ruecklagen::AUFGABE_KNAPP {
        return ruecklagen::aufgabe_beantwortet(h, aufgabe, antwort);
    }
    if aufgabe.art != crate::prognose::AUFGABE_ENGPASS
        || antwort != Some(ANTWORT_UMBUCHUNG_VORMERKEN)
    {
        return Ok(());
    }
    let vorschlag: Option<(i64, i64, i64, String)> = h
        .conn
        .query_row(
            "SELECT quelle_konto_id, ziel_konto_id, betrag_cent, datum FROM plan_vorschlag WHERE schluessel = ?1",
            params![aufgabe.schluessel],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((quelle, ziel, betrag, tag)) = vorschlag else {
        return Err(Fehler::Ungueltig(
            "Zu diesem Engpass gibt es keinen Umbuchungsvorschlag mehr.".into(),
        ));
    };
    let tag = datum::lesen(&tag)
        .ok_or_else(|| Fehler::Ungueltig("Der Vorschlag hat kein gültiges Datum.".into()))?;
    let ziel_name: String =
        h.conn
            .query_row("SELECT name FROM konto WHERE id = ?1", params![ziel], |r| {
                r.get(0)
            })?;
    let posten = NeuerPlanposten {
        gegenkonto_id: Some(ziel),
        rhythmus: Rhythmus::Einmalig,
        ..NeuerPlanposten::monatlich(
            &format!("Umbuchung für {ziel_name}"),
            quelle,
            Richtung::Umbuchung,
            Cent::new(betrag),
            tag.day(),
            tag,
        )
    };
    einfuegen(h, &posten, "engpass")?;
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!(
            "Umbuchung {} für {ziel_name} am {} vorgemerkt (nicht überwiesen)",
            Cent::new(betrag).anzeigen(),
            datum::anzeigen(tag)
        ),
    )?;
    abgleich::neu_abgleichen(h)?;
    Ok(())
}
