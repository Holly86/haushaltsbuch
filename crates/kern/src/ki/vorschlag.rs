//! Schritt 6 · R3 · Die KI ergänzt einen Vorschlag aus Buchungen, wenn der Mensch ihn öffnet
//! („Vertrag anlegen …“): Art des Vertrags, Name des Anbieters, eine kurze Bezeichnung, beim Kauf
//! den Gegenstand. Ein Auftrag je Vorschlag; ein zweites Öffnen nimmt das frühere Ergebnis.
//!
//! Die KI rechnet nichts und nennt keine Beträge oder Daten: Rhythmus, Beträge und Fälligkeiten
//! kommen aus den Buchungen ([`crate::vorschlaege::erkennen`]). Ohne KI bleibt die Regel. Es gibt
//! keine Schwelle – gespeichert wird nur, was der Mensch im Formular bestätigt.
//!
//! Schritt 7 · V: **Alle Vorschläge einordnen** ([`einordnen`]) – als lange Arbeit in Schritten
//! (Haushalt nur kurz in der Hand, Fortschritt, Abbruch): je Vorschlag Vertrag ja/nein, Gruppe,
//! Art, Anbieter, Name und ein allgemeiner Hinweis zu Laufzeit/Kündigung (nur als Hinweis). Das
//! Ergebnis steht je Gegenpartei in `vorschlag_einordnung`; angelegt wird dadurch nichts. Beim
//! Öffnen eines Vertragsvorschlags wird die KI nicht mehr gefragt (der Dialog wartet nie).

use super::protokoll::{self, Auftrag, Grund, Vorbereitung};
use super::schwaerzen::{self, Fallback};
use super::{INHALT_REGEL, als_dokument, antwort, sicherheit_lesen};
use crate::datum::Tag;
use crate::hintergrund::{Fortschritt, Stand, Zugriff};
use crate::vertraege::Art as VertragArt;
use crate::vorschlaege::Ergaenzung;
use crate::vorschlaege::einordnen::Gruppe;
use crate::vorschlaege::erkennen::{Fund, FundArt};
use crate::vorschlaege::liste::{self, KiEinordnung};
use crate::{Ergebnis, Haushalt};
use serde_json::Value;
use std::collections::HashMap;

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

// ───────────────────────── Schritt 7 · V: alle Vorschläge einordnen ─────────────────────────

/// Kennung im Protokoll der KI-Aufträge.
pub const EINORDNEN_AKTION: &str = "vorschlag_einordnen";
/// Titel der Arbeit in der Statusanzeige.
pub const EINORDNEN_TITEL: &str = "Vorschläge einordnen";
/// Vorschläge je Auftrag (klein, damit auch lokale Modelle mit kleinem Kontext vollständig antworten).
pub const STAPEL: usize = 8;

fn einordnen_anweisung() -> String {
    format!(
        "Du hilfst einem privaten Haushaltsbuch, Vorschläge aus Kontobuchungen einzuordnen: Steckt \
         hinter den wiederkehrenden Zahlungen an eine Gegenseite ein Vertrag? {INHALT_REGEL} \
         Jede Zeile beginnt mit einer Nummer und nennt Gegenseite, Verwendungszweck, Kategorie, \
         Wiederkehr, ob es eine Lastschrift ist und ob der Betrag gleich bleibt. \
         Antworte ausschließlich mit einem JSON-Objekt dieser Form: \
         {{\"ergebnisse\": [{{\"nr\": 1, \"vertrag\": true, \"gruppe\": \"wohnen\", \
         \"vertragsart\": \"sonstiges\", \"anbieter\": \"Hausverwaltung Muster\", \"name\": \"Mietvertrag\", \
         \"hinweis\": \"Mietverträge sind meist unbefristet; Kündigung durch Mieter mit drei Monaten Frist.\", \
         \"grund\": null, \"sicherheit\": 90}}]}}. Lass keine Nummer aus. \
         \"vertrag\" ist false bei Einkäufen in Geschäften, Tankstellen oder Restaurants, bei \
         Zahlungsdiensten (PayPal, Klarna) mit wechselnden Beträgen, Abrechnungen von Kreditkarten, \
         Bargeld und Überweisungen zwischen eigenen Konten; dann nenne in \"grund\" kurz, was es ist. \
         \"gruppe\" ist \"wohnen\" (Miete, Hausverwaltung, Strom, Gas, Wasser), \"versicherungen\", \
         \"kredite\" (Darlehen, Finanzierung, Leasing), \"abos\" (Streaming, Telefon, Internet, \
         Zeitung, Verein, Fitness, Rundfunkbeitrag) oder \"sonstiges\". \
         \"vertragsart\" ist \"kredit\", \"ratenkauf\", \"versicherung\", \"abo\", \"sonstiges\" oder null. \
         \"anbieter\" ist der Name des Anbieters, wie er in der Gegenseite oder im Verwendungszweck steht \
         (ohne Zahlungsdienst), oder null. \"name\" ist eine kurze Bezeichnung auf Deutsch ohne Zahlen, \
         z. B. \"Hausratversicherung\" oder \"Mobilfunkvertrag\". \"hinweis\" ist ein kurzer \
         allgemeiner Satz, was bei dieser Art Vertrag zu Laufzeit oder Kündigung üblich ist, oder null – \
         ohne Beträge. \"sicherheit\" ist deine Sicherheit in Prozent (0 bis 100). \
         Nenne keine Beträge und rechne nichts aus."
    )
}

/// Eine Zeile für die KI (ohne Beträge und Daten).
fn einordnen_zeile(nr: usize, f: &Fund) -> String {
    let wiederkehr = match (f.rhythmus, f.anzahl()) {
        (Some(r), n) if n > 1 => format!("{n} Zahlungen, {}", r.anzeige()),
        (Some(r), _) => format!("eine Zahlung, laut Text {}", r.anzeige()),
        (None, _) => "eine Zahlung".into(),
    };
    let betrag = if f.aenderung.is_some() {
        "einmal geändert"
    } else if crate::vorschlaege::einordnen::fester_betrag(f) {
        "gleichbleibend"
    } else {
        "wechselnd"
    };
    format!(
        "{nr} | GEGENSEITE: {} | ZWECK: {} | KATEGORIE: {} | RICHTUNG: {} | WIEDERKEHR: {wiederkehr} | LASTSCHRIFT: {} | BETRAG: {betrag}",
        f.gegenpartei.replace('|', "/"),
        f.zweck.replace('|', "/"),
        if f.kategorie_pfad.is_empty() {
            "keine"
        } else {
            &f.kategorie_pfad
        },
        if f.einnahme { "Einnahme" } else { "Ausgabe" },
        if f.mandat.is_empty() && f.glaeubiger.is_empty() {
            "nein"
        } else {
            "ja"
        },
    )
}

/// Ein kurzer Satz aus der Antwort: ohne Steuerzeichen, ohne Geldbeträge, höchstens `max` Zeichen.
fn satz_lesen(eintrag: &Value, feld: &str, max: usize) -> Option<String> {
    let t: String = eintrag
        .get(feld)?
        .as_str()?
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let t = t.trim();
    let geld = t.contains('€') || t.to_lowercase().contains(" eur") || t.contains("EUR");
    (!t.is_empty() && !geld && t.chars().count() <= max).then(|| t.to_string())
}

/// Liest die Antwort: je Nummer die geprüfte Einordnung. Anbieter muss im gesendeten Text stehen,
/// Namen ohne Zahlen, Hinweise ohne Beträge. Unlesbare Einträge fehlen (werden nachgefragt).
pub(crate) fn einordnen_lesen(
    json: &Value,
    gesendet: &HashMap<usize, String>,
) -> Option<HashMap<usize, KiEinordnung>> {
    let liste = ["ergebnisse", "liste", "vorschlaege", "antworten", "results"]
        .iter()
        .find_map(|k| json.get(*k).and_then(Value::as_array))
        .or_else(|| {
            json.as_object()?.values().find_map(|v| {
                v.as_array()
                    .filter(|a| a.iter().any(|e| e.get("nr").is_some()))
            })
        })?;
    let mut aus = HashMap::new();
    for e in liste {
        let Some(nr) = e
            .get("nr")
            .or_else(|| e.get("nummer"))
            .and_then(antwort::nummer)
        else {
            continue;
        };
        let Some(text) = gesendet.get(&nr) else {
            continue;
        };
        if aus.contains_key(&nr) {
            continue;
        }
        let vertrag = match e.get("vertrag") {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => matches!(s.trim().to_lowercase().as_str(), "ja" | "true"),
            _ => continue,
        };
        let im_text = |name: &String| super::aktionen::name_im_text(name, text);
        let ohne_zahl = |name: &String| !name.chars().any(|c| c.is_ascii_digit());
        aus.insert(
            nr,
            KiEinordnung {
                vertrag,
                gruppe: e
                    .get("gruppe")
                    .and_then(Value::as_str)
                    .and_then(Gruppe::lesen)
                    .filter(|g| *g != Gruppe::Umbuchungen),
                art: e.get("vertragsart").and_then(Value::as_str).and_then(|a| {
                    VertragArt::ALLE
                        .into_iter()
                        .find(|x| x.als_text() == a.trim().to_lowercase())
                }),
                anbieter: kurz(e, "anbieter").filter(im_text),
                name: kurz(e, "name").filter(ohne_zahl),
                hinweis: satz_lesen(e, "hinweis", 200),
                grund: satz_lesen(e, "grund", 120),
                sicherheit: e
                    .get("sicherheit")
                    .and_then(antwort::sicherheit)
                    .unwrap_or(50),
            },
        );
    }
    Some(aus)
}

/// Ergebnis der Arbeit „Vorschläge einordnen“.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EinordnenErgebnis {
    pub text: String,
    /// `gut`, `info` oder `achtung`.
    pub ton: &'static str,
    pub eingeordnet: usize,
    pub kein_vertrag: usize,
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

fn stand(schritt: String, erledigt: usize, gesamt: usize, wartet: bool) -> Stand {
    Stand {
        titel: EINORDNEN_TITEL.into(),
        schritt,
        erledigt: erledigt as u32,
        gesamt: gesamt as u32,
        wartet_auf_ki: wartet,
    }
}

/// Was nach dem Vorbereiten feststeht (ein Schritt mit dem Haushalt).
struct Plan {
    /// (Herkunft, Zeile für die KI ohne Nummer, geschwärzt?)
    eintraege: Vec<(String, Fund, String, bool)>,
    nicht_gesendet: usize,
    liste: schwaerzen::Liste,
}

fn einordnen_vorbereiten(
    h: &Haushalt,
    heute: Tag,
    nur: Option<&[i64]>,
    alle: bool,
) -> Ergebnis<Option<Plan>> {
    if h.ist_nur_lesend() || !protokoll::anbindung(h)?.bereit() {
        return Ok(None);
    }
    crate::vorschlaege::aktualisieren(h)?;
    let offen: HashMap<String, i64> = crate::aufgaben::offene(h)?
        .into_iter()
        .map(|a| (a.schluessel, a.id))
        .collect();
    let gespeichert = liste::gespeichert(h)?;
    let schwaerz_liste = schwaerzen::liste(h)?;
    let fallback = schwaerzen::fallback(h)?;
    let mut eintraege = Vec::new();
    let mut nicht_gesendet = 0;
    for f in crate::vorschlaege::funde(h)? {
        if f.art != FundArt::Vertrag {
            continue;
        }
        let Some(aufgabe) = offen.get(&f.schluessel()) else {
            continue;
        };
        if nur.is_some_and(|n| !n.contains(aufgabe)) {
            continue;
        }
        if !alle && gespeichert.get(&f.herkunft).is_some_and(|g| g.ki.is_some()) {
            continue;
        }
        let g = schwaerzen::schwaerzen(&schwaerz_liste, &einordnen_zeile(0, &f));
        if !g.sicher && fallback != Fallback::Ungeschwaerzt {
            protokoll::nicht_gesendet(
                h,
                heute,
                EINORDNEN_AKTION,
                &g.text,
                Some(("aufgabe", *aufgabe)),
                "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen.",
            )?;
            nicht_gesendet += 1;
            continue;
        }
        // Ohne die Nummer „0 | “ vorn; die Nummer kommt je Auftrag dazu.
        let zeile = g
            .text
            .split_once(" | ")
            .map(|(_, r)| r.to_string())
            .unwrap_or(g.text);
        eintraege.push((f.herkunft.clone(), f, zeile, !g.sicher));
    }
    Ok(Some(Plan {
        eintraege,
        nicht_gesendet,
        liste: schwaerz_liste,
    }))
}

/// Ein Auftrag in Schritten: vorbereiten (kurz), auf die KI warten (ohne Haushalt), eintragen (kurz).
fn auftrag(
    z: &impl Zugriff,
    heute: Tag,
    text: &str,
    ungeschwaerzt: bool,
) -> Ergebnis<protokoll::Ausgang> {
    let system = einordnen_anweisung();
    let a = Auftrag {
        aktion: EINORDNEN_AKTION,
        system: &system,
        text,
        ungeschwaerzt,
        bezug: None,
        nie_wiederverwenden: false,
    };
    let s = match z.mit(|h| protokoll::vorbereiten(h, heute, &a, true))? {
        Vorbereitung::Fertig(ausgang) => return Ok(ausgang),
        Vorbereitung::Senden(s) => s,
    };
    let antwort = s.fragen();
    z.mit(|h| protokoll::abschliessen(h, heute, &s, antwort))
}

/// „Mit KI einordnen“: alle offenen Vertragsvorschläge (oder nur `nur`, Aufgaben-Ids) in kleinen
/// Aufträgen einordnen lassen – mit Fortschritt, Abbruch nach dem laufenden Schritt, eine
/// Nachfrage zu fehlenden Einträgen. `alle`: auch schon eingeordnete neu fragen.
/// Angelegt oder beantwortet wird nichts; „kein Vertrag“ blendet nur aus (zurückholbar).
pub fn einordnen(
    z: &impl Zugriff,
    f: &impl Fortschritt,
    heute: Tag,
    nur: Option<&[i64]>,
    alle: bool,
) -> Ergebnis<EinordnenErgebnis> {
    f.melden(&stand("Vorschläge werden gesammelt …".into(), 0, 0, false));
    let Some(plan) = z.mit(|h| einordnen_vorbereiten(h, heute, nur, alle))? else {
        return Ok(EinordnenErgebnis {
            text: "Die KI ist aus – die Vorschläge bleiben nach festen Regeln eingeordnet.".into(),
            ton: "info",
            eingeordnet: 0,
            kein_vertrag: 0,
        });
    };
    let gesamt_vorschlaege = plan.eintraege.len();
    let stapel: Vec<&[(String, Fund, String, bool)]> = plan.eintraege.chunks(STAPEL).collect();
    let gesamt = stapel.len();
    let mut eingeordnet = 0;
    let mut kein = 0;
    let mut ohne_antwort = 0;
    let mut abgebrochen = false;
    let mut letzter_grund: Option<Grund> = None;
    for (b, teil) in stapel.iter().enumerate() {
        if f.abgebrochen() {
            abgebrochen = true;
            break;
        }
        let mut fehlend: Vec<usize> = (1..=teil.len()).collect();
        let mut antworten: HashMap<usize, KiEinordnung> = HashMap::new();
        let mut auftrag_id = None;
        for versuch in 0..2 {
            if fehlend.is_empty() || (versuch == 1 && f.abgebrochen()) {
                break;
            }
            let gesendet: HashMap<usize, String> = fehlend
                .iter()
                .map(|nr| (*nr, format!("{nr} | {}", teil[nr - 1].2)))
                .collect();
            let mut zeilen: Vec<&String> = gesendet.values().collect();
            zeilen.sort_by_key(|z| z.split(' ').next().and_then(|n| n.parse::<usize>().ok()));
            let schritt = if versuch == 0 {
                format!(
                    "Auftrag {} von {gesamt} · {} · Das Modell antwortet …",
                    b + 1,
                    mehrzahl(teil.len(), "Vorschlag", "Vorschläge")
                )
            } else {
                format!(
                    "Auftrag {} von {gesamt} · Nachfrage zu {} · Das Modell antwortet …",
                    b + 1,
                    mehrzahl(
                        fehlend.len(),
                        "fehlenden Vorschlag",
                        "fehlenden Vorschlägen"
                    )
                )
            };
            f.melden(&stand(schritt, b, gesamt, true));
            let ungeschwaerzt = fehlend.iter().any(|nr| teil[nr - 1].3);
            let text = als_dokument(&format!(
                "VORSCHLÄGE:\n{}",
                zeilen
                    .iter()
                    .map(|z| z.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
            let ergebnis = match auftrag(z, heute, &text, ungeschwaerzt)? {
                Ok(e) => e,
                Err(grund) => {
                    letzter_grund = Some(grund);
                    break;
                }
            };
            auftrag_id = Some(ergebnis.auftrag_id);
            let gelesen = einordnen_lesen(&ergebnis.json, &gesendet);
            let neu_fehlend: Vec<usize> = fehlend
                .iter()
                .copied()
                .filter(|n| !gelesen.as_ref().is_some_and(|g| g.contains_key(n)))
                .collect();
            if !ergebnis.wiederverwendet {
                let anzahl = fehlend.len();
                let beantwortet = anzahl - neu_fehlend.len();
                z.mit(|h| {
                    if gelesen.is_none() {
                        protokoll::unbrauchbar(
                            h,
                            ergebnis.auftrag_id,
                            "Die Antwort der KI enthielt keine Liste der Ergebnisse.",
                        )
                    } else if !neu_fehlend.is_empty() {
                        protokoll::nicht_wiederverwenden(h, ergebnis.auftrag_id)?;
                        protokoll::hinweis_setzen(
                            h,
                            ergebnis.auftrag_id,
                            &format!("Lückenhaft: zu {beantwortet} von {anzahl} Vorschlägen eine Antwort."),
                        )
                    } else {
                        protokoll::hinweis_setzen(
                            h,
                            ergebnis.auftrag_id,
                            &format!("{} eingeordnet.", mehrzahl(anzahl, "Vorschlag", "Vorschläge")),
                        )
                    }
                })?;
            }
            if let Some(g) = gelesen {
                antworten.extend(g);
            }
            fehlend = neu_fehlend;
        }
        f.melden(&stand(
            format!("Auftrag {} von {gesamt} · Ergebnis wird eingetragen", b + 1),
            b,
            gesamt,
            false,
        ));
        ohne_antwort += fehlend.len();
        z.mit(|h| {
            for (nr, mut k) in antworten.drain() {
                let herkunft = &teil[nr - 1].0;
                // Platzhalter aus dem Schwärzen wieder durch die echten Namen ersetzen.
                for feld in [&mut k.anbieter, &mut k.name, &mut k.hinweis, &mut k.grund] {
                    if let Some(t) = feld.as_mut() {
                        *t = plan.liste.zurueck(t);
                    }
                }
                if !k.vertrag {
                    kein += 1;
                }
                eingeordnet += 1;
                liste::ki_speichern(h, herkunft, &k, auftrag_id, heute)?;
            }
            // Ausgeblendetes verschwindet aus „Zu erledigen“, Zurückgeholtes kommt wieder.
            crate::vorschlaege::aktualisieren(h).map(|_| ())
        })?;
        if matches!(
            letzter_grund,
            Some(Grund::BudgetErreicht) | Some(Grund::Aus)
        ) {
            break;
        }
    }
    f.melden(&stand("Fertig".into(), gesamt, gesamt, false));
    let mut saetze = Vec::new();
    if gesamt_vorschlaege == 0 && plan.nicht_gesendet == 0 {
        saetze.push("Es gibt keine Vorschläge, die die KI noch einordnen müsste.".to_string());
    } else if eingeordnet > 0 {
        saetze.push(format!(
            "Die KI hat {} eingeordnet.",
            mehrzahl(eingeordnet, "Vorschlag", "Vorschläge")
        ));
        if kein > 0 {
            saetze.push(format!(
                "{} wohl kein Vertrag und {} jetzt unter „Ausgeblendet“.",
                if kein == 1 {
                    "1 ist".to_string()
                } else {
                    format!("{kein} sind")
                },
                if kein == 1 { "steht" } else { "stehen" }
            ));
        }
    }
    if ohne_antwort > 0 {
        saetze.push(format!(
            "{} ohne Antwort der KI.",
            mehrzahl(ohne_antwort, "Vorschlag", "Vorschläge")
        ));
    }
    if plan.nicht_gesendet > 0 {
        saetze.push(format!(
            "{} nicht gesendet, weil das Schwärzen nicht sicher gelang.",
            mehrzahl(plan.nicht_gesendet, "Vorschlag", "Vorschläge")
        ));
    }
    if abgebrochen {
        saetze.push("Abgebrochen – was bis dahin eingeordnet war, bleibt.".into());
    }
    if let Some(g) = &letzter_grund {
        saetze.push(g.text());
    }
    saetze.push("Angelegt wird nur, was Sie bestätigen.".into());
    let ton = if letzter_grund.is_some() || abgebrochen || ohne_antwort > 0 {
        "achtung"
    } else if eingeordnet > 0 {
        "gut"
    } else {
        "info"
    };
    Ok(EinordnenErgebnis {
        text: saetze.join(" "),
        ton,
        eingeordnet,
        kein_vertrag: kein,
    })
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
