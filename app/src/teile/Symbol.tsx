/** Kleines Liniensymbol. Rein schmückend – die Beschriftung steht am Knopf. */
export function Symbol({ weg }: { weg: string }) {
  return (
    <svg
      aria-hidden="true"
      width="18"
      height="18"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={weg} />
    </svg>
  );
}
