// Vertrag von P2 (docs/PLAN-SCHRITT-2.md). Gegenstück: app/src-tauri/src/befehle/abschluss.rs.
// Geld › Monatsabschluss. Alle Texte und Beträge kommen fertig aus dem Kern (crates/kern/src/abschluss/).
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

import type { BetragAnzeige, Kennzahl, RechenZeile } from '../vertrag';
import type { Sprung } from './aufgaben';

export interface NachweisAnzeige {
  betrag: BetragAnzeige;
  /** „am 20.10.“, „gezählt“, „Auszug bis 20.11.“ – leer, wenn der Nachweis am Stichtag liegt. */
  zusatz: string;
  schluessel: string;
}

export interface Zaehlen {
  /** „Bargeld am 30.11.2026 gezählt“ */
  titel: string;
  /** Vorbelegung des Felds, z. B. „86,50“ */
  vorschlag: string;
}

export type ZeilenStatus = 'stimmt' | 'differenz' | 'kein_nachweis' | 'offen' | 'nachtrag';
export type ZeilenTon = 'gut' | 'achtung' | 'neutral' | 'info' | 'differenz';

export interface AbschlussZeile {
  konto_id: number;
  name: string;
  waehrung: string;
  anfang: Kennzahl;
  eingaenge: Kennzahl;
  /** Ohne Vorzeichen (Spalte „Ausgänge“). */
  ausgaenge: Kennzahl;
  ende: Kennzahl;
  nachweis: NachweisAnzeige | null;
  status: ZeilenStatus;
  /** „stimmt“, „Differenz −12,50 €“, „kein Nachweis“ … */
  status_text: string;
  ton: ZeilenTon;
  erklaerung: string;
  /** Anfang + Eingänge − Ausgänge = Ende */
  rechenweg: RechenZeile[];
  /** Nachweis und Programm am selben Tag */
  vergleich: RechenZeile[];
  /** Schritt 10 · B2b: Satz zur Rangfolge der Nachweise, sobald ein Abgleich mit der Banking-App beteiligt ist. */
  rangfolge: string | null;
  differenz: Kennzahl | null;
  zaehlen: Zaehlen | null;
  /** Abgeschlossener Monat: Änderung seit dem Abschluss ohne Begründung. */
  unbegruendet: BetragAnzeige | null;
}

export interface SchrittAnzeige {
  titel: string;
  text: string;
  erledigt: boolean;
}

export interface AbschliessenKnopf {
  /** „November abschließen“ */
  text: string;
  moeglich: boolean;
  /** Warum (noch) nicht. */
  grund: string | null;
  frage_titel: string;
  frage_text: string;
  /** Die Bestätigung schließt Konten ohne Nachweis mit ab (als „ohne Nachweis“). */
  ohne_nachweis: boolean;
}

export interface DifferenzKarte {
  konto_id: number;
  titel: string;
  text: string;
  /** Text der Rückfrage vor der Kontrollbuchung. */
  frage: string;
  sprung: Sprung;
}

export interface Punkt {
  text: string;
  zusatz: string;
  betrag: BetragAnzeige | null;
  umsatz_id: number | null;
  sprung: Sprung | null;
}

export interface PunktGruppe {
  kennung: 'zeitraeume' | 'auszuege' | 'ohne_kategorie' | 'vorschlaege' | 'umbuchungen' | 'belege' | 'vormerkungen';
  titel: string;
  erklaerung: string;
  anzahl: number;
  leer: string;
  punkte: Punkt[];
  /** „und 4 weitere“ */
  weitere: string | null;
  sprung: Sprung | null;
}

export interface NachtragAnzeige {
  id: number;
  datum: string;
  konto: string;
  text: string;
  grund: string;
  betrag: BetragAnzeige;
  /** „von Hand“, „aus Auszug, noch nicht geprüft“ … */
  herkunft: string;
  umsatz_id: number | null;
}

export interface Quote {
  schluessel: string;
  titel: string;
  /** „12,3 %“ oder „–“ */
  text: string;
  erklaerung: string;
}

export interface MonatsZahlen {
  einnahmen: Kennzahl;
  ausgaben: Kennzahl;
  gespart: Kennzahl;
  sparquote: Quote;
  hinweis: string | null;
}

export interface AbschlussAnsicht {
  /** „2026-11“ */
  monat: string;
  /** „November 2026“ */
  titel: string;
  vorher: string | null;
  nachher: string | null;
  abgeschlossen: boolean;
  /** „offen“, „läuft noch“, „abgeschlossen“ */
  status: string;
  status_ton: 'achtung' | 'neutral' | 'gut';
  status_text: string | null;
  anfang_titel: string;
  ende_titel: string;
  zeilen: AbschlussZeile[];
  schritte: SchrittAnzeige[];
  /** „Noch offen: 1 Differenz, 1 Beleg“ oder leer */
  noch_offen: string;
  abschliessen: AbschliessenKnopf | null;
  /** Knopftext, wenn der Monat wieder geöffnet werden darf. */
  wieder_oeffnen: string | null;
  differenzen: DifferenzKarte[];
  gruppen: PunktGruppe[];
  nachtraege: NachtragAnzeige[];
  nachtrag_konten: { id: number; text: string }[];
  /** Vorbelegung: Monatsende, z. B. „31.10.2026“ */
  nachtrag_datum: string;
  kennzahlen: MonatsZahlen;
  /** Rückmeldung der letzten Aktion. */
  meldung: string | null;
  /** Ein älterer vergangener Monat ist noch nicht abgeschlossen (nur wenn ein späterer gezeigt wird). */
  aelter_offen: AelterOffen | null;
}

export interface AelterOffen {
  /** „2026-10“ */
  monat: string;
  /** „Oktober 2026 ist noch nicht abgeschlossen.“ */
  text: string;
  /** „Zu Oktober 2026 →“ */
  knopf: string;
}

export interface NachtragEingabe {
  konto_id: number;
  /** „31.10.2026“ */
  datum: string;
  /** ohne Vorzeichen */
  betrag: string;
  richtung: 'ausgabe' | 'einnahme';
  text: string;
  /** Pflicht: warum erst jetzt? */
  grund: string;
}

export interface AbschlussBefehle {
  /** `monat` = „2026-11“; null = ältester offener vergangener Monat, sonst der laufende. */
  abschluss_ansicht: { args: { monat: string | null }; antwort: AbschlussAnsicht };
  /** Nur nach Rückfrage. `ohneNachweis` bestätigt Konten ohne Nachweis ausdrücklich. */
  abschluss_abschliessen: { args: { monat: string; ohneNachweis: boolean }; antwort: AbschlussAnsicht };
  abschluss_wieder_oeffnen: { args: { monat: string; grund: string }; antwort: AbschlussAnsicht };
  /** Nur nach Rückfrage: bucht die Differenz als „Kontrollbuchung Monatsabschluss“. */
  abschluss_kontrollbuchung: { args: { monat: string; kontoId: number }; antwort: AbschlussAnsicht };
  abschluss_bestand_zaehlen: {
    args: { monat: string; kontoId: number; betrag: string };
    antwort: AbschlussAnsicht;
  };
  abschluss_nachtrag: { args: { monat: string; nachtrag: NachtragEingabe }; antwort: AbschlussAnsicht };
  abschluss_begruenden: { args: { monat: string; kontoId: number; grund: string }; antwort: AbschlussAnsicht };
  abschluss_beleg_nicht_noetig: { args: { monat: string; umsatzId: number }; antwort: AbschlussAnsicht };
}
