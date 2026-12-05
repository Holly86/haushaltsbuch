//! Was das Programm selbst aus der Frage liest – ohne KI: Beträge, Tage, Rhythmus, Tag im Monat,
//! Garantie und ein Name („Lege einen Vertrag für die neue Handyrechnung an“ → „Handyrechnung“).
//!
//! Grundsatz: Zahlen und Tage in einem Vorschlag stammen **nur** aus der Frage des Menschen. Die KI
//! darf unter ihnen wählen (welcher Betrag ist die Rate?), aber keinen eigenen nennen.

use crate::Cent;
use crate::datum::Tag;
use crate::erfassen::betrag_lesen;
use crate::kategorien::normal;
use crate::plan::Rhythmus;
use crate::plan::kalender::Monat;
use time::{Date, Duration, Month};

const MONATE: [&str; 12] = [
    "januar",
    "februar",
    "märz",
    "april",
    "mai",
    "juni",
    "juli",
    "august",
    "september",
    "oktober",
    "november",
    "dezember",
];

/// Alle Beträge mit Währung („19,99 €“, „€ 20“, „1.200 Euro“, „30 EUR“), in Reihenfolge, ohne doppelte.
pub(crate) fn betraege(frage: &str) -> Vec<Cent> {
    let zeichen: Vec<char> = frage.chars().collect();
    let mut liste: Vec<Cent> = Vec::new();
    let mut i = 0;
    while i < zeichen.len() {
        if !zeichen[i].is_ascii_digit() || (i > 0 && zeichen[i - 1].is_alphanumeric()) {
            i += 1;
            continue;
        }
        let anfang = i;
        while i < zeichen.len() && (zeichen[i].is_ascii_digit() || matches!(zeichen[i], '.' | ','))
        {
            i += 1;
        }
        let zahl: String = zeichen[anfang..i]
            .iter()
            .collect::<String>()
            .trim_end_matches(['.', ','])
            .to_string();
        let danach: String = zeichen[i..]
            .iter()
            .collect::<String>()
            .trim_start()
            .to_lowercase();
        let davor: String = zeichen[..anfang]
            .iter()
            .collect::<String>()
            .trim_end()
            .to_lowercase();
        let mit_waehrung = danach.starts_with('€')
            || danach.starts_with("euro")
            || danach.starts_with("eur ")
            || danach == "eur"
            || danach.starts_with("eur,")
            || danach.starts_with("eur.")
            || davor.ends_with('€');
        if mit_waehrung
            && let Ok(betrag) = betrag_lesen(&zahl)
            && !liste.contains(&betrag)
        {
            liste.push(betrag);
        }
    }
    liste
}

/// Der nächste Tag `tag.monat.` an oder nach `heute`.
fn naechster(tag: u8, monat: u8, heute: Tag) -> Option<Tag> {
    let m = Month::try_from(monat).ok()?;
    // Bis zu vier Jahre voraus: Den 29.02. gibt es nur im Schaltjahr.
    (0..=4).find_map(|plus| {
        Date::from_calendar_date(heute.year() + plus, m, tag)
            .ok()
            .filter(|d| *d >= heute)
    })
}

/// Erster Tag des genannten Monats: dieser Monat oder später im Jahr, sonst im nächsten Jahr.
fn monatsanfang(monat: u8, heute: Tag) -> Option<Tag> {
    let m = Month::try_from(monat).ok()?;
    let jahr = if monat >= heute.month() as u8 {
        heute.year()
    } else {
        heute.year() + 1
    };
    Date::from_calendar_date(jahr, m, 1).ok()
}

/// Alle Tage aus der Frage: „15.12.2026“, „15.12.26“, „15.12.“ (der nächste ab heute, heute
/// eingeschlossen), „ab Januar“ (Monatsanfang), „heute“, „morgen“, „nächsten Monat“.
pub(crate) fn tage(frage: &str, heute: Tag) -> Vec<Tag> {
    let mut liste: Vec<Tag> = Vec::new();
    let mut rein = |t: Option<Tag>| {
        if let Some(t) = t
            && !liste.contains(&t)
        {
            liste.push(t);
        }
    };
    // Zahlen mit Punkten: t.m.jjjj, t.m.jj, t.m.
    for wort in frage.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '„' | '“' | '"'))
    {
        let w = wort.trim_end_matches([',', ';', '!', '?', ':']);
        let teile: Vec<&str> = w.split('.').collect();
        if teile.len() < 2 || teile.len() > 3 {
            continue;
        }
        let zahl = |t: &str| -> Option<u32> {
            (!t.is_empty() && t.len() <= 4 && t.chars().all(|c| c.is_ascii_digit()))
                .then(|| t.parse().ok())
                .flatten()
        };
        let (Some(tag), Some(monat)) = (zahl(teile[0]), zahl(teile[1])) else {
            continue;
        };
        if teile[0].len() > 2
            || teile[1].len() > 2
            || !(1..=31).contains(&tag)
            || !(1..=12).contains(&monat)
        {
            continue;
        }
        let jahr = teile.get(2).filter(|j| !j.is_empty());
        match jahr {
            Some(j) => {
                let Some(mut jahr) = zahl(j) else { continue };
                if j.len() == 2 {
                    jahr += 2000;
                } else if j.len() != 4 {
                    continue;
                }
                rein(
                    Month::try_from(monat as u8)
                        .ok()
                        .and_then(|m| Date::from_calendar_date(jahr as i32, m, tag as u8).ok()),
                );
            }
            None if teile.len() == 3 || w.ends_with('.') => {
                rein(naechster(tag as u8, monat as u8, heute))
            }
            None => {}
        }
    }
    let n = format!(" {} ", normal(frage));
    for (i, name) in MONATE.iter().enumerate() {
        let monat = i as u8 + 1;
        // „15. Dezember“ zählt oben nicht (kein Punkt zwischen den Zahlen): hier als Tag.
        for (pos, _) in n.match_indices(&format!(" {name} ")) {
            let davor: Vec<&str> = n[..pos].split_whitespace().collect();
            match davor.last().and_then(|w| w.parse::<u8>().ok()) {
                Some(tag) if (1..=31).contains(&tag) => rein(naechster(tag, monat, heute)),
                _ => rein(monatsanfang(monat, heute)),
            }
        }
    }
    if n.contains(" heute ") {
        rein(Some(heute));
    }
    if n.contains(" morgen ") {
        rein(Some(heute + Duration::days(1)));
    }
    if n.contains(" nächsten monat ") || n.contains(" kommenden monat ") {
        rein(Some(Monat::von(heute).plus(1).tag(1)));
    }
    liste
}

/// „am 15.“, „zum 1.“, „jeweils am 28.“ – ein Tag im Monat (1–31) ohne Monat dahinter.
pub(crate) fn tag_im_monat(frage: &str) -> Option<u8> {
    let woerter: Vec<&str> = frage.split_whitespace().collect();
    for (i, w) in woerter.iter().enumerate() {
        let davor = i
            .checked_sub(1)
            .map(|j| woerter[j].to_lowercase())
            .unwrap_or_default();
        if !["am", "zum", "jeweils", "immer"].contains(&davor.as_str()) {
            continue;
        }
        let Some(zahl) = w.trim_end_matches([',', '!', '?']).strip_suffix('.') else {
            continue;
        };
        if zahl.contains('.') {
            continue;
        }
        if let Ok(tag) = zahl.parse::<u8>()
            && (1..=31).contains(&tag)
        {
            // „am 15. Dezember“ ist ein Tag, kein Tag im Monat.
            let naechstes = woerter.get(i + 1).map(|x| normal(x)).unwrap_or_default();
            if !MONATE.contains(&naechstes.as_str()) {
                return Some(tag);
            }
        }
    }
    None
}

/// Rhythmus aus Wörtern wie „monatlich“, „im Jahr“, „vierteljährlich“, „einmalig“.
pub(crate) fn rhythmus(frage: &str) -> Option<Rhythmus> {
    let n = format!(" {} ", normal(frage));
    let hat = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if hat(&[
        " vierteljährlich",
        " quartal",
        " alle 3 monate",
        " alle drei monate",
    ]) {
        Some(Rhythmus::Vierteljaehrlich)
    } else if hat(&[
        " halbjährlich",
        " alle 6 monate",
        " alle sechs monate",
        " halbjahr",
    ]) {
        Some(Rhythmus::Halbjaehrlich)
    } else if hat(&[
        " jährlich ",
        " im jahr ",
        " pro jahr ",
        " jahresbeitrag",
        " einmal im jahr",
        " jedes jahr ",
    ]) {
        Some(Rhythmus::Jaehrlich)
    } else if hat(&[
        " monatlich",
        " im monat ",
        " pro monat ",
        " jeden monat ",
        " monatsbeitrag",
    ]) {
        Some(Rhythmus::Monatlich)
    } else if hat(&[" einmalig", " einmal ", " nur einmal "]) {
        Some(Rhythmus::Einmalig)
    } else {
        None
    }
}

/// „2 Jahre Garantie“ → 24, „36 Monate Garantie“ → 36.
pub(crate) fn garantie_monate(frage: &str) -> Option<u32> {
    let n = normal(frage);
    let w: Vec<&str> = n.split_whitespace().collect();
    let pos = w.iter().position(|x| x.starts_with("garantie"))?;
    let vorne = &w[pos.saturating_sub(3)..pos];
    for (i, x) in vorne.iter().enumerate() {
        let Ok(zahl) = x.parse::<u32>() else { continue };
        let einheit = vorne.get(i + 1).copied().unwrap_or_default();
        if einheit.starts_with("jahr") {
            return Some(zahl * 12).filter(|m| *m > 0 && *m <= 120);
        }
        if einheit.starts_with("monat") {
            return Some(zahl).filter(|m| *m > 0 && *m <= 120);
        }
    }
    None
}

/// Füllwörter, die nicht zum Namen gehören.
const FUELL: &[&str] = &[
    "der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer", "mein",
    "meine", "meinen", "meinem", "unser", "unsere", "unseren", "unserem", "neue", "neuen", "neuer",
    "neues", "neu", "bitte", "mir", "uns", "mal", "eines", "meines", "unseres",
];

/// Wörter, an denen der Name endet.
const ENDE: &[&str] = &[
    "an",
    "mit",
    "über",
    "von",
    "vom",
    "zu",
    "zum",
    "ab",
    "für",
    "am",
    "bei",
    "und",
    "auf",
    "in",
    "im",
    "monatlich",
    "jährlich",
    "vierteljährlich",
    "halbjährlich",
    "einmalig",
    "pro",
    "je",
    "jeden",
    "kostet",
    "kosten",
    "zahlung",
    "über",
];

/// Ein Name aus der Frage: das, was nach `nach` (z. B. „für“ oder „Vertrag“) steht, ohne
/// Füllwörter, bis zu einem Wort wie „an“, „mit“, „ab“ oder einer Zahl. Höchstens fünf Wörter.
pub(crate) fn name_nach(frage: &str, nach: &[&str]) -> Option<String> {
    nach.iter().find_map(|n| name_nach_einem(frage, n, nach))
}

fn name_nach_einem(frage: &str, nach: &str, alle: &[&str]) -> Option<String> {
    let woerter: Vec<&str> = frage
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| {
                matches!(c, ',' | '.' | '!' | '?' | '„' | '“' | '"' | ':' | ';')
            })
        })
        .filter(|w| !w.is_empty())
        .collect();
    let start = woerter.iter().position(|w| w.to_lowercase() == nach)?;
    let mut name: Vec<String> = Vec::new();
    // Stand ein Artikel im Genitiv davor („eines“, „des“)? Dann ist das erste Wort gebeugt.
    let mut genitiv = false;
    for w in &woerter[start + 1..] {
        let klein = w.to_lowercase();
        if w.chars().next().is_some_and(|c| c.is_ascii_digit()) || w.contains('€') {
            break;
        }
        if name.is_empty() && FUELL.contains(&klein.as_str()) {
            genitiv |= GENITIV.contains(&klein.as_str());
            continue;
        }
        if ENDE.contains(&klein.as_str()) || alle.contains(&klein.as_str()) {
            break;
        }
        name.push(if name.is_empty() && genitiv {
            ohne_genitiv(w)
        } else {
            w.to_string()
        });
        if name.len() >= 5 {
            break;
        }
    }
    // Ein „-Buchungen“, „-Vertrag“ am Ende gehört nicht zum Namen.
    let text = name.join(" ");
    let text = ["-Buchungen", "-buchungen", "-Vertrag", "-vertrag"]
        .iter()
        .fold(text, |t, e| {
            t.strip_suffix(e).map(str::to_string).unwrap_or(t)
        });
    let mut zeichen = text.chars();
    let erster = zeichen.next()?;
    Some(erster.to_uppercase().chain(zeichen).collect())
}

/// Wörter, die groß geschrieben sind, aber keinen Namen ergeben.
const KEIN_NAME: &[&str] = &[
    "ich",
    "wir",
    "sie",
    "bitte",
    "lege",
    "erstelle",
    "plane",
    "erfasse",
    "neuer",
    "neue",
    "neues",
    "vertrag",
    "planposten",
    "budget",
    "monat",
    "jahr",
    "woche",
    "tag",
    "kauf",
    "euro",
    "eur",
    "sparziel",
    "ziel",
    "rücklage",
    "garantie",
    "ordne",
    "zeig",
    "trage",
    "notiere",
    "merke",
];

/// Artikel im Genitiv: „Kauf eines Fernsehers“.
const GENITIV: &[&str] = &["eines", "des", "meines", "unseres"];

/// Das Grundwort zu einem Hauptwort im Genitiv: „Fernsehers“ → „Fernseher“, „Hauses“ → „Haus“,
/// „Tisches“ → „Tisch“, „Autos“ → „Auto“. Ohne Endung bleibt das Wort, wie es ist.
pub(crate) fn ohne_genitiv(wort: &str) -> String {
    let zischlaut = |stamm: &str| {
        let s = stamm.to_lowercase();
        ["s", "ß", "z", "x", "sch"].iter().any(|e| s.ends_with(e))
    };
    if let Some(stamm) = wort.strip_suffix("es")
        && stamm.chars().count() >= 3
        && zischlaut(stamm)
    {
        return stamm.to_string();
    }
    match wort.strip_suffix('s') {
        Some(stamm) if stamm.chars().count() >= 3 && !stamm.ends_with('s') => stamm.to_string(),
        _ => wort.to_string(),
    }
}

/// Ohne „für …“: das erste groß geschriebene Wort nach dem ersten, das kein Monat, keine Zahl
/// und kein Wort der Bitte selbst ist („Plane ab Januar 50 € Taschengeld ein“ → „Taschengeld“).
pub(crate) fn hauptwort(frage: &str) -> Option<String> {
    let woerter: Vec<&str> = frage
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-'))
        .collect();
    let i = (1..woerter.len()).find(|&i| {
        let w = woerter[i];
        let klein = w.to_lowercase();
        w.chars().next().is_some_and(char::is_uppercase)
            && w.chars().count() >= 3
            && !w.chars().any(|c| c.is_ascii_digit())
            && !MONATE.contains(&klein.as_str())
            && !KEIN_NAME.contains(&klein.as_str())
    })?;
    let davor = woerter[i - 1].to_lowercase();
    Some(if GENITIV.contains(&davor.as_str()) {
        ohne_genitiv(woerter[i])
    } else {
        woerter[i].to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    const HEUTE: Tag = date!(2026 - 11 - 30);

    #[test]
    fn betraege_nur_mit_waehrung() {
        assert_eq!(
            betraege("Handy 19,99 € im Monat ab 1.1.2027, am 15. abbuchen"),
            vec![Cent::new(1999)]
        );
        assert_eq!(
            betraege("Kredit 10.000 Euro, Rate € 289 und 30 EUR Gebühr; Jahr 2027"),
            vec![Cent::new(1_000_000), Cent::new(28900), Cent::new(3000)]
        );
        assert_eq!(
            betraege("Rate 12.50€ und nochmal 12,50 €"),
            vec![Cent::new(1250)]
        );
        assert!(betraege("am 15. im Jahr 2026").is_empty());
        assert!(betraege("Konto k3 0 €").is_empty(), "0 ist kein Betrag");
    }

    #[test]
    fn tage_mit_stichtag_monatswechsel_und_jahreswechsel() {
        assert_eq!(tage("ab 1.1.2027", HEUTE), vec![date!(2027 - 01 - 01)]);
        assert_eq!(tage("ab 01.01.27", HEUTE), vec![date!(2027 - 01 - 01)]);
        // Heute zählt mit (Stichtag inklusive); gestern ist im nächsten Jahr gemeint.
        assert_eq!(tage("zum 30.11.", HEUTE), vec![HEUTE]);
        assert_eq!(tage("am 29.11.", HEUTE), vec![date!(2027 - 11 - 29)]);
        assert_eq!(tage("ab 1.12.", HEUTE), vec![date!(2026 - 12 - 01)]);
        // Monatsnamen: dieser oder ein späterer Monat in diesem Jahr, sonst im nächsten.
        assert_eq!(tage("ab Januar", HEUTE), vec![date!(2027 - 01 - 01)]);
        assert_eq!(tage("ab November", HEUTE), vec![date!(2026 - 11 - 01)]);
        assert_eq!(tage("am 15. Dezember", HEUTE), vec![date!(2026 - 12 - 15)]);
        assert_eq!(
            tage("ab nächsten Monat", HEUTE),
            vec![date!(2026 - 12 - 01)]
        );
        assert_eq!(tage("heute gekauft", HEUTE), vec![HEUTE]);
        // Ungültige Tage fallen weg (31.02.), Beträge sind keine Tage.
        assert!(tage("am 31.02.2027 für 12.50 €", HEUTE).is_empty());
        // Schaltjahr: 29.02. gibt es 2028.
        assert_eq!(tage("am 29.02.", HEUTE), vec![date!(2028 - 02 - 29)]);
    }

    #[test]
    fn tag_im_monat_rhythmus_und_garantie() {
        assert_eq!(tag_im_monat("jeden Monat am 15. abbuchen"), Some(15));
        assert_eq!(tag_im_monat("am 15. Dezember"), None);
        assert_eq!(tag_im_monat("ab 15.12.2026"), None);
        assert_eq!(tag_im_monat("zum 31."), Some(31));
        assert_eq!(rhythmus("19,99 € im Monat"), Some(Rhythmus::Monatlich));
        assert_eq!(rhythmus("Beitrag jährlich"), Some(Rhythmus::Jaehrlich));
        assert_eq!(
            rhythmus("vierteljährlich 30 €"),
            Some(Rhythmus::Vierteljaehrlich)
        );
        assert_eq!(rhythmus("Tanken"), None);
        assert_eq!(garantie_monate("Fernseher mit 2 Jahre Garantie"), Some(24));
        assert_eq!(garantie_monate("36 Monate Garantie"), Some(36));
        assert_eq!(garantie_monate("Garantie unbekannt"), None);
    }

    #[test]
    fn name_aus_der_frage() {
        assert_eq!(
            name_nach("Lege einen Vertrag für die neue Handyrechnung an", &["für"]).as_deref(),
            Some("Handyrechnung")
        );
        assert_eq!(
            name_nach(
                "Neuer Vertrag Fitnessstudio Hafenkante 29,90 € monatlich",
                &["vertrag"]
            )
            .as_deref(),
            Some("Fitnessstudio Hafenkante")
        );
        assert_eq!(name_nach("Vertrag für", &["für"]), None);
        assert_eq!(
            hauptwort("Plane ab Januar 50 € Taschengeld im Monat ein").as_deref(),
            Some("Taschengeld")
        );
        assert_eq!(hauptwort("Lege einen Vertrag an"), None);
    }

    #[test]
    fn genitiv_wird_zum_grundwort() {
        assert_eq!(
            name_nach("Erfasse den Kauf eines Fernsehers für 899 €", &["kauf"]).as_deref(),
            Some("Fernseher")
        );
        assert_eq!(
            hauptwort("Erfasse den Kauf eines Fernsehers für 899 €").as_deref(),
            Some("Fernseher")
        );
        assert_eq!(
            name_nach("Kauf des neuen Kühlschranks", &["kauf"]).as_deref(),
            Some("Kühlschrank")
        );
        assert_eq!(ohne_genitiv("Tisches"), "Tisch");
        assert_eq!(ohne_genitiv("Hauses"), "Haus");
        assert_eq!(ohne_genitiv("Autos"), "Auto");
        assert_eq!(ohne_genitiv("Bus"), "Bus");
        assert_eq!(ohne_genitiv("Fahrrad"), "Fahrrad");
        // Ohne Genitiv bleibt das Wort: „Kauf: Fernsehers“ gibt es nur nach „eines“/„des“.
        assert_eq!(
            name_nach("Kauf Rasenmähers Gartenglück", &["kauf"]).as_deref(),
            Some("Rasenmähers Gartenglück")
        );
    }
}
