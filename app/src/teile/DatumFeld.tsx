// Datumsfeld mit Kalender: Eintippen wie bisher („03.12.2026“) oder über 📅 einen Tag wählen.
// Der Wert bleibt Text im deutschen Format; geprüft und gerechnet wird weiter im Kern. Der Kalender
// rechnet nur, welcher Tag in welcher Spalte steht (Darstellung, kein Geld, keine Frist).
import { useEffect, useId, useRef, useState, type InputHTMLAttributes } from 'react';

interface Eigenschaften extends Omit<InputHTMLAttributes<HTMLInputElement>, 'value' | 'onChange' | 'type'> {
  wert: string;
  onWert: (wert: string) => void;
}

const MONATE = ['Januar', 'Februar', 'März', 'April', 'Mai', 'Juni', 'Juli', 'August', 'September', 'Oktober', 'November', 'Dezember'];
const TAGE = ['Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa', 'So'];

/** „03.12.2026“ → Tag, sonst null. */
function lesen(text: string): { j: number; m: number; t: number } | null {
  const treffer = /^\s*(\d{1,2})\.(\d{1,2})\.(\d{4})\s*$/.exec(text);
  if (!treffer) return null;
  const [t, m, j] = [Number(treffer[1]), Number(treffer[2]) - 1, Number(treffer[3])];
  const d = new Date(j, m, t);
  return d.getFullYear() === j && d.getMonth() === m && d.getDate() === t ? { j, m, t } : null;
}

const zwei = (n: number) => String(n).padStart(2, '0');
const schreiben = (j: number, m: number, t: number) => `${zwei(t)}.${zwei(m + 1)}.${j}`;

export function DatumFeld({ wert, onWert, id, className, ...rest }: Eigenschaften) {
  const eigeneId = useId();
  const feldId = id ?? eigeneId;
  const [offen, setOffen] = useState(false);
  const gewaehlt = lesen(wert);
  const jetzt = new Date();
  const [blatt, setBlatt] = useState(() => ({ j: gewaehlt?.j ?? jetzt.getFullYear(), m: gewaehlt?.m ?? jetzt.getMonth() }));
  const [fokusTag, setFokusTag] = useState(gewaehlt?.t ?? 1);
  const huelle = useRef<HTMLSpanElement>(null);
  const knopf = useRef<HTMLButtonElement>(null);
  const raster = useRef<HTMLDivElement>(null);
  const kalender = useRef<HTMLDivElement>(null);
  const [lage, setLage] = useState<{ top: number; left: number }>({ top: 0, left: 0 });

  const oeffnen = () => {
    // Der Kalender liegt in der obersten Ebene (über Dialogen, nicht von deren Bildlauf abgeschnitten)
    // und richtet sich nach dem Feld: darunter, oder darüber, wenn unten der Platz fehlt.
    const r = huelle.current?.getBoundingClientRect();
    if (r) {
      const hoehe = 330;
      const top = window.innerHeight - r.bottom > hoehe + 8 ? r.bottom + 6 : Math.max(8, r.top - hoehe - 6);
      setLage({ top, left: Math.min(r.left, window.innerWidth - 290) });
    }
    const g = lesen(wert);
    const basis = g ?? { j: jetzt.getFullYear(), m: jetzt.getMonth(), t: jetzt.getDate() };
    setBlatt({ j: basis.j, m: basis.m });
    setFokusTag(basis.t);
    setOffen(true);
  };

  const zu = (fokusZurueck = true) => {
    setOffen(false);
    if (fokusZurueck) knopf.current?.focus();
  };

  // Außerhalb klicken schließt; Esc schließt nur den Kalender, nicht den Dialog darum.
  useEffect(() => {
    if (!offen) return;
    const beiKlick = (e: MouseEvent) => {
      if (!huelle.current?.contains(e.target as Node)) setOffen(false);
    };
    // Rollt etwas darunter, passt die Lage nicht mehr: schließen statt falsch schweben.
    const beiRollen = (e: Event) => {
      if (!kalender.current?.contains(e.target as Node)) setOffen(false);
    };
    document.addEventListener('mousedown', beiKlick);
    window.addEventListener('scroll', beiRollen, true);
    window.addEventListener('resize', beiRollen);
    return () => {
      document.removeEventListener('mousedown', beiKlick);
      window.removeEventListener('scroll', beiRollen, true);
      window.removeEventListener('resize', beiRollen);
    };
  }, [offen]);

  const tageImMonat = new Date(blatt.j, blatt.m + 1, 0).getDate();
  const versatz = (new Date(blatt.j, blatt.m, 1).getDay() + 6) % 7; // Montag zuerst

  useEffect(() => {
    const element = kalender.current;
    if (!offen || !element || typeof element.showPopover !== 'function') return;
    try {
      element.showPopover();
    } catch {
      // ohne Popover bleibt der Kalender unter dem Feld
    }
  }, [offen]);

  // Fokus auf den gewählten bzw. bewegten Tag setzen.
  useEffect(() => {
    if (offen) raster.current?.querySelector<HTMLButtonElement>(`[data-tag="${fokusTag}"]`)?.focus();
  }, [offen, fokusTag, blatt]);

  const blaettern = (um: number) => {
    const d = new Date(blatt.j, blatt.m + um, 1);
    setBlatt({ j: d.getFullYear(), m: d.getMonth() });
    setFokusTag((t) => Math.min(t, new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate()));
  };

  const bewegen = (um: number) => {
    const d = new Date(blatt.j, blatt.m, fokusTag + um);
    setBlatt({ j: d.getFullYear(), m: d.getMonth() });
    setFokusTag(d.getDate());
  };

  const waehlen = (t: number) => {
    onWert(schreiben(blatt.j, blatt.m, t));
    zu();
  };

  const istHeute = (t: number) => blatt.j === jetzt.getFullYear() && blatt.m === jetzt.getMonth() && t === jetzt.getDate();
  const istGewaehlt = (t: number) => gewaehlt?.j === blatt.j && gewaehlt?.m === blatt.m && gewaehlt?.t === t;

  return (
    <span className="datumfeld" ref={huelle}>
      <input
        {...rest}
        id={feldId}
        className={className ?? 'eingabe'}
        autoComplete="off"
        placeholder={rest.placeholder ?? 'TT.MM.JJJJ'}
        value={wert}
        onChange={(e) => onWert(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' && e.altKey) {
            e.preventDefault();
            oeffnen();
          }
          rest.onKeyDown?.(e);
        }}
      />
      <button
        ref={knopf}
        type="button"
        className="datumfeld__knopf"
        aria-label="Kalender öffnen"
        aria-expanded={offen}
        aria-haspopup="dialog"
        title="Kalender (Alt + Pfeil nach unten)"
        disabled={rest.disabled}
        onClick={() => (offen ? zu() : oeffnen())}
      >
        <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
          <path d="M4 6h16v14H4zM4 10h16M8 3v5M16 3v5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      </button>
      {offen && (
        <div
          ref={kalender}
          popover="manual"
          style={{ top: lage.top, left: lage.left }}
          className="datumfeld__kalender"
          role="dialog"
          aria-label={`Kalender ${MONATE[blatt.m]} ${blatt.j}`}
          onKeyDown={(e) => {
            const wege: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };
            if (e.key in wege) {
              e.preventDefault();
              bewegen(wege[e.key] ?? 0);
            } else if (e.key === 'PageUp' || e.key === 'PageDown') {
              e.preventDefault();
              blaettern(e.key === 'PageUp' ? -1 : 1);
            } else if (e.key === 'Escape') {
              e.preventDefault();
              e.stopPropagation();
              zu();
            }
          }}
        >
          <div className="datumfeld__kopf">
            <button type="button" className="datumfeld__blaettern" aria-label="Monat zurück" onClick={() => blaettern(-1)}>
              ‹
            </button>
            <strong>
              {MONATE[blatt.m]} {blatt.j}
            </strong>
            <button type="button" className="datumfeld__blaettern" aria-label="Monat vor" onClick={() => blaettern(1)}>
              ›
            </button>
          </div>
          <div className="datumfeld__raster" ref={raster} role="grid">
            {TAGE.map((t) => (
              <span key={t} className="datumfeld__wochentag" role="columnheader">
                {t}
              </span>
            ))}
            {Array.from({ length: versatz }, (_, i) => (
              <span key={`leer-${i}`} />
            ))}
            {Array.from({ length: tageImMonat }, (_, i) => i + 1).map((t) => (
              <button
                key={t}
                type="button"
                data-tag={t}
                tabIndex={t === fokusTag ? 0 : -1}
                className={`datumfeld__tag${istGewaehlt(t) ? ' datumfeld__tag--gewaehlt' : ''}${istHeute(t) ? ' datumfeld__tag--heute' : ''}`}
                aria-pressed={istGewaehlt(t)}
                aria-label={`${t}. ${MONATE[blatt.m]} ${blatt.j}`}
                onClick={() => waehlen(t)}
              >
                {t}
              </button>
            ))}
          </div>
          <div className="datumfeld__fuss">
            <button
              type="button"
              className="knopf"
              onClick={() => {
                onWert(schreiben(jetzt.getFullYear(), jetzt.getMonth(), jetzt.getDate()));
                zu();
              }}
            >
              Heute
            </button>
          </div>
        </div>
      )}
    </span>
  );
}
