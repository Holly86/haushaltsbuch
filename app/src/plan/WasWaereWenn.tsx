import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { springen } from '../springen';
import type { Kennzahl } from '../vertrag';
import type { SzenarioEingabe } from '../vertrag/plan';
import { Leisten } from './Leisten';
import { RechenwegPanel } from './RechenwegPanel';
import { SzenarioFrage } from './SzenarioFrage';
import { SzenarioPanel } from './SzenarioPanel';

const NEU: SzenarioEingabe = { id: null, name: '', aenderungen: [] };

/**
 * Plan › Was wäre wenn: links „Leisten wir uns das?“, rechts die gespeicherten Szenarien mit ihrer Wirkung in
 * Sätzen. Ein Szenario ändert den Plan nie von selbst.
 */
export function WasWaereWenn() {
  const { daten, fehler } = useAnsicht('plan_szenarien');
  const [panel, setPanel] = useState<SzenarioEingabe | null>(null);
  const [weg, setWeg] = useState<Kennzahl | null>(null);

  const schliessen = useCallback(() => {
    setPanel((bisher) => {
      const wahl = bisher?.id != null ? `[data-szenario="${bisher.id}"]` : '[data-szenario="neu"]';
      requestAnimationFrame(() => document.querySelector<HTMLElement>(wahl)?.focus());
      return null;
    });
  }, []);

  if (!daten) {
    return fehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    ) : null;
  }
  if (daten.leer) {
    return (
      <section className="karte">
        <p className="karte__leer">
          Zum Durchspielen braucht es einen Plan: Legen Sie im Monatsblatt Gehälter, feste Ausgaben und Budgets an.
        </p>
      </section>
    );
  }

  return (
    <>
      {/* Schritt 8 · P: Frage in Klartext → Szenario aus dem festen Vorrat (KI oder Stichworte), gerechnet im Kern. */}
      <SzenarioFrage ansicht={daten} onAnpassen={setPanel} onWeg={setWeg} />
      <div className="spalten">
        <div className="spalten__breit">
          <Leisten vorbelegung={daten.leisten} konten={daten.auswahl.konten} />
        </div>
        <div className="spalten__schmal">
          <section className="karte" aria-label="Szenarien">
            <div className="karte__kopf">
              <h2 className="karte__titel">Was wäre, wenn …</h2>
              <button type="button" className="knopf knopf--dunkel" data-szenario="neu" onClick={() => setPanel(NEU)}>
                + Szenario
              </button>
            </div>
            {daten.gespeichert.length === 0 && (
              <p className="karte__leer">
                Noch kein Szenario gespeichert. Spielen Sie durch, was passiert, wenn ein Eingang später kommt, ein
                Posten wegfällt oder Sie mehr sparen.
              </p>
            )}
            {daten.gespeichert.map((s) => (
              <button
                key={s.eingabe.id}
                type="button"
                className="szenario-zeile"
                data-szenario={s.eingabe.id}
                onClick={() => setPanel(s.eingabe)}
              >
                <strong>{s.eingabe.name} →</strong>
                <ul>
                  {s.ergebnis.aenderungen.map((satz, nummer) => (
                    <li key={nummer}>{satz}</li>
                  ))}
                </ul>
                {s.ergebnis.saetze.map((satz, nummer) => (
                  <span key={nummer}>{satz}</span>
                ))}
                <span>
                  <span className={`pille pille--${s.ergebnis.zustand}`}>{s.ergebnis.bewertung}</span>{' '}
                  <span className="pille pille--info">simuliert</span>
                </span>
              </button>
            ))}
            <div className="karte__inhalt">
              <button
                type="button"
                className="knopf knopf--text knopf--weiter"
                onClick={() => springen({ seite: 'geld', reiter: 'vorschau', id: null })}
              >
                Zur echten Vorschau →
              </button>
            </div>
          </section>
          <p className="vorschau-fuss" style={{ borderTop: 0, padding: '0 2px' }}>
            {daten.hinweis}
          </p>
        </div>
      </div>

      {panel && (
        <SzenarioPanel
          key={panel.id ?? `neu-${panel.aenderungen.length}-${panel.name}`}
          ansicht={daten}
          start={panel}
          onSchliessen={schliessen}
        />
      )}
      {weg && <RechenwegPanel titel={weg.titel} kennzahlen={[weg]} onSchliessen={() => setWeg(null)} />}
    </>
  );
}
