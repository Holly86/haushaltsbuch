// Schritt 8 · E: Sprung „12 Zuordnungen der KI ansehen →“ nach einem Lauf der KI: Geld › Buchungen
// im Monat aus dem Kern, Filter „Herkunft: von der KI“. Die Buchungsliste liest den Monat aus dem
// Sprung (`springenMitFilter`) und die Herkunft aus der Adresse (`?herkunft=ki`, Review 3). Beim
// nächsten Sprung verschwindet die Herkunft wieder aus der Adresse, damit ein späterer Besuch der
// Buchungen nicht unerwartet gefiltert ist.
import { SPRUNG_EREIGNIS, springenMitFilter } from '../springen';
import type { KiSprung } from '../vertrag/ki';

let aufraeumen: (() => void) | null = null;

export function zuordnungenAnsehen(sprung: KiSprung): void {
  const adresse = new URLSearchParams(window.location.search);
  adresse.set('herkunft', sprung.herkunft);
  window.history.replaceState(null, '', `?${adresse.toString()}`);
  springenMitFilter({ seite: sprung.seite, reiter: sprung.reiter, id: null }, { monat: sprung.monat });
  // Erst nach diesem Sprung: beim nächsten die Herkunft entfernen, bevor die Seite die Adresse liest
  // (Zuhörer in der Einfangphase laufen vor dem des Programmrahmens).
  aufraeumen?.();
  const weg = () => {
    const a = new URLSearchParams(window.location.search);
    a.delete('herkunft');
    window.history.replaceState(null, '', `?${a.toString()}`);
    aufraeumen?.();
  };
  window.addEventListener(SPRUNG_EREIGNIS, weg, { capture: true });
  aufraeumen = () => {
    window.removeEventListener(SPRUNG_EREIGNIS, weg, { capture: true });
    aufraeumen = null;
  };
}
