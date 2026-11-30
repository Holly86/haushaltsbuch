//! Schreiben zu Verträgen und Wächter-Hinweisen: Widerspruch, Rückforderung, Kündigung.
//!
//! Alle Fakten (Datum, Betrag, Mandat, Vertragsnummer) kommen aus den Daten; gebaut wird mit dem
//! gemeinsamen Baustein [`crate::schreiben::entwerfen`]. Verschickt wird nichts.

use super::fristen;
use super::{Status, Vertrag};
use crate::datum::{self, Tag};
use crate::schreiben::{self, Schreiben};
use crate::waechter::{Hinweis, HinweisArt, mehrkosten_text};
use crate::{Ergebnis, Haushalt};
use rusqlite::{OptionalExtension, params};

/// Was ein Brief über die Buchung wissen muss.
struct Fakten {
    konto: String,
    iban: String,
    mandat: String,
    glaeubiger: String,
    zweck: String,
}

fn fakten(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Fakten> {
    let zeile = h
        .conn
        .query_row(
            "SELECT k.name, COALESCE(k.iban, ''), COALESCE(u.mandatsreferenz, ''),
                    COALESCE(u.glaeubiger_id, ''), u.verwendungszweck
             FROM umsatz u JOIN konto k ON k.id = u.konto_id WHERE u.id = ?1",
            params![umsatz_id],
            |r| {
                Ok(Fakten {
                    konto: r.get(0)?,
                    iban: r.get(1)?,
                    mandat: r.get(2)?,
                    glaeubiger: r.get(3)?,
                    zweck: r.get(4)?,
                })
            },
        )
        .optional()?;
    Ok(zeile.unwrap_or(Fakten {
        konto: String::new(),
        iban: String::new(),
        mandat: String::new(),
        glaeubiger: String::new(),
        zweck: String::new(),
    }))
}

/// „Empfänger\nAnschrift“ aus dem Vertrag; ohne Anschrift nur der Name mit Platzhalter.
fn empfaenger(name: &str, anschrift: &str) -> Option<String> {
    let name = name.trim();
    let anschrift = anschrift.trim();
    match (name.is_empty(), anschrift.is_empty()) {
        (true, true) => None,
        (false, true) => Some(format!("{name}\n[Anschrift des Empfängers]")),
        (true, false) => Some(anschrift.to_string()),
        (false, false) if anschrift.starts_with(name) => Some(anschrift.to_string()),
        (false, false) => Some(format!("{name}\n{anschrift}")),
    }
}

/// Zeilen „Mandatsreferenz: …“, „Gläubiger-ID: …“, „Mein Konto: …“ – nur was bekannt ist.
fn angaben(f: &Fakten, referenz: &str) -> String {
    let mut zeilen = Vec::new();
    if !referenz.trim().is_empty() {
        zeilen.push(format!("Vertrags- oder Kundennummer: {}", referenz.trim()));
    }
    if !f.mandat.is_empty() {
        zeilen.push(format!("Mandatsreferenz: {}", f.mandat));
    }
    if !f.glaeubiger.is_empty() {
        zeilen.push(format!("Gläubiger-ID: {}", f.glaeubiger));
    }
    if !f.zweck.trim().is_empty() {
        zeilen.push(format!("Verwendungszweck: {}", f.zweck.trim()));
    }
    if !f.iban.trim().is_empty() {
        zeilen.push(format!("Mein Konto: {}", f.iban.trim()));
    } else if !f.konto.is_empty() {
        zeilen.push("Mein Konto: [Ihre IBAN]".to_string());
    }
    zeilen.join("\n")
}

/// Entwurf zu einem Hinweis des Wächters.
pub fn zum_hinweis(h: &Haushalt, w: &Hinweis, heute: Tag) -> Ergebnis<Schreiben> {
    let f = fakten(h, w.umsatz_id)?;
    let vertrag = match w.vertrag_id {
        Some(id) => super::laden(h, id).ok(),
        None => None,
    };
    let (name, anschrift, referenz) = match &vertrag {
        Some(v) => (
            if v.anbieter.is_empty() {
                w.gegenpartei.clone()
            } else {
                v.anbieter.clone()
            },
            v.anbieter_anschrift.clone(),
            v.referenz.clone(),
        ),
        None => (w.gegenpartei.clone(), String::new(), String::new()),
    };
    let an = empfaenger(&name, &anschrift);
    let tag = datum::anzeigen(w.datum);
    let betrag = w.betrag.anzeigen();
    let rueckgabe = w
        .frist
        .map(|t| {
            format!(
                "Die Lastschrift lässt sich unabhängig von diesem Schreiben bis {} bei der eigenen Bank zurückgeben (acht Wochen ab Belastung).",
                datum::anzeigen(t)
            )
        })
        .unwrap_or_default();
    Ok(match w.art {
        HinweisArt::NeueLastschrift => schreiben::entwerfen(
            "Widerspruch Lastschrift",
            an.as_deref(),
            &format!("Widerspruch gegen die Lastschrift vom {tag} über {betrag}"),
            &format!(
                "am {tag} haben Sie {betrag} von meinem Konto eingezogen.\n\n{}\n\n\
                 Mir ist kein Vertrag und kein Lastschriftmandat bekannt, auf das sich dieser Einzug stützt. \
                 Ich widerspreche der Lastschrift. Bitte teilen Sie mir innerhalb von 14 Tagen mit, auf welcher \
                 Grundlage Sie abgebucht haben, und senden Sie mir eine Kopie des Mandats. \
                 Andernfalls erstatten Sie mir bitte den Betrag auf das genannte Konto.\n\n\
                 Bis zur Klärung widerrufe ich vorsorglich ein etwa erteiltes Lastschriftmandat.",
                angaben(&f, &referenz)
            ),
            &format!(
                "Bitte prüfen, Platzhalter in [eckigen Klammern] ausfüllen und selbst versenden. {rueckgabe}"
            ),
            heute,
        ),
        HinweisArt::Doppelt => {
            let andere: Option<String> = match w.vergleich_id {
                Some(id) => h
                    .conn
                    .query_row("SELECT datum FROM umsatz WHERE id = ?1", params![id], |r| {
                        r.get(0)
                    })
                    .optional()?,
                None => None,
            };
            let andere = andere
                .as_deref()
                .and_then(datum::lesen)
                .map(datum::anzeigen)
                .unwrap_or_else(|| tag.clone());
            let wann = if andere == tag {
                format!("am {tag} zweimal")
            } else {
                format!("am {andere} und am {tag} jeweils")
            };
            schreiben::entwerfen(
                "Doppelte Abbuchung",
                an.as_deref(),
                &format!("Doppelte Abbuchung über {betrag} – Bitte um Erstattung"),
                &format!(
                    "Sie haben {wann} {betrag} von meinem Konto eingezogen.\n\n{}\n\n\
                     Geschuldet war der Betrag nur einmal. Bitte erstatten Sie mir die doppelte Abbuchung \
                     von {betrag} innerhalb von 14 Tagen auf das genannte Konto. \
                     Andernfalls gebe ich die Lastschrift über meine Bank zurück.",
                    angaben(&f, &referenz)
                ),
                &format!(
                    "Bitte prüfen, Platzhalter in [eckigen Klammern] ausfüllen und selbst versenden. {rueckgabe}"
                ),
                heute,
            )
        }
        HinweisArt::Preis => {
            let alt = w.alt.unwrap_or_default();
            let neu = w.neu.unwrap_or(w.betrag);
            schreiben::entwerfen(
                "Widerspruch Preiserhöhung",
                an.as_deref(),
                &format!("Widerspruch gegen die Preiserhöhung ab {tag}"),
                &format!(
                    "seit dem {tag} buchen Sie {} statt bisher {} ab ({}).\n\n{}\n\n\
                     Einer Preiserhöhung habe ich nicht zugestimmt; eine Mitteilung darüber liegt mir nicht vor. \
                     Ich widerspreche der Erhöhung und bitte Sie, weiter den vereinbarten Betrag von {} abzubuchen \
                     und mir den zu viel eingezogenen Betrag zu erstatten.\n\n\
                     Sollten Sie an der Erhöhung festhalten, kündige ich den Vertrag hilfsweise außerordentlich \
                     zum Zeitpunkt, an dem die Erhöhung wirksam wird, ersatzweise zum nächstmöglichen Termin. \
                     Bitte bestätigen Sie mir das schriftlich.",
                    neu.anzeigen(),
                    alt.anzeigen(),
                    mehrkosten_text(neu - alt, w.abstand_monate.unwrap_or(0)),
                    angaben(&f, &referenz),
                    alt.anzeigen()
                ),
                "Bitte prüfen, ob eine Preiserhöhung angekündigt wurde und ob ein Sonderkündigungsrecht besteht. Platzhalter in [eckigen Klammern] ausfüllen und selbst versenden. Das ist keine Rechtsberatung.",
                heute,
            )
        }
    })
}

/// Entwurf einer Kündigung zum nächstmöglichen Termin.
pub fn kuendigung(h: &Haushalt, v: &Vertrag, heute: Tag) -> Ergebnis<Schreiben> {
    let iban: String = h
        .conn
        .query_row(
            "SELECT COALESCE(iban, '') FROM konto WHERE id = ?1",
            params![v.konto_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default();
    let naechste = fristen::naechste_kuendigung(v, heute).filter(|_| v.status == Status::Laeuft);
    let zum = match naechste {
        Some((_, ablauf, _)) => format!(
            "zum {}, hilfsweise zum nächstmöglichen Termin",
            datum::anzeigen(ablauf)
        ),
        None => "zum nächstmöglichen Termin".to_string(),
    };
    let mut zeilen = vec![format!("Vertrag: {}", v.name)];
    if !v.referenz.is_empty() {
        zeilen.push(format!("Vertrags- oder Kundennummer: {}", v.referenz));
    }
    if !v.mandatsreferenz.is_empty() {
        zeilen.push(format!("Mandatsreferenz: {}", v.mandatsreferenz));
    }
    let hinweis = match naechste {
        Some((bis, _, _)) => format!(
            "Die Kündigung muss bis {} beim Anbieter sein. Bitte prüfen, Platzhalter in [eckigen Klammern] ausfüllen und selbst versenden – am besten so, dass der Zugang belegbar ist.",
            datum::anzeigen(bis)
        ),
        None => "Kündigungsfrist und Laufzeit sind beim Vertrag nicht eingetragen – bitte im Vertrag nachsehen. Platzhalter in [eckigen Klammern] ausfüllen und selbst versenden.".to_string(),
    };
    Ok(schreiben::entwerfen(
        &format!("Kündigung {}", v.name),
        empfaenger(&v.anbieter, &v.anbieter_anschrift).as_deref(),
        &format!("Kündigung – {}", v.name),
        &format!(
            "hiermit kündige ich den folgenden Vertrag {zum}:\n\n{}\n\n\
             Zugleich widerrufe ich das Lastschriftmandat zum Vertragsende{}. \
             Bitte bestätigen Sie mir die Kündigung und das Datum des Vertragsendes schriftlich.",
            zeilen.join("\n"),
            if iban.trim().is_empty() {
                String::new()
            } else {
                format!(" (Konto {})", iban.trim())
            }
        ),
        &hinweis,
        heute,
    ))
}
