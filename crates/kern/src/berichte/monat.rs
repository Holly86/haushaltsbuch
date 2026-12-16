//! Monatsbericht: am Monatsanfang ein kurzer Bericht über den Vormonat – Plan und Ist, Überschuss
//! und Auffälliges (größte Abweichungen vom Plan, neue wiederkehrende Zahlungen, teurere Verträge).
//!
//! Die Zahlen kommen aus dem Monatsblatt ([`crate::plan::blatt::monatsblatt`]) und tragen dessen
//! Kennzahl-Namen; ob der Monat vorläufig ist, sagt dieselbe Regel wie in den Auswertungen.
//! Gespeichert wird je Monat nur, dass es den Bericht gibt, ob er gelesen wurde, und der
//! Begleittext (Tabelle `bericht`) – gerechnet wird bei jedem Öffnen neu.
//!
//! Der Bericht entsteht beim ersten Öffnen des Programms im neuen Monat
//! ([`aufgaben_aktualisieren`], von „Zu erledigen“ aufgerufen): ein Punkt „Monatsbericht November
//! lesen“, der nach dem Öffnen verschwindet ([`gelesen`]).

use super::text::{self, Art as TextArt, Begleittext, Vorlage};
use super::{Zeile, punkt};
use crate::aufgaben::{self, Bezug, NeueAufgabe};
use crate::auswertung::{self, Abfrage, Gruppe, Kennzahl as Was};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::kategorien::liste::Auswahlpunkt;
use crate::plan::blatt::{self, Monatsblatt};
use crate::plan::kalender::Monat;
use crate::rechnen::Kennzahl;
use crate::vorschlaege::{self, erkennen::FundArt};
use crate::{Ergebnis, Fehler, Haushalt, waechter};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

/// Art der Aufgabe in „Zu erledigen“.
pub const ART_AUFGABE: &str = "berichte.monat";
/// Bezug der Aufgabe: `id` ist der Monat als Zahl (202611).
pub const BEZUG: &str = "bericht_monat";
/// So viele Abweichungen vom Plan zeigt der Bericht.
pub const ABWEICHUNGEN: usize = 5;
/// So viele zurückliegende Monate stehen zur Auswahl.
pub const AUSWAHL_MONATE: i32 = 12;

/// Eine Gruppe des Monatsblatts: Plan und Ist nebeneinander.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PlanIst {
    pub titel: String,
    pub plan: BetragAnzeige,
    pub ist: BetragAnzeige,
    /// Anfang der Kennzahl-Namen (dahinter „:plan“ und „:ist“), wie im Monatsblatt.
    pub schluessel: String,
}

/// Ein Planposten, der anders lief als geplant.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Abweichung {
    pub posten_id: i64,
    pub name: String,
    /// Kurztext des Monatsblatts, z. B. „40,00 € über dem Budget“.
    pub stand: String,
    pub plan: BetragAnzeige,
    pub ist: Option<BetragAnzeige>,
    pub abweichung: BetragAnzeige,
    /// Anfang der Kennzahl-Namen der Zeile, wie im Monatsblatt.
    pub schluessel: String,
    /// „achtung“, „gut“ oder „neutral“.
    pub ton: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Monatsbericht {
    /// „2026-11“
    pub monat: String,
    /// „Monatsbericht November 2026“
    pub titel: String,
    pub untertitel: String,
    /// Monate zur Auswahl (Kopfleiste), neuester zuerst.
    pub monate: Vec<Auswahlpunkt>,
    /// Satz, wenn Kontoauszüge fehlen – steht sichtbar über den Zahlen.
    pub vorlaeufig: Option<String>,
    /// Satz, wenn es im Monat keine Buchungen gibt.
    pub leer: Option<String>,
    /// Überschuss, Übrig laut Plan, Nicht im Plan – Namen wie im Monatsblatt.
    pub kennzahlen: Vec<Kennzahl>,
    /// Satz, wenn es keinen Plan gibt (dann fehlen Plan und Abweichungen).
    pub ohne_plan: Option<String>,
    pub plan_ist: Vec<PlanIst>,
    pub abweichungen: Vec<Abweichung>,
    pub neue_zahlungen: Vec<Zeile>,
    pub teurer: Vec<Zeile>,
    pub text: Begleittext,
    /// Noch nicht gelesen: Der Punkt steht noch in „Zu erledigen“.
    pub ungelesen: bool,
}

/// Monat als Zahl für den Bezug der Aufgabe (November 2026 → 202611) und zurück.
pub fn als_zahl(m: Monat) -> i64 {
    m.jahr as i64 * 100 + m.monat as i64
}

pub fn aus_zahl(zahl: i64) -> Option<Monat> {
    Monat::lesen(&format!("{:04}-{:02}", zahl / 100, zahl % 100))
}

fn schluessel_aufgabe(m: Monat) -> String {
    format!("{ART_AUFGABE}:{}", m.text())
}

fn hat_buchungen(h: &Haushalt, m: Monat) -> Ergebnis<bool> {
    Ok(h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM umsatz WHERE datum BETWEEN ?1 AND ?2)",
        params![datum::iso(m.erster()), datum::iso(m.letzter())],
        |r| r.get(0),
    )?)
}

/// Der Monat, über den heute berichtet wird: der Vormonat, wenn er Buchungen hat.
pub fn faelliger_monat(h: &Haushalt, heute: Tag) -> Ergebnis<Option<Monat>> {
    let m = Monat::von(heute).plus(-1);
    Ok(hat_buchungen(h, m)?.then_some(m))
}

fn gelesen_am(h: &Haushalt, m: Monat) -> Ergebnis<Option<Option<String>>> {
    Ok(h.conn
        .query_row(
            "SELECT geoeffnet FROM bericht WHERE art = 'monat' AND zeitraum = ?1",
            params![m.text()],
            |r| r.get(0),
        )
        .optional()?)
}

/// Legt den Bericht über den Vormonat an, sobald der neue Monat begonnen hat, und meldet den
/// Punkt „Monatsbericht … lesen“. Ältere ungelesene Berichte verlieren ihren Punkt (es gibt immer
/// nur einen). Mehrfach aufrufbar; ein gelesener Bericht kommt nicht wieder.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let Some(m) = faelliger_monat(h, heute)? else {
        return Ok(());
    };
    if gelesen_am(h, m)?.is_none() {
        // Der Jahresrückblick kann die Zeile schon angelegt haben – hier nur der Monat.
        h.conn.execute(
            "INSERT INTO bericht(art, zeitraum, erstellt) VALUES ('monat', ?1, ?2)",
            params![m.text(), datum::iso(heute)],
        )?;
    }
    if gelesen_am(h, m)? == Some(None) {
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &schluessel_aufgabe(m),
                art: ART_AUFGABE,
                titel: &format!("Monatsbericht {} lesen", m.name()),
                text: &format!(
                    "Plan und Ist, Überschuss und Auffälliges im {} – verschwindet nach dem Öffnen.",
                    m.titel()
                ),
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: BEZUG.into(),
                    id: als_zahl(m),
                }),
                antworten: Vec::new(),
            },
            false,
        )?;
    }
    for a in aufgaben::offene(h)? {
        if a.art == ART_AUFGABE && a.schluessel != schluessel_aufgabe(m) {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    Ok(())
}

/// Der Bericht wurde geöffnet: Der Punkt in „Zu erledigen“ verschwindet. Auch ein Bericht ohne
/// Zeile (älterer Monat) gilt danach als gelesen.
pub fn gelesen(h: &Haushalt, heute: Tag, m: Monat) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT INTO bericht(art, zeitraum, erstellt, geoeffnet) VALUES ('monat', ?1, ?2, ?2)
         ON CONFLICT(art, zeitraum) DO UPDATE SET geoeffnet = COALESCE(geoeffnet, excluded.geoeffnet)",
        params![m.text(), datum::iso(heute)],
    )?;
    aufgaben::erledigen_per_schluessel(h, &schluessel_aufgabe(m), Quelle::Hand)?;
    Ok(())
}

fn betrag_text(cent: i64) -> String {
    Cent::new(cent.abs()).anzeigen()
}

fn abweichungen(b: &Monatsblatt) -> Vec<Abweichung> {
    let mut alle: Vec<Abweichung> = b
        .gruppen
        .iter()
        .filter(|g| g.kennung != "umbuchung")
        .flat_map(|g| &g.zeilen)
        .filter_map(|z| {
            let abweichung = z.abweichung.clone()?;
            Some(Abweichung {
                posten_id: z.posten_id,
                name: z.name.clone(),
                stand: z.stand.clone(),
                plan: z.plan.clone(),
                ist: z.ist.clone(),
                abweichung,
                schluessel: z.schluessel.clone(),
                ton: z.zustand.clone(),
            })
        })
        .collect();
    // Überfälliges ohne Buchung ist auch eine Abweichung: geplant, aber nicht gekommen.
    for z in b
        .gruppen
        .iter()
        .filter(|g| g.kennung != "umbuchung")
        .flat_map(|g| &g.zeilen)
        .filter(|z| z.abweichung.is_none() && z.stand.starts_with("überfällig"))
    {
        let Some(offen) = z.offen.clone() else {
            continue;
        };
        alle.push(Abweichung {
            posten_id: z.posten_id,
            name: z.name.clone(),
            stand: "geplant, aber nicht gebucht".into(),
            plan: z.plan.clone(),
            ist: z.ist.clone(),
            abweichung: offen,
            schluessel: z.schluessel.clone(),
            ton: "achtung".into(),
        });
    }
    alle.sort_by_key(|a| (std::cmp::Reverse(a.abweichung.cent.abs()), a.posten_id));
    alle.truncate(ABWEICHUNGEN);
    alle
}

/// Neue wiederkehrende Zahlungen des Monats: neue Lastschriften laut Wächter und Zahlungsreihen,
/// die in diesem Monat begonnen haben (`vorschlaege::funde`).
fn neue_zahlungen(h: &Haushalt, m: Monat) -> Ergebnis<Vec<Zeile>> {
    let im_monat = |t: Tag| Monat::von(t) == m;
    let mut zeilen: Vec<Zeile> = Vec::new();
    let mut hinweise = waechter::alle_hinweise(h)?;
    hinweise.sort_by_key(|w| (w.datum, w.id));
    for w in hinweise {
        if w.art == waechter::HinweisArt::NeueLastschrift && im_monat(w.datum) {
            zeilen.push(Zeile {
                titel: w.gegenpartei.clone(),
                text: format!("neue Lastschrift am {}", datum::anzeigen(w.datum)),
                betrag: Some(w.betrag.anzeigen()),
            });
        }
    }
    // Im ersten und zweiten Monat nach dem Beginn der Daten wäre jede Zahlungsreihe „neu“.
    let eingeschwungen = super::jahr::daten_ab(h)?.is_some_and(|b| Monat::von(b) < m.plus(-1));
    for f in vorschlaege::funde(h)?
        .into_iter()
        .filter(|_| eingeschwungen)
    {
        let wiederkehrend =
            matches!(f.art, FundArt::Vertrag | FundArt::Planposten) && f.rhythmus.is_some();
        if wiederkehrend
            && !f.einnahme
            && im_monat(f.erste)
            && !zeilen.iter().any(|z| z.titel == f.gegenpartei)
        {
            zeilen.push(Zeile {
                titel: f.gegenpartei.clone(),
                text: format!(
                    "wiederkehrende Zahlung, zum ersten Mal am {}",
                    datum::anzeigen(f.erste)
                ),
                betrag: Some(f.betrag.anzeigen()),
            });
        }
    }
    Ok(zeilen)
}

fn zahlenliste(b: &Monatsbericht) -> Vec<String> {
    let mut z = vec![format!("Bericht: {}", b.titel)];
    for k in &b.kennzahlen {
        let name = k
            .titel
            .split(" vom ")
            .next()
            .unwrap_or(&k.titel)
            .split(" · ")
            .next()
            .unwrap_or(&k.titel);
        z.push(format!("{name}: {}", k.betrag.text));
    }
    for g in &b.plan_ist {
        z.push(format!(
            "{}: geplant {}, tatsächlich {}",
            g.titel, g.plan.text, g.ist.text
        ));
    }
    for a in b.abweichungen.iter().take(3) {
        z.push(format!("Abweichung vom Plan: {} – {}", a.name, a.stand));
    }
    for n in &b.neue_zahlungen {
        z.push(format!(
            "Neue wiederkehrende Zahlung: {} mit {}",
            n.titel,
            n.betrag.as_deref().unwrap_or_default()
        ));
    }
    for t in &b.teurer {
        z.push(format!("Teurer geworden: {} ({})", t.titel, t.text));
    }
    if b.vorlaeufig.is_some() {
        z.push("Stand: vorläufig, es fehlen Kontoauszüge.".into());
    }
    z
}

fn baustein(b: &Monatsbericht, m: Monat) -> String {
    let Some(u) = b.kennzahlen.first() else {
        return b.leer.clone().unwrap_or_default();
    };
    let mut saetze = vec![if u.betrag.cent >= 0 {
        format!("Im {} blieben {} übrig.", m.name(), u.betrag.text)
    } else {
        format!(
            "Im {} wurden {} mehr ausgegeben als eingenommen.",
            m.name(),
            betrag_text(u.betrag.cent)
        )
    }];
    if let Some(plan) = b.kennzahlen.get(1).filter(|_| b.ohne_plan.is_none()) {
        saetze.push(format!("Geplant waren {}.", plan.betrag.text));
    }
    match b.abweichungen.first() {
        Some(a) => saetze.push(format!(
            "Die größte Abweichung vom Plan: {} – {}.",
            a.name, a.stand
        )),
        None if b.ohne_plan.is_none() => {
            saetze.push("Die Planposten liefen wie geplant.".into());
        }
        None => {}
    }
    if !b.neue_zahlungen.is_empty() {
        let namen: Vec<&str> = b.neue_zahlungen.iter().map(|n| n.titel.as_str()).collect();
        saetze.push(format!("Neu und wiederkehrend: {}.", namen.join(", ")));
    }
    if !b.teurer.is_empty() {
        let namen: Vec<&str> = b.teurer.iter().map(|n| n.titel.as_str()).collect();
        saetze.push(format!("Teurer geworden: {}.", namen.join(", ")));
    }
    if b.vorlaeufig.is_some() {
        saetze.push("Die Zahlen sind vorläufig, weil Kontoauszüge fehlen.".into());
    }
    saetze.join(" ")
}

/// Monate zur Auswahl: die letzten abgeschlossenen Monate mit Buchungen, neuester zuerst.
fn auswahl(h: &Haushalt, heute: Tag, gewaehlt: Monat) -> Ergebnis<Vec<Auswahlpunkt>> {
    let jetzt = Monat::von(heute);
    let mut monate = Vec::new();
    for n in 1..=AUSWAHL_MONATE {
        let m = jetzt.plus(-n);
        if m == gewaehlt || hat_buchungen(h, m)? {
            monate.push(m);
        }
    }
    if !monate.contains(&gewaehlt) {
        monate.push(gewaehlt);
    }
    monate.sort_unstable_by(|a, b| b.cmp(a));
    Ok(monate.iter().map(|m| punkt(m.text(), m.titel())).collect())
}

/// Der Monatsbericht samt Vorlage für den Begleittext. `monat` leer = der Vormonat.
pub(crate) fn rechnen(
    h: &Haushalt,
    heute: Tag,
    monat: Option<Monat>,
) -> Ergebnis<(Monatsbericht, Vorlage)> {
    let jetzt = Monat::von(heute);
    let m = monat.unwrap_or_else(|| jetzt.plus(-1));
    if m >= jetzt {
        return Err(Fehler::Ungueltig(
            "Einen Monatsbericht gibt es erst, wenn der Monat vorbei ist.".into(),
        ));
    }
    let mut b = Monatsbericht {
        monat: m.text(),
        titel: format!("Monatsbericht {}", m.titel()),
        untertitel: format!(
            "{} – {} · Stand {}",
            datum::anzeigen(m.erster()),
            datum::anzeigen(m.letzter()),
            datum::anzeigen(heute)
        ),
        monate: auswahl(h, heute, m)?,
        vorlaeufig: None,
        leer: None,
        kennzahlen: Vec::new(),
        ohne_plan: None,
        plan_ist: Vec::new(),
        abweichungen: Vec::new(),
        neue_zahlungen: Vec::new(),
        teurer: Vec::new(),
        text: Begleittext {
            text: String::new(),
            quelle: "baustein".into(),
            hinweis: String::new(),
            ki_bereit: false,
            schreiben_faellig: false,
        },
        ungelesen: aufgaben::offene(h)?
            .iter()
            .any(|a| a.schluessel == schluessel_aufgabe(m)),
    };
    let vorlage = |b: &Monatsbericht| Vorlage {
        art: TextArt::Monat,
        zeitraum: m.text(),
        zahlen: zahlenliste(b),
        baustein: baustein(b, m),
    };
    if !hat_buchungen(h, m)? {
        b.leer = Some(format!("Im {} gibt es keine Buchungen.", m.titel()));
        let v = vorlage(&b);
        b.text = text::anzeigen(h, &v)?;
        b.text.schreiben_faellig = false;
        return Ok((b, v));
    }
    let blatt = blatt::monatsblatt(h, m, heute)?;
    // Vorläufig nach derselben Regel wie Überblick › Auswertungen.
    let mut a = Abfrage::neu(Was::Ueberschuss, Gruppe::Monat);
    a.zeitraum = m.text();
    let stand = auswertung::rechnen(h, heute, &a)?;
    b.vorlaeufig = stand
        .hinweise
        .iter()
        .find(|x| x.ton == "achtung")
        .map(|x| x.text.clone());
    b.kennzahlen.push(blatt.ueberschuss.clone());
    if blatt.leer {
        b.ohne_plan = Some(format!(
            "Für {} gibt es keinen Plan – darum fehlen Plan und Abweichungen.",
            m.titel()
        ));
    } else {
        b.kennzahlen.push(blatt.plan_kennzahl.clone());
        b.kennzahlen.push(blatt.ungeplant.clone());
        b.plan_ist = blatt
            .gruppen
            .iter()
            .filter(|g| g.kennung != "umbuchung")
            .map(|g| PlanIst {
                titel: g.titel.clone(),
                plan: g.plan.clone(),
                ist: g.ist.clone(),
                schluessel: g.schluessel.clone(),
            })
            .collect();
        b.abweichungen = abweichungen(&blatt);
    }
    b.neue_zahlungen = neue_zahlungen(h, m)?;
    b.teurer = super::jahr::teurer(h, m.erster(), m.letzter())?;
    let v = vorlage(&b);
    b.text = text::anzeigen(h, &v)?;
    Ok((b, v))
}

/// Der Monatsbericht. `monat` leer = der Vormonat. Schreibt nichts.
pub fn bericht(h: &Haushalt, heute: Tag, monat: Option<Monat>) -> Ergebnis<Monatsbericht> {
    Ok(rechnen(h, heute, monat)?.0)
}

/// Die Zeilen der CSV-Datei.
pub fn csv_zeilen(b: &Monatsbericht) -> Vec<Vec<String>> {
    let z = |teile: &[&str]| teile.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    let mut zeilen = vec![z(&[&b.titel]), z(&[&b.untertitel])];
    for satz in b.vorlaeufig.iter().chain(&b.leer).chain(&b.ohne_plan) {
        zeilen.push(z(&[satz]));
    }
    if b.leer.is_some() {
        return zeilen;
    }
    zeilen.push(Vec::new());
    zeilen.push(z(&["Kennzahl", "Wert"]));
    for k in &b.kennzahlen {
        zeilen.push(z(&[&k.titel, &k.betrag.text]));
    }
    if !b.plan_ist.is_empty() {
        zeilen.push(Vec::new());
        zeilen.push(z(&["Gruppe", "Plan", "Ist"]));
        for g in &b.plan_ist {
            zeilen.push(z(&[&g.titel, &g.plan.text, &g.ist.text]));
        }
    }
    if !b.abweichungen.is_empty() {
        zeilen.push(Vec::new());
        zeilen.push(z(&["Abweichung vom Plan", "Stand", "Plan", "Ist"]));
        for a in &b.abweichungen {
            zeilen.push(z(&[
                &a.name,
                &a.stand,
                &a.plan.text,
                a.ist.as_ref().map_or("", |i| &i.text),
            ]));
        }
    }
    for (titel, liste) in [
        ("Neue wiederkehrende Zahlungen", &b.neue_zahlungen),
        ("Verträge, die teurer geworden sind", &b.teurer),
    ] {
        if liste.is_empty() {
            continue;
        }
        zeilen.push(Vec::new());
        zeilen.push(z(&[titel, "Einzelheiten", "Betrag"]));
        for e in liste {
            zeilen.push(z(&[
                &e.titel,
                &e.text,
                e.betrag.as_deref().unwrap_or_default(),
            ]));
        }
    }
    zeilen.push(Vec::new());
    zeilen.push(z(&["Begleittext", &b.text.text]));
    zeilen
}
