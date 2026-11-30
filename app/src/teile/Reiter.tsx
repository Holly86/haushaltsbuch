interface Eigenschaften {
  /** Namen aller Reiter in Reihenfolge. */
  namen: string[];
  /** Der eine Reiter, der in diesem Schritt Inhalt hat. */
  aktiv: string;
}

/** Reiter-Zeile. Reiter ohne Inhalt sind sichtbar, aber ausgegraut („folgt“). */
export function Reiter({ namen, aktiv }: Eigenschaften) {
  return (
    <div className="reiter" role="tablist" aria-label="Reiter">
      {namen.map((name) =>
        name === aktiv ? (
          <button key={name} type="button" role="tab" className="reiter__knopf" aria-selected="true">
            {name}
          </button>
        ) : (
          <button
            key={name}
            type="button"
            role="tab"
            className="reiter__knopf"
            aria-selected="false"
            aria-disabled="true"
            title="folgt"
          >
            {name}
            <span className="nur-vorlesen"> – folgt</span>
          </button>
        ),
      )}
    </div>
  );
}
