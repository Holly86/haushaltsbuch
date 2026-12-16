// Schritt 10 · A: Das Zeichen „vorläufig“ an einer Zahl oder Zeile. Es bleibt immer sichtbar
// (ehrlich über den Datenstand); ein Klick zeigt die Kurzinfo – warum, in einem Satz. Die
// vollständige Begründung steht im Dialog bzw. Rechenweg der Zahl und hinter „n Konten vorläufig“
// in der Kopfleiste. Ersetzt die Kästen „Vorläufig: …“ über den Seiten.
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';

interface Eigenschaften {
  /** Text des Zeichens; Standard „vorläufig“ (der Kern liefert z. B. „vorläufig · Nachweis bis 31.10.“). */
  text?: string;
  /** Kurzinfo: ein Satz, warum. Ohne Kurzinfo ist das Zeichen nur ein Etikett. */
  kurzinfo?: ReactNode;
  /** Knopf unter der Kurzinfo, z. B. ein Sprung zum Konto. */
  aktion?: ReactNode;
  /** Öffnet das Fensterchen nach links (für Zeichen am rechten Rand). */
  rechts?: boolean;
  merkmale?: Record<string, string>;
}

export function Vorlaeufig({ text = 'vorläufig', kurzinfo, aktion, rechts = false, merkmale }: Eigenschaften) {
  const [offen, setOffen] = useState(false);
  const huelle = useRef<HTMLSpanElement>(null);
  const knopf = useRef<HTMLButtonElement>(null);
  const id = useId();

  useEffect(() => {
    if (!offen) return;
    const beiTaste = (ereignis: KeyboardEvent) => {
      if (ereignis.key === 'Escape') {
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

  if (!kurzinfo) {
    return (
      <span className="pille pille--achtung vl__zeichen" data-vorlaeufig {...merkmale}>
        {text}
      </span>
    );
  }

  return (
    <span className="vl" ref={huelle} {...merkmale}>
      <button
        ref={knopf}
        type="button"
        className="pille pille--achtung vl__zeichen vl__zeichen--knopf"
        aria-expanded={offen}
        aria-controls={offen ? id : undefined}
        title="Warum vorläufig?"
        data-vorlaeufig
        onClick={(ereignis) => {
          ereignis.stopPropagation();
          setOffen((o) => !o);
        }}
      >
        {text}
        <span className="nur-vorlesen"> – warum?</span>
      </button>
      {offen && (
        <span
          className={`vl__fenster${rechts ? ' vl__fenster--rechts' : ''}`}
          id={id}
          role="dialog"
          aria-label="Warum vorläufig?"
          onClick={(ereignis) => ereignis.stopPropagation()}
        >
          <span className="vl__text">{kurzinfo}</span>
          {aktion && <span className="vl__aktion">{aktion}</span>}
        </span>
      )}
    </span>
  );
}
