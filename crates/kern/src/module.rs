//! Schritt 10 · A: Module ein- und ausblenden (System › Haushalt).
//!
//! Nicht jeder Haushalt braucht alles: Wer keinen Betrieb hat, muss die Seite „Betriebe“ nicht
//! sehen. Ein ausgeblendetes Modul verschwindet aus der Seitenleiste, aus „+ Neu“ und aus
//! „Zu erledigen“ (samt Zähler und „Offene Fristen“). **Die Daten bleiben**, im Hintergrund wird
//! weiter gepflegt, was das Modul braucht – Wiedereinblenden stellt alles her, auch die Aufgaben.
//!
//! Die Liste der Module steht nur hier ([`MODULE`]); die Oberfläche liest [`stand`] und filtert
//! nichts nach eigenen Regeln. Standard: alles an (Tabelle `modul_aus` ist leer).

use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashSet;

pub struct Modul {
    pub kennung: &'static str,
    pub titel: &'static str,
    /// Ein Satz: wofür das Modul da ist.
    pub text: &'static str,
    /// Unterseiten der Seitenleiste als „seite/teil“ (Teil klein mit Bindestrichen, wie in der Adresse).
    pub unterseiten: &'static [&'static str],
    /// Arten von Aufgaben: ganzer Name oder Präfix mit Punkt am Ende.
    pub aufgaben: &'static [&'static str],
    /// Einträge im Dialog „+ Neu“.
    pub neu: &'static [&'static str],
    /// Abschnitte auf Seiten, die sonst bleiben (Kennung, die die Seite abfragt).
    pub abschnitte: &'static [&'static str],
}

pub const MODULE: &[Modul] = &[
    Modul {
        kennung: "waechter",
        titel: "Verträge-Wächter",
        text: "Meldet neue Lastschriften, doppelte Abbuchungen und Preiserhöhungen.",
        unterseiten: &["vertraege/wächter"],
        aufgaben: &["waechter."],
        neu: &[],
        abschnitte: &[],
    },
    Modul {
        kennung: "besitz",
        titel: "Gegenstände und Belege",
        text: "Käufe mit Beleg, Rückgabe- und Garantiefristen.",
        unterseiten: &["besitz/gegenstände", "besitz/belege"],
        aufgaben: &["besitz.", "vorschlaege.besitz", "ki.kauf"],
        neu: &["kauf"],
        abschnitte: &[],
    },
    Modul {
        kennung: "energie",
        titel: "Energie",
        text: "Zähler, Ablesungen und die Prognose der Jahresabrechnung.",
        unterseiten: &["besitz/energie"],
        aufgaben: &["energie."],
        neu: &["zaehlerstand"],
        abschnitte: &[],
    },
    Modul {
        kennung: "nebenkosten",
        titel: "Nebenkosten",
        text: "Nebenkostenabrechnungen prüfen und Einwände vorbereiten.",
        unterseiten: &["besitz/nebenkosten"],
        aufgaben: &["nebenkosten."],
        neu: &[],
        abschnitte: &[],
    },
    Modul {
        kennung: "steuern",
        titel: "Steuern",
        text: "Steuermappe je Person, Übergabe an WISO und Jahresabschluss.",
        unterseiten: &[
            "steuern/steuermappe",
            "steuern/übergabe-an-wiso",
            "steuern/jahresabschluss",
        ],
        aufgaben: &["steuermappe.", "uebergabe.", "jahresabschluss."],
        neu: &[],
        abschnitte: &[],
    },
    Modul {
        kennung: "betrieb",
        titel: "Betrieb und EÜR",
        text: "Einnahmen und Ausgaben eines Betriebs, Rechnungen, Anlagen, Steuer-Rücklage.",
        unterseiten: &["steuern/betriebe"],
        aufgaben: &["betrieb.", "ki.betriebsausgabe", "ki.forderung"],
        neu: &[],
        abschnitte: &[],
    },
    Modul {
        kennung: "notfall",
        titel: "Ansichtsfassung für den Notfall",
        text: "Nur lesbare Fassung des Haushalts für Angehörige (unter Daten und Sicherung).",
        unterseiten: &[],
        aufgaben: &["notfall."],
        neu: &[],
        abschnitte: &["notfall"],
    },
];

fn modul(kennung: &str) -> Ergebnis<&'static Modul> {
    MODULE
        .iter()
        .find(|m| m.kennung == kennung)
        .ok_or_else(|| Fehler::Ungueltig("Dieses Modul gibt es nicht.".into()))
}

/// Kennungen der ausgeblendeten Module.
pub fn aus(h: &Haushalt) -> Ergebnis<HashSet<&'static str>> {
    let mut stmt = h.conn.prepare("SELECT kennung FROM modul_aus")?;
    let gemerkt: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(MODULE
        .iter()
        .filter(|m| gemerkt.iter().any(|k| k == m.kennung))
        .map(|m| m.kennung)
        .collect())
}

fn passt(muster: &str, art: &str) -> bool {
    if muster.ends_with('.') {
        art.starts_with(muster)
    } else {
        art == muster
    }
}

/// Zu welchem Modul gehört eine Aufgabe dieser Art? `None`: zu keinem (immer sichtbar).
pub fn von_aufgabe(art: &str) -> Option<&'static str> {
    MODULE
        .iter()
        .find(|m| m.aufgaben.iter().any(|muster| passt(muster, art)))
        .map(|m| m.kennung)
}

/// Ist eine Aufgabe dieser Art sichtbar, wenn die Module in `aus` ausgeblendet sind?
pub fn aufgabe_sichtbar(aus: &HashSet<&'static str>, art: &str) -> bool {
    von_aufgabe(art).is_none_or(|m| !aus.contains(m))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ModulZeile {
    pub kennung: String,
    pub titel: String,
    pub text: String,
    pub an: bool,
    /// „eingeblendet“ oder „ausgeblendet seit 30.11.2026“.
    pub zustand: String,
}

/// Was die Oberfläche weglässt. Alle Listen sind leer, solange nichts ausgeblendet ist.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ModulStand {
    pub zeilen: Vec<ModulZeile>,
    /// Kennungen der ausgeblendeten Module.
    pub aus: Vec<String>,
    /// Unterseiten als „seite/teil“, die in der Seitenleiste fehlen.
    pub unterseiten_aus: Vec<String>,
    /// Einträge von „+ Neu“, die fehlen.
    pub neu_aus: Vec<String>,
    /// Abschnitte auf bleibenden Seiten, die fehlen.
    pub abschnitte_aus: Vec<String>,
    /// „Alle Module eingeblendet“ oder „2 Module ausgeblendet“.
    pub kurz: String,
}

pub fn stand(h: &Haushalt) -> Ergebnis<ModulStand> {
    let mut stmt = h.conn.prepare("SELECT kennung, am FROM modul_aus")?;
    let gemerkt: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut s = ModulStand::default();
    for m in MODULE {
        let seit = gemerkt
            .iter()
            .find(|(k, _)| k == m.kennung)
            .map(|(_, am)| am);
        s.zeilen.push(ModulZeile {
            kennung: m.kennung.into(),
            titel: m.titel.into(),
            text: m.text.into(),
            an: seit.is_none(),
            zustand: match seit {
                None => "eingeblendet".into(),
                Some(am) => match datum::lesen(am) {
                    Some(tag) => format!("ausgeblendet seit {}", datum::anzeigen(tag)),
                    None => "ausgeblendet".into(),
                },
            },
        });
        if seit.is_some() {
            s.aus.push(m.kennung.into());
            s.unterseiten_aus
                .extend(m.unterseiten.iter().map(|x| x.to_string()));
            s.neu_aus.extend(m.neu.iter().map(|x| x.to_string()));
            s.abschnitte_aus
                .extend(m.abschnitte.iter().map(|x| x.to_string()));
        }
    }
    s.kurz = match s.aus.len() {
        0 => "Alle Module eingeblendet".into(),
        1 => "1 Modul ausgeblendet".into(),
        n => format!("{n} Module ausgeblendet"),
    };
    Ok(s)
}

/// Blendet ein Modul ein oder aus. Liefert den Meldungstext. Daten werden nie gelöscht.
pub fn setzen(h: &Haushalt, kennung: &str, an: bool, heute: Tag) -> Ergebnis<String> {
    h.schreibbar()?;
    let m = modul(kennung)?;
    if an {
        let weg = h
            .conn
            .execute("DELETE FROM modul_aus WHERE kennung = ?1", params![kennung])?;
        if weg == 0 {
            return Ok(format!("„{}“ ist schon eingeblendet.", m.titel));
        }
        h.protokollieren(
            Quelle::Hand,
            "modul",
            &format!("Modul „{}“ eingeblendet", m.titel),
        )?;
        Ok(format!(
            "„{}“ ist wieder eingeblendet – mit allen Daten und offenen Punkten.",
            m.titel
        ))
    } else {
        let neu = h.conn.execute(
            "INSERT OR IGNORE INTO modul_aus(kennung, am) VALUES (?1, ?2)",
            params![kennung, datum::iso(heute)],
        )?;
        if neu == 0 {
            return Ok(format!("„{}“ ist schon ausgeblendet.", m.titel));
        }
        h.protokollieren(
            Quelle::Hand,
            "modul",
            &format!("Modul „{}“ ausgeblendet", m.titel),
        )?;
        Ok(format!(
            "„{}“ ist ausgeblendet. Die Daten bleiben erhalten.",
            m.titel
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn standard_ist_alles_an() {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let s = stand(&h).unwrap();
        assert!(s.aus.is_empty() && s.unterseiten_aus.is_empty() && s.neu_aus.is_empty());
        assert!(s.zeilen.iter().all(|z| z.an && z.zustand == "eingeblendet"));
        assert_eq!(s.kurz, "Alle Module eingeblendet");
        assert_eq!(s.zeilen.len(), MODULE.len());
    }

    #[test]
    fn ausblenden_und_wieder_einblenden() {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let heute = date!(2026 - 11 - 30);
        assert_eq!(
            setzen(&h, "energie", false, heute).unwrap(),
            "„Energie“ ist ausgeblendet. Die Daten bleiben erhalten."
        );
        setzen(&h, "steuern", false, heute).unwrap();
        // Zweimal ist dasselbe wie einmal.
        assert_eq!(
            setzen(&h, "energie", false, heute).unwrap(),
            "„Energie“ ist schon ausgeblendet."
        );
        let s = stand(&h).unwrap();
        assert_eq!(s.aus, vec!["energie".to_string(), "steuern".to_string()]);
        assert_eq!(s.kurz, "2 Module ausgeblendet");
        assert!(s.unterseiten_aus.contains(&"besitz/energie".to_string()));
        assert!(
            s.unterseiten_aus
                .contains(&"steuern/jahresabschluss".to_string())
        );
        assert!(!s.unterseiten_aus.contains(&"steuern/betriebe".to_string()));
        assert_eq!(s.neu_aus, vec!["zaehlerstand".to_string()]);
        let zeile = s.zeilen.iter().find(|z| z.kennung == "energie").unwrap();
        assert_eq!(zeile.zustand, "ausgeblendet seit 30.11.2026");

        let aus = aus(&h).unwrap();
        assert!(!aufgabe_sichtbar(&aus, "energie.abweichung"));
        assert!(!aufgabe_sichtbar(&aus, "steuermappe.jahr"));
        assert!(!aufgabe_sichtbar(&aus, "jahresabschluss.erinnerung"));
        assert!(aufgabe_sichtbar(&aus, "betrieb.steuer_faellig"));
        assert!(aufgabe_sichtbar(&aus, "erfassen.auszug_fehlt"));

        setzen(&h, "energie", true, heute).unwrap();
        setzen(&h, "steuern", true, heute).unwrap();
        assert_eq!(stand(&h).unwrap(), {
            let mut leer = stand(&h).unwrap();
            leer.aus.clear();
            leer
        });
        assert!(stand(&h).unwrap().aus.is_empty());
        assert!(matches!(
            setzen(&h, "gibt_es_nicht", false, heute),
            Err(Fehler::Ungueltig(_))
        ));
    }

    #[test]
    fn jede_aufgabenart_gehoert_zu_hoechstens_einem_modul() {
        for art in [
            "waechter.preis",
            "besitz.frist",
            "vorschlaege.besitz",
            "ki.kauf",
            "energie.foto",
            "nebenkosten.einwand",
            "steuermappe.person",
            "uebergabe.nachtrag",
            "jahresabschluss.erinnerung",
            "betrieb.jahreswechsel",
            "ki.forderung",
        ] {
            let treffer = MODULE
                .iter()
                .filter(|m| m.aufgaben.iter().any(|x| passt(x, art)))
                .count();
            assert_eq!(treffer, 1, "{art}");
        }
        // Was zu keinem Modul gehört, bleibt immer sichtbar.
        for art in [
            "erfassen.auszug_fehlt",
            "plan.engpass",
            "vorschlaege.vertrag",
            "vertraege.frist",
            "ki.rueckfragen",
            "kategorien.ohne_kategorie",
        ] {
            assert_eq!(von_aufgabe(art), None, "{art}");
        }
    }
}
