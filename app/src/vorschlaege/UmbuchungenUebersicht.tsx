// „8 Umbuchungen erkannt, davon 6 regelmäßig“ (Schritt 7 · U): ein kleiner Knopf in der Summenzeile
// der Buchungen. Er öffnet die Liste der Umbuchungen des Monats im Dialog – von → an, Betrag, ob
// beide Seiten eingelesen sind und ob sie regelmäßig (geplant oder noch nicht) ist. Alle Texte und
// Zahlen kommen fertig aus dem Kern; eine Zeile öffnet die Buchung.
import { useState } from 'react';
import { Dialog } from '../teile/Dialog';
import type { UmbuchungenUebersicht as Uebersicht } from '../vertrag/buchungen';
import './vorschlaege.css';

interface Eigenschaften {
  uebersicht: Uebersicht;
  /** Öffnet die Buchung (wie ein Klick in der Liste). */
  onWahl: (umsatzId: number) => void;
}

export function UmbuchungenUebersicht({ uebersicht, onWahl }: Eigenschaften) {
  const [offen, setOffen] = useState(false);
  return (
    <>
      <button
        type="button"
        className="bu-summe-knopf ub-knopf"
        data-umbuchungen-knopf
        title="Umbuchungen zwischen eigenen Konten ansehen"
        onClick={() => setOffen(true)}
      >
        {uebersicht.text}
      </button>
      {offen && (
        <Dialog
          titel="Umbuchungen"
          untertitel={uebersicht.text}
          breite="breit"
          onSchliessen={() => setOffen(false)}
          merkmale={{ 'data-umbuchungen-dialog': '' }}
        >
          <p className="ub-hinweis">{uebersicht.hinweis}</p>
          <div className="schiebekasten">
            <div className="tabelle ub-tabelle" role="table" aria-label="Umbuchungen">
              <div className="tabelle__kopf" role="row">
                <span role="columnheader">Datum</span>
                <span role="columnheader">Von → an</span>
                <span role="columnheader">Regelmäßig</span>
                <span role="columnheader" className="rechts">
                  Betrag
                </span>
              </div>
              {uebersicht.zeilen.map((z) => (
                <button
                  key={z.umsatz_id}
                  type="button"
                  className="tabellenzeile"
                  data-umbuchung-zeile={z.umsatz_id}
                  onClick={() => {
                    setOffen(false);
                    onWahl(z.umsatz_id);
                  }}
                >
                  <span className="zahl">{z.datum}</span>
                  <span>
                    <span className="tabellenzeile__name">{z.weg}</span>
                    <span className="tabellenzeile__unter">{z.art}</span>
                  </span>
                  <span>
                    {z.regelmaessig ? (
                      <span className={`pille ${z.geplant ? 'pille--gut' : 'pille--info'}`}>
                        {z.regelmaessig}
                      </span>
                    ) : (
                      <span className="tabellenzeile__unter">einzeln</span>
                    )}
                  </span>
                  <span className="zahl rechts fett">{z.betrag.text}</span>
                </button>
              ))}
            </div>
          </div>
        </Dialog>
      )}
    </>
  );
}
