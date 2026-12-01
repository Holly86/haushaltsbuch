// Start (Vorlage KITTEN): oben die Kennzahl-Kacheln aus dem Kern (der Wert öffnet den Rechenweg),
// darunter „Was braucht Aufmerksamkeit?“ als kompakte Liste, rechts die Konten knapp.
// Es stehen nur Kennzahlen da, die der Kern für den Start liefert – keine erfundenen.
import { useCallback, useState } from 'react';
import '../aufgaben/aufgaben.css';
import { Kennzahl } from '../teile/Kennzahl';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import { ZuErledigen } from '../teile/ZuErledigen';
import type { StartAnsicht } from '../vertrag';

interface Eigenschaften {
  ansicht: StartAnsicht;
  /** Springt zu Geld › Konten und zeigt dort dieses Konto im Dialog. */
  onKonto: (kontoId: number) => void;
}

export function Start({ ansicht, onKonto }: Eigenschaften) {
  const [offen, setOffen] = useState<string | null>(null);
  const gewaehlt = ansicht.kennzahlen.find((k) => k.schluessel === offen) ?? null;

  const schliessen = useCallback(() => {
    setOffen((bisher) => {
      if (bisher) {
        // Fokus zurück auf den Wert, der den Rechenweg geöffnet hat.
        requestAnimationFrame(() => {
          document
            .querySelector<HTMLElement>(`.start__kennzahlen [data-kennzahl="${CSS.escape(bisher)}"]`)
            ?.closest<HTMLElement>('button')
            ?.focus();
        });
      }
      return null;
    });
  }, []);

  return (
    <div className="start">
      <div className="start__haupt">
        <section className="kennzahlen start__kennzahlen" aria-label="Kennzahlen">
          {ansicht.kennzahlen.map((kennzahl) => (
            <Kennzahl
              key={kennzahl.schluessel}
              titel={kennzahl.titel}
              wert={kennzahl.betrag}
              schluessel={kennzahl.schluessel}
              untertitel={kennzahl.untertitel}
              onRechenweg={() => setOffen(kennzahl.schluessel)}
            />
          ))}
        </section>

        <ZuErledigen />
      </div>

      <div className="start__seite">
        <section className="karte start__konten" aria-labelledby="start-konten-titel">
          <div className="karte__kopf">
            <h2 id="start-konten-titel" className="karte__titel">
              Konten
            </h2>
          </div>
          {ansicht.konten.length === 0 && <p className="karte__leer">Noch keine Konten angelegt.</p>}
          {ansicht.konten.map((konto) => (
            <button key={konto.id} type="button" className="kontozeile" onClick={() => onKonto(konto.id)}>
              <span className={`punkt punkt--${konto.zustand}`} aria-hidden="true" />
              <span className="kontozeile__text">
                <span className="kontozeile__name">{konto.name}</span>
                <span className="kontozeile__unter">
                  {konto.bank} · {konto.aktualitaet}
                </span>
              </span>
              <span className="kontozeile__stand zahl" data-kennzahl={konto.stand_schluessel}>
                {konto.stand.text}
              </span>
            </button>
          ))}
        </section>
      </div>

      {gewaehlt && (
        <Seitenpanel titel={`${gewaehlt.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={schliessen}>
          <Rechenweg
            zeilen={gewaehlt.rechenweg}
            ergebnisTitel={gewaehlt.titel}
            ergebnis={gewaehlt.betrag}
            schluessel={gewaehlt.schluessel}
          />
        </Seitenpanel>
      )}
    </div>
  );
}
