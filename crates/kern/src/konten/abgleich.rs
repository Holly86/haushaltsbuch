//! Stand eines Kontos mit der Banking-App abgleichen (Schritt 10 · C).
//!
//! Wer nur Exporte einer Banking-App einliest, hat keine Kontoauszüge – und damit bisher keinen
//! Nachweis und oft einen falschen Anfangsstand. Ein **Abgleich** hält fest: „Am Tag X stand das
//! Konto laut Banking-App auf Y“ (Stand am Ende des Tages, Umsätze dieses Tages eingeschlossen).
//!
//! - Ein Abgleich, der zum gerechneten Stand passt, ist ein **Nachweis** der Art „laut
//!   Banking-App“. Er ist schwächer als ein Kontoauszug: Bei gleichem Tag zählt der Kontoauszug,
//!   und ein Abgleich, der einem Kontoauszug widerspricht, gilt nicht ([`Zustand::AuszugGilt`]).
//!   Die eine Regel für „belegt bis“ ist [`nachweis`]; „vorläufig“ bleibt `rechnen::vorlaeufig`.
//! - Solange **kein Kontoauszug** vorliegt, ist der Anfangsstand nicht belegt. Der erste Abgleich
//!   eines Kontos mit Anfangsstand 0 rechnet ihn zurück ([`anfangsstand`]): Stand laut
//!   Banking-App minus alle Umsätze bis zu diesem Tag. Dieser Abgleich ist der „Anker“; kommen
//!   später ältere Umsätze dazu, zieht [`nachziehen`] den Anfangsstand nach, sodass der Stand am
//!   Tag des Abgleichs bleibt, wie die Bank ihn nannte.
//! - Weicht ein Abgleich vom gerechneten Stand ab, steht die Differenz als Achtung da
//!   ([`Abweichung`]) – mit Hilfen: Zeitraum seit dem letzten passenden Nachweis, doppelte
//!   Umsätze, vorgemerkte Umsätze, längere Strecken ohne Umsätze. „Anfangsstand anpassen“ gibt es
//!   nur ohne Kontoauszug; frühere Abgleiche, die danach nicht mehr passen, gelten als überholt.
//!
//! Gerechnet wird nur hier und in `rechnen::kontostand`; alle Beträge sind ganze Cent in der
//! Währung des Kontos.

use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{self, Kennzahl, RechenZeile};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen, kurse};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use time::{Duration, OffsetDateTime};

/// Aufgabe „Stand von <Konto> abgleichen“ nach dem ersten Einlesen (eine je Konto).
pub const ART_ABGLEICHEN: &str = "konten.abgleichen";
/// Aufgabe „Stand von <Konto> wieder abgleichen“ (Erinnerung nach Frist).
pub const ART_ERINNERN: &str = "konten.abgleich_erinnern";
/// Aufgabe „Stand von <Konto> weicht ab“.
pub const ART_ABWEICHUNG: &str = "konten.abgleich_abweichung";
/// Einstellung: an einen neuen Abgleich erinnern, sobald das Konto „vorläufig“ wird
/// (`vorlaeufig`, Standard) oder gar nicht (`aus`). Die Frist selbst ist
/// [`rechnen::EINSTELLUNG_VORLAEUFIG`] – eine Frist für „vorläufig“ und Erinnerung.
pub const EINSTELLUNG_ERINNERN: &str = "konten.abgleich_erinnerung";
/// Bis Version 0.10.0 gab es eine eigene Frist in Tagen (0 = aus). Der Wert bleibt in älteren
/// Dateien stehen; gelesen wird davon nur noch „0“ als „nicht erinnern“.
const EINSTELLUNG_ERINNERN_ALT: &str = "konten.abgleich_erinnern_tage";
/// Ab so vielen Tagen ohne Umsatz nennt die Hilfe eine Strecke als mögliche Lücke.
pub const LUECKE_AB_TAGEN: i64 = 10;

/// Antworten im Dialog, wenn der Stand nicht passt.
pub const ANPASSEN: &str = "anpassen";
pub const SPAETER: &str = "spaeter";

/// Namen der Kennzahlen dieses Moduls.
pub mod schluessel {
    use crate::datum::{self, Tag};

    /// Gerechneter Stand an einem Tag. Für heute derselbe Name wie in der Kontenliste.
    pub fn gerechnet(konto_id: i64, tag: Tag, heute: Tag) -> String {
        if tag == heute {
            crate::rechnen::schluessel::kontostand(konto_id)
        } else {
            format!("kontostand:{konto_id}:{}", datum::iso(tag))
        }
    }
    pub fn laut_bank(konto_id: i64, tag: Tag) -> String {
        format!("abgleich_stand:{konto_id}:{}", datum::iso(tag))
    }
    pub fn differenz(konto_id: i64, tag: Tag) -> String {
        format!("abgleich_differenz:{konto_id}:{}", datum::iso(tag))
    }
    pub fn anfangsstand(konto_id: i64) -> String {
        format!("anfangsstand:{konto_id}")
    }
}

// ── Nachweis: Kontoauszug oder Banking-App ──────────────────────────────────

/// Art eines Nachweises. Rangfolge: Kontoauszug vor Banking-App.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NachweisArt {
    Kontoauszug,
    BankingApp,
}

impl NachweisArt {
    /// „durch Kontoauszug“ / „laut Banking-App“
    pub fn belegt_text(self) -> &'static str {
        match self {
            NachweisArt::Kontoauszug => "durch Kontoauszug",
            NachweisArt::BankingApp => "laut Banking-App",
        }
    }
}

/// Der jüngste Nachweis eines Kontos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nachweis {
    pub bis: Tag,
    pub art: NachweisArt,
}

/// Letzter Tag, den ein Kontoauszug (oder ein gezählter Bestand) belegt.
pub fn auszug_bis(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Tag>> {
    let bis: Option<String> = h.conn.query_row(
        "SELECT MAX(bis) FROM nachweis WHERE konto_id = ?1",
        params![konto_id],
        |r| r.get(0),
    )?;
    Ok(bis.as_deref().and_then(datum::lesen))
}

/// Die eine Regel für „belegt bis“: der jüngste Nachweis beider Arten. Ein Abgleich zählt nur,
/// wenn er zum gerechneten Stand passt; bei gleichem Tag gewinnt der Kontoauszug.
pub fn nachweis(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Nachweis>> {
    let auszug = auszug_bis(h, konto_id)?;
    let app = bewertet(h, konto_id, auszug)?
        .into_iter()
        .filter(|b| b.zustand == Zustand::Passt)
        .map(|b| b.zeile.datum)
        .max();
    Ok(match (auszug, app) {
        (Some(a), Some(b)) if b > a => Some(Nachweis {
            bis: b,
            art: NachweisArt::BankingApp,
        }),
        (Some(a), _) => Some(Nachweis {
            bis: a,
            art: NachweisArt::Kontoauszug,
        }),
        (None, Some(b)) => Some(Nachweis {
            bis: b,
            art: NachweisArt::BankingApp,
        }),
        (None, None) => None,
    })
}

/// Nur der Tag von [`nachweis`] – für Stellen, die „vorläufig“ bestimmen.
pub fn nachweis_bis(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Tag>> {
    Ok(nachweis(h, konto_id)?.map(|n| n.bis))
}

// ── Gespeicherte Abgleiche und ihre Bewertung ───────────────────────────────

#[derive(Clone, Debug)]
struct Zeile {
    id: i64,
    datum: Tag,
    stand: Cent,
    anker: bool,
    ueberholt: bool,
}

/// Wie ein Abgleich zum gerechneten Stand steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Zustand {
    /// Gerechneter Stand = Stand laut Banking-App: ein Nachweis.
    Passt,
    /// Weicht ab und kein Kontoauszug reicht bis zu diesem Tag: Achtung.
    Abweichung,
    /// Weicht ab, aber ein Kontoauszug belegt diesen Tag schon: Der Kontoauszug gilt.
    AuszugGilt,
    /// Der Anfangsstand wurde später aus einem anderen Abgleich neu gerechnet.
    Ueberholt,
}

#[derive(Clone, Debug)]
struct Bewertet {
    zeile: Zeile,
    /// Stand laut Banking-App minus gerechneter Stand.
    differenz: Cent,
    zustand: Zustand,
}

fn zeilen(h: &Haushalt, konto_id: i64) -> Ergebnis<Vec<Zeile>> {
    let mut stmt = h.conn.prepare_cached(
        "SELECT id, datum, stand_cent, anker, status FROM konto_abgleich
         WHERE konto_id = ?1 ORDER BY datum, id",
    )?;
    let roh: Vec<(i64, String, i64, bool, String)> = stmt
        .query_map(params![konto_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(roh
        .into_iter()
        .filter_map(|(id, tag, stand, anker, status)| {
            Some(Zeile {
                id,
                datum: datum::lesen(&tag)?,
                stand: Cent::new(stand),
                anker,
                ueberholt: status == "ueberholt",
            })
        })
        .collect())
}

/// Gerechneter Stand am Ende des Tages – über die eine Rechenstelle `rechnen::kontostand`.
fn gerechnet(h: &Haushalt, konto_id: i64, tag: Tag) -> Ergebnis<Cent> {
    Ok(Cent::new(
        rechnen::kontostand(h, konto_id, tag)?.betrag.cent,
    ))
}

fn bewertet(h: &Haushalt, konto_id: i64, auszug: Option<Tag>) -> Ergebnis<Vec<Bewertet>> {
    let mut liste = Vec::new();
    for zeile in zeilen(h, konto_id)? {
        let differenz = zeile.stand - gerechnet(h, konto_id, zeile.datum)?;
        let zustand = if zeile.ueberholt {
            Zustand::Ueberholt
        } else if differenz == Cent::NULL {
            Zustand::Passt
        } else if auszug.is_some_and(|a| a >= zeile.datum) {
            Zustand::AuszugGilt
        } else {
            Zustand::Abweichung
        };
        liste.push(Bewertet {
            zeile,
            differenz,
            zustand,
        });
    }
    Ok(liste)
}

/// Schritt 10 · B2b: die Abgleiche, die beim Monatsabschluss als Nachweis „laut Banking-App“
/// zählen – (Tag, Stand laut Banking-App), ältester zuerst. Passende belegen; abweichende zeigt der
/// Abschluss als Differenz. Nicht dabei: überholte Abgleiche und abweichende, bis zu deren Tag ein
/// Kontoauszug reicht (dann gilt der Auszug).
pub(crate) fn fuer_abschluss(h: &Haushalt, konto_id: i64) -> Ergebnis<Vec<(Tag, Cent)>> {
    let auszug = auszug_bis(h, konto_id)?;
    Ok(bewertet(h, konto_id, auszug)?
        .into_iter()
        .filter(|b| matches!(b.zustand, Zustand::Passt | Zustand::Abweichung))
        .map(|b| (b.zeile.datum, b.zeile.stand))
        .collect())
}

/// Kennt das Konto nur eingelesene Exporte – Umsätze aus einer Datei, aber keinen Kontoauszug?
/// Dann ist der Abgleich mit der Banking-App der passende Nachweis (Aufgabe „Stand abgleichen“),
/// und „Zu erledigen“ erinnert nicht zusätzlich an einen Kontoauszug.
pub fn nur_exporte(h: &Haushalt, konto_id: i64) -> Ergebnis<bool> {
    if auszug_bis(h, konto_id)?.is_some() {
        return Ok(false);
    }
    Ok(h.conn
        .prepare_cached(
            "SELECT 1 FROM umsatz WHERE konto_id = ?1 AND herkunft_id IS NOT NULL LIMIT 1",
        )?
        .exists(params![konto_id])?)
}

/// Gibt es für das Konto eine offene Abweichung (Achtung)?
pub fn weicht_ab(h: &Haushalt, konto_id: i64) -> Ergebnis<bool> {
    let auszug = auszug_bis(h, konto_id)?;
    Ok(bewertet(h, konto_id, auszug)?
        .iter()
        .any(|b| b.zustand == Zustand::Abweichung))
}

// ── Konto ───────────────────────────────────────────────────────────────────

struct Konto {
    id: i64,
    name: String,
    waehrung: String,
    zugang: String,
    aktiv: bool,
    anfangsdatum: Option<Tag>,
    anfang: Cent,
}

impl Konto {
    fn betrag(&self, c: Cent) -> BetragAnzeige {
        kurse::betrag_in(c, &self.waehrung)
    }
    fn text(&self, c: Cent) -> String {
        self.betrag(c).text
    }
}

fn konto(h: &Haushalt, konto_id: i64) -> Ergebnis<Konto> {
    h.conn
        .query_row(
            "SELECT id, name, waehrung, zugang, aktiv, anfangsdatum, anfangssaldo_cent
             FROM konto WHERE id = ?1",
            params![konto_id],
            |r| {
                let anfang: String = r.get(5)?;
                Ok(Konto {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    waehrung: r.get(2)?,
                    zugang: r.get(3)?,
                    aktiv: r.get(4)?,
                    anfangsdatum: datum::lesen(&anfang),
                    anfang: Cent::new(r.get(6)?),
                })
            },
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gibt es nicht mehr.".into()))
}

fn erster_umsatz(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Tag>> {
    let tag: Option<String> = h.conn.query_row(
        "SELECT MIN(datum) FROM umsatz WHERE konto_id = ?1",
        params![konto_id],
        |r| r.get(0),
    )?;
    Ok(tag.as_deref().and_then(datum::lesen))
}

/// Summe und Anzahl aller Umsätze bis einschließlich `tag` (wie `rechnen::kontostand` sie zählt).
fn umsaetze_bis(h: &Haushalt, konto_id: i64, tag: Tag) -> Ergebnis<(Cent, i64)> {
    let (summe, anzahl): (i64, i64) = h.conn.query_row(
        "SELECT COALESCE(SUM(betrag_cent), 0), COUNT(*) FROM umsatz
         WHERE konto_id = ?1 AND datum <= ?2",
        params![konto_id, datum::iso(tag)],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((Cent::new(summe), anzahl))
}

fn mehrzahl(n: i64, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

// ── Anfangsstand zurückrechnen ──────────────────────────────────────────────

fn anker(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Zeile>> {
    Ok(zeilen(h, konto_id)?
        .into_iter()
        .find(|z| z.anker && !z.ueberholt))
}

/// Der Abgleich, aus dem der Anfangsstand gerade zurückgerechnet ist – nur ohne Kontoauszug.
fn wirksamer_anker(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Zeile>> {
    if auszug_bis(h, konto_id)?.is_some() {
        return Ok(None);
    }
    anker(h, konto_id)
}

/// Zusatz für die Zeile „Anfangssaldo am …“ im Rechenweg des Kontostands, wenn der Anfangsstand
/// aus einem Abgleich zurückgerechnet ist. `None`: eingetragen oder durch Kontoauszug belegt.
pub fn anfang_zusatz(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<String>> {
    Ok(wirksamer_anker(h, konto_id)?.map(|z| {
        format!(
            "zurückgerechnet aus dem Stand laut Banking-App am {}",
            datum::anzeigen(z.datum)
        )
    }))
}

/// Die eine Rechenstelle für den zurückgerechneten Anfangsstand: Stand laut Banking-App am Tag
/// des Abgleichs minus alle Umsätze bis einschließlich dieses Tages. `None`, wenn der
/// Anfangsstand nicht aus einem Abgleich stammt (oder ein Kontoauszug ihn belegt).
pub fn anfangsstand(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<Kennzahl>> {
    let Some(z) = wirksamer_anker(h, konto_id)? else {
        return Ok(None);
    };
    let k = konto(h, konto_id)?;
    let (summe, anzahl) = umsaetze_bis(h, konto_id, z.datum)?;
    let anfang = z.stand - summe;
    let am = k
        .anfangsdatum
        .map(|t| format!(" am {}", datum::anzeigen(t)))
        .unwrap_or_default();
    Ok(Some(Kennzahl {
        schluessel: schluessel::anfangsstand(konto_id),
        titel: format!("Anfangsstand{am}"),
        betrag: k.betrag(anfang),
        rechenweg: vec![
            RechenZeile {
                text: format!("Stand laut Banking-App am {}", datum::anzeigen(z.datum)),
                betrag: k.betrag(z.stand),
            },
            RechenZeile {
                text: format!(
                    "minus {} bis {}",
                    mehrzahl(anzahl, "Umsatz", "Umsätze"),
                    datum::anzeigen(z.datum)
                ),
                betrag: k.betrag(Cent::NULL - summe),
            },
        ],
        untertitel: Some("zurückgerechnet, nicht durch einen Kontoauszug belegt".into()),
    }))
}

/// Zieht den Anfangsstand eines Kontos nach, wenn er aus einem Abgleich zurückgerechnet ist:
/// Anfangsstand = Stand laut Banking-App − Umsätze bis zu diesem Tag; das Anfangsdatum rückt vor
/// den ersten Umsatz. Ohne Anker oder mit Kontoauszug geschieht nichts. Gibt (alt, neu) zurück,
/// wenn sich der Anfangsstand geändert hat.
pub fn nachziehen(h: &Haushalt, konto_id: i64) -> Ergebnis<Option<(Cent, Cent)>> {
    h.schreibbar()?;
    let Some(z) = wirksamer_anker(h, konto_id)? else {
        return Ok(None);
    };
    let k = konto(h, konto_id)?;
    let (summe, _) = umsaetze_bis(h, konto_id, z.datum)?;
    let neu = z.stand - summe;
    let mut tag = k.anfangsdatum.unwrap_or(z.datum).min(z.datum);
    if let Some(vor) = erster_umsatz(h, konto_id)?.and_then(|e| e.previous_day()) {
        tag = tag.min(vor);
    }
    if neu == k.anfang && Some(tag) == k.anfangsdatum {
        return Ok(None);
    }
    h.conn.execute(
        "UPDATE konto SET anfangssaldo_cent = ?2, anfangsdatum = ?3 WHERE id = ?1",
        params![konto_id, neu.als_cent(), datum::iso(tag)],
    )?;
    if neu == k.anfang {
        return Ok(None);
    }
    h.protokollieren(
        Quelle::Automatik,
        "konto",
        &format!(
            "Anfangsstand von „{}“ aus dem Stand laut Banking-App am {} zurückgerechnet: {} statt {}",
            k.name,
            datum::anzeigen(z.datum),
            k.text(neu),
            k.text(k.anfang)
        ),
    )?;
    Ok(Some((k.anfang, neu)))
}

/// Nach jedem Einlesen in ein Konto (`auszug::buchen`): Anfangsstand nachziehen.
pub(crate) fn nach_dem_einlesen(h: &Haushalt, konto_id: i64) -> Ergebnis<()> {
    nachziehen(h, konto_id)?;
    Ok(())
}

/// Der Mensch hat den Anfangsstand selbst geändert: Er gilt, der Anker fällt weg.
pub(crate) fn anker_loesen(h: &Haushalt, konto_id: i64) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE konto_abgleich SET anker = 0 WHERE konto_id = ?1",
        params![konto_id],
    )?;
    Ok(())
}

/// Nach einem Kontoauszug mit Nachweis bis `bis`: Sätze zu Abgleichen, die ihm widersprechen.
/// Der Kontoauszug gilt; die Abgleiche bleiben sichtbar, zählen aber nicht.
pub(crate) fn widerspruch_zum_auszug(
    h: &Haushalt,
    konto_id: i64,
    bis: Tag,
) -> Ergebnis<Option<String>> {
    let k = konto(h, konto_id)?;
    let betroffen: Vec<String> = bewertet(h, konto_id, Some(bis))?
        .into_iter()
        .filter(|b| b.zustand == Zustand::AuszugGilt && b.zeile.datum <= bis)
        .map(|b| {
            format!(
                "{} (laut Banking-App {}, gerechnet {})",
                datum::anzeigen(b.zeile.datum),
                k.text(b.zeile.stand),
                k.text(b.zeile.stand - b.differenz)
            )
        })
        .collect();
    Ok(match betroffen.len() {
        0 => None,
        1 => Some(format!(
            "Der Abgleich vom {} passt nicht dazu – der Kontoauszug gilt.",
            betroffen[0]
        )),
        _ => Some(format!(
            "Die Abgleiche vom {} passen nicht dazu – der Kontoauszug gilt.",
            betroffen.join(" und vom ")
        )),
    })
}

// ── Abweichung mit Hilfen ───────────────────────────────────────────────────

/// Ein Hinweis, woher die Differenz kommen kann.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Kandidat {
    /// `doppelt`, `vorgemerkt` oder `luecke`
    pub art: String,
    pub text: String,
    /// Erklärt die Differenz auf den Cent.
    pub genau: bool,
}

/// Ein Abgleich, der nicht zum gerechneten Stand passt.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Abweichung {
    /// Kennung des gespeicherten Abgleichs; `None`, solange er nur geprüft ist.
    pub abgleich_id: Option<i64>,
    /// „28.11.2026“
    pub datum: String,
    /// „Gerechnet 1.200,00 €, laut Banking-App 1.150,00 € – es fehlen Umsätze für zusammen
    /// −50,00 € oder ein Umsatz ist doppelt.“
    pub satz: String,
    pub gerechnet: Kennzahl,
    pub laut_bank: Kennzahl,
    /// Stand laut Banking-App minus gerechneter Stand.
    pub differenz: Kennzahl,
    /// „Seit dem Kontoauszug bis 31.10.2026: 12 Umsätze bis 28.11.2026.“
    pub zeitraum: String,
    pub kandidaten: Vec<Kandidat>,
    /// Text, wenn nichts Auffälliges gefunden wurde.
    pub nichts_gefunden: Option<String>,
    /// „Anfangsstand anpassen“ gibt es nur ohne Kontoauszug.
    pub anpassen_moeglich: bool,
    /// Was „Anfangsstand anpassen“ tut – oder warum es nicht geht.
    pub anpassen_text: String,
}

fn abweichung(
    h: &Haushalt,
    k: &Konto,
    liste: &[Bewertet],
    b: &Bewertet,
    gespeichert: bool,
    auszug: Option<Tag>,
    heute: Tag,
) -> Ergebnis<Abweichung> {
    let tag = b.zeile.datum;
    let stand = rechnen::kontostand(h, k.id, tag)?;
    let gerechnet_cent = Cent::new(stand.betrag.cent);
    let differenz = b.differenz;
    let gerechnet = Kennzahl {
        schluessel: schluessel::gerechnet(k.id, tag, heute),
        titel: format!("Gerechnet am {}", datum::anzeigen(tag)),
        betrag: stand.betrag.clone(),
        rechenweg: stand.rechenweg,
        untertitel: None,
    };
    let laut_bank = Kennzahl {
        schluessel: schluessel::laut_bank(k.id, tag),
        titel: format!("Laut Banking-App am {}", datum::anzeigen(tag)),
        betrag: k.betrag(b.zeile.stand),
        rechenweg: vec![RechenZeile {
            text: "von Ihnen eingetragen".into(),
            betrag: k.betrag(b.zeile.stand),
        }],
        untertitel: None,
    };
    let differenz_zahl = Kennzahl {
        schluessel: schluessel::differenz(k.id, tag),
        titel: "Differenz".into(),
        betrag: k.betrag(differenz),
        rechenweg: vec![
            RechenZeile {
                text: format!("Stand laut Banking-App am {}", datum::anzeigen(tag)),
                betrag: k.betrag(b.zeile.stand),
            },
            RechenZeile {
                text: "minus gerechneter Stand".into(),
                betrag: k.betrag(Cent::NULL - gerechnet_cent),
            },
        ],
        untertitel: None,
    };

    // Zeitraum: seit dem letzten passenden Nachweis vor diesem Tag.
    let letzter_abgleich = liste
        .iter()
        .filter(|x| x.zustand == Zustand::Passt && x.zeile.datum < tag)
        .map(|x| x.zeile.datum)
        .max();
    let auszug_davor = auszug.filter(|a| *a < tag);
    let (von, seit) = match (auszug_davor, letzter_abgleich) {
        (Some(a), Some(p)) if p > a => (
            Some(p),
            format!("Seit dem passenden Abgleich vom {}", datum::anzeigen(p)),
        ),
        (Some(a), _) => (
            Some(a),
            format!("Seit dem Kontoauszug bis {}", datum::anzeigen(a)),
        ),
        (None, Some(p)) => (
            Some(p),
            format!("Seit dem passenden Abgleich vom {}", datum::anzeigen(p)),
        ),
        (None, None) => (
            None,
            match k.anfangsdatum {
                Some(a) => format!("Seit dem Anfangsdatum {}", datum::anzeigen(a)),
                None => "Seit Beginn des Kontos".into(),
            },
        ),
    };
    let von_iso = von.map(datum::iso).unwrap_or_default();
    let bis_iso = datum::iso(tag);
    let (anzahl, vorgemerkt_summe, vorgemerkt_anzahl): (i64, i64, i64) = h.conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(CASE WHEN stufe = 'vorgemerkt' THEN betrag_cent END), 0),
                COALESCE(SUM(stufe = 'vorgemerkt'), 0)
         FROM umsatz WHERE konto_id = ?1 AND datum > ?2 AND datum <= ?3",
        params![k.id, von_iso, bis_iso],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let zeitraum = format!(
        "{seit}: {} bis {}.",
        mehrzahl(anzahl, "Umsatz", "Umsätze"),
        datum::anzeigen(tag)
    );

    let mut kandidaten = Vec::new();
    // Doppelte: gleicher Tag, gleicher Betrag, gleiche Gegenpartei.
    let mut stmt = h.conn.prepare(
        "SELECT datum, betrag_cent, MIN(gegenpartei), COUNT(*) FROM umsatz
         WHERE konto_id = ?1 AND datum > ?2 AND datum <= ?3
         GROUP BY datum, betrag_cent, lower(trim(gegenpartei)) HAVING COUNT(*) > 1
         ORDER BY datum DESC LIMIT 5",
    )?;
    let doppelte: Vec<(String, i64, String, i64)> = stmt
        .query_map(params![k.id, von_iso, bis_iso], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    for (tag_text, cent, gegenpartei, n) in doppelte {
        // Sind n−1 davon zu viel gebucht, ist der gerechnete Stand um (n−1) × Betrag zu hoch.
        let zu_viel = Cent::new(cent.saturating_mul(n - 1));
        let genau = Cent::NULL - zu_viel == differenz;
        let wer = if gegenpartei.trim().is_empty() {
            "ohne Gegenpartei".to_string()
        } else {
            gegenpartei.trim().to_string()
        };
        kandidaten.push(Kandidat {
            art: "doppelt".into(),
            text: format!(
                "{n} × {} am {} · {wer} – ist ein Umsatz doppelt?{}",
                k.text(Cent::new(cent)),
                datum::lesen(&tag_text)
                    .map(datum::anzeigen)
                    .unwrap_or(tag_text),
                if genau {
                    " Das erklärt die Differenz genau."
                } else {
                    ""
                }
            ),
            genau,
        });
    }
    if vorgemerkt_anzahl > 0 {
        let genau = Cent::NULL - Cent::new(vorgemerkt_summe) == differenz;
        kandidaten.push(Kandidat {
            art: "vorgemerkt".into(),
            text: format!(
                "{} über zusammen {} – viele Banken zählen sie erst nach der Buchung zum Stand.{}",
                mehrzahl(
                    vorgemerkt_anzahl,
                    "vorgemerkter Umsatz",
                    "vorgemerkte Umsätze"
                ),
                k.text(Cent::new(vorgemerkt_summe)),
                if genau {
                    " Das erklärt die Differenz genau."
                } else {
                    ""
                }
            ),
            genau,
        });
    }
    // Lücken: längere Strecken ohne Umsatz zwischen Beginn und Tag des Abgleichs.
    let mut stmt = h.conn.prepare(
        "SELECT DISTINCT datum FROM umsatz
         WHERE konto_id = ?1 AND datum > ?2 AND datum <= ?3 ORDER BY datum",
    )?;
    let tage: Vec<Tag> = stmt
        .query_map(params![k.id, von_iso, bis_iso], |r| r.get::<_, String>(0))?
        .filter_map(|t| t.ok().as_deref().and_then(datum::lesen))
        .collect();
    let beginn = von.or(k.anfangsdatum).or(tage.first().copied());
    let mut luecken: Vec<(Tag, Tag, i64)> = Vec::new();
    if let Some(beginn) = beginn {
        let mut vorher = beginn;
        // Der Tag nach dem Abgleich schließt die letzte Strecke ab (der Abgleichstag zählt mit).
        let ende = tag + Duration::days(1);
        for t in tage.iter().copied().chain(std::iter::once(ende)) {
            let frei = (t - vorher).whole_days() - 1;
            if frei >= LUECKE_AB_TAGEN {
                luecken.push((vorher + Duration::days(1), t - Duration::days(1), frei));
            }
            vorher = t;
        }
    }
    luecken.sort_by_key(|l| std::cmp::Reverse(l.2));
    for (a, e, n) in luecken.into_iter().take(3) {
        kandidaten.push(Kandidat {
            art: "luecke".into(),
            text: format!(
                "Keine Umsätze vom {} bis {} ({n} Tage) – fehlt hier ein Export?",
                datum::anzeigen(a),
                datum::anzeigen(e)
            ),
            genau: false,
        });
    }
    kandidaten.sort_by_key(|x| !x.genau);

    let belegt = auszug.is_some();
    let anpassen_text = if belegt {
        "Kontoauszüge belegen den Anfangsstand – er bleibt. Die Differenz liegt an den Umsätzen seit dem letzten Nachweis.".to_string()
    } else {
        let (summe, _) = umsaetze_bis(h, k.id, tag)?;
        let neu = b.zeile.stand - summe;
        // Der neue Anfangsstand verschiebt jeden gerechneten Stand um die Differenz: Andere
        // Abgleiche passen danach nur, wenn sie heute um genau dieselbe Differenz abweichen.
        let ueberholt = liste
            .iter()
            .filter(|x| x.zeile.id != b.zeile.id && !x.zeile.ueberholt && x.differenz != differenz)
            .count();
        format!(
            "„Anfangsstand anpassen“ setzt den Anfangsstand von {} auf {}; danach passt der Stand am {}.{}",
            k.text(k.anfang),
            k.text(neu),
            datum::anzeigen(tag),
            match ueberholt {
                0 => String::new(),
                1 => " 1 anderer Abgleich passt dann nicht mehr und gilt als überholt.".into(),
                n =>
                    format!(" {n} andere Abgleiche passen dann nicht mehr und gelten als überholt."),
            }
        )
    };
    let vorzeichen = if differenz.ist_negativ() { "" } else { "+" };
    Ok(Abweichung {
        abgleich_id: gespeichert.then_some(b.zeile.id),
        datum: datum::anzeigen(tag),
        satz: format!(
            "Gerechnet {}, laut Banking-App {} – es fehlen Umsätze für zusammen {vorzeichen}{} oder ein Umsatz ist doppelt.",
            gerechnet.betrag.text,
            laut_bank.betrag.text,
            k.text(differenz),
        ),
        gerechnet,
        laut_bank,
        differenz: differenz_zahl,
        zeitraum,
        nichts_gefunden: kandidaten.is_empty().then(|| {
            "Keine doppelten Umsätze und keine längeren Strecken ohne Umsätze gefunden. Bitte die Umsätze dieses Zeitraums mit der Banking-App vergleichen.".to_string()
        }),
        kandidaten,
        anpassen_moeglich: !belegt,
        anpassen_text,
    })
}

// ── Eintragen, anpassen, löschen ────────────────────────────────────────────

/// Die Felder des Dialogs „Stand abgleichen“, so wie sie eingegeben werden.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbgleichEingabe {
    /// Deutsch, z. B. „30.11.2026“ (ISO wird auch verstanden).
    pub datum: String,
    /// z. B. „1.655,20“ oder „−402,18“
    pub stand: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AbgleichErgebnis {
    pub gespeichert: bool,
    /// Fertiger Satz für die Meldung (leer, wenn erst entschieden werden muss).
    pub text: String,
    /// Gesetzt, wenn der Stand nicht passt und noch entschieden werden muss
    /// („Anfangsstand anpassen“ oder „Später prüfen“).
    pub abweichung: Option<Abweichung>,
    pub ansicht: AbgleichAnsicht,
}

fn eingabe_pruefen(
    h: &Haushalt,
    k: &Konto,
    e: &AbgleichEingabe,
    heute: Tag,
) -> Ergebnis<(Tag, Cent)> {
    let ungueltig = |t: String| Err(Fehler::Ungueltig(t));
    if !k.aktiv {
        return ungueltig(format!("Das Konto „{}“ ist aufgelöst.", k.name));
    }
    if k.zugang == "von_hand" {
        return ungueltig(format!(
            "„{}“ wird von Hand geführt und braucht keinen Abgleich.",
            k.name
        ));
    }
    let Some(tag) = datum::lesen(&e.datum) else {
        return ungueltig("Bitte den Tag angeben, an dem der Stand galt, z. B. 30.11.2026.".into());
    };
    if tag > heute {
        return ungueltig("Der Tag liegt in der Zukunft.".into());
    }
    let beginn = match (k.anfangsdatum, erster_umsatz(h, k.id)?) {
        (Some(a), Some(u)) => Some(a.min(u)),
        (a, u) => a.or(u),
    };
    if let Some(b) = beginn
        && tag < b
    {
        return ungueltig(format!(
            "Der Tag liegt vor dem Beginn des Kontos ({}).",
            datum::anzeigen(b)
        ));
    }
    if e.stand.trim().is_empty() {
        return ungueltig("Bitte den Stand laut Banking-App eintragen, z. B. 1.250,00.".into());
    }
    let stand: Cent = e
        .stand
        .parse()
        .map_err(|f| Fehler::Ungueltig(format!("Stand laut Banking-App: {f}")))?;
    Ok((tag, stand))
}

/// Macht den Abgleich `id` zum Anker, rechnet den Anfangsstand daraus und kennzeichnet andere
/// Abgleiche, die danach nicht mehr passen, als überholt. Gibt deren Anzahl zurück.
fn anker_setzen(h: &Haushalt, konto_id: i64, id: i64) -> Ergebnis<usize> {
    h.conn.execute(
        "UPDATE konto_abgleich SET anker = (id = ?2) WHERE konto_id = ?1",
        params![konto_id, id],
    )?;
    nachziehen(h, konto_id)?;
    let mut ueberholt = 0;
    for b in bewertet(h, konto_id, None)? {
        if b.zeile.id != id && !b.zeile.ueberholt && b.differenz != Cent::NULL {
            h.conn.execute(
                "UPDATE konto_abgleich SET status = 'ueberholt' WHERE id = ?1",
                params![b.zeile.id],
            )?;
            ueberholt += 1;
        }
    }
    Ok(ueberholt)
}

fn ueberholt_satz(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => " 1 früherer Abgleich passt dazu nicht mehr und gilt als überholt.".into(),
        n => format!(" {n} frühere Abgleiche passen dazu nicht mehr und gelten als überholt."),
    }
}

/// Trägt einen Abgleich ein: „Am `datum` stand das Konto laut Banking-App auf `stand`.“
///
/// - Passt der Stand, ist der Abgleich ein Nachweis.
/// - Erster Abgleich eines Kontos ohne Kontoauszug mit Anfangsstand 0: Der Anfangsstand wird
///   zurückgerechnet.
/// - Sonst, wenn der Stand nicht passt: Ohne `entscheidung` wird nichts gespeichert; das Ergebnis
///   nennt die Abweichung mit Hilfen. [`ANPASSEN`] (nur ohne Kontoauszug) rechnet den Anfangsstand
///   aus diesem Abgleich neu, [`SPAETER`] speichert ihn mit der Abweichung („Zu erledigen“).
///
/// Ein zweiter Abgleich für denselben Tag ersetzt den ersten.
pub fn abgleichen(
    h: &Haushalt,
    konto_id: i64,
    e: &AbgleichEingabe,
    entscheidung: Option<&str>,
    heute: Tag,
) -> Ergebnis<AbgleichErgebnis> {
    eintragen(h, konto_id, e, entscheidung, "hand", heute)
}

pub(crate) fn eintragen(
    h: &Haushalt,
    konto_id: i64,
    e: &AbgleichEingabe,
    entscheidung: Option<&str>,
    herkunft: &str,
    heute: Tag,
) -> Ergebnis<AbgleichErgebnis> {
    h.schreibbar()?;
    let k = konto(h, konto_id)?;
    let (tag, stand) = eingabe_pruefen(h, &k, e, heute)?;
    if !matches!(entscheidung, None | Some(ANPASSEN) | Some(SPAETER)) {
        return Err(Fehler::Ungueltig("Diese Auswahl gibt es nicht.".into()));
    }
    let auszug = auszug_bis(h, konto_id)?;
    let schritt = h.schritt()?;
    let vorher = zeilen(h, konto_id)?;
    let erster = !vorher.iter().any(|z| !z.ueberholt && z.datum != tag);
    h.conn.execute(
        "INSERT INTO konto_abgleich(konto_id, datum, stand_cent, herkunft, angelegt)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(konto_id, datum) DO UPDATE SET stand_cent = excluded.stand_cent,
             herkunft = excluded.herkunft, angelegt = excluded.angelegt, status = 'gilt'",
        params![
            konto_id,
            datum::iso(tag),
            stand.als_cent(),
            herkunft,
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    let id: i64 = h.conn.query_row(
        "SELECT id FROM konto_abgleich WHERE konto_id = ?1 AND datum = ?2",
        params![konto_id, datum::iso(tag)],
        |r| r.get(0),
    )?;
    let tag_text = datum::anzeigen(tag);
    let stand_text = k.text(stand);

    // Ohne Kontoauszug: Der Abgleich, aus dem der Anfangsstand stammt, wird nachgezogen; der
    // erste Abgleich eines Kontos mit Anfangsstand 0 rechnet ihn zurück.
    let ist_anker = vorher.iter().any(|z| z.anker && z.datum == tag);
    let kein_anker = !vorher.iter().any(|z| z.anker && !z.ueberholt);
    let mut zurueckgerechnet = None;
    if auszug.is_none() {
        if ist_anker {
            zurueckgerechnet = nachziehen(h, konto_id)?;
        } else if kein_anker && erster && k.anfang == Cent::NULL {
            anker_setzen(h, konto_id, id)?;
            zurueckgerechnet = Some((k.anfang, konto(h, konto_id)?.anfang));
        }
    }

    let liste = bewertet(h, konto_id, auszug)?;
    let dieser = liste
        .iter()
        .find(|b| b.zeile.id == id)
        .cloned()
        .ok_or_else(|| Fehler::Ungueltig("Der Abgleich ließ sich nicht speichern.".into()))?;

    let text = if dieser.differenz == Cent::NULL {
        match zurueckgerechnet {
            Some((_, neu)) => format!(
                "Abgleich für „{}“ gespeichert: {stand_text} am {tag_text}. Der Anfangsstand ist daraus zurückgerechnet ({}). Belegt bis {tag_text} laut Banking-App.",
                k.name,
                k.text(neu)
            ),
            None => format!(
                "Der Stand von „{}“ passt: {stand_text} am {tag_text}.{}",
                k.name,
                match nachweis(h, konto_id)? {
                    Some(n) => format!(
                        " Belegt bis {} {}.",
                        datum::anzeigen(n.bis),
                        n.art.belegt_text()
                    ),
                    None => String::new(),
                }
            ),
        }
    } else {
        match entscheidung {
            None => {
                let a = abweichung(h, &k, &liste, &dieser, false, auszug, heute)?;
                // Nur geprüft: nichts bleibt gespeichert, bis entschieden ist.
                schritt.rollback()?;
                return Ok(AbgleichErgebnis {
                    gespeichert: false,
                    text: String::new(),
                    abweichung: Some(a),
                    ansicht: ansicht(h, heute)?,
                });
            }
            Some(ANPASSEN) => {
                if auszug.is_some() {
                    return Err(Fehler::Ungueltig(
                        "Kontoauszüge belegen den Anfangsstand dieses Kontos – er lässt sich nicht aus der Banking-App anpassen.".into(),
                    ));
                }
                let ueberholt = anker_setzen(h, konto_id, id)?;
                format!(
                    "Anfangsstand von „{}“ angepasst: {} statt {}. Der Stand am {tag_text} passt jetzt zur Banking-App ({stand_text}).{}",
                    k.name,
                    k.text(konto(h, konto_id)?.anfang),
                    k.text(k.anfang),
                    ueberholt_satz(ueberholt)
                )
            }
            _ => format!(
                "Abgleich für „{}“ gespeichert. Die Differenz von {} steht unter „Zu erledigen“, bis sie geklärt ist.",
                k.name,
                k.text(dieser.differenz)
            ),
        }
    };
    h.protokollieren(Quelle::Hand, "konto", &text)?;
    schritt.commit()?;
    aufgaben_aktualisieren(h, heute)?;
    Ok(AbgleichErgebnis {
        gespeichert: true,
        text,
        abweichung: None,
        ansicht: ansicht(h, heute)?,
    })
}

fn abgleich_holen(h: &Haushalt, id: i64) -> Ergebnis<(i64, Tag, Cent)> {
    let roh: Option<(i64, String, i64)> = h
        .conn
        .query_row(
            "SELECT konto_id, datum, stand_cent FROM konto_abgleich WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    roh.and_then(|(k, t, c)| Some((k, datum::lesen(&t)?, Cent::new(c))))
        .ok_or_else(|| Fehler::Ungueltig("Diesen Abgleich gibt es nicht mehr.".into()))
}

/// „Anfangsstand anpassen“ für einen gespeicherten Abgleich mit Abweichung (nur ohne Kontoauszug).
pub fn anfangsstand_anpassen(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<AbgleichErgebnis> {
    let (konto_id, tag, stand) = abgleich_holen(h, id)?;
    let k = konto(h, konto_id)?;
    eintragen(
        h,
        konto_id,
        &AbgleichEingabe {
            datum: datum::iso(tag),
            stand: stand.zahl(),
        },
        Some(ANPASSEN),
        "hand",
        heute,
    )
    .map(|mut e| {
        if e.text.starts_with("Der Stand") {
            // Die Differenz hat sich inzwischen von selbst erledigt.
            e.text = format!("Der Stand von „{}“ passt inzwischen.", k.name);
        }
        e
    })
}

/// Entfernt einen Abgleich (z. B. nach einem Tippfehler). War er der Anker, bleibt der
/// Anfangsstand, wie er ist – er gilt dann als von Hand eingetragen.
pub fn loeschen(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<AbgleichErgebnis> {
    h.schreibbar()?;
    let (konto_id, tag, stand) = abgleich_holen(h, id)?;
    let k = konto(h, konto_id)?;
    h.conn
        .execute("DELETE FROM konto_abgleich WHERE id = ?1", params![id])?;
    let text = format!(
        "Abgleich für „{}“ vom {} ({}) entfernt.",
        k.name,
        datum::anzeigen(tag),
        k.text(stand)
    );
    h.protokollieren(Quelle::Hand, "konto", &text)?;
    aufgaben_aktualisieren(h, heute)?;
    Ok(AbgleichErgebnis {
        gespeichert: true,
        text,
        abweichung: None,
        ansicht: ansicht(h, heute)?,
    })
}

/// Beim Anlegen eines Kontos mit „Stand heute laut Bank“: Der Stand ist zugleich Anfangsstand
/// und erster Abgleich (Anker). Kommen später ältere Umsätze dazu, zieht [`nachziehen`] nach.
pub(crate) fn beim_anlegen(h: &Haushalt, konto_id: i64, stand: Cent, heute: Tag) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO konto_abgleich(konto_id, datum, stand_cent, herkunft, angelegt, anker)
         VALUES (?1, ?2, ?3, 'anlegen', ?4, 1)",
        params![
            konto_id,
            datum::iso(heute),
            stand.als_cent(),
            zeit_schreiben(OffsetDateTime::now_utc())
        ],
    )?;
    Ok(())
}

/// Hält einen Abgleich ohne Prüfung fest (Beispielhaushalt und Vorschau).
pub(crate) fn festhalten(h: &Haushalt, konto_id: i64, tag: Tag, stand: Cent) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO konto_abgleich(konto_id, datum, stand_cent, herkunft, angelegt)
         VALUES (?1, ?2, ?3, 'beispiel', ?4)",
        params![
            konto_id,
            datum::iso(tag),
            stand.als_cent(),
            format!("{}T12:00:00Z", datum::iso(tag))
        ],
    )?;
    Ok(())
}

// ── Ansicht für den Kontodialog ─────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AbgleichZeile {
    pub id: i64,
    /// „28.11.2026“
    pub datum: String,
    pub stand: BetragAnzeige,
    pub stand_schluessel: String,
    pub zustand: Zustand,
    /// „passt“, „weicht um −12,00 € ab“, „weicht um −12,00 € ab – der Kontoauszug gilt“, „überholt“
    pub zustand_text: String,
    /// `gut`, `achtung` oder `neutral`
    pub ton: String,
    /// Aus diesem Abgleich ist der Anfangsstand zurückgerechnet.
    pub anker: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KontoAbgleich {
    pub konto_id: i64,
    pub name: String,
    /// Konten „von Hand“ brauchen keinen Abgleich.
    pub moeglich: bool,
    /// „Belegt bis 27.11.2026 durch Kontoauszug.“ oder „Noch kein Nachweis.“
    pub belegt_text: String,
    /// `kontoauszug`, `banking_app` oder leer.
    pub belegt_art: Option<NachweisArt>,
    /// Ein Kontoauszug belegt den Anfangsstand.
    pub anfang_belegt: bool,
    /// Ein Satz zum Anfangsstand: belegt, zurückgerechnet oder nur eingetragen.
    pub anfang_text: String,
    /// Rechenweg des zurückgerechneten Anfangsstands (sonst leer).
    pub anfang: Option<Kennzahl>,
    /// Jüngster zuerst.
    pub eintraege: Vec<AbgleichZeile>,
    /// Offene Abweichungen (Achtung), jüngste zuerst.
    pub abweichungen: Vec<Abweichung>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AbgleichAnsicht {
    pub nur_lesen: bool,
    /// Vorbelegung für das Datum im Dialog: heute, „30.11.2026“.
    pub heute: String,
    pub konten: Vec<KontoAbgleich>,
}

fn konto_ansicht(h: &Haushalt, konto_id: i64, heute: Tag) -> Ergebnis<KontoAbgleich> {
    let k = konto(h, konto_id)?;
    let auszug = auszug_bis(h, konto_id)?;
    let liste = bewertet(h, konto_id, auszug)?;
    let n = nachweis(h, konto_id)?;
    let anfang = anfangsstand(h, konto_id)?;
    let am = k
        .anfangsdatum
        .map(|t| format!(" am {}", datum::anzeigen(t)))
        .unwrap_or_default();
    let anfang_text = if auszug.is_some() {
        format!(
            "Anfangsstand {}{am} – durch Kontoauszüge belegt.",
            k.text(k.anfang)
        )
    } else if anfang.is_some() {
        format!(
            "Anfangsstand {}{am} – aus dem Stand laut Banking-App zurückgerechnet. Kommen ältere Umsätze dazu, rechnet das Programm ihn neu.",
            k.text(k.anfang)
        )
    } else if k.anfang == Cent::NULL && liste.iter().all(|b| b.zeile.ueberholt) {
        format!(
            "Anfangsstand {}{am} – noch nicht belegt. Der erste Abgleich rechnet ihn aus dem Stand laut Banking-App zurück.",
            k.text(k.anfang)
        )
    } else {
        format!(
            "Anfangsstand {}{am} – von Hand eingetragen, nicht belegt.",
            k.text(k.anfang)
        )
    };
    let mut eintraege = Vec::new();
    let mut abweichungen = Vec::new();
    for b in liste.iter().rev() {
        let (text, ton) = match b.zustand {
            Zustand::Passt => ("passt".to_string(), "gut"),
            Zustand::Abweichung => (format!("weicht um {} ab", k.text(b.differenz)), "achtung"),
            Zustand::AuszugGilt => (
                format!(
                    "weicht um {} ab – der Kontoauszug gilt",
                    k.text(b.differenz)
                ),
                "neutral",
            ),
            Zustand::Ueberholt => (
                "überholt – der Anfangsstand wurde später neu gerechnet".to_string(),
                "neutral",
            ),
        };
        eintraege.push(AbgleichZeile {
            id: b.zeile.id,
            datum: datum::anzeigen(b.zeile.datum),
            stand: k.betrag(b.zeile.stand),
            stand_schluessel: schluessel::laut_bank(konto_id, b.zeile.datum),
            zustand: b.zustand,
            zustand_text: text,
            ton: ton.into(),
            anker: b.zeile.anker && anfang.is_some(),
        });
        if b.zustand == Zustand::Abweichung {
            abweichungen.push(abweichung(h, &k, &liste, b, true, auszug, heute)?);
        }
    }
    Ok(KontoAbgleich {
        konto_id,
        name: k.name.clone(),
        moeglich: k.zugang != "von_hand" && k.aktiv,
        belegt_text: match n {
            Some(n) => format!(
                "Belegt bis {} {}.",
                datum::anzeigen(n.bis),
                n.art.belegt_text()
            ),
            None => "Noch kein Nachweis.".into(),
        },
        belegt_art: n.map(|n| n.art),
        anfang_belegt: auszug.is_some(),
        anfang_text,
        anfang,
        eintraege,
        abweichungen,
    })
}

/// Alles für den Abschnitt „Stand abgleichen“ im Kontodialog – je aktivem Konto.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<AbgleichAnsicht> {
    let mut stmt = h
        .conn
        .prepare("SELECT id FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    let ids: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut konten = Vec::new();
    for id in ids {
        konten.push(konto_ansicht(h, id, heute)?);
    }
    Ok(AbgleichAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        heute: datum::anzeigen(heute),
        konten,
    })
}

// ── Aufgaben in „Zu erledigen“ ──────────────────────────────────────────────

/// Soll „Zu erledigen“ an den nächsten Abgleich erinnern? Ja, solange die Einstellung nicht auf
/// „aus“ steht. Wer in einer älteren Datei die frühere Frist auf 0 (= aus) gestellt und die neue
/// Einstellung noch nicht angefasst hat, wird weiter nicht erinnert.
pub fn erinnern(h: &Haushalt) -> Ergebnis<bool> {
    if einstellungen::gesetzt(h, EINSTELLUNG_ERINNERN)? {
        return Ok(einstellungen::lesen(h, EINSTELLUNG_ERINNERN)?.trim() != "aus");
    }
    let alt: Option<String> = h
        .conn
        .query_row(
            "SELECT wert FROM einstellung WHERE schluessel = ?1",
            params![EINSTELLUNG_ERINNERN_ALT],
            |r| r.get(0),
        )
        .optional()?;
    Ok(alt.is_none_or(|w| w.trim() != "0"))
}

/// Ist die Erinnerung „wieder abgleichen“ fällig? Genau dann, wenn der jüngste Nachweis aus der
/// Banking-App stammt und das Konto am Stichtag „vorläufig“ ist ([`rechnen::vorlaeufig`], dieselbe
/// Regel und dieselbe Frist wie das Zeichen am Kontostand): genau `ab_tagen` Tage nach dem
/// Abgleich noch nicht, einen Tag später schon.
pub fn erinnerung_faellig(n: Nachweis, heute: Tag, ab_tagen: i64) -> bool {
    n.art == NachweisArt::BankingApp && rechnen::vorlaeufig(Some(n.bis), heute, ab_tagen)
}

/// Hält die Aufgaben dieses Moduls aktuell (aus „Zu erledigen“ gerufen) und zieht vorher die
/// zurückgerechneten Anfangsstände nach:
/// - „Stand von <Konto> abgleichen“: In das Konto wurde eingelesen, aber es gibt weder einen
///   Kontoauszug noch einen Abgleich. Eine je Konto; verschwindet mit dem ersten Nachweis.
/// - „Stand von <Konto> weicht ab“: je offener Abweichung; verschwindet, wenn sie geklärt ist.
/// - „Stand von <Konto> wieder abgleichen“: Der jüngste Nachweis stammt aus der Banking-App und
///   das Konto gilt als „vorläufig“ ([`erinnerung_faellig`]) – die Erinnerung kommt am selben Tag
///   wie das Zeichen am Stand.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let tx = h.schritt()?;
    let erinnern = erinnern(h)?;
    let ab_tagen = rechnen::vorlaeufig_ab_tagen(h)?;
    let mut stmt = h.conn.prepare(
        "SELECT k.id, k.name, k.waehrung,
                EXISTS (SELECT 1 FROM umsatz u WHERE u.konto_id = k.id AND u.herkunft_id IS NOT NULL)
         FROM konto k
         WHERE k.aktiv = 1 AND k.zugang IN ('auszug', 'import')
         ORDER BY k.sortierung, k.id",
    )?;
    let konten: Vec<(i64, String, String, bool)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut aktuell = HashSet::new();
    for (id, name, waehrung, eingelesen) in konten {
        nachziehen(h, id)?;
        let auszug = auszug_bis(h, id)?;
        let liste = bewertet(h, id, auszug)?;
        let bezug = || {
            Some(Bezug {
                art: "konto".into(),
                id,
            })
        };
        if eingelesen && auszug.is_none() && liste.iter().all(|b| b.zeile.ueberholt) {
            let s = format!("{ART_ABGLEICHEN}:konto:{id}");
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &s,
                    art: ART_ABGLEICHEN,
                    titel: &format!("Stand von {name} abgleichen"),
                    text: "Für dieses Konto gibt es Umsätze, aber noch keinen Nachweis: Der gerechnete Stand kann vom Stand bei der Bank abweichen. Konto öffnen, unter „Stand abgleichen“ den Stand laut Banking-App eintragen – das Programm rechnet den Anfangsstand daraus zurück.",
                    wichtig: false,
                    faellig: None,
                    bezug: bezug(),
                    antworten: vec![Antwort {
                        kennung: "nein".into(),
                        text: "Nicht nötig".into(),
                    }],
                },
                false,
            )?;
            aktuell.insert(s);
        }
        for b in liste.iter().filter(|b| b.zustand == Zustand::Abweichung) {
            let s = format!(
                "{ART_ABWEICHUNG}:konto:{id}:{}:{}",
                datum::iso(b.zeile.datum),
                b.zeile.stand.als_cent()
            );
            let betrag = |c: Cent| kurse::betrag_in(c, &waehrung).text;
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &s,
                    art: ART_ABWEICHUNG,
                    titel: &format!("Stand von {name} weicht ab"),
                    text: &format!(
                        "Am {} gerechnet {}, laut Banking-App {} – Differenz {}. Es fehlen Umsätze oder ein Umsatz ist doppelt. Das Konto zeigt, wo es sich zu suchen lohnt.",
                        datum::anzeigen(b.zeile.datum),
                        betrag(b.zeile.stand - b.differenz),
                        betrag(b.zeile.stand),
                        betrag(b.differenz)
                    ),
                    wichtig: true,
                    faellig: None,
                    bezug: bezug(),
                    antworten: vec![],
                },
                false,
            )?;
            aktuell.insert(s);
        }
        if erinnern
            && let Some(n) = nachweis(h, id)?
            && erinnerung_faellig(n, heute, ab_tagen)
        {
            let tage = (heute - n.bis).whole_days();
            let s = format!("{ART_ERINNERN}:konto:{id}:{}", datum::iso(n.bis));
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &s,
                    art: ART_ERINNERN,
                    titel: &format!("Stand von {name} wieder abgleichen"),
                    text: &format!(
                        "Der letzte Abgleich mit der Banking-App ist vom {} ({tage} Tage her); der Stand gilt deshalb als vorläufig. Ein neuer Abgleich zeigt, ob seitdem alle Umsätze angekommen sind.",
                        datum::anzeigen(n.bis)
                    ),
                    wichtig: false,
                    faellig: None,
                    bezug: bezug(),
                    antworten: vec![Antwort {
                        kennung: "ok".into(),
                        text: "Ist in Ordnung".into(),
                    }],
                },
                false,
            )?;
            aktuell.insert(s);
        }
    }
    for a in aufgaben::offene(h)? {
        if [ART_ABGLEICHEN, ART_ABWEICHUNG, ART_ERINNERN].contains(&a.art.as_str())
            && !aktuell.contains(&a.schluessel)
        {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests_erinnern {
    use super::*;

    fn alt_speichern(h: &Haushalt, wert: &str) {
        h.conn
            .execute(
                "INSERT INTO einstellung(schluessel, wert, geheim) VALUES (?1, ?2, 0)",
                params![EINSTELLUNG_ERINNERN_ALT, wert],
            )
            .unwrap();
    }

    /// Ältere Dateien tragen noch die frühere Frist in Tagen. Sie stört nicht: „0“ (= aus) gilt
    /// weiter als „nicht erinnern“, jede andere Zahl wird nicht mehr gelesen – es gilt die Frist
    /// für „vorläufig“. Eine bewusste Wahl in der neuen Einstellung geht vor.
    #[test]
    fn alter_gespeicherter_wert_macht_nichts_kaputt() {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        assert!(erinnern(&h).unwrap(), "Standard: erinnern");

        alt_speichern(&h, "45");
        assert!(erinnern(&h).unwrap(), "frühere Frist zählt nicht mehr");
        // Übersicht und Seite der Einstellungen kommen mit dem verwaisten Wert zurecht.
        let alle = einstellungen::uebersicht(&h).unwrap();
        assert!(
            alle.iter()
                .all(|e| e.schluessel != EINSTELLUNG_ERINNERN_ALT)
        );
        assert!(alle.iter().any(|e| e.schluessel == EINSTELLUNG_ERINNERN));

        h.conn
            .execute(
                "UPDATE einstellung SET wert = '0' WHERE schluessel = ?1",
                params![EINSTELLUNG_ERINNERN_ALT],
            )
            .unwrap();
        assert!(
            !erinnern(&h).unwrap(),
            "früher abgeschaltet bleibt abgeschaltet"
        );

        einstellungen::setzen(&h, EINSTELLUNG_ERINNERN, "vorlaeufig").unwrap();
        assert!(erinnern(&h).unwrap(), "die neue Wahl geht vor");
        einstellungen::setzen(&h, EINSTELLUNG_ERINNERN, "aus").unwrap();
        assert!(!erinnern(&h).unwrap());
    }

    #[test]
    fn faellig_nur_bei_banking_app_und_erst_nach_der_frist() {
        use time::macros::date;
        let n = |art| Nachweis {
            bis: date!(2026 - 10 - 31),
            art,
        };
        // Monatsletzter als Abgleich, Frist 20: der 20.11. ist noch in Ordnung, der 21.11. nicht.
        assert!(!erinnerung_faellig(
            n(NachweisArt::BankingApp),
            date!(2026 - 11 - 19),
            20
        ));
        assert!(!erinnerung_faellig(
            n(NachweisArt::BankingApp),
            date!(2026 - 11 - 20),
            20
        ));
        assert!(erinnerung_faellig(
            n(NachweisArt::BankingApp),
            date!(2026 - 11 - 21),
            20
        ));
        assert!(!erinnerung_faellig(
            n(NachweisArt::Kontoauszug),
            date!(2026 - 12 - 31),
            20
        ));
    }
}
