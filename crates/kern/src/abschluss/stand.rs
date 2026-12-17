//! Rechenstelle des Monatsabschlusses: je Konto und Monat
//! Anfang + Eingänge − Ausgänge = Ende, Vergleich mit dem Nachweis und Status.
//!
//! - Anfang und Ende kommen aus [`rechnen::kontostand`] (eine Wahrheit je Kontostand).
//! - Eingänge und Ausgänge sind alle Umsätze des Kontos im Monat (Umbuchungen eingeschlossen,
//!   vorgemerkte auch – genau wie im Kontostand). Anfang + Eingänge + Ausgänge = Ende gilt immer.
//! - Ein Nachweis am Tag `d` (Endsaldo eines Kontoauszugs oder gezählter Bestand) wird mit dem
//!   Kontostand am Ende von `d` verglichen. Differenz = Nachweis − Programm (das, was im Programm fehlt).
//! - Ein Monat ist belegt, wenn ein Nachweis am Monatsende stimmt oder – bei Auszügen, die nicht
//!   am Monatsende enden (Kreditkarte bis zum 20.) – der nächste Nachweis nach dem Monatsende stimmt.

use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::plan::kalender::Monat;
use crate::rechnen::{self, Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::Duration;

/// Ein Konto, wie der Abschluss es braucht.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Konto {
    pub id: i64,
    pub name: String,
    pub art: String,
    pub zugang: String,
    pub waehrung: String,
    pub anfangsdatum: Tag,
}

impl Konto {
    /// Wird von Hand geführt (Bargeld): Nachweis ist ein gezählter Bestand, kein Kontoauszug.
    pub fn von_hand(&self) -> bool {
        self.zugang == "von_hand"
    }

    /// Erster Monat, der für dieses Konto abgeschlossen werden kann: der Monat nach dem
    /// Anfangsdatum-Tag (Anfangsdatum 30.09. → Oktober; 15.10. → Oktober).
    pub fn erster_monat(&self) -> Monat {
        Monat::von(self.anfangsdatum + Duration::days(1))
    }
}

/// Ein festgehaltener Nachweis: Endsaldo laut Kontoauszug oder gezählter Bestand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nachweis {
    pub bis: Tag,
    pub endsaldo: Cent,
    pub quelle: String,
}

impl Nachweis {
    pub fn gezaehlt(&self) -> bool {
        self.quelle == super::QUELLE_GEZAEHLT
    }

    /// Stammt aus einem Abgleich mit der Banking-App – schwächer als ein Kontoauszug.
    pub fn laut_app(&self) -> bool {
        self.quelle == super::QUELLE_BANKING_APP
    }
}

/// Nachweis gegen den Kontostand des Programms am selben Tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vergleich {
    pub nachweis: Nachweis,
    pub programm: Cent,
    /// Nachweis − Programm. Negativ: Das Programm hat zu viel Geld (eine Ausgabe fehlt).
    pub differenz: Cent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Belegt bis Monatsende, kein Unterschied.
    Stimmt,
    /// Ein Nachweis im Monat weicht ab.
    Differenz,
    /// Für den Monat gibt es keinen Nachweis.
    KeinNachweis,
    /// Teilweise belegt, oder der Monat läuft noch.
    Offen,
}

impl Status {
    pub fn als_text(self) -> &'static str {
        match self {
            Status::Stimmt => "stimmt",
            Status::Differenz => "differenz",
            Status::KeinNachweis => "kein_nachweis",
            Status::Offen => "offen",
        }
    }
}

/// Alles, was der Abschluss über ein Konto in einem Monat weiß.
#[derive(Clone, Debug, PartialEq)]
pub struct KontoMonat {
    pub konto: Konto,
    pub monat: Monat,
    /// Ende des betrachteten Zeitraums: Monatsende oder heute, was früher ist.
    pub stichtag: Tag,
    pub monat_vorbei: bool,
    pub anfang: Kennzahl,
    pub eingaenge: Cent,
    pub ausgaenge: Cent,
    pub anzahl: i64,
    pub vorgemerkt: i64,
    pub ende: Kennzahl,
    /// Nachweise mit Tag im Monat, ältester zuerst.
    pub im_monat: Vec<Vergleich>,
    /// Erster Nachweis nach dem Monatsende (deckt das Ende des Monats mit ab).
    pub danach: Option<Vergleich>,
    /// Letzter Nachweis vor dem Monat (zeigt, seit wann ein Auszug fehlt).
    pub davor: Option<Nachweis>,
    pub status: Status,
    /// Bei `Status::Differenz`: der abweichende Nachweis.
    pub abweichung: Option<Vergleich>,
    /// Noch nicht belegter Zeitraum (von, bis), wenn es einen gibt.
    pub offen: Option<(Tag, Tag)>,
}

impl KontoMonat {
    /// Der Nachweis, mit dem der Monat verglichen wird: der letzte im Monat, sonst der nächste danach.
    pub fn massgeblich(&self) -> Option<&Vergleich> {
        self.im_monat.last().or(self.danach.as_ref())
    }

    pub fn anfang_cent(&self) -> Cent {
        Cent::new(self.anfang.betrag.cent)
    }

    pub fn ende_cent(&self) -> Cent {
        Cent::new(self.ende.betrag.cent)
    }
}

/// Betrag in der Währung des Kontos: Euro wie überall („1.234,56 €“), sonst mit Kürzel („12,00 USD“).
pub fn betrag(c: Cent, waehrung: &str) -> BetragAnzeige {
    let mut b = BetragAnzeige::from(c);
    if waehrung != "EUR" {
        b.text = format!("{} {waehrung}", c.zahl());
    }
    b
}

fn zeile(text: impl Into<String>, c: Cent, waehrung: &str) -> RechenZeile {
    RechenZeile {
        text: text.into(),
        betrag: betrag(c, waehrung),
    }
}

/// Name der Kennzahl „Kontostand am Ende des Tages“. Heute ist es der Kontostand aus Konten.
pub fn schluessel_stand(konto_id: i64, tag: Tag, heute: Tag) -> String {
    if tag == heute {
        rechnen::schluessel::kontostand(konto_id)
    } else {
        format!(
            "{}:{}",
            rechnen::schluessel::kontostand(konto_id),
            datum::iso(tag)
        )
    }
}

pub fn schluessel_eingaenge(konto_id: i64, monat: Monat) -> String {
    format!("abschluss.eingaenge:{konto_id}:{}", monat.text())
}

pub fn schluessel_ausgaenge(konto_id: i64, monat: Monat) -> String {
    format!("abschluss.ausgaenge:{konto_id}:{}", monat.text())
}

pub fn schluessel_nachweis(konto_id: i64, tag: Tag) -> String {
    format!("nachweis:{konto_id}:{}", datum::iso(tag))
}

pub fn schluessel_differenz(konto_id: i64, monat: Monat) -> String {
    format!("abschluss.differenz:{konto_id}:{}", monat.text())
}

/// Alle Konten (auch aufgelöste).
pub fn konten(h: &Haushalt) -> Ergebnis<Vec<(Konto, bool)>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, name, art, zugang, waehrung, anfangsdatum, aktiv FROM konto ORDER BY sortierung, id",
    )?;
    let roh: Vec<(i64, String, String, String, String, String, bool)> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok(roh
        .into_iter()
        .filter_map(|(id, name, art, zugang, waehrung, anfang, aktiv)| {
            Some((
                Konto {
                    id,
                    name,
                    art,
                    zugang,
                    waehrung,
                    anfangsdatum: datum::lesen(&anfang)?,
                },
                aktiv,
            ))
        })
        .collect())
}

/// Die Konten, die zu einem Monat gehören: Der Monat liegt nach ihrem Anfangsdatum, und sie sind
/// aktiv oder haben im Monat Umsätze.
pub fn konten_im_monat(h: &Haushalt, monat: Monat) -> Ergebnis<Vec<Konto>> {
    let mut liste = Vec::new();
    for (k, aktiv) in konten(h)? {
        if k.erster_monat() > monat {
            continue;
        }
        let bewegt: bool = h.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM umsatz WHERE konto_id = ?1 AND datum BETWEEN ?2 AND ?3)",
            params![
                k.id,
                datum::iso(monat.erster()),
                datum::iso(monat.letzter())
            ],
            |r| r.get(0),
        )?;
        if aktiv || bewegt {
            liste.push(k);
        }
    }
    Ok(liste)
}

/// Erster Monat des Haushalts, der abgeschlossen werden kann (frühestes Konto).
pub fn erster_monat(h: &Haushalt) -> Ergebnis<Option<Monat>> {
    Ok(konten(h)?.iter().map(|(k, _)| k.erster_monat()).min())
}

/// Alle Nachweise eines Kontos, ältester zuerst. Mehrere am selben Tag: der zuletzt erfasste gilt.
///
/// Schritt 10 · B2b: Dazu kommen die Abgleiche mit der Banking-App
/// ([`crate::konten::abgleich::fuer_abschluss`]) – als Nachweis der Art „laut Banking-App“.
/// **Rangfolge: Kontoauszug (oder gezählter Bestand) vor Banking-App.** An einem Tag mit beidem
/// zählt nur der Kontoauszug; ein abweichender Abgleich, bis zu dessen Tag ein Kontoauszug
/// reicht, zählt nicht mehr (der Auszug gilt), ein überholter ebenso wenig.
pub fn nachweise(h: &Haushalt, konto_id: i64) -> Ergebnis<Vec<Nachweis>> {
    let mut liste = auszug_nachweise(h, konto_id)?;
    for (bis, stand) in crate::konten::abgleich::fuer_abschluss(h, konto_id)? {
        if liste.iter().any(|n| n.bis == bis) {
            continue;
        }
        liste.push(Nachweis {
            bis,
            endsaldo: stand,
            quelle: super::QUELLE_BANKING_APP.into(),
        });
    }
    liste.sort_by_key(|n| n.bis);
    Ok(liste)
}

/// Nachweise aus Kontoauszügen und gezählten Beständen (Tabelle `nachweis`).
fn auszug_nachweise(h: &Haushalt, konto_id: i64) -> Ergebnis<Vec<Nachweis>> {
    let mut stmt = h.conn.prepare(
        "SELECT bis, endsaldo_cent, quelle FROM nachweis WHERE konto_id = ?1 ORDER BY bis, id",
    )?;
    let roh: Vec<(String, i64, String)> = stmt
        .query_map(params![konto_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut liste: Vec<Nachweis> = Vec::new();
    for (bis, cent, quelle) in roh {
        let Some(bis) = datum::lesen(&bis) else {
            continue;
        };
        let n = Nachweis {
            bis,
            endsaldo: Cent::new(cent),
            quelle,
        };
        match liste.last_mut() {
            Some(letzter) if letzter.bis == bis => *letzter = n,
            _ => liste.push(n),
        }
    }
    Ok(liste)
}

fn vergleichen(h: &Haushalt, konto_id: i64, n: &Nachweis) -> Ergebnis<Vergleich> {
    let programm = Cent::new(rechnen::kontostand(h, konto_id, n.bis)?.betrag.cent);
    Ok(Vergleich {
        nachweis: n.clone(),
        programm,
        differenz: n.endsaldo - programm,
    })
}

/// Rechnet ein Konto für einen Monat. `heute` begrenzt einen laufenden Monat.
pub fn konto_monat(h: &Haushalt, konto: &Konto, monat: Monat, heute: Tag) -> Ergebnis<KontoMonat> {
    let erster = monat.erster();
    let letzter = monat.letzter();
    let monat_vorbei = heute > letzter;
    let stichtag = letzter.min(heute);
    let w = konto.waehrung.as_str();
    let vortag = erster - Duration::days(1);

    let anfang = rechnen::kontostand(h, konto.id, vortag)?;
    let ende_roh = rechnen::kontostand(h, konto.id, stichtag)?;
    let (eingaenge, ausgaenge, anzahl, vorgemerkt): (i64, i64, i64, i64) = h.conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN betrag_cent > 0 THEN betrag_cent END), 0),
                COALESCE(SUM(CASE WHEN betrag_cent < 0 THEN betrag_cent END), 0),
                COUNT(*),
                COALESCE(SUM(stufe = 'vorgemerkt'), 0)
         FROM umsatz WHERE konto_id = ?1 AND datum BETWEEN ?2 AND ?3",
        params![konto.id, datum::iso(erster), datum::iso(stichtag)],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let anfang_c = Cent::new(anfang.betrag.cent);
    let eingaenge = Cent::new(eingaenge);
    let ausgaenge = Cent::new(ausgaenge);
    let ende_c = Cent::new(ende_roh.betrag.cent);
    debug_assert_eq!(anfang_c + eingaenge + ausgaenge, ende_c);

    let anfang_titel = format!("Stand am {}", datum::anzeigen(vortag));
    let anfang_kennzahl = Kennzahl {
        schluessel: schluessel_stand(konto.id, vortag, heute),
        titel: anfang_titel,
        betrag: betrag(anfang_c, w),
        rechenweg: anfang
            .rechenweg
            .iter()
            .map(|z| zeile(z.text.clone(), Cent::new(z.betrag.cent), w))
            .collect(),
        untertitel: None,
    };
    let ende = Kennzahl {
        schluessel: schluessel_stand(konto.id, stichtag, heute),
        titel: format!("Stand am {}", datum::anzeigen(stichtag)),
        betrag: betrag(ende_c, w),
        rechenweg: vec![
            zeile(
                format!("Anfang (Stand am {})", datum::anzeigen(vortag)),
                anfang_c,
                w,
            ),
            zeile(
                format!(
                    "Eingänge {}–{}",
                    datum::anzeigen_kurz(erster),
                    datum::anzeigen_kurz(stichtag)
                ),
                eingaenge,
                w,
            ),
            zeile(
                format!(
                    "Ausgänge {}–{}",
                    datum::anzeigen_kurz(erster),
                    datum::anzeigen_kurz(stichtag)
                ),
                ausgaenge,
                w,
            ),
        ],
        untertitel: (vorgemerkt > 0).then(|| {
            if vorgemerkt == 1 {
                "1 Umsatz nur vorgemerkt".to_string()
            } else {
                format!("{vorgemerkt} Umsätze nur vorgemerkt")
            }
        }),
    };

    let alle = nachweise(h, konto.id)?;
    let mut im_monat = Vec::new();
    for n in alle.iter().filter(|n| n.bis >= erster && n.bis <= letzter) {
        im_monat.push(vergleichen(h, konto.id, n)?);
    }
    let danach = match alle.iter().find(|n| n.bis > letzter) {
        Some(n) => Some(vergleichen(h, konto.id, n)?),
        None => None,
    };
    let davor = alle.iter().rfind(|n| n.bis < erster).cloned();

    // Die jüngste Abweichung im Monat zählt (Unterschiede summieren sich über die Zeit).
    let abweichung = im_monat
        .iter()
        .rev()
        .find(|v| v.differenz != Cent::NULL)
        .cloned();
    let letzter_im_monat = im_monat.last().map(|v| v.nachweis.bis);
    let danach_stimmt = danach.as_ref().is_some_and(|v| v.differenz == Cent::NULL);
    let status = if abweichung.is_some() {
        Status::Differenz
    } else if !monat_vorbei {
        Status::Offen
    } else if letzter_im_monat == Some(letzter) || danach_stimmt {
        Status::Stimmt
    } else if im_monat.is_empty() {
        Status::KeinNachweis
    } else {
        Status::Offen
    };

    // Noch nicht belegt: ab dem Tag nach dem letzten Nachweis bis zum Stichtag.
    let belegt_bis = letzter_im_monat
        .or(davor.as_ref().map(|n| n.bis))
        .unwrap_or(konto.anfangsdatum);
    let offen_von = (belegt_bis + Duration::days(1)).max(erster);
    let offen = (status != Status::Stimmt && !danach_stimmt && offen_von <= stichtag)
        .then_some((offen_von, stichtag));

    Ok(KontoMonat {
        konto: konto.clone(),
        monat,
        stichtag,
        monat_vorbei,
        anfang: anfang_kennzahl,
        eingaenge,
        ausgaenge,
        anzahl,
        vorgemerkt,
        ende,
        im_monat,
        danach,
        davor,
        status,
        abweichung,
        offen,
    })
}

/// Alle Konten eines Monats.
pub fn monat_rechnen(h: &Haushalt, monat: Monat, heute: Tag) -> Ergebnis<Vec<KontoMonat>> {
    konten_im_monat(h, monat)?
        .iter()
        .map(|k| konto_monat(h, k, monat, heute))
        .collect()
}

/// Stand eines Kontos beim Abschluss, wie er gespeichert wurde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Festgehalten {
    pub anfang: Cent,
    pub eingaenge: Cent,
    pub ausgaenge: Cent,
    pub ende: Cent,
    pub nachweis: Option<(Tag, Cent)>,
    /// `stimmt` oder `ohne_nachweis`
    pub status: String,
}

/// Was sich seit dem Abschluss am Monatsende eines Kontos geändert hat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeitAbschluss {
    pub festgehalten: Festgehalten,
    /// Ende jetzt − Ende beim Abschluss.
    pub aenderung: Cent,
    /// Davon durch Nachträge begründet.
    pub begruendet: Cent,
    /// Davon ohne Begründung (Änderung − begründet).
    pub unbegruendet: Cent,
}

/// Vergleicht den gespeicherten Stand beim Abschluss mit dem jetzigen Ende.
/// `begruendet` ist die Summe der Nachträge nach dem Abschluss (siehe `sperre::nachtraege_seit`).
pub fn seit_abschluss(
    festgehalten: Festgehalten,
    ende_jetzt: Cent,
    begruendet: Cent,
) -> SeitAbschluss {
    let aenderung = ende_jetzt - festgehalten.ende;
    SeitAbschluss {
        festgehalten,
        aenderung,
        begruendet,
        unbegruendet: aenderung - begruendet,
    }
}

/// Sparquote in Promille, kaufmännisch gerundet (ganze Zahlen, keine Kommazahlen).
/// `None`, wenn es keine Einnahmen gibt.
pub fn sparquote_promille(einnahmen: Cent, gespart: Cent) -> Option<i64> {
    let e = einnahmen.als_cent();
    if e <= 0 {
        return None;
    }
    let g = gespart.als_cent() as i128 * 1000;
    let e = e as i128;
    let gerundet = if g >= 0 {
        (g + e / 2) / e
    } else {
        -((-g + e / 2) / e)
    };
    Some(gerundet as i64)
}

/// „12,3 %“, „−4,0 %“
pub fn promille_text(p: i64) -> String {
    let minus = if p < 0 { "−" } else { "" };
    let a = p.abs();
    format!("{minus}{},{} %", a / 10, a % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparquote_gerundet() {
        assert_eq!(
            sparquote_promille(Cent::new(100000), Cent::new(12345)),
            Some(123)
        );
        assert_eq!(sparquote_promille(Cent::new(300), Cent::new(1)), Some(3));
        assert_eq!(sparquote_promille(Cent::new(2000), Cent::new(1)), Some(1));
        assert_eq!(
            sparquote_promille(Cent::new(100000), Cent::new(-4049)),
            Some(-40)
        );
        assert_eq!(sparquote_promille(Cent::NULL, Cent::new(5)), None);
        assert_eq!(promille_text(123), "12,3 %");
        assert_eq!(promille_text(-40), "−4,0 %");
        assert_eq!(promille_text(5), "0,5 %");
    }
}
