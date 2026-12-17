// U3 · Beobachteter Ordner (docs/PLAN-SCHRITT-5.md). Zeile in den Quellen des Eingangs: Stand des
// beobachteten Ordners (zuletzt nachgesehen, nächster Blick, nicht erreichbar). Ausgeschaltet steht nur
// eine leise Zeile mit dem Weg zu den Einstellungen. Alle Sätze kommen fertig aus dem Kern.
// V3: Der Stand wird in der Zeile „Quellen“ (eingang/Quellen.tsx) gehalten (`useOrdnerStand`).
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { datenGeaendert, useAnsicht, type Geladen } from '../ansicht';
import { springen } from '../springen';
import type { OrdnerAnsicht, OrdnerMeldung } from '../vertrag/ordner';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** So oft holt die Zeile ihren Stand neu, damit „nächster Blick“ nicht veraltet. */
const NEU_LADEN_MS = 60_000;

/** Stand des beobachteten Ordners; lädt sich im Programm jede Minute neu, solange eingeschaltet. */
export function useOrdnerStand(): Geladen<OrdnerAnsicht> {
  const geladen = useAnsicht('ordner_ansicht');
  const { setzen } = geladen;
  const aktiv = geladen.daten?.aktiv ?? false;

  // Der Stand ändert sich auch ohne neue Dateien (letzter Blick, nicht erreichbar).
  // Neue Dateien aus dem Hintergrund meldet App.tsx allen Ansichten.
  useEffect(() => {
    if (!imProgramm || !aktiv) return;
    const takt = window.setInterval(() => {
      aufrufen('ordner_ansicht').then(setzen, () => undefined);
    }, NEU_LADEN_MS);
    return () => window.clearInterval(takt);
  }, [aktiv, setzen]);

  return geladen;
}

const zuDenEinstellungen = () => springen({ seite: 'ki', reiter: 'ordner', id: null });

export function OrdnerStand({ stand }: { stand: Geladen<OrdnerAnsicht> }) {
  const { daten, setzen } = stand;
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [meldung, setMeldung] = useState<Pick<OrdnerMeldung, 'text' | 'ton'> | null>(null);

  if (!daten) return null;

  if (!daten.aktiv) {
    return (
      <div className="quelle quelle--aus" data-ordner-aus>
        <span className="quelle__name">Ordner</span>
        <span className={`pille pille--${daten.ton}`}>{daten.zustand}</span>
        <span className="quelle__text">{daten.stand}</span>
        <span className="quelle__knoepfe">
          <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={zuDenEinstellungen}>
            Einrichten →
          </button>
        </span>
      </div>
    );
  }

  async function nachsehen() {
    setBeschaeftigt(true);
    setMeldung(null);
    try {
      const antwort = await aufrufen('ordner_jetzt_nachsehen');
      setMeldung({ text: antwort.text, ton: antwort.ton });
      setzen(antwort.ansicht);
      datenGeaendert();
    } catch (grund) {
      setMeldung({ text: fehlertext(grund), ton: 'achtung' });
    } finally {
      setBeschaeftigt(false);
    }
  }

  return (
    <section className="quelle" aria-label="Beobachteter Ordner" data-ordner-zeile>
      <span className="quelle__name">Ordner</span>
      <span className={`pille pille--${daten.ton}`}>{daten.zustand}</span>
      <span className="quelle__text">
        {daten.stand} {daten.zusammenfassung}
      </span>
      <span className="quelle__knoepfe">
        <button
          type="button"
          className="knopf knopf--klein"
          disabled={beschaeftigt || daten.nur_lesen || !daten.bereit}
          onClick={() => void nachsehen()}
        >
          Jetzt nachsehen
        </button>
        <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={zuDenEinstellungen}>
          Einstellungen →
        </button>
      </span>
      {meldung && (
        <div className={`hinweis hinweis--${meldung.ton} quelle__meldung`} role="status">
          {meldung.text}
        </div>
      )}
    </section>
  );
}
