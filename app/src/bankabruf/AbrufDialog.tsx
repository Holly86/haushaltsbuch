// S3 · Bankabruf (FinTS) (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// PIN- und TAN-Rückfrage mittig. Läuft der Reihe nach durch die Anmeldungen (je eine PIN).
// Die PIN bleibt nur, bis sie gesendet ist, im Feld; sie wird nirgends gespeichert.
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import type { AbrufBericht, AbrufSchritt } from '../vertrag/bankabruf';
import './bankabruf.css';

export interface Anmeldung {
  kontoId: number;
  /** z. B. „PIN für Musterbank“ */
  titel: string;
  text: string;
}

interface Eigenschaften {
  anmeldungen: Anmeldung[];
  /** Nur „Verbindung prüfen“: keine Umsätze, keine TAN nötig. */
  nurPruefen: boolean;
  /** Alle Anmeldungen durch (Berichte in derselben Reihenfolge). */
  onFertig: (berichte: AbrufBericht[]) => void;
  /** Abgebrochen; was schon abgerufen wurde, steht in `berichte`. */
  onAbbruch: (berichte: AbrufBericht[]) => void;
}

type Phase =
  | { art: 'pin' }
  | { art: 'sendet' }
  | { art: 'tan'; schritt: Extract<AbrufSchritt, { art: 'tan' }> };

export function AbrufDialog({ anmeldungen, nurPruefen, onFertig, onAbbruch }: Eigenschaften) {
  const k = useId();
  const fenster = useRef<HTMLDialogElement>(null);
  const feld = useRef<HTMLInputElement>(null);
  const abbrechenKnopf = useRef<HTMLButtonElement>(null);
  const [nummer, setNummer] = useState(0);
  const [phase, setPhase] = useState<Phase>({ art: 'pin' });
  const [wert, setWert] = useState('');
  const [fehler, setFehler] = useState<string | null>(null);
  const berichte = useRef<AbrufBericht[]>([]);
  const aktiv = useRef(true);
  const anmeldung = anmeldungen[nummer];

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) element.showModal();
    aktiv.current = true;
    return () => {
      aktiv.current = false;
    };
  }, []);

  // Fokus ins Eingabefeld (PIN oder TAN); bei Freigabe in der App auf „Abbrechen“.
  useEffect(() => {
    if (phase.art === 'pin' || (phase.art === 'tan' && !phase.schritt.entkoppelt)) feld.current?.focus();
    else if (phase.art === 'tan') abbrechenKnopf.current?.focus();
  }, [phase, nummer]);

  const verarbeiten = (schritt: AbrufSchritt) => {
    if (!aktiv.current) return;
    if (schritt.art === 'tan') {
      setPhase({ art: 'tan', schritt });
      if (schritt.entkoppelt) {
        window.setTimeout(() => {
          if (aktiv.current) {
            aufrufen('bankabruf_weiter').then(verarbeiten).catch(fehlgeschlagen);
          }
        }, schritt.abstand_ms);
      }
      return;
    }
    berichte.current = [...berichte.current, schritt.bericht];
    if (nummer + 1 < anmeldungen.length) {
      setNummer(nummer + 1);
      setPhase({ art: 'pin' });
      setFehler(null);
    } else {
      aktiv.current = false;
      onFertig(berichte.current);
    }
  };

  const fehlgeschlagen = (grund: unknown) => {
    if (!aktiv.current) return;
    setFehler(fehlertext(grund));
    setPhase({ art: 'pin' });
  };

  const absenden = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    if (!anmeldung) return;
    const eingabe = wert;
    setWert('');
    setFehler(null);
    if (phase.art === 'pin') {
      setPhase({ art: 'sendet' });
      aufrufen('bankabruf_starten', { kontoId: anmeldung.kontoId, pin: eingabe, nurPruefen })
        .then(verarbeiten)
        .catch(fehlgeschlagen);
    } else if (phase.art === 'tan' && !phase.schritt.entkoppelt) {
      setPhase({ art: 'sendet' });
      aufrufen('bankabruf_tan', { tan: eingabe }).then(verarbeiten).catch(fehlgeschlagen);
    }
  };

  const abbrechen = () => {
    aktiv.current = false;
    setWert('');
    void aufrufen('bankabruf_abbrechen').catch(() => undefined);
    onAbbruch(berichte.current);
  };

  if (!anmeldung) return null;
  const tan = phase.art === 'tan' ? phase.schritt : null;
  const titel = tan ? tan.titel : anmeldung.titel;
  const mitFeld = phase.art === 'pin' || (tan !== null && !tan.entkoppelt);

  return (
    <dialog
      ref={fenster}
      className="fenster rueckfrage ba-fenster"
      aria-labelledby={`${k}-titel`}
      aria-describedby={`${k}-text`}
      data-bankabruf-dialog={phase.art}
      onCancel={(e) => {
        // Esc bricht ab, ohne ein Fenster dahinter zu schließen.
        e.preventDefault();
        e.stopPropagation();
        abbrechen();
      }}
    >
      <form onSubmit={absenden} noValidate>
        <h2 id={`${k}-titel`}>{titel}</h2>
        <p id={`${k}-text`} className="ba-fenster__text">
          {tan ? tan.text : anmeldung.text}
        </p>
        {tan && <p className="ba-fenster__verfahren">{tan.verfahren}</p>}
        {/* T4: Grafik der Bank (photoTAN, QR-Code). Der Kern hat geprüft, dass es PNG, JPEG oder GIF ist. */}
        {tan?.bild && (
          <img
            className="ba-fenster__grafik"
            src={`data:${tan.bild.medientyp};base64,${tan.bild.base64}`}
            alt="Grafik der Bank zum Scannen mit der TAN-App"
            data-tan-grafik
          />
        )}
        {tan?.hinweis && (
          <p className="hinweis hinweis--achtung" data-tan-hinweis>
            {tan.hinweis}
          </p>
        )}
        {phase.art === 'pin' && (
          <label className="feld" htmlFor={`${k}-feld`}>
            PIN fürs Online-Banking
            <input
              ref={feld}
              id={`${k}-feld`}
              className="eingabe"
              type="password"
              autoComplete="off"
              spellCheck={false}
              value={wert}
              onChange={(e) => setWert(e.target.value)}
            />
            <span className="feld__hilfe">
              {nurPruefen
                ? 'Die PIN wird nur für diese Prüfung verwendet und nicht gespeichert.'
                : 'Die PIN wird nur für diesen Abruf verwendet und nicht gespeichert.'}
            </span>
          </label>
        )}
        {tan && !tan.entkoppelt && (
          <label className="feld" htmlFor={`${k}-feld`}>
            TAN
            <input
              ref={feld}
              id={`${k}-feld`}
              className="eingabe"
              type="text"
              inputMode="numeric"
              autoComplete="off"
              spellCheck={false}
              value={wert}
              onChange={(e) => setWert(e.target.value)}
            />
          </label>
        )}
        {tan?.entkoppelt && (
          <p className="ba-fenster__warten" role="status">
            Wartet auf die Freigabe in der App …
          </p>
        )}
        {phase.art === 'sendet' && (
          <p className="ba-fenster__warten" role="status">
            Verbindung zur Bank …
          </p>
        )}
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
        <div className="fenster__knoepfe">
          <button ref={abbrechenKnopf} type="button" className="knopf" onClick={abbrechen}>
            Abbrechen
          </button>
          {mitFeld && (
            <button type="submit" className="knopf knopf--dunkel">
              {phase.art === 'pin' ? (nurPruefen ? 'Prüfen' : 'Abrufen') : 'TAN senden'}
            </button>
          )}
        </div>
      </form>
    </dialog>
  );
}
