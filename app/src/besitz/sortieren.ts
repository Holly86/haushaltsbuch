// Sortierschlüssel für fertige Datumstexte aus dem Kern („23.11.2026“ → „2026-11-23“).
// Nur für die Reihenfolge der Zeilen; angezeigt wird weiter der Text aus dem Kern.
export function datumSortierbar(text: string): string | null {
  const teile = /^(\d{2})\.(\d{2})\.(\d{4})$/.exec(text.trim());
  return teile ? `${teile[3]}-${teile[2]}-${teile[1]}` : null;
}
