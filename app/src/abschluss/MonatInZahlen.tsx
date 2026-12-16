import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import type { Kennzahl } from '../vertrag';
import type { MonatsZahlen } from '../vertrag/abschluss';

interface Eigenschaften {
  zahlen: MonatsZahlen;
  onRechenweg: (kennzahl: Kennzahl) => void;
}

/** Einnahmen, Ausgaben, Gespart und Sparquote des Monats – aus den Kategoriesummen des Kerns. Der Wert öffnet den Rechenweg. */
export function MonatInZahlen({ zahlen, onRechenweg }: Eigenschaften) {
  const karten = [zahlen.einnahmen, zahlen.ausgaben, zahlen.gespart];
  return (
    <section aria-labelledby="abschluss-zahlen" className="abschluss-zahlen">
      <h2 className="abschluss-zahlen__titel" id="abschluss-zahlen">
        Der Monat in Zahlen <span className="leise">· ohne Umbuchungen</span>
      </h2>
      <div className="kennzahlen">
        {karten.map((k) => (
          <KennzahlKachel key={k.schluessel} titel={k.titel} wert={k.betrag} schluessel={k.schluessel} onRechenweg={() => onRechenweg(k)} />
        ))}
        <KennzahlKachel
          titel={zahlen.sparquote.titel}
          wert={zahlen.sparquote.text}
          schluessel={zahlen.sparquote.schluessel}
          untertitel={zahlen.sparquote.erklaerung}
        />
      </div>
      {zahlen.hinweis && <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten">{zahlen.hinweis}</div>}
    </section>
  );
}
