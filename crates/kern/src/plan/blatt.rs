//! Das Monatsblatt: Plan, Ist, offener Rest und Abweichung je Planposten und Monat.
//! Alle Zahlen und Texte kommen fertig von hier; die Oberfläche zeigt sie nur an.

use super::abgleich::{self, Buchung, Erfuellungen, IstStand};
use super::kalender::Monat;
use super::termine::{self, Termin};
use super::{Art, Ausnahme, NeuerPlanposten, Planposten, Rhythmus, Richtung};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct Wahl {
    pub id: i64,
    pub name: String,
}

/// Was in den Auswahlfeldern des Planposten-Formulars steht.
#[derive(Clone, Debug, Serialize)]
pub struct Auswahl {
    pub konten: Vec<Wahl>,
    pub kategorien: Vec<Wahl>,
    pub personen: Vec<Wahl>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Blattzeile {
    pub posten_id: i64,
    pub name: String,
    /// Kontoname; bei Umbuchungen „Von → Nach“.
    pub konto: String,
    /// „27.“, bei verschobenem Termin „28.12.“, bei Budgets „laufend“.
    pub faellig: String,
    pub plan: BetragAnzeige,
    /// Planbetrag ohne Eurozeichen, als Startwert für das Eingabefeld.
    pub plan_eingabe: String,
    /// Leer, solange nichts gebucht ist.
    pub ist: Option<BetragAnzeige>,
    pub offen: Option<BetragAnzeige>,
    /// Ist minus Plan, sobald der Termin erledigt ist (bei Budgets: nur die Überschreitung).
    pub abweichung: Option<BetragAnzeige>,
    /// Kurztext zum Stand, z. B. „erledigt“, „offen · heute“, „91 % verbraucht“.
    pub stand: String,
    /// Nur für die Farbe: „gut“, „achtung“, „info“, „neutral“.
    pub zustand: String,
    /// In diesem Monat gilt eine Ausnahme (anderer Betrag, anderer Tag oder entfällt).
    pub ausnahme: bool,
    /// So gebucht wie geplant und ohne Ausnahme: Die Oberfläche darf die Zeile einklappen.
    pub erledigt: bool,
    pub buchungen: usize,
    /// Anfang der Kennzahl-Namen dieser Zeile; dahinter „:plan“, „:ist“, „:offen“, „:abweichung“.
    pub schluessel: String,
    /// Wechselt der Tag zwischen zwei Posten gleicher Konten (der eine endet,
    /// der andere beginnt am Tag danach), sagt die Zeile es – damit Monatsblatt und Vorschau nicht
    /// verschieden wirken. Sonst `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hinweis: Option<String>,
    /// Schritt 10 · R: Hochrechnung bis Monatsende – nur Budgets im laufenden Monat, frühestens
    /// ab dem eingestellten Tag (`plan::hochrechnung`). Sonst `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hochrechnung: Option<super::hochrechnung::Hochrechnung>,
    /// Schritt 10 · B2a: Balken eines Budgets (verbraucht, hochgerechnet, Budget) als fertige
    /// Promille-Werte. Nur bei Budgets, die in diesem Monat gelten.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balken: Option<super::budget::Balken>,
}

/// Gleiche Zahlung, anderer Posten: gleiche Konten, Richtung und Art (z. B. Haushaltsgeld, das ab
/// einem Monat an einem anderen Tag kommt).
fn gleiche_zahlung(a: &Planposten, b: &Planposten) -> bool {
    a.id != b.id
        && a.konto_id == b.konto_id
        && a.gegenkonto_id == b.gegenkonto_id
        && a.richtung == b.richtung
        && a.art == b.art
        && a.rhythmus == b.rhythmus
        && a.faelligkeitstag != b.faelligkeitstag
}

/// „Ab Dezember 2026 am 28. („…“)“ bzw. „Bis November 2026 am 1. („…“)“, wenn in diesem Monat ein Posten endet und ein gleicher am Tag
/// danach mit anderem Fälligkeitstag beginnt (oder umgekehrt).
fn tageswechsel(p: &Planposten, alle: &[Planposten], monat: Monat) -> Option<String> {
    let im_monat = |t: Tag| Monat::von(t) == monat;
    if let Some(bis) = p.bis.filter(|b| im_monat(*b))
        && let Some(q) = alle
            .iter()
            .find(|q| gleiche_zahlung(p, q) && bis.next_day() == Some(q.ab))
    {
        return Some(format!(
            "Ab {} am {}. („{}“)",
            Monat::von(q.ab).titel(),
            q.faelligkeitstag,
            q.name
        ));
    }
    if im_monat(p.ab)
        && let Some(q) = alle
            .iter()
            .find(|q| gleiche_zahlung(p, q) && q.bis.and_then(|b| b.next_day()) == Some(p.ab))
    {
        return Some(format!(
            "Bis {} am {}. („{}“)",
            Monat::von(q.bis.unwrap_or(p.ab)).titel(),
            q.faelligkeitstag,
            q.name
        ));
    }
    None
}

#[derive(Clone, Debug, Serialize)]
pub struct Blattgruppe {
    /// „einnahmen“, „fest“, „budget“ oder „umbuchung“
    pub kennung: String,
    pub titel: String,
    pub plan: BetragAnzeige,
    pub ist: BetragAnzeige,
    pub schluessel: String,
    pub zeilen: Vec<Blattzeile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Monatsblatt {
    /// „2026-11“
    pub monat: String,
    /// „November 2026“
    pub titel: String,
    pub monat_name: String,
    /// „01.11.2026“ – Vorschlag für „ab“ bei einem neuen Planposten.
    pub erster_tag: String,
    /// Ist das der laufende Monat?
    pub laufend: bool,
    pub vorher: String,
    pub nachher: String,
    pub gruppen: Vec<Blattgruppe>,
    /// Einnahmen minus feste Ausgaben minus Budgets. Umbuchungen zählen nicht als Ausgabe.
    pub uebrig_plan: BetragAnzeige,
    /// Dasselbe mit den Ist-Werten der Planposten (nur gebuchte Planposten, ohne Ungeplantes).
    pub uebrig_ist: BetragAnzeige,
    pub uebrig_schluessel: String,
    pub uebrig_hinweis: String,
    /// „Übrig laut Plan“ mit Rechenweg – dieselbe Kennzahl wie die Kachel auf dem Start.
    pub plan_kennzahl: Kennzahl,
    /// „Überschuss“: Einnahmen − Ausgaben **aller** Buchungen des Monats (ohne Umbuchungen) –
    /// dieselbe Kennzahl wie in Überblick › Auswertungen („Überschuss je Monat“) und auf dem Start.
    pub ueberschuss: Kennzahl,
    /// „Überschuss bisher“ (laufender Monat) oder „Überschuss“.
    pub ueberschuss_titel: String,
    pub ueberschuss_unter: String,
    pub ueberschuss_hinweis: String,
    /// „Nicht im Plan“: Überschuss minus Ist der Planposten – Buchungen ohne Planposten (Saldo).
    pub ungeplant: Kennzahl,
    pub ungeplant_text: String,
    pub leer: bool,
    pub auswahl: Auswahl,
}

fn wahl(h: &Haushalt, sql: &str) -> Ergebnis<Vec<Wahl>> {
    let mut stmt = h.conn.prepare(sql)?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Wahl {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

pub fn auswahl(h: &Haushalt) -> Ergebnis<Auswahl> {
    Ok(Auswahl {
        konten: wahl(
            h,
            "SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY sortierung, id",
        )?,
        kategorien: wahl(
            h,
            "SELECT k.id, CASE WHEN e.name IS NULL THEN k.name ELSE e.name || ' › ' || k.name END
             FROM kategorie k LEFT JOIN kategorie e ON e.id = k.eltern_id
             WHERE k.aktiv = 1 ORDER BY COALESCE(e.sortierung, k.sortierung), COALESCE(e.id, k.id), k.eltern_id IS NOT NULL, k.sortierung, k.id",
        )?,
        personen: wahl(h, "SELECT id, name FROM person ORDER BY id")?,
    })
}

fn konto_text(p: &Planposten, namen: &HashMap<i64, String>) -> String {
    let name = |id: i64| namen.get(&id).cloned().unwrap_or_default();
    match p.gegenkonto_id {
        Some(ziel) => format!("{} → {}", name(p.konto_id), name(ziel)),
        None => name(p.konto_id),
    }
}

/// Anteil in ganzen Prozent, kaufmännisch gerundet.
fn prozent(teil: Cent, ganzes: Cent) -> i64 {
    if ganzes.als_cent() <= 0 {
        return 0;
    }
    (teil.als_cent() * 100 + ganzes.als_cent() / 2) / ganzes.als_cent()
}

struct Werte {
    ist: IstStand,
    offen: Cent,
    abweichung: Option<Cent>,
    stand: String,
    zustand: &'static str,
    /// Genau wie geplant gebucht (Stand „erledigt“).
    erledigt: bool,
}

fn werte_fest(p: &Planposten, t: &Termin, ist: IstStand, heute: Tag) -> Werte {
    if t.entfaellt {
        return Werte {
            ist,
            offen: Cent::NULL,
            abweichung: None,
            stand: "entfällt in diesem Monat".into(),
            zustand: "neutral",
            erledigt: false,
        };
    }
    let offen = ist.offen(t.betrag);
    if ist.erledigt(t.betrag) {
        let abweichung = ist.ist - t.betrag;
        let (stand, zustand) = if abweichung == Cent::NULL {
            ("erledigt".to_string(), "gut")
        } else {
            let mehr = !abweichung.ist_negativ();
            // Mehr Einnahme oder weniger Ausgabe ist gut; das andere braucht einen Blick.
            let gut =
                mehr == (p.richtung == Richtung::Einnahme) || p.richtung == Richtung::Umbuchung;
            (
                format!(
                    "{} {} als geplant",
                    abweichung.betrag().anzeigen(),
                    if mehr { "mehr" } else { "weniger" }
                ),
                if gut { "gut" } else { "achtung" },
            )
        };
        return Werte {
            ist,
            offen,
            abweichung: Some(abweichung),
            stand,
            zustand,
            erledigt: abweichung == Cent::NULL,
        };
    }
    let (stand, zustand) = if ist.anzahl > 0 {
        ("Teilzahlung · Rest offen".to_string(), "info")
    } else if t.datum == heute {
        ("offen · heute".to_string(), "neutral")
    } else if t.datum > heute {
        (
            format!("offen · fällig {}", datum::anzeigen_kurz(t.datum)),
            "neutral",
        )
    } else {
        (
            format!("überfällig seit {}", datum::anzeigen_kurz(t.datum)),
            "achtung",
        )
    };
    Werte {
        ist,
        offen,
        abweichung: None,
        stand,
        zustand,
        erledigt: false,
    }
}

fn werte_budget(t: &Termin, ist: IstStand) -> Werte {
    if t.entfaellt {
        return Werte {
            ist,
            offen: Cent::NULL,
            abweichung: None,
            stand: "entfällt in diesem Monat".into(),
            zustand: "neutral",
            erledigt: false,
        };
    }
    let drueber = ist.ist > t.betrag;
    Werte {
        ist,
        offen: ist.offen(t.betrag),
        abweichung: drueber.then(|| ist.ist - t.betrag),
        stand: if drueber {
            format!("{} über dem Budget", (ist.ist - t.betrag).anzeigen())
        } else {
            format!("{} % verbraucht", prozent(ist.ist, t.betrag))
        },
        zustand: if drueber { "achtung" } else { "neutral" },
        erledigt: false,
    }
}

fn werte(
    h: &Haushalt,
    p: &Planposten,
    t: &Termin,
    erfuellt: &Erfuellungen,
    heute: Tag,
) -> Ergebnis<Werte> {
    Ok(match p.art {
        Art::Fest => werte_fest(p, t, erfuellt.stand_fuer_blatt(p, t.monat), heute),
        Art::Budget => werte_budget(t, abgleich::budget_ist(h, p, t.monat)?),
    })
}

fn zeilen_schluessel(monat: Monat, posten: i64) -> String {
    format!("plan:{}:posten:{posten}", monat.text())
}

/// Das Monatsblatt eines Monats.
pub fn monatsblatt(h: &Haushalt, monat: Monat, heute: Tag) -> Ergebnis<Monatsblatt> {
    let posten = super::alle_posten(h)?;
    let erfuellt = Erfuellungen::laden(h)?;
    let namen: HashMap<i64, String> = {
        let mut stmt = h.conn.prepare("SELECT id, name FROM konto")?;
        let zeilen = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        zeilen.collect::<Result<_, _>>()?
    };
    let gruppen_namen = [
        ("einnahmen", "Einnahmen"),
        ("fest", "Feste Ausgaben"),
        ("budget", "Budgets"),
        ("umbuchung", "Umbuchungen (keine Ausgabe)"),
    ];
    // Je Gruppe: (Tag zum Sortieren, Zeile, Plan, Ist)
    let mut inhalt: Vec<Vec<(Tag, Blattzeile, Cent, Cent)>> = vec![Vec::new(); 4];
    // Ein Ausgabe-Posten der Kategorie „Umbuchung“ geht an ein eigenes Konto außerhalb (Depot):
    // Er steht bei den Umbuchungen und zählt nicht gegen „Übrig laut Plan“.
    let umbuchung_kategorie = crate::kategorien::id_von(h, crate::kategorien::UMBUCHUNG).ok();
    let nach_draussen = |p: &Planposten| {
        p.richtung == Richtung::Ausgabe
            && p.art == Art::Fest
            && p.kategorie_id.is_some()
            && p.kategorie_id == umbuchung_kategorie
    };
    for p in &posten {
        let Some(t) = termine::termin(p, monat) else {
            continue;
        };
        let w = werte(h, p, &t, &erfuellt, heute)?;
        let gruppe = match (p.richtung, p.art) {
            (Richtung::Einnahme, _) => 0,
            (Richtung::Umbuchung, _) => 3,
            _ if nach_draussen(p) => 3,
            (_, Art::Budget) => 2,
            _ => 1,
        };
        let faellig = if p.art == Art::Budget {
            "laufend".to_string()
        } else if t.datum != t.regulaer {
            datum::anzeigen_kurz(t.datum)
        } else {
            format!("{:02}.", t.datum.day())
        };
        let hochrechnung = if p.art == Art::Budget && monat == Monat::von(heute) {
            super::hochrechnung::fuer_posten(h, p, heute)?
        } else {
            None
        };
        let balken = (p.art == Art::Budget && !t.entfaellt).then(|| {
            super::budget::Balken::neu(
                t.betrag,
                w.ist.ist,
                hochrechnung
                    .as_ref()
                    .map(|x| Cent::new(x.kennzahl.betrag.cent)),
                None,
            )
        });
        let hinweis = tageswechsel(p, &posten, monat);
        let zeile = Blattzeile {
            posten_id: p.id,
            name: p.name.clone(),
            konto: if nach_draussen(p) {
                format!(
                    "{} → eigenes Konto außerhalb",
                    namen.get(&p.konto_id).cloned().unwrap_or_default()
                )
            } else {
                konto_text(p, &namen)
            },
            faellig,
            plan: super::plan_anzeige(p.art, t.betrag),
            plan_eingabe: t.betrag.zahl(),
            ist: (w.ist.anzahl > 0).then(|| w.ist.ist.into()),
            offen: (w.offen != Cent::NULL).then(|| w.offen.into()),
            abweichung: w.abweichung.filter(|a| *a != Cent::NULL).map(vorzeichen),
            stand: w.stand,
            zustand: w.zustand.into(),
            ausnahme: t.ausnahme,
            // Wechselt der Tag, bleibt die Zeile offen: Der Satz soll zu sehen sein.
            erledigt: w.erledigt && !t.ausnahme && hinweis.is_none(),
            buchungen: w.ist.anzahl,
            schluessel: zeilen_schluessel(monat, p.id),
            hinweis,
            hochrechnung,
            balken,
        };
        inhalt[gruppe].push((t.datum, zeile, t.betrag, w.ist.ist));
    }
    let mut gruppen = Vec::new();
    let mut summen = Vec::new();
    for ((kennung, titel), mut zeilen) in gruppen_namen.into_iter().zip(inhalt) {
        zeilen.sort_by(|a, b| {
            (a.1.faellig == "laufend", a.0, a.1.posten_id).cmp(&(
                b.1.faellig == "laufend",
                b.0,
                b.1.posten_id,
            ))
        });
        let plan: Cent = zeilen.iter().map(|z| z.2).sum();
        let ist: Cent = zeilen.iter().map(|z| z.3).sum();
        summen.push((plan, ist));
        if zeilen.is_empty() {
            continue;
        }
        gruppen.push(Blattgruppe {
            kennung: kennung.into(),
            titel: titel.into(),
            // Die Summe der Budgets ist selbst ein Budget-Betrag: dieselbe Anzeigeform wie
            // ihre Zeilen (glatt ohne Cent). Alle anderen Gruppen sind Zahlungen mit Cent.
            plan: if kennung == "budget" {
                BetragAnzeige::budget(plan)
            } else {
                plan.into()
            },
            ist: ist.into(),
            schluessel: format!("plan:{}:{kennung}", monat.text()),
            zeilen: zeilen.into_iter().map(|z| z.1).collect(),
        });
    }
    let uebrig_plan = summen[0].0 - summen[1].0 - summen[2].0;
    let uebrig_ist = summen[0].1 - summen[1].1 - summen[2].1;
    let laufend = monat == Monat::von(heute);
    let plan_kennzahl = plan_kennzahl(monat, &summen, uebrig_plan);
    let ueberschuss = crate::rechnen::ueberschuss(h, monat.erster(), monat.letzter())?;
    let ungeplant = Kennzahl {
        schluessel: format!("plan:{}:ungeplant", monat.text()),
        titel: format!("Nicht im Plan · {}", monat.titel()),
        betrag: (Cent::new(ueberschuss.betrag.cent) - uebrig_ist).into(),
        rechenweg: vec![
            RechenZeile {
                text: "Überschuss aus allen Buchungen (Einnahmen − Ausgaben)".into(),
                betrag: ueberschuss.betrag.clone(),
            },
            RechenZeile {
                text: "minus Ist der Planposten (Einnahmen − feste Ausgaben − Budgets)".into(),
                betrag: (-uebrig_ist).into(),
            },
        ],
        untertitel: None,
    };
    Ok(Monatsblatt {
        monat: monat.text(),
        titel: monat.titel(),
        monat_name: monat.name().into(),
        erster_tag: datum::anzeigen(monat.erster()),
        laufend,
        vorher: monat.plus(-1).text(),
        nachher: monat.plus(1).text(),
        leer: gruppen.is_empty(),
        gruppen,
        uebrig_plan: uebrig_plan.into(),
        uebrig_ist: uebrig_ist.into(),
        uebrig_schluessel: format!("plan:{}:uebrig", monat.text()),
        uebrig_hinweis: "Einnahmen − feste Ausgaben − Budgets, wie geplant. Umbuchungen zwischen eigenen Konten zählen nicht. Was ohne Planposten gebucht wird, steht unten unter „Nicht im Plan“."
            .into(),
        plan_kennzahl,
        ueberschuss_titel: if laufend {
            "Überschuss bisher".into()
        } else {
            "Überschuss".into()
        },
        ueberschuss_unter: "Einnahmen − Ausgaben aller Buchungen".into(),
        ueberschuss_hinweis: "Alle Einnahmen minus alle Ausgaben des Monats – auch Buchungen ohne Planposten. Umbuchungen zwischen eigenen Konten zählen nicht. Dieselbe Zahl wie „Überschuss je Monat“ unter Überblick › Auswertungen."
            .into(),
        ueberschuss,
        ungeplant,
        ungeplant_text: "Buchungen ohne Planposten (Einnahmen − Ausgaben)".into(),
        auswahl: auswahl(h)?,
    })
}

/// „Übrig laut Plan“ mit Rechenweg aus den Gruppensummen des Plans.
fn plan_kennzahl(monat: Monat, summen: &[(Cent, Cent)], uebrig_plan: Cent) -> Kennzahl {
    Kennzahl {
        schluessel: format!("plan:{}:uebrig:plan", monat.text()),
        titel: "Übrig laut Plan".into(),
        betrag: uebrig_plan.into(),
        rechenweg: vec![
            RechenZeile {
                text: "Einnahmen laut Plan".into(),
                betrag: summen[0].0.into(),
            },
            RechenZeile {
                text: "minus feste Ausgaben laut Plan".into(),
                betrag: (-summen[1].0).into(),
            },
            RechenZeile {
                text: "minus Budgets laut Plan (Umbuchungen zwischen eigenen Konten zählen nicht)"
                    .into(),
                betrag: (-summen[2].0).into(),
            },
        ],
        untertitel: Some(format!("für {}", monat.titel())),
    }
}

/// Kachel „Übrig laut Plan“ für den Start: dieselbe Kennzahl wie im Monatsblatt des laufenden
/// Monats (gleicher Schlüssel, gleicher Rechenweg). Dazu der Überschuss bisher (zweiter Wert der
/// Kachel, gleicher Schlüssel wie in Monatsblatt und Auswertungen).
/// Ohne Plan gibt es keine Kachel – lieber eine Lücke als eine erfundene Zahl.
pub fn start_kennzahl(h: &Haushalt, heute: Tag) -> Ergebnis<Option<(Kennzahl, Kennzahl)>> {
    if !super::hat_plan(h)? {
        return Ok(None);
    }
    let blatt = monatsblatt(h, Monat::von(heute), heute)?;
    Ok(Some((blatt.plan_kennzahl, blatt.ueberschuss)))
}

/// Betrag mit ausdrücklichem Plus („+5,00 €“), damit eine Abweichung als solche lesbar ist.
fn vorzeichen(c: Cent) -> BetragAnzeige {
    let mut anzeige: BetragAnzeige = c.into();
    if c > Cent::NULL {
        anzeige.text = format!("+{}", anzeige.text);
    }
    anzeige
}

#[derive(Clone, Debug, Serialize)]
pub struct BuchungZeile {
    pub umsatz_id: i64,
    /// „01.11.2026“
    pub datum: String,
    pub konto: String,
    pub gegenpartei: String,
    pub zweck: String,
    pub betrag: BetragAnzeige,
    pub von_hand: bool,
}

/// Für das Seitenpanel „Ist“: die Buchungen hinter einer Zeile des Monatsblatts.
#[derive(Clone, Debug, Serialize)]
pub struct PlanBuchungen {
    pub posten_id: i64,
    pub monat: String,
    /// „Miete · November 2026“
    pub titel: String,
    pub plan: BetragAnzeige,
    pub ist: BetragAnzeige,
    pub offen: BetragAnzeige,
    pub schluessel: String,
    pub stand: String,
    pub budget: bool,
    pub zugeordnet: Vec<BuchungZeile>,
    /// Buchungen ohne Zuordnung, die von Hand zugeordnet werden könnten.
    pub moeglich: Vec<BuchungZeile>,
}

fn buchung_zeile(b: &Buchung, von_hand: bool, namen: &HashMap<i64, String>) -> BuchungZeile {
    BuchungZeile {
        umsatz_id: b.id,
        datum: datum::anzeigen(b.datum),
        konto: namen.get(&b.konto_id).cloned().unwrap_or_default(),
        gegenpartei: b.gegenpartei.clone(),
        zweck: b.zweck.clone(),
        betrag: b.betrag.into(),
        von_hand,
    }
}

pub fn buchungen(
    h: &Haushalt,
    posten_id: i64,
    monat: Monat,
    heute: Tag,
) -> Ergebnis<PlanBuchungen> {
    let p = super::posten_laden(h, posten_id)?;
    let t = termine::termin(&p, monat).ok_or_else(|| {
        Fehler::Ungueltig(format!(
            "„{}“ hat im {} keinen Termin.",
            p.name,
            monat.titel()
        ))
    })?;
    let erfuellt = Erfuellungen::laden(h)?;
    let w = werte(h, &p, &t, &erfuellt, heute)?;
    let namen: HashMap<i64, String> = {
        let mut stmt = h.conn.prepare("SELECT id, name FROM konto")?;
        let zeilen = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        zeilen.collect::<Result<_, _>>()?
    };
    let zugeordnet: Vec<BuchungZeile> = match p.art {
        Art::Fest => abgleich::termin_buchungen(h, posten_id, monat)?
            .iter()
            .map(|(b, von_hand)| buchung_zeile(b, *von_hand, &namen))
            .collect(),
        Art::Budget => {
            let von_hand: Vec<i64> = abgleich::termin_buchungen(h, posten_id, monat)?
                .iter()
                .map(|(b, _)| b.id)
                .collect();
            abgleich::budget_buchungen(h, &p, monat)?
                .iter()
                .map(|b| buchung_zeile(b, von_hand.contains(&b.id), &namen))
                .collect()
        }
    };
    let moeglich = abgleich::moegliche_buchungen(h, &p, monat)?
        .iter()
        .map(|b| buchung_zeile(b, false, &namen))
        .collect();
    Ok(PlanBuchungen {
        posten_id,
        monat: monat.text(),
        titel: format!("{} · {}", p.name, monat.titel()),
        plan: super::plan_anzeige(p.art, t.betrag),
        ist: w.ist.ist.into(),
        offen: w.offen.into(),
        schluessel: zeilen_schluessel(monat, posten_id),
        stand: w.stand,
        budget: p.art == Art::Budget,
        zugeordnet,
        moeglich,
    })
}

/// Ein Planposten, wie ihn das Formular im Seitenpanel zeigt und zurückgibt.
/// Betrag und Daten sind Text in deutscher Schreibweise; gelesen wird im Kern.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PostenEingabe {
    /// Leer = neuer Posten.
    pub id: Option<i64>,
    pub name: String,
    pub konto_id: i64,
    pub gegenkonto_id: Option<i64>,
    pub kategorie_id: Option<i64>,
    pub richtung: Richtung,
    pub art: Art,
    /// „1.240,00“
    pub betrag: String,
    pub rhythmus: Rhythmus,
    pub faelligkeitstag: u8,
    /// „01.10.2026“
    pub ab: String,
    /// Leer = ohne Ende.
    pub bis: String,
    pub gehalt: bool,
    pub person_id: Option<i64>,
    pub suchtext: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PostenAngaben {
    pub eingabe: PostenEingabe,
    /// Betragsänderungen als fertige Sätze, z. B. „ab 01.12.2026: 1.000,00 €“.
    pub aenderungen: Vec<String>,
    /// „Dezember 2026“ – der Monat, auf den sich die Ausnahme-Knöpfe beziehen.
    pub monat_titel: String,
    /// Hat der Posten in diesem Monat einen Termin? Nur dann sind Ausnahmen möglich.
    pub termin_im_monat: bool,
    /// Beschreibung der Ausnahme dieses Monats, falls es eine gibt.
    pub ausnahme: Option<String>,
    /// Die Ausnahme hat einen eigenen Betrag, der sich für die Folgemonate übernehmen lässt.
    pub ausnahme_uebernehmbar: bool,
}

fn ausnahme_text(art: Art, a: &Ausnahme) -> String {
    if a.entfaellt {
        return format!("Entfällt im {}.", a.monat.titel());
    }
    let mut teile = Vec::new();
    if let Some(betrag) = a.betrag {
        teile.push(format!("Betrag {}", super::plan_text(art, betrag)));
    }
    if let Some(tag) = a.datum {
        teile.push(format!("verschoben auf {}", datum::anzeigen(tag)));
    }
    format!("Nur im {}: {}.", a.monat.titel(), teile.join(", "))
}

/// Angaben eines Planpostens für das Formular; `monat` ist der gerade gezeigte Monat.
pub fn posten_angaben(h: &Haushalt, id: i64, monat: Monat) -> Ergebnis<PostenAngaben> {
    let p = super::posten_laden(h, id)?;
    let ausnahme = p.ausnahmen.iter().find(|a| a.monat == monat);
    Ok(PostenAngaben {
        eingabe: PostenEingabe {
            id: Some(p.id),
            name: p.name.clone(),
            konto_id: p.konto_id,
            gegenkonto_id: p.gegenkonto_id,
            kategorie_id: p.kategorie_id,
            richtung: p.richtung,
            art: p.art,
            betrag: p.betrag.zahl(),
            rhythmus: p.rhythmus,
            faelligkeitstag: p.faelligkeitstag,
            ab: datum::anzeigen(p.ab),
            bis: p.bis.map(datum::anzeigen).unwrap_or_default(),
            gehalt: p.gehalt,
            person_id: p.person_id,
            suchtext: p.suchtext.clone(),
        },
        aenderungen: p
            .aenderungen
            .iter()
            .map(|(ab, betrag)| {
                format!(
                    "ab {}: {}",
                    datum::anzeigen(*ab),
                    super::plan_text(p.art, *betrag)
                )
            })
            .collect(),
        monat_titel: monat.titel(),
        termin_im_monat: termine::regulaerer_tag(&p, monat).is_some(),
        ausnahme: ausnahme.map(|a| ausnahme_text(p.art, a)),
        ausnahme_uebernehmbar: ausnahme.is_some_and(|a| !a.entfaellt && a.betrag.is_some()),
    })
}

pub fn betrag_lesen(text: &str) -> Ergebnis<Cent> {
    let betrag: Cent = text
        .parse()
        .map_err(|e: crate::geld::KeinBetrag| Fehler::Ungueltig(e.to_string()))?;
    if betrag.ist_negativ() {
        return Err(Fehler::Ungueltig(
            "Bitte den Betrag ohne Minus eingeben. Ob Geld kommt oder geht, sagt die Richtung."
                .into(),
        ));
    }
    Ok(betrag)
}

pub fn tag_lesen(text: &str, feld: &str) -> Ergebnis<Tag> {
    datum::lesen(text).ok_or_else(|| {
        Fehler::Ungueltig(format!(
            "„{}“ ist kein gültiges Datum für „{feld}“. Erwartet wird zum Beispiel 01.12.2026.",
            text.trim()
        ))
    })
}

/// Speichert das Formular: legt an (ohne `id`) oder ändert. Gibt die Nummer des Postens zurück.
pub fn posten_speichern(h: &Haushalt, e: &PostenEingabe) -> Ergebnis<i64> {
    let ab = tag_lesen(&e.ab, "ab")?;
    let umbuchung = e.richtung == Richtung::Umbuchung;
    let angaben = NeuerPlanposten {
        name: e.name.clone(),
        konto_id: e.konto_id,
        gegenkonto_id: e.gegenkonto_id.filter(|_| umbuchung),
        kategorie_id: e.kategorie_id,
        richtung: e.richtung,
        art: e.art,
        betrag: betrag_lesen(&e.betrag)?,
        rhythmus: e.rhythmus,
        // Bei einmaligen Posten zählt allein das Datum.
        faelligkeitstag: if e.rhythmus == Rhythmus::Einmalig {
            ab.day()
        } else {
            e.faelligkeitstag
        },
        ab,
        bis: if e.bis.trim().is_empty() {
            None
        } else {
            Some(tag_lesen(&e.bis, "bis")?)
        },
        gehalt: e.gehalt && e.richtung == Richtung::Einnahme,
        person_id: e.person_id,
        suchtext: e.suchtext.clone(),
    };
    match e.id {
        Some(id) => {
            super::posten_aendern(h, id, &angaben)?;
            Ok(id)
        }
        None => super::posten_anlegen(h, &angaben),
    }
}

/// Rückfrage vor dem Ändern eines Planbetrags in der Tabelle: liest die Eingabe und formuliert die Frage.
#[derive(Clone, Debug, Serialize)]
pub struct BetragFrage {
    /// „Miete von 1.240,00 € auf 1.300,00 € ändern:“
    pub text: String,
    /// „Nur im November“
    pub nur_monat: String,
    /// „Ab November dauerhaft“
    pub dauerhaft: String,
    /// Die Eingabe entspricht dem bisherigen Betrag – es gibt nichts zu ändern.
    pub unveraendert: bool,
}

pub fn betrag_frage(
    h: &Haushalt,
    posten_id: i64,
    monat: Monat,
    eingabe: &str,
) -> Ergebnis<BetragFrage> {
    let p = super::posten_laden(h, posten_id)?;
    let t = termine::termin(&p, monat).ok_or_else(|| {
        Fehler::Ungueltig(format!(
            "„{}“ hat im {} keinen Termin.",
            p.name,
            monat.titel()
        ))
    })?;
    let neu = betrag_lesen(eingabe)?;
    Ok(BetragFrage {
        text: format!(
            "{} von {} auf {} ändern:",
            p.name,
            super::plan_text(p.art, t.betrag),
            super::plan_text(p.art, neu)
        ),
        nur_monat: format!("Nur im {}", monat.name()),
        dauerhaft: format!("Ab {} dauerhaft", monat.name()),
        unveraendert: neu == t.betrag && !t.entfaellt,
    })
}

/// Planbetrag aus der Tabelle ändern: nur für diesen Monat (Ausnahme) oder ab diesem Monat dauerhaft.
pub fn betrag_aendern(
    h: &Haushalt,
    posten_id: i64,
    monat: Monat,
    eingabe: &str,
    dauerhaft: bool,
) -> Ergebnis<()> {
    h.schreibbar()?;
    let betrag = betrag_lesen(eingabe)?;
    if dauerhaft {
        // Eine Ausnahme dieses Monats würde den neuen Dauerbetrag überdecken.
        h.conn.execute(
            "UPDATE planposten_ausnahme SET betrag_cent = NULL
             WHERE planposten_id = ?1 AND monat = ?2 AND entfaellt = 0 AND datum IS NOT NULL",
            params![posten_id, monat.text()],
        )?;
        h.conn.execute(
            "DELETE FROM planposten_ausnahme WHERE planposten_id = ?1 AND monat = ?2 AND datum IS NULL",
            params![posten_id, monat.text()],
        )?;
        super::betrag_aendern_ab(h, posten_id, monat.erster(), betrag)
    } else {
        super::betrag_nur_im_monat(h, posten_id, monat, betrag)
    }
}
