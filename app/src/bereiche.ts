// Die Bereiche des Programms (Seitenleiste) mit Titel und Symbol.

export type Seite = 'start' | 'eingang' | 'geld' | 'plan' | 'vertraege' | 'besitz' | 'steuern' | 'ki' | 'einstellungen';

export interface Bereich {
  seite: Seite;
  titel: string;
  /** Zeichenweg des Symbols (24×24, nur Linien). */
  symbol: string;
}

export const HAUPTBEREICHE: Bereich[] = [
  { seite: 'start', titel: 'Start', symbol: 'M3 11l9-8 9 8M5 10v10h14V10' },
  { seite: 'eingang', titel: 'Eingang', symbol: 'M3 13h5l2 3h4l2-3h5M5 5h14l2 8v6H3v-6z' },
  { seite: 'geld', titel: 'Geld', symbol: 'M3 7h16a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 7l13-4v4M16 13h2' },
  { seite: 'plan', titel: 'Plan', symbol: 'M4 6h16v14H4zM4 10h16M8 3v5M16 3v5' },
  { seite: 'vertraege', titel: 'Verträge', symbol: 'M7 3h7l5 5v13H7zM14 3v5h5M10 13h6M10 17h6' },
  { seite: 'besitz', titel: 'Besitz', symbol: 'M3 8l9-5 9 5v8l-9 5-9-5zM3 8l9 5 9-5M12 13v8' },
  { seite: 'steuern', titel: 'Steuern', symbol: 'M6 3h12v18l-3-2-3 2-3-2-3 2zM9 15l6-6' },
];

export const NEBENBEREICHE: Bereich[] = [
  {
    seite: 'ki',
    titel: 'KI und Automatik',
    symbol: 'M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5L18 18M6 18l2.5-2.5M15.5 8.5L18 6',
  },
  {
    seite: 'einstellungen',
    titel: 'Einstellungen',
    symbol: 'M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M14 4v4M8 10v4M16 16v4',
  },
];

export const SCHLOSS_SYMBOL = 'M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3';

const ALLE = [...HAUPTBEREICHE, ...NEBENBEREICHE];

export function titelVon(seite: Seite): string {
  return ALLE.find((b) => b.seite === seite)?.titel ?? '';
}

/**
 * Liest die gewünschte Seite aus der Adresse (?seite=…).
 * „konten“ und „sicherung“ sind Kurznamen für Geld und Einstellungen.
 */
export function seiteAusAdresse(): Seite {
  const wunsch = new URLSearchParams(window.location.search).get('seite');
  if (wunsch === 'konten') return 'geld';
  if (wunsch === 'sicherung') return 'einstellungen';
  return ALLE.find((b) => b.seite === wunsch)?.seite ?? 'start';
}

/** Gewünschter Reiter aus der Adresse (?reiter=…), klein geschrieben. */
export function reiterAusAdresse(): string | null {
  return new URLSearchParams(window.location.search).get('reiter');
}

/** Wählt den Reiter, dessen Name (klein, ohne Leerzeichen) zur Adresse passt; sonst den ersten verfügbaren. */
export function startReiter(namen: string[], verfuegbar: string[]): string {
  const wunsch = reiterAusAdresse();
  const passend = namen.find((n) => n.toLowerCase().replace(/\s+/g, '-') === wunsch && verfuegbar.includes(n));
  return passend ?? verfuegbar[0] ?? namen[0] ?? '';
}
