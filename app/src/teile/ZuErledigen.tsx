// AP4 · Karte „Zu erledigen“ auf dem Start (docs/PLAN-SCHRITT-1.md). Nur AP4 ändert diese Datei.
// Alle Texte (Titel, Etikett, Fälligkeit, Antworten, Sprungziel) kommen fertig aus dem Kern.
import { useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import type { AufgabeAnzeige } from '../vertrag/aufgaben';

export { SPRUNG_EREIGNIS, springen } from '../springen';
import { springen } from '../springen';

export function ZuErledigen() {
  const { daten, fehler, setzen } = useAnsicht('zu_erledigen_ansicht');
  const [alle, setAlle] = useState(false);
  const [beschaeftigt, setBeschaeftigt] = useState<number | null>(null);
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  const titel = useRef<HTMLHeadingElement>(null);
  const liste = useRef<HTMLUListElement>(null);

  const antworten = (aufgabe: AufgabeAnzeige, antwort: string | null, position: number) => {
    if (beschaeftigt !== null) return;
    setBeschaeftigt(aufgabe.id);
    aufrufen('aufgabe_beantworten', { id: aufgabe.id, antwort })
      .then((neu) => {
        setzen(neu);
        setMeldung({ art: 'gut', text: `Erledigt: ${aufgabe.titel}` });
        datenGeaendert();
        // Fokus auf die Aufgabe, die jetzt an dieser Stelle steht – sonst auf die Überschrift.
        requestAnimationFrame(() => {
          const zeilen = liste.current?.querySelectorAll<HTMLElement>('[data-aufgabe]');
          const naechste = zeilen?.[Math.min(position, (zeilen?.length ?? 1) - 1)];
          (naechste?.querySelector<HTMLElement>('button') ?? titel.current)?.focus();
        });
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(null));
  };

  if (fehler && !daten) {
    return (
      <section className="karte" aria-label="Zu erledigen">
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      </section>
    );
  }

  const sichtbar = daten ? (alle ? daten.aufgaben : daten.aufgaben.slice(0, daten.sofort_sichtbar)) : [];

  return (
    <section className="karte" aria-labelledby="zu-erledigen-titel" data-zu-erledigen>
      <div className="karte__kopf">
        <h2 id="zu-erledigen-titel" className="karte__titel" ref={titel} tabIndex={-1}>
          {daten?.titel ?? 'Zu erledigen'}
        </h2>
        {daten && daten.anzahl > 1 && <span className="aufgaben__sortierung">sortiert nach Dringlichkeit</span>}
      </div>

      <div role="status" aria-live="polite">
        {meldung && (
          <div className={`hinweis hinweis--${meldung.art} aufgaben__meldung`} data-meldung={meldung.art}>
            {meldung.text}
          </div>
        )}
      </div>

      {daten && daten.anzahl === 0 && <p className="karte__leer">{daten.leer}</p>}

      {sichtbar.length > 0 && (
        <ul className="aufgaben" ref={liste}>
          {sichtbar.map((aufgabe, position) => (
            <li key={aufgabe.id} className="aufgabe" data-aufgabe={aufgabe.id}>
              <span className={`aufgabe__etikett aufgabe__etikett--${aufgabe.ton}`}>
                {aufgabe.wichtig && <span className="nur-vorlesen">Achtung: </span>}
                {aufgabe.etikett}
              </span>
              <div>
                <div className="aufgabe__titel">{aufgabe.titel}</div>
                {(aufgabe.faellig || aufgabe.text) && (
                  <div className="aufgabe__erklaerung">
                    {aufgabe.faellig && (
                      <span className={`aufgabe__faellig${aufgabe.ueberfaellig ? ' aufgabe__faellig--vorbei' : ''}`}>
                        {aufgabe.faellig}
                        {aufgabe.text && ' · '}
                      </span>
                    )}
                    {aufgabe.text}
                  </div>
                )}
              </div>
              <div className="aufgabe__knoepfe" role="group" aria-label={`Entscheidung: ${aufgabe.titel}`}>
                {aufgabe.antworten.map((antwort, i) => (
                  <button
                    key={antwort.kennung}
                    type="button"
                    className={`knopf${i === 0 ? ' knopf--dunkel' : ''}`}
                    disabled={beschaeftigt !== null}
                    onClick={() => antworten(aufgabe, antwort.kennung, position)}
                  >
                    {antwort.text}
                  </button>
                ))}
                {aufgabe.antworten.length === 0 && !aufgabe.von_selbst && (
                  <button
                    type="button"
                    className="knopf knopf--dunkel"
                    disabled={beschaeftigt !== null}
                    onClick={() => antworten(aufgabe, null, position)}
                  >
                    Erledigt
                  </button>
                )}
                {aufgabe.sprung && (
                  <button type="button" className="knopf" onClick={() => aufgabe.sprung && springen(aufgabe.sprung)}>
                    {aufgabe.sprung.text} <span aria-hidden="true">→</span>
                  </button>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}

      {daten?.alle_zeigen && (
        <div className="aufgaben__fuss">
          <button type="button" className="knopf knopf--klein" aria-expanded={alle} onClick={() => setAlle(!alle)}>
            {alle ? 'Weniger zeigen' : daten.alle_zeigen}
          </button>
        </div>
      )}
    </section>
  );
}
