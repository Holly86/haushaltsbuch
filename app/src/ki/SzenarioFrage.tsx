// T3 · Szenario-Vorschlag aus einer Frage („Was, wenn das Gehalt fünf Tage später kommt?“).
// Die KI übersetzt die Frage in Szenario-Änderungen, das Programm prüft und rechnet selbst.
// Einbindung: Plan › Was wäre wenn (siehe Abschlussbericht T3). Ohne KI zeigt sie nichts.
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import type { KiSzenarioVorschlag } from '../vertrag/ki';
import { useKiBereit } from './erklaerenZustand';
import './schritte.css';

interface Eigenschaften {
  /** Nach „Als Szenario übernehmen“: Nummer des neuen Szenarios. */
  onUebernommen?: (id: number) => void;
}

export function SzenarioFrage({ onUebernommen }: Eigenschaften) {
  const bereit = useKiBereit();
  const [frage, setFrage] = useState('');
  const [vorschlag, setVorschlag] = useState<KiSzenarioVorschlag | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [gespeichert, setGespeichert] = useState(false);

  if (!bereit) return null;

  async function fragen() {
    setLaeuft(true);
    setFehler(null);
    setGespeichert(false);
    try {
      setVorschlag(await aufrufen('ki_szenario_vorschlagen', { frage }));
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setLaeuft(false);
    }
  }

  async function uebernehmen() {
    if (!vorschlag?.eingabe) return;
    setFehler(null);
    try {
      const id = await aufrufen('ki_szenario_uebernehmen', { eingabe: vorschlag.eingabe });
      setGespeichert(true);
      datenGeaendert();
      onUebernommen?.(id);
    } catch (grund) {
      setFehler(fehlertext(grund));
    }
  }

  const e = vorschlag?.ergebnis;
  return (
    <section className="karte" aria-label="Szenario mit der KI vorschlagen" data-ki-szenario>
      <div className="karte__kopf">
        <h2 className="karte__titel">Szenario mit der KI vorschlagen</h2>
      </div>
      <div className="karte__inhalt ki-felder">
        <label className="feld">
          Was wäre, wenn …?
          <input
            className="eingabe"
            value={frage}
            maxLength={400}
            placeholder="z. B. Was, wenn das Gehalt fünf Tage später kommt?"
            onChange={(ev) => setFrage(ev.target.value)}
          />
          <small>Die KI schlägt nur die Änderungen vor; gerechnet wird mit derselben Vorschau wie der Plan.</small>
        </label>
        <div className="ki-zeile">
          <button type="button" className="knopf" disabled={laeuft || frage.trim() === ''} onClick={() => void fragen()}>
            {laeuft ? 'Die KI überlegt …' : 'Vorschlag holen'}
          </button>
        </div>
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
        {vorschlag && (
          <div className={`hinweis hinweis--${vorschlag.ton}`} role="status">
            <p>{vorschlag.text}</p>
            {vorschlag.eingabe && <p className="klein">„{vorschlag.eingabe.name}“</p>}
            {e && (
              <>
                <ul className="ki-szenario__liste">
                  {e.aenderungen.map((satz) => (
                    <li key={satz}>{satz}</li>
                  ))}
                </ul>
                <p>
                  <span className={`pille pille--${e.zustand === 'gut' ? 'gut' : e.zustand === 'neutral' ? 'neutral' : 'achtung'}`}>
                    {e.bewertung}
                  </span>
                </p>
                <ul className="ki-szenario__liste">
                  {e.saetze.map((satz) => (
                    <li key={satz}>{satz}</li>
                  ))}
                </ul>
              </>
            )}
            {vorschlag.verworfen.length > 0 && (
              <p className="klein leise">Verworfen bei der Prüfung: {vorschlag.verworfen.join(' ')}</p>
            )}
          </div>
        )}
        {vorschlag?.moeglich && (
          <div className="ki-zeile">
            <button type="button" className="knopf knopf--dunkel" disabled={gespeichert} onClick={() => void uebernehmen()}>
              {gespeichert ? 'Als Szenario gespeichert' : 'Als Szenario übernehmen'}
            </button>
          </div>
        )}
      </div>
    </section>
  );
}
