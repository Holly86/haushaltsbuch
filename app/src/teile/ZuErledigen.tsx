// Liste „Zu erledigen“ auf dem Start: „Was braucht Aufmerksamkeit? (n)“ als kompakte Liste
// (Vorlage KITTEN). Je Aufgabe eine Zeile mit Etikett, Titel und Frist; aufgeklappt stehen Text und
// Knöpfe darunter. Anfangs ist nur die erste offen. Alle Texte (Titel, Etikett, Fälligkeit, Antworten,
// Sprungziel) kommen fertig aus dem Kern; die Zahl in Klammern ist die Anzahl aus dem Kern.
import { useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { Antworten } from '../aufgaben/Antworten';
import '../aufgaben/aufgaben.css';
import type { AufgabeAnzeige } from '../vertrag/aufgaben';
import { formularDerAntwort, vorschlagOeffnen } from '../vorschlaege/oeffnen';

export { SPRUNG_EREIGNIS, springen } from '../springen';
import { springen } from '../springen';

export function ZuErledigen() {
  const { daten, fehler, setzen } = useAnsicht('zu_erledigen_ansicht');
  const [alle, setAlle] = useState(false);
  const [beschaeftigt, setBeschaeftigt] = useState<number | null>(null);
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  // Aufgeklappte Aufgaben; null = noch nichts gewählt, dann ist die erste offen.
  const [offen, setOffen] = useState<Set<number> | null>(null);
  const titel = useRef<HTMLHeadingElement>(null);
  const liste = useRef<HTMLUListElement>(null);

  const erste = daten?.aufgaben[0]?.id;
  const offenMenge = offen ?? new Set(erste === undefined ? [] : [erste]);

  const umschalten = (id: number) => {
    const neu = new Set(offenMenge);
    if (neu.has(id)) neu.delete(id);
    else neu.add(id);
    setOffen(neu);
  };

  const antworten = (aufgabe: AufgabeAnzeige, antwort: string | null, position: number) => {
    if (beschaeftigt !== null) return;
    // R3: „Vertrag anlegen …“ usw. öffnet das vorausgefüllte Formular; beantwortet ist die Aufgabe
    // erst, wenn dort gespeichert wird.
    const formular = antwort === null ? null : formularDerAntwort(antwort);
    if (formular) {
      vorschlagOeffnen(aufgabe.id, formular);
      return;
    }
    setBeschaeftigt(aufgabe.id);
    aufrufen('aufgabe_beantworten', { id: aufgabe.id, antwort })
      .then((neu) => {
        setzen(neu);
        setMeldung({ art: 'gut', text: `Erledigt: ${aufgabe.titel}` });
        // Die Aufgabe, die jetzt an dieser Stelle steht, klappt auf – so geht es Zeile für Zeile weiter.
        const naechsteAufgabe = neu.aufgaben[Math.min(position, neu.aufgaben.length - 1)];
        const menge = new Set(offenMenge);
        menge.delete(aufgabe.id);
        if (naechsteAufgabe) menge.add(naechsteAufgabe.id);
        setOffen(menge);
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
      <div className="karte__kopf aufgaben__kopf">
        <h2 id="zu-erledigen-titel" className="karte__titel" ref={titel} tabIndex={-1}>
          Was braucht Aufmerksamkeit?{daten && daten.anzahl > 0 && ` (${daten.anzahl})`}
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
          {sichtbar.map((aufgabe, position) => {
            const auf = offenMenge.has(aufgabe.id);
            const mehrId = `aufgabe-${aufgabe.id}-mehr`;
            return (
              <li key={aufgabe.id} className={`aufgabe${auf ? ' aufgabe--offen' : ''}`} data-aufgabe={aufgabe.id}>
                <button
                  type="button"
                  className="aufgabe__zeile"
                  aria-expanded={auf}
                  aria-controls={mehrId}
                  onClick={() => umschalten(aufgabe.id)}
                >
                  <span className={`aufgabe__etikett aufgabe__etikett--${aufgabe.ton}`}>
                    {aufgabe.wichtig && <span className="nur-vorlesen">Achtung: </span>}
                    {aufgabe.etikett}
                  </span>
                  <span className="aufgabe__titel">{aufgabe.titel}</span>
                  <span className={`aufgabe__faellig${aufgabe.ueberfaellig ? ' aufgabe__faellig--vorbei' : ''}`}>
                    {aufgabe.faellig}
                  </span>
                  <span className="aufgabe__pfeil" aria-hidden="true">
                    ▸
                  </span>
                </button>
                <div id={mehrId} className="aufgabe__mehr" hidden={!auf}>
                  {auf && (
                    <>
                      {aufgabe.text && <p className="aufgabe__erklaerung">{aufgabe.text}</p>}
                      <div className="aufgabe__knoepfe" role="group" aria-label={`Entscheidung: ${aufgabe.titel}`}>
                        <Antworten
                          antworten={aufgabe.antworten}
                          gesperrt={beschaeftigt !== null}
                          klasse={(i) => `knopf knopf--klein${i === 0 ? ' knopf--dunkel' : ''}`}
                          onAntwort={(kennung) => antworten(aufgabe, kennung, position)}
                        />
                        {aufgabe.antworten.length === 0 && !aufgabe.von_selbst && (
                          <button
                            type="button"
                            className="knopf knopf--klein knopf--dunkel"
                            disabled={beschaeftigt !== null}
                            onClick={() => antworten(aufgabe, null, position)}
                          >
                            Erledigt
                          </button>
                        )}
                        {aufgabe.sprung && (
                          <button
                            type="button"
                            className="knopf knopf--klein"
                            onClick={() => aufgabe.sprung && springen(aufgabe.sprung)}
                          >
                            {aufgabe.sprung.text} <span aria-hidden="true">→</span>
                          </button>
                        )}
                      </div>
                    </>
                  )}
                </div>
              </li>
            );
          })}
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
