//! FinTS-3.0-Nachrichten: Segmente bauen und lesen, Base64 für den Versand.
//!
//! Aufbau (FinTS 3.0, Formals): Segmente enden mit `'`, Datenelemente sind durch `+`, Gruppenelemente
//! durch `:` getrennt. `?` hebt die Bedeutung des folgenden Zeichens auf. Binärdaten stehen als
//! `@Länge@Bytes`. Zeichensatz ist ISO 8859-1. Über HTTPS geht jede Nachricht Base64-kodiert.
//!
//! Hier gibt es nur Bausteine; welche Geschäftsvorfälle gesendet werden, steht in `dialog.rs`.

use std::fmt;

/// Ein Wert in einer Nachricht: Text oder Binärdaten.
#[derive(Clone, PartialEq, Eq)]
pub enum Wert {
    Text(String),
    Binaer(Vec<u8>),
}

impl Wert {
    pub fn text(&self) -> &str {
        match self {
            Wert::Text(t) => t,
            Wert::Binaer(_) => "",
        }
    }

    fn ist_leer(&self) -> bool {
        matches!(self, Wert::Text(t) if t.is_empty())
    }
}

impl From<&str> for Wert {
    fn from(t: &str) -> Self {
        Wert::Text(t.to_string())
    }
}

impl From<String> for Wert {
    fn from(t: String) -> Self {
        Wert::Text(t)
    }
}

/// Ein Segment: Kopf (Kennung, Nummer, Version, Bezug) und Datenelemente, je mit Gruppenelementen.
#[derive(Clone, PartialEq, Eq)]
pub struct Segment {
    pub kennung: String,
    pub nummer: u32,
    pub version: u32,
    /// Bei Antworten: Nummer des Segments der Anfrage, auf das sich dieses bezieht.
    pub bezug: Option<u32>,
    pub daten: Vec<Vec<Wert>>,
}

/// Bewusst ohne Inhalte der Signatur: `HNSHA` trägt PIN und TAN und darf in keiner Ausgabe landen.
impl fmt::Debug for Segment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.kennung == "HNSHA" {
            return write!(f, "HNSHA:{}:{}(…)", self.nummer, self.version);
        }
        write!(f, "{}:{}:{}", self.kennung, self.nummer, self.version)?;
        for de in &self.daten {
            f.write_str("+")?;
            for (i, ge) in de.iter().enumerate() {
                if i > 0 {
                    f.write_str(":")?;
                }
                match ge {
                    Wert::Text(t) => f.write_str(t)?,
                    Wert::Binaer(b) => write!(f, "@{}@…", b.len())?,
                }
            }
        }
        Ok(())
    }
}

impl Segment {
    /// Neues Segment; die Nummer vergibt `nachricht_bauen`.
    pub fn neu(kennung: &str, version: u32, daten: Vec<Vec<Wert>>) -> Segment {
        Segment {
            kennung: kennung.into(),
            nummer: 0,
            version,
            bezug: None,
            daten,
        }
    }

    /// Text eines Gruppenelements; leer, wenn es fehlt.
    pub fn text(&self, de: usize, ge: usize) -> &str {
        self.daten
            .get(de)
            .and_then(|d| d.get(ge))
            .map(Wert::text)
            .unwrap_or("")
    }

    /// Alle Gruppenelemente eines Datenelements.
    pub fn gruppe(&self, de: usize) -> &[Wert] {
        self.daten.get(de).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Binärdaten eines Gruppenelements.
    pub fn binaer(&self, de: usize, ge: usize) -> Option<&[u8]> {
        match self.daten.get(de)?.get(ge)? {
            Wert::Binaer(b) => Some(b),
            Wert::Text(_) => None,
        }
    }

    /// Schreibt das Segment in FinTS-Schreibweise. Leere Elemente am Ende entfallen.
    pub fn kodieren(&self, aus: &mut Vec<u8>) {
        text_schreiben(aus, &self.kennung);
        aus.extend_from_slice(format!(":{}:{}", self.nummer, self.version).as_bytes());
        if let Some(b) = self.bezug {
            aus.extend_from_slice(format!(":{b}").as_bytes());
        }
        let letzte_de = self
            .daten
            .iter()
            .rposition(|de| de.iter().any(|w| !w.ist_leer()))
            .map_or(0, |i| i + 1);
        for de in &self.daten[..letzte_de] {
            aus.push(b'+');
            let letztes_ge = de.iter().rposition(|w| !w.ist_leer()).map_or(0, |i| i + 1);
            for (i, ge) in de[..letztes_ge].iter().enumerate() {
                if i > 0 {
                    aus.push(b':');
                }
                match ge {
                    Wert::Text(t) => text_schreiben(aus, t),
                    Wert::Binaer(b) => {
                        aus.extend_from_slice(format!("@{}@", b.len()).as_bytes());
                        aus.extend_from_slice(b);
                    }
                }
            }
        }
        aus.push(b'\'');
    }
}

/// Text nach ISO 8859-1, Trennzeichen mit `?` geschützt. Was der Zeichensatz nicht kennt, wird `_`.
fn text_schreiben(aus: &mut Vec<u8>, t: &str) {
    for c in t.chars() {
        let b = u32::from(c);
        let byte = if b <= 0xFF { b as u8 } else { b'_' };
        if matches!(byte, b'+' | b':' | b'\'' | b'?' | b'@') {
            aus.push(b'?');
        }
        aus.push(byte);
    }
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// Kurzform für ein einfaches Datenelement.
pub fn de(t: impl Into<String>) -> Vec<Wert> {
    vec![Wert::Text(t.into())]
}

/// Kurzform für ein Datenelement mit mehreren Gruppenelementen.
pub fn deg(teile: &[&str]) -> Vec<Wert> {
    teile.iter().map(|t| Wert::from(*t)).collect()
}

/// Leeres Datenelement.
pub fn leer() -> Vec<Wert> {
    vec![]
}

const UNLESBAR: &str = "Die Antwort der Bank hat nicht die erwartete Form.";

/// Zerlegt Bytes in Segmente (ohne die verschlüsselte Hülle aufzulösen).
pub fn segmente_lesen(daten: &[u8]) -> Result<Vec<Segment>, String> {
    let mut segmente = Vec::new();
    let mut des: Vec<Vec<Wert>> = Vec::new();
    let mut ges: Vec<Wert> = Vec::new();
    let mut puffer: Vec<u8> = Vec::new();
    // Ein Binärwert ist schon fertig; nach ihm muss ein Trennzeichen kommen.
    let mut binaer: Option<Vec<u8>> = None;
    let mut i = 0;
    while i < daten.len() {
        let b = daten[i];
        match b {
            b'?' => {
                let n = *daten.get(i + 1).ok_or(UNLESBAR)?;
                puffer.push(n);
                i += 2;
                continue;
            }
            b'@' if puffer.is_empty() && binaer.is_none() => {
                let ende = daten[i + 1..]
                    .iter()
                    .position(|&c| c == b'@')
                    .ok_or(UNLESBAR)?;
                let laenge: usize = std::str::from_utf8(&daten[i + 1..i + 1 + ende])
                    .ok()
                    .and_then(|z| z.parse().ok())
                    .ok_or(UNLESBAR)?;
                let start = i + 2 + ende;
                let stop = start.checked_add(laenge).ok_or(UNLESBAR)?;
                if stop > daten.len() {
                    return Err(UNLESBAR.into());
                }
                binaer = Some(daten[start..stop].to_vec());
                i = stop;
                continue;
            }
            b'+' | b':' | b'\'' => {
                let wert = match binaer.take() {
                    Some(bin) => Wert::Binaer(bin),
                    None => Wert::Text(latin1(&puffer)),
                };
                puffer.clear();
                ges.push(wert);
                if b != b':' {
                    des.push(std::mem::take(&mut ges));
                }
                if b == b'\'' {
                    segmente.push(std::mem::take(&mut des));
                }
            }
            _ => {
                if binaer.is_some() {
                    return Err(UNLESBAR.into());
                }
                puffer.push(b);
            }
        }
        i += 1;
    }
    let rest = latin1(&puffer);
    if binaer.is_some() || !rest.trim().is_empty() || !des.is_empty() || !ges.is_empty() {
        return Err(UNLESBAR.into());
    }
    segmente.into_iter().map(segment_aus_roh).collect()
}

fn segment_aus_roh(mut des: Vec<Vec<Wert>>) -> Result<Segment, String> {
    if des.is_empty() {
        return Err(UNLESBAR.into());
    }
    let kopf = des.remove(0);
    let teil = |i: usize| kopf.get(i).map(Wert::text).unwrap_or("");
    let kennung = teil(0).trim().to_string();
    if kennung.is_empty() {
        return Err(UNLESBAR.into());
    }
    Ok(Segment {
        kennung,
        nummer: teil(1).parse().map_err(|_| UNLESBAR)?,
        version: teil(2).parse().map_err(|_| UNLESBAR)?,
        bezug: teil(3).parse().ok(),
        daten: des,
    })
}

/// Liest eine ganze Nachricht und löst die (bei PIN/TAN nur formale) Verschlüsselung `HNVSD` auf:
/// deren Inhalt steht danach an ihrer Stelle in der Liste.
pub fn nachricht_lesen(daten: &[u8]) -> Result<Vec<Segment>, String> {
    let mut alle = Vec::new();
    for s in segmente_lesen(daten)? {
        if s.kennung == "HNVSD" {
            let innen = s.binaer(0, 0).ok_or(UNLESBAR)?;
            alle.extend(segmente_lesen(innen)?);
        } else if s.kennung != "HNVSK" {
            alle.push(s);
        }
    }
    Ok(alle)
}

/// Rahmen einer Nachricht: Kopf (`HNHBK`), Hülle (`HNVSK`/`HNVSD`) und Abschluss (`HNHBS`).
/// `innen` sind die Segmente in der Hülle, schon nummeriert.
pub fn rahmen(
    dialog_id: &str,
    nachricht_nr: u32,
    huelle_kopf: Option<Segment>,
    innen: &[Segment],
    abschluss_nr: u32,
) -> Vec<u8> {
    let mut inhalt = Vec::new();
    for s in innen {
        s.kodieren(&mut inhalt);
    }
    let mut rest = Vec::new();
    if let Some(mut vsk) = huelle_kopf {
        vsk.nummer = 998;
        vsk.kodieren(&mut rest);
        let mut vsd = Segment::neu("HNVSD", 1, vec![vec![Wert::Binaer(inhalt)]]);
        vsd.nummer = 999;
        vsd.kodieren(&mut rest);
        // Der Inhalt der Hülle kann PIN und TAN enthalten.
        for w in vsd.daten.iter_mut().flatten() {
            if let Wert::Binaer(b) = w {
                zeroize::Zeroize::zeroize(b);
            }
        }
    } else {
        rest = inhalt;
    }
    let mut hbs = Segment::neu("HNHBS", 1, vec![de(nachricht_nr.to_string())]);
    hbs.nummer = abschluss_nr;
    hbs.kodieren(&mut rest);

    let kopf = |groesse: usize| {
        let mut k = Segment::neu(
            "HNHBK",
            3,
            vec![
                de(format!("{groesse:012}")),
                de("300"),
                de(dialog_id),
                de(nachricht_nr.to_string()),
            ],
        );
        k.nummer = 1;
        let mut aus = Vec::new();
        k.kodieren(&mut aus);
        aus
    };
    // Die Größe hat immer 12 Stellen; der Kopf ist also unabhängig von ihr gleich lang.
    let laenge = kopf(0).len() + rest.len();
    let mut nachricht = kopf(laenge);
    nachricht.extend_from_slice(&rest);
    // Der Zwischenpuffer kann PIN und TAN enthalten.
    zeroize::Zeroize::zeroize(&mut rest);
    nachricht
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 (Standardalphabet mit `=`), wie FinTS über HTTPS es verlangt.
pub fn base64_kodieren(daten: &[u8]) -> Vec<u8> {
    let mut aus = Vec::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let b = [
            block[0],
            *block.get(1).unwrap_or(&0),
            *block.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        aus.push(ALPHABET[(n >> 18) as usize & 63]);
        aus.push(ALPHABET[(n >> 12) as usize & 63]);
        aus.push(if block.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63]
        } else {
            b'='
        });
        aus.push(if block.len() > 2 {
            ALPHABET[n as usize & 63]
        } else {
            b'='
        });
    }
    aus
}

/// Liest Base64; Zeilenumbrüche und Leerzeichen werden übergangen.
pub fn base64_lesen(text: &[u8]) -> Option<Vec<u8>> {
    let mut aus = Vec::with_capacity(text.len() / 4 * 3);
    let mut n: u32 = 0;
    let mut bits = 0;
    let mut ende = false;
    for &c in text {
        let wert = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                ende = true;
                continue;
            }
            c if c.is_ascii_whitespace() => continue,
            _ => return None,
        };
        if ende {
            return None;
        }
        n = (n << 6) | u32::from(wert);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            aus.push((n >> bits) as u8);
            n &= (1 << bits) - 1;
        }
    }
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_mit_fluchtzeichen_und_binaerdaten() {
        let mut s = Segment::neu(
            "HKCAZ",
            1,
            vec![
                deg(&["DE00123456780000000001", "", "1", "", "280", "01234567"]),
                de("urn:iso:std:iso:20022:tech:xsd:camt.052.001.02"),
                de("N"),
                leer(),
                leer(),
            ],
        );
        s.nummer = 3;
        let mut aus = Vec::new();
        s.kodieren(&mut aus);
        assert_eq!(
            String::from_utf8(aus.clone()).unwrap(),
            "HKCAZ:3:1+DE00123456780000000001::1::280:01234567+urn?:iso?:std?:iso?:20022?:tech?:xsd?:camt.052.001.02+N'"
        );
        let zurueck = segmente_lesen(&aus).unwrap();
        assert_eq!(zurueck.len(), 1);
        assert_eq!(
            zurueck[0].text(1, 0),
            "urn:iso:std:iso:20022:tech:xsd:camt.052.001.02"
        );
        assert_eq!(zurueck[0].text(0, 5), "01234567");

        let mut b = Segment::neu("HIKAZ", 7, vec![vec![Wert::Binaer(b"a'b+c@d:".to_vec())]]);
        b.nummer = 5;
        b.bezug = Some(3);
        let mut aus = Vec::new();
        b.kodieren(&mut aus);
        assert_eq!(aus, b"HIKAZ:5:7:3+@8@a'b+c@d:'".to_vec());
        let zurueck = segmente_lesen(&aus).unwrap();
        assert_eq!(zurueck[0].bezug, Some(3));
        assert_eq!(zurueck[0].binaer(0, 0), Some(&b"a'b+c@d:"[..]));
    }

    #[test]
    fn umlaute_als_latin1() {
        let mut s = Segment::neu("HIRMS", 2, vec![deg(&["0020", "", "Auftrag ausgeführt?"])]);
        s.nummer = 4;
        let mut aus = Vec::new();
        s.kodieren(&mut aus);
        assert!(aus.contains(&0xFC), "ü als ein Byte");
        let zurueck = segmente_lesen(&aus).unwrap();
        assert_eq!(zurueck[0].text(0, 2), "Auftrag ausgeführt?");
    }

    #[test]
    fn rahmen_mit_richtiger_groesse_und_huelle() {
        let mut innen = Segment::neu("HKEND", 1, vec![de("4711")]);
        innen.nummer = 3;
        let vsk = Segment::neu("HNVSK", 3, vec![de("PIN:2")]);
        let n = rahmen("4711", 2, Some(vsk), &[innen], 4);
        let text = String::from_utf8_lossy(&n).to_string();
        assert!(text.starts_with(&format!("HNHBK:1:3+{:012}+300+4711+2'", n.len())));
        assert!(text.ends_with("HNHBS:4:1+2'"));
        let gelesen = nachricht_lesen(&n).unwrap();
        let kennungen: Vec<_> = gelesen.iter().map(|s| s.kennung.as_str()).collect();
        assert_eq!(kennungen, ["HNHBK", "HKEND", "HNHBS"]);
    }

    #[test]
    fn kaputte_nachricht_ist_ein_fehler() {
        assert!(segmente_lesen(b"HIRMG:2:2+0010").is_err());
        assert!(segmente_lesen(b"HIKAZ:5:7+@99@kurz'").is_err());
        assert!(segmente_lesen(b"+0010'").is_err());
    }

    #[test]
    fn base64_hin_und_zurueck() {
        for probe in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"] {
            let k = base64_kodieren(probe);
            assert_eq!(base64_lesen(&k).unwrap(), probe);
        }
        assert_eq!(base64_kodieren(b"foobar"), b"Zm9vYmFy");
        assert_eq!(base64_kodieren(b"fo"), b"Zm8=");
        assert_eq!(base64_lesen(b"Zm9v\r\nYmFy").unwrap(), b"foobar");
        assert!(base64_lesen(b"Zm9v!").is_none());
    }

    #[test]
    fn signatur_erscheint_nicht_in_ausgaben() {
        let s = Segment::neu("HNSHA", 2, vec![de("123"), leer(), deg(&["geheim", "tan"])]);
        assert!(!format!("{s:?}").contains("geheim"));
    }
}
