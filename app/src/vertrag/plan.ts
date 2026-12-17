// Vertrag von AP5 (docs/PLAN-SCHRITT-1.md) und P1 Planen (docs/PLAN-SCHRITT-2.md). Gegenstück: app/src-tauri/src/befehle/plan.rs.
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
  /** So gebucht wie geplant und ohne Ausnahme – die Zeile darf eingeklappt werden. */
  erledigt: boolean;
  buchungen: number;
  /** Anfang der Kennzahl-Namen: dahinter „:plan“, „:ist“, „:offen“, „:abweichung“. */
  schluessel: string;
  /** Der Tag wechselt zwischen zwei Posten („Ab Dezember 2026 am 28. („…“)“). */
  hinweis?: string;
  /** Schritt 10 · R: Hochrechnung bis Monatsende – nur Budgets im laufenden Monat. */
  hochrechnung?: import('./berichte').Hochrechnung;
  /** Schritt 10 · B2a: Balken eines Budgets (verbraucht, hochgerechnet, Budget). */
  balken?: BudgetBalken;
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
  /** „Übrig laut Plan“ mit Rechenweg – dieselbe Kennzahl wie die Kachel auf dem Start. */
  plan_kennzahl: Kennzahl;
  /** Einnahmen − Ausgaben aller Buchungen des Monats (gleicher Name wie in den Auswertungen). */
  ueberschuss: Kennzahl;
  /** „Überschuss bisher“ oder „Überschuss“. */
  ueberschuss_titel: string;
  ueberschuss_unter: string;
  ueberschuss_hinweis: string;
  /** Überschuss minus Ist der Planposten: Buchungen ohne Planposten (Saldo). */
  ungeplant: Kennzahl;
  ungeplant_text: string;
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
  /** Heute in Rücklagen gebunden (dieselbe Kennzahl wie in Plan › Rücklagen); null, wenn nichts gebunden ist. */
  zweckgebunden: Kennzahl | null;
  diagramm: Diagramm;
  tage: TagPunkt[];
  monate: MonatPunkt[];
  termine: TerminZeile[];
  /** Schritt 8 · P: Prognose in 3, 6 und 12 Monaten mit Band. */
  prognose: PrognoseBereich;
}

/** Ein Tag der Prognose: Linie (mit Sicherheit), Real und die Ränder des Bands. */
export interface BandPunkt {
  datum: string;
  sicher: BetragAnzeige;
  real: BetragAnzeige;
  unten: BetragAnzeige;
  oben: BetragAnzeige;
}

export interface HorizontZeile {
  /** Stelle in `verlauf`. */
  stelle: number;
  text: string;
}

export interface Horizont {
  monate: number;
  /** „3 Monate“ */
  titel: string;
  /** Letzte Stelle in `verlauf`. */
  bis: number;
  stand: Kennzahl;
  unten: Kennzahl;
  oben: Kennzahl;
  diagramm: Diagramm;
  engpaesse: Marke[];
  /** „Tag“ oder „Stichtag“ */
  zeilen_titel: string;
  zeilen: HorizontZeile[];
}

export interface PrognoseBereich {
  verlauf: BandPunkt[];
  horizonte: Horizont[];
}

export interface EngpassAnzeige {
  konto_id: number;
  /** Offene Aufgabe zu diesem Engpass; null, wenn schon entschieden. */
  aufgabe_id: number | null;
  titel: string;
  /** „Am tiefsten am 25.12.: −186,79 €“ – null, wenn der tiefste Tag der erste ist. */
  tiefster: string | null;
  grund: string;
  vorschlag: string;
  /** Betrag des Vorschlags mit Rechenweg (woran bemessen); null ohne Vorschlag. */
  vorschlag_betrag: Kennzahl | null;
  /** Der Vorschlag ohne Betrag: „von „Tagesgeld“ auf „Girokonto Tom“ umbuchen“. */
  vorschlag_rest: string;
  /** Sichtbare Warnung, wenn alle Haushaltskonten zusammen unter die Mindestreserve fallen. */
  reserve_warnung: string | null;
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
  /** Schritt 8 · P: Engpässe nach den 90 Tagen (nur Vorschlag, noch keine Aufgabe). */
  spaeter: EngpassAnzeige[];
  konten: KontoUeberblick[];
  linie_titel: string;
  /** leer ohne Band */
  band_titel: string;
  band_hinweis: string;
}

// ── Schritt 2 · P1 Planen (docs/PLAN-SCHRITT-2.md) ──

export type Ampelfarbe = 'gut' | 'achtung' | 'neutral';

// Plan › Rücklagen

export interface TopfZeile {
  id: number;
  name: string;
  /** „Jahreszahlung“, „Urlaub“ … */
  art: string;
  konto: string;
  ziel: BetragAnzeige | null;
  /** „15.12.2026“ oder „ohne Termin“ */
  faellig: string;
  reserviert: Kennzahl;
  /** null bei Töpfen ohne Ziel. */
  fehlt: Kennzahl | null;
  /** Nötiger Betrag je verbleibendem Einzahltermin. */
  je_termin: Kennzahl | null;
  /** „34,40 € am 1.“ oder „keine“ */
  zufuehrung: string;
  /** „im Plan“, „Ziel erreicht“, „Zuführung reicht nicht“ … */
  stand: string;
  zustand: Ampelfarbe;
  /** Anteil des Ziels in Tausendsteln (für den Balken). */
  fortschritt_promille: number;
}

export interface KontoDeckung {
  konto_id: number;
  konto: string;
  gebunden: Kennzahl;
  kontostand: BetragAnzeige;
  kontostand_schluessel: string;
  gedeckt: boolean;
  hinweis: string;
}

export interface TopfAuswahl {
  konten: Wahl[];
  /** Feste geplante Ausgaben, die aus einem Topf bezahlt werden können. */
  posten: Wahl[];
  arten: { wert: string; text: string }[];
}

export interface RuecklagenAnsicht {
  leer: boolean;
  gebunden: Kennzahl;
  /** „Frei bis zum nächsten Eingang“ – dieselbe Kennzahl wie auf dem Start; null ohne Plan. */
  frei: Kennzahl | null;
  toepfe: TopfZeile[];
  konten: KontoDeckung[];
  auswahl: TopfAuswahl;
  heute: string;
  hinweis: string;
  /** Schritt 8 · P: Rücklagen für Jahres-, Halbjahres- und Quartalszahlungen. */
  jahreszahlungen: JahreszahlungenAnsicht;
}

export interface Jahreszahlung {
  posten_id: number;
  name: string;
  /** „aus dem Vertrag „Kfz-Versicherung““ – leer ohne Vertrag. */
  herkunft: string;
  rhythmus: string;
  konto: string;
  naechste: string;
  betrag: BetragAnzeige;
  monatlich: Kennzahl;
  soll: Kennzahl;
  /** null ohne verknüpfte Rücklage */
  stand: Kennzahl | null;
  luecke: Kennzahl;
  noetig: Kennzahl | null;
  zustand_text: string;
  zustand: Ampelfarbe;
  topf_id: number | null;
  /** Vorbelegtes Formular „Rücklage anlegen“ – nur ohne verknüpfte Rücklage. */
  vorlage: TopfEingabe | null;
}

export interface JahreszahlungenAnsicht {
  zahlungen: Jahreszahlung[];
  monatlich: Kennzahl | null;
  luecke: Kennzahl | null;
  hinweis: string;
}

/** Eine Rücklage, wie das Formular sie zeigt und zurückgibt. Beträge und Datum als Text. */
export interface TopfEingabe {
  /** null = neue Rücklage */
  id: number | null;
  name: string;
  art: string;
  konto_id: number;
  /** leer = ohne Ziel */
  ziel: string;
  /** leer = ohne Termin */
  faellig: string;
  /** leer = keine Zuführung */
  zufuehrung: string;
  zufuehrung_tag: number;
  planposten_id: number | null;
  /** Was heute reserviert ist. */
  reserviert: string;
}

export interface ZahlungZeile {
  umsatz_id: number;
  datum: string;
  konto: string;
  text: string;
  betrag: BetragAnzeige;
  /** Von selbst zugeordnet, weil die Buchung die verknüpfte geplante Ausgabe erfüllt. */
  automatisch: boolean;
}

export interface TopfAngaben {
  eingabe: TopfEingabe;
  zeile: TopfZeile;
  zahlungen: ZahlungZeile[];
  moeglich: ZahlungZeile[];
}

// Plan › Was wäre wenn

export type AenderungArt = 'verschieben' | 'ausblenden' | 'betrag' | 'sparrate' | 'einmalig' | 'neu';

/** Eine Änderung eines Szenarios. Je nach `art` zählen andere Felder; gelesen wird im Kern. */
export interface AenderungEingabe {
  art: AenderungArt;
  posten_id: number | null;
  konto_id: number | null;
  /** Nur Sparrate: Zielkonto (null = das Geld bleibt auf dem Konto). */
  gegenkonto_id: number | null;
  /** Nur Verschieben: so viele Tage später (negativ: früher). */
  tage: number | null;
  /** „2027-03“ – ab diesem Monat. */
  monat: string;
  /** Nur Ausblenden: nur in diesem Monat. */
  nur_monat: boolean;
  betrag: string;
  /** Nur Einmalig: „05.12.2026“ */
  datum: string;
  name: string;
  /** Nur Einmalig und Neu: Es kommt Geld. */
  einnahme: boolean;
  /** Nur Neu: „monatlich“, „vierteljaehrlich“, „halbjaehrlich“, „jaehrlich“. */
  rhythmus?: string;
  /** Nur Neu: Tag im Monat (31 = Monatsletzter). */
  tag?: number | null;
}

export interface SzenarioEingabe {
  /** null = noch nicht gespeichert */
  id: number | null;
  name: string;
  aenderungen: AenderungEingabe[];
}

export interface KontoWirkung {
  /** null = Haushaltskonten zusammen */
  konto_id: number | null;
  name: string;
  niedrigster_vorher: Kennzahl;
  niedrigster_nachher: Kennzahl;
  frei_vorher: Kennzahl;
  frei_nachher: Kennzahl;
  /** leer ohne Engpass */
  engpass_vorher: string;
  engpass_nachher: string;
  geaendert: boolean;
  /** Schritt 8 · P: Stand in 3, 6, 12 Monaten vorher/nachher (soweit die Vorschau reicht). */
  prognose: { monate: number; vorher: Kennzahl; nachher: Kennzahl }[];
  /** Engpass nach den 90 Tagen – leer ohne. */
  spaeter_vorher: string;
  spaeter_nachher: string;
}

export interface SimulierteZahlung {
  datum: string;
  text: string;
  konto: string;
  betrag: BetragAnzeige;
  /** „simuliert“ */
  herkunft: string;
}

export interface SzenarioErgebnis {
  /** Je Änderung ein Satz, in der Reihenfolge der Eingabe. */
  aenderungen: string[];
  saetze: string[];
  bewertung: string;
  zustand: 'engpass' | 'achtung' | 'gut' | 'neutral';
  wirkung: KontoWirkung[];
  zahlungen: SimulierteZahlung[];
}

export interface GespeichertesSzenario {
  eingabe: SzenarioEingabe;
  ergebnis: SzenarioErgebnis;
}

export interface LeistenEingabe {
  was: string;
  betrag: string;
  termin: string;
  konto_id: number;
  /** 0 oder 1 = einmalig; ab 2 wird auch der Kauf auf Raten geprüft. */
  raten: number;
}

export interface LeistenVariante {
  kennung: 'einmalig' | 'spaeter' | 'raten';
  titel: string;
  ampel: 'gut' | 'achtung' | 'nein';
  pille: string;
  text: string;
  spielraum: Kennzahl | null;
  uebernehmbar: boolean;
}

export interface LeistenErgebnis {
  titel: string;
  varianten: LeistenVariante[];
  hinweis: string;
}

export interface SzenarienAnsicht {
  /** Ohne Planposten gibt es nichts durchzuspielen. */
  leer: boolean;
  gespeichert: GespeichertesSzenario[];
  auswahl: {
    konten: Wahl[];
    posten: Wahl[];
    monate: { wert: string; text: string }[];
    /** Schritt 8 · P: „Wie oft“ für einen neuen Posten, Texte aus dem Kern. */
    rhythmen: { wert: string; text: string }[];
  };
  /** Vorbelegung für „Leisten wir uns das?“. */
  leisten: LeistenEingabe;
  heute: string;
  hinweis: string;
  /** Schritt 8 · P: Eingabezeile „Was wäre, wenn …?“. */
  frage: { ki_bereit: boolean; hinweis: string; beispiele: string[] };
}

/** Antwort auf eine Frage „Was wäre wenn“ – übersetzt von der KI oder nach Stichworten, gerechnet im Kern. */
export interface SzenarioAntwort {
  moeglich: boolean;
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  quelle: 'ki' | 'stichworte';
  eingabe: SzenarioEingabe | null;
  ergebnis: SzenarioErgebnis | null;
  verworfen: string[];
}

// Plan › Ziele

export interface Sparziel {
  topf_id: number;
  name: string;
  ziel: BetragAnzeige;
  reserviert: Kennzahl;
  fortschritt_promille: number;
  mit_zufuehrung: string;
  /** leer, wenn es nichts zu sagen gibt */
  mit_tragbarer_rate: string;
  zustand: Ampelfarbe;
}

export interface Notfall {
  reserve: Kennzahl;
  notwendig: Kennzahl;
  /** „4,3 Monate“ – leer ohne notwendige Ausgaben im Plan. */
  reichweite: string;
  ziel: string;
  zustand: Ampelfarbe;
  hinweis: string;
}

export interface VerlaufZeile {
  monat: string;
  stichtag: string;
  guthaben: Kennzahl;
  schulden: Kennzahl;
  vermoegen: Kennzahl;
  /** „gebucht“ oder „erwartet“ */
  herkunft: string;
  guthaben_promille: number;
  schulden_promille: number;
  /** Schritt 9 · K: „Autokredit: letzte Rate am … – danach frei: … €/Monat“ */
  markierungen: string[];
}

/** Schritt 9 · K: Jahresende nach der Vorschau – nur Restschulden laut Tilgungsplan. */
export interface AusblickZeile {
  monat: string;
  stichtag: string;
  schulden: Kennzahl;
  schulden_promille: number;
  markierungen: string[];
}

export interface ZieleAnsicht {
  tragbare_rate: Kennzahl | null;
  ziele: Sparziel[];
  notfall: Notfall;
  verlauf: VerlaufZeile[];
  verlauf_hinweis: string;
  ausblick: AusblickZeile[];
  ausblick_hinweis: string;
  verlauf_warnungen: string[];
}

export interface PlanBefehle {
  // P1 · Rücklagen
  plan_ruecklagen: { args: undefined; antwort: RuecklagenAnsicht };
  plan_topf: { args: { id: number }; antwort: TopfAngaben };
  /** Antwort: Nummer der Rücklage. */
  plan_topf_speichern: { args: { topf: TopfEingabe }; antwort: number };
  plan_topf_loeschen: { args: { id: number }; antwort: null };
  /** Von Hand hineinlegen oder herausnehmen – ohne Buchung. */
  plan_topf_von_hand: { args: { id: number; betrag: string; entnehmen: boolean }; antwort: null };
  /** Die Buchung wurde aus der Rücklage bezahlt: löst die Bindung genau einmal. */
  plan_topf_zahlung_zuordnen: { args: { id: number; umsatzId: number }; antwort: null };
  plan_topf_zahlung_loesen: { args: { umsatzId: number }; antwort: null };
  // P1 · Was wäre wenn
  plan_szenarien: { args: undefined; antwort: SzenarienAnsicht };
  /** Rechnet durch, ändert nichts. */
  plan_szenario_rechnen: { args: { szenario: SzenarioEingabe }; antwort: SzenarioErgebnis };
  /** Speichert das Szenario; der Plan bleibt unverändert. Antwort: seine Nummer. */
  plan_szenario_speichern: { args: { szenario: SzenarioEingabe }; antwort: number };
  plan_szenario_loeschen: { args: { id: number }; antwort: null };
  /** Ausdrückliche Übernahme in den Plan. */
  plan_szenario_uebernehmen: { args: { id: number }; antwort: null };
  /** Schritt 8 · P: Frage in Klartext → Szenario (KI oder Stichworte), im Kern gerechnet. Ändert nichts. */
  plan_szenario_fragen: { args: { frage: string }; antwort: SzenarioAntwort };
  plan_leisten: { args: { eingabe: LeistenEingabe }; antwort: LeistenErgebnis };
  plan_leisten_uebernehmen: { args: { eingabe: LeistenEingabe; variante: string }; antwort: null };
  // P1 · Ziele
  plan_ziele: { args: undefined; antwort: ZieleAnsicht };
  // Schritt 1 · AP5
  /** Monatsblatt; monat „2026-11“ oder null für den laufenden Monat. */
  plan_monatsblatt: { args: { monat: string | null }; antwort: Monatsblatt };
  plan_posten: { args: { id: number; monat: string }; antwort: PostenAngaben };
  /** Antwort: Nummer des Postens. */
  plan_posten_speichern: { args: { posten: PostenEingabe }; antwort: number };
  plan_posten_loeschen: { args: { id: number }; antwort: null };
  /** Liest die Eingabe und formuliert die Rückfrage „nur dieser Monat oder dauerhaft?“. */
  plan_betrag_frage: { args: { id: number; monat: string; betrag: string }; antwort: BetragFrage };
  // Schritt 10 · B2a: Budget ändern – Vorschau → Setzen → Rückgängig (Beträge in Cent)
  plan_budget_vorschau: { args: { ziel: BudgetZiel; betrag: number | null }; antwort: BudgetVorschau };
  plan_budget_setzen: { args: { ziel: BudgetZiel; betrag: number }; antwort: BudgetGesetzt };
  plan_budget_zuruecknehmen: { args: { vorgang: number }; antwort: string };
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

// ── Schritt 10 · B2a: Budget ändern (kern::plan::budget) ────────────────────

/** Balken eines Budgets: fertige Promille-Werte einer gemeinsamen Skala. */
export interface BudgetBalken {
  verbraucht: number;
  hochgerechnet: number | null;
  budget: number;
  ueber: boolean;
  hochrechnung_ueber: boolean;
  /** Für Vorleser. */
  text: string;
  skala: number;
}

export interface BudgetZiel {
  posten_id: number | null;
  kategorie_id: number | null;
}

export interface BudgetVorschau {
  ziel: BudgetZiel;
  name: string;
  monat: string;
  titel: string;
  neu: boolean;
  konto: string;
  bisher: import('../vertrag').BetragAnzeige | null;
  betrag: import('../vertrag').BetragAnzeige;
  /** Kennzahl-Namen wie im Monatsblatt; mit „|vorschau=…“, solange die Vorschau abweicht. */
  betrag_schluessel: string;
  verbraucht_schluessel: string;
  /** Der Betrag, wie ihn die Spalte „Plan“ des Monatsblatts schreibt. */
  betrag_im_blatt: import('../vertrag').BetragAnzeige;
  unveraendert: boolean;
  /** Einstellbereich in Cent – der Regler ist ein gewöhnliches Schiebefeld. */
  regler: { min: number; max: number; schritt: number; wert: number; min_text: string; max_text: string };
  verbraucht: import('../vertrag').BetragAnzeige;
  balken: BudgetBalken;
  stand: string;
  zustand: string;
  frei: import('../vertrag').Kennzahl;
  hochrechnung: string | null;
  hochrechnung_hinweis: string | null;
  uebrig: import('../vertrag').Kennzahl;
  uebrig_bisher: import('../vertrag').BetragAnzeige;
  wirkung: string[];
}

export interface BudgetGesetzt {
  meldung: string;
  vorgang: number;
  posten_id: number;
}
