import { useState } from 'react';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { AbschlussZeile } from '../vertrag/abschluss';
import { SprungKnopf } from './OffenePunkte';
import { pillenKlasse } from './Saldentabelle';

interface Eigenschaften {
  zeile: AbschlussZeile;
  endeTitel: string;
  onSchliessen: () => void;
  /** Gezählten Bestand speichern (nur von Hand geführte Konten). */
  onZaehlen: (betrag: string) => void;
  /** Unbegründete Differenz seit dem Abschluss begründen. */
  onBegruenden: () => void;
  /** Fehler beim Speichern (bleibt im Dialog stehen). */
  fehler?: string | null;
}

/** Einzelheiten eines Kontos im Monat: wie gerechnet, Vergleich mit dem Nachweis, Zählen. */
export function KontoPanel({ zeile, endeTitel, onSchliessen, onZaehlen, onBegruenden, fehler }: Eigenschaften) {
  const [betrag, setBetrag] = useState(zeile.zaehlen?.vorschlag ?? '');
  return (
    <Seitenpanel titel={zeile.name} onSchliessen={onSchliessen} schwebend>
      <div className="seitenpanel__gross">
        <span className="kennzahl__titel">{endeTitel}</span>
        <span className="kennzahl__wert zahl" data-kennzahl={zeile.ende.schluessel}>
          {zeile.ende.betrag.text}
        </span>
      </div>
      <div className="angabe angabe--erste">
        <span className="angabe__name">Ergebnis</span>
        <span className="angabe__wert">
          <span className={pillenKlasse(zeile.ton)}>{zeile.status_text}</span>
          <span className="angabe__notiz">{zeile.erklaerung}</span>
        </span>
      </div>
      <h3 className="abschnitt-titel">Wie gerechnet?</h3>
      <Rechenweg
        zeilen={zeile.rechenweg}
        ergebnisTitel={endeTitel}
        ergebnis={zeile.ende.betrag}
        schluessel={zeile.ende.schluessel}
      />
      {zeile.vergleich.length > 0 && (
        <>
          <h3 className="abschnitt-titel">Vergleich mit dem Nachweis</h3>
          {zeile.differenz ? (
            <Rechenweg
              zeilen={zeile.differenz.rechenweg}
              ergebnisTitel="Differenz"
              ergebnis={zeile.differenz.betrag}
              schluessel={zeile.differenz.schluessel}
            />
          ) : (
            <ul className="rechenweg">
              {zeile.vergleich.map((z, i) => (
                <li key={i}>
                  <span>{z.text}</span>
                  <span className="zahl">{z.betrag.text}</span>
                </li>
              ))}
            </ul>
          )}
          {zeile.rangfolge && (
            <p className="abschluss-panel__rangfolge" data-abschluss-rangfolge>
              {zeile.rangfolge}
            </p>
          )}
        </>
      )}
      {zeile.zaehlen && (
        <form
          className="abschluss-panel__form"
          onSubmit={(e) => {
            e.preventDefault();
            onZaehlen(betrag);
          }}
        >
          <div className="feld">
            <label htmlFor="abschluss-zaehlen">{zeile.zaehlen.titel}</label>
            <input
              id="abschluss-zaehlen"
              className="eingabe"
              inputMode="decimal"
              value={betrag}
              onChange={(e) => setBetrag(e.target.value)}
            />
          </div>
          <button type="submit" className="knopf knopf--dunkel">
            Bestand speichern
          </button>
        </form>
      )}
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {zeile.unbegruendet && (
        <div className="abschluss-panel__form">
          <button type="button" className="knopf knopf--dunkel" onClick={onBegruenden}>
            Differenz {zeile.unbegruendet.text} begründen
          </button>
        </div>
      )}
      <div className="abschluss-panel__form">
        <SprungKnopf sprung={{ text: 'Konto ansehen', seite: 'geld', reiter: 'konten', id: zeile.konto_id }} />
      </div>
    </Seitenpanel>
  );
}
