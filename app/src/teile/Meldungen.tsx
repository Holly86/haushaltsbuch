// Kurze Rückmeldungen unten rechts („Konto angelegt.“). Jede Aktion, die etwas speichert, sagt so,
// dass es geklappt hat – auch wenn sich ihr Dialog schließt. Fehler bleiben im Dialog stehen;
// hier landen nur Erfolge und Hinweise. Eine Meldung verschwindet nach einigen Sekunden von selbst,
// solange der Zeiger nicht darauf liegt; mit „Rückgängig“ oder „Ansehen →“ kann sie eine Aktion tragen.
import { useEffect, useRef, useState } from 'react';

export type MeldungArt = 'gut' | 'hinweis' | 'fehler';

export interface MeldungAktion {
  text: string;
  tun: () => void;
}

interface Meldung {
  id: number;
  text: string;
  art: MeldungArt;
  aktion?: MeldungAktion;
}

const EREIGNIS = 'hhb-meldung';
const DAUER_MS = 5000;
let zaehler = 0;

/** Zeigt eine kurze Rückmeldung. Von überall aufrufbar. */
export function melden(text: string, art: MeldungArt = 'gut', aktion?: MeldungAktion): void {
  zaehler += 1;
  window.dispatchEvent(new CustomEvent<Meldung>(EREIGNIS, { detail: { id: zaehler, text, art, aktion } }));
}

/** Einmal im Programmrahmen eingebunden. */
export function Meldungen() {
  const [liste, setListe] = useState<Meldung[]>([]);
  const angehalten = useRef(false);
  const ebene = useRef<HTMLDivElement>(null);

  // Über offenen Dialogen zeigen: als „popover“ in der obersten Ebene, bei jeder neuen Meldung
  // neu nach oben geholt (ein später geöffneter Dialog läge sonst darüber).
  useEffect(() => {
    const element = ebene.current;
    if (!element || typeof element.showPopover !== 'function') return;
    try {
      if (element.matches(':popover-open')) element.hidePopover();
      if (liste.length > 0) element.showPopover();
    } catch {
      // ohne Popover-Unterstützung bleibt die Meldung eine feste Ecke der Seite
    }
  }, [liste]);

  useEffect(() => {
    const neu = (ereignis: Event) => {
      const m = (ereignis as CustomEvent<Meldung>).detail;
      setListe((alt) => [...alt.slice(-2), m]);
    };
    window.addEventListener(EREIGNIS, neu);
    return () => window.removeEventListener(EREIGNIS, neu);
  }, []);

  // Die älteste Meldung verschwindet nach DAUER_MS, außer der Zeiger liegt auf den Meldungen.
  useEffect(() => {
    if (liste.length === 0) return;
    const uhr = window.setInterval(() => {
      if (!angehalten.current) setListe((alt) => alt.slice(1));
    }, DAUER_MS);
    return () => window.clearInterval(uhr);
  }, [liste.length]);

  const weg = (id: number) => setListe((alt) => alt.filter((m) => m.id !== id));

  return (
    <div
      ref={ebene}
      popover="manual"
      className="meldungen"
      role="status"
      aria-live="polite"
      onMouseEnter={() => (angehalten.current = true)}
      onMouseLeave={() => (angehalten.current = false)}
    >
      {liste.map((m) => (
        <div key={m.id} className={`meldung meldung--${m.art}`} data-meldung-art={m.art}>
          <span className="meldung__zeichen" aria-hidden="true">
            {m.art === 'gut' ? '✓' : m.art === 'fehler' ? '!' : 'i'}
          </span>
          <span className="meldung__text">{m.text}</span>
          {m.aktion && (
            <button
              type="button"
              className="meldung__aktion"
              onClick={() => {
                m.aktion?.tun();
                weg(m.id);
              }}
            >
              {m.aktion.text}
            </button>
          )}
          <button type="button" className="meldung__zu" aria-label="Meldung schließen" onClick={() => weg(m.id)}>
            ×
          </button>
        </div>
      ))}
    </div>
  );
}
