import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from './api';
import { datenGeaendert, useAnsicht } from './ansicht';
import { seiteAusAdresse, titelVon, type Seite } from './bereiche';
import { SPRUNG_EREIGNIS, type SprungZiel } from './springen';
import { Entsperren } from './seiten/Entsperren';
import { Eingang } from './seiten/Eingang';
import { Einstellungen } from './seiten/Einstellungen';
import { Geld } from './seiten/Geld';
import { Besitz } from './seiten/Besitz';
import { Ki } from './seiten/Ki';
import { Plan } from './seiten/Plan';
import { Vertraege } from './seiten/Vertraege';
import { Suche } from './teile/Suche';
import { Platzhalter } from './seiten/Platzhalter';
import { Steuern } from './seiten/Steuern';
import { Start } from './seiten/Start';
import { Ablage } from './teile/Ablage';
import { Hinweisfenster } from './teile/Hinweisfenster';
import { NeuDialog } from './teile/NeuDialog';
import { Seitenleiste } from './teile/Seitenleiste';
import type { Zustand } from './vertrag';

/** Oberste Ebene: fragt den Kern nach dem Zustand und zeigt Entsperren oder das Programm. */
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
    });
    return () => {
      beendet = true;
      abmelden?.();
      abmeldenPaperless?.();
      abmeldenOrdner?.();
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

  return <Programm zustand={zustand} onSperren={sperren} onZustandNeu={zustandHolen} />;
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

/** Programmrahmen: Seitenleiste, Kopfzeile und die gewählte Seite. */
function Programm({ zustand, onSperren, onZustandNeu }: ProgrammEigenschaften) {
  const [seite, setSeite] = useState<Seite>(seiteAusAdresse);
  const [gewaehltesKonto, setGewaehltesKonto] = useState<number | null>(null);
  const [fenster, setFenster] = useState<{ titel: string; text: string } | null>(null);
  const start = useAnsicht('start_ansicht');

  useAutomatischSperren(zustand.sperren_nach_minuten, onSperren);

  const [sucheOffen, setSucheOffen] = useState(false);
  const sucheZeigen = useCallback(() => setSucheOffen(true), []);
  const [neuOffen, setNeuOffen] = useState(false);
  const neuZeigen = () => setNeuOffen(true);

  // Strg K öffnet die Suche von überall.
  useEffect(() => {
    const beiTaste = (ereignis: KeyboardEvent) => {
      if ((ereignis.ctrlKey || ereignis.metaKey) && ereignis.key.toLowerCase() === 'k') {
        ereignis.preventDefault();
        sucheZeigen();
      }
    };
    window.addEventListener('keydown', beiTaste);
    return () => window.removeEventListener('keydown', beiTaste);
  }, [sucheZeigen]);

  // Sprünge aus anderen Teilen („→“): Seite wechseln, Reiter und Id über die Adresse weitergeben.
  // `sprung` baut die Zielseite neu auf, damit sie Reiter und Id frisch aus der Adresse liest.
  const [sprung, setSprung] = useState(0);
  useEffect(() => {
    const beiSprung = (ereignis: Event) => {
      const { seite: ziel, reiter, id } = (ereignis as CustomEvent<SprungZiel>).detail;
      if (ziel === 'geld' && id !== null && (reiter === null || reiter === 'konten')) {
        setGewaehltesKonto(id);
        setSeite('geld');
        setSprung((n) => n + 1);
        return;
      }
      const adresse = new URLSearchParams(window.location.search);
      adresse.set('seite', ziel);
      if (reiter) adresse.set('reiter', reiter);
      else adresse.delete('reiter');
      if (id !== null) adresse.set('id', String(id));
      else adresse.delete('id');
      window.history.replaceState(null, '', `?${adresse.toString()}`);
      setGewaehltesKonto(null);
      setSeite(ziel as Seite);
      setSprung((n) => n + 1);
    };
    window.addEventListener(SPRUNG_EREIGNIS, beiSprung);
    return () => window.removeEventListener(SPRUNG_EREIGNIS, beiSprung);
  }, []);

  const wechseln = (ziel: Seite) => {
    setGewaehltesKonto(null);
    setSeite(ziel);
  };

  const zuKonto = (kontoId: number) => {
    setGewaehltesKonto(kontoId);
    setSeite('geld');
  };

  return (
    <div className="rahmen">
      <Seitenleiste zustand={zustand} seite={seite} onSeite={wechseln} onSperren={onSperren} />

      <Ablage>
        <main className="inhalt">
          {zustand.beispiel && (
            <div className="banner hinweis--info" role="status">
              <strong>Beispielhaushalt – erfundene Daten</strong>
              <span>Ihre echten Daten bleiben davon getrennt.</span>
            </div>
          )}
          {zustand.nur_lesen && (
            <div className="banner hinweis--achtung" role="status">
              <strong>Nur zum Ansehen geöffnet</strong>
              <span>Ändern geht erst, wenn die Datei woanders geschlossen ist.</span>
            </div>
          )}

          <header className="kopf">
            <div className="kopf__titel">
              <h1>{titelVon(seite)}</h1>
              {seite === 'start' && start.daten && <div className="kopf__unter">{start.daten.datum}</div>}
            </div>
            {start.daten && (
              <span className="datenstand" title="Datenstand">
                <span className="nur-vorlesen">Datenstand: </span>
                {start.daten.datenstand}
              </span>
            )}
            <button type="button" className="knopf" onClick={sucheZeigen}>
              Suchen · Strg K
            </button>
            <button type="button" className="knopf knopf--dunkel" onClick={neuZeigen}>
              + Neu
            </button>
          </header>

          {seite === 'start' &&
            (start.daten ? (
              <Start ansicht={start.daten} onKonto={zuKonto} />
            ) : (
              start.fehler && (
                <div className="hinweis hinweis--fehler" role="alert">
                  {start.fehler}
                </div>
              )
            ))}
          {seite === 'eingang' && <Eingang key={sprung} />}
          {seite === 'geld' && <Geld key={sprung} gewaehltesKonto={gewaehltesKonto} onKontoWahl={setGewaehltesKonto} />}
          {seite === 'plan' && <Plan key={sprung} />}
          {seite === 'vertraege' && <Vertraege key={sprung} />}
          {seite === 'besitz' && <Besitz key={sprung} />}
          {seite === 'steuern' && <Steuern key={sprung} />}
          {seite === 'ki' && <Ki key={sprung} />}
          {seite === 'einstellungen' && <Einstellungen key={sprung} onGeaendert={onZustandNeu} />}
          {!['start', 'eingang', 'geld', 'plan', 'vertraege', 'besitz', 'steuern', 'ki', 'einstellungen'].includes(seite) && (
            <Platzhalter titel={titelVon(seite)} />
          )}
        </main>
      </Ablage>

      {neuOffen && <NeuDialog onSchliessen={() => setNeuOffen(false)} />}
      {sucheOffen && <Suche onSchliessen={() => setSucheOffen(false)} />}
      {fenster && <Hinweisfenster titel={fenster.titel} text={fenster.text} onSchliessen={() => setFenster(null)} />}
    </div>
  );
}
