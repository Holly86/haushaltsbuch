//! P3 · Verträge, Kredite, Versicherungen, Abos, Erstattungen; Tilgungsplan; frei werdende Raten.
//! Siehe docs/PLAN-SCHRITT-2.md.
//!
//! Ein Vertrag beschreibt, was vereinbart ist: wer, wie viel, wie oft, von welchem Konto. Daraus
//! entstehen Termine (Soll). Abbuchungen werden dem Vertrag zugeordnet (Ist, [`zahlungen`]); der
//! Unterschied ist prüfbar. Für Vorschau und Monatsblatt hat jeder Vertrag **einen** Planposten
//! aus [`crate::plan`] – einen eigenen oder einen vorhandenen. Einen zweiten Plan gibt es nicht.
//!
//! Das Programm bucht, kündigt und überweist nichts. Es rechnet, weist hin und formuliert Entwürfe.

pub mod ansicht;
pub mod briefe;
pub mod forderungen;
pub mod fristen;
pub mod gruppe; // eine Gruppenliste für Vorschläge und Vertragsliste
pub mod markt;
pub mod massnahmen;
pub mod restschuld; // Schritt 9 · K: Restschuld zum Stichtag (Vertrag und Verlauf)
pub mod tilgung;
pub mod vergleich;
pub mod zahlungen;
pub mod zinsstatistik; // Schritt 9 · K: Durchschnittszinsen der Bundesbank

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::plan::{self, Ausnahme, NeuerPlanposten, Rhythmus, Richtung};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::Duration;

pub const AUFGABE_FRIST: &str = "vertraege.frist";
pub const AUFGABE_RATE_FREI: &str = "vertraege.rate_frei";
pub const AUFGABE_DOKUMENT: &str = "vertraege.dokument";
pub const ANTWORT_OK: &str = "ok";
pub const ANTWORT_SCHREIBEN: &str = "schreiben";

/// Namen der Kennzahlen dieses Bereichs.
pub mod schluessel {
    pub const JAHRESBELASTUNG: &str = "vertraege_jahresbelastung";
    pub const MONATSBELASTUNG: &str = "vertraege_monatsbelastung";
    pub const FORDERUNGEN_OFFEN: &str = "forderungen_offen";
    pub fn jahresbelastung_gruppe(gruppe: &str) -> String {
        format!("vertraege_jahresbelastung:{gruppe}")
    }
    pub fn unterschied(vertrag: i64, jahr: i32) -> String {
        format!("vertrag_unterschied:{vertrag}:{jahr}")
    }
    pub fn restschuld(vertrag: i64) -> String {
        format!("vertrag_restschuld:{vertrag}")
    }
    pub fn zinsen_bis_ende(vertrag: i64) -> String {
        format!("vertrag_zinsen_bis_ende:{vertrag}")
    }
    pub fn im_jahr(vertrag: i64) -> String {
        format!("vertrag_im_jahr:{vertrag}")
    }
    pub fn variante(vertrag: i64, art: &str, was: &str) -> String {
        format!("vertrag_variante:{vertrag}:{art}:{was}")
    }
    pub fn forderung_offen(forderung: i64) -> String {
        format!("forderung_offen:{forderung}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    Kredit,
    Ratenkauf,
    Versicherung,
    Abo,
    Sonstiges,
}

impl Art {
    pub const ALLE: [Art; 5] = [
        Art::Kredit,
        Art::Ratenkauf,
        Art::Versicherung,
        Art::Abo,
        Art::Sonstiges,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            Art::Kredit => "kredit",
            Art::Ratenkauf => "ratenkauf",
            Art::Versicherung => "versicherung",
            Art::Abo => "abo",
            Art::Sonstiges => "sonstiges",
        }
    }

    fn lesen(text: &str) -> Art {
        match text {
            "kredit" => Art::Kredit,
            "ratenkauf" => Art::Ratenkauf,
            "versicherung" => Art::Versicherung,
            "abo" => Art::Abo,
            _ => Art::Sonstiges,
        }
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            Art::Kredit => "Kredit",
            Art::Ratenkauf => "Ratenkauf",
            Art::Versicherung => "Versicherung",
            Art::Abo => "Abo",
            Art::Sonstiges => "Sonstiger Vertrag",
        }
    }

    /// Hat dieser Vertrag einen Tilgungsplan (Schuld, die kleiner wird)?
    pub fn mit_tilgung(self) -> bool {
        matches!(self, Art::Kredit | Art::Ratenkauf)
    }

    /// Kategorie des eigenen Planpostens.
    fn kategorie(self) -> Option<&'static str> {
        match self {
            Art::Kredit | Art::Ratenkauf => Some("kredite"),
            Art::Versicherung => Some("versicherungen"),
            Art::Abo => Some("abos"),
            Art::Sonstiges => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Laeuft,
    Gekuendigt,
    Abgezahlt,
}

impl Status {
    pub fn als_text(self) -> &'static str {
        match self {
            Status::Laeuft => "laeuft",
            Status::Gekuendigt => "gekuendigt",
            Status::Abgezahlt => "abgezahlt",
        }
    }

    fn lesen(text: &str) -> Status {
        match text {
            "gekuendigt" => Status::Gekuendigt,
            "abgezahlt" => Status::Abgezahlt,
            _ => Status::Laeuft,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Einheit {
    Tage,
    Wochen,
    Monate,
}

impl Einheit {
    pub fn als_text(self) -> &'static str {
        match self {
            Einheit::Tage => "tage",
            Einheit::Wochen => "wochen",
            Einheit::Monate => "monate",
        }
    }

    fn lesen(text: &str) -> Einheit {
        match text {
            "tage" => Einheit::Tage,
            "wochen" => Einheit::Wochen,
            _ => Einheit::Monate,
        }
    }

    pub fn anzeige(self, zahl: i64) -> String {
        match (self, zahl) {
            (Einheit::Tage, 1) => "1 Tag".into(),
            (Einheit::Tage, n) => format!("{n} Tage"),
            (Einheit::Wochen, 1) => "1 Woche".into(),
            (Einheit::Wochen, n) => format!("{n} Wochen"),
            (Einheit::Monate, 1) => "1 Monat".into(),
            (Einheit::Monate, n) => format!("{n} Monate"),
        }
    }
}

fn rhythmus_lesen(text: &str) -> Rhythmus {
    match text {
        "vierteljaehrlich" => Rhythmus::Vierteljaehrlich,
        "halbjaehrlich" => Rhythmus::Halbjaehrlich,
        "jaehrlich" => Rhythmus::Jaehrlich,
        "einmalig" => Rhythmus::Einmalig,
        _ => Rhythmus::Monatlich,
    }
}

/// Rate, Sollzins und Gebühr ab einem Tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kondition {
    pub id: i64,
    pub gueltig_ab: Tag,
    pub rate: Cent,
    /// Sollzins im Jahr in Tausendstel Prozent (4790 = 4,79 %).
    pub zins: i64,
    pub gebuehr: Cent,
    /// Ende der Zinsbindung bzw. der 0-%-Phase.
    pub bindung_bis: Option<Tag>,
    pub fundstelle: String,
}

/// Welchen Planposten der Vertrag bekommt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanWahl {
    /// Der Vertrag legt seinen eigenen Planposten an und pflegt ihn.
    Neu,
    /// Ein vorhandener Planposten gehört zu diesem Vertrag; er wird nicht verändert.
    Vorhanden(i64),
    /// Nicht im Monatsplan führen.
    Keiner,
}

/// Angaben zu einem Vertrag, wie sie angelegt oder geändert werden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuerVertrag {
    pub art: Art,
    pub name: String,
    pub anbieter: String,
    pub anbieter_anschrift: String,
    pub referenz: String,
    pub konto_id: i64,
    pub rhythmus: Rhythmus,
    pub erste_faelligkeit: Tag,
    pub letzte_faelligkeit: Option<Tag>,
    pub schlussrate: Option<Cent>,
    /// Kredit und Ratenkauf: ausgezahlter Betrag bzw. Kaufpreis.
    pub darlehen: Option<Cent>,
    /// Rate, Zins und Gebühr gelten ab `kondition_ab`; ohne Angabe ab der ersten Fälligkeit
    /// bzw. für die jüngste vorhandene Kondition.
    pub rate: Cent,
    pub zins: i64,
    pub gebuehr: Cent,
    pub bindung_bis: Option<Tag>,
    pub bindung_fundstelle: String,
    pub kondition_ab: Option<Tag>,
    pub suchtext: String,
    pub glaeubiger_id: String,
    pub mandatsreferenz: String,
    pub gegen_iban: String,
    pub laufzeit_bis: Option<Tag>,
    pub verlaengerung_monate: Option<i64>,
    pub kuendigungsfrist: Option<(i64, Einheit)>,
    pub kuendigung_fundstelle: String,
    pub plan: PlanWahl,
    pub dokumente: Vec<i64>,
    pub notiz: String,
}

impl NeuerVertrag {
    /// Ausgangspunkt mit den nötigsten Angaben; die übrigen Felder nach Bedarf überschreiben.
    pub fn einfach(
        art: Art,
        name: &str,
        konto_id: i64,
        rate: Cent,
        rhythmus: Rhythmus,
        erste_faelligkeit: Tag,
    ) -> NeuerVertrag {
        NeuerVertrag {
            art,
            name: name.into(),
            anbieter: String::new(),
            anbieter_anschrift: String::new(),
            referenz: String::new(),
            konto_id,
            rhythmus,
            erste_faelligkeit,
            letzte_faelligkeit: None,
            schlussrate: None,
            darlehen: None,
            rate,
            zins: 0,
            gebuehr: Cent::NULL,
            bindung_bis: None,
            bindung_fundstelle: String::new(),
            kondition_ab: None,
            suchtext: String::new(),
            glaeubiger_id: String::new(),
            mandatsreferenz: String::new(),
            gegen_iban: String::new(),
            laufzeit_bis: None,
            verlaengerung_monate: None,
            kuendigungsfrist: None,
            kuendigung_fundstelle: String::new(),
            plan: PlanWahl::Neu,
            dokumente: Vec::new(),
            notiz: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vertrag {
    pub id: i64,
    pub art: Art,
    pub name: String,
    pub anbieter: String,
    pub anbieter_anschrift: String,
    pub referenz: String,
    pub konto_id: i64,
    pub rhythmus: Rhythmus,
    pub erste_faelligkeit: Tag,
    pub letzte_faelligkeit: Option<Tag>,
    pub schlussrate: Option<Cent>,
    pub darlehen: Option<Cent>,
    pub suchtext: String,
    pub glaeubiger_id: String,
    pub mandatsreferenz: String,
    pub gegen_iban: String,
    pub laufzeit_bis: Option<Tag>,
    pub verlaengerung_monate: Option<i64>,
    pub kuendigungsfrist: Option<(i64, Einheit)>,
    pub kuendigung_fundstelle: String,
    pub planposten_id: Option<i64>,
    pub planposten_eigen: bool,
    pub status: Status,
    pub beendet_zum: Option<Tag>,
    pub notiz: String,
    /// Gespeicherte Gruppe (z. B. „Wohnen und Energie“ für Miete); `None` = passend zur Art.
    /// Siehe [`Vertrag::gruppe`].
    pub gruppe_gespeichert: Option<gruppe::Gruppe>,
    /// Aufsteigend nach `gueltig_ab`; mindestens eine.
    pub konditionen: Vec<Kondition>,
    pub dokumente: Vec<i64>,
}

/// Ein Termin laut Vertrag (Soll).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Termin {
    pub datum: Tag,
    pub soll: Cent,
    /// Letzter Termin des Vertrags (Schlussrate).
    pub schluss: bool,
}

impl Vertrag {
    /// Kondition, die an diesem Tag gilt (vor der ersten: die erste).
    pub fn kondition_am(&self, tag: Tag) -> &Kondition {
        self.konditionen
            .iter()
            .rfind(|k| k.gueltig_ab <= tag)
            .or_else(|| self.konditionen.first())
            .expect("jeder Vertrag hat mindestens eine Kondition")
    }

    /// Rate, die an diesem Tag gilt.
    pub fn rate_am(&self, tag: Tag) -> Cent {
        self.kondition_am(tag).rate
    }

    /// Angaben für den Tilgungsplan, wenn der Vertrag einen hat.
    pub fn darlehen_angaben(&self) -> Option<tilgung::Darlehen> {
        let betrag = self.darlehen.filter(|b| *b > Cent::NULL)?;
        let abstand = self.rhythmus.monate()?;
        if !self.art.mit_tilgung() {
            return None;
        }
        Some(tilgung::Darlehen {
            betrag,
            erste_rate: self.erste_faelligkeit,
            abstand_monate: abstand,
            staende: self
                .konditionen
                .iter()
                .map(|k| tilgung::Stand {
                    ab: k.gueltig_ab,
                    rate: k.rate,
                    zins: k.zins,
                    gebuehr: k.gebuehr,
                })
                .collect(),
            letzte_rate: self.letzte_faelligkeit,
        })
    }

    /// Tilgungsplan, wenn der Vertrag einen hat und er sich rechnen lässt.
    pub fn tilgungsplan(&self) -> Option<Ergebnis<Vec<tilgung::Rate>>> {
        self.darlehen_angaben().map(|d| tilgung::plan(&d))
    }

    /// Letzter Termin des Vertrags, wenn er ein Ende hat.
    pub fn ende(&self) -> Option<Tag> {
        if self.rhythmus == Rhythmus::Einmalig {
            return Some(self.erste_faelligkeit);
        }
        let aus_plan = self
            .tilgungsplan()
            .and_then(|p| p.ok())
            .and_then(|p| p.last().map(|z| z.datum));
        let mut ende = self.letzte_faelligkeit.or(aus_plan);
        if let Some(zum) = self.beendet_zum.filter(|_| self.status != Status::Laeuft) {
            ende = Some(ende.map_or(zum, |e| e.min(zum)));
        }
        ende
    }

    /// Alle Termine laut Vertrag bis einschließlich `bis`.
    ///
    /// Kredit und Ratenkauf mit Darlehensbetrag: die Raten des Tilgungsplans; die letzte ist die
    /// Schlussrate laut Vertrag, wenn eine eingetragen ist. Sonst: die Rate im Rhythmus.
    pub fn termine(&self, bis: Tag) -> Vec<Termin> {
        let ende = self.ende();
        let grenze = ende.map_or(bis, |e| e.min(bis));
        let beendet = self
            .beendet_zum
            .filter(|_| self.status == Status::Gekuendigt);
        let mut liste = Vec::new();
        if let Some(Ok(plan)) = self.tilgungsplan() {
            let letzte = plan.len();
            for z in plan {
                if z.datum > grenze {
                    break;
                }
                let schluss = z.nr == letzte && beendet.is_none_or(|b| z.datum <= b);
                liste.push(Termin {
                    datum: z.datum,
                    soll: match self.schlussrate {
                        Some(s) if schluss => s,
                        _ => z.rate,
                    },
                    schluss,
                });
            }
            return liste;
        }
        let Some(abstand) = self.rhythmus.monate() else {
            if self.erste_faelligkeit <= grenze {
                liste.push(Termin {
                    datum: self.erste_faelligkeit,
                    soll: self
                        .schlussrate
                        .unwrap_or(self.rate_am(self.erste_faelligkeit)),
                    schluss: true,
                });
            }
            return liste;
        };
        for n in 0..1200 {
            let datum = tilgung::ratentag(self.erste_faelligkeit, abstand, n);
            if datum > grenze {
                break;
            }
            let schluss = ende == Some(datum) && self.status != Status::Gekuendigt;
            liste.push(Termin {
                datum,
                soll: match self.schlussrate {
                    Some(s) if schluss && self.letzte_faelligkeit == Some(datum) => s,
                    _ => self.rate_am(datum),
                },
                schluss,
            });
        }
        liste
    }

    /// Nächster Termin an oder nach diesem Tag.
    pub fn naechster_termin(&self, ab: Tag) -> Option<Termin> {
        // Ein Jahr und ein Tag genügt für jeden Rhythmus.
        self.termine(ab + Duration::days(367))
            .into_iter()
            .find(|t| t.datum >= ab)
    }

    /// Zahlungen im Jahr bei gleichbleibender Rate (12 bei monatlich, 1 bei jährlich).
    pub fn zahlungen_im_jahr(&self) -> i64 {
        self.rhythmus.monate().map_or(0, |m| 12 / m as i64)
    }

    /// Gruppe in der Vertragsliste (gleiche Liste wie die Vertragsvorschläge).
    pub fn gruppe(&self) -> gruppe::Gruppe {
        gruppe::Gruppe::von_vertrag(self.art, self.gruppe_gespeichert)
    }

    /// Läuft der Vertrag an diesem Tag noch (nicht beendet, Ende nicht überschritten)?
    pub fn aktiv_am(&self, tag: Tag) -> bool {
        self.status != Status::Abgezahlt && self.ende().is_none_or(|e| e >= tag)
    }
}

const SPALTEN: &str = "id, art, name, anbieter, anbieter_anschrift, referenz, konto_id, rhythmus,
    erste_faelligkeit, letzte_faelligkeit, schlussrate_cent, darlehen_cent, suchtext, glaeubiger_id,
    mandatsreferenz, gegen_iban, laufzeit_bis, verlaengerung_monate, kuendigungsfrist_zahl,
    kuendigungsfrist_einheit, kuendigung_fundstelle, planposten_id, planposten_eigen, status,
    beendet_zum, notiz, gruppe";

fn aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Vertrag> {
    let tag = |i: usize| -> rusqlite::Result<Option<Tag>> {
        Ok(r.get::<_, Option<String>>(i)?
            .as_deref()
            .and_then(datum::lesen))
    };
    let frist: Option<i64> = r.get(18)?;
    Ok(Vertrag {
        id: r.get(0)?,
        art: Art::lesen(&r.get::<_, String>(1)?),
        name: r.get(2)?,
        anbieter: r.get(3)?,
        anbieter_anschrift: r.get(4)?,
        referenz: r.get(5)?,
        konto_id: r.get(6)?,
        rhythmus: rhythmus_lesen(&r.get::<_, String>(7)?),
        erste_faelligkeit: tag(8)?.unwrap_or(Tag::MIN),
        letzte_faelligkeit: tag(9)?,
        schlussrate: r.get::<_, Option<i64>>(10)?.map(Cent::new),
        darlehen: r.get::<_, Option<i64>>(11)?.map(Cent::new),
        suchtext: r.get(12)?,
        glaeubiger_id: r.get(13)?,
        mandatsreferenz: r.get(14)?,
        gegen_iban: r.get(15)?,
        laufzeit_bis: tag(16)?,
        verlaengerung_monate: r.get(17)?,
        kuendigungsfrist: frist
            .map(|z| -> rusqlite::Result<_> { Ok((z, Einheit::lesen(&r.get::<_, String>(19)?))) })
            .transpose()?,
        kuendigung_fundstelle: r.get(20)?,
        planposten_id: r.get(21)?,
        planposten_eigen: r.get(22)?,
        status: Status::lesen(&r.get::<_, String>(23)?),
        beendet_zum: tag(24)?,
        notiz: r.get(25)?,
        gruppe_gespeichert: r
            .get::<_, Option<String>>(26)?
            .as_deref()
            .and_then(gruppe::Gruppe::fuer_vertrag),
        konditionen: Vec::new(),
        dokumente: Vec::new(),
    })
}

/// Alle Verträge mit Konditionen und Dokumenten, in der Reihenfolge des Anlegens.
pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Vertrag>> {
    let mut stmt = h
        .conn
        .prepare(&format!("SELECT {SPALTEN} FROM vertrag ORDER BY id"))?;
    let mut liste: Vec<Vertrag> = stmt.query_map([], aus_zeile)?.collect::<Result<_, _>>()?;
    let mut stmt = h.conn.prepare(
        "SELECT id, vertrag_id, gueltig_ab, rate_cent, zins_tausendstel, gebuehr_cent, bindung_bis, fundstelle
         FROM vertrag_kondition ORDER BY gueltig_ab, id",
    )?;
    type Roh = (i64, i64, String, i64, i64, i64, Option<String>, String);
    let roh: Vec<Roh> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (id, vertrag, ab, rate, zins, gebuehr, bindung, fundstelle) in roh {
        if let (Some(v), Some(ab)) = (
            liste.iter_mut().find(|v| v.id == vertrag),
            datum::lesen(&ab),
        ) {
            v.konditionen.push(Kondition {
                id,
                gueltig_ab: ab,
                rate: Cent::new(rate),
                zins,
                gebuehr: Cent::new(gebuehr),
                bindung_bis: bindung.as_deref().and_then(datum::lesen),
                fundstelle,
            });
        }
    }
    let mut stmt = h.conn.prepare(
        "SELECT vd.vertrag_id, vd.dokument_id FROM vertrag_dokument vd
         JOIN dokument d ON d.id = vd.dokument_id ORDER BY vd.dokument_id",
    )?;
    let dokumente: Vec<(i64, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (vertrag, dokument) in dokumente {
        if let Some(v) = liste.iter_mut().find(|v| v.id == vertrag) {
            v.dokumente.push(dokument);
        }
    }
    // Ein gelöschter Planposten hinterlässt keinen toten Verweis.
    let mut stmt = h.conn.prepare("SELECT id FROM planposten")?;
    let posten: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for v in &mut liste {
        if v.planposten_id.is_some_and(|p| !posten.contains(&p)) {
            v.planposten_id = None;
            v.planposten_eigen = false;
        }
        // Verträge ohne Kondition gibt es nicht; zur Sicherheit eine leere, damit nichts abstürzt.
        if v.konditionen.is_empty() {
            v.konditionen.push(Kondition {
                id: 0,
                gueltig_ab: v.erste_faelligkeit,
                rate: Cent::NULL,
                zins: 0,
                gebuehr: Cent::NULL,
                bindung_bis: None,
                fundstelle: String::new(),
            });
        }
    }
    Ok(liste)
}

pub fn laden(h: &Haushalt, id: i64) -> Ergebnis<Vertrag> {
    alle(h)?
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diesen Vertrag gibt es nicht mehr.".into()))
}

pub(crate) fn konto_name(h: &Haushalt, id: i64) -> Ergebnis<String> {
    Ok(h.conn
        .query_row("SELECT name FROM konto WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_else(|| "unbekanntes Konto".into()))
}

fn pruefen(h: &Haushalt, v: &NeuerVertrag) -> Ergebnis<()> {
    let ungueltig = |text: &str| Err(Fehler::Ungueltig(text.into()));
    if v.name.trim().is_empty() {
        return ungueltig("Der Vertrag braucht einen Namen.");
    }
    if v.rate.ist_negativ()
        || v.gebuehr.ist_negativ()
        || v.schlussrate.is_some_and(Cent::ist_negativ)
        || v.darlehen.is_some_and(Cent::ist_negativ)
    {
        return ungueltig("Bitte Beträge ohne Minus eingeben.");
    }
    if v.zins < 0 || v.zins > 100_000 {
        return ungueltig("Der Sollzins liegt zwischen 0 und 100 %.");
    }
    if let Some(letzte) = v.letzte_faelligkeit
        && letzte < v.erste_faelligkeit
    {
        return ungueltig("Die letzte Fälligkeit liegt vor der ersten.");
    }
    let konto_da: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM konto WHERE id = ?1)",
        params![v.konto_id],
        |r| r.get(0),
    )?;
    if !konto_da {
        return ungueltig("Bitte das Konto wählen, von dem abgebucht wird.");
    }
    if let Some((zahl, _)) = v.kuendigungsfrist
        && !(0..=3660).contains(&zahl)
    {
        return ungueltig("Die Kündigungsfrist ist keine sinnvolle Zahl.");
    }
    if v.verlaengerung_monate
        .is_some_and(|m| !(1..=120).contains(&m))
    {
        return ungueltig("Die Verlängerung liegt zwischen 1 und 120 Monaten.");
    }
    if let PlanWahl::Vorhanden(p) = v.plan {
        plan::posten_laden(h, p)?;
    }
    Ok(())
}

fn schreiben_grunddaten(h: &Haushalt, id: Option<i64>, v: &NeuerVertrag) -> Ergebnis<i64> {
    let werte = params![
        v.art.als_text(),
        v.name.trim(),
        v.anbieter.trim(),
        v.anbieter_anschrift.trim(),
        v.referenz.trim(),
        v.konto_id,
        v.rhythmus.als_text(),
        datum::iso(v.erste_faelligkeit),
        v.letzte_faelligkeit.map(datum::iso),
        v.schlussrate.map(Cent::als_cent),
        v.darlehen.map(Cent::als_cent),
        v.suchtext.trim(),
        v.glaeubiger_id.trim(),
        v.mandatsreferenz.trim(),
        crate::auszug::iban_normal(&v.gegen_iban),
        v.laufzeit_bis.map(datum::iso),
        v.verlaengerung_monate,
        v.kuendigungsfrist.map(|k| k.0),
        v.kuendigungsfrist
            .map_or(Einheit::Monate, |k| k.1)
            .als_text(),
        v.kuendigung_fundstelle.trim(),
        v.notiz.trim(),
        id,
    ];
    match id {
        None => {
            h.conn.execute(
                "INSERT INTO vertrag(art, name, anbieter, anbieter_anschrift, referenz, konto_id, rhythmus,
                    erste_faelligkeit, letzte_faelligkeit, schlussrate_cent, darlehen_cent, suchtext,
                    glaeubiger_id, mandatsreferenz, gegen_iban, laufzeit_bis, verlaengerung_monate,
                    kuendigungsfrist_zahl, kuendigungsfrist_einheit, kuendigung_fundstelle, notiz, id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
                         ?19, ?20, ?21, ?22)",
                werte,
            )?;
            Ok(h.conn.last_insert_rowid())
        }
        Some(id) => {
            let geaendert = h.conn.execute(
                "UPDATE vertrag SET art = ?1, name = ?2, anbieter = ?3, anbieter_anschrift = ?4, referenz = ?5,
                    konto_id = ?6, rhythmus = ?7, erste_faelligkeit = ?8, letzte_faelligkeit = ?9,
                    schlussrate_cent = ?10, darlehen_cent = ?11, suchtext = ?12, glaeubiger_id = ?13,
                    mandatsreferenz = ?14, gegen_iban = ?15, laufzeit_bis = ?16, verlaengerung_monate = ?17,
                    kuendigungsfrist_zahl = ?18, kuendigungsfrist_einheit = ?19, kuendigung_fundstelle = ?20,
                    notiz = ?21
                 WHERE id = ?22",
                werte,
            )?;
            if geaendert == 0 {
                return Err(Fehler::Ungueltig(
                    "Diesen Vertrag gibt es nicht mehr.".into(),
                ));
            }
            Ok(id)
        }
    }
}

fn kondition_schreiben(h: &Haushalt, id: i64, ab: Tag, v: &NeuerVertrag) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO vertrag_kondition(vertrag_id, gueltig_ab, rate_cent, zins_tausendstel, gebuehr_cent,
                                       bindung_bis, fundstelle)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(vertrag_id, gueltig_ab) DO UPDATE SET rate_cent = excluded.rate_cent,
            zins_tausendstel = excluded.zins_tausendstel, gebuehr_cent = excluded.gebuehr_cent,
            bindung_bis = excluded.bindung_bis, fundstelle = excluded.fundstelle",
        params![
            id,
            datum::iso(ab),
            v.rate.als_cent(),
            v.zins,
            v.gebuehr.als_cent(),
            v.bindung_bis.map(datum::iso),
            v.bindung_fundstelle.trim()
        ],
    )?;
    Ok(())
}

fn dokumente_schreiben(h: &Haushalt, id: i64, dokumente: &[i64]) -> Ergebnis<()> {
    h.conn.execute(
        "DELETE FROM vertrag_dokument WHERE vertrag_id = ?1",
        params![id],
    )?;
    for d in dokumente {
        let da: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM dokument WHERE id = ?1)",
            params![d],
            |r| r.get(0),
        )?;
        if !da {
            return Err(Fehler::Ungueltig(
                "Ein verknüpftes Dokument gibt es nicht mehr.".into(),
            ));
        }
        h.conn.execute(
            "INSERT OR IGNORE INTO vertrag_dokument(vertrag_id, dokument_id) VALUES (?1, ?2)",
            params![id, d],
        )?;
        // Die Rückfrage „Vertrag aus diesem Dokument anlegen?“ ist damit beantwortet.
        aufgaben::erledigen_per_schluessel(h, &dokument_schluessel(*d), Quelle::Automatik)?;
    }
    Ok(())
}

fn historie(
    h: &Haushalt,
    id: i64,
    tag: Tag,
    status: Status,
    text: &str,
    quelle: Quelle,
) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO vertrag_status(vertrag_id, datum, status, text, quelle) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, datum::iso(tag), status.als_text(), text, quelle.als_text()],
    )?;
    Ok(())
}

/// Was der eigene Planposten eines Vertrags enthält.
fn planposten_angaben(h: &Haushalt, v: &Vertrag) -> Ergebnis<NeuerPlanposten> {
    let kategorie = match v.art.kategorie() {
        Some(kennung) => plan::kategorie_per_kennung(h, kennung)?,
        None => None,
    };
    let suchtext = if !v.suchtext.is_empty() {
        v.suchtext.clone()
    } else {
        v.anbieter.clone()
    };
    Ok(NeuerPlanposten {
        kategorie_id: kategorie,
        rhythmus: v.rhythmus,
        bis: v.ende(),
        suchtext,
        ..NeuerPlanposten::monatlich(
            &v.name,
            v.konto_id,
            Richtung::Ausgabe,
            v.konditionen[0].rate,
            v.erste_faelligkeit.day(),
            v.erste_faelligkeit,
        )
    })
}

/// Legt den Planposten des Vertrags an, ändert oder entfernt ihn – je nach Wahl.
/// Ein vorhandener (fremder) Planposten wird nur verknüpft, nie verändert.
fn plan_pflegen(h: &Haushalt, id: i64, wahl: PlanWahl) -> Ergebnis<()> {
    let v = laden(h, id)?;
    let eigener = v.planposten_id.filter(|_| v.planposten_eigen);
    let setzen = |posten: Option<i64>, eigen: bool| -> Ergebnis<()> {
        h.conn.execute(
            "UPDATE vertrag SET planposten_id = ?2, planposten_eigen = ?3 WHERE id = ?1",
            params![id, posten, eigen],
        )?;
        Ok(())
    };
    match wahl {
        PlanWahl::Keiner => {
            setzen(None, false)?;
            if let Some(p) = eigener {
                plan::posten_loeschen(h, p)?;
            }
        }
        PlanWahl::Vorhanden(p) => {
            setzen(Some(p), false)?;
            if let Some(alt) = eigener.filter(|alt| *alt != p) {
                plan::posten_loeschen(h, alt)?;
            }
        }
        PlanWahl::Neu => {
            let angaben = planposten_angaben(h, &v)?;
            let posten = match eigener {
                Some(p) => {
                    plan::posten_aendern(h, p, &angaben)?;
                    p
                }
                None => plan::posten_anlegen(h, &angaben)?,
            };
            setzen(Some(posten), true)?;
            // Spätere Konditionen ändern den Planbetrag ab ihrem Tag.
            h.conn.execute(
                "DELETE FROM planposten_betrag WHERE planposten_id = ?1",
                params![posten],
            )?;
            for k in v.konditionen.iter().skip(1) {
                plan::betrag_aendern_ab(h, posten, k.gueltig_ab, k.rate)?;
            }
            // Die Schlussrate ist eine Ausnahme im letzten Monat.
            if let Some(letzter) = v.termine(Tag::MAX).last().filter(|t| t.schluss)
                && letzter.soll != v.rate_am(letzter.datum)
                && v.rhythmus != Rhythmus::Einmalig
            {
                plan::ausnahme_setzen(
                    h,
                    posten,
                    &Ausnahme {
                        monat: Monat::von(letzter.datum),
                        entfaellt: false,
                        betrag: Some(letzter.soll),
                        datum: None,
                    },
                )?;
            }
        }
    }
    Ok(())
}

/// Legt einen Vertrag an, samt Planposten (je nach Wahl). Schon gebuchte Abbuchungen, die dazu
/// passen, werden gleich zugeordnet.
pub fn anlegen(h: &Haushalt, v: &NeuerVertrag, heute: Tag) -> Ergebnis<i64> {
    h.schreibbar()?;
    pruefen(h, v)?;
    let schritt = h.schritt()?;
    let id = schreiben_grunddaten(h, None, v)?;
    kondition_schreiben(h, id, v.kondition_ab.unwrap_or(v.erste_faelligkeit), v)?;
    dokumente_schreiben(h, id, &v.dokumente)?;
    historie(
        h,
        id,
        heute,
        Status::Laeuft,
        "Vertrag angelegt",
        Quelle::Hand,
    )?;
    // Erst prüfen, ob sich der Tilgungsplan rechnen lässt – sonst gäbe es einen Vertrag ohne Termine.
    if let Some(Err(grund)) = laden(h, id)?.tilgungsplan() {
        return Err(grund);
    }
    plan_pflegen(h, id, v.plan)?;
    h.protokollieren(
        Quelle::Hand,
        "vertrag",
        &format!("Vertrag „{}“ angelegt", v.name.trim()),
    )?;
    zahlungen::zuordnen_automatisch(h, None)?;
    zahlungen::abschluss_pruefen(h, heute)?;
    fristen::aufgaben_aktualisieren(h, heute)?;
    schritt.commit()?;
    Ok(id)
}

/// Ändert einen Vertrag. Rate, Zins und Gebühr gelten ab `kondition_ab` (neue Kondition) oder
/// ersetzen ohne Angabe die jüngste Kondition.
pub fn aendern(h: &Haushalt, id: i64, v: &NeuerVertrag, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    pruefen(h, v)?;
    let alt = laden(h, id)?;
    let schritt = h.schritt()?;
    schreiben_grunddaten(h, Some(id), v)?;
    let ab = v.kondition_ab.unwrap_or_else(|| {
        alt.konditionen
            .last()
            .map_or(v.erste_faelligkeit, |k| k.gueltig_ab)
    });
    // Beginnt der Vertrag jetzt früher oder später, wandert die erste Kondition mit.
    if alt.konditionen.len() == 1 && v.kondition_ab.is_none() {
        h.conn.execute(
            "DELETE FROM vertrag_kondition WHERE vertrag_id = ?1",
            params![id],
        )?;
        kondition_schreiben(h, id, v.erste_faelligkeit, v)?;
    } else {
        kondition_schreiben(h, id, ab, v)?;
    }
    dokumente_schreiben(h, id, &v.dokumente)?;
    if let Some(Err(grund)) = laden(h, id)?.tilgungsplan() {
        return Err(grund);
    }
    plan_pflegen(h, id, v.plan)?;
    h.protokollieren(
        Quelle::Hand,
        "vertrag",
        &format!("Vertrag „{}“ geändert", v.name.trim()),
    )?;
    zahlungen::faelligkeiten_neu(h, id)?;
    zahlungen::zuordnen_automatisch(h, None)?;
    zahlungen::abschluss_pruefen(h, heute)?;
    fristen::aufgaben_aktualisieren(h, heute)?;
    schritt.commit()
}

/// Entfernt eine spätere Kondition (die erste bleibt immer).
pub fn kondition_loeschen(h: &Haushalt, kondition_id: i64, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let vertrag: Option<i64> = h
        .conn
        .query_row(
            "SELECT vertrag_id FROM vertrag_kondition WHERE id = ?1",
            params![kondition_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(vertrag) = vertrag else {
        return Ok(());
    };
    let v = laden(h, vertrag)?;
    if v.konditionen.first().is_some_and(|k| k.id == kondition_id) {
        return Err(Fehler::Ungueltig(
            "Die erste Kondition gehört zum Vertrag und bleibt. Sie lässt sich über „Bearbeiten“ ändern.".into(),
        ));
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "DELETE FROM vertrag_kondition WHERE id = ?1",
        params![kondition_id],
    )?;
    if v.planposten_eigen {
        plan_pflegen(h, vertrag, PlanWahl::Neu)?;
    }
    fristen::aufgaben_aktualisieren(h, heute)?;
    schritt.commit()
}

/// Neue Kondition ab einem Tag (z. B. nach einer hingenommenen Preiserhöhung): Rate ändert sich,
/// Zins und Gebühr bleiben. Der Planposten des Vertrags bekommt den neuen Betrag ab diesem Tag.
pub fn rate_aendern_ab(h: &Haushalt, id: i64, ab: Tag, rate: Cent, quelle: Quelle) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = laden(h, id)?;
    let bisher = v.kondition_am(ab).clone();
    h.conn.execute(
        "INSERT INTO vertrag_kondition(vertrag_id, gueltig_ab, rate_cent, zins_tausendstel, gebuehr_cent,
                                       bindung_bis, fundstelle)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(vertrag_id, gueltig_ab) DO UPDATE SET rate_cent = excluded.rate_cent",
        params![
            id,
            datum::iso(ab),
            rate.als_cent(),
            bisher.zins,
            bisher.gebuehr.als_cent(),
            bisher.bindung_bis.map(datum::iso),
            bisher.fundstelle
        ],
    )?;
    // Spätere Konditionen mit dem alten Betrag gibt es nach einer Preiserhöhung nicht; falls doch,
    // bleiben sie, wie sie eingetragen wurden.
    if let Some(posten) = v.planposten_id {
        plan::betrag_aendern_ab(h, posten, ab, rate)?;
    }
    h.protokollieren(
        quelle,
        "vertrag",
        &format!(
            "„{}“: ab {} gilt {} statt {}",
            v.name,
            datum::anzeigen(ab),
            rate.anzeigen(),
            bisher.rate.anzeigen()
        ),
    )
}

/// Speichert die Gruppe eines Vertrags (`None` oder die zur Art passende = passend zur Art).
pub fn gruppe_setzen(h: &Haushalt, id: i64, g: Option<gruppe::Gruppe>) -> Ergebnis<()> {
    h.schreibbar()?;
    let art: String = h
        .conn
        .query_row("SELECT art FROM vertrag WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diesen Vertrag gibt es nicht mehr.".into()))?;
    let g = gruppe::Gruppe::zum_speichern(Art::lesen(&art), g);
    h.conn.execute(
        "UPDATE vertrag SET gruppe = ?2 WHERE id = ?1",
        params![id, g.map(gruppe::Gruppe::kennung)],
    )?;
    Ok(())
}

/// Schritt 7 · V: Ein neu angelegter Vertrag mit einer Kondition hatte bis `ab` eine andere Rate
/// (z. B. Miete vor einer Erhöhung, erkannt in den zugeordneten Buchungen): Die erste Kondition
/// bekommt `vorher`, ab `ab` gilt die bisherige Rate. Der eigene Planposten folgt. Verträge mit
/// Tilgung und solche mit mehreren Konditionen bleiben unverändert.
pub fn rate_vorher_setzen(h: &Haushalt, id: i64, vorher: Cent, ab: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = laden(h, id)?;
    let [k] = v.konditionen.as_slice() else {
        return Ok(());
    };
    if v.art.mit_tilgung() || ab <= k.gueltig_ab || vorher == k.rate || vorher.ist_negativ() {
        return Ok(());
    }
    let schritt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO vertrag_kondition(vertrag_id, gueltig_ab, rate_cent, zins_tausendstel, gebuehr_cent,
                                       bindung_bis, fundstelle)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            datum::iso(ab),
            k.rate.als_cent(),
            k.zins,
            k.gebuehr.als_cent(),
            k.bindung_bis.map(datum::iso),
            k.fundstelle
        ],
    )?;
    h.conn.execute(
        "UPDATE vertrag_kondition SET rate_cent = ?2 WHERE id = ?1",
        params![k.id, vorher.als_cent()],
    )?;
    if v.planposten_eigen {
        plan_pflegen(h, id, PlanWahl::Neu)?;
    }
    zahlungen::faelligkeiten_neu(h, id)?;
    schritt.commit()
}

/// Setzt den Status von Hand: gekündigt zum Tag, abgezahlt/beendet am Tag oder wieder laufend.
pub fn status_setzen(
    h: &Haushalt,
    id: i64,
    status: Status,
    zum: Option<Tag>,
    heute: Tag,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = laden(h, id)?;
    if status != Status::Laeuft && zum.is_none() {
        return Err(Fehler::Ungueltig(
            "Bitte das Datum angeben, zu dem der Vertrag endet.".into(),
        ));
    }
    let schritt = h.schritt()?;
    status_schreiben(h, &v, status, zum, heute, Quelle::Hand)?;
    fristen::aufgaben_aktualisieren(h, heute)?;
    schritt.commit()
}

pub(crate) fn status_schreiben(
    h: &Haushalt,
    v: &Vertrag,
    status: Status,
    zum: Option<Tag>,
    heute: Tag,
    quelle: Quelle,
) -> Ergebnis<()> {
    let zum = zum.filter(|_| status != Status::Laeuft);
    h.conn.execute(
        "UPDATE vertrag SET status = ?2, beendet_zum = ?3 WHERE id = ?1",
        params![v.id, status.als_text(), zum.map(datum::iso)],
    )?;
    let text = match (status, zum) {
        (Status::Laeuft, _) => "Läuft wieder".to_string(),
        (Status::Gekuendigt, Some(z)) => format!("Gekündigt zum {}", datum::anzeigen(z)),
        (Status::Abgezahlt, Some(z)) if v.art.mit_tilgung() => {
            format!("Abgezahlt am {}", datum::anzeigen(z))
        }
        (Status::Abgezahlt, Some(z)) => format!("Beendet am {}", datum::anzeigen(z)),
        _ => "Beendet".to_string(),
    };
    historie(h, v.id, heute, status, &text, quelle)?;
    h.protokollieren(quelle, "vertrag", &format!("„{}“: {text}", v.name))?;
    // Der eigene Planposten endet mit dem Vertrag (oder läuft wieder ohne Ende).
    let neu = laden(h, v.id)?;
    if let Some(posten) = neu.planposten_id.filter(|_| neu.planposten_eigen) {
        let mut angaben = plan::posten_laden(h, posten)?.angaben;
        let bis = neu.ende().map(|e| e.max(angaben.ab));
        if angaben.bis != bis {
            angaben.bis = bis;
            plan::posten_aendern(h, posten, &angaben)?;
        }
    }
    Ok(())
}

/// Löscht einen Vertrag samt Konditionen, Zuordnungen und eigenem Planposten. Buchungen bleiben.
pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = laden(h, id)?;
    let schritt = h.schritt()?;
    for a in aufgaben::offene(h)? {
        let gehoert = a
            .bezug
            .as_ref()
            .is_some_and(|b| b.art == "vertrag" && b.id == id);
        if gehoert && a.art.starts_with("vertraege.") {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    h.conn.execute(
        "UPDATE waechter_hinweis SET vertrag_id = NULL WHERE vertrag_id = ?1",
        params![id],
    )?;
    h.conn.execute(
        "UPDATE forderung SET vertrag_id = NULL WHERE vertrag_id = ?1",
        params![id],
    )?;
    for tabelle in [
        "vertrag_kondition",
        "vertrag_status",
        "vertrag_dokument",
        "vertrag_zahlung",
        "vertrag_frist",
        "vertrag_frei",
    ] {
        h.conn.execute(
            &format!("DELETE FROM {tabelle} WHERE vertrag_id = ?1"),
            params![id],
        )?;
    }
    h.conn
        .execute("DELETE FROM vertrag WHERE id = ?1", params![id])?;
    if let Some(posten) = v.planposten_id.filter(|_| v.planposten_eigen) {
        plan::posten_loeschen(h, posten)?;
    }
    h.protokollieren(
        Quelle::Hand,
        "vertrag",
        &format!("Vertrag „{}“ gelöscht", v.name),
    )?;
    schritt.commit()
}

/// Räumt auf, was an entfernten Buchungen hing (z. B. entfallene Vormerkungen).
fn verwaistes_entfernen(h: &Haushalt) -> Ergebnis<()> {
    for tabelle in ["vertrag_zahlung", "forderung_eingang", "waechter_hinweis"] {
        h.conn.execute(
            &format!("DELETE FROM {tabelle} WHERE umsatz_id NOT IN (SELECT id FROM umsatz)"),
            [],
        )?;
    }
    Ok(())
}

/// Alles, was nach neuen Buchungen zu tun ist, mit festem „heute“ (auch für Tests):
/// Eingänge auf Forderungen, Vertrag ↔ Abbuchung, Wächter, Schlussraten, Fristen.
/// Mehrfach aufrufbar: Dieselbe Buchung wird nie zweimal gezählt oder gemeldet.
pub fn abgleichen(h: &Haushalt, neue_umsaetze: &[i64], heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let schritt = h.schritt()?;
    verwaistes_entfernen(h)?;
    forderungen::eingaenge_zuordnen(h, Some(neue_umsaetze))?;
    zahlungen::zuordnen_automatisch(h, Some(neue_umsaetze))?;
    crate::waechter::pruefen(h, neue_umsaetze, heute)?;
    zahlungen::abschluss_pruefen(h, heute)?;
    fristen::aufgaben_aktualisieren(h, heute)?;
    schritt.commit()
}

/// Wie [`abgleichen`], aber für alle Buchungen – nach größeren Änderungen und in Tests.
pub fn alles_abgleichen(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    let ids: Vec<i64> = buchungen(h, None)?.iter().map(|b| b.id).collect();
    abgleichen(h, &ids, heute)
}

/// Wird nach jedem Buchen neuer Umsätze aufgerufen (siehe `buchungen::nach_dem_buchen`).
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    if neue_umsaetze.is_empty() {
        return Ok(());
    }
    abgleichen(h, neue_umsaetze, plan::heute(h))
}

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "vertraege.…" oder "waechter.…").
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    if aufgabe.art.starts_with("waechter.") {
        return crate::waechter::aufgabe_beantwortet(h, aufgabe, antwort);
    }
    if aufgabe.art == AUFGABE_RATE_FREI
        && let (Some(b), Some(antwort)) = (&aufgabe.bezug, antwort)
    {
        return zahlungen::frei_entscheiden(h, b.id, antwort, plan::heute(h));
    }
    // Fristen und Dokument-Rückfragen brauchen keinen weiteren Schritt: Die Aufgabe ist erledigt,
    // den Entwurf einer Kündigung gibt es jederzeit beim Vertrag.
    Ok(())
}

fn dokument_schluessel(dokument_id: i64) -> String {
    format!("{AUFGABE_DOKUMENT}:{dokument_id}")
}

/// Ein Dokument wurde im Eingang mit dieser Art abgelegt (z. B. „kassenbon“, „vertrag“).
/// Rückgabe: ein Satz für die Oberfläche, wenn daraus etwas entstanden ist. Mehrfach aufrufbar,
/// ohne etwas doppelt anzulegen.
///
/// Bei „vertrag“ fragt das Programm, ob daraus ein Vertrag angelegt werden soll. Angelegt wird er
/// im Bereich Verträge – Rate, Laufzeit und Fristen liest das Programm nicht still aus dem Text.
pub fn dokument_abgelegt(h: &Haushalt, dokument_id: i64, art: &str) -> Ergebnis<Option<String>> {
    if art != "vertrag" || h.ist_nur_lesend() {
        return Ok(None);
    }
    let schon_verknuepft: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM vertrag_dokument WHERE dokument_id = ?1)",
        params![dokument_id],
        |r| r.get(0),
    )?;
    if schon_verknuepft {
        return Ok(None);
    }
    let name: Option<String> = h
        .conn
        .query_row(
            "SELECT dateiname FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(name) = name else {
        return Ok(None);
    };
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &dokument_schluessel(dokument_id),
            art: AUFGABE_DOKUMENT,
            titel: &format!("Vertrag aus „{name}“ anlegen?"),
            text: "Das Dokument ist als Vertrag abgelegt. Im Bereich Verträge lässt sich daraus ein Vertrag mit Rate, Laufzeit und Fristen anlegen; das Dokument wird verknüpft.",
            wichtig: false,
            faellig: None,
            bezug: Some(Bezug {
                art: "dokument".into(),
                id: dokument_id,
            }),
            antworten: vec![Antwort {
                kennung: "kein_vertrag".into(),
                text: "Nur ablegen".into(),
            }],
        },
        false,
    )?;
    Ok(Some(
        "Als Vertrag abgelegt. Unter Verträge lässt er sich mit Rate und Fristen anlegen.".into(),
    ))
}

/// Dokumente der Art „vertrag“, die noch auf einen Vertrag warten: (Dokument, Dateiname).
pub fn wartende_dokumente(h: &Haushalt) -> Ergebnis<Vec<(i64, String)>> {
    let mut liste = Vec::new();
    for a in aufgaben::offene(h)? {
        if a.art != AUFGABE_DOKUMENT {
            continue;
        }
        let Some(b) = a.bezug else { continue };
        let name: Option<String> = h
            .conn
            .query_row(
                "SELECT dateiname FROM dokument WHERE id = ?1",
                params![b.id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(name) = name {
            liste.push((b.id, name));
        }
    }
    Ok(liste)
}

/// Eine Buchung mit allem, was Verträge und Wächter von ihr brauchen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Buchung {
    pub id: i64,
    pub konto_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub gegenpartei: String,
    pub zweck: String,
    pub mandat: String,
    pub glaeubiger: String,
    pub iban: String,
    pub vorgemerkt: bool,
    /// Zwischen eigenen Konten – nie eine Vertragszahlung, nie ein Fall für den Wächter.
    pub umbuchung: bool,
}

impl Buchung {
    /// Gegenpartei und Verwendungszweck klein geschrieben, zum Suchen.
    pub fn text(&self) -> String {
        format!("{} {}", self.gegenpartei, self.zweck).to_lowercase()
    }
}

/// Buchungen laden: alle oder nur die genannten.
pub(crate) fn buchungen(h: &Haushalt, nur: Option<&[i64]>) -> Ergebnis<Vec<Buchung>> {
    let mut stmt = h.conn.prepare(
        "SELECT u.id, u.konto_id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck,
                COALESCE(u.mandatsreferenz, ''), COALESCE(u.glaeubiger_id, ''), COALESCE(u.gegen_iban, ''),
                u.stufe = 'vorgemerkt',
                u.gegenbuchung_id IS NOT NULL
                  OR EXISTS(SELECT 1 FROM kategorie k WHERE k.id = u.kategorie_id AND k.kennung = 'umbuchung')
         FROM umsatz u ORDER BY u.datum, u.id",
    )?;
    let liste: Vec<Buchung> = stmt
        .query_map([], |r| {
            Ok(Buchung {
                id: r.get(0)?,
                konto_id: r.get(1)?,
                datum: datum::lesen(&r.get::<_, String>(2)?).unwrap_or(Tag::MIN),
                betrag: Cent::new(r.get(3)?),
                gegenpartei: r.get(4)?,
                zweck: r.get(5)?,
                mandat: r.get::<_, String>(6)?.trim().to_string(),
                glaeubiger: r.get::<_, String>(7)?.trim().to_string(),
                iban: r.get::<_, String>(8)?.trim().to_string(),
                vorgemerkt: r.get(9)?,
                umbuchung: r.get(10)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(match nur {
        Some(ids) => liste.into_iter().filter(|b| ids.contains(&b.id)).collect(),
        None => liste,
    })
}
