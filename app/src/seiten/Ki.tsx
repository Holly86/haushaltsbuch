// P5 · KI und Automatik (docs/PLAN-SCHRITT-2.md). Nur dieses Arbeitspaket ändert diese Datei.
// Die Seite zeigt nur an: Jede Zahl und jeder Satz kommt fertig aus dem Kern (kern::ki::ansicht).
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useAnsicht } from '../ansicht';
import { startReiter } from '../bereiche';
import { Anbindung } from '../ki/Anbindung';
import { Automatik } from '../ki/Automatik';
import { kiZustandGeaendert } from '../ki/erklaerenZustand';
import { Protokoll } from '../ki/Protokoll';
import { Schritte } from '../ki/Schritte';
import '../ki/ki.css';
import { OrdnerEinstellungen, VERFUEGBAR as ORDNER_DA } from '../ordner/OrdnerEinstellungen';
import { PaperlessEinstellungen, VERFUEGBAR as PAPERLESS_DA } from '../paperless/PaperlessEinstellungen';
import { Reiter } from '../teile/Reiter';
import type { KiAnsicht } from '../vertrag/ki';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

// Schritt 3: Reiter Paperless (S4), sobald er Inhalt hat.
const NAMEN = ['Automatik und Datenschutz', 'Anbindung und Kosten', 'Protokoll', ...(PAPERLESS_DA ? ['Paperless'] : []),
  ...(ORDNER_DA ? ['Ordner'] : [])];

/** Was die Reiter gemeinsam brauchen: die Ansicht und ein Weg, sie zu ändern. */
export interface KiTeil {
  ansicht: KiAnsicht;
  /** Nichts ändern: nur zum Ansehen geöffnet oder gerade beschäftigt. */
  gesperrt: boolean;
  /** Führt einen Befehl aus, der die neue Ansicht liefert. Gibt bei Erfolg `true` zurück. */
  aendern: (arbeit: () => Promise<KiAnsicht>) => Promise<boolean>;
  /** Setzt eine Einstellung `ki.…`. */
  setzen: (schluessel: string, wert: string) => Promise<boolean>;
}

export function Ki() {
  const { daten, fehler, setzen: ansichtSetzen } = useAnsicht('ki_ansicht');
  const [reiter, setReiter] = useState(() => startReiter(NAMEN, NAMEN));
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [aenderFehler, setAenderFehler] = useState<string | null>(null);

  async function aendern(arbeit: () => Promise<KiAnsicht>): Promise<boolean> {
    setBeschaeftigt(true);
    setAenderFehler(null);
    try {
      ansichtSetzen(await arbeit());
      // T3: „Erklären“ am Rechenweg zeigt sich nur, wenn die KI bereit ist.
      kiZustandGeaendert();
      return true;
    } catch (grund) {
      setAenderFehler(fehlertext(grund));
      return false;
    } finally {
      setBeschaeftigt(false);
    }
  }

  const setzen = (schluessel: string, wert: string) =>
    aendern(() => aufrufen('ki_einstellung_setzen', { schluessel, wert }));

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <>
          <div className="ki-kopf">
            <p className="ki-kopf__text">{daten.hinweis}</p>
            <span className="ki-kopf__kosten">
              {daten.kosten.titel}:{' '}
              <span className="zahl" data-kennzahl={daten.kosten.schluessel}>
                {daten.kosten.betrag.text}
              </span>{' '}
              von <span className="zahl">{daten.anbindung.budget_text}</span>
            </span>
          </div>
          <div className="ki-reiter">
            <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={NAMEN} onWahl={setReiter} />
          </div>
          {aenderFehler && (
            <div className="hinweis hinweis--fehler" role="alert" style={{ marginBottom: 16 }}>
              {aenderFehler}
            </div>
          )}
          {(() => {
            const teil: KiTeil = { ansicht: daten, gesperrt: beschaeftigt || daten.nur_lesen, aendern, setzen };
            if (reiter === NAMEN[1]) return <Anbindung {...teil} />;
            if (reiter === NAMEN[2])
              return (
                <>
                  <Schritte {...teil} />
                  <div style={{ marginTop: 16 }}>
                    <Protokoll ansicht={daten} />
                  </div>
                </>
              );
            if (reiter === 'Paperless') return <PaperlessEinstellungen />;
            if (reiter === 'Ordner') return <OrdnerEinstellungen />;
            return <Automatik {...teil} />;
          })()}
        </>
      )}
    </>
  );
}
