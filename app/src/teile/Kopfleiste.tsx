// Feste Kopfleiste oben: ☰, Marke und Haushalt links; in der Mitte der Kontext,
// der für die offene Seite gilt (Beispielhaushalt, Nur ansehen, Zeitraum und Person der Seite,
// Datenstand); rechts „Suchen oder fragen“ (Suche und Assistent, Schritt 8 · A), „+ Neu“ und das
// Haushaltsmenü.
import { useEffect, useRef, useState } from 'react';
import { springen } from '../springen';
import type { VorlaeufigZeile, Zustand } from '../vertrag';
import { useAnsicht } from '../ansicht';
import { Dialog } from './Dialog';
import { GeteilterKnopf } from './Knopf';
import { neuOeffnen } from './NeuDialog';
import { useOberflaeche } from './Oberflaeche';
import { KOPF_KONTEXT_ID } from './ImKopf';
import { Ladebalken } from './Laden';
import { Pfad } from './Pfad';
import './speicherort.css';

interface Eigenschaften {
  zustand: Zustand;
  datenstand: string | null;
  /** R2: Konten hinter „1 Konto vorläufig“ mit Grund. Gibt es welche, ist die Pille ein Knopf mit kurzer Liste. */
  vorlaeufig?: VorlaeufigZeile[];
  leisteOffen: boolean;
  onLeiste: () => void;
  onSuche: () => void;
  onNeu: () => void;
  onDarstellung: () => void;
  onHilfe: () => void;
  onSperren: () => void;
}

export function Kopfleiste({ zustand, datenstand, vorlaeufig = [], leisteOffen, onLeiste, onSuche, onNeu, onDarstellung, onHilfe, onSperren }: Eigenschaften) {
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
        <div className="marke-zeichen" aria-hidden="true" />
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
        {datenstand &&
          (vorlaeufig.length > 0 ? (
            <Datenstand text={datenstand} zeilen={vorlaeufig} />
          ) : (
            <span className="datenstand" title="Datenstand">
              <span className="nur-vorlesen">Datenstand: </span>
              {datenstand}
            </span>
          ))}
      </div>

      <div className="kopfleiste__rechts">
        {/* Schritt 8 · A: Suche und Assistent in einem – „Suchen oder fragen“ (Strg K). */}
        <button
          type="button"
          className="knopf kopfleiste__suche"
          onClick={onSuche}
          aria-label="Suchen oder fragen · Strg K"
          title="Suchen – oder eine Frage an den Assistenten (Strg K)"
        >
          <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
            <path d="M5 7l5 5-5 5M12 18h7" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
          <span className="kopfleiste__suchtext">Suchen oder fragen …</span>
          <kbd>Strg K</kbd>
        </button>
        {/* Schritt 10 · B2b: geteilter Knopf – links die Auswahl (Strg N), rechts gleich das Formular. */}
        <NeuKnopf onNeu={onNeu} />
        <Haushaltsmenue zustand={zustand} onDarstellung={onDarstellung} onHilfe={onHilfe} onSperren={onSperren} />
      </div>
      {/* Schritt 7 · B: Balken, solange der Kern länger als 300 ms an etwas arbeitet. */}
      <Ladebalken />
    </header>
  );
}

/**
 * „+ Neu“ als geteilter Knopf: links öffnet die Auswahl, der Pfeil daneben nennt die Einträge
 * (aus dem Kern, ohne die ausgeblendeter Module) und öffnet das Formular direkt.
 */
function NeuKnopf({ onNeu }: { onNeu: () => void }) {
  const neu = useAnsicht('neu_ansicht');
  const oberflaeche = useOberflaeche();
  const punkte = (neu.daten?.eintraege ?? [])
    .filter((e) => !oberflaeche.neuAus(e.kennung))
    .map((e) => ({
      kennung: e.kennung,
      text: e.text,
      hinweis: e.verfuegbar ? e.erklaerung : 'folgt',
      gesperrt: !e.verfuegbar,
      onWahl: () => neuOeffnen(e.kennung),
      merkmale: { 'data-neu-direkt': e.kennung },
    }));
  return (
    <GeteilterKnopf
      stufe="zweite"
      kuerzel="Strg N"
      klasse="kopfleiste__neu"
      title="Von Hand etwas Neues anlegen (Strg N)"
      menueTitel="Neu anlegen: Art wählen"
      punkte={punkte}
      onClick={onNeu}
    >
      + Neu
    </GeteilterKnopf>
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

/** R2: „1 Konto vorläufig“ als Knopf: kurze Liste mit Grund aus dem Kern und Sprung zum Konto. */
function Datenstand({ text, zeilen }: { text: string; zeilen: VorlaeufigZeile[] }) {
  const [offen, setOffen] = useState(false);
  const springenNach = (seite: string, reiter: string | null, id: number | null) => {
    setOffen(false);
    springen({ seite, reiter, id });
  };
  return (
    <>
      <button
        type="button"
        className="datenstand datenstand--knopf"
        aria-haspopup="dialog"
        aria-expanded={offen}
        title="Warum vorläufig?"
        onClick={() => setOffen(true)}
        data-datenstand
      >
        <span className="nur-vorlesen">Datenstand: </span>
        {text} <span aria-hidden="true">▾</span>
      </button>
      {offen && (
        <Dialog
          titel="Warum vorläufig?"
          untertitel={text}
          breite="schmal"
          onSchliessen={() => setOffen(false)}
          merkmale={{ 'data-vorlaeufig-liste': '' }}
        >
          <ul className="vorlaeufig-liste ort-dialog">
            {zeilen.map((z) => (
              <li key={z.konto_id} className="vorlaeufig-liste__zeile" data-vorlaeufig-konto={z.konto_id}>
                <div className="vorlaeufig-liste__kopf">
                  <strong>{z.name}</strong>
                  <span className="pille pille--achtung">{z.aktualitaet}</span>
                </div>
                <p>{z.erklaerung}</p>
                <div className="vorlaeufig-liste__knoepfe">
                  <button
                    type="button"
                    className="knopf knopf--klein knopf--text knopf--weiter"
                    onClick={() => springenNach('geld', 'konten', z.konto_id)}
                  >
                    Konto ansehen →
                  </button>
                  <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springenNach('eingang', null, null)}>
                    Zum Eingang →
                  </button>
                </div>
              </li>
            ))}
          </ul>
        </Dialog>
      )}
    </>
  );
}
