import { useEffect, useRef, type ReactNode } from 'react';

interface Eigenschaften {
  titel: string;
  onSchliessen: () => void;
  /** Schwebt am rechten Rand über der Seite (statt neben der Liste zu stehen). */
  schwebend?: boolean;
  children: ReactNode;
}

/** Bereich rechts für Einzelheiten zur gewählten Zeile. Die Liste bleibt sichtbar. Esc oder × schließt. */
export function Seitenpanel({ titel, onSchliessen, schwebend = false, children }: Eigenschaften) {
  const panel = useRef<HTMLElement>(null);

  // Beim Öffnen den Fokus ins Panel setzen, damit die Tastatur dort weitermacht.
  useEffect(() => {
    panel.current?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    const beiTaste = (ereignis: KeyboardEvent) => {
      if (ereignis.key === 'Escape' && !document.querySelector('dialog[open]')) {
        onSchliessen();
      }
    };
    document.addEventListener('keydown', beiTaste);
    return () => document.removeEventListener('keydown', beiTaste);
  }, [onSchliessen]);

  return (
    <aside
      ref={panel}
      tabIndex={-1}
      aria-label={titel}
      data-seitenpanel
      className={`karte seitenpanel${schwebend ? ' seitenpanel--schwebend' : ''}`}
    >
      <div className="karte__kopf">
        <h2 className="karte__titel">{titel}</h2>
        <button type="button" className="knopf knopf--symbol" aria-label="Schließen" title="Schließen" onClick={onSchliessen}>
          ×
        </button>
      </div>
      {children}
    </aside>
  );
}
