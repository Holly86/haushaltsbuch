//! Vorschau-Daten von Schritt 10 · C: Stand mit der Banking-App abgleichen, lokale KI.
//!
//! Die Vorschau im Browser rechnet nicht. Damit sich „Stand abgleichen“ trotzdem durchspielen
//! lässt, rechnet der Kern hier je Konto vorbereitete Fälle (passt, weicht ab, später prüfen,
//! Anfangsstand anpassen, entfernen) in einem Schritt, der danach verworfen wird, und hält fest,
//! wie Start, Konten und „Zu erledigen“ danach aussehen. `app/src/vorschau/konten.ts` spielt sie ab.
//!
//! - Beispielhaushalt: Girokonto Lena hat Kontoauszüge und zwei Abgleiche (einer passt, einer
//!   weicht um 12,00 € ab).
//! - `&szenario=abgleich`: eine Kopie, in der Girokonto Tom nur Umsätze aus Exporten hat (kein
//!   Kontoauszug, Anfangsstand 0,00 €, Aufgabe „Stand abgleichen“) und das Tagesgeld einen
//!   zurückgerechneten Anfangsstand – dort lässt sich „Anfangsstand anpassen“ zeigen.
//! - `&szenario=ki_lokal`: „KI und Automatik“ mit einem lokalen Modell, bei dem sonst nichts
//!   eingestellt ist: keine Kosten, automatisch nach dem Einlesen.

use crate::datum::Tag;
use crate::konten::abgleich::{self, ANPASSEN, AbgleichEingabe, AbgleichErgebnis, SPAETER};
use crate::{
    Cent, Ergebnis, Fehler, Haushalt, ansicht, datum, einstellungen, erfassen, ki, rechnen,
};
use rusqlite::params;
use serde_json::{Map, Value, json};

/// Ergebnis eines vorbereiteten Falls und wie die übrigen Ansichten danach aussehen.
fn danach(h: &Haushalt, heute: Tag, ergebnis: &AbgleichErgebnis) -> Ergebnis<Value> {
    Ok(json!({
        "ergebnis": ergebnis,
        "start": ansicht::start(h, heute)?,
        "konten": ansicht::konten(h, heute)?,
        "zu_erledigen": erfassen::zu_erledigen(h, heute)?,
    }))
}

fn konto_id(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    Ok(h.conn
        .query_row("SELECT id FROM konto WHERE name = ?1", params![name], |r| {
            r.get(0)
        })?)
}

fn eingabe(heute: Tag, stand: Cent) -> AbgleichEingabe {
    AbgleichEingabe {
        datum: datum::anzeigen(heute),
        stand: stand.zahl(),
    }
}

/// Die vorbereiteten Fälle für ein Konto. `passt`: der Stand, der zum gerechneten passt (bei
/// einem Konto ohne belegten Anfangsstand rechnet der erste Abgleich ihn zurück – dann passt
/// jeder Stand, und die Vorschau trägt diesen ein). `anders`: ein Stand, der abweicht.
fn spiel(
    h: &Haushalt,
    heute: Tag,
    konto: i64,
    passt: Cent,
    anders: Option<Cent>,
) -> Ergebnis<Value> {
    let mut m = Map::new();
    m.insert("passt_stand".into(), json!(passt.zahl()));
    let schritt = h.schritt()?;
    let e = abgleich::abgleichen(h, konto, &eingabe(heute, passt), None, heute)?;
    if !e.gespeichert {
        return Err(Fehler::Ungueltig(
            "Vorschau: Der vorbereitete Stand passt nicht.".into(),
        ));
    }
    m.insert("passt".into(), danach(h, heute, &e)?);
    schritt.rollback()?;

    if let Some(anders) = anders {
        let geprueft = abgleich::abgleichen(h, konto, &eingabe(heute, anders), None, heute)?;
        let anpassen = geprueft
            .abweichung
            .as_ref()
            .is_some_and(|a| a.anpassen_moeglich);
        m.insert("abweichung".into(), serde_json::to_value(&geprueft)?);
        for (name, wahl) in [("spaeter", Some(SPAETER)), ("anpassen", Some(ANPASSEN))] {
            if name == "anpassen" && !anpassen {
                continue;
            }
            let schritt = h.schritt()?;
            let e = abgleich::abgleichen(h, konto, &eingabe(heute, anders), wahl, heute)?;
            let mut fall = danach(h, heute, &e)?;
            // Nach „Später prüfen“: „Anfangsstand anpassen“ und „Entfernen“ am gespeicherten Abgleich.
            if name == "spaeter" {
                let id = e
                    .ansicht
                    .konten
                    .iter()
                    .find(|k| k.konto_id == konto)
                    .and_then(|k| k.abweichungen.first())
                    .and_then(|a| a.abgleich_id);
                if let Some(id) = id {
                    let innen = h.schritt()?;
                    let weg = abgleich::loeschen(h, id, heute)?;
                    fall["entfernt"] = danach(h, heute, &weg)?;
                    innen.rollback()?;
                }
            }
            m.insert(name.into(), fall);
            schritt.rollback()?;
        }
    }
    // Vorhandene Abgleiche entfernen.
    let mut loeschen = Map::new();
    let vorhanden = abgleich::ansicht(h, heute)?;
    for z in vorhanden
        .konten
        .iter()
        .filter(|k| k.konto_id == konto)
        .flat_map(|k| &k.eintraege)
    {
        let schritt = h.schritt()?;
        let e = abgleich::loeschen(h, z.id, heute)?;
        loeschen.insert(z.id.to_string(), danach(h, heute, &e)?);
        schritt.rollback()?;
    }
    m.insert("loeschen".into(), Value::Object(loeschen));
    Ok(Value::Object(m))
}

fn stand(h: &Haushalt, konto: i64, heute: Tag) -> Ergebnis<Cent> {
    Ok(Cent::new(rechnen::kontostand(h, konto, heute)?.betrag.cent))
}

/// Kopie für `&szenario=abgleich` (wird vom Aufrufer verworfen).
fn szenario_abgleich(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    let tom = konto_id(h, "Girokonto Tom")?;
    let tagesgeld = konto_id(h, "Tagesgeld")?;
    let tom_stand = stand(h, tom, heute)?;
    let tagesgeld_stand = stand(h, tagesgeld, heute)?;
    // Beide Konten kennen nur Exporte: keine Kontoauszüge, Anfangsstand 0,00 €.
    h.conn.execute(
        "INSERT INTO herkunft(art, bezeichnung, format, eingelesen)
         VALUES ('export', 'Export aus der Banking-App', 'csv', '2026-11-30T09:00:00Z')",
        [],
    )?;
    let herkunft = h.conn.last_insert_rowid();
    for konto in [tom, tagesgeld] {
        h.conn
            .execute("DELETE FROM nachweis WHERE konto_id = ?1", params![konto])?;
        h.conn.execute(
            "UPDATE konto SET anfangssaldo_cent = 0, zugang = 'import' WHERE id = ?1",
            params![konto],
        )?;
        h.conn.execute(
            "UPDATE umsatz SET herkunft_id = ?2, stufe = 'gebucht' WHERE konto_id = ?1",
            params![konto, herkunft],
        )?;
    }
    // Das Tagesgeld wurde Ende Oktober schon einmal abgeglichen (Anfangsstand zurückgerechnet).
    let ende_oktober = time::macros::date!(2026 - 10 - 31);
    abgleich::abgleichen(
        h,
        tagesgeld,
        &AbgleichEingabe {
            datum: datum::anzeigen(ende_oktober),
            stand: Cent::new(415_000).zahl(),
        },
        None,
        heute,
    )?;
    let mut faelle = Map::new();
    faelle.insert(tom.to_string(), spiel(h, heute, tom, tom_stand, None)?);
    // Laut Banking-App 20,00 € mehr als gerechnet: Zinsen, die im Export noch fehlen.
    let gerechnet = stand(h, tagesgeld, heute)?;
    faelle.insert(
        tagesgeld.to_string(),
        spiel(
            h,
            heute,
            tagesgeld,
            gerechnet,
            Some(Cent::new(
                tagesgeld_stand.als_cent().max(gerechnet.als_cent()) + 2_000,
            )),
        )?,
    );
    Ok(json!({
        "start": ansicht::start(h, heute)?,
        "konten": ansicht::konten(h, heute)?,
        "zu_erledigen": erfassen::zu_erledigen(h, heute)?,
        "konten_abgleich": abgleich::ansicht(h, heute)?,
        "konten_abgleich_spiel": faelle,
    }))
}

/// Kopie für `&szenario=ki_lokal` (wird vom Aufrufer verworfen): ein lokales Modell im eigenen
/// Netz, sonst nichts eingestellt – so, wie jemand es ohne die Voreinstellung einträgt.
fn szenario_ki_lokal(h: &Haushalt, heute: Tag) -> Ergebnis<Value> {
    for (s, w) in [
        ("ki.aktiv", "ja"),
        ("ki.adresse", "http://192.168.178.20:11434/v1"),
        ("ki.modell", "beispielmodell:14b"),
    ] {
        ki::einstellung_setzen(h, s, w)?;
    }
    let mut am_ort = Map::new();
    for schluessel in [
        "ki.stapel_gruppen",
        "ki.stapel_gruppen_lokal",
        "ki.neue_kategorien",
        "ki.zeitlimit_sekunden",
    ] {
        am_ort.insert(
            format!("ki|{schluessel}"),
            serde_json::to_value(einstellungen::seite::am_ort(h, "ki", schluessel)?)?,
        );
    }
    let mut ansicht = ki::ansicht(h, heute)?;
    ansicht.texterkennung = ki::texterkennung::Verfuegbarkeit {
        verfuegbar: true,
        text: "Scans und Fotos werden auf diesem PC mit der Texterkennung von Windows gelesen (Deutsch).".into(),
    };
    Ok(json!({
        "ki_ansicht": ansicht,
        "ki_lokal_am_ort": am_ort,
    }))
}

pub(super) fn eintraege(h: &Haushalt, heute: Tag) -> Ergebnis<Map<String, Value>> {
    let mut m = Map::new();
    m.insert(
        "konten_abgleich".into(),
        serde_json::to_value(abgleich::ansicht(h, heute)?)?,
    );
    // Beispielhaushalt: Girokonto Lena – der heutige Stand passt, 30,00 € weniger weicht ab.
    let lena = konto_id(h, "Girokonto Lena")?;
    let passt = stand(h, lena, heute)?;
    let mut faelle = Map::new();
    faelle.insert(
        lena.to_string(),
        spiel(
            h,
            heute,
            lena,
            passt,
            Some(Cent::new(passt.als_cent() - 3_000)),
        )?,
    );
    m.insert("konten_abgleich_spiel".into(), Value::Object(faelle));

    let schritt = h.schritt()?;
    let szenario = szenario_abgleich(h, heute)?;
    schritt.rollback()?;
    m.insert("szenario_abgleich".into(), szenario);

    let schritt = h.schritt()?;
    let szenario = szenario_ki_lokal(h, heute)?;
    schritt.rollback()?;
    m.insert("szenario_ki_lokal".into(), szenario);
    Ok(m)
}
