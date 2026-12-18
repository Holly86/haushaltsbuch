//! Schritt 10 · B2a: **Drill-down** – Ausgaben (oder Einnahmen) Ebene für Ebene durchsehen:
//! Bereich (Hauptkategorie) → Unterbereich (Unterkategorie) → Gegenpartei → Buchungen.
//! Darüber die Monate des Zeitraums; ein gewählter Abschnitt der Monate filtert alles darunter.
//!
//! Eine Wahrheit je Zahl:
//! - Die Posten kommen aus derselben Auswahl wie jede Auswertung (`rechnen::auswaehlen`, also
//!   `kategorien::summen`): Umbuchungen nie, aufgeteilte Umsätze über ihre Teile, verbundene
//!   Gutschriften senken die Ausgaben ihres Kaufs (netto).
//! - Jeder Wert entsteht an derselben Stelle wie die Werte der Diagramme (`rechnen::wert_fuer`)
//!   und trägt denselben Kennzahl-Namen wie dort und in Geld › Buchungen.
//! - Die Zeilen einer Ebene ergeben **genau** ihre Summe: gerechnet wird in Cent, jede Buchung
//!   steht in genau einer Zeile; viele kleine Gegenparteien stehen zusammen als „Übrige (n)“.
//! - Breiten, Höhen und Marken sind fertige Promille-Werte; die Oberfläche trägt nur auf.

use super::abfrage::{self, Abfrage, Geprueft, Gruppe, Kennzahl};
use super::buchungen::zeilen_aus;
use super::rechnen::{self, Eintrag, Hinweis, Kontext, Sicht, Wert};
use crate::datum::{self, Tag};
use crate::kategorien::liste::{Auswahlpunkt, BuchungZeile};
use crate::plan::kalender::Monat;
use crate::rechnen::Kennzahl as KennzahlAnzeige;
use crate::{Ergebnis, Fehler, Haushalt};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// So viele Gegenparteien stehen einzeln da; der Rest heißt „Übrige (n)“ und lässt sich aufklappen.
pub const GEGENPARTEIEN_HOECHSTENS: usize = 12;
/// So viele Buchungen zeigt die letzte Ebene höchstens (die Summe gilt immer für alle).
pub const BUCHUNGEN_HOECHSTENS: usize = 300;

/// Letztes Glied eines Pfads: die Buchungen des Knotens zeigen, ohne tiefer aufzuteilen.
pub const GLIED_BUCHUNGEN: &str = "buchungen";

/// Was die Oberfläche fragt. Leere Felder heißen „alle“ bzw. „ganzer Zeitraum“.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrillAnfrage {
    /// „ausgaben“ (Standard) oder „einnahmen“.
    pub kennzahl: String,
    /// Zeitraum der Kopfleiste, wie in [`Abfrage::zeitraum`].
    pub zeitraum: String,
    pub konto: Option<i64>,
    pub person: String,
    /// Der Weg hinein: „kategorie:7“, „unterkategorie:12“, „gegenpartei:…“, am Ende evtl.
    /// „buchungen“.
    pub pfad: Vec<String>,
    /// Gewählte Monate („2026-03“), beide eingeschlossen. Leer = der ganze Zeitraum.
    pub von: String,
    pub bis: String,
    /// „“ (kein Vergleich), „vorjahr“ oder „durchschnitt“.
    pub vergleich: String,
    /// Alle Gegenparteien einzeln zeigen statt „Übrige (n)“.
    pub alle: bool,
}

impl DrillAnfrage {
    /// Name der Anfrage – die Vorschau sucht damit vorbereitete Ergebnisse
    /// (dieselbe Form baut `app/src/vorschau/auswertung.ts`).
    pub fn schluessel(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.kennzahl,
            self.zeitraum,
            self.konto.map(|k| k.to_string()).unwrap_or_default(),
            self.person,
            self.pfad.join("/"),
            self.von,
            self.bis,
            self.vergleich,
            if self.alle { "alle" } else { "" }
        )
    }
}

/// Ein Glied der Brotkrumen-Zeile.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Krume {
    pub text: String,
    /// Der Pfad bis hierher (zum Zurückspringen).
    pub pfad: Vec<String>,
}

/// Vergleichswert an einem Monat oder einer Zeile.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct DrillVergleich {
    /// Kurz neben dem Wert: „+12 %“, „−4 %“, „neu“.
    pub text: String,
    /// Ausgeschrieben für Kurzinfo und Vorleser: „12 % mehr als im Vorjahr (−210,00 €)“.
    pub titel: String,
    /// Der Vergleichswert selbst (Vorjahr bzw. Durchschnitt), mit Rechenweg.
    pub wert: Option<KennzahlAnzeige>,
    /// Die Differenz mit Rechenweg (nur Vorjahr).
    pub differenz: Option<KennzahlAnzeige>,
    /// Lage der Marke auf dem Balken in Promille der Skala; `None` = keine Marke.
    pub marke: Option<u32>,
}

/// Ein Monat im Diagramm „Je Monat“.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct DrillMonat {
    /// „2026-03“
    pub monat: String,
    /// „März“ bzw. „März 26“
    pub kurz: String,
    /// „März 2026“
    pub text: String,
    pub wert: KennzahlAnzeige,
    /// Höhe der Säule in Promille der Skala.
    pub hoehe: u32,
    pub anzahl_text: String,
    /// Liegt der Monat im gewählten Abschnitt?
    pub gewaehlt: bool,
    /// Der Monat läuft noch (schraffiert).
    pub laeuft: bool,
    pub vorlaeufig: bool,
    pub vergleich: Option<DrillVergleich>,
}

/// Eine Zeile der Aufteilung.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct DrillZeile {
    /// Glied für den Pfad („kategorie:7“ …); bei „Übrige“: „uebrige“.
    pub schluessel: String,
    pub text: String,
    pub wert: KennzahlAnzeige,
    /// Länge des Balkens in Promille der Skala.
    pub breite: u32,
    /// „23 %“ – Anteil an der Summe der Ebene.
    pub anteil: Option<String>,
    pub anzahl_text: String,
    pub vorlaeufig: bool,
    pub vergleich: Option<DrillVergleich>,
    /// Führt ein Klick tiefer hinein? (Bei „Übrige“: klappt die Liste auf.)
    pub tiefer: bool,
    /// Zusammengefasste Zeile „Übrige (n)“.
    pub rest: bool,
    /// Was das Aktionsmenü anbietet: „buchungen“, „budget“, „regel“, „erklaeren“.
    pub aktionen: Vec<String>,
    /// Für „Budget festlegen“: die Kategorie der Zeile.
    pub kategorie_id: Option<i64>,
    /// Für „Regel anlegen“: die Gegenpartei im Wortlaut und eine Buchung von ihr als Vorlage.
    pub gegenpartei: Option<String>,
    pub beispiel_buchung: Option<i64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct DrillErgebnis {
    /// Die Anfrage, wie sie verstanden wurde (z. B. ohne Abschnitt, wenn er den ganzen Zeitraum meint).
    pub anfrage: DrillAnfrage,
    pub schluessel: String,
    /// „Ausgaben“, „Mobilität“, „Tankstelle Nord“
    pub titel: String,
    /// „Januar bis November 2026 · 214 Buchungen“
    pub untertitel: String,
    /// „bereich“, „unterbereich“, „gegenpartei“ oder „buchungen“ – was die Zeilen sind.
    pub ebene: String,
    /// Beschriftung der Ebene: „Bereiche“, „Unterbereiche“, „Gegenparteien“, „Buchungen“.
    pub ebene_text: String,
    pub krumen: Vec<Krume>,
    /// Summe des Knotens im gewählten Abschnitt.
    pub summe: KennzahlAnzeige,
    /// Vergleich der Summe mit dem Vorjahr (nur mit „vorjahr“ und Daten).
    pub summe_vergleich: Option<DrillVergleich>,
    /// Der gewählte Abschnitt als genauer Zeitraum („2026-03-01..2026-05-31“).
    pub zeitraum_genau: String,
    /// So viele Buchungen zählen im Abschnitt.
    pub anzahl_text: String,
    pub vorlaeufig: bool,
    /// Der Satz zu „vorläufig“ (Kurzinfo am Zeichen).
    pub vorlaeufig_text: Option<String>,
    pub monate: Vec<DrillMonat>,
    /// Ist ein Abschnitt der Monate gewählt (nicht der ganze Zeitraum)?
    pub abschnitt: bool,
    /// „März bis Mai 2026“ – der gewählte Abschnitt bzw. der ganze Zeitraum.
    pub abschnitt_text: String,
    pub zeilen: Vec<DrillZeile>,
    pub buchungen: Vec<BuchungZeile>,
    /// „Gezeigt werden die neuesten 300 von 412 Buchungen; die Summe gilt für alle.“
    pub buchungen_hinweis: Option<String>,
    /// Mögliche Vergleiche auf dieser Ebene (Wert „“ = ohne).
    pub vergleiche: Vec<Auswahlpunkt>,
    /// Satz zum gewählten Vergleich (Legende oder warum es keinen gibt).
    pub vergleich_text: Option<String>,
    pub hinweise: Vec<Hinweis>,
    /// Satz, wenn es im Abschnitt nichts gibt.
    pub leer: Option<String>,
    /// Lässt sich der Haushalt ändern (Budget, Regel)?
    pub nur_lesen: bool,
}

// ── Der Knoten ──────────────────────────────────────────────────────────────

/// Der aufgelöste Pfad: was davon in der Abfrage steckt und was hier gefiltert wird.
struct Knoten {
    /// Kategorie für den Filter der Abfrage („id:7“, „ohne“).
    kategorie: Option<String>,
    /// Genau diese Kategorie, ohne ihre Unterkategorien („ohne Unterkategorie“).
    genau: Option<i64>,
    haupt: Option<i64>,
    unter: Option<i64>,
    gegenpartei: Option<String>,
    buchungen: bool,
    /// Glieder, die den Kennzahl-Namen zusätzlich einengen (nicht in der Abfrage enthalten).
    zusatz: Vec<String>,
}

fn knoten(pfad: &[String]) -> Ergebnis<Knoten> {
    let falsch = || Fehler::Ungueltig("Diesen Weg gibt es in der Auswertung nicht.".into());
    let mut k = Knoten {
        kategorie: None,
        genau: None,
        haupt: None,
        unter: None,
        gegenpartei: None,
        buchungen: false,
        zusatz: Vec::new(),
    };
    for (i, glied) in pfad.iter().enumerate() {
        if k.buchungen {
            return Err(falsch());
        }
        let (art, wert) = glied.split_once(':').unwrap_or((glied.as_str(), ""));
        match art {
            "kategorie" if i == 0 => {
                if wert == "ohne" {
                    k.kategorie = Some("ohne".into());
                } else {
                    let id: i64 = wert.parse().map_err(|_| falsch())?;
                    k.haupt = Some(id);
                    k.kategorie = Some(format!("id:{id}"));
                }
            }
            "unterkategorie" if i == 1 && k.haupt.is_some() => {
                let id: i64 = wert.parse().map_err(|_| falsch())?;
                if Some(id) == k.haupt {
                    k.genau = Some(id);
                    k.zusatz.push(glied.clone());
                } else {
                    k.kategorie = Some(format!("id:{id}"));
                }
                k.unter = Some(id);
            }
            "gegenpartei" if k.gegenpartei.is_none() => {
                k.gegenpartei = Some(glied.clone());
                k.zusatz.push(glied.clone());
            }
            GLIED_BUCHUNGEN if wert.is_empty() => k.buchungen = true,
            _ => return Err(falsch()),
        }
    }
    Ok(k)
}

fn kennzahl(text: &str) -> Ergebnis<Kennzahl> {
    match text {
        "" | "ausgaben" => Ok(Kennzahl::Ausgaben),
        "einnahmen" => Ok(Kennzahl::Einnahmen),
        _ => Err(Fehler::Ungueltig(
            "Durchsehen lassen sich Ausgaben oder Einnahmen.".into(),
        )),
    }
}

/// Größe für Balken und Säulen: Ausgaben als Zahl über null (eine Erstattung senkt sie).
fn groesse(kz: Kennzahl, cent: i64) -> i64 {
    if kz == Kennzahl::Ausgaben {
        -cent
    } else {
        cent
    }
}

fn promille(teil: i64, ganzes: i64) -> u32 {
    if ganzes <= 0 || teil <= 0 {
        return 0;
    }
    ((teil.min(ganzes) * 1000 + ganzes / 2) / ganzes) as u32
}

/// „Januar bis März 2026“, „März 2026“, „November 2025 bis Februar 2026“.
fn monate_text(von: Monat, bis: Monat) -> String {
    if von == bis {
        von.titel()
    } else if von.jahr == bis.jahr {
        format!("{} bis {}", von.name(), bis.titel())
    } else {
        format!("{} bis {}", von.titel(), bis.titel())
    }
}

/// Veränderung in ganzen Prozent des Vergleichswerts, kaufmännisch gerundet: „+12 %“, „−4 %“,
/// „±0 %“. Ohne Vergleichswert (0) gibt es kein Verhältnis.
pub(crate) fn veraenderung_text(jetzt: i64, vorher: i64) -> Option<String> {
    if vorher <= 0 {
        return None;
    }
    let diff = jetzt - vorher;
    let prozent = (diff.abs() * 200 + vorher) / (vorher * 2);
    Some(if prozent == 0 {
        "±0 %".into()
    } else if diff > 0 {
        format!("+{prozent} %")
    } else {
        format!("−{prozent} %")
    })
}

struct Lage<'a> {
    ctx: &'a Kontext,
    heute: Tag,
    knoten: &'a Knoten,
}

impl Lage<'_> {
    fn passt(&self, e: &Eintrag) -> bool {
        !e.kopie
            && self.knoten.genau.is_none_or(|g| e.kategorie_id == Some(g))
            && self
                .knoten
                .gegenpartei
                .as_ref()
                .is_none_or(|g| &rechnen::gegenpartei_schluessel(e) == g)
    }

    /// Ein Wert des Knotens, weiter eingeengt um `mehr`.
    fn wert(
        &self,
        g: &Geprueft,
        eintraege: &[&Eintrag],
        mehr: &[&str],
        titel: String,
        sicht: Sicht,
    ) -> Wert {
        let mut schluessel: Vec<&str> = self.knoten.zusatz.iter().map(String::as_str).collect();
        schluessel.extend_from_slice(mehr);
        rechnen::wert_fuer(
            g,
            self.ctx,
            self.heute,
            eintraege,
            &schluessel,
            titel,
            sicht,
        )
    }
}

fn abfrage_fuer(a: &DrillAnfrage, kz: Kennzahl, k: &Knoten, zeitraum: &str) -> Abfrage {
    let mut abfrage = Abfrage::neu(kz, Gruppe::Monat);
    abfrage.zeitraum = zeitraum.to_string();
    abfrage.konto = a.konto;
    abfrage.person = a.person.clone();
    abfrage.kategorien = k.kategorie.iter().cloned().collect();
    abfrage
}

/// Name einer Gegenpartei im Wortlaut der Buchungen.
fn gegenpartei_text(eintraege: &[&Eintrag], schluessel: &str) -> String {
    eintraege
        .iter()
        .find(|e| rechnen::gegenpartei_schluessel(e) == schluessel)
        .map(|e| e.gegenpartei.clone())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "ohne Gegenpartei".into())
}

/// Titel des Knotens und die Brotkrumen.
fn krumen(a: &DrillAnfrage, kz: Kennzahl, ctx: &Kontext, alle: &[&Eintrag]) -> Vec<Krume> {
    let mut liste = vec![Krume {
        text: format!("Alle {}", kz.text()),
        pfad: Vec::new(),
    }];
    for (i, glied) in a.pfad.iter().enumerate() {
        let (art, wert) = glied.split_once(':').unwrap_or((glied.as_str(), ""));
        let text = match art {
            "kategorie" if wert == "ohne" => "ohne Kategorie".to_string(),
            "kategorie" => ctx
                .kategorie(wert.parse().unwrap_or_default())
                .map(|k| k.name.clone())
                .unwrap_or_default(),
            "unterkategorie" if i > 0 && a.pfad[0] == format!("kategorie:{wert}") => {
                "ohne Unterkategorie".to_string()
            }
            "unterkategorie" => ctx
                .kategorie(wert.parse().unwrap_or_default())
                .map(|k| k.name.clone())
                .unwrap_or_default(),
            "gegenpartei" => gegenpartei_text(alle, glied),
            _ => "Buchungen".to_string(),
        };
        liste.push(Krume {
            text,
            pfad: a.pfad[..=i].to_vec(),
        });
    }
    liste
}

/// Die Zeilen der nächsten Ebene: (Glied, Text, Posten), größte zuerst; „ohne …“ am Ende.
type Gruppen<'a> = Vec<(String, String, Vec<&'a Eintrag>)>;

fn gruppieren<'a>(
    eintraege: &[&'a Eintrag],
    kz: Kennzahl,
    schluessel: impl Fn(&Eintrag) -> String,
    text: impl Fn(&str) -> String,
) -> Gruppen<'a> {
    let mut gruppen: Gruppen = Vec::new();
    for e in eintraege {
        let s = schluessel(e);
        match gruppen.iter_mut().find(|g| g.0 == s) {
            Some(g) => g.2.push(e),
            None => gruppen.push((s.clone(), text(&s), vec![e])),
        }
    }
    let summe = |g: &Vec<&Eintrag>| groesse(kz, g.iter().map(|e| e.betrag.als_cent()).sum());
    let rest = |s: &str| s.ends_with(":ohne") || s == "gegenpartei:";
    gruppen.sort_by(|x, y| {
        rest(&x.0)
            .cmp(&rest(&y.0))
            .then(summe(&y.2).cmp(&summe(&x.2)))
            .then(x.1.cmp(&y.1))
    });
    gruppen
}

/// Welche Ebene unter dem Knoten liegt.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ebene {
    Bereich,
    Unterbereich,
    Gegenpartei,
    Buchungen,
}

impl Ebene {
    fn kennung(self) -> &'static str {
        match self {
            Ebene::Bereich => "bereich",
            Ebene::Unterbereich => "unterbereich",
            Ebene::Gegenpartei => "gegenpartei",
            Ebene::Buchungen => "buchungen",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Ebene::Bereich => "Bereiche",
            Ebene::Unterbereich => "Unterbereiche",
            Ebene::Gegenpartei => "Gegenparteien",
            Ebene::Buchungen => "Buchungen",
        }
    }
}

fn ebene_fuer(k: &Knoten, ctx: &Kontext, eintraege: &[&Eintrag]) -> Ebene {
    if k.buchungen || k.gegenpartei.is_some() {
        return Ebene::Buchungen;
    }
    if k.unter.is_some() || k.kategorie.as_deref() == Some("ohne") {
        return Ebene::Gegenpartei;
    }
    match k.haupt {
        None => Ebene::Bereich,
        // Eine Hauptkategorie ohne Unterkategorien führt gleich zu den Gegenparteien.
        Some(h) => {
            let hat_unter = ctx.kategorien.iter().any(|x| x.eltern_id == Some(h))
                || eintraege.iter().any(|e| e.kategorie_id != Some(h));
            if hat_unter {
                Ebene::Unterbereich
            } else {
                Ebene::Gegenpartei
            }
        }
    }
}

/// Die Monate eines Abschnitts („2026-03“ bis „2026-05“) als Zeitraum der Abfrage, auf die Spanne
/// der Kopfleiste begrenzt. `None`: kein Abschnitt oder er meint ohnehin alles.
fn abschnitt(a: &DrillAnfrage, g: &Geprueft, monate: &[Monat]) -> Ergebnis<Option<(Monat, Monat)>> {
    if a.von.is_empty() && a.bis.is_empty() {
        return Ok(None);
    }
    let lesen = |t: &str| {
        Monat::lesen(t)
            .ok_or_else(|| Fehler::Ungueltig("Bitte Monate in der Form 2026-03 angeben.".into()))
    };
    let (mut von, mut bis) = (
        lesen(if a.von.is_empty() { &a.bis } else { &a.von })?,
        lesen(if a.bis.is_empty() { &a.von } else { &a.bis })?,
    );
    if bis < von {
        std::mem::swap(&mut von, &mut bis);
    }
    let (Some(erster), Some(letzter)) = (monate.first().copied(), monate.last().copied()) else {
        return Ok(None);
    };
    if bis < erster || von > letzter {
        return Err(Fehler::Ungueltig(format!(
            "{} liegt nicht im Zeitraum {}.",
            monate_text(von, bis),
            g.spanne.text
        )));
    }
    let (von, bis) = (von.max(erster), bis.min(letzter));
    Ok((von != erster || bis != letzter).then_some((von, bis)))
}

fn je_monat<'a>(liste: &[&'a Eintrag], m: Monat) -> Vec<&'a Eintrag> {
    liste
        .iter()
        .copied()
        .filter(|e| Monat::von(e.datum) == m)
        .collect()
}

/// Rechnet eine Ebene des Drill-downs.
pub fn drill(h: &Haushalt, heute: Tag, anfrage: &DrillAnfrage) -> Ergebnis<DrillErgebnis> {
    let kz = kennzahl(&anfrage.kennzahl)?;
    let k = knoten(&anfrage.pfad)?;
    let mut a = anfrage.clone();
    a.kennzahl = kz.kennung().to_string();
    if !matches!(a.vergleich.as_str(), "" | "vorjahr" | "durchschnitt") {
        return Err(Fehler::Ungueltig(
            "Vergleichen lässt sich mit dem Vorjahr oder dem Durchschnitt.".into(),
        ));
    }

    // Der ganze Zeitraum je Monat: derselbe Weg wie „Ausgaben je Monat“ mit Kategoriefilter.
    let (ganz, eintraege_ganz) =
        rechnen::berechnen(h, heute, &abfrage_fuer(&a, kz, &k, &anfrage.zeitraum))?;
    a.zeitraum = ganz.abfrage.zeitraum.clone();
    let g = abfrage::pruefen(h, heute, &ganz.abfrage)?;
    let ctx = Kontext::laden(h)?;
    let lage = Lage {
        ctx: &ctx,
        heute,
        knoten: &k,
    };
    let im_knoten: Vec<&Eintrag> = eintraege_ganz.iter().filter(|e| lage.passt(e)).collect();

    let spalten: Vec<Monat> = ganz
        .spalten
        .iter()
        .filter_map(|s| s.schluessel.strip_prefix("monat:").and_then(Monat::lesen))
        .collect();
    let gewaehlt = abschnitt(&a, &g, &spalten)?;
    match gewaehlt {
        Some((von, bis)) => {
            a.von = von.text();
            a.bis = bis.text();
        }
        None => {
            a.von.clear();
            a.bis.clear();
        }
    }
    // Die Auswahl darunter: der Abschnitt als eigener Zeitraum (Namen wie in Geld › Buchungen).
    let g_teil = match gewaehlt {
        Some((von, bis)) => {
            let von = von.erster().max(g.spanne.von);
            let bis = bis.letzter().min(g.spanne.bis);
            let zeitraum = format!("{}..{}", datum::iso(von), datum::iso(bis));
            abfrage::pruefen(h, heute, &abfrage_fuer(&a, kz, &k, &zeitraum))?
        }
        None => g.clone(),
    };
    let im_teil: Vec<&Eintrag> = im_knoten
        .iter()
        .copied()
        .filter(|e| e.datum >= g_teil.spanne.von && e.datum <= g_teil.spanne.bis)
        .collect();

    let ebene = ebene_fuer(&k, &ctx, &im_knoten);
    let krumen = krumen(&a, kz, &ctx, &im_knoten);
    let titel_knoten = if a.pfad.is_empty() {
        kz.text().to_string()
    } else {
        krumen
            .iter()
            .rev()
            .find(|c| c.pfad.last().map(String::as_str) != Some(GLIED_BUCHUNGEN))
            .map(|c| c.text.clone())
            .unwrap_or_default()
    };
    let abschnitt_text = match (gewaehlt, spalten.first(), spalten.last()) {
        (Some((von, bis)), _, _) => monate_text(von, bis),
        (None, Some(von), Some(bis)) => monate_text(*von, *bis),
        _ => g.spanne.text.clone(),
    };

    // Vergleich: Vorjahr auf jeder Ebene mit Zeilen, Durchschnitt nur bei den Bereichen.
    let mut vergleiche = vec![Auswahlpunkt {
        wert: String::new(),
        text: "ohne Vergleich".into(),
    }];
    vergleiche.push(Auswahlpunkt {
        wert: "vorjahr".into(),
        text: "Vorjahr".into(),
    });
    if ebene == Ebene::Bereich && kz == Kennzahl::Ausgaben {
        vergleiche.push(Auswahlpunkt {
            wert: "durchschnitt".into(),
            text: "Durchschnittshaushalt".into(),
        });
    }
    if !vergleiche.iter().any(|v| v.wert == a.vergleich) {
        a.vergleich.clear();
    }
    let mut vergleich_text = None;

    let (_, beginn) = rechnen::konten_und_beginn(&g, &ctx);
    // Vorjahr des ganzen Zeitraums (Marken an den Monaten) und des Abschnitts (Zeilen).
    let mut vj_ganz: Vec<Eintrag> = Vec::new();
    let mut vj_teil: Vec<Eintrag> = Vec::new();
    let g_vj = rechnen::im_vorjahr(&g);
    let g_teil_vj = rechnen::im_vorjahr(&g_teil);
    let mut vorjahr_da = false;
    let vollstaendig = |von: Tag| beginn.is_none_or(|b| b < von);
    if a.vergleich == "vorjahr" {
        vj_ganz = rechnen::auswaehlen(h, &g_vj, &ctx)?.eintraege;
        vj_ganz.retain(|e| lage.passt(e));
        vj_teil = vj_ganz
            .iter()
            .filter(|e| e.datum >= g_teil_vj.spanne.von && e.datum <= g_teil_vj.spanne.bis)
            .cloned()
            .collect();
        // Verglichen wird nur mit einem **vollständigen** Vorjahr: Die Daten (Tag nach dem
        // Anfangssaldo) müssen vor dessen erstem Tag beginnen – sonst stünde ein halbes Jahr gegen
        // ein ganzes.
        vorjahr_da = vollstaendig(g_teil_vj.spanne.von);
        let teilweise = spalten.iter().any(|m| vollstaendig(m.plus(-12).erster()));
        vergleich_text = Some(match (vorjahr_da, beginn) {
            (true, _) => format!(
                "Verglichen mit {} – der rote Strich zeigt den Wert des Vorjahrs.",
                g_teil_vj.spanne.text
            ),
            (false, Some(b)) if b < g_teil_vj.spanne.bis => format!(
                "Für {} wäre das Vorjahr unvollständig: Die Konten beginnen mit dem Anfangssaldo vom {}.{}",
                g_teil_vj.spanne.text,
                datum::anzeigen(b),
                if teilweise {
                    " Monate mit vollständigem Vorjahr tragen den roten Strich; ein Abschnitt aus solchen Monaten lässt sich vergleichen."
                } else {
                    ""
                }
            ),
            (false, Some(b)) => format!(
                "Für {} gibt es keine Daten: Die Konten beginnen mit dem Anfangssaldo vom {}.",
                g_teil_vj.spanne.text,
                datum::anzeigen(b)
            ),
            (false, None) => format!("Für {} gibt es keine Daten.", g_teil_vj.spanne.text),
        });
    }
    let vergleich_vorjahr =
        |jetzt: &Wert, vj: &[&Eintrag], g_vj: &Geprueft, mehr: &[&str], skala: i64| {
            let mut w = lage.wert(
                g_vj,
                vj,
                mehr,
                format!("Vorjahr · {}", jetzt.kennzahl.titel),
                Sicht::Gegenpartei,
            );
            w.kennzahl.titel = format!("Vorjahr · {}", jetzt.kennzahl.titel);
            let differenz = rechnen::differenz(jetzt, &w);
            let (hj, hv) = (
                groesse(kz, jetzt.kennzahl.betrag.cent),
                groesse(kz, w.kennzahl.betrag.cent),
            );
            let text = if vj.is_empty() {
                "neu".to_string()
            } else {
                veraenderung_text(hj, hv).unwrap_or_else(|| "–".into())
            };
            let titel = if vj.is_empty() {
                format!("Im Vorjahr ({}) nichts.", g_vj.spanne.text)
            } else {
                format!(
                    "Vorjahr ({}): {} · Differenz {}",
                    g_vj.spanne.text, w.kennzahl.betrag.text, differenz.betrag.text
                )
            };
            DrillVergleich {
                text,
                titel,
                marke: (hv > 0).then(|| promille(hv, skala)),
                wert: Some(w.kennzahl),
                differenz: Some(differenz),
            }
        };

    // ── Monate ──
    let vj_ganz_ref: Vec<&Eintrag> = vj_ganz.iter().collect();
    let mut monat_werte: Vec<(Monat, Wert, Vec<&Eintrag>)> = Vec::new();
    for m in &spalten {
        let teil = je_monat(&im_knoten, *m);
        let w = lage.wert(
            &g,
            &teil,
            &[&format!("monat:{}", m.text())],
            if a.pfad.is_empty() {
                format!("{} · {}", m.titel(), kz.text())
            } else {
                format!("{} · {} · {}", m.titel(), titel_knoten, kz.text())
            },
            Sicht::Kategorie,
        );
        // Vorjahreswerte nur für Monate mit vollständigem Vorjahr.
        let vj = if vollstaendig(m.plus(-12).erster()) {
            je_monat(&vj_ganz_ref, m.plus(-12))
        } else {
            Vec::new()
        };
        monat_werte.push((*m, w, vj));
    }
    let monat_max = monat_werte
        .iter()
        .map(|(_, w, vj)| {
            let v: i64 = vj.iter().map(|e| e.betrag.als_cent()).sum();
            groesse(kz, w.kennzahl.betrag.cent).max(groesse(kz, v))
        })
        .max()
        .unwrap_or(0);
    let monate: Vec<DrillMonat> = monat_werte
        .iter()
        .map(|(m, w, vj)| {
            let kurz = ganz
                .spalten
                .iter()
                .find(|s| s.schluessel == format!("monat:{}", m.text()))
                .map(|s| s.kurz.clone())
                .unwrap_or_default();
            DrillMonat {
                monat: m.text(),
                kurz,
                text: m.titel(),
                hoehe: promille(groesse(kz, w.kennzahl.betrag.cent), monat_max),
                anzahl_text: w.anzahl_text.clone(),
                gewaehlt: gewaehlt.is_none_or(|(von, bis)| *m >= von && *m <= bis),
                laeuft: m.letzter() > heute && m.erster() <= heute,
                vorlaeufig: w.vorlaeufig,
                vergleich: (a.vergleich == "vorjahr" && vollstaendig(m.plus(-12).erster())).then(
                    || {
                        let mut g_m = g_vj.clone();
                        g_m.spanne.text = m.plus(-12).titel();
                        vergleich_vorjahr(
                            w,
                            vj,
                            &g_m,
                            &[&format!("monat:{}", m.plus(-12).text())],
                            monat_max,
                        )
                    },
                ),
                wert: w.kennzahl.clone(),
            }
        })
        .collect();

    // ── Summe des Knotens im Abschnitt ──
    let sicht_summe = match ebene {
        Ebene::Bereich => Sicht::Kategorie,
        Ebene::Unterbereich => Sicht::Unterkategorie,
        _ => Sicht::Gegenpartei,
    };
    let summe = lage.wert(
        &g_teil,
        &im_teil,
        &[],
        if a.pfad.is_empty() {
            format!("{} · {}", kz.text(), abschnitt_text)
        } else {
            format!("{} · {} · {}", titel_knoten, abschnitt_text, kz.text())
        },
        sicht_summe,
    );
    let gesamt = groesse(kz, summe.kennzahl.betrag.cent);
    let summe_vergleich = vorjahr_da.then(|| {
        let alle_vj: Vec<&Eintrag> = vj_teil.iter().collect();
        let skala = gesamt.max(groesse(
            kz,
            alle_vj.iter().map(|e| e.betrag.als_cent()).sum(),
        ));
        vergleich_vorjahr(&summe, &alle_vj, &g_teil_vj, &[], skala)
    });

    // ── Durchschnittshaushalt (nur Bereiche) ──
    let mut durchschnitt: Option<(
        crate::vergleich::VergleichAnsicht,
        crate::vergleich::Zuordnungen,
    )> = None;
    if a.vergleich == "durchschnitt" {
        let v = crate::vergleich::ansicht(h, heute)?;
        vergleich_text = Some(match (&v.frage, &v.leer) {
            (Some(_), _) => "Für den Vergleich fehlt die Zahl der Personen im Haushalt – sie lässt sich unter „Vergleich mit Durchschnitt …“ angeben.".to_string(),
            (None, Some(leer)) => leer.clone(),
            (None, None) => format!(
                "Verglichen wird je Bereich der Statistik: eigene Ausgaben je Monat ({}) gegen {}. Kein Ratschlag – nur eine Einordnung.",
                v.zeitraum, v.vergleichsgruppe
            ),
        });
        if v.frage.is_none() && v.leer.is_none() {
            durchschnitt = Some((v, crate::vergleich::Zuordnungen::lesen(h)?));
        }
    }

    // ── Zeilen ──
    let nur_lesen = h.ist_nur_lesend();
    let mut zeilen: Vec<DrillZeile> = Vec::new();
    let mut buchungen = Vec::new();
    let mut buchungen_hinweis = None;
    let vj_teil_ref: Vec<&Eintrag> = vj_teil.iter().collect();
    if ebene == Ebene::Buchungen {
        let mut treffer = im_teil.clone();
        treffer.sort_by(|x, y| y.datum.cmp(&x.datum).then(y.umsatz_id.cmp(&x.umsatz_id)));
        let alle = treffer.len();
        treffer.truncate(BUCHUNGEN_HOECHSTENS);
        buchungen = zeilen_aus(h, &treffer)?;
        buchungen_hinweis = (alle > BUCHUNGEN_HOECHSTENS).then(|| {
            format!("Gezeigt werden die neuesten {BUCHUNGEN_HOECHSTENS} von {alle} Zeilen; die Summe gilt für alle.")
        });
        // Review 6: Eine aufgeteilte Buchung steht mit jedem Teil in einer eigenen Zeile – dann
        // gibt es mehr Zeilen als Buchungen in der Überschrift. Das wird gesagt statt verschwiegen.
        let einzelne: HashSet<i64> = im_teil.iter().map(|e| e.umsatz_id).collect();
        if buchungen_hinweis.is_none() && einzelne.len() < alle {
            buchungen_hinweis = Some(format!(
                "{} in {alle} Zeilen: Eine aufgeteilte Buchung steht mit jedem Teil in einer eigenen Zeile.",
                rechnen::anzahl_text(einzelne.len())
            ));
        }
    } else {
        let gruppen: Gruppen = match ebene {
            Ebene::Bereich => gruppieren(
                &im_teil,
                kz,
                |e| match e.haupt_id {
                    Some(id) => format!("kategorie:{id}"),
                    None => "kategorie:ohne".into(),
                },
                |s| match s.strip_prefix("kategorie:").and_then(|w| w.parse().ok()) {
                    Some(id) => ctx
                        .kategorie(id)
                        .map(|x| x.name.clone())
                        .unwrap_or_default(),
                    None => "ohne Kategorie".into(),
                },
            ),
            Ebene::Unterbereich => gruppieren(
                &im_teil,
                kz,
                |e| format!("unterkategorie:{}", e.kategorie_id.unwrap_or_default()),
                |s| {
                    let id = s
                        .strip_prefix("unterkategorie:")
                        .and_then(|w| w.parse().ok());
                    if id == k.haupt {
                        "ohne Unterkategorie".into()
                    } else {
                        id.and_then(|i| ctx.kategorie(i))
                            .map(|x| x.name.clone())
                            .unwrap_or_default()
                    }
                },
            ),
            _ => gruppieren(&im_teil, kz, rechnen::gegenpartei_schluessel, |s| {
                gegenpartei_text(&im_teil, s)
            }),
        };
        // Viele Gegenparteien: die größten einzeln, der Rest zusammen – die Summe bleibt dieselbe.
        let (einzeln, rest): (Gruppen, Gruppen) = if ebene == Ebene::Gegenpartei
            && !a.alle
            && gruppen.len() > GEGENPARTEIEN_HOECHSTENS + 1
        {
            let mut g = gruppen;
            let rest = g.split_off(GEGENPARTEIEN_HOECHSTENS);
            (g, rest)
        } else {
            (gruppen, Vec::new())
        };
        let sicht = match ebene {
            Ebene::Bereich => Sicht::Unterkategorie,
            _ => Sicht::Gegenpartei,
        };
        let mut roh: Vec<(String, String, Wert, Vec<&Eintrag>, bool)> = einzeln
            .into_iter()
            .map(|(s, text, posten)| {
                let titel = format!("{text} · {abschnitt_text} · {}", kz.text());
                let w = lage.wert(&g_teil, &posten, &[&s], titel, sicht);
                (s, text, w, posten, false)
            })
            .collect();
        if !rest.is_empty() {
            let n = rest.len();
            let posten: Vec<&Eintrag> = rest.iter().flat_map(|r| r.2.iter().copied()).collect();
            let w = lage.wert(
                &g_teil,
                &posten,
                &["uebrige:gegenpartei"],
                format!("Übrige ({n}) · {abschnitt_text} · {}", kz.text()),
                Sicht::Gegenpartei,
            );
            roh.push(("uebrige".into(), format!("Übrige ({n})"), w, posten, true));
        }
        let vj_fuer = |s: &str| -> Vec<&Eintrag> {
            vj_teil_ref
                .iter()
                .copied()
                .filter(|e| match ebene {
                    Ebene::Bereich => {
                        s == match e.haupt_id {
                            Some(id) => format!("kategorie:{id}"),
                            None => "kategorie:ohne".into(),
                        }
                    }
                    Ebene::Unterbereich => {
                        s == format!("unterkategorie:{}", e.kategorie_id.unwrap_or_default())
                    }
                    _ => s == rechnen::gegenpartei_schluessel(e),
                })
                .collect()
        };
        let vj_je_zeile: Vec<Vec<&Eintrag>> = roh
            .iter()
            .map(|(s, _, _, _, rest)| {
                if *rest || !vorjahr_da {
                    Vec::new()
                } else {
                    vj_fuer(s)
                }
            })
            .collect();
        let skala = roh
            .iter()
            .zip(&vj_je_zeile)
            .map(|((_, _, w, _, _), vj)| {
                let v: i64 = vj.iter().map(|e| e.betrag.als_cent()).sum();
                groesse(kz, w.kennzahl.betrag.cent).max(groesse(kz, v))
            })
            .max()
            .unwrap_or(0);
        for ((s, text, w, posten, rest), vj) in roh.into_iter().zip(vj_je_zeile) {
            let hoehe = groesse(kz, w.kennzahl.betrag.cent);
            let kategorie_id = match ebene {
                Ebene::Bereich | Ebene::Unterbereich => {
                    s.split_once(':').and_then(|(_, w)| w.parse::<i64>().ok())
                }
                _ => None,
            };
            let gegenpartei = (ebene == Ebene::Gegenpartei && !rest)
                .then(|| posten.first().map(|e| e.gegenpartei.clone()))
                .flatten()
                .filter(|g| !g.is_empty());
            let mut aktionen = vec!["buchungen".to_string()];
            if kategorie_id.is_some() && kz == Kennzahl::Ausgaben && !nur_lesen {
                aktionen.push("budget".into());
            }
            if gegenpartei.is_some() && !nur_lesen {
                aktionen.push("regel".into());
            }
            aktionen.push("erklaeren".into());
            let vergleich = if rest {
                None
            } else if a.vergleich == "vorjahr" && vorjahr_da {
                Some(vergleich_vorjahr(&w, &vj, &g_teil_vj, &[&s], skala))
            } else if let (Some((v, zu)), Some(id)) = (&durchschnitt, kategorie_id) {
                durchschnitt_fuer(v, zu, id)
            } else {
                None
            };
            zeilen.push(DrillZeile {
                breite: promille(hoehe, skala),
                anteil: rechnen::anteil_text(hoehe, gesamt),
                anzahl_text: w.anzahl_text.clone(),
                vorlaeufig: w.vorlaeufig,
                vergleich,
                tiefer: true,
                rest,
                aktionen: if rest { Vec::new() } else { aktionen },
                kategorie_id,
                beispiel_buchung: gegenpartei
                    .is_some()
                    .then(|| posten.iter().map(|e| e.umsatz_id).max())
                    .flatten(),
                gegenpartei,
                wert: w.kennzahl,
                schluessel: s,
                text,
            });
        }
    }

    let anzahl: HashSet<i64> = im_teil.iter().map(|e| e.umsatz_id).collect();
    let leer = im_teil
        .is_empty()
        .then(|| format!("Für {abschnitt_text} gibt es hier keine {}.", kz.text()));
    // Die Hinweise des ganzen Zeitraums gelten auch hier; „vorläufig“ steht als Zeichen an der Zahl.
    let vorlaeufig_text = ganz.bild.vorlaeufig.clone();
    let hinweise: Vec<Hinweis> = ganz
        .hinweise
        .iter()
        .filter(|x| Some(&x.text) != vorlaeufig_text.as_ref())
        .cloned()
        .collect();
    Ok(DrillErgebnis {
        schluessel: a.schluessel(),
        titel: titel_knoten,
        untertitel: format!("{abschnitt_text} · {}", rechnen::anzahl_text(anzahl.len())),
        ebene: ebene.kennung().into(),
        ebene_text: ebene.text().into(),
        krumen,
        vorlaeufig: summe.vorlaeufig,
        vorlaeufig_text,
        summe_vergleich,
        zeitraum_genau: format!(
            "{}..{}",
            datum::iso(g_teil.spanne.von),
            datum::iso(g_teil.spanne.bis)
        ),
        anzahl_text: rechnen::anzahl_text(anzahl.len()),
        summe: summe.kennzahl,
        monate,
        abschnitt: gewaehlt.is_some(),
        abschnitt_text,
        zeilen,
        buchungen,
        buchungen_hinweis,
        vergleiche,
        vergleich_text,
        hinweise,
        leer,
        nur_lesen,
        anfrage: a,
    })
}

/// Vergleich einer Hauptkategorie mit dem Durchschnittshaushalt: der Bereich der Statistik, in dem
/// sie zählt – dieselben Zahlen wie in „Vergleich mit Durchschnitt“ (`crate::vergleich`).
fn durchschnitt_fuer(
    v: &crate::vergleich::VergleichAnsicht,
    zu: &crate::vergleich::Zuordnungen,
    kategorie_id: i64,
) -> Option<DrillVergleich> {
    let crate::vergleich::Zuordnung::Bereich(b) = zu.gilt(kategorie_id)? else {
        return None;
    };
    let zeile = v.zeilen.iter().find(|z| z.kennung == b.kennung())?;
    let eigen = zeile.eigen.as_ref()?;
    Some(DrillVergleich {
        text: zeile.prozent.clone().unwrap_or_else(|| "–".into()),
        titel: format!(
            "Bereich „{}“ je Monat: eigen {}, Durchschnitt {}{}",
            zeile.titel,
            eigen.betrag.text,
            zeile.durchschnitt.betrag.text,
            zeile
                .unterschied
                .as_ref()
                .map(|u| format!(" (Unterschied {})", u.betrag.text))
                .unwrap_or_default()
        ),
        wert: Some(zeile.durchschnitt.clone()),
        differenz: zeile.unterschied.clone(),
        marke: None,
    })
}

/// Die gezählten Posten eines Knotens in einem genauen Zeitraum – für die Belege zu „Erklären
/// lassen“ ([`super::erklaeren`]). Dieselbe Auswahl und derselbe Filter wie [`drill`].
pub(super) fn posten_im(
    h: &Haushalt,
    heute: Tag,
    anfrage: &DrillAnfrage,
    zeitraum: &str,
) -> Ergebnis<Vec<Eintrag>> {
    let kz = kennzahl(&anfrage.kennzahl)?;
    let k = knoten(&anfrage.pfad)?;
    let (_, eintraege) = rechnen::berechnen(h, heute, &abfrage_fuer(anfrage, kz, &k, zeitraum))?;
    let ctx = Kontext::laden(h)?;
    let lage = Lage {
        ctx: &ctx,
        heute,
        knoten: &k,
    };
    Ok(eintraege.into_iter().filter(|e| lage.passt(e)).collect())
}
