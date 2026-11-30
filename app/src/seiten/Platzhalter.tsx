/** Ehrliche Seite für Bereiche, die es noch nicht gibt. Keine erfundenen Zahlen. */
export function Platzhalter({ titel }: { titel: string }) {
  return (
    <section className="karte platzhalter" aria-label={titel}>
      Dieser Bereich kommt in einem späteren Schritt.
    </section>
  );
}
