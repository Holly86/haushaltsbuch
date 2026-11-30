// AP4 · „+ Neu“: von überall etwas von Hand anlegen (docs/PLAN-SCHRITT-1.md). Nur AP4 ändert diese Datei.
// Mittiges Fenster. Erst wählen (Buchung, Umbuchung / Bargeld abheben, Konto; Weiteres „folgt“),
// dann das passende Formular. Esc schließt.
import { useEffect, useRef, useState } from 'react';
import { useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { BuchungFormular } from '../aufgaben/BuchungFormular';
import { KontoFormular } from '../aufgaben/KontoFormular';
import { UmbuchungFormular } from '../aufgaben/UmbuchungFormular';

interface Eigenschaften {
  onSchliessen: () => void;
}

export function NeuDialog({ onSchliessen }: Eigenschaften) {
  const fenster = useRef<HTMLDialogElement>(null);
  const neu = useAnsicht('neu_ansicht');
  const verwaltung = useAnsicht('konten_verwaltung');
  const [wahl, setWahl] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) {
      element.showModal();
    }
  }, []);

  const eintrag = neu.daten?.eintraege.find((e) => e.kennung === wahl) ?? null;
  const titel = eintrag ? `Neu: ${eintrag.text}` : 'Neu anlegen';

  const zurueck = () => {
    const vorher = wahl;
    setWahl(null);
    requestAnimationFrame(() => {
      fenster.current?.querySelector<HTMLElement>(`[data-neu="${vorher ?? ''}"]`)?.focus();
    });
  };

  return (
    <dialog
      ref={fenster}
      className="fenster neu-fenster"
      aria-labelledby="neu-titel"
      onClose={onSchliessen}
      data-neu-dialog
    >
      <div className="neu-fenster__kopf">
        <h2 id="neu-titel">{titel}</h2>
        <button type="button" className="knopf knopf--symbol" aria-label="Schließen" title="Schließen" onClick={onSchliessen}>
          ×
        </button>
      </div>

      <div className="neu-fenster__inhalt">
        {neu.fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {neu.fehler}
          </div>
        )}

        {neu.daten && wahl === null && (
          <>
            {meldung && (
              <div className="hinweis hinweis--gut" role="status" data-meldung="gut">
                {meldung}
              </div>
            )}
            <div className="neu-auswahl" role="group" aria-label="Was anlegen?">
              {neu.daten.eintraege.map((e, i) => (
                <button
                  key={e.kennung}
                  type="button"
                  className="neu-auswahl__knopf"
                  data-neu={e.kennung}
                  disabled={!e.verfuegbar}
                  title={e.verfuegbar ? undefined : 'folgt'}
                  autoFocus={i === 0}
                  onClick={() => {
                    setMeldung(null);
                    setWahl(e.kennung);
                  }}
                >
                  <span className="neu-auswahl__name">{e.text}</span>
                  <span className="neu-auswahl__erklaerung">{e.verfuegbar ? e.erklaerung : 'folgt'}</span>
                </button>
              ))}
            </div>
          </>
        )}

        {neu.daten && wahl === 'buchung' && (
          <BuchungFormular ansicht={neu.daten} onZurueck={zurueck} onFertig={onSchliessen} />
        )}
        {neu.daten && wahl === 'umbuchung' && (
          <UmbuchungFormular ansicht={neu.daten} onZurueck={zurueck} onFertig={onSchliessen} />
        )}
        {wahl === 'konto' && verwaltung.daten && (
          <KontoFormular
            verwaltung={verwaltung.daten}
            id={null}
            start={verwaltung.daten.neu}
            zurueckText="Zurück"
            onZurueck={zurueck}
            onGespeichert={(text) => {
              setMeldung(text);
              setWahl(null);
            }}
          />
        )}
      </div>
    </dialog>
  );
}
