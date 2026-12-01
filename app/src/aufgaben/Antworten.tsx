// Ein-Klick-Antworten einer Rückfrage (Zu erledigen auf dem Start, Rückfrage im Eingang).
// Bei vielen Antworten stehen die ersten drei als Knopf da, der Rest unter „Weitere …“ in einem
// kleinen Menü – statt elf Knöpfen nebeneinander. Reihenfolge und Texte kommen aus dem Kern.
import { useEffect, useId, useRef, useState } from 'react';
import './aufgaben.css';

export interface AntwortWahl {
  kennung: string;
  text: string;
}

interface Eigenschaften {
  antworten: AntwortWahl[];
  gesperrt: boolean;
  onAntwort: (kennung: string) => void;
  /** Klassen je Knopf, z. B. die erste Antwort betont. */
  klasse?: (position: number) => string;
}

/** So viele Antworten stehen direkt da, wenn es mehr als DIREKT + 1 gibt. */
export const DIREKT = 3;

export function Antworten({ antworten, gesperrt, onAntwort, klasse = () => 'knopf' }: Eigenschaften) {
  const mitMenue = antworten.length > DIREKT + 1;
  const direkt = mitMenue ? antworten.slice(0, DIREKT) : antworten;
  const weitere = mitMenue ? antworten.slice(DIREKT) : [];
  return (
    <>
      {direkt.map((antwort, i) => (
        <button
          key={antwort.kennung}
          type="button"
          className={klasse(i)}
          disabled={gesperrt}
          onClick={() => onAntwort(antwort.kennung)}
        >
          {antwort.text}
        </button>
      ))}
      {weitere.length > 0 && <Weitere antworten={weitere} gesperrt={gesperrt} onAntwort={onAntwort} klasse={klasse(DIREKT)} />}
    </>
  );
}

interface WeitereEigenschaften {
  antworten: AntwortWahl[];
  gesperrt: boolean;
  onAntwort: (kennung: string) => void;
  klasse: string;
}

function Weitere({ antworten, gesperrt, onAntwort, klasse }: WeitereEigenschaften) {
  const [offen, setOffen] = useState(false);
  const huelle = useRef<HTMLSpanElement>(null);
  const knopf = useRef<HTMLButtonElement>(null);
  const liste = useRef<HTMLDivElement>(null);
  const id = useId();

  const punkte = () => [...(liste.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])];

  useEffect(() => {
    if (!offen) return;
    punkte()[0]?.focus();
    const beiKlick = (ereignis: MouseEvent) => {
      if (!huelle.current?.contains(ereignis.target as Node)) setOffen(false);
    };
    document.addEventListener('mousedown', beiKlick);
    return () => document.removeEventListener('mousedown', beiKlick);
  }, [offen]);

  const schliessen = () => {
    setOffen(false);
    knopf.current?.focus();
  };

  return (
    <span className="antworten__weitere" ref={huelle}>
      <button
        ref={knopf}
        type="button"
        className={klasse}
        aria-haspopup="menu"
        aria-expanded={offen}
        aria-controls={offen ? id : undefined}
        disabled={gesperrt}
        onClick={() => setOffen((o) => !o)}
      >
        Weitere … <span aria-hidden="true">▾</span>
      </button>
      {offen && (
        <div
          ref={liste}
          id={id}
          role="menu"
          aria-label="Weitere Antworten"
          className="antworten__menue"
          onKeyDown={(ereignis) => {
            const alle = punkte();
            const jetzt = alle.indexOf(document.activeElement as HTMLButtonElement);
            if (ereignis.key === 'Escape') {
              // Nur das Menü schließen, nicht einen Dialog dahinter.
              ereignis.preventDefault();
              ereignis.stopPropagation();
              schliessen();
            } else if (ereignis.key === 'ArrowDown' || ereignis.key === 'ArrowUp') {
              ereignis.preventDefault();
              const schritt = ereignis.key === 'ArrowDown' ? 1 : -1;
              alle[(jetzt + schritt + alle.length) % alle.length]?.focus();
            } else if (ereignis.key === 'Home' || ereignis.key === 'End') {
              ereignis.preventDefault();
              (ereignis.key === 'Home' ? alle[0] : alle[alle.length - 1])?.focus();
            } else if (ereignis.key === 'Tab') {
              setOffen(false);
            }
          }}
        >
          {antworten.map((antwort) => (
            <button
              key={antwort.kennung}
              type="button"
              role="menuitem"
              className="antworten__punkt"
              tabIndex={-1}
              onClick={() => {
                setOffen(false);
                onAntwort(antwort.kennung);
              }}
            >
              {antwort.text}
            </button>
          ))}
        </div>
      )}
    </span>
  );
}
