// Kleine Hilfe für Knöpfe, die etwas im Kern ändern: Fehler zeigen, danach alle Ansichten neu laden.
import { useCallback, useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { fehlertext } from '../api';

export interface Aktion {
  fehler: string | null;
  laeuft: boolean;
  /** Führt `schritt` aus. Bei Erfolg: `datenGeaendert()` (wenn gewünscht) und `true`. */
  ausfuehren: (schritt: () => Promise<unknown>, neuLaden?: boolean) => Promise<boolean>;
  zuruecksetzen: () => void;
}

export function useAktion(): Aktion {
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);

  const ausfuehren = useCallback(async (schritt: () => Promise<unknown>, neuLaden = true) => {
    setLaeuft(true);
    setFehler(null);
    try {
      await schritt();
      if (neuLaden) datenGeaendert();
      return true;
    } catch (grund) {
      setFehler(fehlertext(grund));
      return false;
    } finally {
      setLaeuft(false);
    }
  }, []);

  return { fehler, laeuft, ausfuehren, zuruecksetzen: () => setFehler(null) };
}
