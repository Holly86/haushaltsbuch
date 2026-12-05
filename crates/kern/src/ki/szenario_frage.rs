//! Schritt 8 · P · „Was wäre wenn“ als Frage in Klartext.
//!
//! „Was, wenn die Miete ab März 80 € steigt?“ wird zu **einem Szenario aus dem festen Vorrat**
//! (Planposten verschieben, streichen, Betrag ändern, neuer regelmäßiger Posten, Sparrate,
//! Einmalbetrag). Ist die KI bereit, übersetzt sie die Frage ([`super::szenario::vorschlagen`]);
//! sonst – oder wenn ihre Antwort nichts Prüfbares ergibt – erkennt das Programm einfache
//! **Stichworte** ([`stichworte`]). In beiden Fällen prüft das Programm jede Änderung mit derselben
//! Prüfung wie das Formular und **rechnet selbst** (`plan::szenario::rechnen`): Vergleich vorher/nachher.
//! Geändert wird nichts – gespeichert oder in den Plan übernommen wird nur auf Klick.

use super::dokumentart::betraege_im_text;
use super::szenario::{self as ki_szenario, HOECHSTENS_ZEICHEN, SzenarioVorschlag};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::plan::szenario::{self, AenderungEingabe, SzenarioEingabe, SzenarioErgebnis};
use crate::plan::{Art, termine};
use crate::prognose::Grundlage;
use crate::{Ergebnis, Fehler, Haushalt};
use serde::Serialize;

/// Beispielfragen für die Oberfläche (je eine Art aus dem Vorrat).
pub const BEISPIELE: [&str; 4] = [
    "Was, wenn die Miete ab März 80 € steigt?",
    "Was, wenn das Gehalt von Lena 10 Tage später kommt?",
    "Was, wenn wir ab Januar jeden Monat 100 € sparen?",
    "Was, wenn im Juli eine Reparatur 600 € kostet?",
];

/// Antwort auf eine Frage: ein geprüftes, gerechnetes Szenario oder ein Satz, warum nicht.
#[derive(Clone, Debug, Serialize)]
pub struct SzenarioAntwort {
    pub moeglich: bool,
    pub text: String,
    /// „gut“, „info“ oder „achtung“
    pub ton: &'static str,
    /// „ki“ oder „stichworte“ – wer die Frage übersetzt hat.
    pub quelle: String,
    pub eingabe: Option<SzenarioEingabe>,
    /// Vom Programm gerechnet: Wirkung vorher/nachher.
    pub ergebnis: Option<SzenarioErgebnis>,
    pub verworfen: Vec<String>,
}

/// Was die Eingabezeile braucht.
#[derive(Clone, Debug, Serialize)]
pub struct FrageHilfe {
    pub ki_bereit: bool,
    /// Satz unter der Eingabe: wer übersetzt.
    pub hinweis: String,
    pub beispiele: Vec<String>,
}

pub fn hilfe(h: &Haushalt) -> Ergebnis<FrageHilfe> {
    let bereit = super::erklaeren::bereit(h)?;
    Ok(FrageHilfe {
        ki_bereit: bereit,
        hinweis: if bereit {
            "Die KI übersetzt die Frage in Änderungen am Plan; gerechnet wird vom Programm.".into()
        } else {
            "Ohne KI: Das Programm erkennt einfache Stichworte (Posten, Betrag, Monat, „später“, „sparen“, „einmalig“).".into()
        },
        beispiele: BEISPIELE.iter().map(|b| b.to_string()).collect(),
    })
}

fn bereinigt(frage: &str) -> Ergebnis<String> {
    let frage: String = frage
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    if frage.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte eine Frage eingeben, z. B. „Was, wenn die Miete ab März 80 € steigt?“".into(),
        ));
    }
    if frage.chars().count() > HOECHSTENS_ZEICHEN {
        return Err(Fehler::Ungueltig(format!(
            "Bitte die Frage kürzer fassen (höchstens {HOECHSTENS_ZEICHEN} Zeichen)."
        )));
    }
    Ok(frage)
}

fn aus_ki(v: SzenarioVorschlag) -> SzenarioAntwort {
    SzenarioAntwort {
        moeglich: v.moeglich,
        text: if v.moeglich {
            "Vorschlag der KI – gerechnet hat das Programm, mit derselben Vorschau wie der Plan. Gespeichert oder in den Plan übernommen wird erst auf Klick.".into()
        } else {
            v.text
        },
        ton: v.ton,
        quelle: "ki".into(),
        eingabe: v.eingabe,
        ergebnis: v.ergebnis,
        verworfen: v.verworfen,
    }
}

/// Beantwortet eine Frage „Was wäre wenn“: mit KI, sonst nach Stichworten. Geändert wird nichts.
pub fn fragen(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<SzenarioAntwort> {
    let frage = bereinigt(frage)?;
    if !crate::plan::hat_plan(h)? {
        return Ok(SzenarioAntwort {
            moeglich: false,
            text: "Es gibt noch keinen Plan – ohne Planposten gibt es nichts durchzuspielen."
                .into(),
            ton: "info",
            quelle: "stichworte".into(),
            eingabe: None,
            ergebnis: None,
            verworfen: Vec::new(),
        });
    }
    if super::erklaeren::bereit(h)? {
        let v = ki_szenario::vorschlagen(h, heute, &frage)?;
        if v.moeglich {
            return Ok(aus_ki(v));
        }
        // Die KI konnte nicht helfen (nicht erreichbar, nichts Prüfbares): Stichworte versuchen.
        let vorweg = v.text.clone();
        let s = nach_stichworten(h, heute, &frage)?;
        if s.moeglich {
            return Ok(SzenarioAntwort {
                text: format!("{vorweg} Stattdessen nach Stichworten erkannt – bitte prüfen."),
                ton: "info",
                verworfen: v.verworfen,
                ..s
            });
        }
        return Ok(aus_ki(v));
    }
    nach_stichworten(h, heute, &frage)
}

/// Ohne KI: Stichworte erkennen, prüfen, rechnen.
pub fn nach_stichworten(h: &Haushalt, heute: Tag, frage: &str) -> Ergebnis<SzenarioAntwort> {
    let frage = bereinigt(frage)?;
    let g = Grundlage::laden_bis(h, heute, crate::prognose::prognose_ende(heute))?;
    let ansicht = szenario::ansicht(h, heute)?;
    let erkannt = stichworte::erkennen(&g, &ansicht.auswahl, &frage);
    let nichts = |text: String| SzenarioAntwort {
        moeglich: false,
        text,
        ton: "info",
        quelle: "stichworte".into(),
        eingabe: None,
        ergebnis: None,
        verworfen: Vec::new(),
    };
    let aenderung = match erkannt {
        Ok(a) => a,
        Err(grund) => return Ok(nichts(grund)),
    };
    if let Err(f) = szenario::lesen(&g, &aenderung) {
        return match f {
            Fehler::Ungueltig(t) => Ok(nichts(format!("Erkannt, aber nicht prüfbar: {t}"))),
            f => Err(f),
        };
    }
    let name: String = frage
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .chars()
        .take(60)
        .collect::<String>()
        .trim_end_matches(['?', ' '])
        .to_string();
    let eingabe = SzenarioEingabe {
        id: None,
        name: if name.is_empty() {
            "Was wäre wenn".into()
        } else {
            name
        },
        aenderungen: vec![aenderung],
    };
    let ergebnis = szenario::rechnen(h, &eingabe, heute)?;
    Ok(SzenarioAntwort {
        moeglich: true,
        text: "Nach Stichworten erkannt (ohne KI) – bitte prüfen. Gerechnet hat das Programm, mit derselben Vorschau wie der Plan. Gespeichert oder in den Plan übernommen wird erst auf Klick.".into(),
        ton: "gut",
        quelle: "stichworte".into(),
        eingabe: Some(eingabe),
        ergebnis: Some(ergebnis),
        verworfen: Vec::new(),
    })
}

/// Einfache Stichworte → eine Änderung aus dem Vorrat. Bewusst schlicht: Was nicht eindeutig ist,
/// wird nicht geraten, sondern mit Beispielen beantwortet.
pub mod stichworte {
    use super::*;
    use crate::plan::szenario::SzenarioAuswahl;

    const MONATSNAMEN: [(&str, u8); 14] = [
        ("januar", 1),
        ("februar", 2),
        ("märz", 3),
        ("maerz", 3),
        ("april", 4),
        ("mai", 5),
        ("juni", 6),
        ("juli", 7),
        ("august", 8),
        ("september", 9),
        ("oktober", 10),
        ("november", 11),
        ("dezember", 12),
        ("jänner", 1),
    ];

    const ZAHLWOERTER: [(&str, i64); 14] = [
        ("einen", 1),
        ("ein", 1),
        ("zwei", 2),
        ("drei", 3),
        ("vier", 4),
        ("fünf", 5),
        ("sechs", 6),
        ("sieben", 7),
        ("acht", 8),
        ("neun", 9),
        ("zehn", 10),
        ("vierzehn", 14),
        ("zwanzig", 20),
        ("dreißig", 30),
    ];

    const KEIN_TREFFER: &str = "Dazu wurden keine passenden Stichworte erkannt. Beispiele: „Miete ab März 80 € mehr“, „Gehalt Lena 10 Tage später“, „Zeitung fällt ab Januar weg“, „ab Januar jeden Monat 100 € sparen“, „neues Abo 15 € im Monat“, „im Juli einmalig 600 €“.";

    fn woerter(text: &str) -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric() && c != 'ß')
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    }

    fn hat(w: &[String], stamm: &[&str]) -> bool {
        w.iter().any(|x| stamm.iter().any(|s| x.starts_with(s)))
    }

    /// Genau dieses Wort (für kurze Wörter wie „aus“ oder „auf“).
    fn genau(w: &[String], wort: &str) -> bool {
        w.iter().any(|x| x == wort)
    }

    /// Beträge nur mit „€“ oder „Euro“ dahinter – „10 Tage“ ist kein Betrag.
    pub fn betraege(text: &str) -> Vec<Cent> {
        let mut gefunden = Vec::new();
        let zeichen: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < zeichen.len() {
            if zeichen[i].is_ascii_digit() {
                let start = i;
                while i < zeichen.len()
                    && (zeichen[i].is_ascii_digit() || zeichen[i] == '.' || zeichen[i] == ',')
                {
                    i += 1;
                }
                let zahl: String = zeichen[start..i].iter().collect();
                let rest: String = zeichen[i..].iter().collect::<String>().to_lowercase();
                let rest = rest.trim_start();
                if rest.starts_with('€') || rest.starts_with("euro") || rest.starts_with("eur ") {
                    let zahl = zahl.trim_end_matches(['.', ',']);
                    if let Some(c) = betraege_im_text(zahl).first() {
                        gefunden.push(Cent::new(*c));
                    }
                }
            } else {
                i += 1;
            }
        }
        gefunden
    }

    /// Tage: „10 Tage“, „zwei Wochen“, „eine Woche“.
    fn tage(w: &[String]) -> Option<i64> {
        for (i, wort) in w.iter().enumerate() {
            let einheit = if wort.starts_with("tag") {
                1
            } else if wort.starts_with("woche") {
                7
            } else {
                continue;
            };
            let Some(davor) = i.checked_sub(1).map(|j| &w[j]) else {
                continue;
            };
            let zahl = davor.parse::<i64>().ok().or_else(|| {
                ZAHLWOERTER
                    .iter()
                    .find(|(z, _)| davor == z || davor.strip_suffix('e') == Some(z))
                    .map(|(_, n)| *n)
            });
            if let Some(n) = zahl {
                return Some(n * einheit);
            }
        }
        None
    }

    /// Ein genannter Monat aus der Auswahl (die nächsten 12 Monate), sonst der nächste Monat.
    fn monat(w: &[String], a: &SzenarioAuswahl) -> String {
        let naechster = a
            .monate
            .get(1)
            .or(a.monate.first())
            .map(|m| m.wert.clone())
            .unwrap_or_default();
        for wort in w {
            if let Some((_, nr)) = MONATSNAMEN.iter().find(|(n, _)| wort == n)
                && let Some(m) = a.monate.iter().find(|m| {
                    Monat::lesen(&m.wert).is_some_and(|x| x.text().ends_with(&format!("-{nr:02}")))
                })
            {
                return m.wert.clone();
            }
        }
        naechster
    }

    /// Ein Datum „15.12.“ oder „15.12.2026“ im Text (erstes ab heute).
    fn datum_im_text(text: &str, heute: Tag) -> Option<Tag> {
        for stueck in text.split_whitespace() {
            let s = stueck.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
            let teile: Vec<&str> = s.split('.').filter(|t| !t.is_empty()).collect();
            if !(2..=3).contains(&teile.len()) {
                continue;
            }
            let (Ok(t), Ok(m)) = (teile[0].parse::<u8>(), teile[1].parse::<u8>()) else {
                continue;
            };
            let jahr = match teile.get(2).and_then(|j| j.parse::<i32>().ok()) {
                Some(j) if j < 100 => 2000 + j,
                Some(j) => j,
                None => heute.year(),
            };
            let Ok(monat) = time::Month::try_from(m) else {
                continue;
            };
            let Ok(mut tag) = Tag::from_calendar_date(jahr, monat, t) else {
                continue;
            };
            if teile.len() == 2 && tag < heute {
                tag = Tag::from_calendar_date(jahr + 1, monat, t).ok()?;
            }
            return Some(tag);
        }
        None
    }

    /// Wörter eines Namens, die zum Erkennen taugen (ohne Klammerzusatz, mindestens 3 Buchstaben).
    fn namenswoerter(name: &str) -> Vec<String> {
        let ohne_klammer = name.split('(').next().unwrap_or(name);
        woerter(ohne_klammer)
            .into_iter()
            .filter(|w| w.chars().count() >= 3)
            .collect()
    }

    /// Der Planposten mit den meisten Namenswörtern in der Frage (bei Gleichstand der erste).
    fn posten(w: &[String], g: &Grundlage, a: &SzenarioAuswahl) -> Option<i64> {
        let mut beste: Option<(usize, i64)> = None;
        for wahl in &a.posten {
            let Some(p) = g.posten.iter().find(|p| p.id == wahl.id) else {
                continue;
            };
            let treffer = namenswoerter(&p.name)
                .iter()
                .filter(|n| {
                    w.iter().any(|x| {
                        x == *n
                            || (n.len() >= 5 && x.starts_with(n.as_str()))
                            || (x.len() >= 5 && n.starts_with(x.as_str()))
                    })
                })
                .count();
            if treffer > 0 && beste.is_none_or(|(b, _)| treffer > b) {
                beste = Some((treffer, p.id));
            }
        }
        beste.map(|b| b.1)
    }

    /// Genannte Konten in der Reihenfolge der Frage.
    fn konten(text: &str, a: &SzenarioAuswahl) -> Vec<i64> {
        let klein = text.to_lowercase();
        let mut liste: Vec<(usize, i64)> = a
            .konten
            .iter()
            .filter_map(|k| klein.find(&k.name.to_lowercase()).map(|pos| (pos, k.id)))
            .collect();
        liste.sort();
        liste.into_iter().map(|x| x.1).collect()
    }

    /// Erkennt genau eine Änderung. `Err` = Satz für den Menschen.
    pub fn erkennen(
        g: &Grundlage,
        a: &SzenarioAuswahl,
        frage: &str,
    ) -> Result<AenderungEingabe, String> {
        let w = woerter(frage);
        let betraege = betraege(frage);
        let betrag = betraege.first().copied();
        let monat = monat(&w, a);
        // Wörter eines genannten Kontos („vom Girokonto Tom“) zählen nicht für den Planposten
        // („Gehalt Tom“) – sonst würde aus „… vom Girokonto Tom sparen“ eine Gehaltsänderung.
        let kontowoerter: Vec<String> = konten(frage, a)
            .iter()
            .filter_map(|id| a.konten.iter().find(|k| k.id == *id))
            .flat_map(|k| woerter(&k.name))
            .collect();
        let ohne_konten: Vec<String> = w
            .iter()
            .filter(|x| !kontowoerter.contains(x))
            .cloned()
            .collect();
        let mut posten_id = posten(&ohne_konten, g, a);
        let sparen = hat(&w, &["spar", "zurückleg", "zuruecklegen"]);
        // „jeden Monat 100 € sparen“ ist eine zusätzliche Sparrate – auch wenn ein Posten „Sparen“ heißt.
        // Nur „100 € mehr sparen“ (oder „auf 400 €“) ändert diesen Posten.
        if sparen
            && !hat(&w, &["mehr", "weniger"])
            && !genau(&w, "auf")
            && posten_id.is_some_and(|id| {
                g.posten.iter().any(|p| {
                    p.id == id && namenswoerter(&p.name).iter().all(|n| n.starts_with("spar"))
                })
            })
        {
            posten_id = None;
        }
        let spaeter = hat(&w, &["später", "spaeter", "verspät"]);
        let frueher = hat(&w, &["früher", "frueher", "eher"]);
        let mehr = hat(
            &w,
            &[
                "mehr",
                "steig",
                "teurer",
                "erhöh",
                "erhoeh",
                "zusätzlich",
                "plus",
            ],
        );
        let weniger = hat(
            &w,
            &[
                "weniger",
                "sinkt",
                "sinken",
                "billiger",
                "günstiger",
                "senk",
                "minus",
            ],
        );
        let weg = genau(&w, "aus")
            || hat(
                &w,
                &[
                    "weg",
                    "kündig",
                    "streich",
                    "entfällt",
                    "entfaellt",
                    "ohne",
                    "aufhör",
                    "wegfall",
                ],
            );
        let neu = hat(
            &w,
            &["neu", "abschließ", "abschliess", "dazu", "bekomm", "kommt"],
        );
        let rhythmus = if hat(&w, &["jährlich", "jaehrlich", "jahr"]) && !hat(&w, &["halbjähr"]) {
            Some("jaehrlich")
        } else if hat(&w, &["halbjähr", "halbjaehr"]) {
            Some("halbjaehrlich")
        } else if hat(&w, &["quartal", "vierteljähr", "vierteljaehr"]) {
            Some("vierteljaehrlich")
        } else if hat(&w, &["monat", "monatlich"]) {
            Some("monatlich")
        } else {
            None
        };
        let einmalig = hat(
            &w,
            &[
                "einmal",
                "kauf",
                "anschaff",
                "reparatur",
                "urlaub",
                "kostet",
                "ausgabe",
            ],
        ) || datum_im_text(frage, g.heute).is_some();

        // 1. Ein Planposten ist genannt: verschieben, Betrag ändern oder streichen.
        if let Some(id) = posten_id {
            let p = g
                .posten
                .iter()
                .find(|p| p.id == id)
                .expect("aus der Auswahl");
            if spaeter || frueher {
                let tage = tage(&w).ok_or(
                    "Bitte sagen, um wie viele Tage es später oder früher kommt (z. B. „10 Tage später“).",
                )?;
                return Ok(AenderungEingabe {
                    art: "verschieben".into(),
                    posten_id: Some(id),
                    tage: Some(if frueher { -tage } else { tage }),
                    ..Default::default()
                });
            }
            if let Some(b) = betrag {
                let ab = Monat::lesen(&monat).ok_or(KEIN_TREFFER)?;
                let bisher = termine::betrag_am(p, ab.erster());
                // Den neuen Betrag rechnet das Programm aus dem Planposten.
                let auf = genau(&w, "auf");
                let neu = if mehr && !auf {
                    bisher + b
                } else if weniger && !auf {
                    bisher - b
                } else {
                    b
                };
                if neu.ist_negativ() {
                    return Err("Der neue Betrag wäre kleiner als null.".into());
                }
                return Ok(AenderungEingabe {
                    art: "betrag".into(),
                    posten_id: Some(id),
                    monat,
                    betrag: neu.zahl(),
                    ..Default::default()
                });
            }
            if weg {
                return Ok(AenderungEingabe {
                    art: "ausblenden".into(),
                    posten_id: Some(id),
                    monat,
                    nur_monat: hat(&w, &["nur", "einmal"]),
                    ..Default::default()
                });
            }
            if p.art == Art::Fest {
                return Err(format!(
                    "„{}“ erkannt, aber nicht, was sich ändern soll. Zum Beispiel: „{} ab März 80 € mehr“, „{} fällt weg“ oder „10 Tage später“.",
                    p.name, p.name, p.name
                ));
            }
        }
        let Some(betrag) = betrag else {
            return Err(KEIN_TREFFER.into());
        };
        let genannt = konten(frage, a);
        let erstes_konto = a.konten.first().map(|k| k.id);
        // 2. Sparen: jeden Monat zurücklegen.
        if sparen {
            // Ohne genanntes Ziel gilt das Sparkonto aus dem Plan (Umbuchung „Sparen …“) – so kommt
            // ohne KI dasselbe heraus wie mit KI. Gibt es keins, bleibt das Geld zweckgebunden auf
            // dem Konto; der Vergleich zeigt dann die Bindung.
            let sparplan = sparumbuchung(g);
            let (von, auf) = match (genannt.as_slice(), sparplan) {
                ([von, auf, ..], _) => (Some(*von), Some(*auf)),
                ([eins], Some((_, ziel))) if *eins == ziel => (sparplan.map(|s| s.0), Some(ziel)),
                ([eins], Some((_, ziel))) => (Some(*eins), Some(ziel)),
                ([eins], None) => (Some(*eins), None),
                ([], Some((von, ziel))) => (Some(von), Some(ziel)),
                ([], None) => (erstes_konto, None),
            };
            return Ok(AenderungEingabe {
                art: "sparrate".into(),
                konto_id: von,
                gegenkonto_id: auf,
                monat,
                betrag: betrag.zahl(),
                name: "Zusätzlich sparen".into(),
                ..Default::default()
            });
        }
        // 3. Neuer regelmäßiger Posten.
        if let Some(r) = rhythmus.filter(|_| neu || !einmalig) {
            let einnahme = hat(
                &w,
                &[
                    "einnahme",
                    "bekomm",
                    "verdien",
                    "nebenjob",
                    "gehaltserhöh",
                    "zuschuss",
                ],
            );
            return Ok(AenderungEingabe {
                art: "neu".into(),
                konto_id: genannt.first().copied().or(erstes_konto),
                monat,
                betrag: betrag.zahl(),
                rhythmus: r.into(),
                tag: Some(1),
                name: hauptwort(frage).unwrap_or_default(),
                einnahme,
                ..Default::default()
            });
        }
        // 4. Einmalbetrag: an einem genannten Tag, sonst am Ersten des genannten (oder nächsten) Monats.
        if einmalig {
            let tag = datum_im_text(frage, g.heute)
                .or_else(|| Monat::lesen(&monat).map(|m| m.erster().max(g.heute)))
                .ok_or(KEIN_TREFFER)?;
            let einnahme = hat(
                &w,
                &["einnahme", "bekomm", "erstatt", "prämie", "praemie", "erb"],
            );
            return Ok(AenderungEingabe {
                art: "einmalig".into(),
                konto_id: genannt.first().copied().or(erstes_konto),
                datum: datum::anzeigen(tag),
                betrag: betrag.zahl(),
                name: hauptwort(frage).unwrap_or_default(),
                einnahme,
                ..Default::default()
            });
        }
        Err(KEIN_TREFFER.into())
    }

    /// Die geplante Umbuchung zum Sparen (Name beginnt mit „Spar“, z. B. „Sparen“ oder „Sparplan“):
    /// (von Konto, auf Konto). Bei mehreren die erste.
    fn sparumbuchung(g: &Grundlage) -> Option<(i64, i64)> {
        g.posten
            .iter()
            .filter(|p| p.richtung == crate::plan::Richtung::Umbuchung)
            .filter(|p| p.bis.is_none_or(|bis| bis >= g.heute))
            .find(|p| {
                namenswoerter(&p.name)
                    .first()
                    .is_some_and(|w| w.starts_with("spar"))
            })
            .and_then(|p| p.gegenkonto_id.map(|ziel| (p.konto_id, ziel)))
    }

    /// Das erste groß geschriebene Wort nach dem ersten (kein Monat): „Abo“, „Reparatur“.
    fn hauptwort(frage: &str) -> Option<String> {
        let teile: Vec<&str> = frage
            .split(|c: char| !c.is_alphanumeric() && c != 'ß' && c != '-')
            .filter(|t| !t.is_empty())
            .collect();
        let ausgelassen = ["Was", "Euro", "Monat", "Jahr", "Januar", "Juli"];
        teile
            .iter()
            .skip(1)
            .find(|t| {
                t.chars().next().is_some_and(char::is_uppercase)
                    && !ausgelassen.contains(t)
                    && !MONATSNAMEN.iter().any(|(m, _)| t.to_lowercase() == *m)
            })
            .map(|t| t.to_string())
    }
}
