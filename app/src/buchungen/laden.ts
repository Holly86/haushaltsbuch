// Laden mit Angaben (z. B. Filter, Id). Wie useAnsicht aus ansicht.ts, nur mit Argumenten.
import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useLadeStand } from '../ansicht';
import type { Befehle } from '../vertrag';

/** Name des Ereignisses, das `datenGeaendert()` aus ansicht.ts auslöst. */
const GEAENDERT = 'hhb-daten-geaendert';

export interface GeladenMit<T> {
  daten: T | null;
  fehler: string | null;
  setzen: (daten: T) => void;
}

/**
 * Holt `befehl` mit `args` (null = nichts laden) und lädt neu, wenn sich Daten geändert haben.
 * `seite`: Das ist der Inhalt der Seite – Warten und Ladefehler zeigt der Seitenbereich („Lädt …“,
 * Fehler mit „Erneut laden“, Review 3). Dialoge lassen es aus und zeigen ihren Fehler selbst.
 */
export function useLaden<K extends keyof Befehle>(
  befehl: K,
  args: Befehle[K]['args'] | null,
  seite = false,
): GeladenMit<Befehle[K]['antwort']> {
  const [daten, setDaten] = useState<Befehle[K]['antwort'] | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const schluessel = args === null ? null : JSON.stringify(args ?? {});

  useEffect(() => {
    if (schluessel === null) {
      setDaten(null);
      return;
    }
    let aktuell = true;
    const angaben = JSON.parse(schluessel) as Befehle[K]['args'];
    const laden = () => {
      aufrufen(befehl, angaben)
        .then((antwort) => {
          if (aktuell) {
            setDaten(antwort);
            setFehler(null);
          }
        })
        .catch((grund: unknown) => {
          if (aktuell) setFehler(fehlertext(grund));
        });
    };
    laden();
    window.addEventListener(GEAENDERT, laden);
    return () => {
      aktuell = false;
      window.removeEventListener(GEAENDERT, laden);
    };
  }, [befehl, schluessel]);

  useLadeStand(befehl, daten !== null, fehler, seite && schluessel !== null);
  const setzen = useCallback((neu: Befehle[K]['antwort']) => setDaten(neu), []);
  return { daten, fehler, setzen };
}
