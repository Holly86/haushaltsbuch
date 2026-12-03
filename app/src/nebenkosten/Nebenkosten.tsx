// S5 · Nebenkostenabrechnung prüfen (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter Besitz › Nebenkosten: Abrechnungen mit Bewertung, Fristen, Einwand als Entwurf.
// Alle Zahlen und Sätze kommen fertig aus kern::nebenkosten; hier wird nichts gerechnet.
import { useCallback, useId, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { idAusAdresse } from '../springen';
import { FussSpeichern } from '../besitz/Fuss';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { NkUebersicht } from '../vertrag/nebenkosten';
import { AbrechnungFormular } from './AbrechnungFormular';
import { AbrechnungPanel } from './AbrechnungPanel';
import './nebenkosten.css';
import { melden } from '../teile/Meldungen';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Panel = { art: 'abrechnung'; id: number } | { art: 'neu' } | { art: 'vergleich' } | null;

/** Id nur, wenn die Adresse wirklich auf diesen Reiter zeigt (?seite=besitz&reiter=nebenkosten&id=…). */
function startId(): number | null {
  const adresse = new URLSearchParams(window.location.search);
  return adresse.get('seite') === 'besitz' && adresse.get('reiter') === 'nebenkosten' ? idAusAdresse() : null;
}

export function Nebenkosten() {
  const { daten, fehler, setzen } = useAnsicht('nebenkosten_ansicht');
  const [panel, setPanel] = useState<Panel>(() => {
    const id = startId();
    return id !== null ? { art: 'abrechnung', id } : null;
  });
  const gewaehlt = panel?.art === 'abrechnung' ? panel.id : null;
  const formId = useId();

  const schliessen = useCallback(() => {
    const zurueck = gewaehlt;
    setPanel(null);
    if (zurueck !== null) {
      requestAnimationFrame(() => {
        document.querySelector<HTMLElement>(`[data-nk-zeile="${zurueck}"]`)?.focus();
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
            <span className="karte__hinweis nk-leiste__text">
              Zeile anklicken öffnet die Prüfung.{' '}
              <Hilfe titel="Nebenkosten prüfen">{daten.hinweis}</Hilfe>
            </span>
            {!daten.nur_lesen && (
              <button type="button" className="knopf knopf--haupt bz-leiste__rechts" onClick={() => setPanel({ art: 'neu' })}>
                + Abrechnung erfassen
              </button>
            )}
          </div>
          <div className="spalten">
            <div className="spalten__breit nk-spalte">
              <section className="karte schiebekasten" aria-label="Nebenkostenabrechnungen">
                <div className="tabelle nk-tabelle">
                  <div className="tabelle__kopf" aria-hidden="true">
                    <span>Abrechnung</span>
                    <span className="rechts">Laut Abrechnung</span>
                    <span className="rechts">Möglicher Einwand</span>
                    <span>Stand</span>
                  </div>
                  {daten.zeilen.length === 0 && <p className="karte__leer">{daten.leer}</p>}
                  {daten.zeilen.map((z) => (
                    <button
                      key={z.id}
                      type="button"
                      className="tabellenzeile"
                      data-nk-zeile={z.id}
                      aria-expanded={z.id === gewaehlt}
                      onClick={() => setPanel({ art: 'abrechnung', id: z.id })}
                    >
                      <span>
                        <span className="tabellenzeile__name">{z.titel}</span>
                        <span className="tabellenzeile__unter">{z.unter}</span>
                      </span>
                      <span className="rechts">
                        <span className="tabellenzeile__unter">{z.ergebnis_titel}</span>
                        {z.ergebnis && (
                          <span className="zahl fett" data-kennzahl={z.ergebnis_schluessel}>
                            {z.ergebnis.text}
                          </span>
                        )}
                      </span>
                      <span className="zahl rechts fett" data-kennzahl={z.einwand_schluessel}>
                        {z.einwand.text}
                      </span>
                      <span className={`pille pille--${z.pille.ton}`}>{z.pille.text}</span>
                    </button>
                  ))}
                </div>
              </section>
              <Vergleich daten={daten} onAendern={() => setPanel({ art: 'vergleich' })} />
            </div>

            {panel?.art === 'abrechnung' && (
              <AbrechnungPanel key={panel.id} id={panel.id} onSchliessen={schliessen} />
            )}
            {panel?.art === 'neu' && (
              <Seitenpanel
                titel="Abrechnung erfassen"
                breite="breit"
                onSchliessen={schliessen}
                fuss={<FussSpeichern formId={formId} onAbbrechen={schliessen} />}
              >
                <AbrechnungFormular
                  start={daten.neu}
                  arten={daten.arten}
                  formId={formId}
                  onFertig={(id) => {
                    // Schließen und melden; „Ansehen →“ öffnet die Prüfung der neuen Abrechnung.
                    schliessen();
                    melden('Abrechnung erfasst.', 'gut', { text: 'Ansehen →', tun: () => setPanel({ art: 'abrechnung', id }) });
                  }}
                />
              </Seitenpanel>
            )}
            {panel?.art === 'vergleich' && (
              <Seitenpanel
                titel="Vergleichswerte"
                onSchliessen={schliessen}
                fuss={<FussSpeichern formId={formId} onAbbrechen={schliessen} />}
              >
                <VergleichFormular daten={daten} formId={formId} onFertig={(neu) => {
                    setzen(neu);
                    melden('Vergleichswerte gespeichert.');
                  }} onSchliessen={schliessen} />
              </Seitenpanel>
            )}
          </div>
        </>
      )}
    </>
  );
}

function Vergleich({ daten, onAendern }: { daten: NkUebersicht; onAendern: () => void }) {
  return (
    <Abschnitt
      titel="Vergleich je m²"
      merken="nebenkosten.vergleich"
      kurz={`${daten.vergleich.quelle}, Stand ${daten.vergleich.stand}`}
      aktionen={
        !daten.nur_lesen && (
          <button type="button" className="knopf knopf--klein" onClick={onAendern}>
            Ändern
          </button>
        )
      }
      merkmale={{ 'aria-label': 'Vergleichswerte' }}
    >
      <div className="karte__inhalt">
        <p className="klein">
          Orientierung: {daten.vergleich.quelle}, Stand {daten.vergleich.stand}. Auffällig ab {daten.vergleich.abweichung_prozent} % über
          dem Vergleichswert; Erinnerung {daten.vergleich.vorlauf_tage} Tage vor Ende der Einwandfrist.
        </p>
      </div>
    </Abschnitt>
  );
}

const FELDER: { schluessel: string; titel: string; wert: (d: NkUebersicht) => string; mehrzeilig?: boolean; hinweis?: string }[] = [
  {
    schluessel: 'nebenkosten.vergleichswerte',
    titel: 'Werte (Cent je m² und Monat)',
    wert: (d) => d.vergleich.werte,
    mehrzeilig: true,
    hinweis: 'Je Kostenart „kennung=Cent“, getrennt mit Semikolon.',
  },
  { schluessel: 'nebenkosten.vergleich_quelle', titel: 'Quelle', wert: (d) => d.vergleich.quelle, mehrzeilig: true },
  { schluessel: 'nebenkosten.vergleich_stand', titel: 'Stand', wert: (d) => d.vergleich.stand },
  { schluessel: 'nebenkosten.abweichung_prozent', titel: 'Auffällig ab … % darüber', wert: (d) => d.vergleich.abweichung_prozent },
  { schluessel: 'nebenkosten.vorlauf_tage', titel: 'Erinnerung … Tage vor Fristende', wert: (d) => d.vergleich.vorlauf_tage },
];

function VergleichFormular({
  daten,
  formId,
  onFertig,
  onSchliessen,
}: {
  daten: NkUebersicht;
  formId: string;
  onFertig: (neu: NkUebersicht) => void;
  onSchliessen: () => void;
}) {
  const aktion = useAktion();
  const [werte, setWerte] = useState<Record<string, string>>(() =>
    Object.fromEntries(FELDER.map((f) => [f.schluessel, f.wert(daten)])),
  );

  const speichern = async () => {
    let neu: NkUebersicht | null = null;
    const ok = await aktion.ausfuehren(async () => {
      for (const f of FELDER) {
        if (werte[f.schluessel] !== f.wert(daten)) {
          neu = await aufrufen('nebenkosten_einstellung_setzen', { schluessel: f.schluessel, wert: werte[f.schluessel] ?? '' });
        }
      }
    });
    if (ok) {
      if (neu) onFertig(neu);
      onSchliessen();
    }
  };

  return (
    <form
      id={formId}
      className="bz-formular"
      aria-label="Vergleichswerte"
      onSubmit={(e) => {
        e.preventDefault();
        void speichern();
      }}
    >
      <p className="klein leise">
        Die Vergleichswerte sind nur eine grobe Orientierung. Ein örtlicher Betriebskostenspiegel passt oft besser – dann Quelle und Stand mit
        ändern.
      </p>
      {FELDER.map((f) => (
        <label key={f.schluessel} className="feld">
          <span>{f.titel}</span>
          {f.mehrzeilig ? (
            <textarea
              className="eingabe"
              rows={f.schluessel === 'nebenkosten.vergleichswerte' ? 5 : 2}
              value={werte[f.schluessel]}
              onChange={(e) => setWerte((w) => ({ ...w, [f.schluessel]: e.target.value }))}
            />
          ) : (
            <input
              className="eingabe"
              value={werte[f.schluessel]}
              onChange={(e) => setWerte((w) => ({ ...w, [f.schluessel]: e.target.value }))}
            />
          )}
          {f.hinweis && <span className="klein leise">{f.hinweis}</span>}
        </label>
      ))}
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
    </form>
  );
}
