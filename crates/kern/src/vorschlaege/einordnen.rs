//! Schritt 7 · V: Vorschläge einordnen – ohne KI, ohne Datenbank.
//!
//! Nach dem Einlesen echter Daten stand in „In den Buchungen gefunden“ alles gemischt: Miete neben
//! PayPal, Kreditkarten-Abrechnungen neben Versicherungen. Dieses Modul ordnet jeden Fund ein:
//!
//! - **Gruppe** (Wohnen, Versicherungen, Kredite, Abos, Sonstiges, Umbuchungen) aus Kategorie,
//!   eingebautem Händlerwissen ([`crate::kategorien::haendler`]) und Wörtern in Gegenpartei/Zweck.
//! - **Sicherheit**, dass ein Vertrag dahintersteckt (Lastschrift, Rhythmus aus Abständen, fester
//!   Betrag, passende Kategorie).
//! - **Bedeutung** (Rang) zum Sortieren: Betrag × Zahlungen im Jahr, gewichtet mit der Sicherheit.
//!   Der Rang wird nie angezeigt, er bestimmt nur die Reihenfolge.
//! - **Offensichtlich kein Vertrag** mit Grund: Einkäufe bei Supermarkt, Tankstelle & Co.,
//!   Zahlungsdienste und Banken mit wechselnden Beträgen, Kreditkarten-Abrechnungen, Bargeld.
//!   Solche Funde werden ausgeblendet (sichtbar in „Ausgeblendet“, mit „Doch anzeigen“).
//!
//! Die KI kann das später genauer machen (`ki::vorschlag::einordnen`); ohne KI gilt diese Regel.

use super::erkennen::{Fund, FundArt, name_normal};
use crate::geld::Cent;
use crate::kategorien::haendler;
use crate::vertraege::Art as VertragArt;
use serde::Serialize;

/// Gruppen der Liste „In den Buchungen gefunden“, in dieser Reihenfolge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gruppe {
    Wohnen,
    Versicherungen,
    Kredite,
    Abos,
    Sonstiges,
    Umbuchungen,
}

impl Gruppe {
    pub const ALLE: [Gruppe; 6] = [
        Gruppe::Wohnen,
        Gruppe::Versicherungen,
        Gruppe::Kredite,
        Gruppe::Abos,
        Gruppe::Sonstiges,
        Gruppe::Umbuchungen,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Gruppe::Wohnen => "wohnen",
            Gruppe::Versicherungen => "versicherungen",
            Gruppe::Kredite => "kredite",
            Gruppe::Abos => "abos",
            Gruppe::Sonstiges => "sonstiges",
            Gruppe::Umbuchungen => "umbuchungen",
        }
    }

    pub fn lesen(text: &str) -> Option<Gruppe> {
        let t = text.trim().to_lowercase();
        Gruppe::ALLE.into_iter().find(|g| g.kennung() == t)
    }

    pub fn titel(self) -> &'static str {
        match self {
            Gruppe::Wohnen => "Wohnen und Energie",
            Gruppe::Versicherungen => "Versicherungen",
            Gruppe::Kredite => "Kredite und Finanzierungen",
            Gruppe::Abos => "Abos, Telefon und Mitgliedschaften",
            Gruppe::Sonstiges => "Sonstige Verträge",
            Gruppe::Umbuchungen => "Umbuchungen zwischen eigenen Konten",
        }
    }

    /// Passende Art des Vertrags, wenn die Gruppe eine nahelegt.
    pub fn vertrag_art(self) -> Option<VertragArt> {
        match self {
            Gruppe::Versicherungen => Some(VertragArt::Versicherung),
            Gruppe::Kredite => Some(VertragArt::Kredit),
            Gruppe::Abos => Some(VertragArt::Abo),
            Gruppe::Wohnen => Some(VertragArt::Sonstiges),
            _ => None,
        }
    }
}

/// Ergebnis der Einordnung eines Fundes (ohne KI).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Einordnung {
    pub gruppe: Gruppe,
    /// Wie sicher ein Vertrag (bzw. eine regelmäßige Zahlung) dahintersteckt, 0–100.
    pub sicherheit: u8,
    /// Offensichtlich kein Vertrag: der Grund als Satz. Dann wird der Fund ausgeblendet.
    pub kein_vertrag: Option<String>,
    /// Vorschlag für den Namen, z. B. „Miete“ aus der Kategorie „Wohnen › Miete“; sonst die
    /// Gegenpartei.
    pub name: String,
    /// Hinweis ohne KI, z. B. „Bezahlt über PayPal …“.
    pub hinweis: Option<String>,
    /// Zum Sortieren (nie angezeigt): Betrag × Zahlungen im Jahr × Sicherheit.
    pub rang: i64,
}

/// Wörter je Gruppe (Wortanfang; ab fünf Buchstaben auch innerhalb eines Wortes).
const GRUPPEN_WOERTER: &[(Gruppe, &[&str])] = &[
    (
        Gruppe::Versicherungen,
        &[
            "versicherung",
            "versich",
            "police",
            "krankenkasse",
            "haftpflicht",
            "hausrat",
            "allianz",
            "ergo",
            "huk",
            "devk",
            "signal iduna",
        ],
    ),
    (
        Gruppe::Kredite,
        &[
            "darlehen",
            "finanzierung",
            "leasing",
            "ratenkauf",
            "tilgung",
            "kreditrate",
            "autokredit",
            "ratenkredit",
            "baufinanzierung",
        ],
    ),
    (
        Gruppe::Wohnen,
        &[
            "miete",
            "kaltmiete",
            "warmmiete",
            "hausverwaltung",
            "wohnungsbau",
            "wohnungsgesellschaft",
            "wohnungsgenossenschaft",
            "baugenossenschaft",
            "wohnbau",
            "immobilien",
            "vermietung",
            "hausgeld",
            "nebenkosten",
            "stadtwerke",
            "strom",
            "erdgas",
            "energie",
            "fernwaerme",
            "wasser",
            "abwasser",
            "abschlag",
            "muellabfuhr",
            "grundsteuer",
        ],
    ),
    (
        Gruppe::Abos,
        &[
            "abonnement",
            "streaming",
            "mitglied",
            "verein",
            "fitness",
            "telefon",
            "mobilfunk",
            "handy",
            "internet",
            "rundfunk",
            "zeitung",
            "deutschlandticket",
        ],
    ),
];

/// Ganze Wörter (zu kurz für „beginnt mit“).
const GANZE_WOERTER: &[(Gruppe, &str)] = &[
    (Gruppe::Abos, "abo"),
    (Gruppe::Abos, "dsl"),
    (Gruppe::Wohnen, "gas"),
    (Gruppe::Kredite, "kredit"),
    (Gruppe::Kredite, "rate"),
];

/// Zahlungsdienste: Dahinter stecken meist verschiedene Händler.
const ZAHLUNGSDIENSTE: &[(&str, &str)] = &[
    ("paypal", "PayPal"),
    ("klarna", "Klarna"),
    ("sumup", "SumUp"),
    ("stripe", "Stripe"),
    ("adyen", "Adyen"),
    ("mollie", "Mollie"),
    ("unzer", "Unzer"),
    ("payone", "Payone"),
    ("computop", "Computop"),
    ("ratepay", "Ratepay"),
    ("riverty", "Riverty"),
    ("afterpay", "Afterpay"),
    ("billpay", "Billpay"),
    ("giropay", "giropay"),
    ("wirecard", "Wirecard"),
    ("zettle", "Zettle"),
    ("sofortueberweisung", "Sofortüberweisung"),
    ("amazon payments", "Amazon Payments"),
    ("google payment", "Google Payment"),
    ("apple pay", "Apple Pay"),
];

/// Banken (Wörter in der Gegenpartei).
const BANKEN: &[&str] = &[
    "bank",
    "sparkasse",
    "volksbank",
    "raiffeisenbank",
    "postbank",
    "commerzbank",
    "comdirect",
    "consorsbank",
    "dkb",
    "ing",
    "n26",
    "targobank",
    "santander",
    "hypovereinsbank",
    "sparda",
    "psd",
];

/// Händlerwissen-Kennungen für Alltagseinkäufe: kein Vertrag.
const ALLTAG: &[&str] = &[
    "lebensmittel",
    "haushalt.drogerie",
    "haushalt.haushaltswaren",
    "haushalt",
    "mobilitaet.tanken",
    "mobilitaet.werkstatt",
    "freizeit.restaurant",
    "freizeit.ausfluege",
    "freizeit.buecher_medien",
    "freizeit.urlaub",
    "persoenliches.kleidung",
    "persoenliches.friseur",
    "gesundheit.apotheke",
    "wohnen.reparatur",
    "wohnen.einrichtung",
    "kinder.spielzeug",
];

fn woerter(text: &str) -> Vec<String> {
    name_normal(text)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Kommt `muster` (ein oder mehrere Wörter) in den Wörtern vor? Einzelne Wörter als Wortanfang,
/// ab fünf Buchstaben auch innerhalb eines Wortes („Stadtwerke“ in „Musterstadtwerke“).
fn hat(w: &[String], muster: &str) -> bool {
    let teile: Vec<&str> = muster.split(' ').collect();
    if teile.len() > 1 {
        return w
            .windows(teile.len())
            .any(|f| f.iter().zip(&teile).all(|(x, m)| x.starts_with(m)));
    }
    w.iter()
        .any(|x| x.starts_with(muster) || (muster.len() >= 5 && x.contains(muster)))
}

fn ganz(w: &[String], wort: &str) -> bool {
    w.iter().any(|x| x == wort)
}

/// Gruppe aus der Kennung einer Kategorie (eigene Kategorie des Fundes oder Händlerwissen).
pub fn gruppe_aus_kennung(kennung: &str) -> Option<Gruppe> {
    let ist = |p: &str| kennung == p || kennung.starts_with(&format!("{p}."));
    if ist("versicherungen") {
        Some(Gruppe::Versicherungen)
    } else if ist("kredite") {
        Some(Gruppe::Kredite)
    } else if ist("abos") || kennung == "freizeit.sport_verein" || kennung == "abos.telefon" {
        Some(Gruppe::Abos)
    } else if kennung == "wohnen.miete" || kennung == "wohnen.nebenkosten" || ist("energie") {
        Some(Gruppe::Wohnen)
    } else {
        None
    }
}

fn kreditkarte(w: &[String]) -> bool {
    w.iter().any(|x| {
        x.starts_with("kreditkarte")
            || x.starts_with("kartenabrechnung")
            || x.contains("kreditkartenabrechnung")
    }) || (hat(w, "abrechnung") && (ganz(w, "visa") || hat(w, "mastercard") || ganz(w, "amex")))
}

fn kartengebuehr(w: &[String]) -> bool {
    [
        "jahresgebuehr",
        "kartengebuehr",
        "jahresentgelt",
        "jahrespreis",
    ]
    .iter()
    .any(|m| hat(w, m))
}

fn zahlungsdienst(w: &[String]) -> Option<&'static str> {
    ZAHLUNGSDIENSTE
        .iter()
        .find(|(m, _)| {
            if m.contains(' ') {
                hat(w, m)
            } else {
                w.iter().any(|x| x.starts_with(m))
            }
        })
        .map(|(_, name)| *name)
}

fn bank(w: &[String]) -> bool {
    // „Beispielbank“, „Sparkasse Musterstadt“; kurze Namen („ING“, „DKB“) nur als ganzes Wort.
    w.iter().any(|x| x.ends_with("bank"))
        || BANKEN.iter().any(|b| {
            if b.len() <= 4 {
                ganz(w, b)
            } else {
                w.iter().any(|x| x.contains(b))
            }
        })
}

fn bargeld(w: &[String]) -> bool {
    ["geldautomat", "bargeld", "barauszahlung", "auszahlung"]
        .iter()
        .any(|m| hat(w, m))
        || ganz(w, "atm")
}

/// Gruppe aus Wörtern (erste passende Gruppe in der Reihenfolge der Liste).
fn gruppe_aus_woertern(w: &[String]) -> Option<Gruppe> {
    if kreditkarte(w) {
        // „Kreditkarte“ ist kein Kredit.
        return None;
    }
    for (gruppe, muster) in GRUPPEN_WOERTER {
        if muster.iter().any(|m| hat(w, m)) {
            return Some(*gruppe);
        }
    }
    GANZE_WOERTER
        .iter()
        .find(|(_, wort)| ganz(w, wort))
        .map(|(g, _)| *g)
}

/// Bleibt der Betrag gleich (höchstens 2 % Abstand) – oder ändert er sich genau einmal?
pub fn fester_betrag(f: &Fund) -> bool {
    f.aenderung.is_some()
        || (f.groesster.als_cent() - f.kleinster.als_cent()) * 50 <= f.groesster.als_cent()
}

/// Zahlungen im Jahr (für den Rang); ohne bekannten Rhythmus eine.
fn je_jahr(f: &Fund) -> i64 {
    f.rhythmus
        .and_then(|r| r.monate())
        .map_or(1, |m| (12 / i64::from(m.max(1))).max(1))
}

/// Unterkategorien, deren Name auch ein guter Name für den Vertrag ist („Miete“, „Strom“).
const NAME_AUS_KATEGORIE: &[&str] = &[
    "wohnen.miete",
    "wohnen.nebenkosten",
    "energie.strom",
    "energie.heizung",
    "energie.wasser",
    "abos.telefon",
    "abos.zeitung",
    "versicherungen.kfz",
    "versicherungen.kranken",
];

/// Name aus der Kategorie („Wohnen › Miete“ → „Miete“), wenn er etwas sagt.
fn name_aus_kategorie(f: &Fund) -> Option<String> {
    if !NAME_AUS_KATEGORIE.contains(&f.kennung.as_str()) {
        return None;
    }
    let (_, letzter) = f.kategorie_pfad.rsplit_once(" › ")?;
    let letzter = letzter.trim();
    (!letzter.is_empty()).then(|| letzter.to_string())
}

/// Ordnet einen Fund ein (ohne KI).
pub fn einordnen(f: &Fund) -> Einordnung {
    let text = format!("{} {}", f.gegenpartei, f.zweck);
    let w = woerter(&text);
    let gp = woerter(&f.gegenpartei);
    let fest = fester_betrag(f);
    let lastschrift = !f.mandat.is_empty() || !f.glaeubiger.is_empty();
    let haendler = if f.einnahme {
        None
    } else {
        haendler::erkennen(&f.gegenpartei, &f.zweck, -f.betrag)
    };

    if f.art == FundArt::Umbuchung {
        return Einordnung {
            gruppe: Gruppe::Umbuchungen,
            sicherheit: 90,
            kein_vertrag: None,
            name: f.gegenpartei.clone(),
            hinweis: None,
            rang: f.betrag.als_cent() * je_jahr(f) * 90,
        };
    }

    let gruppe = gruppe_aus_kennung(&f.kennung)
        .or_else(|| haendler.and_then(|t| gruppe_aus_kennung(t.kennung)))
        .or_else(|| gruppe_aus_woertern(&w))
        .or(match (f.art, f.vertrag_art) {
            (FundArt::Vertrag, VertragArt::Versicherung) => Some(Gruppe::Versicherungen),
            (FundArt::Vertrag, VertragArt::Kredit | VertragArt::Ratenkauf) => Some(Gruppe::Kredite),
            (FundArt::Vertrag, VertragArt::Abo) => Some(Gruppe::Abos),
            _ => None,
        })
        .unwrap_or(Gruppe::Sonstiges);
    let vertragsgruppe = gruppe != Gruppe::Sonstiges;

    // ── Offensichtlich kein Vertrag (nur Ausgaben) ──
    let mut kein_vertrag = None;
    let mut hinweis = None;
    if !f.einnahme && f.art != FundArt::Besitz {
        if kreditkarte(&w) && !kartengebuehr(&w) {
            kein_vertrag = Some(
                "Abrechnung einer Kreditkarte – ein Ausgleich zwischen eigenen Konten, kein Vertrag."
                    .to_string(),
            );
        } else if bargeld(&w) {
            kein_vertrag = Some("Bargeld vom Automaten – kein Vertrag.".into());
        } else if let Some(dienst) = zahlungsdienst(&gp).or_else(|| zahlungsdienst(&w)) {
            if fest {
                hinweis = Some(format!(
                    "Bezahlt über {dienst}; der eigentliche Anbieter steht meist im Verwendungszweck."
                ));
            } else {
                kein_vertrag = Some(format!(
                    "Zahlungsdienst {dienst} mit wechselnden Beträgen – dahinter stecken verschiedene Einkäufe."
                ));
            }
        } else if let Some(t) = haendler.filter(|t| {
            ALLTAG
                .iter()
                .any(|a| t.kennung == *a || t.kennung.starts_with(&format!("{a}.")))
        }) && !(fest && lastschrift)
        {
            kein_vertrag = Some(format!("{} – Einkäufe, kein Vertrag.", t.art));
        } else if bank(&gp) && !fest && !vertragsgruppe {
            kein_vertrag = Some(
                "Bank mit wechselnden Beträgen (Entgelte, Zinsen, Abrechnungen) – meist kein eigener Vertrag."
                    .into(),
            );
        }
    }

    // ── Sicherheit ──
    let mut s: i64 = 35;
    if lastschrift {
        s += 20;
    }
    if f.rhythmus_aus_abstand {
        s += if f.anzahl() >= 3 { 15 } else { 10 };
    } else if f.rhythmus.is_some() {
        s += 5;
    }
    if fest {
        s += 10;
    }
    if vertragsgruppe {
        s += 15;
    }
    if !f.kategorie_pfad.is_empty() && gruppe_aus_kennung(&f.kennung).is_some() {
        s += 5;
    }
    if kein_vertrag.is_some() {
        s = s.min(20);
    }
    let sicherheit = s.clamp(0, 95) as u8;

    let name = name_aus_kategorie(f).unwrap_or_else(|| f.gegenpartei.clone());
    let betrag: Cent = f.betrag;
    Einordnung {
        gruppe,
        sicherheit,
        kein_vertrag,
        name,
        hinweis,
        rang: betrag.als_cent() * je_jahr(f) * i64::from(sicherheit),
    }
}

/// Sicherheit in Worten (keine Prozentzahl in der Liste) und Ton für die Pille.
pub fn sicherheit_text(sicherheit: u8) -> (&'static str, &'static str) {
    match sicherheit {
        80.. => ("sehr wahrscheinlich", "gut"),
        60..=79 => ("wahrscheinlich", "info"),
        _ => ("unsicher", "leise"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Rhythmus;
    use time::macros::date;

    fn fund(gegenpartei: &str, zweck: &str, cent: i64) -> Fund {
        Fund {
            art: FundArt::Vertrag,
            herkunft: format!("n:{}", name_normal(gegenpartei)),
            konto_id: 1,
            gegenpartei: gegenpartei.into(),
            zweck: zweck.into(),
            umsaetze: vec![1, 2, 3],
            betrag: Cent::new(cent),
            kleinster: Cent::new(cent),
            groesster: Cent::new(cent),
            einnahme: false,
            rhythmus: Some(Rhythmus::Monatlich),
            rhythmus_aus_abstand: true,
            erste: date!(2026 - 09 - 01),
            letzte: date!(2026 - 11 - 01),
            naechste: Some(date!(2026 - 12 - 01)),
            kategorie_id: None,
            kategorie_pfad: String::new(),
            kennung: String::new(),
            vertrag_art: VertragArt::Sonstiges,
            gehalt: false,
            glaeubiger: String::new(),
            mandat: "M-1".into(),
            iban: String::new(),
            planposten_id: None,
            gegenkonto_id: None,
            umbuchungen: 0,
            aenderung: None,
            doppelt: Vec::new(),
        }
    }

    fn schwankend(mut f: Fund, kleinster: i64) -> Fund {
        f.kleinster = Cent::new(kleinster);
        f
    }

    #[test]
    fn gruppen_aus_kategorie_haendler_und_woertern() {
        let mut miete = fund("Hausverwaltung Beispiel", "Miete 11/2026", 124_000);
        miete.kennung = "wohnen.miete".into();
        miete.kategorie_pfad = "Wohnen › Miete".into();
        let e = einordnen(&miete);
        assert_eq!(e.gruppe, Gruppe::Wohnen);
        assert_eq!(e.name, "Miete");
        assert!(e.kein_vertrag.is_none());
        assert!(e.sicherheit >= 80, "{}", e.sicherheit);

        assert_eq!(
            einordnen(&fund(
                "Wohnungsbaugesellschaft Muster mbH",
                "Nutzungsentgelt",
                98_000
            ))
            .gruppe,
            Gruppe::Wohnen
        );
        assert_eq!(
            einordnen(&fund("Muster Versicherung AG", "Beitrag Hausrat", 1_250)).gruppe,
            Gruppe::Versicherungen
        );
        assert_eq!(
            einordnen(&fund("Autobank Muster", "Darlehen 4711 Rate", 28_900)).gruppe,
            Gruppe::Kredite
        );
        // Händlerwissen: Streamingdienst ohne Kategorie.
        assert_eq!(
            einordnen(&fund("NETFLIX.COM", "Lastschrift", 1_399)).gruppe,
            Gruppe::Abos
        );
        let unbekannt = einordnen(&fund("Muster Service GmbH", "Lastschrift", 2_000));
        assert_eq!(unbekannt.gruppe, Gruppe::Sonstiges);
        assert_eq!(unbekannt.name, "Muster Service GmbH");
    }

    #[test]
    fn offensichtlich_kein_vertrag_wird_mit_grund_ausgeblendet() {
        // Supermarkt und Tankstelle – auch mit gleichem Betrag, solange keine Lastschrift.
        let mut rewe = schwankend(fund("REWE Markt GmbH", "Kartenzahlung", 6_312), 4_800);
        rewe.mandat.clear();
        let e = einordnen(&rewe);
        assert_eq!(
            e.kein_vertrag.as_deref(),
            Some("Supermarkt – Einkäufe, kein Vertrag.")
        );
        let mut tanken = fund("ARAL STATION 4711", "Kartenzahlung girocard", 6_000);
        tanken.mandat.clear();
        assert!(
            einordnen(&tanken)
                .kein_vertrag
                .unwrap()
                .starts_with("Tankstelle")
        );
        // Zahlungsdienst: wechselnd → kein Vertrag, fest → bleibt mit Hinweis.
        let paypal = schwankend(
            fund(
                "PayPal Europe S.a.r.l. et Cie S.C.A",
                "1234567 PP.1234.PP Ihr Einkauf",
                4_599,
            ),
            1_299,
        );
        assert!(
            einordnen(&paypal)
                .kein_vertrag
                .unwrap()
                .contains("Zahlungsdienst PayPal")
        );
        let paypal_fest = fund(
            "PayPal Europe S.a.r.l. et Cie S.C.A",
            "Musikdienst Beispiel",
            1_099,
        );
        let e = einordnen(&paypal_fest);
        assert!(e.kein_vertrag.is_none());
        assert!(e.hinweis.unwrap().contains("über PayPal"));
        // Kreditkarten-Abrechnung ist kein Kredit und kein Vertrag; die Jahresgebühr schon.
        let karte = schwankend(
            fund(
                "Kartenbank Muster",
                "Kreditkartenabrechnung 10/2026",
                40_218,
            ),
            31_822,
        );
        let e = einordnen(&karte);
        assert!(e.kein_vertrag.unwrap().contains("Kreditkarte"));
        assert_ne!(e.gruppe, Gruppe::Kredite);
        assert!(
            einordnen(&fund(
                "Kartenbank Muster",
                "Jahresgebühr Kreditkarte",
                2_900
            ))
            .kein_vertrag
            .is_none()
        );
        // Bank mit wechselnden Beträgen; mit Darlehen bleibt es ein Kredit.
        let bank = schwankend(fund("Beispielbank eG", "Abrechnung Entgelte", 1_190), 690);
        assert!(einordnen(&bank).kein_vertrag.unwrap().starts_with("Bank"));
        let kredit = schwankend(fund("Beispielbank eG", "Darlehen 4711", 31_000), 30_400);
        let e = einordnen(&kredit);
        assert!(e.kein_vertrag.is_none());
        assert_eq!(e.gruppe, Gruppe::Kredite);
        // Bargeld.
        assert!(
            einordnen(&fund("Geldautomat", "Bargeldauszahlung", 20_000))
                .kein_vertrag
                .is_some()
        );
    }

    #[test]
    fn rang_nach_betrag_mal_haeufigkeit_und_sicherheit() {
        let miete = fund("Hausverwaltung Beispiel", "Miete", 124_000);
        let mut jahr = fund("Muster Versicherung AG", "Jahresbeitrag", 30_000);
        jahr.rhythmus = Some(Rhythmus::Jaehrlich);
        let abo = fund("Musikdienst Beispiel", "Abo", 999);
        let a = einordnen(&miete);
        let b = einordnen(&jahr);
        let c = einordnen(&abo);
        assert!(a.rang > b.rang && b.rang > c.rang);
        // Gleicher Betrag, aber unsicher (keine Lastschrift, kein Rhythmus aus Abständen): weiter hinten.
        let mut unsicher = fund("Muster Service GmbH", "Rechnung", 124_000);
        unsicher.mandat.clear();
        unsicher.rhythmus_aus_abstand = false;
        assert!(einordnen(&unsicher).rang < a.rang);
        assert_eq!(sicherheit_text(85), ("sehr wahrscheinlich", "gut"));
        assert_eq!(sicherheit_text(60).0, "wahrscheinlich");
        assert_eq!(sicherheit_text(40).0, "unsicher");
    }

    #[test]
    fn mieterhoehung_gilt_als_fester_betrag() {
        let mut f = schwankend(fund("Hausverwaltung Beispiel", "Miete", 124_000), 112_000);
        assert!(!fester_betrag(&f));
        f.aenderung = Some((Cent::new(112_000), date!(2026 - 10 - 01)));
        assert!(fester_betrag(&f));
    }
}
