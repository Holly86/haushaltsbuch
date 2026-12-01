//! T4 · Fremdwährung: Kurse mit Beleg (von Hand mit Quelle, aus Exporten erkannt), Umrechnung
//! für Summen über Konten. Siehe docs/PLAN-SCHRITT-4.md.
//!
//! **Kurs** = Euro je 1 Einheit der Fremdwährung, als ganze Zahl in Millionstel
//! (0,92 € je US-Dollar = 920 000). Es gibt nirgends eine Kommazahl.
//!
//! **Rundung** (einzige Stelle: [`umrechnen`], [`kurs_aus_betraegen`], [`kehrwert`]): gerechnet
//! wird mit ganzen Zahlen, gerundet kaufmännisch auf den nächsten ganzen Cent bzw. das nächste
//! Millionstel; genau die Hälfte geht vom Nullpunkt weg (0,5 Cent → 1 Cent, −0,5 Cent → −1 Cent).
//!
//! **Welcher Kurs gilt?** Der jüngste bis einschließlich Stichtag ([`kurs_am`]). Stehen für
//! denselben Tag ein von Hand eingetragener und ein aus einem Umtausch erkannter Kurs da, gilt der
//! von Hand eingetragene (er ist eine bewusste Entscheidung; der Umtauschkurs enthält Gebühren).
//!
//! Die Zahlen, die damit entstehen (Euro-Gegenwert, „Auf allen Konten“), rechnet nur
//! `rechnen.rs`; dieses Modul speichert, prüft und zeigt die Kurse.

use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::rechnen::{self, Kennzahl};
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Ein Euro in Millionstel.
pub const MILLION: i64 = 1_000_000;
/// Größter Kurs, der sich eintragen lässt (1 Einheit = 1.000.000 €) – schützt vor Tippfehlern.
const KURS_HOECHSTENS: i64 = MILLION * MILLION;

pub const EINSTELLUNG_VORLAEUFIG: &str = "kurse.vorlaeufig_ab_tagen";

/// Antwort auf eine Rückfrage dieses Moduls (Aufgaben mit `art` = "kurse.…").
/// Das Modul stellt keine Rückfragen; ein fehlender Kurs steht ehrlich bei der Zahl.
pub fn aufgabe_beantwortet(
    _h: &Haushalt,
    _aufgabe: &crate::aufgaben::Aufgabe,
    _antwort: Option<&str>,
) -> Ergebnis<()> {
    Ok(())
}

// ── Rechnen mit ganzen Zahlen ────────────────────────────────────────────────

/// `zaehler / nenner`, kaufmännisch gerundet (Hälfte weg von null). `nenner` > 0.
fn teilen_gerundet(zaehler: i128, nenner: i128) -> i128 {
    let halb = nenner / 2;
    if zaehler >= 0 {
        (zaehler + halb) / nenner
    } else {
        -((-zaehler + halb) / nenner)
    }
}

/// Betrag in Fremdwährung (in Hundertsteln) → Euro in ganzen Cent.
pub fn umrechnen(betrag: Cent, euro_millionstel: i64) -> Cent {
    let cent = teilen_gerundet(
        i128::from(betrag.als_cent()) * i128::from(euro_millionstel),
        i128::from(MILLION),
    );
    Cent::new(i64::try_from(cent).unwrap_or(if cent < 0 { i64::MIN } else { i64::MAX }))
}

/// Kurs aus zwei Beträgen eines Umtauschs: so viele Euro für so viel Fremdwährung.
/// `None`, wenn ein Betrag null ist oder der Kurs außerhalb des Erlaubten läge.
pub fn kurs_aus_betraegen(euro: Cent, fremd: Cent) -> Option<i64> {
    let (e, f) = (
        i128::from(euro.als_cent().unsigned_abs()),
        i128::from(fremd.als_cent().unsigned_abs()),
    );
    if e == 0 || f == 0 {
        return None;
    }
    let k = teilen_gerundet(e * i128::from(MILLION), f);
    i64::try_from(k)
        .ok()
        .filter(|k| (1..=KURS_HOECHSTENS).contains(k))
}

/// Aus „1 € = x Fremdwährung“ (x in Millionstel) wird „1 Fremdwährung = y €“.
pub fn kehrwert(millionstel: i64) -> Option<i64> {
    if millionstel <= 0 {
        return None;
    }
    let k = teilen_gerundet(
        i128::from(MILLION) * i128::from(MILLION),
        i128::from(millionstel),
    );
    i64::try_from(k)
        .ok()
        .filter(|k| (1..=KURS_HOECHSTENS).contains(k))
}

/// Liest eine Kurszahl wie „0,92“, „1,0870“ oder „163,45“ als Millionstel. Höchstens sechs
/// Nachkommastellen; ein Punkt gilt als Komma, wenn kein Komma dabei ist.
pub fn kurs_lesen(text: &str) -> Option<i64> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let t = if t.contains(',') {
        if t.contains('.') {
            return None;
        }
        t
    } else {
        t.replacen('.', ",", 1)
    };
    let (ganz, nach) = t.split_once(',').unwrap_or((&t, ""));
    if ganz.is_empty()
        || ganz.len() > 7
        || nach.len() > 6
        || !ganz.chars().all(|c| c.is_ascii_digit())
        || !nach.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let ganz: i64 = ganz.parse().ok()?;
    let nach: i64 = format!("{nach:0<6}").parse().ok()?;
    let wert = ganz.checked_mul(MILLION)?.checked_add(nach)?;
    (wert > 0).then_some(wert)
}

/// Kurszahl als Text: mindestens vier, höchstens sechs Nachkommastellen („0,9200“, „0,937500“).
pub fn kurs_zahl(millionstel: i64) -> String {
    let ganz = Cent::new((millionstel / MILLION).saturating_mul(100)).zahl();
    let ganz = ganz.trim_end_matches(",00");
    let mut nach = format!("{:06}", millionstel % MILLION);
    while nach.len() > 4 && nach.ends_with('0') {
        nach.pop();
    }
    format!("{ganz},{nach}")
}

/// „1 USD = 0,9200 €“
pub fn kurs_text(waehrung: &str, millionstel: i64) -> String {
    format!("1 {waehrung} = {} €", kurs_zahl(millionstel))
}

// ── Speichern und Lesen ──────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herkunft {
    /// Von Hand eingetragen, mit Quellenangabe.
    Hand,
    /// Aus einem Umtausch in einem Export erkannt; die Buchung ist der Beleg.
    Export,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kurs {
    pub id: i64,
    pub waehrung: String,
    pub tag: Tag,
    /// Euro je 1 Einheit der Fremdwährung in Millionstel.
    pub euro_millionstel: i64,
    pub herkunft: Herkunft,
    /// Woher der Kurs stammt, z. B. „EZB-Referenzkurs“ oder „Umtausch bei Revolut“.
    pub quelle: String,
    /// So wurde er eingegeben bzw. belegt, z. B. „1 € = 1,0870 USD“.
    pub eingabe: String,
    /// Bei Herkunft Export: die Buchung in der Fremdwährung.
    pub umsatz_id: Option<i64>,
}

impl Kurs {
    /// „Kurs vom 27.11.2026, EZB-Referenzkurs“ – für Rechenwege.
    pub fn beleg(&self) -> String {
        format!("Kurs vom {}, {}", datum::anzeigen(self.tag), self.quelle)
    }
}

const SPALTEN: &str =
    "k.id, k.waehrung, k.tag, k.euro_millionstel, k.herkunft, k.quelle, k.eingabe, k.umsatz_id";
/// Ein Kurs aus einem Export gilt nur, solange seine beiden Buchungen noch da sind.
const BELEGT: &str =
    "(k.herkunft = 'hand' OR (EXISTS (SELECT 1 FROM umsatz u WHERE u.id = k.umsatz_id)
      AND EXISTS (SELECT 1 FROM umsatz u WHERE u.id = k.gegen_umsatz_id)))";

fn aus_zeile(r: &rusqlite::Row<'_>) -> rusqlite::Result<Kurs> {
    let tag: String = r.get(2)?;
    let herkunft: String = r.get(4)?;
    Ok(Kurs {
        id: r.get(0)?,
        waehrung: r.get(1)?,
        tag: datum::lesen(&tag).unwrap_or(Tag::MIN),
        euro_millionstel: r.get(3)?,
        herkunft: if herkunft == "hand" {
            Herkunft::Hand
        } else {
            Herkunft::Export
        },
        quelle: r.get(5)?,
        eingabe: r.get(6)?,
        umsatz_id: r.get(7)?,
    })
}

/// Der jüngste belegte Kurs bis einschließlich Stichtag. Am selben Tag geht „von Hand“ vor.
pub fn kurs_am(h: &Haushalt, waehrung: &str, stichtag: Tag) -> Ergebnis<Option<Kurs>> {
    Ok(h.conn
        .query_row(
            &format!(
                "SELECT {SPALTEN} FROM kurs k WHERE k.waehrung = ?1 AND k.tag <= ?2 AND {BELEGT}
                 ORDER BY k.tag DESC, k.herkunft = 'hand' DESC, k.id DESC LIMIT 1"
            ),
            params![waehrung, datum::iso(stichtag)],
            aus_zeile,
        )
        .optional()?)
}

/// Alle belegten Kurse einer Währung, neueste zuerst.
pub fn kurse(h: &Haushalt, waehrung: &str) -> Ergebnis<Vec<Kurs>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {SPALTEN} FROM kurs k WHERE k.waehrung = ?1 AND {BELEGT}
         ORDER BY k.tag DESC, k.herkunft = 'hand' DESC, k.id DESC"
    ))?;
    let liste = stmt
        .query_map(params![waehrung], aus_zeile)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Ab so vielen Tagen gilt ein Kurs als alt und der Gegenwert als „vorläufig“ (Einstellung).
pub fn vorlaeufig_ab_tagen(h: &Haushalt) -> Ergebnis<i64> {
    let standard = einstellungen::definition(EINSTELLUNG_VORLAEUFIG)?.standard;
    Ok(einstellungen::lesen(h, EINSTELLUNG_VORLAEUFIG)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|t| *t >= 0)
        .unwrap_or_else(|| standard.parse().unwrap_or(7)))
}

fn waehrung_pruefen(text: &str) -> Ergebnis<String> {
    let w = text.trim().to_uppercase();
    if w.len() != 3 || !w.chars().all(|c| c.is_ascii_uppercase()) {
        return Err(Fehler::Ungueltig(
            "Die Währung besteht aus drei Buchstaben, z. B. USD.".into(),
        ));
    }
    if w == "EUR" {
        return Err(Fehler::Ungueltig("Für Euro braucht es keinen Kurs.".into()));
    }
    Ok(w)
}

/// Eingabe im Seitenpanel „Kurs eintragen“ – alles als Text wie im Formular.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KursEingabe {
    pub waehrung: String,
    /// ISO oder deutsch.
    pub tag: String,
    /// Die Zahl, z. B. „0,92“ oder „1,0870“.
    pub kurs: String,
    /// `euro_je_einheit` („1 USD kostet … €“) oder `einheiten_je_euro` („1 € sind … USD“, so
    /// nennt die EZB ihre Referenzkurse).
    pub richtung: String,
    /// Woher der Kurs stammt. Pflicht.
    pub quelle: String,
}

/// Trägt einen Kurs von Hand ein (oder ersetzt den von Hand eingetragenen desselben Tags).
/// Antwort: fertiger Satz.
pub fn eintragen(h: &Haushalt, heute: Tag, e: &KursEingabe) -> Ergebnis<String> {
    h.schreibbar()?;
    let waehrung = waehrung_pruefen(&e.waehrung)?;
    let tag = datum::lesen(&e.tag).ok_or_else(|| {
        Fehler::Ungueltig("Bitte den Tag angeben, an dem der Kurs galt, z. B. 27.11.2026.".into())
    })?;
    if tag > heute {
        return Err(Fehler::Ungueltig(
            "Der Tag liegt in der Zukunft. Ein Kurs lässt sich erst eintragen, wenn es ihn gibt."
                .into(),
        ));
    }
    let zahl = kurs_lesen(&e.kurs).ok_or_else(|| {
        Fehler::Ungueltig(
            "Bitte den Kurs als Zahl größer als null eingeben, z. B. 0,92 (höchstens sechs Stellen nach dem Komma)."
                .into(),
        )
    })?;
    let (millionstel, eingabe) = match e.richtung.as_str() {
        "einheiten_je_euro" => (
            kehrwert(zahl),
            format!("1 € = {} {waehrung}", kurs_zahl(zahl)),
        ),
        _ => (Some(zahl), kurs_text(&waehrung, zahl)),
    };
    let millionstel = millionstel
        .ok_or_else(|| Fehler::Ungueltig("Dieser Kurs ist zu groß oder zu klein.".into()))?;
    let quelle = e.quelle.trim();
    if quelle.is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte angeben, woher der Kurs stammt, z. B. „EZB-Referenzkurs“ oder „Kontoauszug der Bank“."
                .into(),
        ));
    }
    if quelle.chars().count() > 120 {
        return Err(Fehler::Ungueltig(
            "Die Quellenangabe ist zu lang (höchstens 120 Zeichen).".into(),
        ));
    }
    let punkt = h.schritt()?;
    h.conn.execute(
        "INSERT INTO kurs(waehrung, tag, euro_millionstel, herkunft, quelle, eingabe, erfasst_am)
         VALUES (?1, ?2, ?3, 'hand', ?4, ?5, ?6)
         ON CONFLICT(waehrung, tag, herkunft) DO UPDATE SET
             euro_millionstel = excluded.euro_millionstel, quelle = excluded.quelle,
             eingabe = excluded.eingabe, erfasst_am = excluded.erfasst_am",
        params![
            waehrung,
            datum::iso(tag),
            millionstel,
            quelle,
            eingabe,
            datum::iso(heute)
        ],
    )?;
    let text = format!(
        "Kurs für {waehrung} am {} eingetragen: {} ({quelle}).",
        datum::anzeigen(tag),
        kurs_text(&waehrung, millionstel)
    );
    h.protokollieren(Quelle::Hand, "kurs", &text)?;
    punkt.commit()?;
    Ok(text)
}

/// Entfernt einen von Hand eingetragenen Kurs. Kurse aus Exporten hängen an ihrer Buchung.
pub fn loeschen(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let kurs: Option<Kurs> = h
        .conn
        .query_row(
            &format!("SELECT {SPALTEN} FROM kurs k WHERE k.id = ?1"),
            params![id],
            aus_zeile,
        )
        .optional()?;
    let Some(kurs) = kurs else {
        return Err(Fehler::Ungueltig("Diesen Kurs gibt es nicht mehr.".into()));
    };
    if kurs.herkunft != Herkunft::Hand {
        return Err(Fehler::Ungueltig(
            "Dieser Kurs stammt aus einem Umtausch und gehört zu seiner Buchung. Er lässt sich nicht einzeln entfernen – ein von Hand eingetragener Kurs für denselben Tag geht ihm aber vor."
                .into(),
        ));
    }
    let punkt = h.schritt()?;
    h.conn
        .execute("DELETE FROM kurs WHERE id = ?1", params![id])?;
    let text = format!(
        "Kurs für {} vom {} entfernt.",
        kurs.waehrung,
        datum::anzeigen(kurs.tag)
    );
    h.protokollieren(Quelle::Hand, "kurs", &text)?;
    punkt.commit()?;
    Ok(text)
}

// ── Umtausch in Exporten erkennen ────────────────────────────────────────────

/// Wörter, an denen ein Umtausch zu erkennen ist (klein geschrieben).
const UMTAUSCH_WOERTER: &[&str] = &[
    "exchange",
    "umtausch",
    "umgetauscht",
    "getauscht",
    "währungstausch",
    "waehrungstausch",
    "währungswechsel",
    "devisen",
    "conversion",
    "converted",
];

struct Seite {
    id: i64,
    konto_id: i64,
    bank: String,
    waehrung: String,
    tag: String,
    cent: i64,
    text: String,
}

/// Sucht in den gebuchten Umsätzen nach Umtausch-Paaren (Euro-Konto ↔ Konto in Fremdwährung)
/// und hält den tatsächlichen Kurs fest: Euro-Betrag ÷ Fremdwährungsbetrag, ganzzahlig auf
/// Millionstel gerundet. Der Euro-Betrag enthält die Gebühr des Umtauschs, wenn der Export sie
/// zum Betrag rechnet – der Kurs ist also der, zu dem wirklich getauscht wurde.
///
/// Ein Paar gilt nur, wenn alles zusammenpasst: beide aus einem Export oder Abruf, derselbe Tag,
/// dieselbe Bank, entgegengesetzte Vorzeichen, in beiden Texten ein Umtausch-Wort, und jede Seite
/// nennt die Währung der anderen („Exchanged to USD“ / „Exchanged from EUR“). Gibt es an einem
/// Tag mehrere Umtausche derselben Währung, wird nur gepaart, wenn es eindeutig ist (je Richtung
/// genau eine Buchung auf jeder Seite); sonst entsteht kein Kurs – lieber keiner als ein falscher.
///
/// Mehrfach aufrufbar; Antwort: Zahl der neu festgehaltenen Kurse.
pub fn aus_umtausch_erkennen(h: &Haushalt) -> Ergebnis<usize> {
    let heute = time::OffsetDateTime::now_utc().date();
    if h.ist_nur_lesend() {
        return Ok(0);
    }
    let mut stmt = h.conn.prepare(
        "SELECT u.id, u.konto_id, k.bank, k.waehrung, u.datum, u.betrag_cent,
                u.gegenpartei || ' ' || u.verwendungszweck
         FROM umsatz u JOIN konto k ON k.id = u.konto_id
         JOIN herkunft q ON q.id = u.herkunft_id
         WHERE u.stufe <> 'vorgemerkt' AND u.betrag_cent <> 0 AND q.art IN ('export', 'abruf')
           AND NOT EXISTS (SELECT 1 FROM kurs x WHERE x.umsatz_id = u.id OR x.gegen_umsatz_id = u.id)
         ORDER BY u.datum, u.id",
    )?;
    let alle: Vec<Seite> = stmt
        .query_map([], |r| {
            Ok(Seite {
                id: r.get(0)?,
                konto_id: r.get(1)?,
                bank: r.get(2)?,
                waehrung: r.get(3)?,
                tag: r.get(4)?,
                cent: r.get(5)?,
                text: r.get::<_, String>(6)?.to_lowercase(),
            })
        })?
        .collect::<Result<_, _>>()?;
    let umtausch: Vec<&Seite> = alle
        .iter()
        .filter(|s| UMTAUSCH_WOERTER.iter().any(|w| s.text.contains(w)))
        .collect();
    let nennt = |s: &Seite, waehrung: &str| {
        let w = waehrung.to_lowercase();
        s.text
            .split(|c: char| !c.is_alphanumeric())
            .any(|wort| wort == w)
    };
    let mut neu = 0;
    let punkt = h.schritt()?;
    for fremd in umtausch.iter().filter(|s| s.waehrung != "EUR") {
        let passt = |e: &&&Seite, f: &Seite| {
            e.waehrung == "EUR"
                && e.tag == f.tag
                && e.bank == f.bank
                && e.konto_id != f.konto_id
                && (e.cent < 0) != (f.cent < 0)
                && nennt(e, &f.waehrung)
                && nennt(f, "EUR")
        };
        let euro: Vec<&&Seite> = umtausch.iter().filter(|e| passt(e, fremd)).collect();
        let [euro] = euro.as_slice() else {
            continue;
        };
        // Eindeutig auch von der anderen Seite: genau diese eine Fremdwährungsbuchung passt.
        let gegenprobe = umtausch
            .iter()
            .filter(|f| f.waehrung == fremd.waehrung && passt(euro, f))
            .count();
        if gegenprobe != 1 {
            continue;
        }
        let Some(millionstel) = kurs_aus_betraegen(Cent::new(euro.cent), Cent::new(fremd.cent))
        else {
            continue;
        };
        let eingabe = format!(
            "{} für {}",
            Cent::new(euro.cent).betrag().anzeigen(),
            betrag_in(Cent::new(fremd.cent).betrag(), &fremd.waehrung).text
        );
        let quelle = if fremd.bank.is_empty() {
            "tatsächlicher Kurs eines Umtauschs".to_string()
        } else {
            format!("tatsächlicher Kurs eines Umtauschs bei {}", fremd.bank)
        };
        // Je Währung und Tag ein Kurs aus Exporten: der zuletzt gebuchte Umtausch gilt.
        h.conn.execute(
            "INSERT INTO kurs(waehrung, tag, euro_millionstel, herkunft, quelle, eingabe,
                              umsatz_id, gegen_umsatz_id, erfasst_am)
             VALUES (?1, ?2, ?3, 'export', ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(waehrung, tag, herkunft) DO UPDATE SET
                 euro_millionstel = excluded.euro_millionstel, quelle = excluded.quelle,
                 eingabe = excluded.eingabe, umsatz_id = excluded.umsatz_id,
                 gegen_umsatz_id = excluded.gegen_umsatz_id, erfasst_am = excluded.erfasst_am",
            params![
                fremd.waehrung,
                fremd.tag,
                millionstel,
                quelle,
                eingabe,
                fremd.id,
                euro.id,
                datum::iso(heute)
            ],
        )?;
        let tag_text = datum::lesen(&fremd.tag)
            .map(datum::anzeigen)
            .unwrap_or_else(|| fremd.tag.clone());
        h.protokollieren(
            Quelle::Automatik,
            "kurs",
            &format!(
                "Kurs für {} am {tag_text} aus einem Umtausch erkannt: {} ({eingabe}).",
                fremd.waehrung,
                kurs_text(&fremd.waehrung, millionstel)
            ),
        )?;
        neu += 1;
    }
    // Kurse, deren Buchung es nicht mehr gibt, haben keinen Beleg mehr.
    h.conn.execute(
        "DELETE FROM kurs WHERE herkunft = 'export' AND (
             NOT EXISTS (SELECT 1 FROM umsatz u WHERE u.id = kurs.umsatz_id)
             OR NOT EXISTS (SELECT 1 FROM umsatz u WHERE u.id = kurs.gegen_umsatz_id))",
        [],
    )?;
    punkt.commit()?;
    Ok(neu)
}

// ── Anzeige ──────────────────────────────────────────────────────────────────

/// Betrag in der Währung des Kontos: „1.234,56 €“ bzw. „250,00 USD“.
pub fn betrag_in(c: Cent, waehrung: &str) -> BetragAnzeige {
    let mut b = BetragAnzeige::from(c);
    if waehrung != "EUR" {
        b.text = format!("{} {waehrung}", c.zahl());
    }
    b
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KursZeile {
    pub id: i64,
    /// „27.11.2026“
    pub tag: String,
    /// „1 USD = 0,9200 €“
    pub kurs: String,
    /// „von Hand eingetragen“ oder „aus einem Umtausch erkannt“
    pub herkunft: String,
    /// Quellenangabe, z. B. „EZB-Referenzkurs“.
    pub quelle: String,
    /// Wie eingegeben bzw. belegt, wenn es vom gespeicherten Kurs abweicht; sonst leer.
    pub eingabe: String,
    /// Dieser Kurs gilt heute für die Umrechnung.
    pub gilt: bool,
    /// Nur von Hand eingetragene Kurse lassen sich entfernen.
    pub loeschbar: bool,
    /// Bei Kursen aus einem Umtausch: die Buchung (Sprung nach Geld › Buchungen).
    pub buchung_id: Option<i64>,
}

/// Alles zur Umrechnung eines Kontos in Fremdwährung (Seitenpanel Geld › Konten).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KontoKurse {
    pub konto_id: i64,
    pub name: String,
    pub waehrung: String,
    /// Euro-Gegenwert heute mit Rechenweg (Kurs, Datum, Quelle); fehlt ohne Kurs.
    pub gegenwert: Option<Kennzahl>,
    /// Der Kurs ist älter als eingestellt: Der Gegenwert ist vorläufig.
    pub vorlaeufig: bool,
    /// Kurz für die Pille: „Kurs vom 27.11.2026“, „vorläufig · Kurs vom 10.11.2026“, „Kurs fehlt“.
    pub zustand: String,
    /// `gut`, `achtung`.
    pub ton: &'static str,
    /// Ein Satz, was das für die Summen heißt.
    pub hinweis: String,
    pub kurse: Vec<KursZeile>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KurseAnsicht {
    pub konten: Vec<KontoKurse>,
    /// Vorbelegung für „Kurs eintragen“: heute, „30.11.2026“.
    pub heute: String,
    pub nur_lesen: bool,
    /// Erklärung zur Eingabe, mit der eingestellten Frist.
    pub erklaerung: String,
}

/// Alle aktiven Konten in Fremdwährung mit Gegenwert und Kursen.
pub fn ansicht(h: &Haushalt, heute: Tag) -> Ergebnis<KurseAnsicht> {
    let konten: Vec<(i64, String, String)> = h
        .conn
        .prepare(
            "SELECT id, name, waehrung FROM konto WHERE aktiv = 1 AND waehrung <> 'EUR'
             ORDER BY sortierung, id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let tage = vorlaeufig_ab_tagen(h)?;
    let mut liste = Vec::new();
    for (konto_id, name, waehrung) in konten {
        let aktuell = kurs_am(h, &waehrung, heute)?;
        let gegenwert = rechnen::euro_gegenwert(h, konto_id, heute)?;
        let vorlaeufig = match &aktuell {
            Some(k) => rechnen::kurs_ist_alt(h, k, heute)?,
            None => false,
        };
        let (zustand, ton, hinweis) = match &aktuell {
            None => (
                "Kurs fehlt".to_string(),
                "achtung",
                format!(
                    "Für {waehrung} ist bis heute kein Kurs hinterlegt. Das Konto zählt deshalb nicht in „Auf allen Konten“ – lieber eine Lücke als eine geschätzte Zahl."
                ),
            ),
            Some(k) if vorlaeufig => (
                format!("vorläufig · Kurs vom {}", datum::anzeigen(k.tag)),
                "achtung",
                format!(
                    "Der Kurs ist älter als {}. Der Gegenwert zählt in „Auf allen Konten“ mit, gilt aber als vorläufig, bis ein neuerer Kurs eingetragen ist.",
                    tage_text(tage)
                ),
            ),
            Some(k) => (
                format!("Kurs vom {}", datum::anzeigen(k.tag)),
                "gut",
                "Der Gegenwert zählt in „Auf allen Konten“ mit.".to_string(),
            ),
        };
        let kurse = kurse(h, &waehrung)?
            .into_iter()
            .map(|k| KursZeile {
                id: k.id,
                tag: datum::anzeigen(k.tag),
                kurs: kurs_text(&k.waehrung, k.euro_millionstel),
                herkunft: match k.herkunft {
                    Herkunft::Hand => "von Hand eingetragen".into(),
                    Herkunft::Export => "aus einem Umtausch erkannt".into(),
                },
                eingabe: if k.eingabe == kurs_text(&k.waehrung, k.euro_millionstel) {
                    String::new()
                } else {
                    k.eingabe.clone()
                },
                quelle: k.quelle,
                gilt: aktuell.as_ref().is_some_and(|a| a.id == k.id),
                loeschbar: k.herkunft == Herkunft::Hand,
                buchung_id: k.umsatz_id,
            })
            .collect();
        liste.push(KontoKurse {
            konto_id,
            name,
            waehrung,
            gegenwert,
            vorlaeufig,
            zustand,
            ton,
            hinweis,
            kurse,
        });
    }
    Ok(KurseAnsicht {
        konten: liste,
        heute: datum::anzeigen(heute),
        nur_lesen: h.ist_nur_lesend(),
        erklaerung: format!(
            "Gerechnet wird mit dem jüngsten Kurs bis zum jeweiligen Tag. Ist er älter als {}, gilt der Gegenwert als vorläufig. Umgerechnet wird auf ganze Cent (kaufmännisch gerundet).",
            tage_text(tage)
        ),
    })
}

pub(crate) fn tage_text(tage: i64) -> String {
    if tage == 1 {
        "1 Tag".into()
    } else {
        format!("{tage} Tage")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umrechnen_centgenau_und_kaufmaennisch() {
        assert_eq!(umrechnen(Cent::new(25_000), 920_000), Cent::new(23_000));
        // 0,01 USD × 0,5 = 0,005 € → 0,01 €; negativ entsprechend weg von null.
        assert_eq!(umrechnen(Cent::new(1), 500_000), Cent::new(1));
        assert_eq!(umrechnen(Cent::new(-1), 500_000), Cent::new(-1));
        assert_eq!(umrechnen(Cent::new(1), 499_999), Cent::NULL);
        assert_eq!(umrechnen(Cent::new(-1), 499_999), Cent::NULL);
        // 107,20 USD × 0,937500 = 100,50 €
        assert_eq!(umrechnen(Cent::new(10_720), 937_500), Cent::new(10_050));
        assert_eq!(umrechnen(Cent::NULL, 920_000), Cent::NULL);
        // Große Beträge laufen nicht über.
        assert_eq!(
            umrechnen(Cent::new(90_000_000_000_000), 1_500_000),
            Cent::new(135_000_000_000_000)
        );
    }

    #[test]
    fn kurs_aus_umtausch_und_kehrwert() {
        assert_eq!(
            kurs_aus_betraegen(Cent::new(-10_050), Cent::new(10_720)),
            Some(937_500)
        );
        assert_eq!(
            kurs_aus_betraegen(Cent::new(10_000), Cent::new(-10_720)),
            Some(932_836)
        );
        assert_eq!(kurs_aus_betraegen(Cent::NULL, Cent::new(5)), None);
        assert_eq!(kurs_aus_betraegen(Cent::new(5), Cent::NULL), None);
        // 1 € = 1,0870 USD → 1 USD = 0,919963 €
        assert_eq!(kehrwert(1_087_000), Some(919_963));
        assert_eq!(kehrwert(1_000_000), Some(1_000_000));
        assert_eq!(kehrwert(0), None);
    }

    #[test]
    fn kurszahl_lesen_und_zeigen() {
        assert_eq!(kurs_lesen("0,92"), Some(920_000));
        assert_eq!(kurs_lesen(" 1,0870 "), Some(1_087_000));
        assert_eq!(kurs_lesen("0.92"), Some(920_000));
        assert_eq!(kurs_lesen("163,45"), Some(163_450_000));
        assert_eq!(kurs_lesen("2"), Some(2_000_000));
        assert_eq!(kurs_lesen("0,000001"), Some(1));
        for falsch in [
            "",
            "0",
            "0,0",
            "-1",
            "1,2345678",
            "1.000,5",
            "abc",
            ",5",
            "1,2,3",
        ] {
            assert_eq!(kurs_lesen(falsch), None, "{falsch}");
        }
        assert_eq!(kurs_zahl(920_000), "0,9200");
        assert_eq!(kurs_zahl(937_500), "0,9375");
        assert_eq!(kurs_zahl(919_963), "0,919963");
        assert_eq!(kurs_zahl(163_450_000), "163,4500");
        assert_eq!(kurs_zahl(1_234_000_000), "1.234,0000");
        assert_eq!(kurs_text("USD", 920_000), "1 USD = 0,9200 €");
    }
}
