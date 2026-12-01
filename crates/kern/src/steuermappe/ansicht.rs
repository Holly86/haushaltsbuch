//! Fertige Ansichten für den Reiter Steuern › Steuermappe. Die Oberfläche zeigt nur an; alle
//! Texte, Daten und Beträge kommen fertig von hier, Summen nur aus [`super::summen`].

use super::pruefen::{self, Pruefpunkt};
use super::{
    Fall, FallEingabe, arten, belege, faelle, fall_laden, jahre_mit_faellen, person_name, personen,
    summen, zahlung_von,
};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pille {
    pub text: String,
    /// `gut`, `achtung`, `info` oder `neutral`.
    pub ton: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wahl {
    pub wert: String,
    pub text: String,
}

fn wahl(wert: impl Into<String>, text: impl Into<String>) -> Wahl {
    Wahl {
        wert: wert.into(),
        text: text.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PersonWahl {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ArtWahl {
    pub kennung: String,
    pub name: String,
    /// „Anlage Haushaltsnahe Aufwendungen · Handwerkerleistungen (nur Arbeitskosten)“
    pub ort: String,
    pub nur_arbeitskosten: bool,
    pub hinweis: String,
}

/// Eine kleine Zahl ohne Geld (Anzahl), z. B. „Fälle 2026: 4“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Zaehler {
    pub schluessel: String,
    pub titel: String,
    pub wert: String,
    pub unter: String,
    pub ton: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SummenZeile {
    pub art: String,
    pub formular: String,
    /// Summe mit Rechenweg (Einzelposten); Titel = Position.
    pub kennzahl: Kennzahl,
    /// „2 Fälle“
    pub anzahl: String,
    /// „vorläufig“, wenn ein Fall ohne Betrag dabei ist.
    pub vorlaeufig: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FallZeile {
    pub id: i64,
    pub titel: String,
    /// „Handwerkerleistungen · 24.11.2026 · Überweisung“
    pub unter: String,
    pub betrag: Option<BetragAnzeige>,
    /// „fehlt“, wenn kein Betrag da ist.
    pub betrag_text: String,
    pub status: Pille,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PruefZeile {
    pub schluessel: String,
    pub text: String,
    pub ton: &'static str,
    /// Sprung „Fall ansehen“.
    pub fall_id: Option<i64>,
    /// „Fall anlegen“ mit diesen Angaben (erwartete Bescheinigung).
    pub vorlage: Option<FallEingabe>,
    /// „Nicht steuerlich“ merken mit diesem Schlüssel.
    pub nicht_steuerlich: Option<String>,
}

impl From<Pruefpunkt> for PruefZeile {
    fn from(p: Pruefpunkt) -> Self {
        PruefZeile {
            schluessel: p.schluessel,
            text: p.text,
            ton: p.ton,
            fall_id: p.fall_id,
            vorlage: p.vorlage,
            nicht_steuerlich: p.nicht_steuerlich,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VorschlagZeile {
    /// `umsatz:<id>` oder `teil:<umsatz>:<teil>` – zugleich Schlüssel für „nicht steuerlich“.
    pub schluessel: String,
    pub umsatz_id: i64,
    pub teil_id: Option<i64>,
    pub titel: String,
    /// „02.10.2026 · Girokonto Tom · Kategorie Kita und Schule“
    pub unter: String,
    pub betrag: BetragAnzeige,
    /// „Passt zu Kinderbetreuung (Anlage Kind)“
    pub art: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SteuermappeAnsicht {
    pub nur_lesen: bool,
    pub personen: Vec<PersonWahl>,
    pub jahre: Vec<i32>,
    pub person_id: i64,
    pub jahr: i32,
    /// „Steuermappe Tom 2026“
    pub titel: String,
    pub zaehler: Vec<Zaehler>,
    /// „Das Programm sammelt und summiert; es berechnet keine Steuer und keine Erstattung.“
    pub hinweis: String,
    pub summen: Vec<SummenZeile>,
    pub faelle: Vec<FallZeile>,
    pub pruefliste: Vec<PruefZeile>,
    pub vorschlaege: Vec<VorschlagZeile>,
    pub arten: Vec<ArtWahl>,
    /// Leeres Formular für „Fall anlegen“ (Person und Jahr vorbelegt).
    pub neu: FallEingabe,
    pub leer: String,
}

fn zahlung_text(f: &Fall) -> &'static str {
    match f.zahlung.as_str() {
        "bank" => "Überweisung",
        "bar" => "bar",
        "ohne" => "ohne Bankbewegung",
        _ => "Zahlung offen",
    }
}

fn status(punkte: &[Pruefpunkt]) -> Pille {
    let fehlt: Vec<&Pruefpunkt> = punkte.iter().filter(|p| p.ton == "achtung").collect();
    match fehlt.as_slice() {
        [] if punkte.is_empty() => Pille {
            text: "vollständig".into(),
            ton: "gut",
        },
        [] => Pille {
            text: format!("vollständig · {}", punkte[0].kurz),
            ton: "gut",
        },
        [eins] => Pille {
            text: eins.kurz.clone(),
            ton: "achtung",
        },
        mehr => Pille {
            text: format!("{} Angaben fehlen", mehr.len()),
            ton: "achtung",
        },
    }
}

fn anzahl(n: usize, eins: &str, mehr: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {mehr}")
    }
}

pub fn arten_wahl() -> Vec<ArtWahl> {
    arten::ARTEN
        .iter()
        .map(|a| ArtWahl {
            kennung: a.kennung.into(),
            name: a.name.into(),
            ort: format!("{} · {}", a.formular, a.position),
            nur_arbeitskosten: a.nur_arbeitskosten,
            hinweis: a.hinweis.into(),
        })
        .collect()
}

/// Steuermappe einer Person für ein Jahr. Ohne Angabe: erste Person, Jahr von heute.
/// Mit `fall_id`: Person und Jahr dieses Falls.
pub fn steuermappe(
    h: &Haushalt,
    person_id: Option<i64>,
    jahr: Option<i32>,
    fall_id: Option<i64>,
    heute: Tag,
) -> Ergebnis<SteuermappeAnsicht> {
    let alle = personen(h)?;
    let erste = alle
        .first()
        .ok_or_else(|| Fehler::Ungueltig("Im Haushalt gibt es noch keine Person.".into()))?;
    let (person_id, jahr) = match fall_id.map(|id| fall_laden(h, id)).transpose()? {
        Some(f) => (f.person_id, f.jahr),
        None => (
            person_id
                .filter(|p| alle.iter().any(|x| x.id == *p))
                .unwrap_or(erste.id),
            jahr.unwrap_or(heute.year()),
        ),
    };
    let name = person_name(h, person_id)?;
    let mut jahre = jahre_mit_faellen(h, person_id)?;
    for j in [heute.year(), heute.year() - 1, jahr] {
        if !jahre.contains(&j) {
            jahre.push(j);
        }
    }
    jahre.sort_unstable_by(|a, b| b.cmp(a));

    let liste = faelle(h, person_id, jahr)?;
    let pruefliste = pruefen::pruefliste(h, person_id, jahr, heute)?;
    let mut zeilen = Vec::new();
    let mut vollstaendig = 0;
    for f in &liste {
        let punkte: Vec<Pruefpunkt> = pruefliste
            .iter()
            .filter(|p| p.fall_id == Some(f.id))
            .cloned()
            .collect();
        let st = status(&punkte);
        if st.ton == "gut" {
            vollstaendig += 1;
        }
        let mut unter = vec![f.art().name.to_string()];
        if let Some(d) = f.datum {
            unter.push(datum::anzeigen(d));
        }
        unter.push(zahlung_text(f).into());
        zeilen.push(FallZeile {
            id: f.id,
            titel: f.titel(),
            unter: unter.join(" · "),
            betrag: f.betrag.map(Into::into),
            betrag_text: f
                .betrag
                .map(Cent::anzeigen)
                .unwrap_or_else(|| "fehlt".into()),
            status: st,
        });
    }
    let offen = pruefliste.iter().filter(|p| p.ton == "achtung").count();
    let vorschlaege: Vec<VorschlagZeile> = pruefen::vorschlaege(h, person_id, jahr)?
        .into_iter()
        .map(|v| {
            let mut unter = vec![datum::anzeigen(v.buchung.datum), v.buchung.konto.clone()];
            if let Some(k) = &v.buchung.kategorie {
                unter.push(format!("Kategorie {k}"));
            }
            if v.buchung.teil_id.is_some() {
                unter.push("Teil der Buchung".into());
            }
            VorschlagZeile {
                schluessel: v.schluessel.clone(),
                umsatz_id: v.buchung.umsatz_id,
                teil_id: v.buchung.teil_id,
                titel: if v.buchung.gegenpartei.trim().is_empty() {
                    v.buchung.zweck.clone()
                } else {
                    v.buchung.gegenpartei.clone()
                },
                unter: unter.join(" · "),
                betrag: v.buchung.betrag.into(),
                art: format!("Passt zu {} ({})", v.art.name, v.art.formular),
            }
        })
        .collect();
    let schluessel = |was: &str| format!("steuermappe:{person_id}:{jahr}:{was}");
    let zaehler = vec![
        Zaehler {
            schluessel: schluessel("faelle"),
            titel: format!("Fälle {jahr}"),
            wert: liste.len().to_string(),
            unter: format!("{vollstaendig} vollständig"),
            ton: "neutral",
        },
        Zaehler {
            schluessel: schluessel("offen"),
            titel: "Angaben fehlen".into(),
            wert: offen.to_string(),
            unter: if offen == 0 {
                "nichts offen".into()
            } else {
                "siehe Prüfliste".into()
            },
            ton: if offen == 0 { "gut" } else { "achtung" },
        },
        Zaehler {
            schluessel: schluessel("vorschlaege"),
            titel: "Vielleicht steuerlich?".into(),
            wert: vorschlaege.len().to_string(),
            unter: anzahl(
                vorschlaege.len(),
                "Buchung zu prüfen",
                "Buchungen zu prüfen",
            ),
            ton: "neutral",
        },
    ];
    let summen = summen::summen(h, person_id, jahr)?
        .into_iter()
        .map(|s| SummenZeile {
            art: s.art.kennung.into(),
            formular: s.art.formular.into(),
            anzahl: anzahl(s.faelle.len(), "Fall", "Fälle"),
            vorlaeufig: s.vorlaeufig().then(|| "vorläufig".to_string()),
            kennzahl: s.kennzahl,
        })
        .collect();
    Ok(SteuermappeAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        personen: alle
            .iter()
            .map(|p| PersonWahl {
                id: p.id,
                name: p.name.clone(),
            })
            .collect(),
        jahre,
        person_id,
        jahr,
        titel: format!("Steuermappe {name} {jahr}"),
        zaehler,
        hinweis: "Gesammelt und summiert je Stelle in der Steuererklärung. Das Programm berechnet keine Steuer und keine Erstattung."
            .into(),
        summen,
        faelle: zeilen,
        pruefliste: pruefliste.into_iter().map(Into::into).collect(),
        vorschlaege,
        arten: arten_wahl(),
        neu: FallEingabe {
            person_id,
            jahr: jahr.to_string(),
            art: "handwerker".into(),
            zahlung: "offen".into(),
            ..Default::default()
        },
        leer: format!(
            "Noch keine Fälle für {name} {jahr}. Steuerbelege im Eingang werden hier zu Fällen – oder oben von Hand anlegen."
        ),
    })
}

// ───────────────────────── Seitenpanel ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Angabe {
    pub name: String,
    pub wert: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BelegKnopf {
    pub dokument_id: i64,
    /// „Rechnung Elektro (PDF)“
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZahlungAnzeige {
    pub text: String,
    /// Zugeordnete Buchung (Sprung „Zahlung 24.11. →“).
    pub umsatz_id: Option<i64>,
    pub sprung_text: Option<String>,
    /// Passende Buchungen, solange die Zahlung offen ist.
    pub vorschlaege: Vec<Wahl>,
    /// Alle freien Buchungen des Jahres für „Zahlung zuordnen“ (passende zuerst).
    pub auswahl: Vec<Wahl>,
    /// Weitere Möglichkeiten: bar, ohne Bankbewegung, Zuordnung lösen.
    pub weitere: Vec<Wahl>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FallDetails {
    pub id: i64,
    pub titel: String,
    pub nur_lesen: bool,
    pub person_id: i64,
    pub jahr: i32,
    pub status: Pille,
    pub angaben: Vec<Angabe>,
    /// Erklärung zur Art.
    pub art_hinweis: String,
    pub pruefpunkte: Vec<PruefZeile>,
    pub zahlung: ZahlungAnzeige,
    pub belege: Vec<BelegKnopf>,
    pub beleg_papier: bool,
    /// Dokumente aus dem Eingang zum Anhängen (`dokument:<id>`).
    pub beleg_auswahl: Vec<Wahl>,
    /// Werte für das Formular „Ändern“.
    pub eingabe: FallEingabe,
}

fn medium(medientyp: &str) -> &'static str {
    match medientyp {
        "application/pdf" => "PDF",
        "image/jpeg" | "image/png" => "Bild",
        "text/plain" => "Text",
        _ => "Datei",
    }
}

fn eingabe_aus(f: &Fall) -> FallEingabe {
    let zahl = |c: Option<Cent>| c.map(Cent::zahl).unwrap_or_default();
    FallEingabe {
        id: Some(f.id),
        person_id: f.person_id,
        jahr: f.jahr.to_string(),
        art: f.art().kennung.into(),
        datum: f.datum.map(datum::anzeigen).unwrap_or_default(),
        aussteller: f.aussteller.clone(),
        beschreibung: f.beschreibung.clone(),
        betrag: zahl(f.betrag),
        rechnung: zahl(f.rechnung),
        zahlung: f.zahlung.clone(),
    }
}

pub fn fall(h: &Haushalt, id: i64) -> Ergebnis<FallDetails> {
    let f = fall_laden(h, id)?;
    let art = f.art();
    let punkte: Vec<Pruefpunkt> = pruefen::fall_pruefen(h, &f)?;
    let zahlung = zahlung_von(h, &f)?;
    let mut angaben = vec![
        Angabe {
            name: "Steuermappe".into(),
            wert: format!("{} {}", person_name(h, f.person_id)?, f.jahr),
        },
        Angabe {
            name: "Art".into(),
            wert: art.name.into(),
        },
        Angabe {
            name: "In WISO".into(),
            wert: format!("{} · {}", art.formular, art.position),
        },
        Angabe {
            name: "Datum".into(),
            wert: f
                .datum
                .map(datum::anzeigen)
                .unwrap_or_else(|| "fehlt".into()),
        },
    ];
    if !f.aussteller.is_empty() {
        angaben.push(Angabe {
            name: "Aussteller".into(),
            wert: f.aussteller.clone(),
        });
    }
    if !f.beschreibung.is_empty() {
        angaben.push(Angabe {
            name: "Beschreibung".into(),
            wert: f.beschreibung.clone(),
        });
    }
    if let Some(r) = f.rechnung {
        angaben.push(Angabe {
            name: "Rechnungsbetrag".into(),
            wert: r.anzeigen(),
        });
    }
    angaben.push(Angabe {
        name: if art.nur_arbeitskosten {
            "Zählt (Arbeitskosten)".into()
        } else {
            "Zählt".into()
        },
        wert: f
            .betrag
            .map(Cent::anzeigen)
            .unwrap_or_else(|| "fehlt – wird nicht geschätzt".into()),
    });

    let weitere = |aktuell: &str| -> Vec<Wahl> {
        let mut w = Vec::new();
        if aktuell != "bar" {
            w.push(wahl("bar", "Bar bezahlt"));
        }
        if aktuell != "ohne" {
            w.push(wahl("ohne", "Ohne Bankbewegung"));
        }
        if aktuell != "offen" {
            w.push(wahl(
                "offen",
                if aktuell == "bank" {
                    "Zuordnung lösen"
                } else {
                    "Wartet auf Zahlung"
                },
            ));
        }
        w
    };
    let zahlung_anzeige = match (&f.zahlung[..], &zahlung) {
        ("bank", Some(z)) => ZahlungAnzeige {
            text: format!(
                "Überweisung vom {} · {} · {}{}",
                datum::anzeigen(z.datum),
                z.betrag.anzeigen(),
                z.konto,
                if z.teil_id.is_some() {
                    " · Teil der Buchung"
                } else {
                    ""
                }
            ),
            umsatz_id: Some(z.umsatz_id),
            sprung_text: Some(format!("Zahlung {}", datum::anzeigen_kurz(z.datum))),
            vorschlaege: vec![],
            auswahl: vec![],
            weitere: weitere("bank"),
        },
        (art_z, _) => {
            let vorschlaege = if art_z == "offen" || art_z == "bank" {
                pruefen::zahlung_kandidaten(h, &f, None)?
                    .into_iter()
                    .take(3)
                    .map(|k| wahl(k.wert, k.text))
                    .collect()
            } else {
                vec![]
            };
            ZahlungAnzeige {
                text: match art_z {
                    "bar" => "Bar bezahlt.".into(),
                    "ohne" => "Ohne Bankbewegung (Bescheinigung oder anders bezahlt).".into(),
                    "bank" => "Die zugeordnete Buchung gibt es nicht mehr.".into(),
                    _ => "Wartet auf die Zahlung.".into(),
                },
                umsatz_id: None,
                sprung_text: None,
                vorschlaege,
                auswahl: pruefen::zahlung_auswahl(h, &f)?
                    .into_iter()
                    .map(|(w, t)| wahl(w, t))
                    .collect(),
                weitere: weitere(art_z),
            }
        }
    };

    let liste = belege(h, id)?;
    let belege_knoepfe: Vec<BelegKnopf> = liste
        .iter()
        .map(|b| BelegKnopf {
            dokument_id: b.dokument_id,
            text: format!(
                "{} ({})",
                b.dateiname
                    .rsplit_once('.')
                    .map(|(n, _)| n)
                    .unwrap_or(&b.dateiname),
                medium(&b.medientyp)
            ),
        })
        .collect();
    let mut stmt = h.conn.prepare(
        "SELECT id, dateiname, eingegangen FROM dokument
         WHERE art NOT IN ('kontoauszug', 'export') ORDER BY eingegangen DESC, id DESC",
    )?;
    let mut beleg_auswahl = Vec::new();
    for z in stmt.query_map(params![], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })? {
        let (dok, name, eingegangen) = z?;
        if liste.iter().any(|b| b.dokument_id == dok) {
            continue;
        }
        let tag = datum::lesen(eingegangen.get(..10).unwrap_or_default())
            .map(datum::anzeigen)
            .unwrap_or_default();
        beleg_auswahl.push(wahl(format!("dokument:{dok}"), format!("{name} · {tag}")));
    }

    Ok(FallDetails {
        id,
        titel: f.titel(),
        nur_lesen: h.ist_nur_lesend(),
        person_id: f.person_id,
        jahr: f.jahr,
        status: status(&punkte),
        angaben,
        art_hinweis: art.hinweis.into(),
        pruefpunkte: punkte.into_iter().map(Into::into).collect(),
        zahlung: zahlung_anzeige,
        belege: belege_knoepfe,
        beleg_papier: f.beleg_papier,
        beleg_auswahl,
        eingabe: eingabe_aus(&f),
    })
}
