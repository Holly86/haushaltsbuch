//! T3 · Kontoauszug per KI lesen, wenn die lokale Erkennung keinen Auszug findet.
//!
//! Die KI liefert Kopf, Salden und Umsätze als JSON. Das Programm prüft streng: Jeder Betrag und
//! jedes Datum muss wörtlich im Auszug stehen (die KI rechnet nichts). Danach entscheidet die
//! **Saldenprobe** (alter Stand + Umsätze = neuer Stand):
//! - stimmt sie und erlaubt die Schwelle „automatisch“, gilt der Auszug als gelesen;
//! - stimmt sie und die Schwelle sagt „fragen“ (Standard), kommt eine Rückfrage mit fertigem Vorschlag;
//! - stimmt sie nicht, bekommt der Eingang den Auszug und stellt seine gewohnte Rückfrage
//!   „Saldenprobe stimmt nicht“ – gebucht wird dann nur, wenn ein Mensch es will.
//!
//! Einhängepunkt im Eingang (`eingang.rs`, Funktion `lesen`, die Zweige `_ if als_auszug =>`
//! mit `Gelesen::NichtLesbar`): [`lesen`] aufrufen; bei `gelesen = Some(..)` daraus
//! `Gelesen::Auszuege { art: HerkunftArt::Auszug, format: FORMAT, kennung: KENNUNG, .. }` machen,
//! sonst den Satz an den bisherigen Text hängen.

use super::aktionen::{self, entscheiden_und_festhalten, vorschlag, vorschlag_speichern};
use super::dokumentart::{betraege_im_text, betrag_aus_antwort, datum_im_text};
use super::schwellen::KONTOAUSZUG;
use super::{INHALT_REGEL, schwaerzen, sicherheit_lesen};
use crate::aufgaben::{self, Antwort, Bezug, NeueAufgabe};
use crate::auszug::{Auszug, AuszugUmsatz, KontoHinweis};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Haushalt};
use serde_json::{Value, json};

/// Ein Auszug ist länger als ein Beleg: so viele Zeichen gehen höchstens an die KI.
pub const HOECHSTENS_ZEICHEN: usize = 20_000;
/// So heißt die Herkunft im Eingang.
pub const FORMAT: &str = "Kontoauszug (von der KI gelesen)";
pub const KENNUNG: &str = "ki";
/// Art der Rückfrage „Von der KI gelesenen Auszug buchen?“.
pub const ART_AUSZUG: &str = "ki.auszug";

/// Ergebnis für den Eingang.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuszugKi {
    /// Der gelesene Auszug mit den IBANs aus dem Kopf – nur, wenn er gebucht werden darf
    /// (Saldenprobe stimmt und automatisch/bestätigt) oder der Eingang die Saldenprobe fragen soll.
    pub gelesen: Option<(Auszug, Vec<String>)>,
    /// Satz für den Eingang, warum (noch) nicht gebucht wird. `None` = nichts zu sagen (KI aus).
    pub satz: Option<String>,
}

fn anweisung() -> String {
    format!(
        "Du liest einen Kontoauszug einer Bank für ein privates Haushaltsbuch. {INHALT_REGEL} \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"iban\": \"…\", \"von\": \"JJJJ-MM-TT\", \"bis\": \"JJJJ-MM-TT\", \"anfangssaldo\": \"…\", \
         \"endsaldo\": \"…\", \"umsaetze\": [{{\"datum\": \"JJJJ-MM-TT\", \"betrag\": \"…\", \
         \"gegenseite\": \"…\", \"zweck\": \"…\"}}], \"sicherheit\": 0}}. \
         \"iban\" ist die IBAN des Kontos aus dem Kopf (Platzhalter wie [IBAN 1] unverändert), sonst null. \
         Beträge genau so, wie sie im Text stehen; Abbuchungen und Lastschriften mit Minus davor. \
         Salden sind der alte und der neue Kontostand laut Auszug (negativ mit Minus). \
         Jeder Umsatz genau einmal, in der Reihenfolge des Auszugs. Rechne nichts aus, ergänze nichts. \
         \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl."
    )
}

/// Betrag mit Vorzeichen aus der Antwort – nur, wenn der Betrag (ohne Vorzeichen) im Text steht.
fn betrag(wert: Option<&Value>, im_text: &[i64]) -> Option<Cent> {
    let wert = wert?;
    let cent = betrag_aus_antwort(wert)?;
    if !im_text.contains(&cent) {
        return None;
    }
    let negativ = match wert {
        Value::String(s) => {
            let s = s.trim();
            s.starts_with(['-', '−']) || s.ends_with(['-', '−'])
        }
        Value::Number(n) => n.to_string().starts_with('-'),
        _ => false,
    };
    Some(if negativ {
        Cent::new(-cent)
    } else {
        Cent::new(cent)
    })
}

fn tag(wert: Option<&Value>, text: &str) -> Option<Tag> {
    let t = wert?.as_str().and_then(datum::lesen)?;
    datum_im_text(text, t).then_some(t)
}

fn kurz(wert: Option<&Value>, liste: &schwaerzen::Liste) -> String {
    let t: String = wert
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect();
    liste.zurueck(t.trim())
}

/// Prüft die Antwort gegen den Text. `Err` = Satz, warum sie nicht taugt.
pub(crate) fn pruefen(
    antwort: &Value,
    text: &str,
    liste: &schwaerzen::Liste,
) -> Result<(Auszug, Vec<String>, u8), &'static str> {
    let sicherheit = antwort
        .get("sicherheit")
        .and_then(sicherheit_lesen)
        .ok_or("Die Antwort der KI war unvollständig.")?;
    let im_text = betraege_im_text(text);
    let roh = antwort
        .get("umsaetze")
        .and_then(Value::as_array)
        .ok_or("Die Antwort der KI enthielt keine Umsätze.")?;
    if roh.is_empty() {
        return Err("Die KI hat keine Umsätze gefunden.");
    }
    let mut umsaetze = Vec::new();
    for u in roh {
        let (Some(d), Some(b)) = (tag(u.get("datum"), text), betrag(u.get("betrag"), &im_text))
        else {
            return Err(
                "Die Antwort der KI enthielt Beträge oder Daten, die nicht im Auszug stehen.",
            );
        };
        umsaetze.push(AuszugUmsatz {
            datum: d,
            wertstellung: None,
            betrag: b,
            gegenpartei: kurz(u.get("gegenseite"), liste),
            verwendungszweck: kurz(u.get("zweck"), liste),
            mandatsreferenz: None,
            glaeubiger_id: None,
            gegen_iban: None,
            vorgemerkt: false,
        });
    }
    let genannt = |feld: &str| antwort.get(feld).is_some_and(|w| !w.is_null());
    let anfang = betrag(antwort.get("anfangssaldo"), &im_text);
    let ende = betrag(antwort.get("endsaldo"), &im_text);
    if (genannt("anfangssaldo") && anfang.is_none()) || (genannt("endsaldo") && ende.is_none()) {
        return Err("Die Antwort der KI enthielt Salden, die nicht im Auszug stehen.");
    }
    let letzter = umsaetze.iter().map(|u| u.datum).max().expect("nicht leer");
    let erster = umsaetze.iter().map(|u| u.datum).min().expect("nicht leer");
    let bis = tag(antwort.get("bis"), text)
        .filter(|b| *b >= letzter)
        .unwrap_or(letzter);
    let von = tag(antwort.get("von"), text)
        .filter(|v| *v <= erster)
        .or(Some(erster));
    let iban = antwort
        .get("iban")
        .and_then(Value::as_str)
        .map(|i| crate::auszug::iban_normal(&liste.zurueck(i)))
        .filter(|i| i.len() >= 15 && i.chars().take(2).all(|c| c.is_ascii_uppercase()));
    let ibans: Vec<String> = iban.iter().cloned().collect();
    Ok((
        Auszug {
            konto: KontoHinweis {
                iban,
                sonstiges: None,
            },
            von,
            bis,
            anfangssaldo: anfang,
            endsaldo: ende,
            waehrung: "EUR".into(),
            umsaetze,
        },
        ibans,
        sicherheit,
    ))
}

/// Alter Stand + Umsätze = neuer Stand? `None` = Salden fehlen.
pub fn saldenprobe(a: &Auszug) -> Option<bool> {
    let (anfang, ende) = (a.anfangssaldo?, a.endsaldo?);
    Some(anfang + a.umsaetze.iter().map(|u| u.betrag).sum::<Cent>() == ende)
}

fn aus_vorschlag(daten: &Value) -> Option<(Auszug, Vec<String>)> {
    let auszug: Auszug = serde_json::from_value(daten.get("auszug")?.clone()).ok()?;
    let ibans: Vec<String> = serde_json::from_value(daten.get("ibans")?.clone()).ok()?;
    Some((auszug, ibans))
}

fn zeitraum(a: &Auszug) -> String {
    match a.von {
        Some(v) => format!("vom {} bis {}", datum::anzeigen(v), datum::anzeigen(a.bis)),
        None => format!("bis {}", datum::anzeigen(a.bis)),
    }
}

/// Liest einen Kontoauszug mit der KI (siehe Moduldoku). Mehrfach aufrufbar: Ein Auszug wird je
/// Dokument nur einmal gefragt und bezahlt; danach gilt der gemerkte Vorschlag.
pub fn lesen(h: &Haushalt, dokument_id: i64, text: &str) -> Ergebnis<AuszugKi> {
    if let Some(v) = vorschlag(h, KONTOAUSZUG, "dokument", dokument_id)? {
        return Ok(match v.status.as_str() {
            "automatisch" | "angenommen" | "uebergeben" => AuszugKi {
                gelesen: aus_vorschlag(&v.daten),
                satz: None,
            },
            "offen" => AuszugKi {
                gelesen: None,
                satz: Some(
                    "Die KI hat den Auszug gelesen; die Saldenprobe stimmt. Ob gebucht wird, steht als Rückfrage in „Zu erledigen“."
                        .into(),
                ),
            },
            _ => AuszugKi {
                gelesen: None,
                satz: Some(
                    "Den von der KI gelesenen Auszug wollten Sie nicht buchen. Es wurde nichts gebucht."
                        .into(),
                ),
            },
        });
    }
    if text.trim().is_empty() || !aktionen::bereit(h, KONTOAUSZUG)? {
        return Ok(AuszugKi::default());
    }
    let heute = crate::plan::heute(h);
    let e = match aktionen::senden_mit_grenze(
        h,
        heute,
        KONTOAUSZUG,
        &anweisung(),
        text,
        Some(("dokument", dokument_id)),
        HOECHSTENS_ZEICHEN,
    )? {
        Ok(e) => e,
        Err(satz) => {
            return Ok(AuszugKi {
                gelesen: None,
                satz,
            });
        }
    };
    let liste = schwaerzen::liste(h)?;
    let ausschnitt: String = text.chars().take(HOECHSTENS_ZEICHEN).collect();
    let (auszug, ibans, sicherheit) = match pruefen(&e.json, &ausschnitt, &liste) {
        Ok(g) => g,
        Err(satz) => {
            aktionen::unbrauchbar(h, &e)?;
            return Ok(AuszugKi {
                gelesen: None,
                satz: Some(format!("{satz} Es wurde nichts gebucht.")),
            });
        }
    };
    let bezug = ("dokument", dokument_id);
    let daten = json!({"auszug": auszug, "ibans": ibans});
    let n = auszug.umsaetze.len();
    let umsaetze = aktionen::mehrzahl(n, "Umsatz", "Umsätze");
    if saldenprobe(&auszug) != Some(true) {
        // Der Eingang fragt „Saldenprobe stimmt nicht – trotzdem buchen?“.
        entscheiden_und_festhalten(h, heute, KONTOAUSZUG, 0, bezug, "gelesen", e.auftrag_id)?;
        vorschlag_speichern(
            h,
            heute,
            KONTOAUSZUG,
            bezug,
            &daten,
            sicherheit,
            "uebergeben",
            Some(e.auftrag_id),
        )?;
        aktionen::vermerken(
            h,
            &e,
            &format!("{umsaetze} gelesen – Saldenprobe stimmt nicht, Rückfrage im Eingang."),
        )?;
        return Ok(AuszugKi {
            gelesen: Some((auszug, ibans)),
            satz: None,
        });
    }
    let automatisch = entscheiden_und_festhalten(
        h,
        heute,
        KONTOAUSZUG,
        sicherheit,
        bezug,
        "gelesen",
        e.auftrag_id,
    )?;
    if automatisch {
        vorschlag_speichern(
            h,
            heute,
            KONTOAUSZUG,
            bezug,
            &daten,
            sicherheit,
            "automatisch",
            Some(e.auftrag_id),
        )?;
        aktionen::vermerken(
            h,
            &e,
            &format!("{umsaetze} gelesen, Saldenprobe stimmt – automatisch gebucht."),
        )?;
        return Ok(AuszugKi {
            gelesen: Some((auszug, ibans)),
            satz: None,
        });
    }
    vorschlag_speichern(
        h,
        heute,
        KONTOAUSZUG,
        bezug,
        &daten,
        sicherheit,
        "offen",
        Some(e.auftrag_id),
    )?;
    let name: String = h
        .conn
        .query_row(
            "SELECT dateiname FROM dokument WHERE id = ?1",
            rusqlite::params![dokument_id],
            |r| r.get(0),
        )
        .unwrap_or_default();
    let anfang = auszug.anfangssaldo.unwrap_or(Cent::NULL);
    let ende = auszug.endsaldo.unwrap_or(Cent::NULL);
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &format!("ki:auszug:{dokument_id}"),
            art: ART_AUSZUG,
            titel: &format!("Kontoauszug buchen? {name}"),
            text: &format!(
                "Die lokale Erkennung fand keinen Auszug; die KI hat {umsaetze} {} gelesen (Sicherheit {sicherheit} %). Die Saldenprobe stimmt: alter Stand {} und die Umsätze ergeben den neuen Stand {}. Beträge und Daten stehen so im Auszug. Es wurde noch nichts gebucht.",
                zeitraum(&auszug),
                anfang.anzeigen(),
                ende.anzeigen()
            ),
            wichtig: false,
            faellig: None,
            bezug: Some(Bezug {
                art: "dokument".into(),
                id: dokument_id,
            }),
            antworten: vec![
                Antwort {
                    kennung: "buchen".into(),
                    text: "Buchen".into(),
                },
                Antwort {
                    kennung: "nein".into(),
                    text: "Nicht buchen".into(),
                },
            ],
        },
        false,
    )?;
    aktionen::vermerken(
        h,
        &e,
        &format!("{umsaetze} gelesen, Saldenprobe stimmt – als Rückfrage."),
    )?;
    Ok(AuszugKi {
        gelesen: None,
        satz: Some(
            "Die KI hat den Auszug gelesen; die Saldenprobe stimmt. Ob gebucht wird, steht als Rückfrage in „Zu erledigen“."
                .into(),
        ),
    })
}

/// Antwort auf „Kontoauszug buchen?“: Danach legt der Eingang das Dokument neu ab (bucht oder nicht).
pub(crate) fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &aufgaben::Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    if aufgabe.art != ART_AUSZUG {
        return Ok(());
    }
    let Some(b) = aufgabe.bezug.as_ref().filter(|b| b.art == "dokument") else {
        return Ok(());
    };
    if vorschlag(h, KONTOAUSZUG, "dokument", b.id)?.is_none() {
        return Ok(());
    }
    if antwort == Some("buchen") {
        aktionen::vorschlag_status(h, KONTOAUSZUG, ("dokument", b.id), "angenommen")?;
    } else {
        aktionen::vorschlag_status(h, KONTOAUSZUG, ("dokument", b.id), "abgelehnt")?;
        super::schwellen::korrektur_melden(h, KONTOAUSZUG, "dokument", b.id)?;
    }
    crate::eingang::erneut_versuchen(h, b.id)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Beispielbank · Kontoauszug 11/2026 · IBAN [IBAN 1]\n\
        Alter Kontostand 1.000,00\n\
        03.11.2026 Stadtwerke Beispiel Abschlag -85,00\n\
        15.11.2026 Arbeitgeber Beispiel Gehalt 2.400,00\n\
        Neuer Kontostand 3.315,00";

    #[test]
    fn nur_was_im_text_steht_und_die_saldenprobe_entscheidet() {
        let liste =
            schwaerzen::Liste::aus(&["DE00 2505 0180 0000 1111 01".to_string()], &[], "", "");
        let antwort = json!({
            "iban": "[IBAN 1]", "anfangssaldo": "1.000,00", "endsaldo": "3.315,00",
            "umsaetze": [
                {"datum": "2026-11-03", "betrag": "-85,00", "gegenseite": "Stadtwerke Beispiel", "zweck": "Abschlag"},
                {"datum": "2026-11-15", "betrag": "2.400,00", "gegenseite": "Arbeitgeber Beispiel", "zweck": "Gehalt"}
            ],
            "sicherheit": 95
        });
        let (a, ibans, s) = pruefen(&antwort, TEXT, &liste).unwrap();
        assert_eq!(s, 95);
        assert_eq!(ibans, vec!["DE00250501800000111101".to_string()]);
        assert_eq!(a.umsaetze[0].betrag, Cent::new(-8_500));
        assert_eq!(saldenprobe(&a), Some(true));
        // Ein erfundener Betrag: die Antwort taugt nicht.
        let mut falsch = antwort.clone();
        falsch["umsaetze"][0]["betrag"] = json!("-86,00");
        assert!(pruefen(&falsch, TEXT, &liste).is_err());
        // Ein Umsatz fehlt: gelesen, aber die Saldenprobe stimmt nicht.
        let mut kurz = antwort.clone();
        kurz["umsaetze"].as_array_mut().unwrap().pop();
        let (a, _, _) = pruefen(&kurz, TEXT, &liste).unwrap();
        assert_eq!(saldenprobe(&a), Some(false));
    }
}
