//! Gesammeltes Kategorisieren: alle Buchungen ohne Kategorie (oder die eines Zeitraums) gehen
//! in **einem** Auftrag je Stapel an die KI. Sie darf nur aus der vorhandenen Kategorienliste
//! wählen. Je nach Schwelle wird automatisch zugeordnet oder nur vorgeschlagen.
//! Was von Hand, per Regel oder sonst schon zugeordnet ist, wird nie angefasst.

use super::protokoll::{self, Auftrag, Grund};
use super::schwaerzen::{self, Fallback};
use super::schwellen::{self, Entscheidung, Festhalten, Modus};
use super::{INHALT_REGEL, als_dokument, sicherheit_lesen};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::kategorien::{self, Herkunft, Kategorie};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

/// So viele Buchungen gehen höchstens in einen Auftrag.
pub const STAPEL: usize = 100;

/// Abzug, wenn die Richtung nicht passt (Einnahme in einer Ausgaben-Kategorie oder umgekehrt).
const ABZUG_RICHTUNG: u8 = 30;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct KategorisierErgebnis {
    /// Buchungen ohne Kategorie im gewählten Zeitraum.
    pub gefunden: usize,
    /// Davon an die KI gegeben.
    pub gesendet: usize,
    pub automatisch: usize,
    pub vorgeschlagen: usize,
    /// Bleiben ohne Kategorie (KI unsicher, Antwort ungültig oder nicht gesendet).
    pub offen: usize,
    /// Aufträge, die neu bezahlt wurden (wiederverwendete zählen nicht).
    pub auftraege: usize,
    /// Fertiger Satz für die Oberfläche.
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
}

fn anweisung() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, Buchungen Kategorien zuzuordnen. {INHALT_REGEL} \
         Der Inhalt besteht aus einer Liste KATEGORIEN (Kennung = Name) und einer Liste BUCHUNGEN \
         (Nummer | Betrag | Gegenseite | Verwendungszweck). \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"zuordnungen\": [{{\"nr\": 1, \"kategorie\": \"k12\", \"sicherheit\": 90}}]}}. \
         \"kategorie\" ist genau eine Kennung aus der Liste KATEGORIEN oder null, wenn keine passt. \
         \"sicherheit\" ist deine Sicherheit in Prozent als ganze Zahl von 0 bis 100. \
         Erfinde keine Kategorien und rechne nichts aus."
    )
}

fn zeile_kuerzen(text: &str) -> String {
    let einzeilig = text.split_whitespace().collect::<Vec<_>>().join(" ");
    einzeilig.replace('|', "/").chars().take(160).collect()
}

struct Zuordnung {
    kategorie: i64,
    sicherheit: u8,
}

/// Liest die Antwort: je Nummer höchstens eine gültige Zuordnung. `None` = Antwort unbrauchbar.
fn antwort_lesen(
    antwort: &Value,
    anzahl: usize,
    erlaubt: &[&Kategorie],
) -> Option<Vec<Option<Zuordnung>>> {
    let liste = antwort.get("zuordnungen")?.as_array()?;
    let mut ergebnis: Vec<Option<Zuordnung>> = (0..anzahl).map(|_| None).collect();
    let mut gesehen = HashSet::new();
    for eintrag in liste {
        let Some(nr) = eintrag.get("nr").and_then(Value::as_u64) else {
            continue;
        };
        let nr = nr as usize;
        if nr == 0 || nr > anzahl || !gesehen.insert(nr) {
            continue;
        }
        let Some(kennung) = eintrag.get("kategorie").and_then(Value::as_str) else {
            continue;
        };
        let Some(kategorie) = kennung
            .strip_prefix('k')
            .and_then(|id| id.parse::<i64>().ok())
            .and_then(|id| erlaubt.iter().find(|k| k.id == id))
        else {
            continue;
        };
        let Some(sicherheit) = eintrag.get("sicherheit").and_then(sicherheit_lesen) else {
            continue;
        };
        ergebnis[nr - 1] = Some(Zuordnung {
            kategorie: kategorie.id,
            sicherheit,
        });
    }
    Some(ergebnis)
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Die Buchungen, die an die KI gehen würden: ohne Kategorie (nie von Hand, per Regel oder sonst
/// zugeordnet), auf Wunsch auch solche mit einem unbestätigten Vorschlag des Programms. Was die KI
/// schon eingeschätzt hat oder was zurückgenommen wurde, geht nicht noch einmal hinaus.
fn auswahl(
    h: &Haushalt,
    von: Option<Tag>,
    bis: Option<Tag>,
    mit_vorschlaegen: bool,
) -> Ergebnis<Vec<kategorien::Umsatz>> {
    let mut bedingung = format!(
        "((u.kategorie_id IS NULL AND u.kategorie_herkunft IS NULL){}) AND u.gegenbuchung_id IS NULL
         AND NOT EXISTS(SELECT 1 FROM umsatz_teil t WHERE t.umsatz_id = u.id)
         AND NOT EXISTS(SELECT 1 FROM ki_zurueck z WHERE z.aktion = 'kategorie'
                         AND z.bezug_art = 'umsatz' AND z.bezug_id = u.id)",
        if mit_vorschlaegen {
            " OR (u.kategorie_herkunft = 'vorschlag' AND NOT EXISTS(SELECT 1 FROM ki_entscheidung e
                  WHERE e.aktion = 'kategorie' AND e.bezug_art = 'umsatz' AND e.bezug_id = u.id))"
        } else {
            ""
        }
    );
    let mut werte: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(von) = von {
        werte.push(datum::iso(von).into());
        bedingung.push_str(&format!(" AND u.datum >= ?{}", werte.len()));
    }
    if let Some(bis) = bis {
        werte.push(datum::iso(bis).into());
        bedingung.push_str(&format!(" AND u.datum <= ?{}", werte.len()));
    }
    kategorien::umsaetze(h, &bedingung, &werte)
}

fn erlaubte(h: &Haushalt) -> Ergebnis<Vec<Kategorie>> {
    Ok(kategorien::alle(h)?
        .into_iter()
        .filter(|k| k.aktiv && k.kennung.as_deref() != Some(kategorien::UMBUCHUNG))
        .collect())
}

fn kategorien_liste(erlaubt: &[&Kategorie]) -> String {
    erlaubt
        .iter()
        .map(|k| {
            format!(
                "k{} = {} ({})",
                k.id,
                k.pfad,
                match k.richtung.as_str() {
                    "einnahme" => "Einnahme",
                    "ausgabe" => "Ausgabe",
                    _ => "neutral",
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn buchungszeile(nr: usize, u: &kategorien::Umsatz, text: &str) -> String {
    format!("{nr} | {} | {text}", u.betrag.anzeigen())
}

fn rohtext(u: &kategorien::Umsatz) -> String {
    format!(
        "{} | {}",
        zeile_kuerzen(&u.gegenpartei),
        zeile_kuerzen(&u.zweck)
    )
}

/// T3: Was „Zeitraum kategorisieren“ kosten würde – vorher, ohne etwas zu senden.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Schaetzung {
    /// Buchungen ohne Kategorie im Zeitraum.
    pub ohne: usize,
    /// Buchungen mit unbestätigtem Vorschlag des Programms (nur, wenn gewünscht).
    pub vorschlaege: usize,
    /// So viele Aufträge (je höchstens 100 Buchungen).
    pub auftraege: usize,
    /// „höchstens 0,42 ct“
    pub kosten: String,
    /// Fertiger Satz für die Oberfläche.
    pub text: String,
    /// Kann gestartet werden (KI bereit, Aktion nicht aus, etwas zu tun)?
    pub moeglich: bool,
}

/// Grobe Ausgabe je Buchung: `{"nr": 12, "kategorie": "k34", "sicherheit": 90},`
const AUSGABE_JE_BUCHUNG: usize = 50;

/// Schätzt die Kosten von „Zeitraum kategorisieren“, bevor etwas gesendet wird. Lieber zu hoch
/// als zu niedrig (3 Zeichen je Token). Wiederverwendete Ergebnisse kosten nichts.
pub fn zeitraum_schaetzen(
    h: &Haushalt,
    heute: Tag,
    von: Option<Tag>,
    bis: Option<Tag>,
    mit_vorschlaegen: bool,
) -> Ergebnis<Schaetzung> {
    if let (Some(v), Some(b)) = (von, bis)
        && v > b
    {
        return Err(crate::Fehler::Ungueltig(
            "„Von“ liegt nach „bis“. Bitte den Zeitraum prüfen.".into(),
        ));
    }
    let liste = auswahl(h, von, bis, mit_vorschlaegen)?;
    // Zurückgenommenes bleibt außen vor – das soll man sehen, nicht nur ahnen.
    let mut zurueck_bedingung = String::from(
        "u.kategorie_id IS NULL AND EXISTS(SELECT 1 FROM ki_zurueck z WHERE z.aktion = 'kategorie'
           AND z.bezug_art = 'umsatz' AND z.bezug_id = u.id)",
    );
    let mut werte: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(von) = von {
        werte.push(datum::iso(von).into());
        zurueck_bedingung.push_str(&format!(" AND u.datum >= ?{}", werte.len()));
    }
    if let Some(bis) = bis {
        werte.push(datum::iso(bis).into());
        zurueck_bedingung.push_str(&format!(" AND u.datum <= ?{}", werte.len()));
    }
    let zurueckgenommen = kategorien::umsaetze(h, &zurueck_bedingung, &werte)?.len();
    let ausser_vor = if zurueckgenommen > 0 {
        format!(
            " {} außen vor, weil die Zuordnung der KI zurückgenommen wurde.",
            mehrzahl(zurueckgenommen, "Buchung bleibt", "Buchungen bleiben")
        )
    } else {
        String::new()
    };
    let vorschlaege = liste
        .iter()
        .filter(|u| u.herkunft == Some(Herkunft::Vorschlag))
        .count();
    let ohne = liste.len() - vorschlaege;
    let a = protokoll::anbindung(h)?;
    let mut s = Schaetzung {
        ohne,
        vorschlaege,
        auftraege: liste.len().div_ceil(STAPEL),
        kosten: "keine".into(),
        ..Default::default()
    };
    let zeitraum = match (von, bis) {
        (Some(v), Some(b)) => format!(" vom {} bis {}", datum::anzeigen(v), datum::anzeigen(b)),
        (Some(v), None) => format!(" ab {}", datum::anzeigen(v)),
        (None, Some(b)) => format!(" bis {}", datum::anzeigen(b)),
        (None, None) => String::new(),
    };
    let was = match (ohne, vorschlaege) {
        (o, 0) => mehrzahl(o, "Buchung ohne Kategorie", "Buchungen ohne Kategorie"),
        (0, v) => mehrzahl(
            v,
            "Buchung mit unbestätigtem Vorschlag",
            "Buchungen mit unbestätigtem Vorschlag",
        ),
        (o, v) => format!(
            "{} und {}",
            mehrzahl(o, "Buchung ohne Kategorie", "Buchungen ohne Kategorie"),
            mehrzahl(
                v,
                "mit unbestätigtem Vorschlag",
                "mit unbestätigtem Vorschlag"
            )
        ),
    };
    if liste.is_empty() {
        s.text = format!(
            "Im Zeitraum{zeitraum} gibt es nichts zu kategorisieren{}.{ausser_vor}",
            if mit_vorschlaegen {
                ""
            } else {
                " (Buchungen mit Vorschlag sind nicht gewählt)"
            }
        );
        return Ok(s);
    }
    if !a.bereit() || h.ist_nur_lesend() {
        s.text = format!(
            "{was}{zeitraum}. Die KI ist aus – bitte von Hand zuordnen (Geld › Buchungen).{ausser_vor}"
        );
        return Ok(s);
    }
    let modus = schwellen::schwelle(h, schwellen::KATEGORIE)?;
    if modus == Modus::Aus {
        s.text = format!("{was}{zeitraum}. „Kategorie vergeben“ ist für die KI ausgeschaltet.");
        return Ok(s);
    }
    let alle = erlaubte(h)?;
    let erlaubt: Vec<&Kategorie> = alle.iter().collect();
    let kopf = anweisung().chars().count()
        + als_dokument(&format!(
            "KATEGORIEN:\n{}\n\nBUCHUNGEN:\n",
            kategorien_liste(&erlaubt)
        ))
        .chars()
        .count();
    let mut ein = 0;
    let mut aus = 0;
    for stapel in liste.chunks(STAPEL) {
        ein += kopf;
        for (i, u) in stapel.iter().enumerate() {
            ein += buchungszeile(i + 1, u, &rohtext(u)).chars().count() + 1;
        }
        aus += 20 + stapel.len() * AUSGABE_JE_BUCHUNG;
    }
    let millicent = protokoll::kosten_millicent(
        protokoll::token_schaetzen(ein),
        protokoll::token_schaetzen(aus),
        a.preis_ein,
        a.preis_aus,
    );
    s.kosten = format!("höchstens {}", protokoll::kosten_text(millicent));
    let rest = a.budget.als_cent().saturating_mul(1000) - protokoll::verbrauch_millicent(h, heute)?;
    let budget = if millicent > rest {
        " Das übersteigt das restliche Monatsbudget: Gesendet wird nur, solange Budget da ist; der Rest bleibt ohne Kategorie."
    } else {
        ""
    };
    s.text = format!(
        "{was}{zeitraum} {} gesammelt in {} an die KI. Geschätzte Kosten: {}.{budget}{ausser_vor} Danach gilt Ihre Schwelle für „Kategorie vergeben“ ({}): Was sicher genug ist, wird zugeordnet, der Rest bleibt Vorschlag.",
        if liste.len() == 1 { "geht" } else { "gehen" },
        mehrzahl(s.auftraege, "Auftrag", "Aufträgen"),
        s.kosten,
        modus.text()
    );
    s.moeglich = true;
    Ok(s)
}

/// Lässt Buchungen ohne Kategorie von der KI zuordnen. `von`/`bis` (beide eingeschlossen)
/// grenzen nach Buchungstag ein; ohne Angabe zählen alle.
pub fn kategorien_vorschlagen(
    h: &Haushalt,
    heute: Tag,
    von: Option<Tag>,
    bis: Option<Tag>,
) -> Ergebnis<KategorisierErgebnis> {
    zeitraum_kategorisieren(h, heute, von, bis, false)
}

/// T3 · „Zeitraum kategorisieren“: wie [`kategorien_vorschlagen`], auf Wunsch auch für Buchungen,
/// die nur einen unbestätigten Vorschlag des Programms haben. Ein Auftrag je 100 Buchungen.
pub fn zeitraum_kategorisieren(
    h: &Haushalt,
    heute: Tag,
    von: Option<Tag>,
    bis: Option<Tag>,
    mit_vorschlaegen: bool,
) -> Ergebnis<KategorisierErgebnis> {
    h.schreibbar()?;
    let mut e = KategorisierErgebnis {
        ton: "info",
        ..Default::default()
    };
    let offene = auswahl(h, von, bis, mit_vorschlaegen)?;
    e.gefunden = offene.len();
    e.offen = offene.len();
    if offene.is_empty() {
        e.text = "Es gibt keine Buchungen ohne Kategorie.".into();
        e.ton = "gut";
        return Ok(e);
    }
    if !protokoll::anbindung(h)?.bereit() {
        e.text = format!(
            "Die KI ist aus. {} ohne Kategorie – bitte von Hand zuordnen.",
            mehrzahl(e.gefunden, "Buchung bleibt", "Buchungen bleiben")
        );
        return Ok(e);
    }
    let modus = schwellen::schwelle(h, schwellen::KATEGORIE)?;
    if modus == Modus::Aus {
        e.text = "„Kategorie vergeben“ ist für die KI ausgeschaltet.".into();
        return Ok(e);
    }
    let alle = erlaubte(h)?;
    let erlaubt: Vec<&Kategorie> = alle.iter().collect();
    let liste_kategorien = kategorien_liste(&erlaubt);
    let schwarzliste = schwaerzen::liste(h)?;
    let fallback = schwaerzen::fallback(h)?;
    let mut unsicher_geschwaerzt = 0;
    let mut letzter_grund: Option<Grund> = None;

    for stapel in offene.chunks(STAPEL) {
        // Jede Buchung einzeln schwärzen; was nicht sicher gelingt, bleibt je nach Einstellung draußen.
        let mut dabei = Vec::new();
        let mut zeilen = Vec::new();
        let mut ungeschwaerzt = false;
        for u in stapel {
            let g = schwaerzen::schwaerzen(&schwarzliste, &rohtext(u));
            if !g.sicher {
                unsicher_geschwaerzt += 1;
                if fallback != Fallback::Ungeschwaerzt {
                    continue;
                }
                ungeschwaerzt = true;
            }
            dabei.push(u);
            zeilen.push(buchungszeile(dabei.len(), u, &g.text));
        }
        if dabei.is_empty() {
            continue;
        }
        let text = als_dokument(&format!(
            "KATEGORIEN:\n{liste_kategorien}\n\nBUCHUNGEN:\n{}",
            zeilen.join("\n")
        ));
        let ergebnis = match protokoll::ausfuehren(
            h,
            heute,
            &Auftrag {
                aktion: schwellen::KATEGORIE,
                system: &anweisung(),
                text: &text,
                ungeschwaerzt,
                bezug: None,
                nie_wiederverwenden: false,
            },
        )? {
            Ok(ergebnis) => ergebnis,
            Err(grund) => {
                let ende = grund == Grund::BudgetErreicht;
                letzter_grund = Some(grund);
                if ende {
                    break;
                }
                continue;
            }
        };
        if !ergebnis.wiederverwendet {
            e.auftraege += 1;
        }
        let Some(zuordnungen) = antwort_lesen(&ergebnis.json, dabei.len(), &erlaubt) else {
            if !ergebnis.wiederverwendet {
                protokoll::unbrauchbar(
                    h,
                    ergebnis.auftrag_id,
                    "Die Antwort der KI passte nicht zur Frage (Liste der Zuordnungen fehlt).",
                )?;
            }
            letzter_grund = Some(Grund::Fehler(
                "Die Antwort der KI war nicht verwertbar.".into(),
            ));
            continue;
        };
        e.gesendet += dabei.len();
        let (mut automatisch, mut vorgeschlagen) = (0, 0);
        kategorien::sicher(h, || {
            for (u, z) in dabei.iter().zip(&zuordnungen) {
                let Some(z) = z else { continue };
                // Inzwischen von Hand oder per Regel zugeordnet? Dann bleibt es dabei.
                let jetzt = kategorien::umsatz(h, u.id)?;
                let unveraendert = (jetzt.kategorie_id.is_none() && jetzt.herkunft.is_none())
                    || (jetzt.herkunft == Some(Herkunft::Vorschlag)
                        && u.herkunft == Some(Herkunft::Vorschlag)
                        && jetzt.kategorie_id == u.kategorie_id);
                if !unveraendert || jetzt.aufgeteilt {
                    continue;
                }
                let Some(k) = erlaubt.iter().find(|k| k.id == z.kategorie) else {
                    continue;
                };
                // Gegenprüfung: Geld kommt herein, die Kategorie ist aber eine Ausgabe (oder umgekehrt).
                let passt = match k.richtung.as_str() {
                    "einnahme" => !u.betrag.ist_negativ(),
                    "ausgabe" => u.betrag.ist_negativ(),
                    _ => true,
                };
                let sicherheit = if passt {
                    z.sicherheit
                } else {
                    z.sicherheit.saturating_sub(ABZUG_RICHTUNG)
                };
                let von_selbst = schwellen::entscheiden(h, schwellen::KATEGORIE, sicherheit)?
                    == Entscheidung::Automatisch;
                kategorien::kategorie_schreiben(
                    h,
                    u.id,
                    Some(k.id),
                    Some(if von_selbst {
                        Herkunft::Ki
                    } else {
                        Herkunft::Vorschlag
                    }),
                    None,
                )?;
                schwellen::festhalten(
                    h,
                    heute,
                    &Festhalten {
                        aktion: schwellen::KATEGORIE,
                        automatisch: von_selbst,
                        sicherheit,
                        bezug: Some(("umsatz", u.id)),
                        wert: &k.id.to_string(),
                        auftrag_id: Some(ergebnis.auftrag_id),
                    },
                )?;
                if von_selbst {
                    automatisch += 1;
                } else {
                    vorgeschlagen += 1;
                }
            }
            Ok(())
        })?;
        e.automatisch += automatisch;
        e.vorgeschlagen += vorgeschlagen;
        if !ergebnis.wiederverwendet {
            protokoll::hinweis_setzen(
                h,
                ergebnis.auftrag_id,
                &format!(
                    "{}: {automatisch} automatisch, {vorgeschlagen} als Vorschlag.",
                    mehrzahl(dabei.len(), "Buchung", "Buchungen")
                ),
            )?;
        }
    }
    e.offen = e.gefunden - e.automatisch - e.vorgeschlagen;
    if e.automatisch + e.vorgeschlagen > 0 {
        h.protokollieren(
            Quelle::Ki,
            "kategorie",
            &format!(
                "KI: {} automatisch zugeordnet, {} als Vorschlag",
                e.automatisch, e.vorgeschlagen
            ),
        )?;
    }
    kategorien::ohne_kategorie_melden(h)?;

    let mut saetze = Vec::new();
    if e.gesendet > 0 {
        saetze.push(format!(
            "{} an die KI gegeben: {} automatisch zugeordnet, {} als Vorschlag.",
            mehrzahl(e.gesendet, "Buchung", "Buchungen"),
            e.automatisch,
            e.vorgeschlagen
        ));
    }
    if let Some(grund) = &letzter_grund {
        saetze.push(grund.text());
    }
    if unsicher_geschwaerzt > 0 && fallback != Fallback::Ungeschwaerzt {
        saetze.push(format!(
            "{} nicht gesendet, weil das Schwärzen nicht sicher gelang.",
            mehrzahl(unsicher_geschwaerzt, "Buchung wurde", "Buchungen wurden")
        ));
    }
    if e.offen > 0 {
        saetze.push(format!(
            "{} ohne Kategorie – bitte von Hand zuordnen.",
            mehrzahl(e.offen, "Buchung bleibt", "Buchungen bleiben")
        ));
    }
    e.text = saetze.join(" ");
    e.ton = if letzter_grund.is_some() {
        "achtung"
    } else if e.offen == 0 {
        "gut"
    } else {
        "info"
    };
    Ok(e)
}
