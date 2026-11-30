//! Offene Punkte eines Monats, getrennt nach Art (Anforderung D4: offene Zeiträume, fehlende
//! Auszüge, ungeklärte Zuordnungen und fehlende Belege getrennt sichtbar).
//!
//! Die Zuordnungen (ohne Kategorie, Vorschlag, Umbuchung) kommen aus derselben Auswahl wie die
//! Buchungsliste und die Summen (`kategorien::summen`), damit überall dieselben Buchungen zählen.

use super::stand::{self, KontoMonat, Status};
use crate::datum::{self, Tag};
use crate::erfassen::Sprung;
use crate::geld::{BetragAnzeige, Cent};
use crate::kategorien::Herkunft;
use crate::kategorien::summen::{self, Filter};
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// So viele Einträge zeigt eine Gruppe; der Rest steht als „und n weitere“ darunter.
pub const SICHTBAR_JE_GRUPPE: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Punkt {
    /// z. B. „26.11. · Fitnessstudio Hafenkante“
    pub text: String,
    /// z. B. Konto oder Kategorie-Vorschlag
    pub zusatz: String,
    pub betrag: Option<BetragAnzeige>,
    /// Buchung, um die es geht (für „Kein Beleg nötig“).
    pub umsatz_id: Option<i64>,
    pub sprung: Option<Sprung>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gruppe {
    /// `zeitraeume`, `auszuege`, `ohne_kategorie`, `vorschlaege`, `umbuchungen`, `belege`, `vormerkungen`
    pub kennung: String,
    pub titel: String,
    /// Kurze Erklärung, was hier zählt.
    pub erklaerung: String,
    pub anzahl: usize,
    /// Text, wenn nichts offen ist.
    pub leer: String,
    pub punkte: Vec<Punkt>,
    /// „und 4 weitere“
    pub weitere: Option<String>,
    /// Sprung „→“ für die ganze Gruppe.
    pub sprung: Option<Sprung>,
}

fn sprung(text: &str, seite: &str, reiter: Option<&str>, id: Option<i64>) -> Sprung {
    Sprung {
        text: text.into(),
        seite: seite.into(),
        reiter: reiter.map(Into::into),
        id,
    }
}

fn buchung_ansehen(id: i64) -> Option<Sprung> {
    Some(sprung(
        "Buchung ansehen",
        "geld",
        Some("buchungen"),
        Some(id),
    ))
}

fn gruppe(
    kennung: &str,
    titel: &str,
    erklaerung: &str,
    leer: &str,
    alle: Vec<Punkt>,
    sprung: Option<Sprung>,
) -> Gruppe {
    let anzahl = alle.len();
    let weitere = (anzahl > SICHTBAR_JE_GRUPPE).then(|| {
        let n = anzahl - SICHTBAR_JE_GRUPPE;
        if n == 1 {
            "und 1 weitere".to_string()
        } else {
            format!("und {n} weitere")
        }
    });
    Gruppe {
        kennung: kennung.into(),
        titel: titel.into(),
        erklaerung: erklaerung.into(),
        anzahl,
        leer: leer.into(),
        punkte: alle.into_iter().take(SICHTBAR_JE_GRUPPE).collect(),
        weitere,
        sprung,
    }
}

fn zeitraum_text(von: Tag, bis: Tag) -> String {
    if von == bis {
        datum::anzeigen_kurz(von)
    } else {
        format!(
            "{}–{}",
            datum::anzeigen_kurz(von),
            datum::anzeigen_kurz(bis)
        )
    }
}

/// Fehlt der Auszug schon (Monat vorbei, Konto mit Auszügen) – oder ist der Zeitraum nur noch offen?
pub fn auszug_fehlt(z: &KontoMonat) -> bool {
    z.monat_vorbei
        && !z.konto.von_hand()
        && matches!(z.status, Status::KeinNachweis | Status::Offen)
}

/// Offene Zeiträume: noch nicht belegte Tage, die (noch) nicht als fehlender Auszug zählen –
/// der laufende Monat und von Hand geführte Konten (Bargeld: noch nicht gezählt).
pub fn zeitraeume(zeilen: &[KontoMonat]) -> Gruppe {
    let punkte = zeilen
        .iter()
        .filter(|z| !auszug_fehlt(z))
        .filter_map(|z| {
            let (von, bis) = z.offen?;
            let was = if z.konto.von_hand() {
                "noch nicht gezählt"
            } else {
                "noch ohne Kontoauszug"
            };
            Some(Punkt {
                text: format!("{} · {}", z.konto.name, zeitraum_text(von, bis)),
                zusatz: was.into(),
                betrag: None,
                umsatz_id: None,
                sprung: Some(sprung(
                    "Konto ansehen",
                    "geld",
                    Some("konten"),
                    Some(z.konto.id),
                )),
            })
        })
        .collect();
    gruppe(
        "zeitraeume",
        "Offene Zeiträume",
        "Tage ohne Nachweis: Der Stand dort ist vorläufig.",
        "Jeder Tag ist durch einen Auszug oder eine Zählung belegt.",
        punkte,
        None,
    )
}

/// Fehlende Auszüge: Monat vorbei, Konto mit Kontoauszügen, Monatsende nicht belegt.
pub fn auszuege(zeilen: &[KontoMonat]) -> Gruppe {
    let punkte = zeilen
        .iter()
        .filter(|z| auszug_fehlt(z))
        .map(|z| {
            let seit = match (z.im_monat.last(), &z.davor) {
                (Some(v), _) => format!(
                    "letzter Nachweis bis {}",
                    datum::anzeigen_kurz(v.nachweis.bis)
                ),
                (None, Some(n)) => format!("letzter Nachweis bis {}", datum::anzeigen_kurz(n.bis)),
                (None, None) => "noch kein Nachweis".into(),
            };
            Punkt {
                text: format!(
                    "{} · Auszug bis {} fehlt",
                    z.konto.name,
                    datum::anzeigen_kurz(z.monat.letzter())
                ),
                zusatz: seit,
                betrag: None,
                umsatz_id: None,
                sprung: Some(sprung(
                    "Konto ansehen",
                    "geld",
                    Some("konten"),
                    Some(z.konto.id),
                )),
            }
        })
        .collect();
    gruppe(
        "auszuege",
        "Fehlende Kontoauszüge",
        "Konten mit Kontoauszug, deren Monatsende noch nicht belegt ist.",
        "Alle Kontoauszüge sind da.",
        punkte,
        Some(sprung("Zum Eingang", "eingang", None, None)),
    )
}

/// Alle Gruppen eines Monats in fester Reihenfolge.
pub fn gruppen(
    h: &Haushalt,
    monat: Monat,
    zeilen: &[KontoMonat],
    heute: Tag,
) -> Ergebnis<Vec<Gruppe>> {
    let bis = monat.letzter().min(heute);
    let filter = Filter::zeitraum(monat.erster(), bis);
    let auswahl = summen::auswaehlen(h, &filter)?;
    let konten: HashMap<i64, (String, String)> = stand::konten(h)?
        .into_iter()
        .map(|(k, _)| (k.id, (k.name, k.waehrung)))
        .collect();
    let im_monat: HashSet<i64> = zeilen.iter().map(|z| z.konto.id).collect();
    let kategorien: HashMap<i64, String> = auswahl
        .kategorien
        .iter()
        .map(|k| (k.id, k.pfad.clone()))
        .collect();
    let beleg_ab = Cent::new(super::zahl_einstellung(h, super::EINSTELLUNG_BELEG_AB)?);
    let mit_beleg: HashSet<i64> = {
        let mut stmt = h.conn.prepare(
            "SELECT DISTINCT b.umsatz_id FROM umsatz_beleg b JOIN umsatz u ON u.id = b.umsatz_id
             WHERE u.datum BETWEEN ?1 AND ?2",
        )?;
        stmt.query_map(params![datum::iso(monat.erster()), datum::iso(bis)], |r| {
            r.get(0)
        })?
        .collect::<Result<_, _>>()?
    };
    let ohne_beleg_pflicht: HashSet<i64> = {
        let mut stmt = h.conn.prepare(
            "SELECT id FROM umsatz WHERE datum BETWEEN ?1 AND ?2
               AND (COALESCE(mandatsreferenz, '') <> '' OR COALESCE(glaeubiger_id, '') <> ''
                    OR id IN (SELECT umsatz_id FROM plan_erfuellung WHERE planposten_id IS NOT NULL))",
        )?;
        stmt.query_map(params![datum::iso(monat.erster()), datum::iso(bis)], |r| {
            r.get(0)
        })?
        .collect::<Result<_, _>>()?
    };

    let mut ohne = Vec::new();
    let mut vorschlaege = Vec::new();
    let mut umbuchungen = Vec::new();
    let mut belege = Vec::new();
    let mut vormerkungen = Vec::new();
    // Die Auswahl ist neueste zuerst; im Abschluss lesen wir den Monat von vorn.
    let mut umsaetze: Vec<_> = auswahl
        .umsaetze
        .iter()
        .filter(|u| im_monat.contains(&u.konto_id))
        .collect();
    umsaetze.sort_by(|a, b| a.datum.cmp(&b.datum).then(a.id.cmp(&b.id)));
    for u in umsaetze {
        let (konto, waehrung) = konten
            .get(&u.konto_id)
            .cloned()
            .unwrap_or_else(|| (String::new(), "EUR".into()));
        let wer = if u.gegenpartei.trim().is_empty() {
            u.zweck.clone()
        } else {
            u.gegenpartei.clone()
        };
        let posten: Vec<_> = auswahl
            .posten
            .iter()
            .filter(|p| p.umsatz_id == u.id)
            .collect();
        let umbuchung = posten.iter().any(|p| p.umbuchung);
        let punkt = |zusatz: String| Punkt {
            text: format!("{} · {wer}", datum::anzeigen_kurz(u.datum)),
            zusatz,
            betrag: Some(stand::betrag(u.betrag, &waehrung)),
            umsatz_id: Some(u.id),
            sprung: buchung_ansehen(u.id),
        };
        if u.stufe == "vorgemerkt" {
            vormerkungen.push(punkt(konto.clone()));
        }
        if umbuchung {
            if u.gegenbuchung_id.is_none() {
                umbuchungen.push(punkt(konto.clone()));
            }
            continue;
        }
        if posten.iter().any(|p| p.kategorie_id.is_none()) {
            ohne.push(punkt(konto.clone()));
        } else if u.herkunft == Some(Herkunft::Vorschlag) {
            let k = u
                .kategorie_id
                .and_then(|k| kategorien.get(&k).cloned())
                .unwrap_or_default();
            vorschlaege.push(punkt(format!("Vorschlag: {k}")));
        }
        if u.betrag.ist_negativ()
            && u.betrag.betrag() >= beleg_ab
            && beleg_ab > Cent::NULL
            && !mit_beleg.contains(&u.id)
            && !ohne_beleg_pflicht.contains(&u.id)
        {
            belege.push(punkt(konto.clone()));
        }
    }
    let buchungen = Some(sprung(
        "Buchungen zuordnen",
        "geld",
        Some("buchungen"),
        None,
    ));
    Ok(vec![
        auszuege(zeilen),
        zeitraeume(zeilen),
        gruppe(
            "ohne_kategorie",
            "Buchungen ohne Kategorie",
            "Zählen in den Summen unter „ohne Kategorie“.",
            "Alle Buchungen haben eine Kategorie.",
            ohne,
            buchungen.clone(),
        ),
        gruppe(
            "vorschlaege",
            "Kategorie nur vorgeschlagen",
            "Zählen schon unter dem Vorschlag, bis jemand ihn bestätigt.",
            "Keine offenen Vorschläge.",
            vorschlaege,
            buchungen.clone(),
        ),
        gruppe(
            "umbuchungen",
            "Umbuchungen ohne Gegenstück",
            "Als Umbuchung markiert, aber die Gegenbuchung auf dem anderen Konto fehlt.",
            "Jede Umbuchung hat ihr Gegenstück.",
            umbuchungen,
            buchungen,
        ),
        gruppe(
            "belege",
            "Fehlende Belege",
            &format!(
                "Ausgaben ab {} ohne Dokument; Lastschriften, geplante feste Zahlungen und Umbuchungen zählen nicht.",
                beleg_ab.anzeigen()
            ),
            "Zu allen größeren Ausgaben gibt es einen Beleg.",
            belege,
            Some(sprung("Zum Eingang", "eingang", None, None)),
        ),
        gruppe(
            "vormerkungen",
            "Nur vorgemerkt",
            "Noch nicht von der Bank gebucht; der nächste Auszug bestätigt sie.",
            "Keine Vormerkungen.",
            vormerkungen,
            Some(sprung("Zu den Buchungen", "geld", Some("buchungen"), None)),
        ),
    ])
}
