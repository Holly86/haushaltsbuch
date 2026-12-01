//! Arten steuerlicher Fälle mit ihrer Stelle in der Steuererklärung – als Daten im Kern.
//! Die Oberfläche zeigt nur die Texte. Formular und Position sind Klartext für WISO; das
//! Programm entscheidet nicht, was das Finanzamt anerkennt (Teil J: keine Steuerberatung).

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Art {
    /// Feste Kennung, gespeichert in `steuer_fall.art`.
    pub kennung: &'static str,
    /// Name in Listen, z. B. „Handwerkerleistungen“.
    pub name: &'static str,
    /// Formular in WISO, z. B. „Anlage Haushaltsnahe Aufwendungen“.
    pub formular: &'static str,
    /// Stelle im Formular in Worten.
    pub position: &'static str,
    /// Nur ein Teil der Rechnung zählt (Arbeitskosten); ohne ihn wird nichts gezählt.
    pub nur_arbeitskosten: bool,
    /// Gilt erst mit einer Bescheinigung des Ausstellers (Versicherung, Spende).
    pub bescheinigung: bool,
    /// Kategorien (Kennungen), deren Buchungen „Vielleicht steuerlich?“ vorgeschlagen werden.
    /// Eine Hauptkategorie schließt ihre Unterkategorien ein.
    pub kategorien: &'static [&'static str],
    /// Kurze Erklärung im Seitenpanel.
    pub hinweis: &'static str,
}

pub const ARTEN: &[Art] = &[
    Art {
        kennung: "handwerker",
        name: "Handwerkerleistungen",
        formular: "Anlage Haushaltsnahe Aufwendungen",
        position: "Handwerkerleistungen (nur Arbeitskosten)",
        nur_arbeitskosten: true,
        bescheinigung: false,
        kategorien: &["wohnen.reparatur"],
        hinweis: "Es zählen nur Arbeits-, Fahrt- und Maschinenkosten laut Rechnung, kein Material. Bezahlt per Überweisung.",
    },
    Art {
        kennung: "haushaltsnah",
        name: "Haushaltsnahe Dienstleistungen",
        formular: "Anlage Haushaltsnahe Aufwendungen",
        position: "Haushaltsnahe Dienstleistungen (nur Arbeitskosten)",
        nur_arbeitskosten: true,
        bescheinigung: false,
        kategorien: &[],
        hinweis: "Zum Beispiel Reinigung, Gartenpflege, Winterdienst. Es zählen nur die Arbeitskosten laut Rechnung.",
    },
    Art {
        kennung: "spende",
        name: "Spenden und Mitgliedsbeiträge",
        formular: "Anlage Sonderausgaben",
        position: "Zuwendungen (Spenden und Mitgliedsbeiträge)",
        nur_arbeitskosten: false,
        bescheinigung: true,
        kategorien: &["sonstiges.spenden"],
        hinweis: "Beleg ist die Zuwendungsbestätigung; bei kleinen Spenden genügt oft der Kontoauszug (Grenze in den Einstellungen).",
    },
    Art {
        kennung: "kinderbetreuung",
        name: "Kinderbetreuung",
        formular: "Anlage Kind",
        position: "Kinderbetreuungskosten",
        nur_arbeitskosten: false,
        bescheinigung: false,
        kategorien: &["kinder.kita_schule"],
        hinweis: "Kita, Tagesmutter, Hort. Ohne Essensgeld; per Überweisung bezahlt.",
    },
    Art {
        kennung: "arbeitsmittel",
        name: "Arbeitsmittel",
        formular: "Anlage N",
        position: "Werbungskosten · Arbeitsmittel",
        nur_arbeitskosten: false,
        bescheinigung: false,
        kategorien: &[],
        hinweis: "Dinge, die überwiegend für den Beruf genutzt werden, zum Beispiel Fachbücher oder Werkzeug.",
    },
    Art {
        kennung: "fahrt",
        name: "Fahrt- und Reisekosten",
        formular: "Anlage N",
        position: "Werbungskosten · Reisekosten",
        nur_arbeitskosten: false,
        bescheinigung: false,
        kategorien: &[],
        hinweis: "Beruflich veranlasste Fahrten und Reisen, die der Arbeitgeber nicht erstattet hat.",
    },
    Art {
        kennung: "versicherung",
        name: "Versicherungen",
        formular: "Anlage Vorsorgeaufwand",
        position: "Versicherungsbeiträge laut Bescheinigung",
        nur_arbeitskosten: false,
        bescheinigung: true,
        kategorien: &[],
        hinweis: "Beträge aus der Beitragsbescheinigung der Versicherung übernehmen; sie kommt meist Anfang des Folgejahres.",
    },
    Art {
        kennung: "krankheit",
        name: "Krankheitskosten",
        formular: "Anlage Außergewöhnliche Belastungen",
        position: "Krankheitskosten (selbst getragen)",
        nur_arbeitskosten: false,
        bescheinigung: false,
        kategorien: &["gesundheit.arzt", "gesundheit.apotheke"],
        hinweis: "Selbst bezahlte Kosten für Behandlung und verordnete Arznei, abzüglich Erstattungen.",
    },
    Art {
        kennung: "erstattung",
        name: "Erstattungen",
        formular: "Anlage Vorsorgeaufwand",
        position: "Erstattete Beiträge und Kosten",
        nur_arbeitskosten: false,
        bescheinigung: true,
        kategorien: &["erstattung.krankenkasse", "erstattung.versicherung"],
        hinweis: "Was Krankenkasse oder Versicherung zurückgezahlt hat. Mindert die Aufwendungen; in WISO an der passenden Stelle eintragen.",
    },
    Art {
        kennung: "sonstiges",
        name: "Sonstiges",
        formular: "Zuordnung in WISO offen",
        position: "Sonstiges (in WISO zuordnen)",
        nur_arbeitskosten: false,
        bescheinigung: false,
        kategorien: &[],
        hinweis: "Für alles andere. Die passende Stelle in WISO bitte selbst wählen.",
    },
];

/// Die Art zu einer Kennung; Unbekanntes gilt als „Sonstiges“.
pub fn art(kennung: &str) -> &'static Art {
    ARTEN
        .iter()
        .find(|a| a.kennung == kennung)
        .unwrap_or(&ARTEN[ARTEN.len() - 1])
}

/// Erstattungen sind Geld, das hereinkommt; alle anderen Arten sind Ausgaben.
pub fn ist_eingang(kennung: &str) -> bool {
    kennung == "erstattung"
}

pub fn gibt_es(kennung: &str) -> bool {
    ARTEN.iter().any(|a| a.kennung == kennung)
}

/// Welche Art passt zu einer Kategorie (Kennung wie „wohnen.reparatur“)?
pub fn zur_kategorie(kennung: &str) -> Option<&'static Art> {
    ARTEN.iter().find(|a| {
        a.kategorien
            .iter()
            .any(|k| kennung == *k || kennung.starts_with(&format!("{k}.")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kennungen_eindeutig_und_sonstiges_zuletzt() {
        let mut k: Vec<_> = ARTEN.iter().map(|a| a.kennung).collect();
        assert_eq!(*k.last().unwrap(), "sonstiges");
        k.sort();
        k.dedup();
        assert_eq!(k.len(), ARTEN.len());
        assert_eq!(art("gibtsnicht").kennung, "sonstiges");
    }

    #[test]
    fn kategorie_findet_art() {
        assert_eq!(
            zur_kategorie("wohnen.reparatur").unwrap().kennung,
            "handwerker"
        );
        assert_eq!(
            zur_kategorie("sonstiges.spenden").unwrap().kennung,
            "spende"
        );
        assert!(zur_kategorie("wohnen").is_none());
        assert!(zur_kategorie("lebensmittel.supermarkt").is_none());
    }
}
