//! Aus einem Planposten werden Termine: je Monat höchstens einer, mit Tag und Betrag.

use super::kalender::Monat;
use super::{Planposten, Rhythmus};
use crate::datum::Tag;
use crate::geld::Cent;

/// Ein Termin eines Planpostens. Er gehört zu seinem regulären Monat, auch wenn er verschoben ist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Termin {
    pub posten_id: i64,
    /// Monat, zu dem der Termin gehört (Monat des regulären Tags).
    pub monat: Monat,
    /// Tag nach dem Rhythmus.
    pub regulaer: Tag,
    /// Tatsächlich erwarteter Tag (anders als `regulaer`, wenn für den Monat verschoben).
    pub datum: Tag,
    /// Erwarteter Betrag, immer positiv. 0, wenn der Termin entfällt.
    pub betrag: Cent,
    pub entfaellt: bool,
    /// Für diesen Monat gilt eine Ausnahme.
    pub ausnahme: bool,
}

/// Regulärer Tag des Postens in diesem Monat, falls er dort einen Termin hat.
///
/// Der Monat von `ab` ist der erste mögliche Monat; von dort zählt der Rhythmus.
/// Der 31. (oder 29./30.) wird in kürzeren Monaten zum letzten Tag des Monats.
pub fn regulaerer_tag(p: &Planposten, monat: Monat) -> Option<Tag> {
    let erster = Monat::von(p.ab);
    let tag = match p.rhythmus.monate() {
        None => (monat == erster).then_some(p.ab)?,
        Some(schritt) => {
            let abstand = monat.abstand(erster);
            if abstand < 0 || abstand % schritt != 0 {
                return None;
            }
            monat.tag(p.faelligkeitstag)
        }
    };
    if tag < p.ab || p.bis.is_some_and(|bis| tag > bis) {
        return None;
    }
    Some(tag)
}

/// Betrag nach dem Stand der Betragsänderungen an diesem Tag (ohne Ausnahmen).
pub fn betrag_am(p: &Planposten, tag: Tag) -> Cent {
    p.aenderungen
        .iter()
        .rfind(|(ab, _)| *ab <= tag)
        .map(|(_, betrag)| *betrag)
        .unwrap_or(p.betrag)
}

/// Der Termin des Postens in diesem Monat, mit Betragsänderungen und Ausnahme.
pub fn termin(p: &Planposten, monat: Monat) -> Option<Termin> {
    let regulaer = regulaerer_tag(p, monat)?;
    let ausnahme = p.ausnahmen.iter().find(|a| a.monat == monat);
    let entfaellt = ausnahme.is_some_and(|a| a.entfaellt);
    let betrag = if entfaellt {
        Cent::NULL
    } else {
        ausnahme
            .and_then(|a| a.betrag)
            .unwrap_or_else(|| betrag_am(p, regulaer))
    };
    Some(Termin {
        posten_id: p.id,
        monat,
        regulaer,
        datum: ausnahme.and_then(|a| a.datum).unwrap_or(regulaer),
        betrag,
        entfaellt,
        ausnahme: ausnahme.is_some(),
    })
}

/// Alle Termine, deren regulärer Monat zwischen `von` und `bis` liegt (beide eingeschlossen).
pub fn termine(p: &Planposten, von: Monat, bis: Monat) -> Vec<Termin> {
    let mut liste = Vec::new();
    if p.rhythmus == Rhythmus::Einmalig {
        let monat = Monat::von(p.ab);
        if monat >= von && monat <= bis {
            liste.extend(termin(p, monat));
        }
        return liste;
    }
    let mut monat = von.max(Monat::von(p.ab));
    while monat <= bis {
        liste.extend(termin(p, monat));
        monat = monat.plus(1);
    }
    liste
}
