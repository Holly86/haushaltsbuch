// AP5 · Plan (Monatsblatt) (docs/PLAN-SCHRITT-1.md). Nur dieses Arbeitspaket ändert diese Datei.
import { Monatsblatt } from '../plan/Monatsblatt';
import '../plan/plan.css';
import { Reiter } from '../teile/Reiter';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** Rücklagen und „Was wäre, wenn“ folgen in Schritt 2 und sind als „folgt“ sichtbar. */
const NAMEN = ['Monatsblatt', 'Rücklagen', 'Was wäre, wenn'];

export function Plan() {
  return (
    <>
      <Reiter namen={NAMEN} aktiv="Monatsblatt" verfuegbar={['Monatsblatt']} />
      <Monatsblatt />
    </>
  );
}
