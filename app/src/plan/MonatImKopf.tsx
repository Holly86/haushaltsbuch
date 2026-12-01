// V4 · Monat (und Person) der Seite oben in der Kopfleiste (Vorlage KITTEN): Buchungen, Monatsabschluss
// und Monatsblatt zeigen dort ‹ Monat ›. Im schmalen Fenster ist die Kopfleiste zu knapp – dann steht
// dieselbe Auswahl über der Seite, damit nichts abgeschnitten wird.
import { useEffect, useState, type ReactNode } from 'react';
import { ImKopf } from '../teile/ImKopf';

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

/** Stellt die Auswahl in die Kopfleiste; im schmalen Fenster über die Seite. */
export function KopfKontext({ children }: { children: ReactNode }) {
  const schmal = useSchmal();
  if (schmal) return <div className="kopf-kontext-seite">{children}</div>;
  return (
    <ImKopf>
      <span className="kopf-kontext">{children}</span>
    </ImKopf>
  );
}

interface MonatEigenschaften {
  /** Vormonat wählen; null = gibt es nicht (Knopf gesperrt). */
  onVorher: (() => void) | null;
  onNachher: (() => void) | null;
  /** Mitte: Auswahlfeld oder der Monatsname. */
  children: ReactNode;
}

/** ‹ Monat › – die Pfeile blättern, die Mitte zeigt oder wählt den Monat. */
export function MonatWahl({ onVorher, onNachher, children }: MonatEigenschaften) {
  return (
    <span className="monat-wahl" role="group" aria-label="Monat">
      <button
        type="button"
        className="knopf monat-wahl__pfeil"
        aria-label="Monat zurück"
        title="Monat zurück"
        disabled={onVorher === null}
        onClick={() => onVorher?.()}
      >
        ‹
      </button>
      {children}
      <button
        type="button"
        className="knopf monat-wahl__pfeil"
        aria-label="Monat vor"
        title="Monat vor"
        disabled={onNachher === null}
        onClick={() => onNachher?.()}
      >
        ›
      </button>
    </span>
  );
}
