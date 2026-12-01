//! E-Rechnungen lesen: XRechnung (XML in den Schreibweisen UBL und CII) und ZUGFeRD/Factur-X
//! (CII-XML als Anhang in einem PDF).
//!
//! Gelesen werden nur die Angaben, die das Haushaltsbuch braucht. Namensräume werden nicht
//! ausgewertet, nur die Namen der Elemente. Beträge werden als Text in ganze Cent übertragen –
//! ohne Kommazahlen. Was nicht eindeutig lesbar ist, bleibt leer (lieber eine Lücke als eine
//! erfundene Zahl).

use crate::datum::{self, Tag};
use crate::geld::Cent;
use pdf_extract::{Document, Object};
use quick_xml::Reader;
use quick_xml::events::Event;
use serde::Serialize;
use time::{Date, Month};

/// Größere XML-Anhänge werden nicht gelesen (eine Rechnung ist wenige Kilobyte groß).
const HOECHSTENS_XML: usize = 8 * 1024 * 1024;

/// Die strukturierten Angaben einer E-Rechnung.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ERechnung {
    /// Klartext: „XRechnung (UBL)“, „XRechnung (CII)“ oder „ZUGFeRD/Factur-X“.
    pub format: String,
    /// Eine Gutschrift (Rechnungskorrektur) statt einer Rechnung.
    pub gutschrift: bool,
    pub aussteller: String,
    pub rechnungsnummer: String,
    pub datum: Option<Tag>,
    pub faellig: Option<Tag>,
    pub netto: Option<Cent>,
    pub umsatzsteuer: Option<Cent>,
    pub brutto: Option<Cent>,
    /// Noch zu zahlen (kann wegen Anzahlungen kleiner sein als brutto).
    pub zahlbetrag: Option<Cent>,
    /// IBAN des Ausstellers, ohne Leerzeichen.
    pub iban: Option<String>,
    /// Währung laut Rechnung, z. B. „EUR“.
    pub waehrung: String,
}

impl ERechnung {
    fn betrag_text(&self, betrag: Cent) -> String {
        if self.waehrung.is_empty() || self.waehrung == "EUR" {
            betrag.anzeigen()
        } else {
            format!("{} {}", betrag.zahl(), self.waehrung)
        }
    }

    /// Ein fertiger Satz für die Oberfläche, z. B.
    /// „E-Rechnung von Stadtwerke Beispiel, Nr. 2026-1147 vom 12.11.2026, fällig am 26.11.2026:
    /// 238,00 € (netto 200,00 € + 38,00 € Umsatzsteuer).“
    pub fn satz(&self) -> String {
        let mut s = String::from(if self.gutschrift {
            "E-Gutschrift"
        } else {
            "E-Rechnung"
        });
        if !self.aussteller.is_empty() {
            s.push_str(&format!(" von {}", self.aussteller));
        }
        if !self.rechnungsnummer.is_empty() {
            s.push_str(&format!(", Nr. {}", self.rechnungsnummer));
        }
        if let Some(tag) = self.datum {
            s.push_str(&format!(" vom {}", datum::anzeigen(tag)));
        }
        if let Some(tag) = self.faellig {
            s.push_str(&format!(", fällig am {}", datum::anzeigen(tag)));
        }
        match (self.brutto, self.netto, self.umsatzsteuer) {
            (Some(brutto), Some(netto), Some(ust)) => s.push_str(&format!(
                ": {} (netto {} + {} Umsatzsteuer)",
                self.betrag_text(brutto),
                self.betrag_text(netto),
                self.betrag_text(ust)
            )),
            (Some(brutto), _, _) => s.push_str(&format!(": {}", self.betrag_text(brutto))),
            _ => s.push_str(": Betrag nicht lesbar"),
        }
        s.push('.');
        s
    }

    /// Die Angaben als kurzer Text, je Zeile eine Angabe – als mitgegebener Text für den Eingang,
    /// damit Betrag, Datum und Aussteller auch ohne Texterkennung feststehen.
    pub fn als_text(&self) -> String {
        let mut zeilen = vec![format!(
            "{} ({})",
            if self.gutschrift {
                "Gutschrift"
            } else {
                "Rechnung"
            },
            self.format
        )];
        let mut dazu = |titel: &str, wert: Option<String>| {
            if let Some(w) = wert.filter(|w| !w.is_empty()) {
                zeilen.push(format!("{titel}: {w}"));
            }
        };
        dazu("Aussteller", Some(self.aussteller.clone()));
        dazu("Rechnungsnummer", Some(self.rechnungsnummer.clone()));
        dazu("Rechnungsdatum", self.datum.map(datum::anzeigen));
        dazu("Fällig am", self.faellig.map(datum::anzeigen));
        dazu("Nettobetrag", self.netto.map(|b| self.betrag_text(b)));
        dazu(
            "Umsatzsteuer",
            self.umsatzsteuer.map(|b| self.betrag_text(b)),
        );
        dazu("Rechnungsbetrag", self.brutto.map(|b| self.betrag_text(b)));
        dazu("Zu zahlen", self.zahlbetrag.map(|b| self.betrag_text(b)));
        dazu("IBAN", self.iban.clone());
        zeilen.join("\n")
    }
}

/// Liest eine E-Rechnung aus einer Datei: XRechnung (XML) oder ZUGFeRD/Factur-X (PDF mit XML-Anhang).
/// `None`, wenn die Datei keine E-Rechnung ist oder sich nicht lesen lässt.
pub fn erechnung_lesen(inhalt: &[u8]) -> Option<ERechnung> {
    if inhalt.starts_with(b"%PDF") {
        let mut rechnung = pdf_anhaenge(inhalt).iter().find_map(|xml| xml_lesen(xml))?;
        rechnung.format = "ZUGFeRD/Factur-X".into();
        return Some(rechnung);
    }
    xml_lesen(inhalt)
}

/// Betrag in Punkt-Schreibweise („1234.50“, „-12.5“, „100“) in ganze Cent. Mehr als zwei
/// Nachkommastellen gelten nur, wenn sie Nullen sind – es wird nie gerundet.
pub(crate) fn cent_aus_dezimal(text: &str) -> Option<Cent> {
    let t = text.trim();
    let (negativ, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let (ganz, nach) = t.split_once('.').unwrap_or((t, ""));
    if ganz.is_empty() || ganz.len() > 12 || !ganz.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !nach.bytes().all(|b| b.is_ascii_digit()) || (t.contains('.') && nach.is_empty()) {
        return None;
    }
    let (zwei, rest) = nach.split_at(nach.len().min(2));
    if rest.bytes().any(|b| b != b'0') {
        return None;
    }
    let cent: i64 = match zwei.len() {
        0 => 0,
        1 => zwei.parse::<i64>().ok()? * 10,
        _ => zwei.parse().ok()?,
    };
    let wert = ganz
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(cent)?;
    Some(Cent::new(if negativ { -wert } else { wert }))
}

/// Datum einer E-Rechnung: „2026-11-12“ (UBL) oder „20261112“ (CII, Format 102).
fn tag_lesen(text: &str) -> Option<Tag> {
    let t = text.trim();
    let ziffern: String = if t.len() >= 10 && t.as_bytes()[4] == b'-' && t.as_bytes()[7] == b'-' {
        t[..10].chars().filter(char::is_ascii_digit).collect()
    } else {
        t.to_string()
    };
    if ziffern.len() != 8 || !ziffern.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let jahr: i32 = ziffern[..4].parse().ok()?;
    let monat: u8 = ziffern[4..6].parse().ok()?;
    let tag: u8 = ziffern[6..].parse().ok()?;
    Date::from_calendar_date(jahr, Month::try_from(monat).ok()?, tag).ok()
}

fn endet(pfad: &[String], ende: &[&str]) -> bool {
    pfad.len() >= ende.len()
        && pfad[pfad.len() - ende.len()..]
            .iter()
            .zip(ende)
            .all(|(a, b)| a == b)
}

fn iban_lesen(wert: &str) -> Option<String> {
    let iban: String = wert
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect();
    let gueltig = (15..=34).contains(&iban.len())
        && iban.chars().all(|c| c.is_ascii_alphanumeric())
        && iban.chars().take(2).all(|c| c.is_ascii_alphabetic());
    gueltig.then_some(iban)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Schreibweise {
    Ubl,
    Cii,
}

fn xml_lesen(inhalt: &[u8]) -> Option<ERechnung> {
    if inhalt.len() > HOECHSTENS_XML {
        return None;
    }
    // XRechnung ist immer UTF-8; ein vorangestelltes BOM stört nicht.
    let text = std::str::from_utf8(inhalt).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    if !text.trim_start().starts_with('<') {
        return None;
    }
    let mut leser = Reader::from_str(text);
    let mut pfad: Vec<String> = Vec::new();
    let mut puffer = String::new();
    let mut art: Option<Schreibweise> = None;
    let mut r = ERechnung::default();
    let mut name_handel = String::new();
    loop {
        match leser.read_event().ok()? {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_string();
                puffer.clear();
                if pfad.is_empty() {
                    art = match name.as_str() {
                        "Invoice" => Some(Schreibweise::Ubl),
                        "CreditNote" => {
                            r.gutschrift = true;
                            Some(Schreibweise::Ubl)
                        }
                        "CrossIndustryInvoice" => Some(Schreibweise::Cii),
                        _ => return None,
                    };
                }
                pfad.push(name);
            }
            Event::Text(t) => puffer.push_str(&t.xml10_content()),
            Event::CData(t) => puffer.push_str(&t.into_inner()),
            Event::GeneralRef(g) => {
                if let Ok(Some(c)) = g.resolve_char_ref() {
                    puffer.push(c);
                } else {
                    puffer.push_str(match g.as_ref() {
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
                let wert = puffer.trim().to_string();
                puffer.clear();
                if !wert.is_empty() {
                    match art? {
                        Schreibweise::Ubl => ubl_aufnehmen(&mut r, &mut name_handel, &pfad, &wert),
                        Schreibweise::Cii => cii_aufnehmen(&mut r, &pfad, &wert),
                    }
                }
                pfad.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let art = art?;
    if r.aussteller.is_empty() {
        r.aussteller = name_handel;
    }
    // Ohne Nummer und ohne Betrag ist es keine lesbare Rechnung.
    if r.rechnungsnummer.is_empty() && r.brutto.is_none() {
        return None;
    }
    // Fehlt die Steuersumme, steht sie fest, wenn netto und brutto da sind.
    if r.umsatzsteuer.is_none()
        && let (Some(netto), Some(brutto)) = (r.netto, r.brutto)
    {
        r.umsatzsteuer = Some(brutto - netto);
    }
    r.format = match art {
        Schreibweise::Ubl => "XRechnung (UBL)",
        Schreibweise::Cii => "XRechnung (CII)",
    }
    .into();
    Some(r)
}

fn ubl_aufnehmen(r: &mut ERechnung, name_handel: &mut String, pfad: &[String], wert: &str) {
    let tiefe = pfad.len();
    let wurzel = |name: &str| tiefe == 2 && pfad[1] == name;
    let im_aussteller = pfad.get(1).is_some_and(|p| p == "AccountingSupplierParty");
    if wurzel("ID") {
        r.rechnungsnummer = wert.to_string();
    } else if wurzel("IssueDate") {
        r.datum = tag_lesen(wert);
    } else if wurzel("DueDate") || (tiefe == 3 && endet(pfad, &["PaymentMeans", "PaymentDueDate"]))
    {
        r.faellig = r.faellig.or(tag_lesen(wert));
    } else if wurzel("DocumentCurrencyCode") {
        r.waehrung = wert.to_string();
    } else if wurzel("InvoiceTypeCode") && wert == "381" {
        r.gutschrift = true;
    } else if im_aussteller && endet(pfad, &["PartyLegalEntity", "RegistrationName"]) {
        r.aussteller = wert.to_string();
    } else if im_aussteller && endet(pfad, &["Party", "PartyName", "Name"]) {
        *name_handel = wert.to_string();
    } else if tiefe == 4 && endet(pfad, &["PaymentMeans", "PayeeFinancialAccount", "ID"]) {
        r.iban = r.iban.take().or(iban_lesen(wert));
    } else if tiefe == 3 && endet(pfad, &["TaxTotal", "TaxAmount"]) {
        r.umsatzsteuer = r.umsatzsteuer.or(cent_aus_dezimal(wert));
    } else if tiefe == 3 && pfad[1] == "LegalMonetaryTotal" {
        let betrag = cent_aus_dezimal(wert);
        match pfad[2].as_str() {
            "TaxExclusiveAmount" => r.netto = betrag,
            "TaxInclusiveAmount" => r.brutto = betrag,
            "PayableAmount" => r.zahlbetrag = betrag,
            _ => {}
        }
    }
}

fn cii_aufnehmen(r: &mut ERechnung, pfad: &[String], wert: &str) {
    let im_kopf = pfad
        .iter()
        .any(|p| p == "ApplicableHeaderTradeSettlement" || p == "ApplicableHeaderTradeAgreement");
    if endet(pfad, &["ExchangedDocument", "ID"]) {
        r.rechnungsnummer = wert.to_string();
    } else if endet(pfad, &["ExchangedDocument", "TypeCode"]) {
        r.gutschrift = wert == "381";
    } else if endet(
        pfad,
        &["ExchangedDocument", "IssueDateTime", "DateTimeString"],
    ) {
        r.datum = tag_lesen(wert);
    } else if !im_kopf {
        // Positionen (Zeilen der Rechnung) werden nicht gebraucht.
    } else if endet(
        pfad,
        &["ApplicableHeaderTradeAgreement", "SellerTradeParty", "Name"],
    ) {
        r.aussteller = wert.to_string();
    } else if endet(
        pfad,
        &["ApplicableHeaderTradeSettlement", "InvoiceCurrencyCode"],
    ) {
        r.waehrung = wert.to_string();
    } else if endet(pfad, &["PayeePartyCreditorFinancialAccount", "IBANID"]) {
        r.iban = r.iban.take().or(iban_lesen(wert));
    } else if endet(
        pfad,
        &[
            "SpecifiedTradePaymentTerms",
            "DueDateDateTime",
            "DateTimeString",
        ],
    ) {
        r.faellig = r.faellig.or(tag_lesen(wert));
    } else if pfad.len() >= 2
        && pfad[pfad.len() - 2] == "SpecifiedTradeSettlementHeaderMonetarySummation"
    {
        let betrag = cent_aus_dezimal(wert);
        match pfad[pfad.len() - 1].as_str() {
            "TaxBasisTotalAmount" => r.netto = betrag,
            // Kann mehrfach vorkommen (Rechnungs- und Buchwährung): die erste Angabe gilt.
            "TaxTotalAmount" => r.umsatzsteuer = r.umsatzsteuer.or(betrag),
            "GrandTotalAmount" => r.brutto = betrag,
            "DuePayableAmount" => r.zahlbetrag = betrag,
            _ => {}
        }
    }
}

/// Alle XML-Anhänge eines PDFs (eingebettete Dateien); die üblichen Namen einer E-Rechnung zuerst.
fn pdf_anhaenge(inhalt: &[u8]) -> Vec<Vec<u8>> {
    let Ok(doc) = Document::load_mem(inhalt) else {
        return Vec::new();
    };
    let text = |o: &Object| -> Option<String> {
        match o {
            Object::String(bytes, _) => Some(pdf_text(bytes)),
            _ => None,
        }
    };
    let mut gefunden: Vec<(u8, Vec<u8>)> = Vec::new();
    for objekt in doc.objects.values() {
        let Object::Dictionary(dict) = objekt else {
            continue;
        };
        // Eine Dateiangabe (Filespec) hat den Eintrag EF mit dem Datenstrom unter F oder UF.
        let Ok(ef) = dict.get(b"EF") else { continue };
        let ef = match ef {
            Object::Reference(id) => doc.get_object(*id).ok(),
            anderes => Some(anderes),
        };
        let Some(Object::Dictionary(ef)) = ef else {
            continue;
        };
        let name = dict
            .get(b"UF")
            .ok()
            .and_then(text)
            .or_else(|| dict.get(b"F").ok().and_then(text))
            .unwrap_or_default()
            .to_lowercase();
        let strom = [b"F".as_slice(), b"UF".as_slice()].iter().find_map(|k| {
            let id = ef.get(k).ok()?.as_reference().ok()?;
            match doc.get_object(id).ok()? {
                Object::Stream(s) => Some(s),
                _ => None,
            }
        });
        let Some(strom) = strom else { continue };
        let daten = strom
            .decompressed_content()
            .unwrap_or_else(|_| strom.content.clone());
        if daten.len() > HOECHSTENS_XML {
            continue;
        }
        let rang = match name.as_str() {
            "factur-x.xml" | "zugferd-invoice.xml" | "xrechnung.xml" => 0,
            n if n.ends_with(".xml") => 1,
            _ => 2,
        };
        gefunden.push((rang, daten));
    }
    gefunden.sort_by_key(|(rang, _)| *rang);
    gefunden.into_iter().map(|(_, d)| d).collect()
}

/// Dateiname aus dem PDF: UTF-16 (mit BOM) oder einfache Zeichen.
fn pdf_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let worte: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_be_bytes(*p))
            .collect();
        String::from_utf16_lossy(&worte)
    } else {
        bytes.iter().map(|b| *b as char).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn betraege_ohne_kommazahlen() {
        assert_eq!(cent_aus_dezimal("1234.50"), Some(Cent::new(123450)));
        assert_eq!(cent_aus_dezimal("-12.5"), Some(Cent::new(-1250)));
        assert_eq!(cent_aus_dezimal("100"), Some(Cent::new(10000)));
        assert_eq!(cent_aus_dezimal("0.07"), Some(Cent::new(7)));
        assert_eq!(cent_aus_dezimal("19.9900"), Some(Cent::new(1999)));
        // Nie runden, nie raten.
        assert_eq!(cent_aus_dezimal("19.995"), None);
        assert_eq!(cent_aus_dezimal("12,50"), None);
        assert_eq!(cent_aus_dezimal("1e3"), None);
        assert_eq!(cent_aus_dezimal("12."), None);
        assert_eq!(cent_aus_dezimal(""), None);
    }

    #[test]
    fn datum_in_beiden_schreibweisen() {
        assert_eq!(tag_lesen("2026-11-12"), Some(date!(2026 - 11 - 12)));
        assert_eq!(tag_lesen("2026-11-12+01:00"), Some(date!(2026 - 11 - 12)));
        assert_eq!(tag_lesen("20261112"), Some(date!(2026 - 11 - 12)));
        assert_eq!(tag_lesen("20261340"), None);
        assert_eq!(tag_lesen("12.11.2026"), None);
    }
}
