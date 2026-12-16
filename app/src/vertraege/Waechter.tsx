// P3 · Hinweise des Wächters: neue Lastschrift, doppelte Abbuchung, Preiserhöhung.
// Je Hinweis „Ist in Ordnung“ oder „Schreiben entwerfen“. Verschickt wird nichts.
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { springen } from '../springen';
import { Hilfe } from '../teile/Hilfe';
import type { Schreiben } from '../vertrag/schreiben';
import type { HinweisAnzeige, VertraegeAnsicht, VertragEingabe } from '../vertrag/vertraege';
import { Meldung, ausfuehren, type Rueckmeldung } from './teile';

interface Eigenschaften {
  ansicht: VertraegeAnsicht;
  onSchreiben: (schreiben: Schreiben) => void;
  onVertrag: (vertragId: number) => void;
  onAnlegen: (vorlage: VertragEingabe) => void;
}

export function Waechter({ ansicht, onSchreiben, onVertrag, onAnlegen }: Eigenschaften) {
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);

  const schreiben = (hinweis: HinweisAnzeige) => {
    setMeldung(null);
    aufrufen('waechter_schreiben', { id: hinweis.id })
      .then((entwurf) => {
        onSchreiben(entwurf);
        datenGeaendert();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }));
  };

  return (
    <>
      <Meldung meldung={meldung} />
      <section className="karte" aria-label="Hinweise des Wächters" data-waechter>
        <div className="karte__kopf">
          <h2 className="karte__titel">
            Wächter für Lastschriften und Preise{' '}
            <Hilfe titel="Wächter">
              Der Wächter prüft jede neue Abbuchung: neue Lastschriften, doppelte Abbuchungen und Preiserhöhungen. Je
              Hinweis: „Ist in Ordnung“ oder ein Schreiben entwerfen lassen – verschickt wird nichts.
            </Hilfe>
          </h2>
          <span className="karte__hinweis">
            {ansicht.hinweise.length === 1 ? '1 Hinweis' : `${ansicht.hinweise.length} Hinweise`}
          </span>
        </div>
        {ansicht.hinweise.length === 0 && (
          <p className="karte__leer">
            Nichts Auffälliges. Der Wächter meldet neue Lastschriften, doppelte Abbuchungen und Preiserhöhungen.
          </p>
        )}
        <ul className="vt-eintraege">
          {ansicht.hinweise.map((w) => (
            <li key={w.id} className="vt-eintrag" data-hinweis={w.art}>
              <span className={`pille vt-eintrag__etikett pille--${w.ton} vt-pille--${w.ton}`}>
                {w.ton === 'wichtig' && <span className="nur-vorlesen">Achtung: </span>}
                {w.etikett}
              </span>
              <div>
                <div className="vt-eintrag__titel">{w.titel}</div>
                <div className="vt-eintrag__text">
                  {w.text}
                  {w.status === 'schreiben' && ' Ein Schreiben wurde entworfen.'}
                </div>
              </div>
              <div className="vt-eintrag__knoepfe" role="group" aria-label={`Entscheidung: ${w.titel}`}>
                <button
                  type="button"
                  className="knopf knopf--dunkel"
                  onClick={() => ausfuehren('waechter_in_ordnung', { id: w.id }, setMeldung, undefined, `Erledigt: ${w.titel}`)}
                >
                  {w.status === 'schreiben' ? 'Erledigt' : 'Ist in Ordnung'}
                </button>
                <button type="button" className="knopf" onClick={() => schreiben(w)}>
                  {w.status === 'schreiben' ? 'Schreiben ansehen' : 'Schreiben entwerfen'}
                </button>
                {w.vorlage && (
                  <button type="button" className="knopf" onClick={() => w.vorlage && onAnlegen(w.vorlage)}>
                    Als Vertrag anlegen
                  </button>
                )}
                {w.vertrag_id !== null && (
                  <button type="button" className="knopf knopf--text knopf--weiter" onClick={() => w.vertrag_id !== null && onVertrag(w.vertrag_id)}>
                    Vertrag ansehen <span aria-hidden="true">→</span>
                  </button>
                )}
                <button
                  type="button"
                  className="knopf knopf--text knopf--weiter"
                  onClick={() => springen({ seite: 'geld', reiter: 'buchungen', id: w.umsatz_id })}
                >
                  Buchung ansehen <span aria-hidden="true">→</span>
                </button>
              </div>
            </li>
          ))}
        </ul>
      </section>

      {ansicht.dokumente_warten.length > 0 && (
        <section className="karte" aria-label="Dokumente ohne Vertrag" style={{ marginTop: 16 }}>
          <div className="karte__kopf">
            <h2 className="karte__titel">Abgelegte Verträge ohne Eintrag</h2>
          </div>
          <ul className="vt-liste-schlicht">
            {ansicht.dokumente_warten.map((dok) => (
              <li key={dok.id}>
                <span>{dok.name}</span>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() => onAnlegen({ ...ansicht.neu, dokumente: [dok.id] })}
                >
                  Vertrag daraus anlegen
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
