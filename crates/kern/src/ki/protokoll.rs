//! Aufträge an die KI: Budget prüfen, Kosten schätzen, senden, Antwort prüfen, protokollieren.
//!
//! Regeln:
//! - Ist die KI aus, fehlt der Schlüssel oder ist das Monatsbudget erreicht, geht nichts hinaus.
//! - Gleicher Inhalt und gleiche Aktion werden nur einmal bezahlt: das geprüfte Ergebnis wird
//!   wiederverwendet (Abnahmefall 18).
//! - Im Protokoll stehen nie Belegtexte oder Schlüssel.

use super::anbindung::{self, Anfrage};
use crate::aufgaben::{self, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

pub const KENNZAHL_KOSTEN: &str = "ki_kosten_monat";

/// Die Anbindung, wie sie eingestellt ist.
pub struct Anbindung {
    pub aktiv: bool,
    pub adresse: String,
    pub modell: String,
    pub(crate) schluessel: String,
    pub zeitlimit_sekunden: u64,
    pub budget: Cent,
    /// Cent je 1 Million Token.
    pub preis_ein: i64,
    pub preis_aus: i64,
}

impl Anbindung {
    pub fn schluessel_eingetragen(&self) -> bool {
        !self.schluessel.is_empty()
    }

    /// Eingeschaltet, mit Schlüssel und Modell. Ein Dienst auf diesem PC oder im eigenen Netz
    /// (Adresse mit http://) braucht keinen Schlüssel.
    pub fn bereit(&self) -> bool {
        self.aktiv && !self.modell.is_empty() && (self.schluessel_eingetragen() || self.lokal())
    }

    /// Schritt 7: Ein Dienst auf diesem PC oder im eigenen Netz (z. B. Ollama, LM Studio).
    /// Schritt 10 · C: bestimmt über die Erkennung `anbindung::ist_lokal` (Rechner der Adresse).
    pub fn lokal(&self) -> bool {
        super::anbindung::ist_lokal(&self.adresse)
    }

    /// Schritt 7: Beide Preise 0: keine Kosten, kein Budget, keine Kostenangaben.
    /// Schritt 10 · C: Bei einem lokalen Modell sind die Preise 0, solange niemand selbst welche
    /// eingetragen hat (siehe [`anbindung`]) – es gilt als „ohne Kosten“.
    pub fn kostenlos(&self) -> bool {
        self.preis_ein == 0 && self.preis_aus == 0
    }
}

fn zahl(h: &Haushalt, schluessel: &str) -> Ergebnis<i64> {
    let wert = einstellungen::lesen(h, schluessel)?;
    Ok(wert
        .trim()
        .parse()
        .ok()
        .filter(|z| *z >= 0)
        .unwrap_or_else(|| {
            einstellungen::definition(schluessel)
                .ok()
                .and_then(|d| d.standard.parse().ok())
                .unwrap_or(0)
        }))
}

/// So lange wartet das Programm auf ein lokales Modell mindestens – auch wenn eine kürzere
/// Wartezeit eingestellt ist: Ein Modell auf der eigenen Grafikkarte braucht für einen Stapel oft
/// mehrere Minuten, und Warten kostet dort nichts.
pub const ZEITLIMIT_LOKAL_SEKUNDEN: u64 = 300;

/// Die Anbindung, wie sie gilt.
///
/// Schritt 10 · C: Für ein **lokales Modell** (Adresse auf diesem PC oder im eigenen Netz) gilt:
/// - Preise 0 (keine Kosten, kein Budget), solange der Haushalt nicht selbst Preise eingetragen
///   hat. Wer für ein lokales Modell Preise einträgt (z. B. weil im Heimnetz nur ein Vermittler
///   zu einem bezahlten Anbieter steht), bekommt Kosten und Budget wie bisher.
/// - Wartezeit mindestens [`ZEITLIMIT_LOKAL_SEKUNDEN`]; eine längere eingestellte gilt.
pub fn anbindung(h: &Haushalt) -> Ergebnis<Anbindung> {
    let adresse = einstellungen::lesen(h, "ki.adresse")?.trim().to_string();
    let lokal = super::anbindung::ist_lokal(&adresse);
    let eigene_preise = einstellungen::gesetzt(h, "ki.preis_eingabe_cent_je_million")?
        || einstellungen::gesetzt(h, "ki.preis_ausgabe_cent_je_million")?;
    let (preis_ein, preis_aus) = if lokal && !eigene_preise {
        (0, 0)
    } else {
        (
            zahl(h, "ki.preis_eingabe_cent_je_million")?,
            zahl(h, "ki.preis_ausgabe_cent_je_million")?,
        )
    };
    let eingestellt = zahl(h, "ki.zeitlimit_sekunden")?.clamp(5, 1800) as u64;
    let zeitlimit_sekunden = if lokal {
        eingestellt.max(ZEITLIMIT_LOKAL_SEKUNDEN)
    } else {
        eingestellt
    };
    Ok(Anbindung {
        aktiv: einstellungen::lesen(h, "ki.aktiv")? == "ja",
        adresse,
        modell: einstellungen::lesen(h, "ki.modell")?.trim().to_string(),
        schluessel: einstellungen::lesen(h, "ki.schluessel")?.trim().to_string(),
        zeitlimit_sekunden,
        budget: Cent::new(zahl(h, "ki.monatsbudget_cent")?),
        preis_ein,
        preis_aus,
    })
}

/// Grobe Schätzung, wenn der Anbieter keinen Verbrauch meldet: 3 Zeichen je Token (eher zu viel).
pub fn token_schaetzen(zeichen: usize) -> u64 {
    (zeichen as u64).div_ceil(3)
}

/// Kosten in Tausendstel Cent, aufgerundet. Preise in Cent je 1 Million Token.
pub fn kosten_millicent(token_ein: u64, token_aus: u64, preis_ein: i64, preis_aus: i64) -> i64 {
    let summe =
        token_ein as u128 * preis_ein.max(0) as u128 + token_aus as u128 * preis_aus.max(0) as u128;
    summe.div_ceil(1000).min(i64::MAX as u128) as i64
}

/// Tausendstel Cent als ganze Cent, aufgerundet (damit das Budget nie unbemerkt überschritten wird).
pub fn als_cent(millicent: i64) -> Cent {
    Cent::new((millicent.max(0) + 999) / 1000)
}

/// Kosten eines einzelnen Auftrags als Text: „0,42 ct“, ab einem Euro „1,07 €“.
pub fn kosten_text(millicent: i64) -> String {
    if millicent <= 0 {
        "keine".into()
    } else if millicent >= 100_000 {
        als_cent(millicent).anzeigen()
    } else {
        let hundertstel = (millicent + 9) / 10;
        format!("{},{:02} ct", hundertstel / 100, hundertstel % 100)
    }
}

fn monat(tag: Tag) -> String {
    datum::iso(tag)[..7].to_string()
}

pub fn monatsname(tag: Tag) -> &'static str {
    [
        "Januar",
        "Februar",
        "März",
        "April",
        "Mai",
        "Juni",
        "Juli",
        "August",
        "September",
        "Oktober",
        "November",
        "Dezember",
    ][tag.month() as usize - 1]
}

/// Verbrauch des Monats von `heute` in Tausendstel Cent.
pub fn verbrauch_millicent(h: &Haushalt, heute: Tag) -> Ergebnis<i64> {
    Ok(h.conn.query_row(
        "SELECT COALESCE(SUM(kosten_millicent), 0) FROM ki_auftrag WHERE substr(tag, 1, 7) = ?1",
        params![monat(heute)],
        |r| r.get(0),
    )?)
}

/// Ist das Monatsbudget erreicht? Ein Budget von 0 € heißt: nichts ausgeben. Kostet die KI nichts
/// (beide Preise 0, lokales Modell), gibt es kein Budget, das erreicht werden könnte.
pub fn budget_erreicht(h: &Haushalt, heute: Tag) -> Ergebnis<bool> {
    let a = anbindung(h)?;
    Ok(
        !a.kostenlos()
            && verbrauch_millicent(h, heute)? >= a.budget.als_cent().saturating_mul(1000),
    )
}

/// Die eine Rechenstelle für „KI-Kosten des Monats“ – mit Rechenweg je Aktion.
/// Kosten je Auftrag sind Bruchteile eines Cents; die Summe wird auf ganze Cent aufgerundet
/// und centgenau auf die Aktionen verteilt.
pub fn kosten_monat(h: &Haushalt, heute: Tag) -> Ergebnis<Kennzahl> {
    let mut stmt = h.conn.prepare(
        "SELECT aktion, SUM(kosten_millicent), COUNT(*) FROM ki_auftrag
         WHERE substr(tag, 1, 7) = ?1 AND kosten_millicent > 0 GROUP BY aktion ORDER BY aktion",
    )?;
    let zeilen: Vec<(String, i64, i64)> = stmt
        .query_map(params![monat(heute)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<Result<_, _>>()?;
    let summe = als_cent(zeilen.iter().map(|z| z.1).sum());
    let anteile: Vec<u64> = zeilen.iter().map(|z| z.1.max(0) as u64).collect();
    let betraege = if zeilen.is_empty() {
        Vec::new()
    } else {
        summe.aufteilen(&anteile)
    };
    let budget = anbindung(h)?.budget;
    Ok(Kennzahl {
        schluessel: KENNZAHL_KOSTEN.into(),
        titel: format!("KI-Kosten {}", monatsname(heute)),
        betrag: summe.into(),
        rechenweg: zeilen
            .iter()
            .zip(betraege)
            .map(|((aktion, _, anzahl), betrag)| RechenZeile {
                text: format!(
                    "{} · {}",
                    super::schwellen::titel(aktion),
                    if *anzahl == 1 {
                        "1 Auftrag".to_string()
                    } else {
                        format!("{anzahl} Aufträge")
                    }
                ),
                betrag: betrag.into(),
            })
            .collect(),
        untertitel: Some(format!("von {} Monatsbudget", budget.anzeigen())),
    })
}

/// Hinweis in „Zu erledigen“, solange das Budget erreicht ist; verschwindet von selbst.
pub(crate) fn budget_melden(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    if h.ist_nur_lesend() {
        return Ok(());
    }
    let a = anbindung(h)?;
    let schluessel = format!("ki:budget:{}", monat(heute));
    if a.aktiv && budget_erreicht(h, heute)? {
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &schluessel,
                art: "ki.budget",
                titel: &format!("KI-Monatsbudget für {} erreicht", monatsname(heute)),
                text: "Bis zum Monatsende geht nichts mehr an die KI. Alles Rechnen läuft weiter; Unklares kommt als Rückfrage. Das Budget lässt sich unter System › Anbindungen › KI ändern.",
                wichtig: false,
                faellig: None,
                bezug: None,
                antworten: Vec::new(),
            },
            false,
        )?;
    } else {
        aufgaben::erledigen_per_schluessel(h, &schluessel, Quelle::Automatik)?;
    }
    Ok(())
}

/// Ein Auftrag an die KI.
pub(crate) struct Auftrag<'a> {
    pub aktion: &'a str,
    /// Feste Anweisung des Programms (ohne Daten des Haushalts) aus der Prompt-Bibliothek
    /// ([`super::prompts`]); Name und Version stehen im Protokoll.
    pub prompt: &'a super::prompts::Fertig,
    /// Der Inhalt, bereits geschwärzt.
    pub text: &'a str,
    /// Das Schwärzen gelang nicht sicher; gesendet wird nur wegen der Einstellung.
    pub ungeschwaerzt: bool,
    pub bezug: Option<(&'a str, i64)>,
    /// Für den Verbindungstest: immer neu senden.
    pub nie_wiederverwenden: bool,
}

/// Warum kein Ergebnis da ist. Der Text ist für Menschen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grund {
    /// KI aus, kein Schlüssel oder kein Modell.
    Aus,
    BudgetErreicht,
    /// Senden oder Antwort misslungen.
    Fehler(String),
}

impl Grund {
    pub fn text(&self) -> String {
        match self {
            Grund::Aus => "Die KI ist aus.".into(),
            Grund::BudgetErreicht => "Das KI-Monatsbudget ist erreicht.".into(),
            Grund::Fehler(t) => t.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ergebnisdaten {
    pub auftrag_id: i64,
    pub json: Value,
    pub wiederverwendet: bool,
}

pub(crate) type Ausgang = Result<Ergebnisdaten, Grund>;

fn hash(aktion: &str, modell: &str, system: &str, text: &str) -> String {
    let mut h = Sha256::new();
    for teil in [aktion, modell, system, text] {
        h.update((teil.len() as u64).to_le_bytes());
        h.update(teil.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

struct Zeile<'a> {
    aktion: &'a str,
    /// „erklaeren v2“ – Name und Version des Prompts (leer: nichts gesendet).
    prompt: &'a str,
    hash: &'a str,
    modell: &'a str,
    zeichen_ein: usize,
    zeichen_aus: usize,
    token_ein: u64,
    token_aus: u64,
    kosten: i64,
    status: &'a str,
    hinweis: &'a str,
    ergebnis: Option<&'a str>,
    ungeschwaerzt: bool,
    bezug: Option<(&'a str, i64)>,
}

fn eintragen(h: &Haushalt, heute: Tag, z: &Zeile) -> Ergebnis<i64> {
    h.conn.execute(
        "INSERT INTO ki_auftrag(zeit, tag, aktion, inhalt_hash, modell, zeichen_ein, zeichen_aus,
            token_ein, token_aus, kosten_millicent, status, hinweis, ergebnis, ungeschwaerzt, bezug_art, bezug_id, prompt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            zeit_schreiben(OffsetDateTime::now_utc()),
            datum::iso(heute),
            z.aktion,
            z.hash,
            z.modell,
            z.zeichen_ein as i64,
            z.zeichen_aus as i64,
            z.token_ein as i64,
            z.token_aus as i64,
            z.kosten,
            z.status,
            z.hinweis,
            z.ergebnis,
            z.ungeschwaerzt,
            z.bezug.map(|b| b.0),
            z.bezug.map(|b| b.1),
            z.prompt,
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Vermerkt, dass für diesen Inhalt nichts gesendet wurde (einmal je Inhalt und Grund).
pub(crate) fn nicht_gesendet(
    h: &Haushalt,
    heute: Tag,
    aktion: &str,
    text: &str,
    bezug: Option<(&str, i64)>,
    hinweis: &str,
) -> Ergebnis<()> {
    let hash = hash(aktion, "", "", text);
    let schon: bool = h.conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM ki_auftrag WHERE aktion = ?1 AND inhalt_hash = ?2
                       AND status = 'nicht_gesendet' AND hinweis = ?3)",
        params![aktion, hash, hinweis],
        |r| r.get(0),
    )?;
    if !schon {
        eintragen(
            h,
            heute,
            &Zeile {
                aktion,
                prompt: "",
                hash: &hash,
                modell: "",
                zeichen_ein: 0,
                zeichen_aus: 0,
                token_ein: 0,
                token_aus: 0,
                kosten: 0,
                status: "nicht_gesendet",
                hinweis,
                ergebnis: None,
                ungeschwaerzt: false,
                bezug,
            },
        )?;
    }
    Ok(())
}

/// Antwort lesen: das JSON-Objekt darin – auch mit Denk-Text, Sätzen davor/danach oder Codeblock
/// (Schritt 7, lokale Modelle; siehe [`super::antwort`]). Was darin steht, prüft jede Aktion selbst.
pub(crate) fn json_objekt(inhalt: &str) -> Option<Value> {
    super::antwort::json_finden(inhalt)
}

/// Was nach dem Vorbereiten eines Auftrags zu tun ist (Schritt 7: lange Arbeiten in Schritten).
pub(crate) enum Vorbereitung {
    /// Schon entschieden: wiederverwendet, KI aus, Budget erreicht, früher unbrauchbar.
    Fertig(Ausgang),
    /// An die KI senden – ohne den Haushalt in der Hand ([`Senden::fragen`]), danach [`abschliessen`].
    Senden(Box<Senden>),
}

/// Ein vorbereiteter Auftrag: alles, was zum Senden und zum späteren Eintragen nötig ist.
pub(crate) struct Senden {
    anfrage: Anfrage,
    aktion: String,
    /// Name und Version des Prompts fürs Protokoll.
    prompt: String,
    hash: String,
    zeichen_ein: usize,
    ungeschwaerzt: bool,
    bezug: Option<(String, i64)>,
    preis_ein: i64,
    preis_aus: i64,
}

impl Senden {
    /// Fragt die KI. Braucht den Haushalt nicht – hier wird gewartet (bis zum Zeitlimit).
    pub fn fragen(&self) -> Result<anbindung::Rohantwort, String> {
        anbindung::fragen(&self.anfrage)
    }

    /// Wie [`Senden::fragen`]; `None`, wenn der Mensch während des Wartens abbricht.
    pub fn fragen_abbrechbar(
        &self,
        abgebrochen: impl Fn() -> bool,
    ) -> Option<Result<anbindung::Rohantwort, String>> {
        anbindung::fragen_abbrechbar(&self.anfrage, abgebrochen)
    }

    /// Kennung des Inhalts (gleicher Inhalt = gleiche Kennung).
    pub(crate) fn kennung(&self) -> &str {
        &self.hash
    }
}

// ── Schritt 7: nie unter der Sperre auf die KI warten ────────────

/// Satz, wenn die KI an einer Stelle gefragt würde, die den Haushalt dabei gesperrt hielte.
pub const NICHT_UNTER_SPERRE: &str = "Die KI wurde hier nicht gefragt, damit das Programm frei bleibt. Was offen ist, bleibt als Rückfrage; „Offenes mit der KI vorbereiten“ holt es nach.";

/// Satz, wenn der Mensch das Warten abgebrochen hat.
pub const ABGEBROCHEN: &str = "Abgebrochen – die KI wurde nicht weiter gefragt.";

/// Satz für einen vorgemerkten Auftrag (nur innerhalb eines Vorabrufs zu sehen, der Durchgang wird
/// zurückgenommen).
const VORGEMERKT: &str = "Wird an die KI gesendet …";

static NUR_OHNE_SPERRE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Das Programmfenster ruft das einmal beim Start: Ab dann wartet [`ausfuehren`] nie mehr selbst
/// auf die KI. Nur ein Vorabruf ([`super::vorabruf`]) fragt – ohne den Haushalt zu sperren.
/// Tests und das Werkzeug `hhb` lassen es aus (dort wartet `ausfuehren` wie bisher).
pub fn nur_ohne_sperre_fragen() {
    NUR_OHNE_SPERRE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Was ein Durchgang des Vorabrufs sammelt.
pub(crate) struct Sammlung {
    /// Antworten (oder Fehler), die schon ohne Sperre geholt wurden – je Inhalt.
    pub beantwortet: std::collections::HashMap<String, Ausgang>,
    /// Aufträge, die in diesem Durchgang gesendet werden müssten.
    pub offen: Vec<Senden>,
    /// Gesetzt: nichts mehr senden, sondern mit diesem Satz als Fehler weitermachen.
    pub nicht_senden: Option<String>,
}

thread_local! {
    static SAMMLUNG: std::cell::RefCell<Option<Sammlung>> = const { std::cell::RefCell::new(None) };
}

/// Führt `f` mit einer Sammlung aus und gibt sie danach zurück (auch bei Fehler).
pub(crate) fn mit_sammlung<T>(s: Sammlung, f: impl FnOnce() -> T) -> (T, Sammlung) {
    struct Weg;
    impl Drop for Weg {
        fn drop(&mut self) {
            SAMMLUNG.with(|x| x.borrow_mut().take());
        }
    }
    SAMMLUNG.with(|x| *x.borrow_mut() = Some(s));
    let weg = Weg;
    let r = f();
    let s = SAMMLUNG
        .with(|x| x.borrow_mut().take())
        .expect("Sammlung gesetzt");
    drop(weg);
    (r, s)
}

/// Fragt die KI ohne den Haushalt in der Hand und trägt die Antwort kurz ein. „Abbrechen“ wirkt
/// schon während des Wartens: dann [`ABGEBROCHEN`] als Fehler (der Auftrag steht im Protokoll).
pub(crate) fn senden_in_schritten(
    z: &impl crate::hintergrund::Zugriff,
    f: &impl crate::hintergrund::Fortschritt,
    heute: Tag,
    s: &Senden,
) -> Ergebnis<Ausgang> {
    match s.fragen_abbrechbar(|| f.abgebrochen()) {
        Some(antwort) => z.mit(|h| abschliessen(h, heute, s, antwort)),
        None => {
            z.mit(|h| abgebrochen_vermerken(h, heute, s))?;
            Ok(Err(Grund::Fehler(ABGEBROCHEN.into())))
        }
    }
}

/// Vermerkt einen Auftrag, auf dessen Antwort nicht mehr gewartet wurde (abgebrochen). Gesendet ist
/// er schon: Die Eingabe wird wie bei einem Fehler geschätzt berechnet (ehrlich fürs Budget).
pub(crate) fn abgebrochen_vermerken(h: &Haushalt, heute: Tag, s: &Senden) -> Ergebnis<()> {
    let token_ein = token_schaetzen(s.zeichen_ein);
    eintragen(
        h,
        heute,
        &Zeile {
            aktion: &s.aktion,
            prompt: &s.prompt,
            hash: &s.hash,
            modell: &s.anfrage.modell,
            zeichen_ein: s.zeichen_ein,
            zeichen_aus: 0,
            token_ein,
            token_aus: 0,
            kosten: kosten_millicent(token_ein, 0, s.preis_ein, s.preis_aus),
            status: "fehler",
            hinweis: "Abgebrochen, bevor die Antwort kam.",
            ergebnis: None,
            ungeschwaerzt: s.ungeschwaerzt,
            bezug: s.bezug.as_ref().map(|(a, i)| (a.as_str(), *i)),
        },
    )?;
    budget_melden(h, heute)?;
    Ok(())
}

/// Prüft und bereitet einen Auftrag vor (kurz, mit dem Haushalt): Wiederverwendung, Budget.
/// `unbrauchbares_erneut`: auch senden, wenn für diesen Inhalt schon einmal eine unbrauchbare
/// Antwort kam (Kategorisieren: lokale Modelle antworten beim zweiten Mal oft brauchbar).
pub(crate) fn vorbereiten(
    h: &Haushalt,
    heute: Tag,
    auftrag: &Auftrag,
    unbrauchbares_erneut: bool,
) -> Ergebnis<Vorbereitung> {
    let a = anbindung(h)?;
    if !a.bereit() || h.ist_nur_lesend() {
        return Ok(Vorbereitung::Fertig(Err(Grund::Aus)));
    }
    let hash = hash(
        auftrag.aktion,
        &a.modell,
        &auftrag.prompt.system,
        auftrag.text,
    );
    if !auftrag.nie_wiederverwenden {
        let frueher: Option<(i64, String, Option<String>, i64)> = h
            .conn
            .query_row(
                "SELECT id, status, ergebnis, kosten_millicent FROM ki_auftrag
                 WHERE aktion = ?1 AND inhalt_hash = ?2
                   AND (status = 'ok' OR (status = 'fehler' AND kosten_millicent > 0))
                 ORDER BY id DESC LIMIT 1",
                params![auftrag.aktion, hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        match frueher {
            Some((id, status, Some(ergebnis), _)) if status == "ok" => {
                if let Some(json) = json_objekt(&ergebnis) {
                    return Ok(Vorbereitung::Fertig(Ok(Ergebnisdaten {
                        auftrag_id: id,
                        json,
                        wiederverwendet: true,
                    })));
                }
            }
            Some((_, status, _, _)) if status == "fehler" && !unbrauchbares_erneut => {
                // Schon einmal bezahlt, die Antwort war unbrauchbar: nicht noch einmal bezahlen.
                return Ok(Vorbereitung::Fertig(Err(Grund::Fehler(
                    "Für diesen Inhalt kam schon einmal eine unbrauchbare Antwort; er wird nicht noch einmal gesendet.".into(),
                ))));
            }
            _ => {}
        }
    }
    let zeichen_ein = auftrag.prompt.system.chars().count() + auftrag.text.chars().count();
    if !a.kostenlos() {
        let verbrauch = verbrauch_millicent(h, heute)?;
        let geschaetzt =
            kosten_millicent(token_schaetzen(zeichen_ein), 0, a.preis_ein, a.preis_aus);
        let grenze = a.budget.als_cent().saturating_mul(1000);
        if verbrauch >= grenze || verbrauch + geschaetzt > grenze {
            nicht_gesendet(
                h,
                heute,
                auftrag.aktion,
                auftrag.text,
                auftrag.bezug,
                "Nicht gesendet: Das Monatsbudget ist erreicht.",
            )?;
            budget_melden(h, heute)?;
            return Ok(Vorbereitung::Fertig(Err(Grund::BudgetErreicht)));
        }
    }
    Ok(Vorbereitung::Senden(Box::new(Senden {
        anfrage: Anfrage {
            adresse: a.adresse.clone(),
            modell: a.modell.clone(),
            schluessel: a.schluessel.clone(),
            system: auftrag.prompt.system.clone(),
            text: auftrag.text.to_string(),
            zeitlimit_sekunden: a.zeitlimit_sekunden,
            temperatur: auftrag.prompt.temperatur,
            // Die Antwortlänge begrenzt bei Anbietern mit Preis die Kosten. Lokale Modelle
            // zählen ihr Nachdenken oft mit – eine Grenze schnitte dort die Antwort ab.
            antwort_token: auftrag.prompt.antwort_token.filter(|_| !a.kostenlos()),
        },
        aktion: auftrag.aktion.to_string(),
        prompt: auftrag.prompt.kennung(),
        hash,
        zeichen_ein,
        ungeschwaerzt: auftrag.ungeschwaerzt,
        bezug: auftrag.bezug.map(|(art, id)| (art.to_string(), id)),
        preis_ein: a.preis_ein,
        preis_aus: a.preis_aus,
    })))
}

/// Trägt die Antwort ein (kurz, mit dem Haushalt): Kosten, Protokoll, geprüftes JSON.
pub(crate) fn abschliessen(
    h: &Haushalt,
    heute: Tag,
    s: &Senden,
    antwort: Result<anbindung::Rohantwort, String>,
) -> Ergebnis<Ausgang> {
    let bezug = s.bezug.as_ref().map(|(art, id)| (art.as_str(), *id));
    let zeile = |status: &'static str| Zeile {
        aktion: &s.aktion,
        prompt: &s.prompt,
        hash: &s.hash,
        modell: &s.anfrage.modell,
        zeichen_ein: s.zeichen_ein,
        zeichen_aus: 0,
        token_ein: 0,
        token_aus: 0,
        kosten: 0,
        status,
        hinweis: "",
        ergebnis: None,
        ungeschwaerzt: s.ungeschwaerzt,
        bezug,
    };
    let roh = match antwort {
        Ok(r) => r,
        Err(text) => {
            // Der Satz kommt vom Programm selbst; sicherheitshalber nie den Schlüssel protokollieren.
            let text = if s.anfrage.schluessel.is_empty() {
                text
            } else {
                text.replace(&s.anfrage.schluessel, "••••")
            };
            eintragen(
                h,
                heute,
                &Zeile {
                    hinweis: &text,
                    ..zeile("fehler")
                },
            )?;
            return Ok(Err(Grund::Fehler(text)));
        }
    };
    let zeichen_aus = roh.inhalt.chars().count();
    let token_ein = roh
        .token_ein
        .unwrap_or_else(|| token_schaetzen(s.zeichen_ein));
    let token_aus = roh
        .token_aus
        .unwrap_or_else(|| token_schaetzen(zeichen_aus));
    let kosten = kosten_millicent(token_ein, token_aus, s.preis_ein, s.preis_aus);
    let Some(json) = json_objekt(&roh.inhalt).map(super::antwort::unsicher_anwenden) else {
        let text = "Die Antwort der KI war nicht verwertbar (kein gültiges JSON).";
        eintragen(
            h,
            heute,
            &Zeile {
                zeichen_aus,
                token_ein,
                token_aus,
                kosten,
                hinweis: text,
                ..zeile("fehler")
            },
        )?;
        budget_melden(h, heute)?;
        return Ok(Err(Grund::Fehler(text.into())));
    };
    let gespeichert = json.to_string();
    let id = eintragen(
        h,
        heute,
        &Zeile {
            zeichen_aus,
            token_ein,
            token_aus,
            kosten,
            hinweis: if s.ungeschwaerzt {
                "Nicht vollständig geschwärzt gesendet (laut Einstellung)."
            } else {
                ""
            },
            ergebnis: Some(&gespeichert),
            ..zeile("ok")
        },
    )?;
    budget_melden(h, heute)?;
    Ok(Ok(Ergebnisdaten {
        auftrag_id: id,
        json,
        wiederverwendet: false,
    }))
}

/// Führt einen Auftrag aus – oder nimmt das Ergebnis eines früheren mit gleichem Inhalt.
/// Hält den Haushalt während des Wartens; lange Arbeiten nehmen [`vorbereiten`] und [`abschliessen`].
///
/// Schritt 7: Läuft ein Vorabruf ([`super::vorabruf`]), wird hier nicht gewartet: Der
/// Auftrag wird vorgemerkt (der Durchgang wird danach zurückgenommen), die Antwort ohne Sperre
/// geholt und im nächsten Durchgang genommen. Im Programmfenster ohne Vorabruf
/// ([`nur_ohne_sperre_fragen`]) wird gar nicht gefragt – nie wartet ein Befehl unter der Sperre.
pub(crate) fn ausfuehren(h: &Haushalt, heute: Tag, auftrag: &Auftrag) -> Ergebnis<Ausgang> {
    let im_vorabruf = SAMMLUNG.with(|x| x.borrow().is_some());
    if im_vorabruf {
        let a = anbindung(h)?;
        if a.bereit() && !h.ist_nur_lesend() {
            let kennung = hash(
                auftrag.aktion,
                &a.modell,
                &auftrag.prompt.system,
                auftrag.text,
            );
            let schon = SAMMLUNG.with(|x| {
                x.borrow()
                    .as_ref()
                    .and_then(|s| s.beantwortet.get(&kennung).cloned())
            });
            if let Some(ausgang) = schon {
                return Ok(ausgang);
            }
        }
    }
    match vorbereiten(h, heute, auftrag, false)? {
        Vorbereitung::Fertig(ausgang) => Ok(ausgang),
        Vorbereitung::Senden(s) if im_vorabruf => Ok(Err(Grund::Fehler(SAMMLUNG.with(|x| {
            let mut x = x.borrow_mut();
            let sammlung = x.as_mut().expect("im Vorabruf");
            if let Some(satz) = &sammlung.nicht_senden {
                return satz.clone();
            }
            if !sammlung.offen.iter().any(|o| o.hash == s.hash) {
                sammlung.offen.push(*s);
            }
            VORGEMERKT.to_string()
        })))),
        Vorbereitung::Senden(_) if NUR_OHNE_SPERRE.load(std::sync::atomic::Ordering::SeqCst) => {
            Ok(Err(Grund::Fehler(NICHT_UNTER_SPERRE.into())))
        }
        Vorbereitung::Senden(s) => {
            let antwort = s.fragen();
            abschliessen(h, heute, &s, antwort)
        }
    }
}

/// Schritt 7: Eine Antwort war lückenhaft. Sie bleibt bezahlt und im Protokoll, wird aber nicht
/// wiederverwendet (ein zweiter Lauf fragt neu statt die Lücken zu übernehmen).
pub(crate) fn nicht_wiederverwenden(h: &Haushalt, auftrag_id: i64) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE ki_auftrag SET ergebnis = NULL WHERE id = ?1",
        params![auftrag_id],
    )?;
    Ok(())
}

/// Die Antwort war JSON, aber inhaltlich nicht brauchbar: als Fehler vermerken (bezahlt bleibt bezahlt).
pub(crate) fn unbrauchbar(h: &Haushalt, auftrag_id: i64, hinweis: &str) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE ki_auftrag SET status = 'fehler', hinweis = ?2, ergebnis = NULL WHERE id = ?1",
        params![auftrag_id, hinweis],
    )?;
    Ok(())
}

/// Ergebnissatz zu einem gelungenen Auftrag nachtragen (ohne Inhalte).
pub(crate) fn hinweis_setzen(h: &Haushalt, auftrag_id: i64, hinweis: &str) -> Ergebnis<()> {
    h.conn.execute(
        "UPDATE ki_auftrag SET hinweis = CASE WHEN hinweis = '' THEN ?2 ELSE hinweis || ' ' || ?2 END
         WHERE id = ?1 AND instr(hinweis, ?2) = 0",
        params![auftrag_id, hinweis],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kosten_rechnen_ohne_kommazahlen() {
        // 1.000 Token Eingabe zu 50 ct je Million = 0,05 ct = 50 Tausendstel.
        assert_eq!(kosten_millicent(1000, 0, 50, 200), 50);
        assert_eq!(kosten_millicent(1000, 500, 50, 200), 150);
        // Aufgerundet: 1 Token kostet nie 0, wenn der Preis nicht 0 ist.
        assert_eq!(kosten_millicent(1, 0, 50, 200), 1);
        assert_eq!(kosten_millicent(0, 0, 50, 200), 0);
        assert_eq!(als_cent(1), Cent::new(1));
        assert_eq!(als_cent(1000), Cent::new(1));
        assert_eq!(als_cent(1001), Cent::new(2));
        assert_eq!(als_cent(0), Cent::new(0));
        assert_eq!(token_schaetzen(10), 4);
    }

    #[test]
    fn kosten_als_text() {
        assert_eq!(kosten_text(0), "keine");
        assert_eq!(kosten_text(150), "0,15 ct");
        assert_eq!(kosten_text(1), "0,01 ct");
        assert_eq!(kosten_text(12_340), "12,34 ct");
        assert_eq!(kosten_text(107_000), "1,07 €");
    }

    #[test]
    fn json_objekt_wird_auch_aus_unordentlichen_antworten_gelesen() {
        assert!(json_objekt(r#"{"art":"rechnung"}"#).is_some());
        assert!(json_objekt("```json\n{\"a\":1}\n```").is_some());
        // Schritt 7: Sätze davor und Denk-Text lokaler Modelle werden überlesen.
        assert_eq!(
            json_objekt("Gern! {\"a\":1}"),
            Some(serde_json::json!({"a": 1}))
        );
        assert!(json_objekt("<think>…</think>{\"a\":1}").is_some());
        assert!(json_objekt("Leider nicht.").is_none());
        assert!(json_objekt("").is_none());
    }
}
