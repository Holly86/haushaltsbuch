// Reiter „Gegenstände“: Liste mit nächster Frist, Seitenpanel mit Einzelheiten (Mockup „Besitz“).
import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { GegenstandFormular, LEERE_EINGABE } from './GegenstandFormular';
import { GegenstandPanel } from './GegenstandPanel';
import { Seitenpanel } from '../teile/Seitenpanel';

type Panel = { art: 'gegenstand'; id: number } | { art: 'neu' } | null;

export function Gegenstaende({ startId }: { startId: number | null }) {
  const { daten, fehler } = useAnsicht('besitz_ansicht');
  const [panel, setPanel] = useState<Panel>(startId !== null ? { art: 'gegenstand', id: startId } : null);
  const gewaehlt = panel?.art === 'gegenstand' ? panel.id : null;

  const schliessen = useCallback(() => {
    const zurueck = gewaehlt;
    setPanel(null);
    if (zurueck !== null) {
      requestAnimationFrame(() => {
        document.querySelector<HTMLElement>(`[data-gegenstand-zeile="${zurueck}"]`)?.focus();
      });
    }
  }, [gewaehlt]);

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <>
          {!daten.nur_lesen && (
            <div className="bz-leiste">
              <button type="button" className="knopf bz-leiste__rechts" onClick={() => setPanel({ art: 'neu' })}>
                + Gegenstand erfassen
              </button>
            </div>
          )}
          <div className="spalten">
            <section className="karte spalten__breit schiebekasten" aria-label="Gegenstände">
              <div className="tabelle bz-tabelle">
                <div className="tabelle__kopf" aria-hidden="true">
                  <span>Gegenstand</span>
                  <span>Gekauft</span>
                  <span className="rechts">Preis</span>
                  <span>Nächste Frist</span>
                </div>
                {daten.gegenstaende.length === 0 && <p className="karte__leer">{daten.leer}</p>}
                {daten.gegenstaende.map((g) => (
                  <button
                    key={g.id}
                    type="button"
                    className="tabellenzeile"
                    data-gegenstand-zeile={g.id}
                    aria-expanded={g.id === gewaehlt}
                    onClick={() => setPanel({ art: 'gegenstand', id: g.id })}
                  >
                    <span>
                      <span className="tabellenzeile__name">{g.name}</span>
                      <span className="tabellenzeile__unter">{g.unter}</span>
                    </span>
                    <span className="zahl bz-gekauft">{g.gekauft}</span>
                    <span className="zahl rechts fett">{g.preis?.text ?? '–'}</span>
                    <span className={`pille pille--${g.frist.ton}`}>{g.frist.text}</span>
                  </button>
                ))}
                <p className="tabelle__fuss" style={{ paddingTop: 12 }}>
                  {daten.fuss}
                </p>
              </div>
            </section>

            {panel?.art === 'gegenstand' && (
              <GegenstandPanel key={panel.id} id={panel.id} onSchliessen={schliessen} />
            )}
            {panel?.art === 'neu' && (
              <Seitenpanel titel="Gegenstand erfassen" onSchliessen={schliessen}>
                <GegenstandFormular
                  start={LEERE_EINGABE}
                  onFertig={(id) => setPanel({ art: 'gegenstand', id })}
                  onAbbrechen={schliessen}
                />
              </Seitenpanel>
            )}
          </div>
        </>
      )}
    </>
  );
}
