// Vertrag von P3 (docs/PLAN-SCHRITT-2.md). Gegenstück: app/src-tauri/src/befehle/vertraege.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.
// Die Typen entsprechen kern::vertraege::ansicht. Alle Texte kommen fertig aus dem Kern.

import type { BetragAnzeige, Kennzahl } from '../vertrag';
import type { Antwort } from './aufgaben';
import type { Rhythmus } from './plan';
import type { Schreiben } from './schreiben';

export type VertragArt = 'kredit' | 'ratenkauf' | 'versicherung' | 'abo' | 'sonstiges';
export type VertragStatus = 'laeuft' | 'gekuendigt' | 'abgezahlt';
export type Einheit = 'tage' | 'wochen' | 'monate';
/** Bestimmt nur die Farbe eines Etiketts. */
export type Ton = 'wichtig' | 'achtung' | 'info' | 'gut' | 'neutral';

export interface Pille {
  text: string;
  ton: Ton;
}

export interface Wahl {
  id: number;
  name: string;
}

/** Formular eines Vertrags. Beträge, Zins und Daten als Text; gelesen wird im Kern. */
export interface VertragEingabe {
  /** null = neuer Vertrag */
  id: number | null;
  art: VertragArt;
  name: string;
  anbieter: string;
  anbieter_anschrift: string;
  referenz: string;
  konto_id: number;
  rhythmus: Rhythmus;
  /** „01.12.2026“ */
  erste_faelligkeit: string;
  letzte_faelligkeit: string;
  schlussrate: string;
  darlehen: string;
  /** „289,00“ */
  rate: string;
  /** „4,79“ */
  zins: string;
  gebuehr: string;
  bindung_bis: string;
  bindung_fundstelle: string;
  /** Leer = jüngste Kondition ändern; mit Datum = neue Kondition ab diesem Tag. */
  kondition_ab: string;
  suchtext: string;
  glaeubiger_id: string;
  mandatsreferenz: string;
  gegen_iban: string;
  laufzeit_bis: string;
  verlaengerung_monate: string;
  kuendigungsfrist_zahl: string;
  kuendigungsfrist_einheit: Einheit;
  kuendigung_fundstelle: string;
  /** Eigener Planposten, ein vorhandener (planposten_id) oder keiner. */
  plan: 'neu' | 'vorhanden' | 'keiner';
  planposten_id: number | null;
  dokumente: number[];
  notiz: string;
}

export interface VertragZeile {
  id: number;
  name: string;
  /** „monatlich · letzte Rate 12/2028“ */
  unter: string;
  betrag: BetragAnzeige;
  pille: Pille | null;
}

export interface VertragGruppe {
  kennung: string;
  titel: string;
  /** Belastung im Jahr für diese Gruppe; fehlt bei „Beendet“. */
  summe: Kennzahl | null;
  zeilen: VertragZeile[];
}

export interface HinweisAnzeige {
  id: number;
  art: 'neue_lastschrift' | 'doppelt' | 'preis';
  etikett: string;
  ton: Ton;
  titel: string;
  text: string;
  /** „Rückgabe bis 21.01.2027“ */
  frist: string | null;
  /** „schreiben“ = der Entwurf wurde schon erstellt. */
  status: 'offen' | 'schreiben';
  vertrag_id: number | null;
  umsatz_id: number;
  /** Vorbelegung, um aus einer neuen Lastschrift einen Vertrag zu machen. */
  vorlage: VertragEingabe | null;
}

export interface ForderungEingabe {
  id: number | null;
  name: string;
  gegenpartei: string;
  betrag: string;
  konto_id: number | null;
  vertrag_id: number | null;
  entstanden: string;
  faellig: string;
  suchtext: string;
  notiz: string;
}

export interface BuchungZeile {
  umsatz_id: number;
  datum: string;
  betrag: BetragAnzeige;
  text: string;
  /** „vorgemerkt“, „von Hand zugeordnet“ oder leer */
  zusatz: string;
}

export interface ForderungZeile {
  id: number;
  name: string;
  unter: string;
  anspruch: BetragAnzeige;
  eingegangen: BetragAnzeige;
  offen: Kennzahl;
  status: Pille;
  offen_noch: boolean;
  eingaenge: BuchungZeile[];
  moegliche: BuchungZeile[];
  eingabe: ForderungEingabe;
}

export interface VertraegeAnsicht {
  kennzahlen: Kennzahl[];
  gruppen: VertragGruppe[];
  hinweise: HinweisAnzeige[];
  forderungen: ForderungZeile[];
  /** Dokumente der Art „Vertrag“ ohne Vertrag. */
  dokumente_warten: Wahl[];
  konten: Wahl[];
  planposten: Wahl[];
  dokumente: Wahl[];
  leer: string;
  neu: VertragEingabe;
  neue_forderung: ForderungEingabe;
}

export interface Kachel {
  titel: string;
  wert: string;
  unter: string;
  /** Geldwerte haben eine Kennzahl mit Rechenweg. */
  kennzahl: Kennzahl | null;
}

export interface TerminZeile {
  faellig: string;
  soll: BetragAnzeige;
  ist: BetragAnzeige | null;
  zustand: Pille;
  buchungen: BuchungZeile[];
}

export interface ZahlungenAnsicht {
  jahr: number;
  jahre: number[];
  soll: BetragAnzeige;
  ist: BetragAnzeige;
  unterschied: Kennzahl;
  hinweis: string;
  zeilen: TerminZeile[];
  ohne_termin: BuchungZeile[];
  moegliche: BuchungZeile[];
}

export interface TilgungZeile {
  nr: number;
  datum: string;
  rate: BetragAnzeige;
  zins: BetragAnzeige;
  tilgung: BetragAnzeige;
  gebuehr: BetragAnzeige;
  rest: BetragAnzeige;
  vorbei: boolean;
  naechste: boolean;
}

export interface TilgungAnsicht {
  pruefung: Pille;
  mit_gebuehr: boolean;
  zeilen: TilgungZeile[];
  summe_rate: BetragAnzeige;
  summe_zins: BetragAnzeige;
  summe_gebuehr: BetragAnzeige;
  summe_tilgung: BetragAnzeige;
}

export interface VariantenEingabe {
  sondertilgung: string;
  kosten: string;
  neuer_zins: string;
}

export interface VarianteZeile {
  kennung: 'weiterzahlen' | 'sondertilgen' | 'abloesen' | 'umschulden';
  titel: string;
  unter: string;
  raten: string;
  zinsen: Kennzahl;
  kosten: BetragAnzeige | null;
  ersparnis: Kennzahl | null;
  bewertung: Pille;
}

export interface VariantenAnsicht {
  stichtag: string;
  restschuld: BetragAnzeige;
  eingabe: VariantenEingabe;
  zeilen: VarianteZeile[];
  saetze: string[];
}

export interface FristEingabe {
  id: number | null;
  vertrag_id: number;
  art: 'angebot' | 'kuendigung' | 'zinsbindung' | 'null_prozent' | 'sonstiges';
  datum: string;
  titel: string;
  dokument_id: number | null;
  fundstelle: string;
}

export interface FristAnzeige {
  etikett: string;
  datum: string;
  text: string;
  fundstelle: string;
  dokument_id: number | null;
  dokument: string | null;
  ton: Ton;
  /** Nur bei Fristen von Hand. */
  eingabe: FristEingabe | null;
}

export interface VertragDetail {
  id: number;
  titel: string;
  unter: string;
  status: Pille;
  laeuft: boolean;
  kacheln: Kachel[];
  abgleich: Pille;
  /** Satz zum Planposten des Vertrags. */
  plan: string;
  angaben: { name: string; wert: string }[];
  zahlungen: ZahlungenAnsicht;
  tilgungsplan: TilgungAnsicht | null;
  tilgung_fehlt: string | null;
  varianten: VariantenAnsicht | null;
  fristen: FristAnzeige[];
  konditionen: { id: number; text: string; loeschbar: boolean }[];
  historie: string[];
  dokumente: Wahl[];
  frei: { titel: string; text: string; antworten: Antwort[] } | null;
  eingabe: VertragEingabe;
  neue_frist: FristEingabe;
}

export interface VertraegeBefehle {
  vertraege_ansicht: { args: undefined; antwort: VertraegeAnsicht };
  /** jahr = Jahressicht Soll/Ist; null = laufendes Jahr. */
  vertrag_detail: { args: { id: number; jahr: number | null }; antwort: VertragDetail };
  vertrag_speichern: { args: { vertrag: VertragEingabe }; antwort: number };
  vertrag_loeschen: { args: { id: number }; antwort: null };
  /** zum = „31.12.2027“; leer bei „laeuft“. */
  vertrag_status_setzen: { args: { id: number; status: VertragStatus; zum: string }; antwort: null };
  vertrag_kondition_loeschen: { args: { id: number }; antwort: null };
  vertrag_varianten: { args: { id: number; eingabe: VariantenEingabe }; antwort: VariantenAnsicht };
  vertrag_zahlung_zuordnen: { args: { id: number; umsatzId: number }; antwort: null };
  vertrag_zahlung_loesen: { args: { umsatzId: number }; antwort: null };
  vertrag_frist_speichern: { args: { frist: FristEingabe }; antwort: number };
  vertrag_frist_loeschen: { args: { id: number }; antwort: null };
  /** Entwurf einer Kündigung. Verschickt wird nichts. */
  vertrag_kuendigung_entwerfen: { args: { id: number }; antwort: Schreiben };
  /** Frei werdende Rate: legt nur einen Planposten an. */
  vertrag_frei_entscheiden: { args: { id: number; entscheidung: string }; antwort: null };
  waechter_in_ordnung: { args: { id: number }; antwort: null };
  /** Entwurf zum Hinweis. Die Aufgabe in „Zu erledigen“ ist damit beantwortet. */
  waechter_schreiben: { args: { id: number }; antwort: Schreiben };
  forderung_speichern: { args: { forderung: ForderungEingabe }; antwort: number };
  forderung_loeschen: { args: { id: number }; antwort: null };
  forderung_aufgeben: { args: { id: number; aufgegeben: boolean }; antwort: null };
  forderung_eingang_zuordnen: { args: { id: number; umsatzId: number }; antwort: null };
  forderung_eingang_loesen: { args: { umsatzId: number }; antwort: null };
}
