// Schritt 10 · B2a: Aktionsmenü an einem Datenpunkt (Zeile, Monat). Öffnet am „…“-Knopf oder – bei
// Rechtsklick – an der Stelle des Zeigers. Tastatur: Pfeile wandern, Esc schließt und gibt den Fokus
// zurück, ein Klick daneben schließt. Liegt fest im Sichtfeld und wird in das Fenster eingepasst.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';

export interface AktionsPunkt {
  kennung: string;
  text: string;
  /** Der eine hervorgehobene Punkt („hier geht es weiter“). */
  weiter?: boolean;
  onWahl: () => void;
}

export interface MenueOrt {
  /** Fensterkoordinaten, an denen das Menü aufgeht. */
  x: number;
  y: number;
  /** Wer den Fokus zurückbekommt. */
  ausloeser: HTMLElement | null;
}

interface Eigenschaften {
  titel: string;
  ort: MenueOrt;
  punkte: AktionsPunkt[];
  onSchliessen: () => void;
}

export function AktionsMenue({ titel, ort, punkte, onSchliessen }: Eigenschaften) {
  const menue = useRef<HTMLDivElement>(null);
  const [lage, setLage] = useState<CSSProperties>({ left: ort.x, top: ort.y });

  // In das Fenster einpassen (rechts und unten nie über den Rand).
  useLayoutEffect(() => {
    const r = menue.current?.getBoundingClientRect();
    if (!r) return;
    const rand = 8;
    setLage({
      left: Math.max(rand, Math.min(ort.x, window.innerWidth - r.width - rand)),
      top: Math.max(rand, Math.min(ort.y, window.innerHeight - r.height - rand)),
    });
  }, [ort.x, ort.y]);

  useEffect(() => {
    menue.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    const schliessen = (fokus: boolean) => {
      onSchliessen();
      if (fokus) ort.ausloeser?.focus();
    };
    const beiTaste = (e: KeyboardEvent) => {
      if (e.key === 'Escape' || e.key === 'Tab') {
        e.preventDefault();
        e.stopPropagation();
        schliessen(true);
        return;
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Home' || e.key === 'End') {
        e.preventDefault();
        const liste = [...(menue.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
        const jetzt = liste.indexOf(document.activeElement as HTMLElement);
        const ziel = e.key === 'Home' ? 0 : e.key === 'End' ? liste.length - 1 : (jetzt + (e.key === 'ArrowDown' ? 1 : -1) + liste.length) % liste.length;
        liste[ziel]?.focus();
      }
    };
    const beiZeiger = (e: PointerEvent) => {
      if (!menue.current?.contains(e.target as Node)) schliessen(false);
    };
    const zu = () => schliessen(false);
    // Rollt die Seite, schließt das Menü – aber nur, wenn sich der Auslöser dabei wirklich bewegt
    // (ein Rollen, das schon vor dem Öffnen begann, meldet sich erst danach).
    const anfang = ort.ausloeser?.getBoundingClientRect();
    const beiRollen = () => {
      const jetzt = ort.ausloeser?.getBoundingClientRect();
      if (!anfang || !jetzt || Math.abs(jetzt.top - anfang.top) > 4 || Math.abs(jetzt.left - anfang.left) > 4) zu();
    };
    document.addEventListener('keydown', beiTaste, true);
    document.addEventListener('pointerdown', beiZeiger, true);
    window.addEventListener('resize', zu);
    window.addEventListener('scroll', beiRollen, { passive: true, capture: true });
    return () => {
      document.removeEventListener('keydown', beiTaste, true);
      document.removeEventListener('pointerdown', beiZeiger, true);
      window.removeEventListener('resize', zu);
      window.removeEventListener('scroll', beiRollen, { capture: true });
    };
    // Nur beim Öffnen einrichten.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div ref={menue} className="ds-menue" role="menu" aria-label={titel} style={lage} data-aktionsmenue>
      {punkte.map((p) => (
        <button
          key={p.kennung}
          type="button"
          role="menuitem"
          className={`ds-menue__punkt${p.weiter ? ' ds-menue__punkt--weiter' : ''}`}
          data-aktion={p.kennung}
          onClick={() => {
            onSchliessen();
            p.onWahl();
          }}
        >
          {p.text}
        </button>
      ))}
    </div>
  );
}
