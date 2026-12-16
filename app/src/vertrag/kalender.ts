// Vertrag von Schritt 10 · V · Fristen und Termine als Kalender-Datei (ICS).
// Gegenstück: app/src-tauri/src/befehle/kalender.rs; Typen wie kern::kalender_export.

import type { Auswahlpunkt } from './buchungen';

export interface KalenderWunsch {
  /** Kennungen der Arten: kuendigung, vertragsende, zahlung, steuer, besitz. */
  arten: string[];
  /** „30.11.2026“ */
  von: string;
  bis: string;
  /** Tage vorher; „0“ = am Tag selbst; leer = keine Erinnerung. */
  erinnerung: string;
  ohne_betraege: boolean;
}

export interface KalenderArt {
  kennung: string;
  titel: string;
  /** „3 Termine“ im gewählten Zeitraum. */
  anzahl: string;
}

export interface KalenderTermin {
  art: string;
  tag: string;
  titel: string;
}

export interface KalenderVorschau {
  /** „11 Termine vom 30.11.2026 bis 30.11.2027“ */
  zusammenfassung: string;
  leer: boolean;
  arten: KalenderArt[];
  zeilen: KalenderTermin[];
}

export interface KalenderAnsicht {
  wunsch: KalenderWunsch;
  erinnerungen: Auswahlpunkt[];
  vorschau: KalenderVorschau;
  /** Sichtbar: Kalender sind oft geteilt. */
  hinweis_betraege: string;
  /** Hinter „?“. */
  erklaerung: string;
}

export interface KalenderBefehle {
  kalender_ansicht: { args: undefined; antwort: KalenderAnsicht };
  kalender_vorschau: { args: { wunsch: KalenderWunsch }; antwort: KalenderVorschau };
  /** Schreibt die Datei über den Speichern-Dialog. null = abgebrochen. */
  kalender_speichern: { args: { wunsch: KalenderWunsch }; antwort: string | null };
}
