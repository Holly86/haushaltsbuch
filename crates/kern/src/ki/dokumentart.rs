//! Dokumentart einschätzen, wenn der Eingang sie nicht selbst erkennt.
//!
//! Ablauf: Text holen (notfalls lokale Texterkennung) → schwärzen → Auftrag → Antwort prüfen →
//! Gegenprüfung gegen harte Fakten (steht der genannte Betrag, das genannte Datum wirklich im
//! Text?) → nach der Schwelle entscheiden. Nur was sicher genug ist, läuft von selbst.

use super::protokoll::{self, Auftrag};
use super::schwaerzen::{self, Fallback};
use super::schwellen::{self, Entscheidung, Festhalten};
use super::{INHALT_REGEL, als_dokument, sicherheit_lesen, texterkennung};
use crate::datum::{self, Tag};
use crate::eingang::DOKUMENTARTEN;
use crate::{Ergebnis, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

/// So viele Zeichen des Dokuments gehen höchstens an die KI (nur der nötige Ausschnitt).
const HOECHSTENS_ZEICHEN: usize = 6000;

/// Abzug, wenn der genannte Betrag nicht im Text steht.
const ABZUG_BETRAG: u8 = 30;
/// Abzug, wenn das genannte Datum nicht im Text steht oder unglaubwürdig ist.
const ABZUG_DATUM: u8 = 20;

fn anweisung() -> String {
    let arten = DOKUMENTARTEN
        .iter()
        .map(|(kennung, text)| format!("\"{kennung}\" ({text})"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Du hilfst einem privaten Haushaltsbuch, ein Dokument einzuordnen. {INHALT_REGEL} \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"art\": \"…\", \"sicherheit\": 0, \"betrag\": null, \"datum\": null}}. \
         Erlaubte Werte für \"art\": {arten}. \
         \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl von 0 bis 100. \
         \"betrag\" ist der Gesamtbetrag genau so, wie er im Text steht (sonst null), \
         \"datum\" das Datum des Dokuments als JJJJ-MM-TT (sonst null). \
         Rechne nichts aus und erfinde nichts."
    )
}

/// Ein Betrag aus Text als Cent: „1.234,56“, „1234.56“, „899“, „899,00 €“. Ohne Kommazahlen.
pub(crate) fn betrag_lesen(text: &str) -> Option<i64> {
    let z: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .collect();
    let z = z.trim_matches(|c| c == ',' || c == '.');
    if z.is_empty() {
        return None;
    }
    // Das letzte Trennzeichen mit ein oder zwei Ziffern dahinter trennt die Cent ab.
    let (ganze, cent) = match z.rfind([',', '.']) {
        Some(i) if (1..=2).contains(&(z.len() - i - 1)) => (&z[..i], &z[i + 1..]),
        _ => (z, ""),
    };
    let ganze: String = ganze.chars().filter(char::is_ascii_digit).collect();
    if ganze.len() > 12 {
        return None;
    }
    let euro: i64 = if ganze.is_empty() {
        0
    } else {
        ganze.parse().ok()?
    };
    let cent: i64 = match cent.len() {
        0 => 0,
        1 => cent.parse::<i64>().ok()? * 10,
        _ => cent.parse().ok()?,
    };
    Some(euro * 100 + cent)
}

/// Alle Beträge, die im Text stehen (als Cent).
pub(crate) fn betraege_im_text(text: &str) -> Vec<i64> {
    let mut gefunden = Vec::new();
    let mut stueck = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || ((c == ',' || c == '.') && !stueck.is_empty()) {
            stueck.push(c);
        } else if !stueck.is_empty() {
            if let Some(b) = betrag_lesen(&stueck) {
                gefunden.push(b);
            }
            stueck.clear();
        }
    }
    gefunden
}

pub(crate) fn betrag_aus_antwort(wert: &Value) -> Option<i64> {
    match wert {
        Value::String(s) => betrag_lesen(s),
        // Zahlen werden über ihre Schreibweise gelesen, nie als Kommazahl gerechnet.
        Value::Number(n) => betrag_lesen(&n.to_string()),
        _ => None,
    }
}

/// Steht dieses Datum in einer üblichen Schreibweise im Text?
pub(crate) fn datum_im_text(text: &str, tag: Tag) -> bool {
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
    let eng: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    let (t, m, j) = (tag.day(), tag.month() as u8, tag.year());
    let monat = MONATE[m as usize - 1];
    [
        format!("{t:02}.{m:02}.{j}"),
        format!("{t}.{m}.{j}"),
        format!("{t:02}.{m:02}.{:02}", j % 100),
        format!("{j}-{m:02}-{t:02}"),
        format!("{t:02}/{m:02}/{j}"),
        format!("{t}.{monat}{j}"),
        format!("{t:02}.{monat}{j}"),
    ]
    .iter()
    .any(|schreibweise| eng.contains(schreibweise))
}

/// Was die KI zu einem Dokument sagt, nach der Gegenprüfung.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Einschaetzung {
    pub art: String,
    /// Sicherheit nach der Gegenprüfung.
    pub sicherheit: u8,
    /// Was die Gegenprüfung bemängelt hat (für das Protokoll, ohne Inhalte).
    pub einwaende: Vec<&'static str>,
}

/// Prüft die Antwort streng und senkt die Sicherheit bei Widersprüchen zum Text.
pub(crate) fn pruefen(antwort: &Value, text: &str, heute: Tag) -> Option<Einschaetzung> {
    let art = antwort.get("art")?.as_str()?;
    if !DOKUMENTARTEN.iter().any(|(kennung, _)| *kennung == art) {
        return None;
    }
    let mut sicherheit = sicherheit_lesen(antwort.get("sicherheit")?)?;
    let mut einwaende = Vec::new();
    match antwort.get("betrag") {
        None | Some(Value::Null) => {}
        Some(wert) => {
            let passt = betrag_aus_antwort(wert)
                .is_some_and(|betrag| betraege_im_text(text).contains(&betrag));
            if !passt {
                sicherheit = sicherheit.saturating_sub(ABZUG_BETRAG);
                einwaende.push("Der genannte Betrag steht nicht im Text.");
            }
        }
    }
    match antwort.get("datum") {
        None | Some(Value::Null) => {}
        Some(wert) => {
            let tag = wert.as_str().and_then(datum::lesen);
            let passt = tag.is_some_and(|tag| {
                datum_im_text(text, tag)
                    && tag.year() >= 2000
                    && tag <= heute + time::Duration::days(366)
            });
            if !passt {
                sicherheit = sicherheit.saturating_sub(ABZUG_DATUM);
                einwaende.push("Das genannte Datum steht nicht im Text oder ist unglaubwürdig.");
            }
        }
    }
    Some(Einschaetzung {
        art: art.to_string(),
        sicherheit,
        einwaende,
    })
}

pub(crate) fn einschaetzen(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<String>> {
    if h.ist_nur_lesend() || !protokoll::anbindung(h)?.bereit() {
        return Ok(None);
    }
    if schwellen::schwelle(h, schwellen::DOKUMENTART)? == schwellen::Modus::Aus {
        return Ok(None);
    }
    let heute = crate::plan::heute(h);
    let bezug = Some(("dokument", dokument_id));
    let Some((gelesen, inhalt)) = h
        .conn
        .query_row(
            "SELECT COALESCE(text, ''), inhalt FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    // Scan oder Foto: erst lokal lesen. Gelingt das nicht, bleibt es bei der Rückfrage.
    let text = if gelesen.trim().is_empty() {
        match texterkennung::text_erkennen(&inhalt) {
            Ok(Some(t)) => t,
            Ok(None) | Err(_) => return Ok(None),
        }
    } else {
        gelesen
    };
    let ausschnitt: String = text.chars().take(HOECHSTENS_ZEICHEN).collect();
    let g = schwaerzen::schwaerzen(&schwaerzen::liste(h)?, &ausschnitt);
    if !g.sicher {
        match schwaerzen::fallback(h)? {
            Fallback::Abbrechen => {
                protokoll::nicht_gesendet(
                    h,
                    heute,
                    schwellen::DOKUMENTART,
                    &g.text,
                    bezug,
                    "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen. Das Dokument kommt als Rückfrage.",
                )?;
                return Ok(None);
            }
            Fallback::NichtVerarbeiten => {
                protokoll::nicht_gesendet(
                    h,
                    heute,
                    schwellen::DOKUMENTART,
                    &g.text,
                    bezug,
                    "Nicht gesendet: Das Schwärzen ist nicht sicher gelungen. Das Dokument wurde nur abgelegt.",
                )?;
                return Ok(Some("sonstiges".into()));
            }
            Fallback::Ungeschwaerzt => {}
        }
    }
    let ergebnis = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: schwellen::DOKUMENTART,
            system: &anweisung(),
            text: &als_dokument(&g.text),
            ungeschwaerzt: !g.sicher,
            bezug,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(_) => return Ok(None),
    };
    let Some(e) = pruefen(&ergebnis.json, &ausschnitt, heute) else {
        if !ergebnis.wiederverwendet {
            protokoll::unbrauchbar(
                h,
                ergebnis.auftrag_id,
                "Die Antwort der KI passte nicht zur Frage (unbekannte Art oder Sicherheit fehlt).",
            )?;
        }
        return Ok(None);
    };
    // Einen Kontoauszug, den das Programm selbst nicht lesen konnte, bucht die KI nie allein.
    let entscheidung = if e.art == "kontoauszug" {
        Entscheidung::Fragen
    } else {
        schwellen::entscheiden(h, schwellen::DOKUMENTART, e.sicherheit)?
    };
    let automatisch = entscheidung == Entscheidung::Automatisch;
    schwellen::festhalten(
        h,
        heute,
        &Festhalten {
            aktion: schwellen::DOKUMENTART,
            automatisch,
            sicherheit: e.sicherheit,
            bezug,
            wert: &e.art,
            auftrag_id: Some(ergebnis.auftrag_id),
        },
    )?;
    let mut hinweis = format!(
        "Sicherheit {} % – {}.",
        e.sicherheit,
        if automatisch {
            "automatisch eingeordnet"
        } else {
            "als Rückfrage"
        }
    );
    for einwand in &e.einwaende {
        hinweis.push(' ');
        hinweis.push_str(einwand);
    }
    if !ergebnis.wiederverwendet {
        protokoll::hinweis_setzen(h, ergebnis.auftrag_id, &hinweis)?;
    }
    Ok(automatisch.then_some(e.art))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::macros::date;

    #[test]
    fn betraege_lesen() {
        assert_eq!(betrag_lesen("899,00 €"), Some(89_900));
        assert_eq!(betrag_lesen("1.234,56"), Some(123_456));
        assert_eq!(betrag_lesen("1,234.56"), Some(123_456));
        assert_eq!(betrag_lesen("899"), Some(89_900));
        assert_eq!(betrag_lesen("899.5"), Some(89_950));
        assert_eq!(betrag_lesen("1.234"), Some(123_400));
        assert_eq!(betrag_lesen("EUR"), None);
        assert_eq!(
            betraege_im_text("Sofa 899,00 € am 12.11.2026, Anzahlung 100."),
            vec![89_900, 1_211_202_600, 10_000]
        );
    }

    #[test]
    fn gegenpruefung_senkt_die_sicherheit() {
        let text = "Möbelhaus Beispiel\nRechnung vom 12.11.2026\nSofa 899,00 €";
        let heute = date!(2026 - 11 - 30);
        let gut = pruefen(
            &json!({"art": "rechnung", "sicherheit": 96, "betrag": "899,00", "datum": "2026-11-12"}),
            text,
            heute,
        )
        .unwrap();
        assert_eq!((gut.sicherheit, gut.einwaende.len()), (96, 0));
        // Betrag als Zahl ist auch in Ordnung.
        let zahl = pruefen(
            &json!({"art": "rechnung", "sicherheit": 96, "betrag": 899}),
            text,
            heute,
        );
        assert_eq!(zahl.unwrap().sicherheit, 96);
        let falscher_betrag = pruefen(
            &json!({"art": "rechnung", "sicherheit": 96, "betrag": "989,00", "datum": "2026-11-12"}),
            text,
            heute,
        )
        .unwrap();
        assert_eq!(falscher_betrag.sicherheit, 66);
        let beides_falsch = pruefen(
            &json!({"art": "rechnung", "sicherheit": 96, "betrag": "1,00", "datum": "2031-01-01"}),
            text,
            heute,
        )
        .unwrap();
        assert_eq!(beides_falsch.sicherheit, 46);
        assert_eq!(beides_falsch.einwaende.len(), 2);
    }

    #[test]
    fn ungueltige_antworten_werden_abgelehnt() {
        let heute = date!(2026 - 11 - 30);
        for antwort in [
            json!({"art": "ueberweisung_ausfuehren", "sicherheit": 99}),
            json!({"art": "rechnung"}),
            json!({"art": "rechnung", "sicherheit": "hoch"}),
            json!({"art": "rechnung", "sicherheit": 140}),
            json!({"art": "rechnung", "sicherheit": -3}),
            json!({"sicherheit": 90}),
        ] {
            assert_eq!(pruefen(&antwort, "Text", heute), None, "{antwort}");
        }
    }
}
