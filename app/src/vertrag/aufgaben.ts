// Vertrag von AP4 (docs/PLAN-SCHRITT-1.md). Gegenstück: app/src-tauri/src/befehle/aufgaben.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge und Daten gehen als Text so in den Kern, wie sie getippt wurden („12,50“, „30.11.2026“);
// der Kern liest sie. Die Oberfläche rechnet und formatiert nichts.

/** Ein-Klick-Antwort einer Rückfrage. */
export interface Antwort {
  kennung: string;
  text: string;
}

/** Wohin der Sprung-Knopf „→“ führt. Wird als Fenster-Ereignis `hhb-springen` weitergegeben. */
export interface Sprung {
  /** Beschriftung ohne Pfeil, z. B. „Konto ansehen“. */
  text: string;
  seite: string;
  /** Reiter klein mit Bindestrichen, z. B. „konten-und-banken“. */
  reiter: string | null;
  id: number | null;
}

export interface AufgabeAnzeige {
  id: number;
  art: string;
  /** Kurzes Etikett links, z. B. „Rückfrage“. */
  etikett: string;
  /** Farbe des Etiketts: wichtig = rot (Achtung). */
  ton: 'wichtig' | 'info' | 'neutral';
  wichtig: boolean;
  titel: string;
  text: string;
  /** z. B. „bis 03.12.“ */
  faellig: string | null;
  ueberfaellig: boolean;
  antworten: Antwort[];
  /** Erledigt sich von selbst, sobald die Ursache behoben ist (kein Knopf „Erledigt“). */
  von_selbst: boolean;
  sprung: Sprung | null;
}

/** Schritt 10 · A: Eine Zeile der Liste – eine einzelne Aufgabe oder ein Bündel gleichartiger. */
export interface Punkt {
  /** „a:12“ (Aufgabe 12) oder „b:erfassen.auszug_fehlt“ (Bündel). */
  kennung: string;
  buendel: boolean;
  etikett: string;
  ton: 'wichtig' | 'info' | 'neutral';
  /** Titel der Aufgabe bzw. „Kontoauszug fehlt für 4 Konten“. */
  titel: string;
  faellig: string | null;
  ueberfaellig: boolean;
  /** Die Aufgaben des Punkts, in Rangfolge. */
  aufgaben: number[];
  /** Nur bei Bündeln: Sprung zur Seite, auf der sich alle zusammen abarbeiten lassen. */
  sprung: Sprung | null;
}

export interface ZuErledigenAnsicht {
  /** „9 Entscheidungen“ oder „Zu erledigen“ */
  titel: string;
  /** Anzahl der Punkte (Bündel zählen einmal) – auch der Zähler in der Seitenleiste. */
  anzahl: number;
  /** Anzahl der einzelnen Aufgaben dahinter. */
  einzeln: number;
  /** Die Liste in Rangfolge (Regel im Kern: `erfassen::zu_erledigen::Rang`). */
  punkte: Punkt[];
  wichtige: number;
  sofort_sichtbar: number;
  /** „Alle 9 zeigen“ oder null */
  alle_zeigen: string | null;
  leer: string;
  aufgaben: AufgabeAnzeige[];
}

export interface NeuEintrag {
  kennung: string;
  text: string;
  erklaerung: string;
  /** false = sichtbar, aber „folgt“. */
  verfuegbar: boolean;
}

export interface KontoWahl {
  id: number;
  text: string;
  bargeld: boolean;
}

export interface KategorieWahl {
  id: number;
  /** „Lebensmittel › Bäckerei“ */
  text: string;
  richtung: 'einnahme' | 'ausgabe' | 'neutral';
}

export interface NeuAnsicht {
  /** Heute für das Datumsfeld, z. B. „30.11.2026“. */
  heute: string;
  eintraege: NeuEintrag[];
  konten: KontoWahl[];
  kategorien: KategorieWahl[];
}

export interface BuchungEingabe {
  konto_id: number;
  datum: string;
  /** Ohne Vorzeichen, so wie getippt: „12,50“. */
  betrag: string;
  richtung: 'ausgabe' | 'einnahme';
  gegenpartei: string;
  zweck: string;
  kategorie_id: number | null;
  notiz: string;
}

export interface UmbuchungEingabe {
  von_konto_id: number;
  nach_konto_id: number;
  datum: string;
  betrag: string;
  zweck: string;
}

export interface Erfasst {
  umsatz_ids: number[];
  /** Fertiger Satz zum Anzeigen. */
  text: string;
}

export interface Wahl {
  wert: string;
  text: string;
}

export interface ZugangWahl extends Wahl {
  erklaerung: string;
  /** Abruf kommt erst später. */
  folgt: boolean;
}

/** Felder des Kontoformulars, alles als Text wie im Formular. */
export interface KontoEingabe {
  name: string;
  bank: string;
  iban: string;
  /** Schritt 7 · B: nur bei Art Kreditkarte; der Kern speichert nur die maskierte Form. */
  kartennummer: string;
  /** Schritt 7 · B: eigenes Bild als `data:`-Adresse (leer = Bankzeichen). */
  bild: string;
  art: string;
  besitzer: string;
  waehrung: string;
  zugang: string;
  /** z. B. „30.09.2026“ */
  anfangsdatum: string;
  /** z. B. „1.655,20“ */
  anfangssaldo: string;
  haushaltskonto: boolean;
}

export interface KontoEintrag {
  id: number;
  name: string;
  bank: string;
  iban: string;
  /** Maskiert, z. B. „5100 00•• •••• 4711“, oder leer. */
  kartennummer: string;
  /** Unter dem Namen: „Karte 5100 00•• •••• 4711“ bei Kreditkarten, sonst die IBAN. */
  nummer: string;
  art_text: string;
  besitzer_text: string;
  zugang_text: string;
  waehrung: string;
  /** „1.655,20 €“ – so eingetragen, nicht gerechnet. */
  anfangssaldo_text: string;
  /** „ab 30.09.2026“ */
  anfangsdatum_text: string;
  haushaltskonto: boolean;
  aktiv: boolean;
  /** „aufgelöst“ oder leer */
  zustand_text: string;
  buchungen_text: string;
  loeschbar: boolean;
  nach_oben: boolean;
  nach_unten: boolean;
  eingabe: KontoEingabe;
}

export interface KontenVerwaltung {
  konten: KontoEintrag[];
  arten: Wahl[];
  besitzer: Wahl[];
  zugaenge: ZugangWahl[];
  waehrungen: Wahl[];
  neu: KontoEingabe;
}

export interface Speicherergebnis {
  gespeichert: boolean;
  id: number | null;
  /** Vor dem Speichern noch bestätigen (z. B. Anfangssaldo ändert Stände). */
  rueckfrage: string | null;
  text: string;
}

/** Schritt 7 · B: Bankzeichen eines Kontos (Kürzel im farbigen Kreis) oder sein eigenes Bild. */
export interface Bankzeichen {
  konto_id: number;
  /** Name des Kontos (eindeutig im Haushalt). */
  konto: string;
  /** „S“, „VR“, „DKB“ … */
  kuerzel: string;
  /** Nummer in der eigenen Palette (`--bankzeichen-0` …). */
  farbe: number;
  /** Für den Tooltip, z. B. „Sparkasse“. */
  titel: string;
  /** Eigenes Bild als `data:`-Adresse. */
  bild: string | null;
}

export interface BankzeichenAnsicht {
  konten: Bankzeichen[];
}

export interface AufgabenBefehle {
  /** Aktualisiert die selbst erzeugten Aufgaben und liefert die Liste „Zu erledigen“. */
  zu_erledigen_ansicht: { args: undefined; antwort: ZuErledigenAnsicht };
  /** Ein-Klick-Antwort; `antwort` null erledigt eine Aufgabe ohne Antwortknöpfe. */
  aufgabe_beantworten: { args: { id: number; antwort: string | null }; antwort: ZuErledigenAnsicht };
  neu_ansicht: { args: undefined; antwort: NeuAnsicht };
  buchung_erfassen: { args: { buchung: BuchungEingabe }; antwort: Erfasst };
  umbuchung_erfassen: { args: { umbuchung: UmbuchungEingabe }; antwort: Erfasst };
  konten_verwaltung: { args: undefined; antwort: KontenVerwaltung };
  /** `id` null legt an. Ohne `bestaetigt` kommt bei Saldoänderung erst eine Rückfrage zurück. */
  konto_speichern: {
    args: { id: number | null; konto: KontoEingabe; bestaetigt: boolean };
    antwort: Speicherergebnis;
  };
  konto_aufloesen: { args: { id: number }; antwort: string };
  konto_wieder_oeffnen: { args: { id: number }; antwort: string };
  konto_loeschen: { args: { id: number }; antwort: string };
  konto_verschieben: { args: { id: number; richtung: 'oben' | 'unten' }; antwort: KontenVerwaltung };
  /** Schritt 7 · B: Bankzeichen und Bilder aller Konten (auch aufgelöster). */
  bankzeichen_ansicht: { args: undefined; antwort: BankzeichenAnsicht };
}
