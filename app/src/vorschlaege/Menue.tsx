// Schritt 7 · V: Menü „…“ an einem Vorschlag – die selteneren Wege („Nur als Planposten …“,
// „Nein, kein Vertrag“), damit je Eintrag nur ein Hauptweg als Knopf sichtbar ist.
// Tastatur: Enter/Leertaste öffnet, Pfeile wandern, Esc schließt und gibt den Fokus zurück.
import { useEffect, useRef, useState } from 'react';
import type { Antwort } from '../vertrag/aufgaben';

interface Eigenschaften {
  /** Wofür das Menü ist (für Vorleser): „Miete“. */
  titel: string;
  punkte: Antwort[];
  gesperrt?: boolean;
  onWahl: (kennung: string) => void;
}

export function Menue({ titel, punkte, gesperrt = false, onWahl }: Eigenschaften) {
  const [offen, setOffen] = useState(false);
  const huelle = useRef<HTMLDivElement>(null);
  const knopf = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!offen) return;
    huelle.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    const beiTaste = (ereignis: KeyboardEvent) => {
      if (ereignis.key === 'Escape') {
        ereignis.stopPropagation();
        setOffen(false);
        knopf.current?.focus();
      }
      if (ereignis.key === 'ArrowDown' || ereignis.key === 'ArrowUp') {
        ereignis.preventDefault();
        const liste = [...(huelle.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
        const jetzt = liste.indexOf(document.activeElement as HTMLElement);
        const naechster = (jetzt + (ereignis.key === 'ArrowDown' ? 1 : -1) + liste.length) % liste.length;
        liste[naechster]?.focus();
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

  if (punkte.length === 0) return null;
  return (
    <div className="vs-menue" ref={huelle}>
      <button
        ref={knopf}
        type="button"
        className="knopf knopf--klein vs-menue__knopf"
        aria-haspopup="menu"
        aria-expanded={offen}
        aria-label={`Weitere Möglichkeiten: ${titel}`}
        title="Weitere Möglichkeiten"
        disabled={gesperrt}
        onClick={() => setOffen((o) => !o)}
      >
        …
      </button>
      {offen && (
        <div className="vs-menue__liste" role="menu" aria-label={`Weitere Möglichkeiten: ${titel}`}>
          {punkte.map((p) => (
            <button
              key={p.kennung}
              type="button"
              role="menuitem"
              className="vs-menue__punkt"
              onClick={() => {
                setOffen(false);
                onWahl(p.kennung);
              }}
            >
              {p.text}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
