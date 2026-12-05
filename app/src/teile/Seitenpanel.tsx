import type { ReactNode } from 'react';
import { Dialog, type DialogBreite } from './Dialog';

interface Eigenschaften {
  titel: string;
  onSchliessen: () => void;
  /** Früher: am rechten Rand schwebend. Heute öffnet jedes Panel mittig als Dialog; bleibt nur für alte Aufrufe. */
  schwebend?: boolean;
  untertitel?: string;
  breite?: DialogBreite;
  fuss?: ReactNode;
  /** Zusätzliche Merkmale (Review 4, rein ergänzend), z. B. `{ 'data-assistent-formular': 'ziel' }`. */
  merkmale?: Record<string, string>;
  children: ReactNode;
}

/**
 * Einzelheiten, Bearbeiten und Rechenwege zur gewählten Zeile. Öffnet mittig als Dialog über der
 * Seite (Vorlage KITTEN); die Liste bleibt dahinter stehen. Esc oder × schließt.
 * `data-seitenpanel` bleibt als Merkmal, damit Tests und Sprünge es weiter finden.
 */
export function Seitenpanel({ titel, onSchliessen, untertitel, breite, fuss, merkmale, children }: Eigenschaften) {
  return (
    <Dialog
      titel={titel}
      untertitel={untertitel}
      breite={breite}
      fuss={fuss}
      onSchliessen={onSchliessen}
      merkmale={{ 'data-seitenpanel': '', ...merkmale }}
    >
      {children}
    </Dialog>
  );
}
