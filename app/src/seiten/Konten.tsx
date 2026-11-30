import { useCallback } from 'react';
import { useAnsicht } from '../ansicht';
import { Rechenweg } from '../teile/Rechenweg';
import { Reiter } from '../teile/Reiter';
import { Seitenpanel } from '../teile/Seitenpanel';

interface Eigenschaften {
  /** Konto, das im Seitenpanel gezeigt wird (oder keins). */
  gewaehlt: number | null;
  onWahl: (kontoId: number | null) => void;
}

export function Konten({ gewaehlt, onWahl }: Eigenschaften) {
  const { daten, fehler } = useAnsicht('konten_ansicht');
  const konto = daten?.konten.find((k) => k.id === gewaehlt) ?? null;

  const schliessen = useCallback(() => {
    onWahl(null);
    if (gewaehlt !== null) {
      // Fokus zurück auf die Zeile, zu der das Panel gehörte.
      requestAnimationFrame(() => {
        document.querySelector<HTMLElement>(`[data-konto-zeile="${gewaehlt}"]`)?.focus();
      });
    }
  }, [gewaehlt, onWahl]);

  return (
    <>
      <Reiter namen={['Konten', 'Buchungen', 'Vorschau', 'Monatsabschluss']} aktiv="Konten" />

      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {daten && (
        <div className="spalten">
          <section className="karte spalten__breit schiebekasten" aria-label="Konten">
            <div className="tabelle">
              <div className="tabelle__kopf" aria-hidden="true">
                <span>Konto</span>
                <span>Zugang</span>
                <span className="rechts">Stand</span>
                <span>Aktualität</span>
              </div>
              {daten.konten.length === 0 && (
                <p className="karte__leer">Noch keine Konten angelegt. Das kommt im nächsten Schritt.</p>
              )}
              {daten.konten.map((zeile) => (
                <button
                  key={zeile.id}
                  type="button"
                  className="tabellenzeile"
                  data-konto-zeile={zeile.id}
                  aria-expanded={zeile.id === gewaehlt}
                  onClick={() => onWahl(zeile.id)}
                >
                  <span>
                    <span className="tabellenzeile__name">{zeile.name}</span>
                    <span className="tabellenzeile__unter">
                      {zeile.bank} · {zeile.art}
                    </span>
                  </span>
                  <span className="tabellenzeile__zugang">{zeile.zugang}</span>
                  <span className="zahl rechts fett" data-kennzahl={zeile.stand_schluessel}>
                    {zeile.stand.text}
                  </span>
                  <span>
                    <span className={`pille pille--${zeile.zustand}`}>{zeile.aktualitaet}</span>
                  </span>
                </button>
              ))}
              <div className="tabelle__summe">
                <span>Summe</span>
                <span />
                <span className="zahl rechts" data-kennzahl={daten.summe.schluessel}>
                  {daten.summe.betrag.text}
                </span>
                <span />
              </div>
              <p className="tabelle__fuss">
                Den Stand rechnet das Programm selbst. Ein Klick auf ein Konto zeigt, wie gerechnet wurde.
              </p>
            </div>
          </section>

          {konto && (
            <Seitenpanel titel={`${konto.name} · ${konto.bank}`} onSchliessen={schliessen}>
              <div className="seitenpanel__gross">
                <span className="kennzahl__titel">Stand</span>
                <span className="kennzahl__wert zahl" data-kennzahl={konto.stand_schluessel}>
                  {konto.stand.text}
                </span>
              </div>
              <h3 className="abschnitt-titel">Wie gerechnet?</h3>
              <Rechenweg
                zeilen={konto.rechenweg}
                ergebnisTitel="Stand"
                ergebnis={konto.stand}
                schluessel={konto.stand_schluessel}
              />
              <div className="angabe">
                <span className="angabe__name">Zugang</span>
                <span className="angabe__wert">
                  <strong>{konto.zugang}</strong>
                </span>
              </div>
              <div className="angabe">
                <span className="angabe__name">Art</span>
                <span className="angabe__wert">
                  <strong>{konto.art}</strong>
                </span>
              </div>
              <div className="angabe">
                <span className="angabe__name">Aktualität</span>
                <span className="angabe__wert">
                  <span className={`pille pille--${konto.zustand}`}>
                    {konto.aktualitaet}
                  </span>
                </span>
              </div>
            </Seitenpanel>
          )}
        </div>
      )}
    </>
  );
}
