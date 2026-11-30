// Vertrag von AP5 (docs/PLAN-SCHRITT-1.md). Gegenstück: app/src-tauri/src/befehle/plan.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.
// Eingaben (Betrag, Datum) gehen als Text in deutscher Schreibweise an den Kern; gelesen wird dort.

import type { BetragAnzeige, Kennzahl } from '../vertrag';

export type Zustandsfarbe = 'gut' | 'achtung' | 'info' | 'neutral';

export interface Wahl {
  id: number;
  name: string;
}

/** Inhalt der Auswahlfelder im Planposten-Formular. */
export interface PlanAuswahl {
  konten: Wahl[];
  kategorien: Wahl[];
  personen: Wahl[];
}

export interface Blattzeile {
  posten_id: number;
  name: string;
  /** Kontoname; bei Umbuchungen „Von → Nach“. */
  konto: string;
  /** „27.“, verschoben „28.12.“, Budget „laufend“ */
  faellig: string;
  plan: BetragAnzeige;
  /** Planbetrag ohne Eurozeichen – Startwert des Eingabefelds. */
  plan_eingabe: string;
  ist: BetragAnzeige | null;
  offen: BetragAnzeige | null;
  abweichung: BetragAnzeige | null;
  /** Kurztext, z. B. „erledigt“, „offen · heute“, „91 % verbraucht“. */
  stand: string;
  zustand: Zustandsfarbe;
  /** In diesem Monat gilt eine Ausnahme. */
  ausnahme: boolean;
  buchungen: number;
  /** Anfang der Kennzahl-Namen: dahinter „:plan“, „:ist“, „:offen“, „:abweichung“. */
  schluessel: string;
}

export interface Blattgruppe {
  kennung: 'einnahmen' | 'fest' | 'budget' | 'umbuchung';
  titel: string;
  plan: BetragAnzeige;
  ist: BetragAnzeige;
  schluessel: string;
  zeilen: Blattzeile[];
}

export interface Monatsblatt {
  /** „2026-11“ */
  monat: string;
  /** „November 2026“ */
  titel: string;
  monat_name: string;
  /** „01.11.2026“ – Vorschlag für „ab“ bei einem neuen Planposten. */
  erster_tag: string;
  /** Ist das der laufende Monat? */
  laufend: boolean;
  vorher: string;
  nachher: string;
  gruppen: Blattgruppe[];
  uebrig_plan: BetragAnzeige;
  uebrig_ist: BetragAnzeige;
  uebrig_schluessel: string;
  uebrig_hinweis: string;
  /** Noch kein Planposten in diesem Monat. */
  leer: boolean;
  auswahl: PlanAuswahl;
}

export type Richtung = 'einnahme' | 'ausgabe' | 'umbuchung';
export type Rhythmus = 'monatlich' | 'vierteljaehrlich' | 'halbjaehrlich' | 'jaehrlich' | 'einmalig';
export type PlanArt = 'fest' | 'budget';

/** Ein Planposten, wie das Formular ihn zeigt und zurückgibt. */
export interface PostenEingabe {
  /** null = neuer Posten */
  id: number | null;
  name: string;
  konto_id: number;
  gegenkonto_id: number | null;
  kategorie_id: number | null;
  richtung: Richtung;
  art: PlanArt;
  /** „1.240,00“ */
  betrag: string;
  rhythmus: Rhythmus;
  faelligkeitstag: number;
  /** „01.10.2026“ */
  ab: string;
  /** leer = ohne Ende */
  bis: string;
  gehalt: boolean;
  person_id: number | null;
  suchtext: string;
}

export interface PostenAngaben {
  eingabe: PostenEingabe;
  /** Fertige Sätze, z. B. „ab 01.12.2026: 1.000,00 €“. */
  aenderungen: string[];
  monat_titel: string;
  termin_im_monat: boolean;
  /** Beschreibung der Ausnahme dieses Monats, falls es eine gibt. */
  ausnahme: string | null;
  ausnahme_uebernehmbar: boolean;
}

export interface BetragFrage {
  /** „Miete von 1.240,00 € auf 1.300,00 € ändern:“ */
  text: string;
  nur_monat: string;
  dauerhaft: string;
  unveraendert: boolean;
}

export interface BuchungZeile {
  umsatz_id: number;
  datum: string;
  konto: string;
  gegenpartei: string;
  zweck: string;
  betrag: BetragAnzeige;
  von_hand: boolean;
}

export interface PlanBuchungen {
  posten_id: number;
  monat: string;
  titel: string;
  plan: BetragAnzeige;
  ist: BetragAnzeige;
  offen: BetragAnzeige;
  schluessel: string;
  stand: string;
  budget: boolean;
  zugeordnet: BuchungZeile[];
  moeglich: BuchungZeile[];
}

// ── Geld › Vorschau ──

export interface TagPunkt {
  datum: string;
  real: BetragAnzeige;
  sicher: BetragAnzeige;
}

export interface MonatPunkt {
  monat: string;
  stichtag: string;
  real: BetragAnzeige;
  sicher: BetragAnzeige;
}

export interface Marke {
  /** Stelle in `tage` (0 = heute). */
  stelle: number;
  text: string;
}

export interface Diagramm {
  /** Unterer und oberer Rand der Hochachse in Cent. */
  unten: number;
  oben: number;
  achse: { cent: number; text: string }[];
  grenze: BetragAnzeige | null;
  grenze_titel: string;
  zeit: Marke[];
  tiefpunkt: Marke;
  engpass: Marke | null;
}

export interface TerminZeile {
  datum: string;
  text: string;
  konto: string;
  betrag: BetragAnzeige;
  /** Nur wenn „mit Sicherheit“ ein anderer Betrag gilt. */
  sicher: BetragAnzeige | null;
  herkunft: string;
  herkunft_art: Zustandsfarbe;
}

export interface VorschauBereich {
  /** „gesamt“ oder „konto:3“ */
  kennung: string;
  titel: string;
  heute: Kennzahl;
  frei: Kennzahl;
  niedrigster: Kennzahl;
  diagramm: Diagramm;
  tage: TagPunkt[];
  monate: MonatPunkt[];
  termine: TerminZeile[];
}

export interface EngpassAnzeige {
  konto_id: number;
  /** Offene Aufgabe zu diesem Engpass; null, wenn schon entschieden. */
  aufgabe_id: number | null;
  titel: string;
  grund: string;
  vorschlag: string;
  termin: string | null;
  antworten: { kennung: string; text: string }[];
}

export interface KontoUeberblick {
  konto_id: number;
  name: string;
  heute: BetragAnzeige;
  heute_schluessel: string;
  niedrigster: BetragAnzeige;
  niedrigster_schluessel: string;
  am: string;
  bewertung: string;
  zustand: 'gut' | 'achtung' | 'engpass' | 'neutral';
}

export interface LiquiditaetAnsicht {
  /** Ohne Planposten gibt es keine Vorschau. */
  leer: boolean;
  sicher_titel: string;
  real_titel: string;
  hinweis: string;
  bereiche: VorschauBereich[];
  engpaesse: EngpassAnzeige[];
  konten: KontoUeberblick[];
}

export interface PlanBefehle {
  /** Monatsblatt; monat „2026-11“ oder null für den laufenden Monat. */
  plan_monatsblatt: { args: { monat: string | null }; antwort: Monatsblatt };
  plan_posten: { args: { id: number; monat: string }; antwort: PostenAngaben };
  /** Antwort: Nummer des Postens. */
  plan_posten_speichern: { args: { posten: PostenEingabe }; antwort: number };
  plan_posten_loeschen: { args: { id: number }; antwort: null };
  /** Liest die Eingabe und formuliert die Rückfrage „nur dieser Monat oder dauerhaft?“. */
  plan_betrag_frage: { args: { id: number; monat: string; betrag: string }; antwort: BetragFrage };
  plan_betrag_aendern: { args: { id: number; monat: string; betrag: string; dauerhaft: boolean }; antwort: null };
  plan_ausnahme_setzen: {
    args: { id: number; monat: string; art: 'entfaellt' | 'verschoben'; datum: string | null };
    antwort: null;
  };
  plan_ausnahme_entfernen: { args: { id: number; monat: string }; antwort: null };
  /** Der Betrag dieses Monats gilt ab jetzt immer. */
  plan_ausnahme_uebernehmen: { args: { id: number; monat: string }; antwort: null };
  plan_buchungen: { args: { id: number; monat: string }; antwort: PlanBuchungen };
  plan_zuordnen: { args: { id: number; monat: string; umsatzId: number }; antwort: null };
  plan_loesen: { args: { umsatzId: number }; antwort: null };
  vorschau_ansicht: { args: undefined; antwort: LiquiditaetAnsicht };
  /** „umbuchung_vormerken“ legt nur einen Planposten an – überwiesen wird nichts. */
  plan_engpass_beantworten: { args: { aufgabeId: number; antwort: string }; antwort: null };
}
