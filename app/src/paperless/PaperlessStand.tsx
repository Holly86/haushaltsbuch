// S4 · Paperless-ngx (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Zeile im Eingang: Stand des Abholens aus Paperless (zuletzt, nächster Versuch, nicht erreichbar).
// Sichtbar nur, wenn das Abholen eingeschaltet ist. Alle Sätze kommen fertig aus dem Kern.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import type { PaperlessMeldung } from '../vertrag/paperless';
import './paperless.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** So oft holt die Zeile ihren Stand neu, damit „nächster Versuch“ nicht veraltet. */
const NEU_LADEN_MS = 60_000;

export function PaperlessStand() {
  const { daten, setzen } = useAnsicht('paperless_ansicht');
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [meldung, setMeldung] = useState<Pick<PaperlessMeldung, 'text' | 'ton'> | null>(null);
  const aktiv = daten?.aktiv ?? false;

  // Hat das Programm im Hintergrund etwas abgeholt, laden alle Ansichten neu (auch die Dokumentliste).
  useEffect(() => {
    if (!imProgramm) return;
    let abmelden: (() => void) | undefined;
    let beendet = false;
    void import('@tauri-apps/api/event').then(({ listen }) =>
      listen('paperless-abgeholt', () => datenGeaendert()).then((weg) => {
        if (beendet) weg();
        else abmelden = weg;
      }),
    );
    return () => {
      beendet = true;
      abmelden?.();
    };
  }, []);

  // Der Stand ändert sich auch ohne neue Dokumente (letzter Versuch, nicht erreichbar).
  useEffect(() => {
    if (!imProgramm || !aktiv) return;
    const takt = window.setInterval(() => {
      aufrufen('paperless_ansicht').then(setzen, () => undefined);
    }, NEU_LADEN_MS);
    return () => window.clearInterval(takt);
  }, [aktiv, setzen]);

  if (!daten || !daten.aktiv) return null;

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
    <section className="karte pl-eingang" aria-label="Paperless" data-paperless-zeile>
      <span className="pl-eingang__titel">Paperless</span>
      <span className={`pille pille--${daten.ton}`}>{daten.zustand}</span>
      <span className="pl-eingang__text">
        {daten.stand} {daten.zusammenfassung}
      </span>
      <button
        type="button"
        className="knopf knopf--klein"
        disabled={beschaeftigt || daten.nur_lesen || !daten.bereit}
        onClick={() => void nachsehen()}
      >
        Jetzt nachsehen
      </button>
      {meldung && (
        <div className={`hinweis hinweis--${meldung.ton} pl-eingang__meldung`} role="status">
          {meldung.text}
        </div>
      )}
    </section>
  );
}
