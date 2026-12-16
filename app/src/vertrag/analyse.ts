// Vertrag von Schritt 10 · I: Analyse im Hintergrund – Kachel „Aufgefallen“ auf dem Start.
// Kern: crates/kern/src/analyse.rs, Befehle: app/src-tauri/src/befehle/analyse.rs.
// Alle Texte, Zahlen und Rechenwege kommen fertig aus dem Kern.
import type { BetragAnzeige, RechenZeile } from '../vertrag';
import type { Abfrage } from './auswertung';

/** Kennzahl eines Fundes (dieselbe Form wie `Kennzahl`). Name: `analyse:<Schlüssel des Fundes>`. */
export interface FundKennzahl {
  schluessel: string;
  titel: string;
  betrag: BetragAnzeige;
  rechenweg: RechenZeile[];
}

/** Wohin „Ansehen →“ führt: eine Seite oder – mit `abfrage` – genau diese Auswertung. */
export interface FundSprung {
  seite: string;
  reiter: string | null;
  id: number | null;
  abfrage: Abfrage | null;
}

/** Ein zusammengefasster Fund unter seinem Hauptfund. */
export interface Nebenfund {
  schluessel: string;
  titel: string;
  kennzahl: FundKennzahl;
  sprung: FundSprung;
}

export interface FundZeile {
  /** Stabil über Läufe hinweg; für Rückmeldungen. */
  schluessel: string;
  art: string;
  /** „Trend“, „Frist“ … */
  art_titel: string;
  titel: string;
  text: string;
  /** Titel und Text stammen von der KI (jede Zahl gegengeprüft). */
  von_ki: boolean;
  kennzahl: FundKennzahl;
  sprung: FundSprung;
  ton: 'achtung' | 'info' | 'gut';
  status: 'neu' | 'gesehen';
  zusammen: Nebenfund[];
}

/** Eine Folgefrage als Chip: öffnet die Abfrage in Überblick › Auswertungen. */
export interface Thema {
  frage: string;
  abfrage: Abfrage;
}

export interface AufgefallenAnsicht {
  aktiv: boolean;
  nur_lesen: boolean;
  funde: FundZeile[];
  /** So viele Funde zeigt die Kachel zunächst. */
  sichtbar: number;
  themen: Thema[];
  /** „Zuletzt analysiert heute · lokales Modell · 5 Funde“ */
  zeile: string;
  /** Satz zur Herkunft der Texte; leer = nichts zu sagen. */
  hinweis: string;
  quelle: 'ki' | 'baustein';
  /** Die Oberfläche stößt den Lauf jetzt im Hintergrund an (`analyse_laufen`). */
  lauf_faellig: boolean;
  /** Satz, wenn nichts aufgefallen ist. */
  leer: string | null;
}

export type FundRueckmeldung = 'gesehen' | 'spaeter' | 'nicht_interessant' | 'zurueck';

export interface AnalyseBefehle {
  analyse_ansicht: { args: Record<string, never>; antwort: AufgefallenAnsicht };
  /** Lauf im Hintergrund (ohne Sperre, abbrechbar über die Statusanzeige). `erzwingen`: „Neu analysieren“. */
  analyse_laufen: { args: { erzwingen: boolean }; antwort: AufgefallenAnsicht };
  /** Rückmeldung zu einem Fund; `zurueck` nimmt sie zurück. */
  analyse_rueckmelden: {
    args: { schluessel: string; was: FundRueckmeldung };
    antwort: { meldung: string; ansicht: AufgefallenAnsicht };
  };
}
