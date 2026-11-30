//! Bekannte Exportformate, erkannt an ihrer Kopfzeile.
//!
//! Die Profile folgen den öffentlich beschriebenen bzw. üblichen Formaten (Stand 2026). Sie sind
//! mit erfundenen Beispieldateien getestet (`tests/daten/import/`), noch nicht mit echten
//! Exporten. Weicht ein echter Export ab, greift die allgemeine Spaltenerkennung mit Rückfrage.

use super::tabelle::Tabelle;
use super::text::{self, Dezimal};
use super::zuordnung::{Regeln, Zuordnung};
use crate::auszug::KontoHinweis;
use crate::datum::Tag;
use crate::geld::Cent;

pub struct Profil {
    /// Steht in `herkunft.format`, z. B. `csv-dkb`.
    pub kennung: &'static str,
    /// Für Menschen, z. B. „DKB-Export“.
    pub name: &'static str,
    /// Vereinfachte Spaltennamen, die alle in der Kopfzeile stehen müssen.
    pflicht: &'static [&'static str],
    regeln: fn(&[String], &[Vec<String>]) -> Regeln,
}

/// Index der ersten Spalte, deren vereinfachter Name einer der Namen ist.
fn sp(kopf: &[String], namen: &[&str]) -> Option<usize> {
    namen.iter().find_map(|n| kopf.iter().position(|k| k == n))
}

/// IBAN irgendwo im Vorspann (DKB: „Girokonto“;„DE00 …“ oder „Kontonummer:“;„DE00… / Girokonto“).
fn vorspann_konto(vorspann: &[Vec<String>], praefix: &str) -> Option<KontoHinweis> {
    for zeile in vorspann {
        for zelle in zeile {
            if let Some(iban) = text::iban_finden(zelle) {
                return Some(KontoHinweis {
                    iban: Some(iban),
                    sonstiges: None,
                });
            }
        }
    }
    // Ohne IBAN (z. B. Kreditkarte): „Karte“;„Visa Kreditkarte 4930 **** 1234“
    vorspann.iter().find_map(|z| {
        let name = text::einfach(z.first()?);
        let wert = z.get(1)?.trim();
        (["karte", "konto", "kontonummer", "kreditkarte"].contains(&name.as_str())
            && !wert.is_empty())
        .then(|| KontoHinweis {
            iban: None,
            sonstiges: Some(format!("{praefix}{wert}")),
        })
    })
}

/// „Kontostand vom 30.11.2026:“;„1.234,56 €“
fn vorspann_saldo(vorspann: &[Vec<String>]) -> Option<(Tag, Cent)> {
    vorspann.iter().find_map(|z| {
        let erste = z.first()?;
        if !text::einfach(erste).starts_with("kontostandvom") {
            return None;
        }
        let tag = erste
            .split_whitespace()
            .find_map(|w| text::datum_lesen(w.trim_end_matches(':')))?;
        let betrag = z
            .iter()
            .skip(1)
            .find_map(|c| text::betrag_lesen(c, Some(Dezimal::Komma)))?;
        Some((tag, betrag))
    })
}

fn finanzguru(k: &[String], _v: &[Vec<String>]) -> Regeln {
    Regeln {
        zuordnung: Zuordnung {
            datum: sp(k, &["buchungstag", "buchungsdatum"]),
            wertstellung: sp(k, &["wertstellung", "valuta", "valutadatum"]),
            betrag: sp(k, &["betrag"]),
            gegenpartei: sp(
                k,
                &[
                    "beguenstigterauftraggeber",
                    "zahlungsempfaengerauftraggeber",
                    "gegenpartei",
                ],
            ),
            verwendungszweck: sp(k, &["verwendungszweck"]),
            konto: sp(k, &["referenzkonto"]),
            waehrung: sp(k, &["waehrung"]),
            mandatsreferenz: sp(k, &["mandatsreferenz"]),
            glaeubiger_id: sp(k, &["glaeubigerid"]),
            gegen_iban: sp(k, &["ibanbeguenstigterauftraggeber"]),
            ..Zuordnung::default()
        },
        kontoname: sp(k, &["namereferenzkonto"]),
        dezimal: Some(Dezimal::Komma),
        ..Regeln::default()
    }
}

fn finanzblick(k: &[String], _v: &[Vec<String>]) -> Regeln {
    Regeln {
        zuordnung: Zuordnung {
            datum: sp(k, &["buchungsdatum"]),
            wertstellung: sp(k, &["wertstellungsdatum"]),
            betrag: sp(k, &["betrag"]),
            gegenpartei: sp(k, &["empfaenger"]),
            verwendungszweck: sp(k, &["verwendungszweck"]),
            buchungstext: sp(k, &["buchungstext"]),
            konto: sp(
                k,
                &[
                    "konto",
                    "kontoname",
                    "kontobezeichnung",
                    "auftragskonto",
                    "eigeneiban",
                ],
            ),
            mandatsreferenz: sp(k, &["mandatsreferenz"]),
            glaeubiger_id: sp(k, &["glaeubigerid"]),
            gegen_iban: sp(k, &["iban"]),
            ..Zuordnung::default()
        },
        dezimal: Some(Dezimal::Komma),
        ..Regeln::default()
    }
}

fn dkb(k: &[String], v: &[Vec<String>]) -> Regeln {
    Regeln {
        zuordnung: Zuordnung {
            datum: sp(k, &["buchungsdatum", "buchungstag"]),
            wertstellung: sp(k, &["wertstellung"]),
            status: sp(k, &["status"]),
            gegenpartei: sp(k, &["zahlungsempfaengerin", "auftraggeberbeguenstigter"]),
            verwendungszweck: sp(k, &["verwendungszweck"]),
            buchungstext: sp(k, &["umsatztyp", "buchungstext"]),
            betrag: sp(k, &["betrag", "betrageur"]),
            glaeubiger_id: sp(k, &["glaeubigerid"]),
            mandatsreferenz: sp(k, &["mandatsreferenz"]),
            gegen_iban: sp(k, &["iban"]),
            ..Zuordnung::default()
        },
        gegenpartei_eingang: sp(k, &["zahlungspflichtiger"]),
        konto_fest: vorspann_konto(v, "DKB "),
        endsaldo: vorspann_saldo(v),
        bank: "DKB",
        dezimal: Some(Dezimal::Komma),
        ..Regeln::default()
    }
}

fn dkb_karte(k: &[String], v: &[Vec<String>]) -> Regeln {
    Regeln {
        zuordnung: Zuordnung {
            datum: sp(k, &["belegdatum"]),
            wertstellung: sp(k, &["wertstellung"]),
            status: sp(k, &["status"]),
            gegenpartei: sp(k, &["beschreibung"]),
            buchungstext: sp(k, &["umsatztyp"]),
            betrag: sp(k, &["betrag", "betrageur"]),
            ..Zuordnung::default()
        },
        konto_fest: vorspann_konto(v, "DKB "),
        endsaldo: vorspann_saldo(v),
        bank: "DKB",
        dezimal: Some(Dezimal::Komma),
        ..Regeln::default()
    }
}

fn sparkasse(k: &[String], _v: &[Vec<String>]) -> Regeln {
    Regeln {
        zuordnung: Zuordnung {
            konto: sp(k, &["auftragskonto"]),
            datum: sp(k, &["buchungstag"]),
            wertstellung: sp(k, &["valutadatum"]),
            buchungstext: sp(k, &["buchungstext"]),
            verwendungszweck: sp(k, &["verwendungszweck"]),
            glaeubiger_id: sp(k, &["glaeubigerid"]),
            mandatsreferenz: sp(k, &["mandatsreferenz"]),
            gegenpartei: sp(k, &["beguenstigterzahlungspflichtiger"]),
            betrag: sp(k, &["betrag"]),
            waehrung: sp(k, &["waehrung"]),
            status: sp(k, &["info"]),
            gegen_iban: sp(k, &["kontonummeriban"]),
            ..Zuordnung::default()
        },
        bank: "Sparkasse",
        dezimal: Some(Dezimal::Komma),
        ..Regeln::default()
    }
}

fn commerzbank(k: &[String], _v: &[Vec<String>]) -> Regeln {
    Regeln {
        zuordnung: Zuordnung {
            datum: sp(k, &["buchungstag"]),
            wertstellung: sp(k, &["wertstellung"]),
            buchungstext: sp(k, &["umsatzart"]),
            verwendungszweck: sp(k, &["buchungstext"]),
            betrag: sp(k, &["betrag"]),
            waehrung: sp(k, &["waehrung"]),
            konto: sp(k, &["ibanauftraggeberkonto", "auftraggeberkonto"]),
            ..Zuordnung::default()
        },
        gegenpartei_aus_text: true,
        bank: "Commerzbank",
        dezimal: Some(Dezimal::Komma),
        ..Regeln::default()
    }
}

fn n26(k: &[String], _v: &[Vec<String>]) -> Regeln {
    let konto = sp(k, &["accountname", "kontoname"]);
    Regeln {
        zuordnung: Zuordnung {
            datum: sp(k, &["bookingdate", "buchungsdatum", "datum"]),
            wertstellung: sp(k, &["valuedate", "wertstellungsdatum"]),
            gegenpartei: sp(
                k,
                &["partnername", "namedeszahlungsbeteiligten", "empfaenger"],
            ),
            verwendungszweck: sp(k, &["paymentreference", "verwendungszweck"]),
            buchungstext: sp(k, &["type", "transaktionstyp"]),
            konto,
            betrag: sp(k, &["amounteur", "betrageur"]),
            gegen_iban: sp(k, &["partneriban"]),
            ..Zuordnung::default()
        },
        // Alte Exporte ohne Kontoname: ein Konto „N26“.
        konto_fest: konto.is_none().then(|| KontoHinweis {
            iban: None,
            sonstiges: Some("N26".into()),
        }),
        konto_praefix: "N26 ",
        bank: "N26",
        dezimal: Some(Dezimal::Punkt),
        ..Regeln::default()
    }
}

fn revolut(k: &[String], _v: &[Vec<String>]) -> Regeln {
    Regeln {
        zuordnung: Zuordnung {
            datum: sp(k, &["completeddate", "abschlussdatum"]),
            gegenpartei: sp(k, &["description", "beschreibung"]),
            buchungstext: sp(k, &["type", "art"]),
            betrag: sp(k, &["amount", "betrag"]),
            waehrung: sp(k, &["currency", "waehrung"]),
            status: sp(k, &["state", "status"]),
            konto: sp(k, &["product", "produkt"]),
            ..Zuordnung::default()
        },
        datum_ersatz: sp(k, &["starteddate", "startdatum"]),
        gebuehr: sp(k, &["fee", "gebuehr"]),
        saldo: sp(k, &["balance", "saldo"]),
        konto_praefix: "Revolut ",
        waehrung_im_kontonamen: true,
        bank: "Revolut",
        ..Regeln::default()
    }
}

/// Reihenfolge: genauere Profile zuerst.
pub const PROFILE: &[Profil] = &[
    Profil {
        kennung: "csv-finanzguru",
        name: "Finanzguru-Export",
        pflicht: &["buchungstag", "referenzkonto", "betrag"],
        regeln: finanzguru,
    },
    Profil {
        kennung: "csv-sparkasse",
        name: "Sparkasse-Export (CSV-CAMT)",
        pflicht: &["auftragskonto", "buchungstag", "valutadatum", "betrag"],
        regeln: sparkasse,
    },
    Profil {
        kennung: "csv-dkb",
        name: "DKB-Export",
        pflicht: &[
            "buchungsdatum",
            "zahlungsempfaengerin",
            "zahlungspflichtiger",
        ],
        regeln: dkb,
    },
    Profil {
        kennung: "csv-dkb",
        name: "DKB-Export",
        pflicht: &[
            "buchungstag",
            "wertstellung",
            "auftraggeberbeguenstigter",
            "betrageur",
        ],
        regeln: dkb,
    },
    Profil {
        kennung: "csv-dkb-karte",
        name: "DKB-Kreditkarten-Export",
        pflicht: &["belegdatum", "wertstellung", "beschreibung"],
        regeln: dkb_karte,
    },
    Profil {
        kennung: "csv-commerzbank",
        name: "Commerzbank-Export",
        pflicht: &[
            "buchungstag",
            "wertstellung",
            "umsatzart",
            "buchungstext",
            "betrag",
        ],
        regeln: commerzbank,
    },
    Profil {
        kennung: "csv-n26",
        name: "N26-Export",
        pflicht: &["bookingdate", "partnername", "amounteur"],
        regeln: n26,
    },
    Profil {
        kennung: "csv-n26",
        name: "N26-Export",
        pflicht: &["buchungsdatum", "namedeszahlungsbeteiligten", "betrageur"],
        regeln: n26,
    },
    Profil {
        kennung: "csv-n26",
        name: "N26-Export",
        pflicht: &["datum", "empfaenger", "transaktionstyp", "betrageur"],
        regeln: n26,
    },
    Profil {
        kennung: "csv-revolut",
        name: "Revolut-Export",
        pflicht: &[
            "product",
            "starteddate",
            "completeddate",
            "amount",
            "currency",
        ],
        regeln: revolut,
    },
    Profil {
        kennung: "csv-revolut",
        name: "Revolut-Export",
        pflicht: &[
            "produkt",
            "startdatum",
            "abschlussdatum",
            "betrag",
            "waehrung",
        ],
        regeln: revolut,
    },
    Profil {
        kennung: "csv-finanzblick",
        name: "finanzblick-Export",
        pflicht: &[
            "buchungsdatum",
            "wertstellungsdatum",
            "empfaenger",
            "verwendungszweck",
            "betrag",
        ],
        regeln: finanzblick,
    },
];

/// Sucht das passende Profil. Rückgabe: Profil, Zeile der Kopfzeile, Regeln.
pub fn erkennen(t: &Tabelle) -> Option<(&'static Profil, usize, Regeln)> {
    PROFILE.iter().find_map(|p| {
        let kopf = t.kopfzeile_mit(p.pflicht)?;
        let namen: Vec<String> = t.zeilen[kopf].iter().map(|c| text::einfach(c)).collect();
        Some((p, kopf, (p.regeln)(&namen, t.vorspann(kopf))))
    })
}
