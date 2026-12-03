// Vertrag von R3 · Vorschläge aus Buchungen (docs/PLAN-SCHRITT-6.md).
// Gegenstück: app/src-tauri/src/befehle/vorschlaege.rs; Typen wie kern::vorschlaege.
// Alle Texte und Beträge kommen fertig aus dem Kern; die Oberfläche füllt nur das Formular.

import type { BetragAnzeige } from '../vertrag';
import type { Antwort as AufgabenAntwort, AufgabeAnzeige } from './aufgaben';
import type { KiArbeitAnzeige } from './ki';
import type { GegenstandEingabe } from './besitz';
import type { PostenEingabe } from './plan';
import type { RhythmusWahl, VertragEingabe } from './vertraege';

/** Welches Formular ein Vorschlag öffnet. */
export type VorschlagArt = 'vertrag' | 'planposten' | 'besitz' | 'umbuchung';

/** Rhythmus wie im Kern (`plan::Rhythmus`). */
export type UmbuchungRhythmus = 'monatlich' | 'vierteljaehrlich' | 'halbjaehrlich' | 'jaehrlich' | 'einmalig';

/** Formular „Regelmäßige Umbuchung“ (Schritt 7 · U). Texte wie eingegeben; der Kern prüft. */
export interface UmbuchungEingabe {
  aufgabe_id: number;
  name: string;
  von_konto_id: number;
  /** null = eigenes Konto außerhalb des Programms (Depot …). */
  an_konto_id: number | null;
  /** „Depotbank Beispiel“ – nur bei an_konto_id = null. */
  ausserhalb: string;
  /** „50,00“ */
  betrag: string;
  rhythmus: UmbuchungRhythmus;
  /** „16.12.2026“ */
  naechster: string;
  suchtext: string;
  umsaetze: number[];
}

export interface UmbuchungGeplant {
  planposten_id: number;
  /** Satz für die Meldung. */
  satz: string;
}

export interface KontoWahl {
  id: number;
  name: string;
}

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
  /** Schritt 7 · U: Formular „Regelmäßige Umbuchung“. */
  umbuchung: UmbuchungEingabe | null;
  /** Konten zur Auswahl (nur beim Umbuchungs-Formular gefüllt). */
  konten: KontoWahl[];
  /** Schritt 7 · V: große Angaben oben im Dialog (bei Verträgen und Umbuchungen). */
  uebersicht: VorschlagUebersicht | null;
  /** KI bereit, aber noch nicht eingeordnet: „Mit KI ergänzen“ (im Hintergrund). */
  ki_moeglich: boolean;
  /** Review 3: „Zugehörige Buchungen: 4 (2 Umbuchungen, je zwei Seiten)“ */
  buchungen_titel: string;
  /** Review 3: bei einer Betragsänderung die Zeile unter dem Betrag („Bis 30.09.2026: 1.120,00 € – …“). */
  betrag_vorher: string | null;
  /** Review 3: Auswahl „Wie oft“ beim Umbuchungs-Formular (sonst leer). */
  rhythmen: RhythmusWahl[];
}

/** Schritt 7 · V: große Angaben eines Vorschlags (Liste und Dialog). Alle Texte aus dem Kern. */
export interface VorschlagUebersicht {
  /** „Miete“ bzw. „Girokonto Lena → Tagesgeld“ */
  titel: string;
  /** Anbieter, wenn anders als der Titel; sonst leer. */
  anbieter: string;
  betrag: BetragAnzeige;
  /** „monatlich“, „jährlich (laut Text)“, „Rhythmus noch offen“ */
  rhythmus: string;
  konto: string;
  /** „01.12.2026“ oder „noch offen“ */
  naechste: string;
  /** „3 Zahlungen · zuletzt 01.11.2026“ */
  zahlungen: string;
  /** „Vertrag: sehr wahrscheinlich“, „Vertrag: unsicher“, „Umbuchung: sicher erkannt“ */
  sicherheit: string;
  sicherheit_ton: 'gut' | 'info' | 'leise';
  /** „nach festen Regeln“ oder „von der KI eingeordnet“ */
  sicherheit_quelle: string;
  /** „Wohnen und Energie“ */
  gruppe: string;
  /** „Zuletzt 1.240,00 €, vorher 1.120,00 € – Erhöhung ab 10/2026?“ */
  aenderung: string | null;
  doppelt: string | null;
  hinweis: string | null;
  von_ki: boolean;
  /** Hinweis der KI zu Laufzeit/Kündigung – nur als Hinweis. */
  ki_hinweis: string | null;
}

export interface VorschlagEintrag {
  aufgabe_id: number;
  art: VorschlagArt;
  uebersicht: VorschlagUebersicht;
  /** Der eine Hauptweg („Vertrag anlegen …“). */
  hauptweg: AufgabenAntwort;
  /** Weitere Antworten fürs Menü „…“. */
  weitere: AufgabenAntwort[];
  /** Lässt sich mit „Ausgewählte anlegen“ ohne Dialog anlegen. */
  sammel: boolean;
  /** Der ganze Satz wie in „Zu erledigen“. */
  text: string;
}

export interface VorschlagGruppe {
  kennung: string;
  titel: string;
  eintraege: VorschlagEintrag[];
}

export interface AusgeblendetEintrag {
  herkunft: string;
  titel: string;
  zeile: string;
  grund: string;
}

export interface VorschlagKiStand {
  bereit: boolean;
  text: string;
  /** „Mit KI einordnen“, wenn es etwas einzuordnen gibt. */
  knopf: string | null;
}

/** Was „Ausgewählte anlegen“ angelegt hat (für „Rückgängig“ unverändert zurückgeben). */
export interface VorschlagAngelegt {
  aufgabe_id: number;
  art: string;
  id: number;
  name: string;
}

export interface VorschlagSammelergebnis {
  satz: string;
  angelegt: VorschlagAngelegt[];
  fehler: string[];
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
  /** Schritt 7 · V: gruppiert und nach Bedeutung sortiert. */
  gruppen: VorschlagGruppe[];
  /** Wie sortiert wird (für das „?“). */
  sortierung: string;
  ausgeblendet: AusgeblendetEintrag[];
  /** „3 ausgeblendet – wohl keine Verträge“; leer, wenn nichts ausgeblendet ist. */
  ausgeblendet_titel: string;
  ki: VorschlagKiStand;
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
  /** Formular „Regelmäßige Umbuchung“ speichern: Planposten anlegen, Vorschlag annehmen. */
  vorschlag_umbuchung_planen: { args: { eingabe: UmbuchungEingabe }; antwort: UmbuchungGeplant };
  /** Schritt 7 · V: „Ausgewählte anlegen“ – ohne Dialog, nur auf Klick. */
  vorschlaege_anlegen: { args: { aufgaben: number[] }; antwort: VorschlagSammelergebnis };
  /** „Rückgängig“ danach. Antwort: Satz für die Meldung. */
  vorschlaege_anlegen_rueckgaengig: { args: { angelegt: VorschlagAngelegt[] }; antwort: string };
  /** „Doch anzeigen“ für einen ausgeblendeten Vorschlag. */
  vorschlag_zeigen: { args: { herkunft: string }; antwort: string };
  /** „Mit KI einordnen“ – startet die Arbeit im Hintergrund (Fortschritt über `ki-arbeit`). */
  vorschlaege_ki_einordnen: { args: { aufgaben: number[] | null }; antwort: KiArbeitAnzeige };
}
