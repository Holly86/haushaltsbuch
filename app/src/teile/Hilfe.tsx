// Kleines „?“ neben einer Beschriftung (Vorlage KITTEN). Klick öffnet ein Fensterchen mit Titel
// und Erklärung; Esc, × oder ein Klick daneben schließt es. Erklärsätze stehen damit nicht mehr
// dauernd auf der Seite.
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';

interface Eigenschaften {
  /** Überschrift des Fensterchens, meist die Beschriftung selbst. */
  titel: string;
  children: ReactNode;
}

export function Hilfe({ titel, children }: Eigenschaften) {
  const [offen, setOffen] = useState(false);
  const huelle = useRef<HTMLSpanElement>(null);
  const knopf = useRef<HTMLButtonElement>(null);
  const id = useId();

  useEffect(() => {
    if (!offen) return;
    const beiTaste = (ereignis: KeyboardEvent) => {
      if (ereignis.key === 'Escape') {
        // Nur das Fensterchen schließen, nicht den Dialog darum.
        ereignis.preventDefault();
        ereignis.stopPropagation();
        setOffen(false);
        knopf.current?.focus();
      }
    };
    const beiKlick = (ereignis: MouseEvent) => {
      if (!huelle.current?.contains(ereignis.target as Node)) setOffen(false);
    };
    document.addEventListener('keydown', beiTaste, true);
    document.addEventListener('mousedown', beiKlick);
    return () => {
      document.removeEventListener('keydown', beiTaste, true);
      document.removeEventListener('mousedown', beiKlick);
    };
  }, [offen]);

  return (
    <span className="hilfe" ref={huelle}>
      <button
        ref={knopf}
        type="button"
        className="hilfe__knopf"
        aria-label={`Erklärung: ${titel}`}
        aria-expanded={offen}
        aria-controls={offen ? id : undefined}
        onClick={(ereignis) => {
          ereignis.stopPropagation();
          setOffen((o) => !o);
        }}
      >
        ?
      </button>
      {offen && (
        <span className="hilfe__fenster" id={id} role="dialog" aria-label={titel}>
          <span className="hilfe__kopf">
            <strong>{titel}</strong>
            <button type="button" className="hilfe__zu" aria-label="Schließen" onClick={() => setOffen(false)}>
              ×
            </button>
          </span>
          <span className="hilfe__text">{children}</span>
        </span>
      )}
    </span>
  );
}
