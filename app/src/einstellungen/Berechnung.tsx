// T1 · Einstellungen › Berechnung: alle Einstellungen ohne eigenen Bereich, gruppiert (aus dem Kern).
// Ganze Zeile öffnet das Seitenpanel mit Erklärung, Eingabe, „Speichern“ und „Standard wiederherstellen“.
// Das Panel schwebt am rechten Rand, damit es auch bei langer Liste neben der gewählten Zeile steht;
// die Liste bleibt sichtbar. Was woanders eingestellt wird, steht unten mit Sprung „→“.
import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { springen } from '../springen';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { EinstellungOrt, EinstellungZeile } from '../vertrag/einstellungen';
import { EinstellungEingabe } from './EinstellungEingabe';
import './einstellungen.css';

const NUR_ANSEHEN = 'Nur zum Ansehen geöffnet – hier lässt sich nichts ändern.';

export function Berechnung() {
  const { daten, fehler } = useAnsicht('einstellungen_berechnung');
  const [gewaehlt, setGewaehlt] = useState<string | null>(null);

  const alle = daten?.gruppen.flatMap((g) => g.eintraege) ?? [];
  const zeile = alle.find((e) => e.schluessel === gewaehlt) ?? null;

  const schliessen = useCallback(() => {
    setGewaehlt((bisher) => {
      requestAnimationFrame(() =>
        document.querySelector<HTMLElement>(`[data-einstellung="${bisher ?? ''}"]`)?.focus(),
      );
      return null;
    });
  }, []);

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <div className="spalten">
          <div className="spalten__breit">
            {daten.gruppen.map((g) => (
              <section key={g.kennung} className="karte" aria-labelledby={`es-gruppe-${g.kennung}`} data-gruppe={g.kennung}>
                <div className="karte__kopf">
                  <h2 id={`es-gruppe-${g.kennung}`} className="karte__titel">
                    {g.titel}
                  </h2>
                  {g.geaendert_text && <span className="klein leise">{g.geaendert_text}</span>}
                </div>
                <div className="es-liste">
                  {g.eintraege.map((e) => (
                    <button
                      key={e.schluessel}
                      type="button"
                      className="es-zeile"
                      data-einstellung={e.schluessel}
                      aria-expanded={e.schluessel === gewaehlt}
                      onClick={() => setGewaehlt(e.schluessel)}
                    >
                      <span className="es-zeile__titel">{e.titel}</span>
                      <span className="es-zeile__wert">
                        {e.geaendert && <span className="pille pille--info">geändert</span>}
                        <span className="es-zeile__text">{e.wert_text}</span>
                      </span>
                    </button>
                  ))}
                </div>
              </section>
            ))}

            {daten.anderswo.length > 0 && (
              <section className="karte" aria-labelledby="es-anderswo">
                <div className="karte__kopf">
                  <h2 id="es-anderswo" className="karte__titel">
                    An ihrem eigenen Ort eingestellt
                  </h2>
                </div>
                <div className="es-liste">
                  {daten.anderswo.map((o) => (
                    <button
                      key={o.titel}
                      type="button"
                      className="es-zeile es-zeile--ort"
                      data-ort={o.titel}
                      onClick={() => springen({ seite: o.seite, reiter: o.reiter, id: null })}
                    >
                      <span>
                        <span className="es-zeile__titel">{o.titel} →</span>
                        <span className="es-zeile__unter">{o.inhalt}</span>
                      </span>
                      <span className="es-zeile__wert klein leise">{o.anzahl_text}</span>
                    </button>
                  ))}
                </div>
              </section>
            )}
          </div>

          {zeile && (
            <Seitenpanel titel={zeile.titel} onSchliessen={schliessen} schwebend>
              <EinstellungPanel key={zeile.schluessel} zeile={zeile} nurLesen={daten.nur_lesen} />
            </Seitenpanel>
          )}
        </div>
      )}
    </>
  );
}

interface PanelEigenschaften {
  zeile: EinstellungZeile;
  nurLesen: boolean;
  /** U4: Ort der aufrufenden Seite – dann gelten dessen Befehle und Prüfungen. */
  ort?: EinstellungOrt;
  /** U4: nach erfolgreichem Speichern (z. B. die Zeile am Ort neu laden). */
  nachher?: () => void;
  /** U4: „Speichern“ als roter Hauptknopf (Standard). Eingebettet in ein anderes Panel: dunkel. */
  hauptknopf?: boolean;
}

/** Inhalt des Seitenpanels: Erklärung, Eingabe, Speichern, Standard wiederherstellen. */
export function EinstellungPanel({ zeile, nurLesen, ort, nachher, hauptknopf = true }: PanelEigenschaften) {
  const [wert, setWert] = useState(zeile.eingabe.wert);
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const ausfuehren = (aufruf: () => Promise<string>) => {
    setBeschaeftigt(true);
    setMeldung(null);
    aufruf()
      .then((text) => {
        setMeldung({ art: 'gut', text });
        datenGeaendert();
        nachher?.();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(false));
  };

  const speichern = () =>
    ausfuehren(() =>
      ort
        ? aufrufen('einstellung_am_ort_eingeben', { ort, schluessel: zeile.schluessel, eingabe: wert })
        : aufrufen('einstellung_eingeben', { schluessel: zeile.schluessel, eingabe: wert }),
    );

  const standard = () =>
    ausfuehren(() =>
      ort
        ? aufrufen('einstellung_am_ort_standard', { ort, schluessel: zeile.schluessel })
        : aufrufen('einstellung_standard', { schluessel: zeile.schluessel }),
    );

  // Nach dem Speichern lädt die Liste neu; das Feld zeigt dann den Wert, wie der Kern ihn schreibt.
  useEffect(() => setWert(zeile.eingabe.wert), [zeile.eingabe.wert]);

  return (
    <form
      className="karte__inhalt es-panel"
      noValidate
      onSubmit={(ereignis) => {
        ereignis.preventDefault();
        speichern();
      }}
    >
      <p className="es-panel__hinweis">{zeile.hinweis}</p>
      <dl className="es-werte">
        <div>
          <dt>Jetzt</dt>
          <dd>
            <strong data-jetzt>{zeile.wert_text}</strong>
            {zeile.geaendert && <span className="pille pille--info">geändert</span>}
          </dd>
        </div>
        <div>
          <dt>Standard</dt>
          <dd data-standard>{zeile.standard_text}</dd>
        </div>
      </dl>

      <EinstellungEingabe
        id={`es-feld-${zeile.schluessel}`}
        zeile={zeile}
        wert={wert}
        onWert={setWert}
        gesperrt={nurLesen || beschaeftigt}
      />

      <div role="status" aria-live="polite">
        {meldung && (
          <div
            className={`hinweis hinweis--${meldung.art}`}
            role={meldung.art === 'fehler' ? 'alert' : undefined}
            data-meldung={meldung.art}
          >
            {meldung.text}
          </div>
        )}
      </div>

      <div className="formular__knoepfe formular__knoepfe--links">
        <button
          type="submit"
          className={`knopf ${hauptknopf ? 'knopf--haupt' : 'knopf--dunkel'}`}
          disabled={nurLesen || beschaeftigt}
        >
          Speichern
        </button>
        <button
          type="button"
          className="knopf"
          disabled={nurLesen || beschaeftigt || !zeile.geaendert}
          onClick={standard}
        >
          Standard wiederherstellen ({zeile.standard_text})
        </button>
      </div>
      {nurLesen && <p className="klein leise">{NUR_ANSEHEN}</p>}
    </form>
  );
}
