// Einziger Weg von der Oberfläche zum Programmkern.
// Im fertigen Programm (Tauri) geht der Aufruf an den Kern,
// im Browser antwortet der Vorschau-Modus mit Beispieldaten.

import { invoke } from '@tauri-apps/api/core';
import type { Befehle, Fehlermeldung } from './vertrag';

/** Läuft die Oberfläche im Programmfenster (Tauri) oder nur im Browser? */
export const imProgramm = '__TAURI_INTERNALS__' in window;

const ALLGEMEINER_FEHLER = 'Das hat nicht geklappt. Bitte noch einmal versuchen.';

function istFehlermeldung(wert: unknown): wert is Fehlermeldung {
  return (
    typeof wert === 'object' &&
    wert !== null &&
    typeof (wert as { text?: unknown }).text === 'string' &&
    typeof (wert as { art?: unknown }).art === 'string'
  );
}

/** Macht aus allem, was schiefgehen kann, eine Fehlermeldung mit lesbarem Text. */
export function alsFehlermeldung(fehler: unknown): Fehlermeldung {
  if (istFehlermeldung(fehler)) {
    return { art: fehler.art, text: fehler.text, sperre: fehler.sperre ?? null };
  }
  return { art: 'sonstiges', text: ALLGEMEINER_FEHLER, sperre: null };
}

/** Text einer Fehlermeldung zum Anzeigen. Rohe Fehler werden nie gezeigt. */
export function fehlertext(fehler: unknown): string {
  return alsFehlermeldung(fehler).text;
}

/**
 * Ruft einen Befehl des Kerns auf.
 * Bei einem Fehler wird immer eine `Fehlermeldung` geworfen.
 */
export async function aufrufen<K extends keyof Befehle>(
  befehl: K,
  args?: Befehle[K]['args'],
): Promise<Befehle[K]['antwort']> {
  try {
    if (imProgramm) {
      return await invoke<Befehle[K]['antwort']>(befehl, args as Record<string, unknown> | undefined);
    }
    const { vorschauAufrufen } = await import('./vorschau');
    return await vorschauAufrufen(befehl, args);
  } catch (fehler) {
    throw alsFehlermeldung(fehler);
  }
}
