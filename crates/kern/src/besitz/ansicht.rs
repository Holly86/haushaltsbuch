//! Fertige Ansichten für den Bereich Besitz: Gegenstände mit Fristen, Seitenpanel, Belegarchiv.
//! Die Oberfläche zeigt nur an; alle Texte, Daten und Beträge kommen fertig von hier.

use super::fristen::{self, FristArt};
use super::{Kauf, KaufEingabe};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use crate::suche::{self, normalisieren};
use crate::{Ergebnis, Haushalt, eingang, einstellungen};
use rusqlite::{OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pille {
    pub text: String,
    /// `gut`, `achtung`, `info` oder `neutral`.
    pub ton: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wahl {
    pub wert: String,
    pub text: String,
}

fn wahl(wert: impl Into<String>, text: impl Into<String>) -> Wahl {
    Wahl {
        wert: wert.into(),
        text: text.into(),
    }
}

/// Klartext einer Dokumentart, z. B. „kassenbon“ → „Kassenbon“.
pub fn art_klartext(art: &str) -> &'static str {
    match art {
        "export" => "Export",
        "unbekannt" => "Art noch offen",
        _ => eingang::DOKUMENTARTEN
            .iter()
            .find(|(k, _)| *k == art)
            .map(|(_, t)| *t)
            .unwrap_or("Sonstiges"),
    }
}

// ───────────────────────── Gegenstände ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GegenstandZeile {
    pub id: i64,
    pub name: String,
    /// „Möbelhaus Nordwerk · privat · Serien-Nr.“
    pub unter: String,
    pub gekauft: String,
    pub preis: Option<BetragAnzeige>,
    /// Nächste Frist als Pille, z. B. „Rückgabe bis 04.12. · noch 4 Tage“.
    pub frist: Pille,
    /// Tag dieser Frist als „2026-12-04“, nur zum Sortieren der Liste; `None` ohne offene Frist.
    pub frist_bis: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BesitzAnsicht {
    pub nur_lesen: bool,
    pub gegenstaende: Vec<GegenstandZeile>,
    /// „6 Gegenstände · Fristen erscheinen 30 Tage vorher in „Zu erledigen““
    pub fuss: String,
    pub leer: String,
}

struct Vorlauf {
    frist: i64,
    widerruf: i64,
    land: String,
}

fn vorlauf(h: &Haushalt) -> Ergebnis<Vorlauf> {
    Ok(Vorlauf {
        frist: super::frist_vorlauf(h)?,
        widerruf: super::widerruf_vorlauf(h)?,
        land: einstellungen::lesen(h, "kalender.bundesland")?,
    })
}

impl Vorlauf {
    fn fuer(&self, art: FristArt) -> i64 {
        if art == FristArt::Widerruf {
            self.widerruf
        } else {
            self.frist
        }
    }
}

fn tag_kurz_oder_lang(tag: Tag, heute: Tag) -> String {
    if tag.year() == heute.year() {
        datum::anzeigen_kurz(tag)
    } else {
        datum::anzeigen(tag)
    }
}

/// Die nächste Frist eines Kaufs als Pille.
/// Nächste offene Frist als Pille und ihr Tag (zum Sortieren).
fn naechste_frist(k: &Kauf, heute: Tag, v: &Vorlauf) -> (Pille, Option<Tag>) {
    if k.rueckgabe.as_deref() == Some("zurueckgegeben") {
        return (
            Pille {
                text: "zurückgegeben".into(),
                ton: "neutral",
            },
            None,
        );
    }
    let mut offen: Vec<_> = k
        .fristen(&v.land)
        .into_iter()
        .filter(|f| f.ende.is_some_and(|e| e >= heute))
        .filter(|f| {
            f.art != FristArt::Widerruf
                || matches!(k.rueckgabe.as_deref(), None | Some("vorgemerkt"))
        })
        .collect();
    offen.sort_by_key(|f| f.ende);
    let Some(f) = offen.first() else {
        return (
            Pille {
                text: "Fristen abgelaufen".into(),
                ton: "neutral",
            },
            None,
        );
    };
    let ende = f.ende.expect("gefiltert");
    let (stand, achtung) = fristen::stand(f, heute, v.fuer(f.art));
    let name = if f.art == FristArt::Widerruf && k.rueckgabe.as_deref() == Some("vorgemerkt") {
        "Zurückschicken"
    } else {
        f.art.kurz()
    };
    let pille = if achtung {
        Pille {
            text: format!("{name} bis {} · {stand}", tag_kurz_oder_lang(ende, heute)),
            ton: "achtung",
        }
    } else {
        Pille {
            text: format!("{name} bis {}", datum::anzeigen(ende)),
            ton: "neutral",
        }
    };
    (pille, Some(ende))
}

fn unter(k: &Kauf) -> String {
    let mut teile = Vec::new();
    if !k.haendler.is_empty() {
        teile.push(k.haendler.clone());
    }
    if k.online {
        teile.push("online".into());
    }
    teile.push(
        if k.nutzung == "betrieb" {
            "Betrieb"
        } else {
            "privat"
        }
        .into(),
    );
    if !k.seriennummer.is_empty() {
        teile.push("Serien-Nr.".into());
    }
    match (k.zahlung.as_str(), k.preis) {
        ("wartet", None) => teile.push("Preis fehlt".into()),
        ("wartet", Some(_)) => teile.push("wartet auf Zahlung".into()),
        _ => {}
    }
    teile.join(" · ")
}

pub fn besitz(h: &Haushalt, heute: Tag) -> Ergebnis<BesitzAnsicht> {
    let v = vorlauf(h)?;
    let kaeufe = super::kaeufe(h)?;
    let gegenstaende: Vec<GegenstandZeile> = kaeufe
        .iter()
        .map(|k| {
            let (frist, bis) = naechste_frist(k, heute, &v);
            GegenstandZeile {
                id: k.id,
                name: k.name.clone(),
                unter: unter(k),
                gekauft: datum::anzeigen(k.kaufdatum),
                preis: k.preis.map(Into::into),
                frist,
                frist_bis: bis.map(datum::iso),
            }
        })
        .collect();
    let anzahl = match gegenstaende.len() {
        1 => "1 Gegenstand".to_string(),
        n => format!("{n} Gegenstände"),
    };
    Ok(BesitzAnsicht {
        nur_lesen: h.ist_nur_lesend(),
        fuss: format!(
            "{anzahl} · Fristen erscheinen {} Tage vorher in „Zu erledigen“, die Rückgabe {} Tage vorher",
            v.frist, v.widerruf
        ),
        leer: "Noch keine Gegenstände. Kassenbons und Rechnungen im Eingang werden hier zu Gegenständen mit Fristen – oder oben von Hand erfassen.".into(),
        gegenstaende,
    })
}

// ───────────────────────── Seitenpanel ─────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Angabe {
    pub name: String,
    pub wert: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FristZeile {
    pub art: String,
    pub titel: String,
    /// „04.12.2026“ oder „–“.
    pub datum: String,
    pub pille: Pille,
    /// „Wie gerechnet?“ in Sätzen.
    pub rechenweg: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PositionZeile {
    pub text: String,
    pub betrag: BetragAnzeige,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BelegKnopf {
    pub dokument_id: i64,
    /// „Kassenbon (PDF)“
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZahlungAnzeige {
    pub text: String,
    pub ton: &'static str,
    /// Verknüpfte Buchung (Sprung „Zahlung 20.11. →“).
    pub umsatz_id: Option<i64>,
    pub sprung_text: Option<String>,
    /// Passende Buchungen, wenn die Zahlung noch fehlt.
    pub vorschlaege: Vec<Wahl>,
    /// Weitere Möglichkeiten: bar, ohne Zahlung, Verknüpfung lösen.
    pub weitere: Vec<Wahl>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RueckgabeAnzeige {
    pub text: String,
    /// Werte für `besitz_rueckgabe`: `vorgemerkt`, `behalten`, `zurueckgegeben`, `offen`.
    pub knoepfe: Vec<Wahl>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GegenstandDetails {
    pub id: i64,
    pub name: String,
    pub angaben: Vec<Angabe>,
    pub fristen: Vec<FristZeile>,
    pub fristen_hinweis: String,
    pub positionen: Vec<PositionZeile>,
    pub belege: Vec<BelegKnopf>,
    pub zahlung: ZahlungAnzeige,
    pub rueckgabe: Option<RueckgabeAnzeige>,
    /// Werte für das Formular „Ändern“.
    pub eingabe: KaufEingabe,
    pub nur_lesen: bool,
}

fn dateiart(medientyp: &str) -> &'static str {
    match medientyp {
        "application/pdf" => "PDF",
        "image/jpeg" | "image/png" => "Bild",
        "text/csv" => "CSV",
        "text/plain" => "Text",
        _ => "Datei",
    }
}

fn zahlung(h: &Haushalt, k: &Kauf) -> Ergebnis<ZahlungAnzeige> {
    let umsatz = match k.umsatz_id {
        Some(u) => h
            .conn
            .query_row(
                "SELECT u.datum, u.betrag_cent, ko.name FROM umsatz u JOIN konto ko ON ko.id = u.konto_id WHERE u.id = ?1",
                params![u],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)),
            )
            .optional()?,
        None => None,
    };
    let mut z = ZahlungAnzeige {
        text: String::new(),
        ton: "neutral",
        umsatz_id: None,
        sprung_text: None,
        vorschlaege: vec![],
        weitere: vec![],
    };
    match (k.zahlung.as_str(), umsatz) {
        ("verknuepft", Some((tag, cent, konto))) => {
            let tag = datum::lesen(&tag);
            z.text = format!(
                "{} mit {konto} am {}, verknüpft{}",
                Cent::new(cent).betrag().anzeigen(),
                tag.map(datum::anzeigen).unwrap_or_default(),
                if k.zahlung_quelle.as_deref() == Some("automatik") {
                    " (selbst gefunden)"
                } else {
                    ""
                }
            );
            // Schritt 9 · G: Gutschriften zur Zahlung („teilweise erstattet: …“).
            if let Some(u) = k.umsatz_id
                && let Some(v) = crate::kategorien::erstattungen::vermerk_fuer_zahlung(h, u)?
            {
                z.text = format!("{} · {v}", z.text);
            }
            z.ton = "gut";
            z.umsatz_id = k.umsatz_id;
            z.sprung_text = tag.map(|t| format!("Zahlung {}", datum::anzeigen_kurz(t)));
            z.weitere.push(wahl("wartet", "Verknüpfung lösen"));
        }
        ("bar", _) => {
            z.text = "bar bezahlt".into();
            z.weitere.push(wahl("wartet", "Doch nicht bar"));
        }
        ("keine", _) => {
            z.text = "Zahlung nicht erfasst (z. B. vor Beginn der Buchungen bezahlt)".into();
            z.weitere.push(wahl("wartet", "Zahlung suchen"));
        }
        (art, umsatz) => {
            z.ton = "info";
            z.text = match (art, umsatz.is_none() && k.umsatz_id.is_some(), k.preis) {
                (_, true, _) => {
                    "Die verknüpfte Buchung gibt es nicht mehr; wartet auf die Zahlung".into()
                }
                (_, _, None) => {
                    "Preis fehlt – unter „Ändern“ eintragen, dann sucht das Programm die Zahlung"
                        .into()
                }
                (_, _, Some(p)) => format!(
                    "wartet auf die Zahlung über {}; sie wird beim nächsten Auszug selbst verknüpft",
                    p.anzeigen()
                ),
            };
            for kandidat in super::zahlung_kandidaten(h, k, None)? {
                z.vorschlaege.push(wahl(
                    format!("umsatz:{}", kandidat.umsatz_id),
                    format!(
                        "{} · {} · {} · {}",
                        datum::anzeigen(kandidat.datum),
                        kandidat.gegenpartei,
                        kandidat.betrag.anzeigen(),
                        kandidat.konto
                    ),
                ));
            }
            z.weitere.push(wahl("bar", "Bar bezahlt"));
            z.weitere.push(wahl("keine", "Ohne Zahlung"));
        }
    }
    Ok(z)
}

fn rueckgabe(k: &Kauf, ende: Option<Tag>, heute: Tag) -> Option<RueckgabeAnzeige> {
    let ende = ende?;
    let bis = datum::anzeigen(ende);
    match k.rueckgabe.as_deref() {
        Some("vorgemerkt") => Some(RueckgabeAnzeige {
            text: format!("Rückgabe vorgemerkt – bis {bis} zurückschicken."),
            knoepfe: vec![
                wahl("zurueckgegeben", "Ist zurückgeschickt"),
                wahl("offen", "Vormerkung aufheben"),
            ],
        }),
        Some("zurueckgegeben") => Some(RueckgabeAnzeige {
            text: "Zurückgegeben.".into(),
            knoepfe: vec![wahl("offen", "Doch nicht zurückgegeben")],
        }),
        Some("behalten") if ende >= heute => Some(RueckgabeAnzeige {
            text: format!("Wird behalten. Zurückgeben ginge noch bis {bis}."),
            knoepfe: vec![wahl("offen", "Doch überlegen")],
        }),
        None if ende >= heute => Some(RueckgabeAnzeige {
            text: format!("Online gekauft: Rückgabe ohne Angabe von Gründen bis {bis}."),
            knoepfe: vec![
                wahl("vorgemerkt", "Rückgabe vormerken"),
                wahl("behalten", "Behalten"),
            ],
        }),
        _ => None,
    }
}

pub fn gegenstand(h: &Haushalt, id: i64, heute: Tag) -> Ergebnis<GegenstandDetails> {
    let k = super::kauf_laden(h, id)?;
    let v = vorlauf(h)?;
    let fristen = k.fristen(&v.land);
    let uebergabe = k.fakten().uebergabe();
    let mut gekauft = format!(
        "{}, {}",
        datum::anzeigen(k.kaufdatum),
        if k.online { "online" } else { "im Laden" }
    );
    if uebergabe != k.kaufdatum || k.online {
        gekauft.push_str(&format!(
            ", geliefert am {}",
            datum::anzeigen_kurz(uebergabe)
        ));
    }
    let mut angaben = vec![
        Angabe {
            name: "Händler".into(),
            wert: if k.haendler.is_empty() {
                "–".into()
            } else {
                k.haendler.clone()
            },
        },
        Angabe {
            name: "Gekauft".into(),
            wert: gekauft,
        },
        Angabe {
            name: "Preis".into(),
            wert: k
                .preis
                .map(Cent::anzeigen)
                .unwrap_or_else(|| "unbekannt".into()),
        },
    ];
    if !k.seriennummer.is_empty() {
        angaben.push(Angabe {
            name: "Seriennummer".into(),
            wert: k.seriennummer.clone(),
        });
    }
    angaben.push(Angabe {
        name: "Nutzung".into(),
        wert: if k.nutzung == "betrieb" {
            "Betrieb".into()
        } else {
            "privat".into()
        },
    });
    if !k.notiz.is_empty() {
        angaben.push(Angabe {
            name: "Notiz".into(),
            wert: k.notiz.clone(),
        });
    }

    let fristen_zeilen = fristen
        .iter()
        .map(|f| {
            let (text, achtung) = fristen::stand(f, heute, v.fuer(f.art));
            FristZeile {
                art: f.art.kennung().into(),
                titel: f.titel.clone(),
                datum: f.ende.map(datum::anzeigen).unwrap_or_else(|| "–".into()),
                pille: Pille {
                    text,
                    ton: if achtung { "achtung" } else { "neutral" },
                },
                rechenweg: f.rechenweg.clone(),
            }
        })
        .collect();

    let belege = super::belege(h, id)?;
    let hat_garantieschein = belege.iter().any(|b| b.art == "garantieschein");
    let fristen_hinweis = format!(
        "Rückgabe und Gewährleistung zählen ab der Übergabe am {}, die Herstellergarantie ab dem Kauf. {}",
        datum::anzeigen(uebergabe),
        if hat_garantieschein {
            "Garantieschein liegt bei."
        } else if k.garantie_monate.is_some() {
            "Garantiedauer von Hand eingetragen, ohne Garantieschein."
        } else {
            "Ohne Herstellergarantie-Schein."
        }
    );
    let widerruf_ende = fristen
        .iter()
        .find(|f| f.art == FristArt::Widerruf)
        .and_then(|f| f.ende);
    let eingabe = KaufEingabe {
        id: Some(k.id),
        name: k.name.clone(),
        haendler: k.haendler.clone(),
        kaufdatum: datum::anzeigen(k.kaufdatum),
        lieferdatum: k.lieferdatum.map(datum::anzeigen).unwrap_or_default(),
        preis: k.preis.map(Cent::zahl).unwrap_or_default(),
        online: k.online,
        betrieb: k.nutzung == "betrieb",
        seriennummer: k.seriennummer.clone(),
        garantie_monate: k.garantie_monate.map(|m| m.to_string()).unwrap_or_default(),
        notiz: k.notiz.clone(),
    };
    Ok(GegenstandDetails {
        id,
        name: k.name.clone(),
        angaben,
        fristen: fristen_zeilen,
        fristen_hinweis,
        positionen: super::positionen(h, id)?
            .into_iter()
            .map(|p| PositionZeile {
                text: if p.menge > 1 {
                    format!("{} × {}", p.menge, p.text)
                } else {
                    p.text
                },
                betrag: p.betrag.into(),
            })
            .collect(),
        belege: belege
            .iter()
            .map(|b| BelegKnopf {
                dokument_id: b.dokument_id,
                text: format!("{} ({})", art_klartext(&b.art), dateiart(&b.medientyp)),
            })
            .collect(),
        zahlung: zahlung(h, &k)?,
        rueckgabe: if k.online {
            rueckgabe(&k, widerruf_ende, heute)
        } else {
            None
        },
        eingabe,
        nur_lesen: h.ist_nur_lesend(),
    })
}

// ───────────────────────── Belegarchiv ─────────────────────────

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BelegAnfrage {
    /// Dokumentart oder leer für alle.
    #[serde(default)]
    pub art: String,
    /// „2026“ oder leer.
    #[serde(default)]
    pub jahr: String,
    /// Volltext über Dateiname und gelesenen Text.
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BelegZeile {
    pub id: i64,
    pub titel: String,
    /// „Kassenbon · 23.11.2026 · PDF · 12 KB“
    pub unter: String,
    pub art: Pille,
    /// Gegenstand, zu dem der Beleg gehört.
    pub gegenstand: Option<String>,
    pub gegenstand_id: Option<i64>,
    /// Textstelle, an der die Suche gefunden hat.
    pub fundstelle: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BelegeAnsicht {
    pub arten: Vec<Wahl>,
    pub jahre: Vec<Wahl>,
    pub belege: Vec<BelegZeile>,
    /// „3 Belege“ oder „1 von 3 Belegen“.
    pub zusammenfassung: String,
    pub leer: String,
}

fn titel_aus(dateiname: &str, ergebnis: Option<&str>) -> String {
    ergebnis
        .and_then(|e| serde_json::from_str::<serde_json::Value>(e).ok())
        .and_then(|v| v.get("titel").and_then(|t| t.as_str()).map(str::to_string))
        .unwrap_or_else(|| dateiname.to_string())
}

pub fn belege(h: &Haushalt, anfrage: &BelegAnfrage) -> Ergebnis<BelegeAnsicht> {
    let gesamt: i64 = h
        .conn
        .query_row("SELECT count(*) FROM dokument", [], |r| r.get(0))?;
    let mut arten = vec![wahl("", "Alle Arten")];
    {
        let mut stmt = h
            .conn
            .prepare("SELECT DISTINCT art FROM dokument ORDER BY art")?;
        let vorhanden: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for (k, t) in eingang::DOKUMENTARTEN {
            if vorhanden.iter().any(|v| v == k) {
                arten.push(wahl(*k, *t));
            }
        }
        for v in vorhanden {
            if !arten.iter().any(|a| a.wert == v) {
                arten.push(wahl(v.clone(), art_klartext(&v)));
            }
        }
    }
    let mut jahre = vec![wahl("", "Alle Jahre")];
    {
        let mut stmt = h
            .conn
            .prepare("SELECT DISTINCT substr(eingegangen, 1, 4) FROM dokument ORDER BY 1 DESC")?;
        for j in stmt.query_map([], |r| r.get::<_, String>(0))? {
            let j = j?;
            jahre.push(wahl(j.clone(), j));
        }
    }

    let woerter = suche::woerter(&anfrage.text);
    let heu = "(d.dateiname || ' ' || COALESCE(d.text, ''))";
    let (mut bedingung, mut werte) = suche::sql_filter(&woerter, heu, None, None);
    if !anfrage.art.is_empty() {
        bedingung.push_str(" AND d.art = ?");
        werte.push(Box::new(anfrage.art.clone()));
    }
    if !anfrage.jahr.is_empty() {
        bedingung.push_str(" AND substr(d.eingegangen, 1, 4) = ?");
        werte.push(Box::new(anfrage.jahr.clone()));
    }
    let sql = format!(
        "SELECT d.id, d.dateiname, d.art, d.eingegangen, d.medientyp, d.groesse, COALESCE(d.text, ''),
                d.ergebnis, g.id, g.name
         FROM dokument d LEFT JOIN kauf_beleg b ON b.dokument_id = d.id LEFT JOIN kauf g ON g.id = b.kauf_id
         WHERE {bedingung} ORDER BY d.eingegangen DESC, d.id DESC"
    );
    let mut stmt = h.conn.prepare(&sql)?;
    let mut zeilen = stmt.query(params_from_iter(werte.iter().map(|w| w.as_ref())))?;
    let mut belege = Vec::new();
    while let Some(z) = zeilen.next()? {
        let dateiname: String = z.get(1)?;
        let art: String = z.get(2)?;
        let text: String = z.get(6)?;
        if !woerter.is_empty()
            && !suche::passt(
                &normalisieren(&format!("{dateiname} {text}")),
                &woerter,
                None,
                None,
            )
        {
            continue;
        }
        let eingegangen: String = z.get(3)?;
        let medientyp: String = z.get(4)?;
        let groesse: i64 = z.get(5)?;
        let ergebnis: Option<String> = z.get(7)?;
        let fundstelle = if woerter.is_empty() {
            None
        } else {
            woerter.first().and_then(|w| {
                text.lines()
                    .find(|l| normalisieren(l).contains(&w.text))
                    .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            })
        };
        belege.push(BelegZeile {
            id: z.get(0)?,
            titel: titel_aus(&dateiname, ergebnis.as_deref()),
            unter: [
                datum::lesen(eingegangen.get(..10).unwrap_or_default())
                    .map(datum::anzeigen)
                    .unwrap_or_default(),
                dateiart(&medientyp).to_string(),
                crate::ansicht::groesse_anzeigen(groesse.max(0) as u64),
                dateiname,
            ]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
            art: Pille {
                text: art_klartext(&art).into(),
                ton: if art == "unbekannt" {
                    "info"
                } else {
                    "neutral"
                },
            },
            gegenstand_id: z.get(8)?,
            gegenstand: z.get(9)?,
            fundstelle,
        });
    }
    let wort = |n: usize| if n == 1 { "Beleg" } else { "Belegen" };
    let zusammenfassung = if belege.len() as i64 == gesamt {
        match gesamt {
            1 => "1 Beleg".into(),
            n => format!("{n} Belege"),
        }
    } else {
        format!("{} von {gesamt} {}", belege.len(), wort(gesamt as usize))
    };
    Ok(BelegeAnsicht {
        arten,
        jahre,
        leer: if gesamt == 0 {
            "Noch keine Belege. Alles, was im Eingang landet, steht hier im Original.".into()
        } else {
            "Keine Belege zu dieser Auswahl.".into()
        },
        belege,
        zusammenfassung,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BelegDetails {
    pub id: i64,
    pub titel: String,
    pub angaben: Vec<Angabe>,
    /// Anfang des gelesenen Texts (oder ein Satz, dass es keinen gibt).
    pub text: String,
    pub gegenstand_id: Option<i64>,
    pub gegenstand: Option<String>,
    /// Gegenstände, denen der Beleg zugeordnet werden kann.
    pub zuordnen: Vec<Wahl>,
    pub nur_lesen: bool,
}

pub fn beleg(h: &Haushalt, id: i64) -> Ergebnis<BelegDetails> {
    let (dateiname, art, eingegangen, medientyp, groesse, ergebnis): (
        String,
        String,
        String,
        String,
        i64,
        Option<String>,
    ) = h
        .conn
        .query_row(
            "SELECT dateiname, art, eingegangen, medientyp, groesse, ergebnis FROM dokument WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?
        .ok_or_else(|| crate::Fehler::Ungueltig("Dieses Dokument gibt es nicht mehr.".into()))?;
    let text: Option<String> = h.conn.query_row(
        "SELECT text FROM dokument WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )?;
    let gegenstand_id = super::kauf_zum_beleg(h, id)?;
    let gegenstand = match gegenstand_id {
        Some(g) => Some(super::kauf_laden(h, g)?.name),
        None => None,
    };
    let text = match text.filter(|t| !t.trim().is_empty()) {
        Some(t) => {
            let zeilen: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
            let mut auszug = zeilen
                .iter()
                .take(20)
                .copied()
                .collect::<Vec<_>>()
                .join("\n");
            if zeilen.len() > 20 {
                auszug.push_str("\n…");
            }
            auszug
        }
        None => "Kein gelesener Text (Foto, Scan oder Export).".into(),
    };
    Ok(BelegDetails {
        id,
        titel: titel_aus(&dateiname, ergebnis.as_deref()),
        angaben: vec![
            Angabe {
                name: "Art".into(),
                wert: art_klartext(&art).into(),
            },
            Angabe {
                name: "Eingegangen".into(),
                wert: datum::lesen(eingegangen.get(..10).unwrap_or_default())
                    .map(datum::anzeigen)
                    .unwrap_or_default(),
            },
            Angabe {
                name: "Datei".into(),
                wert: format!(
                    "{dateiname} · {} · {}",
                    dateiart(&medientyp),
                    crate::ansicht::groesse_anzeigen(groesse.max(0) as u64)
                ),
            },
        ],
        text,
        gegenstand_id,
        gegenstand,
        zuordnen: super::kaeufe(h)?
            .into_iter()
            .map(|k| {
                wahl(
                    k.id.to_string(),
                    format!("{} ({})", k.name, datum::anzeigen(k.kaufdatum)),
                )
            })
            .collect(),
        nur_lesen: h.ist_nur_lesend(),
    })
}
