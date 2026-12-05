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
pub mod band;
pub mod schaetzung;

use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::geld::Cent;
use crate::plan::abgleich::{self, Erfuellungen, IstStand, Seite};
use crate::plan::kalender::{self, Monat};
use crate::plan::ruecklagen::{self, TopfDaten};
use crate::plan::termine;
use crate::plan::{self, Art, NeuerPlanposten, Planposten, Richtung};
use crate::rechnen::{self, Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use std::collections::HashMap;
use time::Duration;

/// Die Vorschau zeigt so viele Tage tageweise.
pub const TAGE: usize = 90;
/// Die Vorschau zeigt so viele Monatsendstände (der laufende Monat ist der erste).
pub const MONATE: usize = 12;
/// Schritt 8 · P: Prognose „Kontostand in 3, 6 und 12 Monaten“.
pub const HORIZONTE: [i32; 3] = [3, 6, 12];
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
    /// Von einem Szenario „Was wäre wenn“ geändert oder hinzugefügt.
    pub simuliert: bool,
    /// Variable Ausgabe ohne Budget, aus den letzten Monaten geschätzt.
    pub aus_historie: bool,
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
    /// Bleibt nach einer Anschaffung weniger als das frei, gilt sie als „tragbar, aber knapp“.
    pub knapp: Cent,
    pub bundesland: String,
    pub konten: Vec<KontoVerlauf>,
    /// Alle erwarteten Zahlungen, nach Tag sortiert.
    pub ereignisse: Vec<Ereignis>,
    /// Zweckgebundenes Geld (Rücklagentöpfe, im Szenario auch eine zusätzliche Sparrate).
    pub bindungen: Vec<Bindung>,
    /// Gesetzt bei einem Szenario: Seine Kennzahlen heißen „szenario:<kennung>:…“.
    pub kennung: Option<String>,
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

/// Eine Änderung „Was wäre wenn“. Sie wirkt nur auf die gerechnete Vorschau, nie auf den Plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aenderung {
    /// Der nächste offene Termin des Postens kommt so viele Tage später (negativ: früher).
    Verschieben { posten_id: i64, tage: i64 },
    /// Der Posten fällt weg: nur in diesem Monat oder ab diesem Monat für immer.
    Ausblenden {
        posten_id: i64,
        ab: Monat,
        nur_monat: bool,
    },
    /// Ab diesem Monat gilt ein anderer Betrag.
    Betrag {
        posten_id: i64,
        ab: Monat,
        betrag: Cent,
    },
    /// Ab diesem Monat wird jeden Monat zusätzlich etwas zurückgelegt. Mit Zielkonto wird es am
    /// Monatsersten dorthin umgebucht. Das Zurückgelegte gilt als gebunden, nicht als frei.
    Sparrate {
        name: String,
        konto_id: i64,
        gegenkonto_id: Option<i64>,
        ab: Monat,
        betrag: Cent,
    },
    /// Eine einmalige Ausgabe (oder Einnahme) an einem Tag.
    Einmalig {
        name: String,
        konto_id: i64,
        datum: Tag,
        betrag: Cent,
        einnahme: bool,
    },
    /// Ein Kauf auf Raten: eine Rate je Monat, die erste am Tag `erste`.
    Raten {
        name: String,
        konto_id: i64,
        erste: Tag,
        raten: Vec<Cent>,
    },
    /// Schritt 8 · P: Ein neuer regelmäßiger Posten (z. B. ein neues Abo oder eine zusätzliche Einnahme).
    Neu { angaben: NeuerPlanposten },
}

/// Erfundene Posten eines Szenarios haben Nummern ab hier abwärts, geschätzte Posten −1, −2, …
const SIMULIERT_AB: i64 = -1_000_000;
/// Für eine Schätzung aus der Historie braucht es mindestens so viele volle Monate – ein Monat ist kein Muster.
pub const SCHAETZUNG_MINDESTENS_MONATE: usize = 2;

/// Geld, das auf einem Konto liegt, aber einen Zweck hat – Tag für Tag über die ganze Vorschau.
#[derive(Clone, Debug)]
pub struct Bindung {
    /// Rücklagentopf; fehlt bei der Sparrate eines Szenarios.
    pub topf_id: Option<i64>,
    pub name: String,
    pub konto_id: i64,
    /// Gebundener Betrag am Ende jedes Tages (Stelle 0 = heute).
    pub werte: Vec<Cent>,
    pub simuliert: bool,
}

#[derive(Clone, Debug)]
struct KontoStart {
    id: i64,
    name: String,
    art: String,
    zaehlt: bool,
    start: Kennzahl,
}

/// Alles, was die Vorschau aus der Datei braucht. Einmal laden, dann beliebig oft rechnen –
/// der echte Plan und jedes Szenario laufen durch dieselbe Rechnung ([`Grundlage::prognose`]).
pub struct Grundlage {
    pub heute: Tag,
    pub ende: Tag,
    prozent: i64,
    reserve: Cent,
    untergrenze: Cent,
    knapp: Cent,
    bundesland: String,
    konten: Vec<KontoStart>,
    vorgemerkt: Vec<Ereignis>,
    pub posten: Vec<Planposten>,
    erfuellt: Erfuellungen,
    /// Verbrauch der Budgets (und geschätzten Posten) im laufenden Monat.
    budget_ist: HashMap<i64, IstStand>,
    /// Aus der Historie geschätzte variable Ausgaben ohne Budget.
    geschaetzt: Vec<Planposten>,
    pub toepfe: Vec<TopfDaten>,
    /// Kategorie „Umbuchung“: Ein Ausgabe-Posten mit ihr ist eine Umbuchung zu einem eigenen Konto
    /// außerhalb des Programms (Depot) – Geld geht ab, ist aber keine Ausgabe.
    umbuchung_kategorie: Option<i64>,
}

/// Letzter Tag der üblichen Vorschau: Ende des zwölften Monats (der laufende Monat ist der erste).
pub fn standard_ende(heute: Tag) -> Tag {
    Monat::von(heute).plus(MONATE as i32 - 1).letzter()
}

/// Derselbe Tag `n` Monate später; gibt es ihn nicht (31. im April, 29.02. außerhalb eines
/// Schaltjahrs), der letzte Tag jenes Monats.
pub fn in_monaten(heute: Tag, n: i32) -> Tag {
    Monat::von(heute).plus(n).tag(heute.day())
}

/// Letzter Tag der Prognose „in 3, 6, 12 Monaten“: mindestens heute + 12 Monate.
pub fn prognose_ende(heute: Tag) -> Tag {
    standard_ende(heute).max(in_monaten(heute, HORIZONTE[HORIZONTE.len() - 1]))
}

impl Grundlage {
    pub fn laden(h: &Haushalt, heute: Tag) -> Ergebnis<Grundlage> {
        Grundlage::laden_bis(h, heute, standard_ende(heute))
    }

    /// Wie [`Grundlage::laden`], aber bis zu einem anderen letzten Tag (nie früher als das übliche Ende).
    /// Werte bis zum üblichen Ende sind dieselben – es ist dieselbe Rechnung, nur länger.
    pub fn laden_bis(h: &Haushalt, heute: Tag, ende: Tag) -> Ergebnis<Grundlage> {
        let ende = ende.max(standard_ende(heute));
        let prozent = einstellungen::lesen(h, "rechnen.gehaelter_prozent")?
            .trim()
            .parse::<i64>()
            .unwrap_or(90)
            .clamp(0, 100);
        let mut stmt = h.conn.prepare(
            "SELECT id, name, art, haushaltskonto FROM konto WHERE aktiv = 1 ORDER BY sortierung, id",
        )?;
        let roh: Vec<(i64, String, String, bool)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<_, _>>()?;
        let mut konten = Vec::new();
        for (id, name, art, haushaltskonto) in roh {
            konten.push(KontoStart {
                id,
                zaehlt: haushaltskonto && art != "kredit",
                name,
                art,
                start: rechnen::kontostand(h, id, heute)?,
            });
        }

        // Buchungen mit späterem Datum (vorgemerkt): stehen noch nicht im Kontostand von heute.
        let mut vorgemerkt = Vec::new();
        // Eine schon erkannte Umbuchung (Paar oder Kategorie „Umbuchung“) bleibt auch hier eine
        // Umbuchung: Sie steht im Rechenweg nicht unter Ausgaben oder Eingängen.
        let mut stmt = h.conn.prepare(
            "SELECT u.konto_id, u.datum, u.betrag_cent, u.gegenpartei, u.verwendungszweck,
                    u.gegenbuchung_id IS NOT NULL OR COALESCE(kat.kennung, '') = 'umbuchung',
                    g.konto_id
             FROM umsatz u JOIN konto k ON k.id = u.konto_id
             LEFT JOIN kategorie kat ON kat.id = u.kategorie_id
             LEFT JOIN umsatz g ON g.id = u.gegenbuchung_id
             WHERE k.aktiv = 1 AND u.datum > ?1 AND u.datum <= ?2 ORDER BY u.datum, u.id",
        )?;
        let spaeter = stmt.query_map(params![datum::iso(heute), datum::iso(ende)], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, bool>(5)?,
                r.get::<_, Option<i64>>(6)?,
            ))
        })?;
        for z in spaeter {
            let (konto_id, tag, betrag, gegenpartei, zweck, umbuchung, gegenkonto_id) = z?;
            let Some(tag) = datum::lesen(&tag) else {
                continue;
            };
            vorgemerkt.push(Ereignis {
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
                umbuchung,
                gegenkonto_id,
                simuliert: false,
                aus_historie: false,
            });
        }

        // S2 (Schritt 3): offene Forderungen und geplante Entnahmen der Betriebe (Abnahmefall 15).
        vorgemerkt.extend(crate::betrieb::prognose_ereignisse(h, heute, ende)?);

        let posten = plan::alle_posten(h)?;
        let laufend = Monat::von(heute);
        let mut budget_ist = HashMap::new();
        for p in posten.iter().filter(|p| p.art == Art::Budget) {
            budget_ist.insert(p.id, abgleich::budget_ist(h, p, laufend)?);
        }
        let geschaetzt = schaetzung::aus_historie(h, heute, &posten)?;
        for p in &geschaetzt {
            budget_ist.insert(p.id, abgleich::budget_ist(h, p, laufend)?);
        }
        Ok(Grundlage {
            heute,
            ende,
            prozent,
            reserve: cent_einstellung(h, "rechnen.mindestreserve_cent")?,
            untergrenze: cent_einstellung(h, "plan.untergrenze_je_konto_cent")?,
            knapp: cent_einstellung(h, "plan.knapp_unter_cent")?,
            bundesland: einstellungen::lesen(h, "kalender.bundesland")?,
            konten,
            vorgemerkt,
            posten,
            erfuellt: Erfuellungen::laden(h)?,
            budget_ist,
            geschaetzt,
            toepfe: ruecklagen::alle(h)?,
            umbuchung_kategorie: crate::kategorien::id_von(h, crate::kategorien::UMBUCHUNG).ok(),
        })
    }

    pub fn konto_name(&self, id: i64) -> Option<&str> {
        self.konten
            .iter()
            .find(|k| k.id == id)
            .map(|k| k.name.as_str())
    }

    /// Rechnet die Vorschau: den echten Plan (ohne Änderungen) oder ein Szenario.
    /// `kennung` unterscheidet die Kennzahlen eines Szenarios von den echten (z. B. „entwurf“ oder „3“).
    pub fn prognose(&self, aenderungen: &[Aenderung], kennung: Option<&str>) -> Prognose {
        let heute = self.heute;
        let ende = self.ende;
        let tage = (ende - heute).whole_days() as usize;
        let mut posten = self.posten.clone();
        let mut verschoben: HashMap<i64, i64> = HashMap::new();
        // Posten → ab welchem Tag seine Termine als simuliert gelten.
        let mut simuliert_ab: HashMap<i64, Tag> = HashMap::new();
        let mut sparraten: Vec<(String, i64, Monat, Cent)> = Vec::new();
        for (nummer, a) in aenderungen.iter().enumerate() {
            let neue_id = SIMULIERT_AB - nummer as i64;
            match a {
                Aenderung::Verschieben { posten_id, tage } => {
                    *verschoben.entry(*posten_id).or_default() += *tage;
                }
                Aenderung::Ausblenden {
                    posten_id,
                    ab,
                    nur_monat,
                } => {
                    let Some(p) = posten.iter_mut().find(|p| p.id == *posten_id) else {
                        continue;
                    };
                    if *nur_monat {
                        p.ausnahmen.retain(|x| x.monat != *ab);
                        p.ausnahmen.push(plan::Ausnahme {
                            monat: *ab,
                            entfaellt: true,
                            betrag: None,
                            datum: None,
                        });
                    } else {
                        let letzter = ab.erster() - Duration::days(1);
                        p.angaben.bis = Some(p.bis.map_or(letzter, |b| b.min(letzter)));
                    }
                }
                Aenderung::Betrag {
                    posten_id,
                    ab,
                    betrag,
                } => {
                    let Some(p) = posten.iter_mut().find(|p| p.id == *posten_id) else {
                        continue;
                    };
                    p.aenderungen.retain(|(tag, _)| *tag != ab.erster());
                    p.aenderungen.push((ab.erster(), *betrag));
                    p.aenderungen.sort_by_key(|x| x.0);
                    let ab_tag = simuliert_ab.entry(p.id).or_insert(ab.erster());
                    *ab_tag = (*ab_tag).min(ab.erster());
                }
                Aenderung::Sparrate {
                    name,
                    konto_id,
                    gegenkonto_id,
                    ab,
                    betrag,
                } => {
                    if let Some(ziel) = gegenkonto_id {
                        posten.push(Planposten {
                            id: neue_id,
                            angaben: plan::NeuerPlanposten {
                                gegenkonto_id: Some(*ziel),
                                ..plan::NeuerPlanposten::monatlich(
                                    name,
                                    *konto_id,
                                    Richtung::Umbuchung,
                                    *betrag,
                                    1,
                                    ab.erster(),
                                )
                            },
                            herkunft: "simuliert".into(),
                            aenderungen: Vec::new(),
                            ausnahmen: Vec::new(),
                        });
                        simuliert_ab.insert(neue_id, Tag::MIN);
                    }
                    sparraten.push((
                        name.clone(),
                        gegenkonto_id.unwrap_or(*konto_id),
                        *ab,
                        *betrag,
                    ));
                }
                Aenderung::Einmalig {
                    name,
                    konto_id,
                    datum,
                    betrag,
                    einnahme,
                } => {
                    posten.push(Planposten {
                        id: neue_id,
                        angaben: plan::NeuerPlanposten {
                            rhythmus: plan::Rhythmus::Einmalig,
                            ..plan::NeuerPlanposten::monatlich(
                                name,
                                *konto_id,
                                if *einnahme {
                                    Richtung::Einnahme
                                } else {
                                    Richtung::Ausgabe
                                },
                                *betrag,
                                datum.day(),
                                *datum,
                            )
                        },
                        herkunft: "simuliert".into(),
                        aenderungen: Vec::new(),
                        ausnahmen: Vec::new(),
                    });
                    simuliert_ab.insert(neue_id, Tag::MIN);
                }
                Aenderung::Raten {
                    name,
                    konto_id,
                    erste,
                    raten,
                } => {
                    let Some(rate) = raten.first() else {
                        continue;
                    };
                    let erster_monat = Monat::von(*erste);
                    let letzter_monat = erster_monat.plus(raten.len() as i32 - 1);
                    posten.push(Planposten {
                        id: neue_id,
                        angaben: plan::NeuerPlanposten {
                            bis: Some(letzter_monat.letzter()),
                            ..plan::NeuerPlanposten::monatlich(
                                name,
                                *konto_id,
                                Richtung::Ausgabe,
                                *rate,
                                erste.day(),
                                *erste,
                            )
                        },
                        herkunft: "simuliert".into(),
                        aenderungen: Vec::new(),
                        ausnahmen: raten
                            .iter()
                            .enumerate()
                            .filter(|(_, r)| *r != rate)
                            .map(|(n, r)| plan::Ausnahme {
                                monat: erster_monat.plus(n as i32),
                                entfaellt: false,
                                betrag: Some(*r),
                                datum: None,
                            })
                            .collect(),
                    });
                    simuliert_ab.insert(neue_id, Tag::MIN);
                }
                Aenderung::Neu { angaben } => {
                    posten.push(Planposten {
                        id: neue_id,
                        angaben: angaben.clone(),
                        herkunft: "simuliert".into(),
                        aenderungen: Vec::new(),
                        ausnahmen: Vec::new(),
                    });
                    simuliert_ab.insert(neue_id, Tag::MIN);
                }
            }
        }

        let mut ereignisse = self.vorgemerkt.clone();
        for p in posten.iter().chain(self.geschaetzt.iter()) {
            let beginn = ereignisse.len();
            match p.art {
                Art::Fest => feste_termine(
                    p,
                    self.umbuchung_kategorie,
                    &self.erfuellt,
                    heute,
                    ende,
                    self.prozent,
                    &mut ereignisse,
                ),
                Art::Budget => budget_tage(
                    p,
                    self.budget_ist.get(&p.id).copied().unwrap_or_default(),
                    heute,
                    ende,
                    &mut ereignisse,
                ),
            }
            if let Some(ab) = simuliert_ab.get(&p.id) {
                for e in ereignisse[beginn..].iter_mut().filter(|e| e.faellig >= *ab) {
                    e.simuliert = true;
                }
            }
            // Verschieben: nur der nächste offene Termin (bei Umbuchungen beide Seiten).
            if let Some(um) = verschoben.get(&p.id).copied()
                && let Some(naechster) = ereignisse[beginn..].iter().map(|e| e.faellig).min()
            {
                for e in ereignisse[beginn..]
                    .iter_mut()
                    .filter(|e| e.faellig == naechster)
                {
                    e.datum = (e.datum + Duration::days(um)).max(heute);
                    e.faellig = e.datum;
                    e.simuliert = true;
                }
                let behalten: Vec<Ereignis> = ereignisse
                    .drain(beginn..)
                    .filter(|e| e.datum <= ende)
                    .collect();
                ereignisse.extend(behalten);
            }
        }
        // Nur Konten, die es (aktiv) gibt.
        ereignisse.retain(|e| self.konten.iter().any(|k| k.id == e.konto_id));
        ereignisse.sort_by(|a, b| {
            (a.datum, a.herkunft == Herkunft::Geschaetzt, a.konto_id).cmp(&(
                b.datum,
                b.herkunft == Herkunft::Geschaetzt,
                b.konto_id,
            ))
        });

        let mut konten = Vec::new();
        for k in &self.konten {
            let mut real = vec![Cent::NULL; tage + 1];
            let mut sicher = vec![Cent::NULL; tage + 1];
            for e in ereignisse.iter().filter(|e| e.konto_id == k.id) {
                let stelle = (e.datum - heute).whole_days() as usize;
                real[stelle] += e.real;
                sicher[stelle] += e.sicher;
            }
            let mut laufend = (
                Cent::new(k.start.betrag.cent),
                Cent::new(k.start.betrag.cent),
            );
            for stelle in 0..=tage {
                laufend.0 += real[stelle];
                laufend.1 += sicher[stelle];
                real[stelle] = laufend.0;
                sicher[stelle] = laufend.1;
            }
            konten.push(KontoVerlauf {
                konto_id: k.id,
                name: k.name.clone(),
                art: k.art.clone(),
                zaehlt: k.zaehlt,
                start: k.start.clone(),
                real,
                sicher,
            });
        }

        // Zweckgebundenes Geld: Bestand jedes Topfs Tag für Tag. Die erwartete Zahlung der verknüpften
        // geplanten Ausgabe löst die Bindung an ihrem Tag – so zählt dieselbe Verpflichtung nicht doppelt.
        let mut bindungen = Vec::new();
        for t in self
            .toepfe
            .iter()
            .filter(|t| self.konten.iter().any(|k| k.id == t.topf.konto_id))
        {
            let geplant: Vec<(Tag, Cent)> = match t.topf.planposten_id {
                Some(id) => ereignisse
                    .iter()
                    .filter(|e| e.posten_id == Some(id) && !e.eingang)
                    .map(|e| (e.datum, -e.sicher))
                    .collect(),
                None => Vec::new(),
            };
            bindungen.push(Bindung {
                topf_id: Some(t.topf.id),
                name: t.topf.name.clone(),
                konto_id: t.topf.konto_id,
                werte: t.verlauf(heute, ende, &geplant),
                simuliert: false,
            });
        }
        for (name, konto_id, ab, betrag) in sparraten {
            let mut werte = vec![Cent::NULL; tage + 1];
            let mut summe = Cent::NULL;
            for (stelle, wert) in werte.iter_mut().enumerate() {
                let tag = heute + Duration::days(stelle as i64);
                if stelle > 0 && tag.day() == 1 && Monat::von(tag) >= ab {
                    summe += betrag;
                }
                *wert = summe;
            }
            bindungen.push(Bindung {
                topf_id: None,
                name,
                konto_id,
                werte,
                simuliert: true,
            });
        }

        Prognose {
            heute,
            ende,
            prozent: self.prozent,
            reserve: self.reserve,
            untergrenze: self.untergrenze,
            knapp: self.knapp,
            bundesland: self.bundesland.clone(),
            konten,
            ereignisse,
            bindungen,
            kennung: kennung.map(str::to_string),
        }
    }
}

/// Rechnet die Vorschau ab `heute` bis zum Ende des zwölften Monats.
pub fn erstellen(h: &Haushalt, heute: Tag) -> Ergebnis<Prognose> {
    Ok(Grundlage::laden(h, heute)?.prognose(&[], None))
}

/// Offene Termine eines festen Postens als erwartete Zahlungen. Nach einer Teilzahlung nur der Rest.
fn feste_termine(
    p: &Planposten,
    umbuchung_kategorie: Option<i64>,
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
                umbuchung: p.richtung == Richtung::Umbuchung
                    || (p.richtung == Richtung::Ausgabe
                        && p.kategorie_id.is_some()
                        && p.kategorie_id == umbuchung_kategorie),
                gegenkonto_id,
                simuliert: false,
                aus_historie: false,
            });
        }
    }
}

/// Budget: Im laufenden Monat der noch nicht verbrauchte Rest über die verbleibenden Tage,
/// in späteren Monaten der Monatsbetrag über alle Tage – centgenau verteilt.
/// Genauso laufen die aus der Historie geschätzten Ausgaben (Posten mit negativer Nummer).
fn budget_tage(
    p: &Planposten,
    verbraucht: IstStand,
    heute: Tag,
    ende: Tag,
    ereignisse: &mut Vec<Ereignis>,
) {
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
                simuliert: false,
                aus_historie: p.herkunft == "geschaetzt",
            });
        }
    }
}

impl Prognose {
    pub fn konto(&self, konto_id: i64) -> Option<&KontoVerlauf> {
        self.konten.iter().find(|k| k.konto_id == konto_id)
    }

    /// Name einer Kennzahl: im echten Plan unverändert, im Szenario mit „szenario:<kennung>:“ davor –
    /// damit eine simulierte Zahl nie denselben Namen trägt wie die echte.
    pub fn kennzahl_name(&self, name: String) -> String {
        match &self.kennung {
            Some(k) => format!("szenario:{k}:{name}"),
            None => name,
        }
    }

    /// Die Bindungen im Bereich: ein Konto oder alle Haushaltskonten.
    pub fn bindungen_in(&self, konto: Option<i64>) -> impl Iterator<Item = &Bindung> {
        self.bindungen.iter().filter(move |b| match konto {
            Some(id) => b.konto_id == id,
            None => self.konto(b.konto_id).is_some_and(|k| k.zaehlt),
        })
    }

    /// Zweckgebundenes Geld im Bereich am Ende des Tages `stelle`.
    pub fn gebunden(&self, konto: Option<i64>, stelle: usize) -> Cent {
        self.bindungen_in(konto)
            .map(|b| b.werte.get(stelle).copied().unwrap_or_default())
            .sum()
    }

    /// Mindestreserve (Summe) oder Untergrenze (einzelnes Konto).
    pub fn grenze(&self, konto: Option<i64>) -> Cent {
        if konto.is_some() {
            self.untergrenze
        } else {
            self.reserve
        }
    }

    /// **Spielraum**: was im Bereich zwischen zwei Tagen mindestens frei bleibt – Stand „mit Sicherheit“
    /// minus zweckgebundenes Geld minus Reserve bzw. Untergrenze – und die Stelle des knappsten Tags
    /// (bei Gleichstand der früheste).
    pub fn spielraum(&self, konto: Option<i64>, von: usize, bis: usize) -> (Cent, usize) {
        let sicher = self.verlauf(konto, Linie::Sicher);
        let bis = bis.min(sicher.len() - 1);
        let von = von.min(bis);
        let grenze = self.grenze(konto);
        (von..=bis)
            .map(|s| (sicher[s] - self.gebunden(konto, s) - grenze, s))
            .min()
            .unwrap_or((Cent::NULL, von))
    }

    pub fn stelle(&self, tag: Tag) -> usize {
        (tag - self.heute).whole_days().max(0) as usize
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

    pub fn tag(&self, stelle: usize) -> Tag {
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
    // Gebundenes Geld (Rücklagen) ist nicht frei: Gesucht ist der Tag, an dem am wenigsten frei ist.
    let stelle = (0..=letzte_stelle)
        .min_by_key(|s| (wert(*s) - p.gebunden(konto, *s), *s))
        .unwrap_or(0);
    let tiefster = wert(stelle);
    let gebunden = p.gebunden(konto, stelle);
    let grenze = p.grenze(konto);
    let mut rechenweg = p.weg_bis(konto, stelle);
    if stelle == 0 && eingang_heute != Cent::NULL {
        rechenweg.push(RechenZeile {
            text: "Der heute erwartete Eingang ist noch nicht da und zählt nicht mit".into(),
            betrag: (-eingang_heute).into(),
        });
    }
    for b in p.bindungen_in(konto) {
        let wert = b.werte.get(stelle).copied().unwrap_or_default();
        if wert != Cent::NULL {
            rechenweg.push(RechenZeile {
                text: format!(
                    "zweckgebunden: {}{}",
                    b.name,
                    if b.simuliert { " (simuliert)" } else { "" }
                ),
                betrag: (-wert).into(),
            });
        }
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
    let knappster = if gebunden == Cent::NULL {
        "tiefster Stand"
    } else {
        "am wenigsten frei"
    };
    let untertitel = match eingang {
        Some(e) if e.datum == p.heute => format!(
            "{} wird heute erwartet und zählt noch nicht · {knappster} heute",
            e.text
        ),
        Some(e) => format!(
            "bis {} am {} · {knappster} am {}",
            e.text,
            datum::anzeigen_kurz(e.datum),
            datum::anzeigen_kurz(p.tag(stelle))
        ),
        None => format!("kein Eingang in den nächsten {TAGE} Tagen geplant"),
    };
    FreiBisEingang {
        kennzahl: Kennzahl {
            schluessel: p.kennzahl_name(schluessel::frei_bis_eingang(konto)),
            titel: "Frei bis zum nächsten Eingang".into(),
            betrag: (tiefster - gebunden - grenze).into(),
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
            schluessel: p.kennzahl_name(schluessel::niedrigster_stand(konto)),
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
    /// Tiefster Stand ab Beginn bis zum Ende des Suchfensters (90 Tage bzw. 12 Monate) – auch wenn das
    /// Konto zwischendurch wieder über der Grenze war. Daran wird der Vorschlag bemessen: Eine
    /// Umbuchung hebt den ganzen weiteren Verlauf.
    pub tiefster: Cent,
    pub tiefster_am: Tag,
    /// Untergrenze je Konto, die der Vorschlag am tiefsten Tag einhält.
    pub untergrenze: Cent,
    /// Mindestreserve aller Haushaltskonten und – falls sie im Suchfenster unterschritten wird – der
    /// knappste Tag. Eine Umbuchung zwischen eigenen Konten ändert die Summe nicht; das wird gesagt.
    pub reserve: Cent,
    pub reserve_knapp: Option<Tag>,
    /// Das Konto ist schon heute (vor allen erwarteten Zahlungen) unter der Grenze.
    pub schon_heute: bool,
    /// Die größten Abgänge bis zum Engpass: (Name, Betrag, Tag).
    pub ursachen: Vec<(String, Cent, Tag)>,
    pub vorschlag: Option<Umbuchungsvorschlag>,
    /// Nur bei einem späteren Engpass: Tag und Stand, ab dem die Ursachen zählen.
    pub vorher: Option<(Tag, Cent)>,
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
            return match self.vorher {
                Some(_) => {
                    "Budgets und geschätzte Ausgaben lassen das Konto langsam sinken.".into()
                }
                None => format!("Das Konto steht heute bei {}.", start.anzeigen()),
            };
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
        let verb = if teile.len() == 1 {
            "trifft"
        } else {
            "treffen"
        };
        match self.vorher {
            Some((tag, stand)) => format!(
                "{liste} {verb} auf {} Guthaben am {}",
                stand.anzeigen(),
                datum::anzeigen_kurz(tag)
            ),
            None => format!("{liste} {verb} auf {} Guthaben.", start.anzeigen()),
        }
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

    /// „Am tiefsten am 25.12.: −186,79 €“ – nur, wenn das ein anderer Tag ist als der Beginn.
    pub fn tiefster_text(&self) -> Option<String> {
        (self.tiefster_am != self.am && !self.schon_heute).then(|| {
            format!(
                "Am tiefsten am {}: {}",
                datum::anzeigen_kurz(self.tiefster_am),
                self.tiefster.anzeigen()
            )
        })
    }

    /// Der Betrag des Vorschlags als Kennzahl: woran er bemessen ist (tiefster Stand, Untergrenze,
    /// Aufrundung), was danach am tiefsten Tag übrig bleibt und wie es um die Mindestreserve steht.
    pub fn vorschlag_kennzahl(&self, p: &Prognose) -> Option<Kennzahl> {
        let v = self.vorschlag.as_ref()?;
        let tag = datum::anzeigen(self.tiefster_am);
        let mut rechenweg = Vec::new();
        if self.tiefster.ist_negativ() {
            rechenweg.push(RechenZeile {
                text: format!(
                    "Tiefster Stand am {tag} ({}) auf 0,00 € bringen",
                    self.tiefster.anzeigen()
                ),
                betrag: (-self.tiefster).into(),
            });
            if self.untergrenze != Cent::NULL {
                rechenweg.push(RechenZeile {
                    text: "Untergrenze je Konto".into(),
                    betrag: self.untergrenze.into(),
                });
            }
        } else {
            rechenweg.push(RechenZeile {
                text: format!(
                    "Untergrenze je Konto ({}) minus tiefster Stand am {tag} ({})",
                    self.untergrenze.anzeigen(),
                    self.tiefster.anzeigen()
                ),
                betrag: (self.untergrenze - self.tiefster).into(),
            });
        }
        let fehlt = self.untergrenze - self.tiefster;
        if v.betrag != fehlt {
            rechenweg.push(RechenZeile {
                text: format!(
                    "aufgerundet auf volle {}",
                    Cent::new(VORSCHLAG_SCHRITT_CENT)
                        .anzeigen()
                        .replace(",00", "")
                ),
                betrag: (v.betrag - fehlt).into(),
            });
        }
        let danach = self.tiefster + v.betrag;
        let reserve = match self.reserve_knapp {
            None if self.reserve == Cent::NULL => {
                "Die Haushaltskonten zusammen bleiben im Plus.".to_string()
            }
            None => format!(
                "Die Haushaltskonten zusammen bleiben über der Mindestreserve ({}).",
                self.reserve.anzeigen()
            ),
            Some(_) => self.reserve_warnung().unwrap_or_default(),
        };
        Some(Kennzahl {
            schluessel: p.kennzahl_name(format!(
                "engpass:{}:{}:vorschlag",
                self.konto_id,
                datum::iso(self.am)
            )),
            titel: format!("Vorschlag: Umbuchung auf „{}“", self.konto),
            betrag: v.betrag.into(),
            rechenweg,
            untertitel: Some(format!(
                "Danach am {} noch {} auf „{}“. {reserve}",
                datum::anzeigen_kurz(self.tiefster_am),
                danach.anzeigen(),
                self.konto
            )),
        })
    }

    /// „von „Tagesgeld“ auf „Girokonto Tom“ umbuchen“ – der Vorschlag ohne Betrag (der steht als Kennzahl davor).
    pub fn vorschlag_rest(&self) -> String {
        match &self.vorschlag {
            Some(v) => format!("von „{}“ auf „{}“ umbuchen", v.quelle, self.konto),
            None => self.vorschlag_text(),
        }
    }

    /// Sichtbare Warnung, wenn alle Haushaltskonten zusammen unter die Mindestreserve fallen.
    pub fn reserve_warnung(&self) -> Option<String> {
        self.reserve_knapp.map(|tag| {
            format!(
                "Achtung: Alle Haushaltskonten zusammen haben am {} weniger frei als die Mindestreserve ({}). Eine Umbuchung verschiebt nur Geld zwischen Ihren Konten und löst das nicht.",
                datum::anzeigen_kurz(tag),
                self.reserve.anzeigen()
            )
        })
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

/// **Spielraum** als Kennzahl mit Rechenweg: was im Bereich zwischen den Stellen `von` und `bis`
/// am knappsten Tag frei bleibt (siehe [`Prognose::spielraum`]). Dazu der Betrag und der knappste Tag.
pub fn spielraum_kennzahl(
    p: &Prognose,
    konto: Option<i64>,
    von: usize,
    bis: usize,
) -> (Kennzahl, Cent, Tag) {
    let (betrag, stelle) = p.spielraum(konto, von, bis);
    let mut rechenweg = p.weg_bis(konto, stelle);
    for b in p.bindungen_in(konto) {
        let wert = b.werte.get(stelle).copied().unwrap_or_default();
        if wert != Cent::NULL {
            rechenweg.push(RechenZeile {
                text: format!("zweckgebunden: {}", b.name),
                betrag: (-wert).into(),
            });
        }
    }
    let grenze = p.grenze(konto);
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
    let tag = p.tag(stelle);
    (
        Kennzahl {
            schluessel: p.kennzahl_name(match konto {
                Some(id) => format!("spielraum:{id}"),
                None => "spielraum".into(),
            }),
            titel: "Frei am knappsten Tag".into(),
            betrag: betrag.into(),
            rechenweg,
            untertitel: Some(format!("am {}", datum::anzeigen(tag))),
        },
        betrag,
        tag,
    )
}

/// Kann dieses Konto ins Minus rutschen, sodass eine Umbuchung hilft? (Nicht: Kreditkarte, Bargeld, Kredit.)
pub fn engpass_moeglich(art: &str) -> bool {
    matches!(art, "giro" | "tagesgeld" | "betrieb")
}

/// **Engpässe**: je Konto der erste Tag der nächsten [`TAGE`] Tage unter der Untergrenze
/// (mit Sicherheit gerechnet), mit Umbuchungsvorschlag von einem Konto mit genug freiem Geld.
pub fn engpaesse(p: &Prognose) -> Vec<Engpass> {
    engpaesse_im(p, 0, TAGE)
}

/// Schritt 8 · P: Engpässe **nach** den nächsten [`TAGE`] Tagen bis zur Stelle `bis` – je Konto der
/// erste, der nach Tag [`TAGE`] neu beginnt (ein Engpass, der schon vorher begann, zählt dort).
/// Dieselbe Rechnung wie [`engpaesse`]; als Aufgabe gemeldet werden nur die der nächsten 90 Tage.
pub fn engpaesse_spaeter(p: &Prognose, bis: usize) -> Vec<Engpass> {
    engpaesse_im(p, TAGE + 1, bis)
}

/// Ursachen eines späteren Engpasses: Abgänge der so vielen Tage davor.
const URSACHEN_TAGE: i64 = 31;

/// Je Konto der erste Engpass, der zwischen den Stellen `von` und `bis` beginnt.
fn engpaesse_im(p: &Prognose, von: usize, bis: usize) -> Vec<Engpass> {
    let mut liste = Vec::new();
    for k in p.konten.iter().filter(|k| engpass_moeglich(&k.art)) {
        let letzte = bis.min(k.sicher.len() - 1);
        if von > letzte {
            continue;
        }
        // Ein Engpass beginnt, wo das Konto unter die Grenze fällt (ab heute: wenn es schon darunter ist).
        let Some(erste) = (von..=letzte).find(|s| {
            k.sicher[*s] < p.untergrenze && (*s == 0 || k.sicher[*s - 1] >= p.untergrenze)
        }) else {
            continue;
        };
        // Bemessen wird am tiefsten Stand bis zum Ende des Fensters, nicht nur bis das Konto wieder
        // über der Grenze ist: Fällt es danach noch tiefer, reicht sonst eine Umbuchung nicht.
        let mut tiefste = erste;
        for stelle in erste..=letzte {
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
            // Zweckgebundenes Geld (Rücklagen) steht für eine Umbuchung nicht zur Verfügung.
            .map(|q| (q, p.spielraum(Some(q.konto_id), 0, letzte.max(TAGE)).0))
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
        // Ursachen: ab heute die größten Abgänge bis zum Engpass; bei einem späteren die des Monats davor.
        let vorher = (von > 0).then(|| {
            let stelle = erste.saturating_sub(URSACHEN_TAGE as usize + 1);
            (p.tag(stelle), k.sicher[stelle])
        });
        let ab = vorher.map(|v| v.0);
        let mut ursachen: Vec<(String, Cent, Tag)> = p
            .ereignisse
            .iter()
            .filter(|e| e.konto_id == k.konto_id && e.datum <= am && e.sicher.ist_negativ())
            .filter(|e| ab.is_none_or(|ab| e.datum > ab))
            .filter(|e| e.herkunft != Herkunft::Geschaetzt)
            .map(|e| (e.text.clone(), e.sicher, e.faellig))
            .collect();
        ursachen.sort_by_key(|u| u.1);
        ursachen.truncate(3);
        ursachen.sort_by_key(|u| u.2);
        // Die Summe aller Haushaltskonten im selben Fenster gegen die Mindestreserve (wie „frei“).
        let (frei_summe, knapp_summe) = p.spielraum(None, von, letzte);
        liste.push(Engpass {
            konto_id: k.konto_id,
            konto: k.name.clone(),
            am,
            stand: k.sicher[erste],
            tiefster: k.sicher[tiefste],
            tiefster_am: p.tag(tiefste),
            untergrenze: p.untergrenze,
            reserve: p.reserve,
            reserve_knapp: frei_summe.ist_negativ().then(|| p.tag(knapp_summe)),
            schon_heute: von == 0 && Cent::new(k.start.betrag.cent) < p.untergrenze,
            ursachen,
            vorschlag,
            vorher,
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
    // P1: Rücklagen, die bis zur Fälligkeit nicht reichen.
    ruecklagen::melden(h, heute)
}

/// Kennzahl „Frei bis zum nächsten Eingang“ für den Start. Ohne Plan gibt es keine – lieber eine
/// Lücke als eine erfundene Zahl.
pub fn start_kennzahl(h: &Haushalt, heute: Tag) -> Ergebnis<Option<Kennzahl>> {
    if !plan::hat_plan(h)? {
        return Ok(None);
    }
    Ok(Some(frei_bis_eingang(&erstellen(h, heute)?, None).kennzahl))
}
