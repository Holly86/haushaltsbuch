// AP4 · „+ Neu“: von überall etwas von Hand anlegen (docs/PLAN-SCHRITT-1.md). Nur AP4 ändert diese Datei.
// Mittiger Dialog (teile/Dialog: dunkle Titelleiste, roter Strich). Erst wählen (Buchung,
// Umbuchung / Bargeld abheben, Konto; Weiteres „folgt“), dann das passende Formular. Esc schließt.
import { useRef, useState } from 'react';
import { useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { BuchungFormular } from '../aufgaben/BuchungFormular';
import { KontoFormular } from '../aufgaben/KontoFormular';
import { UmbuchungFormular } from '../aufgaben/UmbuchungFormular';
import { Dialog } from './Dialog';

interface Eigenschaften {
  onSchliessen: () => void;
}

export function NeuDialog({ onSchliessen }: Eigenschaften) {
  const inhalt = useRef<HTMLDivElement>(null);
  const neu = useAnsicht('neu_ansicht');
  const verwaltung = useAnsicht('konten_verwaltung');
  const [wahl, setWahl] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);

  const eintrag = neu.daten?.eintraege.find((e) => e.kennung === wahl) ?? null;
  const titel = eintrag ? `Neu: ${eintrag.text}` : 'Neu anlegen';

  const zurueck = () => {
    const vorher = wahl;
    setWahl(null);
    requestAnimationFrame(() => {
      inhalt.current?.querySelector<HTMLElement>(`[data-neu="${vorher ?? ''}"]`)?.focus();
    });
  };

  return (
    <Dialog
      titel={titel}
      untertitel={eintrag ? 'Neu anlegen' : 'Von Hand etwas Neues anlegen'}
      onSchliessen={onSchliessen}
      merkmale={{ 'data-neu-dialog': '' }}
    >
      <div className="neu-fenster__inhalt" ref={inhalt}>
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
    </Dialog>
  );
}
