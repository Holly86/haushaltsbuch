// Vertrag zwischen Oberfläche und Programmkern (Tauri-Befehle in app/src-tauri/src/befehle.rs).
// Diese Datei und die Dateien in vertrag/ (je Arbeitspaket eine) beschreiben die Schnittstelle.
// Ändert sich ein Befehl, werden beide Seiten im selben Schritt angepasst.
//
// Grundsatz: Die Oberfläche rechnet nichts und formatiert keine Beträge oder Daten.
// Alle Texte („8.111,20 €“, „Nachweis bis 27.11.“) kommen fertig aus dem Kern.

export interface BetragAnzeige {
  cent: number;
  /** Fertiger Text, z. B. „−318,22 €“. Immer diesen anzeigen. */
  text: string;
  negativ: boolean;
}

export interface RechenZeile {
  text: string;
  betrag: BetragAnzeige;
}

/** Eine Zahl mit Namen und Rechenweg („Wie gerechnet?“). */
export interface Kennzahl {
  /** Eindeutiger Name, z. B. „auf_allen_konten“ oder „kontostand:3“. Als data-kennzahl ins HTML schreiben. */
  schluessel: string;
  titel: string;
  betrag: BetragAnzeige;
  rechenweg: RechenZeile[];
  /** Kurze Erläuterung unter der Zahl, z. B. „bis Gehalt am 15.12.“ (AP5). Fehlt meist. */
  untertitel?: string;
}

export interface KontoZeile {
  id: number;
  name: string;
  bank: string;
  art: string;
  /** Schritt 7 · B: IBAN oder „Karte 5100 00•• •••• 4711“; leer, wenn keine bekannt ist. */
  nummer: string;
  zugang: string;
  stand: BetragAnzeige;
  /** Kennzahl-Name des Stands, z. B. „kontostand:3“. */
  stand_schluessel: string;
  rechenweg: RechenZeile[];
  aktualitaet: string;
  /** Nur für die Farbe: „gut“ (grün), „achtung“ (orange), „neutral“ (grau). */
  zustand: 'gut' | 'achtung' | 'neutral';
  /** R2: Bei „vorläufig“ und „Nachweis fehlt“: warum, und was hilft. Sonst null. */
  erklaerung: string | null;
  /** Schritt 10 · A: derselbe Grund in einem kurzen Satz – Kurzinfo am Zeichen „vorläufig“. */
  kurzinfo: string | null;
}

/** R2: Ein vorläufiges Konto für die kurze Liste hinter „1 Konto vorläufig“ (Kopfleiste). */
export interface VorlaeufigZeile {
  konto_id: number;
  name: string;
  /** z. B. „vorläufig · Nachweis bis 30.10.“ */
  aktualitaet: string;
  /** Warum, und was hilft. */
  erklaerung: string;
}

export interface StartAnsicht {
  haushalt: string;
  /** z. B. „Montag, 30.11.2026“ */
  datum: string;
  /** z. B. „1 Konto vorläufig“ */
  datenstand: string;
  kennzahlen: Kennzahl[];
  /** Kachel „Offene Fristen“ (eine Anzahl, kein Betrag). */
  fristen: FristenKachel;
  konten: KontoZeile[];
  /** R2: Konten hinter `datenstand`, mit Grund. Leer, wenn alle belegt sind. */
  vorlaeufig: VorlaeufigZeile[];
  /** Schritt 7 · A: Anordnung der Startseite (auch ausgeblendete Kacheln), mit gespeicherten Auswertungen. */
  kacheln: StartKachel[];
  /** Schritt 10 · R: Daten der Kacheln „Monatsbericht“ und „Budgets im Blick“. */
  berichte: StartBerichte;
}

/** Offener Punkt aus „Zu erledigen“ mit Frist (Liste hinter der Kachel). */
export interface FristenZeile {
  aufgabe_id: number;
  titel: string;
  /** „bis 04.12.2026“, „heute“ oder „seit 28.11.2026 vorbei“ */
  frist: string;
  achtung: boolean;
}

export interface FristenKachel {
  schluessel: string;
  titel: string;
  /** Anzahl als Text („3“) */
  wert: string;
  untertitel: string;
  hinweis: string;
  achtung: boolean;
  zeilen: FristenZeile[];
}

export interface KontenAnsicht {
  konten: KontoZeile[];
  summe: Kennzahl;
}

export interface EinstellungAnzeige {
  schluessel: string;
  titel: string;
  hinweis: string;
  /** Bei Geheimnissen nur „eingetragen“ oder leer. */
  wert: string;
  standard: string;
  geaendert: boolean;
  geheim: boolean;
}

export interface SicherungsAnsicht {
  speicherort: string;
  ordner: string;
  dateigroesse: string;
  nur_lesen: boolean;
  ziel: string;
  automatisch: string;
  letzte: string | null;
  letzte_pruefung: string | null;
  aufbewahrung: string;
  einstellungen: EinstellungAnzeige[];
}

export interface Pruefbericht {
  in_ordnung: boolean;
  text: string;
  konten: number;
  umsaetze: number;
}

export interface SperrAnzeige {
  pc: string;
  benutzer: string;
  /** Uhrzeit, z. B. „08:12“ */
  seit: string;
  vermutlich_veraltet: boolean;
}

/** Zustand des Programms: Ist ein Haushalt offen, welche Datei, gesperrt? */
export interface Zustand {
  offen: boolean;
  beispiel: boolean;
  nur_lesen: boolean;
  haushalt: string | null;
  /** Pfad der Haushaltsdatei, die beim Entsperren geöffnet wird. */
  speicherort: string;
  /** Gibt es die Datei schon? Wenn nein: „Haushalt anlegen“ anbieten. */
  datei_vorhanden: boolean;
  /** Ist die Datei woanders geöffnet? Dann Hinweis wie im Mockup „Entsperren“. */
  sperre: SperrAnzeige | null;
  sperren_nach_minuten: number;
  /** R2: Ordner der Haushaltsdatei. */
  ordner: string;
  /** R2: Warnung zum Ort (liegt in OneDrive, gemerkter Ort nicht erreichbar). */
  ort_hinweis: string | null;
  /** R2: Erster Start – warum nicht „Dokumente“ vorgeschlagen wird. */
  ort_vorschlag: string | null;
  /** R2: Alte Datei nach einem Umzug, bis entschieden ist: entfernen oder behalten. */
  alte_datei: string | null;
}

/** So kommen Fehler aus dem Kern. `text` ist immer für Menschen lesbar und wird so angezeigt. */
export interface Fehlermeldung {
  art: 'falsche_passphrase' | 'gesperrt' | 'nur_lesen' | 'ungueltig' | 'sonstiges';
  text: string;
  sperre: SperrAnzeige | null;
}

/** Befehle aus Schritt 0. */
export interface BasisBefehle {
  zustand: { args: undefined; antwort: Zustand };
  entsperren: {
    args: { passphrase: string; nurLesen: boolean };
    antwort: Zustand;
  };
  sperre_uebernehmen: { args: { passphrase: string }; antwort: Zustand };
  haushalt_anlegen: {
    args: { name: string; passphrase: string };
    antwort: Zustand;
  };
  beispiel_oeffnen: { args: undefined; antwort: Zustand };
  sperren: { args: undefined; antwort: Zustand };
  start_ansicht: { args: undefined; antwort: StartAnsicht };
  konten_ansicht: { args: undefined; antwort: KontenAnsicht };
  sicherung_ansicht: { args: undefined; antwort: SicherungsAnsicht };
  /** Öffnet den Ordnerdialog von Windows und speichert das Ziel. null = abgebrochen. */
  sicherungsziel_waehlen: {
    args: undefined;
    antwort: SicherungsAnsicht | null;
  };
  /** Sichert sofort ins eingestellte Ziel. Antwort: fertiger Meldungstext. */
  sicherung_erstellen: { args: undefined; antwort: string };
  /** Prüft die neueste Sicherung im Ziel. */
  sicherung_pruefen: { args: undefined; antwort: Pruefbericht };
  einstellung_setzen: {
    args: { schluessel: string; wert: string };
    antwort: SicherungsAnsicht;
  };
  /** Öffnet den Datenordner im Windows-Explorer. */
  ordner_oeffnen: { args: undefined; antwort: null };
}

// ── Arbeitspakete Schritt 1 (docs/PLAN-SCHRITT-1.md): je Paket eine Datei in vertrag/ ──
import type { AufgabenBefehle } from './vertrag/aufgaben';
import type { BuchungenBefehle } from './vertrag/buchungen';
import type { EingangBefehle } from './vertrag/eingang';
import type { ImportBefehle } from './vertrag/import';
import type { PlanBefehle } from './vertrag/plan';
// Schritt 2 (docs/PLAN-SCHRITT-2.md)
import type { AbschlussBefehle } from './vertrag/abschluss';
import type { BesitzBefehle } from './vertrag/besitz';
import type { KiBefehle } from './vertrag/ki';
import type { SchreibenBefehle } from './vertrag/schreiben';
import type { VertraegeBefehle } from './vertrag/vertraege';
// Schritt 3 (docs/PLAN-SCHRITT-3.md)
import type { BetriebBefehle } from './vertrag/betrieb';
import type { NebenkostenBefehle } from './vertrag/nebenkosten';
import type { PaperlessBefehle } from './vertrag/paperless';
import type { SteuermappeBefehle } from './vertrag/steuermappe';
// Schritt 4 (docs/PLAN-SCHRITT-4.md)
import type { EinstellungenBefehle } from './vertrag/einstellungen';
import type { KurseBefehle } from './vertrag/kurse';
import type { NotfallBefehle } from './vertrag/notfall';
import type { OrdnerBefehle } from './vertrag/ordner';
// Schritt 6 (docs/PLAN-SCHRITT-6.md)
import type { SpeicherortBefehle } from './vertrag/speicherort';

import type { VorschlaegeBefehle } from './vertrag/vorschlaege';
import type { AuswertungBefehle, StartKachel } from './vertrag/auswertung';
// Schritt 8 (docs/PLAN-SCHRITT-8.md)
import type { UpdateBefehle } from './vertrag/update';
import type { JahresabschlussBefehle } from './vertrag/jahresabschluss';
// Schritt 8 · A
import type { AssistentBefehle } from './vertrag/assistent';
// Schritt 10 · B2b
import type { BefehlsleisteBefehle } from './vertrag/befehlsleiste';
// Schritt 10 · V
import type { VergleichBefehle } from './vertrag/vergleich';
import type { KalenderBefehle } from './vertrag/kalender';
import type { HandyBonsBefehle } from './vertrag/handy_bons';

// Schritt 10 · C
import type { KontenBefehle } from './vertrag/konten';

// Schritt 10 · R
import type { BerichteBefehle, StartBerichte } from './vertrag/berichte';

// Schritt 10 · I
import type { AnalyseBefehle } from './vertrag/analyse';

/** Alle Befehle mit Argumenten und Rückgabe. */
export interface Befehle
  extends
    BasisBefehle,
    ImportBefehle,
    EingangBefehle,
    BuchungenBefehle,
    AufgabenBefehle,
    PlanBefehle,
    SchreibenBefehle,
    AbschlussBefehle,
    VertraegeBefehle,
    BesitzBefehle,
    KiBefehle,
    SteuermappeBefehle,
    BetriebBefehle,
    PaperlessBefehle,
    NebenkostenBefehle,
    EinstellungenBefehle,
    KurseBefehle,
    NotfallBefehle,
    OrdnerBefehle,
    SpeicherortBefehle,
    VorschlaegeBefehle,
    AuswertungBefehle,
    UpdateBefehle,
    JahresabschlussBefehle,
    AssistentBefehle,
    BefehlsleisteBefehle,
    VergleichBefehle,
    KalenderBefehle,
    HandyBonsBefehle,
    KontenBefehle,
    BerichteBefehle,
    AnalyseBefehle {}
