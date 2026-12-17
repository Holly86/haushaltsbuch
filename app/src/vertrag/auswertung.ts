// Vertrag von Schritt 7 · A Auswertungen und Dashboard (docs/PLAN-SCHRITT-7.md).
// Gegenstück: app/src-tauri/src/befehle/auswertung.rs; Typen wie kern::auswertung und kern::ki::auswerten.
// Jede Zahl und jeder Text kommt fertig aus dem Kern. Die Oberfläche trägt nur auf (Höhe → Pixel).

import type { Kennzahl } from '../vertrag';
import type { Auswahlpunkt, BuchungZeile } from './buchungen';

export type AuswertungKennzahl = 'ausgaben' | 'einnahmen' | 'einnahmen_ausgaben' | 'ueberschuss' | 'kontostand' | 'barabhebungen';
export type AuswertungGruppe = 'gesamt' | 'kategorie' | 'unterkategorie' | 'monat' | 'woche' | 'gegenpartei' | 'konto' | 'person' | 'schlagwort';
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
  /** Schritt 8 · S: Schlagwörter (Namen) oder „ohne“. Fehlt = keine. */
  schlagwoerter?: string[];
  /** Schritt 8 · S: Vorjahresvergleich. Fehlt = aus. */
  vorjahr?: boolean;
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
  /** Schritt 10 · B2a: Der Zeitabschnitt läuft noch – schraffiert gezeichnet. */
  laeuft?: boolean;
}

export interface Reihe {
  schluessel: string;
  name: string;
  farbe: number;
  /** „vorjahr“ (Schritt 8 · S): Werte desselben Zeitraums ein Jahr früher; Schlüssel „vorjahr:<Reihe>“. */
  art: 'einnahme' | 'ausgabe' | 'neutral' | 'vorjahr';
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
  /** Schritt 10 · A: Schlüssel zum Ausblenden mit „Verstanden“; fehlt er, bleibt der Hinweis stehen. */
  kennung?: string;
}

export interface Chip {
  feld: 'kennzahl' | 'gruppe' | 'aufteilung' | 'zeitraum' | 'konto' | 'person' | 'kategorie' | 'text' | 'schlagwort' | 'vorjahr';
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
  /** Schritt 8 · S: nur mit „mit Vorjahr“. */
  vorjahr?: Vorjahr;
  /** Fußzeilen des exportierten Bilds: Datenstand und – bei vorläufigen Werten – der Grund. */
  bild: BildTexte;
}

/** Schritt 8 · S: Vergleich mit demselben Zeitraum ein Jahr früher. */
/** Was unter einem exportierten Diagramm steht (`kern::auswertung::rechnen::BildTexte`). */
export interface BildTexte {
  /** „Datenstand 30.11.2026“ */
  stand: string;
  vorlaeufig: string | null;
}

export interface Vorjahr {
  /** „Vorjahr: November 2025“ */
  titel: string;
  erklaerung: string;
  /** Je Reihe des Zeitraums die Differenz je Spalte (mit Rechenweg). */
  differenzen: { reihe: string; werte: (Kennzahl | null)[] }[];
  /** Vorjahressumme und Differenz; leer ohne Daten im Vorjahr. */
  summen: Kennzahl[];
}

export interface FertigeAnsicht {
  /** Schritt 10 · B2a: Die Ansicht ist der Drill-down („Ausgaben durchsehen“). */
  drill?: boolean;
  kennung: string;
  titel: string;
  beschreibung: string;
  abfrage: Abfrage;
  /** Schritt 10 · R: Der Eintrag ist ein Bericht (Jahresrückblick, Monatsbericht) statt eines Diagramms. */
  bericht?: 'jahr' | 'monat';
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
  /** Schritt 8 · S: Schlagwörter für „+ Schlagwort“ (Name, Name), dazu „ohne“. Fehlt = keine. */
  schlagwoerter?: Auswahlpunkt[];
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
  /** „auf_allen_konten“, „frei_bis_eingang“, „monat_uebrig“, „fristen“, „zu_erledigen“, „konten“, „monatsbericht“, „budgets_im_blick“, „auswertung:<id>“ */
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
  /** Schritt 8 · S: Auswertung als CSV (Werte aus dem Kern) über den Datei-Dialog. null = abgebrochen. */
  auswertung_csv_speichern: { args: { abfrage: Abfrage }; antwort: string | null };
  /** Schritt 8 · S: Diagramm als Bild (SVG-Text oder PNG-Bytes). null = abgebrochen. */
  // Schritt 10 · B2a: Drill-down und „Erklären lassen“
  auswertung_drill: { args: { anfrage: DrillAnfrage }; antwort: DrillErgebnis };
  auswertung_erklaer_belege: { args: { anfrage: DrillAnfrage }; antwort: ErklaerBelege };
  /** `kennung` vergibt die Oberfläche; „Abbrechen“ trifft genau diese Erklärung. */
  auswertung_erklaeren: { args: { anfrage: DrillAnfrage; kennung: number }; antwort: Erklaert };
  auswertung_erklaeren_abbrechen: { args: { kennung: number }; antwort: boolean };
  bild_speichern: { args: { titel: string; art: 'svg' | 'png'; inhalt: number[] }; antwort: string | null };
}

// ── Schritt 10 · B2a: Drill-down (kern::auswertung::drill) ──────────────────

/** Was die Oberfläche fragt; leere Felder heißen „alle“ bzw. „ganzer Zeitraum“. */
export interface DrillAnfrage {
  /** „ausgaben“ oder „einnahmen“. */
  kennzahl: string;
  zeitraum: string;
  konto: number | null;
  person: string;
  /** „kategorie:7“, „unterkategorie:12“, „gegenpartei:…“, am Ende evtl. „buchungen“. */
  pfad: string[];
  /** Gewählte Monate („2026-03“), beide eingeschlossen; leer = ganzer Zeitraum. */
  von: string;
  bis: string;
  /** „“, „vorjahr“ oder „durchschnitt“. */
  vergleich: string;
  /** Alle Gegenparteien einzeln statt „Übrige (n)“. */
  alle: boolean;
}

export interface DrillVergleich {
  /** „+12 %“, „−4 %“, „neu“ */
  text: string;
  titel: string;
  wert: Kennzahl | null;
  differenz: Kennzahl | null;
  /** Lage der Marke in Promille der Skala. */
  marke: number | null;
}

export interface DrillMonat {
  monat: string;
  kurz: string;
  text: string;
  wert: Kennzahl;
  /** Höhe der Säule in Promille. */
  hoehe: number;
  anzahl_text: string;
  gewaehlt: boolean;
  laeuft: boolean;
  vorlaeufig: boolean;
  vergleich: DrillVergleich | null;
}

export type DrillAktion = 'buchungen' | 'budget' | 'regel' | 'erklaeren';

export interface DrillZeile {
  schluessel: string;
  text: string;
  wert: Kennzahl;
  /** Länge des Balkens in Promille. */
  breite: number;
  anteil: string | null;
  anzahl_text: string;
  vorlaeufig: boolean;
  vergleich: DrillVergleich | null;
  tiefer: boolean;
  rest: boolean;
  aktionen: DrillAktion[];
  kategorie_id: number | null;
  gegenpartei: string | null;
  beispiel_buchung: number | null;
}

export interface DrillErgebnis {
  anfrage: DrillAnfrage;
  schluessel: string;
  titel: string;
  untertitel: string;
  ebene: 'bereich' | 'unterbereich' | 'gegenpartei' | 'buchungen';
  ebene_text: string;
  krumen: { text: string; pfad: string[] }[];
  summe: Kennzahl;
  summe_vergleich: DrillVergleich | null;
  zeitraum_genau: string;
  anzahl_text: string;
  vorlaeufig: boolean;
  vorlaeufig_text: string | null;
  monate: DrillMonat[];
  abschnitt: boolean;
  abschnitt_text: string;
  zeilen: DrillZeile[];
  buchungen: import('./buchungen').BuchungZeile[];
  buchungen_hinweis: string | null;
  vergleiche: { wert: string; text: string }[];
  vergleich_text: string | null;
  hinweise: Hinweis[];
  leer: string | null;
  nur_lesen: boolean;
}

// ── „Erklären lassen“ (kern::auswertung::erklaeren) ─────────────────────────

export interface Beleg {
  art: 'teil' | 'buchung' | 'vorjahr' | 'davor' | 'neu';
  text: string;
  betrag: string;
  wert: Kennzahl | null;
  sprung: { buchung_id: number | null; pfad: string[] | null } | null;
}

export interface ErklaerBelege {
  titel: string;
  untertitel: string;
  wert: Kennzahl;
  vorlaeufig: boolean;
  gruppen: { titel: string; belege: Beleg[] }[];
  /** Fester Satz des Programms. */
  satz: string;
  ki_bereit: boolean;
}

export interface Erklaert {
  text: string;
  von_ki: boolean;
  hinweis: string;
  grund: string | null;
  ton: 'info' | 'achtung' | 'gut';
}
