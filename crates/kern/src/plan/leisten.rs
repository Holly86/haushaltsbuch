//! P1 · „Leisten wir uns das?“: eine Anschaffung (einmalig oder auf Raten) gegen die Vorschau prüfen.
//!
//! Gerechnet wird wie ein Szenario mit derselben Vorschau-Rechnung. Maßstab ist der **Spielraum**:
//! was ab dem Kauf an jedem Tag bis zum Ende der Vorschau (12 Monate) mindestens frei bleibt –
//! Stand „mit Sicherheit“ aller Haushaltskonten minus Rücklagen minus Mindestreserve.
//!
//! Ampel:
//! - **nein** (nicht tragbar): Der Spielraum wird negativ.
//! - **achtung** (tragbar, aber knapp): Der Spielraum bleibt unter der Schwelle `plan.knapp_unter_cent`,
//!   oder das Konto selbst rutscht unter seine Untergrenze und braucht vorher eine Umbuchung.
//! - **gut** (tragbar): sonst.

use super::blatt;
use super::szenario;
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::prognose::{self, Aenderung, Grundlage, Prognose};
use crate::rechnen::Kennzahl;
use crate::{Ergebnis, Fehler, Haushalt};
use serde::{Deserialize, Serialize};
use time::Duration;

/// Mehr Raten als das bietet das Formular nicht an.
pub const RATEN_HOECHSTENS: u32 = 72;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeistenEingabe {
    pub was: String,
    /// „1.640,00“
    pub betrag: String,
    /// „05.12.2026“
    pub termin: String,
    pub konto_id: i64,
    /// 0 oder 1 = einmalig; ab 2 wird zusätzlich der Kauf auf Raten geprüft (ohne Zinsen).
    pub raten: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ampel {
    Gut,
    Achtung,
    Nein,
}

impl Ampel {
    pub fn als_text(self) -> &'static str {
        match self {
            Ampel::Gut => "gut",
            Ampel::Achtung => "achtung",
            Ampel::Nein => "nein",
        }
    }
    pub fn anzeige(self) -> &'static str {
        match self {
            Ampel::Gut => "tragbar",
            Ampel::Achtung => "tragbar, aber knapp",
            Ampel::Nein => "nicht tragbar",
        }
    }
}

/// Urteil über eine Variante.
#[derive(Clone, Debug)]
pub struct Urteil {
    pub ampel: Ampel,
    /// Was am knappsten Tag frei bleibt (negativ: so viel fehlt).
    pub spielraum: Kennzahl,
    pub spielraum_betrag: Cent,
    pub knappster_tag: Tag,
    /// Das Konto selbst rutscht unter seine Untergrenze: (tiefster Stand, Tag).
    pub konto_tief: Option<(Cent, Tag)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Variante {
    /// „einmalig“, „spaeter“ oder „raten“
    pub kennung: String,
    /// „Einmalig am 05.12.“
    pub titel: String,
    /// „gut“, „achtung“, „nein“
    pub ampel: String,
    /// „tragbar“, „tragbar, aber knapp“, „nicht tragbar“
    pub pille: String,
    /// Begründung in Sätzen.
    pub text: String,
    /// Der Spielraum mit Rechenweg.
    pub spielraum: Option<Kennzahl>,
    /// Lässt sich als Planposten übernehmen (nicht bei „nicht tragbar“).
    pub uebernehmbar: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct LeistenErgebnis {
    /// „Waschmaschine und Trockner, 1.640,00 € vom Gemeinschaftskonto“
    pub titel: String,
    pub varianten: Vec<Variante>,
    pub hinweis: String,
}

/// Prüft eine Änderung (Kauf am Tag `ab` vom Konto `konto_id`) gegen die Vorschau.
pub fn beurteilen(
    g: &Grundlage,
    vorher: &Prognose,
    aenderung: &Aenderung,
    konto_id: i64,
    ab: Tag,
    kennung: &str,
) -> Urteil {
    let p = g.prognose(std::slice::from_ref(aenderung), Some(kennung));
    let von = p.stelle(ab);
    let letzte = p.stelle(p.ende);
    let (spielraum, betrag, tag) = prognose::spielraum_kennzahl(&p, None, von, letzte);
    // Rutscht das Konto durch den Kauf unter seine Untergrenze (tiefer als ohne den Kauf)?
    let konto_tief = match (p.konto(konto_id), vorher.konto(konto_id)) {
        (Some(k), Some(v)) if prognose::engpass_moeglich(&k.art) => (von..=letzte)
            .filter(|s| k.sicher[*s] < p.untergrenze && k.sicher[*s] < v.sicher[*s])
            .map(|s| (k.sicher[s], p.tag(s)))
            .min(),
        _ => None,
    };
    let ampel = if betrag.ist_negativ() {
        Ampel::Nein
    } else if betrag < p.knapp || konto_tief.is_some() {
        Ampel::Achtung
    } else {
        Ampel::Gut
    };
    Urteil {
        ampel,
        spielraum,
        spielraum_betrag: betrag,
        knappster_tag: tag,
        konto_tief,
    }
}

fn begruendung(u: &Urteil, konto: &str) -> String {
    let mut saetze = Vec::new();
    if let Some((stand, tag)) = u.konto_tief {
        saetze.push(format!(
            "„{konto}“ fiele am {} auf {}{}",
            datum::anzeigen(tag),
            stand.anzeigen(),
            if u.ampel == Ampel::Nein {
                "."
            } else {
                " – vorher von einem anderen Konto umbuchen."
            }
        ));
    }
    let tag = datum::anzeigen(u.knappster_tag);
    saetze.push(match u.ampel {
        Ampel::Nein => format!(
            "Am knappsten Tag ({tag}) fehlen {} – nach Rücklagen und Mindestreserve.",
            u.spielraum_betrag.betrag().anzeigen()
        ),
        Ampel::Achtung => format!(
            "Am knappsten Tag ({tag}) bleiben nur {} frei.",
            u.spielraum_betrag.anzeigen()
        ),
        Ampel::Gut => format!(
            "Am knappsten Tag ({tag}) bleiben {} frei. Die Mindestreserve wird in zwölf Monaten nie unterschritten.",
            u.spielraum_betrag.anzeigen()
        ),
    });
    saetze.join(" ")
}

fn variante(kennung: &str, titel: String, u: &Urteil, text: String) -> Variante {
    Variante {
        kennung: kennung.into(),
        titel,
        ampel: u.ampel.als_text().into(),
        pille: u.ampel.anzeige().into(),
        text,
        spielraum: Some(u.spielraum.clone()),
        uebernehmbar: u.ampel != Ampel::Nein,
    }
}

/// „12 Raten zu 136,67 €“ oder „8 Raten zu 136,67 € und 4 Raten zu 136,66 €“
fn raten_text(raten: &[Cent]) -> String {
    let erste = raten.first().copied().unwrap_or_default();
    let gleich = raten.iter().filter(|r| **r == erste).count();
    let teil = |anzahl: usize, betrag: Cent| {
        format!(
            "{anzahl} {} zu {}",
            if anzahl == 1 { "Rate" } else { "Raten" },
            betrag.anzeigen()
        )
    };
    match raten.get(gleich) {
        Some(rest) => format!(
            "{} und {}",
            teil(gleich, erste),
            teil(raten.len() - gleich, *rest)
        ),
        None => teil(gleich, erste),
    }
}

struct Gelesen {
    name: String,
    betrag: Cent,
    termin: Tag,
    konto_id: i64,
    konto: String,
    raten: u32,
}

fn eingabe_lesen(g: &Grundlage, e: &LeistenEingabe) -> Ergebnis<Gelesen> {
    let ungueltig = |text: &str| Err(Fehler::Ungueltig(text.into()));
    let betrag = blatt::betrag_lesen(&e.betrag)?;
    if betrag == Cent::NULL {
        return ungueltig("Bitte den Preis eingeben.");
    }
    let termin = blatt::tag_lesen(&e.termin, "Wunschtermin")?;
    if termin < g.heute || termin >= g.ende {
        return ungueltig(
            "Der Wunschtermin muss zwischen heute und dem Ende der Vorschau (12 Monate) liegen.",
        );
    }
    let Some(konto) = g.konto_name(e.konto_id) else {
        return ungueltig("Bitte das Konto wählen, von dem bezahlt wird.");
    };
    if e.raten > RATEN_HOECHSTENS {
        return ungueltig("Bitte höchstens 72 Raten eingeben.");
    }
    Ok(Gelesen {
        name: if e.was.trim().is_empty() {
            "Anschaffung".into()
        } else {
            e.was.trim().into()
        },
        betrag,
        termin,
        konto_id: e.konto_id,
        konto: konto.into(),
        raten: e.raten,
    })
}

/// Die Varianten mit ihrer Änderung (für die Übernahme in den Plan).
fn varianten(g: &Grundlage, e: &Gelesen) -> Vec<(Variante, Aenderung)> {
    let vorher = g.prognose(&[], None);
    let einmalig = |tag: Tag| Aenderung::Einmalig {
        name: e.name.clone(),
        konto_id: e.konto_id,
        datum: tag,
        betrag: e.betrag,
        einnahme: false,
    };
    let mut liste = Vec::new();
    let sofort = einmalig(e.termin);
    let u = beurteilen(
        g,
        &vorher,
        &sofort,
        e.konto_id,
        e.termin,
        "leisten-einmalig",
    );
    liste.push((
        variante(
            "einmalig",
            format!("Einmalig am {}", datum::anzeigen_kurz(e.termin)),
            &u,
            begruendung(&u, &e.konto),
        ),
        sofort,
    ));
    if u.ampel == Ampel::Nein {
        // Frühester tragbarer Tag: der erste spätere Tag, an dem die Ampel nicht mehr rot ist.
        let mut tag = e.termin + Duration::days(1);
        let mut gefunden = None;
        while tag < g.ende {
            let a = einmalig(tag);
            let urteil = beurteilen(g, &vorher, &a, e.konto_id, tag, "leisten-spaeter");
            if urteil.ampel != Ampel::Nein {
                gefunden = Some((urteil, a, tag));
                break;
            }
            tag += Duration::days(1);
        }
        match gefunden {
            Some((urteil, a, tag)) => liste.push((
                variante(
                    "spaeter",
                    format!("Einmalig ab {}", datum::anzeigen_kurz(tag)),
                    &urteil,
                    format!(
                        "Frühester tragbarer Tag ist der {}. {}",
                        datum::anzeigen(tag),
                        begruendung(&urteil, &e.konto)
                    ),
                ),
                a,
            )),
            None => liste.push((
                Variante {
                    kennung: "spaeter".into(),
                    titel: "Einmalig zu einem späteren Tag".into(),
                    ampel: Ampel::Nein.als_text().into(),
                    pille: Ampel::Nein.anzeige().into(),
                    text: "In den nächsten zwölf Monaten gibt es keinen Tag, an dem das ohne Griff in Rücklagen oder Mindestreserve geht.".into(),
                    spielraum: None,
                    uebernehmbar: false,
                },
                einmalig(e.termin),
            )),
        }
    }
    if e.raten >= 2 {
        let raten = e.betrag.aufteilen(&vec![1; e.raten as usize]);
        let a = Aenderung::Raten {
            name: format!("{} (Rate)", e.name),
            konto_id: e.konto_id,
            erste: e.termin,
            raten: raten.clone(),
        };
        let u = beurteilen(g, &vorher, &a, e.konto_id, e.termin, "leisten-raten");
        liste.push((
            variante(
                "raten",
                format!(
                    "{} Raten ohne Zinsen, ab {}",
                    e.raten,
                    datum::anzeigen_kurz(e.termin)
                ),
                &u,
                format!("{}. {}", raten_text(&raten), begruendung(&u, &e.konto)),
            ),
            a,
        ));
    }
    liste
}

/// Prüft die Anschaffung. Geändert wird dabei nichts.
pub fn pruefen(h: &Haushalt, e: &LeistenEingabe, heute: Tag) -> Ergebnis<LeistenErgebnis> {
    let g = Grundlage::laden(h, heute)?;
    let gelesen = eingabe_lesen(&g, e)?;
    Ok(LeistenErgebnis {
        titel: format!(
            "{}, {} von „{}“",
            gelesen.name,
            gelesen.betrag.anzeigen(),
            gelesen.konto
        ),
        varianten: varianten(&g, &gelesen)
            .into_iter()
            .map(|(v, _)| v)
            .collect(),
        hinweis: "Gerechnet mit der Vorschau „mit Sicherheit“ über zwölf Monate. Nichts davon wird gebucht oder bezahlt, bevor Sie es als Planposten übernehmen – und auch dann zahlt nur der Mensch.".into(),
    })
}

/// Ausdrückliche Übernahme einer Variante als Planposten (einmalig oder Raten).
pub fn uebernehmen(h: &Haushalt, e: &LeistenEingabe, kennung: &str, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let g = Grundlage::laden(h, heute)?;
    let gelesen = eingabe_lesen(&g, e)?;
    let Some((v, a)) = varianten(&g, &gelesen)
        .into_iter()
        .find(|(v, _)| v.kennung == kennung)
    else {
        return Err(Fehler::Ungueltig("Diese Variante gibt es nicht.".into()));
    };
    if !v.uebernehmbar {
        return Err(Fehler::Ungueltig(
            "Diese Variante ist nicht tragbar und wird nicht in den Plan übernommen.".into(),
        ));
    }
    let schritt = h.schritt()?;
    szenario::in_den_plan(h, &g, &a)?;
    h.protokollieren(
        Quelle::Hand,
        "plan",
        &format!("„{}“ als Planposten übernommen ({})", gelesen.name, v.titel),
    )?;
    schritt.commit()
}

/// Vorbelegung des Formulars: leer, mit dem ersten Konto und dem Tag in einer Woche.
pub fn vorbelegung(h: &Haushalt, heute: Tag) -> Ergebnis<LeistenEingabe> {
    Ok(LeistenEingabe {
        was: String::new(),
        betrag: String::new(),
        termin: datum::anzeigen(heute + Duration::days(7)),
        konto_id: blatt::auswahl(h)?
            .konten
            .first()
            .map(|k| k.id)
            .unwrap_or_default(),
        raten: 0,
    })
}
