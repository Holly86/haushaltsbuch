//! Rechenstellen. Jede angezeigte Zahl hat hier genau eine Funktion, die sie rechnet.
//! Keine Ansicht summiert selbst (Grundsatz B3.1). Jede Kennzahl bringt ihren Rechenweg mit (B3.2).

use crate::datei::Haushalt;
use crate::datum::{self, Tag};
use crate::fehler::Ergebnis;
use crate::geld::{BetragAnzeige, Cent};
use crate::kurse::{self, Kurs};
use rusqlite::params;
use serde::Serialize;

/// Eindeutige Namen der Kennzahlen. Dieselbe Zahl hat überall denselben Namen,
/// damit der Test „gleiche Zahl = gleicher Wert“ sie wiederfindet.
pub mod schluessel {
    pub const AUF_ALLEN_KONTEN: &str = "auf_allen_konten";
    pub fn kontostand(konto_id: i64) -> String {
        format!("kontostand:{konto_id}")
    }
    /// T4: Euro-Gegenwert eines Kontos in Fremdwährung.
    pub fn gegenwert(konto_id: i64) -> String {
        format!("gegenwert:{konto_id}")
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct RechenZeile {
    pub text: String,
    pub betrag: BetragAnzeige,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Kennzahl {
    pub schluessel: String,
    pub titel: String,
    pub betrag: BetragAnzeige,
    pub rechenweg: Vec<RechenZeile>,
    /// Kurze Erläuterung unter der Zahl, z. B. „bis Gehalt am 15.12.“ (AP5). Meist leer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub untertitel: Option<String>,
}

/// Kontostand am Ende des Stichtags: Anfangssaldo + alle Umsätze bis einschließlich Stichtag,
/// vorgemerkte eingeschlossen. Der Stand steht in der Währung des Kontos („250,00 USD“);
/// den Euro-Gegenwert rechnet [`euro_gegenwert`].
pub fn kontostand(h: &Haushalt, konto_id: i64, stichtag: Tag) -> Ergebnis<Kennzahl> {
    let (name, anfangsdatum, anfang, waehrung): (String, String, i64, String) = h.conn.query_row(
        "SELECT name, anfangsdatum, anfangssaldo_cent, waehrung FROM konto WHERE id = ?1",
        params![konto_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let (summe, anzahl, vorgemerkt): (i64, i64, i64) = h.conn.query_row(
        "SELECT COALESCE(SUM(betrag_cent), 0), COUNT(*),
                COALESCE(SUM(CASE WHEN stufe = 'vorgemerkt' THEN betrag_cent END), 0)
         FROM umsatz WHERE konto_id = ?1 AND datum <= ?2",
        params![konto_id, datum::iso(stichtag)],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let anfang = Cent::new(anfang);
    let summe = Cent::new(summe);
    let anfang_text = datum::lesen(&anfangsdatum)
        .map(datum::anzeigen)
        .unwrap_or(anfangsdatum);
    let betrag = |c: Cent| kurse::betrag_in(c, &waehrung);
    let mut rechenweg = vec![
        RechenZeile {
            text: format!("Anfangssaldo am {anfang_text}"),
            betrag: betrag(anfang),
        },
        RechenZeile {
            text: format!("{anzahl} Umsätze bis {}", datum::anzeigen(stichtag)),
            betrag: betrag(summe),
        },
    ];
    if vorgemerkt != 0 {
        rechenweg.push(RechenZeile {
            text: "davon vorgemerkt (schon enthalten)".into(),
            betrag: betrag(Cent::new(vorgemerkt)),
        });
    }
    Ok(Kennzahl {
        schluessel: schluessel::kontostand(konto_id),
        titel: name,
        betrag: betrag(anfang + summe),
        rechenweg,
        untertitel: None,
    })
}

// ── T4: Fremdwährung ────────────────────────────────────────────────────────

fn waehrung_des_kontos(h: &Haushalt, konto_id: i64) -> Ergebnis<String> {
    Ok(h.conn.query_row(
        "SELECT waehrung FROM konto WHERE id = ?1",
        params![konto_id],
        |r| r.get(0),
    )?)
}

/// Ist der Kurs am Stichtag älter als eingestellt (`kurse.vorlaeufig_ab_tagen`, Standard 7)?
/// Genau so viele Tage alt ist noch in Ordnung; erst ein Tag mehr macht den Gegenwert vorläufig.
pub fn kurs_ist_alt(h: &Haushalt, kurs: &Kurs, stichtag: Tag) -> Ergebnis<bool> {
    Ok((stichtag - kurs.tag).whole_days() > kurse::vorlaeufig_ab_tagen(h)?)
}

/// Stand eines Kontos in Fremdwährung, umgerechnet in Euro.
struct Umgerechnet {
    waehrung: String,
    stand: Kennzahl,
    euro: Cent,
    kurs: Kurs,
    alt: bool,
}

/// `None`: Das Konto führt Euro, oder es gibt bis zum Stichtag keinen Kurs für seine Währung.
fn umgerechnet(h: &Haushalt, konto_id: i64, stichtag: Tag) -> Ergebnis<Option<Umgerechnet>> {
    let waehrung = waehrung_des_kontos(h, konto_id)?;
    if waehrung == "EUR" {
        return Ok(None);
    }
    let Some(kurs) = kurse::kurs_am(h, &waehrung, stichtag)? else {
        return Ok(None);
    };
    let stand = kontostand(h, konto_id, stichtag)?;
    Ok(Some(Umgerechnet {
        euro: kurse::umrechnen(Cent::new(stand.betrag.cent), kurs.euro_millionstel),
        alt: kurs_ist_alt(h, &kurs, stichtag)?,
        waehrung,
        stand,
        kurs,
    }))
}

fn alt_text(h: &Haushalt, u: &Umgerechnet) -> Ergebnis<String> {
    Ok(format!(
        "vorläufig: Kurs für {} vom {} ist älter als {}",
        u.waehrung,
        datum::anzeigen(u.kurs.tag),
        kurse::tage_text(kurse::vorlaeufig_ab_tagen(h)?)
    ))
}

/// Euro-Gegenwert eines Kontos in Fremdwährung am Stichtag: Stand × jüngster belegter Kurs bis
/// zum Stichtag, auf ganze Cent kaufmännisch gerundet (siehe `kurse::umrechnen`). Der Rechenweg
/// nennt Kurs, Datum und Quelle. Ist der Kurs älter als eingestellt, sagt der Untertitel
/// „vorläufig“. `None` für Euro-Konten und wenn es bis zum Stichtag keinen Kurs gibt – dann gibt
/// es ehrlich keine Zahl.
pub fn euro_gegenwert(h: &Haushalt, konto_id: i64, stichtag: Tag) -> Ergebnis<Option<Kennzahl>> {
    let Some(u) = umgerechnet(h, konto_id, stichtag)? else {
        return Ok(None);
    };
    let untertitel = if u.alt { Some(alt_text(h, &u)?) } else { None };
    Ok(Some(Kennzahl {
        schluessel: schluessel::gegenwert(konto_id),
        titel: format!("{} in Euro", u.stand.titel),
        betrag: u.euro.into(),
        rechenweg: vec![
            RechenZeile {
                text: format!("Stand am {} in {}", datum::anzeigen(stichtag), u.waehrung),
                betrag: u.stand.betrag.clone(),
            },
            RechenZeile {
                text: format!(
                    "umgerechnet mit {} ({}), auf ganze Cent gerundet",
                    kurse::kurs_text(&u.waehrung, u.kurs.euro_millionstel),
                    u.kurs.beleg()
                ),
                betrag: u.euro.into(),
            },
        ],
        untertitel,
    }))
}

/// Summe aller Kontostände in Euro. Rechnet über `kontostand`, nicht über einen eigenen Weg.
///
/// Konten in Fremdwährung zählen mit ihrem Euro-Gegenwert mit, wenn es bis zum Stichtag einen
/// belegten Kurs gibt; die Zeile im Rechenweg nennt dann Kurs, Datum und Quelle. Ohne Kurs werden
/// sie **nicht** addiert: Sie stehen mit ihrer Währung als „nicht enthalten“ im Rechenweg, und
/// der Untertitel sagt es. Ist ein Kurs älter als eingestellt, heißt die Summe „vorläufig“.
pub fn auf_allen_konten(h: &Haushalt, stichtag: Tag) -> Ergebnis<Kennzahl> {
    let mut stmt = h
        .conn
        .prepare("SELECT id, waehrung FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    let konten: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut rechenweg = Vec::new();
    let mut summe = Cent::NULL;
    let mut ohne_kurs: Vec<String> = Vec::new();
    let mut umgerechnete: Vec<String> = Vec::new();
    let mut vorlaeufig: Vec<String> = Vec::new();
    for (id, waehrung) in konten {
        if waehrung == "EUR" {
            let k = kontostand(h, id, stichtag)?;
            summe += Cent::new(k.betrag.cent);
            rechenweg.push(RechenZeile {
                text: k.titel,
                betrag: k.betrag,
            });
            continue;
        }
        match umgerechnet(h, id, stichtag)? {
            Some(u) => {
                summe += u.euro;
                if u.alt {
                    let text = alt_text(h, &u)?;
                    if !vorlaeufig.contains(&text) {
                        vorlaeufig.push(text);
                    }
                }
                umgerechnete.push(u.waehrung.clone());
                rechenweg.push(RechenZeile {
                    text: format!(
                        "{}: {} × {} € ({}){}",
                        u.stand.titel,
                        u.stand.betrag.text,
                        kurse::kurs_zahl(u.kurs.euro_millionstel),
                        u.kurs.beleg(),
                        if u.alt { " – vorläufig" } else { "" }
                    ),
                    betrag: u.euro.into(),
                });
            }
            None => {
                let k = kontostand(h, id, stichtag)?;
                rechenweg.push(RechenZeile {
                    text: format!(
                        "{} – nicht enthalten (in {waehrung}, kein Kurs hinterlegt)",
                        k.titel
                    ),
                    betrag: k.betrag,
                });
                ohne_kurs.push(waehrung);
            }
        }
    }
    let waehrungen = |liste: &[String]| {
        let mut w: Vec<&str> = liste.iter().map(String::as_str).collect();
        w.sort_unstable();
        w.dedup();
        w.join(", ")
    };
    let konten_text = |n: usize| if n == 1 { "1 Konto" } else { "Konten" };
    let mut teile = vorlaeufig;
    if !umgerechnete.is_empty() {
        teile.push(match umgerechnete.len() {
            1 => format!("mit 1 Konto in {} (umgerechnet)", waehrungen(&umgerechnete)),
            n => format!(
                "mit {n} {} in {} (umgerechnet)",
                konten_text(n),
                waehrungen(&umgerechnete)
            ),
        });
    }
    if !ohne_kurs.is_empty() {
        teile.push(match ohne_kurs.len() {
            1 => format!(
                "ohne 1 Konto in {} (nicht umgerechnet)",
                waehrungen(&ohne_kurs)
            ),
            n => format!(
                "ohne {n} {} in {} (nicht umgerechnet)",
                konten_text(n),
                waehrungen(&ohne_kurs)
            ),
        });
    }
    Ok(Kennzahl {
        schluessel: schluessel::AUF_ALLEN_KONTEN.into(),
        titel: "Auf allen Konten".into(),
        betrag: summe.into(),
        rechenweg,
        untertitel: (!teile.is_empty()).then(|| teile.join(" · ")),
    })
}
