// Schritt 8 · A: Assistent hinter „Suchen oder fragen …“ (Kopfleiste, Strg K).
// Kern: crates/kern/src/ki/assistent.rs · Programmfenster: app/src-tauri/src/befehle/assistent.rs.
// Die Oberfläche zeigt nur an: Aktion, Texte, Zahlen und Rechenwege kommen fertig aus dem Kern.
// Nichts davon ändert Daten – gespeichert wird erst im geöffneten Formular.

import type { Kennzahl } from '../vertrag';
import type { AuswertungBuchungen, AuswertungErgebnis } from './auswertung';
import type { GegenstandEingabe } from './besitz';
import type { PostenEingabe, TopfEingabe } from './plan';
import type { VertragEingabe } from './vertraege';

/** Ziel eines „→“-Knopfs (wie `springen`). */
export interface AssistentSprung {
  /** „Vertrag ansehen →“ */
  text: string;
  seite: string;
  reiter: string | null;
  id: number | null;
}

/** Vorbereitete Regel für das Formular „Neue Regel“; gezählt hat der Kern. */
export interface RegelVorlage {
  /** „gegenpartei“ oder „stichwort“ */
  art: string;
  muster: string;
  kategorie_id: number | null;
  /** „Lebensmittel › Supermarkt“; leer ohne Kategorie. */
  kategorie: string;
  /** „5 Buchungen passen; 4 bekämen die Kategorie …“ */
  treffer_text: string;
}

/** Genau eine Aktion aus dem festen Vorrat. */
export type AssistentAktion =
  | { art: 'suchen'; text: string }
  | { art: 'seite'; sprung: AssistentSprung }
  | { art: 'auswertung'; ergebnis: AuswertungErgebnis }
  | { art: 'buchungen'; liste: AuswertungBuchungen }
  | { art: 'vertrag'; eingabe: VertragEingabe }
  | { art: 'planposten'; eingabe: PostenEingabe }
  | { art: 'ziel'; eingabe: TopfEingabe }
  | { art: 'kauf'; eingabe: GegenstandEingabe }
  | { art: 'regel'; regel: RegelVorlage }
  | { art: 'antwort'; saetze: string[]; kennzahlen: Kennzahl[]; sprung: AssistentSprung | null }
  | { art: 'ablehnen'; sprung: AssistentSprung | null };

export interface AssistentAntwort {
  frage: string;
  /** „ki“, „stichworte“ oder „vorschau“ */
  quelle: string;
  /** Woher die Antwort kommt, in einem Satz. */
  quelle_text: string;
  titel: string;
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  /** Was erkannt wurde, in Klartext. */
  verstanden: string[];
  /** Was die Prüfung verworfen hat (immer sichtbar). */
  verworfen: string[];
  /** Text des Hauptknopfs („Vertrag anlegen …“); null, wenn die Antwort für sich steht. */
  knopf: string | null;
  /** Review 4: false, wenn der Knopf nichts sofort bewirkt – dann umrandet statt rot. */
  knopf_haupt: boolean;
  aktion: AssistentAktion;
}

export interface AssistentStand {
  ki_bereit: boolean;
  /** Satz unter der Eingabezeile. */
  hinweis: string;
  beispiele: string[];
  /** Beginnt die Eingabe mit einem dieser Wörter (oder endet sie mit „?“), steht „Fragen“ oben. */
  signalwoerter: string[];
}

export interface AssistentBefehle {
  assistent_stand: { args: undefined; antwort: AssistentStand };
  /**
   * Läuft im Programm ohne Sperre (Statusanzeige). `kennung` vergibt die Oberfläche: Eine neue Frage
   * bricht die laufende im Kern ab (Review 4).
   */
  assistent_fragen: { args: { frage: string; kennung: number }; antwort: AssistentAntwort };
  /** „Abbrechen“ im Dialog: bricht genau die Frage mit dieser Kennung ab. false = läuft nicht mehr. */
  assistent_abbrechen: { args: { kennung: number }; antwort: boolean };
}
