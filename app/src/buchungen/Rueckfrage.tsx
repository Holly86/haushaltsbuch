import { useEffect, useRef } from 'react';

interface Eigenschaften {
  titel: string;
  text: string;
  ja: string;
  onJa: () => void;
  onNein: () => void;
}

/** Echte Rückfrage in der Mitte („Wirklich löschen?“). Esc oder „Abbrechen“ schließt ohne Folgen. */
export function Rueckfrage({ titel, text, ja, onJa, onNein }: Eigenschaften) {
  const fenster = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) element.showModal();
  }, []);

  return (
    <dialog ref={fenster} className="fenster" aria-labelledby="bu-rueckfrage-titel" onClose={onNein}>
      <h2 id="bu-rueckfrage-titel">{titel}</h2>
      <p>{text}</p>
      <div className="fenster__knoepfe reihe">
        <button type="button" className="knopf" onClick={onNein}>
          Abbrechen
        </button>
        <button type="button" className="knopf knopf--dunkel" onClick={onJa}>
          {ja}
        </button>
      </div>
    </dialog>
  );
}
