// Bereich Steuern (Schritt 3, AP0): Reiter Steuermappe (S1), Betriebe und Übergabe an WISO (S2).
// ?reiter=steuermappe|betriebe|übergabe-an-wiso springt direkt hin.
import { useState } from 'react';
import { startReiter } from '../bereiche';
import { Betriebe, VERFUEGBAR as BETRIEBE_DA } from '../steuern/Betriebe';
import { Steuermappe, VERFUEGBAR as MAPPE_DA } from '../steuern/Steuermappe';
import { Uebergabe, VERFUEGBAR as UEBERGABE_DA } from '../steuern/Uebergabe';
import { Reiter } from '../teile/Reiter';
import { Platzhalter } from './Platzhalter';

const NAMEN = ['Steuermappe', 'Betriebe', 'Übergabe an WISO'];

export function Steuern() {
  const verfuegbar = [
    ...(MAPPE_DA ? ['Steuermappe'] : []),
    ...(BETRIEBE_DA ? ['Betriebe'] : []),
    ...(UEBERGABE_DA ? ['Übergabe an WISO'] : []),
  ];
  const [reiter, setReiter] = useState(() => startReiter(NAMEN, verfuegbar));
  if (verfuegbar.length === 0) return <Platzhalter titel="Steuern" />;

  return (
    <>
      <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={verfuegbar} onWahl={setReiter} />
      {reiter === 'Steuermappe' && <Steuermappe />}
      {reiter === 'Betriebe' && <Betriebe />}
      {reiter === 'Übergabe an WISO' && <Uebergabe />}
    </>
  );
}
