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
  aktionen: MeldungAktion[];
}

const EREIGNIS = 'hhb-meldung';
const DAUER_MS = 5000;
let zaehler = 0;

/**
 * Zeigt eine kurze Rückmeldung. Von überall aufrufbar. Höchstens zwei Knöpfe (z. B. eine Folgefrage
 * mit „Vertrag anlegen …“ und „Nein, kein Vertrag“); der erste ist der Hauptweg.
 */
export function melden(text: string, art: MeldungArt = 'gut', aktion?: MeldungAktion | MeldungAktion[]): void {
  zaehler += 1;
  const aktionen = aktion === undefined ? [] : Array.isArray(aktion) ? aktion.slice(0, 2) : [aktion];
  window.dispatchEvent(new CustomEvent<Meldung>(EREIGNIS, { detail: { id: zaehler, text, art, aktionen } }));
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
        <div
          key={m.id}
          // Schritt 8 · E: Mit langem Knopftext („12 Zuordnungen der KI ansehen →“) steht der Knopf unter dem Text.
          className={`meldung meldung--${m.art}${m.aktionen.some((a) => a.text.length > 24) ? ' meldung--lang' : ''}`}
          data-meldung-art={m.art}
        >
          <span className="meldung__zeichen" aria-hidden="true">
            {m.art === 'gut' ? '✓' : m.art === 'fehler' ? '!' : 'i'}
          </span>
          <span className="meldung__text">{m.text}</span>
          {m.aktionen.length > 0 && (
            <span className="meldung__aktionen">
              {m.aktionen.map((a, i) => (
                <button
                  key={a.text}
                  type="button"
                  className={`meldung__aktion${i > 0 ? ' meldung__aktion--leise' : ''}`}
                  onClick={() => {
                    a.tun();
                    weg(m.id);
                  }}
                >
                  {a.text}
                </button>
              ))}
            </span>
          )}
          <button type="button" className="meldung__zu" aria-label="Meldung schließen" onClick={() => weg(m.id)}>
            ×
          </button>
        </div>
      ))}
    </div>
  );
}
