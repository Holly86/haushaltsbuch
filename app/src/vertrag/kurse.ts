// Vertrag von T4 · Fremdwährung und Kurse (docs/PLAN-SCHRITT-4.md). Gegenstück: app/src-tauri/src/befehle/kurse.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl. Auch Kurse kommen nur als
// fertiger Text („1 USD = 0,9200 €“); eingegeben wird ein Kurs als Text, gelesen wird er im Kern.

import type { Kennzahl } from '../vertrag';

export interface KursZeile {
  id: number;
  /** „27.11.2026“ */
  tag: string;
  /** „1 USD = 0,9200 €“ */
  kurs: string;
  /** „von Hand eingetragen“ oder „aus einem Umtausch erkannt“ */
  herkunft: string;
  /** Quellenangabe, z. B. „EZB-Referenzkurs“. */
  quelle: string;
  /** Wie eingegeben bzw. belegt („1 € = 1,0870 USD“), wenn es vom Kurs abweicht; sonst leer. */
  eingabe: string;
  /** Dieser Kurs gilt heute für die Umrechnung. */
  gilt: boolean;
  loeschbar: boolean;
  /** Bei Kursen aus einem Umtausch: die Buchung (Sprung nach Geld › Buchungen). */
  buchung_id: number | null;
}

/** Umrechnung eines Kontos in Fremdwährung (Seitenpanel des Kontos unter Geld › Konten). */
export interface KontoKurse {
  konto_id: number;
  name: string;
  waehrung: string;
  /** Euro-Gegenwert heute mit Rechenweg (Kurs, Datum, Quelle); null ohne Kurs. */
  gegenwert: Kennzahl | null;
  vorlaeufig: boolean;
  /** Kurz für die Pille, z. B. „Kurs vom 27.11.2026“ oder „Kurs fehlt“. */
  zustand: string;
  ton: 'gut' | 'achtung';
  hinweis: string;
  kurse: KursZeile[];
}

export interface KurseAnsicht {
  konten: KontoKurse[];
  /** Vorbelegung für „Kurs eintragen“: heute, „30.11.2026“. */
  heute: string;
  nur_lesen: boolean;
  erklaerung: string;
}

/** Felder von „Kurs eintragen“, alles als Text wie im Formular. */
export interface KursEingabe {
  waehrung: string;
  /** „27.11.2026“ – gelesen wird im Kern. */
  tag: string;
  /** Die Zahl, z. B. „0,92“ oder „1,0870“. */
  kurs: string;
  /** „1 USD kostet … €“ oder „1 € sind … USD“ (so nennt die EZB ihre Referenzkurse). */
  richtung: 'euro_je_einheit' | 'einheiten_je_euro';
  /** Woher der Kurs stammt. Pflicht. */
  quelle: string;
}

export interface KursGespeichert {
  /** Fertiger Satz. */
  text: string;
  ansicht: KurseAnsicht;
}

export interface KurseBefehle {
  kurse_ansicht: { args: undefined; antwort: KurseAnsicht };
  kurs_eintragen: { args: { eingabe: KursEingabe }; antwort: KursGespeichert };
  /** Nur von Hand eingetragene Kurse. */
  kurs_loeschen: { args: { id: number }; antwort: KursGespeichert };
}
