// Schritt 10 · A: „…“-Menü für Nebenaktionen (Exportieren, Zurücksetzen …). Statt einer Reihe
// kleiner – oft gesperrter – Knöpfe steht ein Knopf; die Aktionen stehen im Menü. Eine gesperrte
// Aktion nennt im Menü ihren Grund. Auch als „Filter“-Menü der Kopfleiste verwendbar (`inhalt`).
import { useEffect, useRef, useState, type ReactNode } from 'react';

export interface MenuePunkt {
  kennung: string;
  text: string;
  onWahl: () => void;
  gesperrt?: boolean;
  /** Warum gesperrt bzw. ein kurzer Zusatz unter dem Text. */
  hinweis?: string;
  merkmale?: Record<string, string>;
}

interface Eigenschaften {
  /** Beschriftung für Vorleser und Tooltip, z. B. „Weitere Aktionen“. */
  titel: string;
  /** Sichtbarer Text des Knopfs; Standard „…“. */
  knopf?: ReactNode;
  punkte?: MenuePunkt[];
  /** Freier Inhalt statt Menüpunkten (z. B. Auswahlfelder eines Filters). */
  inhalt?: ReactNode;
  /** Menü öffnet nach links (Knopf am rechten Rand). Standard: ja. */
  rechts?: boolean;
  klasse?: string;
  merkmale?: Record<string, string>;
}

export function MehrMenue({ titel, knopf, punkte, inhalt, rechts = true, klasse = 'knopf knopf--klein', merkmale }: Eigenschaften) {
  const [offen, setOffen] = useState(false);
  const huelle = useRef<HTMLSpanElement>(null);
  const ausloeser = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!offen) return;
    if (punkte) huelle.current?.querySelector<HTMLElement>('[role="menuitem"]:not([disabled])')?.focus();
    const beiTaste = (ereignis: KeyboardEvent) => {
      if (ereignis.key === 'Escape') {
        ereignis.preventDefault();
        ereignis.stopPropagation();
        setOffen(false);
        ausloeser.current?.focus();
      }
      if (punkte && (ereignis.key === 'ArrowDown' || ereignis.key === 'ArrowUp')) {
        ereignis.preventDefault();
        const liste = [...(huelle.current?.querySelectorAll<HTMLElement>('[role="menuitem"]:not([disabled])') ?? [])];
        const jetzt = liste.indexOf(document.activeElement as HTMLElement);
        liste[(jetzt + (ereignis.key === 'ArrowDown' ? 1 : -1) + liste.length) % liste.length]?.focus();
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
  }, [offen, punkte]);

  return (
    <span className="mm" ref={huelle}>
      <button
        ref={ausloeser}
        type="button"
        className={klasse}
        aria-haspopup={punkte ? 'menu' : 'dialog'}
        aria-expanded={offen}
        aria-label={knopf === undefined ? titel : undefined}
        title={titel}
        onClick={() => setOffen((o) => !o)}
        {...merkmale}
      >
        {knopf ?? <span aria-hidden="true">…</span>}
      </button>
      {offen && (
        <span className={`mm__liste${rechts ? ' mm__liste--rechts' : ''}`} role={punkte ? 'menu' : 'dialog'} aria-label={titel}>
          {punkte?.map((p) => (
            <button
              key={p.kennung}
              type="button"
              role="menuitem"
              className="mm__punkt"
              disabled={p.gesperrt}
              onClick={() => {
                setOffen(false);
                p.onWahl();
              }}
              {...p.merkmale}
            >
              <span>{p.text}</span>
              {p.hinweis && <span className="mm__hinweis">{p.hinweis}</span>}
            </button>
          ))}
          {inhalt && <span className="mm__inhalt">{inhalt}</span>}
        </span>
      )}
    </span>
  );
}
