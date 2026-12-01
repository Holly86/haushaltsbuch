import { useId, useState } from 'react';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { AbschlussAnsicht, NachtragEingabe } from '../vertrag/abschluss';

interface Eigenschaften {
  ansicht: AbschlussAnsicht;
  fehler: string | null;
  onSchliessen: () => void;
  onBuchen: (nachtrag: NachtragEingabe) => void;
}

/** Nachtrag im abgeschlossenen Monat: Buchung mit Pflicht-Begründung. Die Liste bleibt sichtbar. */
export function NachtragPanel({ ansicht, fehler, onSchliessen, onBuchen }: Eigenschaften) {
  const [eingabe, setEingabe] = useState<NachtragEingabe>({
    konto_id: ansicht.nachtrag_konten[0]?.id ?? 0,
    datum: ansicht.nachtrag_datum,
    betrag: '',
    richtung: 'ausgabe',
    text: '',
    grund: '',
  });
  const formId = useId();
  const setzen = (teil: Partial<NachtragEingabe>) => setEingabe((e) => ({ ...e, ...teil }));
  return (
    <Seitenpanel
      titel={`Nachtrag im ${ansicht.titel}`}
      onSchliessen={onSchliessen}
      fuss={
        <>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="submit" form={formId} className="knopf knopf--haupt" disabled={eingabe.grund.trim() === ''}>
            Nachtrag buchen
          </button>
        </>
      }
    >
      <form
        id={formId}
        className="abschluss-panel__form abschluss-panel__form--spalte"
        onSubmit={(e) => {
          e.preventDefault();
          onBuchen(eingabe);
        }}
      >
        <p className="leise">
          Der Monat ist abgeschlossen. Ein Nachtrag wird normal gebucht und im Monat als begründete Differenz gezeigt.
        </p>
        <div className="feld">
          <label htmlFor="nachtrag-konto">Konto</label>
          <select
            id="nachtrag-konto"
            className="auswahl"
            value={eingabe.konto_id}
            onChange={(e) => setzen({ konto_id: Number(e.target.value) })}
          >
            {ansicht.nachtrag_konten.map((k) => (
              <option key={k.id} value={k.id}>
                {k.text}
              </option>
            ))}
          </select>
        </div>
        <div className="feld">
          <label htmlFor="nachtrag-datum">Datum</label>
          <input
            id="nachtrag-datum"
            className="eingabe"
            value={eingabe.datum}
            onChange={(e) => setzen({ datum: e.target.value })}
          />
        </div>
        <div className="reihe">
          <div className="feld reihe__dehnen">
            <label htmlFor="nachtrag-betrag">Betrag</label>
            <input
              id="nachtrag-betrag"
              className="eingabe"
              inputMode="decimal"
              value={eingabe.betrag}
              onChange={(e) => setzen({ betrag: e.target.value })}
            />
          </div>
          <div className="feld">
            <label htmlFor="nachtrag-richtung">Art</label>
            <select
              id="nachtrag-richtung"
              className="auswahl"
              value={eingabe.richtung}
              onChange={(e) => setzen({ richtung: e.target.value as NachtragEingabe['richtung'] })}
            >
              <option value="ausgabe">Ausgabe</option>
              <option value="einnahme">Einnahme</option>
            </select>
          </div>
        </div>
        <div className="feld">
          <label htmlFor="nachtrag-text">Gegenpartei oder Zweck</label>
          <input
            id="nachtrag-text"
            className="eingabe"
            value={eingabe.text}
            onChange={(e) => setzen({ text: e.target.value })}
          />
        </div>
        <div className="feld">
          <label htmlFor="nachtrag-grund">Warum erst jetzt? (Pflicht)</label>
          <textarea
            id="nachtrag-grund"
            className="eingabe abschluss-panel__text"
            value={eingabe.grund}
            onChange={(e) => setzen({ grund: e.target.value })}
          />
        </div>
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
      </form>
    </Seitenpanel>
  );
}
