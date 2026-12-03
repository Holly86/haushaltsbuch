//! Kontoauszug einer beliebigen Bank aus dem Text eines PDF lesen.
//!
//! Es gibt keine Liste bekannter Banken. Erkannt wird, was Kontoauszüge gemeinsam haben:
//! eine IBAN im Kopf, ein alter und ein neuer Kontostand, dazwischen Zeilen mit Datum und Betrag,
//! darunter weitere Zeilen mit dem Verwendungszweck. Ob richtig gelesen wurde, zeigt die
//! Saldenprobe (alter Kontostand + Umsätze = neuer Kontostand) – sie entscheidet, nicht dieses Modul.

use super::pdf::{Seite, Wort, Zeile};
use crate::auszug::{Auszug, AuszugUmsatz, KontoHinweis};
use crate::datum::Tag;
use crate::geld::Cent;
use time::{Date, Duration, Month};

/// Was aus dem Text gelesen wurde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gelesen {
    pub auszug: Auszug,
    /// Alle IBANs aus dem Kopf des Auszugs (vor dem ersten Umsatz). Die erste steht auch im Auszug.
    pub ibans: Vec<String>,
    /// Sieht das Dokument von selbst wie ein Kontoauszug aus? Sonst wird nachgefragt.
    pub sicher: bool,
}

const ALT: &[&str] = &[
    "alter kontostand",
    "alter saldo",
    "alter stand",
    "saldo alt",
    "kontostand alt",
    "anfangssaldo",
    "anfangsbestand",
    "startsaldo",
    "eröffnungssaldo",
    "saldovortrag",
    "saldo vortrag",
    "letzter kontostand",
    "saldo letzter auszug",
    "kontostand letzter auszug",
    "saldo letzte abrechnung",
    "saldo der letzten abrechnung",
];
const NEU: &[&str] = &[
    "neuer kontostand",
    "neuer saldo",
    "neuer stand",
    "saldo neu",
    "kontostand neu",
    "endsaldo",
    "endbestand",
    "schlusssaldo",
    "abschlusssaldo",
    "aktueller kontostand",
    "aktueller saldo",
];
/// Ohne „alt“ oder „neu“: das erste Vorkommen ist der alte, das letzte der neue Kontostand.
const STAND: &[&str] = &[
    "kontostand am",
    "kontostand vom",
    "kontostand per",
    "kontostand zum",
    "saldo am",
    "saldo vom",
    "saldo per",
    "saldo zum",
];
/// Zeilen, die zwischen Umsätzen stehen können, aber nicht zum Verwendungszweck gehören.
const STOERZEILEN: &[&str] = &[
    "übertrag",
    "seite ",
    "blatt ",
    "zwischensaldo",
    "zwischensumme",
    "summe ",
    "fortsetzung",
];
/// Steht so etwas in der ersten Zeile eines Umsatzes, folgt der Name erst in der nächsten Zeile.
const BUCHUNGSARTEN: &[&str] = &[
    "lastschrift",
    "sepa-lastschrift",
    "sepa lastschrift",
    "basislastschrift",
    "folgelastschrift",
    "überweisung",
    "sepa-überweisung",
    "sepa überweisung",
    "echtzeitüberweisung",
    "echtzeit-überweisung",
    "online-überweisung",
    "gutschrift",
    "dauerauftrag",
    "kartenzahlung",
    "kartenumsatz",
    "girocard",
    "lohn",
    "gehalt",
    "rente",
    "bargeldauszahlung",
    "geldautomat",
    "auszahlung",
    "einzahlung",
    "entgelt",
    "abschluss",
    "zinsen",
    "umbuchung",
];
const HOECHSTENS_FOLGEZEILEN: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DatumTeil {
    tag: u8,
    monat: u8,
    jahr: Option<i32>,
}

impl DatumTeil {
    fn voll(self) -> Option<Tag> {
        Date::from_calendar_date(self.jahr?, Month::try_from(self.monat).ok()?, self.tag).ok()
    }

    /// Ergänzt ein fehlendes Jahr so, dass der Tag nicht (wesentlich) nach dem Auszugsende liegt.
    fn mit_jahr(self, bezug: Option<Tag>) -> Option<Tag> {
        if self.jahr.is_some() {
            return self.voll();
        }
        let bezug = bezug?;
        let monat = Month::try_from(self.monat).ok()?;
        [bezug.year(), bezug.year() - 1]
            .into_iter()
            .filter_map(|jahr| Date::from_calendar_date(jahr, monat, self.tag).ok())
            .find(|tag| *tag <= bezug + Duration::days(10))
    }
}

/// „03.11.2026“, „03.11.26“, „03.11.“ oder „03.11“.
fn datum_wort(wort: &str) -> Option<DatumTeil> {
    let w = wort.trim_end_matches([',', ';', ':']);
    let teile: Vec<&str> = w.split('.').collect();
    let (tag, monat, jahr) = match teile.as_slice() {
        [t, m] => (*t, *m, None),
        [t, m, ""] => (*t, *m, None),
        [t, m, j] => (*t, *m, Some(*j)),
        _ => return None,
    };
    let ziffern = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if tag.len() != 2 || monat.len() != 2 || !ziffern(tag) || !ziffern(monat) {
        return None;
    }
    let jahr = match jahr {
        None => None,
        Some(j) if ziffern(j) && j.len() == 4 => Some(j.parse().ok()?),
        Some(j) if ziffern(j) && j.len() == 2 => Some(2000 + j.parse::<i32>().ok()?),
        Some(_) => return None,
    };
    let (tag, monat): (u8, u8) = (tag.parse().ok()?, monat.parse().ok()?);
    if !(1..=31).contains(&tag) || !(1..=12).contains(&monat) {
        return None;
    }
    Some(DatumTeil { tag, monat, jahr })
}

const MINUS: [char; 3] = ['-', '−', '–'];

fn vorzeichen_wort(wort: &str) -> Option<i64> {
    match wort {
        "-" | "−" | "–" | "S" | "Soll" => Some(-1),
        "+" | "H" | "Haben" => Some(1),
        _ => None,
    }
}

fn ist_waehrung(wort: &str) -> bool {
    matches!(wort, "EUR" | "€" | "Euro")
}

/// Ein Betrag in deutscher Schreibweise mit genau zwei Nachkommastellen:
/// „1.234,56“, „-12,50“, „12,50-“, „12,50S“, „+3,00“, „12,50€“. Ergebnis: (Betrag ohne Vorzeichen, Vorzeichen).
fn betrag_wort(wort: &str) -> Option<(i64, Option<i64>)> {
    let mut s = wort
        .trim_start_matches("EUR")
        .trim_start_matches('€')
        .trim_end_matches("EUR")
        .trim_end_matches('€');
    let mut zeichen = None;
    if let Some(rest) = s.strip_prefix(MINUS) {
        zeichen = Some(-1);
        s = rest;
    } else if let Some(rest) = s.strip_prefix('+') {
        zeichen = Some(1);
        s = rest;
    }
    if let Some(rest) = s.strip_suffix(MINUS).or_else(|| s.strip_suffix('S')) {
        zeichen = zeichen.or(Some(-1));
        s = rest;
    } else if let Some(rest) = s.strip_suffix('+').or_else(|| s.strip_suffix('H')) {
        zeichen = zeichen.or(Some(1));
        s = rest;
    }
    let (ganz, nach) = s.split_once(',')?;
    if nach.len() != 2 || !nach.chars().all(|c| c.is_ascii_digit()) || ganz.is_empty() {
        return None;
    }
    let gruppen: Vec<&str> = ganz.split('.').collect();
    let nur_ziffern = gruppen
        .iter()
        .all(|g| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit()));
    let tausender_richtig =
        gruppen.len() == 1 || (gruppen[0].len() <= 3 && gruppen[1..].iter().all(|g| g.len() == 3));
    if !nur_ziffern || !tausender_richtig {
        return None;
    }
    let euro: i64 = gruppen.concat().parse().ok()?;
    let cent: i64 = nach.parse().ok()?;
    Some((euro.checked_mul(100)?.checked_add(cent)?, zeichen))
}

/// Ein Betrag in einer Zeile, samt der Wörter, die zu ihm gehören (Vorzeichen, „S“/„H“, „EUR“).
#[derive(Clone, Debug)]
struct Fund {
    cent: i64,
    zeichen: Option<i64>,
    anfang: usize,
    ende: usize,
    x0: f64,
    x1: f64,
}

fn betraege(zeile: &Zeile) -> Vec<Fund> {
    let w = &zeile.woerter;
    let mut funde: Vec<Fund> = Vec::new();
    let mut i = 0;
    while i < w.len() {
        let Some((cent, mut zeichen)) = betrag_wort(&w[i].text) else {
            i += 1;
            continue;
        };
        let mut anfang = i;
        if zeichen.is_none()
            && i > 0
            && matches!(w[i - 1].text.as_str(), "-" | "−" | "–" | "+")
            && funde.last().is_none_or(|f| f.ende < i - 1)
        {
            zeichen = vorzeichen_wort(&w[i - 1].text);
            anfang = i - 1;
        }
        let mut ende = i;
        while ende + 1 < w.len() && ist_waehrung(&w[ende + 1].text) {
            ende += 1;
        }
        if ende + 1 < w.len()
            && let Some(z) = vorzeichen_wort(&w[ende + 1].text)
        {
            zeichen = zeichen.or(Some(z));
            ende += 1;
            while ende + 1 < w.len() && ist_waehrung(&w[ende + 1].text) {
                ende += 1;
            }
        }
        funde.push(Fund {
            cent,
            zeichen,
            anfang,
            ende,
            x0: w[i].x0,
            x1: w[i].x1,
        });
        i = ende + 1;
    }
    funde
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rolle {
    Soll,
    Haben,
    Betrag,
    Saldo,
}

#[derive(Clone, Copy, Debug)]
struct Spalte {
    rolle: Rolle,
    mitte: f64,
    x1: f64,
}

fn wort_klein(w: &Wort) -> String {
    w.text
        .to_lowercase()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string()
}

/// Die Kopfzeile der Umsatztabelle, wenn sie Spalten für Soll und Haben (oder Betrag und Saldo) nennt.
fn kopfspalten(zeile: &Zeile) -> Option<Vec<Spalte>> {
    if !betraege(zeile).is_empty() {
        return None;
    }
    let mut spalten: Vec<Spalte> = zeile
        .woerter
        .iter()
        .filter_map(|w| {
            let rolle = match wort_klein(w).as_str() {
                "soll" | "lasten" | "belastung" | "belastungen" | "ausgang" | "ausgänge"
                | "abgang" => Rolle::Soll,
                "haben" | "gunsten" | "gutschrift" | "gutschriften" | "eingang" | "eingänge"
                | "zugang" => Rolle::Haben,
                "betrag" | "umsatz" => Rolle::Betrag,
                "saldo" | "kontostand" => Rolle::Saldo,
                _ => return None,
            };
            Some(Spalte {
                rolle,
                mitte: (w.x0 + w.x1) / 2.0,
                x1: w.x1,
            })
        })
        .collect();
    let hat = |r: Rolle| spalten.iter().any(|s| s.rolle == r);
    if hat(Rolle::Soll) && hat(Rolle::Haben) {
        spalten.retain(|s| s.rolle != Rolle::Betrag);
        Some(spalten)
    } else if hat(Rolle::Betrag) && hat(Rolle::Saldo) {
        Some(spalten)
    } else {
        None
    }
}

fn rolle_von(fund: &Fund, spalten: &[Spalte]) -> Option<Rolle> {
    let mitte = (fund.x0 + fund.x1) / 2.0;
    spalten
        .iter()
        .map(|s| {
            let abstand = (s.mitte - mitte).abs().min((s.x1 - fund.x1).abs());
            (abstand, s.rolle)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, rolle)| rolle)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaldoArt {
    Alt,
    Neu,
    Stand,
}

fn klein(zeile: &Zeile) -> String {
    zeile.text().to_lowercase()
}

fn volles_datum(zeile: &Zeile) -> Option<Tag> {
    zeile
        .woerter
        .iter()
        .filter_map(|w| datum_wort(&w.text))
        .find_map(DatumTeil::voll)
}

/// Eine Zeile mit altem oder neuem Kontostand. Steht der Betrag allein in der nächsten Zeile, zählt der.
fn saldo_zeile(zeile: &Zeile, naechste: Option<&Zeile>) -> Option<(SaldoArt, Cent, Option<Tag>)> {
    let text = klein(zeile);
    let art = if ALT.iter().any(|s| text.contains(s)) {
        SaldoArt::Alt
    } else if NEU.iter().any(|s| text.contains(s)) {
        SaldoArt::Neu
    } else if STAND.iter().any(|s| text.contains(s)) {
        SaldoArt::Stand
    } else {
        return None;
    };
    let fund = betraege(zeile).pop().or_else(|| {
        naechste
            .filter(|n| n.woerter.len() <= 3)
            .and_then(|n| betraege(n).pop())
    })?;
    let cent = fund.cent * fund.zeichen.unwrap_or(1);
    Some((art, Cent::new(cent), volles_datum(zeile)))
}

struct RohUmsatz {
    datum: DatumTeil,
    wert: Option<DatumTeil>,
    cent: i64,
    texte: Vec<String>,
}

/// Ist die Zeile der Anfang eines Umsatzes? Dann: Daten, Betrag mit Vorzeichen und der Text der Zeile.
fn umsatz_zeile(
    zeile: &Zeile,
    spalten: Option<&[Spalte]>,
    gruppe: Option<DatumTeil>,
) -> Option<RohUmsatz> {
    let w = &zeile.woerter;
    let funde = betraege(zeile);
    let letzter = funde.last()?;
    // Der Betrag steht am Ende der Zeile (dahinter höchstens noch ein Saldo).
    if letzter.ende + 1 != w.len() {
        return None;
    }
    let (datum, wert, text_von, text_bis) = if let Some(erstes) = datum_wort(&w[0].text) {
        // „Datum [Wertstellung] Text … Betrag“
        let zweites = w.get(1).and_then(|x| datum_wort(&x.text));
        (
            erstes,
            zweites,
            if zweites.is_some() { 2 } else { 1 },
            funde[0].anfang,
        )
    } else {
        // „Text … Wertstellung Betrag“, der Buchungstag steht als Überschrift darüber.
        let vor = funde[0].anfang.checked_sub(1)?;
        let valuta = datum_wort(&w[vor].text)?;
        (gruppe.unwrap_or(valuta), Some(valuta), 0, vor)
    };
    let gewaehlt = match spalten {
        Some(s) => funde
            .iter()
            .map(|f| (f, rolle_von(f, s)))
            .find(|(_, rolle)| *rolle != Some(Rolle::Saldo))?,
        None => (&funde[0], None),
    };
    let zeichen = gewaehlt.0.zeichen.unwrap_or(match gewaehlt.1 {
        Some(Rolle::Soll) => -1,
        _ => 1,
    });
    let text = w
        .get(text_von..text_bis.max(text_von))
        .unwrap_or_default()
        .iter()
        .filter(|x| !ist_waehrung(&x.text))
        .map(|x| x.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    Some(RohUmsatz {
        datum,
        wert,
        cent: gewaehlt.0.cent * zeichen,
        texte: if text.is_empty() { vec![] } else { vec![text] },
    })
}

/// „Buchungsdatum: 03.11.2026“ als Überschrift über mehreren Umsätzen.
fn gruppen_datum(zeile: &Zeile) -> Option<DatumTeil> {
    let text = klein(zeile);
    if !(text.starts_with("buchungsdatum") || text.starts_with("buchungstag")) {
        return None;
    }
    if !betraege(zeile).is_empty() {
        return None;
    }
    zeile.woerter.iter().find_map(|w| datum_wort(&w.text))
}

fn ist_stoerzeile(zeile: &Zeile) -> bool {
    let text = klein(zeile);
    STOERZEILEN.iter().any(|s| text.starts_with(s)) || text.contains("übertrag ")
}

/// IBANs in einer Zeile, ohne Leerzeichen. Deutsche IBANs müssen 22 Zeichen haben.
fn ibans(zeile: &Zeile) -> Vec<String> {
    let w = &zeile.woerter;
    let mut gefunden = Vec::new();
    let mut i = 0;
    while i < w.len() {
        let erstes = w[i]
            .text
            .trim_start_matches("IBAN:")
            .trim_end_matches([',', ';', '.']);
        let z: Vec<char> = erstes.chars().collect();
        let beginnt = z.len() >= 4
            && z[0].is_ascii_uppercase()
            && z[1].is_ascii_uppercase()
            && z[2].is_ascii_digit()
            && z[3].is_ascii_digit()
            && z.iter().all(|c| c.is_ascii_alphanumeric());
        if !beginnt {
            i += 1;
            continue;
        }
        let deutsch = erstes.starts_with("DE");
        let ziel = if deutsch { 22 } else { 34 };
        let mut iban = erstes.to_string();
        let mut j = i + 1;
        while iban.len() < ziel && j < w.len() {
            let teil = w[j].text.trim_end_matches([',', ';', '.']);
            let passt = !teil.is_empty()
                && teil.len() <= 4
                && iban.len() + teil.len() <= ziel
                && teil
                    .chars()
                    .all(|c| c.is_ascii_digit() || (!deutsch && c.is_ascii_uppercase()))
                && teil.chars().any(|c| c.is_ascii_digit());
            if !passt {
                break;
            }
            iban.push_str(teil);
            j += 1;
        }
        let gueltig = if deutsch {
            iban.len() == 22 && iban[2..].chars().all(|c| c.is_ascii_digit())
        } else {
            (15..=34).contains(&iban.len())
        };
        if gueltig {
            gefunden.push(iban);
            i = j;
        } else {
            i += 1;
        }
    }
    gefunden
}

/// „vom 01.11.2026 bis 30.11.2026“ oder „01.11.2026 – 30.11.2026“.
fn zeitraum(zeile: &Zeile) -> Option<(Tag, Tag)> {
    let w = &zeile.woerter;
    for i in 0..w.len() {
        let Some(von) = datum_wort(&w[i].text).and_then(DatumTeil::voll) else {
            continue;
        };
        let bindewort = w
            .get(i + 1)
            .is_some_and(|x| matches!(x.text.as_str(), "bis" | "-" | "–" | "−"));
        if let Some(bis) = w
            .get(i + 2)
            .filter(|_| bindewort)
            .and_then(|x| datum_wort(&x.text))
            .and_then(DatumTeil::voll)
            && von <= bis
        {
            return Some((von, bis));
        }
    }
    None
}

fn nach_schluesselwort(woerter: &[&str], anfaenge: &[&str]) -> Option<String> {
    for (i, wort) in woerter.iter().enumerate() {
        let k = wort.to_lowercase();
        if !anfaenge.iter().any(|a| k.starts_with(a)) {
            continue;
        }
        if let Some((_, rest)) = wort.split_once(':')
            && !rest.is_empty()
        {
            return Some(rest.to_string());
        }
        let naechstes = woerter[i + 1..]
            .iter()
            .find(|x| **x != ":" && !x.to_lowercase().starts_with("id"))?;
        return Some(naechstes.trim_end_matches([',', ';']).to_string());
    }
    None
}

/// Macht aus den Textzeilen eines Umsatzes Gegenpartei und Verwendungszweck.
fn texte_ordnen(texte: &[String]) -> (String, String) {
    let Some(erste) = texte.first() else {
        return (String::new(), String::new());
    };
    let erste_klein = erste.to_lowercase();
    let ist_art = erste.split_whitespace().count() <= 3
        && BUCHUNGSARTEN.iter().any(|a| erste_klein.starts_with(a));
    if ist_art && texte.len() >= 2 {
        let zweck = texte[2..].join(" ");
        (
            texte[1].clone(),
            if zweck.is_empty() {
                erste.clone()
            } else {
                zweck
            },
        )
    } else {
        (erste.clone(), texte[1..].join(" "))
    }
}

/// Liest einen Kontoauszug aus den Seiten eines PDF. `None`, wenn nichts davon wie ein Auszug aussieht.
pub fn lesen(seiten: &[Seite]) -> Option<Gelesen> {
    let alle: Vec<(usize, &Zeile)> = seiten
        .iter()
        .enumerate()
        .flat_map(|(nr, seite)| seite.iter().map(move |z| (nr, z)))
        .collect();

    let mut alt: Option<(Cent, Option<Tag>)> = None;
    let mut neu: Option<(Cent, Option<Tag>)> = None;
    // Kontostände ohne „alt“/„neu“: Betrag, Datum und ob davor schon Umsätze standen.
    let mut staende: Vec<(Cent, Option<Tag>, bool)> = Vec::new();
    let mut spalten: Option<Vec<Spalte>> = None;
    let mut gruppe: Option<DatumTeil> = None;
    let mut roh: Vec<RohUmsatz> = Vec::new();
    let mut erste_umsatzzeile: Option<usize> = None;
    let mut folgezeilen_erlaubt = false;
    let mut fertig = false;
    let mut letzte_seite = 0;
    let mut betrag_schon_gelesen = false;

    for (i, (seite, zeile)) in alle.iter().enumerate() {
        if *seite != letzte_seite {
            folgezeilen_erlaubt = false;
            letzte_seite = *seite;
        }
        if std::mem::take(&mut betrag_schon_gelesen) {
            continue;
        }
        let naechste = alle.get(i + 1).map(|(_, z)| *z);
        if let Some((art, betrag, datum)) = saldo_zeile(zeile, naechste) {
            betrag_schon_gelesen = betraege(zeile).is_empty();
            folgezeilen_erlaubt = false;
            match art {
                SaldoArt::Alt => alt = alt.or(Some((betrag, datum))),
                SaldoArt::Neu => {
                    neu = Some((betrag, datum));
                    fertig = fertig || !roh.is_empty();
                }
                SaldoArt::Stand => {
                    staende.push((betrag, datum, !roh.is_empty()));
                    fertig = fertig || !roh.is_empty();
                }
            }
            continue;
        }
        if fertig {
            continue;
        }
        if let Some(s) = kopfspalten(zeile) {
            spalten = Some(s);
            folgezeilen_erlaubt = false;
        } else if let Some(d) = gruppen_datum(zeile) {
            gruppe = Some(d);
            folgezeilen_erlaubt = false;
        } else if ist_stoerzeile(zeile) {
            folgezeilen_erlaubt = false;
        } else if let Some(u) = umsatz_zeile(zeile, spalten.as_deref(), gruppe) {
            erste_umsatzzeile.get_or_insert(i);
            roh.push(u);
            folgezeilen_erlaubt = true;
        } else if folgezeilen_erlaubt
            && let Some(u) = roh.last_mut()
            && u.texte.len() < HOECHSTENS_FOLGEZEILEN
        {
            u.texte.push(zeile.text());
        }
    }

    // Kontostände ohne „alt“/„neu“ einordnen.
    // Der erste ist der alte, wenn er vor den Umsätzen steht oder es zwei gibt; der letzte der neue.
    if alt.is_none() && !staende.is_empty() && (!staende[0].2 || staende.len() >= 2) {
        let (betrag, datum, _) = staende.remove(0);
        alt = Some((betrag, datum));
    }
    if neu.is_none()
        && let Some((betrag, datum, _)) = staende.pop()
    {
        neu = Some((betrag, datum));
    }

    if roh.is_empty() && alt.is_none() && neu.is_none() {
        return None;
    }

    // Kopf: alles vor dem ersten Umsatz.
    let kopf = &alle[..erste_umsatzzeile.unwrap_or(alle.len())];
    let mut gefundene_ibans: Vec<String> = Vec::new();
    for iban in kopf.iter().flat_map(|(_, z)| ibans(z)) {
        if !gefundene_ibans.contains(&iban) {
            gefundene_ibans.push(iban);
        }
    }
    // Schritt 7 · B: Kreditkartenabrechnungen nennen statt einer IBAN oft nur die Kartennummer
    // („Kartennummer 5100 00XX XXXX 4711“). Die Zeile dient dann als Hinweis auf das Konto.
    let karte = if gefundene_ibans.is_empty() {
        kopf.iter()
            .map(|(_, z)| z.text())
            .find(|t| crate::erfassen::karte::karte_im_text(t).is_some())
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
    } else {
        None
    };
    let spanne = kopf.iter().find_map(|(_, z)| zeitraum(z));
    let auszugsdatum = kopf.iter().find_map(|(_, z)| {
        let text = klein(z);
        ["auszug", "erstellt", "abrechnung", "datum"]
            .iter()
            .any(|s| text.contains(s))
            .then(|| volles_datum(z))
            .flatten()
    });
    let groesstes_volles = roh.iter().filter_map(|u| u.datum.voll()).max();
    let bezug = neu
        .and_then(|n| n.1)
        .or(spanne.map(|s| s.1))
        .or(auszugsdatum)
        .or(groesstes_volles);

    let mut umsaetze = Vec::with_capacity(roh.len());
    for u in &roh {
        let datum = u.datum.mit_jahr(bezug)?;
        let (gegenpartei, verwendungszweck) = texte_ordnen(&u.texte);
        let alles = u.texte.join(" ");
        let woerter: Vec<&str> = alles.split_whitespace().collect();
        umsaetze.push(AuszugUmsatz {
            datum,
            wertstellung: u.wert.and_then(|w| w.mit_jahr(bezug)),
            betrag: Cent::new(u.cent),
            gegenpartei,
            verwendungszweck,
            mandatsreferenz: nach_schluesselwort(&woerter, &["mandat"]),
            glaeubiger_id: nach_schluesselwort(&woerter, &["gläubiger", "glaeubiger"]),
            gegen_iban: None,
            vorgemerkt: false,
        });
    }
    let spaetester = umsaetze.iter().map(|u| u.datum).max();
    let bis = match (bezug, spaetester) {
        (Some(b), Some(s)) => b.max(s),
        (Some(b), None) => b,
        (None, Some(s)) => s,
        (None, None) => return None,
    };
    let von = spanne.map(|s| s.0).or(alt.and_then(|a| a.1));

    let erste_seite = seiten
        .first()
        .map(|s| s.iter().map(klein).collect::<Vec<_>>().join("\n"));
    let nennt_sich_auszug = erste_seite.is_some_and(|t| {
        [
            "kontoauszug",
            "kontoauszüge",
            "umsatzübersicht",
            "kreditkartenabrechnung",
        ]
        .iter()
        .any(|s| t.contains(s))
    });
    let punkte = 2 * usize::from(nennt_sich_auszug)
        + usize::from(!gefundene_ibans.is_empty() || karte.is_some())
        + usize::from(alt.is_some())
        + usize::from(neu.is_some())
        + usize::from(!umsaetze.is_empty());

    Some(Gelesen {
        auszug: Auszug {
            konto: KontoHinweis {
                iban: gefundene_ibans.first().cloned(),
                sonstiges: karte,
            },
            von,
            bis,
            anfangssaldo: alt.map(|a| a.0),
            endsaldo: neu.map(|n| n.0),
            waehrung: "EUR".into(),
            umsaetze,
        },
        ibans: gefundene_ibans,
        sicher: punkte >= 4,
    })
}

#[cfg(test)]
mod tests {
    use super::super::pdf::seiten_aus_text;
    use super::*;
    use time::macros::date;

    #[test]
    fn betraege_in_ueblichen_schreibweisen() {
        assert_eq!(betrag_wort("1.234,56"), Some((123_456, None)));
        assert_eq!(betrag_wort("-12,50"), Some((1_250, Some(-1))));
        assert_eq!(betrag_wort("−12,50"), Some((1_250, Some(-1))));
        assert_eq!(betrag_wort("12,50-"), Some((1_250, Some(-1))));
        assert_eq!(betrag_wort("12,50+"), Some((1_250, Some(1))));
        assert_eq!(betrag_wort("12,50S"), Some((1_250, Some(-1))));
        assert_eq!(betrag_wort("12,50H"), Some((1_250, Some(1))));
        assert_eq!(betrag_wort("12,50€"), Some((1_250, None)));
        assert_eq!(betrag_wort("0,05"), Some((5, None)));
        for kein in [
            "12,5",
            "12.50",
            "1.23,45",
            "03.11.2026",
            "12,50%",
            "abc",
            ",50",
        ] {
            assert_eq!(betrag_wort(kein), None, "{kein}");
        }
    }

    #[test]
    fn vorzeichen_als_eigenes_wort() {
        let lesen = |t: &str| {
            let f = betraege(&Zeile::aus_text(t));
            f.iter()
                .map(|f| f.cent * f.zeichen.unwrap_or(1))
                .collect::<Vec<_>>()
        };
        assert_eq!(lesen("Miete 950,00 S"), vec![-95_000]);
        assert_eq!(lesen("Gehalt 2.850,00 H EUR"), vec![285_000]);
        assert_eq!(lesen("Einkauf - 45,99"), vec![-4_599]);
        assert_eq!(lesen("Einkauf 45,99 EUR -"), vec![-4_599]);
        assert_eq!(lesen("Umsatz 10,00 Saldo 990,00"), vec![1_000, 99_000]);
    }

    #[test]
    fn datum_in_ueblichen_schreibweisen() {
        let d = |t| datum_wort(t).map(|d| (d.tag, d.monat, d.jahr));
        assert_eq!(d("03.11.2026"), Some((3, 11, Some(2026))));
        assert_eq!(d("03.11.26"), Some((3, 11, Some(2026))));
        assert_eq!(d("03.11."), Some((3, 11, None)));
        assert_eq!(d("03.11"), Some((3, 11, None)));
        for kein in ["3.11", "32.11.", "03.13.", "1.234,56", "03.11.20261", "Nr."] {
            assert_eq!(d(kein), None, "{kein}");
        }
    }

    #[test]
    fn jahreswechsel_kurze_daten_bekommen_das_richtige_jahr() {
        let bezug = Some(date!(2027 - 01 - 05));
        let kurz = |t| datum_wort(t).unwrap().mit_jahr(bezug);
        assert_eq!(kurz("30.12."), Some(date!(2026 - 12 - 30)));
        assert_eq!(kurz("04.01."), Some(date!(2027 - 01 - 04)));
        assert_eq!(
            kurz("05.01."),
            Some(date!(2027 - 01 - 05)),
            "Stichtag inklusive"
        );
        assert_eq!(datum_wort("03.11.").unwrap().mit_jahr(None), None);
    }

    #[test]
    fn iban_mit_und_ohne_leerzeichen() {
        let i = |t: &str| ibans(&Zeile::aus_text(t));
        assert_eq!(
            i("IBAN: DE00 1234 5678 9012 3456 78 BIC ERFUDEXX"),
            vec!["DE00123456789012345678"]
        );
        assert_eq!(
            i("IBAN DE00123456789012345678"),
            vec!["DE00123456789012345678"]
        );
        assert_eq!(
            i("Konto ES00 0073 0100 5000 4444 0404 EUR"),
            vec!["ES0000730100500044440404"]
        );
        assert!(i("DE12 Kundennummer 4711").is_empty());
    }

    #[test]
    fn vorzeichen_im_betrag_mit_buchungsart_und_folgezeilen() {
        let seiten = seiten_aus_text(&["
Erfundene Kasse Nordstadt                      Kontoauszug 11/2026
IBAN: DE00 1234 5678 9012 3456 78
Kontostand am 31.10.2026, Auszug Nr. 10                    1.000,00
03.11.2026 Lastschrift                                       -45,99
           Stadtwerke Beispielstadt
           Abschlag November Mandat: M-4711 Gläubiger-ID: DE00ZZZ00000000001
05.11.2026 Gutschrift                                       250,00
           Tom Beispiel
           Auslagen
Kontostand am 30.11.2026 um 20:03 Uhr                      1.204,01
Bitte prüfen Sie den Auszug. Dispositionskredit 03.11.2026 500,00
"]);
        let g = lesen(&seiten).unwrap();
        assert!(g.sicher);
        assert_eq!(g.ibans, vec!["DE00123456789012345678"]);
        let a = g.auszug;
        assert_eq!(a.anfangssaldo, Some(Cent::new(100_000)));
        assert_eq!(a.endsaldo, Some(Cent::new(120_401)));
        assert_eq!(
            (a.von, a.bis),
            (Some(date!(2026 - 10 - 31)), date!(2026 - 11 - 30))
        );
        assert_eq!(
            a.umsaetze.len(),
            2,
            "Zeilen nach dem neuen Kontostand zählen nicht"
        );
        let u = &a.umsaetze[0];
        assert_eq!(u.betrag, Cent::new(-4_599));
        assert_eq!(u.gegenpartei, "Stadtwerke Beispielstadt");
        assert!(u.verwendungszweck.starts_with("Abschlag November"));
        assert_eq!(u.mandatsreferenz.as_deref(), Some("M-4711"));
        assert_eq!(u.glaeubiger_id.as_deref(), Some("DE00ZZZ00000000001"));
        assert_eq!(a.umsaetze[1].gegenpartei, "Tom Beispiel");
        assert_eq!(a.umsaetze[1].verwendungszweck, "Auslagen");
    }

    #[test]
    fn soll_und_haben_nur_ueber_die_spalte() {
        let seiten = seiten_aus_text(&["
Kontoauszug Nummer 011 / 2026 vom 01.11.2026 bis 30.11.2026
IBAN DE00 1203 0000 0000 2222 02
Bu.Tag Wert   Wir haben für Sie gebucht        Belastung in EUR   Gutschrift in EUR
ALTER KONTOSTAND                                                       500,00 H EUR
03.11. 03.11. Kartenzahlung                              12,50
              Bäckerei Korn
27.11. 27.11. Gehalt                                                     2.000,00
              Werkstatt Beispiel GmbH
NEUER KONTOSTAND                                                     2.487,50 H EUR
"]);
        let a = lesen(&seiten).unwrap().auszug;
        assert_eq!(a.von, Some(date!(2026 - 11 - 01)));
        assert_eq!(a.bis, date!(2026 - 11 - 30));
        let betraege: Vec<i64> = a.umsaetze.iter().map(|u| u.betrag.als_cent()).collect();
        assert_eq!(betraege, vec![-1_250, 200_000]);
        assert_eq!(a.umsaetze[0].datum, date!(2026 - 11 - 03));
        assert_eq!(a.umsaetze[0].wertstellung, Some(date!(2026 - 11 - 03)));
        assert_eq!(a.umsaetze[0].gegenpartei, "Bäckerei Korn");
    }

    #[test]
    fn text_zuerst_mit_s_und_h_und_buchungsdatum_als_ueberschrift() {
        let seiten = seiten_aus_text(&[
            "
Kontoauszug vom 30.11.2026
IBAN DE00 2504 0066 0000 3333 03
Alter Saldo per 31.10.2026                     902,40 H
Buchungsdatum: 02.11.2026
Drogerie Hell                         03.11     23,45 S
Kartenzahlung Filiale 12
Seite 1 von 2
",
            "
Kontoauszug vom 30.11.2026   Seite 2
Buchungsdatum: 27.11.2026
Lohn Gehalt November                  27.11  1.900,00 H
Praxis Beispiel
Neuer Saldo per 30.11.2026                   2.778,95 H
",
        ]);
        let a = lesen(&seiten).unwrap().auszug;
        assert_eq!(a.umsaetze.len(), 2);
        assert_eq!(a.umsaetze[0].datum, date!(2026 - 11 - 02));
        assert_eq!(a.umsaetze[0].wertstellung, Some(date!(2026 - 11 - 03)));
        assert_eq!(a.umsaetze[0].betrag, Cent::new(-2_345));
        assert_eq!(a.umsaetze[0].gegenpartei, "Drogerie Hell");
        assert_eq!(a.umsaetze[0].verwendungszweck, "Kartenzahlung Filiale 12");
        assert_eq!(a.umsaetze[1].betrag, Cent::new(190_000));
        assert_eq!(a.endsaldo, Some(Cent::new(277_895)));
    }

    #[test]
    fn saldo_spalte_wird_nicht_als_umsatz_gelesen() {
        let seiten = seiten_aus_text(&["
Kontoauszug 01.11.2026 - 30.11.2026   IBAN DE00123456789012345678
Datum       Text                 Betrag      Saldo
Anfangssaldo                               1.000,00
03.11.2026  Einkauf Markt        -10,00      990,00
04.11.2026  Einkauf Markt        -10,00      980,00
Endsaldo                                     980,00
"]);
        let a = lesen(&seiten).unwrap().auszug;
        let betraege: Vec<i64> = a.umsaetze.iter().map(|u| u.betrag.als_cent()).collect();
        assert_eq!(betraege, vec![-1_000, -1_000]);
        assert_eq!(a.endsaldo, Some(Cent::new(98_000)));
    }

    #[test]
    fn kein_auszug_ist_kein_auszug() {
        let seiten = seiten_aus_text(&["
Rechnung Nr. 2026-118
Druckerei Nordlicht, Musterweg 1
Visitenkarten 500 Stück       142,80 €
Zahlbar bis 13.12.2026
"]);
        assert_eq!(lesen(&seiten), None);
    }

    #[test]
    fn rechnung_mit_datum_und_betrag_ist_nicht_sicher_ein_auszug() {
        let seiten = seiten_aus_text(&["
Rechnung
29.11.2026 Visitenkarten 500 Stück       142,80
"]);
        assert!(!lesen(&seiten).unwrap().sicher);
    }
}
