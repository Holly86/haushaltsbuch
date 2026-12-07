//! T2 · Vergleichen: Versicherungen neben ihren Angeboten, eigene Kredite neben dem Markt.
//!
//! Versicherungen: Beitrag auf ein Jahr umgerechnet (Beitrag × Zahlungen im Jahr), Leistung,
//! Selbstbehalt, Ausschlüsse und Kündigungsfrist nebeneinander. Eine Ersparnis nennt das Programm
//! nur, wenn das Angebot noch gilt, einen Beitrag hat und der Mensch die Leistung als vergleichbar
//! bestätigt hat. Fehlt der Beitrag, steht „Angebot erforderlich“ da.
//!
//! Kredite: Umschulden zu einer Marktkondition rechnet dieselbe Stelle wie die Varianten des
//! Vertrags ([`super::tilgung::varianten`]). Die Zinsersparnis ist die Grenze der Wechselkosten.

use super::ansicht::{self, Pille, betrag_wenn, pille, wahl_liste};
use super::markt::{self, Gueltigkeit, Kondition, MarktArt, MarktEingabe};
use super::tilgung::{self, VarianteArt, Wuensche};
use super::zahlungen::{je_text, mehrzahl};
use super::zinsstatistik;
use super::{Art, Einheit, Status, Vertrag};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Namen der Kennzahlen dieses Teils.
pub mod schluessel {
    pub fn angebot_im_jahr(kondition: i64) -> String {
        format!("angebot_im_jahr:{kondition}")
    }
    pub fn angebot_ersparnis(kondition: i64) -> String {
        format!("angebot_ersparnis:{kondition}")
    }
    pub fn markt_grenze(vertrag: i64, kondition: i64) -> String {
        format!("markt_umschulden:{vertrag}:{kondition}:grenze")
    }
    pub fn markt_ersparnis(vertrag: i64, kondition: i64) -> String {
        format!("markt_umschulden:{vertrag}:{kondition}:ersparnis")
    }
}

/// Was die eigene Versicherung leistet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Angaben {
    pub leistung: String,
    pub selbstbehalt: Option<Cent>,
    pub ausschluesse: String,
}

pub fn angaben(h: &Haushalt, vertrag_id: i64) -> Ergebnis<Angaben> {
    Ok(h.conn
        .query_row(
            "SELECT leistung, selbstbehalt_cent, ausschluesse FROM versicherung_angaben WHERE vertrag_id = ?1",
            params![vertrag_id],
            |r| {
                Ok(Angaben {
                    leistung: r.get(0)?,
                    selbstbehalt: r.get::<_, Option<i64>>(1)?.map(Cent::new),
                    ausschluesse: r.get(2)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

pub fn angaben_speichern(h: &Haushalt, vertrag_id: i64, a: &Angaben) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = super::laden(h, vertrag_id)?;
    if v.art != Art::Versicherung {
        return Err(Fehler::Ungueltig(
            "Leistung, Selbstbehalt und Ausschlüsse gibt es nur bei Versicherungen.".into(),
        ));
    }
    h.conn.execute(
        "INSERT INTO versicherung_angaben(vertrag_id, leistung, selbstbehalt_cent, ausschluesse)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(vertrag_id) DO UPDATE SET leistung = ?2, selbstbehalt_cent = ?3, ausschluesse = ?4",
        params![
            vertrag_id,
            a.leistung.trim(),
            a.selbstbehalt.map(Cent::als_cent),
            a.ausschluesse.trim()
        ],
    )?;
    Ok(())
}

/// Formular „Was die Versicherung leistet“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AngabenEingabe {
    pub vertrag_id: i64,
    pub leistung: String,
    /// „150,00“; leer = nicht angegeben.
    pub selbstbehalt: String,
    pub ausschluesse: String,
}

pub fn angaben_eingabe_speichern(h: &Haushalt, e: &AngabenEingabe) -> Ergebnis<()> {
    angaben_speichern(
        h,
        e.vertrag_id,
        &Angaben {
            leistung: e.leistung.clone(),
            selbstbehalt: betrag_wenn(&e.selbstbehalt)?,
            ausschluesse: e.ausschluesse.clone(),
        },
    )
}

/// Ersparnis im ersten Jahr, wenn zu diesem Angebot gewechselt wird – oder der Grund, warum das
/// Programm keine nennt.
pub fn ersparnis(v: &Vertrag, k: &Kondition, heute: Tag) -> Result<Kennzahl, String> {
    if !k.im_vergleich(heute) {
        return Err(format!(
            "Veraltet seit {} – nicht mehr im Vergleich. Bitte ein neues Angebot einholen.",
            datum::anzeigen(k.angaben.gueltig_bis)
        ));
    }
    let Some(jahr_angebot) = k.jahresbeitrag() else {
        return Err(
            "Angebot erforderlich: Ohne Beitrag nennt das Programm keine Ersparnis.".into(),
        );
    };
    if !k.angaben.vergleichbar {
        return Err(
            "Noch keine Ersparnis: Erst wenn die Leistung als vergleichbar bestätigt ist, wird gerechnet."
                .into(),
        );
    }
    let jahr_eigen = ansicht::im_jahr(v, heute);
    let ergebnis = jahr_eigen - jahr_angebot - k.angaben.wechselkosten;
    Ok(Kennzahl {
        schluessel: schluessel::angebot_ersparnis(k.id),
        titel: format!("{}: Ersparnis im ersten Jahr", k.titel()),
        betrag: ergebnis.into(),
        rechenweg: vec![
            RechenZeile {
                text: format!("{} im Jahr (eigener Vertrag)", v.name),
                betrag: jahr_eigen.into(),
            },
            RechenZeile {
                text: format!("{} im Jahr", k.titel()),
                betrag: (-jahr_angebot).into(),
            },
            RechenZeile {
                text: "Einmalige Kosten des Wechsels".into(),
                betrag: (-k.angaben.wechselkosten).into(),
            },
        ],
        untertitel: Some("bei vergleichbarer Leistung, laut Bestätigung".into()),
    })
}

/// Beitrag eines Angebots auf ein Jahr umgerechnet, mit Rechenweg.
pub fn angebot_im_jahr(k: &Kondition) -> Option<Kennzahl> {
    let beitrag = k.angaben.beitrag?;
    let jahr = k.jahresbeitrag()?;
    Some(Kennzahl {
        schluessel: schluessel::angebot_im_jahr(k.id),
        titel: format!("{} im Jahr", k.titel()),
        betrag: jahr.into(),
        rechenweg: vec![RechenZeile {
            text: format!(
                "{} × {}",
                beitrag.anzeigen(),
                markt::zahlungen_im_jahr(k.angaben.rhythmus)
            ),
            betrag: jahr.into(),
        }],
        untertitel: None,
    })
}

// ── Ansicht ─────────────────────────────────────────────────────────────────────────────────

/// Eine Spalte im Nebeneinander: der eigene Vertrag oder ein Angebot.
#[derive(Clone, Debug, Serialize)]
pub struct Spalte {
    /// `eigen` oder `angebot`
    pub art: String,
    /// Nummer des Angebots; fehlt beim eigenen Vertrag.
    pub kondition_id: Option<i64>,
    pub titel: String,
    pub status: Pille,
    /// Beitrag auf ein Jahr; fehlt, wenn es keinen Beitrag gibt.
    pub im_jahr: Option<Kennzahl>,
    /// „186,40 € je Monat“ oder „Angebot erforderlich“
    pub beitrag: String,
    pub leistung: String,
    pub selbstbehalt: String,
    pub ausschluesse: String,
    pub kuendigungsfrist: String,
    /// „Quelle: … · abgerufen … · gültig bis …“; beim eigenen Vertrag „laut Vertrag“.
    pub beleg: String,
    /// Adresse der Quelle als Text (kein Link).
    pub quelle_adresse: String,
    pub ersparnis: Option<Kennzahl>,
    /// Warum keine Ersparnis dasteht – oder leer.
    pub ersparnis_text: String,
    /// Zählt diese Spalte im Vergleich (gültig)?
    pub im_vergleich: bool,
    pub vergleichbar: bool,
    /// Lässt sich „vergleichbar“ bestätigen (gültig und mit Beitrag)?
    pub bestaetigbar: bool,
    pub eingabe: Option<MarktEingabe>,
}

#[derive(Clone, Debug, Serialize)]
pub struct VersicherungVergleich {
    pub vertrag_id: i64,
    pub name: String,
    pub unter: String,
    pub spalten: Vec<Spalte>,
    /// Ergebnis in einem Satz.
    pub satz: String,
    pub angaben: AngabenEingabe,
    /// Vorbelegung für ein neues Angebot zu dieser Versicherung.
    pub neu: MarktEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct KreditMarktZeile {
    pub kondition_id: i64,
    pub titel: String,
    /// „3,89 % effektiv“
    pub zins: String,
    pub bewertung: Pille,
    /// Zinsersparnis = Grenze der Wechselkosten. Fehlt, wenn die Kondition nicht passt.
    pub grenze: Option<Kennzahl>,
    pub kosten: Option<BetragAnzeige>,
    pub ersparnis: Option<Kennzahl>,
    pub satz: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct KreditVergleich {
    pub vertrag_id: i64,
    pub name: String,
    /// „Restschuld 7.004,97 € nach der Rate am 01.12.2026 · Sollzins 4,79 % · noch 24 Raten“
    pub unter: String,
    pub zeilen: Vec<KreditMarktZeile>,
    pub satz: String,
}

/// Eine Kondition in der Liste „Markt“.
#[derive(Clone, Debug, Serialize)]
pub struct MarktZeile {
    pub id: i64,
    pub art: MarktArt,
    pub titel: String,
    /// „3,89 % effektiv · 12 bis 84 Monate · 2.500,00 € bis 50.000,00 €“
    pub unter: String,
    pub status: Pille,
    pub beleg: String,
    pub quelle_adresse: String,
    pub eingabe: MarktEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct VergleichAnsicht {
    pub versicherungen: Vec<VersicherungVergleich>,
    pub kredite: Vec<KreditVergleich>,
    pub markt: Vec<MarktZeile>,
    pub neu_kredit: MarktEingabe,
    /// Versicherungen zur Auswahl im Formular.
    pub versicherungen_wahl: Vec<ansicht::Wahl>,
    /// Die KI ist eingeschaltet: „Aus Text lesen“ wird angeboten.
    pub ki_bereit: bool,
    pub hinweis: String,
    pub leer_versicherungen: String,
    pub leer_markt: String,
    /// Schritt 9 · K: eigene Kredite neben dem Durchschnitt der Bundesbank.
    pub durchschnitt: Vec<zinsstatistik::DurchschnittVergleich>,
    pub bundesbank: zinsstatistik::BundesbankStand,
}

fn status_pille(k: &Kondition, heute: Tag, bald: i64) -> Pille {
    match k.gueltigkeit(heute, bald) {
        Gueltigkeit::Veraltet => pille("veraltet", "achtung"),
        _ if k.angaben.art == MarktArt::Tarif && k.angaben.beitrag.is_none() => {
            pille("Angebot erforderlich", "info")
        }
        Gueltigkeit::LaeuftBaldAb => pille(
            format!("gültig bis {}", datum::anzeigen_kurz(k.angaben.gueltig_bis)),
            "achtung",
        ),
        Gueltigkeit::Gueltig => pille(
            format!("gültig bis {}", datum::anzeigen(k.angaben.gueltig_bis)),
            "gut",
        ),
    }
}

fn oder_strich(text: &str) -> String {
    if text.trim().is_empty() {
        "nicht angegeben".into()
    } else {
        text.trim().into()
    }
}

fn selbstbehalt_text(betrag: Option<Cent>) -> String {
    match betrag {
        None => "nicht angegeben".into(),
        Some(b) if b == Cent::NULL => "keiner".into(),
        Some(b) => b.anzeigen(),
    }
}

fn eigene_spalte(h: &Haushalt, v: &Vertrag, heute: Tag) -> Ergebnis<Spalte> {
    let a = angaben(h, v.id)?;
    let rate = v.rate_am(heute);
    Ok(Spalte {
        art: "eigen".into(),
        kondition_id: None,
        titel: if v.anbieter.trim().is_empty() {
            "Eigener Vertrag".into()
        } else {
            format!("Eigener Vertrag · {}", v.anbieter.trim())
        },
        status: pille("läuft", "neutral"),
        im_jahr: Some(ansicht::im_jahr_kennzahl(v, heute)),
        beitrag: format!("{} {}", rate.anzeigen(), je_text(v.rhythmus)),
        leistung: oder_strich(&a.leistung),
        selbstbehalt: selbstbehalt_text(a.selbstbehalt),
        ausschluesse: oder_strich(&a.ausschluesse),
        kuendigungsfrist: v
            .kuendigungsfrist
            .map(|(z, e): (i64, Einheit)| format!("{} zum Ablauf", e.anzeige(z)))
            .unwrap_or_else(|| "nicht angegeben".into()),
        beleg: "laut Vertrag".into(),
        quelle_adresse: String::new(),
        ersparnis: None,
        ersparnis_text: String::new(),
        im_vergleich: true,
        vergleichbar: true,
        bestaetigbar: false,
        eingabe: None,
    })
}

fn angebot_spalte(v: &Vertrag, k: &Kondition, heute: Tag, bald: i64) -> Spalte {
    let gilt = k.im_vergleich(heute);
    let (ersparnis, ersparnis_text) = match ersparnis(v, k, heute) {
        Ok(kennzahl) => (Some(kennzahl), String::new()),
        Err(grund) => (None, grund),
    };
    Spalte {
        art: "angebot".into(),
        kondition_id: Some(k.id),
        titel: k.titel(),
        status: status_pille(k, heute, bald),
        im_jahr: angebot_im_jahr(k),
        beitrag: match k.angaben.beitrag {
            Some(b) => format!("{} {}", b.anzeigen(), je_text(k.angaben.rhythmus)),
            None => "Angebot erforderlich".into(),
        },
        leistung: oder_strich(&k.angaben.leistung),
        selbstbehalt: selbstbehalt_text(k.angaben.selbstbehalt),
        ausschluesse: oder_strich(&k.angaben.ausschluesse),
        kuendigungsfrist: oder_strich(&k.angaben.kuendigungsfrist),
        beleg: k.beleg(),
        quelle_adresse: k.angaben.quelle_adresse.clone(),
        ersparnis,
        ersparnis_text,
        im_vergleich: gilt,
        vergleichbar: k.angaben.vergleichbar,
        bestaetigbar: gilt && k.angaben.beitrag.is_some(),
        eingabe: Some(markt::eingabe_von(k)),
    }
}

fn versicherung(
    h: &Haushalt,
    v: &Vertrag,
    konditionen: &[Kondition],
    heute: Tag,
    bald: i64,
) -> Ergebnis<VersicherungVergleich> {
    let a = angaben(h, v.id)?;
    let mut spalten = vec![eigene_spalte(h, v, heute)?];
    let angebote: Vec<&Kondition> = konditionen
        .iter()
        .filter(|k| k.angaben.art == MarktArt::Tarif && k.angaben.vertrag_id == Some(v.id))
        .collect();
    for k in &angebote {
        spalten.push(angebot_spalte(v, k, heute, bald));
    }
    let gueltig = angebote.iter().filter(|k| k.im_vergleich(heute)).count();
    let veraltet = angebote.len() - gueltig;
    let beste = spalten
        .iter()
        .filter_map(|s| s.ersparnis.as_ref().map(|e| (e.betrag.cent, &s.titel)))
        .max();
    let mut satz = match beste {
        Some((cent, titel)) if cent > 0 => format!(
            "Bei vergleichbarer Leistung spart {titel} im ersten Jahr {}.",
            Cent::new(cent).anzeigen()
        ),
        Some(_) => "Kein vergleichbares Angebot ist günstiger als der eigene Vertrag.".to_string(),
        None if angebote.is_empty() => {
            "Angebot erforderlich: Ohne ein Angebot mit Beitrag und Quelle gibt es nichts zu vergleichen."
                .to_string()
        }
        None if gueltig == 0 => {
            "Angebot erforderlich: Kein Angebot gilt mehr.".to_string()
        }
        None => "Noch keine Ersparnis: Kein gültiges Angebot ist als vergleichbar bestätigt."
            .to_string(),
    };
    if veraltet > 0 && !satz.contains("gilt mehr") {
        satz.push_str(&format!(
            " {} nicht mehr mitgerechnet.",
            if veraltet == 1 {
                "1 veraltetes Angebot wird".to_string()
            } else {
                format!("{veraltet} veraltete Angebote werden")
            }
        ));
    }
    Ok(VersicherungVergleich {
        vertrag_id: v.id,
        name: v.name.clone(),
        unter: format!(
            "{} · {} {}",
            oder(&v.anbieter, "Anbieter nicht angegeben"),
            v.rate_am(heute).anzeigen(),
            je_text(v.rhythmus)
        ),
        spalten,
        satz,
        angaben: AngabenEingabe {
            vertrag_id: v.id,
            leistung: a.leistung,
            selbstbehalt: a.selbstbehalt.map(Cent::zahl).unwrap_or_default(),
            ausschluesse: a.ausschluesse,
        },
        neu: markt::leere_eingabe(MarktArt::Tarif, Some(v.id), heute),
    })
}

fn oder<'a>(text: &'a str, sonst: &'a str) -> &'a str {
    if text.trim().is_empty() {
        sonst
    } else {
        text.trim()
    }
}

fn zins_worte(k: &Kondition) -> String {
    let mut teile = Vec::new();
    if let Some(z) = k.angaben.zins_effektiv {
        teile.push(format!("{} effektiv", tilgung::zins_text(z)));
    }
    if let Some(z) = k.angaben.zins_nominal {
        teile.push(format!("{} Sollzins", tilgung::zins_text(z)));
    }
    teile.join(" · ")
}

fn spanne_worte(k: &Kondition) -> Vec<String> {
    let a = &k.angaben;
    let mut teile = Vec::new();
    match (a.laufzeit_von, a.laufzeit_bis) {
        (Some(v), Some(b)) if v == b => teile.push(Einheit::Monate.anzeige(v)),
        (Some(v), Some(b)) => teile.push(format!("{v} bis {b} Monate")),
        (Some(v), None) => teile.push(format!("ab {}", Einheit::Monate.anzeige(v))),
        (None, Some(b)) => teile.push(format!("bis {}", Einheit::Monate.anzeige(b))),
        _ => {}
    }
    match (a.betrag_von, a.betrag_bis) {
        (Some(v), Some(b)) => teile.push(format!("{} bis {}", v.anzeigen(), b.anzeigen())),
        (Some(v), None) => teile.push(format!("ab {}", v.anzeigen())),
        (None, Some(b)) => teile.push(format!("bis {}", b.anzeigen())),
        _ => {}
    }
    teile
}

/// Vergleicht einen eigenen Kredit mit einer Marktkondition: Umschulden der Restschuld zur
/// nächsten Rate, gleiche Rate. `Ok(None)`: Der Kredit hat keinen Tilgungsplan oder ist bezahlt.
pub fn kredit_gegen_markt(
    v: &Vertrag,
    k: &Kondition,
    heute: Tag,
) -> Ergebnis<Option<KreditMarktZeile>> {
    let Some(d) = v.darlehen_angaben() else {
        return Ok(None);
    };
    let Some((zins, ist_sollzins)) = k.rechenzins() else {
        return Ok(None);
    };
    let Some(ergebnis) = tilgung::varianten(
        &d,
        heute,
        &Wuensche {
            sondertilgung: None,
            kosten: None,
            neuer_zins: Some(zins),
        },
    )?
    else {
        return Ok(None);
    };
    let Some(um) = ergebnis
        .liste
        .iter()
        .find(|x| x.art == VarianteArt::Umschulden)
    else {
        return Ok(None);
    };
    let weiter = &ergebnis.liste[0];
    let titel = k.titel();
    let zins_wort = zins_worte(k);
    // Passt die Kondition überhaupt zu Restschuld und Restlaufzeit?
    let rest = ergebnis.restschuld;
    let restmonate = um.raten as i64 * d.abstand_monate as i64;
    let a = &k.angaben;
    let mut gruende = Vec::new();
    if a.betrag_von.is_some_and(|b| rest < b) {
        gruende.push(format!(
            "die Restschuld ({}) liegt unter dem kleinsten Betrag",
            rest.anzeigen()
        ));
    }
    if a.betrag_bis.is_some_and(|b| rest > b) {
        gruende.push(format!(
            "die Restschuld ({}) liegt über dem größten Betrag",
            rest.anzeigen()
        ));
    }
    if a.laufzeit_bis.is_some_and(|m| restmonate > m) {
        gruende.push(format!(
            "die Restlaufzeit ({}) ist länger als angeboten",
            Einheit::Monate.anzeige(restmonate)
        ));
    }
    if a.laufzeit_von.is_some_and(|m| restmonate < m) {
        gruende.push(format!(
            "die Restlaufzeit ({}) ist kürzer als angeboten",
            Einheit::Monate.anzeige(restmonate)
        ));
    }
    if !gruende.is_empty() {
        return Ok(Some(KreditMarktZeile {
            kondition_id: k.id,
            titel,
            zins: zins_wort,
            bewertung: pille("passt nicht", "neutral"),
            grenze: None,
            kosten: None,
            ersparnis: None,
            satz: format!("Nicht verglichen: {}.", gruende.join(" und ")),
        }));
    }
    let stichtag = datum::anzeigen(ergebnis.stichtag);
    let womit = if ist_sollzins {
        format!("{} Sollzins", tilgung::zins_text(zins))
    } else {
        format!("{} (effektiver Jahreszins)", tilgung::zins_text(zins))
    };
    let grenze = Kennzahl {
        schluessel: schluessel::markt_grenze(v.id, k.id),
        titel: format!("{}: Umschulden zu {titel} – Zinsersparnis", v.name),
        betrag: um.grenze.into(),
        rechenweg: vec![
            RechenZeile {
                text: format!(
                    "Zinsen und Gebühren von {} nach dem {stichtag}, wenn alles bleibt",
                    mehrzahl(weiter.raten, "Rate", "Raten")
                ),
                betrag: weiter.zinsen.into(),
            },
            RechenZeile {
                text: format!(
                    "Zinsen von {} bei {womit}, gleiche Rate",
                    mehrzahl(um.raten, "Rate", "Raten")
                ),
                betrag: (-um.zinsen).into(),
            },
        ],
        untertitel: Some("bis zu diesen Wechselkosten lohnt es sich".into()),
    };
    let ersparnis = Kennzahl {
        schluessel: schluessel::markt_ersparnis(v.id, k.id),
        titel: format!("{}: Umschulden zu {titel} – Ersparnis", v.name),
        betrag: um.ersparnis.into(),
        rechenweg: vec![
            RechenZeile {
                text: "Zinsersparnis".into(),
                betrag: um.zinsersparnis.into(),
            },
            RechenZeile {
                text: "Wechselkosten (gesetzliche Obergrenze angenommen)".into(),
                betrag: (-um.kosten).into(),
            },
        ],
        untertitel: None,
    };
    let (bewertung, mut satz) = if um.grenze <= Cent::NULL {
        (
            pille("kein Vorteil", "neutral"),
            "Zu diesem Zins spart Umschulden keine Zinsen.".to_string(),
        )
    } else if um.ersparnis > Cent::NULL {
        (
            pille("lohnt sich", "gut"),
            format!(
                "Umschulden lohnt sich, solange die Wechselkosten unter {} bleiben.",
                um.grenze.anzeigen()
            ),
        )
    } else {
        (
            pille("lohnt sich nicht", "wichtig"),
            format!(
                "Die Zinsersparnis ({}) deckt die angenommenen Wechselkosten nicht.",
                um.grenze.anzeigen()
            ),
        )
    };
    if !ist_sollzins {
        satz.push_str(
            " Gerechnet mit dem effektiven Jahreszins, weil der Sollzins fehlt – das ist vorsichtig.",
        );
    }
    Ok(Some(KreditMarktZeile {
        kondition_id: k.id,
        titel,
        zins: zins_wort,
        bewertung,
        grenze: Some(grenze),
        kosten: Some(um.kosten.into()),
        ersparnis: Some(ersparnis),
        satz,
    }))
}

fn kredit(v: &Vertrag, konditionen: &[Kondition], heute: Tag) -> Ergebnis<Option<KreditVergleich>> {
    let Some(d) = v.darlehen_angaben() else {
        return Ok(None);
    };
    let Some(basis) = tilgung::varianten(&d, heute, &Wuensche::default())? else {
        return Ok(None);
    };
    if basis.restschuld == Cent::NULL {
        return Ok(None);
    }
    // Durchschnitte der Bundesbank sind kein Angebot zum Umschulden: Sie stehen im eigenen
    // Abschnitt „Ihr Zins und der Durchschnitt“ (zinsstatistik).
    let alle: Vec<&Kondition> = konditionen
        .iter()
        .filter(|k| k.angaben.art == MarktArt::Kredit && k.bundesbank.is_none())
        .collect();
    let mut zeilen = Vec::new();
    for k in alle.iter().filter(|k| k.im_vergleich(heute)) {
        if let Some(z) = kredit_gegen_markt(v, k, heute)? {
            zeilen.push(z);
        }
    }
    // Die größte Zinsersparnis zuerst; was nicht passt, ans Ende.
    zeilen
        .sort_by_key(|z| std::cmp::Reverse(z.grenze.as_ref().map_or(i64::MIN, |g| g.betrag.cent)));
    let veraltet = alle.iter().filter(|k| !k.im_vergleich(heute)).count();
    let mut satz = if zeilen.is_empty() {
        "Keine gültige Marktkondition zum Vergleichen. Unter „Markt“ lässt sich eine mit Quelle eintragen.".to_string()
    } else {
        "Verglichen wird: Restschuld zur nächsten Rate umschulden, Rate bleibt gleich. Die Zinsersparnis ist die Grenze der Wechselkosten.".to_string()
    };
    if veraltet > 0 {
        satz.push_str(&format!(
            " {} nicht mehr verglichen.",
            if veraltet == 1 {
                "1 veraltete Kondition wird".to_string()
            } else {
                format!("{veraltet} veraltete Konditionen werden")
            }
        ));
    }
    let weiter = &basis.liste[0];
    Ok(Some(KreditVergleich {
        vertrag_id: v.id,
        name: v.name.clone(),
        unter: format!(
            "Restschuld {} nach der Rate am {} · Sollzins {} · noch {}",
            basis.restschuld.anzeigen(),
            datum::anzeigen(basis.stichtag),
            tilgung::zins_text(v.kondition_am(basis.stichtag).zins),
            mehrzahl(weiter.raten, "Rate", "Raten")
        ),
        zeilen,
        satz,
    }))
}

fn markt_zeile(h: &Haushalt, k: &Kondition, heute: Tag, bald: i64) -> Ergebnis<MarktZeile> {
    let unter = match k.angaben.art {
        MarktArt::Kredit => {
            let mut teile = vec![zins_worte(k)];
            teile.extend(spanne_worte(k));
            teile.join(" · ")
        }
        MarktArt::Tarif => {
            let wozu = match k.angaben.vertrag_id {
                Some(id) => format!("Angebot zu {}", super::laden(h, id)?.name),
                None => "Tarif ohne Versicherung".to_string(),
            };
            match k.angaben.beitrag {
                Some(b) => format!("{wozu} · {} {}", b.anzeigen(), je_text(k.angaben.rhythmus)),
                None => format!("{wozu} · Angebot erforderlich"),
            }
        }
    };
    Ok(MarktZeile {
        id: k.id,
        art: k.angaben.art,
        titel: k.titel(),
        unter,
        status: status_pille(k, heute, bald),
        beleg: k.beleg(),
        quelle_adresse: k.angaben.quelle_adresse.clone(),
        eingabe: markt::eingabe_von(k),
    })
}

/// Alles für den Reiter „Vergleichen“.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<VergleichAnsicht> {
    let konditionen = markt::alle(h)?;
    let bald = markt::bald_tage(h)?;
    let vertraege = super::alle(h)?;
    let mut versicherungen = Vec::new();
    let mut kredite = Vec::new();
    for v in vertraege.iter().filter(|v| v.aktiv_am(heute)) {
        match v.art {
            Art::Versicherung => {
                versicherungen.push(versicherung(h, v, &konditionen, heute, bald)?);
            }
            Art::Kredit | Art::Ratenkauf if v.status != Status::Abgezahlt => {
                // Ein Kredit ohne Zinsen hat am Markt nichts zu gewinnen.
                if v.kondition_am(heute).zins > 0
                    && let Some(k) = kredit(v, &konditionen, heute)?
                {
                    kredite.push(k);
                }
            }
            _ => {}
        }
    }
    let mut markt_liste = Vec::new();
    for k in &konditionen {
        // Angebote zu einer Versicherung stehen dort; hier steht der allgemeine Markt.
        if k.angaben.art == MarktArt::Kredit || k.angaben.vertrag_id.is_none() {
            markt_liste.push(markt_zeile(h, k, heute, bald)?);
        }
    }
    Ok(VergleichAnsicht {
        versicherungen,
        kredite,
        markt: markt_liste,
        neu_kredit: markt::leere_eingabe(MarktArt::Kredit, None, heute),
        versicherungen_wahl: wahl_liste(
            h,
            "SELECT id, name FROM vertrag WHERE art = 'versicherung' AND status != 'abgezahlt' ORDER BY name, id",
        )?,
        ki_bereit: markt::ki_bereit(h)?,
        hinweis: "Angebote und Marktdaten werden von Hand eingetragen – immer mit Quelle, Abrufdatum und „gültig bis“. Nur die Durchschnittszinsen der Bundesbank holt das Programm selbst („Marktzinsen abrufen“); sonst sucht es nicht im Netz und schätzt keine Beiträge. Nach Ablauf gilt ein Eintrag als veraltet und wird nicht mehr verglichen.".into(),
        leer_versicherungen: "Noch keine laufende Versicherung. Versicherungen werden im Reiter „Verträge“ angelegt.".into(),
        leer_markt: "Noch keine Marktkondition. Mit „Marktkondition eintragen“ kommt ein Kreditzins mit Quelle dazu, „Marktzinsen abrufen“ holt die Durchschnitte der Bundesbank.".into(),
        durchschnitt: zinsstatistik::vergleiche(h, &vertraege, &konditionen, heute)?,
        bundesbank: zinsstatistik::stand(h, &konditionen, heute)?,
    })
}
