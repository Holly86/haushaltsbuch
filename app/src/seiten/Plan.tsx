// Bereich Plan: Monatsblatt (Schritt 1, AP5), Rücklagen, Was wäre wenn, Ziele (Schritt 2, P1 Planen).
// Nur dieses Arbeitspaket ändert diese Datei.
import { useState } from 'react';
import { startReiter } from '../bereiche';
import { Monatsblatt } from '../plan/Monatsblatt';
import '../plan/plan.css';
import '../plan/planen.css';
import { Ruecklagen } from '../plan/Ruecklagen';
import { WasWaereWenn } from '../plan/WasWaereWenn';
import { Ziele } from '../plan/Ziele';
import { Reiter } from '../teile/Reiter';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** Adresse: ?reiter=monatsblatt | rücklagen | was-wäre-wenn | ziele */
const NAMEN = ['Monatsblatt', 'Rücklagen', 'Was wäre wenn', 'Ziele'];

export function Plan() {
  const [reiter, setReiter] = useState(() => startReiter(NAMEN, NAMEN));
  return (
    <>
      <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={NAMEN} onWahl={setReiter} />
      {reiter === 'Monatsblatt' && <Monatsblatt />}
      {reiter === 'Rücklagen' && <Ruecklagen />}
      {reiter === 'Was wäre wenn' && <WasWaereWenn />}
      {reiter === 'Ziele' && <Ziele />}
    </>
  );
}
