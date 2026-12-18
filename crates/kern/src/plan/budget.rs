//! Schritt 10 · B2a: Ein Budget ändern in drei Schritten – **Vorschau → Setzen → Rückgängig**.
//!
//! Derselbe Weg dient der Budgetlinie (Monatsblatt, Start), „Budget festlegen“ im Aktionsmenü der
//! Auswertungen und der Befehlsleiste:
//! - [`vorschau`] zeigt nur die Wirkung eines Betrags. Gerechnet wird mit dem Monatsblatt selbst:
//!   Die Änderung wird in einem Sicherungspunkt ausgeführt, das Blatt gelesen und alles wieder
//!   zurückgenommen – so gibt es keine zweite Rechnung, die abweichen könnte.
//! - [`setzen`] speichert („ab diesem Monat dauerhaft“, wie die Tabelle im Monatsblatt) und merkt
//!   sich als Vorgang, was vorher galt.
//! - [`zuruecknehmen`] stellt genau das wieder her – solange das Budget seither nicht noch
//!   einmal geändert wurde.
//!
//! Ein Budget gehört zu einer Kategorie auf einem Konto. Gibt es für eine Kategorie noch keines,
//! legt `setzen` eines an (auf dem Konto, von dem diese Ausgaben zuletzt meist abgingen).

use super::blatt::{self, Blattzeile, Monatsblatt};
use super::kalender::Monat;
use super::{Art, NeuerPlanposten, Planposten, Rhythmus, Richtung, termine};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Höchstbetrag eines Budgets (Schutz vor Tippfehlern): 100.000 €.
const HOECHSTENS: i64 = 10_000_000;

/// Der Balken eines Budgets: verbraucht, hochgerechnet und Budget als fertige Promille-Werte
/// einer gemeinsamen Skala – die Oberfläche trägt nur auf.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct Balken {
    pub verbraucht: u32,
    /// Hochrechnung bis Monatsende; `None`, wenn es (noch) keine gibt.
    pub hochgerechnet: Option<u32>,
    /// Lage der Budgetlinie.
    pub budget: u32,
    /// Schon mehr ausgegeben als das Budget.
    pub ueber: bool,
    /// Die Hochrechnung liegt über dem Budget.
    pub hochrechnung_ueber: bool,
    /// Für Vorleser: „268,00 € von 450 € verbraucht, bei diesem Tempo etwa 520 €“.
    pub text: String,
    /// Ende der Skala in Cent.
    pub skala: i64,
}

impl Balken {
    /// `skala`: festes Ende der Skala (für die Vorschau beim Ziehen); sonst reicht sie bis zum
    /// größten der drei Werte.
    pub fn neu(plan: Cent, ist: Cent, hoch: Option<Cent>, skala: Option<i64>) -> Balken {
        let ist = ist.max(Cent::NULL);
        let groesster = plan
            .als_cent()
            .max(ist.als_cent())
            .max(hoch.map_or(0, Cent::als_cent));
        let skala = skala.unwrap_or(groesster).max(groesster).max(1);
        let lage = |c: Cent| ((c.als_cent().clamp(0, skala) * 1000 + skala / 2) / skala) as u32;
        let mut text = format!(
            "{} von {} verbraucht",
            ist.anzeigen(),
            plan.anzeigen_budget()
        );
        if let Some(h) = hoch {
            text.push_str(&format!(", bei diesem Tempo {}", h.anzeigen_etwa()));
        }
        Balken {
            verbraucht: lage(ist),
            hochgerechnet: hoch.map(lage),
            budget: lage(plan),
            ueber: ist > plan,
            hochrechnung_ueber: hoch.is_some_and(|h| h > plan),
            text,
            skala,
        }
    }
}

/// Welches Budget gemeint ist: ein vorhandenes (`posten_id`) oder das einer Kategorie
/// (`kategorie_id` – vorhanden oder noch anzulegen).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BudgetZiel {
    pub posten_id: Option<i64>,
    pub kategorie_id: Option<i64>,
}

/// Einstellbereich des Reglers, alles in Cent.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Regler {
    pub min: i64,
    pub max: i64,
    pub schritt: i64,
    pub wert: i64,
    /// Beschriftung der Enden: „0 €“, „900 €“.
    pub min_text: String,
    pub max_text: String,
}

/// Die Wirkung eines Budget-Betrags – nichts davon ist gespeichert.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BudgetVorschau {
    pub ziel: BudgetZiel,
    /// Name des Budgets („Lebensmittel“).
    pub name: String,
    /// „Dezember 2026“
    pub monat: String,
    /// „Budget für Lebensmittel · ab Dezember 2026“
    pub titel: String,
    /// Für diese Kategorie gibt es noch kein Budget; „Übernehmen“ legt es an.
    pub neu: bool,
    /// Konto, auf dem das Budget zählt.
    pub konto: String,
    /// Das gespeicherte Budget (bei `neu`: keines).
    pub bisher: Option<BetragAnzeige>,
    /// Der Betrag der Vorschau.
    pub betrag: BetragAnzeige,
    /// Kennzahl-Namen von Budget und Verbrauch – wie im Monatsblatt („…:plan“, „…:ist“). Weicht
    /// die Vorschau vom Gespeicherten ab, tragen Budget, „frei“ und „Übrig laut Plan“ den Zusatz
    /// „|vorschau=<Cent>“: Dieselbe Seite zeigt dann zwei verschiedene Zahlen, also zwei Namen.
    pub betrag_schluessel: String,
    pub verbraucht_schluessel: String,
    /// Der Betrag, wie ihn die Spalte „Plan“ des Monatsblatts schreibt (mit Cent).
    pub betrag_im_blatt: BetragAnzeige,
    /// Die Vorschau entspricht dem Gespeicherten – es gibt nichts zu übernehmen.
    pub unveraendert: bool,
    pub regler: Regler,
    pub verbraucht: BetragAnzeige,
    pub balken: Balken,
    /// „66 % verbraucht“ bzw. „40,00 € über dem Budget“ – mit dem Betrag der Vorschau.
    pub stand: String,
    /// „achtung“ oder „neutral“.
    pub zustand: String,
    /// „Noch frei bis Monatsende“ – dieselbe Zahl wie „offen“ im Monatsblatt.
    pub frei: Kennzahl,
    /// „Bei diesem Tempo: etwa 520 € von 480 €“
    pub hochrechnung: Option<String>,
    /// „voraussichtlich etwa 40 € über dem Budget“
    pub hochrechnung_hinweis: Option<String>,
    /// „Übrig laut Plan“ mit dem Betrag der Vorschau und (zum Vergleich) wie gespeichert.
    pub uebrig: Kennzahl,
    pub uebrig_bisher: BetragAnzeige,
    /// Fertige Sätze zur Wirkung, einer je Zeile.
    pub wirkung: Vec<String>,
}

/// Antwort auf [`setzen`].
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct BudgetGesetzt {
    pub meldung: String,
    /// Kennung für [`zuruecknehmen`].
    pub vorgang: i64,
    pub posten_id: i64,
}

#[derive(Serialize, Deserialize, Default)]
struct Vorher {
    /// Betragsänderung zum Monatsersten, die es schon gab.
    betrag_ab: Option<i64>,
    /// Ausnahme dieses Monats: (entfällt, Betrag, Datum).
    ausnahme: Option<(bool, Option<i64>, Option<String>)>,
}

fn kategorie_name(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.conn
        .query_row(
            "SELECT name FROM kategorie WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diese Kategorie gibt es nicht (mehr).".into()))
}

/// Das Budget zum Ziel, falls es eines gibt (im Monat mit Termin).
fn finden(h: &Haushalt, ziel: &BudgetZiel, monat: Monat) -> Ergebnis<Option<Planposten>> {
    if let Some(id) = ziel.posten_id {
        let p = super::posten_laden(h, id)?;
        if p.art != Art::Budget {
            return Err(Fehler::Ungueltig(format!("„{}“ ist kein Budget.", p.name)));
        }
        return Ok(Some(p));
    }
    let Some(kategorie) = ziel.kategorie_id else {
        return Err(Fehler::Ungueltig(
            "Bitte ein Budget oder eine Kategorie angeben.".into(),
        ));
    };
    kategorie_name(h, kategorie)?;
    Ok(super::alle_posten(h)?.into_iter().find(|p| {
        p.art == Art::Budget
            && p.richtung == Richtung::Ausgabe
            && p.kategorie_id == Some(kategorie)
            && termine::termin(p, monat).is_some()
    }))
}

/// Konto für ein neues Budget: von dem die Ausgaben der Kategorie (samt Unterkategorien) in den
/// letzten drei Monaten meist abgingen; sonst das erste aktive Haushaltskonto.
fn konto_fuer(h: &Haushalt, kategorie: i64, heute: Tag) -> Ergebnis<i64> {
    let ab = datum::iso(Monat::von(heute).plus(-3).erster());
    let meist: Option<i64> = h
        .conn
        .query_row(
            "SELECT u.konto_id FROM umsatz u JOIN konto k ON k.id = u.konto_id AND k.aktiv = 1
             WHERE u.betrag_cent < 0 AND u.datum >= ?2
               AND u.kategorie_id IN (SELECT id FROM kategorie WHERE id = ?1 OR eltern_id = ?1)
             GROUP BY u.konto_id ORDER BY SUM(u.betrag_cent), u.konto_id LIMIT 1",
            params![kategorie, ab],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(k) = meist {
        return Ok(k);
    }
    h.conn
        .query_row(
            "SELECT id FROM konto WHERE aktiv = 1 ORDER BY haushaltskonto DESC, sortierung, id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Für ein Budget braucht es zuerst ein Konto.".into()))
}

fn betrag_pruefen(cent: i64) -> Ergebnis<Cent> {
    if cent < 0 {
        return Err(Fehler::Ungueltig(
            "Bitte den Betrag ohne Minus eingeben.".into(),
        ));
    }
    if cent > HOECHSTENS {
        return Err(Fehler::Ungueltig(format!(
            "Ein Budget über {} ist vermutlich ein Tippfehler.",
            Cent::new(HOECHSTENS).anzeigen_budget()
        )));
    }
    Ok(Cent::new(cent))
}

/// Führt die Änderung aus (ohne Vorgang): neues Budget anlegen oder den Betrag ab `monat`
/// dauerhaft ändern. Rückgabe: (Posten, angelegt?, was vorher galt).
///
/// `still` (nur für die Vorschau, die danach alles zurücknimmt): dieselben Änderungen an den
/// Tabellen, aber ohne Protokoll, ohne neuen Abgleich aller Planposten und ohne Engpassprüfung –
/// der Verbrauch eines Budgets hängt davon nicht ab, und beim Ziehen des Reglers zählt jede
/// Zehntelsekunde. Ein Test hält fest, dass Vorschau und gespeicherter Stand dasselbe zeigen.
fn anwenden(
    h: &Haushalt,
    heute: Tag,
    ziel: &BudgetZiel,
    monat: Monat,
    betrag: Cent,
    still: bool,
) -> Ergebnis<(i64, bool, Vorher)> {
    h.schreibbar()?;
    match finden(h, ziel, monat)? {
        Some(p) => {
            if termine::regulaerer_tag(&p, monat).is_none() {
                return Err(Fehler::Ungueltig(format!(
                    "„{}“ hat im {} keinen Termin.",
                    p.name,
                    monat.titel()
                )));
            }
            let ab = datum::iso(monat.erster());
            let vorher = Vorher {
                betrag_ab: h
                    .conn
                    .query_row(
                        "SELECT betrag_cent FROM planposten_betrag WHERE planposten_id = ?1 AND ab = ?2",
                        params![p.id, ab],
                        |r| r.get(0),
                    )
                    .optional()?,
                ausnahme: h
                    .conn
                    .query_row(
                        "SELECT entfaellt, betrag_cent, datum FROM planposten_ausnahme
                         WHERE planposten_id = ?1 AND monat = ?2",
                        params![p.id, monat.text()],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()?,
            };
            // Wie „Ab <Monat> dauerhaft“ in der Tabelle des Monatsblatts.
            if still {
                dauerhaft_still(h, p.id, monat, betrag)?;
            } else {
                blatt::betrag_aendern(h, p.id, monat, &betrag.zahl(), true)?;
            }
            Ok((p.id, false, vorher))
        }
        None => {
            let kategorie = ziel.kategorie_id.expect("in finden geprüft");
            let neu = NeuerPlanposten {
                name: kategorie_name(h, kategorie)?,
                konto_id: konto_fuer(h, kategorie, heute)?,
                gegenkonto_id: None,
                kategorie_id: Some(kategorie),
                richtung: Richtung::Ausgabe,
                art: Art::Budget,
                betrag,
                rhythmus: Rhythmus::Monatlich,
                faelligkeitstag: 31,
                ab: monat.erster(),
                bis: None,
                gehalt: false,
                person_id: None,
                suchtext: String::new(),
            };
            let id = if still {
                super::posten_anlegen_still(h, &neu, "hand")?
            } else {
                super::posten_anlegen(h, &neu)?
            };
            Ok((id, true, Vorher::default()))
        }
    }
}

/// Die Tabellen-Änderungen von „ab diesem Monat dauerhaft“ (`blatt::betrag_aendern`), sonst nichts.
fn dauerhaft_still(h: &Haushalt, posten: i64, monat: Monat, betrag: Cent) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE planposten_ausnahme SET betrag_cent = NULL
         WHERE planposten_id = ?1 AND monat = ?2 AND entfaellt = 0 AND datum IS NOT NULL",
        params![posten, monat.text()],
    )?;
    h.conn.execute(
        "DELETE FROM planposten_ausnahme WHERE planposten_id = ?1 AND monat = ?2 AND datum IS NULL",
        params![posten, monat.text()],
    )?;
    h.conn.execute(
        "INSERT INTO planposten_betrag(planposten_id, ab, betrag_cent) VALUES (?1, ?2, ?3)
         ON CONFLICT(planposten_id, ab) DO UPDATE SET betrag_cent = excluded.betrag_cent",
        params![posten, datum::iso(monat.erster()), betrag.als_cent()],
    )?;
    Ok(())
}

/// Review 6: Ein Budget zählt die Ausgaben seiner Kategorie **und ihrer Unterkategorien**. Gibt es
/// auf demselben Konto ein Budget für den Bereich und eines für einen seiner Unterbereiche, zählen
/// beide dieselben Buchungen – im Plan ist das Geld dann zweimal vorgesehen. Verboten ist das
/// nicht (manche führen es bewusst so); die Vorschau sagt es aber, bevor gespeichert wird.
fn ueberschneidung(h: &Haushalt, p: &Planposten, monat: Monat) -> Ergebnis<Option<String>> {
    let Some(kategorie) = p.kategorie_id else {
        return Ok(None);
    };
    let eltern: Option<i64> = h
        .conn
        .query_row(
            "SELECT eltern_id FROM kategorie WHERE id = ?1",
            params![kategorie],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let mut oben = Vec::new();
    let mut unten = Vec::new();
    for x in super::alle_posten(h)? {
        if x.id == p.id
            || x.art != Art::Budget
            || x.richtung != Richtung::Ausgabe
            || x.konto_id != p.konto_id
        {
            continue;
        }
        let Some(t) = termine::termin(&x, monat) else {
            continue;
        };
        let Some(k) = x.kategorie_id else { continue };
        let text = format!("„{}“ ({})", x.name, t.betrag.anzeigen_budget());
        if Some(k) == eltern {
            oben.push(text);
        } else {
            let seine_eltern: Option<i64> = h
                .conn
                .query_row(
                    "SELECT eltern_id FROM kategorie WHERE id = ?1",
                    params![k],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            if seine_eltern == Some(kategorie) {
                unten.push(text);
            }
        }
    }
    Ok(if let Some(o) = oben.first() {
        Some(format!(
            "Achtung: Das Budget {o} zählt diese Ausgaben schon mit – mit beiden Budgets sind sie im Plan zweimal vorgesehen."
        ))
    } else if !unten.is_empty() {
        Some(format!(
            "Achtung: Dieses Budget zählt auch die Ausgaben mit, für die es schon ein eigenes Budget gibt: {} – im Plan sind sie zweimal vorgesehen.",
            unten.join(", ")
        ))
    } else {
        None
    })
}

fn budget_zeile(blatt: &Monatsblatt, posten: i64) -> Option<&Blattzeile> {
    blatt
        .gruppen
        .iter()
        .flat_map(|g| g.zeilen.iter())
        .find(|z| z.posten_id == posten)
}

/// Runder Schritt des Reglers: 5 € bis 250 €, 10 € bis 1.000 €, darüber 50 €.
fn schritt_fuer(max: i64) -> i64 {
    if max <= 25_000 {
        500
    } else if max <= 100_000 {
        1_000
    } else {
        5_000
    }
}

/// Einstellbereich: bis zum Doppelten des gespeicherten Budgets, mindestens bis über das schon
/// Ausgegebene und die Hochrechnung, auf einen runden Wert. Hängt nur vom **gespeicherten**
/// Stand ab, damit die Skala beim Ziehen stehen bleibt.
fn regler(bisher: Cent, ist: Cent, hoch: Option<Cent>, wert: Cent) -> Regler {
    let bedarf = (bisher.als_cent() * 2)
        .max(ist.als_cent() * 5 / 4)
        .max(hoch.map_or(0, |h| h.als_cent() * 5 / 4))
        .max(10_000);
    let schritt = schritt_fuer(bedarf);
    let rund = 10 * schritt;
    let max = (bedarf + rund - 1) / rund * rund;
    Regler {
        min: 0,
        max,
        schritt,
        wert: wert.als_cent().clamp(0, max),
        min_text: Cent::NULL.anzeigen_budget(),
        max_text: Cent::new(max).anzeigen_budget(),
    }
}

/// Zeigt, was ein Budget von `betrag_cent` bewirken würde. `None` = das gespeicherte Budget
/// (bei einer Kategorie ohne Budget: ein Vorschlag in Höhe der bisherigen Ausgaben, gerundet).
/// Gespeichert wird nichts.
pub fn vorschau(
    h: &Haushalt,
    heute: Tag,
    ziel: &BudgetZiel,
    betrag_cent: Option<i64>,
) -> Ergebnis<BudgetVorschau> {
    h.schreibbar()?;
    let monat = Monat::von(heute);
    let vorhanden = finden(h, ziel, monat)?;
    let blatt_bisher = blatt::monatsblatt(h, monat, heute)?;
    let zeile_bisher = vorhanden
        .as_ref()
        .and_then(|p| budget_zeile(&blatt_bisher, p.id));
    let bisher = zeile_bisher.map(|z| Cent::new(z.plan.cent));
    let hoch_bisher = zeile_bisher
        .and_then(|z| z.hochrechnung.as_ref())
        .map(|x| Cent::new(x.kennzahl.betrag.cent));

    // Sicherungspunkt: ändern, Monatsblatt lesen, alles zurücknehmen.
    let schritt = h.schritt()?;
    let gelesen = (|| {
        // Ohne Betrag und ohne Budget: erst mit 0 anlegen, um den Verbrauch zu sehen.
        let erster = betrag_pruefen(betrag_cent.or(bisher.map(Cent::als_cent)).unwrap_or(0))?;
        let (posten, angelegt, _) = anwenden(h, heute, ziel, monat, erster, true)?;
        let mut b = blatt::monatsblatt(h, monat, heute)?;
        let mut betrag = erster;
        if betrag_cent.is_none() && angelegt {
            // Vorschlag: was bisher ausgegeben bzw. hochgerechnet ist, auf 10 € aufgerundet.
            let z = budget_zeile(&b, posten);
            let ist = z.and_then(|z| z.ist.as_ref()).map_or(0, |i| i.cent);
            let hoch = z
                .and_then(|z| z.hochrechnung.as_ref())
                .map_or(0, |x| x.kennzahl.betrag.cent);
            betrag = Cent::new((ist.max(hoch).max(1) + 999) / 1_000 * 1_000);
            dauerhaft_still(h, posten, monat, betrag)?;
            b = blatt::monatsblatt(h, monat, heute)?;
        }
        let p = super::posten_laden(h, posten)?;
        let konto: String = h.conn.query_row(
            "SELECT name FROM konto WHERE id = ?1",
            params![p.konto_id],
            |r| r.get(0),
        )?;
        let doppelt = ueberschneidung(h, &p, monat)?;
        Ok::<_, Fehler>((posten, angelegt, betrag, b, p.name.clone(), konto, doppelt))
    })();
    schritt.rollback()?;
    let (posten, angelegt, betrag, blatt_neu, name, konto, ueberschneidung) = gelesen?;

    let zeile = budget_zeile(&blatt_neu, posten).ok_or_else(|| {
        Fehler::Ungueltig(format!("„{name}“ hat im {} keinen Termin.", monat.titel()))
    })?;
    let ist = Cent::new(zeile.ist.as_ref().map_or(0, |i| i.cent));
    let hoch = zeile
        .hochrechnung
        .as_ref()
        .map(|x| Cent::new(x.kennzahl.betrag.cent));
    let regler = regler(bisher.unwrap_or(betrag), ist, hoch_bisher.or(hoch), betrag);
    let unveraendert = !angelegt && bisher == Some(betrag);
    // Ein neues Budget hat noch keine Nummer (die der Vorschau ist nur geliehen).
    let grund = if angelegt {
        format!(
            "plan:{}:budget-neu:{}",
            monat.text(),
            ziel.kategorie_id.unwrap_or_default()
        )
    } else {
        zeile.schluessel.clone()
    };
    let zusatz = if unveraendert {
        String::new()
    } else {
        format!("|vorschau={}", betrag.als_cent())
    };
    let frei = {
        let offen = (betrag - ist).max(Cent::NULL);
        Kennzahl {
            schluessel: format!("{grund}:offen{zusatz}"),
            titel: format!("{name} · noch frei bis Monatsende"),
            betrag: offen.into(),
            rechenweg: vec![
                crate::rechnen::RechenZeile {
                    text: format!("Budget {}", monat.titel()),
                    betrag: betrag.into(),
                },
                crate::rechnen::RechenZeile {
                    text: format!(
                        "Bisher ausgegeben bis {} (Erstattungen abgezogen)",
                        datum::anzeigen(heute)
                    ),
                    betrag: (-ist).into(),
                },
            ],
            untertitel: (ist > betrag).then(|| "Das Budget ist schon überschritten.".to_string()),
        }
    };
    let mut uebrig = blatt_neu.plan_kennzahl.clone();
    uebrig.schluessel.push_str(&zusatz);
    let uebrig_bisher = blatt_bisher.plan_kennzahl.betrag.clone();
    let mut wirkung = Vec::new();
    wirkung.push(if ist > betrag {
        format!(
            "Schon {} über diesem Budget – frei bleibt bis Monatsende nichts.",
            (ist - betrag).anzeigen()
        )
    } else {
        format!("Noch frei bis Monatsende: {}.", frei.betrag.text)
    });
    if let Some(x) = &zeile.hochrechnung {
        wirkung.push(match &x.hinweis {
            Some(hinweis) => format!("{} – {hinweis}.", x.text),
            None => format!("{}.", x.text),
        });
    }
    wirkung.push(if uebrig.betrag.cent == uebrig_bisher.cent {
        format!("Übrig laut Plan bleibt {}.", uebrig.betrag.text)
    } else {
        format!(
            "Übrig laut Plan: {} statt {}.",
            uebrig.betrag.text, uebrig_bisher.text
        )
    });
    wirkung.extend(ueberschneidung);
    Ok(BudgetVorschau {
        ziel: BudgetZiel {
            posten_id: (!angelegt).then_some(posten),
            kategorie_id: ziel.kategorie_id,
        },
        monat: monat.titel(),
        titel: if angelegt {
            format!("Neues Budget für {name} · ab {}", monat.titel())
        } else {
            format!("Budget für {name} · ab {}", monat.titel())
        },
        neu: angelegt,
        konto,
        bisher: bisher.map(|b| BetragAnzeige {
            cent: b.als_cent(),
            text: b.anzeigen_budget(),
            negativ: false,
        }),
        betrag: BetragAnzeige {
            cent: betrag.als_cent(),
            text: betrag.anzeigen_budget(),
            negativ: false,
        },
        betrag_schluessel: format!("{grund}:plan{zusatz}"),
        betrag_im_blatt: betrag.into(),
        verbraucht_schluessel: format!("{grund}:ist"),
        unveraendert,
        balken: Balken::neu(betrag, ist, hoch, Some(regler.max)),
        regler,
        verbraucht: ist.into(),
        stand: zeile.stand.clone(),
        zustand: zeile.zustand.clone(),
        frei,
        hochrechnung: zeile.hochrechnung.as_ref().map(|x| x.text.clone()),
        hochrechnung_hinweis: zeile.hochrechnung.as_ref().and_then(|x| x.hinweis.clone()),
        uebrig,
        uebrig_bisher,
        wirkung,
        name,
    })
}

/// Speichert das Budget ab dem laufenden Monat dauerhaft (oder legt es an) und merkt sich den
/// Vorgang für [`zuruecknehmen`].
pub fn setzen(
    h: &Haushalt,
    heute: Tag,
    ziel: &BudgetZiel,
    betrag_cent: i64,
) -> Ergebnis<BudgetGesetzt> {
    let betrag = betrag_pruefen(betrag_cent)?;
    let monat = Monat::von(heute);
    let schritt = h.schritt()?;
    let bisher = finden(h, ziel, monat)?
        .as_ref()
        .and_then(|p| termine::termin(p, monat))
        .map(|t| t.betrag);
    if bisher == Some(betrag) {
        return Err(Fehler::Ungueltig(format!(
            "Das Budget steht schon auf {}.",
            betrag.anzeigen_budget()
        )));
    }
    let (posten, angelegt, vorher) = anwenden(h, heute, ziel, monat, betrag, false)?;
    let name = super::posten_laden(h, posten)?.name.clone();
    h.conn.execute(
        "INSERT INTO budget_vorgang(planposten_id, monat, zeit, neu_cent, angelegt, vorher)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            posten,
            monat.text(),
            crate::datum::iso(heute),
            betrag.als_cent(),
            angelegt,
            serde_json::to_string(&vorher)?
        ],
    )?;
    let vorgang = h.conn.last_insert_rowid();
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &match bisher {
            Some(b) => format!(
                "Budget „{name}“ ab {} von {} auf {} geändert",
                monat.titel(),
                b.anzeigen_budget(),
                betrag.anzeigen_budget()
            ),
            None => format!(
                "Budget „{name}“ ab {} mit {} angelegt",
                monat.titel(),
                betrag.anzeigen_budget()
            ),
        },
    )?;
    schritt.commit()?;
    Ok(BudgetGesetzt {
        meldung: match bisher {
            Some(b) => format!(
                "Budget {name}: {} statt {} – ab {}.",
                betrag.anzeigen_budget(),
                b.anzeigen_budget(),
                monat.titel()
            ),
            None => format!(
                "Budget {name} angelegt: {} im Monat, ab {}.",
                betrag.anzeigen_budget(),
                monat.titel()
            ),
        },
        vorgang,
        posten_id: posten,
    })
}

/// Nimmt einen Vorgang von [`setzen`] zurück: Es gilt wieder, was vorher galt. Wurde das Budget
/// seither noch einmal geändert (oder gelöscht), bleibt es, wie es ist – mit einem klaren Satz.
pub fn zuruecknehmen(h: &Haushalt, vorgang: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let zeile: Option<(i64, String, i64, bool, String, bool)> = h
        .conn
        .query_row(
            "SELECT planposten_id, monat, neu_cent, angelegt, vorher, zurueckgenommen
             FROM budget_vorgang WHERE id = ?1",
            params![vorgang],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?;
    let Some((posten, monat, neu, angelegt, vorher, schon)) = zeile else {
        return Err(Fehler::Ungueltig(
            "Diese Änderung gibt es nicht (mehr).".into(),
        ));
    };
    if schon {
        return Err(Fehler::Ungueltig(
            "Diese Änderung ist schon zurückgenommen.".into(),
        ));
    }
    let monat = Monat::lesen(&monat)
        .ok_or_else(|| Fehler::Ungueltig("Der Vorgang ist nicht lesbar.".into()))?;
    let vorher: Vorher = serde_json::from_str(&vorher)?;
    let Ok(p) = super::posten_laden(h, posten) else {
        return Err(Fehler::Ungueltig(
            "Das Budget gibt es nicht mehr – es gibt nichts zurückzunehmen.".into(),
        ));
    };
    let jetzt = termine::termin(&p, monat).map(|t| t.betrag);
    if jetzt != Some(Cent::new(neu)) {
        return Err(Fehler::Ungueltig(format!(
            "Das Budget „{}“ wurde inzwischen noch einmal geändert. Es bleibt, wie es jetzt ist.",
            p.name
        )));
    }
    let schritt = h.schritt()?;
    let meldung = if angelegt {
        super::posten_loeschen(h, posten)?;
        format!("Zurückgenommen: Das Budget {} gibt es nicht mehr.", p.name)
    } else {
        let ab = datum::iso(monat.erster());
        h.conn.execute(
            "DELETE FROM planposten_betrag WHERE planposten_id = ?1 AND ab = ?2",
            params![posten, ab],
        )?;
        if let Some(cent) = vorher.betrag_ab {
            h.conn.execute(
                "INSERT INTO planposten_betrag(planposten_id, ab, betrag_cent) VALUES (?1, ?2, ?3)",
                params![posten, ab, cent],
            )?;
        }
        h.conn.execute(
            "DELETE FROM planposten_ausnahme WHERE planposten_id = ?1 AND monat = ?2",
            params![posten, monat.text()],
        )?;
        if let Some((entfaellt, betrag, tag)) = &vorher.ausnahme {
            h.conn.execute(
                "INSERT INTO planposten_ausnahme(planposten_id, monat, entfaellt, betrag_cent, datum)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![posten, monat.text(), entfaellt, betrag, tag],
            )?;
        }
        let p = super::posten_laden(h, posten)?;
        let wieder = termine::termin(&p, monat).map_or(Cent::NULL, |t| t.betrag);
        h.protokollieren(
            Quelle::Hand,
            "plan",
            &format!(
                "Budget „{}“ wieder auf {} (Änderung zurückgenommen)",
                p.name,
                wieder.anzeigen_budget()
            ),
        )?;
        super::nach_aenderung(h)?;
        format!(
            "Zurückgenommen: Budget {} steht wieder auf {}.",
            p.name,
            wieder.anzeigen_budget()
        )
    };
    h.conn.execute(
        "UPDATE budget_vorgang SET zurueckgenommen = 1 WHERE id = ?1",
        params![vorgang],
    )?;
    schritt.commit()?;
    Ok(meldung)
}
