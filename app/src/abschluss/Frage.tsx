import { useEffect, useId, useRef, useState } from 'react';

interface Eigenschaften {
  titel: string;
  text: string;
  /** Beschriftung des Knopfs, der die Frage bejaht. */
  ja: string;
  /** Mit Eingabefeld (z. B. „Grund“): Der Knopf geht erst, wenn etwas eingetragen ist. */
  feld?: string;
  /** Fehler aus dem Kern, der die Frage offen lässt. */
  fehler?: string | null;
  onJa: (eingabe: string) => void;
  onNein: () => void;
}

/** Echte Rückfrage in der Mitte. Esc oder „Abbrechen“ schließt ohne Folgen. */
export function Frage({ titel, text, ja, feld, fehler, onJa, onNein }: Eigenschaften) {
  const fenster = useRef<HTMLDialogElement>(null);
  const [eingabe, setEingabe] = useState('');
  const id = useId();

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) {
      element.showModal();
    }
  }, []);

  const fertig = feld === undefined || eingabe.trim() !== '';

  return (
    <dialog
      ref={fenster}
      className="fenster abschluss-frage"
      aria-labelledby={`${id}-titel`}
      onClose={onNein}
      data-abschluss-frage
    >
      <h2 id={`${id}-titel`}>{titel}</h2>
      <p>{text}</p>
      {feld !== undefined && (
        <div className="feld abschluss-frage__feld">
          <label htmlFor={`${id}-feld`}>{feld}</label>
          <input
            id={`${id}-feld`}
            className="eingabe"
            value={eingabe}
            onChange={(e) => setEingabe(e.target.value)}
            autoFocus
          />
        </div>
      )}
      {fehler && (
        <div className="hinweis hinweis--fehler abschluss-frage__fehler" role="alert">
          {fehler}
        </div>
      )}
      <div className="fenster__knoepfe reihe">
        <button type="button" className="knopf" onClick={onNein}>
          Abbrechen
        </button>
        <button type="button" className="knopf knopf--dunkel" disabled={!fertig} onClick={() => onJa(eingabe)}>
          {ja}
        </button>
      </div>
    </dialog>
  );
}
