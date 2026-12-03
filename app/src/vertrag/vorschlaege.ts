// Vertrag von R3 · Vorschläge aus Buchungen (docs/PLAN-SCHRITT-6.md).
// Gegenstück: app/src-tauri/src/befehle/vorschlaege.rs; Typen wie kern::vorschlaege.
// Alle Texte und Beträge kommen fertig aus dem Kern; die Oberfläche füllt nur das Formular.

import type { BetragAnzeige } from '../vertrag';
import type { AufgabeAnzeige } from './aufgaben';
import type { GegenstandEingabe } from './besitz';
import type { PostenEingabe } from './plan';
import type { VertragEingabe } from './vertraege';

/** Welches Formular ein Vorschlag öffnet. */
export type VorschlagArt = 'vertrag' | 'planposten' | 'besitz';

/** Antworten, die ein Formular öffnen statt sofort zu antworten: „formular:vertrag“ usw. */
export const FORMULAR_PRAEFIX = 'formular:';

export interface VorschlagBuchung {
  umsatz_id: number;
  /** „03.11.2026“ */
  datum: string;
  betrag: BetragAnzeige;
  /** „Mobilfunk Beispiel · Rechnung 11/2026“ */
  text: string;
}

/** Vorausgefülltes Formular; genau eines von vertrag, planposten, besitz ist gesetzt. */
export interface Vorlage {
  aufgabe_id: number;
  art: VorschlagArt;
  /** Ein Satz über dem Formular. */
  hinweis: string;
  /** Was die KI ergänzt hat (oder warum nicht); null ohne KI. */
  ki: string | null;
  buchungen: VorschlagBuchung[];
  vertrag: VertragEingabe | null;
  planposten: PostenEingabe | null;
  besitz: GegenstandEingabe | null;
}

/** Kurze Folgefrage nach dem Zuordnen einer Kategorie. */
export interface Folgefrage {
  aufgabe_id: number;
  art: VorschlagArt;
  /** „Steckt ein Vertrag hinter „Muster AG“?“ */
  text: string;
  /** „Vertrag anlegen …“ */
  aktion: string;
  /** „Nein, kein Vertrag“ – gilt für diese Gegenpartei dauerhaft. */
  nein: string;
  /** Antwort-Kennung dafür (an `aufgabe_beantworten`). */
  nein_kennung: string;
}

export interface VorschlaegeAnsicht {
  titel: string;
  hinweis: string;
  aufgaben: AufgabeAnzeige[];
}

export interface VorschlaegeBefehle {
  vorschlaege_ansicht: { args: { art: VorschlagArt }; antwort: VorschlaegeAnsicht };
  vorschlag_vorlage: { args: { aufgabeId: number; art: VorschlagArt }; antwort: Vorlage };
  /** Nach dem Speichern des Formulars. Antwort: Satz für die Meldung. */
  vorschlag_angenommen: {
    args: { aufgabeId: number; art: VorschlagArt; angelegtId: number; umsaetze: number[] };
    antwort: string;
  };
  vorschlag_zur_buchung: { args: { umsatzId: number }; antwort: Folgefrage | null };
}
