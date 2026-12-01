import { Erklaeren } from '../ki/Erklaeren';
import type { BetragAnzeige, RechenZeile } from '../vertrag';

interface Eigenschaften {
  zeilen: RechenZeile[];
  /** Beschriftung der Ergebniszeile, z. B. „Stand“. */
  ergebnisTitel: string;
  ergebnis: BetragAnzeige;
  /** Kennzahl-Name des Ergebnisses. */
  schluessel: string;
  /** Name der Kennzahl für „Erklären“ (ohne Angabe: die Beschriftung der Ergebniszeile). */
  titel?: string;
}

/**
 * „Wie gerechnet?“ – die Einzelposten und darunter das Ergebnis. Alle Texte kommen fertig aus dem Kern.
 * Ist die KI eingeschaltet und bereit, steht darunter „Erklären“ (T3); ohne KI bleibt alles wie bisher.
 */
export function Rechenweg({ zeilen, ergebnisTitel, ergebnis, schluessel, titel }: Eigenschaften) {
  return (
    <>
      <ul className="rechenweg">
        {zeilen.map((zeile, nummer) => (
          <li key={nummer}>
            <span>{zeile.text}</span>
            <span className="zahl">{zeile.betrag.text}</span>
          </li>
        ))}
        <li className="rechenweg__ergebnis">
          <span>{ergebnisTitel}</span>
          <span className="zahl" data-kennzahl={schluessel}>
            {ergebnis.text}
          </span>
        </li>
      </ul>
      <Erklaeren
        key={`${schluessel}·${ergebnis.text}·${zeilen.length}`}
        titel={titel ?? ergebnisTitel} zeilen={zeilen} ergebnisTitel={ergebnisTitel} ergebnis={ergebnis} />
    </>
  );
}
