// AP4 · Echte Rückfrage mittig („Wirklich …?“). Esc oder „Abbrechen“ bricht ab.
import { useEffect, useRef } from 'react';
import './aufgaben.css';

interface Eigenschaften {
  titel: string;
  text: string;
  /** Beschriftung des bestätigenden Knopfs, z. B. „Trotzdem speichern“. */
  ja: string;
  onJa: () => void;
  onAbbrechen: () => void;
}

export function Rueckfrage({ titel, text, ja, onJa, onAbbrechen }: Eigenschaften) {
  const fenster = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) {
      element.showModal();
    }
  }, []);

  return (
    <dialog
      ref={fenster}
      className="fenster rueckfrage"
      aria-labelledby="rueckfrage-titel"
      aria-describedby="rueckfrage-text"
      data-rueckfrage
      onCancel={(ereignis) => {
        // Esc: nur diese Rückfrage schließen, nicht ein Fenster dahinter.
        ereignis.preventDefault();
        ereignis.stopPropagation();
        onAbbrechen();
      }}
    >
      <h2 id="rueckfrage-titel">{titel}</h2>
      <p id="rueckfrage-text">{text}</p>
      <div className="fenster__knoepfe">
        <button type="button" className="knopf" onClick={onAbbrechen}>
          Abbrechen
        </button>
        <button type="button" className="knopf knopf--dunkel" onClick={onJa} autoFocus>
          {ja}
        </button>
      </div>
    </dialog>
  );
}
