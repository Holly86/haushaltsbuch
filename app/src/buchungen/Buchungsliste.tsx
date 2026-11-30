import type { Kennzahl } from '../vertrag';
import type { BuchungenAnsicht } from '../vertrag/buchungen';

interface Eigenschaften {
  ansicht: BuchungenAnsicht;
  gewaehlt: number | null;
  onWahl: (id: number) => void;
  onRechenweg: (kennzahl: Kennzahl) => void;
  onSeite: (seite: number) => void;
}

/** Tabelle der Buchungen mit Summenzeile und Blättern. Alle Texte kommen fertig aus dem Kern. */
export function Buchungsliste({ ansicht, gewaehlt, onWahl, onRechenweg, onSeite }: Eigenschaften) {
  return (
    <div className="tabelle bu-tabelle">
      <div className="tabelle__kopf" aria-hidden="true">
        <span>Datum</span>
        <span>Gegenpartei · Verwendungszweck</span>
        <span>Kategorie</span>
        <span>Konto</span>
        <span className="rechts">Betrag</span>
      </div>
      {ansicht.zeilen.length === 0 && <p className="karte__leer">{ansicht.leer_text}</p>}
      {ansicht.zeilen.map((z) => (
        <button
          key={z.id}
          type="button"
          className="tabellenzeile"
          data-buchung-zeile={z.id}
          aria-expanded={z.id === gewaehlt}
          onClick={() => onWahl(z.id)}
        >
          <span className="zahl bu-datum">{z.datum}</span>
          <span>
            <span className="tabellenzeile__name">{z.name}</span>
            {z.zweck && <span className="bu-zweck">{z.zweck}</span>}
          </span>
          <span className={`pille bu-pille bu-pille--${z.kategorie.art}`}>{z.kategorie.text}</span>
          <span>
            <span className="bu-konto">{z.konto}</span>
            <span className="tabellenzeile__unter">{z.stufe}</span>
          </span>
          <span className={`zahl rechts fett${z.eingang ? ' bu-eingang' : ''}`}>{z.betrag.text}</span>
        </button>
      ))}
      <div className="bu-fuss">
        <span>{ansicht.anzahl_text}</span>
        <span aria-hidden="true">·</span>
        <span>
          Einnahmen{' '}
          <button
            type="button"
            className="bu-summe-knopf zahl"
            data-kennzahl={ansicht.einnahmen.schluessel}
            title="Wie gerechnet?"
            onClick={() => onRechenweg(ansicht.einnahmen)}
          >
            {ansicht.einnahmen.betrag.text}
          </button>
        </span>
        <span aria-hidden="true">·</span>
        <span>
          Ausgaben{' '}
          <button
            type="button"
            className="bu-summe-knopf zahl"
            data-kennzahl={ansicht.ausgaben.schluessel}
            title="Wie gerechnet?"
            onClick={() => onRechenweg(ansicht.ausgaben)}
          >
            {ansicht.ausgaben.betrag.text}
          </button>
        </span>
        <span aria-hidden="true">·</span>
        <span>{ansicht.hinweis_umbuchungen}</span>
      </div>
      {ansicht.seiten > 1 && (
        <nav className="bu-seiten" aria-label="Seiten">
          <button
            type="button"
            className="knopf knopf--klein"
            disabled={ansicht.seite <= 1}
            onClick={() => onSeite(ansicht.seite - 1)}
          >
            ← Zurück
          </button>
          <span>{ansicht.seiten_text}</span>
          <button
            type="button"
            className="knopf knopf--klein"
            disabled={ansicht.seite >= ansicht.seiten}
            onClick={() => onSeite(ansicht.seite + 1)}
          >
            Weiter →
          </button>
        </nav>
      )}
    </div>
  );
}
