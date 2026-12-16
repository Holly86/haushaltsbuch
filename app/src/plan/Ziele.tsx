import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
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
  // Der Rechenweg der Reserve nennt jede Rücklage der Art „Notfall“ – leer heißt: es gibt keine.
  const ohneRuecklage = notfall.reserve.rechenweg.length === 0;
  // Schritt 9 · K: Bis wann der Ausblick mit den Restschulden reicht (Text aus dem Kern).
  const ausblickBis = daten.ausblick.at(-1)?.monat ?? null;

  return (
    <>
      <section className="kennzahlen" aria-label="Kennzahlen">
        {daten.tragbare_rate && <KennzahlKarte kennzahl={daten.tragbare_rate} onWeg={zeigeWeg} />}
        {ohneRuecklage ? (
          // Leerer Zustand: noch keine Rücklage der Art „Notfall“ – ein Satz und der nächste Schritt.
          <div className="karte kennzahl ziele-leer" data-notfall="leer">
            <span className="kennzahl__kopf">
              <span className="kennzahl__titel">Notfallreserve</span>
            </span>
            <span className="ziele-leer__satz">Noch keine Rücklage für Notfälle angelegt.</span>
            <button
              type="button"
              className="knopf knopf--klein ziele-leer__knopf knopf--text knopf--weiter"
              onClick={() => springen({ seite: 'plan', reiter: 'rücklagen', id: null })}
            >
              Rücklage anlegen →
            </button>
          </div>
        ) : !notfall.reichweite ? (
          // Reserve da, aber keine festen Ausgaben im Plan: Betrag zeigen, Reichweite fehlt ehrlich.
          <div className="karte kennzahl" data-notfall="ohne-plan">
            <span className="kennzahl__kopf">
              <span className="kennzahl__titel">Notfallreserve</span>
            </span>
            <button
              type="button"
              className="kennzahl__wert kennzahl__wert--knopf zahl"
              data-kennzahl={notfall.reserve.schluessel}
              aria-label={`Notfallreserve ${notfall.reserve.betrag.text} – Wie gerechnet?`}
              title="Wie gerechnet?"
              onClick={() => zeigeWeg(notfall.reserve)}
            >
              {notfall.reserve.betrag.text}
            </button>
            {notfall.hinweis && <span className="kennzahl__unter">{notfall.hinweis}</span>}
            <button
              type="button"
              className="knopf knopf--klein ziele-leer__knopf knopf--text knopf--weiter"
              onClick={() => springen({ seite: 'plan', reiter: 'monatsblatt', id: null })}
            >
              Monatsblatt →
            </button>
          </div>
        ) : (
          // Wie eine Kennzahl-Kachel; die Reichweite in Monaten ist ein Text des Kerns ohne eigenen Kennzahl-Namen.
          <div className="karte kennzahl" data-notfall>
            <span className="kennzahl__kopf">
              <span className="kennzahl__titel">Notfallreserve reicht für</span>
            </span>
            <button
              type="button"
              className="kennzahl__wert kennzahl__wert--knopf zahl"
              aria-label={`Notfallreserve reicht für ${notfall.reichweite} – Wie gerechnet?`}
              title="Wie gerechnet?"
              onClick={() => setPanel({ titel: 'Notfallreserve', kennzahlen: [notfall.reserve, notfall.notwendig] })}
            >
              {notfall.reichweite}
            </button>
            <span className="kennzahl__unter">
              <span data-kennzahl={notfall.reserve.schluessel}>{notfall.reserve.betrag.text}</span> Reserve bei{' '}
              <span data-kennzahl={notfall.notwendig.schluessel}>{notfall.notwendig.betrag.text}</span> notwendigen
              Ausgaben im Monat
            </span>
            {notfall.ziel && <span className={`pille pille--${notfall.zustand}`}>{notfall.ziel}</span>}
            {notfall.hinweis && <span className="kennzahl__unter">{notfall.hinweis}</span>}
          </div>
        )}
      </section>

      <Abschnitt
        titel="Sparziele"
        offen
        merken="ziele.sparziele"
        status={<span className="pille pille--neutral">{daten.ziele.length}</span>}
        aktionen={
          <button
            type="button"
            className="knopf knopf--klein knopf--text knopf--weiter"
            onClick={() => springen({ seite: 'plan', reiter: 'rücklagen', id: null })}
          >
            Rücklagen →
          </button>
        }
        merkmale={{ 'aria-label': 'Sparziele' }}
      >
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
      </Abschnitt>

      {/* Warnungen zum Verlauf stehen außerhalb des zuklappbaren Abschnitts: immer sichtbar. */}
      {daten.verlauf_warnungen.map((w) => (
        <div key={w} data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten ziele-warnung" role="note" data-verlauf-warnung>
          {w}
        </div>
      ))}
      <Abschnitt
        titel="Vermögen und Schulden je Monatsende"
        merken="ziele.verlauf"
        kurz={
          ausblickBis
            ? `Guthaben, Schulden und Vermögen je Monatsende – gebucht, erwartet, Kredite bis ${ausblickBis}`
            : 'Guthaben, Schulden und Vermögen je Monatsende – gebucht und erwartet'
        }
        merkmale={{ 'aria-label': 'Vermögen und Schulden je Monatsende' }}
      >
        <div className="karte__kopf">
          <span className="karte__hinweis">Monat anklicken zeigt, wie gerechnet wurde.</span>
          <span className="legende">
            <span>
              <i className="verlauf-farbe--guthaben" /> Guthaben
            </span>
            <span>
              <i className="verlauf-farbe--schulden" /> Schulden
            </span>
          </span>
        </div>
        {daten.verlauf.length === 0 && <p className="karte__leer">Noch keine Monate mit Kontoständen.</p>}
        <div className="schiebekasten" hidden={daten.verlauf.length === 0}>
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
                  {zeile.markierungen.map((m) => (
                    <span key={m} className="verlauf-marke" data-verlauf-marke>
                      {m}
                    </span>
                  ))}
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
            {daten.ausblick.length > 0 && (
              <tr className="verlauf-trenner">
                <td colSpan={6}>{daten.ausblick_hinweis}</td>
              </tr>
            )}
            {daten.ausblick.map((zeile) => (
              <tr key={zeile.stichtag} data-ausblick>
                <th scope="row">
                  <button
                    type="button"
                    className="blatt__knopf"
                    title="Wie gerechnet?"
                    onClick={() => setPanel({ titel: `${zeile.monat} – wie gerechnet?`, kennzahlen: [zeile.schulden] })}
                  >
                    {zeile.monat}
                  </button>
                  {zeile.markierungen.map((m) => (
                    <span key={m} className="verlauf-marke" data-verlauf-marke>
                      {m}
                    </span>
                  ))}
                </th>
                <td className="rechts leise" title="Kontostände sagt die Vorschau nur zwölf Monate voraus">
                  –
                </td>
                <td className="rechts zahl" data-kennzahl={zeile.schulden.schluessel}>
                  {zeile.schulden.betrag.text}
                </td>
                <td className="rechts leise" title="Ohne Kontostände kein Vermögen">
                  –
                </td>
                <td className="verlauf-spalte" aria-hidden="true">
                  <span className="verlauf-balken" />
                  <span className="verlauf-balken">
                    <i className="verlauf-farbe--schulden" style={{ width: `${zeile.schulden_promille / 10}%` }} />
                  </span>
                </td>
                <td>
                  <span className="pille pille--neutral">Tilgungsplan</span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
        <p className="tabelle__fuss ziele-hinweis">{daten.verlauf_hinweis}</p>
      </Abschnitt>

      {panel && <RechenwegPanel titel={panel.titel} kennzahlen={panel.kennzahlen} onSchliessen={schliessen} />}
    </>
  );
}
