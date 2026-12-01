//! Der FinTS-Dialog mit der Bank (FinTS 3.0, PIN/TAN) – **nur lesend**.
//!
//! Dieses Modul kennt ausschließlich diese Geschäftsvorfälle:
//! - `HKIDN`/`HKVVB` Dialoginitialisierung (Identifikation, Bank- und Benutzerparameter),
//! - `HKSYN` Synchronisierung (Kundensystem-ID),
//! - `HKTAN` TAN-Verfahren (Prozess 4, danach Prozess 2 mit TAN oder Prozess S bei App-Freigabe),
//! - `HKSAL` Saldo, `HKCAZ` Umsätze als camt.052, `HKKAZ` Umsätze als MT940,
//! - `HKEND` Dialogende.
//!
//! Segmente für Überweisungen, Lastschriften, Daueraufträge oder andere Aufträge, die Geld bewegen,
//! gibt es hier nicht – auch keine Konstanten dafür. Das Programm löst nie eine Zahlung aus.
//!
//! Netzwerk: nur `https://`, für Tests auch `http://` an `127.0.0.1`/`localhost`.
//! Die PIN steht nur in [`Geheim`] und in der Signatur der Nachricht; beides wird überschrieben.

use super::mt940;
use super::nachricht::{self, Segment, Wert, de, deg, leer};
use super::tan::{self, Geheim, TanFrage, TanVerfahren};
use crate::auszug::{AuszugUmsatz, iban_normal};
use crate::datum::Tag;
use crate::geld::Cent;
use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::Duration;
use time::{Date, Month, OffsetDateTime};
use zeroize::{Zeroize, Zeroizing};

/// Was für einen Dialog gebraucht wird. Bewusst ohne `Debug` (Produktnummer).
pub struct Zugangsdaten {
    pub adresse: String,
    pub blz: String,
    pub benutzer: String,
    /// FinTS-Produktregistrierungsnummer des Nutzers.
    pub produkt: String,
    pub system_id: Option<String>,
    /// Gewähltes TAN-Verfahren (Sicherheitsfunktion), falls schon festgelegt.
    pub tan_verfahren: Option<String>,
    pub tan_medium: Option<String>,
    /// Aus der letzten Verbindung bekannte Verfahren.
    pub bekannte_verfahren: Vec<TanVerfahren>,
    pub zeitlimit_s: u64,
}

/// Ein Konto, dessen Saldo und Umsätze abgerufen werden sollen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KontoWunsch {
    pub konto_id: i64,
    pub iban: String,
    pub von: Tag,
    pub bis: Tag,
}

/// Ein Konto laut Benutzerparametern der Bank (UPD).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankKonto {
    pub iban: String,
    pub kontonr: String,
    pub unterkonto: String,
    pub blz: String,
    /// Produktname der Bank, z. B. „Girokonto“.
    pub name: String,
    pub inhaber: String,
    pub waehrung: String,
}

/// Was die Bank über sich und den Benutzer gemeldet hat.
#[derive(Clone, Debug, Default)]
pub struct Bankdaten {
    pub bankname: String,
    /// Neu vergebene Kundensystem-ID (nur nach einer Synchronisierung).
    pub system_id: Option<String>,
    /// Alle TAN-Verfahren aus den Bankparametern.
    pub verfahren: Vec<TanVerfahren>,
    /// Für diesen Benutzer zugelassene Sicherheitsfunktionen (Rückmeldung 3920), falls gemeldet.
    pub erlaubt: Option<Vec<String>>,
    pub konten: Vec<BankKonto>,
    /// Im Abruf benutztes Verfahren (Code), `None` = ohne TAN-Verfahren.
    pub benutzt: Option<String>,
    parameter: Vec<Segment>,
}

impl Bankdaten {
    /// Zwei-Schritt-Verfahren, die dieser Benutzer verwenden darf.
    pub fn angebotene(&self) -> Vec<TanVerfahren> {
        self.verfahren
            .iter()
            .filter(|v| v.code != "999")
            .filter(|v| self.erlaubt.as_ref().is_none_or(|e| e.contains(&v.code)))
            .cloned()
            .collect()
    }

    fn version(&self, kennung: &str, erlaubt: &[u32]) -> Option<u32> {
        self.parameter
            .iter()
            .filter(|s| s.kennung == kennung && erlaubt.contains(&s.version))
            .map(|s| s.version)
            .max()
    }

    /// camt.052-Formate, die die Bank für HKCAZ anbietet.
    fn camt_formate(&self) -> Vec<String> {
        self.parameter
            .iter()
            .filter(|s| s.kennung == "HICAZS" && s.version == 1)
            .flat_map(|s| s.daten.iter().flatten())
            .map(Wert::text)
            .filter(|t| t.starts_with("urn:iso:std:iso:20022:tech:xsd:camt.052"))
            .map(str::to_string)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Camt052,
    Mt940,
}

impl Format {
    /// Steht in `herkunft.format`.
    pub fn kennung(self) -> &'static str {
        match self {
            Format::Camt052 => "fints-camt052",
            Format::Mt940 => "fints-mt940",
        }
    }
}

/// Saldo und Umsätze eines Kontos.
#[derive(Clone, Debug)]
pub struct KontoErgebnis {
    pub konto_id: i64,
    pub format: Format,
    pub umsaetze: Vec<AuszugUmsatz>,
    /// Gebuchter Saldo laut Bank und Tag.
    pub saldo: Option<(Cent, Tag)>,
    pub von: Tag,
    pub bis: Tag,
    pub waehrung: String,
}

#[derive(Clone, Debug)]
pub struct Abrufergebnis {
    pub bank: Bankdaten,
    pub konten: Vec<KontoErgebnis>,
    /// Der Abruf kam nicht bis zu den Umsätzen (z. B. anderes TAN-Verfahren nötig); fertiger Satz.
    pub problem: Option<String>,
    pub nur_pruefen: bool,
}

/// Wie es nach einem Schritt weitergeht.
pub enum Weiter {
    /// Die Bank will eine TAN oder eine Freigabe; der Dialog bleibt offen.
    Frage(Box<Sitzung>, TanFrage),
    Fertig(Box<Abrufergebnis>),
}

#[derive(Clone, Debug)]
enum Auftrag {
    Saldo(usize),
    Umsaetze(usize, Option<String>),
}

struct Offen {
    referenz: String,
    wofuer: Option<Auftrag>,
    entkoppelt: bool,
}

/// Abbruch im Dialog: Fehler oder ein Problem, das der Nutzer im Bankzugang lösen kann.
enum Abbruch {
    Fehler(Fehler),
    Verfahren(String),
}

impl From<Fehler> for Abbruch {
    fn from(f: Fehler) -> Self {
        Abbruch::Fehler(f)
    }
}

fn fehler(text: impl Into<String>) -> Abbruch {
    Abbruch::Fehler(Fehler::Ungueltig(text.into()))
}

struct Meldung {
    code: String,
    text: String,
    parameter: Vec<String>,
}

struct Antwort {
    segmente: Vec<Segment>,
    meldungen: Vec<Meldung>,
}

impl Antwort {
    fn hat(&self, code: &str) -> bool {
        self.meldungen.iter().any(|m| m.code == code)
    }

    fn alle(&self, kennung: &str) -> impl Iterator<Item = &Segment> {
        self.segmente.iter().filter(move |s| s.kennung == kennung)
    }
}

/// Prüft die FinTS-Adresse: verschlüsselt (https) – unverschlüsselt nur an diesen PC (Tests).
pub fn adresse_pruefen(adresse: &str) -> Result<String, String> {
    let a = adresse.trim();
    let lokal = ["http://127.0.0.1", "http://localhost"].iter().any(|p| {
        a.strip_prefix(p)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
    });
    let https = a
        .strip_prefix("https://")
        .is_some_and(|rest| rest.len() > 2 && rest.contains('.') && !rest.starts_with('/'));
    if (https || lokal) && !a.contains(char::is_whitespace) {
        Ok(a.to_string())
    } else {
        Err("Die FinTS-Adresse muss mit https:// beginnen, z. B. https://fints.example.invalid/fints. Die Bank nennt sie auf ihren Seiten zum Online-Banking mit Finanzsoftware.".into())
    }
}

/// Ein laufender Dialog mit der Bank. Hält die PIN, bis er fertig ist oder verworfen wird.
pub struct Sitzung {
    zugang: Zugangsdaten,
    pin: Geheim,
    wuensche: Vec<KontoWunsch>,
    nur_pruefen: bool,
    bank: Bankdaten,
    dialog_id: String,
    nr: u32,
    verfahren: Option<TanVerfahren>,
    geplant: bool,
    auftraege: VecDeque<Auftrag>,
    ergebnisse: Vec<KontoErgebnis>,
    offen: Option<Offen>,
    abfragen: u32,
    agent: ureq::Agent,
}

impl Sitzung {
    /// Baut den Dialog auf: wenn nötig Synchronisierung, dann Anmeldung und Abruf.
    pub fn starten(
        zugang: Zugangsdaten,
        pin: Geheim,
        wuensche: Vec<KontoWunsch>,
        nur_pruefen: bool,
    ) -> Ergebnis<Weiter> {
        if pin.ist_leer() {
            return Err(Fehler::Ungueltig("Bitte die PIN eingeben.".into()));
        }
        adresse_pruefen(&zugang.adresse).map_err(Fehler::Ungueltig)?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(zugang.zeitlimit_s.max(5))))
            .http_status_as_error(false)
            .build()
            .into();
        let s = Sitzung {
            zugang,
            pin,
            wuensche,
            nur_pruefen,
            bank: Bankdaten::default(),
            dialog_id: "0".into(),
            nr: 1,
            verfahren: None,
            geplant: false,
            auftraege: VecDeque::new(),
            ergebnisse: Vec::new(),
            offen: None,
            abfragen: 0,
            agent,
        };
        s.ablauf(|s| s.beginnen())
    }

    /// Antwort auf die Rückfrage: die TAN.
    pub fn tan_eingeben(self, tan: Geheim) -> Ergebnis<Weiter> {
        self.ablauf(move |s| s.tan_senden(tan))
    }

    /// Bei Freigabe in der App: nachfragen, ob sie erfolgt ist.
    pub fn weiter(self) -> Ergebnis<Weiter> {
        self.ablauf(|s| s.status_abfragen())
    }

    /// Bricht ab und beendet den Dialog bei der Bank (so gut es geht).
    pub fn abbrechen(mut self) {
        self.beenden();
    }

    /// Führt einen Schritt aus und übersetzt das Ergebnis.
    fn ablauf(
        mut self,
        schritt: impl FnOnce(&mut Sitzung) -> Result<Option<TanFrage>, Abbruch>,
    ) -> Ergebnis<Weiter> {
        match schritt(&mut self) {
            Ok(Some(frage)) => Ok(Weiter::Frage(Box::new(self), frage)),
            Ok(None) => {
                self.beenden();
                Ok(Weiter::Fertig(Box::new(self.ergebnis(None))))
            }
            Err(Abbruch::Verfahren(text)) => {
                self.beenden();
                Ok(Weiter::Fertig(Box::new(self.ergebnis(Some(text)))))
            }
            Err(Abbruch::Fehler(f)) => {
                self.beenden();
                Err(f)
            }
        }
    }

    fn ergebnis(&mut self, problem: Option<String>) -> Abrufergebnis {
        let mut bank = std::mem::take(&mut self.bank);
        bank.benutzt = self.verfahren.as_ref().map(|v| v.code.clone());
        Abrufergebnis {
            bank,
            konten: if problem.is_some() {
                Vec::new()
            } else {
                std::mem::take(&mut self.ergebnisse)
            },
            problem,
            nur_pruefen: self.nur_pruefen,
        }
    }

    fn beginnen(&mut self) -> Result<Option<TanFrage>, Abbruch> {
        let bekannt = self.zugang.tan_verfahren.as_ref().and_then(|c| {
            self.zugang
                .bekannte_verfahren
                .iter()
                .find(|v| &v.code == c)
                .cloned()
        });
        let synchronisiert =
            self.zugang.system_id.is_none() || bekannt.is_none() || self.nur_pruefen;
        if synchronisiert {
            self.synchronisieren()?;
        }
        if self.nur_pruefen {
            return Ok(None);
        }
        self.verfahren = if synchronisiert {
            self.verfahren_waehlen()?
        } else {
            bekannt
        };
        self.anmelden()
    }

    /// Dialog ohne TAN (Sicherheitsfunktion 999): Bankparameter, zugelassene Verfahren, Konten und
    /// – falls noch keine da ist – eine neue Kundensystem-ID.
    fn synchronisieren(&mut self) -> Result<(), Abbruch> {
        self.dialog_id = "0".into();
        self.nr = 1;
        let neu = self.zugang.system_id.is_none();
        let mut segmente = vec![self.hkidn(), self.hkvvb()];
        if neu {
            segmente.push(Segment::neu("HKSYN", 3, vec![de("0")]));
        }
        let antwort = self.senden(segmente, "999", None)?;
        self.aufnehmen(&antwort);
        pruefen(&antwort)?;
        if neu {
            let id = self
                .bank
                .system_id
                .clone()
                .ok_or_else(|| fehler("Die Bank hat dem Programm keine Kennung zugeteilt. Bitte später noch einmal versuchen."))?;
            self.zugang.system_id = Some(id);
        }
        self.beenden();
        self.dialog_id = "0".into();
        self.nr = 1;
        Ok(())
    }

    /// Nach der Synchronisierung: gewähltes Verfahren prüfen oder das einzige nehmen.
    fn verfahren_waehlen(&self) -> Result<Option<TanVerfahren>, Abbruch> {
        let angeboten = self.bank.angebotene();
        let nur_einschritt = self
            .bank
            .erlaubt
            .as_ref()
            .is_some_and(|e| e.iter().all(|c| c == "999"));
        if nur_einschritt {
            return Ok(None);
        }
        let namen = || {
            angeboten
                .iter()
                .map(|v| format!("„{}“", v.name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match &self.zugang.tan_verfahren {
            Some(code) => match angeboten.iter().find(|v| &v.code == code) {
                Some(v) => Ok(Some(v.clone())),
                None if angeboten.is_empty() => Err(fehler(
                    "Die Bank bietet kein TAN-Verfahren an, das das Haushaltsbuch beherrscht.",
                )),
                None => Err(Abbruch::Verfahren(format!(
                    "Die Bank lässt das gewählte TAN-Verfahren nicht mehr zu. Bitte im Bankzugang eines der angebotenen wählen: {}.",
                    namen()
                ))),
            },
            None => match angeboten.len() {
                0 => Err(fehler(
                    "Die Bank bietet kein TAN-Verfahren an, das das Haushaltsbuch beherrscht.",
                )),
                1 => Ok(angeboten.into_iter().next()),
                _ => Err(Abbruch::Verfahren(format!(
                    "Bitte im Bankzugang ein TAN-Verfahren wählen: {}.",
                    namen()
                ))),
            },
        }
    }

    /// Dialoginitialisierung mit starker Kundenauthentifizierung (HKTAN Prozess 4 zu HKIDN).
    fn anmelden(&mut self) -> Result<Option<TanFrage>, Abbruch> {
        self.dialog_id = "0".into();
        self.nr = 1;
        let mut segmente = vec![self.hkidn(), self.hkvvb()];
        if self.verfahren.is_some() {
            segmente.push(self.hktan_4("HKIDN"));
        }
        let antwort = self.senden(segmente, &self.funktion(), None)?;
        self.aufnehmen(&antwort);
        pruefen(&antwort)?;
        if let Some(frage) = self.tan_noetig(&antwort, None)? {
            return Ok(Some(frage));
        }
        self.abarbeiten()
    }

    /// Schickt die Aufträge nacheinander; hält an, wenn die Bank eine TAN will.
    fn abarbeiten(&mut self) -> Result<Option<TanFrage>, Abbruch> {
        if !self.geplant {
            self.planen()?;
        }
        while let Some(auftrag) = self.auftraege.pop_front() {
            let (segment, kennung) = self.auftrag_segment(&auftrag)?;
            let mut segmente = vec![segment];
            if self.verfahren.is_some() && tan::tan_pflicht(&self.bank.parameter, kennung) {
                segmente.push(self.hktan_4(kennung));
            }
            let antwort = self.senden(segmente, &self.funktion(), None)?;
            self.aufnehmen(&antwort);
            pruefen(&antwort)?;
            if let Some(frage) = self.tan_noetig(&antwort, Some(auftrag.clone()))? {
                return Ok(Some(frage));
            }
            self.auswerten(&auftrag, &antwort)?;
        }
        Ok(None)
    }

    fn tan_senden(&mut self, tan: Geheim) -> Result<Option<TanFrage>, Abbruch> {
        let offen = self
            .offen
            .take()
            .ok_or_else(|| fehler("Die Bank wartet gerade auf keine TAN."))?;
        if offen.entkoppelt {
            return Err(fehler(
                "Dieser Auftrag wird in der App der Bank freigegeben, nicht mit einer TAN.",
            ));
        }
        if tan.ist_leer() {
            self.offen = Some(offen);
            return Err(fehler("Bitte die TAN eingeben."));
        }
        let segment = self.hktan_folge("2", &offen.referenz);
        let antwort = self.senden(vec![segment], &self.funktion(), Some(&tan))?;
        drop(tan);
        self.aufnehmen(&antwort);
        pruefen(&antwort)?;
        self.nach_freigabe(offen.wofuer, &antwort)
    }

    fn status_abfragen(&mut self) -> Result<Option<TanFrage>, Abbruch> {
        let offen = self
            .offen
            .take()
            .ok_or_else(|| fehler("Die Bank wartet gerade auf keine Freigabe."))?;
        if !offen.entkoppelt {
            return Err(fehler("Für diesen Auftrag braucht die Bank eine TAN."));
        }
        let hoechstens = self.verfahren.as_ref().map_or(120, |v| v.hoechstens);
        self.abfragen += 1;
        if self.abfragen > hoechstens {
            return Err(fehler(
                "Die Freigabe in der App kam nicht rechtzeitig. Bitte den Abruf neu starten.",
            ));
        }
        let segment = self.hktan_folge("S", &offen.referenz);
        let antwort = self.senden(vec![segment], &self.funktion(), None)?;
        self.aufnehmen(&antwort);
        pruefen(&antwort)?;
        if antwort.hat("3956") {
            let frage = self.frage(String::new(), true, false);
            self.offen = Some(offen);
            return Ok(Some(frage));
        }
        self.nach_freigabe(offen.wofuer, &antwort)
    }

    fn nach_freigabe(
        &mut self,
        wofuer: Option<Auftrag>,
        antwort: &Antwort,
    ) -> Result<Option<TanFrage>, Abbruch> {
        self.abfragen = 0;
        if let Some(frage) = self.tan_noetig(antwort, wofuer.clone())? {
            return Ok(Some(frage));
        }
        if let Some(auftrag) = wofuer {
            self.auswerten(&auftrag, antwort)?;
        }
        self.abarbeiten()
    }

    /// Braucht die Bank eine TAN oder Freigabe? Dann Rückfrage merken.
    fn tan_noetig(
        &mut self,
        antwort: &Antwort,
        wofuer: Option<Auftrag>,
    ) -> Result<Option<TanFrage>, Abbruch> {
        if !(antwort.hat("0030") || antwort.hat("3955")) {
            return Ok(None);
        }
        let hitan = antwort.alle("HITAN").next().ok_or_else(|| {
            fehler("Die Bank verlangt eine TAN, hat aber keinen Auftrag genannt.")
        })?;
        let referenz = hitan.text(2, 0).to_string();
        if referenz.is_empty() || referenz == "noref" {
            return Ok(None);
        }
        let Some(verfahren) = &self.verfahren else {
            return Err(fehler(
                "Die Bank verlangt eine TAN, aber für diesen Zugang ist kein TAN-Verfahren gewählt.",
            ));
        };
        let entkoppelt = antwort.hat("3955") || verfahren.entkoppelt;
        if entkoppelt && verfahren.version < 7 {
            return Err(fehler(
                "Die Bank verlangt eine Freigabe in der App, die dieses TAN-Verfahren nicht unterstützt. Bitte im Bankzugang ein anderes wählen.",
            ));
        }
        let challenge = hitan.text(3, 0).to_string();
        let mut frage = self.frage(challenge.clone(), entkoppelt, true);
        // T4: photoTAN/QR-Code aus „Challenge HHD_UC“; Flickercode ehrlich als Satz.
        match tan::grafik_lesen(hitan.binaer(4, 0), &challenge) {
            tan::Grafik::Keine => {}
            tan::Grafik::Bild(bild) => frage.bild = Some(bild),
            tan::Grafik::NichtGezeigt(satz) => {
                if challenge.trim_start().starts_with("CHLGUC") {
                    // Der Text ist dann nur die Ziffernfolge für das Lesegerät.
                    frage.text = format!("Bitte die TAN eingeben ({}).", frage.verfahren);
                }
                frage.hinweis = Some(satz);
            }
        }
        self.offen = Some(Offen {
            referenz,
            wofuer,
            entkoppelt,
        });
        Ok(Some(frage))
    }

    fn frage(&self, challenge: String, entkoppelt: bool, erste: bool) -> TanFrage {
        let v = self.verfahren.clone().unwrap_or_default();
        let text = tan::text_saeubern(&challenge);
        let text = if !text.is_empty() && text != "nochallenge" {
            text
        } else if entkoppelt {
            format!(
                "Bitte den Abruf in der App der Bank freigeben ({}).",
                v.name
            )
        } else {
            format!("Bitte die TAN eingeben ({}).", v.name)
        };
        let sekunden = if erste {
            v.erste_abfrage_s
        } else {
            v.abstand_s
        };
        TanFrage {
            verfahren: v.name,
            text,
            entkoppelt,
            abstand_ms: if entkoppelt {
                u64::from(sekunden.max(1)) * 1000
            } else {
                0
            },
            bild: None,
            hinweis: None,
        }
    }

    /// Legt nach der Anmeldung fest, was je Konto abgefragt wird.
    fn planen(&mut self) -> Result<(), Abbruch> {
        self.geplant = true;
        let camt = !self.bank.camt_formate().is_empty();
        let kaz = self.bank.version("HIKAZS", &[5, 6, 7]).is_some();
        if !camt && !kaz {
            return Err(fehler(
                "Die Bank bietet keinen Abruf von Umsätzen über FinTS an.",
            ));
        }
        let saldo = self.bank.version("HISALS", &[5, 6, 7]).is_some();
        for (i, w) in self.wuensche.iter().enumerate() {
            let waehrung = self
                .bank
                .konten
                .iter()
                .find(|k| iban_normal(&k.iban) == iban_normal(&w.iban))
                .map(|k| k.waehrung.clone())
                .filter(|w| !w.is_empty())
                .unwrap_or_else(|| "EUR".into());
            self.ergebnisse.push(KontoErgebnis {
                konto_id: w.konto_id,
                format: if camt { Format::Camt052 } else { Format::Mt940 },
                umsaetze: Vec::new(),
                saldo: None,
                von: w.von,
                bis: w.bis,
                waehrung,
            });
            if saldo {
                self.auftraege.push_back(Auftrag::Saldo(i));
            }
            self.auftraege.push_back(Auftrag::Umsaetze(i, None));
        }
        Ok(())
    }

    /// Kontoangaben für den Auftrag: aus den Benutzerparametern, sonst aus der deutschen IBAN.
    fn konto(&self, i: usize) -> Result<BankKonto, Abbruch> {
        let iban = iban_normal(&self.wuensche[i].iban);
        if let Some(k) = self
            .bank
            .konten
            .iter()
            .find(|k| iban_normal(&k.iban) == iban)
        {
            return Ok(k.clone());
        }
        if iban.len() == 22 && iban.starts_with("DE") && iban.is_ascii() {
            return Ok(BankKonto {
                iban: iban.clone(),
                kontonr: iban[12..].trim_start_matches('0').to_string(),
                unterkonto: String::new(),
                blz: iban[4..12].to_string(),
                ..BankKonto::default()
            });
        }
        Err(fehler(format!(
            "Die Bank kennt kein Konto mit der IBAN {iban}. Bitte im Bankzugang das Konto der Bank wählen."
        )))
    }

    fn auftrag_segment(&self, auftrag: &Auftrag) -> Result<(Segment, &'static str), Abbruch> {
        match auftrag {
            Auftrag::Saldo(i) => {
                let k = self.konto(*i)?;
                let v = self.bank.version("HISALS", &[5, 6, 7]).unwrap_or(7);
                let konto = if v >= 7 { kti(&k) } else { ktv(&k) };
                Ok((Segment::neu("HKSAL", v, vec![konto, de("N")]), "HKSAL"))
            }
            Auftrag::Umsaetze(i, aufsetzpunkt) => {
                let k = self.konto(*i)?;
                let w = &self.wuensche[*i];
                let von = de(tag_fints(w.von));
                let bis = de(tag_fints(w.bis));
                let punkt = de(aufsetzpunkt.clone().unwrap_or_default());
                if self.ergebnisse[*i].format == Format::Camt052 {
                    let formate: Vec<Wert> = self
                        .bank
                        .camt_formate()
                        .into_iter()
                        .map(Wert::Text)
                        .collect();
                    Ok((
                        Segment::neu(
                            "HKCAZ",
                            1,
                            vec![kti(&k), formate, de("N"), von, bis, leer(), punkt],
                        ),
                        "HKCAZ",
                    ))
                } else {
                    let v = self.bank.version("HIKAZS", &[5, 6, 7]).unwrap_or(7);
                    let konto = if v >= 7 { kti(&k) } else { ktv(&k) };
                    Ok((
                        Segment::neu("HKKAZ", v, vec![konto, de("N"), von, bis, leer(), punkt]),
                        "HKKAZ",
                    ))
                }
            }
        }
    }

    /// Liest die Antwort auf einen Auftrag.
    fn auswerten(&mut self, auftrag: &Auftrag, antwort: &Antwort) -> Result<(), Abbruch> {
        match auftrag {
            Auftrag::Saldo(i) => {
                if let Some(s) = antwort.alle("HISAL").next() {
                    self.ergebnisse[*i].saldo = saldo_lesen(s);
                }
            }
            Auftrag::Umsaetze(i, _) => {
                let ergebnis = &mut self.ergebnisse[*i];
                for s in antwort.alle("HICAZ") {
                    for w in s.gruppe(2) {
                        if let Wert::Binaer(xml) = w {
                            ergebnis.umsaetze.extend(camt_lesen(xml, false)?);
                        }
                    }
                    if let Some(xml) = s.binaer(3, 0) {
                        ergebnis.umsaetze.extend(camt_lesen(xml, true)?);
                    }
                }
                for s in antwort.alle("HIKAZ") {
                    if let Some(daten) = s.binaer(0, 0) {
                        ergebnis
                            .umsaetze
                            .extend(mt940::lesen(daten, false).map_err(fehler)?);
                    }
                    if let Some(daten) = s.binaer(1, 0) {
                        ergebnis
                            .umsaetze
                            .extend(mt940::lesen(daten, true).map_err(fehler)?);
                    }
                }
                // Aufsetzpunkt: Die Bank hat noch mehr – im selben Dialog weiter abholen.
                if let Some(punkt) = antwort
                    .meldungen
                    .iter()
                    .find(|m| m.code == "3040")
                    .and_then(|m| m.parameter.first())
                    .filter(|p| !p.is_empty())
                {
                    self.auftraege
                        .push_front(Auftrag::Umsaetze(*i, Some(punkt.clone())));
                }
            }
        }
        Ok(())
    }

    fn funktion(&self) -> String {
        self.verfahren
            .as_ref()
            .map_or_else(|| "999".into(), |v| v.code.clone())
    }

    fn system_id(&self) -> String {
        self.zugang.system_id.clone().unwrap_or_else(|| "0".into())
    }

    fn hkidn(&self) -> Segment {
        Segment::neu(
            "HKIDN",
            2,
            vec![
                deg(&["280", &self.zugang.blz]),
                de(self.zugang.benutzer.as_str()),
                de(self.system_id()),
                de("1"),
            ],
        )
    }

    fn hkvvb(&self) -> Segment {
        let version: String = env!("CARGO_PKG_VERSION").chars().take(5).collect();
        Segment::neu(
            "HKVVB",
            3,
            vec![
                de("0"),
                de("0"),
                de("0"),
                de(self.zugang.produkt.as_str()),
                de(version),
            ],
        )
    }

    /// HKTAN Prozess 4: „für diesen Auftrag gilt starke Kundenauthentifizierung“.
    fn hktan_4(&self, kennung: &str) -> Segment {
        let v = self.verfahren.clone().unwrap_or_default();
        let medium = if v.medium_noetig {
            self.zugang.tan_medium.clone().unwrap_or_default()
        } else {
            String::new()
        };
        Segment::neu(
            "HKTAN",
            v.version.clamp(6, 7),
            vec![
                de("4"),
                de(kennung),
                leer(),
                leer(),
                leer(),
                leer(),
                leer(),
                leer(),
                leer(),
                leer(),
                de(medium),
            ],
        )
    }

    /// HKTAN Prozess 2 (TAN zum Auftrag) oder S (Stand der Freigabe in der App).
    fn hktan_folge(&self, prozess: &str, referenz: &str) -> Segment {
        let v = self.verfahren.as_ref().map_or(6, |v| v.version.clamp(6, 7));
        Segment::neu(
            "HKTAN",
            if prozess == "S" { 7 } else { v },
            vec![de(prozess), leer(), leer(), leer(), de(referenz), de("N")],
        )
    }

    /// Beendet den Dialog bei der Bank. Fehler dabei spielen keine Rolle mehr.
    fn beenden(&mut self) {
        if self.dialog_id != "0" {
            let id = self.dialog_id.clone();
            let _ = self.senden(
                vec![Segment::neu("HKEND", 1, vec![de(id)])],
                &self.funktion(),
                None,
            );
            self.dialog_id = "0".into();
        }
    }

    /// Baut, sendet und liest eine Nachricht.
    fn senden(
        &mut self,
        auftraege: Vec<Segment>,
        funktion: &str,
        tan: Option<&Geheim>,
    ) -> Result<Antwort, Abbruch> {
        let jetzt = OffsetDateTime::now_utc();
        let datum = format!(
            "{:04}{:02}{:02}",
            jetzt.year(),
            jetzt.month() as u8,
            jetzt.day()
        );
        let zeit = format!(
            "{:02}{:02}{:02}",
            jetzt.hour(),
            jetzt.minute(),
            jetzt.second()
        );
        let referenz =
            (jetzt.unix_timestamp_nanos().unsigned_abs() % 9_000_000 + 1_000_000).to_string();
        let blz = self.zugang.blz.clone();
        let benutzer = self.zugang.benutzer.clone();
        let system_id = self.system_id();

        let mut innen = Vec::new();
        let mut shk = Segment::neu(
            "HNSHK",
            4,
            vec![
                deg(&["PIN", "2"]),
                de(funktion),
                de(referenz.as_str()),
                de("1"),
                de("1"),
                deg(&["1", "", &system_id]),
                de("1"),
                deg(&["1", &datum, &zeit]),
                deg(&["1", "999", "1"]),
                deg(&["6", "10", "16"]),
                deg(&["280", &blz, &benutzer, "S", "0", "0"]),
            ],
        );
        shk.nummer = 2;
        innen.push(shk);
        let mut nummer = 3;
        for mut s in auftraege {
            s.nummer = nummer;
            nummer += 1;
            innen.push(s);
        }
        let mut signatur = vec![Wert::Text(self.pin.zeigen().to_string())];
        if let Some(t) = tan {
            signatur.push(Wert::Text(t.zeigen().to_string()));
        }
        let mut sha = Segment::neu("HNSHA", 2, vec![de(referenz.as_str()), leer(), signatur]);
        sha.nummer = nummer;
        innen.push(sha);
        let vsk = Segment::neu(
            "HNVSK",
            3,
            vec![
                deg(&["PIN", "2"]),
                de("998"),
                de("1"),
                deg(&["1", "", &system_id]),
                deg(&["1", &datum, &zeit]),
                vec![
                    "2".into(),
                    "2".into(),
                    "13".into(),
                    Wert::Binaer(vec![0; 8]),
                    "5".into(),
                    "1".into(),
                ],
                deg(&["280", &blz, &benutzer, "V", "0", "0"]),
                de("0"),
            ],
        );
        let nachricht = Zeroizing::new(nachricht::rahmen(
            &self.dialog_id,
            self.nr,
            Some(vsk),
            &innen,
            nummer + 1,
        ));
        // PIN und TAN aus den Segmenten löschen.
        if let Some(sha) = innen.last_mut() {
            for de in &mut sha.daten {
                for w in de {
                    match w {
                        Wert::Text(t) => t.zeroize(),
                        Wert::Binaer(b) => b.zeroize(),
                    }
                }
            }
        }
        let roh = self.uebertragen(&nachricht)?;
        drop(nachricht);
        self.nr += 1;
        let segmente = nachricht::nachricht_lesen(&roh).map_err(fehler)?;
        if let Some(kopf) = segmente.iter().find(|s| s.kennung == "HNHBK") {
            let id = kopf.text(2, 0);
            if !id.is_empty() && self.dialog_id == "0" {
                self.dialog_id = id.to_string();
            }
        }
        let meldungen = segmente
            .iter()
            .filter(|s| s.kennung == "HIRMG" || s.kennung == "HIRMS")
            .flat_map(|s| s.daten.iter())
            .map(|g| Meldung {
                code: g.first().map(Wert::text).unwrap_or("").to_string(),
                text: g.get(2).map(Wert::text).unwrap_or("").trim().to_string(),
                parameter: g.iter().skip(3).map(|w| w.text().to_string()).collect(),
            })
            .collect();
        Ok(Antwort {
            segmente,
            meldungen,
        })
    }

    fn uebertragen(&self, nachricht: &[u8]) -> Result<Vec<u8>, Abbruch> {
        let koerper = Zeroizing::new(nachricht::base64_kodieren(nachricht));
        let mut antwort = self
            .agent
            .post(self.zugang.adresse.trim())
            .header("Content-Type", "text/plain; charset=ISO-8859-1")
            .send(&koerper[..])
            .map_err(|e| match e {
                ureq::Error::Timeout(_) => fehler(format!(
                    "Die Bank hat nicht innerhalb von {} Sekunden geantwortet. Bitte später noch einmal versuchen.",
                    self.zugang.zeitlimit_s
                )),
                _ => fehler("Keine Verbindung zur Bank. Bitte FinTS-Adresse und Internetverbindung prüfen."),
            })?;
        drop(koerper);
        let status = antwort.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(fehler(format!(
                "Die Bank hat die Anfrage nicht angenommen (Fehler {status}). Bitte die FinTS-Adresse prüfen."
            )));
        }
        let text = antwort
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| fehler("Die Antwort der Bank kam nicht vollständig an."))?;
        nachricht::base64_lesen(&text)
            .ok_or_else(|| fehler("Die Antwort der Bank ließ sich nicht lesen."))
    }

    /// Merkt sich Bankparameter, Benutzerparameter, Kundensystem-ID und zugelassene Verfahren.
    fn aufnehmen(&mut self, antwort: &Antwort) {
        let b = &mut self.bank;
        let mut konten_neu = false;
        for s in &antwort.segmente {
            match s.kennung.as_str() {
                "HIBPA" => b.bankname = s.text(2, 0).trim().to_string(),
                "HISYN" => {
                    let id = s.text(0, 0).trim();
                    if !id.is_empty() {
                        b.system_id = Some(id.to_string());
                    }
                }
                "HIUPD" => {
                    if !konten_neu {
                        b.konten.clear();
                        konten_neu = true;
                    }
                    b.konten.push(upd_konto(s));
                }
                k if (k.starts_with("HI") && k.ends_with('S') && k.len() == 6) || k == "HIPINS" => {
                    b.parameter
                        .retain(|p| !(p.kennung == s.kennung && p.version == s.version));
                    b.parameter.push(s.clone());
                }
                _ => {}
            }
        }
        let verfahren = tan::verfahren_lesen(&b.parameter);
        if !verfahren.is_empty() {
            b.verfahren = verfahren;
        }
        if let Some(m) = antwort.meldungen.iter().find(|m| m.code == "3920") {
            b.erlaubt = Some(
                m.parameter
                    .iter()
                    .filter(|p| !p.is_empty())
                    .cloned()
                    .collect(),
            );
        }
    }
}

fn kti(k: &BankKonto) -> Vec<Wert> {
    deg(&[&k.iban, "", &k.kontonr, &k.unterkonto, "280", &k.blz])
}

fn ktv(k: &BankKonto) -> Vec<Wert> {
    deg(&[&k.kontonr, &k.unterkonto, "280", &k.blz])
}

fn tag_fints(t: Tag) -> String {
    format!("{:04}{:02}{:02}", t.year(), t.month() as u8, t.day())
}

fn tag_aus_fints(t: &str) -> Option<Tag> {
    if t.len() != 8 || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Date::from_calendar_date(
        t[..4].parse().ok()?,
        Month::try_from(t[4..6].parse::<u8>().ok()?).ok()?,
        t[6..].parse().ok()?,
    )
    .ok()
}

/// HISAL: gebuchter Saldo „C:1234,56:EUR:20261130“ im vierten Datenelement.
fn saldo_lesen(s: &Segment) -> Option<(Cent, Tag)> {
    let betrag = mt940::betrag_lesen(s.text(3, 1))?;
    let tag = tag_aus_fints(s.text(3, 3))?;
    let betrag = if s.text(3, 0) == "D" { -betrag } else { betrag };
    Some((betrag, tag))
}

fn upd_konto(s: &Segment) -> BankKonto {
    let iban = iban_normal(s.text(1, 0));
    let ist_iban = iban.len() >= 15 && iban.as_bytes()[..2].iter().all(u8::is_ascii_alphabetic);
    BankKonto {
        iban: if ist_iban { iban } else { String::new() },
        kontonr: s.text(0, 0).to_string(),
        unterkonto: s.text(0, 1).to_string(),
        blz: s.text(0, 3).to_string(),
        name: if ist_iban { s.text(7, 0) } else { "" }.trim().to_string(),
        inhaber: if ist_iban { s.text(5, 0) } else { "" }.trim().to_string(),
        waehrung: if ist_iban { s.text(4, 0) } else { "" }.trim().to_string(),
    }
}

fn camt_lesen(xml: &[u8], vorgemerkt: bool) -> Result<Vec<AuszugUmsatz>, Abbruch> {
    let gelesen = crate::import::lesen(xml, "abruf.xml")
        .map_err(|_| fehler("Die Umsätze der Bank (camt.052) ließen sich nicht lesen."))?;
    let mut umsaetze: Vec<AuszugUmsatz> = gelesen
        .auszuege
        .into_iter()
        .flat_map(|a| a.umsaetze)
        .collect();
    if vorgemerkt {
        for u in &mut umsaetze {
            u.vorgemerkt = true;
        }
    }
    Ok(umsaetze)
}

/// Stimmt etwas nicht, steht eine Meldung 9xxx in der Antwort. Daraus wird ein verständlicher Satz.
fn pruefen(antwort: &Antwort) -> Result<(), Abbruch> {
    let fehler_: Vec<&Meldung> = antwort
        .meldungen
        .iter()
        .filter(|m| m.code.starts_with('9'))
        .collect();
    if fehler_.is_empty() {
        return Ok(());
    }
    let allgemein = ["9050", "9800", "9010"];
    let m = fehler_
        .iter()
        .find(|m| bekannter_fehler(&m.code))
        .or_else(|| {
            fehler_
                .iter()
                .find(|m| !allgemein.contains(&m.code.as_str()))
        })
        .unwrap_or(&fehler_[0]);
    if m.code == "9955" {
        return Err(Abbruch::Verfahren(
            "Die Bank lässt das gewählte TAN-Verfahren nicht zu. Bitte im Bankzugang „Verbindung prüfen“ und ein anderes Verfahren wählen.".into(),
        ));
    }
    Err(fehler(meldung_text(&m.code, &m.text)))
}

fn bekannter_fehler(code: &str) -> bool {
    matches!(code, "9910" | "9942" | "9930" | "9931" | "9941" | "9955")
}

/// Rückmeldung der Bank als Satz ohne Fachwörter. Nie mit PIN oder TAN.
pub fn meldung_text(code: &str, text_der_bank: &str) -> String {
    match code {
        "9910" | "9942" => "Die Bank hat die Anmeldung abgelehnt: PIN oder Benutzerkennung stimmt nicht. Bitte prüfen – nach mehreren Fehlversuchen sperrt die Bank den Zugang.".into(),
        "9930" | "9931" => "Die Bank meldet den Zugang als gesperrt. Entsperren geht nur über die Bank.".into(),
        "9941" => "Die TAN stimmt nicht oder ist abgelaufen. Bitte den Abruf neu starten.".into(),
        _ if text_der_bank.is_empty() => format!("Die Bank hat den Abruf abgelehnt (Meldung {code})."),
        _ => format!("Die Bank hat den Abruf abgelehnt: „{text_der_bank}“ (Meldung {code})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresse_nur_verschluesselt_oder_auf_diesem_pc() {
        assert!(adresse_pruefen("https://fints.example.invalid/fints").is_ok());
        assert!(adresse_pruefen("http://127.0.0.1:4711/fints").is_ok());
        assert!(adresse_pruefen("http://localhost").is_ok());
        assert!(adresse_pruefen("http://fints.example.invalid/fints").is_err());
        assert!(adresse_pruefen("http://localhost.example.invalid/").is_err());
        assert!(adresse_pruefen("https://").is_err());
        assert!(adresse_pruefen("ftp://fints.example.invalid").is_err());
        assert!(adresse_pruefen("").is_err());
    }

    #[test]
    fn fehlertexte_verstaendlich_und_ohne_fachwoerter() {
        assert!(meldung_text("9942", "PIN falsch").contains("PIN oder Benutzerkennung"));
        assert!(meldung_text("9910", "").contains("PIN"));
        assert!(meldung_text("9999", "Wartung").contains("„Wartung“"));
        assert!(meldung_text("9999", "").contains("Meldung 9999"));
    }

    #[test]
    fn saldo_aus_hisal() {
        let s = nachricht::segmente_lesen(
            b"HISAL:5:7:3+DE00012345670000000001::1::280:01234567+Girokonto+EUR+D:12,5:EUR:20261130'",
        )
        .unwrap();
        assert_eq!(
            saldo_lesen(&s[0]),
            Some((Cent::new(-1_250), time::macros::date!(2026 - 11 - 30)))
        );
    }
}
