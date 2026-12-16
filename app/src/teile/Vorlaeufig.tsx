// Schritt 10 · A: Das Zeichen „vorläufig“ an einer Zahl oder Zeile. Es bleibt immer sichtbar
// (ehrlich über den Datenstand); ein Klick zeigt die Kurzinfo – warum, in einem Satz. Die
// vollständige Begründung steht im Dialog bzw. Rechenweg der Zahl und hinter „n Konten vorläufig“
// in der Kopfleiste. Ersetzt die Kästen „Vorläufig: …“ über den Seiten.
import { useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from 'react';

interface Eigenschaften {
  /** Text des Zeichens; Standard „vorläufig“ (der Kern liefert z. B. „vorläufig · Nachweis bis 31.10.“). */
  text?: string;
  /** Kurzinfo: ein Satz, warum. Ohne Kurzinfo ist das Zeichen nur ein Etikett. */
  kurzinfo?: ReactNode;
  /** Knopf unter der Kurzinfo, z. B. ein Sprung zum Konto. */
  aktion?: ReactNode;
  /**
   * Innerhalb einer anklickbaren Zeile (die Zeile öffnet den Dialog mit der ganzen Begründung):
   * kein eigener Knopf, die Kurzinfo steht als Tooltip am Zeichen und wird vorgelesen.
   */
  inZeile?: boolean;
  /** „achtung“ (Standard) oder die Farbe, die der Kern für den Zustand nennt. */
  ton?: string;
  /** Öffnet das Fensterchen nach links (für Zeichen am rechten Rand). */
  rechts?: boolean;
  merkmale?: Record<string, string>;
}

export function Vorlaeufig({ text = 'vorläufig', kurzinfo, aktion, rechts = false, inZeile = false, ton = 'achtung', merkmale }: Eigenschaften) {
  const [offen, setOffen] = useState(false);
  // Feste Lage am Zeichen, in das Fenster eingepasst – so ragt die Kurzinfo nie über den Rand.
  const [lage, setLage] = useState<CSSProperties>({});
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
    const zu = () => setOffen(false);
    window.addEventListener('resize', zu);
    window.addEventListener('scroll', zu, { passive: true });
    document.addEventListener('keydown', beiTaste, true);
    document.addEventListener('mousedown', beiKlick);
    return () => {
      window.removeEventListener('resize', zu);
      window.removeEventListener('scroll', zu);
      document.removeEventListener('keydown', beiTaste, true);
      document.removeEventListener('mousedown', beiKlick);
    };
  }, [offen]);

  if (!kurzinfo || inZeile) {
    return (
      <span className={`pille pille--${ton} vl__zeichen`} title={typeof kurzinfo === 'string' ? kurzinfo : undefined} data-vorlaeufig {...merkmale}>
        {text}
        {typeof kurzinfo === 'string' && <span className="nur-vorlesen"> – {kurzinfo}</span>}
      </span>
    );
  }

  return (
    <span className="vl" ref={huelle} {...merkmale}>
      <button
        ref={knopf}
        type="button"
        className={`pille pille--${ton} vl__zeichen vl__zeichen--knopf`}
        aria-expanded={offen}
        aria-controls={offen ? id : undefined}
        title="Warum vorläufig?"
        data-vorlaeufig
        onClick={(ereignis) => {
          ereignis.stopPropagation();
          const r = ereignis.currentTarget.getBoundingClientRect();
          const breite = Math.min(320, window.innerWidth - 16);
          const links = rechts ? r.right - breite : r.left;
          setLage({ position: 'fixed', top: r.bottom + 6, left: Math.max(8, Math.min(links, window.innerWidth - breite - 8)), width: breite });
          setOffen((o) => !o);
        }}
      >
        {text}
        <span className="nur-vorlesen"> – warum?</span>
      </button>
      {offen && (
        <span
          className="vl__fenster"
          style={lage}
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
