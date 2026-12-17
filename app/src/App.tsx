import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from './api';
import { datenGeaendert, useAnsicht } from './ansicht';
import { gruppeVon, HILFE, seiteAusAdresse, teilKennung, titelVon, unterseiteVon, type Seite, type Unterseite } from './bereiche';
import { springen, SPRUNG_EREIGNIS, type SprungZiel } from './springen';
import { TEIL_EREIGNIS, useTeilAusAdresse } from './unterseite';
import { Darstellung } from './einstellungen/Darstellung';
import { Dialog } from './teile/Dialog';
import { Kopfleiste } from './teile/Kopfleiste';
import { SeitenBereich } from './teile/Laden';
import { Meldungen } from './teile/Meldungen';
import { KiStatus } from './teile/KiStatus';
import { VorschlagHost } from './vorschlaege/VorschlagHost';
import { FormularHost as AssistentFormular } from './assistent/FormularHost';
import { ASSISTENT_OEFFNEN } from './assistent/zustand';
import { UpdateBeimStart } from './update/UpdateBeimStart';
import { Entsperren } from './seiten/Entsperren';
import { Eingang } from './seiten/Eingang';
import { Einstellungen } from './seiten/Einstellungen';
import { Geld } from './seiten/Geld';
import { Besitz } from './seiten/Besitz';
import { Ki } from './seiten/Ki';
import { Plan } from './seiten/Plan';
import { Vertraege } from './seiten/Vertraege';
import { Suche } from './teile/Suche';
import { Hilfe } from './seiten/Hilfe';
import { Steuern } from './seiten/Steuern';
import { Start } from './seiten/Start';
import { Auswertungen } from './seiten/Auswertungen';
import { Ablage } from './teile/Ablage';
import { Hinweisfenster } from './teile/Hinweisfenster';
import { NEU_EREIGNIS, NeuDialog } from './teile/NeuDialog';
import { OberflaecheBereit, useOberflaeche } from './teile/Oberflaeche';
import { Seitenleiste } from './teile/Seitenleiste';
import type { Zustand } from './vertrag';

/** Oberste Ebene: fragt den Kern nach dem Zustand und zeigt Entsperren oder das Programm. */
/** Tippt der Mensch gerade in ein Feld? Dann gehören Zeichen wie „/“ dem Feld. */
function schreibtGerade(ziel: EventTarget | null): boolean {
  if (!(ziel instanceof HTMLElement)) return false;
  return ziel.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(ziel.tagName);
}

export function App() {
  const [zustand, setZustand] = useState<Zustand | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);

  const zustandHolen = useCallback(() => {
    aufrufen('zustand')
      .then((antwort) => {
        setZustand(antwort);
        setFehler(null);
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  }, []);

  useEffect(zustandHolen, [zustandHolen]);

  // Hat ein anderer PC die Sperre übernommen, schließt der Kern den Haushalt und meldet das hier.
  const [meldung, setMeldung] = useState<string | null>(null);
  useEffect(() => {
    if (!imProgramm) return;
    let abmelden: (() => void) | undefined;
    let beendet = false;
    let abmeldenPaperless: (() => void) | undefined;
    let abmeldenOrdner: (() => void) | undefined;
    let abmeldenMarktzinsen: (() => void) | undefined;
    void import('@tauri-apps/api/event').then(({ listen }) => {
      void listen<string>('haushalt-geschlossen', (ereignis) => {
        setMeldung(ereignis.payload);
        zustandHolen();
      }).then((weg) => {
        if (beendet) weg();
        else abmelden = weg;
      });
      // Paperless hat im Hintergrund Dokumente abgeholt: alle Ansichten (Start, Eingang …) neu laden.
      void listen('paperless-abgeholt', () => datenGeaendert()).then((weg) => {
        if (beendet) weg();
        else abmeldenPaperless = weg;
      });
      // Ebenso, wenn aus dem beobachteten Ordner etwas in den Eingang kam.
      void listen('ordner-abgeholt', () => datenGeaendert()).then((weg) => {
        if (beendet) weg();
        else abmeldenOrdner = weg;
      });
      // Schritt 9 · K: Marktzinsen der Bundesbank wurden im Hintergrund abgerufen.
      void listen('marktzinsen-abgerufen', () => datenGeaendert()).then((weg) => {
        if (beendet) weg();
        else abmeldenMarktzinsen = weg;
      });
    });
    return () => {
      beendet = true;
      abmelden?.();
      abmeldenPaperless?.();
      abmeldenOrdner?.();
      abmeldenMarktzinsen?.();
    };
  }, [zustandHolen]);

  const sperren = useCallback(() => {
    aufrufen('sperren')
      .then(setZustand)
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  }, []);

  if (fehler && !zustand) {
    return (
      <main className="buehne">
        <section className="karte tuer">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
          <button type="button" className="knopf" onClick={zustandHolen}>
            Noch einmal versuchen
          </button>
        </section>
      </main>
    );
  }

  if (!zustand) {
    return <main className="buehne" aria-busy="true" />;
  }

  if (!zustand.offen) {
    // Der Schlüssel sorgt dafür, dass nach dem Sperren alle Felder leer sind.
    return (
      <Entsperren
        key={String(zustand.datei_vorhanden)}
        zustand={zustand}
        schliessgrund={meldung}
        onZustand={(neu) => {
          setMeldung(null);
          setZustand(neu);
        }}
      />
    );
  }

  return (
    // Schritt 10 · A: ausgeblendete Hinweise und Module für alle Seiten.
    <OberflaecheBereit>
      <Programm zustand={zustand} onSperren={sperren} onZustandNeu={zustandHolen} />
    </OberflaecheBereit>
  );
}

interface ProgrammEigenschaften {
  zustand: Zustand;
  onSperren: () => void;
  onZustandNeu: () => void;
}

/** Sperrt von selbst, wenn so viele Minuten lang weder Maus noch Tastatur benutzt wurden. */
function useAutomatischSperren(minuten: number, onSperren: () => void) {
  useEffect(() => {
    if (!(minuten > 0)) return;
    let uhr = window.setTimeout(onSperren, minuten * 60_000);
    const neuStarten = () => {
      window.clearTimeout(uhr);
      uhr = window.setTimeout(onSperren, minuten * 60_000);
    };
    const ereignisse = ['mousemove', 'mousedown', 'keydown', 'wheel', 'touchstart'] as const;
    ereignisse.forEach((name) => window.addEventListener(name, neuStarten, { passive: true }));
    return () => {
      window.clearTimeout(uhr);
      ereignisse.forEach((name) => window.removeEventListener(name, neuStarten));
    };
  }, [minuten, onSperren]);
}

/** Schmales Fenster: Seitenleiste liegt über der Seite statt daneben. */
const SCHMAL = '(max-width: 999px)';

function useSchmal(): boolean {
  const [schmal, setSchmal] = useState(() => window.matchMedia(SCHMAL).matches);
  useEffect(() => {
    const abfrage = window.matchMedia(SCHMAL);
    const neu = () => setSchmal(abfrage.matches);
    abfrage.addEventListener('change', neu);
    return () => abfrage.removeEventListener('change', neu);
  }, []);
  return schmal;
}

const LEISTE_ZU = 'hhb-leiste-zu';

/** Programmrahmen: Kopfleiste oben, Seitenleiste links, darunter die gewählte Seite. */
function Programm({ zustand, onSperren, onZustandNeu }: ProgrammEigenschaften) {
  const [seite, setSeite] = useState<Seite>(seiteAusAdresse);
  const teil = useTeilAusAdresse();
  const [gewaehltesKonto, setGewaehltesKonto] = useState<number | null>(null);
  const [fenster, setFenster] = useState<{ titel: string; text: string } | null>(null);
  const [darstellungOffen, setDarstellungOffen] = useState(false);
  const start = useAnsicht('start_ansicht');

  useAutomatischSperren(zustand.sperren_nach_minuten, onSperren);

  // Breites Fenster: Leiste da, außer man hat sie eingeklappt (gemerkt). Schmal: nur auf ☰.
  const schmal = useSchmal();
  const [leisteZu, setLeisteZu] = useState(() => {
    try {
      return window.localStorage.getItem(LEISTE_ZU) === '1';
    } catch {
      return false;
    }
  });
  const [leisteUeber, setLeisteUeber] = useState(false);
  const leisteOffen = schmal ? leisteUeber : !leisteZu;
  const leisteUmschalten = () => {
    if (schmal) {
      setLeisteUeber((o) => !o);
      return;
    }
    const neu = !leisteZu;
    setLeisteZu(neu);
    try {
      window.localStorage.setItem(LEISTE_ZU, neu ? '1' : '0');
    } catch {
      // nur bis zum nächsten Start
    }
  };

  const [sucheOffen, setSucheOffen] = useState(false);
  // Steht der Fokus auf nichts Bedienbarem (Strg K von der Seite aus, „Ansehen →“ einer
  // Meldung), gilt der Knopf „Suchen oder fragen“ als Auslöser – nach Esc steht der Fokus wieder dort.
  const sucheZeigen = useCallback(() => {
    const jetzt = document.activeElement;
    const frei =
      !(jetzt instanceof HTMLElement) || jetzt === document.body || jetzt.tabIndex < 0 || jetzt.closest('[data-meldung-art]') !== null;
    if (frei && !document.querySelector('dialog[open]')) {
      document.querySelector<HTMLElement>('.kopfleiste__suche')?.focus({ preventScroll: true });
    }
    setSucheOffen(true);
  }, []);
  // „+ Neu“: zu (false), Auswahl (null) oder gleich ein Formular („konto“ …).
  const [neuOffen, setNeuOffen] = useState<false | string | null>(false);
  useEffect(() => {
    const oeffnen = (ereignis: Event) => setNeuOffen((ereignis as CustomEvent<string | null>).detail ?? null);
    window.addEventListener(NEU_EREIGNIS, oeffnen);
    return () => window.removeEventListener(NEU_EREIGNIS, oeffnen);
  }, []);

  // Schritt 8 · A: „Ansehen →“ in der Meldung des Assistenten öffnet „Suchen oder fragen“ wieder.
  useEffect(() => {
    window.addEventListener(ASSISTENT_OEFFNEN, sucheZeigen);
    return () => window.removeEventListener(ASSISTENT_OEFFNEN, sucheZeigen);
  }, [sucheZeigen]);

  // Strg K und „/“ öffnen die Leiste „Suchen oder fragen“ von überall, Strg N „+ Neu“; Esc schließt die übergelagerte Leiste.
  useEffect(() => {
    const beiTaste = (ereignis: KeyboardEvent) => {
      const strg = ereignis.ctrlKey || ereignis.metaKey;
      if (strg && ereignis.key.toLowerCase() === 'k') {
        ereignis.preventDefault();
        sucheZeigen();
      }
      // Schritt 10 · B2b: „/“ öffnet die Leiste ebenfalls – außer beim Schreiben in einem Feld
      // oder wenn schon ein Fenster offen ist (dort ist „/“ ein Zeichen wie jedes andere).
      if (ereignis.key === '/' && !strg && !ereignis.altKey && !schreibtGerade(ereignis.target) && !document.querySelector('dialog[open]')) {
        ereignis.preventDefault();
        sucheZeigen();
      }
      // Strg N öffnet „+ Neu“ (im Programmfenster frei; ein Browser behält Strg N für sich).
      if (strg && !ereignis.shiftKey && !ereignis.altKey && ereignis.key.toLowerCase() === 'n') {
        ereignis.preventDefault();
        if (!document.querySelector('dialog[open]')) setNeuOffen(null);
      }
      if (ereignis.key === 'Escape' && leisteUeber && !document.querySelector('dialog[open]')) setLeisteUeber(false);
    };
    window.addEventListener('keydown', beiTaste);
    return () => window.removeEventListener('keydown', beiTaste);
  }, [sucheZeigen, leisteUeber]);

  // Sprünge („→“ und Seitenleiste): Seite wechseln, Teil und Id über die Adresse weitergeben.
  // `sprung` baut die Zielseite neu auf, damit sie Teil und Id frisch aus der Adresse liest.
  const [sprung, setSprung] = useState(0);
  useEffect(() => {
    const beiSprung = (ereignis: Event) => {
      const { seite: ziel, reiter, id, abschnitt } = (ereignis as CustomEvent<SprungZiel>).detail;
      const adresse = new URLSearchParams(window.location.search);
      adresse.set('seite', ziel);
      if (abschnitt) adresse.set('abschnitt', abschnitt);
      else adresse.delete('abschnitt');
      if (reiter) adresse.set('reiter', reiter);
      else adresse.delete('reiter');
      if (id !== null) adresse.set('id', String(id));
      else adresse.delete('id');
      if (ziel === 'geld' && id !== null && (reiter === null || reiter === 'konten')) {
        adresse.set('reiter', 'konten');
        adresse.delete('id');
        setGewaehltesKonto(id);
      } else {
        setGewaehltesKonto(null);
      }
      window.history.replaceState(null, '', `?${adresse.toString()}`);
      window.dispatchEvent(new Event(TEIL_EREIGNIS));
      setSeite(ziel as Seite);
      setSprung((n) => n + 1);
      setLeisteUeber(false);
      window.scrollTo({ top: 0 });
    };
    window.addEventListener(SPRUNG_EREIGNIS, beiSprung);
    return () => window.removeEventListener(SPRUNG_EREIGNIS, beiSprung);
  }, []);

  // Schritt 7 · B: „Erneut laden“ baut die Seite neu auf und holt alle Ansichten neu.
  const [neuGeladen, setNeuGeladen] = useState(0);
  const erneutLaden = useCallback(() => {
    setNeuGeladen((n) => n + 1);
    datenGeaendert();
  }, []);
  const k = `${sprung}-${neuGeladen}`;

  const zuUnterseite = (ziel: Unterseite) =>
    springen({ seite: ziel.seite, reiter: ziel.teil ? teilKennung(ziel.teil) : null, id: null });

  const zuKonto = (kontoId: number) => springen({ seite: 'geld', reiter: 'konten', id: kontoId });

  const unter = unterseiteVon(seite, teil);
  const gruppe = gruppeVon(seite, teil);
  const ueberschrift = unter?.titel ?? titelVon(seite);
  const gruppenname = gruppe && !gruppe.immerOffen ? gruppe.titel : null;
  // Schritt 10 · A: Gehört die Seite zu einem ausgeblendeten Modul (Sprung, altes Lesezeichen),
  // steht statt der Seite, wo sie sich wieder einblenden lässt.
  const oberflaeche = useOberflaeche();
  const ausgeblendet = unter !== null && oberflaeche.unterseiteAus(unter);

  return (
    <div className={`rahmen${leisteOffen && !schmal ? '' : ' rahmen--ohne-leiste'}`}>
      <Kopfleiste
        zustand={zustand}
        datenstand={start.daten?.datenstand ?? null}
        vorlaeufig={start.daten?.vorlaeufig}
        leisteOffen={leisteOffen}
        onLeiste={leisteUmschalten}
        onSuche={sucheZeigen}
        onNeu={() => setNeuOffen(null)}
        onDarstellung={() => setDarstellungOffen(true)}
        onHilfe={() => zuUnterseite(HILFE)}
        onSperren={onSperren}
      />

      {leisteOffen && (
        <Seitenleiste
          zustand={zustand}
          seite={seite}
          teil={teil}
          onUnterseite={zuUnterseite}
          ueberlagert={schmal}
          onSchliessen={() => setLeisteUeber(false)}
        />
      )}

      <Ablage>
        <main className="inhalt">
          <header className="kopf">
            <div className="kopf__titel">
              {gruppenname && <div className="kopf__gruppe">{gruppenname}</div>}
              <h1>{ueberschrift}</h1>
              {seite === 'start' && start.daten && <div className="kopf__unter">{start.daten.datum}</div>}
            </div>
          </header>

          {/* Schritt 7 · B: Laden und Fehler für jede Seite gleich (Lädt …, Erneut laden). */}
          <SeitenBereich schluessel={`${seite}|${teil ?? ''}|${k}`} onErneut={erneutLaden}>
            {/* Start: Ohne Daten bleibt der Bereich leer – „Lädt …“ bzw. der Fehler kommen vom Seitenbereich. */}
            {ausgeblendet && (
              <section className="karte modul-aus" data-modul-ausgeblendet>
                <p className="karte__leer">
                  „{ueberschrift}“ ist ausgeblendet. Die Daten sind noch da.
                </p>
                <div className="modul-aus__knoepfe">
                  <button
                    type="button"
                    className="knopf knopf--text knopf--weiter"
                    onClick={() => springen({ seite: 'einstellungen', reiter: 'haushalt', id: null, abschnitt: 'module' })}
                  >
                    Module einblenden →
                  </button>
                </div>
              </section>
            )}
            {!ausgeblendet && seite === 'start' && start.daten && <Start key={k} ansicht={start.daten} onKonto={zuKonto} />}
            {!ausgeblendet && seite === 'eingang' && <Eingang key={k} />}
            {!ausgeblendet && seite === 'auswertungen' && <Auswertungen key={k} />}
            {!ausgeblendet && seite === 'geld' && <Geld key={k} gewaehltesKonto={gewaehltesKonto} onKontoWahl={setGewaehltesKonto} />}
            {!ausgeblendet && seite === 'plan' && <Plan key={k} />}
            {!ausgeblendet && seite === 'vertraege' && <Vertraege key={k} />}
            {!ausgeblendet && seite === 'besitz' && <Besitz key={k} />}
            {!ausgeblendet && seite === 'steuern' && <Steuern key={k} />}
            {!ausgeblendet && seite === 'ki' && <Ki key={k} />}
            {!ausgeblendet && seite === 'einstellungen' && <Einstellungen key={k} onGeaendert={onZustandNeu} />}
            {!ausgeblendet && seite === 'hilfe' && <Hilfe key={k} />}
          </SeitenBereich>
        </main>
      </Ablage>

      {neuOffen !== false && <NeuDialog start={neuOffen} onSchliessen={() => setNeuOffen(false)} />}
      {sucheOffen && <Suche onSchliessen={() => setSucheOffen(false)} />}
      {darstellungOffen && (
        <Dialog titel="Darstellung auf diesem PC" breite="schmal" onSchliessen={() => setDarstellungOffen(false)} merkmale={{ 'data-darstellung-dialog': '' }}>
          <Darstellung />
        </Dialog>
      )}
      {fenster && <Hinweisfenster titel={fenster.titel} text={fenster.text} onSchliessen={() => setFenster(null)} />}
      <VorschlagHost />
      {/* Schritt 8 · A: vom Assistenten vorausgefüllte Formulare (Vertrag, Planposten, Ziel, Kauf, Regel) */}
      <AssistentFormular />
      {/* Schritt 7 · K: Statusanzeige der KI und Dialog „Rückfragen der KI“ */}
      <KiStatus />
      <Meldungen />
      {/* Schritt 8 · R: einmal nach dem Öffnen nach Updates suchen (abschaltbar) */}
      <UpdateBeimStart />
    </div>
  );
}
