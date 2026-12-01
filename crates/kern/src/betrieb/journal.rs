//! Journal eines Betriebs und die Summen der Anlage EÜR.
//!
//! Eine Journalzeile zählt im Jahr ihrer **Zahlung** (Zufluss/Abfluss). Rechnungs- und
//! Leistungsdatum stehen getrennt daneben. Bei Regelbesteuerung wird die Umsatzsteuer aus dem
//! Bruttobetrag herausgerechnet und steht in eigenen Zeilen.
//!
//! Die Summen je Zeile, Einnahmen, Ausgaben, Gewinn und Umsatzsteuer-Zahllast werden nur hier
//! gerechnet ([`euer`]).

use super::{Betrieb, UstStatus, anlagen, schluessel, tag_lesen, tag_optional, ungueltig};
use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::geld::Cent;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::steuern::{self, NeueZuordnung, Ziel};
use crate::{Ergebnis, Fehler, Haushalt};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::Duration;

/// Eine Zeile der Anlage EÜR im Klartext. Zeilennummern des Formulars ändern sich jedes Jahr und
/// stehen deshalb nicht hier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Zeile {
    pub kennung: &'static str,
    pub text: &'static str,
    pub einnahme: bool,
    /// Wird vom Programm gefüllt (Umsatzsteuer, Abschreibung) und ist nicht von Hand wählbar.
    pub gerechnet: bool,
}

const fn z(kennung: &'static str, text: &'static str, einnahme: bool, gerechnet: bool) -> Zeile {
    Zeile {
        kennung,
        text,
        einnahme,
        gerechnet,
    }
}

pub const EINNAHMEN_KU: &str = "einnahmen_kleinunternehmer";
pub const EINNAHMEN: &str = "einnahmen_steuerpflichtig";
pub const EINNAHMEN_FREI: &str = "einnahmen_steuerfrei";
pub const UST_VEREINNAHMT: &str = "umsatzsteuer_vereinnahmt";
pub const UST_ERSTATTET: &str = "umsatzsteuer_erstattet";
pub const ANLAGENVERKAUF: &str = "anlagenverkauf";
pub const AFA: &str = "abschreibung";
pub const GWG: &str = "geringwertige_wirtschaftsgueter";
pub const RESTBUCHWERT: &str = "restbuchwert";
pub const SCHULDZINSEN: &str = "schuldzinsen";
pub const VORSTEUER: &str = "vorsteuer";
pub const UST_GEZAHLT: &str = "umsatzsteuer_gezahlt";
pub const UEBRIGE: &str = "uebrige_ausgaben";

/// Die Zeilen in der Reihenfolge des Formulars: erst Einnahmen, dann Ausgaben.
pub const ZEILEN: &[Zeile] = &[
    z(
        EINNAHMEN_KU,
        "Betriebseinnahmen als Kleinunternehmer",
        true,
        false,
    ),
    z(
        EINNAHMEN,
        "Umsatzsteuerpflichtige Betriebseinnahmen",
        true,
        false,
    ),
    z(
        EINNAHMEN_FREI,
        "Umsatzsteuerfreie Betriebseinnahmen",
        true,
        false,
    ),
    z(ANLAGENVERKAUF, "Verkauf von Anlagevermögen", true, false),
    z(UST_VEREINNAHMT, "Vereinnahmte Umsatzsteuer", true, true),
    z(
        UST_ERSTATTET,
        "Vom Finanzamt erstattete Umsatzsteuer",
        true,
        false,
    ),
    z("waren", "Waren, Rohstoffe und Hilfsstoffe", false, false),
    z("fremdleistungen", "Bezogene Fremdleistungen", false, false),
    z(AFA, "Abschreibung auf Anlagen", false, true),
    z(GWG, "Geringwertige Wirtschaftsgüter", false, true),
    z(
        RESTBUCHWERT,
        "Restbuchwert abgegangener Anlagen",
        false,
        true,
    ),
    z("raumkosten", "Miete und Raumkosten", false, false),
    z("telekommunikation", "Telefon und Internet", false, false),
    z(
        "arbeitsmittel",
        "Arbeitsmittel, Bürobedarf, Software",
        false,
        false,
    ),
    z("fortbildung", "Fortbildung und Fachliteratur", false, false),
    z(
        "beratung",
        "Rechts- und Steuerberatung, Buchführung",
        false,
        false,
    ),
    z(
        "versicherungen",
        "Beiträge, Gebühren und Versicherungen",
        false,
        false,
    ),
    z("werbung", "Werbekosten", false, false),
    z("reisekosten", "Reise- und Fahrtkosten", false, false),
    z(SCHULDZINSEN, "Schuldzinsen", false, false),
    z(VORSTEUER, "Gezahlte Vorsteuer", false, true),
    z(
        UST_GEZAHLT,
        "An das Finanzamt gezahlte Umsatzsteuer",
        false,
        false,
    ),
    z(UEBRIGE, "Übrige Betriebsausgaben", false, false),
];

pub fn zeile(kennung: &str) -> Option<&'static Zeile> {
    ZEILEN.iter().find(|z| z.kennung == kennung)
}

/// Was eine Journalzeile ist. Nur Einnahmen, Ausgaben und der Zinsanteil einer Kreditrate
/// ändern den Gewinn; alles andere steht im Journal, damit kein Geld unerklärt bleibt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    Einnahme,
    Ausgabe,
    Einlage,
    Entnahme,
    Kreditrate,
    Anschaffung,
    Steuer,
}

impl Art {
    pub const ALLE: [Art; 7] = [
        Art::Einnahme,
        Art::Ausgabe,
        Art::Einlage,
        Art::Entnahme,
        Art::Kreditrate,
        Art::Anschaffung,
        Art::Steuer,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            Art::Einnahme => "einnahme",
            Art::Ausgabe => "ausgabe",
            Art::Einlage => "einlage",
            Art::Entnahme => "entnahme",
            Art::Kreditrate => "kreditrate",
            Art::Anschaffung => "anschaffung",
            Art::Steuer => "steuer",
        }
    }

    pub fn anzeige(self) -> &'static str {
        match self {
            Art::Einnahme => "Einnahme",
            Art::Ausgabe => "Ausgabe",
            Art::Einlage => "Einlage (privates Geld in den Betrieb)",
            Art::Entnahme => "Entnahme (Geld aus dem Betrieb)",
            Art::Kreditrate => "Kreditrate (Zins und Tilgung)",
            Art::Anschaffung => "Anschaffung einer Anlage",
            Art::Steuer => "Steuerzahlung des Inhabers",
        }
    }

    pub fn kurz(self) -> &'static str {
        match self {
            Art::Einnahme => "Einnahme",
            Art::Ausgabe => "Ausgabe",
            Art::Einlage => "Einlage",
            Art::Entnahme => "Entnahme",
            Art::Kreditrate => "Kreditrate",
            Art::Anschaffung => "Anschaffung",
            Art::Steuer => "Steuer",
        }
    }

    pub fn lesen(text: &str) -> Option<Art> {
        Art::ALLE.into_iter().find(|a| a.als_text() == text)
    }

    /// Geld kommt herein (true) oder geht hinaus (false).
    pub fn eingang(self) -> bool {
        matches!(self, Art::Einnahme | Art::Einlage)
    }

    fn mit_ust(self) -> bool {
        matches!(self, Art::Einnahme | Art::Ausgabe | Art::Anschaffung)
    }
}

/// Umsatzsteuer, die in einem Bruttobetrag steckt, kaufmännisch auf ganze Cent gerundet.
pub fn ust_aus_brutto(brutto: Cent, satz: u8) -> Cent {
    let satz = satz as i64;
    if satz == 0 {
        return Cent::NULL;
    }
    let nenner = 100 + satz;
    Cent::new((brutto.als_cent() * satz * 2 + nenner) / (2 * nenner))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posten {
    pub id: i64,
    pub betrieb_id: i64,
    pub art: Art,
    pub zeile: String,
    pub text: String,
    pub partner: String,
    pub zahlungsdatum: Tag,
    pub rechnungsdatum: Option<Tag>,
    pub leistungsdatum: Option<Tag>,
    pub jahr: i32,
    /// Brutto, immer positiv.
    pub betrag: Cent,
    pub ust_satz: u8,
    pub ust: Cent,
    pub zins: Cent,
    /// „bank“, „privat“ (auf einem privaten Konto bezahlt) oder „bar“.
    pub zahlweise: String,
    pub zuordnung_id: Option<i64>,
    pub umsatz_id: Option<i64>,
    pub teil_id: Option<i64>,
    pub konto: Option<String>,
    pub rechnung_id: Option<i64>,
    pub dokument_id: Option<i64>,
    pub regelmaessig: bool,
    pub jahreswechsel: String,
    pub notiz: String,
    pub herkunft: String,
}

impl Posten {
    pub fn titel(&self) -> String {
        if !self.text.trim().is_empty() {
            self.text.clone()
        } else if !self.partner.trim().is_empty() {
            self.partner.clone()
        } else {
            self.art.kurz().to_string()
        }
    }

    pub fn netto(&self) -> Cent {
        self.betrag - self.ust
    }

    /// Mit Vorzeichen, wie das Geld fließt.
    pub fn fluss(&self) -> Cent {
        if self.art.eingang() {
            self.betrag
        } else {
            -self.betrag
        }
    }

    /// Wie die Zeile in die EÜR eingeht: (Zeile, Betrag).
    pub fn beitraege(&self) -> Vec<(&'static str, Cent)> {
        let fest = |kennung: &str| zeile(kennung).map(|z| z.kennung).unwrap_or(UEBRIGE);
        let mut liste = Vec::new();
        match self.art {
            Art::Einnahme => {
                liste.push((fest(&self.zeile), self.netto()));
                if self.ust != Cent::NULL {
                    liste.push((UST_VEREINNAHMT, self.ust));
                }
            }
            Art::Ausgabe => {
                liste.push((fest(&self.zeile), self.netto()));
                if self.ust != Cent::NULL {
                    liste.push((VORSTEUER, self.ust));
                }
            }
            Art::Kreditrate => {
                if self.zins != Cent::NULL {
                    liste.push((SCHULDZINSEN, self.zins));
                }
            }
            Art::Anschaffung => {
                if self.ust != Cent::NULL {
                    liste.push((VORSTEUER, self.ust));
                }
            }
            Art::Einlage | Art::Entnahme | Art::Steuer => {}
        }
        liste
    }
}

/// Eine neue Journalzeile, fertig geprüfte Werte. `umsatz`: Buchung und optional ein Teil ihrer Aufteilung.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuerPosten {
    pub betrieb_id: i64,
    pub art: Art,
    pub zeile: String,
    pub text: String,
    pub partner: String,
    pub umsatz: Option<(i64, Option<i64>)>,
    /// Bei einer Buchung gilt ihr Datum; nur ohne Buchung (bar) wird dieses Datum verwendet.
    pub zahlungsdatum: Option<Tag>,
    pub rechnungsdatum: Option<Tag>,
    pub leistungsdatum: Option<Tag>,
    /// Zählender Betrag (positiv). Leer bei einer Buchung = ihr ganzer Betrag.
    pub betrag: Option<Cent>,
    pub ust_satz: u8,
    /// Zinsanteil einer Kreditrate. Leer = aus dem Tilgungsplan des verknüpften Kredits.
    pub zins: Option<Cent>,
    pub rechnung_id: Option<i64>,
    pub dokument_id: Option<i64>,
    pub regelmaessig: bool,
    pub notiz: String,
    pub herkunft: &'static str,
}

impl NeuerPosten {
    pub fn einfach(betrieb_id: i64, art: Art, zeile: &str) -> NeuerPosten {
        NeuerPosten {
            betrieb_id,
            art,
            zeile: zeile.into(),
            text: String::new(),
            partner: String::new(),
            umsatz: None,
            zahlungsdatum: None,
            rechnungsdatum: None,
            leistungsdatum: None,
            betrag: None,
            ust_satz: 0,
            zins: None,
            rechnung_id: None,
            dokument_id: None,
            regelmaessig: false,
            notiz: String::new(),
            herkunft: "hand",
        }
    }
}

/// Eingabe aus der Oberfläche (Texte, wie sie getippt werden).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostenEingabe {
    #[serde(default)]
    pub id: Option<i64>,
    pub betrieb_id: i64,
    #[serde(default)]
    pub umsatz_id: Option<i64>,
    #[serde(default)]
    pub teil_id: Option<i64>,
    pub art: String,
    #[serde(default)]
    pub zeile: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub partner: String,
    #[serde(default)]
    pub zahlungsdatum: String,
    #[serde(default)]
    pub rechnungsdatum: String,
    #[serde(default)]
    pub leistungsdatum: String,
    #[serde(default)]
    pub betrag: String,
    #[serde(default)]
    pub ust_satz: u8,
    #[serde(default)]
    pub zins: String,
    #[serde(default)]
    pub regelmaessig: bool,
    #[serde(default)]
    pub dokument_id: Option<i64>,
    #[serde(default)]
    pub notiz: String,
}

pub(crate) fn betrag_lesen(text: &str, was: &str) -> Ergebnis<Cent> {
    let betrag: Cent = text
        .parse()
        .map_err(|e: crate::geld::KeinBetrag| Fehler::Ungueltig(e.to_string()))?;
    if betrag <= Cent::NULL {
        return ungueltig(format!("Bitte {was} größer als 0 und ohne Minus eingeben."));
    }
    Ok(betrag)
}

fn betrag_optional(text: &str, was: &str) -> Ergebnis<Option<Cent>> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        betrag_lesen(text, was).map(Some)
    }
}

/// Was von einer Buchung (oder einem Teil) für die Zuordnung gebraucht wird.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuchungInfo {
    pub umsatz_id: i64,
    pub teil_id: Option<i64>,
    /// Mit Vorzeichen; bei einem Teil der Betrag des Teils.
    pub betrag: Cent,
    pub datum: Tag,
    pub gegenpartei: String,
    pub zweck: String,
    pub konto_id: i64,
    pub konto: String,
    pub umbuchung: bool,
    pub lastschrift: bool,
}

pub fn buchung_info(h: &Haushalt, umsatz_id: i64, teil_id: Option<i64>) -> Ergebnis<BuchungInfo> {
    let roh = h
        .conn
        .query_row(
            "SELECT u.betrag_cent, u.datum, u.gegenpartei, u.verwendungszweck, u.konto_id, k.name,
                    u.gegenbuchung_id IS NOT NULL, COALESCE(u.mandatsreferenz, '') <> ''
             FROM umsatz u JOIN konto k ON k.id = u.konto_id WHERE u.id = ?1",
            params![umsatz_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, bool>(6)?,
                    r.get::<_, bool>(7)?,
                ))
            },
        )
        .optional()?;
    let Some((mut betrag, tag, gegenpartei, zweck, konto_id, konto, umbuchung, lastschrift)) = roh
    else {
        return ungueltig("Diese Buchung gibt es nicht mehr.");
    };
    if let Some(teil) = teil_id {
        betrag = h
            .conn
            .query_row(
                "SELECT betrag_cent FROM umsatz_teil WHERE id = ?1 AND umsatz_id = ?2",
                params![teil, umsatz_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| {
                Fehler::Ungueltig("Diesen Teil der Buchung gibt es nicht mehr.".into())
            })?;
    }
    Ok(BuchungInfo {
        umsatz_id,
        teil_id,
        betrag: Cent::new(betrag),
        datum: tag_lesen(&tag, "das Buchungsdatum")?,
        gegenpartei,
        zweck,
        konto_id,
        konto,
        umbuchung,
        lastschrift,
    })
}

/// Zinsanteil einer Rate laut Tilgungsplan des verknüpften Kreditvertrags: die Rate, deren Termin
/// am nächsten an der Buchung liegt (höchstens 20 Tage entfernt).
pub fn zins_laut_plan(h: &Haushalt, b: &Betrieb, tag: Tag) -> Ergebnis<Option<Cent>> {
    let Some(vertrag_id) = b.kredit_vertrag_id else {
        return Ok(None);
    };
    let vertrag = crate::vertraege::laden(h, vertrag_id)?;
    let Some(Ok(plan)) = vertrag.tilgungsplan() else {
        return Ok(None);
    };
    Ok(plan
        .iter()
        .min_by_key(|r| (r.datum - tag).whole_days().abs())
        .filter(|r| (r.datum - tag).whole_days().abs() <= 20)
        .map(|r| r.zins))
}

/// Liegt der Tag so nah am Wechsel des Wirtschaftsjahrs, dass eine regelmäßige Zahlung zum
/// anderen Jahr gehören kann? Die Grenze selbst zählt mit.
pub fn nah_am_jahreswechsel(b: &Betrieb, tag: Tag, tage: i64) -> bool {
    let (von, bis) = b.wj_grenzen(b.wirtschaftsjahr(tag));
    (tag - von).whole_days() < tage || (bis - tag).whole_days() < tage
}

struct Werte {
    art: Art,
    zeile: String,
    text: String,
    partner: String,
    zahlungsdatum: Tag,
    jahr: i32,
    betrag: Cent,
    ust_satz: u8,
    ust: Cent,
    zins: Cent,
    zahlweise: &'static str,
    jahreswechsel: &'static str,
}

fn werte(h: &Haushalt, b: &Betrieb, p: &NeuerPosten) -> Ergebnis<Werte> {
    let buchung = match p.umsatz {
        Some((umsatz_id, teil_id)) => Some(buchung_info(h, umsatz_id, teil_id)?),
        None => None,
    };
    let (zahlungsdatum, betrag) = match &buchung {
        Some(u) => {
            if u.betrag == Cent::NULL {
                return ungueltig("Eine Buchung über 0,00 € kann nicht zählen.");
            }
            if u.betrag.ist_negativ() == p.art.eingang() {
                return ungueltig(if p.art.eingang() {
                    format!(
                        "„{}“ braucht einen Geldeingang, das hier ist eine Ausgabe.",
                        p.art.kurz()
                    )
                } else {
                    format!(
                        "„{}“ braucht eine Ausgabe, das hier ist ein Geldeingang.",
                        p.art.kurz()
                    )
                });
            }
            let voll = u.betrag.betrag();
            let betrag = p.betrag.unwrap_or(voll);
            if betrag > voll {
                return ungueltig(format!(
                    "Für den Betrieb können höchstens {} zählen.",
                    voll.anzeigen()
                ));
            }
            (u.datum, betrag)
        }
        None => {
            let Some(tag) = p.zahlungsdatum else {
                return ungueltig("Bitte angeben, wann gezahlt wurde.");
            };
            let Some(betrag) = p.betrag else {
                return ungueltig("Bitte den Betrag eingeben.");
            };
            (tag, betrag)
        }
    };
    if betrag <= Cent::NULL {
        return ungueltig("Bitte einen Betrag größer als 0 eingeben.");
    }
    if ![0, 7, 19].contains(&p.ust_satz) {
        return ungueltig("Als Umsatzsteuer gibt es 19 %, 7 % oder keine.");
    }
    // Maßgeblich für die Umsatzsteuer ist der Tag der Leistung, sonst der Rechnung, sonst der Zahlung.
    let ust_tag = p
        .leistungsdatum
        .or(p.rechnungsdatum)
        .unwrap_or(zahlungsdatum);
    let status = b.ust_am(ust_tag);
    let ust_satz = if status == UstStatus::Regel && p.art.mit_ust() {
        p.ust_satz
    } else {
        0
    };
    let ust = ust_aus_brutto(betrag, ust_satz);
    let zeile = match p.art {
        Art::Einnahme => match zeile(&p.zeile) {
            Some(z)
                if z.einnahme
                    && !z.gerechnet
                    && ![EINNAHMEN_KU, EINNAHMEN, EINNAHMEN_FREI].contains(&z.kennung) =>
            {
                z.kennung
            }
            _ if status == UstStatus::Kleinunternehmer => EINNAHMEN_KU,
            _ if ust_satz > 0 => EINNAHMEN,
            _ => EINNAHMEN_FREI,
        },
        Art::Ausgabe => match zeile(&p.zeile) {
            Some(z) if !z.einnahme && !z.gerechnet => z.kennung,
            Some(_) => {
                return ungueltig(
                    "Diese Zeile füllt das Programm selbst. Bitte eine andere wählen.",
                );
            }
            None => return ungueltig("Bitte wählen, in welche Zeile der EÜR die Ausgabe gehört."),
        },
        Art::Kreditrate => SCHULDZINSEN,
        _ => "",
    };
    let zins = if p.art == Art::Kreditrate {
        let zins = match p.zins {
            Some(z) => z,
            None => zins_laut_plan(h, b, zahlungsdatum)?.ok_or_else(|| {
                Fehler::Ungueltig(
                    "Bitte den Zinsanteil der Rate angeben (steht im Tilgungsplan oder auf dem Kontoauszug der Bank)."
                        .into(),
                )
            })?,
        };
        if zins > betrag || zins.ist_negativ() {
            return ungueltig("Der Zinsanteil kann nicht größer sein als die Rate.");
        }
        zins
    } else {
        Cent::NULL
    };
    let zahlweise = match &buchung {
        None => "bar",
        Some(u) if b.konten.contains(&u.konto_id) => "bank",
        Some(_) => "privat",
    };
    let tage = super::zahl_einstellung(h, "betrieb.jahreswechsel_tage")?;
    let pruefen = p.regelmaessig
        && matches!(p.art, Art::Einnahme | Art::Ausgabe | Art::Kreditrate)
        && nah_am_jahreswechsel(b, zahlungsdatum, tage);
    let text = if p.text.trim().is_empty() {
        buchung
            .as_ref()
            .map(|u| u.zweck.trim().to_string())
            .unwrap_or_default()
    } else {
        p.text.trim().to_string()
    };
    let partner = if p.partner.trim().is_empty() {
        buchung
            .as_ref()
            .map(|u| u.gegenpartei.trim().to_string())
            .unwrap_or_default()
    } else {
        p.partner.trim().to_string()
    };
    Ok(Werte {
        art: p.art,
        zeile: zeile.into(),
        text,
        partner,
        zahlungsdatum,
        jahr: b.wirtschaftsjahr(zahlungsdatum),
        betrag,
        ust_satz,
        ust,
        zins,
        zahlweise,
        jahreswechsel: if pruefen { "pruefen" } else { "" },
    })
}

fn zuordnung_anlegen(h: &Haushalt, p: &NeuerPosten, w: &Werte) -> Ergebnis<Option<i64>> {
    let Some((umsatz_id, teil_id)) = p.umsatz else {
        return Ok(None);
    };
    Ok(Some(steuern::zuordnen(
        h,
        &NeueZuordnung {
            umsatz_id,
            teil_id,
            ziel: Ziel::Betrieb,
            ziel_id: p.betrieb_id,
            betrag: Some(w.betrag),
            jahr: w.jahr,
            art: w.art.als_text().into(),
            notiz: String::new(),
        },
    )?))
}

/// Trägt eine Journalzeile ein. Mit Buchung wird sie zugleich steuerlich zugeordnet; zählt die
/// Buchung (oder der Teil) schon irgendwo, gibt es einen Fehler und nichts ändert sich.
pub fn einfuegen(h: &Haushalt, b: &Betrieb, p: &NeuerPosten) -> Ergebnis<i64> {
    h.schreibbar()?;
    let w = werte(h, b, p)?;
    let schritt = h.schritt()?;
    let zuordnung = zuordnung_anlegen(h, p, &w)?;
    h.conn.execute(
        "INSERT INTO betrieb_posten(betrieb_id, art, zeile, text, partner, zahlungsdatum, rechnungsdatum,
                leistungsdatum, jahr, betrag_cent, ust_satz, ust_cent, zins_cent, zahlweise, zuordnung_id,
                rechnung_id, dokument_id, regelmaessig, jahreswechsel, notiz, herkunft)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
        params![
            b.id,
            w.art.als_text(),
            w.zeile,
            w.text,
            w.partner,
            datum::iso(w.zahlungsdatum),
            p.rechnungsdatum.map(datum::iso),
            p.leistungsdatum.map(datum::iso),
            w.jahr,
            w.betrag.als_cent(),
            w.ust_satz,
            w.ust.als_cent(),
            w.zins.als_cent(),
            w.zahlweise,
            zuordnung,
            p.rechnung_id,
            p.dokument_id,
            p.regelmaessig,
            w.jahreswechsel,
            p.notiz.trim(),
            p.herkunft
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    schritt.commit()?;
    Ok(id)
}

const SPALTEN: &str = "p.id, p.betrieb_id, p.art, p.zeile, p.text, p.partner, p.zahlungsdatum, p.rechnungsdatum,
    p.leistungsdatum, p.jahr, p.betrag_cent, p.ust_satz, p.ust_cent, p.zins_cent, p.zahlweise, p.zuordnung_id,
    z.umsatz_id, z.teil_id, k.name, p.rechnung_id, p.dokument_id, p.regelmaessig, p.jahreswechsel, p.notiz, p.herkunft";
const VON: &str = "FROM betrieb_posten p
    LEFT JOIN steuer_zuordnung z ON z.id = p.zuordnung_id
    LEFT JOIN umsatz u ON u.id = z.umsatz_id
    LEFT JOIN konto k ON k.id = u.konto_id";

fn lesen(r: &rusqlite::Row<'_>) -> rusqlite::Result<Posten> {
    let tag = |spalte: usize| -> rusqlite::Result<Option<Tag>> {
        Ok(r.get::<_, Option<String>>(spalte)?
            .as_deref()
            .and_then(datum::lesen))
    };
    Ok(Posten {
        id: r.get(0)?,
        betrieb_id: r.get(1)?,
        art: Art::lesen(&r.get::<_, String>(2)?).unwrap_or(Art::Ausgabe),
        zeile: r.get(3)?,
        text: r.get(4)?,
        partner: r.get(5)?,
        zahlungsdatum: tag(6)?.unwrap_or(Tag::MIN),
        rechnungsdatum: tag(7)?,
        leistungsdatum: tag(8)?,
        jahr: r.get(9)?,
        betrag: Cent::new(r.get(10)?),
        ust_satz: r.get(11)?,
        ust: Cent::new(r.get(12)?),
        zins: Cent::new(r.get(13)?),
        zahlweise: r.get(14)?,
        zuordnung_id: r.get(15)?,
        umsatz_id: r.get(16)?,
        teil_id: r.get(17)?,
        konto: r.get(18)?,
        rechnung_id: r.get(19)?,
        dokument_id: r.get(20)?,
        regelmaessig: r.get(21)?,
        jahreswechsel: r.get(22)?,
        notiz: r.get(23)?,
        herkunft: r.get(24)?,
    })
}

/// Journal eines Wirtschaftsjahrs, nach Zahlungsdatum.
pub fn posten(h: &Haushalt, betrieb_id: i64, jahr: i32) -> Ergebnis<Vec<Posten>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {SPALTEN} {VON} WHERE p.betrieb_id = ?1 AND p.jahr = ?2 ORDER BY p.zahlungsdatum, p.id"
    ))?;
    let liste = stmt
        .query_map(params![betrieb_id, jahr], lesen)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

pub fn posten_laden(h: &Haushalt, id: i64) -> Ergebnis<Posten> {
    h.conn
        .query_row(
            &format!("SELECT {SPALTEN} {VON} WHERE p.id = ?1"),
            params![id],
            lesen,
        )
        .optional()?
        .ok_or_else(|| Fehler::Ungueltig("Diese Zeile gibt es nicht mehr.".into()))
}

/// Die Journalzeile zu einer Buchung, wenn sie für einen Betrieb zählt.
pub fn posten_zum_umsatz(h: &Haushalt, umsatz_id: i64) -> Ergebnis<Vec<Posten>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {SPALTEN} {VON} WHERE z.umsatz_id = ?1 ORDER BY p.id"
    ))?;
    let liste = stmt
        .query_map(params![umsatz_id], lesen)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Zahlungen zu einer Rechnung.
pub fn posten_zur_rechnung(h: &Haushalt, rechnung_id: i64) -> Ergebnis<Vec<Posten>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {SPALTEN} {VON} WHERE p.rechnung_id = ?1 ORDER BY p.zahlungsdatum, p.id"
    ))?;
    let liste = stmt
        .query_map(params![rechnung_id], lesen)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Offene Prüffälle am Jahreswechsel.
pub fn pruefaelle(h: &Haushalt, betrieb_id: i64) -> Ergebnis<Vec<Posten>> {
    let mut stmt = h.conn.prepare(&format!(
        "SELECT {SPALTEN} {VON} WHERE p.betrieb_id = ?1 AND p.jahreswechsel = 'pruefen' ORDER BY p.zahlungsdatum, p.id"
    ))?;
    let liste = stmt
        .query_map(params![betrieb_id], lesen)?
        .collect::<Result<_, _>>()?;
    Ok(liste)
}

/// Legt eine Journalzeile an oder ändert sie (Eingabe aus der Oberfläche).
pub fn posten_speichern(h: &Haushalt, e: &PostenEingabe) -> Ergebnis<i64> {
    h.schreibbar()?;
    let b = super::laden(h, e.betrieb_id)?;
    let Some(art) = Art::lesen(&e.art) else {
        return ungueltig("Bitte wählen, was die Zeile ist (Einnahme, Ausgabe …).");
    };
    let alt = match e.id {
        Some(id) => Some(posten_laden(h, id)?),
        None => None,
    };
    let umsatz = match &alt {
        Some(a) => a.umsatz_id.map(|u| (u, a.teil_id)),
        None => e.umsatz_id.map(|u| (u, e.teil_id)),
    };
    let neu = NeuerPosten {
        betrieb_id: b.id,
        art,
        zeile: e.zeile.clone(),
        text: e.text.clone(),
        partner: e.partner.clone(),
        umsatz,
        zahlungsdatum: tag_optional(&e.zahlungsdatum, "das Zahlungsdatum")?,
        rechnungsdatum: tag_optional(&e.rechnungsdatum, "das Rechnungsdatum")?,
        leistungsdatum: tag_optional(&e.leistungsdatum, "das Leistungsdatum")?,
        betrag: betrag_optional(&e.betrag, "den Betrag")?,
        ust_satz: e.ust_satz,
        zins: betrag_optional(&e.zins, "den Zinsanteil")?,
        rechnung_id: alt.as_ref().and_then(|a| a.rechnung_id),
        dokument_id: e.dokument_id.or(alt.as_ref().and_then(|a| a.dokument_id)),
        regelmaessig: e.regelmaessig,
        notiz: e.notiz.clone(),
        herkunft: "hand",
    };
    let Some(alt) = alt else {
        let id = einfuegen(h, &b, &neu)?;
        h.protokollieren(
            Quelle::Hand,
            "betrieb",
            &format!("{}: {} eingetragen", b.name, art.kurz()),
        )?;
        return Ok(id);
    };
    let w = werte(h, &b, &neu)?;
    let schritt = h.schritt()?;
    if let Some(z) = alt.zuordnung_id {
        steuern::entfernen(h, z)?;
    }
    // Ein vom Menschen entschiedenes Jahr bleibt, solange sich das Zahlungsdatum nicht ändert.
    let entschieden = alt.jahreswechsel == "entschieden" && alt.zahlungsdatum == w.zahlungsdatum;
    let w = if entschieden {
        Werte {
            jahr: alt.jahr,
            jahreswechsel: "entschieden",
            ..w
        }
    } else {
        w
    };
    let zuordnung = zuordnung_anlegen(h, &neu, &w)?;
    h.conn.execute(
        "UPDATE betrieb_posten SET art = ?2, zeile = ?3, text = ?4, partner = ?5, zahlungsdatum = ?6,
                rechnungsdatum = ?7, leistungsdatum = ?8, jahr = ?9, betrag_cent = ?10, ust_satz = ?11,
                ust_cent = ?12, zins_cent = ?13, zahlweise = ?14, zuordnung_id = ?15, dokument_id = ?16,
                regelmaessig = ?17, jahreswechsel = ?18, notiz = ?19
         WHERE id = ?1",
        params![
            alt.id,
            w.art.als_text(),
            w.zeile,
            w.text,
            w.partner,
            datum::iso(w.zahlungsdatum),
            neu.rechnungsdatum.map(datum::iso),
            neu.leistungsdatum.map(datum::iso),
            w.jahr,
            w.betrag.als_cent(),
            w.ust_satz,
            w.ust.als_cent(),
            w.zins.als_cent(),
            w.zahlweise,
            zuordnung,
            neu.dokument_id,
            neu.regelmaessig,
            w.jahreswechsel,
            neu.notiz.trim()
        ],
    )?;
    super::rechnungen::status_nachziehen(h)?;
    schritt.commit()?;
    Ok(alt.id)
}

/// Nimmt eine Zeile aus dem Journal. Ihre Buchung bleibt bestehen und zählt steuerlich nicht mehr.
pub fn posten_entfernen(h: &Haushalt, id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let p = posten_laden(h, id)?;
    let schritt = h.schritt()?;
    if let Some(z) = p.zuordnung_id {
        steuern::entfernen(h, z)?;
    }
    if let Some(umsatz) = p.umsatz_id
        && p.art == Art::Steuer
    {
        super::ruecklage::steuerzahlung_loesen(h, umsatz)?;
    }
    h.conn
        .execute("DELETE FROM betrieb_posten WHERE id = ?1", params![id])?;
    super::rechnungen::status_nachziehen(h)?;
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!("Journalzeile „{}“ entfernt", p.titel()),
    )?;
    schritt.commit()
}

/// Entscheidet einen Prüffall am Jahreswechsel: Die Zeile zählt im gewählten Wirtschaftsjahr
/// (dem der Zahlung oder dem benachbarten).
pub fn jahreswechsel_entscheiden(h: &Haushalt, posten_id: i64, jahr: i32) -> Ergebnis<()> {
    h.schreibbar()?;
    let p = posten_laden(h, posten_id)?;
    let b = super::laden(h, p.betrieb_id)?;
    let zahljahr = b.wirtschaftsjahr(p.zahlungsdatum);
    if (jahr - zahljahr).abs() > 1 {
        return ungueltig(
            "Zur Wahl stehen nur das Jahr der Zahlung und das Jahr davor oder danach.",
        );
    }
    let schritt = h.schritt()?;
    let mut zuordnung = p.zuordnung_id;
    if let (Some(z), Some(umsatz_id)) = (p.zuordnung_id, p.umsatz_id) {
        steuern::entfernen(h, z)?;
        zuordnung = Some(steuern::zuordnen(
            h,
            &NeueZuordnung {
                umsatz_id,
                teil_id: p.teil_id,
                ziel: Ziel::Betrieb,
                ziel_id: p.betrieb_id,
                betrag: Some(p.betrag),
                jahr,
                art: p.art.als_text().into(),
                notiz: String::new(),
            },
        )?);
    }
    h.conn.execute(
        "UPDATE betrieb_posten SET jahr = ?2, jahreswechsel = 'entschieden', zuordnung_id = ?3 WHERE id = ?1",
        params![posten_id, jahr, zuordnung],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "betrieb",
        &format!("„{}“ zählt im Jahr {jahr}", p.titel()),
    )?;
    schritt.commit()
}

/// Ein Betrag, der in eine Zeile der EÜR eingeht.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beitrag {
    pub text: String,
    pub datum: Tag,
    pub betrag: Cent,
    pub posten_id: Option<i64>,
    pub anlage_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZeilenSumme {
    pub zeile: &'static Zeile,
    pub summe: Cent,
    pub beitraege: Vec<Beitrag>,
}

/// Die EÜR eines Wirtschaftsjahrs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Euer {
    pub betrieb_id: i64,
    pub jahr: i32,
    /// Nur Zeilen, in denen etwas steht, in der Reihenfolge des Formulars.
    pub zeilen: Vec<ZeilenSumme>,
    pub einnahmen: Cent,
    pub ausgaben: Cent,
    pub gewinn: Cent,
    /// Offene Prüffälle am Jahreswechsel in diesem Jahr.
    pub pruefaelle: usize,
}

impl Euer {
    pub fn summe(&self, kennung: &str) -> Cent {
        self.zeilen
            .iter()
            .find(|z| z.zeile.kennung == kennung)
            .map(|z| z.summe)
            .unwrap_or(Cent::NULL)
    }

    fn weg(&self, einnahme: bool) -> Vec<RechenZeile> {
        self.zeilen
            .iter()
            .filter(|z| z.zeile.einnahme == einnahme)
            .map(|z| RechenZeile {
                text: z.zeile.text.into(),
                betrag: z.summe.into(),
            })
            .collect()
    }

    pub fn einnahmen_kennzahl(&self) -> Kennzahl {
        Kennzahl {
            schluessel: schluessel::einnahmen(self.betrieb_id, self.jahr),
            titel: "Einnahmen".into(),
            betrag: self.einnahmen.into(),
            rechenweg: self.weg(true),
            untertitel: Some("nach Zahlungseingang".into()),
        }
    }

    pub fn ausgaben_kennzahl(&self) -> Kennzahl {
        Kennzahl {
            schluessel: schluessel::ausgaben(self.betrieb_id, self.jahr),
            titel: "Ausgaben".into(),
            betrag: self.ausgaben.into(),
            rechenweg: self.weg(false),
            untertitel: Some("nach Zahlung, mit Abschreibung".into()),
        }
    }

    pub fn gewinn_kennzahl(&self, vorlaeufig: Option<String>) -> Kennzahl {
        Kennzahl {
            schluessel: schluessel::gewinn(self.betrieb_id, self.jahr),
            titel: if self.gewinn.ist_negativ() {
                "Verlust".into()
            } else {
                "Gewinn".into()
            },
            betrag: self.gewinn.into(),
            rechenweg: vec![
                RechenZeile {
                    text: "Einnahmen".into(),
                    betrag: self.einnahmen.into(),
                },
                RechenZeile {
                    text: "Ausgaben".into(),
                    betrag: (-self.ausgaben).into(),
                },
            ],
            untertitel: vorlaeufig,
        }
    }

    /// **Umsatzsteuer-Zahllast** als Übersicht: vereinnahmte Umsatzsteuer − gezahlte Vorsteuer
    /// − schon an das Finanzamt gezahlt + vom Finanzamt erstattet. Positiv = noch zu zahlen.
    pub fn ust_zahllast(&self) -> Kennzahl {
        let vereinnahmt = self.summe(UST_VEREINNAHMT);
        let vorsteuer = self.summe(VORSTEUER);
        let gezahlt = self.summe(UST_GEZAHLT);
        let erstattet = self.summe(UST_ERSTATTET);
        let last = vereinnahmt - vorsteuer - gezahlt + erstattet;
        Kennzahl {
            schluessel: schluessel::ust_zahllast(self.betrieb_id, self.jahr),
            titel: "Umsatzsteuer noch zu zahlen".into(),
            betrag: last.into(),
            rechenweg: vec![
                RechenZeile {
                    text: "Vereinnahmte Umsatzsteuer".into(),
                    betrag: vereinnahmt.into(),
                },
                RechenZeile {
                    text: "Gezahlte Vorsteuer".into(),
                    betrag: (-vorsteuer).into(),
                },
                RechenZeile {
                    text: "Schon an das Finanzamt gezahlt".into(),
                    betrag: (-gezahlt).into(),
                },
                RechenZeile {
                    text: "Vom Finanzamt erstattet".into(),
                    betrag: erstattet.into(),
                },
            ],
            untertitel: Some(if last.ist_negativ() {
                "Übersicht – negativ heißt Erstattung".into()
            } else {
                "Übersicht – es wird nichts übermittelt".into()
            }),
        }
    }
}

/// Rechnet die EÜR eines Wirtschaftsjahrs: Journalzeilen nach ihrer Zeile, dazu Abschreibungen
/// aus dem Anlagenverzeichnis. Die eine Rechenstelle für alle Summen eines Betriebs.
pub fn euer(h: &Haushalt, b: &Betrieb, jahr: i32) -> Ergebnis<Euer> {
    let mut beitraege: Vec<(&'static str, Beitrag)> = Vec::new();
    let mut pruefaelle = 0;
    for p in posten(h, b.id, jahr)? {
        if p.jahreswechsel == "pruefen" {
            pruefaelle += 1;
        }
        for (kennung, betrag) in p.beitraege() {
            beitraege.push((
                kennung,
                Beitrag {
                    text: p.titel(),
                    datum: p.zahlungsdatum,
                    betrag,
                    posten_id: Some(p.id),
                    anlage_id: None,
                },
            ));
        }
    }
    let (_, wj_ende) = b.wj_grenzen(jahr);
    for a in anlagen::alle(h, b.id)? {
        let abzug = a.abzug_im_jahr(b, jahr);
        if abzug.afa != Cent::NULL {
            beitraege.push((
                if a.sofort { GWG } else { AFA },
                Beitrag {
                    text: a.name.clone(),
                    datum: if a.sofort { a.angeschafft } else { wj_ende },
                    betrag: abzug.afa,
                    posten_id: None,
                    anlage_id: Some(a.id),
                },
            ));
        }
        if abzug.restbuchwert != Cent::NULL {
            beitraege.push((
                RESTBUCHWERT,
                Beitrag {
                    text: a.name.clone(),
                    datum: a.abgang.unwrap_or(wj_ende),
                    betrag: abzug.restbuchwert,
                    posten_id: None,
                    anlage_id: Some(a.id),
                },
            ));
        }
    }
    let mut zeilen = Vec::new();
    let mut einnahmen = Cent::NULL;
    let mut ausgaben = Cent::NULL;
    for z in ZEILEN {
        let eigene: Vec<Beitrag> = beitraege
            .iter()
            .filter(|(k, _)| *k == z.kennung)
            .map(|(_, b)| b.clone())
            .collect();
        if eigene.is_empty() {
            continue;
        }
        let summe: Cent = eigene.iter().map(|b| b.betrag).sum();
        if z.einnahme {
            einnahmen += summe;
        } else {
            ausgaben += summe;
        }
        zeilen.push(ZeilenSumme {
            zeile: z,
            summe,
            beitraege: eigene,
        });
    }
    Ok(Euer {
        betrieb_id: b.id,
        jahr,
        zeilen,
        einnahmen,
        ausgaben,
        gewinn: einnahmen - ausgaben,
        pruefaelle,
    })
}

/// Buchungen auf Betriebskonten (Art „Betriebskonto“) im Wirtschaftsjahr, die noch nirgends
/// steuerlich zählen. Solange es welche gibt, sind die Summen vorläufig.
pub fn offene_buchungen(h: &Haushalt, b: &Betrieb, jahr: i32) -> Ergebnis<Vec<BuchungInfo>> {
    let (von, bis) = b.wj_grenzen(jahr);
    let mut stmt = h.conn.prepare(
        "SELECT u.id FROM umsatz u JOIN konto k ON k.id = u.konto_id
         JOIN betrieb_konto bk ON bk.konto_id = k.id
         WHERE bk.betrieb_id = ?1 AND k.art = 'betrieb' AND u.datum BETWEEN ?2 AND ?3 AND u.betrag_cent <> 0
           AND NOT EXISTS (SELECT 1 FROM steuer_zuordnung z WHERE z.umsatz_id = u.id)
         ORDER BY u.datum, u.id",
    )?;
    let ids: Vec<i64> = stmt
        .query_map(params![b.id, datum::iso(von), datum::iso(bis)], |r| {
            r.get(0)
        })?
        .collect::<Result<_, _>>()?;
    ids.into_iter()
        .map(|id| buchung_info(h, id, None))
        .collect()
}

/// Buchungen (und Teile aufgeteilter Buchungen) aller Konten, die noch nirgends steuerlich zählen
/// und zum Suchtext passen – zum Zuordnen privat bezahlter Betriebsausgaben. Höchstens 30,
/// die neuesten zuerst. Zeitraum: das Wirtschaftsjahr und die `tage` Tage davor und danach.
pub fn buchungen_suchen(
    h: &Haushalt,
    b: &Betrieb,
    jahr: i32,
    text: &str,
) -> Ergebnis<Vec<BuchungInfo>> {
    let (von, bis) = b.wj_grenzen(jahr);
    let puffer = Duration::days(super::zahl_einstellung(h, "betrieb.jahreswechsel_tage")?);
    let mut stmt = h.conn.prepare(
        "SELECT u.id, t.id FROM umsatz u LEFT JOIN umsatz_teil t ON t.umsatz_id = u.id
         WHERE u.datum BETWEEN ?1 AND ?2 AND u.betrag_cent <> 0
           AND NOT EXISTS (SELECT 1 FROM steuer_zuordnung z WHERE z.umsatz_id = u.id
                           AND (z.teil_id IS NULL OR z.teil_id = t.id))
         ORDER BY u.datum DESC, u.id DESC, t.id",
    )?;
    let ids: Vec<(i64, Option<i64>)> = stmt
        .query_map(
            params![datum::iso(von - puffer), datum::iso(bis + puffer)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?
        .collect::<Result<_, _>>()?;
    let woerter: Vec<String> = crate::suche::normalisieren(text)
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let mut treffer = Vec::new();
    for (umsatz_id, teil_id) in ids {
        let info = buchung_info(h, umsatz_id, teil_id)?;
        let heu = crate::suche::normalisieren(&format!(
            "{} {} {} {} {}",
            info.gegenpartei,
            info.zweck,
            info.konto,
            info.betrag.betrag().zahl(),
            datum::anzeigen(info.datum)
        ));
        if woerter.iter().all(|w| heu.contains(w.as_str())) {
            treffer.push(info);
            if treffer.len() == 30 {
                break;
            }
        }
    }
    Ok(treffer)
}
