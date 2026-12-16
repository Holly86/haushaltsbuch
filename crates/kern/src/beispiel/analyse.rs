//! Beispielhaushalt: Ergänzungen von Schritt 10 · I (Analyse im Hintergrund, Prompt-Bibliothek).
//! Nur erfundene Daten.
//!
//! Im gewöhnlichen Beispielhaushalt nennt das KI-Protokoll zu jedem gesendeten Auftrag den Prompt
//! (Name und Version) – sonst ändert sich nichts.
//!
//! Das Szenario „Aufgefallen“ ([`szenario`], nur Vorschau: `&szenario=aufgefallen`) zeigt die
//! Kachel „Aufgefallen“ mit mehreren Arten von Funden. Dafür bekommt eine Kopie des
//! Beispielhaushalts das erfundene Jahr aus [`super::vorjahr`] und ein paar Buchungen dazu:
//! steigende Tankkosten (Trend), ein Regal im Oktober (Ausreißer im Monat), einen großen Einkauf im
//! November (ungewöhnliche Buchung) und eine Zählerablesung mit höherem Verbrauch (Nachzahlung zu
//! erwarten).

use super::{GEM, HEUTE, KK, vorjahr};
use crate::buchungen::{self, NeuerUmsatz, Stufe};
use crate::datum::Tag;
use crate::geld::Cent;
use crate::{Ergebnis, Haushalt, energie};
use time::macros::date;

pub(super) fn ergaenzen(h: &Haushalt) -> Ergebnis<()> {
    // Jeder gesendete Auftrag nennt seinen Prompt. Die Aufträge des Beispiels sind von Hand
    // eingetragen; ihr Prompt ist der, den das Programm für diese Aktion nimmt.
    for (aktion, prompt) in [
        ("dokumentart", "dokumentart"),
        ("kategorie", "kategorisieren"),
        ("kauf_anlegen", "beleg_kauf"),
        ("zahlung_verknuepfen", "beleg_zahlung"),
        ("garantieschein", "beleg_garantie"),
        ("bargeld", "beleg_bargeld"),
        ("kontoauszug", "kontoauszug"),
        ("erklaeren", "erklaeren"),
        ("nebenkosten", "nebenkosten"),
        ("verbindungstest", "verbindungstest"),
    ] {
        let p = crate::ki::prompts::laden(prompt);
        h.conn.execute(
            "UPDATE ki_auftrag SET prompt = ?2
             WHERE aktion = ?1 AND prompt = '' AND status IN ('ok', 'fehler', 'wiederverwendet')",
            rusqlite::params![aktion, p.kennung()],
        )?;
    }
    Ok(())
}

/// Zusätzliche Buchungen im Szenario: (Konto, Tag, Cent, Gegenpartei, Zweck, Kategorie).
const BUCHUNGEN: &[(usize, Tag, i64, &str, &str, &str)] = &[
    // Tanken wird teurer: Mit dieser Buchung steigt Mobilität von Juli bis Oktober drei Monate
    // in Folge (der laufende November zählt für Trends noch nicht).
    (
        KK,
        date!(2026 - 10 - 23),
        -6_400,
        "Tankstelle Beispiel",
        "Kartenzahlung",
        "Mobilität",
    ),
    // Ein Regal im Oktober: Der Bereich Haushalt liegt im letzten abgeschlossenen Monat weit
    // über dem Üblichen.
    (
        GEM,
        date!(2026 - 10 - 17),
        -42_000,
        "Möbelhaus Beispiel",
        "Regal",
        "Haushalt",
    ),
    // Ein großer Einkauf im November: ungewöhnlich große Buchung der letzten 30 Tage.
    (
        GEM,
        date!(2026 - 11 - 14),
        -39_900,
        "Elektronikmarkt Beispiel",
        "Staubsauger",
        "Haushalt",
    ),
];

/// Macht aus einem frisch angelegten Beispielhaushalt das Szenario „Aufgefallen“ (heute bleibt
/// der 30.11.2026).
pub fn szenario(h: &Haushalt) -> Ergebnis<Tag> {
    vorjahr::ergaenzen(h)?;
    let schritt = h.schritt()?;
    let ids: Vec<i64> = {
        let mut stmt = h.conn.prepare("SELECT id FROM konto ORDER BY id")?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut neue = Vec::new();
    for (konto, tag, cent, gegenpartei, zweck, kategorie) in BUCHUNGEN {
        neue.push(buchungen::umsatz_erfassen(
            h,
            &NeuerUmsatz {
                konto_id: ids[*konto],
                datum: *tag,
                betrag: Cent::new(*cent),
                gegenpartei,
                verwendungszweck: zweck,
                stufe: Stufe::Nachgewiesen,
                quelle: "beispiel",
                kategorie: Some(kategorie),
            },
        )?);
    }
    crate::kategorien::nach_dem_buchen(h, &neue)?;
    // Höherer Verbrauch: Bei diesem Tempo reichen die Abschläge nicht ganz.
    if let Some(strom) = energie::zaehler_liste(h)?
        .into_iter()
        .find(|z| z.art == "strom")
    {
        energie::ablesung_erfassen(h, strom.id, "30.11.2026", SZENARIO_STAND)?;
    }
    schritt.commit()?;
    Ok(HEUTE)
}

/// Zählerstand am 30.11.2026 im Szenario (im Beispielhaushalt am 28.11.2026: 43.920).
const SZENARIO_STAND: &str = "44.340";
