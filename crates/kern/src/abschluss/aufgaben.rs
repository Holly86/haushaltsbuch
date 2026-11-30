//! Aufgaben des Monatsabschlusses in „Zu erledigen“.
//!
//! - `abschluss.monat` („November abschließen“): nach Monatsende, sobald alle Kontoauszüge des
//!   Vormonats da sind – oder spätestens `abschluss.erinnern_nach_tagen` Tage nach Monatsende.
//!   Erledigt sich, sobald der Monat abgeschlossen ist.
//! - `abschluss.nachtrag`: Ein Auszug brachte eine Buchung in einen abgeschlossenen Monat.
//!
//! Für das Zusammenführen: `erfassen::aufgaben_aktualisieren` ruft [`aufgaben_aktualisieren`] auf;
//! der Sprung „→“ für Bezug `monat` (Id 202611) führt zu Geld › Monatsabschluss (`?id=202611`).

use super::sperre::{self, monat_bezug};
use super::stand;
use super::{ART_MONAT, ART_NACHTRAG, EINSTELLUNG_ERINNERN};
use crate::aufgaben::{self, Aufgabe, NeueAufgabe};
use crate::datei::Quelle;
use crate::datum::Tag;
use crate::plan::kalender::Monat;
use crate::{Ergebnis, Haushalt};
use rusqlite::params;
use time::Duration;

pub fn schluessel_monat(monat: Monat) -> String {
    format!("{ART_MONAT}:{}", monat.text())
}

/// Meldet „<Monat> abschließen“ für den Vormonat und erledigt die Aufgaben abgeschlossener Monate.
pub fn aufgaben_aktualisieren(h: &Haushalt, heute: Tag) -> Ergebnis<()> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    for a in aufgaben::offene(h)?
        .into_iter()
        .filter(|a| a.art == ART_MONAT)
    {
        let monat = a.schluessel.rsplit(':').next().and_then(Monat::lesen);
        if let Some(m) = monat
            && sperre::abschluss_von(h, m)?.is_some()
        {
            aufgaben::erledigen_per_schluessel(h, &a.schluessel, Quelle::Automatik)?;
        }
    }
    let vormonat = Monat::von(heute).plus(-1);
    let faellig = match stand::erster_monat(h)? {
        Some(erster) => erster <= vormonat && sperre::abschluss_von(h, vormonat)?.is_none(),
        None => false,
    };
    if faellig {
        let zeilen = stand::monat_rechnen(h, vormonat, heute)?;
        let fehlen: Vec<&str> = zeilen
            .iter()
            .filter(|z| super::punkte::auszug_fehlt(z))
            .map(|z| z.konto.name.as_str())
            .collect();
        let tage = super::zahl_einstellung(h, EINSTELLUNG_ERINNERN)?;
        let erinnern_ab = vormonat.letzter() + Duration::days(tage);
        if !zeilen.is_empty() && (fehlen.is_empty() || heute >= erinnern_ab) {
            let text = if fehlen.is_empty() {
                "Alle Kontoauszüge sind da. Jetzt prüfen und abschließen – danach ist der Monat gesperrt."
                    .to_string()
            } else {
                format!(
                    "Das Monatsende ist {} Tage her. Noch ohne Kontoauszug: {}.",
                    (heute - vormonat.letzter()).whole_days(),
                    fehlen.join(", ")
                )
            };
            aufgaben::melden(
                h,
                &NeueAufgabe {
                    schluessel: &schluessel_monat(vormonat),
                    art: ART_MONAT,
                    titel: &format!("{} abschließen", vormonat.name()),
                    text: &text,
                    wichtig: false,
                    faellig: None,
                    bezug: Some(monat_bezug(vormonat)),
                    antworten: vec![],
                },
                false,
            )?;
        }
    }
    schritt.commit()
}

/// Antwort auf eine Aufgabe dieses Moduls (`aufgaben::beantworten` leitet weiter).
/// „Ist in Ordnung“ bei einem Nachtrag gilt als geprüft.
pub fn aufgabe_beantwortet(h: &Haushalt, aufgabe: &Aufgabe, antwort: Option<&str>) -> Ergebnis<()> {
    if aufgabe.art == ART_NACHTRAG
        && antwort == Some("ok")
        && let Some(id) = aufgabe
            .schluessel
            .rsplit(':')
            .next()
            .and_then(|t| t.parse::<i64>().ok())
    {
        h.conn.execute(
            "UPDATE abschluss_nachtrag SET geprueft = 1 WHERE id = ?1",
            params![id],
        )?;
        h.protokollieren(
            Quelle::Hand,
            "abschluss",
            &format!("Nachtrag {id} geprüft: in Ordnung"),
        )?;
    }
    Ok(())
}
