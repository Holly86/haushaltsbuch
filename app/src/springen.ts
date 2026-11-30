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
}

export function springen(ziel: SprungZiel): void {
  const detail: SprungZiel = { seite: ziel.seite, reiter: ziel.reiter, id: ziel.id };
  window.dispatchEvent(new CustomEvent<SprungZiel>(SPRUNG_EREIGNIS, { detail }));
}

/** Id des Eintrags, den die Adresse auswählt (?id=…), oder null. */
export function idAusAdresse(): number | null {
  const wert = new URLSearchParams(window.location.search).get('id');
  const zahl = wert === null ? NaN : Number(wert);
  return Number.isInteger(zahl) ? zahl : null;
}
