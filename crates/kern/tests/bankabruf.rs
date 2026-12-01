//! S3 · Bankabruf per FinTS gegen eine simulierte Bank (127.0.0.1, Nachrichten Base64 wie echt).
//! Alle Daten sind erfunden: „Musterbank“, BLZ mit führender 0 (gibt es in Deutschland nicht),
//! IBANs mit Prüfziffer 00, PIN und TAN nur für diese Tests.

use kern::bankabruf::nachricht::{self, Segment, Wert, de, deg, leer};
use kern::bankabruf::{self, AbrufBericht, BankzugangEingabe, Geheim, Schritt, TanFrage};
use kern::buchungen::{self, KontoArt, NeuesKonto, Zugang};
use kern::datum::Tag;
use kern::{Cent, Haushalt, einstellungen, rechnen};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use time::macros::date;

const HEUTE: Tag = date!(2026 - 11 - 30);
const BLZ: &str = "01234567";
const IBAN: &str = "DE00012345670000000001";
const PIN: &str = "24680";
const TAN: &str = "135790";
const BENUTZER: &str = "tom-muster";

/// Erlaubte Geschäftsvorfälle: nur lesen.
const NUR_LESEN: &[&str] = &[
    "HKIDN", "HKVVB", "HKSYN", "HKTAN", "HKSAL", "HKKAZ", "HKCAZ", "HKEND",
];

#[derive(Clone)]
struct Umsatz {
    tag: &'static str,
    cent: i64,
    name: &'static str,
    zweck: &'static str,
}

fn umsaetze() -> Vec<Umsatz> {
    vec![
        Umsatz {
            tag: "2026-11-02",
            cent: 250_000,
            name: "Muster GmbH",
            zweck: "Gehalt November",
        },
        Umsatz {
            tag: "2026-11-05",
            cent: -480,
            name: "Bäckerei Krume",
            zweck: "Brötchen",
        },
        Umsatz {
            tag: "2026-11-10",
            cent: -4_580,
            name: "Stadtwerke Musterstadt",
            zweck: "Strom November",
        },
    ]
}

/// 1.000,00 + 2.500,00 − 4,80 − 45,80
const SALDO: i64 = 344_940;

#[derive(Clone)]
struct Szenario {
    camt: bool,
    /// (Code, Name, Freigabe in der App)
    verfahren: Vec<(&'static str, &'static str, bool)>,
    erlaubt: Vec<&'static str>,
    tan_bei_anmeldung: bool,
    tan_fuer_umsaetze: bool,
    /// So oft meldet die Bank bei der App-Freigabe noch „ausstehend“.
    warten: u32,
    /// Umsätze in zwei Teilen (Aufsetzpunkt).
    zwei_teile: bool,
    pin_fehler: &'static str,
    saldo: i64,
    /// T4: Inhalt von „Challenge HHD_UC“ (photoTAN-Bild oder Flickercode), wenn eine TAN nötig ist.
    hhd_uc: Option<Vec<u8>>,
}

impl Default for Szenario {
    fn default() -> Self {
        Szenario {
            camt: true,
            verfahren: vec![
                ("912", "SMS-TAN (Test)", false),
                ("946", "App-Freigabe (Test)", true),
            ],
            erlaubt: vec!["912"],
            tan_bei_anmeldung: false,
            tan_fuer_umsaetze: false,
            warten: 0,
            zwei_teile: false,
            pin_fehler: "9942",
            saldo: SALDO,
            hhd_uc: None,
        }
    }
}

#[derive(Default)]
struct DialogStand {
    offen: Option<(String, Option<Segment>)>,
    abfragen: u32,
}

#[derive(Default)]
struct Mitschrift {
    /// Kennungen der Segmente jeder Nachricht.
    nachrichten: Vec<Vec<String>>,
    /// Zeiträume und Aufsetzpunkte der Umsatzabfragen.
    umsatzabfragen: Vec<(String, String, String)>,
    /// Rohe Nachrichten (dekodiert), um nach der PIN zu suchen.
    roh: Vec<Vec<u8>>,
    dialoge: HashMap<String, DialogStand>,
    naechster_dialog: u32,
    system_ids: u32,
}

struct Bank {
    szenario: Mutex<Szenario>,
    mitschrift: Mutex<Mitschrift>,
}

struct Antwort {
    meldungen: Vec<Segment>,
    daten: Vec<Segment>,
    global: Vec<Vec<Wert>>,
}

fn rueck(code: &str, text: &str, parameter: &[&str]) -> Vec<Wert> {
    let mut g = deg(&[code, "", text]);
    g.extend(parameter.iter().map(|p| Wert::from(*p)));
    g
}

fn hirms(bezug: u32, meldungen: Vec<Vec<Wert>>) -> Segment {
    let mut s = Segment::neu("HIRMS", 2, meldungen);
    s.bezug = Some(bezug);
    s
}

fn tag_fints(t: &str) -> String {
    t.replace('-', "")
}

impl Bank {
    fn starten(szenario: Szenario) -> (Arc<Bank>, String) {
        let bank = Arc::new(Bank {
            szenario: Mutex::new(szenario),
            mitschrift: Mutex::new(Mitschrift::default()),
        });
        let lauscher = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!(
            "http://127.0.0.1:{}/fints",
            lauscher.local_addr().unwrap().port()
        );
        let b = bank.clone();
        std::thread::spawn(move || {
            for verbindung in lauscher.incoming() {
                let Ok(v) = verbindung else { continue };
                let b = b.clone();
                std::thread::spawn(move || b.verbindung(v));
            }
        });
        (bank, adresse)
    }

    fn verbindung(&self, strom: TcpStream) {
        let mut leser = BufReader::new(strom.try_clone().unwrap());
        let mut schreiber = strom;
        loop {
            let mut laenge = 0usize;
            let mut zeile = String::new();
            let mut erste = true;
            loop {
                zeile.clear();
                if leser.read_line(&mut zeile).unwrap_or(0) == 0 {
                    return;
                }
                if erste {
                    assert!(zeile.starts_with("POST "), "nur POST: {zeile}");
                    erste = false;
                }
                let z = zeile.trim_end();
                if z.is_empty() {
                    break;
                }
                if let Some((k, w)) = z.split_once(':')
                    && k.eq_ignore_ascii_case("content-length")
                {
                    laenge = w.trim().parse().unwrap();
                }
            }
            let mut koerper = vec![0; laenge];
            leser.read_exact(&mut koerper).unwrap();
            let antwort = self.antworten(&koerper);
            let kopf = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
                antwort.len()
            );
            schreiber.write_all(kopf.as_bytes()).unwrap();
            schreiber.write_all(&antwort).unwrap();
        }
    }

    fn antworten(&self, koerper: &[u8]) -> Vec<u8> {
        let roh = nachricht::base64_lesen(koerper).expect("Anfrage ist Base64");
        let segmente = nachricht::nachricht_lesen(&roh).expect("Anfrage ist FinTS");
        let sz = self.szenario.lock().unwrap().clone();
        let mut m = self.mitschrift.lock().unwrap();
        m.roh.push(roh.clone());
        m.nachrichten
            .push(segmente.iter().map(|s| s.kennung.clone()).collect());

        let kopf = segmente.iter().find(|s| s.kennung == "HNHBK").unwrap();
        let mut dialog_id = kopf.text(2, 0).to_string();
        let nr: u32 = kopf.text(3, 0).parse().unwrap();
        let funktion = segmente
            .iter()
            .find(|s| s.kennung == "HNSHK")
            .unwrap()
            .text(1, 0)
            .to_string();
        let sha = segmente.iter().find(|s| s.kennung == "HNSHA").unwrap();
        let (pin, tan) = (sha.text(2, 0).to_string(), sha.text(2, 1).to_string());
        if dialog_id == "0" {
            m.naechster_dialog += 1;
            dialog_id = format!("DIALOG-{}", m.naechster_dialog);
        }
        let mut a = Antwort {
            meldungen: vec![],
            daten: vec![],
            global: vec![],
        };
        if pin != PIN {
            a.global.push(rueck("9050", "Teilweise fehlerhaft.", &[]));
            a.meldungen
                .push(hirms(3, vec![rueck(sz.pin_fehler, "PIN falsch.", &[])]));
            return self.verpacken(&dialog_id, nr, a);
        }
        let mut fehler = false;
        for s in &segmente {
            let n = s.nummer;
            match s.kennung.as_str() {
                "HKIDN" => {
                    assert_eq!(s.text(0, 1), BLZ);
                    assert_eq!(s.text(1, 0), BENUTZER);
                }
                "HKVVB" => {
                    assert_eq!(
                        s.text(3, 0),
                        "ERFUNDEN0001",
                        "Produktnummer aus der Einstellung"
                    );
                    a.daten.extend(bpd(&sz));
                    a.daten.push(Segment::neu(
                        "HIUPD",
                        6,
                        vec![
                            deg(&["1", "", "280", BLZ]),
                            de(IBAN),
                            de(BENUTZER),
                            de("1"),
                            de("EUR"),
                            de("Tom Muster"),
                            leer(),
                            de("Girokonto"),
                        ],
                    ));
                    let mut erlaubt = deg(&["3920", "", "Zugelassene Verfahren."]);
                    erlaubt.extend(sz.erlaubt.iter().map(|c| Wert::from(*c)));
                    a.meldungen.push(hirms(
                        n,
                        vec![erlaubt, rueck("0020", "Information fehlerfrei.", &[])],
                    ));
                }
                "HKSYN" => {
                    m.system_ids += 1;
                    a.daten.push(Segment::neu("HISYN", 4, vec![de("SYS-0001")]));
                    a.meldungen.push(hirms(n, vec![rueck("0020", "Ok.", &[])]));
                }
                "HKTAN" => {
                    let prozess = s.text(0, 0);
                    let stand = m.dialoge.entry(dialog_id.clone()).or_default();
                    match prozess {
                        "4" => {
                            if funktion != "999" && !sz.erlaubt.contains(&funktion.as_str()) {
                                a.meldungen.push(hirms(
                                    n,
                                    vec![rueck("9955", "Verfahren nicht zugelassen.", &[])],
                                ));
                                fehler = true;
                                continue;
                            }
                            let kennung = s.text(1, 0);
                            let noetig = (kennung == "HKIDN" && sz.tan_bei_anmeldung)
                                || (kennung != "HKIDN" && sz.tan_fuer_umsaetze);
                            if noetig {
                                let entkoppelt =
                                    sz.verfahren.iter().any(|v| v.0 == funktion && v.2);
                                let auftrag = segmente
                                    .iter()
                                    .find(|x| x.kennung == kennung && kennung != "HKIDN")
                                    .cloned();
                                stand.offen = Some(("AUFTRAG-7".into(), auftrag));
                                stand.abfragen = 0;
                                let mut felder = vec![
                                    de("4"),
                                    leer(),
                                    de("AUFTRAG-7"),
                                    de(if entkoppelt {
                                        "Bitte den Abruf in der App bestätigen."
                                    } else {
                                        "Bitte die TAN aus der SMS eingeben.<br>Auftrag: Umsätze abrufen"
                                    }),
                                ];
                                if let Some(hhd) = &sz.hhd_uc {
                                    felder.push(vec![Wert::Binaer(hhd.clone())]);
                                }
                                a.daten.push(Segment::neu("HITAN", 7, felder));
                                a.meldungen.push(hirms(
                                    n,
                                    vec![if entkoppelt {
                                        rueck("3955", "Freigabe in der App.", &[])
                                    } else {
                                        rueck("0030", "TAN erforderlich.", &[])
                                    }],
                                ));
                            } else {
                                a.daten.push(Segment::neu(
                                    "HITAN",
                                    7,
                                    vec![de("4"), leer(), de("noref"), de("nochallenge")],
                                ));
                                a.meldungen.push(hirms(
                                    n,
                                    vec![rueck(
                                        "3076",
                                        "Keine starke Authentifizierung nötig.",
                                        &[],
                                    )],
                                ));
                            }
                        }
                        "2" | "S" => {
                            let (referenz, auftrag) =
                                stand.offen.clone().expect("Es wartet ein Auftrag");
                            assert_eq!(s.text(4, 0), referenz);
                            if prozess == "2" {
                                assert_eq!(s.version, 7);
                                if tan != TAN {
                                    a.meldungen
                                        .push(hirms(n, vec![rueck("9941", "TAN ungültig.", &[])]));
                                    fehler = true;
                                    continue;
                                }
                            } else {
                                assert!(tan.is_empty(), "Statusabfrage ohne TAN");
                                stand.abfragen += 1;
                                if stand.abfragen <= sz.warten {
                                    a.daten.push(Segment::neu(
                                        "HITAN",
                                        7,
                                        vec![de("S"), leer(), de(referenz.as_str())],
                                    ));
                                    a.meldungen.push(hirms(
                                        n,
                                        vec![rueck("3956", "Freigabe steht noch aus.", &[])],
                                    ));
                                    continue;
                                }
                            }
                            stand.offen = None;
                            a.daten.push(Segment::neu(
                                "HITAN",
                                7,
                                vec![de(prozess), leer(), de(referenz.as_str())],
                            ));
                            a.meldungen
                                .push(hirms(n, vec![rueck("0020", "Freigegeben.", &[])]));
                            if let Some(auftrag) = auftrag {
                                self.geschaeft(&sz, &mut m, &auftrag, n, &mut a);
                            }
                        }
                        _ => panic!("unbekannter TAN-Prozess {prozess}"),
                    }
                }
                "HKSAL" | "HKKAZ" | "HKCAZ" => {
                    // Mit HKTAN Prozess 4 und TAN-Pflicht kommt die Antwort erst nach der TAN.
                    let wartet = sz.tan_fuer_umsaetze
                        && segmente.iter().any(|x| {
                            x.kennung == "HKTAN" && x.text(0, 0) == "4" && x.text(1, 0) == s.kennung
                        });
                    if !wartet {
                        self.geschaeft(&sz, &mut m, s, n, &mut a);
                    }
                }
                "HKEND" => {
                    assert_eq!(s.text(0, 0), dialog_id);
                    a.meldungen
                        .push(hirms(n, vec![rueck("0100", "Dialog beendet.", &[])]));
                }
                "HNHBK" | "HNSHK" | "HNSHA" | "HNHBS" => {}
                andere => panic!("Die simulierte Bank kennt {andere} nicht"),
            }
        }
        if fehler {
            a.global.push(rueck("9050", "Teilweise fehlerhaft.", &[]));
            a.daten.clear();
        } else {
            a.global
                .push(rueck("0010", "Nachricht entgegengenommen.", &[]));
        }
        drop(m);
        self.verpacken(&dialog_id, nr, a)
    }

    fn geschaeft(&self, sz: &Szenario, m: &mut Mitschrift, s: &Segment, n: u32, a: &mut Antwort) {
        match s.kennung.as_str() {
            "HKSAL" => {
                assert_eq!(s.text(0, 0), IBAN);
                let betrag = Cent::new(sz.saldo.abs()).zahl().replace('.', "");
                a.daten.push(Segment::neu(
                    "HISAL",
                    7,
                    vec![
                        deg(&[IBAN, "", "1", "", "280", BLZ]),
                        de("Girokonto"),
                        de("EUR"),
                        deg(&[
                            if sz.saldo < 0 { "D" } else { "C" },
                            &betrag,
                            "EUR",
                            "20261130",
                        ]),
                    ],
                ));
                a.meldungen
                    .push(hirms(n, vec![rueck("0020", "Saldo.", &[])]));
            }
            "HKKAZ" | "HKCAZ" => {
                let camt = s.kennung == "HKCAZ";
                assert_eq!(camt, sz.camt, "camt nur, wenn die Bank es anbietet");
                let (von, bis, punkt) = if camt {
                    assert_eq!(
                        s.text(1, 0),
                        "urn:iso:std:iso:20022:tech:xsd:camt.052.001.08"
                    );
                    (s.text(3, 0), s.text(4, 0), s.text(6, 0))
                } else {
                    (s.text(2, 0), s.text(3, 0), s.text(5, 0))
                };
                m.umsatzabfragen
                    .push((von.to_string(), bis.to_string(), punkt.to_string()));
                let alle: Vec<Umsatz> = umsaetze()
                    .into_iter()
                    .filter(|u| {
                        tag_fints(u.tag).as_str() >= von && tag_fints(u.tag).as_str() <= bis
                    })
                    .collect();
                let teil: Vec<Umsatz> = match (sz.zwei_teile, punkt) {
                    (false, _) => alle,
                    (true, "") => alle.iter().take(2).cloned().collect(),
                    (true, "WEITER-2") => alle.iter().skip(2).cloned().collect(),
                    (_, p) => panic!("unbekannter Aufsetzpunkt {p}"),
                };
                if camt {
                    a.daten.push(Segment::neu(
                        "HICAZ",
                        1,
                        vec![
                            deg(&[IBAN, "", "1", "", "280", BLZ]),
                            de("urn:iso:std:iso:20022:tech:xsd:camt.052.001.08"),
                            vec![Wert::Binaer(camt_xml(&teil).into_bytes())],
                        ],
                    ));
                } else {
                    a.daten.push(Segment::neu(
                        "HIKAZ",
                        7,
                        vec![vec![Wert::Binaer(mt940(&teil))]],
                    ));
                }
                let mut meldungen = vec![rueck("0020", "Umsätze.", &[])];
                if sz.zwei_teile && punkt.is_empty() {
                    meldungen.push(rueck(
                        "3040",
                        "Es liegen weitere Informationen vor.",
                        &["WEITER-2"],
                    ));
                }
                a.meldungen.push(hirms(n, meldungen));
            }
            _ => unreachable!(),
        }
    }

    fn verpacken(&self, dialog_id: &str, nr: u32, a: Antwort) -> Vec<u8> {
        let mut innen = vec![Segment::neu("HIRMG", 2, a.global)];
        innen.extend(a.meldungen);
        innen.extend(a.daten);
        for (i, s) in innen.iter_mut().enumerate() {
            s.nummer = i as u32 + 2;
        }
        let abschluss = innen.len() as u32 + 2;
        let vsk = Segment::neu("HNVSK", 3, vec![deg(&["PIN", "2"])]);
        nachricht::base64_kodieren(&nachricht::rahmen(
            dialog_id,
            nr,
            Some(vsk),
            &innen,
            abschluss,
        ))
    }

    fn kennungen(&self) -> Vec<String> {
        let m = self.mitschrift.lock().unwrap();
        m.nachrichten.iter().flatten().cloned().collect()
    }
}

fn bpd(sz: &Szenario) -> Vec<Segment> {
    let mut tan = deg(&["J", "N", "0"]);
    for (code, name, entkoppelt) in &sz.verfahren {
        let mut felder = vec![
            *code,
            "2",
            if *entkoppelt { "Decoupled" } else { "SMS" },
            "",
            "",
            *name,
            "6",
            "1",
            "TAN",
            "2048",
            "J",
            "2",
            "N",
            "0",
            "0",
            "N",
            "N",
            "00",
            "0",
            "N",
            "1",
        ];
        felder.extend(if *entkoppelt {
            ["120", "1", "1", "J", "J"]
        } else {
            ["", "", "", "", ""]
        });
        tan.extend(felder.into_iter().map(Wert::from));
    }
    let j = |b: bool| if b { "J" } else { "N" };
    let mut liste = vec![
        Segment::neu(
            "HIBPA",
            3,
            vec![
                de("12"),
                deg(&["280", BLZ]),
                de("Musterbank"),
                de("3"),
                de("1"),
                de("300"),
            ],
        ),
        Segment::neu("HITANS", 7, vec![de("1"), de("1"), de("0"), tan]),
        Segment::neu(
            "HIPINS",
            1,
            vec![
                de("1"),
                de("1"),
                de("0"),
                deg(&[
                    "5",
                    "20",
                    "6",
                    "Benutzerkennung",
                    "",
                    "HKSAL",
                    "N",
                    "HKKAZ",
                    j(sz.tan_fuer_umsaetze),
                    "HKCAZ",
                    j(sz.tan_fuer_umsaetze),
                ]),
            ],
        ),
        Segment::neu("HISALS", 7, vec![de("1"), de("1"), de("0")]),
        Segment::neu(
            "HIKAZS",
            7,
            vec![de("1"), de("1"), de("0"), deg(&["90", "N", "N"])],
        ),
    ];
    if sz.camt {
        liste.push(Segment::neu(
            "HICAZS",
            1,
            vec![
                de("1"),
                de("1"),
                de("0"),
                deg(&[
                    "90",
                    "N",
                    "N",
                    "urn:iso:std:iso:20022:tech:xsd:camt.052.001.08",
                ]),
            ],
        ));
    }
    liste
}

fn camt_xml(liste: &[Umsatz]) -> String {
    let mut x = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.052.001.08"><BkToCstmrAcctRpt><GrpHdr><MsgId>T</MsgId></GrpHdr><Rpt><Id>1</Id><Acct><Id><IBAN>{IBAN}</IBAN></Id><Ccy>EUR</Ccy></Acct>"#
    );
    for u in liste {
        let haben = u.cent > 0;
        let betrag = format!("{}.{:02}", u.cent.abs() / 100, u.cent.abs() % 100);
        let partei = if haben { "Dbtr" } else { "Cdtr" };
        x.push_str(&format!(
            r#"<Ntry><Amt Ccy="EUR">{betrag}</Amt><CdtDbtInd>{}</CdtDbtInd><Sts><Cd>BOOK</Cd></Sts><BookgDt><Dt>{}</Dt></BookgDt><ValDt><Dt>{}</Dt></ValDt><NtryDtls><TxDtls><RltdPties><{partei}><Pty><Nm>{}</Nm></Pty></{partei}></RltdPties><RmtInf><Ustrd>{}</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>"#,
            if haben { "CRDT" } else { "DBIT" },
            u.tag,
            u.tag,
            u.name,
            u.zweck
        ));
    }
    x.push_str("</Rpt></BkToCstmrAcctRpt></Document>");
    x
}

fn mt940(liste: &[Umsatz]) -> Vec<u8> {
    let mut t = String::from(":20:STARTUMS\r\n:25:01234567/1\r\n:28C:0\r\n:60F:C261001EUR0,00\r\n");
    for u in liste {
        let d = tag_fints(u.tag);
        let betrag = format!("{},{:02}", u.cent.abs() / 100, u.cent.abs() % 100);
        t.push_str(&format!(
            ":61:{}{}{}{betrag}NTRFNONREF\r\n:86:166?00UEBERWEISUNG?20SVWZ+{}?32{}\r\n",
            &d[2..],
            &d[4..],
            if u.cent > 0 { "C" } else { "D" },
            u.zweck,
            u.name
        ));
    }
    t.push_str(":62F:C261130EUR0,00\r\n-\r\n");
    t.chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap())
        .collect()
}

struct Probe {
    _ordner: tempfile::TempDir,
    h: Haushalt,
    konto: i64,
    bank: Arc<Bank>,
}

fn probe(szenario: Szenario) -> Probe {
    let ordner = tempfile::tempdir().unwrap();
    let h = Haushalt::anlegen(&ordner.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
    kern::plan::festen_tag_setzen(&h, HEUTE).unwrap();
    let konto = buchungen::konto_anlegen(
        &h,
        &NeuesKonto {
            name: "Gemeinschaftskonto",
            bank: "Musterbank",
            art: KontoArt::Giro,
            besitzer: "gemeinsam",
            zugang: Zugang::Auszug,
            haushaltskonto: true,
            anfangsdatum: date!(2026 - 09 - 30),
            anfangssaldo: Cent::new(100_000),
        },
    )
    .unwrap();
    datei(ordner.path())
        .execute(
            "UPDATE konto SET iban = ?1 WHERE id = ?2",
            rusqlite::params![IBAN, konto],
        )
        .unwrap();
    let (bank, adresse) = Bank::starten(szenario);
    bankabruf::zugang_speichern(
        &h,
        konto,
        &BankzugangEingabe {
            blz: BLZ.into(),
            adresse,
            benutzerkennung: BENUTZER.into(),
            ..BankzugangEingabe::default()
        },
    )
    .unwrap();
    bankabruf::produktnummer_setzen(&h, "ERFUNDEN0001").unwrap();
    Probe {
        _ordner: ordner,
        h,
        konto,
        bank,
    }
}

/// Zweite Verbindung zur (verschlüsselten) Haushaltsdatei, um nachzusehen, was gespeichert ist.
fn datei(ordner: &std::path::Path) -> rusqlite::Connection {
    let c = rusqlite::Connection::open(ordner.join("t.hhb")).unwrap();
    c.pragma_update(None, "key", "erfunden-123").unwrap();
    c
}

impl Probe {
    fn db(&self) -> rusqlite::Connection {
        datei(self._ordner.path())
    }
}

/// Ruft ab und beantwortet Rückfragen: TAN eingeben bzw. bei App-Freigabe nachfragen.
fn abrufen(p: &Probe, pin: &str, tan: &str) -> (Result<AbrufBericht, kern::Fehler>, Vec<TanFrage>) {
    let mut fragen = Vec::new();
    let ergebnis = (|| {
        let auftrag = bankabruf::auftrag_lesen(&p.h, HEUTE, p.konto, false)?;
        let mut schritt = bankabruf::starten(auftrag, Geheim::neu(pin.into()))?;
        loop {
            match schritt {
                Schritt::Fertig(kopf, ergebnis) => {
                    return bankabruf::eintragen(&p.h, HEUTE, &kopf, &ergebnis);
                }
                Schritt::Frage(laufend, frage) => {
                    assert!(!laufend.abgelaufen());
                    let entkoppelt = frage.entkoppelt;
                    fragen.push(frage);
                    assert!(fragen.len() < 10, "zu viele Rückfragen");
                    schritt = if entkoppelt {
                        laufend.weiter()?
                    } else {
                        laufend.tan(Geheim::neu(tan.into()))?
                    };
                }
            }
        }
    })();
    (ergebnis, fragen)
}

fn pruefen(p: &Probe) -> AbrufBericht {
    let auftrag = bankabruf::auftrag_lesen(&p.h, HEUTE, p.konto, true).unwrap();
    match bankabruf::starten(auftrag, Geheim::neu(PIN.into())).unwrap() {
        Schritt::Fertig(kopf, e) => bankabruf::eintragen(&p.h, HEUTE, &kopf, &e).unwrap(),
        Schritt::Frage(..) => panic!("Prüfen braucht keine TAN"),
    }
}

fn anzahl_umsaetze(p: &Probe) -> i64 {
    p.db()
        .query_row(
            "SELECT count(*) FROM umsatz WHERE konto_id = ?1",
            [p.konto],
            |r| r.get(0),
        )
        .unwrap()
}

/// Nichts außer lesenden Geschäftsvorfällen, PIN nirgends im Haushalt.
fn nur_lesend_und_ohne_pin(p: &Probe) {
    for k in p.bank.kennungen() {
        if k.starts_with("HK") {
            assert!(
                NUR_LESEN.contains(&k.as_str()),
                "{k} ist kein lesender Geschäftsvorfall"
            );
        }
    }
    let db = p.db();
    let mut stmt = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .unwrap();
    let tabellen: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for t in tabellen {
        let mut stmt = db.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
        let spalten = stmt.column_count();
        let mut zeilen = stmt.query([]).unwrap();
        while let Some(z) = zeilen.next().unwrap() {
            for i in 0..spalten {
                if let Ok(Some(text)) = z.get::<_, Option<String>>(i) {
                    assert!(!text.contains(PIN), "PIN in Tabelle {t}");
                    assert!(!text.contains(TAN), "TAN in Tabelle {t}");
                }
            }
        }
    }
}

#[test]
fn abnahme_01_erfolg_mit_camt_und_derselbe_zeitraum_zweimal_bucht_nichts_doppelt() {
    let p = probe(Szenario::default());
    let (bericht, fragen) = abrufen(&p, PIN, TAN);
    let bericht = bericht.unwrap();
    assert!(fragen.is_empty());
    assert!(bericht.erfolg);
    assert_eq!(bericht.konten[0].neu, 3);
    assert!(
        bericht
            .text
            .contains("Bank meldet am 30.11.2026 3.449,40 €, im Haushaltsbuch 3.449,40 €."),
        "{}",
        bericht.text
    );
    assert_eq!(anzahl_umsaetze(&p), 3);
    let (art, format, stufe): (String, String, String) = p.db()
        .query_row(
            "SELECT hk.art, hk.format, u.stufe FROM umsatz u JOIN herkunft hk ON hk.id = u.herkunft_id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!((art.as_str(), format.as_str()), ("abruf", "fints-camt052"));
    assert_eq!(stufe, "gebucht", "Der Abruf ist kein Nachweis");
    let nachweise: i64 = p
        .db()
        .query_row("SELECT count(*) FROM nachweis", [], |r| r.get(0))
        .unwrap();
    assert_eq!(nachweise, 0);
    // Erster Abruf: 90 Tage zurück, aber nicht vor das Anfangsdatum (30.09.).
    assert_eq!(
        p.bank.mitschrift.lock().unwrap().umsatzabfragen[0],
        ("20261001".into(), "20261130".into(), String::new())
    );

    // Derselbe Zeitraum noch einmal (Überlappung 14 Tage, dazu 60 Tage zurück): nichts doppelt.
    einstellungen::setzen(&p.h, "fints.ueberlappung_tage", "60").unwrap();
    let (zweiter, _) = abrufen(&p, PIN, TAN);
    let zweiter = zweiter.unwrap();
    assert_eq!(zweiter.konten[0].neu, 0);
    assert_eq!(zweiter.konten[0].schon_vorhanden, 3);
    assert_eq!(anzahl_umsaetze(&p), 3);
    assert_eq!(
        p.bank.mitschrift.lock().unwrap().umsatzabfragen[1].0,
        "20261001",
        "30.11. minus 60 Tage, begrenzt auf das Anfangsdatum"
    );
    let stand = rechnen::kontostand(&p.h, p.konto, HEUTE).unwrap();
    assert_eq!(stand.betrag.text, "3.449,40 €");

    // Kundensystem-ID nur einmal geholt; Verfahren automatisch gewählt (nur eins zugelassen).
    assert_eq!(p.bank.mitschrift.lock().unwrap().system_ids, 1);
    let z = bankabruf::bankzugang_ansicht(&p.h, p.konto).unwrap();
    assert_eq!(z.eingabe.tan_verfahren, "912");
    assert!(z.stand.contains("Musterbank"));
    let a = bankabruf::abruf_ansicht(&p.h, HEUTE).unwrap();
    assert_eq!(a.konten[0].zuletzt, "Zuletzt abgerufen am 30.11.2026");
    let v = a.konten[0].vergleich.as_ref().unwrap();
    assert!(v.stimmt);
    assert_eq!(v.buch.schluessel, format!("kontostand:{}", p.konto));
    nur_lesend_und_ohne_pin(&p);
}

#[test]
fn erfolg_mit_mt940_und_aufsetzpunkt_in_zwei_teilen() {
    let p = probe(Szenario {
        camt: false,
        zwei_teile: true,
        ..Szenario::default()
    });
    let (bericht, _) = abrufen(&p, PIN, TAN);
    let bericht = bericht.unwrap();
    assert_eq!(bericht.konten[0].neu, 3, "{}", bericht.text);
    let abfragen = p.bank.mitschrift.lock().unwrap().umsatzabfragen.clone();
    assert_eq!(abfragen.len(), 2);
    assert_eq!(abfragen[1].2, "WEITER-2");
    let (name, zweck, format): (String, String, String) = p
        .db()
        .query_row(
            "SELECT u.gegenpartei, u.verwendungszweck, hk.format FROM umsatz u
             JOIN herkunft hk ON hk.id = u.herkunft_id WHERE u.betrag_cent = -480",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (name.as_str(), zweck.as_str()),
        ("Bäckerei Krume", "Brötchen")
    );
    assert_eq!(format, "fints-mt940");
    assert_eq!(
        rechnen::kontostand(&p.h, p.konto, HEUTE)
            .unwrap()
            .betrag
            .text,
        "3.449,40 €"
    );
    nur_lesend_und_ohne_pin(&p);
}

#[test]
fn camt_mit_aufsetzpunkt_holt_beide_teile() {
    let p = probe(Szenario {
        zwei_teile: true,
        ..Szenario::default()
    });
    let (bericht, _) = abrufen(&p, PIN, TAN);
    assert_eq!(bericht.unwrap().konten[0].neu, 3);
    assert_eq!(p.bank.mitschrift.lock().unwrap().umsatzabfragen.len(), 2);
}

#[test]
fn falsche_pin_ergibt_einen_verstaendlichen_satz() {
    for code in ["9942", "9910"] {
        let p = probe(Szenario {
            pin_fehler: code,
            ..Szenario::default()
        });
        let (ergebnis, _) = abrufen(&p, "99999", TAN);
        let text = ergebnis.unwrap_err().to_string();
        assert!(
            text.contains("PIN oder Benutzerkennung stimmt nicht"),
            "{text}"
        );
        assert!(!text.contains("99999"));
        assert_eq!(anzahl_umsaetze(&p), 0);
        nur_lesend_und_ohne_pin(&p);
    }
}

#[test]
fn tan_noetig_manuelle_eingabe() {
    let p = probe(Szenario {
        tan_bei_anmeldung: true,
        tan_fuer_umsaetze: true,
        ..Szenario::default()
    });
    let (bericht, fragen) = abrufen(&p, PIN, TAN);
    assert_eq!(bericht.unwrap().konten[0].neu, 3);
    assert_eq!(fragen.len(), 2, "Anmeldung und Umsätze");
    assert!(!fragen[0].entkoppelt);
    assert_eq!(fragen[0].verfahren, "SMS-TAN (Test)");
    assert_eq!(
        fragen[0].text,
        "Bitte die TAN aus der SMS eingeben.\nAuftrag: Umsätze abrufen"
    );
    nur_lesend_und_ohne_pin(&p);

    // Falsche TAN: verständlicher Satz, nichts gebucht.
    let p = probe(Szenario {
        tan_bei_anmeldung: true,
        ..Szenario::default()
    });
    let (ergebnis, _) = abrufen(&p, PIN, "000000");
    let text = ergebnis.unwrap_err().to_string();
    assert!(text.contains("TAN stimmt nicht"), "{text}");
    assert_eq!(anzahl_umsaetze(&p), 0);
}

/// „Challenge HHD_UC“ einer photoTAN: Länge und Medientyp, Länge und Bild.
fn matrixcode(medientyp: &str, bild: &[u8]) -> Vec<u8> {
    let mut d = (medientyp.len() as u16).to_be_bytes().to_vec();
    d.extend_from_slice(medientyp.as_bytes());
    d.extend_from_slice(&(bild.len() as u16).to_be_bytes());
    d.extend_from_slice(bild);
    d
}

/// T4: Die Bank schickt zur TAN eine Grafik (photoTAN, QR-Code). Sie kommt geprüft als Bild im
/// TAN-Dialog an; der Abruf läuft danach wie mit jeder TAN.
#[test]
fn tan_grafik_der_bank_kommt_als_geprueftes_bild() {
    // Erfundenes Bild mit binären Sonderzeichen (auch ' + : ? @), wie sie in echten Bildern stehen.
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(b"\x00\x01'+:?@\xff erfundene Bilddaten");
    let p = probe(Szenario {
        tan_bei_anmeldung: true,
        hhd_uc: Some(matrixcode("image/png", &png)),
        ..Szenario::default()
    });
    let (bericht, fragen) = abrufen(&p, PIN, TAN);
    assert_eq!(bericht.unwrap().konten[0].neu, 3);
    let bild = fragen[0].bild.as_ref().expect("Bild im TAN-Dialog");
    assert_eq!(bild.medientyp, "image/png");
    assert_eq!(
        kern::bankabruf::nachricht::base64_lesen(bild.base64.as_bytes()).unwrap(),
        png
    );
    assert_eq!(fragen[0].hinweis, None);
    assert!(fragen[0].text.starts_with("Bitte die TAN"));
    // So bekommt es die Oberfläche.
    let auftrag = bankabruf::auftrag_lesen(&p.h, HEUTE, p.konto, false).unwrap();
    let Schritt::Frage(laufend, frage) =
        bankabruf::starten(auftrag, Geheim::neu(PIN.into())).unwrap()
    else {
        panic!("TAN nötig");
    };
    let json = serde_json::to_value(bankabruf::AbrufSchritt::frage(&laufend.kopf, &frage)).unwrap();
    assert_eq!(json["bild"]["medientyp"], "image/png");
    assert_eq!(json["bild"]["base64"], bild.base64.as_str());
    laufend.abbrechen();
    nur_lesend_und_ohne_pin(&p);

    // Angeblich PNG, in Wahrheit etwas anderes: kein Bild, ehrlicher Satz.
    let p = probe(Szenario {
        tan_bei_anmeldung: true,
        hhd_uc: Some(matrixcode("image/png", b"<svg onload='x'/>")),
        ..Szenario::default()
    });
    let (_, fragen) = abrufen(&p, PIN, TAN);
    assert!(fragen[0].bild.is_none());
    assert!(
        fragen[0]
            .hinweis
            .as_deref()
            .unwrap()
            .contains("nicht anzeigen")
    );
}

/// T4: chipTAN mit Flickercode zeigt das Programm nicht – es sagt das, statt nichts zu zeigen.
#[test]
fn tan_flickercode_wird_ehrlich_nicht_gezeigt() {
    let p = probe(Szenario {
        tan_bei_anmeldung: true,
        hhd_uc: Some(b"0388A01239230124622DE00123456780000001".to_vec()),
        ..Szenario::default()
    });
    let (bericht, fragen) = abrufen(&p, PIN, TAN);
    assert!(fragen[0].bild.is_none());
    let hinweis = fragen[0].hinweis.as_deref().unwrap();
    assert!(
        hinweis.starts_with(
            "Dieses Verfahren zeigt das Programm noch nicht – bitte ein anderes TAN-Verfahren wählen"
        ),
        "{hinweis}"
    );
    // Wer die TAN trotzdem hat (Gerät mit Handeingabe), kann sie eingeben.
    assert_eq!(bericht.unwrap().konten[0].neu, 3);
}

#[test]
fn entkoppelte_freigabe_erst_wartend_dann_frei() {
    let p = probe(Szenario {
        erlaubt: vec!["946"],
        tan_bei_anmeldung: true,
        warten: 2,
        ..Szenario::default()
    });
    let (bericht, fragen) = abrufen(&p, PIN, "");
    assert_eq!(bericht.unwrap().konten[0].neu, 3);
    // Erst die Aufforderung, dann zweimal „wartet noch“, beim dritten Nachfragen frei.
    assert_eq!(fragen.len(), 3);
    assert!(fragen.iter().all(|f| f.entkoppelt));
    assert_eq!(fragen[0].text, "Bitte den Abruf in der App bestätigen.");
    assert_eq!(fragen[0].abstand_ms, 1000);
    let m = p.bank.mitschrift.lock().unwrap();
    let statusabfragen = m
        .nachrichten
        .iter()
        .filter(|n| n.iter().any(|k| k == "HKTAN") && n.len() == 5)
        .count();
    assert!(statusabfragen >= 3);
    drop(m);
    nur_lesend_und_ohne_pin(&p);
}

#[test]
fn bank_verlangt_anderes_tan_verfahren() {
    // Erst prüfen: Die Bank bietet beide Verfahren an, gewählt wird SMS-TAN.
    let p = probe(Szenario {
        erlaubt: vec!["912", "946"],
        ..Szenario::default()
    });
    let bericht = pruefen(&p);
    assert!(
        bericht
            .text
            .contains("Verbindung steht: Musterbank, 1 Konto bei der Bank."),
        "{}",
        bericht.text
    );
    assert!(
        bericht
            .text
            .contains("„SMS-TAN (Test)“ und „App-Freigabe (Test)“")
    );
    let z = bankabruf::bankzugang_ansicht(&p.h, p.konto).unwrap();
    assert_eq!(z.verfahren.len(), 2);
    assert_eq!(z.bank_konten[0].wert, IBAN);
    assert_eq!(
        z.eingabe.tan_verfahren, "",
        "bei zwei Verfahren wählt der Mensch"
    );

    // Ohne Wahl: ehrlicher Hinweis statt Raten.
    let (ohne, _) = abrufen(&p, PIN, TAN);
    let ohne = ohne.unwrap();
    assert!(!ohne.erfolg);
    assert!(ohne.text.contains("TAN-Verfahren wählen"), "{}", ohne.text);

    let mut e = z.eingabe.clone();
    e.tan_verfahren = "912".into();
    bankabruf::zugang_speichern(&p.h, p.konto, &e).unwrap();

    // Die Bank lässt SMS-TAN nicht mehr zu.
    p.bank.szenario.lock().unwrap().erlaubt = vec!["946"];
    let (bericht, _) = abrufen(&p, PIN, TAN);
    let bericht = bericht.unwrap();
    assert!(!bericht.erfolg);
    assert!(
        bericht.text.contains("TAN-Verfahren nicht zu"),
        "{}",
        bericht.text
    );
    assert_eq!(anzahl_umsaetze(&p), 0);

    // Nach erneutem Prüfen steht nur noch die App-Freigabe zur Wahl.
    pruefen(&p);
    let z = bankabruf::bankzugang_ansicht(&p.h, p.konto).unwrap();
    assert_eq!(z.verfahren.len(), 1);
    assert_eq!(z.verfahren[0].wert, "946");
    nur_lesend_und_ohne_pin(&p);
}

#[test]
fn saldo_weicht_ab_meldet_eine_aufgabe() {
    let p = probe(Szenario {
        saldo: SALDO + 1_250,
        ..Szenario::default()
    });
    let (bericht, _) = abrufen(&p, PIN, TAN);
    let bericht = bericht.unwrap();
    assert!(
        bericht.text.contains("Unterschied −12,50 €"),
        "{}",
        bericht.text
    );
    let offen = kern::aufgaben::offene(&p.h).unwrap();
    assert!(offen.iter().any(|a| a.art == "bankabruf.saldo"));
    let a = bankabruf::abruf_ansicht(&p.h, HEUTE).unwrap();
    assert!(!a.konten[0].vergleich.as_ref().unwrap().stimmt);
}

#[test]
fn rueckfrage_laeuft_ab() {
    let p = probe(Szenario {
        tan_bei_anmeldung: true,
        ..Szenario::default()
    });
    einstellungen::setzen(&p.h, "fints.tan_warten_minuten", "1").unwrap();
    let mut auftrag = bankabruf::auftrag_lesen(&p.h, HEUTE, p.konto, false).unwrap();
    auftrag.kopf.warten = std::time::Duration::ZERO;
    match bankabruf::starten(auftrag, Geheim::neu(PIN.into())).unwrap() {
        Schritt::Frage(laufend, _) => {
            std::thread::sleep(std::time::Duration::from_millis(5));
            assert!(laufend.abgelaufen());
            laufend.abbrechen();
        }
        Schritt::Fertig(..) => panic!("TAN erwartet"),
    }
    assert!(p.bank.kennungen().last().is_some_and(|k| k == "HNHBS"));
    assert!(p.bank.kennungen().iter().any(|k| k == "HKEND"));
}

#[test]
fn quelltext_kennt_nur_lesende_geschaeftsvorfaelle() {
    let quellen = [
        include_str!("../src/bankabruf.rs"),
        include_str!("../src/bankabruf/dialog.rs"),
        include_str!("../src/bankabruf/nachricht.rs"),
        include_str!("../src/bankabruf/tan.rs"),
        include_str!("../src/bankabruf/mt940.rs"),
    ];
    for q in quellen {
        let b = q.as_bytes();
        for i in 0..b.len().saturating_sub(5) {
            if &b[i..i + 2] == b"HK" && b[i + 2..i + 5].iter().all(u8::is_ascii_uppercase) {
                let kennung = &q[i..i + 5];
                assert!(
                    NUR_LESEN.contains(&kennung),
                    "{kennung} gehört nicht in den Bankabruf"
                );
            }
        }
    }
}
