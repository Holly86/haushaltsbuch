import { createContext, useCallback, useContext, useEffect, useRef, useState } from 'react';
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
  /** Schritt 7 · B: true, solange eine Antwort aussteht (auch beim Neuladen mit alten Daten). */
  laedt: boolean;
  /** Schritt 7 · B: holt die Ansicht neu (z. B. „Erneut laden“). */
  neuLaden: () => void;
}

/** Schritt 7 · B: Stand einer Ansicht, wie ihn der Seitenbereich für „Lädt …“ und Fehler braucht. */
export interface AnsichtStand {
  /** Noch keine Antwort und kein Fehler: Die Seite wartet auf Inhalt. */
  wartet: boolean;
  /** Laden gescheitert und nichts zum Zeigen da. */
  fehler: string | null;
}

/** Schritt 7 · B: Der Seitenbereich (teile/Laden.tsx) sammelt hier, worauf seine Ansichten warten. */
export interface AnsichtRegister {
  melden: (kennung: symbol, stand: AnsichtStand | null) => void;
}

export const AnsichtRegisterKontext = createContext<AnsichtRegister | null>(null);

/** Holt eine Ansicht aus dem Kern und merkt sie sich, solange die Seite offen ist. */
export function useAnsicht<K extends AnsichtBefehl>(befehl: K): Geladen<Befehle[K]['antwort']> {
  const [daten, setDaten] = useState<Befehle[K]['antwort'] | null>(null);
  const [geladen, setGeladen] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laedt, setLaedt] = useState(true);
  const neuRef = useRef<() => void>(() => undefined);

  useEffect(() => {
    let aktuell = true;
    let offen = 0;
    const laden = () => {
      offen += 1;
      setLaedt(true);
      aufrufen(befehl)
        .then((antwort) => {
          if (aktuell) {
            setDaten(antwort);
            setGeladen(true);
            setFehler(null);
          }
        })
        .catch((grund: unknown) => {
          if (aktuell) {
            setFehler(fehlertext(grund));
          }
        })
        .finally(() => {
          offen -= 1;
          if (aktuell && offen === 0) setLaedt(false);
        });
    };
    neuRef.current = laden;
    laden();
    window.addEventListener(GEAENDERT, laden);
    return () => {
      aktuell = false;
      window.removeEventListener(GEAENDERT, laden);
    };
  }, [befehl]);

  // Dem Seitenbereich sagen, ob diese Ansicht noch auf Inhalt wartet oder gescheitert ist.
  const register = useContext(AnsichtRegisterKontext);
  const [kennung] = useState(() => Symbol(befehl));
  useEffect(() => {
    if (!register) return;
    register.melden(kennung, {
      wartet: !geladen && fehler === null,
      fehler: geladen ? null : fehler,
    });
  }, [register, kennung, geladen, fehler]);
  useEffect(() => {
    if (!register) return;
    return () => register.melden(kennung, null);
  }, [register, kennung]);

  const setzen = useCallback((neu: Befehle[K]['antwort']) => {
    setDaten(neu);
    setGeladen(true);
    setFehler(null);
  }, []);
  const neuLaden = useCallback(() => neuRef.current(), []);

  return { daten, fehler, setzen, laedt, neuLaden };
}

/**
 * Review 3: Für Seiten, die mit Angaben oder eigenem Code laden (`useLaden`, `useGeladen`, Monatsabschluss):
 * meldet dem Seitenbereich, ob die Seite noch auf Inhalt wartet oder das Laden gescheitert ist. Dann zeigt
 * der Seitenbereich „Lädt …“ bzw. den Fehler mit „Erneut laden“ – wie bei `useAnsicht`. Anders als dort
 * zählt ein Fehler auch, wenn noch ältere Daten zu sehen sind (z. B. ein anderer Monat scheiterte): Die Seite
 * zeigt den Ladefehler nicht selbst, der Seitenbereich zeigt ihn einmal, mit „Erneut laden“.
 */
export function useLadeStand(name: string, geladen: boolean, fehler: string | null, aktiv = true): void {
  const register = useContext(AnsichtRegisterKontext);
  const [kennung] = useState(() => Symbol(name));
  useEffect(() => {
    if (!register) return;
    register.melden(kennung, aktiv ? { wartet: !geladen && fehler === null, fehler } : null);
  }, [register, kennung, geladen, fehler, aktiv]);
  useEffect(() => {
    if (!register) return;
    return () => register.melden(kennung, null);
  }, [register, kennung]);
}
