// U4 · Eine Einstellung an ihrem eigenen Ort ändern (Sicherung, KI, PSD2 …): Zeile mit Klartext
// und „Ändern“; das Seitenpanel ist dasselbe wie unter Einstellungen › Berechnung. Der Kern nimmt
// nur Einstellungen dieses Orts an und prüft mit den Regeln des Orts (kern::einstellungen::seite).
import { useCallback, useEffect, useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { EinstellungAmOrt as Daten, EinstellungOrt } from '../vertrag/einstellungen';
import { EinstellungPanel } from './Berechnung';
import './einstellungen.css';

interface Eigenschaften {
  ort: EinstellungOrt;
  schluessel: string;
  /** Beschriftung links; ohne Angabe der Titel der Einstellung. */
  name?: string;
  /** „angabe“: wie die Angaben-Zeilen einer Karte (Sicherung); sonst eine schlichte Zeile. */
  darstellung?: 'angabe' | 'zeile';
  /** Steht schon in einem Seitenpanel (z. B. Konto): Eingabe klappt darunter auf statt eines zweiten Panels. */
  eingebettet?: boolean;
}

export function EinstellungAmOrt({ ort, schluessel, name, darstellung = 'zeile', eingebettet = false }: Eigenschaften) {
  const [daten, setDaten] = useState<Daten | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [offen, setOffen] = useState(false);
  const knopf = useRef<HTMLButtonElement>(null);

  const laden = useCallback(() => {
    aufrufen('einstellung_am_ort', { ort, schluessel }).then(
      (antwort) => {
        setDaten(antwort);
        setFehler(null);
      },
      (grund: unknown) => setFehler(fehlertext(grund)),
    );
  }, [ort, schluessel]);

  useEffect(laden, [laden]);

  const schliessen = useCallback(() => {
    setOffen(false);
    requestAnimationFrame(() => knopf.current?.focus());
  }, []);

  if (!daten) {
    return fehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    ) : null;
  }

  const z = daten.zeile;
  const beschriftung = name ?? z.titel;
  const panelId = `es-am-ort-${schluessel.replaceAll('.', '-')}`;
  const panel = (
    <EinstellungPanel
      key={z.schluessel}
      zeile={z}
      nurLesen={daten.nur_lesen}
      ort={ort}
      nachher={laden}
      hauptknopf={!eingebettet}
    />
  );
  const wert = (
    <>
      <strong data-am-ort-wert>{z.wert_text}</strong>
      {z.geaendert && <span className="pille pille--info">geändert</span>}
    </>
  );
  const aendern = (
    <button
      ref={knopf}
      type="button"
      className="knopf"
      aria-expanded={offen}
      aria-controls={eingebettet && offen ? panelId : undefined}
      onClick={() => (offen ? schliessen() : setOffen(true))}
    >
      {eingebettet && offen ? 'Zuklappen' : 'Ändern'}
      <span className="nur-vorlesen"> {beschriftung}</span>
    </button>
  );

  return (
    <>
      {darstellung === 'angabe' ? (
        <div className="angabe angabe--breit" data-einstellung-am-ort={schluessel}>
          <span className="angabe__name">{beschriftung}</span>
          <span className="angabe__wert">
            <span className="es-ort__wert">{wert}</span>
          </span>
          {aendern}
        </div>
      ) : (
        <div className="es-ort" data-einstellung-am-ort={schluessel}>
          <span className="es-ort__name">{beschriftung}</span>
          <span className="es-ort__wert">{wert}</span>
          {aendern}
          {eingebettet && offen && (
            <div id={panelId} className="es-ort__panel" role="group" aria-label={z.titel}>
              {panel}
            </div>
          )}
        </div>
      )}
      {!eingebettet && offen && (
        <Seitenpanel titel={z.titel} onSchliessen={schliessen} schwebend>
          {panel}
        </Seitenpanel>
      )}
    </>
  );
}
