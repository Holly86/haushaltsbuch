//! „Zu erledigen“: fertige Ansicht für den Start und die Aufgaben, die AP4 selbst meldet.

use crate::aufgaben::{self, Antwort, Aufgabe, Bezug, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use std::collections::HashSet;

/// So viele Aufgaben stehen sofort auf dem Start; der Rest hinter „Alle n zeigen“.
pub const SOFORT_SICHTBAR: usize = 6;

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZuErledigenAnsicht {
    /// „9 Entscheidungen“, „1 Entscheidung“ oder „Zu erledigen“, wenn nichts offen ist.
    pub titel: String,
    pub anzahl: usize,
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

/// Fertige Ansicht „Zu erledigen“. Aktualisiert vorher die selbst erzeugten Aufgaben
/// (nicht, wenn die Datei nur zum Ansehen geöffnet ist).
/// Reihenfolge: wichtige zuerst, dann nach Fälligkeit, dann nach Alter.
pub fn zu_erledigen(h: &Haushalt, heute: Tag) -> Ergebnis<ZuErledigenAnsicht> {
    if !h.ist_nur_lesend() {
        aufgaben_aktualisieren(h, heute)?;
    }
    let offen = aufgaben::offene(h)?;
    let anzahl = offen.len();
    let wichtige = offen.iter().filter(|a| a.wichtig).count();
    let aufgaben = offen.iter().map(|a| anzeige(a, heute)).collect();
    Ok(ZuErledigenAnsicht {
        titel: match anzahl {
            0 => "Zu erledigen".into(),
            1 => "1 Entscheidung".into(),
            n => format!("{n} Entscheidungen"),
        },
        anzahl,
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
}
