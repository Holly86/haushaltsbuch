// R2 · Speicherort: gemeinsame Teile für die Entsperren-Seite und System › Daten und Sicherung.
// Alle Sätze kommen aus dem Kern (Zustand, Antworten der Befehle); hier wird nur angezeigt.
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import type { Zustand } from '../vertrag';
import { Dialog } from './Dialog';
import { Pfad } from './Pfad';
import './speicherort.css';

/** Warnung zum Ort (OneDrive, gemerkter Ort nicht erreichbar). Bleibt sichtbar, nie hinter „?“. */
export function OrtHinweis({ zustand }: { zustand: Zustand }) {
  if (!zustand.ort_hinweis) return null;
  return (
    <div className="hinweis hinweis--achtung" role="status" data-ort-hinweis>
      {zustand.ort_hinweis}
    </div>
  );
}

interface FrageEigenschaften {
  zustand: Zustand;
  /** Neuer Zustand und der Satz aus dem Kern („… ist entfernt.“ / „… bleibt liegen …“). */
  onErledigt: (zustand: Zustand, text: string) => void;
}

/**
 * Nach einem Umzug: Rückfrage, was mit der alten Datei geschieht. Ohne ausdrückliches „Entfernen“
 * bleibt sie liegen. Wird der Dialog nur geschlossen, steht darunter ein Hinweis mit Knopf, um
 * später zu entscheiden.
 */
export function AlteDateiFrage({ zustand, onErledigt }: FrageEigenschaften) {
  const [offen, setOffen] = useState(true);
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const alt = zustand.alte_datei;
  if (!alt) return null;

  const entscheiden = async (entfernen: boolean) => {
    setBeschaeftigt(true);
    setFehler(null);
    try {
      const antwort = await aufrufen('speicherort_alte_datei', { entfernen });
      setOffen(false);
      onErledigt(antwort.zustand, antwort.text);
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
    }
  };

  return (
    <>
      <div className="hinweis hinweis--info sy-alte-datei" role="status" data-alte-datei>
        <span>
          Die alte Haushaltsdatei liegt noch unter <Pfad pfad={alt} />.
        </span>
        <button type="button" className="knopf knopf--klein" onClick={() => setOffen(true)}>
          Entscheiden …
        </button>
      </div>
      {offen && (
        <Dialog
          titel="Alte Haushaltsdatei entfernen?"
          breite="schmal"
          onSchliessen={() => setOffen(false)}
          merkmale={{ 'data-alte-datei-dialog': '' }}
          fuss={
            <>
              <button type="button" className="knopf" disabled={beschaeftigt} onClick={() => void entscheiden(true)}>
                Endgültig entfernen
              </button>
              <button
                type="button"
                className="knopf knopf--dunkel"
                disabled={beschaeftigt}
                onClick={() => void entscheiden(false)}
              >
                Behalten
              </button>
            </>
          }
        >
          <div className="ort-dialog">
            <p>
              Die Kopie am neuen Ort ist geprüft und wird ab jetzt benutzt. Die alte Datei liegt noch unter{' '}
              <strong>
                <Pfad pfad={alt} />
              </strong>
              .
            </p>
            <p className="leise">
              Entfernen lässt sich nicht rückgängig machen. Behalten heißt: Sie bleibt als Kopie vom Stand des Umzugs
              liegen – bitte nicht mehr mit ihr weiterarbeiten.
            </p>
            {fehler && (
              <div className="hinweis hinweis--fehler" role="alert">
                {fehler}
              </div>
            )}
          </div>
        </Dialog>
      )}
    </>
  );
}
