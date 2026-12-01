//! Schritt 5 · U4: Einstellungen der Art [`super::Art::Kategorien`] – mehrere Kategorien,
//! z. B. „Notwendige Budgets“.
//!
//! Gespeichert wird wie bisher Text: die Kennungen der Kategorien mit Komma getrennt
//! („lebensmittel,wohnen“). Selbst angelegte Kategorien haben keine Kennung; sie stehen als
//! „id:42“ darin. Eine Kennung meint die Kategorie **und** ihre Unterkategorien.
//!
//! Angezeigt wird mit Namen („Lebensmittel, Wohnen“), eingegeben mit Kästchen. Kennungen, zu denen
//! es keine Kategorie (mehr) gibt, stehen ehrlich als „unbekannt: …“ da und zählen nicht mit.

use super::seite::Auswahlpunkt;
use crate::datei::Haushalt;
use crate::fehler::{Ergebnis, Fehler};
use rusqlite::{OptionalExtension, params};

/// Vorsilbe für Kategorien ohne Kennung.
const ID_VORSILBE: &str = "id:";

/// Zerlegt den gespeicherten Text in Kennungen: klein, ohne Leerzeichen, ohne Doppelte,
/// in der gespeicherten Reihenfolge.
pub fn zerlegen(wert: &str) -> Vec<String> {
    let mut liste: Vec<String> = Vec::new();
    for k in wert.split([',', ';', '\n']) {
        let k = k.trim().to_lowercase();
        if !k.is_empty() && !liste.contains(&k) {
            liste.push(k);
        }
    }
    liste
}

/// Gleiche Auswahl (Reihenfolge egal)?
pub fn gleich(a: &str, b: &str) -> bool {
    let mut a = zerlegen(a);
    let mut b = zerlegen(b);
    a.sort();
    b.sort();
    a == b
}

/// Prüft die Form (ohne Haushalt): nur Buchstaben, Ziffern, Punkt, Bindestrich, Unterstrich
/// und „id:Zahl“. Antwort: geordnet gespeicherte Form oder der Satz, was nicht stimmt.
pub fn form_pruefen(wert: &str) -> Result<String, String> {
    let liste = zerlegen(wert);
    for k in &liste {
        let gut = match k.strip_prefix(ID_VORSILBE) {
            Some(zahl) => !zahl.is_empty() && zahl.chars().all(|c| c.is_ascii_digit()),
            None => {
                k.chars().count() <= 100
                    && k.chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
            }
        };
        if !gut {
            return Err(format!("„{k}“ ist keine Kennung einer Kategorie"));
        }
    }
    Ok(liste.join(","))
}

/// Eine Kategorie zur Kennung: (id, Name mit Hauptkategorie, aktiv).
fn finden(h: &Haushalt, kennung: &str) -> Ergebnis<Option<(i64, String, bool)>> {
    let sql = "SELECT k.id, CASE WHEN e.id IS NULL THEN k.name ELSE e.name || ' › ' || k.name END, k.aktiv
               FROM kategorie k LEFT JOIN kategorie e ON e.id = k.eltern_id";
    let zeile = match kennung.strip_prefix(ID_VORSILBE) {
        Some(zahl) => match zahl.parse::<i64>() {
            Ok(id) => h
                .conn
                .query_row(&format!("{sql} WHERE k.id = ?1"), params![id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?,
            Err(_) => None,
        },
        None => h
            .conn
            .query_row(
                &format!("{sql} WHERE lower(k.kennung) = ?1"),
                params![kennung],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?,
    };
    Ok(zeile)
}

/// Die Kennung, unter der eine Kategorie gespeichert wird.
fn kennung_von(id: i64, kennung: Option<String>) -> String {
    match kennung {
        Some(k) if !k.trim().is_empty() => k.trim().to_lowercase(),
        _ => format!("{ID_VORSILBE}{id}"),
    }
}

fn unbekannt(kennung: &str) -> String {
    format!("unbekannt: {kennung}")
}

/// Klartext für Liste und Panel: „Lebensmittel, Wohnen, unbekannt: garten“.
pub fn anzeigen(h: &Haushalt, wert: &str) -> Ergebnis<String> {
    let mut teile = Vec::new();
    for k in zerlegen(wert) {
        teile.push(match finden(h, &k)? {
            Some((_, name, true)) => name,
            Some((_, name, false)) => format!("{name} (ausgeblendet)"),
            None => unbekannt(&k),
        });
    }
    Ok(if teile.is_empty() {
        "keine – nur feste Ausgaben".into()
    } else {
        teile.join(", ")
    })
}

/// Die Kästchen: alle aktiven Hauptkategorien für Ausgaben, dazu alles, was gerade gewählt ist
/// (auch Unterkategorien und unbekannte Kennungen, damit man sie abwählen kann).
pub fn auswahl(h: &Haushalt, wert: &str) -> Ergebnis<Vec<Auswahlpunkt>> {
    let mut punkte: Vec<Auswahlpunkt> = h
        .conn
        .prepare(
            "SELECT id, kennung, name FROM kategorie
             WHERE eltern_id IS NULL AND aktiv = 1 AND richtung = 'ausgabe'
             ORDER BY sortierung, name, id",
        )?
        .query_map([], |r| {
            Ok(Auswahlpunkt {
                wert: kennung_von(r.get(0)?, r.get(1)?),
                text: r.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    for k in zerlegen(wert) {
        if punkte.iter().any(|p| p.wert == k) {
            continue;
        }
        let text = match finden(h, &k)? {
            Some((_, name, true)) => name,
            Some((_, name, false)) => format!("{name} (ausgeblendet)"),
            None => unbekannt(&k),
        };
        punkte.push(Auswahlpunkt { wert: k, text });
    }
    Ok(punkte)
}

/// Die Kategorien, die zählen: jede gewählte und ihre Unterkategorien. Unbekannte zählen nicht.
pub fn kategorie_ids(h: &Haushalt, wert: &str) -> Ergebnis<Vec<i64>> {
    let mut ids = Vec::new();
    for k in zerlegen(wert) {
        let Some((id, _, _)) = finden(h, &k)? else {
            continue;
        };
        let mut stmt = h
            .conn
            .prepare("SELECT id FROM kategorie WHERE id = ?1 OR eltern_id = ?1")?;
        for neu in stmt.query_map(params![id], |r| r.get::<_, i64>(0))? {
            let neu = neu?;
            if !ids.contains(&neu) {
                ids.push(neu);
            }
        }
    }
    Ok(ids)
}

/// Eingabe aus dem Panel prüfen: jede Kennung muss zu einer Kategorie gehören – außer sie war
/// schon gespeichert (dann bleibt sie, als „unbekannt“ angezeigt, bis man sie abwählt).
pub fn eingabe_lesen(h: &Haushalt, titel: &str, eingabe: &str, bisher: &str) -> Ergebnis<String> {
    let falsch = |satz: String| Fehler::Ungueltig(format!("{titel}: {satz}"));
    let geordnet = form_pruefen(eingabe).map_err(|s| falsch(format!("{s}.")))?;
    let bisher = zerlegen(bisher);
    for k in zerlegen(&geordnet) {
        if finden(h, &k)?.is_none() && !bisher.contains(&k) {
            return Err(falsch(format!("Eine Kategorie „{k}“ gibt es nicht.")));
        }
    }
    Ok(geordnet)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zerlegen_und_form() {
        assert_eq!(
            zerlegen(" Lebensmittel, wohnen,,lebensmittel ;id:7"),
            vec!["lebensmittel", "wohnen", "id:7"]
        );
        assert!(gleich("a,b", "b, a"));
        assert!(!gleich("a,b", "a"));
        assert_eq!(
            form_pruefen("Wohnen.Miete, id:3").unwrap(),
            "wohnen.miete,id:3"
        );
        assert!(form_pruefen("id:x").is_err());
        assert!(form_pruefen("wohnen miete").is_err());
        assert_eq!(form_pruefen("").unwrap(), "");
    }

    #[test]
    fn namen_unterkategorien_und_unbekannte() {
        let dir = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&dir.path().join("h.hhb"), "geheim-1234", "T").unwrap();
        let eigene = crate::kategorien::anlegen(&h, None, "Haustiere", Some("ausgabe")).unwrap();
        let wert = format!("lebensmittel,wohnen.miete,garten,id:{eigene}");
        assert_eq!(
            anzeigen(&h, &wert).unwrap(),
            "Lebensmittel, Wohnen › Miete, unbekannt: garten, Haustiere"
        );
        assert_eq!(anzeigen(&h, "").unwrap(), "keine – nur feste Ausgaben");
        // Kästchen: Hauptkategorien der Ausgaben, die eigene als „id:…“, dazu Gewähltes.
        let punkte = auswahl(&h, &wert).unwrap();
        assert!(
            punkte
                .iter()
                .any(|p| p.wert == "lebensmittel" && p.text == "Lebensmittel")
        );
        assert!(punkte.iter().any(|p| p.wert == format!("id:{eigene}")));
        assert!(
            punkte
                .iter()
                .any(|p| p.wert == "wohnen.miete" && p.text == "Wohnen › Miete")
        );
        assert!(
            punkte
                .iter()
                .any(|p| p.wert == "garten" && p.text == "unbekannt: garten")
        );
        assert!(
            !punkte.iter().any(|p| p.wert == "gehalt"),
            "keine Einnahmen"
        );
        // Lebensmittel zählt mit allen Unterkategorien, Miete allein, „garten“ gar nicht.
        let ids = kategorie_ids(&h, &wert).unwrap();
        let lebensmittel: i64 = h
            .conn
            .query_row(
                "SELECT COUNT(*) FROM kategorie k JOIN kategorie e ON e.id = k.eltern_id WHERE e.kennung = 'lebensmittel'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ids.len() as i64, 1 + lebensmittel + 1 + 1);
        // Eingabe: bekannte und schon gespeicherte unbekannte bleiben, neue unbekannte nicht.
        assert_eq!(
            eingabe_lesen(&h, "Notwendige Budgets", "wohnen, garten", &wert).unwrap(),
            "wohnen,garten"
        );
        assert_eq!(
            eingabe_lesen(&h, "Notwendige Budgets", "wohnen, mars", &wert)
                .unwrap_err()
                .to_string(),
            "Notwendige Budgets: Eine Kategorie „mars“ gibt es nicht."
        );
    }
}
