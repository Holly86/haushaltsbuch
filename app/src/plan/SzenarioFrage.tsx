// Schritt 8 · P · „Was wäre, wenn …?“ als Frage in Klartext (Plan › Was wäre wenn).
// Mit KI übersetzt die KI die Frage in ein Szenario aus dem festen Vorrat, ohne KI erkennt der Kern
// Stichworte. Gerechnet und verglichen wird im Kern. Gespeichert wird nur auf Klick; in den Plan kommt
// es erst über das Szenario („In den Plan übernehmen“). Die Oberfläche rechnet und formatiert nichts.
import { useId, useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { melden } from '../teile/Meldungen';
import type { Kennzahl } from '../vertrag';
import type { SzenarienAnsicht, SzenarioAntwort, SzenarioEingabe } from '../vertrag/plan';
import { Hinweis } from '../teile/Hinweis';

interface Eigenschaften {
  ansicht: SzenarienAnsicht;
  /** Öffnet das Szenario im Dialog zum Anpassen (noch nicht gespeichert). */
  onAnpassen: (eingabe: SzenarioEingabe) => void;
  /** Öffnet den Rechenweg einer Kennzahl. */
  onWeg: (kennzahl: Kennzahl) => void;
}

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

export function SzenarioFrage({ ansicht, onAnpassen, onWeg }: Eigenschaften) {
  const id = useId();
  const [frage, setFrage] = useState('');
  const [antwort, setAntwort] = useState<SzenarioAntwort | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);
  const bereit = ansicht.frage.ki_bereit;

  const fragen = (text: string) => {
    if (laeuft || text.trim() === '') return;
    setFehler(null);
    setMeldung(null);
    setLaeuft(true);
    aufrufen('plan_szenario_fragen', { frage: text })
      .then(setAntwort)
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setLaeuft(false));
  };

  const speichern = () => {
    const eingabe = antwort?.eingabe;
    if (!eingabe) return;
    setFehler(null);
    aufrufen('plan_szenario_speichern', { szenario: eingabe })
      .then(() => {
        datenGeaendert();
        if (!imProgramm) {
          setMeldung('Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.');
          return;
        }
        setAntwort(null);
        setFrage('');
        melden(`Szenario „${eingabe.name}“ gespeichert. Der Plan ist unverändert.`);
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const e = antwort?.ergebnis;
  const wirkung = e?.wirkung.filter((w) => w.konto_id === null || w.geaendert) ?? [];

  return (
    <section className="karte szenario-frage" aria-label="Was wäre, wenn …? als Frage" data-szenario-frage>
      <form
        className="karte__inhalt szenario-frage__form"
        onSubmit={(ereignis) => {
          ereignis.preventDefault();
          fragen(frage);
        }}
      >
        <label htmlFor={id} className="szenario-frage__titel">
          Was wäre, wenn …?
        </label>
        <div className="szenario-frage__zeile">
          <input
            id={id}
            className="eingabe"
            value={frage}
            maxLength={400}
            placeholder="z. B. Was, wenn die Miete ab März 80 € steigt?"
            onChange={(ereignis) => setFrage(ereignis.target.value)}
          />
          <button type="submit" className="knopf knopf--haupt" disabled={laeuft || frage.trim() === ''}>
            {laeuft ? (bereit ? 'Die KI überlegt …' : 'Erkennt …') : 'Durchrechnen'}
          </button>
        </div>
        <div className="szenario-frage__hinweis">
          <Hinweis kennung="plan.szenario_ohne_ki" merkmale={{ 'data-ki-hinweis': '' }}>
            {ansicht.frage.hinweis} Geändert wird dabei nichts.
          </Hinweis>
        </div>
        <div className="szenario-frage__beispiele" aria-label="Beispielfragen">
          {ansicht.frage.beispiele.map((b) => (
            <button
              key={b}
              type="button"
              className="knopf knopf--klein"
              disabled={laeuft}
              onClick={() => {
                setFrage(b);
                fragen(b);
              }}
            >
              {b}
            </button>
          ))}
        </div>
      </form>

      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}

      {antwort && (
        <div className="karte__inhalt szenario-frage__antwort" role="status" data-szenario-antwort={antwort.quelle}>
          <div className={`hinweis hinweis--${antwort.ton}`}>
            <span className={`pille pille--${antwort.quelle === 'ki' ? 'info' : 'neutral'}`}>
              {antwort.quelle === 'ki' ? 'von der KI übersetzt' : 'nach Stichworten'}
            </span>{' '}
            {antwort.text}
          </div>
          {antwort.eingabe && e && (
            <>
              <h3 className="abschnitt-titel">
                „{antwort.eingabe.name}“{' '}
                <span className={`pille pille--${e.zustand}`}>{e.bewertung}</span>{' '}
                <span className="pille pille--info">simuliert</span>
              </h3>
              <ul className="szenario-frage__liste">
                {e.aenderungen.map((satz) => (
                  <li key={satz}>{satz}</li>
                ))}
              </ul>
              <div className="schiebekasten">
              <table className="vorschau-tabelle vorschau-tabelle--eng szenario-vergleich" aria-label="Vergleich vorher und nachher">
                <thead>
                  <tr>
                    <th scope="col">Bereich</th>
                    <th scope="col">Kennzahl</th>
                    <th scope="col" className="rechts">
                      heute geplant
                    </th>
                    <th scope="col" className="rechts">
                      im Szenario
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {wirkung.flatMap((w) => [
                    <tr key={`${w.konto_id ?? 'gesamt'}-frei`}>
                      <th scope="row">{w.name}</th>
                      <td>{w.frei_vorher.titel}</td>
                      <td className="rechts">
                        <Zahl kennzahl={w.frei_vorher} onWeg={onWeg} />
                      </td>
                      <td className="rechts fett">
                        <Zahl kennzahl={w.frei_nachher} onWeg={onWeg} />
                      </td>
                    </tr>,
                    <tr key={`${w.konto_id ?? 'gesamt'}-tief`}>
                      <td />
                      <td>{w.niedrigster_vorher.titel}</td>
                      <td className="rechts">
                        <Zahl kennzahl={w.niedrigster_vorher} onWeg={onWeg} />
                        <span className="leise"> {w.niedrigster_vorher.untertitel}</span>
                      </td>
                      <td className="rechts fett">
                        <Zahl kennzahl={w.niedrigster_nachher} onWeg={onWeg} />
                        <span className="leise"> {w.niedrigster_nachher.untertitel}</span>
                      </td>
                    </tr>,
                    ...w.prognose.map((p) => (
                      <tr key={`${w.konto_id ?? 'gesamt'}-${p.monate}`}>
                        <td />
                        <td>
                          {p.vorher.titel} <span className="leise">{p.vorher.untertitel}</span>
                        </td>
                        <td className="rechts">
                          <Zahl kennzahl={p.vorher} onWeg={onWeg} />
                        </td>
                        <td className="rechts fett">
                          <Zahl kennzahl={p.nachher} onWeg={onWeg} />
                        </td>
                      </tr>
                    )),
                  ])}
                </tbody>
              </table>
              </div>
              <ul className="szenario-frage__liste">
                {e.saetze.map((satz) => (
                  <li key={satz}>{satz}</li>
                ))}
              </ul>
            </>
          )}
          {antwort.verworfen.length > 0 && (
            <p className="leise">Bei der Prüfung verworfen: {antwort.verworfen.join(' ')}</p>
          )}
          {meldung && (
            <div className="hinweis hinweis--info" role="status">
              {meldung}
            </div>
          )}
          {antwort.moeglich && antwort.eingabe && (
            <div className="reihe">
              <button type="button" className="knopf" onClick={speichern}>
                Als Szenario speichern
              </button>
              <button type="button" className="knopf knopf--text knopf--weiter" onClick={() => antwort.eingabe && onAnpassen(antwort.eingabe)}>
                Im Szenario anpassen →
              </button>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
