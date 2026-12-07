//! Tilgungsplan und Varianten zum Stichtag. Die **eine Rechenstelle** für Zins, Tilgung,
//! Restschuld, Zinsersparnis und die Grenze der Wechselkosten.
//!
//! Gerechnet wird nur mit ganzen Cent. Der Zins einer Rate ist
//! `Restschuld × Sollzins × Monate der Rate ÷ 12`, kaufmännisch auf den Cent gerundet
//! (jeder Monat zählt gleich, wie bei Ratenkrediten üblich).

use crate::datum::Tag;
use crate::geld::Cent;
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Fehler};

/// Mehr Raten rechnet das Programm nicht (100 Jahre monatlich) – schützt vor Endlosschleifen.
const HOECHSTENS_RATEN: usize = 1200;

/// Rate, Sollzins und Gebühr ab einem Tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    pub ab: Tag,
    pub rate: Cent,
    /// Sollzins im Jahr in Tausendstel Prozent: 4790 = 4,79 %.
    pub zins: i64,
    /// Gebühr je Rate, in der Rate enthalten.
    pub gebuehr: Cent,
}

/// Was der Tilgungsplan braucht.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Darlehen {
    pub betrag: Cent,
    pub erste_rate: Tag,
    /// Abstand der Raten in Monaten (1, 3, 6 oder 12).
    pub abstand_monate: i32,
    /// Aufsteigend nach `ab`. Der erste Stand gilt auch für alle Tage davor.
    pub staende: Vec<Stand>,
    /// Laut Vertrag letzte Rate: Dann wird dort der ganze Rest fällig.
    pub letzte_rate: Option<Tag>,
}

/// Eine Zeile des Tilgungsplans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rate {
    pub nr: usize,
    pub datum: Tag,
    /// Was abgebucht wird: Zins + Tilgung + Gebühr.
    pub rate: Cent,
    pub zins: Cent,
    pub tilgung: Cent,
    pub gebuehr: Cent,
    /// Zusätzliche Tilgung an diesem Tag (Sondertilgung), nicht in `rate` enthalten.
    pub sondertilgung: Cent,
    /// Restschuld nach dieser Rate.
    pub rest: Cent,
}

/// „4,79 %“ aus 4790.
pub fn zins_text(tausendstel: i64) -> String {
    let ganz = tausendstel / 1000;
    let rest = tausendstel % 1000;
    let mut nach = format!("{rest:03}");
    while nach.len() > 2 && nach.ends_with('0') {
        nach.pop();
    }
    format!("{ganz},{nach} %")
}

/// Liest „4,79“, „4,79 %“ oder „0“ in Tausendstel Prozent. Höchstens drei Stellen nach dem Komma.
pub fn zins_lesen(text: &str) -> Ergebnis<i64> {
    let t: String = text
        .trim()
        .trim_end_matches('%')
        .trim()
        .replace('.', ",")
        .to_string();
    let fehler = || {
        Fehler::Ungueltig(format!(
            "„{}“ ist kein gültiger Zinssatz. Erwartet wird zum Beispiel 4,79",
            text.trim()
        ))
    };
    if t.is_empty() {
        return Ok(0);
    }
    let (ganz, nach) = t.split_once(',').unwrap_or((&t, ""));
    if ganz.is_empty()
        || !ganz.chars().all(|c| c.is_ascii_digit())
        || !nach.chars().all(|c| c.is_ascii_digit())
        || nach.len() > 3
        || ganz.len() > 3
    {
        return Err(fehler());
    }
    let ganz: i64 = ganz.parse().map_err(|_| fehler())?;
    let nach: i64 = format!("{nach:0<3}").parse().map_err(|_| fehler())?;
    Ok(ganz * 1000 + nach)
}

/// Zins für eine Rate, kaufmännisch gerundet.
pub fn zins_der_rate(rest: Cent, zins_tausendstel: i64, monate: i32) -> Cent {
    let zaehler = rest.als_cent() as i128 * zins_tausendstel as i128 * monate as i128;
    let nenner = 12 * 100_000_i128;
    Cent::new(((zaehler * 2 + nenner) / (nenner * 2)) as i64)
}

/// Der Tag der n-ten Rate (ab 0): gleicher Tag im Monat wie die erste, in kurzen Monaten der letzte.
pub fn ratentag(erste: Tag, abstand_monate: i32, n: usize) -> Tag {
    Monat::von(erste)
        .plus(abstand_monate * n as i32)
        .tag(erste.day())
}

fn stand_am(d: &Darlehen, tag: Tag) -> Option<&Stand> {
    d.staende
        .iter()
        .rfind(|s| s.ab <= tag)
        .or_else(|| d.staende.first())
}

/// Tilgungsplan wie vereinbart.
pub fn plan(d: &Darlehen) -> Ergebnis<Vec<Rate>> {
    plan_mit(d, &[])
}

/// Tilgungsplan mit Sondertilgungen: Jede wird mit der ersten Rate an oder nach ihrem Tag
/// zusätzlich getilgt. Die Rate bleibt gleich, die Laufzeit wird kürzer.
pub fn plan_mit(d: &Darlehen, sondertilgungen: &[(Tag, Cent)]) -> Ergebnis<Vec<Rate>> {
    if d.abstand_monate < 1 {
        return Err(Fehler::Ungueltig(
            "Ein Tilgungsplan braucht regelmäßige Raten.".into(),
        ));
    }
    let mut offen: Vec<(Tag, Cent)> = sondertilgungen.to_vec();
    offen.sort();
    let mut rest = d.betrag;
    let mut zeilen = Vec::new();
    for n in 0..HOECHSTENS_RATEN {
        if rest == Cent::NULL {
            break;
        }
        let datum = ratentag(d.erste_rate, d.abstand_monate, n);
        let Some(stand) = stand_am(d, datum) else {
            return Err(Fehler::Ungueltig("Dem Vertrag fehlt die Rate.".into()));
        };
        let zins = zins_der_rate(rest, stand.zins, d.abstand_monate);
        let alles = rest + zins + stand.gebuehr;
        let letzte = d.letzte_rate.is_some_and(|l| datum >= l);
        if letzte || stand.rate >= alles {
            zeilen.push(Rate {
                nr: n + 1,
                datum,
                rate: alles,
                zins,
                tilgung: rest,
                gebuehr: stand.gebuehr,
                sondertilgung: Cent::NULL,
                rest: Cent::NULL,
            });
            rest = Cent::NULL;
            break;
        }
        let tilgung = stand.rate - zins - stand.gebuehr;
        if tilgung <= Cent::NULL {
            return Err(Fehler::Ungueltig(format!(
                "Die Rate von {} deckt Zinsen und Gebühren ({}) nicht – so wird der Kredit nie kleiner. Bitte Rate, Zins und Darlehensbetrag prüfen.",
                stand.rate.anzeigen(),
                (zins + stand.gebuehr).anzeigen()
            )));
        }
        rest -= tilgung;
        let mut sonder = Cent::NULL;
        while let Some((tag, betrag)) = offen.first().copied() {
            if tag > datum {
                break;
            }
            offen.remove(0);
            let betrag = betrag.min(rest);
            sonder += betrag;
            rest -= betrag;
        }
        zeilen.push(Rate {
            nr: n + 1,
            datum,
            rate: stand.rate,
            zins,
            tilgung,
            gebuehr: stand.gebuehr,
            sondertilgung: sonder,
            rest,
        });
    }
    if rest != Cent::NULL {
        return Err(Fehler::Ungueltig(
            "Mit dieser Rate ist der Kredit auch nach 1.200 Raten nicht bezahlt. Bitte die Angaben prüfen."
                .into(),
        ));
    }
    Ok(zeilen)
}

/// Zinsen und Gebühren aller Raten nach dem Stichtag.
fn kosten_nach(zeilen: &[Rate], stichtag: Tag) -> (usize, Cent) {
    let danach: Vec<&Rate> = zeilen.iter().filter(|z| z.datum > stichtag).collect();
    (
        danach.len(),
        danach.iter().map(|z| z.zins + z.gebuehr).sum(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarianteArt {
    Weiterzahlen,
    Sondertilgen,
    Abloesen,
    Umschulden,
}

impl VarianteArt {
    pub fn als_text(self) -> &'static str {
        match self {
            VarianteArt::Weiterzahlen => "weiterzahlen",
            VarianteArt::Sondertilgen => "sondertilgen",
            VarianteArt::Abloesen => "abloesen",
            VarianteArt::Umschulden => "umschulden",
        }
    }
}

/// Ergebnis einer Variante zum Stichtag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variante {
    pub art: VarianteArt,
    /// Was am Stichtag zusätzlich zur Rate gezahlt wird (Sondertilgung bzw. Restschuld).
    pub einmalig: Cent,
    /// Raten nach dem Stichtag.
    pub raten: usize,
    pub letzte_rate: Option<Tag>,
    /// Zinsen und Gebühren nach dem Stichtag.
    pub zinsen: Cent,
    /// Wechselkosten (Entschädigung der Bank, Gebühren des neuen Vertrags).
    pub kosten: Cent,
    /// Die Wechselkosten sind die gesetzliche Obergrenze, weil keine eingegeben wurden.
    pub kosten_geschaetzt: bool,
    /// Zinsen der Ausgangslage minus Zinsen dieser Variante (ohne Wechselkosten).
    pub zinsersparnis: Cent,
    /// Zinsersparnis minus Wechselkosten. Negativ = lohnt sich nicht.
    pub ersparnis: Cent,
    /// Bis zu diesen Wechselkosten lohnt es sich (= Zinsersparnis).
    pub grenze: Cent,
}

/// Wünsche für die Varianten. Fehlt etwas, wird die Variante nicht gerechnet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wuensche {
    pub sondertilgung: Option<Cent>,
    /// Wechselkosten laut Vertrag oder Angebot. `None` = gesetzliche Obergrenze annehmen.
    pub kosten: Option<Cent>,
    /// Sollzins eines neuen Kredits in Tausendstel Prozent.
    pub neuer_zins: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Varianten {
    /// Die Rate, zu der gerechnet wird: die erste an oder nach dem gewünschten Stichtag.
    pub stichtag: Tag,
    /// Restschuld nach der Rate am Stichtag.
    pub restschuld: Cent,
    pub liste: Vec<Variante>,
}

/// Gesetzliche Obergrenze der Entschädigung bei vorzeitiger Rückzahlung eines Verbraucherkredits:
/// 1 % des vorzeitig gezahlten Betrags, 0,5 % bei höchstens einem Jahr Restlaufzeit, nie mehr als
/// die Zinsen, die der Bank entgehen.
pub fn hoechste_entschaedigung(betrag: Cent, restmonate: i32, entgangene_zinsen: Cent) -> Cent {
    let teiler = if restmonate <= 12 { 200 } else { 100 };
    let anteil = Cent::new((betrag.als_cent() * 2 + teiler) / (teiler * 2));
    anteil.min(entgangene_zinsen).max(Cent::NULL)
}

/// Varianten zum selben Stichtag: weiterzahlen, sondertilgen, ablösen, umschulden.
pub fn varianten(d: &Darlehen, stichtag: Tag, w: &Wuensche) -> Ergebnis<Option<Varianten>> {
    let basis = plan(d)?;
    let Some(stelle) = basis.iter().position(|z| z.datum >= stichtag) else {
        return Ok(None);
    };
    let tag = basis[stelle].datum;
    let rest = basis[stelle].rest;
    let (raten0, zinsen0) = kosten_nach(&basis, tag);
    let restmonate = raten0 as i32 * d.abstand_monate;
    let mut liste = vec![Variante {
        art: VarianteArt::Weiterzahlen,
        einmalig: Cent::NULL,
        raten: raten0,
        letzte_rate: basis.last().map(|z| z.datum),
        zinsen: zinsen0,
        kosten: Cent::NULL,
        kosten_geschaetzt: false,
        zinsersparnis: Cent::NULL,
        ersparnis: Cent::NULL,
        grenze: Cent::NULL,
    }];
    if rest == Cent::NULL {
        return Ok(Some(Varianten {
            stichtag: tag,
            restschuld: rest,
            liste,
        }));
    }
    let kosten_fuer = |betrag: Cent, zinsersparnis: Cent| match w.kosten {
        Some(k) => (k, false),
        None => (
            hoechste_entschaedigung(betrag, restmonate, zinsersparnis),
            true,
        ),
    };
    if let Some(sonder) = w.sondertilgung.filter(|s| *s > Cent::NULL) {
        let sonder = sonder.min(rest);
        let neu = plan_mit(d, &[(tag, sonder)])?;
        let (raten, zinsen) = kosten_nach(&neu, tag);
        let zinsersparnis = zinsen0 - zinsen;
        let (kosten, geschaetzt) = kosten_fuer(sonder, zinsersparnis);
        liste.push(Variante {
            art: VarianteArt::Sondertilgen,
            einmalig: sonder,
            raten,
            letzte_rate: neu.last().map(|z| z.datum),
            zinsen,
            kosten,
            kosten_geschaetzt: geschaetzt,
            zinsersparnis,
            ersparnis: zinsersparnis - kosten,
            grenze: zinsersparnis,
        });
    }
    {
        let (kosten, geschaetzt) = kosten_fuer(rest, zinsen0);
        liste.push(Variante {
            art: VarianteArt::Abloesen,
            einmalig: rest,
            raten: 0,
            letzte_rate: Some(tag),
            zinsen: Cent::NULL,
            kosten,
            kosten_geschaetzt: geschaetzt,
            zinsersparnis: zinsen0,
            ersparnis: zinsen0 - kosten,
            grenze: zinsen0,
        });
    }
    if let Some(zins) = w.neuer_zins {
        // Neuer Kredit über die Restschuld, gleiche Rate, ohne laufende Gebühr.
        let alte_rate = stand_am(d, tag).map(|s| s.rate).unwrap_or_default();
        let neu = plan(&Darlehen {
            betrag: rest,
            // Gleicher Tag im Monat wie bisher: von der ersten Rate aus gezählt, nicht vom
            // Stichtag – sonst würde aus „am 31.“ nach einem Februar „am 28.“.
            erste_rate: ratentag(d.erste_rate, d.abstand_monate, stelle + 1),
            abstand_monate: d.abstand_monate,
            staende: vec![Stand {
                ab: tag,
                rate: alte_rate,
                zins,
                gebuehr: Cent::NULL,
            }],
            letzte_rate: None,
        })?;
        let zinsen: Cent = neu.iter().map(|z| z.zins).sum();
        let zinsersparnis = zinsen0 - zinsen;
        let (kosten, geschaetzt) = kosten_fuer(rest, zinsen0);
        liste.push(Variante {
            art: VarianteArt::Umschulden,
            einmalig: Cent::NULL,
            raten: neu.len(),
            letzte_rate: neu.last().map(|z| z.datum),
            zinsen,
            kosten,
            kosten_geschaetzt: geschaetzt,
            zinsersparnis,
            ersparnis: zinsersparnis - kosten,
            grenze: zinsersparnis,
        });
    }
    Ok(Some(Varianten {
        stichtag: tag,
        restschuld: rest,
        liste,
    }))
}

/// Schritt 9 · K: Ihr Zins gegen einen anderen Zins (z. B. den Durchschnitt der Bundesbank) –
/// ab der ersten Rate an oder nach dem Stichtag, mit **gleicher Rate** und gleicher Gebühr. Gibt es
/// laut Vertrag eine letzte Rate, wird dort wie vereinbart der ganze Rest fällig (gleiches Ende).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZinsVergleich {
    /// Die Rate, ab der verglichen wird: die erste an oder nach dem gewünschten Stichtag.
    pub stichtag: Tag,
    /// Restschuld nach der Rate am Stichtag.
    pub restschuld: Cent,
    /// Raten, Zinsen (ohne Gebühren) und letzte Rate nach dem Stichtag – wie vereinbart …
    pub raten_eigen: usize,
    pub zinsen_eigen: Cent,
    pub letzte_eigen: Tag,
    /// … und mit dem anderen Zins.
    pub raten_anders: usize,
    pub zinsen_anders: Cent,
    pub letzte_anders: Tag,
}

/// Rechnet [`ZinsVergleich`]. `Ok(None)`, wenn nach dem Stichtag nichts mehr offen ist.
pub fn bei_anderem_zins(d: &Darlehen, stichtag: Tag, zins: i64) -> Ergebnis<Option<ZinsVergleich>> {
    bei_anderem_zins_mit(d, stichtag, zins, &[])
}

/// Wie [`bei_anderem_zins`], mit umgesetzten Sondertilgungen (wie [`plan_mit`]): Schon geleistete
/// stecken in der Restschuld am Stichtag, spätere tilgen auf beiden Seiten gleich.
pub fn bei_anderem_zins_mit(
    d: &Darlehen,
    stichtag: Tag,
    zins: i64,
    sondertilgungen: &[(Tag, Cent)],
) -> Ergebnis<Option<ZinsVergleich>> {
    let basis = plan_mit(d, sondertilgungen)?;
    let Some(stelle) = basis.iter().position(|z| z.datum >= stichtag) else {
        return Ok(None);
    };
    let tag = basis[stelle].datum;
    let rest = basis[stelle].rest;
    if rest == Cent::NULL {
        return Ok(None);
    }
    let eigen: Vec<&Rate> = basis.iter().filter(|z| z.datum > tag).collect();
    let spaeter: Vec<(Tag, Cent)> = sondertilgungen
        .iter()
        .copied()
        .filter(|(t, _)| *t > tag)
        .collect();
    let anders = plan_mit(
        &Darlehen {
            betrag: rest,
            // Gleicher Tag im Monat wie bisher (auch der Monatsletzte bleibt der Monatsletzte).
            erste_rate: ratentag(d.erste_rate, d.abstand_monate, stelle + 1),
            abstand_monate: d.abstand_monate,
            staende: d
                .staende
                .iter()
                .map(|s| Stand { zins, ..s.clone() })
                .collect(),
            letzte_rate: d.letzte_rate,
        },
        &spaeter,
    )?;
    Ok(Some(ZinsVergleich {
        stichtag: tag,
        restschuld: rest,
        raten_eigen: eigen.len(),
        zinsen_eigen: eigen.iter().map(|z| z.zins).sum(),
        letzte_eigen: eigen.last().map_or(tag, |z| z.datum),
        raten_anders: anders.len(),
        zinsen_anders: anders.iter().map(|z| z.zins).sum(),
        letzte_anders: anders.last().map_or(tag, |z| z.datum),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn darlehen(betrag: i64, rate: i64, zins: i64) -> Darlehen {
        Darlehen {
            betrag: Cent::new(betrag),
            erste_rate: date!(2026 - 01 - 31),
            abstand_monate: 1,
            staende: vec![Stand {
                ab: date!(2026 - 01 - 31),
                rate: Cent::new(rate),
                zins,
                gebuehr: Cent::NULL,
            }],
            letzte_rate: None,
        }
    }

    #[test]
    fn zins_lesen_und_zeigen() {
        assert_eq!(zins_lesen("4,79").unwrap(), 4790);
        assert_eq!(zins_lesen("4.79 %").unwrap(), 4790);
        assert_eq!(zins_lesen("0").unwrap(), 0);
        assert_eq!(zins_lesen("").unwrap(), 0);
        assert_eq!(zins_lesen("3,125").unwrap(), 3125);
        assert!(zins_lesen("4,7999").is_err());
        assert!(zins_lesen("vier").is_err());
        assert_eq!(zins_text(4790), "4,79 %");
        assert_eq!(zins_text(0), "0,00 %");
        assert_eq!(zins_text(3125), "3,125 %");
        assert_eq!(zins_text(12000), "12,00 %");
    }

    #[test]
    fn zins_kaufmaennisch_gerundet() {
        // 1.000,00 € zu 6 % im Monat: genau 5,00 €.
        assert_eq!(zins_der_rate(Cent::new(100_000), 6000, 1), Cent::new(500));
        // 1.234,56 € zu 4,79 %: 4,9279… € → 4,93 €.
        assert_eq!(zins_der_rate(Cent::new(123_456), 4790, 1), Cent::new(493));
        // Genau ein halber Cent wird aufgerundet: 1,00 € × 6 % ÷ 12 = 0,005 € → 0,01 €.
        assert_eq!(zins_der_rate(Cent::new(100), 6000, 1), Cent::new(1));
        assert_eq!(zins_der_rate(Cent::new(99), 6000, 1), Cent::NULL);
        assert_eq!(zins_der_rate(Cent::new(100_000), 6000, 3), Cent::new(1500));
    }

    #[test]
    fn monatsende_bleibt_monatsende() {
        let d = darlehen(30_000, 10_000, 0);
        let p = plan(&d).unwrap();
        assert_eq!(
            p.iter().map(|z| z.datum).collect::<Vec<_>>(),
            vec![
                date!(2026 - 01 - 31),
                date!(2026 - 02 - 28),
                date!(2026 - 03 - 31)
            ]
        );
    }

    #[test]
    fn summe_der_tilgung_ist_das_darlehen() {
        let d = darlehen(1_000_000, 30_000, 4790);
        let p = plan(&d).unwrap();
        assert_eq!(p.iter().map(|z| z.tilgung).sum::<Cent>(), d.betrag);
        assert_eq!(p.last().unwrap().rest, Cent::NULL);
        for z in &p {
            assert_eq!(z.rate, z.zins + z.tilgung + z.gebuehr);
        }
        assert!(p.last().unwrap().rate <= Cent::new(30_000));
    }

    #[test]
    fn rate_zu_klein_wird_erklaert() {
        let d = darlehen(1_000_000, 1_000, 12000);
        assert!(plan(&d).unwrap_err().to_string().contains("deckt"));
    }

    #[test]
    fn anderer_zins_gleiche_rate_gleiche_rechnung_wie_der_plan() {
        // 10.000,00 € zu 6 %, 300,00 €: gegen denselben Zins kein Unterschied.
        let d = darlehen(1_000_000, 30_000, 6000);
        let gleich = bei_anderem_zins(&d, date!(2026 - 06 - 15), 6000)
            .unwrap()
            .unwrap();
        assert_eq!(gleich.stichtag, date!(2026 - 06 - 30));
        assert_eq!(gleich.zinsen_eigen, gleich.zinsen_anders);
        assert_eq!(gleich.letzte_eigen, gleich.letzte_anders);
        // 4 % statt 6 %: weniger Zinsen, früher fertig.
        let weniger = bei_anderem_zins(&d, date!(2026 - 06 - 15), 4000)
            .unwrap()
            .unwrap();
        assert!(weniger.zinsen_anders < weniger.zinsen_eigen);
        assert!(weniger.letzte_anders < weniger.letzte_eigen);
        assert!(weniger.raten_anders < weniger.raten_eigen);
        // Nach der letzten Rate gibt es nichts zu vergleichen.
        assert_eq!(
            bei_anderem_zins(&d, date!(2040 - 01 - 01), 4000).unwrap(),
            None
        );
    }

    #[test]
    fn umschulden_behaelt_den_tag_im_monat_auch_nach_einem_kurzen_monat() {
        // Raten am 31.; Stichtag ist die Rate am 28.02. Die neue Ratenreihe läuft weiter am
        // Monatsletzten (31.03., 30.04., …), nicht am 28.
        let d = darlehen(1_000_000, 30_000, 6000);
        let v = varianten(
            &d,
            date!(2026 - 02 - 15),
            &Wuensche {
                neuer_zins: Some(4000),
                ..Wuensche::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(v.stichtag, date!(2026 - 02 - 28));
        let um = v
            .liste
            .iter()
            .find(|x| x.art == VarianteArt::Umschulden)
            .unwrap();
        let weiter = &v.liste[0];
        let letzte = um.letzte_rate.unwrap();
        // Die letzte Rate liegt am Monatsletzten ihres Monats.
        assert_eq!(letzte, ratentag(d.erste_rate, 1, 1 + um.raten));
        assert_eq!(
            letzte.day(),
            Monat::von(letzte).letzter().day(),
            "letzte Rate {letzte}"
        );
        // Gleicher Zins wie bisher: dieselben Termine wie beim Weiterzahlen.
        let gleich = varianten(
            &d,
            date!(2026 - 02 - 15),
            &Wuensche {
                neuer_zins: Some(6000),
                ..Wuensche::default()
            },
        )
        .unwrap()
        .unwrap();
        let um_gleich = gleich
            .liste
            .iter()
            .find(|x| x.art == VarianteArt::Umschulden)
            .unwrap();
        assert_eq!(um_gleich.letzte_rate, weiter.letzte_rate);
        assert_eq!(um_gleich.zinsen, weiter.zinsen);
    }

    #[test]
    fn hoechste_entschaedigung_nach_restlaufzeit() {
        assert_eq!(
            hoechste_entschaedigung(Cent::new(200_000), 24, Cent::new(99_999)),
            Cent::new(2_000)
        );
        assert_eq!(
            hoechste_entschaedigung(Cent::new(200_000), 12, Cent::new(99_999)),
            Cent::new(1_000)
        );
        assert_eq!(
            hoechste_entschaedigung(Cent::new(200_000), 24, Cent::new(150)),
            Cent::new(150)
        );
    }
}
