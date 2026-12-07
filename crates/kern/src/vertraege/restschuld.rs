//! Schritt 9 · K: **Restschuld zu einem Stichtag** – die eine Rechenstelle für die Kennzahl
//! `vertrag_restschuld:<id>` am Vertrag und für die Schulden im Vermögensverlauf (Plan › Ziele).
//!
//! Grundlage ist der Tilgungsplan des Vertrags ([`super::tilgung`]). Dazu kommen umgesetzte
//! Kreditmaßnahmen ([`super::massnahmen`]): Eine Sondertilgung tilgt mit der ersten Rate an oder
//! nach ihrem Tag zusätzlich; Ablösen (und Umschulden zu einem eigenen, neu angelegten Vertrag)
//! beendet die Schuld mit dieser Rate; Umschulden ohne neuen Vertrag läuft mit dem neuen Zins und
//! gleicher Rate weiter (wie in „Wirkung messen“). Ist der Vertrag als abgezahlt oder gekündigt
//! vermerkt, ist ab diesem Tag nichts mehr offen.
//!
//! **Schuld ab wann?** Den Tag der Auszahlung kennt das Programm nicht. Es nimmt an, dass das Geld
//! eine Ratenlänge vor der ersten Rate floss ([`Restschuld::ab`]).
//!
//! **Nie doppelt:** Wird ein Kredit schon als Konto geführt ([`als_konto`]), zählt im Verlauf nur
//! das Konto.

use super::massnahmen::{self, Massnahme, WirkungArt};
use super::tilgung::{self, Rate};
use super::zahlungen::mehrzahl;
use super::{Status, Vertrag, schluessel};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;

/// Restschuld zu einem Stichtag mit Rechenweg (die Zeilen ergeben zusammen den Betrag).
#[derive(Clone, Debug, PartialEq)]
pub struct Stand {
    pub betrag: Cent,
    pub rechenweg: Vec<RechenZeile>,
}

/// Alles, was die Restschuld eines Vertrags bestimmt – einmal gerechnet, an beliebigen Tagen gelesen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restschuld {
    pub vertrag_id: i64,
    pub name: String,
    pub darlehen: Cent,
    /// Erster Tag mit Schuld (angenommene Auszahlung: eine Ratenlänge vor der ersten Rate).
    pub ab: Tag,
    /// Raten mit Restschuld danach – wie vereinbart, mit umgesetzten Sondertilgungen und, nach
    /// einem Umschulden ohne neuen Vertrag, mit den Raten zum neuen Zins.
    raten: Vec<Rate>,
    /// Ab diesem Tag ist nichts mehr offen (abgelöst, abgezahlt, gekündigt, umgeschuldet): Tag und Satz.
    schluss: Option<(Tag, String)>,
}

/// Umgesetzte Kreditmaßnahmen eines Vertrags, älteste zuerst.
pub fn massnahmen_von(h: &Haushalt, vertrag_id: i64) -> Ergebnis<Vec<Massnahme>> {
    let mut liste: Vec<Massnahme> = massnahmen::umgesetzte(h)?
        .into_iter()
        .filter(|m| m.angaben.vertrag_id == vertrag_id && m.kredit.is_some())
        .collect();
    liste.sort_by_key(|m| (m.angaben.umgesetzt_am, m.id));
    Ok(liste)
}

/// Umgesetzte Sondertilgungen (Tag, Betrag) aus den Maßnahmen eines Vertrags.
pub fn sondertilgungen(massnahmen: &[Massnahme]) -> Vec<(Tag, Cent)> {
    massnahmen
        .iter()
        .filter_map(|m| {
            let k = m.kredit.clone()?;
            (k.art == WirkungArt::Sondertilgung)
                .then_some(())
                .and(k.sondertilgung)
                .filter(|b| *b > Cent::NULL)
                .map(|b| (m.angaben.umgesetzt_am, b))
        })
        .collect()
}

impl Restschuld {
    /// Für einen Vertrag mit Tilgungsplan; `None` ohne Tilgungsplan (kein Kredit/Ratenkauf, kein
    /// Darlehensbetrag, keine regelmäßige Rate). Ein Plan, der sich nicht rechnen lässt, ist ein Fehler.
    pub fn rechnen(v: &Vertrag, massnahmen: &[Massnahme]) -> Option<Ergebnis<Restschuld>> {
        let d = v.darlehen_angaben()?;
        Some(Self::aus_darlehen(v, &d, massnahmen))
    }

    /// Wie [`Restschuld::rechnen`] mit den umgesetzten Maßnahmen aus der Datei.
    pub fn laden(h: &Haushalt, v: &Vertrag) -> Ergebnis<Option<Restschuld>> {
        if v.darlehen_angaben().is_none() {
            return Ok(None);
        }
        let massnahmen = massnahmen_von(h, v.id)?;
        Self::rechnen(v, &massnahmen).transpose()
    }

    fn aus_darlehen(
        v: &Vertrag,
        d: &tilgung::Darlehen,
        massnahmen: &[Massnahme],
    ) -> Ergebnis<Restschuld> {
        let kredit = |m: &Massnahme| m.kredit.clone();
        let sonder = sondertilgungen(massnahmen);
        let mut raten = tilgung::plan_mit(d, &sonder)?;
        let mut schluss = None;
        // Das erste Ablösen oder Umschulden zählt; danach gibt es diesen Kredit so nicht mehr.
        if let Some((m, k)) = massnahmen.iter().find_map(|m| {
            kredit(m)
                .filter(|k| matches!(k.art, WirkungArt::Abloesen | WirkungArt::Umschulden))
                .map(|k| (m, k))
        }) && let Some(stelle) = raten.iter().position(|z| z.datum >= m.angaben.umgesetzt_am)
        {
            let tag = raten[stelle].datum;
            let rest = raten[stelle].rest;
            match (k.art, k.zins_neu, k.folge_vertrag_id) {
                (WirkungArt::Umschulden, Some(zins), None) if rest > Cent::NULL => {
                    // Wie „Wirkung messen“: neuer Kredit über die Restschuld, gleiche Rate, ohne Gebühr.
                    let rate = d
                        .staende
                        .iter()
                        .rfind(|s| s.ab <= tag)
                        .or_else(|| d.staende.first())
                        .map(|s| s.rate)
                        .unwrap_or_default();
                    let neu = tilgung::plan(&tilgung::Darlehen {
                        betrag: rest,
                        erste_rate: tilgung::ratentag(d.erste_rate, d.abstand_monate, stelle + 1),
                        abstand_monate: d.abstand_monate,
                        staende: vec![tilgung::Stand {
                            ab: tag,
                            rate,
                            zins,
                            gebuehr: Cent::NULL,
                        }],
                        letzte_rate: None,
                    })?;
                    raten.truncate(stelle + 1);
                    raten.extend(neu);
                }
                (WirkungArt::Umschulden, _, Some(_)) => {
                    raten.truncate(stelle + 1);
                    schluss = Some((
                        tag,
                        format!(
                            "Umgeschuldet mit der Rate am {} (der neue Kredit zählt als eigener Vertrag)",
                            datum::anzeigen(tag)
                        ),
                    ));
                }
                _ => {
                    raten.truncate(stelle + 1);
                    schluss = Some((
                        tag,
                        format!("Abgelöst mit der Rate am {}", datum::anzeigen(tag)),
                    ));
                }
            }
        }
        if v.status != Status::Laeuft
            && let Some(zum) = v.beendet_zum
            && schluss.as_ref().is_none_or(|(tag, _)| zum < *tag)
        {
            raten.retain(|z| z.datum <= zum);
            schluss = Some((
                zum,
                format!(
                    "Als {} vermerkt zum {}",
                    if v.status == Status::Abgezahlt {
                        "abgezahlt"
                    } else {
                        "gekündigt"
                    },
                    datum::anzeigen(zum)
                ),
            ));
        }
        Ok(Restschuld {
            vertrag_id: v.id,
            name: v.name.clone(),
            darlehen: d.betrag,
            ab: Monat::von(d.erste_rate)
                .plus(-d.abstand_monate)
                .tag(d.erste_rate.day()),
            raten,
            schluss,
        })
    }

    /// Restschuld am Ende des Tages `tag`: Darlehen minus Tilgung aller Raten bis einschließlich
    /// `tag` (eine Rate am Stichtag zählt mit) minus Sondertilgungen.
    pub fn am(&self, tag: Tag) -> Stand {
        let faellig: Vec<&Rate> = self.raten.iter().filter(|z| z.datum <= tag).collect();
        let getilgt: Cent = faellig.iter().map(|z| z.tilgung).sum();
        let mut rest = faellig.last().map_or(self.darlehen, |z| z.rest);
        let mut rechenweg = vec![
            RechenZeile {
                text: "Darlehensbetrag".into(),
                betrag: self.darlehen.into(),
            },
            RechenZeile {
                text: format!(
                    "Tilgung in {} bis {}",
                    mehrzahl(faellig.len(), "fälliger Rate", "fälligen Raten"),
                    datum::anzeigen(tag)
                ),
                betrag: (-getilgt).into(),
            },
        ];
        for z in faellig.iter().filter(|z| z.sondertilgung > Cent::NULL) {
            rechenweg.push(RechenZeile {
                text: format!("Sondertilgung mit der Rate am {}", datum::anzeigen(z.datum)),
                betrag: (-z.sondertilgung).into(),
            });
        }
        if let Some((ab, satz)) = &self.schluss
            && tag >= *ab
            && rest != Cent::NULL
        {
            rechenweg.push(RechenZeile {
                text: satz.clone(),
                betrag: (-rest).into(),
            });
            rest = Cent::NULL;
        }
        Stand {
            betrag: rest,
            rechenweg,
        }
    }

    /// Die Kennzahl `vertrag_restschuld:<id>` zum Stichtag.
    pub fn kennzahl(&self, tag: Tag) -> Kennzahl {
        let stand = self.am(tag);
        Kennzahl {
            schluessel: schluessel::restschuld(self.vertrag_id),
            titel: format!("Restschuld {}", self.name),
            betrag: stand.betrag.into(),
            rechenweg: stand.rechenweg,
            untertitel: None,
        }
    }

    /// Tag der letzten Rate (bzw. des Ablösens oder des vermerkten Endes).
    pub fn letzte_rate(&self) -> Option<Tag> {
        let aus_plan = self.raten.last().map(|z| z.datum);
        match (&self.schluss, aus_plan) {
            (Some((tag, _)), Some(p)) => Some((*tag).min(p)),
            (Some((tag, _)), None) => Some(*tag),
            (None, p) => p,
        }
    }
}

/// Wie ein Kredit schon als Konto geführt wird.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlsKonto {
    /// Nicht als Konto geführt: Die Restschuld laut Tilgungsplan zählt.
    Nein,
    /// Eindeutig als dieses Konto geführt: Nur das Konto zählt.
    Ja {
        konto_id: i64,
        name: String,
        /// Warum, als Satz für Rechenweg und Hinweis.
        regel: String,
    },
    /// Mehrere Kreditkonten beim selben Anbieter – nicht eindeutig. Die Restschuld zählt, mit Hinweis.
    Unklar { namen: Vec<String> },
}

fn gleich(a: &str, b: &str) -> bool {
    let a = a.trim().to_lowercase();
    !a.is_empty() && a == b.trim().to_lowercase()
}

fn iban(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

/// **Nie doppelt.** Ein Kredit gilt als Konto geführt, wenn (in dieser Reihenfolge)
/// 1. sein Belastungskonto selbst ein Konto der Art „Kredit“ ist (die Raten mindern dort die Schuld),
/// 2. die Raten an die IBAN eines eigenen Kontos der Art „Kredit“ gehen, oder
/// 3. es genau ein aktives Konto der Art „Kredit“ beim selben Anbieter gibt (Bank des Kontos =
///    Anbieter des Vertrags) oder dessen Name die Vertragsnummer enthält.
///
/// Gibt es nach Regel 3 mehrere, ist es nicht eindeutig: Dann zählt die Restschuld, mit Hinweis.
pub fn als_konto(h: &Haushalt, v: &Vertrag) -> Ergebnis<AlsKonto> {
    let mut stmt = h.conn.prepare_cached(
        "SELECT id, name, bank, COALESCE(iban, '') FROM konto WHERE aktiv = 1 AND art = 'kredit' ORDER BY sortierung, id",
    )?;
    let konten: Vec<(i64, String, String, String)> = stmt
        .query_map(params![], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    if let Some((id, name, _, _)) = konten.iter().find(|k| k.0 == v.konto_id) {
        return Ok(AlsKonto::Ja {
            konto_id: *id,
            name: name.clone(),
            regel: format!(
                "{}: Die Raten gehen vom Kreditkonto „{name}“ ab – der Kredit wird dort geführt und zählt nur mit dem Kontostand.",
                v.name
            ),
        });
    }
    let gegen = iban(&v.gegen_iban);
    if !gegen.is_empty()
        && let Some((id, name, _, _)) = konten.iter().find(|k| iban(&k.3) == gegen)
    {
        return Ok(AlsKonto::Ja {
            konto_id: *id,
            name: name.clone(),
            regel: format!(
                "{}: Die Raten gehen auf das eigene Kreditkonto „{name}“ (gleiche IBAN) – es zählt nur der Kontostand.",
                v.name
            ),
        });
    }
    let referenz = v.referenz.trim().to_lowercase();
    let passend: Vec<&(i64, String, String, String)> = konten
        .iter()
        .filter(|k| {
            gleich(&k.2, &v.anbieter)
                || (referenz.chars().count() >= 4 && k.1.to_lowercase().contains(&referenz))
        })
        .collect();
    Ok(match passend.as_slice() {
        [] => AlsKonto::Nein,
        [(id, name, _, _)] => AlsKonto::Ja {
            konto_id: *id,
            name: name.clone(),
            regel: format!(
                "{}: Das Kreditkonto „{name}“ gehört zum selben Anbieter bzw. zur Vertragsnummer – es zählt nur der Kontostand.",
                v.name
            ),
        },
        mehrere => AlsKonto::Unklar {
            namen: mehrere.iter().map(|k| k.1.clone()).collect(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Rhythmus;
    use crate::vertraege::{Art, Kondition};
    use time::macros::date;

    fn kredit(betrag: i64, rate: i64, zins: i64, erste: Tag) -> Vertrag {
        Vertrag {
            id: 7,
            art: Art::Kredit,
            name: "Kredit".into(),
            anbieter: String::new(),
            anbieter_anschrift: String::new(),
            referenz: String::new(),
            konto_id: 1,
            rhythmus: Rhythmus::Monatlich,
            erste_faelligkeit: erste,
            letzte_faelligkeit: None,
            schlussrate: None,
            darlehen: Some(Cent::new(betrag)),
            suchtext: String::new(),
            glaeubiger_id: String::new(),
            mandatsreferenz: String::new(),
            gegen_iban: String::new(),
            laufzeit_bis: None,
            verlaengerung_monate: None,
            kuendigungsfrist: None,
            kuendigung_fundstelle: String::new(),
            planposten_id: None,
            planposten_eigen: false,
            status: Status::Laeuft,
            beendet_zum: None,
            notiz: String::new(),
            gruppe_gespeichert: None,
            konditionen: vec![Kondition {
                id: 1,
                gueltig_ab: erste,
                rate: Cent::new(rate),
                zins,
                gebuehr: Cent::NULL,
                bindung_bis: None,
                fundstelle: String::new(),
            }],
            dokumente: Vec::new(),
        }
    }

    fn summe(s: &Stand) -> i64 {
        s.rechenweg.iter().map(|z| z.betrag.cent).sum()
    }

    #[test]
    fn rate_am_stichtag_zaehlt_mit_und_monatsletzter_bleibt_monatsletzter() {
        // 600,00 € zu 0 %, 200,00 € am Monatsletzten ab 31.01.
        let v = kredit(60_000, 20_000, 0, date!(2026 - 01 - 31));
        let r = Restschuld::rechnen(&v, &[]).unwrap().unwrap();
        assert_eq!(r.ab, date!(2025 - 12 - 31));
        assert_eq!(r.am(date!(2026 - 01 - 30)).betrag, Cent::new(60_000));
        assert_eq!(r.am(date!(2026 - 01 - 31)).betrag, Cent::new(40_000));
        // Februar: Rate am 28.02.
        assert_eq!(r.am(date!(2026 - 02 - 27)).betrag, Cent::new(40_000));
        assert_eq!(r.am(date!(2026 - 02 - 28)).betrag, Cent::new(20_000));
        assert_eq!(r.am(date!(2026 - 03 - 31)).betrag, Cent::NULL);
        assert_eq!(r.letzte_rate(), Some(date!(2026 - 03 - 31)));
        for tag in [date!(2026 - 01 - 31), date!(2026 - 03 - 31)] {
            let s = r.am(tag);
            assert_eq!(summe(&s), s.betrag.als_cent());
        }
    }
}
