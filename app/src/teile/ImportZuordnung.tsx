// AP1 · Spalten eines unbekannten Exports zuordnen (docs/PLAN-SCHRITT-1.md). Nur AP1 ändert diese Datei.
// Wird von AP2 im Eingang gezeigt, wenn ein Export nicht von selbst verstanden wurde.

interface Eigenschaften {
  dokumentId: number;
  onFertig: () => void;
}

export function ImportZuordnung({ dokumentId }: Eigenschaften) {
  return (
    <p className="karte__leer" data-dokument={dokumentId}>
      Die Zuordnung von Spalten kommt noch.
    </p>
  );
}
