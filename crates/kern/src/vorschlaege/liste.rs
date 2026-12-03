//! Schritt 7 · V: Die Liste „In den Buchungen gefunden“ (Seite Verträge).
//!
//! - **Gruppiert und sortiert:** Wohnen, Versicherungen, Kredite, Abos, Sonstiges, Umbuchungen;
//!   in jeder Gruppe nach Bedeutung (Betrag × Zahlungen im Jahr, Sicherheit) – [`super::einordnen`].
//! - **Ein Hauptweg je Eintrag** („Vertrag anlegen …“), der Rest im Menü „…“.
//! - **Ausgeblendet:** offensichtlich kein Vertrag (Regel oder KI), mit Grund und „Doch anzeigen“.
//! - **Ausgewählte anlegen:** jeder Vorschlag einzeln vorausgefüllt angelegt, ohne Dialog – erst auf
//!   Klick des Menschen, mit „Rückgängig“ ([`ausgewaehlte_anlegen`], [`anlegen_zuruecknehmen`]).
//! - **Einordnung der KI** (falls vorhanden) steht je Gegenpartei in `vorschlag_einordnung`
//!   (`ki::vorschlag::einordnen` schreibt sie, im Hintergrund).
//!
//! Alle Texte entstehen hier; die Oberfläche zeigt sie nur.

use super::einordnen::{self, Einordnung, Gruppe, sicherheit_text};
use super::erkennen::{Fund, FundArt};
use super::{Ergaenzung, aenderung_text, doppelt_text, konto_namen, ziel_name};
use crate::aufgaben::{self, Antwort};
use crate::datum::{self, Tag};
use crate::geld::BetragAnzeige;
use crate::vertraege::Art as VertragArt;
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ───────────────────────── Gespeicherte Einordnung ─────────────────────────

/// Was die KI zu einem Vorschlag gesagt hat (geprüft, ohne Beträge und Daten).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KiEinordnung {
    /// `false`: Die KI hält das für keinen Vertrag.
    pub vertrag: bool,
    pub gruppe: Option<Gruppe>,
    pub art: Option<VertragArt>,
    pub anbieter: Option<String>,
    pub name: Option<String>,
    /// Allgemeiner Hinweis zu Laufzeit oder Kündigung – nur als Hinweis, nie als Angabe.
    pub hinweis: Option<String>,
    /// Kurzer Grund, warum kein Vertrag.
    pub grund: Option<String>,
    pub sicherheit: u8,
}

/// Gespeichert je Gegenpartei (Herkunft).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gespeichert {
    /// Der Mensch will den Vorschlag sehen, auch wenn er als „kein Vertrag“ gilt.
    pub zeigen: bool,
    pub ki: Option<KiEinordnung>,
}

/// Alle gespeicherten Einordnungen, je Herkunft.
pub fn gespeichert(h: &Haushalt) -> Ergebnis<HashMap<String, Gespeichert>> {
    let mut stmt = h.conn.prepare_cached(
        "SELECT herkunft, zeigen, ki_tag, COALESCE(ki_vertrag, 1), ki_gruppe, ki_art, ki_anbieter,
                ki_name, ki_hinweis, ki_grund, COALESCE(ki_sicherheit, 0)
         FROM vorschlag_einordnung",
    )?;
    let zeilen = stmt
        .query_map([], |r| {
            let ki_tag: Option<String> = r.get(2)?;
            let ki = ki_tag.map(|_| -> rusqlite::Result<KiEinordnung> {
                Ok(KiEinordnung {
                    vertrag: r.get::<_, i64>(3)? != 0,
                    gruppe: r
                        .get::<_, Option<String>>(4)?
                        .and_then(|g| Gruppe::lesen(&g)),
                    art: r
                        .get::<_, Option<String>>(5)?
                        .and_then(|a| VertragArt::ALLE.into_iter().find(|x| x.als_text() == a)),
                    anbieter: r.get(6)?,
                    name: r.get(7)?,
                    hinweis: r.get(8)?,
                    grund: r.get(9)?,
                    sicherheit: r.get::<_, i64>(10)?.clamp(0, 100) as u8,
                })
            });
            Ok((
                r.get::<_, String>(0)?,
                Gespeichert {
                    zeigen: r.get::<_, i64>(1)? != 0,
                    ki: ki.transpose()?,
                },
            ))
        })?
        .collect::<Result<HashMap<_, _>, _>>()?;
    Ok(zeilen)
}

/// Speichert die Einordnung der KI zu einer Gegenpartei (ersetzt eine frühere).
pub fn ki_speichern(
    h: &Haushalt,
    herkunft: &str,
    k: &KiEinordnung,
    auftrag_id: Option<i64>,
    heute: Tag,
) -> Ergebnis<()> {
    h.conn.execute(
        "INSERT INTO vorschlag_einordnung(herkunft, ki_tag, ki_vertrag, ki_gruppe, ki_art, ki_anbieter,
                                          ki_name, ki_hinweis, ki_grund, ki_sicherheit, auftrag_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(herkunft) DO UPDATE SET ki_tag = excluded.ki_tag, ki_vertrag = excluded.ki_vertrag,
             ki_gruppe = excluded.ki_gruppe, ki_art = excluded.ki_art, ki_anbieter = excluded.ki_anbieter,
             ki_name = excluded.ki_name, ki_hinweis = excluded.ki_hinweis, ki_grund = excluded.ki_grund,
             ki_sicherheit = excluded.ki_sicherheit, auftrag_id = excluded.auftrag_id",
        params![
            herkunft,
            datum::iso(heute),
            k.vertrag,
            k.gruppe.map(Gruppe::kennung),
            k.art.map(VertragArt::als_text),
            k.anbieter,
            k.name,
            k.hinweis,
            k.grund,
            i64::from(k.sicherheit),
            auftrag_id
        ],
    )?;
    Ok(())
}

/// „Doch anzeigen“: Der ausgeblendete Vorschlag zu dieser Gegenpartei kommt in die Liste (und in
/// „Zu erledigen“). Rückgabe: Satz für die Meldung.
pub fn zeigen(h: &Haushalt, herkunft: &str) -> Ergebnis<String> {
    h.schreibbar()?;
    let fund = super::ausgeblendete(h)?
        .into_iter()
        .find(|(f, _)| f.herkunft == herkunft)
        .map(|(f, _)| f)
        .ok_or_else(|| Fehler::Ungueltig("Dieser Vorschlag ist nicht mehr ausgeblendet.".into()))?;
    h.conn.execute(
        "INSERT INTO vorschlag_einordnung(herkunft, zeigen) VALUES (?1, 1)
         ON CONFLICT(herkunft) DO UPDATE SET zeigen = 1",
        params![herkunft],
    )?;
    super::aktualisieren(h)?;
    Ok(format!(
        "„{}“ steht wieder in der Liste.",
        super::wer(&fund)
    ))
}

// ───────────────────────── Einordnung mit KI ─────────────────────────

/// Offensichtlich kein Vertrag? Mit KI gilt ihr Urteil, sonst die Regel. Grund als Satz.
pub fn kein_vertrag(f: &Fund, g: Option<&Gespeichert>) -> Option<String> {
    if !matches!(f.art, FundArt::Vertrag | FundArt::Planposten) {
        return None;
    }
    match g.and_then(|g| g.ki.as_ref()) {
        Some(k) if f.art == FundArt::Vertrag => (!k.vertrag).then(|| match &k.grund {
            Some(grund) => format!("Laut KI kein Vertrag: {grund}"),
            None => "Laut KI kein Vertrag.".to_string(),
        }),
        _ => einordnen::einordnen(f).kein_vertrag,
    }
}

/// Einordnung ohne KI, mit KI genauer (Gruppe, Sicherheit, Name).
pub fn gesamt(f: &Fund, g: Option<&Gespeichert>) -> Einordnung {
    let mut e = einordnen::einordnen(f);
    if f.art == FundArt::Vertrag
        && let Some(k) = g.and_then(|g| g.ki.as_ref())
    {
        if let Some(gruppe) = k.gruppe.filter(|g| *g != Gruppe::Umbuchungen) {
            e.gruppe = gruppe;
        }
        e.sicherheit = k.sicherheit;
        if let Some(n) = &k.name {
            e.name = n.clone();
        }
        e.rang = f.betrag.als_cent()
            * f.rhythmus
                .and_then(|r| r.monate())
                .map_or(1, |m| (12 / i64::from(m.max(1))).max(1))
            * i64::from(k.sicherheit);
    }
    e.kein_vertrag = kein_vertrag(f, g);
    e
}

/// Was in das Formular kommt: von der KI (falls eingeordnet), sonst nach Regel (Name aus der
/// Kategorie, Art aus der Gruppe). Nie Beträge oder Daten.
pub fn ergaenzung(f: &Fund, g: Option<&Gespeichert>) -> Ergaenzung {
    let e = gesamt(f, g);
    let ki = g.and_then(|g| g.ki.as_ref());
    let art = ki
        .and_then(|k| k.art)
        .or_else(|| {
            (f.vertrag_art == VertragArt::Sonstiges)
                .then(|| e.gruppe.vertrag_art())
                .flatten()
        })
        .or(Some(f.vertrag_art));
    Ergaenzung {
        vertrag_art: art,
        anbieter: ki.and_then(|k| k.anbieter.clone()),
        name: Some(e.name),
        gegenstand: None,
        satz: ki.map(ki_satz).unwrap_or_default(),
    }
}

/// „Von der KI eingeordnet: Art „Versicherung“, Name „Hausratversicherung“ – bitte prüfen.“
pub fn ki_satz(k: &KiEinordnung) -> String {
    let mut teile = Vec::new();
    if let Some(a) = k.art {
        teile.push(format!("Art „{}“", a.anzeige()));
    }
    if let Some(a) = &k.anbieter {
        teile.push(format!("Anbieter „{a}“"));
    }
    if let Some(n) = &k.name {
        teile.push(format!("Name „{n}“"));
    }
    if teile.is_empty() {
        "Von der KI eingeordnet – sie hatte nichts zu ergänzen.".into()
    } else {
        format!("Von der KI ergänzt: {} – bitte prüfen.", teile.join(", "))
    }
}

/// Hinweis der KI zu Laufzeit/Kündigung, deutlich als Hinweis gekennzeichnet.
fn ki_hinweis(k: &KiEinordnung) -> Option<String> {
    k.hinweis
        .as_ref()
        .map(|h| format!("Hinweis der KI (allgemein, bitte im Vertrag prüfen): {h}"))
}

// ───────────────────────── Ansicht ─────────────────────────

/// Große Angaben oben im Dialog und in der Zeile der Liste.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Uebersicht {
    /// „Miete“ (Name) – bei Umbuchungen „Girokonto Lena → Tagesgeld“.
    pub titel: String,
    /// Anbieter bzw. Gegenpartei, wenn anders als der Titel; sonst leer.
    pub anbieter: String,
    /// Betrag der jüngsten Zahlung, ohne Vorzeichen (wie die Vertragsliste).
    pub betrag: BetragAnzeige,
    /// „monatlich“ oder „Rhythmus noch offen“.
    pub rhythmus: String,
    pub konto: String,
    /// „01.12.2026“ oder „noch offen“.
    pub naechste: String,
    /// „3 Zahlungen · zuletzt 01.11.2026“
    pub zahlungen: String,
    /// „Vertrag: sehr wahrscheinlich“, „Vertrag: unsicher“, „Umbuchung: sicher erkannt“
    pub sicherheit: String,
    /// `gut`, `info` oder `leise`.
    pub sicherheit_ton: String,
    /// Bei Einordnung durch die KI: „sehr wahrscheinlich (KI)“ – sonst „nach festen Regeln“.
    pub sicherheit_quelle: String,
    /// „Wohnen und Energie“
    pub gruppe: String,
    /// „Zuletzt 1.240,00 €, vorher 1.120,00 € – Erhöhung ab 10/2026?“
    pub aenderung: Option<String>,
    /// Gleiche Gegenpartei auf anderen Konten.
    pub doppelt: Option<String>,
    /// Hinweis ohne KI (z. B. Zahlungsdienst mit festem Betrag).
    pub hinweis: Option<String>,
    /// Die KI hat eingeordnet.
    pub von_ki: bool,
    /// Hinweis der KI zu Laufzeit/Kündigung (nur Hinweis).
    pub ki_hinweis: Option<String>,
}

/// Ein Eintrag der Liste.
#[derive(Clone, Debug, Serialize)]
pub struct VorschlagEintrag {
    pub aufgabe_id: i64,
    /// `vertrag`, `planposten` oder `umbuchung`.
    pub art: String,
    pub uebersicht: Uebersicht,
    /// Der eine Hauptweg, z. B. „Vertrag anlegen …“ (öffnet das Formular).
    pub hauptweg: Antwort,
    /// Weitere Antworten fürs Menü „…“ (z. B. „Nur als Planposten …“, „Nein, kein Vertrag“).
    pub weitere: Vec<Antwort>,
    /// Lässt sich mit „Ausgewählte anlegen“ ohne Dialog anlegen.
    pub sammel: bool,
    /// Der ganze Satz wie in „Zu erledigen“.
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct VorschlagGruppe {
    pub kennung: String,
    pub titel: String,
    pub eintraege: Vec<VorschlagEintrag>,
}

/// Ausgeblendet: offensichtlich kein Vertrag.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AusgeblendetEintrag {
    pub herkunft: String,
    pub titel: String,
    /// „Gemeinschaftskonto · 4 Zahlungen · zuletzt 63,12 € am 28.11.2026“
    pub zeile: String,
    pub grund: String,
}

/// Stand der KI für die Liste.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KiStand {
    /// KI an und Datei schreibbar: „Mit KI einordnen“ geht.
    pub bereit: bool,
    /// „Nach festen Regeln eingeordnet. Die KI kann genauer sortieren …“ / „5 von 7 von der KI eingeordnet.“
    pub text: String,
    /// Beschriftung des Knopfs, wenn es etwas einzuordnen gibt.
    pub knopf: Option<String>,
}

pub(crate) fn uebersicht(
    f: &Fund,
    g: Option<&Gespeichert>,
    konten: &HashMap<i64, String>,
) -> Uebersicht {
    let e = gesamt(f, g);
    let ki = if f.art == FundArt::Vertrag {
        g.and_then(|g| g.ki.as_ref())
    } else {
        None
    };
    let konto = konten.get(&f.konto_id).cloned().unwrap_or_default();
    let (titel, anbieter) = if f.art == FundArt::Umbuchung {
        (
            format!("{} → {}", konto, ziel_name(f, konten)),
            if f.zweck.is_empty() {
                String::new()
            } else {
                f.zweck.clone()
            },
        )
    } else {
        let anbieter = ki
            .and_then(|k| k.anbieter.clone())
            .unwrap_or_else(|| super::wer(f).to_string());
        let anbieter = if anbieter == e.name {
            String::new()
        } else {
            anbieter
        };
        (e.name.clone(), anbieter)
    };
    let (wort, ton) = sicherheit_text(e.sicherheit);
    let sicherheit = match f.art {
        FundArt::Umbuchung => "Umbuchung: sicher erkannt".to_string(),
        FundArt::Vertrag => format!("Vertrag: {wort}"),
        _ => format!("Regelmäßig: {wort}"),
    };
    let n = f.anzahl();
    let zahlungen = if f.art == FundArt::Umbuchung {
        format!(
            "{} {} · zuletzt {}",
            f.umbuchungen,
            if f.umbuchungen == 1 {
                "Umbuchung"
            } else {
                "Umbuchungen"
            },
            datum::anzeigen(f.letzte)
        )
    } else {
        format!(
            "{n} {} · zuletzt {}",
            if n == 1 { "Zahlung" } else { "Zahlungen" },
            datum::anzeigen(f.letzte)
        )
    };
    // Review 3: ohne Vorzeichen, wie die Rate in der Vertragsliste – die Richtung ergibt sich aus
    // dem Zusammenhang (Vertrag, Umbuchung „von → an“).
    Uebersicht {
        titel,
        anbieter,
        betrag: f.betrag.betrag().into(),
        rhythmus: match (f.rhythmus, f.rhythmus_aus_abstand) {
            (Some(r), true) => r.anzeige().to_string(),
            (Some(r), false) => format!("{} (laut Text)", r.anzeige()),
            (None, _) => "Rhythmus noch offen".into(),
        },
        konto,
        naechste: f
            .naechste
            .map(datum::anzeigen)
            .unwrap_or_else(|| "noch offen".into()),
        zahlungen,
        sicherheit,
        sicherheit_ton: ton.into(),
        sicherheit_quelle: if ki.is_some() {
            "von der KI eingeordnet".into()
        } else {
            "nach festen Regeln".into()
        },
        gruppe: e.gruppe.titel().into(),
        aenderung: aenderung_text(f),
        doppelt: doppelt_text(f, konten),
        hinweis: e.hinweis,
        von_ki: ki.is_some(),
        ki_hinweis: ki.and_then(ki_hinweis),
    }
}

/// Hauptweg und weitere Antworten (ein Hauptweg statt drei gleichrangiger Knöpfe).
fn wege(antworten: &[Antwort]) -> Option<(Antwort, Vec<Antwort>)> {
    let haupt = antworten
        .iter()
        .position(|a| a.kennung.starts_with("formular:"))
        .unwrap_or(0);
    let mut weitere = antworten.to_vec();
    let h = (!weitere.is_empty()).then(|| weitere.remove(haupt))?;
    Some((h, weitere))
}

/// Die ganze Liste (gruppiert, sortiert, Ausgeblendetes, Stand der KI). `art`: `vertrag` zeigt
/// Verträge und regelmäßige Umbuchungen; sonst nur Funde dieser Art.
pub fn eintraege(
    h: &Haushalt,
    art: &str,
) -> Ergebnis<(Vec<VorschlagGruppe>, Vec<AusgeblendetEintrag>, KiStand)> {
    let (funde, ausgeblendet) = super::aufteilen(h)?;
    let gespeichert = gespeichert(h)?;
    let konten = konto_namen(h)?;
    let offen: HashMap<String, aufgaben::Aufgabe> = aufgaben::offene(h)?
        .into_iter()
        .map(|a| (a.schluessel.clone(), a))
        .collect();
    let passt =
        |f: &Fund| f.art.kennung() == art || (art == "vertrag" && f.art == FundArt::Umbuchung);
    let mut je_gruppe: HashMap<Gruppe, Vec<(i64, VorschlagEintrag)>> = HashMap::new();
    let mut vertraege = 0;
    let mut von_ki = 0;
    for f in funde.iter().filter(|f| passt(f)) {
        let Some(a) = offen.get(&f.schluessel()) else {
            continue;
        };
        let Some((hauptweg, weitere)) = wege(&a.antworten) else {
            continue;
        };
        let g = gespeichert.get(&f.herkunft);
        let e = gesamt(f, g);
        if f.art == FundArt::Vertrag {
            vertraege += 1;
            if g.is_some_and(|g| g.ki.is_some()) {
                von_ki += 1;
            }
        }
        je_gruppe.entry(e.gruppe).or_default().push((
            e.rang,
            VorschlagEintrag {
                aufgabe_id: a.id,
                art: f.art.kennung().into(),
                uebersicht: uebersicht(f, g, &konten),
                sammel: matches!(f.art, FundArt::Vertrag | FundArt::Umbuchung)
                    && hauptweg.kennung.starts_with("formular:"),
                hauptweg,
                weitere,
                text: a.text.clone(),
            },
        ));
    }
    let gruppen = Gruppe::ALLE
        .into_iter()
        .filter_map(|g| {
            let mut liste = je_gruppe.remove(&g)?;
            liste.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.aufgabe_id.cmp(&b.1.aufgabe_id)));
            Some(VorschlagGruppe {
                kennung: g.kennung().into(),
                titel: g.titel().into(),
                eintraege: liste.into_iter().map(|(_, e)| e).collect(),
            })
        })
        .collect();
    let mut aus: Vec<AusgeblendetEintrag> = ausgeblendet
        .iter()
        .filter(|(f, _)| passt(f))
        .map(|(f, grund)| {
            let konto = konten.get(&f.konto_id).map(String::as_str).unwrap_or("");
            AusgeblendetEintrag {
                herkunft: f.herkunft.clone(),
                titel: super::wer(f).to_string(),
                zeile: format!(
                    "{konto} · {} {} · zuletzt {} am {}",
                    f.anzahl(),
                    if f.anzahl() == 1 {
                        "Zahlung"
                    } else {
                        "Zahlungen"
                    },
                    f.betrag.anzeigen(),
                    datum::anzeigen(f.letzte)
                ),
                grund: grund.clone(),
            }
        })
        .collect();
    aus.sort_by(|a, b| a.titel.cmp(&b.titel));
    let bereit = !h.ist_nur_lesend() && crate::ki::protokoll::anbindung(h)?.bereit();
    let offen_ki = vertraege - von_ki;
    let ki = KiStand {
        bereit,
        // Review 3: ohne Anzahl – die steht einmal am Abschnitt (Zähler und Satz widersprechen
        // sich so nie, auch nicht nach „Ausgewählte anlegen“).
        text: match (bereit, vertraege, von_ki) {
            (_, 0, _) => String::new(),
            (false, _, 0) => "Nach festen Regeln eingeordnet. Mit eingeschalteter KI lassen sich die Vorschläge genauer sortieren und benennen.".into(),
            (_, n, 0) => format!(
                "Nach festen Regeln eingeordnet. Die KI kann {} genauer sortieren, benennen und erkennen, was kein Vertrag ist.",
                if n == 1 { "den Vertragsvorschlag" } else { "die Vertragsvorschläge" }
            ),
            (_, n, k) if k == n => format!(
                "{} von der KI eingeordnet. Angelegt wird nur, was Sie bestätigen.",
                if n == 1 { "Der Vertragsvorschlag ist" } else { "Alle Vertragsvorschläge sind" }
            ),
            _ => "Zum Teil von der KI eingeordnet (Kennzeichen „von der KI eingeordnet“), die übrigen nach festen Regeln.".into(),
        },
        knopf: (bereit && offen_ki > 0).then(|| "Mit KI einordnen".into()),
    };
    Ok((gruppen, aus, ki))
}

// ───────────────────────── Ausgewählte anlegen ─────────────────────────

/// Was „Ausgewählte anlegen“ angelegt hat – für „Rückgängig“.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Angelegt {
    pub aufgabe_id: i64,
    /// `vertrag` oder `umbuchung` (Planposten).
    pub art: String,
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sammelergebnis {
    /// Satz für die Meldung.
    pub satz: String,
    pub angelegt: Vec<Angelegt>,
    /// Je nicht angelegtem Vorschlag ein Satz (bleibt in der Liste).
    pub fehler: Vec<String>,
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

/// Legt jeden gewählten Vorschlag einzeln an – vorausgefüllt wie das Formular (mit der Einordnung
/// der KI, falls vorhanden), ohne Dialog. Nur auf ausdrücklichen Klick des Menschen. Was nicht geht
/// (z. B. inzwischen erledigt), bleibt mit Grund stehen. Überwiesen oder gekündigt wird nichts.
pub fn ausgewaehlte_anlegen(
    h: &Haushalt,
    aufgaben: &[i64],
    heute: Tag,
) -> Ergebnis<Sammelergebnis> {
    h.schreibbar()?;
    let mut angelegt = Vec::new();
    let mut fehler = Vec::new();
    for &aufgabe_id in aufgaben {
        match einen_anlegen(h, aufgabe_id, heute) {
            Ok(a) => angelegt.push(a),
            Err(e) => fehler.push(e.to_string()),
        }
    }
    let vertraege = angelegt.iter().filter(|a| a.art == "vertrag").count();
    let umbuchungen = angelegt.len() - vertraege;
    let mut teile = Vec::new();
    if vertraege > 0 {
        teile.push(mehrzahl(vertraege, "Vertrag", "Verträge"));
    }
    if umbuchungen > 0 {
        teile.push(mehrzahl(
            umbuchungen,
            "regelmäßige Umbuchung",
            "regelmäßige Umbuchungen",
        ));
    }
    let mut satz = if teile.is_empty() {
        "Nichts angelegt.".to_string()
    } else {
        format!(
            "{} angelegt ({}); die Buchungen sind zugeordnet. Bitte bei Gelegenheit Laufzeit und Kündigungsfrist ergänzen.",
            teile.join(" und "),
            angelegt
                .iter()
                .map(|a| format!("„{}“", a.name))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    if !fehler.is_empty() {
        satz = format!(
            "{satz} {} nicht angelegt: {}",
            mehrzahl(fehler.len(), "Vorschlag", "Vorschläge"),
            fehler.join(" ")
        );
    }
    Ok(Sammelergebnis {
        satz,
        angelegt,
        fehler,
    })
}

fn einen_anlegen(h: &Haushalt, aufgabe_id: i64, heute: Tag) -> Ergebnis<Angelegt> {
    let (_, f) = super::fund_zur_aufgabe(h, aufgabe_id)?;
    match f.art {
        FundArt::Vertrag => {
            let g = gespeichert(h)?;
            let eingabe = super::vertrag_eingabe_eingeordnet(&f, g.get(&f.herkunft));
            let id = crate::vertraege::ansicht::speichern(h, &eingabe, heute)?;
            super::angenommen(h, aufgabe_id, "vertrag", id, &f.umsaetze, heute)?;
            Ok(Angelegt {
                aufgabe_id,
                art: "vertrag".into(),
                id,
                name: eingabe.name,
            })
        }
        FundArt::Umbuchung => {
            let eingabe = super::umbuchung_eingabe(&f, aufgabe_id);
            let geplant = super::umbuchung_planen(h, &eingabe, heute)?;
            Ok(Angelegt {
                aufgabe_id,
                art: "umbuchung".into(),
                id: geplant.planposten_id,
                name: eingabe.name,
            })
        }
        _ => Err(Fehler::Ungueltig(format!(
            "„{}“ braucht das Formular.",
            super::wer(&f)
        ))),
    }
}

/// „Rückgängig“ nach „Ausgewählte anlegen“: entfernt das Angelegte wieder (Buchungen bleiben) und
/// öffnet die Vorschläge erneut.
pub fn anlegen_zuruecknehmen(h: &Haushalt, angelegt: &[Angelegt]) -> Ergebnis<String> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    let mut n = 0;
    for a in angelegt {
        // Nur, was wirklich aus diesem Vorschlag entstanden ist.
        let antwort: Option<String> = h
            .conn
            .query_row(
                "SELECT antwort FROM aufgabe WHERE id = ?1 AND art LIKE 'vorschlaege.%'",
                params![a.aufgabe_id],
                |r| r.get(0),
            )
            .ok()
            .flatten();
        if antwort.as_deref() != Some(&format!("formular:{}", a.art)) {
            continue;
        }
        match a.art.as_str() {
            "vertrag" => {
                if crate::vertraege::laden(h, a.id).is_ok() {
                    crate::vertraege::loeschen(h, a.id)?;
                }
            }
            "umbuchung" => {
                if crate::plan::posten_laden(h, a.id).is_ok() {
                    crate::plan::posten_loeschen(h, a.id)?;
                }
            }
            _ => continue,
        }
        h.conn.execute(
            "UPDATE aufgabe SET status = 'offen', antwort = NULL, erledigt = NULL, erledigt_durch = NULL
             WHERE id = ?1",
            params![a.aufgabe_id],
        )?;
        n += 1;
    }
    super::aktualisieren(h)?;
    schritt.commit()?;
    Ok(if n == 0 {
        "Nichts zurückgenommen – das Angelegte wurde inzwischen geändert.".into()
    } else {
        format!(
            "Zurückgenommen: {} wieder entfernt; die Vorschläge stehen wieder in der Liste.",
            mehrzahl(n, "Eintrag", "Einträge")
        )
    })
}
