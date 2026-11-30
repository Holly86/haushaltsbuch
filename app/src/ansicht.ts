import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from './api';
import type { Befehle } from './vertrag';

/** Befehle, die ohne Angaben eine fertige Ansicht liefern. */
export type AnsichtBefehl = {
  [K in keyof Befehle]: Befehle[K]['args'] extends undefined ? K : never;
}[keyof Befehle];

const GEAENDERT = 'hhb-daten-geaendert';

/**
 * Nach jeder Änderung an Daten aufrufen (Import, Buchung, Kategorie …).
 * Alle offenen Ansichten holen sich dann ihre Daten neu, damit überall dieselbe Zahl steht.
 */
export function datenGeaendert(): void {
  window.dispatchEvent(new Event(GEAENDERT));
}

export interface Geladen<T> {
  daten: T | null;
  /** Lesbarer Fehlertext oder null. */
  fehler: string | null;
  setzen: (daten: T) => void;
}

/** Holt eine Ansicht aus dem Kern und merkt sie sich, solange die Seite offen ist. */
export function useAnsicht<K extends AnsichtBefehl>(befehl: K): Geladen<Befehle[K]['antwort']> {
  const [daten, setDaten] = useState<Befehle[K]['antwort'] | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);

  useEffect(() => {
    let aktuell = true;
    const laden = () => {
      aufrufen(befehl)
        .then((antwort) => {
          if (aktuell) {
            setDaten(antwort);
            setFehler(null);
          }
        })
        .catch((grund: unknown) => {
          if (aktuell) {
            setFehler(fehlertext(grund));
          }
        });
    };
    laden();
    window.addEventListener(GEAENDERT, laden);
    return () => {
      aktuell = false;
      window.removeEventListener(GEAENDERT, laden);
    };
  }, [befehl]);

  return { daten, fehler, setzen: setDaten };
}
