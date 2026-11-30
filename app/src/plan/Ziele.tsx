import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { springen } from '../springen';
import type { Kennzahl } from '../vertrag';
import { KennzahlKarte, RechenwegPanel } from './RechenwegPanel';

interface Panel {
  titel: string;
  kennzahlen: Kennzahl[];
}

/**
 * Plan › Ziele: tragbare Sparrate, Sparziele mit Zieldatum, Reichweite der Notfallreserve und der
 * Vermögens- und Schuldenverlauf je Monatsende. Alle Zahlen und Sätze kommen fertig aus dem Kern.
 */
export function Ziele() {
  const { daten, fehler } = useAnsicht('plan_ziele');
  const [panel, setPanel] = useState<Panel | null>(null);
  const schliessen = useCallback(() => setPanel(null), []);

  if (!daten) {
    return fehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    ) : null;
  }
  const zeigeWeg = (kennzahl: Kennzahl) => setPanel({ titel: kennzahl.titel, kennzahlen: [kennzahl] });
  const notfall = daten.notfall;

  return (
    <>
      <section className="kennzahlen" aria-label="Kennzahlen">
        {daten.tragbare_rate && <KennzahlKarte kennzahl={daten.tragbare_rate} onWeg={zeigeWeg} />}
        <div className="karte kennzahl" data-notfall>
          <span className="kennzahl__titel">Notfallreserve reicht für</span>
          <span className="kennzahl__wert zahl">{notfall.reichweite || '–'}</span>
          <span className="kennzahl__titel">
            <span data-kennzahl={notfall.reserve.schluessel}>{notfall.reserve.betrag.text}</span> Reserve bei{' '}
            <span data-kennzahl={notfall.notwendig.schluessel}>{notfall.notwendig.betrag.text}</span> notwendigen
            Ausgaben im Monat
          </span>
          {notfall.ziel && <span className={`pille pille--${notfall.zustand}`}>{notfall.ziel}</span>}
          {notfall.hinweis && <span className="kennzahl__titel">{notfall.hinweis}</span>}
          <button
            type="button"
            className="knopf knopf--klein"
            onClick={() => setPanel({ titel: 'Notfallreserve', kennzahlen: [notfall.reserve, notfall.notwendig] })}
          >
            Wie gerechnet?
          </button>
        </div>
      </section>

      <section className="karte" aria-label="Sparziele">
        <div className="karte__kopf">
          <h2 className="karte__titel">Sparziele</h2>
          <button type="button" className="knopf" onClick={() => springen({ seite: 'plan', reiter: 'rücklagen', id: null })}>
            Rücklagen →
          </button>
        </div>
        {daten.ziele.length === 0 && (
          <p className="karte__leer">Noch kein Sparziel. Jede Rücklage mit einem Zielbetrag erscheint hier.</p>
        )}
        {daten.ziele.map((ziel) => (
          <div key={ziel.topf_id} className="ziel-zeile" data-ziel={ziel.topf_id}>
            <div className="ziel-zeile__kopf">
              <strong>{ziel.name}</strong>
              <span className="zahl">
                <span className="fett" data-kennzahl={ziel.reserviert.schluessel}>
                  {ziel.reserviert.betrag.text}
                </span>{' '}
                von {ziel.ziel.text}
              </span>
            </div>
            <span className="topf-balken topf-balken--breit" aria-hidden="true">
              <i style={{ width: `${ziel.fortschritt_promille / 10}%` }} />
            </span>
            <span className={ziel.zustand === 'achtung' ? 'ziel-zeile__achtung' : undefined}>{ziel.mit_zufuehrung}</span>
            {ziel.mit_tragbarer_rate && <span className="leise">{ziel.mit_tragbarer_rate}</span>}
          </div>
        ))}
      </section>

      <section className="karte schiebekasten" aria-label="Vermögen und Schulden je Monatsende">
        <div className="karte__kopf">
          <h2 className="karte__titel">Vermögen und Schulden je Monatsende</h2>
          <span className="legende">
            <span>
              <i className="verlauf-farbe--guthaben" /> Guthaben
            </span>
            <span>
              <i className="verlauf-farbe--schulden" /> Schulden
            </span>
          </span>
        </div>
        <table className="vorschau-tabelle vorschau-tabelle--eng">
          <thead>
            <tr>
              <th scope="col">Monat</th>
              <th scope="col" className="rechts">
                Guthaben
              </th>
              <th scope="col" className="rechts">
                Schulden
              </th>
              <th scope="col" className="rechts">
                Vermögen
              </th>
              <th scope="col" className="verlauf-spalte">
                <span className="nur-vorlesen">Verlauf</span>
              </th>
              <th scope="col">Herkunft</th>
            </tr>
          </thead>
          <tbody>
            {daten.verlauf.map((zeile) => (
              <tr key={zeile.stichtag}>
                <th scope="row">
                  <button
                    type="button"
                    className="blatt__knopf"
                    title="Wie gerechnet?"
                    onClick={() =>
                      setPanel({
                        titel: `${zeile.monat} – wie gerechnet?`,
                        kennzahlen: [zeile.vermoegen, zeile.guthaben, zeile.schulden],
                      })
                    }
                  >
                    {zeile.monat}
                  </button>
                </th>
                <td className="rechts zahl" data-kennzahl={zeile.guthaben.schluessel}>
                  {zeile.guthaben.betrag.text}
                </td>
                <td className="rechts zahl" data-kennzahl={zeile.schulden.schluessel}>
                  {zeile.schulden.betrag.text}
                </td>
                <td className="rechts zahl fett" data-kennzahl={zeile.vermoegen.schluessel}>
                  {zeile.vermoegen.betrag.text}
                </td>
                <td className="verlauf-spalte" aria-hidden="true">
                  <span className="verlauf-balken">
                    <i className="verlauf-farbe--guthaben" style={{ width: `${zeile.guthaben_promille / 10}%` }} />
                  </span>
                  <span className="verlauf-balken">
                    <i className="verlauf-farbe--schulden" style={{ width: `${zeile.schulden_promille / 10}%` }} />
                  </span>
                </td>
                <td>
                  <span className={`pille pille--${zeile.herkunft === 'gebucht' ? 'gut' : 'neutral'}`}>
                    {zeile.herkunft}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <p className="vorschau-fuss" style={{ borderTop: 0, padding: '0 2px' }}>
        {daten.verlauf_hinweis}
      </p>

      {panel && <RechenwegPanel titel={panel.titel} kennzahlen={panel.kennzahlen} onSchliessen={schliessen} />}
    </>
  );
}
