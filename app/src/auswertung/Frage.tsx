// „Was möchten Sie wissen?“ – die Eingabezeile ist immer da. Mit KI übersetzt die KI die Frage in
// eine Abfrage, ohne KI erkennt der Kern Stichworte. Das Ergebnis erscheint mit änderbaren Filtern.
import { useId, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { springen } from '../springen';
import { Hinweis } from '../teile/Hinweis';
import type { AuswertungSeite, FrageAntwort } from '../vertrag/auswertung';

interface Eigenschaften {
  seite: AuswertungSeite;
  onAntwort: (antwort: FrageAntwort, frage: string) => void;
  /** Schritt 10 · A: den Satz zur KI zeigen (nicht, solange eine Antwort dasteht). Standard: ja. */
  mitHinweis?: boolean;
}

export function Frage({ seite, onAntwort, mitHinweis = true }: Eigenschaften) {
  const id = useId();
  const [frage, setFrage] = useState('');
  const [laeuft, setLaeuft] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);

  const fragen = (text: string) => {
    if (laeuft) return;
    setFehler(null);
    setLaeuft(true);
    aufrufen('auswertung_fragen', { frage: text })
      .then((a) => onAntwort(a, text))
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  };

  return (
    <form
      className="aw-frage"
      onSubmit={(e) => {
        e.preventDefault();
        fragen(frage);
      }}
    >
      <label htmlFor={id} className="aw-frage__titel">
        Was möchten Sie wissen?
      </label>
      <div className="aw-frage__zeile">
        <input
          id={id}
          className="eingabe aw-frage__eingabe"
          value={frage}
          maxLength={300}
          placeholder="z. B. Was habe ich dieses Jahr für Tanken ausgegeben, je Monat?"
          onChange={(e) => setFrage(e.target.value)}
        />
        <button type="submit" className="knopf knopf--haupt" disabled={laeuft || frage.trim() === ''}>
          {laeuft ? (seite.ki_bereit ? 'Die KI denkt …' : 'Sucht …') : 'Fragen'}
        </button>
      </div>
      {/* Schritt 10 · A: ein Hinweis, ausblendbar; steht nicht zusätzlich zur Antwort da. */}
      {mitHinweis && (
        <Hinweis
          kennung={seite.ki_bereit ? 'auswertung.ki_frage' : 'auswertung.ohne_ki'}
          merkmale={{ 'data-ki-hinweis': '' }}
          aktion={
            seite.ki_bereit ? undefined : (
              <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'ki', reiter: 'anbindungen', id: null })}>
                KI einrichten →
              </button>
            )
          }
        >
          {seite.ki_hinweis}
        </Hinweis>
      )}
      <div className="aw-frage__beispiele" aria-label="Beispielfragen">
        {seite.beispiele.map((b) => (
          <button
            key={b}
            type="button"
            className="knopf knopf--klein aw-frage__beispiel"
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
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}
    </form>
  );
}
