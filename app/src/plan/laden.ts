import { useEffect, useRef, useState } from 'react';
import { fehlertext } from '../api';

// Derselbe Name wie in ansicht.ts (`datenGeaendert()` löst ihn aus): Nach jeder Änderung laden auch
// die Ansichten dieses Pakets neu, damit überall dieselbe Zahl steht.
const GEAENDERT = 'hhb-daten-geaendert';

export interface Geladen<T> {
  daten: T | null;
  fehler: string | null;
}

/**
 * Wie `useAnsicht`, aber für Befehle mit Angaben (z. B. das Monatsblatt eines Monats).
 * Ändert sich `schluessel`, gelten andere Angaben; dann wird neu geladen.
 */
export function useGeladen<T>(holen: () => Promise<T>, schluessel: string): Geladen<T> {
  const [stand, setStand] = useState<Geladen<T>>({ daten: null, fehler: null });
  const aktuellesHolen = useRef(holen);
  aktuellesHolen.current = holen;

  useEffect(() => {
    let aktuell = true;
    const laden = () => {
      aktuellesHolen
        .current()
        .then((daten) => {
          if (aktuell) setStand({ daten, fehler: null });
        })
        .catch((grund: unknown) => {
          if (aktuell) setStand((bisher) => ({ daten: bisher.daten, fehler: fehlertext(grund) }));
        });
    };
    laden();
    window.addEventListener(GEAENDERT, laden);
    return () => {
      aktuell = false;
      window.removeEventListener(GEAENDERT, laden);
    };
  }, [schluessel]);

  return stand;
}
