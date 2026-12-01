//! Der Inhalt der Ansichtsfassung: ein Schnappschuss aus den fertigen Ansichten des Kerns.
//!
//! Hier wird nichts neu gerechnet. Jede Zahl ist der Text, den auch das Programm zeigt
//! (Start, Konten, Buchungen, Verträge, Rücklagen, Steuermappe). Die HTML-Datei stellt die
//! Blöcke nur dar.

use crate::datum::{self, Tag};
use crate::fehler::Ergebnis;
use crate::kategorien::liste::{self, Anfrage};
use crate::rechnen::Kennzahl;
use crate::{Haushalt, ansicht, erfassen, plan, steuermappe, vertraege};
use serde::{Deserialize, Serialize};
use time::Month;

/// So viele Monate Buchungen (der laufende eingeschlossen) stehen in der Ansichtsfassung.
pub const MONATE_BUCHUNGEN: u32 = 12;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schnappschuss {
    pub format: u32,
    pub haushalt: String,
    /// „Stand: 30.11.2026, nur Ansicht“
    pub stand: String,
    /// Ehrlicher Satz zum Datenstand.
    pub hinweis: String,
    pub abschnitte: Vec<Abschnitt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Abschnitt {
    pub kennung: String,
    pub titel: String,
    pub bloecke: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Block {
    /// Große Zahlen nebeneinander.
    Werte {
        werte: Vec<Wert>,
    },
    Tabelle {
        titel: String,
        unter: Option<String>,
        spalten: Vec<Spalte>,
        zeilen: Vec<Vec<String>>,
        leer: String,
    },
    /// Karten mit Angaben (z. B. ein Vertrag mit Anbieter und Fristen).
    Karten {
        titel: String,
        karten: Vec<Karte>,
        leer: String,
    },
    Text {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wert {
    pub titel: String,
    pub wert: String,
    pub notiz: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spalte {
    pub titel: String,
    /// Zahlen stehen rechtsbündig.
    pub rechts: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Karte {
    pub titel: String,
    pub unter: String,
    pub pille: Option<String>,
    pub angaben: Vec<Angabe>,
    /// Fristen, Hinweise – je ein Satz.
    pub punkte: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Angabe {
    pub name: String,
    pub wert: String,
}

fn spalten(liste: &[(&str, bool)]) -> Vec<Spalte> {
    liste
        .iter()
        .map(|(t, r)| Spalte {
            titel: (*t).into(),
            rechts: *r,
        })
        .collect()
}

fn wert(k: &Kennzahl) -> Wert {
    Wert {
        titel: k.titel.clone(),
        wert: k.betrag.text.clone(),
        notiz: k.untertitel.clone(),
    }
}

fn angabe(name: &str, wert: &str) -> Option<Angabe> {
    let wert = wert.trim();
    (!wert.is_empty()).then(|| Angabe {
        name: name.into(),
        wert: wert.into(),
    })
}

/// Stellt den Schnappschuss zum Tag `heute` zusammen.
pub fn erstellen(h: &Haushalt, heute: Tag) -> Ergebnis<Schnappschuss> {
    let tag = datum::anzeigen(heute);
    Ok(Schnappschuss {
        format: 1,
        haushalt: h.name()?,
        stand: format!("Stand: {tag}, nur Ansicht"),
        hinweis: format!(
            "Diese Ansichtsfassung zeigt den Stand vom {tag}. Was danach gebucht oder geändert wurde, fehlt hier. Ändern geht nur im Programm."
        ),
        abschnitte: vec![
            start(h, heute)?,
            konten(h, heute)?,
            buchungen(h, heute)?,
            vertraege_abschnitt(h, heute)?,
            ruecklagen(h, heute)?,
            steuern(h, heute)?,
        ],
    })
}

fn start(h: &Haushalt, heute: Tag) -> Ergebnis<Abschnitt> {
    let s = ansicht::start(h, heute)?;
    let z = erfassen::zu_erledigen(h, heute)?;
    let mut bloecke = vec![
        Block::Werte {
            werte: s.kennzahlen.iter().map(wert).collect(),
        },
        Block::Text {
            text: format!("{} · {}", s.datum, s.datenstand),
        },
    ];
    bloecke.push(Block::Tabelle {
        titel: "Zu erledigen".into(),
        unter: (z.anzahl > 0).then(|| z.titel.clone()),
        spalten: spalten(&[("Art", false), ("Was", false), ("Frist", false)]),
        zeilen: z
            .aufgaben
            .iter()
            .map(|a| {
                let was = if a.text.trim().is_empty() {
                    a.titel.clone()
                } else {
                    format!("{} – {}", a.titel, a.text)
                };
                vec![
                    a.etikett.clone(),
                    was,
                    a.faellig.clone().unwrap_or_default(),
                ]
            })
            .collect(),
        leer: z.leer.clone(),
    });
    Ok(Abschnitt {
        kennung: "start".into(),
        titel: "Start".into(),
        bloecke,
    })
}

fn konten(h: &Haushalt, heute: Tag) -> Ergebnis<Abschnitt> {
    let k = ansicht::konten(h, heute)?;
    let mut zeilen: Vec<Vec<String>> = k
        .konten
        .iter()
        .map(|z| {
            vec![
                z.name.clone(),
                z.bank.clone(),
                z.art.clone(),
                z.aktualitaet.clone(),
                z.stand.text.clone(),
            ]
        })
        .collect();
    zeilen.push(vec![
        k.summe.titel.clone(),
        String::new(),
        String::new(),
        k.summe.untertitel.clone().unwrap_or_default(),
        k.summe.betrag.text.clone(),
    ]);
    Ok(Abschnitt {
        kennung: "konten".into(),
        titel: "Konten".into(),
        bloecke: vec![Block::Tabelle {
            titel: "Kontostände".into(),
            unter: Some(format!("am {}", datum::anzeigen(heute))),
            spalten: spalten(&[
                ("Konto", false),
                ("Bank", false),
                ("Art", false),
                ("Datenstand", false),
                ("Stand", true),
            ]),
            zeilen,
            leer: "Noch keine Konten.".into(),
        }],
    })
}

/// Die Monate von `heute` aus rückwärts, neuester zuerst.
fn monate(heute: Tag, anzahl: u32) -> Vec<(i32, Month)> {
    let mut jahr = heute.year();
    let mut monat = heute.month();
    let mut liste = Vec::new();
    for _ in 0..anzahl {
        liste.push((jahr, monat));
        if monat == Month::January {
            jahr -= 1;
        }
        monat = monat.previous();
    }
    liste
}

fn buchungen(h: &Haushalt, heute: Tag) -> Ergebnis<Abschnitt> {
    let mut bloecke = Vec::new();
    let liste = monate(heute, MONATE_BUCHUNGEN);
    for (jahr, monat) in &liste {
        let a = Anfrage {
            monat: Some(format!("{jahr:04}-{:02}", *monat as u8)),
            ..Anfrage::default()
        };
        let b = liste::ansicht_mit_seitengroesse(h, heute, &a, usize::MAX)?;
        if b.zeilen.is_empty() {
            continue;
        }
        bloecke.push(Block::Tabelle {
            titel: b.monat_text.clone(),
            unter: Some(format!(
                "{} {} · {} {}",
                b.einnahmen.titel,
                b.einnahmen.betrag.text,
                b.ausgaben.titel,
                b.ausgaben.betrag.text
            )),
            spalten: spalten(&[
                ("Datum", false),
                ("Name", false),
                ("Kategorie", false),
                ("Konto", false),
                ("Stufe", false),
                ("Betrag", true),
            ]),
            zeilen: b
                .zeilen
                .iter()
                .map(|z| {
                    let name = if z.zweck.trim().is_empty() {
                        z.name.clone()
                    } else {
                        format!("{} – {}", z.name, z.zweck)
                    };
                    vec![
                        z.datum.clone(),
                        name,
                        z.kategorie.text.clone(),
                        z.konto.clone(),
                        z.stufe.clone(),
                        z.betrag.text.clone(),
                    ]
                })
                .collect(),
            leer: b.leer_text.clone(),
        });
    }
    let (ej, em) = *liste.last().expect("mindestens ein Monat");
    let text = format!(
        "Buchungen der letzten {MONATE_BUCHUNGEN} Monate (ab {:02}/{ej}), neueste zuerst. Ältere stehen nur im Programm und in der Sicherung.",
        em as u8
    );
    bloecke.insert(0, Block::Text { text });
    Ok(Abschnitt {
        kennung: "buchungen".into(),
        titel: "Buchungen".into(),
        bloecke,
    })
}

fn vertraege_abschnitt(h: &Haushalt, heute: Tag) -> Ergebnis<Abschnitt> {
    let v = vertraege::ansicht::uebersicht(h, heute)?;
    let mut bloecke = vec![Block::Werte {
        werte: v.kennzahlen.iter().map(wert).collect(),
    }];
    for g in &v.gruppen {
        bloecke.push(Block::Tabelle {
            titel: g.titel.clone(),
            unter: g
                .summe
                .as_ref()
                .map(|s| format!("{}: {}", s.titel, s.betrag.text)),
            spalten: spalten(&[("Vertrag", false), ("Zahlweise", false), ("Rate", true)]),
            zeilen: g
                .zeilen
                .iter()
                .map(|z| {
                    let name = match &z.pille {
                        Some(p) => format!("{} ({})", z.name, p.text),
                        None => z.name.clone(),
                    };
                    vec![name, z.unter.clone(), z.betrag.text.clone()]
                })
                .collect(),
            leer: "Keine.".into(),
        });
    }
    let mut karten = Vec::new();
    for g in v.gruppen.iter().filter(|g| g.kennung != "beendet") {
        for z in &g.zeilen {
            let d = vertraege::ansicht::detail(h, z.id, None, None, heute)?;
            let e = &d.eingabe;
            let mut angaben: Vec<Angabe> = [
                angabe("Anbieter", &e.anbieter),
                angabe("Anschrift", &e.anbieter_anschrift),
                angabe("Vertragsnummer", &e.referenz),
            ]
            .into_iter()
            .flatten()
            .collect();
            angaben.extend(d.angaben.iter().filter_map(|a| angabe(&a.name, &a.wert)));
            let punkte = d
                .fristen
                .iter()
                .map(|f| {
                    let mut satz = format!("{} {}: {}", f.etikett, f.datum, f.text);
                    if !f.fundstelle.trim().is_empty() {
                        satz.push_str(&format!(" ({})", f.fundstelle));
                    }
                    satz
                })
                .collect();
            karten.push(Karte {
                titel: d.titel.clone(),
                unter: d.unter.clone(),
                pille: Some(d.status.text.clone()),
                angaben,
                punkte,
            });
        }
    }
    bloecke.push(Block::Karten {
        titel: "Anbieter, Kontakte und Fristen".into(),
        karten,
        leer: v.leer.clone(),
    });
    Ok(Abschnitt {
        kennung: "vertraege".into(),
        titel: "Verträge".into(),
        bloecke,
    })
}

fn ruecklagen(h: &Haushalt, heute: Tag) -> Ergebnis<Abschnitt> {
    let r = plan::ruecklagen::ansicht::ansicht(h, heute)?;
    let mut werte = vec![wert(&r.gebunden)];
    werte.extend(r.frei.as_ref().map(wert));
    let mut bloecke = vec![Block::Werte { werte }];
    bloecke.push(Block::Tabelle {
        titel: "Töpfe".into(),
        unter: (!r.hinweis.trim().is_empty()).then(|| r.hinweis.clone()),
        spalten: spalten(&[
            ("Topf", false),
            ("Konto", false),
            ("Fällig", false),
            ("Stand", false),
            ("Ziel", true),
            ("Reserviert", true),
        ]),
        zeilen: r
            .toepfe
            .iter()
            .map(|t| {
                vec![
                    format!("{} ({})", t.name, t.art),
                    t.konto.clone(),
                    t.faellig.clone(),
                    t.stand.clone(),
                    t.ziel.as_ref().map(|z| z.text.clone()).unwrap_or_default(),
                    t.reserviert.betrag.text.clone(),
                ]
            })
            .collect(),
        leer: "Noch keine Rücklagen angelegt.".into(),
    });
    let deckung: Vec<Vec<String>> = r
        .konten
        .iter()
        .map(|k| {
            vec![
                k.konto.clone(),
                k.hinweis.clone(),
                k.kontostand.text.clone(),
                k.gebunden.betrag.text.clone(),
            ]
        })
        .collect();
    if !deckung.is_empty() {
        bloecke.push(Block::Tabelle {
            titel: "Je Konto".into(),
            unter: None,
            spalten: spalten(&[
                ("Konto", false),
                ("Hinweis", false),
                ("Kontostand", true),
                ("Gebunden", true),
            ]),
            zeilen: deckung,
            leer: String::new(),
        });
    }
    Ok(Abschnitt {
        kennung: "ruecklagen".into(),
        titel: "Rücklagen".into(),
        bloecke,
    })
}

fn steuern(h: &Haushalt, heute: Tag) -> Ergebnis<Abschnitt> {
    let mut bloecke = Vec::new();
    let erste = match steuermappe::ansicht::steuermappe(h, None, None, None, heute) {
        Ok(a) => a,
        Err(crate::Fehler::Ungueltig(text)) => {
            return Ok(Abschnitt {
                kennung: "steuern".into(),
                titel: "Steuern".into(),
                bloecke: vec![Block::Text { text }],
            });
        }
        Err(e) => return Err(e),
    };
    bloecke.push(Block::Text {
        text: erste.hinweis.clone(),
    });
    for person in &erste.personen {
        for jahr in [heute.year(), heute.year() - 1] {
            let m = steuermappe::ansicht::steuermappe(h, Some(person.id), Some(jahr), None, heute)?;
            let zaehler: Vec<String> = m
                .zaehler
                .iter()
                .map(|z| format!("{}: {}", z.titel, z.wert))
                .collect();
            bloecke.push(Block::Tabelle {
                titel: m.titel.clone(),
                unter: (!zaehler.is_empty()).then(|| zaehler.join(" · ")),
                spalten: spalten(&[
                    ("Position", false),
                    ("Formular", false),
                    ("Fälle", false),
                    ("Summe", true),
                ]),
                zeilen: m
                    .summen
                    .iter()
                    .map(|s| {
                        let summe = match &s.vorlaeufig {
                            Some(v) => format!("{} ({v})", s.kennzahl.betrag.text),
                            None => s.kennzahl.betrag.text.clone(),
                        };
                        vec![
                            s.kennzahl.titel.clone(),
                            s.formular.clone(),
                            s.anzahl.clone(),
                            summe,
                        ]
                    })
                    .collect(),
                leer: m.leer.clone(),
            });
        }
    }
    Ok(Abschnitt {
        kennung: "steuern".into(),
        titel: "Steuern".into(),
        bloecke,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn zwoelf_monate_ueber_den_jahreswechsel() {
        let m = monate(date!(2026 - 11 - 30), 12);
        assert_eq!(m.first(), Some(&(2026, Month::November)));
        assert_eq!(m.last(), Some(&(2025, Month::December)));
        let m = monate(date!(2026 - 01 - 01), 2);
        assert_eq!(m, vec![(2026, Month::January), (2025, Month::December)]);
    }
}
