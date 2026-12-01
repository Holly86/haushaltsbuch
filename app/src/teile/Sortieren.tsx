// Sortierbare Tabellenköpfe (Vorlage KITTEN). Sortiert wird nur die Reihenfolge der fertigen Zeilen
// aus dem Kern – nach Text oder nach dem Cent-Wert, den der Kern mitliefert. Gerechnet wird nichts.
import { useMemo, useState, type ReactNode } from 'react';

export type SortWert = string | number | null;

export interface Sortierung {
  spalte: string;
  aufsteigend: boolean;
}

/**
 * Sortiert `zeilen` nach der gewählten Spalte. `werte` liefert je Spalte den Vergleichswert einer
 * Zeile (Text, Datum als „2026-11-30“ oder Cent). Ohne Wahl bleibt die Reihenfolge des Kerns.
 */
export function useSortierung<T>(zeilen: T[], werte: Record<string, (zeile: T) => SortWert>) {
  const [sortierung, setSortierung] = useState<Sortierung | null>(null);

  const sortiert = useMemo(() => {
    if (!sortierung) return zeilen;
    const wert = werte[sortierung.spalte];
    if (!wert) return zeilen;
    const richtung = sortierung.aufsteigend ? 1 : -1;
    return [...zeilen].sort((a, b) => {
      const x = wert(a);
      const y = wert(b);
      if (x === y) return 0;
      if (x === null) return 1;
      if (y === null) return -1;
      if (typeof x === 'number' && typeof y === 'number') return (x - y) * richtung;
      return String(x).localeCompare(String(y), 'de', { numeric: true }) * richtung;
    });
    // `werte` ist je Aufruf neu; nur Zeilen und Wahl zählen.
  }, [zeilen, sortierung]);

  const waehlen = (spalte: string) =>
    setSortierung((alt) =>
      alt?.spalte !== spalte ? { spalte, aufsteigend: true } : alt.aufsteigend ? { spalte, aufsteigend: false } : null,
    );

  return { sortiert, sortierung, waehlen };
}

interface KopfEigenschaften {
  spalte: string;
  sortierung: Sortierung | null;
  onWahl: (spalte: string) => void;
  rechts?: boolean;
  children: ReactNode;
}

/** Ein Spaltenkopf als Knopf: Klick sortiert auf-, dann absteigend, dann wieder wie vom Kern. */
export function SortKopf({ spalte, sortierung, onWahl, rechts, children }: KopfEigenschaften) {
  const aktiv = sortierung?.spalte === spalte;
  const zustand = aktiv ? (sortierung.aufsteigend ? 'ascending' : 'descending') : 'none';
  return (
    <span role="columnheader" aria-sort={zustand} className={rechts ? 'rechts' : undefined}>
      <button type="button" className={`sortkopf${aktiv ? ' sortkopf--aktiv' : ''}`} onClick={() => onWahl(spalte)}>
        {children}
        <span className="sortkopf__pfeil" aria-hidden="true">
          {aktiv ? (sortierung.aufsteigend ? '▲' : '▼') : '↕'}
        </span>
      </button>
    </span>
  );
}
