//! Welche Spalte enthält was? Zuordnung von Spalten zu Bedeutungen, Vorschlag für unbekannte
//! Dateien und das eigentliche Lesen der Umsatzzeilen in Auszüge (je Konto und Währung einer).

use super::text::{self, Dezimal};
use crate::auszug::{Auszug, AuszugUmsatz, KontoHinweis};
use crate::datum::{self, Tag};
use crate::geld::{BetragAnzeige, Cent};
use serde::{Deserialize, Serialize};

/// Spalte (Index ab 0) je Bedeutung. `None` = gibt es in dieser Datei nicht.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zuordnung {
    pub datum: Option<usize>,
    pub wertstellung: Option<usize>,
    pub betrag: Option<usize>,
    pub soll: Option<usize>,
    pub haben: Option<usize>,
    pub vorzeichen: Option<usize>,
    pub gegenpartei: Option<usize>,
    pub verwendungszweck: Option<usize>,
    pub buchungstext: Option<usize>,
    pub konto: Option<usize>,
    pub waehrung: Option<usize>,
    pub status: Option<usize>,
    pub mandatsreferenz: Option<usize>,
    pub glaeubiger_id: Option<usize>,
    /// IBAN (oder Kontonummer als IBAN) der Gegenseite – P3, für Wächter und Verträge.
    pub gegen_iban: Option<usize>,
}

/// Eine Bedeutung, wie die Oberfläche sie zum Zuordnen anbietet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rolle {
    /// Feldname in [`Zuordnung`].
    pub kennung: &'static str,
    pub titel: &'static str,
    pub hinweis: &'static str,
}

pub const ROLLEN: &[Rolle] = &[
    Rolle {
        kennung: "datum",
        titel: "Buchungstag",
        hinweis: "Pflicht. Tag, an dem der Umsatz gebucht wurde.",
    },
    Rolle {
        kennung: "betrag",
        titel: "Betrag",
        hinweis: "Mit Vorzeichen: minus heißt Geld geht ab. Alternativ Ausgang und Eingang getrennt.",
    },
    Rolle {
        kennung: "soll",
        titel: "Ausgang (Soll)",
        hinweis: "Nur wenn Ausgänge in einer eigenen Spalte stehen.",
    },
    Rolle {
        kennung: "haben",
        titel: "Eingang (Haben)",
        hinweis: "Nur wenn Eingänge in einer eigenen Spalte stehen.",
    },
    Rolle {
        kennung: "vorzeichen",
        titel: "Kennzeichen Soll/Haben",
        hinweis: "Spalte mit „S“ oder „H“, falls der Betrag ohne Vorzeichen steht.",
    },
    Rolle {
        kennung: "gegenpartei",
        titel: "Empfänger oder Auftraggeber",
        hinweis: "",
    },
    Rolle {
        kennung: "verwendungszweck",
        titel: "Verwendungszweck",
        hinweis: "",
    },
    Rolle {
        kennung: "buchungstext",
        titel: "Art der Buchung",
        hinweis: "Zum Beispiel „Lastschrift“. Wird genommen, wenn der Verwendungszweck leer ist.",
    },
    Rolle {
        kennung: "wertstellung",
        titel: "Wertstellung",
        hinweis: "",
    },
    Rolle {
        kennung: "konto",
        titel: "Eigenes Konto",
        hinweis: "IBAN oder Name des eigenen Kontos, falls die Datei mehrere Konten enthält.",
    },
    Rolle {
        kennung: "waehrung",
        titel: "Währung",
        hinweis: "",
    },
    Rolle {
        kennung: "status",
        titel: "Status",
        hinweis: "Spalte mit „gebucht“ oder „vorgemerkt“.",
    },
    Rolle {
        kennung: "mandatsreferenz",
        titel: "Mandatsreferenz",
        hinweis: "",
    },
    Rolle {
        kennung: "glaeubiger_id",
        titel: "Gläubiger-ID",
        hinweis: "",
    },
    Rolle {
        kennung: "gegen_iban",
        titel: "IBAN der Gegenseite",
        hinweis: "Konto des Empfängers oder Auftraggebers – nicht das eigene Konto.",
    },
];

/// Zusätze bekannter Formate, die über eine einfache Zuordnung hinausgehen.
#[derive(Clone, Debug, Default)]
pub struct Regeln {
    pub zuordnung: Zuordnung,
    /// Ersatzspalte für den Buchungstag, wenn er leer ist (z. B. noch nicht abgeschlossen).
    pub datum_ersatz: Option<usize>,
    /// Gegenpartei bei Eingängen, wenn die Datei dafür eine eigene Spalte hat (DKB).
    pub gegenpartei_eingang: Option<usize>,
    /// Gebühr, die zusätzlich vom Betrag abgeht (Revolut).
    pub gebuehr: Option<usize>,
    /// Kontostand nach dem Umsatz (Revolut): der letzte wird Endsaldo.
    pub saldo: Option<usize>,
    /// Name des eigenen Kontos, wenn die IBAN in einer anderen Spalte steht (Finanzguru).
    pub kontoname: Option<usize>,
    /// Konto für alle Zeilen (aus dem Vorspann der Datei), wenn es keine Kontospalte gibt.
    pub konto_fest: Option<KontoHinweis>,
    /// Vor Kontonamen aus der Kontospalte setzen, z. B. „N26 “.
    pub konto_praefix: &'static str,
    /// Währung an den Kontonamen hängen (je Währung ein Konto, Revolut).
    pub waehrung_im_kontonamen: bool,
    /// Gegenpartei aus dem Anfang des Buchungstexts nehmen (Commerzbank).
    pub gegenpartei_aus_text: bool,
    /// Endsaldo aus dem Vorspann (Tag, Betrag).
    pub endsaldo: Option<(Tag, Cent)>,
    /// Bank, falls bekannt – für den Namen eines neu angelegten Kontos.
    pub bank: &'static str,
    pub dezimal: Option<Dezimal>,
}

/// Ein Auszug mit Vorschlag für den Namen eines neuen Kontos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teil {
    pub auszug: Auszug,
    pub kontoname: String,
}

fn zelle(zeile: &[String], spalte: Option<usize>) -> &str {
    spalte
        .and_then(|i| zeile.get(i))
        .map(String::as_str)
        .unwrap_or("")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Zustand {
    Gebucht,
    Vorgemerkt,
    Weglassen,
}

fn zustand_aus(text: &str) -> Zustand {
    let t = text::einfach(text);
    if t.is_empty() {
        return Zustand::Gebucht;
    }
    for weg in [
        "storn",
        "reverted",
        "declined",
        "failed",
        "abgelehnt",
        "fehlgeschlagen",
        "rueckgaengig",
        "zurueckgegeben",
        "cancel",
    ] {
        if t.contains(weg) {
            return Zustand::Weglassen;
        }
    }
    for vor in [
        "vorgemerkt",
        "vormerkung",
        "pending",
        "ausstehend",
        "nichtgebucht",
        "inbearbeitung",
        "reserviert",
        "offen",
    ] {
        if t.contains(vor) {
            return Zustand::Vorgemerkt;
        }
    }
    Zustand::Gebucht
}

/// Ergebnis einer gelesenen Zeile.
pub enum Zeile {
    Umsatz {
        konto: String,
        kontoname: String,
        waehrung: String,
        saldo: Option<Cent>,
        umsatz: Box<AuszugUmsatz>,
    },
    Weglassen,
    Fehler(String),
}

/// Gegenpartei aus dem Anfang eines zusammengefassten Buchungstexts.
fn gegenpartei_aus(text: &str) -> String {
    let mut ende = text.len();
    for marke in [
        " End-to-End",
        " Mandatsref",
        " Gläubiger",
        " Kartenzahlung",
        " Lastschrift",
        "//",
        " Dauerauftrag",
        " Überweisung",
    ] {
        if let Some(p) = text.find(marke) {
            ende = ende.min(p);
        }
    }
    let kopf = text[..ende].trim();
    kopf.chars().take(60).collect::<String>().trim().to_string()
}

impl Regeln {
    /// Liest eine Datenzeile.
    pub fn zeile(&self, z: &[String], stil: Option<Dezimal>) -> Zeile {
        let zo = &self.zuordnung;
        let status_text = zelle(z, zo.status);
        let mut zustand = zustand_aus(status_text);
        if zustand == Zustand::Weglassen {
            return Zeile::Weglassen;
        }
        let datum_text = zelle(z, zo.datum);
        let wert = text::datum_lesen(zelle(z, zo.wertstellung));
        let datum = match text::datum_lesen(datum_text) {
            Some(d) => d,
            None => {
                let ersatz = text::datum_lesen(zelle(z, self.datum_ersatz));
                match (datum_text.is_empty(), ersatz, wert) {
                    (true, Some(e), _) => e,
                    // Kein Buchungstag, aber eine Wertstellung: noch nicht gebucht.
                    (true, None, Some(w)) => {
                        zustand = Zustand::Vorgemerkt;
                        w
                    }
                    _ => {
                        if zustand_aus(datum_text) == Zustand::Vorgemerkt
                            && let Some(w) = wert
                        {
                            zustand = Zustand::Vorgemerkt;
                            w
                        } else {
                            return Zeile::Fehler(format!(
                                "„{}“ ist kein Datum",
                                if datum_text.is_empty() {
                                    "(leer)"
                                } else {
                                    datum_text
                                }
                            ));
                        }
                    }
                }
            }
        };
        let stil = self.dezimal.or(stil);
        let mut betrag = if zo.betrag.is_some() {
            match text::betrag_lesen(zelle(z, zo.betrag), stil) {
                Some(b) => b,
                None => {
                    return Zeile::Fehler(format!("„{}“ ist kein Betrag", zelle(z, zo.betrag)));
                }
            }
        } else if zo.soll.is_some() || zo.haben.is_some() {
            let soll = text::betrag_lesen(zelle(z, zo.soll), stil).map(Cent::betrag);
            let haben = text::betrag_lesen(zelle(z, zo.haben), stil).map(Cent::betrag);
            if soll.is_none() && haben.is_none() {
                return Zeile::Fehler("Weder Ausgang noch Eingang lesbar".into());
            }
            haben.unwrap_or_default() - soll.unwrap_or_default()
        } else {
            return Zeile::Fehler("Keine Spalte für den Betrag".into());
        };
        if zo.vorzeichen.is_some() {
            let k = text::einfach(zelle(z, zo.vorzeichen));
            if k.starts_with('s') || k.starts_with('d') || k.starts_with("belast") || k == "-" {
                betrag = -betrag.betrag();
            } else if k.starts_with('h') || k.starts_with('c') || k.starts_with("gutschr") {
                betrag = betrag.betrag();
            }
        }
        if let Some(g) = text::betrag_lesen(zelle(z, self.gebuehr), stil) {
            betrag -= g.betrag();
        }
        let mut gegenpartei = zelle(z, zo.gegenpartei).to_string();
        if !betrag.ist_negativ()
            && self.gegenpartei_eingang.is_some()
            && !zelle(z, self.gegenpartei_eingang).is_empty()
        {
            gegenpartei = zelle(z, self.gegenpartei_eingang).to_string();
        }
        let mut zweck = zelle(z, zo.verwendungszweck).to_string();
        if zweck.is_empty() {
            zweck = zelle(z, zo.buchungstext).to_string();
        }
        if gegenpartei.is_empty() && self.gegenpartei_aus_text {
            gegenpartei = gegenpartei_aus(&zweck);
        }
        let (mref, cred) = text::sepa_angaben(&zweck);
        let leer_ist_none = |s: &str| (!s.is_empty()).then(|| s.to_string());
        let waehrung = match zelle(z, zo.waehrung) {
            "" => "EUR".to_string(),
            w => w.to_uppercase(),
        };
        let konto = zelle(z, zo.konto).to_string();
        let kontoname = zelle(z, self.kontoname).to_string();
        Zeile::Umsatz {
            saldo: text::betrag_lesen(zelle(z, self.saldo), stil),
            umsatz: Box::new(AuszugUmsatz {
                datum,
                wertstellung: wert,
                betrag,
                gegenpartei,
                verwendungszweck: zweck,
                mandatsreferenz: leer_ist_none(zelle(z, zo.mandatsreferenz)).or(mref),
                glaeubiger_id: leer_ist_none(zelle(z, zo.glaeubiger_id)).or(cred),
                gegen_iban: Some(zelle(z, zo.gegen_iban))
                    .filter(|i| text::ist_iban(i))
                    .map(crate::auszug::iban_normal),
                vorgemerkt: zustand == Zustand::Vorgemerkt,
            }),
            konto,
            kontoname,
            waehrung,
        }
    }

    /// Wandelt die Datenzeilen in Auszüge – je eigenem Konto und Währung einer.
    /// Rückgabe: Auszüge und Hinweise zu Zeilen, die nicht gelesen werden konnten.
    pub fn anwenden(&self, daten: &[Vec<String>]) -> (Vec<Teil>, Vec<String>) {
        let stil = self.dezimal.or_else(|| {
            text::stil_der_spalte(
                daten
                    .iter()
                    .flat_map(|z| {
                        [
                            zo_zelle(z, self.zuordnung.betrag),
                            zo_zelle(z, self.zuordnung.soll),
                            zo_zelle(z, self.zuordnung.haben),
                        ]
                    })
                    .filter(|s| !s.is_empty()),
            )
        });
        struct Gruppe {
            schluessel: (String, String),
            kontoname: String,
            umsaetze: Vec<AuszugUmsatz>,
            /// Kontostand nach gebuchten Umsätzen: (Tag, Zeilennummer, Stand)
            saldi: Vec<(Tag, usize, Cent)>,
        }
        let mut gruppen: Vec<Gruppe> = Vec::new();
        let mut fehler = Vec::new();
        for (nr, z) in daten.iter().enumerate() {
            match self.zeile(z, stil) {
                Zeile::Weglassen => {}
                Zeile::Fehler(f) => {
                    // Zeilen mit nur einer gefüllten Zelle (Summen, Fußnoten) still übergehen.
                    if z.iter().filter(|c| !c.is_empty()).count() > 1 {
                        fehler.push(format!("Zeile {}: {f}", nr + 1));
                    }
                }
                Zeile::Umsatz {
                    konto,
                    kontoname,
                    waehrung,
                    saldo,
                    umsatz,
                } => {
                    let schluessel = (konto, waehrung);
                    let g = match gruppen.iter_mut().position(|g| g.schluessel == schluessel) {
                        Some(i) => &mut gruppen[i],
                        None => {
                            gruppen.push(Gruppe {
                                schluessel,
                                kontoname,
                                umsaetze: Vec::new(),
                                saldi: Vec::new(),
                            });
                            gruppen.last_mut().expect("eben angelegt")
                        }
                    };
                    if !umsatz.vorgemerkt
                        && let Some(saldo) = saldo
                    {
                        g.saldi.push((umsatz.datum, nr, saldo));
                    }
                    g.umsaetze.push(*umsatz);
                }
            }
        }
        let teile = gruppen
            .into_iter()
            .map(|g| {
                let (konto, waehrung) = g.schluessel;
                let hinweis = self.hinweis(&konto, &waehrung);
                let von = g.umsaetze.iter().map(|u| u.datum).min();
                let mut bis = g
                    .umsaetze
                    .iter()
                    .map(|u| u.datum)
                    .max()
                    .unwrap_or(datum::Tag::MIN);
                // Stand nach dem letzten Umsatz; am selben Tag zählt die Reihenfolge der Datei.
                let aufsteigend =
                    g.umsaetze.first().map(|u| u.datum) <= g.umsaetze.last().map(|u| u.datum);
                let mut endsaldo = g
                    .saldi
                    .iter()
                    .max_by_key(|(tag, nr, _)| {
                        (
                            *tag,
                            if aufsteigend {
                                *nr as i64
                            } else {
                                -(*nr as i64)
                            },
                        )
                    })
                    .map(|(_, _, s)| *s);
                if let Some((tag, saldo)) = self.endsaldo
                    && waehrung == "EUR"
                {
                    endsaldo = Some(saldo);
                    bis = bis.max(tag);
                }
                let kontoname = self.kontoname_fuer(&hinweis, &g.kontoname);
                Teil {
                    auszug: Auszug {
                        konto: hinweis,
                        von,
                        bis,
                        anfangssaldo: None,
                        endsaldo,
                        waehrung,
                        umsaetze: g.umsaetze,
                    },
                    kontoname,
                }
            })
            .collect();
        (teile, fehler)
    }

    fn hinweis(&self, konto: &str, waehrung: &str) -> KontoHinweis {
        if konto.is_empty() {
            let mut h = self.konto_fest.clone().unwrap_or_default();
            if self.waehrung_im_kontonamen
                && let Some(s) = &h.sonstiges
            {
                h.sonstiges = Some(format!("{s} {waehrung}"));
            }
            return h;
        }
        if text::ist_iban(konto) {
            return KontoHinweis {
                iban: Some(crate::auszug::iban_normal(konto)),
                sonstiges: None,
            };
        }
        let mut name = format!("{}{}", self.konto_praefix, konto);
        if self.waehrung_im_kontonamen {
            name = format!("{name} {waehrung}");
        }
        KontoHinweis {
            iban: None,
            sonstiges: Some(name),
        }
    }

    fn kontoname_fuer(&self, h: &KontoHinweis, kontoname: &str) -> String {
        let bank = self.bank;
        if !kontoname.is_empty() {
            return if bank.is_empty() || kontoname.contains(bank) {
                kontoname.to_string()
            } else {
                format!("{kontoname} {bank}")
            };
        }
        if let Some(s) = &h.sonstiges {
            return s.clone();
        }
        let ende: String = h
            .iban
            .as_deref()
            .map(|i| {
                i.chars()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect()
            })
            .unwrap_or_default();
        match (bank.is_empty(), ende.is_empty()) {
            (false, false) => format!("{bank} …{ende}"),
            (true, false) => format!("Konto …{ende}"),
            (false, true) => bank.to_string(),
            (true, true) => "Neues Konto".to_string(),
        }
    }
}

fn zo_zelle(z: &[String], spalte: Option<usize>) -> &str {
    zelle(z, spalte)
}

// ── Vorschlag für unbekannte Dateien ──

/// Namen, an denen eine Bedeutung erkannt wird (vereinfacht, siehe `text::einfach`).
/// Zuerst genaue Treffer, dann „enthält“.
const NAMEN: &[(&str, &[&str])] = &[
    (
        "datum",
        &[
            "buchungstag",
            "buchungsdatum",
            "datum",
            "date",
            "bookingdate",
            "transaktionsdatum",
            "belegdatum",
            "completeddate",
            "buchung",
            "abschlussdatum",
            "tag",
        ],
    ),
    (
        "wertstellung",
        &[
            "wertstellung",
            "valuta",
            "valutadatum",
            "wertstellungsdatum",
            "valuedate",
            "wert",
        ],
    ),
    (
        "soll",
        &[
            "soll",
            "ausgang",
            "ausgaben",
            "debit",
            "belastung",
            "abgang",
        ],
    ),
    (
        "haben",
        &[
            "haben",
            "eingang",
            "einnahmen",
            "credit",
            "gutschrift",
            "zugang",
        ],
    ),
    (
        "vorzeichen",
        &["sollhaben", "sh", "kennzeichen", "debitcredit"],
    ),
    (
        "betrag",
        &[
            "betrag",
            "betrageur",
            "amount",
            "umsatz",
            "summe",
            "betragineur",
            "amounteur",
        ],
    ),
    (
        "gegenpartei",
        &[
            "beguenstigterzahlungspflichtiger",
            "auftraggeberbeguenstigter",
            "empfaenger",
            "auftraggeber",
            "beguenstigter",
            "zahlungsempfaenger",
            "zahlungspflichtiger",
            "name",
            "partnername",
            "payee",
            "partner",
            "counterparty",
            "gegenpartei",
            "empfaengerauftraggeber",
        ],
    ),
    (
        "verwendungszweck",
        &[
            "verwendungszweck",
            "zweck",
            "paymentreference",
            "reference",
            "memo",
            "beschreibung",
            "description",
            "buchungsdetails",
            "text",
            "bemerkung",
            "notiz",
        ],
    ),
    (
        "buchungstext",
        &[
            "buchungstext",
            "umsatzart",
            "transaktionstyp",
            "type",
            "art",
            "buchungsart",
            "typ",
            "vorgang",
        ],
    ),
    (
        "konto",
        &[
            "auftragskonto",
            "referenzkonto",
            "eigeneskonto",
            "konto",
            "accountname",
            "account",
            "ibanauftraggeberkonto",
            "kontoname",
        ],
    ),
    ("waehrung", &["waehrung", "currency", "ccy", "whrg"]),
    ("status", &["status", "state", "info", "buchungsstatus"]),
    (
        "mandatsreferenz",
        &["mandatsreferenz", "mandat", "mandateid", "mandatsref"],
    ),
    (
        "glaeubiger_id",
        &[
            "glaeubigerid",
            "glaeubiger",
            "creditorid",
            "glaeubigeridentifikation",
        ],
    ),
    (
        "gegen_iban",
        &[
            "ibanbeguenstigterauftraggeber",
            "kontonummeriban",
            "partneriban",
            "gegeniban",
            "ibangegenkonto",
            "gegenkontoiban",
            "ibangegenseite",
            "empfaengeriban",
            "ibanempfaenger",
            "ibandesempfaengers",
            "ibanzahlungsbeteiligter",
            "counterpartyiban",
        ],
    ),
];

/// Zu allgemeine Wörter: nur als ganzer Spaltenname, nicht als Teil eines längeren.
const NUR_GENAU: &[&str] = &[
    "konto", "account", "name", "text", "date", "type", "info", "state", "summe", "umsatz",
    "status",
];

fn setzen(z: &mut Zuordnung, rolle: &str, spalte: usize) {
    let feld = match rolle {
        "datum" => &mut z.datum,
        "wertstellung" => &mut z.wertstellung,
        "betrag" => &mut z.betrag,
        "soll" => &mut z.soll,
        "haben" => &mut z.haben,
        "vorzeichen" => &mut z.vorzeichen,
        "gegenpartei" => &mut z.gegenpartei,
        "verwendungszweck" => &mut z.verwendungszweck,
        "buchungstext" => &mut z.buchungstext,
        "konto" => &mut z.konto,
        "waehrung" => &mut z.waehrung,
        "status" => &mut z.status,
        "mandatsreferenz" => &mut z.mandatsreferenz,
        "glaeubiger_id" => &mut z.glaeubiger_id,
        "gegen_iban" => &mut z.gegen_iban,
        _ => return,
    };
    if feld.is_none() {
        *feld = Some(spalte);
    }
}

fn belegt(z: &Zuordnung) -> Vec<usize> {
    [
        z.datum,
        z.wertstellung,
        z.betrag,
        z.soll,
        z.haben,
        z.vorzeichen,
        z.gegenpartei,
        z.verwendungszweck,
        z.buchungstext,
        z.konto,
        z.waehrung,
        z.status,
        z.mandatsreferenz,
        z.glaeubiger_id,
        z.gegen_iban,
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn ist_gesetzt(z: &Zuordnung, rolle: &str) -> bool {
    match rolle {
        "datum" => z.datum.is_some(),
        "wertstellung" => z.wertstellung.is_some(),
        "betrag" => z.betrag.is_some(),
        "soll" => z.soll.is_some(),
        "haben" => z.haben.is_some(),
        "vorzeichen" => z.vorzeichen.is_some(),
        "gegenpartei" => z.gegenpartei.is_some(),
        "verwendungszweck" => z.verwendungszweck.is_some(),
        "buchungstext" => z.buchungstext.is_some(),
        "konto" => z.konto.is_some(),
        "waehrung" => z.waehrung.is_some(),
        "status" => z.status.is_some(),
        "mandatsreferenz" => z.mandatsreferenz.is_some(),
        "glaeubiger_id" => z.glaeubiger_id.is_some(),
        "gegen_iban" => z.gegen_iban.is_some(),
        _ => true,
    }
}

/// Schlägt eine Zuordnung vor: zuerst nach den Spaltennamen, dann nach dem Inhalt.
pub fn vorschlagen(kopf: &[String], daten: &[Vec<String>]) -> Zuordnung {
    let namen: Vec<String> = kopf.iter().map(|k| text::einfach(k)).collect();
    let mut z = Zuordnung::default();
    // 1. genaue Treffer, 2. Spaltenname enthält das Wort (mindestens 4 Buchstaben)
    for genau in [true, false] {
        for (rolle, woerter) in NAMEN {
            if ist_gesetzt(&z, rolle) {
                continue;
            }
            'suche: for w in *woerter {
                for (i, n) in namen.iter().enumerate() {
                    if belegt(&z).contains(&i) || n.is_empty() {
                        continue;
                    }
                    let passt = if genau {
                        n == w
                    } else {
                        w.len() >= 4
                            && !NUR_GENAU.contains(w)
                            && n.contains(w)
                            && !["ursprung", "fremd", "original"]
                                .iter()
                                .any(|x| n.contains(x))
                            && (*rolle == "konto"
                                || *rolle == "gegen_iban"
                                || !["iban", "bic", "blz", "kontonummer"]
                                    .iter()
                                    .any(|x| n.contains(x)))
                    };
                    if passt {
                        setzen(&mut z, rolle, i);
                        break 'suche;
                    }
                }
            }
        }
    }
    // Soll/Haben nur zusammen mit fehlendem Betrag sinnvoll.
    if z.betrag.is_some() && z.soll.is_some() != z.haben.is_some() {
        z.soll = None;
        z.haben = None;
    }
    // Nach Inhalt: Spalte, in der fast alles ein Datum bzw. ein Betrag ist.
    let probe: Vec<&Vec<String>> = daten.iter().take(50).collect();
    let anteil = |i: usize, f: &dyn Fn(&str) -> bool| -> bool {
        let werte: Vec<&str> = probe
            .iter()
            .filter_map(|z| z.get(i).map(String::as_str))
            .filter(|s| !s.is_empty())
            .collect();
        !werte.is_empty() && werte.iter().filter(|w| f(w)).count() * 10 >= werte.len() * 8
    };
    if z.datum.is_none()
        && let Some(i) = (0..kopf.len())
            .filter(|i| !belegt(&z).contains(i))
            .find(|i| anteil(*i, &|w| text::datum_lesen(w).is_some()))
    {
        z.datum = Some(i);
    }
    if z.betrag.is_none()
        && z.soll.is_none()
        && z.haben.is_none()
        && let Some(i) = (0..kopf.len())
            .filter(|i| !belegt(&z).contains(i))
            .find(|i| {
                anteil(*i, &|w| {
                    text::betrag_lesen(w, None).is_some() && (w.contains(',') || w.contains('.'))
                })
            })
    {
        z.betrag = Some(i);
    }
    z
}

/// Was die Zuordnung aus den ersten Zeilen liest – damit man vor dem Bestätigen sieht, ob es passt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Spaltenprobe {
    pub zeilen: Vec<ProbeZeile>,
    /// Lesbare Umsatzzeilen insgesamt.
    pub lesbar: usize,
    pub fehlerhaft: usize,
    /// Was noch fehlt, z. B. „Bitte die Spalte für den Buchungstag wählen.“ Leer = bereit.
    pub fehlt: Vec<String>,
    pub bereit: bool,
    /// Fertiger Satz, z. B. „40 von 40 Zeilen lesbar.“
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProbeZeile {
    pub datum: String,
    pub betrag: Option<BetragAnzeige>,
    pub gegenpartei: String,
    pub verwendungszweck: String,
    /// „vorgemerkt“ oder leer.
    pub stand: String,
    /// Gesetzt, wenn die Zeile nicht gelesen werden kann.
    pub fehler: Option<String>,
}

pub fn probe(zuordnung: &Zuordnung, daten: &[Vec<String>]) -> Spaltenprobe {
    let mut fehlt = Vec::new();
    if zuordnung.datum.is_none() {
        fehlt.push("Bitte die Spalte für den Buchungstag wählen.".to_string());
    }
    if zuordnung.betrag.is_none() && zuordnung.soll.is_none() && zuordnung.haben.is_none() {
        fehlt
            .push("Bitte die Spalte für den Betrag wählen (oder Ausgang und Eingang).".to_string());
    }
    let mut doppelt = belegt(zuordnung);
    doppelt.sort_unstable();
    if doppelt.windows(2).any(|p| p[0] == p[1]) {
        fehlt.push("Eine Spalte ist mehrfach gewählt. Jede Spalte bitte nur einmal.".to_string());
    }
    let regeln = Regeln {
        zuordnung: zuordnung.clone(),
        ..Regeln::default()
    };
    let stil = text::stil_der_spalte(
        daten
            .iter()
            .flat_map(|z| {
                [
                    zelle(z, zuordnung.betrag),
                    zelle(z, zuordnung.soll),
                    zelle(z, zuordnung.haben),
                ]
            })
            .filter(|s| !s.is_empty()),
    );
    let mut zeilen = Vec::new();
    let (mut lesbar, mut fehlerhaft) = (0, 0);
    for z in daten {
        let roh = |fehler: Option<String>| ProbeZeile {
            datum: zelle(z, zuordnung.datum).to_string(),
            betrag: None,
            gegenpartei: zelle(z, zuordnung.gegenpartei).to_string(),
            verwendungszweck: zelle(z, zuordnung.verwendungszweck).to_string(),
            stand: String::new(),
            fehler,
        };
        let probezeile = if !fehlt.is_empty() {
            roh(None)
        } else {
            match regeln.zeile(z, stil) {
                Zeile::Umsatz { umsatz, .. } => {
                    lesbar += 1;
                    ProbeZeile {
                        datum: datum::anzeigen(umsatz.datum),
                        betrag: Some(umsatz.betrag.into()),
                        gegenpartei: umsatz.gegenpartei,
                        verwendungszweck: umsatz.verwendungszweck,
                        stand: if umsatz.vorgemerkt {
                            "vorgemerkt".into()
                        } else {
                            String::new()
                        },
                        fehler: None,
                    }
                }
                Zeile::Weglassen => continue,
                Zeile::Fehler(f) => {
                    if z.iter().filter(|c| !c.is_empty()).count() <= 1 {
                        continue;
                    }
                    fehlerhaft += 1;
                    roh(Some(f))
                }
            }
        };
        if zeilen.len() < 5 {
            zeilen.push(probezeile);
        }
    }
    if fehlt.is_empty() && lesbar == 0 {
        fehlt.push("Mit dieser Zuordnung lässt sich keine Zeile lesen.".to_string());
    }
    let gesamt = lesbar + fehlerhaft;
    let text = if !fehlt.is_empty() {
        fehlt.join(" ")
    } else if fehlerhaft == 0 {
        format!(
            "Alle {lesbar} Zeile{} lesbar.",
            if lesbar == 1 { "" } else { "n" }
        )
    } else {
        format!("{lesbar} von {gesamt} Zeilen lesbar. {fehlerhaft} werden übergangen.")
    };
    Spaltenprobe {
        zeilen,
        lesbar,
        fehlerhaft,
        bereit: fehlt.is_empty(),
        fehlt,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn vorschlag_nach_namen_und_inhalt() {
        let kopf = s(&["Tag", "Wer", "Wofür", "Euro", "Notiz"]);
        let daten = vec![
            s(&["01.11.2026", "Bäckerei", "Brötchen", "-4,80", ""]),
            s(&["02.11.2026", "Firma", "Lohn", "2.000,00", ""]),
        ];
        let z = vorschlagen(&kopf, &daten);
        assert_eq!(z.datum, Some(0));
        assert_eq!(z.betrag, Some(3));
        let kopf = s(&[
            "Buchungstag",
            "Valuta",
            "Empfänger",
            "Verwendungszweck",
            "Soll",
            "Haben",
        ]);
        let z = vorschlagen(&kopf, &[]);
        assert_eq!(
            (
                z.datum,
                z.wertstellung,
                z.gegenpartei,
                z.verwendungszweck,
                z.soll,
                z.haben,
                z.betrag
            ),
            (Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), None)
        );
    }

    #[test]
    fn soll_haben_und_kennzeichen() {
        let r = Regeln {
            zuordnung: Zuordnung {
                datum: Some(0),
                soll: Some(1),
                haben: Some(2),
                ..Zuordnung::default()
            },
            ..Regeln::default()
        };
        let (teile, fehler) = r.anwenden(&[
            s(&["01.11.2026", "4,80", ""]),
            s(&["02.11.2026", "", "100,00"]),
            s(&["Summe", "4,80", "100,00"]),
        ]);
        assert_eq!(fehler.len(), 1);
        let u = &teile[0].auszug.umsaetze;
        assert_eq!(
            (u[0].betrag, u[1].betrag),
            (Cent::new(-480), Cent::new(10_000))
        );
        let r = Regeln {
            zuordnung: Zuordnung {
                datum: Some(0),
                betrag: Some(1),
                vorzeichen: Some(2),
                ..Zuordnung::default()
            },
            ..Regeln::default()
        };
        let (teile, _) = r.anwenden(&[
            s(&["01.11.2026", "4,80", "S"]),
            s(&["01.11.2026", "4,80", "H"]),
        ]);
        let u = &teile[0].auszug.umsaetze;
        assert_eq!(
            (u[0].betrag, u[1].betrag),
            (Cent::new(-480), Cent::new(480))
        );
    }

    #[test]
    fn mehrere_konten_und_vormerkungen() {
        let r = Regeln {
            zuordnung: Zuordnung {
                datum: Some(0),
                betrag: Some(1),
                konto: Some(2),
                status: Some(3),
                ..Zuordnung::default()
            },
            ..Regeln::default()
        };
        let (teile, fehler) = r.anwenden(&[
            s(&[
                "01.11.2026",
                "-1,00",
                "DE00 1111 2222 3333 4444 55",
                "gebucht",
            ]),
            s(&[
                "30.11.2026",
                "-2,00",
                "DE00 1111 2222 3333 4444 55",
                "vorgemerkt",
            ]),
            s(&["02.11.2026", "-3,00", "Tagesgeld", ""]),
            s(&["03.11.2026", "-4,00", "Tagesgeld", "storniert"]),
        ]);
        assert!(fehler.is_empty());
        assert_eq!(teile.len(), 2);
        assert_eq!(
            teile[0].auszug.konto.iban.as_deref(),
            Some("DE00111122223333444455")
        );
        assert!(teile[0].auszug.umsaetze[1].vorgemerkt);
        assert_eq!(teile[0].auszug.bis, date!(2026 - 11 - 30));
        assert_eq!(
            teile[1].auszug.konto.sonstiges.as_deref(),
            Some("Tagesgeld")
        );
        assert_eq!(teile[1].auszug.umsaetze.len(), 1);
    }

    #[test]
    fn probe_meldet_was_fehlt() {
        let p = probe(&Zuordnung::default(), &[s(&["01.11.2026", "-1,00"])]);
        assert!(!p.bereit);
        assert_eq!(p.fehlt.len(), 2);
        let z = Zuordnung {
            datum: Some(0),
            betrag: Some(1),
            ..Zuordnung::default()
        };
        let p = probe(&z, &[s(&["01.11.2026", "-1,00"]), s(&["kaputt", "x"])]);
        assert!(p.bereit);
        assert_eq!((p.lesbar, p.fehlerhaft), (1, 1));
        assert_eq!(p.zeilen[0].betrag.as_ref().unwrap().text, "−1,00 €");
        assert_eq!(p.text, "1 von 2 Zeilen lesbar. 1 werden übergangen.");
    }
}
