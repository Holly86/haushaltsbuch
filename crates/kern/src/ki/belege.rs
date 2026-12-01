//! KI-Aktionen rund um Belege (S5): Kauf und Fristen anlegen, Garantieschein zuordnen, Zahlung mit
//! Beleg verknüpfen, Bargeld-Ausgabe erfassen. Sie springen nur ein, wo das Programm selbst nicht
//! weiterkommt (Rückfrage von Besitz offen, Händlername der Zahlung weicht ab …). Was angelegt
//! wird, legt immer `besitz` bzw. das Buchen an – die KI liefert nur geprüfte Angaben aus dem Text.

use super::aktionen::{
    self, ABZUG_ANGABE, ABZUG_BETRAG, antwort, aufgabe_offen, betrag_im_text, datum_aus_text,
    entscheiden_und_festhalten, genannt, ja_nein, kennung, kurztext, name_im_text, vermerken,
    vorschlag, vorschlag_speichern, vorschlag_status,
};
use super::schwellen::{self, BARGELD, GARANTIESCHEIN, KAUF_ANLEGEN, ZAHLUNG_VERKNUEPFEN};
use super::{INHALT_REGEL, sicherheit_lesen};
use crate::aufgaben::{self, Aufgabe, Bezug, NeueAufgabe};
use crate::besitz::{self, NeuerKauf, lesen as beleg_lesen};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::kategorien::{self, Herkunft};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};

pub const ART_KAUF: &str = "ki.kauf";
pub const ART_ZAHLUNG: &str = "ki.zahlung";
pub const ART_BARGELD: &str = "ki.bargeld";

fn bezug(art: &str, id: i64) -> Option<Bezug> {
    Some(Bezug {
        art: art.into(),
        id,
    })
}

fn eingegangen_am(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<Tag>> {
    let zeit: Option<String> = h
        .conn
        .query_row(
            "SELECT eingegangen FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(zeit.and_then(|z| datum::lesen(z.get(..10).unwrap_or_default())))
}

fn dokument_art(h: &Haushalt, dokument_id: i64) -> Ergebnis<Option<String>> {
    Ok(h.conn
        .query_row(
            "SELECT art FROM dokument WHERE id = ?1",
            params![dokument_id],
            |r| r.get(0),
        )
        .optional()?)
}

// ───────────────────────── Kauf und Fristen anlegen ─────────────────────────

fn anweisung_kauf() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, aus einem Kassenbon oder einer Rechnung einen gekauften \
         Gegenstand zu erfassen (für Garantie- und Rückgabefristen). {INHALT_REGEL} \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"ist_kauf\": true, \"gegenstand\": \"…\", \"haendler\": \"…\", \"datum\": \"JJJJ-MM-TT\", \
         \"betrag\": \"…\", \"sicherheit\": 0}}. \
         \"ist_kauf\" ist false bei Dienstleistungen, Abos und Verbrauchsgütern. \
         \"gegenstand\" ist eine kurze Bezeichnung des wichtigsten Gegenstands, \"haendler\" der Name \
         des Verkäufers so, wie er im Text steht. \"betrag\" ist der Gesamtbetrag genau so, wie er im \
         Text steht, \"datum\" das Kaufdatum. Unbekanntes ist null. \"sicherheit\" ist deine Sicherheit \
         in Prozent als ganze Zahl. Rechne nichts aus und erfinde nichts."
    )
}

/// Liest die Antwort und prüft sie gegen den Text. Gibt (Vorschlag als JSON, Sicherheit) zurück.
pub(crate) fn kauf_pruefen(antwort: &Value, text: &str, heute: Tag) -> Option<(Value, u8, bool)> {
    let ist_kauf = ja_nein(antwort, "ist_kauf")?;
    let mut sicherheit = sicherheit_lesen(antwort.get("sicherheit")?)?;
    if !ist_kauf {
        return Some((json!({"ist_kauf": false}), sicherheit, false));
    }
    let gegenstand = kurztext(antwort, "gegenstand", 80)?;
    let preis = betrag_im_text(antwort, "betrag", text);
    if preis.is_none() {
        sicherheit = sicherheit.saturating_sub(ABZUG_BETRAG);
    }
    let tag = datum_aus_text(antwort, "datum", text, heute);
    if tag.is_none() && genannt(antwort, "datum") {
        sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
    }
    let haendler = kurztext(antwort, "haendler", 80).filter(|n| name_im_text(n, text));
    if haendler.is_none() {
        sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
    }
    Some((
        json!({
            "ist_kauf": true,
            "name": gegenstand,
            "haendler": haendler,
            "datum": tag.map(datum::iso),
            "preis": preis.map(Cent::als_cent),
        }),
        sicherheit,
        true,
    ))
}

fn kauf_aus_vorschlag(h: &Haushalt, dokument_id: i64, daten: &Value) -> Ergebnis<NeuerKauf> {
    let text = besitz::dokument_text(h, dokument_id)?;
    let g = beleg_lesen::lesen(&text);
    let kaufdatum = match daten
        .get("datum")
        .and_then(Value::as_str)
        .and_then(datum::lesen)
    {
        Some(t) => Some(t),
        None => eingegangen_am(h, dokument_id)?,
    };
    Ok(NeuerKauf {
        name: daten["name"].as_str().unwrap_or_default().to_string(),
        haendler: daten["haendler"].as_str().unwrap_or_default().to_string(),
        kaufdatum,
        lieferdatum: g.lieferdatum.filter(|l| kaufdatum.is_none_or(|d| *l >= d)),
        preis: daten["preis"].as_i64().map(Cent::new),
        online: g.online,
        betrieb: false,
        seriennummer: g.seriennummer.clone().unwrap_or_default(),
        garantie_monate: g.garantie_monate,
        notiz: "Angaben von der KI aus dem Beleg gelesen.".into(),
        positionen: g.positionen.clone(),
        zahlung: Some(if g.bar { "bar" } else { "wartet" }.into()),
    })
}

fn kauf_anlegen_aus(
    h: &Haushalt,
    dokument_id: i64,
    daten: &Value,
    quelle: Quelle,
) -> Ergebnis<i64> {
    let neu = kauf_aus_vorschlag(h, dokument_id, daten)?;
    let schritt = h.schritt()?;
    let id = besitz::kauf_anlegen(h, &neu, quelle)?;
    besitz::beleg_verknuepfen(h, id, dokument_id)?;
    schritt.commit()?;
    Ok(id)
}

/// Kauf und Fristen anlegen: springt ein, wenn Besitz zu einem Beleg nachfragt
/// (Rückfrage `besitz:kauf:<dokument>` offen). Mehrfach aufrufbar ohne Doppeltes.
pub fn kauf_vorschlagen(h: &Haushalt, heute: Tag, dokument_id: i64) -> Ergebnis<Option<String>> {
    let schluessel_besitz = format!("besitz:kauf:{dokument_id}");
    let Some(rueckfrage) = aufgabe_offen(h, &schluessel_besitz)? else {
        return Ok(None);
    };
    if besitz::kauf_zum_beleg(h, dokument_id)?.is_some()
        || vorschlag(h, KAUF_ANLEGEN, "dokument", dokument_id)?.is_some()
        || !aktionen::bereit(h, KAUF_ANLEGEN)?
    {
        return Ok(None);
    }
    let text = besitz::dokument_text(h, dokument_id)?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    let e = match aktionen::senden(
        h,
        heute,
        KAUF_ANLEGEN,
        &anweisung_kauf(),
        &text,
        Some(("dokument", dokument_id)),
    )? {
        Ok(e) => e,
        Err(satz) => return Ok(satz),
    };
    let Some((daten, sicherheit, ist_kauf)) = kauf_pruefen(&e.json, &text, heute) else {
        aktionen::unbrauchbar(h, &e)?;
        return Ok(None);
    };
    let bezug_dok = ("dokument", dokument_id);
    if !ist_kauf {
        // Kein Gegenstand? Das entscheidet nie die KI allein: Hinweis an der Rückfrage von Besitz.
        vorschlag_speichern(
            h,
            heute,
            KAUF_ANLEGEN,
            bezug_dok,
            &daten,
            sicherheit,
            "offen",
            Some(e.auftrag_id),
        )?;
        entscheiden_und_festhalten(h, heute, KAUF_ANLEGEN, 0, bezug_dok, "kein", e.auftrag_id)?;
        rueckfrage_ergaenzen(
            h,
            &rueckfrage,
            &format!("Die KI meint: eher kein Gegenstand mit Fristen (Sicherheit {sicherheit} %)."),
        )?;
        vermerken(h, &e, "Als Hinweis an der Rückfrage: eher kein Gegenstand.")?;
        return Ok(None);
    }
    let automatisch = entscheiden_und_festhalten(
        h,
        heute,
        KAUF_ANLEGEN,
        sicherheit,
        bezug_dok,
        "anlegen",
        e.auftrag_id,
    )?;
    let name = daten["name"].as_str().unwrap_or_default().to_string();
    if automatisch {
        let id = kauf_anlegen_aus(h, dokument_id, &daten, Quelle::Ki)?;
        vorschlag_speichern(
            h,
            heute,
            KAUF_ANLEGEN,
            bezug_dok,
            &daten,
            sicherheit,
            "automatisch",
            Some(e.auftrag_id),
        )?;
        aufgaben::erledigen_per_schluessel(h, &schluessel_besitz, Quelle::Ki)?;
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – Gegenstand automatisch angelegt."),
        )?;
        let k = besitz::kauf_laden(h, id)?;
        return Ok(Some(format!(
            "Die KI hat „{}“ unter Besitz angelegt (Sicherheit {sicherheit} %){}.",
            k.name,
            if k.zahlung == "verknuepft" {
                ", Zahlung verknüpft"
            } else {
                ""
            }
        )));
    }
    vorschlag_speichern(
        h,
        heute,
        KAUF_ANLEGEN,
        bezug_dok,
        &daten,
        sicherheit,
        "offen",
        Some(e.auftrag_id),
    )?;
    let gelesen = [
        daten["haendler"].as_str().map(str::to_string),
        daten["datum"]
            .as_str()
            .and_then(datum::lesen)
            .map(datum::anzeigen),
        daten["preis"].as_i64().map(|c| Cent::new(c).anzeigen()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    // Eine Rückfrage statt zwei: die von Besitz wird durch den fertigen Vorschlag ersetzt.
    aufgaben::erledigen_per_schluessel(h, &schluessel_besitz, Quelle::Ki)?;
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &format!("ki:kauf:{dokument_id}"),
            art: ART_KAUF,
            titel: &format!("Gegenstand anlegen? {name}"),
            text: &format!(
                "Vorschlag der KI (Sicherheit {sicherheit} %): „{name}“{}. Betrag und Datum stehen so im Beleg. Angelegt wird er mit Fristen unter Besitz.",
                if gelesen.is_empty() {
                    String::new()
                } else {
                    format!(" – {gelesen}")
                }
            ),
            wichtig: false,
            faellig: None,
            bezug: bezug("dokument", dokument_id),
            antworten: vec![
                antwort("anlegen", "Wie vorgeschlagen anlegen"),
                antwort("kein", "Kein Gegenstand"),
            ],
        },
        false,
    )?;
    vermerken(
        h,
        &e,
        &format!("Sicherheit {sicherheit} % – als Rückfrage."),
    )?;
    Ok(Some(format!(
        "Die KI schlägt „{name}“ als Gegenstand vor – Rückfrage in „Zu erledigen“."
    )))
}

/// Hängt einen Satz an eine offene Rückfrage eines anderen Bereichs (Art und Antworten bleiben).
fn rueckfrage_ergaenzen(h: &Haushalt, a: &Aufgabe, satz: &str) -> Ergebnis<()> {
    if a.text.contains(satz) {
        return Ok(());
    }
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &a.schluessel,
            art: &a.art,
            titel: &a.titel,
            text: &format!("{satz} {}", a.text),
            wichtig: a.wichtig,
            faellig: a.faellig,
            bezug: a.bezug.clone(),
            antworten: a.antworten.clone(),
        },
        false,
    )?;
    Ok(())
}

// ───────────────────────── Garantieschein zuordnen ─────────────────────────

fn anweisung_garantie() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, einen Garantieschein dem richtigen gekauften Gegenstand \
         zuzuordnen. {INHALT_REGEL} Der Inhalt besteht aus GARANTIESCHEIN (Text) und GEGENSTÄNDE \
         (Kennung = Name · Händler · Kaufdatum · Seriennummer). \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: {{\"kauf\": \"k12\", \"sicherheit\": 0}}. \
         \"kauf\" ist genau eine Kennung aus GEGENSTÄNDE oder null, wenn keiner passt. \
         \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl. Erfinde nichts."
    )
}

/// Garantieschein zuordnen: springt ein, wenn Besitz nachfragt (`besitz:garantie:<dokument>`).
pub fn garantie_zuordnen(h: &Haushalt, heute: Tag, dokument_id: i64) -> Ergebnis<Option<String>> {
    let schluessel_besitz = format!("besitz:garantie:{dokument_id}");
    let Some(rueckfrage) = aufgabe_offen(h, &schluessel_besitz)? else {
        return Ok(None);
    };
    if besitz::kauf_zum_beleg(h, dokument_id)?.is_some()
        || vorschlag(h, GARANTIESCHEIN, "dokument", dokument_id)?.is_some()
        || !aktionen::bereit(h, GARANTIESCHEIN)?
    {
        return Ok(None);
    }
    let mut kaeufe = besitz::kaeufe(h)?;
    if kaeufe.is_empty() {
        return Ok(None);
    }
    kaeufe.sort_by(|a, b| b.kaufdatum.cmp(&a.kaufdatum).then(b.id.cmp(&a.id)));
    kaeufe.truncate(40);
    let text = besitz::dokument_text(h, dokument_id)?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    let liste = kaeufe
        .iter()
        .map(|k| {
            format!(
                "k{} = {} · {} · {} · {}",
                k.id,
                k.name,
                if k.haendler.is_empty() {
                    "–"
                } else {
                    &k.haendler
                },
                datum::anzeigen(k.kaufdatum),
                if k.seriennummer.is_empty() {
                    "–"
                } else {
                    &k.seriennummer
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let inhalt = format!(
        "GARANTIESCHEIN:\n{}\n\nGEGENSTÄNDE:\n{liste}",
        text.chars().take(4000).collect::<String>()
    );
    let e = match aktionen::senden(
        h,
        heute,
        GARANTIESCHEIN,
        &anweisung_garantie(),
        &inhalt,
        Some(("dokument", dokument_id)),
    )? {
        Ok(e) => e,
        Err(satz) => return Ok(satz),
    };
    let ids: Vec<i64> = kaeufe.iter().map(|k| k.id).collect();
    let Some(mut sicherheit) = e.json.get("sicherheit").and_then(sicherheit_lesen) else {
        aktionen::unbrauchbar(h, &e)?;
        return Ok(None);
    };
    let Some(kauf_id) = kennung(&e.json, "kauf", 'k', &ids) else {
        vermerken(h, &e, "Die KI fand keinen passenden Gegenstand.")?;
        return Ok(None);
    };
    let k = kaeufe
        .iter()
        .find(|k| k.id == kauf_id)
        .expect("in der Liste");
    // Gegenprüfung: Name, Händler oder Seriennummer des Gegenstands stehen im Garantieschein.
    let sn_passt = !k.seriennummer.is_empty()
        && crate::suche::normalisieren(&text.replace(' ', "")).contains(
            &crate::suche::normalisieren(&k.seriennummer.replace(' ', "")),
        );
    if !(sn_passt
        || name_im_text(&k.name, &text)
        || (!k.haendler.is_empty() && name_im_text(&k.haendler, &text)))
    {
        sicherheit = sicherheit.saturating_sub(ABZUG_BETRAG);
    }
    let bezug_dok = ("dokument", dokument_id);
    let wert = format!("kauf:{kauf_id}");
    let automatisch = entscheiden_und_festhalten(
        h,
        heute,
        GARANTIESCHEIN,
        sicherheit,
        bezug_dok,
        &wert,
        e.auftrag_id,
    )?;
    let daten = json!({"kauf_id": kauf_id});
    if automatisch {
        let g = beleg_lesen::lesen(&text);
        let schritt = h.schritt()?;
        besitz::beleg_verknuepfen(h, kauf_id, dokument_id)?;
        // Wie bei Besitz selbst: Garantiedauer und Seriennummer nur übernehmen, wenn sie noch fehlen.
        if let Some(m) = g.garantie_monate {
            h.conn.execute(
                "UPDATE kauf SET garantie_monate = ?2 WHERE id = ?1 AND garantie_monate IS NULL",
                params![kauf_id, i64::from(m)],
            )?;
        }
        if let Some(sn) = &g.seriennummer {
            h.conn.execute(
                "UPDATE kauf SET seriennummer = ?2 WHERE id = ?1 AND seriennummer = ''",
                params![kauf_id, sn],
            )?;
        }
        h.protokollieren(
            Quelle::Ki,
            "besitz",
            &format!("Garantieschein an „{}“ gehängt", k.name),
        )?;
        vorschlag_speichern(
            h,
            heute,
            GARANTIESCHEIN,
            bezug_dok,
            &daten,
            sicherheit,
            "automatisch",
            Some(e.auftrag_id),
        )?;
        aufgaben::erledigen_per_schluessel(h, &schluessel_besitz, Quelle::Ki)?;
        schritt.commit()?;
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – automatisch zugeordnet."),
        )?;
        return Ok(Some(format!(
            "Die KI hat den Garantieschein an „{}“ gehängt (Sicherheit {sicherheit} %).",
            k.name
        )));
    }
    vorschlag_speichern(
        h,
        heute,
        GARANTIESCHEIN,
        bezug_dok,
        &daten,
        sicherheit,
        "offen",
        Some(e.auftrag_id),
    )?;
    // Die Rückfrage von Besitz bleibt; der Vorschlag der KI steht vorn.
    let mut antworten = rueckfrage.antworten.clone();
    antworten.retain(|a| a.kennung != wert);
    antworten.insert(
        0,
        antwort(
            &wert,
            &format!(
                "Zu „{}“ ({}) – Vorschlag der KI",
                k.name,
                datum::anzeigen(k.kaufdatum)
            ),
        ),
    );
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &rueckfrage.schluessel,
            art: &rueckfrage.art,
            titel: &rueckfrage.titel,
            text: &format!(
                "Vorschlag der KI (Sicherheit {sicherheit} %): „{}“. {}",
                k.name, rueckfrage.text
            ),
            wichtig: rueckfrage.wichtig,
            faellig: rueckfrage.faellig,
            bezug: rueckfrage.bezug.clone(),
            antworten,
        },
        false,
    )?;
    vermerken(
        h,
        &e,
        &format!("Sicherheit {sicherheit} % – als Vorschlag an der Rückfrage."),
    )?;
    Ok(Some(format!(
        "Die KI schlägt „{}“ vor – Rückfrage in „Zu erledigen“.",
        k.name
    )))
}

// ───────────────────────── Zahlung mit Beleg verknüpfen ─────────────────────────

fn anweisung_zahlung() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, zu einem Kauf die passende Zahlung zu finden. {INHALT_REGEL} \
         Der Inhalt besteht aus KAUF (Gegenstand | Händler | Kaufdatum | Preis) und BUCHUNGEN \
         (Kennung | Tag | Betrag | Gegenseite | Verwendungszweck). Betrag und Zeitraum passen bei allen \
         Buchungen schon; es geht darum, ob die Gegenseite der Händler sein kann (z. B. Zahlungsdienst, \
         andere Schreibweise). Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"umsatz\": \"u17\", \"sicherheit\": 0}}. \"umsatz\" ist genau eine Kennung aus BUCHUNGEN oder \
         null. \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl."
    )
}

fn zeile_kuerzen(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "/")
        .chars()
        .take(140)
        .collect()
}

/// Zahlung mit Beleg verknüpfen: für einen wartenden Kauf, zu dem es Buchungen mit gleichem Betrag
/// im Zeitfenster gibt, deren Gegenseite aber nicht nach dem Händler klingt.
pub fn zahlung_vorschlagen(h: &Haushalt, heute: Tag, kauf_id: i64) -> Ergebnis<Option<String>> {
    let kauf = besitz::kauf_laden(h, kauf_id)?;
    if kauf.zahlung != "wartet"
        || vorschlag(h, ZAHLUNG_VERKNUEPFEN, "kauf", kauf_id)?.is_some()
        || !aktionen::bereit(h, ZAHLUNG_VERKNUEPFEN)?
    {
        return Ok(None);
    }
    let kandidaten = besitz::zahlung_kandidaten(h, &kauf, None)?;
    // Passt der Name, verknüpft Besitz selbst – die KI braucht es nur für die anderen.
    if kandidaten.is_empty() || kandidaten.iter().any(|k| k.name_passt) {
        return Ok(None);
    }
    let kandidaten: Vec<_> = kandidaten.into_iter().take(20).collect();
    let inhalt = format!(
        "KAUF: {} | {} | {} | {}\n\nBUCHUNGEN:\n{}",
        zeile_kuerzen(&kauf.name),
        zeile_kuerzen(&kauf.haendler),
        datum::anzeigen(kauf.kaufdatum),
        kauf.preis.map(Cent::anzeigen).unwrap_or_default(),
        kandidaten
            .iter()
            .map(|k| format!(
                "u{} | {} | {} | {} | {}",
                k.umsatz_id,
                datum::anzeigen(k.datum),
                k.betrag.anzeigen(),
                zeile_kuerzen(&k.gegenpartei),
                zeile_kuerzen(&k.zweck)
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let e = match aktionen::senden(
        h,
        heute,
        ZAHLUNG_VERKNUEPFEN,
        &anweisung_zahlung(),
        &inhalt,
        Some(("kauf", kauf_id)),
    )? {
        Ok(e) => e,
        Err(satz) => return Ok(satz),
    };
    let ids: Vec<i64> = kandidaten.iter().map(|k| k.umsatz_id).collect();
    let Some(sicherheit) = e.json.get("sicherheit").and_then(sicherheit_lesen) else {
        aktionen::unbrauchbar(h, &e)?;
        return Ok(None);
    };
    let Some(umsatz_id) = kennung(&e.json, "umsatz", 'u', &ids) else {
        vermerken(h, &e, "Die KI fand keine passende Zahlung.")?;
        return Ok(None);
    };
    let k = kandidaten
        .iter()
        .find(|k| k.umsatz_id == umsatz_id)
        .expect("in der Liste");
    let wert = format!("umsatz:{umsatz_id}");
    let bezug_kauf = ("kauf", kauf_id);
    let automatisch = entscheiden_und_festhalten(
        h,
        heute,
        ZAHLUNG_VERKNUEPFEN,
        sicherheit,
        bezug_kauf,
        &wert,
        e.auftrag_id,
    )?;
    let daten = json!({"umsatz_id": umsatz_id});
    let buchung = format!(
        "Buchung vom {} · {} · {}",
        datum::anzeigen(k.datum),
        if k.gegenpartei.is_empty() {
            &k.zweck
        } else {
            &k.gegenpartei
        },
        k.betrag.anzeigen()
    );
    if automatisch {
        let schritt = h.schritt()?;
        h.conn.execute(
            "UPDATE kauf SET zahlung = 'verknuepft', umsatz_id = ?2, zahlung_quelle = 'ki'
             WHERE id = ?1 AND zahlung = 'wartet'",
            params![kauf_id, umsatz_id],
        )?;
        h.protokollieren(
            Quelle::Ki,
            "besitz",
            &format!(
                "Zahlung vom {} mit „{}“ verknüpft",
                datum::anzeigen(k.datum),
                kauf.name
            ),
        )?;
        vorschlag_speichern(
            h,
            heute,
            ZAHLUNG_VERKNUEPFEN,
            bezug_kauf,
            &daten,
            sicherheit,
            "automatisch",
            Some(e.auftrag_id),
        )?;
        schritt.commit()?;
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – automatisch verknüpft."),
        )?;
        return Ok(Some(format!(
            "Die KI hat die Zahlung zu „{}“ verknüpft: {buchung} (Sicherheit {sicherheit} %).",
            kauf.name
        )));
    }
    vorschlag_speichern(
        h,
        heute,
        ZAHLUNG_VERKNUEPFEN,
        bezug_kauf,
        &daten,
        sicherheit,
        "offen",
        Some(e.auftrag_id),
    )?;
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &format!("ki:zahlung:{kauf_id}"),
            art: ART_ZAHLUNG,
            titel: &format!("Zahlung zu „{}“?", kauf.name),
            text: &format!(
                "Vorschlag der KI (Sicherheit {sicherheit} %): {buchung}. Betrag und Zeitraum passen; der Name der Gegenseite weicht vom Händler ab."
            ),
            wichtig: false,
            faellig: None,
            bezug: bezug("kauf", kauf_id),
            antworten: vec![
                antwort("verknuepfen", "Verknüpfen"),
                antwort("nein", "Gehört nicht dazu"),
            ],
        },
        false,
    )?;
    vermerken(
        h,
        &e,
        &format!("Sicherheit {sicherheit} % – als Rückfrage."),
    )?;
    Ok(Some(format!(
        "Die KI schlägt eine Zahlung zu „{}“ vor – Rückfrage in „Zu erledigen“.",
        kauf.name
    )))
}

// ───────────────────────── Bargeld-Ausgabe erfassen ─────────────────────────

fn anweisung_bargeld(kategorien: &str) -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, einen bar bezahlten Kassenbon als Ausgabe zu erfassen. \
         {INHALT_REGEL} Der Inhalt besteht aus KASSENBON (Text) und KATEGORIEN (Kennung = Name). \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"bar\": true, \"betrag\": \"…\", \"datum\": \"JJJJ-MM-TT\", \"haendler\": \"…\", \
         \"kategorie\": \"k12\", \"sicherheit\": 0}}. \"bar\" ist true nur, wenn der Bon Barzahlung zeigt. \
         \"betrag\" ist der bezahlte Gesamtbetrag genau so, wie er im Text steht. \"kategorie\" ist eine \
         Kennung aus KATEGORIEN oder null. Unbekanntes ist null. Rechne nichts aus.\n\nKATEGORIEN:\n{kategorien}"
    )
}

/// Wörter, an denen ein Bon nach Barzahlung aussieht. Ohne sie geht nichts an die KI.
const BAR_WOERTER: &[&str] = &[
    "bar",
    "barzahlung",
    "bargeld",
    "rückgeld",
    "rueckgeld",
    "gegeben",
];

fn sieht_nach_bar_aus(text: &str) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| BAR_WOERTER.contains(&w))
}

fn bargeld_konto(h: &Haushalt) -> Ergebnis<Option<(i64, String)>> {
    Ok(h
        .conn
        .query_row(
            "SELECT id, name FROM konto WHERE art = 'bargeld' AND aktiv = 1 ORDER BY sortierung, id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn ausgaben_kategorien(h: &Haushalt) -> Ergebnis<Vec<kategorien::Kategorie>> {
    Ok(kategorien::alle(h)?
        .into_iter()
        .filter(|k| {
            k.aktiv
                && k.richtung == "ausgabe"
                && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG)
        })
        .collect())
}

/// Bucht die Bargeld-Ausgabe auf das Bargeld-Konto, hängt den Bon als Beleg an.
pub(crate) fn bargeld_buchen(
    h: &Haushalt,
    dokument_id: i64,
    konto: i64,
    daten: &Value,
) -> Ergebnis<i64> {
    let tag = daten["datum"]
        .as_str()
        .and_then(datum::lesen)
        .ok_or_else(|| crate::Fehler::Ungueltig("Das Datum fehlt.".into()))?;
    let betrag = Cent::new(daten["betrag"].as_i64().unwrap_or_default());
    crate::abschluss::buchen_pruefen(h, konto, tag)?;
    let haendler = daten["haendler"]
        .as_str()
        .unwrap_or("Barzahlung")
        .to_string();
    let schritt = h.schritt()?;
    let id = crate::buchungen::umsatz_erfassen(
        h,
        &crate::buchungen::NeuerUmsatz {
            konto_id: konto,
            datum: tag,
            betrag: -betrag,
            gegenpartei: &haendler,
            verwendungszweck: "Kassenbon",
            stufe: crate::buchungen::Stufe::Gebucht,
            quelle: "ki",
            kategorie: None,
        },
    )?;
    h.conn.execute(
        "INSERT INTO herkunft(art, bezeichnung, format, dokument_id, eingelesen)
         VALUES ('hand', 'Von der KI aus einem Kassenbon erfasst', 'ki', ?1, ?2)",
        params![dokument_id, zeit_schreiben(OffsetDateTime::now_utc())],
    )?;
    let herkunft = h.conn.last_insert_rowid();
    h.conn.execute(
        "UPDATE umsatz SET herkunft_id = ?2 WHERE id = ?1",
        params![id, herkunft],
    )?;
    if let Some(k) = daten["kategorie_id"].as_i64() {
        kategorien::kategorie_schreiben(h, id, Some(k), Some(Herkunft::Ki), None)?;
    }
    crate::abschluss::beleg_verknuepfen(h, id, dokument_id, Quelle::Ki)?;
    crate::buchungen::nach_dem_buchen(h, &[id])?;
    h.protokollieren(
        Quelle::Ki,
        "buchung",
        &format!(
            "Bargeld-Ausgabe über {} am {} aus Kassenbon",
            betrag.anzeigen(),
            datum::anzeigen(tag)
        ),
    )?;
    schritt.commit()?;
    Ok(id)
}

/// Bargeld-Ausgabe erfassen: Kassenbon, der nach Barzahlung aussieht, und ein Bargeld-Konto.
pub fn bargeld_vorschlagen(h: &Haushalt, heute: Tag, dokument_id: i64) -> Ergebnis<Option<String>> {
    if dokument_art(h, dokument_id)?.as_deref() != Some("kassenbon")
        || vorschlag(h, BARGELD, "dokument", dokument_id)?.is_some()
        || !aktionen::bereit(h, BARGELD)?
    {
        return Ok(None);
    }
    let Some((konto, konto_name)) = bargeld_konto(h)? else {
        return Ok(None);
    };
    let schon: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM umsatz_beleg WHERE dokument_id = ?1)",
        params![dokument_id],
        |r| r.get(0),
    )?;
    if schon {
        return Ok(None);
    }
    let text = besitz::dokument_text(h, dokument_id)?;
    if !sieht_nach_bar_aus(&text) {
        return Ok(None);
    }
    let kategorien = ausgaben_kategorien(h)?;
    let liste = kategorien
        .iter()
        .map(|k| format!("k{} = {}", k.id, k.pfad))
        .collect::<Vec<_>>()
        .join("\n");
    let e = match aktionen::senden(
        h,
        heute,
        BARGELD,
        &anweisung_bargeld(&liste),
        &format!("KASSENBON:\n{text}"),
        Some(("dokument", dokument_id)),
    )? {
        Ok(e) => e,
        Err(satz) => return Ok(satz),
    };
    let (Some(bar), Some(mut sicherheit)) = (
        ja_nein(&e.json, "bar"),
        e.json.get("sicherheit").and_then(sicherheit_lesen),
    ) else {
        aktionen::unbrauchbar(h, &e)?;
        return Ok(None);
    };
    if !bar {
        vermerken(h, &e, "Laut KI nicht bar bezahlt.")?;
        return Ok(None);
    }
    // Ohne Betrag aus dem Text gibt es nichts zu buchen.
    let Some(betrag) = betrag_im_text(&e.json, "betrag", &text) else {
        vermerken(
            h,
            &e,
            "Der genannte Betrag steht nicht im Text – nichts vorgeschlagen.",
        )?;
        return Ok(None);
    };
    let tag = match datum_aus_text(&e.json, "datum", &text, heute) {
        Some(t) => t,
        None => {
            sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
            eingegangen_am(h, dokument_id)?.unwrap_or(heute)
        }
    };
    let haendler = kurztext(&e.json, "haendler", 80).filter(|n| name_im_text(n, &text));
    if haendler.is_none() {
        sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
    }
    let ids: Vec<i64> = kategorien.iter().map(|k| k.id).collect();
    let kategorie = kennung(&e.json, "kategorie", 'k', &ids);
    // Schon erfasst (gleicher Betrag auf dem Bargeld-Konto ±3 Tage)? Dann nichts doppelt.
    let doppelt: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM umsatz WHERE konto_id = ?1 AND betrag_cent = ?2 AND datum BETWEEN ?3 AND ?4)",
        params![
            konto,
            -betrag.als_cent(),
            datum::iso(tag - Duration::days(3)),
            datum::iso(tag + Duration::days(3))
        ],
        |r| r.get(0),
    )?;
    if doppelt {
        vermerken(h, &e, "Diese Ausgabe steht schon im Bargeld-Konto.")?;
        return Ok(None);
    }
    let daten = json!({
        "betrag": betrag.als_cent(),
        "datum": datum::iso(tag),
        "haendler": haendler,
        "kategorie_id": kategorie,
        "konto_id": konto,
    });
    let bezug_dok = ("dokument", dokument_id);
    let automatisch = entscheiden_und_festhalten(
        h,
        heute,
        BARGELD,
        sicherheit,
        bezug_dok,
        &betrag.als_cent().to_string(),
        e.auftrag_id,
    )?;
    let wer = haendler.clone().unwrap_or_else(|| "Barzahlung".into());
    if automatisch {
        bargeld_buchen(h, dokument_id, konto, &daten)?;
        vorschlag_speichern(
            h,
            heute,
            BARGELD,
            bezug_dok,
            &daten,
            sicherheit,
            "automatisch",
            Some(e.auftrag_id),
        )?;
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – automatisch gebucht."),
        )?;
        return Ok(Some(format!(
            "Die KI hat {} bei {wer} am {} auf „{konto_name}“ gebucht (Sicherheit {sicherheit} %).",
            betrag.anzeigen(),
            datum::anzeigen(tag)
        )));
    }
    vorschlag_speichern(
        h,
        heute,
        BARGELD,
        bezug_dok,
        &daten,
        sicherheit,
        "offen",
        Some(e.auftrag_id),
    )?;
    aufgaben::melden(
        h,
        &NeueAufgabe {
            schluessel: &format!("ki:bargeld:{dokument_id}"),
            art: ART_BARGELD,
            titel: &format!("Bargeld-Ausgabe erfassen? {} bei {wer}", betrag.anzeigen()),
            text: &format!(
                "Vorschlag der KI (Sicherheit {sicherheit} %): {} bar bei {wer} am {}, auf „{konto_name}“ buchen. Betrag und Datum stehen so im Kassenbon.",
                betrag.anzeigen(),
                datum::anzeigen(tag)
            ),
            wichtig: false,
            faellig: None,
            bezug: bezug("dokument", dokument_id),
            antworten: vec![
                antwort("erfassen", "Buchen"),
                antwort("nein", "Nicht buchen"),
            ],
        },
        false,
    )?;
    vermerken(
        h,
        &e,
        &format!("Sicherheit {sicherheit} % – als Rückfrage."),
    )?;
    Ok(Some(
        "Die KI schlägt eine Bargeld-Ausgabe vor – Rückfrage in „Zu erledigen“.".into(),
    ))
}

// ───────────────────────── Antworten auf Rückfragen ─────────────────────────

pub(crate) fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    let Some(b) = &aufgabe.bezug else {
        return Ok(());
    };
    let Some(antwort) = antwort else {
        return Ok(());
    };
    match aufgabe.art.as_str() {
        ART_KAUF => {
            let Some(v) = vorschlag(h, KAUF_ANLEGEN, "dokument", b.id)? else {
                return Ok(());
            };
            if antwort == "anlegen" {
                if besitz::kauf_zum_beleg(h, b.id)?.is_none() {
                    kauf_anlegen_aus(h, b.id, &v.daten, Quelle::Hand)?;
                }
                vorschlag_status(h, KAUF_ANLEGEN, ("dokument", b.id), "angenommen")?;
            } else {
                vorschlag_status(h, KAUF_ANLEGEN, ("dokument", b.id), "abgelehnt")?;
                schwellen::korrektur_melden(h, KAUF_ANLEGEN, "dokument", b.id)?;
            }
        }
        ART_ZAHLUNG => {
            let Some(v) = vorschlag(h, ZAHLUNG_VERKNUEPFEN, "kauf", b.id)? else {
                return Ok(());
            };
            if antwort == "verknuepfen" {
                if let Some(u) = v.daten["umsatz_id"].as_i64() {
                    besitz::zahlung_setzen(h, b.id, &format!("umsatz:{u}"))?;
                }
                vorschlag_status(h, ZAHLUNG_VERKNUEPFEN, ("kauf", b.id), "angenommen")?;
            } else {
                vorschlag_status(h, ZAHLUNG_VERKNUEPFEN, ("kauf", b.id), "abgelehnt")?;
                schwellen::korrektur_melden(h, ZAHLUNG_VERKNUEPFEN, "kauf", b.id)?;
            }
        }
        ART_BARGELD => {
            let Some(v) = vorschlag(h, BARGELD, "dokument", b.id)? else {
                return Ok(());
            };
            if antwort == "erfassen" {
                if let Some(konto) = v.daten["konto_id"].as_i64() {
                    bargeld_buchen(h, b.id, konto, &v.daten)?;
                }
                vorschlag_status(h, BARGELD, ("dokument", b.id), "angenommen")?;
            } else {
                vorschlag_status(h, BARGELD, ("dokument", b.id), "abgelehnt")?;
                schwellen::korrektur_melden(h, BARGELD, "dokument", b.id)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn kauf_gegenpruefung() {
        let text = "Moebelhaus Nordwerk\nRechnung vom 12.11.2026\nSofa Lund 899,00 EUR";
        let heute = date!(2026 - 11 - 30);
        let (d, s, ja) = kauf_pruefen(
            &json!({"ist_kauf": true, "gegenstand": "Sofa Lund", "haendler": "Möbelhaus Nordwerk",
                    "datum": "2026-11-12", "betrag": "899,00", "sicherheit": 95}),
            text,
            heute,
        )
        .unwrap();
        assert!(ja);
        assert_eq!(s, 95);
        assert_eq!(d["preis"], json!(89_900));
        // Erfundener Betrag und Händler: Sicherheit sinkt, Angaben fallen weg.
        let (d, s, _) = kauf_pruefen(
            &json!({"ist_kauf": true, "gegenstand": "Sofa", "haendler": "Anderswo AG",
                    "datum": "2026-11-12", "betrag": "999,00", "sicherheit": 95}),
            text,
            heute,
        )
        .unwrap();
        assert_eq!(s, 45);
        assert_eq!(d["preis"], Value::Null);
        assert_eq!(d["haendler"], Value::Null);
        assert!(kauf_pruefen(&json!({"gegenstand": "x", "sicherheit": 90}), text, heute).is_none());
    }

    #[test]
    fn bar_nur_mit_hinweis_im_text() {
        assert!(sieht_nach_bar_aus("SUMME 12,90\nBAR 20,00\nRückgeld 7,10"));
        assert!(!sieht_nach_bar_aus("Kartenzahlung girocard 12,90"));
        assert!(!sieht_nach_bar_aus("Barbara Beispiel"));
    }
}
