//! Wo steht welche Einstellung? Jede Einstellung hat genau einen Ort.
//!
//! Was einen eigenen Bereich mit eigener Eingabe hat (KI, Paperless, Bankzugang, Sicherung,
//! Kategorien, Nebenkosten), bleibt dort. Alle übrigen stehen unter System › Berechnung,
//! gruppiert nach Bereich. Festgelegt wird das hier – nicht in der Oberfläche.
//!
//! V6 (Oberfläche nach KITTEN): Die Texte nennen den Weg in der Seitenleiste (Gruppe › Seite ›
//! Abschnitt). Die Sprungziele behalten ihre Kennungen; alte Kennungen wie `paperless`, `ordner`
//! oder `bank` leitet die Oberfläche zum richtigen Teil weiter und klappt den Abschnitt auf.
//!
//! Neue Einstellungen: Präfix (oder ganzen Schlüssel) in [`ORTE`] eintragen. Der Test
//! `jede_einstellung_hat_genau_einen_ort` schlägt sonst fehl.

use serde::Serialize;

/// Gruppen auf Einstellungen › Berechnung, in dieser Reihenfolge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Gruppe {
    PlanUndVorschau,
    Monatsabschluss,
    VertraegeUndWaechter,
    BesitzUndEnergie,
    SteuernUndBetriebe,
    Bankabruf,
    Eingang,
    /// Nur für Einstellungen, die noch in keiner Liste stehen (sollte nicht vorkommen).
    Weitere,
}

impl Gruppe {
    pub const ALLE: [Gruppe; 8] = [
        Gruppe::PlanUndVorschau,
        Gruppe::Monatsabschluss,
        Gruppe::VertraegeUndWaechter,
        Gruppe::BesitzUndEnergie,
        Gruppe::SteuernUndBetriebe,
        Gruppe::Bankabruf,
        Gruppe::Eingang,
        Gruppe::Weitere,
    ];

    pub fn titel(self) -> &'static str {
        match self {
            Gruppe::PlanUndVorschau => "Plan und Vorschau",
            Gruppe::Monatsabschluss => "Monatsabschluss",
            Gruppe::VertraegeUndWaechter => "Verträge und Wächter",
            Gruppe::BesitzUndEnergie => "Besitz und Energie",
            Gruppe::SteuernUndBetriebe => "Steuern und Betriebe",
            Gruppe::Bankabruf => "Bankabruf",
            Gruppe::Eingang => "Eingang und Kontoauszüge",
            Gruppe::Weitere => "Weitere",
        }
    }

    pub fn kennung(self) -> &'static str {
        match self {
            Gruppe::PlanUndVorschau => "plan",
            Gruppe::Monatsabschluss => "abschluss",
            Gruppe::VertraegeUndWaechter => "vertraege",
            Gruppe::BesitzUndEnergie => "besitz",
            Gruppe::SteuernUndBetriebe => "steuern",
            Gruppe::Bankabruf => "bankabruf",
            Gruppe::Eingang => "eingang",
            Gruppe::Weitere => "weitere",
        }
    }
}

/// Der eine Ort einer Einstellung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ort {
    /// Einstellungen › Berechnung, in dieser Gruppe.
    Berechnung(Gruppe),
    /// Einstellungen › Haushalt.
    Haushalt,
    /// Einstellungen › Kategorien und Regeln (Karte „Automatik“).
    KategorienUndRegeln,
    /// System › Konten und Banken › Bankzugang im Konto (PSD2-Dienst).
    Bankzugang,
    /// System › Anbindungen › Bank: Grundeinstellung für alle Konten (FinTS-Produktnummer).
    Bank,
    /// Einstellungen › Daten und Sicherung.
    DatenUndSicherung,
    /// System › KI und Automatik (Schwellen, Schwärzen, Protokoll).
    Ki,
    /// System › Anbindungen › KI (Anbieter, Schlüssel, Wartezeit, Budget). Gleiche Kennung wie
    /// [`Ort::Ki`], damit „an ihrem Ort ändern“ für beide dieselben Prüfungen der KI nimmt.
    KiAnbindung,
    /// System › Anbindungen › Paperless.
    Paperless,
    /// System › Anbindungen › Ordner (U3: beobachteter Ordner).
    Ordner,
    /// Besitz › Nebenkosten.
    Nebenkosten,
}

/// Präfix (mit Punkt) oder ganzer Schlüssel → Ort. Es gilt der längste passende Eintrag.
pub const ORTE: &[(&str, Ort)] = &[
    // Eigene Bereiche
    ("sicherheit.", Ort::DatenUndSicherung),
    ("sicherung.", Ort::DatenUndSicherung),
    ("notfall.", Ort::DatenUndSicherung),
    ("ki.", Ort::Ki),
    ("ki.aktiv", Ort::KiAnbindung),
    ("ki.adresse", Ort::KiAnbindung),
    ("ki.modell", Ort::KiAnbindung),
    ("ki.schluessel", Ort::KiAnbindung),
    ("ki.zeitlimit_sekunden", Ort::KiAnbindung),
    ("ki.monatsbudget_cent", Ort::KiAnbindung),
    ("ki.preis_eingabe_cent_je_million", Ort::KiAnbindung),
    ("ki.preis_ausgabe_cent_je_million", Ort::KiAnbindung),
    ("paperless.", Ort::Paperless),
    ("ordner.", Ort::Ordner),
    ("psd2.", Ort::Bankzugang),
    ("fints.produktnummer", Ort::Bank),
    ("kategorien.", Ort::KategorienUndRegeln),
    ("nebenkosten.", Ort::Nebenkosten),
    ("kalender.bundesland", Ort::Haushalt),
    // Einstellungen › Berechnung
    ("rechnen.", Ort::Berechnung(Gruppe::PlanUndVorschau)),
    ("plan.", Ort::Berechnung(Gruppe::PlanUndVorschau)),
    ("kurse.", Ort::Berechnung(Gruppe::PlanUndVorschau)),
    ("abschluss.", Ort::Berechnung(Gruppe::Monatsabschluss)),
    ("vertraege.", Ort::Berechnung(Gruppe::VertraegeUndWaechter)),
    ("waechter.", Ort::Berechnung(Gruppe::VertraegeUndWaechter)),
    ("markt.", Ort::Berechnung(Gruppe::VertraegeUndWaechter)),
    ("massnahmen.", Ort::Berechnung(Gruppe::VertraegeUndWaechter)),
    ("besitz.", Ort::Berechnung(Gruppe::BesitzUndEnergie)),
    // Schritt 6 · R3: Vorschläge aus Buchungen – je Art bei ihrem Bereich
    (
        "vorschlaege.",
        Ort::Berechnung(Gruppe::VertraegeUndWaechter),
    ),
    (
        "vorschlaege.planposten",
        Ort::Berechnung(Gruppe::PlanUndVorschau),
    ),
    (
        "vorschlaege.besitz",
        Ort::Berechnung(Gruppe::BesitzUndEnergie),
    ),
    (
        "vorschlaege.besitz_ab_cent",
        Ort::Berechnung(Gruppe::BesitzUndEnergie),
    ),
    ("energie.", Ort::Berechnung(Gruppe::BesitzUndEnergie)),
    ("steuermappe.", Ort::Berechnung(Gruppe::SteuernUndBetriebe)),
    ("betrieb.", Ort::Berechnung(Gruppe::SteuernUndBetriebe)),
    ("fints.", Ort::Berechnung(Gruppe::Bankabruf)),
    ("import.", Ort::Berechnung(Gruppe::Eingang)),
    ("aufgaben.", Ort::Berechnung(Gruppe::Eingang)),
];

/// Der passende Eintrag aus [`ORTE`] (längster Präfix), falls es einen gibt.
pub fn eintrag(schluessel: &str) -> Option<(&'static str, Ort)> {
    ORTE.iter()
        .filter(|(praefix, _)| {
            if praefix.ends_with('.') {
                schluessel.starts_with(praefix)
            } else {
                schluessel == *praefix
            }
        })
        .max_by_key(|(praefix, _)| praefix.len())
        .copied()
}

/// Der Ort einer Einstellung. Steht sie in keiner Liste, erscheint sie unter Berechnung › Weitere,
/// damit nichts verloren geht.
pub fn ort(schluessel: &str) -> Ort {
    eintrag(schluessel)
        .map(|(_, ort)| ort)
        .unwrap_or(Ort::Berechnung(Gruppe::Weitere))
}

impl Ort {
    /// Klartext mit Weg in der Seitenleiste, z. B. „System › Anbindungen › Paperless“.
    pub fn text(self) -> String {
        match self {
            Ort::Berechnung(g) => format!("System › Berechnung › {}", g.titel()),
            Ort::Haushalt => "System › Haushalt".into(),
            Ort::KategorienUndRegeln => "System › Kategorien und Regeln".into(),
            Ort::Bankzugang => "System › Konten und Banken › Bankzugang im Konto".into(),
            Ort::Bank => "System › Anbindungen › Bank".into(),
            Ort::DatenUndSicherung => "System › Daten und Sicherung".into(),
            Ort::Ki => "System › KI und Automatik".into(),
            Ort::KiAnbindung => "System › Anbindungen › KI".into(),
            Ort::Paperless => "System › Anbindungen › Paperless".into(),
            Ort::Ordner => "System › Anbindungen › Ordner".into(),
            Ort::Nebenkosten => "Besitz › Nebenkosten".into(),
        }
    }

    /// Sprungziel: Seite und Reiter (klein mit Bindestrichen, wie in der Adresse).
    pub fn sprung(self) -> (&'static str, Option<&'static str>) {
        match self {
            Ort::Berechnung(_) => ("einstellungen", Some("berechnung")),
            Ort::Haushalt => ("einstellungen", Some("haushalt")),
            Ort::KategorienUndRegeln => ("einstellungen", Some("kategorien-und-regeln")),
            Ort::Bankzugang => ("einstellungen", Some("konten-und-banken")),
            Ort::Bank => ("ki", Some("bank")),
            Ort::DatenUndSicherung => ("einstellungen", Some("daten-und-sicherung")),
            Ort::Ki => ("ki", Some("automatik-und-datenschutz")),
            Ort::KiAnbindung => ("ki", Some("anbindungen")),
            Ort::Paperless => ("ki", Some("paperless")),
            Ort::Ordner => ("ki", Some("ordner")),
            Ort::Nebenkosten => ("besitz", Some("nebenkosten")),
        }
    }

    /// Schritt 5 · U4: Kennung des Orts für die Befehle „an ihrem Ort ändern“
    /// (`seite::am_ort…`). Berechnung steht für alle Gruppen.
    pub fn kennung(self) -> &'static str {
        match self {
            Ort::Berechnung(_) => "berechnung",
            Ort::Haushalt => "haushalt",
            Ort::KategorienUndRegeln => "kategorien-und-regeln",
            Ort::Bankzugang => "bankzugang",
            Ort::Bank => "bank",
            Ort::DatenUndSicherung => "daten-und-sicherung",
            Ort::Ki | Ort::KiAnbindung => "ki",
            Ort::Paperless => "paperless",
            Ort::Ordner => "ordner",
            Ort::Nebenkosten => "nebenkosten",
        }
    }

    /// Passt die Einstellung zu dieser Kennung eines Orts?
    pub fn hat_kennung(self, kennung: &str) -> bool {
        self.kennung() == kennung
    }

    /// Wird die Einstellung auf der Seite Einstellungen (Reiter Berechnung oder Haushalt) eingegeben?
    pub fn auf_einstellungsseite(self) -> bool {
        matches!(self, Ort::Berechnung(_) | Ort::Haushalt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::einstellungen::DEFINITIONEN;
    use std::collections::HashSet;

    #[test]
    fn jede_einstellung_hat_genau_einen_ort() {
        let mut praefixe = HashSet::new();
        for (praefix, _) in ORTE {
            assert!(
                praefixe.insert(*praefix),
                "„{praefix}“ steht doppelt in ORTE"
            );
        }
        for d in DEFINITIONEN {
            let Some((praefix, ort)) = eintrag(d.schluessel) else {
                panic!(
                    "Einstellung „{}“ hat keinen Ort: bitte in einstellungen/orte.rs (ORTE) eintragen.",
                    d.schluessel
                );
            };
            // Genau ein längster Eintrag: kein zweiter gleich langer, der auch passt.
            let gleich_lang = ORTE
                .iter()
                .filter(|(p, _)| p.len() == praefix.len() && eintrag_passt(p, d.schluessel))
                .count();
            assert_eq!(gleich_lang, 1, "{} passt zu mehreren Orten", d.schluessel);
            assert_ne!(ort, Ort::Berechnung(Gruppe::Weitere));
        }
    }

    fn eintrag_passt(praefix: &str, schluessel: &str) -> bool {
        if praefix.ends_with('.') {
            schluessel.starts_with(praefix)
        } else {
            schluessel == praefix
        }
    }

    #[test]
    fn beispiele_fuer_orte() {
        assert_eq!(ort("ki.modell"), Ort::KiAnbindung);
        assert_eq!(ort("ki.voreinstellung"), Ort::Ki);
        assert_eq!(ort("paperless.adresse"), Ort::Paperless);
        assert_eq!(ort("fints.produktnummer"), Ort::Bank);
        assert_eq!(
            ort("fints.ueberlappung_tage"),
            Ort::Berechnung(Gruppe::Bankabruf)
        );
        assert_eq!(ort("psd2.gueltigkeit_tage"), Ort::Bankzugang);
        assert_eq!(ort("sicherung.ziel"), Ort::DatenUndSicherung);
        assert_eq!(ort("kalender.bundesland"), Ort::Haushalt);
        assert_eq!(
            ort("plan.knapp_unter_cent"),
            Ort::Berechnung(Gruppe::PlanUndVorschau)
        );
        assert_eq!(ort("gibt.es.nicht"), Ort::Berechnung(Gruppe::Weitere));
        assert_eq!(Ort::Paperless.text(), "System › Anbindungen › Paperless");
        assert_eq!(Ort::Paperless.sprung(), ("ki", Some("paperless")));
        assert_eq!(Ort::Bank.sprung(), ("ki", Some("bank")));
    }
}
