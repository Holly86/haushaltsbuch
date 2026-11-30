import { Fragment, useCallback, useState, type KeyboardEvent } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import type { BetragFrage, Blattzeile } from '../vertrag/plan';
import { BuchungenPanel } from './BuchungenPanel';
import { useGeladen } from './laden';
import { PostenPanel } from './PostenPanel';

type Panel = { art: 'posten'; id: number | null } | { art: 'buchungen'; id: number } | null;

interface Frage {
  zeile: Blattzeile;
  betrag: string;
  frage: BetragFrage;
}

/**
 * Das Monatsblatt: Plan, Ist, offen und Abweichung je Planposten. Sieht aus wie eine ruhige Ansicht;
 * ein Klick auf den Planbetrag macht daraus ein Eingabefeld. Alle Zahlen kommen fertig aus dem Kern.
 */
export function Monatsblatt() {
  const [monat, setMonat] = useState<string | null>(null);
  const { daten: blatt, fehler: ladefehler } = useGeladen(
    () => aufrufen('plan_monatsblatt', { monat }),
    monat ?? 'laufend',
  );
  const [panel, setPanel] = useState<Panel>(null);
  const [bearbeiten, setBearbeiten] = useState<{ id: number; wert: string } | null>(null);
  const [frage, setFrage] = useState<Frage | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);

  const wechseln = (ziel: string | null) => {
    setPanel(null);
    setBearbeiten(null);
    setFrage(null);
    setFehler(null);
    setMeldung(null);
    setMonat(ziel);
  };

  const panelSchliessen = useCallback(() => {
    setPanel((bisher) => {
      if (bisher && bisher.id !== null) {
        const wahl = `[data-plan-${bisher.art}="${bisher.id}"]`;
        requestAnimationFrame(() => document.querySelector<HTMLElement>(wahl)?.focus());
      }
      return null;
    });
  }, []);

  /** Eingabe fertig: Der Kern liest den Betrag und formuliert die Rückfrage. */
  const eingabeFertig = (zeile: Blattzeile) => {
    if (!bearbeiten || !blatt) return;
    const betrag = bearbeiten.wert;
    if (betrag.trim() === zeile.plan_eingabe) {
      setBearbeiten(null);
      return;
    }
    setFehler(null);
    aufrufen('plan_betrag_frage', { id: zeile.posten_id, monat: blatt.monat, betrag })
      .then((antwort) => {
        setBearbeiten(null);
        setFrage(antwort.unveraendert ? null : { zeile, betrag, frage: antwort });
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const aendern = (dauerhaft: boolean) => {
    if (!frage || !blatt) return;
    aufrufen('plan_betrag_aendern', {
      id: frage.zeile.posten_id,
      monat: blatt.monat,
      betrag: frage.betrag,
      dauerhaft,
    })
      .then(() => {
        setFrage(null);
        datenGeaendert();
        if (!imProgramm) setMeldung('Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.');
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const beiTaste = (ereignis: KeyboardEvent<HTMLInputElement>, zeile: Blattzeile) => {
    if (ereignis.key === 'Enter') {
      ereignis.preventDefault();
      eingabeFertig(zeile);
    } else if (ereignis.key === 'Escape') {
      // Nur das Eingabefeld schließen, nicht ein offenes Seitenpanel.
      ereignis.stopPropagation();
      ereignis.nativeEvent.stopImmediatePropagation();
      setBearbeiten(null);
      setFehler(null);
    }
  };

  return (
    <>
      <div className="plan-leiste">
        <button
          type="button"
          className="knopf plan-knopf-eckig"
          aria-label="Monat zurück"
          title="Monat zurück"
          disabled={!blatt}
          onClick={() => blatt && wechseln(blatt.vorher)}
        >
          ‹
        </button>
        <h2 className="plan-leiste__monat" aria-live="polite">
          {blatt?.titel ?? ''}
        </h2>
        <button
          type="button"
          className="knopf plan-knopf-eckig"
          aria-label="Monat vor"
          title="Monat vor"
          disabled={!blatt}
          onClick={() => blatt && wechseln(blatt.nachher)}
        >
          ›
        </button>
        {blatt && !blatt.laufend && (
          <button type="button" className="knopf" onClick={() => wechseln(null)}>
            Laufender Monat
          </button>
        )}
        <span className="plan-leiste__hinweis">
          Planbeträge ändern Sie mit einem Klick auf den Betrag. Ist-Werte kommen nur aus Buchungen.
        </span>
        <button
          type="button"
          className="knopf knopf--dunkel"
          disabled={!blatt}
          onClick={() => setPanel({ art: 'posten', id: null })}
        >
          + Planposten
        </button>
      </div>

      {(ladefehler || fehler) && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler ?? ladefehler}
        </div>
      )}
      {meldung && (
        <div className="hinweis hinweis--info" role="status">
          {meldung}
        </div>
      )}

      {blatt && (
        <section className="karte schiebekasten" aria-label={`Monatsblatt ${blatt.titel}`}>
          {blatt.leer ? (
            <p className="karte__leer">
              Für diesen Monat ist noch nichts geplant. Mit „+ Planposten“ legen Sie Gehälter, feste Ausgaben,
              Budgets und Umbuchungen an.
            </p>
          ) : (
            <table className="blatt">
              <thead>
                <tr>
                  <th scope="col">Posten</th>
                  <th scope="col">Konto</th>
                  <th scope="col">Fällig</th>
                  <th scope="col" className="rechts">
                    Plan
                  </th>
                  <th scope="col" className="rechts">
                    Ist
                  </th>
                  <th scope="col" className="rechts">
                    Offen
                  </th>
                  <th scope="col" className="rechts">
                    Abweichung
                  </th>
                  <th scope="col">Stand</th>
                </tr>
              </thead>
              <tbody>
                {blatt.gruppen.map((gruppe) => (
                  <Fragment key={gruppe.kennung}>
                    <tr className="blatt__gruppe">
                      <th scope="rowgroup" colSpan={3}>
                        {gruppe.titel}
                      </th>
                      <td className="rechts zahl" data-kennzahl={`${gruppe.schluessel}:plan`}>
                        {gruppe.plan.text}
                      </td>
                      <td className="rechts zahl" data-kennzahl={`${gruppe.schluessel}:ist`}>
                        {gruppe.ist.text}
                      </td>
                      <td colSpan={3} />
                    </tr>
                    {gruppe.zeilen.map((zeile) => (
                      <Fragment key={zeile.posten_id}>
                        <tr className="blatt__zeile" data-gewaehlt={panel?.id === zeile.posten_id}>
                          <td>
                            <button
                              type="button"
                              className="blatt__knopf blatt__name"
                              data-plan-posten={zeile.posten_id}
                              title="Planposten ansehen und ändern"
                              onClick={() => setPanel({ art: 'posten', id: zeile.posten_id })}
                            >
                              {zeile.name}
                            </button>
                            {zeile.ausnahme && <span className="pille pille--info plan-marke">nur dieser Monat</span>}
                          </td>
                          <td className="blatt__leise">{zeile.konto}</td>
                          <td className="blatt__leise zahl">{zeile.faellig}</td>
                          <td className="rechts">
                            {bearbeiten?.id === zeile.posten_id ? (
                              <input
                                className="eingabe blatt__eingabe"
                                aria-label={`Planbetrag ${zeile.name} in Euro`}
                                inputMode="decimal"
                                autoFocus
                                value={bearbeiten.wert}
                                onFocus={(e) => e.target.select()}
                                onChange={(e) => setBearbeiten({ id: zeile.posten_id, wert: e.target.value })}
                                onKeyDown={(e) => beiTaste(e, zeile)}
                                onBlur={() => eingabeFertig(zeile)}
                              />
                            ) : (
                              <button
                                type="button"
                                className="blatt__knopf zahl"
                                title="Planbetrag ändern"
                                aria-label={`Planbetrag ${zeile.name} ändern, bisher ${zeile.plan.text}`}
                                onClick={() => {
                                  setFrage(null);
                                  setFehler(null);
                                  setBearbeiten({ id: zeile.posten_id, wert: zeile.plan_eingabe });
                                }}
                              >
                                <span data-kennzahl={`${zeile.schluessel}:plan`}>{zeile.plan.text}</span>
                              </button>
                            )}
                          </td>
                          <td className="rechts">
                            {zeile.ist ? (
                              <button
                                type="button"
                                className="blatt__knopf zahl"
                                data-plan-buchungen={zeile.posten_id}
                                title="Zugehörige Buchungen zeigen"
                                aria-label={`Ist ${zeile.name}: ${zeile.ist.text}, Buchungen zeigen`}
                                onClick={() => setPanel({ art: 'buchungen', id: zeile.posten_id })}
                              >
                                <span data-kennzahl={`${zeile.schluessel}:ist`}>{zeile.ist.text}</span>
                              </button>
                            ) : (
                              <button
                                type="button"
                                className="blatt__knopf blatt__leise"
                                data-plan-buchungen={zeile.posten_id}
                                title="Noch nichts gebucht – Buchung von Hand zuordnen"
                                aria-label={`Ist ${zeile.name}: noch nichts gebucht, Buchung zuordnen`}
                                onClick={() => setPanel({ art: 'buchungen', id: zeile.posten_id })}
                              >
                                –
                              </button>
                            )}
                          </td>
                          <td className="rechts zahl">
                            {zeile.offen && <span data-kennzahl={`${zeile.schluessel}:offen`}>{zeile.offen.text}</span>}
                          </td>
                          <td className="rechts zahl">
                            {zeile.abweichung && (
                              <span data-kennzahl={`${zeile.schluessel}:abweichung`}>{zeile.abweichung.text}</span>
                            )}
                          </td>
                          <td>
                            <span className={`pille pille--${zeile.zustand}`}>{zeile.stand}</span>
                          </td>
                        </tr>
                        {frage?.zeile.posten_id === zeile.posten_id && (
                          <tr className="blatt__frage">
                            <td colSpan={8}>
                              <div className="blatt__frage-inhalt" role="group" aria-label="Planbetrag ändern">
                                <span>{frage.frage.text}</span>
                                <button type="button" className="knopf knopf--dunkel" autoFocus onClick={() => aendern(false)}>
                                  {frage.frage.nur_monat}
                                </button>
                                <button type="button" className="knopf" onClick={() => aendern(true)}>
                                  {frage.frage.dauerhaft}
                                </button>
                                <button type="button" className="knopf" onClick={() => setFrage(null)}>
                                  Abbrechen
                                </button>
                              </div>
                            </td>
                          </tr>
                        )}
                      </Fragment>
                    ))}
                  </Fragment>
                ))}
                <tr className="blatt__summe">
                  <td colSpan={3}>Bleibt übrig</td>
                  <td className="rechts zahl" data-kennzahl={`${blatt.uebrig_schluessel}:plan`}>
                    {blatt.uebrig_plan.text}
                  </td>
                  <td className="rechts zahl" data-kennzahl={`${blatt.uebrig_schluessel}:ist`}>
                    {blatt.uebrig_ist.text}
                  </td>
                  <td colSpan={3} className="blatt__hinweis">
                    {blatt.uebrig_hinweis}
                  </td>
                </tr>
              </tbody>
            </table>
          )}
        </section>
      )}

      {blatt && panel?.art === 'posten' && (
        <PostenPanel key={`${panel.id}`} blatt={blatt} postenId={panel.id} onSchliessen={panelSchliessen} />
      )}
      {blatt && panel?.art === 'buchungen' && (
        <BuchungenPanel key={panel.id} postenId={panel.id} monat={blatt.monat} onSchliessen={panelSchliessen} />
      )}
    </>
  );
}
