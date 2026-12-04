//! P1 · Rücklagentöpfe: Geld, das auf einem Konto liegt, aber schon einen Zweck hat.
//!
//! Ein Topf bucht nichts. Er merkt vor: Ziel, Fälligkeit, Konto, Bestand und monatliche Zuführung.
//! Sein Bestand gilt in „Frei bis zum nächsten Eingang“ und beim Engpass als gebunden
//! (`prognose` fragt [`TopfDaten::verlauf`]). Wird eine Buchung aus dem Topf bezahlt, löst sie die
//! Bindung genau einmal – jede Buchung steht höchstens einmal in `ruecklage_bewegung` (Abnahmefall 16).
//!
//! So wird der Bestand gerechnet (nur hier):
//! Bestand am Stichtag + monatliche Zuführungen danach (höchstens bis zum Ziel)
//! + von Hand eingezahlt − von Hand entnommen − Zahlungen aus dem Topf (höchstens, was drin ist).

pub mod ansicht;
pub mod jahreszahlungen;

use super::kalender::Monat;
use super::{Planposten, termine};
use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use time::Duration;

pub const AUFGABE_KNAPP: &str = "plan.ruecklage_knapp";
pub const ANTWORT_ZUFUEHRUNG_ANPASSEN: &str = "zufuehrung_anpassen";
pub const ANTWORT_IN_ORDNUNG: &str = "in_ordnung";

/// Namen der Kennzahlen dieses Moduls.
pub mod schluessel {
    /// Summe aller Töpfe heute.
    pub const GEBUNDEN: &str = "ruecklagen_gebunden";

    pub fn gebunden(konto: Option<i64>) -> String {
        match konto {
            Some(id) => format!("{GEBUNDEN}:{id}"),
            None => GEBUNDEN.into(),
        }
    }
    pub fn reserviert(topf: i64) -> String {
        format!("ruecklage:{topf}:reserviert")
    }
    pub fn fehlt(topf: i64) -> String {
        format!("ruecklage:{topf}:fehlt")
    }
    pub fn je_termin(topf: i64) -> String {
        format!("ruecklage:{topf}:je_termin")
    }
}

/// Wofür ein Topf gedacht ist. Bestimmt nur die Beschriftung – und „Notfall“ zählt zur Notfallreserve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopfArt {
    Urlaub,
    Reparatur,
    Jahresversicherung,
    Anschaffung,
    Notfall,
    Steuern,
    Sonstiges,
}

impl TopfArt {
    pub const ALLE: [TopfArt; 7] = [
        TopfArt::Jahresversicherung,
        TopfArt::Urlaub,
        TopfArt::Reparatur,
        TopfArt::Anschaffung,
        TopfArt::Notfall,
        TopfArt::Steuern,
        TopfArt::Sonstiges,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            TopfArt::Urlaub => "urlaub",
            TopfArt::Reparatur => "reparatur",
            TopfArt::Jahresversicherung => "jahresversicherung",
            TopfArt::Anschaffung => "anschaffung",
            TopfArt::Notfall => "notfall",
            TopfArt::Steuern => "steuern",
            TopfArt::Sonstiges => "sonstiges",
        }
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            TopfArt::Urlaub => "Urlaub",
            TopfArt::Reparatur => "Reparatur",
            TopfArt::Jahresversicherung => "Jahreszahlung",
            TopfArt::Anschaffung => "Anschaffung",
            TopfArt::Notfall => "Notfall",
            TopfArt::Steuern => "Steuern",
            TopfArt::Sonstiges => "Sonstiges",
        }
    }

    pub fn lesen(text: &str) -> TopfArt {
        TopfArt::ALLE
            .into_iter()
            .find(|a| a.als_text() == text)
            .unwrap_or(TopfArt::Sonstiges)
    }
}

/// Angaben zu einem Topf, wie sie angelegt oder geändert werden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuerTopf {
    pub name: String,
    pub art: TopfArt,
    pub konto_id: i64,
    /// 0 = ohne Ziel.
    pub ziel: Cent,
    pub faellig: Option<Tag>,
    /// Kommt jeden Monat am Einzahltag dazu, bis das Ziel erreicht ist.
    pub zufuehrung: Cent,
    /// 1 bis 31; 31 heißt „letzter Tag des Monats“.
    pub zufuehrung_tag: u8,
    /// Geplante Ausgabe, die aus dem Topf bezahlt wird.
    pub planposten_id: Option<i64>,
}

impl NeuerTopf {
    /// Topf ohne Zuführung und Termin als Ausgangspunkt; die übrigen Felder nach Bedarf überschreiben.
    pub fn einfach(name: &str, art: TopfArt, konto_id: i64, ziel: Cent) -> NeuerTopf {
        NeuerTopf {
            name: name.into(),
            art,
            konto_id,
            ziel,
            faellig: None,
            zufuehrung: Cent::NULL,
            zufuehrung_tag: 1,
            planposten_id: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topf {
    pub id: i64,
    pub angaben: NeuerTopf,
    /// Bestand am Ende von `stand_datum`.
    pub stand: Cent,
    pub stand_datum: Tag,
    pub herkunft: String,
}

impl std::ops::Deref for Topf {
    type Target = NeuerTopf;
    fn deref(&self) -> &NeuerTopf {
        &self.angaben
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BewegungArt {
    Einzahlung,
    Entnahme,
    /// Eine Buchung wurde aus dem Topf bezahlt.
    Auszahlung,
}

/// Eine noch nicht im Stichtags-Bestand enthaltene Bewegung.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bewegung {
    pub id: i64,
    pub art: BewegungArt,
    pub datum: Tag,
    /// Immer positiv; bei einer Auszahlung der Betrag der Buchung.
    pub betrag: Cent,
    pub umsatz_id: Option<i64>,
}

/// Ein Topf mit allem, was seinen Bestand bestimmt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopfDaten {
    pub topf: Topf,
    pub bewegungen: Vec<Bewegung>,
}

/// Bestand eines Topfs an einem Tag, zerlegt für den Rechenweg.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bestand {
    pub betrag: Cent,
    pub zufuehrungen: Cent,
    pub anzahl_zufuehrungen: usize,
    pub eingezahlt: Cent,
    pub entnommen: Cent,
    /// Was Zahlungen aus dem Topf gelöst haben (höchstens, was drin war).
    pub ausgezahlt: Cent,
    pub anzahl_auszahlungen: usize,
    /// In der Vorschau: was erwartete Zahlungen voraussichtlich lösen.
    pub geplant: Cent,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Schritt {
    Zufuehrung,
    Einzahlung(Cent),
    Entnahme(Cent),
    /// (Betrag, Nummer der Bewegung)
    Auszahlung(Cent, i64),
    Geplant(Cent),
}

impl TopfDaten {
    /// Einzahltage nach dem Stichtag bis einschließlich `bis`.
    fn einzahltage(&self, nach: Tag, bis: Tag) -> Vec<Tag> {
        let mut tage = Vec::new();
        if self.topf.zufuehrung == Cent::NULL || bis <= nach {
            return tage;
        }
        let mut monat = Monat::von(nach);
        while monat <= Monat::von(bis) {
            let tag = monat.tag(self.topf.zufuehrung_tag);
            if tag > nach && tag <= bis {
                tage.push(tag);
            }
            monat = monat.plus(1);
        }
        tage
    }

    /// Alles, was den Bestand bis `bis` ändert, in zeitlicher Reihenfolge.
    /// Am selben Tag: erst die Zuführung, dann Einzahlungen, Entnahmen, Zahlungen.
    fn schritte(&self, bis: Tag, geplant: &[(Tag, Cent)]) -> Vec<(Tag, Schritt)> {
        let stichtag = self.topf.stand_datum;
        let mut liste: Vec<(Tag, Schritt)> = self
            .einzahltage(stichtag, bis)
            .into_iter()
            .map(|t| (t, Schritt::Zufuehrung))
            .collect();
        for b in &self.bewegungen {
            // Eine ältere Buchung, die erst jetzt zugeordnet wird, wirkt ab dem Stichtag.
            let tag = b.datum.max(stichtag);
            if tag > bis {
                continue;
            }
            liste.push((
                tag,
                match b.art {
                    BewegungArt::Einzahlung => Schritt::Einzahlung(b.betrag),
                    BewegungArt::Entnahme => Schritt::Entnahme(b.betrag),
                    BewegungArt::Auszahlung => Schritt::Auszahlung(b.betrag, b.id),
                },
            ));
        }
        for (tag, betrag) in geplant {
            if *tag >= stichtag && *tag <= bis {
                liste.push((*tag, Schritt::Geplant(*betrag)));
            }
        }
        liste.sort();
        liste
    }

    /// Geht alle Schritte durch und ruft nach jedem `merken(Tag, Bestand, Wirkung des Schritts)` auf.
    fn lauf(
        &self,
        bis: Tag,
        geplant: &[(Tag, Cent)],
        mut merken: impl FnMut(Tag, &Bestand, &Schritt, Cent),
    ) -> Bestand {
        let ziel = self.topf.ziel;
        let mut b = Bestand {
            betrag: self.topf.stand,
            ..Bestand::default()
        };
        for (tag, schritt) in self.schritte(bis, geplant) {
            let wirkung = match schritt {
                Schritt::Zufuehrung => {
                    let dazu = if ziel == Cent::NULL {
                        self.topf.zufuehrung
                    } else {
                        self.topf.zufuehrung.min((ziel - b.betrag).max(Cent::NULL))
                    };
                    if dazu != Cent::NULL {
                        b.zufuehrungen += dazu;
                        b.anzahl_zufuehrungen += 1;
                    }
                    dazu
                }
                Schritt::Einzahlung(betrag) => {
                    b.eingezahlt += betrag;
                    betrag
                }
                Schritt::Entnahme(betrag) => {
                    let weg = betrag.min(b.betrag);
                    b.entnommen += weg;
                    -weg
                }
                Schritt::Auszahlung(betrag, _) => {
                    let weg = betrag.min(b.betrag);
                    b.ausgezahlt += weg;
                    b.anzahl_auszahlungen += 1;
                    -weg
                }
                Schritt::Geplant(betrag) => {
                    let weg = betrag.min(b.betrag);
                    b.geplant += weg;
                    -weg
                }
            };
            b.betrag += wirkung;
            merken(tag, &b, &schritt, wirkung);
        }
        b
    }

    /// Bestand am Ende des Tages.
    pub fn bestand(&self, tag: Tag) -> Bestand {
        self.lauf(tag, &[], |_, _, _, _| {})
    }

    /// Bestand am Ende jedes Tages von `von` bis `bis` (beide eingeschlossen).
    /// `geplant`: erwartete Zahlungen aus dem Topf (Tag, Betrag) – sie lösen die Bindung in der Vorschau.
    pub fn verlauf(&self, von: Tag, bis: Tag, geplant: &[(Tag, Cent)]) -> Vec<Cent> {
        let tage = (bis - von).whole_days().max(0) as usize;
        let mut werte = vec![Cent::NULL; tage + 1];
        let mut bisher = self.topf.stand;
        let mut gefuellt = 0usize;
        let ende = self.lauf(bis, geplant, |tag, b, _, _| {
            if tag > von {
                let stelle = (tag - von).whole_days() as usize;
                for wert in werte.iter_mut().take(stelle).skip(gefuellt) {
                    *wert = bisher;
                }
                gefuellt = gefuellt.max(stelle);
            }
            bisher = b.betrag;
        });
        for wert in werte.iter_mut().skip(gefuellt) {
            *wert = ende.betrag;
        }
        werte
    }

    /// Erster Tag nach `heute`, an dem das Ziel mit der eingestellten Zuführung erreicht ist
    /// (ohne erwartete Zahlungen aus dem Topf). `None`: ohne Ziel, ohne Zuführung oder später als `bis`.
    pub fn ziel_erreicht_am(&self, heute: Tag, bis: Tag) -> Option<Tag> {
        let ziel = self.topf.ziel;
        if ziel == Cent::NULL {
            return None;
        }
        if self.bestand(heute).betrag >= ziel {
            return Some(heute);
        }
        let mut erreicht = None;
        self.lauf(bis, &[], |tag, b, _, _| {
            if erreicht.is_none() && tag > heute && b.betrag >= ziel {
                erreicht = Some(tag);
            }
        });
        erreicht
    }

    /// Fälligkeit: der nächste Termin der verknüpften geplanten Ausgabe, sonst das eingetragene Datum.
    pub fn faellig_am(&self, posten: &[Planposten], heute: Tag) -> Option<Tag> {
        let aus_plan = self
            .topf
            .planposten_id
            .and_then(|id| posten.iter().find(|p| p.id == id))
            .and_then(|p| {
                termine::termine(p, Monat::von(heute), Monat::von(heute).plus(24))
                    .into_iter()
                    .find(|t| !t.entfaellt && t.datum >= heute)
                    .map(|t| t.datum)
            });
        aus_plan.or(self.topf.faellig)
    }

    /// Verbleibende Einzahltage nach `heute` bis zur Fälligkeit.
    pub fn verbleibende_einzahltage(&self, heute: Tag, faellig: Tag) -> usize {
        let mut ohne_null = self.clone();
        // Auch ohne eingestellte Zuführung zählen die Einzahltage (dann zeigt die Zahl, was nötig wäre).
        if ohne_null.topf.angaben.zufuehrung == Cent::NULL {
            ohne_null.topf.angaben.zufuehrung = Cent::new(1);
        }
        ohne_null.einzahltage(heute, faellig).len()
    }
}

/// Was einem Topf bis zur Fälligkeit fehlt und was das je Einzahltermin heißt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bedarf {
    pub fehlt: Cent,
    pub faellig: Option<Tag>,
    /// Verbleibende Einzahltermine bis zur Fälligkeit. `None` ohne Fälligkeit.
    pub termine: Option<usize>,
    /// Nötiger Betrag je verbleibendem Einzahltermin (centgenau aufgeteilt, der größte Teil).
    pub je_termin: Option<Cent>,
    /// Mit der eingestellten Zuführung wird das Ziel bis zur Fälligkeit erreicht.
    pub reicht: bool,
}

pub fn bedarf(t: &TopfDaten, posten: &[Planposten], heute: Tag) -> Bedarf {
    let reserviert = t.bestand(heute).betrag;
    let fehlt = (t.topf.ziel - reserviert).max(Cent::NULL);
    let faellig = t.faellig_am(posten, heute);
    let termine = faellig.map(|f| t.verbleibende_einzahltage(heute, f));
    let je_termin = match termine {
        Some(n) if n > 0 && fehlt != Cent::NULL => fehlt.aufteilen(&vec![1; n]).first().copied(),
        _ => None,
    };
    let reicht = fehlt == Cent::NULL
        || match (faellig, je_termin) {
            (None, _) => true,
            (Some(_), Some(noetig)) => t.topf.zufuehrung >= noetig,
            (Some(_), None) => false,
        };
    Bedarf {
        fehlt,
        faellig,
        termine,
        je_termin,
        reicht,
    }
}

/// **Reserviert** in einem Topf am Ende des Tages, mit Rechenweg.
pub fn reserviert(t: &TopfDaten, tag: Tag) -> Kennzahl {
    let b = t.bestand(tag);
    let mut rechenweg = vec![RechenZeile {
        text: format!("Bestand am {}", datum::anzeigen(t.topf.stand_datum)),
        betrag: t.topf.stand.into(),
    }];
    let mut zeile = |text: String, betrag: Cent| {
        if betrag != Cent::NULL {
            rechenweg.push(RechenZeile {
                text,
                betrag: betrag.into(),
            });
        }
    };
    zeile(
        match b.anzahl_zufuehrungen {
            1 => "1 monatliche Zuführung seitdem".to_string(),
            n => format!("{n} monatliche Zuführungen seitdem"),
        },
        b.zufuehrungen,
    );
    zeile("Von Hand eingezahlt".into(), b.eingezahlt);
    zeile("Von Hand entnommen".into(), -b.entnommen);
    zeile(
        match b.anzahl_auszahlungen {
            1 => "1 Zahlung aus dem Topf (Bindung gelöst)".to_string(),
            n => format!("{n} Zahlungen aus dem Topf (Bindung gelöst)"),
        },
        -b.ausgezahlt,
    );
    Kennzahl {
        schluessel: schluessel::reserviert(t.topf.id),
        titel: format!("Reserviert für {}", t.topf.name),
        betrag: b.betrag.into(),
        rechenweg,
        untertitel: None,
    }
}

/// **Zweckgebunden heute**: Summe aller Töpfe – für ein Konto oder alle Konten.
pub fn gebunden(toepfe: &[TopfDaten], konto: Option<i64>, tag: Tag) -> Kennzahl {
    let mut summe = Cent::NULL;
    let mut rechenweg = Vec::new();
    for t in toepfe
        .iter()
        .filter(|t| konto.is_none_or(|id| t.topf.konto_id == id))
    {
        let betrag = t.bestand(tag).betrag;
        summe += betrag;
        rechenweg.push(RechenZeile {
            text: t.topf.name.clone(),
            betrag: betrag.into(),
        });
    }
    Kennzahl {
        schluessel: schluessel::gebunden(konto),
        titel: "Zweckgebunden".into(),
        betrag: summe.into(),
        rechenweg,
        untertitel: Some("in Rücklagen reserviert – gilt nicht als frei".into()),
    }
}

fn pruefen(h: &Haushalt, t: &NeuerTopf) -> Ergebnis<()> {
    let ungueltig = |text: &str| Err(Fehler::Ungueltig(text.into()));
    if t.name.trim().is_empty() {
        return ungueltig("Die Rücklage braucht einen Namen.");
    }
    if t.ziel.ist_negativ() || t.zufuehrung.ist_negativ() {
        return ungueltig("Bitte Beträge ohne Minus eingeben.");
    }
    if !(1..=31).contains(&t.zufuehrung_tag) {
        return ungueltig("Der Einzahltag liegt zwischen 1 und 31.");
    }
    let konto_da: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM konto WHERE id = ?1)",
        params![t.konto_id],
        |r| r.get(0),
    )?;
    if !konto_da {
        return ungueltig("Bitte das Konto wählen, auf dem das Geld liegt.");
    }
    if let Some(id) = t.planposten_id {
        let passt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM planposten WHERE id = ?1 AND richtung = 'ausgabe' AND art = 'fest')",
            params![id],
            |r| r.get(0),
        )?;
        if !passt {
            return ungueltig("Aus einer Rücklage wird eine feste geplante Ausgabe bezahlt.");
        }
    }
    Ok(())
}

fn danach(h: &Haushalt) -> Ergebnis<()> {
    crate::prognose::engpaesse_melden(h, super::heute(h))
}

fn einfuegen(
    h: &Haushalt,
    t: &NeuerTopf,
    reserviert: Cent,
    heute: Tag,
    herkunft: &str,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    pruefen(h, t)?;
    if reserviert.ist_negativ() {
        return Err(Fehler::Ungueltig(
            "Bitte Beträge ohne Minus eingeben.".into(),
        ));
    }
    h.conn.execute(
        "INSERT INTO ruecklage(name, art, konto_id, ziel_cent, faellig, zufuehrung_cent, zufuehrung_tag,
                               stand_cent, stand_datum, planposten_id, herkunft)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            t.name.trim(),
            t.art.als_text(),
            t.konto_id,
            t.ziel.als_cent(),
            t.faellig.map(datum::iso),
            t.zufuehrung.als_cent(),
            t.zufuehrung_tag,
            reserviert.als_cent(),
            datum::iso(heute),
            t.planposten_id,
            herkunft
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Legt einen Topf an. `reserviert` ist, was heute schon dafür zurückgelegt ist.
pub fn topf_anlegen(h: &Haushalt, t: &NeuerTopf, reserviert: Cent, heute: Tag) -> Ergebnis<i64> {
    let id = einfuegen(h, t, reserviert, heute, "hand")?;
    h.protokollieren(
        Quelle::Hand,
        "ruecklage",
        &format!(
            "Rücklage „{}“ angelegt, reserviert {}",
            t.name.trim(),
            reserviert.anzeigen()
        ),
    )?;
    nach_dem_buchen(h)?;
    danach(h)?;
    Ok(id)
}

/// Wie [`topf_anlegen`], aber ohne Protokoll und Prüfung der Engpässe (Beispielhaushalt).
pub(crate) fn topf_anlegen_still(
    h: &Haushalt,
    t: &NeuerTopf,
    reserviert: Cent,
    stichtag: Tag,
    herkunft: &str,
) -> Ergebnis<i64> {
    einfuegen(h, t, reserviert, stichtag, herkunft)
}

/// Hält den Bestand von heute als neuen Stichtags-Bestand fest. Danach zählen nur spätere Bewegungen.
/// Nötig vor jeder Änderung an Zuführung oder Ziel – sonst würde die Änderung rückwirkend gelten.
fn festschreiben(h: &Haushalt, t: &TopfDaten, heute: Tag) -> Ergebnis<()> {
    if heute < t.topf.stand_datum {
        return Ok(());
    }
    let mut wirkungen: Vec<(i64, Cent)> = Vec::new();
    let b = t.lauf(heute, &[], |_, _, schritt, wirkung| {
        if let Schritt::Auszahlung(_, id) = schritt {
            wirkungen.push((*id, -wirkung));
        }
    });
    h.conn.execute(
        "UPDATE ruecklage SET stand_cent = ?2, stand_datum = ?3 WHERE id = ?1",
        params![t.topf.id, b.betrag.als_cent(), datum::iso(heute)],
    )?;
    for bew in t.bewegungen.iter().filter(|b| b.datum <= heute) {
        let wirkung = wirkungen.iter().find(|w| w.0 == bew.id).map(|w| w.1);
        h.conn.execute(
            "UPDATE ruecklage_bewegung SET verrechnet = 1, wirkung_cent = ?2 WHERE id = ?1",
            params![bew.id, wirkung.map(Cent::als_cent)],
        )?;
    }
    Ok(())
}

/// Ändert die Angaben eines Topfs. Der Bestand von heute bleibt, wie er ist.
pub fn topf_aendern(h: &Haushalt, id: i64, t: &NeuerTopf, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    pruefen(h, t)?;
    let bisher = topf_laden(h, id)?;
    let schritt = h.schritt()?;
    festschreiben(h, &bisher, heute)?;
    h.conn.execute(
        "UPDATE ruecklage SET name = ?2, art = ?3, konto_id = ?4, ziel_cent = ?5, faellig = ?6,
                zufuehrung_cent = ?7, zufuehrung_tag = ?8, planposten_id = ?9 WHERE id = ?1",
        params![
            id,
            t.name.trim(),
            t.art.als_text(),
            t.konto_id,
            t.ziel.als_cent(),
            t.faellig.map(datum::iso),
            t.zufuehrung.als_cent(),
            t.zufuehrung_tag,
            t.planposten_id
        ],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "ruecklage",
        &format!("Rücklage „{}“ geändert", t.name.trim()),
    )?;
    schritt.commit()?;
    nach_dem_buchen(h)?;
    danach(h)
}

/// Legt den Bestand von heute neu fest (Korrektur von Hand).
pub fn bestand_setzen(h: &Haushalt, id: i64, betrag: Cent, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    if betrag.ist_negativ() {
        return Err(Fehler::Ungueltig(
            "Bitte den Betrag ohne Minus eingeben.".into(),
        ));
    }
    let t = topf_laden(h, id)?;
    let schritt = h.schritt()?;
    festschreiben(h, &t, heute)?;
    h.conn.execute(
        "UPDATE ruecklage SET stand_cent = ?2, stand_datum = ?3 WHERE id = ?1",
        params![
            id,
            betrag.als_cent(),
            datum::iso(heute.max(t.topf.stand_datum))
        ],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "ruecklage",
        &format!(
            "Rücklage „{}“: Bestand auf {} gesetzt",
            t.topf.name,
            betrag.anzeigen()
        ),
    )?;
    schritt.commit()?;
    danach(h)
}

/// Löscht einen Topf. Das Geld bleibt auf dem Konto und ist wieder frei; Buchungen bleiben.
pub fn topf_loeschen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let t = topf_laden(h, id)?;
    let schritt = h.schritt()?;
    h.conn.execute(
        "DELETE FROM ruecklage_bewegung WHERE ruecklage_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM ruecklage WHERE id = ?1", params![id])?;
    h.protokollieren(
        Quelle::Hand,
        "ruecklage",
        &format!("Rücklage „{}“ gelöscht", t.topf.name),
    )?;
    schritt.commit()?;
    danach(h)
}

/// Von Hand etwas in den Topf legen oder herausnehmen – ohne Buchung, das Geld bleibt auf dem Konto.
pub fn von_hand(h: &Haushalt, id: i64, betrag: Cent, entnehmen: bool, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    if betrag <= Cent::NULL {
        return Err(Fehler::Ungueltig(
            "Bitte einen Betrag über 0 eingeben, ohne Minus.".into(),
        ));
    }
    let t = topf_laden(h, id)?;
    if entnehmen && betrag > t.bestand(heute).betrag {
        return Err(Fehler::Ungueltig(format!(
            "In „{}“ sind nur {} reserviert.",
            t.topf.name,
            t.bestand(heute).betrag.anzeigen()
        )));
    }
    h.conn.execute(
        "INSERT INTO ruecklage_bewegung(ruecklage_id, art, datum, betrag_cent, von_hand) VALUES (?1, ?2, ?3, ?4, 1)",
        params![
            id,
            if entnehmen { "entnahme" } else { "einzahlung" },
            datum::iso(heute),
            betrag.als_cent()
        ],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "ruecklage",
        &format!(
            "Rücklage „{}“: {} {}",
            t.topf.name,
            betrag.anzeigen(),
            if entnehmen { "entnommen" } else { "eingezahlt" }
        ),
    )?;
    danach(h)
}

/// Ordnet eine Buchung dem Topf zu: Sie wurde aus der Rücklage bezahlt und löst die Bindung –
/// genau einmal. Dieselbe Buchung noch einmal zuzuordnen ändert nichts (Abnahmefall 16).
pub fn zahlung_zuordnen(h: &Haushalt, id: i64, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let t = topf_laden(h, id)?;
    let umsatz: Option<(i64, String)> = h
        .conn
        .query_row(
            "SELECT betrag_cent, datum FROM umsatz WHERE id = ?1",
            params![umsatz_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((betrag, tag)) = umsatz else {
        return Err(Fehler::Ungueltig(
            "Diese Buchung gibt es nicht mehr.".into(),
        ));
    };
    if betrag >= 0 {
        return Err(Fehler::Ungueltig(
            "Aus einer Rücklage wird eine Ausgabe bezahlt, kein Eingang.".into(),
        ));
    }
    let bisher: Option<(i64, Option<i64>, bool, Option<i64>)> = h
        .conn
        .query_row(
            "SELECT id, ruecklage_id, verrechnet, wirkung_cent FROM ruecklage_bewegung WHERE umsatz_id = ?1",
            params![umsatz_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    match bisher {
        Some((_, Some(topf), _, _)) if topf == id => return Ok(()),
        Some((_, Some(_), _, _)) => {
            return Err(Fehler::Ungueltig(
                "Diese Buchung ist schon aus einer anderen Rücklage bezahlt. Bitte dort zuerst lösen."
                    .into(),
            ));
        }
        Some((zeile, None, _, _)) => {
            h.conn.execute(
                "UPDATE ruecklage_bewegung SET ruecklage_id = ?2, von_hand = 1, verrechnet = 0, wirkung_cent = NULL,
                        datum = ?3 WHERE id = ?1",
                params![zeile, id, tag],
            )?;
        }
        None => {
            h.conn.execute(
                "INSERT INTO ruecklage_bewegung(ruecklage_id, art, datum, umsatz_id, von_hand)
                 VALUES (?1, 'auszahlung', ?2, ?3, 1)",
                params![id, tag, umsatz_id],
            )?;
        }
    }
    h.protokollieren(
        Quelle::Hand,
        "ruecklage",
        &format!(
            "Zahlung {} aus Rücklage „{}“ bezahlt",
            Cent::new(-betrag).anzeigen(),
            t.topf.name
        ),
    )?;
    danach(h)
}

/// Löst eine Zahlung wieder vom Topf: Ihr Betrag ist dort wieder gebunden.
/// Die Automatik ordnet eine von Hand gelöste Zahlung nicht erneut zu.
pub fn zahlung_loesen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let bisher: Option<(i64, Option<i64>, bool, Option<i64>)> = h
        .conn
        .query_row(
            "SELECT id, ruecklage_id, verrechnet, wirkung_cent FROM ruecklage_bewegung WHERE umsatz_id = ?1",
            params![umsatz_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((zeile, Some(topf), verrechnet, wirkung)) = bisher else {
        return Ok(());
    };
    let schritt = h.schritt()?;
    if verrechnet {
        // Die Wirkung steckt schon im Stichtags-Bestand: genau diese Wirkung zurücknehmen.
        h.conn.execute(
            "UPDATE ruecklage SET stand_cent = stand_cent + ?2 WHERE id = ?1",
            params![topf, wirkung.unwrap_or(0)],
        )?;
    }
    h.conn.execute(
        "UPDATE ruecklage_bewegung SET ruecklage_id = NULL, von_hand = 1, verrechnet = 0, wirkung_cent = NULL
         WHERE id = ?1",
        params![zeile],
    )?;
    h.protokollieren(Quelle::Hand, "ruecklage", "Zahlung von der Rücklage gelöst")?;
    schritt.commit()?;
    danach(h)
}

/// Nach dem Buchen und nach jeder Änderung am Plan (mehrfach aufrufbar):
/// Erfüllt eine Buchung die geplante Ausgabe eines Topfs, ist sie aus dem Topf bezahlt.
/// Jede Buchung wird dabei höchstens einmal eingetragen; von Hand Gelöstes bleibt gelöst.
pub fn nach_dem_buchen(h: &Haushalt) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    // Zeilen zu Buchungen, die es nicht mehr gibt (entfallene Vormerkung): Eine schon verrechnete
    // Wirkung wird zurückgenommen, dann verschwindet die Zeile.
    h.conn.execute(
        "UPDATE ruecklage SET stand_cent = stand_cent + COALESCE((
            SELECT SUM(b.wirkung_cent) FROM ruecklage_bewegung b
            WHERE b.ruecklage_id = ruecklage.id AND b.verrechnet = 1 AND b.umsatz_id IS NOT NULL
              AND b.umsatz_id NOT IN (SELECT id FROM umsatz)), 0)",
        [],
    )?;
    h.conn.execute(
        "DELETE FROM ruecklage_bewegung WHERE umsatz_id IS NOT NULL AND umsatz_id NOT IN (SELECT id FROM umsatz)",
        [],
    )?;
    h.conn.execute(
        "INSERT OR IGNORE INTO ruecklage_bewegung(ruecklage_id, art, datum, umsatz_id, von_hand)
         SELECT r.id, 'auszahlung', u.datum, u.id, 0
         FROM ruecklage r
         JOIN plan_erfuellung e ON e.planposten_id = r.planposten_id AND e.seite = 'quelle'
         JOIN umsatz u ON u.id = e.umsatz_id
         WHERE u.betrag_cent < 0 AND u.datum >= r.stand_datum",
        [],
    )?;
    Ok(())
}

const SPALTEN: &str =
    "id, name, art, konto_id, ziel_cent, faellig, zufuehrung_cent, zufuehrung_tag,
                       stand_cent, stand_datum, planposten_id, herkunft";

/// Alle Töpfe mit ihren noch nicht verrechneten Bewegungen.
pub fn alle(h: &Haushalt) -> Ergebnis<Vec<TopfDaten>> {
    let mut stmt = h
        .conn
        .prepare(&format!("SELECT {SPALTEN} FROM ruecklage ORDER BY id"))?;
    let mut liste: Vec<TopfDaten> = stmt
        .query_map([], |r| {
            let art: String = r.get(2)?;
            let faellig: Option<String> = r.get(5)?;
            let stand_datum: String = r.get(9)?;
            Ok(TopfDaten {
                topf: Topf {
                    id: r.get(0)?,
                    angaben: NeuerTopf {
                        name: r.get(1)?,
                        art: TopfArt::lesen(&art),
                        konto_id: r.get(3)?,
                        ziel: Cent::new(r.get(4)?),
                        faellig: faellig.as_deref().and_then(datum::lesen),
                        zufuehrung: Cent::new(r.get(6)?),
                        zufuehrung_tag: r.get(7)?,
                        planposten_id: r.get(10)?,
                    },
                    stand: Cent::new(r.get(8)?),
                    stand_datum: datum::lesen(&stand_datum).unwrap_or(Tag::MIN),
                    herkunft: r.get(11)?,
                },
                bewegungen: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    // Bei einer Auszahlung gelten Betrag und Tag der Buchung, wie sie jetzt ist.
    let mut stmt = h.conn.prepare(
        "SELECT b.id, b.ruecklage_id, b.art, COALESCE(u.datum, b.datum), COALESCE(-u.betrag_cent, b.betrag_cent, 0),
                b.umsatz_id
         FROM ruecklage_bewegung b LEFT JOIN umsatz u ON u.id = b.umsatz_id
         WHERE b.ruecklage_id IS NOT NULL AND b.verrechnet = 0 AND (b.umsatz_id IS NULL OR u.id IS NOT NULL)
         ORDER BY b.id",
    )?;
    type Roh = (i64, i64, String, String, i64, Option<i64>);
    let bewegungen: Vec<Roh> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (id, topf, art, tag, betrag, umsatz_id) in bewegungen {
        let (Some(t), Some(tag)) = (
            liste.iter_mut().find(|t| t.topf.id == topf),
            datum::lesen(&tag),
        ) else {
            continue;
        };
        t.bewegungen.push(Bewegung {
            id,
            art: match art.as_str() {
                "einzahlung" => BewegungArt::Einzahlung,
                "entnahme" => BewegungArt::Entnahme,
                _ => BewegungArt::Auszahlung,
            },
            datum: tag,
            betrag: Cent::new(betrag.max(0)),
            umsatz_id,
        });
    }
    Ok(liste)
}

pub fn topf_laden(h: &Haushalt, id: i64) -> Ergebnis<TopfDaten> {
    alle(h)?
        .into_iter()
        .find(|t| t.topf.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Diese Rücklage gibt es nicht mehr.".into()))
}

/// Meldet Töpfe, deren Ziel mit der eingestellten Zuführung bis zur Fälligkeit nicht erreicht wird –
/// aber erst, wenn die Fälligkeit näher rückt (Einstellung `plan.ruecklage_warnen_tage`).
/// Erledigt Meldungen, die nicht mehr zutreffen. Ohne Schreibrecht passiert nichts.
pub fn melden(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let warnen_tage = einstellungen::lesen(h, "plan.ruecklage_warnen_tage")?
        .trim()
        .parse::<i64>()
        .unwrap_or(60)
        .max(0);
    let mut stmt = h
        .conn
        .prepare("SELECT schluessel FROM aufgabe WHERE art = ?1 AND status = 'offen'")?;
    let bisher: Vec<String> = stmt
        .query_map(params![AUFGABE_KNAPP], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut aktuell = Vec::new();
    let toepfe = alle(h)?;
    if !toepfe.is_empty() {
        let posten = super::alle_posten(h)?;
        for t in &toepfe {
            let b = bedarf(t, &posten, heute);
            let Some(faellig) = b.faellig else {
                continue;
            };
            if b.reicht || faellig < heute || faellig > heute + Duration::days(warnen_tage) {
                continue;
            }
            let schluessel = format!("{AUFGABE_KNAPP}:{}:{}", t.topf.id, datum::iso(faellig));
            let mut antworten = Vec::new();
            let text = match (b.je_termin, b.termine) {
                (Some(noetig), Some(n)) => {
                    antworten.push(Antwort {
                        kennung: ANTWORT_ZUFUEHRUNG_ANPASSEN.into(),
                        text: format!("Zuführung auf {} setzen", noetig.anzeigen()),
                    });
                    format!(
                        "Bis {} fehlen {}. Mit {} im Monat wird das Ziel nicht erreicht – nötig wären {} an {}.",
                        datum::anzeigen(faellig),
                        b.fehlt.anzeigen(),
                        t.topf.zufuehrung.anzeigen(),
                        noetig.anzeigen(),
                        if n == 1 {
                            "dem letzten Einzahltermin".to_string()
                        } else {
                            format!("jedem der {n} Einzahltermine")
                        }
                    )
                }
                _ => format!(
                    "Bis {} fehlen {}, und es gibt keinen Einzahltermin mehr.",
                    datum::anzeigen(faellig),
                    b.fehlt.anzeigen()
                ),
            };
            antworten.push(Antwort {
                kennung: ANTWORT_IN_ORDNUNG.into(),
                text: "Ist in Ordnung".into(),
            });
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &schluessel,
                    art: AUFGABE_KNAPP,
                    titel: &format!("Rücklage „{}“ reicht nicht bis zur Fälligkeit", t.topf.name),
                    text: &text,
                    wichtig: false,
                    faellig: Some(faellig),
                    bezug: Some(Bezug {
                        art: "ruecklage".into(),
                        id: t.topf.id,
                    }),
                    antworten,
                },
                false,
            )?;
            aktuell.push(schluessel);
        }
    }
    for alt in bisher.iter().filter(|s| !aktuell.contains(s)) {
        aufgaben::erledigen_per_schluessel(h, alt, Quelle::Automatik)?;
    }
    Ok(())
}

/// Antwort auf „Rücklage reicht nicht“: „Zuführung anpassen“ setzt die Zuführung auf den nötigen Betrag.
pub(crate) fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    if antwort != Some(ANTWORT_ZUFUEHRUNG_ANPASSEN) {
        return Ok(());
    }
    let Some(bezug) = &aufgabe.bezug else {
        return Ok(());
    };
    let heute = super::heute(h);
    let t = topf_laden(h, bezug.id)?;
    let b = bedarf(&t, &super::alle_posten(h)?, heute);
    let Some(noetig) = b.je_termin else {
        return Err(Fehler::Ungueltig(
            "Für diese Rücklage gibt es keinen Einzahltermin mehr.".into(),
        ));
    };
    festschreiben(h, &t, heute)?;
    h.conn.execute(
        "UPDATE ruecklage SET zufuehrung_cent = ?2 WHERE id = ?1",
        params![t.topf.id, noetig.als_cent()],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "ruecklage",
        &format!(
            "Rücklage „{}“: Zuführung auf {} gesetzt",
            t.topf.name,
            noetig.anzeigen()
        ),
    )
}
