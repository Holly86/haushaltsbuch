//! Fertige Seite Geld › Monatsabschluss. Alle Zahlen kommen aus [`super::stand`] bzw.
//! `kategorien::summen`, alle Texte sind fertig formuliert. Die Oberfläche zeigt nur an.

use super::KONTROLLBUCHUNG_TEXT;
use super::punkte::{self, Gruppe};
use super::sperre::{self, Abschluss};
use super::stand::{self, KontoMonat, Status, Vergleich, betrag};
use crate::datum::{self, Tag};
use crate::erfassen::Sprung;
use crate::geld::{BetragAnzeige, Cent};
use crate::kategorien::summen::{self, Filter};
use crate::plan::kalender::Monat;
use crate::rechnen::{Kennzahl, RechenZeile};
use crate::{Ergebnis, Haushalt};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NachweisAnzeige {
    pub betrag: BetragAnzeige,
    /// „am 20.10.“, „gezählt“, „Auszug bis 20.11.“, „laut Banking-App“ – leer, wenn der Nachweis am Stichtag liegt.
    pub zusatz: String,
    pub schluessel: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Zaehlen {
    /// „Bargeld am 30.11.2026 gezählt“
    pub titel: String,
    /// Vorbelegung des Felds: Stand laut Programm, z. B. „86,50“
    pub vorschlag: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Zeile {
    pub konto_id: i64,
    pub name: String,
    pub waehrung: String,
    pub anfang: Kennzahl,
    pub eingaenge: Kennzahl,
    /// Ohne Vorzeichen (Spalte „Ausgänge“).
    pub ausgaenge: Kennzahl,
    pub ende: Kennzahl,
    pub nachweis: Option<NachweisAnzeige>,
    /// `stimmt`, `differenz`, `kein_nachweis`, `offen`, `nachtrag`
    pub status: String,
    /// „stimmt“, „Differenz −12,50 €“, „kein Nachweis“ …
    pub status_text: String,
    /// Farbe: `gut`, `achtung`, `neutral`, `info`, `differenz` (rot)
    pub ton: String,
    /// Ein bis zwei Sätze für das Seitenpanel.
    pub erklaerung: String,
    /// Anfang + Eingänge − Ausgänge = Ende als Rechenweg.
    pub rechenweg: Vec<RechenZeile>,
    /// Vergleich mit dem Nachweis (Nachweis, Programm am selben Tag).
    pub vergleich: Vec<RechenZeile>,
    /// Schritt 10 · B2b: Satz zur Rangfolge der Nachweise, sobald ein Abgleich mit der
    /// Banking-App beteiligt ist (steht unter dem Vergleich).
    pub rangfolge: Option<String>,
    pub differenz: Option<Kennzahl>,
    /// Nur bei von Hand geführten Konten in einem offenen Monat.
    pub zaehlen: Option<Zaehlen>,
    /// Abgeschlossener Monat: unbegründete Änderung seit dem Abschluss.
    pub unbegruendet: Option<BetragAnzeige>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SchrittAnzeige {
    pub titel: String,
    pub text: String,
    pub erledigt: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AbschliessenKnopf {
    /// „November abschließen“
    pub text: String,
    pub moeglich: bool,
    /// Warum (noch) nicht, z. B. „Geht ab 01.12.2026“.
    pub grund: Option<String>,
    pub frage_titel: String,
    pub frage_text: String,
    /// Die Bestätigung schließt Konten ohne Nachweis mit ab.
    pub ohne_nachweis: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DifferenzKarte {
    pub konto_id: i64,
    pub titel: String,
    pub text: String,
    /// Text der Rückfrage vor der Kontrollbuchung.
    pub frage: String,
    pub sprung: Sprung,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NachtragAnzeige {
    pub id: i64,
    /// „31.10.2026“
    pub datum: String,
    pub konto: String,
    pub text: String,
    pub grund: String,
    pub betrag: BetragAnzeige,
    /// „von Hand“ oder „aus Auszug, noch nicht geprüft“
    pub herkunft: String,
    pub umsatz_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KontoWahl {
    pub id: i64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Quote {
    pub schluessel: String,
    pub titel: String,
    /// „12,3 %“ oder „–“
    pub text: String,
    pub erklaerung: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MonatsZahlen {
    pub einnahmen: Kennzahl,
    pub ausgaben: Kennzahl,
    pub gespart: Kennzahl,
    pub sparquote: Quote,
    /// z. B. Hinweis auf Buchungen in Fremdwährung.
    pub hinweis: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AbschlussAnsicht {
    /// „2026-11“
    pub monat: String,
    /// „November 2026“
    pub titel: String,
    pub vorher: Option<String>,
    pub nachher: Option<String>,
    pub abgeschlossen: bool,
    /// „offen“, „läuft noch“, „abgeschlossen“
    pub status: String,
    /// `achtung`, `neutral`, `gut`
    pub status_ton: String,
    /// z. B. „abgeschlossen am 02.11.2026 · Ohne Nachweis: Bargeld“
    pub status_text: Option<String>,
    /// Spaltenköpfe: „Anfang 31.10.“, „Ende 30.11.“ bzw. „Stand 15.11.“
    pub anfang_titel: String,
    pub ende_titel: String,
    pub zeilen: Vec<Zeile>,
    pub schritte: Vec<SchrittAnzeige>,
    /// „Noch offen: 1 Differenz, 1 Beleg“ (leer, wenn nichts offen ist)
    pub noch_offen: String,
    pub abschliessen: Option<AbschliessenKnopf>,
    /// Knopftext, wenn der Monat wieder geöffnet werden darf.
    pub wieder_oeffnen: Option<String>,
    pub differenzen: Vec<DifferenzKarte>,
    pub gruppen: Vec<Gruppe>,
    pub nachtraege: Vec<NachtragAnzeige>,
    /// Konten für „Nachtrag erfassen“ (nur abgeschlossener Monat).
    pub nachtrag_konten: Vec<KontoWahl>,
    /// Vorbelegung des Datums im Nachtrag: Monatsende.
    pub nachtrag_datum: String,
    pub kennzahlen: MonatsZahlen,
    /// Rückmeldung der letzten Aktion (Abschluss, Kontrollbuchung …).
    pub meldung: Option<String>,
    /// Ein älterer vergangener Monat ist noch nicht abgeschlossen (wichtig, wenn ein anderer Monat
    /// gewählt ist, z. B. weil Buchungen und Monatsblatt gerade einen späteren zeigen).
    pub aelter_offen: Option<AelterOffen>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AelterOffen {
    /// „2026-10“
    pub monat: String,
    /// „Oktober 2026 ist noch nicht abgeschlossen.“
    pub text: String,
    /// „Zu Oktober 2026 →“
    pub knopf: String,
}

fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

fn kennzahl(
    schluessel: String,
    titel: &str,
    c: Cent,
    w: &str,
    rechenweg: Vec<RechenZeile>,
) -> Kennzahl {
    Kennzahl {
        schluessel,
        titel: titel.into(),
        betrag: betrag(c, w),
        rechenweg,
        untertitel: None,
    }
}

fn rz(text: impl Into<String>, c: Cent, w: &str) -> RechenZeile {
    RechenZeile {
        text: text.into(),
        betrag: betrag(c, w),
    }
}

/// Welcher Monat gezeigt wird, wenn keiner gewählt ist: der älteste vergangene, noch nicht
/// abgeschlossene Monat – sonst der laufende.
pub fn standard_monat(h: &Haushalt, heute: Tag) -> Ergebnis<Monat> {
    let aktuell = Monat::von(heute);
    if let Some(erster) = stand::erster_monat(h)? {
        let mut m = match sperre::abgeschlossen_bis(h)? {
            Some(bis) => bis.plus(1).max(erster),
            None => erster,
        };
        while m < aktuell {
            if sperre::abschluss_von(h, m)?.is_none() {
                return Ok(m);
            }
            m = m.plus(1);
        }
    }
    Ok(aktuell)
}

/// „ · laut Banking-App“ hinter dem Status, wenn dieser Nachweis ein Abgleich ist.
fn app_marke(v: Option<&Vergleich>) -> &'static str {
    if v.is_some_and(|v| v.nachweis.laut_app()) {
        " · laut Banking-App"
    } else {
        ""
    }
}

/// Der Satz zur Rangfolge der Nachweise – steht im Rechenweg, sobald ein Abgleich mit der
/// Banking-App beteiligt ist.
const RANGFOLGE: &str = "Rangfolge: Kontoauszug vor Banking-App. Ein Abgleich belegt den Stand, bis ein Kontoauszug für diese Tage da ist; widerspricht der Kontoauszug, gilt er.";

fn vergleich_zusatz(v: &Vergleich, stichtag: Tag) -> String {
    if v.nachweis.laut_app() {
        if v.nachweis.bis == stichtag {
            super::QUELLE_BANKING_APP.into()
        } else {
            format!(
                "{} am {}",
                super::QUELLE_BANKING_APP,
                datum::anzeigen_kurz(v.nachweis.bis)
            )
        }
    } else if v.nachweis.gezaehlt() {
        if v.nachweis.bis == stichtag {
            "gezählt".into()
        } else {
            format!("gezählt am {}", datum::anzeigen_kurz(v.nachweis.bis))
        }
    } else if v.nachweis.bis == stichtag {
        String::new()
    } else {
        format!("am {}", datum::anzeigen_kurz(v.nachweis.bis))
    }
}

fn nachweis_name(v: &Vergleich) -> String {
    if v.nachweis.laut_app() {
        format!(
            "Stand {} am {}",
            super::QUELLE_BANKING_APP,
            datum::anzeigen(v.nachweis.bis)
        )
    } else if v.nachweis.gezaehlt() {
        format!("Gezählt am {}", datum::anzeigen(v.nachweis.bis))
    } else {
        format!("Kontoauszug bis {}", datum::anzeigen(v.nachweis.bis))
    }
}

fn zeile_bauen(
    z: &KontoMonat,
    heute: Tag,
    abschluss: Option<&Abschluss>,
    h: &Haushalt,
) -> Ergebnis<Zeile> {
    let w = z.konto.waehrung.as_str();
    let id = z.konto.id;
    let eingaenge = kennzahl(
        stand::schluessel_eingaenge(id, z.monat),
        "Eingänge",
        z.eingaenge,
        w,
        vec![],
    );
    let ausgaenge = kennzahl(
        stand::schluessel_ausgaenge(id, z.monat),
        "Ausgänge",
        z.ausgaenge.betrag(),
        w,
        vec![],
    );
    let rechenweg = z.ende.rechenweg.clone();
    let massgeblich = z.massgeblich();
    let nachweis = massgeblich.map(|v| NachweisAnzeige {
        betrag: betrag(v.nachweis.endsaldo, w),
        zusatz: if v.nachweis.laut_app() {
            vergleich_zusatz(v, z.stichtag)
        } else if z.im_monat.is_empty() {
            format!("Auszug bis {}", datum::anzeigen_kurz(v.nachweis.bis))
        } else {
            vergleich_zusatz(v, z.stichtag)
        },
        schluessel: stand::schluessel_nachweis(id, v.nachweis.bis),
    });
    let mut vergleich = Vec::new();
    for v in z.im_monat.iter().chain(z.danach.iter()) {
        vergleich.push(rz(nachweis_name(v), v.nachweis.endsaldo, w));
        vergleich.push(rz(
            format!("Programm am {}", datum::anzeigen(v.nachweis.bis)),
            v.programm,
            w,
        ));
    }
    let rangfolge = z
        .im_monat
        .iter()
        .chain(z.danach.iter())
        .any(|v| v.nachweis.laut_app())
        .then(|| RANGFOLGE.to_string());
    let differenz = z.abweichung.as_ref().map(|v| {
        kennzahl(
            stand::schluessel_differenz(id, z.monat),
            "Differenz",
            v.differenz,
            w,
            vec![
                rz(nachweis_name(v), v.nachweis.endsaldo, w),
                rz(
                    format!("Programm am {}", datum::anzeigen(v.nachweis.bis)),
                    v.programm,
                    w,
                ),
            ],
        )
    });
    let ende_kurz = datum::anzeigen_kurz(z.stichtag);
    let (mut status, mut status_text, mut ton, mut erklaerung) = match z.status {
        Status::Differenz => {
            let v = z
                .abweichung
                .as_ref()
                .expect("Differenz hat einen Vergleich");
            (
                "differenz",
                format!("Differenz {}", betrag(v.differenz, w).text),
                "differenz",
                format!(
                    "{} sagt {}, das Programm rechnet am selben Tag {}. Es fehlt eine Buchung über {} – oder eine Kontrollbuchung gleicht es aus.",
                    nachweis_name(v),
                    betrag(v.nachweis.endsaldo, w).text,
                    betrag(v.programm, w).text,
                    betrag(v.differenz, w).text
                ),
            )
        }
        Status::Stimmt => {
            let mut satz = format!("Anfang + Eingänge − Ausgänge = Ende {ende_kurz}, belegt");
            match (z.im_monat.last(), &z.danach) {
                (Some(v), _) if v.nachweis.bis == z.monat.letzter() && v.nachweis.laut_app() => {
                    satz.push_str(&format!(
                        " {}: Der Abgleich vom {} stimmt.",
                        super::QUELLE_BANKING_APP,
                        datum::anzeigen(v.nachweis.bis)
                    ));
                }
                (Some(v), _) if v.nachweis.bis == z.monat.letzter() => {
                    satz.push_str(&format!(
                        " durch {}.",
                        nachweis_name(v).to_lowercase_first()
                    ));
                }
                (Some(v), Some(d)) => satz.push_str(&format!(
                    ": {} stimmt, die Tage danach belegt der {}.",
                    nachweis_name(v),
                    nachweis_name(d)
                )),
                (None, Some(d)) => satz.push_str(&format!(" durch den {}.", nachweis_name(d))),
                _ => satz.push('.'),
            }
            // Wer das Monatsende belegt: der Nachweis am Monatsletzten, sonst der nächste danach.
            let belegt = z
                .im_monat
                .last()
                .filter(|v| v.nachweis.bis == z.monat.letzter())
                .or(z.danach.as_ref());
            let marke = app_marke(belegt);
            if !marke.is_empty() {
                satz.push_str(
                    " Ein Abgleich ist schwächer als ein Kontoauszug – kommt einer, gilt er.",
                );
            }
            ("stimmt", format!("stimmt{marke}"), "gut", satz)
        }
        Status::KeinNachweis => (
            "kein_nachweis",
            if z.konto.von_hand() {
                "nicht gezählt".to_string()
            } else {
                "kein Nachweis".to_string()
            },
            "achtung",
            if z.konto.von_hand() {
                "Für diesen Monat gibt es keinen gezählten Bestand. Zählen und eintragen belegt den Stand.".to_string()
            } else {
                "Für diesen Monat gibt es keinen Kontoauszug. Bis er da ist, bleibt der Stand vorläufig.".to_string()
            },
        ),
        Status::Offen => {
            if !z.monat_vorbei {
                match z.im_monat.last() {
                    Some(v) => (
                        "offen",
                        format!(
                            "stimmt bis {}{}",
                            datum::anzeigen_kurz(v.nachweis.bis),
                            app_marke(Some(v))
                        ),
                        "neutral",
                        format!(
                            "Der Monat läuft noch. {} stimmt mit dem Programm überein.",
                            nachweis_name(v)
                        ),
                    ),
                    None => (
                        "offen",
                        "noch kein Nachweis".to_string(),
                        "neutral",
                        "Der Monat läuft noch; ein Nachweis für diesen Monat fehlt bisher."
                            .to_string(),
                    ),
                }
            } else {
                let ab = z
                    .offen
                    .map(|(von, _)| datum::anzeigen_kurz(von))
                    .unwrap_or_default();
                let mut satz = format!("Ab {ab} ist der Monat noch nicht belegt.");
                if let Some(d) = &z.danach
                    && d.differenz != Cent::NULL
                {
                    satz.push_str(&format!(
                        " Der {} weicht um {} ab – das klärt der Folgemonat.",
                        nachweis_name(d),
                        betrag(d.differenz, w).text
                    ));
                }
                ("offen", format!("offen ab {ab}"), "achtung", satz)
            }
        }
    };
    let mut unbegruendet = None;
    if let Some(a) = abschluss
        && let Some(s) = sperre::seit_abschluss(h, a, z)?
    {
        if s.unbegruendet != Cent::NULL {
            status = "nachtrag";
            status_text = format!(
                "Differenz seit Abschluss {}",
                betrag(s.unbegruendet, w).text
            );
            ton = "differenz";
            erklaerung = format!(
                "Beim Abschluss stand das Konto am {} bei {}, jetzt bei {}. {} davon sind ohne Begründung dazugekommen.",
                datum::anzeigen(z.monat.letzter()),
                betrag(s.festgehalten.ende, w).text,
                z.ende.betrag.text,
                betrag(s.unbegruendet, w).text
            );
            unbegruendet = Some(betrag(s.unbegruendet, w));
        } else if s.begruendet != Cent::NULL {
            status = "nachtrag";
            status_text = format!("Nachtrag {}", betrag(s.begruendet, w).text);
            ton = "info";
            erklaerung = format!(
                "Beim Abschluss {}, jetzt {}: Der Unterschied von {} ist als Nachtrag begründet.",
                betrag(s.festgehalten.ende, w).text,
                z.ende.betrag.text,
                betrag(s.begruendet, w).text
            );
        } else if s.festgehalten.status == "ohne_nachweis" {
            status = "kein_nachweis";
            status_text = "ohne Nachweis abgeschlossen".into();
            ton = "neutral";
            erklaerung = "Beim Abschluss gab es für dieses Konto keinen Nachweis; das wurde ausdrücklich bestätigt.".into();
        } else {
            // Die Kennzeichnung „laut Banking-App“ bleibt auch nach dem Abschluss stehen.
            let marke = if z.status == Status::Stimmt && status_text.ends_with("laut Banking-App") {
                " · laut Banking-App"
            } else {
                ""
            };
            status = "stimmt";
            status_text = format!("stimmt{marke}");
            ton = "gut";
        }
    }
    let zaehlen = (z.konto.von_hand() && abschluss.is_none()).then(|| Zaehlen {
        titel: format!(
            "{} am {} gezählt",
            z.konto.name,
            datum::anzeigen(z.monat.letzter().min(heute))
        ),
        vorschlag: z.ende_cent().zahl(),
    });
    Ok(Zeile {
        konto_id: id,
        name: z.konto.name.clone(),
        waehrung: z.konto.waehrung.clone(),
        anfang: z.anfang.clone(),
        eingaenge,
        ausgaenge,
        ende: z.ende.clone(),
        nachweis,
        status: status.into(),
        status_text,
        ton: ton.into(),
        erklaerung,
        rechenweg,
        vergleich,
        rangfolge,
        differenz,
        zaehlen,
        unbegruendet,
    })
}

trait ErsterKlein {
    fn to_lowercase_first(&self) -> String;
}

impl ErsterKlein for String {
    fn to_lowercase_first(&self) -> String {
        let mut z = self.chars();
        match z.next() {
            Some(c) => c.to_lowercase().chain(z).collect(),
            None => String::new(),
        }
    }
}

fn differenz_karte(z: &KontoMonat) -> Option<DifferenzKarte> {
    let v = z.abweichung.as_ref()?;
    let w = z.konto.waehrung.as_str();
    let wie = if v.differenz.ist_negativ() {
        "weniger"
    } else {
        "mehr"
    };
    let titel = if v.nachweis.laut_app() {
        format!(
            "{}: Banking-App zeigt {} {wie} als die Buchungen",
            z.konto.name,
            betrag(v.differenz.betrag(), w).text
        )
    } else if v.nachweis.gezaehlt() {
        format!(
            "{}: gezählt {} {wie} als gebucht",
            z.konto.name,
            betrag(v.differenz.betrag(), w).text
        )
    } else {
        format!(
            "{}: Auszug sagt {} {wie} als die Buchungen",
            z.konto.name,
            betrag(v.differenz.betrag(), w).text
        )
    };
    let tag = datum::anzeigen(v.nachweis.bis);
    Some(DifferenzKarte {
        konto_id: z.konto.id,
        titel,
        text: format!(
            "{}: {}, im Programm {}. Fehlt eine Buchung, bitte über „+ Neu“ erfassen. Sonst legt das Programm eine Kontrollbuchung über {} an – nur nach Rückfrage.",
            nachweis_name(v),
            betrag(v.nachweis.endsaldo, w).text,
            betrag(v.programm, w).text,
            betrag(v.differenz, w).text
        ),
        frage: format!(
            "Kontrollbuchung über {} auf {} am {tag} anlegen? Text „{KONTROLLBUCHUNG_TEXT}“, Kategorie Sonstiges. Danach stimmt der Stand mit dem Nachweis überein.",
            betrag(v.differenz, w).text,
            z.konto.name
        ),
        sprung: Sprung {
            text: "Buchungen ansehen".into(),
            seite: "geld".into(),
            reiter: Some("buchungen".into()),
            id: None,
        },
    })
}

fn monatszahlen(h: &Haushalt, monat: Monat, zeilen: &[KontoMonat]) -> Ergebnis<MonatsZahlen> {
    let filter = Filter::zeitraum(monat.erster(), monat.letzter());
    let (mut einnahmen, mut ausgaben) = summen::einnahmen_ausgaben(h, &filter)?;
    einnahmen.titel = "Einnahmen".into();
    ausgaben.titel = "Ausgaben".into();
    let e = Cent::new(einnahmen.betrag.cent);
    let a = Cent::new(ausgaben.betrag.cent);
    let gespart_c = e + a;
    let von = datum::iso(monat.erster());
    let bis = datum::iso(monat.letzter());
    let gespart = Kennzahl {
        schluessel: format!("gespart:{von}:{bis}"),
        titel: "Gespart".into(),
        betrag: gespart_c.into(),
        rechenweg: vec![
            RechenZeile {
                text: "Einnahmen".into(),
                betrag: e.into(),
            },
            RechenZeile {
                text: "Ausgaben".into(),
                betrag: a.into(),
            },
        ],
        untertitel: Some("Einnahmen − Ausgaben, ohne Umbuchungen".into()),
    };
    let sparquote = Quote {
        schluessel: format!("sparquote:{von}:{bis}"),
        titel: "Sparquote".into(),
        text: stand::sparquote_promille(e, gespart_c)
            .map(stand::promille_text)
            .unwrap_or_else(|| "–".into()),
        erklaerung: if e > Cent::NULL {
            format!(
                "Gespart {} ÷ Einnahmen {}",
                gespart_c.anzeigen(),
                e.anzeigen()
            )
        } else {
            "Ohne Einnahmen gibt es keine Sparquote.".into()
        },
    };
    let fremd: Vec<String> = zeilen
        .iter()
        .filter(|z| z.konto.waehrung != "EUR" && z.anzahl > 0)
        .map(|z| format!("{} ({})", z.konto.name, z.konto.waehrung))
        .collect();
    let mut hinweis = None;
    if !fremd.is_empty() {
        hinweis = Some(format!(
            "Enthält Buchungen in anderer Währung ohne Umrechnung: {}.",
            fremd.join(", ")
        ));
    }
    Ok(MonatsZahlen {
        einnahmen,
        ausgaben,
        gespart,
        sparquote,
        hinweis,
    })
}

/// Die Seite für einen Monat (`None` = Standard: ältester offener vergangener Monat, sonst der laufende).
pub fn ansicht(h: &Haushalt, monat: Option<Monat>, heute: Tag) -> Ergebnis<AbschlussAnsicht> {
    let aktuell = Monat::von(heute);
    let erster = stand::erster_monat(h)?;
    let mut monat = match monat {
        Some(m) => m,
        None => standard_monat(h, heute)?,
    };
    if monat > aktuell {
        monat = aktuell;
    }
    if let Some(e) = erster
        && monat < e
    {
        monat = e.min(aktuell);
    }
    let vorher = erster.filter(|e| monat > *e).map(|_| monat.plus(-1).text());
    let nachher = (monat < aktuell).then(|| monat.plus(1).text());

    let roh = stand::monat_rechnen(h, monat, heute)?;
    let abschluss = sperre::abschluss_von(h, monat)?;
    let mut zeilen = Vec::new();
    for z in &roh {
        zeilen.push(zeile_bauen(z, heute, abschluss.as_ref(), h)?);
    }
    let gruppen = punkte::gruppen(h, monat, &roh, heute)?;
    let anzahl = |k: &str| {
        gruppen
            .iter()
            .find(|g| g.kennung == k)
            .map(|g| g.anzahl)
            .unwrap_or(0)
    };
    let monat_vorbei = heute > monat.letzter();
    let stichtag = monat.letzter().min(heute);

    // Schritte des geführten Abschlusses
    let n = roh.len();
    let belegt = roh
        .iter()
        .filter(|z| z.status == Status::Stimmt || (!z.monat_vorbei && !z.im_monat.is_empty()))
        .count();
    let fehlen: Vec<&str> = roh
        .iter()
        .filter(|z| {
            (z.monat_vorbei && matches!(z.status, Status::KeinNachweis | Status::Offen))
                || (!z.monat_vorbei && z.im_monat.is_empty())
        })
        .map(|z| z.konto.name.as_str())
        .collect();
    let mut auszug_text = format!("{belegt} von {n} Konten belegt");
    if !fehlen.is_empty() {
        auszug_text.push_str(&format!(" · fehlt: {}", fehlen.join(", ")));
    }
    if !monat_vorbei {
        auszug_text.push_str(&format!(
            " · Monat läuft bis {}",
            datum::anzeigen_kurz(monat.letzter())
        ));
    }
    let mit_nachweis = roh.iter().filter(|z| z.massgeblich().is_some()).count();
    let diffs: Vec<&KontoMonat> = roh
        .iter()
        .filter(|z| z.status == Status::Differenz)
        .collect();
    let salden_text = if mit_nachweis == 0 {
        "noch kein Nachweis zum Vergleichen".to_string()
    } else if diffs.is_empty() {
        format!("{mit_nachweis} von {mit_nachweis} stimmen")
    } else {
        format!(
            "{} von {mit_nachweis} stimmen · {}",
            mit_nachweis - diffs.len(),
            diffs
                .iter()
                .map(|z| format!(
                    "{} {}",
                    z.konto.name,
                    betrag(
                        z.abweichung
                            .as_ref()
                            .map(|v| v.differenz)
                            .unwrap_or_default(),
                        &z.konto.waehrung
                    )
                    .text
                ))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let ohne = anzahl("ohne_kategorie");
    let vorschl = anzahl("vorschlaege");
    let umb = anzahl("umbuchungen");
    let mut zuordnung_teile = Vec::new();
    if ohne > 0 {
        zuordnung_teile.push(format!("{ohne} ohne Kategorie"));
    }
    if vorschl > 0 {
        zuordnung_teile.push(mehrzahl(vorschl, "Vorschlag offen", "Vorschläge offen"));
    }
    if umb > 0 {
        zuordnung_teile.push(mehrzahl(
            umb,
            "Umbuchung ohne Gegenstück",
            "Umbuchungen ohne Gegenstück",
        ));
    }
    let belege = gruppen.iter().find(|g| g.kennung == "belege");
    let beleg_anzahl = belege.map(|g| g.anzahl).unwrap_or(0);
    let beleg_text = match belege.and_then(|g| g.punkte.first()) {
        None => "alle Belege da".to_string(),
        Some(p) => {
            let erster = format!(
                "{} {}",
                p.text.split(" · ").nth(1).unwrap_or(&p.text),
                p.betrag
                    .as_ref()
                    .map(|b| b.text.trim_start_matches('−').to_string())
                    .unwrap_or_default()
            );
            if beleg_anzahl == 1 {
                format!("1 fehlt: {erster}")
            } else {
                format!("{beleg_anzahl} fehlen, z. B. {erster}")
            }
        }
    };
    let schritte = vec![
        SchrittAnzeige {
            titel: "Auszüge vollständig".into(),
            text: auszug_text,
            erledigt: monat_vorbei && fehlen.is_empty(),
        },
        SchrittAnzeige {
            titel: "Saldenprobe".into(),
            text: salden_text,
            erledigt: diffs.is_empty() && mit_nachweis > 0,
        },
        SchrittAnzeige {
            titel: "Zuordnungen".into(),
            text: if zuordnung_teile.is_empty() {
                "alle Buchungen haben eine Kategorie".into()
            } else {
                zuordnung_teile.join(", ")
            },
            erledigt: zuordnung_teile.is_empty(),
        },
        SchrittAnzeige {
            titel: "Belege".into(),
            text: beleg_text,
            erledigt: beleg_anzahl == 0,
        },
    ];

    let mut offen_teile = Vec::new();
    if !diffs.is_empty() {
        offen_teile.push(mehrzahl(diffs.len(), "Differenz", "Differenzen"));
    }
    let auszug_offen = if monat_vorbei {
        anzahl("auszuege")
    } else {
        fehlen.len()
    };
    if auszug_offen > 0 {
        offen_teile.push(mehrzahl(auszug_offen, "Auszug", "Auszüge"));
    }
    if ohne + vorschl + umb > 0 {
        offen_teile.push(mehrzahl(ohne + vorschl + umb, "Zuordnung", "Zuordnungen"));
    }
    if beleg_anzahl > 0 {
        offen_teile.push(mehrzahl(beleg_anzahl, "Beleg", "Belege"));
    }
    let noch_offen = if abschluss.is_some() || offen_teile.is_empty() {
        String::new()
    } else {
        format!("Noch offen: {}", offen_teile.join(", "))
    };

    let (abschliessen, wieder_oeffnen) = match &abschluss {
        Some(_) => {
            let letzter = sperre::abgeschlossen_bis(h)? == Some(monat);
            (
                None,
                letzter.then(|| format!("{} wieder öffnen", monat.name())),
            )
        }
        None => {
            let hin = sperre::hindernisse(h, monat, heute, &roh)?;
            let grund = hin.grundsaetzlich.clone().or_else(|| {
                (!hin.differenzen.is_empty()).then(|| {
                    format!(
                        "Erst {} klären – mit Differenz bleibt der Monat offen.",
                        if hin.differenzen.len() == 1 {
                            "die Differenz".to_string()
                        } else {
                            "die Differenzen".to_string()
                        }
                    )
                })
            });
            let mut frage = format!(
                "Danach gehen Buchungen bis {} nur noch als Nachtrag mit Begründung.",
                datum::anzeigen(monat.letzter())
            );
            if !hin.ohne_nachweis.is_empty() {
                frage.push_str(&format!(
                    " Ohne Nachweis: {}. Diese Konten werden als „ohne Nachweis“ abgeschlossen.",
                    hin.ohne_nachweis
                        .iter()
                        .map(|z| z.konto.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            let rest: Vec<String> = offen_teile
                .iter()
                .filter(|t| t.contains("Zuordnung") || t.contains("Beleg"))
                .cloned()
                .collect();
            if !rest.is_empty() {
                frage.push_str(&format!(
                    " Noch offen, aber kein Hindernis: {}.",
                    rest.join(", ")
                ));
            }
            (
                Some(AbschliessenKnopf {
                    text: format!("{} abschließen", monat.name()),
                    moeglich: grund.is_none(),
                    grund,
                    frage_titel: format!("{} abschließen?", monat.titel()),
                    frage_text: frage,
                    ohne_nachweis: !hin.ohne_nachweis.is_empty(),
                }),
                None,
            )
        }
    };

    let (status, status_ton, status_text) = match &abschluss {
        Some(a) => {
            let am = crate::sperre::zeit_lesen(&a.abgeschlossen)
                .map(|t| datum::anzeigen(t.date()))
                .unwrap_or_default();
            let mut text = format!("abgeschlossen am {am}");
            if !a.bemerkung.is_empty() {
                text.push_str(&format!(" · {}", a.bemerkung));
            }
            ("abgeschlossen", "gut", Some(text))
        }
        None if !monat_vorbei => (
            "läuft noch",
            "neutral",
            Some(format!("Stand {}", datum::anzeigen(stichtag))),
        ),
        None => ("offen", "achtung", None),
    };

    let mut nachtraege = Vec::new();
    if let Some(a) = &abschluss {
        for n in sperre::nachtraege_seit(h, a, None)? {
            let z = roh.iter().find(|z| z.konto.id == n.konto_id);
            nachtraege.push(NachtragAnzeige {
                id: n.id,
                datum: datum::anzeigen(n.datum),
                konto: z.map(|z| z.konto.name.clone()).unwrap_or_default(),
                text: n.text,
                grund: n.grund,
                betrag: betrag(
                    n.betrag,
                    z.map(|z| z.konto.waehrung.as_str()).unwrap_or("EUR"),
                ),
                herkunft: match (n.quelle.as_str(), n.geprueft) {
                    ("automatik", false) => "aus Auszug, noch nicht geprüft".into(),
                    ("automatik", true) => "aus Auszug, geprüft".into(),
                    _ => "von Hand".into(),
                },
                umsatz_id: n.umsatz_id,
            });
        }
    }
    let nachtrag_konten = if abschluss.is_some() {
        roh.iter()
            .filter(|z| {
                sperre::festgehalten(h, abschluss.as_ref().map(|a| a.id).unwrap_or(0), z.konto.id)
                    .ok()
                    .flatten()
                    .is_some()
            })
            .map(|z| KontoWahl {
                id: z.konto.id,
                text: z.konto.name.clone(),
            })
            .collect()
    } else {
        Vec::new()
    };

    let differenzen = if abschluss.is_none() {
        roh.iter().filter_map(differenz_karte).collect()
    } else {
        Vec::new()
    };
    let kennzahlen = monatszahlen(h, monat, &roh)?;
    let (anfang_titel, ende_titel) = (
        format!(
            "Anfang {}",
            datum::anzeigen_kurz(monat.erster() - time::Duration::days(1))
        ),
        if monat_vorbei {
            format!("Ende {}", datum::anzeigen_kurz(monat.letzter()))
        } else {
            format!("Stand {}", datum::anzeigen_kurz(stichtag))
        },
    );
    Ok(AbschlussAnsicht {
        monat: monat.text(),
        titel: monat.titel(),
        vorher,
        nachher,
        abgeschlossen: abschluss.is_some(),
        status: status.into(),
        status_ton: status_ton.into(),
        status_text,
        anfang_titel,
        ende_titel,
        zeilen,
        schritte,
        noch_offen,
        abschliessen,
        wieder_oeffnen,
        differenzen,
        gruppen,
        nachtraege,
        nachtrag_konten,
        nachtrag_datum: datum::anzeigen(monat.letzter()),
        kennzahlen,
        meldung: None,
        aelter_offen: aelter_offen(h, monat, heute)?,
    })
}

fn aelter_offen(h: &Haushalt, gezeigt: Monat, heute: Tag) -> Ergebnis<Option<AelterOffen>> {
    let standard = standard_monat(h, heute)?;
    if standard >= gezeigt || standard >= Monat::von(heute) {
        return Ok(None);
    }
    Ok(Some(AelterOffen {
        monat: standard.text(),
        text: format!("{} ist noch nicht abgeschlossen.", standard.titel()),
        knopf: format!("Zu {} →", standard.titel()),
    }))
}
