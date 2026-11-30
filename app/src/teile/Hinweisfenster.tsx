import { useEffect, useRef } from 'react';

interface Eigenschaften {
  titel: string;
  text: string;
  onSchliessen: () => void;
}

/** Kleines Fenster in der Mitte, z. B. für „folgt später“. Esc oder „In Ordnung“ schließt. */
export function Hinweisfenster({ titel, text, onSchliessen }: Eigenschaften) {
  const fenster = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) {
      element.showModal();
    }
  }, []);

  return (
    <dialog ref={fenster} className="fenster" aria-labelledby="fenster-titel" onClose={onSchliessen}>
      <h2 id="fenster-titel">{titel}</h2>
      <p>{text}</p>
      <div className="fenster__knoepfe">
        <button type="button" className="knopf knopf--dunkel" onClick={onSchliessen}>
          In Ordnung
        </button>
      </div>
    </dialog>
  );
}
