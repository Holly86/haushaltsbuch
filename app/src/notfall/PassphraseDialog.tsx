// T5 · Rückfrage mittig: Passphrase für die Ansichtsfassung erneut eingeben.
// Die Passphrase bleibt nur, bis sie gesendet ist, im Feld; gespeichert wird sie nirgends.
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { alsFehlermeldung, aufrufen } from '../api';

interface Eigenschaften {
  /** Gespeichert: fertiger Meldungstext aus dem Kern. */
  onFertig: (meldung: string) => void;
  /** Abgebrochen (auch im Speichern-Dialog von Windows). */
  onAbbruch: () => void;
}

export function PassphraseDialog({ onFertig, onAbbruch }: Eigenschaften) {
  const k = useId();
  const fenster = useRef<HTMLDialogElement>(null);
  const feld = useRef<HTMLInputElement>(null);
  const [wert, setWert] = useState('');
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) element.showModal();
    feld.current?.focus();
  }, []);

  const absenden = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    if (beschaeftigt) return;
    if (wert === '') {
      setFehler('Bitte die Passphrase eingeben.');
      feld.current?.focus();
      return;
    }
    setBeschaeftigt(true);
    setFehler(null);
    try {
      const meldung = await aufrufen('notfall_speichern', { passphrase: wert });
      setWert('');
      if (meldung === null) onAbbruch();
      else onFertig(meldung);
    } catch (grund) {
      const f = alsFehlermeldung(grund);
      setFehler(
        f.art === 'falsche_passphrase'
          ? 'Die Passphrase stimmt nicht. Es ist dieselbe wie zum Öffnen des Haushalts.'
          : f.text,
      );
      setBeschaeftigt(false);
      feld.current?.select();
    }
  };

  return (
    <dialog
      ref={fenster}
      className="fenster nf-fenster"
      aria-labelledby={`${k}-titel`}
      aria-describedby={`${k}-text`}
      data-notfall-dialog
      onCancel={(e) => {
        // Esc bricht ab, ohne ein Fenster dahinter zu schließen.
        e.preventDefault();
        e.stopPropagation();
        if (!beschaeftigt) onAbbruch();
      }}
    >
      <form onSubmit={absenden} noValidate>
        <h2 id={`${k}-titel`}>Ansichtsfassung speichern</h2>
        <p id={`${k}-text`} className="nf-fenster__text">
          Die Datei wird mit der Passphrase des Haushalts verschlüsselt. Mit derselben Passphrase lässt sie sich
          später im Browser öffnen. Bitte zur Bestätigung noch einmal eingeben.
        </p>
        <label className="feld" htmlFor={`${k}-feld`}>
          Passphrase des Haushalts
          <input
            ref={feld}
            id={`${k}-feld`}
            className="eingabe"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={wert}
            disabled={beschaeftigt}
            onChange={(e) => setWert(e.target.value)}
          />
          <span className="klein leise">Die Passphrase wird nur für diese Datei verwendet und nicht gespeichert.</span>
        </label>
        {beschaeftigt && (
          <p className="klein leise" role="status" style={{ margin: 0 }}>
            Wird verschlüsselt …
          </p>
        )}
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
        <div className="fenster__knoepfe">
          <button type="button" className="knopf" disabled={beschaeftigt} onClick={onAbbruch}>
            Abbrechen
          </button>
          <button type="submit" className="knopf knopf--dunkel" disabled={beschaeftigt}>
            Speichern …
          </button>
        </div>
      </form>
    </dialog>
  );
}
