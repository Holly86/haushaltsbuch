// U3 · Beobachteter Ordner: Hilfe nur für tests/ui/ordner.spec.ts.
// Solange die Teile noch nicht in seiten/Eingang.tsx und seiten/Ki.tsx eingebunden sind (das
// geschieht beim Zusammenführen), hängt der Test sie mit dieser Datei selbst in die Seite.
// Sobald sie eingebunden sind, benutzt der Test sie dort – dann kann diese Datei weg.
import { createRoot } from 'react-dom/client';
import { OrdnerEinstellungen } from '../../src/ordner/OrdnerEinstellungen';
import { OrdnerStand } from '../../src/ordner/OrdnerStand';

declare global {
  interface Window {
    ordnerProbe?: (was: 'stand' | 'einstellungen', ziel: HTMLElement) => void;
  }
}

window.ordnerProbe = (was, ziel) => {
  createRoot(ziel).render(was === 'stand' ? <OrdnerStand /> : <OrdnerEinstellungen />);
};
