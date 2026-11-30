import type { BetragAnzeige, RechenZeile } from '../vertrag';

interface Eigenschaften {
  zeilen: RechenZeile[];
  /** Beschriftung der Ergebniszeile, z. B. „Stand“. */
  ergebnisTitel: string;
  ergebnis: BetragAnzeige;
  /** Kennzahl-Name des Ergebnisses. */
  schluessel: string;
}

/** „Wie gerechnet?“ – die Einzelposten und darunter das Ergebnis. Alle Texte kommen fertig aus dem Kern. */
export function Rechenweg({ zeilen, ergebnisTitel, ergebnis, schluessel }: Eigenschaften) {
  return (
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
  );
}
