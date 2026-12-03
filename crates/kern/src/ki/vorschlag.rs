//! Schritt 6 · R3 · Die KI ergänzt einen Vorschlag aus Buchungen, wenn der Mensch ihn öffnet
//! („Vertrag anlegen …“): Art des Vertrags, Name des Anbieters, eine kurze Bezeichnung, beim Kauf
//! den Gegenstand. Ein Auftrag je Vorschlag; ein zweites Öffnen nimmt das frühere Ergebnis.
//!
//! Die KI rechnet nichts und nennt keine Beträge oder Daten: Rhythmus, Beträge und Fälligkeiten
//! kommen aus den Buchungen ([`crate::vorschlaege::erkennen`]). Ohne KI bleibt die Regel. Es gibt
//! keine Schwelle – gespeichert wird nur, was der Mensch im Formular bestätigt.

use super::protokoll::{self, Auftrag};
use super::schwaerzen::{self, Fallback};
use super::{INHALT_REGEL, als_dokument, sicherheit_lesen};
use crate::datum::Tag;
use crate::vertraege::Art as VertragArt;
use crate::vorschlaege::Ergaenzung;
use crate::vorschlaege::erkennen::{Fund, FundArt};
use crate::{Ergebnis, Haushalt};
use serde_json::Value;

/// Kennung im Protokoll der KI-Aufträge.
pub const KI_AKTION: &str = "vorschlag";

/// Unter dieser Sicherheit übernimmt das Programm nichts aus der Antwort.
const MINDEST_SICHERHEIT: u8 = 50;

fn anweisung() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, aus Kontobuchungen Verträge, Planposten und \
         gekaufte Gegenstände zu erkennen. {INHALT_REGEL} \
         Der Inhalt nennt Gegenseite, Verwendungszweck, Kategorie, Richtung und Wiederkehr einer \
         Zahlung und was gefragt ist. Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"art\": \"vertrag\", \"vertragsart\": \"versicherung\", \"anbieter\": \"…\", \
         \"name\": \"…\", \"gegenstand\": null, \"sicherheit\": 90}}. \
         \"art\" ist \"vertrag\", \"planposten\", \"gegenstand\" oder \"keins\". \
         \"vertragsart\" ist \"kredit\", \"ratenkauf\", \"versicherung\", \"abo\", \"sonstiges\" oder null. \
         \"anbieter\" ist der Name des Anbieters, wie er in der Gegenseite steht (ohne Zusätze wie \
         Zahlungsdienst), oder null. \"name\" ist eine kurze Bezeichnung auf Deutsch, z. B. \
         \"Hausratversicherung\" oder \"Mobilfunkvertrag\", ohne Zahlen, oder null. \
         \"gegenstand\" ist der gekaufte Gegenstand, nur wenn er im Text steht, sonst null. \
         \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl von 0 bis 100. \
         Nenne keine Beträge und keine Daten und rechne nichts aus."
    )
}

fn inhalt(f: &Fund, ziel: FundArt) -> String {
    let wiederkehr = match (f.rhythmus, f.anzahl()) {
        (Some(r), n) if n > 1 => format!("{n} Zahlungen, {}", r.anzeige()),
        (Some(r), _) => format!("eine Zahlung, laut Text {}", r.anzeige()),
        (None, _) => "eine Zahlung".into(),
    };
    format!(
        "GEGENSEITE: {}\nVERWENDUNGSZWECK: {}\nKATEGORIE: {}\nRICHTUNG: {}\nWIEDERKEHR: {}\nLASTSCHRIFT: {}\nGEFRAGT: {}",
        f.gegenpartei,
        f.zweck,
        if f.kategorie_pfad.is_empty() {
            "keine"
        } else {
            &f.kategorie_pfad
        },
        if f.einnahme { "Einnahme" } else { "Ausgabe" },
        wiederkehr,
        if f.mandat.is_empty() && f.glaeubiger.is_empty() {
            "nein"
        } else {
            "ja"
        },
        match ziel {
            FundArt::Vertrag => "Vertrag",
            FundArt::Planposten => "Planposten",
            FundArt::Besitz => "Gegenstand",
            // Umbuchungen fragen die KI nie (Schritt 7 · U): nur der Vollständigkeit halber.
            FundArt::Umbuchung => "Umbuchung",
        }
    )
}

fn kurz(antwort: &Value, feld: &str) -> Option<String> {
    let t: String = antwort
        .get(feld)?
        .as_str()?
        .chars()
        .filter(|c| !c.is_control())
        .take(60)
        .collect();
    let t = t.trim().to_string();
    (!t.is_empty()).then_some(t)
}

/// Liest die Antwort und prüft sie gegen den gesendeten Text: Anbieter und Gegenstand müssen dort
/// stehen, Bezeichnungen dürfen keine Zahlen enthalten. `None` = Antwort unbrauchbar.
pub(crate) fn pruefen(antwort: &Value, gesendet: &str) -> Option<(String, Ergaenzung)> {
    let art = antwort.get("art")?.as_str()?.to_string();
    if !matches!(
        art.as_str(),
        "vertrag" | "planposten" | "gegenstand" | "keins"
    ) {
        return None;
    }
    let sicherheit = antwort.get("sicherheit").and_then(sicherheit_lesen)?;
    if sicherheit < MINDEST_SICHERHEIT {
        return Some((
            art,
            Ergaenzung {
                satz: "Die KI war sich nicht sicher; vorausgefüllt nach den Buchungen.".into(),
                ..Ergaenzung::default()
            },
        ));
    }
    let vertrag_art = antwort
        .get("vertragsart")
        .and_then(Value::as_str)
        .and_then(|a| VertragArt::ALLE.into_iter().find(|x| x.als_text() == a));
    let im_text = |name: &String| super::aktionen::name_im_text(name, gesendet);
    let ohne_zahl = |name: &String| !name.chars().any(|c| c.is_ascii_digit());
    let anbieter = kurz(antwort, "anbieter").filter(im_text);
    let name = kurz(antwort, "name").filter(ohne_zahl);
    let gegenstand = kurz(antwort, "gegenstand").filter(im_text);
    Some((
        art,
        Ergaenzung {
            vertrag_art,
            anbieter,
            name,
            gegenstand,
            satz: String::new(),
        },
    ))
}

fn satz(art: &str, ziel: FundArt, e: &Ergaenzung) -> String {
    let passt = matches!(
        (art, ziel),
        ("vertrag", FundArt::Vertrag)
            | ("planposten", FundArt::Planposten)
            | ("gegenstand", FundArt::Besitz)
    );
    let mut teile = Vec::new();
    if ziel == FundArt::Vertrag
        && let Some(a) = e.vertrag_art
    {
        teile.push(format!("Art „{}“", a.anzeige()));
    }
    if let Some(a) = &e.anbieter {
        teile.push(format!(
            "{} „{a}“",
            if ziel == FundArt::Besitz {
                "Händler"
            } else {
                "Anbieter"
            }
        ));
    }
    if ziel != FundArt::Besitz
        && let Some(n) = &e.name
    {
        teile.push(format!("Name „{n}“"));
    }
    if ziel == FundArt::Besitz
        && let Some(g) = &e.gegenstand
    {
        teile.push(format!("Gegenstand „{g}“"));
    }
    let ergaenzt = if teile.is_empty() {
        "Die KI hatte nichts zu ergänzen.".to_string()
    } else {
        format!("Von der KI ergänzt: {} – bitte prüfen.", teile.join(", "))
    };
    if passt || art == "keins" && ziel == FundArt::Planposten {
        ergaenzt
    } else {
        let meint = match art {
            "vertrag" => "eher einen Vertrag",
            "planposten" => "eher eine regelmäßige Zahlung ohne Vertrag",
            "gegenstand" => "eher einen Kauf",
            _ => "eher nichts davon",
        };
        format!("Die KI sieht hier {meint}. {ergaenzt}")
    }
}

/// Fragt die KI (oder nimmt ihr früheres Ergebnis). `None`: KI aus oder Datei nur zum Ansehen.
pub fn ergaenzen(
    h: &Haushalt,
    heute: Tag,
    aufgabe_id: i64,
    f: &Fund,
    ziel: FundArt,
) -> Ergebnis<Option<Ergaenzung>> {
    if h.ist_nur_lesend() || !protokoll::anbindung(h)?.bereit() {
        return Ok(None);
    }
    let nur = |satz: &str| {
        Ok(Some(Ergaenzung {
            satz: satz.into(),
            ..Ergaenzung::default()
        }))
    };
    let liste = schwaerzen::liste(h)?;
    let g = schwaerzen::schwaerzen(&liste, &inhalt(f, ziel));
    let bezug = Some(("aufgabe", aufgabe_id));
    if !g.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        let grund = "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen.";
        protokoll::nicht_gesendet(h, heute, KI_AKTION, &g.text, bezug, grund)?;
        return nur(
            "Nicht an die KI gesendet (Schwärzen nicht sicher); vorausgefüllt nach den Buchungen.",
        );
    }
    let ergebnis = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            system: &anweisung(),
            text: &als_dokument(&g.text),
            ungeschwaerzt: !g.sicher,
            bezug,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(grund) => {
            return nur(&format!(
                "{} Vorausgefüllt nach den Buchungen.",
                grund.text()
            ));
        }
    };
    let Some((art, mut e)) = pruefen(&ergebnis.json, &g.text) else {
        if !ergebnis.wiederverwendet {
            protokoll::unbrauchbar(
                h,
                ergebnis.auftrag_id,
                "Die Antwort der KI passte nicht zur Frage.",
            )?;
        }
        return nur("Die Antwort der KI war unbrauchbar; vorausgefüllt nach den Buchungen.");
    };
    // Platzhalter aus dem Schwärzen wieder durch die echten Namen ersetzen.
    for feld in [&mut e.anbieter, &mut e.name, &mut e.gegenstand] {
        if let Some(t) = feld.as_mut() {
            *t = liste.zurueck(t);
        }
    }
    if e.satz.is_empty() {
        e.satz = satz(&art, ziel, &e);
    }
    if !ergebnis.wiederverwendet {
        protokoll::hinweis_setzen(h, ergebnis.auftrag_id, "Vorschlag ergänzt (Art und Namen).")?;
    }
    Ok(Some(e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &str = "GEGENSEITE: Versicherung Muster AG\nVERWENDUNGSZWECK: Beiträge 10/2026\nKATEGORIE: Versicherungen";

    #[test]
    fn anbieter_nur_aus_dem_text_name_ohne_zahlen() {
        let (art, e) = pruefen(
            &json!({"art": "vertrag", "vertragsart": "versicherung", "anbieter": "Versicherung Muster AG",
                    "name": "Hausratversicherung", "gegenstand": null, "sicherheit": 92}),
            TEXT,
        )
        .unwrap();
        assert_eq!(art, "vertrag");
        assert_eq!(e.vertrag_art, Some(VertragArt::Versicherung));
        assert_eq!(e.anbieter.as_deref(), Some("Versicherung Muster AG"));
        assert_eq!(e.name.as_deref(), Some("Hausratversicherung"));
        // Erfundener Anbieter und ein Name mit Betrag fallen weg.
        let (_, e) = pruefen(
            &json!({"art": "vertrag", "vertragsart": "abo", "anbieter": "Ganz Andere GmbH",
                    "name": "Abo 18,64 €", "sicherheit": 90}),
            TEXT,
        )
        .unwrap();
        assert_eq!(e.anbieter, None);
        assert_eq!(e.name, None);
        assert!(pruefen(&json!({"art": "vielleicht", "sicherheit": 90}), TEXT).is_none());
        assert!(pruefen(&json!({"art": "vertrag"}), TEXT).is_none());
    }
}
