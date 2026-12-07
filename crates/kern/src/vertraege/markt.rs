//! T2 · Markt: Konditionen und Angebote mit Quelle, Abrufdatum und Gültigkeit.
//!
//! Alles wird **von Hand** eingetragen – mit einer Ausnahme (Schritt 9 · K): Durchschnittszinsen
//! der Deutschen Bundesbank holt [`super::zinsstatistik`] auf Wunsch aus deren öffentlicher
//! Statistik; sie tragen ihre Reihe ([`Kondition::bundesbank`]). Eine Kondition
//! ohne Quelle gibt es nicht; nach „gültig bis“ ist sie **veraltet** und wird nicht mehr
//! verglichen. Fehlt bei einem Tarif der Beitrag, steht „Angebot erforderlich“ da – geschätzt
//! wird nie.
//!
//! Optional schlägt die KI aus einem eingefügten Text die Felder vor ([`aus_text_lesen`]).
//! Zahlen (Zins, Betrag, Laufzeit, Datum) werden nur übernommen, wenn sie wörtlich im Text
//! stehen; gespeichert wird erst, wenn der Mensch das Formular bestätigt.

use super::ansicht::{betrag_wenn, zahl_wenn};
use super::{Art, tilgung};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::ki::dokumentart::{betraege_im_text, betrag_aus_antwort, datum_im_text};
use crate::ki::protokoll::{self, Auftrag};
use crate::ki::schwaerzen::{self, Fallback};
use crate::plan::Rhythmus;
use crate::plan::blatt::tag_lesen;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::Duration;

/// Kennung des KI-Auftrags „Marktkondition aus Text lesen“ im Protokoll.
pub const KI_AKTION: &str = "markt_lesen";
pub const EINSTELLUNG_BALD_TAGE: &str = "markt.bald_tage";

/// So viele Zeichen des eingefügten Textes gehen höchstens an die KI.
const HOECHSTENS_ZEICHEN: usize = 6000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarktArt {
    Kredit,
    Tarif,
}

impl MarktArt {
    pub fn als_text(self) -> &'static str {
        match self {
            MarktArt::Kredit => "kredit",
            MarktArt::Tarif => "tarif",
        }
    }

    fn lesen(text: &str) -> MarktArt {
        match text {
            "tarif" => MarktArt::Tarif,
            _ => MarktArt::Kredit,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeueKondition {
    pub art: MarktArt,
    /// Tarif: die Versicherung, zu der das Angebot gehört.
    pub vertrag_id: Option<i64>,
    pub anbieter: String,
    pub bezeichnung: String,
    /// Tausendstel Prozent im Jahr.
    pub zins_effektiv: Option<i64>,
    pub zins_nominal: Option<i64>,
    pub laufzeit_von: Option<i64>,
    pub laufzeit_bis: Option<i64>,
    pub betrag_von: Option<Cent>,
    pub betrag_bis: Option<Cent>,
    /// Beitrag je Zahlung; `None` = „Angebot erforderlich“.
    pub beitrag: Option<Cent>,
    pub rhythmus: Rhythmus,
    pub leistung: String,
    pub selbstbehalt: Option<Cent>,
    pub ausschluesse: String,
    pub kuendigungsfrist: String,
    pub vergleichbar: bool,
    pub wechselkosten: Cent,
    pub quelle: String,
    pub quelle_adresse: String,
    pub abgerufen: Tag,
    pub gueltig_bis: Tag,
    pub notiz: String,
}

impl NeueKondition {
    /// Ausgangspunkt mit Beleg; die übrigen Felder nach Bedarf überschreiben.
    pub fn mit_beleg(art: MarktArt, quelle: &str, abgerufen: Tag, gueltig_bis: Tag) -> Self {
        NeueKondition {
            art,
            vertrag_id: None,
            anbieter: String::new(),
            bezeichnung: String::new(),
            zins_effektiv: None,
            zins_nominal: None,
            laufzeit_von: None,
            laufzeit_bis: None,
            betrag_von: None,
            betrag_bis: None,
            beitrag: None,
            rhythmus: Rhythmus::Jaehrlich,
            leistung: String::new(),
            selbstbehalt: None,
            ausschluesse: String::new(),
            kuendigungsfrist: String::new(),
            vergleichbar: false,
            wechselkosten: Cent::NULL,
            quelle: quelle.into(),
            quelle_adresse: String::new(),
            abgerufen,
            gueltig_bis,
            notiz: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kondition {
    pub id: i64,
    pub angaben: NeueKondition,
    /// Schritt 9 · K: Aus der Zinsstatistik der Bundesbank abgerufen (`None` = von Hand).
    pub bundesbank: Option<super::zinsstatistik::Herkunft>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gueltigkeit {
    Gueltig,
    /// Gilt noch, läuft aber in den nächsten Tagen ab (Einstellung `markt.bald_tage`).
    LaeuftBaldAb,
    /// „Gültig bis“ ist vorbei: kein Vergleich mehr.
    Veraltet,
}

impl Kondition {
    /// Gilt die Kondition an diesem Tag noch? Der Tag „gültig bis“ zählt mit.
    pub fn im_vergleich(&self, heute: Tag) -> bool {
        self.angaben.gueltig_bis >= heute
    }

    pub fn gueltigkeit(&self, heute: Tag, bald_tage: i64) -> Gueltigkeit {
        if !self.im_vergleich(heute) {
            Gueltigkeit::Veraltet
        } else if self.angaben.gueltig_bis <= heute + Duration::days(bald_tage) {
            Gueltigkeit::LaeuftBaldAb
        } else {
            Gueltigkeit::Gueltig
        }
    }

    /// Beitrag auf ein Jahr: Beitrag je Zahlung × Zahlungen im Jahr. Ohne Beitrag gibt es keinen.
    pub fn jahresbeitrag(&self) -> Option<Cent> {
        let zahlungen = zahlungen_im_jahr(self.angaben.rhythmus);
        self.angaben
            .beitrag
            .map(|b| Cent::new(b.als_cent() * zahlungen))
    }

    /// Zins, mit dem ein Vergleich rechnet: der Sollzins, wenn er bekannt ist; sonst der
    /// effektive Jahreszins (vorsichtig, er ist bei gleichen Kosten nie niedriger).
    /// Der Wahrheitswert sagt, ob es der Sollzins ist.
    pub fn rechenzins(&self) -> Option<(i64, bool)> {
        match (self.angaben.zins_nominal, self.angaben.zins_effektiv) {
            (Some(n), _) => Some((n, true)),
            (None, Some(e)) => Some((e, false)),
            _ => None,
        }
    }

    /// „Onlinebank Beispiel · Ratenkredit“
    pub fn titel(&self) -> String {
        match (
            self.angaben.anbieter.trim(),
            self.angaben.bezeichnung.trim(),
        ) {
            ("", "") => match self.angaben.art {
                MarktArt::Kredit => "Kredit am Markt".into(),
                MarktArt::Tarif => "Angebot".into(),
            },
            (a, "") => a.into(),
            ("", b) => b.into(),
            (a, b) => format!("{a} · {b}"),
        }
    }

    /// „Quelle: Bundesbank-Zinsstatistik · abgerufen 12.11.2026 · gültig bis 31.12.2026“
    pub fn beleg(&self) -> String {
        format!(
            "Quelle: {} · abgerufen {} · gültig bis {}",
            self.angaben.quelle,
            datum::anzeigen(self.angaben.abgerufen),
            datum::anzeigen(self.angaben.gueltig_bis)
        )
    }
}

/// Zahlungen im Jahr für einen Rhythmus (12 bei monatlich, 1 bei jährlich).
pub fn zahlungen_im_jahr(rhythmus: Rhythmus) -> i64 {
    rhythmus.monate().map_or(1, |m| 12 / m as i64)
}

/// Ab wie vielen Tagen vor Ablauf eine Kondition als „läuft bald ab“ gilt.
pub fn bald_tage(h: &Haushalt) -> Ergebnis<i64> {
    Ok(einstellungen::lesen(h, EINSTELLUNG_BALD_TAGE)?
        .trim()
        .parse::<i64>()
        .unwrap_or(14)
        .clamp(0, 365))
}

const SPALTEN: &str = "id, art, vertrag_id, anbieter, bezeichnung, zins_effektiv, zins_nominal,
    laufzeit_von_monate, laufzeit_bis_monate, betrag_von_cent, betrag_bis_cent, beitrag_cent, rhythmus,
    leistung, selbstbehalt_cent, ausschluesse, kuendigungsfrist, vergleichbar, wechselkosten_cent,
    quelle, quelle_adresse, abgerufen, gueltig_bis, notiz, reihe, reihe_art, reihe_bindung, reihe_stand";

fn aus_zeile(r: &rusqlite::Row) -> rusqlite::Result<Kondition> {
    let tag = |text: String| datum::lesen(&text).unwrap_or(Tag::MIN);
    let cent = |wert: Option<i64>| wert.map(Cent::new);
    Ok(Kondition {
        id: r.get(0)?,
        angaben: NeueKondition {
            art: MarktArt::lesen(&r.get::<_, String>(1)?),
            vertrag_id: r.get(2)?,
            anbieter: r.get(3)?,
            bezeichnung: r.get(4)?,
            zins_effektiv: r.get(5)?,
            zins_nominal: r.get(6)?,
            laufzeit_von: r.get(7)?,
            laufzeit_bis: r.get(8)?,
            betrag_von: cent(r.get(9)?),
            betrag_bis: cent(r.get(10)?),
            beitrag: cent(r.get(11)?),
            rhythmus: super::rhythmus_lesen(&r.get::<_, String>(12)?),
            leistung: r.get(13)?,
            selbstbehalt: cent(r.get(14)?),
            ausschluesse: r.get(15)?,
            kuendigungsfrist: r.get(16)?,
            vergleichbar: r.get(17)?,
            wechselkosten: Cent::new(r.get(18)?),
            quelle: r.get(19)?,
            quelle_adresse: r.get(20)?,
            abgerufen: tag(r.get(21)?),
            gueltig_bis: tag(r.get(22)?),
            notiz: r.get(23)?,
        },
        bundesbank: super::zinsstatistik::Herkunft::lesen(
            r.get::<_, Option<String>>(24)?,
            r.get::<_, Option<String>>(25)?,
            r.get::<_, Option<String>>(26)?,
            r.get::<_, Option<String>>(27)?,
        ),
    })
}

/// Alle Konditionen: zuerst die, die am längsten gelten.
pub fn alle(h: &Haushalt) -> Ergebnis<Vec<Kondition>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {SPALTEN} FROM markt_kondition ORDER BY gueltig_bis DESC, id"
    ))?;
    let liste = stmt
        .query_map([], aus_zeile)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

pub fn laden(h: &Haushalt, id: i64) -> Ergebnis<Kondition> {
    h.conn
        .query_row(
            &format!("SELECT {SPALTEN} FROM markt_kondition WHERE id = ?1"),
            params![id],
            aus_zeile,
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diese Marktkondition gibt es nicht mehr.".into()))
}

fn pruefen(h: &Haushalt, k: &NeueKondition, heute: Tag) -> Ergebnis<()> {
    let ungueltig = |text: &str| Err(Fehler::Ungueltig(text.into()));
    if k.quelle.trim().is_empty() {
        return ungueltig(
            "Bitte die Quelle nennen (z. B. „Bundesbank-Zinsstatistik“ oder „Angebot per Brief“). Ohne Quelle wird nichts verglichen.",
        );
    }
    if k.abgerufen > heute {
        return ungueltig("Das Abrufdatum liegt in der Zukunft.");
    }
    if k.gueltig_bis < k.abgerufen {
        return ungueltig("„Gültig bis“ liegt vor dem Abrufdatum.");
    }
    match k.art {
        MarktArt::Kredit => {
            if k.zins_effektiv.is_none() && k.zins_nominal.is_none() {
                return ungueltig(
                    "Bitte den effektiven Jahreszins oder den Sollzins eintragen – einer von beiden genügt.",
                );
            }
            if let (Some(von), Some(bis)) = (k.laufzeit_von, k.laufzeit_bis)
                && von > bis
            {
                return ungueltig("Die kürzeste Laufzeit ist länger als die längste.");
            }
            if k.laufzeit_von.is_some_and(|m| m < 1) || k.laufzeit_bis.is_some_and(|m| m < 1) {
                return ungueltig("Die Laufzeit muss mindestens einen Monat betragen.");
            }
            if let (Some(von), Some(bis)) = (k.betrag_von, k.betrag_bis)
                && von > bis
            {
                return ungueltig("Der kleinste Betrag ist größer als der größte.");
            }
        }
        MarktArt::Tarif => {
            if k.anbieter.trim().is_empty() {
                return ungueltig("Bitte den Anbieter des Angebots nennen.");
            }
            if k.rhythmus == Rhythmus::Einmalig {
                return ungueltig(
                    "Ein Beitrag wird monatlich, viertel-, halbjährlich oder jährlich gezahlt.",
                );
            }
            if let Some(id) = k.vertrag_id {
                let art: Option<String> = h
                    .conn
                    .query_row("SELECT art FROM vertrag WHERE id = ?1", params![id], |r| {
                        r.get(0)
                    })
                    .optional()?;
                if art.as_deref() != Some(Art::Versicherung.als_text()) {
                    return ungueltig("Ein Angebot gehört zu einer Versicherung.");
                }
            }
            if k.vergleichbar && k.beitrag.is_none() {
                return ungueltig(
                    "Ohne Beitrag lässt sich nichts vergleichen. Bitte erst den Beitrag aus dem Angebot eintragen.",
                );
            }
        }
    }
    Ok(())
}

/// Legt eine Kondition an (ohne `id`) oder ändert sie.
pub fn speichern(h: &Haushalt, id: Option<i64>, k: &NeueKondition, heute: Tag) -> Ergebnis<i64> {
    h.schreibbar()?;
    pruefen(h, k, heute)?;
    let kredit = k.art == MarktArt::Kredit;
    let cent = |b: Option<Cent>| b.map(Cent::als_cent);
    let werte = params![
        id,
        k.art.als_text(),
        if kredit { None } else { k.vertrag_id },
        k.anbieter.trim(),
        k.bezeichnung.trim(),
        k.zins_effektiv.filter(|_| kredit),
        k.zins_nominal.filter(|_| kredit),
        k.laufzeit_von.filter(|_| kredit),
        k.laufzeit_bis.filter(|_| kredit),
        cent(k.betrag_von.filter(|_| kredit)),
        cent(k.betrag_bis.filter(|_| kredit)),
        cent(k.beitrag.filter(|_| !kredit)),
        if kredit {
            Rhythmus::Jaehrlich.als_text()
        } else {
            k.rhythmus.als_text()
        },
        k.leistung.trim(),
        cent(k.selbstbehalt.filter(|_| !kredit)),
        k.ausschluesse.trim(),
        k.kuendigungsfrist.trim(),
        k.vergleichbar && !kredit,
        if kredit {
            0
        } else {
            k.wechselkosten.als_cent()
        },
        k.quelle.trim(),
        k.quelle_adresse.trim(),
        datum::iso(k.abgerufen),
        datum::iso(k.gueltig_bis),
        k.notiz.trim(),
    ];
    let schritt = h.schritt()?;
    let id = match id {
        Some(nummer) => {
            let geaendert = h.conn.execute(
                "UPDATE markt_kondition SET art = ?2, vertrag_id = ?3, anbieter = ?4, bezeichnung = ?5,
                    zins_effektiv = ?6, zins_nominal = ?7, laufzeit_von_monate = ?8, laufzeit_bis_monate = ?9,
                    betrag_von_cent = ?10, betrag_bis_cent = ?11, beitrag_cent = ?12, rhythmus = ?13,
                    leistung = ?14, selbstbehalt_cent = ?15, ausschluesse = ?16, kuendigungsfrist = ?17,
                    vergleichbar = ?18, wechselkosten_cent = ?19, quelle = ?20, quelle_adresse = ?21,
                    abgerufen = ?22, gueltig_bis = ?23, notiz = ?24
                 WHERE id = ?1",
                werte,
            )?;
            if geaendert == 0 {
                return Err(Fehler::Ungueltig(
                    "Diese Marktkondition gibt es nicht mehr.".into(),
                ));
            }
            nummer
        }
        None => {
            h.conn.execute(
                "INSERT INTO markt_kondition(id, art, vertrag_id, anbieter, bezeichnung, zins_effektiv,
                    zins_nominal, laufzeit_von_monate, laufzeit_bis_monate, betrag_von_cent, betrag_bis_cent,
                    beitrag_cent, rhythmus, leistung, selbstbehalt_cent, ausschluesse, kuendigungsfrist,
                    vergleichbar, wechselkosten_cent, quelle, quelle_adresse, abgerufen, gueltig_bis, notiz)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
                    ?19, ?20, ?21, ?22, ?23, ?24)",
                werte,
            )?;
            h.conn.last_insert_rowid()
        }
    };
    schritt.commit()?;
    Ok(id)
}

pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn
        .execute("DELETE FROM markt_kondition WHERE id = ?1", params![id])?;
    Ok(())
}

/// Der Mensch bestätigt (oder widerruft), dass die Leistung eines Angebots vergleichbar ist.
pub fn vergleichbar_setzen(h: &Haushalt, id: i64, vergleichbar: bool) -> Ergebnis<()> {
    h.schreibbar()?;
    let k = laden(h, id)?;
    if k.angaben.art != MarktArt::Tarif {
        return Err(Fehler::Ungueltig(
            "„Vergleichbar“ gibt es nur bei Angeboten zu Versicherungen.".into(),
        ));
    }
    if vergleichbar && k.angaben.beitrag.is_none() {
        return Err(Fehler::Ungueltig(
            "Ohne Beitrag lässt sich nichts vergleichen. Bitte erst den Beitrag aus dem Angebot eintragen.".into(),
        ));
    }
    h.conn.execute(
        "UPDATE markt_kondition SET vergleichbar = ?2 WHERE id = ?1",
        params![id, vergleichbar],
    )?;
    Ok(())
}

// ── Formular ────────────────────────────────────────────────────────────────────────────────

/// Eine Kondition, wie das Formular im Seitenpanel sie zeigt und zurückgibt. Beträge, Zinsen und
/// Daten sind Text in deutscher Schreibweise; gelesen wird hier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarktEingabe {
    /// Leer = neu.
    pub id: Option<i64>,
    pub art: MarktArt,
    pub vertrag_id: Option<i64>,
    pub anbieter: String,
    pub bezeichnung: String,
    /// „3,89“
    pub zins_effektiv: String,
    pub zins_nominal: String,
    /// Monate
    pub laufzeit_von: String,
    pub laufzeit_bis: String,
    pub betrag_von: String,
    pub betrag_bis: String,
    /// Leer = „Angebot erforderlich“.
    pub beitrag: String,
    pub rhythmus: Rhythmus,
    pub leistung: String,
    pub selbstbehalt: String,
    pub ausschluesse: String,
    pub kuendigungsfrist: String,
    pub vergleichbar: bool,
    pub wechselkosten: String,
    pub quelle: String,
    pub quelle_adresse: String,
    /// „12.11.2026“
    pub abgerufen: String,
    pub gueltig_bis: String,
    pub notiz: String,
}

fn zins_wenn(text: &str) -> Ergebnis<Option<i64>> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        tilgung::zins_lesen(text).map(Some)
    }
}

/// „3,89“ aus 3890 – ohne Prozentzeichen, für das Eingabefeld.
fn zins_feld(tausendstel: Option<i64>) -> String {
    tausendstel
        .map(|z| tilgung::zins_text(z).trim_end_matches(" %").to_string())
        .unwrap_or_default()
}

pub fn eingabe_lesen(e: &MarktEingabe) -> Ergebnis<NeueKondition> {
    Ok(NeueKondition {
        art: e.art,
        vertrag_id: e.vertrag_id,
        anbieter: e.anbieter.clone(),
        bezeichnung: e.bezeichnung.clone(),
        zins_effektiv: zins_wenn(&e.zins_effektiv)?,
        zins_nominal: zins_wenn(&e.zins_nominal)?,
        laufzeit_von: zahl_wenn(&e.laufzeit_von, "Laufzeit von")?,
        laufzeit_bis: zahl_wenn(&e.laufzeit_bis, "Laufzeit bis")?,
        betrag_von: betrag_wenn(&e.betrag_von)?,
        betrag_bis: betrag_wenn(&e.betrag_bis)?,
        beitrag: betrag_wenn(&e.beitrag)?,
        rhythmus: e.rhythmus,
        leistung: e.leistung.clone(),
        selbstbehalt: betrag_wenn(&e.selbstbehalt)?,
        ausschluesse: e.ausschluesse.clone(),
        kuendigungsfrist: e.kuendigungsfrist.clone(),
        vergleichbar: e.vergleichbar,
        wechselkosten: betrag_wenn(&e.wechselkosten)?.unwrap_or_default(),
        quelle: e.quelle.clone(),
        quelle_adresse: e.quelle_adresse.clone(),
        abgerufen: tag_lesen(&e.abgerufen, "abgerufen am")?,
        gueltig_bis: tag_lesen(&e.gueltig_bis, "gültig bis")?,
        notiz: e.notiz.clone(),
    })
}

/// Speichert das Formular. Gibt die Nummer der Kondition zurück.
pub fn eingabe_speichern(h: &Haushalt, e: &MarktEingabe, heute: Tag) -> Ergebnis<i64> {
    speichern(h, e.id, &eingabe_lesen(e)?, heute)
}

pub fn eingabe_von(k: &Kondition) -> MarktEingabe {
    let a = &k.angaben;
    let betrag = |b: Option<Cent>| b.map(Cent::zahl).unwrap_or_default();
    let zahl = |z: Option<i64>| z.map(|z| z.to_string()).unwrap_or_default();
    MarktEingabe {
        id: Some(k.id),
        art: a.art,
        vertrag_id: a.vertrag_id,
        anbieter: a.anbieter.clone(),
        bezeichnung: a.bezeichnung.clone(),
        zins_effektiv: zins_feld(a.zins_effektiv),
        zins_nominal: zins_feld(a.zins_nominal),
        laufzeit_von: zahl(a.laufzeit_von),
        laufzeit_bis: zahl(a.laufzeit_bis),
        betrag_von: betrag(a.betrag_von),
        betrag_bis: betrag(a.betrag_bis),
        beitrag: betrag(a.beitrag),
        rhythmus: a.rhythmus,
        leistung: a.leistung.clone(),
        selbstbehalt: betrag(a.selbstbehalt),
        ausschluesse: a.ausschluesse.clone(),
        kuendigungsfrist: a.kuendigungsfrist.clone(),
        vergleichbar: a.vergleichbar,
        wechselkosten: if a.wechselkosten == Cent::NULL {
            String::new()
        } else {
            a.wechselkosten.zahl()
        },
        quelle: a.quelle.clone(),
        quelle_adresse: a.quelle_adresse.clone(),
        abgerufen: datum::anzeigen(a.abgerufen),
        gueltig_bis: datum::anzeigen(a.gueltig_bis),
        notiz: a.notiz.clone(),
    }
}

/// Leeres Formular: abgerufen heute, alles andere trägt der Mensch ein.
pub fn leere_eingabe(art: MarktArt, vertrag_id: Option<i64>, heute: Tag) -> MarktEingabe {
    MarktEingabe {
        id: None,
        art,
        vertrag_id,
        anbieter: String::new(),
        bezeichnung: String::new(),
        zins_effektiv: String::new(),
        zins_nominal: String::new(),
        laufzeit_von: String::new(),
        laufzeit_bis: String::new(),
        betrag_von: String::new(),
        betrag_bis: String::new(),
        beitrag: String::new(),
        rhythmus: Rhythmus::Jaehrlich,
        leistung: String::new(),
        selbstbehalt: String::new(),
        ausschluesse: String::new(),
        kuendigungsfrist: String::new(),
        vergleichbar: false,
        wechselkosten: String::new(),
        quelle: String::new(),
        quelle_adresse: String::new(),
        abgerufen: datum::anzeigen(heute),
        gueltig_bis: String::new(),
        notiz: String::new(),
    }
}

// ── Aus Text lesen (KI, optional) ───────────────────────────────────────────────────────────

/// Vorschlag der KI für das Formular. Gespeichert ist damit nichts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gelesen {
    pub eingabe: MarktEingabe,
    /// Was übernommen wurde und was nicht – in Sätzen.
    pub hinweise: Vec<String>,
}

/// Ist die KI eingeschaltet und bereit? Ohne sie geht alles von Hand.
pub fn ki_bereit(h: &Haushalt) -> Ergebnis<bool> {
    Ok(!h.ist_nur_lesend() && protokoll::anbindung(h)?.bereit())
}

fn anweisung(art: MarktArt) -> String {
    let felder = match art {
        MarktArt::Kredit => {
            "{\"anbieter\": null, \"bezeichnung\": null, \"zins_effektiv\": null, \"zins_nominal\": null, \
             \"laufzeit_von_monate\": null, \"laufzeit_bis_monate\": null, \"betrag_von\": null, \
             \"betrag_bis\": null, \"gueltig_bis\": null}. \
             Zinsen sind Prozent im Jahr, genau so geschrieben wie im Text (z. B. \"3,89\"). \
             Laufzeiten nur, wenn sie im Text in Monaten stehen."
        }
        MarktArt::Tarif => {
            "{\"anbieter\": null, \"bezeichnung\": null, \"beitrag\": null, \"rhythmus\": null, \
             \"leistung\": null, \"selbstbehalt\": null, \"ausschluesse\": null, \
             \"kuendigungsfrist\": null, \"gueltig_bis\": null}. \
             \"rhythmus\" ist \"monatlich\", \"vierteljaehrlich\", \"halbjaehrlich\" oder \"jaehrlich\" – \
             der Zeitraum, für den der genannte Beitrag gilt. \"leistung\", \"ausschluesse\" und \
             \"kuendigungsfrist\" sind kurze Stichworte aus dem Text."
        }
    };
    format!(
        "Du hilfst einem privaten Haushaltsbuch, ein Angebot oder eine Zinsangabe aus einem Text in \
         ein Formular zu übertragen. {} Antworte ausschließlich mit einem JSON-Objekt dieser Form: {felder} \
         Beträge und Zinsen als Text genau so, wie sie im Text stehen; \"gueltig_bis\" als JJJJ-MM-TT. \
         Was nicht ausdrücklich im Text steht, bleibt null. Rechne nichts um und erfinde nichts.",
        crate::ki::INHALT_REGEL
    )
}

/// Steht diese Zahl wörtlich im Text – nicht als Teil einer längeren Zahl?
/// Punkt und Komma gelten als dasselbe Trennzeichen.
pub(crate) fn zahl_im_text(text: &str, zahl: &str) -> bool {
    let gleich = |s: &str| -> Vec<char> { s.trim().replace('.', ",").chars().collect() };
    let heu = gleich(text);
    let nadel = gleich(zahl);
    if nadel.is_empty() || !nadel.iter().all(|c| c.is_ascii_digit() || *c == ',') {
        return false;
    }
    let ziffer = |c: Option<&char>| c.is_some_and(char::is_ascii_digit);
    (0..heu.len().saturating_sub(nadel.len() - 1)).any(|i| {
        if heu[i..i + nadel.len()] != nadel[..] {
            return false;
        }
        let davor = i.checked_sub(1).map(|j| &heu[j]);
        // „13,89“ ist nicht „3,89“; „3,895“ auch nicht.
        let vorher_zahl =
            ziffer(davor) || (davor == Some(&',') && ziffer(i.checked_sub(2).map(|j| &heu[j])));
        let danach = heu.get(i + nadel.len());
        let nachher_zahl =
            ziffer(danach) || (danach == Some(&',') && ziffer(heu.get(i + nadel.len() + 1)));
        !vorher_zahl && !nachher_zahl
    })
}

fn als_wort(wert: &Value) -> Option<String> {
    match wert {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Freitext aus der Antwort: gekürzt, ohne Platzhalter des Schwärzens.
fn freitext(wert: Option<&Value>, hoechstens: usize) -> Option<String> {
    let text = wert?.as_str()?.trim();
    if text.is_empty() || text.contains('[') {
        return None;
    }
    Some(text.chars().take(hoechstens).collect())
}

/// Schlägt aus einem eingefügten Text die Felder einer Kondition vor. Nur mit eingeschalteter KI.
/// Zins, Betrag, Laufzeit und Datum werden nur übernommen, wenn sie wörtlich im Text stehen.
pub fn aus_text_lesen(
    h: &Haushalt,
    heute: Tag,
    art: MarktArt,
    vertrag_id: Option<i64>,
    text: &str,
) -> Ergebnis<Gelesen> {
    let ungueltig = |satz: String| Err(Fehler::Ungueltig(satz));
    if text.trim().is_empty() {
        return ungueltig("Bitte erst den Text einfügen, aus dem gelesen werden soll.".into());
    }
    if !ki_bereit(h)? {
        return ungueltig(
            "Die KI ist aus. Die Angaben lassen sich von Hand eintragen; einschalten geht unter System › Anbindungen › KI.".into(),
        );
    }
    let ausschnitt: String = text.chars().take(HOECHSTENS_ZEICHEN).collect();
    let g = schwaerzen::schwaerzen(&schwaerzen::liste(h)?, &ausschnitt);
    if !g.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        let satz = "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen. Bitte von Hand eintragen.";
        protokoll::nicht_gesendet(h, heute, KI_AKTION, &g.text, None, satz)?;
        return ungueltig(satz.into());
    }
    let antwort = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            system: &anweisung(art),
            text: &crate::ki::als_dokument(&g.text),
            ungeschwaerzt: !g.sicher,
            bezug: None,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e.json,
        Err(grund) => {
            return ungueltig(format!(
                "{} Die Angaben lassen sich von Hand eintragen.",
                grund.text()
            ));
        }
    };
    let mut e = leere_eingabe(art, vertrag_id, heute);
    let mut uebernommen: Vec<&str> = Vec::new();
    let mut verworfen: Vec<&str> = Vec::new();
    let betraege = betraege_im_text(&ausschnitt);
    let mut betrag = |feld: &str, name: &'static str, ziel: &mut String| {
        let Some(wert) = antwort.get(feld).filter(|w| !w.is_null()) else {
            return;
        };
        match betrag_aus_antwort(wert) {
            Some(cent) if betraege.contains(&cent) => {
                *ziel = Cent::new(cent).zahl();
                uebernommen.push(name);
            }
            _ => verworfen.push(name),
        }
    };
    match art {
        MarktArt::Kredit => {
            betrag("betrag_von", "Betrag von", &mut e.betrag_von);
            betrag("betrag_bis", "Betrag bis", &mut e.betrag_bis);
        }
        MarktArt::Tarif => {
            betrag("beitrag", "Beitrag", &mut e.beitrag);
            betrag("selbstbehalt", "Selbstbehalt", &mut e.selbstbehalt);
        }
    }
    let mut woertlich = |feld: &str, name: &'static str, ziel: &mut String, zins: bool| {
        let Some(wort) = antwort.get(feld).and_then(als_wort) else {
            return;
        };
        let wort = wort.trim_end_matches('%').trim().to_string();
        let gueltig = if zins {
            tilgung::zins_lesen(&wort).is_ok()
        } else {
            wort.parse::<i64>().is_ok_and(|m| m >= 1)
        };
        if gueltig && zahl_im_text(&ausschnitt, &wort) {
            *ziel = wort.replace('.', ",");
            uebernommen.push(name);
        } else {
            verworfen.push(name);
        }
    };
    if art == MarktArt::Kredit {
        woertlich(
            "zins_effektiv",
            "effektiver Jahreszins",
            &mut e.zins_effektiv,
            true,
        );
        woertlich("zins_nominal", "Sollzins", &mut e.zins_nominal, true);
        woertlich(
            "laufzeit_von_monate",
            "Laufzeit von",
            &mut e.laufzeit_von,
            false,
        );
        woertlich(
            "laufzeit_bis_monate",
            "Laufzeit bis",
            &mut e.laufzeit_bis,
            false,
        );
    }
    if let Some(wort) = antwort.get("gueltig_bis").and_then(als_wort) {
        match datum::lesen(&wort) {
            Some(tag) if datum_im_text(&ausschnitt, tag) => {
                e.gueltig_bis = datum::anzeigen(tag);
                uebernommen.push("gültig bis");
            }
            _ => verworfen.push("gültig bis"),
        }
    }
    let mut text_feld = |feld: &str, name: &'static str, ziel: &mut String, laenge: usize| {
        if let Some(t) = freitext(antwort.get(feld), laenge) {
            *ziel = t;
            uebernommen.push(name);
        }
    };
    text_feld("anbieter", "Anbieter", &mut e.anbieter, 80);
    text_feld("bezeichnung", "Bezeichnung", &mut e.bezeichnung, 80);
    if art == MarktArt::Tarif {
        text_feld("leistung", "Leistung", &mut e.leistung, 400);
        text_feld("ausschluesse", "Ausschlüsse", &mut e.ausschluesse, 400);
        text_feld(
            "kuendigungsfrist",
            "Kündigungsfrist",
            &mut e.kuendigungsfrist,
            120,
        );
        if let Some(r) = antwort.get("rhythmus").and_then(Value::as_str)
            && matches!(
                r,
                "monatlich" | "vierteljaehrlich" | "halbjaehrlich" | "jaehrlich"
            )
        {
            e.rhythmus = super::rhythmus_lesen(r);
            uebernommen.push("Zahlweise");
        }
    }
    let mut hinweise = Vec::new();
    if uebernommen.is_empty() {
        hinweise.push("Die KI hat im Text nichts Verwertbares gefunden.".to_string());
    } else {
        hinweise.push(format!(
            "Vorschlag der KI für: {}. Bitte jedes Feld prüfen – gespeichert wird erst mit „Speichern“.",
            uebernommen.join(", ")
        ));
    }
    if !verworfen.is_empty() {
        hinweise.push(format!(
            "Nicht übernommen, weil der Wert nicht wörtlich im Text steht: {}.",
            verworfen.join(", ")
        ));
    }
    hinweise.push("Quelle und Abrufdatum trägt der Mensch ein.".to_string());
    Ok(Gelesen {
        eingabe: e,
        hinweise,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahl_nur_woertlich() {
        let text = "Effektiver Jahreszins 3,89 % p. a., Sollzins 3.82 %, Laufzeit 12 bis 84 Monate, ab 13,895.";
        assert!(zahl_im_text(text, "3,89"));
        assert!(zahl_im_text(text, "3.89"));
        assert!(zahl_im_text(text, "3,82"));
        assert!(zahl_im_text(text, "84"));
        assert!(zahl_im_text(text, "12"));
        // Teil einer längeren Zahl zählt nicht.
        assert!(!zahl_im_text(text, "3,8"));
        assert!(!zahl_im_text(text, "89"));
        assert!(!zahl_im_text(text, "8"));
        assert!(!zahl_im_text(text, "13,89"));
        assert!(!zahl_im_text(text, "4,10"));
        assert!(!zahl_im_text(text, ""));
        assert!(!zahl_im_text(text, "Monate"));
        // Am Satzende darf ein Punkt folgen.
        assert!(zahl_im_text("Der Zins beträgt 4,5.", "4,5"));
    }

    #[test]
    fn zins_fuer_das_feld() {
        assert_eq!(zins_feld(Some(3890)), "3,89");
        assert_eq!(zins_feld(Some(3125)), "3,125");
        assert_eq!(zins_feld(None), "");
    }
}
