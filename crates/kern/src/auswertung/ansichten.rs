//! Fertige Ansichten und der Vorrat der Seite „Überblick › Auswertungen“ (Auswahl für Kopfleiste
//! und Filter-Chips). Alle Texte fertig; die Oberfläche zeigt nur an.

use super::abfrage::{self, Abfrage, Darstellung, Gruppe, Kennzahl};
use super::start::{self, Gespeichert};
use crate::datum::Tag;
use crate::kategorien::{self, liste::Auswahlpunkt};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FertigeAnsicht {
    pub kennung: String,
    pub titel: String,
    /// Ein Satz, was man sieht.
    pub beschreibung: String,
    /// Ohne Zeitraum, Konto und Person – die kommen aus der Kopfleiste.
    pub abfrage: Abfrage,
    /// Schritt 10 · R: Der Eintrag ist ein Bericht („jahr“ oder „monat“, `crate::berichte`) –
    /// die Oberfläche zeigt dann den Bericht statt eines Diagramms; `abfrage` zählt nicht.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bericht: Option<String>,
    /// Schritt 10 · B2a: Die Ansicht ist der Drill-down („Ausgaben durchsehen“, `super::drill`) –
    /// Zeitraum, Konto und Person kommen aus der Kopfleiste; `abfrage` nennt nur die Kennzahl.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drill: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AuswertungSeite {
    pub ansichten: Vec<FertigeAnsicht>,
    pub gespeichert: Vec<Gespeichert>,
    pub zeitraeume: Vec<Auswahlpunkt>,
    pub standard_zeitraum: String,
    /// „“ = alle Konten.
    pub konten: Vec<Auswahlpunkt>,
    /// „“ = alle, „gemeinsam“, „person:1“.
    pub personen: Vec<Auswahlpunkt>,
    pub kategorien: Vec<Auswahlpunkt>,
    pub kennzahlen: Vec<Auswahlpunkt>,
    pub gruppen: Vec<Auswahlpunkt>,
    /// Zweite Aufteilung im Verlauf („“ = keine).
    pub aufteilungen: Vec<Auswahlpunkt>,
    /// Schritt 8 · S: Schlagwörter für „+ Schlagwort“ (Wert = Name) und „ohne Schlagwort“.
    pub schlagwoerter: Vec<Auswahlpunkt>,
    /// Ist die KI eingeschaltet und bereit?
    pub ki_bereit: bool,
    /// Satz unter der Eingabezeile.
    pub ki_hinweis: String,
    pub beispiele: Vec<String>,
}

/// Kategorien für „+ Kategorie“: bei Ausgaben (und Barabhebungen) nur Ausgabe- und neutrale
/// Kategorien, bei Einnahmen nur Einnahme- und neutrale, bei Überschuss alle, beim Kontostand
/// keine. Ohne Kennzahl alle. „ohne Kategorie“ steht immer am Ende (außer beim Kontostand).
pub fn kategorie_auswahl(
    alle: &[kategorien::Kategorie],
    kennzahl: Option<Kennzahl>,
) -> Vec<Auswahlpunkt> {
    let passt = |richtung: &str| match kennzahl {
        Some(Kennzahl::Ausgaben | Kennzahl::Barabhebungen) => richtung != "einnahme",
        Some(Kennzahl::Einnahmen) => richtung != "ausgabe",
        Some(Kennzahl::Kontostand) => false,
        _ => true,
    };
    if kennzahl == Some(Kennzahl::Kontostand) {
        return Vec::new();
    }
    alle.iter()
        .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG))
        .filter(|k| passt(&k.richtung))
        .map(|k| punkt(abfrage::kategorie_wert(k), k.pfad.clone()))
        .chain(std::iter::once(punkt("ohne", "ohne Kategorie")))
        .collect()
}

fn ansicht(
    kennung: &str,
    titel: &str,
    beschreibung: &str,
    kennzahl: Kennzahl,
    gruppe: Gruppe,
    aendern: impl FnOnce(&mut Abfrage),
) -> FertigeAnsicht {
    let mut abfrage = Abfrage::neu(kennzahl, gruppe);
    aendern(&mut abfrage);
    FertigeAnsicht {
        kennung: kennung.into(),
        titel: titel.into(),
        beschreibung: beschreibung.into(),
        abfrage,
        bericht: None,
        drill: false,
    }
}

/// Die fertigen Ansichten, in dieser Reihenfolge.
pub fn fertige(h: &Haushalt) -> Ergebnis<Vec<FertigeAnsicht>> {
    let alle = kategorien::alle(h)?;
    let vorhanden = |kennung: &str| alle.iter().any(|k| k.kennung.as_deref() == Some(kennung));
    let mut liste = vec![
        // Einstieg der Seite (Entscheidung des Nutzers, 18.12.2026): der Drill-down.
        FertigeAnsicht {
            drill: true,
            ..ansicht(
                "durchsehen",
                "Ausgaben durchsehen",
                "Vom Bereich über Unterbereich und Gegenpartei bis zur einzelnen Buchung; ein Abschnitt der Monate lässt sich wählen.",
                Kennzahl::Ausgaben,
                Gruppe::Kategorie,
                |_| {},
            )
        },
        ansicht(
            "ausgaben_kategorie",
            "Ausgaben nach Kategorie",
            "Wofür das Geld ausgegeben wurde – Kategorien lassen sich in Unterkategorien aufklappen.",
            Kennzahl::Ausgaben,
            Gruppe::Kategorie,
            |_| {},
        ),
        ansicht(
            "einnahmen_ausgaben",
            "Einnahmen und Ausgaben",
            "Je Monat nebeneinander; Umbuchungen zwischen eigenen Konten zählen nicht.",
            Kennzahl::EinnahmenAusgaben,
            Gruppe::Monat,
            |_| {},
        ),
        ansicht(
            "ueberschuss",
            "Überschuss je Monat",
            "Einnahmen minus Ausgaben – was übrig blieb oder fehlte.",
            Kennzahl::Ueberschuss,
            Gruppe::Monat,
            |_| {},
        ),
        ansicht(
            "kontostand",
            "Kontostand im Verlauf",
            "Stand aller Konten am Ende jeder Woche, aus Anfangssaldo und Buchungen.",
            Kennzahl::Kontostand,
            Gruppe::Woche,
            |_| {},
        ),
        ansicht(
            "kategorie_verlauf",
            "Kategorien im Verlauf",
            "Ausgaben je Monat, aufgeteilt nach Kategorie.",
            Kennzahl::Ausgaben,
            Gruppe::Monat,
            |a| a.aufteilung = Some(Gruppe::Kategorie),
        ),
        ansicht(
            "gegenparteien",
            "Größte Gegenparteien",
            "Bei wem das meiste Geld landet.",
            Kennzahl::Ausgaben,
            Gruppe::Gegenpartei,
            |a| a.darstellung = Some(Darstellung::Balken),
        ),
        ansicht(
            "personen",
            "Ausgaben je Person",
            "Nach den Konten der Personen und aufgeteilten Buchungen; gemeinsame Konten als „Gemeinsam“.",
            Kennzahl::Ausgaben,
            Gruppe::Person,
            |_| {},
        ),
        ansicht(
            "schlagwoerter",
            "Ausgaben nach Schlagwort",
            "Was für einen Anlass ausgegeben wurde (Urlaub, Fest, Umbau) – quer zu den Kategorien.",
            Kennzahl::Ausgaben,
            Gruppe::Schlagwort,
            |_| {},
        ),
        ansicht(
            "schlagwoerter_vergleich",
            "Schlagwörter im Vergleich",
            "Ausgaben je Monat, eine Reihe je Schlagwort nebeneinander.",
            Kennzahl::Ausgaben,
            Gruppe::Monat,
            |a| a.aufteilung = Some(Gruppe::Schlagwort),
        ),
        ansicht(
            "barabhebungen",
            "Barabhebungen",
            "Bargeld vom Konto geholt, je Monat.",
            Kennzahl::Barabhebungen,
            Gruppe::Monat,
            |_| {},
        ),
    ];
    let fest: Vec<String> = ["abos", "versicherungen"]
        .into_iter()
        .filter(|k| vorhanden(k))
        .map(String::from)
        .collect();
    if !fest.is_empty() {
        liste.push(ansicht(
            "abos_versicherungen",
            "Abos und Versicherungen",
            "Regelmäßige Kosten nach Unterkategorie.",
            Kennzahl::Ausgaben,
            Gruppe::Unterkategorie,
            |a| a.kategorien = fest,
        ));
    }
    Ok(liste)
}

fn punkt(wert: impl Into<String>, text: impl Into<String>) -> Auswahlpunkt {
    Auswahlpunkt {
        wert: wert.into(),
        text: text.into(),
    }
}

/// Zeiträume für die Kopfleiste: die festen, dazu jedes Jahr mit Buchungen.
pub fn zeitraeume(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<Auswahlpunkt>> {
    let mut liste: Vec<Auswahlpunkt> = abfrage::ZEITRAEUME
        .iter()
        .map(|(k, _)| punkt(*k, abfrage::zeitraum_text(k, heute)))
        .collect();
    let mut stmt = h
        .conn
        .prepare("SELECT DISTINCT substr(datum, 1, 4) FROM umsatz ORDER BY 1 DESC")?;
    let jahre: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for j in jahre {
        let jahr: i32 = j.parse().unwrap_or_default();
        if jahr != heute.year() && jahr != heute.year() - 1 && jahr > 1900 {
            liste.push(punkt(j.clone(), j));
        }
    }
    Ok(liste)
}

pub fn seite(h: &Haushalt, heute: Tag) -> Ergebnis<AuswertungSeite> {
    let mut konten = vec![punkt("", "Alle Konten")];
    let mut stmt = h
        .conn
        .prepare("SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    for k in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, name) = k?;
        konten.push(punkt(id.to_string(), name));
    }
    let mut personen = vec![punkt("", "Alle Personen")];
    let mut stmt = h.conn.prepare("SELECT id, name FROM person ORDER BY id")?;
    for p in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, name) = p?;
        personen.push(punkt(format!("person:{id}"), name));
    }
    if personen.len() > 1 {
        personen.push(punkt("gemeinsam", "Gemeinsam"));
    }
    let kategorien = kategorie_auswahl(&kategorien::alle(h)?, None);
    let ki_bereit = crate::ki::erklaeren::bereit(h)?;
    // Schritt 10 · R: Berichte stehen am Ende der fertigen Ansichten.
    let mut ansichten = fertige(h)?;
    for (kennung, titel, beschreibung, art) in crate::berichte::ansichten(h, heute)? {
        ansichten.push(FertigeAnsicht {
            kennung,
            titel,
            beschreibung,
            abfrage: Abfrage::neu(Kennzahl::Ueberschuss, Gruppe::Monat),
            bericht: Some(art),
            drill: false,
        });
    }
    Ok(AuswertungSeite {
        ansichten,
        gespeichert: start::gespeicherte(h)?,
        zeitraeume: zeitraeume(h, heute)?,
        standard_zeitraum: abfrage::STANDARD_ZEITRAUM.into(),
        konten,
        personen,
        kategorien,
        kennzahlen: Kennzahl::ALLE
            .iter()
            .map(|k| punkt(k.kennung(), k.text()))
            .collect(),
        gruppen: Gruppe::ALLE
            .iter()
            .map(|g| punkt(g.kennung(), g.text()))
            .collect(),
        aufteilungen: vec![
            punkt("", "ohne zweite Aufteilung"),
            punkt("kategorie", "dazu nach Kategorie"),
            punkt("konto", "dazu nach Konto"),
            punkt("person", "dazu nach Person"),
            punkt("schlagwort", "dazu nach Schlagwort"),
        ],
        schlagwoerter: crate::schlagwoerter::alle(h)?
            .into_iter()
            .map(|s| punkt(s.name.clone(), s.name))
            .chain(std::iter::once(punkt("ohne", "ohne Schlagwort")))
            .collect(),
        ki_bereit,
        ki_hinweis: if ki_bereit {
            "Die KI übersetzt die Frage nur in Filter; gerechnet wird im Programm.".into()
        } else {
            "Die KI ist aus – erkannt werden einfache Stichworte wie Kategorie, Zeitraum und „je Monat“.".into()
        },
        beispiele: vec![
            "Tanken 2026 je Monat".into(),
            "Lebensmittel letzte 3 Monate je Woche".into(),
            "Ausgaben von Lena nach Kategorie".into(),
            "Wo geben wir am meisten aus?".into(),
        ],
    })
}
