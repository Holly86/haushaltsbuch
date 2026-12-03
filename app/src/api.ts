// Einziger Weg von der Oberfläche zum Programmkern.
// Im fertigen Programm (Tauri) geht der Aufruf an den Kern,
// im Browser antwortet der Vorschau-Modus mit Beispieldaten.

import { invoke } from '@tauri-apps/api/core';
import type { Befehle, Fehlermeldung } from './vertrag';

/** Läuft die Oberfläche im Programmfenster (Tauri) oder nur im Browser? */
export const imProgramm = '__TAURI_INTERNALS__' in window;

const ALLGEMEINER_FEHLER = 'Das hat nicht geklappt. Bitte noch einmal versuchen.';

function istFehlermeldung(wert: unknown): wert is Fehlermeldung {
  return (
    typeof wert === 'object' &&
    wert !== null &&
    typeof (wert as { text?: unknown }).text === 'string' &&
    typeof (wert as { art?: unknown }).art === 'string'
  );
}

/** Macht aus allem, was schiefgehen kann, eine Fehlermeldung mit lesbarem Text. */
export function alsFehlermeldung(fehler: unknown): Fehlermeldung {
  if (istFehlermeldung(fehler)) {
    return { art: fehler.art, text: fehler.text, sperre: fehler.sperre ?? null };
  }
  return { art: 'sonstiges', text: ALLGEMEINER_FEHLER, sperre: null };
}

/** Text einer Fehlermeldung zum Anzeigen. Rohe Fehler werden nie gezeigt. */
export function fehlertext(fehler: unknown): string {
  return alsFehlermeldung(fehler).text;
}

// ── Schritt 7 · B: Was gerade läuft ──────────────────────────────────────────────────────────
// Jeder Aufruf meldet sich hier an und ab. Daraus zeigt die Oberfläche den Ladebalken unter der
// Kopfleiste und „Lädt …“ im Seitenbereich (teile/Laden.tsx) – für alle Seiten gleich, ohne dass
// eine Seite selbst etwas tun muss.

/** Ein Aufruf, der noch keine Antwort hat. */
export interface LaufenderAufruf {
  nr: number;
  befehl: string;
  /** `performance.now()` beim Start. */
  seit: number;
}

/** Der zuletzt fehlgeschlagene Aufruf (für „Erneut laden“ auf einer leeren Seite). */
export interface FehlgeschlagenerAufruf {
  befehl: string;
  text: string;
  /** `performance.now()` beim Fehlschlag. */
  zeit: number;
}

const laufend = new Map<number, LaufenderAufruf>();
let naechsteNr = 1;
let letzterFehler: FehlgeschlagenerAufruf | null = null;
const beobachter = new Set<() => void>();

function benachrichtigen(): void {
  beobachter.forEach((f) => f());
}

/** Meldet sich für Änderungen an (Start, Ende, Fehler eines Aufrufs). Liefert die Abmeldung. */
export function aufrufeBeobachten(f: () => void): () => void {
  beobachter.add(f);
  return () => {
    beobachter.delete(f);
  };
}

/** Alle Aufrufe ohne Antwort, ältester zuerst. */
export function laufendeAufrufe(): LaufenderAufruf[] {
  return [...laufend.values()];
}

export function letzterFehlschlag(): FehlgeschlagenerAufruf | null {
  return letzterFehler;
}

/**
 * Nur in der Vorschau (Browser): langsame oder fehlschlagende Aufrufe nachspielen, um Laden und
 * Fehler zu zeigen und zu testen. `?langsam=konten_ansicht:3000` verzögert, `?fehlschlag=konten_ansicht:2000`
 * lässt den Befehl 2 s lang ab seinem ersten Aufruf scheitern (danach klappt er wieder – wie „Erneut laden“
 * nach einer vorübergehenden Störung). Review 3: `?fehlschlag=buchungen_ansicht:5000:3000` scheitert erst
 * 3 s nach dem ersten Aufruf (z. B. beim Wechsel des Monats, wenn die Seite schon einmal geladen war).
 */
const vorschauStoerung = (() => {
  if (imProgramm) return null;
  const adresse = new URLSearchParams(window.location.search);
  const langsam = new Map<string, number>();
  for (const eintrag of (adresse.get('langsam') ?? '').split(',').filter(Boolean)) {
    const [befehl = '', ms] = eintrag.split(':');
    langsam.set(befehl, Number(ms) || 2500);
  }
  const fehlschlag = new Map<string, { dauer: number; ab: number | null; spaeter: number }>();
  for (const eintrag of (adresse.get('fehlschlag') ?? '').split(',').filter(Boolean)) {
    const [befehl = '', ms, spaeter] = eintrag.split(':');
    fehlschlag.set(befehl, { dauer: Number(ms) || 2000, ab: null, spaeter: Number(spaeter) || 0 });
  }
  return { langsam, fehlschlag };
})();

async function vorschauStoeren(befehl: string): Promise<void> {
  if (!vorschauStoerung) return;
  const ms = vorschauStoerung.langsam.get(befehl);
  if (ms) await new Promise((fertig) => window.setTimeout(fertig, ms));
  const stoerung = vorschauStoerung.fehlschlag.get(befehl);
  if (stoerung) {
    stoerung.ab ??= performance.now() + stoerung.spaeter;
    const seit = performance.now() - stoerung.ab;
    if (seit < 0 || seit >= stoerung.dauer) return;
    throw { art: 'sonstiges', text: 'Vorschau: Dieser Aufruf scheitert absichtlich (Adresse „fehlschlag“).', sperre: null };
  }
}

/**
 * Ruft einen Befehl des Kerns auf.
 * Bei einem Fehler wird immer eine `Fehlermeldung` geworfen.
 */
export async function aufrufen<K extends keyof Befehle>(
  befehl: K,
  args?: Befehle[K]['args'],
): Promise<Befehle[K]['antwort']> {
  const nr = naechsteNr++;
  laufend.set(nr, { nr, befehl, seit: performance.now() });
  benachrichtigen();
  try {
    let antwort: Befehle[K]['antwort'];
    if (imProgramm) {
      antwort = await invoke<Befehle[K]['antwort']>(befehl, args as Record<string, unknown> | undefined);
    } else {
      await vorschauStoeren(befehl);
      const { vorschauAufrufen } = await import('./vorschau');
      antwort = await vorschauAufrufen(befehl, args);
    }
    if (letzterFehler?.befehl === befehl) letzterFehler = null;
    return antwort;
  } catch (fehler) {
    const meldung = alsFehlermeldung(fehler);
    letzterFehler = { befehl, text: meldung.text, zeit: performance.now() };
    throw meldung;
  } finally {
    laufend.delete(nr);
    benachrichtigen();
  }
}
