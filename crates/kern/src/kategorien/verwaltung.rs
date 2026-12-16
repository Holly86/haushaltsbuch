//! Fertige Ansicht für Einstellungen › Kategorien und Regeln.

use super::liste::{Auswahlpunkt, kategorie_auswahl};
use super::regeln::{self, NeueRegel, RegelArt, RegelHerkunft};
use crate::einstellungen::{self, EinstellungAnzeige};
use crate::{Ergebnis, Fehler, Haushalt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct UnterZeile {
    pub id: i64,
    pub name: String,
    pub aktiv: bool,
    pub buchungen_text: String,
    /// Schritt 10 · V: gewählter Bereich für den Vergleich („“ = Standard).
    pub vergleich: String,
    /// „Standard: Wohnen und Energie“ – erste Zeile der Auswahl.
    pub vergleich_standard: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct HauptZeile {
    pub id: i64,
    pub name: String,
    pub richtung_text: String,
    /// Standardkategorie mit fester Kennung (umbenennen ja, ausblenden ja, außer Umbuchung).
    pub fest: bool,
    pub aktiv: bool,
    pub ausblendbar: bool,
    pub buchungen_text: String,
    pub unter: Vec<UnterZeile>,
    /// Schritt 10 · V: gewählter Bereich für den Vergleich („“ = Standard).
    pub vergleich: String,
    /// „Standard: Wohnen und Energie“ – erste Zeile der Auswahl.
    pub vergleich_standard: String,
    /// Nur Ausgaben werden verglichen; bei Einnahmen und „zählt nicht mit“ gibt es das Feld nicht.
    pub vergleich_moeglich: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RegelZeile {
    pub id: i64,
    pub art: RegelArt,
    pub art_text: String,
    pub muster: String,
    pub kategorie_id: i64,
    pub kategorie: String,
    pub vorrang: i64,
    pub treffer: i64,
    pub treffer_text: String,
    pub herkunft_text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct KategorienAnsicht {
    pub kategorien: Vec<HauptZeile>,
    pub regeln: Vec<RegelZeile>,
    pub regel_arten: Vec<Auswahlpunkt>,
    pub kategorie_auswahl: Vec<Auswahlpunkt>,
    /// Schritt 10 · V: Auswahl für „Bereich für den Vergleich“ (ohne die Zeile „Standard“).
    pub vergleich_bereiche: Vec<Auswahlpunkt>,
    pub einstellungen: Vec<EinstellungAnzeige>,
    pub erklaerung: String,
}

fn buchungen_text(n: i64) -> String {
    match n {
        0 => "keine Buchungen".into(),
        1 => "1 Buchung".into(),
        n => format!("{n} Buchungen"),
    }
}

fn anzahl_je_kategorie(h: &Haushalt) -> Ergebnis<HashMap<i64, i64>> {
    let mut stmt = h.conn.prepare(
        "SELECT kategorie_id, COUNT(*) FROM (
             SELECT kategorie_id FROM umsatz WHERE kategorie_id IS NOT NULL
             UNION ALL SELECT kategorie_id FROM umsatz_teil WHERE kategorie_id IS NOT NULL)
         GROUP BY kategorie_id",
    )?;
    let karte = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(karte)
}

pub fn ansicht(h: &Haushalt) -> Ergebnis<KategorienAnsicht> {
    let alle = super::alle(h)?;
    let anzahl = anzahl_je_kategorie(h)?;
    let vergleich = crate::vergleich::Zuordnungen::lesen(h)?;
    let gewaehlt = |id: i64| {
        vergleich
            .gewaehlt(id)
            .map(|z| z.kennung().to_string())
            .unwrap_or_default()
    };
    let mut kategorien: Vec<HauptZeile> = Vec::new();
    for k in &alle {
        // Bei Hauptkategorien zählen die Buchungen der Unterkategorien mit.
        let n: i64 = alle
            .iter()
            .filter(|x| x.id == k.id || (k.eltern_id.is_none() && x.eltern_id == Some(k.id)))
            .map(|x| anzahl.get(&x.id).copied().unwrap_or(0))
            .sum();
        match k.eltern_id {
            None => kategorien.push(HauptZeile {
                id: k.id,
                name: k.name.clone(),
                richtung_text: match k.richtung.as_str() {
                    "einnahme" => "Einnahme",
                    "neutral" => "zählt nicht mit",
                    _ => "Ausgabe",
                }
                .into(),
                fest: k.kennung.is_some(),
                aktiv: k.aktiv,
                ausblendbar: k.kennung.as_deref() != Some(super::UMBUCHUNG),
                buchungen_text: buchungen_text(n),
                unter: Vec::new(),
                vergleich: gewaehlt(k.id),
                vergleich_standard: vergleich.standard_text(k.id),
                vergleich_moeglich: k.richtung == "ausgabe",
            }),
            Some(e) => {
                if let Some(haupt) = kategorien.iter_mut().find(|x| x.id == e) {
                    haupt.unter.push(UnterZeile {
                        id: k.id,
                        name: k.name.clone(),
                        aktiv: k.aktiv,
                        buchungen_text: buchungen_text(n),
                        vergleich: gewaehlt(k.id),
                        vergleich_standard: vergleich.standard_text(k.id),
                    });
                }
            }
        }
    }
    let treffer = regeln::treffer(h)?;
    let pfade: HashMap<i64, String> = alle.iter().map(|k| (k.id, k.pfad.clone())).collect();
    let regeln = regeln::alle(h)?
        .into_iter()
        .map(|r| {
            let t = treffer.get(&r.id).copied().unwrap_or(0);
            RegelZeile {
                id: r.id,
                art: r.art,
                art_text: r.art.anzeige().into(),
                muster: r.muster.clone(),
                kategorie_id: r.kategorie_id,
                kategorie: pfade.get(&r.kategorie_id).cloned().unwrap_or_default(),
                vorrang: r.vorrang,
                treffer: t,
                treffer_text: match t {
                    0 => "noch keine Treffer".into(),
                    1 => "1 Treffer".into(),
                    n => format!("{n} Treffer"),
                },
                herkunft_text: r.herkunft_text,
            }
        })
        .collect();
    let eigene = [
        "kategorien.regelvorschlag_ab",
        "kategorien.umbuchung_tage",
        // Schritt 7 · K
        "kategorien.haendlerwissen",
        // Schritt 9 · G
        "erstattungen.automatisch",
        "erstattungen.frist_tage",
    ];
    Ok(KategorienAnsicht {
        kategorien,
        regeln,
        regel_arten: RegelArt::ALLE
            .iter()
            .map(|a| Auswahlpunkt {
                wert: a.als_text().into(),
                text: a.anzeige().into(),
            })
            .collect(),
        kategorie_auswahl: kategorie_auswahl(h, None)?,
        vergleich_bereiche: crate::vergleich::auswahl(),
        einstellungen: einstellungen::uebersicht(h)?
            .into_iter()
            .filter(|e| eigene.contains(&e.schluessel.as_str()))
            .collect(),
        erklaerung: "Regeln ordnen neue Buchungen automatisch zu. Von Hand Zugeordnetes ändert eine Regel nie. \
                     Bei mehreren passenden Regeln gewinnt der höhere Vorrang, dann die genauere Art \
                     (IBAN vor Gegenpartei vor Text)."
            .into(),
    })
}

/// Regel aus dem Formular: neu (ohne `id`) oder geändert.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RegelWunsch {
    #[serde(default)]
    pub id: Option<i64>,
    pub art: String,
    pub muster: String,
    pub kategorie: Option<i64>,
    #[serde(default)]
    pub vorrang: String,
}

/// Speichert die Regel. Rückgabe: fertiger Meldungstext.
pub fn regel_speichern(h: &Haushalt, w: &RegelWunsch) -> Ergebnis<String> {
    let art = RegelArt::aus_text(&w.art)
        .ok_or_else(|| Fehler::Ungueltig("Bitte wählen, worauf die Regel achtet.".into()))?;
    let kategorie_id = w
        .kategorie
        .ok_or_else(|| Fehler::Ungueltig("Bitte eine Kategorie wählen.".into()))?;
    let vorrang: i64 = match w.vorrang.trim() {
        "" => 0,
        t => t.replace('−', "-").parse().map_err(|_| {
            Fehler::Ungueltig("Der Vorrang ist eine ganze Zahl, z. B. 0 oder 10.".into())
        })?,
    };
    let neu = NeueRegel {
        art,
        muster: &w.muster,
        kategorie_id,
        vorrang,
    };
    let id = match w.id {
        Some(id) => {
            regeln::aendern(h, id, &neu)?;
            id
        }
        None => regeln::anlegen(h, &neu, RegelHerkunft::Hand)?,
    };
    let t = regeln::treffer(h)?.get(&id).copied().unwrap_or(0);
    Ok(match (w.id.is_some(), t) {
        (false, 0) => "Regel angelegt. Sie gilt ab jetzt für neue Buchungen.".into(),
        (false, 1) => "Regel angelegt und auf 1 vorhandene Buchung angewendet.".into(),
        (false, n) => format!("Regel angelegt und auf {n} vorhandene Buchungen angewendet."),
        (true, _) => "Regel gespeichert.".into(),
    })
}
