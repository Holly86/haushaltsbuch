import { useCallback, useState } from 'react';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { StartAnsicht } from '../vertrag';

interface Eigenschaften {
  ansicht: StartAnsicht;
  /** Springt zu Geld › Konten und zeigt dort dieses Konto im Seitenpanel. */
  onKonto: (kontoId: number) => void;
}

export function Start({ ansicht, onKonto }: Eigenschaften) {
  const [offen, setOffen] = useState<string | null>(null);
  const gewaehlt = ansicht.kennzahlen.find((k) => k.schluessel === offen) ?? null;

  const schliessen = useCallback(() => {
    setOffen((bisher) => {
      if (bisher) {
        // Fokus zurück auf den Knopf, der das Panel geöffnet hat.
        requestAnimationFrame(() => {
          document.querySelector<HTMLElement>(`[data-rechenweg-knopf="${CSS.escape(bisher)}"]`)?.focus();
        });
      }
      return null;
    });
  }, []);

  return (
    <>
      <section className="kennzahlen" aria-label="Kennzahlen">
        {ansicht.kennzahlen.map((kennzahl) => (
          <div key={kennzahl.schluessel} className="karte kennzahl">
            <span className="kennzahl__titel">{kennzahl.titel}</span>
            <span className="kennzahl__wert zahl" data-kennzahl={kennzahl.schluessel}>
              {kennzahl.betrag.text}
            </span>
            <button
              type="button"
              className="knopf knopf--klein"
              data-rechenweg-knopf={kennzahl.schluessel}
              aria-expanded={offen === kennzahl.schluessel}
              onClick={() => setOffen(kennzahl.schluessel)}
            >
              Wie gerechnet?
            </button>
          </div>
        ))}
      </section>

      <div className="spalten">
        <div className="spalten__breit">
          <section className="karte" aria-label="Zu erledigen">
            <div className="karte__kopf">
              <h2 className="karte__titel">Zu erledigen</h2>
            </div>
            <p className="karte__leer">Noch nichts zu entscheiden.</p>
          </section>
        </div>

        <div className="spalten__schmal">
          <section className="karte" aria-label="Konten">
            <div className="karte__kopf">
              <h2 className="karte__titel">Konten</h2>
            </div>
            {ansicht.konten.length === 0 && (
              <p className="karte__leer">Noch keine Konten angelegt. Das kommt im nächsten Schritt.</p>
            )}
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
      </div>

      {gewaehlt && (
        <Seitenpanel titel={`${gewaehlt.titel} – wie gerechnet?`} onSchliessen={schliessen} schwebend>
          <Rechenweg
            zeilen={gewaehlt.rechenweg}
            ergebnisTitel={gewaehlt.titel}
            ergebnis={gewaehlt.betrag}
            schluessel={gewaehlt.schluessel}
          />
        </Seitenpanel>
      )}
    </>
  );
}
