// Vertrag von S1 · Steuermappe (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/steuermappe.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

import type { BetragAnzeige, Kennzahl } from '../vertrag';

export type MappeTon = 'gut' | 'achtung' | 'info' | 'neutral';

export interface MappePille {
  text: string;
  ton: MappeTon;
}

/** Eine Auswahl: Wert für den Kern, Text für Menschen. */
export interface MappeWahl {
  wert: string;
  text: string;
}

export interface MappePerson {
  id: number;
  name: string;
}

export interface MappeArt {
  kennung: string;
  name: string;
  /** „Anlage Haushaltsnahe Aufwendungen · Handwerkerleistungen (nur Arbeitskosten)“ */
  ort: string;
  nur_arbeitskosten: boolean;
  hinweis: string;
}

/** Eine Anzahl (kein Geld), z. B. „Fälle 2026: 4“. */
export interface MappeZaehler {
  schluessel: string;
  titel: string;
  wert: string;
  unter: string;
  ton: MappeTon;
}

export interface MappeSumme {
  art: string;
  formular: string;
  /** Summe mit Rechenweg (Einzelposten); Titel = Position, Untertitel = Formular. */
  kennzahl: Kennzahl;
  /** „2 Fälle“ */
  anzahl: string;
  vorlaeufig: string | null;
}

export interface MappeFallZeile {
  id: number;
  titel: string;
  unter: string;
  betrag: BetragAnzeige | null;
  /** Text der Betragsspalte, „fehlt“ ohne Betrag. */
  betrag_text: string;
  status: MappePille;
}

/** Werte des Formulars, alle als Text; der Kern prüft und liest sie. */
export interface FallEingabe {
  id: number | null;
  person_id: number;
  /** „2026“; leer = Jahr des Datums. */
  jahr: string;
  art: string;
  datum: string;
  aussteller: string;
  beschreibung: string;
  /** Zählender Betrag (bei Handwerkern die Arbeitskosten); leer = fehlt. */
  betrag: string;
  /** Ganzer Rechnungsbetrag; leer = unbekannt. */
  rechnung: string;
  /** Beim Anlegen: offen, bar oder ohne. */
  zahlung: string;
}

export interface MappePruefZeile {
  schluessel: string;
  text: string;
  ton: MappeTon;
  fall_id: number | null;
  /** „Fall anlegen“ mit diesen Angaben (erwartete Bescheinigung). */
  vorlage: FallEingabe | null;
  /** Schlüssel für „Nicht steuerlich“. */
  nicht_steuerlich: string | null;
}

export interface MappeVorschlag {
  schluessel: string;
  umsatz_id: number;
  teil_id: number | null;
  titel: string;
  unter: string;
  betrag: BetragAnzeige;
  /** „Passt zu Kinderbetreuung (Anlage Kind)“ */
  art: string;
}

export interface SteuermappeAnsicht {
  nur_lesen: boolean;
  personen: MappePerson[];
  jahre: number[];
  person_id: number;
  jahr: number;
  titel: string;
  zaehler: MappeZaehler[];
  hinweis: string;
  summen: MappeSumme[];
  faelle: MappeFallZeile[];
  pruefliste: MappePruefZeile[];
  vorschlaege: MappeVorschlag[];
  arten: MappeArt[];
  neu: FallEingabe;
  leer: string;
}

export interface MappeAngabe {
  name: string;
  wert: string;
}

export interface MappeBelegKnopf {
  dokument_id: number;
  text: string;
}

export interface MappeZahlung {
  text: string;
  umsatz_id: number | null;
  /** „Zahlung 24.11.“ */
  sprung_text: string | null;
  /** Passende Buchungen, solange die Zahlung offen ist. */
  vorschlaege: MappeWahl[];
  /** Alle freien Buchungen des Jahres (passende zuerst). */
  auswahl: MappeWahl[];
  /** bar, ohne Bankbewegung, Zuordnung lösen … */
  weitere: MappeWahl[];
}

export interface FallDetails {
  id: number;
  titel: string;
  nur_lesen: boolean;
  person_id: number;
  jahr: number;
  status: MappePille;
  angaben: MappeAngabe[];
  art_hinweis: string;
  pruefpunkte: MappePruefZeile[];
  zahlung: MappeZahlung;
  belege: MappeBelegKnopf[];
  beleg_papier: boolean;
  /** Dokumente aus dem Eingang zum Anhängen („dokument:<id>“). */
  beleg_auswahl: MappeWahl[];
  eingabe: FallEingabe;
}

export interface SteuermappeBefehle {
  /** Ohne Angaben: erste Person, laufendes Jahr. Mit fallId: Person und Jahr dieses Falls. */
  steuermappe_ansicht: {
    args: { personId: number | null; jahr: number | null; fallId: number | null };
    antwort: SteuermappeAnsicht;
  };
  steuermappe_fall: { args: { id: number }; antwort: FallDetails };
  /** Anlegen (id null) oder ändern. Antwort: Kennung. */
  steuermappe_fall_speichern: { args: { eingabe: FallEingabe }; antwort: number };
  steuermappe_fall_entfernen: { args: { id: number }; antwort: null };
  /** wahl: „umsatz:<id>“, „teil:<umsatz>:<teil>“, „bar“, „ohne“ oder „offen“. */
  steuermappe_zahlung: { args: { fallId: number; wahl: string }; antwort: null };
  /** wahl: „dokument:<id>“, „weg:<id>“, „papier“ oder „kein_papier“. */
  steuermappe_beleg: { args: { fallId: number; wahl: string }; antwort: null };
  /** Vorschlag übernehmen. Antwort: Kennung des neuen Falls. */
  steuermappe_uebernehmen: {
    args: { umsatzId: number; teilId: number | null; personId: number };
    antwort: number;
  };
  /** „Nicht steuerlich“ merken; kommt nicht wieder. */
  steuermappe_nicht_steuerlich: { args: { schluessel: string }; antwort: null };
}
