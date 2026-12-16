// Vertrag von Schritt 10 · V · Vergleich mit Durchschnittshaushalten.
// Gegenstück: app/src-tauri/src/befehle/vergleich.rs; Typen wie kern::vergleich.
// Jede Zahl und jeder Text kommt fertig aus dem Kern. Die Oberfläche trägt nur auf (Höhe → Breite).

import type { Kennzahl } from '../vertrag';
import type { Aenderung, Auswahlpunkt, KategorienAnsicht } from './buchungen';

export interface VergleichZeile {
  /** Kennung des Bereichs oder „insgesamt“. */
  kennung: string;
  titel: string;
  /** Bezeichnung in der Tabelle des Statistischen Bundesamts. */
  amtlich: string;
  /** Eigene Ausgaben je Monat; null, wenn dem Bereich keine Kategorie zugeordnet ist. */
  eigen: Kennzahl | null;
  /** Satz statt des eigenen Werts („keine Kategorie zugeordnet“). */
  leer: string | null;
  durchschnitt: Kennzahl;
  /** Eigen minus Durchschnitt, mit Vorzeichen. */
  unterschied: Kennzahl | null;
  /** „+12 %“ */
  prozent: string | null;
  richtung: 'mehr' | 'weniger' | 'gleich' | 'leer';
  /** Länge der Balken in Cent. */
  eigen_hoehe: number;
  durchschnitt_hoehe: number;
  /** Welche Kategorien hier zählen. */
  kategorien: string;
}

export interface VergleichHinweis {
  text: string;
  ton: 'achtung' | 'info';
}

export interface DurchschnittAnsicht {
  titel: string;
  nur_lesen: boolean;
  /** „0“ (nicht angegeben) bis „5“ (fünf und mehr). */
  groesse: string;
  groessen: Auswahlpunkt[];
  /** Rückfrage, solange die Haushaltsgröße fehlt. */
  frage: string | null;
  personen_hinweis: string;
  /** „Durchschnitt aus 12 Monaten (November 2025 bis Oktober 2026)“ */
  zeitraum: string;
  /** „Haushalte mit 3 Personen · Statistik 2025“ */
  vergleichsgruppe: string;
  /** Warum es (noch) keinen Vergleich gibt. */
  leer: string | null;
  gesamt: VergleichZeile | null;
  zeilen: VergleichZeile[];
  skala_max: number;
  /** Bleiben sichtbar. */
  hinweise: VergleichHinweis[];
  nicht_verglichen: string;
  /** Hinter „?“. */
  erklaerung: string[];
  quelle: string;
  lizenz: string;
}

export interface VergleichBefehle {
  durchschnitt_ansicht: { args: undefined; antwort: DurchschnittAnsicht };
  /** „1“ bis „5“; „0“ = nicht angegeben. */
  durchschnitt_groesse_setzen: { args: { wert: string }; antwort: Aenderung<DurchschnittAnsicht> };
  /** Feld „Bereich für den Vergleich“ im Kategoriedialog; leer = Standard. */
  kategorie_vergleich_setzen: { args: { id: number; bereich: string }; antwort: Aenderung<KategorienAnsicht> };
}
