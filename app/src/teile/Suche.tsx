// P4 · Suche über alles (Strg K) (docs/PLAN-SCHRITT-2.md). Nur P4 ändert diese Datei.
// Mittiges Fenster; App.tsx öffnet es über „Suchen · Strg K“ und schließt es über onSchliessen.
// Treffer kommen gruppiert und fertig formuliert aus kern::suche. Tastatur: ↑ ↓ wählen, Enter öffnet, Esc schließt.
import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import '../besitz/besitz.css';
import { springen } from '../springen';
import type { SuchErgebnis, SuchTreffer } from '../vertrag/besitz';

export function Suche({ onSchliessen }: { onSchliessen: () => void }) {
  const fenster = useRef<HTMLDialogElement>(null);
  const feld = useRef<HTMLInputElement>(null);
  const [text, setText] = useState('');
  const [ergebnis, setErgebnis] = useState<SuchErgebnis | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [aktiv, setAktiv] = useState(0);
  const listeId = useId();

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) element.showModal();
    feld.current?.focus();
  }, []);

  // Kurz warten, bis nicht mehr getippt wird; veraltete Antworten verwerfen.
  useEffect(() => {
    let aktuell = true;
    const uhr = window.setTimeout(() => {
      aufrufen('suchen', { text })
        .then((antwort) => {
          if (!aktuell) return;
          setErgebnis(antwort);
          setFehler(null);
          setAktiv(0);
        })
        .catch((grund: unknown) => aktuell && setFehler(fehlertext(grund)));
    }, 120);
    return () => {
      aktuell = false;
      window.clearTimeout(uhr);
    };
  }, [text]);

  const alle = useMemo<SuchTreffer[]>(() => ergebnis?.gruppen.flatMap((g) => g.treffer) ?? [], [ergebnis]);

  const oeffnen = (t: SuchTreffer) => {
    onSchliessen();
    springen({ seite: t.seite, reiter: t.reiter, id: t.id });
  };

  // Gewählten Treffer sichtbar halten.
  useEffect(() => {
    document.getElementById(`${listeId}-${aktiv}`)?.scrollIntoView({ block: 'nearest' });
  }, [aktiv, listeId]);

  const beiTaste = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown' && alle.length > 0) {
      e.preventDefault();
      setAktiv((a) => (a + 1) % alle.length);
    } else if (e.key === 'ArrowUp' && alle.length > 0) {
      e.preventDefault();
      setAktiv((a) => (a - 1 + alle.length) % alle.length);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const t = alle[aktiv];
      if (t) oeffnen(t);
    }
  };

  let nummer = -1;
  return (
    <dialog ref={fenster} className="suche" aria-label="Suchen" onClose={onSchliessen} data-suche>
      <div className="suche__feld">
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="2">
          <circle cx="11" cy="11" r="7" />
          <path d="M20 20l-4-4" />
        </svg>
        <input
          ref={feld}
          className="eingabe"
          type="text"
          role="combobox"
          aria-label="Suchbegriff"
          aria-expanded={alle.length > 0}
          aria-controls={listeId}
          aria-activedescendant={alle.length > 0 ? `${listeId}-${aktiv}` : undefined}
          aria-autocomplete="list"
          placeholder="Buchung, Beleg, Gegenstand, Konto oder Seite suchen"
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={beiTaste}
        />
        <button type="button" className="knopf knopf--symbol" aria-label="Schließen" title="Schließen (Esc)" onClick={onSchliessen}>
          ×
        </button>
      </div>
      <div className="suche__ergebnis" id={listeId} role="listbox" aria-label="Treffer">
        {fehler && (
          <div className="suche__leer" role="alert">
            {fehler}
          </div>
        )}
        {ergebnis?.leer && <div className="suche__leer">{ergebnis.leer}</div>}
        {ergebnis?.gruppen.map((g) => (
          <div key={g.titel} role="group" aria-label={g.titel}>
            <div className="suche__gruppe" aria-hidden="true">
              {g.titel}
            </div>
            {g.treffer.map((t) => {
              nummer += 1;
              const meine = nummer;
              return (
                <button
                  key={`${g.titel}-${meine}`}
                  id={`${listeId}-${meine}`}
                  type="button"
                  role="option"
                  tabIndex={-1}
                  aria-selected={meine === aktiv}
                  className="suche__treffer"
                  onMouseMove={() => setAktiv(meine)}
                  onClick={() => oeffnen(t)}
                >
                  <span className="suche__titel">{t.titel}</span>
                  {t.betrag && <span className="suche__betrag zahl">{t.betrag.text}</span>}
                  <span className="suche__unter">{t.unter}</span>
                </button>
              );
            })}
            {g.weitere && <div className="suche__weitere">{g.weitere}</div>}
          </div>
        ))}
      </div>
      <div className="suche__fuss" aria-hidden="true">
        ↑ ↓ wählen · Enter öffnen · Esc schließen
      </div>
    </dialog>
  );
}
