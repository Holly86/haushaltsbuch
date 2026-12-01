// U3 · Beobachteter Ordner (docs/PLAN-SCHRITT-5.md). Nur dieses Arbeitspaket ändert diese Datei.
// Zeile im Eingang: Stand des beobachteten Ordners (zuletzt nachgesehen, nächster Blick, nicht erreichbar).
// Sichtbar nur, wenn das Beobachten eingeschaltet ist. Alle Sätze kommen fertig aus dem Kern.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { springen } from '../springen';
import type { OrdnerMeldung } from '../vertrag/ordner';
import './ordner.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** So oft holt die Zeile ihren Stand neu, damit „nächster Blick“ nicht veraltet. */
const NEU_LADEN_MS = 60_000;

export function OrdnerStand() {
  const { daten, setzen } = useAnsicht('ordner_ansicht');
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [meldung, setMeldung] = useState<Pick<OrdnerMeldung, 'text' | 'ton'> | null>(null);
  const aktiv = daten?.aktiv ?? false;

  // Hat das Programm im Hintergrund etwas übernommen, laden alle Ansichten neu (auch die Dokumentliste).
  useEffect(() => {
    if (!imProgramm) return;
    let abmelden: (() => void) | undefined;
    let beendet = false;
    void import('@tauri-apps/api/event').then(({ listen }) =>
      listen('ordner-abgeholt', () => datenGeaendert()).then((weg) => {
        if (beendet) weg();
        else abmelden = weg;
      }),
    );
    return () => {
      beendet = true;
      abmelden?.();
    };
  }, []);

  // Der Stand ändert sich auch ohne neue Dateien (letzter Blick, nicht erreichbar).
  useEffect(() => {
    if (!imProgramm || !aktiv) return;
    const takt = window.setInterval(() => {
      aufrufen('ordner_ansicht').then(setzen, () => undefined);
    }, NEU_LADEN_MS);
    return () => window.clearInterval(takt);
  }, [aktiv, setzen]);

  if (!daten || !daten.aktiv) return null;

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
    <section className="karte od-eingang" aria-label="Beobachteter Ordner" data-ordner-zeile>
      <span className="od-eingang__titel">Ordner</span>
      <span className={`pille pille--${daten.ton}`}>{daten.zustand}</span>
      <span className="od-eingang__text">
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
      <button
        type="button"
        className="knopf knopf--klein"
        onClick={() => springen({ seite: 'ki', reiter: 'ordner', id: null })}
      >
        Einstellungen →
      </button>
      {meldung && (
        <div className={`hinweis hinweis--${meldung.ton} od-eingang__meldung`} role="status">
          {meldung.text}
        </div>
      )}
    </section>
  );
}
