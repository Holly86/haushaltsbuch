// Gemeinsamer Baustein (Schritt 2, AP0): einen Entwurf aus dem Kern zeigen, kopieren, als Datei speichern.
// Verschickt wird nichts – der Mensch prüft und versendet selbst.
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import type { Schreiben } from '../vertrag/schreiben';
import { Hinweis } from './Hinweis';

export function SchreibenEntwurf({ schreiben }: { schreiben: Schreiben }) {
  const [meldung, setMeldung] = useState<string | null>(null);

  const kopieren = async () => {
    try {
      await navigator.clipboard.writeText(schreiben.brief);
      setMeldung('Kopiert. Jetzt in E-Mail oder Textverarbeitung einfügen.');
    } catch {
      setMeldung('Kopieren ging nicht. Bitte den Text markieren und mit Strg C kopieren.');
    }
  };

  const speichern = async () => {
    try {
      const ergebnis = await aufrufen('schreiben_speichern', {
        dateiname: schreiben.dateiname,
        text: schreiben.brief,
      });
      setMeldung(ergebnis ?? 'Nicht gespeichert.');
    } catch (grund) {
      setMeldung(fehlertext(grund));
    }
  };

  return (
    <section className="schreiben" aria-label={`Entwurf: ${schreiben.titel}`} data-schreiben>
      <Hinweis>{schreiben.hinweis}</Hinweis>
      <label className="feld">
        <span className="feld__titel">Entwurf</span>
        <textarea
          className="eingabe"
          readOnly
          rows={16}
          value={schreiben.brief}
          style={{ width: '100%', height: 'auto', minHeight: 360, fontFamily: 'inherit', resize: 'vertical' }}
        />
      </label>
      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 8 }}>
        <button type="button" className="knopf" onClick={() => void kopieren()}>
          Text kopieren
        </button>
        <button type="button" className="knopf" onClick={() => void speichern()}>
          Als Datei speichern
        </button>
      </div>
      {meldung && (
        <p className="karte__leer" role="status">
          {meldung}
        </p>
      )}
    </section>
  );
}
