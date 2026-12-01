//! U2 · KI-Aktion „Zählerstand lesen“ (optional). Nur wenn die KI eingeschaltet ist und die lokale
//! Erkennung mehrere mögliche Stände gefunden hat: Die KI wählt einen davon aus. Das Ergebnis ist
//! **immer nur ein Vorschlag** in der Rückfrage (nie automatisch eingetragen), und es gilt nur, wenn der
//! genannte Stand wörtlich im Text steht und einer der lokal gelesenen Kandidaten ist. Die KI rechnet
//! nichts.
//!
//! Einhängen als Aktion mit Schwelle (AP6): In `ki/schwellen.rs` eine `AktionDef` mit
//! `kennung: crate::energie::foto_ki::KI_AKTION`, `titel: "Zählerstand lesen"`, `heikel: true`
//! ergänzen. Dann lässt sie sich unter „KI und Automatik“ ausschalten ([`bereit`] beachtet „aus“).
//! Ohne diesen Eintrag läuft sie wie „Marktkondition aus Text lesen“ ohne eigene Schwelle.

use super::foto::{self, Kandidat};
use crate::ki::protokoll::{self, Auftrag};
use crate::ki::schwaerzen::{self, Fallback};
use crate::ki::schwellen::{self, Modus};
use crate::{Ergebnis, Haushalt};
use serde_json::Value;

/// Kennung des KI-Auftrags im Protokoll (und der Aktion, sobald sie eine Schwelle hat).
pub const KI_AKTION: &str = "zaehlerstand_lesen";
/// So viele Zeichen des Fototextes gehen höchstens an die KI.
const HOECHSTENS_ZEICHEN: usize = 3000;

fn anweisung() -> String {
    format!(
        "Du liest den Text, den eine Texterkennung aus einem Foto eines Strom-, Gas- oder Wasserzählers \
         gewonnen hat. {} Gesucht ist der Zählerstand (das Zählwerk), nicht die Zählernummer, kein Datum \
         und keine Kennwerte wie Imp/kWh oder m³/h. Nachkommastellen stehen oft abgesetzt (rot). \
         Antworte ausschließlich mit einem JSON-Objekt der Form {{\"stand\": \"…\", \"sicherheit\": 0}}. \
         \"stand\" ist der Zählerstand genau so, wie er im Text steht (gleiche Ziffern, Leerzeichen und \
         Kommas), oder null. Rechne nichts aus, ergänze nichts. \"sicherheit\" ist deine Sicherheit in \
         Prozent als ganze Zahl.",
        crate::ki::INHALT_REGEL
    )
}

/// Ist die KI für diese Aktion bereit (an, Schlüssel, Modell; nicht ausgeschaltet)?
pub fn bereit(h: &Haushalt) -> Ergebnis<bool> {
    if h.ist_nur_lesend() || !protokoll::anbindung(h)?.bereit() {
        return Ok(false);
    }
    // Hat die Aktion (noch) keine Schwelle, gilt sie als eingeschaltet – sie schlägt nur vor.
    Ok(!matches!(schwellen::schwelle(h, KI_AKTION), Ok(Modus::Aus)))
}

/// Prüft die Antwort der KI: Der Stand muss wörtlich im Text stehen und einer der Kandidaten sein.
pub fn antwort_pruefen(antwort: &Value, text: &str, kandidaten: &[Kandidat]) -> Option<Kandidat> {
    let stand = antwort.get("stand")?.as_str()?.trim();
    if stand.is_empty() || !text.contains(stand) {
        return None;
    }
    let gelesen = foto::kandidaten(stand, &[]);
    kandidaten
        .iter()
        .find(|k| gelesen.iter().any(|g| g.wert == k.wert))
        .cloned()
}

/// Fragt die KI, welcher der `kandidaten` der Zählerstand ist. `None`, wenn die KI aus ist, nichts
/// Brauchbares sagt oder das Schwärzen nicht sicher gelang. Je Text wird nur einmal bezahlt
/// (das Protokoll verwendet eine gleiche Anfrage wieder).
pub fn vorschlagen(
    h: &Haushalt,
    dokument_id: i64,
    text: &str,
    kandidaten: &[Kandidat],
) -> Ergebnis<Option<Kandidat>> {
    if text.trim().is_empty() || kandidaten.is_empty() || !bereit(h)? {
        return Ok(None);
    }
    let heute = crate::plan::heute(h);
    let ausschnitt: String = text.chars().take(HOECHSTENS_ZEICHEN).collect();
    let g = schwaerzen::schwaerzen(&schwaerzen::liste(h)?, &ausschnitt);
    let bezug = Some(("dokument", dokument_id));
    if !g.sicher && schwaerzen::fallback(h)? != Fallback::Ungeschwaerzt {
        protokoll::nicht_gesendet(
            h,
            heute,
            KI_AKTION,
            &g.text,
            bezug,
            "Nicht an die KI gesendet: Das Schwärzen ist nicht sicher gelungen.",
        )?;
        return Ok(None);
    }
    let e = match protokoll::ausfuehren(
        h,
        heute,
        &Auftrag {
            aktion: KI_AKTION,
            system: &anweisung(),
            text: &crate::ki::als_dokument(&g.text),
            ungeschwaerzt: !g.sicher,
            bezug,
            nie_wiederverwenden: false,
        },
    )? {
        Ok(e) => e,
        Err(_) => return Ok(None),
    };
    // Geprüft wird gegen den geschwärzten Text, den die KI gesehen hat (Ziffern bleiben dort stehen).
    let k = antwort_pruefen(&e.json, &g.text, kandidaten);
    if !e.wiederverwendet {
        if k.is_some() {
            protokoll::hinweis_setzen(
                h,
                e.auftrag_id,
                "Zählerstand als Vorschlag in der Rückfrage.",
            )?;
        } else {
            protokoll::unbrauchbar(
                h,
                e.auftrag_id,
                "Der genannte Zählerstand steht so nicht im Text.",
            )?;
        }
    }
    Ok(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nur_was_woertlich_im_text_steht() {
        let text = "Zähler 1ESY 0012 3456\n43935,5\n41250,0";
        let k = foto::kandidaten(text, &["1ESY 0012 3456"]);
        assert_eq!(k.len(), 2);
        assert_eq!(
            antwort_pruefen(&json!({"stand": "43935,5", "sicherheit": 90}), text, &k)
                .map(|k| k.wert),
            Some(43_935_500)
        );
        // Ausgerechnet oder umformatiert: zählt nicht.
        assert_eq!(
            antwort_pruefen(&json!({"stand": "43.935,5"}), text, &k),
            None
        );
        assert_eq!(antwort_pruefen(&json!({"stand": "43936"}), text, &k), None);
        // Steht im Text, ist aber kein Kandidat (Zählernummer).
        assert_eq!(
            antwort_pruefen(&json!({"stand": "0012 3456"}), text, &k),
            None
        );
        assert_eq!(antwort_pruefen(&json!({"stand": null}), text, &k), None);
    }
}
