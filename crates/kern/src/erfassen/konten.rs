//! Einstellungen › Konten und Banken: Konten anlegen, ändern, auflösen, löschen, sortieren.

use super::buchen::{art_text, arten};
use super::iban::iban_pruefen;
use super::{bankzeichen, karte};
use crate::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::{Ergebnis, Fehler, Haushalt, rechnen};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wahl {
    pub wert: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZugangWahl {
    pub wert: String,
    pub text: String,
    /// Ein Satz, was dieser Zugang bedeutet.
    pub erklaerung: String,
    /// true, wenn der Abruf erst in einem späteren Schritt kommt.
    pub folgt: bool,
}

/// Die Felder des Kontoformulars, so wie sie im Formular stehen (alles Text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KontoEingabe {
    pub name: String,
    pub bank: String,
    pub iban: String,
    /// Schritt 7 · B: nur bei Art Kreditkarte; gespeichert wird nur die maskierte Form.
    #[serde(default)]
    pub kartennummer: String,
    /// Schritt 7 · B: eigenes Bild als `data:`-Adresse (leer = Bankzeichen).
    #[serde(default)]
    pub bild: String,
    pub art: String,
    pub besitzer: String,
    pub waehrung: String,
    pub zugang: String,
    /// Deutsch, z. B. „30.09.2026“ (ISO wird beim Lesen auch verstanden).
    pub anfangsdatum: String,
    /// z. B. „1.655,20“ oder „−402,18“
    pub anfangssaldo: String,
    pub haushaltskonto: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KontoEintrag {
    pub id: i64,
    pub name: String,
    pub bank: String,
    /// Gruppiert, z. B. „DE00 1234 …“, oder leer.
    pub iban: String,
    /// Schritt 7 · B: Kartennummer (maskiert) bei Kreditkarten, sonst leer.
    pub kartennummer: String,
    /// Was die Liste unter dem Namen zeigt: Kartennummer bei Kreditkarten, sonst IBAN.
    pub nummer: String,
    pub art_text: String,
    pub besitzer_text: String,
    pub zugang_text: String,
    pub waehrung: String,
    /// „1.655,20 €“ (so eingetragen, nicht gerechnet)
    pub anfangssaldo_text: String,
    /// „ab 30.09.2026“
    pub anfangsdatum_text: String,
    pub haushaltskonto: bool,
    pub aktiv: bool,
    /// „aufgelöst“ oder leer.
    pub zustand_text: String,
    /// „42 Buchungen“ oder „noch keine Buchungen“
    pub buchungen_text: String,
    /// Nur ohne Buchungen und Nachweise darf ein Konto ganz gelöscht werden.
    pub loeschbar: bool,
    pub nach_oben: bool,
    pub nach_unten: bool,
    /// Für das Formular vorbefüllt.
    pub eingabe: KontoEingabe,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KontenVerwaltung {
    /// Aktive Konten in ihrer Reihenfolge, danach die aufgelösten.
    pub konten: Vec<KontoEintrag>,
    pub arten: Vec<Wahl>,
    pub besitzer: Vec<Wahl>,
    pub zugaenge: Vec<ZugangWahl>,
    pub waehrungen: Vec<Wahl>,
    /// Vorbelegung für ein neues Konto.
    pub neu: KontoEingabe,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Speicherergebnis {
    pub gespeichert: bool,
    pub id: Option<i64>,
    /// Gesetzt, wenn vor dem Speichern noch bestätigt werden muss (z. B. Anfangssaldo ändert Stände).
    pub rueckfrage: Option<String>,
    pub text: String,
}

const ZUGAENGE: &[(&str, &str, bool)] = &[
    (
        "auszug",
        "Kontoauszüge (PDF) kommen über den Eingang und belegen den Stand.",
        false,
    ),
    (
        "import",
        "Exporte aus Bank oder Finanz-App (CSV, camt) kommen über den Eingang.",
        false,
    ),
    (
        "von_hand",
        "Jede Buchung wird über „+ Neu“ erfasst, z. B. für die Bargeldkasse.",
        false,
    ),
];

const WAEHRUNGEN: &[(&str, &str)] = &[
    ("EUR", "Euro (EUR)"),
    ("USD", "US-Dollar (USD)"),
    ("GBP", "Britisches Pfund (GBP)"),
    ("CHF", "Schweizer Franken (CHF)"),
];

fn art_aus_text(t: &str) -> Option<KontoArt> {
    Some(match t {
        "giro" => KontoArt::Giro,
        "tagesgeld" => KontoArt::Tagesgeld,
        "kreditkarte" => KontoArt::Kreditkarte,
        "bargeld" => KontoArt::Bargeld,
        "kredit" => KontoArt::Kredit,
        "betrieb" => KontoArt::Betrieb,
        _ => return None,
    })
}

fn zugang_aus_text(t: &str) -> Option<Zugang> {
    Some(match t {
        "import" => Zugang::Import,
        "auszug" => Zugang::Auszug,
        "von_hand" => Zugang::VonHand,
        _ => return None,
    })
}

fn besitzer_text(b: &str) -> String {
    if b == "gemeinsam" {
        "gemeinsam".into()
    } else {
        b.into()
    }
}

pub(super) fn konto_name(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.conn
        .query_row("SELECT name FROM konto WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gibt es nicht mehr.".into()))
}

fn personen(h: &Haushalt) -> Ergebnis<Vec<String>> {
    let mut stmt = h.conn.prepare("SELECT name FROM person ORDER BY id")?;
    let namen = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(namen)
}

/// Alles für Einstellungen › Konten und Banken.
pub fn konten_verwaltung(h: &Haushalt, heute: Tag) -> Ergebnis<KontenVerwaltung> {
    let mut stmt = h.conn.prepare(
        "SELECT k.id, k.name, k.bank, COALESCE(k.iban, ''), k.art, k.besitzer, k.waehrung, k.zugang,
                k.anfangsdatum, k.anfangssaldo_cent, k.haushaltskonto, k.aktiv,
                (SELECT count(*) FROM umsatz u WHERE u.konto_id = k.id),
                (SELECT count(*) FROM nachweis n WHERE n.konto_id = k.id),
                COALESCE(k.kartennummer, '')
         FROM konto k ORDER BY k.aktiv DESC, k.sortierung, k.id",
    )?;
    type Roh = (
        i64,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        i64,
        bool,
        bool,
        i64,
        i64,
        String,
    );
    let roh: Vec<Roh> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
                r.get(12)?,
                r.get(13)?,
                r.get(14)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let aktive = roh.iter().filter(|z| z.11).count();
    let mut konten = Vec::new();
    for (i, z) in roh.into_iter().enumerate() {
        let (
            id,
            name,
            bank,
            iban,
            art,
            besitzer,
            waehrung,
            zugang,
            anfang,
            saldo,
            haushaltskonto,
            aktiv,
            umsaetze,
            nachweise,
            kartennummer,
        ) = z;
        let bild = bankzeichen::bild_lesen(h, id)?;
        let anfang_tag = datum::lesen(&anfang);
        let saldo = Cent::new(saldo);
        konten.push(KontoEintrag {
            id,
            name: name.clone(),
            bank: bank.clone(),
            iban: iban.clone(),
            kartennummer: kartennummer.clone(),
            nummer: nummer_anzeige(&art, &iban, &kartennummer),
            art_text: art_text(&art).into(),
            besitzer_text: besitzer_text(&besitzer),
            zugang_text: Zugang::anzeige(&zugang).into(),
            waehrung: waehrung.clone(),
            anfangssaldo_text: BetragAnzeige::from(saldo).text,
            anfangsdatum_text: format!(
                "ab {}",
                anfang_tag.map(datum::anzeigen).unwrap_or(anfang.clone())
            ),
            haushaltskonto,
            aktiv,
            zustand_text: if aktiv {
                String::new()
            } else {
                "aufgelöst".into()
            },
            buchungen_text: match umsaetze {
                0 => "noch keine Buchungen".into(),
                1 => "1 Buchung".into(),
                n => format!("{n} Buchungen"),
            },
            loeschbar: umsaetze == 0 && nachweise == 0,
            nach_oben: aktiv && i > 0,
            nach_unten: aktiv && i + 1 < aktive,
            eingabe: KontoEingabe {
                name,
                bank,
                iban,
                kartennummer,
                bild,
                art,
                besitzer,
                waehrung,
                zugang,
                anfangsdatum: anfang_tag.map(datum::anzeigen).unwrap_or(anfang),
                anfangssaldo: saldo.zahl(),
                haushaltskonto,
            },
        });
    }

    let mut besitzer = vec![Wahl {
        wert: "gemeinsam".into(),
        text: "gemeinsam".into(),
    }];
    besitzer.extend(personen(h)?.into_iter().map(|p| Wahl {
        wert: p.clone(),
        text: p,
    }));
    Ok(KontenVerwaltung {
        konten,
        arten: arten()
            .iter()
            .map(|(w, t)| Wahl {
                wert: (*w).into(),
                text: (*t).into(),
            })
            .collect(),
        besitzer,
        zugaenge: ZUGAENGE
            .iter()
            .map(|(w, e, folgt)| ZugangWahl {
                wert: (*w).into(),
                text: format!(
                    "{}{}",
                    Zugang::anzeige(w),
                    if *folgt { " (Abruf folgt)" } else { "" }
                ),
                erklaerung: (*e).into(),
                folgt: *folgt,
            })
            .collect(),
        waehrungen: WAEHRUNGEN
            .iter()
            .map(|(w, t)| Wahl {
                wert: (*w).into(),
                text: (*t).into(),
            })
            .collect(),
        neu: KontoEingabe {
            name: String::new(),
            bank: String::new(),
            iban: String::new(),
            kartennummer: String::new(),
            bild: String::new(),
            art: "giro".into(),
            besitzer: "gemeinsam".into(),
            waehrung: "EUR".into(),
            zugang: "auszug".into(),
            anfangsdatum: datum::anzeigen(heute),
            anfangssaldo: "0,00".into(),
            haushaltskonto: true,
        },
    })
}

/// Was unter dem Kontonamen steht: bei Kreditkarten die Kartennummer, sonst die IBAN.
pub fn nummer_anzeige(art: &str, iban: &str, kartennummer: &str) -> String {
    if art == "kreditkarte" && !kartennummer.trim().is_empty() {
        format!("Karte {}", kartennummer.trim())
    } else {
        iban.trim().to_string()
    }
}

/// Hinweis, wenn eine ganze Kartennummer eingegeben und nur gekürzt gespeichert wurde.
fn gekuerzt_hinweis(g: &Geprueft) -> String {
    match &g.kartennummer {
        Some(k) if k.gekuerzt => format!(
            " Die Kartennummer ist nur gekürzt gespeichert ({}) – die ganze Nummer braucht das Programm nicht.",
            k.anzeige
        ),
        _ => String::new(),
    }
}

/// Geprüfte Werte aus dem Formular.
struct Geprueft {
    name: String,
    bank: String,
    iban: Option<String>,
    kartennummer: Option<karte::Kartennummer>,
    bild: Option<bankzeichen::Bild>,
    art: KontoArt,
    besitzer: String,
    waehrung: String,
    zugang: Zugang,
    anfangsdatum: Tag,
    anfangssaldo: Cent,
}

fn pruefen(h: &Haushalt, id: Option<i64>, e: &KontoEingabe, heute: Tag) -> Ergebnis<Geprueft> {
    let ungueltig = |t: &str| Err(Fehler::Ungueltig(t.into()));
    let name = e.name.trim().to_string();
    if name.is_empty() {
        return ungueltig("Das Konto braucht einen Namen.");
    }
    let doppelt: Option<i64> = h
        .conn
        .query_row(
            "SELECT id FROM konto WHERE lower(name) = lower(?1) AND id IS NOT ?2",
            params![name, id],
            |r| r.get(0),
        )
        .optional()?;
    if doppelt.is_some() {
        return ungueltig("Es gibt schon ein Konto mit diesem Namen. Bitte einen anderen wählen.");
    }
    let Some(art) = art_aus_text(&e.art) else {
        return ungueltig("Bitte eine Kontoart wählen.");
    };
    let Some(zugang) = zugang_aus_text(&e.zugang) else {
        return ungueltig("Bitte einen Zugang wählen.");
    };
    let besitzer = e.besitzer.trim().to_string();
    if besitzer != "gemeinsam" && !personen(h)?.contains(&besitzer) {
        return ungueltig("Bitte „gemeinsam“ oder eine Person als Besitzer wählen.");
    }
    let waehrung = e.waehrung.trim().to_uppercase();
    if waehrung.len() != 3 || !waehrung.chars().all(|c| c.is_ascii_uppercase()) {
        return ungueltig("Die Währung braucht drei Buchstaben, z. B. EUR.");
    }
    // Schritt 7 · B: Kreditkarten haben eine Kartennummer. Steht sie (wie früher üblich) im Feld
    // „IBAN“, gilt sie als Kartennummer; bei anderen Arten sagt die Meldung, was zu tun ist.
    let (iban_text, karten_text) = if art == KontoArt::Kreditkarte
        && karte::sieht_aus_wie_karte(&e.iban)
        && e.kartennummer.trim().is_empty()
    {
        ("", e.iban.as_str())
    } else {
        (e.iban.as_str(), e.kartennummer.as_str())
    };
    if art != KontoArt::Kreditkarte && karte::sieht_aus_wie_karte(iban_text) {
        return ungueltig(
            "Das sieht nach einer Kartennummer aus, nicht nach einer IBAN. Für eine Kreditkarte bitte als Art „Kreditkarte“ wählen – dann gibt es das Feld „Kartennummer“.",
        );
    }
    let kartennummer = if art == KontoArt::Kreditkarte {
        karte::kartennummer_pruefen(karten_text)?
    } else {
        None
    };
    if let Some(k) = &kartennummer {
        let andere: Option<String> = h
            .conn
            .query_row(
                "SELECT name FROM konto WHERE kartennummer = ?1 AND id IS NOT ?2",
                params![k.anzeige, id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(n) = andere {
            return Err(Fehler::Ungueltig(format!(
                "Diese Kartennummer gehört schon zum Konto „{n}“."
            )));
        }
    }
    let bild = bankzeichen::bild_pruefen(&e.bild)?;
    let iban = iban_pruefen(iban_text)?;
    if let Some(i) = &iban {
        let normal = crate::auszug::iban_normal(i);
        let mut stmt = h
            .conn
            .prepare("SELECT id, name, iban FROM konto WHERE iban IS NOT NULL AND id IS NOT ?1")?;
        let andere: Vec<(i64, String, String)> = stmt
            .query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        if let Some((_, n, _)) = andere
            .iter()
            .find(|(_, _, x)| crate::auszug::iban_normal(x) == normal)
        {
            return Err(Fehler::Ungueltig(format!(
                "Diese IBAN gehört schon zum Konto „{n}“."
            )));
        }
    }
    let Some(anfangsdatum) = datum::lesen(&e.anfangsdatum) else {
        return ungueltig("Bitte ein gültiges Anfangsdatum eingeben, z. B. 30.09.2026.");
    };
    if anfangsdatum > heute {
        return ungueltig("Das Anfangsdatum liegt in der Zukunft.");
    }
    if let Some(id) = id {
        let frueheste: Option<String> = h.conn.query_row(
            "SELECT MIN(datum) FROM umsatz WHERE konto_id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        if let Some(f) = frueheste.as_deref().and_then(datum::lesen)
            && f < anfangsdatum
        {
            return Err(Fehler::Ungueltig(format!(
                "Es gibt schon Buchungen ab dem {}. Das Anfangsdatum darf nicht danach liegen.",
                datum::anzeigen(f)
            )));
        }
    }
    let anfangssaldo = match e.anfangssaldo.trim() {
        "" => Cent::NULL,
        t => t
            .parse::<Cent>()
            .map_err(|f| Fehler::Ungueltig(format!("Anfangssaldo: {f}")))?,
    };
    Ok(Geprueft {
        name,
        bank: e.bank.trim().to_string(),
        iban,
        kartennummer,
        bild,
        art,
        besitzer,
        waehrung,
        zugang,
        anfangsdatum,
        anfangssaldo,
    })
}

/// Legt ein Konto an (`id` = None) oder ändert es.
///
/// Ändert sich der Anfangssaldo eines bestehenden Kontos, ändern sich alle seine Stände.
/// Dann wird ohne `bestaetigt` nichts gespeichert, sondern eine Rückfrage mit altem und neuem
/// Stand zurückgegeben. Beide Stände rechnet `rechnen::kontostand`.
pub fn konto_speichern(
    h: &Haushalt,
    id: Option<i64>,
    e: &KontoEingabe,
    bestaetigt: bool,
    heute: Tag,
) -> Ergebnis<Speicherergebnis> {
    h.schreibbar()?;
    let g = pruefen(h, id, e, heute)?;
    let Some(id) = id else {
        let tx = h.schritt()?;
        let neu = buchungen::konto_anlegen(
            h,
            &NeuesKonto {
                name: &g.name,
                bank: &g.bank,
                art: g.art,
                besitzer: &g.besitzer,
                zugang: g.zugang,
                haushaltskonto: e.haushaltskonto,
                anfangsdatum: g.anfangsdatum,
                anfangssaldo: g.anfangssaldo,
            },
        )?;
        h.conn.execute(
            "UPDATE konto SET iban = ?2, waehrung = ?3, kartennummer = ?4 WHERE id = ?1",
            params![
                neu,
                g.iban,
                g.waehrung,
                g.kartennummer.as_ref().map(|k| k.anzeige.as_str())
            ],
        )?;
        bankzeichen::bild_setzen(h, neu, g.bild.as_ref())?;
        tx.commit()?;
        return Ok(Speicherergebnis {
            gespeichert: true,
            id: Some(neu),
            rueckfrage: None,
            text: format!("Konto „{}“ angelegt.{}", g.name, gekuerzt_hinweis(&g)),
        });
    };

    let alt = konten_verwaltung(h, heute)?
        .konten
        .into_iter()
        .find(|k| k.id == id)
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gibt es nicht mehr.".into()))?;
    let alter_saldo: Cent = alt.eingabe.anfangssaldo.parse().unwrap_or_default();

    let tx = h.schritt()?;
    let stand_vorher = rechnen::kontostand(h, id, heute)?;
    h.conn.execute(
        "UPDATE konto SET name = ?2, bank = ?3, iban = ?4, art = ?5, besitzer = ?6, waehrung = ?7,
                zugang = ?8, anfangsdatum = ?9, anfangssaldo_cent = ?10, haushaltskonto = ?11,
                kartennummer = ?12
         WHERE id = ?1",
        params![
            id,
            g.name,
            g.bank,
            g.iban,
            g.art.als_text(),
            g.besitzer,
            g.waehrung,
            g.zugang.als_text(),
            datum::iso(g.anfangsdatum),
            g.anfangssaldo.als_cent(),
            e.haushaltskonto,
            g.kartennummer.as_ref().map(|k| k.anzeige.as_str())
        ],
    )?;
    bankzeichen::bild_setzen(h, id, g.bild.as_ref())?;
    if g.anfangssaldo != alter_saldo && !bestaetigt {
        let stand_nachher = rechnen::kontostand(h, id, heute)?;
        // Nur probehalber geändert: zurückrollen und fragen.
        tx.rollback()?;
        return Ok(Speicherergebnis {
            gespeichert: false,
            id: Some(id),
            rueckfrage: Some(format!(
                "Der Anfangssaldo ändert sich von {} auf {}. Dadurch ändert sich jeder Stand von „{}“, heute von {} auf {}.",
                alter_saldo.anzeigen(),
                g.anfangssaldo.anzeigen(),
                g.name,
                stand_vorher.betrag.text,
                stand_nachher.betrag.text
            )),
            text: String::new(),
        });
    }
    // Schritt 10 · C: Wer den Anfangssaldo selbst ändert, löst ihn vom Abgleich mit der
    // Banking-App – er wird dann nicht mehr automatisch nachgezogen.
    if g.anfangssaldo != alter_saldo {
        crate::konten::abgleich::anker_loesen(h, id)?;
    }
    let neu = KontoEingabe {
        name: g.name.clone(),
        bank: g.bank.clone(),
        iban: g.iban.clone().unwrap_or_default(),
        kartennummer: g
            .kartennummer
            .as_ref()
            .map(|k| k.anzeige.clone())
            .unwrap_or_default(),
        bild: bankzeichen::bild_lesen(h, id)?,
        art: g.art.als_text().into(),
        besitzer: g.besitzer.clone(),
        waehrung: g.waehrung.clone(),
        zugang: g.zugang.als_text().into(),
        anfangsdatum: datum::anzeigen(g.anfangsdatum),
        anfangssaldo: g.anfangssaldo.zahl(),
        haushaltskonto: e.haushaltskonto,
    };
    let mut geaendert = Vec::new();
    let felder = [
        ("Name", &alt.eingabe.name, &neu.name),
        ("Bank", &alt.eingabe.bank, &neu.bank),
        ("IBAN", &alt.eingabe.iban, &neu.iban),
        ("Kartennummer", &alt.eingabe.kartennummer, &neu.kartennummer),
        ("Bild", &alt.eingabe.bild, &neu.bild),
        ("Art", &alt.eingabe.art, &neu.art),
        ("Besitzer", &alt.eingabe.besitzer, &neu.besitzer),
        ("Währung", &alt.eingabe.waehrung, &neu.waehrung),
        ("Zugang", &alt.eingabe.zugang, &neu.zugang),
        ("Anfangsdatum", &alt.eingabe.anfangsdatum, &neu.anfangsdatum),
        ("Anfangssaldo", &alt.eingabe.anfangssaldo, &neu.anfangssaldo),
    ];
    for (feld, vorher, nachher) in felder {
        if vorher != nachher {
            geaendert.push(feld);
        }
    }
    if alt.eingabe.haushaltskonto != neu.haushaltskonto {
        geaendert.push("Haushaltskonto");
    }
    let text = if geaendert.is_empty() {
        format!("Konto „{}“: nichts geändert.", g.name)
    } else {
        let t = format!(
            "Konto „{}“ geändert: {}.{}",
            g.name,
            geaendert.join(", "),
            gekuerzt_hinweis(&g)
        );
        h.protokollieren(Quelle::Hand, "konto", &t)?;
        t
    };
    tx.commit()?;
    Ok(Speicherergebnis {
        gespeichert: true,
        id: Some(id),
        rueckfrage: None,
        text,
    })
}

/// Schritt 10 · C: Legt ein Konto mit „Stand heute laut Bank“ an – der bevorzugte Weg statt
/// eines Anfangssaldos zu einem früheren Tag. Der Stand ist zugleich Anfangsstand (Anfangsdatum
/// heute) und erster Abgleich mit der Banking-App: Das Konto ist ab sofort belegt. Werden danach
/// ältere Umsätze eingelesen, rechnet das Programm den Anfangsstand zurück, sodass der Stand von
/// heute bleibt (`konten::abgleich::nachziehen`). Anfangsdatum und Anfangssaldo der Eingabe
/// werden nicht beachtet. Konten „von Hand“ bekommen nur den Anfangsstand.
pub fn konto_anlegen_mit_stand(
    h: &Haushalt,
    e: &KontoEingabe,
    stand_heute: &str,
    heute: Tag,
) -> Ergebnis<Speicherergebnis> {
    h.schreibbar()?;
    let mut eingabe = e.clone();
    eingabe.anfangsdatum = datum::anzeigen(heute);
    eingabe.anfangssaldo = String::new();
    // Erst die übrigen Felder prüfen (Name, IBAN …), dann den Stand – so kommt die Meldung, die
    // man beim Ausfüllen von oben nach unten erwartet.
    pruefen(h, None, &eingabe, heute)?;
    if stand_heute.trim().is_empty() {
        return Err(Fehler::Ungueltig(
            "Bitte den Stand von heute laut Bank eintragen, z. B. 1.250,00.".into(),
        ));
    }
    let stand: Cent = stand_heute
        .parse()
        .map_err(|f| Fehler::Ungueltig(format!("Stand heute laut Bank: {f}")))?;
    eingabe.anfangssaldo = stand.zahl();
    let tx = h.schritt()?;
    let mut ergebnis = konto_speichern(h, None, &eingabe, true, heute)?;
    if let Some(id) = ergebnis.id
        && eingabe.zugang != "von_hand"
    {
        crate::konten::abgleich::beim_anlegen(h, id, stand, heute)?;
        ergebnis.text.push_str(&format!(
            " Stand heute laut Bank: {} – belegt bis {}.",
            crate::kurse::betrag_in(stand, &eingabe.waehrung.trim().to_uppercase()).text,
            datum::anzeigen(heute)
        ));
    }
    tx.commit()?;
    Ok(ergebnis)
}

fn konto_holen(h: &Haushalt, id: i64) -> Ergebnis<(String, bool)> {
    h.conn
        .query_row(
            "SELECT name, aktiv FROM konto WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Dieses Konto gibt es nicht mehr.".into()))
}

/// Löst ein Konto auf: Es bleibt mit allen Buchungen erhalten, wird aber nicht mehr bebucht
/// und im Eingang nicht mehr gefunden. Geht nur, wenn sein Stand heute 0,00 € ist –
/// sonst würde Geld aus den Listen verschwinden.
pub fn konto_aufloesen(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<String> {
    h.schreibbar()?;
    let (name, aktiv) = konto_holen(h, id)?;
    if !aktiv {
        return Err(Fehler::Ungueltig(format!(
            "Das Konto „{name}“ ist schon aufgelöst."
        )));
    }
    let stand = rechnen::kontostand(h, id, heute)?;
    if stand.betrag.cent != 0 {
        return Err(Fehler::Ungueltig(format!(
            "Auf „{name}“ stehen noch {}. Erst den Rest umbuchen, dann auflösen.",
            stand.betrag.text
        )));
    }
    h.conn
        .execute("UPDATE konto SET aktiv = 0 WHERE id = ?1", params![id])?;
    let text = format!("Konto „{name}“ aufgelöst. Die alten Buchungen bleiben erhalten.");
    h.protokollieren(Quelle::Hand, "konto", &text)?;
    Ok(text)
}

/// Nimmt ein aufgelöstes Konto wieder in Gebrauch.
pub fn konto_wieder_oeffnen(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let (name, aktiv) = konto_holen(h, id)?;
    if aktiv {
        return Ok(format!("Das Konto „{name}“ ist schon in Gebrauch."));
    }
    let sortierung: i64 = h.conn.query_row(
        "SELECT COALESCE(MAX(sortierung), 0) + 1 FROM konto",
        [],
        |r| r.get(0),
    )?;
    h.conn.execute(
        "UPDATE konto SET aktiv = 1, sortierung = ?2 WHERE id = ?1",
        params![id, sortierung],
    )?;
    let text = format!("Konto „{name}“ wieder in Gebrauch.");
    h.protokollieren(Quelle::Hand, "konto", &text)?;
    Ok(text)
}

/// Löscht ein Konto ganz. Nur, solange es keine Buchungen und keine Nachweise hat.
pub fn konto_loeschen(h: &Haushalt, id: i64) -> Ergebnis<String> {
    h.schreibbar()?;
    let (name, _) = konto_holen(h, id)?;
    let (umsaetze, nachweise): (i64, i64) = h.conn.query_row(
        "SELECT (SELECT count(*) FROM umsatz WHERE konto_id = ?1),
                (SELECT count(*) FROM nachweis WHERE konto_id = ?1)",
        params![id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if umsaetze > 0 || nachweise > 0 {
        return Err(Fehler::Ungueltig(format!(
            "„{name}“ hat schon Buchungen oder Nachweise und lässt sich nur auflösen, nicht löschen."
        )));
    }
    let tx = h.schritt()?;
    h.conn.execute(
        "UPDATE aufgabe SET status = 'verworfen'
         WHERE status = 'offen' AND bezug_art = 'konto' AND bezug_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM konto_bild WHERE konto_id = ?1", params![id])?;
    // Schritt 10 · C: Abgleiche eines Kontos ohne Buchungen (z. B. der Stand beim Anlegen).
    h.conn.execute(
        "DELETE FROM konto_abgleich WHERE konto_id = ?1",
        params![id],
    )?;
    h.conn
        .execute("DELETE FROM konto WHERE id = ?1", params![id])?;
    let text = format!("Konto „{name}“ gelöscht.");
    h.protokollieren(Quelle::Hand, "konto", &text)?;
    tx.commit()?;
    Ok(text)
}

/// Verschiebt ein aktives Konto in der Reihenfolge um eine Stelle nach oben oder unten.
pub fn konto_verschieben(h: &Haushalt, id: i64, nach_oben: bool) -> Ergebnis<()> {
    h.schreibbar()?;
    let mut stmt = h
        .conn
        .prepare("SELECT id FROM konto WHERE aktiv = 1 ORDER BY sortierung, id")?;
    let mut ids: Vec<i64> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let Some(pos) = ids.iter().position(|x| *x == id) else {
        return Err(Fehler::Ungueltig(
            "Nur Konten in Gebrauch haben eine Reihenfolge.".into(),
        ));
    };
    let ziel = if nach_oben {
        pos.checked_sub(1)
    } else {
        Some(pos + 1).filter(|z| *z < ids.len())
    };
    let Some(ziel) = ziel else { return Ok(()) };
    ids.swap(pos, ziel);
    let tx = h.schritt()?;
    for (i, k) in ids.iter().enumerate() {
        h.conn.execute(
            "UPDATE konto SET sortierung = ?2 WHERE id = ?1",
            params![k, i as i64 + 1],
        )?;
    }
    let name = konto_name(h, id)?;
    h.protokollieren(
        Quelle::Hand,
        "konto",
        &format!(
            "Konto „{name}“ in der Reihenfolge nach {} verschoben",
            if nach_oben { "oben" } else { "unten" }
        ),
    )?;
    tx.commit()?;
    Ok(())
}
