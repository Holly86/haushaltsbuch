// Vorschläge aus Buchungen als kurze Liste (R3), z. B. auf der Seite Verträge. Gleiche Vorgänge,
// gleicher Status wie in „Zu erledigen“: Eine Antwort hier erledigt sie auch dort.
import { useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import { Antworten } from '../aufgaben/Antworten';
import '../aufgaben/aufgaben.css';
import { melden } from '../teile/Meldungen';
import type { AufgabeAnzeige } from '../vertrag/aufgaben';
import { formularDerAntwort, vorschlagOeffnen } from './oeffnen';
import './vorschlaege.css';

export function VorschlagListe({ aufgaben }: { aufgaben: AufgabeAnzeige[] }) {
  const [beschaeftigt, setBeschaeftigt] = useState<number | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);

  const antworten = (aufgabe: AufgabeAnzeige, kennung: string) => {
    const formular = formularDerAntwort(kennung);
    if (formular) {
      vorschlagOeffnen(aufgabe.id, formular);
      return;
    }
    setBeschaeftigt(aufgabe.id);
    setFehler(null);
    aufrufen('aufgabe_beantworten', { id: aufgabe.id, antwort: kennung })
      .then(() => {
        melden(`Erledigt: ${aufgabe.titel}`);
        datenGeaendert();
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setBeschaeftigt(null));
  };

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      <ul className="vs-liste" data-vorschlag-liste>
        {aufgaben.map((a) => (
          <li key={a.id} className="vs-eintrag" data-vorschlag={a.id}>
            <div className="vs-eintrag__titel">{a.titel}</div>
            <p className="vs-eintrag__text">{a.text}</p>
            <div className="vs-eintrag__knoepfe" role="group" aria-label={`Entscheidung: ${a.titel}`}>
              <Antworten
                antworten={a.antworten}
                gesperrt={beschaeftigt !== null}
                klasse={(i) => `knopf knopf--klein${i === 0 ? ' knopf--dunkel' : ''}`}
                onAntwort={(kennung) => antworten(a, kennung)}
              />
            </div>
          </li>
        ))}
      </ul>
    </>
  );
}
