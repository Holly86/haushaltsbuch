//! Fertige Ansichten für den Bereich Verträge: Liste nach Art, Einzelheiten eines Vertrags
//! (Zahlungen Soll/Ist, Tilgungsplan, Varianten, Fristen), Wächter-Hinweise und Erstattungen.
//!
//! Hier wird nichts Neues gerechnet: Die Zahlen kommen aus [`super::tilgung`],
//! [`super::zahlungen`] und [`super::forderungen`]; alle Texte sind fertig formatiert.

use super::forderungen::{self, Forderung, NeueForderung};
use super::fristen::{self, FristArt, NeueFrist};
use super::gruppe::{self as vertrag_gruppe, Gruppe as VertragGruppe, GruppeWahl};
use super::tilgung::{self, VarianteArt, Wuensche};
use super::zahlungen::{self, Jahressicht, Zustand, mehrzahl};
use super::{Art, Einheit, NeuerVertrag, PlanWahl, Status, Vertrag, schluessel};
use crate::aufgaben::Antwort;
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::plan::blatt::{betrag_lesen, tag_lesen};
use crate::plan::{self, Rhythmus};
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::waechter::{self, HinweisArt, HinweisStatus};
use crate::{Ergebnis, Fehler, Haushalt, prognose};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Kleines farbiges Etikett. `ton`: `wichtig` (rot), `achtung` (orange), `info` (blau),
/// `gut` (grün) oder `neutral` (grau).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pille {
    pub text: String,
    pub ton: String,
}

pub(super) fn pille(text: impl Into<String>, ton: &str) -> Pille {
    Pille {
        text: text.into(),
        ton: ton.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wahl {
    pub id: i64,
    pub name: String,
}

/// Ein Vertrag, wie ihn das Formular im Seitenpanel zeigt und zurückgibt.
/// Beträge, Zins und Daten sind Text in deutscher Schreibweise; gelesen wird im Kern.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VertragEingabe {
    /// Leer = neuer Vertrag.
    pub id: Option<i64>,
    pub art: Art,
    pub name: String,
    pub anbieter: String,
    pub anbieter_anschrift: String,
    pub referenz: String,
    pub konto_id: i64,
    pub rhythmus: Rhythmus,
    /// „01.12.2026“
    pub erste_faelligkeit: String,
    pub letzte_faelligkeit: String,
    pub schlussrate: String,
    pub darlehen: String,
    /// „289,00“
    pub rate: String,
    /// „4,79“
    pub zins: String,
    pub gebuehr: String,
    pub bindung_bis: String,
    pub bindung_fundstelle: String,
    /// Leer = die Angaben ersetzen die jüngste Kondition; mit Datum entsteht eine neue ab diesem Tag.
    pub kondition_ab: String,
    pub suchtext: String,
    pub glaeubiger_id: String,
    pub mandatsreferenz: String,
    pub gegen_iban: String,
    pub laufzeit_bis: String,
    pub verlaengerung_monate: String,
    pub kuendigungsfrist_zahl: String,
    pub kuendigungsfrist_einheit: Einheit,
    pub kuendigung_fundstelle: String,
    /// `neu` (eigener Planposten), `vorhanden` (siehe `planposten_id`) oder `keiner`.
    pub plan: String,
    pub planposten_id: Option<i64>,
    pub dokumente: Vec<i64>,
    pub notiz: String,
    /// Gruppe in der Liste (`wohnen` …); leer = passend zur Art. Review 3.
    #[serde(default)]
    pub gruppe: String,
}

pub(super) fn tag_wenn(text: &str, feld: &str) -> Ergebnis<Option<Tag>> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        tag_lesen(text, feld).map(Some)
    }
}

pub(super) fn betrag_wenn(text: &str) -> Ergebnis<Option<Cent>> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        betrag_lesen(text).map(Some)
    }
}

pub(super) fn zahl_wenn(text: &str, feld: &str) -> Ergebnis<Option<i64>> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<i64>()
        .map(Some)
        .map_err(|_| Fehler::Ungueltig(format!("„{t}“ ist keine ganze Zahl für „{feld}“.")))
}

fn eingabe_lesen(e: &VertragEingabe) -> Ergebnis<NeuerVertrag> {
    let plan = match (e.plan.as_str(), e.planposten_id) {
        ("keiner", _) => PlanWahl::Keiner,
        ("vorhanden", Some(id)) => PlanWahl::Vorhanden(id),
        ("vorhanden", None) => {
            return Err(Fehler::Ungueltig(
                "Bitte den Planposten wählen, der zu diesem Vertrag gehört.".into(),
            ));
        }
        _ => PlanWahl::Neu,
    };
    let frist = zahl_wenn(&e.kuendigungsfrist_zahl, "Kündigungsfrist")?;
    Ok(NeuerVertrag {
        art: e.art,
        name: e.name.clone(),
        anbieter: e.anbieter.clone(),
        anbieter_anschrift: e.anbieter_anschrift.clone(),
        referenz: e.referenz.clone(),
        konto_id: e.konto_id,
        rhythmus: e.rhythmus,
        erste_faelligkeit: tag_lesen(&e.erste_faelligkeit, "erste Fälligkeit")?,
        letzte_faelligkeit: tag_wenn(&e.letzte_faelligkeit, "letzte Fälligkeit")?,
        schlussrate: betrag_wenn(&e.schlussrate)?,
        darlehen: betrag_wenn(&e.darlehen)?.filter(|_| e.art.mit_tilgung()),
        rate: betrag_lesen(&e.rate)?,
        zins: tilgung::zins_lesen(&e.zins)?,
        gebuehr: betrag_wenn(&e.gebuehr)?.unwrap_or_default(),
        bindung_bis: tag_wenn(&e.bindung_bis, "Zinsbindung bis")?,
        bindung_fundstelle: e.bindung_fundstelle.clone(),
        kondition_ab: tag_wenn(&e.kondition_ab, "gilt ab")?,
        suchtext: e.suchtext.clone(),
        glaeubiger_id: e.glaeubiger_id.clone(),
        mandatsreferenz: e.mandatsreferenz.clone(),
        gegen_iban: e.gegen_iban.clone(),
        laufzeit_bis: tag_wenn(&e.laufzeit_bis, "Laufzeit bis")?,
        verlaengerung_monate: zahl_wenn(&e.verlaengerung_monate, "Verlängerung")?,
        kuendigungsfrist: frist.map(|z| (z, e.kuendigungsfrist_einheit)),
        kuendigung_fundstelle: e.kuendigung_fundstelle.clone(),
        plan,
        dokumente: e.dokumente.clone(),
        notiz: e.notiz.clone(),
    })
}

/// Speichert das Formular: legt an (ohne `id`) oder ändert. Gibt die Nummer des Vertrags zurück.
pub fn speichern(h: &Haushalt, e: &VertragEingabe, heute: Tag) -> Ergebnis<i64> {
    let angaben = eingabe_lesen(e)?;
    let gruppe = if e.gruppe.trim().is_empty() {
        None
    } else {
        Some(
            VertragGruppe::fuer_vertrag(&e.gruppe)
                .ok_or_else(|| Fehler::Ungueltig("Diese Gruppe gibt es nicht.".into()))?,
        )
    };
    let id = match e.id {
        Some(id) => {
            super::aendern(h, id, &angaben, heute)?;
            id
        }
        None => super::anlegen(h, &angaben, heute)?,
    };
    super::gruppe_setzen(h, id, gruppe)?;
    Ok(id)
}

fn eingabe_von(v: &Vertrag) -> VertragEingabe {
    let k = v.konditionen.last().expect("mindestens eine Kondition");
    let tag = |t: Option<Tag>| t.map(datum::anzeigen).unwrap_or_default();
    let betrag = |b: Option<Cent>| b.map(Cent::zahl).unwrap_or_default();
    VertragEingabe {
        id: Some(v.id),
        art: v.art,
        name: v.name.clone(),
        anbieter: v.anbieter.clone(),
        anbieter_anschrift: v.anbieter_anschrift.clone(),
        referenz: v.referenz.clone(),
        konto_id: v.konto_id,
        rhythmus: v.rhythmus,
        erste_faelligkeit: datum::anzeigen(v.erste_faelligkeit),
        letzte_faelligkeit: tag(v.letzte_faelligkeit),
        schlussrate: betrag(v.schlussrate),
        darlehen: betrag(v.darlehen),
        rate: k.rate.zahl(),
        zins: tilgung::zins_text(k.zins)
            .trim_end_matches(" %")
            .to_string(),
        gebuehr: if k.gebuehr == Cent::NULL {
            String::new()
        } else {
            k.gebuehr.zahl()
        },
        bindung_bis: tag(k.bindung_bis),
        bindung_fundstelle: k.fundstelle.clone(),
        kondition_ab: String::new(),
        suchtext: v.suchtext.clone(),
        glaeubiger_id: v.glaeubiger_id.clone(),
        mandatsreferenz: v.mandatsreferenz.clone(),
        gegen_iban: v.gegen_iban.clone(),
        laufzeit_bis: tag(v.laufzeit_bis),
        verlaengerung_monate: v
            .verlaengerung_monate
            .map(|m| m.to_string())
            .unwrap_or_default(),
        kuendigungsfrist_zahl: v
            .kuendigungsfrist
            .map(|k| k.0.to_string())
            .unwrap_or_default(),
        kuendigungsfrist_einheit: v.kuendigungsfrist.map_or(Einheit::Monate, |k| k.1),
        kuendigung_fundstelle: v.kuendigung_fundstelle.clone(),
        plan: match (v.planposten_id, v.planposten_eigen) {
            (Some(_), true) => "neu",
            (Some(_), false) => "vorhanden",
            (None, _) => "keiner",
        }
        .into(),
        planposten_id: v.planposten_id.filter(|_| !v.planposten_eigen),
        dokumente: v.dokumente.clone(),
        notiz: v.notiz.clone(),
        gruppe: v
            .gruppe_gespeichert
            .map(|g| g.kennung().to_string())
            .unwrap_or_default(),
    }
}

fn leere_eingabe(konto_id: i64, heute: Tag) -> VertragEingabe {
    VertragEingabe {
        id: None,
        art: Art::Abo,
        name: String::new(),
        anbieter: String::new(),
        anbieter_anschrift: String::new(),
        referenz: String::new(),
        konto_id,
        rhythmus: Rhythmus::Monatlich,
        erste_faelligkeit: datum::anzeigen(heute),
        letzte_faelligkeit: String::new(),
        schlussrate: String::new(),
        darlehen: String::new(),
        rate: String::new(),
        zins: String::new(),
        gebuehr: String::new(),
        bindung_bis: String::new(),
        bindung_fundstelle: String::new(),
        kondition_ab: String::new(),
        suchtext: String::new(),
        glaeubiger_id: String::new(),
        mandatsreferenz: String::new(),
        gegen_iban: String::new(),
        laufzeit_bis: String::new(),
        verlaengerung_monate: String::new(),
        kuendigungsfrist_zahl: String::new(),
        kuendigungsfrist_einheit: Einheit::Monate,
        kuendigung_fundstelle: String::new(),
        plan: "neu".into(),
        planposten_id: None,
        dokumente: Vec::new(),
        notiz: String::new(),
        gruppe: String::new(),
    }
}

// ── Liste ───────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
pub struct VertragZeile {
    pub id: i64,
    pub name: String,
    /// „monatlich · bis 12/2028“
    pub unter: String,
    /// Rate, wie sie abgebucht wird.
    pub betrag: BetragAnzeige,
    pub pille: Option<Pille>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Gruppe {
    pub kennung: String,
    pub titel: String,
    /// Belastung im Jahr für diese Gruppe (fehlt bei „Beendet“).
    pub summe: Option<Kennzahl>,
    pub zeilen: Vec<VertragZeile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HinweisAnzeige {
    pub id: i64,
    pub art: String,
    pub etikett: String,
    pub ton: String,
    pub titel: String,
    pub text: String,
    /// „Rückgabe bis 21.01.2027“
    pub frist: Option<String>,
    /// `offen` oder `schreiben` (Entwurf wurde schon erstellt).
    pub status: String,
    pub vertrag_id: Option<i64>,
    pub umsatz_id: i64,
    /// Vorbelegung, um aus einer neuen Lastschrift einen Vertrag zu machen.
    pub vorlage: Option<VertragEingabe>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForderungEingabe {
    pub id: Option<i64>,
    pub name: String,
    pub gegenpartei: String,
    pub betrag: String,
    pub konto_id: Option<i64>,
    pub vertrag_id: Option<i64>,
    pub entstanden: String,
    pub faellig: String,
    pub suchtext: String,
    pub notiz: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BuchungZeile {
    pub umsatz_id: i64,
    pub datum: String,
    pub betrag: BetragAnzeige,
    pub text: String,
    /// „vorgemerkt“, „von Hand zugeordnet“ oder leer.
    pub zusatz: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ForderungZeile {
    pub id: i64,
    pub name: String,
    pub unter: String,
    pub anspruch: BetragAnzeige,
    pub eingegangen: BetragAnzeige,
    pub offen: Kennzahl,
    pub status: Pille,
    pub offen_noch: bool,
    pub eingaenge: Vec<BuchungZeile>,
    /// Geldeingänge, die sich von Hand zuordnen lassen.
    pub moegliche: Vec<BuchungZeile>,
    pub eingabe: ForderungEingabe,
}

#[derive(Clone, Debug, Serialize)]
pub struct VertraegeAnsicht {
    pub kennzahlen: Vec<Kennzahl>,
    pub gruppen: Vec<Gruppe>,
    pub hinweise: Vec<HinweisAnzeige>,
    pub forderungen: Vec<ForderungZeile>,
    /// Dokumente der Art „Vertrag“, zu denen es noch keinen Vertrag gibt.
    pub dokumente_warten: Vec<Wahl>,
    pub konten: Vec<Wahl>,
    pub planposten: Vec<Wahl>,
    /// Alle abgelegten Dokumente, zum Verknüpfen.
    pub dokumente: Vec<Wahl>,
    pub leer: String,
    pub neu: VertragEingabe,
    pub neue_forderung: ForderungEingabe,
    /// Auswahl „Gruppe“ im Formular – dieselbe Liste wie die Vertragsvorschläge.
    pub gruppen_wahl: Vec<GruppeWahl>,
    /// Auswahl „Wie oft“ im Formular (Texte aus `plan::Rhythmus::wahl_text`).
    pub rhythmen: Vec<plan::RhythmusWahl>,
}

/// **Belastung im Jahr** eines Vertrags bei gleichbleibender Rate: Rate × Zahlungen im Jahr.
pub fn im_jahr(v: &Vertrag, heute: Tag) -> Cent {
    Cent::new(v.rate_am(heute).als_cent() * v.zahlungen_im_jahr())
}

/// Kaufmännisch gerundetes Zwölftel.
/// Dieselbe Zahl als Kennzahl mit Rechenweg – für die Einzelheiten und den Vergleich der Versicherungen.
pub fn im_jahr_kennzahl(v: &Vertrag, heute: Tag) -> Kennzahl {
    let jahr = im_jahr(v, heute);
    Kennzahl {
        schluessel: schluessel::im_jahr(v.id),
        titel: format!("{} im Jahr", v.name),
        betrag: jahr.into(),
        rechenweg: vec![RechenZeile {
            text: format!(
                "{} × {}",
                v.rate_am(heute).anzeigen(),
                v.zahlungen_im_jahr()
            ),
            betrag: jahr.into(),
        }],
        untertitel: None,
    }
}

fn zwoelftel(jahr: Cent) -> Cent {
    Cent::new((jahr.als_cent() * 2 + 12) / 24)
}

pub(super) fn monat_kurz(tag: Tag) -> String {
    format!("{:02}/{}", tag.month() as u8, tag.year())
}

fn bezahlt_text(v: &Vertrag) -> &'static str {
    if v.art.mit_tilgung() {
        "abgezahlt"
    } else {
        "beendet"
    }
}

fn zeile_unter(v: &Vertrag, heute: Tag) -> String {
    let mut teile = vec![v.rhythmus.anzeige().to_string()];
    match (v.status, v.beendet_zum) {
        (Status::Abgezahlt, Some(z)) => {
            return format!("{} am {}", bezahlt_text(v), datum::anzeigen(z));
        }
        (Status::Gekuendigt, Some(z)) => {
            teile.push(format!("gekündigt zum {}", datum::anzeigen(z)));
            return teile.join(" · ");
        }
        _ => {}
    }
    if let Some(ende) = v.ende() {
        teile.push(if v.art.mit_tilgung() {
            format!("letzte Rate {}", monat_kurz(ende))
        } else {
            format!("bis {}", monat_kurz(ende))
        });
    } else if let Some((bis, _, _)) = fristen::naechste_kuendigung(v, heute) {
        teile.push(format!("Kündigung bis {}", datum::anzeigen(bis)));
    } else if v.rhythmus != Rhythmus::Monatlich
        && let Some(t) = v.naechster_termin(heute)
    {
        teile.push(format!("nächste am {}", datum::anzeigen(t.datum)));
    }
    teile.join(" · ")
}

fn zeile_pille(
    h: &Haushalt,
    v: &Vertrag,
    hinweise: &[waechter::Hinweis],
    heute: Tag,
) -> Ergebnis<Option<Pille>> {
    if let Some(w) = hinweise
        .iter()
        .find(|w| w.vertrag_id == Some(v.id) && w.status == HinweisStatus::Offen)
    {
        return Ok(Some(match (w.art, w.alt, w.neu) {
            (HinweisArt::Preis, Some(alt), Some(neu)) => pille(
                format!(
                    "+{} im Jahr",
                    waechter::mehrkosten_im_jahr(neu - alt, w.abstand_monate.unwrap_or(0))
                        .anzeigen()
                ),
                "achtung",
            ),
            (HinweisArt::Doppelt, _, _) => pille("doppelt abgebucht?", "wichtig"),
            _ => pille(w.art.etikett(), "achtung"),
        }));
    }
    if v.status != Status::Laeuft {
        return Ok(None);
    }
    let j = zahlungen::jahressicht(h, v, heute.year(), heute)?;
    if j.unterschied != Cent::NULL {
        return Ok(Some(pille(
            zahlungen::unterschied_text(j.unterschied),
            if j.unterschied > Cent::NULL {
                "wichtig"
            } else {
                "achtung"
            },
        )));
    }
    if j.termine.iter().any(|t| t.zustand == Zustand::Fehlt) {
        return Ok(Some(pille("Abbuchung fehlt", "achtung")));
    }
    let vorlauf = fristen::vorlauf_tage(h)?;
    if let Some(f) = fristen::fristen(h, v, heute)?.into_iter().find(|f| {
        (f.datum - heute).whole_days() <= vorlauf.max(120) && f.art != FristArt::Kuendigung
    }) {
        return Ok(Some(pille(
            format!("{} {}", f.art.anzeige(), datum::anzeigen(f.datum)),
            "info",
        )));
    }
    Ok(None)
}

pub(super) fn wahl_liste(h: &Haushalt, sql: &str) -> Ergebnis<Vec<Wahl>> {
    let mut stmt = h.conn.prepare(sql)?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Wahl {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

fn buchung_zeile(
    umsatz_id: i64,
    tag: Tag,
    betrag: Cent,
    gegenpartei: &str,
    zweck: &str,
    zusatz: &str,
) -> BuchungZeile {
    let text = [gegenpartei.trim(), zweck.trim()]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    BuchungZeile {
        umsatz_id,
        datum: datum::anzeigen(tag),
        betrag: betrag.into(),
        text,
        zusatz: zusatz.into(),
    }
}

fn forderung_zeile(h: &Haushalt, f: &Forderung, heute: Tag) -> Ergebnis<ForderungZeile> {
    let a = &f.angaben;
    let mut unter = vec![];
    if !a.gegenpartei.is_empty() {
        unter.push(a.gegenpartei.clone());
    }
    unter.push(format!("seit {}", datum::anzeigen(a.entstanden)));
    if let Some(faellig) = a.faellig {
        unter.push(format!("erwartet bis {}", datum::anzeigen(faellig)));
    }
    let offen = f.offen();
    let status = match f.status {
        forderungen::Status::Erledigt => pille("vollständig eingegangen", "gut"),
        forderungen::Status::Aufgegeben => pille("aufgegeben", "neutral"),
        forderungen::Status::Offen if a.faellig.is_some_and(|t| t < heute) => {
            pille(format!("{} überfällig", offen.anzeigen()), "wichtig")
        }
        forderungen::Status::Offen => pille(format!("{} offen", offen.anzeigen()), "achtung"),
    };
    // Geldeingänge der letzten Zeit auf dem erwarteten Konto, die noch nirgends angerechnet sind.
    let mut moegliche = Vec::new();
    if f.status == forderungen::Status::Offen {
        let mut stmt = h
            .conn
            .prepare("SELECT umsatz_id FROM forderung_eingang WHERE forderung_id IS NOT NULL")?;
        let vergeben: Vec<i64> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        moegliche = super::buchungen(h, None)?
            .into_iter()
            .rev()
            .filter(|b| {
                b.betrag > Cent::NULL
                    && !b.umbuchung
                    && !vergeben.contains(&b.id)
                    && b.datum >= a.entstanden
                    && a.konto_id.is_none_or(|k| k == b.konto_id)
            })
            .take(8)
            .map(|b| buchung_zeile(b.id, b.datum, b.betrag, &b.gegenpartei, &b.zweck, ""))
            .collect();
    }
    Ok(ForderungZeile {
        id: f.id,
        name: a.name.clone(),
        unter: unter.join(" · "),
        anspruch: a.betrag.into(),
        eingegangen: f.eingegangen().into(),
        offen: f.offen_kennzahl(),
        status,
        offen_noch: f.status == forderungen::Status::Offen,
        eingaenge: f
            .eingaenge
            .iter()
            .map(|e| {
                buchung_zeile(
                    e.umsatz_id,
                    e.datum,
                    e.angerechnet,
                    &e.gegenpartei,
                    &e.zweck,
                    if e.angerechnet != e.betrag {
                        "nur zum Teil angerechnet"
                    } else {
                        ""
                    },
                )
            })
            .collect(),
        moegliche,
        eingabe: ForderungEingabe {
            id: Some(f.id),
            name: a.name.clone(),
            gegenpartei: a.gegenpartei.clone(),
            betrag: a.betrag.zahl(),
            konto_id: a.konto_id,
            vertrag_id: a.vertrag_id,
            entstanden: datum::anzeigen(a.entstanden),
            faellig: a.faellig.map(datum::anzeigen).unwrap_or_default(),
            suchtext: a.suchtext.clone(),
            notiz: a.notiz.clone(),
        },
    })
}

/// Speichert das Formular einer Erstattung.
pub fn forderung_speichern(h: &Haushalt, e: &ForderungEingabe) -> Ergebnis<i64> {
    let angaben = NeueForderung {
        name: e.name.clone(),
        gegenpartei: e.gegenpartei.clone(),
        betrag: betrag_lesen(&e.betrag)?,
        konto_id: e.konto_id,
        vertrag_id: e.vertrag_id,
        entstanden: tag_lesen(&e.entstanden, "seit")?,
        faellig: tag_wenn(&e.faellig, "erwartet bis")?,
        suchtext: e.suchtext.clone(),
        notiz: e.notiz.clone(),
    };
    match e.id {
        Some(id) => {
            forderungen::aendern(h, id, &angaben)?;
            Ok(id)
        }
        None => forderungen::anlegen(h, &angaben),
    }
}

fn hinweis_anzeige(w: &waechter::Hinweis) -> HinweisAnzeige {
    let vorlage =
        (w.art == HinweisArt::NeueLastschrift && w.vertrag_id.is_none()).then(|| VertragEingabe {
            name: w.gegenpartei.clone(),
            anbieter: w.gegenpartei.clone(),
            rate: w.betrag.zahl(),
            ..leere_eingabe(w.konto_id, w.datum)
        });
    HinweisAnzeige {
        id: w.id,
        art: w.art.als_text().into(),
        etikett: w.art.etikett().into(),
        ton: if w.art == HinweisArt::Doppelt {
            "wichtig"
        } else {
            "achtung"
        }
        .into(),
        titel: w.titel.clone(),
        text: w.text.clone(),
        frist: w
            .frist
            .map(|f| format!("Rückgabe bis {}", datum::anzeigen(f))),
        status: match w.status {
            HinweisStatus::Schreiben => "schreiben",
            _ => "offen",
        }
        .into(),
        vertrag_id: w.vertrag_id,
        umsatz_id: w.umsatz_id,
        vorlage,
    }
}

/// Die Liste des Bereichs Verträge. Aktualisiert vorher die Fristen-Aufgaben (nicht, wenn die
/// Datei nur zum Ansehen geöffnet ist).
pub fn uebersicht(h: &Haushalt, heute: Tag) -> Ergebnis<VertraegeAnsicht> {
    if !h.ist_nur_lesend() {
        fristen::aufgaben_aktualisieren(h, heute)?;
    }
    let alle = super::alle(h)?;
    let hinweise = waechter::hinweise(h)?;
    // Review 3: dieselben Gruppen wie die Vertragsvorschläge (`vertraege::gruppe`), dann „Beendet“.
    let mut gruppen: Vec<Gruppe> = VertragGruppe::VERTRAEGE
        .iter()
        .map(|g| (g.kennung(), g.titel()))
        .chain(std::iter::once(("beendet", "Beendet")))
        .map(|(kennung, titel)| Gruppe {
            kennung: kennung.into(),
            titel: titel.into(),
            summe: None,
            zeilen: Vec::new(),
        })
        .collect();
    let beendet = VertragGruppe::VERTRAEGE.len();
    let mut summen: Vec<Vec<RechenZeile>> = vec![Vec::new(); beendet];
    let mut gesamt = Cent::NULL;
    let mut gesamt_weg = Vec::new();
    for v in &alle {
        let laeuft = v.aktiv_am(heute);
        let stelle = if !laeuft {
            beendet
        } else {
            VertragGruppe::VERTRAEGE
                .iter()
                .position(|g| *g == v.gruppe())
                .unwrap_or(beendet - 1)
        };
        if laeuft {
            let jahr = im_jahr(v, heute);
            let zeile = RechenZeile {
                text: format!(
                    "{}: {} × {}",
                    v.name,
                    v.rate_am(heute).anzeigen(),
                    v.zahlungen_im_jahr()
                ),
                betrag: jahr.into(),
            };
            summen[stelle].push(zeile.clone());
            gesamt_weg.push(zeile);
            gesamt += jahr;
        }
        gruppen[stelle].zeilen.push(VertragZeile {
            id: v.id,
            name: v.name.clone(),
            unter: zeile_unter(v, heute),
            betrag: v.rate_am(heute).into(),
            pille: zeile_pille(h, v, &hinweise, heute)?,
        });
    }
    for (i, weg) in summen.into_iter().enumerate() {
        let summe: Cent = weg.iter().map(|z| Cent::new(z.betrag.cent)).sum();
        gruppen[i].summe = Some(Kennzahl {
            schluessel: schluessel::jahresbelastung_gruppe(&gruppen[i].kennung),
            titel: format!("{} im Jahr", gruppen[i].titel),
            betrag: summe.into(),
            rechenweg: weg,
            untertitel: None,
        });
    }
    gruppen.retain(|g| !g.zeilen.is_empty());
    let mut kennzahlen = Vec::new();
    if !alle.is_empty() {
        let monat = zwoelftel(gesamt);
        kennzahlen.push(Kennzahl {
            schluessel: schluessel::MONATSBELASTUNG.into(),
            titel: "Verträge im Monat".into(),
            betrag: monat.into(),
            rechenweg: vec![RechenZeile {
                text: "Belastung im Jahr ÷ 12 (auf den Cent gerundet)".into(),
                betrag: monat.into(),
            }],
            untertitel: Some("im Schnitt, bei gleichbleibenden Raten".into()),
        });
        kennzahlen.push(Kennzahl {
            schluessel: schluessel::JAHRESBELASTUNG.into(),
            titel: "Verträge im Jahr".into(),
            betrag: gesamt.into(),
            rechenweg: gesamt_weg,
            untertitel: Some("Rate × Zahlungen im Jahr".into()),
        });
    }
    let forderungen_alle = forderungen::alle(h)?;
    if forderungen_alle
        .iter()
        .any(|f| f.status == forderungen::Status::Offen)
    {
        kennzahlen.push(forderungen::summe_kennzahl(h)?);
    }
    let konten = wahl_liste(
        h,
        "SELECT id, name FROM konto WHERE aktiv = 1 ORDER BY sortierung, id",
    )?;
    let erstes_konto = konten.first().map_or(0, |k| k.id);
    Ok(VertraegeAnsicht {
        kennzahlen,
        gruppen,
        hinweise: hinweise.iter().map(hinweis_anzeige).collect(),
        forderungen: forderungen_alle
            .iter()
            .map(|f| forderung_zeile(h, f, heute))
            .collect::<Ergebnis<_>>()?,
        dokumente_warten: super::wartende_dokumente(h)?
            .into_iter()
            .map(|(id, name)| Wahl { id, name })
            .collect(),
        konten,
        planposten: wahl_liste(
            h,
            "SELECT p.id, p.name || ' (' || k.name || ')' FROM planposten p
             JOIN konto k ON k.id = p.konto_id
             WHERE p.richtung = 'ausgabe' AND p.art = 'fest' ORDER BY p.name, p.id",
        )?,
        dokumente: wahl_liste(
            h,
            "SELECT id, dateiname FROM dokument ORDER BY eingegangen DESC, id DESC LIMIT 200",
        )?,
        leer: "Noch keine Verträge. Mit „Vertrag anlegen“ kommen Kredit, Versicherung oder Abo dazu – das Programm prüft dann jede Abbuchung dagegen.".into(),
        neu: leere_eingabe(erstes_konto, heute),
        gruppen_wahl: vertrag_gruppe::wahl(),
        rhythmen: Rhythmus::wahl(true),
        neue_forderung: ForderungEingabe {
            id: None,
            name: String::new(),
            gegenpartei: String::new(),
            betrag: String::new(),
            konto_id: None,
            vertrag_id: None,
            entstanden: datum::anzeigen(heute),
            faellig: String::new(),
            suchtext: String::new(),
            notiz: String::new(),
        },
    })
}

// ── Einzelheiten ────────────────────────────────────────────────────────────────────────────

/// Eine Kachel im Kopf der Einzelheiten. Geldwerte haben eine Kennzahl mit Rechenweg.
#[derive(Clone, Debug, Serialize)]
pub struct Kachel {
    pub titel: String,
    pub wert: String,
    pub unter: String,
    pub kennzahl: Option<Kennzahl>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Angabe {
    pub name: String,
    pub wert: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TerminZeile {
    /// „15.11.2026“
    pub faellig: String,
    pub soll: BetragAnzeige,
    /// Fehlt, solange nichts belastet wurde.
    pub ist: Option<BetragAnzeige>,
    pub zustand: Pille,
    pub buchungen: Vec<BuchungZeile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ZahlungenAnsicht {
    pub jahr: i32,
    /// Jahre, die sich ansehen lassen.
    pub jahre: Vec<i32>,
    pub soll: BetragAnzeige,
    pub ist: BetragAnzeige,
    pub unterschied: Kennzahl,
    /// Ehrlicher Hinweis zum Datenstand, z. B. ab wann das Programm das Konto kennt.
    pub hinweis: String,
    pub zeilen: Vec<TerminZeile>,
    pub ohne_termin: Vec<BuchungZeile>,
    /// Buchungen auf dem Konto, die sich von Hand zuordnen lassen.
    pub moegliche: Vec<BuchungZeile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TilgungZeile {
    pub nr: usize,
    pub datum: String,
    pub rate: BetragAnzeige,
    pub zins: BetragAnzeige,
    pub tilgung: BetragAnzeige,
    pub gebuehr: BetragAnzeige,
    pub rest: BetragAnzeige,
    /// Schon fällig gewesen.
    pub vorbei: bool,
    /// Die nächste Rate.
    pub naechste: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TilgungAnsicht {
    /// Ergebnis der Prüfung gegen die Vertragszahlen.
    pub pruefung: Pille,
    pub mit_gebuehr: bool,
    pub zeilen: Vec<TilgungZeile>,
    pub summe_rate: BetragAnzeige,
    pub summe_zins: BetragAnzeige,
    pub summe_gebuehr: BetragAnzeige,
    pub summe_tilgung: BetragAnzeige,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantenEingabe {
    /// „2.000,00“; leer = ohne Sondertilgung.
    pub sondertilgung: String,
    /// Wechselkosten laut Vertrag oder Angebot; leer = gesetzliche Obergrenze annehmen.
    pub kosten: String,
    /// Sollzins eines neuen Kredits, z. B. „3,90“; leer = nicht umschulden.
    pub neuer_zins: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct VarianteZeile {
    pub kennung: String,
    pub titel: String,
    pub unter: String,
    /// „25“ oder „–“
    pub raten: String,
    pub zinsen: Kennzahl,
    pub kosten: Option<BetragAnzeige>,
    pub ersparnis: Option<Kennzahl>,
    pub bewertung: Pille,
}

#[derive(Clone, Debug, Serialize)]
pub struct VariantenAnsicht {
    /// „01.12.2026“
    pub stichtag: String,
    pub restschuld: BetragAnzeige,
    pub eingabe: VariantenEingabe,
    pub zeilen: Vec<VarianteZeile>,
    /// Grenze der Wechselkosten und Tragbarkeit als Sätze.
    pub saetze: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FristEingabe {
    pub id: Option<i64>,
    pub vertrag_id: i64,
    /// `angebot`, `kuendigung`, `zinsbindung`, `null_prozent` oder `sonstiges`.
    pub art: String,
    pub datum: String,
    pub titel: String,
    pub dokument_id: Option<i64>,
    pub fundstelle: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FristAnzeige {
    pub etikett: String,
    pub datum: String,
    pub text: String,
    pub fundstelle: String,
    pub dokument_id: Option<i64>,
    pub dokument: Option<String>,
    pub ton: String,
    /// Nur bei Fristen von Hand: zum Ändern und Löschen.
    pub eingabe: Option<FristEingabe>,
}

#[derive(Clone, Debug, Serialize)]
pub struct KonditionAnzeige {
    pub id: i64,
    pub text: String,
    pub loeschbar: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct FreiAnsicht {
    pub titel: String,
    pub text: String,
    /// Leer, wenn schon entschieden oder noch nichts zu entscheiden ist.
    pub antworten: Vec<Antwort>,
}

#[derive(Clone, Debug, Serialize)]
pub struct VertragDetail {
    pub id: i64,
    /// „Autokredit · Autobank Muster“
    pub titel: String,
    /// „Vertrag Nr. AK-218 · Belastung Girokonto Tom“
    pub unter: String,
    pub status: Pille,
    pub laeuft: bool,
    pub kacheln: Vec<Kachel>,
    /// Ein Satz zum Abgleich Vertrag ↔ Abbuchung.
    pub abgleich: Pille,
    pub plan: String,
    pub angaben: Vec<Angabe>,
    pub zahlungen: ZahlungenAnsicht,
    pub tilgungsplan: Option<TilgungAnsicht>,
    /// Warum es keinen Tilgungsplan gibt, obwohl es ein Kredit ist.
    pub tilgung_fehlt: Option<String>,
    pub varianten: Option<VariantenAnsicht>,
    pub fristen: Vec<FristAnzeige>,
    pub konditionen: Vec<KonditionAnzeige>,
    pub historie: Vec<String>,
    pub dokumente: Vec<Wahl>,
    pub frei: Option<FreiAnsicht>,
    pub eingabe: VertragEingabe,
    pub neue_frist: FristEingabe,
}

fn zustand_pille(z: Zustand, unterschied: Cent) -> Pille {
    match z {
        Zustand::VorBeginn => pille("vor Beginn der Aufzeichnung", "neutral"),
        Zustand::Kommt => pille("kommt", "neutral"),
        Zustand::Offen => pille("noch nicht abgebucht", "info"),
        Zustand::Fehlt => pille("fehlt", "achtung"),
        Zustand::Stimmt => pille("wie im Vertrag", "gut"),
        Zustand::ZuViel => pille(format!("{} zu viel", unterschied.anzeigen()), "wichtig"),
        Zustand::ZuWenig => pille(
            format!("{} zu wenig", unterschied.betrag().anzeigen()),
            "achtung",
        ),
    }
}

fn zahlung_zeile(z: &zahlungen::Zahlung) -> BuchungZeile {
    buchung_zeile(
        z.umsatz_id,
        z.datum,
        z.betrag,
        &z.gegenpartei,
        &z.zweck,
        match (z.vorgemerkt, z.von_hand) {
            (true, _) => "vorgemerkt",
            (false, true) => "von Hand zugeordnet",
            _ => "",
        },
    )
}

fn zahlungen_ansicht(
    h: &Haushalt,
    v: &Vertrag,
    j: &Jahressicht,
    heute: Tag,
) -> Ergebnis<ZahlungenAnsicht> {
    let erstes = v
        .erste_faelligkeit
        .year()
        .max(j.beobachtet_ab.year())
        .min(heute.year());
    let letztes = v
        .ende()
        .map_or(heute.year(), |e| e.year().min(heute.year()));
    let mut hinweis = String::new();
    if v.erste_faelligkeit < j.beobachtet_ab {
        hinweis = format!(
            "Das Programm kennt das Konto ab dem {}. Frühere Termine lassen sich nicht prüfen.",
            datum::anzeigen(j.beobachtet_ab)
        );
    }
    Ok(ZahlungenAnsicht {
        jahr: j.jahr,
        jahre: (erstes..=letztes.max(erstes)).collect(),
        soll: j.soll_vergleich.into(),
        ist: j.ist.into(),
        unterschied: zahlungen::unterschied_kennzahl(v, j),
        hinweis,
        zeilen: j
            .termine
            .iter()
            .map(|t| TerminZeile {
                faellig: datum::anzeigen(t.datum),
                soll: t.soll.into(),
                ist: (!t.zahlungen.is_empty()).then(|| t.ist.into()),
                zustand: zustand_pille(t.zustand, t.ist - t.soll),
                buchungen: t.zahlungen.iter().map(zahlung_zeile).collect(),
            })
            .collect(),
        ohne_termin: j.ohne_termin.iter().map(zahlung_zeile).collect(),
        moegliche: zahlungen::moegliche(h, v, heute)?
            .iter()
            .map(|b| buchung_zeile(b.id, b.datum, b.betrag, &b.gegenpartei, &b.zweck, ""))
            .collect(),
    })
}

fn tilgung_ansicht(v: &Vertrag, plan: &[tilgung::Rate], heute: Tag) -> TilgungAnsicht {
    let naechste = plan.iter().find(|z| z.datum >= heute).map(|z| z.nr);
    let letzte = plan.last();
    let pruefung = match (v.schlussrate, letzte) {
        (Some(vertrag), Some(l)) if vertrag == l.rate => pille(
            format!(
                "Geprüft gegen den Vertrag: {} Raten, die letzte am {} über {} – stimmt.",
                plan.len(),
                datum::anzeigen(l.datum),
                l.rate.anzeigen()
            ),
            "gut",
        ),
        (Some(vertrag), Some(l)) => pille(
            format!(
                "Laut Vertrag ist die letzte Rate {}, gerechnet sind {} am {} (Unterschied {}). Bitte Darlehensbetrag, Zins, Rate und erste Fälligkeit prüfen.",
                vertrag.anzeigen(),
                l.rate.anzeigen(),
                datum::anzeigen(l.datum),
                (vertrag - l.rate).betrag().anzeigen()
            ),
            "achtung",
        ),
        (None, Some(l)) => pille(
            format!(
                "Gerechnet: {} Raten, die letzte am {} über {}. Zum Prüfen die Schlussrate aus dem Vertrag eintragen.",
                plan.len(),
                datum::anzeigen(l.datum),
                l.rate.anzeigen()
            ),
            "neutral",
        ),
        _ => pille("Kein Tilgungsplan.", "neutral"),
    };
    let summe = |f: &dyn Fn(&tilgung::Rate) -> Cent| -> BetragAnzeige {
        plan.iter().map(f).sum::<Cent>().into()
    };
    TilgungAnsicht {
        pruefung,
        mit_gebuehr: plan.iter().any(|z| z.gebuehr != Cent::NULL),
        zeilen: plan
            .iter()
            .map(|z| TilgungZeile {
                nr: z.nr,
                datum: datum::anzeigen(z.datum),
                rate: z.rate.into(),
                zins: z.zins.into(),
                tilgung: z.tilgung.into(),
                gebuehr: z.gebuehr.into(),
                rest: z.rest.into(),
                vorbei: z.datum < heute,
                naechste: Some(z.nr) == naechste,
            })
            .collect(),
        summe_rate: summe(&|z| z.rate),
        summe_zins: summe(&|z| z.zins),
        summe_gebuehr: summe(&|z| z.gebuehr),
        summe_tilgung: summe(&|z| z.tilgung),
    }
}

/// Vorschlag für die Sondertilgung, solange nichts eingegeben ist: 1.000 €, höchstens die halbe Restschuld.
fn vorschlag_sondertilgung(rest: Cent) -> Cent {
    Cent::new(100_000.min(rest.als_cent() / 2))
}

/// **Varianten zum Stichtag** für einen Vertrag mit Tilgungsplan. Stichtag ist die nächste Rate.
pub fn varianten(
    h: &Haushalt,
    v: &Vertrag,
    eingabe: Option<&VariantenEingabe>,
    heute: Tag,
) -> Ergebnis<Option<VariantenAnsicht>> {
    let Some(d) = v.darlehen_angaben() else {
        return Ok(None);
    };
    if v.status == Status::Abgezahlt {
        return Ok(None);
    }
    // Erst ohne Wünsche: Restschuld am Stichtag, daraus der Vorschlag.
    let Some(basis) = tilgung::varianten(&d, heute, &Wuensche::default())? else {
        return Ok(None);
    };
    let eingabe = match eingabe {
        Some(e) => e.clone(),
        None => VariantenEingabe {
            sondertilgung: vorschlag_sondertilgung(basis.restschuld).zahl(),
            kosten: String::new(),
            neuer_zins: String::new(),
        },
    };
    let w = Wuensche {
        sondertilgung: betrag_wenn(&eingabe.sondertilgung)?.filter(|b| *b > Cent::NULL),
        kosten: betrag_wenn(&eingabe.kosten)?,
        neuer_zins: if eingabe.neuer_zins.trim().is_empty() {
            None
        } else {
            Some(tilgung::zins_lesen(&eingabe.neuer_zins)?)
        },
    };
    let Some(ergebnis) = tilgung::varianten(&d, heute, &w)? else {
        return Ok(None);
    };
    let weiter = ergebnis.liste[0].clone();
    let stichtag = datum::anzeigen(ergebnis.stichtag);
    let konto = super::konto_name(h, v.konto_id)?;
    let mut saetze = Vec::new();
    let mut zeilen = Vec::new();
    for x in &ergebnis.liste {
        let art = x.art.als_text();
        let (titel, unter) = match x.art {
            VarianteArt::Weiterzahlen => ("Weiterzahlen".to_string(), "wie vereinbart".to_string()),
            VarianteArt::Sondertilgen => (
                format!("Sondertilgung {}", x.einmalig.anzeigen()),
                match x.letzte_rate {
                    Some(l) => format!(
                        "am {stichtag} zusätzlich · letzte Rate dann {}",
                        monat_kurz(l)
                    ),
                    None => format!("am {stichtag} zusätzlich"),
                },
            ),
            VarianteArt::Abloesen => (
                "Ablösen".to_string(),
                format!("{} am {stichtag} auf einmal", x.einmalig.anzeigen()),
            ),
            VarianteArt::Umschulden => (
                format!(
                    "Umschulden zu {}",
                    tilgung::zins_text(w.neuer_zins.unwrap_or_default())
                ),
                match x.letzte_rate {
                    Some(l) => format!("gleiche Rate · letzte Rate {}", monat_kurz(l)),
                    None => "gleiche Rate".to_string(),
                },
            ),
        };
        let zinsen = Kennzahl {
            schluessel: schluessel::variante(v.id, art, "zinsen"),
            titel: format!("{titel}: Zinsen bis Ende"),
            betrag: x.zinsen.into(),
            rechenweg: vec![RechenZeile {
                text: format!(
                    "Zinsen und Gebühren von {} nach dem {stichtag}",
                    mehrzahl(x.raten, "Rate", "Raten")
                ),
                betrag: x.zinsen.into(),
            }],
            untertitel: None,
        };
        let ist_basis = x.art == VarianteArt::Weiterzahlen;
        let ersparnis = (!ist_basis).then(|| Kennzahl {
            schluessel: schluessel::variante(v.id, art, "ersparnis"),
            titel: format!("{titel}: Ersparnis"),
            betrag: x.ersparnis.into(),
            rechenweg: vec![
                RechenZeile {
                    text: "Zinsen, wenn alles bleibt".into(),
                    betrag: weiter.zinsen.into(),
                },
                RechenZeile {
                    text: "Zinsen mit dieser Variante".into(),
                    betrag: (-x.zinsen).into(),
                },
                RechenZeile {
                    text: if x.kosten_geschaetzt {
                        "Wechselkosten (gesetzliche Obergrenze angenommen)".into()
                    } else {
                        "Wechselkosten laut Eingabe".into()
                    },
                    betrag: (-x.kosten).into(),
                },
            ],
            untertitel: None,
        });
        let bewertung = if ist_basis {
            pille("Ausgangslage", "neutral")
        } else if x.ersparnis > Cent::NULL {
            pille("lohnt sich", "gut")
        } else {
            pille("lohnt sich nicht", "wichtig")
        };
        if !ist_basis {
            let was = match x.art {
                VarianteArt::Sondertilgen => "Die Sondertilgung",
                VarianteArt::Abloesen => "Ablösen",
                _ => "Umschulden",
            };
            saetze.push(if x.grenze > Cent::NULL {
                format!(
                    "{was} lohnt sich, solange die Wechselkosten unter {} bleiben.",
                    x.grenze.anzeigen()
                )
            } else {
                format!("{was} spart keine Zinsen – es lohnt sich bei keinen Wechselkosten.")
            });
        }
        zeilen.push(VarianteZeile {
            kennung: art.into(),
            titel,
            unter,
            raten: x.raten.to_string(),
            zinsen,
            kosten: (!ist_basis).then(|| x.kosten.into()),
            ersparnis,
            bewertung,
        });
    }
    // Tragbar? Niedrigster Stand des Belastungskontos in der Vorschau, minus Einmalzahlung.
    if plan::hat_plan(h)?
        && let Some(sonder) = ergebnis
            .liste
            .iter()
            .find(|x| x.art == VarianteArt::Sondertilgen)
    {
        let vorschau = prognose::erstellen(h, heute)?;
        if vorschau.konto(v.konto_id).is_some() {
            let tief = prognose::niedrigster_stand(&vorschau, Some(v.konto_id));
            let danach = tief.betrag - sonder.einmalig;
            saetze.push(if danach.ist_negativ() {
                format!(
                    "Vom Konto {konto} ist die Sondertilgung derzeit nicht tragbar: Der niedrigste Stand der nächsten {} Tage ({} am {}) fiele auf {}.",
                    prognose::TAGE,
                    tief.betrag.anzeigen(),
                    datum::anzeigen(tief.am),
                    danach.anzeigen()
                )
            } else {
                format!(
                    "Vom Konto {konto} ist die Sondertilgung tragbar: Der niedrigste Stand der nächsten {} Tage ({} am {}) bliebe bei {}.",
                    prognose::TAGE,
                    tief.betrag.anzeigen(),
                    datum::anzeigen(tief.am),
                    danach.anzeigen()
                )
            });
        }
    }
    saetze.push(
        "Die Entschädigung der Bank für vorzeitige Rückzahlung ist bei Verbraucherkrediten gesetzlich begrenzt: höchstens 1 % des vorzeitig gezahlten Betrags (0,5 % bei höchstens einem Jahr Restlaufzeit) und nie mehr als die entgangenen Zinsen. Maßgeblich ist der Vertrag. Das ist keine Rechtsberatung.".into(),
    );
    Ok(Some(VariantenAnsicht {
        stichtag,
        restschuld: ergebnis.restschuld.into(),
        eingabe,
        zeilen,
        saetze,
    }))
}

fn kacheln(v: &Vertrag, plan: Option<&[tilgung::Rate]>, heute: Tag) -> Vec<Kachel> {
    let mut liste = Vec::new();
    let naechster = v.naechster_termin(heute);
    let rate = v.rate_am(naechster.as_ref().map_or(heute, |t| t.datum));
    let tag_text = match v.rhythmus {
        Rhythmus::Monatlich => format!("am {}. jedes Monats", v.erste_faelligkeit.day()),
        Rhythmus::Einmalig => format!("am {}", datum::anzeigen(v.erste_faelligkeit)),
        r => match &naechster {
            Some(t) => format!("{}, nächste am {}", r.anzeige(), datum::anzeigen(t.datum)),
            None => r.anzeige().to_string(),
        },
    };
    if let Some(plan) = plan {
        let faellig: Vec<&tilgung::Rate> = plan.iter().filter(|z| z.datum <= heute).collect();
        let rest = faellig
            .last()
            .map_or(v.darlehen.unwrap_or_default(), |z| z.rest);
        let getilgt: Cent = faellig.iter().map(|z| z.tilgung).sum();
        liste.push(Kachel {
            titel: "Restschuld".into(),
            wert: rest.anzeigen(),
            unter: format!("nach Tilgungsplan, Stand {}", datum::anzeigen(heute)),
            kennzahl: Some(Kennzahl {
                schluessel: schluessel::restschuld(v.id),
                titel: format!("Restschuld {}", v.name),
                betrag: rest.into(),
                rechenweg: vec![
                    RechenZeile {
                        text: "Darlehensbetrag".into(),
                        betrag: v.darlehen.unwrap_or_default().into(),
                    },
                    RechenZeile {
                        text: format!(
                            "Tilgung in {} bis {}",
                            mehrzahl(faellig.len(), "fälliger Rate", "fälligen Raten"),
                            datum::anzeigen(heute)
                        ),
                        betrag: (-getilgt).into(),
                    },
                ],
                untertitel: None,
            }),
        });
        let k = v.kondition_am(heute);
        liste.push(Kachel {
            titel: "Sollzins".into(),
            wert: tilgung::zins_text(k.zins),
            unter: match k.bindung_bis {
                Some(b) => format!("fest bis {}", datum::anzeigen(b)),
                None => "fest bis Laufzeitende".into(),
            },
            kennzahl: None,
        });
        liste.push(Kachel {
            titel: "Rate".into(),
            wert: rate.anzeigen(),
            unter: tag_text,
            kennzahl: None,
        });
        let offen: Vec<&tilgung::Rate> = plan.iter().filter(|z| z.datum > heute).collect();
        liste.push(Kachel {
            titel: "Offene Raten".into(),
            wert: offen.len().to_string(),
            unter: match plan.last().filter(|_| !offen.is_empty()) {
                Some(l) => format!(
                    "Schlussrate {} am {}",
                    v.schlussrate.unwrap_or(l.rate).anzeigen(),
                    datum::anzeigen(l.datum)
                ),
                None => "alle Raten fällig gewesen".into(),
            },
            kennzahl: None,
        });
        let zinsen: Cent = offen.iter().map(|z| z.zins + z.gebuehr).sum();
        liste.push(Kachel {
            titel: "Zinsen bis Ende".into(),
            wert: zinsen.anzeigen(),
            unter: "wenn alles bleibt".into(),
            kennzahl: Some(Kennzahl {
                schluessel: schluessel::zinsen_bis_ende(v.id),
                titel: format!("Zinsen bis Ende {}", v.name),
                betrag: zinsen.into(),
                rechenweg: vec![
                    RechenZeile {
                        text: format!(
                            "Zinsen in {}",
                            mehrzahl(offen.len(), "offener Rate", "offenen Raten")
                        ),
                        betrag: offen.iter().map(|z| z.zins).sum::<Cent>().into(),
                    },
                    RechenZeile {
                        text: "Gebühren".into(),
                        betrag: offen.iter().map(|z| z.gebuehr).sum::<Cent>().into(),
                    },
                ],
                untertitel: None,
            }),
        });
        return liste;
    }
    liste.push(Kachel {
        titel: if v.art == Art::Versicherung {
            "Beitrag".into()
        } else {
            "Rate".into()
        },
        wert: rate.anzeigen(),
        unter: tag_text,
        kennzahl: None,
    });
    let jahr = im_jahr(v, heute);
    liste.push(Kachel {
        titel: "Im Jahr".into(),
        wert: jahr.anzeigen(),
        unter: "bei gleichbleibender Rate".into(),
        kennzahl: Some(im_jahr_kennzahl(v, heute)),
    });
    liste.push(Kachel {
        titel: "Nächste Fälligkeit".into(),
        wert: naechster
            .as_ref()
            .map_or("–".to_string(), |t| datum::anzeigen(t.datum)),
        unter: naechster
            .as_ref()
            .map_or("keine mehr".to_string(), |t| t.soll.anzeigen()),
        kennzahl: None,
    });
    if let Some((bis, ablauf, _)) = fristen::naechste_kuendigung(v, heute) {
        liste.push(Kachel {
            titel: "Kündigung bis".into(),
            wert: datum::anzeigen(bis),
            unter: format!("zum {}", datum::anzeigen(ablauf)),
            kennzahl: None,
        });
    }
    liste
}

fn frist_ton(tage: i64, vorlauf: i64) -> &'static str {
    if tage <= 7 {
        "wichtig"
    } else if tage <= vorlauf {
        "achtung"
    } else {
        "neutral"
    }
}

/// Einzelheiten eines Vertrags. `jahr` wählt die Jahressicht (Standard: laufendes Jahr).
pub fn detail(
    h: &Haushalt,
    id: i64,
    jahr: Option<i32>,
    varianten_eingabe: Option<&VariantenEingabe>,
    heute: Tag,
) -> Ergebnis<VertragDetail> {
    let v = super::laden(h, id)?;
    let konto = super::konto_name(h, v.konto_id)?;
    let plan = v.tilgungsplan();
    let (plan_zeilen, tilgung_fehlt) = match plan {
        Some(Ok(p)) => (Some(p), None),
        Some(Err(grund)) => (None, Some(grund.to_string())),
        None if v.art.mit_tilgung() => (
            None,
            Some("Für den Tilgungsplan fehlt der Darlehensbetrag bzw. Kaufpreis.".to_string()),
        ),
        None => (None, None),
    };
    let jahr = jahr.unwrap_or_else(|| {
        // Ist der Vertrag schon beendet, das letzte Jahr mit Terminen.
        v.ende()
            .map_or(heute.year(), |e| e.year().min(heute.year()))
    });
    let j = zahlungen::jahressicht(h, &v, jahr, heute)?;
    let verglichen = j.termine.iter().filter(|t| !t.zahlungen.is_empty()).count();
    let abgleich = if j.unterschied != Cent::NULL {
        pille(
            format!(
                "Abgleich {}: {} – {} laut Vertrag, {} belastet.",
                j.jahr,
                zahlungen::unterschied_text(j.unterschied),
                j.soll_vergleich.anzeigen(),
                j.ist.anzeigen()
            ),
            if j.unterschied > Cent::NULL {
                "wichtig"
            } else {
                "achtung"
            },
        )
    } else if verglichen > 0 {
        pille(
            format!(
                "Abgleich {}: {} genau wie im Vertrag.",
                j.jahr,
                match verglichen {
                    1 => "1 Abbuchung".to_string(),
                    n => format!("{n} Abbuchungen"),
                }
            ),
            "gut",
        )
    } else {
        pille(
            format!("Abgleich {}: Noch keine Abbuchung zugeordnet.", j.jahr),
            "neutral",
        )
    };
    let status = match (v.status, v.beendet_zum) {
        (Status::Abgezahlt, Some(z)) => pille(
            format!("{} am {}", bezahlt_text(&v), datum::anzeigen(z)),
            "gut",
        ),
        (Status::Gekuendigt, Some(z)) => {
            pille(format!("gekündigt zum {}", datum::anzeigen(z)), "achtung")
        }
        _ if !v.aktiv_am(heute) => pille("beendet", "neutral"),
        _ => pille("läuft", "gut"),
    };
    let plan_satz = match v.planposten_id {
        Some(p) => {
            let posten = plan::posten_laden(h, p)?;
            let im_plan = crate::plan::termine::betrag_am(&posten, heute);
            let rate = v.rate_am(heute);
            let mut satz = format!(
                "Im Monatsplan als „{}“ ({} {}).",
                posten.name,
                im_plan.anzeigen(),
                posten.rhythmus.anzeige()
            );
            if im_plan != rate && v.aktiv_am(heute) {
                satz.push_str(&format!(
                    " Laut Vertrag sind es {} – bitte Plan oder Vertrag anpassen.",
                    rate.anzeigen()
                ));
            }
            satz
        }
        None => "Nicht im Monatsplan geführt.".to_string(),
    };
    let mut angaben = vec![
        Angabe {
            name: "Art".into(),
            wert: v.art.anzeige().into(),
        },
        Angabe {
            name: "Belastungskonto".into(),
            wert: konto.clone(),
        },
        Angabe {
            name: "Erste Fälligkeit".into(),
            wert: datum::anzeigen(v.erste_faelligkeit),
        },
    ];
    let mut angabe = |name: &str, wert: String| {
        if !wert.trim().is_empty() {
            angaben.push(Angabe {
                name: name.into(),
                wert,
            });
        }
    };
    angabe(
        "Letzte Fälligkeit",
        v.ende().map(datum::anzeigen).unwrap_or_default(),
    );
    angabe(
        if v.art == Art::Ratenkauf {
            "Kaufpreis"
        } else {
            "Darlehensbetrag"
        },
        v.darlehen.map(Cent::anzeigen).unwrap_or_default(),
    );
    angabe(
        "Laufzeit",
        match (v.laufzeit_bis, v.verlaengerung_monate) {
            (Some(l), Some(m)) => format!(
                "bis {}, verlängert sich um {}",
                datum::anzeigen(l),
                Einheit::Monate.anzeige(m)
            ),
            (Some(l), None) => format!("bis {}", datum::anzeigen(l)),
            _ => String::new(),
        },
    );
    angabe(
        "Kündigungsfrist",
        v.kuendigungsfrist
            .map(|(z, e)| format!("{} zum Ablauf", e.anzeige(z)))
            .unwrap_or_default(),
    );
    angabe("Gläubiger-ID", v.glaeubiger_id.clone());
    angabe("Mandat", v.mandatsreferenz.clone());
    angabe("IBAN des Anbieters", v.gegen_iban.clone());
    angabe("Erkennungstext", v.suchtext.clone());
    angabe("Notiz", v.notiz.clone());

    let vorlauf = fristen::vorlauf_tage(h)?;
    let mut fristen_liste = Vec::new();
    for f in fristen::fristen(h, &v, heute)? {
        let dokument: Option<String> = match f.dokument_id {
            Some(d) => h
                .conn
                .query_row(
                    "SELECT dateiname FROM dokument WHERE id = ?1",
                    params![d],
                    |r| r.get(0),
                )
                .optional()?,
            None => None,
        };
        fristen_liste.push(FristAnzeige {
            etikett: f.art.anzeige().into(),
            datum: datum::anzeigen(f.datum),
            text: f.text.clone(),
            fundstelle: f.fundstelle.clone(),
            dokument_id: f.dokument_id.filter(|_| dokument.is_some()),
            dokument,
            ton: frist_ton((f.datum - heute).whole_days(), vorlauf).into(),
            eingabe: f.id.map(|frist_id| FristEingabe {
                id: Some(frist_id),
                vertrag_id: v.id,
                art: f.art.als_text().into(),
                datum: datum::anzeigen(f.datum),
                titel: f.titel.clone(),
                dokument_id: f.dokument_id,
                fundstelle: f.fundstelle.clone(),
            }),
        });
    }
    let konditionen = v
        .konditionen
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let mut text = format!(
                "ab {}: {} {}",
                datum::anzeigen(k.gueltig_ab),
                k.rate.anzeigen(),
                v.rhythmus.anzeige()
            );
            if v.art.mit_tilgung() {
                text.push_str(&format!(", Sollzins {}", tilgung::zins_text(k.zins)));
            }
            if k.gebuehr != Cent::NULL {
                text.push_str(&format!(", Gebühr {} je Rate", k.gebuehr.anzeigen()));
            }
            if let Some(b) = k.bindung_bis {
                text.push_str(&format!(
                    ", {} bis {}",
                    if k.zins == 0 { "0 %" } else { "Zinsbindung" },
                    datum::anzeigen(b)
                ));
            }
            KonditionAnzeige {
                id: k.id,
                text,
                loeschbar: i > 0,
            }
        })
        .collect();
    let mut stmt = h.conn.prepare(
        "SELECT datum, text FROM vertrag_status WHERE vertrag_id = ?1 ORDER BY datum, id",
    )?;
    let historie: Vec<String> = stmt
        .query_map(params![id], |r| {
            let tag: String = r.get(0)?;
            let text: String = r.get(1)?;
            Ok(format!(
                "{} · {text}",
                datum::lesen(&tag).map(datum::anzeigen).unwrap_or(tag)
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut dokumente = Vec::new();
    for d in &v.dokumente {
        let name: Option<String> = h
            .conn
            .query_row(
                "SELECT dateiname FROM dokument WHERE id = ?1",
                params![d],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(name) = name {
            dokumente.push(Wahl { id: *d, name });
        }
    }
    // Frei werdende Rate: Ausblick bei laufenden Verträgen mit Ende, Frage nach der Schlussrate.
    let frei = match zahlungen::frei_vorschlag(h, &v)? {
        Some(vorschlag) if v.ende().is_some() => {
            let ende = v.ende().expect("gerade geprüft");
            let titel = format!(
                "Ab {} {} {} im Monat frei",
                vorschlag.ab.titel(),
                if v.status == Status::Abgezahlt {
                    "sind"
                } else {
                    "werden"
                },
                vorschlag.betrag.anzeigen()
            );
            let entschieden = zahlungen::frei_entscheidung(h, v.id)?;
            let mut antworten = Vec::new();
            let text = match (&entschieden, v.status) {
                (Some(satz), _) => satz.clone(),
                (None, Status::Abgezahlt) => {
                    if let Some((_, name)) = &vorschlag.reserve {
                        antworten.push(Antwort {
                            kennung: "reserve".into(),
                            text: format!("Auf {name} (Reserve)"),
                        });
                    }
                    if let Some((_, name)) = &vorschlag.kredit {
                        antworten.push(Antwort {
                            kennung: "kredit".into(),
                            text: format!("In {name} tilgen"),
                        });
                    }
                    antworten.push(Antwort {
                        kennung: "frei".into(),
                        text: "Frei lassen".into(),
                    });
                    format!(
                        "Die letzte Rate wurde am {} bezahlt. Vorgemerkt wird nur im Monatsplan – überweisen müssen Sie selbst.",
                        datum::anzeigen(ende)
                    )
                }
                _ => format!(
                    "Nach der letzten Rate am {}. Sobald sie gebucht ist, fragt das Programm, wohin das Geld gehen soll: Reserve, nächster Kredit oder frei.",
                    datum::anzeigen(ende)
                ),
            };
            (v.status != Status::Gekuendigt && (ende >= heute || v.status == Status::Abgezahlt))
                .then_some(FreiAnsicht {
                    titel,
                    text,
                    antworten,
                })
        }
        _ => None,
    };
    let mut titel = v.name.clone();
    if !v.anbieter.is_empty() {
        titel.push_str(&format!(" · {}", v.anbieter));
    }
    let unter = [
        (!v.referenz.is_empty()).then(|| format!("Vertrag Nr. {}", v.referenz)),
        Some(format!("Belastung {konto}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    Ok(VertragDetail {
        id: v.id,
        titel,
        unter,
        status,
        laeuft: v.status == Status::Laeuft,
        kacheln: kacheln(&v, plan_zeilen.as_deref(), heute),
        abgleich,
        plan: plan_satz,
        angaben,
        zahlungen: zahlungen_ansicht(h, &v, &j, heute)?,
        tilgungsplan: plan_zeilen
            .as_deref()
            .map(|p| tilgung_ansicht(&v, p, heute)),
        tilgung_fehlt,
        varianten: varianten(h, &v, varianten_eingabe, heute)?,
        fristen: fristen_liste,
        konditionen,
        historie,
        dokumente,
        frei,
        eingabe: eingabe_von(&v),
        neue_frist: FristEingabe {
            id: None,
            vertrag_id: v.id,
            art: FristArt::Angebot.als_text().into(),
            datum: String::new(),
            titel: String::new(),
            dokument_id: v.dokumente.first().copied(),
            fundstelle: String::new(),
        },
    })
}

/// Speichert eine Frist von Hand.
pub fn frist_speichern(h: &Haushalt, e: &FristEingabe, heute: Tag) -> Ergebnis<i64> {
    let art = FristArt::lesen(&e.art)
        .ok_or_else(|| Fehler::Ungueltig("Diese Art von Frist gibt es nicht.".into()))?;
    fristen::speichern(
        h,
        e.id,
        &NeueFrist {
            vertrag_id: e.vertrag_id,
            art,
            datum: tag_lesen(&e.datum, "Datum")?,
            titel: e.titel.clone(),
            dokument_id: e.dokument_id,
            fundstelle: e.fundstelle.clone(),
        },
        heute,
    )
}
