//! Schritt 7 · K: Lange Arbeiten der KI im Hintergrund.
//!
//! Eine Arbeit (z. B. „Kategorien vergeben“) läuft in einem eigenen Faden. Den Haushalt hält sie
//! nur für kurze Schritte (`kern::hintergrund::Zugriff`); während das Modell antwortet, können alle
//! anderen Seiten laden und ändern. Den Stand meldet sie als Ereignis `ki-arbeit` – bei jedem neuen
//! Schritt und jede Sekunde, solange auf die KI gewartet wird (die Wartezeit läuft sichtbar hoch).
//! „Abbrechen“ wirkt nach dem laufenden Schritt. Hier wird nichts berechnet: Texte kommen aus dem Kern.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kern::datum::Tag;
use kern::hintergrund::{Anzeige, Ende, Fortschritt, Marke, MitMarke, Stand, Zugriff};
use kern::ki::nach_einlesen;
use kern::{Ergebnis, Fehler, Haushalt};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::sitzung::Programm;

/// Name des Ereignisses an die Oberfläche.
pub const EREIGNIS: &str = "ki-arbeit";

/// Was die Oberfläche bekommt: der laufende Stand oder (am Ende) das Ergebnis.
#[derive(Clone, Serialize)]
pub struct ArbeitsMeldung {
    pub laeuft: bool,
    pub anzeige: Option<Anzeige>,
    pub ende: Option<Ende>,
    /// Schritt 8 · E: Sprung aus der Meldung am Ende („12 Zuordnungen der KI ansehen →“).
    pub sprung: Option<nach_einlesen::Sprung>,
}

/// Schritt 8 · E: Wie eine Arbeit endet – das Ergebnis und auf Wunsch ein Sprung. Eine Arbeit, die
/// nur ein `Ende` liefert, hat keinen Sprung.
pub struct Abschluss {
    pub ende: Ende,
    pub sprung: Option<nach_einlesen::Sprung>,
    /// Review 4: Danach prüfen, ob ein Lauf nach dem Einlesen wartet? Nicht nach einem Lauf, der
    /// selbst mit einem Fehler aufhörte – sonst startete er sofort wieder (und scheiterte erneut).
    /// Seine Buchungen bleiben vorgemerkt; das nächste Einlesen oder die nächste Arbeit nimmt sie.
    pub erneut_pruefen: bool,
}

impl From<Ende> for Abschluss {
    fn from(ende: Ende) -> Abschluss {
        Abschluss {
            ende,
            sprung: None,
            erneut_pruefen: true,
        }
    }
}

#[derive(Default)]
struct Lage {
    stand: Stand,
    /// Seit wann auf die KI gewartet wird (für den gerade gemeldeten Schritt).
    wartet_seit: Option<Instant>,
    fertig: bool,
}

struct Laufend {
    abbrechen: Arc<AtomicBool>,
    lage: Arc<Mutex<Lage>>,
}

/// Die eine laufende Arbeit (höchstens eine gleichzeitig).
#[derive(Default)]
pub struct Arbeiten(Mutex<Option<Laufend>>);

impl Arbeiten {
    fn laufend(&self) -> std::sync::MutexGuard<'_, Option<Laufend>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn anzeige(lage: &Lage, abbrechen: bool) -> Anzeige {
    Anzeige::aus(
        &lage.stand,
        lage.wartet_seit.map(|t| t.elapsed().as_secs()),
        abbrechen,
    )
}

/// Gibt den offenen Haushalt nur für einen Schritt her: Sperre nehmen, Schritt, Sperre lösen.
/// Ist inzwischen ein anderer (oder kein) Haushalt offen, hört die Arbeit mit einem Satz auf.
pub struct ProgrammZugriff {
    app: AppHandle,
    datei: PathBuf,
}

impl Zugriff for ProgrammZugriff {
    fn mit<T>(&self, schritt: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
        let programm = self.app.state::<Programm>();
        let stand = programm.stand();
        let offen = stand
            .offen
            .as_ref()
            .filter(|o| o.haushalt.speicherort() == self.datei);
        match offen {
            Some(o) => schritt(&o.haushalt),
            None => Err(Fehler::Ungueltig(
                "Der Haushalt wurde inzwischen gesperrt oder gewechselt. Die Arbeit hört hier auf; was schon erledigt ist, bleibt.".into(),
            )),
        }
    }
}

/// Meldet den Stand an die Oberfläche und fragt nach „Abbrechen“.
pub struct Melder {
    app: AppHandle,
    abbrechen: Arc<AtomicBool>,
    lage: Arc<Mutex<Lage>>,
}

impl Fortschritt for Melder {
    fn melden(&self, stand: &Stand) {
        let meldung = {
            let mut lage = self.lage.lock().unwrap_or_else(|e| e.into_inner());
            lage.wartet_seit = if !stand.wartet_auf_ki {
                None
            } else if lage.stand.wartet_auf_ki && lage.stand.schritt == stand.schritt {
                lage.wartet_seit
            } else {
                Some(Instant::now())
            };
            lage.stand = stand.clone();
            anzeige(&lage, self.abbrechen.load(Ordering::SeqCst))
        };
        let _ = self.app.emit(
            EREIGNIS,
            ArbeitsMeldung {
                laeuft: true,
                anzeige: Some(meldung),
                ende: None,
                sprung: None,
            },
        );
    }

    fn abgebrochen(&self) -> bool {
        self.abbrechen.load(Ordering::SeqCst)
    }
}

/// Uhr: jede Sekunde den Stand erneut senden, solange auf die KI gewartet wird.
fn uhr_starten(app: &AppHandle, lage: Arc<Mutex<Lage>>, abbrechen: Arc<AtomicBool>) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let meldung = {
                let lage = lage.lock().unwrap_or_else(|e| e.into_inner());
                if lage.fertig {
                    break;
                }
                if !lage.stand.wartet_auf_ki {
                    continue;
                }
                anzeige(&lage, abbrechen.load(Ordering::SeqCst))
            };
            let _ = app.emit(
                EREIGNIS,
                ArbeitsMeldung {
                    laeuft: true,
                    anzeige: Some(meldung),
                    ende: None,
                    sprung: None,
                },
            );
        }
    });
}

/// Startet eine Arbeit im eigenen Faden. Läuft schon eine, gibt es einen verständlichen Fehler.
/// `arbeit` bekommt Zugriff und Fortschritt und liefert das Ende (Ergebnissatz).
pub fn starten<F, R>(app: &AppHandle, titel: &str, arbeit: F) -> Ergebnis<Anzeige>
where
    F: FnOnce(&ProgrammZugriff, &Melder) -> Ergebnis<R> + Send + 'static,
    R: Into<Abschluss>,
{
    let datei = {
        let programm = app.state::<Programm>();
        let stand = programm.stand();
        let offen = stand.offen()?;
        offen.haushalt.schreibbar()?;
        offen.haushalt.speicherort().to_path_buf()
    };
    let arbeiten = app.state::<Arbeiten>();
    let mut laufend = arbeiten.laufend();
    if laufend.is_some() {
        return Err(Fehler::Ungueltig(
            "Die KI arbeitet schon an etwas. Bitte warten, bis es fertig ist, oder unten rechts „Abbrechen“ wählen.".into(),
        ));
    }
    let abbrechen = Arc::new(AtomicBool::new(false));
    let lage = Arc::new(Mutex::new(Lage {
        stand: Stand {
            titel: titel.into(),
            schritt: "Wird vorbereitet …".into(),
            ..Default::default()
        },
        ..Default::default()
    }));
    *laufend = Some(Laufend {
        abbrechen: abbrechen.clone(),
        lage: lage.clone(),
    });
    drop(laufend);
    let erste = anzeige(&lage.lock().unwrap_or_else(|e| e.into_inner()), false);

    uhr_starten(app, lage.clone(), abbrechen.clone());

    let app2 = app.clone();
    let titel = titel.to_string();
    std::thread::spawn(move || {
        let zugriff = ProgrammZugriff {
            app: app2.clone(),
            datei,
        };
        let melder = Melder {
            app: app2.clone(),
            abbrechen,
            lage: lage.clone(),
        };
        // Auch ein unerwarteter Abbruch des Fadens soll die Anzeige beenden.
        let ergebnis =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| arbeit(&zugriff, &melder)));
        // Ein Lauf nach dem Einlesen, der scheiterte, startet nicht gleich wieder von selbst.
        let gescheitert = !matches!(ergebnis, Ok(Ok(_))) && titel == nach_einlesen::TITEL;
        let abschluss: Abschluss = match ergebnis {
            Ok(Ok(fertig)) => fertig.into(),
            Ok(Err(f)) => Ende {
                titel: titel.clone(),
                text: f.to_string(),
                ton: "achtung".into(),
                rueckfragen: 0,
            }
            .into(),
            Err(_) => Ende {
                titel: titel.clone(),
                text: "Die Arbeit wurde unerwartet beendet. Was schon zugeordnet ist, bleibt."
                    .into(),
                ton: "achtung".into(),
                rueckfragen: 0,
            }
            .into(),
        };
        lage.lock().unwrap_or_else(|e| e.into_inner()).fertig = true;
        *app2.state::<Arbeiten>().laufend() = None;
        let erneut = abschluss.erneut_pruefen && !gescheitert;
        let _ = app2.emit(
            EREIGNIS,
            ArbeitsMeldung {
                laeuft: false,
                anzeige: None,
                ende: Some(abschluss.ende),
                sprung: abschluss.sprung,
            },
        );
        // Schritt 8 · E: Kam während der Arbeit etwas Neues herein, startet jetzt sein Lauf.
        if erneut {
            nach_dem_einlesen(&app2);
        }
    });
    Ok(erste)
}

/// „Abbrechen“: Die Arbeit hört nach dem laufenden Schritt auf. `false`, wenn nichts läuft.
pub fn abbrechen(app: &AppHandle) -> bool {
    let arbeiten = app.state::<Arbeiten>();
    let laufend = arbeiten.laufend();
    let Some(l) = laufend.as_ref() else {
        return false;
    };
    l.abbrechen.store(true, Ordering::SeqCst);
    let meldung = anzeige(&l.lage.lock().unwrap_or_else(|e| e.into_inner()), true);
    let _ = app.emit(
        EREIGNIS,
        ArbeitsMeldung {
            laeuft: true,
            anzeige: Some(meldung),
            ende: None,
            sprung: None,
        },
    );
    true
}

/// Der Stand der laufenden Arbeit (z. B. nachdem die Oberfläche neu geladen wurde).
pub fn stand(app: &AppHandle) -> Option<Anzeige> {
    let arbeiten = app.state::<Arbeiten>();
    let laufend = arbeiten.laufend();
    laufend.as_ref().map(|l| {
        anzeige(
            &l.lage.lock().unwrap_or_else(|e| e.into_inner()),
            l.abbrechen.load(Ordering::SeqCst),
        )
    })
}

// ── Schritt 7 · Review 3: Befehle, die die KI kurz fragen ───────────────────

/// Fortschritt eines Befehls, der die KI fragt (Auswertungs-Frage, Erklären, Eingang …). Er meldet
/// sich erst bei der Statusanzeige, wenn wirklich auf die KI gewartet wird – Befehle ohne Frage an
/// die KI bleiben unsichtbar. Läuft schon eine andere Arbeit (z. B. „Kategorien vergeben“), wartet
/// der Befehl still (die Anzeige gehört der laufenden Arbeit). Am Ende verschwindet die Anzeige; das
/// Ergebnis zeigt die Seite, die gefragt hat.
pub struct Einzelmelder {
    melder: Melder,
    /// `None` = noch nicht gemeldet, `Some(true)` = Anzeige gehört uns, `Some(false)` = still
    /// (eine andere Arbeit hatte die Anzeige). Still heißt nicht für immer: Ist die Anzeige beim
    /// nächsten Stand frei, übernimmt der Befehl sie (Review 4 – z. B. wenn eine neue Frage an den
    /// Assistenten die alte ersetzt und die alte noch kurz die Anzeige hielt).
    angemeldet: std::cell::Cell<Option<bool>>,
}

impl Einzelmelder {
    fn neu(app: &AppHandle) -> Einzelmelder {
        Einzelmelder {
            melder: Melder {
                app: app.clone(),
                abbrechen: Arc::new(AtomicBool::new(false)),
                lage: Arc::new(Mutex::new(Lage::default())),
            },
            angemeldet: std::cell::Cell::new(None),
        }
    }

    fn anmelden(&self) -> bool {
        if self.angemeldet.get() == Some(true) {
            return true;
        }
        let arbeiten = self.melder.app.state::<Arbeiten>();
        let mut laufend = arbeiten.laufend();
        let ja = laufend.is_none();
        if ja {
            *laufend = Some(Laufend {
                abbrechen: self.melder.abbrechen.clone(),
                lage: self.melder.lage.clone(),
            });
            drop(laufend);
            uhr_starten(
                &self.melder.app,
                self.melder.lage.clone(),
                self.melder.abbrechen.clone(),
            );
        }
        self.angemeldet.set(Some(ja));
        ja
    }
}

impl Fortschritt for Einzelmelder {
    fn melden(&self, stand: &Stand) {
        if self.anmelden() {
            self.melder.melden(stand);
        }
    }

    fn abgebrochen(&self) -> bool {
        self.angemeldet.get() == Some(true) && self.melder.abgebrochen()
    }
}

impl Drop for Einzelmelder {
    fn drop(&mut self) {
        if self.angemeldet.get() != Some(true) {
            return;
        }
        self.melder
            .lage
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fertig = true;
        {
            let arbeiten = self.melder.app.state::<Arbeiten>();
            let mut laufend = arbeiten.laufend();
            if laufend
                .as_ref()
                .is_some_and(|l| Arc::ptr_eq(&l.abbrechen, &self.melder.abbrechen))
            {
                *laufend = None;
            }
        }
        let _ = self.melder.app.emit(
            EREIGNIS,
            ArbeitsMeldung {
                laeuft: false,
                anzeige: None,
                ende: None,
                sprung: None,
            },
        );
        // Schritt 8 · E: Wartete ein Lauf nach dem Einlesen auf diesen Befehl, startet er jetzt.
        nach_dem_einlesen(&self.melder.app);
    }
}

/// Führt einen Befehl aus, der die KI fragen kann – ohne den Haushalt während des Wartens zu
/// sperren (`kern::ki::vorabruf`). `lauf` bekommt den Haushalt (nur für kurze Durchgänge) und den
/// heutigen Tag; es kann mehrmals laufen, nur der letzte Durchgang bleibt. Ohne Frage an die KI ist
/// es genau ein Durchgang. Gewartet wird in einem eigenen Faden, nicht im Fenster.
pub async fn mit_ki<T, F>(app: &AppHandle, titel: &'static str, lauf: F) -> Ergebnis<T>
where
    T: Send + 'static,
    F: Fn(&Haushalt, Tag) -> Ergebnis<T> + Send + 'static,
{
    let (datei, heute) = {
        let programm = app.state::<Programm>();
        let stand = programm.stand();
        let offen = stand.offen()?;
        (offen.haushalt.speicherort().to_path_buf(), offen.heute())
    };
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let zugriff = ProgrammZugriff {
            app: app2.clone(),
            datei,
        };
        let melder = Einzelmelder::neu(&app2);
        kern::ki::vorabruf::ausfuehren(&zugriff, &melder, heute, titel, |h| lauf(h, heute))
    })
    .await
    .map_err(|_| Fehler::Ungueltig("Der Befehl wurde unerwartet beendet.".into()))?
}

/// Review 4: Wie [`mit_ki`], aber auch abbrechbar über eine [`Marke`] (Assistent: Eine neue Frage
/// bricht die laufende ab; „Abbrechen“ im Dialog trifft genau diese Frage – auch dann, wenn eine
/// andere Arbeit die Statusanzeige hat).
pub async fn mit_ki_marke<T, F>(
    app: &AppHandle,
    titel: &'static str,
    marke: Marke,
    lauf: F,
) -> Ergebnis<T>
where
    T: Send + 'static,
    F: Fn(&Haushalt, Tag) -> Ergebnis<T> + Send + 'static,
{
    let (datei, heute) = {
        let programm = app.state::<Programm>();
        let stand = programm.stand();
        let offen = stand.offen()?;
        (offen.haushalt.speicherort().to_path_buf(), offen.heute())
    };
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let zugriff = ProgrammZugriff {
            app: app2.clone(),
            datei,
        };
        let melder = Einzelmelder::neu(&app2);
        let f = MitMarke {
            innen: &melder,
            marke: &marke,
        };
        kern::ki::vorabruf::ausfuehren(&zugriff, &f, heute, titel, |h| lauf(h, heute))
    })
    .await
    .map_err(|_| Fehler::Ungueltig("Der Befehl wurde unerwartet beendet.".into()))?
}

/// Wie [`mit_ki`] für eine Arbeit, die selbst in Schritten arbeitet (`Zugriff`), aber ein Ergebnis
/// direkt zurückgibt (ohne Meldung am Ende).
pub async fn in_schritten<T, F>(app: &AppHandle, lauf: F) -> Ergebnis<T>
where
    T: Send + 'static,
    F: FnOnce(&ProgrammZugriff, &Einzelmelder, Tag) -> Ergebnis<T> + Send + 'static,
{
    let (datei, heute) = {
        let programm = app.state::<Programm>();
        let stand = programm.stand();
        let offen = stand.offen()?;
        (offen.haushalt.speicherort().to_path_buf(), offen.heute())
    };
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let zugriff = ProgrammZugriff {
            app: app2.clone(),
            datei,
        };
        let melder = Einzelmelder::neu(&app2);
        lauf(&zugriff, &melder, heute)
    })
    .await
    .map_err(|_| Fehler::Ungueltig("Der Befehl wurde unerwartet beendet.".into()))?
}

/// Zugriff für Fäden des Programms ohne Fenster-Bezug (Ordner, Paperless): Sperre je Schritt.
struct SitzungsZugriff<'a> {
    programm: &'a Programm,
    datei: PathBuf,
}

impl Zugriff for SitzungsZugriff<'_> {
    fn mit<T>(&self, schritt: impl FnOnce(&Haushalt) -> Ergebnis<T>) -> Ergebnis<T> {
        let stand = self.programm.stand();
        match stand
            .offen
            .as_ref()
            .filter(|o| o.haushalt.speicherort() == self.datei)
        {
            Some(o) => schritt(&o.haushalt),
            None => Err(Fehler::Ungueltig(
                "Der Haushalt wurde inzwischen gesperrt oder gewechselt.".into(),
            )),
        }
    }
}

/// Wie [`mit_ki`] für die Hintergrund-Fäden (Ordner beobachten, Paperless abholen): Fragt das
/// Ablegen die KI, wird ohne Sperre gewartet. Ohne offenen Haushalt: `None`. Keine Statusanzeige
/// (der Mensch hat nichts angestoßen); das Ergebnis steht danach im Eingang.
pub fn im_hintergrund<T>(
    programm: &Programm,
    titel: &str,
    lauf: impl Fn(&Haushalt, Tag) -> Ergebnis<T>,
) -> Ergebnis<Option<T>> {
    let (datei, heute) = {
        let stand = programm.stand();
        let Some(offen) = stand.offen.as_ref() else {
            return Ok(None);
        };
        (offen.haushalt.speicherort().to_path_buf(), offen.heute())
    };
    let zugriff = SitzungsZugriff { programm, datei };
    kern::ki::vorabruf::ausfuehren(&zugriff, &kern::hintergrund::Still, heute, titel, |h| {
        lauf(h, heute)
    })
    .map(Some)
}

// ── Schritt 8 · E: die KI arbeitet nach dem Einlesen selbstständig ─────────

/// Nach jedem Einlesen (Eingang, Spalten zuordnen, Ordner, Paperless, Antwort auf eine Aufgabe) und
/// wenn eine Arbeit endet: Der Kern sagt, ob ein Lauf starten soll (`kern::ki::nach_einlesen`).
/// Bei „automatisch“ (oder nach „Jetzt einordnen“) startet er hier als Arbeit im Hintergrund – mit
/// Statusanzeige, Abbrechen und Meldung am Ende. Bei „nur fragen“ steht die Aufgabe schon in
/// „Zu erledigen“. Läuft gerade eine andere Arbeit, wartet der Lauf, bis sie endet. Fehler werden
/// still übergangen: Das Einlesen selbst ist dann schon gelungen.
pub fn nach_dem_einlesen(app: &AppHandle) {
    let heute = {
        let Some(programm) = app.try_state::<Programm>() else {
            return;
        };
        let stand = programm.stand();
        let Some(offen) = stand.offen.as_ref() else {
            return;
        };
        let heute = offen.heute();
        match nach_einlesen::pruefen(&offen.haushalt, heute) {
            Ok(nach_einlesen::Pruefung::Starten) => heute,
            _ => return,
        }
    };
    if app
        .try_state::<Arbeiten>()
        .is_some_and(|a| a.laufend().is_some())
    {
        return;
    }
    let _ = starten(app, nach_einlesen::TITEL, move |zugriff, melder| {
        let lauf = nach_einlesen::ausfuehren(zugriff, melder, heute)?;
        Ok(Abschluss {
            ende: lauf.ende,
            sprung: lauf.sprung,
            erneut_pruefen: lauf.fehler.is_none(),
        })
    });
}
