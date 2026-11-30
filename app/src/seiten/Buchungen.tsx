// AP3 · Geld › Buchungen (docs/PLAN-SCHRITT-1.md). Nur dieses Arbeitspaket ändert diese Datei.
import { useCallback, useEffect, useState } from 'react';
import { reiterAusAdresse } from '../bereiche';
import { idAusAdresse } from '../springen';
import '../buchungen/buchungen.css';
import { BuchungPanel } from '../buchungen/BuchungPanel';
import { Buchungsliste } from '../buchungen/Buchungsliste';
import { Filterleiste } from '../buchungen/Filterleiste';
import { Kategoriesummen } from '../buchungen/Kategoriesummen';
import { useLaden } from '../buchungen/laden';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type { BuchungsAnfrage } from '../vertrag/buchungen';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

const LEER: BuchungsAnfrage = { monat: null, konto: null, kategorie: '', person: '', text: '', seite: null };

type Panel = { art: 'buchung'; id: number } | { art: 'rechenweg'; kennzahl: Kennzahl } | null;

export function Buchungen() {
  const [anfrage, setAnfrage] = useState<BuchungsAnfrage>(LEER);
  const [textEingabe, setTextEingabe] = useState('');
  // Sprung „→“ auf eine bestimmte Buchung (?reiter=buchungen&id=…) öffnet sie gleich im Seitenpanel.
  const [panel, setPanel] = useState<Panel>(() => {
    const id = idAusAdresse();
    return id !== null && reiterAusAdresse() === 'buchungen' ? { art: 'buchung', id } : null;
  });
  const { daten, fehler } = useLaden('buchungen_ansicht', { anfrage });

  // Die Textsuche wartet kurz, bis nicht mehr getippt wird.
  useEffect(() => {
    const zeit = window.setTimeout(() => {
      setAnfrage((alt) => (alt.text === textEingabe ? alt : { ...alt, text: textEingabe, seite: null }));
    }, 300);
    return () => window.clearTimeout(zeit);
  }, [textEingabe]);

  const filtern = useCallback((teil: Partial<BuchungsAnfrage>) => {
    setAnfrage((alt) => ({ ...alt, seite: null, ...teil }));
  }, []);

  const gewaehlteBuchung = panel?.art === 'buchung' ? panel.id : null;

  const schliessen = useCallback(() => {
    const zurueck = gewaehlteBuchung;
    setPanel(null);
    if (zurueck !== null) {
      requestAnimationFrame(() => {
        document.querySelector<HTMLElement>(`[data-buchung-zeile="${zurueck}"]`)?.focus();
      });
    }
  }, [gewaehlteBuchung]);

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {daten && (
        <>
          <Filterleiste
            ansicht={daten}
            anfrage={anfrage}
            text={textEingabe}
            onText={setTextEingabe}
            onFilter={filtern}
          />

          {daten.hinweis && (
            <div className="hinweis hinweis--info" role="status">
              {daten.hinweis}
            </div>
          )}

          <div className="spalten">
            <section className="karte spalten__breit schiebekasten" aria-label="Buchungen">
              <Buchungsliste
                ansicht={daten}
                gewaehlt={gewaehlteBuchung}
                onWahl={(id) => setPanel({ art: 'buchung', id })}
                onRechenweg={(kennzahl) => setPanel({ art: 'rechenweg', kennzahl })}
                onSeite={(seite) => setAnfrage((alt) => ({ ...alt, seite }))}
              />
            </section>

            {panel?.art === 'buchung' && <BuchungPanel key={panel.id} id={panel.id} onSchliessen={schliessen} />}
            {panel?.art === 'rechenweg' && (
              <Seitenpanel titel={panel.kennzahl.titel} onSchliessen={schliessen}>
                <div className="seitenpanel__gross">
                  <span className="kennzahl__titel">Summe</span>
                  <span className="kennzahl__wert zahl" data-kennzahl={panel.kennzahl.schluessel}>
                    {panel.kennzahl.betrag.text}
                  </span>
                </div>
                <h3 className="abschnitt-titel">Wie gerechnet?</h3>
                <Rechenweg
                  zeilen={panel.kennzahl.rechenweg}
                  ergebnisTitel="Summe"
                  ergebnis={panel.kennzahl.betrag}
                  schluessel={panel.kennzahl.schluessel}
                />
              </Seitenpanel>
            )}
            {panel === null && <Kategoriesummen ansicht={daten} onWahl={(wert) => filtern({ kategorie: wert })} />}
          </div>
        </>
      )}
    </>
  );
}
