// Sprünge zwischen Bereichen („→“-Knöpfe): Seite, Reiter und Eintrag.
// Jeder Teil der Oberfläche kann springen; App.tsx empfängt das Ereignis und wechselt die Seite.
// Die Zielseite liest Reiter und Id aus der Adresse (?reiter=…&id=…).

/** Name des Fenster-Ereignisses für Sprünge zu Seite, Reiter und Eintrag. */
export const SPRUNG_EREIGNIS = 'hhb-springen';

export interface SprungZiel {
  seite: string;
  /** Reiter klein mit Bindestrichen, z. B. „konten-und-banken“. */
  reiter: string | null;
  id: number | null;
  /**
   * Review 4: Abschnitt der Zielseite (`Abschnitt` mit `sprungKennung`), der aufgeklappt und ins Bild
   * gerückt wird – dort, wo man den Punkt erledigt. Ohne Angabe wie bisher.
   */
  abschnitt?: string | null;
}

export function springen(ziel: SprungZiel): void {
  // Der Abschnitt kommt nur dazu, wenn er gesetzt ist – sonst bleibt das Ereignis wie bisher.
  const detail: SprungZiel = {
    seite: ziel.seite,
    reiter: ziel.reiter,
    id: ziel.id,
    ...(ziel.abschnitt ? { abschnitt: ziel.abschnitt } : {}),
  };
  window.dispatchEvent(new CustomEvent<SprungZiel>(SPRUNG_EREIGNIS, { detail }));
}

/** Id des Eintrags, den die Adresse auswählt (?id=…), oder null. */
export function idAusAdresse(): number | null {
  const wert = new URLSearchParams(window.location.search).get('id');
  const zahl = wert === null ? NaN : Number(wert);
  return Number.isInteger(zahl) ? zahl : null;
}

/** Abschnitt, den die Adresse öffnen soll (?abschnitt=…), oder null. */
export function abschnittAusAdresse(): string | null {
  return new URLSearchParams(window.location.search).get('abschnitt');
}

// Review 3: Sprung mit Filter (z. B. „Zuordnen →“: Geld › Buchungen, Monat und „ohne Kategorie“).
// Die Zielseite liest den Filter beim Aufbau mit `sprungFilter` (mehrfach lesbar, z. B. im
// Strict Mode) und gibt ihn mit `sprungFilterErledigt` frei, sobald sie steht.
let filter: { reiter: string | null; werte: Record<string, string> } | null = null;

export function springenMitFilter(ziel: SprungZiel, werte: Record<string, string>): void {
  filter = { reiter: ziel.reiter, werte };
  springen(ziel);
}

/** Wert des Filters, den ein Sprung auf diesen Reiter mitgebracht hat, sonst null. */
export function sprungFilter(reiter: string, name: string): string | null {
  return filter && filter.reiter === reiter ? (filter.werte[name] ?? null) : null;
}

export function sprungFilterErledigt(): void {
  filter = null;
}
