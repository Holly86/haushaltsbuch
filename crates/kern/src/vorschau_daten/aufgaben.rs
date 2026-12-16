//! Vorschau-Daten von AP4: „Zu erledigen“, Dialog „+ Neu“, Einstellungen › Konten und Banken.
//! Gelesen in app/src/vorschau/aufgaben.ts.

use crate::datum::Tag;
use crate::{Ergebnis, Haushalt, erfassen};
use serde_json::{Map, Value};

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    m.insert(
        "zu_erledigen".into(),
        serde_json::to_value(erfassen::zu_erledigen(h, heute)?)?,
    );
    m.insert(
        "neu".into(),
        serde_json::to_value(erfassen::neu_ansicht(h, heute)?)?,
    );
    m.insert(
        "konten_verwaltung".into(),
        serde_json::to_value(erfassen::konten_verwaltung(h, heute)?)?,
    );
    // Schritt 7 · B
    m.insert(
        "bankzeichen".into(),
        serde_json::to_value(erfassen::bankzeichen_ansicht(h)?)?,
    );
    // Schritt 10 · A: `&szenario=viele` – ein Haushalt mit vielen gleichartigen Aufgaben, damit die
    // Vorschau die Bündelung zeigt (der Beispielhaushalt selbst hat von keiner Art drei).
    m.insert("szenario_viele".into(), szenario_viele(h, heute)?);
    Ok(m)
}

/// Vier weitere Konten ohne IBAN und ohne Kontoauszug (erfundene Namen): Daraus werden die Bündel
/// „Kontoauszug fehlt für … Konten“ und „IBAN oder Kartennummer fehlt bei … Konten“. Alles wird
/// in einem Schritt angelegt und danach zurückgerollt – der Beispielhaushalt bleibt, wie er ist.
fn szenario_viele(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    use crate::buchungen::{self, KontoArt, NeuesKonto, Zugang};
    let schritt = h.schritt()?;
    let ergebnis = (|| {
        for name in [
            "Sparbuch Oma",
            "Girokonto Verein",
            "Mietkaution",
            "Urlaubskasse",
        ] {
            buchungen::konto_anlegen(
                h,
                &NeuesKonto {
                    name,
                    bank: "Beispielbank",
                    art: KontoArt::Giro,
                    besitzer: "gemeinsam",
                    zugang: Zugang::Auszug,
                    haushaltskonto: false,
                    anfangsdatum: time::macros::date!(2026 - 09 - 30),
                    anfangssaldo: crate::Cent::new(100_000),
                },
            )?;
        }
        Ok(serde_json::json!({
            "zu_erledigen": erfassen::zu_erledigen(h, heute)?,
        }))
    })();
    schritt.rollback()?;
    ergebnis
}
