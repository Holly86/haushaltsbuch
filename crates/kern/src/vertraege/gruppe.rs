//! Gruppen der Verträge – **eine** Liste für die Vertragsvorschläge („In den Buchungen gefunden“)
//! und die Vertragsliste (Schritt 7 · Review 3).
//!
//! Vorher hießen dieselben Dinge auf einer Seite verschieden („Kredite und Finanzierungen“ hier,
//! „Kredite und Ratenkäufe“ dort), und ein angelegter Mietvertrag wechselte von „Wohnen und
//! Energie“ nach „Abos und Verträge“. Jetzt hat jeder Vertrag genau eine Gruppe: die gespeicherte
//! (Spalte `vertrag.gruppe`, z. B. aus dem Vorschlag) oder die passende zur Art.

use super::Art;
use serde::Serialize;

/// Gruppe eines Vertrags bzw. Vertragsvorschlags, in der Reihenfolge der Listen.
/// `Umbuchungen` gibt es nur bei den Vorschlägen (regelmäßige Umbuchungen werden Planposten).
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

/// Eintrag der Auswahl „Gruppe“ im Vertragsformular.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GruppeWahl {
    /// Kennung (`wohnen` …); leer = „passend zur Art“.
    pub wert: String,
    pub text: String,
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

    /// Die Gruppen, in denen ein Vertrag stehen kann.
    pub const VERTRAEGE: [Gruppe; 5] = [
        Gruppe::Wohnen,
        Gruppe::Versicherungen,
        Gruppe::Kredite,
        Gruppe::Abos,
        Gruppe::Sonstiges,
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

    /// Eine Gruppe, in der ein Vertrag stehen kann (nicht „Umbuchungen“); leer = keine.
    pub fn fuer_vertrag(text: &str) -> Option<Gruppe> {
        Gruppe::lesen(text).filter(|g| *g != Gruppe::Umbuchungen)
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
    pub fn vertrag_art(self) -> Option<Art> {
        match self {
            Gruppe::Versicherungen => Some(Art::Versicherung),
            Gruppe::Kredite => Some(Art::Kredit),
            Gruppe::Abos => Some(Art::Abo),
            Gruppe::Wohnen => Some(Art::Sonstiges),
            _ => None,
        }
    }

    /// Gruppe eines Vertrags ohne gespeicherte Gruppe: passend zur Art.
    pub fn aus_art(art: Art) -> Gruppe {
        match art {
            Art::Kredit | Art::Ratenkauf => Gruppe::Kredite,
            Art::Versicherung => Gruppe::Versicherungen,
            Art::Abo => Gruppe::Abos,
            Art::Sonstiges => Gruppe::Sonstiges,
        }
    }

    /// Die Gruppe, die ein Vertrag mit dieser Art und dieser gespeicherten Gruppe hat.
    pub fn von_vertrag(art: Art, gespeichert: Option<Gruppe>) -> Gruppe {
        gespeichert
            .filter(|g| *g != Gruppe::Umbuchungen)
            .unwrap_or_else(|| Gruppe::aus_art(art))
    }

    /// Was gespeichert wird: nichts, wenn die Gruppe ohnehin aus der Art folgt (so wandert ein
    /// Vertrag mit, wenn später die Art geändert wird).
    pub fn zum_speichern(art: Art, gruppe: Option<Gruppe>) -> Option<Gruppe> {
        gruppe
            .filter(|g| *g != Gruppe::Umbuchungen)
            .filter(|g| *g != Gruppe::aus_art(art))
    }
}

/// Auswahl „Gruppe“ im Formular: zuerst „passend zur Art“, dann alle Vertragsgruppen.
pub fn wahl() -> Vec<GruppeWahl> {
    std::iter::once(GruppeWahl {
        wert: String::new(),
        text: "Passend zur Art".into(),
    })
    .chain(Gruppe::VERTRAEGE.into_iter().map(|g| GruppeWahl {
        wert: g.kennung().into(),
        text: g.titel().into(),
    }))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jede_art_hat_eine_vertragsgruppe() {
        for art in Art::ALLE {
            let g = Gruppe::aus_art(art);
            assert!(Gruppe::VERTRAEGE.contains(&g), "{art:?}");
        }
    }

    #[test]
    fn gespeichert_wird_nur_was_von_der_art_abweicht() {
        assert_eq!(
            Gruppe::zum_speichern(Art::Sonstiges, Some(Gruppe::Wohnen)),
            Some(Gruppe::Wohnen)
        );
        assert_eq!(
            Gruppe::zum_speichern(Art::Kredit, Some(Gruppe::Kredite)),
            None
        );
        assert_eq!(
            Gruppe::zum_speichern(Art::Abo, Some(Gruppe::Umbuchungen)),
            None
        );
        assert_eq!(
            Gruppe::von_vertrag(Art::Sonstiges, Some(Gruppe::Wohnen)),
            Gruppe::Wohnen
        );
        assert_eq!(Gruppe::von_vertrag(Art::Ratenkauf, None), Gruppe::Kredite);
    }

    #[test]
    fn auswahl_beginnt_mit_passend_zur_art() {
        let w = wahl();
        assert_eq!(w[0].wert, "");
        assert_eq!(w.len(), 1 + Gruppe::VERTRAEGE.len());
        assert!(w.iter().all(|g| g.wert != "umbuchungen"));
    }
}
