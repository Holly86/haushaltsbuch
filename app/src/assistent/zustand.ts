// Schritt 8 · A: Zustand des Assistenten – nur im Speicher dieser Sitzung (nichts in der Datei).
// Die Frage läuft weiter, auch wenn der Dialog „Suchen oder fragen“ geschlossen wird: Die KI kann
// mit einem lokalen Modell lange brauchen, und niemand soll so lange warten müssen. Kommt die
// Antwort bei geschlossenem Dialog, sagt eine Meldung Bescheid („Ansehen →“ öffnet ihn wieder).
// Hier wird nichts gerechnet und nichts entschieden: Aktion, Texte und Zahlen kommen vom Kern.
// Jede Frage hat eine Kennung. Eine neue Frage bricht die laufende im Kern ab (sie kostet
// nichts mehr); „Abbrechen“ schickt die Kennung der gezeigten Frage und trifft nur sie.
import { useSyncExternalStore } from 'react';
import { aufrufen, fehlertext } from '../api';
import { melden } from '../teile/Meldungen';
import type { AssistentAntwort, AssistentStand } from '../vertrag/assistent';
import type { BefehlAntwort } from '../vertrag/befehlsleiste';

export interface AssistentZustand {
  /** Die Frage, an der gerade gearbeitet wird. */
  laeuft: string | null;
  /** „Abbrechen“ ist für die laufende Frage gewählt (bis die Antwort kommt). */
  abbrechen: boolean;
  antwort: AssistentAntwort | null;
  /**
   * Schritt 10 · B2b: Die Eingabe ist ein Befehl aus der festen Liste (vom Kern gewählt und
   * geprüft) – die Leiste zeigt Vorschau oder Formular. Dann gibt es keine `antwort`.
   */
  befehl: BefehlAntwort | null;
  fehler: string | null;
  /** Die letzten Fragen (neueste zuerst), nur für diese Sitzung. */
  verlauf: string[];
}

/** So viele Fragen merkt sich der Verlauf. */
const VERLAUF = 6;

let zustand: AssistentZustand = { laeuft: null, abbrechen: false, antwort: null, befehl: null, fehler: null, verlauf: [] };
const hoerer = new Set<() => void>();
/** Ist der Dialog gerade offen? Sonst kommt die Antwort als Meldung. */
let dialogOffen = false;
/** Beim nächsten Öffnen gleich die Antwort zeigen (statt der Suche). */
let antwortZeigen = false;
/** Kennung der laufenden Frage. Beginnt bei der Uhrzeit, damit sie auch nach einem Neuladen neu ist. */
let laufNummer = Date.now();

function setzen(teil: Partial<AssistentZustand>): void {
  zustand = { ...zustand, ...teil };
  for (const h of hoerer) h();
}

export function useAssistent(): AssistentZustand {
  return useSyncExternalStore(
    (h) => {
      hoerer.add(h);
      return () => hoerer.delete(h);
    },
    () => zustand,
  );
}

/** Fenster-Ereignis: „Suchen oder fragen“ öffnen (App.tsx hört darauf). */
export const ASSISTENT_OEFFNEN = 'hhb-assistent-oeffnen';

/** Öffnet den Dialog mit der letzten Antwort (z. B. aus der Meldung „Ansehen →“). */
export function antwortOeffnen(): void {
  antwortZeigen = true;
  window.dispatchEvent(new CustomEvent(ASSISTENT_OEFFNEN));
}

/** Soll der Dialog beim Öffnen gleich die Antwort zeigen? (Einmal abholen.) */
export function antwortZeigenAbholen(): boolean {
  const zeigen = antwortZeigen;
  antwortZeigen = false;
  return zeigen;
}

/** Der Dialog meldet sich an und ab (offen: Antwort erscheint dort, sonst als Meldung). */
export function dialogAnmelden(): void {
  dialogOffen = true;
}

export function dialogAbmelden(): void {
  dialogOffen = false;
}

/** Stellt die Frage an den Kern (mit KI oder nach Stichworten). Eine neue Frage ersetzt die alte. */
export function fragen(frage: string): void {
  const text = frage.trim();
  if (text === '') return;
  laufNummer += 1;
  const nummer = laufNummer;
  setzen({
    laeuft: text,
    abbrechen: false,
    antwort: null,
    befehl: null,
    fehler: null,
    verlauf: [text, ...zustand.verlauf.filter((v) => v !== text)].slice(0, VERLAUF),
  });
  // Schritt 10 · B2b: Erst prüft der Kern, ob die Eingabe ein Befehl aus der festen Liste ist
  // (mit KI oder nach Stichworten). Ist sie keiner, antwortet wie bisher der Assistent.
  aufrufen('befehl_fragen', { text, kennung: nummer })
    .then((b) => {
      if (nummer !== laufNummer) return;
      if (b.vorschlag) {
        setzen({ laeuft: null, abbrechen: false, befehl: b });
        if (!dialogOffen) melden(`Befehl erkannt: ${b.vorschlag.titel}`, 'gut', { text: 'Ansehen →', tun: antwortOeffnen });
        return;
      }
      if (zustand.abbrechen) {
        // Während der Befehls-Stufe abgebrochen: die KI wird nicht noch einmal gefragt.
        setzen({ laeuft: null, abbrechen: false, fehler: 'Abgebrochen – die KI wurde nicht weiter gefragt.' });
        return;
      }
      assistentFragen(text, nummer);
    })
    .catch(() => {
      // Die Befehls-Stufe ist nur ein Vorfilter: Schlägt sie fehl, antwortet der Assistent
      // (er meldet denselben Fehler in seinen eigenen Worten, z. B. bei leerer Eingabe).
      if (nummer === laufNummer) assistentFragen(text, nummer);
    });
}

/** Die Frage an den Assistenten (zweite Stufe; eine Aktion aus seinem Vorrat). */
function assistentFragen(text: string, nummer: number): void {
  aufrufen('assistent_fragen', { frage: text, kennung: nummer })
    .then((antwort) => {
      if (nummer !== laufNummer) return;
      setzen({ laeuft: null, abbrechen: false, antwort });
      if (!dialogOffen) {
        melden(`Antwort auf „${kurz(text)}“: ${antwort.titel}`, antwort.ton === 'achtung' ? 'hinweis' : 'gut', {
          text: 'Ansehen →',
          tun: antwortOeffnen,
        });
      }
    })
    .catch((grund: unknown) => {
      if (nummer !== laufNummer) return;
      const fehler = fehlertext(grund);
      setzen({ laeuft: null, abbrechen: false, fehler });
      if (!dialogOffen) melden(fehler, 'fehler', { text: 'Ansehen →', tun: antwortOeffnen });
    });
}

/**
 * „Abbrechen“ für die laufende Frage: Der Kern hört nach dem laufenden Schritt auf; die Antwort
 * (nach Stichworten, mit dem Satz „Abgebrochen …“) kommt wie sonst. `false`, wenn nichts läuft.
 */
export async function abbrechen(): Promise<boolean> {
  if (!zustand.laeuft) return false;
  setzen({ abbrechen: true });
  return aufrufen('assistent_abbrechen', { kennung: laufNummer });
}

function kurz(text: string): string {
  return text.length > 40 ? `${text.slice(0, 40)} …` : text;
}

/**
 * Ist die Eingabe eher eine Bitte als ein Suchbegriff? Dann steht „Fragen“ oben in der Liste.
 * Die Wörter kommen vom Kern; die Suche läuft in jedem Fall mit.
 */
export function istBitte(text: string, signalwoerter: string[]): boolean {
  const t = text.trim();
  if (t === '') return false;
  if (t.endsWith('?')) return true;
  const woerter = t.toLowerCase().split(/\s+/);
  if (woerter.length >= 4) return true;
  const erstes = (woerter[0] ?? '').replace(/[^\p{L}\p{N}]/gu, '');
  return signalwoerter.includes(erstes);
}

/** Für Tests: alles zurück auf Anfang. */
export function zuruecksetzen(): void {
  laufNummer += 1;
  setzen({ laeuft: null, abbrechen: false, antwort: null, befehl: null, fehler: null });
}

/** Der erkannte Befehl ist erledigt oder verworfen: Die Leiste zeigt wieder die Suche. */
export function befehlVergessen(): void {
  if (zustand.befehl) setzen({ befehl: null });
}

/** Stand der Eingabezeile (KI an/aus, Beispiele) – einmal je Sitzung geladen. */
let stand: Promise<AssistentStand> | null = null;
export function standLaden(neu = false): Promise<AssistentStand> {
  if (neu || !stand) {
    stand = aufrufen('assistent_stand').catch((g: unknown) => {
      stand = null;
      throw g;
    });
  }
  return stand;
}
