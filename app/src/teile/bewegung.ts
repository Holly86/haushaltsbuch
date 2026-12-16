// Schritt 10 · B: kleine Helfer für Bewegung. Gestaltet wird in stil/bewegung.css; hier steht nur,
// wie ein Element erst ausblendet und danach wirklich verschwindet.

/** Hat der Mensch in Windows „weniger Bewegung“ gewählt? Dann gibt es keine. */
export function wenigerBewegung(): boolean {
  try {
    return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  } catch {
    return true;
  }
}

const DAUER_MS = 250;

/**
 * Blendet `element` aus (Klasse `geht`, auf Wunsch seitlich weggleitend) und ruft danach `dann`.
 * Ohne Element oder bei „weniger Bewegung“ sofort. `dann` läuft genau einmal.
 */
export function ausblenden(element: Element | null | undefined, dann: () => void, seitlich = false): void {
  if (!element || wenigerBewegung()) {
    dann();
    return;
  }
  element.classList.add('geht');
  if (seitlich) element.classList.add('geht--seitlich');
  window.setTimeout(() => {
    dann();
    // Bleibt das Element stehen (z. B. weil das Speichern scheiterte), ist es wieder sichtbar.
    element.classList.remove('geht', 'geht--seitlich');
  }, DAUER_MS);
}

/** Wie `ausblenden`, als Versprechen: erfüllt sich, wenn das Element ausgeblendet ist (seitlich weggleitend). */
export function nachAusblenden(element: Element | null | undefined): Promise<void> {
  return new Promise((fertig) => ausblenden(element, fertig, true));
}
