import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from './api';
import type { Befehle } from './vertrag';

/** Befehle, die ohne Angaben eine fertige Ansicht liefern. */
type AnsichtBefehl = 'start_ansicht' | 'konten_ansicht' | 'sicherung_ansicht';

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
    return () => {
      aktuell = false;
    };
  }, [befehl]);

  return { daten, fehler, setzen: setDaten };
}
