//! Fertige Daten für die Oberfläche. Alle Texte sind schon deutsch formatiert,
//! alle Zahlen kommen aus `rechnen`. Die Oberfläche zeigt nur an.

use crate::buchungen::Zugang;
use crate::datei::Haushalt;
use crate::datum::{self, Tag};
use crate::einstellungen;
use crate::fehler::Ergebnis;
use crate::geld::BetragAnzeige;
use crate::konten::abgleich;
use crate::rechnen::{self, Kennzahl};
use crate::sicherung;
use serde::Serialize;
use time::Weekday;

#[derive(Clone, Debug, Serialize)]
pub struct KontoZeile {
    pub id: i64,
    pub name: String,
    pub bank: String,
    pub art: String,
    /// Schritt 7 · B: IBAN (gruppiert) oder bei Kreditkarten „Karte 5100 00•• •••• 4711“; sonst leer.
    pub nummer: String,
    pub zugang: String,
    pub stand: BetragAnzeige,
    /// Name der Kennzahl, aus der `stand` kommt.
    pub stand_schluessel: String,
    pub rechenweg: Vec<rechnen::RechenZeile>,
    pub aktualitaet: String,
    /// „gut“, „achtung“ oder „neutral“ – bestimmt nur die Farbe.
    pub zustand: String,
    /// R2: Bei „vorläufig“ und „Nachweis fehlt“ ein Satz, warum – und was hilft. Sonst leer.
    pub erklaerung: Option<String>,
    /// Schritt 10 · A: derselbe Grund in einem kurzen Satz – die Kurzinfo am Zeichen „vorläufig“.
    /// Die ausführliche `erklaerung` steht im Dialog des Kontos und hinter der Kopfleiste.
    pub kurzinfo: Option<String>,
}

/// Schritt 10 · A: Was die Oberfläche auf jeder Seite braucht, um Hinweise und Module richtig zu
/// zeigen: welche Hinweise ausgeblendet sind und welche Module fehlen.
#[derive(Clone, Debug, Serialize)]
pub struct OberflaecheAnsicht {
    pub hinweise: crate::hinweise::HinweiseStand,
    pub module: crate::module::ModulStand,
}

pub fn oberflaeche(h: &Haushalt) -> Ergebnis<OberflaecheAnsicht> {
    Ok(OberflaecheAnsicht {
        hinweise: crate::hinweise::stand(h)?,
        module: crate::module::stand(h)?,
    })
}

/// R2: Ein vorläufiges Konto für die kurze Liste hinter „1 Konto vorläufig“ in der Kopfleiste.
#[derive(Clone, Debug, Serialize)]
pub struct VorlaeufigZeile {
    pub konto_id: i64,
    pub name: String,
    /// Wie in der Kontenliste, z. B. „vorläufig · Nachweis bis 30.10.“
    pub aktualitaet: String,
    /// Warum, und was hilft.
    pub erklaerung: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct StartAnsicht {
    pub haushalt: String,
    pub datum: String,
    pub datenstand: String,
    pub kennzahlen: Vec<Kennzahl>,
    /// Kachel „Offene Fristen“ (eine Anzahl, kein Betrag – darum nicht unter `kennzahlen`).
    pub fristen: crate::aufgaben::FristenKachel,
    pub konten: Vec<KontoZeile>,
    /// R2: die Konten hinter `datenstand` („1 Konto vorläufig“), mit Grund. Leer, wenn alle belegt.
    pub vorlaeufig: Vec<VorlaeufigZeile>,
    /// Schritt 7 · A: Anordnung der Startseite (Kacheln oben, breite und schmale Spalte, auch
    /// ausgeblendete), mit gespeicherten Auswertungen.
    pub kacheln: Vec<crate::auswertung::start::StartKachel>,
    /// Schritt 10 · R: Daten der Kacheln „Monatsbericht“ und „Budgets im Blick“.
    pub berichte: crate::berichte::StartBerichte,
}

#[derive(Clone, Debug, Serialize)]
pub struct KontenAnsicht {
    pub konten: Vec<KontoZeile>,
    pub summe: Kennzahl,
}

#[derive(Clone, Debug, Serialize)]
pub struct SicherungsAnsicht {
    pub speicherort: String,
    pub ordner: String,
    pub dateigroesse: String,
    pub nur_lesen: bool,
    pub ziel: String,
    pub automatisch: String,
    pub letzte: Option<String>,
    pub letzte_pruefung: Option<String>,
    pub aufbewahrung: String,
    pub einstellungen: Vec<einstellungen::EinstellungAnzeige>,
}

pub fn wochentag(tag: Tag) -> &'static str {
    match tag.weekday() {
        Weekday::Monday => "Montag",
        Weekday::Tuesday => "Dienstag",
        Weekday::Wednesday => "Mittwoch",
        Weekday::Thursday => "Donnerstag",
        Weekday::Friday => "Freitag",
        Weekday::Saturday => "Samstag",
        Weekday::Sunday => "Sonntag",
    }
}

pub fn konten(h: &Haushalt, heute: Tag) -> Ergebnis<KontenAnsicht> {
    let mut stmt = h.conn.prepare(
        "SELECT k.id, k.name, k.bank, k.art, k.zugang,
                (SELECT MAX(bis) FROM nachweis n WHERE n.konto_id = k.id), k.anfangsdatum,
                COALESCE(k.iban, ''), COALESCE(k.kartennummer, '')
         FROM konto k WHERE k.aktiv = 1 ORDER BY k.sortierung, k.id",
    )?;
    type Roh = (
        i64,
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        String,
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
            ))
        })?
        .collect::<Result<_, _>>()?;
    let frist = rechnen::vorlaeufig_ab_tagen(h)?;
    let mut konten = Vec::new();
    for (id, name, bank, art, zugang, _nur_auszug, anfang, iban, kartennummer) in roh {
        // Konten in Fremdwährung zeigen ihre Währung statt „€“ (`rechnen::kontostand` formatiert).
        let k = rechnen::kontostand(h, id, heute)?;
        // Schritt 10 · C: Nachweis ist der jüngste Kontoauszug oder passende Abgleich mit der
        // Banking-App (`konten::abgleich::nachweis`); ein Abgleich, der nicht passt, ist Achtung.
        let nachweis = abgleich::nachweis(h, id)?;
        let weicht_ab = zugang != "von_hand" && abgleich::weicht_ab(h, id)?;
        let wort = |n: &abgleich::Nachweis| match n.art {
            abgleich::NachweisArt::Kontoauszug => "Nachweis",
            abgleich::NachweisArt::BankingApp => "abgeglichen",
        };
        let (aktualitaet, zustand) = match (zugang.as_str(), nachweis) {
            ("von_hand", _) => ("von Hand geführt".to_string(), "neutral"),
            // Eine Regel für Kopfleiste, Konten und Auswertungen (`rechnen::vorlaeufig`).
            (_, Some(n)) if rechnen::vorlaeufig(Some(n.bis), heute, frist) => (
                format!(
                    "vorläufig · {} bis {}",
                    wort(&n),
                    datum::anzeigen_kurz(n.bis)
                ),
                "achtung",
            ),
            (_, Some(n)) if weicht_ab => (
                format!(
                    "Stand weicht ab · {} bis {}",
                    wort(&n),
                    datum::anzeigen_kurz(n.bis)
                ),
                "achtung",
            ),
            (_, Some(n)) => (
                format!("{} bis {}", wort(&n), datum::anzeigen_kurz(n.bis)),
                "gut",
            ),
            (_, None) => ("Nachweis fehlt".to_string(), "achtung"),
        };
        let erklaerung = (zustand == "achtung").then(|| {
            vorlaeufig_erklaerung(
                &zugang,
                nachweis,
                datum::lesen(&anfang),
                heute,
                weicht_ab,
                frist,
            )
        });
        let kurzinfo = (zustand == "achtung").then(|| match nachweis {
            Some(n) if rechnen::vorlaeufig(Some(n.bis), heute, frist) => {
                let tage = (heute - n.bis).whole_days();
                format!(
                    "Seit {tage} Tagen ohne Nachweis – belegt bis {}. Ab {frist} Tagen gilt der Stand als vorläufig.",
                    datum::anzeigen(n.bis)
                )
            }
            Some(_) => {
                "Der letzte Abgleich mit der Banking-App passt nicht zum gerechneten Stand."
                    .to_string()
            }
            None => "Noch kein Kontoauszug und kein Abgleich als Nachweis.".to_string(),
        });
        konten.push(KontoZeile {
            kurzinfo,
            id,
            name,
            bank,
            art: art_anzeige(&art).into(),
            nummer: crate::erfassen::nummer_anzeige(&art, &iban, &kartennummer),
            zugang: Zugang::anzeige(&zugang).into(),
            stand: k.betrag,
            stand_schluessel: k.schluessel,
            rechenweg: k.rechenweg,
            aktualitaet,
            zustand: zustand.into(),
            erklaerung,
        });
    }
    Ok(KontenAnsicht {
        konten,
        // T4: Fremdwährung rechnet `rechnen::auf_allen_konten` selbst (mit Kurs oder „nicht enthalten“).
        summe: rechnen::auf_allen_konten(h, heute)?,
    })
}

pub fn start(h: &Haushalt, heute: Tag) -> Ergebnis<StartAnsicht> {
    let k = konten(h, heute)?;
    let vorlaeufig = k.konten.iter().filter(|z| z.zustand == "achtung").count();
    let datenstand = match vorlaeufig {
        _ if k.konten.is_empty() => "Noch keine Konten".to_string(),
        0 => "Alle Konten nachgewiesen".to_string(),
        1 => "1 Konto vorläufig".to_string(),
        n => format!("{n} Konten vorläufig"),
    };
    let vorlaeufig = k
        .konten
        .iter()
        .filter(|z| z.zustand == "achtung")
        .map(|z| VorlaeufigZeile {
            konto_id: z.id,
            name: z.name.clone(),
            aktualitaet: z.aktualitaet.clone(),
            erklaerung: z.erklaerung.clone().unwrap_or_default(),
        })
        .collect();
    let mut kennzahlen = vec![k.summe];
    // Schritt 7 · A: feste Kennung je Kachel oben, damit sich ihre Anordnung merken lässt.
    let mut oben: Vec<crate::auswertung::start::Oben> = vec![(
        "auf_allen_konten".into(),
        "Auf allen Konten".into(),
        Some(kennzahlen[0].schluessel.clone()),
    )];
    // AP5: „Frei bis zum nächsten Eingang“ – nur wenn es einen Plan gibt.
    if let Some(frei) = crate::prognose::start_kennzahl(h, heute)? {
        oben.push((
            "frei_bis_eingang".into(),
            frei.titel.clone(),
            Some(frei.schluessel.clone()),
        ));
        kennzahlen.push(frei);
    }
    // „Übrig laut Plan“ – dieselbe Kennzahl wie im Monatsblatt, nur mit Plan; darunter der
    // „Überschuss bisher“ (gleicher Name wie in Monatsblatt und Auswertungen).
    let mut zweit: Option<(String, String)> = None;
    if let Some((uebrig, ueberschuss)) = crate::plan::blatt::start_kennzahl(h, heute)? {
        oben.push((
            "monat_uebrig".into(),
            uebrig.titel.clone(),
            Some(uebrig.schluessel.clone()),
        ));
        zweit = Some((ueberschuss.schluessel.clone(), "Überschuss bisher".into()));
        kennzahlen.push(uebrig);
        kennzahlen.push(ueberschuss);
    }
    oben.push(("fristen".into(), "Offene Fristen".into(), None));
    // Schritt 10 · R: Kacheln „Monatsbericht“ und „Budgets im Blick“ – nur wenn es sie gibt.
    let berichte = crate::berichte::start(h, heute, &mut kennzahlen)?;
    let mut weitere: Vec<(&str, &str, &str)> = Vec::new();
    if berichte.monatsbericht.is_some() {
        weitere.push((
            crate::berichte::KACHEL_MONATSBERICHT,
            "Monatsbericht",
            "seite",
        ));
    }
    if berichte.budgets.is_some() {
        weitere.push((crate::berichte::KACHEL_BUDGETS, "Budgets im Blick", "seite"));
    }
    // Schritt 10 · I: „Aufgefallen“ (die Kachel lädt ihre Funde selbst: `analyse_ansicht`).
    weitere.push((crate::analyse::KACHEL, "Aufgefallen", "haupt"));
    let mut kacheln = crate::auswertung::start::anordnung_mit(h, &oben, &weitere)?;
    if let Some((schluessel, titel)) = zweit
        && let Some(k) = kacheln.iter_mut().find(|k| k.kennung == "monat_uebrig")
    {
        k.zweit_schluessel = Some(schluessel);
        k.zweit_titel = Some(titel);
    }
    Ok(StartAnsicht {
        kacheln,
        berichte,
        haushalt: h.name()?,
        datum: format!("{}, {}", wochentag(heute), datum::anzeigen(heute)),
        datenstand,
        kennzahlen,
        fristen: crate::aufgaben::fristen_kachel(h, heute)?,
        konten: k.konten,
        vorlaeufig,
    })
}

/// R2: Warum ein Kontostand „vorläufig“ ist (oder der Nachweis fehlt) – und was hilft.
/// Nachweis ist ein Kontoauszug mit stimmender Saldenprobe (er belegt den Endsaldo an seinem
/// letzten Tag) oder – schwächer – ein Abgleich mit dem Stand laut Banking-App, der zum
/// gerechneten Stand passt (Schritt 10 · C). Exporte, Umsätze und Kategorien sind kein Nachweis.
fn vorlaeufig_erklaerung(
    zugang: &str,
    nachweis: Option<abgleich::Nachweis>,
    anfang: Option<Tag>,
    heute: Tag,
    weicht_ab: bool,
    frist: i64,
) -> String {
    let umsaetze = match zugang {
        "import" => {
            "Umsätze aus Exporten zählen schon mit, belegt sind sie aber erst durch einen Nachweis."
        }
        _ => "Umsätze aus dieser Zeit können noch fehlen.",
    };
    const ABHILFE: &str = "(Eingang oder beobachteter Ordner) oder das Konto öffnen und unter „Stand abgleichen“ den Stand laut Banking-App eintragen; ein Export ergänzt die Umsätze, belegt den Stand aber nicht.";
    const ABWEICHUNG: &str = "Der letzte Abgleich mit der Banking-App passt nicht zum gerechneten Stand – das Konto zeigt die Differenz und wo es sich zu suchen lohnt.";
    // Erst der Grund für „vorläufig“ (wie bisher), danach – wenn es sie gibt – die Abweichung.
    let dazu = if weicht_ab {
        format!(" Außerdem: {ABWEICHUNG}")
    } else {
        String::new()
    };
    match nachweis {
        Some(n) if weicht_ab && !rechnen::vorlaeufig(Some(n.bis), heute, frist) => {
            ABWEICHUNG.to_string()
        }
        Some(n) => {
            let tage = (heute - n.bis).whole_days();
            let belegt = match n.art {
                abgleich::NachweisArt::Kontoauszug => {
                    format!(
                        "Kontoauszüge belegen den Stand bis {}.",
                        datum::anzeigen(n.bis)
                    )
                }
                abgleich::NachweisArt::BankingApp => format!(
                    "Der Stand ist bis {} mit der Banking-App abgeglichen.",
                    datum::anzeigen(n.bis)
                ),
            };
            format!(
                "{belegt} Für die {tage} Tage danach fehlt ein Nachweis. {umsaetze} Abhilfe: den nächsten Kontoauszug einlesen {ABHILFE}{dazu}"
            )
        }
        None => format!(
            "Für dieses Konto gibt es noch keinen Kontoauszug und keinen Abgleich als Nachweis{}. {umsaetze} Abhilfe: einen Kontoauszug einlesen {ABHILFE}{dazu}",
            anfang
                .map(|a| format!(
                    " – der Stand rechnet mit dem Anfangssaldo vom {}",
                    datum::anzeigen(a)
                ))
                .unwrap_or_default()
        ),
    }
}

pub fn sicherung(h: &Haushalt) -> Ergebnis<SicherungsAnsicht> {
    let pfad = h.speicherort();
    let groesse = std::fs::metadata(pfad).map(|m| m.len()).unwrap_or(0);
    let ziel = einstellungen::lesen(h, "sicherung.ziel")?;
    Ok(SicherungsAnsicht {
        speicherort: pfad.display().to_string(),
        ordner: pfad
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        dateigroesse: groesse_anzeigen(groesse),
        nur_lesen: h.ist_nur_lesend(),
        ziel: if ziel.is_empty() {
            "noch kein Ziel gewählt".into()
        } else {
            ziel
        },
        automatisch: match einstellungen::lesen(h, "sicherung.automatisch")?.as_str() {
            "aus" => "aus".into(),
            _ => "täglich, beim ersten Öffnen nach 03:00".into(),
        },
        letzte: sicherung::letzte_anzeige(h)?,
        letzte_pruefung: sicherung::letzte_pruefung_anzeige(h)?,
        aufbewahrung: "7 tägliche, 4 wöchentliche, 12 monatliche".into(),
        einstellungen: einstellungen::uebersicht(h)?,
    })
}

fn art_anzeige(art: &str) -> &'static str {
    match art {
        "giro" => "Girokonto",
        "tagesgeld" => "Tagesgeld",
        "kreditkarte" => "Kreditkarte",
        "bargeld" => "Bargeld",
        "kredit" => "Kredit",
        _ => "Betriebskonto",
    }
}

pub fn groesse_anzeigen(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB * KB {
        format!("{} KB", ((b / KB).ceil() as u64).max(1))
    } else if b < KB * KB * KB {
        format!("{:.1} MB", b / KB / KB).replace('.', ",")
    } else {
        format!("{:.1} GB", b / KB / KB / KB).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buchungen::{self, KontoArt, NeuesKonto};
    use crate::geld::Cent;
    use time::macros::date;

    fn konto(h: &Haushalt, zugang: Zugang) -> i64 {
        buchungen::konto_anlegen(
            h,
            &NeuesKonto {
                name: "Girokonto Lena",
                bank: "Erfundene Bank",
                art: KontoArt::Giro,
                besitzer: "gemeinsam",
                zugang,
                haushaltskonto: true,
                anfangsdatum: date!(2026 - 09 - 29),
                anfangssaldo: Cent::new(90_000),
            },
        )
        .unwrap()
    }

    /// Gemeldet: Auszug bis 30.10. eingelesen, heute 03.12. – warum „vorläufig“?
    #[test]
    fn vorlaeufig_sagt_warum_und_was_hilft() {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let k = konto(&h, Zugang::Auszug);
        buchungen::nachweis_erfassen(&h, k, date!(2026 - 10 - 30), Cent::new(77_447), "test")
            .unwrap();
        let heute = date!(2026 - 12 - 03);
        let zeile = konten(&h, heute).unwrap().konten.remove(0);
        assert_eq!(zeile.aktualitaet, "vorläufig · Nachweis bis 30.10.");
        assert_eq!(
            zeile.erklaerung.as_deref(),
            Some(
                "Kontoauszüge belegen den Stand bis 30.10.2026. Für die 34 Tage danach fehlt ein Nachweis. Umsätze aus dieser Zeit können noch fehlen. Abhilfe: den nächsten Kontoauszug einlesen (Eingang oder beobachteter Ordner) oder das Konto öffnen und unter „Stand abgleichen“ den Stand laut Banking-App eintragen; ein Export ergänzt die Umsätze, belegt den Stand aber nicht."
            )
        );
        let start = start(&h, heute).unwrap();
        assert_eq!(start.datenstand, "1 Konto vorläufig");
        assert_eq!(start.vorlaeufig.len(), 1);
        assert_eq!(start.vorlaeufig[0].konto_id, k);
        assert_eq!(
            Some(start.vorlaeufig[0].erklaerung.clone()),
            zeile.erklaerung
        );

        // Belegt bis vor 20 Tagen: nicht vorläufig, keine Erklärung, leere Liste.
        let frisch = date!(2026 - 11 - 19);
        let zeile = konten(&h, frisch).unwrap().konten.remove(0);
        assert_eq!(zeile.zustand, "gut");
        assert_eq!(zeile.erklaerung, None);
        assert!(start_vorlaeufig_leer(&h, frisch));
    }

    /// Schritt 10 · A: Die Frist ist eine Einstellung (`konten.vorlaeufig_nach_tagen`, Standard 20).
    /// Konten, Kopfleiste und Auswertungen folgen ihr gemeinsam; der Stichtag zählt mit.
    #[test]
    fn frist_fuer_vorlaeufig_ist_einstellbar() {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        let k = konto(&h, Zugang::Auszug);
        // Nachweis bis 31.10. (Monatsende), heute 20.11.: genau 20 Tage.
        buchungen::nachweis_erfassen(&h, k, date!(2026 - 10 - 31), Cent::new(90_000), "test")
            .unwrap();
        let heute = date!(2026 - 11 - 20);
        assert_eq!(rechnen::vorlaeufig_ab_tagen(&h).unwrap(), 20);
        assert_eq!(konten(&h, heute).unwrap().konten[0].zustand, "gut");
        assert_eq!(konten(&h, heute).unwrap().konten[0].kurzinfo, None);
        // Ein Tag später (21 Tage) ist es vorläufig.
        let morgen = date!(2026 - 11 - 21);
        let zeile = konten(&h, morgen).unwrap().konten.remove(0);
        assert_eq!(zeile.zustand, "achtung");
        assert_eq!(
            zeile.kurzinfo.as_deref(),
            Some(
                "Seit 21 Tagen ohne Nachweis – belegt bis 31.10.2026. Ab 20 Tagen gilt der Stand als vorläufig."
            )
        );

        // Strenger: 14 Tage – dann ist schon der 20.11. vorläufig; 14.11. (genau 14 Tage) noch nicht.
        crate::einstellungen::setzen(&h, rechnen::EINSTELLUNG_VORLAEUFIG, "14").unwrap();
        assert_eq!(rechnen::vorlaeufig_ab_tagen(&h).unwrap(), 14);
        assert_eq!(konten(&h, heute).unwrap().konten[0].zustand, "achtung");
        assert_eq!(start(&h, heute).unwrap().datenstand, "1 Konto vorläufig");
        assert_eq!(
            konten(&h, date!(2026 - 11 - 14)).unwrap().konten[0].zustand,
            "gut"
        );
        assert_eq!(
            konten(&h, date!(2026 - 11 - 15)).unwrap().konten[0].zustand,
            "achtung"
        );

        // Großzügiger: 45 Tage – über den Jahreswechsel: 15.12. (45 Tage) gut, 16.12. vorläufig.
        crate::einstellungen::setzen(&h, rechnen::EINSTELLUNG_VORLAEUFIG, "45").unwrap();
        assert_eq!(
            konten(&h, date!(2026 - 12 - 15)).unwrap().konten[0].zustand,
            "gut"
        );
        assert_eq!(
            konten(&h, date!(2026 - 12 - 16)).unwrap().konten[0].zustand,
            "achtung"
        );
        // Die Auswertungen nennen dieselbe Frist im Satz.
        let abfrage = crate::auswertung::Abfrage::neu(
            crate::auswertung::Kennzahl::Ausgaben,
            crate::auswertung::Gruppe::Kategorie,
        );
        let e = crate::auswertung::rechnen(&h, date!(2027 - 01 - 20), &abfrage).unwrap();
        assert!(e.vorlaeufig);
        assert!(
            e.hinweise[0].text.contains("für mehr als 45 Tage"),
            "{}",
            e.hinweise[0].text
        );

        // Unsinnige Werte: zurück zum Standard.
        crate::einstellungen::zuruecksetzen(&h, rechnen::EINSTELLUNG_VORLAEUFIG).unwrap();
        assert_eq!(rechnen::vorlaeufig_ab_tagen(&h).unwrap(), 20);
        assert!(rechnen::vorlaeufig(None, heute, 20));
    }

    fn start_vorlaeufig_leer(h: &Haushalt, heute: Tag) -> bool {
        start(h, heute).unwrap().vorlaeufig.is_empty()
    }

    #[test]
    fn ohne_nachweis_und_bei_exporten() {
        let tmp = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&tmp.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        konto(&h, Zugang::Import);
        let zeile = konten(&h, date!(2026 - 12 - 03)).unwrap().konten.remove(0);
        assert_eq!(zeile.aktualitaet, "Nachweis fehlt");
        let text = zeile.erklaerung.unwrap();
        assert!(text.contains("noch keinen Kontoauszug"), "{text}");
        assert!(text.contains("Anfangssaldo vom 29.09.2026"), "{text}");
        assert!(
            text.contains("Umsätze aus Exporten zählen schon mit"),
            "{text}"
        );
        assert!(text.contains("beobachteter Ordner"), "{text}");
        assert!(!text.contains("Abruf"), "{text}");
        assert!(text.contains("Abhilfe"), "{text}");
        // Von Hand geführte Konten sind nie vorläufig.
        let tmp2 = tempfile::tempdir().unwrap();
        let h2 = Haushalt::anlegen(&tmp2.path().join("t.hhb"), "erfunden-123", "Test").unwrap();
        konto(&h2, Zugang::VonHand);
        let zeile = konten(&h2, date!(2026 - 12 - 03)).unwrap().konten.remove(0);
        assert_eq!(zeile.erklaerung, None);
    }
}
