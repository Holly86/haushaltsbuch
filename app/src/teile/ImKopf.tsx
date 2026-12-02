// Kontext in der Kopfleiste (Vorlage KITTEN: Geschäftsjahr, Einheit). Eine Seite, die nach Zeitraum,
// Person, Betrieb oder Jahr filtert, stellt ihre Auswahl mit <ImKopf> oben in die Kopfleiste statt
// in eine eigene Filterzeile. Verlässt man die Seite, verschwindet die Auswahl wieder.
//
// Damit die Wahl beim Wechsel zwischen Seiten gleich bleibt (z. B. derselbe Monat in Buchungen und
// Monatsblatt), merken sich Seiten den Wert mit `kontextLesen`/`kontextSetzen` – nur für diese
// Sitzung, nicht in der Haushaltsdatei. Die Werte selbst (welche Monate, welche Personen) liefert
// weiter der Kern.
import { useEffect, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

export const KOPF_KONTEXT_ID = 'kopf-kontext';

export function ImKopf({ children }: { children: ReactNode }) {
  const [ziel, setZiel] = useState<HTMLElement | null>(null);
  useEffect(() => setZiel(document.getElementById(KOPF_KONTEXT_ID)), []);
  return ziel ? createPortal(children, ziel) : null;
}

/** Gemeinsame Kontext-Werte der Sitzung: „zeitraum“ (z. B. „2026-11“), „person“, „jahr“, „betrieb“. */
export type KontextName = 'zeitraum' | 'person' | 'jahr' | 'betrieb';

const werte = new Map<KontextName, string>();

export function kontextLesen(name: KontextName): string | null {
  return werte.get(name) ?? null;
}

export function kontextSetzen(name: KontextName, wert: string | null): void {
  if (wert === null || wert === '') werte.delete(name);
  else werte.set(name, wert);
}

/** Gemerktes Jahr („2026“) oder null. */
export function kontextJahr(): number | null {
  const wert = kontextLesen('jahr');
  return wert !== null && /^\d{4}$/.test(wert) ? Number(wert) : null;
}

/** Gemerkte Person als Id (aus „person:1“); „gemeinsam“ und „alle“ ergeben null. */
export function kontextPersonId(): number | null {
  const treffer = /^person:(\d+)$/.exec(kontextLesen('person') ?? '');
  return treffer ? Number(treffer[1]) : null;
}
