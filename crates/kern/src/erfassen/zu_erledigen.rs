//! „Zu erledigen“: fertige Ansicht für den Start und die Aufgaben, die AP4 selbst meldet.

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use std::collections::HashSet;

/// So viele Punkte stehen sofort auf dem Start; der Rest hinter „Alle n zeigen“.
pub const SOFORT_SICHTBAR: usize = 5;

/// Schritt 10 · A: Ab so vielen gleichartigen Aufgaben wird gebündelt („4 Konten ohne Kontoauszug“).
pub const BUENDELN_AB: usize = 3;

/// Schritt 10 · A: Eine Frist gilt als „nah“, wenn sie in höchstens so vielen Tagen abläuft.
pub const FRIST_NAH_TAGE: i64 = 7;

/// Konto mit Auszug oder Import hat zu lange keinen Kontoauszug als Nachweis.
pub const ART_AUSZUG_FEHLT: &str = "erfassen.auszug_fehlt";
/// Konto mit Zugang Auszug oder Import hat keine IBAN – der Eingang findet es dann schlecht.
pub const ART_IBAN_FEHLT: &str = "erfassen.iban_fehlt";

const EINSTELLUNG_TAGE: &str = "aufgaben.auszug_fehlt_nach_tagen";

/// Wohin der Sprung-Knopf „→“ einer Aufgabe führt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sprung {
    /// Beschriftung ohne Pfeil, z. B. „Konto ansehen“.
    pub text: String,
    /// Bereich, z. B. `geld`, `eingang`, `einstellungen`.
    pub seite: String,
    /// Reiter klein mit Bindestrichen, z. B. `konten`, `konten-und-banken`.
    pub reiter: Option<String>,
    /// Kennung des Eintrags auf der Zielseite (Konto, Buchung, Dokument).
    pub id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AufgabeAnzeige {
    pub id: i64,
    pub art: String,
    /// Kurzes Etikett links, z. B. „Rückfrage“, „Nachweis fehlt“.
    pub etikett: String,
    /// Farbe des Etiketts: `wichtig` (rot, Achtung), `info` (blau) oder `neutral` (grau).
    pub ton: String,
    pub wichtig: bool,
    pub titel: String,
    pub text: String,
    /// z. B. „bis 03.12.“, „bis heute“, „überfällig seit 28.11.“
    pub faellig: Option<String>,
    pub ueberfaellig: bool,
    pub antworten: Vec<Antwort>,
    /// Erledigt sich von selbst, sobald die Ursache behoben ist (kein Knopf „Erledigt“).
    pub von_selbst: bool,
    pub sprung: Option<Sprung>,
}

/// Schritt 10 · A: Eine Zeile der Liste – eine einzelne Aufgabe oder ein Bündel gleichartiger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Punkt {
    /// „a:12“ (Aufgabe 12) oder „b:erfassen.auszug_fehlt“ (Bündel dieser Art).
    pub kennung: String,
    pub buendel: bool,
    pub etikett: String,
    pub ton: String,
    /// Titel der Aufgabe bzw. „Kontoauszug fehlt für 4 Konten“.
    pub titel: String,
    /// Früheste Fälligkeit im Punkt.
    pub faellig: Option<String>,
    pub ueberfaellig: bool,
    /// Die Aufgaben des Punkts (bei einer einzelnen genau eine), in Rangfolge.
    pub aufgaben: Vec<i64>,
    /// Nur bei Bündeln: Sprung zu der Seite, auf der sich alle zusammen abarbeiten lassen.
    pub sprung: Option<Sprung>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZuErledigenAnsicht {
    /// „9 Entscheidungen“, „1 Entscheidung“ oder „Zu erledigen“, wenn nichts offen ist.
    pub titel: String,
    /// Anzahl der Punkte (Bündel zählen einmal) – auch der Zähler in der Seitenleiste.
    pub anzahl: usize,
    /// Anzahl der einzelnen Aufgaben dahinter.
    pub einzeln: usize,
    /// Die Liste in Rangfolge; `aufgaben` enthält dieselben Aufgaben in derselben Reihenfolge.
    pub punkte: Vec<Punkt>,
    /// Davon wichtig (rot). Bestimmt die Farbe des Zählers in der Seitenleiste.
    pub wichtige: usize,
    pub sofort_sichtbar: usize,
    /// „Alle 9 zeigen“, wenn mehr als [`SOFORT_SICHTBAR`] offen sind.
    pub alle_zeigen: Option<String>,
    /// Text, wenn nichts offen ist.
    pub leer: String,
    pub aufgaben: Vec<AufgabeAnzeige>,
}

/// Aktualisiert die Aufgaben dieses Moduls: neue melden, behobene selbst erledigen.
/// Ein Schlüssel je Sachverhalt verhindert Doppelte.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let tx = h.schritt()?;
    let offen = aufgaben::offene(h)?;
    let mut aktuell = auszug_fehlt(h, heute)?;
    aktuell.extend(iban_fehlt(h)?);
    for a in offen {
        if (a.art == ART_AUSZUG_FEHLT || a.art == ART_IBAN_FEHLT)
            && !aktuell.contains(&a.schluessel)
        {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    tx.commit()?;
    // Aufgaben anderer Bereiche, die vom Datum abhängen.
    crate::abschluss::aufgaben_aktualisieren(h, heute)?;
    crate::besitz::aufgaben_aktualisieren(h, heute)?;
    crate::energie::aufgaben_aktualisieren(h, heute)?;
    crate::vertraege::fristen::aufgaben_aktualisieren(h, heute)?;
    // Schritt 3
    crate::steuermappe::aufgaben_aktualisieren(h, heute)?;
    crate::paperless::aufgaben_aktualisieren(h, heute)?;
    crate::ordner::aufgaben_aktualisieren(h, heute)?;
    crate::nebenkosten::aufgaben_aktualisieren(h, heute)?;
    crate::betrieb::aufgaben_aktualisieren(h, heute)?; // ruft auch die Übergabe
    crate::betrieb::ki_uebernehmen(h)?; // KI-Vorschläge (Forderung, Betriebsausgabe) übernehmen
    crate::auszug::anfangsstand::aktualisieren(h)?; // R2: Anfangsstand aus dem Kontoauszug
    crate::konten::abgleich::aufgaben_aktualisieren(h, heute)?; // Schritt 10 · C: Stand abgleichen

    crate::vorschlaege::aktualisieren(h)?; // Schritt 6 · R3: Vertrag, Planposten, Besitz aus Buchungen
    crate::kategorien::erstattungen::aufgaben_aktualisieren(h)?; // Schritt 9 · G: Erstattungen
    crate::berichte::aufgaben_aktualisieren(h, heute)?; // Schritt 10 · R: Monatsbericht lesen
    Ok(())
}

fn grenze_tage(h: &Haushalt) -> Ergebnis<i64> {
    let standard = einstellungen::definition(EINSTELLUNG_TAGE)?
        .standard
        .parse::<i64>()
        .unwrap_or(35);
    Ok(einstellungen::lesen(h, EINSTELLUNG_TAGE)?
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|t| *t >= 1)
        .unwrap_or(standard))
}

fn tage_text(tage: i64) -> String {
    if tage == 1 {
        "1 Tag".into()
    } else {
        format!("{tage} Tagen")
    }
}

/// Meldet „Kontoauszug fehlt“ und gibt die Schlüssel zurück, die jetzt gelten.
/// Der Schlüssel enthält den Stand des letzten Nachweises: „Ist in Ordnung“ blendet die Aufgabe
/// aus, bis ein neuer Auszug kommt und danach wieder zu lange keiner.
fn auszug_fehlt(h: &Haushalt, heute: Tag) -> Ergebnis<HashSet<String>> {
    let grenze = grenze_tage(h)?;
    let mut stmt = h.conn.prepare(
        "SELECT k.id, k.name, k.anfangsdatum, (SELECT MAX(bis) FROM nachweis n WHERE n.konto_id = k.id)
         FROM konto k
         WHERE k.aktiv = 1 AND k.zugang IN ('auszug', 'import')
         ORDER BY k.sortierung, k.id",
    )?;
    let konten: Vec<(i64, String, String, Option<String>)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut schluessel = HashSet::new();
    for (id, name, anfang, _nur_auszug) in konten {
        // Schritt 10 · C: Auch ein passender Abgleich mit der Banking-App ist ein Nachweis. Wer
        // ein Konto nur so belegt oder nur Exporte einliest (nie ein Kontoauszug), wird an den
        // Abgleich erinnert (`konten::abgleich`), nicht an einen Kontoauszug.
        let juengster = crate::konten::abgleich::nachweis(h, id)?;
        if (juengster.is_some() && crate::konten::abgleich::auszug_bis(h, id)?.is_none())
            || crate::konten::abgleich::nur_exporte(h, id)?
        {
            continue;
        }
        let nachweis = juengster.map(|n| n.bis);
        let Some(bezug) = nachweis.or_else(|| datum::lesen(&anfang)) else {
            continue;
        };
        let tage = (heute - bezug).whole_days();
        if tage <= grenze {
            continue;
        }
        let s = format!("{ART_AUSZUG_FEHLT}:konto:{id}:{}", datum::iso(bezug));
        let text = match nachweis {
            Some(n) => format!(
                "Letzter Nachweis bis {}, seit {} kein Kontoauszug. Bis dahin bleibt der Stand vorläufig.",
                datum::anzeigen(n),
                tage_text(tage)
            ),
            None => format!(
                "Seit dem Anfangsdatum {} ({} her) noch kein Kontoauszug. Bis dahin bleibt der Stand vorläufig.",
                datum::anzeigen(bezug),
                tage_text(tage).replace("Tagen", "Tage")
            ),
        };
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &s,
                art: ART_AUSZUG_FEHLT,
                titel: &format!("Kontoauszug für {name} fehlt"),
                text: &text,
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "konto".into(),
                    id,
                }),
                antworten: vec![Antwort {
                    kennung: "ok".into(),
                    text: "Ist in Ordnung".into(),
                }],
            },
            false,
        )?;
        schluessel.insert(s);
    }
    Ok(schluessel)
}

fn iban_fehlt(h: &Haushalt) -> Ergebnis<HashSet<String>> {
    let mut stmt = h.conn.prepare(
        "SELECT id, name, zugang, art = 'kreditkarte' FROM konto
         WHERE aktiv = 1 AND zugang IN ('auszug', 'import') AND trim(COALESCE(iban, '')) = ''
           AND NOT (art = 'kreditkarte' AND trim(COALESCE(kartennummer, '')) <> '')
         ORDER BY sortierung, id",
    )?;
    let konten: Vec<(i64, String, String, bool)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut schluessel = HashSet::new();
    for (id, name, zugang, karte) in konten {
        let s = format!("{ART_IBAN_FEHLT}:konto:{id}");
        let woher = if zugang == "import" {
            "Exporte"
        } else {
            "Kontoauszüge"
        };
        aufgaben::melden(
            h,
            &NeueAufgabe {
                schluessel: &s,
                art: ART_IBAN_FEHLT,
                // Schritt 7 · B: Kreditkarten haben statt der IBAN eine Kartennummer.
                titel: &if karte {
                    format!("Kartennummer für {name} fehlt")
                } else {
                    format!("IBAN für {name} fehlt")
                },
                text: &if karte {
                    format!(
                        "Über die letzten vier Ziffern der Karte ordnet der Eingang {woher} sicher diesem Konto zu. Ohne sie zählt nur der Name."
                    )
                } else {
                    format!(
                        "Über die IBAN ordnet der Eingang {woher} sicher diesem Konto zu. Ohne sie zählt nur der Name."
                    )
                },
                wichtig: false,
                faellig: None,
                bezug: Some(Bezug {
                    art: "konto".into(),
                    id,
                }),
                antworten: vec![
                    Antwort {
                        kennung: "keine_iban".into(),
                        text: if karte {
                            "Nummer nicht zur Hand".into()
                        } else {
                            "Hat keine IBAN".into()
                        },
                    },
                    Antwort {
                        kennung: "von_hand".into(),
                        text: "Nur von Hand führen".into(),
                    },
                ],
            },
            false,
        )?;
        schluessel.insert(s);
    }
    Ok(schluessel)
}

/// Fälligkeit als Text und ob sie schon vorbei ist.
/// Gleiches Jahr: „bis 03.12.“; anderes Jahr: „bis 04.01.2027“; heute: „bis heute“;
/// vorbei: „überfällig seit 28.11.“.
pub fn faellig_text(faellig: Tag, heute: Tag) -> (String, bool) {
    let tag = if faellig.year() == heute.year() {
        datum::anzeigen_kurz(faellig)
    } else {
        datum::anzeigen(faellig)
    };
    if faellig < heute {
        (format!("überfällig seit {tag}"), true)
    } else if faellig == heute {
        ("bis heute".into(), false)
    } else {
        (format!("bis {tag}"), false)
    }
}

fn etikett(a: &Aufgabe) -> (&'static str, &'static str) {
    let (text, ton) = match a.art.as_str() {
        ART_AUSZUG_FEHLT => ("Nachweis fehlt", "neutral"),
        ART_IBAN_FEHLT if a.titel.starts_with("Kartennummer") => ("Kartennummer fehlt", "neutral"),
        ART_IBAN_FEHLT => ("IBAN fehlt", "neutral"),
        "auszug.saldenprobe" => ("Saldenprobe", "neutral"),
        "auszug.anfangsstand" => ("Anfangsstand", "info"),
        // Schritt 10 · C: Stand mit der Banking-App abgleichen
        crate::konten::abgleich::ART_ABGLEICHEN | crate::konten::abgleich::ART_ERINNERN => {
            ("Stand abgleichen", "info")
        }
        crate::konten::abgleich::ART_ABWEICHUNG => ("Stand weicht ab", "neutral"),
        "plan.engpass" | "prognose.engpass" => ("Engpass", "neutral"),
        "kategorien.regelvorschlag" => ("Regelvorschlag", "neutral"),
        "kategorien.ohne_kategorie" => ("Ohne Kategorie", "neutral"),
        "abschluss.monat" => ("Abschluss", "neutral"),
        "abschluss.nachtrag" => ("Nachtrag", "neutral"),
        "besitz.frist" => ("Frist", "neutral"),
        "besitz.rueckgabe" => ("Rückgabe", "neutral"),
        "besitz.kauf" | "besitz.garantie" => ("Beleg", "info"),
        "energie.abweichung" => ("Energie", "neutral"),
        "vertraege.frist" => ("Frist", "neutral"),
        "vertraege.rate_frei" => ("Rate frei", "info"),
        "vertraege.dokument" => ("Vertrag", "info"),
        "waechter.neue_lastschrift" => ("Neue Lastschrift", "neutral"),
        "waechter.doppelt" => ("Doppelt abgebucht", "neutral"),
        "waechter.preis" => ("Preiserhöhung", "neutral"),
        "steuermappe.person" => ("Steuerbeleg", "info"),
        "steuermappe.zahlung" => ("Zahlung", "info"),
        "steuermappe.jahr" => ("Steuermappe", "neutral"),
        "paperless.nicht_erreichbar" => ("Paperless", "neutral"),
        "ordner.nicht_erreichbar" => ("Ordner", "neutral"),
        "energie.foto" => ("Zählerfoto", "info"),
        "nebenkosten.einwand" => ("Einwand", "neutral"),
        "betrieb.forderung_ueberfaellig" => ("Forderung", "neutral"),
        "betrieb.steuer_faellig" => ("Steuer", "neutral"),
        "betrieb.jahreswechsel" => ("Jahr prüfen", "neutral"),
        "betrieb.rechnung_lesen" => ("Beleg", "info"),
        "uebergabe.nachtrag" => ("Nachtrag", "neutral"),
        crate::jahresabschluss::ART_ERINNERUNG => ("Jahresabschluss", "neutral"), // Schritt 8 · J
        // Schritt 6 · R3: Vorschläge aus Buchungen
        crate::vorschlaege::ART_VERTRAG => ("Vertrag?", "info"),
        crate::vorschlaege::ART_PLANPOSTEN => ("Planposten?", "info"),
        crate::vorschlaege::ART_BESITZ => ("Gegenstand?", "info"),
        crate::vorschlaege::ART_UMBUCHUNG => ("Umbuchung?", "info"), // Schritt 7 · U
        crate::kategorien::erstattungen::ART_VORSCHLAG => ("Erstattung?", "info"), // Schritt 9 · G
        crate::berichte::monat::ART_AUFGABE => ("Bericht", "info"),  // Schritt 10 · R

        // Schritt 7 · K: Rückfragen der KI beim Kategorisieren (Dialog unter KI und Automatik)
        crate::ki::rueckfragen::ART => ("KI fragt", "info"),
        // Schritt 8 · E: „Die KI kann … einordnen – starten?“
        crate::ki::nach_einlesen::ART => ("KI", "info"),
        _ if !a.antworten.is_empty() => ("Rückfrage", "info"),
        _ => ("Hinweis", "neutral"),
    };
    (text, if a.wichtig { "wichtig" } else { ton })
}

fn sprung(a: &Aufgabe) -> Option<Sprung> {
    let ziel = |text: &str, seite: &str, reiter: Option<&str>, id: Option<i64>| Sprung {
        text: text.into(),
        seite: seite.into(),
        reiter: reiter.map(Into::into),
        id,
    };
    let bezug = a.bezug.as_ref();
    match (a.art.as_str(), bezug) {
        (ART_AUSZUG_FEHLT, _) => Some(ziel("Zum Eingang", "eingang", None, None)),
        ("kategorien.ohne_kategorie", _) => {
            Some(ziel("Buchungen zuordnen", "geld", Some("buchungen"), None))
        }
        ("ordner.nicht_erreichbar", _) => Some(ziel("Zum Ordner", "ki", Some("ordner"), None)),
        (crate::ki::rueckfragen::ART, _) => Some(ziel(
            "Rückfragen beantworten",
            "ki",
            Some("rueckfragen"),
            None,
        )),
        // Schritt 9 · G: „Andere Buchung wählen“ öffnet die Gutschrift mit dem Abschnitt „Erstattung“.
        (crate::kategorien::erstattungen::ART_VORSCHLAG, Some(b)) => Some(ziel(
            "Andere Buchung wählen",
            "geld",
            Some("buchungen"),
            Some(b.id),
        )),
        ("paperless.nicht_erreichbar", _) => {
            Some(ziel("Zu Paperless", "ki", Some("paperless"), None))
        }
        // Schritt 8 · E: Einstellung „KI nach dem Einlesen“ (Abschnitt öffnet sich).
        (crate::ki::nach_einlesen::ART, _) => Some(ziel(
            "Einstellung ändern",
            "ki",
            Some("nach-einlesen"),
            None,
        )),
        (ART_IBAN_FEHLT, Some(b)) => Some(ziel(
            if a.titel.starts_with("Kartennummer") {
                "Kartennummer eintragen"
            } else {
                "IBAN eintragen"
            },
            "einstellungen",
            Some("konten-und-banken"),
            Some(b.id),
        )),
        // Schritt 10 · R: `id` ist der Monat als Zahl (202611).
        (crate::berichte::monat::ART_AUFGABE, Some(b)) => Some(ziel(
            "Bericht lesen",
            "auswertungen",
            Some("monatsbericht"),
            Some(b.id),
        )),
        (_, Some(b)) => match b.art.as_str() {
            "konto" => Some(ziel("Konto ansehen", "geld", Some("konten"), Some(b.id))),
            "umsatz" => Some(ziel(
                "Buchung ansehen",
                "geld",
                Some("buchungen"),
                Some(b.id),
            )),
            "dokument" => Some(ziel("Dokument ansehen", "eingang", None, Some(b.id))),
            "herkunft" => Some(ziel("Zum Eingang", "eingang", None, None)),
            "vertrag" => Some(ziel("Vertrag ansehen", "vertraege", None, Some(b.id))),
            "kauf" => Some(ziel(
                "Gegenstand ansehen",
                "besitz",
                Some("gegenstaende"),
                Some(b.id),
            )),
            "zaehler" => Some(ziel(
                "Zähler ansehen",
                "besitz",
                Some("energie"),
                Some(b.id),
            )),
            "steuerfall" => Some(ziel(
                "Fall ansehen",
                "steuern",
                Some("steuermappe"),
                Some(b.id),
            )),
            "betrieb" => Some(ziel(
                "Betrieb ansehen",
                "steuern",
                Some("betriebe"),
                Some(b.id),
            )),
            "betrieb_rechnung" | "betrieb_posten" => {
                Some(ziel("Zu den Betrieben", "steuern", Some("betriebe"), None))
            }
            "uebergabe_jahr" => Some(ziel(
                "Zur Übergabe",
                "steuern",
                Some("übergabe-an-wiso"),
                None,
            )),
            // Schritt 8 · J: `id` ist das Steuerjahr.
            crate::jahresabschluss::BEZUG => Some(ziel(
                "Zum Jahresabschluss",
                "steuern",
                Some("jahresabschluss"),
                Some(b.id),
            )),
            "nebenkosten" => Some(ziel(
                "Abrechnung ansehen",
                "besitz",
                Some("nebenkosten"),
                Some(b.id),
            )),
            "steuermappe" => Some(ziel(
                "Zur Steuermappe",
                "steuern",
                Some("steuermappe"),
                None,
            )),
            "monat" => Some(ziel(
                "Zum Monatsabschluss",
                "geld",
                Some("monatsabschluss"),
                Some(b.id),
            )),
            _ => None,
        },
        _ => None,
    }
}

/// Eine Aufgabe, wie „Zu erledigen“ sie zeigt (auch für andere Seiten, z. B. Vorschläge unter
/// Verträge – ein Vorgang, eine Darstellung).
pub fn anzeige(a: &Aufgabe, heute: Tag) -> AufgabeAnzeige {
    let (etikett, ton) = etikett(a);
    let (faellig, ueberfaellig) = match a.faellig {
        Some(f) => {
            let (t, u) = faellig_text(f, heute);
            (Some(t), u)
        }
        None => (None, false),
    };
    AufgabeAnzeige {
        id: a.id,
        art: a.art.clone(),
        etikett: etikett.into(),
        ton: ton.into(),
        wichtig: a.wichtig,
        titel: a.titel.clone(),
        text: a.text.clone(),
        faellig,
        ueberfaellig,
        antworten: a.antworten.clone(),
        // Sammelaufgaben verschwinden, wenn nichts mehr offen ist; „Erledigt“ würde nichts lösen.
        von_selbst: a.art == "kategorien.ohne_kategorie",
        sprung: sprung(a),
    }
}

// ── Schritt 10 · A: Rangfolge und Bündelung ───────────────────────────────────

/// Rang einer Aufgabe; kleiner steht weiter oben. Die eine Regel für die Reihenfolge in
/// „Zu erledigen“:
///
/// 1. **Achtung** – als wichtig gemeldet oder Frist schon vorbei.
/// 2. **Frist nah** – Frist heute oder in den nächsten [`FRIST_NAH_TAGE`] Tagen.
/// 3. **Geld** – es geht um Geld, das fehlt, doppelt abgeht oder teurer wird (Engpass, Stand weicht
///    ab, Wächter, überfällige Forderung, fällige Steuer, Einwand, Saldenprobe).
/// 4. **Frist später** – hat eine Frist, die noch nicht nah ist.
/// 5. **Entscheidung** – Rückfragen und Vorschläge, die eine Antwort brauchen.
/// 6. **Routine** – Pflege ohne Eile (Nachweis fehlt, IBAN fehlt, abgleichen, Abschluss, Bericht …).
///
/// Innerhalb eines Rangs: frühere Frist zuerst, dann die ältere Aufgabe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rang {
    Achtung,
    FristNah,
    Geld,
    FristSpaeter,
    Entscheidung,
    Routine,
}

const GELD: &[&str] = &[
    "plan.engpass",
    "prognose.engpass",
    "konten.abgleich_abweichung",
    "waechter.",
    "betrieb.forderung_ueberfaellig",
    "betrieb.steuer_faellig",
    "nebenkosten.einwand",
    "energie.abweichung",
    "auszug.saldenprobe",
    "vertraege.rate_frei",
];

const ROUTINE: &[&str] = &[
    "erfassen.",
    "konten.abgleichen",
    "konten.abgleich_erinnern",
    "abschluss.",
    "berichte.",
    "kategorien.ohne_kategorie",
    "paperless.nicht_erreichbar",
    "ordner.nicht_erreichbar",
    "steuermappe.jahr",
    "betrieb.jahreswechsel",
    "jahresabschluss.",
    "uebergabe.",
    "auszug.anfangsstand",
];

fn in_liste(liste: &[&str], art: &str) -> bool {
    liste.iter().any(|m| {
        if m.ends_with('.') {
            art.starts_with(m)
        } else {
            art == *m
        }
    })
}

pub fn rang(a: &Aufgabe, heute: Tag) -> Rang {
    if a.wichtig || a.faellig.is_some_and(|f| f < heute) {
        Rang::Achtung
    } else if a
        .faellig
        .is_some_and(|f| (f - heute).whole_days() <= FRIST_NAH_TAGE)
    {
        Rang::FristNah
    } else if in_liste(GELD, &a.art) {
        Rang::Geld
    } else if a.faellig.is_some() {
        Rang::FristSpaeter
    } else if in_liste(ROUTINE, &a.art) {
        Rang::Routine
    } else {
        Rang::Entscheidung
    }
}

/// Offene Aufgaben in Rangfolge, ohne die Aufgaben ausgeblendeter Module (`module`).
pub fn sichtbare(h: &Haushalt, heute: Tag) -> Ergebnis<Vec<Aufgabe>> {
    let aus = crate::module::aus(h)?;
    let mut offen: Vec<Aufgabe> = aufgaben::offene(h)?
        .into_iter()
        .filter(|a| crate::module::aufgabe_sichtbar(&aus, &a.art))
        .collect();
    ordnen(&mut offen, heute);
    Ok(offen)
}

fn ordnen(aufgaben: &mut [Aufgabe], heute: Tag) {
    aufgaben.sort_by_key(|a| (rang(a, heute), a.faellig.is_none(), a.faellig, a.id));
}

/// Titel eines Bündels und wohin sein Sprung führt. Arten, die hier nicht stehen, bekommen den
/// allgemeinen Titel „n Punkte: <Etikett>“ ohne Sprung.
fn buendel_text(art: &str, n: usize) -> (String, Option<Sprung>) {
    let ziel = |text: &str, seite: &str, reiter: Option<&str>| {
        Some(Sprung {
            text: text.into(),
            seite: seite.into(),
            reiter: reiter.map(Into::into),
            id: None,
        })
    };
    match art {
        ART_AUSZUG_FEHLT => (
            format!("Kontoauszug fehlt für {n} Konten"),
            ziel("Zum Eingang", "eingang", None),
        ),
        ART_IBAN_FEHLT => (
            format!("IBAN oder Kartennummer fehlt bei {n} Konten"),
            ziel(
                "Konten und Banken",
                "einstellungen",
                Some("konten-und-banken"),
            ),
        ),
        crate::konten::abgleich::ART_ABGLEICHEN | crate::konten::abgleich::ART_ERINNERN => (
            format!("Stand von {n} Konten abgleichen"),
            ziel("Zu den Konten", "geld", Some("konten")),
        ),
        crate::vorschlaege::ART_VERTRAG => (
            format!("{n} mögliche Verträge aus Buchungen"),
            ziel("Zu den Verträgen", "vertraege", None),
        ),
        crate::vorschlaege::ART_PLANPOSTEN => (
            format!("{n} mögliche Planposten aus Buchungen"),
            ziel("Zum Monatsblatt", "plan", Some("monatsblatt")),
        ),
        crate::vorschlaege::ART_BESITZ => (
            format!("{n} mögliche Gegenstände aus Buchungen"),
            ziel("Zu den Gegenständen", "besitz", Some("gegenstände")),
        ),
        crate::vorschlaege::ART_UMBUCHUNG => {
            (format!("{n} mögliche regelmäßige Umbuchungen"), None)
        }
        crate::kategorien::erstattungen::ART_VORSCHLAG => (
            format!("{n} mögliche Erstattungen"),
            ziel("Zu den Erstattungen", "vertraege", Some("erstattungen")),
        ),
        "waechter.neue_lastschrift" => (
            format!("{n} neue Lastschriften"),
            ziel("Zum Wächter", "vertraege", Some("wächter")),
        ),
        "waechter.preis" => (
            format!("{n} Preiserhöhungen"),
            ziel("Zum Wächter", "vertraege", Some("wächter")),
        ),
        "waechter.doppelt" => (
            format!("{n} doppelte Abbuchungen"),
            ziel("Zum Wächter", "vertraege", Some("wächter")),
        ),
        "besitz.kauf" | "besitz.garantie" => (
            format!("{n} Belege zu Gegenständen"),
            ziel("Zu den Gegenständen", "besitz", Some("gegenstände")),
        ),
        "besitz.frist" | "besitz.rueckgabe" => (
            format!("{n} Fristen von Gegenständen"),
            ziel("Zu den Gegenständen", "besitz", Some("gegenstände")),
        ),
        "vertraege.frist" => (
            format!("{n} Fristen von Verträgen"),
            ziel("Zu den Verträgen", "vertraege", None),
        ),
        "steuermappe.person" => (
            format!("{n} Steuerbelege zuordnen"),
            ziel("Zur Steuermappe", "steuern", Some("steuermappe")),
        ),
        "steuermappe.zahlung" => (
            format!("{n} Zahlungen für die Steuermappe"),
            ziel("Zur Steuermappe", "steuern", Some("steuermappe")),
        ),
        "betrieb.rechnung_lesen" => (
            format!("{n} Belege für den Betrieb"),
            ziel("Zu den Betrieben", "steuern", Some("betriebe")),
        ),
        "betrieb.forderung_ueberfaellig" => (
            format!("{n} überfällige Forderungen"),
            ziel("Zu den Betrieben", "steuern", Some("betriebe")),
        ),
        "eingang.dokumentart" => (
            format!("{n} Dokumente: Was ist das?"),
            ziel("Zum Eingang", "eingang", None),
        ),
        "kategorien.regelvorschlag" => (
            format!("{n} Vorschläge für Regeln"),
            ziel(
                "Kategorien und Regeln",
                "einstellungen",
                Some("kategorien-und-regeln"),
            ),
        ),
        _ => (String::new(), None),
    }
}

/// Art, unter der gebündelt wird (Arten mit gleichem Bündeltitel fallen zusammen).
fn buendel_art(art: &str) -> &str {
    match art {
        crate::konten::abgleich::ART_ERINNERN => crate::konten::abgleich::ART_ABGLEICHEN,
        "besitz.garantie" => "besitz.kauf",
        "besitz.rueckgabe" => "besitz.frist",
        andere => andere,
    }
}

/// Macht aus Aufgaben in Rangfolge die Punkte der Liste. Gebündelt werden nur Aufgaben ohne Eile
/// (Rang Geld und darunter) – was Achtung ist oder eine nahe Frist hat, bleibt einzeln sichtbar.
/// Ein Bündel steht an der Stelle seiner ersten Aufgabe.
pub fn buendeln(aufgaben: &[Aufgabe], heute: Tag) -> Vec<Punkt> {
    let buendelbar = |a: &Aufgabe| rang(a, heute) >= Rang::Geld;
    let anzahl = |art: &str| {
        aufgaben
            .iter()
            .filter(|a| buendelbar(a) && buendel_art(&a.art) == art)
            .count()
    };
    let mut punkte: Vec<Punkt> = Vec::new();
    let mut gebuendelt: HashSet<String> = HashSet::new();
    for a in aufgaben {
        let art = buendel_art(&a.art);
        let n = if buendelbar(a) { anzahl(art) } else { 0 };
        if n < BUENDELN_AB {
            let z = anzeige(a, heute);
            punkte.push(Punkt {
                kennung: format!("a:{}", a.id),
                buendel: false,
                etikett: z.etikett,
                ton: z.ton,
                titel: z.titel,
                faellig: z.faellig,
                ueberfaellig: z.ueberfaellig,
                aufgaben: vec![a.id],
                sprung: None,
            });
            continue;
        }
        if !gebuendelt.insert(art.to_string()) {
            continue;
        }
        let mitglieder: Vec<&Aufgabe> = aufgaben
            .iter()
            .filter(|x| buendelbar(x) && buendel_art(&x.art) == art)
            .collect();
        let erste = anzeige(a, heute);
        let (titel, sprung) = buendel_text(art, n);
        let fruehste = mitglieder.iter().filter_map(|x| x.faellig).min();
        punkte.push(Punkt {
            kennung: format!("b:{art}"),
            buendel: true,
            titel: if titel.is_empty() {
                format!("{n} Punkte: {}", erste.etikett)
            } else {
                titel
            },
            etikett: erste.etikett,
            ton: erste.ton,
            faellig: fruehste.map(|f| faellig_text(f, heute).0),
            ueberfaellig: false,
            aufgaben: mitglieder.iter().map(|x| x.id).collect(),
            sprung,
        });
    }
    punkte
}

/// Fertige Ansicht „Zu erledigen“. Aktualisiert vorher die selbst erzeugten Aufgaben
/// (nicht, wenn die Datei nur zum Ansehen geöffnet ist).
/// Reihenfolge: [`Rang`]; gleichartige Aufgaben ohne Eile stehen als ein Bündel ([`buendeln`]).
/// Aufgaben ausgeblendeter Module fehlen ([`sichtbare`]).
pub fn zu_erledigen(h: &Haushalt, heute: Tag) -> Ergebnis<ZuErledigenAnsicht> {
    if !h.ist_nur_lesend() {
        aufgaben_aktualisieren(h, heute)?;
    }
    let offen = sichtbare(h, heute)?;
    let punkte = buendeln(&offen, heute);
    let anzahl = punkte.len();
    let wichtige = offen.iter().filter(|a| a.wichtig).count();
    let aufgaben = offen.iter().map(|a| anzeige(a, heute)).collect();
    Ok(ZuErledigenAnsicht {
        titel: match anzahl {
            0 => "Zu erledigen".into(),
            1 => "1 Entscheidung".into(),
            n => format!("{n} Entscheidungen"),
        },
        anzahl,
        einzeln: offen.len(),
        punkte,
        wichtige,
        sofort_sichtbar: SOFORT_SICHTBAR,
        alle_zeigen: (anzahl > SOFORT_SICHTBAR).then(|| format!("Alle {anzahl} zeigen")),
        leer: "Noch nichts zu entscheiden.".into(),
        aufgaben,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn faelligkeit_heute_morgen_vorbei_und_jahreswechsel() {
        let heute = date!(2026 - 11 - 30);
        assert_eq!(faellig_text(heute, heute), ("bis heute".into(), false));
        assert_eq!(
            faellig_text(date!(2026 - 12 - 03), heute),
            ("bis 03.12.".into(), false)
        );
        assert_eq!(
            faellig_text(date!(2026 - 11 - 28), heute),
            ("überfällig seit 28.11.".into(), true)
        );
        assert_eq!(
            faellig_text(date!(2027 - 01 - 04), heute),
            ("bis 04.01.2027".into(), false)
        );
        assert_eq!(
            faellig_text(date!(2026 - 12 - 31), date!(2027 - 01 - 01)),
            ("überfällig seit 31.12.2026".into(), true)
        );
    }

    fn aufgabe(id: i64, art: &str, wichtig: bool, faellig: Option<Tag>) -> Aufgabe {
        Aufgabe {
            id,
            schluessel: format!("{art}:{id}"),
            art: art.into(),
            titel: format!("Aufgabe {id}"),
            text: String::new(),
            wichtig,
            faellig,
            status: "offen".into(),
            bezug: None,
            antworten: Vec::new(),
            antwort: None,
        }
    }

    #[test]
    fn rangfolge_achtung_frist_geld_vor_routine() {
        let heute = date!(2026 - 11 - 30);
        let mut liste = vec![
            aufgabe(1, "erfassen.auszug_fehlt", false, None),
            aufgabe(2, "vorschlaege.vertrag", false, None),
            aufgabe(3, "vertraege.frist", false, Some(date!(2027 - 02 - 01))),
            aufgabe(4, "waechter.preis", false, None),
            aufgabe(5, "besitz.rueckgabe", false, Some(date!(2026 - 12 - 07))),
            aufgabe(6, "besitz.rueckgabe", false, Some(date!(2026 - 12 - 08))),
            aufgabe(7, "berichte.monat", true, None),
            aufgabe(8, "vertraege.frist", false, Some(date!(2026 - 11 - 29))),
            aufgabe(9, "vertraege.frist", false, Some(heute)),
        ];
        ordnen(&mut liste, heute);
        let ids: Vec<i64> = liste.iter().map(|a| a.id).collect();
        // Achtung: überfällig (8) vor wichtig ohne Frist (7); dann nahe Fristen: heute (9), in
        // genau 7 Tagen (5); Geld (4); Frist in 8 Tagen ist „später“ (6) vor Februar (3);
        // Entscheidung (2); Routine (1).
        assert_eq!(ids, vec![8, 7, 9, 5, 4, 6, 3, 2, 1]);
        assert_eq!(rang(&liste[3], heute), Rang::FristNah);
        assert_eq!(rang(&liste[5], heute), Rang::FristSpaeter);
    }

    #[test]
    fn rang_am_jahreswechsel() {
        let heute = date!(2026 - 12 - 28);
        // Frist am 04.01. ist in 7 Tagen: nah. Am 05.01.: später.
        let nah = aufgabe(1, "vertraege.frist", false, Some(date!(2027 - 01 - 04)));
        let spaeter = aufgabe(2, "vertraege.frist", false, Some(date!(2027 - 01 - 05)));
        assert_eq!(rang(&nah, heute), Rang::FristNah);
        assert_eq!(rang(&spaeter, heute), Rang::FristSpaeter);
    }

    #[test]
    fn gleichartige_ohne_eile_werden_ab_drei_gebuendelt() {
        let heute = date!(2026 - 11 - 30);
        let mut liste = vec![
            aufgabe(1, "erfassen.auszug_fehlt", false, None),
            aufgabe(2, "erfassen.auszug_fehlt", false, None),
            aufgabe(3, "plan.engpass", true, None),
            aufgabe(4, "erfassen.auszug_fehlt", false, None),
            aufgabe(5, "vorschlaege.vertrag", false, None),
            aufgabe(6, "vorschlaege.vertrag", false, None),
            aufgabe(7, "konten.abgleichen", false, None),
            aufgabe(8, "konten.abgleich_erinnern", false, None),
            aufgabe(9, "konten.abgleichen", false, None),
        ];
        ordnen(&mut liste, heute);
        let punkte = buendeln(&liste, heute);
        let titel: Vec<&str> = punkte.iter().map(|p| p.titel.as_str()).collect();
        assert_eq!(
            titel,
            vec![
                "Aufgabe 3",
                // Zwei Vorschläge bleiben einzeln (unter der Schwelle).
                "Aufgabe 5",
                "Aufgabe 6",
                "Kontoauszug fehlt für 3 Konten",
                // „abgleichen“ und „wieder abgleichen“ fallen zusammen.
                "Stand von 3 Konten abgleichen",
            ]
        );
        let b = &punkte[3];
        assert!(b.buendel);
        assert_eq!(b.kennung, "b:erfassen.auszug_fehlt");
        assert_eq!(b.aufgaben, vec![1, 2, 4]);
        assert_eq!(b.sprung.as_ref().unwrap().seite, "eingang");
        assert_eq!(b.etikett, "Nachweis fehlt");
        assert!(!punkte[0].buendel);
        assert_eq!(punkte[0].kennung, "a:3");
        // Jede Aufgabe steht in genau einem Punkt.
        let mut alle: Vec<i64> = punkte.iter().flat_map(|p| p.aufgaben.clone()).collect();
        alle.sort_unstable();
        assert_eq!(alle, (1..=9).collect::<Vec<_>>());
    }

    #[test]
    fn achtung_und_nahe_fristen_bleiben_einzeln() {
        let heute = date!(2026 - 11 - 30);
        let mut liste = vec![
            aufgabe(1, "vertraege.frist", false, Some(date!(2026 - 12 - 01))),
            aufgabe(2, "vertraege.frist", false, Some(date!(2026 - 12 - 02))),
            aufgabe(3, "vertraege.frist", false, Some(date!(2026 - 12 - 03))),
            aufgabe(4, "waechter.preis", true, None),
            aufgabe(5, "waechter.preis", true, None),
            aufgabe(6, "waechter.preis", true, None),
            aufgabe(7, "vertraege.frist", false, Some(date!(2027 - 03 - 01))),
            aufgabe(8, "vertraege.frist", false, Some(date!(2027 - 04 - 01))),
            aufgabe(9, "vertraege.frist", false, Some(date!(2027 - 05 - 01))),
        ];
        ordnen(&mut liste, heute);
        let punkte = buendeln(&liste, heute);
        assert_eq!(punkte.iter().filter(|p| !p.buendel).count(), 6);
        let b = punkte.iter().find(|p| p.buendel).unwrap();
        assert_eq!(b.titel, "3 Fristen von Verträgen");
        assert_eq!(b.aufgaben, vec![7, 8, 9]);
        // Das Bündel nennt die früheste Frist.
        assert_eq!(b.faellig.as_deref(), Some("bis 01.03.2027"));
    }

    #[test]
    fn unbekannte_art_bekommt_allgemeinen_titel() {
        let heute = date!(2026 - 11 - 30);
        let liste: Vec<Aufgabe> = (1..=3)
            .map(|i| aufgabe(i, "sonst.etwas", false, None))
            .collect();
        let punkte = buendeln(&liste, heute);
        assert_eq!(punkte.len(), 1);
        assert_eq!(punkte[0].titel, "3 Punkte: Hinweis");
        assert_eq!(punkte[0].sprung, None);
    }

    #[test]
    fn ausgeblendete_module_haben_keine_aufgaben_und_kommen_wieder() {
        let tmp = tempfile::tempdir().unwrap();
        let h = crate::beispiel::anlegen(&tmp.path().join("b.hhb")).unwrap();
        let heute = crate::beispiel::HEUTE;
        let vorher = zu_erledigen(&h, heute).unwrap();
        let arten = |a: &ZuErledigenAnsicht| -> Vec<String> {
            a.aufgaben.iter().map(|x| x.art.clone()).collect()
        };
        assert!(arten(&vorher).iter().any(|a| a.starts_with("besitz.")));
        assert!(arten(&vorher).iter().any(|a| a.starts_with("nebenkosten.")));
        let fristen_vorher = aufgaben::fristen_kachel(&h, heute).unwrap();

        crate::module::setzen(&h, "besitz", false, heute).unwrap();
        crate::module::setzen(&h, "nebenkosten", false, heute).unwrap();
        let ohne = zu_erledigen(&h, heute).unwrap();
        assert!(
            !arten(&ohne)
                .iter()
                .any(|a| a.starts_with("besitz.") || a.starts_with("nebenkosten."))
        );
        assert!(ohne.einzeln < vorher.einzeln);
        assert!(ohne.anzahl <= vorher.anzahl);
        // Auch „Offene Fristen“ zählt sie nicht mehr.
        let fristen_ohne = aufgaben::fristen_kachel(&h, heute).unwrap();
        assert!(fristen_ohne.zeilen.len() < fristen_vorher.zeilen.len());

        // Wieder einblenden: alles wie vorher, nichts ging verloren.
        crate::module::setzen(&h, "besitz", true, heute).unwrap();
        crate::module::setzen(&h, "nebenkosten", true, heute).unwrap();
        assert_eq!(zu_erledigen(&h, heute).unwrap(), vorher);
        assert_eq!(aufgaben::fristen_kachel(&h, heute).unwrap(), fristen_vorher);
    }

    #[test]
    fn beispielhaushalt_zeigt_fuenf_und_zaehlt_punkte() {
        let tmp = tempfile::tempdir().unwrap();
        let h = crate::beispiel::anlegen(&tmp.path().join("b.hhb")).unwrap();
        let a = zu_erledigen(&h, crate::beispiel::HEUTE).unwrap();
        assert_eq!(a.sofort_sichtbar, 5);
        assert_eq!(a.anzahl, a.punkte.len());
        assert_eq!(
            a.einzeln,
            a.punkte.iter().map(|p| p.aufgaben.len()).sum::<usize>()
        );
        assert_eq!(a.einzeln, a.aufgaben.len());
        // Reihenfolge der Aufgaben = Reihenfolge der Punkte? Nein: Bündel ziehen ihre Mitglieder
        // zusammen. Aber die erste Aufgabe ist die des ersten Punkts, und die wichtigen stehen vorn.
        assert_eq!(a.punkte[0].aufgaben[0], a.aufgaben[0].id);
        let erste_unwichtige = a.aufgaben.iter().position(|x| !x.wichtig).unwrap();
        assert!(
            a.aufgaben[erste_unwichtige..]
                .iter()
                .all(|x| !x.wichtig || x.ueberfaellig)
        );
    }
}
