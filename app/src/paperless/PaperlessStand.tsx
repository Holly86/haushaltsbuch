// S4 · Paperless-ngx (docs/PLAN-SCHRITT-3.md). Zeile in den Quellen des Eingangs: Stand des Abholens
// aus Paperless (zuletzt, nächster Versuch, nicht erreichbar). Ausgeschaltet steht nur eine leise Zeile
// mit dem Weg zu den Einstellungen. Alle Sätze kommen fertig aus dem Kern.
// V3: Der Stand wird in der Zeile „Quellen“ (eingang/Quellen.tsx) gehalten (`usePaperlessStand`),
// damit die Pille auch bei zugeklappten Einzelheiten aktuell bleibt.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { datenGeaendert, useAnsicht, type Geladen } from '../ansicht';
import { springen } from '../springen';
import type { PaperlessAnsicht, PaperlessMeldung } from '../vertrag/paperless';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** So oft holt die Zeile ihren Stand neu, damit „nächster Versuch“ nicht veraltet. */
const NEU_LADEN_MS = 60_000;

/** Stand des Abholens aus Paperless; lädt sich im Programm jede Minute neu, solange eingeschaltet. */
export function usePaperlessStand(): Geladen<PaperlessAnsicht> {
  const geladen = useAnsicht('paperless_ansicht');
  const { setzen } = geladen;
  const aktiv = geladen.daten?.aktiv ?? false;

  // Der Stand ändert sich auch ohne neue Dokumente (letzter Versuch, nicht erreichbar).
  // Neue Dokumente aus dem Hintergrund meldet App.tsx allen Ansichten.
  useEffect(() => {
    if (!imProgramm || !aktiv) return;
    const takt = window.setInterval(() => {
      aufrufen('paperless_ansicht').then(setzen, () => undefined);
    }, NEU_LADEN_MS);
    return () => window.clearInterval(takt);
  }, [aktiv, setzen]);

  return geladen;
}

const zuDenEinstellungen = () => springen({ seite: 'ki', reiter: 'paperless', id: null });

export function PaperlessStand({ stand }: { stand: Geladen<PaperlessAnsicht> }) {
  const { daten, setzen } = stand;
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [meldung, setMeldung] = useState<Pick<PaperlessMeldung, 'text' | 'ton'> | null>(null);

  if (!daten) return null;

  if (!daten.aktiv) {
    return (
      <div className="quelle quelle--aus" data-paperless-aus>
        <span className="quelle__name">Paperless</span>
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
      const antwort = await aufrufen('paperless_jetzt_abholen');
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
    <section className="quelle" aria-label="Paperless" data-paperless-zeile>
      <span className="quelle__name">Paperless</span>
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
