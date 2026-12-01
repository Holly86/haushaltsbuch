// T3 · Gemeinsamer Zustand „Kann die KI erklären?“ für alle Rechenwege der Oberfläche.
// Ein Aufruf beim ersten Bedarf, neu nach jeder Datenänderung und nach Änderungen auf der Seite
// KI und Automatik – nicht je Komponente. Keine Einbindung in App.tsx nötig.
import { useSyncExternalStore } from 'react';
import { aufrufen } from '../api';

const GEAENDERT = 'hhb-daten-geaendert';

let bereit = false;
let geladen = false;
let laeuft: Promise<void> | null = null;
const hoerer = new Set<() => void>();

function melden() {
  for (const h of hoerer) h();
}

function laden(): void {
  laeuft ??= aufrufen('ki_erklaeren_bereit')
    .then((wert) => {
      if (wert !== bereit) {
        bereit = wert;
        melden();
      }
    })
    .catch(() => {
      // Ohne geöffneten Haushalt (oder bei Fehlern) gibt es keinen Knopf.
      if (bereit) {
        bereit = false;
        melden();
      }
    })
    .finally(() => {
      laeuft = null;
    });
}

function abonnieren(hoeren: () => void): () => void {
  hoerer.add(hoeren);
  if (hoerer.size === 1) window.addEventListener(GEAENDERT, laden);
  if (!geladen) {
    geladen = true;
    laden();
  }
  return () => {
    hoerer.delete(hoeren);
    if (hoerer.size === 0) window.removeEventListener(GEAENDERT, laden);
  };
}

/** `true`, wenn die KI eingeschaltet und bereit ist – dann zeigt der Rechenweg „Erklären“. */
export function useKiBereit(): boolean {
  return useSyncExternalStore(abonnieren, () => bereit);
}

/** Nach einer Änderung an der Anbindung (Seite KI und Automatik) aufrufen. */
export function kiZustandGeaendert(): void {
  geladen = true;
  laden();
}
