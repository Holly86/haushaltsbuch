// AP4 · „+ Neu“: von überall etwas von Hand anlegen (docs/PLAN-SCHRITT-1.md). Nur AP4 ändert diese Datei.
import { Hinweisfenster } from './Hinweisfenster';

interface Eigenschaften {
  onSchliessen: () => void;
}

export function NeuDialog({ onSchliessen }: Eigenschaften) {
  return (
    <Hinweisfenster
      titel="Neu anlegen folgt"
      text="Neues anlegen kommt in einem späteren Schritt."
      onSchliessen={onSchliessen}
    />
  );
}
