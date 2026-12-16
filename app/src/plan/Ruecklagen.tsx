import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import type { Kennzahl } from '../vertrag';
import type { TopfEingabe } from '../vertrag/plan';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { KennzahlKarte, RechenwegPanel } from './RechenwegPanel';
import { TopfPanel } from './TopfPanel';

type Panel =
  | { art: 'topf'; id: number | null; vorlage?: TopfEingabe | null }
  | { art: 'weg'; kennzahl: Kennzahl }
  | null;

/** Eine Zahl, die selbst den Rechenweg öffnet (Tabelle der Jahreszahlungen). */
function Zahl({ kennzahl, onWeg }: { kennzahl: Kennzahl; onWeg: (k: Kennzahl) => void }) {
  return (
    <button
      type="button"
      className="prognose-spanne__knopf"
      title="Wie gerechnet?"
      aria-label={`${kennzahl.titel}: ${kennzahl.betrag.text} – Wie gerechnet?`}
      onClick={() => onWeg(kennzahl)}
    >
      <span className="zahl" data-kennzahl={kennzahl.schluessel}>
        {kennzahl.betrag.text}
      </span>
    </button>
  );
}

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
  const jz = daten.jahreszahlungen;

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
          <div key={konto.konto_id} data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" role="status">
            <span className="hinweis__titel">Achtung: </span>
            {konto.hinweis}
          </div>
        ))}

      <section className="karte schiebekasten plan-schmal-kasten" aria-label="Rücklagen">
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
                <th scope="col" className="plan-nur-breit">
                  Konto
                </th>
                <th scope="col" className="rechts">
                  Reserviert
                </th>
                <th scope="col" className="rechts">
                  Ziel
                </th>
                <th scope="col" className="plan-nur-breit">
                  Fällig
                </th>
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
                    <span className="topf-art">
                      {topf.art}
                      {/* Schmal: Konto und Fälligkeit stehen hier statt in eigenen Spalten. */}
                      <span className="plan-nur-schmal"> · {topf.konto}</span>
                    </span>
                  </th>
                  <td className="leise plan-nur-breit">{topf.konto}</td>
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
                  <td className="rechts zahl">
                    {topf.ziel?.text ?? '–'}
                    <span className="topf-art plan-nur-schmal">{topf.faellig}</span>
                  </td>
                  <td className="zahl leise plan-nur-breit">{topf.faellig}</td>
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
      {jz.zahlungen.length > 0 && (
        <Abschnitt
          titel="Jahres- und Quartalszahlungen"
          merken="ruecklagen.jahreszahlungen"
          offen
          status={
            jz.zahlungen.some((z) => z.zustand === 'achtung') ? (
              <span className="pille pille--achtung">
                {jz.zahlungen.filter((z) => z.zustand === 'achtung').length} mit Lücke
              </span>
            ) : (
              <span className="pille pille--gut">im Plan</span>
            )
          }
          aktionen={
            <>
              {/* Die Kennzahlen stehen neben dem Knopf des Abschnitts, nicht darin: kein Knopf im Knopf. */}
              {jz.monatlich && (
                <span className="leise jahreszahlungen-kopf">
                  monatlich zurücklegen{' '}
                  <Zahl kennzahl={jz.monatlich} onWeg={zeigeWeg} />
                  {jz.luecke && jz.luecke.betrag.cent > 0 && (
                    <>
                      {' '}
                      · Lücke <Zahl kennzahl={jz.luecke} onWeg={zeigeWeg} />
                    </>
                  )}
                </span>
              )}
              <Hilfe titel="Jahres- und Quartalszahlungen">{jz.hinweis}</Hilfe>
            </>
          }
          merkmale={{ 'aria-label': 'Jahres- und Quartalszahlungen', 'data-jahreszahlungen': '' }}
        >
          <div className="schiebekasten plan-schmal-kasten">
            <table className="vorschau-tabelle vorschau-tabelle--eng jahreszahlungen-tabelle">
              <thead>
                <tr>
                  <th scope="col">Zahlung</th>
                  <th scope="col" className="plan-nur-breit">
                    Nächste
                  </th>
                  <th scope="col" className="rechts">
                    Betrag
                  </th>
                  <th scope="col" className="rechts">
                    Monatlich
                  </th>
                  <th scope="col" className="rechts">
                    Sollte jetzt da sein
                  </th>
                  <th scope="col" className="rechts">
                    In der Rücklage
                  </th>
                  <th scope="col" className="rechts">
                    Lücke
                  </th>
                  <th scope="col">Stand</th>
                  <th scope="col">
                    <span className="nur-vorlesen">Aktion</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {jz.zahlungen.map((z) => (
                  <tr key={z.posten_id} data-jahreszahlung={z.posten_id}>
                    <th scope="row">
                      {z.name}
                      <span className="topf-art">
                        {z.rhythmus} · {z.konto}
                        {z.herkunft && ` · ${z.herkunft}`}
                      </span>
                    </th>
                    <td className="zahl leise plan-nur-breit">{z.naechste}</td>
                    <td className="rechts zahl">
                      {z.betrag.text}
                      <span className="topf-art plan-nur-schmal">am {z.naechste}</span>
                    </td>
                    <td className="rechts">
                      <Zahl kennzahl={z.monatlich} onWeg={zeigeWeg} />
                    </td>
                    <td className="rechts">
                      <Zahl kennzahl={z.soll} onWeg={zeigeWeg} />
                    </td>
                    <td className="rechts">{z.stand ? <Zahl kennzahl={z.stand} onWeg={zeigeWeg} /> : <span className="leise">keine</span>}</td>
                    <td className="rechts">
                      <Zahl kennzahl={z.luecke} onWeg={zeigeWeg} />
                      {z.noetig && (
                        <span className="topf-art">
                          nötig ab jetzt <Zahl kennzahl={z.noetig} onWeg={zeigeWeg} /> im Monat
                        </span>
                      )}
                    </td>
                    <td>
                      <span className={`pille pille--${z.zustand}`}>{z.zustand_text}</span>
                    </td>
                    <td>
                      {z.vorlage ? (
                        <button
                          type="button"
                          className="knopf knopf--klein"
                          onClick={() => setPanel({ art: 'topf', id: null, vorlage: z.vorlage })}
                        >
                          Rücklage anlegen
                        </button>
                      ) : (
                        z.topf_id !== null && (
                          <button
                            type="button"
                            className="knopf knopf--klein knopf--text knopf--weiter"
                            onClick={() => setPanel({ art: 'topf', id: z.topf_id })}
                          >
                            Rücklage →
                          </button>
                        )
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Abschnitt>
      )}

      <p className="vorschau-fuss" style={{ borderTop: 0, padding: '0 2px' }}>
        {daten.hinweis}
      </p>

      {panel?.art === 'topf' && (
        <TopfPanel
          key={panel.id ?? `neu-${panel.vorlage?.planposten_id ?? ''}`}
          ansicht={daten}
          topfId={panel.id}
          vorlage={panel.vorlage}
          onSchliessen={schliessen}
        />
      )}
      {panel?.art === 'weg' && (
        <RechenwegPanel titel={panel.kennzahl.titel} kennzahlen={[panel.kennzahl]} onSchliessen={schliessen} />
      )}
    </>
  );
}
