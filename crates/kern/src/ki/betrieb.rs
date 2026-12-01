//! KI-Aktionen für Betriebe (S5): „Betriebsausgabe (EÜR)“ und „Rechnung an Kunden → Forderung“.
//!
//! Diese Aktionen tragen **nichts** in die EÜR ein. Sie liefern eine strukturierte Einschätzung
//! ([`BetriebsausgabeEinschaetzung`], [`ForderungEinschaetzung`]) mit Beträgen, die wörtlich im Beleg
//! stehen, und einer Sicherheit. Unter der Schwelle fragt eine Aufgabe nach („Betriebsausgabe?“).
//! Das Eintragen übernimmt der Bereich Betriebe (S2): Er liest bestätigte oder automatische
//! Einschätzungen mit [`betriebsausgaben_bereit`] / [`forderungen_bereit`] und meldet die Übernahme
//! mit [`uebergeben`]. Die KI rechnet nichts: Netto, Umsatzsteuer und Brutto kommen einzeln aus dem
//! Text; das Programm prüft nur, ob sie zusammenpassen.

use super::aktionen::{
    self, ABZUG_ANGABE, ABZUG_BETRAG, Vorschlag, antwort, betrag_im_text, datum_aus_text,
    entscheiden_und_festhalten, genannt, ja_nein, kennung, kurztext, name_im_text, vermerken,
    vorschlaege, vorschlag, vorschlag_speichern, vorschlag_status,
};
use super::schwellen::{self, BETRIEBSAUSGABE, FORDERUNG};
use super::{INHALT_REGEL, sicherheit_lesen};
use crate::aufgaben::{self, Aufgabe, Bezug, NeueAufgabe};
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use serde_json::{Value, json};

pub const ART_BETRIEBSAUSGABE: &str = "ki.betriebsausgabe";
pub const ART_FORDERUNG: &str = "ki.forderung";

/// Ein Betrieb, wie die KI ihn zur Auswahl bekommt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BetriebKurz {
    pub id: i64,
    pub name: String,
    /// Tätigkeit in Klartext (z. B. „Fotografie“), darf leer sein.
    pub taetigkeit: String,
}

/// Die Betriebe des Haushalts aus der Tabelle `betrieb` (S2), falls es sie gibt.
/// Gelesen werden nur `id`, `name` und – falls vorhanden – `taetigkeit`.
pub fn betriebe_lesen(h: &Haushalt) -> Ergebnis<Vec<BetriebKurz>> {
    let da: bool = h.conn.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'betrieb'",
        [],
        |r| r.get(0),
    )?;
    if !da {
        return Ok(vec![]);
    }
    let mut stmt = h
        .conn
        .prepare("SELECT name FROM pragma_table_info('betrieb')")?;
    let spalten: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    if !spalten.iter().any(|s| s == "name") {
        return Ok(vec![]);
    }
    let taetigkeit = if spalten.iter().any(|s| s == "taetigkeit") {
        "COALESCE(taetigkeit, '')"
    } else {
        "''"
    };
    let mut stmt = h.conn.prepare(&format!(
        "SELECT id, name, {taetigkeit} FROM betrieb ORDER BY id"
    ))?;
    let liste = stmt
        .query_map([], |r| {
            Ok(BetriebKurz {
                id: r.get(0)?,
                name: r.get(1)?,
                taetigkeit: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(liste)
}

fn betriebe_text(betriebe: &[BetriebKurz]) -> String {
    betriebe
        .iter()
        .map(|b| {
            if b.taetigkeit.is_empty() {
                format!("b{} = {}", b.id, b.name)
            } else {
                format!("b{} = {} ({})", b.id, b.name, b.taetigkeit)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Beträge aus dem Text; passen Netto + Umsatzsteuer nicht zum Brutto, sinkt die Sicherheit.
fn betraege(
    antwort: &Value,
    text: &str,
    sicherheit: &mut u8,
) -> (Option<Cent>, Option<Cent>, Option<Cent>) {
    let brutto = betrag_im_text(antwort, "brutto", text);
    if brutto.is_none() {
        *sicherheit = sicherheit.saturating_sub(ABZUG_BETRAG);
    }
    let mut netto = betrag_im_text(antwort, "netto", text);
    let mut ust = betrag_im_text(antwort, "umsatzsteuer", text);
    if (genannt(antwort, "netto") && netto.is_none())
        || (genannt(antwort, "umsatzsteuer") && ust.is_none())
    {
        *sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
    }
    if let (Some(b), Some(n), Some(u)) = (brutto, netto, ust)
        && n + u != b
    {
        *sicherheit = sicherheit.saturating_sub(ABZUG_BETRAG);
        netto = None;
        ust = None;
    }
    (brutto, netto, ust)
}

fn cent_json(c: Option<Cent>) -> Value {
    c.map(|c| json!(c.als_cent())).unwrap_or(Value::Null)
}

fn cent_aus(v: &Value, feld: &str) -> Option<Cent> {
    v.get(feld).and_then(Value::as_i64).map(Cent::new)
}

fn tag_aus(v: &Value, feld: &str) -> Option<Tag> {
    v.get(feld).and_then(Value::as_str).and_then(datum::lesen)
}

fn betrag_satz(brutto: Option<Cent>, netto: Option<Cent>, ust: Option<Cent>) -> String {
    match (brutto, netto, ust) {
        (Some(b), Some(n), Some(u)) => format!(
            "{} brutto ({} netto, {} Umsatzsteuer)",
            b.anzeigen(),
            n.anzeigen(),
            u.anzeigen()
        ),
        (Some(b), _, _) => format!("{} brutto", b.anzeigen()),
        _ => "Betrag nicht sicher gelesen".into(),
    }
}

fn antworten_je_betrieb(
    betriebe: &[BetriebKurz],
    vorschlag: Option<i64>,
    nein: &str,
) -> Vec<crate::aufgaben::Antwort> {
    let mut liste: Vec<&BetriebKurz> = betriebe.iter().collect();
    liste.sort_by_key(|b| Some(b.id) != vorschlag);
    let mut a: Vec<_> = liste
        .into_iter()
        .map(|b| {
            antwort(
                &format!("betrieb:{}", b.id),
                &format!("Ja, für „{}“", b.name),
            )
        })
        .collect();
    a.push(antwort("nein", nein));
    a
}

// ───────────────────────── Betriebsausgabe ─────────────────────────

/// Einschätzung der KI zu einem Beleg: Ist das eine Betriebsausgabe, und für welchen Betrieb?
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BetriebsausgabeEinschaetzung {
    pub dokument_id: i64,
    /// Vorschlag der KI (oder die Wahl des Menschen nach der Rückfrage).
    pub betrieb_id: Option<i64>,
    /// Klartext, z. B. „Fotografie Tom (Fotografie)“.
    pub betrieb_hinweis: String,
    pub aussteller: Option<String>,
    pub datum: Option<Tag>,
    /// Nur Beträge, die wörtlich im Beleg stehen.
    pub brutto: Option<Cent>,
    pub netto: Option<Cent>,
    pub umsatzsteuer: Option<Cent>,
    /// Sicherheit nach der Gegenprüfung.
    pub sicherheit: u8,
    /// offen (Rückfrage), angenommen, automatisch, abgelehnt, uebergeben.
    pub status: String,
}

fn ausgabe_aus(v: &Vorschlag, betriebe: &[BetriebKurz]) -> BetriebsausgabeEinschaetzung {
    let betrieb_id = v.daten.get("betrieb_id").and_then(Value::as_i64);
    BetriebsausgabeEinschaetzung {
        dokument_id: v.bezug_id,
        betrieb_id,
        betrieb_hinweis: betrieb_id
            .and_then(|id| betriebe.iter().find(|b| b.id == id))
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "Betrieb offen".into()),
        aussteller: v
            .daten
            .get("aussteller")
            .and_then(Value::as_str)
            .map(str::to_string),
        datum: tag_aus(&v.daten, "datum"),
        brutto: cent_aus(&v.daten, "brutto"),
        netto: cent_aus(&v.daten, "netto"),
        umsatzsteuer: cent_aus(&v.daten, "umsatzsteuer"),
        sicherheit: v.sicherheit,
        status: v.status.clone(),
    }
}

fn anweisung_ausgabe(betriebe: &[BetriebKurz]) -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch einzuschätzen, ob ein Beleg eine Betriebsausgabe eines der \
         eigenen Betriebe ist (für die Einnahmen-Überschuss-Rechnung). {INHALT_REGEL} \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"betriebsausgabe\": true, \"betrieb\": \"b1\", \"aussteller\": \"…\", \"datum\": \"JJJJ-MM-TT\", \
         \"brutto\": \"…\", \"netto\": \"…\", \"umsatzsteuer\": \"…\", \"sicherheit\": 0}}. \
         \"betrieb\" ist eine Kennung aus BETRIEBE oder null. Beträge genau so, wie sie im Text stehen, \
         sonst null – rechne nichts aus. \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl.\n\n\
         BETRIEBE:\n{}",
        betriebe_text(betriebe)
    )
}

/// Schätzt einen Beleg als Betriebsausgabe ein. `betriebe`: die Betriebe des Haushalts (S2 übergibt
/// seine Liste; sonst [`betriebe_lesen`]). Gibt die Einschätzung zurück (auch die gespeicherte,
/// wenn es schon eine gibt). Ohne Betriebe oder ohne KI: `None`.
pub fn betriebsausgabe_einschaetzen(
    h: &Haushalt,
    heute: Tag,
    dokument_id: i64,
    betriebe: &[BetriebKurz],
) -> Ergebnis<Option<BetriebsausgabeEinschaetzung>> {
    if let Some(v) = vorschlag(h, BETRIEBSAUSGABE, "dokument", dokument_id)? {
        return Ok((v.daten["betriebsausgabe"] == json!(true)).then(|| ausgabe_aus(&v, betriebe)));
    }
    if betriebe.is_empty() || !aktionen::bereit(h, BETRIEBSAUSGABE)? {
        return Ok(None);
    }
    let text = crate::besitz::dokument_text(h, dokument_id)?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    let bezug_dok = ("dokument", dokument_id);
    let e = match aktionen::senden(
        h,
        heute,
        BETRIEBSAUSGABE,
        &anweisung_ausgabe(betriebe),
        &text,
        Some(bezug_dok),
    )? {
        Ok(e) => e,
        Err(_) => return Ok(None),
    };
    let (Some(ja), Some(mut sicherheit)) = (
        ja_nein(&e.json, "betriebsausgabe"),
        e.json.get("sicherheit").and_then(sicherheit_lesen),
    ) else {
        aktionen::unbrauchbar(h, &e)?;
        return Ok(None);
    };
    if !ja {
        vorschlag_speichern(
            h,
            heute,
            BETRIEBSAUSGABE,
            bezug_dok,
            &json!({"betriebsausgabe": false}),
            sicherheit,
            "abgelehnt",
            Some(e.auftrag_id),
        )?;
        vermerken(h, &e, "Laut KI keine Betriebsausgabe.")?;
        return Ok(None);
    }
    let ids: Vec<i64> = betriebe.iter().map(|b| b.id).collect();
    let betrieb_id = kennung(&e.json, "betrieb", 'b', &ids);
    if betrieb_id.is_none() {
        sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
    }
    let (brutto, netto, ust) = betraege(&e.json, &text, &mut sicherheit);
    let datum = datum_aus_text(&e.json, "datum", &text, heute);
    if datum.is_none() && genannt(&e.json, "datum") {
        sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
    }
    let aussteller = kurztext(&e.json, "aussteller", 80).filter(|n| name_im_text(n, &text));
    let daten = json!({
        "betriebsausgabe": true,
        "betrieb_id": betrieb_id,
        "aussteller": aussteller,
        "datum": datum.map(datum::iso),
        "brutto": cent_json(brutto),
        "netto": cent_json(netto),
        "umsatzsteuer": cent_json(ust),
    });
    let automatisch = brutto.is_some()
        && betrieb_id.is_some()
        && entscheiden_und_festhalten(
            h,
            heute,
            BETRIEBSAUSGABE,
            sicherheit,
            bezug_dok,
            &format!("betrieb:{}", betrieb_id.unwrap_or_default()),
            e.auftrag_id,
        )?;
    if !automatisch && (brutto.is_none() || betrieb_id.is_none()) {
        schwellen::festhalten(
            h,
            heute,
            &schwellen::Festhalten {
                aktion: BETRIEBSAUSGABE,
                automatisch: false,
                sicherheit,
                bezug: Some(bezug_dok),
                wert: "betrieb:",
                auftrag_id: Some(e.auftrag_id),
            },
        )?;
    }
    let status = if automatisch { "automatisch" } else { "offen" };
    vorschlag_speichern(
        h,
        heute,
        BETRIEBSAUSGABE,
        bezug_dok,
        &daten,
        sicherheit,
        status,
        Some(e.auftrag_id),
    )?;
    let einschaetzung = ausgabe_aus(
        &vorschlag(h, BETRIEBSAUSGABE, "dokument", dokument_id)?.expect("eben gespeichert"),
        betriebe,
    );
    if automatisch {
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – als Betriebsausgabe an den Betrieb übergeben."),
        )?;
    } else {
        let wer = aussteller.clone().unwrap_or_else(|| "Beleg".into());
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &format!("ki:betriebsausgabe:{dokument_id}"),
                art: ART_BETRIEBSAUSGABE,
                titel: &format!("Betriebsausgabe? {wer}"),
                text: &format!(
                    "Die KI hält das für eine Betriebsausgabe{} (Sicherheit {sicherheit} %): {}{}. Beträge so, wie sie im Beleg stehen. Mit „Ja“ geht sie an die EÜR des Betriebs.",
                    betrieb_id
                        .and_then(|id| betriebe.iter().find(|b| b.id == id))
                        .map(|b| format!(" von „{}“", b.name))
                        .unwrap_or_default(),
                    betrag_satz(brutto, netto, ust),
                    datum
                        .map(|d| format!(" vom {}", datum::anzeigen(d)))
                        .unwrap_or_default()
                ),
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "dokument".into(),
                    id: dokument_id,
                }),
                antworten: antworten_je_betrieb(
                    betriebe,
                    betrieb_id,
                    "Privat, keine Betriebsausgabe",
                ),
            },
            false,
        )?;
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – als Rückfrage „Betriebsausgabe?“."),
        )?;
    }
    Ok(Some(einschaetzung))
}

/// Bestätigte oder automatisch eingeschätzte Betriebsausgaben, die S2 noch nicht übernommen hat.
pub fn betriebsausgaben_bereit(h: &Haushalt) -> Ergebnis<Vec<BetriebsausgabeEinschaetzung>> {
    let betriebe = betriebe_lesen(h)?;
    Ok(
        vorschlaege(h, BETRIEBSAUSGABE, &["angenommen", "automatisch"])?
            .iter()
            .filter(|v| v.daten["betriebsausgabe"] == json!(true))
            .map(|v| ausgabe_aus(v, &betriebe))
            .collect(),
    )
}

// ───────────────────────── Forderung ─────────────────────────

/// Einschätzung der KI zu einer eigenen Ausgangsrechnung (Rechnung an Kunden).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ForderungEinschaetzung {
    pub dokument_id: i64,
    pub betrieb_id: Option<i64>,
    pub betrieb_hinweis: String,
    pub kunde: Option<String>,
    pub rechnungsnummer: Option<String>,
    pub rechnungsdatum: Option<Tag>,
    /// Nur, wenn ein Fälligkeitsdatum wörtlich im Text steht (nie ausgerechnet).
    pub faellig: Option<Tag>,
    pub brutto: Option<Cent>,
    pub netto: Option<Cent>,
    pub umsatzsteuer: Option<Cent>,
    pub sicherheit: u8,
    pub status: String,
}

fn forderung_aus(v: &Vorschlag, betriebe: &[BetriebKurz]) -> ForderungEinschaetzung {
    let betrieb_id = v.daten.get("betrieb_id").and_then(Value::as_i64);
    let text = |f: &str| v.daten.get(f).and_then(Value::as_str).map(str::to_string);
    ForderungEinschaetzung {
        dokument_id: v.bezug_id,
        betrieb_id,
        betrieb_hinweis: betrieb_id
            .and_then(|id| betriebe.iter().find(|b| b.id == id))
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "Betrieb offen".into()),
        kunde: text("kunde"),
        rechnungsnummer: text("rechnungsnummer"),
        rechnungsdatum: tag_aus(&v.daten, "rechnungsdatum"),
        faellig: tag_aus(&v.daten, "faellig"),
        brutto: cent_aus(&v.daten, "brutto"),
        netto: cent_aus(&v.daten, "netto"),
        umsatzsteuer: cent_aus(&v.daten, "umsatzsteuer"),
        sicherheit: v.sicherheit,
        status: v.status.clone(),
    }
}

fn anweisung_forderung(betriebe: &[BetriebKurz]) -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, eine eigene Rechnung an einen Kunden als offene Forderung \
         eines der eigenen Betriebe zu erfassen. {INHALT_REGEL} \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"ausgangsrechnung\": true, \"betrieb\": \"b1\", \"kunde\": \"…\", \"rechnungsnummer\": \"…\", \
         \"rechnungsdatum\": \"JJJJ-MM-TT\", \"faellig\": \"JJJJ-MM-TT\", \"brutto\": \"…\", \"netto\": \"…\", \
         \"umsatzsteuer\": \"…\", \"sicherheit\": 0}}. \"ausgangsrechnung\" ist true nur, wenn einer der \
         BETRIEBE die Rechnung ausgestellt hat. \"faellig\" nur, wenn ein Datum im Text steht – nicht \
         ausrechnen. Beträge genau so, wie sie im Text stehen, sonst null. \"sicherheit\" ist deine \
         Sicherheit in Prozent als ganze Zahl.\n\nBETRIEBE:\n{}",
        betriebe_text(betriebe)
    )
}

/// Schätzt eine Rechnung als Ausgangsrechnung (Forderung) ein. Wie [`betriebsausgabe_einschaetzen`].
pub fn forderung_einschaetzen(
    h: &Haushalt,
    heute: Tag,
    dokument_id: i64,
    betriebe: &[BetriebKurz],
) -> Ergebnis<Option<ForderungEinschaetzung>> {
    if let Some(v) = vorschlag(h, FORDERUNG, "dokument", dokument_id)? {
        return Ok(
            (v.daten["ausgangsrechnung"] == json!(true)).then(|| forderung_aus(&v, betriebe))
        );
    }
    if betriebe.is_empty() || !aktionen::bereit(h, FORDERUNG)? {
        return Ok(None);
    }
    let text = crate::besitz::dokument_text(h, dokument_id)?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    let bezug_dok = ("dokument", dokument_id);
    let e = match aktionen::senden(
        h,
        heute,
        FORDERUNG,
        &anweisung_forderung(betriebe),
        &text,
        Some(bezug_dok),
    )? {
        Ok(e) => e,
        Err(_) => return Ok(None),
    };
    let (Some(ja), Some(mut sicherheit)) = (
        ja_nein(&e.json, "ausgangsrechnung"),
        e.json.get("sicherheit").and_then(sicherheit_lesen),
    ) else {
        aktionen::unbrauchbar(h, &e)?;
        return Ok(None);
    };
    if !ja {
        vorschlag_speichern(
            h,
            heute,
            FORDERUNG,
            bezug_dok,
            &json!({"ausgangsrechnung": false}),
            sicherheit,
            "abgelehnt",
            Some(e.auftrag_id),
        )?;
        vermerken(h, &e, "Laut KI keine eigene Rechnung an Kunden.")?;
        return Ok(None);
    }
    let ids: Vec<i64> = betriebe.iter().map(|b| b.id).collect();
    let betrieb_id = kennung(&e.json, "betrieb", 'b', &ids);
    // Gegenprüfung: Der eigene Betrieb muss im Text stehen (er hat die Rechnung ja ausgestellt).
    let betrieb_im_text = betrieb_id
        .and_then(|id| betriebe.iter().find(|b| b.id == id))
        .is_some_and(|b| name_im_text(&b.name, &text));
    if !betrieb_im_text {
        sicherheit = sicherheit.saturating_sub(ABZUG_BETRAG);
    }
    let (brutto, netto, ust) = betraege(&e.json, &text, &mut sicherheit);
    let rechnungsdatum = datum_aus_text(&e.json, "rechnungsdatum", &text, heute);
    if rechnungsdatum.is_none() {
        sicherheit = sicherheit.saturating_sub(ABZUG_ANGABE);
    }
    let faellig = datum_aus_text(&e.json, "faellig", &text, heute);
    let nummer = kurztext(&e.json, "rechnungsnummer", 40).filter(|n| text.contains(n.as_str()));
    let kunde = kurztext(&e.json, "kunde", 80).filter(|n| name_im_text(n, &text));
    let daten = json!({
        "ausgangsrechnung": true,
        "betrieb_id": betrieb_id,
        "kunde": kunde,
        "rechnungsnummer": nummer,
        "rechnungsdatum": rechnungsdatum.map(datum::iso),
        "faellig": faellig.map(datum::iso),
        "brutto": cent_json(brutto),
        "netto": cent_json(netto),
        "umsatzsteuer": cent_json(ust),
    });
    let wert = format!("betrieb:{}", betrieb_id.unwrap_or_default());
    let automatisch = entscheiden_und_festhalten(
        h,
        heute,
        FORDERUNG,
        sicherheit,
        bezug_dok,
        &wert,
        e.auftrag_id,
    )? && brutto.is_some()
        && betrieb_id.is_some();
    let status = if automatisch { "automatisch" } else { "offen" };
    vorschlag_speichern(
        h,
        heute,
        FORDERUNG,
        bezug_dok,
        &daten,
        sicherheit,
        status,
        Some(e.auftrag_id),
    )?;
    let einschaetzung = forderung_aus(
        &vorschlag(h, FORDERUNG, "dokument", dokument_id)?.expect("eben gespeichert"),
        betriebe,
    );
    if automatisch {
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – als Forderung an den Betrieb übergeben."),
        )?;
    } else {
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &format!("ki:forderung:{dokument_id}"),
                art: ART_FORDERUNG,
                titel: &format!(
                    "Forderung anlegen? {}",
                    kunde
                        .clone()
                        .or(nummer.clone())
                        .unwrap_or_else(|| "Rechnung an Kunden".into())
                ),
                text: &format!(
                    "Die KI hält das für eine eigene Rechnung an einen Kunden (Sicherheit {sicherheit} %): {}{}{}. Beträge so, wie sie in der Rechnung stehen.",
                    betrag_satz(brutto, netto, ust),
                    nummer
                        .as_ref()
                        .map(|n| format!(", Nr. {n}"))
                        .unwrap_or_default(),
                    faellig
                        .map(|f| format!(", fällig {}", datum::anzeigen(f)))
                        .unwrap_or_default()
                ),
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "dokument".into(),
                    id: dokument_id,
                }),
                antworten: antworten_je_betrieb(betriebe, betrieb_id, "Keine eigene Rechnung"),
            },
            false,
        )?;
        vermerken(
            h,
            &e,
            &format!("Sicherheit {sicherheit} % – als Rückfrage."),
        )?;
    }
    Ok(Some(einschaetzung))
}

/// Bestätigte oder automatisch eingeschätzte Forderungen, die S2 noch nicht übernommen hat.
pub fn forderungen_bereit(h: &Haushalt) -> Ergebnis<Vec<ForderungEinschaetzung>> {
    let betriebe = betriebe_lesen(h)?;
    Ok(vorschlaege(h, FORDERUNG, &["angenommen", "automatisch"])?
        .iter()
        .filter(|v| v.daten["ausgangsrechnung"] == json!(true))
        .map(|v| forderung_aus(v, &betriebe))
        .collect())
}

/// S2 hat eine Einschätzung übernommen (`aktion` = „betriebsausgabe“ oder „forderung“).
pub fn uebergeben(h: &Haushalt, aktion: &str, dokument_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    vorschlag_status(h, aktion, ("dokument", dokument_id), "uebergeben")
}

/// Wählt die KI für eine Rechnung die Forderung (eigener Betrieb im Text) oder die Ausgabe?
pub(crate) fn ist_eigene_rechnung(text: &str, betriebe: &[BetriebKurz]) -> bool {
    betriebe.iter().any(|b| name_im_text(&b.name, text))
}

pub(crate) fn aufgabe_beantwortet(
    h: &Haushalt,
    aufgabe: &Aufgabe,
    antwort: Option<&str>,
) -> Ergebnis<()> {
    let (Some(b), Some(antwort)) = (&aufgabe.bezug, antwort) else {
        return Ok(());
    };
    let aktion = match aufgabe.art.as_str() {
        ART_BETRIEBSAUSGABE => BETRIEBSAUSGABE,
        ART_FORDERUNG => FORDERUNG,
        _ => return Ok(()),
    };
    let Some(v) = vorschlag(h, aktion, "dokument", b.id)? else {
        return Ok(());
    };
    match antwort
        .strip_prefix("betrieb:")
        .and_then(|i| i.parse::<i64>().ok())
    {
        Some(gewaehlt) => {
            let mut daten = v.daten.clone();
            if daten["betrieb_id"].as_i64() != Some(gewaehlt) {
                schwellen::korrektur_melden(h, aktion, "dokument", b.id)?;
            }
            daten["betrieb_id"] = json!(gewaehlt);
            vorschlag_speichern(
                h,
                crate::plan::heute(h),
                aktion,
                ("dokument", b.id),
                &daten,
                v.sicherheit,
                "angenommen",
                None,
            )?;
        }
        None => {
            vorschlag_status(h, aktion, ("dokument", b.id), "abgelehnt")?;
            schwellen::korrektur_melden(h, aktion, "dokument", b.id)?;
        }
    }
    Ok(())
}
