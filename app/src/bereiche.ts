// Navigation des Programms: Menügruppen in der Seitenleiste, darin die Unterseiten.
// Eine Unterseite ist eine Seite (?seite=…) und darin ein Teil (?reiter=…). Die Seiten selbst
// zeigen keine Reiter-Zeile mehr; welcher Teil offen ist, bestimmt die Seitenleiste.

export type Seite = 'start' | 'eingang' | 'auswertungen' | 'geld' | 'plan' | 'vertraege' | 'besitz' | 'steuern' | 'ki' | 'einstellungen' | 'hilfe';

export interface Unterseite {
  /** Text in der Seitenleiste und Überschrift der Seite. */
  titel: string;
  seite: Seite;
  /** Name des Teils in der Seite (wie bisher der Reiter), oder null für die ganze Seite. */
  teil: string | null;
}

export interface Menuegruppe {
  /** Kennung, unter der der Zustand (auf/zu) gemerkt wird. */
  kennung: string;
  titel: string;
  /** Zeichenweg des Symbols (24×24, nur Linien); im eingeklappten Zustand das Einzige, was man sieht. */
  symbol: string;
  unterseiten: Unterseite[];
  /** Gruppe ohne Auf- und Zuklappen (Überblick). */
  immerOffen?: boolean;
}

const u = (titel: string, seite: Seite, teil: string | null = titel): Unterseite => ({ titel, seite, teil });

export const MENUE: Menuegruppe[] = [
  {
    kennung: 'ueberblick',
    titel: 'Überblick',
    symbol: 'M3 11l9-8 9 8M5 10v10h14V10',
    immerOffen: true,
    unterseiten: [u('Start', 'start', null), u('Eingang', 'eingang', null), u('Auswertungen', 'auswertungen', null)],
  },
  {
    kennung: 'geld',
    titel: 'Geld',
    symbol: 'M3 7h16a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 7l13-4v4M16 13h2',
    unterseiten: [u('Konten', 'geld'), u('Buchungen', 'geld'), u('Vorschau', 'geld'), u('Monatsabschluss', 'geld')],
  },
  {
    kennung: 'plan',
    titel: 'Plan',
    symbol: 'M4 6h16v14H4zM4 10h16M8 3v5M16 3v5',
    unterseiten: [u('Monatsblatt', 'plan'), u('Rücklagen', 'plan'), u('Was wäre wenn', 'plan'), u('Ziele', 'plan')],
  },
  {
    kennung: 'vertraege',
    titel: 'Verträge',
    symbol: 'M7 3h7l5 5v13H7zM14 3v5h5M10 13h6M10 17h6',
    unterseiten: [
      u('Alle Verträge', 'vertraege', 'Verträge'),
      u('Vergleichen', 'vertraege'),
      u('Maßnahmen', 'vertraege'),
      u('Wächter', 'vertraege'),
      u('Erstattungen', 'vertraege'),
    ],
  },
  {
    kennung: 'besitz',
    titel: 'Besitz',
    symbol: 'M3 8l9-5 9 5v8l-9 5-9-5zM3 8l9 5 9-5M12 13v8',
    unterseiten: [u('Gegenstände', 'besitz'), u('Belege', 'besitz'), u('Energie', 'besitz'), u('Nebenkosten', 'besitz')],
  },
  {
    kennung: 'steuern',
    titel: 'Steuern',
    symbol: 'M6 3h12v18l-3-2-3 2-3-2-3 2zM9 15l6-6',
    unterseiten: [u('Steuermappe', 'steuern'), u('Betriebe', 'steuern'), u('Übergabe an WISO', 'steuern'), u('Jahresabschluss', 'steuern')],
  },
  {
    kennung: 'system',
    titel: 'System',
    symbol: 'M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M14 4v4M8 10v4M16 16v4',
    unterseiten: [
      u('KI und Automatik', 'ki', 'Automatik und Datenschutz'),
      u('Anbindungen', 'ki'),
      u('Haushalt', 'einstellungen'),
      u('Konten und Banken', 'einstellungen'),
      u('Kategorien und Regeln', 'einstellungen'),
      u('Berechnung', 'einstellungen'),
      u('Daten und Sicherung', 'einstellungen'),
    ],
  },
];

/** Ganz unten in der Leiste, ohne Gruppe. */
export const HILFE: Unterseite = u('Hilfe', 'hilfe', null);
export const HILFE_SYMBOL = 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6V14M12 17.5v.01';

export const SCHLOSS_SYMBOL = 'M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3';

const SEITEN: Seite[] = ['start', 'eingang', 'auswertungen', 'geld', 'plan', 'vertraege', 'besitz', 'steuern', 'ki', 'einstellungen', 'hilfe'];

const SEITENTITEL: Record<Seite, string> = {
  start: 'Start',
  eingang: 'Eingang',
  auswertungen: 'Auswertungen',
  geld: 'Geld',
  plan: 'Plan',
  vertraege: 'Verträge',
  besitz: 'Besitz',
  steuern: 'Steuern',
  ki: 'KI und Automatik',
  einstellungen: 'Einstellungen',
  hilfe: 'Hilfe',
};

export function titelVon(seite: Seite): string {
  return SEITENTITEL[seite] ?? '';
}

/** Kennung eines Teils in der Adresse: klein, Leerzeichen als Bindestrich („konten-und-banken“). */
export function teilKennung(name: string): string {
  return name.toLowerCase().replace(/\s+/g, '-');
}

/**
 * Liest die gewünschte Seite aus der Adresse (?seite=…).
 * „konten“ und „sicherung“ sind Kurznamen für Geld und Einstellungen.
 */
export function seiteAusAdresse(): Seite {
  const wunsch = new URLSearchParams(window.location.search).get('seite');
  if (wunsch === 'konten') return 'geld';
  if (wunsch === 'sicherung') return 'einstellungen';
  return SEITEN.find((s) => s === wunsch) ?? 'start';
}

/** Gewünschter Reiter aus der Adresse (?reiter=…), klein geschrieben. */
export function reiterAusAdresse(): string | null {
  return new URLSearchParams(window.location.search).get('reiter');
}

/**
 * Weiterleitungen alter Adressen (V6): frühere Teile, die heute Abschnitt eines anderen Teils sind.
 * Kennung in der Adresse → Name des Teils, der sie heute zeigt. Die Seite liest die alte Kennung
 * selbst (`reiterAusAdresse()` beim Öffnen) und klappt den passenden Abschnitt auf.
 * Sprünge aus dem Kern (`?seite=ki&reiter=paperless`, `…&reiter=ordner`) landen so am richtigen Ort,
 * ohne dass sich die Kennungen ändern. `bank` (der Abschnitt ist seit Schritt 6 ausgebaut) führt
 * weiter zu den Anbindungen, damit alte Lesezeichen nicht ins Leere gehen.
 */
export const WEITERLEITUNGEN: Record<string, string> = {
  protokoll: 'Automatik und Datenschutz',
  'anbindung-und-kosten': 'Anbindungen',
  paperless: 'Anbindungen',
  ordner: 'Anbindungen',
  bank: 'Anbindungen',
  darstellung: 'Haushalt',
};

/** Wählt den Teil, dessen Name (klein, ohne Leerzeichen) zur Adresse passt; sonst den ersten verfügbaren. */
export function startReiter(namen: string[], verfuegbar: string[]): string {
  const wunsch = reiterAusAdresse();
  const passend = namen.find((n) => teilKennung(n) === wunsch && verfuegbar.includes(n));
  const weiter = wunsch ? WEITERLEITUNGEN[wunsch] : undefined;
  const umgeleitet = weiter !== undefined && namen.includes(weiter) && verfuegbar.includes(weiter) ? weiter : undefined;
  return passend ?? umgeleitet ?? verfuegbar[0] ?? namen[0] ?? '';
}

/** Die Unterseite zu Seite und Teil (für Überschrift und Markierung in der Leiste). */
export function unterseiteVon(seite: Seite, teil: string | null): Unterseite | null {
  const alle = [...MENUE.flatMap((g) => g.unterseiten), HILFE];
  return (
    alle.find((x) => x.seite === seite && teil !== null && x.teil !== null && teilKennung(x.teil) === teilKennung(teil)) ??
    alle.find((x) => x.seite === seite && x.teil === null) ??
    null
  );
}

/** Die Menügruppe, in der eine Unterseite steht. */
export function gruppeVon(seite: Seite, teil: string | null): Menuegruppe | null {
  const ziel = unterseiteVon(seite, teil);
  return MENUE.find((g) => g.unterseiten.some((x) => x === ziel)) ?? MENUE.find((g) => g.unterseiten.some((x) => x.seite === seite)) ?? null;
}
