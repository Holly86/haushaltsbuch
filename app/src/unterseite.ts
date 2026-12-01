// Welcher Teil einer Seite gerade offen ist (früher: Reiter). Die Seitenleiste zeigt die Teile als
// Unterseiten; die Seite selbst zeigt keine Reiter-Zeile mehr.
//
// Der gewählte Teil steht in der Adresse (?reiter=…), damit die Seitenleiste ihn markiert und ein
// Sprung („→“) dorthin führt. Wechselt eine Seite selbst den Teil (z. B. „Zum Wächter →“), meldet
// sie das mit einem Ereignis; die Seitenleiste und die Überschrift folgen.
import { useCallback, useEffect, useState } from 'react';
import { startReiter, teilKennung } from './bereiche';

export const TEIL_EREIGNIS = 'hhb-teil-gewechselt';

function adresseSetzen(name: string) {
  const adresse = new URLSearchParams(window.location.search);
  if (adresse.get('reiter') === teilKennung(name)) return false;
  adresse.set('reiter', teilKennung(name));
  window.history.replaceState(null, '', `?${adresse.toString()}`);
  return true;
}

/**
 * Teil der Seite: liest ihn aus der Adresse (sonst der erste verfügbare) und gibt einen Weg zurück,
 * ihn zu wechseln. `anfang` hat Vorrang vor der Adresse (z. B. „Konten“, wenn ein Konto gewählt ist).
 */
export function useUnterseite(namen: string[], verfuegbar: string[] = namen, anfang?: string): [string, (name: string) => void] {
  const [teil, setTeil] = useState(() => anfang ?? startReiter(namen, verfuegbar));

  // Den tatsächlich gezeigten Teil in die Adresse schreiben, damit die Leiste ihn markiert.
  useEffect(() => {
    if (adresseSetzen(teil)) window.dispatchEvent(new Event(TEIL_EREIGNIS));
  }, [teil]);

  const wechseln = useCallback((name: string) => {
    setTeil(name);
    window.scrollTo({ top: 0 });
  }, []);

  return [teil, wechseln];
}

/** Der Teil, der gerade in der Adresse steht; aktualisiert sich bei jedem Wechsel. */
export function useTeilAusAdresse(): string | null {
  const lesen = () => new URLSearchParams(window.location.search).get('reiter');
  const [teil, setTeil] = useState<string | null>(lesen);
  useEffect(() => {
    const neu = () => setTeil(lesen());
    window.addEventListener(TEIL_EREIGNIS, neu);
    // Hat eine Seite die Adresse schon beim ersten Zeichnen umgeschrieben (Weiterleitung einer alten
    // Adresse), kam ihr Ereignis vor diesem Zuhörer: einmal nachlesen.
    neu();
    return () => window.removeEventListener(TEIL_EREIGNIS, neu);
  }, []);
  return teil;
}
