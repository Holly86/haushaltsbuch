// Feste Kopfleiste oben (Vorlage KITTEN): ☰, Marke und Haushalt links; in der Mitte der Kontext,
// der für die offene Seite gilt (Beispielhaushalt, Nur ansehen, Zeitraum und Person der Seite,
// Datenstand); rechts Suche, „+ Neu“ und das Haushaltsmenü.
import { useEffect, useRef, useState } from 'react';
import type { Zustand } from '../vertrag';
import { KOPF_KONTEXT_ID } from './ImKopf';
import { Pfad } from './Pfad';

interface Eigenschaften {
  zustand: Zustand;
  datenstand: string | null;
  leisteOffen: boolean;
  onLeiste: () => void;
  onSuche: () => void;
  onNeu: () => void;
  onDarstellung: () => void;
  onHilfe: () => void;
  onSperren: () => void;
}

export function Kopfleiste({ zustand, datenstand, leisteOffen, onLeiste, onSuche, onNeu, onDarstellung, onHilfe, onSperren }: Eigenschaften) {
  return (
    <header className="kopfleiste">
      <button
        type="button"
        className="kopfleiste__menue"
        aria-label={leisteOffen ? 'Menü einklappen' : 'Menü ausklappen'}
        aria-expanded={leisteOffen}
        title="Menü"
        onClick={onLeiste}
      >
        <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
          <path d="M4 7h16M4 12h16M4 17h16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
        </svg>
      </button>
      <div className="kopfleiste__marke">
        <div className="marke-zeichen" aria-hidden="true">
          H
        </div>
        <div className="kopfleiste__name">
          <strong>Haushaltsbuch</strong>
          {zustand.haushalt && <span>{zustand.haushalt}</span>}
        </div>
      </div>

      <div className="kopfleiste__kontext">
        {zustand.beispiel && (
          <span className="kopfpille kopfpille--beispiel" role="status" title="Ihre echten Daten bleiben davon getrennt.">
            Beispielhaushalt – erfundene Daten
          </span>
        )}
        {zustand.nur_lesen && (
          <span className="kopfpille kopfpille--achtung" role="status" title="Ändern geht erst, wenn die Datei woanders geschlossen ist.">
            Nur zum Ansehen geöffnet
          </span>
        )}
        <div id={KOPF_KONTEXT_ID} className="kopfleiste__filter" />
        {datenstand && (
          <span className="datenstand" title="Datenstand">
            <span className="nur-vorlesen">Datenstand: </span>
            {datenstand}
          </span>
        )}
      </div>

      <div className="kopfleiste__rechts">
        <button type="button" className="knopf kopfleiste__suche" onClick={onSuche} aria-label="Suchen · Strg K">
          <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
            <path d="M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5L20 20" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
          </svg>
          <span className="kopfleiste__suchtext">Suchen</span>
          <kbd>Strg K</kbd>
        </button>
        <button type="button" className="knopf" onClick={onNeu}>
          + Neu
        </button>
        <Haushaltsmenue zustand={zustand} onDarstellung={onDarstellung} onHilfe={onHilfe} onSperren={onSperren} />
      </div>
    </header>
  );
}

interface MenueEigenschaften {
  zustand: Zustand;
  onDarstellung: () => void;
  onHilfe: () => void;
  onSperren: () => void;
}

/** Rundes Menü oben rechts: Darstellung, Hilfe, Speicherort, Sperren. */
function Haushaltsmenue({ zustand, onDarstellung, onHilfe, onSperren }: MenueEigenschaften) {
  const [offen, setOffen] = useState(false);
  const huelle = useRef<HTMLDivElement>(null);
  const knopf = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!offen) return;
    huelle.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    const beiTaste = (ereignis: KeyboardEvent) => {
      if (ereignis.key === 'Escape') {
        setOffen(false);
        knopf.current?.focus();
      }
      if (ereignis.key === 'ArrowDown' || ereignis.key === 'ArrowUp') {
        ereignis.preventDefault();
        const punkte = [...(huelle.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
        const jetzt = punkte.indexOf(document.activeElement as HTMLElement);
        const naechster = (jetzt + (ereignis.key === 'ArrowDown' ? 1 : -1) + punkte.length) % punkte.length;
        punkte[naechster]?.focus();
      }
    };
    const beiKlick = (ereignis: MouseEvent) => {
      if (!huelle.current?.contains(ereignis.target as Node)) setOffen(false);
    };
    document.addEventListener('keydown', beiTaste);
    document.addEventListener('mousedown', beiKlick);
    return () => {
      document.removeEventListener('keydown', beiTaste);
      document.removeEventListener('mousedown', beiKlick);
    };
  }, [offen]);

  const waehlen = (tun: () => void) => () => {
    setOffen(false);
    tun();
  };

  const zeichen = (zustand.haushalt ?? 'H').trim().charAt(0).toUpperCase() || 'H';

  return (
    <div className="hmenue" ref={huelle}>
      <button
        ref={knopf}
        type="button"
        className="hmenue__knopf"
        aria-haspopup="menu"
        aria-expanded={offen}
        aria-label="Haushaltsmenü"
        title="Haushaltsmenü"
        onClick={() => setOffen((o) => !o)}
      >
        <span className="hmenue__zeichen" aria-hidden="true">
          {zeichen}
        </span>
        <span aria-hidden="true">▾</span>
      </button>
      {offen && (
        <div className="hmenue__liste" role="menu" aria-label="Haushaltsmenü">
          <div className="hmenue__kopf">
            <strong>{zustand.haushalt ?? 'Haushalt'}</strong>
            <span>
              Daten: <Pfad pfad={zustand.speicherort} />
            </span>
            <span>{zustand.nur_lesen ? 'Nur zum Ansehen geöffnet' : 'Geöffnet an diesem PC – für andere gesperrt'}</span>
          </div>
          <button type="button" role="menuitem" className="hmenue__punkt" onClick={waehlen(onDarstellung)}>
            Darstellung …
          </button>
          <button type="button" role="menuitem" className="hmenue__punkt" onClick={waehlen(onHilfe)}>
            Hilfe
          </button>
          <button type="button" role="menuitem" className="hmenue__punkt" onClick={waehlen(onSperren)}>
            Sperren
          </button>
        </div>
      )}
    </div>
  );
}
