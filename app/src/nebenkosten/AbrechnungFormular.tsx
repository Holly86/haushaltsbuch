// Nebenkostenabrechnung erfassen oder ändern. Alle Werte gehen als Text an den Kern; er prüft und liest sie.
import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import type { NkAbrechnungEingabe, NkPostenEingabe, NkWahl } from '../vertrag/nebenkosten';
import { DatumFeld } from '../teile/DatumFeld';

const LEERER_POSTEN: NkPostenEingabe = { id: null, bezeichnung: '', art: '', gesamt: '', schluessel: '', anteil: '' };

function Feld({ titel, hinweis, children }: { titel: string; hinweis?: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
      {hinweis && <span className="klein leise">{hinweis}</span>}
    </div>
  );
}

interface Eigenschaften {
  start: NkAbrechnungEingabe;
  arten: NkWahl[];
  onFertig: (id: number) => void;
  /** „Speichern“ steht in der Fußleiste des Dialogs und gehört über diese Kennung zum Formular. */
  formId: string;
}

export function AbrechnungFormular({ start, arten, onFertig, formId }: Eigenschaften) {
  const [e, setE] = useState<NkAbrechnungEingabe>(start);
  const aktion = useAktion();
  const setze = (teil: Partial<NkAbrechnungEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const postenSetzen = (i: number, teil: Partial<NkPostenEingabe>) =>
    setE((alt) => ({ ...alt, posten: alt.posten.map((p, j) => (j === i ? { ...p, ...teil } : p)) }));

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    let id = 0;
    const ok = await aktion.ausfuehren(async () => {
      id = await aufrufen('nebenkosten_speichern', { eingabe: e });
    });
    if (ok) onFertig(id);
  };

  const text = (titel: string, feld: keyof NkAbrechnungEingabe, platzhalter = '', hinweis?: string) => (
    <Feld titel={titel} hinweis={hinweis}>
      {(id) =>
        platzhalter === 'TT.MM.JJJJ' ? (
          <DatumFeld
            id={id}
            wert={String(e[feld] ?? '')}
            onWert={(wert) => setze({ [feld]: wert } as Partial<NkAbrechnungEingabe>)}
          />
        ) : (
          <input
            id={id}
            className="eingabe"
            placeholder={platzhalter}
            value={String(e[feld] ?? '')}
            onChange={(x) => setze({ [feld]: x.target.value } as Partial<NkAbrechnungEingabe>)}
          />
        )
      }
    </Feld>
  );

  return (
    <form id={formId} className="bz-formular" onSubmit={(ereignis) => void speichern(ereignis)} aria-label="Nebenkostenabrechnung">
      {text('Abrechnung von', 'vermieter', 'Vermieter oder Hausverwaltung')}
      <Feld titel="Anschrift dafür" hinweis="für den Widerspruch; leer = Platzhalter">
        {(id) => (
          <textarea
            id={id}
            className="eingabe"
            rows={2}
            value={e.vermieter_anschrift}
            onChange={(x) => setze({ vermieter_anschrift: x.target.value })}
          />
        )}
      </Feld>
      {text('Wohnung', 'objekt', 'z. B. Lindenallee 5, 2. OG links')}
      <div className="bz-formular__zeile">
        {text('Zeitraum von', 'von', 'TT.MM.JJJJ')}
        {text('bis', 'bis', 'TT.MM.JJJJ')}
      </div>
      {text('Angekommen am', 'zugang', 'TT.MM.JJJJ', 'Ab hier laufen 12 Monate für Einwände.')}
      <div className="bz-formular__zeile">
        {text('Wohnfläche in m²', 'flaeche', 'z. B. 72,50')}
        {text('Fläche des Hauses in m²', 'gesamtflaeche', 'falls angegeben')}
      </div>
      <div className="bz-formular__zeile">
        {text('Ihre Kosten in €', 'kosten', 'Summe Ihres Anteils')}
        {text('Vorauszahlungen in €', 'vorauszahlungen')}
      </div>
      <div className="bz-formular__zeile">
        {text('Ergebnis in €', 'ergebnis', 'ohne Vorzeichen')}
        <Feld titel="Ergebnis ist">
          {(id) => (
            <select id={id} className="auswahl" value={e.ergebnis_art} onChange={(x) => setze({ ergebnis_art: x.target.value })}>
              <option value="nachzahlung">Nachzahlung</option>
              <option value="erstattung">Erstattung</option>
            </select>
          )}
        </Feld>
      </div>

      <fieldset className="nk-formular__posten">
        <legend>Posten (Ihr Anteil laut Abrechnung)</legend>
        {e.posten.map((p, i) => (
          <div key={p.id ?? `neu-${i}`} className="nk-formular__posten-zeile">
            <div className="bz-formular__zeile">
              <Feld titel="Bezeichnung">
                {(id) => (
                  <input id={id} className="eingabe" value={p.bezeichnung} onChange={(x) => postenSetzen(i, { bezeichnung: x.target.value })} />
                )}
              </Feld>
              <Feld titel="Ihr Anteil in €">
                {(id) => (
                  <input
                    id={id}
                    className="eingabe"
                    inputMode="decimal"
                    value={p.anteil}
                    onChange={(x) => postenSetzen(i, { anteil: x.target.value })}
                  />
                )}
              </Feld>
            </div>
            <div className="bz-formular__zeile">
              <Feld titel="Kostenart">
                {(id) => (
                  <select id={id} className="auswahl" value={p.art} onChange={(x) => postenSetzen(i, { art: x.target.value })}>
                    {arten.map((a) => (
                      <option key={a.wert} value={a.wert}>
                        {a.text}
                      </option>
                    ))}
                  </select>
                )}
              </Feld>
              <Feld titel="Haus gesamt in €">
                {(id) => (
                  <input
                    id={id}
                    className="eingabe"
                    inputMode="decimal"
                    value={p.gesamt}
                    onChange={(x) => postenSetzen(i, { gesamt: x.target.value })}
                  />
                )}
              </Feld>
            </div>
            <button
              type="button"
              className="knopf knopf--klein"
              onClick={() => setE((alt) => ({ ...alt, posten: alt.posten.filter((_, j) => j !== i) }))}
            >
              Posten entfernen
            </button>
          </div>
        ))}
        <button
          type="button"
          className="knopf knopf--klein"
          onClick={() => setE((alt) => ({ ...alt, posten: [...alt.posten, { ...LEERER_POSTEN }] }))}
        >
          + Posten
        </button>
      </fieldset>

      <Feld titel="Notiz">
        {(id) => <textarea id={id} className="eingabe" rows={2} value={e.notiz} onChange={(x) => setze({ notiz: x.target.value })} />}
      </Feld>
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
    </form>
  );
}
