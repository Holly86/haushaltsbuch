interface Eigenschaften {
  /** Namen aller Reiter in Reihenfolge. */
  namen: string[];
  /** Der gerade gewählte Reiter. */
  aktiv: string;
  /** Reiter, die schon Inhalt haben. Alle anderen sind ausgegraut („folgt“). Standard: nur `aktiv`. */
  verfuegbar?: string[];
  onWahl?: (name: string) => void;
}

/** Reiter-Zeile. Reiter ohne Inhalt sind sichtbar, aber ausgegraut („folgt“). */
export function Reiter({ namen, aktiv, verfuegbar = [aktiv], onWahl }: Eigenschaften) {
  return (
    <div className="reiter" role="tablist" aria-label="Reiter">
      {namen.map((name) =>
        verfuegbar.includes(name) ? (
          <button
            key={name}
            type="button"
            role="tab"
            className="reiter__knopf"
            aria-selected={name === aktiv}
            onClick={() => onWahl?.(name)}
          >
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
