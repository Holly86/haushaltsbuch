// Reiter „Gegenstände“: Liste mit nächster Frist, Seitenpanel mit Einzelheiten (Mockup „Besitz“).
import { useCallback, useId, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { GegenstandFormular, LEERE_EINGABE } from './GegenstandFormular';
import { GegenstandPanel } from './GegenstandPanel';
import { Hilfe } from '../teile/Hilfe';
import { Seitenpanel } from '../teile/Seitenpanel';
import { SortKopf, useSortierung } from '../teile/Sortieren';
import type { GegenstandZeile } from '../vertrag/besitz';
import { FussSpeichern } from './Fuss';
import { datumSortierbar } from './sortieren';
import { melden } from '../teile/Meldungen';

type Panel = { art: 'gegenstand'; id: number } | { art: 'neu' } | null;

export function Gegenstaende({ startId }: { startId: number | null }) {
  const { daten, fehler } = useAnsicht('besitz_ansicht');
  const [panel, setPanel] = useState<Panel>(startId !== null ? { art: 'gegenstand', id: startId } : null);
  const gewaehlt = panel?.art === 'gegenstand' ? panel.id : null;
  const formId = useId();
  const { sortiert, sortierung, waehlen } = useSortierung<GegenstandZeile>(daten?.gegenstaende ?? [], {
    name: (g) => g.name,
    gekauft: (g) => datumSortierbar(g.gekauft),
    preis: (g) => g.preis?.cent ?? null,
    frist: (g) => g.frist_bis,
  });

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
          <div className="bz-leiste">
            <span className="karte__hinweis">
              Zeile anklicken öffnet den Gegenstand.{' '}
              <Hilfe titel="Fristen">{daten.fuss}</Hilfe>
            </span>
            {!daten.nur_lesen && (
              <button type="button" className="knopf knopf--haupt bz-leiste__rechts" onClick={() => setPanel({ art: 'neu' })}>
                + Gegenstand erfassen
              </button>
            )}
          </div>
          <div className="spalten">
            <section className="karte spalten__breit schiebekasten" aria-label="Gegenstände">
              <div className="tabelle bz-tabelle">
                <div className="tabelle__kopf">
                  <SortKopf spalte="name" sortierung={sortierung} onWahl={waehlen}>
                    Gegenstand
                  </SortKopf>
                  <SortKopf spalte="gekauft" sortierung={sortierung} onWahl={waehlen}>
                    Gekauft
                  </SortKopf>
                  <SortKopf spalte="preis" sortierung={sortierung} onWahl={waehlen} rechts>
                    Preis
                  </SortKopf>
                  <SortKopf spalte="frist" sortierung={sortierung} onWahl={waehlen}>
                    Nächste Frist
                  </SortKopf>
                </div>
                {daten.gegenstaende.length === 0 && <p className="karte__leer">{daten.leer}</p>}
                {sortiert.map((g) => (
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

              </div>
            </section>

            {panel?.art === 'gegenstand' && (
              <GegenstandPanel key={panel.id} id={panel.id} onSchliessen={schliessen} />
            )}
            {panel?.art === 'neu' && (
              <Seitenpanel
                titel="Gegenstand erfassen"
                onSchliessen={schliessen}
                fuss={<FussSpeichern formId={formId} onAbbrechen={schliessen} />}
              >
                <GegenstandFormular
                  start={LEERE_EINGABE}
                  formId={formId}
                  onFertig={(id) => {
                    // Schließen und melden; „Ansehen →“ öffnet den neuen Gegenstand (Beleg, Garantie …).
                    schliessen();
                    melden(
                      'Gegenstand erfasst.',
                      'gut',
                      id > 0 ? { text: 'Ansehen →', tun: () => setPanel({ art: 'gegenstand', id }) } : undefined,
                    );
                  }}
                />
              </Seitenpanel>
            )}
          </div>
        </>
      )}
    </>
  );
}
