// Vertrag von Schritt 7 · A Auswertungen und Dashboard (docs/PLAN-SCHRITT-7.md).
// Gegenstück: app/src-tauri/src/befehle/auswertung.rs; Typen wie kern::auswertung und kern::ki::auswerten.
// Jede Zahl und jeder Text kommt fertig aus dem Kern. Die Oberfläche trägt nur auf (Höhe → Pixel).

import type { Kennzahl } from '../vertrag';
import type { Auswahlpunkt, BuchungZeile } from './buchungen';

export type AuswertungKennzahl = 'ausgaben' | 'einnahmen' | 'einnahmen_ausgaben' | 'ueberschuss' | 'kontostand' | 'barabhebungen';
export type AuswertungGruppe = 'gesamt' | 'kategorie' | 'unterkategorie' | 'monat' | 'woche' | 'gegenpartei' | 'konto' | 'person';
export type Darstellung = 'ring' | 'balken' | 'gestapelt' | 'linie' | 'tabelle';

/** Eine Auswertung aus festem Vorrat. Leere Texte und Listen heißen „alle“. */
export interface Abfrage {
  kennzahl: AuswertungKennzahl;
  gruppe: AuswertungGruppe;
  aufteilung: AuswertungGruppe | null;
  /** „dieses_jahr“, „letzter_monat“, „2026“, „2026-11“, „2026-01-01..2026-03-31“ … */
  zeitraum: string;
  konto: number | null;
  /** „“, „gemeinsam“, „person:1“ */
  person: string;
  /** Kennung („mobilitaet.tanken“), „id:42“ oder „ohne“. */
  kategorien: string[];
  text: string;
  darstellung: Darstellung | null;
}

export interface Wert {
  /** Betrag, Titel, Rechenweg; `data-kennzahl` = `kennzahl.schluessel`. */
  kennzahl: Kennzahl;
  /** Was aufgetragen wird (Cent, Ausgaben als Größe über null). */
  hoehe: number;
  /** „23 %“ */
  anteil: string | null;
  anzahl: number;
  anzahl_text: string;
  vorlaeufig: boolean;
}

export interface UnterZeile {
  schluessel: string;
  text: string;
  wert: Wert;
}

export interface Spalte {
  schluessel: string;
  text: string;
  kurz: string;
  /** 0–6 Palette (feste Reihenfolge), 8 grau */
  farbe: number;
  unter: UnterZeile[];
}

export interface Reihe {
  schluessel: string;
  name: string;
  farbe: number;
  art: 'einnahme' | 'ausgabe' | 'neutral';
  werte: (Wert | null)[];
}

export interface Skala {
  min: number;
  max: number;
  striche: { cent: number; text: string }[];
}

export interface HinweisSprung {
  /** „Zuordnen →“ */
  text: string;
  /** Monat für Geld › Buchungen („2026-11“). */
  monat: string;
  /** Kategorie-Filter in Geld › Buchungen („ohne“). */
  kategorie: string;
}

export interface Hinweis {
  text: string;
  ton: 'achtung' | 'info';
  /** Sprung-Knopf zum nächsten Schritt. */
  sprung?: HinweisSprung;
}

export interface Chip {
  feld: 'kennzahl' | 'gruppe' | 'aufteilung' | 'zeitraum' | 'konto' | 'person' | 'kategorie' | 'text';
  wert: string;
  text: string;
}

export interface AuswertungErgebnis {
  abfrage: Abfrage;
  schluessel: string;
  titel: string;
  untertitel: string;
  darstellung: Darstellung;
  darstellungen: Auswahlpunkt[];
  zeitachse: boolean;
  spalten: Spalte[];
  reihen: Reihe[];
  summe: Kennzahl | null;
  weitere: Kennzahl[];
  skala: Skala;
  hinweise: Hinweis[];
  vorlaeufig: boolean;
  leer: string | null;
  chips: Chip[];
  buchungen_moeglich: boolean;
  /** Auswahl für „+ Kategorie“ passend zur Kennzahl (aus dem Kern). */
  kategorie_auswahl: Auswahlpunkt[];
}

export interface FertigeAnsicht {
  kennung: string;
  titel: string;
  beschreibung: string;
  abfrage: Abfrage;
}

export interface GespeicherteAuswertung {
  id: number;
  titel: string;
  abfrage: Abfrage;
  auf_start: boolean;
}

export interface AuswertungSeite {
  ansichten: FertigeAnsicht[];
  gespeichert: GespeicherteAuswertung[];
  zeitraeume: Auswahlpunkt[];
  standard_zeitraum: string;
  konten: Auswahlpunkt[];
  personen: Auswahlpunkt[];
  kategorien: Auswahlpunkt[];
  kennzahlen: Auswahlpunkt[];
  gruppen: Auswahlpunkt[];
  aufteilungen: Auswahlpunkt[];
  ki_bereit: boolean;
  ki_hinweis: string;
  beispiele: string[];
}

export interface AuswertungBuchungen {
  titel: string;
  untertitel: string;
  wert: Wert;
  zeilen: BuchungZeile[];
  hinweis: string | null;
}

export interface FrageAntwort {
  ergebnis: AuswertungErgebnis | null;
  quelle: 'ki' | 'stichworte' | 'vorschau';
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  verstanden: string[];
  verworfen: string[];
  titel: string;
}

/** Eine Kachel der Startseite (Schritt 7 · A, Start modular). */
export interface StartKachel {
  /** „auf_allen_konten“, „frei_bis_eingang“, „monat_uebrig“, „fristen“, „zu_erledigen“, „konten“, „auswertung:<id>“ */
  kennung: string;
  titel: string;
  bereich: 'oben' | 'haupt' | 'seite';
  sichtbar: boolean;
  /** Kennzahl in `StartAnsicht.kennzahlen` (oben). */
  schluessel: string | null;
  abfrage: Abfrage | null;
  /** Zweiter, kleinerer Wert der Kachel (Kennzahl in `StartAnsicht.kennzahlen`). */
  zweit_schluessel: string | null;
  zweit_titel: string | null;
}

export interface KachelEingabe {
  kennung: string;
  sichtbar: boolean;
  bereich: 'oben' | 'haupt' | 'seite';
}

export interface AuswertungBefehle {
  auswertung_seite: { args: undefined; antwort: AuswertungSeite };
  auswertung_rechnen: { args: { abfrage: Abfrage }; antwort: AuswertungErgebnis };
  auswertung_buchungen: { args: { abfrage: Abfrage; spalte: string; reihe: string }; antwort: AuswertungBuchungen };
  auswertung_fragen: { args: { frage: string }; antwort: FrageAntwort };
  auswertung_speichern: { args: { titel: string; abfrage: Abfrage }; antwort: { id: number; meldung: string } };
  auswertung_loeschen: { args: { id: number }; antwort: string };
  start_anordnung_speichern: { args: { kacheln: KachelEingabe[] }; antwort: string };
  start_anordnung_zuruecksetzen: { args: undefined; antwort: string };
}
