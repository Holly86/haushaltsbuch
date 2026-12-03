// Schritt 7 · K: Dialog „Rückfragen der KI“. Die KI war sich bei einer Gegenpartei nicht sicher und
// fragt nach (2–4 Kategorien zur Wahl). Eine Frage nach der anderen („1 von 3“); eine Antwort ordnet
// alle offenen Buchungen der Gegenpartei zu und legt (wenn angehakt) eine Regel an. „Später“ geht zur
// nächsten, „Nicht zuordnen“ verwirft die Frage. Nach der letzten schließt der Dialog.
// Texte und Auswahl kommen fertig aus dem Kern (ki::rueckfragen).
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { Dialog } from '../teile/Dialog';
import { melden } from '../teile/Meldungen';
import type { KiRueckfragen } from '../vertrag/ki';

export const RUECKFRAGEN_EREIGNIS = 'hhb-ki-rueckfragen';

/** Öffnet den Dialog (er hängt im Programmrahmen an der Statusanzeige der KI). */
export function rueckfragenOeffnen(): void {
  window.dispatchEvent(new Event(RUECKFRAGEN_EREIGNIS));
}

export function Rueckfragen({ onSchliessen }: { onSchliessen: () => void }) {
  const [ansicht, setAnsicht] = useState<KiRueckfragen | null>(null);
  const [nr, setNr] = useState(0);
  const [andere, setAndere] = useState('');
  const [regel, setRegel] = useState(true);
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  useEffect(() => {
    aufrufen('ki_rueckfragen').then(setAnsicht, (grund: unknown) => setFehler(fehlertext(grund)));
  }, []);

  const fragen = ansicht?.fragen ?? [];
  const f = fragen.length > 0 ? fragen[Math.min(nr, fragen.length - 1)] : null;

  const weiter = (neu: KiRueckfragen, text: string) => {
    melden(text);
    datenGeaendert();
    setAndere('');
    setFehler(null);
    if (neu.fragen.length === 0) {
      onSchliessen();
      return;
    }
    setAnsicht(neu);
    setNr((n) => Math.min(n, neu.fragen.length - 1));
  };

  const beantworten = (kategorieId: string) => {
    if (!f || kategorieId === '') return;
    setBeschaeftigt(true);
    aufrufen('ki_rueckfrage_beantworten', { id: f.id, kategorieId: Number(kategorieId), regel })
      .then((a) => weiter(a.ansicht, a.text))
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setBeschaeftigt(false));
  };

  const verwerfen = () => {
    if (!f) return;
    setBeschaeftigt(true);
    aufrufen('ki_rueckfrage_verwerfen', { id: f.id })
      .then((a) => weiter(a.ansicht, a.text))
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setBeschaeftigt(false));
  };

  const spaeter = () => {
    setAndere('');
    setFehler(null);
    if (nr + 1 >= fragen.length) onSchliessen();
    else setNr(nr + 1);
  };

  return (
    <Dialog
      titel={ansicht?.titel ?? 'Rückfragen der KI'}
      untertitel={f ? `Frage ${Math.min(nr, fragen.length - 1) + 1} von ${fragen.length}` : undefined}
      breite="mittel"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-ki-rueckfragen': '' }}
      fuss={
        f ? (
          <>
            <button type="button" className="knopf" disabled={beschaeftigt} onClick={verwerfen}>
              Nicht zuordnen
            </button>
            <button type="button" className="knopf" disabled={beschaeftigt} onClick={spaeter}>
              {nr + 1 >= fragen.length ? 'Später' : 'Später, nächste Frage'}
            </button>
          </>
        ) : (
          <button type="button" className="knopf" onClick={onSchliessen}>
            Schließen
          </button>
        )
      }
    >
      <div className="karte__inhalt">
      {ansicht && <p className="klein leise">{ansicht.text}</p>}
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {f && (
        <div className="ki-frage" data-ki-frage={f.id}>
          <div className="ki-frage__wer">
            <strong>{f.gegenpartei}</strong>
            <span className="klein leise">{f.umfang}</span>
          </div>
          <div className="ki-frage__beispiel klein leise">{f.beispiel}</div>
          <p className="ki-frage__frage">{f.frage}</p>
          {f.antworten.length > 0 && (
            <div className="ki-frage__antworten" role="group" aria-label="Antworten der KI">
              {f.antworten.map((a, i) => (
                <button
                  key={a.kennung}
                  type="button"
                  className={i === 0 ? 'knopf knopf--haupt' : 'knopf'}
                  disabled={beschaeftigt}
                  onClick={() => beantworten(a.kennung)}
                >
                  {a.titel}
                </button>
              ))}
            </div>
          )}
          <div className="ki-frage__andere">
            <label className="feld">
              {f.antworten.length > 0 ? 'Andere Kategorie' : 'Kategorie'}
              <select
                className="auswahl"
                value={andere}
                disabled={beschaeftigt}
                onChange={(e) => setAndere(e.target.value)}
              >
                <option value="">Bitte wählen …</option>
                {f.andere.map((a) => (
                  <option key={a.kennung} value={a.kennung}>
                    {a.titel}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              className={f.antworten.length === 0 ? 'knopf knopf--haupt' : 'knopf'}
              disabled={beschaeftigt || andere === ''}
              onClick={() => beantworten(andere)}
            >
              Zuordnen
            </button>
          </div>
          <label className="ki-haken">
            <input type="checkbox" checked={regel} disabled={beschaeftigt} onChange={(e) => setRegel(e.target.checked)} />
            <span>{f.regel_text}</span>
          </label>
        </div>
      )}
      </div>
    </Dialog>
  );
}
