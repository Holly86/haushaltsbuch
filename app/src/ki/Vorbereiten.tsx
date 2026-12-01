// S5 · „Offenes mit der KI vorbereiten“: Rückfragen zu Belegen, Käufe ohne erkannte Zahlung und
// unbekannte Nebenkosten-Posten einmal an die KI geben. Ohne KI bleibt alles als Rückfrage.
import { useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen } from '../api';
import type { KiTeil } from '../seiten/Ki';
import type { KiVorbereitet } from '../vertrag/ki';

export function Vorbereiten({ ansicht, gesperrt, aendern }: KiTeil) {
  const [ergebnis, setErgebnis] = useState<KiVorbereitet | null>(null);
  const v = ansicht.vorbereiten;

  const starten = () =>
    aendern(async () => {
      setErgebnis(null);
      const antwort = await aufrufen('ki_offenes_vorbereiten');
      setErgebnis(antwort.ergebnis);
      datenGeaendert();
      return antwort.ansicht;
    });

  return (
    <section className="karte" aria-label="Offenes mit der KI vorbereiten" style={{ marginTop: 16 }}>
      <div className="karte__kopf">
        <h2 className="karte__titel">Offenes mit der KI vorbereiten</h2>
      </div>
      <div className="karte__inhalt ki-felder">
        <p className="klein" data-ki-vorbereiten>
          {v.text}
        </p>
        <div className="ki-zeile">
          <button type="button" className="knopf" disabled={gesperrt || !v.moeglich} onClick={() => void starten()}>
            Jetzt vorbereiten
          </button>
        </div>
        {ergebnis && (
          <div className={`hinweis hinweis--${ergebnis.ton}`} role="status" data-ki-vorbereitet>
            {ergebnis.text}
            {ergebnis.saetze.length > 0 && (
              <ul className="ki-saetze">
                {ergebnis.saetze.map((s) => (
                  <li key={s}>{s}</li>
                ))}
              </ul>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
