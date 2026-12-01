import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import type { Kennzahl } from '../vertrag';
import { Hilfe } from '../teile/Hilfe';
import { KennzahlKarte, RechenwegPanel } from './RechenwegPanel';
import { TopfPanel } from './TopfPanel';

type Panel = { art: 'topf'; id: number | null } | { art: 'weg'; kennzahl: Kennzahl } | null;

/**
 * Plan › Rücklagen: Töpfe mit Ziel, Fälligkeit, reserviertem Betrag und dem, was je Einzahltermin noch fehlt.
 * Reserviertes Geld gilt nicht als frei. Alle Zahlen kommen fertig aus dem Kern.
 */
export function Ruecklagen() {
  const { daten, fehler } = useAnsicht('plan_ruecklagen');
  const [panel, setPanel] = useState<Panel>(null);

  const schliessen = useCallback(() => {
    setPanel((bisher) => {
      if (bisher?.art === 'topf' && bisher.id !== null) {
        const wahl = `[data-topf="${bisher.id}"]`;
        requestAnimationFrame(() => document.querySelector<HTMLElement>(wahl)?.focus());
      }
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
  const zeigeWeg = (kennzahl: Kennzahl) => setPanel({ art: 'weg', kennzahl });

  return (
    <>
      <section className="blatt-oben" aria-label="Kennzahlen">
        <KennzahlKarte kennzahl={daten.gebunden} onWeg={zeigeWeg} />
        {daten.frei && <KennzahlKarte kennzahl={daten.frei} onWeg={zeigeWeg} />}
        <span className="blatt-oben__aktionen">
          <Hilfe titel="Rücklagen">
            Wofür ist das Geld auf den Konten gedacht? Reserviertes zählt nicht als frei. Zeile anklicken öffnet die
            Rücklage zum Ansehen und Ändern.
          </Hilfe>
          <button type="button" className="knopf knopf--dunkel" onClick={() => setPanel({ art: 'topf', id: null })}>
            + Rücklage
          </button>
        </span>
      </section>

      {daten.konten
        .filter((konto) => !konto.gedeckt)
        .map((konto) => (
          <div key={konto.konto_id} className="hinweis hinweis--achtung" role="status">
            <span className="hinweis__titel">Achtung: </span>
            {konto.hinweis}
          </div>
        ))}

      <section className="karte schiebekasten" aria-label="Rücklagen">
        <div className="karte__kopf">
          <h2 className="karte__titel">Rücklagen</h2>
          <span className="karte__hinweis">Stand {daten.heute} · Name anklicken öffnet die Rücklage</span>
        </div>
        {daten.leer ? (
          <p className="karte__leer">
            Noch keine Rücklage. Legen Sie eine an, zum Beispiel für die Jahresversicherung, den Urlaub oder den
            Notgroschen.
          </p>
        ) : (
          <table className="vorschau-tabelle vorschau-tabelle--eng topf-tabelle">
            <thead>
              <tr>
                <th scope="col">Rücklage</th>
                <th scope="col">Konto</th>
                <th scope="col" className="rechts">
                  Reserviert
                </th>
                <th scope="col" className="rechts">
                  Ziel
                </th>
                <th scope="col">Fällig</th>
                <th scope="col" className="rechts">
                  Fehlt
                </th>
                <th scope="col" className="rechts">
                  Nötig je Termin
                </th>
                <th scope="col">Zuführung im Monat</th>
                <th scope="col">Stand</th>
              </tr>
            </thead>
            <tbody>
              {daten.toepfe.map((topf) => (
                <tr key={topf.id} data-gewaehlt={panel?.art === 'topf' && panel.id === topf.id}>
                  <th scope="row">
                    <button
                      type="button"
                      className="blatt__knopf"
                      data-topf={topf.id}
                      title="Rücklage ansehen und ändern"
                      onClick={() => setPanel({ art: 'topf', id: topf.id })}
                    >
                      {topf.name}
                    </button>
                    <span className="topf-art">{topf.art}</span>
                  </th>
                  <td className="leise">{topf.konto}</td>
                  <td className="rechts">
                    <span className="zahl fett" data-kennzahl={topf.reserviert.schluessel}>
                      {topf.reserviert.betrag.text}
                    </span>
                    {topf.ziel && (
                      <span className="topf-balken" aria-hidden="true">
                        <i style={{ width: `${topf.fortschritt_promille / 10}%` }} />
                      </span>
                    )}
                  </td>
                  <td className="rechts zahl">{topf.ziel?.text ?? '–'}</td>
                  <td className="zahl leise">{topf.faellig}</td>
                  <td className="rechts zahl">
                    {topf.fehlt ? <span data-kennzahl={topf.fehlt.schluessel}>{topf.fehlt.betrag.text}</span> : '–'}
                  </td>
                  <td className="rechts zahl">
                    {topf.je_termin ? (
                      <span data-kennzahl={topf.je_termin.schluessel}>{topf.je_termin.betrag.text}</span>
                    ) : (
                      '–'
                    )}
                  </td>
                  <td className="zahl leise">{topf.zufuehrung}</td>
                  <td>
                    <span className={`pille pille--${topf.zustand}`}>{topf.stand}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
      <p className="vorschau-fuss" style={{ borderTop: 0, padding: '0 2px' }}>
        {daten.hinweis}
      </p>

      {panel?.art === 'topf' && (
        <TopfPanel key={panel.id ?? 'neu'} ansicht={daten} topfId={panel.id} onSchliessen={schliessen} />
      )}
      {panel?.art === 'weg' && (
        <RechenwegPanel titel={panel.kennzahl.titel} kennzahlen={[panel.kennzahl]} onSchliessen={schliessen} />
      )}
    </>
  );
}
