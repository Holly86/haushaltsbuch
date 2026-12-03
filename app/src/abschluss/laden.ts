import { useCallback, useEffect, useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useLadeStand } from '../ansicht';
import type { AbschlussAnsicht } from '../vertrag/abschluss';

// Derselbe Name wie in ansicht.ts (`datenGeaendert()` löst ihn aus): Nach jeder Änderung
// lädt auch der Monatsabschluss neu, damit überall dieselbe Zahl steht.
const GEAENDERT = 'hhb-daten-geaendert';

export interface Abschluss {
  ansicht: AbschlussAnsicht | null;
  fehler: string | null;
  /** Antwort einer Änderung übernehmen (sie enthält schon die neue Ansicht). */
  setzen: (ansicht: AbschlussAnsicht) => void;
}

/** Lädt die Seite eines Monats (`null` = der Monat, den der Kern vorschlägt). */
export function useAbschluss(monat: string | null): Abschluss {
  const [ansicht, setAnsicht] = useState<AbschlussAnsicht | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const meldung = useRef<string | null>(null);

  useEffect(() => {
    let aktuell = true;
    const laden = () => {
      aufrufen('abschluss_ansicht', { monat })
        .then((a) => {
          if (!aktuell) return;
          // Eine Rückmeldung der letzten Änderung bleibt beim Neuladen stehen.
          setAnsicht({ ...a, meldung: a.meldung ?? meldung.current });
          setFehler(null);
        })
        .catch((grund: unknown) => {
          if (aktuell) setFehler(fehlertext(grund));
        });
    };
    meldung.current = null;
    laden();
    window.addEventListener(GEAENDERT, laden);
    return () => {
      aktuell = false;
      window.removeEventListener(GEAENDERT, laden);
    };
  }, [monat]);

  const setzen = useCallback((a: AbschlussAnsicht) => {
    meldung.current = a.meldung;
    setAnsicht(a);
    setFehler(null);
  }, []);

  // Review 3: Warten und Ladefehler (mit „Erneut laden“) zeigt der Seitenbereich.
  useLadeStand('abschluss_ansicht', ansicht !== null, fehler);
  return { ansicht, fehler, setzen };
}
