//! AP5 · Liquidität: Vorschau je Konto (real und mit Sicherheit), frei bis zum nächsten Eingang,
//! Engpass mit Umbuchungsvorschlag. Rechnet nur hier (Regel 5). Siehe docs/PLAN-SCHRITT-1.md.
//!
//! So wird gerechnet:
//! - Startwert je Konto ist `rechnen::kontostand(heute)` – dieselbe Zahl wie auf Start und in Konten.
//! - Dazu kommen Tag für Tag die erwarteten Zahlungen: schon vorgemerkte Buchungen mit späterem Datum,
//!   offene Termine fester Planposten (nach einer Teilzahlung nur der Rest) und der Rest der Budgets,
//!   gleichmäßig über die verbleibenden Tage des Monats verteilt.
//! - Zwei Linien: „real“ (Gehälter voll) und „mit Sicherheit“ (Gehälter nur mit dem eingestellten Anteil).
//!   Ein gebuchtes Gehalt steckt im Kontostand; sein Termin ist erledigt und fällt aus beiden Linien.
//! - Ein fester Termin, der bis zu [`UEBERFAELLIG_TAGE`] Tage überfällig und noch offen ist,
//!   wird für heute erwartet. Ältere offene Termine zählen nicht mehr.

pub mod ansicht;

use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::Cent;
use crate::plan::abgleich::{self, Erfuellungen, Seite};
use crate::plan::kalender::{self, Monat};
use crate::plan::termine;
use crate::plan::{self, Art, Planposten, Richtung};
use crate::rechnen::{self, Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::Duration;

/// Die Vorschau zeigt so viele Tage tageweise.
pub const TAGE: usize = 90;
/// Die Vorschau zeigt so viele Monatsendstände (der laufende Monat ist der erste).
pub const MONATE: usize = 12;
/// So lange wird ein überfälliger, noch offener Termin weiter erwartet.
pub const UEBERFAELLIG_TAGE: i64 = 14;
/// Umbuchungsvorschläge werden auf volle 50 € aufgerundet.
const VORSCHLAG_SCHRITT_CENT: i64 = 5000;

pub const AUFGABE_ENGPASS: &str = "plan.engpass";

/// Namen der Kennzahlen dieses Moduls.
pub mod schluessel {
    pub const FREI_BIS_EINGANG: &str = "frei_bis_eingang";
    pub const NIEDRIGSTER_STAND: &str = "niedrigster_stand";
    pub const HAUSHALTSKONTEN_HEUTE: &str = "haushaltskonten_heute";

    pub fn frei_bis_eingang(konto: Option<i64>) -> String {
        match konto {
            Some(id) => format!("{FREI_BIS_EINGANG}:{id}"),
            None => FREI_BIS_EINGANG.into(),
        }
    }
    pub fn niedrigster_stand(konto: Option<i64>) -> String {
        match konto {
            Some(id) => format!("{NIEDRIGSTER_STAND}:{id}"),
            None => NIEDRIGSTER_STAND.into(),
        }
    }
}

/// Woher ein Wert der Vorschau stammt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herkunft {
    /// Schon als Buchung erfasst (vorgemerkt oder gebucht), aber mit späterem Datum.
    Vorgemerkt,
    /// Fester Planposten.
    Geplant,
    /// Gehalt: erwartet, in der Linie „mit Sicherheit“ nur anteilig.
    Erwartet,
    /// Rest eines Budgets, gleichmäßig über die Tage verteilt.
    Geschaetzt,
}

impl Herkunft {
    pub fn als_text(self) -> &'static str {
        match self {
            Herkunft::Vorgemerkt => "vorgemerkt",
            Herkunft::Geplant => "geplant",
            Herkunft::Erwartet => "erwartet",
            Herkunft::Geschaetzt => "geschätzt",
        }
    }
}

/// Eine erwartete Geldbewegung auf einem Konto an einem Tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ereignis {
    /// Tag, an dem die Vorschau die Zahlung erwartet (bei Überfälligem: heute).
    pub datum: Tag,
    /// Ursprünglicher Termin.
    pub faellig: Tag,
    pub konto_id: i64,
    /// Betrag in der Linie „real“; negativ = Geld geht ab.
    pub real: Cent,
    /// Betrag in der Linie „mit Sicherheit“.
    pub sicher: Cent,
    pub text: String,
    pub herkunft: Herkunft,
    pub posten_id: Option<i64>,
    /// Geld, das fest eingeplant hereinkommt (Einnahme oder Zugang einer Umbuchung).
    pub eingang: bool,
    /// Seite einer Umbuchung zwischen eigenen Konten.
    pub umbuchung: bool,
    /// Bei Umbuchungen das jeweils andere Konto.
    pub gegenkonto_id: Option<i64>,
}

/// Verlauf eines Kontos. Stelle 0 der Linien ist das Ende von heute, Stelle n das Ende von heute + n Tagen.
#[derive(Clone, Debug)]
pub struct KontoVerlauf {
    pub konto_id: i64,
    pub name: String,
    pub art: String,
    /// Zählt zur Summe der Haushaltskonten (Haushaltskonto und kein Kredit).
    pub zaehlt: bool,
    /// Kontostand heute – dieselbe Kennzahl wie auf Start und in Konten.
    pub start: Kennzahl,
    pub real: Vec<Cent>,
    pub sicher: Vec<Cent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Linie {
    Real,
    Sicher,
}

#[derive(Clone, Debug)]
pub struct Prognose {
    pub heute: Tag,
    /// Letzter gerechneter Tag: Ende des zwölften Monats.
    pub ende: Tag,
    /// Anteil, mit dem erwartete Gehälter „mit Sicherheit“ zählen.
    pub prozent: i64,
    /// Mindestreserve für die Summe der Haushaltskonten.
    pub reserve: Cent,
    /// Untergrenze je Konto; darunter ist es ein Engpass.
    pub untergrenze: Cent,
    pub bundesland: String,
    pub konten: Vec<KontoVerlauf>,
    /// Alle erwarteten Zahlungen, nach Tag sortiert.
    pub ereignisse: Vec<Ereignis>,
}

fn cent_einstellung(h: &Haushalt, schluessel: &str) -> Ergebnis<Cent> {
    Ok(Cent::new(
        einstellungen::lesen(h, schluessel)?
            .trim()
            .parse::<i64>()
            .unwrap_or(0)
            .max(0),
    ))
}

/// Rechnet die Vorschau ab `heute` bis zum Ende des zwölften Monats.
pub fn erstellen(h: &Haushalt, heute: Tag) -> Ergebnis<Prognose> {
    let prozent = einstellungen::lesen(h, "rechnen.gehaelter_prozent")?
        .trim()
        .parse::<i64>()
        .unwrap_or(90)
        .clamp(0, 100);
    let erster_monat = Monat::von(heute);
    let ende = erster_monat.plus(MONATE as i32 - 1).letzter();
    let tage = (ende - heute).whole_days() as usize;

    let mut stmt = h.conn.prepare(
        "SELECT id, name, art, haushaltskonto FROM konto WHERE aktiv = 1 ORDER BY sortierung, id",
    )?;
    let roh: Vec<(i64, String, String, bool)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let zaehlt = |id: i64| roh.iter().any(|k| k.0 == id && k.3 && k.2 != "kredit");
    let mut ereignisse: Vec<Ereignis> = Vec::new();

    // 1. Buchungen mit späterem Datum (vorgemerkt): stehen noch nicht im Kontostand von heute.
    let mut stmt = h.conn.prepare(
        "SELECT u.konto_id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck
         FROM umsatz u JOIN konto k ON k.id = u.konto_id
         WHERE k.aktiv = 1 AND u.datum > ?1 AND u.datum <= ?2 ORDER BY u.datum, u.id",
    )?;
    let spaeter = stmt.query_map(params![datum::iso(heute), datum::iso(ende)], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    for z in spaeter {
        let (konto_id, tag, betrag, gegenpartei, zweck) = z?;
        let Some(tag) = datum::lesen(&tag) else {
            continue;
        };
        ereignisse.push(Ereignis {
            datum: tag,
            faellig: tag,
            konto_id,
            real: Cent::new(betrag),
            sicher: Cent::new(betrag),
            text: if gegenpartei.trim().is_empty() {
                zweck
            } else {
                gegenpartei
            },
            herkunft: Herkunft::Vorgemerkt,
            posten_id: None,
            eingang: false,
            umbuchung: false,
            gegenkonto_id: None,
        });
    }

    // 2. Planposten
    let erfuellt = Erfuellungen::laden(h)?;
    for p in plan::alle_posten(h)? {
        match p.art {
            Art::Fest => feste_termine(&p, &erfuellt, heute, ende, prozent, &mut ereignisse),
            Art::Budget => budget_tage(h, &p, heute, ende, &mut ereignisse)?,
        }
    }
    // Nur Konten, die es (aktiv) gibt.
    ereignisse.retain(|e| roh.iter().any(|k| k.0 == e.konto_id));
    ereignisse.sort_by(|a, b| {
        (a.datum, a.herkunft == Herkunft::Geschaetzt, a.konto_id).cmp(&(
            b.datum,
            b.herkunft == Herkunft::Geschaetzt,
            b.konto_id,
        ))
    });

    let mut konten = Vec::new();
    for (id, name, art, _) in &roh {
        let start = rechnen::kontostand(h, *id, heute)?;
        let mut real = vec![Cent::NULL; tage + 1];
        let mut sicher = vec![Cent::NULL; tage + 1];
        for e in ereignisse.iter().filter(|e| e.konto_id == *id) {
            let stelle = (e.datum - heute).whole_days() as usize;
            real[stelle] += e.real;
            sicher[stelle] += e.sicher;
        }
        let mut laufend = (Cent::new(start.betrag.cent), Cent::new(start.betrag.cent));
        for stelle in 0..=tage {
            laufend.0 += real[stelle];
            laufend.1 += sicher[stelle];
            real[stelle] = laufend.0;
            sicher[stelle] = laufend.1;
        }
        konten.push(KontoVerlauf {
            konto_id: *id,
            name: name.clone(),
            art: art.clone(),
            zaehlt: zaehlt(*id),
            start,
            real,
            sicher,
        });
    }
    Ok(Prognose {
        heute,
        ende,
        prozent,
        reserve: cent_einstellung(h, "rechnen.mindestreserve_cent")?,
        untergrenze: cent_einstellung(h, "plan.untergrenze_je_konto_cent")?,
        bundesland: einstellungen::lesen(h, "kalender.bundesland")?,
        konten,
        ereignisse,
    })
}

/// Offene Termine eines festen Postens als erwartete Zahlungen. Nach einer Teilzahlung nur der Rest.
fn feste_termine(
    p: &Planposten,
    erfuellt: &Erfuellungen,
    heute: Tag,
    ende: Tag,
    prozent: i64,
    ereignisse: &mut Vec<Ereignis>,
) {
    for t in termine::termine(p, Monat::von(heute).plus(-3), Monat::von(ende)) {
        if t.entfaellt {
            continue;
        }
        let tag = if t.datum > heute {
            t.datum
        } else if (heute - t.datum).whole_days() <= UEBERFAELLIG_TAGE {
            heute
        } else {
            continue;
        };
        if tag > ende {
            continue;
        }
        let mut seiten = vec![(Seite::Quelle, p.konto_id, p.gegenkonto_id)];
        if p.richtung == Richtung::Umbuchung
            && let Some(ziel) = p.gegenkonto_id
        {
            seiten.push((Seite::Ziel, ziel, Some(p.konto_id)));
        }
        for (seite, konto_id, gegenkonto_id) in seiten {
            let rest = erfuellt.stand(p.id, t.monat, seite).offen(t.betrag);
            if rest == Cent::NULL {
                continue;
            }
            let eingang = p.richtung == Richtung::Einnahme || seite == Seite::Ziel;
            let real = if eingang { rest } else { -rest };
            let sicher = if p.gehalt {
                Cent::new(real.als_cent() * prozent / 100)
            } else {
                real
            };
            ereignisse.push(Ereignis {
                datum: tag,
                faellig: t.datum,
                konto_id,
                real,
                sicher,
                text: p.name.clone(),
                herkunft: if p.gehalt {
                    Herkunft::Erwartet
                } else {
                    Herkunft::Geplant
                },
                posten_id: Some(p.id),
                eingang,
                umbuchung: p.richtung == Richtung::Umbuchung,
                gegenkonto_id,
            });
        }
    }
}

/// Budget: Im laufenden Monat der noch nicht verbrauchte Rest über die verbleibenden Tage,
/// in späteren Monaten der Monatsbetrag über alle Tage – centgenau verteilt.
fn budget_tage(
    h: &Haushalt,
    p: &Planposten,
    heute: Tag,
    ende: Tag,
    ereignisse: &mut Vec<Ereignis>,
) -> Ergebnis<()> {
    let laufend = Monat::von(heute);
    let mut monat = laufend;
    while monat <= Monat::von(ende) {
        let dieser = monat;
        monat = monat.plus(1);
        let Some(t) = termine::termin(p, dieser) else {
            continue;
        };
        if t.entfaellt {
            continue;
        }
        let (rest, erster) = if dieser == laufend {
            let verbraucht = abgleich::budget_ist(h, p, dieser)?;
            (verbraucht.offen(t.betrag), heute + Duration::days(1))
        } else {
            (t.betrag, dieser.erster())
        };
        let letzter = dieser.letzter();
        if rest == Cent::NULL || erster > letzter {
            continue;
        }
        let anzahl = (letzter - erster).whole_days() as usize + 1;
        let teile = rest.aufteilen(&vec![1; anzahl]);
        for (nummer, teil) in teile.into_iter().enumerate() {
            if teil == Cent::NULL {
                continue;
            }
            let tag = erster + Duration::days(nummer as i64);
            ereignisse.push(Ereignis {
                datum: tag,
                faellig: tag,
                konto_id: p.konto_id,
                real: -teil,
                sicher: -teil,
                text: p.name.clone(),
                herkunft: Herkunft::Geschaetzt,
                posten_id: Some(p.id),
                eingang: false,
                umbuchung: false,
                gegenkonto_id: None,
            });
        }
    }
    Ok(())
}

impl Prognose {
    pub fn konto(&self, konto_id: i64) -> Option<&KontoVerlauf> {
        self.konten.iter().find(|k| k.konto_id == konto_id)
    }

    /// Gehört das Ereignis zum Bereich? `None` = Summe der Haushaltskonten.
    pub fn gehoert(&self, e: &Ereignis, konto: Option<i64>) -> bool {
        match konto {
            Some(id) => e.konto_id == id,
            None => self.konto(e.konto_id).is_some_and(|k| k.zaehlt),
        }
    }

    /// Stand heute: ein Konto oder die Summe der Haushaltskonten.
    pub fn start(&self, konto: Option<i64>) -> Cent {
        self.konten
            .iter()
            .filter(|k| match konto {
                Some(id) => k.konto_id == id,
                None => k.zaehlt,
            })
            .map(|k| Cent::new(k.start.betrag.cent))
            .sum()
    }

    /// Verlauf einer Linie: ein Konto oder die Summe der Haushaltskonten.
    pub fn verlauf(&self, konto: Option<i64>, linie: Linie) -> Vec<Cent> {
        let tage = (self.ende - self.heute).whole_days() as usize;
        let mut summe = vec![Cent::NULL; tage + 1];
        for k in self.konten.iter().filter(|k| match konto {
            Some(id) => k.konto_id == id,
            None => k.zaehlt,
        }) {
            let werte = match linie {
                Linie::Real => &k.real,
                Linie::Sicher => &k.sicher,
            };
            for (stelle, wert) in werte.iter().enumerate() {
                summe[stelle] += *wert;
            }
        }
        summe
    }

    /// Erwarteter Stand am Ende des Tages.
    pub fn stand_am(&self, konto: Option<i64>, tag: Tag, linie: Linie) -> Option<Cent> {
        let stelle = (tag - self.heute).whole_days();
        if stelle < 0 {
            return None;
        }
        self.verlauf(konto, linie).get(stelle as usize).copied()
    }

    fn tag(&self, stelle: usize) -> Tag {
        self.heute + Duration::days(stelle as i64)
    }

    /// Stände am Monatsende für zwölf Monate: (Monat, real, mit Sicherheit).
    pub fn monatsenden(&self, konto: Option<i64>) -> Vec<(Monat, Cent, Cent)> {
        let real = self.verlauf(konto, Linie::Real);
        let sicher = self.verlauf(konto, Linie::Sicher);
        (0..MONATE as i32)
            .map(|n| {
                let monat = Monat::von(self.heute).plus(n);
                let stelle = (monat.letzter() - self.heute).whole_days() as usize;
                (monat, real[stelle], sicher[stelle])
            })
            .collect()
    }

    /// Rechenweg vom Stand heute bis zum Ende des Tages `stelle` in der Linie „mit Sicherheit“.
    fn weg_bis(&self, konto: Option<i64>, stelle: usize) -> Vec<RechenZeile> {
        let bis = self.tag(stelle);
        let bis_text = datum::anzeigen(bis);
        let dazu: Vec<&Ereignis> = self
            .ereignisse
            .iter()
            .filter(|e| e.datum <= bis && self.gehoert(e, konto))
            .collect();
        let summe = |wahl: &dyn Fn(&Ereignis) -> bool| -> Cent {
            dazu.iter().filter(|e| wahl(e)).map(|e| e.sicher).sum()
        };
        let mut weg = vec![RechenZeile {
            text: format!(
                "Stand heute, {}{}",
                datum::anzeigen(self.heute),
                if konto.is_none() {
                    " (Haushaltskonten zusammen)"
                } else {
                    ""
                }
            ),
            betrag: self.start(konto).into(),
        }];
        let eingaenge = summe(&|e| !e.umbuchung && !e.sicher.ist_negativ());
        let ausgaben = summe(&|e| !e.umbuchung && e.sicher.ist_negativ());
        let umbuchungen = summe(&|e| e.umbuchung);
        if eingaenge != Cent::NULL {
            weg.push(RechenZeile {
                text: format!(
                    "Erwartete Eingänge bis {bis_text} (Gehälter zu {} %)",
                    self.prozent
                ),
                betrag: eingaenge.into(),
            });
        }
        if ausgaben != Cent::NULL {
            weg.push(RechenZeile {
                text: format!("Geplante und geschätzte Ausgaben bis {bis_text}"),
                betrag: ausgaben.into(),
            });
        }
        if umbuchungen != Cent::NULL {
            weg.push(RechenZeile {
                text: format!("Umbuchungen zwischen eigenen Konten bis {bis_text}"),
                betrag: umbuchungen.into(),
            });
        }
        weg
    }
}

/// Der nächste fest eingeplante Geldeingang im Bereich. Für die Summe der Haushaltskonten zählen
/// nur echte Einnahmen, für ein einzelnes Konto auch der Zugang einer Umbuchung.
pub fn naechster_eingang(p: &Prognose, konto: Option<i64>) -> Option<&Ereignis> {
    p.ereignisse
        .iter()
        .filter(|e| e.eingang && p.gehoert(e, konto) && (konto.is_some() || !e.umbuchung))
        .min_by_key(|e| e.datum)
}

#[derive(Clone, Debug)]
pub struct FreiBisEingang {
    pub kennzahl: Kennzahl,
    /// Der Eingang, bis zu dem gerechnet wird (Tag, Name).
    pub eingang: Option<(Tag, String)>,
    /// Kleinster Stand vor dem Eingang und sein Tag.
    pub tiefster: Cent,
    pub tiefster_am: Tag,
}

/// **Frei bis zum nächsten Eingang**: kleinster Stand (mit Sicherheit gerechnet) von heute bis zum
/// Tag vor dem nächsten fest eingeplanten Eingang, abzüglich Reserve. Jede Verpflichtung zählt einmal:
/// Gebuchtes steckt im Kontostand, Geplantes nur mit dem offenen Rest.
/// Wird der Eingang heute erwartet und ist noch nicht gebucht, zählt er nicht mit (Abnahmefall 9).
pub fn frei_bis_eingang(p: &Prognose, konto: Option<i64>) -> FreiBisEingang {
    let sicher = p.verlauf(konto, Linie::Sicher);
    let eingang = naechster_eingang(p, konto);
    let eingang_heute: Cent = match eingang {
        Some(e) if e.datum == p.heute => p
            .ereignisse
            .iter()
            .filter(|x| {
                x.datum == p.heute
                    && x.eingang
                    && p.gehoert(x, konto)
                    && (konto.is_some() || !x.umbuchung)
            })
            .map(|x| x.sicher)
            .sum(),
        _ => Cent::NULL,
    };
    let letzte_stelle = match eingang {
        Some(e) => ((e.datum - p.heute).whole_days() - 1).max(0) as usize,
        None => TAGE.min(sicher.len() - 1),
    };
    let wert = |stelle: usize| {
        if stelle == 0 {
            sicher[0] - eingang_heute
        } else {
            sicher[stelle]
        }
    };
    let stelle = (0..=letzte_stelle)
        .min_by_key(|s| (wert(*s), *s))
        .unwrap_or(0);
    let tiefster = wert(stelle);
    let grenze = if konto.is_some() {
        p.untergrenze
    } else {
        p.reserve
    };
    let mut rechenweg = p.weg_bis(konto, stelle);
    if stelle == 0 && eingang_heute != Cent::NULL {
        rechenweg.push(RechenZeile {
            text: "Der heute erwartete Eingang ist noch nicht da und zählt nicht mit".into(),
            betrag: (-eingang_heute).into(),
        });
    }
    if grenze != Cent::NULL {
        rechenweg.push(RechenZeile {
            text: if konto.is_some() {
                "Untergrenze je Konto".to_string()
            } else {
                "Mindestreserve".to_string()
            },
            betrag: (-grenze).into(),
        });
    }
    let untertitel = match eingang {
        Some(e) if e.datum == p.heute => format!(
            "{} wird heute erwartet und zählt noch nicht · tiefster Stand heute",
            e.text
        ),
        Some(e) => format!(
            "bis {} am {} · tiefster Stand am {}",
            e.text,
            datum::anzeigen_kurz(e.datum),
            datum::anzeigen_kurz(p.tag(stelle))
        ),
        None => format!("kein Eingang in den nächsten {TAGE} Tagen geplant"),
    };
    FreiBisEingang {
        kennzahl: Kennzahl {
            schluessel: schluessel::frei_bis_eingang(konto),
            titel: "Frei bis zum nächsten Eingang".into(),
            betrag: (tiefster - grenze).into(),
            rechenweg,
            untertitel: Some(untertitel),
        },
        eingang: eingang.map(|e| (e.datum, e.text.clone())),
        tiefster,
        tiefster_am: p.tag(stelle),
    }
}

#[derive(Clone, Debug)]
pub struct NiedrigsterStand {
    pub kennzahl: Kennzahl,
    pub betrag: Cent,
    pub am: Tag,
}

/// **Niedrigster Stand** der nächsten [`TAGE`] Tage (mit Sicherheit gerechnet) mit seinem Tag.
/// Bei gleichem Stand an mehreren Tagen zählt der früheste (Abnahmefall 12).
pub fn niedrigster_stand(p: &Prognose, konto: Option<i64>) -> NiedrigsterStand {
    let sicher = p.verlauf(konto, Linie::Sicher);
    let letzte = TAGE.min(sicher.len() - 1);
    let stelle = (0..=letzte).min_by_key(|s| (sicher[*s], *s)).unwrap_or(0);
    let am = p.tag(stelle);
    NiedrigsterStand {
        kennzahl: Kennzahl {
            schluessel: schluessel::niedrigster_stand(konto),
            titel: format!("Niedrigster Stand in {TAGE} Tagen"),
            betrag: sicher[stelle].into(),
            rechenweg: p.weg_bis(konto, stelle),
            untertitel: Some(if stelle == 0 {
                "heute".to_string()
            } else {
                format!("am {}", datum::anzeigen(am))
            }),
        },
        betrag: sicher[stelle],
        am,
    }
}

/// Vorschlag, einen Engpass mit einer Umbuchung zwischen eigenen Konten zu lösen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Umbuchungsvorschlag {
    pub quelle_id: i64,
    pub quelle: String,
    pub ziel_id: i64,
    pub betrag: Cent,
    /// Spätester Tag für den Auftrag bei der Bank (Bankarbeitstage beachtet), frühestens heute.
    pub spaetestens: Tag,
}

/// Ein Konto fällt unter 0 bzw. unter seine Untergrenze.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engpass {
    pub konto_id: i64,
    pub konto: String,
    /// Erster Tag unter der Grenze.
    pub am: Tag,
    /// Stand an diesem Tag.
    pub stand: Cent,
    /// Tiefster Stand, bis das Konto wieder über der Grenze ist (längstens bis zum Ende der Vorschau).
    pub tiefster: Cent,
    pub tiefster_am: Tag,
    /// Das Konto ist schon heute (vor allen erwarteten Zahlungen) unter der Grenze.
    pub schon_heute: bool,
    /// Die größten Abgänge bis zum Engpass: (Name, Betrag, Tag).
    pub ursachen: Vec<(String, Cent, Tag)>,
    pub vorschlag: Option<Umbuchungsvorschlag>,
}

impl Engpass {
    /// Schlüssel der Aufgabe: je Konto und Engpasstag eine.
    pub fn aufgaben_schluessel(&self) -> String {
        if self.schon_heute {
            format!("{AUFGABE_ENGPASS}:{}:laufend", self.konto_id)
        } else {
            format!(
                "{AUFGABE_ENGPASS}:{}:{}",
                self.konto_id,
                datum::iso(self.am)
            )
        }
    }

    /// „Girokonto Tom fällt am 02.12. auf −146,80 €“
    pub fn titel(&self) -> String {
        if self.schon_heute {
            format!("{} steht heute bei {}", self.konto, self.stand.anzeigen())
        } else {
            format!(
                "{} fällt am {} auf {}",
                self.konto,
                datum::anzeigen_kurz(self.am),
                self.stand.anzeigen()
            )
        }
    }

    /// Warum es eng wird, in einem Satz.
    pub fn grund(&self, start: Cent) -> String {
        if self.ursachen.is_empty() {
            return format!("Das Konto steht heute bei {}.", start.anzeigen());
        }
        let teile: Vec<String> = self
            .ursachen
            .iter()
            .map(|(name, betrag, tag)| {
                format!(
                    "{name} {} ({})",
                    betrag.betrag().anzeigen(),
                    datum::anzeigen_kurz(*tag)
                )
            })
            .collect();
        let liste = match teile.split_last() {
            Some((letzter, davor)) if !davor.is_empty() => {
                format!("{} und {letzter}", davor.join(", "))
            }
            _ => teile.join(""),
        };
        format!(
            "{liste} {} auf {} Guthaben.",
            if teile.len() == 1 {
                "trifft"
            } else {
                "treffen"
            },
            start.anzeigen()
        )
    }

    /// „200,00 € vom Konto „Tagesgeld“ auf „Girokonto Tom“ umbuchen“ oder der Hinweis, dass es keinen Vorschlag gibt.
    pub fn vorschlag_text(&self) -> String {
        match &self.vorschlag {
            Some(v) => format!(
                "{} von „{}“ auf „{}“ umbuchen",
                v.betrag.anzeigen(),
                v.quelle,
                self.konto
            ),
            None => "Kein anderes Konto hat genug freies Geld für eine Umbuchung.".into(),
        }
    }

    /// „spätestens Dienstag, 01.12.2026“ – mit Hinweis auf den Bankarbeitstag.
    pub fn termin_text(&self, heute: Tag) -> Option<String> {
        self.vorschlag.as_ref().map(|v| {
            if v.spaetestens <= heute {
                format!(
                    "spätestens heute, {} – die Bank braucht einen Bankarbeitstag",
                    datum::anzeigen(v.spaetestens)
                )
            } else {
                format!(
                    "spätestens {}, {} – die Bank braucht einen Bankarbeitstag",
                    crate::ansicht::wochentag(v.spaetestens),
                    datum::anzeigen(v.spaetestens)
                )
            }
        })
    }
}

/// Kann dieses Konto ins Minus rutschen, sodass eine Umbuchung hilft? (Nicht: Kreditkarte, Bargeld, Kredit.)
fn engpass_moeglich(art: &str) -> bool {
    matches!(art, "giro" | "tagesgeld" | "betrieb")
}

/// **Engpässe**: je Konto der erste Tag der nächsten [`TAGE`] Tage unter der Untergrenze
/// (mit Sicherheit gerechnet), mit Umbuchungsvorschlag von einem Konto mit genug freiem Geld.
pub fn engpaesse(p: &Prognose) -> Vec<Engpass> {
    let mut liste = Vec::new();
    for k in p.konten.iter().filter(|k| engpass_moeglich(&k.art)) {
        let letzte = TAGE.min(k.sicher.len() - 1);
        let Some(erste) = (0..=letzte).find(|s| k.sicher[*s] < p.untergrenze) else {
            continue;
        };
        let mut tiefste = erste;
        for stelle in erste..=letzte {
            if k.sicher[stelle] >= p.untergrenze {
                break;
            }
            if k.sicher[stelle] < k.sicher[tiefste] {
                tiefste = stelle;
            }
        }
        let am = p.tag(erste);
        let fehlt = p.untergrenze - k.sicher[tiefste];
        let aufgerundet = Cent::new(
            (fehlt.als_cent() + VORSCHLAG_SCHRITT_CENT - 1) / VORSCHLAG_SCHRITT_CENT
                * VORSCHLAG_SCHRITT_CENT,
        );
        // Quelle: Girokonto vor Tagesgeld, dann das mit dem meisten freien Geld.
        // Frei ist, was in der ganzen Vorschau über der Untergrenze bleibt.
        let mut quellen: Vec<(&KontoVerlauf, Cent)> = p
            .konten
            .iter()
            .filter(|q| {
                q.konto_id != k.konto_id
                    && q.zaehlt
                    && matches!(q.art.as_str(), "giro" | "tagesgeld")
            })
            .map(|q| {
                let tief = q.sicher[..=TAGE.min(q.sicher.len() - 1)]
                    .iter()
                    .copied()
                    .min()
                    .unwrap_or(Cent::NULL);
                (q, tief - p.untergrenze)
            })
            .collect();
        quellen.sort_by(|a, b| {
            (a.0.art != "giro", std::cmp::Reverse(a.1))
                .cmp(&(b.0.art != "giro", std::cmp::Reverse(b.1)))
        });
        let vorschlag = [aufgerundet, fehlt].into_iter().find_map(|betrag| {
            quellen
                .iter()
                .find(|(_, frei)| *frei >= betrag)
                .map(|(q, _)| Umbuchungsvorschlag {
                    quelle_id: q.konto_id,
                    quelle: q.name.clone(),
                    ziel_id: k.konto_id,
                    betrag,
                    spaetestens: kalender::spaetester_auftrag(am, &p.bundesland).max(p.heute),
                })
        });
        let mut ursachen: Vec<(String, Cent, Tag)> = p
            .ereignisse
            .iter()
            .filter(|e| e.konto_id == k.konto_id && e.datum <= am && e.sicher.ist_negativ())
            .filter(|e| e.herkunft != Herkunft::Geschaetzt)
            .map(|e| (e.text.clone(), e.sicher, e.faellig))
            .collect();
        ursachen.sort_by_key(|u| u.1);
        ursachen.truncate(3);
        ursachen.sort_by_key(|u| u.2);
        liste.push(Engpass {
            konto_id: k.konto_id,
            konto: k.name.clone(),
            am,
            stand: k.sicher[erste],
            tiefster: k.sicher[tiefste],
            tiefster_am: p.tag(tiefste),
            schon_heute: Cent::new(k.start.betrag.cent) < p.untergrenze,
            ursachen,
            vorschlag,
        });
    }
    liste
}

/// Meldet jeden Engpass als Aufgabe „Zu erledigen“ (mit Umbuchungsvorschlag als Ein-Klick-Antwort)
/// und erledigt Engpass-Aufgaben, deren Engpass es nicht mehr gibt.
/// Ohne Schreibrecht passiert nichts.
pub fn engpaesse_melden(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let mut stmt = h
        .conn
        .prepare("SELECT schluessel FROM aufgabe WHERE art = ?1 AND status = 'offen'")?;
    let bisher: Vec<String> = stmt
        .query_map(params![AUFGABE_ENGPASS], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut aktuell = Vec::new();
    if plan::hat_plan(h)? {
        let p = erstellen(h, heute)?;
        for e in engpaesse(&p) {
            let schluessel = e.aufgaben_schluessel();
            let start = p
                .konto(e.konto_id)
                .map(|k| Cent::new(k.start.betrag.cent))
                .unwrap_or_default();
            let mut text = e.grund(start);
            let mut antworten = Vec::new();
            match &e.vorschlag {
                Some(v) => {
                    text.push_str(&format!(
                        " Vorschlag: {}, {}.",
                        e.vorschlag_text(),
                        e.termin_text(heute).unwrap_or_default()
                    ));
                    antworten.push(Antwort {
                        kennung: plan::ANTWORT_UMBUCHUNG_VORMERKEN.into(),
                        text: "Umbuchung vormerken".into(),
                    });
                    h.conn.execute(
                        "INSERT INTO plan_vorschlag(schluessel, quelle_konto_id, ziel_konto_id, betrag_cent, datum)
                         VALUES (?1, ?2, ?3, ?4, ?5)
                         ON CONFLICT(schluessel) DO UPDATE SET quelle_konto_id = excluded.quelle_konto_id,
                            ziel_konto_id = excluded.ziel_konto_id, betrag_cent = excluded.betrag_cent,
                            datum = excluded.datum",
                        params![
                            schluessel,
                            v.quelle_id,
                            v.ziel_id,
                            v.betrag.als_cent(),
                            datum::iso(v.spaetestens)
                        ],
                    )?;
                }
                None => {
                    text.push(' ');
                    text.push_str(&e.vorschlag_text());
                    h.conn.execute(
                        "DELETE FROM plan_vorschlag WHERE schluessel = ?1",
                        params![schluessel],
                    )?;
                }
            }
            antworten.push(Antwort {
                kennung: plan::ANTWORT_ANDERS_LOESEN.into(),
                text: "Anders lösen".into(),
            });
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &schluessel,
                    art: AUFGABE_ENGPASS,
                    titel: &e.titel(),
                    text: &text,
                    wichtig: true,
                    faellig: Some(e.vorschlag.as_ref().map(|v| v.spaetestens).unwrap_or(e.am)),
                    bezug: Some(Bezug {
                        art: "konto".into(),
                        id: e.konto_id,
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

/// Kennzahl „Frei bis zum nächsten Eingang“ für den Start. Ohne Plan gibt es keine – lieber eine
/// Lücke als eine erfundene Zahl.
pub fn start_kennzahl(h: &Haushalt, heute: Tag) -> Ergebnis<Option<Kennzahl>> {
    if !plan::hat_plan(h)? {
        return Ok(None);
    }
    Ok(Some(frei_bis_eingang(&erstellen(h, heute)?, None).kennzahl))
}
