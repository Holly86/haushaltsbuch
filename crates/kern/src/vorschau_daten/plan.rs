//! Vorschau-Daten von AP5: Monatsblatt, Planposten, Buchungen je Zeile und die Liquiditätsvorschau.

use crate::datum::Tag;
use crate::plan::blatt;
use crate::plan::kalender::Monat;
use crate::plan::leisten::{self, LeistenEingabe};
use crate::plan::{ruecklagen, szenario, ziele};
use crate::prognose;
use crate::{Ergebnis, Haushalt};
use serde_json::{Map, Value, json};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut blaetter = Map::new();
    let mut buchungen = Map::new();
    let mut posten = Map::new();
    // Zwei Monate zurück bis zwei Monate voraus – genug zum Blättern in der Vorschau.
    for n in -2..=2 {
        let monat = Monat::von(heute).plus(n);
        let b = blatt::monatsblatt(h, monat, heute)?;
        for zeile in b.gruppen.iter().flat_map(|g| &g.zeilen) {
            buchungen.insert(
                format!("{}:{}", zeile.posten_id, monat.text()),
                serde_json::to_value(blatt::buchungen(h, zeile.posten_id, monat, heute)?)?,
            );
            posten.insert(
                format!("{}:{}", zeile.posten_id, monat.text()),
                serde_json::to_value(blatt::posten_angaben(h, zeile.posten_id, monat)?)?,
            );
        }
        blaetter.insert(monat.text(), serde_json::to_value(b)?);
    }
    let mut alle = Map::new();
    alle.insert(
        "plan".into(),
        json!({
            "aktuell": Monat::von(heute).text(),
            "blaetter": blaetter,
            "buchungen": buchungen,
            "posten": posten,
        }),
    );
    alle.insert(
        "vorschau_ansicht".into(),
        serde_json::to_value(prognose::ansicht::liquiditaet(h, heute)?)?,
    );
    // P1 · Planen: Rücklagen (mit dem Formular jedes Topfs), Szenarien, „Leisten wir uns das?“, Ziele.
    let ruecklagen_ansicht = ruecklagen::ansicht::ansicht(h, heute)?;
    let mut toepfe = Map::new();
    for zeile in &ruecklagen_ansicht.toepfe {
        toepfe.insert(
            zeile.id.to_string(),
            serde_json::to_value(ruecklagen::ansicht::topf_angaben(h, zeile.id, heute)?)?,
        );
    }
    let szenarien = szenario::ansicht(h, heute)?;
    // Ein Entwurf ohne Änderung: zeigt die echten Zahlen.
    let entwurf = szenario::rechnen(h, &szenario::SzenarioEingabe::default(), heute)?;
    // Das Beispiel für „Leisten wir uns das?“ (wie im Entwurf der Oberfläche).
    let leisten_eingabe = LeistenEingabe {
        was: "Waschmaschine und Trockner".into(),
        betrag: "1.640,00".into(),
        termin: "05.12.2026".into(),
        konto_id: szenarien.leisten.konto_id,
        raten: 12,
    };
    let leisten_ergebnis = leisten::pruefen(h, &leisten_eingabe, heute)?;
    alle.insert(
        "planen".into(),
        json!({
            "ruecklagen": ruecklagen_ansicht,
            "toepfe": toepfe,
            "szenarien": szenarien,
            "szenario_entwurf": entwurf,
            "leisten_eingabe": leisten_eingabe,
            "leisten_ergebnis": leisten_ergebnis,
            "ziele": ziele::ansicht(h, heute)?,
        }),
    );
    Ok(alle)
}
