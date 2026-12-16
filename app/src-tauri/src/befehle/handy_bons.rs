//! Befehle von Schritt 10 · V: „Bons vom Handy“ – Cloud-Ordner erkennen und den Bon-Ordner
//! einrichten. Vertrag: app/src/vertrag/handy_bons.ts.
//!
//! Wie beim beobachteten Ordner gilt: **Das Dateisystem wird nie unter der Sperre des Haushalts
//! angefasst.** Erst kurz lesen, ob der Beispielhaushalt offen ist, dann ohne Sperre nach den
//! Ordnern sehen (und auf Klick den einen Unterordner anlegen), dann kurz eintragen.

use kern::ordner::cloud::{self, HandyBonsAnsicht};
use serde::Serialize;
use tauri::State;

use super::Antwort;
use crate::sitzung::{Programm, jetzt};

fn ist_beispiel(programm: &Programm) -> Antwort<bool> {
    let stand = programm.stand();
    Ok(stand.offen()?.beispiel)
}

#[tauri::command]
pub async fn handy_bons_ansicht(programm: State<'_, Programm>) -> Antwort<HandyBonsAnsicht> {
    let umgebung = cloud::umgebung(ist_beispiel(&programm)?);
    let gefunden = cloud::erkennen(umgebung.as_ref());
    let stand = programm.stand();
    Ok(cloud::ansicht(&stand.offen()?.haushalt, gefunden)?)
}

#[derive(Serialize)]
pub struct Eingerichtet {
    meldung: String,
    ansicht: HandyBonsAnsicht,
}

/// „Ordner anlegen und beobachten“: legt (wenn nötig) den Unterordner im gewählten Cloud-Ordner
/// an und beobachtet ihn. Im Beispielhaushalt wird auf dem Rechner nichts angelegt.
#[tauri::command]
pub async fn handy_bons_einrichten(
    programm: State<'_, Programm>,
    kennung: String,
) -> Antwort<Eingerichtet> {
    {
        let stand = programm.stand();
        stand.offen()?.haushalt.schreibbar()?;
    }
    let umgebung = cloud::umgebung(ist_beispiel(&programm)?);
    let ziel = cloud::ziel_vorbereiten(umgebung.as_ref(), &kennung)?;
    let gefunden = cloud::erkennen(umgebung.as_ref());
    let stand = programm.stand();
    let haushalt = &stand.offen()?.haushalt;
    let meldung = cloud::uebernehmen(haushalt, &ziel, jetzt())?;
    Ok(Eingerichtet {
        meldung,
        ansicht: cloud::ansicht(haushalt, gefunden)?,
    })
}
