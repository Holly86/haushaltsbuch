import { Abschnitt } from '../teile/Abschnitt';
import type { BuchungenAnsicht } from '../vertrag/buchungen';

interface Eigenschaften {
  ansicht: BuchungenAnsicht;
  /** Wert für den Kategorie-Filter („“ = alle). */
  onWahl: (wert: string) => void;
}

/** Summen je Kategorie im Zeitraum als aufklappbarer Abschnitt. Ein Klick filtert die Liste auf diese Kategorie. */
export function Kategoriesummen({ ansicht, onWahl }: Eigenschaften) {
  const gewaehlt = ansicht.kategorie_summen.find((s) => s.gewaehlt) ?? null;
  return (
    <Abschnitt
      titel={ansicht.summen_titel}
      merken="buchungen.kategorien"
      status={gewaehlt ? <span className="pille pille--info">nur {gewaehlt.name}</span> : undefined}
      kurz="Summen je Kategorie; ein Klick zeigt nur diese Buchungen."
      aktionen={
        gewaehlt ? (
          <button type="button" className="knopf knopf--klein" onClick={() => onWahl('')}>
            Alle zeigen
          </button>
        ) : undefined
      }
      merkmale={{ 'aria-label': 'Summen je Kategorie' }}
    >
      {ansicht.kategorie_summen.length === 0 && <p className="karte__leer">Keine Einnahmen oder Ausgaben.</p>}
      <div className="bu-summen">
        {ansicht.kategorie_summen.map((s) => (
          <button
            key={s.wert}
            type="button"
            className="bu-summen__zeile"
            aria-pressed={s.gewaehlt}
            onClick={() => onWahl(s.gewaehlt ? '' : s.wert)}
          >
            <span className="bu-summen__name">
              {s.name}
              <span className="bu-summen__anzahl">{s.anzahl_text}</span>
            </span>
            <span
              className={`zahl fett${s.kennzahl.betrag.cent > 0 ? ' bu-eingang' : ''}`}
              data-kennzahl={s.kennzahl.schluessel}
            >
              {s.kennzahl.betrag.text}
            </span>
          </button>
        ))}
      </div>
      <p className="tabelle__fuss bu-summen__fuss">Umbuchungen zählen nicht mit.</p>
    </Abschnitt>
  );
}
