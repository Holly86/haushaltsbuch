// Vertrag von P3 (docs/PLAN-SCHRITT-2.md). Gegenstück: app/src-tauri/src/befehle/vertraege.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.
// Die Typen entsprechen kern::vertraege::ansicht. Alle Texte kommen fertig aus dem Kern.

import type { BetragAnzeige, Kennzahl } from '../vertrag';
import type { Antwort } from './aufgaben';
import type { Rhythmus, SzenarioErgebnis } from './plan';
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
  /** Gruppe in der Liste (`wohnen` …); leer = passend zur Art. */
  gruppe: string;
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
  /** Auswahl „Gruppe“ – dieselbe Liste wie die Vertragsvorschläge (erster Eintrag: leer = passend zur Art). */
  gruppen_wahl: GruppeWahl[];
  /** Auswahl „Wie oft“ (Texte aus dem Kern). */
  rhythmen: RhythmusWahl[];
}

export interface GruppeWahl {
  wert: string;
  text: string;
}

/** Eintrag einer Auswahl „Wie oft“ (kern::plan::RhythmusWahl). */
export interface RhythmusWahl {
  wert: Rhythmus;
  /** „jeden Monat“, „alle 3 Monate“ … */
  text: string;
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

// ── Schritt 4 · T2: Vergleichen, Markt, Maßnahmen (kern::vertraege::{markt, vergleich, massnahmen}) ──

export type MarktArt = 'kredit' | 'tarif';

/** Formular für ein Angebot (Tarif) oder eine Marktkondition (Kredit). Alles Text; gelesen wird im Kern. */
export interface MarktEingabe {
  /** null = neu */
  id: number | null;
  art: MarktArt;
  /** Tarif: die Versicherung, zu der das Angebot gehört. */
  vertrag_id: number | null;
  anbieter: string;
  bezeichnung: string;
  /** „3,89“ */
  zins_effektiv: string;
  zins_nominal: string;
  /** Monate */
  laufzeit_von: string;
  laufzeit_bis: string;
  betrag_von: string;
  betrag_bis: string;
  /** Leer = „Angebot erforderlich“. */
  beitrag: string;
  rhythmus: Rhythmus;
  leistung: string;
  selbstbehalt: string;
  ausschluesse: string;
  kuendigungsfrist: string;
  vergleichbar: boolean;
  wechselkosten: string;
  quelle: string;
  quelle_adresse: string;
  /** „12.11.2026“ */
  abgerufen: string;
  gueltig_bis: string;
  notiz: string;
}

/** Vorschlag der KI für das Formular. Gespeichert ist damit nichts. */
export interface MarktGelesen {
  eingabe: MarktEingabe;
  hinweise: string[];
}

export interface VersicherungAngabenEingabe {
  vertrag_id: number;
  leistung: string;
  selbstbehalt: string;
  ausschluesse: string;
}

/** Eine Spalte im Nebeneinander: der eigene Vertrag oder ein Angebot. */
export interface VergleichSpalte {
  art: 'eigen' | 'angebot';
  kondition_id: number | null;
  titel: string;
  status: Pille;
  im_jahr: Kennzahl | null;
  /** „186,40 € je Monat“ oder „Angebot erforderlich“ */
  beitrag: string;
  leistung: string;
  selbstbehalt: string;
  ausschluesse: string;
  kuendigungsfrist: string;
  beleg: string;
  quelle_adresse: string;
  ersparnis: Kennzahl | null;
  /** Warum keine Ersparnis dasteht – oder leer. */
  ersparnis_text: string;
  im_vergleich: boolean;
  vergleichbar: boolean;
  bestaetigbar: boolean;
  eingabe: MarktEingabe | null;
}

export interface VersicherungVergleich {
  vertrag_id: number;
  name: string;
  unter: string;
  spalten: VergleichSpalte[];
  satz: string;
  angaben: VersicherungAngabenEingabe;
  neu: MarktEingabe;
}

export interface KreditMarktZeile {
  kondition_id: number;
  titel: string;
  zins: string;
  bewertung: Pille;
  /** Zinsersparnis = Grenze der Wechselkosten. */
  grenze: Kennzahl | null;
  kosten: BetragAnzeige | null;
  ersparnis: Kennzahl | null;
  satz: string;
}

export interface KreditVergleich {
  vertrag_id: number;
  name: string;
  unter: string;
  zeilen: KreditMarktZeile[];
  satz: string;
}

export interface MarktZeile {
  id: number;
  art: MarktArt;
  titel: string;
  unter: string;
  status: Pille;
  beleg: string;
  quelle_adresse: string;
  eingabe: MarktEingabe;
}

export interface VergleichAnsicht {
  versicherungen: VersicherungVergleich[];
  kredite: KreditVergleich[];
  markt: MarktZeile[];
  neu_kredit: MarktEingabe;
  versicherungen_wahl: Wahl[];
  /** Die KI ist eingeschaltet: „Aus Text lesen“ wird angeboten. */
  ki_bereit: boolean;
  hinweis: string;
  leer_versicherungen: string;
  leer_markt: string;
  /** Schritt 9 · K: eigene Kredite neben dem Durchschnitt der Bundesbank. */
  durchschnitt: DurchschnittVergleich[];
  bundesbank: BundesbankStand;
}

// ── Schritt 9 · K: Zinsvergleich mit der Bundesbank (kern::vertraege::zinsstatistik) ──

export interface Auswahl {
  wert: string;
  text: string;
}

export interface DurchschnittVergleich {
  vertrag_id: number;
  name: string;
  /** `konsum` oder `wohnbau` – am Vertrag änderbar. */
  kreditart: string;
  kreditarten: Auswahl[];
  bindung: string;
  eigener_zins: string;
  durchschnitt: string | null;
  unterschied: string | null;
  /** Zinsen bis zum Ende: eigener Zins minus Durchschnitt (gleiche Rate). */
  wirkung: Kennzahl | null;
  satz: string;
  /** `gut`, `info`, `neutral` oder `achtung` */
  ton: string;
}

export interface BundesbankStand {
  text: string;
  automatisch: string;
  /** Immer sichtbar: unverständliche Reihen, veraltete Werte. */
  warnungen: string[];
  hinweis: string;
}

export interface BundesbankBericht {
  text: string;
  /** `gut`, `info` oder `achtung` */
  ton: string;
  zeilen: string[];
}

export type MassnahmeArt = 'jahreszahlung' | 'sondertilgung' | 'abloesen' | 'umschulden';
export type MassnahmeFeld = 'betrag' | 'datum' | 'zins' | 'kosten';

export interface MassnahmeEingabe {
  art: MassnahmeArt;
  vertrag_id: number;
  betrag: string;
  /** Nur Jahreszahlung: „15.12.2026“ */
  datum: string;
  /** Nur Umschulden: neuer Sollzins, „3,82“ */
  zins: string;
  /** Leer = gesetzliche Obergrenze annehmen (Kredit) bzw. keine. */
  kosten: string;
}

export interface MassnahmeMoeglich {
  /** „sondertilgung:3“ */
  kennung: string;
  titel: string;
  unter: string;
  /** Maßnahmen mit derselben Gruppe schließen sich aus. */
  gruppe: string;
  ausschluss: string;
  felder: MassnahmeFeld[];
  eingabe: MassnahmeEingabe;
}

export interface GerechneteMassnahme {
  kennung: string;
  titel: string;
  satz: string;
  ersparnis: Kennzahl;
  bewertung: Pille;
}

export interface MassnahmenErgebnis {
  massnahmen: GerechneteMassnahme[];
  ersparnis: Kennzahl;
  /** Niedrigster Stand der belasteten Konten mit allen Maßnahmen. */
  tiefster: Kennzahl;
  tiefster_konto: string;
  tiefster_satz: string;
  wirkung: SzenarioErgebnis;
}

export interface UmgesetztEingabe {
  id: number | null;
  name: string;
  vertrag_id: number | null;
  umgesetzt_am: string;
  vorher: string;
  geplant: string;
  wechselkosten_geplant: string;
  /** Leer = noch nicht bekannt. */
  wechselkosten_ist: string;
  notiz: string;
  /** U4: Art der umgesetzten Maßnahme. Bei Kreditmaßnahmen rechnet der Kern „vorher“ und „geplant“ selbst. */
  art: WirkungArt;
  /** U4, nur Sondertilgung: Betrag, „2.000,00“. */
  sondertilgung: string;
  /** U4, nur Umschulden: neuer Sollzins, „3,82“. */
  zins: string;
  /** U4, nur Umschulden: der neue Kredit, falls angelegt. */
  folge_vertrag_id: number | null;
}

export type WirkungArt = 'wechsel' | 'sondertilgung' | 'abloesen' | 'umschulden';

/** U4: Was eine Kreditmaßnahme am Tilgungsplan ändert. */
export interface TilgungWirkung {
  /** „Letzte Rate am … statt am …: 7 Monate kürzer (…).“ */
  laufzeit: string;
  monate_kuerzer: number;
  /** Wegfallende (und kleinere) Raten gesamt, geplant. */
  raten: Kennzahl;
  entfallend: number;
  erste: string | null;
  offen_bis: string | null;
}

export interface WirkungZeile {
  id: number;
  name: string;
  unter: string;
  status: Pille;
  /** Wechsel: geplant im ersten Jahr; Kreditmaßnahme: eingesparte Zinsen gesamt. */
  geplant_im_jahr: Kennzahl;
  /** U4: „im ersten Jahr“ oder „gesamt“. */
  geplant_text: string;
  /** U4: nur bei Sondertilgung, Ablösen, Umschulden. */
  tilgung: TilgungWirkung | null;
  geplant: Kennzahl | null;
  /** null = noch zu früh */
  realisiert: Kennzahl | null;
  prognosefehler: Kennzahl | null;
  satz: string;
  eingabe: UmgesetztEingabe;
}

export interface MassnahmenAnsicht {
  moeglich: MassnahmeMoeglich[];
  im_plan: string[];
  umgesetzt: WirkungZeile[];
  neu_umgesetzt: UmgesetztEingabe;
  vertraege: Wahl[];
  /** U4: Kredite mit Tilgungsplan. */
  kredite: Wahl[];
  /** U4: Arten einer umgesetzten Maßnahme. */
  arten: { wert: WirkungArt; text: string }[];
  hinweis: string;
  leer_moeglich: string;
  leer_umgesetzt: string;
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
  // Schritt 4 · T2
  vergleich_ansicht: { args: undefined; antwort: VergleichAnsicht };
  versicherung_angaben_speichern: { args: { angaben: VersicherungAngabenEingabe }; antwort: null };
  /** Angebot oder Marktkondition – nur mit Quelle, Abrufdatum und „gültig bis“. */
  markt_speichern: { args: { kondition: MarktEingabe }; antwort: number };
  markt_loeschen: { args: { id: number }; antwort: null };
  /** Der Mensch bestätigt, dass die Leistung vergleichbar ist. */
  markt_vergleichbar_setzen: { args: { id: number; vergleichbar: boolean }; antwort: null };
  /** Die KI schlägt Felder vor (nur wenn eingeschaltet). Gespeichert wird nichts. */
  markt_aus_text: { args: { art: MarktArt; vertragId: number | null; text: string }; antwort: MarktGelesen };
  massnahmen_ansicht: { args: undefined; antwort: MassnahmenAnsicht };
  /** Rechnet die gewählten Maßnahmen gemeinsam. Ändert nichts. */
  massnahmen_rechnen: { args: { massnahmen: MassnahmeEingabe[] }; antwort: MassnahmenErgebnis };
  massnahme_umgesetzt_speichern: { args: { massnahme: UmgesetztEingabe }; antwort: number };
  massnahme_umgesetzt_loeschen: { args: { id: number }; antwort: null };
  // Schritt 9 · K
  /** Holt die Durchschnittszinsen der Bundesbank (im Hintergrund, ohne Sperre). */
  markt_bundesbank_abrufen: { args: undefined; antwort: BundesbankBericht };
  /** Art eines eigenen Kredits für den Vergleich: `konsum` oder `wohnbau`. */
  vertrag_kreditart_setzen: { args: { vertragId: number; art: string }; antwort: null };
}
