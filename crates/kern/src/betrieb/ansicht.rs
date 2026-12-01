//! Fertige Ansichten für den Reiter Steuern › Betriebe.
//!
//! Hier wird nichts Neues gerechnet: Summen kommen aus [`super::journal::euer`], offene Reste aus
//! [`super::rechnungen`], Abschreibungen aus [`super::anlagen`], die Rücklage aus
//! [`super::ruecklage`]. Alle Texte sind fertig formatiert; die Oberfläche zeigt nur an.

use super::anlagen::{self, Anlage, AnlageEingabe};
use super::journal::{self, Art, BuchungInfo, Posten, PostenEingabe, ZEILEN};
use super::rechnungen::{self, Rechnung, RechnungEingabe, Richtung, Status};
use super::ruecklage::{self, Steuer, SteuerEingabe};
use super::{Betrieb, BetriebEingabe, UstStatus, schluessel};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use serde::Serialize;

/// Kleines farbiges Etikett. `ton`: `wichtig`, `achtung`, `info`, `gut` oder `neutral`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pille {
    pub text: String,
    pub ton: String,
}

fn pille(text: impl Into<String>, ton: &str) -> Pille {
    Pille {
        text: text.into(),
        ton: ton.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wahl {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Auswahlpunkt {
    pub wert: String,
    pub text: String,
}

fn punkt(wert: impl Into<String>, text: impl Into<String>) -> Auswahlpunkt {
    Auswahlpunkt {
        wert: wert.into(),
        text: text.into(),
    }
}

/// Zwei Spalten „Name: Wert“ im Seitenpanel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fakt {
    pub name: String,
    pub wert: String,
}

fn fakt(name: &str, wert: impl Into<String>) -> Fakt {
    Fakt {
        name: name.into(),
        wert: wert.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JahrWahl {
    pub jahr: i32,
    pub text: String,
}

/// Was in den Auswahlfeldern der Formulare steht.
#[derive(Clone, Debug, Serialize)]
pub struct Auswahl {
    pub personen: Vec<Wahl>,
    pub konten: Vec<Wahl>,
    pub kredite: Vec<Wahl>,
    pub arten: Vec<Auswahlpunkt>,
    pub zeilen_ausgabe: Vec<Auswahlpunkt>,
    pub zeilen_einnahme: Vec<Auswahlpunkt>,
    pub ust_saetze: Vec<Auswahlpunkt>,
    pub monate: Vec<Auswahlpunkt>,
}

/// Eine Buchung, die sich zuordnen lässt – mit vorbereiteter Eingabe für das Formular.
#[derive(Clone, Debug, Serialize)]
pub struct BuchungZeile {
    pub umsatz_id: i64,
    pub teil_id: Option<i64>,
    pub titel: String,
    pub unter: String,
    pub betrag: BetragAnzeige,
    pub eingabe: PostenEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct Pruefall {
    pub text: String,
    pub jahre: Vec<JahrWahl>,
}

#[derive(Clone, Debug, Serialize)]
pub struct JournalZeile {
    pub id: i64,
    pub datum: String,
    pub titel: String,
    pub unter: String,
    pub art: Pille,
    /// Mit Vorzeichen, wie das Geld fließt.
    pub betrag: BetragAnzeige,
    pub fakten: Vec<Fakt>,
    pub pruefen: Option<Pruefall>,
    pub eingabe: PostenEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct EuerZeile {
    pub kennung: String,
    pub text: String,
    pub einnahme: bool,
    pub betrag: BetragAnzeige,
    pub schluessel: String,
    /// Die einzelnen Beträge dieser Zeile.
    pub posten: Vec<RechenZeile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ZahlungZeile {
    pub posten_id: i64,
    pub text: String,
    pub betrag: BetragAnzeige,
}

#[derive(Clone, Debug, Serialize)]
pub struct RechnungZeile {
    pub id: i64,
    pub titel: String,
    pub unter: String,
    pub betrag: BetragAnzeige,
    pub status: Pille,
    pub offen: Kennzahl,
    pub ist_offen: bool,
    pub aufgegeben: bool,
    pub fakten: Vec<Fakt>,
    pub zahlungen: Vec<ZahlungZeile>,
    /// Buchungen, die als Zahlung in Frage kommen (noch nirgends steuerlich gezählt).
    pub kandidaten: Vec<BuchungZeile>,
    /// Abweichend erwarteter Zahlungstag als Text für das Eingabefeld, sonst leer.
    pub erwartet: String,
    pub eingabe: RechnungEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct AnlageJahr {
    pub jahr: String,
    pub afa: BetragAnzeige,
    pub buchwert: BetragAnzeige,
}

#[derive(Clone, Debug, Serialize)]
pub struct AnlageZeile {
    pub id: i64,
    pub name: String,
    pub unter: String,
    pub kosten: BetragAnzeige,
    pub afa: Kennzahl,
    pub buchwert: Kennzahl,
    pub verlauf: Vec<AnlageJahr>,
    pub eingabe: AnlageEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct SteuerZeile {
    pub id: i64,
    pub titel: String,
    pub unter: String,
    pub betrag: BetragAnzeige,
    pub status: Pille,
    pub bezahlt: bool,
    pub kandidaten: Vec<BuchungZeile>,
    pub eingabe: SteuerEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct RuecklageSicht {
    pub kennzahlen: Vec<Kennzahl>,
    pub steuern: Vec<SteuerZeile>,
    pub hat_topf: bool,
    /// Ein Satz zum Topf: wo das Geld liegt oder dass noch keiner eingerichtet ist.
    pub topf_text: String,
    pub leer: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UstZeile {
    pub ab: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BetriebSicht {
    pub id: i64,
    pub name: String,
    pub unter: String,
    pub jahr: i32,
    pub jahr_text: String,
    pub jahre: Vec<JahrWahl>,
    pub ust_text: String,
    pub ust: Vec<UstZeile>,
    /// Gründe, warum die Zahlen vorläufig sind. Leer = nichts offen.
    pub hinweise: Vec<String>,
    pub kennzahlen: Vec<Kennzahl>,
    pub euer: Vec<EuerZeile>,
    pub euer_leer: String,
    pub journal: Vec<JournalZeile>,
    pub journal_leer: String,
    pub offene_buchungen: Vec<BuchungZeile>,
    pub forderungen: Vec<RechnungZeile>,
    pub verbindlichkeiten: Vec<RechnungZeile>,
    pub forderungen_offen: Kennzahl,
    pub forderungen_leer: String,
    pub anlagen: Vec<AnlageZeile>,
    pub anlagen_leer: String,
    pub gwg_text: String,
    pub ruecklage: RuecklageSicht,
    pub eingabe: BetriebEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct BetriebWahl {
    pub id: i64,
    pub name: String,
    pub unter: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BetriebeAnsicht {
    pub nur_lesen: bool,
    pub betriebe: Vec<BetriebWahl>,
    pub leer: String,
    pub auswahl: Auswahl,
    pub gewaehlt: Option<BetriebSicht>,
}

fn wahlliste(h: &Haushalt, sql: &str) -> Ergebnis<Vec<Wahl>> {
    let mut stmt = h.conn.prepare(sql)?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Wahl {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn auswahl(h: &Haushalt) -> Ergebnis<Auswahl> {
    Ok(Auswahl {
        personen: wahlliste(h, "SELECT id, name FROM person ORDER BY id")?,
        konten: wahlliste(
            h,
            "SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY sortierung, id",
        )?,
        kredite: wahlliste(
            h,
            "SELECT id, name FROM vertrag WHERE art = 'kredit' ORDER BY name, id",
        )?,
        arten: Art::ALLE
            .into_iter()
            .map(|a| punkt(a.als_text(), a.anzeige()))
            .collect(),
        zeilen_ausgabe: ZEILEN
            .iter()
            .filter(|z| !z.einnahme && !z.gerechnet)
            .map(|z| punkt(z.kennung, z.text))
            .collect(),
        zeilen_einnahme: std::iter::once(punkt(
            "",
            "Betriebseinnahme (Zeile nach Umsatzsteuer-Status)",
        ))
        .chain(
            ZEILEN
                .iter()
                .filter(|z| {
                    z.einnahme
                        && !z.gerechnet
                        && ![
                            journal::EINNAHMEN_KU,
                            journal::EINNAHMEN,
                            journal::EINNAHMEN_FREI,
                        ]
                        .contains(&z.kennung)
                })
                .map(|z| punkt(z.kennung, z.text)),
        )
        .collect(),
        ust_saetze: vec![
            punkt("0", "ohne Umsatzsteuer"),
            punkt("19", "19 % enthalten"),
            punkt("7", "7 % enthalten"),
        ],
        monate: (1..=12u8)
            .map(|m| {
                punkt(
                    m.to_string(),
                    crate::plan::kalender::Monat {
                        jahr: 2000,
                        monat: m,
                    }
                    .name(),
                )
            })
            .collect(),
    })
}

fn tag_text(tag: Option<Tag>) -> String {
    tag.map(datum::anzeigen).unwrap_or_default()
}

fn zeilen_text(kennung: &str) -> &'static str {
    journal::zeile(kennung).map(|z| z.text).unwrap_or("")
}

fn zahlweise_text(p: &Posten) -> String {
    match (p.zahlweise.as_str(), &p.konto) {
        ("bar", _) => "bar (ohne Bankbewegung)".into(),
        ("privat", Some(k)) if p.art.eingang() => format!("privates Konto: {k}"),
        ("privat", Some(k)) => format!("privat bezahlt über {k}"),
        (_, Some(k)) => k.clone(),
        _ => "Bank".into(),
    }
}

fn posten_eingabe(p: &Posten) -> PostenEingabe {
    PostenEingabe {
        id: Some(p.id),
        betrieb_id: p.betrieb_id,
        umsatz_id: p.umsatz_id,
        teil_id: p.teil_id,
        art: p.art.als_text().into(),
        zeile: if [
            journal::EINNAHMEN_KU,
            journal::EINNAHMEN,
            journal::EINNAHMEN_FREI,
        ]
        .contains(&p.zeile.as_str())
        {
            String::new()
        } else {
            p.zeile.clone()
        },
        text: p.text.clone(),
        partner: p.partner.clone(),
        zahlungsdatum: datum::anzeigen(p.zahlungsdatum),
        rechnungsdatum: tag_text(p.rechnungsdatum),
        leistungsdatum: tag_text(p.leistungsdatum),
        betrag: p.betrag.zahl(),
        ust_satz: p.ust_satz,
        zins: if p.art == Art::Kreditrate {
            p.zins.zahl()
        } else {
            String::new()
        },
        regelmaessig: p.regelmaessig,
        dokument_id: p.dokument_id,
        notiz: p.notiz.clone(),
    }
}

fn journal_zeile(b: &Betrieb, p: &Posten) -> JournalZeile {
    let mut fakten = vec![
        fakt("Gezahlt am", datum::anzeigen(p.zahlungsdatum)),
        fakt("Zahlweg", zahlweise_text(p)),
    ];
    if let Some(t) = p.rechnungsdatum {
        fakten.push(fakt("Rechnung vom", datum::anzeigen(t)));
    }
    if let Some(t) = p.leistungsdatum {
        fakten.push(fakt("Leistung am", datum::anzeigen(t)));
    }
    fakten.push(fakt("Zählt im Jahr", b.wj_text(p.jahr)));
    if !zeilen_text(&p.zeile).is_empty() {
        fakten.push(fakt("Zeile der EÜR", zeilen_text(&p.zeile)));
    }
    if p.ust != Cent::NULL {
        fakten.push(fakt(
            "Darin Umsatzsteuer",
            format!(
                "{} ({} %), netto {}",
                p.ust.anzeigen(),
                p.ust_satz,
                p.netto().anzeigen()
            ),
        ));
    }
    if p.art == Art::Kreditrate {
        fakten.push(fakt(
            "Zins / Tilgung",
            format!("{} / {}", p.zins.anzeigen(), (p.betrag - p.zins).anzeigen()),
        ));
    }
    let pruefen = (p.jahreswechsel == "pruefen").then(|| {
        let zahljahr = b.wirtschaftsjahr(p.zahlungsdatum);
        let (von, _) = b.wj_grenzen(zahljahr);
        // Nah am Anfang des Jahres: das Vorjahr steht zur Wahl, sonst das Folgejahr.
        let anderes = if (p.zahlungsdatum - von).whole_days() < 31 {
            zahljahr - 1
        } else {
            zahljahr + 1
        };
        Pruefall {
            text: format!(
                "Regelmäßige Zahlung nah am Jahreswechsel ({}). Sie zählt vorerst im Jahr der Zahlung. Gehört sie wirtschaftlich zum anderen Jahr, bitte hier entscheiden.",
                datum::anzeigen(p.zahlungsdatum)
            ),
            jahre: [zahljahr, anderes]
                .into_iter()
                .map(|j| JahrWahl {
                    jahr: j,
                    text: format!("Zählt {}", b.wj_text(j)),
                })
                .collect(),
        }
    });
    let wirkt = !p.beitraege().is_empty();
    JournalZeile {
        id: p.id,
        datum: datum::anzeigen(p.zahlungsdatum),
        titel: p.titel(),
        unter: [
            p.partner.clone(),
            zeilen_text(&p.zeile).to_string(),
            zahlweise_text(p),
        ]
        .into_iter()
        .filter(|t| !t.is_empty() && *t != p.titel())
        .collect::<Vec<_>>()
        .join(" · "),
        art: if pruefen.is_some() {
            pille("Jahr prüfen", "achtung")
        } else {
            pille(p.art.kurz(), if wirkt { "info" } else { "neutral" })
        },
        betrag: p.fluss().into(),
        fakten,
        pruefen,
        eingabe: posten_eingabe(p),
    }
}

fn buchung_zeile(b: &Betrieb, u: &BuchungInfo) -> BuchungZeile {
    let eingang = !u.betrag.ist_negativ();
    let gegen = if u.gegenpartei.trim().is_empty() {
        u.zweck.clone()
    } else {
        u.gegenpartei.clone()
    };
    BuchungZeile {
        umsatz_id: u.umsatz_id,
        teil_id: u.teil_id,
        titel: gegen,
        unter: format!(
            "{} · {}{}",
            datum::anzeigen(u.datum),
            u.konto,
            if u.teil_id.is_some() {
                " · Teil einer aufgeteilten Buchung"
            } else {
                ""
            }
        ),
        betrag: u.betrag.into(),
        eingabe: PostenEingabe {
            betrieb_id: b.id,
            umsatz_id: Some(u.umsatz_id),
            teil_id: u.teil_id,
            art: if u.umbuchung {
                if eingang { "einlage" } else { "entnahme" }
            } else if eingang {
                "einnahme"
            } else {
                "ausgabe"
            }
            .into(),
            text: u.zweck.clone(),
            partner: u.gegenpartei.clone(),
            zahlungsdatum: datum::anzeigen(u.datum),
            betrag: u.betrag.betrag().zahl(),
            ust_satz: if b.ust_am(u.datum) == UstStatus::Regel && !u.umbuchung {
                19
            } else {
                0
            },
            regelmaessig: u.lastschrift,
            ..PostenEingabe::default()
        },
    }
}

/// Buchungen, die noch nirgends steuerlich zählen, als Zahlung in Frage kommen und zur Richtung
/// passen: von `ab` bis `bis`, höchstens `betrag`, die mit dem nächsten Betrag zuerst.
/// `erkennen` = (Name, Rechnungsnummer): Dann bleiben nur Buchungen mit genau dem Betrag, auf einem
/// Konto des Betriebs oder mit Name bzw. Nummer im Text – sonst stünde jeder Geldeingang zur Wahl.
#[allow(clippy::too_many_arguments)]
fn kandidaten(
    h: &Haushalt,
    b: &Betrieb,
    eingang: bool,
    ab: Tag,
    bis: Tag,
    betrag: Cent,
    nur_genau: bool,
    erkennen: Option<(&str, &str)>,
) -> Ergebnis<Vec<BuchungZeile>> {
    let mut stmt = h.conn.prepare(
        "SELECT u.id FROM umsatz u
         WHERE u.datum BETWEEN ?1 AND ?2 AND u.gegenbuchung_id IS NULL
           AND ((?3 = 1 AND u.betrag_cent > 0) OR (?3 = 0 AND u.betrag_cent < 0))
           AND abs(u.betrag_cent) <= ?4 AND (?5 = 0 OR abs(u.betrag_cent) = ?4)
           AND NOT EXISTS (SELECT 1 FROM steuer_zuordnung z WHERE z.umsatz_id = u.id)
           AND NOT EXISTS (SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)
         ORDER BY ?4 - abs(u.betrag_cent), u.datum DESC, u.id LIMIT 40",
    )?;
    let ids: Vec<i64> = stmt
        .query_map(
            params![
                datum::iso(ab),
                datum::iso(bis),
                eingang,
                betrag.als_cent(),
                nur_genau
            ],
            |r| r.get(0),
        )?
        .collect::<Result<_, _>>()?;
    let mut liste = Vec::new();
    for id in ids {
        let u = journal::buchung_info(h, id, None)?;
        if let Some((name, nummer)) = erkennen {
            let nummer: String = crate::suche::normalisieren(nummer)
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect();
            let text: String =
                crate::suche::normalisieren(&format!("{} {}", u.gegenpartei, u.zweck))
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect();
            let passt = u.betrag.betrag() == betrag
                || b.konten.contains(&u.konto_id)
                || crate::besitz::name_passt(name, &u.gegenpartei, &u.zweck)
                || (nummer.len() >= 3 && text.contains(&nummer));
            if !passt {
                continue;
            }
        }
        liste.push(buchung_zeile(b, &u));
        if liste.len() == 6 {
            break;
        }
    }
    Ok(liste)
}

fn rechnung_zeile(h: &Haushalt, b: &Betrieb, r: &Rechnung, heute: Tag) -> Ergebnis<RechnungZeile> {
    let forderung = r.richtung == Richtung::Forderung;
    let offen = r.offen();
    let status = match r.status {
        Status::Erledigt => pille("bezahlt", "gut"),
        Status::Aufgegeben => pille("aufgegeben", "neutral"),
        Status::Offen if r.faellig < heute && r.erwartet.is_none_or(|e| e < heute) => pille(
            format!("überfällig seit {}", datum::anzeigen_kurz(r.faellig)),
            "achtung",
        ),
        Status::Offen if r.erwartet.is_some_and(|e| e != r.faellig) => {
            pille(format!("erwartet am {}", tag_text(r.erwartet)), "info")
        }
        Status::Offen if !r.zahlungen.is_empty() => pille("teilweise bezahlt", "info"),
        Status::Offen => pille(
            format!("fällig am {}", datum::anzeigen(r.faellig)),
            "neutral",
        ),
    };
    let mut fakten = vec![
        fakt("Rechnung vom", datum::anzeigen(r.rechnungsdatum)),
        fakt("Fällig am", datum::anzeigen(r.faellig)),
    ];
    if let Some(t) = r.leistungsdatum {
        fakten.push(fakt("Leistung am", datum::anzeigen(t)));
    }
    if r.ust_satz > 0 {
        let ust = journal::ust_aus_brutto(r.betrag, r.ust_satz);
        fakten.push(fakt(
            "Darin Umsatzsteuer",
            format!("{} ({} %)", ust.anzeigen(), r.ust_satz),
        ));
    }
    if r.herkunft == "dokument" {
        fakten.push(fakt("Herkunft", "aus einer Rechnung im Eingang gelesen"));
    }
    let kandidaten = if r.status == Status::Offen {
        let tage = time::Duration::days(super::zahl_einstellung(h, "betrieb.zahlung_tage")?);
        kandidaten(
            h,
            b,
            forderung,
            r.rechnungsdatum,
            r.faellig.max(heute) + tage,
            offen,
            false,
            Some((&r.partner, &r.nummer)),
        )?
    } else {
        Vec::new()
    };
    Ok(RechnungZeile {
        id: r.id,
        titel: r.partner.clone(),
        unter: [
            if r.nummer.is_empty() {
                String::new()
            } else {
                format!("Rechnung {}", r.nummer)
            },
            r.beschreibung.clone(),
            format!("vom {}", datum::anzeigen(r.rechnungsdatum)),
        ]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" · "),
        betrag: r.betrag.into(),
        status,
        offen: r.offen_kennzahl(),
        ist_offen: r.status == Status::Offen,
        aufgegeben: r.status == Status::Aufgegeben,
        fakten,
        zahlungen: r
            .zahlungen
            .iter()
            .map(|p| ZahlungZeile {
                posten_id: p.id,
                text: format!(
                    "{} · {}",
                    datum::anzeigen(p.zahlungsdatum),
                    zahlweise_text(p)
                ),
                betrag: p.betrag.into(),
            })
            .collect(),
        kandidaten,
        erwartet: tag_text(r.erwartet),
        eingabe: RechnungEingabe {
            id: Some(r.id),
            betrieb_id: r.betrieb_id,
            richtung: r.richtung.als_text().into(),
            partner: r.partner.clone(),
            nummer: r.nummer.clone(),
            beschreibung: r.beschreibung.clone(),
            rechnungsdatum: datum::anzeigen(r.rechnungsdatum),
            leistungsdatum: tag_text(r.leistungsdatum),
            faellig: datum::anzeigen(r.faellig),
            betrag: r.betrag.zahl(),
            ust_satz: r.ust_satz,
            zeile: r.zeile.clone(),
            dokument_id: r.dokument_id,
            notiz: r.notiz.clone(),
        },
    })
}

fn anlage_zeile(b: &Betrieb, a: &Anlage, jahr: i32) -> AnlageZeile {
    let erstes = b.wirtschaftsjahr(a.angeschafft);
    let letztes = erstes + a.nutzungsjahre as i32;
    let verlauf = (erstes..=letztes)
        .map(|j| (j, a.abzug_im_jahr(b, j), a.buchwert_ende(b, j)))
        .filter(|(_, abzug, _)| abzug.afa != Cent::NULL || abzug.restbuchwert != Cent::NULL)
        .map(|(j, abzug, wert)| AnlageJahr {
            jahr: b.wj_text(j),
            afa: (abzug.afa + abzug.restbuchwert).into(),
            buchwert: wert.into(),
        })
        .collect();
    AnlageZeile {
        id: a.id,
        name: a.name.clone(),
        unter: format!(
            "gekauft am {} · {}{}",
            datum::anzeigen(a.angeschafft),
            if a.sofort {
                "sofort abgezogen (geringwertig)".to_string()
            } else if a.nutzungsjahre == 1 {
                "1 Jahr Nutzung".to_string()
            } else {
                format!("{} Jahre Nutzung", a.nutzungsjahre)
            },
            a.abgang
                .map(|t| format!(" · Abgang am {}", datum::anzeigen(t)))
                .unwrap_or_default()
        ),
        kosten: a.kosten.into(),
        afa: a.afa_kennzahl(b, jahr),
        buchwert: a.buchwert_kennzahl(b, jahr),
        verlauf,
        eingabe: AnlageEingabe {
            id: Some(a.id),
            betrieb_id: a.betrieb_id,
            name: a.name.clone(),
            angeschafft: datum::anzeigen(a.angeschafft),
            kosten: a.kosten.zahl(),
            nutzungsjahre: a.nutzungsjahre,
            sofort: Some(a.sofort),
            abgang: tag_text(a.abgang),
            dokument_id: a.dokument_id,
            notiz: a.notiz.clone(),
        },
    }
}

fn steuer_zeile(h: &Haushalt, b: &Betrieb, s: &Steuer, heute: Tag) -> Ergebnis<SteuerZeile> {
    let bezahlt = s.umsatz_id.is_some();
    let spanne = time::Duration::days(45);
    Ok(SteuerZeile {
        id: s.id,
        titel: s.bezeichnung.clone(),
        unter: format!(
            "fällig am {} · {}",
            datum::anzeigen(s.faellig),
            if s.festgesetzt {
                "laut Bescheid"
            } else {
                "eigene Schätzung"
            }
        ),
        betrag: s.betrag.into(),
        status: if bezahlt {
            pille("bezahlt", "gut")
        } else if s.faellig < heute {
            pille("überfällig", "achtung")
        } else {
            pille("offen", "neutral")
        },
        bezahlt,
        kandidaten: if bezahlt {
            Vec::new()
        } else {
            kandidaten(
                h,
                b,
                false,
                s.faellig - spanne,
                s.faellig + spanne,
                s.betrag,
                true,
                None,
            )?
        },
        eingabe: SteuerEingabe {
            id: Some(s.id),
            betrieb_id: s.betrieb_id,
            bezeichnung: s.bezeichnung.clone(),
            betrag: s.betrag.zahl(),
            faellig: datum::anzeigen(s.faellig),
            festgesetzt: s.festgesetzt,
            notiz: s.notiz.clone(),
        },
    })
}

fn ust_text(b: &Betrieb, jahr: i32) -> String {
    let (von, _) = b.wj_grenzen(jahr);
    let anfang = b.ust_am(von);
    match b.ust_wechsel_im(jahr) {
        Some((ab, neu)) if neu != anfang => format!(
            "{} ab {}, davor {}",
            neu.anzeige(),
            datum::anzeigen(ab),
            match anfang {
                UstStatus::Kleinunternehmer => "Kleinunternehmer",
                UstStatus::Regel => "Regelbesteuerung",
            }
        ),
        _ => anfang.anzeige().to_string(),
    }
}

fn unter(b: &Betrieb) -> String {
    [
        b.person.clone(),
        b.taetigkeit.clone(),
        if b.steuernummer.is_empty() {
            String::new()
        } else {
            format!("Steuernummer {}", b.steuernummer)
        },
    ]
    .into_iter()
    .filter(|t| !t.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Wirtschaftsjahre, zu denen es etwas gibt, das laufende immer dabei – neuestes zuerst.
pub fn jahre(h: &Haushalt, b: &Betrieb, heute: Tag) -> Ergebnis<Vec<i32>> {
    let laufend = b.wirtschaftsjahr(heute);
    let fruehestes: Option<i32> = h.conn.query_row(
        "SELECT MIN(jahr) FROM betrieb_posten WHERE betrieb_id = ?1",
        params![b.id],
        |r| r.get(0),
    )?;
    let mut erstes = fruehestes.unwrap_or(laufend).min(laufend);
    for a in anlagen::alle(h, b.id)? {
        erstes = erstes.min(b.wirtschaftsjahr(a.angeschafft).max(laufend - 5));
    }
    for r in rechnungen::alle(h, b.id)? {
        erstes = erstes.min(b.wirtschaftsjahr(r.rechnungsdatum));
    }
    let spaetestes: Option<i32> = h.conn.query_row(
        "SELECT MAX(jahr) FROM betrieb_posten WHERE betrieb_id = ?1",
        params![b.id],
        |r| r.get(0),
    )?;
    Ok((erstes..=spaetestes.unwrap_or(laufend).max(laufend))
        .rev()
        .collect())
}

fn sicht(h: &Haushalt, b: &Betrieb, jahr: i32, heute: Tag) -> Ergebnis<BetriebSicht> {
    let e = journal::euer(h, b, jahr)?;
    let offene = journal::offene_buchungen(h, b, jahr)?;
    let (_, wj_ende) = b.wj_grenzen(jahr);
    let mut hinweise = Vec::new();
    if wj_ende >= heute {
        hinweise.push(format!(
            "Das Jahr läuft noch bis {} – die Zahlen sind ein Zwischenstand.",
            datum::anzeigen(wj_ende)
        ));
    }
    match offene.len() {
        0 => {}
        1 => hinweise.push("1 Buchung auf dem Betriebskonto ist noch nicht zugeordnet.".into()),
        n => hinweise.push(format!(
            "{n} Buchungen auf dem Betriebskonto sind noch nicht zugeordnet."
        )),
    }
    match e.pruefaelle {
        0 => {}
        1 => hinweise.push("1 Zahlung am Jahreswechsel ist zu prüfen.".into()),
        n => hinweise.push(format!("{n} Zahlungen am Jahreswechsel sind zu prüfen.")),
    }
    let vorlaeufig = (!hinweise.is_empty()).then(|| "vorläufig".to_string());
    let stand = ruecklage::stand(h, b, heute)?;
    let mut kennzahlen = vec![
        e.einnahmen_kennzahl(),
        e.ausgaben_kennzahl(),
        e.gewinn_kennzahl(vorlaeufig),
    ];
    let (wj_anfang, _) = b.wj_grenzen(jahr);
    if b.ust_am(wj_anfang) == UstStatus::Regel
        || b.ust_wechsel_im(jahr).is_some()
        || e.summe(journal::UST_VEREINNAHMT) != Cent::NULL
    {
        kennzahlen.push(e.ust_zahllast());
    }
    kennzahlen.push(match &stand.reserviert {
        Some(k) => Kennzahl {
            titel: "Für Steuern reserviert".into(),
            untertitel: Some(format!("noch zu zahlen: {}", stand.offen.betrag.text)),
            ..k.clone()
        },
        None => stand.offen.clone(),
    });

    let alle_rechnungen = rechnungen::alle(h, b.id)?;
    let (von, bis) = b.wj_grenzen(jahr);
    // Offene immer; erledigte und aufgegebene nur im Jahr ihrer Rechnung oder ihrer Zahlung.
    let sichtbar = |r: &&Rechnung| {
        r.status == Status::Offen
            || (r.rechnungsdatum >= von && r.rechnungsdatum <= bis)
            || r.zahlungen.iter().any(|p| p.jahr == jahr)
    };
    let mut forderungen = Vec::new();
    let mut verbindlichkeiten = Vec::new();
    let mut offen_summe = Cent::NULL;
    let mut offen_weg = Vec::new();
    for r in alle_rechnungen.iter().filter(sichtbar) {
        let zeile = rechnung_zeile(h, b, r, heute)?;
        match r.richtung {
            Richtung::Forderung => {
                if r.status == Status::Offen {
                    offen_summe += r.offen();
                    offen_weg.push(RechenZeile {
                        text: r.titel(),
                        betrag: r.offen().into(),
                    });
                }
                forderungen.push(zeile);
            }
            Richtung::Verbindlichkeit => verbindlichkeiten.push(zeile),
        }
    }

    let mut ruecklage_kennzahlen = vec![stand.offen.clone()];
    if let Some(k) = &stand.reserviert {
        ruecklage_kennzahlen.push(k.clone());
    }
    ruecklage_kennzahlen.push(stand.fehlt.clone());
    if let Some(k) = ruecklage::vorschlag(h, b, jahr)? {
        ruecklage_kennzahlen.push(k);
    }
    if let Some(k) = ruecklage::naechste_entnahme(h, b, heute)? {
        ruecklage_kennzahlen.push(k);
    }
    let topf_text = match &stand.topf {
        Some(t) => {
            let konto: String = h.conn.query_row(
                "SELECT name FROM konto WHERE id = ?1",
                params![t.topf.konto_id],
                |r| r.get(0),
            )?;
            format!(
                "Das Geld liegt als Rücklage „{}“ auf {konto} und gilt dort nicht als frei. Einzahlen und entnehmen: Plan › Rücklagen.",
                t.topf.name
            )
        }
        None => "Noch keine Rücklage eingerichtet: Es ist nichts für Steuern reserviert.".into(),
    };
    let steuern = stand
        .steuern
        .iter()
        .map(|s| steuer_zeile(h, b, s, heute))
        .collect::<Ergebnis<Vec<_>>>()?;

    let grenze = anlagen::gwg_grenze(h)?;
    Ok(BetriebSicht {
        id: b.id,
        name: b.name.clone(),
        unter: unter(b),
        jahr,
        jahr_text: b.wj_text(jahr),
        jahre: jahre(h, b, heute)?
            .into_iter()
            .map(|j| JahrWahl {
                jahr: j,
                text: b.wj_text(j),
            })
            .collect(),
        ust_text: ust_text(b, jahr),
        ust: b
            .ust
            .iter()
            .map(|(ab, s)| UstZeile {
                ab: datum::anzeigen(*ab),
                text: format!("ab {}: {}", datum::anzeigen(*ab), s.anzeige()),
            })
            .collect(),
        hinweise,
        kennzahlen,
        euer: e
            .zeilen
            .iter()
            .map(|z| EuerZeile {
                kennung: z.zeile.kennung.into(),
                text: z.zeile.text.into(),
                einnahme: z.zeile.einnahme,
                betrag: z.summe.into(),
                schluessel: schluessel::zeile(b.id, jahr, z.zeile.kennung),
                posten: z
                    .beitraege
                    .iter()
                    .map(|x| RechenZeile {
                        text: format!("{} · {}", datum::anzeigen(x.datum), x.text),
                        betrag: x.betrag.into(),
                    })
                    .collect(),
            })
            .collect(),
        euer_leer: format!("Für {} zählt noch nichts.", b.wj_text(jahr)),
        journal: journal::posten(h, b.id, jahr)?
            .iter()
            .rev()
            .map(|p| journal_zeile(b, p))
            .collect(),
        journal_leer: "Noch keine Zeile in diesem Jahr. Buchungen zuordnen oder eine Barzahlung erfassen.".into(),
        offene_buchungen: offene.iter().map(|u| buchung_zeile(b, u)).collect(),
        forderungen,
        verbindlichkeiten,
        forderungen_offen: Kennzahl {
            schluessel: schluessel::forderungen_offen(b.id),
            titel: "Offene Forderungen".into(),
            betrag: offen_summe.into(),
            rechenweg: offen_weg,
            untertitel: Some("erst die Zahlung zählt als Einnahme".into()),
        },
        forderungen_leer: "Keine Rechnungen in diesem Jahr.".into(),
        anlagen: anlagen::alle(h, b.id)?
            .iter()
            .filter(|a| a.gehoert_ins_jahr(b, jahr))
            .map(|a| anlage_zeile(b, a, jahr))
            .collect(),
        anlagen_leer: "Keine Anlagen in diesem Jahr.".into(),
        gwg_text: format!(
            "Bis {} (ohne Umsatzsteuer) wird eine Anschaffung im Jahr des Kaufs ganz abgezogen, darüber gleichmäßig über die Nutzungsdauer – ab dem Monat des Kaufs.",
            grenze.anzeigen()
        ),
        ruecklage: RuecklageSicht {
            kennzahlen: ruecklage_kennzahlen,
            steuern,
            hat_topf: stand.topf.is_some(),
            topf_text,
            leer: "Noch keine Steuerzahlung eingetragen. Das Programm berechnet keine Steuer – eingetragen wird, was im Bescheid steht oder was Sie selbst schätzen.".into(),
        },
        eingabe: BetriebEingabe {
            id: Some(b.id),
            name: b.name.clone(),
            person_id: b.person_id,
            taetigkeit: b.taetigkeit.clone(),
            steuernummer: b.steuernummer.clone(),
            wj_beginn: b.wj_beginn,
            konten: b.konten.clone(),
            entnahme_konto_id: b.entnahme_konto_id,
            entnahme_tag: b.entnahme_tag,
            kredit_vertrag_id: b.kredit_vertrag_id,
        },
    })
}

/// Reiter Betriebe: Liste der Betriebe und der gewählte Betrieb im gewählten Wirtschaftsjahr.
/// Ohne Wahl: der erste Betrieb im laufenden Jahr.
pub fn betriebe(
    h: &Haushalt,
    heute: Tag,
    betrieb_id: Option<i64>,
    jahr: Option<i32>,
) -> Ergebnis<BetriebeAnsicht> {
    super::aufraeumen(h)?;
    let alle: Vec<Betrieb> = super::alle(h)?.into_iter().filter(|b| b.aktiv).collect();
    let gewaehlt = betrieb_id
        .and_then(|id| alle.iter().find(|b| b.id == id))
        .or(alle.first());
    Ok(BetriebeAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        betriebe: alle
            .iter()
            .map(|b| BetriebWahl {
                id: b.id,
                name: b.name.clone(),
                unter: unter(b),
            })
            .collect(),
        leer: "Noch kein Betrieb angelegt. Ein Betrieb sammelt Einnahmen und Ausgaben einer selbstständigen Tätigkeit für die Anlage EÜR.".into(),
        auswahl: auswahl(h)?,
        gewaehlt: match gewaehlt {
            Some(b) => Some(sicht(
                h,
                b,
                jahr.unwrap_or_else(|| b.wirtschaftsjahr(heute)),
                heute,
            )?),
            None => None,
        },
    })
}

/// Treffer der Suche „Buchung zuordnen“, fertig für die Liste.
pub fn buchungen_suchen(
    h: &Haushalt,
    betrieb_id: i64,
    jahr: i32,
    text: &str,
) -> Ergebnis<Vec<BuchungZeile>> {
    let b = super::laden(h, betrieb_id)?;
    Ok(journal::buchungen_suchen(h, &b, jahr, text)?
        .iter()
        .map(|u| buchung_zeile(&b, u))
        .collect())
}
