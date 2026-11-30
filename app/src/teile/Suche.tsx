// P4 · Suche über alles (Strg K) (docs/PLAN-SCHRITT-2.md). Nur P4 ändert diese Datei.
// Mittiges Fenster; App.tsx öffnet es über „Suchen · Strg K“ und schließt es über onSchliessen.
import { Hinweisfenster } from './Hinweisfenster';

export function Suche({ onSchliessen }: { onSchliessen: () => void }) {
  return (
    <Hinweisfenster
      titel="Suche folgt"
      text="Die Suche über alles kommt in einem späteren Schritt."
      onSchliessen={onSchliessen}
    />
  );
}
