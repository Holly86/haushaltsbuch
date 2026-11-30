import type { BuchungenAnsicht } from '../vertrag/buchungen';

interface Eigenschaften {
  ansicht: BuchungenAnsicht;
  /** Wert für den Kategorie-Filter („“ = alle). */
  onWahl: (wert: string) => void;
}

/** Summen je Kategorie im Zeitraum. Ein Klick filtert die Liste auf diese Kategorie. */
export function Kategoriesummen({ ansicht, onWahl }: Eigenschaften) {
  const gefiltert = ansicht.kategorie_summen.some((s) => s.gewaehlt);
  return (
    <div className="spalten__schmal">
      <section className="karte" aria-label="Summen je Kategorie">
        <div className="karte__kopf">
          <h2 className="karte__titel">{ansicht.summen_titel}</h2>
          {gefiltert && (
            <button type="button" className="knopf knopf--klein" onClick={() => onWahl('')}>
              Alle zeigen
            </button>
          )}
        </div>
        {ansicht.kategorie_summen.length === 0 && <p className="karte__leer">Keine Einnahmen oder Ausgaben.</p>}
        <div>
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
        <p className="tabelle__fuss bu-summen__fuss">
          Ein Klick zeigt nur die Buchungen dieser Kategorie. Umbuchungen zählen nicht mit.
        </p>
      </section>
    </div>
  );
}
