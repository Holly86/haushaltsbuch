// T3 · Knopf „Erklären“ unter einem Rechenweg. Die KI formuliert nur aus dem Rechenweg; jede Zahl
// der Antwort prüft der Kern gegen den Rechenweg („Keine verlässliche Erklärung“ sonst).
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import type { BetragAnzeige, RechenZeile } from '../vertrag';
import type { KiErklaerung } from '../vertrag/ki';
import { useKiBereit } from './erklaerenZustand';
import './erklaeren.css';

interface Eigenschaften {
  titel: string;
  zeilen: RechenZeile[];
  ergebnisTitel: string;
  ergebnis: BetragAnzeige;
}

export function Erklaeren({ titel, zeilen, ergebnisTitel, ergebnis }: Eigenschaften) {
  const bereit = useKiBereit();
  const [antwort, setAntwort] = useState<KiErklaerung | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);

  if (!bereit) return null;

  async function fragen() {
    setLaeuft(true);
    setFehler(null);
    try {
      setAntwort(
        await aufrufen('ki_erklaeren', {
          eingabe: {
            titel,
            zeilen: zeilen.map((z) => ({ text: z.text, betrag: z.betrag.text })),
            ergebnis_titel: ergebnisTitel,
            ergebnis: ergebnis.text,
          },
        }),
      );
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setLaeuft(false);
    }
  }

  return (
    <div className="ki-erklaeren" data-ki-erklaeren>
      {!antwort && (
        <button type="button" className="knopf knopf--klein" disabled={laeuft} onClick={() => void fragen()}>
          {laeuft ? 'Die KI formuliert …' : 'Erklären'}
        </button>
      )}
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {antwort && (
        <div className={`hinweis hinweis--${antwort.ton} ki-erklaeren__text`} role="status" data-ki-erklaerung>
          <p>{antwort.text}</p>
          {antwort.hinweis && <p className="klein leise">{antwort.hinweis}</p>}
        </div>
      )}
    </div>
  );
}
