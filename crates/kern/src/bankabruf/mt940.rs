//! Kleiner Leser für SWIFT MT940 (gebuchte Umsätze) und MT942 (Vormerkungen), wie sie Banken per
//! FinTS (HKKAZ) liefern. Gelesen werden nur die Umsatzzeilen `:61:` mit ihrem Text `:86:`.
//!
//! - `:61:` Wertstellung JJMMTT, optional Buchungstag MMTT, Kennzeichen C (Haben), D (Soll),
//!   RC (Storno einer Gutschrift → Abgang), RD (Storno einer Lastschrift → Eingang), Betrag mit Komma.
//! - `:86:` strukturiert (`166?00…?20…?32…`) oder frei. Aus den SEPA-Angaben im Verwendungszweck
//!   werden Mandatsreferenz (`MREF+`), Gläubiger-ID (`CRED+`) und der eigentliche Zweck (`SVWZ+`) gelesen.

use crate::auszug::{AuszugUmsatz, iban_normal};
use crate::datum::Tag;
use crate::geld::Cent;
use time::{Date, Month};

const UNLESBAR: &str = "Die Umsätze der Bank (MT940) ließen sich nicht lesen.";

/// Liest alle Umsätze. `vorgemerkt` für MT942 (noch nicht gebucht).
pub fn lesen(daten: &[u8], vorgemerkt: bool) -> Result<Vec<AuszugUmsatz>, String> {
    let text: String = daten.iter().map(|&b| char::from(b)).collect();
    let text = text.replace("@@", "\n");
    let mut felder: Vec<(String, String)> = Vec::new();
    for zeile in text.lines() {
        let zeile = zeile.trim_end_matches('\r');
        if let Some(tag) = feldkennung(zeile) {
            felder.push((tag.to_string(), zeile[tag.len() + 2..].to_string()));
        } else if zeile.trim() == "-" {
            felder.push(("-".into(), String::new()));
        } else if let Some((tag, inhalt)) = felder.last_mut() {
            // Folgezeile: bei :86: lückenlos anhängen (Umbruch nur wegen der Zeilenlänge).
            if tag == "86" {
                inhalt.push_str(zeile);
            } else {
                inhalt.push('\n');
                inhalt.push_str(zeile);
            }
        }
    }

    let mut umsaetze = Vec::new();
    let mut i = 0;
    while i < felder.len() {
        if felder[i].0 == "61" {
            let mut u = zeile_61(&felder[i].1, vorgemerkt).ok_or(UNLESBAR)?;
            if let Some((tag, inhalt)) = felder.get(i + 1)
                && tag == "86"
            {
                text_86(inhalt, &mut u);
                i += 1;
            }
            umsaetze.push(u);
        }
        i += 1;
    }
    Ok(umsaetze)
}

/// `:61:` → „61“, `:60F:` → „60F“.
fn feldkennung(zeile: &str) -> Option<&str> {
    let rest = zeile.strip_prefix(':')?;
    let ende = rest.find(':')?;
    let tag = &rest[..ende];
    let b = tag.as_bytes();
    let gueltig = (b.len() == 2 || b.len() == 3)
        && b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
        && (b.len() == 2 || b[2].is_ascii_alphabetic());
    gueltig.then_some(&zeile[1..ende + 1])
}

fn zahl(t: &str) -> Option<u32> {
    t.parse().ok()
}

/// Betrag wie „1234,56“ oder „3,“ (ohne Vorzeichen).
pub(super) fn betrag_lesen(t: &str) -> Option<Cent> {
    let (euro, cent) = t.split_once(',')?;
    if euro.is_empty() || !euro.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if cent.len() > 2 || !cent.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let euro: i64 = euro.parse().ok()?;
    let cent: i64 = format!("{cent:0<2}").parse().ok()?;
    Some(Cent::new(euro.checked_mul(100)?.checked_add(cent)?))
}

fn zeile_61(inhalt: &str, vorgemerkt: bool) -> Option<AuszugUmsatz> {
    let erste = inhalt.lines().next()?.trim();
    let b = erste.as_bytes();
    if b.len() < 6 || !b[..6].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let jahr = 2000 + zahl(&erste[0..2])? as i32;
    let wert = Date::from_calendar_date(
        jahr,
        Month::try_from(zahl(&erste[2..4])? as u8).ok()?,
        zahl(&erste[4..6])? as u8,
    )
    .ok()?;
    let mut pos = 6;
    let mut buchung = None;
    if b.len() >= 10 && b[6..10].iter().all(u8::is_ascii_digit) {
        let monat = zahl(&erste[6..8])? as u8;
        let tag = zahl(&erste[8..10])? as u8;
        buchung = buchungstag(wert, monat, tag);
        pos = 10;
    }
    let rest = &erste[pos..];
    let (vorzeichen, laenge) = if rest.starts_with("RC") {
        (-1, 2)
    } else if rest.starts_with("RD") {
        (1, 2)
    } else if rest.starts_with('C') {
        (1, 1)
    } else if rest.starts_with('D') {
        (-1, 1)
    } else {
        return None;
    };
    let mut rest = &rest[laenge..];
    // Optional: dritter Buchstabe der Währung (z. B. „R“ für EUR).
    if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
        rest = &rest[1..];
    }
    let ende = rest
        .find(|c: char| !(c.is_ascii_digit() || c == ','))
        .unwrap_or(rest.len());
    let betrag = betrag_lesen(&rest[..ende])?;
    Some(AuszugUmsatz {
        datum: buchung.unwrap_or(wert),
        wertstellung: Some(wert),
        betrag: if vorzeichen < 0 { -betrag } else { betrag },
        gegenpartei: String::new(),
        verwendungszweck: String::new(),
        mandatsreferenz: None,
        glaeubiger_id: None,
        gegen_iban: None,
        vorgemerkt,
    })
}

/// Buchungstag (nur Monat und Tag) im Jahr der Wertstellung – über den Jahreswechsel richtig.
fn buchungstag(wert: Tag, monat: u8, tag: u8) -> Option<Tag> {
    let mut beste: Option<Tag> = None;
    for jahr in [wert.year() - 1, wert.year(), wert.year() + 1] {
        if let Ok(d) = Date::from_calendar_date(jahr, Month::try_from(monat).ok()?, tag) {
            let abstand = (d - wert).whole_days().abs();
            if beste.is_none_or(|b| abstand < (b - wert).whole_days().abs()) {
                beste = Some(d);
            }
        }
    }
    beste
}

const SEPA: &[&str] = &[
    "EREF+", "KREF+", "MREF+", "CRED+", "DEBT+", "COAS+", "OAMT+", "SVWZ+", "ABWA+", "ABWE+",
];

fn text_86(inhalt: &str, u: &mut AuszugUmsatz) {
    let b = inhalt.as_bytes();
    let strukturiert =
        b.len() > 3 && b[..3].iter().all(u8::is_ascii_digit) && !b[3].is_ascii_alphanumeric();
    if !strukturiert {
        u.verwendungszweck = inhalt.trim().to_string();
        return;
    }
    let trenner = char::from(b[3]);
    let mut zweck = String::new();
    let mut name = String::new();
    let mut buchungstext = String::new();
    for teil in inhalt[3..].split(trenner).skip(1) {
        if teil.len() < 2 || !teil.is_char_boundary(2) {
            continue;
        }
        let (code, wert) = teil.split_at(2);
        match code {
            "00" => buchungstext.push_str(wert),
            "20" | "21" | "22" | "23" | "24" | "25" | "26" | "27" | "28" | "29" | "60" | "61"
            | "62" | "63" => zweck.push_str(wert),
            "31" => {
                let iban = iban_normal(wert);
                if iban.len() >= 15 && iban.as_bytes()[..2].iter().all(u8::is_ascii_alphabetic) {
                    u.gegen_iban = Some(iban);
                }
            }
            "32" | "33" => name.push_str(wert),
            _ => {}
        }
    }
    u.gegenpartei = name.trim().to_string();
    let (eigentlich, mref, cred) = sepa_teile(&zweck);
    u.mandatsreferenz = mref;
    u.glaeubiger_id = cred;
    u.verwendungszweck = if eigentlich.is_empty() {
        buchungstext.trim().to_string()
    } else {
        eigentlich
    };
}

/// Zerlegt „EREF+…MREF+…CRED+…SVWZ+…“: (Zweck, Mandatsreferenz, Gläubiger-ID).
fn sepa_teile(zweck: &str) -> (String, Option<String>, Option<String>) {
    let mut stellen: Vec<(usize, &str)> = SEPA
        .iter()
        .flat_map(|k| zweck.match_indices(k).map(|(i, _)| (i, *k)))
        .collect();
    stellen.sort_unstable();
    if stellen.is_empty() {
        return (zweck.trim().to_string(), None, None);
    }
    let mut svwz = None;
    let mut mref = None;
    let mut cred = None;
    for (n, (start, kennung)) in stellen.iter().enumerate() {
        let ende = stellen.get(n + 1).map_or(zweck.len(), |s| s.0);
        let wert = zweck[start + kennung.len()..ende].trim().to_string();
        if wert.is_empty() || wert.eq_ignore_ascii_case("NOTPROVIDED") {
            continue;
        }
        match *kennung {
            "SVWZ+" => svwz = Some(wert),
            "MREF+" => mref = Some(wert),
            "CRED+" => cred = Some(wert),
            _ => {}
        }
    }
    let vorne = zweck[..stellen[0].0].trim();
    let eigentlich = svwz.unwrap_or_else(|| vorne.to_string());
    (eigentlich, mref, cred)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    /// Erfundener Auszug: Lastschrift mit SEPA-Angaben, Gutschrift, Storno und Jahreswechsel.
    const PROBE: &str = ":20:STARTUMS\r\n:25:01234567/0000000001\r\n:28C:0\r\n\
:60F:C261120EUR1000,00\r\n\
:61:2611251126DR45,80NDDTNONREF\r\n\
:86:105?00FOLGELASTSCHRIFT?20EREF+ERF-0001 MREF+MANDAT-77?21 CRED+DE00ZZZ0000000001 SVWZ+?22Strom November?32Stadtwerke Musterstadt\r\n\
:61:261126C2500,NTRFNONREF\r\n\
:86:166?00GUTSCHRIFT?20Gehalt November?31DE00123456780000000099?32Muster?33 GmbH\r\n\
:61:261127RD12,5NDDTNONREF\r\n\
:86:Ruecklastschrift Zeitschrift\r\n\
:61:2612310102CR3,NMSCNONREF\r\n\
:86:806?00ZINSEN?20Habenzinsen\r\n\
:62F:C261231EUR3470,70\r\n-\r\n";

    #[test]
    fn umsaetze_mit_vorzeichen_storno_und_sepa_angaben() {
        let u = lesen(PROBE.as_bytes(), false).unwrap();
        assert_eq!(u.len(), 4);
        assert_eq!(u[0].betrag, Cent::new(-4_580));
        assert_eq!(u[0].datum, date!(2026 - 11 - 26));
        assert_eq!(u[0].wertstellung, Some(date!(2026 - 11 - 25)));
        assert_eq!(u[0].gegenpartei, "Stadtwerke Musterstadt");
        assert_eq!(u[0].verwendungszweck, "Strom November");
        assert_eq!(u[0].mandatsreferenz.as_deref(), Some("MANDAT-77"));
        assert_eq!(u[0].glaeubiger_id.as_deref(), Some("DE00ZZZ0000000001"));
        assert!(!u[0].vorgemerkt);

        assert_eq!(u[1].betrag, Cent::new(250_000));
        assert_eq!(u[1].gegenpartei, "Muster GmbH");
        assert_eq!(u[1].gegen_iban.as_deref(), Some("DE00123456780000000099"));
        assert_eq!(u[1].verwendungszweck, "Gehalt November");

        // RD: Storno einer Lastschrift = Geld kommt zurück.
        assert_eq!(u[2].betrag, Cent::new(1_250));
        assert_eq!(u[2].verwendungszweck, "Ruecklastschrift Zeitschrift");

        // Wertstellung 31.12.2026, gebucht 02.01.2027; „CR“ = Haben mit Währungsbuchstabe.
        assert_eq!(u[3].datum, date!(2027 - 01 - 02));
        assert_eq!(u[3].wertstellung, Some(date!(2026 - 12 - 31)));
        assert_eq!(u[3].betrag, Cent::new(300));
    }

    #[test]
    fn storno_einer_gutschrift_ist_ein_abgang() {
        let u = lesen(b":61:261130RC10,00NTRFNONREF\n:86:Storno\n", false).unwrap();
        assert_eq!(u[0].betrag, Cent::new(-1_000));
    }

    #[test]
    fn vormerkungen_und_kaputte_zeilen() {
        let u = lesen(b":61:261130D1,00NMSCNONREF\n", true).unwrap();
        assert!(u[0].vorgemerkt);
        assert!(lesen(b":61:2611X0D1,00NMSC\n", false).is_err());
        assert!(lesen(b":61:261130X1,00NMSC\n", false).is_err());
        assert!(lesen(b"", false).unwrap().is_empty());
    }
}
