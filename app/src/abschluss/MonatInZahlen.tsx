import type { Kennzahl } from '../vertrag';
import type { MonatsZahlen } from '../vertrag/abschluss';

interface Eigenschaften {
  zahlen: MonatsZahlen;
  onRechenweg: (kennzahl: Kennzahl) => void;
}

/** Einnahmen, Ausgaben, Gespart und Sparquote des Monats – aus den Kategoriesummen des Kerns. */
export function MonatInZahlen({ zahlen, onRechenweg }: Eigenschaften) {
  const karten = [zahlen.einnahmen, zahlen.ausgaben, zahlen.gespart];
  return (
    <section aria-labelledby="abschluss-zahlen" className="abschluss-zahlen">
      <h2 className="abschluss-zahlen__titel" id="abschluss-zahlen">
        Der Monat in Zahlen <span className="leise">· ohne Umbuchungen</span>
      </h2>
      <div className="kennzahlen">
        {karten.map((k) => (
          <div key={k.schluessel} className="karte kennzahl">
            <span className="kennzahl__titel">{k.titel}</span>
            <span className="kennzahl__wert zahl" data-kennzahl={k.schluessel}>
              {k.betrag.text}
            </span>
            <button type="button" className="knopf knopf--klein" onClick={() => onRechenweg(k)}>
              Wie gerechnet?
            </button>
          </div>
        ))}
        <div className="karte kennzahl">
          <span className="kennzahl__titel">{zahlen.sparquote.titel}</span>
          <span className="kennzahl__wert zahl" data-kennzahl={zahlen.sparquote.schluessel}>
            {zahlen.sparquote.text}
          </span>
          <span className="abschluss-zahlen__erklaerung">{zahlen.sparquote.erklaerung}</span>
        </div>
      </div>
      {zahlen.hinweis && <div className="hinweis hinweis--achtung">{zahlen.hinweis}</div>}
    </section>
  );
}
