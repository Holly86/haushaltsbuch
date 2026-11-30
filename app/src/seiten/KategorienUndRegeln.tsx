// AP3 · Einstellungen › Kategorien und Regeln (docs/PLAN-SCHRITT-1.md). Nur dieses Arbeitspaket ändert diese Datei.
import { useCallback, useState } from 'react';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import '../buchungen/buchungen.css';
import { KategoriePanel } from '../buchungen/KategoriePanel';
import { RegelPanel } from '../buchungen/RegelPanel';
import type { Aenderung, KategorienAnsicht } from '../vertrag/buchungen';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Panel =
  | { art: 'kategorie'; id: number }
  | { art: 'neue_kategorie' }
  | { art: 'regel'; id: number }
  | { art: 'neue_regel' }
  | null;

export function KategorienUndRegeln() {
  const { daten, fehler, setzen } = useAnsicht('kategorien_ansicht');
  const [panel, setPanel] = useState<Panel>(null);
  const [meldung, setMeldung] = useState<string | null>(null);

  const schliessen = useCallback(() => setPanel(null), []);

  /** Nach einer Änderung im Panel: neue Ansicht übernehmen, alle Ansichten neu laden. */
  const geaendert = useCallback(
    (antwort: Aenderung<KategorienAnsicht>, schliessen = false) => {
      setzen(antwort.daten);
      setMeldung(antwort.meldung);
      datenGeaendert();
      if (schliessen) setPanel(null);
    },
    [setzen],
  );

  const kategorie = panel?.art === 'kategorie' ? (daten?.kategorien.find((k) => k.id === panel.id) ?? null) : null;
  const regel = panel?.art === 'regel' ? (daten?.regeln.find((r) => r.id === panel.id) ?? null) : null;

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <>
          <div className="bu-einleitung">
            <p>{daten.erklaerung}</p>
            <button type="button" className="knopf knopf--dunkel" onClick={() => setPanel({ art: 'neue_regel' })}>
              + Regel anlegen
            </button>
          </div>
          {meldung && (
            <div className="hinweis hinweis--gut" role="status" data-meldung="gut">
              {meldung}
            </div>
          )}

          <div className="spalten">
            <div className="spalten__breit">
              <section className="karte" aria-label="Kategorien">
                <div className="karte__kopf">
                  <h2 className="karte__titel">Kategorien</h2>
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    onClick={() => setPanel({ art: 'neue_kategorie' })}
                  >
                    + Kategorie
                  </button>
                </div>
                <div>
                  {daten.kategorien.map((k) => (
                    <button
                      key={k.id}
                      type="button"
                      className={`bu-kat-zeile${k.aktiv ? '' : ' bu-ausgeblendet'}`}
                      data-kategorie-zeile={k.id}
                      aria-expanded={panel?.art === 'kategorie' && panel.id === k.id}
                      onClick={() => setPanel({ art: 'kategorie', id: k.id })}
                    >
                      <span>
                        <span className="bu-kat-zeile__name">{k.name}</span>
                        {!k.aktiv && <span className="leise"> · ausgeblendet</span>}
                      </span>
                      <span className="reihe">
                        <span className="leise klein">{k.buchungen_text}</span>
                        <span className={`pille ${k.richtung_text === 'Einnahme' ? 'pille--gut' : 'pille--neutral'}`}>
                          {k.richtung_text}
                        </span>
                      </span>
                      {k.unter.length > 0 && (
                        <span className="bu-kat-zeile__unter">
                          {k.unter.map((u) => u.name + (u.aktiv ? '' : ' (ausgeblendet)')).join(' · ')}
                        </span>
                      )}
                    </button>
                  ))}
                </div>
              </section>
            </div>

            <div className="spalten__schmal">
              <section className="karte" aria-label="Regeln">
                <div className="karte__kopf">
                  <h2 className="karte__titel">Regeln</h2>
                </div>
                {daten.regeln.length === 0 && (
                  <p className="karte__leer">
                    Noch keine Regeln. Beim Ändern einer Kategorie entsteht mit „künftig immer so“ eine.
                  </p>
                )}
                <div>
                  {daten.regeln.map((r) => (
                    <button
                      key={r.id}
                      type="button"
                      className="bu-regel-zeile"
                      data-regel-zeile={r.id}
                      aria-expanded={panel?.art === 'regel' && panel.id === r.id}
                      onClick={() => setPanel({ art: 'regel', id: r.id })}
                    >
                      <span className="bu-regel-zeile__wenn">
                        {r.art_text} „{r.muster}“
                      </span>
                      <span className="bu-regel-zeile__dann">
                        → {r.kategorie} · {r.treffer_text}
                        {r.vorrang !== 0 ? ` · Vorrang ${r.vorrang}` : ''}
                      </span>
                    </button>
                  ))}
                </div>
              </section>

              <Automatik ansicht={daten} />
            </div>
          </div>

          {(panel?.art === 'neue_kategorie' || kategorie) && (
            <KategoriePanel
              key={kategorie?.id ?? 'neu'}
              kategorie={kategorie}
              onSchliessen={schliessen}
              onGeaendert={geaendert}
            />
          )}
          {(panel?.art === 'neue_regel' || regel) && (
            <RegelPanel
              key={regel?.id ?? 'neu'}
              regel={regel}
              ansicht={daten}
              onSchliessen={schliessen}
              onGeaendert={geaendert}
            />
          )}
        </>
      )}
    </>
  );
}

/** Einstellungen dieses Bereichs (Regelvorschlag ab, Tage für Umbuchungen). */
function Automatik({ ansicht }: { ansicht: KategorienAnsicht }) {
  const [werte, setWerte] = useState<Record<string, string>>({});
  const [fehler, setFehler] = useState<string | null>(null);
  const [gespeichert, setGespeichert] = useState<string | null>(null);

  const speichern = async (schluessel: string) => {
    setFehler(null);
    setGespeichert(null);
    try {
      await aufrufen('einstellung_setzen', { schluessel, wert: (werte[schluessel] ?? '').trim() });
      setGespeichert(schluessel);
      datenGeaendert();
    } catch (grund) {
      setFehler(fehlertext(grund));
    }
  };

  return (
    <section className="karte" aria-label="Automatik">
      <div className="karte__kopf">
        <h2 className="karte__titel">Automatik</h2>
      </div>
      {ansicht.einstellungen.map((e) => (
        <form
          key={e.schluessel}
          className="bu-einstellung-zeile"
          onSubmit={(ereignis) => {
            ereignis.preventDefault();
            void speichern(e.schluessel);
          }}
        >
          <span>
            <strong>{e.titel}</strong>
            <span className="angabe__notiz">
              {e.hinweis} Standard: {e.standard}.
            </span>
          </span>
          <input
            className="eingabe zahl"
            inputMode="numeric"
            aria-label={e.titel}
            value={werte[e.schluessel] ?? e.wert}
            onChange={(ereignis) => setWerte((alt) => ({ ...alt, [e.schluessel]: ereignis.target.value }))}
          />
          <button type="submit" className="knopf knopf--klein">
            {gespeichert === e.schluessel ? 'Gespeichert' : 'Speichern'}
          </button>
        </form>
      ))}
      {fehler && (
        <div className="hinweis hinweis--fehler bu-meldung" role="alert">
          {fehler}
        </div>
      )}
    </section>
  );
}
