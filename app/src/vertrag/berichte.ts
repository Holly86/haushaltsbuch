// Vertrag von Schritt 10 · R Berichte (docs/PLAN-SCHRITT-10.md).
// Gegenstück: app/src-tauri/src/befehle/berichte.rs; Typen wie kern::berichte und
// kern::plan::hochrechnung. Jede Zahl und jeder Text kommt fertig aus dem Kern.

import type { BetragAnzeige, Kennzahl } from '../vertrag';
import type { AuswertungErgebnis } from './auswertung';
import type { Auswahlpunkt } from './buchungen';

/** Zeile einer Liste im Bericht (Vertrag, Zahlung, Einzelausgabe). */
export interface BerichtZeile {
  titel: string;
  text: string;
  betrag: string | null;
}

/** Begleittext: von der KI (gegengeprüft) oder der feste Textbaustein. */
export interface Begleittext {
  text: string;
  quelle: 'ki' | 'baustein';
  /** Satz zur Herkunft. */
  hinweis: string;
  /** KI eingeschaltet und bereit – dann gibt es „Neu schreiben“. */
  ki_bereit: boolean;
  /** Noch nie geschrieben und die KI ist bereit: im Hintergrund schreiben lassen. */
  schreiben_faellig: boolean;
}

export interface BerichtBereich {
  name: string;
  kennzahl: Kennzahl;
  /** „23 %“ */
  anteil: string | null;
  vorjahr: Kennzahl | null;
  /** Zeitraum minus Vorjahr. */
  differenz: Kennzahl | null;
  /** „mehr als im Vorjahr“ … */
  richtung: string | null;
  ton: 'achtung' | 'gut' | 'neutral';
}

export interface MonatWert {
  titel: string;
  monat: string;
  kennzahl: Kennzahl;
}

export interface Jahresrueckblick {
  jahr: number;
  titel: string;
  untertitel: string;
  jahre: Auswahlpunkt[];
  laeuft: string | null;
  vorlaeufig: string | null;
  hinweise: string[];
  leer: string | null;
  /** Einnahmen, Ausgaben, Überschuss, Sparquote. */
  kennzahlen: Kennzahl[];
  vorjahr_titel: string | null;
  vorjahr_summen: Kennzahl[];
  vorjahr_hinweis: string | null;
  /** Überschuss je Monat – wie die fertige Ansicht. */
  verlauf: AuswertungErgebnis | null;
  bester_monat: MonatWert | null;
  schwaechster_monat: MonatWert | null;
  bereiche: BerichtBereich[];
  teurer: BerichtZeile[];
  vertraege_neu: BerichtZeile[];
  vertraege_beendet: BerichtZeile[];
  erstattungen: Kennzahl | null;
  einzelausgaben: BerichtZeile[];
  text: Begleittext;
}

export interface PlanIst {
  titel: string;
  plan: BetragAnzeige;
  ist: BetragAnzeige;
  /** Anfang der Kennzahl-Namen (dahinter „:plan“ und „:ist“), wie im Monatsblatt. */
  schluessel: string;
}

export interface Abweichung {
  posten_id: number;
  name: string;
  stand: string;
  plan: BetragAnzeige;
  ist: BetragAnzeige | null;
  abweichung: BetragAnzeige;
  schluessel: string;
  ton: 'achtung' | 'gut' | 'info' | 'neutral';
}

export interface Monatsbericht {
  /** „2026-11“ */
  monat: string;
  titel: string;
  untertitel: string;
  monate: Auswahlpunkt[];
  vorlaeufig: string | null;
  leer: string | null;
  /** Überschuss, Übrig laut Plan, Nicht im Plan. */
  kennzahlen: Kennzahl[];
  ohne_plan: string | null;
  plan_ist: PlanIst[];
  abweichungen: Abweichung[];
  neue_zahlungen: BerichtZeile[];
  teurer: BerichtZeile[];
  text: Begleittext;
  ungelesen: boolean;
}

/** Budget-Hochrechnung bis Monatsende (`kern::plan::hochrechnung`). */
export interface Hochrechnung {
  posten_id: number;
  name: string;
  /** „Bei diesem Tempo: etwa 520 € von 450 €“ */
  text: string;
  /** Erwartete Ausgaben am Monatsende, mit Rechenweg. */
  kennzahl: Kennzahl;
  plan: BetragAnzeige;
  /** Mehr als die eingestellte Schwelle über dem Budget. */
  ueber_schwelle: boolean;
  /** „voraussichtlich etwa 70 € über dem Budget“ */
  hinweis: string | null;
  verfahren: 'verlauf' | 'linear' | 'monatsende';
}

/** Start-Kachel „Monatsbericht“. */
export interface MonatsberichtKachel {
  monat: string;
  /** Monat als Zahl für den Sprung (202611). */
  sprung_id: number;
  titel: string;
  ungelesen: boolean;
  vorlaeufig: boolean;
  /** Kennzahl in `StartAnsicht.kennzahlen`. */
  ueberschuss: string | null;
  punkte: string[];
}

export interface BudgetZeile {
  posten_id: number;
  name: string;
  plan: BetragAnzeige;
  ist: BetragAnzeige;
  /** Anfang der Kennzahl-Namen, wie im Monatsblatt. */
  schluessel: string;
  stand: string;
  zustand: 'achtung' | 'gut' | 'info' | 'neutral';
  hochrechnung: Hochrechnung | null;
  /** Schritt 10 · B2a: Balken aus fertigen Werten. */
  balken: import('./plan').BudgetBalken | null;
}

/** Start-Kachel „Budgets im Blick“. */
export interface BudgetsKachel {
  monat: string;
  untertitel: string;
  zeilen: BudgetZeile[];
  ueber: number;
}

export interface StartBerichte {
  monatsbericht: MonatsberichtKachel | null;
  budgets: BudgetsKachel | null;
}

export type BerichtArt = 'jahr' | 'monat';

export interface BerichteBefehle {
  /** Ohne Jahr: ab dem 1. Dezember das laufende Jahr, sonst das Vorjahr. */
  bericht_jahr: { args: { jahr: number | null }; antwort: Jahresrueckblick };
  /** Ohne Monat: der Vormonat. */
  bericht_monat: { args: { monat: string | null }; antwort: Monatsbericht };
  /** Der Bericht wurde geöffnet – der Punkt in „Zu erledigen“ verschwindet. */
  bericht_monat_gelesen: { args: { monat: string }; antwort: null };
  /** Begleittext schreiben lassen (im Hintergrund, ohne Sperre) und speichern. */
  bericht_text_schreiben: { args: { art: BerichtArt; zeitraum: string; neu: boolean }; antwort: Begleittext };
  /** Bericht als CSV über den Datei-Dialog. null = abgebrochen. */
  bericht_csv_speichern: { args: { art: BerichtArt; zeitraum: string }; antwort: string | null };
}
