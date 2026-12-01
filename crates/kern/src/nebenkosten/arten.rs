//! Kostenarten einer Nebenkostenabrechnung – als Daten mit Quelle (keine Tabelle in der Oberfläche).
//!
//! Umlagefähig sind nur die Betriebskosten aus § 2 der Betriebskostenverordnung (BetrKV), und nur,
//! wenn der Mietvertrag ihre Umlage vorsieht. Nicht umlagefähig sind Verwaltung, Instandhaltung
//! und Instandsetzung (§ 1 Abs. 2 BetrKV) und alles, was dazu zählt. Kabel-TV über das Breitbandnetz
//! ist seit dem 01.07.2024 nicht mehr umlagefähig (Telekommunikationsmodernisierungsgesetz,
//! Übergang nach § 230 Abs. 4 TKG bis 30.06.2024).
//!
//! Das Programm erkennt die Art an Stichwörtern der Postenbezeichnung. Unbekanntes bleibt leer
//! (Rückfrage im Seitenpanel oder optional die KI-Aktion „Nebenkostenabrechnung bewerten“).

use crate::datum::Tag;
use crate::suche::normalisieren;
use time::macros::date;

/// Ab diesem Tag ist Kabel-TV über das Breitbandnetz nicht mehr umlagefähig.
pub const KABEL_TV_NICHT_MEHR_AB: Tag = date!(2024 - 07 - 01);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Umlage {
    /// Betriebskosten nach § 2 BetrKV.
    Ja,
    /// Keine Betriebskosten – gehört nicht in die Abrechnung.
    Nein,
    /// Kabel-TV: bis 30.06.2024 umlagefähig, danach nicht mehr (anteilig nach Tagen).
    BisKabelStichtag,
}

#[derive(Clone, Copy, Debug)]
pub struct Art {
    pub kennung: &'static str,
    pub titel: &'static str,
    pub umlage: Umlage,
    /// Kurzer Grund in Klartext.
    pub grund: &'static str,
    pub quelle: &'static str,
    /// Stichwörter (normalisiert: klein, ä → ae, ß → ss). Die Reihenfolge der Arten entscheidet.
    pub stichwoerter: &'static [&'static str],
    /// Schlüssel des Vergleichswerts in der Einstellung `nebenkosten.vergleichswerte`.
    pub vergleich: Option<&'static str>,
}

const BETRKV_2: &str = "§ 2 Betriebskostenverordnung (BetrKV)";

/// Alle bekannten Arten. Reihenfolge = Vorrang beim Erkennen (Nicht-Umlagefähiges zuerst, damit
/// „Reparatur Aufzug“ als Instandsetzung und „Leitungswasserversicherung“ als Versicherung gilt).
pub const ARTEN: &[Art] = &[
    Art {
        kennung: "verwaltung",
        titel: "Verwaltungskosten",
        umlage: Umlage::Nein,
        grund: "Verwaltungskosten sind keine Betriebskosten.",
        quelle: "§ 1 Abs. 2 Nr. 1 BetrKV",
        stichwoerter: &["verwaltung", "porto", "buerokosten"],
        vergleich: None,
    },
    Art {
        kennung: "ruecklage",
        titel: "Instandhaltungsrücklage",
        umlage: Umlage::Nein,
        grund: "Eine Rücklage ist Vorsorge für Instandhaltung, keine Betriebskosten.",
        quelle: "§ 1 Abs. 2 Nr. 2 BetrKV",
        stichwoerter: &["ruecklage"],
        vergleich: None,
    },
    Art {
        kennung: "leerstand",
        titel: "Kosten für Leerstand",
        umlage: Umlage::Nein,
        grund: "Die Kosten leerstehender Wohnungen trägt der Vermieter; sie dürfen nicht auf die übrigen Mieter verteilt werden.",
        quelle: "Leerstandsrisiko des Vermieters (Rechtsprechung des Bundesgerichtshofs)",
        stichwoerter: &["leerstand"],
        vergleich: None,
    },
    Art {
        kennung: "bankgebuehren",
        titel: "Bank- und Kontogebühren",
        umlage: Umlage::Nein,
        grund: "Kontoführung und Bankgebühren gehören zu den Verwaltungskosten.",
        quelle: "§ 1 Abs. 2 Nr. 1 BetrKV",
        stichwoerter: &[
            "kontofuehrung",
            "bankgebuehr",
            "bankspesen",
            "kontogebuehr",
            "geldverkehr",
        ],
        vergleich: None,
    },
    Art {
        kennung: "instandhaltung",
        titel: "Instandhaltung und Reparaturen",
        umlage: Umlage::Nein,
        grund: "Instandhaltung und Instandsetzung (Reparaturen) sind keine Betriebskosten.",
        quelle: "§ 1 Abs. 2 Nr. 2 BetrKV",
        stichwoerter: &[
            "instandhaltung",
            "instandsetzung",
            "reparatur",
            "erneuerung",
            "austausch",
        ],
        vergleich: None,
    },
    Art {
        kennung: "kabel_tv",
        titel: "Kabel-TV und Breitbandanschluss",
        umlage: Umlage::BisKabelStichtag,
        grund: "Kabel-TV über das Breitbandnetz ist seit dem 01.07.2024 nicht mehr umlagefähig. Ausnahme: ein Bereitstellungsentgelt für einen neuen Glasfaseranschluss unter engen Bedingungen.",
        quelle: "§ 2 Nr. 15 BetrKV in der Fassung des Telekommunikationsmodernisierungsgesetzes; Übergang bis 30.06.2024 nach § 230 Abs. 4 TKG",
        stichwoerter: &["kabel", "breitband"],
        vergleich: Some("antenne"),
    },
    Art {
        kennung: "antenne",
        titel: "Gemeinschaftsantenne",
        umlage: Umlage::Ja,
        grund: "Betrieb einer Gemeinschaftsantenne.",
        quelle: "§ 2 Nr. 15 BetrKV",
        stichwoerter: &["antenne"],
        vergleich: Some("antenne"),
    },
    Art {
        kennung: "versicherung",
        titel: "Sach- und Haftpflichtversicherung",
        umlage: Umlage::Ja,
        grund: "Gebäude- und Haftpflichtversicherungen des Hauses.",
        quelle: "§ 2 Nr. 13 BetrKV",
        stichwoerter: &["versicherung"],
        vergleich: Some("versicherung"),
    },
    Art {
        kennung: "heizung",
        titel: "Heizung und Warmwasser",
        umlage: Umlage::Ja,
        grund: "Heizung und Warmwasser (meist eigene Heizkostenabrechnung).",
        quelle: "§ 2 Nr. 4 bis 6 BetrKV",
        stichwoerter: &["heiz", "warmwasser", "fernwaerme", "brennstoff"],
        vergleich: Some("heizung"),
    },
    Art {
        kennung: "wasser",
        titel: "Wasser und Abwasser",
        umlage: Umlage::Ja,
        grund: "Wasserversorgung und Entwässerung.",
        quelle: "§ 2 Nr. 2 und 3 BetrKV",
        stichwoerter: &["wasser", "entwaesserung", "kanal"],
        vergleich: Some("wasser"),
    },
    Art {
        kennung: "grundsteuer",
        titel: "Grundsteuer",
        umlage: Umlage::Ja,
        grund: "Laufende öffentliche Lasten des Grundstücks.",
        quelle: "§ 2 Nr. 1 BetrKV",
        stichwoerter: &["grundsteuer", "grundbesitzabgabe"],
        vergleich: Some("grundsteuer"),
    },
    Art {
        kennung: "aufzug",
        titel: "Aufzug",
        umlage: Umlage::Ja,
        grund: "Betrieb des Aufzugs (ohne Reparaturen).",
        quelle: "§ 2 Nr. 7 BetrKV",
        stichwoerter: &["aufzug", "fahrstuhl", "lift"],
        vergleich: Some("aufzug"),
    },
    Art {
        kennung: "strassenreinigung",
        titel: "Straßenreinigung und Winterdienst",
        umlage: Umlage::Ja,
        grund: "Straßenreinigung.",
        quelle: "§ 2 Nr. 8 BetrKV",
        stichwoerter: &["strassenreinigung", "winterdienst", "schneeraeum"],
        vergleich: Some("strassenreinigung"),
    },
    Art {
        kennung: "muell",
        titel: "Müllbeseitigung",
        umlage: Umlage::Ja,
        grund: "Müllbeseitigung.",
        quelle: "§ 2 Nr. 8 BetrKV",
        stichwoerter: &["muell", "abfall"],
        vergleich: Some("muell"),
    },
    Art {
        kennung: "gebaeudereinigung",
        titel: "Gebäudereinigung",
        umlage: Umlage::Ja,
        grund: "Gebäudereinigung und Ungezieferbekämpfung.",
        quelle: "§ 2 Nr. 9 BetrKV",
        stichwoerter: &["reinigung", "ungeziefer"],
        vergleich: Some("gebaeudereinigung"),
    },
    Art {
        kennung: "gartenpflege",
        titel: "Gartenpflege",
        umlage: Umlage::Ja,
        grund: "Gartenpflege.",
        quelle: "§ 2 Nr. 10 BetrKV",
        stichwoerter: &["garten", "gruenanlage"],
        vergleich: Some("gartenpflege"),
    },
    Art {
        kennung: "beleuchtung",
        titel: "Beleuchtung (Allgemeinstrom)",
        umlage: Umlage::Ja,
        grund: "Strom für gemeinsam genutzte Flächen.",
        quelle: "§ 2 Nr. 11 BetrKV",
        stichwoerter: &["beleuchtung", "allgemeinstrom", "hausstrom"],
        vergleich: Some("beleuchtung"),
    },
    Art {
        kennung: "schornstein",
        titel: "Schornsteinreinigung",
        umlage: Umlage::Ja,
        grund: "Schornsteinreinigung.",
        quelle: "§ 2 Nr. 12 BetrKV",
        stichwoerter: &["schornstein", "kaminkehr"],
        vergleich: Some("schornstein"),
    },
    Art {
        kennung: "hauswart",
        titel: "Hauswart",
        umlage: Umlage::Ja,
        grund: "Hauswart – aber ohne Anteile für Verwaltung und Reparaturen.",
        quelle: "§ 2 Nr. 14 BetrKV",
        stichwoerter: &["hauswart", "hausmeister"],
        vergleich: Some("hauswart"),
    },
    Art {
        kennung: "waschraum",
        titel: "Einrichtungen für die Wäschepflege",
        umlage: Umlage::Ja,
        grund: "Gemeinschaftliche Waschmaschinen und Trockner.",
        quelle: "§ 2 Nr. 16 BetrKV",
        stichwoerter: &["waesche", "waschkueche", "waschmaschine"],
        vergleich: None,
    },
    Art {
        kennung: "sonstige",
        titel: "Sonstige Betriebskosten",
        umlage: Umlage::Ja,
        grund: "Nur umlagefähig, wenn der Mietvertrag sie einzeln benennt.",
        quelle: "§ 2 Nr. 17 BetrKV",
        stichwoerter: &["sonstige"],
        vergleich: Some("sonstige"),
    },
];

pub fn art(kennung: &str) -> Option<&'static Art> {
    ARTEN.iter().find(|a| a.kennung == kennung)
}

/// Erkennt die Art an der Bezeichnung des Postens. `None` = unbekannt.
pub fn erkennen(bezeichnung: &str) -> Option<&'static Art> {
    let n = normalisieren(bezeichnung);
    ARTEN
        .iter()
        .find(|a| a.stichwoerter.iter().any(|w| n.contains(w)))
}

/// Allgemeine Quelle für umlagefähige Betriebskosten (für Texte).
pub fn quelle_umlagefaehig() -> &'static str {
    BETRKV_2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arten_werden_erkannt_mit_vorrang() {
        let k = |t: &str| erkennen(t).map(|a| a.kennung);
        assert_eq!(k("Verwaltungskosten"), Some("verwaltung"));
        assert_eq!(k("Reparatur Aufzug"), Some("instandhaltung"));
        assert_eq!(k("Wartung Aufzug"), Some("aufzug"));
        assert_eq!(k("Leitungswasserversicherung"), Some("versicherung"));
        assert_eq!(k("Kabelanschluss (TV)"), Some("kabel_tv"));
        assert_eq!(k("Gemeinschaftsantenne"), Some("antenne"));
        assert_eq!(k("Müllabfuhr"), Some("muell"));
        assert_eq!(k("Treppenhausreinigung"), Some("gebaeudereinigung"));
        assert_eq!(k("Kontoführungsgebühren"), Some("bankgebuehren"));
        assert_eq!(k("Frischwasser und Abwasser"), Some("wasser"));
        assert_eq!(k("Heizkosten laut Heizkostenabrechnung"), Some("heizung"));
        assert_eq!(k("Dachrinnenwartung"), None);
    }
}
