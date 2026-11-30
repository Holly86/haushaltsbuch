//! camt.053 (Kontoauszug) und camt.052 (Umsatzliste) nach ISO 20022, auch als ZIP mehrerer Dateien.
//!
//! Gelesen werden die Bausteine, die alle Versionen (001.02 bis 001.08) gemeinsam haben;
//! Namensräume werden nicht ausgewertet, nur die Namen der Elemente.

use super::text;
use super::zuordnung::Teil;
use crate::auszug::{Auszug, AuszugUmsatz, KontoHinweis};
use crate::datum::Tag;
use crate::geld::Cent;
use crate::{Ergebnis, Fehler};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::io::Read;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// camt.053: Kontoauszug mit Anfangs- und Endsaldo.
    Auszug,
    /// camt.052: Umsatzliste untertags.
    Umsatzliste,
}

/// Ist das ein camt-Dokument? (schnell, am Text)
pub fn ist_camt(text: &str) -> Option<Art> {
    if !text.trim_start().starts_with('<') {
        return None;
    }
    if text.contains("BkToCstmrStmt") {
        Some(Art::Auszug)
    } else if text.contains("BkToCstmrAcctRpt") {
        Some(Art::Umsatzliste)
    } else {
        None
    }
}

pub fn ist_zip(inhalt: &[u8]) -> bool {
    inhalt.starts_with(b"PK\x03\x04")
}

/// Alle XML-Dateien aus einem ZIP (Sparkassen liefern camt oft so).
pub fn zip_auspacken(inhalt: &[u8]) -> Ergebnis<Vec<(String, Vec<u8>)>> {
    let mut archiv = zip::ZipArchive::new(std::io::Cursor::new(inhalt))
        .map_err(|_| Fehler::Ungueltig("Das ZIP-Archiv lässt sich nicht öffnen.".into()))?;
    let mut dateien = Vec::new();
    for i in 0..archiv.len() {
        let mut datei = archiv
            .by_index(i)
            .map_err(|_| Fehler::Ungueltig("Eine Datei im ZIP-Archiv ist beschädigt.".into()))?;
        let name = datei.name().map(|n| n.into_owned()).unwrap_or_default();
        if !name.to_lowercase().ends_with(".xml") {
            continue;
        }
        let mut daten = Vec::new();
        datei
            .read_to_end(&mut daten)
            .map_err(|_| Fehler::Ungueltig("Eine Datei im ZIP-Archiv ist beschädigt.".into()))?;
        dateien.push((name, daten));
    }
    dateien.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(dateien)
}

#[derive(Default)]
struct Saldo {
    art: String,
    betrag: Option<Cent>,
    haben: bool,
    tag: Option<Tag>,
}

#[derive(Default)]
struct Eintrag {
    betrag: Option<Cent>,
    haben: bool,
    status: String,
    buchung: Option<Tag>,
    wert: Option<Tag>,
    glaeubiger: Option<String>,
    schuldner: Option<String>,
    zweck: Vec<String>,
    info: String,
    mandat: Option<String>,
    glaeubiger_id: Option<String>,
    /// Konto des Zahlungsempfängers (bei Ausgängen die Gegenseite).
    glaeubiger_iban: Option<String>,
    /// Konto des Zahlers (bei Eingängen die Gegenseite).
    schuldner_iban: Option<String>,
}

#[derive(Default)]
struct Bericht {
    iban: Option<String>,
    sonstiges: Option<String>,
    waehrung: Option<String>,
    von: Option<Tag>,
    bis: Option<Tag>,
    salden: Vec<Saldo>,
    eintraege: Vec<Eintrag>,
    kontoname: Option<String>,
}

fn endet(pfad: &[String], ende: &[&str]) -> bool {
    pfad.len() >= ende.len()
        && pfad[pfad.len() - ende.len()..]
            .iter()
            .zip(ende)
            .all(|(a, b)| a == b)
}

fn betrag(t: &str) -> Option<Cent> {
    text::betrag_lesen(t, Some(text::Dezimal::Punkt))
}

/// Liest ein camt-Dokument in Auszüge (je `Stmt`/`Rpt` einer).
pub fn lesen(xml: &str) -> Ergebnis<Vec<Teil>> {
    let mut leser = Reader::from_str(xml);
    let mut pfad: Vec<String> = Vec::new();
    let mut berichte: Vec<Bericht> = Vec::new();
    let mut text_puffer = String::new();
    loop {
        let ereignis = leser
            .read_event()
            .map_err(|e| Fehler::Ungueltig(format!("Die XML-Datei ist fehlerhaft: {e}")))?;
        match ereignis {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_string();
                text_puffer.clear();
                match name.as_str() {
                    "Stmt" | "Rpt" => berichte.push(Bericht::default()),
                    "Bal" if pfad.last().is_some_and(|p| p == "Stmt" || p == "Rpt") => {
                        if let Some(b) = berichte.last_mut() {
                            b.salden.push(Saldo::default());
                        }
                    }
                    "Ntry" => {
                        if let Some(b) = berichte.last_mut() {
                            b.eintraege.push(Eintrag::default());
                        }
                    }
                    _ => {}
                }
                pfad.push(name);
            }
            Event::Empty(_) => {}
            Event::Text(t) => text_puffer.push_str(&t.xml10_content()),
            Event::CData(t) => text_puffer.push_str(&t.into_inner()),
            Event::GeneralRef(r) => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    text_puffer.push(c);
                } else {
                    text_puffer.push_str(match r.as_ref() {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "quot" => "\"",
                        "apos" => "'",
                        _ => "",
                    });
                }
            }
            Event::End(_) => {
                let wert = text_puffer.trim().to_string();
                text_puffer.clear();
                if let Some(b) = berichte.last_mut() {
                    aufnehmen(b, &pfad, &wert);
                }
                pfad.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut teile = Vec::new();
    for b in berichte {
        if let Some(t) = auszug_bauen(b) {
            teile.push(t);
        }
    }
    Ok(teile)
}

fn aufnehmen(b: &mut Bericht, pfad: &[String], wert: &str) {
    let im_eintrag = pfad.iter().any(|p| p == "Ntry");
    let im_saldo = !im_eintrag && pfad.iter().any(|p| p == "Bal");
    if im_eintrag {
        let Some(e) = b.eintraege.last_mut() else {
            return;
        };
        let in_details = pfad.iter().any(|p| p == "NtryDtls");
        if !in_details && endet(pfad, &["Ntry", "Amt"]) {
            e.betrag = betrag(wert);
        } else if !in_details && endet(pfad, &["Ntry", "CdtDbtInd"]) {
            e.haben = wert == "CRDT";
        } else if (endet(pfad, &["Ntry", "Sts"]) || endet(pfad, &["Ntry", "Sts", "Cd"]))
            && !wert.is_empty()
        {
            // Ab Version 8 steht der Status in <Sts><Cd>; das umschließende <Sts> bleibt dann leer.
            e.status = wert.to_string();
        } else if endet(pfad, &["BookgDt", "Dt"]) || endet(pfad, &["BookgDt", "DtTm"]) {
            e.buchung = text::datum_lesen(wert);
        } else if endet(pfad, &["ValDt", "Dt"]) || endet(pfad, &["ValDt", "DtTm"]) {
            e.wert = text::datum_lesen(wert);
        } else if endet(pfad, &["RltdPties", "Cdtr", "Nm"])
            || endet(pfad, &["RltdPties", "Cdtr", "Pty", "Nm"])
        {
            e.glaeubiger.get_or_insert_with(|| wert.to_string());
        } else if endet(pfad, &["RltdPties", "Dbtr", "Nm"])
            || endet(pfad, &["RltdPties", "Dbtr", "Pty", "Nm"])
        {
            e.schuldner.get_or_insert_with(|| wert.to_string());
        } else if endet(pfad, &["RltdPties", "UltmtCdtr", "Nm"])
            || endet(pfad, &["UltmtCdtr", "Pty", "Nm"])
        {
            e.glaeubiger.get_or_insert_with(|| wert.to_string());
        } else if endet(pfad, &["RltdPties", "UltmtDbtr", "Nm"])
            || endet(pfad, &["UltmtDbtr", "Pty", "Nm"])
        {
            e.schuldner.get_or_insert_with(|| wert.to_string());
        } else if endet(pfad, &["RltdPties", "CdtrAcct", "Id", "IBAN"]) {
            e.glaeubiger_iban
                .get_or_insert_with(|| crate::auszug::iban_normal(wert));
        } else if endet(pfad, &["RltdPties", "DbtrAcct", "Id", "IBAN"]) {
            e.schuldner_iban
                .get_or_insert_with(|| crate::auszug::iban_normal(wert));
        } else if endet(pfad, &["RmtInf", "Ustrd"]) {
            if !wert.is_empty() {
                e.zweck.push(wert.to_string());
            }
        } else if endet(pfad, &["Ntry", "AddtlNtryInf"]) {
            e.info = wert.to_string();
        } else if endet(pfad, &["Refs", "MndtId"]) {
            e.mandat.get_or_insert_with(|| wert.to_string());
        } else if (endet(pfad, &["CdtrSchmeId", "Id", "PrvtId", "Othr", "Id"])
            || endet(pfad, &["Cdtr", "Id", "PrvtId", "Othr", "Id"])
            || endet(pfad, &["Cdtr", "Pty", "Id", "PrvtId", "Othr", "Id"]))
            && !wert.is_empty()
        {
            e.glaeubiger_id.get_or_insert_with(|| wert.to_string());
        }
    } else if im_saldo {
        let Some(s) = b.salden.last_mut() else { return };
        if endet(pfad, &["Bal", "Tp", "CdOrPrtry", "Cd"])
            || endet(pfad, &["Bal", "Tp", "CdOrPrtry", "Prtry"])
        {
            s.art = wert.to_string();
        } else if endet(pfad, &["Bal", "Amt"]) {
            s.betrag = betrag(wert);
        } else if endet(pfad, &["Bal", "CdtDbtInd"]) {
            s.haben = wert == "CRDT";
        } else if endet(pfad, &["Bal", "Dt", "Dt"]) || endet(pfad, &["Bal", "Dt", "DtTm"]) {
            s.tag = text::datum_lesen(wert);
        }
    } else if endet(pfad, &["Acct", "Id", "IBAN"]) {
        b.iban = Some(crate::auszug::iban_normal(wert));
    } else if endet(pfad, &["Acct", "Id", "Othr", "Id"]) {
        b.sonstiges = Some(wert.to_string());
    } else if endet(pfad, &["Acct", "Ccy"]) {
        b.waehrung = Some(wert.to_string());
    } else if endet(pfad, &["Acct", "Nm"]) {
        b.kontoname = Some(wert.to_string());
    } else if endet(pfad, &["FrToDt", "FrDtTm"]) || endet(pfad, &["FrToDt", "FrDt"]) {
        b.von = text::datum_lesen(wert);
    } else if endet(pfad, &["FrToDt", "ToDtTm"]) || endet(pfad, &["FrToDt", "ToDt"]) {
        b.bis = text::datum_lesen(wert);
    }
}

fn mit_vorzeichen(betrag: Cent, haben: bool) -> Cent {
    if haben {
        betrag.betrag()
    } else {
        -betrag.betrag()
    }
}

fn auszug_bauen(b: Bericht) -> Option<Teil> {
    let saldo = |arten: &[&str]| {
        b.salden
            .iter()
            .find(|s| arten.contains(&s.art.as_str()))
            .and_then(|s| Some((mit_vorzeichen(s.betrag?, s.haben), s.tag)))
    };
    let anfang = saldo(&["OPBD", "PRCD", "ITBD"]);
    let ende = saldo(&["CLBD"]);
    let mut umsaetze = Vec::new();
    for e in b.eintraege {
        let Some(betrag) = e.betrag else { continue };
        let betrag = mit_vorzeichen(betrag, e.haben);
        let Some(datum) = e.buchung.or(e.wert) else {
            continue;
        };
        let status = e.status.to_uppercase();
        if status == "INFO" {
            continue;
        }
        let gegenpartei = if e.haben { e.schuldner } else { e.glaeubiger }.unwrap_or_default();
        let mut zweck = e.zweck.join(" ");
        if zweck.is_empty() {
            zweck = e.info.clone();
        }
        umsaetze.push(AuszugUmsatz {
            datum,
            wertstellung: e.wert,
            betrag,
            gegenpartei,
            verwendungszweck: zweck,
            mandatsreferenz: e.mandat,
            glaeubiger_id: e.glaeubiger_id,
            // Je nach Richtung: Bei einem Eingang ist der Zahler die Gegenseite, sonst der Empfänger.
            gegen_iban: if e.haben {
                e.schuldner_iban
            } else {
                e.glaeubiger_iban
            },
            vorgemerkt: status == "PDNG" || status == "PENDING",
        });
    }
    let groesster = umsaetze.iter().map(|u| u.datum).max();
    let bis = [b.bis, ende.and_then(|e| e.1), groesster]
        .into_iter()
        .flatten()
        .max()?;
    let von = b.von.or_else(|| umsaetze.iter().map(|u| u.datum).min());
    let hinweis = KontoHinweis {
        iban: b.iban.clone(),
        sonstiges: if b.iban.is_none() {
            b.sonstiges.clone()
        } else {
            None
        },
    };
    let ende_tag: String = b
        .iban
        .as_deref()
        .map(|i| i[i.len().saturating_sub(4)..].to_string())
        .unwrap_or_default();
    let kontoname = b.kontoname.unwrap_or_else(|| {
        if ende_tag.is_empty() {
            "Neues Konto".into()
        } else {
            format!("Konto …{ende_tag}")
        }
    });
    Some(Teil {
        auszug: Auszug {
            konto: hinweis,
            von,
            bis,
            anfangssaldo: anfang.map(|a| a.0),
            endsaldo: ende.map(|e| e.0),
            waehrung: b.waehrung.unwrap_or_else(|| "EUR".into()),
            umsaetze,
        },
        kontoname,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    /// camt.052 in alter Form (Status als Text, Namen ohne <Pty>), mit Vormerkung und Sammelbuchung.
    const ALT: &str = r#"<?xml version="1.0"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.052.001.02"><BkToCstmrAcctRpt><Rpt>
<Acct><Id><IBAN>DE00 1234 5678 9012 3456 78</IBAN></Id><Ccy>EUR</Ccy><Nm>Girokonto</Nm></Acct>
<Ntry><Amt Ccy="EUR">10.5</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts>PDNG</Sts>
<BookgDt><DtTm>2026-11-30T09:00:00</DtTm></BookgDt>
<NtryDtls><TxDtls><RltdPties><Cdtr><Nm>Kiosk &amp; Co</Nm></Cdtr></RltdPties>
<RmtInf><Ustrd>Teil 1</Ustrd><Ustrd>Teil 2</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>
<Ntry><Amt Ccy="EUR">200.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Sts>BOOK</Sts>
<BookgDt><Dt>2026-11-29</Dt></BookgDt><ValDt><Dt>2026-11-28</Dt></ValDt><AddtlNtryInf>Sammelgutschrift</AddtlNtryInf>
<NtryDtls><TxDtls><Amt Ccy="EUR">50.00</Amt></TxDtls><TxDtls><Amt Ccy="EUR">150.00</Amt></TxDtls></NtryDtls></Ntry>
</Rpt></BkToCstmrAcctRpt></Document>"#;

    #[test]
    fn umsatzliste_alte_form_vormerkung_und_sammelbuchung() {
        assert_eq!(ist_camt(ALT), Some(Art::Umsatzliste));
        let teile = lesen(ALT).unwrap();
        assert_eq!(teile.len(), 1);
        let a = &teile[0].auszug;
        assert_eq!(a.konto.iban.as_deref(), Some("DE00123456789012345678"));
        assert_eq!(teile[0].kontoname, "Girokonto");
        assert_eq!(a.bis, date!(2026 - 11 - 30));
        assert_eq!((a.anfangssaldo, a.endsaldo), (None, None));
        let u = &a.umsaetze;
        assert_eq!(
            u.len(),
            2,
            "Sammelbuchung zählt einmal mit ihrem Gesamtbetrag"
        );
        assert_eq!(u[0].betrag, Cent::new(-1_050));
        assert!(u[0].vorgemerkt);
        assert_eq!(u[0].gegenpartei, "Kiosk & Co");
        assert_eq!(u[0].verwendungszweck, "Teil 1 Teil 2");
        assert_eq!(u[1].betrag, Cent::new(20_000));
        assert!(!u[1].vorgemerkt);
        assert_eq!(u[1].wertstellung, Some(date!(2026 - 11 - 28)));
        assert_eq!(u[1].verwendungszweck, "Sammelgutschrift");
    }

    #[test]
    fn vormerkung_ab_version_8() {
        let neu = ALT
            .replace("<Sts>PDNG</Sts>", "<Sts><Cd>PDNG</Cd></Sts>")
            .replace("<Sts>BOOK</Sts>", "<Sts><Cd>BOOK</Cd></Sts>");
        let u = &lesen(&neu).unwrap()[0].auszug.umsaetze;
        assert!(u[0].vorgemerkt && !u[1].vorgemerkt);
    }

    #[test]
    fn kaputtes_xml_ist_ein_verstaendlicher_fehler() {
        let f = lesen("<Document><BkToCstmrStmt><Stmt></Ntry>").unwrap_err();
        assert!(f.to_string().contains("XML-Datei ist fehlerhaft"), "{f}");
    }
}
