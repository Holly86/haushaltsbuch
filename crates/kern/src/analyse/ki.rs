//! Die KI ordnet und formuliert die Funde – sie rechnet nichts.
//!
//! Sie bekommt je Fund eine Zeile „Kennung | Art | Worum es geht | Zahlen“ (geschwärzt wie jeder
//! Auftrag, im Protokoll als „Aufgefallenes ordnen und formulieren“) und den Vorrat der
//! Auswertungen. Ihre Antwort (Prompt `analyse`) wird Stück für Stück geprüft ([`pruefen`]):
//!
//! - **Reihenfolge:** nur bekannte Kennungen; fehlende Funde folgen in der bisherigen Reihenfolge.
//! - **Texte:** Titel und ein bis zwei Sätze je Fund. Jede Zahl darin muss in der Zeile dieses
//!   Fundes stehen ([`crate::ki::erklaeren::fremde_zahl`], wie bei „Erklären“ und den Berichten) –
//!   sonst bleibt für diesen Fund der feste Text.
//! - **Zusammenfassungen:** mindestens zwei bekannte Funde, jeder höchstens einmal; die Zahlen des
//!   Textes müssen in den Zeilen der Gruppe stehen.
//! - **Themen:** zwei bis vier Folgefragen, jede als Abfrage der Auswertungen – geprüft mit
//!   derselben Stelle wie die Frage-Zeile der Auswertungen ([`crate::ki::auswerten`]). Was nicht
//!   passt, fällt weg; fehlen dann welche, füllen die festen Folgefragen der Funde auf.
//!
//! Ohne KI, bei Ausfall, Abbruch oder `"unsicher": true` stehen die festen Texte da, mit dem Grund.

use super::{Fund, Gespeichert, HOECHSTENS_AN_KI, KI_AKTION, Thema, ki_erlaubt, sichtbare};
use crate::auswertung::abfrage::{self, Abfrage, Darstellung, Gruppe, Kennzahl};
use crate::datum::{self, Tag};
use crate::ki::protokoll::{self, Auftrag};
use crate::ki::schwaerzen::{self, Fallback};
use crate::ki::{als_dokument, antwort, auswerten, erklaeren, prompts};
use crate::{Ergebnis, Haushalt, kategorien};
use rusqlite::params;
use serde_json::Value;

/// So lang dürfen Titel und Text der KI höchstens sein (Zeichen).
pub const TITEL_HOECHSTENS: usize = 80;
pub const TEXT_HOECHSTENS: usize = 320;
pub const FRAGE_HOECHSTENS: usize = 120;
/// So viele Themen höchstens und (wenn möglich) mindestens.
pub const THEMEN_HOECHSTENS: usize = 4;
pub const THEMEN_MINDESTENS: usize = 2;

pub const HINWEIS_KI: &str = "Von der KI geordnet und formuliert; jede Zahl gegengeprüft.";
pub const HINWEIS_UNSICHER: &str = "Feste Texte – die KI war sich bei diesen Funden nicht sicher.";
pub const HINWEIS_UNBRAUCHBAR: &str = "Feste Texte – die Antwort der KI war nicht verwertbar.";

/// Feste Folgefragen ohne KI: die der Funde (wichtigster zuerst), aufgefüllt mit zwei allgemeinen.
pub fn feste_themen(funde: &[Fund]) -> Vec<Thema> {
    let mut themen: Vec<Thema> = Vec::new();
    let dazu = |t: Thema, themen: &mut Vec<Thema>| {
        if themen.len() < 3
            && !themen
                .iter()
                .any(|x| x.frage == t.frage || x.abfrage.schluessel() == t.abfrage.schluessel())
        {
            themen.push(t);
        }
    };
    for f in funde {
        if let Some(t) = &f.thema {
            dazu(t.clone(), &mut themen);
        }
    }
    let mut meiste = Abfrage::neu(Kennzahl::Ausgaben, Gruppe::Kategorie);
    meiste.darstellung = Some(Darstellung::Ring);
    dazu(
        Thema {
            frage: "Wofür geben wir am meisten aus?".into(),
            abfrage: meiste,
        },
        &mut themen,
    );
    let mut verlauf = Abfrage::neu(Kennzahl::EinnahmenAusgaben, Gruppe::Monat);
    verlauf.zeitraum = "letzte_12_monate".into();
    dazu(
        Thema {
            frage: "Wie haben sich Einnahmen und Ausgaben entwickelt?".into(),
            abfrage: verlauf,
        },
        &mut themen,
    );
    themen
}

/// Die Zeile eines Fundes für die KI, ohne die Kennung davor.
pub fn fund_zeile(f: &Fund) -> String {
    let einzeilig = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace('|', "/")
    };
    format!(
        "{} | {} | {}",
        super::Art::lesen(&f.art)
            .map(super::Art::titel)
            .unwrap_or("Fund"),
        einzeilig(&f.worum),
        einzeilig(&f.zahlenzeile())
    )
}

/// Der Vorrat für die Folgefragen (ohne Konten und Personen – die Themen bleiben allgemein).
pub fn vorrat(h: &Haushalt) -> Ergebnis<String> {
    let kategorien = kategorien::alle(h)?
        .into_iter()
        .filter(|k| {
            k.aktiv && k.eltern_id.is_none() && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG)
        })
        .map(|k| format!("{} = {}", abfrage::kategorie_wert(&k), k.name))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(format!(
        "KENNZAHLEN: {}\nGRUPPEN: {}\nZEITRAEUME: {}\nKATEGORIEN:\n{kategorien}",
        Kennzahl::ALLE
            .iter()
            .map(|k| format!("{} ({})", k.kennung(), k.text()))
            .collect::<Vec<_>>()
            .join(", "),
        [
            Gruppe::Monat,
            Gruppe::Kategorie,
            Gruppe::Unterkategorie,
            Gruppe::Gegenpartei,
            Gruppe::Woche
        ]
        .iter()
        .map(|g| format!("{} ({})", g.kennung(), g.text()))
        .collect::<Vec<_>>()
        .join(", "),
        abfrage::ZEITRAEUME
            .iter()
            .map(|(k, _)| *k)
            .collect::<Vec<_>>()
            .join(", "),
    ))
}

/// Der ganze Inhalt für die KI (noch nicht geschwärzt).
pub fn eingabe(heute: Tag, funde: &[Fund], vorrat: &str) -> String {
    let zeilen: Vec<String> = funde
        .iter()
        .enumerate()
        .map(|(i, f)| format!("f{} | {}", i + 1, fund_zeile(f)))
        .collect();
    format!(
        "HEUTE: {}\nFUNDE:\n{}\n\nVORRAT:\n{vorrat}",
        datum::anzeigen(heute),
        zeilen.join("\n")
    )
}

/// Die Zeilen der Funde, wie sie gesendet wurden (nach dem Schwärzen), je Kennung ohne „fN | “.
pub fn gesendete_zeilen(gesendet: &str, anzahl: usize) -> Vec<String> {
    (1..=anzahl)
        .map(|n| {
            let anfang = format!("f{n} | ");
            gesendet
                .lines()
                .find_map(|z| z.strip_prefix(&anfang))
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

fn sauber(wert: Option<&Value>) -> String {
    wert.and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// „f3“ → 2 (Stelle in der Liste); auch „3“ oder „F3“.
fn stelle(wert: &Value, anzahl: usize) -> Option<usize> {
    let text = match wert {
        Value::String(s) => s.trim().to_lowercase(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let n: usize = text.trim_start_matches('f').parse().ok()?;
    (1..=anzahl).contains(&n).then(|| n - 1)
}

/// Ein geprüfter Text der KI zu einem Fund (Stelle in der gesendeten Liste).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub fund: usize,
    pub titel: String,
    pub text: String,
}

/// Eine geprüfte Zusammenfassung: der Hauptfund (zuerst in der Reihenfolge) und die übrigen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gruppe2 {
    pub haupt: usize,
    pub weitere: Vec<usize>,
    pub titel: String,
    pub text: String,
}

/// Was von einer Antwort nach der Prüfung bleibt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Geprueft {
    /// Die KI hat ausdrücklich „unsicher“ gesagt.
    pub unsicher: bool,
    /// Alle Stellen, die wichtigste zuerst (immer vollständig).
    pub reihenfolge: Vec<usize>,
    /// Hat die KI selbst eine brauchbare Reihenfolge genannt?
    pub geordnet: bool,
    pub texte: Vec<Text>,
    pub gruppen: Vec<Gruppe2>,
    /// Je verworfenem Stück ein Satz (für Protokoll und Prüfstand).
    pub verworfen: Vec<String>,
    /// Die Einträge von `themen`, noch ungeprüft.
    pub themen_roh: Vec<Value>,
}

impl Geprueft {
    /// Ist irgendetwas von der Antwort verwertbar?
    pub fn brauchbar(&self) -> bool {
        !self.unsicher && (self.geordnet || !self.texte.is_empty() || !self.gruppen.is_empty())
    }
}

fn text_pruefen(titel: &str, text: &str, zeilen: &[&str]) -> Result<(), String> {
    if titel.is_empty() || text.is_empty() {
        return Err("Titel oder Text fehlt".into());
    }
    if titel.chars().count() > TITEL_HOECHSTENS || text.chars().count() > TEXT_HOECHSTENS {
        return Err("Titel oder Text ist zu lang".into());
    }
    let bekannt = zeilen.join(" ; ");
    match erklaeren::fremde_zahl(&format!("{titel} {text}"), &bekannt) {
        Some(z) => Err(format!("die Zahl „{z}“ steht nicht bei diesem Fund")),
        None => Ok(()),
    }
}

/// Prüft die Antwort gegen die gesendeten Zeilen (ohne Datenbank; die Themen prüft
/// [`themen_pruefen`]). `zeilen[i]` ist die gesendete Zeile des Fundes „f{i+1}“.
pub fn pruefen(json: &Value, zeilen: &[String]) -> Geprueft {
    let n = zeilen.len();
    let mut g = Geprueft {
        unsicher: antwort::unsicher(json),
        ..Default::default()
    };
    // Reihenfolge: bekannte Kennungen, jede einmal; der Rest folgt wie bisher.
    for w in json
        .get("reihenfolge")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(s) = stelle(w, n)
            && !g.reihenfolge.contains(&s)
        {
            g.reihenfolge.push(s);
        }
    }
    g.geordnet = !g.reihenfolge.is_empty();
    for s in 0..n {
        if !g.reihenfolge.contains(&s) {
            g.reihenfolge.push(s);
        }
    }
    if g.unsicher {
        g.reihenfolge = (0..n).collect();
        g.geordnet = false;
        return g;
    }
    for e in json
        .get("texte")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(s) = e.get("fund").and_then(|w| stelle(w, n)) else {
            g.verworfen
                .push("Ein Text nannte keinen bekannten Fund.".into());
            continue;
        };
        if g.texte.iter().any(|t| t.fund == s) {
            continue;
        }
        let (titel, text) = (sauber(e.get("titel")), sauber(e.get("text")));
        match text_pruefen(&titel, &text, &[zeilen[s].as_str()]) {
            Ok(()) => g.texte.push(Text {
                fund: s,
                titel,
                text,
            }),
            Err(grund) => g
                .verworfen
                .push(format!("Text zu f{} verworfen: {grund}.", s + 1)),
        }
    }
    let mut vergeben: Vec<usize> = Vec::new();
    for e in json
        .get("zusammen")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let mut glieder: Vec<usize> = Vec::new();
        for w in e
            .get("funde")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(s) = stelle(w, n)
                && !glieder.contains(&s)
            {
                glieder.push(s);
            }
        }
        if glieder.len() < 2 || glieder.iter().any(|s| vergeben.contains(s)) {
            g.verworfen.push(
                "Eine Zusammenfassung verworfen: weniger als zwei Funde oder ein Fund doppelt."
                    .into(),
            );
            continue;
        }
        let (titel, text) = (sauber(e.get("titel")), sauber(e.get("text")));
        let dazu: Vec<&str> = glieder.iter().map(|s| zeilen[*s].as_str()).collect();
        if let Err(grund) = text_pruefen(&titel, &text, &dazu) {
            g.verworfen
                .push(format!("Eine Zusammenfassung verworfen: {grund}."));
            continue;
        }
        // Hauptfund ist, wer in der Reihenfolge zuerst kommt.
        glieder.sort_by_key(|s| g.reihenfolge.iter().position(|x| x == s));
        vergeben.extend(&glieder);
        g.gruppen.push(Gruppe2 {
            haupt: glieder[0],
            weitere: glieder[1..].to_vec(),
            titel,
            text,
        });
    }
    g.themen_roh = json
        .get("themen")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    g
}

/// Prüft die Folgefragen: kurze Frage ohne Zahlen, Abfrage aus dem Vorrat (dieselbe Prüfung wie
/// die Frage-Zeile der Auswertungen). Gibt die gültigen Themen und je verworfenem einen Satz.
pub fn themen_pruefen(
    h: &Haushalt,
    heute: Tag,
    roh: &[Value],
    zurueck: &dyn Fn(&str) -> String,
) -> Ergebnis<(Vec<Thema>, Vec<String>)> {
    let mut themen: Vec<Thema> = Vec::new();
    let mut verworfen = Vec::new();
    for e in roh.iter().take(8) {
        if themen.len() >= THEMEN_HOECHSTENS {
            break;
        }
        let frage = zurueck(&sauber(e.get("frage")));
        if frage.is_empty()
            || frage.chars().count() > FRAGE_HOECHSTENS
            || !erklaeren::zahlen(&frage).is_empty()
        {
            verworfen.push(
                "Ein Thema verworfen: Die Frage fehlt, ist zu lang oder nennt Zahlen.".into(),
            );
            continue;
        }
        match auswerten::abfrage_aus_json(h, heute, e, zurueck)? {
            Some((a, v, _)) if v.is_empty() => {
                if !themen
                    .iter()
                    .any(|t| t.abfrage.schluessel() == a.schluessel() || t.frage == frage)
                {
                    themen.push(Thema { frage, abfrage: a });
                }
            }
            Some((_, v, _)) => verworfen.push(format!("Ein Thema verworfen: {}", v.join(" "))),
            None => verworfen.push("Ein Thema verworfen: keine Abfrage aus dem Vorrat.".into()),
        }
    }
    Ok((themen, verworfen))
}

fn lauf_setzen(
    h: &Haushalt,
    quelle: &str,
    hinweis: &str,
    themen: Option<&[Thema]>,
) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE analyse_lauf SET quelle = ?1, hinweis = ?2 WHERE id = 1",
        params![quelle, hinweis],
    )?;
    if let Some(t) = themen {
        h.conn.execute(
            "UPDATE analyse_lauf SET themen = ?1 WHERE id = 1",
            params![serde_json::to_string(t)?],
        )?;
    }
    Ok(())
}

/// Trägt eine geprüfte Antwort ein. Gibt den Satz für das Protokoll zurück.
pub(crate) fn uebernehmen(
    h: &Haushalt,
    funde: &[Gespeichert],
    g: &Geprueft,
    themen: &[Thema],
    zurueck: &dyn Fn(&str) -> String,
) -> Ergebnis<String> {
    for (platz, s) in g.reihenfolge.iter().enumerate() {
        h.conn.execute(
            "UPDATE analyse_fund SET ki_platz = ?2, ki_gruppe = NULL WHERE schluessel = ?1",
            params![funde[*s].fund.schluessel, platz as i64 + 1],
        )?;
    }
    let text_setzen = |s: usize, titel: &str, text: &str| -> Ergebnis<()> {
        h.conn.execute(
            "UPDATE analyse_fund SET ki_titel = ?2, ki_text = ?3, ki_zahlen = ?4 WHERE schluessel = ?1",
            params![
                funde[s].fund.schluessel,
                zurueck(titel),
                zurueck(text),
                funde[s].fund.zahlenzeile()
            ],
        )?;
        Ok(())
    };
    for t in &g.texte {
        text_setzen(t.fund, &t.titel, &t.text)?;
    }
    for gr in &g.gruppen {
        // Die Zusammenfassung steht am Hauptfund; die übrigen hängen darunter.
        text_setzen(gr.haupt, &gr.titel, &gr.text)?;
        for s in &gr.weitere {
            h.conn.execute(
                "UPDATE analyse_fund SET ki_gruppe = ?2 WHERE schluessel = ?1",
                params![funde[*s].fund.schluessel, funde[gr.haupt].fund.schluessel],
            )?;
        }
    }
    // Zu wenige gültige Themen: mit den festen Folgefragen auffüllen.
    let mut alle: Vec<Thema> = themen.to_vec();
    if alle.len() < THEMEN_MINDESTENS {
        let fest: Vec<Fund> = funde.iter().map(|x| x.fund.clone()).collect();
        for t in feste_themen(&fest) {
            if alle.len() < THEMEN_MINDESTENS
                && !alle
                    .iter()
                    .any(|x| x.abfrage.schluessel() == t.abfrage.schluessel())
            {
                alle.push(t);
            }
        }
    }
    let hinweis = if g.verworfen.is_empty() {
        HINWEIS_KI.to_string()
    } else {
        format!(
            "{HINWEIS_KI} {} verworfen – dort steht der feste Text.",
            match g.verworfen.len() {
                1 => "Ein Stück der Antwort wurde".to_string(),
                n => format!("{n} Stücke der Antwort wurden"),
            }
        )
    };
    lauf_setzen(h, "ki", &hinweis, Some(&alle))?;
    Ok(format!(
        "Funde geordnet: {} formuliert, {} zusammengefasst, {} Themen, {} verworfen.",
        g.texte.len(),
        g.gruppen.len(),
        themen.len(),
        g.verworfen.len()
    ))
}

/// Lässt die KI die sichtbaren Funde ordnen und formulieren. Ohne (erlaubte) KI ändert sich
/// nichts. Darf mehrmals laufen ([`crate::ki::vorabruf`]) und hinterlässt nur das letzte Ergebnis.
pub fn ordnen(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if !ki_erlaubt(h)? {
        return Ok(());
    }
    let mut funde = sichtbare(h, heute)?;
    funde.truncate(HOECHSTENS_AN_KI);
    if funde.is_empty() {
        return Ok(());
    }
    let nur_funde: Vec<Fund> = funde.iter().map(|g| g.fund.clone()).collect();
    let liste = schwaerzen::liste(h)?;
    let gs = schwaerzen::schwaerzen(&liste, &eingabe(heute, &nur_funde, &vorrat(h)?));
    if !gs.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            KI_AKTION,
            &gs.text,
            None,
            "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        return lauf_setzen(
            h,
            "baustein",
            "Feste Texte – nicht an die KI gesendet, weil das Schwärzen nicht sicher gelungen ist.",
            None,
        );
    }
    let e = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            prompt: &prompts::fertig("analyse", &[]),
            text: &als_dokument(&gs.text),
            ungeschwaerzt: !gs.sicher,
            bezug: None,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(grund) => {
            return lauf_setzen(
                h,
                "baustein",
                &format!("Feste Texte – {}", grund.text()),
                None,
            );
        }
    };
    let zeilen = gesendete_zeilen(&gs.text, funde.len());
    let g = pruefen(&e.json, &zeilen);
    if !g.brauchbar() {
        if !e.wiederverwendet {
            protokoll::unbrauchbar(
                h,
                e.auftrag_id,
                if g.unsicher {
                    "Die KI war sich nicht sicher – feste Texte genommen."
                } else {
                    "Keine verwertbare Reihenfolge und kein gültiger Text – feste Texte genommen."
                },
            )?;
        }
        return lauf_setzen(
            h,
            "baustein",
            if g.unsicher {
                HINWEIS_UNSICHER
            } else {
                HINWEIS_UNBRAUCHBAR
            },
            None,
        );
    }
    let zurueck = |t: &str| liste.zurueck(t);
    let (themen, themen_verworfen) = themen_pruefen(h, heute, &g.themen_roh, &zurueck)?;
    let mut g = g;
    g.verworfen.extend(themen_verworfen);
    let satz = uebernehmen(h, &funde, &g, &themen, &zurueck)?;
    if !e.wiederverwendet {
        protokoll::hinweis_setzen(h, e.auftrag_id, &satz)?;
    }
    Ok(())
}
