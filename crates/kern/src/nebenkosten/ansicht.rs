//! Fertige Ansichten für den Reiter Besitz › Nebenkosten. Alle Zahlen kommen aus [`super::bewerten`].

use super::bewerten::{self, Frist};
use super::{AbrechnungEingabe, PostenEingabe, arten};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Haushalt, einstellungen};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Pille {
    pub text: String,
    /// `gut`, `achtung`, `info` oder `neutral`.
    pub ton: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct Zeile {
    pub id: i64,
    pub titel: String,
    pub unter: String,
    /// „Nachzahlung“, „Erstattung“ oder „Ergebnis fehlt“.
    pub ergebnis_titel: String,
    pub ergebnis: Option<BetragAnzeige>,
    pub ergebnis_schluessel: String,
    pub einwand: BetragAnzeige,
    pub einwand_schluessel: String,
    pub pille: Pille,
}

#[derive(Clone, Debug, Serialize)]
pub struct Wahl {
    pub wert: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct VergleichAnsicht {
    pub werte: String,
    pub quelle: String,
    pub stand: String,
    pub abweichung_prozent: String,
    pub vorlauf_tage: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Uebersicht {
    pub nur_lesen: bool,
    pub zeilen: Vec<Zeile>,
    pub leer: String,
    pub hinweis: String,
    /// Kostenarten für die Auswahl im Formular.
    pub arten: Vec<Wahl>,
    pub vergleich: VergleichAnsicht,
    /// Leere Eingabe für „+ Abrechnung erfassen“.
    pub neu: AbrechnungEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct Angabe {
    pub name: String,
    pub wert: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PostenZeile {
    pub id: i64,
    pub bezeichnung: String,
    pub art: String,
    pub art_titel: String,
    pub anteil: BetragAnzeige,
    /// Unter der Bezeichnung: Gesamtkosten und Umlageschlüssel.
    pub unter: String,
    pub pille: Pille,
    pub nicht_umlagefaehig: Option<BetragAnzeige>,
    pub grund: String,
    pub quelle: String,
    /// „2,40 € je m² und Jahr · Orientierung 2,16 €“.
    pub je_qm: Option<String>,
    pub auffaellig: bool,
    /// Die KI hat die Art vorgeschlagen, noch niemand hat sie bestätigt.
    pub vorschlag: bool,
    /// „erkannt am Text“, „von Hand“, „von der KI“, „Vorschlag der KI“.
    pub herkunft: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Details {
    pub id: i64,
    pub titel: String,
    pub nur_lesen: bool,
    pub angaben: Vec<Angabe>,
    pub fristen: Vec<Frist>,
    pub kennzahlen: Vec<Kennzahl>,
    pub posten: Vec<PostenZeile>,
    pub posten_hinweis: String,
    pub hinweise: Vec<String>,
    /// „Vorläufig: Es fehlen … “ oder leer.
    pub fehlt: Option<String>,
    pub vergleich_text: String,
    /// Stand des Einwands mit Auswahl.
    pub einwand_text: String,
    pub einwand_knoepfe: Vec<Wahl>,
    pub dokument_id: Option<i64>,
    pub eingabe: AbrechnungEingabe,
    pub arten: Vec<Wahl>,
}

fn arten_wahl() -> Vec<Wahl> {
    let mut liste = vec![Wahl {
        wert: String::new(),
        text: "– unbekannt –".into(),
    }];
    liste.extend(arten::ARTEN.iter().map(|a| Wahl {
        wert: a.kennung.into(),
        text: match a.umlage {
            arten::Umlage::Ja => a.titel.to_string(),
            arten::Umlage::Nein => format!("{} (nicht umlagefähig)", a.titel),
            arten::Umlage::BisKabelStichtag => format!("{} (bis 30.06.2024)", a.titel),
        },
    }));
    liste
}

fn zeitraum_text(a: &super::Abrechnung) -> String {
    match (a.von, a.bis) {
        (Some(v), Some(b)) => format!("{} – {}", datum::anzeigen(v), datum::anzeigen(b)),
        _ => "Zeitraum fehlt".into(),
    }
}

fn flaeche_text(f: Option<i64>) -> String {
    match f {
        Some(f) => format!("{},{:02} m²", f / 100, f % 100),
        None => String::new(),
    }
}

fn flaeche_eingabe(f: Option<i64>) -> String {
    match f {
        Some(f) if f % 100 == 0 => (f / 100).to_string(),
        Some(f) => format!("{},{:02}", f / 100, f % 100),
        None => String::new(),
    }
}

fn betrag_eingabe(c: Option<Cent>) -> String {
    c.map(|c| c.betrag().zahl()).unwrap_or_default()
}

fn eingabe(a: &super::Abrechnung, posten: &[super::Posten]) -> AbrechnungEingabe {
    AbrechnungEingabe {
        id: Some(a.id),
        vermieter: a.vermieter.clone(),
        vermieter_anschrift: a.vermieter_anschrift.clone(),
        objekt: a.objekt.clone(),
        von: a.von.map(datum::anzeigen).unwrap_or_default(),
        bis: a.bis.map(datum::anzeigen).unwrap_or_default(),
        zugang: a.zugang.map(datum::anzeigen).unwrap_or_default(),
        flaeche: flaeche_eingabe(a.flaeche),
        gesamtflaeche: flaeche_eingabe(a.gesamtflaeche),
        kosten: betrag_eingabe(a.kosten),
        vorauszahlungen: betrag_eingabe(a.vorauszahlungen),
        ergebnis: betrag_eingabe(a.ergebnis),
        ergebnis_art: if a.ergebnis.is_some_and(Cent::ist_negativ) {
            "erstattung".into()
        } else {
            "nachzahlung".into()
        },
        notiz: a.notiz.clone(),
        posten: posten
            .iter()
            .map(|p| PostenEingabe {
                id: Some(p.id),
                bezeichnung: p.bezeichnung.clone(),
                art: p.art.clone(),
                gesamt: betrag_eingabe(p.gesamt),
                schluessel: p.schluessel.clone(),
                anteil: p.anteil.zahl(),
            })
            .collect(),
    }
}

fn ergebnis_titel(b: &bewerten::Bewertung) -> String {
    match &b.ergebnis {
        Some(k) => k.titel.replace(" laut Abrechnung", ""),
        None => "Ergebnis fehlt".into(),
    }
}

fn pille(a: &super::Abrechnung, b: &bewerten::Bewertung, heute: Tag) -> Pille {
    match a.einwand.as_deref() {
        Some("erhoben") => {
            return Pille {
                text: "Einwand verschickt".into(),
                ton: "gut",
            };
        }
        Some(_) => {
            return Pille {
                text: "kein Einwand".into(),
                ton: "neutral",
            };
        }
        _ => {}
    }
    match b.einwandfrist {
        Some(f) if f < heute => Pille {
            text: "Einwandfrist abgelaufen".into(),
            ton: "neutral",
        },
        Some(f) if b.einwand.als_cent() > 0 => Pille {
            text: format!("Einwand bis {}", datum::anzeigen(f)),
            ton: if b.einwandfrist_zeile.ton == "achtung" {
                "achtung"
            } else {
                "info"
            },
        },
        Some(_) => Pille {
            text: "nichts gefunden".into(),
            ton: "gut",
        },
        None => Pille {
            text: "Zugang fehlt".into(),
            ton: "neutral",
        },
    }
}

pub fn uebersicht(h: &Haushalt, heute: Tag) -> Ergebnis<Uebersicht> {
    let mut zeilen = Vec::new();
    for a in super::alle(h)? {
        let b = bewerten::bewerten(h, &a, heute)?;
        zeilen.push(Zeile {
            id: a.id,
            titel: format!(
                "{} · {}",
                a.titel(),
                if a.vermieter.is_empty() {
                    "ohne Absender"
                } else {
                    &a.vermieter
                }
            ),
            unter: [
                zeitraum_text(&a),
                a.zugang
                    .map(|z| format!("angekommen {}", datum::anzeigen(z)))
                    .unwrap_or_default(),
            ]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
            ergebnis_titel: ergebnis_titel(&b),
            ergebnis: b.ergebnis.as_ref().map(|k| k.betrag.clone()),
            ergebnis_schluessel: bewerten::schluessel_ergebnis(a.id),
            einwand: b.einwand.into(),
            einwand_schluessel: bewerten::schluessel_einwand(a.id),
            pille: pille(&a, &b, heute),
        });
    }
    Ok(Uebersicht {
        nur_lesen: h.ist_nur_lesend(),
        zeilen,
        leer: "Noch keine Nebenkostenabrechnung. Abrechnungen kommen über den Eingang (als PDF mit Text) oder lassen sich hier erfassen.".into(),
        hinweis: "Für Mieter: Das Programm prüft Fristen, nicht umlagefähige Posten und Rechenfehler und entwirft einen Einwand. Verschickt wird nichts.".into(),
        arten: arten_wahl(),
        vergleich: VergleichAnsicht {
            werte: einstellungen::lesen(h, "nebenkosten.vergleichswerte")?,
            quelle: einstellungen::lesen(h, "nebenkosten.vergleich_quelle")?,
            stand: einstellungen::lesen(h, "nebenkosten.vergleich_stand")?,
            abweichung_prozent: super::zahl(h, "nebenkosten.abweichung_prozent")?.to_string(),
            vorlauf_tage: super::zahl(h, "nebenkosten.vorlauf_tage")?.to_string(),
        },
        neu: AbrechnungEingabe {
            ergebnis_art: "nachzahlung".into(),
            posten: vec![PostenEingabe::default()],
            ..Default::default()
        },
    })
}

pub fn details(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<Details> {
    let a = super::laden(h, id)?;
    let posten = super::posten(h, id)?;
    let b = bewerten::bewerten(h, &a, heute)?;
    let mut angaben = vec![
        Angabe {
            name: "Abrechnung von".into(),
            wert: if a.vermieter.is_empty() {
                "fehlt".into()
            } else {
                a.vermieter.clone()
            },
        },
        Angabe {
            name: "Zeitraum".into(),
            wert: zeitraum_text(&a),
        },
        Angabe {
            name: "Angekommen".into(),
            wert: a
                .zugang
                .map(datum::anzeigen)
                .unwrap_or_else(|| "fehlt".into()),
        },
    ];
    if !a.objekt.is_empty() {
        angaben.push(Angabe {
            name: "Wohnung".into(),
            wert: a.objekt.clone(),
        });
    }
    angaben.push(Angabe {
        name: "Wohnfläche".into(),
        wert: match (a.flaeche, a.gesamtflaeche) {
            (Some(f), Some(g)) => {
                format!("{} von {}", flaeche_text(Some(f)), flaeche_text(Some(g)))
            }
            (Some(f), None) => flaeche_text(Some(f)),
            _ => "fehlt".into(),
        },
    });
    let mut kennzahlen = Vec::new();
    kennzahlen.extend(b.ergebnis.clone());
    kennzahlen.push(b.einwand_kennzahl.clone());
    kennzahlen.extend(b.vorauszahlungen_buchungen.clone());

    let posten_zeilen = b
        .posten
        .iter()
        .map(|p| {
            let (text, ton) = match p.umlage {
                "ja" => ("umlagefähig", "gut"),
                "nein" => ("nicht umlagefähig", "achtung"),
                "teilweise" => ("teilweise nicht umlagefähig", "achtung"),
                _ => ("Art unbekannt", "neutral"),
            };
            let mut unter = Vec::new();
            if let Some(g) = p.gesamt {
                unter.push(format!("Haus gesamt {}", g.anzeigen()));
            }
            if !p.schluessel.is_empty() {
                unter.push(format!("nach {}", p.schluessel));
            }
            if !p.art.is_empty() {
                unter.push(p.art_titel.clone());
            }
            PostenZeile {
                id: p.id,
                bezeichnung: p.bezeichnung.clone(),
                art: p.art.clone(),
                art_titel: p.art_titel.clone(),
                anteil: p.anteil.into(),
                unter: unter.join(" · "),
                pille: Pille {
                    text: text.into(),
                    ton,
                },
                nicht_umlagefaehig: (p.nicht_umlagefaehig.als_cent() > 0)
                    .then(|| p.nicht_umlagefaehig.into()),
                grund: p.grund.clone(),
                quelle: p.quelle.clone(),
                je_qm: p.je_qm_jahr.map(|q| match p.vergleich_je_qm_jahr {
                    Some(v) => format!(
                        "{} je m² und Jahr · Orientierung {}",
                        q.anzeigen(),
                        v.anzeigen()
                    ),
                    None => format!("{} je m² und Jahr", q.anzeigen()),
                }),
                auffaellig: p.auffaellig,
                vorschlag: p.art_herkunft == "vorschlag",
                herkunft: match p.art_herkunft.as_str() {
                    "hand" => "Kostenart von Hand",
                    "ki" => "Kostenart von der KI",
                    "vorschlag" => "Vorschlag der KI – bitte bestätigen",
                    _ if p.art.is_empty() => "",
                    _ => "Kostenart am Text erkannt",
                }
                .into(),
            }
        })
        .collect();

    let (einwand_text, einwand_knoepfe) = match a.einwand.as_deref() {
        Some("erhoben") => (
            format!(
                "Einwand verschickt{}.",
                a.einwand_am
                    .map(|t| format!(" am {}", datum::anzeigen(t)))
                    .unwrap_or_default()
            ),
            vec![Wahl {
                wert: "offen".into(),
                text: "Doch noch offen".into(),
            }],
        ),
        Some(_) => (
            "Kein Einwand.".into(),
            vec![Wahl {
                wert: "offen".into(),
                text: "Doch noch offen".into(),
            }],
        ),
        None => (
            "Den Einwand verschickt das Programm nicht. Danach hier vermerken, damit die Erinnerung endet.".into(),
            vec![
                Wahl {
                    wert: "erhoben".into(),
                    text: "Einwand verschickt".into(),
                },
                Wahl {
                    wert: "verzichtet".into(),
                    text: "Kein Einwand".into(),
                },
            ],
        ),
    };

    Ok(Details {
        id,
        titel: a.titel(),
        nur_lesen: h.ist_nur_lesend(),
        angaben,
        fristen: vec![b.abrechnungsfrist.clone(), b.einwandfrist_zeile.clone()],
        kennzahlen,
        posten: posten_zeilen,
        posten_hinweis: format!(
            "Umlagefähig sind nur Betriebskosten nach {} – und nur, wenn der Mietvertrag sie vorsieht.",
            arten::quelle_umlagefaehig()
        ),
        hinweise: b.hinweise.clone(),
        fehlt: (!b.fehlt.is_empty())
            .then(|| format!("Vorläufig – es fehlen: {}.", b.fehlt.join(", "))),
        vergleich_text: b.vergleich_text.clone(),
        einwand_text,
        einwand_knoepfe,
        dokument_id: a.dokument_id,
        eingabe: eingabe(&a, &posten),
        arten: arten_wahl(),
    })
}
