//! U2 · Zählerstand aus dem Text eines Fotos lesen (rein, ohne Datenbank).
//!
//! **Kandidaten** ([`kandidaten`]): Der Text der Texterkennung wird zeilenweise in Wörter zerlegt.
//! Aufeinanderfolgende Zahlen-Wörter bilden eine Ziffernfolge. Zählerwerke zeigen die Nachkommastellen
//! oft rot und abgesetzt; die Texterkennung liefert dann z. B. „043920 5“. Gelesen wird so:
//! - mit Komma: „43.920,5“, „43920, 5“ → Komma trennt die Nachkommastellen;
//! - zwei Gruppen, die erste mit mindestens 4 Ziffern, die zweite mit 1–3: „043920 5“ → 43.920,5;
//! - Tausender mit Leerzeichen: „43 920“ → 43.920 (und „43 920 5“ → 43.920,5);
//! - lauter einzelne Ziffern (Rollenzählwerk): „0 4 3 9 2 0 5“ → beide Lesarten, ganz und mit einer
//!   Nachkommastelle; die Plausibilität entscheidet.
//!
//! Nicht als Stand gelten: Daten (30.11.2026), Uhrzeiten, Zahlen hinter „Nr.“/„Nummer“, Baujahr,
//! Kennwerte mit Einheit wie „10000 Imp/kWh“, „50 Hz“, „230 V“, „Q3 2,5 m³/h“ und Ziffern der
//! Zählernummer. Steht kWh oder m³ direkt dabei, zählen nur noch Zahlen mit Einheit.
//! Mehr als drei Nachkommastellen werden abgeschnitten (Zählerstände sind ganze Tausendstel).
//!
//! **Zählernummer** ([`nummer_suchen`]): Leerzeichen, Bindestriche und Punkte zählen nicht
//! („1ESY 0012-3456“ = „1ESY00123456“), Groß-/Kleinschreibung auch nicht.
//!
//! **Plausibilität** ([`bewerten`]): nicht kleiner als die Ablesung davor, nicht größer als eine
//! spätere; Verbrauch je Tag seit der letzten Ablesung höchstens das x-fache des bisherigen
//! Tagesverbrauchs (Einstellung `energie.foto_hoechstens_fach`). Ohne Vorgeschichte (weniger als zwei
//! Ablesungen oder kein Verbrauch) gibt es keinen Rahmen. Alles ganzzahlig.

use super::{Ablesung, festkomma_zeigen, menge_zeigen, tage};
use crate::datum::{self, Tag};

/// Ein möglicher Zählerstand aus dem Text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kandidat {
    /// Tausendstel der Einheit.
    pub wert: i64,
    /// So stand es im Text (für die Rückfrage und die Prüfung der KI).
    pub roh: String,
    /// Einheit direkt dabei: „kWh“ oder „m³“.
    pub einheit: Option<&'static str>,
}

/// Wörter, nach denen auf derselben Zeile eine Nummer steht (kein Stand).
const NUMMER_WOERTER: &[&str] = &[
    "nr",
    "no",
    "nummer",
    "zaehlernummer",
    "zählernummer",
    "zaehlernr",
    "zählernr",
    "zaehler-nr",
    "zähler-nr",
    "zähler-nummer",
    "seriennummer",
    "seriennr",
    "eigentumsnummer",
    "eigentumsnr",
    "id",
    "kennung",
];

/// Wörter, nach denen auf derselben Zeile keine Zählerstände stehen.
const SPERR_WOERTER: &[&str] = &[
    "baujahr", "bj", "eichjahr", "jahr", "datum", "tel", "telefon", "plz", "klasse", "kl",
];

/// Einheiten, die einen Kennwert (keinen Stand) bezeichnen, wenn sie direkt hinter der Zahl stehen.
const KENNWERT_EINHEITEN: &[&str] = &[
    "hz", "v", "a", "%", "°c", "bar", "kw", "w", "mm", "imp", "u", "x", "jahre", "l/h", "m³/h",
    "m3/h",
];

/// „kWh“ oder „m³“, wenn `wort` eine dieser Einheiten ist (auch „m3“, „cbm“, klein geschrieben).
pub fn einheit_normal(wort: &str) -> Option<&'static str> {
    match wort.to_lowercase().as_str() {
        "kwh" => Some("kWh"),
        "m³" | "m3" | "cbm" => Some("m³"),
        _ => None,
    }
}

/// Wort ohne Satzzeichen am Rand, klein.
fn rein(wort: &str) -> String {
    wort.trim_matches(|c: char| matches!(c, ':' | ';' | '(' | ')' | '[' | ']' | '"' | '„' | '“'))
        .trim_end_matches('.')
        .to_lowercase()
}

#[derive(Clone, Debug, PartialEq)]
enum Wort {
    /// Ziffern mit Punkt/Komma, ggf. mit angehängter Einheit („43920,5kWh“).
    Zahl(String, Option<&'static str>),
    Einheit(&'static str),
    /// Zahl mit Kennwert-Einheit oder Datum: unterbricht und zählt nicht.
    Kennwert,
    Text(String),
}

fn ist_datum(t: &str) -> bool {
    let teile: Vec<&str> = t.split('.').collect();
    teile.len() == 3
        && teile.iter().all(|x| x.chars().all(|c| c.is_ascii_digit()))
        && (1..=2).contains(&teile[0].len())
        && (1..=2).contains(&teile[1].len())
        && (teile[2].len() == 2 || teile[2].len() == 4)
}

fn wort_lesen(roh: &str) -> Wort {
    let w = roh
        .trim_matches(|c: char| matches!(c, ':' | ';' | '(' | ')' | '[' | ']' | '"' | '„' | '“'));
    if let Some(e) = einheit_normal(w) {
        return Wort::Einheit(e);
    }
    let ziffern_ende = w
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || *c == '.' || *c == ','))
        .map(|(i, _)| i)
        .unwrap_or(w.len());
    let (zahl, rest) = w.split_at(ziffern_ende);
    let zahl = zahl.trim_end_matches('.');
    if zahl.is_empty() || !zahl.chars().any(|c| c.is_ascii_digit()) {
        return Wort::Text(rein(w));
    }
    if ist_datum(zahl) {
        return Wort::Kennwert;
    }
    if rest.is_empty() {
        return Wort::Zahl(zahl.to_string(), None);
    }
    if let Some(e) = einheit_normal(rest) {
        return Wort::Zahl(zahl.to_string(), Some(e));
    }
    if rest.contains('/') || KENNWERT_EINHEITEN.contains(&rest.to_lowercase().as_str()) {
        return Wort::Kennwert;
    }
    // Ziffern mit Buchstaben („Q3“, „1ESY1160“): eine Kennung, keine Zahl.
    Wort::Text(rein(w))
}

/// Tausenderpunkte entfernen: „43.920“ → „43920“. Ein einzelner Punkt vor 1–2 oder 4+ Ziffern
/// gilt als Komma (Texterkennung liest das Komma oft als Punkt). `None` = keine Zahl.
fn punkte_aufloesen(t: &str) -> Option<String> {
    if !t.contains('.') {
        return Some(t.to_string());
    }
    let (vor, nach) = match t.split_once(',') {
        Some((v, n)) => (v, Some(n)),
        None => (t, None),
    };
    if nach.is_some_and(|n| n.contains('.')) {
        return None;
    }
    let teile: Vec<&str> = vor.split('.').collect();
    let tausender = (1..=3).contains(&teile[0].len()) && teile[1..].iter().all(|x| x.len() == 3);
    if tausender {
        return Some(match nach {
            Some(n) => format!("{},{n}", teile.concat()),
            None => teile.concat(),
        });
    }
    if nach.is_none() && teile.len() == 2 && !teile[0].is_empty() && !teile[1].is_empty() {
        return Some(format!("{},{}", teile[0], teile[1]));
    }
    None
}

/// Ganzer Teil und Nachkommastellen (als Ziffernfolgen) → Tausendstel.
fn wert(ganz: &str, nachkomma: &str) -> Option<i64> {
    if ganz.is_empty()
        || ganz.len() > 9
        || !ganz.chars().all(|c| c.is_ascii_digit())
        || !nachkomma.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let mut n: String = nachkomma.chars().take(3).collect();
    while n.len() < 3 {
        n.push('0');
    }
    Some(ganz.parse::<i64>().ok()? * 1000 + n.parse::<i64>().ok()?)
}

/// Lesarten einer Ziffernfolge (Wörter in Reihenfolge) als Tausendstel.
fn lesarten(gruppen: &[String]) -> Vec<i64> {
    let gruppen: Option<Vec<String>> = gruppen.iter().map(|g| punkte_aufloesen(g)).collect();
    let Some(gruppen) = gruppen else {
        return vec![];
    };
    let zusammen = gruppen.join(" ");
    let kommas = zusammen.matches(',').count();
    if kommas > 1 {
        return vec![];
    }
    if kommas == 1 {
        let (ganz, nach) = zusammen.split_once(',').expect("ein Komma");
        let ganz: String = ganz.chars().filter(|c| !c.is_whitespace()).collect();
        let nach: String = nach.chars().filter(|c| !c.is_whitespace()).collect();
        return wert(&ganz, &nach).into_iter().collect();
    }
    let n = gruppen.len();
    let alles: String = gruppen.concat();
    if n == 1 {
        return wert(&alles, "").into_iter().collect();
    }
    if n >= 4 && gruppen.iter().all(|g| g.len() == 1) {
        // Rollenzählwerk: jede Ziffer einzeln erkannt. Wo das Komma sitzt, ist offen.
        let (ganz, nach) = alles.split_at(alles.len() - 1);
        return [wert(&alles, ""), wert(ganz, nach)]
            .into_iter()
            .flatten()
            .collect();
    }
    let letzte = &gruppen[n - 1];
    if n == 2 && gruppen[0].len() >= 4 && (1..=3).contains(&letzte.len()) {
        return wert(&gruppen[0], letzte).into_iter().collect();
    }
    let tausender =
        (1..=3).contains(&gruppen[0].len()) && gruppen[1..n - 1].iter().all(|g| g.len() == 3);
    if tausender && letzte.len() == 3 {
        return wert(&alles, "").into_iter().collect();
    }
    if tausender && n >= 3 && (1..=2).contains(&letzte.len()) {
        return wert(&gruppen[..n - 1].concat(), letzte)
            .into_iter()
            .collect();
    }
    wert(&alles, "").into_iter().collect()
}

/// Nur Buchstaben und Ziffern, groß: „1ESY 0012-3456“ → „1ESY00123456“.
pub fn nummer_normal(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect()
}

fn nur_ziffern(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Alle möglichen Zählerstände im Text. `nummern`: gespeicherte Zählernummern (ihre Ziffern zählen
/// nicht als Stand).
pub fn kandidaten(text: &str, nummern: &[&str]) -> Vec<Kandidat> {
    let nummer_ziffern: Vec<String> = nummern
        .iter()
        .map(|n| nur_ziffern(n))
        .filter(|n| n.len() >= 4)
        .collect();
    let mut alle: Vec<Kandidat> = Vec::new();
    for zeile in text.lines() {
        let woerter: Vec<Wort> = zeile.split_whitespace().map(wort_lesen).collect();
        let mut i = 0;
        let mut gesperrt = false;
        while i < woerter.len() {
            match &woerter[i] {
                Wort::Text(t) => {
                    if NUMMER_WOERTER.contains(&t.as_str()) || SPERR_WOERTER.contains(&t.as_str()) {
                        gesperrt = true;
                    }
                    i += 1;
                }
                Wort::Einheit(_) | Wort::Kennwert => i += 1,
                Wort::Zahl(..) => {
                    let start = i;
                    let mut gruppen = Vec::new();
                    let mut einheit = None;
                    while let Some(Wort::Zahl(z, e)) = woerter.get(i) {
                        gruppen.push(z.clone());
                        i += 1;
                        if e.is_some() {
                            einheit = *e;
                            break;
                        }
                    }
                    // Was direkt dahinter steht, entscheidet mit.
                    match woerter.get(i) {
                        Some(Wort::Einheit(e)) if einheit.is_none() => einheit = Some(e),
                        Some(Wort::Kennwert) if einheit.is_none() => continue,
                        Some(Wort::Text(t))
                            if einheit.is_none()
                                && (t.contains('/')
                                    || KENNWERT_EINHEITEN.contains(&t.as_str())) =>
                        {
                            continue;
                        }
                        _ => {}
                    }
                    if einheit.is_none()
                        && start > 0
                        && let Wort::Einheit(e) = &woerter[start - 1]
                    {
                        einheit = Some(e);
                    }
                    if gesperrt {
                        continue;
                    }
                    let ziffern = nur_ziffern(&gruppen.concat());
                    if ziffern.len() >= 4
                        && nummer_ziffern
                            .iter()
                            .any(|n| n.contains(&ziffern) || ziffern.contains(n.as_str()))
                    {
                        continue;
                    }
                    if ziffern.len() < 3 && einheit.is_none() {
                        continue;
                    }
                    let roh = gruppen.join(" ");
                    for w in lesarten(&gruppen) {
                        if !alle.iter().any(|k| k.wert == w) {
                            alle.push(Kandidat {
                                wert: w,
                                roh: roh.clone(),
                                einheit,
                            });
                        }
                    }
                }
            }
        }
    }
    if alle.iter().any(|k| k.einheit.is_some()) {
        alle.retain(|k| k.einheit.is_some());
    }
    alle
}

/// Was die Zählernummer im Text sagt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NummerTreffer {
    /// Diese gespeicherten Zähler stehen im Text (meist genau einer).
    Zaehler(Vec<i64>),
    /// Eine Zählernummer steht da, passt aber zu keinem Zähler.
    Fremd(String),
    Keine,
}

/// Sucht gespeicherte Zählernummern (`(id, nummer)`) im Text; sonst eine fremde Nummer.
pub fn nummer_suchen(text: &str, zaehler: &[(i64, &str)]) -> NummerTreffer {
    let zeilen: Vec<String> = text.lines().map(nummer_normal).collect();
    let mut treffer: Vec<(i64, usize)> = zaehler
        .iter()
        .map(|(id, n)| (*id, nummer_normal(n)))
        .filter(|(_, n)| n.len() >= 4)
        .filter(|(_, n)| zeilen.iter().any(|z| z.contains(n.as_str())))
        .map(|(id, n)| (id, n.len()))
        .collect();
    if !treffer.is_empty() {
        // Steht eine Nummer in einer längeren, gilt die längere.
        let laengste = treffer.iter().map(|(_, l)| *l).max().unwrap_or(0);
        treffer.retain(|(_, l)| *l == laengste);
        return NummerTreffer::Zaehler(treffer.into_iter().map(|(id, _)| id).collect());
    }
    for zeile in text.lines() {
        // „Nr. 1 ESY 0099 8877“, „Zählernummer: 12-345-678“
        let woerter: Vec<&str> = zeile.split_whitespace().collect();
        if let Some(pos) = woerter
            .iter()
            .position(|w| NUMMER_WOERTER.contains(&rein(w).as_str()))
        {
            let rest = woerter[pos + 1..].join(" ");
            let rest = rest.trim_start_matches([':', '.']).trim();
            if nummer_normal(rest).len() >= 4 {
                return NummerTreffer::Fremd(rest.to_string());
            }
        }
        // Zählernummer nach DIN 43863-5 ohne Beschriftung: Ziffer, drei Buchstaben, Rest („1ESY…“).
        let n = nummer_normal(zeile);
        let z: Vec<char> = n.chars().collect();
        for i in 0..z.len() {
            if z.len() >= i + 10
                && z[i].is_ascii_digit()
                && z[i + 1..i + 4].iter().all(|c| c.is_ascii_uppercase())
                && z[i + 4..i + 10].iter().all(char::is_ascii_digit)
            {
                return NummerTreffer::Fremd(z[i..].iter().collect());
            }
        }
    }
    NummerTreffer::Keine
}

/// Wie ein gelesener Stand zu den bisherigen Ablesungen passt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bewertung {
    Plausibel,
    /// Kleiner als die Ablesung davor – so kann er nicht eingetragen werden.
    Kleiner(String),
    /// Größer als eine spätere Ablesung – so kann er nicht eingetragen werden.
    Groesser(String),
    /// Verbrauch je Tag weit über dem bisherigen – eintragen nur nach Rückfrage.
    Sprung(String),
    /// An diesem Tag steht schon ein anderer Stand – ersetzen nur nach Rückfrage.
    AndererStand(String),
}

impl Bewertung {
    /// Darf ein Mensch diesen Stand per Antwort übernehmen?
    pub fn waehlbar(&self) -> bool {
        matches!(
            self,
            Bewertung::Plausibel | Bewertung::Sprung(_) | Bewertung::AndererStand(_)
        )
    }

    pub fn grund(&self) -> Option<&str> {
        match self {
            Bewertung::Plausibel => None,
            Bewertung::Kleiner(t)
            | Bewertung::Groesser(t)
            | Bewertung::Sprung(t)
            | Bewertung::AndererStand(t) => Some(t),
        }
    }
}

/// Verbrauch je Tag mit einer Nachkommastelle, z. B. „7,4“.
fn je_tag(menge: i64, tage: i64) -> String {
    festkomma_zeigen(
        super::geteilt(menge as i128 * 10, tage.max(1) as i128 * 1000),
        1,
        0,
    )
}

/// Bewertet `wert` am Tag `tag` gegen die Ablesungen (beliebig sortiert). `fach`: höchstens das
/// x-fache des bisherigen Tagesverbrauchs.
pub fn bewerten(
    wert: i64,
    tag: Tag,
    ablesungen: &[Ablesung],
    fach: i64,
    einheit: &str,
) -> Bewertung {
    let mut a = ablesungen.to_vec();
    a.sort_by_key(|x| x.datum);
    if let Some(gleich) = a.iter().find(|x| x.datum == tag) {
        return if gleich.stand == wert {
            Bewertung::Plausibel
        } else {
            Bewertung::AndererStand(format!(
                "am {} ist schon {} eingetragen",
                datum::anzeigen(tag),
                menge_zeigen(gleich.stand, einheit)
            ))
        };
    }
    let vorher: Vec<Ablesung> = a.iter().copied().filter(|x| x.datum < tag).collect();
    if let Some(v) = vorher.last()
        && wert < v.stand
    {
        return Bewertung::Kleiner(format!(
            "kleiner als am {} ({})",
            datum::anzeigen(v.datum),
            menge_zeigen(v.stand, einheit)
        ));
    }
    if let Some(n) = a.iter().find(|x| x.datum > tag)
        && wert > n.stand
    {
        return Bewertung::Groesser(format!(
            "größer als bei der späteren Ablesung am {} ({})",
            datum::anzeigen(n.datum),
            menge_zeigen(n.stand, einheit)
        ));
    }
    // Rahmen nur mit Vorgeschichte: zwei Ablesungen davor mit Verbrauch dazwischen.
    let (Some(erste), Some(letzte)) = (vorher.first(), vorher.last()) else {
        return Bewertung::Plausibel;
    };
    let spanne = tage(erste.datum, letzte.datum);
    let anstieg = letzte.stand - erste.stand;
    if spanne <= 0 || anstieg <= 0 {
        return Bewertung::Plausibel;
    }
    let seit = tage(letzte.datum, tag).max(1);
    let neu = wert - letzte.stand;
    // neu / seit ≤ fach × anstieg / spanne, ohne Kommazahlen
    if neu as i128 * spanne as i128 <= fach as i128 * anstieg as i128 * seit as i128 {
        return Bewertung::Plausibel;
    }
    Bewertung::Sprung(format!(
        "{} in {seit} {} seit dem {} – etwa {} {einheit} am Tag statt bisher etwa {} {einheit}",
        menge_zeigen(neu, einheit),
        if seit == 1 { "Tag" } else { "Tagen" },
        datum::anzeigen(letzte.datum),
        je_tag(neu, seit),
        je_tag(anstieg, spanne)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn werte(text: &str) -> Vec<i64> {
        kandidaten(text, &[]).into_iter().map(|k| k.wert).collect()
    }

    #[test]
    fn staende_in_ueblichen_schreibweisen() {
        assert_eq!(werte("43.920,5 kWh"), vec![43_920_500]);
        assert_eq!(werte("043920 5 kWh"), vec![43_920_500]);
        assert_eq!(werte("Zählerstand 43920,5"), vec![43_920_500]);
        assert_eq!(werte("43920, 5 kWh"), vec![43_920_500]);
        assert_eq!(werte("43 920 kWh"), vec![43_920_000]);
        assert_eq!(werte("43 920 5 kWh"), vec![43_920_500]);
        assert_eq!(werte("43920.5kWh"), vec![43_920_500]);
        assert_eq!(werte("kWh\n00512,3456 m³"), vec![512_345]);
        // Rollenzählwerk: beide Lesarten
        assert_eq!(werte("0 4 3 9 2 0 5"), vec![439_205_000, 43_920_500]);
    }

    #[test]
    fn keine_staende_aus_nummern_daten_und_kennwerten() {
        let text = "Stadtwerke Beispielstadt\nZähler-Nr. 1ESY 0012 3456\n10000 Imp/kWh  230 V  50 Hz\nBaujahr 2019\n30.11.2026 08:15\n043935 5 kWh";
        assert_eq!(kandidaten(text, &["1ESY 0012 3456"]).len(), 1);
        assert_eq!(werte(text), vec![43_935_500]);
        // Ziffern der gespeicherten Zählernummer ohne Beschriftung
        assert_eq!(
            kandidaten("0012 3456\n043935 5", &["1ESY 0012 3456"])
                .into_iter()
                .map(|k| k.wert)
                .collect::<Vec<_>>(),
            vec![43_935_500]
        );
        // Gas: Durchfluss ist kein Stand
        assert_eq!(werte("G4  Qmax 6 m³/h\n12345,678 m³"), vec![12_345_678]);
        assert!(werte("Kl. 2  5(60) A").is_empty());
    }

    #[test]
    fn zwei_zahlen_ohne_einheit_sind_zwei_kandidaten() {
        assert_eq!(werte("43935,5\n41250,0"), vec![43_935_500, 41_250_000]);
        // Mit Einheit zählt nur die Zahl mit Einheit.
        assert_eq!(werte("43935,5 kWh\n41250"), vec![43_935_500]);
    }

    #[test]
    fn zaehlernummer_ohne_leerzeichen_und_bindestriche() {
        let z = [(1, "1ESY 0012 3456"), (2, "GAS-77 12 34")];
        assert_eq!(
            nummer_suchen("Nr 1esy0012-3456\n123", &z),
            NummerTreffer::Zaehler(vec![1])
        );
        assert_eq!(
            nummer_suchen("GAS 771234", &z),
            NummerTreffer::Zaehler(vec![2])
        );
        assert_eq!(
            nummer_suchen("Zähler-Nr. 1ESY 0099 8877\n43935,5", &z),
            NummerTreffer::Fremd("1ESY 0099 8877".into())
        );
        assert_eq!(
            nummer_suchen("1APA 0099887766", &z),
            NummerTreffer::Fremd("1APA0099887766".into())
        );
        assert_eq!(nummer_suchen("043935 5 kWh", &z), NummerTreffer::Keine);
    }

    fn a(datum: Tag, stand: i64) -> Ablesung {
        Ablesung { datum, stand }
    }

    #[test]
    fn plausibilitaet_ganzzahlig() {
        let h = [
            a(date!(2026 - 10 - 01), 43_290_000),
            a(date!(2026 - 11 - 28), 43_920_000),
        ];
        // bisher 630 kWh in 58 Tagen ≈ 10,9 kWh am Tag; 2 Tage später höchstens 5 × → ≈ 108,6 kWh
        assert_eq!(
            bewerten(43_935_500, date!(2026 - 11 - 30), &h, 5, "kWh"),
            Bewertung::Plausibel
        );
        assert_eq!(
            bewerten(44_028_000, date!(2026 - 11 - 30), &h, 5, "kWh"),
            Bewertung::Plausibel
        );
        let b = bewerten(44_029_000, date!(2026 - 11 - 30), &h, 5, "kWh");
        assert_eq!(
            b.grund(),
            Some(
                "109 kWh in 2 Tagen seit dem 28.11.2026 – etwa 54,5 kWh am Tag statt bisher etwa 10,9 kWh"
            )
        );
        assert!(b.waehlbar());
        let k = bewerten(43_000_000, date!(2026 - 11 - 30), &h, 5, "kWh");
        assert!(matches!(k, Bewertung::Kleiner(_)) && !k.waehlbar());
        // Gleicher Tag: gleicher Stand passt, anderer Stand nur nach Rückfrage
        assert_eq!(
            bewerten(43_920_000, date!(2026 - 11 - 28), &h, 5, "kWh"),
            Bewertung::Plausibel
        );
        assert!(matches!(
            bewerten(43_921_000, date!(2026 - 11 - 28), &h, 5, "kWh"),
            Bewertung::AndererStand(_)
        ));
        // Zwischen zwei Ablesungen: nicht größer als die spätere
        assert!(matches!(
            bewerten(44_000_000, date!(2026 - 11 - 01), &h, 5, "kWh"),
            Bewertung::Groesser(_)
        ));
        // Ohne Vorgeschichte kein Rahmen
        assert_eq!(
            bewerten(99_000_000, date!(2026 - 11 - 30), &h[1..], 5, "kWh"),
            Bewertung::Plausibel
        );
        assert_eq!(
            bewerten(99_000_000, date!(2026 - 11 - 30), &[], 5, "kWh"),
            Bewertung::Plausibel
        );
    }
}
