// T1 · Darstellung je PC: Thema (hell, dunkel, wie Windows) und Schriftgröße.
// Gespeichert im Speicher des Programmfensters dieses PCs (localStorage), NICHT in der Haushaltsdatei:
// Zwei PCs dürfen verschieden aussehen. Gilt sofort und auch vor dem Entsperren.
// Wirkung: data-thema / data-schrift am <html>, die Farben stehen in stil/farben-und-masse.css.

export type Thema = 'windows' | 'hell' | 'dunkel';
export type Schrift = 'normal' | 'gross';

export interface Darstellung {
  thema: Thema;
  schrift: Schrift;
}

const SPEICHER = 'hhb-darstellung';
export const STANDARD: Darstellung = { thema: 'windows', schrift: 'normal' };

export const THEMEN: { wert: Thema; text: string; hilfe: string }[] = [
  { wert: 'windows', text: 'Wie Windows', hilfe: 'Folgt der Einstellung von Windows (hell oder dunkel).' },
  { wert: 'hell', text: 'Hell', hilfe: 'Immer hell.' },
  { wert: 'dunkel', text: 'Dunkel', hilfe: 'Immer dunkel.' },
];

export const SCHRIFTEN: { wert: Schrift; text: string; hilfe: string }[] = [
  { wert: 'normal', text: 'Normal', hilfe: 'So, wie das Programm gestaltet ist.' },
  { wert: 'gross', text: 'Groß', hilfe: 'Schrift, Knöpfe und Abstände etwas größer.' },
];

/** Gespeicherte Wahl dieses PCs; fehlt sie oder ist sie unlesbar, gilt der Standard. */
export function darstellungLesen(): Darstellung {
  try {
    const roh = window.localStorage.getItem(SPEICHER);
    if (!roh) return { ...STANDARD };
    const gelesen = JSON.parse(roh) as Partial<Darstellung>;
    return {
      thema: THEMEN.some((t) => t.wert === gelesen.thema) ? (gelesen.thema as Thema) : STANDARD.thema,
      schrift: SCHRIFTEN.some((s) => s.wert === gelesen.schrift) ? (gelesen.schrift as Schrift) : STANDARD.schrift,
    };
  } catch {
    return { ...STANDARD };
  }
}

/** Wendet die Wahl sofort an (Standard = keine Angabe am <html>, also wie bisher). */
export function darstellungAnwenden(d: Darstellung): void {
  const html = document.documentElement;
  if (d.thema === 'windows') delete html.dataset.thema;
  else html.dataset.thema = d.thema;
  if (d.schrift === 'normal') delete html.dataset.schrift;
  else html.dataset.schrift = d.schrift;
}

/** Speichert die Wahl auf diesem PC und wendet sie an. false: Speichern ging nicht (gilt dann nur bis zum Schließen). */
export function darstellungSpeichern(d: Darstellung): boolean {
  darstellungAnwenden(d);
  try {
    window.localStorage.setItem(SPEICHER, JSON.stringify(d));
    return true;
  } catch {
    return false;
  }
}

// Beim Laden des Programms gleich anwenden, damit nichts aufblitzt.
darstellungAnwenden(darstellungLesen());
